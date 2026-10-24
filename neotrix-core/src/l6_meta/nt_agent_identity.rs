//! Agent Identity System — Agent 一等公民身份管理
//!
//! 每个 agent 有持久化 persona (名字/头像/专长/性格/自治级别/成本预算)，
//! 跨会话一致性；KB `agent_identity` namespace 持久化。
//!
//! 设计启发: Cumora (agent-as-teammate) + Munder Difflin (GOD agent routing)

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ─── Persona ────────────────────────────────────────────────────────────────

/// Agent persona — 一等公民身份定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentPersona {
    /// Unique identifier (UUID)
    pub id: String,
    /// Display name (e.g. "研究员", "编码员", "审查员")
    pub name: String,
    /// Avatar URL or emoji
    pub avatar: String,
    /// Specialty domain (e.g. "code_generation", "research", "review")
    pub specialty: String,
    /// Personality description (e.g. "严谨、注重细节、偏好安全方案")
    pub personality: String,
    /// Autonomy level — how much the agent can do without human approval
    pub autonomy: AutonomyLevel,
    /// Cost budget per session (in USD)
    pub cost_budget: f64,
    /// Current status
    pub status: AgentStatus,
    /// LLM provider preference (e.g. "openai", "anthropic", "ollama")
    pub provider: Option<String>,
    /// Model preference (e.g. "gpt-4o", "claude-sonnet-4-20250514")
    pub model: Option<String>,
    /// Custom system prompt prefix
    pub system_prompt: Option<String>,
    /// Tags for search/filter
    pub tags: Vec<String>,
    /// When this persona was created
    pub created_at: u64,
    /// When this persona was last updated
    pub updated_at: u64,
    /// Session count (how many sessions this agent has participated in)
    pub session_count: u64,
    /// Total cost consumed across all sessions
    pub total_cost: f64,
    /// Custom metadata
    pub metadata: HashMap<String, String>,
    /// 人物画像（distilly 熔炼层，六层人格 + 增量 merge + 对话纠正）。
    /// 可选：既有字面量未填时为 `None`，由 `profile()` 惰性给出空画像（向后兼容）。
    #[serde(default)]
    pub profile: Option<PersonaProfile>,
}

/// Persona profile — distilly 熔炼层（六层人格 + 增量 merge + 对话纠正）
///
/// 来源：熔炼自 `titanwings/distilly`（MIT, 2026-10-24 批次 26）。
/// distilly 把"经验 / 判断 / 声音 / 工作方式"蒸馏成 source-grounded 的 Person Profile，
/// 并以六层结构（hard rules → identity → expression → decisions → interpersonal → correction）
/// 组织；"conversation correction" 对话纠正即时写 correction 层并生效。
///
/// 我方已有 `AgentPersona`（名字/专长/性格/预算）覆盖"功能身份"，本结构补"人物画像"——
/// 让 persona 既能执行任务，也能以材料推导出的偏好/语气/纠正项做 source-grounded 表达。
///
/// 设计为 optional（`Option`）以零破坏现有 7 处 `AgentPersona { ... }` 字面量；
/// 未填时 `PersonaProfile::default()` 给出空画像，不影响 `god_agent` / `nt_auto_orchestrator`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PersonaProfile {
    /// 第 0 层：硬规则（不可违反的约束，绝不越界）
    pub hard_rules: Vec<String>,
    /// 第 1 层：身份（"我是谁"，角色锚点）
    pub identity: Vec<String>,
    /// 第 2 层：表达（语气 / 措辞 / 风格 DNA）
    pub expression: Vec<String>,
    /// 第 3 层：决策（决策启发式 / 倾向）
    pub decisions: Vec<String>,
    /// 第 4 层：人际（互动模式 / 边界）
    pub interpersonal: Vec<String>,
    /// 第 5 层：纠正（对话纠正即时写入，永不覆盖既有结论）
    pub correction: Vec<String>,
    /// 来源材料指纹（material-derived provenance，用于"source-grounded"可追溯）
    pub provenance: Vec<String>,
}

impl PersonaProfile {
    /// 增量 merge：distilly 的"append → 分析 delta → merge，never overwrite"。
    /// 新条目去重追加到对应层；`correction` 层只增不删（纠正即时生效，不回写既有结论）。
    pub fn merge_delta(&mut self, delta: &PersonaProfile) {
        let push_unique = |target: &mut Vec<String>, incoming: &[String]| {
            for item in incoming {
                if !target.iter().any(|x| x == item) {
                    target.push(item.clone());
                }
            }
        };
        push_unique(&mut self.hard_rules, &delta.hard_rules);
        push_unique(&mut self.identity, &delta.identity);
        push_unique(&mut self.expression, &delta.expression);
        push_unique(&mut self.decisions, &delta.decisions);
        push_unique(&mut self.interpersonal, &delta.interpersonal);
        // correction 层：对话纠正永不覆盖既有结论（distilly Evolution 不变量）
        push_unique(&mut self.correction, &delta.correction);
        push_unique(&mut self.provenance, &delta.provenance);
    }

