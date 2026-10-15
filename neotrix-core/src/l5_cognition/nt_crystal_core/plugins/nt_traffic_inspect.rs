//! NT-TRAFFIC-INSPECT — 流量记录归一化与聚合（sniffnet 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯数据变换（capture→parse→manage 的数据形态，不含抓包 I/O）：
//! 流归一化 → 按五元组聚合 → 黑名单前缀标记。无 unwrap / expect / panic。

/// 单条流量记录（已解析形态；抓包 I/O 不在本模块）。
#[derive(Debug, Clone, PartialEq)]
pub struct NtFlowRecord {
    pub src: String,
    pub dst: String,
    pub port: u16,
    pub proto: String,
    pub bytes_up: u64,
    pub bytes_down: u64,
}

/// 流 key：`proto://dst:port`（host 小写；http:80 / https:443 省略默认端口）。
pub fn nt_flow_key(flow: &NtFlowRecord) -> String {
    let proto = flow.proto.to_ascii_lowercase();
    let host = flow.dst.to_ascii_lowercase();
    let default_port =
        (proto == "http" && flow.port == 80) || (proto == "https" && flow.port == 443);
    if default_port {
        format!("{proto}://{host}")
    } else {
        format!("{proto}://{host}:{}", flow.port)
    }
}

/// 聚合：按 key 求和（up/down/count），按总量降序。纯函数。
pub fn nt_aggregate_flows(flows: &[NtFlowRecord]) -> Vec<(String, u64, u64, usize)> {
    use std::collections::HashMap;
    let mut acc: HashMap<String, (u64, u64, usize)> = HashMap::new();
    for f in flows {
        let e = acc.entry(nt_flow_key(f)).or_insert((0, 0, 0));
        e.0 = e.0.saturating_add(f.bytes_up);
        e.1 = e.1.saturating_add(f.bytes_down);
        e.2 += 1;
    }
    let mut out: Vec<(String, u64, u64, usize)> =
        acc.into_iter().map(|(k, (u, d, c))| (k, u, d, c)).collect();
    out.sort_by(|a, b| (b.1 + b.2).cmp(&(a.1 + a.2)).then_with(|| a.0.cmp(&b.0)));
    out
}

/// 黑名单标记：dst 命中任一前缀即 true（精确/CIDR 完整判定是执行层的事，此处只做前缀初筛）。
pub fn nt_flag_blacklisted(flow: &NtFlowRecord, prefixes: &[String]) -> bool {
    prefixes
        .iter()
        .any(|p| !p.is_empty() && flow.dst.starts_with(p.as_str()))
}

/// 热插拔标记：流量检查。
pub struct NtTrafficInspectPlugin;

impl super::nt_plugin::CrystalPlugin for NtTrafficInspectPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_traffic_inspect"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "perception"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["flow_normalize", "flow_aggregate", "blacklist_flag"]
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

    fn nt_flow(dst: &str, port: u16, up: u64, down: u64) -> NtFlowRecord {
        NtFlowRecord {
            src: "10.0.0.1".into(),
            dst: dst.into(),
            port,
            proto: "HTTPS".into(),
            bytes_up: up,
            bytes_down: down,
        }
    }

    #[test]
    fn test_flow_key_normalizes() {
        assert_eq!(
            nt_flow_key(&nt_flow("Example.COM", 443, 1, 1)),
            "https://example.com"
        );
        assert_eq!(
            nt_flow_key(&nt_flow("example.com", 8443, 1, 1)),
            "https://example.com:8443"
        );
    }

    #[test]
    fn test_aggregate_sums_and_orders() {
        let flows = vec![
            nt_flow("a.com", 443, 10, 10),
            nt_flow("b.com", 443, 100, 0),
            nt_flow("A.COM", 443, 5, 5),
        ];
        let agg = nt_aggregate_flows(&flows);
        assert_eq!(agg.len(), 2);
        assert_eq!(agg[0].0, "https://b.com");
        assert_eq!(agg[1].3, 2, "大小写归一后 a.com 应合并计数");
        assert_eq!(agg[1].1 + agg[1].2, 30);
        assert!(nt_aggregate_flows(&[]).is_empty());
    }

    #[test]
    fn test_blacklist_prefix() {
        let f = nt_flow("10.9.0.5", 443, 1, 1);
        assert!(nt_flag_blacklisted(&f, &["10.9.".to_string()]));
        assert!(!nt_flag_blacklisted(&f, &["192.168.".to_string(), "".to_string()]));
    }
}
