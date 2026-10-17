//! # 反馈闭环 (Evolution Feedback Loop)
//!
//! 执行结果 → 更新模型 → 调整权重 → 闭环
//!
//! 闭环流程：
//! 1. 执行完成后，记录执行结果（成功/失败、耗时、副作用）
//! 2. 基于结果更新建议的评估权重（成功的提议权重提高，失败的降低）
//! 3. 相关来源的信誉度调整（某类建议持续失败则降低该来源权重）
//! 4. 生成反馈报告，供下一轮评估参考

use crate::l6_meta::nt_core_self::nt_unified_evolution::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 执行结果记录（用于反馈）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionFeedback {
    pub proposal_id: ProposalId,
    pub source: ProposalSource,
    pub proposal_type: ProposalType,
    pub predicted_score: f64,      // 执行前的预测分数
    pub actual_success: bool,      // 实际是否成功
    pub actual_impact: f64,        // 实际影响（0-1，由事后评估给出）
    pub actual_cost: f64,          // 实际成本（0-1，实际耗时/预估耗时比）
    pub execution_minutes: f64,
    pub lessons_learned: Vec<String>, // 经验教训
    pub timestamp: i64,
}

/// 反馈闭环引擎
pub struct FeedbackLoop {
    /// 历史执行记录
    pub history: Vec<ExecutionFeedback>,
    /// 各来源的信誉度（0-1，初始 0.5）
    pub source_reputation: HashMap<ProposalSource, f64>,
    /// 各类型的成功率
    pub type_success_rate: HashMap<ProposalType, f64>,
    /// 权重调整因子（每次反馈后的微调幅度）
    pub adjustment_factor: f64,
}

impl Default for FeedbackLoop {
    fn default() -> Self {
        Self {
            history: Vec::new(),
            source_reputation: HashMap::from([
                (ProposalSource::KbDefect, 0.7),
                (ProposalSource::SessionAntipattern, 0.6),
                (ProposalSource::SkillCandidate, 0.5),
                (ProposalSource::UiPattern, 0.5),
                (ProposalSource::GovernanceAlert, 0.7),
                (ProposalSource::ExternalAbsorption, 0.4),
                (ProposalSource::CodeScan, 0.6),
                (ProposalSource::PerformanceProfile, 0.5),
                (ProposalSource::Manual, 0.8),
            ]),
            type_success_rate: HashMap::new(),
            adjustment_factor: 0.1,
        }
    }
}

impl FeedbackLoop {
    pub fn new() -> Self {
        Self::default()
    }

    /// 记录执行结果并更新闭环
    pub fn record_execution(
        &mut self,
        proposal_id: &ProposalId,
        source: ProposalSource,
        proposal_type: ProposalType,
        predicted_score: f64,
        result: &ExecutionResult,
    ) {
        let actual_success = matches!(result.status, ExecutionResultStatus::Success);
        let actual_impact = if result.verification_passed.unwrap_or(false) {
            0.8 // 验证通过，认为影响较大
        } else {
            0.2
        };
        let actual_cost = result.actual_minutes.unwrap_or(0.0) / 60.0; // 转换为小时，归一化
        let actual_cost = actual_cost.min(1.0);

        let feedback = ExecutionFeedback {
            proposal_id: proposal_id.clone(),
            source,
            proposal_type,
            predicted_score,
            actual_success,
            actual_impact,
            actual_cost,
            execution_minutes: result.actual_minutes.unwrap_or(0.0),
            lessons_learned: vec![],
            timestamp: now_ts(),
        };

        // 记录到历史
        self.history.push(feedback.clone());

        // 更新来源信誉度
        self.update_source_reputation(source, actual_success);

        // 更新类型成功率
        self.update_type_success_rate(proposal_type, actual_success);
    }

