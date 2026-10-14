use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
    Expired,
}

#[derive(Debug, Clone)]
pub struct ApprovalRequest {
    pub id: String,
    pub action: String,
    pub requester: String,
    pub reason: String,
    pub created_at: u64,
    pub expires_at: Option<u64>,
    pub status: ApprovalStatus,
}

#[derive(Debug, Clone)]
pub struct ApprovalRule {
    pub action_pattern: String,
    pub auto_approve: bool,
    pub max_risk_level: u8,
}

pub struct ApprovalWorkflow {
    requests: HashMap<String, ApprovalRequest>,
    rules: Vec<ApprovalRule>,
}

/// 后果性动作表（熔炼 `aindeev/agent-chrome-relay` README，MIT，设计吸收）.
///
/// chrome-relay 的 `do` 在目标未命名的后果性按钮（delete/send/pay/deploy/authorize，
/// README 原文列举）前一律交还 agent，即使有宽松规则也不自动放行；
/// 其审计只记字段名不记值、URL 去查询串（同一纪律见 `redacted_mcp_log`）。
/// 本函数只复用“动词黑名单优先于自动批准”这一条纪律；动词表唯一真源在
/// `neotrix-types::core::nt_core_approval::CONSEQUENTIAL_VERBS`（agent 侧同源），
/// 此处用自由文本子串匹配（输入域不同，见该常量文档）。
pub fn is_consequential_action(action: &str) -> bool {
    use neotrix_types::core::nt_core_approval::CONSEQUENTIAL_VERBS;
    let lower = action.to_ascii_lowercase();
    CONSEQUENTIAL_VERBS.iter().any(|v| lower.contains(v))
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl ApprovalWorkflow {
    pub fn new() -> Self {        Self {
            requests: HashMap::new(),
            rules: Vec::new(),
        }
    }

    pub fn add_rule(&mut self, rule: ApprovalRule) {
        self.rules.push(rule);
    }

    pub fn request_approval(
        &mut self,
        id: &str,
        action: &str,
        requester: &str,
        reason: &str,
    ) -> ApprovalStatus {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let auto = !is_consequential_action(action)
            && self
                .rules
                .iter()
                .any(|r| action.contains(&r.action_pattern) && r.auto_approve);
        let status = if auto {
            ApprovalStatus::Approved
        } else {
            ApprovalStatus::Pending
        };
        self.requests.insert(
            id.to_string(),
            ApprovalRequest {
                id: id.to_string(),
                action: action.to_string(),
                requester: requester.to_string(),
                reason: reason.to_string(),
                created_at: now,
                expires_at: None,
                status: status.clone(),
            },
        );
        status
    }

    pub fn approve(&mut self, id: &str) -> bool {
        if let Some(r) = self.requests.get_mut(id) {
            r.status = ApprovalStatus::Approved;
            true
        } else {
            false
        }
    }

    /// 带 TTL 的批准请求（熔炼 `indranilbanerjee/digital-marketing-pro`，
    /// MIT，设计吸收：其单次批准记录 15 分钟内有效，过期即拒）。
    /// `expires_at` 此前恒为 None（`Expired` 变体不可达）；本方法使其可达。
    /// 过期检查是显式的（`sweep_expired`），调用方（主循环/定时器）负责周期调用。
    pub fn request_approval_with_ttl(
        &mut self,
        id: &str,
        action: &str,
        requester: &str,
        reason: &str,
        ttl_ms: u64,
    ) -> ApprovalStatus {
        let status = self.request_approval(id, action, requester, reason);
        if let Some(r) = self.requests.get_mut(id) {
            r.expires_at = Some(now_ms().saturating_add(ttl_ms));
        }
        status
    }

    /// 将已过期的 Pending 请求置为 Expired，返回置数。
    pub fn sweep_expired(&mut self) -> usize {
        let now = now_ms();
        let mut count = 0;
        for r in self.requests.values_mut() {
            if r.status == ApprovalStatus::Pending {
                if let Some(exp) = r.expires_at {
                    if exp <= now {
                        r.status = ApprovalStatus::Expired;
                        count += 1;
                    }
                }
            }
        }
        count
    }

    pub fn reject(&mut self, id: &str) -> bool {
        if let Some(r) = self.requests.get_mut(id) {
            r.status = ApprovalStatus::Rejected;
            true
        } else {
            false
        }
    }

    pub fn status(&self, id: &str) -> Option<&ApprovalStatus> {
        self.requests.get(id).map(|r| &r.status)
    }

    pub fn pending_count(&self) -> usize {
        self.requests
            .values()
            .filter(|r| r.status == ApprovalStatus::Pending)
            .count()
    }
}

impl Default for ApprovalWorkflow {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auto_approve() {
        let mut w = ApprovalWorkflow::new();
        w.add_rule(ApprovalRule {
            action_pattern: "read".into(),
            auto_approve: true,
            max_risk_level: 3,
        });
        let s = w.request_approval("r1", "read file", "agent", "need data");
        assert_eq!(s, ApprovalStatus::Approved);
    }

    #[test]
    fn test_manual_approve() {
        let mut w = ApprovalWorkflow::new();
        let s = w.request_approval("r2", "delete file", "agent", "cleanup");
        assert_eq!(s, ApprovalStatus::Pending);
        assert!(w.approve("r2"));
        assert_eq!(w.status("r2"), Some(&ApprovalStatus::Approved));
    }

    #[test]
    fn test_reject() {
        let mut w = ApprovalWorkflow::new();
        w.request_approval("r3", "execute", "agent", "");
        assert!(w.reject("r3"));
        assert_eq!(w.status("r3"), Some(&ApprovalStatus::Rejected));
    }

    #[test]
    fn test_consequential_verbs_detected() {
        for verb in ["delete", "send", "pay", "deploy", "authorize"] {
            assert!(
                is_consequential_action(&format!("{verb} file")),
                "{verb} should be consequential"
            );
        }
        assert!(is_consequential_action("PAY invoice"));
        assert!(!is_consequential_action("read file"));
        assert!(!is_consequential_action("list directory"));
    }

    #[test]
    fn test_consequential_never_auto_approves() {
        // 旧逻辑下本断言为红：规则 "file"+auto 会把 "delete file" 自动批准。
        // 新逻辑以后果性黑名单优先，一律 Pending。
        let mut w = ApprovalWorkflow::new();
        w.add_rule(ApprovalRule {
            action_pattern: "file".into(),
            auto_approve: true,
            max_risk_level: 3,
        });
        let s = w.request_approval("r9", "delete file", "agent", "cleanup");
        assert_eq!(s, ApprovalStatus::Pending);
    }

    #[test]
    fn test_benign_still_auto_approves() {
        let mut w = ApprovalWorkflow::new();
        w.add_rule(ApprovalRule {
            action_pattern: "read".into(),
            auto_approve: true,
            max_risk_level: 3,
        });
        let s = w.request_approval("r10", "read file", "agent", "need data");
        assert_eq!(s, ApprovalStatus::Approved);
    }

    #[test]
    fn test_ttl_request_carries_expiry() {
        let mut w = ApprovalWorkflow::new();
        let s = w.request_approval_with_ttl("t1", "read file", "agent", "", 60_000);
        assert_eq!(s, ApprovalStatus::Pending);
        assert!(w.requests["t1"].expires_at.is_some());
    }

    #[test]
    fn test_sweep_expires_past_due() {
        let mut w = ApprovalWorkflow::new();
        w.request_approval_with_ttl("t2", "read file", "agent", "", 0);
        assert_eq!(w.sweep_expired(), 1);
        assert_eq!(w.status("t2"), Some(&ApprovalStatus::Expired));
        // 幂等：再扫为 0
        assert_eq!(w.sweep_expired(), 0);
    }

    #[test]
    fn test_sweep_keeps_future_and_approved() {
        let mut w = ApprovalWorkflow::new();
        w.request_approval_with_ttl("t3", "read file", "agent", "", u64::MAX);
        w.request_approval("t4", "read file", "agent", "");
        w.approve("t4");
        assert_eq!(w.sweep_expired(), 0);
        assert_eq!(w.status("t3"), Some(&ApprovalStatus::Pending));
        assert_eq!(w.status("t4"), Some(&ApprovalStatus::Approved));
    }
}
