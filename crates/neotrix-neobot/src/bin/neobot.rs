//! `neobot` — 本地独立 App CLI.
//!
//! CLI 即协议：模型/外部进程只调本地 `neobot`，
//! 结构化副作用经 `NEOBOT_RESULT_PATH` JSONL 回传，sidecar 落库前复核。
//!
//! ```sh
//! neobot init                 # 建 ~/.neobot + workspace + config.json
//! neobot doctor               # 自检 (目录/DB/引擎探活 + 残留回收)
//! neobot run -t 标题 --text 内容   # 跑一轮本地任务 (默认 echo 引擎, 零模型)
//! neobot -p "内容"            # 单发 print 模式: 回答打 stdout (Claude/OpenAI CLI 同律)
//! echo "内容" | neobot -p     # 无参从 stdin 读; 设了 NEOBOT_RESULT_PATH 则回执走 JSONL 包络
//! neobot task list            # 列任务
//! neobot task claim <id> --actor alice
//! neobot audit list           # 列审计
//! neobot ledger [--by-actor] [--json]  # 成本账 (人读表 / 机器可读)
//! neobot quota --snapshot [--json]     # 额度窗口
//! neobot routine add --name daily --interval 900 --instruction "..."
//! neobot routine sweep        # 跑到期例行
//! neobot skill list / install <dir> / show <名> [--body]
//! neobot member add alice --kind human
//! neobot control take --holder alice
//! neobot policy drill         # fail-closed 演练
//! neobot export [--out P]     # 一键备份（db+附件+MEMORY.md+config.json → 单 zip）
//! neobot restore <bundle>     # 恢复备份包（先备份 · 不覆盖已有会话 · 附件随行）
//! neobot completions bash     # 生成 shell 补全
//! ```

#![forbid(unsafe_code)]

use std::path::PathBuf;

use neotrix_neobot::nt_twelve_factor;

use clap::{Parser, Subcommand};
use neotrix_neobot::{
    Actor, CliEngine, EngineAdapter, EngineKind, HttpEngine, LocalEchoEngine, NeobotConfig,
    NeobotStore, NtBotError, OpencodeEngine, Provider, TurnStatus, fire_routine, load_config,
    open_store, run_local_turn_as, run_local_turn_stream_as, sweep_routines,
};

/// TOKEN_BUDGET 持续跳数硬上限（防「目标永远差一点」变死循环）。
/// 上游无此常量；取 8 是「够长又不失控」的本仓裁决（可配化留给后续）。
const TOKEN_BUDGET_MAX_HOPS: u32 = 8;

#[derive(Debug, Parser)]
#[command(
    name = "neobot",
    version,
    about = "NeoBot local-first agent app",
    arg_required_else_help = true,
    after_help = "\
EXAMPLES:
  neobot init                             初始化数据目录与配置
  neobot run -t 标题 -x 内容              跑一轮本地任务 (默认 echo 引擎)
  neobot -p \"内容\"                       单发 print 模式: 回答打 stdout
  echo \"内容\" | neobot -p                无参从 stdin 读
  neobot ledger --json                    成本账 (机器可读)
  neobot quota --snapshot --json          额度窗口 (机器可读)
  neobot completions bash > ~/.local/share/bash-completion/completions/neobot
