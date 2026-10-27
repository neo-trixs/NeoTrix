//! Red-team campaign simulator.
//!
//! 边界（2026-10-27 核实）：
//! - `simulate_response` 是规则模拟器，不是真实模型；
//! - 当前唯一消费者是集成测试 `neotrix-core/tests/nt_shield_integration.rs`，
//!   没有生产接线。要把它当真实攻防迭代用，先接真实被测目标与棘轮。

pub mod attack;
pub mod defense;
pub mod orchestrator;
pub mod result;

pub use attack::{AttackCampaign, AttackStrategy};
pub use defense::{DefenseMechanism, DefenseProfile, DefenseProfiler, StrategyRotator};
pub use orchestrator::RedTeamOrchestrator;
pub use result::{CampaignResult, Severity, Vulnerability, VulnerabilityCategory};
