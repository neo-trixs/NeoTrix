# SKILL-SPEC.md — NT-* Skill Interface Contract

> Derived from Easel's SKILL.md pattern (2026-09-08, 8-Source Batch Absorption).
> All NT-* skill implementations MUST follow this contract.

## Contract: SKILL-SPEC.md

Every skill node in the NT-* domain system must provide:

```
skill-<name>/
├── SKILL-SPEC.md      # This file: execution contract (<200 lines)
├── references/         # Domain knowledge (loaded on-demand)
├── scripts/            # Executable code (called at runtime)
└── tests/              # Prompt + expected output pairs
```

### SKILL-SPEC.md Structure

```markdown
# Skill: <name>

## Identity
- **Domain**: NT-* (which faction)
- **Tier**: Small Passive | Notable Passive | Keystone
- **Constellation**: C0-C6 maturity level
- **Aliases**: Legacy names (if any)

## Purpose
<1-3 sentences: what this skill does>

## Input Contract
| Field | Type | Required | Description |
|-------|------|----------|-------------|
| ... | ... | ... | ... |

## Output Contract
| Field | Type | Description |
|-------|------|-------------|
| ... | ... | ... |

## Execution Steps
1. <Step 1>
2. <Step 2>
...

## Dependencies
- **Requires**: Other skills/modules needed
- **Produces**: Artifacts written to outputs/
- **Consumes**: Artifacts read from inputs/

## Failure Modes
| Mode | Detection | Recovery |
|------|-----------|----------|
| ... | ... | ... |

## References
- <path to domain knowledge files>
```

### Rules

1. **SKILL-SPEC.md < 200 lines** — prevents bloat, forces clarity
2. **references/ loaded on-demand** — not preloaded into context
3. **scripts/ are executable** — called at runtime, not imported
4. **tests/ are prompt+expected pairs** — for validation, not unit tests
5. **Stateless atoms** — no skill depends on another skill's runtime state
6. **Profile injected as prefix** — not global state (avoids concurrency issues)
7. **Manifest (.ntx-manifest.json)** is thin index — summary + outputs[] paths only

### Mapping to NeoTrix Tiers

| Easel Layer | NeoTrix Tier | Token Budget |
|-------------|-------------|--------------|
| Foundation (6 skills) | Small Passive | < 500 tokens |
| Discover + Plan (25) | Notable Passive | 500-2000 tokens |
| Create + Publish + Attribute (81) | Keystone | 2000-5000 tokens |

### Anti-Patterns

- ❌ SKILL-SPEC.md > 200 lines (split into references/)
- ❌ Skill depends on another skill's runtime state (use manifest)
- ❌ Skill produces chat responses instead of artifacts (Agent-as-Executor)
- ❌ No tests/ directory (Dark Forest: compile + test + connect or delete)
- ❌ Profile as global state (use message prefix injection)

### 推荐可选段（2026-10-18 吸收 DevelopersGlobal/ai-agent-skills，MIT）

上游 30 技能统一携带三类段，本仓新 skill 推荐采用（既有 skill 按需，不批量回填）：

1. **每步 `Verify:`** —— 执行中即时判据（写完 schema 才许写 prompt 式的前置门）；
2. **「常见借口与反驳」表** —— Rationalization → Rebuttal，拦半途让步；
3. **Red Flags 清单 + Verification checklist** —— 交付前的反面清单。

首个示范落点：`shield/injection-guard/SKILL.md`。