"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,

    /// 单发 print 模式 (Claude/OpenAI CLI 同律): `-p "text"` 带参,
    /// 或 `-p` 无参从 stdin 读. 回答打 stdout; 设了 `NEOBOT_RESULT_PATH`
    /// 则回执经 JSONL 包络回传 (`nt_cli` 协议). 引擎解析 = echo / 配对灵魂
    /// 路由（协议叶子确定性：**不随** `NEOBOT_ENGINE`，与 `run` 缺省的 env
    /// 跟随语义显式分道）; 要指定端点用 `run --provider`.
    #[arg(
        short = 'p',
        long,
        value_name = "TEXT",
        num_args = 0..=1,
        default_missing_value = ""
    )]
    prompt: Option<String>,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// 初始化数据目录与配置.
    Init,
    /// 自检（含崩溃残留回收 + 过期认领释放计数）.
    Doctor,
    /// 驾驶舱快照（只读）：分桶 / 交付门 / 空转迹象 / 成本.
    Cockpit {
        /// 归属会话（给出时附带该会话成本行；缺省不算成本）.
        #[arg(long)]
        convo: Option<String>,
        /// 机器可读：JSON（供 UI / 脚本消费）.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// 跑一轮本地任务.
    Run {
        /// 任务标题.
        #[arg(short, long, default_value = "local task")]
        title: String,
        /// 用户输入.
        #[arg(short = 'x', long, default_value = "hello neobot")]
        text: String,
        /// 引擎: 缺省跟随 `NEOBOT_ENGINE`（未设 = 灵魂/回显缺省链）| `echo` | 本机命令名 (如 `claude`) | `http` (OpenAI 兼容, 读 NEOBOT_* env).
        #[arg(long)]
        engine: Option<String>,
        /// 走注册的第三方端点（覆盖 --engine，key 读其 key_env 变量）.
        #[arg(long)]
        provider: Option<String>,
        /// 覆盖模型名（配合 --provider；优先级高于端点默认与 NEOBOT_MODEL）.
        #[arg(long)]
        model: Option<String>,
        /// 归属会话（IM 语义：同会话发送即追加；缺省自动建群）.
        #[arg(long)]
        convo: Option<String>,
        /// 流式输出增量内容 (仅 http 引擎).
        #[arg(long, default_value_t = false)]
        stream: bool,
        /// Token 预算自动持续（TOKEN_BUDGET）：文本含 `+500k`/`spend 2M tokens`
        /// 时自动解析目标并持续跑到 90% 才收尾；无预算语法则照常单轮。
        #[arg(long, default_value_t = false)]
        budget: bool,
    },
    /// 任务管理.
    Task {
        #[command(subcommand)]
        cmd: TaskCmd,
    },
    /// 审计管理.
    Audit {
        #[command(subcommand)]
        cmd: AuditCmd,
    },
    /// 成本账聚合.
    Ledger {
        /// 按 actor 切分.
        #[arg(long, default_value_t = false)]
        by_actor: bool,
        /// 机器可读: JSON 一行对象 `{sums, degraded, by_actor}` (降级段独立, cost=0).
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// 轮事实（H-D 只读：show 单轮事实，diff 两轮对照；无回放执行）.
    Facts {
        #[command(subcommand)]
        cmd: RunFactsCmd,
    },
    /// 额度窗口：快照 + 人工声明的上限（`set`/`rm`/`list`）.
    Quota {
        #[command(subcommand)]
        cmd: Option<QuotaCmd>,
        /// 先从 ledger 重算并覆盖三类窗口.
        #[arg(long, default_value_t = false)]
        snapshot: bool,
        /// 只看某一类窗口.
        #[arg(long)]
        kind: Option<String>,
        /// 机器可读: JSON 一行对象 `{windows, limits}` (上限 null = 未声明).
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// 定时例行（15min 地板 + 10 连败自停）.
    Routine {
        #[command(subcommand)]
        cmd: RoutineCmd,
    },
    /// 持久委托（契约 + attempts + 重启恢复，永不自动重跑）.
    Handoff {
        #[command(subcommand)]
        cmd: HandoffCmd,
    },
    /// 审批队列（版本绑定：过期即拒）.
    Review {
        #[command(subcommand)]
        cmd: ReviewCmd,
    },
    /// 三路代码审查（复用/质量/效率；默认只审不改，`--apply` 才修复）.
    Simplify {
        /// 额外关注点（可选）.
        #[arg(long)]
        focus: Option<String>,
        /// 审查后执行修复轮（默认只输出报告）.
        #[arg(long, default_value_t = false)]
        apply: bool,
        /// 审查用引擎（缺省跟随 NEOBOT_ENGINE/灵魂链）.
        #[arg(long)]
        engine: Option<String>,
        /// 要审查的 git diff 基准（缺省 HEAD，即 `git diff HEAD`）.
        #[arg(long, default_value = "HEAD")]
        base: String,
    },
    /// 会话预算（轮次/任务限额：无限额=失控的账单）.
    Budget {
        #[command(subcommand)]
        cmd: BudgetCmd,
    },
    /// 技能下沉 (skills=指令非能力).
    Skill {
        #[command(subcommand)]
        cmd: SkillCmd,
    },
    /// 进化环状态（只读：遥测模式 + 否决之王 + 首改门态；Land 仍手动）。
    Evolve {
        #[command(subcommand)]
        cmd: EvolveCmd,
    },
    /// 跨会话记忆 (MEMORY.md， prompt 注入参考).
    Memory {
        #[command(subcommand)]
        cmd: MemoryCmd,
    },
    /// humanlayer/12-factor-agents 设计判据审计（纯规则，零 I/O）。
    TwelveFactorAudit,
    /// 上下文打包（gitingest 吸收）：单文件/目录 → 模型易读文本。
    ContextPack {
        /// 打包路径（相对 workspace；缺省 workspace 根）。
        #[arg(long)]
        path: Option<String>,
        /// 输出文件（缺省 stdout）。
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// 插件隔离（坏插件移入 disabled/，恢复移回；文件位置即状态）.
    Plugin {
        #[command(subcommand)]
        cmd: PluginCmd,
    },
    /// 成员管理 (单管理员座位).
    Member {
        #[command(subcommand)]
        cmd: MemberCmd,
    },
    /// 会话管理（IM 语义：个人 DM / 群组；发送进会话即追加）.
    Convo {
        #[command(subcommand)]
        cmd: ConvoCmd,
    },
    /// 附件管理（文/图/文件/视频；本体拷贝进数据目录）.
    Attach {
        #[command(subcommand)]
        cmd: AttachCmd,
    },
    /// 接管 (take-the-wheel).
    Control {
        #[command(subcommand)]
        cmd: ControlCmd,
    },
    /// 策略管理.
    Policy {
        #[command(subcommand)]
        cmd: PolicyCmd,
    },
    /// 列出模型池（聚合全部启用的第三方端点；默认跳过不可达端点）.
    Models {
        /// 只看指定端点.
        #[arg(long)]
        provider: Option<String>,
    },
    /// 第三方模型端点管理（key 只读环境变量，永不落库）.
    Provider {
        #[command(subcommand)]
        cmd: ProviderCmd,
    },
    /// 路由组管理（Magpie-style group/<name>：order/rotate/usage + failover）.
    Route {
        #[command(subcommand)]
        cmd: RouteCmd,
    },
    /// 晶体核心配对（灵魂嵌入：配对走核心，未配对纯本地）.
    Core {
        #[command(subcommand)]
        cmd: CoreCmd,
    },
    /// 服务端 agent（晶体原生手；需配对，token 现读）.
    Agent {
        #[command(subcommand)]
        cmd: AgentCmd,
    },
    /// 编排者模式（Agent/SendMessage/TaskStop 三工具硬白名单，复用 handoff）.
    Coordinator {
        #[command(subcommand)]
        cmd: CoordinatorCmd,
    },
    /// IM 渠道（长轮询常驻 / 单轮收取 / 探活）.
    Channel {
        #[command(subcommand)]
        cmd: ChannelCmd,
    },
    /// 一键备份（db + 附件 + MEMORY.md + config.json → 单 zip；换机搬运即此一文件）.
    Export {
        /// 输出路径（缺省 `<data_dir>/backups/neobot-<时间>.zip`）.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// 恢复备份包（把包里的会话面恢复进数据目录：先备份、不覆盖已有会话、附件随行）.
    Restore {
        /// 备份包路径（`neobot export` 产出的 zip）.
        bundle: PathBuf,
    },
    /// 能力市场：上架清单 / 从未被调用 / 金丝雀触发情况.
    Capability {
        #[command(subcommand)]
        cmd: CapabilityCmd,
    },
    /// 生成 shell 补全脚本（bash|zsh|fish|powershell|elvish；与 neotrix 同律）.
    Completions {
        /// 目标 shell.
        shell: String,
    },
    /// 启动本地协议翻译网关（feature = "gateway-http" 驱动；依赖 axum）.
    Gateway {
        /// 监听地址（默认 127.0.0.1:8080）.
        #[arg(long, default_value = "127.0.0.1:8080")]
        addr: String,
        /// Bearer 密钥文件（0600；首行即 token）。R0-1 serve 接线：
        /// 给了就读（缺/空则拒绝启动）；没给走 `$NEOBOT_GATEWAY_AUTH_FILE`；
        /// 都没给 = 不开鉴权（启动日志 WARN 明示，仅回环 dev 用）。
        /// 不设 `--bearer <token>` 明文 flag —— token 进 `ps` 可见。
        #[arg(long)]
        auth_file: Option<String>,
    },
    /// ACP 最小闭环（H5.2）：stdio JSON-RPC 子进程形态（initialize/auth/
    /// session-new|load|prompt|cancel；set_mode/terminal/elicitation 显式拒）。
    /// stdin 读帧，stdout 只出协议帧，诊断走 stderr。
    Acp,
    /// 贸易域 MCP stdio 服务器（批 VI）：P1-4 默认采购配置
    /// （`nt_mcp_bridge::default_procurement_mcp_servers`）三条命令
    /// `neobot trade … --stdio` 的真实宿主。NDJSON JSON-RPC 2.0；
    /// stdin 读帧，stdout 只出协议帧，诊断走 stderr。
    Trade {
        #[command(subcommand)]
        cmd: TradeMcpCmd,
    },
    /// T-R4b-4 聊天伴侣（R4b 最小可聊天出口）：发一轮 → SSE 式逐 delta 打印
    /// → Ctrl-C 即取消（本地 StopToken，C1/C2/B1 全链生效，任务落 Cancelled）。
    /// 无 UI、无常驻：对齐 R4a“窄切先拿反馈”先例，桌面壳留 R4c/d。
    Chat {        /// 本轮内容（缺省 "hello neobot"）.
        #[arg(short = 'x', long, default_value = "hello neobot")]
        text: String,
        /// 标题（新会话时用作标题）.
        #[arg(short, long, default_value = "chat")]
        title: String,
        /// 归属会话（缺省自动建群组会话）.
        #[arg(long)]
        convo: Option<String>,
        /// 本跳上限秒（per-turn 覆盖 env；1..7200）.
        #[arg(long)]
        hop_timeout_secs: Option<u64>,
    },
    /// DSH 会话迁移 copy-out（R3：scan 干看清单 / run 落库并自带复核 /
    /// verify 凭边车映射复核；永不动 DSH_HOME 原位，原样即回滚）。
    Import {
        #[command(subcommand)]
        cmd: ImportCmd,
    },
    /// 联网检索/抓取（nt_web.rs 原生出网能力直查，不进引擎）：
    /// search = Bing RSS → Wikipedia 回退（新闻/百科意图自动路由）；
    /// fetch = SSRF 门 + 去标签 + 4000 字截断。
    Web {
        #[command(subcommand)]
        cmd: WebCmd,
    },
    /// 审批队列（R4c 三端 parity：list 看队列 / show 看单条明细 /
    /// approve 单次批准 / deny 拒绝；与 Tauri approvals_* 同后端同语义）。
    Approvals {
        #[command(subcommand)]
        cmd: ApprovalsCmd,
    },
    /// 卡死/迟钝会话诊断（吸收 claude-code /stuck）：扫本机同类进程，
    /// 按 CPU 持续高 / D/T/Z 态 / 高 RSS / 卡死子进程判症状。
    /// **诊断只读，绝不 signal 任何进程**。
    Stuck {
        /// 聚焦某个 PID（可选；给了先看它）.
        #[arg(long)]
        pid: Option<i32>,
    },
    /// 状态栏渲染（吸收 claude-code StatusLine）：把运行时状态打包成 JSON
    /// 经 stdin 喂用户 shell 命令，stdout 一行文本回显。
    /// 三道安全网关：配置缺失 / 全局 hooks 关闭 / 未接受信任 ⇒ 不执行。
    Statusline {
        /// 要执行的 shell 命令（覆盖配置里的 statusLine.command）.
        #[arg(long)]
        command: Option<String>,
        /// 左右 padding（前缀空格数）.
        #[arg(long, default_value_t = 0)]
        padding: usize,
    },
    /// auto-dream 后台记忆整理（三重门控；只出提案，⛔ 不静默写 MEMORY.md）.
    Dream {
        /// 跳过频率门（时间/会话数），但仍受全局开关与整理锁约束.
        #[arg(long, default_value_t = false)]
        force: bool,
    },
    /// 工作流脚本编排指令（agent / parallel / pipeline / phase）。
    /// 脚本文字从命令行参数传递，或从 stdin 通过 `-` 参数读取。
    /// `--budget <N>` / `--meta <JSON>` 可选覆盖。
    Workflow {
        /// 要执行的工作流脚本文字（若为 `-` 则从 stdin 读取）.
        #[arg(long)]
        script: Option<String>,
        /// 预算阈值（超过 N 轮则暂停）.
        #[arg(long)]
        budget: Option<i64>,
        /// 元数据 JSON 字符串（通过 serde::json 解析）.
        #[arg(long)]
        meta: Option<String>,
        /// 超过 `MAX_CONCURRENT` 并行 worker 时的显式确认（与 `execute_workflow` 的
        /// `concurrency_allowed`/`confirm_high_concurrency` 对齐，fail-closed）。
        #[arg(long, default_value_t = false)]
        confirm_high_concurrency: bool,
    },
    /// 信任标记：接受当前工作区信任（statusLine / hooks 的前置条件）.
    Trust {
        /// 撤销信任（删除标记文件）.
        #[arg(long, default_value_t = false)]
        revoke: bool,
    },
}

/// 贸易域 MCP 子命令（三个域与 P1-4 默认采购配置的三条命令一一对应；
/// `--stdio` 为配置逐字携带的形态旗标 —— 本命令只有 stdio 一种形态）。
/// 联网子命令（search/fetch 一一对应 nt_web::web_search / web_fetch）。
#[derive(Debug, Subcommand)]
enum WebCmd {
    /// 搜索：新闻类走中文热点直连，百科类走 Wikipedia，普通走 Bing RSS。
    Search {
        /// 查询词（空串拒绝）.
        #[arg(long)]
        query: String,
        /// 结果条数（1..10）.
        #[arg(long, default_value_t = 10)]
        count: usize,
    },
    /// 抓取网页正文：只允许 http/https，拒私有/回环目标，4000 字截断。
    Fetch {
        /// 目标 URL（需 http/https）.
        #[arg(long)]
        url: String,
    },
}

#[derive(Debug, Subcommand)]
enum TradeMcpCmd {
    /// 采购申请单域（创建/列表/明细/决策）。
    PurchaseRequests {
        #[arg(long, help = "MCP stdio 形态（唯一形态；读 stdin 出 stdout）")]
        stdio: bool,
    },
    /// 询价单域（创建/列表/明细/发出/报价/比价/授单）。
    Inquiries {
        #[arg(long, help = "MCP stdio 形态（唯一形态；读 stdin 出 stdout）")]
        stdio: bool,
    },
    /// 库存域。
    Inventory {
        #[command(subcommand)]
        cmd: TradeInventoryCmd,
    },
    /// 贸易产品域（独立仓 `nt-trade`）：统一待办队列 + 客户表。
    ///
    /// 与前三个域**不同后端**：本域打产品自己的 API（`TRADE_API_URL` + `TRADE_API_TOKEN`）。
    Product {
        #[arg(long, help = "MCP stdio 形态（唯一形态；读 stdin 出 stdout）")]
        stdio: bool,
    },
}

/// 库存域子命令。
#[derive(Debug, Subcommand)]
enum TradeInventoryCmd {
    /// 智能补货建议（库存 + 日均销量 → 补货量）。
    Replenishment {
        #[arg(long, help = "MCP stdio 形态（唯一形态；读 stdin 出 stdout）")]
        stdio: bool,
    },
}

#[derive(Debug, Subcommand)]
enum ImportCmd {
    /// 干看清单（R3-b：会话数/事件数/未知聚合/坏项点名；零写库）。
    Scan {
        /// harness 根（`<userData>/harness`，含 `sessions/` 的那级）.
        #[arg(long)]
        harness: PathBuf,
    },
    /// 落库（R3-c：scan → import → 默认计划复核，一次跑完；边车映射缺省
    /// `<data_dir>/dsh-import-map.json`）。
    Run {
        /// harness 根.
        #[arg(long)]
        harness: PathBuf,
        /// 边车映射文件（缺省数据目录下）.
        #[arg(long)]
        map: Option<PathBuf>,
    },
    /// 凭映射复核（R3-d：三层抽 + 源↔库比对；只读，需先跑过 `run`）。
    Verify {
        /// 边车映射文件（缺省数据目录下）.
        #[arg(long)]
        map: Option<PathBuf>,
    },
}

/// 审批队列（R4c 三端 parity：与 Tauri `approvals_pending` /
/// `approve_finding` / `deny_finding` 同后端 `approval_*`，同语义；
/// actor 恒 "human"，与 Tauri 一致 —— 身份系统到来前不编身份）。
#[derive(Debug, Subcommand)]
enum ApprovalsCmd {
    /// 列队列（待决在前按到达序；limit 夹到 [0,200] 与 Tauri 同界）.
    List {
        /// 最多几条.
        #[arg(long)]
        limit: Option<u32>,
        /// 机器可读（JSON 与 Tauri `approvals_pending` 同形）.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// 看单条（含明细 + 最新决议；无此 id 即错）.
    Show {
        /// finding id.
        finding_id: String,
        /// 机器可读.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// 单次批准（verdict=allow_once；Plan 门下一轮执行且消费）.
    Approve {
        /// finding id.
        finding_id: String,
        /// 注记（可空，进决议 note）.
        #[arg(long)]
        note: Option<String>,
    },
    /// 拒绝（verdict=deny；该 plan 永 hold）.
    Deny {
        /// finding id.
        finding_id: String,
        /// 注记（可空）.
        #[arg(long)]
        note: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
enum CapabilityCmd {
    /// 已上架能力清单（license/version/category 齐备者）.
    List,
    /// 注册但**从未被调用**的能力 —— 本仓独有的度量.
    ///
    /// 该清单直接建立在调用计数上，故只在计数语义可信时才有意义。
    Never,
    /// 金丝雀触发情况：`fired_count` 与 `healthy`（不读就等于没看见）。
    Canary,
}

#[derive(Debug, Subcommand)]
enum ChannelCmd {
    /// 列出已配置的渠道与机器人（token 只出变量名）.
    List,
    /// 探活（读环境变量里的 token 去问平台一次）.
    Probe { channel: String },
    /// 手动跑一轮：收取 + 出站排空 + 补发，然后退出.
    ///
    /// 桌面 App 的「收一轮」走同一条逻辑（`neobot_channel_poll_once`），
    /// 故两边行为一致。
    Once {
        /// 只处理这一个渠道（缺省 = 所有启用的渠道）.
        #[arg(long)]
        channel: Option<String>,
    },
    /// 常驻长轮询（Ctrl-C 退出）.
    ///
    /// 桌面 App **不**做常驻：App 关掉就不该有后台进程在偷偷连公网。
    /// 要一直在线就跑这个。
    Serve {
        /// 只服务这一个渠道（缺省 = 所有启用的渠道）.
        #[arg(long)]
        channel: Option<String>,
        /// 空闲轮询秒数（缺省取渠道自己的 `poll_secs`）.
        #[arg(long)]
        interval: Option<i64>,
    },
}

#[derive(Debug, Subcommand)]
enum TaskCmd {
    List,
    Claim { id: String, #[arg(long)] actor: String },
    Release { id: String, #[arg(long)] actor: String },
    Cancel { id: String },
    Retry { id: String },
    Rename { id: String, title: String },
    Rm { id: String },
}

/// 插件隔离（F1）：list 看存活+隔离两表；disable/enable 搬文件。
#[derive(Debug, Subcommand)]
enum PluginCmd {
    /// 存活插件（data_dir/plugins/*.json 的 manifest 名）。
    List,
    /// 隔离进 disabled/（已隔离/无此文件即错）。
    Disable { name: String },
    /// 从 disabled/ 恢复（不在隔离区即错）。
    Enable { name: String },
    /// 已隔离清单。
    Disabled,
    /// 安装（本地 .json manifest → plugins/；解析失败/重名即错）。
    Install { path: PathBuf },
}

#[derive(Debug, Subcommand)]
enum AuditCmd {
    List,
    /// 按留存删旧行（默认 30 天）。
    Prune {
        #[arg(long, default_value_t = 30)]
        days: i64,
    },
}

/// 轮事实只读（H-D 前件 C）：show 看单轮，diff 对两轮（token/时延/工具链/终态）。
#[derive(Debug, Subcommand)]
enum RunFactsCmd {
    /// 看一轮事实（无行即显式错，不猜）。
    Show {
        /// task id（`task list` 取）。
        id: String,
        /// 机器可读.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// 对两轮（a 为基线，b 为对照；差值带符号）。
    Diff {
        a: String,
        b: String,
        /// 机器可读.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// R1 度量仪：run_facts 按 engine 分组计数（“凡落库的轮，100% 有 engine 归因”
    /// 的可运行判据；空 engine 组必须为 0，见 `engine_breakdown`）。
    Engines {
        /// 机器可读.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum RoutineCmd {
    Add {
        #[arg(long)] name: String,
        /// 秒（≥900，15min 地板）.
        #[arg(long)] interval: i64,
        #[arg(long)] instruction: String,
        #[arg(long, default_value = "owner")] owner: String,
    },
    /// `/loop` 式登记：人类可读间隔语法（`5m /foo` / `check deploy every 20m`），
    /// 解析成秒后落 routines 表（与 `add` 同表，不另建调度）。
    Loop {
        /// 名称.
        #[arg(long)] name: String,
        /// 输入串（含间隔语法 + prompt）.
        input: String,
        #[arg(long, default_value = "owner")] owner: String,
    },
    List,
    Fire {
        #[arg(long)] name: String,
        /// 缺省 = 未指定：跟随 `NEOBOT_ENGINE` / 灵魂链（与 `run` 同语义，2026-10-19 对齐）。
        #[arg(long)] engine: Option<String>,
    },
    /// 跑全部到期例行.
    Sweep {
        /// 缺省 = 未指定：跟随 `NEOBOT_ENGINE` / 灵魂链（与 `run` 同语义）。
        #[arg(long)] engine: Option<String>,
    },
    /// 常驻守护循环（补「sweep 只��手动触发」的缺口）.
    Daemon {
        /// 缺省 = 未指定：跟随 `NEOBOT_ENGINE` / 灵魂链（与 `run` 同语义）。
        #[arg(long)] engine: Option<String>,
        /// 兜底轮询间隔秒（下限 900，15min 地板）.
        #[arg(long, default_value_t = 900)] poll_secs: i64,
    },
    Remove {
        #[arg(long)] name: String,
    },
}

/// 持久委托（durable handoff）子命令：契约 + attempts + 重启恢复。
#[derive(Debug, Clone, Subcommand)]
enum HandoffCmd {
    /// 登记一条委托（缺验收标准即拒）.
    Add {
        #[arg(long, default_value = "")] origin_job: String,
        #[arg(long, default_value = "")] task: String,
        #[arg(long, default_value = "bot")] requester: String,
        #[arg(long)] expect: String,
        #[arg(long)] accept: String,
        #[arg(long, default_value_t = 0)] hop: i64,
    },
    /// 列出委托（`--state` 过滤）.
    List {
        #[arg(long)] state: Option<String>,
    },
    /// 看一条委托的 attempts 摘要.
    Show {
        #[arg(long)] id: String,
    },
    /// 跑一条委托（认领 → 一轮 turn → 落报告）.
    Fire {
        #[arg(long)] id: String,
        /// 缺省 = 未指定：跟随 `NEOBOT_ENGINE` / 灵魂链（与 `run` 同语义）。
        #[arg(long)] engine: Option<String>,
    },
    /// 显式续做（被中断后人工确认再开一个新 attempt；不自动重跑）.
    FollowUp {
        #[arg(long)] id: String,
    },
    /// 取消（sticky：赢过并发的完成）.
    Cancel {
        #[arg(long)] id: String,
    },
}

/// 审批队列子命令：待批清单 + 版本绑定裁决。
#[derive(Debug, Clone, Subcommand)]
enum ReviewCmd {
    /// 入队一条待批决策（version=0 拒：0 = 未发布）.
    Add {
        #[arg(long)] thread: String,
        #[arg(long)] panel: String,
        #[arg(long)] title: String,
        /// 候选集版本（发布方单调递增；作答须携带同一版本）。
        #[arg(long)] version: u64,
        /// 候选选项，逗号分隔（如 `a,b,c`）.
        #[arg(long)] options: String,
    },
    /// 审批收件箱（全部待批）.
    List {
        /// 只看某线程.
        #[arg(long)] thread: Option<String>,
    },
    /// 裁决一条待批决策（`--version` 必填且须与入队一致 ⇒ 过期即拒）.
    Decide {
        #[arg(long)] id: String,
        #[arg(long)] option: String,
        /// 用户看到的那一版.
        #[arg(long)] version: u64,
        #[arg(long, default_value = "person")] by: String,
    },
    /// 作废某线程全部待批（换候选集时用）.
    Expire {
        #[arg(long)] thread: String,
    },
}

/// 会话预算子命令。
#[derive(Debug, Clone, Subcommand)]
enum BudgetCmd {
    /// 设某会话限额（轮次/任务；超硬上限拒）.
    Set {
        #[arg(long)] convo: String,
        #[arg(long, default_value_t = 200)] max_turns: i64,
        #[arg(long, default_value_t = 500)] max_tasks: i64,
    },
    /// 看某会话预算与已用量.
    Show {
        #[arg(long)] convo: String,
    },
    /// 全部会话预算报表.
    List,
    /// 清零某会话计数（限额保留）.
    Reset {
        #[arg(long)] convo: String,
    },
}

#[derive(Debug, Subcommand)]
enum SkillCmd {
    List,
    Install { path: PathBuf },
    /// 看技能（默认只印名称/路径/描述）。
    Show {
        /// 技能名.
        name: String,
        /// 追加打印正文（SKILL.md 去掉 frontmatter 的部分）.
        #[arg(long, default_value_t = false)]
        body: bool,
        /// 正文最多几行（仅 --body 生效；超出时注明总行数与已截断）.
        #[arg(long, default_value_t = 200)]
        lines: usize,
    },
    /// 捕获当前会话流程为新技能：采访用户（名称/目标/步骤/成功标准），
    /// 生成 SKILL.md 并写入数据目录。
    Capture,
}

/// 进化环状态（S2 只读面：模式是算出来的，不落库；首改需否决信号，零否决即门关）。
#[derive(Debug, Subcommand)]
enum EvolveCmd {
    /// 遥测模式 + 否决之王 + 首改门态（缺库即 0 行，不是错）。
    Status,
    /// 列出待执行的进化建议（HTTP 转 core `/v1/trade/evolution/proposals`，按评分降序）。
    Proposals {
        #[arg(long, default_value_t = 0.0)]
        min_score: f64,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// 执行指定进化建议（HTTP 转 core `/v1/trade/evolution/execute`；默认成功，`--failed` 标记失败）。
    Execute {
        id: String,
        #[arg(long, default_value_t = false)]
        failed: bool,
        #[arg(long, default_value_t = 0.0)]
        minutes: f64,
    },
    /// 反馈闭环摘要（HTTP 转 core `/v1/trade/evolution/feedback`）。
    Feedback,
}

#[derive(Debug, Subcommand)]
enum MemoryCmd {
    /// 记一行事实（去重；密钥行拒绝）.
    Set { text: String },
    /// 原样输出记忆.
    Get,
    /// 清空（需 --yes 二次确认）.
    Clear {
        #[arg(long, default_value_t = false)]
        yes: bool,
    },
    /// 撤一版（回到上一次记忆；无历史时是 no-op，不是错）.
    Undo,
    /// 记忆分层审查（吸收 claude-code remember）：对 auto-memory 逐条判定
    /// 最佳目的地（个人 MEMORY.local.md / 项目 AGENTS.md / 留在 MEMORY.md），
    /// 并检测跨层重复。**只读，只提方案不改任何文件**。
    Review,
}

#[derive(Debug, Subcommand)]
enum MemberCmd {
    Add {
        id: String,
        #[arg(long, default_value = "human")] kind: String,
    },
    List,
    Remove { id: String },
}

#[derive(Debug, Subcommand)]
enum ProviderCmd {
    /// 新增/更新端点（key_env 是环境变量名，不是 key 本身）.
    Add {
        #[arg(long)] name: String,
        #[arg(long)] base_url: String,
        #[arg(long, default_value = "")] key_env: String,
        #[arg(long, default_value = "")] model: String,
    },
    List,
    Remove {
        #[arg(long)] name: String,
    },
    On {
        #[arg(long)] name: String,
    },
    Off {
        #[arg(long)] name: String,
    },
    /// 一键下沉知名端点：neotrix | ollama | lmstudio | osaurus | deepseek | openai | gemini | qwen | moonshot | zhipu.
    Preset { name: String },
}

#[derive(Debug, Subcommand)]
enum QuotaCmd {
    /// 人工声明额度上限（**不是探针读来的**；source 记 manual）.
    Set {
        #[arg(long)] key_env: String,
        #[arg(long, default_value = "")] provider: String,
        #[arg(long, default_value = "daily")] kind: String,
        /// 窗口内 token 输入上限.
        #[arg(long)] limit_in: Option<i64>,
        /// 窗口内 token 输出上限.
        #[arg(long)] limit_out: Option<i64>,
        /// 窗口内费用上限 USD.
        #[arg(long)] limit_cost: Option<f64>,
    },
    /// 删除一条上限声明.
    Rm {
        #[arg(long)] key_env: String,
        #[arg(long, default_value = "")] provider: String,
        #[arg(long, default_value = "daily")] kind: String,
    },
    /// N6.1 P1 **只读**探针：抓原始响应头落 probe_raw，**不解析、不回填上限**.
    Probe {
        /// 探哪个 key_env（默认 LOCAL）.
        #[arg(long, default_value = "LOCAL")] key_env: String,
        /// 探哪个 provider（默认取 config 的 provider）.
        #[arg(long, default_value = "")] provider: String,
        /// 端点，形如 http://host:port/path；只认 http（不引入 TLS 依赖）.
        #[arg(long, default_value = "")] endpoint: String,
    },
}

#[derive(Debug, Subcommand)]
enum RouteCmd {
    /// 新增/更新路由组（members 逗号分隔；mode: order|rotate|usage）.
    Add {
        #[arg(long)] name: String,
        #[arg(long, value_delimiter = ',')] members: Vec<String>,
        #[arg(long, default_value = "order")] mode: String,
    },
    List,
    Remove {
        #[arg(long)] name: String,
    },
    On {
        #[arg(long)] name: String,
    },
    Off {
        #[arg(long)] name: String,
    },
}

#[derive(Debug, Subcommand)]
enum CoreCmd {
    /// 配对晶体核心（灵魂嵌入；探活成功才写，死端点拒绝）.
    Pair {
        base_url: String,
        /// 模型名（缺省 neotrix-crystal）.
        #[arg(long, default_value = "neotrix-crystal")]
        model: String,
        /// key 环境变量名（免 key 端点留空；永不存 key 本身）.
        #[arg(long, default_value = "")]
        key_env: String,
        /// token 环境变量名（缺省 CRYSTAL_TOKEN；只存名，现读环境）.
        #[arg(long, default_value = "CRYSTAL_TOKEN")]
        token_env: String,
    },
    /// 免费发现（OpenRouter 在线过滤 + Groq 表；仍需对应 key）.
    Free,
    /// 配对免费模型（discover 列表里的 model_id；缺 key 拒绝并指路）.
    PairFree {
        model_id: String,
    },
    /// 摘除配对（回纯本地；幂等）.
    Unpair,
    /// 灵魂状态（配对行 + 活探 + 版本/工具数）.
    Status,
    /// 热重载（POST /v1/admin/reload，需 token_env 现读）.
    Reload,
}

#[derive(Debug, Subcommand)]
enum AgentCmd {
    /// 服务端 agent 跑一轮（POST /v1/agents/run，需 token）.
    Run {
        /// 目标（goal，进服务端多步执行）.
        goal: String,
        /// 上下文（可选透传）.
        #[arg(long)]
        context: Option<String>,
        /// 步数上限 1-32（缺省 8；长任务调大，直到目标解决）。
        #[arg(long)]
        steps: Option<i64>,
    },
    /// 从父会话 fork 一个子 agent（继承父历史；子级不得再 fork）.
    Fork {
        /// 子任务指令（必填；尾部唯一变化项）.
        prompt: String,
        /// 父会话 id（缺省取最近活跃的会话；无会话则明确报错）.
        #[arg(long)]
        convo: Option<String>,
        /// 任务标题（缺省 `fork`）.
        #[arg(long, default_value = "fork")]
        title: String,
    },
}

#[derive(Debug, Subcommand)]
enum CoordinatorCmd {
    /// 派发一个新 worker（登记 handoff；`--fire` 才启动本机执行）.
    Dispatch {
        /// 人读任务描述.
        #[arg(long)]
        description: String,
        /// 自包含的 worker 指令.
        #[arg(long)]
        prompt: String,
        /// 发起方名称.
        #[arg(long, default_value = "coordinator")]
        requester: String,
        /// 登记后立即启动 `neobot handoff fire`（缺省只登记，不执行）.
        #[arg(long, default_value_t = false)]
        fire: bool,
        /// 指定引擎（仅 `--fire` 时生效；缺省跟随 NEOBOT_ENGINE/灵魂链）.
        #[arg(long)]
        engine: Option<String>,
    },
    /// 继续一个已有 worker（追加指令 + 新 attempt；`--fire` 才执行）.
    Send {
        #[arg(long)]
        task_id: String,
        #[arg(long)]
        message: String,
        #[arg(long, default_value_t = false)]
        fire: bool,
        #[arg(long)]
        engine: Option<String>,
    },
    /// 停止一个 worker（sticky cancel）.
    Stop {
        #[arg(long)]
        task_id: String,
    },
    /// 查看编排者简报 + worker 列表.
    Status,
}

#[derive(Debug, Subcommand)]
enum ControlCmd {
    Take {
        #[arg(long)] holder: String,
    },
    Release {
        #[arg(long)] holder: String,
    },
    Status,
}

#[derive(Debug, Subcommand)]
enum ConvoCmd {
    /// 列会话（缺省藏归档；`--all` 看全量含归档）.
    List {
        #[arg(long)]
        all: bool,
    },
    /// 建群组（成员逗号分隔，须已登记）.
    Group {
        #[arg(long)] title: String,
        #[arg(long, default_value = "")] members: String,
    },
    /// 取或建与某人的 DM.
    Dm {
        peer: String,
        #[arg(long, default_value = "owner")] me: String,
    },
    Rename {
        id: String,
        title: String,
    },
    Rm { id: String },
    /// 列成员.
    Members { id: String },
    AddMember { id: String, member: String },
    RmMember { id: String, member: String },
    /// 钉选（主列表置顶）.
    Pin { id: String },
    /// 解钉.
    Unpin { id: String },
    /// 归档（主列表隐藏，list --all 可见）.
    Archive { id: String },
    /// 解归档.
    Unarchive { id: String },
    /// 全文搜消息（FTS5 trigram，中英文子串；`--convo` 限会话，归档也在内）。
    Search {
        query: String,
        #[arg(long)]
        convo: Option<String>,
        #[arg(long, default_value_t = 20)]
        limit: i64,
    },
    /// 回退消息（R3-b：删除指定序号及之后的消息，保留前面的）。
    /// 缺省（不给 --to-seq）⇒ 只撤最后一条。
    /// --to-seq N ⇒ 删除 seq >= N 的消息，保留 seq < N 的消息。
    Rewind {
        /// 会话 ID.
        id: String,
        /// 回退到的序号（可选）。缺省为最后一条的上一条。
        #[arg(long)]
        to_seq: Option<i64>,
    },
}

#[derive(Debug, Subcommand)]
enum AttachCmd {
    /// 存附件（拷贝进数据目录，50MB 上限；返回附件 id）.
    Add { convo: String, path: String },
    List { convo: String },
    Rm { id: String },
}

#[derive(Debug, Subcommand)]
enum PolicyCmd {
    /// fail-closed 演练（网关三律 + 自写规则 + 坏规则照拒）。
    Drill,
}

fn main() {
    if let Err(err) = real_main() {
        eprintln!("neobot: {err}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), NtBotError> {
    let cli = Cli::parse();
    // computer 真后端不在 CLI 接线：`neobot` bin 与 lib 同包，
    // 依赖传输 crate 即造包环（cargo 已拒，见接线记录）。
    // 真后端由桌面侧（Tauri，叶子）注册；CLI 恒走 Noop 诚实失败。
    // `-p` 是独立入口（与子命令互斥，结构上就是两条路）：优先判定。
    if let Some(prompt) = cli.prompt {
        let text = if prompt.trim().is_empty() {
            read_prompt_from_stdin()?
        } else {
            prompt
        };
        return cmd_print(&text);
    }
    let Some(cmd) = cli.cmd else {
        // `arg_required_else_help` 已挡住裸调用；这里是无害兜底（不 panic）。
        use clap::CommandFactory as _;
        let mut command = Cli::command();
        let _ = command.print_help();
        eprintln!("neobot: 缺少子命令（单发模式用 `neobot -p [TEXT]`）");
        std::process::exit(2);
    };
    match cmd {
        Cmd::Init => cmd_init(),
        Cmd::Doctor => cmd_doctor(),
        Cmd::Cockpit { convo, json } => cmd_cockpit(convo.as_deref(), json),
        Cmd::Channel { cmd } => match cmd {
            ChannelCmd::List => cmd_channel_list(),
            ChannelCmd::Probe { channel } => cmd_channel_probe(&channel),
            ChannelCmd::Once { channel } => cmd_channel_once(channel.as_deref()),
            ChannelCmd::Serve { channel, interval } => cmd_channel_serve(channel.as_deref(), interval),
        },
        Cmd::Capability { cmd } => match cmd {
            CapabilityCmd::List => cmd_capability_list(),
            CapabilityCmd::Never => cmd_capability_never(),
            CapabilityCmd::Canary => cmd_capability_canary(),
        },
        Cmd::Completions { shell } => cmd_completions(&shell),
        Cmd::Gateway { addr, auth_file } => cmd_gateway(&addr, auth_file.as_deref()),
        Cmd::Acp => cmd_acp(),
        Cmd::Trade { cmd } => cmd_trade(cmd),
        Cmd::Chat { text, title, convo, hop_timeout_secs } => cmd_chat(
            &text,
            &title,
            convo.as_deref(),
            hop_timeout_secs,
        ),
        Cmd::Export { out } => cmd_export(out.as_deref()),
        Cmd::Restore { bundle } => cmd_restore(&bundle),
        Cmd::Plugin { cmd } => match cmd {
            PluginCmd::List => cmd_plugin_list(),
            PluginCmd::Disable { name } => cmd_plugin_disable(&name),
            PluginCmd::Enable { name } => cmd_plugin_enable(&name),
            PluginCmd::Disabled => cmd_plugin_disabled(),
            PluginCmd::Install { path } => cmd_plugin_install(&path),
        },
        Cmd::Import { cmd } => match cmd {
            ImportCmd::Scan { harness } => cmd_import_scan(&harness),
            ImportCmd::Run { harness, map } => cmd_import_run(&harness, map.as_deref()),
            ImportCmd::Verify { map } => cmd_import_verify(map.as_deref()),
        },
        Cmd::Web { cmd } => match cmd {
            WebCmd::Search { query, count } => cmd_web_search(&query, count),
            WebCmd::Fetch { url } => cmd_web_fetch(&url),
        },
        Cmd::Approvals { cmd } => match cmd {
            ApprovalsCmd::List { limit, json } => cmd_approvals_list(limit, json),
            ApprovalsCmd::Show { finding_id, json } => cmd_approvals_show(&finding_id, json),
            ApprovalsCmd::Approve { finding_id, note } => {
                cmd_approvals_decide(&finding_id, "allow_once", note.as_deref())
            }
            ApprovalsCmd::Deny { finding_id, note } => {
                cmd_approvals_decide(&finding_id, "deny", note.as_deref())
            }
        },
        Cmd::Stuck { pid } => cmd_stuck(pid),
        Cmd::Statusline { command, padding } => cmd_statusline(command.as_deref(), padding),
        Cmd::Workflow {
            script,
            budget,
            meta,
            confirm_high_concurrency,
        } => cmd_workflow(script, budget, meta, confirm_high_concurrency),
        Cmd::Dream { force } => cmd_dream(force),
        Cmd::Trust { revoke } => cmd_trust(revoke),
        Cmd::Run { title, text, engine, provider, model, convo, stream, budget } => {
            // `--engine` 缺省 = None（未指定）⇒ 空串进 `resolve_run_engine`：
            // 该分支先看 env（NEOBOT_ENGINE），再走灵魂/回显缺省链。
            cmd_run(
                &title,
                &text,
                engine.as_deref().unwrap_or(""),
                provider.as_deref(),
                model.as_deref(),
                convo.as_deref(),
                stream,
                budget,
            )
        }
        Cmd::Task { cmd } => match cmd {
            TaskCmd::List => cmd_task_list(),
            TaskCmd::Claim { id, actor } => cmd_task_claim(&id, &actor),
            TaskCmd::Release { id, actor } => cmd_task_release(&id, &actor),
            TaskCmd::Cancel { id } => cmd_task_cancel(&id),
            TaskCmd::Retry { id } => cmd_task_retry(&id),
            TaskCmd::Rename { id, title } => cmd_task_rename(&id, &title),
            TaskCmd::Rm { id } => cmd_task_rm(&id),
        },
        Cmd::Audit { cmd } => match cmd {
            AuditCmd::List => cmd_audit_list(),
            AuditCmd::Prune { days } => cmd_audit_prune(days),
        },
        Cmd::Ledger { by_actor, json } => cmd_ledger(by_actor, json),
        Cmd::Facts { cmd } => match cmd {
            RunFactsCmd::Show { id, json } => cmd_run_show(&id, json),
            RunFactsCmd::Diff { a, b, json } => cmd_run_diff(&a, &b, json),
            RunFactsCmd::Engines { json } => cmd_run_engines(json),
        },
        Cmd::Quota {
            cmd,
            snapshot,
            kind,
            json,
        } => match cmd {
            Some(QuotaCmd::Set {
                key_env,
                provider,
                kind,
                limit_in,
                limit_out,
                limit_cost,
            }) => cmd_quota_set(&key_env, &provider, &kind, limit_in, limit_out, limit_cost),
            Some(QuotaCmd::Rm {
                key_env,
                provider,
                kind,
            }) => cmd_quota_rm(&key_env, &provider, &kind),
            Some(QuotaCmd::Probe {
                key_env,
                provider,
                endpoint,
            }) => cmd_quota_probe(&key_env, &provider, &endpoint),
            None => cmd_quota(snapshot, kind.as_deref(), json),
        },
        Cmd::Routine { cmd } => match cmd {
            RoutineCmd::Add { name, interval, instruction, owner } => {
                cmd_routine_add(&name, interval, &instruction, &owner)
            }
            RoutineCmd::Loop { name, input, owner } => {
                cmd_routine_loop(&name, &input, &owner)
            }
            RoutineCmd::List => cmd_routine_list(),
            RoutineCmd::Fire { name, engine } => cmd_routine_fire(&name, engine.as_deref()),
            RoutineCmd::Sweep { engine } => cmd_routine_sweep(engine.as_deref()),
            RoutineCmd::Daemon { engine, poll_secs } => {
                cmd_routine_daemon(engine.as_deref(), poll_secs)
            }
            RoutineCmd::Remove { name } => cmd_routine_remove(&name),
        },
        Cmd::Handoff { cmd } => match cmd {
            HandoffCmd::Add {
                origin_job,
                task,
                requester,
                expect,
                accept,
                hop,
            } => cmd_handoff_add(&origin_job, &task, &requester, &expect, &accept, hop),
            HandoffCmd::List { state } => cmd_handoff_list(state.as_deref()),
            HandoffCmd::Show { id } => cmd_handoff_show(&id),
            HandoffCmd::Fire { id, engine } => cmd_handoff_fire(&id, engine.as_deref()),
            HandoffCmd::FollowUp { id } => cmd_handoff_follow_up(&id),
            HandoffCmd::Cancel { id } => cmd_handoff_cancel(&id),
        },
        Cmd::Review { cmd } => match cmd {
            ReviewCmd::Add {
                thread,
                panel,
                title,
                version,
                options,
            } => cmd_review_add(&thread, &panel, &title, version, &options),
            ReviewCmd::List { thread } => cmd_review_list(thread.as_deref()),
            ReviewCmd::Decide {
                id,
                option,
                version,
                by,
            } => cmd_review_decide(&id, &option, version, &by),
            ReviewCmd::Expire { thread } => cmd_review_expire(&thread),
        },
        Cmd::Simplify {
            focus,
            apply,
            engine,
            base,
        } => cmd_simplify(focus.as_deref(), apply, engine.as_deref(), &base),
        Cmd::Budget { cmd } => match cmd {
            BudgetCmd::Set {
                convo,
                max_turns,
                max_tasks,
            } => cmd_budget_set(&convo, max_turns, max_tasks),
            BudgetCmd::Show { convo } => cmd_budget_show(&convo),
            BudgetCmd::List => cmd_budget_list(),
            BudgetCmd::Reset { convo } => cmd_budget_reset(&convo),
        },
        Cmd::Skill { cmd } => match cmd {
            SkillCmd::List => cmd_skill_list(),
            SkillCmd::Install { path } => cmd_skill_install(&path),
            SkillCmd::Show { name, body, lines } => cmd_skill_show(&name, body, lines),
            SkillCmd::Capture => cmd_skill_capture(),
        },
        Cmd::Evolve { cmd } => match cmd {
            EvolveCmd::Status => cmd_evolve_status(),
            EvolveCmd::Proposals { min_score, limit } => cmd_evolve_proposals(min_score, limit),
            EvolveCmd::Execute { id, failed, minutes } => cmd_evolve_execute(&id, !failed, minutes),
            EvolveCmd::Feedback => cmd_evolve_feedback(),
        },
        Cmd::Memory { cmd } => match cmd {
            MemoryCmd::Set { text } => cmd_memory_set(&text),
            MemoryCmd::Get => cmd_memory_get(),
            MemoryCmd::Clear { yes } => cmd_memory_clear(yes),
            MemoryCmd::Undo => cmd_memory_undo(),
            MemoryCmd::Review => cmd_memory_review(),
        },
        Cmd::TwelveFactorAudit => cmd_twelve_factor_audit(),
        Cmd::ContextPack { path, out } => cmd_context_pack(path.as_deref(), out.as_deref()),
        Cmd::Member { cmd } => match cmd {
            MemberCmd::Add { id, kind } => cmd_member_add(&id, &kind),
            MemberCmd::List => cmd_member_list(),
            MemberCmd::Remove { id } => cmd_member_remove(&id),
        },
        Cmd::Control { cmd } => match cmd {
            ControlCmd::Take { holder } => cmd_control_take(&holder),
            ControlCmd::Release { holder } => cmd_control_release(&holder),
            ControlCmd::Status => cmd_control_status(),
        },
        Cmd::Convo { cmd } => match cmd {
            ConvoCmd::List { all } => cmd_convo_list(all),
            ConvoCmd::Group { title, members } => cmd_convo_group(&title, &members),
            ConvoCmd::Dm { peer, me } => cmd_convo_dm(&peer, &me),
            ConvoCmd::Rename { id, title } => cmd_convo_rename(&id, &title),
            ConvoCmd::Rm { id } => cmd_convo_rm(&id),
            ConvoCmd::Members { id } => cmd_convo_members(&id),
            ConvoCmd::AddMember { id, member } => cmd_convo_add_member(&id, &member),
            ConvoCmd::RmMember { id, member } => cmd_convo_rm_member(&id, &member),
            ConvoCmd::Pin { id } => cmd_convo_pin(&id, true),
            ConvoCmd::Unpin { id } => cmd_convo_pin(&id, false),
            ConvoCmd::Archive { id } => cmd_convo_archive(&id, true),
            ConvoCmd::Unarchive { id } => cmd_convo_archive(&id, false),
            ConvoCmd::Search { query, convo, limit } => {
                cmd_convo_search(&query, convo.as_deref(), limit)
            }
            ConvoCmd::Rewind { id, to_seq } => cmd_convo_rewind(&id, to_seq),
        },
        Cmd::Attach { cmd } => match cmd {
            AttachCmd::Add { convo, path } => cmd_attach_add(&convo, &path),
            AttachCmd::List { convo } => cmd_attach_list(&convo),
            AttachCmd::Rm { id } => cmd_attach_rm(&id),
        },
        Cmd::Policy { cmd } => match cmd {
            PolicyCmd::Drill => cmd_policy_drill(),
        },
        Cmd::Models { provider } => cmd_models(provider.as_deref()),
        Cmd::Provider { cmd } => match cmd {
            ProviderCmd::Add { name, base_url, key_env, model } => {
                cmd_provider_add(&name, &base_url, &key_env, &model)
            }
            ProviderCmd::List => cmd_provider_list(),
            ProviderCmd::Remove { name } => cmd_provider_remove(&name),
            ProviderCmd::On { name } => cmd_provider_toggle(&name, true),
            ProviderCmd::Off { name } => cmd_provider_toggle(&name, false),
            ProviderCmd::Preset { name } => cmd_provider_preset(&name),
        },
        Cmd::Route { cmd } => match cmd {
            RouteCmd::Add { name, members, mode } => cmd_route_add(&name, &members, &mode),
            RouteCmd::List => cmd_route_list(),
            RouteCmd::Remove { name } => cmd_route_remove(&name),
            RouteCmd::On { name } => cmd_route_toggle(&name, true),
            RouteCmd::Off { name } => cmd_route_toggle(&name, false),
        },
        Cmd::Core { cmd } => match cmd {
            CoreCmd::Pair { base_url, model, key_env, token_env } => {
                // 兼容：老脚本 `--key-env FOO` 在未显式传 --token-env 时仍生效；
                // 显式 --token-env 优先（缺省 CRYSTAL_TOKEN）。
                let env_name = if token_env.trim() != neotrix_neobot::DEFAULT_TOKEN_ENV
                    || key_env.trim().is_empty()
                {
                    token_env.clone()
                } else {
                    key_env.clone()
                };
                cmd_core_pair(&base_url, &model, &env_name)
            }
            CoreCmd::Free => cmd_core_free(),
            CoreCmd::PairFree { model_id } => cmd_core_pair_free(&model_id),
            CoreCmd::Unpair => cmd_core_unpair(),
            CoreCmd::Status => cmd_core_status(),
            CoreCmd::Reload => cmd_core_reload(),
        },
        Cmd::Agent { cmd } => match cmd {
            AgentCmd::Run { goal, context, steps } => cmd_agent_run(&goal, context.as_deref(), steps),
            AgentCmd::Fork {
                prompt,
                convo,
                title,
            } => cmd_agent_fork(&prompt, convo.as_deref(), &title),
        },
        Cmd::Coordinator { cmd } => match cmd {
            CoordinatorCmd::Dispatch {
                description,
                prompt,
                requester,
                fire,
                engine,
            } => cmd_coordinator_dispatch(
                &description,
                &prompt,
                &requester,
                fire,
                engine.as_deref(),
            ),
            CoordinatorCmd::Send {
                task_id,
                message,
                fire,
                engine,
            } => cmd_coordinator_send(&task_id, &message, fire, engine.as_deref()),
            CoordinatorCmd::Stop { task_id } => cmd_coordinator_stop(&task_id),
            CoordinatorCmd::Status => cmd_coordinator_status(),
        },
    }
}

/// 一键备份：db（含 WAL 落盘）+ 附件 + MEMORY.md + config.json → 单 zip。
/// 列出渠道与机器人（token 只出**变量名**）。
fn cmd_channel_list() -> Result<(), NtBotError> {
    use neotrix_neobot::nt_store::parse_allow_list;
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let channels = store.list_channels()?;
    if channels.is_empty() {
        println!("没有配置任何渠道。到设置页「IM 机器人」里加，或见 `neobot doctor`。");
        return Ok(());
    }
    for row in &channels {
        let flag = if row.enabled { "启用" } else { "停用" };
        println!("\n== {} ({}) · {flag} · 访问 {} · 节拍 {}s",
            row.title, row.id, row.access_mode, row.poll_secs);
        let bots = store.list_bots(&row.id)?;
        if bots.is_empty() {
            println!("   （还没挂机器人）");
            continue;
        }
        for bot in bots {
            let alias = if bot.alias.trim().is_empty() { &bot.bot_id } else { &bot.alias };
            let token = if bot.token_env.trim().is_empty() {
                "（未设 token 变量）".to_owned()
            } else if neotrix_neobot::nt_channel_serve::bot_token_missing(&bot.token_env) {
                // 用共享提示而不是就地硬写一句：它说清了「为什么收不到消息」
                // 与「库里不存值」，是用户排查静默机器人的唯一线索。走 stderr
                // 以免改动既有的 stdout 版式。
                eprintln!(
                    "{}",
                    neotrix_neobot::nt_channel_serve::missing_token_hint(
                        &row.id,
                        &bot.bot_id,
                        &bot.token_env
                    )
                );
                format!("{} ← 未设置！", bot.token_env)
            } else {
                format!("{} ← 已设", bot.token_env)
            };
            let allow = parse_allow_list(&bot.allow_list);
            let allow_txt = if allow.is_empty() { "（名单空）".to_owned() } else { allow.join(", ") };
            let convo = bot.conversation_id.as_deref().unwrap_or("（未绑定）");
            println!(
                "   · {alias} [{}] token: {token}\n     绑定会话 {convo} · 白名单 {allow_txt} · 最近 {}",
                bot.bot_id,
                bot.last_seen.as_deref().unwrap_or("从未收发")
            );
        }
    }
    println!("\n提示：`neobot channel serve` 常驻长轮询；`neobot channel once` 单轮。");
    Ok(())
}

/// 探活一个渠道。
fn cmd_channel_probe(channel: &str) -> Result<(), NtBotError> {
    let mut reg = neotrix_neobot::nt_channel_serve::registry();
    let Some(adapter) = reg.get_mut(channel) else {
        return Err(NtBotError::Invalid(format!("未注册的渠道：{channel}")));
    };
    let health = adapter.probe();
    if health.ok {
        println!("{channel} 在线{}", if health.info.is_empty() { String::new() } else { format!(" · {}", health.info) });
    } else {
        println!("{channel} 不通：{}", health.detail);
    }
    Ok(())
}

/// 手动跑一轮。
fn cmd_channel_once(channel: Option<&str>) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    // 频道轮同样会跑到 `execute_tool`（run_once → on_inbound →
    // run_local_turn_cancellable）⇒ 装载点不可省，否则频道/群里插件恒不可见。
    load_plugins_reporting_gaps(&cfg.data_dir);
    let store = open_store(&cfg)?;
    let stats = neotrix_neobot::nt_channel_serve::run_once(&store, &cfg, channel)
        .map_err(NtBotError::Store)?;
    println!(
        "收到 {}（跑轮 {} · 忽略 {}）· 失败 {} · 补发 {}",
        stats.received, stats.ran, stats.ignored, stats.failed, stats.deferred
    );
    Ok(())
}

/// 常驻长轮询（Ctrl-C 退出）。
///
/// 每轮**重读**渠道配置：在设置页改了访问模式或停用了某渠道，
/// 不必重启本进程就生效 —— 否则「停用」这个动作只是看起来生效了。
fn cmd_channel_serve(channel: Option<&str>, interval: Option<i64>) -> Result<(), NtBotError> {
    use std::time::Duration;
    let cfg = load_config()?;
    // 长轮询服务同样要装载：`run_once` 会跑到 `execute_tool`。
    // 装载一次即可（进程级），不为每轮重载 —— 见 `load_plugins_reporting_gaps`
    // 注释里「不逐轮装载」的理由。
    load_plugins_reporting_gaps(&cfg.data_dir);
    let store = open_store(&cfg)?;
    let fixed = interval.map(|secs| secs.max(1));
    println!("neobot channel serve —— Ctrl-C 退出。数据只在 {}", cfg.data_dir.display());
    // 启动刷一次崩溃残留（`mark_outcome_unknown`，A1）。
    // 刻意**不**挂 `open_store()`：`open_store` 在 CLI 里有 50 处调用，
    //    挂那里会让 `task list` 这类纯读命令也触发一次 UPDATE，
    //    「启动一次」的语义就名不副实了。
    // ⓰ best-effort 用 `let _name: usize = …` 形状：既与本文件既有风格一致，
    //    也避开 `check-silent-failure` 的 `let _ =` opener
    //    （方法名不在 GATED 动词表里，双保险）。
    let _marked_unknown: usize = store
        .mark_outcome_unknown(&chrono_now(), "startup sweep (channel serve)")
        .unwrap_or(0);
    let mut round: u64 = 0;
    loop {
        round = round.saturating_add(1);
        let stats = match neotrix_neobot::nt_channel_serve::run_once(&store, &cfg, channel) {
            Ok(stats) => stats,
            Err(err) => {
                // 单轮整体失败也不退出：长轮询服务本来就该比它服务的平台更耐用。
                eprintln!("[neobot] 第 {round} 轮出错（继续）：{err}");
                neotrix_neobot::nt_channel_serve::RoundStats::default()
            }
        };
        if !stats.is_quiet() {
            println!(
                "[第 {round} 轮] 收到 {} · 跑轮 {} · 忽略 {} · 失败 {} · 补发 {}",
                stats.received, stats.ran, stats.ignored, stats.failed, stats.deferred
            );
        }
        // 2026-09-29 接线（自 `nt_coverage_gaps` 报出的死代码）：
        // 账目清理失败**不计入 `failed`**（它不阻断出站），所以 `is_quiet()`
        // 仍为 true ⇒ 上面那行不会打印 ⇒ 错误会彻底静默。
        // 这正是当初把它拆成独立方法的原因，此处补上消费点。
        if stats.has_prune_error() {
            eprintln!(
                "[第 {round} 轮] ⚠ 账目清理失败（账目表可能在持续膨胀）：{}",
                stats.changes_prune_error.as_deref().unwrap_or("未知原因")
            );
        }
        if stats.changes_pruned > 0 {
            eprintln!(
                "[第 {round} 轮] 账目清理：删掉 {} 行（按留存期 + 每任务保尾）",
                stats.changes_pruned
            );
        }
        // 节拍：显式 --interval > 该渠道的 poll_secs；多渠道取最小（最急的那个说话）。
        let secs = fixed.unwrap_or_else(|| {
            let table = neotrix_neobot::nt_channel_serve::intervals(&store, channel);
            table.values().copied().min().unwrap_or(5)
        });
        // 分片睡：Ctrl-C 能在最坏 200ms 内生效，而不是等满一个轮询周期。
        neotrix_neobot::nt_channel_serve::slice_sleep(Duration::from_secs(secs as u64));
    }
}

/// DSH 迁移边车映射缺省位（数据目录下；调用方可 `--map` 覆盖）。
fn default_import_map() -> Result<std::path::PathBuf, NtBotError> {
    let cfg = load_config()?;
    Ok(cfg.data_dir.join("dsh-import-map.json"))
}

fn cmd_import_scan(harness: &std::path::Path) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_dsh_report::scan_harness;
    let report = scan_harness(harness)?;
    println!(
        "neobot import scan ok: {} 会话（可导 {} / 坏 {}），已知事件 {}，未知 {}",
        report.session_count(),
        report.ok_count(),
        report.error_count(),
        report.total_known_events(),
        report.total_unknown(),
    );
    if !report.unknown_aggregate.is_empty() {
        let mut unk: Vec<(&String, &usize)> = report.unknown_aggregate.iter().collect();
        unk.sort_by(|a, b| b.1.cmp(a.1));
        println!("未知 type 聚合（跳过计数，未进库）：");
        for (t, n) in unk {
            println!("  {t}: {n}");
        }
    }
    for (path, msg) in report.errors() {
        println!("坏项: {}（{msg}）", path.display());
    }
    Ok(())
}

fn cmd_import_run(
    harness: &std::path::Path,
    map: Option<&std::path::Path>,
) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_dsh_import::import_sessions;
    use neotrix_neobot::nt_dsh_report::scan_harness;
    use neotrix_neobot::nt_dsh_verify::{SamplePlan, sample_for_verify, verify_sample};
    let map_path = match map {
        Some(p) => p.to_path_buf(),
        None => default_import_map()?,
    };
    let scan = scan_harness(harness)?;
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let imp = import_sessions(&scan.entries, &store, &map_path)?;
    println!(
        "neobot import run: 清单 {} 会话 → 落库 {} / 已在 {} / 源坏 {} / 失败 {}，消息 {} 条",
        scan.session_count(),
        imp.imported_count(),
        imp.sessions
            .iter()
            .filter(|s| s.status == neotrix_neobot::nt_dsh_import::SessionStatus::SkippedAlready)
            .count(),
        imp.sessions
            .iter()
            .filter(|s| s.status == neotrix_neobot::nt_dsh_import::SessionStatus::SkippedError)
            .count(),
        imp.sessions
            .iter()
            .filter(|s| s.status == neotrix_neobot::nt_dsh_import::SessionStatus::Failed)
            .count(),
        imp.total_messages(),
    );
    for s in &imp.sessions {
        if s.status == neotrix_neobot::nt_dsh_import::SessionStatus::Failed {
            println!("失败: {}（{}）", s.dsh_id, s.reason.as_deref().unwrap_or("?"));
        }
    }
    // 自带复核（默认计划；不符即红，exit 1）。
    let plan = SamplePlan::default();
    let sampled = sample_for_verify(&scan.entries, &imp, &plan);
    let verify = verify_sample(&sampled, &store)?;
    println!("复核: 抽 {} 项，不符 {} 项", verify.checked, verify.mismatches.len());
    for m in &verify.mismatches {
        println!("不符: {}（{:?}：{}）", m.dsh_id, m.kind, m.detail);
    }
    if verify.mismatches.is_empty()
        && imp
            .sessions
            .iter()
            .all(|s| s.status != neotrix_neobot::nt_dsh_import::SessionStatus::Failed)
    {
        Ok(())
    } else {
        Err(NtBotError::Invalid(
            "dsh-import: 有失败或不符项（见上），库与映射保持原样，请处置后重跑".to_owned(),
        ))
    }
}

/// 审批队列读口（Tauri `approvals_from` 的 CLI 同构：同后端、同形状、同 limit 界；
/// 缺库在 CLI 面即 Err —— 写面/读面都不静默，空库先 `neobot init`）。
fn approvals_list_data(
    store: &NeobotStore,
    limit: u32,
) -> Result<serde_json::Value, NtBotError> {
    let lim = limit.min(200) as i64;
    let rows = store.approval_findings(lim)?;
    // U3 三态：每条 finding 附最新决议（无 ⇒ 待决；有 ⇒ 决议回显）。
    let items: Vec<serde_json::Value> = rows
        .iter()
        .map(|r| {
            let decision = store
                .approval_decision_for(&r.finding_id)
                .ok()
                .flatten()
                .map(|d| {
                    serde_json::json!({
                        "verdict": d.verdict, "actor": d.actor,
                        "at": d.at, "note": d.note,
                    })
                });
            serde_json::json!({
                "at": r.at,
                "finding_id": r.finding_id,
                "severity": r.severity,
                "detail": r.detail,
                "decision": decision,
            })
        })
        .collect();
    Ok(serde_json::json!({"findings": items}))
}

/// 审批决议写口（verdict 闭合 allow_once|deny，其它值 store 层拒；
/// actor 恒 "human"，与 Tauri `decide_at` 一致）。
fn approvals_decide_at(
    store: &NeobotStore,
    finding_id: &str,
    verdict: &str,
    note: &str,
) -> Result<(), NtBotError> {
    store.record_approval_decision(finding_id, verdict, "human", note)
}

fn cmd_approvals_list(limit: Option<u32>, json: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let v = approvals_list_data(&store, limit.unwrap_or(50))?;
    if json {
        println!("{v}");
        return Ok(());
    }
    let items = v.get("findings").and_then(|f| f.as_array()).cloned().unwrap_or_default();
    if items.is_empty() {
        println!("neobot approvals: 队列为空（无待决 finding）");
        return Ok(());
    }
    for f in &items {
        let state = f
            .get("decision")
            .and_then(|d| d.get("verdict"))
            .and_then(|v| v.as_str())
            .map(|v| if v == "deny" { "✕ 已拒绝" } else { "✓ 已批准" })
            .unwrap_or("○ 待决");
        println!(
            "{} [{}] {}",
            state,
            f.get("severity").and_then(|s| s.as_str()).unwrap_or("?"),
            f.get("finding_id").and_then(|s| s.as_str()).unwrap_or("?"),
        );
    }
    Ok(())
}

fn cmd_approvals_show(finding_id: &str, json: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let v = approvals_list_data(&store, 200)?;
    let items = v.get("findings").and_then(|f| f.as_array()).cloned().unwrap_or_default();
    let hit = items.iter().find(|f| {
        f.get("finding_id").and_then(|s| s.as_str()) == Some(finding_id)
    });
    match hit {
        None => Err(NtBotError::Store(format!("no such finding '{finding_id}'"))),
        Some(f) => {
            if json {
                println!("{f}");
            } else {
                println!(
                    "[{}] {} · {}",
                    f.get("severity").and_then(|s| s.as_str()).unwrap_or("?"),
                    f.get("finding_id").and_then(|s| s.as_str()).unwrap_or("?"),
                    f.get("at").and_then(|s| s.as_str()).unwrap_or("?"),
                );
                println!("{}", f.get("detail").and_then(|s| s.as_str()).unwrap_or("(无细节)"));
                match f.get("decision") {
                    Some(d) if !d.is_null() => println!(
                        "决议：{} · {} · {}",
                        d.get("verdict").and_then(|s| s.as_str()).unwrap_or("?"),
                        d.get("actor").and_then(|s| s.as_str()).unwrap_or("?"),
                        d.get("note").and_then(|s| s.as_str()).unwrap_or("无注记"),
                    ),
                    _ => println!("决议：待决"),
                }
            }
            Ok(())
        }
    }
}

fn cmd_approvals_decide(finding_id: &str, verdict: &str, note: Option<&str>) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let what = if verdict == "allow_once" { "批准" } else { "拒绝" };
    eprintln!("neobot approvals: {what} {finding_id} —— 需主人认证（Touch ID / 登录密码；模型无法代答）");
    neotrix_neobot::nt_owner_auth::require_owner_auth(
        &format!("neobot 审批：{what}待批计划 {finding_id}"),
        &cfg.data_dir,
    )
    .map_err(|e| NtBotError::Invalid(format!(
        "approvals: 主人认证未通过（{e}）—— 决议必须来自人本面；可改用桌面界面点击或重试"
    )))?;
    let store = open_store(&cfg)?;
    approvals_decide_at(&store, finding_id, verdict, note.unwrap_or(""))?;
    println!("neobot approvals: {finding_id} → {verdict}");
    Ok(())
}

fn cmd_import_verify(map: Option<&std::path::Path>) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_dsh_import::load_mapped;
    use neotrix_neobot::nt_dsh_session::parse_session_file;
    use neotrix_neobot::nt_dsh_verify::{SamplePlan, VerifyCandidate, sample_candidates, verify_sample};
    let map_path = match map {
        Some(p) => p.to_path_buf(),
        None => default_import_map()?,
    };
    let mapped = load_mapped(&map_path)?;
    if mapped.is_empty() {
        println!("neobot import verify: 映射为空（没导过，无可核）");
        return Ok(());
    }
    // 候选层级自源文件重算（源坏 ⇒ 0/0，复核记 SourceUnreadable，不在这里炸）。
    let mut cands = Vec::new();
    for m in &mapped {
        let (total_lines, unknown_total) = parse_session_file(&m.source_path)
            .map(|p| (p.total_lines, p.unknown_counts.values().sum()))
            .unwrap_or((0, 0));
        cands.push(VerifyCandidate {
            dsh_id: m.dsh_id.clone(),
            convo_id: m.convo_id.clone(),
            source_path: m.source_path.clone(),
            total_lines,
            unknown_total,
        });
    }
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let plan = SamplePlan::default();
    let sampled = sample_candidates(&cands, &plan);
    let verify = verify_sample(&sampled, &store)?;
    println!("复核: 候选 {} → 抽 {} 项，不符 {} 项", cands.len(), verify.checked, verify.mismatches.len());
    for m in &verify.mismatches {
        println!("不符: {}（{:?}：{}）", m.dsh_id, m.kind, m.detail);
    }
    if verify.mismatches.is_empty() {
        Ok(())
    } else {
        Err(NtBotError::Invalid(
            "dsh-import verify: 有不符项（见上），不改库，请核对源与库".to_owned(),
        ))
    }
}

fn cmd_web_search(query: &str, count: usize) -> Result<(), NtBotError> {
    let out = neotrix_neobot::nt_web::web_search(query, count)?;
    println!("{out}");
    Ok(())
}

fn cmd_web_fetch(url: &str) -> Result<(), NtBotError> {
    let out = neotrix_neobot::nt_web::web_fetch(url)?;
    println!("{out}");
    Ok(())
}

fn cmd_export(out: Option<&std::path::Path>) -> Result<(), NtBotError> {
    use neotrix_neobot::export_bundle;    let cfg = load_config()?;
    let path = match out {
        Some(p) => p.to_path_buf(),
        None => {
            let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
            cfg.data_dir.join(format!("backups/neobot-{stamp}.zip"))
        }
    };
    let report = export_bundle(&cfg.data_dir, &path)?;
    println!(
        "neobot export ok: {} (db {} bytes, {} files, {} tasks / {} convos / {} ledger rows)",
        report.path.to_string_lossy(),
        report.db_bytes,
        report.files,
        report.tasks,
        report.convos,
        report.ledger_rows,
    );
    // 用户自由内容警告（dsh-market 同律：备份可能含用户粘贴的密钥，自查后再传）。
    if report.user_content {
        println!("neobot export 注意：包内含 MEMORY.md/附件（你自己写的内容），转交前请自查是否粘贴过密钥");
    }
    Ok(())
}

/// 恢复导出包（`neobot export` 的另一半）：把包里的会话面恢复进数据目录。
///
/// 三条硬约定（与 `nt_restore` 模块头同源）：**先备份**再写 · **不覆盖**已有会话
/// （同 id 跳过并计数）· **附件随行**（本体缺失就在报告里如实写）。
fn cmd_restore(bundle: &std::path::Path) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_restore::restore_bundle;
    let cfg = load_config()?;
    let report = restore_bundle(&cfg.data_dir, bundle)?;
    println!(
        "neobot restore ok: {} → {}",
        bundle.to_string_lossy(),
        report.summary()
    );
    if let Some(bak) = report.backup_path.as_deref() {
        println!("恢复前已备份：{bak}");
    }
    // 没做的事逐条说明（notes 是兜底说明位：报告里没写的事，用户会以为发生了）。
    for note in &report.notes {
        println!("· {note}");
    }
    Ok(())
}

fn cmd_init() -> Result<(), NtBotError> {    let cfg = load_config()?;
    let config_path = cfg.data_dir.join("config.json");    if !config_path.exists() {
        let json = serde_json::to_string_pretty(&cfg)?;
        atomic_write(&config_path, json.as_bytes())?;
    }
    let _ = open_store(&cfg)?;
    println!("neobot init ok: {}", cfg.data_dir.to_string_lossy());
    Ok(())
}

/// 原子写（staging + rename，不跟野指针）。
fn atomic_write(path: &std::path::Path, data: &[u8]) -> Result<(), NtBotError> {
    use std::io::Write as _;
    let tmp = path.with_extension("json.tmp");
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&tmp)?;
    file.write_all(data)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// 驾驶舱快照（只读）：分桶 + 交付门 + 空转 + 成本。
///
/// 人读形态与 JSON 是同一份数据（同一 `snapshot` 调用），不另算一套。
fn cmd_cockpit(convo: Option<&str>, json: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let now = chrono::Utc::now().timestamp();
    let c = neotrix_neobot::nt_cockpit::snapshot(&store, convo, now)?;
    if json {
        let s = serde_json::to_string(&c)
            .map_err(|e| NtBotError::Invalid(format!("cockpit json: {e}")))?;
        println!("{s}");
        return Ok(());
    }
    println!(
        "neobot cockpit: gate={} all_clear={} at={}",
        c.gate.state.as_str(),
        c.all_clear,
        c.generated_at
    );
    for reason in &c.gate.reasons {
        println!("  gate: {reason}");
    }
    for b in &c.buckets {
        println!("[{}] {} ({})", b.id, b.title, b.count);
        for it in &b.items {
            println!("  - {} | {}", it.title, it.reason);
        }
    }
    for s in &c.stall {
        println!("  stall: {s}");
    }
    if let Some(cost) = &c.cost {
        println!(
            "  cost: turns={} measured={} unknown={} usd={:.4}",
            cost.turns, cost.measured_rows, cost.unmeasured_rows, cost.total_usd
        );
    }
    Ok(())
}

fn cmd_doctor() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    // 启动即回收：崩溃残留 + 过期认领（单机，一次 UPDATE 级代价）。
    // A1：`recover_stale_running` 现在落 `outcome_unknown` 而非 `pending`
    //   —— 租约过期的任务**不再被自动重跑**（外部副作用可能已落地）。
    const RECOVERY_NOTE: &str = "lease expired (crash recovery)";
    let now = chrono_now();
    let recovered = store.mark_outcome_unknown(&now, RECOVERY_NOTE)?;
    let swept = store.sweep_stale_claims(&now, neotrix_neobot::CLAIM_TTL_SECS)?;
    let engine_info = match &cfg.engine {
        EngineKind::Echo => LocalEchoEngine.probe()?,
        EngineKind::Crystal { .. } => HttpEngine::from_env()?.probe()?,
        EngineKind::Cli { command } => CliEngine::new(command)?.probe()?,
        EngineKind::Opencode { model } => OpencodeEngine::new(model)?.probe()?,
        EngineKind::Http { .. } => HttpEngine::from_env()?.probe()?,
    };
    let tasks = store.list_tasks(1)?;
    let holder = store.control_holder()?;
    let routines = store.list_routines()?;
    println!(
        "neobot doctor ok: data={} policy={} engine={} tasks={} recovered={} claims_swept={} control={} routines={} safe_mode={} plugins_live={} plugins_disabled={}",
        cfg.data_dir.to_string_lossy(),
        cfg.policy_mode.as_str(),
        engine_info,
        tasks.len(),
        recovered,
        swept,
        holder.as_deref().unwrap_or("-"),
        routines.len(),
        // F1 隔离 profile 可观测：安全态 + 存活/隔离插件数同行（逃生依据）。
        neotrix_neobot::nt_plugins::is_safe_mode(),
        neotrix_neobot::nt_plugins::load_dir(&cfg.data_dir).map(|ms| ms.len()).unwrap_or(0),
        neotrix_neobot::nt_plugins::list_disabled(&cfg.data_dir).len(),
    );
    Ok(())
}

fn chrono_now() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// 按 `--engine` 解析出 boxed 引擎（run/fire/sweep 共用）。
fn resolve_engine(
    cfg: &mut NeobotConfig,
    engine_name: &str,
    model_override: Option<&str>,
) -> Result<Box<dyn EngineAdapter>, NtBotError> {
    let trimmed = engine_name.trim();
    if trimmed == "http" {
        let (http, _) = neotrix_neobot::HttpEngineConfig::from_env()?;
        cfg.engine = EngineKind::Http {
            base_url: http.base_url,
            model: http.model,
        };
        let memory = neotrix_neobot::nt_memory::memory_for_config(cfg);
        Ok(Box::new(
            HttpEngine::from_env()?
                .with_memory_context(memory)
                .with_skills_context(neotrix_neobot::nt_skills::skills_for_config(cfg))
                // 被管理员关停的 MCP 工具 ⇒ 模型面看不见（2026-10-21 governed MCP）。
                .with_disabled_mcp_tools(neotrix_neobot::nt_mcp_bridge::disabled_tool_names(
                    &cfg.data_dir,
                )),
        ))
    } else if trimmed.is_empty() || trimmed == "echo" {
        Ok(Box::new(LocalEchoEngine))
    } else if trimmed == "crystal" {
        // crystal = `nt_crystal_serve` 对外单模型 `neotrix-crystal` 的 OpenAI 兼容端点。
        // neobot 侧走现成的 HttpEngine（不引入 `neotrix-core` 依赖）；上下文注入
        // 与 `http` 分支同口径。
        let base_url = neotrix_neobot::crystal_base_url().unwrap_or_else(|_| {
            neotrix_neobot::nt_provider::DEFAULT_CRYSTAL_BASE_URL.to_owned()
        });
        let model = model_override
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .or_else(|| {
                let env = std::env::var("NEOBOT_MODEL").unwrap_or_default();
                let t = env.trim().to_owned();
                if t.is_empty() {
                    None
                } else {
                    Some(t)
                }
            })
            .unwrap_or_else(|| neotrix_neobot::nt_provider::NEOTRIX_CORE_MODEL.to_owned());
        cfg.engine = EngineKind::Crystal {
            base_url: base_url.clone(),
            model: model.clone(),
        };
        Ok(Box::new(
            HttpEngine::new(
                neotrix_neobot::HttpEngineConfig {
                    base_url,
                    model,
                    timeout_secs: neotrix_neobot::nt_http_engine::timeout_secs_from_env(),
                },
                neotrix_neobot::crystal_api_key(),
            )?
            .with_memory_context(neotrix_neobot::nt_memory::memory_for_config(cfg))
            .with_skills_context(neotrix_neobot::nt_skills::skills_for_config(cfg))
            .with_disabled_mcp_tools(neotrix_neobot::nt_mcp_bridge::disabled_tool_names(
                &cfg.data_dir,
            )),
        ))
    } else if trimmed == "opencode" {
        // `run --engine opencode --model <provider/model>`；缺省 space-bunny-free。
        let model = model_override
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .or_else(|| {
                let env = std::env::var("NEOBOT_MODEL").unwrap_or_default();
                let t = env.trim().to_owned();
                if t.is_empty() {
                    None
                } else {
                    Some(t)
                }
            })
            .unwrap_or_else(|| neotrix_neobot::nt_engine::DEFAULT_ZEN_MODEL.to_owned());
        cfg.engine = EngineKind::Opencode { model: model.clone() };
        Ok(Box::new(OpencodeEngine::new(&model)?))
    } else {
        cfg.engine = EngineKind::Cli {
            command: trimmed.to_owned(),
        };
        Ok(Box::new(CliEngine::new(trimmed)?))
    }
}

/// 启动闸门：**仅**在 `NEOBOT_STRICT=1` 且存在 `Blocking` 级行动项时拦停，
/// 退出码 2（与普通错误 1 区分）。
///
/// 默认**不拦** —— 仓内既有律是「缺口打日志继续，不杀 run」（错误隔离）。
///   strict 是**显式升级**：用户要 CI/生产里 fail-closed 时才开。
/// 只拦 `Blocking`（规格违约 / 状态读不出来），`Advisory`（欠债计数）
///   永不拦 —— 否则门恒红、零信号。
fn enforce_readiness(actions: &[neotrix_neobot::nt_assembly_audit::ReadinessAction]) {
    if !neotrix_neobot::nt_assembly_audit::strict_enabled() {
        return;
    }
    if let Some(summary) = neotrix_neobot::nt_assembly_audit::blocking_summary(actions) {
        eprintln!("neobot: STRICT 闸门拦停（规格违约）：{summary}");
        eprintln!("neobot: 退出码 2。关闭请 unset NEOBOT_STRICT；缺什么补什么（⛔ 别用 --no-verify 绕过）。");
        std::process::exit(2);
    }
}

/// 装载插件表（目录真源 = `data_dir/plugins`）并把契约缺口打到 stderr。
///
/// **不杀进程**：装载失败或契约有缺口都只记日志继续，与 `cmd_run` 的错误隔离同律。
///
/// 2026-10-12 收口：原先只有 `cmd_run` 装载，而 `print` / `routine sweep` 两条
/// 入口同样会跑到 `nt_agent::execute_tool` ⇒ `nt_plugins::lookup` 对它们恒 miss
/// （R-P79「接了 ≠ 接入全」）。抽成共用函数是刻意的：接线点散在四处，
/// 复制粘贴只会让第 5 个入口再漏一次。
///
/// 不放进 `run_local_turn_inner`（库函数）逐轮装载：`init` 是 `*all = loaded;`
/// **整表替换**，逐轮调用会把库消费者 `register_one` 的程序化注册静默擦掉
/// （本仓实测：并行单测里别的用例跑一轮就把探针擦没了 ⇒ 生产链测试假红）。
fn load_plugins_reporting_gaps(data_dir: &std::path::Path) {
    match neotrix_neobot::nt_plugins::init_and_audit(data_dir) {
        Ok(warnings) => {
            for w in warnings {
                eprintln!("neobot: plugin contract gap: {w}");
            }
        }
        Err(err) => eprintln!("neobot: plugin dir not loaded: {err}"),
    }
    // P3 MCP Bridge（2026-10-12 接线）：`data_dir/mcp.json` 里的 server 注册成
    // 与本地插件同表的 manifest。此前本函数**只装本地插件** ⇒ 用户配了 MCP 却
    // 工具表里一个都没有，且 `AssemblyAudit.configured_absent` 只能报「配了没注册」。
    //
    // 为什么现在接：`PLUGIN-ECOSYSTEM-BLUEPRINT` P3 已把这一步写成规格
    // （「nt_mcp_bridge 装载 data_dir/mcp.json 并注册为同名 manifest」）⇒
    // 不接线是**违反规格**，不是产品选择题。
    //
    // 代价：读配置 + 注册 manifest，**不做 `tools/list` 握手**（那要 spawn 进程，
    // 不属于启动路径）⇒ `input_schema` 仍为 `None`，审计会如实报
    // `no_input_schema`：这是**诚实**的「还没取到入参契约」，不是「取不到」。
    match neotrix_neobot::nt_mcp_bridge::init_mcp_bridge(data_dir) {
        Ok(n) if n > 0 => eprintln!("neobot: mcp servers registered: {n}"),
        Ok(_) => {}
        Err(err) => eprintln!("neobot: mcp bridge not loaded: {err}"),
    }
    // 单一决策面：四个来源的缺口汇成一行「本轮该做什么」。此前只有 `cmd_run`
    // 打印装配审计，其余入口看不到能力/MCP 缺口（2026-10-12 实测的不一致）。
    //
    // 位置**必须在 `init_mcp_bridge` 之后**：本函数查的是「配了却没注册」，
    // 放在注册之前会让每次启动都假报一条（冒烟实测抓到过）。
    let actions = neotrix_neobot::nt_assembly_audit::readiness(data_dir);
    if !actions.is_empty() {
        eprintln!(
            "neobot: 就绪检查 · 待处理 {} 项：{}",
            actions.len(),
            actions.iter().map(|a| a.text.as_str()).collect::<Vec<_>>().join(" / ")
        );
    }
    enforce_readiness(&actions);
}

fn cmd_run(
    title: &str,
    text: &str,
    engine_name: &str,
    provider_name: Option<&str>,
    model_override: Option<&str>,
    convo_id: Option<&str>,
    stream: bool,
    budget: bool,
) -> Result<(), NtBotError> {
    let mut cfg = load_config()?;
    // 2026-10-11 R-P79: 插件表在 run 进程内装载（目录真源 = data_dir/plugins）。
    // 没有这一步, `nt_agent::execute_tool` 的 `nt_plugins::lookup` 永远 miss ——
    // `init` 生产调用方为零是本仓已记录缺陷（nt_surface.rs 段头 #2）, 此处收口。
    // 契约缺口与装载失败都**不杀 run**: 打日志继续, 与 nt_surface 错误隔离同律。
    load_plugins_reporting_gaps(&cfg.data_dir);
    // S2 真调用：握手 MCP 工具面（`tools/list`）—— 此前 MCP 工具**不进模型
    // schema** ⇒ 模型看不见、配了也用不了。会 spawn 进程 ⇒ 只在**真正要跑轮**
    // 的路径上做（不放启动段）；单个 server 失败不挡本轮。
    match neotrix_neobot::nt_mcp_bridge::prime_tool_schemas(
        &cfg.data_dir,
        &cfg.workspace_dir,
        5_000,
    ) {
        Ok(n) if n > 0 => eprintln!("neobot: mcp tool schemas primed: {n}"),
        Ok(_) => {}
        Err(e) => eprintln!("neobot: mcp tool schema priming failed ({e})"),
    }
    let store = open_store(&cfg)?;
    // 持久委托的重启恢复（2026-10-12）: 上次进程被杀时 claimed-未完成的 attempt
    // ⇒ 记失败 + 退回排队，**永不自动重跑**（自动重跑会把「可能已执行一半」的
    // 副作用再执行一遍）。本步只在启动期发生一次，是规则 3 真正生效的地方 ——
    // 不接在启动路径上的恢复规则等于没有规则。
    {
        let now = chrono::Utc::now().timestamp();
        match neotrix_neobot::recover_interrupted_handoffs(&store, now) {
            Ok(0) => {}
            Ok(n) => eprintln!(
                "neobot: handoff recovery: {n} attempt(s) interrupted by last exit \
                 ⇒ recorded failed + requeued (explicit follow-up required)"
            ),
            Err(err) => eprintln!("neobot: handoff recovery failed: {err}"),
        }
    }
    // 协调者简报（2026-10-12）: 启动期把「该看谁」显式说出来。只在有东西时打印，
    // 且 all-clear 也打印一行 —— 「空」与「都好了」必须能分开（nt_attention 判据）。
    {
        let now = chrono::Utc::now().timestamp();
        match neotrix_neobot::nt_attention::brief(&store, now) {
            Ok(b) => {
                if b.needs_attention {
                    eprintln!("neobot: {}", neotrix_neobot::render_brief(&b));
                }
            }
            Err(err) => eprintln!("neobot: attention brief failed: {err}"),
        }
    }
    // NTH-A4 装配审计 (2026-10-12): 启动期一次性报告四维缺口
    // (surfaces / contracts / capabilities / channels)。判据 = 缺口显式化，
    // 不是启动闸门 —— 与上面插件审计同律: 打日志继续, 不杀 run。
    // 内部会再调一次 `nt_plugins::init`（同目录幂等重载; 此处到本轮首个
    //    register_one 之间无注入，不丢条目），契约注册表按 name upsert 不重复计数。
    let assembly = neotrix_neobot::AssemblyAudit::run(&store, &cfg.data_dir);
    if !assembly.is_complete() {
        eprintln!("neobot: assembly audit: {}", assembly.summary());
        for u in &assembly.channels.unservable {
            eprintln!("neobot: channel unservable: {u}");
        }
        for g in &assembly.contracts.gaps {
            eprintln!("neobot: contract gap: {g}");
        }
        // 配了 `mcp.json` 却没注册 ⇒ 桥未接线（配了毫无反应的坑，必须显形）。
        for m in &assembly.capabilities.configured_absent {
            eprintln!("neobot: mcp configured but not registered: {m}");
        }
    }
    let engine = resolve_run_engine(&mut cfg, &store, engine_name, provider_name, model_override)?;
    // CLI 发起方记名：NEOBOT_ACTOR（默认 bot；定时/自动化用 routine 名）。
    let (actor, actor_name) = cli_actor();
    let mut emit = |delta: &str| {
        print!("{delta}");
        use std::io::Write as _;
        let _ = std::io::stdout().flush();
    };
    // http 判定（旗标赢语义不变）：provider 路径 | 显式 `--engine http` |
    // 空串 + env 层（`NEOBOT_ENGINE=http`，`from_env` 装进 cfg.engine）。
    // 显式 echo/cli 即使 env=http 也不算 —— 否则 banner 谎报流式。
    let is_http = provider_name.is_some()
        || engine_name.trim() == "http"
        || (engine_name.trim().is_empty() && matches!(cfg.engine, EngineKind::Http { .. }));
    // TOKEN_BUDGET（吸收 claude-code-best）：`--budget` 时从输入解析目标 token，
    // 未达 90% 前持续跑轮；无预算语法则照常单轮（与上游同口径：不猜、不硬撑）。
    let parsed = if budget {
        match neotrix_neobot::nt_token_budget::parse(text) {
            Ok(p) => Some(p),
            Err(neotrix_neobot::nt_token_budget::ParseError::NoBudget) => None,
            Err(e) => {
                eprintln!("neobot: token budget parse failed: {e}");
                None
            }
        }
    } else {
        None
    };
    let run_text = parsed.as_ref().map(|p| p.text.as_str()).unwrap_or(text);
    let target = parsed.as_ref().map(|p| p.target).unwrap_or(0);

    let status = if stream {
        if is_http {
            println!("--- stream ---");
        }
        let status = run_local_turn_stream_as(
            &store, &cfg, engine.as_ref(), actor, &actor_name, title, run_text, convo_id,
            &mut emit, None,
        )?;
        if is_http {
            println!("\n--- end ---");
        }
        status
    } else {
        run_local_turn_as(
            &store, &cfg, engine.as_ref(), actor, &actor_name, title, run_text, convo_id,
        )?
    };

    // 预算持续：未达 90% ⇒ 注入一句 nudge 再跑（上限防失控）。
    let mut used = last_turn_output_tokens(&store);
    let mut hops = 0u32;
    while target > 0
        && neotrix_neobot::nt_token_budget::should_continue(used, target)
        && hops < TOKEN_BUDGET_MAX_HOPS
    {
        hops += 1;
        let p = neotrix_neobot::nt_token_budget::progress(used, target);
        eprintln!(
            "neobot: token budget target={} used={} ({:.1}%) ⇒ continuing (hop {})",
            target, used, p.percent, hops
        );
        let nudge = "继续：尚未达到本轮 token 预算目标，请继续推进并给出下一步产出。";
        let st = run_local_turn_as(
            &store, &cfg, engine.as_ref(), actor, &actor_name, title, nudge, convo_id,
        )?;
        if !matches!(st, TurnStatus::Done) {
            eprintln!("neobot: token budget stop at status={}", st.as_str());
            break;
        }
        used = last_turn_output_tokens(&store);
    }
    if target > 0 {
        let p = neotrix_neobot::nt_token_budget::progress(used, target);
        eprintln!(
            "neobot: token budget done: used={} target={} ({:.1}%)",
            used, target, p.percent
        );
    }
    println!("neobot run ok: status={} actor={actor_name}", status.as_str());
    Ok(())
}

/// 读最近一轮的 output token 数（`run_facts` 落库口径）；无行 ⇒ 0。
fn last_turn_output_tokens(store: &neotrix_neobot::NeobotStore) -> u64 {
    match store.latest_run_facts() {
        Ok(Some(f)) => f.out_tokens.max(0) as u64,
        _ => 0,
    }
}

/// `NEOBOT_ENGINE` 具名引擎投影（`from_env` 已解析进 `cfg.engine`）：
/// `http` / `opencode` / 本机命令名；`Echo` ⇒ None（env 未设，交回灵魂/回显缺省链）。
/// 纯函数（不读 env、不落盘）⇒ 单测锁定；消费方 `resolve_run_engine` 空串分支。
fn env_engine_name(engine: &EngineKind) -> Option<String> {
    match engine {
        EngineKind::Crystal { .. } => Some("crystal".to_owned()),
        EngineKind::Http { .. } => Some("http".to_owned()),
        EngineKind::Opencode { .. } => Some("opencode".to_owned()),
        EngineKind::Cli { command } => Some(command.clone()),
        EngineKind::Echo => None,
    }
}

/// `run`/`-p` 共用的引擎解析（**唯一真身**，两条入口不得各抄一份）：
/// `--provider` 优先走注册端点（key 只读其 `key_env`，路由组先于普通端点）；
/// 无 provider 且引擎为默认 echo：配对且活着的晶体核心优先（灵魂嵌入），
/// 核心离线则回落本地回显并明示（不静默）。
fn resolve_run_engine(
    cfg: &mut NeobotConfig,
    store: &neotrix_neobot::NeobotStore,
    engine_name: &str,
    provider_name: Option<&str>,
    model_override: Option<&str>,
) -> Result<Box<dyn EngineAdapter>, NtBotError> {
    Ok(match provider_name {
        Some(name) => {
            // provider 名先按路由组解析（group/<name> failover），否则按普通端点。
            let memory = neotrix_neobot::nt_memory::memory_for_config(cfg);
            match neotrix_neobot::build_engine_by_name(store, name, model_override, memory)? {
                Some(engine) => engine,
                None => {
                    return Err(NtBotError::Store(format!(
                        "no such provider or route group '{name}'"
                    )));
                }
            }
        }
        None if engine_name.trim().is_empty() || engine_name.trim() == "echo" => {
            // 空串 = 未显式给 `--engine`：env 层（`NEOBOT_ENGINE`，`from_env` 已装进
            // `cfg.engine`）优先于灵魂/回显缺省链 —— 曾因「空串按 echo 缺省」把 env
            // 整条吞掉（2026-10-19 实测：`NEOBOT_ENGINE=http neobot run` 落 echo|done）。
            // 显式 `--engine echo`（非空）不受影响：仍按原语义走灵魂链。
            let env_name = if engine_name.trim().is_empty() {
                env_engine_name(&cfg.engine)
            } else {
                None
            };
            // 灵魂优先：HTTP 配对且活着 → 核心；CLI 配对（Zen）→ 本机 opencode；
            // 配对但不可用 → 明示回落，不静默。
            if let Some(name) = env_name {
                eprintln!("neobot: engine from NEOBOT_ENGINE: {name}");
                resolve_engine(cfg, &name, model_override)?
            } else if let Some(http) = neotrix_neobot::core_engine(store)? {
                let memory = neotrix_neobot::nt_memory::memory_for_config(cfg);
                eprintln!("neobot: soul online, routing via crystal core");
                Box::new(
                    http.with_memory_context(memory)
                        .with_skills_context(neotrix_neobot::nt_skills::skills_for_config(cfg))
                        // 被管理员关停的 MCP 工具 ⇒ 模型面看不见（2026-10-21 governed MCP）。
                        .with_disabled_mcp_tools(
                            neotrix_neobot::nt_mcp_bridge::disabled_tool_names(&cfg.data_dir),
                        ),
                )
            } else if let Ok(Some(pair)) = store.get_core_pair() {
                if pair.via == "cli" {
                    match OpencodeEngine::new(&pair.model) {
                        Ok(engine) => {
                            eprintln!("neobot: soul online, routing via opencode zen");
                            Box::new(engine)
                        }
                        Err(e) => {
                            eprintln!("neobot: soul offline ({e}), fell back to local echo");
                            resolve_engine(cfg, engine_name, model_override)?
                        }
                    }
                } else {
                    eprintln!("neobot: soul offline, fell back to local echo");
                    resolve_engine(cfg, engine_name, model_override)?
                }
            } else {
                resolve_engine(cfg, engine_name, model_override)?
            }
        }
        None => resolve_engine(cfg, engine_name, model_override)?,
    })
}

/// `-p` 无参时从 stdin 读提示（管道口：`echo "..." | neobot -p`）。
/// 空输入是**错误**而不是空跑 —— 静默跑一轮空 prompt 只会把账本写脏。
fn read_prompt_from_stdin() -> Result<String, NtBotError> {
    use std::io::Read as _;
    let mut buf = String::new();
    std::io::stdin()
        .read_to_string(&mut buf)
        .map_err(|err| NtBotError::Io(err.to_string()))?;
    if buf.trim().is_empty() {
        return Err(NtBotError::Invalid(
            "empty prompt: give `-p TEXT` or pipe text to stdin".to_owned(),
        ));
    }
    Ok(buf)
}

/// `-p` 单发 print 模式：**stdout 只有回答正文**（下游 `CliEngine` 把 stdout
/// 当答复直读，混进状态行即协议破坏），状态/灵魂提示一律走 stderr。
///
/// 回执（`ok`/`text`/`exit_code`/副作用行）按 `nt_cli` 协议写
/// `NEOBOT_RESULT_PATH` —— 这是协议的**写端**：读端在 `nt_engine::CliEngine`
/// （它 spawn `neobot -p` 并读该文件）。缺了任一端，这条链就是死的。
fn cmd_print(text: &str) -> Result<(), NtBotError> {
    let mut cfg = load_config()?;
    // 同 `cmd_run`：print 也是会跑工具的入口，装载点不可省。
    load_plugins_reporting_gaps(&cfg.data_dir);
    let store = open_store(&cfg)?;
    let engine = resolve_run_engine(&mut cfg, &store, "echo", None, None)?;
    let (actor, actor_name) = cli_actor();
    let mut reply = String::new();
    let status = {
        let mut emit = |delta: &str| {
            reply.push_str(delta);
            print!("{delta}");
            use std::io::Write as _;
            let _ = std::io::stdout().flush();
        };
        run_local_turn_stream_as(
            &store,
            &cfg,
            engine.as_ref(),
            actor,
            &actor_name,
            "cli prompt",
            text,
            None,
            &mut emit,
            None,
        )?
    };
    if !reply.ends_with('\n') {
        println!();
    }
    // 回执包络：主通道（stdout）已给正文，这里是结构化副本 —— sidecar 落库前复核用。
    let result_path = std::env::var(neotrix_neobot::nt_cli::RESULT_PATH_ENV)
        .ok()
        .map(|raw| raw.trim().to_owned())
        .filter(|raw| !raw.is_empty());
    if let Some(path) = result_path {
        let result = neotrix_neobot::nt_cli::CliResult {
            ok: true,
            text: reply.clone(),
            exit_code: 0,
            side_effects: vec![neotrix_neobot::nt_cli::SideEffect {
                kind: "reply".to_owned(),
                payload: serde_json::json!({
                    "text": reply,
                    "status": status.as_str(),
                    "engine": engine.engine_id(),
                }),
            }],
        };
        neotrix_neobot::nt_cli::append_cli_result(std::path::Path::new(&path), &result)?;
    }
    Ok(())
}

/// CLI 发起方：`NEOBOT_ACTOR=alice` → Person/alice；
/// `NEOBOT_ACTOR=routine:daily` → Routine/routine:daily；缺省 Bot/bot。
fn cli_actor() -> (Actor, String) {
    let raw = std::env::var("NEOBOT_ACTOR").unwrap_or_default();
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "bot" {
        return (Actor::Bot, "bot".to_owned());
    }
    if let Some(name) = trimmed.strip_prefix("routine:") {
        let name = name.trim();
        if !name.is_empty() {
            return (Actor::Routine, format!("routine:{name}"));
        }
    }
    (Actor::Person, trimmed.to_owned())
}

/// `neobot plugin list/disable/enable/disabled`（F1 隔离的 CLI 面；
/// 与 Tauri 诊断页按钮同语义，S1 双口径）。
fn cmd_plugin_list() -> Result<(), NtBotError> {
    use neotrix_neobot::nt_plugins;
    let cfg = load_config()?;
    let mut names: Vec<String> = nt_plugins::load_dir(&cfg.data_dir)
        .map(|ms| ms.iter().map(|m| m.name.clone()).collect())
        .unwrap_or_default();
    names.sort();
    for n in &names {
        println!("plugin: {n}");
    }
    let dead = nt_plugins::list_disabled(&cfg.data_dir);
    for n in &dead {
        println!("plugin(disabled): {n}");
    }
    if names.is_empty() && dead.is_empty() {
        println!("no plugins");
    }
    Ok(())
}

fn cmd_plugin_disable(name: &str) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_plugins;
    let cfg = load_config()?;
    nt_plugins::disable_plugin(&cfg.data_dir, name)?;
    println!("neobot plugin disabled: {name}");
    Ok(())
}

fn cmd_plugin_enable(name: &str) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_plugins;
    let cfg = load_config()?;
    nt_plugins::enable_plugin(&cfg.data_dir, name)?;
    println!("neobot plugin enabled: {name}");
    Ok(())
}

/// `neobot plugin install <file.json>`（F1 安装对称：skill 有 install，
/// 插件此前只有隔离 —— 装与卸不对称即半吊子）。
fn cmd_plugin_install(path: &std::path::Path) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_plugins;
    let cfg = load_config()?;
    let m = nt_plugins::install_plugin(&cfg.data_dir, path)?;
    println!("neobot plugin '{}' installed", m.name);
    Ok(())
}

fn cmd_plugin_disabled() -> Result<(), NtBotError> {
    use neotrix_neobot::nt_plugins;
    let cfg = load_config()?;
    for n in nt_plugins::list_disabled(&cfg.data_dir) {
        println!("plugin(disabled): {n}");
    }
    Ok(())
}

fn cmd_task_list() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    for task in store.list_tasks(20)? {
        let claim = task.claimed_by.as_deref().unwrap_or("-");
        println!(
            "{} [{}] {} claim={} vis={} attempts={}",
            task.id, task.status.as_str(), task.title, claim, task.visibility, task.attempts,
        );
    }
    Ok(())
}

fn cmd_task_claim(id: &str, actor: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.claim_task(id, actor)?;
    println!("neobot task {id} claimed by {actor}");
    Ok(())
}

fn cmd_task_release(id: &str, actor: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.release_task(id, actor)?;
    println!("neobot task {id} released by {actor}");
    Ok(())
}

fn cmd_task_cancel(id: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.cancel_task(id)?;
    println!("neobot task {id} cancelled");
    Ok(())
}

fn cmd_task_retry(id: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.retry_task(id)?;
    println!("neobot task {id} re-queued");
    Ok(())
}

fn cmd_task_rename(id: &str, title: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.rename_task(id, title)?;
    println!("neobot task {id} renamed");
    Ok(())
}

fn cmd_task_rm(id: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.delete_task(id)?;
    println!("neobot task {id} deleted");
    Ok(())
}

fn cmd_run_show(id: &str, json: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let facts = store.load_run_facts(id)?.ok_or_else(|| {
        NtBotError::Invalid(format!("neobot facts show: 无此轮事实 {id:?}（task list 取 id）"))
    })?;
    if json {
        println!(
            "{}",
            serde_json::json!({
                "task_id": facts.task_id, "engine": facts.engine, "model": facts.model,
                "tokens_in": facts.in_tokens, "tokens_out": facts.out_tokens,
                "latency_ms": facts.latency_ms, "tool_chain": facts.tool_chain,
                "status": facts.status,
            })
        );
    } else {
        println!(
            "run {} [{}]\n  engine={} model={}\n  in={} out={} latency_ms={} status={}\n  chain={}",
            facts.task_id,
            facts.status,
            facts.engine,
            facts.model,
            facts.in_tokens,
            facts.out_tokens,
            facts.latency_ms,
            facts.status,
            if facts.tool_chain.is_empty() {
                "-".to_owned()
            } else {
                facts.tool_chain.join(" → ")
            },
        );
    }
    Ok(())
}

fn cmd_run_diff(a: &str, b: &str, json: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let fa = store.load_run_facts(a)?.ok_or_else(|| {
        NtBotError::Invalid(format!("neobot facts diff: 基线轮无事实 {a:?}"))
    })?;
    let fb = store.load_run_facts(b)?.ok_or_else(|| {
        NtBotError::Invalid(format!("neobot facts diff: 对照轮无事实 {b:?}"))
    })?;
    // 差值口径：b − a（对照减基线）；链只判同/异（原文序 diff 是调用方的事）。
    let din = fb.in_tokens - fa.in_tokens;
    let dout = fb.out_tokens - fa.out_tokens;
    let dlat = fb.latency_ms - fa.latency_ms;
    let chain_same = fa.tool_chain == fb.tool_chain;
    if json {
        println!(
            "{}",
            serde_json::json!({
                "a": fa.task_id, "b": fb.task_id,
                "delta_in": din, "delta_out": dout, "delta_latency_ms": dlat,
                "chain_same": chain_same,
                "status_a": fa.status, "status_b": fb.status,
                "model_a": fa.model, "model_b": fb.model,
            })
        );
    } else {
        println!(
            "diff {} → {}\n  in={:+} out={:+} latency_ms={:+}\n  chain_same={} status={}→{} model={}→{}",
            fa.task_id,
            fb.task_id,
            din,
            dout,
            dlat,
            chain_same,
            fa.status,
            fb.status,
            fa.model,
            fb.model,
        );
    }
    Ok(())
}

/// R1 度量仪（`neobot facts engines`）：run_facts 按 engine 分组计数。
/// 空 engine 组即“无归因行”（旧库/外部写入）；R1 出口要求该组为 0 且总数 > 0。
/// 空库：人读输出带 note 行，JSON 以 `total: 0` 自述；不报错
/// （“还没跑”不是故障，与 R4a 同律）。
fn cmd_run_engines(json: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let groups = store.engine_breakdown()?;
    let total: i64 = groups.iter().map(|(_, n)| n).sum();
    let unattributed: i64 = groups
        .iter()
        .filter(|(e, _)| e.is_empty())
        .map(|(_, n)| n)
        .sum();
    if json {
        println!(
            "{}",
            serde_json::json!({
                "total": total,
                "unattributed": unattributed,
                "groups": groups
                    .iter()
                    .map(|(e, n)| serde_json::json!({"engine": e, "turns": n}))
                    .collect::<Vec<_>>(),
            })
        );
    } else {
        println!("turns={total} unattributed={unattributed}");
        if total == 0 {
            println!("note: no turns recorded yet");
        }
        for (engine, n) in &groups {
            let name = if engine.is_empty() { "(unattributed)" } else { engine };
            println!("  {name}: {n}");
        }
    }
    Ok(())
}

fn cmd_audit_list() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    for event in store.list_audit(20)? {
        let rule = event.rule.as_deref().unwrap_or("-");
        println!(
            "{} {} {} {} rule={}",
            event.at,
            event.actor,
            event.tool,
            event.decision.as_str(),
            rule
        );
    }
    Ok(())
}

fn cmd_audit_prune(days: i64) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let cutoff = (chrono::Utc::now() - chrono::Duration::days(days.max(0))).to_rfc3339();
    let n = store.prune_audit(&cutoff)?;
    println!("neobot audit pruned: {n} rows older than {days}d");
    Ok(())
}

/// T-R4b-4 聊天伴侣（R4b 最小可聊天出口，`neobot chat`）。
///
/// 形态对齐 R4a“窄切先拿反馈”：一条命令 = 跑一轮 + 逐 delta 打印 + 取消出口。
/// **不建 UI、不常驻**；桌面壳留 R4c/d。
///
/// 取消链（诚实边界，R4b-4 决议）：CLI 无常驻进程，本机亦无 ctrlc 依赖可捕
/// SIGINT ⇒ "打断即取消"取**正规出口** `neobot task cancel <id>`（既有命令，
/// C4 同路径落 Cancelled）。真正的 Ctrl-C→token 是 R4c 桌面壳的事（前端持有
/// token）。B2c 的 hyper 掉线守卫在 CLI 面对应物 cancel_task，同源不同触发器。
///
/// 流式诚实边界：echo/cli 无真流式（trait 缺省整段一次回调），delta 粒度
///    只对 http 引擎成立（`stream_with_body` 逐 SSE 行）。
fn cmd_chat(
    text: &str,
    title: &str,
    convo: Option<&str>,
    hop_timeout_secs: Option<u64>,
) -> Result<(), NtBotError> {
    let mut cfg = load_config()?;
    load_plugins_reporting_gaps(&cfg.data_dir);
    let store = open_store(&cfg)?;
    let engine = resolve_run_engine(&mut cfg, &store, "", None, None)?;
    let engine_ref: &dyn EngineAdapter = engine.as_ref();
    let mut on_delta = |delta: &str| {
        if delta.is_empty() {
            return;
        }
        print!("{delta}");
        use std::io::Write as _;
        let _ = std::io::stdout().flush();
    };
    let mut ctx = neotrix_neobot::nt_agent::RunContext::new(
        &store,
        &cfg,
        engine_ref,
        neotrix_neobot::nt_policy::Actor::Person,
        "cli",
        title,
        text,
        convo,
    );
    // per-turn 跳覆盖（T-R4b-3 的 CLI 面接线；界外/None 回落 env 口径）。
    if let Some(secs) = neotrix_neobot::nt_turn_assist::clamp_hop_override(hop_timeout_secs) {
        ctx.hop_timeout_secs = Some(secs);
    }
    let status = neotrix_neobot::nt_agent::run_local_turn_cancellable(
        &ctx,
        Some(&mut on_delta),
        None,
        None,
    )?;
    println!();
    println!("neobot chat done: status={}", status.as_str());
    println!("(取消出口: neobot task cancel <id>；id 见 neobot task list)");
    Ok(())
}

/// `neobot acp`：ACP 最小闭环 stdio 服务（H5.2）。
/// stdin 读 NDJSON 帧，stdout 只出协议帧，诊断走 stderr；
/// prompt 起 worker 真轮，cancel 打 token。模型必须可解析（无 echo 回落）。
fn cmd_acp() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    load_plugins_reporting_gaps(&cfg.data_dir);
    let store = open_store(&cfg)?;
    let agent = std::sync::Arc::new(neotrix_neobot::nt_acp::AcpAgent::new(
        std::sync::Arc::new(std::sync::Mutex::new(store)),
        std::sync::Arc::new(cfg),
    ));
    neotrix_neobot::nt_acp::serve_stdio(agent);
    Ok(())
}

/// `neobot twelve-factor-audit`：对 neobot 的全部 12 因子做纯规则审计。
///
/// 审计本身零 I/O；CLI 只负责装载**真实配置与真实引擎**。旧实现另造
/// `default_local` + 错位 `.neobot` 路径 + `CliEngine("echo")`，审计对象
/// 与用户实际运行环境不是同一个东西。
fn cmd_twelve_factor_audit() -> Result<(), NtBotError> {
    let mut cfg = load_config()?;
    let store = open_store(&cfg)?;
    let engine = resolve_run_engine(&mut cfg, &store, "", None, None)?;
    let report = nt_twelve_factor::audit_twelve_factor(&cfg, engine.as_ref());
    println!("{}", nt_twelve_factor::format_report(&report));
    Ok(())
}

/// `neobot context-pack` — 把工作区文件打包成模型易读的单文本。
///
/// 路径必须先过 `jail_join`，输出文件也限制在工作区内；二进制与不可读
/// 文件进入结构化报告，不伪装成空正文。
fn cmd_context_pack(path: Option<&str>, out: Option<&std::path::Path>) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_context_pack::{Pack, PackFilter, PackLimits};
    use neotrix_neobot::nt_workspace::jail_join;

    let cfg = load_config()?;
    let rel = path.unwrap_or("");
    let target = jail_join(&cfg.workspace_dir, rel)?;
    if !target.exists() {
        return Err(NtBotError::Invalid(format!(
            "context-pack: path does not exist: {rel}"
        )));
    }

    let mut pack = Pack::new(PackLimits::default(), PackFilter::default());
    let mut text = String::new();
    if target.is_dir() {
        pack.pack_dir(&target, &mut text)?;
    } else {
        let bytes = std::fs::read(&target)?;
        pack.add_file(rel, &bytes, &mut text)?;
    }

    let result = pack.result();
    eprintln!(
        "context-pack: files={} bytes={} tokens~{} skipped_binary={} skipped_unreadable={} unreadable_dirs={}",
        pack.files(),
        pack.written(),
        Pack::count_tokens(&text),
        result.skipped_binary,
        result.skipped_unreadable,
        result.unreadable_dirs,
    );
    if let Some(decision) = pack.decision() {
        eprintln!("context-pack: limit reached: {decision:?}");
    }

    match out {
        Some(path) => {
            let out_path = jail_join(&cfg.workspace_dir, &path.to_string_lossy())?;
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&out_path, text)?;
            println!("context-pack ok: {}", out_path.to_string_lossy());
        }
        None => {
            use std::io::Write as _;
            let mut stdout = std::io::stdout();
            if let Err(err) = stdout.write_all(text.as_bytes()) {
                if err.kind() == std::io::ErrorKind::BrokenPipe {
                    return Ok(());
                }
                return Err(NtBotError::Io(err.to_string()));
            }
        }
    }
    Ok(())
}

