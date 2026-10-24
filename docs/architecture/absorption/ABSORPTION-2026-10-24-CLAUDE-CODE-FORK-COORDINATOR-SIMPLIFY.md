# ABSORPTION — claude-code FORK_SUBAGENT / Coordinator / Simplify（2026-10-24）

> URL-only 熔炼（NTS-B10）。本地快照 `/Users/neo/Downloads/data/claude-code-2.8.4`
> 判据摘读；只取机制与判据，不复制上游源码。

## §0 信号初筛

`claude-code-best/claude-code`（本地快照 2.8.4）三处机制：

- **FORK_SUBAGENT**：子 agent 继承父上下文、工具面与模型；子级不得再 fork；
- **Coordinator mode**：编排者只允许 Agent/SendMessage/TaskStop，worker 异步；
- **Simplify**：三个审查员看同一份 diff（复用/质量/效率），聚合后修复。

neobot 缺口：`nt_agent` 有 seeded turn，但没有「单层 fork + 递归防护」；
`nt_handoff` 有持久委托，但没有三工具编排面；`nt_review` 是审批队列，不是
代码审查。三条均属**补缺口**，不是造第二套。

## §1 许可裁决（B10.4）

**证据链（纠正旧记录）**：快照根**没有** `LICENSE` 文件（`find -maxdepth 2`
只找到 `packages/workflow-engine/LICENSE`）。快照 `README.md` 只链接远端
`LICENSE`，不是本地许可正文。实际可读文本为
`packages/workflow-engine/LICENSE`：**MIT License，Copyright (c) 2026
claude-code-best**。

处置：**只取机制与判据，不复制任何源码**。因此不触发 MIT 的
「substantial portions」再分发条款；本记录保留许可证据链，避免把不存在的
根 LICENSE 当依据。旧六份吸收文档里「快照根 LICENSE」的表述同批纠正为
「快照根无 LICENSE；可读许可文本在 packages/workflow-engine/LICENSE（MIT）」。

## §2 机制 → neobot 落点

| 上游机制 | 我方落点 | 判定 |
|---|---|---|
| fork 继承父历史、工具面、模型 | `nt_agent_fork::prepare_fork` + `run_fork`（父历史/同引擎/同配置工具面） | **新增** |
| fork 子级不得再 fork | `FORK_MARKER` + `history_has_fork_marker` + 显式 `parent_is_fork_child` | **新增** |
| 统一占位符 / 尾部 directive | 单层 `FORK_MARKER\n<directive>`；父历史前缀不变 | **新增**（不宣称保证 cache hit） |
| 父历史完整继承 | `history_seed` 只重建 user/assistant 文本；tool_calls 不入库 ⇒ 不伪造 | **收窄**（诚实边界） |
| `neobot run --convo` 无 messages | `history_from_task_ledger` 从已完成任务 `reply` 恢复，并标注原始 user 未持久化 | **补缺口** |
| coordinator 三工具白名单 | `COORDINATOR_TOOLS = [Agent, SendMessage, TaskStop]`；`parse_action` 越权即拒 | **新增** |
| Agent 派发 worker | `dispatch_agent` → `create_handoff`；CLI 子进程 `handoff fire` | **化为已有**（handoff 表） |
| SendMessage 继续同一 worker | `send_message` → `claim_handoff` + 契约追加 | **化为已有**（同一 handoff） |
| TaskStop 停止 worker | `stop_worker` → `cancel_handoff`（sticky） | **化为已有** |
| 编排者简报 | `worker_brief` → `nt_attention::brief/render_brief` | **化为已有** |
| simplify 三审查员同看完整 diff | `build_prompts` 返回三份同 diff prompt | **新增** |
| 聚合去重 + 严重度排序 | `aggregate` 按 `(file,line,kind)` 去重、severity 降序 | **新增** |
| 默认直接修复 | **收窄为 report-only**；`--apply` 才进修复轮 | **收窄**（CLI 静默改文件风险） |

## §2.5 证据 / 引文（逐条可核）

上游判据（本地快照，file:line）：

- fork 门控（互斥 coordinator / 非交互禁用）：`packages/builtin-tools/src/tools/AgentTool/forkSubagent.ts:32`
- fork 继承工具面/model/system prompt：`packages/builtin-tools/src/tools/AgentTool/forkSubagent.ts:44`
- 递归扫描 `<fork-boilerplate>`：`packages/builtin-tools/src/tools/AgentTool/forkSubagent.ts:78`
- 统一占位符：`packages/builtin-tools/src/tools/AgentTool/forkSubagent.ts:93`
- 构造父历史 + placeholder tool_result + directive：`packages/builtin-tools/src/tools/AgentTool/forkSubagent.ts:107`
- cache-safe 参数（system/tools/model/messages prefix/thinking）：`src/utils/forkedAgent.ts:50`
- coordinator 双开关：`src/coordinator/coordinatorMode.ts:36`
- coordinator worker 工具面：`src/coordinator/coordinatorMode.ts:80`
- 编排者职责与三工具：`src/coordinator/coordinatorMode.ts:111`
- 并行优先：`src/coordinator/coordinatorMode.ts:213`
- 验证必须真跑：`src/coordinator/coordinatorMode.ts:220`
- 编排者工具白名单：`src/constants/tools.ts:124`
- simplify 三审查员 prompt：`src/skills/bundled/simplify.ts:4`
- simplify 技能注册：`src/skills/bundled/simplify.ts:55`
- 可读许可正文：`packages/workflow-engine/LICENSE:1`（MIT）

