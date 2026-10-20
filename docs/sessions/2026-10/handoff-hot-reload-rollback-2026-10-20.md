# Handoff — 热重载事务化 + 版本化回滚（2026-10-20）

> 本窗接续「ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE §7 P0」的执行。
> 上一窗（`handoff-data-cell-2026-10-20.md`）留下的**核心余项**里，本窗做完两项：
> ① P0 硬验收「替换脚本：`/reload` 后新行为生效，**旧版本可回滚**」；
> ② 交接件里点名的「`/reload` 有 fail-closed 窗口（摘除与重登之间 `Ok(None)`）」。
> 顺带补上**HTTP `/v1/capabilities/invoke` 的真机端到端证据**（此前只有 hub 层）。

## 1. 会话标识

- 窗口：session `ses_ea8cae1a0ffeIum7nNwtJrV0yK`（主 agent，非子代理）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-20 14:40 CST（`date` 实取；后续提交时间见 §8.6）
- 基线 commit：本窗开工时 HEAD = `61a254bfd`（上一窗交接 + attest）；收工时 HEAD 已被他窗推到 `d32d49aac`
  （他窗提交，非本窗）⇒ **本窗成果以本文件 §3 列出的提交号为准**：
  `bd147f86c`（事务化热重载 + 回滚栈 + 端点）· `e8a08d5f8`（市场清单热重载）·
  `08a45fb33`（复活缺陷修复 + 文档纠偏）· `ffe451e42`（市场清单回滚）·
  本交接件与 attest 另计。

## 2. 目标（一句话）

> 把 ADR P0 的最后一条硬验收「**旧版本可回滚**」做实，并把 `/reload` 的
> **fail-closed 窗口**消掉 —— 两件事都必须是**生产接线**（不是死代码、不是只有测试）。

## 3. 已完成

| # | 事项 | 落点 |
|---|---|---|
| 1 | 热重载改**先换后摘**（事务化）：`CapabilityHub::reload_plugin_entries` | `crates/nt-core-capability-tree/src/nt_hub.rs` |
| 2 | 新增 `ReloadOutcome`（`applied/removed/failures/superseded`）+ `CapabilityHub::replace_executor` | 同上 |
| 3 | **新模块**版本化回滚栈：`push_version/rollback/rollback_all/forget/version_count` | `crates/nt-core-capability-tree/src/nt_rollback.rs`（新文件） |
| 4 | 模块挂载 + 重导出 | `crates/nt-core-capability-tree/src/lib.rs` |
| 5 | serve 侧接线：`reload_manifest_plugins` 改事务化 + 旧版入栈 + `bad_manifests` 如实上报 | `neotrix-core/src/bin/nt_crystal_serve.rs` |
| 6 | **新端点** `POST /v1/capabilities/rollback`（`{"id":…}` / `{"all":true}` / 空 body） | 同上 |
| 7 | `/v1/capabilities` 上报 `rollback_path` + `rollback_ready`；`/reload` 响应字段重排 | 同上 |
| 8 | 测试：hub 3 测 + 回滚栈 5 测 + serve 3 测（含坏清单不连累同层）+ market 5 测 | 同上三文件 + `market.rs` |
| 9 | **市场清单热重载 + 回滚**（`market.rs` 覆盖层 + 历史栈 + serve `scope=market`） | `crates/nt-core-capability-tree/src/market.rs`、`neotrix-core/src/bin/nt_crystal_serve.rs` |
| 10 | ADR §7 追加「P0 实施记录 II / III / IV」 | `docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md` |

### 3.1 语义变化（会改变既有行为，务必知道）

- **旧**：reload = `unregister_namespace(0)`（摘掉**全部** `plugin::`）→ 再 `register`（不覆盖语义所迫）。
  ⇒ 摘与登之间 `Ok(None)`（**fail-closed 窗口**）；**清单写坏 ⇒ 整层插件趴下**。
- **新**：reload = 逐条 `Spine::replace`（先换）→ 再摘「不在新集合里」的 `plugin::`（后摘）。
  ⇒ 清单没变的 id **全程有执行器**；只有**真被删掉**的能力才消失。
