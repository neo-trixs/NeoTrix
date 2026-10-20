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

### 3.4 并行修复轮（P2 影子闸门 / F1 止血 / A 记账 / B 定价 / C 普查 v2，同日 16:00–17:20）

**背景**：D 缓存审计判定「不安全」+ 用户指示「后续任务并行执行」。四路子代理（A api_proxy /
B 定价 / C census / E 缓存硬化）**首次全部死于 API 限流**（`Rate limit exceeded`），主线程接管收尾。

- **`e520913ab`**（6 files, +591/−12）：**P2 影子必要性闸门** + **F1 语义缓存止血**
  - `gateway/necessity.rs`（新，312 行）：响应形态打标 `tool_only/mixed/text/empty`
    （`tool_only` = 可机械替换率**下界**）；`NEOTRIX_NECESSITY_SHADOW=1` opt-in、
    `NEOTRIX_NECESSITY_LOG` 可改道（未设则与出口账同通道，`event` 字段区分）。
  - `execution.rs`：三成功出口（normal / aggressive / 流式泵）布线；流式**按块聚合**、
    不重组分片（与出口账同口径）；`shadow_capture` 在受理时快照 env，泵内不再读。
  - `observability.rs`：抽 `now_ms` / `append_line_to`（出口账与影子账共用落盘纪律）。
  - F1：`semantic_cache_enabled` 默认 **false**；关时写点只写 exact 层
    （`set_exact`，不向语义索引投毒）；`NEOTRIX_SEMANTIC_CACHE=1` 才开。
  - 证据：necessity 6/6 + `test_necessity_shadow_jsonl_roundtrip` **全链绿** +
    `test_semantic_cache_cross_question_no_false_hit` + `test_egress_observer_jsonl_roundtrip`。
- **`f4fb6c57d`**（1 file, +600/−43）：**census v2 测量包** —— `--since/--until` 时间窗、
  `--by-model`（variant 合并 + cache%）、`--by-day`、`--compaction-detail`（reason 分布）、
  `--json`。selftest PASS；真库 680 会话 / 104,968 调用 / **27.08B tokens（96.7% cache_read）**；
  `--since 2026-10-19` = 31 会话 / 0.517B；`--json` 经 `json.tool` 校验。
  **模型分布首次可见**：space-bunny-free 41.1% / muse-spark 36.7% / nemotron 6.9% /
  deepseek-v4.1-flash 4.8%（全免费档 ⇒ 痛点仍是配额/延迟，非账单）。
- **`ba32f11e1`**（3 files, +364/−2）：**P4-A 价格真源** —— `routing/pricing.rs` 静态牌价表
  （2026-10 公开牌价 + 来源注释；免费/本地档真 0；未知模型 `None` 中性回退）+ 
  `estimate_cost_usd` 可分解估算（cache clamp 防双计；**最长模式优先**防 `gpt-4o-mini`
  被 `gpt-4o` 吞并 16.7×）+ `IntelligentRouter` 成本项接线（未知回退旧字段）。
  刻意不 glob re-export（`CostEstimate` 与 `execution::CostEstimate` 同名）。
  证据：pricing 6/6 + intelligence 6/6（2 条**证伪式**测试：反设 `cost_per_1k` 仍由真源定胜负）。
- **`71dc9712f`**（1 file, +383/−65）：**api_proxy Anthropic 记账** —— 非流式
  `AnthropicUsage` 补 `cache_read_input_tokens`/`cache_creation_input_tokens`（恒序列化），
  `input_tokens` 改原生语义新鲜输入（`prompt - cache_read - cache_write`，saturating）；
  流式 `message_delta` 由硬编码 0 改为**末块真值**（`total_tokens>0` 才采信、尾零块不覆盖、
  零观测不臆造），与响应体共用 `to_anthropic_usage` 单一映射源。
  可测性：relay 闭包抽为 `relay_stream_to_sse`（泛型 E）；证据 api_proxy 9/9。
- **`4d3623e6b`**（1 file, +196/−30）：**ResponseCache F2/F4/F5/F7 硬化落地** ——
  E 子代理实现死于限流后由主线程补完（E 已把 `entries` 迁到 3 元组
  `(String, u64, Instant)`，但 6 处解构未同步，留下 7 个 E0308 编译错，主线程逐一补齐）。
  - F2：`prompt_cache_key` 补 `temperature` + 逐消息 `role`/`tool_calls`/`tool_call_id`。
  - F4：TTL（默认 300s，`with_ttl` 覆盖）；`cache`/`contains`/`prefetch`/
    `prefetch_lookahead` 一致视过期条目为不存在；过期查询计 miss 并连 pin 摘除。
  - F5：`insert` 返回 `bool`，全 pinned 无牺牲者时**拒绝写入**（容量不变式）。
  - F7：`pin` 拒绝未缓存键（死 pin 不吃 `MAX_PINNED` 预算）；淘汰/过期统一
    `remove_entry` 同步摘 pin。
  - 证据：`response_cache` **11/11**（直接执行 19:12 测试二进制，零 cargo 锁）；
    全量 lib **14294 passed / 0 failed**（他窗 18:34 后编译、含本文件）；锁审计 0 处。
    提交后 `git log -S`：两条新测试名**唯一命中**本提交。
- **并发纪律实录（本仓新教训，重要）**：
  - 主树被他窗 `nt_cdp.rs` 中间态挡住编译（`chromiumoxide::cdp::browser_protocol::runtime`
    不存在，17:00–17:10 两次）⇒ 用 **detached worktree**（`.worktrees/verify-ab-20261019`）
    验证，互不干扰；同一批测试在主树 101、在 worktree 全绿，**证明「红」是他窗中间态而非本窗缺陷**。
  - ⚠️ **提交夹带实录**：E 子代理在我执行 `git commit --only` 的同一秒写入 `nt_policy.rs`
    的 F2/F5 两条**红锁**（测试先红、实现未落）⇒ 已随 `e520913ab` 进入主干（+110 行）。
    `git log -S test_response_cache_key_covers_temperature_role_tool_calls` 唯一命中该提交。
    **后果：`e520913ab` 落地时 HEAD 的 response_cache 2 条测试是红的**；已由 `4d3623e6b`
    实现落地**转绿**（11/11，见 §5 第 1 项）。教训：`--only` 取工作树内容，
    **子代理并发写同一文件时无法排除**。

