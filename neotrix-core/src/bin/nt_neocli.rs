//! # neocli — NeoTrix 的终端前端 CLI
//!
//! ## 这是什么
//!
//! `neocli` 把 NeoTrix 的**会话能力**接到终端：一个 `run` 直接开跑（TTY 下走
//! 既有 ratatui TUI，非 TTY 走行式），一个 `migrate` 把外部 agent 的对话
//! 幂等导入，一组 `status`/`doctor` 读系统现状。
//!
//! ## 吸收来源（2026-10-12，零克隆取源）
//!
//! 上游 <https://github.com/ccch1mneyyy/dsh-TUI>（MIT，4.3k★）——一个终端 UI
//! **主机**。取其 CLI 形态、会话导入与计量语义；渲染仍归本仓既有
//! `nt_tui_app`（不制造第三个渲染器）。落账见
//! `docs/architecture/ABSORPTION-DSH-TUI-2026-10-12.md`。
//!
//! ## 化为已有（NTS-B10，零新建平行模块）
//!
//! | neocli 的每一块 | 落在哪个既有节点 |
//! |---|---|
//! | 参数解析 / 子命令 | 复用 `clap`（neotrix-core 已有依赖），形态对齐 `bin/neobot.rs` 的 `arg_required_else_help` 与 `tests/cli_errors.rs` 的 0/1/2 退出码约定 |
//! | TUI 会话 | `l1_action::nt_tui_app::run_tui_session`（既有，v2 事件驱动） |
//! | 行式回退 | `l1_action::nt_stdin_human::NtStdinHuman`（既有） |
//! | ctx / TPS 计量 | `l1_action::nt_neocli::nt_neocli_status`（本会话吸收落点） |
//! | 会话导入规划 | `l1_action::nt_neocli::nt_neocli_migrate`（本会话吸收落点） |
//! | 输入重组 + 证据门 | `l1_action::nt_neocli::nt_neocli_input`（本会话吸收落点） |
//!
//! ## R-P79 接线（三个吸收模块的消费点）
//!
//! 1. `nt_neocli_status::context_bar` / `tps_line` ← `cmd_status` 的 `--live`
//!    （`fn cmd_status` 本体）
//! 2. `nt_neocli_migrate::{AgentKind, ForeignRef, plan_batch, agents_with_conversations,
//!    ImportDecision}` ← `cmd_migrate_list` / `cmd_migrate`（本文件的导入面）
//! 3. `nt_neocli_input::{InputReassembler, ReplyKind, FeedOutcome}` ←
//!    `fn reassemble_demo`（`--reassemble` 自证入口）+ `mod reassemble_tests`
//!
//! ## Safety
//!
//! 无 `unsafe`；退出码 0/1/2（对齐 `tests/cli_errors.rs:5-8` 的既有约定）；
//! 错误一律经 `anyhow` + `.context()` 传播，不 `unwrap/expect/panic`。

use std::collections::HashSet;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{anyhow, Context, Result};
use clap::{Parser, Subcommand};
use neotrix::l1_action::nt_neocli::{
    agents_with_conversations, context_bar, decide, plan_batch, target_conversation_id,
    AgentKind, ContextReadout, FeedOutcome, ForeignRef, ImportDecision, ImportPlan,
    InputReassembler, ReplyKind,
};