- **代价（诚实记录）**：解析不了的清单文件 ⇒ 该 id 不在新集合里 ⇒ **该条能力会被摘**
  （旧语义下它同样会消失，故非回归）；**同层其他能力不再受牵连**（新测固定）。
  要「坏清单保活」需解析层回传失败文件的 id 线索 —— **未做**。

### 3.2 回滚栈契约

- 每 id 上限 **8 版**（`MAX_VERSIONS_PER_ID`）⇒ **单个 id 的历史有界**。
- ⚠️ **勘误（原 §3.2 写「长跑进程内存有界」是过度断言，非作者读 2026-10-20 实证证伪）**：
  **id → 版本表本身无上界**，只有「每 id 8 版」这一层有界；且**能力被摘除时若不清栈，
  已删能力的 `Arc<dyn CapabilityExecutor>` 永远吊着** ⇒ 内存无界。
  ⇒ 已在 `reload_manifest_plugins` 里补 `forget(removed_id)`（摘除即回收）
  **且**在 `nt_rollback::rollback` 里加守卫（已不在脊柱 ⇒ 不复活）。
- `rollback(id)` 走 `Spine::replace`（事务化）⇒ 换回期间该能力**始终有执行器**。
- 被换下的当前版**压回栈顶** ⇒ **回滚可逆**（再调一次即前滚）。
- 锁中毒 / 换回失败 ⇒ `Err`（fail-closed）；无历史版本 ⇒ `Ok(false)`（如实「无版本可退」，不是错误）。
- ⛔ **已从脊柱摘掉的能力不得被回滚「复活」**（`Spine::replace` 是无条件 insert ⇒
  不守卫就会复活；复活即可被 `/invoke` 调用）。

### 3.3 市场清单的热重载 / 回滚语义（与插件侧**两套独立的版本栈**）

- 市场清单此前是 `OnceLock`（进程内只解析一次）⇒ 改 `config/market-manifest.json` **要重启进程**；
  而插件侧已热更 ⇒ **两个平面语义不一致**。现改为**覆盖层**（`RwLock<Option<&'static [ManifestEntry]>>`）：
  `reload_runtime_manifest()` 解析后装入覆盖层 ⇒ **改 JSON 即生效**。
- **fail-closed**：文件在但读不了/解析不了/条目非法 ⇒ `Err` 且**旧清单原封不动**
  （⛔ 绝不「热更失败 ⇒ 换回编译期清单」—— 那会把「已上架能力」悄悄变成「没上架」）。
- **有界**：`ManifestEntry` 是 `&'static str` ⇒ 每次热更泄漏一份解析产物
  ⇒ `MAX_RUNTIME_RELOADS = 256`（次数上限）/ `MAX_MARKET_HISTORY = 8`（历史深度）封顶。
- **回滚**：历史栈 ⇒ `rollback_runtime_manifest()` 换回上一版，**可逆**；
  无版本可退 ⇒ **如实报错**。HTTP 侧：`POST /v1/capabilities/rollback {"scope":"market"}`。
- ⚠️ **首次热更也必须有「上一版」**：进程刚启动时覆盖层是空的（当前生效的是 `OnceLock` 那份）
  ⇒ 第一次热更必须把**启动态**也入栈，否则 `rollback_ready = 0` ⇒ 退不回启动态
  （该缺陷由 HTTP e2e 实测发现并修，已固化为单测 `首次热更也有上一版可退`）。

## 4. 本窗改过的文件（收工时全部已提交，见 §8.2）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `crates/nt-core-capability-tree/src/nt_hub.rs` | 新增 `ReloadOutcome` + 2 个新 API + 3 个新测（+ 1 处注释纠偏） | 是（与 nt_rollback.rs 同批） |
| `crates/nt-core-capability-tree/src/nt_rollback.rs` | 新文件（新模块 + 5 测，含「已摘除能力不被复活」） | 是 |
| `crates/nt-core-capability-tree/src/lib.rs` | `pub mod nt_rollback;` + 重导出 | 是 |
| `crates/nt-core-capability-tree/src/market.rs` | 运行时清单**覆盖层**（热重载）+ 历史栈（回滚）+ 5 测 | 是 |
| `neotrix-core/src/bin/nt_crystal_serve.rs` | reload 事务化 + `/rollback` 端点（`scope=market`）+ 4 测 | 是 |
| `docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md` | §7 追加实施记录 II / III / IV | 是 |

