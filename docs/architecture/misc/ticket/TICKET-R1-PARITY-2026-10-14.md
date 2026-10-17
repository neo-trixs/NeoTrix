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
- M3-a 活线联调 ✅ 2026-10-14（`/tmp/e2e-m3a` 沙箱，零外部成本）：
  真网关（`gateway-http` 现编二进制）+ 本地桩上游 + DSH 形状历史
  （assistant `tool_calls:[bash/dsh_custom_thing]` + 双 tool 结果）→ 200，
  桩侧实收：双调用原名保留（含未知名，未坍缩）+ 双结果按 id 配对，零孤儿。
  relay key 本窗缺（`E2E_RELAY_KEY` 不在环境）故未走真上游；孤儿缺席在桩侧
  直接可观测（真上游只会复述同一结论），如实记。

## GAP-2（P2，决策 ✅ 2026-10-14 用户拍板：B 统一下沉做全抢占）

- 现状：nth 无会话级超时抢占（N1 已记）；单调用有 ureq 超时（per-hop）、
  ACP `prompt_deadline`（T11）。DSH 靠 AbortSignal 逐调用取消。
- 决策（用户 2026-10-14 14:xx 选 B）：**统一下沉做全抢占** —— StopToken 穿透
  在途操作，统一 per-call deadline 管线；不接受现状。
- 分片（ trait 零破：新增缺省方法，老实现零改即绿）：
  - B1（本票首刀，agent 内环）：`EngineAdapter` 加
    `run_turn_with_history_cancellable` / `run_turn_stream_cancellable`
    （缺省 delegating）+ `NtBotError::Cancelled` 新变体（`run_loop` 遇之按
    C1 同语义记 `stopped_at` → C4 落 `Cancelled` + 反 `Waiting`）；`HttpEngine`
    流式逐 SSE 行查旗 + 入口预查（免无谓建连），`CliEngine` 50ms 轮询并查旗；
    非流式单发仍超时 bound（B2 收）。守门 3 单测 + 三变异。
  - B2（网关塑形 + 非流式 worker）：`run_turn_shaped_cancellable` 缺省 +
    `HttpEngine` 非流式 worker 线程 + 主线程 stop 轮询（`run_with_deadline`
    范式，超时不杀线程故转取消语义）；网关 `run_turn_blocking` 收 token
    （调用方断连/DSH abort 穿透）。另立执行票。
  - B3（per-hop 看门统一）：跳级 watchdog（`NEOBOT_TIMEOUT_SECS`）与轮级
    `prompt_deadline` 同打一枚 token，`done` 原子旗解耦；粒度诚实注进文档。
    另立执行票。
- T11 旧判（“网关单调用不收 token，trait 爆炸不值”）被本决策覆盖：
  覆盖理由 = M3-b 整轮委托下 abort 必须端到端，否则幽灵轮；代价是新增
  2 缺省方法（非 breaking），已评估 `NtBotError` 加变体无穷举匹配面（全仓
  `?` 传播 + Display，编译器会报穷举处）。
- B1 落地 ✅ 2026-10-14（agent 内环）：`NtBotError::Cancelled` 新变体 +
  `run_turn_{with_history,stream}_cancellable` 缺省（老实现零改即绿）+
  `HttpEngine` 流式逐行查旗 + 入口预查 + `Cli/OpencodeEngine` 50ms 轮询并查旗
  （`opencode` 另得 `with_timeout` 与 CLI 对齐）+ `run_loop` 遇 Cancelled 按
  C1 同语义记 `stopped_at`（C4 落 `Cancelled` + 反 `Waiting`，非 `Failed`）。
  5 门全绿（CLI 预查/中途杀、HTTP 预查/慢流中途停、内环映射）；变异 M1–M5
  见红（M4 慢流桩读完 3s 整流回 Ok 现形；M5 透错在 `expect("run")` 红）。
  全量默认 1018+0 / gateway-http 1044+0（各含本窗 5 门；另 +2 他窗新增）。
- B2 落地 ✅ 2026-10-14（塑形穿透 + 路由下沉 + 网关接线）：
  trait 加 `run_turn_shaped_cancellable` / `run_turn_stream_shaped_cancellable`
  缺省；`HttpEngine` 塑形流式透传 stop + 非流式 worker（`post_json_to` 独立抽取，
  主线程 20ms 轮询收结果/查旗，孤儿语义与 `run_with_deadline` 同款）；
  `RoutingEngine` 四入口下沉成员（Cancelled 不可 failover，原样返回）；
  网关 per-request token：非流式 `CancelOnDrop` 守卫（hyper 丢 future 即置旗）
  + 双流式 `watch_disconnect` 看门（`tx.is_closed` 20ms 轮询）+ 503 映射。
  9 门全绿（塑形预查/单发中途停/塑形流中途停/路由下沉/路由不换成员重试/守卫/503/双活线）；
  变异 M-B2a1/a2/a3、M-B2b×5、M-B2c1/c2、M-B2c3/4（双活线同红 10.67s/10.71s）
  见红。token 透传行与活线门不可分 gate（同红），注记在门内。
  未 gate 项（M6 同例，披露不造门）：非流式守卫接线行（机制已验：
  hyper 1.11.1 `in_flight` 所有权 + `poll_catch` 错误即 Shutdown，见附带节；
  但接线行本身无单测钩子）、`HopDoneGuard` 落旗（B3）。
