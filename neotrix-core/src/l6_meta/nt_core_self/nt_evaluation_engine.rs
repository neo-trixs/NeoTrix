//! # 统一评估引擎 (Unified Evaluation Engine)
//!
//! 对每条 `UnifiedEvolutionProposal` 进行多维度评分，产生最终优先级得分。
//! 评估维度：
//! - Impact (影响): 解决多大问题，影响多少用户/模块
//! - Cost (成本): 实现复杂度、时间、人力 (越低越好)
//! - Risk (风险): 实施可能引入的问题 (越低越好)
//! - Dependency (依赖): 阻塞其他建议的程度 (越低越好)
//! - Urgency (紧迫性): 延迟处理的损失
//!
//! 权重可配置，支持不同环境（开发/生产/关键基础设施）的不同策略。

use crate::l6_meta::nt_core_self::nt_unified_evolution::*;
use serde::{Deserialize, Serialize};

/// 评估引擎配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationEngineConfig {
    /// 权重配置
    pub weights: ScoreWeights,
    /// 自动执行阈值：得分 >= 此值且 automation_level >= auto_execute_automation_min 可自动执行
    pub auto_execute_score_threshold: f64,
    /// 自动执行最小自动化程度
    pub auto_execute_automation_min: f64,
    /// 拒绝阈值：得分 <= 此值直接拒绝
    pub auto_reject_score_threshold: f64,
    /// 人工审批阈值：介于 auto_reject 和 auto_execute 之间需要人工审批
    pub manual_review_min: f64,
    pub manual_review_max: f64,
}

impl Default for EvaluationEngineConfig {
    fn default() -> Self {
        Self {
            weights: ScoreWeights::default(),
            auto_execute_score_threshold: 0.75,
            auto_execute_automation_min: 0.8,
            auto_reject_score_threshold: 0.3,
            manual_review_min: 0.3,
            manual_review_max: 0.75,
        }
    }
}

/// 评估结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationResult {
    pub proposal_id: ProposalId,
    pub final_score: f64,
    pub score_breakdown: ScoreBreakdown,
    pub weights_used: ScoreWeights,
    /// 评估建议动作
    pub action: EvaluationAction,
    /// 动作理由
    pub action_reason: String,
    /// 评估时间戳
    pub evaluated_at: i64,
}

/// 评估动作
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvaluationAction {
    /// 自动执行 (高分 + 高自动化)
    AutoExecute,
    /// 人工审批 (中等分)
    ManualReview,
    /// 自动拒绝 (低分)
    AutoReject,
    /// 需要更多信息 (评分不完整或证据不足)
    NeedsMoreInfo,
}

/// 统一评估引擎
pub struct EvaluationEngine {
    config: EvaluationEngineConfig,
}

impl Default for EvaluationEngine {
    fn default() -> Self {
        Self {
            config: EvaluationEngineConfig::default(),
        }
    }
}

impl EvaluationEngine {
    pub fn new(config: EvaluationEngineConfig) -> Self {
        Self { config }
    }

    /// 评估单个提案
    pub fn evaluate(&self, proposal: &UnifiedEvolutionProposal) -> EvaluationResult {
        let final_score = compute_score(&proposal.score_breakdown, &self.config.weights);
        let action = self.determine_action(final_score, proposal);
        let action_reason = self.action_reason(&action, final_score, proposal);

        EvaluationResult {
            proposal_id: proposal.id.clone(),
            final_score,
            score_breakdown: proposal.score_breakdown.clone(),
            weights_used: self.config.weights.clone(),
            action,
            action_reason,
            evaluated_at: now_ts(),
        }
    }

    /// 评估多个提案并返回排序结果
    pub fn evaluate_batch(
        &self,
        proposals: &[UnifiedEvolutionProposal],
    ) -> Vec<EvaluationResult> {
        let mut results: Vec<EvaluationResult> = proposals
            .iter()
            .map(|p| self.evaluate(p))
            .collect();
        // 按最终得分降序排序
        results.sort_by(|a, b| b.final_score.partial_cmp(&a.final_score).unwrap_or(std::cmp::Ordering::Equal));
        results
    }

    /// 确定动作
    fn determine_action(&self, score: f64, proposal: &UnifiedEvolutionProposal) -> EvaluationAction {
        if score <= self.config.auto_reject_score_threshold {
            return EvaluationAction::AutoReject;
        }
        if score >= self.config.auto_execute_score_threshold
            && ScoreBreakdown::automation_level_from_proposal(proposal)
                >= self.config.auto_execute_automation_min
        {
            return EvaluationAction::AutoExecute;
        }
        if score >= self.config.manual_review_min && score < self.config.auto_execute_score_threshold {
            return EvaluationAction::ManualReview;
        }
        EvaluationAction::NeedsMoreInfo
    }

