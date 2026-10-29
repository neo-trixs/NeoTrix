# 吸收记录：SouravBeraAkaSpeed/xiryn（2026-10-25）

## 来源与许可
- 仓库：https://github.com/SouravBeraAkaSpeed/xiryn（MIT License，已 web 核实存在）
- 核心机制：本地个人 agent，每个 agent 拥有独立 Linux desktop in Docker；加密 vault；Telegram 控制；`--local` 运行 Ollama 本地模型，无任何数据离机；带 shell/文件/真 Chromium 的沙箱桌面。

## 证据/引文
- 源：README「Xiryn」段，"Each agent gets its own Linux desktop in Docker"（https://github.com/SouravBeraAkaSpeed/xiryn/blob/main/README.md）
- 源：README「Private by design」段，"Nothing is stored anywhere but your computer"（https://github.com/SouravBeraAkaSpeed/xiryn/blob/main/README.md）
- 落点：neotrix-core/src/l1_action/nt_io/nt_io_desktop/mod.rs:1 —— 桌面/本地 IO，对标独立 Linux desktop（本仓仓内文件，存在）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/experience.rs:43 —— 本地经验/记忆层，对标加密 vault（本仓仓内文件，存在）
- 落点：neotrix-core/src/l1_action/nt_io/nt_io_plugin/mod.rs:1 —— 插件/工具扩展点，对标 Telegram/模型接入（本仓仓内文件，存在）

## 熔炼为已有（B10.2）
- 不引入 Docker/Telegram 依赖；仅蒸馏「本地优先、加密记忆、隔离执行环境」原则，落点为 sim 目录与现有 IO 层。
- 「Nothing leaves your machine」与 AGENTS.md `#![forbid(unsafe_code)]` + 本地优先规则相容。

## 落点（file:line）
- neotrix-core/src/l1_action/nt_io/nt_io_desktop/mod.rs
- neotrix-core/src/l5_cognition/nt_crystal_core/experience.rs
- neotrix-core/src/l1_action/nt_io/nt_io_plugin/mod.rs

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 5 条可核条目（3 个仓内 file:line + 2 个外部 URL）。
