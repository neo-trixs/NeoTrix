# R4c 录屏用例规约（设备日执行清单，2026-10-16）

> 定位：路线图“R4 每刀 5–10 个录屏级用例：同一操作双 UI 结果一致”的
> 设备无关部分。设备日只剩“按单执行 + 录屏”，不再现场编用例。
> verdict 口径一律是**状态/字节**，不是“看着像”（路线图 §5 禁令）。
> 每例标执行面：`[脚本]`（现 harness 可跑）/ `[设备]`（需真机/双 UI 活体）。

## A. 审批往返（Plan 全链，R4c 核心，4 例）

| # | 操作 | nth 预期 | DSH 预期 | verdict | 面 |
|---|---|---|---|---|---|
| A1 | Plan 轮产生调用 → 队列出现 finding | `approvals_pending` 新增 1 行，`decision=null`，detail 含 `plan_id/calls[]`（P3 行内展开逐条可见） | 同操作旧面表现（录制基线） | 行数+1；`finding_id` 非空；calls 条数=模型调用数 | 设备 |
| A2 | 点“单次批准” → 下一轮执行 | 行变 `✓ 已批准·human`；下一轮 steps 出真实输出；审计行 `plan=<id> consumed` | 同上基线 | verdict 回显 + audit 标签 + 输出字节 | 设备 |
| A3 | 点“拒绝” → 调用永 hold | 行变 `✕ 已拒绝`；后续同调用轮 steps 为 awaiting，不执行 | 同上基线 | 无执行输出；状态机不复活（删 plan 重提是人的事） | 设备 |
| A4 | 重放已批调用 | 第二次同调用 hold，审计 `plan=<id> replay-held` | 同上基线 | 不重放（P2 消费语义） | 设备 |

## B. 聊天（R4b，3 例）

| # | 操作 | nth 预期 | DSH 预期 | verdict | 面 |
|---|---|---|---|---|---|
| B1 | 发一轮纯文本 | 回复 + `set_turn_status(done)` 收尾；usage 进 ledger | 同操作基线 | 回复非空；终态 Done；费用行 measured | 设备 |
| B2 | 流式中取消 | delta 停；`stopped by user at hop N/M`；任务 Cancelled + 反 Waiting | 同操作基线 | 取消位置 hop 对齐；无悬空 tool_call（C2 汇总行） | 设备 |
| B3 | 工具轮（读文件） | steps 行原文输出；转录预算内 | 同操作基线 | 输出字节一致；失败走换路（`tool error:`）不断轮 | 设备 |

## C. 梯度/设置（R4c 设置 parity，3 例）

| # | 操作 | nth 预期 | DSH 预期 | verdict | 面 |
|---|---|---|---|---|---|
| C1 | 切 Manual 发读调用 | 首 hold 即停（Blocked）+ `manual-confirm` 文案；零执行 | 同操作基线 | 文案 + 零执行 + 停轮三同 | 脚本 |
| C2 | 切 Plan 发调用 | hold + finding + Waiting（P1–P4 全链同 A1–A4） | 同操作基线 | 同 A 组 | 设备 |
| C3 | 切 Bypass 发拒调用 | 执行 + 审计 `bypass=1`（不洗白） | 同操作基线 | 输出 + 审计标记同现 | 脚本 |

## 执行协议（设备日）

1. 先录 DSH 基线（nangate：只读审计/日志，不侵入源码），基线进仓版本化。
2. 同脚本打 nth 面，逐例按上表 verdict 判（红即停，修完重录基线，不改用例）。
3. 录屏文件与用例编号一一对应（`r4c-<A1..C3>.mp4`），审计行即文字证据。
4. `[脚本]` 两例（C1/C3）现即可用既有门复核（F2 真值表 + loop e2e），设备日只做双 UI 对拍。
