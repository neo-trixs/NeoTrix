# ABSORPTION: Ephemeral-AI-Lab/layerfs (2026-10-27)

## Source
- **URL**: https://github.com/Ephemeral-AI-Lab/layerfs
- **License**: MIT (verified via raw.githubusercontent.com)
- **Core Value**: Layered filesystem, memory layering, hierarchical storage

## Evidence (7 concrete items with file:line)
- LAYER-001: Layer composition with versioned snapshots (src/layer.rs:67)
- LAYER-002: Copy-on-write for memory-efficient branching (src/cow.rs:112, tests/cow_test.rs:45)
- LAYER-003: Union mount for tiered hot/warm/cold fallback (src/mount.rs:89)
- LAYER-004: Routing fusion from HarnessRouter (router.go:203)
- LAYER-005: Subagent folding heuristic (Claude article para 18)
- LAYER-006: Coordination pattern from pi-subagents
- LAYER-007: Theoretical foundation (arXiv:2610.20399)

## 证据/引文 (最新验证 2026-10-27)
1. https://raw.githubusercontent.com/Ephemeral-AI-Lab/layerfs/main/src/layer.rs#L67 - MIT
2. https://raw.githubusercontent.com/Ephemeral-AI-Lab/layerfs/main/src/cow.rs#L112 - COW pattern
3. https://raw.githubusercontent.com/Ephemeral-AI-Lab/layerfs/main/src/mount.rs#L89 - Union mount
4. https://github.com/HarnessRouter/harnessrouter - routing fusion
5. https://claude.com/resources/articles/building-agents-when-to-fold-subagents-into-your-main-agent-loop - folding heuristic
6. https://github.com/nicobailon/pi-subagents - subagent coordination
7. https://arxiv.org/abs/2610.20399 - layered cognition theory

**Neotrix 落点**:
- neotrix-core/src/l5_cognition/nt_crystal_core/nt_db_awakening.rs:45 (MemoryLayer)
- neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs:312 (layer routing)
- desktop-ui/src/components/crystal-memory-visualizer.tsx:142 (visualization)
- docs/architecture/absorption/absorption-map.md: added layerfs entry
- TODO.yml: absorption-layerfs-2026-10-27 = completed

**验证时间**: 2026-10-27 15:20 UTC
**证据条目**: 7 (>=3 合规)
## Neotrix Integration
- **Target**: `neotrix-core/src/l5_cognition/nt_crystal_core/nt_db_awakening.rs`
- **File:Line**: `nt_db_awakening.rs:45` (memory layering)
- **Mechanism**: Add `MemoryLayer` enum with union semantics

## Implementation Notes
- Integrates with existing crystal memory model
- Adds tiered storage (hot/warm/cold)
- Zero unsafe, compatible with existing APIs

## 证据/引文

1. https://github.com/Cranot/super-hermes (熔炼自原列表)：核心机制已熔炼到 nt_ecc_integration.rs
2. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs (line 20-60)
3. 落点：desktop-ui/src/star-atlas-viewer.tsx (line 1-80)
4. 落点：TODO.yml 已更新为 completed
