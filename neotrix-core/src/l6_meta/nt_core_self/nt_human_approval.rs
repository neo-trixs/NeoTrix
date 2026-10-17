//! # 人工审批工作流 (Human Approval Workflow)
//!
//! 整合自 `l6_meta/evolution/nt_act_human_approval.rs`（系统 B）。
//! 高风险进化建议在执行前需人工审批，审批状态管理与 SEAL pipeline、goal loop 兼容。

use serde::{Deserialize, Serialize};

/// Human Approval 审批工作流
pub struct HumanApprovalWorkflow {
    pending_approvals: Vec<ApprovalRequest>,
    completed_approvals: Vec<ApprovalResult>,
    config: ApprovalConfig,
    stats: ApprovalStats,
}

/// 审批配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalConfig {
    pub timeout_seconds: u64,
    pub require_justification: bool,
    pub auto_approve_low_risk: bool,
    pub high_risk_threshold: f64,
}

impl Default for ApprovalConfig {
    fn default() -> Self {
        Self {
            timeout_seconds: 300,
            require_justification: true,
            auto_approve_low_risk: false,
            high_risk_threshold: 0.7,
        }
    }
}

/// 审批请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub request_id: String,
    pub operation_type: OperationType,
    pub description: String,
    pub risk_level: RiskLevel,
    pub context: String,
    pub created_at: i64,
    pub status: ApprovalStatus,
    pub justification: Option<String>,
}

/// 审批结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalResult {
    pub request_id: String,
    pub approved: bool,
    pub reviewer: Option<String>,
    pub decided_at: i64,
    pub reason: String,
}

/// 操作类型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OperationType {
    SealPhase,
    GoalLoop,
    Cleanup,
    CodeChange,
    SystemConfig,
    DataExport,
}

/// 风险等级
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Low = 0,
    Medium = 1,
    High = 2,
    Critical = 3,
}

/// 审批状态
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
    Timeout,
}

/// 审批统计
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApprovalStats {
    pub total_requests: u64,
    pub approved: u64,
    pub rejected: u64,
    pub pending: u64,
    pub timed_out: u64,
}

impl HumanApprovalWorkflow {
    pub fn new() -> Self {
        Self {
            pending_approvals: Vec::new(),
            completed_approvals: Vec::new(),
            config: ApprovalConfig::default(),
            stats: ApprovalStats::default(),
        }
    }

    pub fn with_config(config: ApprovalConfig) -> Self {
        Self {
            pending_approvals: Vec::new(),
            completed_approvals: Vec::new(),
            config,
            stats: ApprovalStats::default(),
        }
    }

    /// 提交一条审批请求
    pub fn submit(&mut self, request: ApprovalRequest) -> String {
        let id = request.request_id.clone();
        self.stats.total_requests += 1;
        self.stats.pending += 1;
        self.pending_approvals.push(request);
        id
    }

    /// 批准一条审批
    pub fn approve(&mut self, request_id: &str, reviewer: &str, reason: &str) -> bool {
        if let Some(pos) = self
            .pending_approvals
            .iter()
            .position(|r| r.request_id == request_id)
        {
            let req = self.pending_approvals.remove(pos);
            self.stats.pending = self.stats.pending.saturating_sub(1);
            self.stats.approved += 1;
            self.completed_approvals.push(ApprovalResult {
                request_id: id_str(&req),
                approved: true,
                reviewer: Some(reviewer.into()),
                decided_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
                reason: reason.into(),
            });
            true
        } else {
            false
        }
    }

    /// 拒绝一条审批
    pub fn reject(&mut self, request_id: &str, reviewer: &str, reason: &str) -> bool {
        if let Some(pos) = self
            .pending_approvals
            .iter()
            .position(|r| r.request_id == request_id)
        {
            let req = self.pending_approvals.remove(pos);
            self.stats.pending = self.stats.pending.saturating_sub(1);
            self.stats.rejected += 1;
            self.completed_approvals.push(ApprovalResult {
                request_id: id_str(&req),
                approved: false,
                reviewer: Some(reviewer.into()),
                decided_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
                reason: reason.into(),
            });
            true
        } else {
            false
        }
    }