    /// 对话纠正：即时写入 correction 层并生效；返回是否新增了一条纠正。
    /// 对应 distilly "Conversation correction → writes to the Correction layer,
    /// takes effect immediately"。
    pub fn apply_correction(&mut self, correction: &str) -> bool {
        if self.correction.iter().any(|x| x == correction) {
            return false;
        }
        self.correction.push(correction.to_string());
        true
    }

    /// source-grounded 表达：从画像派生表达偏好（用于响应前选语气/纠正）。
    /// 返回合并后的表达提示（expression 为主，correction 作为即时覆盖提示）。
    pub fn expression_hint(&self) -> Vec<String> {
        let mut hint = self.expression.clone();
        hint.extend(self.correction.iter().cloned());
        hint
    }
}

impl AgentPersona {
    /// 取人物画像（保证非空，惰性给默认空画像）。
    /// 既有字面量未填 `profile` 时（向后兼容）返回默认空画像。
    pub fn profile(&self) -> &PersonaProfile {
        self.profile.as_ref().unwrap_or(&EMPTY_PROFILE)
    }

    /// 增量 merge 一个画像 delta（distilly 不覆盖语义）。
    /// 若此前无画像，则以 delta 为起点。
    pub fn merge_profile(&mut self, delta: &PersonaProfile) {
        match self.profile.as_mut() {
            Some(p) => p.merge_delta(delta),
            None => self.profile = Some(delta.clone()),
        }
    }
}

/// 共享空画像常量，避免每次构造默认值。
static EMPTY_PROFILE: PersonaProfile = PersonaProfile {
    hard_rules: Vec::new(),
    identity: Vec::new(),
    expression: Vec::new(),
    decisions: Vec::new(),
    interpersonal: Vec::new(),
    correction: Vec::new(),
    provenance: Vec::new(),
};

/// Autonomy level — controls how much the agent can do without human approval
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum AutonomyLevel {
    /// Read-only, no side effects
    ReadOnly,
    /// Can read + write to allowed paths only
    Constrained,
    /// Can read + write + execute with confirmation
    Supervised,
    /// Full autonomy (within cost budget)
    Autonomous,
}

impl AutonomyLevel {
    /// Whether this level allows tool execution
    pub fn allows_tools(&self) -> bool {
        !matches!(self, AutonomyLevel::ReadOnly)
    }

    /// Whether this level allows write operations
    pub fn allows_writes(&self) -> bool {
        matches!(
            self,
            AutonomyLevel::Constrained | AutonomyLevel::Supervised | AutonomyLevel::Autonomous
        )
    }

    /// Whether this level requires human confirmation before writes
    pub fn requires_confirmation(&self) -> bool {
        matches!(self, AutonomyLevel::Supervised)
    }

    /// Numeric score for comparison (higher = more autonomous)
    pub fn score(&self) -> u8 {
        match self {
            AutonomyLevel::ReadOnly => 0,
            AutonomyLevel::Constrained => 1,
            AutonomyLevel::Supervised => 2,
            AutonomyLevel::Autonomous => 3,
        }
    }
}

/// Agent status
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum AgentStatus {
    /// Available for assignment
    Available,
    /// Currently processing a task
    Busy,
    /// Temporarily unavailable (e.g. rate-limited, cooling down)
    Unavailable,
    /// Disabled by user
    Disabled,
}

// ─── Registry ───────────────────────────────────────────────────────────────

/// In-memory agent persona registry with KB persistence
pub struct AgentIdentityRegistry {
    personas: HashMap<String, AgentPersona>,
}

/// KB namespace（模块文档所称的 `agent_identity`；本常量是唯一事实源）。
pub const AGENT_IDENTITY_NS: &str = "agent_identity";
/// KB 内整表存储的 key（一个 JSON 存全部 persona，与 `to_json`/`from_json` 同形）。
pub const AGENT_IDENTITY_KEY: &str = "registry";

impl Default for AgentIdentityRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentIdentityRegistry {
    pub fn new() -> Self {
        Self {
            personas: HashMap::new(),
        }
    }

    /// Register a new persona
    pub fn register(&mut self, persona: AgentPersona) -> Result<(), String> {
        if self.personas.contains_key(&persona.id) {
            return Err(format!("Agent persona '{}' already exists", persona.id));
        }
        self.personas.insert(persona.id.clone(), persona);
        Ok(())
    }

    /// Get a persona by ID
    pub fn get(&self, id: &str) -> Option<&AgentPersona> {
        self.personas.get(id)
    }

