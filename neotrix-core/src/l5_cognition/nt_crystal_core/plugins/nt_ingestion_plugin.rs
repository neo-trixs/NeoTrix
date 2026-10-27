//! `nt_ingestion` 的热插拔适配器（插件层）。
//!
//! 2026-10-24 边界修复：`nt_ingestion` 本体已提升为**内核模块**
//! （`nt_crystal_core::nt_ingestion`，因为内核 `engine.rs` 需要它，而 G1 禁止
//! 内核引用 `plugins::`）。但 `CrystalPlugin` 适配器**必须留在插件层** ——
//! 它是热插拔登记用的，内核不该知道插件 trait 的存在。
//!
//! 路径（2026-10-26 勘误）：`NtIngestionPlugin` 只在
//! `plugins::nt_ingestion_plugin::NtIngestionPlugin` 与 `plugins::NtIngestionPlugin`
//! 两处可用。旧写法 `plugins::nt_ingestion::NtIngestionPlugin` **不可用** ——
//! `plugins/mod.rs` 的 `pub use super::nt_ingestion` 指向的是内核模块，那里没有
//! 这个类型。同名残留副本 `plugins/nt_ingestion.rs` 已于 2026-10-26 删除：它没进
//! 任何 `mod` 声明（不参与编译），却让注册闭包门按文本数出 72 个 impl ⇒
//! 「impl 数 72 != 登记数 71」与「类型重复」两条 FAIL 的根因就是它。

/// 热插拔标记：摄入引擎。
/// capabilities 对应内核 `nt_ingestion` 的真实 `pub` API：
/// - `ingest` → `IngestionEngine` / `IngestionSource`
/// - `ingestion_report` → `IngestionReport`
pub struct NtIngestionPlugin;

impl super::nt_plugin::CrystalPlugin for NtIngestionPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_ingestion"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "perception"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["ingest", "ingestion_report"]
    }
}