我方落点（仓内，逐条 file:line 可核）：

- 落点：`crates/neotrix-neobot/src/nt_agent_fork.rs:1`（模块头：吸收边界 + 诚实边界）
- 落点：`crates/neotrix-neobot/src/nt_agent_fork.rs:44`（`FORK_MARKER` / 预算常量）
- 落点：`crates/neotrix-neobot/src/nt_agent_fork.rs:73`（`prepare_fork` 递归防护）
- 落点：`crates/neotrix-neobot/src/nt_agent_fork.rs:344`（`history_suffix_is_paired` 结构配对）
- 落点：`crates/neotrix-neobot/src/nt_agent_fork.rs:123`（`history_from_task_ledger` fallback）
- 落点：`crates/neotrix-neobot/src/nt_agent_fork.rs:407`（`run_fork` seeded turn）
- 落点：`crates/neotrix-neobot/src/nt_coordinator.rs:35`（三工具白名单）
- 落点：`crates/neotrix-neobot/src/nt_coordinator.rs:73`（`parse_action` fail-closed）
- 落点：`crates/neotrix-neobot/src/nt_coordinator.rs:173`（`dispatch_agent` 复用 handoff）
- 落点：`crates/neotrix-neobot/src/nt_coordinator.rs:205`（`send_message` 复用同一 handoff）
- 落点：`crates/neotrix-neobot/src/nt_coordinator.rs:310`（`stop_worker` sticky cancel）
- 落点：`crates/neotrix-neobot/src/nt_review_simplify.rs:96`（`build_prompts` 三审查员）
- 落点：`crates/neotrix-neobot/src/nt_review_simplify.rs:148`（`parse_findings` 无证据拒绝）
- 落点：`crates/neotrix-neobot/src/nt_review_simplify.rs:190`（`aggregate` 去重排序）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:167`（`Simplify` CLI）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:4554`（`cmd_agent_fork`）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:4677`（coordinator dispatch CLI）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:4809`（simplify CLI）

## §3 接线裁决（R-P79：导出 ≠ 接入）

三条均接到生产入口：

1. `neobot agent fork <prompt> [--convo <id>]`：读父历史（messages 优先，
   空则 task-ledger fallback）→ seeded turn → 子轮落库。
2. `neobot coordinator dispatch|send|stop|status`：三工具硬白名单；
   `dispatch/send` 默认只登记/认领，`--fire` 才启动 `neobot handoff fire`
   子进程（避免共享不可 `Send` 的 SQLite 连接）。
3. `neobot simplify [--apply] [--base HEAD]`：`git diff` → 三 reviewer →
   聚合；默认 report-only，`--apply` 才进修复轮。

## §4 与既有模块的分界

- `nt_agent_fork`：只做**单层** fork 准备与 seeded 调用；不新建 agent 调度表。
- `nt_coordinator`：worker 持久状态完全复用 `nt_handoff`；不造第二套任务系统。
- `nt_review_simplify`：代码审查纯逻辑；审批队列仍是 `nt_review`，两者不混。
- `nt_attention`：仍是跨任务简报唯一实现；coordinator 只调用，不复制排序规则。

## §5 验证与遗留

已验证：

- `cargo test -p neotrix-neobot --lib nt_agent_fork` ⇒ **8 passed**
- `cargo test -p neotrix-neobot --lib nt_coordinator` ⇒ **8 passed**
- `cargo test -p neotrix-neobot --lib nt_review_simplify` ⇒ **6 passed**
- `cargo check -p neotrix-neobot --bin neobot` ⇒ 通过
- CLI 冒烟：fork `source=task-ledger` 跑通；coordinator dispatch/status/stop
  跑通；simplify echo 路径正确把非 JSON 回显计为 rejected（不假绿）。

诚实遗留：

- 跨轮 `tool_calls` / `tool_call_id` 不在 `messages` 表，无法原样恢复；fork
  不伪造工具链。
- `neobot run --convo` 不写 `messages` 是既有缺口；本轮用 task-ledger fallback
  兜底，根治应另立任务让 run 同步写消息表。
- 不宣称保证 prompt cache 命中；只保证父历史前缀稳定、directive 在尾部。
- simplify 三 reviewer 当前串行调用同一 engine（trait 不要求 `Send + Sync`），
  并发留给独立 engine 构造或子进程方案。