    /// Get a mutable persona by ID
    pub fn get_mut(&mut self, id: &str) -> Option<&mut AgentPersona> {
        self.personas.get_mut(id)
    }

    /// List all personas
    pub fn list(&self) -> Vec<&AgentPersona> {
        self.personas.values().collect()
    }

    /// List personas by status
    pub fn list_available(&self) -> Vec<&AgentPersona> {
        self.personas
            .values()
            .filter(|p| p.status == AgentStatus::Available)
            .collect()
    }

    /// List personas by specialty
    pub fn list_by_specialty(&self, specialty: &str) -> Vec<&AgentPersona> {
        self.personas
            .values()
            .filter(|p| p.specialty == specialty)
            .collect()
    }

    /// Update persona status
    pub fn set_status(&mut self, id: &str, status: AgentStatus) -> Result<(), String> {
        let persona = self
            .personas
            .get_mut(id)
            .ok_or_else(|| format!("Agent persona '{}' not found", id))?;
        persona.status = status;
        persona.updated_at = now_secs();
        Ok(())
    }

    /// Record a session completion (increment count, add cost)
    pub fn record_session(&mut self, id: &str, cost: f64) -> Result<(), String> {
        let persona = self
            .personas
            .get_mut(id)
            .ok_or_else(|| format!("Agent persona '{}' not found", id))?;
        persona.session_count += 1;
        persona.total_cost += cost;
        persona.updated_at = now_secs();
        Ok(())
    }

    /// Remove a persona
    pub fn remove(&mut self, id: &str) -> Option<AgentPersona> {
        self.personas.remove(id)
    }

    /// Select best agent for a task based on specialty match + availability + cost
    pub fn select_best(&self, task_specialty: &str) -> Option<&AgentPersona> {
        let mut candidates: Vec<&AgentPersona> = self
            .personas
            .values()
            .filter(|p| {
                p.status == AgentStatus::Available
                    && p.autonomy.allows_tools()
                    && (p.specialty == task_specialty || p.tags.contains(&task_specialty.to_string()))
            })
            .collect();

        // Sort by: specialty exact match first, then by cost (cheapest first), then by session count (least experienced first)
        candidates.sort_by(|a, b| {
            let a_exact = if a.specialty == task_specialty { 0 } else { 1 };
            let b_exact = if b.specialty == task_specialty { 0 } else { 1 };
            a_exact
                .cmp(&b_exact)
                .then_with(|| a.cost_budget.partial_cmp(&b.cost_budget).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| b.session_count.cmp(&a.session_count)) // prefer less experienced
        });

        candidates.into_iter().next()
    }

    /// Serialize all personas to JSON for KB persistence
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string(&self.personas).map_err(|e| e.to_string())
    }

    /// Deserialize personas from JSON
    pub fn from_json(json: &str) -> Result<Self, String> {
        let personas: HashMap<String, AgentPersona> =
            serde_json::from_str(json).map_err(|e| e.to_string())?;
        Ok(Self { personas })
    }

    /// 从 KB 读回全部 persona（`agent_identity` namespace）。
    ///
    /// 无记录 ⇒ 返回空注册表（**不是错误**：首次运行没有 persona 是正常状态，
    /// 报错会让调用方把「还没写过」误当故障）。记录损坏 ⇒ 返回 Err（不静默吞，
    /// 否则会用空表覆盖掉用户已有的画像）。
    pub fn load_from_kb(
        kb: &crate::l6_meta::nt_l4_facade::KnowledgeBase,
    ) -> Result<Self, String> {
        match kb.kv_get(AGENT_IDENTITY_NS, AGENT_IDENTITY_KEY)? {
            Some(json) => Self::from_json(&json),
            None => Ok(Self::new()),
        }
    }

    /// 把全部 persona 写回 KB（`agent_identity` namespace）。
    ///
    /// 整表覆盖写（与 `to_json` 同形）。空注册表也会写 —— 显式删除最后一个
    /// persona 后必须能被持久化，否则重启会「复活」已删的 persona。
    pub fn save_to_kb(
        &self,
        kb: &crate::l6_meta::nt_l4_facade::KnowledgeBase,
    ) -> Result<(), String> {
        let json = self.to_json()?;
        kb.kv_set(AGENT_IDENTITY_NS, AGENT_IDENTITY_KEY, &json)
    }
}

// ─── Preset Personas (Agent Gallery) ────────────────────────────────────────

