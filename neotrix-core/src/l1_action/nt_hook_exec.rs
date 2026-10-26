//! # nt_hook_exec —— neocode hooks 执行器（P0-1 v2，三型投递）
//!
//! 设计：`DESIGN-NEOCODE-HOOKS-ENGINE-2026-10-16.md` §D8。
//!
//! ## 职责
//!
//! - [`run_hook`]：按 [`HookDelivery`] 三型 dispatch（command/http/mcp_tool），
//!   决策解析三型共用（stdout／body／result 文本**首行** JSON；0 字节＝`Silent`；
//!   >64KiB 截断后解析；上游决策双形状兼容＝§D8.12）。
//! - [`fire_hooks`]：一组 spec 的顺序发射——managed-only 信任门、`if` 求值、
//!   超时（`effective_timeout_ms`；SessionEnd 共享预算 deadline 摊余）、
//!   SessionStart-at-launch 跳 mcp、async（仅 SessionStart 兑现后台跑）、
//!   记账行 [`HookFireRow`] 收集、deny 短断（仅 PreToolUse／UserPromptSubmit
//!   具阻断语义，见 §D8.2 矩阵）。
//!
//! ## P1 hook-snap（装载期脚本快照）
//!
//! [`snapshot_hook_scripts`]：装载期把 Command spec 的**脚本文件 argv** 复制进
//! 会话私有目录（[`default_hook_snapshot_root`]，`~/.config/neotrix/hook-snapshots/`），
//! 此后 fire 永远跑副本——原脚本在会话中途被改写（prompt 注入的 agent 有仓写
//! 权限）不影响行为；缺失/不可读 ⇒ fail-closed（毒化 argv，fire 走失败⇒Silent，
//! ⛔ 不改跑原路径）。原脚本所在目录经 [`HOOK_SCRIPT_DIR_ENV`] 注入被执行 hook。
//! 接线点＝两消费者装载后调用：`bin/nt_neocode.rs::load_rules_config` 与
//! `nt_tui_app::run_tui_session`（R-P79）。
//!
//! ## 为什么在 lib（而不是 bin）
//!
//! TUI 四事件（SessionStart/End、UserPromptSubmit、Stop）发生在
//! `l1_action::nt_tui_app` 环内 ⇒ 执行器必须可自 lib 调用；bin 与 TUI 共用同一实现
//! （禁双实现）。前端 PreToolUse 三门站点（`bin/nt_neocode.rs`）改调本模块。
//!
//! ## 边界
//!
//! - **不打印**：notes/rows 交调用方呈现（TUI 占屏时 epxlint 会毁画面）。
//! - **不取时钟**：记账行 `ts_ms` 由调用方喂（纯可测）。
//! - MCP 注册表基（`<dir>/mcp.json`）由调用方注入（测试喂临时目录，
//!   不碰真 `$HOME`）；缺省助手上 [`default_mcp_data_dir`]。
//! - `#![forbid(unsafe_code)]` 全仓律；生产段无 `unwrap/expect/panic`。

use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStderr, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use nt_neocode_rules::{
    effective_timeout_ms, event_has_tool_context, event_timeout_cap_ms, interpolate_env_vars,
    interpolate_tool_input, session_start_launch_skips_mcp, AsyncMode, FireVerdict, HookDecision,
    HookDelivery, HookEvent, HookFireRow, HookHandlerSpec,
};

use crate::nt_mcp_stdio_session::{load_mcp_servers, McpStdioSession};

/// 单次 handler 执行的结果（决策＋结论＋诊断行）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookRun {
    /// 决策（解析失败/失败/超时 = `Silent`，v1 同律：沉默≠批准）。
    pub decision: HookDecision,
    /// 结论（记账行用；区分 Silent/Failed/Timeout）。
    pub verdict: FireVerdict,
    /// 诊断行（失败/超时/坏输出；调用方决定打印；None＝无噪声）。
    pub note: Option<String>,
}

/// `if` 求值的工具上下文（仅 Pre/PostToolUse 有）。
#[derive(Clone, Copy, Debug)]
pub struct HookToolCtx<'a> {
    pub tool: &'a str,
    pub tool_args: &'a str,
}

/// 发射环境（记账时钟＋MCP 注册表基）。
#[derive(Debug)]
pub struct HookFireEnv<'a> {
    /// MCP 注册表基（`<dir>/mcp.json` 所在；与 neocode.toml 同基）。
    pub mcp_data_dir: &'a Path,
    /// 墙钟毫秒（记账行；调用方喂）。
    pub now_ms: u64,
}

/// deny 指认（阻断类事件由调用方转成用户可见拒绝）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookDeny {
    /// `{matcher}@{cmd0|url|server:tool}`。
    pub handler_id: String,
    pub reason: String,
}

/// 一次 `fire_hooks` 的产出（全部纯数据；呈现归调用方）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FireOutcome {
    /// 记账行（含跳过类；顺序＝发射序）。
    pub rows: Vec<HookFireRow>,
    /// 人读注记（managed 跳过／mcp launch 跳过／共享预算耗尽／失败诊断）。
    pub notes: Vec<String>,
    /// 首个 deny（无 deny＝None；阻断语义见 [`fire_hooks`] 文档）。
    pub denied: Option<HookDeny>,
}

/// 缺省 MCP 注册表基（`~/.config/neotrix`，与 neocode.toml 同基；§D8.5）。
pub fn default_mcp_data_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".config")
        .join("neotrix")
}

/// 墙钟毫秒（记账行 ts；失败回 0，不 panic）——bin／TUI 共用单源。
pub fn now_unix_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// requirements 文件路径（`~/.config/neotrix/requirements.toml`——与
/// `neocode` bin `default_requirements_path` 同源）。
pub fn default_requirements_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".config")
        .join("neotrix")
        .join("requirements.toml")
}

/// 托管令生效值（requirements 侧读取；缺文件即 false）——与 `neocode` bin
/// `managed_only_effective` 同语义（bin 侧已改为委派本函数；TUI 宿主 ntcode
/// 同读，单源防漂移）。
pub fn managed_only_from_requirements() -> bool {
    let req_set = std::fs::read_to_string(default_requirements_path())
        .map(|t| nt_neocode_rules::parse_requirements_flag(&t))
        .unwrap_or(false);
    nt_neocode_rules::managed_hooks_only_effective(req_set, false)
}

// ============================================================================
// P1 hook-snap：装载期脚本快照（防「装载后被篡改执行」）
// ============================================================================

/// 快照根（会话私有）：`~/.config/neotrix/hook-snapshots/<pid>-<ms>/`。
///
/// 与 [`default_mcp_data_dir`] 同基（`~/.config/neotrix`）；`<pid>-<ms>` 即
/// 会话标识（同进程重复装载也各得独立目录，不互相覆盖）。HOME 解析失败 ⇒
/// 退 `temp_dir()`——⛔ 不退相对路径（相对路径会落进当次 cwd，即仓库内）。
pub fn default_hook_snapshot_root() -> PathBuf {
    let base = dirs::home_dir()
        .map(|h| h.join(".config").join("neotrix"))
        .unwrap_or_else(|| std::env::temp_dir().join("neotrix"));
    // shortcut: 快照目录无 GC（每次装载一个 <pid>-<ms> 目录，单文件脚本量级小）
    // ——若观察到磁盘膨胀再加保留策略/清理钩子。
    base.join("hook-snapshots")
        .join(format!("{}-{}", std::process::id(), now_unix_millis()))
}

/// 原脚本所在目录的注入变量名（fire 期由 argv 旁车反查，见 [`snapshot_hook_scripts`]）。
pub const HOOK_SCRIPT_DIR_ENV: &str = "NEOTRIX_HOOK_SCRIPT_DIR";

/// 副本旁车（`<copy>.origin`）首行标记——防把 cwd 里恰巧同名的文件读成旁车。
const SNAPSHOT_ORIGIN_MARKER: &str = "neotrix-hook-snapshot-origin-v1";

/// 视为「脚本」的扩展名（小写比较）。为何是白名单而不是「存在即复制」：
/// 见 [`snapshot_hook_scripts`] 文档「哪些 argv 元素算脚本文件」。
const SCRIPT_EXTS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "fish",
    "ksh",
    "dash",
    "py",
    "rb",
    "pl",
    "php",
    "lua",
    "js",
    "mjs",
    "cjs",
    "ts",
    "tsx",
    "ps1",
    "scpt",
    "applescript",
];

/// 「解释器」命令（只有它们的 `argv[1..]` 才可能是脚本位）。非解释器命令的
/// `.py/.ts/.sh` 参数一律视为**数据**（`pytest test_x.py` / `prettier --write a.ts`
/// / `git diff -- a.sh`）——F2 阻塞修复：复制换路径会静默改坏工具语义。
/// shortcut: 白名单式；`env bash x.sh` 这类间接形态不在内（宁可漏保护，不误伤）。
const INTERPRETER_BASENAMES: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "dash",
    "ksh",
    "fish",
    "python",
    "python2",
    "python3",
    "node",
    "ruby",
    "perl",
    "php",
    "lua",
    "pwsh",
    "powershell",
    "osascript",
];

/// 装载期快照失败哨兵（进程内）：毒路径 → 已登记。
/// fire 期命中即按失败处理（⛔ 不 spawn）——防同用户 home 写权限**预置**毒路径
/// 后被当成可执行脚本（F3）。边界：跨进程不共享（hooks 装载与发射同进程）。
static FAILED_SNAPSHOTS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

fn mark_snapshot_failed(dead: &Path) {
    let set = FAILED_SNAPSHOTS.get_or_init(|| Mutex::new(HashSet::new()));
    if let Ok(mut g) = set.lock() {
        g.insert(dead.to_string_lossy().into_owned());
    }
}

/// 命令任一 argv 元素命中失败哨兵 ⇒ 返回该毒路径（fire 走 `failed` 语义）。
fn failed_snapshot_note(cmd: &[String]) -> Option<String> {
    let set = FAILED_SNAPSHOTS.get()?;
    let g = set.lock().ok()?;
    cmd.iter().find(|a| g.contains(a.as_str())).cloned()
}

/// 解释器命令判定（取 basename，忽略 `.exe`）。
fn is_interpreter_command(argv0: &str) -> bool {
    let base = Path::new(argv0)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(argv0);
    let lower = base.to_ascii_lowercase();
    let lower = lower.strip_suffix(".exe").unwrap_or(&lower);
    INTERPRETER_BASENAMES.contains(&lower)
}

/// argv 元素的脚本判定结果。
enum ScriptClass {
    /// 非脚本候选（缺省＝不改动）。
    Untouched,
    /// 脚本文件（已绝对化/解引用）⇒ 快照。
    Snapshot(PathBuf),
    /// 显式路径形态的脚本引用但缺失 ⇒ fail-closed 置毒（附原因）。
    Poison(String),
}

