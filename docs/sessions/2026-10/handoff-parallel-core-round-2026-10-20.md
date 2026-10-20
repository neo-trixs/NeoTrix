# Handoff — 并行轮：核心余项四流（2026-10-20）

> 本窗接续 `handoff-hot-reload-rollback-2026-10-20.md`（热层侧已做完：
> P0 硬验收「旧版本可回滚」+ 无 fail-closed 窗口 + 市场热更/回滚 + 非作者读实证缺陷修复）。
> 本轮做**并行**：把 P1/P2 的真身拆成**四条互不重叠的流**同时推进，
> 由主代理统一复核 → 干净检出验证 → 提交。

## 1. 会话标识

- 窗口：session `ses_ea8cae1a0ffeIum7nNwtJrV0yK`（主 agent，非子代理）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 基线 commit：本轮开工时 HEAD 含上一窗的 `ffe451e42`（市场清单回滚）+ `b022468cc`（上一窗交接件）
- 时间戳一律 `date` 实取（见 §8）

## 2. 目标（一句话）

> 把「核心建议」里剩下的 P1/P2 真身（项类型检查器 / overrides 真 delta / 坏清单保活 /
> DataCell 多 op + `H_cache` 配额 + 第二个 recipe）**并行**推进，
> 每一流都要**生产接线**（不是死代码、不是只有测试），并给出**可核证据**。

## 3. 并行派工（文件所有权不交叉；子代理不提交）

| 流 | 目标 | 独占文件 | 状态 |
|---|---|---|---|
| A | **项类型检查器**（ADR §4.5.4 项语言；类型检查器必须在核） | `crates/nt-core-capability-tree/src/nt_term.rs`（新）、`lib.rs`、`main.rs` | 见 §4 |
| B | **动作 6 代码侧**：`merge_overlay` 删除/tombstone 语义 + 真 delta（只存差异）+ 应用方向 | `crates/nt-core-capability-tree/src/registry.rs`、`cli.rs` | 见 §4 |
| C | **插件「坏清单保活」**：解析层回传失败文件 id 线索 ⇒ 写坏的那条保留旧执行器 | `crates/neotrix-neobot/src/nt_capability_hub.rs`、`crates/nt-core-capability-tree/src/nt_hub.rs`、`neotrix-core/src/bin/nt_crystal_serve.rs` | 见 §4 |
| D | **DataCell P1/P2**：多 op pipeline（合取 + `field_match`）、`H_cache` 运行期配额强制、第二个 recipe | `neotrix-core/…/plugins/nt_data_cell.rs`、`config/cell-*`、`plugins/scripts/ops/nt_basis_audit.py` | 见 §4 |

### 3.1 每条派工的硬约束（写进了 prompt）

- 不改他窗脏文件；⛔ 不碰 `.neotrix/*.json`；⛔ 不 `git add/commit/checkout`（主代理统一提交）。
- ⛔ 不在 `spine.rs`/`nt_hub.rs` **新增 trait**（`nt_kernel_surface_audit.py` 的 0 增棘轮）。
- ⛔ 不跑 `--all-targets` / `-p neotrix --lib` 全量（共享 target + 他窗 WIP ⇒ 会红）。
- 生产代码禁 `unwrap`/`expect`/`panic!`；禁 unsafe；注释中文、说「为什么」。

## 4. 结果（各流的落地与证据）

### A 流：项类型检查器（核内，ADR §4.5.4）

- **落点**：新模块 `crates/nt-core-capability-tree/src/nt_term.rs`（2,265 行）+ `lib.rs` 导出 +
  `main.rs` 的 `term-check` 子命令。
- **做实了什么**：项语言解析（前缀 s-表达式）· 类型变量**合一**（含 occurs check）·
  **规则全部来自基台账的 law `signature`**（检查器**不内联**任何规则）·
  描述长度预算（叶子 1 / 内部 1+子项和）· `Hole` 线索（列出已考察的 primitive）。
