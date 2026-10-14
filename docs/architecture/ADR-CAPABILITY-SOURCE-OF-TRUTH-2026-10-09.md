# ADR：能力真源收敛 —— registry / Table / spine / planner 四者的裁决

- **状态**：Proposed（待评审）
- **日期**：2026-10-09
- **背景**：吸收 openui / showcard 时发现 planner 与 spine 零生产消费者，触发对能力表示法全链路的定位。

> 本 ADR 只做**裁决与排序**，不含实现。取证命令与数字均可复跑。

---

## 1. 取证：四个容器的真实状态

### 1.1 规模（生产，非测试）

| 容器 | 生产规模 | 数据来源 |
|---|---|---|
| `CapabilityTreeRegistry` | **6 个节点** | `market::TRADE_MANIFEST`(6) + `GENOFFICE_MANIFEST`(1，重复项) 经 `seed_from_market_manifest` 播种 |
| `dispatch::Table` | **3 个执行器** | `tree_dispatch.rs:146` `register_tree_dispatchers()`：全链 / 报价谈判 / genoffice |
| `Spine` | **3 项**（Table 的子集） | `register_dispatcher` 内部自动调 `sync_one_into_spine` |
| `planner::project_tools` | **0 生产消费** | 仅 `tests/spine_planner_e2e.rs` |

⇒ 6 个可上架节点中 3 个本进程可调 —— 这正是 `listed_but_not_dispatchable()` 存在的意义，
且与 spine 文档头自述的病灶（「已上架但调不动成为常态」）完全吻合。

### 1.2 消费者（外部，排除本 crate）

**`dispatch::Table` —— 6 处真实生产**（下表逐行列出；⚠️ 直接 grep 会得 8，
多出的是 `nt_capability_registry.rs:284` 的**文档注释**与
`nt_http_engine.rs:1131` 的**测试模块内**调用 —— 两者须人工甄别）

| 位置 | 调用 | 作用 |
|---|---|---|
| `nt_capability_registry.rs:298` | `is_registered` | **上架可见性的求交集项** |
| `nt_capability_registry.rs:312` | `is_registered` | `listed_but_not_dispatchable` |
| `nt_agent.rs:2081` | `dispatch()` | **能力市场调用的活路径** |
| `nt_crystal_serve.rs:562,799` | `dispatch()` / `is_registered` | 服务端执行面 |
| `tree_dispatch.rs:155` | `register_dispatcher` | 唯一种植点 |

**`Spine` —— 0 处外部消费**（25 个公开方法，含 `unregister` / `replace` /
`executability` / `health` / `inflight_count`，全部只在本 crate 内被 planner
与 `sync_spine_into_dispatch` 读，而 planner 未接线）

**`planner` —— 0 处生产消费**

### 1.3 关键约束：清单层没有 schema 字段

```rust
pub struct ManifestEntry {
    pub id, domain, category, description, executability   // 就这五个
}
```

- `input_schema` / `output_schema` / `tags` **在清单层不存在**
- `version` / `license` 是 `seed_from_market_manifest` 播种时**注入**的（后者取
  `TRADE_LICENSE` / `GENOFFICE_LICENSE` 常量）
- ⇒ `CapabilityNode.metadata` → `CapabilityDescriptor` 的投影**可行但会缺契约字段**
- ⇒ `planner::tool_schema` 拿到的永远是 `None` → 走「该能力未声明入参 schema」宽松分支

### 1.4 两个容器的字段集是**互补**而非重复

| | `CapabilityNode`(registry) | `CapabilityDescriptor`(spine) |
|---|---|---|
| 有 | domain / layer / constellation / rune_sockets / dependents / **evolution_log** / runeword_config / deprecated | **version / license / input_schema / output_schema / tags** |
| 无 | version / license / **input_schema** / tags（只在 metadata 里） | domain / layer / evolution_log |

且 `nt_capability_market.rs:143-145` 已经在从 `node.metadata` 里读
`version` / `license` / `description` ⇒ **字段集本就一体，市场只是暂时从 map 里刨。**

---

## 2. 裁决

### 2.1 planner 读 spine —— **裁决确认（它本就如此），但接线前提未满足**

⚠️ **纠正本文档初稿的一处误判**：初稿写「planner 读错了容器，应改读 spine」。
实测签名是 `rank(spine: &Spine, …)` / `project_tools(spine: &Spine, …)` /
`compose_chain(spine: &Spine, …)` ⇒ **planner 一直读 spine，容器选择从来是对的**。

真正的缺口是另两条，且都必须先于接线解决：
① spine 生产内容**无契约字段**（§1.3）；② `project_tools` **无人调用**（§1.2）。
⇒ 「planner 读 spine」这条裁决的实质是**确认现状正确**，而非指示改道。

1. planner 的产物是 tool **schema**，schema 天然属执行面；
2. 「本进程调得动」只有 spine 能答；读 registry 会把 3 个调不动的工具摆给模型，
   正是 spine 文档头点名要治的病；
