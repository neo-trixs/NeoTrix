# ABSORPTION-JAKUBKREHEL-SKILLS-2026-10-29

## 证据/引文

**来源**（URL-only 模式，B10.1）：
- 仓库总源：https://github.com/jakubkrehel/skills （MIT，8996★，14 skills：`better-*` 六域审查链 + interface-review/teardown/variant/break/state-machine/build-design/explain-interface）
- 逐文件引文（file:line 为 raw 文件行号，2026-10-29 实测）：
  - https://github.com/jakubkrehel/skills/blob/main/skills/better-interface/SKILL.md:14 — evidence-not-taste（"A trigger is a failure whatever the style guide says"）
  - https://github.com/jakubkrehel/skills/blob/main/skills/better-interface/SKILL.md:87 — escalation triggers 一票 HIGH 清单（13 条）
  - https://github.com/jakubkrehel/skills/blob/main/skills/better-interface/SKILL.md:103 — cap 纪律（"A cap may shorten a report; it may never be why a blocker went unreported"）
  - https://github.com/jakubkrehel/skills/blob/main/skills/better-interface/SKILL.md:121 — 修复阶梯 Delete→Platform→Reuse→Correct→Add
  - https://github.com/jakubkrehel/skills/blob/main/skills/state-machine/SKILL.md:31 — "A state the code cannot reach is not a state"
  - https://github.com/jakubkrehel/skills/blob/main/skills/state-machine/SKILL.md:41 — 夹具在数据边界喂 + 真实形态数据（"Three rows of 'Test item' make every state look fine"）
  - https://github.com/jakubkrehel/skills/blob/main/skills/better-ui/SKILL.md:9 — 精确值非范围（cubic-bezier(0.2,0,0,1)≠(0.4,0,0.2,1)）
  - https://github.com/jakubkrehel/skills/blob/main/skills/interface-review/SKILL.md:15 — 变更域审查（"did I make this worse?"）+ Introduced/Regression/Pre-existing 三分区
- 仓内落点复核锚：plugins/skills/design/design-audit/SKILL.md:64（D8 注入）、plugins/skills/design/design-audit/SKILL.md:113（Rank 触发器）、plugins/skills/design/design-audit/SKILL.md:122（Report 阶梯）

**许可核实**：GitHub API `license.spdx_id=MIT`（2026-10-29 实测），raw.githubusercontent 主路径。

**我方落点**（B10.2 熔炼化为已有）：
- `plugins/skills/design/design-audit/SKILL.md` D8：代码不可达状态律 + 数据边界夹具 + 真实形态数据 + 工作台边界（state-machine 熔炼）
- `plugins/skills/design/design-audit/SKILL.md` Rank 步：13 条升级触发器一票 HIGH（better-interface 熔炼）
- `plugins/skills/design/design-audit/SKILL.md` Report 步：修复五档阶梯 + diff 三分区（better-interface + interface-review 熔炼）

**与既有资产的关系**（R-P42 强化，禁平行适配器）：
- 本仓 `design-audit` 已有 D1-D11 维度与 per-file receipt 纪律 —— 本次**注入其判据**，不新建平行 skill
- 修复阶梯①"删除优先"与 D11 既有 "Deletion first" 同源，合并记档
- `r32-v1` 视觉 oracle（`crates/nt-computer-cdp/src/lib.rs:260`）提供"读渲染结果"的机器证据通道，与 per-file receipt 互补

**吸收预算门绑定**：任务 R32-V1（视觉 oracle 域）+ 路线 W2 UI 吸收批次。

**自查**：`nt_absorption_evidence_gate.py --strict` 应合规（证据段 + file:line/URL ≥ 上限 + 落点存在）。
