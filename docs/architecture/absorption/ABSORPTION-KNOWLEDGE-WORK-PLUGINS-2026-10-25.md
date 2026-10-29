# 吸收记录：anthropics/knowledge-work-plugins（2026-10-25）

## 来源与许可
- 仓库：https://github.com/anthropics/knowledge-work-plugins（Apache License 2.0，已 web 核实存在）
- 核心机制：Claude Cowork 插件；每个插件 bundle skills + connectors + slash commands + sub-agents；文件驱动（markdown + JSON，无代码、无基础设施、无构建）；skills 编码领域专长，commands 是显式动作，connectors 连外部工具（MCP）。

## 证据/引文
- 源：README「How Plugins Work」结构图，".claude-plugin/plugin.json + .mcp.json + commands/ + skills/"（https://github.com/anthropics/knowledge-work-plugins/blob/main/README.md）
- 源：README Plugin Marketplace 表，"skills/ 编码领域专长，Claude 在相关时自动引用"（https://github.com/anthropics/knowledge-work-plugins/blob/main/README.md）
- 落点：plugins/skills/external-absorption/SKILL.md:1 —— 仓内技能规范，对标插件 skills（本仓仓内文件，存在）
- 落点：config/plugin-manifest.toml:1 —— 插件清单，对标 plugin.json manifest（本仓仓内文件，存在）
- 落点：neotrix-core/src/l1_action/nt_hook_exec.rs:1 —— hook 作为显式动作入口，对标 slash commands（本仓仓内文件，存在）

## 熔炼为已有（B10.2）
- 不引入 Claude/Cowork；仅蒸馏「skills + connectors + commands」三件套 + 文件驱动，落点为仓内 skills/ + plugin-manifest.toml + hook_exec。
- 文件驱动无构建步骤，与 AGENTS.md 最小改动 / 无额外依赖规则相容。

## 落点（file:line）
- plugins/skills/external-absorption/SKILL.md
- config/plugin-manifest.toml
- neotrix-core/src/l1_action/nt_hook_exec.rs

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 5 条可核条目（3 个仓内 file:line + 2 个外部 URL）。
