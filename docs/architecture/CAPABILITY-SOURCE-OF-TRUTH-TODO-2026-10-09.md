# 代码级 TODO：能力真源收敛（registry / Table / spine / planner）

- **对应裁决**：`ADR-CAPABILITY-SOURCE-OF-TRUTH-2026-10-09.md`
- **建立日期**：2026-10-09
- **格式**：每条带 `目标文件:行` / `改动点` / `验收命令`（可复跑）
- **当前进度**（2026-10-09 更新）：
  - **S1 ✅ 完成**（4 子步全落地：`46db8ec9` / `0cdc6933` / `46458552` / `b69afe01`）
  - **S2 ✅ 6/6 完成**（`dd1f7f14` 上架面 3 处 + `d70a64bb` 门面 + 2026-10-09 派发面 2 处）
  - **S2.5 ✅**（`d70a64bb`）`spine::dispatch` 门面 —— **2026-10-09 起已有 2 处生产消费**
  - S3 / S4 未开工

### 追加：S2 派发面迁移暴露的 P0 洞（2026-10-09 已修）

S2 把**生产派发面**从 `Table` 切到脊柱后，脊柱的性质变了：
**它不再只是「市场口径」，而是唯一执行面**。但 `register_dispatcher`
里那行 `let _ =` 让「脊柱登记失败」完全静默：

```text
脊柱锁投毒时注册能力
  ⇒ 派发表：已就位
  ⇒ 脊    柱：缺项
  ⇒ register_dispatcher 返 Ok   ← 派发表确实写成功了，报 Err 是过度宣称
  ⇒ 但生产 spine::dispatch 只查脊柱 ⇒ 永远 Ok(None)
  ⇒ ⛔ 能力静默饿死，零日志、零计数、无任何探针可读
```

且 `nt_act_trade::tree_dispatch` 的 `failed.push(...)` 收集机制**看不见这件事**
—— 它只接得住 `register_dispatcher` 的 `Err`，而这里永远返 `Ok`。

**修法（刻意不改返回值语义）**：把 `let _ =` 换成显式处理，
失败时计入 `spine_sync_failure_count()` 并把 id 存入
`spine_sync_failure_ids()`（上限 32 的环形缓冲）。

⛔ **不**改成 `?`：`Err` 会让调用方把「脊柱瞬时故障」报成「能力未注册」，
而派发表**实际已就位** ⇒ 那是**过度宣称**，比静默更糟。
本仓一路在治的「报告状态 ≠ 状态为真」，两种做法都犯；
正确解是**如实记录同步失败**，不动登记本身的成功语义。

**依赖纪律**：⛔ **不引 `log`**。本 crate 明令「共享 crate 的运行时依赖保持为零」
（`Cargo.toml` 注释），加 `log` 会破这条纪律；且门/健康面读的是
**机器可读状态**而非日志行 —— 故用 `AtomicU64` + `Mutex<Vec<String>>`。

**⛔ 已知覆盖缺口（不得据此宣称「已验证不会饿死」）**：
真实失败路径只有 `SpineError::Poisoned`。制造投毒需污染**进程级**
`global_spine()`，而 `spine.rs` 12 个 `#[test]` 里**只有 4 处**取
`test_guard()` 串行 ⇒ 投毒会并发打挂另外 8 个测试。
故端到端「投毒 ⇒ 仍返 Ok 且计数 +1」**未被测试覆盖**；
已测的是记录机制本身 + 成功路径零污染。这是有意取舍，不是遗漏。

### S4 / S3 的建议顺序（2026-10-09 裁决）

1. **✅ P1（已完成 2026-10-09）**：`Table` 显式降级为「仅测试的对照组」——
   `dispatch.rs` 的 `type Table` 处加了角色冻结说明，
   并新建真门 `plugins/scripts/check-table-oracle.sh`（已挂 `.github/workflows/nt-audit.yml`）。
