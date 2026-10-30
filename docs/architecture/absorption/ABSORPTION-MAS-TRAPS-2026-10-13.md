# MAS 六大陷阱吸收（ABSORPTION-MAS-TRAPS-2026-10-13）

> 来源：外部系统性梳理（2026-10-13 用户提供）。
> 吸收方式：逐条对照本仓已有机制，标注覆盖/缺口，缺口立后续任务。
> 合规：不删历史，出处保留；本仓已有机制不重造。

---

## 01 震荡死循环与推诿机制（Oscillation & Ping-Pong Loops）

**典型**：Agent A 打回给 B，B 又派回 A；Critic 持续吹毛求疵，Generator 永远改不完。

### 本仓已有
- `nt_neural_field.py:176` — 神经场 `hops: 4` 跳数上限（领域级预算）。
- `check-crystal-plugins.sh` G1/G3 — 内核禁引 `plugins::`、兼容层 `pub use` 单向（防结构回环）。
- `nt_core_panic_recovery.rs` — IMK 边界保护，panic 不跨信任边界传播。

### 缺口
- ❌ 无全局跳数预算门（单次会话最大流转次数）。
- ❌ 无单调进展检测（打回必须降级或终止）。
- ❌ 无状态哈希熔断（连续两轮输入/输出高度重合 → 降级）。

### 后续任务
- 立 `check-oscillation.sh`：扫描插件间调用链，检测环 + 跳数上限。
- 注册表加 `max_hops` 字段，缺省 8，超预算判红。

---

## 02 传话筒效应与幻觉共谋（Error Cascade & Collusion）

**典型**：Chinese Whispers 失真；后续节点默认前序前提真实，围绕假事实层层构建。

### 本仓已有
- `check-capability-manifests.sh` M1–M5 — index↔SKILL.md 双向一致性（防清单漂移）。
- `check-fake-signal.sh` — 检出「看起来在工作、实际与真实状态无关」的伪信号。
- `check-doc-claims.sh` — 文档断言与代码对账（防文档与实现脱节）。
- `nt_core_credit.rs` — 信用账本（`parent_id` 溯源）。

### 缺口
- ❌ 无结构化引用挂载（Doc ID / Chunk Ref），中间传递仍靠自然语言。
- ❌ 无逆向溯源检验（最终节点对关键事实做原始凭证溯源）。
- ❌ 无双盲校验（后续节点只看输入和结论，不看前序中间推导）。

### 后续任务
- `PluginRecord` 加 `source_refs: Vec<String>`（结构化引用），门校验非空。
- 关键路径加 `grounding_check`：最终节点输出前对关键事实做 `git grep` 溯源。

---

## 03 状态膨胀与上下文稀释（Context Bloat & Token Explosion）

**典型**：共享记忆无脑追加，Token 几何爆炸；Thought 混入 Prompt 致关键指令遗忘。

### 本仓已有
- `nt_core_span.rs` — 执行 Span（`parent_id` 关联），结构化追踪。
- `execution_trace.rs` — `span_id` / `end_span(success)` 生命周期管理。
- `check-agent-config.sh` — agent 配置回归门（frontmatter / index 一致性）。
- `nt_memory_orchestrator.rs` — 三级记忆压缩（raw→compressed→abstraction）。

### 缺口
- ❌ 无局部状态隔离门（中间过程留局部，只同步最终 Payload）。
- ❌ 无状态投射拦截器（每 Agent 接收前裁剪关注切片）。
- ❌ 无强制契约通信（自然语言聊天 vs Pydantic Schema / JSON）。

### 后续任务
- 立 `check-state-hygiene.sh`：扫描 `nt_memory_*` 模块，检测无脑 `push`/`extend` 模式。
- `PluginRecord` 加 `output_contract` 字段（已有 `output_contract` 在 SkillEntry，推广到插件）。

---

## 04 串行调用与延迟雪崩（Latency & Wall-Clock Bottlenecks）

**典型**：5 节点串行 30~60 秒卡死 UI；中间节点等上游完整输出才能启动。

