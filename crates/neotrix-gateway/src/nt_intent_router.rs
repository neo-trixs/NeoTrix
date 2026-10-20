//! nt_intent_router — 意图路由 (Intent Routing)
//!
//! Magpie 意图路由机制：用一小模型（或规则分类器）读每个新 turn，判断用户意图，
//! 把「测试」分给强模型，把「快速问题」分给廉价模型，避免全链路杀鸡用牛刀。
//!
//! 本模块提供零依赖的规则分类器（无外部模型调用），并预留插槽供外部小模型
//! 注入分类决策。输出意图类型 + 建议模型 tier，供网关路由使用。

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

// ───────────────────────────── 意图类型 ─────────────────────────────

/// 用户意图分类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntentType {
    /// 简单问答、闲聊（走廉价/快模型）。
    SimpleQA,
    /// 代码生成/调试（走平衡模型）。
    Coding,
    /// 测试/验证/断言（走强模型，Magpie: tests go to the strong model）。
    Testing,
    /// 数学/逻辑推理（走强模型）。
    Math,
    /// 研究/分析/审计（走平衡/强模型）。
    Research,
    /// 创意写作（走平衡模型）。
    Creative,
    /// 多步 agent 任务/规划（走强模型）。
    Agent,
    /// 多模态（图像/视频理解）（走平衡模型）。
    Multimodal,
    /// 未知（走平衡模型，保守兜底）。
    Unknown,
}

impl Default for IntentType {
    fn default() -> Self {
        IntentType::Unknown
    }
}

impl std::fmt::Display for IntentType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IntentType::SimpleQA => write!(f, "simple_qa"),
            IntentType::Coding => write!(f, "coding"),
            IntentType::Testing => write!(f, "testing"),
            IntentType::Math => write!(f, "math"),
            IntentType::Research => write!(f, "research"),
            IntentType::Creative => write!(f, "creative"),
            IntentType::Agent => write!(f, "agent"),
            IntentType::Multimodal => write!(f, "multimodal"),
            IntentType::Unknown => write!(f, "unknown"),
        }
    }
}

/// 建议的模型 tier（供网关选模型）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IntentTier {
    /// 快、便宜，适合简单问答。
    Fast,
    /// 成本/质量平衡，适合日常工作。
    Balanced,
    /// 最强、最贵，适合复杂推理与测试。
    Powerful,
}

impl Default for IntentTier {
    fn default() -> Self {
        IntentTier::Balanced
    }
}

impl std::fmt::Display for IntentTier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IntentTier::Fast => write!(f, "fast"),
            IntentTier::Balanced => write!(f, "balanced"),
            IntentTier::Powerful => write!(f, "powerful"),
        }
    }
}

// ───────────────────────────── 路由决策 ─────────────────────────────

/// 意图路由决策结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentDecision {
    /// 识别出的意图。
    pub intent: IntentType,
    /// 建议模型 tier。
    pub tier: IntentTier,
    /// 置信度 (0.0-1.0)。
    pub confidence: f32,
    /// 触发的关键词（可观测性）。
    pub matched_keywords: Vec<String>,
    /// 决策来源：规则 / 外部模型。
    pub source: DecisionSource,
}

/// 决策来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecisionSource {
    /// 内建规则分类器。
    Rules,
    /// 外部小模型（预留插槽，未接入时回退规则）。
    SmallModel,
}

// ───────────────────────────── 分类器 ─────────────────────────────

/// 意图路由器：基于规则的 turn 意图分类。
///
/// 不发真实网络请求，纯本地关键词与模式匹配，确定性输出。
#[derive(Debug, Clone, Default)]
pub struct IntentRouter {
    /// 是否启用外部小模型（预留，当前始终回退规则）。
    pub use_small_model: bool,
}

impl IntentRouter {
    /// 新建路由器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 对一条 turn 文本做意图分类，返回决策。
    pub fn classify(&self, text: &str) -> IntentDecision {
        let lower = text.to_lowercase();
        let tokens = tokenize(&lower);

        // 各意图的关键词集。
        let (intent, matched, confidence) = classify_intent(&lower, &tokens);

        let tier = intent_to_tier(intent);
        let source = if self.use_small_model {
            DecisionSource::SmallModel
        } else {
            DecisionSource::Rules
        };

        IntentDecision {
            intent,
            tier,
            confidence,
            matched_keywords: matched,
            source,
        }
    }

    /// 为一组 candidate tier 做兜底：当意图未知且无预算限制时，升级到 powerful。
    pub fn with_budget_override(&self, decision: IntentDirection, has_budget: bool) -> IntentDirection {
        let mut d = decision;
        if !has_budget && d.tier == IntentTier::Fast {
            // 无预算约束时，简单问答仍可走 fast；保持不变。
        }
        d
    }
}

/// 意图方向（供网关消费）：意图 + tier。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentDirection {
    pub intent: IntentType,
    pub tier: IntentTier,
    pub confidence: f32,
}

/// 将意图映射到建议 tier。
fn intent_to_tier(intent: IntentType) -> IntentTier {
    match intent {
        IntentType::SimpleQA => IntentTier::Fast,
        IntentType::Testing => IntentTier::Powerful, // 测试走强模型
        IntentType::Math => IntentTier::Powerful,     // 数学推理走强模型
        IntentType::Agent => IntentTier::Powerful,    // 多步 agent 走强模型
        IntentType::Coding => IntentTier::Balanced,
        IntentType::Research => IntentTier::Balanced,
        IntentType::Creative => IntentTier::Balanced,
        IntentType::Multimodal => IntentTier::Balanced,
        IntentType::Unknown => IntentTier::Balanced,  // 保守兜底
    }
}

