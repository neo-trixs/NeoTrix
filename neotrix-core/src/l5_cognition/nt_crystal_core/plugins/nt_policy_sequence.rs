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
        vec!["sequence_scan"]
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
}
