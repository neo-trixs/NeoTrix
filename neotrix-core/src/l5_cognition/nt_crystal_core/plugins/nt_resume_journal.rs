//! NT-RESUME-JOURNAL — 恢复日志（durable checkpoint SQLite 层熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯内存日志语义（落盘是执行层的事）：op 追加 + 游标推进 + 未重放列表。
//! 崩溃恢复 = 新建空库 → 重放未完成 op（调用方按返回顺序执行）。无 unwrap / expect / panic.

/// 单条 op。
#[derive(Debug, Clone, PartialEq)]
pub struct NtJournalOp {
    pub seq: u64,
    pub payload: String,
    pub done: bool,
}

/// 恢复日志。
#[derive(Debug, Default)]
pub struct NtResumeJournal {
    ops: Vec<NtJournalOp>,
}

impl NtResumeJournal {
    pub fn new() -> Self {
        Self::default()
    }

    /// 追加 op，返回 seq（空载荷拒绝 ⇒ `None`）。
    pub fn append(&mut self, payload: &str) -> Option<u64> {
        if payload.is_empty() {
            return None;
        }
        let seq = self.ops.len() as u64 + 1;
        self.ops.push(NtJournalOp {
            seq,
            payload: payload.to_string(),
            done: false,
        });
        Some(seq)
    }

    /// 标记完成（未知 seq ⇒ `false`；重复标记幂等真）。
    pub fn mark_done(&mut self, seq: u64) -> bool {
        match self.ops.iter_mut().find(|o| o.seq == seq) {
            Some(o) => {
                o.done = true;
                true
            }
            None => false,
        }
    }

    /// 未重放列表（按 seq 升序；调用方依序执行即恢复）。
    pub fn pending(&self) -> Vec<&NtJournalOp> {
        self.ops.iter().filter(|o| !o.done).collect()
    }
}

/// 热插拔标记：恢复日志。
pub struct NtResumeJournalPlugin;

impl super::nt_plugin::CrystalPlugin for NtResumeJournalPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_resume_journal"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "memory"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["journal_append", "journal_replay"]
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
    fn test_append_replay_cycle() {
        let mut j = NtResumeJournal::new();
        assert_eq!(j.append("op-a"), Some(1));
        assert_eq!(j.append("op-b"), Some(2));
        assert_eq!(j.append(""), None);
        assert_eq!(j.pending().len(), 2);
        assert!(j.mark_done(1));
        assert!(!j.mark_done(99));
        let rest: Vec<u64> = j.pending().iter().map(|o| o.seq).collect();
        assert_eq!(rest, vec![2]);
    }
}
