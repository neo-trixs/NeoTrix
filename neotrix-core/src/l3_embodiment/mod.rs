pub mod nt_shield;
/// L1 Facade — L3 对 L1 共享类型的 re-export 门面
pub mod l1_facade;
pub mod nt_security;
// 从 core/ 迁移
pub mod nt_core_guard_chain;

// ============================================================================
// Absorbed — 从 neotrix-sim 吸收
// ============================================================================
/// Sandbox execution guard — migrated from cli::sandbox (decoupled from CLI types)
pub mod nt_sandbox;
/// Shield enforcer — migrated from cli::shield_enforcer
pub mod nt_shield_enforcer;
/// 跨层错误转换（E0.5/T05：L3 From 实现下沉于此，L0 只留枚举）
pub mod error_conversions;
pub mod nt_agent_pool;
