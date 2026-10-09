# 死代码裁决 · 2026-10-09 —— 四条否证,两条修正,零删除

> **本文件的价值全在「否证」**。上一轮（`ABSORPTION-BATCH-2026-10-09` §5）
> 与本文提出的「裁决 3 处死代码」方案，经逐条取证后**三项全部不可执行**。
> 写下来是为了让下一个窗口不要重新走一遍这条已走完的路。

## 0. 结论一句话

**三处站点没有一处是可以删的死代码。** 其中两处的「死」是**我方自己的注释
和文件名在撒谎**，真实消费者一直存在；只有站点 1 是真死，而它死在一个
**活模块内部**，且我提议的接线目标同样不存在。

⛔ 这本身就是 `ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` 所列
P0「报 PASS 却结构上不可能失败」的**同型病** —— 只是这次主角是我自己的裁决。
**「三处死代码」这个结论本身就报 PASS 却结构上不可能失败。**

---

## 1. 站点 3：`Spine` —— ❌ 上一轮的「零消费者」结论是错的

**上一轮我写的**：「`Spine`（能力脊柱）零消费者，删除或接线二选一」。

**实测**：

| 消费点 | 位置 |
|---|---|
| `planner.rs:216` | `pub fn rank(spine: &Spine, query: &str)` |
| `planner.rs:239` | 另一处签名 |
| `planner.rs:287` | `pub fn compose_chain(spine: &Spine, ...)` |
| `dispatch.rs:290+` | Spine↔Table 双向桥（2026-10-08，`sync_one_into_spine` / `sync_node_into_spine` / `sync_spine_into_dispatch`） |
| `dispatch.rs:311,316,318` | 生产登记面，`register_dispatcher` **自动**同步到脊柱 |
| 测试 | `tests/spine_planner_e2e.rs`、`tests/epistemic_wiring.rs` |

且 `dispatch` 被 `neotrix-core/src/bin/nt_crystal_serve.rs:562`、
`crates/neotrix-neobot/src/nt_http_engine.rs:1131` **真实调用**。

**裁决：不删、不接线（已接线）。**

### ⚠️ 我上次为何会错 —— 写给下个窗口

我上次只 grep 了三个写法：`Spine::new`、`spine::Spine`、`CapabilityExecutor`，
因此得到 0 命中。**漏掉的是最常见的一种：裸类型注解 `spine: &Spine`**。

⇒ **判据更正：找「类型 X 的消费者」时，不能只搜构造调用，必须同时搜
`X` 作为参数/返回值/字段的类型位置。** 否则「零消费者」会是一个
**由 grep 写法决定、而非由代码事实决定**的结论。
这正是 R-SCAN-1b 的又一次实例：我自己下结论时也犯了「裸 grep 即证据」。

---

## 2. 站点 2：`l6_meta/evolution/evolution_loop/` —— ⛔ 不可删，结构承重

**上一轮我写的**：「只删 `self_evolver` + `verifier`，保留 `absorber`/`loop_runner`」。

**实测 —— 这个方案会让编译失败**：

```rust
// loop_runner.rs:10-11
use super::self_evolver::{EvolutionPlan, SelfEvolver};
use super::verifier::{EvolutionVerifier, VerificationResult};
// loop_runner.rs:115-116 —— 二者是 EvolutionLoop 的**字段**
evolver: SelfEvolver,
verifier: EvolutionVerifier,
// :124-125 构造
evolver: SelfEvolver::new(),
verifier: EvolutionVerifier::new(config.min_improvement_threshold),
```

`loop_runner.rs` 实现 observe → orient → decide → act → **verify** 五阶段闭环，
而 verify 阶段**就是** `EvolutionVerifier::verify()`（:278-280）。
⇒ 删 `verifier` = 删掉闭环的第五阶段。

**裁决：不删。**

**同时修正上一轮的一个措辞**：我曾说该簇「并行死实现」。更准确的是：
- `SelfEvolver::evolve()`（`self_evolver.rs:71`）确实**只发硬编码
  C1→C2 计划、从不执行**，且不读任何真实指标以外的输入 —— 这部分是真的弱。
- 但 `absorber.rs:7-9` 与 `loop_runner.rs:14` **真消费
  `l5_cognition::nt_jev`**（`JEV_POLICY_VERSION` / `EvalReport` / `report_scores`），
  且该簇共 20 个测试。**它是 nt_jev 的真实消费方，不是空壳。**

