//! Ephemeral Workspace — 临时工作区（layerfs 熔炼）。
//!
//! 每个 turn 获得 ephemeral workspace；commit 后成为 immutable Commit。
//! 不变量：workspace 未 commit 前不持久化；commit 后不可修改。

use crate::l1_action::nt_action_facade::{CheckpointId, LayerStack};

/// 工作区状态
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceState {
    Ephemeral, // 临时（未 commit）
    Committed, // 已 commit（不可变）
    Discarded, // 已丢弃
}

/// 临时工作区
#[derive(Debug)]
pub struct EphemeralWorkspace {
    pub id: String,
    pub branch: String,
    pub state: WorkspaceState,
    pub mutations: Vec<WorkspaceMutation>,
    pub stack: LayerStack,
}

#[derive(Debug, Clone)]
pub struct WorkspaceMutation {
    pub path: String,
    pub old_hash: Option<String>,
    pub new_hash: Option<String>,
}

impl EphemeralWorkspace {
    /// 从已有 LayerStack 创建临时工作区（fork 零拷贝，新分支 `workspace-{id}`）
    pub fn new(id: &str, mut stack: LayerStack, base_branch: &str) -> Self {
        let branch = format!("workspace-{}", id);
        stack.fork(base_branch, &branch);
        Self {
            id: id.into(),
            branch,
            state: WorkspaceState::Ephemeral,
            mutations: Vec::new(),
            stack,
        }
    }

    /// 记录变更（不立即持久化；仅 Ephemeral 态接受）
    pub fn record_mutation(&mut self, path: &str, old: Option<String>, new: Option<String>) {
        if self.state != WorkspaceState::Ephemeral {
            return;
        }
        self.mutations.push(WorkspaceMutation {
            path: path.into(),
            old_hash: old,
            new_hash: new,
        });
    }

    /// 提交（变为 immutable Commit）
    pub fn commit(&mut self, label: &str) -> Option<CheckpointId> {
        if self.state != WorkspaceState::Ephemeral {
            return None;
        }
        let content = format!("{} mutations", self.mutations.len());
        let id = self.stack.commit(&self.branch, content.as_bytes(), label)?;
        self.state = WorkspaceState::Committed;
        Some(id)
    }

    /// 丢弃（不提交）
    pub fn discard(&mut self) {
        self.state = WorkspaceState::Discarded;
    }

    /// 是否已提交
    pub fn is_committed(&self) -> bool {
        self.state == WorkspaceState::Committed
    }

    /// 变更数
    pub fn mutation_count(&self) -> usize {
        self.mutations.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_workspace_is_ephemeral() {
        let stack = LayerStack::new("main");
        let ws = EphemeralWorkspace::new("w1", stack, "main");
        assert_eq!(ws.state, WorkspaceState::Ephemeral);
        assert!(!ws.is_committed());
    }

    #[test]
    fn record_mutation_increases_count() {
        let stack = LayerStack::new("main");
        let mut ws = EphemeralWorkspace::new("w1", stack, "main");
        ws.record_mutation("a.rs", None, Some("new".into()));
        assert_eq!(ws.mutation_count(), 1);
    }

    #[test]
    fn commit_makes_immutable() {
        let stack = LayerStack::new("main");
        let mut ws = EphemeralWorkspace::new("w1", stack, "main");
        ws.record_mutation("a.rs", None, Some("new".into()));
        let id = ws.commit("v1");
        assert!(id.is_some());
        assert!(ws.is_committed());
    }

    #[test]
    fn commit_twice_returns_none() {
        let stack = LayerStack::new("main");
        let mut ws = EphemeralWorkspace::new("w1", stack, "main");
        ws.commit("v1");
        assert!(ws.commit("v2").is_none());
    }

    #[test]
    fn discard_prevents_commit() {
        let stack = LayerStack::new("main");
        let mut ws = EphemeralWorkspace::new("w1", stack, "main");
        ws.discard();
        assert!(ws.commit("v1").is_none());
    }

    #[test]
    fn record_after_commit_ignored() {
        let stack = LayerStack::new("main");
        let mut ws = EphemeralWorkspace::new("w1", stack, "main");
        ws.commit("v1");
        ws.record_mutation("b.rs", None, Some("new".into()));
        assert_eq!(ws.mutation_count(), 0);
    }

    #[test]
    fn discard_sets_discarded_state() {
        let stack = LayerStack::new("main");
        let mut ws = EphemeralWorkspace::new("w1", stack, "main");
        ws.discard();
        assert_eq!(ws.state, WorkspaceState::Discarded);
        assert!(!ws.is_committed());
    }
}
