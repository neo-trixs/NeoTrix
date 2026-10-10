# 议题单：`MemoryTier` 同名六处 —— 顶层矛盾与可合并项（2026-10-10）

> **性质**：owner 裁决用议题单。**本单不裁决**（遵 `handoff-2026-10-10-unification.md` §6-1
> 「勿在重构会话裁决」+ §7「禁合 MemoryTier」）。
> **证据口径**：全部为本机实测（2026-10-10 19:4x，`rg` 定点 + `diff` 逐字比对 + 读调用点），
> 非沿用上轮结论。复核命令附 §6。

## 1. 一句话

`MemoryTier` 同名定义共 **6 处**，但**不是同一种问题**：其中 2 处**逐字相同（可合）**、
2 处**语义矛盾（不可合）**、3 处**完全不同构（伪同类，只需改名）**。⛔ **不可打包处理。**

## 2. 六处定义清单（file:line 为准，⛔ 不用行号做长期锚点）

| # | 位置 | 阶梯 | 顶 | 附注 | 测试 |
|---|---|---|---|---|---|
| ① | `crates/neotrix-types/src/core/nt_core_bank/tier.rs` | Working→Episodic→Semantic→**Procedural** | Procedural | 另含 `LifecycleAction` + `LifecycleConfig` 策略引擎 | 9 |
| ② | `neotrix-core/src/l1_action/nt_core_bank/tier.rs` | Working→Episodic→Semantic→**Procedural** | Procedural | 与 ① **逐字相同**，无策略引擎 | 11 |
| ③ | `neotrix-core/src/l5_cognition/nt_mind/foundation/memory_bank.rs` | Working→Episodic→**Procedural**→**Semantic** | Semantic | `priority` 0-3 + `ttl_secs`（Semantic=0 永生） | 18 |
| ④ | `neotrix-core/src/l4_emotion/nt_memory/tiered_memory/traits.rs` | Tier1Core→Tier2Archival→Tier3Recall | — | 3 级**存储选址**，非晋升梯 | **0** |
| ⑤ | `…/nt_memory_historian/dmn_consolidation/three_tier.rs` | ShortTerm→MediumTerm→LongTerm | — | 与 ④ 再次不同构 | — |
| ⑥ | `…/nt_memory_kb/nt_memory_agent_driven.rs` | Core→Working→Archival | — | 与 ④/⑤ 再次不同构 | — |

（另有 `nt_memory_kb/nt_memory_sweep_20260815.rs` 的 `MemoryTierKind`，异名，不计。）

## 3. 三类分级（本单的核心结论）

### A 类 — 同名**同构**，逐字重复：① ⊃ ② ⇒ 可合，风险低

`diff` 实测：② 与 ① 的 `MemoryTier`（4 变体）、`promote()`、`as_str()`、`MemoryLifecycle`
**及其全部方法逐字相同**，唯一差异是 rustfmt 换行风格 + **① 多出** `LifecycleAction`/`LifecycleConfig`。

- ① 是 ② 的**严格超集**。
- ② 独有内容仅为一段防误合注记（无代码增量）。
- 两侧各有活路消费：① 被 `crates/neotrix-types/.../bank/bank_impl/stats.rs` 的
  `apply_lifecycle_policy` + `core.rs::apply_tier_decay` 使用；② 被
  `neotrix-core/src/l1_action/nt_core_bank/bank/maintenance.rs` 的 `m.tier.promote()` 晋升循环、
  `mem.rs::ReasoningMemory.tier` 使用。
- ⇒ **合并形态 = ② 改为从 `neotrix-types` 重导出**，与本会话 `nt_registry` 上收同一手法。
- ⛔ 本会话**禁做**（§7）。**请 owner 裁决是否放行。**

### B 类 — 同名**不同构**，顶层矛盾：② vs ③ ⇒ **不可合**

矛盾比交接原文记的「顶层不同」更严重：**不是只有顶不同，末两级顺序整体颠倒**。

