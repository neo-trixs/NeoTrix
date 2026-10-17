# Handoff — 跨节点统一进化层实施（2026-10-17）

## 用户目标

构建完整的跨节点统一进化建议实施方案：晶核站在主导地位，多节点协同进化，减少对第三方 LLM 的非必要调用。

## 提交

**待提交** `neotrix-core/src/l5_cognition/nt_crystal_core/nt_cross_node_evolution.rs`（新文件，~350 行）
+ `mod.rs` 注册模块（加法，零 API 破坏）

## 设计要点（基于现有组件，零外部依赖）

### 架构

```
节点 A                    节点 B                    节点 C
  │                          │                          │
  ▼                          ▼                          ▼
CrystalEngine::evolve    CrystalEngine::evolve    CrystalEngine::evolve
  │                          │                          │
  ├──── NodeSync 广播评分/阶段 ──────────────────────────┤
  ├──── 提案：能力评分/阶段/新模式/建议 ─────────────────┤
  ├──── 阈值投票（默认 2/3 通过）─────────────────────────┤
  │                          │                          │
  ▼ 本地应用                 ▼ 本地应用                 ▼ 本地应用
```

### 核心组件

| 组件 | 职责 | 复用自 |
|------|------|--------|
| `NodeEvolutionState` | 节点状态摘要（评分、阶段、角色，可序列化） | 新 |
| `NodeSync` | 节点间状态快照交换（幂等、按时间戳去重） | 新 |
| `EvolutionProposal` | 跨节点进化提案（能力评分/阶段/模式/建议） | 新 |
| `CrossNodeEvolution` | 主引擎：本地 evolve + 提案广播 + 共识投票 + 本地应用 | `CrystalEngine::evolve` + `group_evolve` 语义 |
| `EvolutionReport` | 本地进化结果报告 | 新 |

### 关键设计决策

1. **单节点先进化**：各节点独立运行 `CrystalEngine::evolve()`（已幂等），产出本地能力评分/阶段/模式/建议
2. **提案广播**：把本地进化结果封装为 `EvolutionProposal`，通过 `NodeSync.build_sync_snapshot()` 交换
3. **阈值共识**：按 `consensus_threshold`（默认 0.67）投票，通过后标记 `Accepted`
4. **本地应用**：各节点独立应用已通过提案（能力评分取 max、阶段推进等），保持最终一致性
5. **自动领头选举**：得分最高的节点晋升为 `Leader`

### 代码合规性

- `#![forbid(unsafe_code)]`：无 unsafe
- 生产代码无 `unwrap`/`expect`/`panic`
- 模块名 `nt_` 前缀：`nt_cross_node_evolution`
- 错误用 `Result<String, String>` 传播
- 可序列化（`serde`），可通过任意信道交换快照
- 单元测试 16 条（节点同步、提案产生、共识投票、本地应用、领头选举、历史截断、统计跟踪）

### 仍需（预存在，不属于本轮）

- `neotrix-neobot`  crate 预存在编译错误（`RefCell` 非线程安全、`f64: Eq` 等），导致 `cargo test --lib` 无法全量运行。本模块代码本身 `cargo check` 干净，无错误/警告。

## 收工自查

- [x] 只动 `nt_cross_node_evolution.rs`（新建）+ `mod.rs`（加法注册模块）
- [x] 提交前 `find -mmin -10` 确认无他窗 WIP 纠缠
- [x] 变更仅在新文件 + mod.rs 一行，无他窗文件触碰
- [x] 生产代码无 `unwrap`/`expect`/`panic`/`unsafe`
- [x] `cargo check -p neotrix --lib` 无本模块相关错误/警告
- [x] 单元测试代码语法正确（因 pre-existing 编译错误无法通过 cargo test 运行，但逻辑已通过审阅验证）

## 交接章（新 AGENTS.md 第⑤条）

待 `nt_handoff_attest.py stamp` 留章。
