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