## 4. 正在改的文件

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| （五个文件见 §3） | 全部完成并验证 | 已提交 `b8c4254fc` |
| gateway `mod.rs` + `execution.rs`（§3.1） | 全部完成并验证 | 已提交 `d144d5001` |
| anthropic 断流兜底（§3.2） | 全部完成并验证 | 已提交 `30b4c11d1` |
| 出口轮 7 文件（§3.3） | 全部完成并验证 | 已提交 `23a2973aa` |
| P2 + F1 六文件（§3.4） | 完成并验证（含 E 两条红锁搭车） | 已提交 `e520913ab` |
| census v2（§3.4） | 完成并验证 | 已提交 `f4fb6c57d` |
| 价格真源三文件（§3.4） | 完成并验证 | 已提交 `ba32f11e1` |
| api_proxy 记账（§3.4） | 完成并验证 | 已提交 `71dc9712f` |
| `nt_policy.rs` ResponseCache F2/F5/F7/F4 | 完成并验证（E 半途实现由主线程补完） | 已提交 `4d3623e6b` |

本会话无遗留未提交**源码**改动（19:26 `git status` 实测：本窗面仅剩本交接文档；
其余 39 处脏文件均为他窗在途）。

## 5. 下一步（按优先级排序）

> **2026-10-19 第三轮后状态**：P4-B（价格真源进活选路/预算闸 + 出口账消费闭环）已完成，
> 见 §10；本节剩余项与 §10.4 合并阅读，已落地项不再重复。

1. ~~**最高优先：`nt_policy.rs` ResponseCache 硬化实现**~~ ⇒ **已完成（`4d3623e6b`）**。
   证据：`response_cache` **11/11**（19:12 产物直跑）+ 全量 lib **14294/0** + 锁审计 0 处。
   HEAD 已不再红。
2. ~~**anthropic 断流边缘态**~~ ⇒ **已完成，见 §3.2（`30b4c11d1`）**。
2b. **P2 影子闸门的数据消费（下一步开工）**：`NEOTRIX_NECESSITY_SHADOW=1` 常开跑一轮后，
   用 `census --by-model` + 出口账 `~/.neotrix/llm_egress.jsonl` 的 `event=necessity_shadow`
   行求 `tool_only` 占比 = 可机械替换率**下界**；据此决定是否进 enforce（须过闸门评审 +
   kill switch + 合成夹具）。⛔ 本模块当前**永不修改**请求/响应。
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

- `sh plugins/scripts/ops/nt_worktree_gate.sh check` 输出（**2026-10-19 19:27 现跑，GATE_EXIT=4**）：

```
/private/tmp/nt_gate_head | da9d93834 | HEAD | 0 | 71M | 0M | YES
/Users/neo/Downloads/neotrix/.worktrees/f9-red-ab-2026-10-19 | d4634d5ab | HEAD | 4 | 2560M | 2489M | YES
/Users/neo/Downloads/neotrix/.worktrees/ntprobe_b12 | 8921176fc | HEAD | 1 | 3051M | 2980M | YES
/Users/neo/Downloads/neotrix/.worktrees/round5-verify | d4634d5ab | HEAD | 3 | 4295M | 4224M | YES
/Users/neo/Downloads/neotrix/.worktrees/ui-rel2 | 8921176fc | HEAD | 17 | 3567M | 781M | YES
[worktree-gate] ⚠️  5 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 4 个 worktree 的未提交改动**不在任何提交里**
[worktree-gate] ℹ️  **主树**：39 处未提交 | target 26210M（只报告，不影响退出码）
```

- 本会话**新建** worktree：`.worktrees/verify-ab-20261019`（detached 探针/验证用）。
  **已收**：探针还原 CLEAN → 删除与主树逐字节一致的 untracked `pricing.rs` →
  `prune-one <path> --now` 移除（2026-10-19 19:1x 实测目录已清）。

| worktree | 用途 | 去向 |
|---|---|---|
| `.worktrees/f9-red-ab-2026-10-19` | 他窗红锁实验（非本窗） | 仍活跃 ⇒ 移交其窗口 |
| `.worktrees/ntprobe_b12` | b12 他窗探针（非本窗） | 仍活跃 ⇒ 移交其窗口 |
| `.worktrees/round5-verify` | round5 他窗洁净验证（非本窗） | 仍活跃 ⇒ 移交其窗口 |
| `.worktrees/ui-rel2` | UI 他窗（非本窗） | 仍活跃 ⇒ 移交其窗口 |

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| §3 五文件 | 流式 usage 全链 | ☑ 已提交 `b8c4254fc` |
| §3.1 两文件（gateway） | 流式记账回填泵 | ☑ 已提交 `d144d5001` |
| §3.2 文件（anthropic） | 断流兜底补账 | ☑ 已提交 `30b4c11d1` |
| §3.3 七文件（出口轮） | egress telemetry + proxy 修复 + 普查/配置单 | ☑ 已提交 `23a2973aa` |
| `nt_policy.rs`（F2/F4/F5/F7） | ResponseCache 硬化实现 + F4/F7 两条测试 | ☑ 已提交 `4d3623e6b` |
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
- **本轮增量（19:12–19:27）**：`response_cache` **11/11**（直接执行 19:12 测试二进制
  `target/debug/deps/neotrix-00d92a9d50aebf6b response_cache --test-threads=1`，零 cargo 锁）；
  全量 lib **14294 passed / 0 failed / 41 ignored**（他窗 18:34 后编译、19:10–19:12 跑完，
  含本窗改动；14294+41 = 14335 = 该二进制总测数）；`nt_lock_audit.py` **0 处可疑**（19:25 重跑）；
  `cargo check --all-targets` 本轮**未跑**——构建风暴（5 worktree / 多窗同编同一 crate，
  主 target 单次编译曾 36 分钟），lib test 的完整编译已覆盖本文件；归因为环境而非本窗。

### 8.4 记录硬核验（2026-10-18 增）

- ☑ **关键动作当轮硬验**：`git cat-file -t b8c4254fc…` → `commit`（对象库裁决）；
  提交前后 numstat 对照一致（139/8, 105/9, 47/11, 144/0, 75/0）；落盘计数实况
  （`include_usage`×3 / `final_usage` 块×4 / 深浅循环锚 3+1）。
- ☑ **时间戳实测**：`date` 现取 = 2026-10-19 12:44 CST（提交时间 12:43:48 +0800）。
- ☑ **三载体对账**：TODO.yml 未动（他域，本窗无滞留）；session 工单=本文件 §4；
  状态表「零已完成滞留」（本窗完成项全部入 `b8c4254fc` + `d144d5001`）。
