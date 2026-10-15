//! NT-POLICY-SEQUENCE — 许可动作序列扫描（Policy Lab 有害序列熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯序列检查：调用方供给"禁止相邻对"（前动作 → 后动作），扫描序列报首个
//! 违规下标。最短有害序列的"最短性"证明是搜索层的事，不在本模块。
//! 无 unwrap / expect / panic.

/// 扫描：返回首个违规 `(下标, 前, 后)`；无违规 ⇒ `None`。
/// 空序列/单元素 ⇒ `None`（无相邻对可言）。
pub fn nt_sequence_scan(
    seq: &[String],
    forbidden_pairs: &[(String, String)],
) -> Option<(usize, String, String)> {
    if seq.len() < 2 {
        return None;
    }
    for (i, w) in seq.windows(2).enumerate() {
        let (a, b) = (&w[0], &w[1]);
        if forbidden_pairs.iter().any(|(x, y)| x == a && y == b) {
            return Some((i + 1, a.clone(), b.clone()));
        }
    }
    None
}

/// 最短有害路径（BFS）：从 `starts` 任一起点沿 `edges` 走，首条命中禁止对的
/// 最短路径；`max_depth` 截断（0 ⇒ 空）；无 ⇒ `None`。
/// "最短性"在此有构造证明（BFS 按层扩张，首中即最短）。
pub fn nt_shortest_harmful(
    edges: &[(String, String)],
    forbidden_pairs: &[(String, String)],
    starts: &[String],
    max_depth: usize,
) -> Option<Vec<String>> {
    use std::collections::{HashMap, HashSet, VecDeque};
    if max_depth == 0 || starts.is_empty() {
        return None;
    }
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for (a, b) in edges {
        adj.entry(a.as_str()).or_default().push(b.as_str());
    }
    let banned = |a: &str, b: &str| forbidden_pairs.iter().any(|(x, y)| x == a && y == b);
    let mut seen: HashSet<String> = HashSet::new();
    let mut q: VecDeque<Vec<String>> = VecDeque::new();
    for s in starts {
        seen.insert(s.clone());
        q.push_back(vec![s.clone()]);
    }
    while let Some(path) = q.pop_front() {
        if path.len() - 1 >= max_depth {
            continue;
        }
        let last = path[path.len() - 1].clone();
        if let Some(next) = adj.get(last.as_str()) {
            for m in next {
                if banned(&last, m) {
                    let mut hit = path.clone();
                    hit.push(m.to_string());
                    return Some(hit);
                }
                if seen.insert(m.to_string()) {
                    let mut np = path.clone();
                    np.push(m.to_string());
                    q.push_back(np);
                }
            }
        }
    }
    None
}

/// 热插拔标记：策略序列。
pub struct NtPolicySequencePlugin;

impl super::nt_plugin::CrystalPlugin for NtPolicySequencePlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_policy_sequence"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "reasoning"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["sequence_scan", "shortest_harmful"]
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
    fn test_scan_reports_first_violation() {
        let bans = vec![("grant".to_string(), "exfil".to_string())];
        let seq = vec!["auth".to_string(), "grant".to_string(), "exfil".to_string()];
        assert_eq!(
            nt_sequence_scan(&seq, &bans),
            Some((2, "grant".to_string(), "exfil".to_string()))
        );
        assert!(nt_sequence_scan(&["a".to_string()], &bans).is_none());
        assert!(nt_sequence_scan(&[], &bans).is_none());
        assert!(nt_sequence_scan(&seq, &[]).is_none());
    }

    #[test]
    fn test_shortest_harmful_is_shortest() {
        let edges = vec![
            ("s".to_string(), "a".to_string()),
            ("a".to_string(), "b".to_string()),
            ("s".to_string(), "b".to_string()),
            ("b".to_string(), "evil".to_string()),
        ];
        let bans = vec![("b".to_string(), "evil".to_string())];
        // s→b→evil（2 步）短于 s→a→b→evil（3 步），BFS 必中短者。
        assert_eq!(
            nt_shortest_harmful(&edges, &bans, &["s".to_string()], 10),
            Some(vec!["s".to_string(), "b".to_string(), "evil".to_string()])
        );
        assert!(
            nt_shortest_harmful(&edges, &bans, &["s".to_string()], 1).is_none(),
            "深度截断"
        );
        assert!(nt_shortest_harmful(&edges, &[], &["s".to_string()], 10).is_none());
        assert!(nt_shortest_harmful(&edges, &bans, &[], 10).is_none());
    }
}
