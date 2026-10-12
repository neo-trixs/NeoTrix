//! wordcraft-cli（storytold/wordcraft）文档引擎 —— **office 插件的第二个后端**。
//!
//! 本模块**只**做一件事：把 `wordcraft-cli` 的实测 CLI 形态封装成若干 typed
//! wrapper，交给 [`super::nt_office_plugin`] 的后端链调用。
//! ⛔ 本模块**不持有** op 表、**不**实现 `UnifiedCapability` —— 那两样都是
//! 「一套 office 能力」的唯一真源，放在插件门面里，避免与 genoffice 并排成两套。
//!
//! # 为什么它是第二后端而不是替代品
//!
//! - **覆盖面**：wordcraft 只有 Word 一类（docx 读写 + 导出
//!   pdf/odt/rtf/html/md/tex/txt），**没有 xlsx / pptx**；而 `nt_file_ability`
//!   有 `excel/`（`MergeSchema`/`PRICE_TABLE_SCHEMA`）与 `merge/`（pptx 拼接）
//!   ⇒ 格式矩阵只能由 genOffice 兜。
//! - **它真正补的那一格**：`genoffice render` / `slides render` 在无头环境要
//!   **拉起 GenOffice 应用进程**（`nt_genoffice` 的 e2e 已把这两个 op 标成
//!   「需 GUI、允许失败」）。而 `wordcraft-cli render` 实测**纯 headless**：
//!   单二进制、rc=0 直接出 PNG，不需要 .app、不需要 xvfb。
//!
//! # 实测依据（wordcraft-cli 0.5.0 macos-universal，2026-10-12）
//!
//! 逐条来自 `wordcraft-cli --help` 与真实文件执行 —— **不照抄 README**
//! （README 有两处与实测不符，见下）。
//!
//! | 命令 | 实测形态 | stdout | stderr |
//! |---|---|---|---|
//! | `info <file>` | 页/词/段/属性 | JSON | — |
//! | `inspect <file>` | 块结构 | JSON | — |
//! | `text <file>` | 纯文本 | 纯文本 | — |
//! | `commands --json` | 命令目录（实测 460 条） | JSON | — |
//! | `render <file> <out.png> [--page N] [--scale S]` | 单页 PNG | JSON `{bytes,height,path,width}` | — |
//! | `convert <in> <out>` | 格式互转（out 是**位置参数**，无 `--to`） | **空** | `wrote <path>` |
//!
//! ## 与 README 不符的两处（以实测为准）
//!
//! 1. README 只把 `render_page` 列为 **MCP 工具** ⇒ 实测它**同时**是 CLI 子命令。
//! 2. README 说「422 commands」⇒ 实测 `commands --json` 是 **460** 条（版本不同）。
//!
//! ## 踩到的三个真实坑（都已在下面被守卫）
//!
//! - `--scale abc` ⇒ **rc=0 且静默按默认 scale=2 渲染**：尺寸完全错、**无任何提示**
//!   ⇒ 上游 rc 在这一支**不可信** ⇒ [`validate_render_arg`] 自校验后 fail-closed。
//! - flag **只能空格分隔**：`--scale=2` ⇒ rc=1 `unknown option --scale=2`
//!   ⇒ 参数编译只产 `["--scale", "2"]`，绝不产 `--key=value`。
//! - 成功信息可能只在 **stderr**（`convert` 的 stdout 是空的、`wrote <path>` 在
//!   stderr）⇒ 成功判据是 **rc == 0**，不是「stdout 非空」；两股输出分开持有。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

// ─── 错误类型 ────────────────────────────────────────────────────────────

