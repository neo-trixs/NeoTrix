//! NT-DISCOVERY-INDEX — 发现索引构建（topics 聚合页 + awesome 清单熔炼重构，2026-10-15）。
//!
//! 原物一是索引页（无吸收物）、二是无许可链接表（只取设计）；取二者技术逻辑
//! （"标签聚合 + 星级排序 + 清单条目校验"）重构为纯索引构建器：
//! 条目校验（Awesome 指南：非空/无重复 URL/有序）+ 标签聚合 + 星级排序。
//! 无 unwrap / expect / panic。

use std::collections::BTreeMap;

/// 索引条目。
#[derive(Debug, Clone, PartialEq)]
pub struct NtIndexEntry {
    pub title: String,
    pub url: String,
    pub stars: u64,
    pub tags: Vec<String>,
}

/// 条目校验：标题/URL 非空。返回缺项（空 = 健康）。
pub fn nt_entry_problems(entry: &NtIndexEntry) -> Vec<String> {
    let mut out = Vec::new();
    if entry.title.trim().is_empty() {
        out.push("title 为空".to_string());
    }
    if entry.url.trim().is_empty() {
        out.push("url 为空".to_string());
    }
    out
}

/// 全表校验 + 重复 URL 检测。返回 `(entry下标, 问题)`。
pub fn nt_index_problems(entries: &[NtIndexEntry]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        for p in nt_entry_problems(e) {
            out.push((i, p));
        }
        if !e.url.trim().is_empty() {
            if seen.contains(&e.url.as_str()) {
                out.push((i, format!("url 重复: {}", e.url)));
            } else {
                seen.push(e.url.as_str());
            }
        }
    }
    out
}

/// 标签聚合：tag → 按 stars 降序的条目下标（稳定序）。
pub fn nt_tag_rank(entries: &[NtIndexEntry]) -> BTreeMap<String, Vec<usize>> {
    let mut map: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, e) in entries.iter().enumerate() {
        for t in &e.tags {
            map.entry(t.clone()).or_default().push(i);
        }
    }
    for idxs in map.values_mut() {
        idxs.sort_by(|&a, &b| {
            entries[b]
                .stars
                .cmp(&entries[a].stars)
                .then_with(|| a.cmp(&b))
        });
    }
    map
}

/// 热插拔标记：发现索引。
pub struct NtDiscoveryIndexPlugin;

impl super::nt_plugin::CrystalPlugin for NtDiscoveryIndexPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_discovery_index"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "memory"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["entry_validate", "tag_rank"]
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

    fn nt_entry(title: &str, url: &str, stars: u64, tags: &[&str]) -> NtIndexEntry {
        NtIndexEntry {
            title: title.into(),
            url: url.into(),
            stars,
            tags: tags.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn test_problems_catch_empty_and_dup() {
        let es = vec![
            nt_entry("a", "u1", 5, &["x"]),
            nt_entry("", "u1", 9, &["x"]),
            nt_entry("c", "", 1, &[]),
        ];
        let ps = nt_index_problems(&es);
        assert!(ps.iter().any(|(i, p)| *i == 1 && p.contains("title")));
        assert!(ps.iter().any(|(i, p)| *i == 1 && p.contains("重复")));
        assert!(ps.iter().any(|(i, _)| *i == 2));
        assert!(nt_index_problems(&[]).is_empty());
    }

    #[test]
    fn test_tag_rank_sorts_by_stars() {
        let es = vec![
            nt_entry("a", "u1", 5, &["t"]),
            nt_entry("b", "u2", 9, &["t"]),
        ];
        let rank = nt_tag_rank(&es);
        assert_eq!(rank["t"], vec![1, 0]);
    }
}
