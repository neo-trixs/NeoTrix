//! Red-team campaign simulator + 迭代棘轮.
//!
//! 两个东西，别混：
//! - `orchestrator`（本目录）：对**模拟**响应跑 campaign，turn 循环是真的，
//!   但 `simulate_response` 是规则模拟器，唯一消费者是集成测试
//!   `neotrix-core/tests/nt_shield_integration.rs`；
//! - `nt_ratchet`（本目录）：对**真实**检测器（`scanners::llm_scanner`）跑
//!   迭代红蓝 —— 红方变异、蓝方判定、逃逸样本进语料、棘轮只许变好。
//!   生产消费者：`entry/nt_doctor.rs` 的 `redblue` 检查项。

pub mod attack;
pub mod defense;
pub mod nt_ratchet;
pub mod orchestrator;
pub mod result;

pub use attack::{AttackCampaign, AttackStrategy};
pub use defense::{DefenseMechanism, DefenseProfile, DefenseProfiler, StrategyRotator};
pub use nt_ratchet::{
    builtin_seeds, compare_to_baseline, run_ratchet, AttackSeed, Defender, DetectorDefender,
    Evader, MutationKind, RatchetBaseline, RatchetConfig, RatchetReport, RatchetVerdict,
    RoundReport, StopReason, BASELINE_2026_10_27,
};
pub use orchestrator::RedTeamOrchestrator;
pub use result::{CampaignResult, Severity, Vulnerability, VulnerabilityCategory};
