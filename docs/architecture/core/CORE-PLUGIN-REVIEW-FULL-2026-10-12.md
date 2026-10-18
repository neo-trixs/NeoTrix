# 全仓核心与插件梳理（扩展版）+ 核心建议（2026-10-12）

> **触发**：用户要求「整体核心和插件梳理，给出核心建议」。
> 本版把范围从 `nt_crystal_core/plugins/` **扩到全仓**。
> **依据**：`NEOTRIX-STD-1.0.md` NTS-B10 · 每条断言经开码核实（`file:line`）。
> 前版见 `CORE-PLUGIN-REVIEW-2026-10-12.md`（只覆盖 crystal_core 插件）。

---

## 0. 一句话结论

**本仓有两套互不引用的 L5「核心」、四套并行的「插件」机制、
一个 326 节点的能力树（真正的「电网」）、53 个技能、25 个二进制。**
最大的结构风险不是「缺机制」，而是**机制已建但互不打通** ——
与本仓反复记录的「导出 ≠ 调用」是同一个病的不同部位。

---

## 1. 核心层：两个独立的 L5 核心 ⚠️

| 核心 | 定位（文件头自述） | 外部消费者 |
|---|---|---|
| `nt_crystal_core` | 「意识晶体核心」四层（identity/knowledge/experience/evolution），循环：吸收→熔炼→进化→输出 | `nt_tui_app`（L1）等 |
| `nt_mind` | 推理/进化引擎：ReasoningBrain、SelfIteratingBrain、SelfEvolver、GoalLoop、BackgroundLoop、SkillEngine | `entry/{daemon,daemon_common,daemon_evolution,brain,interactive,headless,exec,consciousness,desktop,sysops}` 重度消费 |

**`rg 'nt_mind' nt_crystal_core/` = 0 命中** —— 两者**互不引用**。

这是本版最重要的发现：两个都自称「核心」、都在 L5、都做推理/进化，
但**没有任何代码通路**。这不是「重复代码」（它们模块名不重叠），
而是**两个平行宇宙** —— 任何跨核心的需求都要在两边各实现一遍。

### 核心模块（crystal_core 排除 plugins/）

`identity/knowledge/experience/engine/consciousness/cocoons/retention_policy/crystal_state/nt_db_awakening/nt_crystal_task_fusion/nt_shared_mind/nt_crystal_dialogue`（均 L5）。
`self_healing.rs` 未在 mod.rs 再导出，消费者 **UNVERIFIED**。

---

## 2. 能力树 —— 真正的「电网」

| 项 | 值 | 证据 |
|---|---|---|
| 节点数 | **326** | `.neotrix/capability_registry.json` |
| 覆盖 | domain × maturity(C0-C6) × layer(L0-L6) | `crates/nt-core-capability-tree/src/lib.rs:1-5` |
| 注册 | **运行时**（`IndexMap` + petgraph DAG） | `registry.rs:194` |
| 派发层 | `spine`（`dispatch::register_dispatcher`） | `dispatch.rs:85` |
| 运行时消费者 | `nt_crystal_serve:565`、`entry/nt_capabilities:34`、`neobot/nt_agent.rs:2266`、`neobot/nt_capability_registry.rs:332+` | 均为生产调用 |
| `--selftest` | **无** | 只有 `cmd_validate` / `cmd_contracts` |

⇒ **能力树是活的、被真实派发的**。`spine::dispatch` 有 4+ 生产调用点。
但**没有自证门**（`--selftest`），无法证明它能失败。

---

## 3. 四套并行的「插件」机制

这是本仓最容易误判的地方 —— 「插件」一词指向**四套互不相干的机制**：

| # | 机制 | 位置 | 形态 | 活性 |
|---|---|---|---|---|
| ① | `CrystalPlugin` | `nt_crystal_core/plugins/` | **纯描述符**（无 invoke） | 3/32 实现 trait；8+ 零消费者 |
| ② | `nt_op_plugin` | `crates/neotrix-neobot/src/nt_op_plugin.rs` | JSON manifest，一个外部引擎 = 多个 op | 被 `nt_plugins`/`nt_agent` 消费 |
| ③ | `nt_plugins` | `crates/neotrix-neobot/src/nt_plugins.rs` | JSON manifest，一个 manifest = 一个可执行工具 | 被 `nt_agent` 消费 |
| ④ | `nt_io_plugin/registry` | `l1_action/nt_io/nt_io_plugin/registry.rs` | **HMR**（热替换），事务性 `load_batch` + 回滚 | **活**，有 `HotReloadOutcome` |

