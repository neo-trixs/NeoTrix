//! # Act 阶段 — 调度并分发进化建议到对应节点执行
//!
//! 集成 `EvolutionScheduler`（按分数降序 + 依赖检查 + 并发控制）与
//! `EvolutionNodeAdapter`（跨节点执行器），将 `Queued` 状态的建议分发执行，
//! 并将 `ExecutionResult` 回写到建议池与反馈闭环。

use crate::l6_meta::l1_facade::{EphemeralWorkspace, LayerStack};
use crate::l6_meta::nt_core_self::nt_evolution_feedback::{
    apply_execution_result, ExecutionFeedback, FeedbackLoop,
};
use crate::l6_meta::nt_core_self::nt_evolution_scheduler::EvolutionScheduler;
use crate::l6_meta::nt_core_self::nt_node_adapter::EvolutionNodeAdapter;
use crate::l6_meta::nt_core_self::nt_unified_evolution::{
    ExecutionResultStatus, ProposalStatus, UnifiedEvolutionProposal,
};
use std::collections::HashMap;
use std::sync::Arc;

/// Act 执行器：持有调度器与节点适配器注册表，负责分发执行。
pub struct Actor {
    scheduler: EvolutionScheduler,
    /// node_id -> 适配器
    adapters: HashMap<String, Arc<dyn EvolutionNodeAdapter>>,
    feedback: FeedbackLoop,
    /// 最近一次建议执行的**实验工作区**（3b 接线，layerfs 语义；
    /// `is_committed()` = 验证通过，`mutation_count()` = 预期变更数）。
    last_experiment: Option<EphemeralWorkspace>,
}

impl Actor {
    pub fn new() -> Self {
        Self {
            scheduler: EvolutionScheduler::new(),
            adapters: HashMap::new(),
            feedback: FeedbackLoop::new(),
            last_experiment: None,
        }
    }

    /// 注册一个节点适配器
    pub fn register_adapter(&mut self, node_id: String, adapter: Arc<dyn EvolutionNodeAdapter>) {
        self.adapters.insert(node_id, adapter);
    }

    /// 将一条 `Queued` 建议加入调度器
    pub fn enqueue(&mut self, proposal: UnifiedEvolutionProposal) {
        self.scheduler.add_proposal(proposal);
    }

    /// 执行一轮：从调度器取出就绪的建议，分发到对应节点执行，回写结果与反馈
    /// 返回本轮执行的建议数量
    pub fn act_round(
        &mut self,
        pool: &mut crate::l6_meta::nt_core_self::nt_unified_evolution::EvolutionProposalPool,
    ) -> usize {
        let mut executed = 0;
        // 可用并发槽位
        while self.scheduler.available_count() > 0 {
            let Some(proposal) = self.scheduler.next_ready() else {
                break;
            };
            // 确保建议已写入统一建议池（单一事实源），供反馈闭环回写状态
            if pool.get(&proposal.id).is_none() {
                pool.add(proposal.clone());
            }
            let proposal_id = proposal.id.clone();
            let source = proposal.source;
            let proposal_type = proposal.proposal_type;
            let predicted_score = proposal.score;

            // 根据 affected_modules 的第一个模块选适配器；未命中则跳过
            let Some(adapter) = proposal
                .affected_modules
                .first()
                .and_then(|m: &String| self.adapters.get(m.as_str()))
            else {
                // 无匹配适配器，标记失败并跳过
                let failed = crate::l6_meta::nt_core_self::nt_unified_evolution::ExecutionResult {
                    status: ExecutionResultStatus::Failed,
                    started_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
                    completed_at: Some(crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts()),
                    actual_minutes: None,
                    log_summary: format!("无匹配适配器: {:?}", proposal.affected_modules),
                    verification_passed: Some(false),
                    verification_details: None,
                    error: Some("no matching node adapter".into()),
                };
                self.scheduler.mark_completed(&proposal_id, false);
                pool.update_execution_result(&proposal_id, failed.clone());
                self.feedback.record_execution(
                    &proposal_id,
                    source,
                    proposal_type,
                    predicted_score,
                    &failed,
                );
                apply_execution_result(pool, &self.feedback.history.last().unwrap());
                executed += 1;
                continue;
            };

            // 3b 接线：每次执行建实验工作区（fork 自 main），把该建议的
            // `affected_files` 记为**预期变更**（scope 记录；真实 hash 待执行器
            // 有真实文件面时补），按验证成败 commit / discard。
            let mut experiment = Self::experiment_workspace(&proposal);
            let result = adapter.execute_proposal(&proposal);
            let ok = adapter.verify_result(&result);
            if ok {
                experiment.commit(&proposal_id);
            } else {
                experiment.discard();
            }
            self.last_experiment = Some(experiment);
            self.scheduler.mark_completed(&proposal_id, ok);
            pool.update_execution_result(&proposal_id, result.clone());
            self.feedback.record_execution(
                &proposal_id,
                source,
                proposal_type,
                predicted_score,
                &result,
            );
            // 将反馈历史的最后一条应用回池（状态已在 record_execution 内更新，此处再同步一次）
            if let Some(fb) = self.feedback.history.last() {
                apply_execution_result(pool, fb);
            }
            executed += 1;
        }
        executed
    }

