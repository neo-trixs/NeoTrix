# 交接：外贸全流程标准数据格式 + 行业数据知识库（NT-TRADE-KB）

- **窗口日期**：2026-10-09
- **工作树**：`/Users/neo/Downloads/neotrix`（分支 `feat/multi-agent-absorb-2026-10-08`，共享工作树，有他窗 WIP）
- **任务来源**：从 SMB `smb://WESDOM--NAS._smb._tcp.local/企业素材库/` 提取外贸业务数据 → 构建**确定性可调用**的行业知识库

---

## 1. 核心架构决策（⛔ 勿推翻，理由见下）

### 1.1 不做 RAG

价格表是**结构化目录**（`中央产品信息库-0915更新.xlsx` = 6440 行 × 76 列），不是自然语言。正确路径：

```
结构化抽取 → 归一化 schema → 精确 SQL + FTS5 混合检索 → 强制溯源
```

**答案必须带溯源链**（`source_file::sheet(行号, as_of)`）。价格只存**事实**，**算术在 Rust 不在模型**。

### 1.2 稀疏宽列原则

原表 55 个「加价」列极稀疏（实测 56/6440、134/6440 非空）→ 归一化为 `price_rule` 行，不进宽表。

### 1.3 规格身份分层

`product`（型号身份）→ `variant`（product × DN × PN = **可报价最小单元**）。

### 1.4 流程词表对齐既有枚举

12 节点外贸流程词表**对齐仓库既有** `OrderStatus` / `QuoteStatus` / `InquiryStatus`，不自造词。

---

## 2. 本轮产出

### 2.1 代码（⚠️ 未提交，见 §8.2）

`neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_kb/`

| 文件 | 职责 |
|---|---|
| `schema.rs` | DDL 唯一事实源 + `SCHEMA_VERSION=1.1.0` + `ADDITIVE_MIGRATIONS` 增量迁移 + `dedup_repair()` |
| `store.rs` | 查询层：`lookup_price` / `search_text` / `search_assets` / `lookup_rules` / `assemble_quote` / `stats` |
| `ingest.rs` | 价格表归一化 + 资产索引 + 客户 JSON 吸收 + `json_scalar` |
| `stages.rs` | 12 阶段词表 + `infer_stage` 启发式 |
| `classification.rs` | 图/视频/表格 kind 分类 + topic 语义轴 |
| `error.rs` / `mod.rs` | |

Bin（**cargo 自动发现 `src/bin/*.rs`，Cargo.toml 无需改动**）：

- `neotrix-core/src/bin/trade_kb_build.rs`
- `neotrix-core/src/bin/trade_kb_query.rs`

### 2.2 真实数据已建成 KB

`/Users/neo/Downloads/wsd/外贸agent/kb/trade_kb.sqlite3` + `schema.sql`

| 表 | 行数 |
|---|---|
| product | 384 |
| variant | 4530 |
| price | 4983 |
| price_rule | 2863 |
| supplier | 31 |
| customer | **2616**（去重后；源 2652 条，36 条 ID 重复） |
| trade_stage | 12 |
| asset | 1 |
| doc_chunk / certification / project_case | 0（等 NAS） |

`as_of = 2026-09-15`，`DN` 全非空，价格 0 null。

### 2.3 端到端实证（真数据）

```
$ trade-kb-query quote --dn DN50 --model 英标暗杆闸阀 --apply "304(标准件)加价" "编造的加999元"
  + 英标暗杆闸阀 DN50/PN10/16 含税单价   165.00
      ↳ 依据 11、爱阀_报价模板-7-17-修改版.xlsx::修改版
        ← 中央产品信息库-0915更新.xlsx::中央产品信息库(第3行, 2026-09-15版)
  + 304(标准件)加价                       3.00
  = 单价合计 168.00 元 (含税)
```

