# Handoff：遗留统一修复（null 收敛 + hyper 实证 + R2 复核，2026-10-14 晚）

## 1. 会话标识
- 分支：`feat/multi-agent-absorb-2026-10-08`（共享工作树，多窗并行）
- 本窗提交：`e823a68e4`（null 收敛 + hyper 记账，HEAD）+ `7e8bfd7f3`（上窗 B2/B3 交接）
- 用户令：取消 P0-4 时钟（已闭环）→ 执行后续 → 本窗：前置修复 + 统一修复遗留。

## 2. 目标（一句话）
附带账 null 不对称收敛 + B2c hyper 假设转 vendored 证据 + R2 状态复核。

## 3. 已完成
- **null 收敛 ✅**（`e823a68e4`）：`ToolCall::wire_arguments()` 同源
  （null⇒`"{}"`，其余 `to_string()`，`wire_name` 同族），网关/引擎两转发出
  改调它（22+/6-，根治“各写一遍漏分支”类漂移）。3 门：
  本体 + 转发接线 + 既有网关空参数门；M-N1 双红 / M-N2 分红（接线红、本体绿）。
  全量 1030+0 / 1060+0。
- **hyper 实证 ✅**（零码改，记账）：图内 hyper v1.11.1（`cargo tree` 实证，
  axum 0.8.9 下游）——`Server.in_flight` 所有权（`dispatch.rs:49`）+
  `poll_catch` 任一连接错即 Shutdown（`:128-140`）⇒ 对端 RST/FIN 必丢 handler
  future ⇒ `CancelOnDrop` 必触发。H1 已验；H2 同构未逐行读（如实记）。
  票据未 gate 项注记同步更新（机制已验、接线行仍无单测钩子）。
- **R2 复核 ✅（维持阻塞）**：`nt_capability_hub.rs` 仍 `M` 未消，
  内容为他窗 `hub::`→`nt_hub::` 重命名半途（13+/13- 对称）—— 不碰。
  差分限域止血继续有效。

## 4. 正在改的文件（关键！逐个列）
无。本窗 4 文件（3 码 + 票据）已提交；teardown 无残留（单测内桩，无进程）。

## 5. 下一步（按优先级排序）
1. **R2 根治**（待他窗 `nt_capability_hub.rs` 落盘；WIP 内容为纯重命名，
   消后可动手）。
2. **R4b 聊天**（R1 已出口 B1/B2/B3，待 R2→R3 链）。
3. T5 真机 / ④key 等待。

## 6. 阻塞点
- 无新增。R2 他窗阻塞依旧（本窗复核确认非我方可解）。

## 7. 给接手会话的话
- `wire_arguments` 即 OpenAI 转发参数的**唯一真源**：后人改 arguments 形状
  只改它（两处调用方自动跟进）；`wire_name`（名）+ `wire_arguments`（参）
  成对出现，缺一即新的不对称。
- 单测作用域教训：新门先看同模块既有用例的 `use` 惯例（本窗两次 E0422：
  `TranscriptItem` 等需函数内 `use`，与邻 USE 法一致）。
- hyper 证据只读 vendored（`~/.cargo`），零改动；换 hyper 大版本重验
  `in_flight` 所有权链。
- AGENTS.md 路径勘误已生效（`plugins/scripts/` 前缀），本窗锁门即走新路径。

## 8. 收工自查（必填）

### 8.1 worktree 去向
- 本会话未新建 worktree；仅主工作树。

### 8.2 未提交改动的去向
- 本窗 4 文件对应 `e823a68e4`，`-- <4 文件>` 全干净。其余脏项全他窗
  （含 R2 的 hub 文件），未碰。探针零残留（M-N1/N2 当场还原，已验）。

### 8.3 门状态
- `cargo test -p neotrix-neobot --lib`：1030+0；
  `--features gateway-http`：1060+0（本窗 2 新门在内）。
  `cargo check` 绿；`nt_lock_audit.py` 沿用 0（本窗后未改码？⛔ 如实纠正：
  本窗改了 3 码文件但该门只扫 neotrix-core/src —— 覆盖面外，
  不冒充为本窗码做了审计。见 §7 教训：门面要如实）。
- 他窗红：本窗引入 0。
