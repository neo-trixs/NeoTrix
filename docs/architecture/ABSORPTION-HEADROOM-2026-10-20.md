# ABSORPTION-HEADROOM-2026-10-20

> **来源**：<https://github.com/headroomlabs-ai/headroom>
> **许可**：Apache-2.0（`raw.githubusercontent.com` 的 LICENSE 实测全文为 Apache 2.0；
> 未复制逐字代码，按机制重写）。
> **快照**：main tree `fbf7bc3278c11975299b9bd0a2ecf200dfd25a05`
> （GitHub API 实取；stars 76.3k / forks 5.9k）。
> **方法**：NTS-B10 URL-only 熔炼模式 —— 零 clone，raw/API 取源，
> 先定公理再推演，只熔炼进既有出口节点。

## 一句话

Headroom 是「LLM 上下文压缩层」：在请求到达模型前，按内容类型压缩
工具输出/日志/代码/RAG 块，原文存入本地 CCR，模型可凭 hash 取回。

## 三条公理（先立公理，再推演）

| 公理 | 内容 | NeoTrix 对应 | 违反后果 |
|---|---|---|---|
| **入口成本公理** | token 成本发生在**发送前**；接收后压缩已经付过钱 | 「只把需要 LLM 的问题丢给 LLM」/ 出口账 | 压缩接在响应侧 = 零成本收益 |
| **可逆公理** | 任何丢弃都必须是「有 hash 的可取回丢弃」 | 指针守恒（正文可寻址） | 压缩变成不可恢复的信息损失 |
| **安全先序公理** | 隐私/密钥扫描必须看**全文**，压缩只能发生在扫描之后 | 出口隐私闸 | 被省略的密钥绕过扫描（安全回归） |

## 机制 → NeoTrix 映射

| 源机制 | 机制要点（实读） | NeoTrix 节点 | 判定 + 消费者（R-P79） |
|---|---|---|---|
| **ContentRouter** | 检测 JSON/代码/日志/搜索/ diff /HTML/表格/配置/文本，分派对应压缩器 | `gateway::nt_context_shrink::shrink_content` | **强化** 网关出口新子能力；消费者 `GatewayV2::call_provider_traced` / `call_provider_stream` |
| **SmartCrusher** | 先试无损表格折叠（≥30% 才采用）；否则评分保留：首 30%、尾 15%、错误 100%、>2σ 离群、BM25 相关、变化点，默认 15 项 | 同上 `shrink_json` | **强化**（降级实现：无 BM25/变化点；错误项最多 8 而非 100%、首尾、2σ、等距采样） |
| **LogCompressor** | 格式检测 → 行级 level/stack/summary 分类 → 评分 → 自适应预算；错误 ± 上下文、warn 去重、栈折叠 | 同上 `shrink_log` | **强化**（降级实现：无格式专属状态机/无自适应预算/无 warn 去重） |
| **CCR** | 原文按 hash 存本地（内存/sqlite/redis），30 min 空闲 TTL、8× 绝对上限；标记带 hash | 同上 `ShrinkStore` + `retrieve` | **强化**（进程内 128 条；未接 sqlite） |
| **CacheAligner** | 只检测“易变前缀”，**从不改写 prompt**；报告给调用方 | `prompt_cache_key`（已有内容键） | **不吸收**：detector-only 无消费者；改写前缀会破坏缓存正确性 |
| **CompressionPolicy** | 按 auth mode 调压缩激进度（PAYG 0.45 / 订阅 0.25；订阅优先缓存稳定） | `ShrinkConfig` | **部分吸收**：只保留 enabled/min_chars/max_keep；NeoTrix 无订阅 auth mode |
| **CodeCompressor** | tree-sitter AST，保 import/签名/类型，压函数体 | — | **不吸收**：需新 tree-sitter 依赖；本轮代码不是主要出口载荷 |
| **Kompress-v2-base** | 本地 HF 文本模型压缩 | — | **不吸收**：新增模型运行时；违反“无 I/O 纯规则优先” |

## 本次落地（同会话接到生产路径）

### 模块

`neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_context_shrink.rs`

- `ShrinkConfig::from_env()`：`NEOTRIX_CONTEXT_SHRINK`（默认开，
  `0|off|false|no` 关）、`NEOTRIX_CONTEXT_SHRINK_MIN_CHARS`（默认 4096，下限 512）。
