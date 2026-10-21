# Handoff —— P7 晶体检索下沉与索引维护（子代理窗口）

## 1. 会话标识

- 窗口：子代理（主代理派发的 P7 实施窗口），非 tty 编号
- 分支：`feat/multi-agent-absorb-2026-10-08`（与主工作树同分支）
- 交接时间：2026-10-21
- 产出提交：`f8bab58b5 feat(crystal): 检索下沉 —— FTS5 增量同步 + 新鲜度可观测（P7)`（**主代理已提交**）

## 2. 目标（一句话）

> 把 `nt_recall.rs` 的 FTS5 同步从「每次检索全量重建」改成**按 id + 内容指纹的增量同步**，
> 并让**索引新鲜度**与**后端降级**可观测。

## 3. 已完成

- [x] `neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs`
  —— FTS5 改**增量**（`sync_with_report`）：三张表（`crystal_memories_fts` /
      `crystal_index_meta` / `crystal_index_state`）、变化项判定、删除趟、全量兜底、快路径。
- [x] `neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs`
  —— **新鲜度**结构 `NtIndexFreshness`（含「滞后多少条」= `inserted + updated`）＋
      后端报告 `NtRecallReport` ＋ 进程内快照 `NtRecallIndex::last_report()`。
- [x] `neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs`
  —— **后端选择策略**落地（`< FTS5_MIN_CORPUS` ⇒ BM25；`>=` ⇒ FTS5；
      FTS5 不可用 ⇒ 退回 BM25 且**降级原因可观测**），并**接进既有的**
      `search_with_report`（**未改** `consciousness.rs` 的签名）。
- [x] `plugins/scripts/ops/nt_index_freshness_gate.py`（新）—— 索引新鲜度门，
      四态 `FRESH/STALE/DRIFT/UNKNOWN`，含 `--selftest`（5 夹具）与**变异证据**。
- [x] `docs/architecture/RECALL-INDEX-INCREMENTAL-2026-10-21.md`（新）——
      口径 + 成本 + 实测原文 + 已知缺口。
- [x] 验收四条全部拿到**实测输出**（见 §3 文档 §8）。

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs` | 完成，已提交 `f8bab58b5`，测试绿 | ✅ 是 |
| `plugins/scripts/ops/nt_index_freshness_gate.py` | 完成，已提交 `f8bab58b5`，`--selftest` 绿 | ✅ 是 |
| `docs/architecture/RECALL-INDEX-INCREMENTAL-2026-10-21.md` | 完成，**已提交后又有追加编辑**（工作树里仍是 `M`） | ✅ 是（需主代理再提交一次） |

## 5. 下一步（按优先级排序）

1. **提交文档的追加部分**：`docs/architecture/RECALL-INDEX-INCREMENTAL-2026-10-21.md`
   仍是 `M`（`f8bab58b5` 之后追加了：HEAD 对照实验、廉价探针口径、最终实测数字）。
2. **HEAD 既有缺陷（一行修法，主代理裁决）**：
   `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_product_client.rs`
   的 `pub struct ProductApi` **缺 `#[derive(Debug)]`** ⇒ `cargo test -p neotrix --lib`
   在 HEAD 上直接编译失败（2 errors）。本窗口**未改**（不在独占范围）。
3. **HEAD 既有缺陷（测试前提写错）**：
   `nt_essence.rs:312` `test_id_is_content_derived_and_stable` 断言「改字段 ⇒ id 变」，
   但 `id` 是**构造期**派生的快照 ⇒ 该断言必然失败（已用 HEAD 版 `nt_recall.rs`
   做对照实验确认与本任务无关）。修法：改成**改构造参数**再 `new`。
4. **门未接 CI**：`nt_index_freshness_gate.py` 目前只能手跑；建议接周期巡检
   （它对真库要 ~4.5s，可接受）。
5. **BM25 后端仍每次现算分词**（见文档 §9.1）：修它要改 `consciousness.rs`
   或引入带失效策略的缓存 ⇒ 建议单独窗口。

## 6. 阻塞点

- 无阻塞（本窗口的产出已提交、已测）。
- ⚠️ 但**共享工作树当前编译不过**：`l0_substrate/nt_core_layer.rs`（他窗**未跟踪**的新文件）
  ＋ `l0_substrate/mod.rs`（他窗改）⇒ `nt_review_runner.rs` 报 32 个
  `E0382 use of moved value` ⇒ **他窗 WIP**，不在本窗口范围。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再跑 `git status --short` / `git diff --stat` 核对；
  口径真源在 `docs/architecture/RECALL-INDEX-INCREMENTAL-2026-10-21.md`（§2 口径 / §9 缺口）。
- 禁止事项：不要跑 `cargo check --all-targets`；只跑
  `cargo test -p neotrix --lib nt_recall`（本模块 11 passed / 1 ignored）。
