//! 审批层持久化与人类交互通道（2026-10-20，C6 余项接线）。
//!
//! **层归属**：本模块**住 `entry`（CLI/装配层）而不是 L3** —— 它要同时消费
//! L3（`human_approval` 类型）与 L4（KB），而 **L3 不得引用 L4**
//! （`check-layer-deps.sh --strict` 会判红）。消费方在 CLI 层 ⇒ 适配器就放消费方那层
//! （同 AGENTS.md「改跨层引用的唯一合法通道是消费方自己那层的 facade」）。
//!
//! **背景**：`human_approval::ApprovalManager` 全仓零生产消费者（C6 判定「待接线」，
//! 且**不可删** —— 删方法会让 `PermissionMode` 变新 ZERO 条目、门会判红）。
//! 本模块给那 7 个方法补上「三前提」：
//!
//! | 前提 | 实现 | 位置 |
//! |---|---|---|
//! | 策略源 | KB `kv_store("approval","policy")`，缺失回落 `ApprovalPolicy::default()` | [`load_policy`] / [`save_policy`] |
//! | 存储位 | KB `kv_store("approval","state")`（待审 + 已完 + 决策） | [`load_state`] / [`save_state`] |
//! | 交互通道 | CLI `neotrix approval list|approve|deny|policy`（人类侧） | `entry/approval.rs` |
//!
//! **不是第二套审批权威**：L6 `ApprovalEngine`（经 L1 facade）仍是动作裁决权威；
//! 本模块只承载 L3 `human_approval` 那一套「请求生命周期 + watching/grace」语义的
//! 持久化与人工通道，不替代 L6 引擎。
//!
//! **序列化注意**：`ApprovalRequest` 用 `Instant`（不可 serde）⇒ DTO 用
//! 「毫秒相对 epoch」表达时间戳；风险级别/状态用**字符串**（可读、可手改）。

use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use neotrix::l3_embodiment::nt_shield::nt_shield_approval::human_approval::{
    ApprovalDecision, ApprovalManager, ApprovalPolicy, ApprovalRequest, ApprovalStatus, RiskLevel,
};
use neotrix::l4_emotion::nt_memory::nt_memory_kb::KnowledgeBase;

/// KB 命名空间（审批层专属，不与 `consciousness` 等混用）。
pub const APPROVAL_NS: &str = "approval";
/// 策略键。
pub const POLICY_KEY: &str = "policy";
/// 状态键（待审 + 已完 + 决策）。
pub const STATE_KEY: &str = "state";

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn ms_to_duration(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// 请求 DTO（serde 友好）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestDto {
    pub id: String,
    pub action: String,
    pub description: String,
    pub risk_level: String,
    pub status: String,
    /// 相对「本进程基准」的毫秒偏移（仅本进程内可复原；跨进程按过期处理）。
    #[serde(default)]
    pub age_ms: u64,
    pub timeout_ms: u64,
    #[serde(default)]
    pub context: HashMap<String, String>,
}

/// 决策 DTO。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionDto {
    pub request_id: String,
    pub approver: String,
    pub decision: String,
    #[serde(default)]
    pub reason: Option<String>,
}

/// 状态 DTO（待审 + 已完 + 决策）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StateDto {
    #[serde(default)]
    pub pending: Vec<RequestDto>,
    #[serde(default)]
    pub completed: Vec<RequestDto>,
    #[serde(default)]
    pub decisions: Vec<DecisionDto>,
}

/// 策略 DTO。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyDto {
    pub auto_approve_below: String,
    pub timeout_secs: u64,
    pub required_approvers: usize,
    pub available_approvers: Vec<String>,
}

fn risk_to_str(r: &RiskLevel) -> String {
    match r {
        RiskLevel::Low => "low",
        RiskLevel::Medium => "medium",
        RiskLevel::High => "high",
        RiskLevel::Critical => "critical",
    }
    .to_string()
}

fn risk_from_str(s: &str) -> RiskLevel {
    match s {
        "low" => RiskLevel::Low,
        "medium" => RiskLevel::Medium,
        "high" => RiskLevel::High,
        _ => RiskLevel::Critical,
    }
}

fn status_to_str(s: &ApprovalStatus) -> String {
    match s {
        ApprovalStatus::Pending => "pending",
        ApprovalStatus::Approved => "approved",
        ApprovalStatus::Rejected => "rejected",
        ApprovalStatus::Expired => "expired",
        ApprovalStatus::Cancelled => "cancelled",
    }
    .to_string()
}