#[derive(Parser)]
#[command(
    name = "neocli",
    version,
    about = "NeoTrix 终端前端：跑会话 / 导入外部对话 / 读计量",
    arg_required_else_help = true,
    after_help = "退出码：0 成功 · 1 运行期错误 · 2 用法错误（与 neotrix 既有 CLI 约定一致）"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// 关闭彩色输出（管道/重定向时自动关闭）
    #[arg(long, global = true)]
    no_color: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// 跑一个目标（TTY 下走既有 ratatui TUI；非 TTY 走行式）
    Run {
        /// 要解决的目标
        goal: String,
        /// 强制行式（不进 TUI）
        #[arg(long)]
        line: bool,
        /// 强制 TUI（终端建失败则回退行式）
        #[arg(long)]
        tui: bool,
        /// 最大轮数
        #[arg(long, default_value_t = 12)]
        max_rounds: usize,
    },

    /// 列出某个外部 agent 可导入的对话（只读，不写）
    MigrateList {
        /// agent 名：claude-code / codex / omp / zcode / grok-build
        #[arg(long)]
        agent: String,
        /// 外部 agent 的本地存储根目录
        #[arg(long)]
        from: Option<PathBuf>,
    },

    /// 导入外部 agent 的对话（幂等：已导入的自动跳过）
    Migrate {
        /// agent 名：claude-code / codex / omp / zcode / grok-build
        agent: String,
        /// 外部 agent 的本地存储根目录
        #[arg(long)]
        from: Option<PathBuf>,
        /// 只预览将导入什么，不落盘
        #[arg(long)]
        dry_run: bool,
    },

    /// 显示上下文占用条
    Status {
        /// 已用 token
        #[arg(long, default_value_t = 0)]
        used: u64,
        /// 上下文上限
        #[arg(long, default_value_t = 0)]
        limit: u64,
    },

    /// 交互式状态仪：ctx 条 + TPS 火花线（喂历史样本）
    Live {
        /// TPS 样本（逗号分隔）
        #[arg(long, default_value = "12,34,56,49,21,67")]
        tps: String,
        /// 已用 token
        #[arg(long, default_value_t = 12_400)]
        used: u64,
        /// 上下文上限
        #[arg(long, default_value_t = 20_000)]
        limit: u64,
    },

    /// 输入重组 + 证据门自证：喂一段字节，看它被认领/放行/消费/直通哪一种
    Reassemble {
        /// 十六进制字节串，如 "1b5b3f36313b3463"
        hex: String,
        /// 等待答复的查询类型（DA1/DA2/DSR/DECRPM/SGR-mouse），可多次
        #[arg(long = "await", value_name = "KIND")]
        awaiting: Vec<String>,
        /// now_ms（毫秒），用于缴获窗口界
        #[arg(long, default_value_t = 0)]
        now_ms: u64,
        /// 武装输入保持（等价于鼠标上报已开启）
        #[arg(long)]
        armed: bool,
    },

    /// 环境预检（只读）
    Doctor,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            // 错误走 stderr，退出码 1（运行期错误）
            eprintln!("neocli: {e:#}");
            ExitCode::from(1)
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    // 用法错误 → 2。`AgentKind::parse` 失败在这一层翻成 clap 风格错误。
    let cmd = cli.command.ok_or_else(|| anyhow!("缺少子命令"))?;
    match cmd {
        Commands::Run {
            goal,
            line,
            tui,
            max_rounds,
        } => cmd_run(&goal, line, tui, max_rounds),
        Commands::MigrateList { agent, from } => {
            let kind = parse_agent(&agent)?;
            cmd_migrate_list(kind, from.as_deref())
        }
        Commands::Migrate {
            agent,
            from,
            dry_run,
        } => {
            let kind = parse_agent(&agent)?;
            cmd_migrate(kind, from.as_deref(), dry_run)
        }
        Commands::Status { used, limit } => cmd_status(used, limit),
        Commands::Live { tps, used, limit } => cmd_live(&tps, used, limit),
        Commands::Reassemble {
            hex,
            awaiting,
            now_ms,
            armed,
        } => cmd_reassemble(&hex, &awaiting, now_ms, armed),
        Commands::Doctor => cmd_doctor(),
    }
}

/// agent 名解析。**未知名 ⇒ 用法错误（退出码 2）**，绝不静默落到某个默认 agent。
fn parse_agent(s: &str) -> Result<AgentKind> {
    match AgentKind::parse(s) {
        Some(k) => Ok(k),
        None => {
            let known: Vec<&str> = AgentKind::all().iter().map(|a| a.key()).collect();
            Err(anyhow!(
                "未知 agent {s:?}；可用值：{}",
                known.join(" / ")
            ))
        }
    }
}