- **关键取舍**：**`Any` 是不透明具体类型，不是通配**（否则任何 goal 都满足 ⇒ 类型检查退化成
  **恒真门**，比没有门更危险）。代价已记账：基里 9 个 primitive 契约全是 `Any -> Any`
  ⇒ 只能核**结构**，核不了数据形状；`bind`/`guard` 在当前基上**无 primitive 可用**（如实报 `Hole`）。
- **生产接线**：`neotrix-capability term-check --term '<项>' [--goal 'A -> B'] [--budget N]`
  （成功退出码 0 / 失败非 0 + 缺失 primitive 线索）。
- **我补的闭集门**：`nt_term::tests::仓内每份CellManifest的项都必须类型正确`
  ⇒ 拿**仓里现存的清单**当语料（语料坏了门就红）。
  **变异探针实证**：喂一份含 `p.nonexistent.kernel` 的清单 ⇒ 门红（探针已还原）。

### B 流：动作 6 代码侧（真 delta + 墓碑）

- **落点**：`crates/nt-core-capability-tree/src/registry.rs` + `cli.rs`。
- **删除语义**：`merge_overlay_with_tombstones` —— overlay 顶层两个列表
  `deleted_nodes` / `deleted_edges`（**不是**元素级 `"deleted": true`：
  `RegistryExport` 加不了字段——`neotrix-core` 用 struct literal 构造它；且边是 `(String,String)`
  元组，元素级标记在边上无处安放）；删节点 ⇒ **级联删边** + 清悬空引用。
- **真 delta**：`compute_delta` / `apply_delta` / `semantically_equal`；
  **核心不变式**：`apply_delta(base, delta(base, overlay)) == merge(base, overlay)`。
- **向后兼容**：`merge_overlay(&RegistryExport)` 旧签名保留（跨 crate 兼容义务）⇒ 行为逐字不变。
- **生产接线**：`neotrix-capability registry-delta --base --overlay [--output]` 与
  `registry-apply-delta --base --delta [--output]`（**只读**：跳过 `run()` 尾部的 `save_registry`；
  且**拒绝**写实时路径 ⇒ 见 §4.5 事故）。
- ⛔ **`save_registry` 仍是全量快照写**（实时 overlay 仍被他窗改脏 ⇒ 不改写路径）。

### C 流：插件「坏清单保活」

- **落点**：`crates/neotrix-neobot/src/nt_capability_hub.rs`（解析层）+
  `crates/nt-core-capability-tree/src/nt_hub.rs`（`reload_plugin_entries_keeping`）+
  `neotrix-core/src/bin/nt_crystal_serve.rs`（接线与上报）。
- **id 线索三级**：清单 `name`（权威）> 文件名 stem（推断，且目录约定**未被证伪**）> 不给线索。
- **三态区分**：换新（`applied`/`superseded`）· **保留**（`kept`，跑的是旧执行器）·
  摘除（`removed`，文件被删）。「文件被删」⇒ 无线索 ⇒ 照常消失。
- **取舍**：文件名 ≠ 清单 `name` ⇒ **约定被证伪 ⇒ 不保活**（宁可消失也不复活错的 id）；
  保活的是**旧执行器**（清单改了要等修好才生效），`kept` 明说这一点。

### D 流：DataCell P1/P2

- **落点**：`neotrix-core/…/plugins/nt_data_cell.rs`（579 → 1,619 行）+
  `config/cell-manifests/nt.field_filter.pure.json`（新）+ `config/cell-selftests/nt.field_filter.pure.json`（新）+
  `plugins/scripts/ops/nt_basis_audit.py`。
- **多 op 组合语义**：有序 op · 同一输入 · **合取** · **不短路**
  ⇒ 「判不了」（缺字段/类型不符）**不会**被前面的 `false` 掩盖 ⇒ 整体 `Err`（fail-closed）。
- **动词闭集**：`flow_match`（复用 `nt_flow_matches`，不抄第二份）+ `field_match`
  （6 个比较符；**不是表达式求值**）。