外加：
- `CapabilityRegistry`（L0，`nt_core_capability_types.rs:532`）—— 原始能力注册表，16 trait 实现，**活**。
- `CapabilityCatalog`（L5，`nt_core/capability/registry.rs:473`）—— layer-map 标注「仅自审」。
- `hot_reload_capabilities`（serve）—— **只是上报字段**，不是热重载机制。

**建议**：给这四套机制一个统一的命名约定（如「晶体插件 / 外部 op / IO 热插拔 / 能力注册」），
否则下一个人（或下一个 agent）一定会误以为 `CrystalPlugin` 能执行。

---

## 4. 技能（`skills/`）

| 项 | 值 | 证据 |
|---|---|---|
| 结构 | `index.json` 驱动，`skill_loader` 运行时扫描 | `skill_loader.rs:387` `load_index()` |
| 技能数 | **50** 条 `skill_index`（9 类） | `skills/index.json` |
| 缓存 | 进程级 `INDEX_CACHE` | `skill_loader.rs:310-318` |
| 驻留审计 | **在生产运行** | `nt_mind_skill_engine/skill_quality.rs:257` → `handlers_maintenance.rs:615+` |
| 空/桩技能 | `external-absorption` 等仅 SKILL.md 无 plugins/scripts/ | 符合 SKILL-SPEC，非缺陷 |

⇒ **技能体系是四套机制里最健康的**：有加载、有索引、有缓存、有生产审计。

---

## 5. 二进制（25 个）

6 个偏薄（<100 行或纯委托）：
`uniffi-bindgen`(7)、`neotrix-capability`(9)、`neotrix-shanhai-link`(34)、`nt_keywords`(64)、`nt_pack_bench`(82)、`nt_arch_debt`(99)。

**均非空壳**（都有真实逻辑），但 `nt_keywords`（stdin→stdout 包 `CrystalConsciousness::keywords`）
与 `neotrix-shanhai-link`（逻辑已移入 `nt_memory_shanhai::linking`）值得标注为「薄壳」。

---

## 6. 死模块证据（`.neotrix/layer-map.json`）

`dead_modules` **唯一条目** = `l6_meta/memory`（3 个）：

```
nt_memory_experience_tree.rs (458行, 3测试, 库外0引用)
nt_memory_knowledge_pipeline.rs (228行, 0测试, 库外0引用)
nt_memory_wikiskill.rs (298行, 0测试, 库外0引用)
```

性质：**记忆存储**（非元能力），层归属错位，状态「迁移或归档待定」。

`_unrooted_2026-10-09` 另记：`nt_core_consciousness_types.rs`(803行) 零根、
`nt_core_guardian/` 自称零消费者、5 个零调用 bin 已删、~34,000 行已清理。

---

## 6.5 本次吸收清单（dsh-TUI → `nt_neocli/`）

本会话从上游 `ccch1mneyyy/dsh-TUI`（MIT，零克隆取源）共吸收 **9 条纯规则**，
全部落在 `neotrix-core/src/l1_action/nt_neocli/`（2026-10-18 已删——随改名与 T10 退役裁决；见下）：

| 模块 | 行 | 上游机制 |
|---|---|---|
| `nt_neocli_input.rs` | 713 | 碎片输入重组 + 证据门控认领 |
| `nt_neocli_migrate.rs` | 606 | 跨 agent 会话导入的确定性幂等 |
| `nt_neocli_status.rs` | 373 | ctx 条 + TPS 表（复用 `nt-term-viz`） |
| `nt_neocli_source.rs` | 480 | 外部会话 JSONL 纯解析 |
| `nt_neocli_replay.rs` | 234 | 回放合并 + 长行折叠 |
| `nt_neocli_gate.rs` | 399 | 消息投递门控 + rewind 边界 |
| `nt_neocli_esc.rs` | 342 | Esc 阶梯（分层关闭状态机） |
| `nt_neocli_truncate.rs` | 287 | 尾部/中部截断（窄终端契约） |
| `nt_neocli_focus.rs` | 226 | 焦点环（循环导航） |
| `nt_neocli_undo.rs` | 229 | 有界撤销栈（capped at 100） |

