//! NT-SEED-LEDGER — 种子幂等台账（seed-to-SQLite harness 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯幂等账：种子名集合 + 待播种列表（已播种者跳过）。DB 执行是 harness 层的事。
//! 无 unwrap / expect / panic.

use std::collections::HashSet;

/// 种子台账。
#[derive(Debug, Default)]
pub struct NtSeedLedger {
    applied: HashSet<String>,
}

impl NtSeedLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// 标记已播种（空名拒绝 ⇒ `false`）。
    pub fn mark_applied(&mut self, name: &str) -> bool {
        if name.trim().is_empty() {
            return false;
        }
        self.applied.insert(name.to_string());
        true
    }

    /// 待播种：候选名中未播种者（保序、去重）。
    pub fn pending(&self, candidates: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        for c in candidates {
            if !c.trim().is_empty() && !self.applied.contains(c) && !out.contains(c) {
                out.push(c.clone());
            }
        }
        out
    }
}

/// 热插拔标记：种子台账。
pub struct NtSeedLedgerPlugin;

impl super::nt_plugin::CrystalPlugin for NtSeedLedgerPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_seed_ledger"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "memory"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["seed_pending"]
    }
    fn speculation_safe(&self) -> bool {
        true
    }
    fn fan_out_safe(&self) -> bool {
        true
    }
    fn tool_quota(&self) -> u32 {
        20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pending_skips_applied_and_dups() {
        let mut l = NtSeedLedger::new();
        assert!(l.mark_applied("s1"));
        assert!(!l.mark_applied("  "));
        let cands = vec![
            "s1".to_string(),
            "s2".to_string(),
            "s2".to_string(),
            "".to_string(),
        ];
        assert_eq!(l.pending(&cands), vec!["s2".to_string()]);
        assert!(l.pending(&[]).is_empty());
    }
}
