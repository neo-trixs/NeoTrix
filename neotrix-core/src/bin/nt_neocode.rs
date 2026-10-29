//! # neocode — NeoTrix 的终端前端 CLI
//!
//! ## 这是什么
//!
//! `neocode` 把 NeoTrix 的**会话能力**接到终端：一个 `run` 直接开跑（TTY 下走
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
//! | neocode 的每一块 | 落在哪个既有节点 |
//! |---|---|
//! | 参数解析 / 子命令 | 复用 `clap`（neotrix-core 已有依赖），形态对齐 `bin/neobot.rs` 的 `arg_required_else_help` 与 `tests/cli_errors.rs` 的 0/1/2 退出码约定 |
//! | TUI 会话 | `l1_action::nt_tui_app::run_tui_session`（既有，v2 事件驱动） |
//! | 行式回退 | `l1_action::nt_stdin_human::NtStdinHuman`（既有） |
//! | ctx / TPS 计量 | `nt-neocode-rules::nt_neocode_status`（本会话吸收落点，2026-10-13 已抽成独立 crate） |
//! | 会话导入规划 | `nt-neocode-rules::nt_neocode_migrate`（同上） |
//! | 输入重组 + 证据门 | `nt-neocode-rules::nt_neocode_input`（同上） |
//!
//! ## R-P79 接线（三个吸收模块的消费点）
//!
//! 1. `nt_neocode_status::context_bar` / `tps_line` ← `cmd_status` 的 `--live`
//!    （`fn cmd_status` 本体）
//! 2. `nt_neocode_migrate::{AgentKind, ForeignRef, plan_batch, agents_with_conversations,
//!    ImportDecision}` ← `cmd_migrate_list` / `cmd_migrate`（本文件的导入面）
//! 3. `nt_neocode_input::{InputReassembler, ReplyKind, FeedOutcome}` ←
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
// 仅测试引用（非测试路径用全限定 `uuid::Uuid`）；cfg(test) 免正常构建 unused 告警。
#[cfg(test)]
use uuid::Uuid;

use anyhow::{anyhow, Context, Result};
use clap::{Parser, Subcommand};
use nt_neocode_rules::{
    agents_with_conversations, caps_from_env, context_bar, decide, parse_osc11_body, plan_batch,
    plan_compact, rgb_is_dark, select_backend, target_conversation_id, turns_from_jsonl, AgentKind,
    ApprovalPolicy, CompactDecision, CompactInput, ContextReadout, EnvEvidence, FeedOutcome,
    ForeignRef, ImportMap, ImportPlan, InputReassembler, ReplyKind, Sandbox,
    TermCaps, Transcript, Turn, DEFAULT_AUTO_THRESHOLD,
};
use nt_neocode_rules::{guard_non_empty, pairing_health, turns_from_rollout, RolloutReport};
use nt_neocode_rules::{
    apply_keymap, apply_preset, can_act, is_fixed, is_valid_combo, load_config, normalize,
    preset_for, save_config, Action, ExecRefusal, Keymap, NeocodeConfigFile, Preset, Risk,
};
// REA：二进制熔炼复用既有 `neotrix-reabin` 的解析链（BinaryAnalyzer，L3）。
// 不重造解析器 —— 只做 CLI 面的接线（NTS-B10 化为已有）。
use neotrix::l3_embodiment::nt_shield::BinaryAnalyzer;
// E6：cost 显示复用既有 `CostTracker::status_line`（L0 全局单例）。
// 不重造计量 —— 只做 display 层接线（R-P42 强化正例）。
use neotrix::l0_substrate::nt_cost_tracker::COST_TRACKER;
// T6：观测线接生产 —— `trace` 消费 trajectory＋trace_query＋wire 转录
// （映射在 wire.rs；本文件只做 CLI 渲染与 I/O）。
use neotrix::l1_action::nt_io::nt_io_neocodex::wire::{
    events_to_rows, sessions_dir, WireEvent, WireSession,
};
use nt_neocode_rules::{
    failed_indices, fold_long_line, hotspots, sort_hotspots, HotspotSort, ProjectionMode, Query,
    TraceKind, TraceRow,
};

#[derive(Parser)]
#[command(
    name = "neocode",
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
        /// 使用的后端二进制（默认自动：`ntcode` 优先（在 PATH 即用），
        /// 缺席则用 `neotrix run` 子命令形态；可用 `NTCODE_BIN` 显式指定。
        /// 显式值原样直调（裸参形态）；缺席报错给安装指引，不伪造运行。
        #[arg(long, env = "NTCODE_BIN", default_value = "auto")]
        backend: String,
        /// 续最近会话（G1）：把最近 20 条注入上下文，成功后回写本轮。
        /// 行式才回写；TUI 只注入不回写（结果不可捕获）。
        #[arg(long = "continue", conflicts_with = "resume")]
        cont: bool,
        /// 续指定会话（G1）：id 全写或唯一前缀。语义同上。
        #[arg(long, conflicts_with = "cont")]
        resume: Option<String>,
        /// C-2：挂起（Stalled）快照落盘路径，透传 ntcode（裸参后端）。
        #[arg(long = "park-file")]
        park_file: Option<String>,
        /// C-2：从 park 快照续跑，透传 ntcode（裸参后端，须存在）。
        #[arg(long = "resume-park")]
        resume_park: Option<String>,
        /// 输出格式（G2）：`text` 原样透传；`json` 收拢为信封。
        /// `json` 与 TUI 互斥（TUI 要 tty，收拢要管道）。
        #[arg(long, default_value = "text")]
        output_format: String,
        /// 最小上下文运行（G4）：无会话注入、无预设展示；`NEOCODE_BARE=1`
        /// 透传后端（ honored 名单：暂无，后端各自认领）。
        /// 与 `--continue`/`--resume` 互斥（bare 按定义无状态）。
        #[arg(long, conflicts_with_all = ["cont", "resume"])]
        bare: bool,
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

    /// vim 模式交互（按键喂入 TUI，模式切换，撤销）
    Vim {
        /// 操作类型
        #[arg(long)]
        action: String,
        /// 目标模式（normal/insert）
        #[arg(long)]
        mode: Option<String>,
        /// 步数/计数
        #[arg(long)]
        count: Option<usize>,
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

    /// 二进制熔炼（REA）：真实二进制 → BinaryAnalyzer → rea_smelt 收据
    ///
    /// ⭐ 复用既有 `neotrix-reabin` 的解析链，不重造。支持 ELF32/ELF64/
    /// Mach-O/PE 三格式。这是「外部技术接到生产可用」(R-P79) 的闭环。
    Rea {
        /// 待熔炼的二进制路径（可多个）
        #[arg(required = true)]
        paths: Vec<String>,
        /// 只打印分析 JSON，不写收据
        #[arg(long)]
        json: bool,
        /// 打印前 N 个导入/导出函数名
        #[arg(long)]
        verbose: bool,
    },

    /// 单次非交互执行（CI/脚本）：委派给 `neotrix exec --json`
    ///
    /// ⭐ 对标 Pi print 模式＋OpenCode `-p`。`entry` 模块是 neotrix bin 私有
    /// （`main.rs:8 mod entry;`），bin 间不得直调 ⇒ 与 `run`→`ntcode`
    /// 同构，走子进程委派 + 退出码透传。不重造执行器（NTS-B10）。
    Exec {
        /// 提示词（缺省时与 --file/--pipe 二选一必填其一，由后端校验）
        prompt: Option<String>,
        /// 从文件读提示词（透传 `--file`）
        #[arg(long, short = 'f')]
        file: Option<PathBuf>,
        /// 从 stdin 读提示词（透传 `--pipe`，stdin 由子进程继承）
        #[arg(long)]
        pipe: bool,
        /// JSONL 流式输出（透传 `--json`）
        #[arg(long)]
        json: bool,
        /// 执行超时秒数（透传 `--timeout`）
        #[arg(long, default_value_t = 60)]
        timeout: u64,
        /// 沙箱模式（CX-X2 Codex 双轴；值透传后端，非法值 fail-closed）
        #[arg(long, short = 's', value_name = "MODE")]
        sandbox: Option<String>,
        /// 审批策略（CX-X2 Codex 双轴；值透传后端，非法值 fail-closed）
        #[arg(long = "ask-for-approval", short = 'a', value_name = "POLICY")]
        ask_approval: Option<String>,
        /// 自动模式（D9：deny 照拦＋显式 ask 转自动放行；无规则按基线）
        #[arg(long)]
        auto: bool,
        // 规则门（W3-B2b）：`[rules]` deny/ask 即拒（ask 非交互按拒）；
        // Plan 预设拒执行。基线 approval-Ask 按现状放行。
        /// 使用的后端二进制（默认 `neotrix`，可用 `NEOTRIX_BIN` 覆盖）
        #[arg(long, env = "NEOTRIX_BIN", default_value = "neotrix")]
        backend: String,
    },

    /// 会话压缩规划：算该不该压、压多少（E2b）
    ///
    /// 规划层（`plan_compact`/`preview`）在 nt-neocode-rules 已绿；
    /// 本子命令只做接线＋展示（无会话句柄 ⇒ 只规划不改状态）。
    /// 会话轮折叠执行器已于 T3 在 drive 内落地（`run_rounds` 轮尾自动处理，
    /// fraction＝轮预算占用率；见 DESIGN-NEOCODE-T3-COMPACT-2026-10-17）。
    /// `CompactionPipeline`（core gwt）管的是目标历史裁剪，不是会话轮折叠，
    /// 名字同不等于语义同 —— 此前注释指错了路，已更正。
    Compact {
        /// 当前轮数
        #[arg(long)]
        turns: usize,
        /// 已用 token（与 status 同源）
        #[arg(long, default_value_t = 0)]
        used: u64,
        /// 上下文上限
        #[arg(long, default_value_t = 0)]
        limit: u64,
        /// 保留最近 N 轮
        #[arg(long, default_value_t = 10)]
        keep: usize,
        /// 强制压缩（绕过自动阈值；显式 /compact 语义）
        #[arg(long)]
        force: bool,
        /// 已到停止点（DS-Bot 吸收）：写 handoff note 另起 part，不折叠
        #[arg(long)]
        at_stopping_point: bool,
    },

    /// 环境预检（只读；U4 让路完成：主名 `env`，`doctor` 留可见别名过渡——
    /// neobot 侧 `doctor` 不动，本侧旧调用不断）。
    #[command(name = "env", visible_alias = "doctor")]
    Doctor,

    /// 显示生效配置（keymap＋预设只读展示；写路径见 crate roundtrip 测试）
    ///
    /// E8 配置层 bin 面：只读展示。缺文件 ⇒ 显示默认；坏文件 ⇒ 打 warning
    /// 照显默认（fail-soft，与 doctor 同构）。改配置走 `config set-preset`。
    Config {
        #[command(subcommand)]
        action: Option<ConfigAction>,
    },

    /// 权限预设矩阵展示（E5b）：当前预设＋三档风险判定。全 3 预设照显，
    /// 不做“当前值”单点默认 —— 未配置不断言生效值（fail-soft 只读面）。
    /// 只读；改走 `config set-preset`。
    Permission,

    /// 本地会话读写（E1）：裸 `session` = 列表（只读）；`show` 看消息；
    /// `delete` 删会话（必须加 `--yes`，无旗只报不删）。
    /// 与 neobot `convo`（建组/DM 全管理）分工：neocode 管运维面（看/删），
    /// 建会话走 `migrate` 导入或 neobot 端。
    Session {
        #[command(subcommand)]
        action: Option<SessionAction>,
    },
    /// 发一条通知（C1：hooks/OSC 之外的人工/CLI 触发口）。
    Notify(NotifyArgs),
    /// 图片预览（P1-3）：Kitty 终端发射图形序列，其余终端文本回退卡；
    /// 非 PNG 即用法错（退出码 2），不静默。
    Img {
        /// PNG 图片路径。
        path: PathBuf,
    },
    /// 轨迹视图（T6）：neocodex 会话转录 → 时间线／失败点／热点（只读）。
    ///
    /// 裸 `trace` = 列出可用会话；`trace <id>` = 视图。
    /// 数据源＝`<data_dir>/neocodex/sessions/<id>.jsonl`（与桌面 app 同源）。
    Trace {
        /// 会话 id（缺省＝列出可用会话）。
        id: Option<String>,
        /// 查询谓词（`tool: kind: turn: err: >Ns|>Nms tok>N[k|m]`，空白分隔 AND 叠加）。
        #[arg(long)]
        query: Option<String>,
        /// 切热点视图并排序（count|span|recency|time|tokens）。
        #[arg(long)]
        sort: Option<String>,
        /// 墙钟投影（默认等分；块间间隔＝相邻首行时戳差）。
        #[arg(long)]
        wallclock: bool,
        /// 塌陷空闲阈值 ms（优先于 --wallclock；间隔超此值计入塌陷）。
        #[arg(long)]
        idle_ms: Option<u64>,
    },
}

/// `session` 子命令动作。
#[derive(Subcommand)]
enum SessionAction {
    /// 列出本地会话（只读，默认动作）。
    List,
    /// 看一个会话的消息（id 全写或唯一前缀）。
    Show {
        /// 会话 id（全 UUID 或唯一前缀）。
        id: String,
    },
    /// 删除一个会话（必须加 `--yes`；无旗只报条目不删）。
    Delete {
        /// 会话 id（全 UUID 或唯一前缀）。
        id: String,
        /// 确认执行删除。
        #[arg(long)]
        yes: bool,
    },
}

/// `config` 子命令动作。
#[derive(Subcommand)]
enum ConfigAction {
    /// 设置权限预设并持久化到 neocode.toml（E5b）。
    ///
    /// 未知预设名 ⇒ 用法错误（fail-closed，不猜不回落）。
    /// 用户改自己配置 ≠ agent 动作，故本命令不受预设门控
    /// （dsh-TUI settings 自动保存同理）。
    SetPreset {
        /// 预设名：standard / plan / full-access
        name: String,
    },
    /// 改键写路径（B-4）：`neocode config keymap-set ctrl+y=paste`。
    ///
    /// 标签合法值＝动作标签（`Action::from_label`；`neocode config` 一览可见）
    /// 或 `unbind`（显式解绑，落盘为 `组合 = "unbind"`）。校验先于落盘
    /// （fail-closed）：固定键/重复占用/未知标签一律拒绝且不动文件。
    KeymapSet {
        /// `组合=标签`（如 `ctrl+y=paste`、`ctrl+v=unbind`）。
        spec: String,
    },
    /// 移除改键覆写（回落默认/无绑定）：`neocode config keymap-remove ctrl+v`。
    KeymapRemove {
        /// 组合（如 `ctrl+v`）。
        combo: String,
    },
}

/// `notify` 参数（C1 CLI 面）：hooks/OSC 之外的人工触发口。
///
/// 档位来自 `NEOCODE_NOTIFY_ROUTE`（未设=silent，绝不默认打扰）。
#[derive(clap::Args, Debug)]
struct NotifyArgs {
    /// 通知标题（必填；trim 后空即用法错误）
    title: String,
    /// 正文（可选）
    #[arg(long, default_value = "")]
    body: String,
    /// 来源（工具/hook 名；可选）
    #[arg(long, default_value = "")]
    source: String,
    /// 目标（会话 id / agent 名；可选）
    #[arg(long, default_value = "")]
    target: String,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            // 错误走 stderr，退出码 1（运行期错误）
            eprintln!("neocode: {e:#}");
            ExitCode::from(1)
        }
    }
}

/// C-2：续跑快照存在性校验（fail-fast；假续跑比不续跑更坏）。纯路径检查，易单测。
fn validate_resume_park(resume_park: Option<&str>) -> Result<()> {
    if let Some(p) = resume_park {
        if !std::path::Path::new(p).exists() {
            return Err(anyhow!("--resume-park 快照不存在：{p}"));
        }
    }
    Ok(())
}

/// C-2：park 旗仅 ntcode（裸参）后端支持——`neotrix run` 无对应旗，fail-closed，不静默丢。
#[cfg(test)] // 仅测试引用（生产 park 校验：run_argv 内联 + validate_resume_park）
fn validate_park_backend(shape: BackendShape, park_file: Option<&str>, resume_park: Option<&str>) -> Result<()> {
    if park_file.is_some() || resume_park.is_some() {
        match shape {
            BackendShape::Bare => Ok(()),
            BackendShape::NeotrixRun => Err(anyhow!("--park-file/--resume-park 仅 ntcode 后端支持")),
        }
    } else {
        Ok(())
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
            backend,
            cont,
            resume,
            output_format,
            bare,
            park_file,
            resume_park,
        } => cmd_run(&goal, line, tui, max_rounds, &backend, cont, resume.as_deref(), park_file.as_deref(), resume_park.as_deref(), &output_format, bare, &load_rules_config(), load_effective_preset().0, managed_only_effective()),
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
        Commands::Vim { action, mode, count } => cmd_vim(action, mode, count),
        Commands::Status { used, limit } => cmd_status(used, limit),
        Commands::Live { tps, used, limit } => cmd_live(&tps, used, limit),
        Commands::Reassemble {
            hex,
            awaiting,
            now_ms,
            armed,
        } => cmd_reassemble(&hex, &awaiting, now_ms, armed),
        Commands::Rea {
            paths,
            json,
            verbose,
        } => cmd_rea(&paths, json, verbose),
        Commands::Exec {
            prompt,
            file,
            pipe,
            json,
            timeout,
            sandbox,
            ask_approval,
            backend,
            auto,
        } => cmd_exec(
            prompt.as_deref(),
            file.as_deref(),
            pipe,
            json,
            timeout,
            &backend,
            sandbox.as_deref(),
            ask_approval.as_deref(),
            &load_rules_config(),
            load_effective_preset().0,
            auto,
            managed_only_effective(),
        ),
        Commands::Compact {
            turns,
            used,
            limit,
            keep,
            force,
            at_stopping_point,
        } => cmd_compact(turns, used, limit, keep, force, at_stopping_point),
        Commands::Doctor => cmd_doctor(),
        Commands::Config { action } => match action {
            None => cmd_config(),
            Some(ConfigAction::SetPreset { name }) => {
                cmd_config_set_preset(&default_neobot_config_path(), &name)
            }
            Some(ConfigAction::KeymapSet { spec }) => {
                cmd_config_keymap_set(&default_config_path(), &spec)
            }
            Some(ConfigAction::KeymapRemove { combo }) => {
                cmd_config_keymap_remove(&default_config_path(), &combo)
            }
        },
        Commands::Permission => cmd_permission(),
        Commands::Notify(args) => cmd_notify(&args.title, &args.body, &args.source, &args.target),
        Commands::Img { path } => cmd_img_show(&path),
        Commands::Session { action } => match action {
            None | Some(SessionAction::List) => cmd_session_list(),
            Some(SessionAction::Show { id }) => cmd_session_show(&id),
            Some(SessionAction::Delete { id, yes }) => cmd_session_delete(&id, yes),
        },
        Commands::Trace { id, query, sort, wallclock, idle_ms } => cmd_trace(
            id.as_deref(),
            query.as_deref(),
            sort.as_deref(),
            wallclock,
            idle_ms,
            &sessions_dir(),
        ),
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

/// 跑一个目标。
///
/// run 后端形态（U1）：`ntcode` 吃裸参，`neotrix` 吃 `run` 子命令。
/// 形态判据只看文件名含不含 `neotrix` —— 显式路径照样认（`/x/neotrix`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BackendShape {
    /// `ntcode "<goal>" [--line|--tui] --max-rounds N`。
    Bare,
    /// `neotrix run [--headless] <prompt>`（无 max-rounds 对应项，见下）。
    NeotrixRun,
}

fn backend_shape_of(requested: &str) -> BackendShape {
    let stem = std::path::Path::new(requested)
        .file_name()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if stem.contains("neotrix") {
        BackendShape::NeotrixRun
    } else {
        BackendShape::Bare
    }
}

/// PATH 里找不找得到（doctor_backends 同律；此处独立小函数，
/// 不动 doctor 已测路径）。
fn backend_present(name: &str) -> bool {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|d| d.join(name))
        .any(|p| p.is_file())
}

/// 后端解析：显式值原样直调（缺席即错）；`auto` 按 ntcode→neotrix 顺序取首个在位者。
/// 都缺席 ⇒ 可操作错误（装谁、怎么装，不假装跑过）。
fn resolve_run_backend(requested: &str) -> anyhow::Result<(String, BackendShape)> {
    if requested != "auto" {
        if backend_present(requested) || std::path::Path::new(requested).is_file() {
            return Ok((requested.to_owned(), backend_shape_of(requested)));
        }
        return Err(anyhow::anyhow!(
            "后端 {requested:?} 不在 PATH。可用：`ntcode`（全功能）或 `neotrix`（run 子命令形态）；或用 --backend <path> / NTCODE_BIN 指定"
        ));
    }
    for candidate in ["ntcode", "neotrix"] {
        if backend_present(candidate) {
            return Ok((candidate.to_owned(), backend_shape_of(candidate)));
        }
    }
    Err(anyhow::anyhow!(
        "默认后端都不在 PATH（找过 ntcode、neotrix）。请先安装其一，或用 --backend <path> / NTCODE_BIN 指定"
    ))
}

/// 组装子进程参数。返回（argv[1..]，注记行）。注记必须打印 ——
/// 丢掉用户给的 flag 还不说，等于撒谎（max-rounds 在 neotrix 形态下无对应项）。
/// ⛔ 勿把 NeotrixRun 的 max-rounds 改成「透传」：`neotrix run` 无此旗，
/// 2026-10-19 真机实证（`neotrix run "x" --max-rounds 3` → clap
/// `unexpected argument`，RC=2；`--help` 与 Commands::Run 源码均无此字段）；
/// f49c241b2 曾误信「同名旗」改透传 ⇒ 后端启动即败。此结论锁在 `run_argv_shapes`
/// （NeotrixRun 两例均断言注记、断言 argv 不含该旗）。
fn run_argv(
    shape: BackendShape,
    goal: &str,
    line: bool,
    tui: bool,
    max_rounds: usize,
    park_file: Option<&str>,
    resume_park: Option<&str>,
) -> (Vec<String>, Vec<String>) {
    match shape {
        BackendShape::Bare => {
            let mut argv = vec![goal.to_owned()];
            if line {
                argv.push("--line".to_owned());
            }
            if tui {
                argv.push("--tui".to_owned());
            }
            argv.push("--max-rounds".to_owned());
            argv.push(max_rounds.to_string());
            if let Some(p) = park_file {
                argv.push("--park-file".to_owned());
                argv.push(p.to_owned());
            }
            if let Some(p) = resume_park {
                argv.push("--resume-park".to_owned());
                argv.push(p.to_owned());
            }
            (argv, Vec::new())
        }
        BackendShape::NeotrixRun => {
            let mut argv = vec!["run".to_owned(), goal.to_owned()];
            if line {
                argv.push("--headless".to_owned());
            }
            // max-rounds 无对应项：注记＋忽略（见函数文档 ⛔ 条；勿改透传 —— 子进程会 clap 拒收）。
            let notes = vec![
                "neotrix run 不接受 --max-rounds（其轮次由 approval/sandbox 控），已忽略本轮用户的 rounds 值"
                    .to_owned(),
            ];
            (argv, notes)
        }
    }
}
/// 续跑上下文块（G1 纯函数）：最近 20 条 + 出处头 + 任务分隔。
/// 超 20 条注记条数（截断不告等于让后端以为“这就是全部”）。
fn continue_context(title: &str, messages: &[(String, String)]) -> String {
    const KEEP: usize = 20;
    let total = messages.len();
    let start = total.saturating_sub(KEEP);
    let mut out = format!("[neocode-continue title={title:?} 最近{}条", total - start);
    if start > 0 {
        out.push_str(&format!("（另有 {start} 条更早未注入）"));
    }
    out.push_str("]\n");
    for (role, text) in &messages[start..] {
        out.push_str(role);
        out.push_str(": ");
        out.push_str(text);
        out.push('\n');
    }
    out.push_str("---\n");
    out
}