**共性**：全部零 I/O、无 `unsafe`、无 `unwrap/expect/panic`（生产段），
判据靠合成夹具缴获。`cargo test --lib nt_neocli` 实测 **141 passed**。

---

## 7. 核心建议（按优先级）### P0-1　裁决「两个 L5 核心」的关系 🔴 → ✅ 已裁决「合并」，Phase 0 完成

**问题**：`nt_crystal_core` 与 `nt_mind` 互不引用，但都自称核心、都在 L5、
都做推理/进化。这是**设计意图**（分工）还是**结构漂移**（本该合并）？

**裁决**（用户 2026-10-13）：**合并。**

**但开码核实改变了执行方式**：精确核对两棵子树类型名，交集 16 个，
逐个看路径与用途后发现**绝大多数是同名异物，不是重复代码**
（`Chunk`=图块vs地图块、`RateLimiter`=仲裁限流vs目标循环限流…）。
裁决分布：**13 KeepSeparate · 1 Alias · 2 待逐字段比较**。

⇒ **同名 ≠ 重复**。已建合并边界 `nt_l5_core_bridge`（纯注册表+别名层），
分阶段方案见 `ADR-L5-CORE-MERGE-2026-10-13.md`。
**Phase 0 完成**；Phase 1-4 待做。

### P0-2　给所有「插件」机制补 `--selftest` ✅ 已执行（crystal-plugins）

已有 3 个门**没有**自证能力，违反本仓 2026-10-12 立规：

| 门 | 状态 |
|---|---|
| `check-crystal-plugins.sh` | ✅ **已补 `--selftest`**（2026-10-12）：合成夹具证明 G1/G2/G3 各自能红。实测 `PASS(selftest): G1=1 G2=1 G3=1 rc=1`；真树 `--strict` 全 clean |
| 能力树 CLI | ⬜ 仍缺 |
| 技能驻留审计 | ⬜ 仍缺 |

**建议**：剩余两个门照此补合成夹具（故意植入违规 ⇒ 必须见红）。
这是**纯增益** —— 不改行为，只加自证。

### P1-1　四套插件机制统一命名

**建议**：在 `ARCHITECTURE.md` 加一节「插件机制对照表」（即本文 §3），
杜绝「以为 `CrystalPlugin` 能执行」这类误判。成本极低，收益持久。

### P1-2　crystal_core 零消费者插件：接线或归档

沿用前版结论（8+ 零消费者、10 仅测试），补一条：
**「觉醒簇」**（`nt_self_iterate`→`nt_orchestrator`→`nt_awaken_loop`→…）
连通但零入口 ⇒ 接一个生产入口或整体归档。

### P2-1　修 serve 注册点不一致

`NtLocalModel` 在 CLI 注册、serve 未注册，而 serve 永远报
`hot_reload_capabilities: true` ⇒ **门报绿而实际不完整**。

### P2-2　同名冲突消歧

`MemoryOrchestrator`（插件侧死 / `nt_mind` 侧活）。

### P2-3　薄壳 bin 标注

`nt_keywords` / `neotrix-shanhai-link` 加一行 doc 说明「薄壳，逻辑在 X」，
避免下一个人误以为它们有完整实现。

---

## 8. 健康的部分（不要动）

- **能力树**：326 节点、运行时注册、`spine::dispatch` 有 4+ 生产调用点 ⇒ 真的在用。
- **技能体系**：加载/索引/缓存/生产审计齐全 ⇒ 最健康。
- **`nt_io_plugin/registry`**：HMR + 事务 + 回滚 ⇒ 设计良好。
- **L0 `CapabilityRegistry`**：16 trait 实现，活。

**⇒ 不要「清理」这些。** 本仓的教训是「导出 ≠ 调用」，
但反过来「有调用 ≠ 需要改」—— 上述四项已接线，动了就是回归。

---

## 9. 遗留

- [ ] `nt_crystal_core` vs `nt_mind` 的关系裁决（**P0-1**，需作者输入）
- [ ] `self_healing.rs` 消费者未核实
- [ ] 三个门的 `--selftest`
- [ ] 四套插件机制命名统一