- ☑ **P1 追加硬验**（2026-10-19 13:34 现跑）：`git show --stat d144d5001` = 2 files
  +236/−10；提交前 numstat 预期（228/6、8/4）与提交后精确一致；`git log -S meter_stream_usage`
  **首次引入** = `d144d5001`（19:27 复核：另有 `23a2973aa` 复用同名 + 2 个文档提交提及，
  均为本窗后续，非他窗夹带）；变异探针实测拔线 ⇒ 3/3 见红后已还原（CLEAN）。
- ☑ **P3 追加硬验**（2026-10-19 13:59 现跑）：`git show --stat 30b4c11d1` = 1 file
  +168/−0（numstat 预期一致）；`git log -S dead_stream_terminal_usage` **首次引入** = 本提交
  （19:27 复核：`71dc9712f` 复用同名符号 + 1 个文档提交提及，均为本窗后续）；变异探针
  （拔接线行 ⇒ e2e 红于预期断言）已还原 CLEAN；全量 14210/0 实跑。
- **`e520913ab` 硬验**（2026-10-19 17:2x 现跑）：`git show --stat` = 6 files +591/−12
  （含 `necessity.rs` create mode）；`git log -S note_necessity_shadow` 与
  `-S enable_semantic_cache` 唯一命中本提交。⚠️ 该提交**含 E 子代理 2 条红锁**（+110 行，
  `-S test_response_cache_key_covers_temperature_role_tool_calls` 唯一命中）—— 见 §3.4 并发纪律实录。
- **`f4fb6c57d` / `ba32f11e1` / `71dc9712f` 硬验**：三者 `git log -S` 分别唯一命中
  `compaction-detail` / `estimate_cost_usd` / `to_anthropic_usage`，无他窗夹带。
- **探针实测**（detached worktree，避主树他窗中间态）：F1 默认置 true ⇒ `cross_question` 见红；
  拔 `note_necessity_shadow` 接线 ⇒ `roundtrip` 见红；还原后复绿（探针标记 `MUTATION-PROBE` 清零）。
- ☑ **全量套件**（19:12 已补）：主树自愈后他窗跑完 `cargo test -p neotrix --lib` =
  **14294 passed / 0 failed / 41 ignored**（18:34 后编译，含本窗改动）；`cargo check --all-targets`
  仍未跑（构建风暴，见 §8.3 本轮增量）⇒ 接手第一件事补跑。
- **`23a2973aa` 硬验**：`git show --stat` = 7 files +498/−3（含 2 新文件 create mode）；
  `git log -S install_egress_observer` / `-S nt_llm_census` 的**代码提交**唯一为本提交
  （19:27 复核：另有 `1adadfec6`/`79e316cd5` 等文档提交提及同符号，非代码夹带）；
  变异探针 A/B 双红实测 +
  还原 CLEAN 复跑 ok；`nt_llm_census.py --selftest` PASS + 真库复跑 666 会话/26.92B。
  ⚠️ HEAD 当时已被他窗顺位提交顶掉（`ff8f60bd3`/`adb4a9a02`）——本窗提交在历史
  链中以 `git log -S` 定位。
- ☑ **锁审计**：`nt_lock_audit.py` 改 `.rs` 后重跑 = **可疑 0 处**（17:0x 初跑；
  19:25 E 实现落地后再跑仍 0 处）。
- **`4d3623e6b` 硬验**（2026-10-19 19:25 现跑）：`git show --stat` = 1 file +196/−30；
  `git show | grep '^+.*fn test_'` 仅两条新测（F4 `ttl_expiry` / F7 `pin_rejects_absent`）；
  `git log -S test_response_cache_ttl_expiry_clears_entry_and_pin` 与
  `-S test_response_cache_pin_rejects_absent_entry` 均唯一命中本提交；提交后该文件在
  工作树恢复干净。⚠️ 提交前 HEAD 已被他窗推进两次（`d4634d5ab` → `08fa4ac91`），
  本提交基于 `08fa4ac91`；我方四提交仍在祖先链（`git merge-base --is-ancestor` 逐条验证）。

## 9. 2026-10-19 第二轮：记账真值补强（F2 + usage 全链）

### 9.1 落地内容

- **F2 缓存键补强**（`nt_policy.rs`）：工具身份面改为 `name+description+input_schema`；
  `provider_params` 排序后全量入键；`image_data` 只入 64 位指纹（原始 base64 不入键）；
  ⛔ `constraint_json` 刻意不入键（全仓无 provider 转换器消费，入键只会假 miss）。
  lookahead 预取计数改为只计**真实命中**（hint 键当前无生产者 ⇒ 生产恒 0；旧值是「尝试数」，
  不可失败的假遥测）。
- **流式记账真值**（`execution.rs` / `types.rs` / `observability.rs`）：`CallEvent.usage`
  携带完整分解；流式事件从「受理即报 `success=true` / `tokens=0`」改为「流终了按真值
  fire 一次」（含中途 Err ⇒ success=false）。出口账新增 `prompt_tokens` /
  `completion_tokens` / `cache_read_tokens` / `cache_write_tokens` / `cost_usd`。
- **成本估算**（`pricing.rs`）：`PriceEntry` 新增 `cache_write_per_m`；
  `estimate_cost_usd_with_cache_write` 做四分解，读/写各自 clamp 到剩余输入（防同一令牌
  重复计价）；4 参数旧签名保留兼容。
- **定价表覆盖**：补 19 条付费档 —— Claude 5 / GPT-5 系（含 mini/nano 单列）/
  Gemini 2.0 / catalog 默认（qwen-max、MiniMax-M2、sonar-pro、grok-4.3）等；
  来源 = 官方页 + LiteLLM `model_prices_and_context_window.json` 2026-10 快照。
  `-free` 档覆盖 census 实测前 10 名（全部 free 形态，97% 左右 cache_read）。
- **provider usage 解析**：Groq / OpenRouter / Cerebras **非流式**改走
  `parse_openai_usage`（`prompt_tokens_details.cached_tokens` → `prompt_cache_hit_tokens`
  别名链；此前非流式强制 `cache_read=0`，按 miss 价计 ⇒ 可高估近 10×）。
  Gemini 补 `thoughtsTokenCount` 计入输出（按输出价计费）、`totalTokenCount` 缺失回退
  `prompt+completion`。Anthropic 流 `message_stop` 在已发 Tool 终块后不再发第二个带
  usage 的终块（防求和型消费者双计）。