- `shrink_request(&LlmRequest) -> Cow<'_, LlmRequest>`：无压缩时 `Borrowed`（零拷贝）。
- 只处理 `Role::Tool` 且 `content.len() >= min_chars` 的消息；
  system / assistant / user 一律不动。
- `retrieve(id) -> Option<String>`：按 marker 的 `id=` 取回原文。
- `stored_entries()`：诊断计数。
- `shrink_request_with_stats` / `shrink_request_with_config_stats`：同压缩逻辑，
  额外返回 `ShrinkStats`（`kind` / `messages` / `original_chars` / `kept_chars`；
  字符用 `chars().count()`，不是 UTF-8 字节）。
- `ShrinkProvider`：provider 装饰器，按「隐私闸 → 压缩 → inner provider」
  顺序执行。**这是对话主路径的接缝**：`NeoCodexAgent` 经
  `ProviderCatalog::to_llm_provider()` 直连 provider，不经过
  `GatewayV2::call_provider`；装饰器挂在 `to_llm_provider` 返回处，
  `react_loop` / `stream_react_loop` / interaction 都因此吃到压缩。

### 两路压缩（确定性、无模型、无网络）

| 路径 | 触发 | 保留策略 | 放弃条件 |
|---|---|---|---|
| JSON 表格（无损优先） | 同构对象数组，≥8 项 | 折叠为 `{"_neotrix_table":{"columns":[...],"rows":[[...]],"row_count":N}}`，**保留全部行/值**，只去掉重复键名 | 少于 30% 节省则回落有损路径 |
| JSON 数组（有损采样） | 表格折叠不适用或不足 30% | 错误项（≤8）、首 30%（≤4）、尾 15%（≤3）、数值 2σ 离群（≤4）、等距采样至 16 | 保留项 ≥ 原项数，或节省 <30% |
| 日志 | ≥24 行 | 错误关键词 ±2 行、首 3 行、尾 8 行、上限 120 行 | 无错误行，或保留 ≥80% 行，或节省 <30% |

JSON 输出保持合法 JSON：无损路径折叠为 `_neotrix_table` 对象；有损路径的顶层数组把
`{"_neotrix_shrink": {...}}` 作为首元素（对齐 headroom 的 `_constant_fields` /
`_ccr_dropped` 哨兵约定），对象字段数组则在对象上加 `_neotrix_shrink` 键。
日志输出在首尾写入 `[neotrix-shrink log id=... lines=... kept=...]` 与
`[full output retrievable: id=...]`。

**源码守卫（2026-10-20 补）**：非 JSON 内容先过 `looks_like_code` —— 行首语言
关键字（`fn`/`impl`/`class`/`def`/`import`/`#include`…）、行尾 `{`/`;`/`}`、
或 diff 标记占比 ≥50% 即判源码，**直接跳过**。原因：本轮没有吸收
CodeCompressor；源码若被日志路径压掉中间行，模型拿到不可执行片段，而自动
取回尚未接线。回归测试 `source_code_is_never_log_compressed` 先证明夹具会被
日志路径压，再证明 `shrink_content` 不压（有区分力）。

### 可恢复存储（CCR 模式的降级实现）

- id = SHA-256 前 24 hex（内容寻址；同内容同 id）。
- **仅有损路径入库**；无损表格保留全部行/值，不需要取回。
- 容量 128 条，空闲 TTL 30 min，绝对上限 8× TTL；超出按最近访问（LRU）逐出。
- 进程内 `OnceLock<Mutex<...>>`，无磁盘持久化；重启即失效。
- 这是本轮明确的**降级**：headroom 生产默认 sqlite，我方先保证零新依赖、
  零新进程、零 I/O。

### 安全顺序（硬判据）

压缩点放在 `egress_privacy_guard` 与插件 `pre_request` **之后**、
`provider.complete` / `stream_complete` **之前**：

- `gateway/execution.rs::call_provider`（非流式）
- `gateway/execution.rs::call_provider_stream`（流式）
- `nt_io_neocodex/provider.rs::ProviderCatalog::to_llm_provider` →
  `ShrinkProvider::prepare`（对话主路径；`prepare` 自己先调
  `egress_privacy_guard`，再压缩）

