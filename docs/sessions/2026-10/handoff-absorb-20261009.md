# Handoff — 2026-10-09 外部吸收批次（8 源 · 2 强化）

> 收工自查按 `AGENTS.md` §8 模板填写。

## 1. 本会话做了什么

用户给 8 个 URL（cadcraft / fsearch / ohmygame / litebox / LittleBit /
Hyperagents / envharness / ReJev），要求**取源码深度分析技术逻辑**并
**完善迭代 NeoTrix 全域对应能力**。

流程：4 个并行 subagent 读真实源码（不是读 README 摘要）→ 1 个 explore
agent 拿 NeoTrix 侧的**消费点证据** → 只对 1 个源改代码。

## 2. 产出

| 项 | 位置 |
|---|---|
| 记录（8 源全表 + 许可 + 为何不做） | `docs/architecture/ABSORPTION-BATCH-2026-10-09-AGENT-HARNESS.md` |
| 强化 1 · 配对显著性 | `neotrix-core/src/l6_meta/nt_meta/nt_evolution_eval.rs` |
| 强化 2 · 语义泄漏键 | `crates/neotrix-audit/src/nt_identity.rs` |
| 提交 | `9e1a3efd`（6 files, +712/-3，已 `git log --stat` 归属自查确认无他窗文件） |

## 3. 验证（非「应该能过」）

| 门 | 值 |
|---|---|
| `cargo test -p neotrix --lib` | **13698 passed / 0 failed / 38 ignored** |
| `cargo test -p neotrix-audit` | **15 passed / 0 failed** |
| `nt_lock_audit.py neotrix-core/src` | rc=0，0 处（改 `.rs` 后重跑） |
| `check-feature-gates.sh --quick` | rc=0 PASS |
| `nt_mem_gate.sh` | OPEN |

⚠️ **中途被并发挡住 5 次**：`neotrix-neobot/src/nt_surface.rs` untracked 且
mtime 一直在动（10:55→10:57→11:01→11:04），报 E0425/E0063/E0308 三种不同错误
⇒ 他窗在写。**全程没碰它**。被挡期间改为 `rustc` 独立验算法 + 改做不依赖该
crate 的 audit，轮询到他窗收敛后补跑全量。详见记录 §6.3。

## 4. 收工自查

- **worktree 去向**：本会话**未开任何 worktree**。开工时 `nt_worktree_gate.sh check`
  报 4 个既有 worktree（`nt_p22` 1823M / `evo` 83M / `merge-b` 66M+3 脏 / `nt-v2` 81M），
  **均非我创建**，未动。
- **未提交改动去向**：本会话改的 6 个文件**已进 `9e1a3efd`**（用
  `git commit --only <显式路径>`，共享 index 下未用 `-A`）。
- **未提交改动（他窗）**：`crates/neotrix-neobot/src/nt_surface.rs` 仍是
  untracked，**归他窗所有，我未碰**。主树另有 50 处未提交改动，均非我造成，
  我未 `git add` 任何不属于我的路径。
- **prune/clean**：未执行。`nt_worktree_gate.sh check` 建议
  `clean`（target 累计 1753M ≥ 1024M，零风险可回收）——⛔ **我没执行**：
  当时有 7 个 cargo 在跑（含他窗），AGENTS.md §4.3 明禁「有 cargo 在跑时
  碰 target」。

## 5. 下一个窗口该做什么（按优先级）

1. **裁决 `l4_emotion/nt_memory/hybrid_retrieval/` 的死活**（5 模块，
   零生产消费者，且 `EntityIndex`/`FusionEngine` 与活路径同名不同物）。
   在此之前**任何检索侧改动都是加在死栈上**。
2. **裁决 `l6_meta/evolution/evolution_loop/` 的死活**（并行死实现，
   `SelfEvolver` 与 L5 同名两份）。死则删，别留。
3. `crates/nt-core-capability-tree/src/spine.rs` 的 `Spine` **零消费者** ——
   要么接线，要么删。
4. litebox 形态（marker trait + 关联类型 + `Unsupported` 变体）是**跨
   L0/L1/L3 的接口面改动**，须独立任务 + 序列化兼容验证。

## 6. 尚未吸收（有意留白）

- LittleBit：**CC BY-NC 4.0 ⇒ 非商用硬停（B10.4）**，本仓不复制任何实现。
- cluster bootstrap / 强约束解码 / 三路合并：见记录 §5，各有明确前置条件。

## 7. ⚠️ 下个窗口注意的并发陷阱

主树 + `.worktrees/merge-b` 有他窗在改 `neotrix-neobot`。起构建前跑
`nt_mem_gate.sh`，报 `free=8380` 时（本轮实测）**虽判 OPEN 但余量极小**，
当时另有 7 个 cargo 在跑。建议等其收敛再起 `--all-targets` 全量。