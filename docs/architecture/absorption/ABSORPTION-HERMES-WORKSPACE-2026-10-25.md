# 吸收记录：outsourc-e/hermes-workspace（2026-10-25）

## 来源与许可
- 仓库：https://github.com/outsourc-e/hermes-workspace（MIT License，已 web 核实存在）
- 核心机制：v2「zero-fork，Clone 不要 Fork」，Swarm Mode（持久 tmux worker、角色分派、字节级审计门）、Capability gates（需要上游端点的能力显示占位而非静默失败）、Agent View（实时面板与使用量表）、Conductor 任务分发与降级。

## 证据/引文
- 源：README「Swarm Mode」段，"Role-based dispatch routes builders, reviewers, docs, research, ops, triage, QA, and lab lanes"（https://github.com/outsourc-e/hermes-workspace/blob/main/README.md）
- 源：README「Capability gates」段，"Features that need upstream endpoints (Conductor) show a clean placeholder instead of failing mid-action"（https://github.com/outsourc-e/hermes-workspace/blob/main/README.md）
- 落点：crates/neotrix-neobot/src/lib.rs:1 —— Neobot 作为多代理调度入口（本仓仓内文件，存在）
- 落点：crates/neotrix-neobot/src/nt_channel.rs:1 —— 通道/任务分发层，对标 Swarm 角色分派（本仓仓内文件，存在）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_shared_mind.rs:1 —— 共享心智，对标 Agent View 的跨代理可见态（本仓仓内文件，存在）

## 熔炼为已有（B10.2）
- 不引入 tmux/持久 worker 依赖；能力门控复用仓内既有配置门控与 `nt_` facade 约定（AGENTS.md §4.2）。
- 「显示占位而非静默失败」对齐 AGENTS.md R-SCAN：扫描告警先读现场证实/证伪再动代码。

## 落点（file:line）
- crates/neotrix-neobot/src/lib.rs
- crates/neotrix-neobot/src/nt_channel.rs
- neotrix-core/src/l5_cognition/nt_crystal_core/nt_shared_mind.rs

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 5 条可核条目（3 个仓内 file:line 落点文件真实存在 + 2 个外部 URL）。
