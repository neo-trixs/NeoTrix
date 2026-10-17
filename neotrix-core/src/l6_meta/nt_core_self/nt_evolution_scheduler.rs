//! # 调度层 (Evolution Scheduler)
//!
//! 管理进化建议的优先级队列和执行调度：
//! - 按评分降序排队
//! - 依赖关系检查（依赖未完成的建议不能执行）
//! - 执行状态跟踪
//! - 与执行层解耦：只负责调度，不负责具体执行

use crate::l6_meta::nt_core_self::nt_unified_evolution::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, BinaryHeap};
use std::cmp::Ordering;

/// 调度队列中的条目（用于二叉堆，按分数降序）
#[derive(Debug, Clone)]
struct QueueEntry {
    proposal_id: ProposalId,
    score: f64,
}

impl Ord for QueueEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        self.score.partial_cmp(&other.score).unwrap_or(Ordering::Equal)
    }
}

impl PartialOrd for QueueEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for QueueEntry {
    fn eq(&self, other: &Self) -> bool {
        self.proposal_id == other.proposal_id
    }
}

impl Eq for QueueEntry {}

/// 调度器
pub struct EvolutionScheduler {
    /// 所有提案（引用）
    pool: std::collections::HashMap<ProposalId, UnifiedEvolutionProposal>,
    /// 优先级队列（只有 New/Evaluated/Queued 状态的）
    queue: BinaryHeap<QueueEntry>,
    /// 已完成的提交 ID（已完成或已拒绝，不能再次调度）
    completed: HashSet<ProposalId>,
    /// 配置
    pub max_concurrent: usize,
    /// 当前执行中的数量
    running_count: usize,
}

impl Default for EvolutionScheduler {
    fn default() -> Self {
        Self {
            pool: std::collections::HashMap::new(),
            queue: BinaryHeap::new(),
            completed: HashSet::new(),
            max_concurrent: 5,
            running_count: 0,
        }
    }
}

impl EvolutionScheduler {
    pub fn new() -> Self {
        Self::default()
    }

    /// 添加提案到调度器
    pub fn add_proposal(&mut self, proposal: UnifiedEvolutionProposal) {
        let id = proposal.id.clone();
        self.pool.insert(id.clone(), proposal);

        if matches!(
            self.pool.get(&id),
            Some(p) if matches!(p.status, ProposalStatus::New | ProposalStatus::Evaluated | ProposalStatus::Queued)
        ) && !self.completed.contains(&id)
        {
            self.queue.push(QueueEntry {
                proposal_id: id.clone(),
                score: self.pool.get(&id).unwrap().score,
            });
        }
    }

    /// 获取下一个可执行的提案（尊重依赖关系）
    pub fn next_ready(&mut self) -> Option<UnifiedEvolutionProposal> {
        // 找到最高分且所有依赖已完成的提案
        let mut temp = Vec::new();
        let mut selected = None;

        while let Some(entry) = self.queue.pop() {
            let proposal = match self.pool.get(&entry.proposal_id) {
                Some(p) => p.clone(),
                None => continue,
            };

            // 检查依赖是否都已完成
            let deps_satisfied = proposal
                .depends_on
                .iter()
                .all(|dep_id| self.completed.contains(dep_id));

            if deps_satisfied {
                selected = Some(proposal);
                break;
            } else {
                // 依赖未满足，暂时存起来，后面放回
                temp.push(QueueEntry {
                    proposal_id: entry.proposal_id,
                    score: entry.score,
                });
            }
        }

        // 将未选中的放回队列
        for entry in temp {
            self.queue.push(entry);
        }

        selected
    }

    /// 标记提交为完成（成功或失败）
    pub fn mark_completed(&mut self, id: &ProposalId, success: bool) {
        self.completed.insert(id.clone());
        if let Some(p) = self.pool.get_mut(id) {
            p.status = if success {
                ProposalStatus::Completed
            } else {
                ProposalStatus::Rejected
            };
            p.updated_at = now_ts();
        }
        self.running_count = self.running_count.saturating_sub(1);
    }

    /// 标记提交为进行中
    pub fn mark_in_progress(&mut self, id: &ProposalId) {
        if let Some(p) = self.pool.get_mut(id) {
            p.status = ProposalStatus::InProgress;
            p.updated_at = now_ts();
        }
        self.running_count += 1;
    }

    /// 获取当前可执行的数量
    pub fn available_count(&self) -> usize {
        self.max_concurrent.saturating_sub(self.running_count)
    }

