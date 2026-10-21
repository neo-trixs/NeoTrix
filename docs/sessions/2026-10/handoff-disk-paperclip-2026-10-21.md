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

**⚠️ 吸收期的一条判据被证伪，已书面纠正（原判不删）**：
我曾写下「`neotrix-experience absorb` 对非法 domain 的条目**静默丢弃且不点名**」—— **该判断错误**。
开码复核实测：`neotrix-core/src/bin/experience/exp_absorb.rs:237-244` 确实打印
`[absorb] ✗ entry #N: [...]` 并把该条写进 `audit_log`（`decision=invalid`）。
**我误判的根因是取证粒度**：首次 absorb 我用了 `tail -12` **截断了输出** ⇒ 那一行被切掉 ⇒
据此下了「关于整体的」否定断言（正是 R-GRAN-1 的形态）。
⇒ 真实存在的（**较弱**）问题是：**摘要行只报成功数**（`[absorb] N entries from ...`），
**不提示「另有 M 条被拒」** ⇒ 长输出被截断时仍会漏看。
**本窗已修**：`absorb_summary_line()` 让摘要行自带「未落盘 N 条: invalid 1 条 (entry #0); …」，
并加单测 `test_absorb_summary_names_rejected_entries`（变异证据：改回旧格式即红）。
⇒ 经验条目 `branch_disk1021c_1_585646` 已**原位追加纠正**并重算 `content_hash`（不删原判）。
⇒ 附带纪律：**吸收后仍要 `list --cycle` 逐条核对**（摘要行可被截断，核对不能）。

### 3.4 收尾动作

- 隔离 worktree `nt_disk_verify` ⇒ `prune-one --now` **removed，rc=0**（未用全量 `prune --force`，避免带走他窗 10 个活动 worktree）。
- `nt_worktree_gate.sh check` ⇒ 本窗 worktree 已不在列表（余 10 个为他窗的）。
- 交接宣誓 `b445f86a23ff` ⇒ `verify` **OK**。

### 3.5 核心建议的并行执行（第二轮，2026-10-21 17:2x–18:xx）

| 轨道 | 任务 | 状态 |
|---|---|---|
| A | 闭环 `nt_agent.rs` 接线 | **已完成**：他窗 WIP 以 `047ec37b2` 落地后，我方 hunk 成为工作树**唯一**增量 ⇒ `fe4cccefe`（归属门 rc=0/undeclared=0） |
| B | `absorb` 摘要行**点名被拒条目** | **已改**（`absorb_summary_line` + 单测），编译验证排队中（neotrix-core 重编） |
| C | 扫「重开库 ≠ 重启进程」假绿断言 | **已完成**：全仓 15 条候选逐条回读实现 ⇒ **1 条已证伪假绿（我自己的）**、1 条已修好、2 条疑似、9 条有效、3 处覆盖缺口 |
| D | `cache_detector.rs` 重复实现改指统一口径 | 子代理**已改完待收尾**：`cache_detector.rs` 改走 **L2 自己那层的 facade**（`l1_facade.rs` 加 `pub use crate::l1_action::nt_act::nt_act_cleanup::shared::{calculate_directory_size, count_files}`），本地副本删除 ⇒ 符合「改跨层引用的唯一合法通道是消费方自己那层的 facade」；**本窗未提交**（子代理的提交/验证未完成） |
| E | 接手 `nt-core-capability-tree` 编译红 | **已完成**（子代理）：`14234bf2e`（只提交交接件，源码侧回填内容 == HEAD ⇒ 无差异可提交） |

### 3.6 ⚠️ 两条改动**未完成编译验证**（下一窗第一件事就是跑它们）

本机并发风暴（同机 25+ rustc、load 40+）使 `neotrix-core` 的每次重编都以「小时」计，
本窗的验证任务被**服务重启**连续打断 3 次 ⇒ 以下两条**已写完但 cargo 未跑绿**：

| 改动 | 文件 | 验证命令（下一窗跑） | 我做过的核对 |
|---|---|---|---|
| **B′** `absorb` 摘要行点名被拒条目 | `neotrix-core/src/bin/experience/exp_absorb.rs`（新增 `absorb_summary_line`）＋ `tests.rs`（新增 `test_absorb_summary_names_rejected_entries`） | `cargo test -p neotrix --bin neotrix-experience` | ①摘要行形态用**等价 Python 复算**逐字核对过（`[absorb] 1 entries from sess_demo (cycle=cycle_demo) | 未落盘 3 条: invalid 1 条 (entry #0); redundant 1 条 (entry #2); quality_gate 1 条 (entry #3)`，与测试断言逐字一致）②已按 clippy pedantic 去掉 `format_push_string`（改单次 `format!`）③⛔ **但未编译** |
| **P1-4** 幂等键钉基质 | `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_idempotency.rs`（`落盘持久性_重开库仍回放` 补裸 SQL 查行 + 纠正「关连接 = 进程重启」注释） | `cargo test -p neotrix --lib nt_trade_idempotency` | 表名/列名已对 `IDEMPOTENCY_DDL` 核过（`trade_idempotency_keys(key TEXT PRIMARY KEY, …)`）②⛔ **未编译** |

⇒ 这两条的提交信息里**已明示「未编译验证」**，接手者请先跑上面两条命令再信任它们；
若失败，改动很小（一个是 30 行的纯函数 + 一条测试，一个是一条裸 SQL 断言）。

**ⓘ 验证被卡的环境原因（如实记，勿误判为我的改动所致）**：本窗最后一次尝试编译时，主树
`neotrix-core` **红在别窗的 `nt_shield` 在途重构**（3 条 `expected item after doc comment`）：
`l3_embodiment/nt_shield/nt_shield_approval/confirmation_gate/mod.rs:81` ·
`l3_embodiment/nt_shield/http_intercept/mod.rs:59` ·
`l3_embodiment/nt_shield/nt_shield_stealth_net/http_client/mod.rs:74`
—— **全部不在本窗改动文件里**。叠加同机 25+ rustc / load 40+ 的并发风暴，
⇒ 本窗无法在本机把 `neotrix-core` 编译到绿。**接手窗请在主树恢复可编译后先跑 §3.6 那两条命令。**

### 3.7 ✅ 后续复核：P1-4 与 D 轨**已取得绿灯**（本节推翻 §3.6 的部分标注）

- 他窗以 `18fe561bb`（21:39「修三处 HEAD 已提交损坏（core 编译红）」）把主树修回可编译 ⇒
  `cargo test -p neotrix --lib nt_trade_idempotency` ⇒ **21 passed / 0 failed** ⇒
  **P1-4（幂等键裸 SQL 钉基质）已验证**。
- D 轨子代理在**干净检出**里跑完：`cargo test -p neotrix --lib cache_detector` ⇒ **3 passed / 0 failed**
  （含其新增的守卫用例 `test_measurement_uses_unified_symlink_policy`）·
  `cargo test -p neotrix --lib nt_act_cleanup` ⇒ **56 passed / 0 failed**；
  层门 `check-layer-deps.sh --strict` ⇒ **PASS 0 new**；归属门（对 `82077db71`）⇒ **rc=0 / undeclared=0**。
  ⇒ **D 轨（口径统一）已验证**，`82077db71` 的提交信息里那句「未跑 cargo」**已被本节取代**
  （按「纠错写在原处」规矩：原 caveat 保留，追加实测结论）。
- **仍缺验证的只剩 B′ 一条**（`absorb_summary_line`）：本窗最后一次尝试仍在等 artifact 锁，
  未见结果 ⇒ 已登记为 TODO 条目 `absorb-summary-line-verify`（含完成定义与变异探针要求）。

### 3.8 ✅ 全部收口：B′ 也拿到绿灯 ＋ 变异探针成立（TODO 已退场）

- `cargo test -p neotrix --bin neotrix-experience` ⇒ **28 passed / 0 failed**（含新单测
  `test_absorb_summary_names_rejected_entries`）⇒ B′ **验证通过**。
- **变异探针**：把 `absorb_summary_line` 退回旧格式（只报成功数）⇒ 该单测**红**
  （`27 passed / 1 failed`，报「摘要须点名被拒类别 invalid: [absorb] 1 entries from sess_demo
  (cycle=cycle_demo)」—— 旧格式里根本没有被拒信息）⇒ **该测试有鉴别力**，不是装饰。
- 探针**已立即还原**（好版本在 HEAD ⇒ `git checkout -- <file>` 即可精确复位；`git status` 已验空）。
- ⇒ TODO 条目 `absorb-summary-line-verify` 按**蜕皮制**（完成即退场）**已退场**，
  证据留在本节与提交里；`nt_molt.py --check` ⇒ **OK，132 条在账，无违规**。

**⇒ 本窗全部改动的验证终态**：

| 改动 | 验证 | 变异证据 |
|---|---|---|
| 磁盘清理（落盘占用口径 / 有界两段式删除 / 任意树扫描） | `nt_act_cleanup` **56 passed / 0 failed** | 三条变异（改回 `len()` / 去掉兄弟判据 / 去掉挂载检查）各自变红 |
| 审批一次性持久认领（门侧接线 + 库内原语） | `neotrix-neobot --lib approval` **9 passed / 0 failed** | ①认领换回进程内 `HashSet` ⇒ 裸 SQL 断言红（`left: 0, right: 1`）②plan 分支换回 `consumed_plans()` ⇒ 跨重启测试红（`Allow`） |
| 幂等键钉基质（P1-4） | `nt_trade_idempotency` **21 passed / 0 failed** | 裸 SQL 查行（进程全局 map 即红） |
| 磁盘口径统一到 L1（D 轨） | `cache_detector` **3 passed / 0 failed** ＋ `nt_act_cleanup` **56 passed** ＋ 层门 **PASS 0 new** | 子代理在干净检出跑完 |
| `absorb` 摘要行点名被拒条目（B′） | `neotrix-experience` **28 passed / 0 failed** | 退回旧格式 ⇒ 该单测红 |

**E 的实测结论（推翻了我下委托时的前提，如实记）**：我当时的委托前提是「`TermError::TypeMismatch`
装箱重构未完成 ⇒ 31 个 error」。**开码核实后该前提已过期**：
- 装箱重构早在 `3432ec578`（2026-10-21 15:33）就**完整落地**（6 个构造点 + 8 个 `matches!` 全改完）；
  `git show 3432ec578^` 可见改前是**未装箱**形态 ⇒ **该 crate 在任何提交上都没红过**。
- 18:13 主树的真红是 **7 个 error、零个 TypeMismatch**：`unresolved import crate::market::Executability` 等 ——
  根因是 `crates/nt-core-capability-tree/src/market.rs` 自 **17:53:40 起是 0 字节**（别窗在途重构写盘）。
- 处理：按 HEAD **逐字节回填** `market.rs`（`git diff HEAD` 为空 ⇒ 源码侧无差异可提交）⇒
  `cargo check -p nt_core_capability_tree --all-targets` **0 error**、`cargo test` **241 + 3 + 3 全绿**、clippy 27 warning 0 error。

**⚠️ 留给下一窗的共享 index 风险（子代理刻意未动，他人无权改）**：
共享 index 里 `market.rs` 仍是**旧版本**（957 行、三条 `DeclaredOnly`）—— 那是某次 `--only` 提交留下的残留。
**风险**：任何窗口若跑**不带 `--only`** 的 `git commit`，会把这份旧版本提交进去 ⇒ 撤销 `ec19be9f0`
⇒ `market::two_manifest_tests::json清单是编译期清单的超集` 重新变红。
⇒ 索引主人（该 index 的所有者）应先 `git restore --staged crates/nt-core-capability-tree/src/market.rs`
再提交，或一律用 `nt_commit_safe.sh`（临时索引，不动共享 index）。

**ⓘ 另一条并发取证教训**：`git log -S`/开码核实必须**先于**下结论 —— 我在派 E 时把「15:31 的改动」
当成在途 WIP，实际那是**提交** `3432ec578` 的时间戳（它刻意没碰那 6 个文件），
而那 6 个文件的 mtime 实为 **2026-10-20 22:36:01**（一次批量 rustfmt + 去符号）。

**C 的主发现（并已修）**：`approval_claim_survives_reopen` **是假绿** —— 它只断言「重开库后仍 hold」，
而进程内 `static` 集合在**同一进程内跨库重开依然存活** ⇒ 换回进程内**照样绿**；它 doc 里
「进程内实现会红」的说法本身是错的（把「真实重启会清」偷换成了「重开库会清」）。
⇒ 修法 = **裸 SQL 钉基质**（`SELECT COUNT(*) FROM approval_consumptions` 必须为 1；进程全局实现不写这张表 ⇒ 红）。
**P1-3**：`plan` 分支的跨重启性质此前**零证据**（`consumed_plans()` 全仓无测试引用）⇒ 补 `plan_approval_is_not_replayable_after_restart`。
**P1-4**：`nt_trade_idempotency.rs` 同族加固（裸 SQL 钉基质 + 纠正「关连接 = 进程重启」的错注释）。

**变异证据（双向实跑，隔离检出 + 独立 target）**：
- 认领换回进程内 `HashSet` ⇒ `approval_claim_survives_reopen` **红**（`left: 0, right: 1`，红在裸 SQL 断言）；
- plan 分支门侧认领换回 `consumed_plans()` ⇒ `plan_approval_is_not_replayable_after_restart` **红**
  （`重启后同一条 plan 决议不得被再花一次：Allow`）；
- 还原 ⇒ `cargo test -p neotrix-neobot --lib approval` ⇒ **9 passed / 0 failed**。

**ⓘ 并发验证的实操教训**：共享 `target` 排队 40 分钟未跑完（6+ 个 `neotrix-core` 并行重编互抢 CPU 与
artifact 锁）⇒ 改用**独立 `CARGO_TARGET_DIR`** 跑小 crate（neobot crate：约 1 分钟跑完 9 条）。
⇒ 结论已落 KB（`disk1021e_2`）：**小 crate 验证一律用独立 target，别排共享锁的队**。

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
| 未提交改动的去向 | **本窗改动全部已提交**：`13e4d0bfd`（disktree 18 文件）· `fe4cccefe`（nt_agent 门侧接线）· `af0928b7d`（断言钉基质 + plan 分支证据）· `e5e2ccd7d`（B′ + P1-4，**明示未编译验证**）· `14234bf2e`（E 轨子代理）。**唯一仍在他窗手上的**：`nt_agent.rs` 里他窗新的在途 WIP（`nt_changes::ChangeSink`、路径牢笼等）—— 我方该文件的改动**已先行提交**，不与他窗重叠。 |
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

**第二轮（核心建议并行执行）的提交**：改用新立规的 `nt_commit_safe.sh`（**临时索引**，共享 index 不动）：

| 提交 | 内容 | 归属门 |
|---|---|---|
| `fe4cccefe` | `nt_agent.rs` 门侧接线（`allow_once` + plan 两分支改持久认领 + 两条跨重启测试 + 共用 clear helper） | rc=0 / undeclared=0 |
| `af0928b7d` | 认领持久性断言钉基质（裸 SQL）+ plan 分支证据 + 吸收记录同步 | rc=0 / undeclared=0 |

- `nt_commit_safe.sh` 实测效果：提交后**共享 index 里别窗的 25 条暂存原样保留**（未被扰动）✔
- **台账生存检查**：`git show HEAD:docs/.../ABSORPTION-PAPERCLIP-2026-10-21.md | rg -c '<关键条目>'` ⇒ 命中 2 ✔（内容真在 HEAD，不只是"提交成功"）。
- 旧 `git commit --only` 在本轮仍用过一次（`fe4cccefe`，当时新脚本尚未入 AGENTS.md），事后核对：该文件在他窗 `047ec37b2` 落地后**仅剩我方增量** ⇒ 零夹带（`git show --name-only` 已核）。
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
