# 跨节点统一进化建议系统 — 实施方案

> 基于 NeoTrix `l6_meta/nt_core_self/` 统一进化建议池，整合 `l6_meta/evolution/` 五阶段闭环与能力树星座机制，形成跨节点（core / neobot / 前端 / 数据库 / MCP / 外部系统）统一的进化建议提交、评估、调度、执行、验证闭环。
>
> 遵循 NeoTrix 开发流程：`#![forbid(unsafe_code)]`、`nt_` 模块前缀、`layer-map.json` 层归属、消费方 facade 通道、`check-layer-deps.sh --strict` 棘轮、新门 `--selftest` 合成夹具、R-P16 重读落盘。

---

## 1. 现状与问题

### 1.1 两套并行进化体系

| 维度 | 系统 A: `l6_meta/nt_core_self/` | 系统 B: `l6_meta/evolution/` |
|------|-------------------------------|----------------------------|
| 职责 | 建议提交→评分→调度→反馈闭环 | observe→orient→decide→act→verify 五阶段闭环 + 能力树 C0-C6 |
| 核心模型 | `UnifiedEvolutionProposal` + `EvolutionProposalPool` | `SystemState` + `CycleResult` + `EvolutionPlan` (C1→C2 晋升) |
| 评分 | 5维度 (impact/cost/risk/dependency/urgency) + 权重可配置 | `net_score` + `ScoreContribution` + `ScoreBinGuard` |
| 执行 | `EvolutionScheduler` (优先级队列+依赖+并发) | `loop_runner` + `self_evolver` + `verifier` |
| 来源 | 6 种适配器 (KB缺陷/会话反模式/技能/UI/治理/外部吸收) | 知识吸收器 (R-P119) + 人工审批 + 背景循环 |
| 状态 | 较新，模型完善，但缺闭环执行与跨节点接入 | 执行侧能力强，但与建议池隔离，无统一调度 |

### 1.2 问题
1. **并行体系**：两套进化模块互不连通，建议池中的提案无法进入五阶段闭环执行。
2. **无跨节点接入**：`evolution_sources.rs` 仅适配内部 Rust 信号，外部节点 (neobot/前端/MCP) 无法提交建议。
3. **无统一 facade**：`mod.rs` 未暴露闭环与星座能力，外部消费方难以发现。
4. **重复建设**：`ScoreBreakdown` (系统 A) 与 `ScoreContribution`/`ScoreBinGuard` (系统 B) 职责重叠。

---

## 2. 目标架构

以 `l6_meta/nt_core_self/` 为统一进化建议系统主体，整合系统 B 的闭环执行与星座晋升能力。

```
l6_meta/nt_core_self/                         # 统一进化建议系统（L6 meta）
├── mod.rs                                    # 统一 facade，导出所有模块
├── unified_evolution.rs                      # 建议数据模型 + 池 (已存在)
├── evolution_scheduler.rs                    # 调度器 (已存在)
├── evaluation_engine.rs                      # 评估引擎 (已存在)
├── evolution_feedback.rs                     # 反馈闭环 (已存在)
├── evolution_sources.rs                      # 来源适配器 (已存在)
├── evolution_analysis.rs                     # KB 健康分析 (已存在)
├── evolution_loop/                           # [新增] 五阶段闭环 (from l6_meta/evolution/)
│   ├── mod.rs
│   ├── observer.rs                           # Observe: 观察各节点信号，汇入建议池
│   ├── orient.rs                             # Orient: 分析上下文，标记依赖/风险
│   ├── decider.rs                            # Decide: 基于评分确定执行/审批/拒绝
│   ├── actor.rs                              # Act: 跨节点执行器，分发到 node_adapter
│   └── verifier.rs                           # Verify: net_score + ScoreContribution + ScoreBinGuard (from evolution/verifier.rs)
├── capability_constellation.rs               # [新增] 能力树星座层级 C0-C6 (from evolution/self_evolver.rs)
├── node_adapter.rs                           # [新增] 跨节点适配器 trait + core/neobot/前端/MCP 示例
├── human_approval.rs                         # [新增] 人工审批工作流 (from evolution/nt_act_human_approval.rs)
├── background_loop_manager.rs                # [新增] 意识后台循环 (from evolution/nt_mind_background_loop_manager.rs)
└── seal/                                     # [已存在] 封印/归档目录

l6_meta/evolution/                            # [废弃重定向] mod.rs 作为 facade 指向 nt_core_self
```

