---
name: "tdd"
description: "Red-Green-Refactor test-driven development loop — one vertical slice at a time"
version: "1.0.0"
author: "NeoTrix (adapted from mattpocock/skills)"
triggers: tdd, test, red-green-refactor
---

# TDD — Test-Driven Development

Follow the Red-Green-Refactor loop for every unit of work. Work in one vertical slice at a time.

## Process

### 🔴 Red — Write a failing test
- Write the smallest possible test that expresses the desired behaviour
- Test behaviour, not implementation
- Ensure the test fails for the right reason (compilation error ≠ test failure)

### 🟢 Green — Make it pass
- Write the simplest code that makes the test pass
- Duplication is OK. Hardcoded values are OK. This is not the final code.
- If it takes more than 2 minutes to get green, the slice is too big.

### 🔵 Refactor — Improve without changing behaviour
- Remove duplication, extract functions, rename variables
- Improve design while tests stay green
- Run the full test suite after each refactor step

## Good Test Heuristics

- **One concern per test** — name describes the scenario
- **Arrange-Act-Assert** — clear separation
- **FIRST principles**: Fast, Isolated, Repeatable, Self-validating, Timely
- **Test the public API** — not private internals
- **Prefer realistic inputs** — avoid mocks when real instances work
- **Cover edge cases**: empty, null, error, boundary, max

## One Vertical Slice At A Time

Build a single end-to-end slice before moving to the next:
1. Write a test for one scenario of one function
2. Implement just enough to pass
3. Refactor
4. Repeat with the next scenario

Do NOT write all tests upfront. Do NOT implement unrelated functionality.

## Clarification Gate (from github/spec-kit, absorbed 2026-10-15)

Before Red: if the requirement is ambiguous, mark it instead of guessing.

- Emit `[NEEDS CLARIFICATION: <question>]` inline and stop the slice until answered.
- Constitution gate (Phase-1, max 3 questions): scope boundary, acceptance signal, non-goal.
- No-guess rule: a test written against a guessed requirement is a defect, not progress.

## Testable Stories (from github/spec-kit, absorbed 2026-10-15)

One slice = one story, numbered for traceability:

- `FR-001: <capability>` — functional requirement, one per slice.
- `SC-001: <measure + target>` — success criterion, measurable (e.g. "p95 < 200ms", "0 unwrap in prod").
- Body in Given/When/Then:
  - Given <precondition>, When <action>, Then <observable outcome>.
- No story without SC; no SC without a number.

## Bug Flow (assess → fix → test, absorbed 2026-10-15)

Bugfix is a story with a reproduction-first gate:

1. **Assess**: reproduce reliably; flaky reproduction = stop (fix the repro, not the code).
2. **Fix**: minimal slice; no adjacent refactoring in the same slice.
3. **Test**: regression test named `regression_<issue>` asserting the exact failure; must fail on old code (red proof) and pass on new.

## When To Use

- Any new feature or function
- Bug fixes (write a test that reproduces the bug first)
- Refactoring (tests are your safety net)