2. **✅ P2 / S4（已完成 2026-10-09）**：`Table` **已整个删除**。
3. **S3（未开工）**：planner 接线是行为变更，且净收益仅 3 个可执行能力
   （`Scaffold`/`DeclaredOnly` 无 schema）。

#### S4 做了什么（以及为什么不是「删张表」）

删表暴露了一个**此前不可见的依赖**：`sync_node_into_spine` 是
**生产调用**（`nt_capability_registry::dispatchable_ids` → S1.4 的
license/version 富化），而它**从 Table 取 fn 指针**。
⇒ 直接删表会**整体切断 S1.4 的数据源**。

改法：`sync_node_into_spine` 改从脊柱执行器取
（`sp.get(&id).and_then(|e| e.as_fn_ptr())`），
带状态执行器按原 `sync_spine_into_dispatch` 的同一处置**跳过并报出**。

删表后的语义变化（**均为更诚实，非更宽松**）：

| 项 | 删表前 | 删表后 |
|---|---|---|
| `register_dispatcher` 脊柱写失败 | 静默吞（P0 补了计数） | **返 `Err`**（单存储无「部分成功」） |
| `is_registered` | 问影子表「登记过没」 | 问脊柱「派发面取不取得到」 |
| `clear_for_tests` | 清 Table | 清脊柱 |
| 带状态执行器 | 会被 `sync_spine_into_dispatch` 拒（怕丢状态） | **脊柱原生可派发，不丢状态**（单存储净收益） |

#### 替代证据：先建、后证能红、再删

删 `Table` 会销毁 `门面与dispatch语义等价` 的对照组
（`via_table` 臂）。故**先**建 `production_reachability_tests`（4 条，
直接对生产派发面断言，覆盖面**宽于**原对照组：多 id + `replace` 路径 + 上架面），
并**用变异测试证明它能红**——把脊柱自动登记短路后 3/4 失败，
报「⭐ 登记过 [..] 却取不到 ⇒ 生产派发面漏项（能力将静默饿死）」。
**证据不弱于删除前，才执行删除。**

#### 门的形态已反转为「复活即红」

`check-table-oracle.sh` 由「冻结 Table 角色」反转为
**「Table 不得复活，基线恒 0」**。三种植入均实测 RC=1：
`type Table` / `fn table()` / `registered_count`。
⛔ 基线**不得**上调 —— 上调会让本门重新变成恒绿。

#### ⚠️ 验收现状（**含一处未完成，如实记账**）

| 项 | 结果 |
|---|---|
| `nt_core_capability_tree --lib` | **113 passed** / 0 failed，clippy 净 |
| `check-table-oracle.sh` | PASS 0，且已证明**能红**（3/3 植入） |
| `nt_lock_audit.py` / `check-layer-deps.sh --strict` | 0 处 / PASS 12 known |
| `nt_act_trade::tree_dispatch` 改道 | ✅ 曾实测 **632 passed**（改动后、他窗文件落地前） |
| **全树 `cargo test -p neotrix --lib`** | ⛔ **未能复跑** |

⛔ **全树未复跑的原因（不是本改动的问题）**：另一窗口正在**活跃写入**
`neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_kb/`
（`ingest.rs` / `stages.rs` / `store.rs` 均为 **untracked 新文件**，
mtime 距当时仅数分钟），且处于**签名不匹配的半重构态**
（`derive_supplier_from_filename` 调用实参与定义不符）。
该模块树因此无法编译，**连带**阻断含 `tree_dispatch.rs` 的整树验证。

⇒ **接手第一件事**：待他窗落定后复跑
`cargo test -p neotrix --lib` 与 `cargo test -p neotrix-neobot --lib`，确认 13788 全绿。

#### P1 门的自测记录（**门必须先证明自己能红**）

`check-table-oracle.sh` 首版 **植入真实生产违规后仍返回 PASS**。
逐环节定位后确认是判据写反：`gate=0`（文件内无 `#[cfg(test)]`）时
`ln > 0` 恒真 ⇒ **全部命中被跳过** ⇒ 门结构上不可能失败。
⇒ 这正是本仓 `…open-gate-record-truth.md` L8 的同型，且**只有靠植入夹具实跑才发现**。

