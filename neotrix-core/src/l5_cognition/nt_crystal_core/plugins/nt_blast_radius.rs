//! NT-BLAST-RADIUS — 爆炸半径（repowise blast-radius 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯图遍历：调用方供给边表（from → to），BFS 求变更影响闭包。
//! 缺失联改 = 影响闭包内但未包含在变更集中的节点。无 unwrap / expect / panic.

use std::collections::{HashMap, HashSet, VecDeque};

/// 影响闭包：从 `changed` 出发沿边可达的全部节点（含自身），排序输出。
pub fn nt_blast_radius(edges: &[(String, String)], changed: &[String]) -> Vec<String> {
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for (a, b) in edges {
        adj.entry(a.as_str()).or_default().push(b.as_str());
    }
    let mut seen: HashSet<&str> = HashSet::new();
    let mut q: VecDeque<&str> = VecDeque::new();
    for c in changed {
        if seen.insert(c.as_str()) {
            q.push_back(c.as_str());
        }
    }
    while let Some(n) = q.pop_front() {
        if let Some(next) = adj.get(n) {
            for m in next {
                if seen.insert(m) {
                    q.push_back(m);
                }
            }
        }
    }
    let mut out: Vec<String> = seen.into_iter().map(|s| s.to_string()).collect();
    out.sort();
    out
}

/// 缺失联改：影响闭包 − 变更集（调用方应一并回归这些节点）。
pub fn nt_missing_cochange(blast: &[String], changed: &[String]) -> Vec<String> {
    let have: HashSet<&str> = changed.iter().map(|s| s.as_str()).collect();
    let mut out: Vec<String> = blast
        .iter()
        .filter(|b| !have.contains(b.as_str()))
        .cloned()
        .collect();
    out.sort();
    out
}

/// 记忆图影响闭包：沿 `Adjacency` 出边 BFS（调用方：记忆影响分析）。
/// 与边表版同语义，图源为活记忆邻接（`nt_graph_index` 同级互引）。
pub fn nt_blast_memory(adj: &super::nt_graph_index::Adjacency, changed: &[String]) -> Vec<String> {
    use std::collections::{HashSet, VecDeque};
    let mut seen: HashSet<String> = HashSet::new();
    let mut q: VecDeque<String> = VecDeque::new();
    for c in changed {
        if seen.insert(c.clone()) {
            q.push_back(c.clone());
        }
    }
    while let Some(n) = q.pop_front() {
        for m in adj.out_neighbors(&n) {
            if seen.insert(m.clone()) {
                q.push_back(m.clone());
            }
        }
    }
    let mut out: Vec<String> = seen.into_iter().collect();
    out.sort();
    out
}

/// 热插拔标记：爆炸半径。
pub struct NtBlastRadiusPlugin;

impl super::nt_plugin::CrystalPlugin for NtBlastRadiusPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_blast_radius"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "perception"
    }
    /// 组合配方：`blast_memory` 消费 `nt_graph_index::Adjacency`（同级互引实测）。
    fn composes_from(&self) -> Vec<&'static str> {
        vec!["nt_graph_index"]
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["blast_radius", "missing_cochange", "blast_memory"]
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

    fn nt_edges(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn test_blast_closure_and_missing() {
        let edges = nt_edges(&[("a", "b"), ("b", "c"), ("a", "d"), ("x", "y")]);
        let blast = nt_blast_radius(&edges, &["a".to_string()]);
        assert_eq!(blast, vec!["a", "b", "c", "d"]);
        let missing = nt_missing_cochange(&blast, &["a".to_string(), "b".to_string()]);
        assert_eq!(missing, vec!["c", "d"]);
        assert!(nt_missing_cochange(&blast, &blast).is_empty());
    }

    #[test]
    fn test_cycles_and_empty() {
        let edges = nt_edges(&[("a", "b"), ("b", "a")]);
        assert_eq!(nt_blast_radius(&edges, &["a".to_string()]), vec!["a", "b"]);
        assert!(nt_blast_radius(&[], &["z".to_string()]) == vec!["z"]);
        assert!(nt_blast_radius(&edges, &[]).is_empty());
    }

    #[test]
    fn test_blast_memory_uses_live_adjacency() {
        use crate::l5_cognition::nt_crystal_core::consciousness::{Memory, MemoryType};
        use std::collections::HashMap;
        fn nt_mem(id: &str, links: &[&str]) -> Memory {
            Memory {
                id: id.to_string(),
                content: "c".to_string(),
                memory_type: MemoryType::Fact,
                domain: "test".to_string(),
                strength: 1.0,
                confidence: 1.0,
                importance: 0.5,
                connections: links.iter().map(|s| s.to_string()).collect(),
                depth: crate::l5_cognition::nt_crystal_core::MemoryDepth::Active,
                vars: crate::l5_cognition::nt_crystal_core::NtMemoryVars::default(),
                evidence_weight: 1.0,
                inferred_ratio: 0.0,
                semi_life: crate::l5_cognition::nt_crystal_core::SHELF_LIFE_DEFAULT_DAYS,
                expired: false,
                affect: crate::l5_cognition::nt_crystal_core::NtAffect::default(),
                created_at: 0,
                last_accessed: 0,
                access_count: 0,
            }
        }
        let mut mems = HashMap::new();
        mems.insert("a".to_string(), nt_mem("a", &["b"]));
        mems.insert("b".to_string(), nt_mem("b", &["c"]));
        mems.insert("c".to_string(), nt_mem("c", &[]));
        let adj = super::super::nt_graph_index::Adjacency::from_memories(&mems);
        assert_eq!(
            nt_blast_memory(&adj, &["a".to_string()]),
            vec!["a", "b", "c"]
        );
        assert!(nt_blast_memory(&adj, &[]).is_empty());
    }
}