impl AgentPersona {
    /// Create a preset persona from a gallery template
    pub fn from_preset(preset: AgentPreset) -> Self {
        let now = now_secs();
        match preset {
            AgentPreset::Coder => Self {
                id: uuid_v4(),
                name: "编码员".to_string(),
                avatar: "💻".to_string(),
                specialty: "code_generation".to_string(),
                personality: "严谨、高效、偏好简洁实现".to_string(),
                autonomy: AutonomyLevel::Constrained,
                cost_budget: 5.0,
                status: AgentStatus::Available,
                provider: None,
                model: None,
                system_prompt: Some("你是一个专业的编码助手。优先编写简洁、安全的代码。".to_string()),
                tags: vec!["code".to_string(), "rust".to_string(), "typescript".to_string()],
                created_at: now,
                updated_at: now,
                session_count: 0,
                total_cost: 0.0,
                metadata: HashMap::new(),
                profile: None,
            },
            AgentPreset::Reviewer => Self {
                id: uuid_v4(),
                name: "审查员".to_string(),
                avatar: "🔍".to_string(),
                specialty: "code_review".to_string(),
                personality: "细致、批判性思维、关注安全和架构".to_string(),
                autonomy: AutonomyLevel::ReadOnly,
                cost_budget: 3.0,
                status: AgentStatus::Available,
                provider: None,
                model: None,
                system_prompt: Some("你是一个代码审查专家。关注安全漏洞、架构问题和代码质量。".to_string()),
                tags: vec!["review".to_string(), "security".to_string(), "architecture".to_string()],
                created_at: now,
                updated_at: now,
                session_count: 0,
                total_cost: 0.0,
                metadata: HashMap::new(),
                profile: None,
            },
            AgentPreset::Researcher => Self {
                id: uuid_v4(),
                name: "研究员".to_string(),
                avatar: "🔬".to_string(),
                specialty: "research".to_string(),
                personality: "好奇心强、全面、引用可靠来源".to_string(),
                autonomy: AutonomyLevel::ReadOnly,
                cost_budget: 8.0,
                status: AgentStatus::Available,
                provider: None,
                model: None,
                system_prompt: Some("你是一个研究助手。深入调研，引用可靠来源，避免猜测。".to_string()),
                tags: vec!["research".to_string(), "analysis".to_string(), "writing".to_string()],
                created_at: now,
                updated_at: now,
                session_count: 0,
                total_cost: 0.0,
                metadata: HashMap::new(),
                profile: None,
            },
            AgentPreset::Debugger => Self {
                id: uuid_v4(),
                name: "调试员".to_string(),
                avatar: "🐛".to_string(),
                specialty: "debugging".to_string(),
                personality: "系统化、耐心、先复现再修复".to_string(),
                autonomy: AutonomyLevel::Supervised,
                cost_budget: 4.0,
                status: AgentStatus::Available,
                provider: None,
                model: None,
                system_prompt: Some("你是一个调试专家。系统化排查：复现→定位→修复→验证。".to_string()),
                tags: vec!["debug".to_string(), "diagnostic".to_string(), "troubleshoot".to_string()],
                created_at: now,
                updated_at: now,
                session_count: 0,
                total_cost: 0.0,
                metadata: HashMap::new(),
                profile: None,
            },
            AgentPreset::Architect => Self {
                id: uuid_v4(),
                name: "架构师".to_string(),
                avatar: "🏗️".to_string(),
                specialty: "architecture".to_string(),
                personality: "全局视野、权衡利弊、文档驱动".to_string(),
                autonomy: AutonomyLevel::Supervised,
                cost_budget: 10.0,
                status: AgentStatus::Available,
                provider: None,
                model: None,
                system_prompt: Some("你是一个系统架构师。设计模块边界、数据流、API 契约。".to_string()),
                tags: vec!["architecture".to_string(), "design".to_string(), "system".to_string()],
                created_at: now,
                updated_at: now,
                session_count: 0,
                total_cost: 0.0,
                metadata: HashMap::new(),
                profile: None,
            },
            AgentPreset::Writer => Self {
                id: uuid_v4(),
                name: "写作者".to_string(),
                avatar: "✍️".to_string(),
                specialty: "documentation".to_string(),
                personality: "清晰、结构化、面向读者".to_string(),
                autonomy: AutonomyLevel::Constrained,
                cost_budget: 3.0,
                status: AgentStatus::Available,
                provider: None,
                model: None,
                system_prompt: Some("你是一个技术写作者。创建清晰、结构化的文档和注释。".to_string()),
                tags: vec!["docs".to_string(), "writing".to_string(), "tutorial".to_string()],
                created_at: now,
                updated_at: now,
                session_count: 0,
                total_cost: 0.0,
                metadata: HashMap::new(),
                profile: None,
            },
        }
    }
}

/// Preset agent gallery templates
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentPreset {
    Coder,
    Reviewer,
    Researcher,
    Debugger,
    Architect,
    Writer,
}

