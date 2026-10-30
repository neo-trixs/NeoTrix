//! NeoBot — 本地独立 agent App 核心.
//!
//! 设计要点：durable 任务租约状态机（lease 认领、心跳续租、失租回收、
//! attempts），fail-closed 网关（先写 audit 再执行，deny 优先、缺省拒绝、
//! 坏规则拒绝），append-only audit（含脱敏与留存清扫），routines（firing 帧、
//! 15min 地板、10 连败自停），computer 工具契约，take-the-wheel 交接审计，
//! 可换引擎（debounce/triage/steer），极简 tool schema（`bash`、
//! `set_turn_status`、3×FS），CLI 即协议（JSONL 副作用回传），调用账本
//! （purpose、measured、status），outbox（attempts、available_at 退避），
//! 引擎失败分类，认领租约。
//!
//! 本地独立保证：默认零网络/零 Docker/零 Postgres/零云端。
//! 持久化只用 SQLite（`~/.neobot/neobot.db`），模型经引擎适配可换
//! （默认 `Echo` 本地回显引擎，`--engine cli` 走本机 CLI）。
//!
//! 单机取舍（刻意）：无 Redis（seen/presence 纯内存）、
//! 无 Postgres（SKIP LOCKED 用 SQLite 原子 UPDATE 代）、无 cron
//! （routines 用 interval）、无 CEL（extra_deny 小 matcher）。

#![forbid(unsafe_code)]

/// ACP 最小闭环（H5.2：stdio JSON-RPC 子进程形态；方法/通知见模块头）。
pub mod nt_acp;
/// turn 内环辅助纯件（H-C 报告门 / H-A steer 盒 / H-E 限时；接线见 nt_agent）。
pub mod nt_turn_assist;
/// 模型价格登记表（H-E 价表：查无即未知，禁止当免费）。
pub mod nt_prices;
pub mod nt_production_kernel;
/// 舰队免疫纯层（antibody 吸收：指纹/脱敏/失败规则/认领/配额/审查门）。
pub mod nt_antibody;
pub mod nt_agent;
/// fork 子 agent（继承父历史、单层递归防护；不宣称保证 cache hit）。
pub mod nt_agent_fork;
pub mod nt_agent_home;
pub mod nt_assembly_audit;
pub mod nt_attachment_context;
pub mod nt_audit;
pub mod nt_baseline;
pub mod nt_base_url_guard;
pub mod nt_cancel;
pub mod nt_capability_canary;
pub mod nt_capability_market;
pub mod nt_dispatch_drive;
pub mod nt_dispatch_spine;
pub mod nt_capability_registry;
pub mod nt_changes;
pub mod nt_channel;
pub mod nt_channel_cmd;
pub mod nt_channel_dispatch;
pub mod nt_channel_serve;
pub mod nt_channel_telegram;
/// 企业微信渠道 —— 非默认 feature（`wecom-channel`）。
///
/// 为什么门控：它需要回调加解密依赖（`aes`/`cbc`/`sha1`），
/// 对只做 telegram 的部署是纯负担；且企业微信的入站**没有拉取 API**，
/// 必须挂回调服务才收得到消息 ⇒ 默认构建它等于「多一份依赖、零可用性」。
///
/// 2026-10-08 起**不再打不存在的端点**（旧实现请求 `/heartbeat`、`/send`），
/// 改为真实的 `/cgi-bin/gettoken` 与 `/cgi-bin/message/send`，并实现
/// 回调验签/解密（`nt_channel_wecom::wecom_crypto`）与进程内收件箱
/// （`WecomInbox`）。`poll()` 从收件箱取消息 —— **没有回调服务时它返回空，
/// 且那是真话**（「还没收到推送」），不再是「永远空且看不出区别」。
#[cfg(feature = "wecom-channel")]
pub mod nt_channel_wecom;
/// 聊天级真加密信封（P2-4 方案 A：X25519 + AES-GCM，建在 nt_identity 之上）。
pub mod nt_chat_crypto;
/// neobot UI 命令路由表（T2：catalog 名 → 后端去向；猜不到的写 Pending）。
pub mod nt_command_map;
pub mod nt_cli;
pub mod nt_cockpit;
pub mod nt_computer;
pub mod nt_config;
pub mod nt_contract_budget;
pub mod nt_contract_registry;
pub mod nt_core;
pub mod nt_cost;
pub mod nt_daemon;
pub mod nt_determinism;
/// DSH 会话 copy-out 源端只读解析（R3-a：zstd→JSONL→typed 事件；未知跳过计数）。
pub mod nt_dsh_session;
/// DSH 迁移 dry-run 报告器（R3-b：扫 harness 根出清单；零写库，坏项点名）。
pub mod nt_dsh_report;
/// DSH 会话导入器（R3-c：清单 → conversations/messages；边车幂等，先验后写）。
pub mod nt_dsh_import;
/// DSH 导入抽样复核（R3-d：三层抽 + 源↔库字节比对；零写库，不符即红项）。
pub mod nt_dsh_verify;