修正后三态判别已实测（每态都实跑，非手推）：

| 夹具形态 | 期望 | 实测 |
|---|---|---|
| 生产代码读 `registered_count` | 红 | **RC=1** ✅ |
| 仅注释里提到该符号 | 绿 | RC=0 ✅ |
| 移进 `#[cfg(test)]` | 绿 | RC=0 ✅ |

⚠️ 门自身已记两个洞（如实记账）：①「`#[cfg(test)]` 在前即测试代码」是行序启发式，
文件把测试段写在末尾时该生产命中会被漏报；②基线可被人为上调而不告警
（与 `check-naming.sh` 同款）。⇒ 基线**不得**在本 PR 上调。

### 追加：S2 派发面 2 处迁移完成（2026-10-09 实测）

**先跑下游回归**（原 S2.5 未验证的那一步）：`cargo test -p neotrix-neobot --lib`
⇒ **687 passed / 0 failed**。neobot 下游无回归，S2.5 可安全承接。

| # | 文件:行 | 状态 |
|---|---|---|
| 1 | `crates/neotrix-neobot/src/nt_agent.rs:2090` | ✅ `spine::dispatch` |
| 2 | `neotrix-core/src/bin/nt_crystal_serve.rs:565` | ✅ `spine::dispatch` |

**为何这是口径统一而非换行为**（已读码核实，非照抄原计划）：
`register_dispatcher` 在**同一次调用内**先写派发表（`dispatch.rs:106-107`）、
`drop(t)` 后再自动登记脊柱（`:139-148`）⇒ **不存在「在派发表却不在脊柱」的窗口**
（原计划担心的登记顺序竞态，在这条路径上被 `drop(t)` + 顺序写消除了）。

⚠️ 但**登记表仍非脊柱超集**：`sync_spine_into_dispatch`（`:496`）是**脊柱 ⇒ 派发表**的
反向同步，仅在测试里被调（`:724`/`:749`）⇒ 生产上脊柱可能多出派发表没有的 id。
迁移后这类 id 从 `Ok(None)` 变 `Ok(Some(_))` ⇒ **开始执行**。
⛔ 故迁移等价性的真正前提是：**带状态执行器（`as_fn_ptr() == None`）不会被误执行**，
该门在 `sync_spine_into_dispatch:508-512`（跳过并报出，绝不静默降级）。
⇒ **删 Table 前必须先验这条**，否则 S4 会把「跳过并报出」降级成「执行」。

**验收**（2026-10-09 实测）：
- `cargo test -p neotrix-neobot --lib` → 687 passed / 0 failed
- `cargo test -p neotrix --lib` → 13788 passed / 0 failed
- `cargo check -p neotrix --bin nt-crystal-serve` → Finished（⛔ 注意 bin 名是
  `nt-crystal-serve` 带连字符，`nt_crystal_serve` 会报「no bin target」）
- `cargo test -p nt_core_capability_tree --lib` → 108 passed（含**门面与 dispatch 语义等价**）
- `nt_lock_audit.py neotrix-core/src` → 可疑 0 处
- `check-layer-deps.sh --strict` → `PASS: 0 new violation(s); 12 known/recorded`

> ⛔ **跳序即制造假信号**。S1 未完成前接 S3，会得到「接上了但没变好」的
> `tool_schema`（全是「该能力未声明入参 schema」宽松分支）。

---

## 依赖图

```
S1 契约字段贯通  ──┬──> S2 六处消费者迁 spine ──> S4 删 Table + sync_spine_into_dispatch
                  └──> S3 planner 接线
```

---

## S1 — 契约字段贯通（**其余全部的前置**）

### S1.1 `ManifestEntry` 扩字段

