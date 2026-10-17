# Handoff — L5 双核心合并 Phase 0（2026-10-13）

## 0. 触发

用户裁决「合并」两个 L5 核心（`nt_crystal_core` + `nt_mind`）。

## 1. 核实改变了策略（重要）

派研究子代理摸重叠 → 主代理开码复核，**子代理两条关键断言被证伪**：

| 子代理断言 | 核实结果 |
|---|---|
| `l5_cognition/mod.rs` 有 `pub mod n;` 别名 | ❌ 实际是 `pub mod nt_core;` / `pub mod nt_mind;` |
| 6 个「真重复」类型 | ❌ `rg` 证实它们**不在同一文件**，是同名异物 |

精确核对两棵子树的 `pub struct/enum/trait/type` 名（Python 脚本求交集）：
**16 个同名类型**。逐个看路径与用途后：

- **13 个同名异物**（`Chunk`=图块vs地图块、`Episode`=经验vs游戏框架、
  `RateLimiter`=仲裁限流vs目标循环限流、`Trend`=保留趋势vs分析趋势…）
- **1 个可别名**（`MemoryOrchestrator`：crystal 侧零消费者 ⇒ mind 为 canonical）
- **2 个待逐字段比较**（`GraphEdge`/`GraphNode`：通用图类型）

⇒ **同名 ≠ 重复**。直接搬运会静默合并两种语义，比「两个核心」更难排查。

## 2. 本次做完的（Phase 0）

| 文件 | 行 | 职责 |
|---|---|---|
| `l5_cognition/nt_l5_core_bridge.rs` | 229 | 合并边界：16 同名项登记表 + 逐项裁决 + 兼容别名层 |
| `l5_cognition/mod.rs` | +3 | 注册 bridge 模块 |
| `docs/architecture/ADR-L5-CORE-MERGE-2026-10-13.md` | 67 | 分阶段方案（Phase 0-4） |

**纯增量、零破坏**：不搬码、不改消费者、不删任何东西。

顺带修掉自己上一轮引入的 unused import（`ContextReadout` 移到 `#[cfg(test)]`）。

## 3. 分阶段方案（ADR 摘要）

| Phase | 内容 | 状态 |
|---|---|---|
| 0 | 建边界 + 登记 16 同名项 | ✅ **完成** |
| 1 | 逐字段比较 `GraphEdge`/`GraphNode` | ⬜ |
| 2 | `MemoryOrchestrator` 做 `pub type` 别名 | ⬜ |
| 3 | crystal_core 12 消费者迁移到 mind | ⬜ |
| 4 | 删死代码 | ⬜ |

## 4. 验证

| 项 | 结果 |
|---|---|
| `cargo check --all-targets` | **0 error** |
| `cargo test --lib nt_l5_core_bridge` | **9 passed** |
| `check-layer-deps.sh --strict` | **PASS**（0 violation） |
| clippy 三 lint | 我的文件 **0 命中** |
| pre-commit 命名门 | 0 新增违规 |

## 5. 提交

| commit | 内容 |
|---|---|
| `532bf0197` | 4 文件 / +441 −2（bridge + ADR + mod.rs + truncate 修复） |

`git show --stat` 自查：**只含我的文件，零他窗文件**。

## 6. 下一步（Phase 1）

逐字段比较 `GraphEdge`/`GraphNode`：
- 读 `plugins/nt_knowledge_graph.rs` 与 `nt_mind/graph_types.rs` 的两个定义
- 比字段集与方法集 ⇒ 判「可合并 / 保持分离 / 需适配」
- 产出：ADR 更新或别名裁决

⚠️ 改任何消费者前都要跑 `cargo check --all-targets` ——
两核心合计 155K 行，签名变化是大 blast radius。

## 7. 收工自查

- [x] `nt_worktree_gate.sh check` 已跑（`/private/tmp/nt_wt8` 非本会话所开）
- [x] 本会话**未开任何 worktree**
- [x] 本 handoff 已写
- [x] 本会话我的文件 **0 未提交**（评审文档更新待提交）
- [x] 全程未碰他窗活跃文件