    /// 获取队列长度
    pub fn queue_len(&self) -> usize {
        self.queue.len()
    }

    /// 获取所有已完成提交
    pub fn completed_proposals(&self) -> Vec<&UnifiedEvolutionProposal> {
        self.completed
            .iter()
            .filter_map(|id| self.pool.get(id))
            .collect()
    }

    /// 获取统计信息
    pub fn stats(&self) -> SchedulerStats {
        SchedulerStats {
            total_in_pool: self.pool.len(),
            in_queue: self.queue.len(),
            running: self.running_count,
            completed: self.completed.len(),
            max_concurrent: self.max_concurrent,
        }
    }
}

/// 调度器统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchedulerStats {
    pub total_in_pool: usize,
    pub in_queue: usize,
    pub running: usize,
    pub completed: usize,
    pub max_concurrent: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scheduler_dependency_ordering() {
        let mut scheduler = EvolutionScheduler::new();

        // 提交三个提案：A -> B -> C（C 依赖 B，B 依赖 A）
        let a = UnifiedEvolutionProposal {
            id: "a".into(),
            source: ProposalSource::KbDefect,
            source_id: "a".into(),
            proposal_type: ProposalType::BugFix,
            title: "A".into(),
            description: "".into(),
            affected_modules: vec![],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: ProposalStatus::New,
            score: 0.9,
            score_breakdown: ScoreBreakdown::default(),
            evidence: serde_json::json!({}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        };
        let b = UnifiedEvolutionProposal {
            id: "b".into(),
            source: ProposalSource::KbDefect,
            source_id: "b".into(),
            proposal_type: ProposalType::BugFix,
            title: "B".into(),
            description: "".into(),
            affected_modules: vec![],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: ProposalStatus::New,
            score: 0.8,
            score_breakdown: ScoreBreakdown::default(),
            evidence: serde_json::json!({}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec!["a".into()],
            blocks: vec![],
        };
        let c = UnifiedEvolutionProposal {
            id: "c".into(),
            source: ProposalSource::KbDefect,
            source_id: "c".into(),
            proposal_type: ProposalType::BugFix,
            title: "C".into(),
            description: "".into(),
            affected_modules: vec![],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: ProposalStatus::New,
            score: 0.95,
            score_breakdown: ScoreBreakdown::default(),
            evidence: serde_json::json!({}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec!["b".into()],
            blocks: vec![],
        };

        scheduler.add_proposal(a);
        scheduler.add_proposal(b);
        scheduler.add_proposal(c);

        // 第一个应该是 A（无依赖，最高分）
        let first = scheduler.next_ready().unwrap();
        assert_eq!(first.id, "a");
        scheduler.mark_completed(&first.id, true);

        // 第二个应该是 B（依赖 A，A 已完成）
        let second = scheduler.next_ready().unwrap();
        assert_eq!(second.id, "b");
        scheduler.mark_completed(&second.id, true);

        // 第三个应该是 C（依赖 B，B 已完成）
        let third = scheduler.next_ready().unwrap();
        assert_eq!(third.id, "c");
    }

    #[test]
    fn test_scheduler_max_concurrent() {
        let mut scheduler = EvolutionScheduler::new();
        scheduler.max_concurrent = 2;

        for i in 0..5 {
            let p = UnifiedEvolutionProposal {
                id: format!("p{}", i),
                source: ProposalSource::KbDefect,
                source_id: format!("p{}", i),
                proposal_type: ProposalType::BugFix,
                title: format!("P{}", i),
                description: "".into(),
                affected_modules: vec![],
                affected_files: vec![],
                created_at: now_ts(),
                updated_at: now_ts(),
                status: ProposalStatus::New,
                score: 0.5,
                score_breakdown: ScoreBreakdown::default(),
                evidence: serde_json::json!({}),
                execution_plan: None,
                execution_result: None,
                depends_on: vec![],
                blocks: vec![],
            };
            scheduler.add_proposal(p);
        }

        assert_eq!(scheduler.queue.len(), 5);
        assert_eq!(scheduler.available_count(), 2);

        // 标记两个进行中
        scheduler.mark_in_progress(&"p0".into());
        scheduler.mark_in_progress(&"p1".into());
        assert_eq!(scheduler.available_count(), 0);

        // 完成一个
        scheduler.mark_completed(&"p0".into(), true);
        assert_eq!(scheduler.available_count(), 1);
    }
}