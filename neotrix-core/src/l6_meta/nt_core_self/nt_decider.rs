//! 决策模块（占位）。

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecideResult {
    Approve,
    Reject,
    Abstain,
}

/// 决策器（占位）。
pub struct Decider;

impl Decider {
    pub fn new() -> Self {
        Self
    }
    pub fn decide(&self) -> DecideResult {
        DecideResult::Abstain
    }
}

impl Default for Decider {
    fn default() -> Self {
        Self::new()
    }
}
