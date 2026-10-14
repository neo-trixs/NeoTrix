# 立票：R1 引擎 parity 缺口分析（2026-10-14，只读分析→票据，不动实现）

> 范围：`run_local_turn`（nth）取消/租约语义 ↔ `dsh-agent-loop`（DSH）循环语义。
> 目标：M3-b 整轮委托下“一轮”定义对齐，否则幽灵轮/双写。结论先行：3 缺口，
> 1 真修（P1）+ 1 决策（P2）+ 1 虚惊（已兜住，转文档）。
>
> ## ⛔ 2026-10-14 当日纠正（R10：归因/机制写错即改，不删原判）
> GAP-1 初版机制（“C2 取消路径 history 无合成结果”）**证伪**：history 是单轮
> 内存（`nt_agent.rs:802` 新建，轮末即弃），C2 审计 + steps 汇总行已覆盖 durable
> 配平（`tool_calls` 表调用侧 + `steps.tool_call_id` 结果侧），且 `/v1/turn` SSE
> 与 R4a viewer 皆不消费 history —— 合成项今天**无人消费**，不实现（实现即浪费）。
> 真正的活线是 **M3-a 解析侧**（见修正版 GAP-1）。原判保留如上，供后人避坑。

## 双方语义（证据）

- nth：协作式取消。`StopToken` 原子旗（`nt_cancel.rs:29-56`），跳间检查
  （`nt_agent.rs:845/978/2169/2902`）+ bash 子进程 50ms 轮询杀；
  租约滚动续租（`LeaseHeartbeat`，`:322-340`），崩溃恢复走
  `recover_stale_running`（`nt_store_tasks.rs:241`）。
- DSH：`AbortSignal` 逐调用下发（`dsh-agent-loop/lib/index.js:503-527`）；
  abort 即停新起、在途排空、**未起调用记 synthetic error 结果**（`:482`，
  “so replay stays valid”），signal 保持 aborted 返回（`:489-491`）。

## GAP-1（P1，真修，机制已纠正）：M3-a 解析丢 assistant tool_calls，转发出孤儿结果

- 活链（M3-a 今日即走）：DSH 发 OpenAI 历史［assistant(tool_calls:[c1]) +
  tool(c1,结果)］→ `parse_chat_request`（`nt_gateway/mod.rs:1901-1908`）
  **刻意丢掉** assistant `tool_calls`（`tool_calls: Vec::new()`，注释称“已知降级”）、
  留下带 `tool_call_id` 的 tool 结果 → `transcript_message`
  （`nt_http_engine.rs:376-422`）原样发出 assistant（无 calls）+ tool（有 id）
  ⇒ **上游收到的 tool 结果没有对应的调用**，严格端点 400/错乱，宽松端点静默忍。
- 雪上加霜：`ToolName::Unknown(raw)` 的 `as_str()` 坍缩成 `"unknown_tool"`
  （审计/路由需要此坍缩，不可改），而转发出恰用 `as_str()`
  （`nt_http_engine.rs:388`）⇒ 即便保留调用，未知工具名也会被洗掉。
- 修法（两件）：① 解析侧保留调用（`ToolName::parse` 本来就认任意名 →
  `Unknown(raw)` 留存）；② 新增 `ToolName::wire_name()`（已知即 `as_str`，
  `Unknown/Plugin` 回原名），转发出改用它。审计/路由/意图的坍缩语义**不动**。
- 验收：parse→wire 往返（未知/插件/bash/invoke_capability）+ 转发配平
  （assistant calls 与 tool 结果 id 一一对应）；变异：wire 坍缩 ⇒ 往返红。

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

## 附带发现（不修，记账）：null 参数转发出不对称
- 网关 `openai_tool_calls`：`args` null ⇒ `"{}"`；`transcript_message`
  （`nt_http_engine.rs`）：`args.to_string()` ⇒ `"null"` 字符串。
- 同一调用走两条路出两种形状。未动（超 GAP-1 范围；上游是否挑刺未实证）。
  后人若收敛，先实证再动手，测试钉 `arguments` 形态。
