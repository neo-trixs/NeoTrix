//! # NeoTrix 统一文件能力 (Unified File Ability)
//!
//! 单一入口管理和操作所有文件 I/O：
//! - **Office 6 格式** (DOCX/XLSX/PPTX/DOC/XLS/PPT) — 由 `office_oxide` 提供
//!   读 (`plain_text`/`to_markdown`/`to_html`)、导 (`to_ir`/`save_as`)、
//!   编辑 (`EditableDocx`/`EditablePptx::replace_text`)
//! - **通用文本/PDF/图像/音频/视频** — 由 `neotrix-types::FileParser` 探测并提取
//! - **图像元数据** — 由 `image` crate 提取尺寸/通道/格式
//!
//! ## 纪律
//! - **R-P1**: 零 unsafe (office_oxide + FileParser + image 均纯 Rust)
//! - **R-P42**: 复用 core 既有成熟类型 (`ConstellationLevel`/`SelfTest`)，
//!   不平行重造枚举
//! - **Dark Forest**: 模块经能力树 `ConstellationLevel` 标记成熟度，
//!   经 `SelfTest` T1-T3 接线到意识树健康链，被流水线消费
//! - **指针守恒**: 单一 `path` 句柄，不复制状态
//!
//! ## 结构
//! 本文件为入口 re-export 根: 按职责拆分的子模块经 `pub use` 保持
//! `crate::l1_action::nt_file_ability::*` 公共 API 面完全不变。

pub mod capability;
mod chunk_planner;
mod config_parser;
mod core;
mod doc_parse;
mod e8;
mod embedding;
mod encoding;
mod event_types;
mod format_route;
mod gwt;
mod helpers;
pub mod image_super_resolution;
mod nt_genoffice;
mod nt_office_plugin;
mod path_metadata;
mod selftest;
mod structured;
mod table_presenter;
mod template_engine;
pub mod types;

pub mod excel;
pub mod merge;
pub mod pdf;
pub mod visual;

pub use capability::*;
pub use chunk_planner::*;
pub use config_parser::*;
pub use core::*;
pub use doc_parse::*;
pub use e8::*;
pub use embedding::*;
pub use encoding::*;
pub use event_types::*;
pub use format_route::*;
pub use gwt::*;
pub use helpers::*;
pub use image_super_resolution::*;
pub use nt_genoffice::*;
pub use nt_office_plugin::*;
pub use path_metadata::*;
pub use selftest::*;
pub use structured::*;
pub use table_presenter::*;
pub use template_engine::*;
pub use types::*;

pub use excel::*;
pub use merge::*;
pub use pdf::*;
pub use visual::*;

#[cfg(test)]
mod test_helpers;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use test_helpers::make_min_docx_with_media;
/// 测试夹具重导出 (门面路径不变: `crate::l1_action::nt_file_ability::make_min_*`).
/// `merge::merge` 子模块测试经此路径复用 (R-P42)。
#[cfg(test)]
pub use test_helpers::{make_min_docx, make_min_pptx};
