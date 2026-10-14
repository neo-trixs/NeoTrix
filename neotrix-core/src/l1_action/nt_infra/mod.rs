//! L1 基础设施域（L1 Infrastructure Domain）
//!
//! **立字**（phase-0 清单要求的"先立职责一句话再搬"已落实）：
//! 本域是 L1 内**不服务于任一业务子域**的横切设施——可观测（tracing）、
//! 熔断/降级（breaker）、语义路由底座（semantic_router）、代理身份与能力卡
//! （agent_card）、并发扇出（scatter_gather）、状态持久化（persistence）、
//! 学习回路（learning）、外部系统集成壳（integration）、以及容器化 AI 运行时
//! （ai：boot/inspect/isolate/metrics/oci_runtime）。
//!
//! **边界判据**：一个模块归本域，当且仅当它的消费者**跨子域**且它本身
//! **不依赖任何 nt_act 子域**（依赖方向：子域 → 本域，单向）。
//! 反之若某模块只服务单一子域（如 nt_act_trade），它属该子域，不进本域。
//!
//! **迁移沿革**：2026-10-14 从 `l1_action/` 平级 8 文件 ＋ `nt_infra_ai/`
//! 目录原样迁入（内容零改动，仅路径变更）。目的是让 L1 平级从「文件堆」
//! 变为「子域目录」，`mod.rs` 一眼可读职责分布。
//!
//! **兼容层**：`l1_action::nt_infra_tracing` 等旧路径**不再存在**，全部改走
//! 本门面 `l1_action::nt_infra::nt_tracing`。仓内无 `pub use` 兼容别名——
//! 兼容别名会让旧路径与新路径同时可达，掩盖"引用未跟随迁移"（D2-WAVE23
//! 教训：导出 ≠ 调用）。

pub mod nt_agent_card;
pub mod ai;
pub mod nt_breaker;
pub mod nt_integration;
pub mod nt_learning;
pub mod nt_persistence;
pub mod nt_scatter_gather;
pub mod nt_semantic_router;
pub mod nt_tracing;