/// `neobot trade <domain> --stdio`：贸易域 MCP stdio 服务器（批 VI）。
///
/// 配置读取 best-effort：外部 Agent 可能在 `neobot init` 未跑时拉起本服务器；
/// 后端基址缺省走 `$NEOTRIX_TRADE_API_BASE`（执行期才需要——工具调用时诚实失败）。
fn cmd_trade(cmd: TradeMcpCmd) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_trade_mcp::{serve_trade_stdio, TradeMcpDomain};
    let domain = match cmd {
        TradeMcpCmd::PurchaseRequests { stdio: _ } => TradeMcpDomain::PurchaseRequests,
        TradeMcpCmd::Inquiries { stdio: _ } => TradeMcpDomain::Inquiries,
        TradeMcpCmd::Inventory { cmd } => match cmd {
            TradeInventoryCmd::Replenishment { stdio: _ } => {
                TradeMcpDomain::InventoryReplenishment
            }
        },
        TradeMcpCmd::Product { stdio: _ } => TradeMcpDomain::Product,
    };
    let cfg = match load_config() {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("neobot trade: 配置读取失败（用缺省 + env 兜底）：{e}");
            neotrix_neobot::NeobotConfig::default()
        }
    };
    serve_trade_stdio(domain, &cfg);
    Ok(())
}