/// G2 信封：`{"response":..,"exit":..}`（无 stats —— 后端不统一报数，
/// 编一个就是伪造遥测；要加等后端先报）。
fn json_envelope(response: &str, exit: i32) -> String {
    serde_json::json!({"response": response, "exit": exit}).to_string()
}

/// **委派而非重组装**：会话驱动器是既有的 `ntcode` 二进制
/// （`bin/ntcode.rs`，其引擎组装 ~160 行且与它自己的参数深度耦合）。
/// 在这里复制一份 = 造平行模块，正是 NTS-B10 与上游架构文档共同禁止的。
/// ⇒ `neocode run` 只做路由/兜底，把 turn 交给已接线的那个。
fn cmd_run(
    goal: &str,
    line: bool,
    tui: bool,
    max_rounds: usize,
    backend: &str,
    cont: bool,
    resume: Option<&str>,
    park_file: Option<&str>,
    resume_park: Option<&str>,
    output_format: &str,
    bare: bool,
    rules_cfg: &NeocodeConfigFile,
    eff_preset: Option<Preset>,
    managed_only: bool,
) -> Result<ExitCode> {
    if goal.trim().is_empty() {
        return Err(anyhow!("目标不能为空"));
    }
    // G2：格式门（text|json；其余不猜）。
    if output_format != "text" && output_format != "json" {
        return Err(anyhow!(
            "未知输出格式 {output_format:?}；可用：text / json"
        ));
    }
    // W3-B14：run 门（与 exec 同合成序：预设地基→规则覆盖；spawn 前拦）。
    // run 委派整轮会话（含写）⇒ Plan 下拒；默认 Standard/无规则照常放行。
    // P0-1 v2.1：托管令经门参（调用方由进程环境读；单测直传，不碰 HOME）。
    run_gate_check(rules_cfg, eff_preset, backend, managed_only, goal)?;

    let use_tui = if line {
        false
    } else if tui {
        true
    } else {
        std::io::stdout().is_terminal()
    };
    // G2：json 要收拢输出，TUI 要 tty —— 互斥，显式拒（不静默降级任一边）。
    if output_format == "json" && use_tui {
        return Err(anyhow!("--output-format json 需行式输出（加 --line）；TUI 结果不可收拢"));
    }

    // G1：会话续跑（续最近 / 按 id）。只要开了续跑就读库 ——
    // 读不到（无会话/坏 id）显式失败，不跑一个“假装续上”的空轮。
    let continued: Option<(String, String)> = if cont || resume.is_some() {
        let store = open_local_store()?;
        let convo_id = match resume {
            Some(id) => resolve_convo_id(&store, id)?,
            None => {
                // `list_conversations` 已按最后活跃倒序（store 契约），首个即最近。
                // 不自己再按字符串排（RFC3339 变宽，字符串比较不可靠）。
                let convos = store
                    .list_conversations()
                    .map_err(|e| anyhow::anyhow!("读会话失败：{e:#}"))?;
                convos
                    .first()
                    .map(|c| c.id.clone())
                    .ok_or_else(|| anyhow::anyhow!("无可续会话（库空）：先跑一轮或 migrate 导入"))?
            }
        };
        let convo = store
            .get_conversation(&convo_id)
            .map_err(|e| anyhow::anyhow!("读会话失败：{e:#}"))?
            .ok_or_else(|| anyhow::anyhow!("会话 {convo_id:?} 已不在库中"))?;
        let messages = store
            .list_messages(&convo_id)
            .map_err(|e| anyhow::anyhow!("读消息失败：{e:#}"))?;
        let pairs: Vec<(String, String)> = messages
            .iter()
            .map(|m| (m.role.clone(), m.text.clone()))
            .collect();
        Some((convo_id, continue_context(&convo.title, &pairs)))
    } else {
        None
    };
    // 生效 prompt = 上下文 + 目标（上下文在前是背景，目标在后是任务）。
    let effective_goal;
    let prompt = match continued.as_ref() {
        Some((_, context)) => {
            effective_goal = format!("{context}\n{goal}");
            effective_goal.as_str()
        }
        None => goal,
    };

    // U1：后端解析（auto→在位者；显式值原样直调+存在性检查）。
    // 解析在播报之前 —— 失败的是“找不到后端”，播报“发往某后端”再失败等于撒谎。
    let (backend_bin, shape) = resolve_run_backend(backend)?;
    // C-2：park 旗仅 ntcode（裸参）后端支持；`neotrix run` 无对应旗 ⇒ fail-closed，不静默丢。
    if (park_file.is_some() || resume_park.is_some()) && !matches!(shape, BackendShape::Bare) {
        return Err(anyhow!("--park-file/--resume-park 仅 ntcode 后端支持"));
    }
    // C-2：续跑快照须先存在（假续跑比不续跑更坏）。
    if let Err(e) = validate_resume_park(resume_park) {
        return Err(e);
    }
    // 现状播报（ctx 条此时还没有真实占用 ⇒ 0/0 = 无信息，读数为 0%）
    println!(
        "neocode run → {backend_bin}：goal={goal:?} tui={use_tui} max_rounds={max_rounds}"
    );
    println!(
        "  mode {}",
        if use_tui {
            "fullscreen TUI (nt_tui_app)"
        } else {
            "line (nt_stdin_human)"
        }
    );
    if let Some((convo_id, _)) = continued.as_ref() {
        println!("  continue   {convo_id}");
    }
    // E5b 余量：展示有效预设（人类路径；执行约束在后端，见 ConfigAction 文档）。
    // G4 bare 跳过展示（最小上下文连“当前是谁”都不读）。
    if !bare {
        println!("  preset     {}", preset_label_for(&default_config_path()));
    } else {
        println!("  note         bare：最小上下文（无会话注入、无预设展示）");
    }

    // 输出矩阵：json 恒收拢；text+TUI 透传（交互不可收）；text+行式仅续跑时收拢
    // （要回写必须先拿到结果；新鲜轮保持流式透传不变）。
    // TUI+续跑：只注入不回写（结果不可捕获）—— 注记，不静默。
    let capture = output_format == "json" || (continued.is_some() && !use_tui);
    if continued.is_some() && use_tui {
        println!("  note         TUI 模式只注入上下文，不回写结果");
    }
    let (argv, notes) = run_argv(shape, prompt, line, tui, max_rounds, park_file, resume_park);
    for note in &notes {
        println!("  note         {note}");
    }
    let mut child = std::process::Command::new(&backend_bin);
    for arg in &argv {
        child.arg(arg);
    }
    // G4：bare 契约透传（honored 名单暂无；环境变量是给后端认领的钩子）。
    // 改名兼容：新旧双设 —— 后端读哪边无在仓证据，漏一边即静默断契约。
    if bare {
        child.env("NEOCODE_BARE", "1");
        child.env("NEOCLI_BARE", "1");
    }
    // ⛔ 二选一：收拢用 output()，透传用 status() —— 绝不同时调两次，
    // 后端跑两遍等于同一目标执行两次（计费/副作用双份）。
    if capture {
        child.stdout(std::process::Stdio::piped());
    }
    if !capture {
        let status = child.status().map_err(|e| {
            // 解析时已做存在性检查，走到这里是 TOCTOU（解析后被删）——
            // 照样给出可操作错误，不假装跑过。
            anyhow::anyhow!(
                "无法启动后端 {backend_bin:?}：{e}。请确认它仍在 PATH 中，\
                 或用 --backend <path> / NTCODE_BIN 指定"
            )
        })?;
        let code = status.code().unwrap_or(1);
        // P0-1 v2：PostToolUse（Run 委派完成点；advisory——失败/deny 不拦本轮）。
        fire_post_tool_use_hooks("Run", rules_cfg, managed_only, goal, code)?;
        return Ok(ExitCode::from(code as u8));
    }
    let output = child.output().map_err(|e| {
        anyhow::anyhow!(
            "无法启动后端 {backend_bin:?}：{e}。请确认它仍在 PATH 中，\
             或用 --backend <path> / NTCODE_BIN 指定"
        )
    })?;
    let code = output.status.code().unwrap_or(1);
    // P0-1 v2：PostToolUse（capture 路径同点；advisory）。
    fire_post_tool_use_hooks("Run", rules_cfg, managed_only, goal, code)?;
    let stdout_text = String::from_utf8_lossy(&output.stdout).into_owned();
    // G1 回写：仅续跑 + 行式收拢 + 后端成功 + 结果非空。四条全齐才写库 ——
    // 缺一条都不写（失败轮/空结果进库等于污染会话史）。
    if let Some((convo_id, _)) = continued.as_ref() {
        if code == 0 && !stdout_text.trim().is_empty() {
            let store = open_local_store()?;
            if store.get_conversation(convo_id)?.is_some() {
                store.append_message(convo_id, "user", goal.trim())?;
                store.append_message(convo_id, "assistant", stdout_text.trim())?;
                println!("  continued  {convo_id}（本轮已回写）");
            }
        } else if code != 0 {
            println!("  note         后端退出码 {code}，本轮不回写");
        }
    }
    if output_format == "json" {
        println!("{}", json_envelope(&stdout_text, code));
    } else {
        print!("{stdout_text}");
        // ★ P0-3 用量账本：跨进程包装层不造数字 —— cmd_run 拿不到本轮真值（后端是独立进程）。
        // 实测用量由后端轮循环上报（ntcode 终态打印 `[usage: ...]` 行，随上文实录透传；
        // 晶体 Episode 亦留同字段审计行）。此处曾硬编码 max_rounds+全零 —— 假账本，2026-10-17 删。
    }
    // 透传后端退出码（neocode 不加自己的语义）
    Ok(ExitCode::from(code as u8))
}

/// CX-X2：`--sandbox` 值校验＋规范串透传。未知 ⇒ fail-closed Err（不猜）。
///
/// `run` 不同理故不并入：`ntcode` 裸参无沙箱旗，`neotrix run` 的 `--sandbox`
/// 是另一套值域（`read-only|workspace-write|disabled|docker`，见 `main.rs`），
/// Codex 值硬塞过去等于误译 —— 只给 exec 加（其后端走 Codex 双轴）。
fn exec_sandbox_arg(raw: Option<&str>) -> Result<Option<String>> {
    match raw {
        None => Ok(None),
        Some(s) => match Sandbox::parse(s) {
            Some(m) => Ok(Some(m.key().to_owned())),
            None => Err(anyhow!(
                "未知 --sandbox {s:?}；可用：read-only / workspace-write / danger-full-access"
            )),
        },
    }
}

/// CX-X2：`--ask-for-approval` 值校验＋规范串透传（同上，fail-closed）。
fn exec_approval_arg(raw: Option<&str>) -> Result<Option<String>> {
    match raw {
        None => Ok(None),
        Some(s) => match ApprovalPolicy::parse(s) {
            Some(p) => Ok(Some(p.key().to_owned())),
            None => Err(anyhow!(
                "未知 --ask-for-approval {s:?}；可用：untrusted / on-request / on-failure / never"
            )),
        },
    }
}

// ============================================================================
// W3-B2b：exec 门装配（纯判定抽出，可单测；spawn 仍在 cmd_exec）
// ============================================================================

/// 规则配置文件加载：默认路径＋neocli 兼容回退（与 `load_effective_preset` 同律）。
///
/// 缺文件 ⇒ 默认（无规则）；坏文件 ⇒ stderr 警告＋默认（fail-soft ——
/// 规则是 opt-in 加固层，无规则即无覆盖；`--json` 纯净：警告一律 eprintln）。
fn load_rules_config() -> NeocodeConfigFile {
    let home = dirs::home_dir().unwrap_or_default();
    let text = std::fs::read_to_string(home.join(".config").join("neotrix").join("neocode.toml"))
        .or_else(|_| {
            std::fs::read_to_string(home.join(".config").join("neotrix").join("neocli.toml"))
        })
        .unwrap_or_default();
    match nt_neocode_rules::parse_config(&text) {
        Ok(f) => {
            // P0-1 v2 装载期注记（未接线事件／if 无工具上下文／async 降级）：
            // 「配了以为生效」是最坏的静默——见即明（DESIGN §D8.7）。
            for n in nt_neocode_rules::hook_config_notes(&f) {
                eprintln!("neocode hooks：{n}");
            }
            f
        }
        Err(e) => {
            eprintln!("neocode rules：配置解析失败（{e}），规则表按空处理");
            NeocodeConfigFile::default()
        }
    }
}

/// exec 预设解析：双旗齐全 → 矩阵映射（自相矛盾即 Err，fail-closed）；
/// 否则配置有效预设；再否则 Standard（现状延续）。
fn resolve_exec_preset(
    sandbox: Option<&str>,
    approval: Option<&str>,
    cfg_preset: Option<Preset>,
) -> Result<Preset> {
    match (sandbox, approval) {
        (Some(s), Some(a)) => {
            let sb = Sandbox::parse(s)
                .ok_or_else(|| anyhow!("未知 --sandbox {s:?}（上游校验已过，此处兜底）"))?;
            let ap = ApprovalPolicy::parse(a)
                .ok_or_else(|| anyhow!("未知 --ask-for-approval {a:?}（上游校验已过，此处兜底）"))?;
            preset_for(sb, ap).ok_or_else(|| {
                anyhow!("自相矛盾的组合：{s} ＋ {a}（全开而犹问）；danger-full-access 只配 never")
            })
        }
        _ => Ok(cfg_preset.unwrap_or(Preset::Standard)),
    }
}

/// P0-2：可交互 TTY 下 ask 当面问（stdin 行式 y/N，allow-once＋note；
/// 非 TTY 沿旧路按拒，CX-X2 不变）。`tty` 与读行皆注入供单测
/// （生产传真 stdin/stdout 双 TTY＋真 stdin 读行）。
fn ask_interactive_allow_with(
    tool: &str,
    tty: bool,
    read_line: &mut dyn FnMut() -> Option<String>,
) -> bool {
    if !tty {
        return false;
    }
    println!("neocode: {tool} 需要审批（[rules] ask 表命中）：批准执行一次？[y/N]");
    matches!(read_line(), Some(line) if nt_neocode_rules::decide_ask_answer(&line))
}

/// P0-1 hooks 发射统一入口（v2：执行下沉 `l1_action::nt_hook_exec`——
/// command/http/mcp 三型＋超时/预算/记账行全在 lib，bin 只管装载面/呈现/
/// 拒绝文案；禁双实现）。
///
/// 呈现：notes 原样（跳过/失败诊断）；已执行行（`row_visible`）以
/// `  note         hook: {event}/{id} {verdict} {dur}ms` 打 stderr ——
/// D4 记账在 bin 侧的可观测面（TUI 侧入实录，同一 lib 政策防漂移）。
/// deny：仅 PreToolUse／UserPromptSubmit 转 Err（§D8.2 矩阵）；其余事件仅记行。
fn fire_event_hooks(
    event: nt_neocode_rules::HookEvent,
    cfg: &NeocodeConfigFile,
    managed_only: bool,
    tool: Option<(&str, &str)>,
    event_json: &str,
) -> Result<()> {
    use neotrix::l1_action::nt_hook_exec::{
        default_mcp_data_dir, fire_hooks, now_unix_millis, row_line, row_visible, HookFireEnv,
        HookToolCtx,
    };
    use nt_neocode_rules::{hook_handlers_for, HookEvent};
    let tool_name = tool.map(|(t, _)| t).unwrap_or("");
    let (specs, skipped) = hook_handlers_for(cfg, event, tool_name);
    if skipped > 0 {
        eprintln!("neocode hook：{skipped} 个正则 matcher 跳过（v1 无正则引擎）");
    }
    if specs.is_empty() {
        return Ok(());
    }
    let mcp_dir = default_mcp_data_dir();
    let env = HookFireEnv {
        mcp_data_dir: &mcp_dir,
        now_ms: now_unix_millis(),
    };
    let out = fire_hooks(
        &specs,
        event,
        managed_only,
        tool.map(|(t, a)| HookToolCtx {
            tool: t,
            tool_args: a,
        }),
        event_json,
        &env,
    );
    for n in &out.notes {
        eprintln!("{n}");
    }
    for row in &out.rows {
        if row_visible(row.verdict) {
            eprintln!("  note         {}", row_line(row));
        }
    }
    if let Some(d) = out.denied {
        if matches!(event, HookEvent::PreToolUse | HookEvent::UserPromptSubmit) {
            return Err(anyhow!(
                "{tool_name} 被 hook 拒绝（hook={}/{}）：{}",
                event.name(),
                d.handler_id,
                d.reason
            ));
        }
    }
    Ok(())
}

/// B7 托管令生效值（requirements 侧；config display 同律；缺文件即 false）。
/// P0-1 v2：实现单源在 lib（`nt_hook_exec::managed_only_from_requirements`——
/// TUI 宿主 ntcode 同读），本函数只作 bin 内别名。
/// P0-1 v2.1 收口：唯一生产读点＝各命令 dispatch 调用方；`cmd_run`/`cmd_exec`
/// 一律走 `managed_only` 门参（行为级可钉，单测不碰 HOME）。
fn managed_only_effective() -> bool {
    neotrix::l1_action::nt_hook_exec::managed_only_from_requirements()
}

/// hook 面入参上限＝64KiB（C4a 截断律；与 exec 面同数——`nt_hook_exec.rs` 里
/// command stdout 与 http body 两处 `.take(65536)`）。
const HOOK_INPUT_CAP_BYTES: usize = 64 * 1024;
/// 截断尾标（截断不告等于撒谎；机器消费面取稳定短串）。
const HOOK_INPUT_TRUNC_MARK: &str = "…[truncated]";

/// 入参截断（C4a）：按字节上限截断，**char 边界安全**（回退到最近边界）；未超限原样。
fn cap_hook_input(s: &str) -> String {
    if s.len() <= HOOK_INPUT_CAP_BYTES {
        return s.to_string();
    }
    let mut end = HOOK_INPUT_CAP_BYTES - HOOK_INPUT_TRUNC_MARK.len();
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = String::with_capacity(end + HOOK_INPUT_TRUNC_MARK.len());
    out.push_str(&s[..end]);
    out.push_str(HOOK_INPUT_TRUNC_MARK);
    out
}

/// payload 的 `tool_input` 字段（C4a，§D8.13）：对象 `{<键>: <串>}`——
/// Run→`goal`（goal 原文）；Exec→`prompt`（prompt 或空串）；其余工具→`args`（兜底）。
/// 值过 [`cap_hook_input`]（截断律）。
fn tool_input_value(tool: &str, tool_args: &str) -> serde_json::Value {
    let key = match tool {
        "Run" => "goal",
        "Exec" => "prompt",
        _ => "args",
    };
    let mut obj = serde_json::Map::new();
    obj.insert(
        key.to_string(),
        serde_json::Value::String(cap_hook_input(tool_args)),
    );
    serde_json::Value::Object(obj)
}

/// PreToolUse hook 发射（P0-1 门接线：deny 即拒，原因行带 hook 标识；
/// managed-only 下非托管源（配置文件即 SettingsFile）跳过＋note；
/// 正则 matcher 跳过数注记，不静默）。
///
/// B-4（if 执行面）：`if` 条件以工具名＋`tool_args` 求值（`IfRule::matches`）；
/// 未命中＝常规未激活，静默跳过（非异常，不注记）。
/// `tool_args` 口径：Run＝goal 原文；Exec＝prompt（`--file`/`--pipe` 流不回读，
/// 传空串——glob 写法面向 prompt 形态，见调用方）。
/// C4a（§D8.13）：`tool_args` 另以 `tool_input` 对象并入 payload（值过截断律）。
fn fire_pre_tool_use_hooks(
    tool: &str,
    cfg: &NeocodeConfigFile,
    managed_only: bool,
    tool_args: &str,
) -> Result<()> {
    let event_json = serde_json::json!({
        "event": "PreToolUse",
        "tool": tool,
        "tool_input": tool_input_value(tool, tool_args),
    })
    .to_string();
    fire_event_hooks(
        nt_neocode_rules::HookEvent::PreToolUse,
        cfg,
        managed_only,
        Some((tool, tool_args)),
        &event_json,
    )
}

/// PostToolUse hook 发射（v2；委派 spawn 完成点：payload 带工具名＋退出状态＋
/// `tool_input`（C4a，§D8.13））。
/// advisory——deny 仅记行不拦（§D8.2 矩阵）；`tool_args` 口径同 Pre（门参同源）。
fn fire_post_tool_use_hooks(
    tool: &str,
    cfg: &NeocodeConfigFile,
    managed_only: bool,
    tool_args: &str,
    exit_code: i32,
) -> Result<()> {
    let event_json = serde_json::json!({
        "event": "PostToolUse",
        "tool": tool,
        "exit_code": exit_code,
        "tool_input": tool_input_value(tool, tool_args),
    })
    .to_string();
    fire_event_hooks(
        nt_neocode_rules::HookEvent::PostToolUse,
        cfg,
        managed_only,
        Some((tool, tool_args)),
        &event_json,
    )
}

/// 生产读行（一行；错即缺席按拒）。
fn read_stdin_line() -> Option<String> {
    use std::io::BufRead;
    std::io::stdin().lock().lines().next().and_then(|r| r.ok())
}

