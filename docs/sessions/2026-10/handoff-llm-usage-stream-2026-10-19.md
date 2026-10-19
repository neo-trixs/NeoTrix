# Handoff — LLM 流式 usage 全链修复（usage-stream 窗口）

## 1. 会话标识

- 窗口：usage-stream（本会话）
- 分支：`feat/multi-agent-absorb-2026-10-08`（提交未 push）
- 交接时间：2026-10-19 15:42 CST（`date` 现取；含 P1/P3 追加 + P0/P1/P3 出口轮）

## 2. 目标（一句话）

从底层修复 NeoTrix LLM 调用的 token/缓存记账缺陷 —— **所有流式调用的
usage 此前恒为零**（每块 `Usage::default()` 占位或整段丢弃），本地
（ollama / llama.cpp 兼容口）与第三方（anthropic / openai / 免费池）一视同仁地补齐。

**下午追加（评测轮）**：就「只把需要 LLM 的问题丢给 LLM（必要性闸门）+ 出口始终
最优」求第一性评测 → 实测普查裁定「三腿模型」`体积 ≈ N（轮次）× C（每次上下文）×
P（档位）`，原方案覆盖 N/P、**漏了 C**（80% 体积发生在 >200K 上下文的调用里）⇒
按用户勾选落地 **P0 定标 + P1 接线（proxy_daemon 空网关修复）+ P3 配置单**，记账见 §3.3。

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

### 3.3 P0/P1/P3 出口轮（评测 → 定标 → 接线，同日完成）

**背景**：用户就「只把需要 LLM 的问题丢给 LLM（必要性闸门）+ 出口始终最优」求
第一性评测 → 实测普查裁定「三腿模型」`体积 ≈ N（轮次）× C（每次上下文）× P（档位）`，
原方案覆盖 N/P、**漏了 C**（80% 体积发生在 >200K 上下文的调用里）⇒ 按用户勾选
落地 P0（定标）/ P1（接线）/ P3（配置单）；P2 待数据、P4 待目标函数（见 §5）。

- **普查基线**（口径固化于 `nt_llm_census.py --json`；源表 `session_v2`/`session_message`）：
  666 会话 / 103,520 调用 / **26.92B tokens（96.7% cache_read）** / 单调用均值
  **250.4K**（中位 197.1K、最大 1016.2K）/ `>200K` 调用 51,291 次（占 50% 次数、
  **80% 体积**）/ 压缩 373 次仅覆盖 44 会话 / top1 会话 8,029 调用 × 均 357K ≈
  **2.86B（11%）**。全免费档、账面 $0 ⇒ 痛点 = 配额/速率/延迟，非账单。
- **提交 `23a2973aa`**（7 files, +498/−3）：
  - `plugins/scripts/ops/nt_llm_census.py`（新）：只读（`mode=ro`）+ `--json/--top/
    --selftest`；selftest PASS + 真库复跑通过。
  - `plugins/scripts/ops/OPENCODE-CONTEXT-DISCIPLINE.md`（新）：P3 配置单 ——
    机制诊断（`compaction.auto` 默认开，但触发点 = 上下文上限 −10% ⇒ 1M 模型
    约 900K 才触发，与实测形态吻合）+ 方案 A（1M 模型 `buffer: 850000` ⇒ ~150K
    触发）/ B（混用 128K 本地：不用 buffer，走手动 `api compact`）/ C（会话分裂
    纪律，全模型无关的最大杠杆）+ 测量三指标。⛔ buffer 不可配给 131K 本地模型。
  - `gateway/observability.rs`（+72）：egress telemetry 四件套（`egress_log_path` /
    `egress_event_line` / `append_egress_event_to` / `install_egress_observer`），
    JSONL 落 `~/.neotrix/llm_egress.jsonl`（`NEOTRIX_EGRESS_LOG=0/off` 关、
    `=PATH` 改路径）。已知盲区：流式 fire 时点 tokens=0（精确用量以 §3.1 回填泵账为准）。
  - `common/factory.rs`（+5）：`create_gateway_async` 安装 observer ——
    `set_observer` 此前仅定义、零调用点（「导出≠调用」又一实例，本次接入生产）。
  - `bin/proxy_daemon.rs`（+5/−2）：`GatewayV2::new()`（空网关：零 provider、
    缓存关）→ `create_gateway_async().await` —— 修复 127.0.0.1:8082 Anthropic
    格式代理「无出口」。运行时 e2e 未跑（副作用大，见 §5.8）。
  - `gateway/mod.rs`（+26）：测试 `test_egress_observer_jsonl_roundtrip`
    （安装 → 成功调用 → JSONL 单行 → 字段断言）。
  - `.neotrix/task-index.json`：llm-census `spec` 指针修正（原指向 gitignore 的
    `docs/notes/` ⇒ 改指入库的 `plugins/scripts/ops/OPENCODE-CONTEXT-DISCIPLINE.md`）。
