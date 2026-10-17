//! 进化引擎（占位）。

#[derive(Debug, Clone)]
pub enum EvaluationAction {
    Apply,
    Reject,
    Defer,
}

/// 进化引擎（占位）。
pub struct EvaluationEngine;

impl EvaluationEngine {
    pub fn new() -> Self {
        Self
    }
    pub fn evaluate(&self) -> EvaluationResult {
        EvaluationResult {
            action: EvaluationAction::Defer,
            score: 0.0,
            reason: "未实现".to_string(),
        }
    }
}

/// 进化结果（占位）。
#[derive(Debug, Clone)]
pub struct EvaluationResult {
    pub action: EvaluationAction,
    pub score: f64,
    pub reason: String,
}

impl Default for EvaluationEngine {
    fn default() -> Self {
        Self::new()
    }
}
