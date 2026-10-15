//! NT-PLAYBOOK — 阶段清单状态机（攻击 playbook 内容熔炼重构，2026-10-15）。
//!
//! 原物是进攻载荷（永不取）；取其技术逻辑（"分阶段 + 每阶段 checklist + 覆盖率"）
//! 重构为内容无关的阶段图：阶段名由调用方供给，本模块不解释、不内置任何
//! 攻击语义。纯函数。无 unwrap / expect / panic。

/// 阶段状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtPhaseStatus {
    Pending,
    Done,
    Blocked,
}

/// 单阶段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtPhase {
    pub name: String,
    pub status: NtPhaseStatus,
    pub note: String,
}

impl NtPhase {
    pub fn new(name: &str) -> Option<Self> {
        if name.trim().is_empty() {
            return None;
        }
        Some(Self {
            name: name.to_string(),
            status: NtPhaseStatus::Pending,
            note: String::new(),
        })
    }
}

/// 推进首个 Pending → Done；无 Pending ⇒ `false`。
pub fn nt_advance(phases: &mut [NtPhase]) -> bool {
    match phases
        .iter_mut()
        .find(|p| p.status == NtPhaseStatus::Pending)
    {
        Some(p) => {
            p.status = NtPhaseStatus::Done;
            true
        }
        None => false,
    }
}

/// 阻断某阶段（具名原因；未知阶段名 ⇒ `false`）。
pub fn nt_block(phases: &mut [NtPhase], name: &str, reason: &str) -> bool {
    match phases.iter_mut().find(|p| p.name == name) {
        Some(p) => {
            p.status = NtPhaseStatus::Blocked;
            p.note = reason.to_string();
            true
        }
        None => false,
    }
}

/// 覆盖率 `[0,1]`；空表 ⇒ 0.0。
pub fn nt_coverage(phases: &[NtPhase]) -> f64 {
    if phases.is_empty() {
        return 0.0;
    }
    let done = phases
        .iter()
        .filter(|p| p.status == NtPhaseStatus::Done)
        .count();
    done as f64 / phases.len() as f64
}

/// 热插拔标记：阶段清单。
pub struct NtPlaybookPlugin;

impl super::nt_plugin::CrystalPlugin for NtPlaybookPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_playbook"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "reasoning"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["phase_advance", "phase_coverage"]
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
    fn test_advance_block_coverage() {
        let mut ps = vec![
            NtPhase::new("recon").expect("具名阶段必须建成"),
            NtPhase::new("verify").expect("具名阶段必须建成"),
        ];
        assert!(nt_advance(&mut ps));
        assert!((nt_coverage(&ps) - 0.5).abs() < 1e-9);
        assert!(nt_block(&mut ps, "verify", "no-target"));
        assert!(!nt_advance(&mut ps), "仅剩 Blocked 即无可推进");
        assert!(!nt_block(&mut ps, "ghost", "x"));
        assert!(NtPhase::new("  ").is_none());
        assert_eq!(nt_coverage(&[]), 0.0);
    }
}
