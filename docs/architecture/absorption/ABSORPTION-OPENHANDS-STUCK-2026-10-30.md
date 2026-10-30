# 吸收：OpenHands StuckDetector → `nt_stuck_detect`（2026-10-30）

> 外部技术：OpenHands `software-agent-sdk` 的会话级空转检测（`StuckDetector`）。
> 许可：MIT（`raw.githubusercontent.com` 取原文核对，2026-10-30）。
> 方式：只取机制与阈值口径，**零代码复制**（NTS-B10.1 URL-only）。
> 定位：补 `nt_cockpit` 的 `stall` 缺口 —— 原来只看落账计数（审批连击 / 任务重试 /
> 转录修剪 / 配额熔断），看不到「同一件事被原样做了很多遍」。

## 1. 为什么是我们缺的（不是竞品有就抄）

`stall` 的四类计数信号有一个共同盲点：**每一跳看起来都正常**。
模型把同一条回复写三遍、用同一组参数撞同一个 `permission denied`，在
`steps(n, tool, ok, output)` 的计数里都是「又完成了一跳」——`attempts` 不涨、
`ok=false` 也只有一条。这类空转只有**看内容序列**才认得出。

## 2. 上游契约（原文核对）

`stuck_detector.py` 的模块注释列出五类模式，`types.py` 给出默认阈值：

| 上游模式 | 默认阈值（`StuckDetectionThresholds`） | 判据要点 |
|---|---|---|
| 重复 action-observation | `action_observation = 4` | 最近 4 个动作相同且 4 个观察相同 |
| 重复 action-error | `action_error = 3` | 判据是 `streak > threshold` ⇒ 第 4 次才触发；连击在第一个不同错误处断开 |
| 代理自言自语 | `monologue = 3` | 最后一条用户消息之后连续 3 条 agent 消息 |
| 交替 action-observation | `alternating_pattern = 6` | `[A,B,A,B,A,B]`，`i` 与 `i+2` 相等 |
| 上下文窗口错误循环 | 无（上游 `return False` + TODO） | 本仓不照搬（见 §3） |

扫描窗口：`MAX_EVENTS_TO_SCAN_FOR_STUCK_DETECTION = 20`。
上游按 `llm_response_id` 把并行调用折成一次尝试；同一响应的多个动作不重复计数。

## 3. 我方落点与差异

| 上游 | 我方 | 差异 |
|---|---|---|
| `action_observation` | `detect_steps` | 上游比 `action + thought`，我方比 `tool + output`（`steps` 不存参数） |
| `action_error` | `detect_steps` | 同上；错误文本**精确相等**才判连击 ⇒ 带 id/时间戳的近重复不判（宁可漏报） |
| `monologue` | `detect_messages` | 压缩摘要行（`compaction_head_seq` 有值）不计入也不打断（对齐上游 `CondensationSummaryEvent`） |
| `alternating` | `detect_steps` | 同 `action_observation` 的比较口径 |
| 上下文窗口错误循环 | 不照搬 | `nt_cockpit` 已有「转录修剪 N 次 / 工具输出降级 N 次」的**已落账**计数；上游该模式本身就是 stub |
| 按响应折叠 | 按 `steps.n` 折叠 | 同一跳里工具/成败/输出不一致 ⇒ 不参与重复判定（并行调用了不同工具不算「同一动作」） |
| nudge 文本（引导模型换路） | 未做 | 我方只**披露**，不注入提示词；这是明确缺口，不是已完成 |

## 4. 接线（生产消费者）

- CLI：`neobot cockpit --convo <id> --json` → `nt_cockpit::snapshot` 的 `stall`。
- 转录层只在给了 `--convo` 时读（消息是按会话存的）。
- 步骤层只扫 **running** 任务，上限 `MAX_STALL_TASK_SCANS = 10`（快照被界面轮询，
  不能随库里在跑任务数量线性变慢）。
- 只披露，**不改交付门色**：空转是观察，不是质量背书。

## 5. 证据/引文

外部真源（2026-10-30 取原文核对，MIT）：

1. https://github.com/OpenHands/software-agent-sdk/blob/main/openhands-sdk/openhands/sdk/conversation/stuck_detector.py — 五类模式、`MAX_EVENTS_TO_SCAN_FOR_STUCK_DETECTION = 20`、`_action_error_streak` 断链规则、`_is_stuck_monologue` 的 `CondensationSummaryEvent` 跳过、`get_action_error_nudge`。
2. https://github.com/OpenHands/software-agent-sdk/blob/main/openhands-sdk/openhands/sdk/conversation/types.py — `StuckDetectionThresholds`：`action_observation=4` / `action_error=3` / `monologue=3` / `alternating_pattern=6`；四者均 `ge=1`。
3. https://raw.githubusercontent.com/OpenHands/software-agent-sdk/main/LICENSE — `MIT License`，`Copyright (c) 2026 OpenHands contributors`（HTTP 200 实测）。

仓内落点（行号为 2026-10-30 落盘后 `rg` 实测）：

- 落点：`crates/neotrix-neobot/src/nt_stuck_detect.rs:155` — `detect_steps`（action-observation / action-error / alternating）。
- 落点：`crates/neotrix-neobot/src/nt_stuck_detect.rs:232` — `detect_messages`（monologue）。
- 落点：`crates/neotrix-neobot/src/nt_stuck_detect.rs:51` — `SCAN_WINDOW = 20` 与四条阈值常量（53/55/57/59）。
- 落点：`crates/neotrix-neobot/src/nt_cockpit.rs:354` — 转录层接线（`detect_messages`）。
- 落点：`crates/neotrix-neobot/src/nt_cockpit.rs:396` — 步骤层接线（`detect_steps`，只扫在跑任务）。
- 落点：`crates/neotrix-neobot/src/lib.rs:193` — 模块导出。

## 6. 验证（可复跑）

- `cargo test -p neotrix-neobot --lib nt_stuck_detect` — 14 passed。
- `cargo test -p neotrix-neobot --lib nt_cockpit` — 11 passed（含 3 条新接线测试）。
- 变异证据（去掉守卫必见红，已实测并还原）：
  1. `detect_steps(&steps)` 改成 `detect_steps(&[])` ⇒ `repeated_failing_step_shows_up_in_stall` 红；
  2. `detect_messages(&recent)` 改成 `detect_messages(&[])` ⇒ `monologue_shows_up_in_stall_without_reddening_the_gate` 红。
- 端到端（真 CLI + 真 SQLite 文件，非单测夹具）：临时 `HOME` 下 `neobot doctor` 建库，
  插入 1 会话 / 1 user + 3 assistant 消息 / 1 running 任务 / 4 条同一错误步骤，跑
  `neobot cockpit --convo c-demo --json` 输出两条 stall 行且 `gate.state = green`。
- `cargo test -p neotrix-neobot --lib` — 1650 passed / 1 ignored。
- `bash plugins/scripts/check-fmt-baseline.sh --strict` — 本文件相关两个 `.rs` 已不在新增漂移名单。
