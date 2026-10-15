//! NT-ENFORCE-MODE —  enforcement 姿态状态机（TORCH `.enforce-off` 熔炼重构，2026-10-15）。
//!
//! 原物是 fail-open 降级开关（与 NTS-E04 相斥，永不取）；取其技术逻辑
//! （"执行姿态可分级、有记录、可过期"）重构为 fail-closed 形态：
//! **没有 Off 档** —— 降级只能到 Advisory（告警放行），且必须带理由 + TTL，
//! 过期自动回弹 Enforced（dead-man 开关）。纯函数 + 审计条目。无 unwrap / expect / panic。

/// 执行姿态（注意：无 Off 档，这是与原物的本质区别）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NtEnforcePosture {
    Enforced,
    Advisory { reason: String, expires_rev: u64 },
}

/// 降级申请：理由空 ⇒ `Err`；TTL 为 0 ⇒ `Err`（无理由、无期限的降级不存在）。
/// 已是 Advisory ⇒ `Err`（不叠降级，先回弹再申请）。
pub fn nt_downgrade(
    current: &NtEnforcePosture,
    reason: &str,
    ttl_revs: u64,
    now_rev: u64,
) -> Result<NtEnforcePosture, String> {
    if *current != NtEnforcePosture::Enforced {
        return Err("已处降级态：先回弹再申请".into());
    }
    if reason.trim().is_empty() {
        return Err("降级必须具名理由".into());
    }
    if ttl_revs == 0 {
        return Err("降级必须带 TTL（0 = 无限期，不允许）".into());
    }
    Ok(NtEnforcePosture::Advisory {
        reason: reason.to_string(),
        expires_rev: now_rev.saturating_add(ttl_revs),
    })
}

/// 生效姿态：Advisory 过期（含恰好到期）⇒ 按 Enforced 执行（调用方以此为准）。
pub fn nt_effective_enforced(posture: &NtEnforcePosture, now_rev: u64) -> bool {
    match posture {
        NtEnforcePosture::Enforced => true,
        NtEnforcePosture::Advisory { expires_rev, .. } => now_rev >= *expires_rev,
    }
}

/// 审计条目（谁、何时、从哪档到哪档、理由；纯数据，落盘是调用方的事）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtPostureAudit {
    pub rev: u64,
    pub from: String,
    pub to: String,
    pub reason: String,
}

pub fn nt_audit_entry(
    rev: u64,
    from: &NtEnforcePosture,
    to: &NtEnforcePosture,
    reason: &str,
) -> NtPostureAudit {
    fn nt_tag(p: &NtEnforcePosture) -> String {
        match p {
            NtEnforcePosture::Enforced => "enforced".into(),
            NtEnforcePosture::Advisory { .. } => "advisory".into(),
        }
    }
    NtPostureAudit {
        rev,
        from: nt_tag(from),
        to: nt_tag(to),
        reason: reason.to_string(),
    }
}

/// 热插拔标记：执行姿态。
pub struct NtEnforceModePlugin;

impl super::nt_plugin::CrystalPlugin for NtEnforceModePlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_enforce_mode"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "reasoning"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["posture_downgrade", "posture_effective"]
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
    fn test_downgrade_requires_reason_and_ttl() {
        let cur = NtEnforcePosture::Enforced;
        assert!(nt_downgrade(&cur, "", 5, 0).is_err());
        assert!(nt_downgrade(&cur, "debug", 0, 0).is_err());
        let adv = nt_downgrade(&cur, "debug", 5, 10).expect("具名+TTL 必须成功");
        assert!(!nt_effective_enforced(&adv, 12));
        assert!(nt_effective_enforced(&adv, 15), "到期自动回弹");
        assert!(nt_downgrade(&adv, "again", 5, 12).is_err(), "不叠降级");
    }

    #[test]
    fn test_enforced_always_effective() {
        assert!(nt_effective_enforced(&NtEnforcePosture::Enforced, 999));
    }

    #[test]
    fn test_audit_entry_names_sides() {
        let adv = nt_downgrade(&NtEnforcePosture::Enforced, "r", 3, 0).expect("ok");
        let a = nt_audit_entry(1, &NtEnforcePosture::Enforced, &adv, "r");
        assert_eq!(a.from, "enforced");
        assert_eq!(a.to, "advisory");
    }
}
