# handoff · 2026-10-09 · 外部四仓吸收（提交步）

> 窗口任务：取 4 个外部仓源码（`wanvfx/ProxyNodeHub` / `Human-Agent-Society/reef` /
> `superdesigndev/treg` / `google/adk-recipes`）深度分析技术逻辑，
> 据此完善 NeoTrix **全域**对应的能力。
> 入库记录：`docs/architecture/ABSORPTION-COMMIT-GATE-2026-10-09.md`（NTS-B10 格式）

---

## 1. 收工自查（AGENTS.md §1 必填三项）

### ① worktree 去向
**本会话未创建任何 worktree。** `nt_worktree_gate.sh check` → **rc=0**。
报出的 5 个 worktree / 2 个带未提交改动的（`.worktrees/merge-b`、`.worktrees/verify-0910`）
**不是本会话产物**，且门明确提示「近 3h 有 .rs 改动 ⇒ 他窗在用，勿删」⇒ **本会话未动它们**。

### ② 未提交改动去哪（本会话的 5 个文件）
主树共 **68 处**未提交，**其中 63 处属他窗**，本会话只碰这 5 个：

```
 M neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/loop_impl/pursue.rs
 M neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/mod.rs
 M neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/tracker.rs
?? neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/commit_gate.rs   (新增 874 行)
?? docs/architecture/ABSORPTION-COMMIT-GATE-2026-10-09.md                             (新增)
```

**处置：未提交**（用户未要求提交；且共享 index 下提交须 `git commit --only <显式路径>`）。
⇒ **下一窗口若要收掉**：
```sh
git commit --only \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/commit_gate.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/loop_impl/pursue.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/mod.rs \
  neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/tracker.rs \
  docs/architecture/ABSORPTION-COMMIT-GATE-2026-10-09.md \
  -m "feat(evolution): 目标循环提交门 — 三态决议 + 证据归属 + 回滚"
```
⛔ **禁 `git add -A`**（共享 index，会扫进他窗 63 处改动）。

### ③ 是否弃用
**不弃用。** 已编译通过 + 13,718 测试全绿 + 门记录齐（见 §3），是可直接合入的增量。

---

## 2. 做了什么（一段话）

从四仓里熔炼出**一个**机制族 —— **自我改进的「提交」步**（reef 的 Serve→Observe→Grow→**Commit**）
—— 落成新模块 `goal_loop/commit_gate.rs`，并**接进生产活路径**
`GoalLoop::pursue_iteration`：此前该函数**从不回滚**一次让能力倒退的迭代
（`pursue.rs` 全函数无 snapshot/restore，只把 `stalled_count` 加一）。
现在有：三态决议（Accepted / Held / Rejected）、证据归属账本（同一份吸收只被计入一轮）、
CAS 头推进、幂等重放 + 请求指纹不符响亮拒绝、`CommitPolicy` 策略即数据。

---

## 3. 门记录（带核实时间，R-SCAN-3）

| 门 | 命令 | 结果 | 时间 |
|---|---|---|---|
| 编译 | `cargo check -p neotrix --lib` | **RC=0**，error 0（首轮曾有 3 条，已修，见记录 §3） | 2026-10-09 |
| 新模块单测 | `cargo test -p neotrix --lib commit_gate` | **20 passed / 0 failed** | 2026-10-09 |
| 全量 lib | `cargo test -p neotrix --lib` | **13,718 passed / 0 failed / 38 ignored** | 2026-10-09 |
| 死锁 | `python3 scripts/ops/nt_lock_audit.py neotrix-core/src` | **0 处**，rc=0 | 2026-10-09 |
| 层依赖 | `bash scripts/check-layer-deps.sh --strict` | **PASS 0 new**，13 known（与 AGENTS.md 记载基线一致） | 2026-10-09 |
| worktree | `sh scripts/ops/nt_worktree_gate.sh check` | rc=0 | 2026-10-09 |
| 内存 | `sh scripts/ops/nt_mem_gate.sh` | OPEN（avail 462029） | 2026-10-09 会话开始 |

**未跑**：`check-feature-gates.sh`（本会话**未改任何 feature 门控的 `mod`、未改
`Cargo.toml` features**，按 AGENTS.md §4.1 的触发条件不需要；且 8 次 cargo check
与他窗 5 个并发 cargo 会互抢构建锁）。

---

## 4. 下一窗口的三条注意事项

1. **⛔ 别把提交步接到 `l6_meta::evolution::evolution_loop::EvolutionLoop`。**
   它是**同名但零生产消费者**的死路径（台账已错过 3 次，本轮第 4 次）。
   活路径只有 `l5_cognition::nt_mind::evolution::goal_loop` 与 `nt_io_neocodex`。
2. **`commit()` 刻意不用 `score_before` 作 CAS 基准**（脑内注释 + 回归测试
   `external_brain_mutation_between_rounds_does_not_wedge_the_gate`）。
   大脑是全局共享可变状态；改回 `score_before` 会让门**静默永久失效**。
3. **本会话全程与其他窗口的 cargo 抢锁**：三次构建各等 4–9 分钟。
   下次考虑先写完全部代码再一次性构建（本次即如此做）。

---

## 5. 留给下一批的缺口（**发现但未实现**，勿当已完成）

详见记录 §5。优先级最高的一条：

> **CI 影响面映射器** —— adk-recipes `tools/affected_recipes.py:60-100`
> （纯字符串 `路径 → 属主`，`--filter-existing`，把 `git diff --name-only`
> 翻成「只需重跑的子集」）。【实测】我方 `scripts/ops/` 下无同类映射器，
> 40 个门目前全量跑。

另两条：外部源多因子评分器的「信号接入层」、搜索未命中账本（treg `SearchMiss`）。