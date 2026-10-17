# 审计记录：L6-Mind 深核（同名构造普查）— 2026-10-10

> 承接 `handoff-2026-10-10-unification.md` §6-3「L6-Mind 深核审计（先过 UNIFICATION-METHOD §2 判关系）」。
> **性质：审计记录，非裁决。** 处置仍按 §2 分类交 owner；本记录不删代码、不改结构。
> 范围：`neotrix-core/src/l6_meta/**`（226 文件）中 mind 相关 7 路径，与 L0–L5 对比。

## 1. 头条结论

**同名构造 106 处，真正够 A 类举证门槛的只有 1 处**（另有 1 组「形状像但两侧皆死，合了没收益」）。

| 项 | 数 |
|---|---|
| 跨层同名类型（enum/struct/trait/type） | **106** |
| 跨层同名模块级 `pub fn` | **2** |
| 其中 A 类（够举证门槛） | **1**（即 `MemoryTier` L1↔types，与 `ISSUE-memory-tier-tops-2026-10-10.md` §3 A 类**独立互证**） |
| 同名 `*Registry` | **0**（负结论，见 §4） |

⇒ **绝大多数「同名」不是同一性缺陷。** 按 §2 举证责任（主张合者举证、主张分者给一个反例即可），
106 处里绝大多数一给反例即落 D 类。**勿把这 106 处当技术债批量清理。**

## 2. A 类（唯一够门槛者）— 与既有议题单互证

`neotrix-core/src/l1_action/nt_core_bank/tier.rs` 的 `MemoryTier`+`MemoryLifecycle`
与 `crates/neotrix-types/src/core/nt_core_bank/tier.rs` 逐字相同（`diff` 返回空）。
**本轮用与上一轮不同的路径（组导入 + 活路消费点）独立复现同一结论。**

⛔ 风险提示（审计侧新增证据）：L5 侧 `MemoryTier`
（`l5_cognition/nt_mind/foundation/memory_bank.rs`）被 `seal_core/self_iterating/loop_impl/core.rs`
与 `pipeline/nt_core_stages.rs` 按 `[Working, Episodic, Procedural]` 顺序枚举使用 ——
该顺序**只在 L5 阶梯下成立**。合并时若误触 L5 侧即行为变更。

## 3. ⭐ 新发现：零外部消费者的 L6-Mind 模块簇

以下模块经严格路径限定 grep，**外部引用为零**，仅被各自 `mod.rs` 声明：

```
coordination/nt_mind_repair/**          evolution/nt_mind_background_loop_manager.rs
memory/{nt_memory_experience_tree,      evolution/nt_act_human_approval.rs
        nt_memory_knowledge_pipeline,    nt_core_self/{wiki_skill,hyperframes}.rs
        nt_memory_wikiskill}.rs          nt_meta/{gwt_router,session_replay,otel_bridge,
                                                    eval_engine,nt_deep_route,
                                                    meta_cognition,dream_replay}/
```

⚠️ **⛔ 记为「疑似死代码」而非「死代码」，三条理由（勿据此直接删）**：

1. **导出 ≠ 调用**：多数经 `pub use ...::*` 上抛（如 `coordination/mod.rs:29`
   `pub use nt_mind_repair::*;`）。`mod` 声明 + re-export **不等于**有消费者，
   但**也不能仅凭 grep 判定可删** —— 上层 facade 可能再导出。
2. **同名 ≠ 同一符号（实测陷阱）**：grep `gwt_router` 会大量命中 **L4 的活路**
   `l4_emotion/.../nt_memory_gwt_router`（`kb_search.rs:65,318`；`kb_core.rs:84`
   `RwLock::new(GwtRouter::new(...))` —— **活的**）。⛔ 只有 `nt_meta/mod.rs:7`
   一行属 L6。**同名误判会把活路当死路删。**
3. **未跑编译验证**：本记录未执行 `cargo check` 确认这些模块当前仍编译通过。

⇒ 建议处置：**交 owner 决定「删 / 留 / 加门」**，本记录不动作。

## 4. 负结论：`*Registry` 无同名重复

审计特别核查 `*Registry`（因历史 session 曾疑其重复）：**无同名重复**。
`PromptRegistry`（死模块内）/ `CrystalRegistry`（活）/ `ReasoningStrategyRegistry`（活）
三者名称各不相同。⛔ 勿沿用「同名注册表」这一前提去改道。

## 5. 新增边界规则（C 类判据）

`RegressionCase`/`RegressionResult` 两处字段相同，但 **C 类不可合**：
`l5_cognition/traits.rs` 记载 L5 经 trait 访问 L6、以**避免直接 `use crate::l6_meta::*`
造成向上依赖**（分层说明文字位于该文件「L5 认知层通过这些 trait 访问 L6 元认知层」段）。
⇒ **字段相同 ≠ 可合**：禁令生效前强行合并即制造层倒置。

⚠️ **但该禁令只是注释里的设计原则，没有任何机械门拦截**（实测：该处无 `deny`/lint/`check-layer-deps`
的对应条目）。按「保证须真能失败」判据，**这是一条目前形同虚设的边界**——
建议 owner 评估是否补机械门，否则下一个 agent 仍可能引入 L5→L6 导入。
判据落点：`traits.rs` 的 L5→L6 导入禁令条款（⛔ 引用按符号名，勿记行号）。

## 6. ⛔ 本记录未能验证（勿当已证）

- `TraceCollector`/`PerformanceMetrics`/`BenchmarkResult`（各 2 处，`nt_core_self/` 内）
  **未做逐字段 diff**，A 类主张仅凭名称与父模块相同，**未成立**；且两侧皆无外部消费者，
  合并不改行为也不省成本 —— **正确动作是删而非合，但删需 owner 决策**。
- 15 个零消费模块**未跑 `cargo check`** 确认仍编译。
- 所有「LIVE」判定 = 「有非测试 `src/` 行引用」，**未追完整调用图**。
- `GlobalWorkspace`（types 与 L5 各一，均活）**未 diff 字段**，未分类。
- `.worktrees/`（`evo/`、`nt-v2/`、`merge-b/`）内含平行 `crates/neotrix-types`，
  已**排除**在全部计数外；若其应纳入，则本记录所有计数需重算。

> 纪律：本记录为**首版自研判据**产物。引用前请按 §6 复核；数字以现场重跑为准。