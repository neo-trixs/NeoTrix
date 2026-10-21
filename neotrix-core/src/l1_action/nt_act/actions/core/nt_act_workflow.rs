//! Workflow Engine — 任务编排引擎
//!
//! 吸收 KB 经验:
//! - DAG (有向无环图) 任务编排
//! - 条件分支/并行执行
//! - 错误恢复/重试
//! - 任务依赖管理
//! - 进度追踪

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

/// 工作流引擎
pub struct WorkflowEngine {
    workflows: HashMap<String, Workflow>,
    running: HashMap<String, WorkflowInstance>,
    task_executors: HashMap<String, Box<dyn TaskExecutor>>,
    stats: WorkflowStats,
}

/// 工作流定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workflow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tasks: Vec<TaskDefinition>,
    pub edges: Vec<TaskEdge>,
    pub config: WorkflowConfig,
}

/// 工作流配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowConfig {
    pub max_parallel: usize,
    pub timeout: Option<u64>,
    pub retry_policy: RetryPolicy,
    pub error_handling: ErrorHandling,
}

impl Default for WorkflowConfig {
    fn default() -> Self {
        Self {
            max_parallel: 4,
            timeout: Some(3600), // 1 hour
            retry_policy: RetryPolicy::default(),
            error_handling: ErrorHandling::FailFast,
        }
    }
}

/// 重试策略
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetryPolicy {
    pub max_retries: u32,
    pub backoff_ms: u64,
    pub exponential: bool,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: 3,
            backoff_ms: 1000,
            exponential: true,
        }
    }
}

/// 错误处理
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorHandling {
    FailFast,
    SkipAndContinue,
    RetryThenFail,
    Custom(String),
}

/// 任务定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskDefinition {
    pub id: String,
    pub name: String,
    pub task_type: String,
    pub config: serde_json::Value,
    pub timeout: Option<u64>,
    pub retries: Option<u32>,
    /// 所属阶段（阶段模板的 phase id）。`None` ⇒ 不受阶段模板约束。
    #[serde(default)]
    pub phase: Option<String>,
    /// 本任务在阶段内执行的动作名（阶段模板据此 fail-closed 放行）。
    #[serde(default)]
    pub action: Option<String>,
}

/// 任务边 (依赖关系)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskEdge {
    pub from: String,
    pub to: String,
    pub condition: Option<String>,
}

/// 工作流实例
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowInstance {
    pub id: String,
    pub workflow_id: String,
    pub status: WorkflowStatus,
    pub started_at: chrono::DateTime<chrono::Utc>,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
    pub task_states: HashMap<String, TaskState>,
    pub context: HashMap<String, serde_json::Value>,
}

/// 工作流状态
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

/// 任务状态
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    Pending,
    Ready,
    Running,
    Completed,
    Failed,
    Skipped,
    Retrying,
}

/// 任务执行器 trait
pub trait TaskExecutor: Send + Sync {
    fn execute(&self, task: &TaskDefinition, context: &HashMap<String, serde_json::Value>) -> Result<serde_json::Value, String>;
    fn name(&self) -> &str;
}

/// 工作流统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowStats {
    pub total_workflows: u64,
    pub running_workflows: u64,
    pub completed_workflows: u64,
    pub failed_workflows: u64,
    pub avg_execution_time: u64,
}

impl Default for WorkflowEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkflowEngine {
    /// 创建新的工作流引擎
    pub fn new() -> Self {
        Self {
            workflows: HashMap::new(),
            running: HashMap::new(),
            task_executors: HashMap::new(),
            stats: WorkflowStats {
                total_workflows: 0,
                running_workflows: 0,
                completed_workflows: 0,
                failed_workflows: 0,
                avg_execution_time: 0,
            },
        }
    }

    /// 注册工作流
    pub(crate) fn _register_workflow(&mut self, workflow: Workflow) {
        self.workflows.insert(workflow.id.clone(), workflow);
    }

