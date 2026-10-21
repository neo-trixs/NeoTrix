# 交接 —— 磁盘清理补齐（disktree）＋ 审批一次性持久认领（paperclip）· 2026-10-21

## 1. 会话标识

- **窗口**：disktree/paperclip 熔炼窗（本窗）
- **分支**：`feat/multi-agent-absorb-2026-10-08`
- **主工作树**：`/Users/neo/Downloads/neotrix`（**被他窗 WIP 占用**，见 §6）
- **隔离验证树**：`/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_disk_verify`
  （detached HEAD `c5601b1b5`，共享主 `target/`）—— **收工须 `nt_worktree_gate.sh prune`**

## 2. 目标（一句话）

把 `tobi/disktree` 的 core 机制熔炼进既有 `nt_act_cleanup`，补齐磁盘清理的计量口径与删除边界；
同窗接收 `paperclipai/paperclip` 的 URL，把其「执行授权」六条纪律里**唯一有真实缺口**的一条落地。

## 3. 已完成

### 3.1 disktree（磁盘清理）—— 代码 + 单测全绿

| 文件 | 改动 |
|---|---|
| `nt_act_cleanup/shared.rs` | `symlink_metadata`（不跟随链接）；新增 `allocated_bytes`（`st_blocks×512`）/ `calculate_disk_usage`（硬链接 `(dev,ino)` 去重） |
| `nt_act_cleanup/classify.rs`（新） | `ReclaimReason` / `DataKind` / `reclaim_of`（**兄弟上下文判据**）/ `classify_dir` + 7 测试 |
| `nt_act_cleanup/remove_tree.rs`（新） | `plan_removal`（含挂载点**整棵拒**）/ `execute_removal` / `is_mount_point` + 4 测试 |
| `nt_act_cleanup/safety.rs` | 挂载点拒绝；`can_remove_against(..., mount_check)` 让该分支可测 |
| `nt_act_cleanup/cleaning_engine.rs` | 换有界两段式删除；`with_root` 扫描根边界；freed_bytes 走落盘占用 |
| `nt_act_cleanup/scan_engine.rs` | `CleanableItem.reclaim`；`scan_tree`（任意根 + 降序 + 不嵌套）+ 4 测试 |
| `nt_act_cleanup/safe_deleter.rs` | `applescript_escape` **修注入**；目录删除改有界；体积走落盘占用 |
| `entry/clean.rs` | 新 CLI `neotrix clean scan <dir> [--min-bytes] [--json] [--remove] [--force]` |

**验证**：`cargo test -p neotrix --lib nt_act_cleanup` ⇒ **56 passed / 0 failed**（隔离树）。
全量 `--lib` ⇒ 14748 passed / **2 failed**，两条红**与本窗无关且 HEAD 即红**：
① `nt_agent_exec::shell_switch_tests::缺省权限下工具表不变`（该文件在他窗 WIP）；
② `nt_crystal_core::tests::test_cross_cocoon_duplicate_ids_are_rekeyed`。

### 3.2 paperclip（审批一次性）—— 原语 + 接线 + 变异证据全绿

| 文件 | 改动 |
|---|---|
| `crates/neotrix-neobot/src/nt_store/mod.rs` | 新表 `approval_consumptions(claim_key PRIMARY KEY, actor, claimed_at)` |
| `crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs` | `claim_approval_once()`（`INSERT OR IGNORE` **原子认领**）/ `approval_consumed_by()` + 3 测试 |
| `crates/neotrix-neobot/src/nt_agent.rs`（**未提交，见 §4**） | `gate()` 的 `allow_once` 与 plan 两条分支改用持久认领（认领失败 ⇒ Ask 不放行）；`consumed_approvals`/`consumed_plans` 标 `#[allow(dead_code)]` 留痕退役；新增测试 `approval_once_is_not_replayable_after_restart` |

**变异证据（双向跑过）**：
- 把 `gate()` 认领换回进程内 `Mutex<HashSet>` ⇒ 新测试 **红**：
  `panicked at nt_agent.rs:6504: 重启后同一条 allow_once 不得被再花一次：Allow`；
