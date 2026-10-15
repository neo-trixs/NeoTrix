//! NT-IDENTITY-SET — 身份文件集校验（fastclaw SOUL/IDENTITY/MEMORY.md 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯集合校验：必需三件套是否齐（文件名比对，不读内容、不定内容规范）。
//! 身份语义（写什么）是 agent 治理的事。无 unwrap / expect / panic.

/// 必需身份文件（fastclaw 三件套形状）。
pub const NT_IDENTITY_REQUIRED: &[&str] = &["SOUL.md", "IDENTITY.md", "MEMORY.md"];

/// 缺件列表（空 = 齐全）。比对精确文件名（大小写敏感）。
pub fn nt_identity_gaps(present: &[String]) -> Vec<String> {
    NT_IDENTITY_REQUIRED
        .iter()
        .filter(|r| !present.iter().any(|p| p == **r))
        .map(|r| r.to_string())
        .collect()
}

/// 热插拔标记：身份文件集。
pub struct NtIdentitySetPlugin;

impl super::nt_plugin::CrystalPlugin for NtIdentitySetPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_identity_set"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "memory"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["identity_check"]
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
    fn test_gaps_lists_missing_only() {
        let present = vec!["SOUL.md".to_string(), "other.md".to_string()];
        assert_eq!(
            nt_identity_gaps(&present),
            vec!["IDENTITY.md".to_string(), "MEMORY.md".to_string()]
        );
        let full = vec![
            "SOUL.md".to_string(),
            "IDENTITY.md".to_string(),
            "MEMORY.md".to_string(),
        ];
        assert!(nt_identity_gaps(&full).is_empty());
        assert_eq!(nt_identity_gaps(&[]).len(), 3);
    }
}
