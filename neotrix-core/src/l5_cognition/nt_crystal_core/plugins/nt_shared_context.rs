//! NT-SHARED-CONTEXT — Recon→tools 共享上下文（Burp 共享上下文熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做最小交换格式：归一化目标 + 发现项 + 证据引用 + JSON 往返校验。
//! 共享存储（谁写谁读、并发语义）是上层的事。无 unwrap / expect / panic.

/// 发现项。
#[derive(Debug, Clone, PartialEq)]
pub struct NtFinding {
    pub target: String,
    pub kind: String,
    pub evidence_ref: String,
}

/// 共享上下文。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NtSharedContext {
    pub target_normalized: String,
    pub findings: Vec<NtFinding>,
}

impl NtSharedContext {
    pub fn new(target_normalized: &str) -> Option<Self> {
        if target_normalized.trim().is_empty() {
            return None;
        }
        Some(Self {
            target_normalized: target_normalized.to_string(),
            findings: Vec::new(),
        })
    }

    /// 加发现项（空 kind/空引用拒绝 ⇒ `false`）。
    pub fn add_finding(&mut self, kind: &str, evidence_ref: &str) -> bool {
        if kind.trim().is_empty() || evidence_ref.trim().is_empty() {
            return false;
        }
        self.findings.push(NtFinding {
            target: self.target_normalized.clone(),
            kind: kind.to_string(),
            evidence_ref: evidence_ref.to_string(),
        });
        true
    }

    /// JSON 往返（转义齐全；序列化失败理论不可达；失败 ⇒ `None`）。
    pub fn to_json(&self) -> Option<String> {
        let mut s = format!(
            "{{\"target\":\"{}\",\"findings\":[",
            nt_json_escape(&self.target_normalized)
        );
        for (i, f) in self.findings.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!(
                "{{\"kind\":\"{}\",\"ref\":\"{}\"}}",
                nt_json_escape(&f.kind),
                nt_json_escape(&f.evidence_ref)
            ));
        }
        s.push_str("]}");
        Some(s)
    }
}

/// JSON 字符串转义（最小集：`\`、`"`、控制字符 → `u00XX`）。
pub fn nt_json_escape(s: &str) -> String {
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

/// 热插拔标记：共享上下文。
pub struct NtSharedContextPlugin;

impl super::nt_plugin::CrystalPlugin for NtSharedContextPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_shared_context"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "integration"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["context_build", "context_json"]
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
    fn test_build_and_json_roundtrip_shape() {
        let mut c = NtSharedContext::new("/api/users/{id}").expect("具名目标必须建成");
        assert!(c.add_finding("bola", "ev:1"));
        assert!(!c.add_finding("", "ev:2"));
        assert!(!c.add_finding("xss", ""));
        let j = c.to_json().expect("构建必可序列化");
        assert!(j.contains("/api/users/{id}") && j.contains("bola"));
        assert!(NtSharedContext::new("  ").is_none());
    }

    #[test]
    fn test_escape_blocks_quote_injection() {
        assert_eq!(nt_json_escape("a\"b\\c"), "a\\\"b\\\\c");
        let mut c = NtSharedContext::new("t").expect("ok");
        c.add_finding("k\"}", "e");
        let j = c.to_json().expect("ok");
        assert!(!j.contains("k\"}"), "引号必须转义");
    }
}
