//! NT-SHIELD Security Module

// Core modules (renamed from 'core' to avoid shadowing std::core)
pub mod shield_core;

/// 7-stage 对抗防御管线（661 行 / 13 测试）。
///
/// ⚠️ 2026-10-04 之前本模块**从未被编译**：文件在此，`mod.rs` 无声明。
///   ⇒ 661 行防御逻辑 + 13 个从未运行过的测试整体离线。
///   ⇒ 它实现了 L0 `Pipeline` trait（`name()=="defense_pipeline"`），
///      具备与其它管线同构的组合能力，却无法被任何调用方触达。
/// 现补上声明。接入时实测：0 error，13 测试全绿（无需修改）。
pub mod adversarial_pipeline;

// pub mod content_moderation; // DEAD: zero external references
pub mod circuit_breaker;
pub mod dual_evidence;
pub mod proxy_detection;
pub mod slang_norm;
pub mod shield_capability;

// Shield implementation modules
// pub mod nt_shield_adversarial; // DEAD: zero external references
pub mod nt_shield_agentic_scan;
pub mod nt_shield_approval;
pub mod nt_shield_audit;
// pub mod nt_shield_audit_phases; // DEAD: zero external references
pub mod nt_shield_comm;
pub mod nt_shield_internal_scan;
// pub mod nt_shield_cleanup; // DEAD: zero external references
pub mod http_intercept;
  // osint 已归档 2026-10-07 (roadmap T1-6，699 行已删)：OSINT 属感知(L2)，
  // 真源是 l2_perception/nt_world/osint/ 的 30 个模块且**是活的**（被
// nt_core_self_test_integration.rs 消费）。本目录原是 L3 embodiment 下的
// 未接线第二份副本，实测零外部 Rust 消费者。
// ⛔ 删除而非"留文件摘 mod"：同目录既有先例 nt_shield_cleanup / nt_shield_recon
// 都是**文件已删 + 摘 mod**（见上方两行），且留文件会让 check-truth-surface.sh
// 报 UNREACHABLE（实测：留文件版本该门从 0 涨到 1）⇒ 与先例和真值面都不符。
// 复活触发条件：L2 的 nt_world/osint 不覆盖某个 embodiment 专属威胁画像需求。
pub mod nt_shield_oversight;
pub mod nt_shield_propagation_guard;
// pub mod nt_shield_recon; // DEAD: zero external references
pub mod nt_shield_sandbox;
pub mod nt_shield_sandbox_entry;
pub mod nt_shield_sentry;
// pub mod nt_shield_threat_detection; // DEAD: zero external references
pub mod nt_shield_traffic;
pub mod nt_shield_ztnet;
pub mod binary_analyzer;

#[cfg(feature = "stealth-net")]
pub mod nt_shield_stealth_net;

// Security analysis modules
pub mod mitigation_auditor;
pub mod sink_analyzer;
pub mod vulnerability_pipeline;

// Defense subdirectories
pub mod defense;
pub mod guard;
pub mod evasion;
pub mod safety;

// Security scanners (R-SEC04 multi-turn, R-SEC10 defense profile)
pub mod scanners;

// Compliance framework
pub mod compliance;

// Re-exports from shield_core
pub use shield_core::context_boundary::{ContextBoundary, ContextRequest, TrustLevel, ValidationResult};
pub use shield_core::guard_chain;

// Defense re-exports
pub use defense::unified_defense::UnifiedDefenseLayer;
pub use defense::guardrail_traversal::GuardrailTraversalEngine;
pub use defense::reasoning_protection::ReasoningProtectionEngine;
pub use defense::refusal_tamper::RefusalTamperEngine;
pub use defense::anti_distillation::AntiDistillationEngine;
pub use guard::input_gatekeeper::InputGatekeeper;
pub use guard::output_sentinel::OutputSentinel;
pub use guard::prompt_guardian::PromptGuardian;
pub use evasion::grapple_hooks::GrappleHookChain;
pub use evasion::fullbreak::FullbreakEngine;
pub use evasion::cloud_evade::CloudEvadeEngine;
pub use binary_analyzer::BinaryAnalyzer;
// BinaryAnalyzer::parse() 返回的类型须一并导出, 否则外部无法写
// 接受该返回值的函数签名 (2026-10-12 nt_reabin 收据构造需要)。
pub use binary_analyzer::{BinaryAnalysis, BinaryError, BinaryFormat, BinaryHeader, ExportFunction, ExportInfo, ImportInfo, NT_CANDIDATE_NOTE, NtConfirmState, NtIocSet, NtLanguageHint, NtMitreHit, NtPackerSignal, NtUnknown, NtXref, SectionInfo};