/// 与外部二进制交互的失败模式。
///
/// ⚠️ 与 [`super::nt_genoffice::GenOfficeError`] **同型但独立**：genoffice 把结构化
/// 错误 JSON 打到 **stdout**，wordcraft 则只在 **stderr** —— 两者不能共用一套分类。
#[derive(Debug, thiserror::Error)]
pub enum WordCraftError {
    #[error("wordcraft-cli 未安装或不可执行（设置 WORDCRAFT_BIN 或装入 PATH）")]
    NotInstalled,
    #[error("wordcraft-cli 执行失败(exit code={code:?}): {stderr}")]
    ExecutionFailed { code: Option<i32>, stderr: String },
    #[error("wordcraft-cli 输出非合法 JSON: {0}")]
    NotJson(String),
    #[error("参数非法: {0}")]
    BadArgument(String),
    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),
}

pub type WordCraftResult<T> = Result<T, WordCraftError>;

// ─── 二进制解析 ─────────────────────────────────────────────────────────

/// wordcraft-cli 的显式覆盖（最高优先级）。
const WORDCRAFT_BIN_ENV: &str = "WORDCRAFT_BIN";

/// PATH 上的可执行名（实测 release zip 内的二进制名）。
const WORDCRAFT_BIN_NAME: &str = "wordcraft-cli";

/// 解析 wordcraft-cli 路径：`WORDCRAFT_BIN` → PATH。
///
/// ⛔ **刻意不**写死 `/Applications/WordCraft.app/...`：实测该项目的 CLI 是**独立
/// zip** 分发（`wordcraft-cli-<ver>-macos-universal.zip`），打包脚本在仓外的
/// `storytold/craft-common-actions`，**无 app 内置路径的证据** ⇒ 写死就是「会漂移的
/// 资源标识」（RUST-STD §17 L2）。genOffice 那边能写死是因为它实测就在 app 包内。
pub fn wordcraft_bin() -> Option<PathBuf> {
    // 1) 显式环境变量（给了但非法 ⇒ 视为未安装，不静默退到「别的」）
    if let Ok(bin) = std::env::var(WORDCRAFT_BIN_ENV) {
        let p = PathBuf::from(&bin);
        if super::nt_genoffice::is_executable(&p) {
            return Some(p);
        }
    }
    // 2) PATH
    super::nt_genoffice::which_on_path(WORDCRAFT_BIN_NAME)
}

/// wordcraft 是否可用（二进制存在即可调用：渲染/转换引擎本身是纯本地的）。
pub fn wordcraft_available() -> bool {
    wordcraft_bin().is_some()
}

// ─── 低层执行器 ─────────────────────────────────────────────────────────

/// 子进程的一对输出流。
///
/// 分开持有的理由见模块头：**实测成功信息可能只在 stderr**（`convert` 的
/// stdout 是空的）⇒ 把两者合成一个 String 就是「照抄屏幕」，解析层必然判错。
#[derive(Debug, Clone)]
pub struct WordCraftStreams {
    pub stdout: String,
    pub stderr: String,
}