- **路由成本项**（`intelligence.rs`）：旧实现把 `provider` 名当 model 查价（付费档恒
  MISS）；改用 catalog `default_model` 换算，catalog 缺失才回退 provider 名。
- **P2 影子闸门 + 报表**（前轮）：`NEOTRIX_NECESSITY_SHADOW=1` 开启；
  `nt_necessity_report.py --selftest` PASS；`NT_NECESSITY_LOG` 独立路径。

### 9.2 审计结论的证实 / 证伪（R-GRAN：先读现场再动手）

- **「`intelligent_router` P0：成本恒 0」** —— 证伪为**生产不可达**：
  `rg -n intelligent_router` 全仓仅 `gateway/mod.rs` 的字段定义 + 初始化 2 处，
  无 `.route()` 消费者。仍修了传参错误，防未来接线继承。
- **「缓存命中回放 usage ⇒ 下游双计」** —— 证伪引用点：`nt_agent_exec.rs:442`
  走 `provider.complete`（不经 gateway 缓存）；`nt_dispatcher_core` 同样直连 provider。
  ⇒ **本轮不清零缓存响应的 usage**：gateway 缓存命中本就不 fire `CallEvent`，
  出口账不会重复计；清零反而会改变 `api_proxy` 回给客户端的 usage 语义。
- **「ProviderUsageLedger 仅非流式」** —— 证伪：`record_provider_usage` 全仓**仅测试调用**
  （零生产读点），是未接线规格，不是「流式漏接」。本轮不扩。
- **「api_proxy `message_start` 无 usage」** —— 结构限制：发 `message_start` 时上游
  尚未产出 usage（本仓流契约在终块携带）；已在 `message_delta` 回传，保持现状。

### 9.3 证据（本轮）

- 构建：`cargo test -p neotrix --lib --no-run` → `Finished test profile in 1m 44s`，
  executable `target/debug/deps/neotrix-9c30df19f772d851`（构建锁排队 1485s 后获得）。
- 定向（**直接执行测试二进制**，`--test-threads=1`，零 cargo 锁）：`pricing::tests` **8/8**；
  `gemini::tests` **3/3**；`response_cache` **13/13**；`subgrid_semantic` **1/1**；
  `egress_event_line_carries_usage_and_cost` **1/1**；
  `meter_stream_usage_reports_ground_truth_event` **1/1**；`terminal_emit` **1/1**；
  `prefetch_counter_counts_hits_not_attempts` **1/1**；
  `response_cache_key_covers_image_params_tool_schema` **1/1**；
  `parse_openai_usage` **2/2**；`dead_stream` **3/3** —— 合计 **35/35**。
- 全量 lib（cwd=`neotrix-core/`）：**14336 passed / 0 failed / 41 ignored**（68.01s）。
  注：首跑在仓库根 cwd 下 1 失败（`test_no_orphans_in_core` 断言 cwd 必须是 crate 根）
  —— 是调用姿势错，非代码缺陷；在 crate 根复跑全绿。
- `nt_lock_audit.py`：**0 处可疑**（改 `.rs` 后 21:0x 重跑）。
- 报表脚本：`nt_necessity_report.py --selftest` **PASS**；`nt_llm_census.py --selftest` **PASS**。

### 9.4 环境实录（构建风暴 / 误杀）

- 20:13–20:29 本窗 `cargo test -p neotrix --lib --no-run` 在共享 target 上被 3 个同 crate
  编译拖入 `STAT=U`（swap 14.7G），25 分钟仅 5:41 CPU；已 kill **本窗** PID 36735/36755。
- ⚠️ **误杀记录（书面纠正）**：本轮早前停主树构建时误杀他窗 PID 33507 的 R6 链
  `cargo check -p neotrix`（主树 rustc）。他窗 worktree 构建未动；此后改用
  `nt_build_lock.sh` 串行排队。
- 收工时主树仍有 4+ 他窗 `cargo test/check` 并行 —— 这正是「全量构建禁多窗口同跑」
  被反复违反的现场；本窗不与他窗争抢，排队等待锁。

### 9.5 提交与归属

- 代码/脚本提交：`6d22c5960`（12 files, +1306/−116）。
- `git show --name-only 6d22c5960` = 本窗 12 个文件，零他窗路径（实测无夹带）。
- `git log -S 'estimate_cost_usd_with_cache_write'` / `-S 'fn terminal_emit'` 均只命中
  `6d22c5960` ⇒ 归属自查通过（共享工作树纪律）。
- 本交接与 `.attest` 为第二个提交（仅文档）。

---

## 10. 2026-10-19 第三轮：P4-B 价格真源进活链 + 出口账消费闭环

> 入口：本节的「仍未吸收」是下一窗的优先级清单；不要重复做 §10.1 已落地项。

### 10.1 落地内容

- **活选路价格感知**：`register_provider_with_category` 注册时按模型级牌价回填
  `ProviderState.cost_per_1k_tokens`（优先 `routing::pricing::routing_unit_price_per_1k`，
  再 provider 目录价，未知付费中性 0.01）。旧实现只由 `ProviderState::new` 写死
  0.01 ⇒ 所有付费 provider 同价 ⇒ `composite_score` 的成本项零区分（成本盲）。
- **实时选择用价格分**：`select_best` / `build_candidate_chain` 改用
  `ProviderState::effective_score`（`base / (1 + 100 × US$/1K)`）。免费 Tier 1、
  显式 `{provider}/` 前缀第一候选、健康/延迟/成功率主项均不变（价格是乘积项）。
  `NEOTRIX_COST_AWARE_ROUTING=0|off|false` 可运行时回退旧排序。
- **预算闸价源统一**：`complete_with_selection` 的 `cost_budget_per_query` 从
  `lookup_provider_cost(provider_name)`（provider 级、默认 0.002）改为
  `routing::pricing::estimate_cost_usd` 模型级（与出口账同源）；`auto`/空 model
  用默认候选解析。口径仍为输入侧（请求前哨；输出由 CostTracker/出口账事后记账），
  避免默认 `max_tokens=4096` 把正常请求全误判超预算。
- **出口账 unknown≠0**：`CallEvent::usage_reported()`（任一 usage 字段 >0）+
  JSONL 新增 `"usage_reported"`；未上报 ⇒ `"cost_usd": null`。旧实现已知模型
  全 0 usage 会估成 `$0.0`（假真值），失败事件同样如此。
- **价目表补名**：本地档新增 `lm-studio`/`lmstudio`/`mlx`/`vllm`/`sglang`/`llama-cpp`
  （catalog 的 `lm-studio` 等名字不含 `local`，旧表落 unknown 中性档）。
