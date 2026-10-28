//! 审批引擎的**可重启快照**（r33-a1：审批暂停持久化）。
//!
//! 分工：
//! - [`ApprovalEngine`] 仍是审批判据的权威状态机；
//! - 本模块只负责把「pending + 决策账本 + 审计轨迹」压成 JSON，并在重启时恢复；
//! - 文件路径是装配层决定，故默认 `~/.neotrix/approval_state.json`，测试可用
//!   `save_snapshot_at` / `load_snapshot_at` 指定隔离路径，避免碰真实 home。
//!
//! 时间源纪律：pending 的墙钟提交时间单独存 `created_at_ms`，因为 `Instant`
//! 只在当前进程内可比；恢复时用墙钟判断 durable TTL，不参与 id 生成。
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::l6_meta::nt_approval::{
    ActionFingerprint, ApprovalAuditEntry, ApprovalDecision, ApprovalMode, PendingAction,
};

/// pending 被持久暂停后允许跨重启恢复的最长时间。超过即记录 `expired`。
pub const DURABLE_PENDING_TTL_MS: u64 = 24 * 60 * 60 * 1000;

fn now_unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

/// 状态目录：`NEOTRIX_STATE_DIR` 优先，否则 `~/.neotrix`。
pub fn state_dir() -> Result<PathBuf, String> {
    if let Ok(dir) = std::env::var("NEOTRIX_STATE_DIR") {
        if !dir.trim().is_empty() {
            return Ok(PathBuf::from(dir));
        }
    }
    let home = dirs::home_dir().ok_or_else(|| "cannot resolve home directory".to_string())?;
    Ok(home.join(".neotrix"))
}

/// 默认快照文件路径。
pub fn snapshot_path() -> Result<PathBuf, String> {
    Ok(state_dir()?.join("approval_state.json"))
}

/// 序列化友好的待审动作。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedPending {
    pub id: String,
    pub action_type: crate::l6_meta::nt_approval::ActionType,
    pub description: String,
    pub content_fingerprint: String,
    pub forecloses: Vec<String>,
    pub created_at_ms: u64,
}

impl From<&PendingAction> for PersistedPending {
    fn from(p: &PendingAction) -> Self {
        Self {
            id: p.id.clone(),
            action_type: p.action_type.clone(),
            description: p.description.clone(),
            content_fingerprint: p.content_fingerprint.as_str().to_string(),
            forecloses: p.forecloses.clone(),
            created_at_ms: now_unix_millis(),
        }
    }
}

impl From<PersistedPending> for PendingAction {
    fn from(p: PersistedPending) -> Self {
        Self {
            id: p.id,
            action_type: p.action_type,
            description: p.description,
            content_fingerprint: ActionFingerprint(p.content_fingerprint),
            forecloses: p.forecloses,
            created_at: std::time::Instant::now(),
        }
    }
}

impl PersistedPending {
    /// 反序列化时显式入口（与 `From` 同义，引擎侧调用更可读）。
    pub fn into_pending(self) -> PendingAction {
        PendingAction::from(self)
    }
}

/// 审批引擎重启快照。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalSnapshot {
    pub mode: ApprovalMode,
    pub next_id: u64,
    pub epoch: u64,
    pub actor: String,
    pub pending: Vec<PersistedPending>,
    pub decided: HashMap<String, ApprovalDecision>,
    pub audit: Vec<ApprovalAuditEntry>,
    pub audit_findings: Vec<neotrix_audit::AuditFinding>,
    pub saved_at_ms: u64,
}

impl ApprovalSnapshot {
    /// 测试/调用方可把某条 pending 的墙钟提交时间改旧，以验证过期恢复。
    pub fn set_pending_age_ms_for_test(&mut self, index: usize, age_ms: u64) {
        if let Some(p) = self.pending.get_mut(index) {
            p.created_at_ms = now_unix_millis().saturating_sub(age_ms);
        }
    }
}

pub fn load_snapshot() -> Result<ApprovalSnapshot, String> {
    load_snapshot_at(&snapshot_path()?)
}

pub fn save_snapshot(snapshot: &ApprovalSnapshot) -> Result<(), String> {
    save_snapshot_at(snapshot, &snapshot_path()?)
}

pub fn load_snapshot_at(path: &Path) -> Result<ApprovalSnapshot, String> {
    let body = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_str(&body).map_err(|e| format!("parse {}: {e}", path.display()))
}

pub fn save_snapshot_at(snapshot: &ApprovalSnapshot, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_string_pretty(snapshot)
        .map_err(|e| format!("serialize approval snapshot: {e}"))?;
    fs::write(&tmp, body).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("rename {} -> {}: {e}", tmp.display(), path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_durable_load_snapshot_at_returns_err_when_absent() {
        let path = std::env::temp_dir().join(format!(
            "neotrix_approval_absent_{}_{}.json",
            std::process::id(),
            now_unix_millis()
        ));
        let err = load_snapshot_at(&path).expect_err("absent snapshot must fail");
        assert!(err.contains("read"), "{err}");
    }
}
