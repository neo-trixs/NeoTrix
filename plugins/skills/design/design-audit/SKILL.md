---
name: design-audit
description: Use when reviewing UI quality, auditing design systems, checking accessibility, or detecting anti-patterns. Consolidates ui-skill/audit + agentic-design-system/review + ui-reasoning anti-pattern dimensions. 11-dimension evaluation engine.
---

# Design Audit Engine

## Purpose

Unified design quality evaluation across 11 reasoning dimensions. Consolidates the fragmented audit/review capabilities from ui-skill, agentic-design-system, and ui-reasoning into a single structured audit workflow.

## When to Use

- Reviewing visual quality of existing UI
- Auditing design system consistency
- Checking accessibility compliance
- Detecting anti-patterns before release
- Validating responsive behavior

## 11-Dimension Audit

### D1: VI Consistency (from visual-taste-lab)
- Logo/wordmark usage consistent
- Color roles match defined palette
- Type attitude matches brand
- Geometry language consistent

### D2: Design System Adherence
- All components use tokens (no hardcoded values)
- CSS custom properties mapped to Tailwind
- All 4 interactive states defined per component

### D3: Spacing & Grid (8pt)
- All spacing uses 8pt multiples
- Component boundaries use isolation (surface shift, whitespace, divider, color fill)
- No stacked same-surface sections without separation

### D4: WCAG Accessibility
- Color pairs: 4.5:1 (body), 3:1 (large text)
- Visible focus indicators on all interactive elements
- ARIA labels and roles present
- Touch targets min 44x44px
- Reduced-motion alternative for animations
- Semantic HTML structure

### D5: Visual Hierarchy
- Single primary CTA per view
- Text hierarchy: 3 levels (heading, body, caption)
- Accent color restraint: CTAs, active states, links only

### D6: Anti-Pattern Detection
- No purple/blue AI gradients
- No floating cards without information boundaries
- No mixed visual languages
- No random animated decoration
- No stacked sections without separation

### D7: Responsive Behavior
- 375px (mobile): content reflows, no horizontal overflow
- 768px (tablet): layout adapts, sidebar collapses
- 1024px (desktop): full layout
- 1440px (wide): max-width enforced
- Worst-case fixtures: long names / single-letter names / 1,284-item list / empty list / exactly 1 — swap fixtures only, never hand-edit components; dev-only toggle
- Overflow signals: flex text column without `min-width: 0`; `text-overflow: ellipsis` with no detail entry point; `user-scalable=no`
- Live check: every rendered field has a limit or is marked unbounded; report as Broken / Ugly / Fragile, then stop (no polish pass)

### D8: State Coverage (9 states per screen; 2026-10-29 熔炼 jakubkrehel/skills, MIT)
- Loading, Empty, Error, Success, Inactive
- Partial, Stale, Offline, First-use
- **代码不可达的状态不是状态**（skills/state-machine 熔炼）：从组件分支与数据钩子
  枚举状态，设计稿里有而代码分支没有的状态只记 missing、不伪造夹具渲染它
  —— 渲染一个生产走不到的状态 = 假证据
- **夹具在数据边界喂**（props / 查询缓存 / 项目 mock seam），不穿透五层 props
  走生产不会走的路径；夹具数据用真实形态（真实名字/时间戳/金额/条数），
  三行 "Test item" 让所有状态都"看起来没问题"
- **工作台纪律**：一次一个组件、临时页、一键删除；破版压测归 break、
  设计探索归 variant、成品审查归 diff 审查，不混在一页

### D9: Industry Fit
- Style appropriate for domain (fintech ≠ gaming ≠ healthcare)
- Trust signals present for institutional contexts
- Conversion elements present for product contexts

### D10: Motion Quality
- Motion is subtle and structural
- No random decoration
- Reduced-motion alternative exists
- Consistent timing across components
- Jank triage: name the cause class first — layout → paint → composite × main-thread busy/idle (6 classes); no anonymous "feels janky"
- Dead: `transition: all`; `will-change` without a recorded measurement; animated blur > 20px
- Live: every finding carries `file:line` + its cause class; frame budget 16.7ms @60fps / 8ms @120Hz — never conclude "fine" from a fast machine

### D11: Figure Finish (from cathrynlavery/diagram-design, absorbed 2026-10-15; critic loop from wheresryan22/anatomy, MIT, 2026-10-20)
- Deletion first: remove one element before styling any
- Density restrained (~4/10), accent on 1-2 nodes only, 4px grid, no shadows
- Fidelity receipt: source tokens (paper/ink/muted/accent/link) + WCAG AA check recorded
- PROSE-ONLY claims (e.g. quantified sharing/focus rules) are never cited as enforced
- **Critic loop — read every rendered artifact yourself, one by one**: each produced artifact
  (PNG / SVG export / screenshot) must be opened and **actually looked at** by the author, with a
  per-file receipt `artifact path → what was seen → verdict (pass/fix)`. Geometry/automated audits
  (`audit.mjs`-style zeroing, dangling-line checks, token-drift gates) are **necessary but not
  sufficient**: zero geometry errors ≠ a readable figure, and a green gate is not a substitute for
  seeing it.