```
② L1 : Working → Episodic → Semantic   → Procedural(顶)
③ L5 : Working → Episodic → Procedural → Semantic  (顶, priority 3, ttl 0 永生)
                       ^^^^^^^^^^^^^^^ 两者互换
```

- 合则必改一侧活路行为：② 侧 `maintenance.rs` 晋升链终点会变；③ 侧 `priority`/`ttl` 排序会变。
- **保留语义对照（合则必守）**：
  - ② 侧：`promote()` = `W→E→S→P`，`P→None`（测试 `test_memory_tier_promote_*`，4 个）；
    `as_str()` 四串（`test_memory_tier_as_str`）。
  - ③ 侧：`ttl_secs()` = `W300 / E86400 / P604800 / S0`；`priority()` = `W0/E1/P2/S3`；
    存储分派 `persist` 按 4 桶写入（`Working/Episodic/Procedural/Semantic`）。
  - **任一侧被改动 ⇒ 对应测试必须同步改**，故这是**行为变更**而非重构。

### C 类 — 同名**完全不同构**：④⑤⑥ ⇒ 非合并对象，只需改名

三处都是 3 级、变体名各异、语义是「存储选址」或另一套时间尺度，与 A/B 的晋升梯**不同轴**。
⛔ **把它们拉进统一讨论是错配**（这正是 D-16「同一性三条件」要挡的）。
- ④ 尤其值得注意：**0 个单元测试**，是六处中唯一无测试护栏的。

## 4. 真实风险：字符串词汇表相同（跨梯静默污染）

①②③ 的字符串词汇表**完全相同**：`"working" / "episodic" / "semantic" / "procedural"`。
而 ③ 的 `MemoryOrchestrator::persist_entry` 正是以这 4 个字符串写入 KB：

```rust
let tier_str = match entry.tier { Working=>"working", Episodic=>"episodic",
                                  Procedural=>"procedural", Semantic=>"semantic" };
```

⇒ 一旦 KB 中的 tier 字符串被 A 类梯读回，**③ 的 Semantic（永生/最高优先）会被当成 ② 的
Semantic（rank 3/4，非顶）** 处理 —— **无类型报错、无测试拦截、语义静默降级**。
实测全仓**零枚举转换点**（无 `From`/`as`/跨梯 match），故当前**尚未发生**；此为潜在风险登记。

## 5. 请 owner 裁决的问题

1. **A 类是否放行合并**（② 重导出到 `neotrix-types`）？放行则本会话后即可执行，形态已验证安全。
2. **B 类如何处置**？三选一：(a) 维持分立 + 现状注记（现状）；(b) 改名消歧（如 L5 改 `RecallTier`，
   一次性消除同名）；(c) 统一阶梯语义（**属行为变更**，须走 §6 测试对照 + 迁移方案）。
3. **C 类是否统一改名**（④⑤⑥）？④ 零测试，建议随改名补最小护栏。
4. §4 的字符串边界是否需要**类型化**（A 类统一后从单一来源出串），以消除静默污染路径？

## 6. 复核命令（⛔ 别信本文档，信现场）

```bash
rg -n 'enum MemoryTier' neotrix-core/src crates              # 六处清单
diff <(sed -n '12,86p' neotrix-core/src/l1_action/nt_core_bank/tier.rs) \
     <(sed -n '5,31p;33,40p;143,182p' crates/neotrix-types/src/core/nt_core_bank/tier.rs)
rg -n 'tier.promote\(\)' neotrix-core/src                   # ② 侧活路晋升循环
rg -n 'persist_entry' neotrix-core/src/l5_cognition/nt_mind/foundation/memory_bank.rs
```

⚠️ **取证纪律提醒**：② 的消费者**不在** `l1_action::nt_core_bank::MemoryTier` 路径形式里
（`mem.rs`/`maintenance.rs` 走 `nt_core_bank::{…}` 组导入）。⛔ 只 grep 全路径会得出
「② 零消费者」的**错误结论**——本轮初稿即栽于此（R-SCAN-1b：grep 只找候选行，不下结论）。