impl AgentPreset {
    /// All available presets
    pub fn all() -> Vec<Self> {
        vec![
            Self::Coder,
            Self::Reviewer,
            Self::Researcher,
            Self::Debugger,
            Self::Architect,
            Self::Writer,
        ]
    }

    /// Display name
    pub fn display_name(&self) -> &str {
        match self {
            Self::Coder => "编码员",
            Self::Reviewer => "审查员",
            Self::Researcher => "研究员",
            Self::Debugger => "调试员",
            Self::Architect => "架构师",
            Self::Writer => "写作者",
        }
    }

    /// Description
    pub fn description(&self) -> &str {
        match self {
            Self::Coder => "高效的编码助手，编写简洁安全的代码",
            Self::Reviewer => "细致的代码审查专家，关注安全和架构",
            Self::Researcher => "全面的研究助手，引用可靠来源",
            Self::Debugger => "系统化调试专家，先复现再修复",
            Self::Architect => "全局架构师，设计模块边界和数据流",
            Self::Writer => "技术写作者，创建清晰的文档",
        }
    }
}

// ─── Cost Gate ──────────────────────────────────────────────────────────────

/// Spend gate — 人类审批阈值
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpendGate {
    /// Per-session cost limit (USD) — agent cannot exceed without human approval
    pub session_limit: f64,
    /// Per-day cost limit (USD)
    pub daily_limit: f64,
    /// Per-agent lifetime cost limit (USD)
    pub lifetime_limit: f64,
    /// Whether to auto-disable agent when budget exceeded
    pub auto_disable: bool,
}

impl Default for SpendGate {
    fn default() -> Self {
        Self {
            session_limit: 10.0,
            daily_limit: 50.0,
            lifetime_limit: 1000.0,
            auto_disable: true,
        }
    }
}

impl SpendGate {
    /// Check if a proposed cost is within budget
    pub fn check(&self, proposed: f64, session_spent: f64, daily_spent: f64, lifetime_spent: f64) -> SpendVerdict {
        let total_session = session_spent + proposed;
        let total_daily = daily_spent + proposed;
        let total_lifetime = lifetime_spent + proposed;

        if total_session > self.session_limit {
            return SpendVerdict::ExceedsSessionLimit {
                proposed,
                limit: self.session_limit,
                current: session_spent,
            };
        }
        if total_daily > self.daily_limit {
            return SpendVerdict::ExceedsDailyLimit {
                proposed,
                limit: self.daily_limit,
                current: daily_spent,
            };
        }
        if total_lifetime > self.lifetime_limit {
            return SpendVerdict::ExceedsLifetimeLimit {
                proposed,
                limit: self.lifetime_limit,
                current: lifetime_spent,
            };
        }
        SpendVerdict::Allowed {
            remaining_session: self.session_limit - total_session,
            remaining_daily: self.daily_limit - total_daily,
        }
    }

    /// 预算水位（evey-cost-guard 熔炼：80% 预警 / 100% 拦截）。
    ///
    /// 与 `check` 的分工：`check` 判「这次还能不能花」（拒绝即 `SpendVerdict`），
    /// 本函数判「现在离上限多远」（供 UI/日志提前预警）。两者共用同一量纲，
    /// 故 `check` 拒绝时本函数必然 ≥ `Exceeded`，不会出现「预警说没事、实际被拦」。
    ///
    /// 阈值刻意写死 80%（上游 `evey-cost-guard` 的语义）；要改口径须同时改测试，
    /// 避免阈值漂移后预警静默失效。
    pub fn water_level(
        &self,
        proposed: f64,
        session_spent: f64,
        daily_spent: f64,
        lifetime_spent: f64,
    ) -> BudgetWaterLevel {
        let total_session = session_spent + proposed;
        let total_daily = daily_spent + proposed;
        let total_lifetime = lifetime_spent + proposed;

        let ratio = |spent: f64, limit: f64| -> f64 {
            if limit <= 0.0 {
                // 上限为 0 = 不允许任何花费；有花费即视为超限（不除零）。
                if spent > 0.0 { f64::INFINITY } else { 0.0 }
            } else {
                spent / limit
            }
        };
        let worst = ratio(total_session, self.session_limit)
            .max(ratio(total_daily, self.daily_limit))
            .max(ratio(total_lifetime, self.lifetime_limit));

        if worst >= 1.0 {
            BudgetWaterLevel::Exceeded
        } else if worst >= WARN_THRESHOLD {
            BudgetWaterLevel::Warning
        } else {
            BudgetWaterLevel::Normal
        }
    }
}

/// 预算预警阈值（80%，熔炼自 `42-evey/hermes-plugins` 的 `evey-cost-guard`）。
pub const WARN_THRESHOLD: f64 = 0.8;

/// 预算水位：正常 / 接近上限（≥80%）/ 已超限（≥100%）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BudgetWaterLevel {
    Normal,
    Warning,
    Exceeded,
}