3. registry 里**没有** `input_schema` 字段（强类型），读它只能解包弱类型 `metadata`；
4. 带状态执行器（插件的 config / 连接句柄）只有 `Arc<dyn CapabilityExecutor>` 能承载。

### 2.2 Table 与 spine 收敛 —— **方向：Table → spine**

**理由**

1. `DispatchFn` 是**无捕获 fn 指针**，物理上带不了插件必需的 config / 连接句柄 ——
   这是热插拔的**第一道硬墙**（spine 文档头原话）；
2. `SpineExecutor` 已实现两者的适配，存量 3 个执行器**无需改写**即可入脊柱；
3. 6 处消费者迁移点明确、范围可控；
4. spine 的 `executability` 派生可**取代** `is_registered` 这类手工求交集。

**但 Table 不是立即可删** —— 迁移前必须先解决 §2.3 的 fail-closed 对齐，
否则「可上架但调不动」会**静默失守**。

### 2.3 ⛔ 迁移的头号风险：fail-closed 语义

现在：`dispatchable_ids = listable(reg) ∩ is_registered(Table)`
迁移后必须等价于 `spine.dispatchable_ids()`，而后者要求 **`license` 与
`version` 均非空**。

现实是 `register_dispatcher` 这样调：

```rust
sync_one_into_spine(id, f, "", "经 dispatch::register_dispatcher 登记的执行器")
//                                ↑ category 空     ↑ license/version 根本不传
```

⇒ 若直接迁移，**3 个执行器会全部因缺 license/version 被跳过**，
`dispatchable_ids()` 返回空 ⇒ 能力市场整体消失。

**这条必须写进门**：迁移前先补契约字段，否则等于删掉能力市场。

### 2.4 `sync_spine_into_dispatch` 判定 —— **设计使然，非缺口**

该函数全仓零生产调用。本轮一度误判为「第 4 个缺口」，读函数体后**推翻**：

```rust
if d.license.trim().is_empty() || d.version.trim().is_empty() { skipped; continue; }
```

而 spine 唯一来源 `sync_one_into_spine` 从不传这两个字段 ⇒ 即使调用也会全跳过。
且正向 `register_dispatcher` 已先写 Table，脊柱是 Table 子集 ⇒ 反向同步本就是空操作。

⇒ 保留无害，但**在 §2.2 收敛完成后应删除**（届时 spine 是超集，反向同步无意义）。

### 2.5 顺带纠正：spine 不是「待接线的未来」，是「已建成未接线的第 14 套」

spine 文档头（2026-10-08）自述要解决「仓里有 **13 套**并行能力表示法」，
但它自己成了第 14 套，且外部零消费。

⇒ **若 §2.2 的收敛不做，spine 应按死架构处置**（与 planner 一起），
否则仓库将长期背负一个「自称唯一真源却没人读」的结构。

---

## 3. 执行顺序（四步，不可跳序）

| # | 步骤 | 完成判据 | 跳过它的后果 |
|---|---|---|---|
| 1 | `ManifestEntry` 扩字段（`input_schema` 等 6 条）；新增 `sync_node_into_spine`；`register_dispatcher` 改为接收并透传契约 | `spine.descriptors()` 的 license/version/tags/input_schema **非空** | planner 拿到空 schema，退化为宽松分支 |
| 2 | 6 处 Table 消费者迁到 spine；`is_registered` → `executability` | `dispatchable_ids()` 迁移前后**同集**（差分测试锁） | 能力市场静默消失（§2.3） |
| 3 | planner 接线（`project_tools` 读 spine） | `tool_schema` 产出真实 `parameters` | 「接上了但没变好」的假信号 |
| 4 | 删除 `sync_spine_into_dispatch` 与 `Table` | 步骤 2 完成后 | 反向同步永久是死代码 |

**当前应停在步骤 0**：planner 与 `sync_spine_into_dispatch` 保持不接线是正确的，
问题不是「忘了接」，而是**前置数据（契约字段）不存在**。

---

## 4. 本 ADR 未裁决的相邻问题

- **`CapabilityTreeRegistry` 的去留**：它是 spine 的上游（拓扑 + 演化史），
  但 spine 不含 `evolution_log` / `rune_sockets` / `constellation`。
  ⇒ 二者应为**上游-下游**而非**新旧替代**，本 ADR 默认保留 registry。
- **`domain` 字段丢失**：descriptor 无 `domain`，而 planner 的
  `score_descriptor` 按 tags/category/id/description 加权，**不含 domain**
  ⇒ 若需按域裁剪工具面，planner 需先扩 descriptor。

---

## 5. 复跑取证

```sh
rg -n 'register_dispatcher' --iglob '*.rs' -g '!**/tests/**' \
   -g '!crates/nt-core-capability-tree/**'          # Table 消费者 + 唯一种植点
rg -n 'spine::(global_spine|with_spine)' --iglob '*.rs' \
   -g '!**/tests/**' -g '!crates/nt-core-capability-tree/**'   # ⇒ 零命中
python3 plugins/scripts/ops/nt_unwired_check.py | rg 'project_tools|compose_chain'
```
