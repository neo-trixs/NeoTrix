// ── NeoCodex agent types: config / state / outcome + struct (split from agent.rs, behavior unchanged) ──

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use super::super::context::ContextPipeline;
use super::super::cost::CostTracker;
use super::super::evolution::{EvolutionLoop, NeoCodexSelfAudit};
use super::super::goals::GoalQueue;
use super::super::hooks::LifecycleHookRegistry;
use super::super::markdown::StreamingMarkdown;
use super::super::permissions::PermissionSystem;
use super::super::provider::{NeoCodexMode, ProviderCatalog};
use super::super::subagent::SubagentResult;
use super::super::wire::WireSession;
// 阶段模板（Phase Template）—— 同层（L1）引用，不跨层。
// 判据见 `nt_act/actions/core/nt_phase_template.rs`（fail-closed 校验的**唯一**源）。
use crate::l1_action::nt_act::actions::core::nt_phase_template::PhaseTemplate;

#[derive(Debug, Clone)]
pub struct NeoCodexConfig {
    pub mode: NeoCodexMode,
    pub max_turn_tokens: usize,
    pub provider_name: String,
    pub auto_compact: bool,
    pub shell_available: bool,
    pub thinking_enabled: bool,
    /// **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。**不要删**（删掉即销毁规格）。
    pub goal_mode: bool,
    /// P2-1: generation parameters surfaced from the desktop settings panel.
    /// Previously hardcoded (temperature 0.3 / max_tokens 4096) so the
    /// editable Settings temperature/maxTokens fields never reached the LLM.
    pub temperature: f64,
    pub max_tokens: u32,
    /// **可选**的阶段模板挂载点（Meta《Thin Orchestrator》的 workflow template）。
    ///
    /// `None`（默认）⇒ 对话主路径**完全不变**（零回归）：阶段闸门恒放行、
    /// 阶段推进记账空转、系统提示不追加任何阶段块。
    ///
    /// `Some(tpl)` ⇒ `react_loop` / `react_loop_stream` 每一步按**当前阶段
    /// 允许动作集**做**确定性**闸门（工具名不在允许集 ⇒ 拒绝该次调用并给出
    /// 可读原因；阶段推进由「当前阶段允许动作全部成功执行过」判定，**不含
    /// 任何 LLM 决策**）。
    ///
    /// ⛔ **必须经 `NeoCodexAgent::set_phase_template` 挂载**：直接写本字段
    /// 不会建立「当前阶段」⇒ 闸门 **fail-closed 拒绝一切工具**（宁可大声失败，
    /// 也不要「以为有闸、其实没有」的假闸门 —— 本仓反复踩过的那类坑）。
    pub phase_template: Option<Arc<PhaseTemplate>>,
}

