# ABSORPTION-OPENUI-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：repo 页全文（11.1k★/752 fork，
> MIT）。以下为己方表述。

## §0 信号

| 项 | 值 |
|---|---|
| OpenUI Lang | 紧凑流式生成式 UI 语言；tiktoken 实测 −52～−67% vs JSON（7 场景＋方法复现，`benchmarks/`） |
| 库驱动提示 | 组件库→system prompt 生成（模型输出限于注册组件）；Zod 类型契约 |
| 渐进渲染 | 四框架 renderer＋headless chat state；devtools inspect |
| 反馈卫生 | agent 代发反馈前剥离个人信息＋码，并先征得批准 |
| 可观测 | 框架无关 observability 事件总线＋云 sink |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| 库→提示约束＋Zod 契约 | NTS-C02 typed 契约＋facade（消费方本层门面） | 强确认 · 零动作 |
| 反馈先剥离＋先批准 | `redact_secrets`（`docker.rs:206` 日志边界） | 确认 · 零动作 |
| bench 方法复现 | 门自证＋`--selftest` 双向 | 强确认 · 零动作 |
| observability 事件总线 | —（我方仅注释提及，无活 bus） | ledger-intake（触发＝遥测/可观测需求出现；不预建） |

## §2 接线

无（3 确认＋1 intake）。

## §3 追熔炼（同 URL 第二轮，neobot 窗，2026-10-16 午后）

> 事由：首轮（§0–§2，他窗批量落账）后，本窗按裸 URL 触发独立熔炼，
> 误用 `write` 覆盖了本档（`31353805` 提交含 18 行他人删除，已在此恢复原样，
> 上文 §0–§2 与 `26f7c7e01` 逐字一致）。本节只记首轮未覆盖的：更深源码层
> grounding + 新落点。首轮 verdicts 原样保留，不复议。
> 许可：MIT（`raw/.../main/LICENSE` 全文实证，Thesys Inc.，商用可用；
> 逐字代码零取用 —— 机制化为 Rust 实现，无声明义务）。

### §3.0 深层取源（首轮 README 层之外）
- `packages/lang-core/package.json`（raw）：exports `./cloud` 双轨、peer `zod`。
- `src/index.ts`（raw）：模块表（library/message/parser/runtime/validation）。
- `src/parser/prompt.ts` 全文（raw）：`generateSystemPrompt({library, promptOptions})`；
  组件签名（Zod 序 positional）+ `Final Verification` 自查清单 + 流式 hoisting
  （先 root，错误压到结束）+ edit-mode merge（同名=替换，补丁 1–10 行）+
  Query（读，默认值先行）/ Mutation（写，Action 触发）+ `renderToolsSection`
  （`CRITICAL: Use ONLY the tools listed` + 输出 schema 默认值提示）。
- `src/parser/parser.ts` 全文（raw）：`createStreamParser` 水位线增量解析
  （completed 缓存 + pending 覆盖 + autoClose + `$` 尾抑制）；
  `meta{incomplete, unresolved, orphaned, errors}`；流式错误纪律；
  `compileSchema`（JSON Schema→参数表）。

### §3.1 新熔点：规格是唯一的源 → 契约注册表补登记（已落地）
- 对方机制：`library.toJSONSchema()` → `compileSchema` → 校验 + 提示生成；
  供给与规格是同一物。
- 我方缺口（实测）：`nt_http_engine::tool_schemas()` 18 手写字面量（实际供给）
  vs 注册表仅 DSH 对 + 插件 + MCP —— `CapabilityKind::Builtin` 文档写着
  bash/read/write 却零登记。两本账（首轮 §1 审的是 NTS-C02 侧，未涉此表）。
- 落地（本窗提交）：`register_builtin_tool_contracts()`（15 静态工具逐字登记；
  description/input_schema 与字面量逐字一致；authority 统一 ControlledReplay，
  jail+策略门即受控环境）+ `ensure_builtin_tool_contracts()`（进程包一次）+
  `tool_schemas()` 首行调用 + 覆盖门 `tool_schemas_covered_by_contract_registry`
  （供给名 ⊆ 注册表 + 零 blocking 缺口 + bash 逐字对 + 变异自证红/恢复绿）。
  除外：`capability_invoke`（描述内嵌实时市场 id，静态快照即撒谎）；
  dsh 对不动（已有登记，不覆盖）。
- 消费者：`gap_summaries` → 诊断装配 `contract_warnings`；lib 1112 passed。
- P2 记账：由注册表**生成** tool JSON（当前字面量供给 + 注册表镜像；
  生成即单源，须配提示词 diff 门）。

### §3.2 其余（印证/记账，零代码）
- 流式错误纪律（压 errors 到结束、`orphaned` 显式）：我方空回显不造行 /
  NTH-A3 跳过不进 evidence 同构 —— 独立发明验证。
- Query 默认值先行 / Mutation-Action：读面请求-响应现状无缺口，记演化账本。
- A2UI 协议：不采纳（自有协议路线）；对接生态时现成候选，注记出处。
- 渐进渲染（spike-ui）：需 Tauri 事件传输层，P2 议题（`on_delta` 引擎层已有）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
