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
    /// 提交建议（同 id 去重：已存在则替换）—— 对齐 evolution_loop 消费面的 API。
    pub fn submit(&mut self, p: UnifiedEvolutionProposal) {
        if let Some(existing) = self.proposals.iter_mut().find(|x| x.id == p.id) {
            *existing = p;
        } else {
            self.proposals.push(p);
        }
    }
    /// 按 id 查询建议。
    pub fn get(&self, id: &ProposalId) -> Option<&UnifiedEvolutionProposal> {
        self.proposals.iter().find(|p| p.id == *id)
    }
    /// 回写执行结果到对应建议（不改 status，status 由调度器维护）。
    pub fn update_execution_result(&mut self, id: &ProposalId, result: ExecutionResult) {
        if let Some(p) = self.proposals.iter_mut().find(|p| p.id == *id) {
            p.execution_result = Some(result);
        }
    }
    /// 查询尚未终态的建议（New/Evaluated/Queued/InProgress）。
    pub fn pending_proposals(&self) -> Vec<&UnifiedEvolutionProposal> {
        self.proposals
            .iter()
            .filter(|p| {
                matches!(
                    p.status,
                    ProposalStatus::New
                        | ProposalStatus::Evaluated
                        | ProposalStatus::Queued
                        | ProposalStatus::InProgress
                )
            })
            .collect()
    }
    pub fn statuses(&self) -> Vec<ProposalStatus> {
        self.proposals.iter().map(|p| p.status.clone()).collect()
    }
}