/// 屏幕录制核心（R4c 录屏门）：ffmpeg 驱动，与 `nt-computer-cdp` 的泵同生死律同源。
pub mod nt_screen_record;

#[cfg(feature = "gateway-http")]
pub mod nt_gateway;
pub mod nt_effect_key;
pub mod nt_engine;
pub mod nt_ctx_gauge;
pub mod nt_error;
pub mod nt_evidence;
pub mod nt_export;
pub mod nt_git;
pub mod nt_governance;
pub mod nt_http_engine;
/// 界面文案两张表（P0-1：title_key 的文案真源，缺键返回 None 不回退）。
pub mod nt_i18n;
/// 本机身份编码 + 分发确权 + 中继互认（D-c：每机唯一身份，委托深度恒 1）。
pub mod nt_identity;
pub mod nt_llama;
pub mod nt_memory;
pub mod nt_mcp_bridge;
pub mod nt_output_distill;
/// 主人认证（Touch ID / 登录密码）人本面证明：模型可唤起提示但无法代答；
/// 无图形会话/无 CLT ⇒ 判不可用（fail-closed，不静默放行）。
pub mod nt_owner_auth;
/// 配对亭（P1 配对桥：内存 6 位码 + 5min TTL + 单次会话 token）。
pub mod nt_pairing;
/// 等价门框架骨架（R0-2：录制→回放→字节+错误形比对；自测即消费者）。
pub mod nt_parity;
/// 首扇真门：文件操作 parity（DSH 录制体 vs nth 自有实现）。
pub mod nt_parity_file;
pub mod nt_partial_json;
pub mod nt_panel;
pub use nt_panel::{AgentStatusPanel, PanelOption, Source};
pub mod nt_pdf_ground;
pub mod nt_pet;
pub mod nt_policy;
pub mod nt_plugins;
pub mod nt_op_plugin;
pub mod nt_capability_hub;
pub mod nt_self_forge;
pub mod nt_prompt_guard;
pub mod nt_provider;
pub mod nt_qwen_mm;
pub mod nt_reply_tag;
pub mod nt_routine;
pub mod nt_routing;
/// 本机密钥存储：macOS 钥匙串（按 provider 名）+ 环境变量回退；DB 不落明文。
pub mod nt_secrets;
/// 跨轮工具记忆读侧：把早前几轮的工具事实拼成纯文本块注入下一轮 prompt。
pub mod nt_tool_memory;
/// panic 隔离：把工具/引擎的 panic 转成普通失败（不带走进程）。
pub mod nt_panic_guard;
/// 跨轮历史的机械摘要（被预算挤掉的早期对话压成一段可读文本）。
pub mod nt_history_digest;
/// 持久化跨轮压缩：把最早的对话压成**摘要行**并盖上压缩头（`compaction_head_seq`）。
pub mod nt_compaction;
/// 会话恢复面：把导出包恢复进 data_dir（不覆盖已有会话 + 先备份）。
pub mod nt_restore;
/// 持久委托契约（durable handoff）：契约 + attempts + 重启恢复，永不自动重跑。
pub mod nt_handoff;
/// 编排者模式（Agent/SendMessage/TaskStop 三工具硬白名单，复用 handoff 表）。
pub mod nt_coordinator;
/// 声明式 hook 前检（TORCH 四钩子 + hookify 熔炼）：事件域规则表求值，
/// Warn→Ask / Block→Deny；无命中走既有 gate（执行权留门）。
pub mod nt_hooks;
/// 版本绑定的审批队列（review queue）：持久化 + fail-closed 过期拒。
pub mod nt_review;
/// 三路代码审查（复用/质量/效率；默认只审不改，`--apply` 才修复）。
pub mod nt_review_simplify;
/// 会话级轮次/任务限额（补「无限额 = 失控的账单」缺口）。
pub mod nt_budget;
/// 协调者简报（attention brief）：跨任务的「该看谁」+ 显式 PASS 帧。
pub mod nt_attention;

