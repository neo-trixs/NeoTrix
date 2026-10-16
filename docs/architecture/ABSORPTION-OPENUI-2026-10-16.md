# ABSORPTION-OPENUI-2026-10-16：thesysdev/openui（Generative UI）单源熔炼

> 方法：NTS-B10 URL-only 熔炼（零克隆；README + raw 源码逐段 grounding，禁关键词猜）。
> 许可结论只认 raw 正文（`raw.githubusercontent.com/.../main/LICENSE` 全文实证）。

## 信号表

| 项 | 值 |
|---|---|
| 源 | `thesysdev/openui`（The Open Standard for Generative UI） |
| stars / forks / commits | 11.1k / 752 / 1,049（活跃） |
| 许可（raw） | **MIT**，Thesys Inc.（商用可用，逐字取用合规，须保留版权声明 —— 本次未取逐字代码，只取机制） |
| 语言/形态 | TS monorepo（pnpm）：`lang-core`（框架无关 parser/prompt）+ React/Vue/Svelte/Angular 运行时 + CLI |
| topics | generative-ui / ag-ui / agent / react / langchain / mastra |
| 判定 | **强化 ×2（已落地） + 设计 ×1 + 观察 ×1** |

## 取源（grounding 链）

1. README（webfetch）：OpenUI Lang（行式 `id = Comp(args)`，positional，67% token-）+
   组件库→系统提示生成 + 流式渲染 + Query/Mutation 数据流 + A2UI 互操作。
2. `packages/lang-core/package.json`（raw）：exports（`.`/`./cloud`）、peer `zod`、
   `sideEffects: false`。
3. `src/index.ts`（raw）：模块表（library / message / parser / runtime / validation）。
4. `src/parser/prompt.ts` 全文（raw）：`generateSystemPrompt({library, promptOptions})` —
   组件签名（Zod 序 positional）+ 语法规则 + `Final Verification` 自查清单 +
   流式 hoisting 规则 + edit-mode merge（同名=替换，补丁 1–10 行）+
   Query（读，默认值先行）/ Mutation（写，Action 触发）+ `renderToolsSection`
  （含 `CRITICAL: Use ONLY the tools listed` + 输出 schema 默认值提示）。
5. `src/parser/parser.ts` 全文（raw）：`createStreamParser` 水位线增量解析
   （completed 缓存 + pending 覆盖 + autoClose + `$` 尾抑制）；
   `ParseResult.meta{incomplete, unresolved, orphaned, errors}`；
   **流式中压住 parser errors 直到结束**（与我方 R-P“报 PASS 比报东西更危险”同构）；
   `compileSchema`（JSON Schema → 参数表）+ per-parse telemetry 钩子。

## 熔炼束（按我方节点归并）

### 强化 ① 规格是唯一的源 → 契约注册表补登记（已落地，本批提交）
- 对方机制：`library.toJSONSchema()` → `compileSchema` → parser 校验 + prompt 生成；
  供给（组件）与规格（签名）是同一物，不存在“摆上桌的没登记”。
- 我方缺口（实测）：`nt_http_engine::tool_schemas()` 18 手写字面量（实际供给）
  vs 注册表仅 DSH 对 + 插件 + MCP —— `CapabilityKind::Builtin` 文档写着
  bash/read/write 却零登记。两本账。
- 落地：`register_builtin_tool_contracts()`（15 静态工具逐字登记；
  description/input_schema 与字面量逐字一致；authority 统一 ControlledReplay，
  jail+策略门即受控环境，注释载明）+ `ensure_builtin_tool_contracts()`（进程包一次）
  + `tool_schemas()` 首行调用 + 覆盖门
  `tool_schemas_covered_by_contract_registry`（供给名 ⊆ 注册表 + 零 blocking 缺口 +
  bash 描述逐字对 + 变异自证：改名即红，已恢复）。
  除外：`capability_invoke`（描述内嵌实时市场 id，静态快照即撒谎）；
  dsh 对不动（已有登记，不覆盖）。
- 消费者（R-P79）：`gap_summaries` → 诊断装配 `contract_warnings`（生产面）；
  全量绿：lib 1112 passed。
- 后续 P2（未建票，先记）：由注册表**生成** tool JSON（当前仍是字面量供给 +
  注册表镜像；生成即单源，须配提示词 diff 门防模型面漂移）。

### 强化 ② 流式错误纪律 → 转录/审计既有纪律的外部印证（设计印证，零代码）
- 对方机制：`meta.errors` 流式中压住、结束时结算；`orphaned`（定义未被引用即孤儿）
  显式报告；未引用变量静默丢弃**并明说**。
- 我方同构：空回显不编造 assistant 行（chat_send）；跳过调用不进 evidence
  （NTH-A3）；取消路径三归属（审计行/steps/跳出）。判定：独立发明验证，
  记一笔，不动代码。

### 设计 ③ Query/Mutation 默认值先行 → 读面骨架注记（演化账本）
- 对方机制：Query 第三参默认值（先渲染后换真值）+ refresh 语义；Mutation 只由
  Action 触发；`FILTER WIRING RULE`（可见 filter 必进 Query args）。
- 我方现状：读面（diagnostics/convo/tasks）请求-响应，无默认值骨架；
  写面已有 Action 同构（审批 verdict）。
- 判定：S3/自研渲染器层的候选形态，先记账本，不建（无消费者：当前 Tauri 读面
  一次给全，无流式缺口； progressive render 需传输层配合，见下）。

### 观察 ④ A2UI 协议互操作 → 自有协议路线注记
- 对方有 A2UI v1.0 client（`packages/a2ui`）。我方路线是自有语义+协议层、
  租渲染器（GUI-OWN-FRAMEWORK-ROUTE）。判定：不采纳外部协议；
  若将来要对接 agent 生态，A2UI 是现成候选（注记出处，不展开）。

## 未取（诚实边界）
- 未取逐字 TS 代码（无必要：机制已化为 Rust 实现；且 MIT 要求保留声明，
  逐字取即引入声明义务 —— 零取零义务）。
- 未建平行模块（`nt_openui_*` 不存在；强化进 `nt_contract_registry` +
  `nt_http_engine` 现有函数）。
- 流式渐进渲染（spike-ui 首字 shelter）：需 Tauri 事件传输层，不在本批；
  已有 `on_delta` 引擎层回调（R4b），UI 侧 progressive render 是 P2 议题。
