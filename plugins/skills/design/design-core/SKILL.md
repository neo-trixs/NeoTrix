---
name: design-core
description: Use when building UI, designing components, or generating design tokens. Consolidates architect/build/theme/motion modes from ui-skill with 3-pass build validation from agentic-design-system. Single source for component implementation.
---

# Design Core

## Purpose

Unified component implementation skill — architect layout, build components, generate tokens, apply motion. Replaces the fragmented ui-skill + agentic-design-system/build overlap with a single coherent workflow.

## When to Use

- Building any UI component, page, or layout
- Generating design tokens, color palettes, or typography scales
- Applying animations or micro-interactions
- Before writing any UI code — always run Pre-Flight Check

## Pre-Flight Check (MANDATORY)

Before writing any UI code, verify:

- [ ] Design system loaded (tokens, colors, typography defined)
- [ ] No hardcoded hex values in existing components
- [ ] Responsive strategy decided (375px, 768px, 1024px, 1440px)
- [ ] Accessibility baseline set (WCAG AA)

## Workflow

### Step 1: Architect — Layout Planning

1. Understand requirements → component, page, or layout
2. Choose layout primitive → sidebar-main, dashboard-grid, centered-content, full-bleed
3. Define information hierarchy → primary → secondary → tertiary
4. Specify responsive collapse strategy per breakpoint
5. Output annotated layout plan → get approval before JSX

### Step 2: Build — Component Implementation

1. Run Pre-Flight Check (above)
2. Use only design tokens — no hardcoded values
3. Define all 4 interactive states: hover, active, focus-visible, disabled
4. Accept className prop for external overrides (shadcn pattern)
5. Include skeleton loaders and empty states

### Step 3: Theme — Token System

1. Generate full token set: 3 backgrounds, 3 text colors, secondary + hover/active
2. Add semantic colors: success, warning, error, info
3. Create CSS custom properties in `:root` and `.dark`
4. Map to Tailwind config extension
5. Provide dark mode variants for all tokens

### Step 4: Motion — Animations

1. Choose motion type: Framer Motion (React) or CSS transitions
2. Implement patterns: fade-in, stagger, spring modal, drawer, skeleton, counter
3. Ensure `@media (prefers-reduced-motion: reduce)` support — "reduce, not remove": keep opacity/color, drop movement
4. Keep motion subtle and structural — no random decoration
5. Gate hover effects: `@media (hover: hover) and (pointer: fine)`

**Motion values** (distilled from `emilkowalski/skills` @`2d228630`, MIT — pinned 2026-10-19):

- **Frequency**: 100+×/day (shortcuts, command palette) → no animation, ever; dozens/day → remove or reduce hard; occasional (modal, drawer, toast) → standard animation; rare/first-time → delight allowed. Keyboard-triggered actions never animate.
- **Easing**: enter/exit → `--ease-out: cubic-bezier(0.23, 1, 0.32, 1)`; in-place move/shape → `--ease-in-out: cubic-bezier(0.77, 0, 0.175, 1)`; hover/color → `ease`; constant (marquee, progress) → `linear`; default → ease-out. ⛔ Never `ease-in`. Drawer → `--ease-drawer: cubic-bezier(0.32, 0.72, 0, 1)`.
- **Duration**: press 100–160ms · tooltip/small popover 125–200ms · dropdown/select 150–250ms · modal/drawer 200–500ms · total budget <300ms unless justified. Exit faster than enter.
- **Springs**: drag momentum / "alive" elements / interruptible gestures → `{type:"spring", duration:0.5, bounce:0.2}` or `{mass:1, stiffness:100, damping:10}`; bounce 0.1–0.3 (usually omit); interruption keeps velocity (keyframes reset to zero). Apple response/damping: move 1.0/0.4s · rotate 0.8/0.4s · drawer 0.8/0.3s.
- **Details**: press `scale(0.97)` (0.95–0.98) + `transform 160ms ease-out`; ⛔ never enter from `scale(0)` → use `scale(0.95) + opacity:0`; popover scales from trigger origin (modal stays center); stagger 30–80ms; crossfade blur ≤20px.
- **Component details**: tooltips — first open delays, subsequent hovers skip delay + animation (`data-instant` → `transition-duration: 0ms`); enter states prefer `@starting-style` over JS mount flags (`usage` fallback: `data-mounted` attribute, ⛔ not `useEffect` mount toggle); `clip-path: inset()` recipes — reveal `inset(0 100% 0 0)` → `inset(0 0 0 0)` 200ms ease-out, hold-to-delete 2s `linear` on `:active` then snap back 200ms ease-out, image reveal on scroll (`inset(0 0 100% 0)` + `useInView {once:true}`); prefer `translateY(100%)` percentages (relative to own size) over px.
- **GPU discipline**: animate only `transform`/`opacity`; ⛔ never drive children via inherited CSS variables; Framer Motion `x/y/scale` shorthand is not hardware-accelerated — pass the full `transform`. Replace: `width/height/padding` → `scale()` · `top/left/margin` → `translate()` · `display/visibility` → `opacity` · `box-shadow` → `filter: drop-shadow()`. Frame budget 16.7ms @60fps / 8ms @120Hz; `will-change` only after measured jank.

**Motion review** — default to flagging; approval is earned, not assumed. Instant-flag triggers: `transition: all` · `scale(0)` · `ease-in` in UI · animating keyboard actions · >300ms without reason · popover `transform-origin: center` · keyframes on high-frequency elements · animating layout properties · FM `x/y/scale` shorthand · parent CSS variable driving child transforms · missing `prefers-reduced-motion` · hover without gate · symmetric press/release duration · no stagger on grouped entrance. Fix order: delete → reduce → fix easing → fix origin/physics → make interruptible → move to GPU → make asymmetric → polish (blur/stagger/`@starting-style`/spring) → a11y coherence. Output: one `| Before | After | Why |` table + layered verdict (feel-breaking → simplifications → performance → interruptibility → origin/cohesion → a11y) ending in explicit **Block / Approve**; findings carry `file:line`.

### Step 5: Build Validation (3-pass)

After implementation, run:

**Pass 1: design-review**
- Anti-patterns detected and removed
- Visual hierarchy established (primary → muted → faint)
- Spacing tightness checked (8pt grid)
- Product-fit validated

**Pass 2: ux-baseline-check**
- Loading states for all async components
- Empty states defined
- Error states defined
- Edge cases covered

**Pass 3: ui-polish-pass**
- Spacing tightened, alignment checked
- Visual finish improved (shadows, borders, radius)
- WCAG contrast check (4.5:1 minimum)
- Responsive behavior verified

## Output Contract

- Layout plan (annotated)
- Components with tokens, 4 states, className prop
- Token files: design-tokens.css, tailwind.config.js, theme.md
- Validation report: Pass/Fail per pass, final score X/10

## Anti-Patterns (NEVER)

- Purple/blue AI gradients
- Floating cards without clear information boundaries
- Mixed visual languages in same view
- Hardcoded hex values
- Motion without reduced-motion alternative
- Stacked same-surface sections without separation