**遗留真问题（不是「死代码」，是「弱执行」**）：
`SelfEvolver` 发计划但没人消费这些计划。这是**接线缺口**，
不是删除理由。真要处理应新增一个执行方，而非删掉计划生成器。

---

## 3. 站点 1：`hybrid_retrieval/` + `bank/rag_engine.rs` —— ⚠️ 真死，但我给的接线目标不存在

**上一轮我写的**：「`bank/rag_engine.rs` 的 `HybridRetriever` 是活路径，
把 `hybrid_retrieval` 的 5 信号接进去，活路径从 2 信号升到 5 信号」。

**实测 —— 前提为假**：

```
$ grep -rn '\bHybridRetriever\b' --include='*.rs' neotrix-core/src
neotrix-core/src/l1_action/nt_core_bank/bank/rag_engine.rs:56   ← 定义
neotrix-core/src/l1_action/nt_core_bank/bank/rag_engine.rs:62,72,256,266,359 ← 自身
（外部消费 0）

$ grep -rn '\bRagEngine\b' ... | grep -v rag_engine.rs
（外部消费 0）
```

而 `rag_engine.rs:14` 的注释**自称**「本侧 16 处引用含
`l6_meta/coordination/self_improvement.rs`」。

⚠️ **该文件确实存在**（我一度误报「文件不存在」），
但它对 `RagEngine` / `rag_engine` / `HybridRetriever` 的引用数为 **0**
⇒ 「16 处引用**含**它」仍是假的。撒谎的强度比我原判的轻，
但**足以致错**：上一层很可能就是据此得出「这是活路径」，
我上一轮也据此提出了「2 信号升 5 信号」的接线方案。

⇒ 这条注释正是本轮事故的**源头**，且它的两个数字（16 / 35）都无实测支撑。
处置见 §4。

**真实的活检索路径是 `bank/search.rs`**（`ReasoningBank` 是活代码，
8+ 消费方：`entry/consciousness.rs:9`、`entry/brain.rs:7`、
`entry/daemon_common.rs:63`、`nt_io_web/server.rs:261` 等）：

```rust
// bank/search.rs:58-86  retrieve_relevant —— 已是 3 信号 RRF
let bm25_results   = self.bm25_search(task, k * 2);
let embed_results = self.vector_search_by_text(task, task_type, k * 2);
let wh_results     = self.retrieve_by_wh(task, k * 2);
let fused_ids = if sources.len() >= 2 { rrf_fuse(&sources)... }
```

⇒ **活路径不是 2 信号，是 3 信号（BM25 + embedding + Walsh 超图），
且已用 RRF 融合**。我提议的「2 → 5」是虚构的。

**裁决：`hybrid_retrieval/`（1,069 行 / 32 测试）确证零生产消费。**
但**本轮不删也不接线**，理由：

1. 它与活路径的信号**部分重叠**（两者都有 BM25 + 向量 + RRF）。
   真要接线，须先回答「为何 3 信号不够」——这是**需求问题，不是重构问题**。
2. 它在 **L4**；活路径在 **L1**。L4→L1 是**反向层依赖**，
   需走消费方自己那层的 facade（AGENTS.md §4.2 硬规则）。
3. `rag_engine.rs`（388 行）是**同一个病的另一例**：它躺在活模块
   `bank/` 内部，却零消费，且带一处撒谎注释。

**建议的替代顺序**（比删/接更安全）：
1. 先修 `rag_engine.rs:14` 那条撒谎注释（零风险，纯文档），
   或直接删掉 388 行的 `rag_engine.rs`（同模块内、零消费、
   `search.rs` 已覆盖其职责）—— ⛔ 二选一须由人裁决，我不擅自删。
2. `hybrid_retrieval/` 维持现状并在 `mod.rs` 加**显式死代码标注**，
   让下个窗口不必重新取证 1,069 行。
3. 真要接线，走 L1 facade，并**同时**决定 5 信号是否优于现有 3 信号。

---

## 4. 净结论

| 站点 | 上轮结论 | 实测裁决 | 动作 |
|---|---|---|---|
| 3 `Spine` | 零消费者 | **活**（planner + dispatch + 2 测试 + 生产调用） | 无 |
| 2 `l6 evolution_loop` | 死，删 2 个文件 | **承重**（loop_runner 五阶段闭环） | 无 |
| 1 `hybrid_retrieval` | 死，接入活路径 | **真死**，但接线目标虚构 + L4→L1 反向 | 标注（已完成） |
| 新发现 `bank/rag_engine.rs` | （上轮误当活路径） | **死**，且 `rag_engine.rs:14` 注释谎称「16 处引用含 X」 | 订正注释（已完成） |

