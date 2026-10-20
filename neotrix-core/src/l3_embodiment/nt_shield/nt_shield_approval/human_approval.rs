use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Human-in-the-Loop Approval — 人类审批工作流
///
/// 参考: GenAI_Agents "Human-in-the-Loop Approval"
/// 核心思想: 在关键操作前请求人类审批，支持
/// 审批策略、超时处理和审计追踪。///
/// 审批请求
#[derive(Debug, Clone)]
pub struct ApprovalRequest {
    pub id: String,
    pub action: String,
    pub description: String,
    pub risk_level: RiskLevel,
    pub requested_at: Instant,
    pub expires_at: Instant,
    pub context: HashMap<String, String>,
    pub status: ApprovalStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RiskLevel {
    Low,      // 自动批准
    Medium,   // 需要审批
    High,     // 必须审批
    Critical, // 多人审批
}

/// 三档许可（OpenGhost Ask/Auto/Full 熔炼，2026-10-13）。
/// 与 [`RiskLevel`] 正交：Mode 回答"要不要问"，RiskLevel 回答"有多重要"。
/// ⛔ 许可：OpenGhost 为 MIT，本处只取三档语义，未取逐字代码。
#[derive(Debug, Clone, PartialEq)]
pub enum PermissionMode {
    /// 每次都问：命令/文件/web 全走审批流（显式 Ask 压过策略自放行）。
    Ask,
    /// scope 内 Low/Medium 自放行；High 以上与 scope 外照问。
    /// scope 判定读 `context["path"]` 前缀；无 path 证据 ⇒ 问（fail-closed）。
    Auto { scope_dir: String },
    /// 不问，但**全记审计**（可审计不可绕过 —— 防 openbot 式无声全开：
    /// 开了 Full，账本里必须看得见）。
    Full,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
    Expired,
    Cancelled,
}

/// 审批决策
#[derive(Debug, Clone)]
pub struct ApprovalDecision {
    pub request_id: String,
    pub approver: String,
    pub decision: ApprovalStatus,
    pub reason: Option<String>,
    pub decided_at: Instant,
}

/// 审批策略
#[derive(Debug, Clone)]
pub struct ApprovalPolicy {
    /// 自动批准的风险级别
    pub auto_approve_below: RiskLevel,
    /// 审批超时时间
    pub timeout: Duration,
    /// 所需审批人数 (Critical 级别)
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    pub required_approvers: usize,
    /// 可用审批人列表
    pub available_approvers: Vec<String>,
}

impl Default for ApprovalPolicy {
    fn default() -> Self {
        Self {
            auto_approve_below: RiskLevel::Low,
            timeout: Duration::from_secs(300), // 5 分钟
            required_approvers: 1,
            available_approvers: vec!["admin".to_string()],
        }
    }
}

/// 审批管理器
pub struct ApprovalManager {
    policy: ApprovalPolicy,
    pending_requests: HashMap<String, ApprovalRequest>,
    decisions: Vec<ApprovalDecision>,
    completed_requests: Vec<ApprovalRequest>,
    /// 当前被用户注视的 chat（Lorca/OpenMausBot "watching 抑制"熔炼，2026-10-13）。
    /// 推送层查询此位：正看的 chat 不打扰。None = 无注视。
    watching: Option<String>,
    /// grace 期（默认 3s，对标 Lorca 3s grace）：发出后 grace 内被消费
    /// 即静默完成（Cancelled，动作不执行），不记打扰。
    grace: Duration,
}

impl ApprovalManager {
    pub fn new(policy: ApprovalPolicy) -> Self {
        Self {
            policy,
            pending_requests: HashMap::new(),
            decisions: Vec::new(),
            completed_requests: Vec::new(),
            watching: None,
            grace: Duration::from_secs(3),
        }
    }