    /// 动作理由
    fn action_reason(&self, action: &EvaluationAction, score: f64, proposal: &UnifiedEvolutionProposal) -> String {
        match action {
            EvaluationAction::AutoExecute => format!(
                "高分 ({:.2}) 且自动化程度高 ({:.2})，可自动执行",
                score, proposal.score_breakdown.automation_level
            ),
            EvaluationAction::ManualReview => format!(
                "中等分 ({:.2})，需要人工审批",
                score
            ),
            EvaluationAction::AutoReject => format!(
                "低分 ({:.2})，自动拒绝",
                score
            ),
            EvaluationAction::NeedsMoreInfo => format!(
                "分数 ({:.2}) 处于模糊地带，需要更多信息",
                score
            ),
        }
    }
}

/// 扩展 ScoreBreakdown 以获取 automation_level（这里通过 proposal 获取，实际应在 proposal 中存储）
impl ScoreBreakdown {
    /// 从 proposal 的元数据中推断 automation_level（简化版：基于 proposal_type）
    pub fn automation_level_from_proposal(proposal: &UnifiedEvolutionProposal) -> f64 {
        match proposal.proposal_type {
            ProposalType::BugFix => 0.7,
            ProposalType::Documentation => 0.8,
            ProposalType::TestCoverage => 0.6,
            ProposalType::Security => 0.3, // 安全修复需要人工审核
            ProposalType::Architecture => 0.2, // 架构调整需要人工
            ProposalType::NewFeature => 0.4,
            ProposalType::Refactor => 0.5,
            ProposalType::Dependency => 0.6,
            ProposalType::Performance => 0.5,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evaluate_high_score() {
        let engine = EvaluationEngine::default();
        let proposal = UnifiedEvolutionProposal {
            id: "test-1".into(),
            source: ProposalSource::KbDefect,
            source_id: "test-1".into(),
            proposal_type: ProposalType::BugFix,
            title: "测试".into(),
            description: "".into(),
            affected_modules: vec![],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: ProposalStatus::New,
            score: 0.0,
            score_breakdown: ScoreBreakdown {
                impact: 0.9,
                cost: 0.2,
                risk: 0.1,
                dependency: 0.0,
                urgency: 0.9,
            },
            evidence: serde_json::json!({}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        };
        let result = engine.evaluate(&proposal);
        assert!(result.final_score > 0.7);
        assert_eq!(result.action, EvaluationAction::AutoExecute);
    }

    #[test]
    fn test_evaluate_low_score() {
        let engine = EvaluationEngine::default();
        let proposal = UnifiedEvolutionProposal {
            id: "test-2".into(),
            source: ProposalSource::KbDefect,
            source_id: "test-2".into(),
            proposal_type: ProposalType::Documentation,
            title: "低分".into(),
            description: "".into(),
            affected_modules: vec![],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: ProposalStatus::New,
            score: 0.0,
            score_breakdown: ScoreBreakdown {
                impact: 0.2,
                cost: 0.8,
                risk: 0.3,
                dependency: 0.1,
                urgency: 0.2,
            },
            evidence: serde_json::json!({}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        };
        let result = engine.evaluate(&proposal);
        assert!(result.final_score < 0.5);
        assert_eq!(result.action, EvaluationAction::AutoReject);
    }

    #[test]
    fn test_evaluate_batch_sorted() {
        let engine = EvaluationEngine::default();
        let p1 = UnifiedEvolutionProposal {
            id: "p1".into(),
            source: ProposalSource::KbDefect,
            source_id: "p1".into(),
            proposal_type: ProposalType::BugFix,
            title: "低分".into(),
            description: "".into(),
            affected_modules: vec![],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: ProposalStatus::New,
            score: 0.0,
            score_breakdown: ScoreBreakdown {
                impact: 0.3,
                cost: 0.5,
                risk: 0.2,
                dependency: 0.1,
                urgency: 0.2,
            },
            evidence: serde_json::json!({}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        };
        let p2 = UnifiedEvolutionProposal {
            id: "p2".into(),
            source: ProposalSource::KbDefect,
            source_id: "p2".into(),
            proposal_type: ProposalType::BugFix,
            title: "高分".into(),
            description: "".into(),
            affected_modules: vec![],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: ProposalStatus::New,
            score: 0.0,
            score_breakdown: ScoreBreakdown {
                impact: 0.9,
                cost: 0.2,
                risk: 0.1,
                dependency: 0.0,
                urgency: 0.9,
            },
            evidence: serde_json::json!({}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        };
        let results = engine.evaluate_batch(&[p1, p2]);
        assert_eq!(results.len(), 2);
        assert!(results[0].final_score >= results[1].final_score);
    }
}