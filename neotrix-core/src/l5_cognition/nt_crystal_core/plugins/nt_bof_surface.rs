//! NT-BOF-SURFACE — BOF 枚举面速查（redteam-bofs README 枚举表熔炼，2026-10-15，防御视角）。
//!
//! 只做纯数据速查：BOF 名 → 归属面（README 描述原意），供 shield 检测对账。
//! 载荷零入仓；本表不含任何攻击参数与用法。无 unwrap / expect / panic。

/// BOF 名 → 归属面（`redteam-bofs` README "Available BOFs" 表，26 项）。
pub const NT_BOF_SURFACE: &[(&str, &str)] = &[
    ("adduser-domaingroup", "account-management"),
    ("adduser-localgroup", "account-management"),
    ("bkread", "credential-access"),
    ("checkaccess", "discovery"),
    ("credguard-check", "defense-evasion-check"),
    ("curl", "command-and-control"),
    ("decrypt-credmanager", "credential-access"),
    ("dpapi-unprotect", "credential-access"),
    ("dsreg-status", "discovery"),
    ("edge-passdump", "credential-access"),
    ("enum-credmanager", "credential-access"),
    ("enum-creds", "credential-access"),
    ("enum-logon-events", "discovery"),
    ("enum-registry", "discovery"),
    ("enum-stored-accounts", "credential-access"),
    ("enum-user-right", "privilege-escalation"),
    ("fake-windows-popup", "credential-access"),
    ("enumshares", "discovery"),
    ("enumshares-file", "discovery"),
    ("listpipes", "discovery"),
    ("lsfiles", "discovery"),
    ("removeuser-domaingroup", "account-management"),
    ("removeuser-localgroup", "account-management"),
    ("sccm-wmi", "credential-access"),
    ("sccm-disk", "credential-access"),
    ("sccm-local-recon", "discovery"),
];

/// 按名查归属面；未知 ⇒ `None`。
pub fn nt_bof_area(name: &str) -> Option<&'static str> {
    NT_BOF_SURFACE
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, a)| *a)
}

/// 按面列名（调用方做覆盖对账）。
pub fn nt_bof_names_in_area(area: &str) -> Vec<&'static str> {
    NT_BOF_SURFACE
        .iter()
        .filter(|(_, a)| *a == area)
        .map(|(n, _)| *n)
        .collect()
}

/// 热插拔标记：BOF 枚举面。
pub struct NtBofSurfacePlugin;

impl super::nt_plugin::CrystalPlugin for NtBofSurfacePlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_bof_surface"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "perception"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["surface_lookup"]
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
    fn test_table_covers_26() {
        assert_eq!(NT_BOF_SURFACE.len(), 26, "README 枚举表 26 项全收录");
    }

    #[test]
    fn test_lookup_and_area_coverage() {
        assert_eq!(nt_bof_area("enum-logon-events"), Some("discovery"));
        assert_eq!(nt_bof_area("ghost-bof"), None);
        let creds = nt_bof_names_in_area("credential-access");
        assert!(creds.contains(&"enum-creds"));
        assert!(nt_bof_names_in_area("no-such-area").is_empty());
    }
}
