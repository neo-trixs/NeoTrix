# ABSORPTION — 模型能力（窗口）吸收面：从「猜文件名」到「读权重 + 实时读数」

> 批次：2026-10-29（本窗，动态上下文窗口任务的 §2「晶体吸收」落账）。
> 本档不是外部仓库吸收，而是**我方能力口径的变更记录**：窗口的真源从「文件名分档」
> 换成「GGUF header 实测 + 运行时生效档」，并把这条事实接进晶体能力视图与统一模型池。
> 之所以立档：这类「口径搬家」若不留痕，下一个 agent 会照旧按文件名推断（本仓已错过两次）。

## 变更前 / 变更后（判据搬家）

| 事实 | 改前真源 | 改后真源（本窗） |
|---|---|---|
| 模型**原生**窗口 | `is_qwen_hybrid(文件名)` 猜（hybrid→262144 / dense→8192） | `gguf_max_context_tokens()` 读 GGUF header（读不到 ⇒ `None`，**不猜**） |
| 启动窗口档 | 按体积硬分档 | `largest_affordable_ctx()`：架构天花板 ∩ GGUF ∩ 硬件 KV 预算 |
| **此刻生效**窗口 | 无处可查（`ctx_size` 会被启动阶梯改写，语义混用） | `live_ctx_tokens()` / `live_max_ctx()`（原子量，只在 `spawn_and_wait` 成功后发布） |
| 池侧模型窗口 | 无字段 | `UnifiedModelEntry.max_context_tokens`（权重读）+ `effective_context_tokens`（实时读） |
| 晶体能力视图 | `nt_local_model` 只报「权重可发现」 | 增报每个权重的原生窗口，能力 id `nt_local_model::dynamic_context` |
| 选路窗口维 | 无（`Consider adding: Capability matching` 停在注释） | `provider_context_window()` + `order_chain_by_context()`，本地用**生效档**不用目录常数 |

## 为什么「生效档」必须与「天花板」分开（本窗的关键设计）

启动 OOM 阶梯会把服务压到 `ctx_size` 之下。若只有一个字段，两种语义会互相污染：

- 用天花板派活 ⇒ 第一次长请求即撞 `context_length_exceeded`（阶梯已把实际窗口压小）；
- 用生效档当天花板 ⇒ 一次 OOM 后**永久**失去长窗口能力（对话又会被打断）。

因此 `max_ctx` 与 `current_ctx` 分字段，且收缩只动 `current_ctx`（落点
crates/neotrix-neobot/src/nt_llama.rs:1027 的 `max_ctx` 字段文档写明这条不变量）。
读数台单点发布：只在 `spawn_and_wait` 成功后写（crates/neotrix-neobot/src/nt_llama.rs:102），
避免「配置改了但服务没起」被下游读成真实状态。

## 证据 / 引文（落点，本窗 `rg -n` 现查）

外部依据（许可与方法学见 §1.1 的 colibri 档，此处只记窗口这件事的判据出处）：
- GGUF KV 成本口径：本仓 `crates/neotrix-neobot/src/nt_llama.rs:1346-1370` 的预算注释块
  （混合架构 8 层真注意力 × 2(K+V) × 4 kv_heads × 160 head_dim ⇒ q4_0 ≈ 5.6 KB/token）。
  ⛔ 本窗**不新造**该常数，只把它从注释升级为可执行判据 `ctx_grow_fits_memory`。
- Qwen 官方「thinking 至少 128K 上下文」：既有依据，仍由 `ARCH_CEILING_HYBRID` 承载。

我方落点（file:line）：
- crates/neotrix-neobot/src/nt_llama.rs:407 —— `gguf_max_context_tokens()`（header 解析入口）
- crates/neotrix-neobot/src/nt_llama.rs:416 —— `parse_gguf_max_context()`（纯函数，可对字节夹具测试）
- crates/neotrix-neobot/src/nt_llama.rs:107 · 117 —— `live_ctx_tokens()` / `live_max_ctx()`
- crates/neotrix-neobot/src/nt_llama.rs:1198 —— `largest_affordable_ctx()`
- crates/neotrix-neobot/src/nt_ctx_gauge.rs:100 —— `CtxGauge`（跨层读数台，L1 写 / L5 读）
- crates/neotrix-neobot/src/nt_ctx_gauge.rs:188 —— `publish_fit_limits()`（L5→L1 的数字通道）
- neotrix-core/src/l1_action/nt_io/nt_io_provider/catalog/model_pool.rs:48 · 54 —— 池侧两字段
- neotrix-core/src/l1_action/nt_io/nt_io_provider/catalog/model_pool.rs:526 · 552 —— `select_with_context` / `max_available_context`
- neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/routing/selection.rs:156 · 171 —— `provider_context_window` / `order_chain_by_context`
- neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_local_model.rs:53 · 197 · 263 —— 晶体侧窗口上报 + 能力 id

## 测试与门（新判据必须先证明自己会失败）

- `cargo test -p neotrix-neobot --lib` = **1615 passed / 0 failed**（本窗末次全量）。
- `cargo test -p neotrix-neobot --lib nt_llama` = 41 passed，含窗口解析的**脏输入四例**
  （非 GGUF magic / 窗口不可信 / n_kv 脏数 / 截断 header ⇒ 一律 `None`，不许给部分结果）。
- `cargo test -p neotrix --lib`（context 相关）= 261 passed；gateway = 207 passed；
  crystal = 924 passed；`register_all_wires_every_plugin` = 1 passed（插件数 71→**72**）。
- 分层门 `bash plugins/scripts/check-layer-deps.sh --strict` = **PASS 0 new**
  （本窗所有跨层数据走 `nt_ctx_gauge` 的「低层写、高层读」通道，未新增 L1→L5 引用，
  也未使用 `ALLOW` 豁免）。
- 锁审计 `python3 plugins/scripts/ops/nt_lock_audit.py` = 可疑 **0** 处（改 `.rs` 后重跑）。
- 命名门 `check-naming.sh`：本窗新增文件全部 `nt_` 前缀；该门当前判红的 2 个文件
  （`neotrix-core/src/entry/attention.rs`、`entry/goal.rs`）**非本窗所造**，属他窗 WIP。

## 不做什么（防误读）

- ⛔ 不把「读不到 GGUF header」兜底成某个默认窗口：`max_context_tokens = 0` 表示**未知**，
  未知在选路里判 0 分沉底但**不剔除**（把「我们不知道」写成「它不行」会收窄回退面）。
- ⛔ 不在 route() 里重启进程：晶体只做需求记账（`note_required_ctx`）与池筛选，
  窗口旋钮属 L1 反应层 —— 否则「选模型」变成有副作用的操作。
- ⛔ `required_ctx` 是**提示**不是台账：链构建用 `take_required_ctx()` 读后归零，
  否则一次长任务会把后续所有短任务的选路永久带偏（持久证据另存 `last_required_hint`）。
