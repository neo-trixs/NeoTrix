# ADR-L5-CORE-MERGE-2026-10-13：合并两个 L5 核心

> **状态**：已接受（Phase 0 完成）
> **决策者**：用户（「合并」）
> **依据**：`NEOTRIX-STD-1.0.md` NTS-B12（架构显著选择须有 ADR）

---

## 1. 背景

本仓有两个**互不引用**的 L5 核心：

| 核心 | 行数 | 外部消费者 | 定位 |
|---|---|---|---|
| `nt_crystal_core` | ~22K | 12 文件 | 意识晶体核心（四层：identity/knowledge/experience/evolution） |
| `nt_mind` | ~133K | 25+ 文件 | 推理/进化引擎（ReasoningBrain/SelfIteratingBrain/GoalLoop/BackgroundLoop） |

`rg 'nt_mind' nt_crystal_core/` = 0；`rg 'nt_crystal_core' nt_mind/` = 0。
两者都自称「核心」、都在 L5、都做推理/进化，但**没有任何代码通路**。

## 2. 裁决

**合并。**

## 3. ⚠️ 但合并不是机械搬运（开码核实）

精确核对两棵子树的 `pub struct/enum/trait/type` 名字，交集 **16 个**。
逐个看路径与用途后发现：**绝大多数是同名异物，不是重复代码**。

| 类型 | crystal_core | nt_mind | 裁决 |
|---|---|---|---|
| `Chunk` | `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_ctm.rs` | `nt_game/world/tilemap/chunk.rs` | 同名异物（图块 vs 地图块） |
| `Episode` | `experience.rs` | `nt_game/framework.rs` | 同名异物（经验 vs 游戏框架） |
| `RateLimiter` | `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_arbitrator.rs` | `nt_mind/evolution/goal_loop/types.rs` | 同名异物（仲裁限流 vs 目标循环限流） |
| `Trend` | `retention_policy.rs` | `trend_analyzer.rs` | 同名异物（保留趋势 vs 分析趋势） |
| `GraphEdge`/`GraphNode` | `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_knowledge_graph.rs` | `nt_mind/graph_types.rs` | 通用图类型，**需逐字段比较** |
| `MemoryOrchestrator` | `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_memory_orchestrator.rs` | `foundation/memory_bank.rs` | crystal 侧零消费者 ⇒ mind 为 canonical |
| `RetrievalResult` | `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_multi_graph_memory.rs` | `nt_mind_skill_engine/skill_retrieval.rs` | 同名异物（前者零消费者） |

**裁决分布**：13 保持分离 · 1 可别名 · 2 待逐字段比较。

⇒ **同名 ≠ 重复**。直接搬运会把两种不同语义的类型静默合并，
制造比「两个核心」更难排查的 bug。

## 4. 分阶段方案

| Phase | 内容 | 状态 |
|---|---|---|
| **0** | 建合并边界 `nt_l5_core_bridge`，登记 16 同名项 + 逐项裁决 | ✅ **已完成** |
| **1** | 逐字段比较 `GraphEdge`/`GraphNode`（2 项） | ✅ **已完成** — 两者字段集几乎不重叠，判 KeepSeparate |
| **2** | `MemoryOrchestrator` 处置 | ✅ **已完成** — 开码核实：crystal 侧**零消费者**、mind 侧活跃（`seal_core/self_iterating` 5 处调用）⇒ 判**可归档**（不是别名：没人调用它，别名无意义）。已登记进 `ARCHIVE_CANDIDATES` |
| **3** | crystal_core 12 消费者迁移到 mind | ⬜ 实际依赖面已核实，见下 |

### Phase 3 依赖面核实（2026-10-13，开码取证）

⚠️ **推翻了「Phase 3 是最大风险」的初判。**
crystal_core 的消费者**几乎不用它自称的「核心」**（`CrystalCore`/`NtInnerLoop`
只被 `nt_tui_app`/`ntcode` 走 ALLOW 例外引用）。实际依赖面**只有 3 个窄面**：

| 消费者 | 实际依赖 | 迁移难度 |
|---|---|---|
| `entry/interactive.rs`, `entry/headless.rs` | `crystal_state::CrystalState::new` | 低（单点构造） |
| `entry/nt_capabilities.rs`, `bin/nt_crystal_serve.rs` | `plugins::nt_plugin::crystal_plugin_ids` + `NtLocalModel` | 中（插件注册面） |
| `bin/nt_train_export.rs` | `CocoonStore` + `CrystalConsciousness` + `MemoryType` | 中（意识+茧） |
| `bin/nt_keywords.rs` | `CrystalConsciousness` | 低 |
| `l1_action/nt_tui_app.rs` | `CrystalCore`,`NtInnerLoop`（ALLOW 例外，13 处） | **高**（跨层豁免，动它要先解层门） |

⇒ **建议 Phase 3 拆分**：
- **3a（低风险，先做）**：`nt_keywords` / `interactive` / `headless` 三个窄面
- **3b（中）**：插件注册面（`crystal_plugin_ids` 归到 bridge）—— ✅ 已完成：
  建 `bridge::plugin_registry::{ids, is_loaded}` 收敛点，切 1/2 消费者
  （`nt_capabilities.rs:42`）。`nt_crystal_serve.rs:898` 因**他窗近 30 分钟内有改动**，
  按 AGENTS.md 文件归属约定未碰，留给所属窗口。
- **3c（高，最后）**：`nt_tui_app` 的 ALLOW 例外 —— 需先设计 trait 上移解层门
| **4** | 删死代码（crystal 侧零消费者插件） | ⬜ |

**Phase 0 已完成**：`neotrix-core/src/l5_cognition/nt_l5_core_bridge.rs`
（纯注册表 + 兼容别名层，零破坏、零搬码）。

## 5. 关键约束

1. **不搬代码直到逐项裁决完成** —— 同名异物直接合并是灾难。
2. **别名一律 `pub type`**（零成本），绝不复制结构体定义。
3. **每改一个消费者都要跑 `cargo check --all-targets`** —— 两个核心合计 155K 行，
   任何签名变化都是大 blast radius。
4. **Phase 3 是最大风险** —— 12 个消费者文件，每个都要验证。

## 6. 风险

| 风险 | 缓解 |
|---|---|
| 同名异物被误合并 | Phase 0 已逐项裁决，13/16 判 KeepSeparate |
| 消费者迁移破坏编译 | 每文件一改就跑 check；不批量 |
| 两个核心的意识/记忆/进化模型不兼容 | Phase 3 前先做模型对齐设计 |
| 他窗并发 | 改前 `git diff` 确认无他人 WIP |
