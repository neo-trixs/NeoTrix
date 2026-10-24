//! `nt_review_simplify` — 三路代码审查（复用 / 质量 / 效率），默认只审不改。
//!
//! # 吸收边界
//!
//! 机制来自 claude-code `src/skills/bundled/simplify.ts`：三个独立审查员看
//! **同一份完整 diff**，分别从「已有实现复用」「代码质量」「效率」找问题，
//! 聚合后逐条处理；误报允许显式跳过。本仓不复制上游源码，且把上游「直接修」
//! 收窄为默认 report-only：CLI 静默改文件是比漏报更危险的失败模式。
//!
//! # 输出协议
//!
//! 每个 reviewer 被要求输出 JSON 数组；每项必须带：
//! `file`、`line`、`kind`、`severity`、`evidence`、`suggestion`。
//! 解析器容忍 markdown code fence，但拒绝无 `evidence` 的条目（空口建议
//! 不是发现）。聚合按 `(file,line,kind)` 去重，按严重度排序。

use serde::{Deserialize, Serialize};

use crate::nt_error::NtBotError;

/// 审查维度。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewKind {
    Reuse,
    Quality,
    Efficiency,
}

impl ReviewKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Reuse => "reuse",
            Self::Quality => "quality",
            Self::Efficiency => "efficiency",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Reuse => "复用",
            Self::Quality => "质量",
            Self::Efficiency => "效率",
        }
    }
}

/// 严重度（排序：Critical > High > Medium > Low）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }
}

/// 一条审查发现。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub file: String,
    pub line: u32,
    pub kind: ReviewKind,
    pub severity: Severity,
    /// diff 中的原文证据（必须非空；没有证据的建议不是发现）。
    pub evidence: String,
    pub suggestion: String,
}

/// 三路审查的聚合结果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReviewReport {
    pub findings: Vec<Finding>,
    /// 被解析器拒绝的条目数（无证据/字段缺失）。
    pub rejected: usize,
    /// reviewer 的整段输出无法解析为 JSON 数组。
    ///
    /// 必须与「合法输出 `[]`」和「逐条拒绝」分开：三者都可能得到
    /// `findings.is_empty()`，但只有后两者是真实审查结果。把解析失败
    /// 渲染成 clean 是假绿。
    pub parse_failed: bool,
}

/// 生成三份 reviewer prompt。`diff` 必须非空；空 diff 明确报错。
pub fn build_prompts(
    diff: &str,
    focus: Option<&str>,
) -> Result<Vec<(ReviewKind, String)>, NtBotError> {
    let diff = diff.trim();
    if diff.is_empty() {
        return Err(NtBotError::Invalid(
            "simplify: diff is empty; nothing to review".to_owned(),
        ));
    }
    let focus_block = focus
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("\n\n额外关注：{s}"))
        .unwrap_or_default();
    let common = format!(
        "你是一名严格的代码审查员。下面是完整 diff。\n\
         只报告 diff 中**真实存在**的问题；每条必须引用 diff 原文作为 evidence，\
         没有 evidence 的条目一律不要输出。\n\
         输出严格为 JSON 数组，不要 markdown、不要解释。每项字段：\
         file(string)、line(integer)、kind(\"reuse\"|\"quality\"|\"efficiency\")、\
         severity(\"low\"|\"medium\"|\"high\"|\"critical\")、\
         evidence(string，逐字摘录 diff 行)、suggestion(string)。\n\
         没有发现就输出 []。不要修改任何文件。\n{focus_block}\n\n\
         ==== DIFF START ====\n{diff}\n==== DIFF END ===="
    );
    Ok(vec![
        (
            ReviewKind::Reuse,
            format!(
                "{common}\n\n审查维度：复用。找新代码是否重复了仓内已有工具/函数，\
                 或手写逻辑本可用标准库/既有 helper；给出现有实现的路径或名称。"
            ),
        ),
        (
            ReviewKind::Quality,
            format!(
                "{common}\n\n审查维度：质量。找冗余状态、参数蔓延、轻微变体复制、\
                 抽象泄漏、stringly-typed、无价值注释、无意义嵌套。"
            ),
        ),
        (
            ReviewKind::Efficiency,
            format!(
                "{common}\n\n审查维度：效率。找重复计算/重复 IO、N+1、\
                 本可并行却串行、热路径阻塞、无界增长、缺少清理、过度读取。"
            ),
        ),
    ])
}

/// 解析一个 reviewer 的 JSON 输出。容忍 ```json fence；拒绝无 evidence。
pub fn parse_findings(raw: &str) -> ReviewReport {
    let text = strip_code_fence(raw);
    let Ok(values) = serde_json::from_str::<Vec<serde_json::Value>>(text) else {
        return ReviewReport {
            findings: Vec::new(),
            rejected: 1,
            parse_failed: true,
        };
    };
    let mut report = ReviewReport::default();
    for value in values {
        match serde_json::from_value::<Finding>(value) {
            Ok(finding) if !finding.evidence.trim().is_empty() => {
                if finding.file.trim().is_empty()
                    || finding.suggestion.trim().is_empty()
                    || finding.line == 0
                {
                    report.rejected += 1;
                } else {
                    report.findings.push(finding);
                }
            }
            Ok(_) => report.rejected += 1,
            Err(_) => report.rejected += 1,
        }
    }
    report
}

