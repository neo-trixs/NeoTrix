//! 越狱/注入分类学 —— **实现已抽到叶子 crate** [`nt_jailbreak_detect`]（2026-10-19）。
//!
//! 为什么抽出去：`neotrix-neobot`（外部 IM 渠道，处理不可信输入）**不能**反向
//! 依赖 `neotrix-core`（会成环）。只有把判据放进一个零核心依赖的叶子 crate，
//! core 与 neobot 才能共用**同一份**规则 —— 否则就是复制一份然后各自漂移。
//!
//! ⛔ 本文件保留原模块路径 = **不改任何既有调用点**：
//!    `nt_jailbreak_taxonomy::scan(..)` / `::Leaf` / `::SCAN_CAP` 等全部照旧。
//!    单测已随实现迁到 `crates/nt-jailbreak-detect/src/lib.rs`，
//!    跑法改为 `cargo test -p nt-jailbreak-detect`。

pub use nt_jailbreak_detect::*;