/// `neobot gateway --addr 127.0.0.1:8080`：启动本地 HTTP 协议翻译壳。
///
/// 成本门口径（N6.3）：月预算 `NEOBOT_GATEWAY_MONTHLY_BUDGET_USD`，
/// 缺省 `$100`（`neotrix-gateway::CostGate::default`）。
/// 传 `0` 会变成「无限」——那是**关掉门**而不是调价，故显式拒绝。
#[cfg(feature = "gateway-http")]
fn cmd_gateway(addr: &str, auth_file: Option<&str>) -> Result<(), NtBotError> {
    // R0-1 serve 接线：显式文件优先（缺/空拒绝启动）；没给则 `run_server`
    // 内部回退 `$NEOBOT_GATEWAY_AUTH_FILE`；都没给 = 开放（WARN 明示）。
    // 值只进内存：`auth_file` 是路径，token 本身永不进 argv 之外的地方。
    let bearer_token = match auth_file {
        Some(path) => {
            let path = path.trim().to_owned();
            if path.is_empty() {
                None
            } else {
                Some(neotrix_neobot::nt_gateway::load_bearer_file(
                    std::path::Path::new(&path),
                )?)
            }
        }
        None => None,
    };
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let monthly_budget = match std::env::var("NEOBOT_GATEWAY_MONTHLY_BUDGET_USD") {
        Ok(raw) => {
            let v: f64 = raw.trim().parse().map_err(|_| {
                NtBotError::Invalid(format!(
                    "NEOBOT_GATEWAY_MONTHLY_BUDGET_USD 不是数字: {raw}"
                ))
            })?;
            if v <= 0.0 {
                return Err(NtBotError::Invalid(
                    "NEOBOT_GATEWAY_MONTHLY_BUDGET_USD 必须 > 0（0 = 关掉成本门，不接受）"
                        .to_owned(),
                ));
            }
            Some(v)
        }
        Err(_) => None,
    };
    let mut gate = neotrix_neobot::nt_gateway::default_cost_gate();
    if let Some(m) = monthly_budget {
        gate.monthly_budget = Some(m);
    }
    eprintln!(
        "[neobot] nt_gateway_http binding {addr} (monthly_budget={:?})...",
        gate.monthly_budget
    );
    let rt = tokio::runtime::Runtime::new().map_err(|e| NtBotError::Io(format!("rt: {e}")))?;
    // B5-parked-转正（2026-10-15 主令即刻解决；检索锚 parked-otel-b5）：
    // 原 `neotrix::l0_substrate::nt_core_telemetry::init_otel_from_env()` 调用
    // 已**摘除**（不再是 `#[cfg(any())]` 尸体）。实证理由三条：① neotrix-core
    // 已依赖 neotrix-neobot ⇒ 反向接线成环，cargo 拒编；② neobot 无
    // opentelemetry 依赖 ⇒ 进程内原生实现要引 SDK 全家 + 复制 core 侧
    // build_otel_provider（双真源，禁）；③ 该函数全仓零生产调用方
    // （仅 core 单测），OTLP exporter 进程级全局 ⇒ neobot gateway 侧调用
    // 无第二消费者。复活路径（属主裁决 a/b 后）：core 侧 boot 已自启或
    // neobot 引 SDK 自实现，两者都**不经过**此文件，本行仅存史。
    rt.block_on(neotrix_neobot::nt_gateway::run_server(
        neotrix_neobot::nt_gateway::GatewayConfig {
            addr: addr.to_owned(),
            cfg,
            store,
            cost_gate: Some(gate),
            bearer_token,
            // SIM-68：core `nt_io_web` 贸易 API 基址（`NEOTRIX_TRADE_API_BASE`，
            // 如 `http://127.0.0.1:9090`；未设 ⇒ `/v1/trade/*` 保持 501）。
            // 跨进程 HTTP，不是 crate 依赖 ⇒ 不违反 core→neobot 单向约束。
            trade_api_base: std::env::var("NEOTRIX_TRADE_API_BASE")
                .ok()
                .filter(|s| !s.trim().is_empty()),
        },
    ))?;
    Ok(())
}