    /// 注册任务执行器
    /// 注册工作流。
    ///
    /// 2026-10-21 补：此前 `workflows` 字段**私有且无任何注册入口** ⇒ 本引擎
    /// 在模块外**根本不可用**（连自测都只能在本文件内构造）⇒ 补此入口，
    /// 让阶段模板闸门（`step_with_template`）有可用的生产挂载面。
    pub fn register_workflow(&mut self, workflow: Workflow) {
        self.workflows.insert(workflow.id.clone(), workflow);
    }

    pub fn register_executor(&mut self, task_type: &str, executor: Box<dyn TaskExecutor>) {
        self.task_executors.insert(task_type.to_string(), executor);
    }

    /// 启动工作流
    pub fn start_workflow(&mut self, workflow_id: &str) -> Result<String, String> {
        let workflow = self.workflows.get(workflow_id)
            .ok_or_else(|| format!("Workflow {} not found", workflow_id))?;

        let instance_id = uuid::Uuid::new_v4().to_string();
        let mut task_states = HashMap::new();

        // 初始化所有任务状态
        for task in &workflow.tasks {
            task_states.insert(task.id.clone(), TaskState::Pending);
        }

        // 标记没有前驱的任务为 Ready
        for task in &workflow.tasks {
            let has_predecessor = workflow.edges.iter().any(|e| e.to == task.id);
            if !has_predecessor {
                task_states.insert(task.id.clone(), TaskState::Ready);
            }
        }

        let instance = WorkflowInstance {
            id: instance_id.clone(),
            workflow_id: workflow_id.to_string(),
            status: WorkflowStatus::Running,
            started_at: chrono::Utc::now(),
            completed_at: None,
            task_states,
            context: HashMap::new(),
        };

        self.running.insert(instance_id.clone(), instance);
        self.stats.total_workflows += 1;
        self.stats.running_workflows += 1;

        Ok(instance_id)
    }

    /// 执行下一步
    /// 推进一轮（不带阶段模板约束）。
    pub fn step(&mut self, instance_id: &str) -> Result<Vec<(String, TaskState)>, String> {
        self.step_inner(instance_id, &HashSet::new())
    }

    /// 带**阶段模板**推进一轮（吸收 Meta《Thin Orchestrator》的 workflow template）。
    ///
    /// 两道确定性闸门（fail-closed，**不做 LLM 推理**）：
    /// ① 任务表与模板逐条对账：未知阶段 / 越阶段动作 ⇒ **整轮拒绝**并给出可读原因；
    /// ② 阶段 `requires` 未满足 ⇒ 该阶段的任务**不进入就绪**（跳过，不算失败）。
    pub fn step_with_template(
        &mut self,
        instance_id: &str,
        template: &super::nt_phase_template::PhaseTemplate,
    ) -> Result<Vec<(String, TaskState)>, String> {
        let (workflow_id, task_states) = {
            let instance = self
                .running
                .get(instance_id)
                .ok_or_else(|| format!("Instance {} not found", instance_id))?;
            (instance.workflow_id.clone(), instance.task_states.clone())
        };
        let workflow = self
            .workflows
            .get(&workflow_id)
            .ok_or_else(|| format!("Workflow {} not found", workflow_id))?;

        // ① 闸门：逐条对账
        for task in &workflow.tasks {
            let Some(phase) = task.phase.as_deref() else {
                continue;
            };
            if template.phase(phase).is_none() {
                return Err(format!(
                    "任务 {} 声明阶段 {}，但阶段模板 {} 无此阶段",
                    task.id, phase, template.name
                ));
            }
            if let Some(action) = task.action.as_deref() {
                template.validate_action(phase, action).map_err(|e| {
                    format!("任务 {}（阶段 {}）：{}", task.id, phase, e)
                })?;
            }
        }

        // ② 前置依赖：未满足阶段的任务跳过
        let mut completed_phases: std::collections::HashSet<String> = std::collections::HashSet::new();
        for task in &workflow.tasks {
            let Some(phase) = task.phase.as_deref() else {
                continue;
            };
            if task_states.get(&task.id) == Some(&TaskState::Completed) {
                completed_phases.insert(phase.to_string());
            }
        }
        let mut skip: std::collections::HashSet<String> = std::collections::HashSet::new();
        for task in &workflow.tasks {
            let Some(phase) = task.phase.as_deref() else {
                continue;
            };
            let Some(spec) = template.phase(phase) else {
                continue;
            };
            let unmet: Vec<&str> = spec
                .requires
                .iter()
                .filter(|r| !completed_phases.contains(*r))
                .map(|r| r.as_str())
                .collect();
            if !unmet.is_empty() {
                skip.insert(task.id.clone());
            }
        }

        self.step_inner(instance_id, &skip)
    }

