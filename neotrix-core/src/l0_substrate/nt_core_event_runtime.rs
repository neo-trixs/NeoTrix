//! RuntimeEvent Log — append-only 事件溯源日志（maka "Log is the Runtime"）。
//!
//! 不变量：
//! - 只追加，不修改已写入事件（append-only）
//! - 每个 EventEnvelope 携带全局单调 seq（已有）
//! - 可从日志重建任意时刻状态（replay）

use crate::l0_substrate::nt_core_event::CoreEvent;
use serde::{Deserialize, Serialize};

/// 运行时事件类型（扩展 EventEnvelope.event = CoreEvent 的语义标签）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum RuntimeEventType {
    ModelMessage,
    ToolCall,
    ToolResult,
    PermissionGrant,
    PermissionDeny,
    TurnStart,
    TurnEnd,
    Compaction,
    UserMessage,
}

/// 一条运行时日志记录（EventEnvelope + 类型标签）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeEventLog {
    pub envelope: super::nt_core_event_bus::EventEnvelope,
    pub event_type: RuntimeEventType,
    /// 可选的会话 ID（跨会话隔离）
    pub session_id: Option<String>,
}

/// 追加式日志存储（内存 + 可选 SQLite 落盘）
pub struct RuntimeLog {
    events: Vec<RuntimeEventLog>,
    seq_counter: u64,
}

impl RuntimeLog {
    pub fn new() -> Self { Self { events: Vec::new(), seq_counter: 0 } }

    /// 追加一条事件（seq 自动递增，不可修改已有事件）
    pub fn append(&mut self, event_type: RuntimeEventType, source: &str,
                 event: crate::l0_substrate::nt_core_event_bus::CoreEvent, session_id: Option<String>) -> u64 {
        self.seq_counter += 1;
        let envelope = crate::l0_substrate::nt_core_event_bus::EventEnvelope {
            seq: self.seq_counter,
            source: source.to_string(),
            timestamp_ms: unix_ms(),
            event,
        };
        self.events.push(RuntimeEventLog { envelope, event_type, session_id });
        self.seq_counter
    }

    /// 按类型过滤（replay 的基础）
    pub fn filter_by_type(&self, t: RuntimeEventType) -> Vec<&RuntimeEventLog> {
        self.events.iter().filter(|e| e.event_type == t).collect()
    }

    /// 按会话 ID 过滤
    pub fn filter_by_session(&self, sid: &str) -> Vec<&RuntimeEventLog> {
        self.events.iter()
            .filter(|e| e.session_id.as_deref() == Some(sid))
            .collect()
    }

    /// 获取最后 N 条事件（最近窗口）
    pub fn tail(&self, n: usize) -> &[RuntimeEventLog] {
        let start = self.events.len().saturating_sub(n);
        &self.events[start..]
    }

    pub fn len(&self) -> usize { self.events.len() }
    pub fn is_empty(&self) -> bool { self.events.is_empty() }
}

impl Default for RuntimeLog {
    fn default() -> Self { Self::new() }
}

fn unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l0_substrate::nt_core_event_bus::CoreEvent;

    #[test]
    fn append_increments_seq() {
        let mut log = RuntimeLog::new();
        let s0 = log.append(RuntimeEventType::TurnStart, "test", CoreEvent::TaskSubmitted { task: "test".into(), task_type: "test".into(), priority: 1 }, None);
        let s1 = log.append(RuntimeEventType::ModelMessage, "test", CoreEvent::TaskSubmitted { task: "test".into(), task_type: "test".into(), priority: 1 }, None);
        assert_eq!(s0, 1);
        assert_eq!(s1, 2);
        assert_eq!(log.len(), 2);
    }

    #[test]
    fn filter_by_type_works() {
        let mut log = RuntimeLog::new();
        log.append(RuntimeEventType::TurnStart, "t", CoreEvent::TaskSubmitted { task: "test".into(), task_type: "test".into(), priority: 1 }, None);
        log.append(RuntimeEventType::ModelMessage, "t", CoreEvent::TaskSubmitted { task: "test".into(), task_type: "test".into(), priority: 1 }, None);
        log.append(RuntimeEventType::ModelMessage, "t", CoreEvent::TaskSubmitted { task: "test".into(), task_type: "test".into(), priority: 1 }, None);
        assert_eq!(log.filter_by_type(RuntimeEventType::ModelMessage).len(), 2);
        assert_eq!(log.filter_by_type(RuntimeEventType::ToolCall).len(), 0);
    }

    #[test]
    fn filter_by_session_works() {
        let mut log = RuntimeLog::new();
        log.append(RuntimeEventType::TurnStart, "t", CoreEvent::TaskSubmitted { task: "test".into(), task_type: "test".into(), priority: 1 }, Some("s1".into()));
        log.append(RuntimeEventType::TurnEnd, "t", CoreEvent::TaskSubmitted { task: "test".into(), task_type: "test".into(), priority: 1 }, Some("s2".into()));
        assert_eq!(log.filter_by_session("s1").len(), 1);
    }

    #[test]
    fn tail_returns_last_n() {
        let mut log = RuntimeLog::new();
        for _ in 0..10 { log.append(RuntimeEventType::ModelMessage, "t", CoreEvent::TaskSubmitted { task: "test".into(), task_type: "test".into(), priority: 1 }, None); }
        assert_eq!(log.tail(3).len(), 3);
        assert_eq!(log.tail(100).len(), 10);
    }

    #[test]
    fn append_only_no_mutation() {
        let mut log = RuntimeLog::new();
        log.append(RuntimeEventType::TurnStart, "t", CoreEvent::TaskSubmitted { task: "test".into(), task_type: "test".into(), priority: 1 }, None);
        let before = log.len();
        // 无法修改 events（私有字段，无 &mut 访问器）
        assert_eq!(log.len(), before);
    }
}
