//! NT-CHECKPOINT — 检查点存取状态机（pi-durable-assistant 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做内存态 save/resume（SQLite 落盘是执行层的事，不在本模块）：
//! 同 label 多版本按 rev 递增，resume 取最新。无 unwrap / expect / panic。

use std::collections::HashMap;

/// 单个检查点。
#[derive(Debug, Clone, PartialEq)]
pub struct NtCheckpoint {
    pub label: String,
    pub rev: u64,
    pub snapshot: String,
}

/// 检查点库（内存态；label → 按 rev 递增的版本链）。
#[derive(Debug, Default)]
pub struct NtCheckpointStore {
    chains: HashMap<String, Vec<NtCheckpoint>>,
}

impl NtCheckpointStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 存一个版本，返回其 rev（首版 rev=1；空 snapshot 拒绝存 ⇒ `None`）。
    pub fn save(&mut self, label: &str, snapshot: &str) -> Option<u64> {
        if snapshot.is_empty() {
            return None;
        }
        let chain = self.chains.entry(label.to_string()).or_default();
        let rev = chain.len() as u64 + 1;
        chain.push(NtCheckpoint {
            label: label.to_string(),
            rev,
            snapshot: snapshot.to_string(),
        });
        Some(rev)
    }

    /// 取最新版本；无此 label ⇒ `None`（调用方解释"无检查点"，不 panic）。
    pub fn resume(&self, label: &str) -> Option<&NtCheckpoint> {
        self.chains.get(label).and_then(|c| c.last())
    }

    /// 某 label 的版本数（不存在 ⇒ 0）。
    pub fn revisions(&self, label: &str) -> usize {
        self.chains.get(label).map(|c| c.len()).unwrap_or(0)
    }
}

/// 热插拔标记：检查点。
pub struct NtCheckpointPlugin;

impl super::nt_plugin::CrystalPlugin for NtCheckpointPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_checkpoint"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "memory"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["checkpoint_save", "checkpoint_resume"]
    }
    fn speculation_safe(&self) -> bool {
        false
    }
    fn fan_out_safe(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_save_resume_latest() {
        let mut s = NtCheckpointStore::new();
        assert_eq!(s.save("agent", "state-1"), Some(1));
        assert_eq!(s.save("agent", "state-2"), Some(2));
        let cur = s.resume("agent").expect("刚存必须能恢复");
        assert_eq!(cur.rev, 2);
        assert_eq!(cur.snapshot, "state-2");
        assert_eq!(s.revisions("agent"), 2);
    }

    #[test]
    fn test_missing_and_empty() {
        let mut s = NtCheckpointStore::new();
        assert!(s.resume("ghost").is_none());
        assert_eq!(s.revisions("ghost"), 0);
        assert_eq!(s.save("agent", ""), None, "空快照拒绝存");
    }
}