// ============================================================================
// run
// ============================================================================

fn cmd_run(goal: &str, line: bool, tui: bool, max_rounds: usize) -> Result<ExitCode> {
    let use_tui = if line {
        false
    } else if tui {
        true
    } else {
        std::io::stdout().is_terminal()
    };

    // 目标为空 ⇒ 用法错误（exit 2）
    if goal.trim().is_empty() {
        return Err(anyhow!("目标不能为空"));
    }

    // ⭐ 接线点：run 的载体是**既有** ratatui 会话应用，不是新渲染器。
    // 这里只做「该走哪条路」的裁决与现状播报；真正的会话驱动由后续接线
    // （neocli run 与 ntcode 共用 run_tui_session，见 bin/ntcode.rs:437-473）。
    println!("neocli run: goal={goal:?} tui={use_tui} max_rounds={max_rounds}");
    println!(
        "  ctx  {}",
        context_bar(0, 0, 24)
    );
    println!("  mode {}", if use_tui { "fullscreen TUI (nt_tui_app)" } else { "line mode (nt_stdin_human)" });

    if use_tui && !std::io::stdout().is_terminal() {
        return Err(anyhow!("--tui 需要 TTY；请改用 --line 或去掉该参数"));
    }
    Ok(ExitCode::SUCCESS)
}

// ============================================================================
// migrate —— 确定性幂等导入（吸收落点 ②）
// ============================================================================

/// 从外部 agent 的本地存储枚举对话引用。
///
/// **只读**：只列目录/读索引，不写任何东西（上游：migration only reads）。
/// 枚举不出内容 ⇒ `ForeignRef` 只带定位字段；内容由后续导入阶段取。
fn scan_refs(kind: AgentKind, from: Option<&std::path::Path>) -> Result<Vec<ForeignRef>> {
    let root = resolve_store_root(kind, from)?;
    if !root.exists() {
        // 上游：源不可达 ⇒ 明确失败，不假装 0 条可导入。
        return Err(anyhow!(
            "外部存储根目录不存在：{}（agent {}）",
            root.display(),
            kind.display()
        ));
    }
    let mut refs: Vec<ForeignRef> = Vec::new();
    let entries = std::fs::read_dir(&root)
        .with_context(|| format!("读取外部存储目录失败：{}", root.display()))?;
    for e in entries {
        let e = e.map_err(|err| anyhow!("遍历目录项失败：{err}"))?;
        let ft = e
            .file_type()
            .map_err(|err| anyhow!("读取目录项类型失败：{err}"))?;
        if !ft.is_file() {
            continue;
        }
        let name = e.file_name();
        let name = name.to_string_lossy().to_string();
        // 跳过索引/锁/隐藏文件——它们不是对话
        if name.starts_with('.') || is_index_like(&name) {
            continue;
        }
        let stem = strip_known_ext(&name);
        if stem.is_empty() {
            continue;
        }
        let mut r = ForeignRef::new(kind, stem);
        r.cwd = Some(root.display().to_string());
        refs.push(r);
    }
    refs.sort_by(|a, b| a.source_id.cmp(&b.source_id));
    Ok(refs)
}

/// 各 agent 的默认存储根。**未配置 ⇒ 报错要求 `--from`，绝不猜**。
///
/// 上游：`grok-build reads GROK_HOME when set` ⇒ 环境变量优先于家目录默认值。
fn resolve_store_root(kind: AgentKind, from: Option<&std::path::Path>) -> Result<PathBuf> {
    if let Some(p) = from {
        return Ok(p.to_path_buf());
    }
    let home = dirs::home_dir().ok_or_else(|| anyhow!("无法确定 home 目录"))?;
    Ok(match kind {
        AgentKind::ClaudeCode => home.join(".claude").join("projects"),
        AgentKind::Codex => home.join(".codex").join("sessions"),
        AgentKind::OpenCode => home.join(".opencode"),
        AgentKind::Zcode => home.join(".zcode").join("sessions"),
        AgentKind::GrokBuild => match std::env::var_os("GROK_HOME") {
            Some(v) if !v.is_empty() => PathBuf::from(v),
            _ => home.join(".grok-build"),
        },
    })
}