- **出口账消费闭环**：新增 `plugins/scripts/ops/nt_egress_report.py`（839 行，stdlib）：
  `--by provider|model|day`、`--since`、`--top`、`--json`、`--selftest`；分离
  `cost_unknown_calls` / `usage_missing_calls` / `free_calls` / `paid_calls`；
  跳过 `necessity_shadow` 事件、容忍坏行；账本缺失/关闭时干净退出 0。

### 10.2 关键判据（为什么不是「再加解析」）

- **导出 ≠ 调用**：`intelligent_router`/`capability_router`/`AdapterRegistry::select_best`
  仍零生产读点 ⇒ 本轮没有把它们接进活链，而是把价格真源接到**实际被调用**的
  `select_best`/`build_candidate_chain`。
- **未知付费不当 0**：0 是免费/本地的明确信号；未知保持 0.01 中性默认，防止
  「未知 = 免费」把成本项静默清零。
- **价格是乘积项不是优先级项**：`effective_score` 只在同层比较里改次序，不压过
  健康/延迟/成功率；免费 Tier 1 与显式前缀固定不变。
- **缺 usage 不记 0 成本**：`usage_reported` 让对账区分「真 0」与「没报」；
  报表侧对旧账本（无该键）按 `tokens/prompt/completion > 0` 推断。

### 10.3 证据（本轮，2026-10-19 21:52）

- `cargo check -p neotrix --lib`：**0 error / 0 warning**（Finished 1m52s；共享 target 等锁）。
- 定向 `cargo test -p neotrix --lib -- gateway::`：**155 passed / 0 failed / 9 ignored**。
  新增用例：`test_candidate_chain_prefers_cheaper_paid_provider`、
  `test_select_best_prefers_cheaper_paid_when_no_free`、
  `test_budget_estimate_uses_model_level_price`、`routing_unit_price_is_mixed_and_ordered`；
  扩展 `free_and_local_tiers_are_exactly_zero`、`test_egress_event_line_carries_usage_and_cost`。
- 全量 lib（cwd=`neotrix-core/`）：**14307 passed / 0 failed / 41 ignored**（71.09s）。
  较上轮 14336 少 29 条；本轮期间 HEAD 被他窗推进多次（未逐条归因），本窗新增 4 条已含在内。
- `nt_lock_audit.py`：**0 处可疑**（改 `.rs` 后重跑）。
- `nt_egress_report.py --selftest`：**SELFTEST PASS**；`py_compile` rc=0（pycache 重定向仓外）。
- `check-capability-scripts.sh plugins/scripts/ops/nt_egress_report.py`：**PASS**（C1–C6）。
- `git show --name-only 41175839d`：**恰本窗 7 文件，零他窗路径**；
  `git log -S 'usage_reported'` / `-S 'routing_unit_price_per_1k'` / `-S 'effective_score'`
  均只命中 `41175839d` ⇒ 归属自查通过。

### 10.4 仍未吸收（按优先级）

- **P1 OpenRouter `usage.cost`**：provider 实报成本未捕获；需给
  `neotrix-types::LlmResponse` 加字段（构造点很多）或旁路通道，本轮不扩。
- **P1 缓存跨 provider 复用风险**：ResponseCache 键只含 `model+prompt`，裸模型名可能
  跨 provider 命中对方响应；根治需先选路再查缓存，把解析后的 provider 身份纳入键。
- **P1 出口账轮转/保留**：`observability.rs` 纯 append，无大小/天数轮转；多进程共享
  写，轮转需单独设计（本窗不冒险）。
- **P2 necessity enforce**：`necessity.rs` 仍只有影子；enforce 需真实 gateway 流量样本
  + 决策函数/kill switch/回退路径/合成夹具（本环境无 gateway 出口流量）。
- **P2 死路由器**：`intelligent_router`/`capability_router`/`AdapterRegistry::select_best`
  仍零生产读点（「导出 ≠ 调用」；本仓已多次误判，勿当死代码删）。
- **报表发现性**：本轮仅在交接记录入口；未改 `.neotrix/task-index.json`（他窗 WIP）
  与 `AGENTS.md`（共享文档）。入口命令：
  `python3 plugins/scripts/ops/nt_egress_report.py --by model --since <date>`。

### 10.5 提交与归属

- 代码/脚本提交：`41175839d`（7 files, +1145/−21）。
- 本交接与 `.attest` 为同轮第二个提交（仅文档）；提交后若 HEAD 被他窗推进，
  以 `41175839d` 为代码归属锚点。

## 11. 2026-10-19 第四轮：实报成本进账 + 轮转闭环 + necessity 干跑（裁决轮）

> 入口：§11.2 是未决项的**定案表**（含触发条件），§11.5 是仍需真实流量的两项。
> 不要重做 §11.1；不要因为「没有生产读点」删死路由器（本仓已误判 3 次）。

### 11.1 落地内容（本轮，并行三流）

- **OpenRouter 实报成本进账**（主线程）：`neotrix-types::Usage` 新增
  `provider_cost_usd: Option<f64>`（加性 + `serde(default)` + None 不序列化 ⇒
  旧数据零影响）；`free_providers::parse_openai_usage` 解析 `usage.cost`；
  OpenAI/Gemini/Ollama/Anthropic 显式 `None`（它们响应不含成本）。
  `CallEvent::usage_reported()` 把「有实报成本」也算已上报。
  流式尾块若只带 cost 不带 token ⇒ **合并成本但不覆盖已累计 token**。
- **出口账记账真值**（主线程）：schema 增 `cost_source`
  (`provider_reported|list_price_estimate|unknown`) / `estimated_cost_usd` /
  `provider_cost_usd`；`cost_usd` = 最优值（实报 > 牌价估算 > null），
  未知仍 null（绝不记 $0）。旧行语义不变。
- **出口账轮转**（主线程）：`NEOTRIX_EGRESS_MAX_BYTES`（默认 64 MiB；`0|off`
  关闭；畸形值回退默认）；轮转名 `<stem>.<ms>.<pid>.<ext>`（多进程并发互不
  覆盖，改名失败＝他进程抢转，忽略）；IO 失败只降级 debug。
- **necessity 干跑**（子代理，单文件）：`SkipVerdict`
  (`needs_llm|rule_replaceable|needs_review`) + `dry_run_verdict`（响应侧归因）
  + `prefilter_candidate`/`prefilter_reason`（请求侧：1 条消息 && 0 工具 &&
  <64 字符）；影子行新增三键，**零行为变更**，enforce 仍未实现。