- **测试证据**：`cargo check --all-targets -p neotrix` **EXIT=0**（14:50 实跑，含 bin）；
  全量 `cargo test -p neotrix --lib` = **14228 passed / 0 failed / 41 ignored**；
  定向 `test_egress_observer_jsonl_roundtrip` ok；**变异探针双红实测**：PROBE A
  （拆 `install_egress_observer` 接线）⇒ 红；PROBE B（拆写盘体）⇒ 红；还原后
  CLEAN + 复跑 ok（非「结构上不可能失败」）。锁审计重跑 **0 处**；
  `nt_find.py --audit` = 97 tasks 全存在 ✅。
- **并发半途红（L3 实录×2，均非缺陷）**：14:39 `nt-neocode-rules` E0027、
  15:22–15:30 `neotrix-types`/`neotrix lib` 19 错 —— 均他窗 WIP 中间态、分钟后自愈。
- **归属实录（L9 双例）**：① 本窗 task-index `llm-census` 条目**先被他窗
  `f8b0588d3` 扫进**（`--only` 取工作树内容，无法阻止）；② 本窗 `23a2973aa`
  落地后 **30 秒内** HEAD 被 `ff8f60bd3`/`adb4a9a02` 顶掉 ⇒ 恢复时 HEAD 非本窗，
  定位用 `git log -S`；③ 本提交自身反向校验（`-S install_egress_observer` /
  `-S nt_llm_census` 唯一命中）无夹带。

## 4. 正在改的文件

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| （五个文件见 §3） | 全部完成并验证 | 已提交 `b8c4254fc` |
| gateway `mod.rs` + `execution.rs`（§3.1） | 全部完成并验证 | 已提交 `d144d5001` |
| anthropic 断流兜底（§3.2） | 全部完成并验证 | 已提交 `30b4c11d1` |
| 出口轮 7 文件（§3.3） | 全部完成并验证 | 已提交 `23a2973aa` |

本会话无遗留未提交改动（15:44 `git status` 实测：10 处脏文件均为他窗在途 + 本文件自身）。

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
6. **P2 必要性闸门（shadow 先行）**：入口 = gateway egress（`meter_stream_usage`
   同层邻居）；先以出口账 + census 求「可机械替换率」下界；再白名单 enforce +
   kill switch + 合成夹具（门必须先证明会失败）。仅在 P0 数据落地后开工。
7. **P4 引擎分档 + 目标函数**：价格/配额真源（当前 `cost_usd` 恒 0 存根 ⇒ 评分器
   成本项零权重）；「请求类 → 最小充分引擎」映射；**sticky 会话路由**（逐轮换引擎
   会付切换税 + 缓存 TTL 风险）。本地 128K llama-server 是现成「廉价档」。
8. **proxy_daemon 运行时 e2e 未做**（descope：启动即装 Tor/起爬虫/代理池，副作用大，
   需受控环境手动跑）。判据：起 daemon ⇒ `curl 127.0.0.1:8082/v1/messages`
   （Anthropic 格式）得响应 + `~/.neotrix/llm_egress.jsonl` 增长。
9. **GenerationClassifier（默认关）/ `InferenceRouter`（零生产消费者）** —— 启用
   留待 P2/P4 数据后判定（避免再造「声明无读者」）。

## 6. 阻塞点

无。

## 7. 给接手会话的话

- 恢复命令：先读本文件 → `git status --short` / `git diff --stat` 核对 → 再动手。
- **共享工作树风险**（15:44 实测 10 处他窗在途，⛔ 勿动勿提交；以恢复日实况为准）：
  `.github/workflows/ci.yml`、`.neotrix/capability_registry.json`、`.neotrix/task-index.json`
  （他窗新条目）、`crates/neotrix-neobot/src/{bin/neobot.rs,nt_git.rs,nt_trade_mcp.rs}`、
  `desktop-ui/Cargo.lock`、`nt_shield_stealth_net/lan_router.rs`、
  `plugins/scripts/ops/nt_neobot_realprobe.py`、`?? docs/architecture/BROWSER-CHAIN-AUDIT-2026-10-19.md`。