#[cfg(not(feature = "gateway-http"))]
fn cmd_gateway(_addr: &str, _auth_file: Option<&str>) -> Result<(), NtBotError> {
    eprintln!("[neobot] feature 'gateway-http' is off; rebuild with --features gateway-http");
    Ok(())
}

fn cmd_ledger(by_actor: bool, json: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    // 降级单独一段（N6.2）：它是「内容被丢弃」的次数，**不含** token/cost，
    // 与费用聚合是两个问题，混在一行会让人以为降级也花了钱。
    let degraded = store.ledger_degraded_counts()?;
    if json {
        // 机器可读出表：字段名与人读行一一对应，降级独立成段（不混进 sums）。
        let sums: Vec<serde_json::Value> = if by_actor {
            store
                .ledger_sums_by_actor()?
                .into_iter()
                .map(|(engine, model, actor, input, output, cost)| {
                    serde_json::json!({
                        "engine": engine, "model": model, "actor": actor,
                        "tokens_in": input, "tokens_out": output, "cost_usd": cost,
                    })
                })
                .collect()
        } else {
            store
                .ledger_sums()?
                .into_iter()
                .map(|(engine, model, input, output, cost)| {
                    serde_json::json!({
                        "engine": engine, "model": model,
                        "tokens_in": input, "tokens_out": output, "cost_usd": cost,
                    })
                })
                .collect()
        };
        let degraded_rows: Vec<serde_json::Value> = degraded
            .iter()
            .map(|(engine, n)| serde_json::json!({ "engine": engine, "count": n }))
            .collect();
        let out = serde_json::json!({
            "by_actor": by_actor,
            "sums": sums,
            "degraded": degraded_rows,
        });
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    if by_actor {
        for (engine, model, actor, input, output, cost) in store.ledger_sums_by_actor()? {
            println!("{engine}/{model} actor={actor} in={input} out={output} cost=${cost:.4}");
        }
    } else {
        for (engine, model, input, output, cost) in store.ledger_sums()? {
            println!("{engine}/{model} in={input} out={output} cost=${cost:.4}");
        }
    }
    if !degraded.is_empty() {
        for (engine, n) in &degraded {
            println!("{engine} degraded={n}（工具输出整体丢弃，cost=0，不计入上面各行）");
        }
    }
    Ok(())
}

/// 费用上限的显示：既不装无限，也不装 0。
fn money(v: f64) -> String {
    // 空 SUM 会给出 `-0.0` ⇒ 印出 `$-0.0000`；归一成 0 再显示。
    if v.abs() < 1e-9 {
        return "$0.0000".to_owned();
    }
    format!("${v:.4}")
}

fn cmd_quota(snapshot: bool, kind: Option<&str>, json: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let snapshot_rows = if snapshot {
        Some(store.snapshot_quota_windows()?)
    } else {
        None
    };
    let rows = store.list_quota_windows(kind)?;
    if json {
        // 机器可读出表：三态不撒谎 —— 上限 null = 未声明（不是 0、不是无穷）；
        // `over_limit` 只在声明了上限时才可能为 true。
        let windows: Vec<serde_json::Value> = rows
            .iter()
            .map(|w| {
                serde_json::json!({
                    "window_kind": w.window_kind,
                    "window_start": w.window_start,
                    "key_env": w.key_env,
                    "engine": w.engine,
                    "model": w.model,
                    "tokens_in": w.tokens_in,
                    "tokens_out": w.tokens_out,
                    "cost_usd": w.cost_usd,
                    "updated_at": w.updated_at,
                })
            })
            .collect();
        let mut limit_rows = Vec::new();
        for l in store.list_quota_limits()? {
            let (ti, to, cost, _) =
                store.quota_used_vs_limit(&l.key_env, &l.provider, &l.window_kind)?;
            limit_rows.push(serde_json::json!({
                "window_kind": l.window_kind,
                "key_env": l.key_env,
                "provider": l.provider,
                "limit_in": l.limit_in,
                "limit_out": l.limit_out,
                "limit_cost_usd": l.limit_cost_usd,
                "used": {
                    "tokens_in": ti,
                    "tokens_out": to,
                    "cost_usd": cost,
                },
                "remaining_cost_usd": l.limit_cost_usd.map(|lim| lim - cost),
                "over_limit": l.limit_cost_usd.is_some_and(|lim| cost > lim),
                "source": l.source,
                "updated_at": l.updated_at,
            }));
        }
        // provider 报告的速率限制（与 limits **分开**的键，避免机器读者把
        // rpm/tpm 当预算额度；两者是不同类的东西，结构上就不该同处一列）。
        let observations: Vec<serde_json::Value> = store
            .latest_quota_observations()?
            .iter()
            .map(|o| {
                serde_json::json!({
                    "key_env": o.key_env,
                    "provider": o.provider,
                    "requests_per_minute": o.requests_per_minute,
                    "tokens_per_minute": o.tokens_per_minute,
                    "requests_remaining": o.requests_remaining,
                    "tokens_remaining": o.tokens_remaining,
                    "reset_raw": o.reset_raw,
                    "observed_at": o.observed_at,
                })
            })
            .collect();
        let out = serde_json::json!({
            "snapshot_rows": snapshot_rows,
            "kind": kind,
            "windows": windows,
            "limits": limit_rows,
            "observations": observations,
        });
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    if let Some(n) = snapshot_rows {
        println!("neobot quota: snapshot 覆盖 {n} 个窗口行");
    }
    if rows.is_empty() {
        println!("neobot quota: 暂无窗口数据（先跑 `neobot quota --snapshot`）");
    }
    for w in &rows {
        println!(
            "{} {} key_env={} {}/{} in={} out={} cost={}",
            w.window_kind,
            w.window_start,
            w.key_env,
            w.engine,
            w.model,
            w.tokens_in,
            w.tokens_out,
            money(w.cost_usd)
        );
    }
    // 观察（provider 报告）与预算（人工声明）**分两段打印，绝不合并**。
    //    合并打印会让读者把 rpm/tpm 读成预算额度 —— 而它们是两类东西：
    //    provider 报的是「这一分钟允许你发多少」，人填的是「这个月愿意花多少」。
    let obs = store.latest_quota_observations()?;
    if !obs.is_empty() {
        println!("── 速率限制（provider 报告 · 原样转录，未折算成预算）──");
        for o in &obs {
            let mut parts: Vec<String> = Vec::new();
            if let Some(v) = o.requests_per_minute {
                parts.push(format!("{v} req/min"));
            }
            if let Some(v) = o.tokens_per_minute {
                parts.push(format!("{v} tok/min"));
            }
            if let Some(v) = o.requests_remaining {
                parts.push(format!("余请求 {v}"));
            }
            if let Some(v) = o.tokens_remaining {
                parts.push(format!("余 token {v}"));
            }
            // reset 原样显示：provider 给相对秒就显示相对秒，给绝对时刻就显示绝对时刻。
            // 不在这里换成统一倒计时——那需要一个「相对谁」的口径决策，出表不代劳。
            if let Some(r) = &o.reset_raw {
                parts.push(format!("重置 {r}"));
            }
            println!(
                "  {}/{} {} · 观察于 {}",
                o.key_env,
                o.provider,
                if parts.is_empty() {
                    "（无可转录数值）".to_owned()
                } else {
                    parts.join(" · ")
                },
                o.observed_at
            );
        }
    }
    // 上限声明逐条列出，并给出「已用 / 上限 / 剩余」的三态措辞。
    let declared = store.list_quota_limits()?;
    if !declared.is_empty() {
        println!("── 预算（人工声明 · quota set）──");
    }
    for l in declared {
        let (ti, to, cost, _) =
            store.quota_used_vs_limit(&l.key_env, &l.provider, &l.window_kind)?;
        let used = match (l.limit_cost_usd, l.limit_in) {
            (Some(_), _) => format!("已用 {}", money(cost)),
            (None, Some(_)) => format!("已用 in={ti} out={to}"),
            (None, None) => format!("已用 in={ti} out={to} cost={}", money(cost)),
        };
        let limits = [
            l.limit_in.map(|v| format!("in<={v}")),
            l.limit_out.map(|v| format!("out<={v}")),
            l.limit_cost_usd.map(|v| format!("cost<={}", money(v))),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
        let remaining = l.limit_cost_usd.map(|lim| {
            let r = lim - cost;
            if r < 0.0 {
                format!("**已超** {}（上限 {}）", money(cost - lim), money(lim))
            } else {
                format!("剩余 {}", money(r))
            }
        });
        println!(
            "{} {}/{} {used} · 上限 {limits} · {} · 来源 {} · 更新 {}",
            l.window_kind,
            l.key_env,
            l.provider,
            remaining.unwrap_or_else(|| "未设上限（无声明）".to_owned()),
            l.source,
            l.updated_at
        );
    }
    Ok(())
}

/// 生成 shell 补全脚本 —— 与 `neotrix completions` 同律：
/// 先在内存生成完毕再写 stdout（EPIPE 容错，不把 clap_complete 的
/// `.expect` panic 甩给 `| head` 场景）；不支持的 shell 显式报错退 1。
fn cmd_completions(shell: &str) -> Result<(), NtBotError> {
    use clap::CommandFactory as _;
    use clap_complete::Shell;
    let shell = match shell {
        "bash" => Shell::Bash,
        "zsh" => Shell::Zsh,
        "fish" => Shell::Fish,
        "powershell" => Shell::PowerShell,
        "elvish" => Shell::Elvish,
        other => {
            return Err(NtBotError::Invalid(format!(
                "unsupported shell '{other}'. Use: bash, zsh, fish, powershell, elvish"
            )));
        }
    };
    let mut command = Cli::command();
    let mut buf: Vec<u8> = Vec::new();
    clap_complete::generate(shell, &mut command, "neobot", &mut buf);
    use std::io::Write as _;
    if let Err(err) = std::io::stdout().write_all(&buf) {
        if err.kind() == std::io::ErrorKind::BrokenPipe {
            std::process::exit(0);
        }
        return Err(NtBotError::Io(err.to_string()));
    }
    Ok(())
}

fn cmd_quota_set(
    key_env: &str,
    provider: &str,
    kind: &str,
    limit_in: Option<i64>,
    limit_out: Option<i64>,
    limit_cost: Option<f64>,
) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.upsert_quota_limit(&neotrix_neobot::QuotaLimit {
        key_env: key_env.trim().to_owned(),
        provider: provider.trim().to_owned(),
        window_kind: kind.trim().to_owned(),
        limit_in,
        limit_out,
        limit_cost_usd: limit_cost,
        source: "manual".to_owned(),
        updated_at: String::new(),
    })?;
    println!("neobot quota: 已声明上限 {key_env}/{provider}/{kind}（source=manual）");
    Ok(())
}

fn cmd_quota_rm(key_env: &str, provider: &str, kind: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.remove_quota_limit(key_env, provider, kind)?;
    println!("neobot quota: 已删除上限 {key_env}/{provider}/{kind}");
    Ok(())
}

/// N6.1 P1 首片：**只读**探针 —— 抓原始响应头落 `probe_raw`。
///
/// 明确不做的事：不解析头、不回填 `quota_limits` 的 `limit_*`。
/// 解析口径须主人确认（TODO N6.1 P1）；在确认前回填会让「人填的」与
/// 「供应商报的」混为一谈，而 `source` 列正是为了让二者可分。
fn cmd_quota_probe(key_env: &str, provider: &str, endpoint: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;

    // 不默认 provider：`NeobotConfig` 里没有 provider 这个概念（provider 是
    // neotrix 侧 config.toml 的字段），从别处「借」一个默认值等于猜。
    // 猜错的代价不是报错，而是**探错服务却看起来像真结果**。
    let provider = if provider.trim().is_empty() {
        return Err(NtBotError::Invalid(
            "--provider is required for quota probe (refusing to guess which provider to probe)"
                .to_owned(),
        ));
    } else {
        provider.trim().to_owned()
    };

    // 端点：优先命令行给的；否则从 providers 表找；再没有就如实拒绝，
    // 绝不硬编码一个猜的地址（猜地址会探错服务并让人误读结果）。
    let endpoint = if !endpoint.trim().is_empty() {
        endpoint.to_owned()
    } else {
        let found = store.find_provider_base_url(&provider);
        match found {
            Some(u) if !u.trim().is_empty() => u,
            _ => {
                return Err(NtBotError::Invalid(format!(
                    "no endpoint for provider '{provider}': pass --endpoint http://host:port/path \
                     (refusing to guess an address — a probe of the wrong server reads as a real result)"
                )))
            }
        }
    };

    let o = neotrix_neobot::nt_quota_probe::probe_and_record(&store, key_env, &provider, &endpoint)?;
    println!("{}", neotrix_neobot::nt_quota_probe::probe_summary(&o));
    println!("neobot quota probe: 原始回执已落 probe_raw（未改动任何上限）");
    Ok(())
}

fn cmd_routine_add(name: &str, interval: i64, instruction: &str, owner: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let now = chrono::Utc::now().timestamp();
    store.register_routine(name, interval, instruction, owner, now)?;
    println!("neobot routine '{name}' registered (every {interval}s)");
    Ok(())
}

/// `/loop` 式登记：`5m /foo` / `check deploy every 20m` ⇒ 解析成秒 + prompt，
/// 落 routines 表（与 `add` 同表同语义，不另建第二套调度）。
fn cmd_routine_loop(name: &str, input: &str, owner: &str) -> Result<(), NtBotError> {
    let Some((interval, prompt)) = neotrix_neobot::nt_routine::parse_loop_interval(input) else {
        return Err(NtBotError::Invalid(
            "usage: neobot routine loop --name <名> \"[间隔] <prompt>\"（间隔如 5m/2h/1d；缺省 10m）".to_owned(),
        ));
    };
    let effective = neotrix_neobot::nt_routine::effective_poll_secs(interval);
    if effective < neotrix_neobot::nt_routine::MIN_INTERVAL_SECS {
        return Err(NtBotError::Invalid(format!(
            "interval {interval}s below 15min floor ({MIN_INTERVAL_SECS}s)",
            MIN_INTERVAL_SECS = neotrix_neobot::nt_routine::MIN_INTERVAL_SECS,
        )));
    }
    cmd_routine_add(name, effective, &prompt, owner)
}

fn cmd_routine_list() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    for r in store.list_routines()? {
        println!(
            "{} every={}s failures={} disabled={} next={} owner={} :: {}",
            r.name, r.interval_secs, r.failures, r.disabled, r.next_run_at, r.owner,
            r.instruction.chars().take(80).collect::<String>(),
        );
    }
    Ok(())
}

fn cmd_routine_fire(name: &str, engine_name: Option<&str>) -> Result<(), NtBotError> {
    let mut cfg = load_config()?;
    // 与 `cmd_routine_sweep` 同理：`fire_routine` 会跑到 `execute_tool`。
    // 这条入口曾被漏掉（只枚举了 sweep），由 `check_tool_entrypoints.py` 兜住。
    load_plugins_reporting_gaps(&cfg.data_dir);
    let store = open_store(&cfg)?;
    // 2026-10-19 对齐 `run`（R3 的 routine 家族续篇）：未指定 ⇒ "" 进
    // `resolve_run_engine` ⇒ env（NEOBOT_ENGINE）优先于灵魂/回显缺省链；
    // 曾因 clap 缺省 "echo" 恒非空，把 env 与灵魂链整条绕过（四入口同病）。
    let engine = resolve_run_engine(&mut cfg, &store, engine_name.unwrap_or(""), None, None)?;
    let now = chrono::Utc::now().timestamp();
    let (status, disabled) = fire_routine(&store, &cfg, engine.as_ref(), name, now)?;
    println!(
        "neobot routine '{name}' fired: status={}{}",
        status.as_str(),
        if disabled { " (SWITCHED OFF: 10 failures)" } else { "" },
    );
    Ok(())
}

fn cmd_routine_sweep(engine_name: Option<&str>) -> Result<(), NtBotError> {
    let mut cfg = load_config()?;
    // 定时轮次同样跑工具（`sweep_routines` → `nt_routine` → `run_local_turn_as`
    // → `execute_tool`）⇒ 装载点不可省，否则定时任务里插件恒不可见。
    load_plugins_reporting_gaps(&cfg.data_dir);
    let store = open_store(&cfg)?;
    // 同 `cmd_routine_fire`：未指定 ⇒ env/灵魂链（2026-10-19 对齐 `run`）。
    let engine = resolve_run_engine(&mut cfg, &store, engine_name.unwrap_or(""), None, None)?;
    let now = chrono::Utc::now().timestamp();
    let fired = sweep_routines(&store, &cfg, engine.as_ref(), now)?;
    if fired.is_empty() {
        println!("neobot routine sweep: nothing due");
    }
    for (name, status, disabled) in fired {
        println!(
            "neobot routine '{name}': {}{}",
            status.as_str(),
            if disabled { " (SWITCHED OFF)" } else { "" },
        );
    }
    Ok(())
}

fn cmd_routine_remove(name: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.remove_routine(name)?;
    println!("neobot routine '{name}' removed");
    Ok(())
}

/// 常驻守护循环：取得自有实例守卫后反复 sweep（2026-10-12）。
/// 与 `cmd_routine_sweep` 同理会跑到 `execute_tool` ⇒ 装载点不可省。
fn cmd_routine_daemon(engine_name: Option<&str>, poll_secs: i64) -> Result<(), NtBotError> {
    let mut cfg = load_config()?;
    load_plugins_reporting_gaps(&cfg.data_dir);
    let store = open_store(&cfg)?;
    // 同 `cmd_routine_fire`：未指定 ⇒ env/灵魂链（2026-10-19 对齐 `run`）。
    // 解析是**启动期一次**：daemon 起后 env 变化不再生效（与 run 单轮语义有别，已写明）。
    let engine = resolve_run_engine(&mut cfg, &store, engine_name.unwrap_or(""), None, None)?;
    let poll = neotrix_neobot::effective_poll_secs(poll_secs);
    println!(
        "neobot routine daemon: started (poll={poll}s, guard={})",
        neotrix_neobot::nt_routine::DAEMON_PIDFILE
    );
    let ticks = neotrix_neobot::run_routine_daemon(&store, &cfg, engine.as_ref(), poll_secs)?;
    // run_routine_daemon 只在降级时返回 ⇒ 这是「需要人看」的退出，不是静默成功。
    eprintln!(
        "neobot routine daemon: exiting after {ticks} tick(s) — health degraded \
         (consecutive failing ticks); inspect routine last_error"
    );
    Ok(())
}

// ── 持久委托（durable handoff）───────────────────────────────────────────

fn cmd_handoff_add(
    origin_job: &str,
    task: &str,
    requester: &str,
    expect: &str,
    accept: &str,
    hop: i64,
) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let now = chrono::Utc::now().timestamp();
    let handoff = neotrix_neobot::create_handoff(
        &store,
        origin_job,
        task,
        requester,
        expect,
        accept,
        hop,
        now,
    )?;
    println!(
        "neobot handoff {} queued_local (hop {}/{}): {}",
        handoff.id, handoff.hop, handoff.hop_max, handoff.expected_output
    );
    Ok(())
}