### 2.1 跨节点接入点

每个节点实现 `EvolutionNodeAdapter` trait（在 `node_adapter.rs`）：

```rust
pub trait EvolutionNodeAdapter: Send + Sync {
    fn node_id(&self) -> &str;
    fn collect_signals(&self) -> Vec<UnifiedEvolutionProposal>;   // 本地信号→建议
    fn execute_proposal(&self, proposal: &UnifiedEvolutionProposal) -> ExecutionResult; // 执行
    fn verify_result(&self, result: &ExecutionResult) -> bool;    // 验证
}
```

内置适配器：
- `CoreNodeAdapter` — neotrix-core (KB缺陷/会话反模式/治理告警)
- `NeobotNodeAdapter` — neotrix-neobot (技能建议/UI模式)
- `FrontendNodeAdapter` — 前端 (UI覆盖率/交互反模式)
- `McpNodeAdapter` — MCP (工具调用失败/权限告警)
- `ExternalAbsorptionAdapter` — 外部吸收 (paper/代码仓库吸收)

### 2.2 五阶段闭环映射

| 阶段 | 模块 | 输入 | 输出 |
|------|------|------|------|
| Observe | `observer.rs` | 各 node_adapter 信号 | `Vec<UnifiedEvolutionProposal>` 提交到池 |
| Orient | `orient.rs` | 池中 New 建议 | 标记 affected_modules/依赖/风险等级 |
| Decide | `decider.rs` + `evaluation_engine.rs` | 评分结果 | `EvaluationAction` (AutoExecute/ManualReview/AutoReject/NeedsMoreInfo) |
| Act | `actor.rs` + `node_adapter.rs` | 已调度建议 | 分发到对应节点执行，记录 `ExecutionResult` |
| Verify | `verifier.rs` + `evolution_feedback.rs` | 执行结果 | `net_score` 改进/回归，更新来源信誉度与权重 |

---

## 3. 实施阶段

### Phase 1: 目录重构 + 模块迁移 + facade 重定向
- 新建 `evolution_loop/mod.rs` + `observer.rs` + `orient.rs` + `decider.rs` + `actor.rs` + `verifier.rs`
- 新建 `capability_constellation.rs`、`node_adapter.rs`、`human_approval.rs`、`background_loop_manager.rs`
- `l6_meta/evolution/mod.rs` 改为 `pub use crate::l6_meta::nt_core_self::*;` 重定向 facade
- `nt_core_self/mod.rs` 新增 `pub mod` + `pub use` 所有新模块
- 判据：`cargo check -p neotrix-core --lib` 通过，`check-layer-deps.sh --strict` 零新增违规

### Phase 2: 跨节点适配器层
- `node_adapter.rs` 定义 `EvolutionNodeAdapter` trait + 5 个内置适配器
- `observer.rs` 实现 `observe()` 遍历所有适配器，收集信号，调用 `EvolutionProposalPool::submit()`
- 判据：每个适配器有 `--selftest` 合成夹具，证明信号→建议转换正确

### Phase 3: 闭环执行层
- `decider.rs` 集成 `EvaluationEngine`，按评分阈值决定动作
- `actor.rs` 集成 `EvolutionScheduler`，按分数降序调度，分发到 `node_adapter.execute_proposal()`
- `verifier.rs` 集成 `net_score` + `ScoreContribution` + `ScoreBinGuard`，产生 `VerificationResult`
- 判据：五阶段闭环 end-to-end 单测通过

### Phase 4: 能力树星座晋升
- `capability_constellation.rs` 实现 C0(编译)→C1(单测)→C2(集成)→C3(基准)→C4(主流)→C5(自愈)→C6(自主)
- `SelfEvolver::evolve()` 生成 `EvolutionPlan` (promotions/demotions/new_modules)
- 判据：晋升/降级逻辑单测通过，与建议池状态解耦