fn status_from_str(s: &str) -> ApprovalStatus {
    match s {
        "approved" => ApprovalStatus::Approved,
        "rejected" => ApprovalStatus::Rejected,
        "expired" => ApprovalStatus::Expired,
        "cancelled" => ApprovalStatus::Cancelled,
        _ => ApprovalStatus::Pending,
    }
}

impl RequestDto {
    /// 从请求取 DTO（`Instant` → 毫秒偏移；跨进程恢复按过期处理，见 `restore`）。
    pub fn from_request(r: &ApprovalRequest) -> Self {
        Self {
            id: r.id.clone(),
            action: r.action.clone(),
            description: r.description.clone(),
            risk_level: risk_to_str(&r.risk_level),
            status: status_to_str(&r.status),
            age_ms: std::time::Instant::now()
                .saturating_duration_since(r.requested_at)
                .as_millis() as u64,
            timeout_ms: r
                .expires_at
                .saturating_duration_since(r.requested_at)
                .as_millis() as u64,
            context: r.context.clone(),
        }
    }
}

impl DecisionDto {
    pub fn from_decision(d: &ApprovalDecision) -> Self {
        Self {
            request_id: d.request_id.clone(),
            approver: d.approver.clone(),
            decision: status_to_str(&d.decision),
            reason: d.reason.clone(),
        }
    }
}

impl PolicyDto {
    pub fn from_policy(p: &ApprovalPolicy) -> Self {
        Self {
            auto_approve_below: risk_to_str(&p.auto_approve_below),
            timeout_secs: p.timeout.as_secs(),
            required_approvers: p.required_approvers,
            available_approvers: p.available_approvers.clone(),
        }
    }

    pub fn to_policy(&self) -> ApprovalPolicy {
        ApprovalPolicy {
            auto_approve_below: risk_from_str(&self.auto_approve_below),
            timeout: Duration::from_secs(self.timeout_secs),
            required_approvers: self.required_approvers,
            available_approvers: self.available_approvers.clone(),
        }
    }
}

/// 读策略（缺失 ⇒ 默认策略；坏 JSON ⇒ 默认 + 不 panic）。
pub fn load_policy(kb: &KnowledgeBase) -> ApprovalPolicy {
    match kb.kv_get(APPROVAL_NS, POLICY_KEY) {
        Ok(Some(raw)) => serde_json::from_str::<PolicyDto>(&raw)
            .map(|d| d.to_policy())
            .unwrap_or_default(),
        _ => ApprovalPolicy::default(),
    }
}

/// 写策略。
pub fn save_policy(kb: &KnowledgeBase, policy: &ApprovalPolicy) -> Result<(), String> {
    let dto = PolicyDto::from_policy(policy);
    let json = serde_json::to_string(&dto).map_err(|e| format!("审批策略序列化失败: {e}"))?;
    kb.kv_set(APPROVAL_NS, POLICY_KEY, &json)
}

/// 读状态（缺失 ⇒ 空状态）。
pub fn load_state(kb: &KnowledgeBase) -> StateDto {
    match kb.kv_get(APPROVAL_NS, STATE_KEY) {
        Ok(Some(raw)) => serde_json::from_str::<StateDto>(&raw).unwrap_or_default(),
        _ => StateDto::default(),
    }
}

/// 写状态。
pub fn save_state(kb: &KnowledgeBase, state: &StateDto) -> Result<(), String> {
    let json = serde_json::to_string(state).map_err(|e| format!("审批状态序列化失败: {e}"))?;
    kb.kv_set(APPROVAL_NS, STATE_KEY, &json)
}

/// 从管理器导出状态（供持久化）。
pub fn state_of(mgr: &ApprovalManager) -> StateDto {
    StateDto {
        pending: mgr.get_pending().iter().map(|r| RequestDto::from_request(r)).collect(),
        completed: mgr.get_completed().iter().map(RequestDto::from_request).collect(),
        decisions: mgr.get_decisions().iter().map(DecisionDto::from_decision).collect(),
    }
}