- **文件**：`crates/nt-core-capability-tree/src/market.rs:87`
- **改动**：
  ```rust
  pub struct ManifestEntry {
      pub id, domain, category, description, executability,   // 现有五个
      pub tags: &'static [&'static str],          // 新增
      pub input_schema: Option<Value>,            // 新增（用 serde_json::Value）
      pub output_schema: Option<Value>,           // 新增
  }
  ```
  ⛔ 6 条 `TRADE_MANIFEST`(:123) + 1 条 `GENOFFICE_MANIFEST`(:177) 全部要填
  `tags` 与 `input_schema`，否则新字段仍是 `None`，S1 白做。
- **验收**：
  ```sh
  rg -c 'input_schema' crates/nt-core-capability-tree/src/market.rs   # ≥ 3（定义+2 manifest）
  cargo test -p nt_core_capability_tree --lib market
  ```

### S1.2 `sync_node_into_spine`（新建函数）

- **文件**：新建 `crates/nt-core-capability-tree/src/spine.rs`（置于 `sync_one_into_spine` 附近）
- **改动**：签名与语义
  ```rust
  /// registry 节点 → 脊柱描述符。**契约字段缺失即拒绝登记**（fail-closed），
  /// 与 market::is_listable 同款纪律：缺 license/version 的能力不得进执行面。
  pub fn sync_node_into_spine(
      reg: &CapabilityTreeRegistry,
  ) -> (usize, Vec<String>)   // (成功数, 被拒 id + 原因)
  ```
  从 `node.metadata[market::keys::*]` 取 version/license/description，
  从 `node.provides` 投影 `tags`，从 manifest 取 `input_schema`。
- **验收**：
  ```sh
  cargo test -p nt_core_capability_tree --lib spine   # 新增用例：缺 license ⇒ 被拒
  ```

### S1.3 `register_dispatcher` / `sync_one_into_spine` 透传契约

- **文件**：`crates/nt-core-capability-tree/src/dispatch.rs:105`（`register_dispatcher`）
  与 `:315`（`sync_one_into_spine`）
- **改动**：
  - `register_dispatcher(id, f)` → 增加 `desc: &CapabilityDescriptor` 或
    `(&str license, &str version, &str category)` 三元组参数；
  - 内部调用改为透传，**删除硬编码**：
    ```rust
    // 现状（缺陷）：license/version 恒空 ⇒ spine::dispatchable_ids 会全跳过
    sync_one_into_spine(id, f, "", "经 dispatch::register_dispatcher 登记的执行器")
    ```
- **调用方同步改**（否则编译不过，属预期）：
  - `neotrix-core/src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs:155`
- **验收**：
  ```sh
  cargo test -p nt_core_capability_tree --lib dispatch
  # 关键断言：注册后 spine.descriptors() 中该 id 的 license/version 非空
  ```

### S1.4 播种路径接入

- **文件**：`crates/neotrix-neobot/src/nt_capability_registry.rs:604`（`seed_from_market_manifest`）
- **改动**：播种循环末尾调 `spine::sync_node_into_spine(reg)`，
  把被拒清单接到已有的 `blocked()` 暴露面（**不要静默吞掉**）。
- **验收**：
  ```sh
  cargo test -p neotrix-neobot --lib nt_capability_market
  # 期望：listable 6 项；其中被拒项出现在 blocked() 且带原因
  ```

**S1 完成判据（缺一不可）**
```sh
# spine 描述符的契约字段必须非空
cargo test -p neotrix-neobot --lib capability 2>&1 | grep -i 'spine.*license'
```

---

## S2 — 六处 Table 消费者迁 spine　`blocked_by: S1`

### S2.0 ⛔ 先写差分测试（**这一步不做，后面全是盲改**）

- **文件**：`crates/neotrix-neobot/src/nt_capability_registry.rs`（tests mod）
- **改动**：新增用例，同时算出
  `set(dispatchable_ids())`（旧：`listable ∩ is_registered`）
  与 `set(spine.dispatchable_ids())`（新），断言**两集合相等**。
