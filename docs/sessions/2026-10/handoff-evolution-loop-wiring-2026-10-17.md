# 交接：`evolution_loop` 接线诊断（2026-10-17 17:30 实测）

> 面向：正在实施「跨节点统一进化建议系统」（commit `1ecc9578a`，openhands 窗口）的下一位接线者。
> 本文只存**判据 + 指针**：接线时照单修复后再声明 `pub mod`，不要跳过。

## 1. 现状（已由本窗口代为置为 parked）

`nt_core_self/` 下三处**未接线**实现，`mod.rs` 中**不得**声明为 `pub mod`（声明前必先修复 §2）：

| 路径 | 状态 |
|---|---|
| `evolution_loop/`（mod/nt_actor/nt_decider/nt_observer/nt_orient/nt_verifier） | 从未编译过（自 16:54 起一直未接线） |
| `nt_evaluation_engine.rs` | 未接线；被 `evolution_loop/nt_decider.rs:6` 引用 |
| `nt_evolution_scheduler.rs` | 未接线；被 `evolution_loop/nt_actor.rs:10` 引用 |

平面占位文件（`nt_decider.rs`/`nt_observer.rs`/`nt_orient.rs`/`nt_evolution_engine.rs`，
HEAD 里的 26 行占位）当前**保持声明**以维持 `cargo check` 绿。接线 = 删占位 + 改 `mod.rs` 声明/重导出到真实现。

## 2. 接线的已知拦路错误（2026-10-17 17:26 实测，声明三处 `pub mod` 后共 12 条）

已完整取证的前 10 条：

| # | 位置 | 错误 | 修法 |
|---|---|---|---|
| 1 | `nt_evolution_scheduler.rs:180` | `can't find derive macro Serialize/Deserialize` | 补 `use serde::{Deserialize, Serialize};` |
| 2 | `nt_evaluation_engine.rs:163` | `E0116: cannot define inherent impl for ScoreBreakdown`（类型在 `neotrix_types`） | 改为自由函数或扩展 trait |
| 3 | `nt_evaluation_engine.rs:128` | `ScoreBreakdown::automation_level_from_proposal` 不存在 | 随 #2 一起落地该关联函数 |
| 4 | `nt_evaluation_engine.rs:144` | 字段 `score_breakdown.automation_level` 不存在 | 改为经 #3 的调用 |
| 5 | `evolution_loop/nt_actor.rs:80` | `pool.update_execution_result` 不存在 | 给 `EvolutionProposalPool` 补方法 |
| 6 | `evolution_loop/nt_actor.rs:96` | 同上 | 同上 |
| 7 | `evolution_loop/nt_observer.rs:45` | `node_id.into()`：`&String → serde_json::Value` 无 From | `node_id.as_str().into()` |
| 8 | `evolution_loop/nt_observer.rs:47` | `pool.submit` 不存在 | 本窗口已补（见 §3），可复用 |
| 9 | `evolution_loop/nt_orient.rs:118` | `E0689: clamp on ambiguous {float}` | 标注类型，如 `let mut risk_adjustment: f64 = 0.0;` |
| 10 | 未定位（检查输出截断） | `E0382: borrow of moved value: id` ≥1 处 | 复跑 `cargo check` 取证 |

接线时复跑命令（先把三处 `pub mod` 声明加上）：

```sh
cargo check -p neotrix --lib 2>&1 | grep -E "^error" -A 8
```

## 3. 本窗口已做的修复（可复用，勿回退）

- `nt_evolution_feedback.rs:230`：`pool.proposals.get_mut(&id)`（Vec 无此 API）→ `.iter_mut().find(|p| p.id == feedback.proposal_id)`。
- `nt_evolution_feedback.rs:241`：`Some(actual_success > 0.5)`（bool 比较浮点）→ `Some(feedback.actual_success)`。
- `nt_unified_evolution.rs`：为 `EvolutionProposalPool` 补 `submit`（同 id 去重替换）/ `get`（按 id 查询）——对齐该文件测试与 `plan §5` 的消费面 API；`update_status`/`update_execution_result`/`pending_proposals` 仍缺，接线时补。
- `nt_evaluation_engine.rs:13`：补 `use serde::{Deserialize, Serialize};`（parked，影响随接线显现）。
- `evolution_loop/nt_decider.rs:6`：`evaluation_engine` → `nt_evaluation_engine`。
  ⚠️ 命名未决：commit message / plan §7 写 `evaluation_engine.rs`（无 `nt_` 前缀），但 AGENTS.md 与 plan §6 要求 `nt_` 前缀 + `check-naming.sh`。
  本窗口取 `nt_` 前缀（仓规优先）；若决定改名，全仓引用仅此 1 处 + `mod.rs` 声明。
- `nt_core_self/mod.rs`：`pub use nt_evolution_engine::{...EvaluationResult}` 与 `trace_evaluation::EvaluationResult` 同名冲突（E0252）→ 从扁平重导出中移除 EvaluationResult（两类型仍可经各自模块路径访问）。

## 4. 接线完成后

- 删掉 `mod.rs` 顶部的 parked ⚠️ 注释（本注释即指针来源）。
- 保留 `nt_evaluation_engine::EvaluationResult` **不**进入扁平重导出（同名冲突会复发）。
- `check-layer-deps.sh --strict` / `nt_lock_audit.py` 按仓规重跑。