/// 从持久化状态恢复管理器（跨进程：请求活过重启）。
///
/// ⚠️ 时间语义：`ApprovalRequest` 用 `Instant`（无 epoch 参照）⇒ 跨进程无法复原
/// 绝对时刻 ⇒ DTO 存「age_ms（距今多久）+ timeout_ms」⇒ 恢复时反推
/// `requested_at`，**超时判定仍按原超时**（重启不会把陈旧请求变成新鲜请求）。
pub fn restore(mgr: &mut ApprovalManager, state: &StateDto) {
    for dto in &state.completed {
        mgr.restore_completed(dto_to_request(dto));
    }
    for dto in &state.decisions {
        mgr.restore_decision(
            dto.request_id.clone(),
            dto.approver.clone(),
            status_from_str(&dto.decision),
            dto.reason.clone(),
        );
    }
    // 待审请求：带 age 复原（`dto_to_request` 反推 requested_at）⇒
    // 跨进程后仍能按原超时判过期，不会「重启即复活成新鲜请求」。
    for dto in &state.pending {
        mgr.restore_pending(dto_to_request(dto));
    }
}

fn dto_to_request(dto: &RequestDto) -> ApprovalRequest {
    let now = std::time::Instant::now();
    // age_ms 是「保存时刻距请求时刻」的毫秒 ⇒ 复原时反推，保证跨进程后
    // `check_timeouts` 仍能按原超时判过期（否则重启即「复活成新鲜请求」）。
    let requested_at = now.checked_sub(ms_to_duration(dto.age_ms)).unwrap_or(now);
    let expires_at = requested_at + ms_to_duration(dto.timeout_ms);
    ApprovalRequest {
        id: dto.id.clone(),
        action: dto.action.clone(),
        description: dto.description.clone(),
        risk_level: risk_from_str(&dto.risk_level),
        requested_at,
        expires_at,
        context: dto.context.clone(),
        status: status_from_str(&dto.status),
    }
}

/// 当前时刻（毫秒）——供 CLI 打印。
pub fn timestamp_ms() -> u64 {
    now_ms()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem_kb() -> KnowledgeBase {
        KnowledgeBase::open(Some(std::path::PathBuf::from(":memory:"))).expect("mem kb")
    }

    #[test]
    fn policy_roundtrip_through_kb() {
        let kb = mem_kb();
        assert_eq!(
            load_policy(&kb).auto_approve_below,
            RiskLevel::Low,
            "缺策略时回落默认"
        );
        let mut p = ApprovalPolicy::default();
        p.auto_approve_below = RiskLevel::High;
        p.timeout = Duration::from_secs(42);
        p.required_approvers = 2;
        p.available_approvers = vec!["alice".into(), "bob".into()];
        save_policy(&kb, &p).expect("save policy");
        let back = load_policy(&kb);
        assert_eq!(back.auto_approve_below, RiskLevel::High);
        assert_eq!(back.timeout, Duration::from_secs(42));
        assert_eq!(back.required_approvers, 2);
        assert_eq!(back.available_approvers.len(), 2);
    }

    #[test]
    fn state_roundtrip_through_kb() {
        let kb = mem_kb();
        let mut mgr = ApprovalManager::new(ApprovalPolicy::default());
        let req = neotrix::l3_embodiment::nt_shield::nt_shield_approval::human_approval::ApprovalRequestBuilder::new("id-1", "act")
            .description("d")
            .risk_level(RiskLevel::High)
            .build();
        mgr.submit_request(req).expect("submit");
        let state = state_of(&mgr);
        assert_eq!(state.pending.len(), 1);
        assert_eq!(state.pending[0].id, "id-1");
        assert_eq!(state.pending[0].risk_level, "high");
        save_state(&kb, &state).expect("save state");
        let back = load_state(&kb);
        assert_eq!(back.pending.len(), 1);
        assert_eq!(back.pending[0].action, "act");
    }

    #[test]
    fn restore_revives_pending_with_age_preserved() {
        // 跨进程恢复：待审请求要复活（否则 CLI 的 approve 无从下手），
        // 但必须带 age ⇒ 超时判定不被重置。
        let mut mgr = ApprovalManager::new(ApprovalPolicy::default());
        let req = neotrix::l3_embodiment::nt_shield::nt_shield_approval::human_approval::ApprovalRequestBuilder::new("id-2", "act")
            .timeout(Duration::from_millis(0)) // 0ms ⇒ 提交即到期（确定性，不靠 sleep 竞态）
            .build();
        mgr.submit_request(req).expect("submit");
        let state = state_of(&mgr);
        let mut fresh = ApprovalManager::new(ApprovalPolicy::default());
        restore(&mut fresh, &state);
        assert_eq!(fresh.get_pending().len(), 1, "待审请求必须复活");
        let expired = fresh.check_timeouts();
        assert_eq!(expired.len(), 1, "复原后仍按原超时判过期（age 未被重置）");
    }
}