    /// 从 ConfirmationType 创建审批请求 (桥接 ConfirmationGate 协议)
    ///
    /// 将 ConfirmationGate 的浏览器/敏感操作确认请求转换为统一的 ApprovalRequest。
    /// 参考: browser-act/skills Confirmation Gate 协议
    pub fn from_confirmation_type(
        confirmation_type: &str,
        description: &str,
        details: HashMap<String, String>,
    ) -> ApprovalRequest {
        let risk_level = match confirmation_type {
            "browser-creation" | "browser-deletion" => RiskLevel::High,
            "login" | "form-submission" | "file-upload" => RiskLevel::High,
            "sensitive-navigation" => RiskLevel::Medium,
            "profile-switch" => RiskLevel::Low,
            _ => RiskLevel::Medium,
        };

        let timeout = match confirmation_type {
            "login" => Duration::from_secs(120),
            "browser-creation" | "browser-deletion" => Duration::from_secs(60),
            "form-submission" => Duration::from_secs(30),
            _ => Duration::from_secs(60),
        };

        let now = Instant::now();
        // 2026-09-27 修复: 原用 `now.duration_since(Instant::now()).as_millis()`
        // 当 id 后缀 —— 自己减自己恒为 0 → 每次请求都是 `conf_0`, 审批 id 撞号
        // (并发审批互相覆盖)。改用墙钟纳秒 + 进程内单调序号。
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id_nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        ApprovalRequest {
            id: format!("conf_{}_{}", id_nanos, seq),
            action: confirmation_type.to_string(),
            description: description.to_string(),
            risk_level,
            requested_at: now,
            expires_at: now + timeout,
            context: details,
            status: ApprovalStatus::Pending,
        }
    }

    /// 恢复一条**待审**请求（跨进程持久化用；`age` 随 DTO 一并复原 ⇒ 超时判定不被重置）。
    pub fn restore_pending(&mut self, request: ApprovalRequest) {
        self.pending_requests.insert(request.id.clone(), request);
    }

    /// 恢复一条**已完结**请求（跨进程持久化用；见 `approval_store::restore`）。
    pub fn restore_completed(&mut self, request: ApprovalRequest) {
        self.completed_requests.push(request);
    }

    /// 恢复一条**决策**（跨进程持久化用；审计链不得因重启而断）。
    pub fn restore_decision(
        &mut self,
        request_id: String,
        approver: String,
        decision: ApprovalStatus,
        reason: Option<String>,
    ) {
        self.decisions.push(ApprovalDecision {
            request_id,
            approver,
            decision,
            reason,
            decided_at: Instant::now(),
        });
    }

    /// 提交审批请求
    pub fn submit_request(&mut self, request: ApprovalRequest) -> Result<String, String> {
        // 检查是否自动批准
        if self.should_auto_approve(&request) {
            let approved_request = ApprovalRequest {
                status: ApprovalStatus::Approved,
                ..request.clone()
            };
            self.completed_requests.push(approved_request);
            return Ok(request.id);
        }

        let id = request.id.clone();
        self.pending_requests.insert(id.clone(), request);
        Ok(id)
    }

    /// 按三档许可 + 风险级别给出裁决（纯函数，不落账）。
    /// Ask ⇒ 恒 Pending（含 Low：显式要问压过策略自放行）；
    /// Full ⇒ 恒 Approved（审计由 `submit_with_mode` 记）；
    /// Auto ⇒ Low 恒放，Medium 看 scope，High/Critical 恒问，无 path 恒问。
    pub fn resolve_mode(&self, mode: &PermissionMode, request: &ApprovalRequest) -> ApprovalStatus {
        match mode {
            PermissionMode::Ask => ApprovalStatus::Pending,
            PermissionMode::Full => ApprovalStatus::Approved,
            PermissionMode::Auto { scope_dir } => match request.risk_level {
                RiskLevel::Low => ApprovalStatus::Approved,
                RiskLevel::Medium => match request.context.get("path") {
                    Some(p) if p.starts_with(scope_dir) => ApprovalStatus::Approved,
                    _ => ApprovalStatus::Pending,
                },
                RiskLevel::High | RiskLevel::Critical => ApprovalStatus::Pending,
            },
        }
    }

    /// 带三档许可的提交：Approved ⇒ 进完成表（Full 档同时记一条审计决策，
    /// approver=`system`，理由写明档位）；Pending ⇒ 进待审表。
    /// 返回 (id, verdict)。
    pub fn submit_with_mode(
        &mut self,
        mode: &PermissionMode,
        request: ApprovalRequest,
    ) -> Result<(String, ApprovalStatus), String> {
        let verdict = self.resolve_mode(mode, &request);
        let id = request.id.clone();
        if verdict == ApprovalStatus::Approved {
            if *mode == PermissionMode::Full {
                self.decisions.push(ApprovalDecision {
                    request_id: id.clone(),
                    approver: "system".to_string(),
                    decision: ApprovalStatus::Approved,
                    reason: Some("permission-mode: Full (audited, not silent)".to_string()),
                    decided_at: Instant::now(),
                });
            }
            let done = ApprovalRequest {
                status: ApprovalStatus::Approved,
                ..request
            };
            self.completed_requests.push(done);
        } else {
            self.pending_requests.insert(id.clone(), request);
        }
        Ok((id, verdict))
    }