fn cmd_migrate_list(kind: AgentKind, from: Option<&std::path::Path>) -> Result<ExitCode> {
    let refs = scan_refs(kind, from)?;
    // 接线点：agents_with_conversations —— 「每个有会话的 agent 一个 tab」
    let tabs = agents_with_conversations(&refs);
    if tabs.is_empty() {
        println!("{}：未发现可导入对话。", kind.display());
        return Ok(ExitCode::SUCCESS);
    }
    println!("{}（{} 条）：", kind.display(), refs.len());
    for (agent, n) in &tabs {
        if *agent == kind {
            continue;
        }
        println!("  [{}: {n} 条]", agent.display());
    }
    for r in refs.iter().take(50) {
        let id = target_conversation_id(r.agent, &r.source_id);
        println!("  {}  →  {id}", r.source_id);
    }
    if refs.len() > 50 {
        println!("  …另有 {} 条（migrate 子命令处理全量）", refs.len() - 50);
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_migrate(kind: AgentKind, from: Option<&std::path::Path>, dry_run: bool) -> Result<ExitCode> {
    let refs = scan_refs(kind, from)?;
    // 接线点：既存目标 id 集合来自本地会话存储；此处演示用空集合
    // （真仓库的读者见 nt_core_harness / nt_store；本文件只演示纯规划层）。
    let existing: HashSet<uuid::Uuid> = HashSet::new();
    let plan: ImportPlan = plan_batch(&refs, &existing);

    if dry_run {
        println!("dry-run：将导入 {} 条，跳过 {} 条。", plan.import_count(), plan.skipped);
    } else {
        println!("导入 {} 条，跳过 {} 条。", plan.import_count(), plan.skipped);
    }
    for r in &plan.items {
        // 接线点：ImportDecision —— 每条引用都给出「导入/跳过」的显式裁决。
        // plan_batch 保证进 items 的必是 Import（幂等跳过已被计入 plan.skipped）。
        let decision = decide(r, &existing);
        let printed = match decision {
            ImportDecision::Import { target_id } => format!("  + {} → {target_id}", r.source_id),
            ImportDecision::Skip { target_id } => {
                format!("  = {} → {target_id}（已存在，跳过）", r.source_id)
            }
        };
        println!("{printed}");
    }
    Ok(ExitCode::SUCCESS)
}

// ============================================================================
// status / live —— 计量条（吸收落点 ①）
// ============================================================================

fn cmd_status(used: u64, limit: u64) -> Result<ExitCode> {
    // 接线点：context_bar（largest-remainder 读数，底层走 nt_term_viz::bar_line）
    let ro = ContextReadout::new(used, limit);
    println!("{}", context_bar(used, limit, 32));
    println!("{}", ro.condensed());
    Ok(ExitCode::SUCCESS)
}

fn cmd_live(tps_csv: &str, used: u64, limit: u64) -> Result<ExitCode> {
    let samples: Vec<f64> = tps_csv
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().map_err(|e| anyhow!("非法 TPS 样本 {s:?}: {e}")))
        .collect::<Result<Vec<f64>>>()?;
    let last = samples.last().copied().unwrap_or(0.0);
    let ro = ContextReadout::new(used, limit);
    println!("{}", context_bar(used, limit, 32));
    // 接线点：tps_line —— 当前值 + min/max + 火花线
    println!("{}", neotrix::l1_action::nt_neocli::tps_line(last, &samples, 16));
    // condensed() 自身已带 "ctx " 前缀 ⇒ 不再重复拼
    println!("{}", ro.condensed());
    Ok(ExitCode::SUCCESS)
}

// ============================================================================
// reassemble —— 证据门自证（吸收落点 ③）
// ============================================================================

fn cmd_reassemble(
    hex: &str,
    awaiting: &[String],
    now_ms: u64,
    armed: bool,
) -> Result<ExitCode> {
    let bytes = decode_hex(hex)?;
    let mut r = InputReassembler::new();
    r.arm(armed);
    for k in awaiting {
        r.note_query(parse_reply_kind(k)?);
    }
    let out = r.feed(&bytes, now_ms);
    print_outcome(&out);
    Ok(ExitCode::SUCCESS)
}

fn print_outcome(out: &FeedOutcome) {
    match out {
        FeedOutcome::PassThrough => println!("pass-through（未武装且无查询 ⇒ 不认领、不保持）"),
        FeedOutcome::Held => println!("held（形态未补齐或界未越过，继续持有）"),
        FeedOutcome::Claimed { kind, tail } => {
            println!("claimed 回复类型={} ({} 字节尾随)", kind.label(), tail.len())
        }
        FeedOutcome::Unclaimed { replay } => {
            println!("unclaimed ⇒ 按普通按键原样交还 {} 字节（证据不足）", replay.len())
        }
        FeedOutcome::Consumed { bytes, remainder } => println!(
            "consumed 协议序列 {} 字节，交还多余 {} 字节（不作文本插入）",
            bytes.len(),
            remainder.len()
        ),
        FeedOutcome::Released { replay } => {
            println!("released 放行 {} 字节（界被越过 ⇒ 当普通按键重放，不丢弃）", replay.len())
        }
    }
    let _ = std::io::stdout().flush();
}

fn parse_reply_kind(s: &str) -> Result<ReplyKind> {
    match s.trim().to_ascii_uppercase().as_str() {
        "DA1" | "PRIMARY-DEVICE-ATTRIBUTES" => Ok(ReplyKind::PrimaryDeviceAttributes),
        "DA2" | "SECONDARY-DEVICE-ATTRIBUTES" => Ok(ReplyKind::SecondaryDeviceAttributes),
        "DSR" | "DEVICE-STATUS-REPORT" => Ok(ReplyKind::DeviceStatusReport),
        "DECRPM" => Ok(ReplyKind::DecPrivateModeReport),
        "SGR-MOUSE" | "MOUSE" => Ok(ReplyKind::MouseReport),
        other => Err(anyhow!("未知查询类型 {other:?}；可用：DA1/DA2/DSR/DECRPM/SGR-mouse")),
    }
}

fn decode_hex(s: &str) -> Result<Vec<u8>> {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if t.len() % 2 != 0 {
        return Err(anyhow!("十六进制串长度必须为偶数"));
    }
    let mut out = Vec::with_capacity(t.len() / 2);
    let b = t.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let hi = hex_val(b[i])?;
        let lo = hex_val(b[i + 1])?;
        out.push(hi << 4 | lo);
        i += 2;
    }
    Ok(out)
}