fn strip_code_fence(raw: &str) -> &str {
    let trimmed = raw.trim();
    if !trimmed.starts_with("```") {
        return trimmed;
    }
    let after_first_line = trimmed.find('\n').map(|i| &trimmed[i + 1..]).unwrap_or("");
    after_first_line
        .strip_suffix("```")
        .unwrap_or(after_first_line)
        .trim()
}

/// 聚合三路结果：按 `(file,line,kind)` 去重，严重度降序、文件/行升序稳定排序。
pub fn aggregate(reports: impl IntoIterator<Item = ReviewReport>) -> ReviewReport {
    let mut out = ReviewReport::default();
    for report in reports {
        out.rejected = out.rejected.saturating_add(report.rejected);
        out.parse_failed |= report.parse_failed;
        for finding in report.findings {
            let duplicate = out.findings.iter().any(|existing| {
                existing.file == finding.file
                    && existing.line == finding.line
                    && existing.kind == finding.kind
            });
            if !duplicate {
                out.findings.push(finding);
            }
        }
    }
    out.findings.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.kind.as_str().cmp(b.kind.as_str()))
    });
    out
}

/// 渲染人读报告。无发现时显式写 clean，不靠空输出表达。
pub fn render_report(report: &ReviewReport) -> String {
    render_report_with_scope(report, None)
}

/// 渲染报告，并把「本报告覆盖了多少路 reviewer」写进正文。
///
/// `None` = 三路完整；`Some(covered)` = 只覆盖 `covered` 路。后者绝不显示
/// 「未发现可证实的问题」这种全量 clean 断言，因为没跑成的 reviewer 没有
/// 提供任何证据。
pub fn render_report_with_scope(report: &ReviewReport, covered: Option<usize>) -> String {
    let scope_suffix = covered
        .filter(|n| *n < 3)
        .map(|n| format!("；仅覆盖 {n}/3 路 reviewer，其余路无结论"))
        .unwrap_or_default();
    if report.findings.is_empty() && !report.parse_failed {
        return format!(
            "simplify: {}（rejected={}）{scope_suffix}。",
            if covered.is_some_and(|n| n < 3) {
                "已覆盖的 reviewer 未发现可证实的问题"
            } else {
                "未发现可证实的问题"
            },
            report.rejected,
        );
    }
    let mut out = if report.parse_failed {
        format!(
            "simplify: 审查结果不完整（至少一路 reviewer 未返回合法 JSON 数组；\
             rejected={}）{scope_suffix}；这不是 clean，请重跑或检查引擎输出。",
            report.rejected,
        )
    } else {
        format!(
            "simplify: {} 条发现（rejected={}）{scope_suffix}：",
            report.findings.len(),
            report.rejected,
        )
    };
    for (i, finding) in report.findings.iter().enumerate() {
        out.push_str(&format!(
            "\n{}. [{}][{}] {}:{} — {}\n   evidence: {}\n   suggestion: {}",
            i + 1,
            finding.severity.as_str(),
            finding.kind.as_str(),
            finding.file,
            finding.line,
            finding.kind.label_zh(),
            finding.evidence,
            finding.suggestion
        ));
    }
    out
}

