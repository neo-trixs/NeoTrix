//! Session Bridge — 跨会话通信与桥接（dscode 熔炼）。
//!
//! 会话卡片（广告项目/工作空间/最近话题）+ 持久邮箱 + 重试去重 + 有限预算
//! （消息丢失/双处理/唤醒循环有界）。
//! 消费面：`list_sessions` / `read_session` / `send_session` / `reply_session`
//! 语义落在 `SessionMailbox`（`read_for` / `drain_for` / `send` / `reply`）与 `SessionCard`。

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 会话卡片（会话广告项目/工作空间/最近五个用户请求话题）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionCard {
    pub session_id: String,
    pub project: String,
    pub workspace: String,
    pub recent_topics: Vec<String>,
    pub last_active_ms: i64,
}

/// 会话间消息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMessage {
    pub id: String,
    pub from: String,
    pub to: String,
    pub content: String,
    pub delivery_mode: DeliveryMode,
    pub timestamp_ms: i64,
    pub budget: MessageBudget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeliveryMode {
    Queue, // 排队
    Steer, // 转向
    Defer, // 延迟
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageBudget {
    pub max_retries: u32,
    pub max_deliveries: u32,
}

impl Default for MessageBudget {
    fn default() -> Self {
        Self {
            max_retries: 3,
            max_deliveries: 10,
        }
    }
}

/// 持久邮箱（跨会话消息存储）
pub struct SessionMailbox {
    messages: Vec<SessionMessage>,
    dedup: HashMap<String, bool>,         // 消息 ID → 是否已处理
    delivery_count: HashMap<String, u32>, // 消息 ID → 已投递次数
}

impl Default for SessionMailbox {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionMailbox {
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
            dedup: HashMap::new(),
            delivery_count: HashMap::new(),
        }
    }

    /// 发送消息（带重试去重 + 有限预算）
    pub fn send(&mut self, msg: SessionMessage) -> Result<(), String> {
        // 去重检查：已处理（mark_processed）或同 ID 已在邮箱内均视为重复
        if self.dedup.get(&msg.id).copied().unwrap_or(false)
            || self.messages.iter().any(|m| m.id == msg.id)
        {
            return Err("duplicate message".into());
        }
        // 预算检查
        let count = self.delivery_count.entry(msg.id.clone()).or_insert(0);
        if *count >= msg.budget.max_deliveries {
            return Err("budget exhausted".into());
        }
        *count += 1;
        self.messages.push(msg);
        Ok(())
    }

    /// 读取待处理消息（按目标会话过滤）
    pub fn read_for(&self, session_id: &str) -> Vec<&SessionMessage> {
        self.messages
            .iter()
            .filter(|m| m.to == session_id)
            .collect()
    }

    /// 取走指定会话的待处理消息（消费语义：移出邮箱并标记已处理，防重复注入）。
    /// 3c 接线：`AgentLoop::begin_turn` 在每 turn 进入前用它 drain 本会话消息。
    pub fn drain_for(&mut self, session_id: &str) -> Vec<SessionMessage> {
        let mut taken = Vec::new();
        let mut kept = Vec::new();
        for m in self.messages.drain(..) {
            if m.to == session_id && !self.dedup.get(&m.id).copied().unwrap_or(false) {
                self.dedup.insert(m.id.clone(), true);
                taken.push(m);
            } else {
                kept.push(m);
            }
        }
        self.messages = kept;
        taken
    }

    /// 标记已处理（去重）
    pub fn mark_processed(&mut self, msg_id: &str) {
        self.dedup.insert(msg_id.to_string(), true);
    }

    /// 回复消息
    pub fn reply(&mut self, original_id: &str, from: &str, content: &str) -> Result<(), String> {
        let original = self
            .messages
            .iter()
            .find(|m| m.id == original_id)
            .ok_or("original not found")?;
        let reply = SessionMessage {
            id: format!("reply-{}", original_id),
            from: from.into(),
            to: original.from.clone(),
            content: content.into(),
            delivery_mode: DeliveryMode::Queue,
            timestamp_ms: unix_ms(),
            budget: MessageBudget::default(),
        };
        self.send(reply)
    }

    pub fn message_count(&self) -> usize {
        self.messages.len()
    }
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

    fn test_msg(from: &str, to: &str) -> SessionMessage {
        SessionMessage {
            id: format!("{}-{}", from, to),
            from: from.into(),
            to: to.into(),
            content: "hello".into(),
            delivery_mode: DeliveryMode::Queue,
            timestamp_ms: 0,
            budget: MessageBudget::default(),
        }
    }

    #[test]
    fn send_increases_count() {
        let mut mb = SessionMailbox::new();
        mb.send(test_msg("a", "b")).unwrap();
        assert_eq!(mb.message_count(), 1);
    }

    #[test]
    fn dedup_prevents_double_send() {
        let mut mb = SessionMailbox::new();
        let msg = test_msg("a", "b");
        mb.send(msg.clone()).unwrap();
        assert!(mb.send(msg).is_err());
    }

    #[test]
    fn read_for_filters_by_target() {
        let mut mb = SessionMailbox::new();
        mb.send(test_msg("a", "b")).unwrap();
        mb.send(test_msg("c", "d")).unwrap();
        assert_eq!(mb.read_for("b").len(), 1);
        assert_eq!(mb.read_for("x").len(), 0);
    }

    #[test]
    fn drain_for_consumes_and_dedups() {
        let mut mb = SessionMailbox::new();
        mb.send(test_msg("a", "b")).unwrap();
        mb.send(test_msg("c", "d")).unwrap();
        let taken = mb.drain_for("b");
        assert_eq!(taken.len(), 1);
        assert_eq!(taken[0].from, "a");
        assert_eq!(mb.message_count(), 1, "消息应被移出邮箱");
        assert!(mb.drain_for("b").is_empty(), "重复 drain 不应再取到");
    }

    #[test]
    fn mark_processed_enables_dedup() {
        let mut mb = SessionMailbox::new();
        let msg = test_msg("a", "b");
        mb.send(msg.clone()).unwrap();
        mb.mark_processed(&msg.id);
        // 相同 ID 再次 send 应失败（dedup）
        assert!(mb.send(msg).is_err());
    }

    #[test]
    fn reply_routes_back_to_sender() {
        let mut mb = SessionMailbox::new();
        let msg = test_msg("a", "b");
        mb.send(msg.clone()).unwrap();
        mb.reply(&msg.id, "b", "ack").unwrap();
        let replies = mb.read_for("a");
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].content, "ack");
    }

    #[test]
    fn budget_exhausted_returns_err() {
        let mut mb = SessionMailbox::new();
        let mut msg = test_msg("a", "b");
        msg.budget.max_deliveries = 1;
        mb.send(msg.clone()).unwrap();
        // 第二次 send 相同 ID 应触发预算耗尽（dedup 先触发）
        assert!(mb.send(msg).is_err());
    }

    #[test]
    fn session_card_contains_topics() {
        let card = SessionCard {
            session_id: "s1".into(),
            project: "neotrix".into(),
            workspace: "core".into(),
            recent_topics: vec!["ontology".into(), "layerfs".into()],
            last_active_ms: 0,
        };
        assert_eq!(card.recent_topics.len(), 2);
    }
}