- 风险提示：**未与任何他窗改同一文件**（本窗口只碰 `nt_recall.rs` ＋ 两个新文件）。
- ⚠️ **验证必须在干净检出里做**（共享树被 WIP 弄红了）；本窗口用
  `git worktree add --detach HEAD` ＋ 独立 `CARGO_TARGET_DIR`，
  且**只在 worktree 内**临时补了 `ProductApi` 的 `#[derive(Debug)]`（共享树未动），
  收工时 worktree 已 `prune-one --now` 收掉。

## 8. 收工自查（必填）

### 8.1 worktree 去向

`sh plugins/scripts/ops/nt_worktree_gate.sh check` 输出（收工时）：

```text
[worktree-gate] 带未提交改动: 7 个 | 近3h有改动: 7 个
[worktree-gate] ⚠️  7 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 7 个 worktree 的未提交改动**不在任何提交里**：
[worktree-gate]      ⛔ /private/tmp/nt_v
[worktree-gate]      ⛔ /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/nt_p1_verify
[worktree-gate]      ⛔ /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_b22_verify
[worktree-gate]      ⛔ /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_p2p3_final
[worktree-gate]      ⛔ /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_p4_verify
[worktree-gate]      ⛔ /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_v3_verify
[worktree-gate]      ⛔ /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_xproc_verify
[worktree-gate]    删它们必须先 patch 兜底（R-DISK-5）：sh plugins/scripts/ops/nt_worktree_gate.sh prune
[worktree-gate] 💾 兜底 patch 存量：20 个 / 26M（超7天未认领 17 个，认领后自行删除）
```

- 退出码 **4**（他窗 worktree 脏 ⇒ 红）。**本窗口的 worktree 不在上表** ⇒ 已收掉。
- 本会话**新建**的 worktree：

| worktree | 用途 | 去向 |
|---|---|---|
| `…/T/opencode/nt_p7_verify` | 隔离验证（HEAD 检出 ＋ 我的 `nt_recall.rs`） | ✅ 已 `sh plugins/scripts/ops/nt_worktree_gate.sh prune-one <path> --now` 收掉（`[prune-one] removed: …`，rc=0）；收前先复原成干净（内容与共享树一致 ⇒ 无独有改动丢失） |

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs` | FTS5 增量同步 ＋ 新鲜度 ＋ 后端选择 | ☑ `git add` 已提交（`f8bab58b5`，由主代理提交） |
| `plugins/scripts/ops/nt_index_freshness_gate.py` | 索引新鲜度门（新文件） | ☑ `git add` 已提交（`f8bab58b5`） |
| `docs/architecture/RECALL-INDEX-INCREMENTAL-2026-10-21.md` | 口径 + 实测文档（新文件） | ☐ 已在 `f8bab58b5` 提交初版；**收工时的追加编辑仍在工作树（`M`）⇒ 待主代理再提交一次** |

### 8.3 门状态

- `nt_worktree_gate.sh check` 的 exit code：**4**（**他窗** worktree 脏；本窗口的已收掉）。
- 提交前是否跑过 `cargo xl` / `cargo check -p neotrix --lib`：
  ☐ 是（全量 `cargo xl` 未跑 —— **任务明令禁跑全量**；只跑了本模块
  `cargo test -p neotrix --lib nt_recall` ⇒ **11 passed / 0 failed / 1 ignored**，
  以及 `cargo test -p neotrix --lib nt_crystal_core` ⇒ 738 passed / 1 failed
  （**该 failed 是 HEAD 既有缺陷**，见 §5.3，已用对照实验取证））。
- 门红归因：**他窗 WIP**（`l0_substrate/nt_core_layer.rs` 未跟踪新文件 ＋ `l0_substrate/mod.rs`）
  ⇒ **不是**本会话引入。

### 8.4 记录硬核验

- ☑ **关键动作当轮硬验**：`f8bab58b5` 的内容与本窗口实测过的版本**逐字一致**
  （`git show HEAD:<path> | diff -q - <path>` ⇒ 一致）；
  落盘核对 `git status --porcelain` ⇒ 三个文件的状态与 §8.2 一致；
  数量项前后计数对照：索引库 `SELECT count(*) FROM crystal_memories_fts` = **235648**
  （真库，`~/.neotrix/crystal_core/crystal_fts.db` 328.8MB）。
- ☑ **时间戳实测**：`date` 现取；实测数字均来自命令输出（见文档 §8）。
- ☑ **重章**：本文件写完即 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp <file>`。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| （待非作者窗填写） | | | | |

> 主代理提交 `f8bab58b5` 后，若发现 `nt_recall.rs` 的**增量口径**与本件 §3/文档 §2 不一致，
> 以 `git show f8bab58b5:neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs` 为基线复核。
