//! L4 Facade — L6 元认知层对 L4 情感/记忆层的 re-export 门面
//!
//! L6 元认知层通过此模块访问 L4 记忆层（`KnowledgeBase`），避免在 L6 内散布
//! `use crate::l4_emotion::*`。单一事实源仍在 L4，此处仅 re-export 保持跨层
//! 引用集中可审计（AGENTS.md §4.2：跨层引用走**消费方自己那层**的 facade）。

pub use crate::l4_emotion::nt_memory::nt_memory_kb::KnowledgeBase;