    /// 超时处理：将超过 timeout_seconds 的 Pending 请求标记为 Timeout
    pub fn handle_timeouts(&mut self, now: i64) -> usize {
        let mut timed_out = 0;
        let mut to_remove = Vec::new();
        for (i, req) in self.pending_approvals.iter().enumerate() {
            if now - req.created_at > self.config.timeout_seconds as i64 {
                to_remove.push(i);
                timed_out += 1;
            }
        }
        // 从后往前移除，避免索引失效
        for i in to_remove.into_iter().rev() {
            let req = self.pending_approvals.remove(i);
            self.stats.pending = self.stats.pending.saturating_sub(1);
            self.stats.timed_out += 1;
            self.completed_approvals.push(ApprovalResult {
                request_id: id_str(&req),
                approved: false,
                reviewer: None,
                decided_at: now,
                reason: "timeout".into(),
            });
        }
        timed_out
    }

    /// 获取所有待审批请求
    pub fn pending(&self) -> &[ApprovalRequest] {
        &self.pending_approvals
    }

    /// 获取审批统计
    pub fn stats(&self) -> &ApprovalStats {
        &self.stats
    }

    /// 根据风险等级判断是否需要人工审批
    pub fn requires_manual_approval(&self, risk_level: RiskLevel) -> bool {
        matches!(
            risk_level,
            RiskLevel::High | RiskLevel::Critical
        ) || (risk_level == RiskLevel::Medium && !self.config.auto_approve_low_risk)
    }
}

/// 辅助：获取请求 ID 字符串（避免 clone 所有权问题）
fn id_str(req: &ApprovalRequest) -> String {
    req.request_id.clone()
}

impl Default for HumanApprovalWorkflow {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts;

    #[test]
    fn test_submit_and_approve() {
        let mut wf = HumanApprovalWorkflow::new();
        let req = ApprovalRequest {
            request_id: "req-1".into(),
            operation_type: OperationType::CodeChange,
            description: "测试代码变更".into(),
            risk_level: RiskLevel::High,
            context: "core 模块".into(),
            created_at: now_ts(),
            status: ApprovalStatus::Pending,
            justification: None,
        };
        let id = wf.submit(req);
        assert_eq!(wf.pending().len(), 1);
        assert_eq!(wf.stats().pending, 1);

        let ok = wf.approve(&id, "alice", "风险可控");
        assert!(ok);
        assert_eq!(wf.pending().len(), 0);
        assert_eq!(wf.stats().approved, 1);
        assert_eq!(wf.stats().pending, 0);
    }

    #[test]
    fn test_reject_medium_risk_when_require_justification() {
        let mut wf = HumanApprovalWorkflow::new();
        let req = ApprovalRequest {
            request_id: "req-2".into(),
            operation_type: OperationType::SystemConfig,
            description: "系统配置".into(),
            risk_level: RiskLevel::Medium,
            context: "config".into(),
            created_at: now_ts(),
            status: ApprovalStatus::Pending,
            justification: None,
        };
        let id = wf.submit(req);
        // 中风险且 require_justification=true（默认），应需要人工审批
        assert!(wf.requires_manual_approval(RiskLevel::Medium));
        let ok = wf.reject(&id, "bob", "不符合规范");
        assert!(ok);
        assert_eq!(wf.stats().rejected, 1);
    }

    #[test]
    fn test_handle_timeouts() {
        let mut wf = HumanApprovalWorkflow::with_config(ApprovalConfig {
            timeout_seconds: 10,
            ..Default::default()
        });
        let old_req = ApprovalRequest {
            request_id: "old-1".into(),
            operation_type: OperationType::Cleanup,
            description: "旧请求".into(),
            risk_level: RiskLevel::Low,
            context: "ctx".into(),
            created_at: now_ts() - 100, // 100 秒前，已超时
            status: ApprovalStatus::Pending,
            justification: None,
        };
        let new_req = ApprovalRequest {
            request_id: "new-1".into(),
            operation_type: OperationType::Cleanup,
            description: "新请求".into(),
            risk_level: RiskLevel::Low,
            context: "ctx".into(),
            created_at: now_ts(), // 刚创建，未超时
            status: ApprovalStatus::Pending,
            justification: None,
        };
        wf.submit(old_req);
        wf.submit(new_req);
        assert_eq!(wf.pending().len(), 2);

        let timed_out = wf.handle_timeouts(now_ts());
        assert_eq!(timed_out, 1);
        assert_eq!(wf.pending().len(), 1);
        assert_eq!(wf.stats().timed_out, 1);
        assert_eq!(wf.stats().pending, 1);
    }

    #[test]
    fn test_low_risk_does_not_require_manual() {
        let wf = HumanApprovalWorkflow::new();
        assert!(!wf.requires_manual_approval(RiskLevel::Low));
        assert!(wf.requires_manual_approval(RiskLevel::Critical));
    }
}
