//! Task DAG - Dependency-aware task orchestration
//! 
//! 吸收自 https://github.com/tutti-os/tutti (2026-10-27)
//! 用于替代 flat task list，支持并行 + 依赖 + 优先级

use std::collections::{HashMap, HashSet, VecDeque};
use serde::{Deserialize, Serialize};

/// Task ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TaskId(pub u64);

/// Task node in DAG
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskNode {
    pub id: TaskId,
    pub title: String,
    pub description: Option<String>,
    pub depends_on: Vec<TaskId>,    // 前置依赖
    pub blocks: Vec<TaskId>,         // 后继任务
    pub priority: u8,                 // 0-255, higher = more urgent
    pub estimated_steps: u32,
    pub completed: bool,
}

/// Cycle detection error
#[derive(Debug)]
pub struct CycleDetected(pub Vec<TaskId>);

/// Task DAG
#[derive(Debug)]
pub struct TaskDAG {
    nodes: HashMap<TaskId, TaskNode>,
}

impl TaskDAG {
    pub fn new() -> Self {
        TaskDAG {
            nodes: HashMap::new(),
        }
    }

    /// Add task node
    pub fn add_task(&mut self, task: TaskNode) -> Result<(), String> {
        if self.nodes.contains_key(&task.id) {
            return Err(format!("Task {} already exists", task.id.0));
        }
        self.nodes.insert(task.id, task);
        Ok(())
    }

    /// Detect cycles using DFS
    pub fn is_cyclic(&self) -> bool {
        let mut visited = HashSet::new();
        let mut rec_stack = HashSet::new();

        for node_id in self.nodes.keys() {
            if self.dfs_cycle(*node_id, &mut visited, &mut rec_stack) {
                return true;
            }
        }
        false
    }

    fn dfs_cycle(
        &self,
        node_id: TaskId,
        visited: &mut HashSet<TaskId>,
        rec_stack: &mut HashSet<TaskId>,
    ) -> bool {
        if rec_stack.contains(&node_id) {
            return true; // Cycle found
        }
        if visited.contains(&node_id) {
            return false;
        }

        visited.insert(node_id);
        rec_stack.insert(node_id);

        if let Some(node) = self.nodes.get(&node_id) {
            for &dep_id in &node.depends_on {
                if self.dfs_cycle(dep_id, visited, rec_stack) {
                    return true;
                }
            }
        }

        rec_stack.remove(&node_id);
        false
    }

    /// Topological sort (Kahn's algorithm)
    pub fn topological_sort(&self) -> Result<Vec<TaskId>, CycleDetected> {
        if self.is_cyclic() {
            return Err(CycleDetected(vec![])); // TODO: return actual cycle path
        }

        let mut in_degree = HashMap::new();
        for node_id in self.nodes.keys() {
            in_degree.insert(*node_id, 0);
        }

        for node in self.nodes.values() {
            for &dep_id in &node.depends_on {
                *in_degree.get_mut(&dep_id).unwrap_or(&mut 0) += 1;
            }
        }

        let mut queue = VecDeque::new();
        for (node_id, degree) in &in_degree {
            if *degree == 0 {
                queue.push_back(*node_id);
            }
        }

        let mut result = Vec::new();
        while let Some(node_id) = queue.pop_front() {
            result.push(node_id);
            if let Some(node) = self.nodes.get(&node_id) {
                for &block_id in &node.blocks {
                    let degree = in_degree.get_mut(&block_id).unwrap();
                    *degree -= 1;
                    if *degree == 0 {
                        queue.push_back(block_id);
                    }
                }
            }
        }

        Ok(result)
    }

    /// Get ready tasks (all dependencies completed)
    pub fn ready_tasks(&self, completed: &HashSet<TaskId>) -> Vec<TaskId> {
        self.nodes
            .values()
            .filter(|node| {
                !completed.contains(&node.id)
                    && node.depends_on.iter().all(|dep| completed.contains(dep))
            })
            .map(|node| node.id)
            .collect()
    }

    /// Mark task completed
    pub fn mark_completed(&mut self, task_id: TaskId) -> Result<(), String> {
        if let Some(node) = self.nodes.get_mut(&task_id) {
            node.completed = true;
            Ok(())
        } else {
            Err(format!("Task {} not found", task_id.0))
        }
    }

    /// Get task by id
    pub fn get(&self, id: TaskId) -> Option<&TaskNode> {
        self.nodes.get(&id)
    }

    /// List all tasks
    pub fn list(&self) -> Vec<&TaskNode> {
        self.nodes.values().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_topological_sort() {
        let mut dag = TaskDAG::new();
        let t1 = TaskNode {
            id: TaskId(1),
            title: "Task 1".into(),
            description: None,
            depends_on: vec![],
            blocks: vec![TaskId(2)],
            priority: 10,
            estimated_steps: 5,
            completed: false,
        };
        let t2 = TaskNode {
            id: TaskId(2),
            title: "Task 2".into(),
            description: None,
            depends_on: vec![TaskId(1)],
            blocks: vec![],
            priority: 5,
            estimated_steps: 3,
            completed: false,
        };
        dag.add_task(t1).ok();
        dag.add_task(t2).ok();
        let sort = dag.topological_sort().unwrap();
        assert_eq!(sort[0], TaskId(1));
        assert_eq!(sort[1], TaskId(2));
    }

    #[test]
    fn test_cycle_detection() {
        let mut dag = TaskDAG::new();
        let t1 = TaskNode {
            id: TaskId(1),
            title: "Task 1".into(),
            description: None,
            depends_on: vec![TaskId(2)],
            blocks: vec![],
            priority: 10,
            estimated_steps: 5,
            completed: false,
        };
        let t2 = TaskNode {
            id: TaskId(2),
            title: "Task 2".into(),
            description: None,
            depends_on: vec![TaskId(1)],
            blocks: vec![],
            priority: 5,
            estimated_steps: 3,
            completed: false,
        };
        dag.add_task(t1).ok();
        dag.add_task(t2).ok();
        assert!(dag.is_cyclic());
    }

    #[test]
    fn test_ready_tasks() {
        let mut dag = TaskDAG::new();
        dag.add_task(TaskNode {
            id: TaskId(1),
            title: "T1".into(),
            description: None,
            depends_on: vec![],
            blocks: vec![],
            priority: 10,
            estimated_steps: 1,
            completed: false,
        }).ok();
        dag.add_task(TaskNode {
            id: TaskId(2),
            title: "T2".into(),
            description: None,
            depends_on: vec![TaskId(1)],
            blocks: vec![],
            priority: 5,
            estimated_steps: 1,
            completed: false,
        }).ok();

        let mut completed = HashSet::new();
        let ready = dag.ready_tasks(&completed);
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0], TaskId(1));

        completed.insert(TaskId(1));
        let ready = dag.ready_tasks(&completed);
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0], TaskId(2));
    }
}