- 还原持久认领 ⇒ `cargo test -p neotrix-neobot --lib approval` ⇒ **8 passed / 0 failed**。

**⚠️ 第一版测试是假绿**：最初写成「重开库后仍 hold」，但进程内静态集合在同进程内**跨重开依然存在** ⇒
变异体也能过。改法是显式 `consumed_approvals().lock().clear()` 模拟进程重启 —— 这才把两态分开。

### 3.3 经验吸收（experience-tree 五阶段，2026-10-21）

| 项 | 值 |
|---|---|
| cycle | `disk1021a`（8 条）+ `disk1021c`（2 条）＝ **10 条**；hub `total_entries` 1311 → **1323**（另 2 条来自自动维度蒸馏） |
| 落点 | KB `kv_store` `experience` 命名空间；`neotrix-experience list --cycle disk1021a` 可逐条核对 |
| 路由 | 新增 8 条 `route_table`（`route-verify` ⇒ **330 routes / 0 ghost**） |
| 吸收的判据类经验 | ①「重开库 ≠ 重启进程」⇒ 变异探针会假绿 ②同文件含他窗 WIP 时 `--only` 不可提交 + 归属三件套 ③Rust 字符串里的 SQL 注释含双引号会提前终止字面量 ④计量口径三查（稀疏/硬链接/符号链接）⑤删除两段式 + 两条硬边界 ⑥「落地 ≠ 闭环」（R-P79 判据＝有活的生产调用点）⑦raw 取件是主路径 ⑧`attest stamp` 必须带文件名 ⑨**absorb 对非法 domain 静默丢弃**（本条是本窗实测发现的门缺陷） |

**⚠️ 吸收期实测到的门缺陷（已记入 KB）**：`neotrix-experience absorb` 对**非法 domain** 的条目
**静默丢弃且不点名**（写 9 条只报「8 entries」，无报错）。本窗那条用 `NT-ABSORB`（不在合法域清单内）
被吞。⇒ 吸收后**必须** `list --cycle` 逐条核对，缺条则换合法域 + **新 session_id** 单独重吸
（复用同 session_id 会被幂等门禁拒）。这是「报 PASS 却少吞了一条」的典型形态。

### 3.4 收尾动作

- 隔离 worktree `nt_disk_verify` ⇒ `prune-one --now` **removed，rc=0**（未用全量 `prune --force`，避免带走他窗 10 个活动 worktree）。
- `nt_worktree_gate.sh check` ⇒ 本窗 worktree 已不在列表（余 10 个为他窗的）。
- 交接宣誓 `b445f86a23ff` ⇒ `verify` **OK**。

## 4. 正在改的文件（关键！逐个列）

| 文件 | 状态 |
|---|---|
| `neotrix-core/src/l1_action/nt_act/nt_act_cleanup/*`（7 文件） | **本窗改动，可提交** |
| `neotrix-core/src/entry/clean.rs` | **本窗改动，可提交** |
| `crates/neotrix-neobot/src/nt_store/{mod.rs,nt_store_ledger.rs}` | **本窗改动，可提交** |
| `crates/neotrix-neobot/src/nt_agent.rs` | ⛔ **本窗只提交不了**：该文件含**他窗 331 行未提交 WIP**（MCP 多模态部件 + `ToolOutcome` 重构）。`git commit --only` 取工作树内容 ⇒ 会把他的 WIP 一起带走。**本窗的 hunk 见 §7**，需在 nt_agent.rs 的 WIP 落地后再单独提交 |
| `docs/architecture/{absorption,sim,adrs,core}/*`（6 文件） | **本窗新建/改动，可提交** |

## 5. 下一步（按优先级排序）

