# 代码级 TODO：能力真源收敛（registry / Table / spine / planner）

- **对应裁决**：`ADR-CAPABILITY-SOURCE-OF-TRUTH-2026-10-09.md`
- **建立日期**：2026-10-09
- **格式**：每条带 `目标文件:行` / `改动点` / `验收命令`（可复跑）
- **当前进度**（2026-10-09 更新）：
  - **S1 ✅ 完成**（4 子步全落地：`46db8ec9` / `0cdc6933` / `46458552` / `b69afe01`）
  - **S2 ◐ 3/6**（`dd1f7f14`）：上架面 3 处已迁；**派发面 2 处未迁**（缺门面，已补）
  - **S2.5 ✅**（`d70a64bb`）`spine::dispatch` 门面 —— **零生产消费，未接线**
  - S3 / S4 未开工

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
  python3 scripts/ops/nt_unwired_check.py | rg -E 'register_dispatcher|is_registered|^   dispatch$'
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

### S2 剩余：派发面 2 处迁移

| # | 文件:行 | 改为 |
|---|---|---|
| 1 | `crates/neotrix-neobot/src/nt_agent.rs:2081` | `dispatch::dispatch(...)` → `spine::dispatch(...)` |
| 2 | `neotrix-core/src/bin/nt_crystal_serve.rs:562` | 同上 |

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
3. ⛔ **执行面未迁完**（S2 剩余 2 处）—— 先接线等于在**未收敛的执行面**上叠新投影
4. ⛔ `Scaffold` / `DeclaredOnly` 能力**无 schema**（无适配器⇒无从取证，
   `market.rs` 有测试锁死）⇒ planner 接线的**净收益仅限那 3 个可执行能力**

⇒ **建议顺序：S2 剩余 2 处 → S4（删 Table）→ 最后 S3 接线。**
理由：S3 是**行为变更**（模型每轮看到的工具面从 1 个 `capability_invoke`
变成 N 个能力工具），叠在未收敛的执行面上返工成本高。
