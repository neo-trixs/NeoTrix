//! NT-FLOW-FILTER — 流谓词匹配（sniffnet 通知 + 黑名单熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯谓词（抓包与通知执行是宿主的事）：端口集合 / 协议集合 / 主机前缀，
//! 三条件与关系（空集合 = 该维不限）。无 unwrap / expect / panic.

/// 流谓词（调用方 per-规则供给；零硬编码名单）。
#[derive(Debug, Clone, Default)]
pub struct NtFlowPredicate {
    pub ports: Vec<u16>,
    pub protos: Vec<String>,
    pub host_prefixes: Vec<String>,
}

/// 三维全中 ⇒ `true`；任一空维视为不限。
pub fn nt_flow_matches(port: u16, proto: &str, host: &str, pred: &NtFlowPredicate) -> bool {
    if !pred.ports.is_empty() && !pred.ports.contains(&port) {
        return false;
    }
    if !pred.protos.is_empty() && !pred.protos.iter().any(|p| p.eq_ignore_ascii_case(proto)) {
        return false;
    }
    if !pred.host_prefixes.is_empty() {
        let h = host.to_ascii_lowercase();
        let hit = pred.host_prefixes.iter().any(|p| {
            let q = p.to_ascii_lowercase();
            !q.is_empty() && (h == q || h.ends_with(&format!(".{q}")))
        });
        if !hit {
            return false;
        }
    }
    true
}

/// 热插拔标记：流过滤。
pub struct NtFlowFilterPlugin;

impl super::nt_plugin::CrystalPlugin for NtFlowFilterPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_flow_filter"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "perception"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["flow_match"]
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
    fn test_predicate_conjunction() {
        let p = NtFlowPredicate {
            ports: vec![443],
            protos: vec!["https".into()],
            host_prefixes: vec!["example.com".into()],
        };
        assert!(nt_flow_matches(443, "HTTPS", "a.example.com", &p));
        assert!(!nt_flow_matches(80, "HTTPS", "a.example.com", &p));
        assert!(!nt_flow_matches(443, "https", "other.com", &p));
        assert!(
            nt_flow_matches(1, "x", "y", &NtFlowPredicate::default()),
            "全空=不限"
        );
    }
}