- B3 落地 ✅ 2026-10-14（跳级看门统一）：`run_loop` 每跳起
  `spawn_deadline_cancel`（上限 `hop_timeout_secs`：`NEOBOT_HOP_TIMEOUT_SECS`
  优先 1..7200，缺省回 `NEOBOT_TIMEOUT_SECS`）打本轮 token，`HopDoneGuard`
  Drop 解耦（break/`return`/`?` 全覆盖）。算子注意：子进程类引擎默认上限
  收敛到跳上限（CLI 300s 不再独立），长任务调跳变量。
  1 门（三合一串行：解析 + 超限拦 + 快跳不误伤）+ 2 变异红（摘 spawn→Pending；
  秒写毫秒→误杀）。根治记录：初版复用 `NEOBOT_TIMEOUT_SECS` 并跑两红
  （先与既有操纵者串，后与自家解析单测串）→ 专用变量 + 三合一串行根治。
- B1 自我纠正两则（R10）：① 初版 CLI 预查门用 `true` 二进制 —— 轮询查旗
  首轮即兜底，预查删了也绿，变异实证抓包后改用不存在二进制钉“是否 spawn”
  （错误种类现形）；② M5 探针误放到流臂（测试走史路）+ 还原时写重史臂
  （`unreachable pattern` 告警现形，已删重臂）；③ M6：opencode 预查门在本机
  恒绿（有二进制 ⇒ 轮询兜底），已摘门留注记（T11 早退同例），代码保留。
- 单发抖动注记：gateway-http 全量首跑 1043+1 红，未留名；后 3 次全绿 +
  自家计时双门各 10 连绿 ⇒ 非本窗引入，如实记（未复现故不归因他窗）。

## GAP-3（P2，文档 ✅ 2026-10-14 落表，M3-b 调用方契约）

- 虚惊部分：幽灵双执行已被兜住——stale running 只落 `outcome_unknown`
  （`nt_store_tasks.rs:237-244`），**永不自动重跑**，等人裁决。实证完毕，无需修。
- 映射表（逐条都是今日实证，行号/函数名为证；“未实证”三字出现处即开题，不编）：
  1. nth 取消 →Waiting（C1/C2/引擎 Cancelled → `stopped_at` → C4 落
     `TaskStatus::Cancelled` + 反 `Waiting`，`nt_agent.rs:734-752/869-900`）
     ↔ DSH 侧记 **`turn/end completed`（吞掉）**：`nthProxyTurn` 把 `/v1/turn`
     SSE 读完即 `completed`（`index.js:nthProxyTurn` 尾），不区分 Done/Waiting。
     ⇒ M3-b 下“DSH 看 completed”≠“nth 跑完了”；对齐必须读 nth task 行，
     不能只看 DSH `turn/end`。**有损映射，调用方须知。**
  2. DSH abort（proxy fetch 中）→ fetch 抛错 → DSH 记 `turn/end error`
     （`NTH_TURN_ERROR`，同函数 catch 段）→ 但 nth 那一轮**继续跑完**
     （网关 `run_turn_blocking` 不收 token，B2 前无解）。
     ⇒ abort 方向也是有损：DSH 报 error 时 nth 可能正在双写。
     **此即 B2（网关塑形 + 断连穿透）的动机证据，已记入 GAP-2 B2。**
  3. 配平对称行：nth C2 取消行（`cancelled:tool_calls` steps 汇总 +
     `rule=cancelled` 审计 deny，`nt_agent.rs:987-1006`）≈ DSH synthetic
     error（`appendSkippedToolCall`，“so replay stays valid”）：作用相同
     （未执行调用有归属、回放合法），位置不同（nth 在 steps/审计，
     DSH 在 session 结果流）。M3-b 调用方两边都要认。
  4. stale `outcome_unknown`（running + 租约过期 → 该态 + 清租约，
     `nt_store_tasks.rs:226-256`；`retry_task` 只收 failed/cancelled
     （`:213-224`）⇒ **无代码路径回 pending，人裁无 CLI 动词**，如实记）
     ↔ DSH 最近亲：scheduler 失败排空 + 属步记 conservative recovery
     （`index.js:548-551`）；session resume（`resumeSessionId`，`:1619-1633`）
     存在但 crash→resume 映射**未实证**，不写结论，开题。
  5. 候选（未断言为接线）：nth `Blocked` → task `Failed`（`nt_agent.rs:754-760`）
     ↔ DSH `blocked`（`preStep` reject，`nthProxyTurn` 头）：两边都是政策门
     拒绝，但语义是否同门未对齐，不钉对应。

## 附带发现（✅ 2026-10-14 收敛）：null 参数转发出不对称
- 曾：网关 `openai_tool_calls`：`args` null ⇒ `"{}"`；`transcript_message`
  ⇒ `"null"` 字符串（各写一遍，引擎侧漏分支）。
- 现：`ToolCall::wire_arguments()` 同源（null⇒`"{}"`，其余 `to_string()`），
  两处调用方自动跟进（`wire_name` 同族，改形状只改一处）。
  2 新门（本体 + 转发接线）+ 既有网关空参数门 + M-N1（双红）/M-N2（分红）；
  全量 1030+0 / 1060+0。
- hyper 假设转证据（B2c 非流式守卫）：图内 hyper v1.11.1（`cargo tree` 实证，
  axum 0.8.9 下游）——`Server.in_flight: Pin<Box<Option<S::Future>>>`
  （`dispatch.rs:49`，handler future 为分发器所有）+ `poll_catch` 任一连接错
  即 `Dispatched::Shutdown`（`:128-140`，任务结束、分发器连带在途 future 被丢）。
  ⇒ 对端 RST/FIN ⇒ `CancelOnDrop` 必触发。H1 已验；H2 同构（未逐行读，如实记）。