⇒ `egress_privacy_guard` 始终看到全文（非流式路径的插件 `pre_request`
也在压缩前观察完整 body；流式路径本就没有该钩子，不是本轮引入）；
被压缩省略的内容不可能绕过密钥/隐私扫描。

### 自我循环接线（2026-10-20 补）

只接压缩不叫「融入」；本轮补了三条反馈面：

| 面 | 落点 | 证据 |
|---|---|---|
| **对话主路径** | `ShrinkProvider` 装饰 `to_llm_provider` 的 provider | `nt_context_shrink::tests::shrink_provider_compresses_tool_output_before_inner_provider` |
| **能力图** | `.neotrix/capability_overrides.json` 节点 `nt_io_provider::context_shrink`，`provides: [context_shrink, tool_output_compression]`，`constellation: c1unittest`（15 inline unit tests，不虚报 C3） | `by_provides` / `optimal_provider` 可发现；overlay 是持久层，base 注册表不动 |
| **出口账** | `CallEvent.shrink` + JSONL `shrink_kind/messages/original_chars/kept_chars/saved_chars`；报表打印 `context shrink:` 汇总 | `test_egress_event_line_carries_shrink_stats`；`nt_egress_report.py --selftest` |

**并发口径**：`ShrinkStats` 按值随 `call_provider_traced` / `meter_stream_usage`
传递并移入流式泵任务；⛔ 不用全局原子量（并发流会串账）。旧账行没有
`shrink_*` 键 ⇒ 报表按「未上报」处理（分母 `shrink_reported_calls`），
不把历史账误报成 0 节省。

## 证据

- 模块声明：`gateway/mod.rs` 的 `pub mod nt_context_shrink;`。
- 接线：`gateway/execution.rs` 的 `call_provider_traced` / `call_provider_stream`
  （隐私闸之后、provider 之前），以及 `nt_io_neocodex/provider.rs` 的
  `ProviderCatalog::to_llm_provider`（`ShrinkProvider`）。
- 能力图：`.neotrix/capability_overrides.json` 的
  `nt_io_provider::context_shrink`（overlay，不碰他窗的 base 注册表）。
- 单元测试（同文件，15 个）：
  - `json_array_keeps_error_and_round_trips`（错误项保留 + ≥30% 节省 + 原文可取回）
  - `json_object_with_results_field_keeps_shape`
  - `tabular_json_folds_losslessly`（无损折叠保留全部 100 行）
  - `log_keeps_errors_and_round_trips`
  - `source_code_is_never_log_compressed`（源码不被日志路径误压；无 CodeCompressor 时跳过）
  - `plain_tool_text_is_untouched`
  - `system_and_user_messages_are_never_shrunk`
  - `disabled_config_is_zero_copy`
  - `store_evicts_oldest_and_expires`
  - `store_lru_keeps_recently_read_entry`
  - `store_reinsert_after_expiry_does_not_self_evict`
  - `small_json_array_is_not_worth_shrinking`
  - `pretty_json_object_is_never_log_compressed`
  - `stats_record_json_shrink_and_chars`
  - `shrink_provider_compresses_tool_output_before_inner_provider`

复跑：

```sh
cargo test -p neotrix --lib nt_context_shrink
cargo test -p neotrix --lib egress
python3 plugins/scripts/ops/nt_egress_report.py --selftest
```

## 明确未做（附触发条件）

1. **自动检索工具注入**：未把 `neotrix_retrieve` 注入 tools，也未拦截模型
   的检索调用。触发条件：出现真实网关流量且模型确实需要被省略的行。
2. **sqlite 持久化**：跨进程/重启取回需要共享存储。触发条件：多进程代理部署
   或长会话跨重启。
3. **代码/文本压缩**：需要 tree-sitter 或本地模型。当前用 `looks_like_code`
   守卫**直接跳过**源码，不把代码当日志误压；触发条件：实测代码/散文
   占出口 token 主项且 JSON/日志已压完。
4. **CacheAligner**：只检测不改写，当前无消费者。触发条件：实测 prompt cache
   命中率因易变前缀显著下降，且能证明“仅影响键不影响语义”。

### 已做：压缩收益入出口账

