# ABSORPTION — claude-code Workflow scripts / batch 编排（2026-10-24）

> URL-only 熔炼（NTS-B10）。本地快照 `/Users/neo/Downloads/data/claude-code-2.8.4`
> 判据摘读；只取机制与判据，不复制上游源码。

## §0 信号初筛

`claude-code-best/claude-code`（本地快照 2.8.4）批次编排判据：

- **工作单元分解**：把大改动切成 5–30 个自包含单元（`MIN_AGENTS=5` / `MAX_AGENTS=30`），
  按目录/模块切而非任意文件列表；
- **先计划后放行**：编排者先进 plan mode 出计划，获批后才 spawn worker；
- **隔离 + 后台**：所有 worker `isolation: "worktree"` + `run_in_background: true`，
  单条消息块内全部发出以求并行；
- **worker 自包含**：每个 worker 的 prompt 必须自带目标 + 任务 + 约定 + e2e 验证配方。

neobot 缺口：`nt_routine` 有间隔调度、`nt_handoff` 有持久委托、`nt_coordinator` 有三工具
白名单，但**没有「阶段标签 + 并发上限」这一层编排判据**。属**补缺口**，不是造第二套。

## §1 许可裁决（B10.4）

同 `ABSORPTION-2026-10-24-CLAUDE-CODE-FORK-COORDINATOR-SIMPLIFY.md §1`：快照根**无**
`LICENSE` 文件；可读许可正文在 `packages/workflow-engine/LICENSE`（MIT，Copyright (c) 2026
claude-code-best）。处置：**只取机制与判据，不复制任何源码**。

## §2 机制 → neobot 落点

| 上游判据 | 我方落点 | 判定 |
|---|---|---|
| 工作单元分解 5–30 | **收窄**：并发上限 3（`MAX_CONCURRENT`），超限 fail-closed | **收窄**（单机 SQLite 单写者面，见下） |
| 先计划后放行 | `parse_workflow_script` 纯解析 + `execute_workflow` 只声明不驱动 | **收窄**（计划/执行分离） |
| worker 隔离 + 后台 | worker 生命周期仍归 `nt_handoff` / `nt_routine`，本模块不碰 | **化为已有** |
| worker prompt 自包含 | 间隔语法剥离后的 `prompt` 字段即自包含体 | **化为已有** |
| JS 工作流四类节点 | ⛔ **未落地**：无 JS 解释器、无 DAG 求值器；只透传四类**标签** | **诚实边界** |

### 并发上限为什么取 3 而不是上游 5

上游 `MIN_AGENTS=5` 的语境是「每 worker 一个独立 git worktree + 云端配额」。
neobot 的对应约束完全不同：`nt_handoff` 的 worker 状态走**同一个 SQLite 库**
（单写者），且本机资源面有限。⇒ 无确认放 5+ 个并行 worker 会同时撞写锁与内存。
故裁决：**上限 3，超限必须显式确认**（`concurrency_allowed` fail-closed，
错误信息里带 `exceeds MAX_CONCURRENT`）。这是「取机制不取数字」的实例——
上游数字（5/30）是在上游环境里验证的，不能直接搬。

## §3 证据 / 引文（逐条可核）

上游判据（本地快照，file:line）：

- 工作单元数下界：`src/skills/bundled/batch.ts:9`（`MIN_AGENTS = 5`）
- 工作单元数上界：`src/skills/bundled/batch.ts:10`（`MAX_AGENTS = 30`）
- 分解须自包含且可独立合入：`src/skills/bundled/batch.ts:34`
- 按目录/模块切分优先：`src/skills/bundled/batch.ts:39`
- 获批后才 spawn worker：`src/skills/bundled/batch.ts:61`
- worker 全部 worktree 隔离 + 后台并行：`src/skills/bundled/batch.ts:61`
- worker prompt 须自带目标/任务/约定/e2e 配方：`src/skills/bundled/batch.ts:53`
- 可读许可正文：`packages/workflow-engine/LICENSE:1`（MIT）

我方落点（仓内，逐条 file:line 可核）：

- 落点：`crates/neotrix-neobot/src/nt_workflow.rs:1`（模块头：吸收边界 + 诚实边界 + 并发上限裁决）
- 落点：`crates/neotrix-neobot/src/nt_workflow.rs:50`（`MAX_CONCURRENT = 3` 及裁决注释）
- 落点：`crates/neotrix-neobot/src/nt_workflow.rs:56`（`WorkflowPhase` 四类标签）
- 落点：`crates/neotrix-neobot/src/nt_workflow.rs:82`（`WorkflowPhase::from_prefix` 标签剥离）
- 落点：`crates/neotrix-neobot/src/nt_workflow.rs:100`（`parse_workflow_script` 委托 `nt_routine`）
- 落点：`crates/neotrix-neobot/src/nt_workflow.rs:115`（`concurrency_allowed` fail-closed）
- 落点：`crates/neotrix-neobot/src/nt_workflow.rs:127`（`execute_workflow` 只声明不驱动）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:3950`（`cmd_workflow` CLI 入口）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:1151`（`Cmd::Workflow` 派发臂）

## §4 接线裁决（R-P79：导出 ≠ 接入）

已接到生产入口：`neobot workflow --script <文本>` / stdin 管道（`--script -`）。
CLI 实跑三态 + 负例 + 阶段标签全部验证（见 §5）。

## §5 验证与遗留

已验证：

- `cargo test -p neotrix-neobot --lib nt_workflow` ⇒ **15 passed**（三态语法、
  分钟地板、15min 缺省地板、阶段标签大小写、并发上限边界、`execute_workflow` 不炸）
- `cargo test -p neotrix-neobot --lib` ⇒ **1445 passed / 1 ignored**（较接入前 1430，+15）
- `cargo check -p neotrix-neobot --bin neobot` ⇒ 通过
- `nt_lock_audit.py crates/neotrix-neobot/src` ⇒ 可疑 **0**
- CLI 实跑（非单测为证）：
  - `--script "5m /debug gc"` ⇒ `interval=300s phase=agent prompt="/debug gc"`
  - `--script "parallel: 5m /debug gc"` ⇒ `phase=parallel`（标签剥离正确）
  - `--script "check the deploy every 20m"` ⇒ `interval=1200s prompt="check the deploy"`
  - `echo "check every PR" | neobot workflow --script -` ⇒ `interval=900s`（15min 地板）
  - `--script ""` ⇒ 明确报错（不静默空跑）

诚实遗留（⛔ 不宣称已做到）：

- **没有 JS 解释器**：`nt_workflow.rs` 不解析也不执行 JavaScript。上游 workflow 是
  「确定性 JS 编排 agent/parallel/pipeline/phase」，本仓只落地**标签分类**与
  **并发上限判据**；DAG 求值 / barrier / 条件分支**均未实现**。TODO 条目
  `neobot-workflow-scripts` 的原始 definition 写「确定性 JS 工作流编排」，实际落地
  是其**判据子集** —— 此差异在此明示，不退场为「已完成 JS 引擎」。
- **`execute_workflow` 不驱动真实轮次**：只落日志。真实执行须由上层
  （`nt_routine` 间隔调度 / `nt_handoff` worker）承接；`budget` / `meta` 形参已预留
  但当前无消费方。
- **并发上限的「显式确认」未在 CLI 落地**：`concurrency_allowed` 只 fail-closed 拒绝，
  「用户确认后放行」的交互路径（`--confirm-high-concurrency` 之类）未实现。
