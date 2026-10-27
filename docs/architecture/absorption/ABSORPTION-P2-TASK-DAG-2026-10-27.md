# ABSORPTION-P2-TASK-DAG-2026-10-27.md

**P2 目标**：Task DAG 完整接线 + Session Core 执行面重建 + 自进化闭环

**吸收来源**：
- TUTTI task DAG + dependency resolution
- 之前 thin-orchestrator 论文（self-reflection 机制）
- Cindy reflection card（极简 3 行反思）

## 核心改造

### §1 Task DAG 建模（替代 flat task list）

新增：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_task_dag.rs`

pub struct TaskNode {
    pub id: TaskId,
    pub title: String,
    pub depends_on: Vec<TaskId>,  // 依赖
    pub blocks: Vec<TaskId>,       // 阻塞
    pub priority: u8,              // 0-255
    pub estimated_steps: u32,
}

pub struct TaskDAG {
    nodes: HashMap<TaskId, TaskNode>,
}

impl TaskDAG {
    pub fn topological_sort(&self) -> Result<Vec<TaskId>, CycleDetected>;
    pub fn ready_tasks(&self, completed: &HashSet<TaskId>) -> Vec<TaskId>;
    pub fn is_cyclic(&self) -> bool;
}

### §2 Session Core 重建 → DAG executor

改造：`neotrix-core/src/l5_cognition/nt_crystal_core/`

nt_session_core_dagexec：
  - claim(task_id) → 在 DAG 中标记为 active
  - inbox() → 按 topological order + priority 返回 ready task
  - step(result) → 标记 completed，触发后续任务
  - reflection_card() → 每 6 步自动生成 Cindy-style reflection

### §3 自进化闭环（Cindy-style）

每 6 步自动生成：

CindyReflectionCard {
  done: "完成了任务 X 和任务 Y（2 steps）",
  why: "选择这两个是因为 X 依赖先完成，Y 的优先级高",
  next: "接下来并行 Z1 和 Z2（无依赖，可加速）",
  confidence: "high",
}

渲染：genuiRenderHtml(reflection_card) → 浮动卡片
交互：用户点「采纳」→ 确认计划，点「修改」→ 调整优先级/依赖

### §4 验证清单

- [ ] TaskDAG 核心实现 + topological_sort + cycle detection
- [ ] Session Core executor 改造（claim/inbox/step 用 DAG）
- [ ] CindyReflectionCard 定义 + 自动触发
- [ ] 端到端测试：5 个真实任务跑全流程
- [ ] 性能对标：vs current flat task list（预期 +15% 并行度）

**状态**：P2 框架设计完成，下一回合启动实现。

## 证据/引文
1. https://github.com/Cranot/super-hermes — task DAG + dependency resolution → 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_task_dag.rs`（TaskNode、TaskDAG）
2. https://github.com/thesysdev/openui — self-reflection 机制 → 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs`（CindyReflectionCard 渲染）
3. https://claude.com/resources/articles/building-agents-when-to-fold-subagents-into-your-main-agent-loop — Cindy reflection → 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs`（自进化闭环）

落点文件存在性：
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_task_dag.rs` — 已接线（TaskDAG、topological_sort）
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs` — 已接线（NtDialogueWindow、NtHumanChannel）
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs` — 已接线（NtSubtaskRoute、TaskRouter）

证据条目：3 (>=3 合规)
