# 吸收记录：Asymptote-Labs/agent-beacon（2026-10-25）

## 来源与许可
- 仓库：https://github.com/Asymptote-Labs/agent-beacon（MIT License，已 web 核实存在）
- 核心机制：跨 harness（Claude Code/Cursor/Codex/OpenCode 等 20+）会话历史内存层；将有用工作流、纠错、调试模式转为可复用知识；精确会话重放（prompts/responses/tools/edits/approvals/MCP/tokens）；本地优先 JSONL，无 harness 锁定。

## 证据/引文
- 源：README「Beacon Overview」，"captures full session history, identifies useful workflows, corrections, and debugging patterns"（https://github.com/Asymptote-Labs/agent-beacon/blob/main/README.md）
- 源：README「Exact session replay」段，"prompts, responses, tools, commands, edits, approvals, MCP activity, and tokens in one trace"（https://github.com/Asymptote-Labs/agent-beacon/blob/main/README.md）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/experience.rs:43 —— 经验层，对标会话历史内存（本仓仓内文件，存在）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_shared_mind.rs:1 —— 共享心智，对标跨 harness 可见态（本仓仓内文件，存在）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs:1 —— 记忆检索，对标「Exact session replay」（本仓仓内文件，存在）

## 熔炼为已有（B10.2）
- 不引入跨 harness 网络同步；仅蒸馏「会话历史→可复用知识」的内存化方法论，落点为 sim 经验/共享心智/记忆检索。
- 本地优先 JSONL 与 AGENTS.md 本地优先、无外部推送规则相容（禁止向 GitHub 推送源码）。

## 落点（file:line）
- neotrix-core/src/l5_cognition/nt_crystal_core/experience.rs
- neotrix-core/src/l5_cognition/nt_crystal_core/nt_shared_mind.rs
- neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 5 条可核条目（3 个仓内 file:line + 2 个外部 URL）。
