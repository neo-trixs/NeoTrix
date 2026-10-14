//! Hive Coordination Protocol — inbox/outbox/blackboard 模式.
//!
//! 2026-10-14 裁决（R2）：本文件曾是 gateway 侧 `hive.rs` 的逐字镜像
//! （diff 仅 37 行 import 位置/格式化差异，零语义差），两侧经无截断枚举
//! 确认零外部消费者。依赖方向 `neotrix-multi-agent → neotrix-gateway`
//! 已存在 ⇒ 真身定在 gateway，本模块只做转出口。
//! 新增能力请加 gateway 侧；单测跑 gateway 侧。
//! See `docs/architecture/BLUEPRINT-EVO-DEFECT-2026-10-14.md` §R2.

pub use neotrix_gateway::hive::*;
