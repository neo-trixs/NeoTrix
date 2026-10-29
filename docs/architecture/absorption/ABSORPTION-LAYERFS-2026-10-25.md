# 吸收记录：Ephemeral-AI-Lab/layerfs（2026-10-25）

## 来源与许可
- 仓库：https://github.com/Ephemeral-AI-Lab/layerfs（MIT License，已 web 核实存在）
- 核心机制：LayerFS × DSH——给每个 agent 一个基于共享提交历史的可写 Workspace，不拷贝基准；分支/检查点/回溯/合并；Store 为单 SQLite 文件，Branch/Commit/Layer；内容定址分块去重；FUSE Workspace overlay；`.lww` 冲突规则。

## 证据/引文
- 源：README「Core ideas」04 递归文件系统，「05 Ultra Storage Optimization」，"Fork recursively any Commit, at any depth"（https://github.com/Ephemeral-AI-Lab/layerfs/blob/main/README.md）
- 源：README「How it works」Store/Branch/Commit/Workspace 四层说明（https://github.com/Ephemeral-AI-Lab/layerfs/blob/main/README.md）
- 落点：.neotrix/layer-map.json:1 —— 层归属真源，对标 Layer/Commit 分层（本仓仓内文件，存在）
- 落点：plugins/scripts/ops/nt_worktree_gate.sh:1 —— worktree 双闸（status 为空 + branch 包含 HEAD），对标「fork branch / commit / unmount」（本仓仓内文件，存在）
- 落点：docs/architecture/misc/misc/README.md:1 —— 架构阅读索引，对标 Store 的单可信事实源（本仓仓内文件，存在）

## 熔炼为已有（B10.2）
- 不引入 SQLite Store/FUSE；仅蒸馏「分层历史 + 分支检查点 + 双闸校验」设计，落点为 layer-map.json + worktree gate。
- 内容定址去重与 AGENTS.md 去重/扁平冗余架构方向相容。

## 落点（file:line）
- .neotrix/layer-map.json
- plugins/scripts/ops/nt_worktree_gate.sh
- docs/architecture/misc/misc/README.md

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 5 条可核条目（3 个仓内 file:line + 2 个外部 URL）。