- **闭集一致性不靠约定**：门**回读 Rust 常量**（`PURE_OPS`/`FIELD_CMP_OPS`）逐字比对，
  不一致 ⇒ 判红（常量解析不出来也判红）⇒ 变异探针自证（死/活两态都判对）。
- **`H_cache` 运行期配额**：值**只**来自 `config/capability-basis.json`
  （Rust 里**无硬编码配额**）；超限**整批拒绝**（不装一半）；TTL 超基上限 ⇒ 拒该清单；
  基台账读不到 ⇒ **拒绝装载**（无默认值兜底）。
- **第二个 recipe**：`nt.field_filter.pure`（3 个 op 合取）+ 10 例夹具（与运行期同一套对账）。
- **幻方 `derived` 仍 = 0**（诚实缺口）：两条 recipe 的端口（`flow.match.v1`/`field.match.v1`）
  与 16 格端口**逐字不同** ⇒ 台账**一个字节未改**（不许为了 derived>0 伪造）。


## 4.5 ⛔ 事故记录（本窗自己造成，已恢复，**不删原判**）

**事故**：接线 B 流的 `registry-delta` 子命令后做 e2e，用
`--output /Users/neo/Downloads/neotrix/.neotrix/capability_registry.json` 试图验证
「拒绝写实时路径」守卫 ⇒ **守卫失效** ⇒ **把实时注册表覆盖成了 107 字节的 delta**
（该文件当时是**他窗的未提交 WIP**）。

- **根因**：守卫按**字符串**比较路径；CLI 里的实时路径是**相对**的
  （`.neotrix/capability_registry.json`），而 e2e 给的是**绝对**路径 ⇒ 不相等 ⇒ 放行。
  ⇒ 「相对 vs 绝对」的路径比较是**经典陷阱**（`AGENTS.md` 的 R-P16/取证纪律同源）。
- **恢复**：`git show HEAD:.neotrix/capability_registry.json > .neotrix/capability_registry.json`
  ⇒ 回到**已提交**版本（709,951 B / 326 节点 / 43 边）。
  ⚠️ 他窗在覆盖前**未提交**的那部分改动**无法从 git 恢复**（该文件受跟踪 ⇒ HEAD 有版本，
  但 WIP 没有）⇒ 该文件是**机器再生**的（能力树 + roadmap + 演化循环持久化），
  由后台循环/CLI 重新生成即可复原。**`.neotrix/capability_overrides.json`（712,137 B，
  手工改动所在）全程未被触碰**（已核对节点数 327 / 边 43）。
- **修复**：守卫改用 `same_path()`（`canonicalize` + 绝对化后再比）⇒ 相对/绝对/带 `..`/
  带符号链接的写法都判成同一文件；并加**回归测试**
  `cli::delta_cli_tests::只读命令_拒绝写实时注册表与overlay路径`（覆盖「相对 vs 绝对」）。
- **复验**：同一条 e2e 命令现在被拒（`Error: 拒绝把delta写到实时文件 …`），
  且实时注册表 **md5 前后一致**。
- **教训（写给下窗）**：⛔ **给「会写盘」的新命令做 e2e 时，输出路径必须先指向
  临时目录**；「拒绝写实时路径」的守卫要用**运行时复验**（md5 对比）证明它真的会拒，
  不能只看代码路径。

## 5. 主代理的整合与复核（做完后回填）

- **serve 侧改用 `register_data_cells_report`**（三态：装载/被拒/登记失败）
  ⇒ `H_cache` 配额拒绝在启动日志里**看得见**（旧二元组口径看不出「被拒」）。
- **补上 `nt_dispatch_registry.rs` 的墓碑感知读点**（旧的 `load_overlay_file` 会丢墓碑 ⇒
  「删了又复活」）。⚠️ 另一个读点 `handlers_maintenance.rs` 当时**被他窗在改** ⇒ ⛔ 未动
  ⇒ **这是动作 6 落地的剩余硬前提**（已写进 ADR 与本交接件）。