/// exec 门检查（spawn 前最后一道；纯判定＋可操作错误）。
fn exec_gate_check(
    cfg: &NeocodeConfigFile,
    cfg_preset: Option<Preset>,
    sandbox: Option<&str>,
    approval: Option<&str>,
    backend: &str,
    auto: bool,
    managed_only: bool,
    tool_args: &str,
) -> Result<Preset> {
    let preset = resolve_exec_preset(sandbox, approval, cfg_preset)?;
    if auto {
        // D9：ask 转自动（Ok(true) 必须打 note；不打 note 的 auto 等于静默提权）
        let applied = nt_neocode_rules::gate_exec_auto(cfg, preset, backend).map_err(|r| match r {
            ExecRefusal::DeniedByRule => anyhow!(
                "exec 被规则拒绝（tool=Exec）：检查 neocode.toml [rules] deny 表"
            ),
            // auto 路下不可达（ask 已转 Ok(true)）——留臂保 match 穷尽
            ExecRefusal::NeedsApproval => anyhow!("exec 需要审批（auto 路不应至此）"),
            ExecRefusal::BlockedByPreset => anyhow!(
                "当前预设 {} 禁止执行（Plan 只读）：切回 standard 或显式放行旗",
                preset.key()
            ),
        })?;
        if applied {
            println!("  note         auto：规则 ask 转自动放行（tool=Exec）");
        }
        // P0-1：auto 路同样过 hook（机器可读门，auto 不绕行）。
        fire_pre_tool_use_hooks("Exec", cfg, managed_only, tool_args)?;
        return Ok(preset);
    }
    match nt_neocode_rules::gate_exec(cfg, preset, backend) {
        Ok(()) => Ok(preset),
        Err(ExecRefusal::DeniedByRule) => Err(anyhow!(
            "exec 被规则拒绝（tool=Exec）：检查 neocode.toml [rules] deny 表"
        )),
        Err(ExecRefusal::BlockedByPreset) => Err(anyhow!(
            "当前预设 {} 禁止执行（Plan 只读）：切回 standard 或显式放行旗",
            preset.key()
        )),
        Err(ExecRefusal::NeedsApproval) => {
            // P0-2：可交互 TTY 当面问一次（放行必须打 note，不打即静默提权）；
            // 非 TTY 沿旧路按拒（CX-X2）。
            let tty = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
            if ask_interactive_allow_with("Exec", tty, &mut read_stdin_line) {
                println!("  note         交互批准：规则 ask 当面放行一次（tool=Exec；仅本调用）");
                Ok(preset)
            } else {
                Err(anyhow!(
                    "exec 需要审批：非交互按拒绝处理（CX-X2）；删改 [rules] ask 表或改用可交互 run"
                ))
            }
        }
    }?;
    // P0-1：PreToolUse hook（规则门之后、spawn 之前；deny 即拒）。
    fire_pre_tool_use_hooks("Exec", cfg, managed_only, tool_args)?;
    Ok(preset)
}

/// W3-B14：run 门装配（与 `exec_gate_check` 同构；run 无双轴旗，preset 只取 cfg）。
fn run_gate_check(
    cfg: &NeocodeConfigFile,
    cfg_preset: Option<Preset>,
    backend: &str,
    managed_only: bool,
    goal: &str,
) -> Result<Preset> {
    let preset = resolve_exec_preset(None, None, cfg_preset)?;
    match nt_neocode_rules::gate_run(cfg, preset, backend) {
        Ok(()) => Ok(preset),
        Err(ExecRefusal::DeniedByRule) => Err(anyhow!(
            "run 被规则拒绝（tool=Run）：检查 neocode.toml [rules] deny 表"
        )),
        Err(ExecRefusal::BlockedByPreset) => Err(anyhow!(
            "当前预设 {} 禁止整轮运行（Plan 只读）：切回 standard",
            preset.key()
        )),
        Err(ExecRefusal::NeedsApproval) => {
            // P0-2：与 exec 同构（当面问一次＋note；非 TTY 按拒）。
            let tty = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
            if ask_interactive_allow_with("Run", tty, &mut read_stdin_line) {
                println!("  note         交互批准：规则 ask 当面放行一次（tool=Run；仅本调用）");
                Ok(preset)
            } else {
                Err(anyhow!(
                    "run 需要审批：非交互按拒绝处理（CX-X2）；删改 [rules] ask 表或改用可交互 run"
                ))
            }
        }
    }?;
    // P0-1：PreToolUse hook（规则门之后、委派之前；deny 即拒）。
    fire_pre_tool_use_hooks("Run", cfg, managed_only, goal)?;
    Ok(preset)
}

/// 单次非交互执行（CI/脚本用）。
///
/// **委派而非直调**：`entry::exec::run_exec` 在 neotrix bin 私有模块里
/// （`main.rs:8`），跨 bin 不可见 ⇒ 与 `cmd_run` 同构走子进程。
/// stdin/stdout/stderr 全部继承（`--pipe` 读 stdin、`--json` 写 stdout），
/// 退出码透传。neocode 不解析后端输出（那是调用方的事）。
fn cmd_exec(
    prompt: Option<&str>,
    file: Option<&std::path::Path>,
    pipe: bool,
    json: bool,
    timeout: u64,
    backend: &str,
    sandbox: Option<&str>,
    approval: Option<&str>,
    rules_cfg: &NeocodeConfigFile,
    eff_preset: Option<Preset>,
    auto: bool,
    managed_only: bool,
) -> Result<ExitCode> {
    if prompt.map(str::trim).unwrap_or("").is_empty() && file.is_none() && !pipe {
        return Err(anyhow!(
            "需要提示词来源三选一：位置参数 PROMPT / --file <path> / --pipe"
        ));
    }
    // CX-X2：双轴先验后传 —— 非法值在 spawn 子进程之前拦下。
    let sandbox = exec_sandbox_arg(sandbox)?;
    let approval = exec_approval_arg(approval)?;

    // W3-B2b：规则门（预设地基＋[rules] 覆盖；非交互 Ask 按拒；Plan 预设拒执行）。
    // 基线 approval-Ask 按现状放行（显式规则 Ask 才拦）——不对称即契约，见单测。
    // 配置由调用方注入（可测性：单测喂合成 cfg，不读真 HOME）。
    // P0-1 v2.1：托管令经门参（调用方由进程环境读；单测直传，不碰 HOME）。
    exec_gate_check(
        rules_cfg,
        eff_preset,
        sandbox.as_deref(),
        approval.as_deref(),
        backend,
        auto,
        managed_only,
        // B-4：Exec 的 if-args 口径＝prompt 原文（--file/--pipe 流不回读，空串）。
        prompt.map(str::trim).unwrap_or(""),
    )?;

    // E5b 余量：人类路径展示有效预设；`--json` 时绝对静默
    // （后端独占 stdout，机器契约不可污染 —— 上轮验收约束）。
    if !json {
        println!(
            "neocode exec → {backend}：preset={}",
            preset_label_for(&default_config_path())
        );
    }

    let mut child = std::process::Command::new(backend);
    child.arg("exec");
    if let Some(p) = prompt {
        if !p.trim().is_empty() {
            child.arg(p);
        }
    }
    if let Some(f) = file {
        child.arg("--file").arg(f);
    }
    if pipe {
        child.arg("--pipe");
    }
    if json {
        child.arg("--json");
    }
    child.arg("--timeout").arg(timeout.to_string());
    // CX-X2：双轴透传（规范串；缺省即不传，后端走自家默认，不替它选）。
    if let Some(m) = sandbox.as_deref() {
        child.arg("--sandbox").arg(m);
    }
    if let Some(p) = approval.as_deref() {
        child.arg("--ask-for-approval").arg(p);
    }

    let status = match child.status() {
        Ok(s) => s,
        Err(e) => {
            return Err(anyhow!(
                "无法启动后端 {backend:?}：{e}。请确认它已构建并在 PATH 中，\
                 或用 --backend <path> / NEOTRIX_BIN 指定"
            ));
        }
    };
    let code = status.code().unwrap_or(1);
    // P0-1 v2：PostToolUse（Exec 委派完成点；advisory）。
    fire_post_tool_use_hooks(
        "Exec",
        rules_cfg,
        managed_only,
        prompt.map(str::trim).unwrap_or(""),
        code,
    )?;
    Ok(ExitCode::from(code as u8))
}

// ============================================================================
// migrate —— 确定性幂等导入（吸收落点 ②）
// ============================================================================

/// 从外部 agent 的本地存储枚举对话引用。
///
/// 一条已定位到磁盘文件的外部会话。
struct ConversationFile {
    ref_row: ForeignRef,
    path: PathBuf,
}

/// 枚举外部 agent 的会话**文件**（只读）。
///
/// 布局按 agent 分（各家不同，如实分派，不猜）：
/// - `claude-code`：`<root>/<project-dir>/<session-id>.jsonl`（**两层**）
/// - 其余：`<root>/<session-id>.jsonl`（一层）
/// 枚举会话文件（含路径，导入要读内容）。
fn load_conversations(
    kind: AgentKind,
    from: Option<&std::path::Path>,
) -> Result<Vec<ConversationFile>> {
    let root = resolve_store_root(kind, from)?;
    if !root.exists() {
        // 上游：源不可达 ⇒ 明确失败，不假装 0 条可导入。
        return Err(anyhow!(
            "外部存储根目录不存在：{}（agent {}）",
            root.display(),
            kind.display()
        ));
    }
    let mut out: Vec<ConversationFile> = Vec::new();
    if matches!(kind, AgentKind::Codex) {
        collect_rollouts(&root, ROLLOUT_SCAN_MAX_DEPTH, &mut out)?;
    } else {
        let depth = store_depth(kind);
        collect_files(&root, depth, kind, &mut out)?;
    }
    out.sort_by(|a, b| a.ref_row.source_id.cmp(&b.ref_row.source_id));
    Ok(out)
}

/// Codex 日期树的下钻上限（实测树深 4：`sessions/YYYY/MM/DD/`；留余量，
/// 但**有限** ⇒ 不会跟着符号链接把整盘扫一遍：本函数只信 `file_type()`，
/// `is_dir()` 对 symlink 为真时仍走 `read_dir`，故上限同时是止损线）。
const ROLLOUT_SCAN_MAX_DEPTH: usize = 8;

/// **Codex rollout 专用枚举**（2026-10-29，修两处实测缺陷 ⇒ 不复用通用收集器）。
///
/// 缺陷一（发现面，实测）：`store_depth(Codex)` 原为 **0** ⇒ 只扫根目录，而本机
/// `~/.codex/sessions` 的布局是 `YYYY/MM/DD/rollout-*.jsonl`（文件全在第 4 层，
/// 根下** 0 个文件**）⇒ `migrate --agent codex` 在任何装有 Codex 的机器上都会
/// 报「未发现可导入对话」——不是没日志，是**看不见**。
/// 修法取**递归下钻**而不是「把 0 改成 4」：写死层数等于赌上游不改目录，
/// 改了又会静默漏回同一个 bug（R-GRAN：截断的证据不支撑关于整体的断言）。
///
/// 缺陷二（`cwd` 语义，实测）：通用收集器把 `cwd` 填成**文件所在目录**
/// ——对 Claude 那是项目目录（有意义）；对 Codex 那是 `…/2026/10/29`（日期目录，
/// 不是工作目录）⇒ 导入后「按原工作目录浏览」会指错。改从
/// `session_meta.payload.cwd` 取真值，取不到 ⇒ `None`（⛔ 不拿日期目录冒充）。
///
/// 身份口径：`source_id` = **文件名去扩展**（与 Claude 侧同口径）。
/// ⛔ 不用 thread UUID：本机实测存在
/// `rollout-<日期>-<uuidA>_<uuidB>.jsonl`（母档续接成子档 ⇒ 同一文件两个 thread id）。
/// 若取首个 UUID 当键，续接档与母档会撞**同一个幂等键** ⇒
/// import-map 判「已导入」而把第二档**静默跳过**（少一档会话还不报错）。
fn collect_rollouts(
    dir: &std::path::Path,
    depth_left: usize,
    out: &mut Vec<ConversationFile>,
) -> Result<()> {
    let entries = std::fs::read_dir(dir)
        .with_context(|| format!("读取外部存储目录失败：{}", dir.display()))?;
    for e in entries {
        let e = e.map_err(|err| anyhow!("遍历目录项失败：{err}"))?;
        let ft = e
            .file_type()
            .map_err(|err| anyhow!("读取目录项类型失败：{err}"))?;
        let name = e.file_name();
        let name = name.to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if ft.is_dir() {
            if depth_left > 0 {
                collect_rollouts(&e.path(), depth_left - 1, out)?;
            } else {
                // 深度上限必须**可见**：静默停在第 8 层 = 又一次「看不见日志」
                eprintln!("  （下钻到上限仍未见 rollout 文件：{}）", e.path().display());
            }
            continue;
        }
        if !ft.is_file() || !name.starts_with("rollout-") || !name.ends_with(".jsonl") {
            continue;
        }
        if is_index_like(&name) {
            continue;
        }
        let path = e.path();
        let mut ref_row = ForeignRef::new(AgentKind::Codex, strip_known_ext(&name));
        ref_row.cwd = rollout_cwd(&path);
        out.push(ConversationFile { ref_row, path });
    }
    Ok(())
}

/// 从 `session_meta` 行取真实工作目录（只读文件头，不整档载入）。
///
/// 失败一律 `None`（文件不可读/无 meta 行/无 cwd 字段）⇒ **不猜**；
/// 呈现层会把 cwd 缺失显示为空，而不是显示一个日期目录。
fn rollout_cwd(path: &std::path::Path) -> Option<String> {
    use std::io::BufRead;
    let file = std::fs::File::open(path).ok()?;
    let reader = std::io::BufReader::new(file);
    for line in reader.lines().take(8) {
        let Ok(line) = line else { return None };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
            continue;
        };
        if v.get("type").and_then(serde_json::Value::as_str) != Some("session_meta") {
            continue;
        }
        return v
            .get("payload")
            .and_then(|p| p.get("cwd"))
            .and_then(serde_json::Value::as_str)
            .map(|s| s.to_string());
    }
    None
}

/// 各 agent 的存储层级深度（相对 root 到 `.jsonl` 的目录层数）。
fn store_depth(kind: AgentKind) -> usize {
    match kind {
        // Claude Code 按项目分组：projects/<escaped-cwd>/<session>.jsonl
        AgentKind::ClaudeCode => 1,
        _ => 0,
    }
}

/// 递归下钻到指定深度后收集 `.jsonl` 文件。
fn collect_files(
    dir: &std::path::Path,
    depth_left: usize,
    kind: AgentKind,
    out: &mut Vec<ConversationFile>,
) -> Result<()> {
    let entries = std::fs::read_dir(dir)
        .with_context(|| format!("读取外部存储目录失败：{}", dir.display()))?;
    for e in entries {
        let e = e.map_err(|err| anyhow!("遍历目录项失败：{err}"))?;
        let ft = e
            .file_type()
            .map_err(|err| anyhow!("读取目录项类型失败：{err}"))?;
        let name = e.file_name();
        let name = name.to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if ft.is_dir() {
            if depth_left > 0 {
                collect_files(&e.path(), depth_left - 1, kind, out)?;
            }
            continue;
        }
        if !ft.is_file() || !name.ends_with(".jsonl") {
            continue;
        }
        // 跳过索引/锁类文件——它们不是对话
        if is_index_like(&name) {
            continue;
        }
        let stem = strip_known_ext(&name);
        if stem.is_empty() {
            continue;
        }
        let mut ref_row = ForeignRef::new(kind, stem);
        ref_row.cwd = Some(dir.display().to_string());
        out.push(ConversationFile {
            ref_row,
            path: e.path(),
        });
    }
    Ok(())
}

/// 一次读档的完整结果：**对话轨 + 漂移账**。
///
/// `rollout` 只在 Codex 侧非 `None` —— 里面装的是「多少行读不懂 / 多少行是簿记」，
/// 呈现层必须把它印出来（agentlog：「every view says when records couldn't be read」）。
struct ReadDoc {
    transcript: Transcript,
    rollout: Option<RolloutReport>,
}

impl ReadDoc {
    /// 漂移披露（无漂移 ⇒ `None`）。⛔ 不在这里编内容，只说「有多少读不懂」。
    fn drift_note(&self) -> Option<String> {
        self.rollout.as_ref().and_then(|r| r.drift_note())
    }
}

/// 读档并归一化为 [`Transcript`]，**按 agent 分派解析器**。
///
/// 2026-10-29 补：Codex 走 rollout 解析器。此前 Codex 也喂 `turns_from_jsonl`
/// （Claude 行形状）⇒ 实测整档 **0 轮 + 全行静默跳过** = 「绿色的空」
/// （导入报成功、内容全丢；报错反而没人查，空列表会被读成「这会话没说过话」）。
///
/// **读档失败即整档失败**（上游：迁移要么结构完整，要么明确报错）。
fn read_transcript(kind: AgentKind, path: &std::path::Path) -> Result<ReadDoc> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("读取会话文件失败：{}", path.display()))?;
    if matches!(kind, AgentKind::Codex) {
        // 对话轨搬进 Transcript（下游导入面不改形状），漂移账留在 report。
        // ⛔ 不用 clone：本机单档可达百 MB 级（244MB / 7 档实测）⇒ 搬走再清空源字段。
        let mut rep = turns_from_rollout(&text);
        let turns = std::mem::take(&mut rep.turns);
        return Ok(ReadDoc {
            transcript: Transcript {
                turns,
                skipped: rep.bookkeeping,
                lines: rep.lines,
            },
            rollout: Some(rep),
        });
    }
    let t = turns_from_jsonl(&text).map_err(|e| anyhow!("解析 {} 失败：{e}", path.display()))?;
    Ok(ReadDoc { transcript: t, rollout: None })
}