    /// 更新来源信誉度
    fn update_source_reputation(&mut self, source: ProposalSource, success: bool) {
        let current = self.source_reputation.get(&source).copied().unwrap_or(0.5);
        let adjustment = if success {
            self.adjustment_factor * (1.0 - current)
        } else {
            -self.adjustment_factor * current
        };
        let new_rep = (current + adjustment).clamp(0.0, 1.0);
        self.source_reputation.insert(source, new_rep);
    }

    /// 更新类型成功率
    fn update_type_success_rate(&mut self, ptype: ProposalType, success: bool) {
        let current = self.type_success_rate.get(&ptype).copied().unwrap_or(0.5);
        let adjustment = if success {
            self.adjustment_factor * (1.0 - current)
        } else {
            -self.adjustment_factor * current
        };
        let new_rate = (current + adjustment).clamp(0.0, 1.0);
        self.type_success_rate.insert(ptype, new_rate);
    }

    /// 根据反馈调整评分权重
    pub fn adjust_weights(&self, current_weights: &ScoreWeights) -> ScoreWeights {
        let mut new_weights = current_weights.clone();

        // 如果某类型持续失败，降低其权重
        for (ptype, rate) in &self.type_success_rate {
            if *rate < 0.3 {
                // 低成功率类型，降低相关权重
                match ptype {
                    ProposalType::BugFix => {
                        new_weights.impact_weight *= 0.95;
                    }
                    ProposalType::Performance => {
                        new_weights.risk_weight *= 1.05; // 性能风险更敏感
                    }
                    _ => {}
                }
            }
        }

        // 归一化权重
        let total = new_weights.impact_weight
            + new_weights.cost_weight
            + new_weights.risk_weight
            + new_weights.dependency_weight
            + new_weights.urgency_weight;
        if total > 0.0 {
            new_weights.impact_weight /= total;
            new_weights.cost_weight /= total;
            new_weights.risk_weight /= total;
            new_weights.dependency_weight /= total;
            new_weights.urgency_weight /= total;
        }

        new_weights
    }

    /// 获取反馈摘要
    pub fn feedback_summary(&self) -> FeedbackSummary {
        let total = self.history.len();
        if total == 0 {
            return FeedbackSummary {
                total_executions: 0,
                success_rate: 0.0,
                avg_impact: 0.0,
                avg_cost: 0.0,
                top_source: None,
                top_type: None,
            };
        }

        let success_count = self.history.iter().filter(|f| f.actual_success).count();
        let success_rate = success_count as f64 / total as f64;
        let avg_impact = self.history.iter().map(|f| f.actual_impact).sum::<f64>() / total as f64;
        let avg_cost = self.history.iter().map(|f| f.actual_cost).sum::<f64>() / total as f64;

        // 最成功的来源
        let top_source = self
            .source_reputation
            .iter()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(s, r)| (s.clone(), *r));

        // 最成功的类型
        let top_type = self
            .type_success_rate
            .iter()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(t, r)| (t.clone(), *r));

        FeedbackSummary {
            total_executions: total,
            success_rate,
            avg_impact,
            avg_cost,
            top_source,
            top_type,
        }
    }
}

/// 反馈摘要
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedbackSummary {
    pub total_executions: usize,
    pub success_rate: f64,
    pub avg_impact: f64,
    pub avg_cost: f64,
    pub top_source: Option<(ProposalSource, f64)>,
    pub top_type: Option<(ProposalType, f64)>,
}

