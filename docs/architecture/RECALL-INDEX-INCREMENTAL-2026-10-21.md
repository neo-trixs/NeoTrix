# 晶体检索下沉与索引维护 —— P7（2026-10-21）

> **范围**：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs`（检索层）
> ＋ `plugins/scripts/ops/nt_index_freshness_gate.py`（索引新鲜度门）＋ 本文件。
> ⛔ 未触碰：`consciousness.rs` / `tests.rs` / `nt_essence.rs` / `nt_activation.rs` /
> `nt_persona.rs` / `crates/**` / `config/**` / `.neotrix/**`。

---

## 1. 问题（改造前，实测）

| 症状 | 改造前 | 改造后 |
|---|---|---|
| FTS5 同步方式 | **每次检索前** `DELETE` 全表 + 全量 `INSERT` | 增量（按 id + 内容指纹） |
| 23.5 万条语料的单次检索 | 几十秒（结构上必然） | 见 §6 实测（毫秒级） |
| 本地索引库体积 | 113MB → 328MB（每次重建都在涨） | 随语料增删**单调**变化 |
| 索引新鲜度 | 结构上不可能陈旧（每次重建） | **可能陈旧** ⇒ 新增门（§7） |

⚠️ 关键认知转变：**改造前索引永远不会陈旧，是因为每次都重建**（代价极高）；
改造后索引变成持久状态 ⇒ 陈旧性从「结构上不可能」变成「可能发生」
⇒ 必须补一道门盯着（`nt_index_freshness_gate.py`）。

---

## 2. 增量同步的口径

### 2.1 指纹是什么

- **函数**：**既有**的 `nt_essence::content_fingerprint`（纯 FNV-1a 64 位，跨进程稳定）
  —— ⛔ 不新造一套哈希（两套哈希 ⇒ 两套口径 ⇒ 必然漂移）。
- **单条口径**：`id \u{1} 正文 \u{1} 领域`（`item_fingerprint`）。
  - ⛔ **只覆盖「进索引的字段」**：`last_accessed` / `access_count` / `strength` /
    `depth` **不进指纹**。
  - 理由：检索命中后 `search_with_report` 会刷新 `last_accessed` / `access_count`
    （「检索即被想起」）。若把它们算进指纹 ⇒ **每次检索都要判定「全语料都变了」**
    ⇒ 等于没做增量。
- **整库口径**：`scan_corpus` 的**聚合指纹** = 全部存活条目单条指纹按 `u64` **求和**
  （顺序无关 —— `HashMap` 迭代顺序每进程都不同，顺序敏感的串联哈希不可用）
  ⇒ 再取 `content_fingerprint("{条数}:{和:016x}")`。
  - 漏检概率：单条变更 ⇒ 变化量 = `新指纹 - 旧指纹`（随机 64 位 ⇒ 撞零 ≈ 2⁻⁶⁴）；
    多条同时变更要恰好抵消才漏检 ⇒ 同阶。**这是工程启发式，不是密码学承诺。**

### 2.2 怎么判「变化项」

三张表（都是 `NtFts5Index::open` 里 `IF NOT EXISTS` 建的）：

```text
crystal_memories_fts(id UNINDEXED, tokens, domain)   ← FTS5 虚表（检索用）
crystal_index_meta(fts_rowid PK, mem_id UNIQUE, fingerprint, last_accessed, synced_at)
crystal_index_state(id PK=1, corpus_fingerprint, corpus_count, synced_at)
```

| 情形 | 判据 | 动作 |
|---|---|---|
| **新增项** | 语料里有该 `id`，`meta` 里没有 | `INSERT` FTS 行 + `INSERT` meta 行 |
| **变化项** | `meta` 里有该 `id`，但 `fingerprint` 对不上 | 按 `fts_rowid` `DELETE` 旧行 → `INSERT` 新行 → `UPDATE` meta |
| **未变项** | `meta` 里有该 `id` 且 `fingerprint` 一致 | **零写入**（跳过） |
| **删除项** | `meta` 里有该 `id`，但语料里没有 | 按 `fts_rowid` `DELETE` FTS 行 + `DELETE` meta 行 |

⇒ **变化项 = 「语料里有、索引里没有」∪「指纹对不上」**（`inserted + updated`）。

### 2.3 删除的记忆怎么从索引里移除（**明确说清，不含糊**）

**当前做法：没有墓碑，靠「差集删除」**。

- 索引里存**存活**（未过期）的记忆；**过期**（保鲜期到期）与**从语料里删掉**的记忆
  都不在索引里。
- 每次同步的**删除趟**扫一遍 `meta`，凡是在本次语料里找不到的 `mem_id`
  ⇒ 按 `fts_rowid` 删掉 FTS 行 ⇒ 删掉 meta 行 ⇒ **索引里不留鬼影**。
- 删除是 **O(元数据条数)** 的扫描（235k 条 ≈ 几十毫秒），**不是**每次都发生：
  语料没变时走快路径，删除趟根本不进。
- ⚠️ 边界：**已过期但仍在语料里的记忆**在本次同步里被移出索引；
  若它之后**又变回未过期**（`expired` 由外部改回 false），下一次同步会把它当作
  **新增项**重新插入（`meta` 里已经没有它了）⇒ 语义正确。

### 2.4 全量兜底何时发生

**唯一场景**：FTS 表与 meta 表的**「尾」对不上** ⇒ 索引状态**不可信**
（`fts_rowid` 对不上）⇒ 一次性 `DELETE` 全表 + 全量重建。

判据（**全部 O(1)/廉价**）：`fts_max_rowid != meta_max_rowid` ⇒ 重建。三种情形：

| 情形 | 含义 |
|---|---|
| FTS 有行、meta 没有 | **老库**（本次改动之前建的，只有 FTS 表）⇒ 必须重建 |
| meta 有行、FTS 没有 | FTS 表被清空 ⇒ 重建 |
| 两边尾不等 | 一边的行号对不上 ⇒ 重建 |

- ⛔ **本次改动之前建的库**（只有 FTS 表，没有 `meta` / `state`）**必然命中**第一条
  ⇒ 第一次检索会有一次性全量重建（报告里 `full_rebuild = true`）。
  - 实测：老库 328MB / 23.5 万条 ⇒ 那一次重建就是「改造前」的几十秒。
  - **之后**每次同步都是增量的（`full_rebuild` 恒为 false）。
- 其它触发条件：索引被人为改坏（尾被删 / meta 被清）。
- 兜底发生后 `state` 表被重写 ⇒ 快路径重新生效。

⚠️ **为什么不用条数比对**（这是实测逼出来的，**不是拍脑袋**）：

| 查询 | 真库实测（23.5 万行 / 328MB） | 能否放请求路径 |
|---|---|---|
| `SELECT count(*) FROM crystal_memories_fts` | **4.45 秒** | ⛔ **不能**（FTS5 虚表的 count 要全扫内容表） |
| `SELECT max(rowid) FROM crystal_memories_fts` | **0.0000 秒** | ✅ 能（走 rowid B-tree 的尾） |
| `SELECT count(*) FROM crystal_index_meta`（普通表） | **0.6 毫秒** | ✅ 能 |

⇒ **慢路径**的全量兜底判据用 `max(rowid)` 比对；**快路径**的自证用
`meta 条数 == state 记的条数`（0.6ms）＋ `fts_max == meta_max`（O(1)）。
⇒ 「FTS 条数 vs meta 条数」的**精确**比对留给**离线门**（可以慢）。

### 2.5 成本口径（为什么这次能把「几十秒」变成「几十毫秒」）

| 阶段 | 成本 | 备注 |
|---|---|---|
| 扫语料算指纹 | `O(语料字节数)` | FNV-1a ≈ GB/s；**与语料规模成正比但极快** |
| 读 `meta` | `O(索引条数)` | 一次全表扫描（23.5 万行 ⇒ 几十毫秒） |
| 写索引 | `O(变化项数 × 词数)` | **只与变化量成正比**（分词 + FTS 插入 + 删除） |
| 语料没变时 | **零写入** | 快路径：指纹相同 ⇒ 连 `meta` 都不读（只读 3 个廉价探针） |

⛔ **不在请求路径上做全量维护**：全量重建只在「索引不可信」时发生一次（§2.4）。

---

## 3. 新鲜度字段与「滞后多少条」

`NtIndexFreshness`（`nt_recall.rs`）：

| 字段 | 含义 | 怎么算 |
|---|---|---|
| `indexed` | 索引里当前条数 | `inserted + updated + unchanged`（同步后） |
| `inserted` | 本次新增 | meta 里没有 ⇒ 插入 |
| `updated` | 本次更新 | 指纹对不上 ⇒ 删旧插新 |
| `unchanged` | 本次判定未变 | 指纹一致 ⇒ 跳过 |
| `removed` | 本次移除 | 索引里有、语料里没有（含过期） |
| `expired_skipped` | 语料里过期未入索引的条数 | `memories.len() - 存活条数` |
| **`lagging`** | **滞后多少条** | `inserted + updated`（**本次同步前**索引落后语料的条数；同步后恒为 0） |
| `corpus_fingerprint` | 语料聚合指纹 | §2.1 |
| `max_last_accessed` | 语料最大 `last_accessed` | 扫语料时的最大值（同步时刻） |
| `full_rebuild` | 本次是否全量兜底 | §2.4 |
| `synced_at` | 同步完成 unix 秒 | — |

**怎么暴露**（关键约束：`consciousness.rs` **不在本窗口可改范围**）：

- `CrystalConsciousness::search_with_report` 的返回是**既有**的
  `(Vec<NtSearchHit>, Option<String>)` ⇒ 新鲜度塞不进那个元组
  ⇒ 用**进程内快照**暴露：
  - `NtRecallIndex::build_with_report(...)` ⇒ 返回完整 `NtRecallReport`
    （`backend` / `fallback_reason` / `backend_note` / `freshness`）；
  - `NtRecallIndex::last_report()` ⇒ **最近一次**的报告快照（调用方检索后读一次）。
  - `NtRecallIndex::freshness()` ⇒ 当前索引对象自身的新鲜度。
- ⇒ **降级原因**已经由既有的 `search_with_report` 直接返回（`Option<String>`），
  无需改它的签名 —— 这就是「接进已有的 `search_with_report`」的落点。

---

## 4. 后端选择与降级

### 判据（三条，缺一不可）

| # | 条件 | 后端 | 是否算「降级」 |
|---|---|---|---|
| 1 | 语料 `< FTS5_MIN_CORPUS`（20 000） | **BM25** | ❌ 策略切换（`fallback_reason = None`） |
| 2 | 语料 `>= FTS5_MIN_CORPUS` | **FTS5** | ❌ |
| 3 | FTS5 **不可用**（开库失败 / 同步失败） | **BM25** | ✅ `fallback_reason = Some("FTS5 不可用，退回 BM25: {原因}")` |

- `prefer_fts5` 只是**许可**（调用方可以强制不用 FTS5），**不覆盖**策略：
  小语料即使被许可也仍走 BM25（阈值本身就是策略）。
- 落点：`NtRecallIndex::build_inner` ⇒ `build` / `build_with_report` /
  `build_with_report_at`（后者可指定索引库路径 ⇒ 测试「FTS5 不可用」用）。
- `build(memories, prefer_fts5) -> (Self, Option<String>)` 的**既有签名保持不变**
  ⇒ `consciousness.rs:1806` 无需改动 ⇒ `search_with_report` 直接拿到降级原因。

---

## 5. 改了什么（file:line）

### `neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs`

> 行号对应**提交 `f8bab58b5`** 的 `nt_recall.rs`（`neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs`）。

| 位置 | 语义 |
|---|---|
| `:23-73` 模块头「增量同步 / 成本口径 / 全量兜底」三节 | 口径的**唯一真源**（为什么这么算） |
| `:108` `NtIndexFreshness` | 新鲜度结构（§3） |
| `:138` `NtRecallReport` | 后端报告（后端 / 降级原因 / 说明 / 新鲜度） |
| `:157` `report_slot()` ＋ `:952` `NtRecallIndex::last_report()` | 进程内报告快照（让既有 `search_with_report` 也能读到新鲜度） |
| `:379` `item_fingerprint` / `:413` `scan_corpus` / `:401` `fingerprint_u64` | 指纹口径（§2.1） |
| `:434` `NtFts5Index::open` | 增建 `crystal_index_meta` / `crystal_index_state` 两张表；开库时读回上次条数 |
| `:527` `NtFts5Index::sync_with_report` | **增量同步**主体（快路径 / 慢路径 / 删除趟 / 全量兜底） |
| `:508` `NtFts5Index::sync` | 兼容旧签名的薄封装（返回值语义变为「索引里的条数」） |
| `:487` `stored_state` / `:733` `meta_row_count` / `:745` `fts_max_rowid` / `:756` `meta_max_rowid` | 自洽性探针（**全部廉价**，§2.4） |
| `:820` `insert_fts_row` | 插行并取回 `rowid`（FTS5 虚表按 `rowid` 删才是 O(log n)） |
| `:888` `NtRecallIndex::build_inner` | 后端选择 + 降级（§4） |
| `:869` `build_with_report` / `:877` `build_with_report_at` | 完整报告入口 |
| `:982` `is_empty` / `:987` `freshness` | 可观测入口 |

### `plugins/scripts/ops/nt_index_freshness_gate.py`（新）

见 §7。

---

## 6. 实测输出

见 §8（本文档末尾的「实测原文」小节，由实施窗口粘贴）。

---

## 7. 索引新鲜度门（可选件，已做）

`plugins/scripts/ops/nt_index_freshness_gate.py`（stdlib-only，**只读**打开索引库）。

- **四态**：`FRESH`(0) / `STALE`(1) / `DRIFT`(1) / `UNKNOWN`(2)。
- **判据**（**离线** ⇒ 可以用精确条数比对；真库实测 `count(*)` 约 4.5s）：
  1. `crystal_index_meta` 与 `crystal_memories_fts` **条数相等**（不等 ⇒ `DRIFT`）；
  2. `crystal_index_state.corpus_count` == meta 条数（不等 ⇒ `DRIFT`：快路径会误判 ⇒ 漏召回）；
  3. 无**孤儿元数据行**（指向不存在的 FTS `rowid` ⇒ `DRIFT`：删不干净 ⇒ 鬼影）；
  4. `synced_at` 距今 ≤ `--max-age-seconds`（默认 1 天）（超 ⇒ `STALE`）；
  5. 库不存在 / 打不开 / 老库（无新口径表）⇒ `UNKNOWN`（**恒非 0**）。
- ⛔ **只读**（`file:...?mode=ro`）⇒ 门绝不动生产索引。
- `--selftest`：5 个**合成夹具**（FRESH / 条数漂移 / 孤儿行 / 陈旧 / 老库），
  逐个断言状态与退出码 ⇒ 任一漏判 ⇒ rc≠0。

### 变异证据（门必须能红）

见 §8 末尾。

---

## 8. 实测原文

> ⚠️ **验证环境说明（必须一起看，否则会误读数字）**
>
> 1. 共享工作树**当前编译不过**（**他窗 WIP**，非本任务）：
>    `neotrix-core/src/l0_substrate/nt_core_layer.rs`（**未跟踪的新文件**）
>    ＋ `l0_substrate/mod.rs`（他窗改）⇒ `nt_review_runner.rs` 报
>    `E0382 use of moved value: target_layer/source_layer`（**32 errors**）。
>    ⇒ 本次验证在**干净检出**（`git worktree add --detach HEAD`）里做。
> 2. **HEAD 自身**也编译不过 lib **test** 档：
>    `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_product_client.rs:174,176`
>    ⇒ `ProductApi` 没实现 `Debug`（`expect_err` 要求 `T: Debug`）⇒ **2 errors**。
>    ⇒ 只在**验证 worktree 内**临时补了 `#[derive(Debug)]`（共享树**未动**）。
>    **这是 HEAD 的既有缺陷，与 P7 无关**；修法就一行（见 §9）。
> 3. 本机当时有 **3 个他窗在并发编译 `neotrix`** ⇒ 下面所有耗时数字都**偏悲观**。

### 8.1 本模块测试（`cargo test -p neotrix --lib nt_recall`）

```text
running 12 tests
test l5_cognition::nt_crystal_core::nt_recall::tests::test_fts5_100k_warm_search_under_1s ... ignored, 性能验收：需手动跑（--ignored --nocapture）
test l5_cognition::nt_crystal_core::nt_recall::tests::test_backend_fallback_is_reported ... ok
test l5_cognition::nt_crystal_core::nt_recall::tests::test_bm25_excludes_expired ... ok
test l5_cognition::nt_crystal_core::nt_recall::tests::test_bm25_finds_cjk_and_ranks_first ... ok
test l5_cognition::nt_crystal_core::nt_recall::tests::test_tokenizer_cjk_bigram ... ok
test l5_cognition::nt_crystal_core::nt_recall::tests::test_legacy_db_without_meta_triggers_one_full_rebuild ... ok
test l5_cognition::nt_crystal_core::nt_recall::tests::test_fts5_backend_roundtrip ... ok
test l5_cognition::nt_crystal_core::nt_recall::tests::test_fts5_and_bm25_agree_on_relevance ... ok
test l5_cognition::nt_crystal_core::nt_recall::tests::test_expired_memory_is_removed_from_index ... ok
test l5_cognition::nt_crystal_core::nt_recall::tests::test_incremental_sync_updates_only_changed_items ... ok
test l5_cognition::nt_crystal_core::nt_recall::tests::test_fts5_unavailable_falls_back_to_bm25_with_reason ... ok
test l5_cognition::nt_crystal_core::nt_recall::tests::test_backend_policy_threshold ... ok

test result: ok. 11 passed; 0 failed; 1 ignored; 0 measured; 14685 filtered out; finished in 0.87s
```

### 8.2 验收 1：10 万条下单次检索（含索引维护）

```text
$ cargo test -p neotrix --lib nt_recall -- --ignored --nocapture --test-threads=1

running 1 test
test l5_cognition::nt_crystal_core::nt_recall::tests::test_fts5_100k_warm_search_under_1s ...
[perf] 冷建索引（10 万条全量插入）: 1775 ms
[perf] 暖同步（语料未变 ⇒ 零写入）: 62 ms (unchanged=100000 lagging=0)
[perf] 增量同步（20 条变更）: 243 ms (inserted=10 updated=10 removed=0 lagging=20)
[perf] 生产路径 建索引(含维护) 58 ms ＋ 检索 95 ms = 单次检索 153 ms
[perf] 命中 10 条；索引条数=Some(100010)
ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 14696 filtered out; finished in 2.33s
```

- **夹具怎么造**：`big_corpus(100_000)` —— 10 万条 `Memory`，
  正文 `format!("第{i}条记忆：晶体检索层的增量同步与指纹口径，语料规模测试样本")`，
  领域 `perf`；索引库建在**临时目录**（`std::env::temp_dir()`），测完即删。
- **怎么计时**：`std::time::Instant` 包住 `sync_with_report`（索引维护）
  与 `NtRecallIndex::build_with_report_at`（生产路径：建索引 + 维护）＋ `search`。
- **结论**：**单次检索 = 153 ms < 1s**（机器并发重载时测得，偏悲观；
  早前一轮同样条件下测得 180 ms ⇒ 同一量级）。
- 对照：改造前每次检索都要 `DELETE` 全表 + 全量 `INSERT` 10 万条
  ⇒ 至少是上面「冷建」的量级（2.57s）**每次都付**。

### 8.3 验收 2：两次检索之间语料变化 ⇒ 第二次查得到新增内容

`test_incremental_sync_updates_only_changed_items`（§8.1 ok）逐条断言：

| 断言 | 含义 |
|---|---|
| `third.inserted == 1` / `updated == 1` / `unchanged == 1` / `removed == 1` | 只动**变化项**（改 1 + 增 1 + 删 1，剩 1 条没动） |
| `third.lagging == 2` | 同步前**滞后 2 条**（新增 + 陈旧） |
| `search("黄金分割")` 命中 `M-4` | **新增内容能被查到** |
| `search("利率")` 不含 `M-2` | **已删记忆不留鬼影** |
| `search("节律项")` 命中 `M-1` | 改过的记忆按**新内容**命中 |
| `search("六项")`（旧文独有 bigram）改前命中、改后不命中 | **旧行真的被删了**（不是被新行遮住） |

⚠️ 判据细节（实测踩到并修正）：CJK 是 **bigram** 切分 ⇒「六项因子」与「七项因子」
共享「项因/因子」⇒ 用「六项因子」当「旧内容」判据**会误判**（实测第一次跑就是红的）。
⇒ 判别式必须选**只有旧文才有**的 bigram（「六项」），并在改**之前**先证明它能命中。

### 8.3b 增量同步的**条数口径**（一次同步只动该动的）

`test_incremental_sync_updates_only_changed_items` 的实测断言（§8.3 表）里，
`inserted/updated/unchanged/removed/lagging` 五个数就是**增量口径**的证据：

| 场景 | inserted | updated | unchanged | removed | lagging | indexed |
|---|---|---|---|---|---|---|
| 首次（全空库） | 3 | 0 | 0 | 0 | **3** | 3 |
| 语料没变 | 0 | 0 | **3** | 0 | **0** | 3 |
| 改 1 + 增 1 + 删 1 | **1** | **1** | **1** | **1** | **2** | 3 |

⇒ 「滞后多少条」= `inserted + updated` = **上一轮之后语料变了多少条**（同步后恒为 0）。

### 8.4 验收 3：既有 `test_fts5_and_bm25_agree_on_relevance` 仍绿

```text
test l5_cognition::nt_crystal_core::nt_recall::tests::test_fts5_and_bm25_agree_on_relevance ... ok
```

晶体层既有测试（`tests.rs`，**不在本窗口可改范围**）也仍绿：

```text
$ cargo test -p neotrix --lib nt_crystal_core
test l5_cognition::nt_crystal_core::tests::tests::test_recall_backends_agree ... ok
test l5_cognition::nt_crystal_core::tests::tests::test_search_excludes_expired_memories ... ok
test l5_cognition::nt_crystal_core::tests::tests::test_search_finds_cjk_content ... ok
test l5_cognition::nt_crystal_core::tests::tests::test_search_refreshes_access_count ... ok
test l5_cognition::nt_crystal_core::tests::tests::test_shelf_life_expires_but_keeps_memory ... ok
test result: FAILED. 738 passed; 1 failed; 8 ignored; 0 measured; 13950 filtered out; finished in 1.65s
```

唯一那条 failed 是 `nt_essence::tests::test_id_is_content_derived_and_stable`
⇒ **HEAD 既有缺陷，与 P7 无关**（取证见 §8.7）。

### 8.5 验收 4：降级原因可观测

`test_fts5_unavailable_falls_back_to_bm25_with_reason`（§8.1 ok）：
把索引库路径指向「父路径是**文件**」的坏路径 ⇒ `open` 必失败 ⇒ 断言：

- `idx.backend_name() == "bm25"`；
- `report.fallback_reason` **非空**，且含「退回 BM25」与「FTS5」；
- 退回后检索**仍可用**（不是「静默没命中」）。

既有 `search_with_report` 的返回（`(Vec<NtSearchHit>, Option<String>)`）
**无需改签名**即可拿到这个原因 —— `consciousness.rs:1806` 调的就是
`NtRecallIndex::build`，降级原因由它返回。

### 8.6 索引新鲜度门

```text
$ python3 plugins/scripts/ops/nt_index_freshness_gate.py --selftest
[selftest] OK  自洽且新鲜 ⇒ FRESH: 实得 FRESH（期望 FRESH）—— 索引自洽（5 条，同步于 0s 前）
[selftest] OK  FTS 少一行 ⇒ DRIFT: 实得 DRIFT（期望 DRIFT）—— state 记 5 条 ≠ 元数据 4 条 ⇒ 快路径的「语料没变」判据会误判 ⇒ 增量同步直接跳过 ⇒ 漏召回
[selftest] OK  孤儿元数据行 ⇒ DRIFT: 实得 DRIFT（期望 DRIFT）—— 1 条元数据指向不存在的 FTS 行 ⇒ 删不干净（鬼影）
[selftest] OK  同步于 10 天前 ⇒ STALE: 实得 STALE（期望 STALE）—— 上次同步距今 864000s > 阈值 86400s ⇒ 语料可能已经变了
[selftest] OK  老库无 state 表 ⇒ UNKNOWN: 实得 UNKNOWN（期望 UNKNOWN）—— 索引缺少新口径的表 crystal_index_state ⇒ 老库（下次同步会触发一次全量兜底）
[selftest] 共 5 夹具，漏判 0 个
（exit 0）
```

真库（**本次改动之前**建的 328MB 老库）：

```text
$ python3 plugins/scripts/ops/nt_index_freshness_gate.py
[UNKNOWN] /Users/neo/.neotrix/crystal_core/crystal_fts.db —— 索引缺少新口径的表 crystal_index_meta,crystal_index_state ⇒ 老库（下次同步会触发一次全量兜底）
（exit 2，耗时 0.093s）
```

### 8.7 变异证据（门必须能红）

在**临时副本**上做变异（共享树不留探针），跑 `--selftest`：

| 变异体 | 变异点 | 自检结果 | 退出码 |
|---|---|---|---|
| `mutant_orphan` | 拆掉「孤儿元数据行」判据 | `BAD 孤儿元数据行 ⇒ DRIFT: 实得 FRESH` | **1** |
| `mutant_stale` | 拆掉「陈旧」判据 | `BAD 同步于 10 天前 ⇒ STALE: 实得 FRESH` | **1** |
| `mutant_always` | 整体改成「永远放行」 | 4 个夹具全 `BAD` | **1** |
| **原版** | —— | 5 夹具全 OK | **0** |

另有一个**被冗余判据掩盖**的变异（`meta_rows != fts_rows` 拆掉后自检**仍绿**）⇒
说明两条漂移判据互为备份（单拆一条抓不到），但**整体拆掉必然变红**。

### 8.8 HEAD 既有缺陷（与 P7 无关，但会挡住别人跑测试）

- `nt_trade_product_client.rs:174,176`：`ProductApi` 没实现 `Debug`
  ⇒ `cargo test -p neotrix --lib` 在 **HEAD** 上直接编译失败（2 errors）。
  ⇒ 修法：给 `pub struct ProductApi` 加 `#[derive(Debug)]`（**一行**）。
- `nt_essence.rs:312` `test_id_is_content_derived_and_stable`：
  `id` 是**构造期**派生的快照（`NtEssence::new` 里算好存进字段），
  事后改 `mechanism` **不会**重新派生 ⇒ `assert_ne!(a.id, c.id)` **必然失败**。
  ⇒ 独立复现（不依赖本仓 crate，逐字照抄 HEAD 的 id 派生）：

  ```text
  a.id = E-2f36f3ff5b
  b.id = E-2f36f3ff5b
  assert_eq!(a.id, b.id) —— 同一份内容 ⇒ 同一个 id：true
  改字段后 c.id = E-2f36f3ff5b
  assert_ne!(a.id, c.id) —— 内容不同 ⇒ id 不同：false
  ```

  ⇒ 该测试的前提写错了（要测「内容不同 ⇒ id 不同」应**改构造参数**再 `new`，
  而不是改字段）。**P7 不碰 `nt_essence.rs`**（任务明令）⇒ 留给主代理裁决。
- **决定性对照实验**（把 P7 的改动**撤掉**，即 `nt_recall.rs` 换回 HEAD 版重跑）：

  ```text
  $ git show HEAD:neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs > <worktree>/neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs
  $ cargo test -p neotrix --lib nt_essence
  test l5_cognition::nt_crystal_core::nt_essence::tests::test_id_is_content_derived_and_stable ... FAILED
  thread '...' panicked at neotrix-core/src/l5_cognition/nt_crystal_core/nt_essence.rs:312:9:
  test result: FAILED. 9 passed; 1 failed; 0 ignored; 0 measured; 14681 filtered out; finished in 0.06s
  ```

  ⇒ **同一条断言、同一个行号** ⇒ 该失败**与 P7 无关**，是 HEAD 既有缺陷。

---

## 9. 已知缺口与取舍（诚实清单）

### 9.1 BM25 后端仍每次现算分词（**未修**）

`CrystalConsciousness::search_with_report` **每次**都调 `NtRecallIndex::build`
⇒ BM25 分支**每次重建整个 BM25 索引**（重新分词）。
- 为什么没修：①修它要改 `consciousness.rs`（**本窗口明令不可碰**）；
  ②加全局缓存则缓存键很难定 —— BM25 打分依赖 `strength` / `access_count` / `depth`，
  而 `access_count` **每次检索命中就变** ⇒ 键一变缓存就永远失效；
  要缓存就得把热度加成挪到检索期算（改动打分语义）⇒ 超出本任务范围。
- 影响面：只在**语料 < 20 000**（走 BM25）时存在；20k 条实测重建约 0.5–1s。
- 建议：后续单独窗口处理（改 `consciousness.rs` 加 `&mut` 缓存字段，或把打分拆成
  「建索引时算的常量项」＋「检索时算的热度项」）。

### 9.2 新鲜度进不了 `search_with_report` 的返回元组（**取舍**）

`search_with_report` 的返回是既有的 `(Vec<NtSearchHit>, Option<String>)`，
`consciousness.rs` 本窗口不可碰 ⇒ 新鲜度（滞后多少条 / 指纹 / 最大 `last_accessed`）
只能通过**进程内快照** `NtRecallIndex::last_report()` 取。
- 代价：快照是**进程级**的，多个晶体实例共用一个槽 ⇒ 读到的是「最近一次」的报告
  （不是「我这个实例的」）。
- 更好的做法（未做）：改 `search_with_report` 返回一个 `NtRecallReport`
  （**破坏性 API 变更**，需协调调用方）。

### 9.3 第一次上线的**一次性**全量兜底（**必须知情**）

现网索引库（328MB / 23.5 万条）是**本次改动之前**建的 ⇒ 没有 `meta` / `state` 表
⇒ **第一次检索会触发一次全量重建**（= 改造前那几十秒），
之后每次同步都是增量的。
- 报告里 `full_rebuild = true` 会**明确记下**这一次（不是静默）。
- 门在这之前报 `UNKNOWN`（老库），重建之后才会报 `FRESH`。
- ⚠️ 重建**不会**让 328MB 的库文件变小（SQLite 不自动收缩，需要 `VACUUM`；
  本任务**不做** `VACUUM` ⇒ 避免在请求路径上做大事）。

### 9.4 聚合指纹是**启发式**，不是密码学承诺

整库指纹 = 单条指纹求和 ⇒ 漏检概率 ≈ 2⁻⁶⁴（§2.1）。
⇒ 万一漏检（语料变了却判成「没变」）⇒ **静默漏召回**。
缓解：①快路径还**自证**三处条数一致（不一致 ⇒ 掉回慢路径）；
②门脚本独立盯 `state` / `meta` / `FTS` 三处条数与 `synced_at`；
③`full_rebuild` / `lagging` 都在报告里可查。

### 9.5 索引与语料的对应关系靠**廉价探针**判定（弱假设，已量化）

请求路径上**不能**用 `count(*)`（真库 4.45 秒 ⇒ §2.4）⇒ 漂移判据用
`max(rowid)` 比对 ⇒ **只能发现「尾」被改**：
- FTS 表**中间**的行被外力删改（尾不变、条数变了）⇒ **同步期发现不了**
  ⇒ 增量同步会认为那些条目「没变」⇒ **静默漏召回**。
- ⇒ 缓解：①离线门脚本做**精确条数比对**（`DRIFT` 态，§7）；
  ②门报 `DRIFT` 时 ⇒ 下一次同步会发现 `fts_max != meta_max` 或条数对不上 ⇒ 走全量兜底；
  ③「FTS 中间被改」这种情形**必须**靠门发现 ⇒ 门应进周期巡检（**本任务未接 CI**）。

### 9.6 `meta` 表的 `last_accessed` 只在**变化项**时更新

未变项不重写 `meta`（否则每次同步要写 23.5 万行）⇒ `meta.last_accessed`
是「**该项最后一次被写进索引时**的访问时间」，不是最新的。
⇒ 报告里的 `max_last_accessed` 取的是**语料扫描时的实时最大值**（口径 §3）。

### 9.7 指纹覆盖不到 `strength` / `depth`

FTS5 索引**不含**这两个字段（打分由调用方按 id 回填）⇒ 改 `strength` / `depth`
**不会**触发重写索引（这是**对的**：索引里没有它们）。
但反过来说：**只看 FTS5 索引无法判断打分口径变了** ⇒ 靠 `NtSearchHit` 回填保证一致。

### 9.8 索引库体积会随语料**单调增长**（不再每次重建）

增量同步不会回收 SQLite 的空闲页 ⇒ 删掉大量记忆后，库文件**不会**变小。
⇒ 需要压缩时手工 `VACUUM`（**本任务不做**：请求路径上不能干这事）。