/// 结构校验按 agent 分派（**Codex 不能沿用 Claude 的判据**，方向性不同）。
///
/// Claude 侧：`validate_turns` 原样 —— 它要求 call/result **双向闭合**。
/// Codex 侧：实测**被中断的轮会留下「有 call 无 result」**（本机一份文件
/// 10,186 call ↔ 10,184 result，同档另有 80 条 `turn_aborted`）⇒ 那种悬空是
/// **上游的真实事实**，按 Claude 判据会把几乎每份被中断过的日志全判成
/// 「结构异常」而拒之门外（= 又一次把好数据丢掉）。
/// 所以 Codex 只拦**反向**缺口（有 result 无 call ⇒ 解析漏行或 call_id 读错，
/// 本机实测 0 例），悬空 call 计入披露不算缺陷。
/// 空对话轨另走 [`guard_non_empty`]：0 轮必须说得出原因。
fn validate_doc(kind: AgentKind, doc: &ReadDoc) -> Vec<String> {
    let mut problems = Vec::new();
    match kind {
        AgentKind::Codex => {
            if let Some(rep) = &doc.rollout {
                if let Err(e) = guard_non_empty(rep) {
                    problems.push(e);
                }
                // 反向缺口 = 缺陷（有 result 无 call ⇒ 解析漏了 call 行或 call_id 读错）。
                // 对话轨在 transcript 里（rollout 只留账本 ⇒ 这里取 transcript.turns）。
                let p = pairing_health(&doc.transcript.turns);
                if p.orphan_results > 0 {
                    problems.push(format!(
                        "{} 条工具结果没有对应调用（call {} / result {}）⇒ 解析或 call_id 有问题",
                        p.orphan_results, p.calls, p.results
                    ));
                }
            }
        }
        _ => problems = doc.transcript.validate(),
    }
    problems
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
    let files = load_conversations(kind, from)?;
    let refs: Vec<ForeignRef> = files.iter().map(|c| c.ref_row.clone()).collect();
    // 接线点：agents_with_conversations —— 「每个有会话的 agent 一个 tab」
    let tabs = agents_with_conversations(&refs);
    if tabs.is_empty() {
        println!("{}：未发现可导入对话。", kind.display());
        return Ok(ExitCode::SUCCESS);
    }
    println!("{}（{} 条，只读）：", kind.display(), refs.len());
    for (agent, n) in &tabs {
        if *agent == kind {
            continue;
        }
        println!("  [{}: {n} 条]", agent.display());
    }
    for c in files.iter().take(50) {
        let id = target_conversation_id(c.ref_row.agent, &c.ref_row.source_id);
        // 顺手读出轮数：list 就该让人知道「这条导进来是多少轮」。
        let shape = match read_transcript(kind, &c.path) {
            Ok(doc) => {
                let mut line = format!("{} 轮", doc.transcript.turn_count());
                if let Some(note) = doc.drift_note() {
                    line.push_str("；⚠ ");
                    line.push_str(&note);
                }
                line
            }
            Err(e) => format!("⚠ 读取失败：{e}"),
        };
        println!("  {} → {id}  [{}]", c.ref_row.source_id, shape);
    }
    if refs.len() > 50 {
        println!("  …另有 {} 条（migrate 子命令处理全量）", refs.len() - 50);
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_migrate(kind: AgentKind, from: Option<&std::path::Path>, dry_run: bool) -> Result<ExitCode> {
    let files = load_conversations(kind, from)?;
    if files.is_empty() {
        println!("{}：未发现可导入对话。", kind.display());
        return Ok(ExitCode::SUCCESS);
    }

    // ── 只读定位 + 读档 + 归一化 + 结构校验 ────────────────────────────
    let mut loaded: Vec<(ForeignRef, Transcript)> = Vec::new();
    let mut broken: Vec<(String, String)> = Vec::new();
    for c in &files {
        match read_transcript(kind, &c.path) {
            Ok(mut doc) => {
                // 结构校验：空 Vec = 通过。上游「tool result 按 callId 关联，
                // 绝不按位置猜」只有在这里跑一遍才算真的在执行。
                // Codex 走分方向的判据（见 `validate_doc` 文档）：悬空 call 是
                // 上游真实事实（中断的轮），只披露；孤儿 result 才是缺陷。
                let problems = validate_doc(kind, &doc);
                if problems.is_empty() {
                    if let Some(note) = doc.drift_note() {
                        // 漂移必须在结果里看得见（agentlog：every view says when
                        // records couldn't be read）——不改变导入，只如实通告。
                        println!("  （{} 有读不懂的记录：{note}）", c.ref_row.source_id);
                    }
                    loaded.push((c.ref_row.clone(), std::mem::take(&mut doc.transcript)));
                } else {
                    broken.push((
                        c.ref_row.source_id.clone(),
                        format!("{} 处结构问题（如 {}）", problems.len(), problems[0]),
                    ));
                }
            }
            Err(e) => broken.push((c.ref_row.source_id.clone(), format!("{e:#}"))),
        }
    }

    // ── 确定性幂等规划 ────────────────────────────────────────────────
    // existing 真来源：数据目录旁的 import-map.txt（E4 `ImportMap::serialize`
    // 形态 `uuid=store-id`）。缺文件 = 首轮空集；坏行计数通告，不静默吞。
    // ⛔ 注意：此处只算路径不开库 —— dry-run 永不建库（只读纪律）。
    let map_path = import_map_path()?;
    let (mut import_map, map_skipped) = load_import_map(&map_path);
    if map_skipped > 0 {
        println!("  （import-map 跳过 {map_skipped} 行坏记录）");
    }
    let existing: HashSet<uuid::Uuid> = import_map.imported_sources();
    let refs: Vec<ForeignRef> = loaded.iter().map(|(r, _)| r.clone()).collect();
    let plan: ImportPlan = plan_batch(&refs, &existing);

    let mode = if dry_run { "dry-run：" } else { "" };
    println!(
        "{mode}扫描 {} 个文件：待导入 {} 个、结构异常 {} 个。",
        files.len(),
        plan.import_count(),
        broken.len()
    );
    for (r, t) in &loaded {
        // 接线点：ImportDecision 给每条引用显式裁决
        let decision = decide(r, &existing);
        let id = decision.target_id();
        let verdict = if decision.is_import() { "+" } else { "=" };
        println!(
            "  {verdict} {} → {id}（{} 轮 / {} 行机器文本已略过）",
            r.source_id,
            t.turn_count(),
            t.skipped
        );
    }
    for (id, why) in &broken {
        println!("  ! {id}：{why}");
    }

    if !dry_run && !loaded.is_empty() {
        // E1/E4 执行段：规划落库（幂等：已导入的进 `=` 不重写）。
        // 开库只发生在这条分支里 —— dry-run 永不建库（上注）。
        let report = execute_import(&loaded, &mut import_map, &map_path)?;
        println!(
            "  导入 {} 个会话 / {} 条消息；跳过非文本轮 {}；冲突保首次 {}；map 已存 {}。",
            report.convos, report.messages, report.skipped_turns, report.conflicts,
            map_path.display()
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// 开本地库（E1：先建数据目录再开 —— 新机器首轮没有 `~/.neobot`，
/// 开库失败必须报“建目录”而不是“打不开文件”，否则新用户第一条命令就红）。
fn open_local_store() -> anyhow::Result<neotrix_neobot::NeobotStore> {
    let cfg = neotrix_neobot::NeobotConfig::default_local()
        .map_err(|e| anyhow::anyhow!("读本地配置失败：{e:#}"))?;
    std::fs::create_dir_all(&cfg.data_dir)
        .map_err(|e| anyhow::anyhow!("建数据目录失败：{e:#}"))?;
    neotrix_neobot::open_store(&cfg).map_err(|e| anyhow::anyhow!("开本地库失败：{e:#}"))
}

/// E1/E4 执行报告（部分进度随 Err 带出，不丢数）。
#[derive(Debug, Default)]
struct ImportReport {
    convos: usize,
    messages: usize,
    skipped_turns: usize,
    conflicts: usize,
}

/// import-map.txt 路径（数据目录旁；缺席=首轮）。
fn import_map_path() -> anyhow::Result<std::path::PathBuf> {
    let cfg = neotrix_neobot::NeobotConfig::default_local()
        .map_err(|e| anyhow::anyhow!("读本地配置失败：{e:#}"))?;
    Ok(cfg.data_dir.join("import-map.txt"))
}

/// 读映射表（缺文件=空表；坏行计数返回，不静默吞）。
fn load_import_map(path: &std::path::Path) -> (ImportMap, usize) {
    match std::fs::read_to_string(path) {
        Ok(text) => ImportMap::parse(&text),
        Err(_) => (ImportMap::new(), 0),
    }
}

/// 原子存映射表（tmp pid-seq + rename； lesson T2：pid 防多进程，seq 防同进程并发）。
fn save_import_map_atomic(path: &std::path::Path, map: &ImportMap) -> anyhow::Result<()> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static SAVE_SEQ: AtomicU32 = AtomicU32::new(0);
    let seq = SAVE_SEQ.fetch_add(1, Ordering::SeqCst);
    let tmp = path.with_extension(format!("tmp.{}.{}", std::process::id(), seq));
    let write_result = std::fs::write(&tmp, map.serialize());
    let result = write_result
        .map_err(|e| anyhow::anyhow!("写 import-map 失败：{e:#}"))
        .and_then(|()| {
            std::fs::rename(&tmp, path).map_err(|e| anyhow::anyhow!("落盘 import-map 失败：{e:#}"))
        });
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// 标题截断（80 字，按字符不按字节；空标题由调用方先兜底）。
fn title80(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.chars().count() <= 80 {
        return trimmed.to_owned();
    }
    trimmed.chars().take(80).collect::<String>()
}

/// 执行导入：建会话 → 逐轮落消息（仅 User/Assistant 文本）→ 登记映射 → 存表。
/// fail-closed：库错即停（进度随错带出）；数据形问题（空文本/超长）记跳过不 abort。
fn execute_import(
    loaded: &[(ForeignRef, Transcript)],
    import_map: &mut ImportMap,
    map_path: &std::path::Path,
) -> anyhow::Result<ImportReport> {
    let store = open_local_store()?;
    let mut report = ImportReport::default();
    // by_source：同源多文件只建一次会话（后文件追记消息）。
    let mut by_source: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for (ref_row, transcript) in loaded {
        let target_id = target_conversation_id(ref_row.agent, &ref_row.source_id);
        if import_map.lookup(&target_id).is_some() {
            continue;
        }
        let title = title80(
            &ref_row
                .title
                .clone()
                .unwrap_or_else(|| ref_row.source_id.clone()),
        );
        if title.is_empty() {
            println!("  ! {}：标题空，跳过（未写库）", ref_row.source_id);
            continue;
        }
        let convo_id = store
            .create_conversation("group", &title, &[])
            .map_err(|e| {
                anyhow::anyhow!(
                    "已导入 {} 个会话后开建失败（{}）：{e:#}",
                    report.convos,
                    ref_row.source_id
                )
            })?;
        report.convos += 1;
        by_source.insert(ref_row.source_id.clone(), convo_id.clone());
        for turn in &transcript.turns {
            let (role, text) = match turn {
                Turn::User(text) => ("user", text.as_str()),
                Turn::Assistant(text) => ("assistant", text.as_str()),
                _ => {
                    report.skipped_turns += 1;
                    continue;
                }
            };
            if text.trim().is_empty() {
                report.skipped_turns += 1;
                continue;
            }
            match store.append_message(&convo_id, role, text) {
                Ok(_) => report.messages += 1,
                Err(neotrix_neobot::NtBotError::Invalid(_)) => {
                    report.skipped_turns += 1;
                }
                Err(e) => {
                    save_import_map_atomic(map_path, import_map)?;
                    return Err(anyhow::anyhow!(
                        "已导入 {} 个会话 / {} 条消息后写库失败：{e:#}（进度已存表）",
                        report.convos,
                        report.messages
                    ));
                }
            }
        }
        match import_map.record(target_id, &convo_id) {
            nt_neocode_rules::RecordOutcome::ConflictKeptFirst { kept } => {
                report.conflicts += 1;
                println!("  ! {}：映射冲突保首次（留 {kept}）", ref_row.source_id);
            }
            _ => {}
        }
    }
    save_import_map_atomic(map_path, import_map)?;
    Ok(report)
}

/// 本地会话列表（E1 读半）：只读展示。改（删/改名）另排。
fn cmd_session_list() -> Result<ExitCode> {
    let store = open_local_store()?;
    let convos = store
        .list_conversations()
        .map_err(|e| anyhow::anyhow!("读会话失败：{e:#}"))?;
    if convos.is_empty() {
        println!("暂无本地会话。");
        return Ok(ExitCode::SUCCESS);
    }
    println!("本地会话（{} 个，只读）：", convos.len());
    let mut rows: Vec<nt_neocode_rules::SessionRow> = convos
        .iter()
        .map(|c| nt_neocode_rules::SessionRow {
            id: c.id.clone(),
            title: c.title.clone(),
            workspace: String::new(),
            model: String::new(),
            live: nt_neocode_rules::LiveState::Idle,
            last_active: parse_ts(&c.last_active),
            pinned: false,
            held_by_other: false,
        })
        .collect();
    nt_neocode_rules::sort_newest_first(&mut rows);
    for row in &rows {
        println!("  {} {} {}", row.id, row.workspace, row.title);
    }
    Ok(ExitCode::SUCCESS)
}

/// RFC3339 → 秒级时间戳；解析失败 ⇒ 0（排到末尾，不猜）。
fn parse_ts(s: &str) -> u64 {
    chrono::DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.timestamp() as u64)
        .unwrap_or(0)
}

/// id 解析：全写命中即用；否则唯一前缀；0 个/多个一律显式失败（不猜）。
fn resolve_convo_id(
    store: &neotrix_neobot::NeobotStore,
    raw: &str,
) -> anyhow::Result<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(anyhow::anyhow!("会话 id 为空"));
    }
    let convos = store
        .list_conversations()
        .map_err(|e| anyhow::anyhow!("读会话失败：{e:#}"))?;
    if convos.iter().any(|c| c.id == raw) {
        return Ok(raw.to_owned());
    }
    let hits: Vec<&str> = convos
        .iter()
        .filter(|c| c.id.starts_with(raw))
        .map(|c| c.id.as_str())
        .collect();
    match hits.len() {
        0 => Err(anyhow::anyhow!("无此会话 {raw:?}（`session list` 看全量）")),
        1 => Ok(hits[0].to_owned()),
        n => Err(anyhow::anyhow!(
            "前缀 {raw:?} 命中 {n} 个会话，请写全 id（`session list` 看全量）"
        )),
    }
}

/// 看消息（E1）：全文展示，过长截断并显式标注（截断不告等于撒谎）。
fn cmd_session_show(id: &str) -> Result<ExitCode> {
    let store = open_local_store()?;
    let convo_id = resolve_convo_id(&store, id)?;
    let convo = store
        .get_conversation(&convo_id)
        .map_err(|e| anyhow::anyhow!("读会话失败：{e:#}"))?
        .ok_or_else(|| anyhow::anyhow!("会话 {convo_id:?} 已不在库中"))?;
    let messages = store
        .list_messages(&convo_id)
        .map_err(|e| anyhow::anyhow!("读消息失败：{e:#}"))?;
    println!("{} {}（{} 条）：", convo.id, convo.title, messages.len());
    for message in &messages {
        let text: String = message.text.chars().take(1000).collect();
        let more = message.text.chars().count() > 1000;
        println!(
            "  [{}] {}{}",
            message.role,
            text,
            if more { "…（超长已截）" } else { "" }
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// 删会话（E1）：无 `--yes` 只报条目不删（exit 0，非失败，是拒绝执行写操作）。
fn cmd_session_delete(id: &str, yes: bool) -> Result<ExitCode> {
    let store = open_local_store()?;
    let convo_id = resolve_convo_id(&store, id)?;
    let count = store
        .list_messages(&convo_id)
        .map_err(|e| anyhow::anyhow!("读消息失败：{e:#}"))?
        .len();
    if !yes {
        println!("未删除（缺 --yes）：{convo_id}（{count} 条消息）。加 --yes 执行。");
        return Ok(ExitCode::SUCCESS);
    }
    store
        .delete_conversation(&convo_id)
        .map_err(|e| anyhow::anyhow!("删除失败：{e:#}"))?;
    println!("已删除 {convo_id}（{count} 条消息随会话清除）。");
    Ok(ExitCode::SUCCESS)
}

// ============================================================================
// trace —— 观测线接生产（T6：trajectory＋trace_query 的 CLI 消费面）
// 口径全文＝`docs/architecture/design/DESIGN-NEOCODE-T6-TRACE-2026-10-18.md`
// ============================================================================

/// `trace` 会话 id 字符集门：仅字母数字/`-`/`_`（防路径穿越；`..`、`/` 一律拒）。
/// 生产会话 id（`neotrix-session`、`s-<ms>`）均合规。
fn trace_id_ok(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// mtime → 时刻串（UTC；不引时区依赖）。
fn fmt_mtime(t: std::time::SystemTime) -> String {
    let dt = chrono::DateTime::<chrono::Utc>::from(t);
    dt.format("%Y-%m-%d %H:%M").to_string()
}

/// `trace`（无 id）：目录内 `*.jsonl` 按 mtime 降序；空/不存在 ⇒ 显式一行（含路径）。
fn sessions_report(dir: &std::path::Path) -> String {
    let mut rows: Vec<(String, u64, std::time::SystemTime)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) != Some("jsonl") {
                continue;
            }
            let Some(id) = p.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let meta = e.metadata().ok();
            let bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let mtime = meta
                .and_then(|m| m.modified().ok())
                .unwrap_or(std::time::UNIX_EPOCH);
            rows.push((id.to_string(), bytes, mtime));
        }
    }
    if rows.is_empty() {
        return format!(
            "无会话：{} 下没有 *.jsonl（跑一次 neocode 会话后再试）。\n",
            dir.display()
        );
    }
    rows.sort_by(|a, b| b.2.cmp(&a.2));
    let mut out = format!("neocode 会话（{} 个，只读）：\n", rows.len());
    for (id, bytes, mtime) in &rows {
        out.push_str(&format!("  {id}  {bytes}B  {}\n", fmt_mtime(*mtime)));
    }
    out
}

/// 行 detail：事件摘要首行（工具＝`$ args`；失败工具附 `⇒ result` 首行）。
/// 与 `rows` 按 idx 对齐（`events_to_rows` 1:1 保序 —— 见 wire.rs）。
fn event_detail(ev: &WireEvent, failed: bool) -> String {
    let head = |s: &str| s.lines().next().unwrap_or("").trim().to_string();
    match ev {
        WireEvent::UserMessage { content, .. } => format!("用户：{}", head(content)),
        WireEvent::AgentMessage { content, .. } => head(content),
        WireEvent::ToolCall { args, result, .. } => {
            if failed {
                format!("$ {} ⇒ {}", head(args), head(result))
            } else {
                format!("$ {}", head(args))
            }
        }
        WireEvent::SystemEvent { kind, detail, .. } => format!("{kind}: {}", head(detail)),
        WireEvent::GoalUpdate { id, state, .. } => format!("{id} → {state}"),
        WireEvent::ModeChange { from, to } => format!("{from:?} → {to:?}"),
        WireEvent::SessionMeta { name, .. } => name.clone(),
        WireEvent::SideChatMessage { content, role, .. } => format!("[{role}] {}", head(content)),
    }
}

/// 行 kind 短名（CLI 列）。
fn trace_kind_str(k: TraceKind) -> &'static str {
    match k {
        TraceKind::Tool => "tool",
        TraceKind::Llm => "llm",
        TraceKind::Decision => "decision",
        TraceKind::Error => "error",
        TraceKind::Other => "other",
    }
}

/// `trace <id>` 渲染（纯函数：出可打印文本；用法错＝`Err` ⇒ caller 翻 exit 2）。
fn trace_report(
    id: &str,
    events: &[WireEvent],
    rows: &[TraceRow],
    query: Option<&str>,
    sort: Option<&str>,
    wallclock: bool,
    idle_ms: Option<u64>,
) -> std::result::Result<String, String> {
    if rows.is_empty() {
        return Ok(format!(
            "会话「{id}」存在但 replay 无事件（空会话；或行全被留存语义跳过——见日志）。\n"
        ));
    }
    let q = match query {
        Some(s) => Some(Query::parse(s).map_err(|e| format!("查询语法错误：{e:?}"))?),
        None => None,
    };
    let matched: Option<Vec<usize>> = q.as_ref().map(|qq| qq.filter(rows));

    // --sort ⇒ 热点视图（对 query 过滤后的行聚合）。
    if let Some(s) = sort {
        let st = match s {
            "count" => HotspotSort::Count,
            "span" => HotspotSort::Span,
            "recency" => HotspotSort::Recency,
            "time" => HotspotSort::Time,
            "tokens" => HotspotSort::Tokens,
            other => {
                return Err(format!(
                    "非法排序档「{other}」（count|span|recency|time|tokens）"
                ))
            }
        };
        let subset: Vec<TraceRow> = match &matched {
            Some(idx) => idx.iter().map(|&i| rows[i].clone()).collect(),
            None => rows.to_vec(),
        };
        let hs = sort_hotspots(hotspots(&subset), st);
        let mut out = format!("热点（{} 组，sort={s}；依据 {} 行）：\n", hs.len(), subset.len());
        for h in &hs {
            out.push_str(&format!(
                "  {:>4} 次  span {}ms  [{}] {}  共 {}ms / {} tok\n",
                h.count,
                h.span_ms,
                trace_kind_str(h.kind),
                h.label,
                h.total_ms,
                h.total_tokens
            ));
        }
        out.push_str("（耗时/token 合计为已知行之和；未知不计——无数据字段合计恒 0，非「瞬间完成」。）\n");
        return Ok(out);
    }

    // 时间线（块＝轮）。
    let mode = match idle_ms {
        Some(ms) => ProjectionMode::CollapsedIdle { idle_threshold_ms: ms },
        None if wallclock => ProjectionMode::WallClock,
        None => ProjectionMode::Equal,
    };
    let blocks = nt_neocode_rules::project(rows, mode);
    let mut out = format!("会话「{id}」：{} 行，{} 轮（只读）\n", rows.len(), blocks.len());
    if !matches!(mode, ProjectionMode::Equal) {
        out.push_str("（墙钟＝事件自带时戳；工具/目标/模式行无时戳，继承前序）\n");
    }
    let mut idx = 0usize;
    for b in &blocks {
        let gap = if matches!(mode, ProjectionMode::Equal) || b.gap_before_ms == 0 {
            String::new()
        } else {
            format!("，距上 {}ms", b.gap_before_ms)
        };
        out.push_str(&format!("── 轮 {}（{} 行{}）\n", b.turn, b.rows.len(), gap));
        if let ProjectionMode::CollapsedIdle { .. } = mode {
            if b.idle_collapsed_ms > 0 {
                out.push_str(&format!("   （塌陷空闲 {}ms）\n", b.idle_collapsed_ms));
            }
        }
        for r in &b.rows {
            let mark = match &matched {
                Some(m) if m.contains(&idx) => "»",
                _ => " ",
            };
            let dur = r.duration_ms.map(|d| format!(" {d}ms")).unwrap_or_default();
            let fail = if r.failed { " ✗" } else { "" };
            let detail = events
                .get(idx)
                .map(|e| fold_long_line(&event_detail(e, r.failed)))
                .unwrap_or_default();
            out.push_str(&format!(
                "  {mark}{idx:>4} [{}] {}{dur}{fail}  {detail}\n",
                trace_kind_str(r.kind),
                r.label
            ));
            idx += 1;
        }
    }
    let fails = failed_indices(rows);
    if fails.is_empty() {
        out.push_str("失败点 0 处。\n");
    } else {
        let list: Vec<String> = fails.iter().map(|i| i.to_string()).collect();
        out.push_str(&format!("失败点 {} 处：行 {}\n", fails.len(), list.join(", ")));
    }
    if let Some(m) = &matched {
        out.push_str(&format!("命中 {}/{} 行。\n", m.len(), rows.len()));
    }
    Ok(out)
}

/// `trace` 入口：`dir` 注入（主路径传 [`sessions_dir`]，测试传临时目录）。
fn cmd_trace(
    id: Option<&str>,
    query: Option<&str>,
    sort: Option<&str>,
    wallclock: bool,
    idle_ms: Option<u64>,
    dir: &std::path::Path,
) -> Result<ExitCode> {
    let Some(id) = id else {
        print!("{}", sessions_report(dir));
        return Ok(ExitCode::SUCCESS);
    };
    if !trace_id_ok(id) {
        eprintln!("会话 id「{id}」须只含字母数字/`-`/`_`（防路径穿越）。");
        return Ok(ExitCode::from(2));
    }
    let path = dir.join(format!("{id}.jsonl"));
    if !path.exists() {
        return Err(anyhow!(
            "无此会话「{id}」（不带 id 运行 `trace` 列出全部；目录：{}）",
            dir.display()
        ));
    }
    let events = WireSession::replay(&path);
    let rows = events_to_rows(&events);
    match trace_report(id, &events, &rows, query, sort, wallclock, idle_ms) {
        Ok(text) => {
            print!("{text}");
            Ok(ExitCode::SUCCESS)
        }
        Err(msg) => {
            eprintln!("用法错误：{msg}");
            Ok(ExitCode::from(2))
        }
    }
}

// ============================================================================
// status / live —— 计量条（吸收落点 ①）
// ============================================================================

fn cmd_status(used: u64, limit: u64) -> Result<ExitCode> {
    // 接线点：context_bar（largest-remainder 读数，底层走 nt_term_viz::bar_line）
    let ro = ContextReadout::new(used, limit);
    println!("{}", context_bar(used, limit, 32));
    println!("{}", ro.condensed());
    // E6：cost 行（复用 CostTracker::status_line，零新依赖）
    println!("cost {}", cost_line());
    Ok(ExitCode::SUCCESS)
}

/// vim 输入模式状态机（纯规则层 `nt_neocode_vim`）— CLI 落地腿。
///
/// `--action` 语义：
/// - `demo`: 非交互自证 —— 把一段按键序列喂给 [`nt_neocode_rules::VimBuffer`]，
///   输出每一步的模式/缓冲/光标/撤销深度，最后打印终态行。**非 TUI 或 TUI 未接**
///   时这是唯一可用入口（不假装跑过了 TUI）。
/// - 其他值 ⇒ 用法错误（退出码 2），不让静默成功（对齐 cli_errors 约定）。
fn cmd_vim(action: String, mode: Option<String>, count: Option<usize>) -> Result<ExitCode> {
    use nt_neocode_rules::nt_neocode_vim::{VimBuffer, VimKey};

    let _ = (mode, count); // 当前 demo 用不到；未来加 `--mode normal --count 2` 解释时用
    if action.trim() != "demo" {
        return Err(anyhow!(
            "未知 vim action {action:?}；当前仅支持 `demo`（非交互自证）。TUI 里的 `/vim` 属会话级开关，由 TUI 腿接线。"
        ));
    }

    // 演示序列：拦截器字节 ≥ 语义层（`h` 左移 / `Esc` 回 NORMAL / `i` 进 INSERT）
    let demo_keys: [VimKey; 5] = [
        VimKey::Char('i'),
        VimKey::Char('n'),
        VimKey::Char('e'),
        VimKey::Esc,
        VimKey::Char('h'),
    ];
    let mut buf = VimBuffer::from_text("");
    print!("vim demo:");
    for k in demo_keys {
        let out = buf.feed(k);
        print!(" {k:?}->{out:?}");
    }
    println!();
    let (row, col) = buf.cursor();
    println!(
        "mode={:?} buffer={:?} cursor=({}, {}) undo={}",
        buf.mode(),
        buf.lines(),
        row,
        col,
        buf.undo_depth(),
    );
    Ok(ExitCode::SUCCESS)
}

/// 读全局 cost 单例。锁中毒 ⇒ fail-closed 报 unavailable，**不 panic**
/// （NTS-C01；中毒说明有持锁线程崩过，此时数据本就不可信）。
fn cost_line() -> String {
    match COST_TRACKER.lock() {
        Ok(t) => t.status_line(),
        Err(_) => "unavailable (tracker lock poisoned)".to_string(),
    }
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
    println!("{}", nt_neocode_rules::tps_line(last, &samples, 16));
    // condensed() 自身已带 "ctx " 前缀 ⇒ 不再重复拼
    println!("{}", ro.condensed());
    // E6：cost 行（与 status 同源，保证两处读数一致）
    println!("cost {}", cost_line());
    Ok(ExitCode::SUCCESS)
}

// ============================================================================
// compact —— 会话压缩规划展示（E2b；规划层已绿，执行属会话宿主）
// ============================================================================

fn cmd_compact(turns: usize, used: u64, limit: u64, keep: usize, force: bool, at_stopping_point: bool) -> Result<ExitCode> {
    // fraction 复用 ContextReadout（与 status 同源，不各算各的）。
    let ro = ContextReadout::new(used, limit);
    let input = CompactInput {
        turn_count: turns,
        fraction: ro.fraction,
        keep_recent: keep,
        threshold: DEFAULT_AUTO_THRESHOLD,
        force,
        at_stopping_point,
    };
    match plan_compact(input) {
        CompactDecision::NoOp { reason } => {
            println!("no compaction ({reason})");
        }
        CompactDecision::NewPart { handoff_note } => {
            println!("new part ({handoff_note})");
            println!("（停止点：不折叠，handoff note 后另起 part；自动路径不产此分支，见 DESIGN-NEOCODE-T3-COMPACT-2026-10-17 §T3-6）");
        }
        CompactDecision::Compact {
            fold_count,
            keep_count,
            checkpoint,
        } => {
            println!("will fold {fold_count} turns, keep latest {keep_count}");
            println!("checkpoint: {checkpoint:?}");
            println!("（本命令只规划不改状态：CLI 无会话句柄；drive 内自动折叠已落地 T3 —— fraction＝轮预算占用率，见 DESIGN-NEOCODE-T3-COMPACT-2026-10-17）");
        }
    }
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
        FeedOutcome::Claimed { kind, tail, .. } => {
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
// rea —— 二进制熔炼（复用 neotrix-reabin 解析链）
// ============================================================================

fn cmd_rea(paths: &[String], json: bool, verbose: bool) -> Result<ExitCode> {
    let mut ok_count = 0usize;
    let mut fail_count = 0usize;
    let mut reports: Vec<serde_json::Value> = Vec::new();

    for p in paths {
        let mut analyzer = BinaryAnalyzer::new();
        let analysis = match analyzer.parse(p) {
            Ok(a) => a,
            Err(e) => {
                // 单个失败不阻断整批（上游 reabin 同策略），如实报错
                eprintln!("[rea] 跳过 {p}（解析失败：{e:?}）");
                fail_count += 1;
                continue;
            }
        };

        let name = std::path::Path::new(p)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| p.clone());

        let total_fns: usize = analysis.imports.iter().map(|i| i.functions.len()).sum();
        let entry = analysis.header.entry_point;

        if json {
            reports.push(serde_json::json!({
                "path": p,
                "name": name,
                "entry_point": format!("0x{entry:x}"),
                "import_functions": total_fns,
                "export_functions": analysis.exports.len(),
                "sections": analysis.sections.len(),
            }));
            continue;
        }

        ok_count += 1;
        println!("[rea] {name}");
        println!("  entry_point   0x{entry:x}");
        println!("  imports       {total_fns} functions");
        println!("  exports       {}", analysis.exports.len());
        println!("  sections      {}", analysis.sections.len());

        if verbose {
            let shown: Vec<String> = analysis
                .imports
                .iter()
                .flat_map(|i| i.functions.iter().cloned())
                .take(10)
                .collect();
            if !shown.is_empty() {
                println!("  import fns (前 {}):", shown.len());
                for f in &shown {
                    println!("    - {f}");
                }
            }
        }
    }

    if json {
        println!("{}", serde_json::to_string_pretty(&reports).unwrap_or_else(|_| "[]".into()));
    } else {
        println!("[rea] 完成：{ok_count} 成功 / {fail_count} 失败");
    }
    Ok(ExitCode::SUCCESS)
}

// ============================================================================
// doctor
// ============================================================================

fn cmd_doctor() -> Result<ExitCode> {
    println!("neocode env（只读预检；doctor 为过渡别名）");
    println!("  TTY          {}", std::io::stdout().is_terminal());
    println!(
        "  term         {}",
        std::env::var("TERM").unwrap_or_else(|_| "<unset>".to_string())
    );
    // P-PICKER：env 猜初值＋仍需运行时 query 否（只读展示；判据在 rules）。
    let (caps, needs_query) = term_caps_from_process_env();
    println!(
        "  gfx          backend={:?} kitty={} sixel={} mux={} needs-query={needs_query}",
        select_backend(&caps),
        yesno(caps.kitty_ok),
        yesno(caps.sixel_ok),
        yesno(caps.multiplexer),
    );
    // P-OSC11：背景探测（100ms 超时；unknown 即认输，不猜）。
    let (bg, bg_src) = query_osc11_background_src(100);
    println!(
        "  bg           {} ({bg_src})",
        match bg {
            Some(true) => "dark",
            Some(false) => "light",
            None => "unknown",
        }
    );
    for a in AgentKind::all() {
        let root = resolve_store_root(*a, None).ok();
        let hit = root.as_ref().map(|p| p.exists()).unwrap_or(false);
        println!("  store {:<12} {}", a.key(), if hit { "present" } else { "absent" });
    }
    // N3：Claude Code /doctor 四维（安装健康／技能成本／配置审计／权限预批），
    // 落到 neocode 只读预检。每条独立 fail-soft —— 某维查不到只标 unavailable，
    // 不阻断其他维（预检的价值是"全列出来"，不是"全绿才给看"）。
    // 形状：`doctor_*` 只算数据（可单测），打印归此处（输出逐字节沿用旧文案）。
    for (name, hit) in doctor_backends() {
        println!("  backend {:<9} {}", name, presence_label(hit));
    }
    match doctor_skills() {
        Some(n) => println!("  skills       {n} indexed"),
        None => println!("  skills       unavailable"),
    }
    let (cfg_path, cfg_hit) = doctor_config();
    println!(
        "  config       {} ({})",
        presence_label(cfg_hit),
        cfg_path.display()
    );
    println!("  profiles     {}", join_profiles(&doctor_profiles()));
    Ok(ExitCode::SUCCESS)
}

/// 在位标签（四维共用；`present/absent` 二值，无第三态）。
fn presence_label(hit: bool) -> &'static str {
    if hit {
        "present"
    } else {
        "absent"
    }
}

/// 预设名连接：空 ⇒ `(none)`（fail-closed 读侧：无预设即无可切，不默认）。
fn join_profiles(names: &[String]) -> String {
    if names.is_empty() {
        "(none)".to_string()
    } else {
        names.join(" / ")
    }
}

/// 有效预设标签（供 run/exec 预amble 展示）。
///
/// 缺文件／坏文件／未配置 ⇒ `"(unset)"`（静默回落；诊断归 `config` 命令，
/// 预amble 不抢戏）。`--json` 路径**不得**调本函数（机器输出纯净约束）。
fn preset_label_for(path: &std::path::Path) -> String {
    match load_config(path) {
        Ok(f) => match apply_preset(&f) {
            (Some(p), _) => p.key().to_string(),
            (None, _) => "(unset)".to_string(),
        },
        Err(_) => "(unset)".to_string(),
    }
}

/// neocode.toml 默认路径（与 `NeoTrixConfig::path` 同目录惯例：`~/.config/neotrix/`）。
///
/// 路径解析在 bin 侧（已有 `dirs`），crate 只认 `&Path`（可测性）。
fn default_config_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".config")
        .join("neotrix")
        .join("neocode.toml")
}