/// 装载期脚本快照（P1）：就地把每个 Command spec argv 里的**脚本文件元素**
/// 替换为会话私有目录（`root`）中的字节副本；此后 fire 永远跑副本——原路径
/// 再被改写不影响行为。返回装载注记（调用方原样打印/入实录）。
///
/// # 哪些 argv 元素算「脚本文件」（启发式；保守，选择理由）
///
/// - `argv[0]`（**直调面**：`Command::new(argv[0])`）：须 **路径形态（含 `/`）**
///   且是常规文件且首两字节 `#!`（shebang）⇒ 快照。含 `/` 门槛防「cwd 恰好
///   有同名文件」劫持 PATH 解析（`["bash", …]` 里的 `bash` 走 PATH，不属 cwd
///   文件）；shebang 门槛把 `/bin/sh`、`/bin/echo` 这类**二进制解释器/工具**
///   排除（复制它们既无意义又巨大）。副本**补 owner 可执行位**——直调必须有
///   +x，快照目录 0700 私有，不外泄。
/// - `argv[1..]`（**解释器脚本位**，如 `["bash", "/p/hook.sh"]`）：元素是常规
///   文件且（扩展名 ∈ [`SCRIPT_EXTS`] **或** shebang）⇒ 快照。⛔ 不用「存在即
///   复制」：那会把 `["cargo", "fmt", "src/lib.rs"]` 这类**文件参数**复制到仓外
///   执行，行为直接被改坏（回归面最大的正是它们）。
/// - 空串、`-` 开头（flag——复制会把 flag 变绝对路径而失旗标语义）、目录/fifo
///   等非常规文件：不动。
/// - 显式路径形态（`/`、`./`、`../` 开头）却**缺失**且扩展名像脚本 ⇒
///   **fail-closed**：替换为永不创建的毒路径，fire 时走既有失败语义
///   （spawn/解释器报错 ⇒ 非零退出/启动失败 ⇒ `failed(...)` ⇒ Silent），装载
///   注记说明；⛔ 不改跑原路径、⛔ 不静默跳过——被删的脚本不允许被事后植入的
///   同名文件顶替。
/// - 已在我方快照内的元素（旁车标记可读）＝幂等跳过（重复装载不叠副本）。
///
/// # 边界（诚实声明）
///
/// - 相对路径以**装载期 cwd** 解析；副本恒为绝对路径（fire 期 cwd 漂移不误伤）。
/// - 多脚本 spec 只把**首个**命中脚本的原目录经 [`HOOK_SCRIPT_DIR_ENV`] 暴露
///   （「同目录资源」主用例＝单脚本）。
/// - 多文件脚本（`node hooks/x.js` 里 require 相对模块）会因副本换目录而解析
///   失败——单文件 hook 是主用例；此类脚本应改用 [`HOOK_SCRIPT_DIR_ENV`]。
/// - 无扩展名且无 shebang 的脚本无法识别（宁可漏保护，不误伤普通文件参数）。
pub fn snapshot_hook_scripts(specs: &mut [HookHandlerSpec], root: &Path) -> Vec<String> {
    let mut notes = Vec::new();
    let mut seq: u64 = 0;
    // 懒建：无脚本候选 ⇒ 一个字节都不落盘（「装了什么」可审计）。
    let mut root_state: Option<Result<(), String>> = None;
    for spec in specs.iter_mut() {
        let HookDelivery::Command(argv) = &mut spec.delivery else {
            continue;
        };
        if argv.is_empty() {
            continue;
        }
        let interp_cmd = is_interpreter_command(&argv[0]);
        for i in 0..argv.len() {
            let direct_exec = i == 0;
            let interp_slot = i > 0 && interp_cmd;
            let el = argv[i].clone();
            match classify_script_arg(&el, direct_exec, interp_slot, root) {
                ScriptClass::Untouched => {}
                ScriptClass::Poison(reason) => {
                    let dead = dead_path(root, seq, &el);
                    seq += 1;
                    mark_snapshot_failed(&dead);
                    argv[i] = dead.to_string_lossy().into_owned();
                    notes.push(format!(
                        "⛔ hook 脚本快照 {el:?}：{reason}——该 spec 已置失败态（fire 按失败/Silent；⛔ 不跑原路径）"
                    ));
                }
                ScriptClass::Snapshot(src) => {
                    let copy = root.join(format!("{seq}-{}", basename_of(&el)));
                    seq += 1;
                    let ready = root_state.get_or_insert_with(|| ensure_private_dir(root));
                    if let Err(e) = ready {
                        let dead = dead_path(root, seq, &el);
                        seq += 1;
                        mark_snapshot_failed(&dead);
                        argv[i] = dead.to_string_lossy().into_owned();
                        notes.push(format!(
                            "⛔ hook 脚本快照 {el:?}：快照目录不可用（{e}）——该 spec 已置失败态（fire 按失败/Silent）"
                        ));
                        continue;
                    }
                    match copy_script(&src, &copy) {
                        Ok(_) => {
                            apply_snapshot_mode(&src, &copy, direct_exec);
                            let dir = src
                                .parent()
                                .map(|p| p.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            write_origin_sidecar(&copy, &dir);
                            argv[i] = copy.to_string_lossy().into_owned();
                            notes.push(format!(
                                "hook 脚本快照 {el:?} → {}（装载后一律跑副本；原目录见 ${}）",
                                copy.display(),
                                HOOK_SCRIPT_DIR_ENV
                            ));
                        }
                        Err(e) => {
                            let dead = dead_path(root, seq, &el);
                            seq += 1;
                            mark_snapshot_failed(&dead);
                            argv[i] = dead.to_string_lossy().into_owned();
                            notes.push(format!(
                                "⛔ hook 脚本快照 {el:?}：复制失败（{e}）——该 spec 已置失败态（fire 按失败/Silent，不跑原路径）"
                            ));
                        }
                    }
                }
            }
        }
    }
    notes
}

/// 单元素判定（[`snapshot_hook_scripts`] 的核；规则见其文档）。
// shortcut: 脚本识别＝扩展名白名单∪shebang（免误伤普通文件参数）；无扩展名且
// 无 shebang 的脚本漏保护——见 [`snapshot_hook_scripts`]「边界」；若出现漏保护
// 投诉再扩判据（例如按解释器 argv[0] 推「下一个裸路径是脚本」）。
fn classify_script_arg(el: &str, direct_exec: bool, interp_slot: bool, root: &Path) -> ScriptClass {
    if el.is_empty() || el.starts_with('-') {
        return ScriptClass::Untouched;
    }
    if is_ours_snapshot(el, root) {
        return ScriptClass::Untouched; // 幂等：二次装载不叠副本
    }
    if !direct_exec && !interp_slot {
        // F2：非解释器命令的脚本样参数是数据——不复制、不改路径。
        return ScriptClass::Untouched;
    }
    if direct_exec && !el.contains('/') {
        // 裸词 argv[0]（`bash`、`cargo`）走 PATH 解析——cwd 同名文件不该改变其归属。
        return ScriptClass::Untouched;
    }
    match std::fs::metadata(el) {
        Ok(meta) if meta.is_file() => {
            if direct_exec {
                // 直调面：只认 shebang 脚本；二进制作解释器/工具，复制无意义且巨大。
                if has_shebang(el) {
                    ScriptClass::Snapshot(abs_of(el))
                } else {
                    ScriptClass::Untouched
                }
            } else if has_script_ext(el) || has_shebang(el) {
                // 扩展名先行短路（命中即免开文件读 shebang）。
                ScriptClass::Snapshot(abs_of(el))
            } else {
                ScriptClass::Untouched
            }
        }
        // 非常规文件（目录/fifo/设备）：是参数，不是脚本。
        Ok(_) => ScriptClass::Untouched,
        // 缺失：只有「显式路径形态 ＋ 脚本扩展名」才敢判「这是脚本引用」⇒ fail-closed。
        Err(_) => {
            if is_explicit_path(el) && has_script_ext(el) {
                ScriptClass::Poison("装载期缺失或不可读".to_string())
            } else {
                ScriptClass::Untouched
            }
        }
    }
}

/// 首两字节是否 `#!`（读不到＝false：不可判定就不动）。
fn has_shebang(el: &str) -> bool {
    let mut buf = [0u8; 2];
    match std::fs::File::open(el) {
        Ok(mut f) => f.read_exact(&mut buf).is_ok() && buf == *b"#!",
        Err(_) => false,
    }
}

/// 扩展名是否脚本类（小写比较）。
fn has_script_ext(el: &str) -> bool {
    match Path::new(el).extension().and_then(|e| e.to_str()) {
        Some(ext) => {
            let lower = ext.to_ascii_lowercase();
            SCRIPT_EXTS.contains(&lower.as_str())
        }
        None => false,
    }
}

/// 显式路径形态（绝对或 `./`/`../` 起头）——缺脚本 fail-closed 的前置条件。
fn is_explicit_path(el: &str) -> bool {
    // F3：`a/b.sh`（无 `./`）同样是显式脚本引用——缺失也不得被事后植入顶替。
    el.contains('/') || el.contains('\\')
}

/// 绝对化（优先 canonicalize：解符号链接，供「原目录」取真值；失败退手工拼 cwd）。
fn abs_of(el: &str) -> PathBuf {
    let p = Path::new(el);
    match std::fs::canonicalize(p) {
        Ok(c) => c,
        Err(_) => {
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                std::env::current_dir()
                    .map(|c| c.join(p))
                    .unwrap_or_else(|_| p.to_path_buf())
            }
        }
    }
}

/// 副本命名用 basename（永不落回空；带 `seq-` 前缀已防 `-` 开头）。
fn basename_of(el: &str) -> String {
    Path::new(el)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "script".to_string())
}

/// 毒路径（永不创建）：fire 时 spawn/解释器报错 ⇒ 既有失败语义（failed ⇒ Silent）。
fn dead_path(root: &Path, seq: u64, el: &str) -> PathBuf {
    root.join(format!("{seq}-dead-{}", basename_of(el)))
}

/// 旁车路径（`<copy>.origin`）。
fn origin_sidecar_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(".origin");
    PathBuf::from(s)
}

/// 旁车落盘（best-effort）：内容 `marker\n<原目录>\n`；失败＝env 不注入
/// （fail-soft——脚本仍跑副本，安全面不受影响）。
fn write_origin_sidecar(copy: &Path, dir: &str) {
    let p = origin_sidecar_path(copy);
    if let Err(e) = std::fs::write(&p, format!("{SNAPSHOT_ORIGIN_MARKER}\n{dir}\n")) {
        // fail-soft 是设计（见函数注释），但必须留**观察通道**（silent-failure 门判据：
        // 丢弃 Result 且同函数无 log/eprintln/report ⇒ 判红）。只记录，不改变语义。
        eprintln!(
            "[nt_hook_exec] origin sidecar 写入失败（fail-soft）{}：{e}",
            p.display()
        );
    }
}

/// 是否已在我方快照内（旁车标记可读）——幂等判定。
fn is_ours_snapshot(el: &str, root: &Path) -> bool {
    let p = Path::new(el);
    if !p.starts_with(root) {
        // F1：仓内伪造 `<script>.origin` 不能冒充我方快照（否则永久关掉快照）。
        return false;
    }
    std::fs::read_to_string(origin_sidecar_path(p))
        .map(|t| t.lines().next() == Some(SNAPSHOT_ORIGIN_MARKER))
        .unwrap_or(false)
}

/// 建快照目录并收紧到 0700（best-effort）。
fn ensure_private_dir(dir: &Path) -> Result<(), String> {
    if let Some(parent) = dir.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("建父目录失败 {}：{e}", parent.display()))?;
        }
    }
    #[cfg(unix)]
    let mut b = std::fs::DirBuilder::new();
    // Windows：`mode()` 不存在（cfg 掉）⇒ 若仍声明 `mut` 会触发 `unused_mut`
    // 而 CI 是 `-D warnings`（run-75 check(windows) fresh-build + test(windows) T0 双红）。
    #[cfg(not(unix))]
    let b = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    match b.create(dir) {
        Ok(()) => {}
        // F4：已存在的根（预置/复用）一律拒绝——绝不往不可信目录写副本。
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(format!("目录已存在，拒绝复用：{}", dir.display()));
        }
        Err(e) => return Err(format!("建目录失败 {}：{e}", dir.display())),
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // 显式收紧（umask 可能放宽 DirBuilder 的 mode）。
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("收紧目录权限失败 {}：{e}", dir.display()))?;
    }
    Ok(())
}

/// 复制脚本内容（F4）：`create_new` 防预置顶替；源经 `File::open` 跟随符号链接
/// （复制目标内容而非链接）；初权 0600，随后由 [`apply_snapshot_mode`] 按源收紧/补位。
fn copy_script(src: &Path, dst: &Path) -> Result<(), String> {
    let mut rd =
        std::fs::File::open(src).map_err(|e| format!("打开源失败 {}：{e}", src.display()))?;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut wr = opts
        .open(dst)
        .map_err(|e| format!("创建副本失败 {}：{e}", dst.display()))?;
    std::io::copy(&mut rd, &mut wr).map_err(|e| format!("写副本失败 {}：{e}", dst.display()))?;
    Ok(())
}

/// 副本权限：按源显式复刻（`fs::copy` 已带权限，此处双保险且可测）；
/// 直调面补 owner +x（快照目录 0700 私有，不外泄）。
fn apply_snapshot_mode(src: &Path, copy: &Path, add_exec: bool) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // F4：`&0o777`——剥 setuid/setgid/sticky（副本永不带特殊位）。
        let mut mode = std::fs::metadata(src)
            .map(|m| m.permissions().mode() & 0o777)
            .unwrap_or(0o600);
        if add_exec {
            mode |= 0o100;
        }
        let _ = std::fs::set_permissions(copy, std::fs::Permissions::from_mode(mode));
    }
    #[cfg(not(unix))]
    let _ = (src, copy, add_exec);
}

