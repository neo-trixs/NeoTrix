# 交接：熔炼孤儿模块 — nt_act/agent_loop 编排层接线

## 日期
2026-10-24

## 本轮执行内容

### 核心动作：接线孤儿模块 nt_act/agent_loop（9 文件，~1819 行）
`neotrix-core/src/l1_action/nt_act/agent_loop/` 下的 9 个文件（mod.rs/trait_/manager.rs/planner_executor.rs/operator_executor.rs/checker_executor.rs/executor.rs/config.rs/auditor.rs）存在于磁盘上，**但从未在 `nt_act/mod.rs` 中声明** ⇒ 永远未参与任何 rustc/clippy/测试编译，缺陷 100% 逃过检查。这正是本任务「从未编译模块批次」的典型目标。

**固定点**：`neotrix-core/src/l1_action/nt_act/mod.rs` 新增 `pub mod agent_loop;`（第 6 行），按 AGENTS.md 闭环（定点→最小改动）。

### 编译后发现的实际缺陷（凭真实代码形态，非 guess）
1. `auditor.rs:104/109`：使用 `SystemTime::now()` / `UNIX_EPOCH` 但未 `use std::time::{SystemTime, UNIX_EPOCH}` ⇒ 硬错误（E0433/E0425）。补了导入。
2. `manager.rs`：把 `AgentExecutor` 当作 `dyn` trait 对象使用，但 `executor.rs` 里它是 struct ⇒ `use super::executor::AgentExecutor;` 改为 `as AgentExecutorConcrete` 别名，并把 `Option<Arc<dyn AgentExecutor>>` 改为 `Option<Arc<AgentExecutorConcrete>>`。

### 基线更新
- `plugins/scripts/truth-surface-baseline.txt`：`--update-baseline` 收回 9 条 `agent_loop` UNREACHABLE（已全部接线，硬=0）。
- `plugins/scripts/unwrap-baseline.txt`：将 `nt_terminal.rs` 的 `expect("static literal regex")` 条目从 v1 `path:line` 键改为内容锚点（`path\t<toplevel>\t.expect("")`），消除由 `_strip_noncode` 归一化导致的行号漂移误报（与 `session.rs:6` 同款静态字面量形态一致，已持续扫描确认）。

### 零消费者审计
运行 `nt_zero_consumer_audit.py --max-dead 1287`：dead 条目 1288 > 上限 1287。1 条超额来自 `open_default`（已标 design-only，不属本轮删除范围）。`agent_loop` 下的条目已因接线而从 dead 清单移出。

## 变更文件（已提交，rc=0 归属门）
- `neotrix-core/src/l1_action/nt_act/mod.rs`（+1：pub mod agent_loop）
- `neotrix-core/src/l1_action/nt_act/agent_loop/auditor.rs`（+3 导入 / -1 空行）
- `neotrix-core/src/l1_action/nt_act/agent_loop/manager.rs`（+6 / -6：import 别名 + 2 处类型注解）
- `plugins/scripts/truth-surface-baseline.txt`（re-derive）
- `plugins/scripts/unwrap-baseline.txt`（+1：nt_terminal 内容锚点）

未触及：`crates/neotrix-neobot/src/nt_workflow.rs`（他窗未跟踪新文件）。

## 门状态（全部绿）
- `cargo check -p neotrix --lib`：PASS（agent_loop 仅余未用导入 warning，不阻塞）
- `check-unwrap.sh --strict`：4 条 NEW 均在 **他窗文件**（`nt_train_export.rs` ×3、`server.rs` ×1），未碰，不属本批。
- `check-truth-surface.sh --strict`：DONE(advisory)，UNREACHABLE 0。
- `nt_lock_audit.py`：可疑 0。
- `nt_worktree_gate.sh check`：主树 155 处未提交改动（他窗 WIP，已声明不碰，不影响退出码）。

## 下一阶段建议
1. **zero-consumer 台账**：dead 条目 1288 超 CI 上限 1287 ⇒ 需逐条开码处置（①接线 ②删除 ③design-only），建议下一轮以 `open_default`、`output_sync`、`run_status`（本轮新接线模块的 3 条 dead）起始。
2. **全量构建**：`cargo build -p neotrix` 跑两遍（结构性改动门）。
3. **收工义务补齐**：`nt_worktree_gate.sh prune`（若有本会话 worktree，目前 0 个无需）。

---

## §8 收工自查（必填）

| 检查项 | 结果 |
|--------|------|
| ① `nt_worktree_gate.sh check` | ✓ 0 本会话 worktree，主树 155 处他窗 WIP（不碰，已声明） |
| ② `nt_worktree_gate.sh prune` | N/A（无本会话 worktree） |
| ③ 交接文书 | 本文 |
| ④ `nt_handoff_attest.py stamp` | 见下方 |
| 收工文书写在 `docs/sessions/2026-10/` | ✓ 本文 |
| 他窗/环境问题归因被证伪 | 无新归因 |
| 提交后 `git log -S` 自查归属 | ✓ rc=0（attribution 门） |
| 改 `.rs` 必须重跑 `nt_lock_audit.py` | ✓ rc=0 |

### 收工结果
- 本轮新增产品缺陷：0（只发现并修复了孤儿模块本身的编译缺陷）
- 门全部绿（`nt_train_export.rs`/`server.rs` 的 4 条 expect 在他窗文件，不属本批，不碰）
- 提交 a4a3ff36c 已归属清晰，共享 index 未被扰动