    /// 获取调度器统计
    pub fn scheduler_stats(&self) -> crate::l6_meta::nt_core_self::nt_evolution_scheduler::SchedulerStats {
        self.scheduler.stats()
    }

    /// 获取反馈摘要
    pub fn feedback_summary(&self) -> crate::l6_meta::nt_core_self::nt_evolution_feedback::FeedbackSummary {
        self.feedback.feedback_summary()
    }

    /// 获取反馈引擎（供外部读取历史与信誉度）
    pub fn feedback(&self) -> &FeedbackLoop {
        &self.feedback
    }

    /// 最近一次执行的实验工作区（3b 观测杠杆；未执行过为 `None`；
    /// 无匹配适配器而跳过的轮次不建实验）。返回最近一条。
    pub fn last_experiment(&self) -> Option<&EphemeralWorkspace> {
        self.last_experiment.as_ref()
    }

    /// 3b 接线（PLAN-CROSS-NODE-EVOLUTION §3b）：为一条建议的一次执行建实验工作区。
    /// `affected_files` 记为该实验的预期变更（scope 记录，尚无真实 hash）；
    /// 执行后由 [`Actor::act_round`] 按验证成败 commit / discard。
    fn experiment_workspace(proposal: &UnifiedEvolutionProposal) -> EphemeralWorkspace {
        let mut ws = EphemeralWorkspace::new(
            &format!("exp-{}", proposal.id),
            LayerStack::new("main"),
            "main",
        );
        for f in &proposal.affected_files {
            ws.record_mutation(f, None, None);
        }
        ws
    }
}

