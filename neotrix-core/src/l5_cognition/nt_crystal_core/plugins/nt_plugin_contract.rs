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

/// 打包校验（`strict:false` bundle 语义熔炼）：严格包必须自带能力声明；
/// 非严格包允许空能力（宽松分发）。返回缺项（空 = 健康）。
pub fn nt_bundle_problems(strict: bool, capabilities: &[String]) -> Vec<String> {
    if strict && capabilities.is_empty() {
        return vec!["strict 包无能力声明".to_string()];
    }
    Vec::new()
}

/// 清单校验（PilotDeck `plugin.json` 面熔炼）：name 必填；tools/skills/hooks
/// 可空（未声明面 = 未提供该面，不是缺陷）。
pub fn nt_manifest_problems(
    name: &str,
    version: &str,
    tools: &[String],
    skills: &[String],
    hooks: &[String],
) -> Vec<String> {
    let mut out = nt_contract_problems(name, version);
    if tools.is_empty() && skills.is_empty() && hooks.is_empty() {
        out.push("三面全空（tools/skills/hooks 至少声明一面）".to_string());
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

    #[test]
    fn test_bundle_and_manifest() {
        assert!(nt_bundle_problems(true, &["a".to_string()]).is_empty());
        assert_eq!(nt_bundle_problems(true, &[]).len(), 1);
        assert!(nt_bundle_problems(false, &[]).is_empty(), "非严格包允许空能力");
        assert!(nt_manifest_problems("p", "1.0", &["t".to_string()], &[], &[]).is_empty());
        assert!(!nt_manifest_problems("p", "1.0", &[], &[], &[]).is_empty(), "三面全空必须报");
        assert_eq!(nt_manifest_problems("", "", &[], &[], &[]).len(), 3);
    }
}
