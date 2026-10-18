//! L6 元层记忆/超越层组件 — **2026-09-28 完成层归属裁决**。
//!
//! 本目录 8 个文件**混装两种职责**，此前在 `.neotrix/layer-map.json` 的
//! `unresolved` 里挂了 2,048 行「⛔ 待裁决」，现裁决如下（详见该文件 `trees["l6_meta/memory"]`）：
//!
//! **一、4 个超越层组件留在 L6（正确）**
//! `consonance_orchestrator` / `evolution_harness` / `meta_observer` / `transcendent_loop`
//! - 它们自述源自 `nt_mind::transcendent::`（见各自文件头 `//!`），但 `l5/nt_mind`
//!   下**无同名文件** ⇒ 不是重复实现，只是历史上搬到了 L6。
//! - 关键证据：L5 的意识循环**主动消费**它们 **12 处**
//!   （`nt_mind_background_loop/handlers_consciousness/nt_transcendent.rs` 5 处 +
//!   `nt_audit.rs` 1 处 + `l6_meta/healing/nt_core_self_test_integration.rs` 2 处），
//!   依赖方向是 **L6 → L5**。
//! - 语义上「元观察 / 共鸣编排 / 进化闭环 / 生产接线载体」本就是元层职责。
//!   ⇒ 层归属留 L6 正确，不搬。
//!
//! **二、3 个记忆存储模块层归属错位，已删除（2026-10-16，owner 全权审批）**
//! `nt_memory_experience_tree.rs`(458) / `nt_memory_knowledge_pipeline.rs`(228) /
//! `nt_memory_wikiskill.rs`(298) —— 记忆存储语义属 L4 `nt_memory`，且
//! **库外引用为 0**（文件名＋类型名＋glob 三层无截断普查实证，见
//! `docs/architecture/CHAIN-HEALTH-AUDIT-2026-10-16.md` §2；serde 派生无读写方，
//! 无数据落盘风险）。删文件＋清 `pub mod`／`pub use`，测试随之 -3。
//! 原 `layer-map.json dead_modules` 留证条目同步清零（files 8→5，lines 2048→1064）。

pub use crate::l0_substrate::nt_core_traits::CapabilityNode;

pub mod consonance_orchestrator;
pub mod evolution_harness;
pub mod meta_observer;
pub mod transcendent_loop;

pub use consonance_orchestrator::{
    CapabilityResonance, ConsonanceConfig, ConsonanceOrchestrator, ConsonanceReport,
};
pub use evolution_harness::EvolutionHarness;
pub use meta_observer::{MetaObservationReport, MetaObserver};
pub use transcendent_loop::{EvolutionSuggestion, LoopReport, TranscendentLoop};
