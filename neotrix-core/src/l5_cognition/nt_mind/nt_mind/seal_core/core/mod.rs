pub mod execution_trace;
mod capability;
mod knowledge_source;
mod evaluator;
mod access;
pub mod verified_pivoting;
pub use capability::*;
pub use knowledge_source::*;
pub use evaluator::*;
pub use access::*;

/// Mutable view into a brain's capability vector.
/// Type-erased bridge so that ReasoningEngine does not import ReasoningBrain
/// (breaks quasi-circular dependency between reasoning_engine and self_iterating;
/// `self_iterating::ReasoningBrain` implements this trait).
///
/// 2026-10-20 由 `brain_mut_view.rs` 收编 —— 原文件仅此一个 trait 且已 glob 转发，
/// 收编后路径 `core::BrainMutView` 不变、消费者零改动（空模块棘轮存量债清 1）。
pub trait BrainMutView: Send + Sync {
    fn capability(&self) -> &capability::CapabilityVector;
    fn capability_mut(&mut self) -> &mut capability::CapabilityVector;
}
