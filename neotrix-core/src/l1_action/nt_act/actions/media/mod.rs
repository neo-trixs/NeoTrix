// 媒体能力：媒体处理、3D开发、3D渲染、SEO优化

pub mod nt_3d_task_spec;
// 目录+同名模块 = 本仓 facade 约定（外层只做 re-export）：module_inception 有意为之
#[allow(clippy::module_inception)]
pub mod media;
pub mod three_d_dev;
pub mod three_d_render;
pub mod seo;
