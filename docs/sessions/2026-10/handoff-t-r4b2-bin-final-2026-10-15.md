# Handoff：T-R4b-2 wait 端点 + bin 终决摘除（2026-10-15，主令即刻解决）

## 1. 会话标识
- 分支：`feat/multi-agent-absorb-2026-10-08`（共享工作树，多窗并行）
- 本窗提交：`0c7125a31`（wait 门 + bin 终决 + 总览，HEAD）
- 用户令：先提交（无残留已验）→ 全权负责、无主 48h 限制 → 即刻解决前置、
  一次性修复所有任务。

## 2. 目标（一句话）
bin 断裂主令即决（不等属主）+ 方案 §6 T-R4b-2 wait 端点落地。

## 3. 已完成
- **bin 终决 ✅**（parked 转正摘除）：三实证（成环 / neobot 无 otel 依赖 /
  `init_otel_from_env` 零生产调用方）⇒ `#[cfg(any())]` 尸体删除，改 9 行
  注记留史（锚 `parked-otel-b5`，`git log -S` 可查）。`--all-targets`
  双档 0 error。
- **T-R4b-2 ✅**（GAP-3 有损映射的修复面）：`GET /v1/turn/{run_id}`
  （对标 OpenClaw `agent.wait`）三铁律——wait-only 只读 / 无行 404 /
  终态透传不翻译。真网关壳 hermetic 门（跑轮→取 id→GET 200 真值 + 404 +
  只读双钉：行数 + status）。
- 变异三红：M-w1（状态 to_uppercase）/M-w2（无行回 200）/M-w3（GET 内真跑
  轮写同库）。
- **门教训（如实记，两轮假绿）**：写探针先试 `cancel_task`（done 行
  n=0 静默无写）→ 假绿；再试 `mark_outcome_unknown`（只扫 running 行）→
  假绿。⇒ 只读断言必须用**必写路径**（同库真跑轮）。已写进门内注记。
- 总览 §C 增 8/9 两条。全量 **1034+0 / 1065+0**。

## 4. 正在改的文件（关键！逐个列）
无。2 码 + 1 总览已提交。

## 5. 下一步（按优先级序）
1. **T-R4b-3** per-turn `hop_timeout_secs`（body 字段 → RunContext 覆盖；门：
   长轮不被误杀 + per-turn 优先于 env）。
2. **T-R4b-1** 审批暂停预算（Ask start/pause 挂点）。
3. R2 根治（hub 落盘）→ R3 → R4b 剩余 → R4c/d → R5 → R6。
4. T5/key 等待；DSH turn/end 联席。

## 6. 阻塞点
- hub 仍 `M`（他窗）；T5/key 外部等待。bin 已终决，不再阻塞。

## 7. 给接手会话的话
- T-R4b-3 设计已定（R4B-DESIGN 档 §3）：`RunContext` 加 `hop_timeout_secs:
  Option<u64>` + `hop_timeout_secs()` 钳制口径复用；构造点全仓 <8（grep
  `RunContext {`），破坏面小。
- 只读型门（wait 面）的写探针必须选**必写**动作，别用带前置条件的 UPDATE；
  这条已两次实证（cancel/sweep 皆静默 n=0）。
- edit 大块插入仍会吞闭合/冒头（本窗 4 次）——每步 `cargo check`，别只 grep。

## 8. 收工自查（必填）

### 8.1 worktree 去向
- 未新建；仅主工作树。

### 8.2 未提交改动的去向
- 本窗 3 文件对应 `0c7125a31`，全干净；其余全他窗。探针零残留
  （`probe-mw3|write-me|M-w3` grep 验）。

### 8.3 门状态
- `--all-targets --features gateway-http`：0 error；全量 1034+0 / 1065+0
  （含 wait 门；`turn_wait三态` 单跑 + 全量双验）。
- 他窗红：引入 0。bin 格：已转绿（终决非 parked）。