## 5. 下一步（按优先级排序）

1. **DataCell P1/P2 余项**（ADR P1/P2 的真身，本窗未动）：
   - **多 op pipeline**：现只支持**恰好 1 个** `flow_match` op
     （`nt_data_cell.rs` 的 `from_manifest` 硬拒 `pipeline.len() != 1`）
     ⇒ 没有多 op 就没有「recipe 组合」，P1 的迁移无从谈起；
   - **recipe 缓存的真实配额强制**：`nt_basis_audit.py` 只**记账**
     （`recipes=1/128`），运行期**没有**配额闸门（`H_cache` 只是台账数字）；
   - **项类型检查器**（ADR §4.5.4/§4.5.5）：`term`/`basis_refs` 目前只做**等值**校验，
     没有类型族检查 ⇒ 「类型不匹配」只能靠人眼；
   - **生产 cell 迁移**：`nt_square_audit.py` 报 `derived=0`（16 格全是 legacy）
     ⇒ 幻方**还没长出**任何一格；迁移任一格都要显式更新 baseline（门会拦）。
2. **动作 6：`capability_overrides.json` 真 delta**（ADR P0 动作 6，仍未做）。
   三个前提未同时满足：① 预合并的**基础副本**；② `merge_overlay` 的**删除/tombstone 语义**
   （现只支持**增**节点/边）；③ 干净的实时 overlay（`.neotrix/capability_overrides.json`
   仍被他窗改脏）。⛔ 前置未满足前不要改 `save_registry` 写路径。
3. **ADR §6.3 的完整回滚**：目前只回滚**执行器/清单**，没有
   「保留上一版 artifact」与「回归指标越线**自动**回滚」（后者需要指标源）。
4. **插件「坏清单保活」**：解析层需回传失败文件的 id 线索 ⇒ 写坏的清单不再摘掉那条能力
   （现状：坏清单那条会被摘，同层其他能力不受牵连）。

## 6. 阻塞点

- **无阻塞**（本窗范围内全部完成并验证）。
- 外部约束：主工作树有 **30+ 处他窗未提交改动**（数字随他窗活动变化）；`cargo test -p neotrix --lib`
  （lib **测试**档）当前红在他窗 WIP（`consciousness.rs` / `cocoons.rs` / `nt_awaken_loop.rs` /
  `nt_blast_radius.rs` / `nt_graph_index.rs` / `nt_premise_selector.rs` —— `MemoryType` 去 `Copy`
  的在途重构；另有 `crates/neotrix-neobot/src/nt_agent.rs:2192`），**与本窗文件无关**
  （本窗 6 个文件均不在报错列表）。
  ⇒ 本窗的验证一律走**干净检出**（§9.3/§9.4）。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再跑 `git status --short` / `git diff --stat` 核对；
  本窗文件已提交 ⇒ 若 `git status` 里出现它们，说明**有人改了我的文件**，先查 `git log -S`。
- 禁止事项：⛔ 不要改 `.neotrix/capability_overrides.json` 与 `.neotrix/capability_registry.json`
  （他窗在改）；⛔ 不要动 `market.rs` 的 `ManifestEntry` 字段类型（会牵动 `dispatch.rs` 等全部调用方）。
- 风险提示：本窗**建过 1 个 worktree**（`<tmp>/nt_clean_verify`，用于干净检出复算）
  ⇒ **已按 `nt_worktree_prune_one.sh <path> --now` 定向回收**（`prune_exit=0`），
  其独立 `CARGO_TARGET_DIR` 也已删除。共享树里另有 4 个 worktree（其中 3 个带未提交改动、
  2 个近 3h 有活动）⇒ ⛔ 勿手删目录（走 `nt_worktree_gate.sh prune`）。
- 回滚栈是**进程内**状态 ⇒ 重启即丢（与脊柱一致，非持久化）。
- ⚠️ **市场清单的热重载/回滚会泄漏**（`ManifestEntry` 是 `&'static str` ⇒ 每次解析 `Box::leak` 一份）
  ⇒ 已用 `MAX_RUNTIME_RELOADS = 256` / `MAX_MARKET_HISTORY = 8` 封顶；
  **不要为了「方便」把这两个上限去掉**。

## 8. 收工自查（必填）

### 8.1 worktree 去向