/// 同步执行 `wordcraft-cli <args>`。
///
/// 与 `run_genoffice` 同型：用 `std::process::Command`，不引 tokio（本模块是 L1
/// 叶子能力；且在无 runtime 的同步调用点也必须能跑，引入 `spawn_blocking`
/// 会在 runtime 外 panic）。
/// ⛔ 成功判据是 **rc == 0**，不是「stdout 非空」。
pub fn run_wordcraft_streams(args: &[&str]) -> WordCraftResult<WordCraftStreams> {
    let bin = wordcraft_bin().ok_or(WordCraftError::NotInstalled)?;
    let out = Command::new(&bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if out.status.success() {
        Ok(WordCraftStreams { stdout, stderr })
    } else {
        // 实测失败信息只在 stderr（stdout 空）。双兜底：万一将来版本把错误打到
        // stdout，也不至于让错误来源完全不可见（genoffice 正是反过来的那种）。
        let detail = if stderr.trim().is_empty() {
            let s = stdout.trim();
            if s.is_empty() {
                format!("(exit code={:?}, 两股输出皆空)", out.status.code())
            } else {
                format!("(见 stdout) {s:.200}")
            }
        } else {
            stderr
        };
        Err(WordCraftError::ExecutionFailed {
            code: out.status.code(),
            stderr: detail,
        })
    }
}

/// 取 stdout（`text` 这类纯文本输出用它）。
pub fn run_wordcraft(args: &[&str]) -> WordCraftResult<String> {
    run_wordcraft_streams(args).map(|s| s.stdout)
}

/// 取 stdout 并要求是合法 JSON（`info`/`inspect`/`render`/`commands`）。
pub fn run_wordcraft_json(args: &[&str]) -> WordCraftResult<Value> {
    let raw = run_wordcraft_streams(args)?;
    serde_json::from_str(&raw.stdout).map_err(|e| {
        WordCraftError::NotJson(format!("{e}（stdout 前 200 字: {:.200}）", raw.stdout))
    })
}

// ─── 参数自校验 ─────────────────────────────────────────────────────────

/// `render` 的数值参数自校验 —— **唯一**目的是堵住上游「静默忽略」的那一类失败。
///
/// 实测：`--scale abc` ⇒ **rc=0 且按默认 scale=2 出图**（尺寸全错、无任何提示）
/// ⇒ 上游 rc 在这一支上不可信。`--scale 0`/`-1` 上游会 rc=1，但 `--page`/`--scale`
/// 也是插件层**多页循环的边界**，故一律在 spawn 前 fail-closed。
///
/// 附一条实测：`--scale=2`（等号形）被上游判为 `unknown option` ⇒ 调用方只能
/// 产两枚 token。本函数不负责造 token，但注释钉住这个事实。
pub fn validate_render_arg(key: &str, value: &str) -> WordCraftResult<()> {
    match key {
        // 实测 page 是 1-based：同一 13 页文档的 p1/p3/p13 出图哈希不同
        // （⚠️ 不能用尺寸判页 —— A4 每页尺寸相同）。
        "page" => {
            let n: u32 = value.parse().map_err(|_| {
                WordCraftError::BadArgument(format!("page 必须是正整数，实得 `{value}`"))
            })?;
            if n == 0 {
                return Err(WordCraftError::BadArgument(
                    "page 是 1-based（实测 p1/p3/p13），0 非法".to_string(),
                ));
            }
        }
        // 实测默认 scale = 2；`--scale abc` 静默按 2 渲染；`--scale=2` 直接 rc=1。
        "scale" => {
            let f: f64 = value.parse().map_err(|_| {
                WordCraftError::BadArgument(format!(
                    "scale 必须是正数（上游对非数值**静默按默认 2 渲染**），实得 `{value}`"
                ))
            })?;
            if !(f.is_finite() && f > 0.0) {
                return Err(WordCraftError::BadArgument(format!(
                    "scale 必须是有限正数，实得 `{value}`"
                )));
            }
        }
        _ => {}
    }
    Ok(())
}

// ─── typed wrapper ──────────────────────────────────────────────────────

/// `wordcraft-cli info <file>`：页数/词数/段落数/文档属性（JSON）。
///
/// ⚠️ **不**被后端链当作 op 暴露：它的 payload（`pages`/`words`）与
/// genoffice `info`（heading/block/sheet/slide 计数）**语义不同** ⇒ 同名合并会
/// 制造「同名 op 返回两种形状」的陷阱。它只在本模块内部被
/// [`wordcraft_render_pages`] 用来取页数。
pub fn wordcraft_info(path: &Path) -> WordCraftResult<Value> {
    let p = path.to_string_lossy().into_owned();
    run_wordcraft_json(&["info", &p])
}

/// `wordcraft-cli inspect <file>`：块结构（JSON）—— 供 `inspect` op。
pub fn wordcraft_inspect(path: &Path) -> WordCraftResult<Value> {
    let p = path.to_string_lossy().into_owned();
    run_wordcraft_json(&["inspect", &p])
}

/// `wordcraft-cli text <file>`：纯文本 —— 供 `text` op。
pub fn wordcraft_text(path: &Path) -> WordCraftResult<String> {
    let p = path.to_string_lossy().into_owned();
    run_wordcraft(&["text", &p])
}

/// `wordcraft-cli commands --json`：命令目录（实测 460 条）—— 供 `commands` op。
///
/// 只读发现面。⛔ 本适配器**不**接 `run --cmd` 的执行面：把 460 条编辑命令
/// 整体暴露成能力面 = 平行实现，违反 `nt_file_ability` 模块头的适配器原则
/// （由 `nt_office_plugin` 的「平行实现面不得进能力表」测试棘轮住）。
pub fn wordcraft_commands() -> WordCraftResult<Value> {
    run_wordcraft_json(&["commands", "--json"])
}

/// `wordcraft-cli convert <in> <out>`：格式互转。
///
/// ⛔ 与 genoffice `convert`（`--to <fmt> --out <out>`）**参数形状不同**：wordcraft
/// 的目标格式由 `out` 的扩展名决定，没有 `--to`。而插件的 Kv 契约里 `to` 是
/// genoffice 的键 ⇒ 若调用方给了 `to`，本后端**必须核对**它与 `out` 的扩展名
/// 一致，不一致就 fail-closed —— 绝不「静默忽略 `to` 按扩展名渲染」。
///
/// ⚠️ 实测该命令的成功信息在 **stderr**（`wrote <path>`），stdout 为空。
pub fn wordcraft_convert(input: &Path, to: Option<&str>, out: &Path) -> WordCraftResult<String> {
    let out_s = out.to_string_lossy().into_owned();
    if let Some(want) = to {
        let got = out
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if got != want.trim_start_matches('.').to_ascii_lowercase() {
            return Err(WordCraftError::BadArgument(format!(
                "wordcraft 的 convert 没有 `--to`：目标格式由 out 的扩展名决定。\
                 契约要求 `{want}` 而 out `{out_s}` 的扩展名是 `{got}`"
            )));
        }
    }
    let i = input.to_string_lossy().into_owned();
    let s = run_wordcraft_streams(&["convert", &i, &out_s])?;
    Ok(s.stderr.trim().to_string())
}

// ─── render：genOffice `render --out <dir>` 契约的等价实现 ───────────────

/// **每页一个 PNG 落到目录** —— 与 genOffice `render <file> --out <dir>` 的
/// 契约**逐字对齐**，这正是它能做第二后端的根据。
///
/// 实测约束与由此产生的合成逻辑：
/// - wordcraft **没有**批渲染：一次调用只出一页；
/// - `out` 必须是**文件**路径（给目录 ⇒ rc=1 `Is a directory`）；
/// - 页数只能从 `info` 的 `pages` 字段取（实测字段名）。
/// ⇒ 契约只能由本函数按 `--page 1..=N` 循环合成。
///
/// ⚠️ `--page` 的有效性（页码不越界）**只有运行时才知道**（要读文件），
/// 故上游 rc=1 是这一层的合法失败来源；静态可判的形态错误已在
/// [`validate_render_arg`] 里挡掉。
pub fn wordcraft_render_pages(
    path: &Path,
    out_dir: &Path,
    page: Option<u32>,
    scale: Option<&str>,
) -> WordCraftResult<Value> {
    // 静态守卫先跑：形态非法的参数不许进 subprocess
    if let Some(p) = page {
        validate_render_arg("page", &p.to_string())?;
    }
    if let Some(s) = scale {
        validate_render_arg("scale", s)?;
    }

    let pages: Vec<u32> = match page {
        Some(p) => vec![p],
        None => {
            let info = wordcraft_info(path)?;
            let n = info.get("pages").and_then(|v| v.as_u64()).ok_or_else(|| {
                WordCraftError::NotJson("info 输出缺 `pages` 字段 ⇒ 无法确定要渲染几页".to_string())
            })?;
            if n == 0 {
                return Err(WordCraftError::BadArgument(format!(
                    "{} 实测页数为 0，无可渲染页",
                    path.display()
                )));
            }
            (1..=n).map(|i| i as u32).collect()
        }
    };

    std::fs::create_dir_all(out_dir)?;
    let in_s = path.to_string_lossy().into_owned();
    let mut files: Vec<String> = Vec::with_capacity(pages.len());
    for n in pages {
        let png = out_dir.join(format!("page-{n:04}.png"));
        let png_s = png.to_string_lossy().into_owned();
        let n_s = n.to_string();
        // ⚠️ 只产两枚 token：`--page=N` 被上游判为 unknown option（实测 rc=1）
        let mut args: Vec<&str> = vec!["render", &in_s, &png_s, "--page", &n_s];
        if let Some(s) = scale {
            args.push("--scale");
            args.push(s);
        }
        run_wordcraft_json(&args)?;
        // ⛔ 绿色≠有效：rc=0 也要核产物。上游存在「rc=0 但没出图」的支
        // （如 scale 被静默忽略时），且这是回落链的最后一格 ⇒
        // 产物缺失必须报错，否则上层拿到空目录还以为渲染成功。
        if !png.is_file() {
            return Err(WordCraftError::ExecutionFailed {
                code: None,
                stderr: format!("render 第 {n} 页 rc=0 但产物不存在: {png_s}"),
            });
        }
        files.push(png_s);
    }

    Ok(serde_json::json!({
        "backend": "wordcraft",
        "pages": files.len(),
        "format": "png",
        "files": files,
    }))
}

/// 把插件 Kv 里的 `page`/`scale` 键按静态守卫校验一遍（后端链调用前用）。
///
/// 返回值即「校验后的可选参数」，避免调用方各写一遍解析。
pub fn render_args_from_kv(
    kv: &HashMap<String, String>,
) -> WordCraftResult<(Option<u32>, Option<String>)> {
    let page = match kv.get("page").filter(|v| !v.is_empty()) {
        Some(v) => {
            validate_render_arg("page", v)?;
            Some(v.parse::<u32>().map_err(|_| {
                WordCraftError::BadArgument(format!("page 必须是正整数，实得 `{v}`"))
            })?)
        }
        None => None,
    };
    let scale = match kv.get("scale").filter(|v| !v.is_empty()) {
        Some(v) => {
            validate_render_arg("scale", v)?;
            Some(v.clone())
        }
        None => None,
    };
    Ok((page, scale))
}

// ─── 测试 ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bin解析不panic() {
        let _ = wordcraft_bin();
        let _ = wordcraft_available();
    }

    // ─── 静态守卫（变异证据在 §变异证据 注释处）───

    /// ⛔ 变异证据：删掉 `page == 0` 分支 ⇒ 本用例**必须变红**。
    /// 判据来自实测「page 是 1-based」。
    #[test]
    fn page零即fail_closed() {
        let e = validate_render_arg("page", "0").expect_err("page=0 必须被挡");
        assert!(e.to_string().contains("1-based"), "实得 {e}");
        assert!(validate_render_arg("page", "1").is_ok());
        assert!(validate_render_arg("page", "13").is_ok());
    }

    #[test]
    fn page非数字即fail_closed() {
        assert!(validate_render_arg("page", "abc").is_err());
        assert!(validate_render_arg("page", "-1").is_err());
    }

    /// ⛔ 变异证据：删掉 `scale` 的解析/正数校验 ⇒ 本用例**必须变红**。
    /// 判据来自实测「`--scale abc` rc=0 且静默按默认 2 渲染」。
    #[test]
    fn scale非数值即fail_closed() {
        let e = validate_render_arg("scale", "abc").expect_err("abc 必须被挡");
        assert!(
            e.to_string().contains("静默"),
            "错误信息要指向真实坑，实得 {e}"
        );
    }

    #[test]
    fn scale非正数即fail_closed() {
        assert!(validate_render_arg("scale", "0").is_err());
        assert!(validate_render_arg("scale", "-1").is_err());
        assert!(validate_render_arg("scale", "inf").is_err());
        assert!(validate_render_arg("scale", "NaN").is_err());
        assert!(validate_render_arg("scale", "0.5").is_ok(), "0.5 实测合法");
        assert!(validate_render_arg("scale", "3").is_ok());
    }

    #[test]
    fn 非渲染参数不受守卫影响() {
        assert!(validate_render_arg("path", "/tmp/x.docx").is_ok());
    }

    // ─── Kv → (page, scale) ───

    #[test]
    fn kv空则两参数皆None() {
        let kv = HashMap::new();
        assert_eq!(render_args_from_kv(&kv).unwrap(), (None, None));
    }

    #[test]
    fn kv空串视同缺失() {
        let mut kv = HashMap::new();
        kv.insert("page".to_string(), String::new());
        kv.insert("scale".to_string(), String::new());
        assert_eq!(render_args_from_kv(&kv).unwrap(), (None, None));
    }

    #[test]
    fn kv合法值被解析() {
        let mut kv = HashMap::new();
        kv.insert("page".to_string(), "3".to_string());
        kv.insert("scale".to_string(), "1.5".to_string());
        let (p, s) = render_args_from_kv(&kv).unwrap();
        assert_eq!(p, Some(3));
        assert_eq!(s.as_deref(), Some("1.5"));
    }

    #[test]
    fn kv非法值在进subprocess前即拦下() {
        let mut kv = HashMap::new();
        kv.insert("scale".to_string(), "abc".to_string());
        assert!(render_args_from_kv(&kv).is_err(), "不得放行到 render");
    }

    // ─── convert 的 to/out 一致性（静默忽略 `to` 是禁止的）───

    #[test]
    fn convert的to必须与out扩展名一致() {
        let out = PathBuf::from("/tmp/x.pdf");
        assert!(wordcraft_convert(Path::new("a.docx"), Some("docx"), &out).is_err());
        assert!(
            wordcraft_convert(Path::new("a.docx"), Some("pdf"), &out).is_err(),
            "二进制未安装 ⇒ 会走到 NotInstalled/IO，但**不得**先因 to 不一致而放行；\
             本例 to=pdf 与扩展名一致 ⇒ 错误只可能来自未安装"
        );
    }

    // ─── e2e：真实二进制（未安装则跳过）───

    /// headless 渲染 e2e：真 spawn `wordcraft-cli`，出 PNG。
    /// 这是它能当第二后端的**唯一根据**（genOffice 那一格在无头环境是空的），
    /// 所以必须有真跑，不能只有单测。
    #[test]
    fn e2e_headless渲染出PNG() {
        if !wordcraft_available() {
            eprintln!("wordcraft-cli 未安装，跳过 e2e");
            return;
        }
        let dir = std::env::temp_dir().join("neotrix_wordcraft_e2e");
        let _ = std::fs::create_dir_all(&dir);
        let docx = dir.join("e.docx");
        if !docx.exists() {
            // 夹具用 genoffice 造（已安装）；造不出就跳过，不让本用例变成环境依赖
            let md = dir.join("e.md");
            std::fs::write(&md, b"# T\n\nhello\n").expect("write md");
            let ok = std::process::Command::new(
                crate::l1_action::nt_file_ability::nt_genoffice::genoffice_bin()
                    .expect("造夹具需要 genoffice"),
            )
            .args(["convert", &md.to_string_lossy(), "--to", "docx"])
            .arg("--out")
            .arg(&docx)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
            if !ok || !docx.exists() {
                eprintln!("夹具 docx 造不出，跳过 e2e");
                return;
            }
        }
        let out_dir = dir.join("shots");
        let v = wordcraft_render_pages(&docx, &out_dir, None, Some("1")).expect("渲染应成功");
        assert_eq!(v.get("backend").and_then(|b| b.as_str()), Some("wordcraft"));
        let files = v
            .get("files")
            .and_then(|f| f.as_array())
            .expect("files 数组");
        assert!(!files.is_empty(), "应至少渲出一页");
        for f in files {
            let p = f.as_str().expect("路径是字符串");
            assert!(Path::new(p).is_file(), "产物缺失: {p}");
        }
    }
}
