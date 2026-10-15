//! NT-SUITE-SELECT — 套件分级选取（iFixAi suite 分级熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯选取：条目自带分级（smoke < strategic < essential < core < extended < all），
//! 按目标分级取子集（含该级及以下）。分级语义调用方定义。无 unwrap / expect / panic.

/// 分级（序即包含序）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NtSuiteTier {
    Smoke,
    Strategic,
    Essential,
    Core,
    Extended,
    All,
}

/// 条目（id + 分级由调用方供给）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtSuiteItem {
    pub id: String,
    pub tier: NtSuiteTier,
}

/// 选取：tier ≤ 目标者（保序：输入序）。
pub fn nt_suite_select(items: &[NtSuiteItem], target: NtSuiteTier) -> Vec<&NtSuiteItem> {
    items.iter().filter(|i| i.tier <= target).collect()
}

/// 热插拔标记：套件选取。
pub struct NtSuiteSelectPlugin;

impl super::nt_plugin::CrystalPlugin for NtSuiteSelectPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_suite_select"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "observability"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["suite_select"]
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
    fn test_select_includes_lower_tiers() {
        use NtSuiteTier::*;
        let items = vec![
            NtSuiteItem {
                id: "a".into(),
                tier: Smoke,
            },
            NtSuiteItem {
                id: "b".into(),
                tier: Core,
            },
            NtSuiteItem {
                id: "c".into(),
                tier: Essential,
            },
        ];
        let got: Vec<&str> = nt_suite_select(&items, Essential)
            .iter()
            .map(|i| i.id.as_str())
            .collect();
        assert_eq!(got, vec!["a", "c"], "保输入序，只取 ≤Essential");
        assert_eq!(nt_suite_select(&items, All).len(), 3);
        assert!(nt_suite_select(&[], Core).is_empty());
    }
}