fn cmd_config() -> Result<ExitCode> {
    // E8 读路径闭合：加载→应用→展示。坏文件打 warning 照显默认（fail-soft）。
    let path = default_config_path();
    let file = match load_config(&path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("neocode config：{e}，使用默认配置");
            nt_neocode_rules::NeocodeConfigFile::default()
        }
    };
    let (map, kwarns) = apply_keymap(&Keymap::defaults(), &file);
    let (preset, pwarns) = apply_preset(&file);
    println!("neocode config（{}）", path.display());
    println!("  preset       {}", preset.map(|p| p.key().to_string()).unwrap_or_else(|| "(unset)".to_string()));
    // U3：同时照显生效值（json 主 → toml 镜像），省得用户分不清“写了哪个”。
    let (eff, _, src) = load_effective_preset();
    println!(
        "  effective    {}（{}）",
        eff.map(|p| p.key().to_string()).unwrap_or_else(|| "(unset)".to_string()),
        src
    );
    println!("  keymap       {} bindings", map.len());
    // B7：托管开关展示（requirements 侧；config 侧同名项不算，只读不执行 ——
    // 强制待 hooks 引擎 B10，本行只照显"托管令在不在"）。
    let req_path = default_requirements_path();
    let req_set = std::fs::read_to_string(&req_path)
        .map(|t| nt_neocode_rules::parse_requirements_flag(&t))
        .unwrap_or(false);
    println!("  {}", managed_only_line(req_set, &req_path));
    for w in kwarns.iter().chain(pwarns.iter()) {
        println!("  warn         {w}");
    }
    Ok(ExitCode::SUCCESS)
}

/// B-4 写路径：`config keymap-set <组合=标签>`（校验先于落盘，fail-closed）。
///
/// 标签合法值＝动作标签（`Action::from_label`）或 `unbind`（显式解绑）。
/// 拒绝一律不动文件：形状非法/未知标签/固定键；重复占用由试算（默认表＋
/// 本文件）拦——目标组合未达预期即拒并附占用者警告。
fn cmd_config_keymap_set(path: &std::path::Path, spec: &str) -> Result<ExitCode> {
    let Some((combo, label)) = spec.split_once('=') else {
        return Err(anyhow!(
            "keymap-set 需要 <组合>=<标签>（如 ctrl+y=paste 或 ctrl+v=unbind），got {spec:?}"
        ));
    };
    let (combo, label) = (combo.trim(), label.trim());
    if !is_valid_combo(combo) {
        return Err(anyhow!(
            "组合 {combo:?} 形状非法（如 ctrl+y / alt+z / f2 / ?）"
        ));
    }
    let unbind = label == "unbind";
    let action = if unbind { None } else { Action::from_label(label) };
    if !unbind && action.is_none() {
        let known: Vec<&str> = Action::all().iter().map(|a| a.label()).collect();
        return Err(anyhow!(
            "未知标签 {label:?}；可用：{} 或 unbind",
            known.join(" / ")
        ));
    }
    if !unbind && is_fixed(combo) {
        return Err(anyhow!("{combo:?} 是固定键（投递/编辑语义），不可改键"));
    }
    let mut file = load_config(path).map_err(|e| anyhow!("读 {} 失败：{e}", path.display()))?;
    keymap_drop_entries(&mut file, combo);
    file.keymap.insert(normalize(combo), label.to_string());
    // 试算：默认表＋本文件 ⇒ 目标组合应达预期（set→该动作 / unbind→无命中）。
    let (map, warnings) = apply_keymap(&Keymap::defaults(), &file);
    if map.lookup(combo) != action {
        let why = if warnings.is_empty() {
            "组合未能生效".to_string()
        } else {
            warnings.join("；")
        };
        return Err(anyhow!("拒绝写入：{combo} 未能生效（{why}）"));
    }
    save_config(path, &file).map_err(|e| anyhow!("写 {} 失败：{e}", path.display()))?;
    let eff = match map.lookup(combo) {
        Some(a) => a.label().to_string(),
        None => "unbind（按键不触发）".to_string(),
    };
    println!(
        "已写入 {}：[keymap] {} = {}（生效：{}）",
        path.display(),
        combo,
        label,
        eff
    );
    Ok(ExitCode::SUCCESS)
}

/// B-4 写路径：`config keymap-remove <组合>`（删覆写 ⇒ 回落默认/无绑定）。
///
/// 幂等：无覆写时只回显不写盘（仍 SUCCESS）。形状非法 ⇒ 用法错。
fn cmd_config_keymap_remove(path: &std::path::Path, combo: &str) -> Result<ExitCode> {
    if !is_valid_combo(combo) {
        return Err(anyhow!(
            "组合 {combo:?} 形状非法（如 ctrl+y / alt+z / f2 / ?）"
        ));
    }
    let mut file = load_config(path).map_err(|e| anyhow!("读 {} 失败：{e}", path.display()))?;
    let removed = keymap_drop_entries(&mut file, combo);
    if removed {
        save_config(path, &file).map_err(|e| anyhow!("写 {} 失败：{e}", path.display()))?;
    }
    let (map, _) = apply_keymap(&Keymap::defaults(), &file);
    let eff = match map.lookup(combo) {
        Some(a) => format!("回落默认 {}", a.label()),
        None => "无绑定".to_string(),
    };
    println!(
        "{} {}：{combo} → {}",
        if removed { "已移除覆写" } else { "无覆写（幂等）" },
        path.display(),
        eff
    );
    Ok(ExitCode::SUCCESS)
}

/// 删掉文件中与该组合等价（`normalize` 归一）的全部覆写键，返回是否有删除。
///
/// 手写文件可带任意大小写/空白（`CTRL+Y`），归一后统一命中。
fn keymap_drop_entries(file: &mut NeocodeConfigFile, combo: &str) -> bool {
    let n = normalize(combo);
    let stale: Vec<String> = file
        .keymap
        .keys()
        .filter(|k| normalize(k) == n)
        .cloned()
        .collect();
    for k in &stale {
        file.keymap.remove(k);
    }
    !stale.is_empty()
}

/// 托管 requirements 文件路径（B7 文件形态；与 `default_config_path` 同目录，
/// 文件名 `requirements.toml`，Codex 兼容名；缺文件即无托管令）。
fn default_requirements_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".config")
        .join("neotrix")
        .join("requirements.toml")
}

/// 托管开关展示行（B7 纯部：`config` 子命令消费本行；缺文件/未置位即 off）。
fn managed_only_line(req_set: bool, req_path: &std::path::Path) -> String {
    format!(
        "managed-only {}（{}）",
        if nt_neocode_rules::managed_hooks_only_effective(req_set, false) {
            "on"
        } else {
            "off"
        },
        req_path.display()
    )
}

fn cmd_config_set_preset(path: &std::path::Path, name: &str) -> Result<ExitCode> {
    // U3 单源写路径：只写 `~/.neobot/config.json` 的 `permissions.preset`
    // （toml 是只读镜像，不再写入）。E5b 未知名先拦（fail-closed）。
    // 坏 json **拒绝覆盖**（fail-closed，不重建 —— 这文件是 neobot 的，
    // 整个重建等于删用户配置；缺文件则建最小骨架）。
    let preset = Preset::parse(name)
        .ok_or_else(|| anyhow!("未知预设 {name:?}；可用：standard / plan / full-access"))?;
    let mut value = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::json!({}),
        Err(e) => {
            return Err(anyhow!("读 {} 失败：{e}（不动文件）", path.display()));
        }
        Ok(text) => serde_json::from_str::<serde_json::Value>(&text).map_err(|e| {
            anyhow!("{} 坏文件：{e}（拒绝覆盖，请先修好它）", path.display())
        })?,
    };
    if !value.is_object() {
        return Err(anyhow!("{} 顶层非对象（拒绝覆盖）", path.display()));
    }
    let permissions = value
        .as_object_mut()
        .expect("上已判 object")
        .entry("permissions".to_owned())
        .or_insert_with(|| serde_json::json!({}));
    if !permissions.is_object() {
        return Err(anyhow!("{} 的 permissions 非对象（拒绝覆盖）", path.display()));
    }
    permissions
        .as_object_mut()
        .expect("上已判 object")
        .insert("preset".to_owned(), serde_json::json!(preset.key()));
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, serde_json::to_string_pretty(&value).expect("可序列化") + "\n")?;
    println!("preset 已设为 {}（{}）", preset.key(), path.display());
    Ok(ExitCode::SUCCESS)
}

/// neobot 主配置路径（U3 单源写目标；读链见 `load_effective_preset`）。
fn default_neobot_config_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".neobot")
        .join("config.json")
}