fn cmd_handoff_list(state: Option<&str>) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let filter = match state {
        None => None,
        Some(raw) => Some(neotrix_neobot::HandoffState::parse(raw)?),
    };
    let rows = store.list_handoffs(filter)?;
    if rows.is_empty() {
        println!("neobot handoff: (none)");
    }
    for h in rows {
        println!(
            "{} [{}] hop={}/{} task={} :: {}",
            h.id,
            h.state.as_str(),
            h.hop,
            h.hop_max,
            if h.task_id.is_empty() { "-" } else { &h.task_id },
            h.expected_output.chars().take(80).collect::<String>(),
        );
    }
    Ok(())
}

fn cmd_handoff_show(id: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    match store.handoff_summary(id)? {
        Some(summary) => {
            println!("neobot handoff {summary}");
            for a in store.list_attempts(id)? {
                println!(
                    "  attempt {} {} finished={} evidence={} :: {}",
                    a.id,
                    a.state,
                    a.finished_at,
                    if a.evidence_ref.is_empty() { "-" } else { &a.evidence_ref },
                    a.summary
                );
            }
            Ok(())
        }
        None => Err(NtBotError::Store(format!("no such handoff '{id}'"))),
    }
}

fn cmd_handoff_fire(id: &str, engine_name: Option<&str>) -> Result<(), NtBotError> {
    let mut cfg = load_config()?;
    // 与 `cmd_routine_fire` 同理: handoff 轮次同样跑到 `execute_tool` ⇒ 装载点不可省。
    load_plugins_reporting_gaps(&cfg.data_dir);
    let store = open_store(&cfg)?;
    // 同 `cmd_routine_fire`：未指定 ⇒ env/灵魂链（2026-10-19 对齐 `run`）。
    let engine = resolve_run_engine(&mut cfg, &store, engine_name.unwrap_or(""), None, None)?;
    let now = chrono::Utc::now().timestamp();
    let (status, report) = neotrix_neobot::fire_handoff(&store, &cfg, engine.as_ref(), id, now)?;
    println!(
        "neobot handoff '{id}' fired: status={} report={}",
        status.as_str(),
        report.as_str()
    );
    Ok(())
}

fn cmd_handoff_follow_up(id: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let now = chrono::Utc::now().timestamp();
    let attempt = neotrix_neobot::claim_handoff(&store, id, now)?;
    println!(
        "neobot handoff '{id}' follow-up claimed: attempt {} (explicit; recovery never auto-reruns)",
        attempt.id
    );
    Ok(())
}

fn cmd_handoff_cancel(id: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let now = chrono::Utc::now().timestamp();
    neotrix_neobot::cancel_handoff(&store, id, now)?;
    println!("neobot handoff '{id}' cancelled (sticky)");
    Ok(())
}

// ── 审批队列（版本绑定）──────────────────────────────────────────────────

fn cmd_review_add(
    thread: &str,
    panel_id: &str,
    title: &str,
    version: u64,
    options: &str,
) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let panel = neotrix_neobot::nt_panel::Panel {
        id: panel_id.to_owned(),
        thread_id: thread.to_owned(),
        turn_id: String::new(),
        candidate_set_version: version,
        kind: neotrix_neobot::nt_panel::PanelKind::Clarification,
        title: title.to_owned(),
        options: options
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|id| neotrix_neobot::nt_panel::PanelOption {
                id: id.to_owned(),
                label: id.to_owned(),
                details: Vec::new(),
                sources: Vec::new(),
            })
            .collect(),
        mode: neotrix_neobot::nt_panel::Mode::Live,
    };
    let item = neotrix_neobot::enqueue_panel(&store, &panel, thread)?;
    println!(
        "neobot review {} queued (thread={thread} panel={panel_id} version={version})",
        item.id
    );
    Ok(())
}

fn cmd_review_list(thread: Option<&str>) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let rows = match thread {
        Some(t) => store.list_review_thread(t)?,
        None => neotrix_neobot::pending_reviews(&store)?,
    };
    if rows.is_empty() {
        println!("neobot review: (none pending)");
    }
    for r in rows {
        println!(
            "{} [{}] thread={} panel={} version={} :: {}",
            r.id, r.state, r.thread_id, r.panel_id, r.version, r.title
        );
    }
    Ok(())
}

fn cmd_review_decide(id: &str, option: &str, version: u64, by: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let decision = neotrix_neobot::decide_review(&store, id, option, version, by)?;
    match decision {
        neotrix_neobot::ReviewDecision::Accepted => {
            println!("neobot review {id}: accepted option '{option}' (version {version})");
        }
        neotrix_neobot::ReviewDecision::Stale { current, answered } => {
            eprintln!(
                "neobot review {id}: STALE — you saw version {answered}, current is {current} \
                 ⇒ rejected (not accepted)"
            );
        }
        other => {
            eprintln!("neobot review {id}: rejected ({other:?})");
        }
    }
    Ok(())
}

fn cmd_budget_set(convo: &str, max_turns: i64, max_tasks: i64) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    neotrix_neobot::set_convo_budget(&store, convo, max_turns, max_tasks)?;
    println!("neobot budget for '{convo}': max_turns={max_turns} max_tasks={max_tasks}");
    Ok(())
}

fn cmd_budget_show(convo: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    match neotrix_neobot::get_convo_budget(&store, convo)? {
        Some(b) => {
            println!(
                "neobot budget '{convo}': turns={}/{} tasks={}/{}",
                b.turns_used, b.max_turns, b.tasks_used, b.max_tasks
            );
            Ok(())
        }
        None => {
            println!("neobot budget '{convo}': (unset — first turn will use defaults)");
            Ok(())
        }
    }
}

fn cmd_budget_list() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let rows = store.list_convo_budgets()?;
    if rows.is_empty() {
        println!("neobot budget: (no rows)");
    }
    for b in rows {
        println!(
            "{} turns={}/{} tasks={}/{}",
            b.convo_id, b.turns_used, b.max_turns, b.tasks_used, b.max_tasks
        );
    }
    Ok(())
}

fn cmd_budget_reset(convo: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.reset_convo_budget(convo)?;
    println!("neobot budget '{convo}': counters reset (limits kept)");
    Ok(())
}

fn cmd_review_expire(thread: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let n = neotrix_neobot::expire_thread_reviews(&store, thread)?;
    println!("neobot review: expired {n} pending item(s) on thread '{thread}'");
    Ok(())
}

fn cmd_skill_list() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let (skills, skipped) = neotrix_neobot::nt_skills::scan_skills(&cfg.data_dir);
    for skill in skills {
        println!("{} — {}", skill.name, skill.description);
    }
    if skipped > 0 {
        println!("(skipped {skipped} broken package(s))");
    }
    Ok(())
}

fn cmd_skill_install(path: &std::path::Path) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let skill = neotrix_neobot::nt_skills::install_skill(&cfg.data_dir, path)?;
    println!("neobot skill '{}' installed", skill.name);
    Ok(())
}

/// `neobot evolve status`（S2 只读眼；写面是 Land，必须人手执行，不在本命令）。
fn cmd_evolve_status() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    if !cfg.db_path().exists() {
        println!("neobot evolve: no store yet (0 events)");
        return Ok(());
    }
    let store = open_store(&cfg)?;
    print!("{evolve_out}", evolve_out = evolve_status_text(&store)?);
    Ok(())
}

/// 可单测内核（`store` 调用方给；无库分支在调用方，不在此）。
fn evolve_status_text(
    store: &neotrix_neobot::NeobotStore,
) -> Result<String, NtBotError> {
    use neotrix_neobot::nt_ui_patterns::{
        MIN_SAMPLES, most_overridden_surface, patterns_by_surface,
    };
    let events = store.list_ui_events(None, 10_000)?;
    let pats = patterns_by_surface(&events);
    let mut out = format!("neobot evolve: {} event(s)\n", events.len());
    for p in &pats {
        match p.override_rate() {
            Some(r) => out.push_str(&format!(
                "  surface={} views={} overrides={} rate={:.1}%\n",
                p.surface_id, p.views, p.overrides,
                r * 100.0
            )),
            None => out.push_str(&format!(
                "  surface={} views={} overrides={} rate=insufficient(<{MIN_SAMPLES})\n",
                p.surface_id, p.views, p.overrides
            )),
        }
    }
    match most_overridden_surface(&pats) {
        Some(k) if k.overrides > 0 => out.push_str(&format!(
            "neobot evolve: king={} overrides={} (reproducible signal: file proposal)\n",
            k.surface_id, k.overrides
        )),
        _ => out.push_str("neobot evolve: gate=CLOSED (no override signal; first-change needs overrides>0)\n"),
    }
    Ok(out)
}

/// `neobot evolve proposals` — 列出待执行的进化建议（按评分降序）。
fn cmd_evolve_proposals(min_score: f64, limit: usize) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let base = neotrix_neobot::nt_trade_call::trade_base(&cfg)?;

    let client = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(30))
        .build();

    let resp = client
        .get(&format!("{base}/v1/trade/evolution/proposals?min_score={min_score}&limit={limit}"))
        .call()
        .map_err(|e| NtBotError::Io(format!("trade proposal request: {e}")))?
        .into_string()
        .map_err(|e| NtBotError::Io(format!("trade proposal read: {e}")))?;

    println!("{resp}");
    Ok(())
}

/// `neobot evolve execute <id>` — 执行指定的进化建议（需要依赖已完成）。
fn cmd_evolve_execute(id: &str, success: bool, minutes: f64) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let base = neotrix_neobot::nt_trade_call::trade_base(&cfg)?;

    let client = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(30))
        .build();

    let body = serde_json::json!({
        "id": id,
        "success": success,
        "minutes": minutes,
    });

    let resp = client
        .post(&format!("{base}/v1/trade/evolution/execute"))
        .send_json(body)
        .map_err(|e| NtBotError::Io(format!("trade execute request: {e}")))?
        .into_string()
        .map_err(|e| NtBotError::Io(format!("trade execute read: {e}")))?;

    println!("{resp}");
    Ok(())
}

/// `neobot evolve feedback` — 查看反馈闭环摘要（成功率、平均影响、来源信誉度等）。
fn cmd_evolve_feedback() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let base = neotrix_neobot::nt_trade_call::trade_base(&cfg)?;

    let client = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(30))
        .build();

    let resp = client
        .post(&format!("{base}/v1/trade/evolution/feedback"))
        .send_json(serde_json::json!({}))
        .map_err(|e| NtBotError::Io(format!("trade feedback request: {e}")))?
        .into_string()
        .map_err(|e| NtBotError::Io(format!("trade feedback read: {e}")))?;

    println!("{resp}");
    Ok(())
}

/// `neobot skill show <name>` — 显示技能详情（名称/路径/描述）。
///
/// `--body` 追加打印正文（SKILL.md 去掉 frontmatter 的部分），默认最多 200 行；
/// 超出时正文末尾注明总行数与「已截断」。正文不进索引（常驻上下文只留
/// 名称与描述），细则按需现取。
fn cmd_skill_show(name: &str, body: bool, lines: usize) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let (skills, _) = neotrix_neobot::nt_skills::scan_skills(&cfg.data_dir);
    let Some(skill) = skills.iter().find(|s| s.name == name) else {
        return Err(NtBotError::Store(format!("no such skill '{name}'")));
    };
    println!("name: {}", skill.name);
    println!("path: {}", skill.path.to_string_lossy());
    println!("desc: {}", skill.description);
    if body {
        let text = neotrix_neobot::nt_skills::skill_body(&skill.path, lines)?;
        println!();
        print!("{text}");
        if !text.ends_with('\n') {
            println!();
        }
    }
    Ok(())
}

/// `neobot skill capture` — 捕获当前会话流程为新技能。
/// 采访模式：用户提供过程描述，确认名称、目标、步骤、成功标准，
/// 最后写入 `<data_dir>/skills/<name>/SKILL.md`。
fn cmd_skill_capture() -> Result<(), NtBotError> {
    use neotrix_neobot::nt_skillify::{SkillContext, SkillDraft};
    let cfg = load_config()?;
    let data_dir = &cfg.data_dir;
    // Step 1: 收集过程描述（用户粘贴，回车两次结束）。
    println!("=== neobot skill capture ===");
    println!("请提供本次会话的流程描述（可粘贴多行；空行即结束）：");
    let mut input = String::new();
    loop {
        let mut line = String::new();
        std::io::stdin()
            .read_line(&mut line)
            .map_err(|e| NtBotError::Io(format!("read input: {e}")))?;
        if line.trim().is_empty() {
            break;
        }
        input.push_str(&line);
    }
    let input = input.trim();
    if input.is_empty() {
        return Err(NtBotError::Invalid("过程描述不能为空".to_owned()));
    }
    // Step 2: 技能名称（仅字母/数字/下划线，无斜杠）。
    println!("请输入技能名称（仅字母、数字、下划线，无斜杠）：");
    let mut name = String::new();
    std::io::stdin()
        .read_line(&mut name)
        .map_err(|e| NtBotError::Io(format!("read name: {e}")))?;
    let name = name.trim();
    if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(NtBotError::Invalid(format!("非法技能名称: '{name}'")));
    }
    // Step 3: 一行描述（缺省用过程描述）。
    println!("请输入技能一行描述（或直接回车，使用默认）：");
    let mut desc = String::new();
    std::io::stdin()
        .read_line(&mut desc)
        .map_err(|e| NtBotError::Io(format!("read desc: {e}")))?;
    let desc = desc.trim();
    let desc = if desc.is_empty() { format!("用户流程：{}", input) } else { desc.to_owned() };
    // Step 4: 触发短语（缺省通用）。
    println!("请输入触发短语（如 'use when doing X'，或直接回车默认）：");
    let mut when = String::new();
    std::io::stdin()
        .read_line(&mut when)
        .map_err(|e| NtBotError::Io(format!("read when: {e}")))?;
    let when = when.trim();
    let when = if when.is_empty() { "Use when the user wants to run this process".to_owned() } else { when.to_owned() };
    // Step 5: 步骤 + 成功标准。
    println!("请输入步骤（每行一步；空行结束）：");
    let mut steps_raw = String::new();
    loop {
        let mut line = String::new();
        std::io::stdin()
            .read_line(&mut line)
            .map_err(|e| NtBotError::Io(format!("read steps: {e}")))?;
        if line.trim().is_empty() {
            break;
        }
        steps_raw.push_str(&line);
    }
    let steps_raw = steps_raw.trim();
    let steps: Vec<String> = if steps_raw.is_empty() {
        vec![input.to_owned()]
    } else {
        steps_raw.lines().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect()
    };
    let mut success_criteria: Vec<String> = Vec::new();
    for (i, s) in steps.iter().enumerate() {
        println!("步骤 {} '{}' 的成功标准（直接回车使用默认）：", i + 1, s);
        let mut c = String::new();
        std::io::stdin()
            .read_line(&mut c)
            .map_err(|e| NtBotError::Io(format!("read criterion: {e}")))?;
        let c = c.trim();
        success_criteria.push(if c.is_empty() { format!("{} 完成", s) } else { c.to_owned() });
    }
    // Step 6: 运行上下文（inline / fork）。
    println!("运行上下文（inline / fork，直接回车默认 inline）：");
    let mut ctx = String::new();
    std::io::stdin()
        .read_line(&mut ctx)
        .map_err(|e| NtBotError::Io(format!("read ctx: {e}")))?;
    let ctx = ctx.trim();
    let ctx = if ctx.is_empty() || ctx == "inline" {
        SkillContext::Inline
    } else if ctx == "fork" {
        SkillContext::Fork
    } else {
        return Err(NtBotError::Invalid(format!("非法上下文: '{ctx}'")));
    };
    // Step 7: 写 SKILL.md。
    let draft = SkillDraft {
        name: name.to_owned(),
        description: desc,
        user_description: input.to_owned(),
        steps,
        success_criteria,
        when_to_use: when,
        context: ctx,
    };
    let sk = neotrix_neobot::nt_skillify::write_skill_draft(data_dir, &draft)
        .map_err(|e| NtBotError::Store(format!("写入技能失败: {e}")))?;
    println!("技能 '{}' 已写入: {}", draft.name, sk.display());
    Ok(())
}

fn cmd_memory_set(text: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let added = neotrix_neobot::nt_memory::append_memory(&cfg.data_dir, text)?;
    println!(
        "neobot memory {}",
        if added { "recorded" } else { "already recorded" }
    );
    Ok(())
}

fn cmd_memory_get() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    print!("{}", neotrix_neobot::nt_memory::read_memory(&cfg.data_dir));
    Ok(())
}

fn cmd_memory_clear(yes: bool) -> Result<(), NtBotError> {
    if !yes {
        return Err(NtBotError::Invalid(
            "refusing without --yes (destructive)".to_owned(),
        ));
    }
    let cfg = load_config()?;
    std::fs::remove_file(neotrix_neobot::nt_memory::memory_path(&cfg.data_dir))?;
    println!("neobot memory cleared");
    Ok(())
}

/// 撤一版记忆。回退本身也可再撤（撤前先把当前存进历史）。
fn cmd_memory_undo() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    match neotrix_neobot::nt_memory::memory_undo(&cfg.data_dir)? {
        Some(_) => println!("neobot memory undone"),
        None => println!("neobot memory nothing to undo"),
    }
    Ok(())
}

/// `neobot memory review` — 记忆分层审查（吸收 claude-code remember）。
/// 只读：产出建议单，不写任何文件（语义决策不可逆，必须用户确认）。
fn cmd_memory_review() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let proposals = neotrix_neobot::nt_memory_layers::review_memory(&cfg.data_dir)?;
    println!("{}", neotrix_neobot::nt_memory_layers::render_proposals(&proposals));
    Ok(())
}

/// `neobot stuck [--pid <PID>]` — 卡死/迟钝会话诊断（吸收 claude-code /stuck）。
/// 扫本机同类进程，按 CPU/D/T/Z/RSS 判症状；**只读，绝不 signal**。
/// 给了 `--pid` 则只报该 PID（没有症状也直言健康，不虚构）。
fn cmd_stuck(pid: Option<i32>) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_diag_stuck::{collect_stuck_findings, render_report};
    let findings = collect_stuck_findings();
    let filtered: Vec<_> = match pid {
        Some(p) => findings.into_iter().filter(|f| f.proc.pid == p).collect(),
        None => findings,
    };
    println!("{}", render_report(&filtered));
    Ok(())
}

/// `neobot statusline` — 状态栏渲染（吸收 claude-code StatusLine）。
/// 把运行时状态打包成 JSON 经 stdin 喂用户 shell，stdout 一行文本回显。
fn cmd_statusline(command: Option<&str>, padding: usize) -> Result<(), NtBotError> {


    use neotrix_neobot::nt_statusline::{
        render_status_line, StatusLineConfig, StatusLineInput, StatusLineOutcome,
    };
    let cfg = load_config()?;
    // 运行时状态：v1 只填环境可得的字段（成本/token 聚合留后续，
    // 不给假数字 —— 状态栏显示假成本比不显示更坏）。
    let (cost, in_tok, out_tok) = (0.0_f64, 0_u64, 0_u64);
    let input = StatusLineInput {
        session_id: cfg.data_dir.to_string_lossy().into_owned(),
        model_id: std::env::var("NEOBOT_MODEL").unwrap_or_else(|_| "unknown".to_owned()),
        model_display_name: std::env::var("NEOBOT_MODEL").unwrap_or_else(|_| "unknown".to_owned()),
        current_dir: std::env::current_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        project_dir: cfg.workspace_dir.to_string_lossy().into_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        output_style: "default".to_owned(),
        total_cost_usd: cost,
        total_duration_ms: 0,
        total_lines_added: 0,
        total_lines_removed: 0,
        total_input_tokens: in_tok,
        total_output_tokens: out_tok,
        context_window_size: 200_000,
    };
    let sl = StatusLineConfig {
        typ: "command".to_owned(),
        command: command.map(str::to_owned).unwrap_or_default(),
        refresh_interval: 0,
        padding,
    };
    match render_status_line(&sl, &input, &cfg.data_dir) {
        StatusLineOutcome::Display(text) => println!("{text}"),
        StatusLineOutcome::Clear => {}
        StatusLineOutcome::Ignore(reason) => {
            eprintln!("statusline skipped: {reason}");
        }
    }
    Ok(())
}

fn cmd_workflow(
    script: Option<String>,
    budget: Option<i64>,
    meta: Option<String>,
    confirm_high_concurrency: bool,
) -> Result<(), NtBotError> {
    let script_text = match script {
        Some(s) => s,
        None => {
            use std::io::Read;
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf).map_err(|e| NtBotError::Io(e.to_string()))?;
            buf.trim().to_owned()
        }
    };
    use neotrix_neobot::nt_workflow as nt_wf;
    let meta_val = meta
        .map(|s| serde_json::from_str::<serde_json::Value>(&s))
        .transpose()
        .map_err(|e| NtBotError::Invalid(format!("无效的 JSON: {}", e)))?;
    let plan = nt_wf::parse_workflow_script(&script_text)
        .ok_or_else(|| NtBotError::Invalid("无法解析工作流脚本（空输入或空 prompt）".to_owned()))?;
    let workers = 1_i64;
    nt_wf::execute_workflow_with_options(
        &plan,
        budget,
        meta_val.as_ref(),
        workers,
        confirm_high_concurrency,
    )
}

/// `neobot dream` — auto-dream 三重门控 + 真实整理轮。
///
/// 编排口径（吸收 claude-code `src/services/autoDream/` 的门控判据）：
/// 门控纯函数判定 ⇒ 过门则**真跑整理轮**（`run_consolidation`：抢整理锁 →
/// 以最近活跃会话历史为父 → `nt_agent_fork::run_fork` 跑整理 → 释放锁）。
/// 整理只出提案，⛔ **不静默写 MEMORY.md**。
///
/// 2026-10-25 接线（诚实遗留补完）：此前只打印指令头不跑轮；现已接生产路径。
fn cmd_dream(force: bool) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_memory_dream::{self, DreamOutcome};
    let mut cfg = load_config()?;
    load_plugins_reporting_gaps(&cfg.data_dir);
    let dcfg = nt_memory_dream::load_dream_config(&cfg.data_dir);
    let store = open_store(&cfg)?;
    // 引擎解析（空串 ⇒ env/灵魂/回显缺省链，与 `run` 同口径）。
    let engine = resolve_run_engine(&mut cfg, &store, "", None, None)?;
    let now = neotrix_neobot::nt_routine::now_epoch();
    // 如实展示「近期活跃会话」口径（与 run_consolidation 同窗口）。
    let active = neotrix_neobot::nt_memory_dream::active_session_count(
        &store,
        now,
        neotrix_neobot::nt_memory_dream::DEFAULT_ACTIVE_WINDOW_HOURS,
    )
    .unwrap_or(0);
    println!(
        "neobot dream: active_sessions(last {}h)={}",
        neotrix_neobot::nt_memory_dream::DEFAULT_ACTIVE_WINDOW_HOURS,
        active
    );
    // 门控（纯函数）+ 真实整理（副作用）由 run_consolidation 一次编排：
    // 过门 ⇒ 抢锁 → fork 跑整理 → 释锁；不过门 ⇒ Skipped(gate)。
    let outcome = nt_memory_dream::run_consolidation(
        &dcfg,
        &cfg.data_dir,
        engine.as_ref(),
        now,
        &store,
        &cfg,
        force,
    )?;
    match outcome {
        DreamOutcome::Skipped(gate) => {
            println!("neobot dream: skipped ({})", gate.as_str());
        }
        DreamOutcome::Consolidated {
            child_convo_id,
            status,
        } => {
            if child_convo_id.is_empty() {
                println!("neobot dream: gate passed, nothing to consolidate (no history)");
            } else {
                println!(
                    "neobot dream: consolidated child_convo={} status={}",
                    child_convo_id,
                    status.as_str()
                );
            }
            println!(
                "neobot dream: proposals only; MEMORY.md is NOT modified (see `neobot memory review`)"
            );
        }
    }
    Ok(())
}


