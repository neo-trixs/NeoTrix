# 唯一裁决表 — 2026-09-28 建立

> **填写规约（不可协商）**：每条以**构造点**（`Type::new(` / `Type {` 的**调用点**）为证，
> **不以 `pub mod` 声明、`pub use` 导出、名字相同为证。**
>
> **「导出 ≠ 调用」已错过 4 次**：`CapabilityRegistry` ×4 份 · `SearchResult` ×9 份 ·
> 三个决策引擎 · **JEV（本次方向相反：它是活的）**。
>
> 配套：`.neotrix/layer-map.json`（层归属）· `docs/architecture/misc/batch/BATCH-FIX-CHECKLIST-2026-09-28.md`（执行顺序）。

---

## 1. `ToolRegistry` —— 4 份，其中 2 份**同名正交**（不是冗余）

| 位置 | 字段集 / 语义 | 构造点证据 | 裁决 |
|---|---|---|---|
| `l1_action/nt_act/tool_registry.rs:85` | 运行期：inner + capability_tools 索引 + `ToolStats` 统计 | 770 行真实 dispatch + stats | ✅ **真典**，保留 |
| `l5_cognition/nt_core_gate/nt_tool_registry.rs:11` | **构建期**：`HashMap<String, ToolSpec>`，承载**可逆性**（`reversible` / `irreversible`） | 🔴 `l3_embodiment/nt_shield_enforcer.rs:390` `ToolRegistry::new().register(ToolSpec::reversible("write_file","undo_file"))`，`LazyLock` 静态 | ✅ **活，正交，保留** ⛔ **禁止删除** |
| `l2_perception/nt_world/crawl/agentic_browse.rs:34` | crawl 域局部：`Vec<_ToolAction>` | 同文件 `:65` `:302` `:318` `:331` `:410` | ✅ **活，自包含，保留** |
| `crates/neotrix-gateway/src/gate.rs:1273` | — | 已删（`7664ecd8`） | — |

> **⛔ 撤销 2026-09-27 路线图 0.2 的「删 `nt_core_gate/nt_tool_registry.rs`（45 行 stub）」。**
> 它不是 stub：45 行但**职责明确**，且 `nt_shield_enforcer` 依赖它做**写操作可逆性判定**。
> 「可逆性」与「运行期计数」是**正交轴**，字段集不同 ⇒ 不合并。
> 它的注释还自述 *"从 `nt_core_gate/mod.rs` 纯搬移, 行为零变更"*，而 `mod.rs:28` 仍有
> `pub mod nt_tool_registry;` + `:35` `pub use nt_tool_registry::*;` —— 这是**搬移未收尾**，不是冗余。

---

## 2. `CapabilityRegistry` —— 4 份，其中 2 份**确认零消费者**（真冗余）

| 位置 | 形态 | 消费者 | 裁决 |
|---|---|---|---|
| `crates/nt-core-capability-tree/src/registry.rs:60` | `IndexMap` + `experience_targets` + `maturity_audit` | CLI 依赖 DAG + CI `capability-truth` | ✅ **真典** |
| `l0_substrate/nt_core_capability_types.rs:533` | `HashMap<Arc<dyn>>` + by_domain/by_layer | `l2_perception/nt_world/ocr/mod.rs:405` · `l1_action/nt_act/nt_act_trade/capability_registry.rs:171` | ✅ **活**，保留 |
| `neotrix/nt_file_ability/capability.rs:185` | `Vec<Arc<dyn>>` 精简版 | **零**（精确搜索 0 命中；`l5_cognition/.../registry.rs:454` 注释独立佐证） | ✅ **已删**（2026-09-28 提交 B-1，该文件整体移除） |
| `l5_cognition/nt_core/capability/registry.rs:473`（原 :462，2026-09-28 改名 `CapabilityCatalog`）| `Vec<Capability>` + tag_index | **仅自审**（`cluster_self_test.rs:24,33`，编译期代码但只做自审；无生产消费者） | ⛔ **B-2 撤销 —— 不可删整文件**（2026-09-28 复核推翻，见下） |

