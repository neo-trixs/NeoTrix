//! Goal State Machine — 长时跨度目标状态机（loopx 熔炼）。
//!
//! 五问：objective → next → human judgment → evidence → continuation
//! 不变量：Goal 一旦创建不可删除（只能完成/失败）

use serde::{Deserialize, Serialize};

/// 目标状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalState {
    Active,
    WaitingForHuman,
    Blocked,
    Completed,
    Failed,
}

impl GoalState {
    /// 稳定的文本名（CLI 输出与 JSON 共用，避免依赖 `Debug` 拼写）。
    pub fn as_str(&self) -> &'static str {
        match self {
            GoalState::Active => "active",
            GoalState::WaitingForHuman => "waiting-for-human",
            GoalState::Blocked => "blocked",
            GoalState::Completed => "completed",
            GoalState::Failed => "failed",
        }
    }
}

/// 目标（loopx Goal 对位）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Goal {
    pub id: String,
    pub objective: String,
    pub scope: String,
    pub state: GoalState,
    pub todos: Vec<Todo>,
    pub gates: Vec<Gate>,
    pub evidence: Vec<Evidence>,
    pub quota: Quota,
    pub created_at_ms: i64,
    /// 负责人/所属会话。`serde(default)` 让 2026-10-28 之前无此字段的
    /// 持久化文件仍可读（当时无持久化，保留默认是防未来迁移断裂）。
    #[serde(default)]
    pub owner: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Todo {
    pub id: String,
    pub description: String,
    pub done: bool,
    pub owner: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gate {
    pub id: String,
    pub description: String,
    pub resolved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    pub id: String,
    pub content: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Quota {
    pub max_turns: u32,
    pub used_turns: u32,
    pub max_cost_usd: f64,
    pub used_cost_usd: f64,
}

impl Goal {
    pub fn new(id: &str, objective: &str, scope: &str) -> Self {
        Self {
            id: id.into(),
            objective: objective.into(),
            scope: scope.into(),
            state: GoalState::Active,
            todos: Vec::new(),
            gates: Vec::new(),
            evidence: Vec::new(),
            quota: Quota {
                max_turns: 100,
                used_turns: 0,
                max_cost_usd: 10.0,
                used_cost_usd: 0.0,
            },
            created_at_ms: unix_ms(),
            owner: None,
        }
    }

    /// 设置负责人（不校验内容，调用方负责语义）。
    pub fn set_owner(&mut self, owner: &str) {
        self.owner = Some(owner.to_string());
    }

    /// 是否应继续（quota should-run）
    pub fn should_run(&self) -> bool {
        self.state == GoalState::Active
            && self.quota.used_turns < self.quota.max_turns
            && self.quota.used_cost_usd < self.quota.max_cost_usd
    }

    /// 添加 todo
    pub fn add_todo(&mut self, desc: &str) {
        self.todos.push(Todo {
            id: format!("todo-{}", self.todos.len()),
            description: desc.into(),
            done: false,
            owner: None,
        });
    }

    /// 完成 todo
    pub fn complete_todo(&mut self, id: &str) -> Option<()> {
        let todo = self.todos.iter_mut().find(|t| t.id == id)?;
        todo.done = true;
        Some(())
    }

    /// 所有 todo 完成？
    pub fn all_todos_done(&self) -> bool {
        !self.todos.is_empty() && self.todos.iter().all(|t| t.done)
    }

    /// 添加人工门
    pub fn add_gate(&mut self, desc: &str) {
        self.gates.push(Gate {
            id: format!("gate-{}", self.gates.len()),
            description: desc.into(),
            resolved: false,
        });
    }

    /// 解决门
    pub fn resolve_gate(&mut self, id: &str) -> Option<()> {
        let gate = self.gates.iter_mut().find(|g| g.id == id)?;
        gate.resolved = true;
        Some(())
    }

    /// 是否等待人工（有未解决的门）
    pub fn waiting_for_human(&self) -> bool {
        self.gates.iter().any(|g| !g.resolved)
    }

    /// 使用一轮
    pub fn consume_turn(&mut self, cost_usd: f64) {
        self.quota.used_turns += 1;
        self.quota.used_cost_usd += cost_usd;
    }

    /// 完成目标
    pub fn complete(&mut self) {
        if self.all_todos_done() && !self.waiting_for_human() {
            self.state = GoalState::Completed;
        }
    }

    /// 阻塞
    pub fn block(&mut self, reason: &str) {
        self.state = GoalState::Blocked;
        self.evidence.push(Evidence {
            id: format!("ev-{}", self.evidence.len()),
            content: format!("blocked: {}", reason),
            source: "goal".into(),
        });
    }

    /// 状态摘要（loopx status 对位）
    pub fn status(&self) -> String {
        format!(
            "Goal[{}] state={:?} todos={}/{} gates={}/{} turns={}/{} cost=${:.2}/${:.2}",
            self.id, self.state,
            self.todos.iter().filter(|t| t.done).count(),
            self.todos.len(),
            self.gates.iter().filter(|g| g.resolved).count(),
            self.gates.len(),
            self.quota.used_turns, self.quota.max_turns,
            self.quota.used_cost_usd, self.quota.max_cost_usd,
        )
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

    #[test]
    fn new_goal_is_active() {
        let g = Goal::new("g1", "test", "scope");
        assert_eq!(g.state, GoalState::Active);
        assert!(g.should_run());
    }

    #[test]
    fn should_run_false_when_quota_exhausted() {
        let mut g = Goal::new("g1", "test", "scope");
        g.quota.used_turns = 100;
        assert!(!g.should_run());
    }

    #[test]
    fn should_run_false_when_blocked() {
        let mut g = Goal::new("g1", "test", "scope");
        g.state = GoalState::Blocked;
        assert!(!g.should_run());
    }

    #[test]
    fn all_todos_done_requires_non_empty() {
        let mut g = Goal::new("g1", "test", "scope");
        assert!(!g.all_todos_done());
        g.add_todo("a");
        g.complete_todo("todo-0");
        assert!(g.all_todos_done());
    }

    #[test]
    fn waiting_for_human_true_with_unresolved_gate() {
        let mut g = Goal::new("g1", "test", "scope");
        g.add_gate("approve");
        assert!(g.waiting_for_human());
        g.resolve_gate("gate-0");
        assert!(!g.waiting_for_human());
    }

    #[test]
    fn complete_requires_all_done_and_no_gates() {
        let mut g = Goal::new("g1", "test", "scope");
        g.add_todo("a");
        g.complete_todo("todo-0");
        g.add_gate("approve");
        g.complete();
        assert_ne!(g.state, GoalState::Completed);
        g.resolve_gate("gate-0");
        g.complete();
        assert_eq!(g.state, GoalState::Completed);
    }

    #[test]
    fn block_adds_evidence() {
        let mut g = Goal::new("g1", "test", "scope");
        g.block("quota exceeded");
        assert_eq!(g.state, GoalState::Blocked);
        assert_eq!(g.evidence.len(), 1);
    }

    #[test]
    fn status_contains_key_fields() {
        let g = Goal::new("g1", "my objective", "my scope");
        let s = g.status();
        assert!(s.contains("Active"));
        assert!(s.contains("todos"));
        assert!(s.contains("gates"));
        assert!(s.contains("turns"));
    }

    #[test]
    fn consume_turn_tracks_usage() {
        let mut g = Goal::new("g1", "test", "scope");
        g.consume_turn(0.5);
        assert_eq!(g.quota.used_turns, 1);
        assert_eq!(g.quota.used_cost_usd, 0.5);
    }

    /// 持久化的前提：状态机必须能字节级往返。
    ///
    /// 判据：`used_turns` 与 `state` 经 serde 往返后不丢；`owner` 缺省可读。
    /// 这条是 CLI `goal start` 之后 kill -9 重启仍能读到同一 goal 的最小证据。
    #[test]
    fn serde_round_trip_preserves_progress() {
        let mut g = Goal::new("g1", "objective", "scope");
        g.add_todo("first");
        g.add_gate("approve");
        g.consume_turn(0.25);
        g.set_owner("window-a");
        g.block("waiting on approval");

        let encoded = serde_json::to_string(&g);
        assert!(encoded.is_ok(), "serialize must succeed: {encoded:?}");
        let encoded = encoded.unwrap_or_default();
        assert!(!encoded.is_empty());

        let decoded: Option<Goal> = serde_json::from_str(&encoded).ok();
        assert!(decoded.is_some(), "deserialize must succeed");
        if let Some(back) = decoded {
            assert_eq!(back.quota.used_turns, 1, "used_turns must survive");
            assert_eq!(back.quota.used_cost_usd, 0.25);
            assert_eq!(back.state, GoalState::Blocked);
            assert_eq!(back.todos.len(), 1);
            assert_eq!(back.gates.len(), 1);
            assert_eq!(back.owner.as_deref(), Some("window-a"));
        }
    }

    /// 旧文件兼容：没有 `owner` 字段的 JSON 仍然可读（`serde(default)`）。
    #[test]
    fn legacy_payload_without_owner_decodes() {
        let payload = r#"{
            "id": "g-old",
            "objective": "o",
            "scope": "s",
            "state": "Active",
            "todos": [],
            "gates": [],
            "evidence": [],
            "quota": {"max_turns": 10, "used_turns": 3, "max_cost_usd": 1.0, "used_cost_usd": 0.0},
            "created_at_ms": 0
        }"#;
        let decoded: Option<Goal> = serde_json::from_str(payload).ok();
        assert!(decoded.is_some(), "payload without owner must decode");
        if let Some(g) = decoded {
            assert_eq!(g.quota.used_turns, 3);
            assert!(g.owner.is_none());
        }
    }

    #[test]
    fn goal_state_text_names_are_stable() {
        assert_eq!(GoalState::Active.as_str(), "active");
        assert_eq!(GoalState::WaitingForHuman.as_str(), "waiting-for-human");
        assert_eq!(GoalState::Blocked.as_str(), "blocked");
        assert_eq!(GoalState::Completed.as_str(), "completed");
        assert_eq!(GoalState::Failed.as_str(), "failed");
    }
}
