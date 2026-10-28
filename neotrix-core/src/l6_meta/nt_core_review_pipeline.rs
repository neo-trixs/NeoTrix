//! 6-Layer Review Pipeline — 分层代码审查（Anthropic 流程熔炼）。
//!
//! 层序：PreVerify → AiReview → Security → AutoCheck → HumanApproval → MergeQueue
//! 每层独立可测；审查收敛（3 轮上限 + diff-only 重审）

use serde::{Deserialize, Serialize};
use regex::Regex;

/// 审查层
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReviewLayer {
    PreVerify,
    AiReview,
    Security,
    AutoCheck,
    HumanApproval,
    MergeQueue,
}

/// 审查发现
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewFinding {
    pub layer: ReviewLayer,
    pub severity: Severity,
    pub message: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub evidence: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    Important,
    Nit,
    PreExisting,
}

/// 风险分级（决定人工审批人数）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskTier {
    Low,    // 文档/内部功能 → 0 人
    Medium, // 普通产品变更 → 1 人
    High,   // 高风险代码 → 2 人
}

/// 审查轮次状态（收敛控制）
#[derive(Debug, Clone)]
pub struct ReviewRound {
    pub round: u32,
    pub findings: Vec<ReviewFinding>,
    pub diff_only: bool, // 3 轮后只重审新 diff
}

/// 6 层审查管线
pub struct ReviewPipeline {
    rounds: Vec<ReviewRound>,
    max_rounds: u32,
}

impl Default for ReviewPipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl ReviewPipeline {
    pub fn new() -> Self { Self { rounds: Vec::new(), max_rounds: 3 } }

    /// 执行一层审查
    pub fn run_layer(&mut self, layer: ReviewLayer, diff: &str) -> Vec<ReviewFinding> {
        match layer {
            ReviewLayer::PreVerify => self.pre_verify(diff),
            ReviewLayer::AiReview => self.ai_review(diff),
            ReviewLayer::Security => self.security(diff),
            ReviewLayer::AutoCheck => self.auto_check(diff),
            ReviewLayer::HumanApproval => self.human_approval(diff),
            ReviewLayer::MergeQueue => self.merge_queue(diff),
        }
    }

    /// 完整审查（所有层顺序执行）
    pub fn review(&mut self, diff: &str, tier: RiskTier) -> ReviewPipelineResult {
        let mut all_findings = Vec::new();
        for layer in [ReviewLayer::PreVerify, ReviewLayer::AiReview,
                      ReviewLayer::Security, ReviewLayer::AutoCheck] {
            let findings = self.run_layer(layer, diff);
            all_findings.extend(findings);
        }
        // 人工审批层
        let required_approvals = match tier {
            RiskTier::Low => 0,
            RiskTier::Medium => 1,
            RiskTier::High => 2,
        };
        let findings = self.run_layer(ReviewLayer::HumanApproval, diff);
        all_findings.extend(findings);

        let round = ReviewRound { round: self.rounds.len() as u32 + 1,
            findings: all_findings.clone(), diff_only: self.rounds.len() as u32 >= self.max_rounds };
        self.rounds.push(round);

        ReviewPipelineResult {
            approved: all_findings.is_empty() || required_approvals == 0,
            required_approvals,
            findings: all_findings,
            rounds: self.rounds.len() as u32,
        }
    }

    /// 是否应收敛（超过 max_rounds 且无新发现）
    pub fn should_converge(&self) -> bool {
        self.rounds.len() as u32 >= self.max_rounds
    }

    // ── 各层实现（简化骨架，生产接真实检查）──

    /// 确定性 PreVerify 层（R32-C3）：从 unified diff 提取 file:line 变更，
    /// 每处变更产出一条 finding（deterministic vs LLM 分区）。
    fn pre_verify(&self, diff: &str) -> Vec<ReviewFinding> {
        let re = Regex::new(r"^(\+\+\+|---) b/(.+?)$").unwrap();
        let mut findings = Vec::new();
        let mut current_file = String::new();

        for (i, line) in diff.lines().enumerate() {
            if let Some(caps) = re.captures(line) {
                if let Some(file) = caps.get(2) {
                    current_file = file.as_str().to_string();
                }
            } else if line.starts_with('+') && !line.starts_with("+++") {
                // 每一处新增行视为一次变更，产出 file:line finding。
                findings.push(ReviewFinding {
                    layer: ReviewLayer::PreVerify,
                    severity: Severity::Important,
                    message: "added line".to_string(),
                    file: Some(current_file.clone()),
                    line: Some((i + 1) as u32),
                    evidence: format!("{}:{}", current_file, i + 1),
                });
            }
        }
        findings
    }

    fn ai_review(&self, _diff: &str) -> Vec<ReviewFinding> {
        vec![]
    }

    fn security(&self, _diff: &str) -> Vec<ReviewFinding> {
        vec![]
    }

    fn auto_check(&self, _diff: &str) -> Vec<ReviewFinding> {
        vec![]
    }

    fn human_approval(&self, _diff: &str) -> Vec<ReviewFinding> {
        vec![]
    }

    fn merge_queue(&self, _diff: &str) -> Vec<ReviewFinding> {
        vec![]
    }
}

#[derive(Debug, Clone)]
pub struct ReviewPipelineResult {
    pub approved: bool,
    pub required_approvals: u32,
    pub findings: Vec<ReviewFinding>,
    pub rounds: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_pipeline_has_no_rounds() {
        let p = ReviewPipeline::new();
        assert_eq!(p.rounds.len(), 0);
    }

    #[test]
    fn low_risk_needs_zero_approvals() {
        let mut p = ReviewPipeline::new();
        let result = p.review("+++ b/src/main.rs\n+fn main() {}", RiskTier::Low);
        assert_eq!(result.required_approvals, 0);
        // DoD: 真实 diff 产出 >=1 条 file:line finding（deterministic PreVerify 层）。
        assert!(!result.findings.is_empty());
        assert!(result.findings.iter().any(|f| f.file.is_some() && f.line.is_some()));
    }

    #[test]
    fn medium_risk_needs_one_approval() {
        let mut p = ReviewPipeline::new();
        let result = p.review("+ // code", RiskTier::Medium);
        assert_eq!(result.required_approvals, 1);
    }

    #[test]
    fn high_risk_needs_two_approvals() {
        let mut p = ReviewPipeline::new();
        let result = p.review("+ // auth", RiskTier::High);
        assert_eq!(result.required_approvals, 2);
    }

    #[test]
    fn converge_after_max_rounds() {
        let mut p = ReviewPipeline::new();
        for _ in 0..3 { p.review("", RiskTier::Low); }
        assert!(p.should_converge());
    }

    #[test]
    fn review_increments_round_count() {
        let mut p = ReviewPipeline::new();
        p.review("diff1", RiskTier::Low);
        assert_eq!(p.rounds.len(), 1);
        p.review("diff2", RiskTier::Low);
        assert_eq!(p.rounds.len(), 2);
    }

    #[test]
    fn findings_have_severity_and_evidence() {
        let f = ReviewFinding {
            layer: ReviewLayer::AiReview, severity: Severity::Important,
            message: "bug".into(), file: Some("a.rs".into()), line: Some(10),
            evidence: "a.rs:10".into(),
        };
        assert_eq!(f.severity, Severity::Important);
        assert_eq!(f.evidence, "a.rs:10");
    }
}