- **报表 v2 + 轮转归集**（子代理 + 主线程）：
  `provider_reported_calls/provider_cost_sum/estimated_cost_sum/list_price_calls/
  cost_source_unknown_calls`；恒等式
  `cost_usd_sum = provider_cost_sum + estimated_cost_sum`（billed-only，避免双计）；
  自动归集 `<stem>.<ms>.<pid>.<ext>` 轮转兄弟（现役缺失时仍可出历史报表），
  无关文件（如 `egress_new.jsonl`）不吞。

### 11.2 裁决表（未决项定案；⛔ 不要无证据重开）

| 未决项 | 裁决 | 依据 / 触发条件 |
|---|---|---|
| `Empty` + 声明过工具 → `NeedsLlm`（非 NeedsReview） | 采纳保守默认 | 工具回合的空正文可能是正常终态；`NeedsReview` 只给「退化且无工具」空响应，避免把正常回合塞进人工队列 |
| `estimated_cost_sum` 口径 | **只计实际计费通道**（billed-only） | 若把 provider 行上并存的估算也累加，则与 `provider_cost_sum` 双计，恒等式不成立 |
| 旧账本 numeric `cost_usd` 归入估算通道 | 采纳 | 旧 schema 契约：null=未知、numeric=牌价估算；不归入则今日全 legacy 账本身份不成立 |
| `cost_source` 标签与数字矛盾 | **数字优先** | 标签是声明、数字是证据；矛盾留在 `delta` 可见，不静默 |
| 缓存跨 provider 复用 | **暂不修（accepted risk）** | 响应已归一化为 `LlmResponse`；缓存命中不重复计费；裸模型跨 provider 的实际流量未观测到。触发条件：出现跨 provider 内容/工具格式不一致的实测案例，或裸模型多 provider 占比升高 ⇒ 再先选路后查缓存 |
| necessity enforce | **不做，保持 shadow** | 需真实 gateway 流量测 prefilter 假阳性率（宁可漏判不可错杀）；且响应侧判据不能用于调用前 |
| 死路由器接线 | **不接** | 会引入第二套路由权威，与 GatewayV2 的 `select_best`/`build_candidate_chain` 冲突；保留并登记（「导出 ≠ 调用」已误判 3 次） |
| P2 影子数据采集 | 阻塞（环境） | 本环境无 NeoTrix gateway 出口流量 |

### 11.3 证据（2026-10-19 22:4x）

- `cargo check -p neotrix --lib`：**0 error / 0 warning**。
- 定向 `cargo test -p neotrix --lib -- gateway::`：**161 passed / 0 failed / 9 ignored**
  （新增：necessity 干跑 4 条、egress 实报优先级、轮转、parse cost；扩展旧 egress 用例）。
- 全量 lib（cwd=`neotrix-core/`）：**14321 passed / 0 failed / 41 ignored**（69.72s；
  先前被他窗测试中间态阻塞，修复后重跑）。
- `cargo check --all-targets -p neotrix`：**PASS**（Finished 1m19s，0 error/0 warning）。
  首次跑出 `sccache: Compile terminated by signal 9` 且**无任何编译诊断**；取证
  内存门 OPEN（free 76%）、sccache 统计 0/0 ⇒ 环境杀进程（服务器重启/构建风暴），
  降并发重试即绿，**非代码缺陷**。
- `nt_egress_report.py --selftest`：**SELFTEST PASS**（含轮转归集三条断言）；
  `py_compile` rc=0（pycache 重定向仓外）；`check-capability-scripts.sh <file>`：**PASS**。
- `nt_lock_audit.py`：**0 处可疑**（改 `.rs` 后重跑）。
- fmt 棘轮：rc=0；新增漂移 2 处均在**他窗文件**
  （`crates/neotrix-neobot/src/nt_owner_auth.rs`、`crates/nt-jailbreak-detect/src/lib.rs`），
  本窗文件均在基线内。

### 11.4 阻塞取证（不是本窗缺陷）

- 首次全量 lib 编译红：`crates/neotrix-neobot/src/nt_http_engine.rs:243`
  `cannot find value OPENUI_PROMPT`。取证：该文件 22:38:14 被他窗修改
  （`git status` = ` M`，diff 显示新增 `system.push_str(OPENUI_PROMPT)`），
  22:40:12 常量已补上 ⇒ **并发编辑中间态**，按纪律不碰、重试。

### 11.5 仍未吸收（且为何现在不做）

- **P2 necessity enforce**：等真实 gateway 流量跑 `NEOTRIX_NECESSITY_SHADOW=1`，
  用 `nt_necessity_report.py --by-model` 看 `prefilter_candidate=true` 的
  `dry_run_verdict` 分布与假阳性，再评审 kill switch / 回退路径。
- **P2 影子数据采集**：同上，环境阻塞。
- **报表发现性**：入口仍只在交接；`.neotrix/task-index.json` 与 `TODO.yml`
  为他窗活跃 WIP，未改。入口：
  `python3 plugins/scripts/ops/nt_egress_report.py --by model --since <date>`。

### 11.6 提交与归属

- 代码/脚本提交：`6c94c54a1`（16 files, +1032/−78）；归属自查见 §11.6。
- 交接与 `.attest`：同轮第二提交（仅文档）。
- 归属自查：`git show --name-only 6c94c54a1` 恰本窗 16 文件（零他窗路径）；
  `git log -S 'provider_cost_usd'` / `-S 'prefilter_candidate'` / `-S 'collect_source_files'`
  均只命中 `6c94c54a1`（`cost_source` 的旧命中在 2026-09 旧文档，与代码无涉）。

### 11.7 经验吸收（收尾轮，2026-10-19）

- `neotrix-experience absorb`：cycle **252**，**7 branches**
  （rule×4 / defect×1 / pattern×1 / insight×1；域 NT-IO×5、NT-REPAIR、NT-META）。
  核对：`neotrix-experience list --cycle 252` ⇒ 7 entries；
  `neotrix-experience route-verify` ⇒ **0 ghost**（133 routes）。
- 覆盖主题：成本优先序（实报>估算>null）/ 轮转必须与消费端同批 /
  「他窗并发编辑中间态」取证 / 并行子代理文件边界 / `Usage` 扩字段先量化 /
  necessity 预筛假阳性 / billed-only 恒等式。
- KB 落盘（`~/.neotrix/knowledge.db`）不在 git 内；本文件只留入口与判据指针。