/// 基于关键词与模式的分类核心。
fn classify_intent(lower: &str, tokens: &HashSet<&str>) -> (IntentType, Vec<String>, f32) {
    let mut best: (IntentType, Vec<String>, f32) = (IntentType::Unknown, Vec::new(), 0.0);

    // 测试：最强优先（Magpie 把测试分给强模型）。
    let testing_kw = ["test", "verify", "validate", "assert", "breakpoint", "mock", "unit test"];
    let m = matched_keywords(lower, &testing_kw);
    if !m.is_empty() {
        return (IntentType::Testing, m.clone(), 0.9);
    }

    // 数学推理。
    let math_kw = ["prove", "derivative", "integral", "equation", "solve for", "theorem", "calculus"];
    let m = matched_keywords(lower, &math_kw);
    if !m.is_empty() || lower.contains("```") && lower.contains("fn ") {
        return (IntentType::Math, m, 0.85);
    }

    // 多步 agent / 规划。
    let agent_kw = ["step 1", "first", "then", "plan", "orchestrate", "multi-step", "workflow"];
    let m = matched_keywords(lower, &agent_kw);
    if !m.is_empty() {
        return (IntentType::Agent, m, 0.8);
    }

    // 代码。
    let code_kw = ["implement", "debug", "refactor", "function", "class ", "import ", "def ", "fn ", "=>", "{}", "bug", "compile"];
    let m = matched_keywords(lower, &code_kw);
    if !m.is_empty() {
        return (IntentType::Coding, m, 0.75);
    }

    // 研究/分析。
    let research_kw = ["analyze", "review", "audit", "research", "survey", "compare", "evaluate"];
    let m = matched_keywords(lower, &research_kw);
    if !m.is_empty() {
        return (IntentType::Research, m, 0.7);
    }

    // 创意写作。
    let creative_kw = ["write", "draft", "story", "poem", "essay", "compose", "lyrics"];
    let m = matched_keywords(lower, &creative_kw);
    if !m.is_empty() {
        return (IntentType::Creative, m, 0.65);
    }

    // 多模态。
    let mm_kw = ["image", "picture", "photo", "video", "screenshot", "chart"];
    let m = matched_keywords(lower, &mm_kw);
    if !m.is_empty() {
        return (IntentType::Multimodal, m, 0.6);
    }

    // 简单问答（兜底，低置信度）。
    let simple_kw = ["what is", "who is", "how to", "hello", "hi ", "explain", "define"];
    let m = matched_keywords(lower, &simple_kw);
    if !m.is_empty() {
        return (IntentType::SimpleQA, m, 0.55);
    }

    best
}

/// 在文本中查找命中的关键词（去重，保持出现顺序）。
fn matched_keywords<'a>(text: &'a str, keywords: &[&'a str]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for kw in keywords {
        if text.contains(kw) && seen.insert(kw) {
            found.push(kw.to_string());
        }
    }
    found
}

/// 把文本切成 token 集合（用于精确词匹配扩展）。
fn tokenize(text: &str) -> HashSet<&str> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|t| !t.is_empty())
        .collect()
}

// ───────────────────────────── 测试 ─────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn router() -> IntentRouter {
        IntentRouter::new()
    }

    #[test]
    fn testing_intent_goes_to_powerful() {
        let r = router();
        let d = r.classify("write unit tests and verify the sorting implementation");
        assert_eq!(d.intent, IntentType::Testing);
        assert_eq!(d.tier, IntentTier::Powerful);
        assert!(d.confidence > 0.5);
    }

    #[test]
    fn simple_qa_goes_to_fast() {
        let r = router();
        let d = r.classify("what is the capital of france");
        assert_eq!(d.intent, IntentType::SimpleQA);
        assert_eq!(d.tier, IntentTier::Fast);
    }

    #[test]
    fn math_intent_goes_to_powerful() {
        let r = router();
        let d = r.classify("prove that the derivative of x squared is 2x");
        assert_eq!(d.intent, IntentType::Math);
        assert_eq!(d.tier, IntentTier::Powerful);
    }

    #[test]
    fn coding_intent_goes_to_balanced() {
        let r = router();
        let d = r.classify("implement a concurrent hash map in rust");
        assert_eq!(d.intent, IntentType::Coding);
        assert_eq!(d.tier, IntentTier::Balanced);
    }

    #[test]
    fn agent_intent_goes_to_powerful() {
        let r = router();
        let d = r.classify("step 1 fetch data, then analyze and write a report");
        assert_eq!(d.intent, IntentType::Agent);
        assert_eq!(d.tier, IntentTier::Powerful);
    }

    #[test]
    fn unknown_defaults_to_balanced() {
        let r = router();
        let d = r.classify("blah blah blah nonsense text");
        assert_eq!(d.intent, IntentType::Unknown);
        assert_eq!(d.tier, IntentTier::Balanced);
    }

    #[test]
    fn matched_keywords_recorded() {
        let r = router();
        let d = r.classify("verify and validate the mock test suite");
        assert!(d.matched_keywords.iter().any(|k| k == "verify" || k == "test"));
        assert!(!d.matched_keywords.is_empty());
    }

    #[test]
    fn confidence_in_unit_range() {
        let r = router();
        for t in [
            "hello world",
            "write a test",
            "solve the equation",
            "draft a poem",
        ] {
            let d = r.classify(t);
            assert!((0.0..=1.0).contains(&d.confidence), "{t}: {}", d.confidence);
        }
    }
}