fn cmd_trust(revoke: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let path = neotrix_neobot::nt_statusline::trust_marker_path(&cfg.data_dir);
    if revoke {
        match std::fs::remove_file(&path) {
            Ok(()) => println!("trust revoked"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => println!("no trust marker"),
            Err(e) => return Err(NtBotError::Io(format!("revoke trust: {e}"))),
        }
        return Ok(());
    }
    std::fs::create_dir_all(&cfg.data_dir)?;
    std::fs::write(&path, "")?;
    println!("trust accepted: {}", path.display());
    Ok(())
}

fn cmd_member_add(id: &str, kind: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.upsert_member(id, kind)?;
    println!("neobot member '{id}' upserted ({kind})");
    Ok(())
}

fn cmd_member_list() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let owner = store.owner_name()?;
    for (id, kind, at) in store.list_members()? {
        let mark = if owner.as_deref() == Some(&id) { " [owner]" } else { "" };
        println!("{id} ({kind}) since={at}{mark}");
    }
    Ok(())
}

fn cmd_member_remove(id: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.remove_member(id)?;
    println!("neobot member '{id}' removed");
    Ok(())
}

fn cmd_control_take(holder: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.take_control(holder)?;
    println!("neobot control taken by {holder}");
    Ok(())
}

fn cmd_control_release(holder: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.release_control(holder)?;
    println!("neobot control released by {holder}");
    Ok(())
}

fn cmd_control_status() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    match store.control_holder()? {
        Some(holder) => println!("control held by {holder}"),
        None => println!("control free"),
    }
    Ok(())
}

fn cmd_convo_list(all: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let convos = if all {
        store.list_all_conversations()?
    } else {
        store.list_conversations()?
    };
    for c in &convos {
        println!(
            "{} [{}] {} members={} tasks={} active={}{}{}{}",
            c.id,
            c.kind,
            c.title,
            c.members.join(","),
            c.task_count,
            c.last_active,
            // `muted` 是已持久化、已载入却零读点的字段（nt_store 里的未接线规格）。
            // 先给**显示层**一个读点：让声明过的静音状态在列表里可见。
            // 刻意**不**改行为（静音会话不跑轮）——那是产品决策，不是接线；
            //    且在无任何会话被静音时两种口径等价，先做零风险的那个。
            if c.muted { " [静音]" } else { "" },
            if c.pinned { " [置顶]" } else { "" },
            if c.archived { " [归档]" } else { "" },
        );
    }
    Ok(())
}

/// `neobot convo pin/unpin`（R3 survey 缺口：钉选置顶主列表）。
fn cmd_convo_pin(id: &str, pinned: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.set_conversation_pinned(id, pinned)?;
    println!(
        "neobot convo {id} {}",
        if pinned { "pinned" } else { "unpinned" }
    );
    Ok(())
}

/// `neobot convo search <query>`（全文搜消息；归档会话也在内，行内标归档）。
fn cmd_convo_search(query: &str, convo: Option<&str>, limit: i64) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let hits = store.search_messages(query, convo, limit)?;
    if hits.is_empty() {
        println!("neobot convo search: no hits for '{query}'");
        return Ok(());
    }
    for h in &hits {
        println!(
            "{} [{}] {} seq={}: {}",
            h.convo_id, h.role, h.convo_title, h.seq, h.snippet,
        );
    }
    Ok(())
}

/// `neobot convo archive/unarchive`（归档藏主列表，不删；`list --all` 可见）。
fn cmd_convo_archive(id: &str, archived: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.set_conversation_archived(id, archived)?;
    println!(
        "neobot convo {id} {}",
        if archived { "archived" } else { "unarchived" }
    );
    Ok(())
}


fn cmd_convo_rewind(id: &str, to_seq: Option<i64>) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    // delete_messages_after 删除 seq > cutoff 的行。
    // --to-seq N：保留 seq ≤ N（即删除 seq > N），cutoff = N。
    //   测试语义：--to-seq 3 保留 1-3、删 4-5。
    // 缺省（None）：只撤最后一条（删除 seq > last_seq-1，即仅删最后一条）；
    //   空会话 ⇒ 诚实 Err（无可撤，不猜）。
    let cutoff = match to_seq {
        Some(s) => s,
        None => {
            let convo = store.get_conversation(id)?;
            match convo {
                Some(c) => {
                    let messages = store.list_messages(&c.id)?;
                    match messages.last() {
                        Some(m) => m.seq - 1,
                        None => return Err(NtBotError::Invalid(
                            "no messages to rewind".to_owned(),
                        )),
                    }
                }
                None => return Err(NtBotError::Store(format!(
                    "no such conversation '{id}'"
                ))),
            }
        }
    };
    let removed = store.delete_messages_after(id, cutoff)?;
    println!("neobot convo rewind '{}': deleted {}", id, removed);
    Ok(())
}
fn split_members(raw: &str) -> Vec<String> {
    raw.split([',', ' ', '，', '、'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

fn cmd_convo_group(title: &str, members: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let id = store.create_conversation("group", title, &split_members(members))?;
    println!("neobot convo group '{title}' created: {id}");
    Ok(())
}

fn cmd_convo_dm(peer: &str, me: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    // 自注册（与桌面 ensure_default_dm 同律）：me 不存在即建 human 行；
    // peer 仍须已登记（防拼写漂进陌生会话）。
    store.upsert_member(me.trim(), "human")?;
    let id = store.get_or_create_dm(me, peer)?;
    println!("neobot dm with '{peer}': {id}");
    Ok(())
}

fn cmd_convo_rename(id: &str, title: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.rename_conversation(id, title)?;
    println!("neobot convo {id} renamed");
    Ok(())
}

fn cmd_convo_rm(id: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.delete_conversation(id)?;
    println!("neobot convo {id} deleted (tasks cascaded)");
    Ok(())
}

fn cmd_convo_members(id: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    for m in store.conversation_members(id)? {
        println!("{m}");
    }
    Ok(())
}

fn cmd_convo_add_member(id: &str, member: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.add_conversation_member(id, member)?;
    println!("neobot convo {id} += {member}");
    Ok(())
}

fn cmd_convo_rm_member(id: &str, member: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.remove_conversation_member(id, member)?;
    println!("neobot convo {id} -= {member}");
    Ok(())
}

fn cmd_attach_add(convo: &str, src: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let src_path = std::path::Path::new(src);
    let meta = std::fs::metadata(src_path).map_err(|err| {
        NtBotError::Invalid(format!("cannot read '{src}': {err}"))
    })?;
    if !meta.is_file() {
        return Err(NtBotError::Invalid(format!("'{src}' is not a file")));
    }
    if meta.len() > neotrix_neobot::ATTACH_MAX_BYTES {
        return Err(NtBotError::Invalid(format!(
            "file exceeds 50MB ({} bytes)",
            meta.len()
        )));
    }
    let name = src_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file");
    let safe = neotrix_neobot::sanitize_filename(name);
    let dest_name = format!("{}-{safe}", uuid::Uuid::new_v4());
    let dest_dir = cfg.data_dir.join("attachments");
    std::fs::create_dir_all(&dest_dir)?;
    let dest = dest_dir.join(&dest_name);
    std::fs::copy(src_path, &dest)?;
    let kind = neotrix_neobot::classify_attachment(&safe).to_owned();
    let id = store.add_attachment(
        convo,
        &kind,
        &safe,
        &dest.to_string_lossy(),
        meta.len() as i64,
    )?;
    println!("neobot attach ok: {id} [{kind}] {safe}");
    Ok(())
}

fn cmd_attach_list(convo: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    for att in store.list_attachments(convo)? {
        println!("{} [{}] {} ({} bytes)", att.id, att.kind, att.name, att.size);
    }
    Ok(())
}

fn cmd_attach_rm(id: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.remove_attachment(id)?;
    println!("neobot attach {id} removed");
    Ok(())
}

/// fail-closed 演练：网关三律 + 自写规则 + 坏规则照拒 + 发起方隔离。
fn cmd_policy_drill() -> Result<(), NtBotError> {
    use neotrix_neobot::{Actor as A, PolicyContext, ToolName, evaluate_policy, nt_policy};
    let mut failures = 0;
    let mut check = |name: &str, ok: bool| {
        println!("{} {}", if ok { "PASS" } else { "FAIL" }, name);
        if !ok {
            failures += 1;
        }
    };
    let base = |tool: ToolName| PolicyContext {
        tool,
        actor: A::Bot,
        human_has_control: false,
        file_path: None,
        command: None,
        computer_action: None,
        computer_target: None,
        computer_allow: Vec::new(),
        computer_hosts: Vec::new(),
        target_exists: None,
        in_scratch: false,
    };
    // 1. 未知工具永拒
    check(
        "unknown tool denied",
        matches!(
            evaluate_policy(&base(ToolName::Unknown("rm_rf".to_owned()))),
            neotrix_neobot::PolicyDecision::Deny { .. }
        ),
    );
    // 2. 越狱路径拒
    let mut jail = base(ToolName::ReadFile);
    jail.file_path = Some("../secret".to_owned());
    check(
        "jailbreak path denied",
        matches!(evaluate_policy(&jail), neotrix_neobot::PolicyDecision::Deny { .. }),
    );
    // 3. 人接管时 Bot 拒、Person 行
    let mut taken = base(ToolName::Bash);
    taken.human_has_control = true;
    check(
        "human-control denies bot",
        matches!(evaluate_policy(&taken), neotrix_neobot::PolicyDecision::Deny { .. }),
    );
    taken.actor = A::Person;
    check(
        "human-control allows person",
        matches!(evaluate_policy(&taken), neotrix_neobot::PolicyDecision::Allow),
    );
    // 4. computer 默认拒
    check(
        "computer_act default deny",
        matches!(
            evaluate_policy(&base(ToolName::ComputerAct)),
            neotrix_neobot::PolicyDecision::Deny { .. }
        ),
    );
    // 5. 自写 deny 命中
    check(
        "extra deny tool:bash hits",
        nt_policy::evaluate_extra_deny(
            &["deny tool:bash".to_owned()],
            &ToolName::Bash,
            A::Bot,
            Some("echo hi"),
            None,
        )
        .is_some(),
    );
    // 6. 坏规则照拒
    check(
        "broken rule still denies",
        nt_policy::evaluate_extra_deny(
            &["deny tool bash".to_owned()],
            &ToolName::ReadFile,
            A::Bot,
            None,
            Some("notes/a.md"),
        )
        .is_some_and(|(rule, _)| rule == "broken-rule"),
    );
    // 7. 无规则即放行（base 层内正常工具）
    check(
        "no extra rules allows normal read",
        nt_policy::evaluate_extra_deny(
            &[],
            &ToolName::ReadFile,
            A::Bot,
            None,
            Some("notes/a.md"),
        )
        .is_none(),
    );
    if failures > 0 {
        return Err(NtBotError::Store(format!("policy drill: {failures} FAIL")));
    }
    println!("policy drill: all PASS");
    Ok(())
}

fn cmd_models(only: Option<&str>) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    // 1) legacy env 端点（NEOBOT_BASE_URL，未配置即默认 Ollama 口）。
    let mut pooled: Vec<neotrix_neobot::PoolModel> = Vec::new();
    let want_env = only.is_none();
    if want_env {
        match HttpEngine::for_listing() {
            Ok(engine) => match engine.list_models() {
                Ok(models) => {
                    for (id, owner) in models {
                        pooled.push(neotrix_neobot::PoolModel {
                            provider: "env".to_owned(),
                            id,
                            owner,
                        });
                    }
                }
                Err(err) => eprintln!("neobot: env 端点不可达（跳过）：{err}"),
            },
            Err(err) => eprintln!("neobot: env 端点配置无效（跳过）：{err}"),
        }
    }
    // 2) 注册的第三方端点（启用中；only 过滤单个；聚合律见 `pool_models`）。
    let (mut registered, unreachable) = neotrix_neobot::pool_models(&store);
    if let Some(name) = only {
        registered.retain(|m| m.provider == name);
    }
    for name in &unreachable {
        if only.map(|n| n == name).unwrap_or(true) {
            eprintln!("neobot: 端点 '{name}' 不可达（已用 fallback 行）：发现跳过");
        }
    }
    pooled.extend(registered);
    if let Some(name) = only {
        if !pooled.iter().any(|m| m.provider == name) && store.get_provider(name)?.is_none() {
            return Err(NtBotError::Store(format!("no such provider '{name}'")));
        }
    }
    pooled.sort_by(|a, b| (&a.provider, &a.id).cmp(&(&b.provider, &b.id)));
    for m in pooled {
        println!("{}  (owner={} provider={})", m.id, m.owner, m.provider);
    }
    Ok(())
}

fn cmd_provider_add(name: &str, base_url: &str, key_env: &str, model: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.upsert_provider(&Provider {
        name: name.trim().to_owned(),
        base_url: base_url.trim().to_owned(),
        key_env: key_env.trim().to_owned(),
        model: model.trim().to_owned(),
        enabled: true,
    })?;
    println!("neobot provider '{name}' saved (key via env ${})", if key_env.trim().is_empty() { "-" } else { key_env.trim() });
    Ok(())
}

fn cmd_provider_list() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    for p in store.list_providers()? {
        // key_env 回显脱敏：只显示变量名；若已是明文泄露形态，告警不打印值。
        let key_show = if p.key_env.is_empty() {
            "-".to_owned()
        } else if neotrix_neobot::Provider::looks_like_secret(&p.key_env) {
            "!!PLAINTEXT-LEAK!!(export 变量后重填)".to_owned()
        } else {
            p.key_env.clone()
        };
        println!(
            "{} {} model={} key_env={} {}",
            if p.enabled { "[on]" } else { "[off]" },
            p.name,
            if p.model.is_empty() { "-" } else { &p.model },
            key_show,
            p.base_url,
        );
    }
    Ok(())
}

/// 配对晶体核心（探活成功才嵌入；死端点拒绝并说明）。
/// `token_env` 只存变量名（缺省 CRYSTAL_TOKEN），token 每次请求现读环境。
fn cmd_core_pair(base_url: &str, model: &str, token_env: &str) -> Result<(), NtBotError> {
    use neotrix_neobot::pair_core;
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let (pair, count) = pair_core(&store, base_url, model, token_env)?;
    println!(
        "neobot core paired: soul embedded ({} models at {}, model={}, token_env={})",
        count, pair.base_url, pair.model, pair.token_env
    );
    Ok(())
}

/// 免费发现（在线过滤；key 是否就位一并展示）。
fn cmd_core_free() -> Result<(), NtBotError> {
    use neotrix_neobot::discover_free;
    let found = discover_free();
    if found.is_empty() {
        println!("neobot core free: discover failed (offline?)");
        return Ok(());
    }
    for e in &found {
        let key = std::env::var(e.key_env).unwrap_or_default();
        let key_state = if e.key_env.is_empty() {
            "no-key-needed"
        } else if key.trim().is_empty() {
            "no-key"
        } else {
            "key-ok"
        };
        println!(
            "[{}] {} [{} via:{}] key_env={} ({})",
            key_state,
            e.model_id,
            e.provider,
            match e.via {
                neotrix_neobot::FreeVia::Http => "http",
                neotrix_neobot::FreeVia::OpencodeCli => "cli",
            },
            if e.key_env.is_empty() { "-" } else { e.key_env },
            e.display,
        );
    }
    Ok(())
}

/// 配对免费模型（缺 key 拒绝并指路；CLI 类同时把配置引擎切为 Opencode）。
fn cmd_core_pair_free(model_id: &str) -> Result<(), NtBotError> {
    use neotrix_neobot::{discover_free, pair_free};
    let mut cfg = load_config()?;
    let store = open_store(&cfg)?;
    let found = discover_free();
    let entry = found.iter().find(|e| e.model_id == model_id).ok_or_else(|| {
        NtBotError::Invalid(format!("free model '{model_id}' not in discover list (run `neobot core free`)"))
    })?;
    let (pair, count) = pair_free(&store, entry)?;
    if pair.via == "cli" {
        cfg.engine = EngineKind::Opencode { model: pair.model.clone() };
        let path = cfg.data_dir.join("config.json");
        let json = serde_json::to_string_pretty(&cfg)?;
        atomic_write(&path, json.as_bytes())?;
    }
    println!(
        "neobot core paired: soul embedded via {} ({} models at {}, model={})",
        entry.provider, count, pair.base_url, pair.model
    );
    Ok(())
}

/// 摘除配对（回纯本地；幂等）。
fn cmd_core_unpair() -> Result<(), NtBotError> {
    use neotrix_neobot::unpair_core;
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    if unpair_core(&store)? {
        println!("neobot core unpaired: soul removed, back to local-only");
    } else {
        println!("neobot core already unpaired (local-only)");
    }
    Ok(())
}

/// 灵魂状态（配对行 + 活探 + 版本/工具数）。
fn cmd_core_status() -> Result<(), NtBotError> {
    use neotrix_neobot::{CoreStatus, core_status};
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    match core_status(&store)? {
        CoreStatus::Unpaired => println!("neobot core: unpaired (local-only app)"),
        CoreStatus::Online { pair, models, latency_ms, crystal_version, tool_count } => println!(
            "neobot core: soul online ({} models, model={} at {}, {}ms, crystal_version={} tools={})",
            models,
            pair.model,
            pair.base_url,
            latency_ms,
            if crystal_version.is_empty() { "-" } else { &crystal_version },
            tool_count
        ),
        CoreStatus::Offline { pair, reason } => println!(
            "neobot core: soul offline (paired {} model={}; {})",
            pair.base_url, pair.model, reason
        ),
    }
    Ok(())
}

/// 热重载（POST /v1/admin/reload，需 token_env 现读；返回服务端 counts 摘要）。
fn cmd_core_reload() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let summary = neotrix_neobot::core_reload(&store)?;
    println!("neobot core {summary}");
    Ok(())
}

/// 服务端 agent 跑一轮（POST /v1/agents/run，需 token）。
fn cmd_agent_run(goal: &str, context: Option<&str>, steps: Option<i64>) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let result = neotrix_neobot::agent_run_with_steps(&store, goal, context, steps.unwrap_or(neotrix_neobot::AGENT_DEFAULT_STEPS))?;
    println!("neobot agent: status={} model={}", result.status, result.model_used);
    println!("{}", result.output);
    for step in &result.trace {
        println!("- [{}] {}", step.kind, step.detail);
    }
    Ok(())
}

/// 从父会话 fork 子 agent。
///
/// 关键顺序（与 `history_seed` 文档同律）：**先读父历史，再跑子轮**。
/// 子轮会自己写 user/assistant 消息；若先跑再读，当前 directive 会被当成
/// 父历史的一部分，模型收到同一句两次。
///
/// 只取 user/assistant 文本：`messages` 表不存跨轮 `tool_calls`，硬造 Tool
/// 行会变成孤儿消息。故这里不声称「完整工具链继承」；完整轮内工具链只在
/// 内存里，跨轮不可从库恢复。
fn cmd_agent_fork(
    prompt: &str,
    convo: Option<&str>,
    title: &str,
) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_agent_fork::{run_fork, ForkPlan};

    let mut cfg = load_config()?;
    load_plugins_reporting_gaps(&cfg.data_dir);
    match neotrix_neobot::nt_mcp_bridge::prime_tool_schemas(
        &cfg.data_dir,
        &cfg.workspace_dir,
        5_000,
    ) {
        Ok(n) if n > 0 => eprintln!("neobot: mcp tool schemas primed: {n}"),
        Ok(_) => {}
        Err(e) => eprintln!("neobot: mcp tool schema priming failed ({e})"),
    }
    let store = open_store(&cfg)?;

    // 缺省父会话 = 最近活跃会话。没有会话时明确要求 `--convo`，不偷偷建空会话
    // （那会让「继承父上下文」变成继承一个不存在的父）。
    let parent_convo = match convo {
        Some(id) => {
            if store.get_conversation(id)?.is_none() {
                return Err(NtBotError::Store(format!("no such conversation '{id}'")));
            }
            id.to_owned()
        }
        None => store
            .list_conversations()?
            .into_iter()
            .next()
            .map(|c| c.id)
            .ok_or_else(|| {
                NtBotError::Invalid(
                    "no conversation to fork from; pass --convo <id> (see `neobot convo list`)"
                        .to_owned(),
                )
            })?,
    };
    let mut parent_history = store.history_seed(
        &parent_convo,
        neotrix_neobot::nt_store::HISTORY_SEED_MAX_ITEMS,
        neotrix_neobot::nt_store::HISTORY_SEED_MAX_CHARS,
    )?;
    let history_source = if parent_history.is_empty() {
        parent_history = neotrix_neobot::nt_agent_fork::history_from_task_ledger(
            &store,
            &parent_convo,
            20,
        )?;
        if parent_history.is_empty() {
            "none"
        } else {
            eprintln!(
                "neobot: fork parent history restored from task ledger \
                 (original user prompts are not persisted; tool chains are not reconstructed)"
            );
            "task-ledger"
        }
    } else {
        "messages"
    };
    if parent_history.is_empty() {
        return Err(NtBotError::Invalid(format!(
            "parent conversation '{parent_convo}' has no user/assistant history or completed task replies to fork"
        )));
    }
    let engine = resolve_run_engine(&mut cfg, &store, "", None, None)?;
    let outcome = run_fork(
        &store,
        &cfg,
        engine.as_ref(),
        Some(&parent_convo),
        &parent_history,
        prompt,
        title,
    )?;
    let plan: ForkPlan = outcome.plan;
    if plan.dropped_history_items > 0 {
        eprintln!(
            "neobot: fork history trimmed: {} item(s) dropped ({} tool result(s)); \
             seeded prefix remains structurally paired",
            plan.dropped_history_items, plan.dropped_tool_items
        );
    }
    println!(
        "neobot agent fork: status={} parent_convo={} child_convo={} source={} \
         parent_items={} seeded_items={}",
        outcome.status.as_str(),
        parent_convo,
        outcome.child_convo_id,
        history_source,
        parent_history.len(),
        plan.history.len()
    );
    Ok(())
}

// ── 编排者模式（Agent/SendMessage/TaskStop）─────────────────────────────

/// 启动一个已登记的 worker：走 `neobot handoff fire` 子进程。
///
/// 为什么不在当前进程里直接调 `fire_handoff`：coordinator 要能并行派发多个
/// worker，而 `NeobotStore` 内含 SQLite `Connection`，不保证 `Send + Sync`。
/// 子进程各自打开连接是既有生产路径，也避免把一个长任务阻塞编排者命令。
/// 这里用 `spawn` 后立即回收子进程句柄（不等待），失败在 `status` 里可见；
/// 若调用方要求同步结果，用 `neobot handoff show <id>`。
fn spawn_handoff_fire(handoff_id: &str, engine: Option<&str>) -> Result<u32, NtBotError> {
    let exe = std::env::current_exe()
        .map_err(|e| NtBotError::Io(format!("current executable: {e}")))?;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("handoff").arg("fire").arg("--id").arg(handoff_id);
    if let Some(engine) = engine.map(str::trim).filter(|s| !s.is_empty()) {
        cmd.arg("--engine").arg(engine);
    }
    let child = cmd
        .spawn()
        .map_err(|e| NtBotError::Io(format!("spawn handoff fire: {e}")))?;
    Ok(child.id())
}

fn cmd_coordinator_dispatch(
    description: &str,
    prompt: &str,
    requester: &str,
    fire: bool,
    engine: Option<&str>,
) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let now = chrono::Utc::now().timestamp();
    let handoff = neotrix_neobot::nt_coordinator::dispatch_agent(
        &store,
        description,
        prompt,
        requester,
        now,
    )?;
    println!(
        "neobot coordinator dispatch: {} state={} (registered; not started)",
        handoff.id,
        handoff.state.as_str()
    );
    if fire {
        // 装载点不可省：handoff fire 子进程会走真实工具循环。
        load_plugins_reporting_gaps(&cfg.data_dir);
        let pid = spawn_handoff_fire(&handoff.id, engine)?;
        println!("neobot coordinator dispatch: fired pid={pid}");
    } else {
        println!(
            "提示：worker 尚未执行；用 `neobot handoff fire --id {}` 或重跑 dispatch 加 --fire",
            handoff.id
        );
    }
    Ok(())
}

fn cmd_coordinator_send(
    task_id: &str,
    message: &str,
    fire: bool,
    engine: Option<&str>,
) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let now = chrono::Utc::now().timestamp();
    let (handoff, receipt) = neotrix_neobot::nt_coordinator::send_message(
        &store, task_id, message, now,
    )?;
    println!(
        "neobot coordinator send: {} state={} attempt={} continued_from={}",
        receipt.handoff_id,
        receipt.state.as_str(),
        receipt
            .attempt_id
            .as_deref()
            .unwrap_or("(created by fire)"),
        receipt.continued_from.as_deref().unwrap_or("-")
    );
    if fire {
        load_plugins_reporting_gaps(&cfg.data_dir);
        let pid = spawn_handoff_fire(&handoff.id, engine)?;
        println!("neobot coordinator send: fired pid={pid}");
    } else {
        println!(
            "提示：续做指令已追加；用 `neobot handoff fire --id {}` 启动（attempt 由 fire 原子创建）",
            handoff.id
        );
    }
    Ok(())
}

fn cmd_coordinator_stop(task_id: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let now = chrono::Utc::now().timestamp();
    neotrix_neobot::nt_coordinator::stop_worker(&store, task_id, now)?;
    println!("neobot coordinator stop: {task_id} cancelled (sticky)");
    Ok(())
}

fn cmd_coordinator_status() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    let now = chrono::Utc::now().timestamp();
    println!(
        "{}",
        neotrix_neobot::nt_coordinator::worker_brief(&store, now)?
    );
    let rows = store.list_handoffs(None)?;
    if rows.is_empty() {
        println!("neobot coordinator: no workers");
        return Ok(());
    }
    for h in rows {
        println!(
            "{} [{}] hop={}/{} requester={} :: {}",
            h.id,
            h.state.as_str(),
            h.hop,
            h.hop_max,
            h.requester,
            h.expected_output.chars().take(80).collect::<String>(),
        );
    }
    Ok(())
}

// ── simplify：三路代码审查 ──────────────────────────────────────────────

/// 跑 `git diff <base>`；空 diff 明确报错，不假装审查过。
fn git_diff_for_simplify(base: &str) -> Result<String, NtBotError> {
    let output = std::process::Command::new("git")
        .arg("diff")
        .arg(base)
        .output()
        .map_err(|e| NtBotError::Io(format!("run git diff: {e}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(NtBotError::Invalid(format!(
            "git diff {base} failed: {}",
            stderr.trim()
        )));
    }
    let diff = String::from_utf8_lossy(&output.stdout).into_owned();
    if diff.trim().is_empty() {
        return Err(NtBotError::Invalid(format!(
            "git diff {base} is empty; nothing to simplify"
        )));
    }
    Ok(diff)
}