impl Default for Actor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l6_meta::nt_core_self::nt_node_adapter::{CoreNodeAdapter, NeobotNodeAdapter};
    use crate::l6_meta::nt_core_self::nt_unified_evolution::{
        proposal_id, now_ts, ProposalSource, ProposalStatus, ProposalType, ScoreBreakdown,
    };
    use serde_json::json;
    use std::sync::Arc;

    fn make_queued_proposal(node: &str, score: f64) -> UnifiedEvolutionProposal {
        UnifiedEvolutionProposal {
            id: proposal_id(ProposalSource::KbDefect, &format!("actor-{}-{}", node, score)),
            source: ProposalSource::KbDefect,
            source_id: format!("actor-{}-{}", node, score),
            proposal_type: ProposalType::BugFix,
            title: format!("Actor 测试 {}", score),
            description: "".into(),
            affected_modules: vec![node.to_string()],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: ProposalStatus::Queued,
            score,
            score_breakdown: ScoreBreakdown {
                impact: 0.7,
                cost: 0.2,
                risk: 0.1,
                dependency: 0.0,
                urgency: 0.6,
            },
            evidence: json!({}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        }
    }

    #[test]
    fn test_actor_register_and_act_core_bugfix() {
        let mut actor = Actor::new();
        actor.register_adapter(
            "neotrix-core".into(),
            Arc::new(CoreNodeAdapter::new()),
        );
        let mut pool = crate::l6_meta::nt_core_self::nt_unified_evolution::EvolutionProposalPool::new();
        let p = make_queued_proposal("neotrix-core", 0.8);
        let id = p.id.clone();
        actor.enqueue(p);
        let n = actor.act_round(&mut pool);
        assert_eq!(n, 1, "应执行 1 条建议");
        let executed = pool.get(&id).unwrap();
        assert_eq!(executed.status, ProposalStatus::Completed, "core BugFix 成功应进入 Completed");
        assert!(executed.execution_result.is_some());
        assert!(executed.execution_result.as_ref().unwrap().verification_passed.unwrap_or(false));
    }

    #[test]
    fn test_actor_no_adapter_skips() {
        let mut actor = Actor::new();
        // 不注册任何适配器
        let mut pool = crate::l6_meta::nt_core_self::nt_unified_evolution::EvolutionProposalPool::new();
        let p = make_queued_proposal("nonexistent-node", 0.8);
        let id = p.id.clone();
        actor.enqueue(p);
        let n = actor.act_round(&mut pool);
        assert_eq!(n, 1, "仍应计为已执行（标记失败）");
        let executed = pool.get(&id).unwrap();
        assert_eq!(executed.status, ProposalStatus::Rejected, "无适配器应进入 Rejected");
    }

    #[test]
    fn test_actor_feedback_summary() {
        let mut actor = Actor::new();
        actor.register_adapter(
            "neotrix-neobot".into(),
            Arc::new(NeobotNodeAdapter::new()),
        );
        let mut pool = crate::l6_meta::nt_core_self::nt_unified_evolution::EvolutionProposalPool::new();
        let mut p = make_queued_proposal("neotrix-neobot", 0.9);
        // neobot 适配器支持 Documentation；用其可成功路径验证反馈摘要
        p.proposal_type = ProposalType::Documentation;
        let id = p.id.clone();
        actor.enqueue(p);
        actor.act_round(&mut pool);
        let summary = actor.feedback_summary();
        assert_eq!(summary.total_executions, 1);
        assert!(summary.success_rate > 0.0);
        // 池中状态应已更新
        assert_eq!(pool.get(&id).unwrap().status, ProposalStatus::Completed);
    }

    #[test]
    fn test_actor_available_count() {
        let actor = Actor::new();
        // max_concurrent 默认 5
        assert_eq!(actor.scheduler_stats().max_concurrent, 5);
    }

    #[test]
    fn test_actor_experiment_workspace_commits_on_success() {
        // 3b 接线：验证通过 ⇒ 实验工作区 commit，预期变更数 = affected_files 数。
        let mut actor = Actor::new();
        actor.register_adapter("neotrix-core".into(), Arc::new(CoreNodeAdapter::new()));
        let mut pool = crate::l6_meta::nt_core_self::nt_unified_evolution::EvolutionProposalPool::new();
        let mut p = make_queued_proposal("neotrix-core", 0.8);
        p.affected_files = vec!["src/a.rs".into(), "src/b.rs".into()];
        let id = p.id.clone();
        actor.enqueue(p);
        actor.act_round(&mut pool);
        assert_eq!(pool.get(&id).unwrap().status, ProposalStatus::Completed);
        let ws = actor.last_experiment().expect("执行后应有实验工作区");
        assert!(ws.is_committed(), "验证通过 ⇒ 实验 commit");
        assert_eq!(ws.mutation_count(), 2, "affected_files 应记为预期变更");
    }

    #[test]
    fn test_actor_experiment_workspace_discards_on_failed_verification() {
        // 3b 接线：验证失败 ⇒ 实验工作区 discard（不持久化）。
        let mut actor = Actor::new();
        actor.register_adapter("neotrix-neobot".into(), Arc::new(NeobotNodeAdapter::new()));
        let mut pool = crate::l6_meta::nt_core_self::nt_unified_evolution::EvolutionProposalPool::new();
        // BugFix 在 neobot 适配器上不可执行 ⇒ verify 失败。
        let p = make_queued_proposal("neotrix-neobot", 0.9);
        actor.enqueue(p);
        actor.act_round(&mut pool);
        let ws = actor.last_experiment().expect("执行后应有实验工作区");
        assert!(!ws.is_committed(), "验证失败 ⇒ 实验不 commit");
    }
}
