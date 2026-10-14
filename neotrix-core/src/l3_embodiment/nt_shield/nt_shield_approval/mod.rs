//! Shield Approval — NT-SHIELD 批准层
//!
//! 吸收的能力模块 (browser-act/skills):
//! - confirmation_gate: 显式用户确认门控 (EgressPolicy P2 对标)
//!
//! 2026-10-14 退役 `approval_workflow`（E5/E9 曾在此）：全仓无截断枚举确认
//! 零外部消费者，真审批走 L6 `ApprovalEngine`（facade 转出），动词表真源
//! 上收 `neotrix-types`。删模块不删记录（见吸收账）。复活条件：出现 L6
//! 引擎到不了的嵌入式场景，且先立消费者再立模块（T1）。

pub mod confirmation_gate;
pub mod human_approval;