- Dead: "looks fine" with no per-file receipt; approving from the SVG/spec source only; reading
  frame 1 of N; treating a contact sheet as the reading (it is an index — each frame still gets read).
- Live: every D11 finding/approval carries `artifact path` + the concrete thing seen (e.g. "label
  collides with node 3 at 12px", "accent used on 4 nodes ⇒ density violation"); re-render after a
  fix and read the **new** artifact (a stale screenshot never counts as evidence).

## Audit Workflow

1. **Scan** → Run all dimensions (D1–D11) against target
2. **Render & read** → For any visual artifact (figure/diagram/UI), produce the render and **read each
   artifact yourself** (per-file receipt: path → what was seen → verdict). ⛔ No D11 conclusion from
   source/spec alone; ⛔ no mock render (see `plugins/skills/dev-tools/real-window-probe/SKILL.md`
   for the real-window discipline: a mock harness can be green while the real render is broken)
3. **Score** → Each dimension: Pass/Warning/Fail + evidence (file:line, or artifact path for D11)
4. **Rank** → Sort issues by severity (Fail > Warning) and impact;
   **升级触发器一票 HIGH**（skills/better-interface 熔炼，"表面小"不得平均掉）：
   交互控件无可访问名 / 键盘可达但无可见 focus / 指针可达键盘不可达 /
   无视 prefers-reduced-motion 的动效 / 320px 或 200% 缩放下裁切遮挡 /
   对比度不过比 / 仅靠颜色传义 / 破坏性动作无确认无撤销无区分 /
   截断无查看全值入口 / 仅藏在滚动边缘或无提示折叠后 / 错误不给恢复路径 /
   语义色反用（danger 配非破坏动作）/ 状态变化仅靠动效承载（动效不跑即无痕）。
   触发器多于 cap 时先列触发器并注明排除了几个 —— cap 可以缩短报告，
   不可以成为 blocker 没报的原因
5. **Report** → Structured output with fix recommendations;
   **AI 平庸三因前置扫描**（Motionsites claude-skill 熔炼，MIT，2026-10-29）：
   ①vague plan（mood/signature/output/scope 五项未定即开工）②no real media
   （无真实素材而用假占位框）③nobody looking（无截图-修正循环）——三者任一
   在即为 HIGH on sight；修正循环由 r32-v1 视觉 oracle（真浏览器截图绿/红 +
   工件落盘）供机器证据。
   **修复阶梯**（skills/better-interface 熔炼，取最早可行档）：
   ①删（空有装饰/无高频交互的动画/原生元素已冗余的 ARIA/没人 import 的 ramp）
   → ②用平台（原生元素/原生控件/浏览器 focus ring 替自造轮子）
   → ③复用项目已有（token/spacing/motion curve 先于新值）
   → ④改对值（用 owning skill 给的精确值，cubic-bezier(0.2,0,0,1) ≠ (0.4,0,0.2,1)）
   → ⑤才新增；**变更审查分区**：diff 引入/回归 与 Pre-existing 分开报，
   cap 只数前两类，纯存量 ⇒ Approve
6. **Re-audit** → After fixes, re-run failed dimensions **and re-read the new artifacts**

## Output Contract

```
## Design Audit Report

### Summary
- Total dimensions: 11
- Pass: X | Warning: Y | Fail: Z
- Score: X/11

### Issues (ranked by severity)
1. [FAIL] D4:WCAG - Contrast ratio 3.2:1 below 4.5:1
   - File: src/components/Button.tsx:42
   - Fix: Change text color from #666 to #555
2. [WARN] D3:Grid - Spacing 12px not on 8pt grid
   - File: src/components/Card.tsx:18
   - Fix: Change padding from 12px to 16px
...
```

- **File 行回退规则**：源码可定位时写 `path:line`；不可定位时（如以内联片段/描述为输入）写 `- File: 未定位（<证据范围>）`——⛔ 禁止伪造 `file:line`，⛔ 不得省略该行。

## Integration with ReasoningBrain

Maps to capability dimensions:
- `verification` (audit pass/fail decisions)
- `quality_gates` (blocking vs advisory)
- `analysis` (multi-dimensional evaluation)
- `synthesis` (cross-dimension pattern detection)
