# IM `/stop` 兑现设计（2026-10-07）

> 只写设计，不改生产代码、不 git commit。
> 与既有材料关系：`docs/plans/2026-09-29-im-stop-worker-pool-plan.md`（任务级实施计划）、
> `docs/architecture/DESIGN-CHANNEL-DISPATCH.md` §11/§13（判据与形态）、
> `docs/sessions/2026-10/im-slash-commands-audit-2026-10-07.md` §1（现状审计）。
> 本文件是「为什么 → 改什么 → 分几步 → 怎么验收」的架构师视角设计，供主人拍板。

---

## 1. 现状证据链

| 事实 | 位置 |
|---|---|
| `channel serve` 主循环为串行：`取到期渠道 → 收取 → 跑轮 → 排空 outbox → 补发 → 维护 → 睡` | `crates/neotrix-neobot/src/nt_channel_serve.rs:18-24`（头部律条），`:214-267`（`run_once` 本体） |
| 收取与跑轮同一线程：`for msg in inbound { … on_inbound(…) }`，跑轮不返回则下一条消息不会被 poll | `nt_channel_serve.rs:232-267` |
| 停止管道已接通：命令入口 `/stop` → `signal_run_cancel` 翻 `StopToken` → `RunContext` + `run_local_turn_cancellable` 四检查点 | `nt_channel_dispatch.rs:399-414`（命令入口），`:475-485`（`register_run` + 递 `Some(&stop)`），`nt_agent.rs:502-563,697-705` |
| 登记表按 `convo_id` 索引 + 世代号 RAII 注销 | `nt_channel_dispatch.rs:122-187` |
| 生产 IM 上登记表「几乎总是空的」，`/stop` 恒落 `NothingToStop` | `nt_channel_dispatch.rs:478-480`，`:239-241`，`:253-258` |
| `/stop` 回执如实说同步阻塞 | `nt_channel_cmd.rs:124-145` |
| 桌面侧能真停：`/stop` 走另一次 IPC，跑轮在 `spawn_blocking`，天然并发 | `Neo/neobot` 仓 `apps/neobot-desktop/src/nt_commands/nt_cmd_run.rs:401,431,691`（agent C 审计 §3） |
| 无 tokio runtime 依赖：长轮询靠阻塞 `poll` + 分片 sleep；tokio 仅用于 `nt_llama`/`nt_dispatch_drive` 的局部 `current_thread`/`spawn_blocking` | `nt_channel_serve.rs:26`，`nt_llama.rs:23`，`nt_dispatch_drive.rs:12-33`；`Cargo.toml:24` 有 tokio workspace 依赖但 serve 路径不用它 |

## 2. 为什么同步轮恒 `NothingToStop`

时序：用户在 TG 发 `/stop` → 躺在平台队列 → 上一轮 `on_inbound` 跑完返回 → `RunRegistration` 析构、登记表已空 → `/stop` 才被 `poll` 出来 → `signal_run_cancel` 查表空 ⇒ `NothingToStop`。

根因是**调度形状**而非取消机制：取消管道（令牌 → 登记表 → 跑轮检查点）三段都是真的，缺的是**第二个执行流**让「命令入口翻令牌」与「跑轮继续检查点」真正并发。

**兑现所需的最小改动**（二选一，推荐 A）：

- **A. 两段式（登记 launch → 后台跑 → 可 cancel）**：`on_inbound` 的第 5 步从同步调用 `run_local_turn_cancellable` 改为：登记 `StopToken` 后 `thread::spawn`（或交有界池）后台跑轮；当前线程立即返回 `InboundOutcome::Turn { task_id, status: "running" }`，结果由 worker 落库 + outbox 回渠道。
- **B. worker 池（= DESIGN-CHANNEL-DISPATCH §11 形态）**：poller 单线程收取（T0 半，碰适配器），worker 池消费（worker 半，跑轮 + outbox）。按 `conversation_id` 串行分片，每 worker 一个 `NeobotStore::open`（`NeobotStore: !Sync`，`nt_store/mod.rs` + rusqlite `RefCell`）。

A 是 B 的退化形态，但已能兑现 `/stop`；B 是终态，附带多渠道并发收益和 outbox 语义统一。**建议 P0 做 A 的最小两段式（单后台线程/会话串行化），P1 收敛到 B**。

关键切分约束（来自既有计划，不可协商）：`ChannelAdapter` 三方法均非 `Send`/`Sync`（`nt_channel.rs:151-181`）⇒ 碰适配器的代码（`poll`/`send`/`fetch_attachment`/`download_attachments`）必须留在 poller/T0 侧；`on_inbound` 里四处直连 `adapter.send`（`:416,:502,:745,:872`）必须改走 outbox 才能让 worker 跑轮。`mark_seen` 从 T0 移到 worker 端、配合 per-convo 串行防重复。

## 3. 影响面

**`NtBotError` / `TurnStatus`**：现有 `TaskStatus::Cancelled` 已存在（`nt_types.rs:88`），取消语义沿用；`TurnStatus` 无 `cancelled` 变体，**不必新增**（`nt_types.rs:8-18` 的决断）。新增的是「跑轮中」态：P0 需在 `InboundOutcome::Turn { status }` 引入 `"running"`（或新增 `TurnStatus::Running` 经 `status_text` 映射），让回执如实说「已开始跑，`/stop` 可停」。`NtBotError` 大概率不用新变体；若后台线程 panic，走「任务落 failed + outbox 如实回执」而非传播。

