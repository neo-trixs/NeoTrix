# Handoff — 热重载事务化 + 版本化回滚（2026-10-20）

> 本窗接续「ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE §7 P0」的执行。
> 上一窗（`handoff-data-cell-2026-10-20.md`）留下的**核心余项**里，本窗做完两项：
> ① P0 硬验收「替换脚本：`/reload` 后新行为生效，**旧版本可回滚**」；
> ② 交接件里点名的「`/reload` 有 fail-closed 窗口（摘除与重登之间 `Ok(None)`）」。
> 顺带补上**HTTP `/v1/capabilities/invoke` 的真机端到端证据**（此前只有 hub 层）。

## 1. 会话标识

- 窗口：session `ses_ea8cae1a0ffeIum7nNwtJrV0yK`（主 agent，非子代理）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-20 14:40 CST（`date` 实取）
- 基线 commit：本窗开工时 HEAD = `61a254bfd`（上一窗交接 + attest）；收工时 HEAD 已被他窗推到 `d32d49aac`
  （他窗提交，非本窗）⇒ **本窗成果以本文件 §3 列出的提交号为准**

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
| 8 | 测试：hub 3 测 + 回滚栈 4 测 + serve 3 测（含坏清单不连累同层） | 同上三文件 |
| 9 | ADR §7 追加「P0 实施记录 II」（含诚实缺口） | `docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md` |

### 3.1 语义变化（会改变既有行为，务必知道）

- **旧**：reload = `unregister_namespace(0)`（摘掉**全部** `plugin::`）→ 再 `register`（不覆盖语义所迫）。
  ⇒ 摘与登之间 `Ok(None)`（**fail-closed 窗口**）；**清单写坏 ⇒ 整层插件趴下**。
- **新**：reload = 逐条 `Spine::replace`（先换）→ 再摘「不在新集合里」的 `plugin::`（后摘）。
  ⇒ 清单没变的 id **全程有执行器**；只有**真被删掉**的能力才消失。
- **代价（诚实记录）**：解析不了的清单文件 ⇒ 该 id 不在新集合里 ⇒ **该条能力会被摘**
  （旧语义下它同样会消失，故非回归）；**同层其他能力不再受牵连**（新测固定）。
  要「坏清单保活」需解析层回传失败文件的 id 线索 —— **未做**。

### 3.2 回滚栈契约

- 每 id 上限 **8 版**（`MAX_VERSIONS_PER_ID`）⇒ 长跑进程内存有界。
- `rollback(id)` 走 `Spine::replace`（事务化）⇒ 换回期间该能力**始终有执行器**。
- 被换下的当前版**压回栈顶** ⇒ **回滚可逆**（再调一次即前滚）。
- 锁中毒 / 换回失败 ⇒ `Err`（fail-closed）；无历史版本 ⇒ `Ok(false)`（如实「无版本可退」，不是错误）。

## 4. 正在改的文件（收工时全部已提交，见 §8.2）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `crates/nt-core-capability-tree/src/nt_hub.rs` | 新增 `ReloadOutcome` + 2 个新 API + 3 个新测 | 是（与 nt_rollback.rs 同批） |
| `crates/nt-core-capability-tree/src/nt_rollback.rs` | 新文件（新模块 + 4 测） | 是 |
| `crates/nt-core-capability-tree/src/lib.rs` | `pub mod nt_rollback;` + 重导出 | 是 |
| `neotrix-core/src/bin/nt_crystal_serve.rs` | reload 事务化 + rollback 端点 + 3 测 | 是 |
| `docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md` | §7 追加实施记录 II | 是 |

## 5. 下一步（按优先级排序）

