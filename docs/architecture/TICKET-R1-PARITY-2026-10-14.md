# 立票：R1 引擎 parity 缺口分析（2026-10-14，只读分析→票据，不动实现）

> 范围：`run_local_turn`（nth）取消/租约语义 ↔ `dsh-agent-loop`（DSH）循环语义。
> 目标：M3-b 整轮委托下“一轮”定义对齐，否则幽灵轮/双写。结论先行：3 缺口，
> 1 真修（P1）+ 1 决策（P2）+ 1 虚惊（已兜住，转文档）。

## 双方语义（证据）

- nth：协作式取消。`StopToken` 原子旗（`nt_cancel.rs:29-56`），跳间检查
  （`nt_agent.rs:845/978/2169/2902`）+ bash 子进程 50ms 轮询杀；
  租约滚动续租（`LeaseHeartbeat`，`:322-340`），崩溃恢复走
  `recover_stale_running`（`nt_store_tasks.rs:241`）。
- DSH：`AbortSignal` 逐调用下发（`dsh-agent-loop/lib/index.js:503-527`）；
  abort 即停新起、在途排空、**未起调用记 synthetic error 结果**（`:482`，
  “so replay stays valid”），signal 保持 aborted 返回（`:489-491`）。

## GAP-1（P1，真修）：取消后 transcript 无合成结果，回放非法

- DSH：未起调用有 synthetic error 结果进模型上下文 ⇒ 下一跳可继续。
- nth：C1/C2 取消只写审计 + `cancelled:tool_calls` steps 行（`:978-1007`），
  `break`，转 `Waiting`；**history 里被叫的工具没有对应的结果项**。
- 后果（M3-b）：DSH 把整轮委托给 nth，用户中途取消 ⇒ DSH 侧回放看到
  “有调用、无结果”的 tool_call ⇒ 重放非法 / 循环错位。
- 修法（待实现）：取消路径给每个未执行调用补 transcript 合成结果项
  （tool role + `tool_call_id` + `ok=false` + “cancelled by user”），
  对标 DSH `appendSkippedToolCall`。注意与“没发生的事不记账”的边界：
  合成项进 history（模型上下文），steps/审计口径不变。
- 验收：取消轮 transcript 调用↔结果 1:1 配平单测；变异：摘合成 ⇒ 配平红。

## GAP-2（P2，决策）：抢占粒度

- 现状：nth 无会话级超时抢占（N1 已记）；单调用有 ureq 超时（per-hop）、
  ACP `prompt_deadline`（T11）。DSH 靠 AbortSignal 逐调用取消。
- 决策项：统一 per-call deadline 管线（StopToken 穿透在途操作）vs
  接受现状（跳间检查 + 各层自有超时）。工作量大，先决策后动手。

## GAP-3（P2，文档）：轮边界映射

- 虚惊部分：幽灵双执行已被兜住——stale running 只落 `outcome_unknown`
  （`nt_store_tasks.rs:237-244`），**永不自动重跑**，等人裁决。实证完毕，无需修。
- 剩余：M3-b 调用方的显式映射表（nth `Waiting` ↔ DSH aborted-signal；
  stale `outcome_unknown` ↔ DSH 侧何种重试语义）。落文档即可，无代码。