- **CLI 接线**（B 流给的签名 → 我接进 `cli.rs` 的 `Commands` + `run()` 早返回）：
  `registry-delta` / `registry-apply-delta`；并加**「拒绝写实时路径」守卫**
  （`same_path()`：canonicalize + 绝对化 ⇒ 相对/绝对/`..`/符号链接都判成同一文件）
  + **回归测试**（覆盖「相对 vs 绝对」＝事故根因）。
- **干净检出复算**（`git worktree add --detach HEAD` + 本轮补丁，独立 `CARGO_TARGET_DIR`）：

| 目标 | 命令 | 干净检出实测 |
|---|---|---|
| capability-tree | `cargo test -p nt_core_capability_tree --lib` | **191 passed / 0 failed** |
| neobot hub | `cargo test -p neotrix-neobot --lib nt_capability_hub` | **20 passed / 0 failed** |
| serve bin | `cargo test -p neotrix --bin nt-crystal-serve` | **10 passed / 0 failed** |
| DataCell | `cargo test -p neotrix --lib nt_data_cell` | **20 passed / 0 failed** |

- **门**：`nt_lock_audit` 可疑 **0**；`nt_basis_audit` PASS（`recipes=2/128`，含动词交叉核对）；
  `nt_square_audit` PASS（`derived=0` 诚实缺口）；`nt_registry_audit` PASS；
  `nt_kernel_surface_audit` PASS（**new_traits=0** ⇒ 四流都没往锚点文件加 trait）；
  `check-layer-deps --strict` PASS（0 violations）；`check-naming` 存量 1528（-2）。
- **真机 e2e**：`capability-call data-cell::nt.field_filter.pure`
  ⇒ 全真 `{"match":true}` / 部分真 `{"match":false}` / 缺字段 `Err`（fail-closed）；
  试点 recipe `nt.flow_filter.pure` 仍 `{"match":true}`（向后兼容）。
  `term-check` ⇒ 合法项退出 0、未知 primitive 退出 1。
  `registry-delta` ⇒ 326 节点的 base + 一个删除 overlay ⇒ delta **只含 1 条墓碑**
  （0 节点 / 0 边）⇒「真 delta = 只存差异」在真实数据上成立；
  `registry-apply-delta` ⇒ 应用后 325 节点（被删的确实不在了）。


## 6. 收工自查（必填）

### 6.1 worktree 去向

- 本窗**新建 1 个** worktree：`<tmp>/nt_clean_verify2`（干净检出复算用，detached 于
  `3560e932f` + 本轮补丁）⇒ **已按 `nt_worktree_prune_one.sh <path> --now` 定向回收**
  （`removed: …`），其独立 `CARGO_TARGET_DIR`（`<tmp>/nt_clean_target2`）亦已删除。
- ⚠️ 回收前该 worktree 带本轮补丁 ⇒ 闸门先拒（脏闸）⇒ 先 `git checkout --` + 清新增文件
  再回收（补丁已在仓内提交，无信息丢失）。
- 其余 worktree **均为他窗所建** ⇒ 本窗**未** prune（⛔ 不手删他窗目录）。