### Phase 5: 验证与棘轮
- `cargo test -p neotrix-core --lib` 全部通过
- `check-layer-deps.sh --strict`：`PASS 0 new`（棘轮不允许新增违规）
- `nt_lock_audit.py` 重跑（改 `.rs` 后必须）
- R-P16：重读所有新增/修改 `.rs` 文件

---

## 4. 关键设计决策

### 4.1 为什么以 `nt_core_self/` 为主体？
- 数据模型 (`UnifiedEvolutionProposal` + `ScoreBreakdown`) 已是最完整的单一事实源。
- 已有 6 种来源适配器，只需增加 `node_adapter` 即可跨节点。
- `EvolutionProposalPool` 已支持去重、状态机、执行结果记录，与闭环 Verify 天然对接。

### 4.2 系统 B 如何整合，不删除？
- `l6_meta/evolution/mod.rs` 改为 facade 重定向，不删除文件，避免破坏现有消费者。
- `evolution_loop/verifier.rs` 的 `ScoreContribution`/`ScoreBinGuard` 并入 `nt_core_self/evolution_loop/verifier.rs`，丰富系统 A 的 Verify 阶段。
- `self_evolver.rs` 的星座 C0-C6 并入 `capability_constellation.rs`，与建议池状态解耦（独立维度）。

### 4.3 新门证明 (`--selftest`)
每个新模块必须包含 `#[cfg(test)]` 合成夹具，覆盖：
- 正态：合法信号→合法建议→正确评分→正确状态流转
- 死态：低分建议被 AutoReject；依赖未满足时不调度；权重归一化后总和=1.0

---

## 5. 跨节点消费示例

```rust
// neobot 节点提交 UI 覆盖率过低的建议
let adapter = NeobotNodeAdapter::new();
for proposal in adapter.collect_signals() {
    pool.submit(proposal);
}
// 闭环主驱动
loop {
    let pool_snapshot = pool.pending_proposals();
    for p in pool_snapshot {
        let eval = engine.evaluate(p);
        match eval.action {
            EvaluationAction::AutoExecute => scheduler.add_proposal(p.clone()),
            EvaluationAction::ManualReview => { /* 提交人工审批队列 */ }
            EvaluationAction::AutoReject => pool.update_status(&p.id, ProposalStatus::AutoRejected),
            EvaluationAction::NeedsMoreInfo => { /* 标记待补充证据 */ }
        }
    }
    // 执行就绪的建议
    while let Some(proposal) = scheduler.next_ready() {
        let node = find_adapter(&proposal.affected_modules[0]);
        let result = node.execute_proposal(&proposal);
        let ok = node.verify_result(&result);
        feedback.record_execution(&proposal.id, proposal.source, proposal.proposal_type, p.score, &result);
        pool.update_execution_result(&proposal.id, result);
    }
    std::thread::sleep(Duration::from_secs(60));
}
```

---

## 6. 棘轮与合规

| 检查项 | 工具 | 合规标准 |
|--------|------|----------|
| 无 unsafe | `#![forbid(unsafe_code)]` | 每个新 `.rs` 顶部必须有 |
| 层归属 | `layer-map.json` | 新模块均在 `l6_meta/`，role=`primary` |
| 模块命名 | `nt_` 前缀 | `nt_evolution_loop`、`nt_node_adapter` 等 |
| 跨层引用 | 消费方 facade | L6 内部引用直接；跨层走消费方层 facade |
| 棘轮 | `check-layer-deps.sh --strict` | `PASS 0 new` |
| 锁审计 | `nt_lock_audit.py` | 改 `.rs` 后必须重跑 |
| 新门证明 | `--selftest` 合成夹具 | 正态+死态都必须判对 |

---

## 7. 后续

- 本方案实施完成后，`l6_meta/evolution/` 作为历史 facade 保留，不再新增功能。
- 所有新的进化建议来源，统一通过 `node_adapter.rs` 的 `EvolutionNodeAdapter` 接入。
- 能力树星座晋升 (C0→C6) 与建议池评分 (0.0-1.0) 为两个独立维度，分别由 `capability_constellation.rs` 和 `evaluation_engine.rs` 管控。
