//! NT-SESSION-REPORT — 会话总结构建（session-report 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯字符串构建：goal/rounds/outcome/followups → Markdown 总结。
//! 与 `nt_session_receipt` 分工：receipt 报数字（impact），report 报结论（outcome）。
//! 无 unwrap / expect / panic.

/// 会话结局（ntcode 退出码同构：0 收敛 / 2 挂起 / 3 打满轮次）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtSessionOutcome {
    Converged,
    Suspended,
    OverRounds,
}

impl NtSessionOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            NtSessionOutcome::Converged => "converged",
            NtSessionOutcome::Suspended => "suspended",
            NtSessionOutcome::OverRounds => "over-rounds",
        }
    }
}

/// 会话总结输入。
#[derive(Debug, Clone, Default)]
pub struct NtSessionSummary {
    pub goal: String,
    pub rounds: u32,
    pub outcome: Option<NtSessionOutcome>,
    pub followups: Vec<String>,
}

/// 构建总结；goal 空或 outcome 缺失 ⇒ `None`（无目标/无结局不总结）。
pub fn nt_session_report_build(summary: &NtSessionSummary) -> Option<String> {
    if summary.goal.trim().is_empty() {
        return None;
    }
    let outcome = summary.outcome?;
    let mut out = format!(
        "## Session: {goal}\n\n- rounds: {rounds}\n- outcome: {outcome}\n",
        goal = summary.goal.trim(),
        rounds = summary.rounds,
        outcome = outcome.as_str(),
    );
    if !summary.followups.is_empty() {
        out.push_str("\n### Follow-ups\n");
        for f in &summary.followups {
            out.push_str(&format!("- {f}\n"));
        }
    }
    Some(out)
}

/// 热插拔标记：会话总结。
pub struct NtSessionReportPlugin;

impl super::nt_plugin::CrystalPlugin for NtSessionReportPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_session_report"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "observability"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["session_report_build"]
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
    fn test_report_builds_with_followups() {
        let r = nt_session_report_build(&NtSessionSummary {
            goal: "ship x".into(),
            rounds: 3,
            outcome: Some(NtSessionOutcome::Converged),
            followups: vec!["doc".into()],
        })
        .expect("完整总结必须建成");
        assert!(r.contains("outcome: converged"));
        assert!(r.contains("- doc"));
    }

    #[test]
    fn test_report_refuses_incomplete() {
        assert!(nt_session_report_build(&NtSessionSummary::default()).is_none());
        assert!(nt_session_report_build(&NtSessionSummary {
            goal: "g".into(),
            ..Default::default()
        })
        .is_none());
    }
}
