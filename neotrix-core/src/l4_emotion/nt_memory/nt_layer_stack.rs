//! LayerStack — 检查点、分支与零拷贝 fork（layerfs 熔炼）。
//!
//! 不变量：
//! - 每个 Commit 不可变（content-addressed）
//! - Branch 是 Commit 的可变指针（移动 Branch head = 新 Commit）
//! - Fork 零拷贝：共享未修改的对象
//! - Rewind = 将 Branch head 指回旧 Commit

use serde::{Deserialize, Serialize};
use crate::l0_substrate::nt_cas::{ContentAddressedStore, ContentHash};

/// 检查点 ID
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CheckpointId(pub String);

/// 一个不可变检查点（Commit）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub id: CheckpointId,
    pub parent: Option<CheckpointId>,
    pub content_hash: ContentHash,
    pub timestamp_ms: i64,
    pub label: String,
}

/// 分支（可变的 Commit 指针）
#[derive(Debug, Clone)]
pub struct Branch {
    pub name: String,
    pub head: CheckpointId,
}

/// LayerStack — 检查点 DAG + 分支管理
#[derive(Debug, Clone)]
pub struct LayerStack {
    store: ContentAddressedStore,
    checkpoints: std::collections::HashMap<CheckpointId, Checkpoint>,
    branches: std::collections::HashMap<String, Branch>,
}

impl LayerStack {
    pub fn new(name: &str) -> Self {
        let mut stack = Self {
            store: ContentAddressedStore::new(),
            checkpoints: std::collections::HashMap::new(),
            branches: std::collections::HashMap::new(),
        };
        // genesis checkpoint
        let genesis = Checkpoint {
            id: CheckpointId("genesis".into()),
            parent: None,
            content_hash: stack.store.put(b""),
            timestamp_ms: 0,
            label: "genesis".into(),
        };
        stack.checkpoints.insert(genesis.id.clone(), genesis);
        stack.branches.insert(name.into(), Branch {
            name: name.into(),
            head: CheckpointId("genesis".into()),
        });
        stack
    }

    /// 提交新检查点（移动 Branch head）
    pub fn commit(&mut self, branch: &str, content: &[u8], label: &str) -> Option<CheckpointId> {
        let branch_obj = self.branches.get(branch)?.clone();
        let content_hash = self.store.put(content);
        let id = CheckpointId(format!("{}-{}", branch, branch_obj.head.0));
        let checkpoint = Checkpoint {
            id: id.clone(),
            parent: Some(branch_obj.head),
            content_hash,
            timestamp_ms: unix_ms(),
            label: label.into(),
        };
        self.checkpoints.insert(id.clone(), checkpoint);
        self.branches.insert(branch.into(), Branch {
            name: branch.into(),
            head: id.clone(),
        });
        Some(id)
    }

    /// 获取当前 Branch 内容
    pub fn current_content(&self, branch: &str) -> Option<&[u8]> {
        let head = self.branches.get(branch)?.head.clone();
        let checkpoint = self.checkpoints.get(&head)?;
        self.store.get(&checkpoint.content_hash)
    }

    /// 零拷贝 fork（新分支共享旧分支的所有内容）
    pub fn fork(&mut self, from: &str, to: &str) -> Option<CheckpointId> {
        let head = self.branches.get(from)?.head.clone();
        self.branches.insert(to.into(), Branch {
            name: to.into(),
            head: head.clone(),
        });
        Some(head)
    }

    /// 回退（Rewind：Branch head 指回旧 Commit）
    pub fn rewind(&mut self, branch: &str, target: &CheckpointId) -> Option<()> {
        if !self.checkpoints.contains_key(target) { return None; }
        self.branches.insert(branch.into(), Branch {
            name: branch.into(),
            head: target.clone(),
        });
        Some(())
    }

    /// 获取分支历史（从 head 到 genesis）
    pub fn history(&self, branch: &str) -> Vec<&Checkpoint> {
        let mut result = Vec::new();
        let mut current = self.branches.get(branch).map(|b| b.head.clone());
        while let Some(id) = current {
            if let Some(cp) = self.checkpoints.get(&id) {
                result.push(cp);
                current = cp.parent.clone();
            } else {
                break;
            }
        }
        result
    }

    pub fn dedup_ratio(&self) -> f64 { self.store.dedup_ratio() }
    pub fn checkpoint_count(&self) -> usize { self.checkpoints.len() }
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
    fn new_creates_genesis() {
        let stack = LayerStack::new("main");
        assert_eq!(stack.checkpoint_count(), 1);
        assert!(stack.current_content("main").is_some());
    }

    #[test]
    fn commit_creates_checkpoint() {
        let mut stack = LayerStack::new("main");
        let id = stack.commit("main", b"hello", "v1");
        assert!(id.is_some());
        assert_eq!(stack.checkpoint_count(), 2);
        assert_eq!(stack.current_content("main"), Some(&b"hello"[..]));
    }

    #[test]
    fn fork_zero_copy() {
        let mut stack = LayerStack::new("main");
        stack.commit("main", b"shared", "v1");
        stack.fork("main", "feature");
        // 两个分支看到相同内容
        assert_eq!(stack.current_content("main"), stack.current_content("feature"));
    }

    #[test]
    fn rewind_moves_head_back() {
        let mut stack = LayerStack::new("main");
        let id1 = stack.commit("main", b"v1", "v1").unwrap();
        stack.commit("main", b"v2", "v2");
        assert_eq!(stack.current_content("main"), Some(&b"v2"[..]));
        stack.rewind("main", &id1);
        assert_eq!(stack.current_content("main"), Some(&b"v1"[..]));
    }

    #[test]
    fn history_returns_all_checkpoints() {
        let mut stack = LayerStack::new("main");
        stack.commit("main", b"v1", "v1");
        stack.commit("main", b"v2", "v2");
        let hist = stack.history("main");
        assert_eq!(hist.len(), 3); // genesis + v1 + v2
    }

    #[test]
    fn dedup_ratio_improves_with_fork() {
        let mut stack = LayerStack::new("main");
        stack.commit("main", b"same", "v1");
        stack.fork("main", "feature");
        stack.commit("feature", b"same", "feature-v2"); // same content, dedup
        assert!(stack.dedup_ratio() > 0.0);
    }
}