### 本仓已有
- `nt-multi-agent/coordinator.rs` — `max_parallel` / `avg_parallelism` 并行协调器。
- `nt_memory_architecture.rs` — `ManagerType` / `RetrieverType` 分档（异构模型降级基础）。
- `nt_local_model.rs` — 本地模型池（`pool_discovery`，轻量推理降级）。

### 缺口
- ❌ 无 fan-out/fan-in 门（独立任务并行执行检测）。
- ❌ 无阶段性投机预览（Optimistic Updates，前端进度条）。
- ❌ 无异构模型路由门（路由/抽取/校验换小模型的策略检测）。

### 后续任务
- `coordinator.rs` 加 `fan_out` 检测：独立任务走 `join_all` 而非顺序 `await`。
- 前端加 `progressive_disclosure`：中间节点流式推送，不等完整输出。

---

## 05 溯源黑盒与归因困境（Credit Assignment Problem）

**典型**：最终失败分不清拆题错/工具错/Critic 没把关；相同输入不同运行路径不同。

### 本仓已有
- `nt_core_credit.rs` — 信用账本（`parent_id` 关联，信用传播）。
- `execution_trace.rs` — `span_id` / `parent_id` / `end_span(success)` 全链路追踪。
- `check-truth-surface.sh` — 未声明/不可达代码检测（死路径发现）。
- `nt_self_iterate.rs` — `RoundReport` / `NtSelfIterateReport` 迭代报告。

### 缺口
- ❌ 无全局 TraceId（每次触发生成，关联 SessionId）。
- ❌ 无确定性状态机测试（Mock State 独立单测）。
- ❌ 无轨迹回放（Checkpoint 回滚重试）。

### 后续任务
- `execution_trace.rs` 加 `trace_id: String`（全局唯一，跨 Span 关联）。
- 立 `check-traceability.sh`：扫描关键路径，检测有无 `span_id` 关联。
- `nt_core_credit.rs` 加 `replay` 模式：持久化 Checkpoint，支持回滚重试。

---

## 06 权限穿透与越权委派（Privilege Escalation & Delegation Risk）

**典型**：低权限 Agent 诱导高权限 Agent 执行破坏操作；网页抓取带回恶意代码污染后续决策。

### 本仓已有
- `nt_shield/guardrails.rs` — Guardrails 系统（Task/Agent 级验证）。
- `nt_security/mod.rs` — 安全扫描/环境管理/策略执行。
- `check-unwrap.sh` — 生产 unwrap/expect/panic 棘轮（防 panic 穿透）。
- `nt_payload_guard.rs` — Payload 判别层（HTML vs JSON、错误信封类型化）。
- `nt_core_guard_chain.rs` — 单调授权守卫链（只许降级不许回放）。

### 缺口
- ❌ 无最小权限门（工具权限绑定 Agent 粒度，敏感工具独立网关校验）。
- ❌ 无上下文污染隔离（外部未清洗内容强制沙盒块）。
- ❌ 无关键路径人机协同（不可逆操作强制中断等待人类授权）。

### 后续任务
- `guardrails.rs` 加 `tool_policy`：敏感工具（`rm`/`drop`/`send`）独立网关校验。
- 立 `check-privilege.sh`：扫描 `nt_shield`，检测敏感操作有无独立校验。
- `nt_payload_guard.rs` 加 `sandbox_block`：外部内容强制隔离，禁止作为指令执行。

---

## 总结：覆盖度

| 陷阱 | 已有机制 | 缺口 | 优先级 |
|---|---|---|---|
| 01 震荡 | 领域级跳数 | 全局预算/单调/熔断 | P1 |
| 02 传话筒 | 清单对账/伪信号 | 结构化引用/溯源/双盲 | P1 |
| 03 状态膨胀 | Span/压缩 | 隔离/投射/契约通信 | P2 |
| 04 延迟雪崩 | 并行协调器 | fan-out/预览/异构路由 | P2 |
| 05 溯源黑盒 | 信用账本/执行追踪 | TraceId/确定性/回放 | P1 |
| 06 权限穿透 | Guardrails/守卫链 | PoLP/沙盒/人机协同 | P0 |

P0 安全相关最急，P1 正确性相关次之，P2 性能相关可排后。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