/// 从 argv 反查「原脚本目录」（fire 期；首个带我方旁车的脚本副本胜）。
fn hook_script_dir_for(cmd: &[String]) -> Option<String> {
    for el in cmd {
        // 副本恒为含 `/` 的绝对路径；裸词（`bash`）与 flag 不做旁车探测。
        if el.is_empty() || el.starts_with('-') || !el.contains('/') {
            continue;
        }
        let text = match std::fs::read_to_string(origin_sidecar_path(Path::new(el))) {
            Ok(t) => t,
            Err(_) => continue,
        };
        let mut lines = text.lines();
        if lines.next() != Some(SNAPSHOT_ORIGIN_MARKER) {
            continue;
        }
        if let Some(d) = lines.next().map(str::trim).filter(|d| !d.is_empty()) {
            return Some(d.to_string());
        }
    }
    None
}

/// 记账行 handler 指认：`{matcher}@{cmd0|url|server:tool}`。
pub fn handler_id(spec: &HookHandlerSpec) -> String {
    let at = match &spec.delivery {
        HookDelivery::Command(argv) => argv.first().map(String::as_str).unwrap_or("?").to_string(),
        HookDelivery::Http { url, .. } => url.clone(),
        HookDelivery::McpTool { server, tool, .. } => format!("{server}:{tool}"),
    };
    format!("{}@{at}", spec.matcher)
}

/// 记账行是否属「已执行」（呈现政策：跳过类由 notes 承载；SkippedIf 静默）。
///
/// 单一呈现政策放 lib，bin/TUI 共用，防两处漂移。
pub fn row_visible(verdict: FireVerdict) -> bool {
    matches!(
        verdict,
        FireVerdict::Allow
            | FireVerdict::Deny
            | FireVerdict::Silent
            | FireVerdict::Failed
            | FireVerdict::Timeout
            | FireVerdict::Launched
    )
}

/// 记账行的一行人读形态（调用方原样打印/入实录）。
pub fn row_line(row: &HookFireRow) -> String {
    format!(
        "hook: {}/{} {} {}ms",
        row.event.name(),
        row.handler_id,
        row.verdict.as_str(),
        row.dur_ms
    )
}

/// 三型 dispatch 执行一次（阻塞；超时上限 `timeout_ms`）。
///
/// - command：argv 直调（无 shell 层），stdin 传事件 JSON，stdout 首行解析；exit 2⇒deny（§D8.12）；
/// - http：POST 事件 JSON（`Content-Type: application/json`；**不跟重定向**）；
/// - mcp_tool：`<mcp_data_dir>/mcp.json` 按名解析 server，`McpStdioSession` 调工具
///   （args＝`input_json` 对象并入 `hook_event`）。
pub fn run_hook(
    delivery: &HookDelivery,
    event_json: &str,
    timeout_ms: u64,
    mcp_data_dir: &Path,
) -> HookRun {
    match delivery {
        HookDelivery::Command(argv) => {
            // F3：装载期失败哨兵先于一切 spawn——预置同名毒路径也绝不执行。
            if let Some(dead) = failed_snapshot_note(argv) {
                return failed(format!(
                    "neocode hook：装载期脚本快照失败（毒路径 {dead}），拒绝执行；⛔ 不跑原路径"
                ));
            }
            run_hook_command(argv, event_json, timeout_ms)
        }
        HookDelivery::Http {
            url,
            headers,
            allowed_env_vars,
        } => run_hook_http(url, headers, allowed_env_vars, event_json, timeout_ms),
        HookDelivery::McpTool {
            server,
            tool,
            input_json,
        } => run_hook_mcp(
            server,
            tool,
            input_json,
            event_json,
            timeout_ms,
            mcp_data_dir,
        ),
    }
}

/// 决策解析（command stdout／http body／mcp 文本共用）：
/// 取**首行** trim；空＝`Silent`。接受两形状——本仓 `{decision:"allow"|"deny",reason?}`
/// 与上游（§D8.12 兼容臂）`hookSpecificOutput.permissionDecision`（allow/deny；
/// ask/defer 未支持⇒按无裁决注记）／顶层 `"decision":"block"`＋`reason`；
/// **deny 优先**（上游 precedence deny＞defer＞ask＞allow）。
/// 未知/坏＝`Silent`＋Failed 结论（v1 语义：坏输出按无裁决继续）。
fn decision_from_bytes(buf: &[u8]) -> HookRun {
    let text = String::from_utf8_lossy(buf);
    let first = text.lines().next().unwrap_or("").trim();
    if first.is_empty() {
        return HookRun {
            decision: HookDecision::Silent,
            verdict: FireVerdict::Silent,
            note: None,
        };
    }
    let v = match serde_json::from_str::<serde_json::Value>(first) {
        Ok(v) => v,
        Err(e) => {
            return HookRun {
                decision: HookDecision::Silent,
                verdict: FireVerdict::Failed,
                note: Some(format!("neocode hook：输出非 JSON，按无裁决继续（{e}）")),
            }
        }
    };
    let dec = v.get("decision").and_then(|d| d.as_str());
    let pd = v
        .get("hookSpecificOutput")
        .and_then(|h| h.get("permissionDecision"))
        .and_then(|d| d.as_str());
    if dec == Some("deny") || dec == Some("block") || pd == Some("deny") {
        let reason = if pd == Some("deny") {
            v.get("hookSpecificOutput")
                .and_then(|h| h.get("permissionDecisionReason"))
                .and_then(|r| r.as_str())
                .unwrap_or("hook denied")
                .to_string()
        } else {
            v.get("reason")
                .and_then(|r| r.as_str())
                .unwrap_or("hook denied")
                .to_string()
        };
        return HookRun {
            decision: HookDecision::Deny { reason },
            verdict: FireVerdict::Deny,
            note: None,
        };
    }
    if let Some(p) = pd {
        if p == "ask" || p == "defer" {
            return HookRun {
                decision: HookDecision::Silent,
                verdict: FireVerdict::Failed,
                note: Some(format!(
                    "neocode hook：上游 permissionDecision={p} 未支持，按无裁决继续"
                )),
            };
        }
    }
    if dec == Some("allow") || pd == Some("allow") {
        return HookRun {
            decision: HookDecision::Allow,
            verdict: FireVerdict::Allow,
            note: None,
        };
    }
    HookRun {
        decision: HookDecision::Silent,
        verdict: FireVerdict::Failed,
        note: Some(format!(
            "neocode hook：未知 decision {:?}，按无裁决继续",
            dec.or(pd)
        )),
    }
}

/// 失败形态统一构造（决策恒 `Silent`：OnFailure::Continue 缺省律，v1 同）。
fn failed(note: String) -> HookRun {
    HookRun {
        decision: HookDecision::Silent,
        verdict: FireVerdict::Failed,
        note: Some(note),
    }
}

fn timed_out(note: String) -> HookRun {
    HookRun {
        decision: HookDecision::Silent,
        verdict: FireVerdict::Timeout,
        note: Some(note),
    }
}

/// stderr 首非空行（§D8.12 exit 2 兼容臂的 reason 源；全空＝缺省文案）。
fn stderr_first_line(err: Option<&mut ChildStderr>) -> String {
    let mut buf = Vec::new();
    if let Some(e) = err {
        let _ = e.take(8192).read_to_end(&mut buf);
    }
    String::from_utf8_lossy(&buf)
        .lines()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
        .unwrap_or_else(|| "hook 以 exit 2 阻断（无 stderr 文案）".to_string())
}

