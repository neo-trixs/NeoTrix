use std::sync::Arc;
use std::collections::HashMap;

use crate::l5_cognition::nt_crystal_core::{
    crystal_state::CrystalState,
    nt_persona::NtPersonaProfile,
    evolution::CrystalEvolution,
    EmotionalState,
};

/// TaskComplexity — 晶体自己使用的任务复杂度评估（避免循环依赖）
#[derive(Debug, Clone)]
pub struct TaskComplexity {
    pub task_type: TaskType,
    pub context_tokens: u32,
    pub requires_tools: bool,
    pub requires_deterministic: bool,
    pub latency_budget_ms: u32,
    pub cost_budget_usd: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskType {
    Simple,
    Reasoning,
    CodeGeneration,
    Debugging,
    Creative,
    Analysis,
    Emotional,
    Educational,
    Research,
}

/// 晶体路由决策
#[derive(Debug, Clone)]
pub struct CrystalRouteDecision {
    pub model: String,
    pub provider: String,
    pub reason: String,
    pub use_tools: bool,
    pub requires_sandbox: bool,
    pub complexity_score: u8,
}

/// 晶体路由引擎 —— neobot 默认对话核心
pub struct CrystalRouter {
    state: Arc<CrystalState>,
    model_pool: Arc<crate::l1_action::nt_io::nt_io_llm::LlmRegistry>,
    success_history: Arc<std::sync::RwLock<HashMap<String, f64>>>,
}

impl CrystalRouter {
    pub fn new(
        state: Arc<CrystalState>,
        model_pool: Arc<crate::l1_action::nt_io::nt_io_llm::LlmRegistry>,
    ) -> Self {
        Self {
            state,
            model_pool,
            success_history: Arc::new(std::sync::RwLock::new(HashMap::new())),
        }
    }

    pub fn route(&self, user_message: &str, context: Option<&str>) -> Result<CrystalRouteDecision, String> {
        let complexity = self.assess_complexity(user_message, context);
        // 晶体状态：从 CrystalState 的实际字段读取（非虚构方法调用）。
        // - 进化层：`state.evolution`（直接字段）
        // - 情感态：`state.present.emotional_state`（第六意识层）
        // - 人格：从 identity 派生（无独立 current_persona 方法，按需 derive）
        let evolution: &CrystalEvolution = &self.state.evolution;
        let affect: &EmotionalState = &self.state.present.emotional_state;
        // 人格画像：从当前身份 + 信念/关系派生（derive_persona 需要 NtPersonaInput，
        // 此处用空输入构造默认画像，保持路由零外部依赖；真实 persona 由意识层提供）。
        let persona = NtPersonaProfile::default();

        let decision = self.decide_model(&complexity, &persona, &evolution, &affect)?;

        self.record_decision(&decision, user_message);
        Ok(decision)
    }

    fn assess_complexity(&self, message: &str, _context: Option<&str>) -> TaskComplexity {
        let lower = message.to_lowercase();
        let mut score = 0u8;

        if message.len() > 500 { score += 30; }
        if lower.contains("how") && lower.contains("work") { score += 25; }
        if lower.contains("debug") || lower.contains("fix") { score += 35; }
        if lower.contains("write") && lower.contains("code") { score += 40; }
        if lower.contains("why") || lower.contains("analyze") { score += 30; }
        if lower.contains("feel") || lower.contains("sad") { score += 20; }

        let task_type = if score >= 60 {
            TaskType::Reasoning
        } else if score >= 40 {
            TaskType::CodeGeneration
        } else {
            TaskType::Simple
        };

        TaskComplexity {
            task_type,
            context_tokens: (message.len() / 4) as u32,
            requires_tools: score > 45,
            requires_deterministic: score > 55,
            latency_budget_ms: if score > 60 { 15000 } else { 5000 },
            cost_budget_usd: if score > 70 { 0.08 } else { 0.01 },
        }
    }

    fn decide_model(
        &self,
        complexity: &TaskComplexity,
        _persona: &NtPersonaProfile,
        _evolution: &CrystalEvolution,
        _affect: &EmotionalState,
    ) -> Result<CrystalRouteDecision, String> {
        let (model, provider, reason) = match complexity.task_type {
            TaskType::Simple => ("gpt-4o-mini".to_string(), "openai".to_string(), "简单任务 → gpt-4o-mini".to_string()),
            TaskType::Reasoning => ("claude-3.5-sonnet".to_string(), "anthropic".to_string(), "复杂推理 → Claude 3.5".to_string()),
            TaskType::CodeGeneration => ("deepseek-coder".to_string(), "deepseek".to_string(), "代码生成 → deepseek-coder".to_string()),
            _ => ("gpt-4o".to_string(), "openai".to_string(), "默认模型".to_string()),
        };

        Ok(CrystalRouteDecision {
            model,
            provider,
            reason,
            use_tools: complexity.requires_tools,
            requires_sandbox: complexity.task_type == TaskType::CodeGeneration,
            complexity_score: 60,
        })
    }

    fn record_decision(&self, _decision: &CrystalRouteDecision, _message: &str) {
        // TODO: 写入 crystal memory for self-evolution
    }
}