/// N6.1 P1：provider 额度**只读**探针（只存原始头，不解析不回填）。
pub mod nt_quota_probe;
/// 恢复日志表（durable 落盘宿主）：op 追加 + 完成标记 + 未重放列表。
pub mod nt_journal_store;
/// 知识库只读访问（Obsidian 白名单宿主）：`.md` 清单 + 门控读取，无写 API。
pub mod nt_obsidian_vault;
pub mod nt_run_facts;
pub mod nt_run_trace;
pub mod nt_secret_scan;
pub mod nt_side_chat;
pub mod nt_sidebar;
/// 轻量语法树机制（吸收 tree-sitter/tree-sitter，MIT）：增量编辑游标 +
/// 前序遍历 + 形状查询，服务上下文压缩面（repomix --compress 同款判据）。
pub mod nt_syntax_tree;
/// 符号级代码检索（吸收 oraios/serena 的 SolidLSP，MIT）：文档符号树 +
/// 目录分组 + 名字匹配；模块头声明「不起真 LSP、不宣称语义引用」。
pub mod nt_symbol_index;
/// 上下文打包（吸收 coderamp-labs/gitingest，MIT）：目录树 + 文件内容 + 上限守门 +
/// token 计数；模块头声明「不起真 gitingest、不算 gitignore」。
pub mod nt_context_pack;
pub mod nt_skills;
pub mod nt_skillify;
pub mod nt_diag_stuck;
pub mod nt_memory_layers;
pub mod nt_statusline;
pub mod nt_workflow;
/// auto-dream 三重门控编排（锁/租约/fork/记忆写入全部复用既有件，不自带实现）。
pub mod nt_memory_dream;
pub mod nt_stale_guard;
/// 会话级空转检测（吸收 OpenHands StuckDetector 的四条可用模式）。
pub mod nt_stuck_detect;
pub mod nt_store;
/// 宿主装配点 —— 组件声明的**唯一注册处**（见模块段头的三处「有能力没接线」实测）。
pub mod nt_surface;
/// 仅测试目标编译：测试期临时目录唯一化工具（见模块头「为什么需要它」）。
#[cfg(test)]
mod nt_testutil;
pub mod nt_token_guard;
/// Token 预算自动持续模式（TOKEN_BUDGET，吸收 claude-code-best）：
/// 用户输入 `+500k`/`spend 2M tokens` ⇒ 自动持续工作直到达到目标。
pub mod nt_token_budget;
/// humanlayer/12-factor-agents 设计判据的纯规则审计（零 I/O，不引入上游依赖）。
pub mod nt_twelve_factor;
/// 工具执行的**路径牢笼 + 环境洗白**层（不是容器/沙箱，见模块头「不是什么」）。
pub mod nt_tool_exec;
/// 工具执行的权威证据缓冲 (NTH-A3) —— core 侧 `evidence_ledger` 的 pull 载体。
pub mod nt_tool_evidence;
/// 贸易网关路由表框架（SIM-63）：`/v1/trade/*` 方法+路径→市场类目唯一源；
/// 纯数据，axum 挂载是实现阶段事。
pub mod nt_trade_routes;
/// `trade_call` agent 工具执行面（SIM-69）：模型→路由表 allowlist→core HTTP。
pub mod nt_trade_call;
/// **贸易产品**（独立仓 `nt-trade`）的 agent 调用面：与 `nt_trade_call` 分开
/// （两个后端、两个地址、两个令牌）；只读、闭集放行、失败显式。
pub mod nt_trade_product_call;
/// 贸易域 MCP stdio 服务器（批 VI）：`neobot trade … --stdio` 真宿主，
/// 服务 P1-4 默认采购 MCP 配置（NDJSON JSON-RPC 2.0，工具透传 core HTTP）。
pub mod nt_trade_mcp;
pub mod nt_types;
/// S2 进化环：UI 模式库 + 提案评估机（纯函数，输入为遥测行）。
pub mod nt_ui_patterns;
pub mod nt_vision;
pub mod nt_web;
pub mod nt_workspace;

