//! # Decide 阶段 — 基于评分确定执行动作
//!
//! 集成 `EvaluationEngine`，对 `Evaluated` 状态的建议计算最终得分，并按阈值
//! 决定：AutoExecute / ManualReview / AutoReject / NeedsMoreInfo。

use crate::l6_meta::nt_core_self::nt_evaluation_engine::{
    EvaluationAction, EvaluationEngine, EvaluationEngineConfig,
};
use crate::l6_meta::nt_core_self::nt_unified_evolution::{
    ProposalStatus, UnifiedEvolutionProposal,
};

/// 决策结果
#[derive(Debug, Clone)]
pub struct DecideResult {
    pub proposal_id: String,
    pub action: EvaluationAction,
    pub final_score: f64,
    pub reason: String,
}

/// 决策器
pub struct Decider {
    engine: EvaluationEngine,
}

impl Decider {
    pub fn new() -> Self {
        Self {
            engine: EvaluationEngine::new(EvaluationEngineConfig::default()),
        }
    }

    pub fn with_config(config: EvaluationEngineConfig) -> Self {
        Self {
            engine: EvaluationEngine::new(config),
        }
    }

    /// 对单个建议做决策，返回 DecideResult（不修改原建议状态，由调用方写回）
    pub fn decide(&self, proposal: &UnifiedEvolutionProposal) -> DecideResult {
        let eval = self.engine.evaluate(proposal);
        DecideResult {
            proposal_id: proposal.id.clone(),
            action: eval.action,
            final_score: eval.final_score,
            reason: eval.action_reason.clone(),
        }
    }

    /// 将决策写回建议状态
    pub fn apply_to(&self, proposal: &mut UnifiedEvolutionProposal, result: &DecideResult) {
        match result.action {
            EvaluationAction::AutoExecute => {
                proposal.status = ProposalStatus::Queued;
            }
            EvaluationAction::ManualReview => {
                proposal.status = ProposalStatus::Evaluated; // 保持等待人工审批
            }
            EvaluationAction::AutoReject => {
                proposal.status = ProposalStatus::AutoRejected;
            }
            EvaluationAction::NeedsMoreInfo => {
                proposal.status = ProposalStatus::New; // 退回重新补充证据
            }
        }
        proposal.updated_at = crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts();
    }

    /// 批量决策，按最终得分降序返回
    pub fn decide_batch(
        &self,
        proposals: &[UnifiedEvolutionProposal],
    ) -> Vec<(UnifiedEvolutionProposal, DecideResult)> {
        let mut results: Vec<(UnifiedEvolutionProposal, DecideResult)> = proposals
            .iter()
            .map(|p| {
                let dr = self.decide(p);
                (p.clone(), dr)
            })
            .collect();
        results.sort_by(|a, b| b.1.final_score.partial_cmp(&a.1.final_score).unwrap_or(std::cmp::Ordering::Equal));
        results
    }
}

impl Default for Decider {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l6_meta::nt_core_self::nt_unified_evolution::{
        proposal_id, now_ts, ProposalSource, ProposalType, ScoreBreakdown,
    };
    use serde_json::json;

    fn high_score_proposal() -> UnifiedEvolutionProposal {
        UnifiedEvolutionProposal {
            id: proposal_id(ProposalSource::KbDefect, "decide-high"),
            source: ProposalSource::KbDefect,
            source_id: "decide-high".into(),
            proposal_type: ProposalType::Documentation,
            title: "高分建议".into(),
            description: "".into(),
            affected_modules: vec!["neotrix-core".into()],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: ProposalStatus::Evaluated,
            score: 0.0,
            score_breakdown: ScoreBreakdown {
                impact: 0.9,
                cost: 0.1,
                risk: 0.1,
                dependency: 0.0,
                urgency: 0.9,
            },
            evidence: json!({}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        }
    }

    fn low_score_proposal() -> UnifiedEvolutionProposal {
        UnifiedEvolutionProposal {
            id: proposal_id(ProposalSource::KbDefect, "decide-low"),
            source: ProposalSource::KbDefect,
            source_id: "decide-low".into(),
            proposal_type: ProposalType::Documentation,
            title: "低分建议".into(),
            description: "".into(),
            affected_modules: vec![],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: ProposalStatus::Evaluated,
            score: 0.0,
            score_breakdown: ScoreBreakdown {
                impact: 0.2,
                cost: 0.8,
                risk: 0.7,
                dependency: 0.5,
                urgency: 0.2,
            },
            evidence: json!({}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        }
    }

    #[test]
    fn test_decider_high_score_auto_execute() {
        let decider = Decider::new();
        let p = high_score_proposal();
        let r = decider.decide(&p);
        assert_eq!(r.action, EvaluationAction::AutoExecute);
        assert!(r.final_score > 0.75, "高分应 >= 0.75，实际 {:.2}", r.final_score);
    }

    #[test]
    fn test_decider_low_score_auto_reject() {
        let decider = Decider::new();
        let p = low_score_proposal();
        let r = decider.decide(&p);
        assert_eq!(r.action, EvaluationAction::AutoReject);
        assert!(r.final_score < 0.3, "低分应 <= 0.3，实际 {:.2}", r.final_score);
    }

    #[test]
    fn test_decider_apply_to_queued() {
        let decider = Decider::new();
        let mut p = high_score_proposal();
        let r = decider.decide(&p);
        decider.apply_to(&mut p, &r);
        assert_eq!(p.status, ProposalStatus::Queued, "AutoExecute 应进入 Queued");
    }

    #[test]
    fn test_decider_apply_to_rejected() {
        let decider = Decider::new();
        let mut p = low_score_proposal();
        let r = decider.decide(&p);
        decider.apply_to(&mut p, &r);
        assert_eq!(p.status, ProposalStatus::AutoRejected, "AutoReject 应进入 AutoRejected");
    }

    #[test]
    fn test_decider_batch_sorted() {
        let decider = Decider::new();
        let p1 = low_score_proposal();
        let p2 = high_score_proposal();
        let results = decider.decide_batch(&[p1.clone(), p2.clone()]);
        assert_eq!(results.len(), 2);
        assert!(results[0].1.final_score >= results[1].1.final_score);
    }
}