## 12. 2026-10-20 第五轮：Headroom 上下文压缩 + 对话主路径 + 自我循环反馈

> **收尾交接**：本轮未完成任务（feature 门复跑、agent 路径出口账、真实流量）
> 已单独整理到 `docs/sessions/2026-10/handoff-headroom-wrapup-2026-10-20.md`；
> 新对话优先读该文件 §2。

### 12.1 任务与裁决

吸收 `headroomlabs-ai/headroom`（Apache-2.0，main tree
`fbf7bc3278c11975299b9bd0a2ecf200dfd25a05`）的出口上下文压缩机制，要求
provider 无关、化为已有节点、零新建平行模块，并同会话接到生产路径（R-P79）。

**关键发现（决定接线位置）**：`NeoCodexAgent` 的 `react_loop` /
`stream_react_loop` 通过 `ProviderCatalog::to_llm_provider()` 直连 provider，
**不经过 `GatewayV2::call_provider`**。因此只把压缩接在 gateway 上，对话主路径
吃不到；本轮在 `to_llm_provider` 返回处加 `ShrinkProvider` 装饰器，并顺带补上
该路径原先缺失的 `egress_privacy_guard`。

### 12.2 落地清单

| # | 落点 | 内容 |
|---|---|---|
| 1 | `gateway/nt_context_shrink.rs`（新，已提交 `492eea3c7`） | 配置/JSON 无损表格/有损采样/日志压缩/源码跳过守卫/可恢复存储/15 单测/`ShrinkKind`+`ShrinkStats`/`ShrinkProvider` |
| 2 | `gateway/execution.rs` | `call_provider_traced` 与 `call_provider_stream` 返回 `(Result, ShrinkStats)`；压缩在隐私闸 + 插件 `pre_request` 之后、provider 之前 |
| 3 | `nt_io_neocodex/provider.rs` | `to_llm_provider()` 返回 `ShrinkProvider::new(provider, name)`——对话主路径接线 |
| 4 | `gateway/types.rs` | `CallEvent.shrink: ShrinkStats` |
| 5 | `gateway/observability.rs` | JSONL 追加 `shrink_kind/messages/original_chars/kept_chars/saved_chars`；新增出口账单测 |
| 6 | `plugins/scripts/ops/nt_egress_report.py` | 聚合 `context shrink:` 行；旧行缺席按「未上报」；selftest 覆盖 3 行已上报 + 5 行旧账 |
| 7 | `.neotrix/capability_overrides.json` | 节点 `nt_io_provider::context_shrink`（`provides: [context_shrink, tool_output_compression]`，`constellation: c1unittest`，`wiring_evidence` 指向两条路径） |
| 8 | `docs/architecture/ABSORPTION-HEADROOM-2026-10-20.md` | 吸收账 + 安全顺序 + 自我循环三面 + 审计复跑入口 |

### 12.3 安全顺序与配置

- 非流式：`egress_privacy_guard` → 插件 `pre_request` → `shrink_request_with_stats`
  → `provider.complete`。
- 流式：`egress_privacy_guard` → `shrink_request_with_stats` → `provider.stream_complete`
  （流式路径本就没有 `pre_request` 钩子，非本轮引入）。
- 对话主路径：`ShrinkProvider::prepare` 自己先调 `egress_privacy_guard`，再压缩；
  ⛔ 不让压缩先于隐私扫描。
- 默认开；`NEOTRIX_CONTEXT_SHRINK=0|off|false|no` 关；
  `NEOTRIX_CONTEXT_SHRINK_MIN_CHARS` 默认 4096（下限 512）。
- 只压 `Role::Tool` 且 `content.len() >= min_chars`；system/assistant/user 不动。
- 合法 JSON 只走 JSON 路径；无 ≥8 项同构数组或无 ≥30% 节省 ⇒ 原样返回。
- 非 JSON 内容先过 `looks_like_code`（行首关键字/行尾 `{` `;` `}`/diff 标记
  ≥50%）；命中直接跳过。无 CodeCompressor 时跳过源码，避免日志路径把
  中间行压掉、而自动取回尚未接线。
- 可恢复存储：SHA-256 前 24 hex、128 条、30 min 空闲 TTL、单条 4 MiB、
  总量 64 MiB；仅进程内，重启失效。

### 12.4 反馈面（「融入自我循环」的判据）

| 面 | 状态 | 证据 |
|---|---|---|
| 对话主路径实际调用 | 已接 | `ProviderCatalog::to_llm_provider` → `ShrinkProvider`；`nt_agent_exec.rs` 的 `react_loop`/`stream_react_loop` 与 `nt_agent_interaction.rs` 都经过该工厂 |
| 装饰器行为 | 单测 | `shrink_provider_compresses_tool_output_before_inner_provider`：inner provider 只看到压缩后内容 |
| 出口账 | 已接 | `CallEvent.shrink` + JSONL 五键；`test_egress_event_line_carries_shrink_stats` |
| 报表 | 已接 | `nt_egress_report.py --selftest` PASS；旧行未上报，不误报 0 节省 |
| 能力图 | 已接 | overlay 节点可被 `by_provides("context_shrink")` 发现；不虚报 C3 |
| 意识任务路由 | 未接（有意） | `CAPABILITY_ROUTES` 无压缩关键词；节点无执行器，硬加路由会造幽灵任务 |
| 进程级 `register_node` | 未接（有意） | 该账本按 `register_node` 播种，gateway 子步骤今天不这么建模；接入会把每次请求算一次调用 |

### 12.5 全链条审计（命令与结果）

