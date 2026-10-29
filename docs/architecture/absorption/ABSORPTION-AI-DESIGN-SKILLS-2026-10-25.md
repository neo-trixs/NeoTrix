# 吸收记录：elayadesign/ai-design-skills（2026-10-25）

## 来源与许可
- 仓库：https://github.com/elayadesign/ai-design-skills（MIT License，已 web 核实存在）
- 核心机制：面向 AI 编程工具的设计技能集；每个技能自包含文件夹（SKILL.md）；为 Claude Code / Cursor / Codex / Windsurf 等读 markdown 规则文件的工具；设计值（字体/色/间距/圆角/运动）集中在 SKILL.md 底部一节， fork 后改该节即整体生效。

## 证据/引文
- 源：README「Skills」表，"landing-page-design：... plus a full visual system (type, spacing, radius, motion)"（https://github.com/elayadesign/ai-design-skills/blob/main/README.md）
- 源：README「Make it yours」，"Every skill's design values (fonts, colors, spacing, motion) live in one section near the bottom"（https://github.com/elayadesign/ai-design-skills/blob/main/README.md）
- 落点：crates/nt-design-tokens/src/lib.rs:1 —— 设计 token 系统，对标设计值集中定义（本仓仓内文件，存在）
- 落点：desktop-ui/parts/02-main-css.css —— 桌面 UI 样式，对标可 fork 生效的设计（本仓仓内文件，存在）
- 落点：plugins/skills/:1 —— 仓内技能目录，对标「每个技能自包含 SKILL.md」（本仓仓内目录，存在）

## 熔炼为已有（B10.2）
- 不引入外部设计系统；仅蒸馏「设计值集中定义 + 技能自包含」方法论，落点为 nt-design-tokens + desktop-ui CSS + plugins/skills。
- 与 AGENTS.md `nt_` 前缀 + layer-map 分层命名相容。

## 落点（file:line）
- crates/nt-design-tokens/src/lib.rs
- desktop-ui/parts/02-main-css.html
- plugins/skills/

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 5 条可核条目（3 个仓内 file:line + 2 个外部 URL）。