`bash plugins/scripts/ops/nt_worktree_gate.sh check` 输出（exit=0，收工时实测）：

```
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
/private/tmp/nt_fix75 | 767b96b55 | HEAD | 0 | 4667M | 4566M | no
…/opencode/nt_wt_c3 | ffe451e42 | HEAD | 6 | 75M | 0M | YES
…/opencode/nt_wt_n3b | eac79b8ed | HEAD | 0 | 75M | 0M | YES
/Users/neo/Downloads/neotrix/.worktrees/d3verify1020 | 542bc53de | HEAD | 2 | 74M | 0M | no
[worktree-gate] worktree=4 个 | 合计 4891M | target 占 4566M
```

- 本会话**新建**的 worktree：**1 个** —— `<tmp>/nt_clean_verify`（干净检出复算用，
  detached 于 `08a45fb33` + 本窗补丁）⇒ **已按
  `nt_worktree_prune_one.sh <path> --now` 定向回收**（输出 `removed: …`，`prune_exit=0`），
  其独立 `CARGO_TARGET_DIR`（`<tmp>/nt_clean_target`）亦已删除（磁盘回落）。
  ⚠️ 回收前该 worktree 是**脏**的（带着本窗补丁）⇒ 闸门先拒（`REFUSE: 脏 worktree`），
  先 `git checkout --` 还原两个文件（补丁已在本窗提交里，无信息丢失）才回收成功。
