//! NT-SESSION-RECEIPT — 本地转录影响回执（claude-plugins `receipts` 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯字符串构建：文件/行数/提交输入 → Markdown 回执。
//! 方法论红线（receipts 的"不过度认领"）：只报输入里有的数，
//! 不估美元、不估节省工时 —— 本模块连这类参数都没有。无 unwrap / expect / panic。

/// 回执输入（调用方从本地 git/转录统计，数字必须实测）。
#[derive(Debug, Clone, Default)]
pub struct NtReceiptInput {
    pub project: String,
    pub files_changed: u64,
    pub lines_added: u64,
    pub lines_removed: u64,
    pub commits: u64,
}

/// 构建 Markdown 回执；project 为空 ⇒ `None`（无归属不认领）。
pub fn nt_receipt_build(input: &NtReceiptInput) -> Option<String> {
    if input.project.trim().is_empty() {
        return None;
    }
    Some(format!(
        "## Receipt: {project}\n\n- files changed: {files}\n- lines: +{added} / -{removed}\n- commits: {commits}\n",
        project = input.project.trim(),
        files = input.files_changed,
        added = input.lines_added,
        removed = input.lines_removed,
        commits = input.commits,
    ))
}

/// 热插拔标记：会话回执。
pub struct NtSessionReceiptPlugin;

impl super::nt_plugin::CrystalPlugin for NtSessionReceiptPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_session_receipt"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "observability"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["receipt_build"]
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
    fn test_receipt_reports_only_inputs() {
        let r = nt_receipt_build(&NtReceiptInput {
            project: "demo".into(),
            files_changed: 3,
            lines_added: 120,
            lines_removed: 40,
            commits: 2,
        })
        .expect("具名项目必须出回执");
        assert!(r.contains("demo"));
        assert!(r.contains("files changed: 3"));
        assert!(r.contains("+120 / -40"));
        assert!(!r.contains('$'), "禁美元估算");
    }

    #[test]
    fn test_empty_project_claims_nothing() {
        assert!(nt_receipt_build(&NtReceiptInput::default()).is_none());
    }
}