    /// 做出审批决策
    pub fn make_decision(&mut self, decision: ApprovalDecision) -> Result<(), String> {
        let request = self
            .pending_requests
            .get_mut(&decision.request_id)
            .ok_or("Request not found")?;

        // 检查审批人权限
        if !self.policy.available_approvers.contains(&decision.approver) {
            return Err("Unauthorized approver".to_string());
        }

        // 记录决策
        self.decisions.push(decision.clone());

        // 更新请求状态
        request.status = decision.decision.clone();

        // 如果批准或拒绝，移动到完成列表
        if decision.decision == ApprovalStatus::Approved
            || decision.decision == ApprovalStatus::Rejected
        {
            let completed = self
                .pending_requests
                .remove(&decision.request_id)
                .expect("key exists");
            self.completed_requests.push(completed);
        }

        Ok(())
    }

    /// 检查超时
    pub fn check_timeouts(&mut self) -> Vec<String> {
        let now = Instant::now();
        let mut timed_out = Vec::new();

        let expired_ids: Vec<String> = self
            .pending_requests
            .iter()
            .filter(|(_, req)| now > req.expires_at)
            .map(|(id, _)| id.clone())
            .collect();

        for id in expired_ids {
            if let Some(mut request) = self.pending_requests.remove(&id) {
                request.status = ApprovalStatus::Expired;
                self.completed_requests.push(request);
                timed_out.push(id);
            }
        }

        timed_out
    }

    /// 设置当前注视的 chat；None = 无注视（切后台/断开时调）。
    pub fn set_watching(&mut self, chat_id: Option<String>) {
        self.watching = chat_id;
    }

    /// 该 chat 是否正被注视（推送层"正看的不打扰"查询位）。
    pub fn is_watched(&self, chat_id: &str) -> bool {
        self.watching.as_deref() == Some(chat_id)
    }

    /// 设置 grace 期（默认 3s；单测可调小）。
    pub fn set_grace(&mut self, grace: Duration) {
        self.grace = grace;
    }

    /// grace 内消费：pending 且 `elapsed <= grace` ⇒ 静默完成
    /// （Cancelled，动作不执行，不记打扰）。
    /// 返回 true 当且仅当本次确实消费了一条 pending。
    /// 超 grace / 不存在 ⇒ false（仍 pending 或本就无此请求）。
    pub fn mark_consumed(&mut self, request_id: &str) -> bool {
        let within = match self.pending_requests.get(request_id) {
            Some(r) => r.requested_at.elapsed() <= self.grace,
            None => return false,
        };
        if !within {
            return false;
        }
        if let Some(mut r) = self.pending_requests.remove(request_id) {
            r.status = ApprovalStatus::Cancelled;
            self.completed_requests.push(r);
            return true;
        }
        false
    }