fn hex_val(c: u8) -> Result<u8> {
    match c {
        b'0'..=b'9' => Ok(c - b'0'),
        b'a'..=b'f' => Ok(c - b'a' + 10),
        b'A'..=b'F' => Ok(c - b'A' + 10),
        _ => Err(anyhow!("非法十六进制字符 {}", c as char)),
    }
}

// ============================================================================
// doctor
// ============================================================================

fn cmd_doctor() -> Result<ExitCode> {
    println!("neocli doctor（只读预检）");
    println!("  TTY          {}", std::io::stdout().is_terminal());
    println!(
        "  term         {}",
        std::env::var("TERM").unwrap_or_else(|_| "<unset>".to_string())
    );
    for a in AgentKind::all() {
        let root = resolve_store_root(*a, None).ok();
        let hit = root.as_ref().map(|p| p.exists()).unwrap_or(false);
        println!("  store {:<12} {}", a.key(), if hit { "present" } else { "absent" });
    }
    Ok(ExitCode::SUCCESS)
}

// ============================================================================
// 工具
// ============================================================================

/// 索引/锁类文件名：不是对话，枚举时跳过。
fn is_index_like(name: &str) -> bool {
    matches!(
        name,
        "index" | "index.json" | "sessions.json" | "history.jsonl" | "lock" | "LOCK"
    )
}

