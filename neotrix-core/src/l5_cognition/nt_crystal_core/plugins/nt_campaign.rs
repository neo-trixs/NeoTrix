//! NT-CAMPAIGN — 战役状态机（TORCH campaign/state 五文件熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯数据状态：loot 收集、deadends 抗重做（去重）、killchain 记录、
//! next_move 候选过滤（Deadends 里的不再试，全死 ⇒ `None`）。
//! 攻击语义不入仓：entry 是不透明字符串，本模块不解释内容。无 unwrap / expect / panic。

use std::collections::HashSet;

/// 单目标战役状态。
#[derive(Debug, Default)]
pub struct NtCampaignState {
    loot: Vec<String>,
    deadends: HashSet<String>,
    killchain: Vec<String>,
}

impl NtCampaignState {
    pub fn new() -> Self {
        Self::default()
    }

    /// 记一条 loot（去重；空串拒绝）。
    pub fn record_loot(&mut self, entry: &str) -> bool {
        if entry.is_empty() || self.loot.iter().any(|x| x == entry) {
            return false;
        }
        self.loot.push(entry.to_string());
        true
    }

    /// 记一条 deadend（去重；空串拒绝）。返回是否为新增。
    pub fn record_deadend(&mut self, entry: &str) -> bool {
        if entry.is_empty() {
            return false;
        }
        self.deadends.insert(entry.to_string())
    }

    /// killchain 追加一步（时序保留，不过滤）。
    pub fn record_killchain(&mut self, step: &str) {
        if !step.is_empty() {
            self.killchain.push(step.to_string());
        }
    }

    /// 下一步：首个不在 deadends 的候选；全死 ⇒ `None`。
    pub fn next_move<'a>(&self, candidates: &'a [String]) -> Option<&'a String> {
        candidates.iter().find(|c| !self.deadends.contains(*c))
    }

    pub fn loot_count(&self) -> usize {
        self.loot.len()
    }

    pub fn deadend_count(&self) -> usize {
        self.deadends.len()
    }
}

/// 热插拔标记：战役状态。
pub struct NtCampaignPlugin;

impl super::nt_plugin::CrystalPlugin for NtCampaignPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_campaign"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "reasoning"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["deadend_record", "next_move"]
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
    fn test_deadend_dedups_and_next_skips() {
        let mut st = NtCampaignState::new();
        assert!(st.record_deadend("port-scan"));
        assert!(!st.record_deadend("port-scan"), "重复 deadend 不计数");
        assert!(!st.record_deadend(""));
        let cands = vec!["port-scan".to_string(), "enum-shares".to_string()];
        assert_eq!(st.next_move(&cands), Some(&"enum-shares".to_string()));
        assert_eq!(st.deadend_count(), 1);
    }

    #[test]
    fn test_all_dead_returns_none() {
        let mut st = NtCampaignState::new();
        st.record_deadend("a");
        let cands = vec!["a".to_string()];
        assert!(st.next_move(&cands).is_none());
        assert!(st.next_move(&[]).is_none());
    }

    #[test]
    fn test_loot_and_killchain() {
        let mut st = NtCampaignState::new();
        assert!(st.record_loot("hash-1"));
        assert!(!st.record_loot("hash-1"));
        assert!(!st.record_loot(""));
        st.record_killchain("recon");
        st.record_killchain("recon");
        assert_eq!(st.loot_count(), 1);
    }
}
