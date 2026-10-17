//! 统一进化建议模块 — 重导出 `neotrix_types::evolution` 的核心类型，
//! 供 `l6_meta::nt_core_self` 内部各模块统一引用，避免循环依赖。

pub use neotrix_types::evolution::{
    compute_score, ExecutionPlan, ExecutionResult, ExecutionResultStatus, ProposalId,
    ProposalSource, ProposalStatus, ProposalType, ScoreBreakdown, ScoreWeights,
    UnifiedEvolutionProposal, proposal_id, now_ts,
};

/// 进化提案池（占位，供 mod.rs 引用）。
#[derive(Debug, Clone, Default)]
pub struct EvolutionProposalPool {
    pub proposals: Vec<UnifiedEvolutionProposal>,
}

impl EvolutionProposalPool {
    pub fn new() -> Self {
        Self { proposals: Vec::new() }
    }
    pub fn add(&mut self, p: UnifiedEvolutionProposal) {
        self.proposals.push(p);
    }
    pub fn statuses(&self) -> Vec<ProposalStatus> {
        self.proposals.iter().map(|p| p.status.clone()).collect()
    }
}