> ### ⚠️ B-2 撤销记录（2026-09-28 复核，原判「可删」是错的）
>
> 原判据只有一句「仅被本文件 `#[cfg(test)]` 使用」。复核发现**判据不成立**，三处推翻：
>
> 1. **不是整文件零消费者。** `registry.rs`(957 行) 导出 15 个公开类型，其中 **11 个被同目录 6 个兄弟文件生产引用**（`Capability` 19 处 / `CapabilityKind` 43 / `MaturityLevel` 35 / `CapabilityStats` 8 / `CapabilityCost` 9 …）。`observer.rs:3` `use super::registry::Capability`、`mature.rs:1` `use super::registry::{Capability, MaturityLevel}` 都是**生产 import**。按整文件删会直接编译失败。
> 2. **`CapabilityRegistry` 本身也不是"仅本文件 `#[cfg(test)]`"。** 它被 `cluster_self_test.rs:24,33` 调用，而该文件的 `#[cfg(test)]` 从第 56 行才开始 —— 那两处在**编译期代码**里（该模块是 `pub mod cluster_self_test;` 而非 `#[cfg(test)] mod`）。原注释漏了这一处。
> 3. **看似零引用的 4 个类型（`ContextSlot` / `SlotKind` / `FallbackEntry` / `FallbackCondition`）是结构字段，不是死代码。** 它们只经活 `Capability` 的字段触达：`Capability.context_requirements: Vec<ContextSlot>`(`:430`)、`Capability.fallback_chain: Vec<FallbackEntry>`(`:439`)、`FallbackEntry.condition: FallbackCondition`(`:89`)、`ContextSlot.kind: SlotKind`(`:340`)。删它们等于改 `Capability` 的 schema，是功能变更不是清死码。
>
> **唯一真正可删的**是 `CapabilityRegistry` 这一个结构体（连同其 `impl` 与自审用例，约 250 行），前提是先改 `cluster_self_test.rs` 的两处调用改为直接用 `Capability`。**该改动收益小于风险，本轮不做。**
>
> 方法论：**"某文件里的某类型零消费者" ≠ "该文件可删"。** 必须逐项定性，且要看清
> 「零引用」是死代码还是结构字段——后者只经宿主类型的字段触达。

---

## 3. `SkillRegistry` —— 4 份

| 位置 | 角色 | 裁决 |
|---|---|---|
| `crates/neotrix-gateway/src/skill_registry.rs:157` | `Arc<RwLock>` + `search_paths`，被 `nt_crystal_serve` 用 | ✅ **真典** |
| `neotrix-core/src/skill_registry.rs:14` | L3 路由门面 | ✅ 保留（门面 ≠ 重复） |
| `crates/neotrix-types/src/core/skill.rs:54` | `Skill`（带 `reuse_count` / `total_reward`） | 🔵 归一对象 |
| `crates/neotrix-types/src/core/skills/mod.rs:25` | `SkillDefinition`（带 `tier` / `entry_point`） | 🔵 包内自重复 → **B-3 收敛** |

> **注意**：`Skill`（已演化实例）与 `SkillDefinition`（声明清单）**字段集不同 ⇒ 概念不同**。
> DIR-AUDIT §二「同名 ≠ 同类型」第 2 次实例。B-3 只做**注册表**归一，**不动这两个结构体**。

---

## 4. 决策引擎 —— 3 死 1 活 ⛔（**本表最重要的一条**）

> **2026-09-28 处置更新**：`neotrix-decision-engine/`（该 crate 已于 2026-09-30 归档） 已**实际归档**至
> `~/Downloads/Neo/neotrix-archive/crates/neotrix-decision-engine/`（24 文件，
> `rsync -an -c` 逐字节 0 差异）。移除前复核实测：全仓 **0 处**启用
> `decision-engine` feature，`gateway` 的 `pub use neotrix_decision_engine as
> decision_engine` 别名**从未被解引用**。其中唯一有价值的确定性采样器
> （`NtSampler`，温度/top-k/top-p/重复惩罚）已萃取至
> `neotrix-core/src/l0_substrate/nt_sampler.rs`。同行
> `gateway/Cargo.toml` 的依赖行、2 个 feature 声明与该 re-export 一并移除。

| 位置 | 状态 | 构造点证据 |
|---|---|---|
| `neotrix-decision-engine/`（该 crate 已于 2026-09-30 归档） | ✅ **已归档**（2026-09-28，原 ⛔ 死） | `gateway/Cargo.toml:13` 该 dep 为 `optional`，feature `decision-engine`(:29) 仅 `full`(:28) 包含，**全仓无人启用**；唯一消费者是自身 113 测试 + `examples/`。归档前 `nt_gen_model.rs`(973) 更从未参与编译（`git log -S` 无 `mod` 声明） |
| `l5_cognition/nt_decision_engine.rs:351` | ⛔ **死** | `DecisionEngine::new()` 全仓仅 `:611` `:620` `:644`，**全在 `#[test]` 内** |
| `nt_mind/nt_mind/decision_engine/`（scorer/recommender） | ⛔ **死** | `WeightedScorer`(scorer.rs:26) / `DecisionRecommender`(recommender.rs:28) 外部引用 = 0 |
| **`neotrix/nt_jev/` + `neotrix/nt_crystal_core/`** | ✅ **活（生产）** | L1 **6 个消费者**（`nt_dialogue_tui.rs` `nt_tui_app.rs` `nt_stdin_human.rs` `nt_crystal_llm_bridge.rs` `nt_free_pool.rs` `nt_dispatcher_core.rs`）+ `nt_crystal_core` 内部 5 处 |

