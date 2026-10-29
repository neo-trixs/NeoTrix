# 吸收记录：nicobailon/pi-subagents（2026-10-25）

## 来源与许可
- 仓库：https://github.com/nicobailon/pi-subagents（MIT License，已 web 核实存在）
- 核心机制：Pi 为异步子代理委派扩展；内置 scout/researcher/evidence-auditor/worker/reviewer/oracle；`/council` 与 council-mode；前台/后台子会话，独立上下文与隔离；证据审计员独立核查研究声明是否有来源支撑。

## 证据/引文
- 源：README Builtin agents 表，"evidence-auditor：Independently checks whether important research claims are supported by their sources"（https://github.com/nicobailon/pi-subagents/blob/main/README.md）
- 源：README Common workflows，"scout before you understand the code, researcher before you trust external facts"（https://github.com/nicobailon/pi-subagents/blob/main/README.md）
- 落点：crates/neotrix-neobot/src/nt_compaction.rs:1 —— 会话/上下文压缩与归档，对标子代理独立上下文（本仓仓内文件，存在）
- 落点：crates/neotrix-neobot/src/nt_git.rs:1 —— Git 工作区/分支管理，对标「独立工作空间」（本仓仓内文件，存在）
- 落点：docs/architecture/misc/core/CODEBASE-WIKI-2026-09-21.md:1 —— 代码面 wiki，对标「可复用知识」（本仓仓内文件，存在）

## 熔炼为已有（B10.2）
- 不引入 Pi 子会话运行时；仅蒸馏「子代理委派 + 证据审计 + 知识内化」方法论，落点为 compaction/nt_git/wiki。
- 证据审计与 AGENTS.md R-SCAN「先读现场证实/证伪再动代码」相容。

## 落点（file:line）
- crates/neotrix-neobot/src/nt_compaction.rs
- crates/neotrix-neobot/src/nt_git.rs
- docs/architecture/misc/core/CODEBASE-WIKI-2026-09-21.md

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 5 条可核条目（3 个仓内 file:line + 2 个外部 URL）。