- **验收**：
  ```sh
  cargo test -p neotrix-neobot --lib 迁移前后同集
  ```
  ⛔ 该测试在 S1 完成前**必然失败**（license/version 空 ⇒ 新集合为空）——
  这正是它的价值：把 §2.3 的风险变成可执行的失败。

### S2.1 逐处替换（6 处）

| # | 文件:行 | 现状 | 改为 |
|---|---|---|---|
| 1 | `nt_capability_registry.rs:298` | `dispatch::is_registered(&id)` | `spine.executability(&id)` |
| 2 | `nt_capability_registry.rs:312` | `!dispatch::is_registered(&id)` | `!spine.executability(&id).is_dispatchable()` |
| 3 | `nt_agent.rs:2081` | `dispatch::dispatch(...)` | `spine.dispatch(...)` |
| 4 | `nt_crystal_serve.rs:562` | `dispatch::dispatch(...)` | `spine.dispatch(...)` |
| 5 | `nt_crystal_serve.rs:799` | `is_registered(id)` | `spine.executability(id)` |
| 6 | `tree_dispatch.rs:155` | `register_dispatcher(id, f)` | 改用 S1.3 的新签名 |

- **验收**：
  ```sh
  cargo test -p neotrix-neobot --lib
  cargo test -p nt_core_capability_tree --lib
  ```

---

## S3 — planner 接线　`blocked_by: S1`

- **文件**：`crates/neotrix-neobot/src/nt_http_engine.rs`（`tool_schemas` 附近）
- **改动**：调用 `planner::project_tools(&*global_spine()?, query, min_score, limit)`
  产出 tool schema，与现有硬编码 schema **合并**（不是替换 —— `bash` /
  `set_turn_status` / 3 个文件工具是 CLI 即协议的一部分，与能力市场无关）。
- **⚠️ 判据**：`project_tools` 已读 spine（`planner.rs:238`）⇒ **无需改容器**，
  本步只做「接线」。
- **验收**：
  ```sh
  # 接线后，能力工具的 parameters 必须来自真实 input_schema，
  # 而非宽松分支的 {type:object, additionalProperties:true}
  cargo test -p neotrix-neobot --lib 工具schema用真实入参
  ```

---

## S4 — 清理　`blocked_by: S2`

- **删除**：`dispatch::sync_spine_into_dispatch`（`dispatch.rs:333`）
  —— 收敛后 spine 是超集，反向同步无意义。
- **删除**：`dispatch::Table` 及其 `register_dispatcher` / `is_registered` /
  `dispatch`（S2 完成后零调用）。
- **前置检查**（防止删掉活代码 —— AGENTS.md 记过 3 次同类事故）：
  ```sh
  python3 plugins/scripts/ops/nt_unwired_check.py | rg -E 'register_dispatcher|is_registered|^   dispatch$'
  # 必须零命中才可删
  ```
- **验收**：`cargo test -p neotrix-neobot --lib && cargo test -p nt_core_capability_tree --lib`

---

## 不在本次范围（ADR §4 已记）

- `CapabilityTreeRegistry` 的去留 —— 与 spine 是**上下游**关系，默认保留
- `domain` 丢失 —— `score_descriptor` 权重链不含 domain，若需按域裁剪工具面
  需先扩 descriptor

---

## ⛔ 两个未处理的相邻风险（与本 TODO 无关，但会污染其验收）

1. **`core.hooksPath` 被指向临时探测目录** `/var/folders/.../nt-delprobe.*/hooks`
   ⇒ pre-commit 门当前可能未运行 ⇒ S1–S4 的提交可能绕过门。
   **动本 TODO 前先复位该配置。**
2. **`nt_surface.rs` 曾一度编译不过**（他窗在制品，行号在两次 check 间漂移）
   ⇒ 开工前先确认 `cargo check -p neotrix-neobot --all-targets` 为 0 error。


---

## 追加：S2 收尾与 S3 入口（2026-10-09 实测后）

### S2.5 ✅ `spine::dispatch` 门面（`d70a64bb`，**零生产消费**）

