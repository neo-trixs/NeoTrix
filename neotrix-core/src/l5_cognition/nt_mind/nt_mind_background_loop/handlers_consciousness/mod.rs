// 意识处理子模块聚合 —— 2026-10-20 由 `handlers_consciousness.rs` 收编为规范
// 布局（dir/mod.rs）。模块树路径 `handlers_consciousness::nt_*` 与收编前完全一致；
// 原 `#[path]` 六连为冗余写法（dir 布局下裸 `mod` 即可解析），已删。
pub mod nt_audit;
pub mod nt_awareness;
pub mod nt_consciousness_tick;
pub mod nt_event_bus;
pub mod nt_second_brain;
pub mod nt_transcendent;
