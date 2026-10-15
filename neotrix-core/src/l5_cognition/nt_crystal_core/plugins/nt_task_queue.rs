//! NT-TASK-QUEUE — 最小任务调度器（delegate/campaign 调度熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯调度语义：排队 → 认领 → 完成/超时重回队列 + 审计轨迹。
//! Worker 执行是外部的事（认领者调用 `complete`/`timeout_tick` 回报）。
//! 无 unwrap / expect / panic.

use std::collections::{HashMap, VecDeque};

/// 任务状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtTaskState {
    Queued,
    Claimed,
    Done,
}

/// 单任务。
#[derive(Debug, Clone)]
pub struct NtTask {
    pub id: String,
    pub state: NtTaskState,
    pub claimed_by: Option<String>,
    pub claim_rev: u64,
    pub deadline_rev: u64,
    /// 依赖（完成后才可认领；空 = 无依赖，行为与旧版一致）。
    pub deps: Vec<String>,
}

/// 调度器（rev 为逻辑时钟，调用方递增）。
#[derive(Debug, Default)]
pub struct NtTaskQueue {
    tasks: HashMap<String, NtTask>,
    order: VecDeque<String>,
}

impl NtTaskQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// 入队（重名 ⇒ `false`，不覆盖）。
    pub fn enqueue(&mut self, id: &str) -> bool {
        self.enqueue_with_deps(id, &[])
    }

    /// 带依赖入队（依赖指任务 id；悬空依赖永不就绪，由调用方保证闭包）。
    pub fn enqueue_with_deps(&mut self, id: &str, deps: &[String]) -> bool {
        if id.is_empty() || self.tasks.contains_key(id) {
            return false;
        }
        self.tasks.insert(
            id.to_string(),
            NtTask {
                id: id.to_string(),
                state: NtTaskState::Queued,
                claimed_by: None,
                claim_rev: 0,
                deadline_rev: 0,
                deps: deps.to_vec(),
            },
        );
        self.order.push_back(id.to_string());
        true
    }

    /// 依赖是否全完成。
    fn deps_done(&self, t: &NtTask) -> bool {
        t.deps.iter().all(|d| {
            self.tasks
                .get(d)
                .is_some_and(|x| x.state == NtTaskState::Done)
        })
    }

    /// 认领首个**就绪**排队任务（依赖未全完成者跳过但保留队首序；
    /// ttl_rev 后过期）；无可认领 ⇒ `None`。无依赖任务行为与旧版一致。
    pub fn claim(&mut self, worker: &str, now_rev: u64, ttl_rev: u64) -> Option<String> {
        let pos = self.order.iter().position(|id| {
            self.tasks
                .get(id)
                .is_some_and(|t| t.state == NtTaskState::Queued && self.deps_done(t))
        })?;
        let id = self.order.remove(pos).unwrap_or_default();
        if id.is_empty() {
            return None;
        }
        if let Some(t) = self.tasks.get_mut(&id) {
            t.state = NtTaskState::Claimed;
            t.claimed_by = Some(worker.to_string());
            t.claim_rev = now_rev;
            t.deadline_rev = now_rev.saturating_add(ttl_rev.max(1));
            return Some(id);
        }
        None
    }

    /// 完成（仅认领者；他人/终态 ⇒ `false`）。
    pub fn complete(&mut self, id: &str, worker: &str) -> bool {
        match self.tasks.get_mut(id) {
            Some(t)
                if t.state == NtTaskState::Claimed && t.claimed_by.as_deref() == Some(worker) =>
            {
                t.state = NtTaskState::Done;
                true
            }
            _ => false,
        }
    }

    /// 超时扫描：过期未完成者回队尾（返回回队 id 列表）。
    pub fn timeout_tick(&mut self, now_rev: u64) -> Vec<String> {
        let mut back = Vec::new();
        for (id, t) in self.tasks.iter_mut() {
            if t.state == NtTaskState::Claimed && now_rev >= t.deadline_rev {
                t.state = NtTaskState::Queued;
                t.claimed_by = None;
                back.push(id.clone());
            }
        }
        back.sort();
        for id in &back {
            self.order.push_back(id.clone());
        }
        back
    }

    /// 队状态快照（queued, claimed, done）。
    pub fn counts(&self) -> (usize, usize, usize) {
        let mut q = 0;
        let mut c = 0;
        let mut d = 0;
        for t in self.tasks.values() {
            match t.state {
                NtTaskState::Queued => q += 1,
                NtTaskState::Claimed => c += 1,
                NtTaskState::Done => d += 1,
            }
        }
        (q, c, d)
    }
}

/// 热插拔标记：任务队列。
pub struct NtTaskQueuePlugin;

impl super::nt_plugin::CrystalPlugin for NtTaskQueuePlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_task_queue"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "reasoning"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["task_enqueue", "task_claim", "task_timeout", "task_deps"]
    }
    fn speculation_safe(&self) -> bool {
        false
    }
    fn fan_out_safe(&self) -> bool {
        false
    }
    fn tool_quota(&self) -> u32 {
        20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enqueue_claim_complete() {
        let mut q = NtTaskQueue::new();
        assert!(q.enqueue("t1"));
        assert!(!q.enqueue("t1"), "重名不覆盖");
        assert!(!q.enqueue(""));
        assert_eq!(q.claim("w1", 0, 5), Some("t1".to_string()));
        assert_eq!(q.claim("w2", 0, 5), None, "空队无可认领");
        assert!(!q.complete("t1", "w2"), "他人不能结");
        assert!(q.complete("t1", "w1"));
        assert_eq!(q.counts(), (0, 0, 1));
    }

    #[test]
    fn test_timeout_returns_to_queue() {
        let mut q = NtTaskQueue::new();
        q.enqueue("t1");
        q.claim("w1", 0, 5);
        assert!(q.timeout_tick(4).is_empty());
        assert_eq!(q.timeout_tick(5), vec!["t1".to_string()]);
        assert_eq!(q.counts(), (1, 0, 0));
        assert_eq!(q.claim("w2", 5, 5), Some("t1".to_string()), "回队可重认领");
    }

    #[test]
    fn test_deps_gate_claim_order() {
        let mut q = NtTaskQueue::new();
        q.enqueue("base");
        q.enqueue_with_deps("top", &["base".to_string()]);
        // top 在队首也不可认领（base 未完成），跳过取 base。
        assert_eq!(q.claim("w", 0, 5), Some("base".to_string()));
        assert_eq!(q.claim("w", 0, 5), None, "依赖未清，top 不可认领");
        assert!(q.complete("base", "w"));
        assert_eq!(q.claim("w", 1, 5), Some("top".to_string()));
    }
}
