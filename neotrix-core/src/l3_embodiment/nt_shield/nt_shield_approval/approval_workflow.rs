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
/// 本函数只复用“动词黑名单优先于自动批准”这一条纪律，表内动词与 README
/// 具名集合一致（不自行扩充），大小写不敏感子串匹配。
pub fn is_consequential_action(action: &str) -> bool {
    const VERBS: &[&str] = &["delete", "send", "pay", "deploy", "authorize"];
    let lower = action.to_ascii_lowercase();
    VERBS.iter().any(|v| lower.contains(v))
}

impl ApprovalWorkflow {
    pub fn new() -> Self {
        Self {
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
}