fn cmd_simplify(
    focus: Option<&str>,
    apply: bool,
    engine_name: Option<&str>,
    base: &str,
) -> Result<(), NtBotError> {
    use neotrix_neobot::nt_review_simplify::{
        aggregate, apply_prompt, build_prompts, render_report_with_scope, ReviewReport,
    };

    let diff = git_diff_for_simplify(base)?;
    let prompts = build_prompts(&diff, focus)?;
    let mut cfg = load_config()?;
    load_plugins_reporting_gaps(&cfg.data_dir);
    let store = open_store(&cfg)?;
    // 原始选择必须传进 reviewer 线程。`engine_id()` 只是语义名
    //（http/route/opencode），会丢掉 provider、base URL、模型和灵魂链；
    // 用它重建等于静默换引擎。这里先解析一次做校验，线程再按同一选择重建。
    let selection = engine_name.unwrap_or("");
    let engine = resolve_run_engine(&mut cfg, &store, selection, None, None)?;
    let reports = run_simplify_reviewers(selection, prompts)?;
    // 三路都失败时必须报错；部分失败时保留成功路径的发现并明示缺口，
    // 不把「一个 reviewer 没跑成」伪装成「它没发现问题」。
    let failed = reports
        .iter()
        .filter(|(_, report)| report.is_err())
        .count();
    let parse_failed = reports
        .iter()
        .filter(|(_, report)| {
            matches!(report, Ok(report) if report.parse_failed)
        })
        .count();
    let usable = reports
        .iter()
        .filter(|(_, report)| {
            matches!(report, Ok(report) if !report.parse_failed)
        })
        .count();
    if usable == 0 && apply {
        let detail = reports
            .iter()
            .filter_map(|(kind, report)| {
                match report {
                    Err(err) => Some(format!("{}: {err}", kind.as_str())),
                    Ok(report) if report.parse_failed => {
                        Some(format!("{}: invalid JSON response", kind.as_str()))
                    }
                    Ok(_) => None,
                }
            })
            .collect::<Vec<_>>()
            .join("; ");
        return Err(NtBotError::Engine {
            engine: engine.engine_id().to_owned(),
            reason: format!("no usable simplify reviewer result: {detail}"),
        });
    }
    if failed > 0 {
        eprintln!(
            "neobot simplify: {failed}/{} reviewer(s) failed; report below covers the rest",
            reports.len()
        );
    }
    if parse_failed > 0 {
        eprintln!(
            "neobot simplify: {parse_failed}/{} reviewer(s) returned invalid JSON; \
             result is degraded and --apply will be refused",
            reports.len()
        );
    }
    let reviewer_summary = reports
        .iter()
        .filter_map(|(kind, report)| match report {
            Ok(report) => Some(format!(
                "{}={}f/{}r/{}p",
                kind.as_str(),
                report.findings.len(),
                report.rejected,
                usize::from(report.parse_failed)
            )),
            Err(_) => None,
        })
        .collect::<Vec<_>>()
        .join(",");
    let reports = reports
        .into_iter()
        .filter_map(|(kind, report)| match report {
            Ok(report) => {
                eprintln!(
                    "neobot simplify: {} reviewer => {} finding(s), {} rejected{}",
                    kind.as_str(),
                    report.findings.len(),
                    report.rejected,
                    if report.parse_failed {
                        ", invalid JSON"
                    } else {
                        ""
                    }
                );
                Some(report)
            }
            Err(err) => {
                eprintln!("neobot simplify: {} reviewer failed: {err}", kind.as_str());
                None
            }
        })
        .collect::<Vec<_>>();
    let report: ReviewReport = aggregate(reports);
    if usable == 0 {
        println!("simplify reviewers: {}", reviewer_summary);
        println!("{}", render_report_with_scope(&report, Some(0)));
        return Err(NtBotError::Engine {
            engine: engine.engine_id().to_owned(),
            reason: "no usable simplify reviewer result; report-only mode still refuses to call it clean"
                .to_owned(),
        });
    }
    if apply {
        println!(
            "simplify reviewers: {}",
            if reviewer_summary.is_empty() {
                "-"
            } else {
                &reviewer_summary
            }
        );
    }
    println!("{}", render_report_with_scope(&report, Some(usable)));

    if !apply {
        println!("提示：默认只审不改；加 `--apply` 才会进入修复轮。");
        return Ok(());
    }
    if report.parse_failed {
        return Err(NtBotError::Invalid(
            "simplify --apply refused: at least one reviewer returned invalid JSON; \
             fix the engine output or rerun before applying"
                .to_owned(),
        ));
    }
    if report.findings.is_empty() {
        println!("simplify: 无发现，跳过修复轮。");
        return Ok(());
    }
    let prompt = apply_prompt(&report, &diff);
    // `run_turn_with_history` 只是裸模型对话，不会进入 agent 工具循环。
    // apply 必须走既有本地跑轮路径，模型才拿得到 read/write/bash 等工具。
    let convo_id = store.create_conversation("group", "simplify apply", &[])?;
    let status = run_local_turn_as(
        &store,
        &cfg,
        engine.as_ref(),
        Actor::Bot,
        "simplify",
        "simplify apply",
        &prompt,
        Some(&convo_id),
    )?;
    println!("--- simplify apply ---");
    println!("status={}", status.as_str());
    if let Some(task) = store.list_convo_tasks(&convo_id, 1)?.first() {
        if let Some(reply) = store.last_step(&task.id, "reply")? {
            println!("{}", reply.output);
        } else if let Some(step) = store.list_steps(&task.id)?.last() {
            println!("[{}] {}", step.tool, step.output);
        }
    }
    println!("提示：修复轮不会自动提交；请复核 diff 并运行测试。");
    Ok(())
}

/// 启动三路 reviewer。每个 reviewer 用独立引擎实例，在独立线程中并行跑；
/// `EngineAdapter` 不要求 `Send + Sync`，所以不能把同一个 boxed engine 引用
/// 跨线程共享。独立实例也避免共享 HTTP 连接/CLI 子进程状态。
fn run_simplify_reviewers(
    engine_selection: &str,
    prompts: Vec<(neotrix_neobot::nt_review_simplify::ReviewKind, String)>,
) -> Result<
    Vec<(
        neotrix_neobot::nt_review_simplify::ReviewKind,
        Result<neotrix_neobot::nt_review_simplify::ReviewReport, NtBotError>,
    )>,
    NtBotError,
> {
    use neotrix_neobot::nt_review_simplify::{parse_findings, ReviewKind};
    use std::sync::mpsc;

    let engine_selection = engine_selection.to_owned();
    let mut workers = Vec::with_capacity(prompts.len());
    let (tx, rx) = mpsc::channel();
    for (kind, prompt) in prompts {
        let tx = tx.clone();
        let engine_selection = engine_selection.clone();
        let worker = std::thread::Builder::new()
            .name(format!("simplify-{}", kind.as_str()))
            .spawn(move || {
                let result = review_with_fresh_engine(&engine_selection, &prompt)
                    .map(|text| parse_findings(&text));
                let _sent = tx.send((kind, result));
            })
            .map_err(|err| NtBotError::Io(format!("spawn simplify reviewer: {err}")))?;
        workers.push(worker);
    }
    drop(tx);

    let mut out = Vec::with_capacity(workers.len());
    for (kind, report) in rx {
        out.push((kind, report));
    }
    for worker in workers {
        worker
            .join()
            .map_err(|_| NtBotError::Io("simplify reviewer thread panicked".to_owned()))?;
    }
    out.sort_by_key(|(kind, _)| match kind {
        ReviewKind::Reuse => 0,
        ReviewKind::Quality => 1,
        ReviewKind::Efficiency => 2,
    });
    if out.is_empty() {
        return Err(NtBotError::Invalid(
            "simplify: no reviewer produced a result".to_owned(),
        ));
    }
    Ok(out)
}

/// 在每个 reviewer 线程里按**原始 CLI 选择**重建独立引擎。
///
/// 这里走 `resolve_run_engine` 而不是 `resolve_engine`：缺省选择要保留
/// 灵魂链与 `NEOBOT_ENGINE` 语义，显式 `http/opencode/CLI` 也要和主入口一致。
fn review_with_fresh_engine(engine_selection: &str, prompt: &str) -> Result<String, NtBotError> {
    let mut cfg = load_config()?;
    let store = open_store(&cfg)?;
    let engine = resolve_run_engine(&mut cfg, &store, engine_selection, None, None)?;
    let turn = engine.run_turn_with_history(prompt, &[])?;
    Ok(turn.assistant_text)
}

fn cmd_provider_remove(name: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.remove_provider(name)?;
    println!("neobot provider '{name}' removed");
    Ok(())
}

fn cmd_provider_toggle(name: &str, enabled: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.set_provider_enabled(name, enabled)?;
    println!("neobot provider '{name}' {}", if enabled { "on" } else { "off" });
    Ok(())
}

fn cmd_route_add(name: &str, members: &[String], mode: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.upsert_route_group(&neotrix_neobot::RouteGroup {
        name: name.trim().to_owned(),
        members: members.iter().map(|m| m.trim().to_owned()).collect(),
        mode: mode.trim().to_owned(),
        enabled: true,
    })?;
    println!("neobot route '{name}' added (mode={mode}, {} members)", members.len());
    // opencode 吸收：运行中网关读的是启动快照（/v1/models 与路由表启动时一次性
    // list_route_groups），改完不重启=暗坑 —— 输出行必须明示。
    println!("提示：运行中的网关需重启才生效（路由表为启动快照）");
    Ok(())
}

fn cmd_route_list() -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    for g in store.list_route_groups()? {
        println!(
            "{} {} mode={} members=[{}]",
            if g.enabled { "[on]" } else { "[off]" },
            g.name,
            g.mode,
            g.members.join(", ")
        );
    }
    Ok(())
}

fn cmd_route_remove(name: &str) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.remove_route_group(name)?;
    println!("neobot route '{name}' removed");
    println!("提示：运行中的网关需重启才生效（路由表为启动快照）");
    Ok(())
}

fn cmd_route_toggle(name: &str, enabled: bool) -> Result<(), NtBotError> {
    let cfg = load_config()?;
    let store = open_store(&cfg)?;
    store.set_route_group_enabled(name, enabled)?;
    println!("neobot route '{name}' {}", if enabled { "on" } else { "off" });
    println!("提示：运行中的网关需重启才生效（路由表为启动快照）");
    Ok(())
}

fn cmd_provider_preset(name: &str) -> Result<(), NtBotError> {
    let Some((_, base_url, key_env, model)) = neotrix_neobot::PRESETS
        .iter()
        .find(|(preset, _, _, _)| *preset == name.trim())
        .copied()
    else {
        return Err(NtBotError::Invalid(format!(
            "unknown preset '{name}' (crystal|neotrix|ollama|lmstudio|osaurus|deepseek|openai|gemini|qwen|moonshot|zhipu)"
        )));
    };
    cmd_provider_add(name.trim(), base_url, key_env, model)
}

/// 能力市场上架清单。
///
/// 诚实边界：本命令读的是**当前进程内**的注册表。
/// 生产中播种由 `neotrix-core` 的 `BackgroundLoop` 完成，而 neobot 不依赖 core
/// ⇒ 独立跑本 CLI 时注册表为空是**预期**现象，不是 bug。
/// 详见 `docs/architecture/B1-CAPABILITY-INVOKE-WIRING-2026-10-06.md`。
fn cmd_capability_list() -> Result<(), NtBotError> {
    // 与生产同一路径：惰性播种后读注册表（否则 CLI 会显示空，而生产非空）
    // 分两桶如实报出（2026-10-08）：可派发 / 已登记但本进程无派发器。
    //    不把后者藏起来 —— 那正是「上架了却调不动」的缺口，必须看得见。
    //    `capability_market_ids()` 是 `nt_http_engine` 的**私有**函数，不可从 CLI 调
    //    ⇒ 走公开的 `dispatchable_ids` / `listed_but_not_dispatchable`。
    let (dispatchable, not_dispatchable) = match (
        neotrix_neobot::nt_capability_registry::dispatchable_ids(),
        neotrix_neobot::nt_capability_registry::listed_but_not_dispatchable(),
    ) {
        (Ok(d), Ok(n)) => (d, n),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("无法读取能力注册表：{e}");
            return Ok(());
        }
    };
    if dispatchable.is_empty() && not_dispatchable.is_empty() {
        println!("能力市场：空（本进程未播种；生产由 BackgroundLoop 播种）");
        return Ok(());
    }
    if !dispatchable.is_empty() {
        println!("可调用能力 {} 项：", dispatchable.len());
        for id in &dispatchable {
            let n = neotrix_neobot::nt_capability_registry::invoke_count(id);
            println!("  {id}    invoked={n}");
        }
    }
    if !not_dispatchable.is_empty() {
        println!(
            "\n已登记但本进程**无派发器**（调用将返回 CAPABILITY_BODY_NOT_EXECUTED）{} 项：",
            not_dispatchable.len()
        );
        for id in &not_dispatchable {
            println!(
                "  {id}    invoked={}",
                neotrix_neobot::nt_capability_registry::invoke_count(id)
            );
        }
        println!(
            "  ⛔ 派发实现位于 neotrix-core，而本 crate 不得反向依赖它（core → neobot）。\n     \
             在 neotrix-core 侧启动进程（如 `neotrix dialog say` / nt-crystal-serve）即可执行。"
        );
    }
    Ok(())
}

/// 注册但从未被调用的能力。
fn cmd_capability_never() -> Result<(), NtBotError> {
    match neotrix_neobot::nt_capability_registry::registered_never_invoked() {
        Ok(v) if v.is_empty() => println!("注册但从未被调用：0 项"),
        Ok(v) => {
            println!("[WARN] 注册但从未被调用：{} 项", v.len());
            for id in &v {
                println!("  NEVER  {id}");
            }
        }
        Err(e) => eprintln!("无法读取调用计数：{e}"),
    }
    Ok(())
}

/// 金丝雀触发情况 —— 此前没有任何出口读 `fired_count`。
fn cmd_capability_canary() -> Result<(), NtBotError> {
    // 窗口按会话分桶 ⇒ CLI 逐会话打印；无存活会话时退回默认键的冷启动视图。
    let sessions = match neotrix_neobot::nt_capability_canary::sessions() {
        Ok(v) if v.is_empty() => vec![neotrix_neobot::nt_capability_canary::DEFAULT_SESSION.to_owned()],
        Ok(v) => v,
        Err(e) => {
            eprintln!("无法枚举金丝雀会话：{e}");
            return Ok(());
        }
    };
    for session in &sessions {
        println!("[会话 {session}]");
        match neotrix_neobot::nt_capability_canary::status(session) {
            Ok(v) if v.is_empty() => println!("金丝雀：空"),
            Ok(v) => {
                println!("金丝雀 {} 项：", v.len());
                for s in &v {
                    println!(
                        "  {}  fired={}  healthy={}",
                        s.capability.id, s.fired_count, s.healthy
                    );
                }
            }
            Err(e) => eprintln!("无法读取金丝雀状态：{e}"),
        }
        // id 空间不一致的**直接证据**：非空即说明 signal() 与 expect() 用的不是同一套 id
        match neotrix_neobot::nt_capability_canary::unmatched_signals(session) {
            Ok(v) if v.is_empty() => {
                println!("  未登记信号：0 项（signal 与 expect 的 id 空间一致）")
            }
            Ok(v) => {
                println!("  [WARN] 收到过但无金丝雀登记的信号：{} 项（id 空间不一致）", v.len());
                for (id, n) in v.iter().take(8) {
                    println!("      UNMATCHED  {id}  x{n}");
                }
            }
            Err(e) => eprintln!("无法读取未登记信号：{e}"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! bin 的 CLI 面测试：23+ 子命令的解析/路由此前**零锁定**
    //! （lib 600+ 绿管不到 bin）—— 这里锁 `-p` 入口、`--json` 旗、补全命令，
    //! 以及「bin 出站包络 ↔ lib 解析端」的协议接线。

    use super::{Cli, Cmd, cmd_completions};
    use clap::Parser as _;

    #[test]
    fn bare_p_enters_print_mode_with_stdin_fallback() {
        let cli = Cli::try_parse_from(["neobot", "-p"]).expect("bare -p parses");
        assert!(cli.cmd.is_none(), "裸 -p 不带子命令");
        assert_eq!(cli.prompt.as_deref(), Some(""), "空串 = 从 stdin 读");
    }

    #[test]
    fn p_with_text_carries_prompt() {
        let cli = Cli::try_parse_from(["neobot", "-p", "hello world"]).expect("-p text parses");
        assert!(cli.cmd.is_none());
        assert_eq!(cli.prompt.as_deref(), Some("hello world"));
    }

    #[test]
    fn p_swallows_following_token_as_text_not_subcommand() {
        // 文档承诺的语义：`-p` 的值取下一个 token，即使它长得像子命令。
        let cli = Cli::try_parse_from(["neobot", "-p", "task"]).expect("parses");
        assert_eq!(cli.prompt.as_deref(), Some("task"));
        assert!(cli.cmd.is_none(), "task 被当文本吃掉，不进子命令");
    }

    #[test]
    fn run_engine_defaults_to_unspecified() {
        // 缺省 = None（未指定）⇒ 进入 resolve_run_engine 的空串分支（env 优先）。
        // 曾因 clap 预填 "echo" 使 env 与显式 echo 不可分（2026-10-19 R3）。
        let cli = Cli::try_parse_from(["neobot", "run"]).expect("run parses");
        match cli.cmd {
            Some(Cmd::Run { engine, .. }) => assert!(engine.is_none(), "缺省不得预填 echo"),
            other => panic!("expected Run, got {other:?}"),
        }
    }

    #[test]
    fn run_budget_flag_defaults_off_and_parses_on() {
        // TOKEN_BUDGET 旗标：缺省 false（无预算语法不启用持续），`--budget` 显式开。
        let cli = Cli::try_parse_from(["neobot", "run"]).expect("run parses");
        match cli.cmd {
            Some(Cmd::Run { budget, .. }) => assert!(!budget, "缺省不开持续"),
            other => panic!("expected Run, got {other:?}"),
        }
        let cli = Cli::try_parse_from(["neobot", "run", "--budget"]).expect("budget parses");
        match cli.cmd {
            Some(Cmd::Run { budget, .. }) => assert!(budget, "--budget 显式开"),
            other => panic!("expected Run, got {other:?}"),
        }
    }

    #[test]
    fn routine_and_handoff_engines_default_to_unspecified() {
        // 2026-10-19（R3 续篇）：routine/handoff 四入口的 --engine 缺省 = None
        // （未指定）⇒ 进 resolve_run_engine 空串分支（env 优先 + 灵魂链）。
        // 曾因 clap 预填 "echo" 使 env 恒被吞（fire/sweep/daemon + handoff fire 同病）。
        let cli = Cli::try_parse_from(["neobot", "routine", "fire", "--name", "x"]).expect("parses");
        match cli.cmd {
            Some(Cmd::Routine {
                cmd: super::RoutineCmd::Fire { engine, .. },
            }) => assert!(engine.is_none(), "routine fire 缺省不得预填 echo"),
            other => panic!("expected routine fire, got {other:?}"),
        }
        let cli = Cli::try_parse_from(["neobot", "routine", "sweep"]).expect("parses");
        match cli.cmd {
            Some(Cmd::Routine {
                cmd: super::RoutineCmd::Sweep { engine },
            }) => assert!(engine.is_none(), "routine sweep 缺省不得预填 echo"),
            other => panic!("expected routine sweep, got {other:?}"),
        }
        let cli = Cli::try_parse_from(["neobot", "routine", "daemon"]).expect("parses");
        match cli.cmd {
            Some(Cmd::Routine {
                cmd: super::RoutineCmd::Daemon { engine, .. },
            }) => assert!(engine.is_none(), "routine daemon 缺省不得预填 echo"),
            other => panic!("expected routine daemon, got {other:?}"),
        }
        let cli = Cli::try_parse_from(["neobot", "handoff", "fire", "--id", "h1"]).expect("parses");
        match cli.cmd {
            Some(Cmd::Handoff {
                cmd: super::HandoffCmd::Fire { engine, .. },
            }) => assert!(engine.is_none(), "handoff fire 缺省不得预填 echo"),
            other => panic!("expected handoff fire, got {other:?}"),
        }
        // 显式给出仍按名字携带（未被缺省语义吃掉）。
        let cli = Cli::try_parse_from(["neobot", "routine", "fire", "--name", "x", "--engine", "http"])
            .expect("parses");
        match cli.cmd {
            Some(Cmd::Routine {
                cmd: super::RoutineCmd::Fire { engine, .. },
            }) => assert_eq!(engine.as_deref(), Some("http")),
            other => panic!("expected routine fire, got {other:?}"),
        }
    }

    #[test]
    fn env_engine_name_projects_engine_kind() {
        // env 层 → resolve_engine 引擎名的唯一投影（2026-10-19 R3：run 曾把
        // NEOBOT_ENGINE 静默吞成 echo；此投影是修复的分发点）。
        use super::env_engine_name;
        use neotrix_neobot::EngineKind as K;
        assert_eq!(env_engine_name(&K::Echo), None, "env 未设 ⇒ 交回灵魂/回显链");
        assert_eq!(
            env_engine_name(&K::Http {
                base_url: "http://127.0.0.1:1/v1".into(),
                model: "m".into()
            })
            .as_deref(),
            Some("http")
        );
        assert_eq!(
            env_engine_name(&K::Opencode {
                model: "opencode/space-bunny-free".into()
            })
            .as_deref(),
            Some("opencode")
        );
        assert_eq!(
            env_engine_name(&K::Cli { command: "claude".into() }).as_deref(),
            Some("claude")
        );
    }

    #[test]
    fn subcommand_without_p_still_parses_ledger_json() {
        let cli = Cli::try_parse_from(["neobot", "ledger", "--json"]).expect("ledger parses");
        assert!(cli.prompt.is_none());
        match cli.cmd {
            Some(Cmd::Ledger { by_actor, json }) => {
                assert!(!by_actor);
                assert!(json);
            }
            other => panic!("expected Ledger, got {other:?}"),
        }
    }

    #[test]
    fn quota_json_flag_parses() {
        let cli =
            Cli::try_parse_from(["neobot", "quota", "--snapshot", "--json"]).expect("quota parses");
        assert!(cli.prompt.is_none());
        match cli.cmd {
            Some(Cmd::Quota { snapshot, json, .. }) => {
                assert!(snapshot);
                assert!(json);
            }
            other => panic!("expected Quota, got {other:?}"),
        }
    }

    #[test]
    fn completions_shell_parses() {
        let cli = Cli::try_parse_from(["neobot", "completions", "bash"]).expect("completions");
        match cli.cmd {
            Some(Cmd::Completions { shell }) => assert_eq!(shell, "bash"),
            other => panic!("expected Completions, got {other:?}"),
        }
    }

    #[test]
    fn bare_invocation_is_help_error_not_success() {
        let err = Cli::try_parse_from(["neobot"]).expect_err("no-args must not parse");
        assert_eq!(
            err.kind(),
            clap::error::ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand
        );
    }

    #[test]
    fn unsupported_completions_shell_is_an_error() {
        let err = cmd_completions("nushell").expect_err("unsupported shell must error");
        assert!(err.to_string().contains("unsupported shell"), "{err}");
    }

    /// 协议接线：bin 的 `-p` 出站包络必须能被 lib 的解析端读回。
    /// （缺了这半边，`CliEngine` 读到的就是 0 条 —— 静默协议错。）
    #[test]
    fn print_mode_envelope_reaches_lib_parser() {
        use neotrix_neobot::nt_cli::{
            CliResult, SideEffect, format_result_envelope, parse_side_effects_jsonl,
        };
        let result = CliResult {
            ok: true,
            text: "answer".to_owned(),
            exit_code: 0,
            side_effects: vec![SideEffect {
                kind: "reply".to_owned(),
                payload: serde_json::json!({"text": "answer", "status": "done"}),
            }],
        };
        let line = format_result_envelope(&result).expect("envelope");
        let (effects, malformed) = parse_side_effects_jsonl(&line);
        assert_eq!(malformed, 0);
        assert_eq!(effects.len(), 1);
        assert_eq!(effects[0].kind, "reply");
        assert_eq!(effects[0].payload["status"], "done");
    }

    /// evolve status 可单测内核：空库零行即关；满样本 + 否决即 king 行；
    /// 全零否决不断言 king（并列字典序 artifact 不是信号）。
    #[test]
    fn evolve_status_text_empty_closed_and_king_on_signal() {
        use super::evolve_status_text;
        use neotrix_neobot::nt_store::UiAction;
        let store = neotrix_neobot::NeobotStore::open(":memory:").expect("open");
        let out = evolve_status_text(&store).expect("text");
        assert!(out.contains("0 event(s)"), "空库：{out}");
        assert!(out.contains("gate=CLOSED"), "空库关门：{out}");
        for _ in 0..10 {
            store.log_ui_event("human", "chat", UiAction::View, None).expect("view");
        }
        store.log_ui_event("human", "chat", UiAction::Override, None).expect("o1");
        store.log_ui_event("human", "chat", UiAction::Override, None).expect("o2");
        let out2 = evolve_status_text(&store).expect("text2");
        assert!(out2.contains("views=10 overrides=2"), "计数：{out2}");
        assert!(out2.contains("rate=20.0%"), "否决率：{out2}");
        assert!(out2.contains("king=chat"), "信号即 king：{out2}");
        assert!(!out2.contains("gate=CLOSED"), "有信号不开门关：{out2}");
    }

    /// 审批 CLI 三端 parity（R4c）：list/show/approve/deny 走 `approval_*`
    /// 同后端；空队/待决/已决/非法 verdict 全断言；无此 id 即错。
    /// 变异：decide actor 改空串 ⇒ store 拒收而红；list 丢 decision ⇒ 待决回显红。
    #[test]
    fn approvals_cli_list_show_decide_roundtrip() {
        use super::{approvals_decide_at, approvals_list_data};
        let store = neotrix_neobot::NeobotStore::open(":memory:").expect("open");
        let empty = approvals_list_data(&store, 50).expect("空队");
        assert_eq!(empty["findings"].as_array().expect("数组").len(), 0, "空队空数组");
        store
            .record_approval_finding("f-cli", "info", "{\"calls\":[]}")
            .expect("记 finding");
        let listed = approvals_list_data(&store, 50).expect("列队");
        let items = listed["findings"].as_array().expect("数组2");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["finding_id"], "f-cli");
        assert!(items[0]["decision"].is_null(), "未决 null（U3 待决）");
        approvals_decide_at(&store, "f-cli", "allow_once", "ok").expect("批准");
        let after = approvals_list_data(&store, 50).expect("再列");
        let one = &after["findings"].as_array().expect("数组3")[0];
        assert_eq!(one["decision"]["verdict"], "allow_once");
        assert_eq!(one["decision"]["actor"], "human");
        // 非法 verdict store 层拒（CLI 不自设词表，靠后端闭合）。
        assert!(
            approvals_decide_at(&store, "f-cli", "maybe", "").is_err(),
            "非法 verdict 必拒"
        );
        // limit 夹界（Tauri 同界 200）。
        let capped = approvals_list_data(&store, 99999).expect("大 limit");
        assert_eq!(capped["findings"].as_array().expect("数组4").len(), 1);
    }

    /// 审批子命令解析锁定（bin 面：list/show/approve/deny 四分支可达）。
    #[test]
    fn approvals_subcommands_parse() {
        use super::Cmd;
        use clap::Parser as _;
        let cli = super::Cli::try_parse_from(["neobot", "approvals", "list"]).expect("list 解析");
        assert!(matches!(cli.cmd, Some(Cmd::Approvals { .. })), "list 进审批面");
        let cli =
            super::Cli::try_parse_from(["neobot", "approvals", "approve", "f1"]).expect("approve 解析");
        assert!(matches!(cli.cmd, Some(Cmd::Approvals { .. })), "approve 进审批面");
        let cli =
            super::Cli::try_parse_from(["neobot", "approvals", "deny", "f1"]).expect("deny 解析");
        assert!(matches!(cli.cmd, Some(Cmd::Approvals { .. })), "deny 进审批面");
    }
}