- 上表其余 4 个 worktree **均为他窗所建** ⇒ 本窗**未** prune（⛔ 不手删他窗目录）。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/nt-core-capability-tree/src/nt_hub.rs` | 事务化热替换 + `ReloadOutcome` + 3 测（+ 1 处注释纠偏） | ☐ 已提交（`bd147f86c` / `08a45fb33`） |
| `crates/nt-core-capability-tree/src/nt_rollback.rs` | 新模块（回滚栈）+ 5 测 | ☐ 已提交（`bd147f86c` / `08a45fb33`） |
| `crates/nt-core-capability-tree/src/lib.rs` | 模块挂载 + 重导出 | ☐ 已提交（`bd147f86c`） |
| `crates/nt-core-capability-tree/src/market.rs` | 运行时清单**覆盖层**（热重载）+ 历史栈（回滚）+ 5 测 | ☐ 已提交（见 §8.6） |
| `neotrix-core/src/bin/nt_crystal_serve.rs` | reload 事务化 + `/rollback` 端点（`scope=market`）+ 4 测 | ☐ 已提交（`bd147f86c` / `08a45fb33` / 见 §8.6） |
| `docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md` | §7 实施记录 II / III / IV | ☐ 已提交 |
| `docs/sessions/2026-10/handoff-hot-reload-rollback-2026-10-20.md` | 本文件 | ☐ 已提交（见 §8.6） |

> 他窗文件（**未**碰、未提交）：`.neotrix/capability_registry.json`、`TODO.yml`、
> `crates/neotrix-neobot/src/nt_store/nt_store_messages.rs`、`desktop-ui/*`、
> `docs/architecture/adrs/ADR-CRYSTAL-RECALL-PLUGGABLE-2026-10-20.md`（他窗新文件）等。

### 8.3 门状态

| 门 | 结果 |
|---|---|
| `cargo test -p nt_core_capability_tree --lib` | ✅ **146 passed / 0 failed**（干净检出复算；本窗累计新增 13 测：hub 3 + 回滚栈 5 + market 5） |
| `cargo test -p neotrix --bin nt-crystal-serve` | ✅ **8 passed / 0 failed**（干净检出复算；新增 3 测：`reload_then_rollback_restores_previous_version`、`reload_reports_broken_manifest_without_killing_others`、`删除能力后回滚不得复活`） |
| `cargo check -p neotrix --bin nt-crystal-serve` | ✅ 通过（干净检出） |
| `cargo test -p neotrix --lib` | ❌ **红在他窗 WIP**（`consciousness.rs` / `cocoons.rs` / `nt_awaken_loop.rs` / `nt_blast_radius.rs` / `nt_graph_index.rs` / `nt_premise_selector.rs` 的 `MemoryType` 去 `Copy` 在途重构；另 `crates/neotrix-neobot/src/nt_agent.rs:2192`）；**本窗 5 个文件均不在报错列表** |
| `python3 plugins/scripts/ops/nt_lock_audit.py` | ✅ 可疑 **0** 处 |
| `bash plugins/scripts/check-naming.sh` | ✅ 存量 1530 → **1528**（-2） |
| `bash plugins/scripts/check-layer-deps.sh --strict` | ✅ PASS（0 violations） |
| `nt_basis_audit.py` | ✅ PASS（`H_basis=18 baseline=18`，recipes 1/128） |
| `nt_square_audit.py` | ✅ PASS（16 格 / derived=0 / legacy=16 / edges=29） |
| `nt_registry_audit.py` | ✅ PASS（71/71/71，skills 71/70，market 7/7） |
| `nt_kernel_surface_audit.py` | ✅ PASS（9 端口，traits 27/0/0） |
| `nt_worktree_gate.sh check` | exit=0 |

### 8.4 记录硬核验

- ☐ **关键动作当轮硬验**：✅ 提交后 `git cat-file -t <hash>` 实测（见 §8.6）；
  文件落盘 `ls -la` 实测；数量项前后计数对照（`133 → 140 → 143 → 146` 测、`5 → 7 → 8` 测）
  均取自**本轮命令输出**（末两个数字来自**干净检出**，见 §9.4）。
- ☐ **时间戳实测**：✅ §1 的 `2026-10-20 14:40 CST` 取自 `date` 命令。
- ☐ **三载体对账**：TODO.yml 未动（本窗无任务条目）⇒ 无「已完成滞留」。
- ☐ **重章**：见 §8.6（`nt_handoff_attest.py stamp` + `verify` rc=0；**改动后已重章**）。

### 8.5 变异证据（「新测不是空转」）

把 `reload_plugin_entries` 临时改回**旧语义**（先摘全部 `plugin::` 再换）后：

```
test nt_hub::tests::热替换_未变能力全程有执行器_不产生空窗 ... FAILED
  left: ["plugin::t_hub_tx_a", "plugin::t_hub_tx_b"]   right: ["plugin::t_hub_tx_b"]
test nt_hub::tests::热替换_不误伤非插件能力 ... FAILED
```

⇒ 两个新测确实在测「不摘本该留下的 id」。探针**已还原**
（`rg 'MUTATION-PROBE' crates/nt-core-capability-tree/src/` ⇒ 零命中，退出码 1）。

### 8.6 提交与盖章

- 代码提交（**4 个**，均 `git cat-file -t` ⇒ `commit`）：
  - **`bd147f86c`** —— 事务化热重载 + 回滚栈 + `/v1/capabilities/rollback`
    （5 文件：`nt_hub.rs` / `nt_rollback.rs` / `lib.rs` / `nt_crystal_serve.rs` / ADR）；
  - **`e8a08d5f8`** —— 市场清单热重载（覆盖层）（3 文件：`market.rs` / `nt_crystal_serve.rs` / ADR）；
  - **`08a45fb33`** —— 复活缺陷修复 + 文档纠偏（4 文件）；
  - **`ffe451e42`** —— 市场清单回滚（历史栈 + `scope=market`）（3 文件）。
- 归属自查：`git log -S 'ReloadOutcome'` / `-S 'rollbackable_ids'` / `-S 'reload_runtime_manifest'`
  均命中本窗提交；`git show --stat` 显示每个提交内**只有**本窗文件（无他窗文件夹带）。
- ⚠️ 共享 index 里他窗暂存的 `neotrix-core/tests/nt_trade_pg_e2e.rs`
  **未被本窗任何提交带走**（提交后 `git diff --cached --name-only` 仍列出它 ⇒ 仍在 index）。
- 盖章：`python3 plugins/scripts/ops/nt_handoff_attest.py stamp <file>` ⇒
  `verify <file>` rc=0（sidecar = `<file>.attest`）。**改动后已重章**。

### 8.7 真机端到端证据（HTTP 层）

脚本：`/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_http_e2e.sh`
（临时件，跑完已 `rm -rf` 数据目录；脚本本身在系统临时目录，非仓内产物）。
独立 `CRYSTAL_CONFIG`（空 token ⇒ legacy 开放）+ 独立 `NEOBOT_DATA_DIR` + 端口 3999。

| 步 | 动作 | 实测输出 |
|---|---|---|
| ① | `GET /v1/capabilities` | `rollback_path: /v1/capabilities/rollback`；`plugin::e2e_echo` 在 `ids` 里 |
| ② | `POST /v1/capabilities/invoke`（v1=cat 回显） | `{"ok":true,…,"output":{"k":"v"}}` |
| ③ | 改清单 → `POST /v1/capabilities/reload` | `{"ok":true,"applied":1,"removed":0,"superseded":1,"rollback_ready":1,…}` |
| ④ | `POST /v1/capabilities/invoke`（v2） | `{"ok":true,…,"output":{"v":2}}`（新行为生效） |
| ⑤ | `POST /v1/capabilities/rollback` | `{"ok":true,"rolled_back":["plugin::e2e_echo"],"errors":[]}` |
| ⑥ | `POST /v1/capabilities/invoke` | `{"ok":true,…,"output":{"k":"v"}}`（**回到旧版本**） |
| ⑦ | 塞坏 JSON → `POST /v1/capabilities/reload` | `bad_manifests:[{"file":"broken.json","reason":"… JSON 解析失败 …"}]`；好能力**仍可调** |

⇒ HTTP `/invoke` 层**首次有真机证据**（此前只有 hub 层端到端），
且「发现→调用→降级→回滚」四段在 HTTP 上串通。

## 9. 非作者读（§8.5 由另一窗/子代理执行后填写）

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| 子代理 `review`（非作者） | 2026-10-20 | ① 提交 `bd147f86c` 存在且**恰好 5 文件**；② 干净检出（detached worktree）下 `140 passed / 7 passed` 且 9 个指定测试名全 `ok`；③ **否证式**：变异探针零残留（`rg -n 'MUTATION-PROBE' crates/…` ⇒ 退出码 1）且实现确为「先 replace 换、再按新集合摘 stale」；④ HTTP 四要素行号（路由 2390-2393 / handler 1055 / `rollback_path` 978 / `rollback_ready` 980 / `reload_plugin_entries` 184 / `push_version` 193）；⑤ `MAX_VERSIONS_PER_ID` 独立复算 = 8 | **5/5 PASS** | 见左；复核方在**干净检出**上复算（主工作树含他窗 WIP，数字不作基线） |
| 子代理 `review`（非作者） | 2026-10-20 | **追加发现**：`nt_rollback::forget` 生产零调用 ⇒ 已删能力被回滚**复活**（`Spine::replace` 无条件 insert）＋ 回滚栈 id 表无上界 ⇒ 内存无界；另 `nt_hub.rs` 一处注释与自家测试相反 | **FAIL（真缺陷）** | 复核方用**外部临时 crate** 实测：`rollback_all: done=["plugin::probe_x"]` ⇒ `in spine AFTER rollback_all ? true`（复活） |

### 9.1 对复核发现的处置（**不删原判，在此书面纠正**）

- 原 §3.2 写的「每 id 上限 8 版 ⇒ **长跑进程内存有界**」⇒ **过度断言，已勘误**（见 §3.2 勘误框）：
  只有「每 id 8 版」有界，**id 表无上界**。
- 复核发现的复活缺陷 ⇒ **本窗已修**（三处：宿主侧摘除即 `forget`、回滚侧守卫、文档纠偏），
  回归覆盖见 §3.2 与 ADR「P0 实施记录 IV」；真机 e2e 证据见 §9.2。
- 复核方提醒：「主工作树含他窗 WIP ⇒ **任何数字型断言只信干净检出**」⇒
  本窗后续数字已在**干净检出**上复算（§9.3）。

### 9.2 修复后的真机 e2e（复活回归）

`删 manifest → /reload` ⇒ `{"removed":1,"rollback_ready":0}` ⇒ `/invoke` 报「能力未上架」
⇒ `/rollback {"all":true}` ⇒ `{"rolled_back":[]}` ⇒ **仍不可调用**（修复前此处会复活并可调用）。

### 9.3 干净检出复算（主工作树含他窗 WIP，数字只信干净检出）

- 检出：`git worktree add --detach <clean-dir> 08a45fb33`；`git status --porcelain` 空。
- 独立 `CARGO_TARGET_DIR`（⛔ 不共享主 target ⇒ 不打断他窗构建）。

### 9.4 干净检出上的实测数字

| 目标 | 命令 | 实测（干净检出） |
|---|---|---|
| capability-tree 全量测 | `cargo test -p nt_core_capability_tree --lib` | **146 passed / 0 failed**（本窗累计新增 13 测：hub 3 + 回滚栈 5 + market 5） |
| serve bin 测 | `cargo test -p neotrix --bin nt-crystal-serve` | **8 passed / 0 failed**（新增 3 测，其余为改写） |

- 检出：`git worktree add --detach <clean-dir> 08a45fb33` + 应用本窗后续补丁
  （`market.rs` / `nt_crystal_serve.rs`）⇒ `git status --porcelain` 仅这两处。
- 独立 `CARGO_TARGET_DIR`（⛔ 不共享主 target ⇒ 不打断他窗构建）。
- 用完按 `nt_worktree_gate.sh prune-one <dir> --now` **定向回收**（⛔ 不手删目录）。
- ⚠️ 主工作树上的同口径数字可能与他窗 WIP 叠加 ⇒ **以本表（干净检出）为准**。

### 9.5 真机 e2e 汇总（4 个脚本，均在系统临时目录，非仓内产物）

| 脚本 | 覆盖 | 关键实测 |
|---|---|---|
| `nt_http_e2e.sh` | 插件热更 + 回滚 | `/invoke` v1→v2→**回滚后回到 v1**；坏清单进 `bad_manifests` 且好能力仍可调 |
| `nt_http_e2e2.sh` | 市场热更 | 改 JSON → `/reload` ⇒ **新哨兵可见、旧哨兵消失**（不用重启）；写坏 ⇒ 旧清单不动 + 如实报错 |
| `nt_http_e2e3.sh` | 复活回归（修复后） | 删 manifest → `/reload`（`removed:1, rollback_ready:0`）→ `/rollback all` ⇒ **仍不可调用** |
| `nt_http_e2e4.sh` | 市场回滚 | `/rollback {"scope":"market"}` ⇒ 换回旧版；再退一次 ⇒ 前滚 |

---

**提交记录**（本窗）：

```
bd147f86c feat(capability): 热重载事务化（先换后摘）+ 版本化回滚栈 + /v1/capabilities/rollback
  crates/nt-core-capability-tree/src/lib.rs          |   3 +-
  crates/nt-core-capability-tree/src/nt_hub.rs        | 226 +++++++++++
  crates/nt-core-capability-tree/src/nt_rollback.rs   | 242 ++++++++++++
  docs/architecture/adrs/ADR-LIGHT-KERNEL-…-2026-10-20.md |  46 +++
  neotrix-core/src/bin/nt_crystal_serve.rs           | 411 ++++++++++++++++++---

e8a08d5f8 feat(capability): 市场清单热重载（覆盖层）—— 两个平面热更语义对齐
  crates/nt-core-capability-tree/src/market.rs       | 202 ++++++++++++++++++++-
  docs/architecture/adrs/ADR-LIGHT-KERNEL-…-2026-10-20.md |  35 +++-
  neotrix-core/src/bin/nt_crystal_serve.rs           |  36 +++++-

08a45fb33 fix(capability): 回滚不得复活已删能力 + 摘除即回收回滚栈（非作者读实证）
  crates/nt-core-capability-tree/src/nt_hub.rs        |   5 +-
  crates/nt-core-capability-tree/src/nt_rollback.rs   |  69 +++++++++++++++++
  docs/architecture/adrs/ADR-LIGHT-KERNEL-…-2026-10-20.md |  26 +++++++
  neotrix-core/src/bin/nt_crystal_serve.rs           |  88 ++++++++++++++++++++++-

ffe451e42 feat(capability): 市场清单回滚（历史栈 + scope=market）—— 热更可一键退版
  crates/nt-core-capability-tree/src/market.rs       | 145 ++++++++++++++++++--
  docs/architecture/adrs/ADR-LIGHT-KERNEL-…-2026-10-20.md |  14 +-
  neotrix-core/src/bin/nt_crystal_serve.rs           |  66 +++++++++---
```

> 本交接件自身的提交见 `git log --oneline -- docs/sessions/2026-10/handoff-hot-reload-rollback-2026-10-20.md`。
