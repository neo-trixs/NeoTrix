# Handoff — LLM 流式 usage 全链修复（usage-stream 窗口）

## 1. 会话标识

- 窗口：usage-stream（本会话）
- 分支：`feat/multi-agent-absorb-2026-10-08`（提交未 push）
- 交接时间：2026-10-19 13:59 CST（`date` 现取；含 P1/P3 追加）

## 2. 目标（一句话）

从底层修复 NeoTrix LLM 调用的 token/缓存记账缺陷 —— **所有流式调用的
usage 此前恒为零**（每块 `Usage::default()` 占位或整段丢弃），本地
（ollama / llama.cpp 兼容口）与第三方（anthropic / openai / 免费池）一视同仁地补齐。

## 3. 已完成

- **提交 `b8c4254fc`**（`git cat-file -t` = `commit` 硬验；`5 files changed, +510/−28`）：
  - `neotrix-core/src/l1_action/nt_io/nt_io_provider/anthropic/anthropic.rs`（+139/−8）：
    `usage_from_parts` 唯一源（非流式/流式共用）；`StreamUsageAccum`
    累积 message_start(input) 与 message_delta(output)；message_delta /
    message_stop 终块携带真实 usage。
  - `neotrix-core/src/l1_action/nt_io/nt_io_provider/openai/openai.rs`（+105/−9）：
    流式声明 `stream_options.include_usage`；choices 为空的纯 usage 块
    捕获后以末块回传；别名链 `prompt_tokens_details.cached_tokens` →
    `prompt_cache_hit_tokens`（DeepSeek），total 缺失回退 prompt+completion。
  - `neotrix-core/src/l1_action/nt_io/nt_io_provider/ollama/ollama.rs`（+47/−11）：
    done 终块读 `prompt_eval_count`/`eval_count`，与非流式同源 helper。
  - `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/routing/free_providers.rs`（+144/−0）：
    Groq/OpenRouter/Cerebras 同 openai 处理；Pollinations parse-only（匿名代理不入标准字段）。
  - `crates/neotrix-neobot/src/nt_http_engine.rs`（+75/−0）：引擎 chat_body 流式声明 include_usage + 抓 body 证据测试。
- **测试证据**（同一工作树，2026-10-19 实测）：
  - 全量 `cargo test -p neotrix --lib` = **14201 passed / 0 failed / 41 ignored**（EXIT=0；输出内已列本提交新测试）。
  - `cargo test -p neotrix-neobot --lib` = **1136 passed / 0 failed**（含新测试 `stream_body_declares_include_usage`）。
  - 定向：anthropic 5/5、openai 4/4、ollama 2/2、free_providers 2/2。
- **锁审计**（改 `.rs` 后重跑）：`[lock-audit] 扫描 neotrix-core/src — 可疑 0 处`。
- **归属自查**（L9：提交后 `git log -S`）：`StreamUsageAccum` / `usage_from_ollama_json` /
  `include_usage` 三串全指 `b8c4254fc`，无他窗夹带（提交前 numstat 前后对照一致）。
- 主题归位：本修复是 **T4「token 记账诚实化」的流式面延伸**；`ABSORPTION-VALUE-TASKS-2026-10-19.md`
  归吸收窗口维护（近 3h 内其有改动，本窗未动）；T5/T6 未动。

### 3.1 P1 追加：gateway 流式记账回填（原 §5 第 1 项，同日完成）

- **提交 `d144d5001`**（`2 files changed, +236/−10`，与提交前 numstat 预期 228/6+8/4 精确一致）：
  - `gateway/mod.rs`（+8/−4）：`GatewayV2.{states,cost_tracker}` Arc 化 —— 泵任务需跨
    `tokio::spawn` 持有句柄；唯一构造器 `new()` 改 2 行，55 处访问点经 Deref 语义不变。
  - `gateway/execution.rs`（+228/−6）：新增 `meter_stream_usage` 抄表泵 —— 原样透传
    provider 流，流终了按非流式同口径补四账（ProviderState 健康/速率限流、免费池、
    cost_tracker）；usage 取最后一个 `total_tokens>0` 块，无 usage 不臆造；流中途 Err 块
    按 Err 口径记失败；消费者提前弃流仍补已观测用量。接线两个出口：
    `stream_complete_with_selection` 主链 + `attempt_aggressive_retry_stream`。
    observer 事件保持现状（受理时已 fire 一次；泵不重复 fire，防调用计数翻倍）。
