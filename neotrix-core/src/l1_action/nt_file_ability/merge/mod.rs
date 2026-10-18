// 目录+同名模块 = 本仓 facade 约定（外层只做 re-export）：module_inception 有意为之
#[allow(clippy::module_inception)]
mod merge;
pub mod merge_docx;
mod nt_merge_collection;
mod nt_merge_engine;
mod nt_merge_schema_store;
mod nt_merge_suggest;
mod nt_merge_types;

pub use merge::*;
pub use merge_docx::*;
