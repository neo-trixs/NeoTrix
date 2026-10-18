mod grounding;
mod ocr;
// 目录+同名模块 = 本仓 facade 约定（外层只做 re-export）：module_inception 有意为之
#[allow(clippy::module_inception)]
mod visual;

pub use grounding::*;
pub use ocr::*;
pub use visual::*;