1. **等 `nt_agent.rs` 的他窗 WIP 落地/提交后**，把我方 hunk（§7）单独提交。在此之前该文件**不要** `--only` 提交。
2. 跑 `bash plugins/scripts/check-feature-gates.sh --quick`（本窗改了 `entry/` 与 `nt_store/`，非 feature 门控，但建议确认）。
3. 后续迭代项（本窗刻意未做）：
   - `l2_perception/nt_world/explore/cache_detector.rs` 另有一份**同名私有** `calculate_directory_size`/`count_files`
     （重复实现）⇒ 应改指 `nt_act_cleanup::shared`，否则两套口径会再次漂移。
   - `ReclaimReason` 尚未接入 `catalog.rs` 的固定目标表（现在只有 `scan_tree` 用）。
   - 回收站优先删除（见吸收记录 §4 演化账本）。

## 6. 阻塞点

- **主工作树 `cargo check -p neotrix --lib` 红**：错误全在 `crates/nt-core-capability-tree/src/{nt_term,nt_synth}.rs`
  （`TermError::TypeMismatch` 装箱重构未完成）。**非本窗改动**，勿接手修。
- **`crates/neotrix-neobot` 整 crate 处于他窗热区**（11 文件近期改动：`nt_agent.rs` / `nt_policy.rs` /
  `nt_tool_exec.rs` / `nt_provider.rs` / `nt_acp.rs` / `nt_http_engine.rs` / `nt_mcp_bridge.rs` /
  `nt_base_url_guard.rs` / `nt_core.rs` / `lib.rs` / `bin/neobot.rs`）。本窗只动了 `nt_store/`（冷）+ `nt_agent.rs`。

## 7. 给接手会话的话

### 7.1 我改在 `nt_agent.rs` 的两个 hunk（用于归属自查）

两处都是 `let spent = consumed_approvals()...` / `consumed_plans()...` 的 `if spent {…} else {…}`
被替换成 `match store.claim_approval_once(&key, actor.as_str()) { Ok(true) => …, Ok(false) => …, Err(e) => … }`：

- `gate()` 的 **plan 分支**（原 `consumed_plans()`），
- `gate()` 的 **`allow_once` 分支**（原 `consumed_approvals()`），

外加：两个 helper 函数上各加 `#[allow(dead_code)]` + 注释「已退役」；新增测试
`approval_once_is_not_replayable_after_restart`（含 `consumed_approvals().lock().clear()` 模拟重启）。

**归属自查**：`git log -S 'claim_approval_once' --oneline -- crates/neotrix-neobot/src/nt_agent.rs`
—— 若出现在别人的提交里，说明被顺带扫走了（本仓已知形态）。

### 7.2 三条判据（照抄结论，别照抄数字）

- **「重开库」不等于「重启进程」**：进程内静态集合跨库重开依然存活 ⇒ 用它做变异，测试会假绿。
  要证伪「持久 vs 进程内」，必须显式清掉进程内状态。
- **落盘占用 ≠ 表观长度**：任何「可回收多少」的报数必须走 `calculate_disk_usage`；
  `metadata().len()` 在这个用途上没有正确读法。
- **含挂载点的树整棵拒**，不做半截删除 —— 半截状态在报告里只会显示「失败」。

## 8. 收工自查（必填）

| 项 | 结果 |
|---|---|
| `nt_worktree_gate.sh check` | 见下方执行记录（本窗收工跑 `prune` 收掉 `nt_disk_verify`） |
| 自己开的 worktree 已收 | `nt_disk_verify` → `nt_worktree_gate.sh prune` |
| `nt-no-star-noise.sh` | 见 §8.1（本窗只改 Rust/文档，装饰符号规则 R-DECOR-1 已自查） |
| `check-layer-deps.sh --strict` | 见 §8.1 |
| `nt_lock_audit.py` | **改了 `.rs` ⇒ 必须重跑**（见 §8.1；不沿用旧值） |
| 未提交改动的去向 | `nt_agent.rs` 的本窗 hunk 留在工作树，说明见 §4/§7.1；其余 13 文件已 `--only` 提交 |
| 他窗/环境问题归因是否已证伪 | 本窗两条红（`nt_agent_exec` 工具表、`crystal_core` 重键）在**干净检出上复现** ⇒ 是 HEAD 既有问题，**不是本窗引入**，也**不是**他窗 WIP 的后果（与「他窗产物导致红」这一常见误判区分开） |