**outbox / audit / ledger**：worker 跑完后回执必须走 outbox（`drain_outbox_once` 已在 `nt_channel_serve.rs:270-271` 同一条路径排空），审计/账本（`nt_audit`/`nt_changes`）在跑轮内部写库，天然随 worker 的 `NeobotStore` 连接落同一库 ⇒ 语义不变；风险是 outbox 行写入早于回执，补发路径 `sweep_pending`（`:272-273`）要继续幂等。RAII 守卫 `RunRegistration` 必须随 worker 跑轮帧析构，不能随 T0 返回提前注销 —— **这是 P0 最容易写错的点**（登记表要覆盖整个后台跑轮周期）。

**桌面端契约**：`Neo/neobot` 桌面 `neobot_run_stream` + `nt_cmd_run.rs:431` 的 `signal_run_cancel` IPC 契约不变（它本就直接调本模块同一函数）。neotrix 自家 `apps/neobot-desktop` 瘦壳无 run-stream，不受影响。IPC 键名由 `nt_ipc_keys.py` 守。

**async vs thread**：crate 主路径为纯同步（ureq、阻塞 poll）；tokio 已在 workspace 依赖里但 serve 不用。评估结论：**走 `std::thread` 有界池，不引入 tokio runtime 重构**——
- `run_local_turn_cancellable` 本身是同步函数，直接 `thread::spawn` 即可；
- 引入 tokio 要改 `poll`/`send`/引擎调用链的阻塞语义，收益（一个 runtime）不抵风险；
- `StopToken` 是 `Arc<AtomicBool>`，天然 `Send + Sync`（`nt_cancel.rs:98` 已锁），跨线程直接用；
- 每 worker 一条 `NeobotStore` 连接规避 `!Sync`。
`nt_dispatch_drive.rs` 已有的「runtime 内禁 `block_on`」律（`:8-12`）在 thread 方案下不受影响。

## 4. 分阶段落地

**P0（最小可用，单聚焦切片）**：
1. `on_inbound` 第 5 步改两段式：登记 `StopToken` → `thread::spawn` 跑 `run_local_turn_cancellable` → 立即返回 `InboundOutcome::Turn { status: "running" }`；`RunRegistration` 移入后台线程闭包。
2. per-convo 串行闸：同一 `convo_id` 同时只有一个后台跑轮（HashMap<convo_id, JoinHandle> 或简易锁表），防同会话并发跑轮。
3. worker 四处直连 `adapter.send` 中「命令回执」那两处提前到 T0（`:416` 已在 T0，OK）；跑轮结果回执改入 outbox（`:745,:872` 所在路径）。
4. 文案更新：`nt_channel_cmd.rs:124-145` 的 `/stop` 回执从「同步阻塞说不了」改为「已把停止信号递到正在跑的那一轮」分支（`StopState::Signalled` 已有文案可直接用）；`NothingToStop` 分支文案保留。
5. 回归：现有夹具 `nt_channel_dispatch.rs:1185-1207,1643-1733,1858-1915` 语义保持（登记表 RAII、三态），新增「后台跑轮中 `/stop` 返回 Signalled」集成测试。

**P1（完整）**：
1. 收敛为 DESIGN-CHANNEL §11 形态：poller 单线程 + 有界 worker 池（`N = min(4, available_parallelism)`）+ 全局队列。
2. `mark_seen` 移 worker 端；`download_attachments` 语义确认留 T0。
3. 优雅退出：C1/C2 检查点 bail，主线程 join worker；`nt_channel_serve.rs:595,602` 的租约续租律落地。
4. 跑轮中态完整产品化：`InboundOutcome::Turn` 携带 `task_id`，`/status` 能报「running」；`sweep_pending` 覆盖 running 超时。
5. `nt_smoke.sh` 第 2 步（`cargo test -p neotrix-neobot --lib`）纳入 CI。

## 5. 验收测试草案

1. **`/stop` 真停**：fake engine 阻塞在 hop 边界 → 起后台轮 → 另一线程调 `signal_run_cancel(convo)` → 断言返回 `StopState::Signalled`，轮次终态落 `TaskStatus::Cancelled`，outbox 出现「已停：…第 N 跳」回执。
2. **RAII 注销**：后台轮结束后 `signal_run_cancel` 返回 `NothingToStop { reason: "刚查过…" }`（登记已清）。
3. **同键覆盖**：同 convo 连发两轮，旧轮收尾不得误删新轮令牌（世代号守卫，`:151-165` 语义）。
4. ** per-convo 串行**：同 convo 两条消息不并发跑轮；不同 convo 可并发。
5. **outbox 幂等**：worker 完成 → `drain_outbox_once` 发一次；`sweep_pending` 不重复补发。
6. **崩溃路径**：worker 线程 panic → 任务落 `failed`，`/stop` 报 `NothingToStop`，登记表无残留。
7. **`nt_smoke.sh`** 整跑留档（agent C §4 的未闭环项一并关闭）。

---

需主人拍板的两个关键决策点：① P0 采用「每会话后台线程」两段式还是直接上有界 worker 池（B 形态）？② `/stop` 回执措辞与「跑轮中」态对用户的呈现（沿用 `Signalled` 文案 + `TurnStatus` 是否新增 `Running` 变体）。

## 拍板（2026-10-08，按长期演化最优解裁决）

- **选型：有界 worker 池 + per-convo cancel token**。每会话一线程在长会话/多 IM 平台下扩展性差；worker 池是唯一面向长期演化的形态（可配并发、可监控）。P0 可先用 2~4 worker 的最小实现， seam 留好。
- **回执措辞**：`/stop` 成功回 `已停止（进行中任务已取消）`；无进行中任务回 `当前无进行中的任务`（不引入 `TurnStatus::Running` 新态，避免状态机膨胀）。
