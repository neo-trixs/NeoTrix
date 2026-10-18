//! Ollama 本地 Provider
// 目录+同名模块 = 本仓 facade 约定（外层只做 re-export）：module_inception 有意为之
#[allow(clippy::module_inception)]
pub mod ollama;
pub use ollama::*;

pub use crate::l1_action::nt_io::nt_io_provider::common::types as types;