    fn step_inner(
        &mut self,
        instance_id: &str,
        skip: &HashSet<String>,
    ) -> Result<Vec<(String, TaskState)>, String> {
        let instance = self.running.get_mut(instance_id)
            .ok_or_else(|| format!("Instance {} not found", instance_id))?;

        let workflow = self.workflows.get(&instance.workflow_id)
            .ok_or_else(|| format!("Workflow {} not found", instance.workflow_id))?;

        let mut completed_tasks = Vec::new();

        // 找到所有 Ready 的任务
        let ready_tasks: Vec<String> = instance.task_states.iter()
            .filter(|(_, state)| **state == TaskState::Ready)
            .map(|(id, _)| id.clone())
            .filter(|id| !skip.contains(id))
            .collect();

        // 限制并行数
        let running_count = instance.task_states.values()
            .filter(|s| **s == TaskState::Running)
            .count();

        let available_slots = workflow.config.max_parallel.saturating_sub(running_count);

        for task_id in ready_tasks.into_iter().take(available_slots) {
            // 找到任务定义
            if let Some(task_def) = workflow.tasks.iter().find(|t| t.id == task_id) {
                // 执行任务
                if let Some(executor) = self.task_executors.get(&task_def.task_type) {
                    instance.task_states.insert(task_id.clone(), TaskState::Running);

                    match executor.execute(task_def, &instance.context) {
                        Ok(result) => {
                            instance.task_states.insert(task_id.clone(), TaskState::Completed);
                            instance.context.insert(task_id.clone(), result);
                            completed_tasks.push((task_id.clone(), TaskState::Completed));

                            // 检查后继任务是否可以执行
                            for edge in &workflow.edges {
                                if edge.from == task_id {
                                    let target_state = instance.task_states.get(&edge.to).cloned().unwrap_or(TaskState::Pending);
                                    if target_state == TaskState::Pending {
                                        // 检查所有前驱是否完成
                                        let all_predecessors_done = workflow.edges.iter()
                                            .filter(|e| e.to == edge.to)
                                            .all(|e| {
                                                instance.task_states.get(&e.from) == Some(&TaskState::Completed)
                                            });

                                        if all_predecessors_done {
                                            instance.task_states.insert(edge.to.clone(), TaskState::Ready);
                                        }
                                    }
                                }
                            }
                        }
                        Err(_e) => {
                            instance.task_states.insert(task_id.clone(), TaskState::Failed);
                            completed_tasks.push((task_id.clone(), TaskState::Failed));

                            match workflow.config.error_handling {
                                ErrorHandling::FailFast => {
                                    instance.status = WorkflowStatus::Failed;
                                    instance.completed_at = Some(chrono::Utc::now());
                                    self.stats.running_workflows -= 1;
                                    self.stats.failed_workflows += 1;
                                    return Ok(completed_tasks);
                                }
                                ErrorHandling::SkipAndContinue => {
                                    // 继续执行其他任务
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }

        // 检查工作流是否完成
        let all_done = instance.task_states.values().all(|s| {
            *s == TaskState::Completed || *s == TaskState::Skipped || *s == TaskState::Failed
        });

        if all_done {
            instance.status = WorkflowStatus::Completed;
            instance.completed_at = Some(chrono::Utc::now());
            self.stats.running_workflows -= 1;
            self.stats.completed_workflows += 1;
        }

        Ok(completed_tasks)
    }

    /// 获取实例状态
    pub fn get_instance(&self, instance_id: &str) -> Option<&WorkflowInstance> {
        self.running.get(instance_id)
    }

    /// 取消工作流
    pub(crate) fn _cancel_workflow(&mut self, instance_id: &str) -> Result<(), String> {
        if let Some(instance) = self.running.get_mut(instance_id) {
            instance.status = WorkflowStatus::Cancelled;
            instance.completed_at = Some(chrono::Utc::now());
            self.stats.running_workflows -= 1;
            Ok(())
        } else {
            Err(format!("Instance {} not found", instance_id))
        }
    }

    /// 获取统计信息
    pub fn stats(&self) -> &WorkflowStats {
        &self.stats
    }
}


#[cfg(test)]
mod phase_template_tests {
    use super::*;
    use crate::l1_action::nt_act::actions::core::nt_phase_template::{PhaseSpec, PhaseTemplate};

    struct CountingExec {
        ran: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl TaskExecutor for CountingExec {
        fn execute(
            &self,
            _task: &TaskDefinition,
            _context: &HashMap<String, serde_json::Value>,
        ) -> Result<serde_json::Value, String> {
            self.ran.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(serde_json::json!({"ok": true}))
        }
        fn name(&self) -> &str {
            "counting"
        }
    }

    fn task(id: &str, phase: Option<&str>, action: Option<&str>) -> TaskDefinition {
        TaskDefinition {
            id: id.into(),
            name: id.into(),
            task_type: "counting".into(),
            config: serde_json::json!({}),
            timeout: None,
            retries: None,
            phase: phase.map(|s| s.to_string()),
            action: action.map(|s| s.to_string()),
        }
    }

    fn engine(tasks: Vec<TaskDefinition>, edges: Vec<TaskEdge>) -> WorkflowEngine {
        let mut e = WorkflowEngine::new();
        e.register_workflow(Workflow {
            id: "wf".into(),
            name: "wf".into(),
            description: "phase test".into(),
            tasks,
            edges,
            config: WorkflowConfig::default(),
        });
        e.register_executor("counting", Box::new(CountingExec { ran: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)) }));
        e
    }

    fn template() -> PhaseTemplate {
        PhaseTemplate::new(
            "tpl",
            vec![
                PhaseSpec { id: "schema".into(), allowed_actions: vec!["read_spec".into()], requires: vec![] },
                PhaseSpec { id: "population".into(), allowed_actions: vec!["generate".into()], requires: vec!["schema".into()] },
            ],
        )
        .expect("模板应合法")
    }

    /// 越阶段动作 ⇒ **整轮拒绝**（fail-closed，不是静默跳过）。
    #[test]
    fn 越阶段动作被阶段模板拒绝() {
        let mut e = engine(
            vec![task("t1", Some("population"), Some("read_spec"))],
            vec![],
        );
        let id = e.start_workflow("wf").expect("启动");
        let err = e
            .step_with_template(&id, &template())
            .expect_err("越阶段动作必须被拒");
        assert!(err.contains("不允许动作"), "原因要可读：{err}");
    }

    /// 阶段前置未满足 ⇒ 任务**不执行**（跳过，不算失败）。
    #[test]
    fn 前置阶段未满足则任务被跳过() {
        let mut e = engine(
            vec![task("t2", Some("population"), Some("generate"))],
            vec![],
        );
        let id = e.start_workflow("wf").expect("启动");
        let out = e
            .step_with_template(&id, &template())
            .expect("前置未满足应跳过而非报错");
        assert!(out.is_empty(), "被阻塞的任务不得被执行，实际：{out:?}");
    }

    /// 阶段齐备 ⇒ 正常推进（模板不误伤正常流程）。
    #[test]
    fn 合规阶段正常推进() {
        let mut e = engine(
            vec![task("t1", Some("schema"), Some("read_spec"))],
            vec![],
        );
        let id = e.start_workflow("wf").expect("启动");
        let out = e
            .step_with_template(&id, &template())
            .expect("合规任务应能执行");
        assert_eq!(out.len(), 1, "合规任务应被执行一次，实际：{out:?}");
    }

    /// 未知阶段 ⇒ 整轮拒绝（fail-closed）。
    #[test]
    fn 未知阶段被拒绝() {
        let mut e = engine(vec![task("t1", Some("ghost"), Some("x"))], vec![]);
        let id = e.start_workflow("wf").expect("启动");
        let err = e
            .step_with_template(&id, &template())
            .expect_err("未知阶段必须被拒");
        assert!(err.contains("无此阶段"), "原因要可读：{err}");
    }
}
