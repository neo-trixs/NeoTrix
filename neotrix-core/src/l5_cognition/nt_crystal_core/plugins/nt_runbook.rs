//! NT-RUNBOOK — 任务发射循环（delegate/campaign 执行熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做最小执行闭环：`NtTaskQueue` 认领 → `nt_tool_launch` 发射 → 按结局
//! complete（成功）或超时回队（`timeout_tick` 由调用方按 rev 驱动）。
//! 本模块是"缺的那只调度执行的手"；Worker 语义由队列+发射器承载。
//! 无 unwrap / expect / panic（测试除外，沿仓惯例）。

use super::nt_task_queue::NtTaskQueue;
use super::nt_tool_runner::{nt_tool_launch, NtToolStatus};

/// 单步执行：认领首个排队任务并用白名单发射。
/// 返回 `(task_id, 成功与否)`；无可认领 ⇒ `None`（调用方解释"无事可做"）。
/// 成功（含非零退出，进程如实结束）⇒ complete；超时 ⇒ 留待 `timeout_tick` 回队。
pub fn nt_runbook_tick(
    queue: &mut NtTaskQueue,
    worker: &str,
    now_rev: u64,
    ttl_rev: u64,
    tool: &str,
    args: &[String],
    allow: &[String],
    timeout_ms: u64,
) -> Option<(String, bool)> {
    let id = queue.claim(worker, now_rev, ttl_rev)?;
    let out = nt_tool_launch(tool, args, allow, timeout_ms);
    match out.status {
        NtToolStatus::Success(_) => {
            queue.complete(&id, worker);
            Some((id, true))
        }
        NtToolStatus::Timeout => Some((id, false)),
        NtToolStatus::SpawnFailed(_) => {
            queue.complete(&id, worker);
            Some((id, false))
        }
    }
}

/// 热插拔标记：任务手册。
pub struct NtRunbookPlugin;

impl super::nt_plugin::CrystalPlugin for NtRunbookPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_runbook"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "reasoning"
    }
    /// 组合配方：消费任务队列 + 工具发射（同级互引用实）。
    fn composes_from(&self) -> Vec<&'static str> {
        vec!["nt_task_queue", "nt_tool_runner"]
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["runbook_tick"]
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
    fn test_tick_refused_when_not_allowlisted() {
        let mut q = NtTaskQueue::new();
        q.enqueue("t1");
        let r = nt_runbook_tick(&mut q, "w", 0, 5, "echo", &["hi".to_string()], &[], 1000);
        assert_eq!(r, Some(("t1".to_string(), false)), "未放行即失败");
        assert_eq!(q.counts(), (0, 0, 1), "拒即结，不悬空");
    }

    #[test]
    fn test_tick_empty_queue_is_none() {
        let mut q = NtTaskQueue::new();
        assert!(
            nt_runbook_tick(&mut q, "w", 0, 5, "echo", &[], &["echo".to_string()], 1000).is_none()
        );
    }

    /// 真发射（unix 限定）。
    #[cfg(unix)]
    #[test]
    fn test_tick_launches_allowlisted_tool() {
        let mut q = NtTaskQueue::new();
        q.enqueue("t1");
        let r = nt_runbook_tick(
            &mut q,
            "w",
            0,
            5,
            "echo",
            &["ok".to_string()],
            &["echo".to_string()],
            5000,
        );
        assert_eq!(r, Some(("t1".to_string(), true)));
        assert_eq!(q.counts(), (0, 0, 1));
    }
}
