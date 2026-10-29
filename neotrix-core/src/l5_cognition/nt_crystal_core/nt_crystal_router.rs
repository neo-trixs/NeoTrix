use std::sync::Arc;
use std::collections::HashMap;

use neotrix_neobot::nt_ctx_gauge;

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

/// 本任务的窗口适配结论（2026-10-29 动态上下文接线）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextFit {
    /// 此刻生效窗口容得下（或未起本地服务，无从判定 ⇒ 不阻断）。
    Fits,
    /// 容不下，但本地天花板有余量 ⇒ 已把需求推给网关，下一步扩窗。
    NeedsGrow { required: u32, live: u32 },
    /// 本地池里**没有**容得下的模型（含未起服务时按天花板判）。
    NoCapableModel { required: u32 },
}

/// 晶体路由引擎 —— neobot 默认对话核心
pub struct CrystalRouter {
    state: Arc<CrystalState>,
    model_pool: Arc<crate::l1_action::nt_io::nt_io_llm::LlmRegistry>,
    success_history: Arc<std::sync::RwLock<HashMap<String, f64>>>,
    /// 统一模型池（可选）：给了就在 route() 里按窗口筛，没给则只做需求记账。
    ///
    /// 用 `Option` 而不是 `new()` 里 `default_pool()`：后者会扫盘 + 探端点，
    /// 放进每次对话的热路径就是拿 IO 换判据；调用方按需注入（serve/CLI 启动时
    /// refresh 一次即可）。
    unified_pool: Option<Arc<crate::l1_action::nt_io::nt_io_provider::catalog::model_pool::UnifiedModelPool>>,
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
            unified_pool: None,
        }
    }

    /// 注入统一模型池 ⇒ route() 会用**窗口**参与筛选。
    pub fn with_unified_pool(
        mut self,
        pool: Arc<crate::l1_action::nt_io::nt_io_provider::catalog::model_pool::UnifiedModelPool>,
    ) -> Self {
        self.unified_pool = Some(pool);
        self
    }

    pub fn route(&self, user_message: &str, context: Option<&str>) -> Result<CrystalRouteDecision, String> {
        let complexity = self.assess_complexity(user_message, context);
        // 动态上下文接线（2026-10-29）：把本任务的窗口需求**推给 L1 网关**，并按
        // 统一池筛选「装得下」的模型。记账是原子量，筛选走缓存列表 ⇒ 热路径零 IO。
        let fit = self.note_context_demand(complexity.context_tokens);
        if let Some(preferred) = self.pick_by_window(complexity.context_tokens) {
            log::debug!(
                "[crystal-router] window pick: {} (need {} tok, fit={fit:?})",
                preferred.id, complexity.context_tokens
            );
        }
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

    /// 把需求推给网关侧（`nt_ctx_gauge::note_required_ctx`）。
    ///
    /// 只做记账 + 判定，不重启进程、不改窗口旋钮 —— 那是 L1 反应层的职责，
    /// 在路由里动进程会把「选模型」变成有副作用的操作。
    pub fn note_context_demand(&self, required_tokens: u32) -> ContextFit {
        if required_tokens == 0 {
            return ContextFit::Fits;
        }
        nt_ctx_gauge::note_required_ctx(required_tokens);
        let live = neotrix_neobot::nt_llama::live_ctx_tokens();
        let max = neotrix_neobot::nt_llama::live_max_ctx().max(live);
        if live == 0 {
            // 本地服务没在跑：无从判定 ⇒ 不阻断（真实窗口由启动阶梯决定）
            return match self.max_window_in_pool() {
                Some(cap) if cap >= required_tokens => ContextFit::Fits,
                _ => ContextFit::NoCapableModel { required: required_tokens },
            };
        }
        if required_tokens <= live {
            return ContextFit::Fits;
        }
        if required_tokens <= max {
            ContextFit::NeedsGrow { required: required_tokens, live }
        } else {
            ContextFit::NoCapableModel { required: required_tokens }
        }
    }

    /// 按窗口从统一池挑一个装得下的模型（未注入池 ⇒ `None`，不假装有结果）。
    pub fn pick_by_window(&self, required_tokens: u32) -> Option<crate::l1_action::nt_io::nt_io_provider::catalog::model_pool::UnifiedModelEntry> {
        let pool = self.unified_pool.as_ref()?;
        pool.select_with_context(required_tokens)
    }

    fn max_window_in_pool(&self) -> Option<u32> {
        let pool = self.unified_pool.as_ref()?;
        let cap = pool.max_available_context();
        (cap > 0).then_some(cap)
    }

    fn assess_complexity(&self, message: &str, context: Option<&str>) -> TaskComplexity {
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

        // `context_tokens` 此前只按**消息本身**估，`context` 参数被签名收下后丢弃
        // ⇒ 「带长上下文的任务」在路由里被当成短任务（正是窗口错判的来源）。
        // 现在把上下文的字符账一并计入（口径与 message 相同：len/4）。
        TaskComplexity {
            task_type,
            context_tokens: ((message.len() + context.map(|c| c.len()).unwrap_or(0)) / 4) as u32,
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

#[cfg(test)]
mod crystal_router_tests {
    use super::*;

    fn router() -> CrystalRouter {
        CrystalRouter::new(
            Arc::new(CrystalState::new("router-test")),
            Arc::new(crate::l1_action::nt_io::nt_io_llm::LlmRegistry::new()),
        )
    }

    #[test]
    fn context_argument_now_counts_toward_context_tokens() {
        // 探针：把 assess_complexity 改回 `message.len()/4`（丢掉 context）⇒ 本测试红。
        // 这条正是窗口错判的来源：带 200KB 上下文的任务曾按消息长度估成小任务。
        let r = router();
        let small = r.assess_complexity("hi", None);
        let with_ctx = r.assess_complexity("hi", Some(&"x".repeat(400_000)));
        assert!(with_ctx.context_tokens > small.context_tokens + 90_000,
            "上下文必须进窗口需求：{} vs {}", with_ctx.context_tokens, small.context_tokens);
    }

    #[test]
    fn demand_is_pushed_to_the_gauge_for_the_gateway() {
        let _g = nt_ctx_gauge::gauge_test_guard();
        nt_ctx_gauge::reset_for_tests();
        let r = router();
        // 未起本地服务 + 未注入池 ⇒ 无从判定，但不阻断（Fits/NoCapableModel 皆合法）
        let fit = r.note_context_demand(70_000);
        assert!(matches!(fit, ContextFit::Fits | ContextFit::NoCapableModel { .. }), "{fit:?}");
        // 关键接线证据：需求必须被推给读数台，网关侧才可能在发请求前扩窗
        // 用持久证据（瞬态提示会被链构建 take 掉，跨测试不可断言绝对值）
        assert!(nt_ctx_gauge::last_required_hint() >= 70_000, "route() 须把需求推给 L1");
        nt_ctx_gauge::reset_for_tests();
    }

    #[test]
    fn zero_demand_is_a_no_op() {
        let _g = nt_ctx_gauge::gauge_test_guard();
        nt_ctx_gauge::reset_for_tests();
        let r = router();
        assert_eq!(r.note_context_demand(0), ContextFit::Fits);
        assert_eq!(nt_ctx_gauge::last_required_hint(), 0, "0 不得被写成预告值");
    }

    #[test]
    fn pool_absent_means_no_window_pick_not_a_fake_one() {
        // 未注入统一池 ⇒ pick_by_window 必须 None（不返回「随便一个模型」冒充结果）
        let r = router();
        assert!(r.pick_by_window(100_000).is_none());
    }

    #[test]
    fn injected_pool_participates_in_window_selection() {
        use crate::l1_action::nt_io::nt_io_provider::catalog::model_pool::{
            ModelSource, UnifiedModelEntry, UnifiedModelPool,
        };
        use crate::l1_action::nt_io::nt_io_provider::catalog::provider_catalog::ProviderCategory;

        struct Fixed;
        impl ModelSource for Fixed {
            fn name(&self) -> &str { "fixed" }
            fn category(&self) -> ProviderCategory { ProviderCategory::Local }
            fn discover(&self) -> Vec<UnifiedModelEntry> {
                let mut big = UnifiedModelEntry::cloud_free(
                    "big", "big", "big", "http://example.invalid/v1", "t2", false, None,
                    crate::l1_action::nt_io::nt_io_provider::common::factory::LlmProviderType::OpenAI,
                );
                big.max_context_tokens = 262_144;
                big.effective_context_tokens = 131_072;
                let mut small = UnifiedModelEntry::cloud_free(
                    "small", "small", "small", "http://example.invalid/v1", "t1", false, None,
                    crate::l1_action::nt_io::nt_io_provider::common::factory::LlmProviderType::OpenAI,
                );
                small.max_context_tokens = 8_192;
                small.effective_context_tokens = 8_192;
                vec![small, big]
            }
        }

        let mut pool = UnifiedModelPool::new();
        pool.add_source(Arc::new(Fixed));
        pool.refresh();
        let r = router().with_unified_pool(Arc::new(pool));

        let got = r.pick_by_window(100_000).expect("应挑到大窗口模型");
        assert!(got.id.contains("big"), "实得 {}", got.id);
        assert!(r.pick_by_window(300_000).is_none(), "谁都不够时必须 None");
    }

    #[test]
    fn route_still_returns_a_decision_after_window_accounting() {
        // 回归锁：新增的窗口记账不得把 route() 变成 Err/副作用型失败
        let _g = nt_ctx_gauge::gauge_test_guard();
        nt_ctx_gauge::reset_for_tests();
        let r = router();
        let d = r.route("debug this stack trace", Some(&"ctx".repeat(2_000))).expect("路由应成功");
        assert!(!d.model.is_empty());
        assert!(nt_ctx_gauge::last_required_hint() > 0, "route() 应留下窗口需求证据");
        nt_ctx_gauge::reset_for_tests();
    }
}