/// 对话入口（合二为一：neobot 即 neotrix 对话面；`neobot` 二进制与
/// `neotrix dialog` 同律调用，行为一字不差）。
/// 配置（`NEOBOT_DATA_DIR` 等环境覆盖在内）。
pub fn load_config() -> Result<NeobotConfig, NtBotError> {
    NeobotConfig::from_env()
}

/// 打开对话库（幂等建表；路径来自配置）。
pub fn open_store(cfg: &NeobotConfig) -> Result<NeobotStore, NtBotError> {
    let path = cfg.db_path();
    NeobotStore::open(&path.to_string_lossy())
}

pub use nt_agent::run_local_turn;
pub use nt_agent::run_local_turn_as;
pub use nt_agent::run_local_turn_stream;
pub use nt_agent::run_local_turn_stream_as;
pub use nt_assembly_audit::{
    AssemblyAudit, CapabilityAudit, ChannelAudit, ContractAuditView, SurfaceAudit,
};
pub use nt_audit::{redact_detail, AuditDecision, AuditEvent};
// ── 能力市场门面（2026-10-06）──────────────────────────────────────────
// 此前 capability 三模块只有 `pub mod`、**无 `pub use`** ⇒ 外部消费者
// 必须写全路径（core 的 nt_capability_bridge.rs、CLI 都是在写全路径）。
// 与本文件既有惯例（nt_audit / nt_changes 等均有门面）保持一致。
//
// 只导出**外部真实消费过**的符号，不做全量转出——
//    全量转出等于替外部代码决定它需要什么，反而掩盖「哪个被真的用」。
pub use nt_capability_canary::{
    expected_but_unregistered, signal as canary_signal, status as canary_status,
    tick as canary_tick, unmatched_signals, warnings as canary_warnings,
    CanaryCapability, CanaryStatus,
};
pub use nt_capability_market::{blocked as market_blocked, listable as market_listable,
    list_with_calls, MarketEntry};
pub use nt_capability_registry::{
    capability_digest, dispatch_by_capability, invoke_count, lookup as capability_lookup,
    maturity_findings, record_dispatch, registered_never_invoked,
    resolve_by_capability, with_registry,
};

