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

    /// 快照落盘（state 文件执行件）：`snapshot_json` 写入 `path`（覆写）。
    /// 父目录不存在 ⇒ Err（不建目录：路径归属是调用方的决定）。
    pub fn write_snapshot(&self, path: &std::path::Path) -> std::io::Result<()> {
        std::fs::write(path, self.snapshot_json())
    }

    /// 快照导出（state 文件格式 v1）：loot/deadends/killchain 三表 JSON。
    /// deadends 排序输出（确定性）；失败（理论不可达）⇒ 空对象。
    pub fn snapshot_json(&self) -> String {
        use std::fmt::Write;
        let mut dead: Vec<&String> = self.deadends.iter().collect();
        dead.sort();
        let mut s = String::from("{\"v\":1,\"loot\":[");
        for (i, l) in self.loot.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "\"{}\"", nt_json_escape(l));
        }
        s.push_str("],\"deadends\":[");
        for (i, d) in dead.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "\"{}\"", nt_json_escape(d));
        }
        s.push_str("],\"killchain\":[");
        for (i, k) in self.killchain.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "\"{}\"", nt_json_escape(k));
        }
        s.push_str("]}");
        s
    }
}

/// JSON 字符串转义（与 `nt_shared_context` 同口径；复用而非依赖，避免跨插件调用）。
fn nt_json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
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
        vec!["deadend_record", "next_move", "state_snapshot", "state_write"]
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

    #[test]
    fn test_snapshot_json_is_deterministic() {
        let mut st = NtCampaignState::new();
        st.record_loot("h1");
        st.record_deadend("b");
        st.record_deadend("a");
        st.record_killchain("r\"x");
        let j = st.snapshot_json();
        assert!(j.contains("\"v\":1"));
        assert!(
            j.contains("\"deadends\":[\"a\",\"b\"]"),
            "deadends 排序输出：{j}"
        );
        assert!(j.contains("r\\\"x"), "引号转义：{j}");
        let v: serde_json::Value = serde_json::from_str(&j).expect("快照必须是合法 JSON");
        assert_eq!(v["loot"][0], "h1");
    }

    #[test]
    fn test_write_snapshot_roundtrip() {
        let mut st = NtCampaignState::new();
        st.record_loot("h1");
        let dir = std::env::temp_dir().join(format!(
            "nt_campaign_{}_{}",
            std::process::id(),
            "snap"
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let p = dir.join("state.json");
        // 父目录不存在 ⇒ 拒写（路径归属调用方）。
        assert!(st.write_snapshot(&p).is_err());
        std::fs::create_dir_all(&dir).expect("tmpdir");
        st.write_snapshot(&p).expect("落盘");
        let back = std::fs::read_to_string(&p).expect("回读");
        assert_eq!(back, st.snapshot_json());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
