//! `nt-design-tokens` — NeoTrix 设计语义单源（S0，自有 GUI 路线 L1）。
//!
//! 来源：`design-language` 正典（Superbody Minimal · Light Gold）。
//! 本 crate 只收**正典有数**的 token；正典没给数的（type scale、radius 具体值）
//! **不发明** —— 缺口见各模块的 `GAP` 注记，待设计 P2 落数后补，补时对应门即全。
//!
//! ## 两层模型（硬规则，见正典契约）
//!
//! [`nt_color`] 是 Primitive（无语义原始值）；[`nt_theme`] 是 Semantic
//! （语义引用 Light/Dark 两档）。组件/样式只许消费 [`nt_theme`]，
//! 禁止硬编码 hex / 直引 primitive —— L1 门（`semantic_resolves_to_primitive`）
//! 逐项断言每条 semantic 落在 primitive 集合内。
//!
//! ## 验证链（正典 P4 的 Rust 落点）
//!
//! - L1 结构：semantic 全引用 primitive（本 crate 内单测）。
//! - L2 视觉：正文对比度 WCAG AA ≥ 4.5（`text_contrast_aa`，亮/暗双档实测
//!   14.9 / 15.4，阈值 4.5 留足余量）。
//! - L3/L4（渲染/预览）：属消费面（Tauri/docs 主题），不在本 crate。

#![forbid(unsafe_code)]

pub mod nt_color;
pub mod nt_icon;
pub mod nt_motion;
pub mod nt_shape;
pub mod nt_space;
pub mod nt_theme;