impl BudgetWaterLevel {
    /// 是否需要向用户/日志提示（Warning 与 Exceeded 都要）。
    pub fn needs_alert(&self) -> bool {
        !matches!(self, BudgetWaterLevel::Normal)
    }
}

/// Spend gate verdict
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SpendVerdict {
    Allowed {
        remaining_session: f64,
        remaining_daily: f64,
    },
    ExceedsSessionLimit {
        proposed: f64,
        limit: f64,
        current: f64,
    },
    ExceedsDailyLimit {
        proposed: f64,
        limit: f64,
        current: f64,
    },
    ExceedsLifetimeLimit {
        proposed: f64,
        limit: f64,
        current: f64,
    },
}

impl SpendVerdict {
    pub fn is_allowed(&self) -> bool {
        matches!(self, SpendVerdict::Allowed { .. })
    }
}

// ─── Helpers ────────────────────────────────────────────────────────────────

pub use crate::l0_substrate::nt_core_time::now_secs;

fn uuid_v4() -> String {
    uuid::Uuid::new_v4().to_string()
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_autonomy_levels() {
        assert!(!AutonomyLevel::ReadOnly.allows_tools());
        assert!(AutonomyLevel::Constrained.allows_tools());
        assert!(AutonomyLevel::Constrained.allows_writes());
        assert!(AutonomyLevel::Supervised.requires_confirmation());
        assert!(!AutonomyLevel::Autonomous.requires_confirmation());
    }

    #[test]
    fn test_registry_crud() {
        let mut reg = AgentIdentityRegistry::new();
        let persona = AgentPersona::from_preset(AgentPreset::Coder);
        let id = persona.id.clone();

        assert!(reg.register(persona).is_ok());
        assert!(reg.get(&id).is_some());
        assert_eq!(reg.list().len(), 1);

        assert!(reg.set_status(&id, AgentStatus::Busy).is_ok());
        assert_eq!(reg.get(&id).unwrap().status, AgentStatus::Busy);

        assert!(reg.record_session(&id, 0.5).is_ok());
        assert_eq!(reg.get(&id).unwrap().session_count, 1);
        assert_eq!(reg.get(&id).unwrap().total_cost, 0.5);

        assert!(reg.remove(&id).is_some());
        assert!(reg.get(&id).is_none());
    }

    #[test]
    fn test_registry_duplicate_rejected() {
        let mut reg = AgentIdentityRegistry::new();
        let p1 = AgentPersona::from_preset(AgentPreset::Coder);
        let p2 = AgentPersona::from_preset(AgentPreset::Reviewer);
        // Force same ID
        let mut p2 = p2;
        p2.id = p1.id.clone();

        assert!(reg.register(p1).is_ok());
        assert!(reg.register(p2).is_err());
    }

    #[test]
    fn test_select_best() {
        let mut reg = AgentIdentityRegistry::new();

        let mut p1 = AgentPersona::from_preset(AgentPreset::Coder);
        p1.cost_budget = 5.0;
        p1.status = AgentStatus::Available;

        let mut p2 = AgentPersona::from_preset(AgentPreset::Coder);
        p2.cost_budget = 2.0;
        p2.status = AgentStatus::Available;

        let mut p3 = AgentPersona::from_preset(AgentPreset::Reviewer);
        p3.status = AgentStatus::Available;

        reg.register(p1).unwrap();
        reg.register(p2).unwrap();
        reg.register(p3).unwrap();

        // Should select cheapest coder
        let best = reg.select_best("code_generation").unwrap();
        assert_eq!(best.cost_budget, 2.0);

        // Should not select reviewer for code task
        let best = reg.select_best("code_generation").unwrap();
        assert_ne!(best.specialty, "code_review");
    }

    #[test]
    fn test_preset_gallery() {
        let presets = AgentPreset::all();
        assert_eq!(presets.len(), 6);

        for preset in presets {
            let persona = AgentPersona::from_preset(preset);
            assert!(!persona.id.is_empty());
            assert!(!persona.name.is_empty());
            assert!(!persona.avatar.is_empty());
        }
    }

    #[test]
    fn test_spend_gate() {
        let gate = SpendGate {
            session_limit: 10.0,
            daily_limit: 50.0,
            lifetime_limit: 1000.0,
            auto_disable: true,
        };

        // Under limit
        let v = gate.check(5.0, 0.0, 0.0, 0.0);
        assert!(v.is_allowed());

        // Over session limit
        let v = gate.check(5.0, 8.0, 0.0, 0.0);
        assert!(!v.is_allowed());

        // Over daily limit
        let v = gate.check(5.0, 0.0, 48.0, 0.0);
        assert!(!v.is_allowed());
    }

    #[test]
    fn test_serialization_roundtrip() {
        let mut reg = AgentIdentityRegistry::new();
        reg.register(AgentPersona::from_preset(AgentPreset::Coder))
            .unwrap();
        reg.register(AgentPersona::from_preset(AgentPreset::Researcher))
            .unwrap();

        let json = reg.to_json().unwrap();
        let reg2 = AgentIdentityRegistry::from_json(&json).unwrap();

        assert_eq!(reg.list().len(), reg2.list().len());
    }

    #[test]
    fn test_persona_profile_default_when_none() {
        // 既有字面量未填 profile 时应惰性给出空画像（向后兼容）
        let persona = AgentPersona::from_preset(AgentPreset::Coder);
        assert_eq!(persona.profile().hard_rules.len(), 0);
        assert_eq!(persona.profile().expression.len(), 0);
        assert_eq!(persona.profile().correction.len(), 0);
    }

    #[test]
    fn test_profile_merge_delta_dedup() {
        let mut base = PersonaProfile {
            expression: vec!["concise".to_string()],
            ..Default::default()
        };
        let delta = PersonaProfile {
            expression: vec!["concise".to_string(), "warm".to_string()],
            hard_rules: vec!["never leak keys".to_string()],
            ..Default::default()
        };
        base.merge_delta(&delta);
        // 既有 "concise" 去重，新增 "warm" + hard_rules
        assert_eq!(base.expression, vec!["concise".to_string(), "warm".to_string()]);
        assert_eq!(base.hard_rules, vec!["never leak keys".to_string()]);
    }

    #[test]
    fn test_profile_merge_correction_never_overwrites() {
        // distilly 不变量：correction 层只增不删，merge 不回写既有结论
        let mut base = PersonaProfile {
            correction: vec!["do not use goto".to_string()],
            ..Default::default()
        };
        let delta = PersonaProfile {
            correction: vec!["do not use goto".to_string(), "prefer tabs".to_string()],
            ..Default::default()
        };
        base.merge_delta(&delta);
        assert_eq!(
            base.correction,
            vec!["do not use goto".to_string(), "prefer tabs".to_string()]
        );
    }

    #[test]
    fn test_persona_apply_correction_immediate_and_idempotent() {
        let mut persona = AgentPersona::from_preset(AgentPreset::Reviewer);
        // 经 merge_profile 注入空画像（from_preset 默认 profile=None）
        persona.merge_profile(&PersonaProfile::default());
        // 首次纠正：生效，返回 true
        assert!(persona.profile.as_mut().unwrap().apply_correction("be stricter on edge cases"));
        // 重复纠正：已存在，返回 false（即时生效不重复追加）
        assert!(!persona.profile.as_mut().unwrap().apply_correction("be stricter on edge cases"));
        assert_eq!(persona.profile().correction.len(), 1);
    }

    #[test]
    fn test_persona_merge_profile_seed_from_delta() {
        // 此前无画像：以 delta 为起点
        let mut persona = AgentPersona::from_preset(AgentPreset::Coder);
        let delta = PersonaProfile {
            identity: vec!["senior backend".to_string()],
            ..Default::default()
        };
        persona.merge_profile(&delta);
        assert_eq!(persona.profile().identity, vec!["senior backend".to_string()]);
    }

    #[test]
    fn test_profile_backward_compat_json_without_profile_field() {
        // 旧版 JSON（无 profile 字段）应能反序列化（#[serde(default)]）
        let json = r#"{"id":"x","name":"n","avatar":"a","specialty":"s","personality":"p","autonomy":"Constrained","cost_budget":1.0,"status":"Available","created_at":0,"updated_at":0,"session_count":0,"total_cost":0.0,"metadata":{},"tags":[]}"#;
        let reg = AgentIdentityRegistry::from_json(&format!("{{\"x\":{}}}", json)).unwrap();
        assert!(reg.get("x").is_some());
        assert_eq!(reg.get("x").unwrap().profile(), &PersonaProfile::default());
    }

    /// 内存 KB（`:memory:`）—— 不碰用户真库。
    fn mem_kb() -> crate::l6_meta::nt_l4_facade::KnowledgeBase {
        crate::l6_meta::nt_l4_facade::KnowledgeBase::open(Some(
            std::path::PathBuf::from(":memory:"),
        ))
        .expect("in-memory kb")
    }

    #[test]
    fn test_kb_roundtrip_preserves_profile() {
        let kb = mem_kb();
        let mut reg = AgentIdentityRegistry::new();
        let mut persona = AgentPersona::from_preset(AgentPreset::Coder);
        persona.merge_profile(&PersonaProfile {
            expression: vec!["简洁".to_string()],
            correction: vec!["不使用 goto".to_string()],
            ..Default::default()
        });
        let id = persona.id.clone();
        reg.register(persona).unwrap();
        reg.save_to_kb(&kb).expect("save");

        let loaded = AgentIdentityRegistry::load_from_kb(&kb).expect("load");
        let restored = loaded.get(&id).expect("persona 存在");
        assert_eq!(restored.profile().expression, vec!["简洁".to_string()]);
        assert_eq!(restored.profile().correction, vec!["不使用 goto".to_string()]);
    }

    #[test]
    fn test_kb_load_empty_returns_empty_registry_not_error() {
        // 首次运行：无记录是正常状态，不得报错（否则调用方会把「还没写过」当故障）
        let kb = mem_kb();
        let loaded = AgentIdentityRegistry::load_from_kb(&kb).expect("空库不是错误");
        assert_eq!(loaded.list().len(), 0);
    }

    #[test]
    fn test_kb_save_empty_registry_persists_deletion() {
        // 删光后必须能持久化，否则重启会「复活」已删 persona
        let kb = mem_kb();
        let mut reg = AgentIdentityRegistry::new();
        reg.register(AgentPersona::from_preset(AgentPreset::Coder))
            .unwrap();
        reg.save_to_kb(&kb).expect("save 1");
        reg.remove(&reg.list()[0].id.clone());
        reg.save_to_kb(&kb).expect("save empty");

        let loaded = AgentIdentityRegistry::load_from_kb(&kb).expect("load");
        assert_eq!(loaded.list().len(), 0, "删除必须持久化，不得复活");
    }

    #[test]
    fn test_kb_corrupt_record_is_error_not_silent_empty() {
        // 记录损坏必须报错：静默返回空表会让调用方用空表覆盖用户画像
        let kb = mem_kb();
        kb.kv_set(AGENT_IDENTITY_NS, AGENT_IDENTITY_KEY, "{not json")
            .expect("写入损坏记录");
        assert!(AgentIdentityRegistry::load_from_kb(&kb).is_err());
    }

    #[test]
    fn test_water_level_thresholds() {
        let gate = SpendGate {
            session_limit: 10.0,
            daily_limit: 100.0,
            lifetime_limit: 1000.0,
            auto_disable: true,
        };
        // 0% → Normal
        assert_eq!(gate.water_level(0.0, 0.0, 0.0, 0.0), BudgetWaterLevel::Normal);
        // 79% → Normal（阈值下沿）
        assert_eq!(gate.water_level(7.9, 0.0, 0.0, 0.0), BudgetWaterLevel::Normal);
        // 80% → Warning（阈值恰好命中）
        assert_eq!(gate.water_level(8.0, 0.0, 0.0, 0.0), BudgetWaterLevel::Warning);
        // 99% → Warning
        assert_eq!(gate.water_level(9.9, 0.0, 0.0, 0.0), BudgetWaterLevel::Warning);
        // 100% → Exceeded
        assert_eq!(gate.water_level(10.0, 0.0, 0.0, 0.0), BudgetWaterLevel::Exceeded);
    }

    #[test]
    fn test_water_level_never_contradicts_check() {
        // 不变量：check 拒绝 ⇒ water_level 必为 Exceeded（预警不得比拦截更宽松）
        let gate = SpendGate::default();
        let cases = [
            (5.0, 8.0, 0.0, 0.0),    // 超 session
            (5.0, 0.0, 48.0, 0.0),   // 超 daily
            (5.0, 0.0, 0.0, 999.0),  // 超 lifetime
        ];
        for (proposed, s, d, l) in cases {
            assert!(!gate.check(proposed, s, d, l).is_allowed());
            assert_eq!(
                gate.water_level(proposed, s, d, l),
                BudgetWaterLevel::Exceeded,
                "check 拒绝但水位不是 Exceeded ⇒ 预警与拦截口径不一致"
            );
        }
    }

    #[test]
    fn test_water_level_zero_limit_no_divide_by_zero() {
        let gate = SpendGate {
            session_limit: 0.0,
            daily_limit: 0.0,
            lifetime_limit: 0.0,
            auto_disable: true,
        };
        // 无花费 → Normal（不因 0/0 变 NaN 而误判）
        assert_eq!(gate.water_level(0.0, 0.0, 0.0, 0.0), BudgetWaterLevel::Normal);
        // 有花费 → Exceeded（上限 0 即不允许花）
        assert_eq!(gate.water_level(0.01, 0.0, 0.0, 0.0), BudgetWaterLevel::Exceeded);
    }

    #[test]
    fn test_budget_water_level_needs_alert() {
        assert!(!BudgetWaterLevel::Normal.needs_alert());
        assert!(BudgetWaterLevel::Warning.needs_alert());
        assert!(BudgetWaterLevel::Exceeded.needs_alert());
    }
}
