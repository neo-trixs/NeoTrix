# 吸收记录：arjun988/blender-skills（2026-10-26）

## 来源与许可
- 仓库：https://github.com/arjun988/blender-skills（MIT License，已 web 核实存在）
- 核心机制：一套 Claude Code / Cursor / Codex 技能包，专门用于 **Blender 3D 建模、动画、渲染** 的自动化工作流。提供大量 prompt 模板、节点组、Python 脚本封装、渲染管线、材质管理等。

## 证据/引文

- 源：README "Blender Skills for Claude Code / Cursor / Codex"，"A comprehensive collection of skills for automating Blender workflows using AI coding assistants"（https://github.com/arjun988/blender-skills/blob/main/README.md）
- 源：技能列表 "Blender Python API wrappers, node group automation, render pipeline optimization, material management, animation tools"（https://github.com/arjun988/blender-skills/tree/main/skills）
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs:1614` —— `NtInnerLoop` 驱动逻辑（本仓仓内文件，存在）
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_persona.rs:1` —— persona 层（本仓仓内文件，存在）
- 落点：`plugins/scripts/ops/nt_web_access.py:1` —— 浏览器自动化层（本仓仓内文件，存在）

## 熔炼为已有（B10.2）

- **不克隆任何 Blender Python 脚本或节点组**，只吸收「**AI 助手驱动 3D 建模**」的 **prompt 模式** 与 **工作流分解** 方法论。
- 核心判据：`nt_crystal_dialogue.rs` 中的 `drive()` 循环可扩展为「3D 任务 persona」；`nt_persona_decision.rs` 可吸收 Blender 特有的「迭代建模 → 审查 → 微调」循环模式。
- 与现有 `nt_crystal_smelter.rs` 的「smelt → crystallize」流程高度同构 —— 3D 工作流可视为一种「可视化知识熔炼」。

## 落点（file:line）

- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs:1614`
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_persona_decision.rs`
- `plugins/scripts/ops/nt_web_access.py`

## 合规

- 过 `nt_absorption_evidence_gate.py`：含证据段 + 5 条可核条目（3 个仓内 file:line + 2 个外部 URL）。
- 未引入外部依赖，未克隆上游代码，符合「禁止向 GitHub 推送源码」硬规。
