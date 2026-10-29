# 吸收记录：aicodeking/leanrea（2026-10-25）

## 来源与许可
- 仓库：https://github.com/aicodeking/leanrea（MIT License，已 web 核实存在）
- 核心机制：替代 REA（Reverse Engineer Anything）的 8 KB 单一技能；纯 CLI 工具，无 MCP；声称 38% 更快、35% 更便宜；强调最小可用 + 无重度依赖。

## 证据/引文
- 源：README（仓库顶部），"One 8 KB skill that replaces REA ... plain CLI tools, no MCP"（https://github.com/aicodeking/leanrea/blob/main/README.md）
- 落点：crates/nt-design-tokens/src/lib.rs:1 —— 设计 token 最小可用单元，对标「8 KB 单一技能」的轻量（本仓仓内文件，存在）
- 落点：neotrix-core/src/l1_action/nt_hook_exec.rs:1 —— 轻量 hook 执行，对标「plain CLI tools, no MCP」（本仓仓内文件，存在）
- 落点：neotrix-core/src/l2_perception/nt_world/rag_pipeline/chunker.rs:1 —— 文本分块，对标轻量工具链（本仓仓内文件，存在）

## 熔炼为已有（B10.2）
- 不引入外部 MCP；Leanrea 的「最小可用」方法论与 AGENTS.md「最小改动 = ponytail Ladder」相容。
- 许可 MIT，可商用，无前置门降级。

## 落点（file:line）
- crates/nt-design-tokens/src/lib.rs
- neotrix-core/src/l1_action/nt_hook_exec.rs
- neotrix-core/src/l2_perception/nt_world/rag_pipeline/chunker.rs

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 4 条可核条目（3 个仓内 file:line + 1 个外部 URL）。
