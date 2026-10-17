//! 统一进化建议模块 — 重导出 `neotrix_types::evolution` 的核心类型，
//! 供 `l6_meta::nt_core_self` 内部各模块统一引用，避免循环依赖。

pub use neotrix_types::evolution::{
    compute_score, ExecutionPlan, ExecutionResult, ExecutionResultStatus, ProposalSource,
    ProposalStatus, ProposalType, ScoreBreakdown, ScoreWeights, UnifiedEvolutionProposal,
    proposal_id, now_ts,
};