    /// 用户在某 chat 发了新消息 ⇒ 该 chat 全部 pending 转 Cancelled。
    /// fail-closed：被解散的动作永不执行（调用方执行前必须重查状态）。
    /// chat 归属取 `context["chat_id"]`；无 chat_id 的请求不受影响
    /// （宁可漏解散，不错杀）。
    /// 返回被解散的 id 列表（调用方按 Lorca 语义向 agent 回"用户写了别的"）。
    pub fn dismiss_on_user_message(&mut self, chat_id: &str) -> Vec<String> {
        let ids: Vec<String> = self
            .pending_requests
            .iter()
            .filter(|(_, r)| {
                r.context
                    .get("chat_id")
                    .map(|c| c == chat_id)
                    .unwrap_or(false)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in &ids {
            if let Some(mut r) = self.pending_requests.remove(id) {
                r.status = ApprovalStatus::Cancelled;
                self.completed_requests.push(r);
            }
        }
        ids
    }

    /// 获取待审批请求
    pub fn get_pending(&self) -> Vec<&ApprovalRequest> {
        self.pending_requests.values().collect()
    }

    /// 获取已完成请求
    pub fn get_completed(&self) -> &[ApprovalRequest] {
        &self.completed_requests
    }

    /// 获取审批历史
    pub fn get_decisions(&self) -> &[ApprovalDecision] {
        &self.decisions
    }

    /// 检查是否应该自动批准
    fn should_auto_approve(&self, request: &ApprovalRequest) -> bool {
        match request.risk_level {
            RiskLevel::Low => true,
            RiskLevel::Medium => matches!(
                self.policy.auto_approve_below,
                RiskLevel::Medium | RiskLevel::High | RiskLevel::Critical
            ),
            _ => false,
        }
    }

    /// 获取统计信息
    pub fn stats(&self) -> ApprovalStats {
        let approved = self
            .completed_requests
            .iter()
            .filter(|r| r.status == ApprovalStatus::Approved)
            .count();
        let rejected = self
            .completed_requests
            .iter()
            .filter(|r| r.status == ApprovalStatus::Rejected)
            .count();
        let expired = self
            .completed_requests
            .iter()
            .filter(|r| r.status == ApprovalStatus::Expired)
            .count();
        let cancelled = self
            .completed_requests
            .iter()
            .filter(|r| r.status == ApprovalStatus::Cancelled)
            .count();

        ApprovalStats {
            pending: self.pending_requests.len(),
            approved,
            rejected,
            expired,
            cancelled,
            total: self.completed_requests.len(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ApprovalStats {
    pub pending: usize,
    pub approved: usize,
    pub rejected: usize,
    pub expired: usize,
    pub cancelled: usize,
    pub total: usize,
}

/// 审批请求构建器
pub struct ApprovalRequestBuilder {
    id: String,
    action: String,
    description: String,
    risk_level: RiskLevel,
    context: HashMap<String, String>,
    timeout: Duration,
}

impl ApprovalRequestBuilder {
    pub fn new(id: &str, action: &str) -> Self {
        Self {
            id: id.to_string(),
            action: action.to_string(),
            description: String::new(),
            risk_level: RiskLevel::Medium,
            context: HashMap::new(),
            timeout: Duration::from_secs(300),
        }
    }

    pub fn description(mut self, desc: &str) -> Self {
        self.description = desc.to_string();
        self
    }

    pub fn risk_level(mut self, level: RiskLevel) -> Self {
        self.risk_level = level;
        self
    }

    pub fn context(mut self, key: &str, value: &str) -> Self {
        self.context.insert(key.to_string(), value.to_string());
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn build(self) -> ApprovalRequest {
        let now = Instant::now();
        ApprovalRequest {
            id: self.id,
            action: self.action,
            description: self.description,
            risk_level: self.risk_level,
            requested_at: now,
            expires_at: now + self.timeout,
            context: self.context,
            status: ApprovalStatus::Pending,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auto_approve_low_risk() {
        let mut manager = ApprovalManager::new(ApprovalPolicy::default());
        let request = ApprovalRequestBuilder::new("req_001", "read_file")
            .risk_level(RiskLevel::Low)
            .build();

        let id = manager.submit_request(request).unwrap();
        assert_eq!(id, "req_001");
        assert!(manager.get_pending().is_empty());
    }

    #[test]
    fn test_manual_approval() {
        let mut manager = ApprovalManager::new(ApprovalPolicy::default());
        let request = ApprovalRequestBuilder::new("req_002", "delete_file")
            .risk_level(RiskLevel::High)
            .build();

        let id = manager.submit_request(request).unwrap();
        assert_eq!(manager.get_pending().len(), 1);

        let decision = ApprovalDecision {
            request_id: id,
            approver: "admin".to_string(),
            decision: ApprovalStatus::Approved,
            reason: Some("Authorized".to_string()),
            decided_at: Instant::now(),
        };

        manager.make_decision(decision).unwrap();
        assert!(manager.get_pending().is_empty());
        assert_eq!(manager.get_completed().len(), 1);
    }

    #[test]
    fn test_rejection() {
        let mut manager = ApprovalManager::new(ApprovalPolicy::default());
        let request = ApprovalRequestBuilder::new("req_003", "execute_code")
            .risk_level(RiskLevel::Critical)
            .build();

        let id = manager.submit_request(request).unwrap();

        let decision = ApprovalDecision {
            request_id: id,
            approver: "admin".to_string(),
            decision: ApprovalStatus::Rejected,
            reason: Some("Too risky".to_string()),
            decided_at: Instant::now(),
        };

        manager.make_decision(decision).unwrap();
        assert!(manager.get_pending().is_empty());
        assert_eq!(manager.get_completed().len(), 1);
    }

    #[test]
    fn test_timeout() {
        let policy = ApprovalPolicy {
            timeout: Duration::from_millis(1),
            ..Default::default()
        };
        let mut manager = ApprovalManager::new(policy);

        let request = ApprovalRequestBuilder::new("req_004", "write_file")
            .risk_level(RiskLevel::Medium)
            .timeout(Duration::from_millis(1))
            .build();

        manager.submit_request(request).unwrap();
        std::thread::sleep(Duration::from_millis(10));

        let timed_out = manager.check_timeouts();
        assert_eq!(timed_out.len(), 1);
        assert_eq!(timed_out[0], "req_004");
    }

    #[test]
    fn test_unauthorized_approver() {
        let mut manager = ApprovalManager::new(ApprovalPolicy::default());
        let request = ApprovalRequestBuilder::new("req_005", "modify_config")
            .risk_level(RiskLevel::High)
            .build();

        let id = manager.submit_request(request).unwrap();

        let decision = ApprovalDecision {
            request_id: id,
            approver: "unauthorized_user".to_string(),
            decision: ApprovalStatus::Approved,
            reason: None,
            decided_at: Instant::now(),
        };

        assert!(manager.make_decision(decision).is_err());
    }

    #[test]
    fn test_stats() {
        let mut manager = ApprovalManager::new(ApprovalPolicy::default());

        // 自动批准
        let req1 = ApprovalRequestBuilder::new("req1", "action1")
            .risk_level(RiskLevel::Low)
            .build();
        manager.submit_request(req1).unwrap();

        // 手动批准
        let req2 = ApprovalRequestBuilder::new("req2", "action2")
            .risk_level(RiskLevel::High)
            .build();
        manager.submit_request(req2).unwrap();
        manager
            .make_decision(ApprovalDecision {
                request_id: "req2".to_string(),
                approver: "admin".to_string(),
                decision: ApprovalStatus::Approved,
                reason: None,
                decided_at: Instant::now(),
            })
            .unwrap();

        let stats = manager.stats();
        assert_eq!(stats.approved, 2);
        assert_eq!(stats.pending, 0);
    }

    // ========================================================================
    // Grok Bot 家族熔炼（2026-10-13）：watching 抑制 / grace 静默完成 /
    // 用户消息解散提问。来源：Lorca 通知语义 + OpenMausBot 审批卡，设计级。
    // ========================================================================

    #[test]
    fn test_watching_set_and_query() {
        let mut manager = ApprovalManager::new(ApprovalPolicy::default());
        assert!(!manager.is_watched("c1"));
        manager.set_watching(Some("c1".to_string()));
        assert!(manager.is_watched("c1"));
        assert!(!manager.is_watched("c2"));
        manager.set_watching(None);
        assert!(!manager.is_watched("c1"));
    }

    #[test]
    fn test_grace_consume_cancels_silently() {
        let mut manager = ApprovalManager::new(ApprovalPolicy::default());
        let req = ApprovalRequestBuilder::new("g1", "delete_file")
            .risk_level(RiskLevel::High)
            .context("chat_id", "c1")
            .build();
        manager.submit_request(req).unwrap();
        assert!(manager.mark_consumed("g1"));
        assert!(manager.get_pending().is_empty());
        let done = manager.get_completed();
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].status, ApprovalStatus::Cancelled);
    }

    #[test]
    fn test_grace_expired_stays_pending() {
        let mut manager = ApprovalManager::new(ApprovalPolicy::default());
        manager.set_grace(Duration::from_millis(1));
        let req = ApprovalRequestBuilder::new("g2", "delete_file")
            .risk_level(RiskLevel::High)
            .build();
        manager.submit_request(req).unwrap();
        std::thread::sleep(Duration::from_millis(10));
        assert!(!manager.mark_consumed("g2"));
        assert_eq!(manager.get_pending().len(), 1);
    }

    #[test]
    fn test_dismiss_scoped_to_chat() {
        let mut manager = ApprovalManager::new(ApprovalPolicy::default());
        for (id, chat) in [("d1", "c1"), ("d2", "c1"), ("d3", "c2")] {
            let req = ApprovalRequestBuilder::new(id, "exec")
                .risk_level(RiskLevel::High)
                .context("chat_id", chat)
                .build();
            manager.submit_request(req).unwrap();
        }
        // 无 chat_id 的请求：宁可漏解散，不错杀
        let req = ApprovalRequestBuilder::new("d4", "exec")
            .risk_level(RiskLevel::High)
            .build();
        manager.submit_request(req).unwrap();
        let dismissed = manager.dismiss_on_user_message("c1");
        assert_eq!(dismissed.len(), 2);
        assert!(dismissed.contains(&"d1".to_string()));
        assert!(dismissed.contains(&"d2".to_string()));
        let pending: Vec<&str> = manager
            .get_pending()
            .iter()
            .map(|r| r.id.as_str())
            .collect();
        assert_eq!(pending.len(), 2);
        assert!(pending.contains(&"d3"));
        assert!(pending.contains(&"d4"));
    }

    #[test]
    fn test_stats_counts_cancelled() {
        let mut manager = ApprovalManager::new(ApprovalPolicy::default());
        let req = ApprovalRequestBuilder::new("s1", "exec")
            .risk_level(RiskLevel::High)
            .context("chat_id", "c1")
            .build();
        manager.submit_request(req).unwrap();
        manager.dismiss_on_user_message("c1");
        let stats = manager.stats();
        assert_eq!(stats.cancelled, 1);
        assert_eq!(stats.pending, 0);
        assert_eq!(stats.total, 1);
    }

    // ========================================================================
    // 三档许可（OpenGhost 熔炼，2026-10-13）
    // ========================================================================

    fn mode_req(id: &str, risk: RiskLevel, path: Option<&str>) -> ApprovalRequest {
        let mut b = ApprovalRequestBuilder::new(id, "exec").risk_level(risk);
        if let Some(p) = path {
            b = b.context("path", p);
        }
        b.build()
    }

    #[test]
    fn test_ask_always_pending() {
        let manager = ApprovalManager::new(ApprovalPolicy::default());
        // 含 Low：显式 Ask 压过策略自放行
        for (id, risk) in [("m1", RiskLevel::Low), ("m2", RiskLevel::High)] {
            let req = mode_req(id, risk, Some("/proj/a.txt"));
            assert_eq!(manager.resolve_mode(&PermissionMode::Ask, &req), ApprovalStatus::Pending);
        }
    }

    #[test]
    fn test_full_approves_but_audits() {
        let mut manager = ApprovalManager::new(ApprovalPolicy::default());
        let req = mode_req("m3", RiskLevel::High, None);
        let (id, verdict) = manager.submit_with_mode(&PermissionMode::Full, req).unwrap();
        assert_eq!(id, "m3");
        assert_eq!(verdict, ApprovalStatus::Approved);
        assert!(manager.get_pending().is_empty());
        let decisions = manager.get_decisions();
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].approver, "system");
        assert_eq!(decisions[0].decision, ApprovalStatus::Approved);
    }

    #[test]
    fn test_auto_scope_matrix() {
        let manager = ApprovalManager::new(ApprovalPolicy::default());
        let mode = PermissionMode::Auto { scope_dir: "/proj".to_string() };
        let cases = [
            (RiskLevel::Low, Some("/elsewhere/x"), ApprovalStatus::Approved),
            (RiskLevel::Medium, Some("/proj/a.txt"), ApprovalStatus::Approved),
            (RiskLevel::Medium, Some("/other/b.txt"), ApprovalStatus::Pending),
            (RiskLevel::Medium, None, ApprovalStatus::Pending),
            (RiskLevel::High, Some("/proj/a.txt"), ApprovalStatus::Pending),
            (RiskLevel::Critical, Some("/proj/a.txt"), ApprovalStatus::Pending),
        ];
        for (i, (risk, path, expect)) in cases.into_iter().enumerate() {
            let req = mode_req(&format!("mx{i}"), risk, path);
            assert_eq!(manager.resolve_mode(&mode, &req), expect, "case {i}");
        }
    }

    #[test]
    fn test_mode_submit_routes_correctly() {
        let mut manager = ApprovalManager::new(ApprovalPolicy::default());
        let mode = PermissionMode::Auto { scope_dir: "/proj".to_string() };
        // scope 内 Medium ⇒ 完成表
        let (_, v) = manager
            .submit_with_mode(&mode, mode_req("r1", RiskLevel::Medium, Some("/proj/f")))
            .unwrap();
        assert_eq!(v, ApprovalStatus::Approved);
        // scope 外 Medium ⇒ 待审表
        let (_, v) = manager
            .submit_with_mode(&mode, mode_req("r2", RiskLevel::Medium, Some("/out/f")))
            .unwrap();
        assert_eq!(v, ApprovalStatus::Pending);
        assert_eq!(manager.get_pending().len(), 1);
        let stats = manager.stats();
        assert_eq!(stats.approved, 1);
        assert_eq!(stats.pending, 1);
    }
}