- 溯源链与 openpyxl 读源表 ground truth **一致**。
- **编造规则「编造的加999元」被静默丢弃**，不进合计 —— cite-or-abstain 的硬落地。

---

## 3. 本轮修复的 4 个真 bug（均带回归测试，43 测试全绿）

### L-A ⭐ 报价底价未钉死种类（最严重）

`assemble_quote` 原先取 `lookup_price(...)[0]`，而 `lookup_price` 不带 `price_kind` 时返回该规格**所有**种类（含 `discount_*`）。若首行是「球铁优惠 20」，则 20 − 20 = **0**，报出一个看似正常的 0 元。

**修法**：`assemble_quote` 默认钉死 `cny_incl_tax`，并用 `BASE_PRICE_KINDS` 拒绝非基础价种类当底价。测试 `non_base_kind_is_rejected_as_base_price` 覆盖。

### L-B `price_rule` 无唯一键 ⇒ 重建即重复

每跑一次 build 追加一份：5194 → 15582（3 倍），distinct 只有 2863。

**修法**：DDL 加 `UNIQUE (variant_id, supplier_id, rule_code, as_of)` + `INSERT ... ON CONFLICT DO UPDATE` + `dedup_repair()` 修复型迁移（重建表，保留 max rowid）。实测：15582 → **2863**，连跑两次数字不变。

### L-C 客户 JSON `id` 是**数字** ⇒ 2652 行全静默跳过

`as_str()` 只认字符串。函数还返回 `Ok`。

**修法**：`json_scalar()` 同时接受数字/字符串。测试 `customers_with_numeric_ids_are_ingested` + `all_rows_unusable_is_an_error_not_silent_zero`（字段全不匹配必须 Err，不能静默 0 行）。

### L-D 旧库缺列 ⇒ `CREATE TABLE IF NOT EXISTS` 不会加列

**修法**：`ADDITIVE_MIGRATIONS` 增量迁移。测试 `additive_migration_adds_missing_column_to_existing_table`。

---

## 4. ⛔ 红灯全在**他窗**，非本会话引入（已取证）

| 现象 | 根因 | 证据 |
|---|---|---|
| feature gates 6 个红（desktop/ios-bridge/onnx/sandbox/simd-vsa/telemetry） | 全挂 `neotrix-core/src/bin/nt_crystal_serve.rs:2088` import `nt_core_capability_tree::dispatch::dispatch` | `dispatch.rs` 的 `pub fn dispatch` **已被他窗删除**（HEAD:159 存在，工作树不存在，mtime 17:31，`M` 未提交） |
| 默认 `cargo check -p neotrix --lib` 8 错 | 全在 L5 `nt_crystal_core`：`E0428` 同名 `pub mod` 重复声明（`nt_crystal_task_fusion` / `nt_shared_mind` / `nt_crystal_dialogue`）+ `E0432` 路径失效 | `nt_crystal_core/mod.rs` **mtime 21:59**，`git status` 显示一批 `R`：`agent_orchestrator.rs → plugins/agent_orchestrator.rs` 等**正在搬迁中** |

⚠️ **接手前先看 `nt_crystal_core` 的他窗重构是否已完成**。本会话最后一次 43 测试全绿是在该重构发生**之前**。若需要复跑我的测试：

```sh
# ⚠️ 依赖 L5 可编译；当前他窗半成品状态下 lib 编不过 ⇒ 先等他们收完
cargo test -p neotrix --lib nt_trade_kb   # 期望 43 passed
```

按 AGENTS.md §2「mtime 数秒内变过 = 他方在写，换文件或先通报」——**未碰他窗文件**。

---

## 5. 明天 NAS 恢复后的操作

```sh
cd /Users/neo/Downloads/neotrix && cargo build --release -p neotrix \
  --bin neotrix-trade-kb-build --bin neotrix-trade-kb-query

./target/release/neotrix-trade-kb-build \
  --root /Volumes/企业素材库 \
  --out "/Users/neo/Downloads/wsd/外贸agent/kb" \
  --as-of 2026-08-10 \
  --price-dir "销售资料/价格表/2026年最新价格表/5月份价格表-已核对待确认-0810" \
  --customers "/Users/neo/Downloads/wsd/外贸agent/data/imported/customers_enriched.json"
```

