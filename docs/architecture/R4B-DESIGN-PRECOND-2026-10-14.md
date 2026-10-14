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

## 3. 跳超时 UX（T-R4b-3，D2 差集项）
- 现况：B3 看门默认 120s（单发回落），30min 级长轮必被误杀（B3 已判）。
- 设计：① 环境旋钮 `NEOBOT_HOP_TIMEOUT_SECS`（已有）文档化 + UI 只读回显；
  ② per-turn 覆盖（body 字段 `hop_timeout_secs`，1..7200 钳制）—— R4b 期实现，
  后端已在 `hop_timeout_secs()` 留了钳制口径（`nt_turn_assist` 单测已钉）；
  ③ Ask/审批等待**不暂停**预算（S1 对比项，T-R4b-1：本档指出是 R4b 已知缺口，
  实现在 Ask 生命周期挂 start/pause，属 T-R4b-1 票，不阻塞 T-R4b-3）。

## 4. R4b 开工检查单（按序）
1. T-R4b-2 端点（runId → task 状态；terminal replay 一致性门）；
2. T-R4b-3 跳旋钮 UI 面 + per-turn 覆盖（含长轮不被误杀门）；
3. T-R4b-1 审批暂停预算（Ask start/pause 挂点）；
4. must-carry 回归：①②③ 各配单测 + 变异；三道门齐才可谈切流（R4d）。

## 5. 非目标（不进 R4b）
- DSH 侧 error 语义修正（对端仓，待联席，方案 §7 开题）；
- evals（T-RX-1，R+ backlog）；多租户 teams（延期 R6 后，方案 §3）。