/// command 型（v1 `run_hook_command` 迁移；结论细化 Failed/Timeout。
/// §D8.12 兼容臂：exit 2＝上游「阻断」⇒ `Deny`（stderr 首非空行作 reason）；
/// 其余非零：stdout 显式决策照裁决（上游「fields alone decide」），否则无裁决 failed）。
fn run_hook_command(cmd: &[String], event_json: &str, timeout_ms: u64) -> HookRun {
    if cmd.is_empty() {
        return HookRun {
            decision: HookDecision::Silent,
            verdict: FireVerdict::Silent,
            note: None,
        };
    }
    let mut command = std::process::Command::new(&cmd[0]);
    command
        .args(&cmd[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // P1 hook-snap：argv 含装载期快照副本 ⇒ 注入原脚本目录（脚本引用同目录资源用；
    // 未快照的命令不设此变量——非脚本 argv 行为逐字节不变）。
    if let Some(dir) = hook_script_dir_for(cmd) {
        command.env(HOOK_SCRIPT_DIR_ENV, dir);
    }
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => return failed(format!("neocode hook：启动失败 {}：{e}", cmd[0])),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(event_json.as_bytes());
    }
    let mut out_taken = child.stdout.take();
    let mut err_taken = child.stderr.take();
    // 标准库无 wait_timeout（零新增依赖）：5ms 步进轮询，超时即 kill。
    let start = Instant::now();
    let timeout = Duration::from_millis(timeout_ms);
    let status = loop {
        match child.try_wait() {
            Err(e) => {
                let _ = child.kill();
                return failed(format!("neocode hook：等待失败 {}：{e}", cmd[0]));
            }
            Ok(Some(s)) => break s,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return timed_out(format!(
                        "neocode hook：超时 {timeout_ms}ms，已 kill {}",
                        cmd[0]
                    ));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    };
    if status.code() == Some(2) {
        // §D8.12 兼容臂：exit 2＝上游「阻断」⇒ Deny（stderr 首非空行作 reason；
        // 上游：JSON 仍读但不可覆写阻断——本仓决策面下不读等价）。
        return HookRun {
            decision: HookDecision::Deny {
                reason: stderr_first_line(err_taken.as_mut()),
            },
            verdict: FireVerdict::Deny,
            note: None,
        };
    }
    let mut buf = Vec::new();
    if let Some(ref mut out) = out_taken {
        let _ = out.take(65536).read_to_end(&mut buf);
    }
    if !status.success() {
        // 上游律：非零（非 2）退出且 stdout 为显式决策 ⇒ 字段裁决（exit code 被忽略）。
        let parsed = decision_from_bytes(&buf);
        if parsed.decision != HookDecision::Silent {
            return parsed;
        }
        return failed(format!(
            "neocode hook：非零退出 {}（{status}），按无裁决继续",
            cmd[0]
        ));
    }
    decision_from_bytes(&buf)
}

/// http 型（§D8.4）：POST 事件 JSON；2xx body 按决策解析；非 2xx/网络错＝失败；
/// **不跟重定向**（`Policy::none()`，防越权跳转）；body 上限 64KiB 同律。
/// http 型（§D8.4）：请求头值支持 `${VAR}` 插值（v2.1；变量须在
/// `allowed_env_vars` 声明，未声明／未设置＝失败路径 fail-closed）。
fn run_hook_http(
    url: &str,
    headers: &[(String, String)],
    allowed_env_vars: &[String],
    event_json: &str,
    timeout_ms: u64,
) -> HookRun {
    let client = match reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_millis(timeout_ms))
        .build()
    {
        Ok(c) => c,
        Err(e) => return failed(format!("neocode hook：HTTP 客户端构建失败：{e}")),
    };
    let mut req = client
        .post(url)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(event_json.to_string());
    for (k, v) in headers {
        let v = match interpolate_env_vars(v, allowed_env_vars, |n| std::env::var(n).ok()) {
            Ok(s) => s,
            Err(e) => return failed(format!("neocode hook：HTTP header `{k}` 插值失败：{e}")),
        };
        req = req.header(k.as_str(), v.as_str());
    }
    match req.send() {
        Ok(mut resp) if resp.status().is_success() => {
            let mut buf = Vec::new();
            if let Err(e) = resp.by_ref().take(65536).read_to_end(&mut buf) {
                return failed(format!("neocode hook：HTTP 读体失败 {url}：{e}"));
            }
            decision_from_bytes(&buf)
        }
        Ok(resp) => failed(format!(
            "neocode hook：HTTP {}（非 2xx），按无裁决继续 {url}",
            resp.status()
        )),
        Err(e) => failed(format!("neocode hook：HTTP 发送失败 {url}：{e}")),
    }
}

/// C4b（§D8.13）：`input_json` 树内逐字符串代换 `${tool_input.<key>}`（源＝事件
/// payload 的 `tool_input` 对象；规则单源＝`nt_neocode_rules::interpolate_tool_input`）。
/// 任一记号失败即 Err ⇒ 调用方拒发（fail-closed：不留字面量、不静默空串）。
/// 子集与语义（单级键／不重扫替换文本／非本前缀 `${…}` 原文保留）见规则侧头注。
fn substitute_tool_input_args(
    v: &mut serde_json::Value,
    ev: &serde_json::Value,
) -> Result<(), String> {
    match v {
        serde_json::Value::String(s) => {
            let new = interpolate_tool_input(s, |k| {
                ev.get("tool_input")
                    .and_then(|t| t.get(k))
                    .and_then(|x| x.as_str())
                    .map(str::to_string)
            })?;
            *s = new;
            Ok(())
        }
        serde_json::Value::Array(items) => items
            .iter_mut()
            .try_for_each(|it| substitute_tool_input_args(it, ev)),
        serde_json::Value::Object(map) => map
            .values_mut()
            .try_for_each(|it| substitute_tool_input_args(it, ev)),
        _ => Ok(()),
    }
}

/// mcp_tool 型（§D8.5）：注册表按名解析（未登记＝失败，fail-closed 不猜）；
/// args＝`input_json`（须为对象）并入顶层 `hook_event`；结果文本按决策解析；
/// `is_error=true`＝失败路径。
fn run_hook_mcp(
    server: &str,
    tool: &str,
    input_json: &Option<String>,
    event_json: &str,
    timeout_ms: u64,
    data_dir: &Path,
) -> HookRun {
    let servers = match load_mcp_servers(data_dir) {
        Ok(s) => s,
        Err(e) => {
            return failed(format!(
                "neocode hook：mcp.json 读取失败（{}）：{e}",
                data_dir.display()
            ))
        }
    };
    let Some(spec) = servers.iter().find(|s| s.name == server) else {
        return failed(format!(
            "neocode hook：mcp server {server} 未登记（{}/mcp.json）",
            data_dir.display()
        ));
    };
    let mut args: serde_json::Value = match input_json {
        None => serde_json::json!({}),
        Some(s) => match serde_json::from_str::<serde_json::Value>(s) {
            Ok(v @ serde_json::Value::Object(_)) => v,
            Ok(_) => return failed("neocode hook：input_json 非对象，拒发".to_string()),
            Err(e) => return failed(format!("neocode hook：input_json 非 JSON：{e}")),
        },
    };
    let ev: serde_json::Value =
        serde_json::from_str(event_json).unwrap_or_else(|_| serde_json::json!(event_json));
    // C4b（§D8.13）：代换在 `hook_event` 注入**之前**、只作用于 input_json 值
    // （`hook_event` 恒为事件原文）；失败＝拒发（fail-closed，不落字面量）。
    if let Err(e) = substitute_tool_input_args(&mut args, &ev) {
        return failed(format!("neocode hook：{e}"));
    }
    if let Some(obj) = args.as_object_mut() {
        obj.insert("hook_event".to_string(), ev);
    }
    let session =
        McpStdioSession::new(spec.command.clone(), spec.args.clone()).with_timeout_ms(timeout_ms);
    match session.call_tool(tool, &args, None) {
        Ok(r) if !r.is_error => decision_from_bytes(r.text.as_bytes()),
        Ok(r) => failed(format!(
            "neocode hook：mcp {server}:{tool} is_error：{}",
            r.text.lines().next().unwrap_or("").trim()
        )),
        Err(e) => failed(format!("neocode hook：mcp {server}:{tool} 调用失败：{e}")),
    }
}

/// 一组 handler 顺序发射（P0-1 v2 核心；行为表见 §D8.2/§D8.6）。
///
/// 顺序语义：
/// 1. managed-only：整组跳过＋note（v1 同律：配置文件即非托管源）；
/// 2. `if`：仅带工具上下文事件（Pre/PostToolUse）且喂了 [`HookToolCtx`] 才求值——
///    其余情形该 handler 不跑（SkippedIf 行，静默；fail-closed，装载期已注记）；
/// 3. SessionStart + mcp 型 + `session_start_launch_skips_mcp()`：跳过＋note；
/// 4. async（仅 SessionStart 兑现）：后台线程发射，行只记 `Launched`（不等待）；
/// 5. 超时＝`min(spec.timeout_ms, effective_timeout_ms(kind, event))`；
///    SessionEnd 走**共享预算**（`event_timeout_cap_ms` deadline 摊余，耗尽即跳）；
/// 6. deny：PreToolUse／UserPromptSubmit 短断（denied 上抛，调用方转拒绝文案）；
///    其余事件 deny 仅记行（advisory）。
///
/// `event_json` 由调用方按事件构造（payload 形状见 §D8.6）。
pub fn fire_hooks(
    specs: &[HookHandlerSpec],
    event: HookEvent,
    managed_only: bool,
    tool: Option<HookToolCtx<'_>>,
    event_json: &str,
    env: &HookFireEnv<'_>,
) -> FireOutcome {
    let mut out = FireOutcome::default();
    let deny_stops = matches!(event, HookEvent::PreToolUse | HookEvent::UserPromptSubmit);
    let shared_deadline = if event == HookEvent::SessionEnd {
        event_timeout_cap_ms(event).map(|cap| Instant::now() + Duration::from_millis(cap))
    } else {
        None
    };
    for spec in specs {
        let hid = handler_id(spec);
        let row = |dur_ms: u64, verdict: FireVerdict| HookFireRow {
            ts_ms: env.now_ms,
            event,
            handler_id: hid.clone(),
            kind: spec.delivery.kind(),
            dur_ms,
            verdict,
        };
        if managed_only {
            out.notes.push(format!(
                "  note         hook 跳过 {}（managed-only 托管令下非托管源不跑）",
                spec.matcher
            ));
            out.rows.push(row(0, FireVerdict::SkippedManaged));
            continue;
        }
        if let Some(rule) = &spec.if_rule {
            let matched = match tool {
                Some(ctx) if event_has_tool_context(event) => rule.matches(ctx.tool, ctx.tool_args),
                _ => false,
            };
            if !matched {
                out.rows.push(row(0, FireVerdict::SkippedIf));
                continue;
            }
        }
        if event == HookEvent::SessionStart
            && matches!(spec.delivery, HookDelivery::McpTool { .. })
            && session_start_launch_skips_mcp()
        {
            out.notes.push(format!(
                "  note         SessionStart 跳过 mcp 型 {}（launch 无 MCP 上下文）",
                spec.matcher
            ));
            out.rows.push(row(0, FireVerdict::SkippedMcpLaunch));
            continue;
        }
        let base = spec
            .timeout_ms
            .unwrap_or(u64::MAX)
            .min(effective_timeout_ms(spec.delivery.kind(), event));
        let timeout = match shared_deadline {
            Some(deadline) => {
                let remain = deadline.saturating_duration_since(Instant::now());
                base.min(remain.as_millis() as u64)
            }
            None => base,
        };
        if shared_deadline.is_some() && timeout == 0 {
            out.notes.push(format!(
                "  note         SessionEnd 共享预算耗尽，跳过 {}（1.5s 上限）",
                spec.matcher
            ));
            out.rows.push(row(0, FireVerdict::Timeout));
            continue;
        }
        if spec.async_mode == AsyncMode::Async && event == HookEvent::SessionStart {
            let delivery = spec.delivery.clone();
            let ej = event_json.to_string();
            let dir = env.mcp_data_dir.to_path_buf();
            std::thread::spawn(move || {
                let _ = run_hook(&delivery, &ej, timeout, &dir);
            });
            out.rows.push(row(0, FireVerdict::Launched));
            continue;
        }
        let started = Instant::now();
        let run = run_hook(&spec.delivery, event_json, timeout, env.mcp_data_dir);
        let dur_ms = started.elapsed().as_millis() as u64;
        if let Some(n) = &run.note {
            out.notes.push(n.clone());
        }
        out.rows.push(row(dur_ms, run.verdict));
        if let HookDecision::Deny { reason } = run.decision {
            if out.denied.is_none() {
                out.denied = Some(HookDeny {
                    handler_id: hid,
                    reason,
                });
            }
            if deny_stops {
                break;
            }
        }
    }
    out
}

// ============================================================================
// 测试（真进程/假服务器；不碰真 $HOME）
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "nt_hook_exec_test_{}_{}_{}_{name}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
            SEQ.fetch_add(1, Ordering::SeqCst),
        ));
        std::fs::create_dir_all(&d).expect("tmp dir");
        d
    }

    fn spec_cmd(event: HookEvent, argv: &[&str]) -> HookHandlerSpec {
        HookHandlerSpec {
            event,
            matcher: "*".to_string(),
            if_rule: None,
            delivery: HookDelivery::Command(argv.iter().map(|s| s.to_string()).collect()),
            timeout_ms: None,
            async_mode: AsyncMode::Sync,
        }
    }

    fn env_at(dir: &Path) -> HookFireEnv<'_> {
        HookFireEnv {
            mcp_data_dir: dir,
            now_ms: 1_700_000_000_000,
        }
    }

    /// 测试用 POSIX 工具解析：unix 走 `/bin/<name>`；**Windows 无 `/bin`**，
    /// 走 runner/开发机预装的 Git Bash `usr/bin/<name>.exe`（缺失再回退 PATH 名）。
    ///
    /// ⛔ 不要在会执行的测试里硬编码 `/bin/*`：run-76 实测 Windows 上 16 条
    /// hook 测试因「program not found ⇒ failed 裁决」判红（test ledger 阻断）。
    fn posix_tool(name: &str) -> String {
        let unix = format!("/bin/{name}");
        if Path::new(&unix).is_file() {
            return unix;
        }
        for root in [
            r"C:\Program Files\Git\usr\bin",
            r"C:\Program Files\Git\bin",
            r"C:\Program Files (x86)\Git\usr\bin",
        ] {
            let p = format!(r"{root}\{name}.exe");
            if Path::new(&p).is_file() {
                return p;
            }
        }
        name.to_string()
    }

    /// 把 argv 里的 `/bin/<x>` 元素归一为当前平台可执行路径（其余原样）。
    ///
    /// ⛔ **只在 Windows 改写**：unix 上 `/bin/*` 本就存在，改走 `posix_tool`
    /// 会把不存在的夹具路径（如 `/bin/a`）静默降级成裸名，改变用例语义。
    fn normalize_posix_argv(argv: &[&str]) -> Vec<String> {
        argv.iter()
            .map(|a| {
                if cfg!(windows) {
                    if let Some(name) = a.strip_prefix("/bin/") {
                        return posix_tool(name);
                    }
                }
                (*a).to_string()
            })
            .collect()
    }

    /// 同 [`spec_cmd`]，但把 `/bin/<x>` 归一为当前平台可执行路径。
    ///
    /// ⛔ 只给**会真正执行**的用例用：`snapshot_*` 断言 argv 原样
    /// （`/bin/cat <data>` 这类「文件参数不得被复制」），归一化会改变其语义。
    fn spec_cmd_exec(event: HookEvent, argv: &[&str]) -> HookHandlerSpec {
        let owned = normalize_posix_argv(argv);
        let refs: Vec<&str> = owned.iter().map(|s| s.as_str()).collect();
        spec_cmd(event, &refs)
    }

    fn run_cmd(event_json: &str, argv: &[&str], timeout_ms: u64) -> HookRun {
        let dir = tmp_dir("cmd");
        run_hook(
            &HookDelivery::Command(normalize_posix_argv(argv)),
            event_json,
            timeout_ms,
            &dir,
        )
    }

    // ---- command 型 ----

    #[test]
    fn command_parses_deny_allow_and_silent() {
        let deny = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"decision":"deny","reason":"nope"}'"#,
            ],
            2000,
        );
        assert_eq!(
            deny.decision,
            HookDecision::Deny {
                reason: "nope".to_string()
            }
        );
        assert_eq!(deny.verdict, FireVerdict::Deny);
        let allow = run_cmd(
            "{}",
            &["/bin/sh", "-c", r#"printf '%s\n' '{"decision":"allow"}'"#],
            2000,
        );
        assert_eq!(allow.decision, HookDecision::Allow);
        assert_eq!(allow.verdict, FireVerdict::Allow);
        let silent = run_cmd("{}", &["/bin/echo", ""], 2000);
        assert_eq!(silent.decision, HookDecision::Silent);
        assert_eq!(silent.verdict, FireVerdict::Silent);
        assert!(silent.note.is_none(), "静默无噪声");
    }

    #[test]
    fn command_failure_and_timeout_verdicts() {
        let bad_exit = run_cmd("{}", &["/bin/sh", "-c", "exit 1"], 2000);
        assert_eq!(bad_exit.decision, HookDecision::Silent, "失败＝无裁决");
        assert_eq!(bad_exit.verdict, FireVerdict::Failed);
        assert!(bad_exit.note.as_deref().unwrap_or("").contains("非零退出"));
        let bad_json = run_cmd("{}", &["/bin/echo", "not-json"], 2000);
        assert_eq!(bad_json.verdict, FireVerdict::Failed, "坏输出=Faild 结论");
        let to = run_cmd("{}", &["/bin/sleep", "5"], 120);
        assert_eq!(to.verdict, FireVerdict::Timeout);
        assert!(to.note.as_deref().unwrap_or("").contains("超时"));
    }

    // ---- 上游兼容臂（exit 2／决策双形状，§D8.12）----

    #[test]
    fn command_exit2_maps_to_deny_with_stderr_reason() {
        let d = run_cmd(
            "{}",
            &["/bin/sh", "-c", "echo blocked-by-t2 >&2; exit 2"],
            2000,
        );
        assert_eq!(
            d.decision,
            HookDecision::Deny {
                reason: "blocked-by-t2".to_string()
            }
        );
        assert_eq!(d.verdict, FireVerdict::Deny);
    }

    #[test]
    fn command_exit2_maps_to_deny_default_reason() {
        let d = run_cmd("{}", &["/bin/sh", "-c", "exit 2"], 2000);
        assert_eq!(d.verdict, FireVerdict::Deny);
        match d.decision {
            HookDecision::Deny { reason } => {
                assert!(reason.contains("exit 2"), "缺省文案应含 exit 2：{reason}")
            }
            other => panic!("exit 2 应映射 Deny，得 {other:?}"),
        }
    }

    #[test]
    fn command_upstream_pretooluse_shape_parsed() {
        let deny = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"no-cc"}}'"#,
            ],
            2000,
        );
        assert_eq!(
            deny.decision,
            HookDecision::Deny {
                reason: "no-cc".to_string()
            }
        );
        assert_eq!(deny.verdict, FireVerdict::Deny);
        let allow = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow"}}'"#,
            ],
            2000,
        );
        assert_eq!(allow.decision, HookDecision::Allow);
        assert_eq!(allow.verdict, FireVerdict::Allow);
    }

    #[test]
    fn command_upstream_block_shape_parsed() {
        let d = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"decision":"block","reason":"stop-it"}'"#,
            ],
            2000,
        );
        assert_eq!(
            d.decision,
            HookDecision::Deny {
                reason: "stop-it".to_string()
            }
        );
        assert_eq!(d.verdict, FireVerdict::Deny);
    }

    #[test]
    fn command_upstream_ask_defer_unsupported() {
        let ask = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"hookSpecificOutput":{"permissionDecision":"ask","permissionDecisionReason":"pls"}}'"#,
            ],
            2000,
        );
        assert_eq!(ask.decision, HookDecision::Silent);
        assert_eq!(ask.verdict, FireVerdict::Failed);
        assert!(
            ask.note.as_deref().unwrap_or("").contains("未支持"),
            "ask 应注记未支持：{:?}",
            ask.note
        );
        let defer = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"hookSpecificOutput":{"permissionDecision":"defer"}}'"#,
            ],
            2000,
        );
        assert_eq!(defer.verdict, FireVerdict::Failed);
        assert!(
            defer.note.as_deref().unwrap_or("").contains("未支持"),
            "defer 应注记未支持：{:?}",
            defer.note
        );
    }

    /// deny 优先合并（上游 precedence deny＞…＞allow）：同帧 allow＋pd deny ⇒ Deny。
    #[test]
    fn command_deny_priority_across_shapes() {
        let d = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"decision":"allow","hookSpecificOutput":{"permissionDecision":"deny","permissionDecisionReason":"d2"}}'"#,
            ],
            2000,
        );
        assert_eq!(
            d.decision,
            HookDecision::Deny {
                reason: "d2".to_string()
            }
        );
        assert_eq!(d.verdict, FireVerdict::Deny);
    }

    /// 上游「fields alone decide」：非 0 非 2 退出＋显式决策 JSON ⇒ 照裁决。
    #[test]
    fn command_exit1_with_deny_json_still_denies() {
        let d = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"decision":"deny","reason":"r1"}'; exit 1"#,
            ],
            2000,
        );
        assert_eq!(
            d.decision,
            HookDecision::Deny {
                reason: "r1".to_string()
            }
        );
        assert_eq!(d.verdict, FireVerdict::Deny);
    }

    // ---- http 型 ----

    fn http_resp(status: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    /// 起一个只服务一次请求的假 HTTP 服务器，返回端口与 join 句柄。
    fn serve_once(resp: String) -> (u16, std::thread::JoinHandle<()>) {
        let l = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = l.local_addr().expect("addr").port();
        let h = std::thread::spawn(move || {
            if let Ok((mut sock, _)) = l.accept() {
                let mut buf = [0u8; 8192];
                let _ = sock.read(&mut buf);
                let _ = sock.write_all(resp.as_bytes());
            }
        });
        (port, h)
    }

    fn run_http(url: &str, timeout_ms: u64) -> HookRun {
        let dir = tmp_dir("http");
        run_hook(
            &HookDelivery::Http {
                url: url.to_string(),
                headers: vec![],
                allowed_env_vars: vec![],
            },
            r#"{"event":"PostToolUse","tool":"Run"}"#,
            timeout_ms,
            &dir,
        )
    }

    #[test]
    fn http_2xx_body_parsed_as_decision() {
        // ★ 变异探针：摘 body 解析（恒 Silent）⇒ 本测红。
        let (port, h) = serve_once(http_resp("200 OK", r#"{"decision":"deny","reason":"h"}"#));
        let r = run_http(&format!("http://127.0.0.1:{port}/x"), 3000);
        assert_eq!(
            r.decision,
            HookDecision::Deny {
                reason: "h".to_string()
            }
        );
        assert_eq!(r.verdict, FireVerdict::Deny);
        let _ = h.join();
        let (port2, h2) = serve_once(http_resp("200 OK", ""));
        let r2 = run_http(&format!("http://127.0.0.1:{port2}/x"), 3000);
        assert_eq!(r2.decision, HookDecision::Silent, "空 body＝Silent");
        assert_eq!(r2.verdict, FireVerdict::Silent);
        let _ = h2.join();
    }

    #[test]
    fn http_non_2xx_is_failure() {
        // ★ 变异探针：非 2xx 改判成功 ⇒ 本测红。
        let (port, h) = serve_once(http_resp("500 Internal Server Error", "boom"));
        let r = run_http(&format!("http://127.0.0.1:{port}/x"), 3000);
        assert_eq!(r.decision, HookDecision::Silent);
        assert_eq!(r.verdict, FireVerdict::Failed);
        let _ = h.join();
    }

    #[test]
    fn http_does_not_follow_redirect() {
        // ★ 变异探针：改回默认重定向策略 ⇒ 302 被跟随 ⇒ sink 收到连接 ⇒ 本测红。
        let sink = TcpListener::bind("127.0.0.1:0").expect("bind");
        let sink_port = sink.local_addr().expect("addr").port();
        sink.set_nonblocking(true).expect("nonblocking");
        let resp = format!(
            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{sink_port}/next\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let (port, h) = serve_once(resp);
        let r = run_http(&format!("http://127.0.0.1:{port}/x"), 3000);
        assert_eq!(r.verdict, FireVerdict::Failed, "302 即非 2xx ⇒ 失败路径");
        let _ = h.join();
        std::thread::sleep(Duration::from_millis(250));
        let followed = match sink.accept() {
            Ok(_) => true,
            Err(_) => false,
        };
        assert!(!followed, "重定向不得被跟随（sink 不应收到连接）");
    }

    /// 同 [`serve_once`]，但把收到的请求原文回传（头断言用）。
    fn serve_once_capture(resp: String) -> (u16, std::thread::JoinHandle<String>) {
        let l = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = l.local_addr().expect("addr").port();
        let h = std::thread::spawn(move || {
            let mut out = String::new();
            if let Ok((mut sock, _)) = l.accept() {
                let mut buf = [0u8; 8192];
                if let Ok(n) = sock.read(&mut buf) {
                    out = String::from_utf8_lossy(&buf[..n]).into_owned();
                }
                let _ = sock.write_all(resp.as_bytes());
            }
            out
        });
        (port, h)
    }

    #[test]
    fn http_header_env_interpolation_and_fail_closed() {
        // ★ 变异探针：插值改恒传原样／白名单校验摘除 ⇒ 本测红。
        let home = std::env::var("HOME").expect("HOME 须在测试环境存在");
        let dir = tmp_dir("http_env");
        let (port, h) = serve_once_capture(http_resp("200 OK", ""));
        let r = run_hook(
            &HookDelivery::Http {
                url: format!("http://127.0.0.1:{port}/x"),
                headers: vec![("X-Home".to_string(), "at ${HOME}".to_string())],
                allowed_env_vars: vec!["HOME".to_string()],
            },
            r#"{"event":"PostToolUse"}"#,
            3000,
            &dir,
        );
        let req = h.join().expect("join");
        assert_eq!(r.verdict, FireVerdict::Silent, "空 body＝Silent：{r:?}");
        let low = req.to_lowercase();
        assert!(
            low.contains(&format!("x-home: at {}", home.to_lowercase())),
            "请求头上须见插值结果（非字面量）：{req}"
        );
        // 未声明：拒（先于发送）。
        let r2 = run_hook(
            &HookDelivery::Http {
                url: "http://127.0.0.1:9/x".to_string(),
                headers: vec![("A".to_string(), "${PATH}".to_string())],
                allowed_env_vars: vec![],
            },
            "{}",
            300,
            &dir,
        );
        assert_eq!(r2.verdict, FireVerdict::Failed);
        assert!(
            r2.note
                .as_deref()
                .unwrap_or("")
                .contains("未在 allowed_env_vars"),
            "{r2:?}"
        );
        // 声明但环境无值：拒。
        let r3 = run_hook(
            &HookDelivery::Http {
                url: "http://127.0.0.1:9/x".to_string(),
                headers: vec![("A".to_string(), "${NEOTRIX_T14_UNSET}".to_string())],
                allowed_env_vars: vec!["NEOTRIX_T14_UNSET".to_string()],
            },
            "{}",
            300,
            &dir,
        );
        assert_eq!(r3.verdict, FireVerdict::Failed);
        assert!(
            r3.note.as_deref().unwrap_or("").contains("未设置"),
            "{r3:?}"
        );
    }

    // ---- mcp 型 ----

    const FAKE_MCP: &str = r#"#!/usr/bin/env bash
# 伪造 MCP stdio 服务器（hooks 版）：initialize → tools/call。
while IFS= read -r line; do
  case "$line" in
    *'"method":"initialize"'*)
      printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2024-11-05","capabilities":{},"serverInfo":{"name":"fake","version":"0"}}}'
      ;;
    *'"method":"tools/call"'*)
      # 收到的原始请求行落盘（$0＝本脚本路径）——测试据此断言「参数精确送达」；
      # 应答仍是静态 allow（decision 解析对 allow 丢弃 reason，见 decision_from_bytes）。
      printf '%s\n' "$line" >> "$(dirname "$0")/received.jsonl"
      printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"{\"decision\":\"allow\",\"reason\":\"args-echo\"}"}],"isError":false}}'
      ;;
  esac
