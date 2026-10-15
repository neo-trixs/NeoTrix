//! NT-HEALTH-PROBES — 确定性行级探测与 fix-first 队列（repowise 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做行级纯检查（53 条不裸抄：先落机制——注册表 + 严重度排序的修复队列）。
//! 每条探针都是无假阳式判定（命中即证据行号）。无 unwrap / expect / panic。

/// 探针命中。
#[derive(Debug, Clone, PartialEq)]
pub struct NtProbeHit {
    pub probe: String,
    pub line_no: usize,
    pub line: String,
}

/// 行探针：长行（>120 字符，不计尾换行）。
pub fn nt_probe_long_line(lines: &[String]) -> Vec<NtProbeHit> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.chars().count() > 120)
        .map(|(i, l)| NtProbeHit {
            probe: "long-line".into(),
            line_no: i + 1,
            line: l.clone(),
        })
        .collect()
}

/// 行探针：行尾空白。
pub fn nt_probe_trailing_ws(lines: &[String]) -> Vec<NtProbeHit> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.ends_with(' ') || l.ends_with('\t'))
        .map(|(i, l)| NtProbeHit {
            probe: "trailing-ws".into(),
            line_no: i + 1,
            line: l.clone(),
        })
        .collect()
}

/// 行探针：制表符缩进（空格工程里 tab 即异味）。
pub fn nt_probe_tab_indent(lines: &[String]) -> Vec<NtProbeHit> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.starts_with('\t'))
        .map(|(i, l)| NtProbeHit {
            probe: "tab-indent".into(),
            line_no: i + 1,
            line: l.clone(),
        })
        .collect()
}

/// fix-first 队列：long-line > trailing-ws > tab-indent 按严重度排序（稳定序）。
pub fn nt_fix_first_queue(hits: &[NtProbeHit]) -> Vec<NtProbeHit> {
    fn nt_sev(p: &str) -> u8 {
        match p {
            "long-line" => 0,
            "trailing-ws" => 1,
            _ => 2,
        }
    }
    let mut out = hits.to_vec();
    out.sort_by_key(|h| nt_sev(h.probe.as_str()));
    out
}

/// 热插拔标记：健康探测。
pub struct NtHealthProbesPlugin;

impl super::nt_plugin::CrystalPlugin for NtHealthProbesPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_health_probes"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "observability"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["probe_run", "fix_first_queue"]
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

    fn nt_lines(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_probes_hit_with_line_numbers() {
        let lines = nt_lines(&["ok", "trailing ", "\tindented"]);
        assert_eq!(nt_probe_trailing_ws(&lines).len(), 1);
        assert_eq!(nt_probe_trailing_ws(&lines)[0].line_no, 2);
        assert_eq!(nt_probe_tab_indent(&lines)[0].line_no, 3);
        assert!(nt_probe_long_line(&lines).is_empty());
        let long = "x".repeat(121);
        assert_eq!(nt_probe_long_line(&nt_lines(&[long.as_str()])).len(), 1);
        assert!(nt_probe_long_line(&[]).is_empty());
    }

    #[test]
    fn test_fix_first_queue_orders_by_severity() {
        let hits = vec![
            NtProbeHit {
                probe: "tab-indent".into(),
                line_no: 3,
                line: "t".into(),
            },
            NtProbeHit {
                probe: "long-line".into(),
                line_no: 1,
                line: "l".into(),
            },
            NtProbeHit {
                probe: "trailing-ws".into(),
                line_no: 2,
                line: "w".into(),
            },
        ];
        let q = nt_fix_first_queue(&hits);
        assert_eq!(q[0].probe, "long-line");
        assert_eq!(q[1].probe, "trailing-ws");
        assert_eq!(q[2].probe, "tab-indent");
    }
}