- **测试证据**：
  - 新增 3 测试全绿（`gateway::execution::tests` 4/4）；
  - **变异探针实测**：拔掉两处接线 ⇒ 3/3 见红（`left: 0, right: 1`），探针已还原
    （`rg MUTATION-PROBE` = CLEAN）—— 非"结构上不可能失败"；
  - 全量 `cargo test -p neotrix --lib` = **14207 passed / 0 failed / 41 ignored**（13:2x 实跑）；
  - `cargo check --all-targets -p neotrix` 绿（bin/tests 目标含 GatewayV2 使用者）；
  - 锁审计重跑：**可疑 0 处**；归属自查 `git log -S meter_stream_usage` 唯一命中 `d144d5001`。

### 3.2 P3 追加：anthropic 断流兜底（原 §5 第 3 项，同日完成）

- **提交 `30b4c11d1`**（`1 file changed, +168/−0`，与提交前 numstat 预期一致）：
  - 终块已发守卫 `usage_emitted`（message_delta 工具块 / message_stop 两分支置位）；
  - 循环自然结束处兜底：`dead_stream_terminal_usage`（纯函数判据：未发终块 &&
    `total_tokens>0`）+ `emit_dead_stream_terminal_usage`（异步发送助手，可单测发送侧）；
  - 场景：流在 message_delta/message_stop **前**中断 ⇒ 此前已观测计量（input+cache_read）
    漏账（下游按「末块携带 usage」消费）；现补发纯 usage 收尾块（finish_reason=Unknown，
    防双份 + 防臆造两道守卫）。
- **测试证据**：+3 测试（判据三态 / 发送侧 / **本地 TCP 断流端到端**——std TcpListener 假
  服务器发 message_start 后断连，覆盖循环末尾接线行本身）；**变异探针实测**：拔掉接线行
  ⇒ e2e 见红于预期断言（"断流后必须收到兜底 usage 块"），探针已还原
  （`rg MUTATION-PROBE` = CLEAN），复跑 8/8 绿；
  全量 `cargo test -p neotrix --lib` = **14210 passed / 0 failed / 41 ignored**；锁审计 0 处。

## 4. 正在改的文件

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| （五个文件见 §3） | 全部完成并验证 | 已提交 `b8c4254fc` |
| gateway `mod.rs` + `execution.rs`（§3.1） | 全部完成并验证 | 已提交 `d144d5001` |

本会话无遗留未提交改动。

## 5. 下一步（按优先级排序）

1. ~~**gateway `execution.rs` 流式路径记账回填**~~ ⇒ **已完成，见 §3.1（`d144d5001`）**。
2. ~~**anthropic 断流边缘态**~~ ⇒ **已完成，见 §3.2（`30b4c11d1`）**。
3. **neobot `ChatUsage`/`TokenUsage` 缓存字段 —— 侦察后降级为条件项**（2026-10-19 实测）：
   `TokenUsage` 落 neobot ledger **DB 表**（`nt_store` 有 ledger_sums / ledger_sums_by_actor /
   ledger_degraded_counts 聚合链 + `neobot ledger` CLI 显示）⇒ 加列 = schema 迁移 + 聚合 +
   显示三处联动，且新列当前**无消费方**（`cost_usd` 恒 0.0 存根，无定价模型）。
   ⇒ 触发条件：定价模型 / 成本对账落地时一并做（避免再造「声明无读者」的反模式）。
4. **回访点（条件触发）**：任一 provider 对 `stream_options` 报 400（严格拒未知字段的
   小众服务器）⇒ 该 provider 回退 parse-only，一行改动。
5. （外围）远程 push 未做（多窗共享分支，按需）。

## 6. 阻塞点

无。

## 7. 给接手会话的话

- 恢复命令：先读本文件 → `git status --short` / `git diff --stat` 核对 → 再动手。
- **共享工作树风险**（本会话结束时的他窗在途未提交，⛔ 勿动勿提交）：
  `desktop-ui/*`（7 文件）、`neotrix-core/Cargo.toml`、`bin/experience*`（3 文件）、
  `nt_act/nt_act_trade/nt_trade_store.rs`、`nt_dialogue_tui.rs`、`nt_tui_app.rs`、
  `.neotrix/capability_registry.json`、`?? neotrix-core/tests/nt_trade_pg_e2e.rs`。
