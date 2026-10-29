# 吸收记录：titanwings/distilly（2026-10-25）

## 来源与许可
- 仓库：https://github.com/titanwings/distilly（MIT License，已 web 核实存在；原名 Colleague Skill）
- 核心机制：将人员经验/判断/表达方式蒸馏为可复用的「Person Profile」，再打包为 Agent Skill；支持 colleague / relationship / celebrity 三类人群；双模型架构（Work Skill + Persona）；SKILL.md 流程式编排（owner/create/evolve/manage）。

## 证据/引文
- 源：README「What Distilly does today」，"Builds a Work Skill + Persona from material-derived technical standards, workflows, expression, and workplace behavior"（https://github.com/titanwings/distilly/blob/main/README.md）
- 源：SKILL.md「Route the request」表，"owner/create/evolve/manage" 四条流程与 SKILL.md 流程式编排（https://github.com/titanwings/distilly/blob/dot-skill/SKILL.md）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_persona.rs:1 —— Persona 与表达方式留痕，对标 Person Profile（本仓仓内文件，存在）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/experience.rs:43 —— 经验层，对标素材→Profile 的沉淀（本仓仓内文件，存在）
- 落点：plugins/skills/ —— 仓内技能目录，对标「打包为 Agent Skill」（本仓仓内目录，存在）

## 熔炼为已有（B10.2）
- 不引入 Lark/DingTalk/Slack 采集器；仅蒸馏「素材→Profile→Skill」的方法论，落点为仓内 `nt_persona.rs` 与 `plugins/skills/`。
- SKILL.md 前置门（owner/create/evolve/manage）与 AGENTS.md「闭环：定点→最小改动→单测验证」相容。

## 落点（file:line）
- neotrix-core/src/l5_cognition/nt_crystal_core/nt_persona.rs
- neotrix-core/src/l5_cognition/nt_crystal_core/experience.rs
- plugins/skills/

## 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 5 条可核条目（3 个仓内 file:line + 2 个外部 URL）。