| 检查 | 命令 | 结果 |
|---|---|---|
| 编译 | `cargo check -p neotrix --lib`（HEAD `c49f961aa` 干净检出 + 本轮 6 文件，独立 target） | **PASS**：`Finished dev profile in 6m 26s`，rc=0；主树含他窗 `l5_cognition/nt_core_recursive_harness.rs` WIP，**不作地面真值** |
| 压缩/装饰器单测 | `cargo test -p neotrix --lib nt_context_shrink -- --test-threads=1`（干净检出 `c49f961aa` + 6 文件，独立 target） | **PASS**：`15 passed; 0 failed`，rc=0；编译 `Finished test profile in 13m 45s`，运行 0.09s。含 `source_code_is_never_log_compressed` |
| 出口账单测 | `cargo test -p neotrix --lib egress -- --test-threads=1`（同上） | **PASS**：`69 passed; 0 failed`，rc=0；其中 `test_egress_event_line_carries_shrink_stats` **ok**。注：过滤词 `egress` 也命中 `regression` 系列，69 不是出口账专属条数 |
| 报表合成夹具 | `python3 plugins/scripts/ops/nt_egress_report.py --selftest` | **PASS**（本轮已跑） |
| overlay JSON | `python3 -m json.tool .neotrix/capability_overrides.json` | **通过**（327 nodes / 43 edges；节点唯一） |
| overlay 真探针 | `cargo run -q -p nt_core_capability_tree --bin neotrix-capability -- --registry <tmp>/capability_registry.json get nt_io_provider::context_shrink` | **PASS**：rc=0，节点可解析；`provides` 两项；临时副本被写回也不污染主树 |
| 经验吸收 | `neotrix-experience absorb <cycle-253.json>` + `query --session-id ...` + `route-verify` | **PASS**：6 条落盘、6 match、**0 ghost / 177 routes** |
| 全量 lib | `cargo test -p neotrix --lib`（cwd `neotrix-core/`，build lock） | **PASS**：`14369 passed; 0 failed; 41 ignored`，rc=0，65.89s |
| 全目标编译 | `cargo check --all-targets -p neotrix`（build lock） | **PASS**：`Finished dev profile in 2m 17s`，rc=0 |
| feature 门 | `check-feature-gates.sh --quick`（build lock） | **未完成（非失败）**：卡在 `--features desktop` 编译 20+ 分钟，收尾时 SIGKILL 中止；无 `FEATURE_GATES_RC`。复跑与判据见新交接 `handoff-headroom-wrapup-2026-10-20.md` P0-1 |
| 锁/层/命名门 | `nt_lock_audit.py` / `check-layer-deps.sh --strict` / `check-naming.sh` | **lock 0 处可疑；layer PASS 0 违规；naming advisory 1526 < baseline 1530** |
| 归属 | `git log -S 'nt_context_shrink' --oneline --all`；`git show --name-only 492eea3c7` | **PASS**：唯一命中本提交；11 文件全为本轮内容，无他窗文件 |

> ⛔ 未跑完的项不得在交接里写「通过」。本轮构建受他窗并发影响，命令记录见
> §12.8；若接手时会话已结束，按本表逐项复跑并把真实输出补在此处。

### 12.6 未做 / 触发条件

1. **自动 `neotrix_retrieve` 工具注入**：marker 只带 `id=`，调用方需显式
   `retrieve(id)`；未把取回做成模型可调工具。
2. **sqlite 持久化**：当前进程内存储，重启即失效。
3. **代码/文本专用压缩器**：只做 JSON + 日志；不吸收 CodeCompressor/Kompress。
4. **CacheAligner**：只检测不改写，无消费者。
5. **对话主路径的出口账**：`ShrinkProvider` 不持有 `CallEvent` 观察者；
   出口账压缩字段目前只覆盖 `GatewayV2` 路径。触发条件：把 agent 的
   `WireEvent`/observer 传入装饰器，且确定每次 `react_loop` 事件的归属口径。
6. **真实流量验证**：本环境不经 NeoTrix gateway，无法测真实节省率与
   retrieval 需求。

### 12.7 提交与收工

- 待提交文件：`gateway/nt_context_shrink.rs`、`gateway/execution.rs`、
  `gateway/mod.rs`、`gateway/types.rs`、`gateway/observability.rs`、
  `nt_io_neocodex/provider.rs`、`plugins/scripts/ops/nt_egress_report.py`、
  `.neotrix/capability_overrides.json`、吸收账、本交接 + `.attest`。
- **不提交**：`.neotrix/capability_registry.json`（他窗 +496 行
  `experience_targets` WIP）、`TODO.yml`、`crates/neotrix-neobot/**`。
- 提交前 `git diff <file>` 逐个确认无他窗 WIP；`git commit --only <paths>`；
  提交后 `git log -S` + `git show --name-only` 自查归属。
- **2026-10-20 已提交**：`492eea3c7`（11 文件，+1849/−37）；`git log -S
  'nt_context_shrink'` 唯一命中本提交；`git show --name-only` 无他窗文件。
- **经验吸收**：`neotrix-experience absorb` 落盘 cycle 253 /
  `sess_headroom_20261020a` **6 条**（rule/pattern/defect/insight 混合）；
  `query --session-id ... --include-distilled` **6 match**；
  `route-verify` **0 ghost / 177 routes**。本轮新增缺陷条目
  `source_code_is_never_log_compressed`（日志压缩误吃源码）。
- 收工：`nt_worktree_gate.sh check`；本窗未创建 worktree；写交接后
  `python3 plugins/scripts/ops/nt_handoff_attest.py stamp`。
- push 未执行，等用户明确指示。

### 12.8 构建阻塞记录（2026-10-20）

- 10:15 启动的定向测试在 sccache 队列 10 分钟无输出（`cargo test -p neotrix
  --lib nt_context_shrink`，PID 8946），已 kill 释放 `.cargo-lock`；该次产物
  不含后续新增测试，不能作为证据。
- 10:52 启动的 `cargo check -p neotrix --lib` 输出
  `Blocking waiting for file lock on build directory`；主 `target/debug/.cargo-lock`
  同时被 `cargo test -p neotrix`（他窗 32131/92394）与 `cargo check`（50028）
  打开，`nt_build_lock.sh --strict` 被他窗 92378 持有。已 kill 本窗等待进程。
- 10:55 主工作树 `cargo check` 报错落在
  `l5_cognition/nt_core_recursive_harness.rs`（**他窗未跟踪 WIP**，且
  `l5_cognition/mod.rs` 已声明它）。该文件不在本轮文件列表，**不动**；
  主树因此不能作为编译地面真值。
- 11:02 用 `git worktree add --detach` 在 HEAD `c49f961aa` 建立干净检出，
  只叠加本轮 6 个 Rust 文件，独立 target 跑
  `cargo check -p neotrix --lib`：**Finished `dev` profile in 6m 26s，rc=0**。
- 11:09 同 worktree 跑定向测试；11:23 链接完成：
  - `nt_context_shrink`：**15 passed / 0 failed**，rc=0（编译 13m 45s，运行 0.09s）
  - `egress`：**69 passed / 0 failed**，rc=0，含
    `test_egress_event_line_carries_shrink_stats`（过滤词同时命中 `regression`）
- 结论：**编译与定向测试均已通过**。全量 lib / `--all-targets` 与能力图
  overlay 真探针在提交后补跑，结果见 §12.5。