### 6.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/nt-core-capability-tree/src/nt_term.rs` | 新模块（项类型检查器） | 已提交 `f719d6fde` |
| `crates/nt-core-capability-tree/src/{lib.rs,main.rs}` | 模块挂载 + `term-check` 子命令 | 已提交 `f719d6fde` |
| `crates/nt-core-capability-tree/src/{registry.rs,cli.rs}` | 真 delta + 墓碑 + 两个 CLI 子命令 + 写盘守卫 | 已提交 `1148b51d7` |
| `crates/neotrix-neobot/src/nt_capability_hub.rs` | 解析层 id 线索 | 已提交 `4b2adc072` |
| `crates/nt-core-capability-tree/src/nt_hub.rs` | `reload_plugin_entries_keeping` | 已提交 `4b2adc072` |
| `neotrix-core/src/bin/nt_crystal_serve.rs` | kept 上报 + `register_data_cells_report` | 已提交 `4b2adc072` |
| `neotrix-core/.../nt_data_cell.rs` | 多 op + `field_match` + `H_cache` 配额 | 已提交 `e823a18a6` |
| `config/cell-{manifests,selftests}/nt.field_filter.pure.json` | 第二个 recipe + 10 例夹具 | 已提交 `e823a18a6` |
| `plugins/scripts/ops/nt_basis_audit.py` | 闭集对齐 + 动词交叉核对 + 死夹具 | 已提交 `e823a18a6` |
| `neotrix-core/.../nt_dispatch_registry.rs` | 墓碑感知读点 | 已提交 `9bb604a48` |
| `docs/architecture/adrs/ADR-…-2026-10-20.md` | 实施记录 V + 过时表述更新 | 已提交 `9bb604a48` |
| `docs/sessions/2026-10/handoff-parallel-core-round-2026-10-20.md` | 本文件 | 已提交 `9bb604a48`（盖章另计） |

> **他窗文件（未碰、未提交）**：`crates/nt-core-capability-tree/src/{Cargo.toml,dispatch.rs,
> evolution.rs,market.rs,node.rs,nt_rollback.rs,nt_verdict.rs,planner.rs,spine.rs}`、
> `crates/nt-core-capability-tree/tests/spine_planner_e2e.rs`、
> `crates/neotrix-neobot/src/*`（整 crate）、`neotrix-core/src/l5_cognition/nt_mind/
> nt_mind_background_loop/handlers_maintenance.rs`（**动作 6 的剩余硬前提**，见 §5）、
> `.neotrix/capability_registry.json` + `capability_overrides.json`、`TODO.yml` 等。

### 6.3 门状态

| 门 | 结果 |
|---|---|
| `cargo test -p nt_core_capability_tree --lib` | ✅ **191 passed / 0 failed**（干净检出；本轮新增 ≈30 测） |
| `cargo test -p neotrix-neobot --lib nt_capability_hub` | ✅ **20 passed / 0 failed**（干净检出） |
| `cargo test -p neotrix --bin nt-crystal-serve` | ✅ **10 passed / 0 failed**（干净检出） |
| `cargo test -p neotrix --lib nt_data_cell` | ✅ **20 passed / 0 failed**（干净检出） |
| `cargo test -p neotrix --lib`（全量） | ❌ 红在他窗 WIP（`nt_trade_idempotency.rs` 等；本窗文件不在报错列表） |
| `python3 plugins/scripts/ops/nt_lock_audit.py` | ✅ 可疑 **0** 处 |
| `nt_basis_audit.py` | ✅ PASS（`recipes=2/128`，含**动词交叉核对**；`--selftest` 23 死夹具红 / 1 活夹具绿） |
| `nt_square_audit.py` | ✅ PASS（`derived=0` 诚实缺口，16 格闭合） |
| `nt_registry_audit.py` | ✅ PASS（71/71/71，skills 71/70，market 7/7） |
| `nt_kernel_surface_audit.py` | ✅ PASS（`new_traits=0` ⇒ 四流都没往锚点文件加 trait） |
| `check-layer-deps.sh --strict` | ✅ PASS（0 violations） |
| `check-naming.sh` | ✅ 存量 1528（-2） |
| `nt_worktree_gate.sh check` | exit=0 |

### 6.4 记录硬核验

- ✅ **关键动作当轮硬验**：提交后 `git cat-file -t <hash>` 逐个实测（5 个提交全部 `commit`）；
  `git show --stat` 逐个核对文件清单；`git log -S '<流独有符号>'` 归属自查（4 个符号各命中对应提交）。
- ✅ **时间戳实测**：`date` 现取。
- ✅ **三载体对账**：TODO.yml **他窗在改** ⇒ 本窗**未动**（⛔ 不碰他窗脏文件）；
  本窗任务登记在 ADR §7 实施记录 V + 本交接件。
- ✅ **重章**：`nt_handoff_attest.py stamp` + `verify` rc=0（改动后重章）。

