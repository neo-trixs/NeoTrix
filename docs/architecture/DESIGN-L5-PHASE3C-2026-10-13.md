# Phase 3c 设计：nt_tui_app ALLOW 例外的收敛（DESIGN，非执行）

> **状态**：DESIGN ONLY —— 他窗 neobot 断裂阻断全量编译，任何 `nt_tui_app.rs`
> 改动当前**无法验证**。本篇只给方案，不动代码。
> **依据**：ADR-L5-CORE-MERGE-2026-10-13 §Phase 3 拆分表（3c 高风险最后）。

---

## 1. 现状（开码核实）

`neotrix-core/src/l1_action/nt_tui_app.rs:50-53`：

```rust
use crate::l5_cognition::nt_crystal_core::{ // ALLOW: …（13 次真驱动，非偶然引用）
    CrystalCore, NtInnerLoop, NtInnerLoopOutcome, NtTaskLoopConfig,
};
```

- 4 个符号，文件内 13 处使用（构造 `CrystalCore` 参数 + 驱动 `NtInnerLoop`）。
- 门豁免机制：`check-layer-deps.sh:78-86` 的 `ADJUDICATED-EXEMPT`
  （`rg -v 'ALLOW'`，**只认行尾同行写法**）—— 本行符合，故当前 PASS。
- facade **刻意不转出**引擎簇（`nt_action_facade.rs:39-42`）：
  「转出它们等于宣告『L1 驱动认知引擎』，这是一个**架构立场**，不是机械去重。」

## 2. 为什么 facade 方案被拒（已有裁决，不推翻）

2026-10-09 ADR + facade 注释已论证：
- 把 4 符号塞进 `nt_action_facade` = 用通用门面**稀释**架构立场，
  让「L1 何时依赖认知层」失去可读性。
- 把**定义**上移到 L1 = L5 反向依赖 L1，**用解环手段造环**（方向性错误）。
- 反方案（`run_tui_session` 搬进 ntcode bin）= 拖走 ~700 行零行为收益。

⇒ 以上三条仍然成立，**不重议**。

## 3. 合并带来的新选项：bridge 收敛（本篇方案）

合并改变了一个前提：`nt_l5_core_bridge` 已存在，且它的职责**正是**
「跨核引用的单一收敛点」（Phase 3a/3b 已建 `crystal_state` + `plugin_registry`）。

### 方案：在 bridge 建 `dialogue` 簇，只搬 `use` 行，不动 13 处使用点

```rust
// nt_l5_core_bridge.rs 新增：
pub mod dialogue {
    pub use crate::l5_cognition::nt_crystal_core::{
        CrystalCore, NtInnerLoop, NtInnerLoopOutcome, NtTaskLoopConfig,
    };
}
```

```rust
// nt_tui_app.rs 改 1 行：
use crate::l5_cognition::nt_l5_core_bridge::dialogue::{ // ALLOW: 合并收敛点，见 ADR-L5-CORE-MERGE §3c
    CrystalCore, NtInnerLoop, NtInnerLoopOutcome, NtTaskLoopConfig,
};
```

### 为什么这不是换汤不换药

| 维度 | 现状（直连 L5） | 方案（经 bridge） |
|---|---|---|
| 门豁免 | 行尾 ALLOW（例外） | 行尾 ALLOW（**收敛点**，理由不同） |
| 审计 | 13 处直引散在 L1→L5 | 1 条收敛边，`rg nt_l5_core_bridge::dialogue` 即全量 |
| Phase 4 | 删 `nt_crystal_core` 时要全仓找引用 | 只需改 bridge 一处 |
| facade 立场 | 未触碰（facade 仍不转出引擎簇） | 未触碰 |
| 定义位置 | 不动（仍在 L5） | 不动 |

关键区别：**例外 → 设计**。现在的 ALLOW 说「这是个合法例外」；
改完后的 ALLOW 说「这是合并收敛点」。前者是债务，后者是架构。

### 风险评估：低

- 改动面 = **1 行 import**。13 处使用点用的是裸名（`CrystalCore` 等），
  不含路径字面量 ⇒ 门只认 `use` 行，使用点零改动。
- 定义不动 ⇒ 零行为变化。验证 = `cargo check` + `cargo test --lib nt_tui_app`
  全绿即可（无需行为测试）。
- 可逆：改回去就是 1 行。

## 4. 执行前置条件（必须全满足，否则不动）

1. [ ] 他窗 neobot 修复提交，全树 `cargo check --all-targets` 绿
2. [ ] `nt_tui_app.rs` 10 分钟无人改动（`find -mmin -10`）
3. [ ] 执行后跑：`cargo check --all-targets` + `cargo test --lib nt_tui_app` +
       `check-layer-deps.sh --strict`（确认棘轮数不变：-1 行 +1 行）
4. [ ] 若门报 `FAIL: N new`，说明 bridge 路径被计为新违规 ⇒
       先确认 ALLOW 行尾写法符合门规则（`:85-86`），再 `--update-baseline`

## 5. 明确的非目标

- ❌ 不移动 4 符号的**定义**（仍在 `nt_crystal_core`）
- ❌ 不碰 `ntcode.rs` 的同类引用（另一个消费者，另行处理）
- ❌ 不碰 facade（它的「不转出引擎簇」立场保持）
- ❌ 不在这一步删 `nt_crystal_core` 任何代码（那是 Phase 4）

---

## 6. 与 neocli 的关系

`neocli run` 委派给 `ntcode`，而 `ntcode` 消费 `run_tui_session`
（与 `nt_tui_app` 同一入口）。Phase 3c 落地后，`neocli run` 的调用链
自动收敛到 bridge，无需 neocli 侧任何改动。
