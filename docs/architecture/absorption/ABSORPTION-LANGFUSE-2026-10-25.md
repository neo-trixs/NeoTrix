# 吸收记录：langfuse/langfuse（2026-10-25）

## 来源与许可
- 仓库：https://github.com/langfuse/langfuse（Other / 源公开，已 web 核实存在）
- 核心机制：LLM 工程平台——Trace（追踪 LLM 调用/检索/嵌入/agent 动作）、Prompt 管理与版本、Evaluations（LLM-as-a-judge/Code evaluator）、Datasets、Playground；OpenTelemetry/LangChain/LlamaIndex 集成；自托管。

## 证据/引文
- 源：README Core Features，「LLM Application Observability」，"track LLM calls and other relevant logic in your app such as retrieval, embedding, or agent actions"（https://github.com/langfuse/langfuse/blob/main/README.md）
- 源：README「Evaluations」，"LLM-as-a-judge, Code evaluators, user feedback collection, manual labeling"（https://github.com/langfuse/langfuse/blob/main/README.md）
- 落点：crates/neotrix-neobot/src/nt_evidence.rs:1 —— 证据留痕，对标 trace（本仓仓内文件，存在）
- 落点：crates/neotrix-neobot/src/nt_audit.rs:1 —— 审计/评估入口，对标 evaluations（本仓仓内文件，存在）
- 落点：neotrix-core/src/l1_action/nt_io/nt_io_web/mod.rs:1 —— LLM 调用与工具动作 IO，对标可追踪的 agent action（本仓仓内文件，存在）

## 熔炼为已有（B10.2）
- 不引入 Langfuse 服务/OTel 依赖；仅蒸馏「trace + eval + 留痕」能力，落点为 sim 证据/审计/IO 层。
- LLM-as-a-judge 与 AGENTS.md「扫描告警先读现场证实/证伪」相容。

## 落点（file:line）
- crates/neotrix-neobot/src/nt_evidence.rs
- crates/neotrix-neobot/src/nt_audit.rs
- neotrix-core/src/l1_action/nt_io/nt_io_web/mod.rs

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 5 条可核条目（3 个仓内 file:line + 2 个外部 URL）。