补的是：资产索引（图/视频/表格）+ `doc_chunk`（现在只有 1 个 asset / 0 chunk）。

---

## 6. 未完成（本会话明确放弃，非遗漏）

1. **`trade_kb_query` 的 `customers` 子命令**（grade/country/salesman 过滤 + RFQ 文本检索）—— 客户数据已入库，但 CLI 还没暴露查询入口。
2. **`外贸agent/kb/数据格式规范.md`**（Agent 取数纪律：cite-or-abstain / 禁止模型算价 / 编造规则会被丢弃）。
3. **NAS 资产 + `doc_chunk`** —— 等 NAS。

---

## 7. 关键约束（下一个 agent 必读）

- **R-P79**：外部技术须同 session 接到生产可用。本模块的复用点：`nt_file_ability`（`read_xlsx_sheets_all` / `classify_format` / `parse_pdf_enhanced` / `merge_tables_with_mode`）。⚠️ `PRICE_TABLE_SCHEMA` 实际路径是 `neotrix-core/src/l1_action/nt_file_ability/merge/nt_merge_types.rs`（SKILL.md 里写的旧路径**已失效**）。
- **依赖**：`rusqlite = { version = "0.31", features = ["bundled", "backup"] }` + `sha2 = "0.10"` 已存在，无需新增。
- **改 `.rs` 后必跑**：`python3 scripts/ops/nt_lock_audit.py neotrix-core/src`（本轮实测 0 可疑）。
- **L11 管道陷阱**：`cargo check ... | tail` 的 `$?` 是 `tail` 的（恒 0）。本轮就踩过一次 —— 要 cargo 的退出码就**别接管道**，改 `> /tmp/x.log 2>&1; echo $?`。

---

## 8. 收工自查（必填）

### 8.1 worktree 去向

```
[worktree-gate] ⚠️  1 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 2 个 worktree 的未提交改动**不在任何提交里**：
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/merge-b
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/verify
[worktree-gate]    删它们必须先 patch 兜底（R-DISK-5）：sh scripts/ops/nt_worktree_gate.sh prune
[worktree-gate] ♻️  target 累计 4161M ≥ 1024M ⇒ 零风险可回收：sh scripts/ops/nt_worktree_gate.sh clean
```

