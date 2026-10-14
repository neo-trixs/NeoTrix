# R4b 设计前置（2026-10-14）：聊天三约束 + 状态真源 + 跳超时 UX

> 依据：`DEDSH-RECONSTRUCTION-2026-10-14.md` §3 Q1/D2 与 GAP-3 有损映射、
> B1/B2/B3 已落地实事。本档只做设计（不越序写码）；R4b 开工令到即照此实现。
> 所有断言今日均为代码实证（`cargo check/test` 绿基线 1034+0 / 1064+0）。

## 1. 状态真源：nth task 表（Q1-A，打分 0.86±0.07）
- **不读 DSH `turn/end` 判 nth 状态**：GAP-3 有损映射实证——nth 取消 → DSH
  记 `completed`（nthProxyTurn 尾），blocked 语义未对齐。
- 读 `tasks` 表（`nt_store_tasks`）：status ∈ done/failed/pending/cancelled/
  outcome_unknown；C4 已钉死 turn→task 映射（cancel→Cancelled、Blocked→Failed、
  Continue/NeedsClarification/Waiting→Pending）。
- UI 轮询入口：既有 `neobot task` CLI + R4a viewer；R4b 另加 `agent.wait` 式
  端点（T-R4b-2）：`GET /v1/turn/{run_id}` → {status, error?, frames?}。

## 2. 取消链路（Q3-A，0.84±0.07；B2c 已活验）
- 链路：DSH abort fetch → hyper 丢 handler future → `CancelOnDrop`/看门置旗
  → C1/C2/B1 → C4 落 Cancelled + 反 Waiting。**R4b 只需接按钮，不重验链路**。
- 前端契约：POST /v1/turn 拿 run_id；断开/取消 = 关 SSE（已在 GAP-3 有损
  段记录：DSH 侧会报 error，nth 侧 Cancelled —— 以 nth task 表为准）。

## 3. 跳超时 UX（T-R4b-3，**已于 2026-10-15 落地**，见下）
- 现况（落地后）：B3 看门默认 120s（单发回落）⇢ per-turn 覆盖已通：
  `/v1/turn` body `hop_timeout_secs`（1..7200 钳制，越界/非数字 fail-closed）
  → `RunContext.hop_timeout_secs`（新增字段 + `RunContext::new()` 便捷构造，
  14 构造点零 clerical 面）→ 跳看门**per-turn 优先 env**（M-h1 红证）。
- 仍缺（**T-R4b-1 重定性，2026-10-15**）：Ask 等待暂停预算 —— 实证 neobot
  headless 路径下 Ask **不阻塞**（`nt_agent.rs:1237-1247`：无审批人即按拒
  处理并继续本轮）⇒ 不存在“等待期”，无预算可暂停。S1（OpenClaw）的
  approval-pause 语义**在其有 UI 审批人的前提下**成立；本仓该前提缺位。
  ⇒ T-R4b-1 转入 **R4c（workbench/审批 UI）出口后再评**，不阻塞 R4b。
  到时的真实缺口 = “审批 UI 引入阻塞等待后，等待期须暂停 attempt 预算”，
  挂点在审批 UI 的 wait 起止，而非现在的 run_loop。
- ACP/IM/channel 侧未接 per-turn（只有 /v1/turn 面）：需要时构造 ctx 后
  `ctx.hop_timeout_secs = Some(n)` 一行即可（B2c 已把 ctx 直达各调用点）。

## 4. R4b 开工检查单（按序）
1. ✅ T-R4b-2 端点（runId → task 状态；terminal replay 一致性门）—— 2026-10-15 落。
2. ✅ T-R4b-3 跳旋钮（per-turn 覆盖 + env 回显；长轮不被误杀门 + 覆盖优先门）。
3. ✅ T-R4b-1 重定性：headless 无审批等待期 ⇒ 转 R4c 后再评（见 §3 注）。
4. must-carry **三件全齐**（T-R4b-2/3 落 + T-R4b-1 消解）⇒ R4b 无剩余前置；
   R4b 开工等 R2→R3 链，不越序。

## 5. 非目标（不进 R4b）
- DSH 侧 error 语义修正（对端仓，待联席，方案 §7 开题）；
- evals（T-RX-1，R+ backlog）；多租户 teams（延期 R6 后，方案 §3）。