`CallEvent` 新增 `shrink: ShrinkStats`；非流式 `call_provider_traced` 返回
`(result, stats)`，流式 `call_provider_stream` 同样返回 stats，经
`meter_stream_usage` **按值移入**泵任务，流终了写入同一条 `CallEvent`。
JSONL 追加 `shrink_kind` / `shrink_messages` / `shrink_original_chars` /
`shrink_kept_chars` / `shrink_saved_chars`；报表汇总 `context shrink:`。
⛔ 未用全局原子量；旧账行缺席 ⇒ 报表按「未上报」处理。

## 全链条审计（复跑入口）

```sh
# 1) 编译
cargo check -p neotrix --lib
# 2) 压缩单测 + 对话主路径装饰器 + 出口账字段
cargo test -p neotrix --lib nt_context_shrink
cargo test -p neotrix --lib egress
# 3) 报表合成夹具（不读真实账本）
python3 plugins/scripts/ops/nt_egress_report.py --selftest
# 4) 能力图 overlay 可解析（不写 base；用临时副本）
tmp="$(mktemp -d)"; cp .neotrix/capability_registry.json .neotrix/capability_overrides.json "$tmp"/
cargo run -q -p nt_core_capability_tree --bin neotrix-capability -- \
  --registry "$tmp/capability_registry.json" get nt_io_provider::context_shrink
# ⛔ get/list 也会 save_registry（写回 registry+overlay）——⛔ 不要把 --registry 指到主树
# 5) 全量 lib（重命令，先过 nt_mem_gate.sh；主工作树有他窗构建时不要并发）
cargo test -p neotrix --lib
# 6) 归属自查（提交后）
git log -S 'nt_context_shrink' --oneline --all -- neotrix-core/src .neotrix docs | head
```

**2026-10-20 实测（干净检出）**：主工作树当时含他窗未跟踪的
`l5_cognition/nt_core_recursive_harness.rs`（WIP，且 `l5_cognition/mod.rs` 已声明），
不能作为编译地面真值。本轮用 `git worktree add --detach` 在 HEAD
`c49f961aa` 上叠加本轮 6 个 Rust 文件，独立 target：

- `cargo check -p neotrix --lib`：**Finished `dev` profile in 6m 26s，rc=0**
- `cargo test -p neotrix --lib nt_context_shrink -- --test-threads=1`：
  **15 passed / 0 failed**，rc=0（编译 13m 45s，运行 0.09s）
- `cargo test -p neotrix --lib egress -- --test-threads=1`：
  **69 passed / 0 failed**，rc=0；含
  `test_egress_event_line_carries_shrink_stats`。过滤词 `egress` 同时命中
  `regression` 系列，69 不是出口账专属条数。
- overlay 真探针（临时副本，`--registry <tmp>`，避免写回主树）：
  `get nt_io_provider::context_shrink` **rc=0**，返回节点
  `provides=[context_shrink, tool_output_compression]`、`constellation=c1unittest`，
  metadata 已含 `source_code_skip` / `call_provider_traced`；临时副本 327 nodes。
- 主树全量：`cargo test -p neotrix --lib` **14369 passed / 0 failed / 41 ignored**，
  rc=0；`cargo check --all-targets -p neotrix` **rc=0**（2m 17s）。

审计判据：① 单测/报表全绿；② 装饰器测试证明 inner provider 看到的是压缩后
内容；③ 出口账测试证明 `shrink_saved_chars = original - kept` 且旧行不误报；
④ overlay 节点能被 `get` 解析；⑤ 无 `unsafe` / 生产 `unwrap`；⑥ 提交后
`git log -S` 只出现在本窗提交（共享工作树归属检查）。

## 与既有能力的关系

- **不是**平行适配器：没有新建 crate、没有第二套路由权威；
  压缩是网关出口的一个子步骤，复用 `LlmRequest` / `Role` / 出口隐私闸。
- **不与**语义缓存/ResponseCache 冲突：缓存键仍由压缩前请求计算；
  压缩只改变实际发给 provider 的 body。
- **不与** necessity 影子闸冲突：necessity 决定“要不要调 LLM”，
  本模块决定“调的时候少喂多少”；两者都在 `gateway/`，互不改写对方裁决。