**本会话未新建任何 worktree**（直接在共享主工作树上做）。上表两个脏 worktree 是**他窗**的，未动。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_kb/`（7 个 `.rs`） | 新模块：schema + ingest + store + stages + classification + error + mod | ☐ patch 兜底（见下） |
| `neotrix-core/src/bin/trade_kb_build.rs` | 新 bin | ☐ patch 兜底（见下） |
| `neotrix-core/src/bin/trade_kb_query.rs` | 新 bin | ☐ patch 兜底（见下） |
| `neotrix-core/Cargo.toml` | — | ✅ **无改动**（`src/bin/*.rs` cargo 自动发现） |

**兜底包**：`/Users/neo/Downloads/wsd/外贸agent/handoff-backup/neotrix-trade-kb-2026-10-09.tar.gz`（10 个条目，41.7 KB）

还原：

```sh
cd /Users/neo/Downloads/neotrix && \
  tar -xzf "/Users/neo/Downloads/wsd/外贸agent/handoff-backup/neotrix-trade-kb-2026-10-09.tar.gz"
```

> 未 `git add` —— 共享 index 下「暂存区核对」与「提交」不原子（2026-09-29 两次事故），且他窗正在重构 L5，此时提交会把他窗半成品扫进 commit。若要提交，用 `git commit --only <上述三个路径>`。

### 8.3 磁盘

- 未动主 `target/`（他窗 cargo 在跑时禁止）。
- 未删任何 worktree。

---

## 9. 2026-10-10 进展：接进 agent 工具面（P0）+ 补客户/合同查询

### 9.1 ⛔⛔ 勘误：首版接线是**死的**（2026-10-10 当日推翻当日结论）

> 本节原先写「`ToolOrchestrator.call` 仅测试在调的结论**已被推翻**，`entry/interactive.rs:131`
> 是真实生产装配点，本轮接在这里」——**该判断是错的，现予推翻。**
> 教训：**「构造点是生产」≠「工具通电」。构造 ≠ 调用。**

实测（同日复取证）：
- `orchestrator` 在 `interactive.rs` 出现 6 次：2 次构造、2 次注册、**其余全是注释**
  （`set_tool_orchestrator removed with cli::commands`）；构造后**从未被读取**。
- 全仓 `ToolOrchestrator::call` 的**生产调用点 = 0**（仅 `agent.rs:897/926/938` 三个测试）。
- 真实执行环是 **`neotrix_neobot::nt_agent::execute_tool`** —— 这一点
  `nt_qwen_mm.rs:4` 头部**在 2026-09-29 就实测写明过**（「`ToolOrchestrator.call` 仅测试在调、
  `AgentLoop.with_tools` 仅测试在用、crystal 活环零消费 `NativeTool`」）。
  **我 grep 到过这段警告，却用一条推理把它推翻了 —— 推理打败了实测记录。**

**正确接线（本轮已改）**：能力市场，两侧**同源**（`nt_http_engine.rs` 注释原话：「模型能调用什么
必须与市场对外声称有什么同源」）：
- 挂载：`tool_schemas()` ← `nt_capability_registry::dispatchable_ids()`
- 派发：`capability_invoke` → `spine::dispatch(id)`
- 注册：`entry/dialog.rs` 在 neobot 轮次开跑**之前**幂等调 `ensure_trade_dispatchers()`
- **进程边界**：`neobot` 二进制结构上拿不到派发器（core → neobot 方向固定）⇒ 须在 core 侧进程
  （`neotrix dialog say` / `nt-crystal-serve`）。`neobot capability list` 会如实列出
  「已上架但本进程调不动」—— 当前 7 项，本工具非独有，属**既有架构缺口**。

### 9.2 新增

| 文件 | 内容 |
|---|---|
| `nt_trade_kb/tool.rs`（新） | `TradeKbTool` 实现 `NativeTool`；7 个 action；单元测试 5 条 + 真库冒烟 1 条 |
| `nt_trade_kb/store.rs` | `CustomerQuery`/`CustomerHit`/`ContractQuery`/`ContractHit` + `lookup_customers` / `lookup_contracts`；测试 +4 |
| `nt_trade_kb/mod.rs` | 导出上述新类型 |
| `src/bin/trade_kb_query.rs` | `customers` / `contracts` 子命令（支持 `--json`） |
| `nt_act_trade/tree_dispatch.rs` | **`dispatch_trade_kb`**（复用 `TradeKbTool`，参数口径同源）+ 注册第 4 项 + 接线判据测试 |
| `nt-core-capability-tree/src/market.rs` | `TRADE_MANIFEST` 新增 `NT-ACT::nt_act_trade::trade_kb`（`Executable`，schema 取证自实现） |
| `entry/interactive.rs` | ⛔ **删除**首版死接线，改为指向真实路径的勘误注释 |
| `crates/neotrix-types/.../nt_core_traits.rs` | `ToolOutput` 补 `Debug, Clone, PartialEq, Eq`（`unwrap_err()` 需要 `Debug`） |

**接线生效的唯一判据**（回归测试 `知识库派发器接线生效`）：脊柱派发必须返回 `Some(...)`，
⛔ **不接受 `Ok(None)`** —— 「注册成功」证明不了「能用」，这正是首版翻车的原因。

### 9.3 本轮抓到的 2 个真 bug（测试抓的，不是看出来的）

1. **`ContractQuery` 的 `#[derive(Default)]` 把 `exclude_suspect` 设成 `false`** ——
   与「默认排除解析串味金额」语义**相反**（派生 `Default` 对 bool 恒 false）。已改为手写 `Default`。
2. **`rules` action 不返回 `count`**，与其余 action 响应形状不一致。已统一。

### 9.4 合同离群金额的量化冲击（本轮最重要的数字）

| 查询 | 条数 | 金额总和 |
|---|---|---|
| 默认（排除 `amount_suspect`） | 776 | **18,252,188.24** |
| `--include-suspect` | 778 | **201,013,602,684,969.25** |

**2 行把总额放大约 1,100 万倍。** 已写进 `kb/AGENT-USAGE.md` §1.1b 与 §4。

### 9.5 验证（全部实测）

- `cargo test -p neotrix --lib nt_trade_kb` → **62 passed / 0 failed**（含 `real_db_smoke_when_present`，本地真库跑、CI 自动跳过）
- `cargo test -p neotrix --lib tree_dispatch` → **9 passed / 0 failed**（含新增 `知识库派发器接线生效`）
- `cargo test -p neotrix --bin neotrix-trade-kb-query` → **4 passed**
- `cargo check -p neotrix --all-targets` → **rc=0**（改了共享类型 `ToolOutput` 与共享 crate，故做全量确认）
- `cargo check -p nt_core_capability_tree` → **rc=0**
- `python3 scripts/ops/nt_lock_audit.py neotrix-core/src` → **可疑 0**（改 `.rs` 后重跑）
- `bash scripts/check-feature-gates.sh --quick` → **PASS**（7 个 feature 全 ok）
- 真库端到端：`customers --keyword 闸阀` 命中 3 条（含真实 RFQ 线索「客户要 DN40/DN25 刀闸阀，我们最小 DN50，报不了」= 一个已知丢单点）；`quote` 与 CLI 一致 total=165；`contracts` 默认 776 条。
- **能力上架实证**：`neobot capability list` 首行出现 `NT-ACT::nt_act_trade::trade_kb`，
  与既有 3 项 trade 能力同列于「已登记但本进程无派发器」—— 证明**市场清单侧已生效**，
  且该缺口是架构级（7 项共通）而非本工具独有。

### 9.6 文档

`kb/AGENT-USAGE.md` 已更新：§1.1 新增 customers/contracts 用法与真实 quote 输出（旧示例仍指向本地合并件 `中央产品信息库-0915更新.xlsx`，已订正为 SMB 源）、§1.1b 离群金额量化、§1.2 新 API 表、**§1.3 工具接入说明（已按能力市场订正，含「别接 ToolOrchestrator」的勘误）**、§4 补实测总额。

### 9.7 未做（明确放弃，非遗漏）

- `doc_chunk` 全文检索：构建管线无 chunking 步骤，`doc_chunk` 恒 0 —— 已定为已知缺口。
- tester-army/e2e 录制→回放的源码 grounding：`general` 子代理失败（`unknown certificate verification error`），须改直取 webfetch。
- **`neobot` 独立进程的能力派发**：结构性缺口（core → neobot 方向固定）。本工具与既有 3 项
  trade 能力一样，须在 core 侧进程（`neotrix dialog say` / `nt-crystal-serve`）才可执行。
  修它需要重新设计依赖方向或引入装配层，**不在本轮范围**。

### 9.8 兜底包（本轮）

改了 10 个文件，**均未 `git add`**（共享 index + 他窗活跃，同 §8.2 理由）。
若需提交：`git commit --only <上述 10 个路径>`。
兜底包：`/Users/neo/Downloads/wsd/外贸agent/handoff-backup/neotrix-trade-kb-2026-10-10.tar.gz`（10 条目，54.9 KB）

---

**交接完成。**