1. **市场清单热重载**（ADR 实施记录 II 的诚实缺口）：`market.rs` 的运行时清单是 `OnceLock`
   （进程内只解析一次）⇒ 改 `config/market-manifest.json` **仍需重启进程**。
   ⇒ 插件侧已热更、市场侧未热更，**两个平面语义不一致**。
   落点：`crates/nt-core-capability-tree/src/market.rs` + serve `/reload` 接线 + 门。
   ⚠️ 已知难点：`ManifestEntry` 字段是 `&'static str`（运行时外部化靠 `Box::leak`）
   ⇒ 每次热重载会泄漏一份新条目 ⇒ 需要有界策略（限次数或换 `Cow`）。
2. **动作 6：`capability_overrides.json` 真 delta**（ADR P0 动作 6，仍未做）。
   三个前提未同时满足：① 预合并的**基础副本**；② `merge_overlay` 的**删除/tombstone 语义**
   （现只支持**增**节点/边）；③ 干净的实时 overlay（`.neotrix/capability_overrides.json`
   仍被他窗改脏）。⛔ 前置未满足前不要改 `save_registry` 写路径。
3. **DataCell P1/P2 余项**：多 op pipeline、recipe 缓存的真实配额强制、
   完整项类型检查器、生产 cell 迁移（现仅 1 个试点 recipe）。
4. **版本化回滚的第二形态**：目前只回滚**执行器**；ADR §6.3 提到的
   「保留上一版 artifact」与「回归指标越线自动回滚」尚未做。

## 6. 阻塞点

- **无阻塞**（本窗范围内全部完成并验证）。
- 外部约束：主工作树有 ~39 处**他窗未提交改动**；`cargo test -p neotrix --lib`（lib **测试**档）
  当前红在他窗 WIP（`consciousness.rs` / `cocoons.rs` / `nt_awaken_loop.rs` /
  `nt_blast_radius.rs` / `nt_graph_index.rs` / `nt_premise_selector.rs` —— `MemoryType` 去 `Copy`
  的在途重构），**与本窗文件无关**（本窗 5 个文件均不在该列表）。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再跑 `git status --short` / `git diff --stat` 核对；
  本窗文件已提交 ⇒ 若 `git status` 里出现它们，说明**有人改了我的文件**，先查 `git log -S`。
- 禁止事项：⛔ 不要改 `.neotrix/capability_overrides.json` 与 `.neotrix/capability_registry.json`
  （他窗在改）；⛔ 不要动 `market.rs` 的 `ManifestEntry` 字段类型（会牵动 `dispatch.rs` 等全部调用方）。
- 风险提示：本窗**没有**创建 worktree；共享树里另有 4 个 worktree（其中 3 个带未提交改动），
  ⛔ 勿手删目录（走 `nt_worktree_gate.sh prune`）。
- 回滚栈是**进程内**状态 ⇒ 重启即丢（与脊柱一致，非持久化）。

## 8. 收工自查（必填）

### 8.1 worktree 去向

`bash plugins/scripts/ops/nt_worktree_gate.sh check` 输出（exit=0）：

```
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
/private/tmp/nt_fix75 | 767b96b55 | HEAD | 0 | 4667M | 4566M | no
…/opencode/nt_p6_verify | ec8859e7f | HEAD | 4 | 557M | 0M | YES
…/opencode/nt_wt_clippy | 0a58fb054 | HEAD | 27 | 75M | 0M | YES
/Users/neo/Downloads/neotrix/.worktrees/d3verify1020 | 542bc53de | HEAD | 2 | 74M | 0M | no
[worktree-gate] worktree=4 个 | 合计 5373M | target 占 4566M
```

