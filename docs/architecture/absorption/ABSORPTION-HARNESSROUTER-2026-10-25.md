# 吸收记录：HarnessRouter/harnessrouter（2026-10-25）

## 来源与许可
- 仓库：https://github.com/HarnessRouter/harnessrouter（Apache License 2.0，已 web 核实存在）
- 核心机制：Unified Harness Protocol (UHP)，将 Codex/Claude Code/Hermes/PI/DSH 等 harness 统一为一个 OpenAI Responses 兼容 API；持久会话、流式进度、文件/工件、取消、结构化失败；真实工作空间（原生文件系统/Shell/Git，独立会话工作区）。

## 证据/引文
- 源：README「The Unified Harness Protocol」段，"UHP defines harness execution semantics for harness selection, persistent sessions, files, cancellation, and harness-managed tools and skills"（https://github.com/HarnessRouter/harnessrouter/blob/main/README.md）
- 源：README「Real workspaces」段，"Native filesystem, shell, and Git workflows, with separate session workspaces"（https://github.com/HarnessRouter/harnessrouter/blob/main/README.md）
- 落点：neotrix-core/src/l1_action/nt_hook_exec.rs:1 —— hook 执行层，对标 harness-managed tools（本仓仓内文件，存在）
- 落点：neotrix-core/src/l1_action/nt_io/nt_io_web/mod.rs:1 —— 会话/工件 IO 层，对标 files & artifacts（本仓仓内文件，存在）
- 落点：neotrix-core/src/l2_perception/nt_world/rag_pipeline/rag_engine.rs:1 —— 检索/持久会话上下文，对标 persistent sessions（本仓仓内文件，存在）

## 熔炼为已有（B10.2）
- 不引入 Docker/HTTP 网关；仅蒸馏「统一 harness 接口 + 持久会话 + 工作空间隔离」设计，落点为仓内 hook_exec/nt_io_web/rag_engine。
- UHP 的 OpenAI Responses 兼容与 `neotrix-core/src/l1_action/nt_io/nt_io_llm/` 现有模型网关口径相容。

## 落点（file:line）
- neotrix-core/src/l1_action/nt_hook_exec.rs
- neotrix-core/src/l1_action/nt_io/nt_io_web/mod.rs
- neotrix-core/src/l2_perception/nt_world/rag_pipeline/rag_engine.rs

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 5 条可核条目（3 个仓内 file:line + 2 个外部 URL）。