/// 将执行结果应用到建议池
pub fn apply_execution_result(
    pool: &mut crate::l6_meta::nt_core_self::nt_unified_evolution::EvolutionProposalPool,
    feedback: &ExecutionFeedback,
) {
    if let Some(proposal) = pool.proposals.iter_mut().find(|p| p.id == feedback.proposal_id) {
        proposal.execution_result = Some(ExecutionResult {
            status: if feedback.actual_success {
                ExecutionResultStatus::Success
            } else {
                ExecutionResultStatus::Failed
            },
            started_at: feedback.timestamp,
            completed_at: Some(feedback.timestamp),
            actual_minutes: Some(feedback.execution_minutes),
            log_summary: format!("执行完成，成功：{}，影响：{:.2}", feedback.actual_success, feedback.actual_impact),
            verification_passed: Some(feedback.actual_success),
            verification_details: Some(format!("实际影响：{:.2}，成本：{:.2}", feedback.actual_impact, feedback.actual_cost)),
            error: if feedback.actual_success {
                None
            } else {
                Some("执行未通过验证".into())
            },
        });

        // 更新状态
        if feedback.actual_success {
            proposal.status = ProposalStatus::Completed;
        } else {
            proposal.status = ProposalStatus::Rejected;
        }
        proposal.updated_at = now_ts();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_feedback_loop_record() {
        let mut loop_ = FeedbackLoop::new();
        let result = ExecutionResult {
            status: ExecutionResultStatus::Success,
            started_at: now_ts(),
            completed_at: Some(now_ts()),
            actual_minutes: Some(30.0),
            log_summary: "执行成功".into(),
            verification_passed: Some(true),
            verification_details: Some("验证通过".into()),
            error: None,
        };

        loop_.record_execution(
            &"test-1".into(),
            ProposalSource::KbDefect,
            ProposalType::BugFix,
            0.8,
            &result,
        );

        assert_eq!(loop_.history.len(), 1);
        assert_eq!(loop_.history[0].actual_success, true);
        assert!(loop_.source_reputation.get(&ProposalSource::KbDefect).unwrap() > &0.5);
    }

    #[test]
    fn test_feedback_summary() {
        let mut loop_ = FeedbackLoop::new();

        // 添加一些成功和失败的记录
        for i in 0..10 {
            let result = ExecutionResult {
                status: if i < 7 {
                    ExecutionResultStatus::Success
                } else {
                    ExecutionResultStatus::Failed
                },
                started_at: now_ts(),
                completed_at: Some(now_ts()),
                actual_minutes: Some(10.0),
                log_summary: "test".into(),
                verification_passed: Some(i < 7),
                verification_details: Some("ok".into()),
                error: None,
            };
            loop_.record_execution(
                &format!("p{}", i).into(),
                ProposalSource::KbDefect,
                ProposalType::BugFix,
                0.5,
                &result,
            );
        }

        let summary = loop_.feedback_summary();
        assert_eq!(summary.total_executions, 10);
        assert!((summary.success_rate - 0.7).abs() < 0.01);
    }

    #[test]
    fn test_apply_execution_result() {
        let mut pool = EvolutionProposalPool::new();
        let proposal = UnifiedEvolutionProposal {
            id: "test-fb".into(),
            source: ProposalSource::KbDefect,
            source_id: "test-fb".into(),
            proposal_type: ProposalType::BugFix,
            title: "测试".into(),
            description: "".into(),
            affected_modules: vec![],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: ProposalStatus::New,
            score: 0.0,
            score_breakdown: ScoreBreakdown::default(),
            evidence: serde_json::json!({}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        };
        pool.submit(proposal);

        let mut loop_ = FeedbackLoop::new();
        let result = ExecutionResult {
            status: ExecutionResultStatus::Success,
            started_at: now_ts(),
            completed_at: Some(now_ts()),
            actual_minutes: Some(15.0),
            log_summary: "成功".into(),
            verification_passed: Some(true),
            verification_details: Some("ok".into()),
            error: None,
        };

        loop_.record_execution(
            &"test-fb".into(),
            ProposalSource::KbDefect,
            ProposalType::BugFix,
            0.7,
            &result,
        );
        apply_execution_result(&mut pool, &loop_.history.last().unwrap());

        let p = pool.get(&"test-fb".into()).unwrap();
        assert_eq!(p.status, ProposalStatus::Completed);
        assert!(p.execution_result.is_some());
        assert!(p.execution_result.as_ref().unwrap().verification_passed.unwrap_or(false));
    }
}