/// 生效预设解析（U0 单源：`~/.neobot/config.json` 主 → toml 只读镜像
/// → 未配置）。三级全显式，无静默默认；坏文件只记 warn。
/// `toml_src` 是调用方实际读到的文件名（新 `neocode.toml` 或祖父 `neocli.toml`，
/// 原样回显 —— 标签撒谎等于来源造假，改名提交曾把字面量一刀切，修回本形）。
/// 纯文本进出（文件 I/O 在外层），单测不碰盘。
fn resolve_effective_preset(
    toml_text: Option<&str>,
    toml_src: &'static str,
    neobot_json: Option<&str>,
) -> (Option<Preset>, Vec<String>, &'static str) {
    let mut warns = Vec::new();
    // U0 主从：config.json 主（先看），toml 只读镜像（回退）。
    if let Some(text) = neobot_json {
        match serde_json::from_str::<serde_json::Value>(text) {
            Ok(value) => {
                let raw = value
                    .get("permissions")
                    .and_then(|p| p.get("preset"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if !raw.trim().is_empty() {
                    match Preset::parse(raw) {
                        Some(preset) => return (Some(preset), warns, "neobot config.json"),
                        None => warns.push(format!("neobot config.json preset 未知：{raw:?}")),
                    }
                }
            }
            Err(e) => warns.push(format!("neobot config.json 坏文件：{e}")),
        }
    }
    if let Some(text) = toml_text {
        match nt_neocode_rules::parse_config(text) {
            Ok(file) => {
                let (preset, mut warnings) = apply_preset(&file);
                warns.append(&mut warnings);
                if preset.is_some() {
                    return (preset, warns, toml_src);
                }
            }
            Err(e) => warns.push(format!("{toml_src} 坏文件：{e}")),
        }
    }
    (None, warns, "unset")
}

/// 读两处文件调纯解析（调用方两处：permission 展示 + run 开场）。
fn load_effective_preset() -> (Option<Preset>, Vec<String>, &'static str) {
    let home = dirs::home_dir().unwrap_or_default();
    // 改名兼容：新 `neocode.toml` 优先，祖父 `neocli.toml` 回退（静默，不污染 --json；
    // 写路径只认新名 —— 读兼容、写前行）。
    let (toml_text, toml_src): (Option<String>, &'static str) = match std::fs::read_to_string(
        home.join(".config").join("neotrix").join("neocode.toml"),
    )
    .ok()
    {
        Some(text) => (Some(text), "neocode.toml"),
        None => (
            std::fs::read_to_string(home.join(".config").join("neotrix").join("neocli.toml"))
                .ok(),
            "neocli.toml",
        ),
    };
    let neobot = std::fs::read_to_string(home.join(".neobot").join("config.json")).ok();
    resolve_effective_preset(toml_text.as_deref(), toml_src, neobot.as_deref())
}

/// 权限矩阵展示（E5b）：三预设 × 三档风险全照显 + 当前标记。只读；
/// 未配置不断言生效值（矩阵全列即答案）。改走 `config set-preset`。
/// C1 notify CLI：读路由档 → 校验形状 → 按档发。
/// ⛔ 通知**文本**永不进 stdout（管道契约）：log 档写 stderr，desktop 档打
/// OS 命令（本机本地）；osc 档的**转义序列**仅 TTY 直写 stdout（非 TTY 回退
/// stderr 行）；silent 档只回显状态行给操作者。
/// 改名 env 兼容：新名优先，旧名回退（静默 —— 输入侧兼容不污染任何输出面）。
fn env_compat(new_key: &str, old_key: &str) -> Option<String> {
    std::env::var(new_key).ok().or_else(|| std::env::var(old_key).ok())
}

fn cmd_notify(title: &str, body: &str, source: &str, target: &str) -> Result<ExitCode> {
    let notice = nt_neocode_rules::Notice {
        title: title.to_owned(),
        body: body.to_owned(),
        source: source.to_owned(),
        target: target.to_owned(),
    };
    // 空标题 = 用法错误（trim 后），与 clap 层 `title: String` 的必填互补。
    if !nt_neocode_rules::valid_notice(&notice) {
        return Err(anyhow!("通知标题不能为空"));
    }
    let (route, known) = nt_neocode_rules::NotifyRoute::from_env(
        env_compat("NEOCODE_NOTIFY_ROUTE", "NEOCLI_NOTIFY_ROUTE").as_deref(),
    );
    if !known {
        eprintln!("neocode notify：未知 NEOCODE_NOTIFY_ROUTE（已按 silent 处理）");
    }
    match route {
        nt_neocode_rules::NotifyRoute::Silent => {
            println!("silent（未发通知；设 NEOCODE_NOTIFY_ROUTE=log 看单行）");
        }
        nt_neocode_rules::NotifyRoute::Log => {
            if let Some(line) = nt_neocode_rules::emit_log_line(&notice) {
                eprintln!("{line}");
            }
            println!("logged（stderr）");
        }
        nt_neocode_rules::NotifyRoute::Desktop => {
            launch_desktop_notice(&notice)?;
            println!("desktop（已交 OS 通知）");
        }
        nt_neocode_rules::NotifyRoute::Osc => {
            emit_osc_notice(&notice)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// osc 档：仅当 stdout 是 TTY 才把 OSC 序列直写终端（终端弹通知）；
/// 非 TTY（管道/重定向/CI）**绝不写转义字节** —— 回退 stderr 单行（可观测）。
/// 方言选择：`NEOCODE_NOTIFY_OSC_KIND`（777 默认 / 9 / bel）；未知名回退 777 并 warning。
fn emit_osc_notice(notice: &nt_neocode_rules::Notice) -> Result<()> {
    use std::io::{IsTerminal, Write};
    if !std::io::stdout().is_terminal() {
        if let Some(line) = nt_neocode_rules::emit_log_line(notice) {
            eprintln!("{line}");
        }
        println!("osc-非TTY（已回退 stderr 行）");
        return Ok(());
    }
    let (kind, kind_known) = nt_neocode_rules::OscNotifyKind::from_env(
        env_compat("NEOCODE_NOTIFY_OSC_KIND", "NEOCLI_NOTIFY_OSC_KIND").as_deref(),
    );
    if !kind_known {
        eprintln!("neocode notify：未知 NEOCODE_NOTIFY_OSC_KIND（已按 777 处理）");
    }
    match nt_neocode_rules::osc_sequence(kind, notice) {
        Some(seq) => {
            let mut out = std::io::stdout().lock();
            out.write_all(seq.as_bytes())
                .and_then(|_| out.flush())
                .map_err(|e| anyhow!("写 OSC 序列失败：{e}"))?;
            println!("osc（已写终端序列）");
        }
        None => println!("osc（未发：标题非法）"),
    }
    Ok(())
}

/// 图片预览（P1-3：`nt_kitty_transmit_png` 首个生产消费者）。
///
/// 路由：`select_backend` 判 Kitty 即发射帧序列（stdout 直写，无多余换行）；
/// 其余后端打印文本回退卡；非 PNG 即用法错。image_id 固定 0（终端分配，
/// 单次预览无复用需求；复用场景由未来 TUI 预览器显式命名）。
fn cmd_img_show(path: &std::path::Path) -> Result<ExitCode> {
    let bytes = std::fs::read(path)
        .map_err(|e| anyhow!("读图片失败 {}：{e}", path.display()))?;
    let (caps, _) = term_caps_from_process_env();
    let backend = nt_neocode_rules::select_backend(&caps);
    let filename = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "image.png".to_string());
    match nt_neocode_rules::img_preview(backend, &filename, &bytes, 0) {
        nt_neocode_rules::ImgPreview::KittyFrames(frames) => {
            use std::io::Write;
            let mut out = std::io::stdout().lock();
            for f in &frames {
                out.write_all(f.as_bytes())
                    .map_err(|e| anyhow!("写图形序列失败：{e}"))?;
            }
            out.flush().map_err(|e| anyhow!("刷 stdout 失败：{e}"))?;
        }
        nt_neocode_rules::ImgPreview::TextCard(card) => {
            println!("{card}");
        }
        nt_neocode_rules::ImgPreview::NotPng => {
            return Err(anyhow!(
                "非 PNG 输入 {}：img show 只接受 PNG（未知格式不猜）",
                path.display()
            ));
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// macOS 态发射台（`osascript`）；其他平台显式不支持（fail-closed，
/// 不伪造"已发送"）。unix-only：`Command` 无窗口，不影响主体平台验证。
fn launch_desktop_notice(notice: &nt_neocode_rules::Notice) -> Result<()> {
    let script = format!(
        "display notification {} with title {}",
        applescript_arg(&notice.body),
        applescript_arg(&notice.title),
    );
    let status = std::process::Command::new("osascript")
        .arg("-e")
        .arg(&script)
        .status()
        .map_err(|e| anyhow!("调起 osascript 失败：{e}"))?;
    if !status.success() {
        return Err(anyhow!("osascript 返回非 0（通知未送达）"));
    }
    Ok(())
}

/// AppleScript 字符串实参转义（防注入：反斜杠与双引号）。
fn applescript_arg(raw: &str) -> String {
    let escaped = raw.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn cmd_permission() -> Result<ExitCode> {
    // U0 单源：toml → neobot config.json → 未配置（三级全显式）。
    let (current, warns, source) = load_effective_preset();
    println!("neocode permission（来源：{source}）");
    for preset in [Preset::Standard, Preset::Plan, Preset::FullAccess] {
        let mark = if Some(preset) == current { "*" } else { "" };
        println!(
            "  {}preset {:<11} fs={:?} approval={:?} read={} write={} execute={}",
            mark,
            preset.key(),
            preset.filesystem(),
            preset.approval(),
            yesno(can_act(Risk::Read, preset)),
            yesno(can_act(Risk::Write, preset)),
            yesno(can_act(Risk::Execute, preset)),
        );
    }
    if current.is_none() {
        println!("  note         未配置：上表为各预设语义，生效值以后端缺省为准");
    }
    println!("  note         本表只展示不执行：轮内放行以后端政策门为准（U6），预设门尚未接线");
    for w in warns {
        println!("  warn         {w}");
    }
    Ok(ExitCode::SUCCESS)
}

fn yesno(allow: bool) -> &'static str {
    if allow {
        "allow"
    } else {
        "deny"
    }
}

/// N3-1 安装健康：run/exec 委派的后端二进制在 PATH 里找不找得到。
///
/// 发现即报（neocode run 默认 `ntcode`，若缺失则 run 必败 —— 早说比晚说好）。
/// 返回 [(名, 在位)]（固定两项，顺序稳定，供打印与单测）。
fn doctor_backends() -> Vec<(&'static str, bool)> {
    ["ntcode", "neotrix"]
        .into_iter()
        .map(|name| {
            let hit = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
                .map(|d| d.join(name))
                .any(|p| p.is_file());
            (name, hit)
        })
        .collect()
}

/// N3-2 技能盘点：数技能（上下文成本代理）。
///
/// 读失败 ⇒ `None`（`unavailable`；不断言原因，loader 内部已分类）。
fn doctor_skills() -> Option<usize> {
    let mut loader = neotrix::skill_loader::SkillLoader::new();
    loader.list_skills().ok().map(|v| v.len())
}

/// N3-3 配置审计：配置文件在不在（不断言有效性）。
///
/// `NeoTrixConfig::load()` 解析失败静默回默认 ⇒ doctor 若只调 load，
/// 会把"坏配置"报成"已加载"。故只报**文件存在性**，有效性不判
/// （判了就是撒谎；有效性校验是配置模块自己的事）。
fn doctor_config() -> (std::path::PathBuf, bool) {
    let p = neotrix::config::NeoTrixConfig::path();
    let hit = p.is_file();
    (p, hit)
}

/// N3-4 权限预设清单：已登记预设名（空即无，可单测）。
fn doctor_profiles() -> Vec<String> {
    neotrix::l6_meta::nt_permission_profiles::list_profiles()
}

// ============================================================================
// P-OSC11 背景探测 I/O 面（执行面；纯部在 nt_neocode_theme）
// ============================================================================

/// P-OSC11：`COLORFGBG` 回退（`fg;bg` 尾段 16 色号）。
///
/// 0–6/8 ⇒ 暗，7/9–15 ⇒ 亮；其余（空/坏形/号段外）⇒ `None`（认输，不猜）。
fn osc11_dark_from_colorfgbg(raw: &str) -> Option<bool> {
    match raw.trim().split(';').next_back()?.trim().parse::<u8>() {
        Ok(0..=6) | Ok(8) => Some(true),
        Ok(7) | Ok(9..=15) => Some(false),
        _ => None,
    }
}

/// OSC 11 应答体抽取：`ESC ] 11 ; <body> (BEL|ST)` → `<body>`。
///
/// 前导与终结符由本层剥离（BEL/ST 两路终结，见 theme 模块注记），
/// 体解析复用 `parse_osc11_body` —— 本函数只做包衣，不认形状。
fn osc11_body_from_reply(reply: &str) -> Option<&str> {
    let after = reply.find("]11;").map(|i| &reply[i + 4..])?;
    let end = after
        .find('\x07')
        .or_else(|| after.find("\x1b\\"))
        .unwrap_or(after.len());
    Some(after[..end].trim())
}

/// 发一次 OSC 11 查询并等应答。非 TTY ⇒ 直接 `None`
/// （不发查询，不污染管道/CI 日志）；`timeout_ms` 内无完整应答 ⇒ `None`
/// （调用方走 `COLORFGBG` 回退）。应答体解析复用 `parse_osc11_body`，
/// 明暗走 `rgb_is_dark`。
///
/// 注：stdin 读是阻塞式的 —— 起读线程＋`recv_timeout` 卡上限；
/// 超时后读线程可能仍堵在 `read` 上，随进程生死（不复用、不 `join`，
/// 每次调用起新线程）。这是 100ms 级探针的可接受代价，不是常驻泄漏。
fn try_osc11_query(timeout_ms: u64) -> Option<bool> {
    use std::time::Duration;
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return None;
    }
    // 查询走 stdout（上已判 TTY，不污染管道）；应答从 stdin 读。
    if std::io::stdout().write_all(b"\x1b]11;?\x1b\\").is_err() {
        return None;
    }
    if std::io::stdout().flush().is_err() {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::spawn(move || {
        use std::io::Read;
        let mut stdin = std::io::stdin();
        let mut buf = Vec::with_capacity(64);
        let mut byte = [0u8; 1];
        loop {
            if buf.len() > 128 {
                break;
            }
            match stdin.read(&mut byte) {
                Ok(0) => break,
                Ok(_) => {
                    buf.push(byte[0]);
                    if byte[0] == 0x07 || buf.ends_with(b"\x1b\\") {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = tx.send(String::from_utf8_lossy(&buf).into_owned());
    });
    let reply = rx.recv_timeout(Duration::from_millis(timeout_ms)).ok()?;
    let body = osc11_body_from_reply(&reply)?;
    let (r, g, b) = parse_osc11_body(body)?;
    Some(rgb_is_dark(r, g, b))
}

/// P-OSC11 I/O 面（带源标签）：OSC 11 查询 → `COLORFGBG` → 认输。
///
/// 源标签供 `env` 展示（调用方可 warn，不猜）。
fn query_osc11_background_src_with(
    timeout_ms: u64,
    colorfgbg: Option<&str>,
) -> (Option<bool>, &'static str) {
    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        // TTY 才发查询（try 内同律复判，此处为标签如实前判；非 TTY 直走回退）。
        if let Some(dark) = try_osc11_query(timeout_ms) {
            return (Some(dark), "osc11");
        }
    }
    // C 诗意回退：先查 COLORFGBG，再认输。
    match colorfgbg.and_then(osc11_dark_from_colorfgbg) {
        Some(dark) => (Some(dark), "colorfgbg"),
        None => (None, "fallback"),
    }
}

/// P-OSC11 I/O 面：发 OSC 11 查询、`timeout_ms` 超时、C 诗意回退
/// （先查 `COLORFGBG` 环境，再认输）。
fn query_osc11_background_src(timeout_ms: u64) -> (Option<bool>, &'static str) {
    let colorfgbg = std::env::var("COLORFGBG").ok();
    query_osc11_background_src_with(timeout_ms, colorfgbg.as_deref())
}

/// 任务指定签名（源标签走 `query_osc11_background_src`）。
#[cfg(test)] // 仅测试引用（生产走 query_osc11_background_src）
fn query_osc11_background(timeout_ms: u64) -> Option<bool> {
    query_osc11_background_src(timeout_ms).0
}

// ============================================================================
// P-PICKER 环境探针组装（执行面；判据在 nt_neocode_img_probe）
// ============================================================================

/// `$TMUX` 置位判定：存在且非空 ⇒ 复用器内。空串即未置
/// （`TMUX=` 的导出残留不算证据，fail-closed 不认）。
fn tmux_present(var: Option<&std::ffi::OsStr>) -> bool {
    var.is_some_and(|v| !v.is_empty())
}

/// P-PICKER：从给定证据组装图形能力初值。判据全在 `caps_from_env` ——
/// 本层只搬运，不二次猜（并行安全：单测走本函数，不碰进程环境）。
fn term_caps_from_parts(term: &str, tmux: bool) -> (TermCaps, bool) {
    caps_from_env(&EnvEvidence { term, tmux })
}

/// P-PICKER：从进程环境组装（读 `$TERM`/`$TMUX`）。
fn term_caps_from_process_env() -> (TermCaps, bool) {
    let term = std::env::var("TERM").unwrap_or_default();
    let tmux = tmux_present(std::env::var_os("TMUX").as_deref());
    term_caps_from_parts(&term, tmux)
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

    #[test]
    fn backend_shape_by_filename() {
        assert_eq!(backend_shape_of("ntcode"), BackendShape::Bare);
        assert_eq!(backend_shape_of("/x/y/neotrix"), BackendShape::NeotrixRun);
        assert_eq!(backend_shape_of("NEOTRIX"), BackendShape::NeotrixRun);
        assert_eq!(backend_shape_of("other"), BackendShape::Bare);
    }

    #[test]
    fn run_argv_shapes() {
        // Bare：裸参原样（ntcode 接口）。
        let (argv, notes) = run_argv(BackendShape::Bare, "g", true, false, 3, None, None);
        assert_eq!(argv, vec!["g", "--line", "--max-rounds", "3"]);
        assert!(notes.is_empty());
        // NeotrixRun：run 子命令 + --headless；max-rounds 无对应项必须注记
        // （⛔ 勿改透传：neotrix run 无此旗，透传会让子进程 clap 报错，RC=2 —— 2026-10-19 实证）。
        let (argv, notes) = run_argv(BackendShape::NeotrixRun, "g", true, false, 3, None, None);
        assert_eq!(argv, vec!["run", "g", "--headless"]);
        assert!(notes.iter().any(|n| n.contains("max-rounds")));
        // tui 不加旗（neotrix run 缺省即交互）；max-rounds 同样只注记、不透传。
        let (argv, notes) = run_argv(BackendShape::NeotrixRun, "g", false, true, 3, None, None);
        assert_eq!(argv, vec!["run", "g"]);
        assert!(notes.iter().any(|n| n.contains("max-rounds")));
    }

    #[test]
    fn img_show_refuses_missing_and_non_png() {
        // ★ P1-3 接线证明：缺文件／非 PNG 即错（只读进程环境不写，并行安全）。
        let missing = std::path::Path::new("/nonexistent-dir-xyz/a.png");
        let err = cmd_img_show(missing).unwrap_err();
        assert!(err.to_string().contains("读图片失败"), "{err:?}");
        let junk = std::env::temp_dir().join(format!("nt_img_{}.txt", std::process::id()));
        std::fs::write(&junk, b"hello not png").expect("fixture");
        let err = cmd_img_show(&junk).unwrap_err();
        assert!(err.to_string().contains("非 PNG"), "{err:?}");
        let _ = std::fs::remove_file(&junk);
    }

    #[test]
    fn continue_context_caps_and_marks() {
        // 20 条内全收 + 头尾界定。
        let msgs: Vec<(String, String)> = (0..3)
            .map(|i| (format!("user{i}"), format!("q{i}")))
            .collect();
        let ctx = continue_context("t", &msgs);
        assert!(ctx.contains("[neocode-continue"), "{ctx}");
        assert!(ctx.contains("user0: q0"), "{ctx}");
        assert!(ctx.ends_with("---\n"), "{ctx}");
        // 超 20 条截断且注记条数。
        let many: Vec<(String, String)> =
            (0..25).map(|i| ("user".to_owned(), format!("q{i}"))).collect();
        let ctx = continue_context("t", &many);
        assert!(ctx.contains("另有 5 条更早未注入"), "{ctx}");
        assert!(ctx.contains("user: q24"), "{ctx}");
        assert!(!ctx.contains("user: q0\n"), "{ctx}");
    }

    #[test]
    fn json_envelope_shape() {
        let out = json_envelope("hi", 0);
        let v: serde_json::Value = serde_json::from_str(&out).expect("valid json");
        assert_eq!(v["response"], "hi");
        assert_eq!(v["exit"], 0);
        assert!(v.get("stats").is_none(), "不编遥测");
    }

    #[test]
    fn resolve_explicit_paths() {
        // hermetic：在位者用 sh（必在 PATH），缺席者用不可能名。
        let (bin, shape) = resolve_run_backend("sh").expect("sh resolves");
        assert_eq!(bin, "sh");
        assert_eq!(shape, BackendShape::Bare);
        assert!(resolve_run_backend("neocode-backend-xyz-absent").is_err());
    }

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

    /// B-2 证据门：arm→同类型补全 Claimed→tail 交还→窗口界 Released 原样重放；
    /// 无等待查询的补全 Unclaimed。
    #[test]
    fn test_evidence_gate_arm_claim_release() {
        // 1. 无等待查询 ⇒ 补全序列不得被认领（Unclaimed）。
        let out = reassemble("1b5b3f36313b3463", &[], 0, true);
        assert!(
            matches!(out, FeedOutcome::Unclaimed { .. }),
            "无查询时必须 Unclaimed: {out:?}"
        );

        // 2. 有等待查询 + 补全匹配 ⇒ Claimed，tail 交还。
        let out = reassemble("1b5b3f36313b3463", &["DA1".to_string()], 0, true);
        assert!(matches!(out, FeedOutcome::Claimed { kind: ReplyKind::PrimaryDeviceAttributes, .. }),
            "有查询时必须 Claimed: {out:?}");

        // 3. 窗口界：先喂部分 CSI（Incomplete → Held，held=4 字节）；
        //    再喂剩余 2 字节 CSI（held 总长 6 ≤ 64，补全完整 CSI ⇒ Claimed）。
        let mut r2 = InputReassembler::new();
        r2.arm(true);
        r2.note_query(ReplyKind::PrimaryDeviceAttributes);
        let out3 = r2.feed(&[0x1b, 0x5b, 0x3f, 0x36], 0); // "1b5b3f36" 部分 CSI
        assert!(matches!(out3, FeedOutcome::Held), "部分 CSI 应 Held: {out3:?}");
        let out4 = r2.feed(&[0x34, 0x63], 0); // 剩余 "3463"，held 总长 6 ≤ 64
        match &out4 {
            FeedOutcome::Claimed { kind, tail, .. } => {
                assert_eq!(*kind, ReplyKind::PrimaryDeviceAttributes, "Claimed kind 应为 PrimaryDeviceAttributes: {out4:?}");
                assert!(tail.is_empty(), "Claimed tail 应为空: {out4:?}");
            }
            other => panic!("补全完整 CSI 应 Claimed: {other:?}"),
        }

        // 5. arm=false 时，即使有查询也不得 Claimed。
        let out5 = reassemble("1b5b3f36313b3463", &["DA1".to_string()], 0, false);
        assert!(
            !matches!(out5, FeedOutcome::Claimed { .. }),
            "未武装时不得 Claimed: {out5:?}"
        );
    }

    /// 错误类型 ⇒ 用法错误而不是 panic。
    #[test]
    fn unknown_query_kind_errors_cleanly() {
        assert!(parse_reply_kind("NOPE").is_err());
    }

    /// B-3：img show 非 PNG ⇒ 用法错误，不静默。
    #[test]
    fn test_img_show_rejects_non_png() {
        let tmp = std::env::temp_dir().join(format!("nt_img_not_png_{}.txt", std::process::id()));
        std::fs::write(&tmp, b"not a png").expect("seed fixture");
        let err = cmd_img_show(&tmp).unwrap_err();
        assert!(
            err.to_string().contains("非 PNG 输入"),
            "非 PNG 输入应拒绝：{err:?}"
        );
        let _ = std::fs::remove_file(&tmp);
    }

    /// B-3：img show 缺失文件 ⇒ 错误，不静默。
    #[test]
    fn test_img_show_rejects_missing() {
        let missing = std::path::Path::new("/nonexistent-dir-xyz/a.png");
        let err = cmd_img_show(missing).unwrap_err();
        assert!(
            err.to_string().contains("读图片失败"),
            "缺失文件应拒绝：{err:?}"
        );
    }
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
    fn cost_line_matches_tracker_format() {
        // E6：cost 行必须与 CostTracker::status_line 同形（$x.xxxx/Ntok/Magents）。
        // 新 tracker 默认 0 ⇒ "$0.0000/0tok/0agents"。
        let line = cost_line();
        assert!(
            line.starts_with('$') && line.contains("tok") && line.contains("agents"),
            "cost line must follow tracker format, got {line:?}"
        );
    }

    #[test]
    fn compact_below_threshold_is_ok_noop() {
        // E2b：低占用＋少轮数 ⇒ Ok + 不压（规划层已测，此处只保接线不断）。
        assert!(cmd_compact(5, 1_000, 20_000, 10, false, false).is_ok());
    }

    #[test]
    fn doctor_never_fails_closed_loop() {
        // N3：预检四维全部 fail-soft ⇒ doctor 永不因某维查不到而 Err。
        // 这是 fail-soft 设计的不变量（"全列出来，不是不全绿就不给看"）。
        assert!(cmd_doctor().is_ok());
    }

    #[test]
    fn doctor_backends_covers_both_runners() {
        // ★ 两后端都在表里（变异探针：删一项即红）
        let rows = doctor_backends();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].0, "ntcode");
        assert_eq!(rows[1].0, "neotrix");
        assert_eq!(presence_label(true), "present");
        assert_eq!(presence_label(false), "absent");
    }

    #[test]
    fn doctor_skills_is_stable_within_process() {
        // 同进程同 fs 下两次盘点一致（loader 内部已分类，此处只保稳定性）
        assert_eq!(doctor_skills(), doctor_skills());
    }

    #[test]
    fn doctor_config_reports_truthfully() {
        // 存在性断言与文件系统一致（坏配置不断言有效性，只报存在）
        let (p, hit) = doctor_config();
        assert_eq!(p, neotrix::config::NeoTrixConfig::path());
        assert_eq!(hit, p.is_file());
    }

    #[test]
    fn doctor_profiles_list_hygiene() {
        // 无空名；空表由 join_profiles 显式标 (none)（变异探针：空表吐空串即红）
        let names = doctor_profiles();
        assert!(names.iter().all(|n| !n.is_empty()));
        assert_eq!(join_profiles(&[]), "(none)");
        assert_eq!(
            join_profiles(&["a".to_string(), "b".to_string()]),
            "a / b"
        );
    }

    #[test]
    fn config_show_never_fails() {
        // E8：读路径同样 fail-soft —— 缺文件/坏文件都 Ok（打 warning 照显默认）。
        // 家目录在测试沙箱也存在（或回退为空路径走默认），故不断言输出内容，
        // 只保"不 Err"这一条（输出格式由真机验证）。
        assert!(cmd_config().is_ok());
    }

    #[cfg(test)]
    fn tmp_cfg(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "neocode-bin-test-{}-{name}.toml",
            std::process::id()
        ))
    }

    #[cfg(test)]
    fn tmp_json(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "neocode-bin-test-{}-{name}.json",
            std::process::id()
        ))
    }

    #[test]
    fn keymap_set_roundtrip_and_refusals() {
        // ★ B-4 往返：set → 文件 → 重载 → apply_keymap 生效；拒绝态不动文件。
        let p = tmp_cfg("b4-set");
        let _ = std::fs::remove_file(&p);
        // 1) set 成功路径（文件此前不存在 ⇒ 建最小骨架）
        assert!(cmd_config_keymap_set(&p, "ctrl+y=paste").is_ok());
        let file = load_config(&p).expect("reload");
        let (map, _) = apply_keymap(&Keymap::defaults(), &file);
        assert_eq!(map.lookup("ctrl+y"), Some(Action::Paste));
        // 2) unbind 路径
        assert!(cmd_config_keymap_set(&p, "ctrl+v=unbind").is_ok());
        let file = load_config(&p).expect("reload2");
        let (map, _) = apply_keymap(&Keymap::defaults(), &file);
        assert_eq!(map.lookup("ctrl+v"), None, "unbind 应摘掉默认绑定");
        // 3) 未知标签拒绝＋文件不动
        let before = std::fs::read_to_string(&p).expect("read");
        assert!(cmd_config_keymap_set(&p, "ctrl+j=nope").is_err());
        assert_eq!(std::fs::read_to_string(&p).expect("read2"), before);
        // 4) 固定键拒绝
        assert!(cmd_config_keymap_set(&p, "enter=paste").is_err());
        // 5) 重复占用拒绝（ctrl+o 已被 details 占）
        assert!(cmd_config_keymap_set(&p, "ctrl+o=paste").is_err());
        // 6) 大小写归一：CTRL+Y 覆写等价命中并去重（文件里只留一条）
        assert!(cmd_config_keymap_set(&p, "CTRL+Y=details").is_ok());
        let text = std::fs::read_to_string(&p).expect("read3");
        assert_eq!(text.matches("ctrl+y").count(), 1, "归一后不产生重复键：{text}");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn keymap_remove_restores_default() {
        // ★ B-4 往返：set 覆写 → remove → 回落默认；无覆写幂等（仍 SUCCESS）。
        let p = tmp_cfg("b4-rm");
        let _ = std::fs::remove_file(&p);
        assert!(cmd_config_keymap_set(&p, "ctrl+v=unbind").is_ok());
        assert!(cmd_config_keymap_remove(&p, "ctrl+v").is_ok());
        let file = load_config(&p).expect("reload");
        let (map, _) = apply_keymap(&Keymap::defaults(), &file);
        assert_eq!(map.lookup("ctrl+v"), Some(Action::Paste), "remove 后回落默认");
        assert!(cmd_config_keymap_remove(&p, "ctrl+v").is_ok(), "幂等");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn config_set_preset_roundtrip() {
        // U3：写→读闭环（临时路径，不碰真家目录；写的是 json 主源）。
        let p = tmp_json("set-preset");
        let _ = std::fs::remove_file(&p);
        assert!(cmd_config_set_preset(&p, "plan").is_ok());
        let text = std::fs::read_to_string(&p).expect("reload");
        let value: serde_json::Value = serde_json::from_str(&text).expect("json");
        assert_eq!(
            value.get("permissions").and_then(|v| v.get("preset")).and_then(|v| v.as_str()),
            Some("plan")
        );
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn config_set_preset_rejects_unknown() {
        // 未知预设 ⇒ Err（fail-closed），且不写文件。
        let p = tmp_json("set-preset-bad");
        let _ = std::fs::remove_file(&p);
        assert!(cmd_config_set_preset(&p, "ultra").is_err());
        assert!(!p.exists(), "拒绝时不得落盘");
    }

    #[test]
    fn config_set_preset_refuses_broken_file() {
        // U3 反转旧 repair 语义：json 是 neobot 的文件，坏了**拒绝覆盖**
        // （旧 toml repair 是自家文件才敢重建）。内容必须逐位不动。
        let p = tmp_json("set-preset-repair");
        std::fs::write(&p, "{broken!!!").expect("seed broken");
        assert!(cmd_config_set_preset(&p, "standard").is_err());
        assert_eq!(std::fs::read_to_string(&p).expect("reread"), "{broken!!!");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn config_set_preset_preserves_other_keys() {
        // 合并写入：别家键原样保留（整文件重建等于删用户配置）。
        let p = tmp_json("set-preset-merge");
        std::fs::write(&p, r#"{"permissions": {"preset": "standard"}, "other": 1}"#)
            .expect("seed");
        assert!(cmd_config_set_preset(&p, "plan").is_ok());
        let text = std::fs::read_to_string(&p).expect("reload");
        let value: serde_json::Value = serde_json::from_str(&text).expect("json");
        assert_eq!(
            value.get("permissions").and_then(|v| v.get("preset")).and_then(|v| v.as_str()),
            Some("plan")
        );
        assert_eq!(value.get("other").and_then(|v| v.as_i64()), Some(1));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn preset_label_for_paths() {
        // E5b 展示函数三态（临时路径，不碰家目录）。
        let missing = tmp_cfg("label-missing");
        let _ = std::fs::remove_file(&missing);
        assert_eq!(preset_label_for(&missing), "(unset)");
        let p = tmp_cfg("label-plan");
        std::fs::write(&p, "[permissions]\npreset = \"plan\"\n").expect("seed");
        assert_eq!(preset_label_for(&p), "plan");
        std::fs::write(&p, "[keymap\nbroken").expect("seed broken");
        assert_eq!(preset_label_for(&p), "(unset)", "坏文件静默回落");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn compact_force_is_ok() {
        // force 路径同样 Ok（显式命令不受阈值限）。
        assert!(cmd_compact(50, 100, 20_000, 10, true, false).is_ok());
    }

    #[test]
    fn compact_stopping_point_is_ok() {
        // DS-Bot 吸收接线：停止点 CLI 路径 Ok（used/limit 过线 + at_stopping_point）。
        assert!(cmd_compact(50, 19_000, 20_000, 10, false, true).is_ok());
    }

    #[test]
    fn exec_rejects_empty_prompt_source() {
        // E3：三选一缺失 ⇒ 用法错误（必须在 spawn 子进程之前拦下，
        // 否则会启动后端空转到超时）。门配置空表（本单测只验三选一）。
        let empty = gate_cfg(&[], &[], &[]);
        assert!(cmd_exec(None, None, false, false, 60, "neotrix", None, None, &empty, None, false, false).is_err());
        assert!(cmd_exec(Some("  "), None, false, false, 60, "neotrix", None, None, &empty, None, false, false).is_err());
    }

    #[test]
    fn exec_missing_backend_errors_cleanly() {
        // 后端不在 ⇒ 可操作错误，不 panic（用一个必定不存在的路径）。
        // 门配置空表（本单测只验启动错文案）。
        let empty = gate_cfg(&[], &[], &[]);
        let r = cmd_exec(
            Some("hi"),
            None,
            false,
            false,
            1,
            "/nonexistent-neotrix-backend-xyz",
            None,
            None,
            &empty,
            None,
            false,
            false,
        );
        assert!(r.is_err(), "missing backend must error, not panic");
    }

    #[test]
    fn index_like_names_are_skipped() {
        assert!(is_index_like("index.json"));
        assert!(is_index_like("sessions.json"));
        assert!(!is_index_like("session-1.jsonl"));
    }

    #[test]
    fn effective_preset_single_source_order() {
        // U0 单源：config.json 主 → toml 只读镜像 → 未配置；全显式，无默认。
        // （2026-10-13 前本用例钉 toml 优先；U0 改判 json 主，此处跟判据走。）
        let (p, _, src) =
            resolve_effective_preset(
                Some("[permissions]\npreset = \"plan\"\n"),
                "neocode.toml",
                None,
            );
        assert_eq!(p, Some(Preset::Plan));
        assert_eq!(src, "neocode.toml");
        let (p, _, src) = resolve_effective_preset(
            Some("[permissions]\n"),
            "neocode.toml",
            Some(r#"{"permissions": {"preset": "standard"}}"#),
        );
        assert_eq!(p, Some(Preset::Standard));
        assert_eq!(src, "neobot config.json");
        // 双配冲突 ⇒ json 主胜出（本条即翻转判据；翻回去 ⇒ 红）。
        let (p, _, src) = resolve_effective_preset(
            Some("[permissions]\npreset = \"plan\"\n"),
            "neocode.toml",
            Some(r#"{"permissions": {"preset": "standard"}}"#),
        );
        assert_eq!(p, Some(Preset::Standard));
        assert_eq!(src, "neobot config.json");
        let (p, _, src) = resolve_effective_preset(None, "neocode.toml", None);
        assert_eq!(p, None);
        assert_eq!(src, "unset");
        let (p, warns, src) =
            resolve_effective_preset(Some("["), "neocode.toml", Some("{bad"));
        assert_eq!(p, None);
        assert_eq!(src, "unset");
        assert_eq!(warns.len(), 2);
        let (p, warns, _) = resolve_effective_preset(
            None,
            "neocode.toml",
            Some(r#"{"permissions": {"preset": "turbo"}}"#),
        );
        assert_eq!(p, None);
        assert!(warns.iter().any(|w| w.contains("turbo")));
        // 改名兼容：祖父标签原样回显（标签撒谎=来源造假）。
        let (p, _, src) = resolve_effective_preset(
            Some("[permissions]\npreset = \"plan\"\n"),
            "neocli.toml",
            None,
        );
        assert_eq!(p, Some(Preset::Plan));
        assert_eq!(src, "neocli.toml");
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

    // ── CX-X2：exec --sandbox/-s × --ask-for-approval/-a（Codex 双轴透传） ──

    #[test]
    fn cx_x2_sandbox_values_passthrough_canonical() {
        // 值透传：复用 Sandbox::parse；大小写/下划线宽容，透传恒规范形。
        assert_eq!(
            exec_sandbox_arg(Some("read-only")).expect("ok"),
            Some("read-only".to_owned())
        );
        assert_eq!(
            exec_sandbox_arg(Some("READ-ONLY")).expect("ok"),
            Some("read-only".to_owned())
        );
        assert_eq!(
            exec_sandbox_arg(Some("workspace_write")).expect("ok"),
            Some("workspace-write".to_owned())
        );
        assert_eq!(
            exec_sandbox_arg(Some("danger-full-access")).expect("ok"),
            Some("danger-full-access".to_owned())
        );
        assert_eq!(exec_sandbox_arg(None).expect("ok"), None);
    }

    #[test]
    fn cx_x2_sandbox_unknown_fails_closed() {
        // 未知值 fail-closed（不猜不回落）。
        assert!(exec_sandbox_arg(Some("ultra")).is_err());
        assert!(exec_sandbox_arg(Some("")).is_err());
        assert!(
            exec_sandbox_arg(Some("disabled")).is_err(),
            "本仓 nt_sandbox 的 disabled 非 Codex 档，不收"
        );
    }

    #[test]
    fn cx_x2_approval_values_passthrough_canonical() {
        assert_eq!(
            exec_approval_arg(Some("untrusted")).expect("ok"),
            Some("untrusted".to_owned())
        );
        assert_eq!(
            exec_approval_arg(Some("on-request")).expect("ok"),
            Some("on-request".to_owned())
        );
        assert_eq!(
            exec_approval_arg(Some("on_failure")).expect("ok"),
            Some("on-failure".to_owned())
        );
        assert_eq!(
            exec_approval_arg(Some("NEVER")).expect("ok"),
            Some("never".to_owned())
        );
        assert_eq!(exec_approval_arg(None).expect("ok"), None);
    }

    #[test]
    fn cx_x2_approval_unknown_fails_closed() {
        assert!(exec_approval_arg(Some("sometimes")).is_err());
        assert!(
            exec_approval_arg(Some("suggest")).is_err(),
            "neotrix run 的 suggest 非 Codex 档，不收"
        );
    }

    #[test]
    fn cx_x2_exec_rejects_bad_flags_before_spawn() {
        // 非法值在 spawn 子进程之前拦下（后端缺席也不应走到启动）。
        // 门配置用空表（本单测只验旗校验；门逻辑另有专测）。
        let empty = gate_cfg(&[], &[], &[]);
        assert!(
            cmd_exec(Some("hi"), None, false, false, 60, "neotrix", Some("ultra"), None, &empty, None, false, false)
                .is_err()
        );
        assert!(
            cmd_exec(
                Some("hi"),
                None,
                false,
                false,
                60,
                "neotrix",
                None,
                Some("sometimes"),
                &empty,
                None,
                false,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn exec_gate_refuses_before_spawn() {
        // ★ 门装在 spawn 之前：deny 下后端再缺席也到不了启动
        // （错误是规则拒绝，不是"无法启动后端"）。
        let cfg = gate_cfg(&["Exec(*)"], &[], &[]);
        let err = cmd_exec(
            Some("hi"),
            None,
            false,
            false,
            60,
            "definitely-not-a-backend-xyz",
            None,
            None,
            &cfg,
            None,
            false,
            false,
        )
        .unwrap_err();
        assert!(err.to_string().contains("规则拒绝"), "{err:?}");
        // 放行路：门过，后端缺席才报启动错（证明门不在 spawn 之后）。
        let cfg = gate_cfg(&[], &[], &[]);
        let err = cmd_exec(
            Some("hi"),
            None,
            false,
            false,
            60,
            "definitely-not-a-backend-xyz",
            None,
            None,
            &cfg,
            None,
            false,
            false,
        )
        .unwrap_err();
        assert!(err.to_string().contains("无法启动后端"), "{err:?}");
    }

    // ── W3-B2b：exec 门装配 ──

    #[cfg(test)]
    fn gate_cfg(deny: &[&str], ask: &[&str], allow: &[&str]) -> nt_neocode_rules::NeocodeConfigFile {
        nt_neocode_rules::NeocodeConfigFile {
            keymap: Default::default(),
            preset: None,
            rules_deny: deny.iter().map(|s| s.to_string()).collect(),
            rules_ask: ask.iter().map(|s| s.to_string()).collect(),
            rules_allow: allow.iter().map(|s| s.to_string()).collect(),
            hooks: Vec::new(),
        }
    }

    #[test]
    fn resolve_exec_preset_matrix() {
        // 双旗齐全 → 矩阵映射
        assert_eq!(
            resolve_exec_preset(Some("workspace-write"), Some("on-request"), None)
                .expect("ok")
                .key(),
            "standard"
        );
        assert_eq!(
            resolve_exec_preset(Some("read-only"), Some("never"), None)
                .expect("ok")
                .key(),
            "plan"
        );
        // 自相矛盾 → Err（fail-closed，不猜）
        assert!(resolve_exec_preset(Some("danger-full-access"), Some("on-request"), None).is_err());
        // 单旗/无旗 → 配置回退 → Standard 缺省
        assert_eq!(
            resolve_exec_preset(Some("read-only"), None, None)
                .expect("ok")
                .key(),
            "standard"
        );
        assert_eq!(
            resolve_exec_preset(None, None, Some(Preset::Plan))
                .expect("ok")
                .key(),
            "plan"
        );
        assert_eq!(
            resolve_exec_preset(None, None, None).expect("ok").key(),
            "standard"
        );
    }

    #[test]
    fn exec_gate_check_refuses_with_actionable_errors() {
        // deny → 规则拒绝（spawn 前；后端再缺席也到不了启动）
        let cfg = gate_cfg(&["Exec(*)"], &[], &[]);
        let err = exec_gate_check(&cfg, None, None, None, "ntcode", false, false, "").unwrap_err();
        assert!(err.to_string().contains("规则拒绝"), "{err:?}");
        // ask → 非交互按拒（CX-X2；基线 approval-Ask 不走这里）
        let cfg = gate_cfg(&[], &["Exec(*)"], &[]);
        let err = exec_gate_check(&cfg, None, None, None, "ntcode", false, false, "").unwrap_err();
        assert!(err.to_string().contains("非交互"), "{err:?}");
        // Plan＋allow → 仍拒（地基锁死；变异探针：去地基即红）
        let cfg = gate_cfg(&[], &[], &["Exec(*)"]);
        let err = exec_gate_check(&cfg, Some(Preset::Plan), None, None, "ntcode", false, false, "").unwrap_err();
        assert!(err.to_string().contains("Plan"), "{err:?}");
        // 放行路
        let cfg = gate_cfg(&[], &[], &["Exec(*)"]);
        assert_eq!(
            exec_gate_check(&cfg, None, None, None, "ntcode", false, false, "").expect("ok"),
            Preset::Standard
        );
    }

    #[test]
    fn exec_gate_check_auto_turns_ask_into_pass_with_note() {        // ★ D9 接线证明：--auto 下显式 ask 放行（删 auto 分支即红）
        let cfg = gate_cfg(&[], &["Exec(*)"], &[]);
        assert_eq!(
            exec_gate_check(&cfg, None, None, None, "ntcode", true, false, "").expect("auto ok"),
            Preset::Standard
        );
        // deny 照拦（auto 也拦）
        let cfg = gate_cfg(&["Exec(*)"], &[], &[]);
        let err = exec_gate_check(&cfg, None, None, None, "ntcode", true, false, "").unwrap_err();
        assert!(err.to_string().contains("规则拒绝"), "{err:?}");
    }

    #[test]
    fn managed_only_line_tracks_requirements_side() {
        // ★ B7 显示接线证明：requirements 置位即 on；config 侧不算（本行只读 req_set）
        let p = std::path::Path::new("/nonexistent-requirements.toml");
        let on = managed_only_line(true, p);
        assert!(on.contains("on"), "got: {on}");
        assert!(on.contains("requirements.toml"), "带路径备查，got: {on}");
        let off = managed_only_line(false, p);
        assert!(off.contains("off"), "got: {off}");
    }

    #[test]
    fn run_gate_check_refuses_before_spawn() {
        // ★ B14 接线证明：Plan＋allow 下 run 在 spawn 前被拒（删门调用即红）。
        let cfg = gate_cfg(&[], &[], &["Run(*)"]);
        let err = run_gate_check(&cfg, Some(Preset::Plan), "auto", false, "").unwrap_err();
        assert!(err.to_string().contains("Plan"), "{err:?}");
        // 规则 deny 行（tool=Run）即拒
        let cfg = gate_cfg(&["Run(*)"], &[], &[]);
        let err = run_gate_check(&cfg, None, "auto", false, "").unwrap_err();
        assert!(err.to_string().contains("规则拒绝"), "{err:?}");
        // Exec 行不管 run（不串味）
        let cfg = gate_cfg(&["Exec(*)"], &[], &[]);
        assert_eq!(
            run_gate_check(&cfg, None, "auto", false, "").expect("ok"),
            Preset::Standard
        );
        // 默认放行（无预设无规则 ⇒ Standard）
        let cfg = gate_cfg(&[], &[], &[]);
        assert_eq!(
            run_gate_check(&cfg, None, "auto", false, "").expect("ok"),
            Preset::Standard
        );
    }

    #[test]
    fn ask_interactive_allow_matrix() {
        // ★ P0-2 接线证明：非 TTY 恒拒（读行再肯定也拒；变异探针：去 tty 门即红）；
        // TTY 下 y 放行一次、其余拒、EOF 缺席拒（变异探针：默认放行即红）。
        fn ans(s: Option<&str>) -> impl FnMut() -> Option<String> {
            let v = s.map(str::to_string);
            move || v.clone()
        }
        assert!(!ask_interactive_allow_with("Exec", false, &mut ans(Some("y"))));
        assert!(ask_interactive_allow_with("Exec", true, &mut ans(Some("y"))));
        assert!(ask_interactive_allow_with("Exec", true, &mut ans(Some("YES"))));
        assert!(!ask_interactive_allow_with("Exec", true, &mut ans(Some("n"))));
        assert!(!ask_interactive_allow_with("Exec", true, &mut ans(Some(""))));
        assert!(!ask_interactive_allow_with("Run", true, &mut ans(None)));
    }

    // ── P0-1 hooks 执行引擎 v1（command 种；unix fixture） ──

    #[cfg(unix)]
    #[cfg(test)]
    fn hook_cfg(pairs: &[(&str, &str)]) -> nt_neocode_rules::NeocodeConfigFile {
        // pairs: (matcher, argv0 payload)；/bin/echo 原样吐出 payload 行。
        let mut cfg = gate_cfg(&[], &[], &[]);
        for (matcher, payload) in pairs {
            cfg.hooks.push(nt_neocode_rules::HookHandlerSpec {
                event: nt_neocode_rules::HookEvent::PreToolUse,
                matcher: matcher.to_string(),
                if_rule: None,
                delivery: nt_neocode_rules::HookDelivery::Command(vec![
                    "/bin/echo".to_string(),
                    payload.to_string(),
                ]),
                timeout_ms: Some(5000),
                async_mode: nt_neocode_rules::AsyncMode::Sync,
            });
        }
        cfg
    }

    // （v1 的 hook_command_maps_exit_and_output／hook_command_timeout_kills 已随
    // 执行器下沉 lib：执行语义由 `neotrix::l1_action::nt_hook_exec` 的
    // command_parses_deny_allow_and_silent／command_failure_and_timeout_verdicts
    // 逐条覆盖（含超时 kill）；bin 只留门接线级测试。）

    #[test]
    #[cfg(unix)]
    fn pre_tool_use_hook_denies_and_respects_managed() {
        // ★ P0-1 门接线：deny 即拒（带 hook 标识）；managed-only 跳过＋放行；
        // 无 hook 零行为。
        let cfg = hook_cfg(&[("Exec", r#"{"decision":"deny","reason":"policy"}"#)]);
        let err = fire_pre_tool_use_hooks("Exec", &cfg, false, "").unwrap_err();
        assert!(err.to_string().contains("hook=PreToolUse/Exec"), "{err:?}");
        assert!(err.to_string().contains("policy"), "{err:?}");
        // managed-only：同一 deny hook 跳过 → 放行。
        assert!(fire_pre_tool_use_hooks("Exec", &cfg, true, "").is_ok());
        // 他工具名不触发。
        assert!(fire_pre_tool_use_hooks("Run", &cfg, false, "").is_ok());
        // 空配置零行为。
        let empty = gate_cfg(&[], &[], &[]);
        assert!(fire_pre_tool_use_hooks("Exec", &empty, false, "").is_ok());
    }

    #[test]
    #[cfg(unix)]
    fn pre_tool_use_hook_if_gates_firing() {
        // ★ B-4 if 执行面（端到端 TOML→spec→发射判定）：命中才跑；未命中＝常规未激活。
        let cfg = nt_neocode_rules::parse_config(
            "[hooks.PreToolUse]\n\
             \"Exec\" = [{ command = [\"/bin/echo\", \"{\\\"decision\\\":\\\"deny\\\",\\\"reason\\\":\\\"if-hit\\\"}\"], \"if\" = \"Exec(git *)\" }]\n",
        )
        .expect("parse");
        let err = fire_pre_tool_use_hooks("Exec", &cfg, false, "git status").unwrap_err();
        assert!(err.to_string().contains("if-hit"), "命中 if 须发射：{err}");
        assert!(
            fire_pre_tool_use_hooks("Exec", &cfg, false, "ls -la").is_ok(),
            "未命中 if＝常规未激活（不跑 hook，不拦）"
        );
    }

    #[test]
    #[cfg(unix)]
    fn post_tool_use_fires_and_deny_is_advisory() {
        // ★ D8.8-7：PostToolUse 发射点（摘 fire_post 调用即红——标记文件不出现）；
        // deny 仅记行不拦（advisory：返回 Ok）。
        let dir = std::env::temp_dir().join(format!("nt_post_hook_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let mark = dir.join("fired.txt");
        let mk_spec = |argv: Vec<String>| nt_neocode_rules::HookHandlerSpec {
            event: nt_neocode_rules::HookEvent::PostToolUse,
            matcher: "Run".to_string(),
            if_rule: None,
            delivery: nt_neocode_rules::HookDelivery::Command(argv),
            timeout_ms: Some(5000),
            async_mode: nt_neocode_rules::AsyncMode::Sync,
        };
        let mut cfg = gate_cfg(&[], &[], &[]);
        cfg.hooks.push(mk_spec(vec![
            "/bin/sh".to_string(),
            "-c".to_string(),
            format!("printf fired > {}", mark.display()),
        ]));
        let out = fire_post_tool_use_hooks("Run", &cfg, false, "goal", 0);
        assert!(out.is_ok(), "{out:?}");
        assert!(mark.is_file(), "PostToolUse 须发射（标记文件须出现）");
        // deny：发射但不拦（advisory 矩阵）。
        let _ = std::fs::remove_file(&mark);
        cfg.hooks[0] = mk_spec(vec![
            "/bin/sh".to_string(),
            "-c".to_string(),
            format!(
                "printf '%s\\n' '{{\"decision\":\"deny\",\"reason\":\"x\"}}'; printf fired > {}",
                mark.display()
            ),
        ]);
        let out = fire_post_tool_use_hooks("Run", &cfg, false, "goal", 1);
        assert!(out.is_ok(), "PostToolUse deny 仅记行不拦：{out:?}");
        assert!(mark.is_file(), "deny 也须发射过");
        // matcher 不匹配不发射。
        let _ = std::fs::remove_file(&mark);
        let out = fire_post_tool_use_hooks("Exec", &cfg, false, "prompt", 0);
        assert!(out.is_ok());
        assert!(!mark.is_file(), "matcher=Run 不匹配 Exec 不发射");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(unix)]
    fn hook_payload_carries_tool_input() {
        // C4a（§D8.13）：Pre/Post payload 增 `tool_input`——Run→goal／Exec→prompt／
        // 兜底→args。
        // ★ 变异探针：改任一键名（如 Exec 的 prompt→input）⇒ 本测红。
        let dir = std::env::temp_dir().join(format!("nt_ti_payload_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let cap = dir.join("stdin.json");
        let mk_spec = |event: nt_neocode_rules::HookEvent, matcher: &str| {
            nt_neocode_rules::HookHandlerSpec {
                event,
                matcher: matcher.to_string(),
                if_rule: None,
                delivery: nt_neocode_rules::HookDelivery::Command(vec![
                    "/bin/sh".to_string(),
                    "-c".to_string(),
                    format!("cat > {}", cap.display()),
                ]),
                timeout_ms: Some(5000),
                async_mode: nt_neocode_rules::AsyncMode::Sync,
            }
        };
        let read = || -> serde_json::Value {
            serde_json::from_str(&std::fs::read_to_string(&cap).expect("captured")).expect("json")
        };
        let mut cfg = gate_cfg(&[], &[], &[]);
        cfg.hooks
            .push(mk_spec(nt_neocode_rules::HookEvent::PreToolUse, "Run"));
        cfg.hooks
            .push(mk_spec(nt_neocode_rules::HookEvent::PostToolUse, "Exec"));
        fire_pre_tool_use_hooks("Run", &cfg, false, "do X").expect("pre");
        assert_eq!(
            read(),
            serde_json::json!({
                "event": "PreToolUse",
                "tool": "Run",
                "tool_input": {"goal": "do X"},
            }),
            "Pre payload 须含 tool_input.goal（Run）"
        );
        let _ = std::fs::remove_file(&cap);
        fire_post_tool_use_hooks("Exec", &cfg, false, "prompt text", 3).expect("post");
        assert_eq!(
            read(),
            serde_json::json!({
                "event": "PostToolUse",
                "tool": "Exec",
                "exit_code": 3,
                "tool_input": {"prompt": "prompt text"},
            }),
            "Post payload 须含 tool_input.prompt（Exec）＋exit_code"
        );
        let _ = std::fs::remove_file(&cap);
        // 兜底键：未列工具（形状稳定，不静默丢入参）。
        let mut cfg2 = gate_cfg(&[], &[], &[]);
        cfg2.hooks
            .push(mk_spec(nt_neocode_rules::HookEvent::PreToolUse, "Foo"));
        fire_pre_tool_use_hooks("Foo", &cfg2, false, "raw args").expect("pre-fallback");
        assert_eq!(
            read()["tool_input"],
            serde_json::json!({"args": "raw args"}),
            "兜底工具键＝args"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(unix)]
    fn hook_payload_caps_tool_input_at_64kib() {
        // C4a 截断律：>64KiB 值截断＋尾标（截断不告＝撒谎）；char 边界安全。
        // ★ 变异探针：删尾标（或按字节硬切不回退边界）⇒ 本测红。
        assert_eq!(cap_hook_input("short"), "short", "未超限原样（无标记）");
        let exact = "a".repeat(HOOK_INPUT_CAP_BYTES);
        assert_eq!(cap_hook_input(&exact), exact, "恰在上限不截");
        // 65522 是首个截断位（65536−尾标 14 字节）——若落在 € 的第 2 字节须回退。
        let s = format!("{}{}", "a".repeat(65521), "€".repeat(100));
        let capped = cap_hook_input(&s);
        assert_eq!(
            capped,
            format!("{}{HOOK_INPUT_TRUNC_MARK}", "a".repeat(65521)),
            "多字节边界须回退（65522 落在 € 第 2 字节）"
        );
        assert!(
            capped.len() <= HOOK_INPUT_CAP_BYTES,
            "截断后仍须 ≤64KiB：{}",
            capped.len()
        );
    }

    #[test]
    #[cfg(unix)]
    fn exec_gate_runs_hooks_after_rules() {
        // ★ P0-1 门接线证明：规则放行＋hook deny ⇒ 整门拒（删 fire 调用即红）；
        // managed-only 下同一 hook 跳过 ⇒ 放行。
        let mut cfg = gate_cfg(&[], &[], &[]);
        cfg.hooks.push(nt_neocode_rules::HookHandlerSpec {
            event: nt_neocode_rules::HookEvent::PreToolUse,
            matcher: "Exec".to_string(),
            if_rule: None,
            delivery: nt_neocode_rules::HookDelivery::Command(vec![
                "/bin/echo".to_string(),
                r#"{"decision":"deny","reason":"hook-policy"}"#.to_string(),
            ]),
            timeout_ms: Some(5000),
            async_mode: nt_neocode_rules::AsyncMode::Sync,
        });
        let err = exec_gate_check(&cfg, None, None, None, "ntcode", false, false, "").unwrap_err();
        assert!(err.to_string().contains("hook-policy"), "{err:?}");
        assert!(exec_gate_check(&cfg, None, None, None, "ntcode", false, true, "").is_ok());
    }

    #[test]
    #[cfg(unix)]
    fn cmd_exec_sites_honor_gate_param() {
        // ★ P0-1 v2.1 收口（§19 记账）：cmd_exec 的 Pre/Post 调用点走
        // `managed_only` 门参——生产由 dispatch 传 `managed_only_effective()`
        // （唯一读点），本测直传（不碰 HOME）。探针靶：站点把参换回字面
        // `false` ⇒ managed_only=true 腿红（Post 腿＝标记文件误现；Pre 腿＝误拒）。
        let dir = std::env::temp_dir().join(format!("nt_exec_param_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let mark = dir.join("fired.txt");
        let mk = |event: nt_neocode_rules::HookEvent, matcher: &str, body: String| {
            nt_neocode_rules::HookHandlerSpec {
                event,
                matcher: matcher.to_string(),
                if_rule: None,
                delivery: nt_neocode_rules::HookDelivery::Command(vec![
                    "/bin/sh".to_string(),
                    "-c".to_string(),
                    body,
                ]),
                timeout_ms: Some(5000),
                async_mode: nt_neocode_rules::AsyncMode::Sync,
            }
        };
        // 无副作用后端＝/usr/bin/true（忽略 argv；恒定 0）。json=true 免预设
        // 展示（不读 HOME 配置路径）。
        let run = |cfg: &nt_neocode_rules::NeocodeConfigFile, mo: bool| {
            cmd_exec(
                Some("p"), None, false, true, 5, "/usr/bin/true", None, None, cfg, None, false, mo,
            )
        };
        // Post 站：false ⇒ 发射；true ⇒ 跳过。
        let mut cfg = gate_cfg(&[], &[], &[]);
        cfg.hooks.push(mk(
            nt_neocode_rules::HookEvent::PostToolUse,
            "Exec",
            format!("printf fired > {}", mark.display()),
        ));
        let r = run(&cfg, false);
        assert!(r.is_ok(), "{r:?}");
        assert!(mark.is_file(), "Post 站须发射（managed_only=false）");
        let _ = std::fs::remove_file(&mark);
        let r = run(&cfg, true);
        assert!(r.is_ok(), "{r:?}");
        assert!(!mark.is_file(), "managed_only=true 须跳过 hook（门参须入站）");
        // Pre 站：false ⇒ hook deny 拒（spawn 前）；true ⇒ 跳过放行。
        let mut cfg_pre = gate_cfg(&[], &[], &[]);
        cfg_pre.hooks.push(mk(
            nt_neocode_rules::HookEvent::PreToolUse,
            "Exec",
            r#"printf '%s' '{"decision":"deny","reason":"param-gate"}'"#.to_string(),
        ));
        let err = run(&cfg_pre, false).unwrap_err();
        assert!(err.to_string().contains("param-gate"), "{err:?}");
        let r = run(&cfg_pre, true);
        assert!(r.is_ok(), "managed_only=true 跳过 Pre hook：{r:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(unix)]
    fn cmd_run_sites_honor_gate_param() {
        // ★ 同收口（run 侧）：Pre 门站（run_gate_check 调用点）＋两 Post 站
        // （非 capture／capture）全走 `managed_only` 门参。探针靶：任一站点
        // 换回字面 `false` ⇒ 对应 managed_only=true 腿红。
        let dir = std::env::temp_dir().join(format!("nt_run_param_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let mark = dir.join("fired.txt");
        let post_spec = |body: String| nt_neocode_rules::HookHandlerSpec {
            event: nt_neocode_rules::HookEvent::PostToolUse,
            matcher: "Run".to_string(),
            if_rule: None,
            delivery: nt_neocode_rules::HookDelivery::Command(vec![
                "/bin/sh".to_string(),
                "-c".to_string(),
                body,
            ]),
            timeout_ms: Some(5000),
            async_mode: nt_neocode_rules::AsyncMode::Sync,
        };
        let pre_spec = nt_neocode_rules::HookHandlerSpec {
            event: nt_neocode_rules::HookEvent::PreToolUse,
            matcher: "Run".to_string(),
            if_rule: None,
            delivery: nt_neocode_rules::HookDelivery::Command(vec![
                "/bin/echo".to_string(),
                r#"{"decision":"deny","reason":"run-param-gate"}"#.to_string(),
            ]),
            timeout_ms: Some(5000),
            async_mode: nt_neocode_rules::AsyncMode::Sync,
        };
        // run 调用夹：line=true 强制行式；bare=true 跳过预设展示（不读 HOME）；
        // text＝非 capture 站，json＝capture 站（output() 路）。
        let call = |cfg: &nt_neocode_rules::NeocodeConfigFile, fmt: &str, mo: bool| {
            cmd_run(
                "g",
                true,
                false,
                1,
                "/usr/bin/true",
                false,
                None,
                None,
                None,
                fmt,
                true,
                cfg,
                None,
                mo,
            )
        };
        // Pre 站：false ⇒ hook deny 拒（spawn 前）；true ⇒ 跳过放行。
        let mut cfg_pre = gate_cfg(&[], &[], &[]);
        cfg_pre.hooks.push(pre_spec);
        let err = call(&cfg_pre, "text", false).unwrap_err();
        assert!(err.to_string().contains("run-param-gate"), "{err:?}");
        assert!(call(&cfg_pre, "text", true).is_ok(), "true 须跳过 Pre 站");
        // Post 非 capture 站：两腿。
        let mut cfg = gate_cfg(&[], &[], &[]);
        cfg.hooks
            .push(post_spec(format!("printf fired > {}", mark.display())));
        assert!(call(&cfg, "text", false).is_ok());
        assert!(mark.is_file(), "非 capture 站须发射（managed_only=false）");
        let _ = std::fs::remove_file(&mark);
        assert!(call(&cfg, "text", true).is_ok());
        assert!(!mark.is_file(), "非 capture 站须吃门参（true 跳过）");
        // Post capture 站：两腿。
        assert!(call(&cfg, "json", false).is_ok());
        assert!(mark.is_file(), "capture 站须发射（managed_only=false）");
        let _ = std::fs::remove_file(&mark);
        assert!(call(&cfg, "json", true).is_ok());
        assert!(!mark.is_file(), "capture 站须吃门参（true 跳过）");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── P-OSC11：背景探测 I/O（查询＋COLORFGBG 回退＋认输） ──

    #[test]
    fn p_osc11_colorfgbg_fallback_table() {
        // 16 色尾段：暗 0–6/8，亮 7/9–15；余者认输。
        assert_eq!(osc11_dark_from_colorfgbg("15;0"), Some(true));
        assert_eq!(osc11_dark_from_colorfgbg("0;15"), Some(false));
        assert_eq!(osc11_dark_from_colorfgbg("15;8"), Some(true));
        assert_eq!(osc11_dark_from_colorfgbg("0;7"), Some(false));
        assert_eq!(osc11_dark_from_colorfgbg("0"), Some(true), "单段即背景段");
        assert_eq!(osc11_dark_from_colorfgbg("15"), Some(false));
        assert_eq!(osc11_dark_from_colorfgbg(""), None);
        assert_eq!(osc11_dark_from_colorfgbg("15;256"), None, "号段外不猜");
        assert_eq!(osc11_dark_from_colorfgbg("a;b"), None);
        assert_eq!(osc11_dark_from_colorfgbg("15;0;extra"), None, "三段形不对");
    }

    #[test]
    fn p_osc11_reply_body_extraction() {
        // BEL 与 ST 两路终结（调用方在不同读取路径下终结符不同，分开认）。
        assert_eq!(
            osc11_body_from_reply("\x1b]11;rgb:0000/0000/0000\x07"),
            Some("rgb:0000/0000/0000")
        );
        assert_eq!(
            osc11_body_from_reply("\x1b]11;rgb:ff/ff/ff\x1b\\"),
            Some("rgb:ff/ff/ff")
        );
        assert_eq!(osc11_body_from_reply("garbage"), None);
        assert_eq!(osc11_body_from_reply("]11;"), Some(""));
        // 解析→判定全链（纯部闭环，复用 rules；变异探针：断任一复用即红）。
        let body = osc11_body_from_reply("\x1b]11;rgb:1010/2020/3030\x07").expect("body");
        let (r, g, b) = parse_osc11_body(body).expect("parse");
        assert!(rgb_is_dark(r, g, b), "深色终端");
    }

    #[test]
    fn p_osc11_with_variant_covers_fallback_legs() {
        // 非 TTY 下 OSC 腿恒跳过（测试 harness stdout 非 TTY），回退腿全覆盖，
        // 全程不碰进程环境（并行安全；env 读取另由单测独占覆盖）。
        assert_eq!(
            query_osc11_background_src_with(0, Some("15;0")),
            (Some(true), "colorfgbg")
        );
        assert_eq!(
            query_osc11_background_src_with(0, Some("0;15")),
            (Some(false), "colorfgbg")
        );
        assert_eq!(query_osc11_background_src_with(0, None), (None, "fallback"));
        assert_eq!(
            query_osc11_background_src_with(0, Some("nope")),
            (None, "fallback")
        );
    }

    #[test]
    fn p_osc11_no_tty_returns_none_without_blocking() {
        // 超时回退路径：cargo test 下 stdin 非 TTY ⇒ 不发查询直回退。
        // 本文件内唯一碰 COLORFGBG 进程变量的单测（串行独占，无自 race）。
        let saved = std::env::var_os("COLORFGBG");
        std::env::remove_var("COLORFGBG");
        let t0 = std::time::Instant::now();
        let got = query_osc11_background(0);
        let (v, src) = query_osc11_background_src(0);
        let dt = t0.elapsed();
        if let Some(val) = saved {
            std::env::set_var("COLORFGBG", val);
        }
        assert_eq!(got, None, "无 TTY＋无 COLORFGBG ⇒ 认输");
        assert_eq!((v, src), (None, "fallback"));
        assert!(dt.as_millis() < 1000, "回退路径不得阻塞 {dt:?}");
    }

    // ── P-PICKER：env 探针组装（搬运层，不二次猜） ──

    #[test]
    fn p_picker_parts_match_rules_table() {
        // dumb ⇒ 不 query；复用器三路 ⇒ mux 置位不再 query；
        // 唯 xterm-kitty 敢 env 直断；余者 query（判据在 rules，本层只搬运）。
        let (caps, q) = term_caps_from_parts("dumb", false);
        assert_eq!((caps, q), (TermCaps::fallback(), false));
        for (term, tmux) in [
            ("xterm-256color", true),
            ("screen-256color", false),
            ("tmux-256color", false),
        ] {
            let (caps, q) = term_caps_from_parts(term, tmux);
            assert!(caps.multiplexer && !q, "{term}");
            assert_eq!(
                select_backend(&caps),
                nt_neocode_rules::GraphicsBackend::TextFallback
            );
        }
        let (caps, q) = term_caps_from_parts("xterm-kitty", false);
        assert!(caps.kitty_ok && !q);
        let (caps, q) = term_caps_from_parts("xterm-256color", false);
        assert!(!caps.kitty_ok && !caps.sixel_ok && q);
    }

    #[test]
    fn p_picker_tmux_empty_is_absent() {
        // ★ 空 TMUX 即未置（变异探针：is_some_and→is_some 即红）。
        use std::ffi::OsStr;
        assert!(tmux_present(Some(OsStr::new("/tmp/tmux-1"))));
        assert!(!tmux_present(Some(OsStr::new(""))), "空串不算证据");
        assert!(!tmux_present(None));
    }

    #[test]
    fn test_migrate_existing_skip_idempotent() {
        // 同一源文件重导入，第二次 existing 非空 ⇒ 跳过已存在（UUIDv5 审计）。
        let ref1 = ForeignRef {
            agent: AgentKind::Codex,
            source_id: "session-abc".to_string(),
            cwd: None,
            title: None,
        };
        let ref2 = ForeignRef {
            agent: AgentKind::Codex,
            source_id: "session-def".to_string(),
            cwd: None,
            title: None,
        };

        // 第一次：existing 为空，两个都应导入
        let plan1 = plan_batch(&[ref1.clone(), ref2.clone()], &HashSet::new());
        assert_eq!(plan1.import_count(), 2);
        assert_eq!(plan1.skipped, 0);

        // 收集第一次的 target_id 到 existing 集合
        let existing: std::collections::HashSet<Uuid> = plan1
            .items
            .iter()
            .map(|r| target_conversation_id(r.agent, &r.source_id))
            .collect();

        // 第二次：existing 非空，两个都应跳过
        let plan2 = plan_batch(&[ref1, ref2], &existing);
        assert_eq!(plan2.import_count(), 0);
        assert_eq!(plan2.skipped, 2);
    }

    /// C-2：park 旗透传到 ntcode argv（Bare 形态）。
    #[test]
    fn run_argv_passes_park_flags() {
        let (argv, _) = run_argv(
            BackendShape::Bare,
            "g",
            false,
            false,
            3,
            Some("/tmp/park.json"),
            Some("/tmp/resume.json"),
        );
        assert_eq!(
            argv,
            vec![
                "g",
                "--max-rounds",
                "3",
                "--park-file",
                "/tmp/park.json",
                "--resume-park",
                "/tmp/resume.json",
            ]
        );
    }

    /// C-2：续跑快照存在性校验。
    #[test]
    fn validate_resume_park_exists_ok_and_missing_err() {
        let tmp = std::env::temp_dir().join(format!("nt_park_valid_{}.json", std::process::id()));
        std::fs::write(&tmp, "{}").expect("seed fixture");
        assert!(validate_resume_park(Some(tmp.to_str().unwrap())).is_ok());
        assert!(validate_resume_park(Some("/no/such/park-file.json")).is_err());
        assert!(validate_resume_park(None).is_ok());
        let _ = std::fs::remove_file(&tmp);
    }

    /// C-2：park 旗仅 ntcode 后端支持。
    #[test]
    fn validate_park_backend_bare_only() {
        assert!(validate_park_backend(BackendShape::Bare, Some("/tmp/p.json"), None).is_ok());
        assert!(validate_park_backend(BackendShape::Bare, None, Some("/tmp/r.json")).is_ok());
        assert!(validate_park_backend(BackendShape::NeotrixRun, Some("/tmp/p.json"), None).is_err());
        assert!(validate_park_backend(BackendShape::NeotrixRun, None, None).is_ok());
    }

    // ── T6：trace 视图（P4 靶）────────────────────────────────────────

    #[cfg(test)]
    fn t6_fixture_events() -> Vec<WireEvent> {
        vec![
            WireEvent::UserMessage {
                content: "跑测试".into(),
                timestamp: 100,
                attachments: None,
            },
            WireEvent::ToolCall {
                name: "shell".into(),
                args: "cargo test".into(),
                result: "exit 101".into(),
                duration_ms: 0,
                success: false,
            },
            WireEvent::AgentMessage {
                content: "失败了".into(),
                timestamp: 110,
            },
        ]
    }

    #[test]
    fn t6_trace_report_timeline_and_failure_footer() {
        let events = t6_fixture_events();
        let rows = events_to_rows(&events);
        let text = trace_report("s1", &events, &rows, None, None, false, None).unwrap();
        assert!(text.contains("── 轮 0（3 行）"), "时间线块头: {text}");
        assert!(text.contains('✗'), "失败标记: {text}");
        assert!(text.contains("失败点 1 处：行 1"), "失败点页脚（P4 靶）: {text}");
        assert!(text.contains("$ cargo test"), "工具 detail: {text}");
    }

    #[test]
    fn t6_trace_report_query_marks_and_counts() {
        let events = t6_fixture_events();
        let rows = events_to_rows(&events);
        let text = trace_report("s1", &events, &rows, Some("err:"), None, false, None).unwrap();
        assert!(text.contains('»'), "命中行就地标记: {text}");
        assert!(text.contains("命中 1/3 行"), "命中计数: {text}");
        let text2 =
            trace_report("s1", &events, &rows, Some("kind:tool turn:0"), None, false, None).unwrap();
        assert!(text2.contains("命中 1/3 行"), "谓词叠加: {text2}");
    }

    #[test]
    fn t6_trace_report_usage_errors() {
        let events = t6_fixture_events();
        let rows = events_to_rows(&events);
        assert!(
            trace_report("s1", &events, &rows, Some("裸词"), None, false, None).is_err(),
            "裸词 ⇒ 用法错（UnknownPrefix，不猜含义）"
        );
        assert!(
            trace_report("s1", &events, &rows, None, Some("bogus"), false, None).is_err(),
            "非法排序档 ⇒ 用法错"
        );
    }

    #[test]
    fn t6_trace_report_hotspots_and_wallclock() {
        let events = t6_fixture_events();
        let rows = events_to_rows(&events);
        let text = trace_report("s1", &events, &rows, None, Some("count"), false, None).unwrap();
        assert!(text.contains("热点（"), "{text}");
        assert!(text.contains("[tool] shell"), "{text}");
        // 墙钟投影：第二块与首块间隔＝时戳差（400-110=290s）。
        let mut events2 = t6_fixture_events();
        events2.push(WireEvent::UserMessage {
            content: "again".into(),
            timestamp: 400,
            attachments: None,
        });
        let rows2 = events_to_rows(&events2);
        let w = trace_report("s1", &events2, &rows2, None, None, true, None).unwrap();
        assert!(w.contains("距上 290000ms"), "墙钟间隔: {w}");
    }

    #[test]
    fn t6_trace_empty_session_vs_missing() {
        // 「存在但无事件」与「文件不存在」是两种处境（不混）。
        let events: Vec<WireEvent> = Vec::new();
        let rows = events_to_rows(&events);
        let text = trace_report("s1", &events, &rows, None, None, false, None).unwrap();
        assert!(text.contains("存在但 replay 无事件"), "{text}");

        let dir = std::env::temp_dir().join(format!("neocode_t6_miss_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let err = cmd_trace(Some("nope"), None, None, false, None, &dir).unwrap_err();
        assert!(err.to_string().contains("无此会话"), "{err:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn t6_trace_id_gate_and_sessions_report() {
        assert!(trace_id_ok("neotrix-session"));
        assert!(trace_id_ok("s-1750000000000"));
        assert!(!trace_id_ok("../etc/passwd"));
        assert!(!trace_id_ok("a/b"));
        assert!(!trace_id_ok(""));
        assert!(!trace_id_ok("会话"));
        let dir = std::env::temp_dir().join(format!("neocode_t6_list_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let text = sessions_report(&dir);
        assert!(text.contains("无会话"), "{text}");
        assert!(text.contains(&dir.display().to_string()), "含目录路径: {text}");
        // 经 `record()` 落一个真会话文件 ⇒ 列表出现 id；视图可读。
        let mut s = WireSession {
            session_id: "s1".into(),
            events: Vec::new(),
            path: dir.join("s1.jsonl"),
        };
        s.record(WireEvent::UserMessage {
            content: "hi".into(),
            timestamp: 1,
            attachments: None,
        });
        let text2 = sessions_report(&dir);
        assert!(text2.contains("s1"), "{text2}");
        assert!(cmd_trace(Some("s1"), None, None, false, None, &dir).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
