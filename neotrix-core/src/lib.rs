#![recursion_limit = "256"]
//! # NeoTrix — 选择性矩阵运算架构 (Selective State-Space Agent)
//!
//! 核心公式: `Ψ(t+1) = Select(Ô, x) · Select(M, x) · Ψ(t)`
//!
//! ## 架构（L0–L6 分层，层归属真源 `.neotrix/layer-map.json`）
//!
//! ```text
//! l0_substrate — 基座（事件/遥测/平台抽象）
//! l1_action    — 行动（任务分发/IO/编排）
//! l2_perception— 感知（世界模型/检索/数据源）
//! l3_embodiment— 具身（护盾/执行/安全）
//! l4_emotion   — 情感（记忆/价值/体验）
//! l5_cognition — 认知（晶体核/推理/对话）
//! l6_meta      — 元层（编排/进化/治理）
//! entry/bin/pipeline/server — 组装层（只向下消费，不进分层门）
//! ```
//!
//! 版本号以 workspace `Cargo.toml` 为准（此处不写数字，写数字必腐）。
//! 跨层引用唯一合法通道是消费方本层 facade（详见 `docs/architecture/OWNERSHIP.md`）。
#![forbid(unsafe_code)]
#![deny(unsafe_op_in_unsafe_fn)]
#![warn(clippy::all)]
// 2026-10-08 clippy 大切换：移除 `#![cfg_attr(not(test), deny(warnings))]` —— 它与
// 曾有的 workspace restriction warn桶 叠加出 6812+ 片段警告级错误使 CI 长期失效；
// 留 `warn(clippy::all)` 保持可见，真正的 hard gate 只剩 unsafe_forbid/deny 级别与
// upstream clippy 规则。
// 2026-10-14 收敛实验：`#![allow(dead_code)]` 全局屏蔽死码信号。
// 先降级为 `expect`（有未命中即 warning，盘点用；全命中则自身过期提醒）。
// 若噪音淹没生产告警则回退并记账，见本次报告。
#![expect(dead_code)]
#![allow(
    clippy::module_name_repetitions,
    clippy::manual_clamp,
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::ptr_arg,
    clippy::needless_range_loop,
    clippy::manual_strip,
    clippy::should_implement_trait,
    clippy::len_without_is_empty,
    reason = "legacy allowances — tracked for removal"
)]

#[cfg(feature = "ios-bridge")]
uniffi::setup_scaffolding!();

// Re-export FFI types for uniffi scaffolding visibility
#[cfg(feature = "ios-bridge")]
pub use l0_substrate::ffi::{
    E8ReasoningImpl, VSAHyperCubeImpl, GWTAttentionRouterImpl,
    ConsciousnessTreeImpl, SEALPipelineImpl, KBBridgeImpl,
    SkillTreeImpl, RuneSocketingImpl, ConstellationSystemImpl,
    DualSpecializationImpl, NeoTrixHandle,
};

pub mod server;
pub mod agent;
pub mod skill_loader;
pub mod skill_registry;
pub mod nt_route_features; // D1 深特征路由（纯规则，零模型）
pub mod nt_reuse; // D2 结晶复用率仪表（kv 后端，零 migration）
pub mod nt_mcp_stdio_session; // MCP stdio 会话客户端（Qwen-MM-Plugins 吸收，2026-09-28）
pub mod nt_qwen_mm_manifests; // Qwen-MM-Plugins core/search manifest + 注册胶水（同上）
pub mod neotrix;
pub mod config;
pub mod unified_cmd;
pub mod pipeline;

// 六层架构 (Consciousness-Embodiment-Capability)
pub mod l0_substrate;
pub mod l1_action;
pub mod l2_perception;
pub mod l3_embodiment;
pub mod l4_emotion;
pub mod l5_cognition;
pub mod l6_meta;

#[macro_export]
macro_rules! make_stage {
    ($name:ident) => {
        #[derive(Default)]
        pub struct $name;
        impl $name {
            pub fn new() -> Self { Self }
        }
    };
}

pub use l5_cognition::nt_mind;
pub use l5_cognition::nt_mind::nt_mind::{
    ReasoningBrain, SelfIteratingBrain, SelfEvolver,
};

pub use l1_action::nt_act::nt_act_orchestrator::Orchestrator;

// Re-export modules used by binary targets via direct layer paths
pub use l1_action::nt_io::nt_io_mention;
pub use l2_perception::nt_world::nt_world_crawl;
pub use l2_perception::nt_world::nt_world_search;
pub use l1_action::nt_io::nt_io_session_recovery;
pub use l1_action::nt_io::nt_io_agents_md;
pub use l1_action::nt_io::nt_io_standalone;
pub use l3_embodiment::nt_shield;
pub use l3_embodiment::nt_shield::nt_shield_sentry;
pub use l1_action::nt_io::nt_io_logging;
pub use l1_action::nt_io;
pub use l1_action::nt_io::nt_io_standalone::ReasoningKernel;

// Re-export feature-gated modules for binary/example targets
#[cfg(feature = "stealth-net")]
pub use l3_embodiment::nt_shield::nt_shield_stealth_net;
pub use l3_embodiment::nt_shield::nt_shield_traffic;
pub use l3_embodiment::nt_agent_pool;
pub mod l1_shell;
