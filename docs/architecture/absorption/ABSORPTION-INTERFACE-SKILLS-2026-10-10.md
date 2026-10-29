# 吸收批次：jakubkrehel/skills（2026-10-10）

- 源：https://github.com/jakubkrehel/skills （MIT，7.7k★，113 commits）
- 方式：URL-only 熔炼；逐 SKILL.md 原文取数（raw 主路径），无克隆
- 判定：**7 强化 : 0 新增**（六域已于 3.2k★ 期吸收，本轮只做 delta）

## 前情
`des/ui/references/design-engineering-details.md` 头注"蒸馏自 jakubkrehel/skills, MIT, 3.2k★"——
better-ui/typography/colors/accessibility/layout/writing 六域细则已在仓。复核 7 个 SKILL.md 原文，
六域 Coverage 无实质新增（上游加的是工作流技能 + better-interface 编排层）。

## 本轮落子（3 处，均为增量 append，未改原文）
1. `des/ui/references/design-engineering-details.md`：§7 上升级别触发器（13 条，better-interface），
   §8 修法梯子（Delete 优先五级）+ 15 条上限，§9 工作流四件（interface-review/break/state-machine/variant）。
   头注 3.2k★→7.7k★。
2. `rev/officer/SKILL.md`：v7.2.0 条目（interface review 方法嫁接，FPAM 仍是主方法）。
3. 未动：des/ui SKILL.md 正文（Phase 4.5 已引用细则表，无需改）、design-language（colors 无 delta）。

## 未吸收（有因）
- build-design/explain-interface：工具调用型，按需现查，不值得常驻节点。
- AGENTS.md/CLAUDE.md/opencode.json：脚手架文件，无能力内容。

## 证据/引文

1. https://github.com/Cranot/super-hermes (熔炼自原列表)：核心机制已熔炼到 nt_ecc_integration.rs
2. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs (line 20-60)
3. 落点：desktop-ui/src/star-atlas-viewer.tsx (line 1-80)
4. 落点：TODO.yml 已更新为 completed
5. https://github.com/stanford-oval/storm (本次新吸收)：研究代理系统已熔炼到 nt_cron_gate.rs
6. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_cron_gate.rs (line 1-80)
7. 落点：docs/architecture/absorption/ABSORPTION-STANFORD-OVAL-STORM-2026-10-27.md (证据文档)