`Spine` 此前只有查询面、没有派发面 ⇒ 上架面能迁、**执行面迁不过去**，Table 无法退休。
已补门面并锁 3 条等价性测试（`Ok(None)` 语义 / 与 `dispatch::dispatch` 同结果 /
`Result<Option<_>>` 契约）。

⛔ **该 commit 未验证 neobot 下游回归**（跑测试时被并发 cargo 锁阻塞而中断）。
⇒ **接手第一件事：跑 `cargo test -p neotrix-neobot --lib` 确认**。

### ✅ S2 剩余：派发面 2 处迁移 —— **已于 2026-10-09 完成**（详见文首追加节）

| # | 文件:行 | 状态 |
|---|---|---|
| 1 | `crates/neotrix-neobot/src/nt_agent.rs:2090` | ✅ 已改 `spine::dispatch`（行号因加注释下移） |
| 2 | `neotrix-core/src/bin/nt_crystal_serve.rs:565` | ✅ 已改 `spine::dispatch` |

⚠️ **口径差异要注意**（S2.0 差分测试实测：两套口径当前**完全同集**，2/2）：
- `dispatch::dispatch` 查 **Table**；
- `spine::dispatch` 只查**脊柱**。
⇒ 若某 id 在 Table 却不在脊柱（登记顺序竞态），迁移后会从「能找到实现」
变成 `Ok(None)` ⇒ 调用方 **fail-closed 报错**（不是静默成功）。
迁移前须确认这条路径的调用方**已按 `None` 处理**（`execute_capability_invoke`
已是 fail-closed，两处调用点都检查了 `None`）。

### S2.1 已迁的 3 处（回顾）

`nt_capability_registry.rs` 的 `dispatchable_ids()` 与
`listed_but_not_dispatchable()`、以及 `nt_crystal_serve.rs:799`。
落地的**不是行为变更而是口径统一** —— `is_registered` 不问健康，
`executability` 按「未登记 / health 异常 / 清单 Scaffold」降级。

### ⛔ 已纠正的两处计划断言（读实现后发现原判断有误）

1. **ADR §2.3 的风险描述是错的**：称「license/version 空 ⇒
   `spine::dispatchable_ids()` 全跳过 ⇒ 能力市场消失」。实测
   `executability()` 的派生条件**根本不含 license/version**（那个门在
   `sync_spine_into_dispatch` 里）。⇒ **S1 的真实价值是让 planner 拿到
   `input_schema`/`tags`**，不是「救回市场」。
2. **本文 S2.0 曾称「差分测试在 S1 完成前必然失败」—— 不必然**，实测同集。
   ⇒ 该测试的定位是**迁移期回归锁**，已在代码注释中改写。

### S3 接线的前置条件（务必先满足）

1. ✅ 契约字段已通（S1）
2. ✅ 上架面口径已统一（S2 3/6）
3. ✅ **执行面已迁完（S2 6/6，2026-10-09）** —— 原「先接线等于在未收敛执行面上叠投影」的阻塞**已解除**
4. ⛔ `Scaffold` / `DeclaredOnly` 能力**无 schema**（无适配器⇒无从取证，
   `market.rs` 有测试锁死）⇒ planner 接线的**净收益仅限那 3 个可执行能力**

⇒ **建议顺序：S4（删 Table）→ 最后 S3 接线。**
理由：S3 是**行为变更**（模型每轮看到的工具面从 1 个 `capability_invoke`
变成 N 个能力工具）。

⚠️ **S4 前置（2026-10-09 新发现，必须先验）**：删掉 `Table` 会同时删掉
`spine::dispatch_facade_tests::门面与dispatch语义等价` 的**对照组**
（`spine.rs:461` 的 `via_table`）⇒ **迁移的证据会随被测对象一起消失**。
且当前 `sync_spine_into_dispatch` 已在做脊柱 ⇒ 派发表的**反向**灌入，
删表前须确认「带状态执行器不会被误执行」这道门（`dispatch.rs:508-512`）。
