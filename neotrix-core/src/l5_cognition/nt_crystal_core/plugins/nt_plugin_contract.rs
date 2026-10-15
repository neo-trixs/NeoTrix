//! NT-PLUGIN-CONTRACT — 插件契约校验（claude-plugins `plugin.json` + immutable slug 熔炼，2026-10-15）。
//!
//! 只做纯契约检查：slug 不可变 + renames 改名映射解析。
//! 无 unwrap / expect / panic。

/// 改名映射解析：旧 slug 经 renames 表解析为现行 slug；
/// 表中无 ⇒ 返回原串（未改名）；空串 ⇒ `None`。
pub fn nt_slug_resolve(renames: &[(String, String)], slug: &str) -> Option<String> {
    if slug.is_empty() {
        return None;
    }
    for (old, new) in renames {
        if old == slug {
            return Some(new.clone());
        }
    }
    Some(slug.to_string())
}

/// 契约校验：slug 非空 + 版本非空。返回缺项列表（空 = 合约健康）。
pub fn nt_contract_problems(slug: &str, version: &str) -> Vec<String> {
    let mut out = Vec::new();
    if slug.trim().is_empty() {
        out.push("slug 为空（immutable slug 缺失）".to_string());
    }
    if version.trim().is_empty() {
        out.push("version 为空".to_string());
    }
    out
}

/// 热插拔标记：插件契约。
pub struct NtPluginContractPlugin;

impl super::nt_plugin::CrystalPlugin for NtPluginContractPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_plugin_contract"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "integration"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["slug_resolve", "contract_validate"]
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
    fn test_slug_resolve_follows_renames() {
        let table = vec![("old-a".to_string(), "new-a".to_string())];
        assert_eq!(nt_slug_resolve(&table, "old-a"), Some("new-a".to_string()));
        assert_eq!(
            nt_slug_resolve(&table, "steady"),
            Some("steady".to_string())
        );
        assert_eq!(nt_slug_resolve(&table, ""), None);
        assert_eq!(nt_slug_resolve(&[], "x"), Some("x".to_string()));
    }

    #[test]
    fn test_contract_problems_lists_gaps() {
        assert!(nt_contract_problems("s", "1.0").is_empty());
        assert_eq!(nt_contract_problems("", "1.0").len(), 1);
        assert_eq!(nt_contract_problems("", "").len(), 2);
    }
}
