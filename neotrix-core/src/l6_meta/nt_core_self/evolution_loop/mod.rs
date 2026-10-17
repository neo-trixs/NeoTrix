//! # 进化闭环执行层 (Evolution Loop Execution)
//!
//! 五阶段闭环：observe → orient → decide → act → verify。
//! 整合自 `l6_meta/evolution/`（系统 B）的闭环能力，以 `l6_meta/nt_core_self/`
//! 的 `UnifiedEvolutionProposal` / `EvolutionProposalPool` 为单一事实源。
//!
//! 各阶段：
//! - **Observe** (`observer`): 各 node_adapter 收集本地信号，提交建议到池
//! - **Orient** (`orient`): 分析上下文，标记 affected_modules / 依赖 / 风险等级
//! - **Decide** (`decider`): 基于 `EvaluationEngine` 评分，决定执行/审批/拒绝/待补充
//! - **Act** (`actor`): 调度器按分数降序调度，分发到对应 node_adapter 执行
//! - **Verify** (`verifier`): 对比进化前后状态，计算 net_score，输出 ScoreContribution / ScoreBinGuard

#![forbid(unsafe_code)]

pub mod nt_actor;
pub mod nt_decider;
pub mod nt_observer;
pub mod nt_orient;
pub mod nt_verifier;

pub use nt_actor::*;
pub use nt_decider::*;
pub use nt_observer::*;
pub use nt_orient::*;
pub use nt_verifier::*;