## 4.1 已执行（`51a4b2f4`，零风险、零代码行改动）

两处注释订正 —— 因为**它们已经骗了两个窗口**，其中一处还是上一轮
「把死代码当活路径」结论的唯一来源。

### `bank/rag_engine.rs:9-15`
原注释四处数字**全部实测推翻**：

| 原注释声明 | 实测 |
|---|---|
| 本侧 16 处引用 | **0** |
| 点名的 `self_improvement.rs` | 文件**存在**，但对 `RagEngine` 引用数 **0** |
| 那侧 35 处调用 | `DocumentRagEngine` 外部消费 **0**（17 处全在自己目录内） |
| 两侧均活、合并动 60+ 调用点 | **两侧都是死的**，调用点 **0 个** |

⇒「别合并」的**技术障碍不存在**；真正未决的是**能力归属**。
并写明活路径是 `bank/search.rs:58-86`（3 信号 RRF），**不是本文件**。

⚠️ 同时加了一条**删除安全警示**：`MemoryConsolidation` 有 **5 个同名不同物**
（`bank/rag_engine.rs:199`、`nt_mind/reason/sleep/consolidation.rs:38`、
`nt_mind/mind_modules/knowledge/memory_consolidation.rs:13`、
`nt_core/memory/consolidation.rs:13`、`nt_memory_brain.rs:524`），
`self_improvement.rs:45` 那处命中连类型都不是（`ImprovementDimension` 枚举变体）。
（`rag_pipeline/rag_engine.rs:7` 亦提及该名字，但只在注释里，**不是**第 6 个定义。）

### `hybrid_retrieval/mod.rs`
补「零生产消费者」显式标注 + 保留理由 + 接线前置条件，
使下个窗口**不必**重新取证这 1,069 行。

**验证**：每条新增行均为注释或空行（`git diff` 过滤后为空）；
`cargo build -p neotrix --lib` rc=0；
`cargo test -p neotrix --lib` **连续 4 次 13752 passed / 0 failed**。

---

## 5. 本轮仍未执行的（需人裁决）

| 项 | 风险 | 理由 |
|---|---|---|
| 把 `TierPromotion`/`MemoryConsolidation`/`MergeStrategy`（~150 行）上移到活代码，再删 `rag_engine.rs` | 中 | 会**改变记忆晋升/去重行为**；须先定「该不该现在接」 |
| 让检索路径 3 信号 → 5 信号 | 中高 | 改变线上排序，属**产品决策**而非重构 |
| `gate clean`（26.7G） | 低但**禁** | 需 cargo/rustf 全清空；本轮持续有 1-5 个在跑 |

---

## 5. 方法论：本轮新增两条纪律

### 5.1 「零消费者」必须双查，否则它由 grep 写法决定

只搜 `X::new` / `mod::X` 会漏掉 `x: &X` 这类**裸类型注解**——
而后者在 Rust 里是最常见的消费形态（函数签名、字段、返回值）。
⇒ 判「零消费者」必须**同时**搜构造调用与类型位置，否则该结论不可采信。
（见站点 3：我自己因此误判。）

### 5.2 引用某文件的自述数字前，必须独立复核

`rag_engine.rs:14` 自称「16 处引用（含 `self_improvement.rs`）」，
实测 `RagEngine` 外部消费 **0 处**；它点名的那个文件**存在**，
但对 `RagEngine` 的引用数也是 **0**。
⇒ **注释里的计数与文件名与 grep 一样可能是错的**（R-SCAN-1b）。
凡用它作为「这是活路径/死路径」判据的地方，都要独立复核一次。

⚠️ 我在核这一条时**自己又错了一次**：先断言「该文件不存在」，
再经 `ls` 确认它存在，只是引用为 0。⇒ 与 §1 同一个教训：
**关于文件的断言必须由命令回答，不由推理回答**。

### 5.3 死代码裁决的默认答案应是「不是删除」

三次裁决里，**三次**在取证阶段就翻转。这不是运气：
「删掉一段没找到消费者的代码」是**不可逆**动作，而「没找到消费者」
本身是**最容易取错证的断言**。
⇒ 先把证据补齐到「取不出证」的程度，再谈删除；删不掉的标注掉即可。