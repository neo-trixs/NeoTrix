//! NT-DASHBOARD-CARDS — 仪表卡片构建（profound 引擎可视化熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯卡片数据：标题/指标/阈值 → 状态（ok/warn/crit）+ Markdown 行。
//! 数据源接入是上层的事。无 unwrap / expect / panic.

/// 卡片状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtCardStatus {
    Ok,
    Warn,
    Crit,
}

impl NtCardStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            NtCardStatus::Ok => "ok",
            NtCardStatus::Warn => "warn",
            NtCardStatus::Crit => "crit",
        }
    }
}

/// 阈值判定：value ≥ crit ⇒ Crit；≥ warn ⇒ Warn；余 Ok。
/// warn ≥ crit 的病态配置 ⇒ 一律 Crit（fail-closed，不猜阈值意图）。
pub fn nt_card_status(value: f64, warn: f64, crit: f64) -> NtCardStatus {
    if warn >= crit {
        return NtCardStatus::Crit;
    }
    if value >= crit {
        NtCardStatus::Crit
    } else if value >= warn {
        NtCardStatus::Warn
    } else {
        NtCardStatus::Ok
    }
}

/// 卡片行：`| title | value | status |`；标题空 ⇒ `None`。
pub fn nt_card_line(title: &str, value: f64, status: NtCardStatus) -> Option<String> {
    if title.trim().is_empty() {
        return None;
    }
    Some(format!(
        "| {} | {:.2} | {} |",
        title.trim(),
        value,
        status.as_str()
    ))
}

/// 热插拔标记：仪表卡片。
pub struct NtDashboardCardsPlugin;

impl super::nt_plugin::CrystalPlugin for NtDashboardCardsPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_dashboard_cards"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "observability"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["card_status", "card_line"]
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
    fn test_threshold_tiers() {
        assert_eq!(nt_card_status(1.0, 5.0, 9.0), NtCardStatus::Ok);
        assert_eq!(nt_card_status(5.0, 5.0, 9.0), NtCardStatus::Warn);
        assert_eq!(nt_card_status(9.5, 5.0, 9.0), NtCardStatus::Crit);
        assert_eq!(
            nt_card_status(0.0, 9.0, 9.0),
            NtCardStatus::Crit,
            "病态配置一律 Crit"
        );
    }

    #[test]
    fn test_card_line_or_nothing() {
        let l = nt_card_line("uptime", 99.95, NtCardStatus::Ok).expect("具名卡片必须成行");
        assert!(l.contains("uptime") && l.contains("ok"));
        assert!(nt_card_line("  ", 1.0, NtCardStatus::Ok).is_none());
    }
}