- 他窗 worktree（15:42 gate）：`.worktrees/ntprobe_b11`（5 脏、近 3h 活跃）、
  `.worktrees/ui-relbuild`（1 脏）—— ⛔ 勿 prune，移交其窗口。
- ⚠️ **归属实录（本窗亲历，防下窗踩同坑）**：task-index 的 `llm-census` 条目先被他窗
  `f8b0588d3` 扫进提交；本窗 `23a2973aa` 落地 30 秒内 HEAD 即被他窗顶掉 ⇒ 定位本窗
  提交请用 `git log -S`，勿信 `HEAD`（HEAD 非本窗）。
- 纪律：`git commit --only <显式路径>`；提交后 `git log -S` 自查归属；
  改 `.rs` 后 `nt_lock_audit.py` 重跑。

## 8. 收工自查（必填）

### 8.1 worktree 去向

- `sh plugins/scripts/ops/nt_worktree_gate.sh check` 输出（**2026-10-19 15:42 现跑，GATE_EXIT=4**；12:44 版见 git 历史）：

```
/Users/neo/Downloads/neotrix/.worktrees/ntprobe_b11 | ea446b179 | HEAD | 5 | 4489M | 4419M | YES
/Users/neo/Downloads/neotrix/.worktrees/ui-relbuild | c821a63ac | HEAD | 1 | 2764M | 0M | YES
[worktree-gate] ⚠️  2 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 2 个 worktree 的未提交改动**不在任何提交里**
[worktree-gate] ℹ️  **主树**：14 处未提交 | target 17209M（只报告，不影响退出码）
```

- 本会话**新建** worktree：**无**。

| worktree | 用途 | 去向 |
|---|---|---|
| `.worktrees/ntprobe_b11` | b11 他窗探针（非本窗） | 仍活跃（近 3h 有 .rs 改动）⇒ 移交其窗口 |
| `.worktrees/ui-relbuild` | UI release 构建他窗（非本窗） | 仍活跃 ⇒ 移交其窗口 |

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| §3 五文件 | 流式 usage 全链 | ☑ 已提交 `b8c4254fc` |
| §3.1 两文件（gateway） | 流式记账回填泵 | ☑ 已提交 `d144d5001` |
| §3.2 文件（anthropic） | 断流兜底补账 | ☑ 已提交 `30b4c11d1` |
| §3.3 七文件（出口轮） | egress telemetry + proxy 修复 + 普查/配置单 | ☑ 已提交 `23a2973aa` |
| §7 所列他窗文件 | neobot / desktop-ui / CI 等 | 他窗在途，本会话未动（不属本窗去向义务） |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**4**（警告级；本窗面已净，警告均为他窗在途件）。
- 提交前是否跑过全量：☑ 是 —— `cargo test -p neotrix --lib`（14201/0 → P1 后 **14207/0** →
  P3 后 **14210/0** → 出口轮后 **14228/0**）、`cargo test -p neotrix-neobot --lib`（1136/0）、
  定向 ×7、`cargo check --all-targets`（P1 后 + 出口轮后 EXIT=0）、锁审计 0 处（三轮各重跑）。
- 门红归因：**无本窗红**。补充实录：① 全量首跑（12:1x）他窗 WIP 红 1 例
  （`nt_tui_app::test_slash_vim…`，其 `/vim` 落地后转绿）；② 出口轮探针还原后复跑
  两次撞他窗中间态编译错（14:39 E0027；15:22–30 ×19 错）——均分钟后自愈（L3），
  非缺陷；③ 一切红先查 mtime/归属再归因。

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
- ☑ **出口轮硬验**（2026-10-19 15:40–15:44 现跑）：`git show --stat 23a2973aa` = 7 files
  +498/−3（含 2 新文件 create mode）；`git log -S install_egress_observer` 与
  `-S nt_llm_census` 唯一命中本提交（归属自查无夹带）；变异探针 A/B 双红实测 +
  还原 CLEAN 复跑 ok；`nt_llm_census.py --selftest` PASS + 真库复跑 666 会话/26.92B。
  ⚠️ HEAD 当时已被他窗顺位提交顶掉（`ff8f60bd3`/`adb4a9a02`）——本窗提交在历史
  链中以 `git log -S` 定位。