pub use nt_changes::{prune_best_effort, ChangeSink, KIND_EDIT, KIND_READ, KIND_WRITE};
pub use nt_channel::{
    AccessMode, ChannelAdapter, ChannelHealth, ChannelRegistry, InboundMessage, OutboundMessage,
};
pub use nt_channel_telegram::TelegramChannel;
pub use nt_cli::{format_side_effect, parse_side_effect, parse_side_effects_jsonl};
pub use nt_computer::{ComputerAction, ComputerBackend, ComputerCall, NoopBackend};
pub use nt_config::{EngineKind, NeobotConfig, PolicyMode};
pub use nt_core::{
    agent_run, agent_run_with_steps, bearer_for, capabilities_or_default, core_engine,
    core_engine_with_model, core_reload, core_status, discover_free, fetch_capabilities,
    fetch_capabilities_raw, normalize_token_env, pair_core, pair_free, parse_agent_run_result,
    parse_capabilities, summarize_reload, unpair_core, AgentRunResult, CapabilitiesInfo,
    CoreStatus, FreeEntry, FreeVia, TraceRow, AGENT_DEFAULT_STEPS, AGENT_MAX_STEPS, CORE_MODEL,
    DEFAULT_TOKEN_ENV,
};
pub use nt_cost::{cost_for, price_for, CostPolicy};
pub use nt_daemon::{DaemonGate, SteerMsg};
pub use nt_engine::{CliEngine, EngineAdapter, EngineTurn, LocalEchoEngine, OpencodeEngine};
pub use nt_error::{classify_engine_failure, EngineFailureKind, NtBotError};
pub use nt_export::{export_bundle, ExportReport};
pub use nt_git::{GitCommit, GitFile};
pub use nt_http_engine::{HttpEngine, HttpEngineConfig};
pub use nt_policy::{evaluate_policy, Actor, PolicyContext, PolicyDecision};
pub use nt_provider::{
    crystal_api_key, crystal_base_url, pool_models, PoolModel, Provider, NEOTRIX_CORE_MODEL,
    PRESETS,
};
pub use nt_reply_tag::{
    labels_for_turn, normalize_tools, tools_from_trace, usage_for_turn, ReplyMode, TurnLabels,
    TurnUsage,
};
pub use nt_routing::{
    RouteGroup, RouteMode, RoutingEngine, build_engine_by_name,
};
pub use nt_routine::{
    effective_poll_secs, fire_routine, frame_firing, read_firing, run_routine_daemon,
    routine_daemon_health, routine_daemon_tick, sweep_routines, DaemonGuard, DaemonHealth,
    DaemonState, DaemonTick, Routine,
};
pub use nt_handoff::{
    cancel_handoff, claim_handoff, create_handoff, fire_handoff, frame_handoff, handoff_actor,
    recover_interrupted_handoffs, Handoff, HandoffAttempt, HandoffReport, HandoffState,
};
pub use nt_review::{
    decide_review, enqueue_panel, expire_thread_reviews, pending_reviews, ReviewDecision,
};
pub use nt_budget::{
    admit_turn, get_convo_budget, set_convo_budget, BudgetDecision, ConvoBudget,
};
pub use nt_attention::{brief, frame_attention, is_pass, read_subject, render_brief, AttentionItem, AttentionKind, Brief};
pub use nt_cockpit::{snapshot as cockpit_snapshot, Bucket, BucketId, Cockpit, CockpitItem, CostLine, Gate, GateState};
pub use nt_run_trace::{
    run_list, run_trace, ChangeView, RunListView, RunRow, RunTraceView, StepView,
    RUN_CHANGES_LIMIT, RUN_LIST_DEFAULT_LIMIT, RUN_LIST_MAX_LIMIT,
};
pub use nt_side_chat::{first_prompt, inherit_context};
pub use nt_sidebar::{
    builtin_tabs, builtin_viewers, resolve_open, viewer_for, OpenTarget, SidebarTab, TabRegistry,
    ViewerSpec,
};
pub use nt_surface::{
    assemble_with_plugins, builtin_specs, host_bound_needs, AssembledSurfaces, RejectReason, Stage,
    SurfaceKind, SurfaceRejection, SurfaceRegistry, SurfaceSpec, Trust, HOST_VERSION,
};
/// humanlayer/12-factor-agents 设计判据门（纯规则审计，零 I/O）。
pub use nt_twelve_factor::{audit_twelve_factor, format_report, TwelveFactorReport, FactorVerdict};
pub use nt_store::{
    classify_attachment, sanitize_filename, Attachment, BotRow, ChannelRow, Conversation, CorePair,
    FileChange, FileChangeView, GrantRow, LedgerActorSum, LedgerEntry, LedgerSum, NeobotStore,
    PathTally, PendingDelivery, QuotaLimit, QuotaWindow, ATTACH_MAX_BYTES, CLAIM_TTL_SECS,
};
pub use nt_types::{
    AgentTask, TaskStatus, TokenUsage, ToolCall, ToolName, ToolResult, TranscriptItem,
    TranscriptRole, TurnStatus,
};
pub use nt_workspace::{
    jail_join, list_dir, read_text, rel_of, write_text, DirEntry, DirListing, FileText, FileWrite,
    SearchCap, SearchHit, SearchResults,
};
pub mod nt_neocode_session_core;
