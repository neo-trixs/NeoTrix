//! NT-SESSION-MAP — 红线会话地图构建（agentplay `agentplay/v1` 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯数据构建：session/totals/repos/files 四表 JSON（serde_json 已是本仓依赖）。
//! 脱敏由调用方先行（`nt_shell_verb_only` / `NtPathMode` 同源契约），
//! 本模块不收原始命令串 —— 只收已脱敏的动词与计数。无 unwrap / expect / panic。

use std::collections::BTreeMap;

/// 会话地图（可分享形态：无 prompt、无 IO、无原始参数）。
#[derive(Debug, Clone, Default)]
pub struct NtSessionMap {
    pub session: String,
    pub verbs: BTreeMap<String, u64>,
    pub repos: Vec<String>,
    pub files: Vec<String>,
}

impl NtSessionMap {
    pub fn new(session: &str) -> Self {
        Self {
            session: session.to_string(),
            ..Default::default()
        }
    }

    /// 记一个已脱敏动词（空串拒绝）。
    pub fn add_verb(&mut self, verb: &str) {
        if !verb.trim().is_empty() {
            *self.verbs.entry(verb.to_string()).or_insert(0) += 1;
        }
    }

    /// 总次数（四表 totals）。
    pub fn total_events(&self) -> u64 {
        self.verbs.values().sum()
    }

    /// 序列化为四表 JSON；失败（理论不可达）⇒ 空对象。
    pub fn to_json(&self) -> String {
        let mut repos = self.repos.clone();
        repos.sort();
        repos.dedup();
        let mut files = self.files.clone();
        files.sort();
        files.dedup();
        serde_json::json!({
            "session": self.session,
            "totals": { "events": self.total_events() },
            "repos": repos,
            "files": files,
            "verbs": self.verbs,
        })
        .to_string()
    }
}

/// 热插拔标记：会话地图。
pub struct NtSessionMapPlugin;

impl super::nt_plugin::CrystalPlugin for NtSessionMapPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_session_map"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "observability"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["session_map_build"]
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
    fn test_map_counts_and_dedups() {
        let mut m = NtSessionMap::new("s1");
        m.add_verb("git");
        m.add_verb("git");
        m.add_verb("");
        m.add_verb("cargo");
        m.repos.push("b".into());
        m.repos.push("a".into());
        m.repos.push("a".into());
        assert_eq!(m.total_events(), 3);
        let j = m.to_json();
        assert!(j.contains("\"events\":3"));
        assert!(j.contains("\"repos\":[\"a\",\"b\"]"));
        assert!(!j.contains("commit -m"), "原始参数永不进入地图");
    }

    #[test]
    fn test_empty_map_is_valid_json() {
        let m = NtSessionMap::new("s0");
        let v: serde_json::Value =
            serde_json::from_str(&m.to_json()).expect("空地图也必须是合法 JSON");
        assert_eq!(v["totals"]["events"], 0);
    }
}