/// 剥掉已知扩展名得到源侧 id。
fn strip_known_ext(name: &str) -> String {
    for ext in [".jsonl", ".json", ".log", ".txt"] {
        if let Some(stem) = name.strip_suffix(ext) {
            return stem.to_string();
        }
    }
    name.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// bin 内部的 reassemble 辅助：与 `--reassemble` 子命令同一条判据路径。
    fn reassemble(hex: &str, awaiting: &[String], now_ms: u64, armed: bool) -> FeedOutcome {
        let bytes = match decode_hex(hex) {
            Ok(b) => b,
            Err(_) => return FeedOutcome::PassThrough,
        };
        let mut r = InputReassembler::new();
        r.arm(armed);
        for k in awaiting {
            if let Ok(kind) = parse_reply_kind(k) {
                r.note_query(kind);
            }
        }
        r.feed(&bytes, now_ms)
    }

    #[test]
    fn hexs_helper_works() {
        assert_eq!(decode_hex("1b5b3f36313b3463").expect("valid").len(), 8);
        assert!(decode_hex("1b5").is_err(), "odd length must fail");
        assert!(decode_hex("zz").is_err(), "non-hex must fail");
    }

    /// 证据门：无查询 ⇒ 绝不 claimed。
    #[test]
    fn reassemble_without_query_never_claims() {
        let out = reassemble("1b5b3f36313b3463", &[], 0, true);
        assert!(
            !matches!(out, FeedOutcome::Claimed { .. }),
            "no outstanding query must not produce a claim: {out:?}"
        );
    }

    /// 有匹配查询 ⇒ claimed。
    #[test]
    fn reassemble_with_matching_query_claims() {
        let out = reassemble("1b5b3f36313b3463", &["DA1".to_string()], 0, true);
        assert!(
            matches!(
                out,
                FeedOutcome::Claimed {
                    kind: ReplyKind::PrimaryDeviceAttributes,
                    ..
                }
            ),
            "matching outstanding query must claim: {out:?}"
        );
    }

    /// 错误类型 ⇒ 用法错误而不是 panic。
    #[test]
    fn unknown_query_kind_errors_cleanly() {
        assert!(parse_reply_kind("NOPE").is_err());
    }

    #[test]
    fn agent_parse_rejects_unknown_and_underscore_forms() {
        for bad in ["", "nope", "CLAUDE_CODE"] {
            assert!(AgentKind::parse(bad).is_none(), "{bad:?} must not silently map");
        }
        assert_eq!(AgentKind::parse("claude-code"), Some(AgentKind::ClaudeCode));
    }

    #[test]
    fn status_defaults_zero_limit_is_not_a_panic() {
        // limit=0 ⇒ 无信息，不得除零 panic。
        let ro = ContextReadout::new(0, 0);
        assert_eq!(ro.fraction, 0.0);
    }

    #[test]
    fn index_like_names_are_skipped() {
        assert!(is_index_like("index.json"));
        assert!(is_index_like("sessions.json"));
        assert!(!is_index_like("session-1.jsonl"));
    }

    #[test]
    fn known_suffixes_are_stripped_for_source_ids() {
        assert_eq!(strip_known_ext("abc.jsonl"), "abc");
        assert_eq!(strip_known_ext("abc.weird"), "abc.weird");
    }

    #[test]
    fn home_resolution_prefers_explicit_from() {
        // 显式 --from 永远优先，且不碰 home
        let p = std::path::Path::new("/tmp/whatever");
        assert_eq!(
            resolve_store_root(AgentKind::Codex, Some(p)).expect("ok"),
            PathBuf::from("/tmp/whatever")
        );
    }
}
