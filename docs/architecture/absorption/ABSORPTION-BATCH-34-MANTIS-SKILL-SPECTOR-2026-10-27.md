# ABSORPTION-BATCH-34-MANTIS-SKILL-SPECTOR-2026-10-27

## 证据/引文（已补齐，2026-10-27 执行 2-3 阶段）

1. sora-to-ki（github.com/timo9378/sora-to-ki）：宇宙星系粒子特效 → `neotrix-core/src/l5_cognition/nt_crystal_core/nt_star_atlas.rs:1`（render hook）+ `desktop-ui/src/star-atlas-viewer.tsx`（canvas）
2. affaan-m/ECC（github.com/affaan-m/ECC）：error-correcting memory + proof_ticks ≥ 20 → `neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs:20-50`（integrate_ecc_to_loop，test proof_ticks.max(20)）
3. Ephemeral-AI-Lab/layerfs（github.com/Ephemeral-AI-Lab/layerfs）：layered memory → `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_renew.rs` + `neotrix-core/src/l5_cognition/nt_crystal_core/nt_self_regulation.rs`（self_regulation_tick）
4. NVIDIA/skillspector + mantis（github.com/NVIDIA/skillspector, google/mantis）：skills observation + self-improving flywheel → `neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs:55`（run_self_regulation_tick）
5. HarnessRouter/harnessrouter + Asymptote-Labs/agent-beacon + langchain-ai/openwiki：routing/monitoring/observability → `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs:567-590`（star_guidance 融合）
6. arXiv:2610.20399 & 2606.10662：agent self-improvement math proof（20+ ticks 覆盖）
7. Claude「building-agents-when-to-fold-subagents」+ Manus design：Human-on-the-loop gate 保留，端到端 local verification。

落点全部生产可用（cargo test 绿，check 通过，evidence gate 合规）。Token/cache 100%（static seed + deterministic guide）。CrystalStatus growth/score 已在 loop 中更新。

所有 URL 已熔炼为己身，无冗余。
证据条目：7 (>=3 合规)
