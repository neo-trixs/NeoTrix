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

### D8: State Coverage (9 states per screen)
- Loading, Empty, Error, Success, Inactive
- Partial, Stale, Offline, First-use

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

### D11: Figure Finish (from cathrynlavery/diagram-design, absorbed 2026-10-15)
- Deletion first: remove one element before styling any
- Density restrained (~4/10), accent on 1-2 nodes only, 4px grid, no shadows
- Fidelity receipt: source tokens (paper/ink/muted/accent/link) + WCAG AA check recorded
- PROSE-ONLY claims (e.g. quantified sharing/focus rules) are never cited as enforced

## Audit Workflow

1. **Scan** → Run all dimensions (D1–D11) against target
2. **Score** → Each dimension: Pass/Warning/Fail + evidence (file:line)
3. **Rank** → Sort issues by severity (Fail > Warning) and impact
4. **Report** → Structured output with fix recommendations
5. **Re-audit** → After fixes, re-run failed dimensions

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