/// 修复轮 prompt（仅 `--apply` 使用）。要求逐条回应并禁止扩大范围。
pub fn apply_prompt(report: &ReviewReport, diff: &str) -> String {
    format!(
        "你是修复执行者。下面是审查发现与原始 diff。\n\
         逐条处理 finding：能修则修；误报或收益不足则在最终报告中明确写 \
         `skip <序号>: <原因>`，不要争辩。\n\
         只改与 finding 直接相关的代码；不要顺手重构无关区域；不要修改测试\
         来掩盖失败。完成后运行相关测试并报告真实结果。\n\n\
         ==== FINDINGS ====\n{}\n==== FINDINGS END ====\n\n\
         ==== DIFF START ====\n{}\n==== DIFF END ====",
        render_report(report),
        diff.trim()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(kind: ReviewKind, severity: Severity, evidence: &str) -> Finding {
        Finding {
            file: "src/lib.rs".to_owned(),
            line: 10,
            kind,
            severity,
            evidence: evidence.to_owned(),
            suggestion: "use existing helper".to_owned(),
        }
    }

    #[test]
    fn empty_diff_is_refused() {
        let err = build_prompts("  ", None).expect_err("empty diff");
        assert!(err.to_string().contains("empty"));
    }

    #[test]
    fn three_reviewers_share_full_diff_and_have_distinct_kinds() {
        let prompts =
            build_prompts("diff --git a/x b/x\n+let x = 1;", Some("focus")).expect("prompts");
        assert_eq!(prompts.len(), 3);
        assert_eq!(prompts[0].0, ReviewKind::Reuse);
        assert_eq!(prompts[1].0, ReviewKind::Quality);
        assert_eq!(prompts[2].0, ReviewKind::Efficiency);
        for (_, prompt) in &prompts {
            assert!(prompt.contains("+let x = 1;"));
            assert!(prompt.contains("focus"));
        }
    }

    #[test]
    fn each_reviewer_has_true_positive_and_false_positive() {
        // 真阳性：有证据的复用问题。
        let true_reuse = parse_findings(
            r#"[{"file":"a.rs","line":3,"kind":"reuse","severity":"high","evidence":"+fn dup() {}","suggestion":"use helper"}]"#,
        );
        assert_eq!(true_reuse.findings.len(), 1);
        // 误报：无证据条目被拒。
        let false_positive = parse_findings(
            r#"[{"file":"a.rs","line":4,"kind":"quality","severity":"low","evidence":"","suggestion":"maybe bad"}]"#,
        );
        assert!(false_positive.findings.is_empty());
        assert_eq!(false_positive.rejected, 1);

        let true_quality = parse_findings(
            r#"[{"file":"a.rs","line":5,"kind":"quality","severity":"medium","evidence":"+let mut state = state;","suggestion":"remove redundant state"}]"#,
        );
        assert_eq!(true_quality.findings.len(), 1);
        let false_quality = parse_findings(
            r#"[{"file":"a.rs","line":6,"kind":"quality","severity":"low","evidence":"   ","suggestion":"maybe bad"}]"#,
        );
        assert!(false_quality.findings.is_empty());

        let true_efficiency = parse_findings(
            r#"[{"file":"a.rs","line":7,"kind":"efficiency","severity":"high","evidence":"+for x in xs { for y in xs {} }","suggestion":"avoid N+1"}]"#,
        );
        assert_eq!(true_efficiency.findings.len(), 1);
        let false_efficiency = parse_findings(
            r#"[{"file":"a.rs","line":8,"kind":"efficiency","severity":"low","evidence":"","suggestion":"maybe slow"}]"#,
        );
        assert!(false_efficiency.findings.is_empty());
    }

    #[test]
    fn code_fence_is_tolerated() {
        let report = parse_findings(
            "```json\n[{\"file\":\"a.rs\",\"line\":1,\"kind\":\"reuse\",\"severity\":\"low\",\"evidence\":\"+x\",\"suggestion\":\"y\"}]\n```",
        );
        assert_eq!(report.findings.len(), 1);
    }

    #[test]
    fn aggregate_dedups_and_sorts_by_severity() {
        let low = ReviewReport {
            findings: vec![finding(ReviewKind::Reuse, Severity::Low, "+low")],
            rejected: 0,
            parse_failed: false,
        };
        let high = ReviewReport {
            findings: vec![
                finding(ReviewKind::Quality, Severity::High, "+high"),
                finding(ReviewKind::Reuse, Severity::Low, "+low"),
            ],
            rejected: 2,
            parse_failed: false,
        };
        let out = aggregate([low, high]);
        assert_eq!(out.findings.len(), 2);
        assert_eq!(out.findings[0].severity, Severity::High);
        assert_eq!(out.rejected, 2);
    }

    #[test]
    fn render_clean_is_explicit() {
        let text = render_report(&ReviewReport::default());
        assert!(text.contains("未发现"));
    }

    #[test]
    fn partial_review_never_claims_full_clean() {
        let text = render_report_with_scope(&ReviewReport::default(), Some(1));
        assert!(text.contains("仅覆盖 1/3"));
        assert!(!text.contains("simplify: 未发现可证实的问题"));
    }

    #[test]
    fn invalid_json_is_not_rendered_as_clean() {
        let report = parse_findings("echo says: no findings");
        assert!(report.parse_failed);
        assert_eq!(report.rejected, 1);
        let text = render_report(&report);
        assert!(text.contains("不完整"));
        assert!(!text.contains("未发现可证实的问题"));
    }

    #[test]
    fn valid_empty_array_is_a_real_clean_result() {
        let report = parse_findings("[]");
        assert!(!report.parse_failed);
        assert!(report.findings.is_empty());
        assert_eq!(report.rejected, 0);
        assert!(render_report(&report).contains("未发现可证实的问题"));
    }

    #[test]
    fn aggregate_propagates_parse_failure() {
        let good = ReviewReport {
            findings: vec![finding(ReviewKind::Reuse, Severity::Low, "+x")],
            rejected: 0,
            parse_failed: false,
        };
        let bad = parse_findings("not json");
        let out = aggregate([good, bad]);
        assert!(out.parse_failed);
        assert_eq!(out.findings.len(), 1);
    }
}
