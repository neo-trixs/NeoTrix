//! # Observe 阶段 — 观察各节点信号，提交进化建议
//!
//! 遍历所有已注册的 `EvolutionNodeAdapter`，收集各节点本地信号（KB 缺陷、会话
//! 反模式、技能建议、UI 模式、治理告警、外部吸收等），转换为
//! `UnifiedEvolutionProposal` 并提交到 `EvolutionProposalPool`。
//!
//! 诚实空态：无信号时返回空，不编造伪需求。

use crate::l6_meta::nt_core_self::nt_node_adapter::EvolutionNodeAdapter;
use crate::l6_meta::nt_core_self::nt_unified_evolution::{
    compute_score, proposal_id, now_ts, EvolutionProposalPool, ProposalSource, ProposalStatus,
    ProposalType, ScoreBreakdown, ScoreWeights, UnifiedEvolutionProposal,
};
use std::sync::Arc;

/// 观察者：管理一组节点适配器，将各节点信号汇入统一建议池。
pub struct Observer {
    /// 已注册的节点适配器（node_id -> 适配器）
    adapters: Vec<(String, Arc<dyn EvolutionNodeAdapter>)>,
}

impl Observer {
    pub fn new() -> Self {
        Self { adapters: Vec::new() }
    }

    /// 注册一个节点适配器
    pub fn register_adapter(&mut self, node_id: String, adapter: Arc<dyn EvolutionNodeAdapter>) {
        self.adapters.push((node_id, adapter));
    }

    /// 执行 Observe：收集所有适配器的信号，提交到建议池
    /// 返回本轮提交的建议数量
    pub fn observe(&self, pool: &mut EvolutionProposalPool) -> usize {
        let mut submitted = 0;
        for (node_id, adapter) in &self.adapters {
            let signals = adapter.collect_signals();
            for proposal in signals {
                // 追踪来源节点，写入 evidence
                let mut proposal = proposal;
                proposal
                    .evidence
                    .as_object_mut()
                    .map(|obj| {
                        obj.insert("observed_by".into(), node_id.into());
                    });
                pool.submit(proposal);
                submitted += 1;
            }
        }
        submitted
    }

    /// 获取已注册适配器数量
    pub fn adapter_count(&self) -> usize {
        self.adapters.len()
    }
}

impl Default for Observer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l6_meta::nt_core_self::nt_node_adapter::{
        ExecutionResult, ExecutionResultStatus,
    };
    use crate::l6_meta::nt_core_self::nt_unified_evolution::{
        compute_score, proposal_id, ProposalScoreBreakdown as _, ScoreBreakdown, ScoreWeights,
    };
    use serde_json::json;

    /// 合成夹具：一个总是返回空信号的适配器（死态，应提交 0 条建议）
    struct EmptyAdapter;
    impl EvolutionNodeAdapter for EmptyAdapter {
        fn node_id(&self) -> &str {
            "empty"
        }
        fn collect_signals(&self) -> Vec<UnifiedEvolutionProposal> {
            vec![]
        }
        fn execute_proposal(&self, _: &UnifiedEvolutionProposal) -> ExecutionResult {
            ExecutionResult {
                status: ExecutionResultStatus::Success,
                started_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
                completed_at: None,
                actual_minutes: None,
                log_summary: "no-op".into(),
                verification_passed: Some(true),
                verification_details: None,
                error: None,
            }
        }
        fn verify_result(&self, _: &ExecutionResult) -> bool {
            true
        }
    }

    /// 合成夹具：一个返回固定建议的适配器（正态，应提交 1 条建议）
    struct SignalAdapter;
    impl EvolutionNodeAdapter for SignalAdapter {
        fn node_id(&self) -> &str {
            "signal"
        }
        fn collect_signals(&self) -> Vec<UnifiedEvolutionProposal> {
            vec![UnifiedEvolutionProposal {
                id: proposal_id(ProposalSource::KbDefect, "sig-1"),
                source: ProposalSource::KbDefect,
                source_id: "sig-1".into(),
                proposal_type: crate::l6_meta::nt_core_self::nt_unified_evolution::ProposalType::BugFix,
                title: "合成信号建议".into(),
                description: "用于 Observer --selftest".into(),
                affected_modules: vec!["neotrix-core".into()],
                affected_files: vec![],
                created_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
                updated_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
                status: crate::l6_meta::nt_core_self::nt_unified_evolution::ProposalStatus::New,
                score: 0.0,
                score_breakdown: ScoreBreakdown {
                    impact: 0.8,
                    cost: 0.2,
                    risk: 0.1,
                    dependency: 0.0,
                    urgency: 0.7,
                },
                evidence: json!({"node": "signal"}),
                execution_plan: None,
                execution_result: None,
                depends_on: vec![],
                blocks: vec![],
            }]
        }
        fn execute_proposal(&self, _: &UnifiedEvolutionProposal) -> ExecutionResult {
            ExecutionResult {
                status: ExecutionResultStatus::Success,
                started_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
                completed_at: None,
                actual_minutes: None,
                log_summary: "no-op".into(),
                verification_passed: Some(true),
                verification_details: None,
                error: None,
            }
        }
        fn verify_result(&self, _: &ExecutionResult) -> bool {
            true
        }
    }

    #[test]
    fn test_observer_empty_adapter_submits_nothing() {
        let mut observer = Observer::new();
        observer.register_adapter("empty".into(), Arc::new(EmptyAdapter));
        let mut pool = EvolutionProposalPool::new();
        let n = observer.observe(&mut pool);
        assert_eq!(n, 0);
        assert_eq!(pool.pending_proposals().len(), 0);
    }

    #[test]
    fn test_observer_signal_adapter_submits_one() {
        let mut observer = Observer::new();
        observer.register_adapter("signal".into(), Arc::new(SignalAdapter));
        let mut pool = EvolutionProposalPool::new();
        let n = observer.observe(&mut pool);
        assert_eq!(n, 1);
        let pending = pool.pending_proposals();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].title, "合成信号建议");
        // evidence 应包含 observed_by
        assert!(
            pending[0].evidence.get("observed_by").and_then(|v| v.as_str()) == Some("signal")
        );
    }

    #[test]
    fn test_observer_score_computation_sanity() {
        // 证明评分门能正确失败/通过：高影响高紧迫低成本低风险应得分高
        let breakdown = ScoreBreakdown {
            impact: 0.9,
            cost: 0.1,
            risk: 0.1,
            dependency: 0.0,
            urgency: 0.9,
        };
        let weights = ScoreWeights::default();
        let score = compute_score(&breakdown, &weights);
        assert!(score > 0.8, "高质量建议应得分 > 0.8，实际 {:.2}", score);
        // 低质量建议应得分低
        let breakdown_low = ScoreBreakdown {
            impact: 0.2,
            cost: 0.9,
            risk: 0.8,
            dependency: 0.5,
            urgency: 0.2,
        };
        let score_low = compute_score(&breakdown_low, &weights);
        assert!(score_low < 0.4, "低质量建议应得分 < 0.4，实际 {:.2}", score_low);
    }
}