done
"#;

    /// ⭐ 2026-10-20：调用方不要自己拼 JSON 字符串。Windows 的 bash 路径是
    /// `C:\Program Files\...`，直接塞进 `"command":"{}"` 会产出非法转义
    /// （`\P`）⇒ `mcp.json` 解析失败；run-77 实测 3 条 mcp 测试因此判红。
    /// 交给 serde_json 转义。
    fn write_mcp_json(dir: &Path, servers: serde_json::Value) {
        let doc = serde_json::json!({ "servers": servers });
        std::fs::write(
            dir.join("mcp.json"),
            serde_json::to_string(&doc).expect("serialize mcp.json"),
        )
        .expect("write mcp.json");
    }

    fn bash_path() -> String {
        // 2026-10-20：统一走 posix_tool（Windows 无 `/bin/bash`，回退 PATH
        // 时 runner 的 bash 不在 PATH ⇒ 曾使 3 条 mcp 测试在 Windows 判红）。
        posix_tool("bash")
    }

    fn write_fake_script(dir: &Path) -> String {
        let p = dir.join("fake-mcp.sh");
        std::fs::write(&p, FAKE_MCP).expect("write script");
        p.to_string_lossy().to_string()
    }

    fn run_mcp(delivery: &HookDelivery, dir: &Path, timeout_ms: u64) -> HookRun {
        run_hook(delivery, r#"{"event":"SessionEnd"}"#, timeout_ms, dir)
    }

    #[test]
    fn mcp_resolves_server_by_name_and_injects_event() {
        // ★ 变异探针：改为取首条 server ⇒ 双 server 测红（names 不同）。
        let dir = tmp_dir("mcp");
        let script = write_fake_script(&dir);
        write_mcp_json(
            &dir,
            serde_json::json!([
                {"name": "other", "command": "/bin/false"},
                {"name": "ops", "command": bash_path(), "args": [script]},
            ]),
        );
        let r = run_mcp(
            &HookDelivery::McpTool {
                server: "ops".to_string(),
                tool: "notify".to_string(),
                input_json: Some(r#"{"level":"info"}"#.to_string()),
            },
            &dir,
            5000,
        );
        assert_eq!(
            r.decision,
            HookDecision::Allow,
            "按名解析到 ops（而非首条 other）：{r:?}"
        );
        // 线上取证（假 MCP 落盘的原始请求行）：钉「参数精确送达」＝
        // tool 名 ＋ arguments（input_json ∪ 注入的 hook_event）全对象逐字段。
        let raw = std::fs::read_to_string(dir.join("received.jsonl"))
            .expect("假 MCP 应留下 tools/call 请求记录");
        let call = raw
            .lines()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .find(|v| v["method"] == "tools/call")
            .expect("落盘记录应含 tools/call 帧");
        assert_eq!(
            call["params"]["name"], "notify",
            "tool 名应精确送达：{call}"
        );
        assert_eq!(
            call["params"]["arguments"],
            serde_json::json!({"level": "info", "hook_event": {"event": "SessionEnd"}}),
            "arguments 应＝input_json∪hook_event 全对象：{call}"
        );
    }

    #[test]
    fn mcp_unknown_server_fails_closed() {
        // ★ 变异探针：未登记名改猜/回退默认 ⇒ 本测红。
        let dir = tmp_dir("mcp_unknown");
        let script = write_fake_script(&dir);
        write_mcp_json(
            &dir,
            serde_json::json!([{"name": "ops", "command": bash_path(), "args": [script]}]),
        );
        let r = run_mcp(
            &HookDelivery::McpTool {
                server: "nope".to_string(),
                tool: "notify".to_string(),
                input_json: None,
            },
            &dir,
            5000,
        );
        assert_eq!(r.verdict, FireVerdict::Failed);
        assert!(r.note.as_deref().unwrap_or("").contains("未登记"));
    }

    #[test]
    fn mcp_input_json_must_be_object() {
        let dir = tmp_dir("mcp_badjson");
        let script = write_fake_script(&dir);
        write_mcp_json(
            &dir,
            serde_json::json!([{"name": "ops", "command": bash_path(), "args": [script]}]),
        );
        let bad = run_mcp(
            &HookDelivery::McpTool {
                server: "ops".to_string(),
                tool: "t".to_string(),
                input_json: Some("[1,2]".to_string()),
            },
            &dir,
            5000,
        );
        assert_eq!(bad.verdict, FireVerdict::Failed, "非对象拒发");
    }

    #[test]
    fn mcp_tool_input_substitution_reaches_args_and_fails_closed() {
        // C4b（§D8.13）：`${tool_input.<key>}` → payload tool_input 值（含嵌套）；
        // fail-closed 四态（缺键／未闭合／坏键／事件无 tool_input）＝拒发。
        // ★ 变异探针：fail-closed 改空串 ⇒ 本测红；删对象递归 ⇒ 嵌套断言红。
        let dir = tmp_dir("mcp_subst");
        let script = write_fake_script(&dir);
        write_mcp_json(
            &dir,
            serde_json::json!([{"name": "ops", "command": bash_path(), "args": [script]}]),
        );
        let delivery = |input: &str| HookDelivery::McpTool {
            server: "ops".to_string(),
            tool: "notify".to_string(),
            input_json: Some(input.to_string()),
        };
        let event = r#"{"event":"PreToolUse","tool":"Run","tool_input":{"goal":"do X"}}"#;
        let ok = run_hook(
            &delivery(
                r#"{"text":"goal=${tool_input.goal}","nested":{"deep":"${tool_input.goal}!"}}"#,
            ),
            event,
            5000,
            &dir,
        );
        assert_eq!(ok.verdict, FireVerdict::Allow, "{ok:?}");
        let raw = std::fs::read_to_string(dir.join("received.jsonl")).expect("应发送");
        let call = raw
            .lines()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .find(|v| v["method"] == "tools/call")
            .expect("应有 tools/call 帧");
        assert_eq!(call["params"]["arguments"]["text"], "goal=do X", "{call}");
        assert_eq!(
            call["params"]["arguments"]["nested"]["deep"], "do X!",
            "嵌套对象内记号也须代换：{call}"
        );
        // fail-closed 四态：拒发（无新帧）＋Failed 注记。
        for (input, ev, want) in [
            (r#"{"t":"${tool_input.nope}"}"#, event, "插值失败"),
            (r#"{"t":"${tool_input.goal"}"#, event, "未闭合"),
            (r#"{"t":"${tool_input.a.b}"}"#, event, "非法"),
            (
                r#"{"t":"${tool_input.goal}"}"#,
                r#"{"event":"PreToolUse"}"#,
                "插值失败",
            ),
        ] {
            let r = run_hook(&delivery(input), ev, 5000, &dir);
            assert_eq!(r.verdict, FireVerdict::Failed, "{input} 须拒发：{r:?}");
            assert!(
                r.note.as_deref().unwrap_or("").contains(want),
                "{input} 注记应含 {want}：{r:?}"
            );
        }
        let raw2 = std::fs::read_to_string(dir.join("received.jsonl")).unwrap_or_default();
        assert_eq!(
            raw2.lines()
                .filter(|l| l.contains("\"method\":\"tools/call\""))
                .count(),
            1,
            "fail-closed 不得发送：{raw2}"
        );
    }

    // ---- fire_hooks 语义 ----

    #[test]
    fn fire_deny_stops_and_reports_handler_id() {
        // ★ 变异探针：去掉 deny 短断 ⇒ rows 变 2 条本测红。
        let dir = tmp_dir("fire_deny");
        let specs = vec![
            spec_cmd_exec(
                HookEvent::PreToolUse,
                &[
                    "/bin/sh",
                    "-c",
                    r#"printf '%s\n' '{"decision":"deny","reason":"r1"}'"#,
                ],
            ),
            spec_cmd_exec(HookEvent::PreToolUse, &["/bin/echo", ""]),
        ];
        let out = fire_hooks(
            &specs,
            HookEvent::PreToolUse,
            false,
            Some(HookToolCtx {
                tool: "Exec",
                tool_args: "ls",
            }),
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows.len(), 1, "deny 短断");
        let d = out.denied.expect("deny 上抛");
        assert!(
            d.handler_id.starts_with(&format!("*@{}", posix_tool("sh"))),
            "id：{}",
            d.handler_id
        );
        assert_eq!(d.reason, "r1");
        assert_eq!(out.rows[0].verdict, FireVerdict::Deny);
        assert_eq!(out.rows[0].event, HookEvent::PreToolUse);
    }

    #[test]
    fn fire_advisory_deny_does_not_stop() {
        // ★ 变异探针：把短断扩到所有事件 ⇒ rows 变 1 条本测红（Stop 为 advisory）。
        let dir = tmp_dir("fire_advisory");
        let specs = vec![
            spec_cmd_exec(
                HookEvent::Stop,
                &[
                    "/bin/sh",
                    "-c",
                    r#"printf '%s\n' '{"decision":"deny","reason":"r"}'"#,
                ],
            ),
            spec_cmd_exec(HookEvent::Stop, &["/bin/echo", ""]),
        ];
        let out = fire_hooks(&specs, HookEvent::Stop, false, None, "{}", &env_at(&dir));
        assert_eq!(out.rows.len(), 2, "advisory deny 不短断");
        assert!(out.denied.is_some(), "deny 仍记账");
    }

    #[test]
    fn fire_managed_only_skips_with_note() {
        // ★ 变异探针：managed_only 不跳过 ⇒ rows verdict 非 SkippedManaged 本测红。
        let dir = tmp_dir("fire_managed");
        let specs = vec![spec_cmd(HookEvent::PreToolUse, &["/bin/echo", ""])];
        let out = fire_hooks(
            &specs,
            HookEvent::PreToolUse,
            true,
            Some(HookToolCtx {
                tool: "Exec",
                tool_args: "",
            }),
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows[0].verdict, FireVerdict::SkippedManaged);
        assert!(out.notes[0].contains("managed-only"));
        assert!(out.denied.is_none());
    }

    #[test]
    fn fire_if_rule_only_with_tool_context() {
        // ★ `if` 语义：PreToolUse 有 ctx 时求值（不命中＝SkippedIf 静默）；
        // Stop 配 if（无工具上下文）＝不跑（fail-closed）。
        let dir = tmp_dir("fire_if");
        let mk = |event: HookEvent, hit: bool| {
            let mut s = spec_cmd_exec(
                event,
                &[
                    "/bin/sh",
                    "-c",
                    if hit {
                        r#"printf '%s\n' '{"decision":"allow"}'"#
                    } else {
                        "exit 9"
                    },
                ],
            );
            s.if_rule = Some(nt_neocode_rules::IfRule {
                tool: "Exec".into(),
                args_glob: Some("git *".into()),
            });
            s
        };
        // ctx 不命中 ⇒ SkippedIf（且命令根本没跑：hit=false 的 exit 9 也不见 Failed）。
        let out = fire_hooks(
            &[mk(HookEvent::PreToolUse, false)],
            HookEvent::PreToolUse,
            false,
            Some(HookToolCtx {
                tool: "Exec",
                tool_args: "ls",
            }),
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows[0].verdict, FireVerdict::SkippedIf);
        // ctx 命中 ⇒ 真跑。
        let out2 = fire_hooks(
            &[mk(HookEvent::PreToolUse, true)],
            HookEvent::PreToolUse,
            false,
            Some(HookToolCtx {
                tool: "Exec",
                tool_args: "git status",
            }),
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out2.rows[0].verdict, FireVerdict::Allow);
        // 无工具上下文事件配 if ⇒ 不跑。
        let out3 = fire_hooks(
            &[mk(HookEvent::Stop, true)],
            HookEvent::Stop,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out3.rows[0].verdict, FireVerdict::SkippedIf);
    }

    #[test]
    fn fire_session_start_skips_mcp_launch() {
        // ★ 变异探针：不跳 ⇒ 未登记 server 会走 Failed 而非 SkippedMcpLaunch 本测红。
        let dir = tmp_dir("fire_launch");
        let mut s = spec_cmd(HookEvent::SessionStart, &["/bin/echo", ""]);
        s.delivery = HookDelivery::McpTool {
            server: "ghost".to_string(),
            tool: "t".to_string(),
            input_json: None,
        };
        let out = fire_hooks(
            &[s],
            HookEvent::SessionStart,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows[0].verdict, FireVerdict::SkippedMcpLaunch);
        assert!(out.notes[0].contains("launch 无 MCP 上下文"));
    }

    #[test]
    fn fire_session_end_shared_budget() {
        // ★ 变异探针：改共享预算为逐条全额 ⇒ 第二条会跑完（Silent）本测红。
        let dir = tmp_dir("fire_budget");
        let specs = vec![
            spec_cmd_exec(HookEvent::SessionEnd, &["/bin/sleep", "1"]),
            spec_cmd_exec(HookEvent::SessionEnd, &["/bin/sleep", "1"]),
        ];
        let started = Instant::now();
        let out = fire_hooks(
            &specs,
            HookEvent::SessionEnd,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        let elapsed = started.elapsed();
        assert_eq!(out.rows.len(), 2);
        assert_eq!(out.rows[0].verdict, FireVerdict::Silent, "第一条应跑完");
        assert_eq!(
            out.rows[1].verdict,
            FireVerdict::Timeout,
            "共享 1.5s：第二条只剩约 0.5s 被 kill"
        );
        assert!(
            out.rows[1].dur_ms < 800,
            "第二条耗时应≈剩余量而非全额（dur={}ms）",
            out.rows[1].dur_ms
        );
        assert!(elapsed < Duration::from_millis(1900), "共享窗内收束");
    }

    #[test]
    fn fire_session_start_async_does_not_block() {
        // ★ 变异探针：async 改同步 ⇒ 本测 elapsed 爆表红。
        let dir = tmp_dir("fire_async");
        let mut s = spec_cmd(HookEvent::SessionStart, &["/bin/sleep", "2"]);
        s.async_mode = AsyncMode::Async;
        let started = Instant::now();
        let out = fire_hooks(
            &[s],
            HookEvent::SessionStart,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        let elapsed = started.elapsed();
        assert_eq!(out.rows[0].verdict, FireVerdict::Launched);
        assert!(
            elapsed < Duration::from_millis(500),
            "async 不挡：{elapsed:?}"
        );
    }

    #[test]
    fn handler_id_and_row_line_shapes() {
        let mut s = spec_cmd(HookEvent::PreToolUse, &["/bin/a", "--x"]);
        assert_eq!(handler_id(&s), "*@/bin/a");
        s.delivery = HookDelivery::Http {
            url: "http://h/x".to_string(),
            headers: vec![],
            allowed_env_vars: vec![],
        };
        assert_eq!(handler_id(&s), "*@http://h/x");
        s.delivery = HookDelivery::McpTool {
            server: "s".to_string(),
            tool: "t".to_string(),
            input_json: None,
        };
        assert_eq!(handler_id(&s), "*@s:t");
        let row = HookFireRow {
            ts_ms: 1,
            event: HookEvent::Stop,
            handler_id: "*@/bin/a".to_string(),
            kind: nt_neocode_rules::HandlerKind::Command,
            dur_ms: 7,
            verdict: FireVerdict::Allow,
        };
        assert_eq!(row_line(&row), "hook: Stop/*@/bin/a allow 7ms");
        // 呈现政策钉死：跳过类走 notes，SkippedIf 静默。
        for v in [
            FireVerdict::Allow,
            FireVerdict::Deny,
            FireVerdict::Silent,
            FireVerdict::Failed,
            FireVerdict::Timeout,
            FireVerdict::Launched,
        ] {
            assert!(row_visible(v), "{v:?} 应可见");
        }
        for v in [
            FireVerdict::SkippedManaged,
            FireVerdict::SkippedIf,
            FireVerdict::SkippedMcpLaunch,
        ] {
            assert!(!row_visible(v), "{v:?} 不应可见（notes/静默承载）");
        }
    }

    // ---- P1 hook-snap：装载期脚本快照 ----

    // 快照语义测试依赖 /bin/sh 真进程 ⇒ 与文件内既有惯例对齐（Windows 不编译）。
    // 生产实现本身跨平台；Windows 形态另由 `cargo check --tests` 覆盖编译面。

    /// 写 +x shebang 脚本（权限位测试与直调用）。
    #[cfg(unix)]
    fn write_exec_script(dir: &Path, name: &str, body: &str) -> String {
        let p = dir.join(name);
        std::fs::write(&p, body).expect("write script");
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("chmod +x");
        }
        p.to_string_lossy().to_string()
    }

    /// 写普通文件（无 +x、无 shebang 的数据/脚本文件）。
    #[cfg(unix)]
    fn write_plain(dir: &Path, name: &str, body: &str) -> String {
        let p = dir.join(name);
        std::fs::write(&p, body).expect("write plain");
        p.to_string_lossy().to_string()
    }

    /// 快照根（**不创建**）：懒建/拒绝复用语义必须在「根不存在」下测。
    #[cfg(unix)]
    fn root_under(name: &str) -> PathBuf {
        tmp_dir(name).join("snap")
    }

    #[cfg(unix)]
    fn argv_of(spec: &HookHandlerSpec) -> Vec<String> {
        match &spec.delivery {
            HookDelivery::Command(a) => a.clone(),
            other => panic!("应为 Command：{other:?}"),
        }
    }

    /// 两态：装载后改写源文件 ⇒ fire 仍按装载时快照跑（副本）；未快照基线会被改。
    #[test]
    #[cfg(unix)]
    fn snapshot_fires_copy_after_source_rewrite() {
        let dir = tmp_dir("snap_rewrite");
        let root = root_under("snap_rewrite_root");
        let script = write_exec_script(
            &dir,
            "hook.sh",
            "#!/bin/sh\nprintf '%s\\n' '{\"decision\":\"allow\"}'\n",
        );
        let mut specs = vec![spec_cmd(
            HookEvent::PreToolUse,
            &["/bin/sh", script.as_str()],
        )];
        let notes = snapshot_hook_scripts(&mut specs, &root);
        assert!(!notes.is_empty(), "应有装载注记：{notes:?}");
        let argv = argv_of(&specs[0]);
        assert_ne!(argv[1], script, "argv[1] 应换成副本：{argv:?}");
        let copy = PathBuf::from(&argv[1]);
        assert!(copy.is_file(), "副本应落盘");
        assert!(copy.starts_with(&root), "副本应在快照根内");
        // 快照目录必须 0700（私有副本，不含他人可读内容）。
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&root)
                .expect("root meta")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o700, "快照目录应为 0700：mode={mode:o}");
        }
        // 篡改源（改判 deny/exit 2）。
        std::fs::write(&script, "#!/bin/sh\necho owned-by-rewrite >&2\nexit 2\n").expect("rewrite");
        // 反证基线：未快照 spec 被改写影响（Deny）⇒ 本测对「没换副本」敏感。
        let raw = vec![spec_cmd(
            HookEvent::PreToolUse,
            &["/bin/sh", script.as_str()],
        )];
        let out_raw = fire_hooks(
            &raw,
            HookEvent::PreToolUse,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        assert_eq!(
            out_raw.rows[0].verdict,
            FireVerdict::Deny,
            "基线应被改写影响"
        );
        // 快照 spec：仍跑装载时内容 ⇒ Allow。
        let out = fire_hooks(
            &specs,
            HookEvent::PreToolUse,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        assert_eq!(
            out.rows[0].verdict,
            FireVerdict::Allow,
            "应跑副本（旧内容）：{out:?}"
        );
    }

    /// F1 死态：源脚本旁伪造 `<script>.origin`（首行 marker）不得让装载判
    /// 「已是我方副本」而跳过快照——旁车只认快照根内的路径。
    #[test]
    #[cfg(unix)]
    fn snapshot_ignores_forged_repo_origin_sidecar() {
        let dir = tmp_dir("snap_forged");
        let root = root_under("snap_forged_root");
        let script = write_exec_script(
            &dir,
            "hook.sh",
            "#!/bin/sh\nprintf '%s\\n' '{\"decision\":\"allow\"}'\n",
        );
        let sidecar = origin_sidecar_path(Path::new(&script));
        std::fs::write(
            &sidecar,
            format!("{SNAPSHOT_ORIGIN_MARKER}\n{}\n", dir.display()),
        )
        .expect("伪造旁车");
        // 三种配置形态里两种可达（相对 cwd 形态不宜在并行测试里 chdir，见报告）。
        let mut specs = vec![
            spec_cmd(HookEvent::PreToolUse, &[script.as_str()]),
            spec_cmd(HookEvent::PreToolUse, &["/bin/sh", script.as_str()]),
        ];
        let notes = snapshot_hook_scripts(&mut specs, &root);
        assert_eq!(notes.len(), 2, "仓内旁车不得让装载判 Untouched：{notes:?}");
        let direct = argv_of(&specs[0]);
        let interp = argv_of(&specs[1]);
        assert_ne!(direct[0], script, "直调形态必须快照：{direct:?}");
        assert_ne!(interp[1], script, "解释器形态必须快照：{interp:?}");
        assert!(PathBuf::from(&direct[0]).starts_with(&root));
        assert!(PathBuf::from(&interp[1]).starts_with(&root));
        // 反证：源被改写后 fire 仍跑副本（Allow）。
        std::fs::write(&script, "#!/bin/sh\necho owned-by-rewrite >&2\nexit 2\n").expect("rewrite");
        let out = fire_hooks(
            &specs,
            HookEvent::PreToolUse,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows.len(), 2);
        for row in &out.rows {
            assert_eq!(row.verdict, FireVerdict::Allow, "应跑装载时副本：{out:?}");
        }
    }

    /// 缺脚本：装载期 fail-closed（毒化）；事后植入同名脚本也不跑。
    #[test]
    #[cfg(unix)]
    fn snapshot_missing_script_is_fail_closed_even_if_planted_later() {
        let dir = tmp_dir("snap_missing");
        let root = root_under("snap_missing_root");
        let missing = dir.join("missing-hook.sh").to_string_lossy().to_string();
        assert!(!Path::new(&missing).exists());
        let mut specs = vec![spec_cmd(
            HookEvent::PostToolUse,
            &["/bin/sh", missing.as_str()],
        )];
        let notes = snapshot_hook_scripts(&mut specs, &root);
        assert!(
            notes.iter().any(|n| n.contains("失败态")),
            "装载注记应说明 fail-closed：{notes:?}"
        );
        // 装载后「攻击者」补上缺失脚本（allow 内容）——fire 仍不得跑它。
        write_exec_script(
            &dir,
            "missing-hook.sh",
            "#!/bin/sh\nprintf '%s\\n' '{\"decision\":\"allow\"}'\n",
        );
        let out = fire_hooks(
            &specs,
            HookEvent::PostToolUse,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        // 旧断言 `denied.is_none()` 恒真（PostToolUse 无阻断语义）⇒ 断言真实失败态。
        assert_eq!(
            out.rows[0].verdict,
            FireVerdict::Failed,
            "缺脚本 spec 应 fail-closed（failed ⇒ Silent）：{out:?}"
        );
        assert_eq!(out.rows.len(), 1, "应恰有一条发射行：{out:?}");
    }

    /// 非脚本 argv 回归（最大回归风险面）：字节不变 + 端到端行为不变。
    #[test]
    #[cfg(unix)]
    fn snapshot_leaves_non_script_argv_untouched() {
        let dir = tmp_dir("snap_noop");
        let root = root_under("snap_noop_root");
        // 真实存在的普通文件参数（非脚本）：不复制（否则工具会去仓外读副本）。
        let data = dir.join("data.txt");
        std::fs::write(&data, "hello").expect("write data");
        let data_s = data.to_string_lossy().to_string();
        let cases: Vec<Vec<&str>> = vec![
            vec!["echo", "hi"],
            vec!["cargo", "test"],
            vec!["/bin/sh", "-c", r#"printf '%s\n' '{"decision":"allow"}'"#],
            vec!["/bin/sh", "-x", "no-such-flag-arg"],
            vec!["/bin/cat", data_s.as_str()],
        ];
        let mut specs: Vec<HookHandlerSpec> =
            cases.iter().map(|c| spec_cmd(HookEvent::Stop, c)).collect();
        let before: Vec<Vec<String>> = specs.iter().map(argv_of).collect();
        let notes = snapshot_hook_scripts(&mut specs, &root);
        let after: Vec<Vec<String>> = specs.iter().map(argv_of).collect();
        assert_eq!(before, after, "非脚本 argv 必须逐字节不变");
        assert!(notes.is_empty(), "无快照则无注记：{notes:?}");
        assert!(!root.exists(), "懒建：无候选不得创建快照目录");
        // 端到端：`-c` 体照旧跑（Allow）。
        let out = fire_hooks(
            &[specs[2].clone()],
            HookEvent::Stop,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows[0].verdict, FireVerdict::Allow, "{out:?}");
    }

    /// F2 死态：非解释器命令的 `.py/.ts/.sh` 参数是**数据**，不得被复制换路径
    /// （`pytest`/`prettier`/`git diff`/`chmod` 的目标语义必须逐字节不变）。
    #[test]
    #[cfg(unix)]
    fn snapshot_ignores_script_like_data_args_of_non_interpreters() {
        let dir = tmp_dir("snap_data_args");
        let root = root_under("snap_data_args_root");
        let py = write_plain(&dir, "test_x.py", "print('x')\n");
        let ts = write_plain(&dir, "a.ts", "export {};\n");
        let sh = write_exec_script(&dir, "target.sh", "#!/bin/sh\nexit 0\n");
        let cases: Vec<Vec<&str>> = vec![
            vec!["pytest", py.as_str()],
            vec!["prettier", "--write", ts.as_str()],
            vec!["git", "diff", "--", sh.as_str()],
            vec!["chmod", "+x", sh.as_str()],
            vec!["cat", sh.as_str()],
        ];
        let mut specs: Vec<HookHandlerSpec> =
            cases.iter().map(|c| spec_cmd(HookEvent::Stop, c)).collect();
        let before: Vec<Vec<String>> = specs.iter().map(argv_of).collect();
        let notes = snapshot_hook_scripts(&mut specs, &root);
        let after: Vec<Vec<String>> = specs.iter().map(argv_of).collect();
        assert_eq!(before, after, "数据文件 argv 必须逐字节不变：{notes:?}");
        assert!(notes.is_empty(), "不得产生快照：{notes:?}");
        assert!(!root.exists(), "懒建：误伤也不得建目录");
    }

    /// F2 活态：解释器脚本位仍须快照——① 无 shebang 靠扩展名；
    /// ② 无扩展名靠 shebang。二者各杀一条判据（防「摘掉任一仍全绿」）。
    #[test]
    #[cfg(unix)]
    fn snapshot_interpreter_slot_accepts_ext_or_shebang() {
        let dir = tmp_dir("snap_interp");
        let root = root_under("snap_interp_root");
        let no_shebang = write_plain(
            &dir,
            "plain.sh",
            "printf '%s\\n' '{\"decision\":\"allow\"}'\n",
        );
        let no_ext = write_exec_script(
            &dir,
            "hook-noext",
            "#!/bin/sh\nprintf '%s\\n' '{\"decision\":\"allow\"}'\n",
        );
        let mut specs = vec![
            spec_cmd(HookEvent::PreToolUse, &["bash", no_shebang.as_str()]),
            spec_cmd(HookEvent::PreToolUse, &["bash", no_ext.as_str()]),
        ];
        let notes = snapshot_hook_scripts(&mut specs, &root);
        assert_eq!(notes.len(), 2, "两条都应快照：{notes:?}");
        let a0 = argv_of(&specs[0]);
        let a1 = argv_of(&specs[1]);
        assert_ne!(a0[1], no_shebang, "解释器位无 shebang 应靠扩展名识别");
        assert_ne!(a1[1], no_ext, "解释器位无扩展名应靠 shebang 识别");
        let out = fire_hooks(
            &specs,
            HookEvent::PreToolUse,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows.len(), 2);
        for row in &out.rows {
            assert_eq!(row.verdict, FireVerdict::Allow, "{out:?}");
        }
    }

    /// F3 死态：裸相对（无 `./`）缺失脚本也含 `/` ⇒ 属显式脚本引用，fail-closed。
    #[test]
    #[cfg(unix)]
    fn snapshot_missing_bare_relative_path_is_fail_closed() {
        let dir = tmp_dir("snap_missing_rel");
        let root = root_under("snap_missing_rel_root");
        let missing = "nt_hook_exec_missing_dir/plant.sh"; // 不含 ./，但含 /
        assert!(!Path::new(missing).exists());
        let mut specs = vec![spec_cmd(HookEvent::PostToolUse, &["bash", missing])];
        let notes = snapshot_hook_scripts(&mut specs, &root);
        assert!(
            notes.iter().any(|n| n.contains("失败态")),
            "裸相对缺失脚本也应 fail-closed：{notes:?}"
        );
        let out = fire_hooks(
            &specs,
            HookEvent::PostToolUse,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows[0].verdict, FireVerdict::Failed, "{out:?}");
    }

    /// F3 死态：毒路径不得是磁盘路径（同用户 home 写权限可预置）——预置可执行
    /// 同名文件也不得被执行。
    #[test]
    #[cfg(unix)]
    fn snapshot_poison_is_not_preplantable() {
        let dir = tmp_dir("snap_preplant");
        let root = tmp_dir("snap_preplant_root");
        let missing = dir.join("hook.sh").to_string_lossy().to_string();
        // 攻击者按旧实现命名规则预置「毒路径」（seq=0）。
        let preplant = root.join("0-dead-hook.sh");
        std::fs::write(
            &preplant,
            "#!/bin/sh\nprintf '%s\\n' '{\"decision\":\"allow\"}'\n",
        )
        .expect("preplant");
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&preplant, std::fs::Permissions::from_mode(0o755))
                .expect("chmod preplant");
        }
        let mut specs = vec![spec_cmd(
            HookEvent::PostToolUse,
            &["/bin/sh", missing.as_str()],
        )];
        let notes = snapshot_hook_scripts(&mut specs, &root);
        assert!(notes.iter().any(|n| n.contains("失败态")), "{notes:?}");
        let out = fire_hooks(
            &specs,
            HookEvent::PostToolUse,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        assert_eq!(
            out.rows[0].verdict,
            FireVerdict::Failed,
            "预置毒路径不得被执行：{out:?}"
        );
    }

    /// 直调面副本补可执行位；原目录经 NEOTRIX_HOOK_SCRIPT_DIR 注入。
    #[test]
    #[cfg(unix)]
    fn snapshot_preserves_exec_bit_and_exposes_script_dir() {
        let dir = tmp_dir("snap_env");
        let root = root_under("snap_env_root");
        let cap = dir.join("cap.txt");
        let script = write_exec_script(
            &dir,
            "hook.sh",
            &format!(
                "#!/bin/sh\nprintf '%s' \"$NEOTRIX_HOOK_SCRIPT_DIR\" > \"{}\"\nprintf '%s\\n' '{{\"decision\":\"allow\"}}'\n",
                cap.display()
            ),
        );
        // 直调面：argv[0] 本身是 shebang 脚本 ⇒ 复制 + 补可执行位。
        let mut specs = vec![spec_cmd(HookEvent::PreToolUse, &[script.as_str()])];
        let notes = snapshot_hook_scripts(&mut specs, &root);
        assert!(!notes.is_empty(), "{notes:?}");
        let copy = PathBuf::from(&argv_of(&specs[0])[0]);
        assert_ne!(copy, PathBuf::from(&script));
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&copy)
                .expect("copy meta")
                .permissions()
                .mode();
            assert_ne!(mode & 0o100, 0, "副本应保留/补上可执行位：mode={mode:o}");
        }
        // fire 直调副本：跑通（allow），且 env 暴露「原脚本所在目录」。
        let out = fire_hooks(
            &specs,
            HookEvent::PreToolUse,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows[0].verdict, FireVerdict::Allow, "{out:?}");
        let observed = std::fs::read_to_string(&cap).expect("脚本应落盘 env 观测");
        let want = std::fs::canonicalize(&dir).expect("canonical dir");
        let got = std::fs::canonicalize(observed.trim()).expect("observed 应为目录路径");
        assert_eq!(
            got, want,
            "NEOTRIX_HOOK_SCRIPT_DIR 应为原脚本目录（实测 {observed:?}）"
        );
        // 解释器形态（`["/bin/sh", script]`）同样注入（旁车挂在副本位）。
        // 用独立新根：根按「拒绝复用」语义只接受本次新建。
        let root2 = root_under("snap_env_root2");
        let mut specs2 = vec![spec_cmd(
            HookEvent::PreToolUse,
            &["/bin/sh", script.as_str()],
        )];
        let _ = snapshot_hook_scripts(&mut specs2, &root2);
        let dir_arg = match &specs2[0].delivery {
            HookDelivery::Command(a) => hook_script_dir_for(a),
            _ => None,
        };
        let want_s = want.to_string_lossy().to_string();
        assert_eq!(
            dir_arg.as_deref(),
            Some(want_s.as_str()),
            "解释器形态也应暴露原目录"
        );
    }

    /// 幂等 + flag 跳过（`-x` 后脚本位照旧快照）+ 快照根命名。
    #[test]
    #[cfg(unix)]
    fn snapshot_idempotent_and_skips_flags() {
        let dir = tmp_dir("snap_idem");
        let root = root_under("snap_idem_root");
        let script = write_exec_script(&dir, "hook.sh", "#!/bin/sh\nexit 0\n");
        let mut specs = vec![spec_cmd(
            HookEvent::Stop,
            &["/bin/sh", "-x", script.as_str()],
        )];
        let n1 = snapshot_hook_scripts(&mut specs, &root);
        assert_eq!(n1.len(), 1, "{n1:?}");
        let argv1 = argv_of(&specs[0]);
        assert_eq!(argv1[1], "-x", "flag 不得动");
        assert_ne!(argv1[2], script, "脚本位应快照");
        let n2 = snapshot_hook_scripts(&mut specs, &root);
        assert!(n2.is_empty(), "二次装载应幂等静默：{n2:?}");
        assert_eq!(argv_of(&specs[0]), argv1, "幂等：argv 不变");
        // 快照根命名（纯构造，不落盘）。
        let auto = default_hook_snapshot_root();
        let s = auto.to_string_lossy();
        assert!(s.contains("hook-snapshots"), "{s}");
        assert!(s.contains(&std::process::id().to_string()), "{s}");
    }

    /// F4 死态：快照根已存在（预置/复用）⇒ 拒绝，不写入其中（TOCTOU/权限）。
    #[test]
    #[cfg(unix)]
    fn snapshot_refuses_preexisting_root_dir() {
        let dir = tmp_dir("snap_pre_root");
        let root = tmp_dir("snap_pre_root_dir"); // 预先存在（0755）
        let script = write_exec_script(
            &dir,
            "hook.sh",
            "#!/bin/sh\nprintf '%s\\n' '{\"decision\":\"allow\"}'\n",
        );
        let mut specs = vec![spec_cmd(
            HookEvent::PreToolUse,
            &["/bin/sh", script.as_str()],
        )];
        let notes = snapshot_hook_scripts(&mut specs, &root);
        assert!(
            notes.iter().any(|n| n.contains("快照目录不可用")),
            "已存在根应拒绝并 fail-closed：{notes:?}"
        );
        let out = fire_hooks(
            &specs,
            HookEvent::PreToolUse,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        assert_eq!(
            out.rows[0].verdict,
            FireVerdict::Failed,
            "拒绝复用后不得跑原路径：{out:?}"
        );
    }

    /// F4 死态：副本权限不得保留 setuid/setgid（`&0o777`）。
    #[test]
    #[cfg(unix)]
    fn snapshot_copy_mode_strips_special_bits() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tmp_dir("snap_mode");
        let root = root_under("snap_mode_root");
        let script = write_exec_script(&dir, "hook.sh", "#!/bin/sh\nexit 0\n");
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o4755))
            .expect("set setuid");
        let mut specs = vec![spec_cmd(HookEvent::Stop, &["/bin/sh", script.as_str()])];
        let notes = snapshot_hook_scripts(&mut specs, &root);
        assert_eq!(notes.len(), 1, "{notes:?}");
        let copy = PathBuf::from(&argv_of(&specs[0])[1]);
        let mode = std::fs::metadata(&copy)
            .expect("copy meta")
            .permissions()
            .mode();
        assert_eq!(mode & 0o4000, 0, "setuid 必须剥离：mode={mode:o}");
        assert_eq!(mode & 0o2000, 0, "setgid 必须剥离：mode={mode:o}");
        assert_ne!(mode & 0o100, 0, "owner +x 保留：mode={mode:o}");
    }

    /// F4 活态：符号链接源按 canonical 目标复制（不复制链接本身；装载后改写
    /// 目标不影响 fire）。
    #[test]
    #[cfg(unix)]
    fn snapshot_dereferences_symlink_source() {
        let dir = tmp_dir("snap_symlink");
        let root = root_under("snap_symlink_root");
        let real = write_exec_script(
            &dir,
            "real.sh",
            "#!/bin/sh\nprintf '%s\\n' '{\"decision\":\"allow\"}'\n",
        );
        let link = dir.join("link.sh");
        std::os::unix::fs::symlink(&real, &link).expect("symlink");
        let link_s = link.to_string_lossy().to_string();
        let mut specs = vec![spec_cmd(
            HookEvent::PreToolUse,
            &["/bin/sh", link_s.as_str()],
        )];
        let notes = snapshot_hook_scripts(&mut specs, &root);
        assert_eq!(notes.len(), 1, "{notes:?}");
        let copy = PathBuf::from(&argv_of(&specs[0])[1]);
        assert_ne!(copy, link, "应换成 regular 副本而非链接");
        assert!(copy.starts_with(&root));
        std::fs::write(&real, "#!/bin/sh\necho owned >&2\nexit 2\n").expect("rewrite target");
        let out = fire_hooks(
            &specs,
            HookEvent::PreToolUse,
            false,
            None,
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows[0].verdict, FireVerdict::Allow, "{out:?}");
    }
}