### 8.1 门执行记录（2026-10-21 本窗实测）

| 门 | 命令 | 结果 |
|---|---|---|
| 装饰符号 | `bash plugins/scripts/ops/nt-no-star-noise.sh` | **RC=0**；NOTE 列为**已登记存量 9 处 / 6 文件**（`nt_feed_watch.py` / `nt_layer_vocab.py` / `nt_locate.py` / `nt_neobot_nightly.sh` / `nt_skill_contract_audit.py` / `nt_zero_consumer_audit.py`）—— **本窗文件一个都不在列** |
| 层依赖 | `bash plugins/scripts/check-layer-deps.sh --strict` | **PASS**：`violation sites: 0   baseline entries: 0`，RC=0 |
| 锁审计 | `python3 plugins/scripts/ops/nt_lock_audit.py` | **扫描 neotrix-core/src — 可疑 0 处**，RC=0（本次改了 `.rs`，**重跑取得，非沿用旧值**） |
| 清理模块单测 | `cargo test -p neotrix --lib nt_act_cleanup`（隔离树） | **56 passed / 0 failed** |
| 审批模块单测 | `cargo test -p neotrix-neobot --lib approval`（隔离树） | **8 passed / 0 failed**（含新增 4 条） |
| 变异探针 | 认领换回进程内 `Mutex<HashSet>` | **红**：`重启后同一条 allow_once 不得被再花一次：Allow` |
| 全量 lib | `cargo test -p neotrix --lib`（隔离树） | 14748 passed / **2 failed**（均 HEAD 既有，见 §3.1） |

### 8.2 提交归属记录

- 提交：`13e4d0bfd`（18 文件，1978+/61-），**不含** `nt_agent.rs`、**不含**他窗 pet 文件。
- `git log -S 'claim_approval_once' -- crates/neotrix-neobot/src/nt_agent.rs` ⇒ **空**
  （证明本窗 hunk **没有**被任何提交带走，他窗日后提交时需自行识别）。
- `git log -S 'claim_approval_once' -- crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs` ⇒ `13e4d0bfd` ✓
- 提交时索引里已有他窗暂存的 `pet.rs` / `nt_pet_presence.rs` / 两份 pet 文档 ——
  `--only` 未把它们带走（`git show --name-only` 已核）。
- **机械版归属门**（AGENTS.md 2026-10-21 新规，本窗首批使用）：
  - `check-commit-attribution.sh --commit 13e4d0bfd --declared <18 路径清单>` ⇒
    `rc=0 declared=18 commit_files=18 undeclared=0`；
  - `check-commit-attribution.sh --commit 006aaa804 --declared <1 路径>` ⇒
    `rc=0 declared=1 commit_files=1 undeclared=0`；
  - `check-commit-attribution.sh --commit a7fbf0297 --declared <1 路径>` ⇒ `.attest` 侧车。
  - ⚠️ 该门**无声明输入时返 rc=2（判据没生效），不许当绿** —— 本窗第一次跑就是 rc=2，补声明清单后才得 rc=0。
  - ⚠️ 已知边界：**同文件内**他窗的 hunk 混进已声明文件时，文件级判据看不见 ⇒
    `nt_agent.rs` 因此**整文件不进本窗提交**（见 §4）。
- **隔离 worktree 已定向回收**：`prune-one <nt_disk_verify> --now` ⇒ `removed`，rc=0。
  回收前先 `git checkout -- . && git clean -fdq`（13 项脏文件全为冗余副本：
  代码已在 `13e4d0bfd`，`nt_agent.rs` 的 hunk 在主树工作副本里）。
  ⛔ 未用全量 `prune --force`（会带走他窗 10 个活动 worktree）。
- **交接宣誓**：`nt_handoff_attest.py stamp <本文件>` ⇒ `0dc25ae1fbd8`（侧车 `.attest` 已提交 `a7fbf0297`）。
  ⚠️ 该脚本 **`stamp` 必须带文件名参数**；不带参数只打印用法、**不落章**（本窗踩过一次）。