- 他窗 worktree：`.worktrees/ntprobe_l9`（2 脏文件、近 3h 活跃）—— ⛔ 勿 prune。
- 纪律：`git commit --only <显式路径>`；提交后 `git log -S` 自查归属；
  改 `.rs` 后 `nt_lock_audit.py` 重跑。

## 8. 收工自查（必填）

### 8.1 worktree 去向

- `sh plugins/scripts/ops/nt_worktree_gate.sh check` 输出（2026-10-19 12:44 现跑，GATE_EXIT=4）：

```
/Users/neo/Downloads/neotrix/.worktrees/ntprobe_l9 | cb0d07cd7 | HEAD | 2 | 1878M | 1808M | YES
[worktree-gate] ⚠️  1 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 1 个 worktree 的未提交改动**不在任何提交里**：.worktrees/ntprobe_l9
[worktree-gate] ℹ️  **主树**：13 处未提交 | target 33735M（只报告，不影响退出码）
```

- 本会话**新建** worktree：**无**。

| worktree | 用途 | 去向 |
|---|---|---|
| `.worktrees/ntprobe_l9` | L9/`/vim` 他窗探针（非本窗） | 仍活跃（近 3h 有 .rs 改动）⇒ 移交其窗口 |

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| §3 五文件 | 流式 usage 全链 | ☑ 已提交 `b8c4254fc` |
| §3.1 两文件（gateway） | 流式记账回填泵 | ☑ 已提交 `d144d5001` |
| §3.2 文件（anthropic） | 断流兜底补账 | ☑ 已提交 `30b4c11d1` |
| §7 所列他窗文件 | 桌面 UI / trade / TUI vim 等 | 他窗在途，本会话未动（不属本窗去向义务） |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**4**（警告级；本窗面已净，警告均为他窗在途件）。
- 提交前是否跑过全量：☑ 是 —— `cargo test -p neotrix --lib`（14201/0 → P1 后 **14207/0** →
  P3 后 **14210/0**）、`cargo test -p neotrix-neobot --lib`（1136/0）、定向 ×6、
  `cargo check --all-targets`（P1 后）、锁审计 0 处（P1/P3 后各重跑一次）。
- 门红归因：**无本窗红**。补充实录：全量首跑（12:1x）有他窗 WIP 红 1 例
  （`nt_tui_app::test_slash_vim_keys_reach_machine_and_close_writes_back`，断言
  `VIM:NORMAL`，其文件当时脏且单跑复现）——其 `/vim` 落地后本提交后全量已转绿，
  无需再查。

### 8.4 记录硬核验（2026-10-18 增）

- ☑ **关键动作当轮硬验**：`git cat-file -t b8c4254fc…` → `commit`（对象库裁决）；
  提交前后 numstat 对照一致（139/8, 105/9, 47/11, 144/0, 75/0）；落盘计数实况
  （`include_usage`×3 / `final_usage` 块×4 / 深浅循环锚 3+1）。
- ☑ **时间戳实测**：`date` 现取 = 2026-10-19 12:44 CST（提交时间 12:43:48 +0800）。
- ☑ **三载体对账**：TODO.yml 未动（他域，本窗无滞留）；session 工单=本文件 §4；
  状态表「零已完成滞留」（本窗完成项全部入 `b8c4254fc` + `d144d5001`）。
- ☑ **P1 追加硬验**（2026-10-19 13:34 现跑）：`git show --stat d144d5001` = 2 files
  +236/−10；提交前 numstat 预期（228/6、8/4）与提交后精确一致；`git log -S meter_stream_usage`
  唯一命中 `d144d5001`（无他窗夹带）；变异探针实测拔线 ⇒ 3/3 见红后已还原（CLEAN）。
- ☑ **P3 追加硬验**（2026-10-19 13:59 现跑）：`git show --stat 30b4c11d1` = 1 file
  +168/−0（numstat 预期一致）；`git log -S dead_stream_terminal_usage` 唯一命中；
  变异探针（拔接线行 ⇒ e2e 红于预期断言）已还原 CLEAN；全量 14210/0 实跑。
