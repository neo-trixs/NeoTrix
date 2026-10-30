# MAS 低延迟五大方向吸收（ABSORPTION-MAS-LATENCY-2026-10-13）

> 来源：外部前沿系统性梳理（2026-10-13 用户提供）：芯片乱序执行 /
> 数据库查询优化 / 动态路由引入 MAS。
> 吸收方式：逐条对照本仓已有机制，标注覆盖/缺口，缺口立后续任务。
> 合规：不删历史，出处保留；本仓已有机制不重造。

---

## 01 拓扑重构与关键路径优化（Critical Path Optimization）

**定律**：MAS 端到端时延由最长因果依赖链（Critical Path）决定。

### 本仓已有
- `nt_dispatch_routes.rs` — 并行任务调度（`parallel_task` / `CodeAnalyzer`）。
- `nt_dispatch_loop.rs` — 派发循环（防无限重试）。
- `nt_multi-agent/coordinator.rs` — `max_parallel` / `avg_parallelism` 并行协调器。

### 缺口
- ❌ 无 Critical Path 实测门（端到端时延由最长链决定，需度量而非猜测）。
- ❌ 无运行时自适应剪枝（LAMaS 范式：轻量 Controller 根据中间证据动态消除冗余交互）。
- ❌ 无异步管道化（上游初步结构即可触发下游预热）。

### 后续任务
- `execution_trace.rs` 加 `critical_path()`：从 Span 依赖图算最长链。
- `nt_dispatch_loop.rs` 加 `adaptive_pruning`：中间证据表明冗余时跳过后续节点。
- 管道化：上游输出 `Partial<Schema>` 时下游可启动预热，不等完整 JSON。

---

## 02 投机执行与乱序调度（Speculative Execution in MAS）

**范式**：借鉴 CPU Tomasulo 乱序执行——长耗时工具提前投机触发，写时复制沙盒隔离。

### 本仓已有
- `nt_local_model.rs` — 本地模型池探测（`pool_discovery`，轻量推理降级基础）。
- `nt_memory_architecture.rs` — `ManagerType` / `RetrieverType` 分档（异构节点基础）。

### 缺口
- ❌ 无投机工具调用（TomasuLLM 范式：编译/检索提前投机触发）。
- ❌ 无写时复制沙盒（CoW：推测结果隔离运行，主干验证通过后原子提交）。
- ❌ 无投机规划（Interactive Speculative Planning：主控推理时小模型并行猜分支）。
- ❌ 无零副作用回滚（投机失败不产生外部环境污染）。

### 后续任务
- `nt_orchestrator.rs` 加 `speculative_call`：长耗时工具提前投机，CoW 沙盒隔离。
- `nt_predict_loop.rs` 加 `speculative_branch`：小模型并行猜分支，预加载数据。
- 回滚：投机失败时 `checkpoint` 回滚，零副作用。

---

## 03 异构模型分级与级联路由（Model Cascading & Tiering）

**矩阵**：L1 语义路由（~200ms）/ L2 结构化提取（~300ms）/ L3 复杂推理（旗舰大模型）。

### 本仓已有
- `model_router.rs` — `ModelTier` / `preferred_tier` / `Fast tier`（Sol/Terra/Luna 分级）。
- `model_gateway.rs` — 模型网关（路由 + 降级）。
- `gate.rs` — 门控（成本/时延边界）。
- `nt_memory_architecture.rs` — `RetrieverType` / `EncoderType` 分档。

### 缺口
- ❌ 无动态偏好路由门（RouteLLM：依据 Query 难度阈值计算最优成本/时延边界）。
- ❌ 无级联路由门（L1→L2→L3 逐级升级，拒绝全链路杀鸡用牛刀）。
- ❌ 无 LPU 硬件加速（Cerebras/Groq 高吞吐轻量节点）。

### 后续任务
- `model_router.rs` 加 `difficulty_score`：Query 难度阈值计算，路由到最优 tier。
- 级联门：L1 失败/超时 → L2 → L3，逐级升级，避免全链路旗舰模型。
- 硬件加速：轻量中间节点采用 LPU（需硬件支持，软件层预留接口）。

---

## 04 上下文剪枝与 KV-Cache 复用（Context Engineering）

**要点**：规范化固定前缀最大化 KV-Cache 命中，TTFT 减少 80%+。

### 本仓已有
- `nt_memory_orchestrator.rs` — 三级记忆压缩（raw→compressed→abstraction）。
- `mind_modules.rs` — 心智模块（按职责裁切）。
- `gate.rs` — 门控（上下文边界）。

### 缺口
- ❌ 无提示词缓存对齐（System Prompt + Tools Schema 规范化固定前缀）。
- ❌ 无局部模式剪枝（禁止向单个 Agent 注入全量 Toolset，按职责动态裁切）。
- ❌ 无局部通信隔离（中间思考留本地，主干总线只传紧凑 Payload）。

### 后续任务
- `nt_capabilities.rs` 加 `prompt_alignment`：System Prompt + Tools Schema 规范化。
- 剪枝门：每 Agent 只注入其职责相关的 Toolset 子集，检测全量注入。
- `nt_memory_orchestrator.rs` 加 `local_bus`：中间思考留本地，主干只传 `compact_payload`。

---

## 05 事件网格与渐进式用户体感（Progressive UX & Event Mesh）

**协议**：流式断层突破（Partial JSON Parsing）+ 结构化事件总线（SSE / AG-UI）。

### 本仓已有
- `nt_event_bus.rs` — 事件总线行为消费（`CoreEvent` → brain/KB actions）。
- `nt_awareness.rs` — 感知处理。
- `nt_audit.rs` — 审计事件。

### 缺口
- ❌ 无流式断层突破（上游输出不必等完整 JSON 闭合，下游流式捕获字段状态）。
- ❌ 无 SSE / AG-UI 协议（`step_start` / `plan_updated` / `tool_call` 细粒度事件广播）。
- ❌ 无乐观 UI 渲染（多角色协同任务看板，"空白死等" → "协同进度可视化"）。

### 后续任务
- `nt_event_bus.rs` 加 `partial_json`：Partial JSON Parsing，上游初步结构即可触发下游。
- SSE 端点：`step_start` / `plan_updated` / `tool_call` 事件广播。
- 前端：乐观 UI 渲染，协同任务看板。

---

## 总结：覆盖度

| 方向 | 已有机制 | 缺口 | 优先级 |
|---|---|---|---|
| 01 关键路径 | 并行调度/协调器 | 临界路径度量/自适应剪枝/管道化 | P1 |
| 02 投机执行 | 本地模型池 | Tomasulo/CoW/投机规划/零副作用回滚 | P2 |
| 03 异构级联 | ModelTier/网关/门控 | 动态偏好/级联门/LPU | P1 |
| 04 上下文剪枝 | 三级压缩/模块裁切 | 提示词缓存/模式剪枝/局部隔离 | P2 |
| 05 事件网格 | 事件总线 | Partial JSON/SSE/乐观 UI | P1 |

P1 正确性/可观测性相关最急，P2 性能优化可排后。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