- 本会话**新建**的 worktree：**无**（本窗 0 个新建 ⇒ 无需 prune）。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/nt-core-capability-tree/src/nt_hub.rs` | 事务化热替换 + `ReloadOutcome` + 3 测 | ☐ 已提交（见 §8.6 提交号） |
| `crates/nt-core-capability-tree/src/nt_rollback.rs` | 新模块（回滚栈）+ 4 测 | ☐ 已提交（见 §8.6） |
| `crates/nt-core-capability-tree/src/lib.rs` | 模块挂载 + 重导出 | ☐ 已提交（见 §8.6） |
| `neotrix-core/src/bin/nt_crystal_serve.rs` | reload 事务化 + `/rollback` 端点 + 3 测 | ☐ 已提交（见 §8.6） |
| `docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md` | §7 实施记录 II | ☐ 已提交（见 §8.6） |
| `docs/sessions/2026-10/handoff-hot-reload-rollback-2026-10-20.md` | 本文件 | ☐ 已提交（见 §8.6） |

> 他窗文件（**未**碰、未提交）：`.neotrix/capability_registry.json`、`TODO.yml`、
> `crates/neotrix-neobot/src/nt_store/nt_store_messages.rs`、`desktop-ui/*`、
> `docs/architecture/adrs/ADR-CRYSTAL-RECALL-PLUGGABLE-2026-10-20.md`（他窗新文件）等。

### 8.3 门状态

| 门 | 结果 |
|---|---|
| `cargo test -p nt_core_capability_tree --lib` | ✅ **140 passed / 0 failed**（新增 7 测） |
| `cargo test -p neotrix --bin nt-crystal-serve` | ✅ **7 passed / 0 failed**（新增 3 测） |
| `cargo check -p neotrix --bin nt-crystal-serve` | ✅ 通过 |
| `cargo test -p neotrix --lib` | ❌ **红在他窗 WIP**（`consciousness.rs` 等 6 文件的 `MemoryType` 去 `Copy` 在途重构）；本窗 5 文件不在报错列表 |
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
  文件落盘 `ls -la` 实测；数量项前后计数对照（`133 → 140` 测、`5 → 7` 测）均取自**本轮命令输出**。
- ☐ **时间戳实测**：✅ §1 的 `2026-10-20 14:40 CST` 取自 `date` 命令。
- ☐ **三载体对账**：TODO.yml 未动（本窗无任务条目）⇒ 无「已完成滞留」。
- ☐ **重章**：见 §8.6（`nt_handoff_attest.py stamp` + `verify` rc=0）。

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

- 代码提交：**`bd147f86c`**（`git cat-file -t bd147f86c` ⇒ `commit`；
  `git show --stat bd147f86c` ⇒ 5 个文件：`nt_hub.rs` / `nt_rollback.rs` / `lib.rs` /
  `nt_crystal_serve.rs` / ADR）。
- 归属自查：`git log -S 'ReloadOutcome'` 与 `git log -S 'rollbackable_ids'` 均命中
  `bd147f86c`；`git show --stat` 显示提交内**只有**本窗 5 个文件（无他窗文件夹带）。
- ⚠️ 共享 index 里他窗暂存的 `neotrix-core/tests/nt_trade_pg_e2e.rs`
  **未被本提交带走**（`git diff --cached --name-only` 提交后仍列出它 ⇒ 仍在 index）。
- 盖章：`python3 plugins/scripts/ops/nt_handoff_attest.py stamp <file>` ⇒
  `verify <file>` rc=0（sidecar = `<file>.attest`）。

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
| （待填） | | | | |

---

**提交记录**（本窗）：

```
bd147f86c feat(capability): 热重载事务化（先换后摘）+ 版本化回滚栈 + /v1/capabilities/rollback
  crates/nt-core-capability-tree/src/lib.rs          |   3 +-
  crates/nt-core-capability-tree/src/nt_hub.rs        | 226 +++++++++++
  crates/nt-core-capability-tree/src/nt_rollback.rs   | 242 ++++++++++++
  docs/architecture/adrs/ADR-LIGHT-KERNEL-…-2026-10-20.md |  46 +++
  neotrix-core/src/bin/nt_crystal_serve.rs           | 411 ++++++++++++++++++---
```

> 本交接件自身的提交见 `git log --oneline -- docs/sessions/2026-10/handoff-hot-reload-rollback-2026-10-20.md`。