> ⛔ **DIR-AUDIT §6「三个决策引擎全未接线」仅对那 3 个成立。**
> **禁止把 `neotrix/` 当死代码清理** —— 会误删 52 文件 / 21,134 行 + L1 的真实依赖。
> 完整依据见 `.neotrix/layer-map.json`。

---

## 5. 记忆树 —— 3 棵，2 真典 1 待裁

| 位置 | 规模 | 裁决 |
|---|---|---|
| `l4_emotion/nt_memory/` | 236 文件 / 82,071 行 | ✅ 存储真典 |
| `l5_cognition/nt_mind/nt_mind/experience_tree/` | 5 段协议 `:215` `:241` `:299` `:355` `:452` 全在此一处 | ✅ 经验树真典 |
| `l6_meta/memory/` | 7 文件 / 2,048 行 | 🔴 **待裁**（C-3） |

---

## 6. `Orchestrator` 家族 —— 20 处定义，C-2 处理

`l0_substrate/nt_core_platform/orchestrator.rs` · `neotrix/nt_crystal_core/{memory_orchestrator,nt_orchestrator}.rs`
· `l1_action/nt_act/nt_act_trade/orchestrator{,_v2}.rs` · `nt_act_orchestrator/mod.rs`（4 个定义）
· `actions/orchestration/production_orchestrator.rs` · `l6_meta/nt_auto_orchestrator.rs`
· `nt_mind_background_loop/consciousness_orchestrator.rs` · `nt_core_gwt/module_def.rs`
· `nt_core/capability/nt_act_orch_patterns.rs` · `l4_emotion/nt_memory/nt_memory_kb/memory_orchestrator.rs`

真典候选：`neotrix-core/src/pipeline/`（7 文件 / 1,130 行，D/E/B/A/R/X 阶段命名，对齐 BLUEPRINT D-06）。

---

## 7. `nt_` 前缀规约 —— 规约 vs 现实差 **1,644** 个文件

`bash plugins/scripts/check-naming.sh` 实测 **1,644**（口径：排除 `mod.rs`/`lib.rs`/`main.rs`）。

> ⚠️ **前缀合规 ≠ 架构正确**：`nt_` 命名的文件照样可能错层
> （例：`l0_substrate/nt_core_platform/orchestrator.rs` 是第 3 个 orchestrator）。
> 两条轴正交 —— 命名管「叫什么」，层归属管「属于哪一层」（`.neotrix/layer-map.json`）。

---

## 8. 门记录（每次改码后必须刷新，R-SCAN-3）

| 门 | 2026-09-28 实测 |
|---|---|
| `nt_lock_audit.py neotrix-core/src` | **0** exit=0 @ 14:45 |
| `nt_lock_audit.py crates/neotrix-neobot/src` | **0** exit=0 @ 14:45 |
| `check-layer-deps.sh --strict` | **PASS 0 new**（84 sites / 92 baseline，已解 8） |
| `check-naming.sh` | **1,644**（advisory，A-2 新建） |
| `check-truth-surface.sh --strict` | 本地红 = 他窗 WIP，**干净检出恒 exit=0**（DIR-AUDIT §6.1） |
| `nt_mem_gate.sh` | ⛔ **exit 2 BLOCKED**（free_pages 45,503→8,250） |

---

## 9. ⚠️ 测量台纪律：基线只能在主树、且主树干净时测（2026-09-28 事故）

**我自己犯的错，留痕。** R-SCAN-3 的又一个实例 —— 陈旧/错台的测量比没有门更危险。

| 测量台 | 违规数 | 说明 |
|---|---|---|
| 主树**脏**状态（含他窗 561 个未提交改动） | **94** | 我最初在此测得，并写进基线 |
| 隔离车道**干净 HEAD** | **102** | 同样代码，差 **8** 处 |

**真因**：主树那批未提交改动恰好**修好了** 8 处 `l1_action → l2_perception` 违规。
⇒ **同样的代码，脏树比干净树「更干净」。** 脏树不是合法测量台。

**规约**：
1. `plugins/scripts/layer-deps-baseline.txt` **只在主树测**，且测时主树相对其 HEAD **无未提交 `.rs` 改动**。
2. **隔离车道不得提交基线更新** —— 合并时先合代码，再在主树跑 `--update-baseline`。
3. 门记录必须写明**测量台**（主树/车道/干净/脏），不只是时间戳。

**另一条同源教训**：我试过给 `layer-deps-baseline.txt` 加注释头写警示 ——
**门的读法是 `grep -c . $BASELINE`（`check-layer-deps.sh:153`），
任何 `#` 注释行都会被计为条目**，94 立刻变 105，棘轮语义失真。
⇒ **机器读的 ledger 文件不能加注释**；警示放本文档。
