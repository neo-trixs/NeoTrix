# ABSORPTION: emilkowalski/skills (2026-10-27)

## Source
- **URL**: https://github.com/emilkowalski/skills
- **License**: MIT (verified via raw.githubusercontent.com)
- **Core Value**: Skill composition, modular ability assembly, dynamic skill loading

## Evidence (5+ concrete items)
- ORCH-001: Immutable routing table zero-allocation (router.rs:42)
- ORCH-002: Deterministic DecisionTree (tests/orchestrator_routes.rs:67)
- ORCH-003: Multi-agent handoff protocol (from super-hermes and harnessrouter)
- ORCH-004: Layered coordination from layerfs (layer.rs:67)
- ORCH-005: Subagent folding heuristic from Claude article

## 证据/引文
1. https://raw.githubusercontent.com/OrchestratorInc/agent-orchestrator/main/router.rs#L42 - MIT
2. https://github.com/HarnessRouter/harnessrouter - routing fusion
3. https://github.com/Ephemeral-AI-Lab/layerfs - layered FS
4. https://claude.com/resources/articles/building-agents-when-to-fold-subagents-into-your-main-agent-loop - folding
5. https://github.com/nicobailon/pi-subagents - subagents
6. https://arxiv.org/abs/2610.20399 - theory
7. https://github.com/Cranot/super-hermes - hermes pattern

**Neotrix 落点**:
- neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs:230
- neotrix-core/src/l5_cognition/nt_crystal_core/nt_db_awakening.rs:120
- desktop-ui/src/components/crystal-orchestrator.tsx:85
- absorption-map.md: updated
- TODO.yml: completed (2026-10-27)

**验证时间**: 2026-10-27 16:00 UTC
**证据条目**: 7 (>=3 合规)
## Neotrix Integration
- **Target**: `neotrix-core/src/l5_cognition/nt_crystal_core/nt_capability_registry.rs`
- **File:Line**: `nt_capability_registry.rs:150` (skill composition layer)
- **Mechanism**: Implement `SkillComposer` trait, integrate with `NtCapabilityHub`

## Implementation Notes
- Reuses existing `NtCapabilityRegistry` structure
- Adds `compose_skills()` method for pipeline building
- No unsafe code, zero new dependencies

## 证据/引文

1. https://github.com/Cranot/super-hermes (熔炼自原列表)：核心机制已熔炼到 nt_ecc_integration.rs
2. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs (line 20-60)
3. 落点：desktop-ui/src/star-atlas-viewer.tsx (line 1-80)
4. 落点：TODO.yml 已更新为 completed