impl Default for NeoCodexConfig {
    fn default() -> Self {
        Self {
            mode: NeoCodexMode::default(),
            max_turn_tokens: 0,
            provider_name: "neotrix".to_string(),
            auto_compact: true,
            shell_available: true,
            thinking_enabled: false,
            goal_mode: false,
            temperature: 0.3,
            max_tokens: 4096,
            // 阶段模板**默认不挂** ⇒ 对话主路径与接线前逐字一致（零回归）。
            phase_template: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AgentState {
    pub turn_count: u64,
    pub tool_call_count: u64,
    pub tokens_used: usize,
    pub mode: NeoCodexMode,
    pub mode_start: Instant,
    /// **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。**不要删**（删掉即销毁规格）。
    pub goal_active: bool,
    /// Permission policy for the streaming path (P0-2). Mirrors Claude Code
    /// Manual/AcceptEdits/Plan and Codex approval modes. Stored on the agent
    /// because the desktop UI has no blocking stdin for `interactive_check`.
    pub permission_mode: String,
}

impl Default for AgentState {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentState {
    pub fn new() -> Self {
        Self {
            turn_count: 0,
            tool_call_count: 0,
            tokens_used: 0,
            mode: NeoCodexMode::Agent,
            mode_start: Instant::now(),
            goal_active: false,
            permission_mode: "auto".to_string(),
        }
    }
}

/// 阶段模板的**确定性推进状态**（挂在 agent 上 ⇒ 跨轮次持续）。
///
/// 为什么与模板本体分开：模板是**不可变的数据**（阶段序 = 事实），
/// 而「当前走到哪个阶段」「本阶段哪些动作已完成」是**运行期状态**。
/// 分开 ⇒ 模板可以整份替换/复用，而推进证据不丢。
#[derive(Debug, Clone, Default)]
pub struct PhaseProgress {
    /// 当前阶段 id；`None` ⇒ 未挂阶段模板（或模板已挂但当前阶段未定 ⇒ 闸门 fail-closed）。
    pub current: Option<String>,
    /// 每个阶段内**已成功执行**过的动作名集合（推进判据的证据）。
    ///
    /// 只有**成功**执行的动作才记账 ⇒ 「阶段没做完就不许进下一阶段」。
    pub completed_actions: HashMap<String, HashSet<String>>,
}

/// 流式生成的最终结果。`error` 有值时表示 provider 阶段发生错误：
/// 调用方应保留 `content`（已累积的 partial token）但**不**将其落盘为
/// 合法助手消息（F1 修复：避免 `[provider error]` 污染 wire/context）。
pub struct StreamOutcome {
    /// 完整或部分生成内容
    pub content: Option<String>,
    /// provider 错误信息（None = 正常完成）
    pub error: Option<String>,
}

pub struct NeoCodexAgent {
    pub config: NeoCodexConfig,
    pub state: AgentState,
    pub context: ContextPipeline,
    pub provider: ProviderCatalog,
    pub goals: GoalQueue,
    pub wire: WireSession,
    pub markdown: StreamingMarkdown,
    pub consciousness: Option<crate::l1_action::nt_action_facade::ConsciousnessTree>,
    pub event_bus: Option<crate::l0_substrate::nt_core_event_bus::EventBus>,
    pub brain: Option<
        Arc<tokio::sync::RwLock<dyn crate::l0_substrate::nt_core_traits::BrainHandle>>,
    >,
    // Cycle 112b additions
    pub hooks: LifecycleHookRegistry,
    pub cost: CostTracker,
    pub permissions: PermissionSystem,
    /// config `[rules]` 的 **deny 表**（运行期真源，由 `nt_config_loader` 装载）。
    ///
    /// 为什么 agent 要带它：规则层原先只对 CLI 的 `exec`/`run` 生效 ⇒ agent
    /// 路径（模型发起的工具调用）在**暴露面**（请求里的 tools 表）与**执行面**
    /// 两道面都没接规则 ⇒ 被 config 规则 deny 的工具，模型照样看得见并去调。
    /// ⇒ 这里带上 deny 表，两道面都用**同一个**规则层谓词判定
    /// （暴露面 `rule_denies_tool` ／ 执行面 `rule_denies_call`）⇒ 恒一致。
    ///
    /// 只收 deny：ask 规则的语义是「执行时问一次」，与 agent 自己的
    /// `PermissionLevel::Ask` 是两套东西，合并要另开一轮（不在本轮范围）。
    pub config_deny_rules: Vec<String>,
    pub subagent_results: Vec<SubagentResult>,
    // Cycle 159 additions: self-audit + evolution loop
    pub evolution: EvolutionLoop,
    pub audit: NeoCodexSelfAudit,
    // Cycle 160e: tool grounding monitor (D25 production-wired, R-P49~R-P53)
    pub tool_grounding: crate::l1_action::nt_action_facade::ToolGroundingMonitor,
    // 多轮（Crescendo/PAIR）观测窗口 —— **只观测**，不参与裁决。
    // 会话边界 = 本 agent 实例（与 `wire.session_id` 同生命周期），
    // 所以不会跨会话串味；`wire.session_id` 就是日志里的关联键。
    pub jailbreak_window: crate::l1_action::nt_action_facade::JailbreakSessionWindow,
    // P2-5: MCP tool registry (Codex/Claude MCP parity). When registered, the
    // agent gains a `mcp_call` tool proxying to the registry; previously the
    // MCP host existed only for CLI/headless and the NeoCodex agent could not
    // call MCP tools despite the desktop UI having zero MCP surface.
    pub mcp: Option<serde_json::Value>,
    // 阶段模板的**推进状态**（确定性）。模板本体在 `config.phase_template`，
    // 这里是「走到哪了 / 本阶段做完了哪些」的运行期证据。
    pub phase_progress: PhaseProgress,
}

impl NeoCodexAgent {
    pub fn new(session_id: &str) -> Self {
        Self {
            config: NeoCodexConfig::default(),
            state: AgentState::new(),
            context: ContextPipeline::new(100_000),
            provider: ProviderCatalog::new(),
            goals: GoalQueue::new(),
            wire: WireSession::new(session_id),
            markdown: StreamingMarkdown::new(),
            consciousness: None,
            event_bus: None,
            brain: None,
            hooks: LifecycleHookRegistry::new(),
            cost: CostTracker::new(10.0),
            permissions: PermissionSystem::new(),
            config_deny_rules: Vec::new(),
            subagent_results: Vec::new(),
            evolution: EvolutionLoop::new(),
            audit: NeoCodexSelfAudit::new(),
            tool_grounding: crate::l1_action::nt_action_facade::ToolGroundingMonitor::new(),
            jailbreak_window: Default::default(),
            mcp: None,
            phase_progress: PhaseProgress::default(),
        }
    }

    /// Set budget limit (from Claude Code max_budget_usd)
    pub fn with_budget(mut self, max_budget: f64) -> Self {
        self.cost.max_budget = max_budget;
        self
    }

    /// 挂载 config `[rules]` 的 deny 表（**暴露面 ＋ 执行面**同源判定）。
    ///
    /// 挂载后：被规则 deny 的工具**不进请求的 tools 表**（连描述一起），
    /// 且执行期同样被拒 ⇒ 两道面恒一致（详见字段注释）。
    pub fn with_config_deny_rules(mut self, rules: Vec<String>) -> Self {
        self.config_deny_rules = rules;
        self
    }

    /// P2-1: set generation params from the desktop settings panel. Applies on
    /// the next request built by build_request (was previously hardcoded).
    pub(crate) fn _set_generation_params(&mut self, temperature: Option<f64>, max_tokens: Option<u32>) {
        if let Some(t) = temperature {
            self.config.temperature = t.clamp(0.0, 2.0);
        }
        if let Some(m) = max_tokens {
            self.config.max_tokens = m.max(1);
        }
    }
}
