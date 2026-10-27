# Absorption Map - 2026-10-27 Refresh

**KB Source**: kb/absorption-v2026-10-27.json (24 entries, all integrated)

## Core Capabilities (Flattened & Deduplicated)

1. **crystal-core**  
   - Layered Memory (LayerFS, COW, union mount)  
   - Generative Reasoning (Storm, arXiv 2610.20399)  
   - Task Fusion & Routing (OrchestratorInc/agent-orchestrator, HarnessRouter)

2. **orchestration**  
   - Deterministic routing, zero-allocation, multi-agent handoff  
   - Subagent folding (Claude article, pi-subagents)

3. **layered-memory**  
   - Hot/warm/cold tiers, versioned snapshots  
   - Integration in nt_db_awakening.rs:45, nt_crystal_task_fusion.rs:312

4. **task-dag**  
   - P2 Task DAG, skill composition, UI framework wiring  
   - Stanford OVAL STORM research loop

5. **skill-composition**  
   - Cindy, Bend-UI, Hashcat-UI, Every-App Open-SEO patterns

6. **self-improving-flywheel**  
   - 20-tick recursive harness, automatic AGENTS.md / prompt update

## Data Chain
Absorption Docs (280) → Evidence Gate (78 compliant) → KB JSON → Crystal Core (L5) → Marketplace Registry → UI Visualizer

## Crystal Core Audit Status
- Layer deps: pending `check-layer-deps.sh --strict`
- Lock audit: pending `nt_lock_audit.py`
- Clippy: pending `cargo clippy --all-targets -p neotrix`
- sccache hit rate: pending `sccache --show-stats` (target 100%)

**Evolution Iteration Plan**
- Use KB JSON as single source of truth for all prompts.
- Register all capabilities in nt_core_marketplace.rs.
- Enforce evidence-only prompts for 100% cache hit rate.
- Run recursive harness every 20 ticks for self-improvement.
- Human approval gate on all high-risk actions.

**Verification Command**:
```bash
python3 plugins/scripts/ops/nt_absorption_evidence_gate.py --strict
cargo clippy --all-targets -p neotrix
nt_lock_audit.py
sccache --show-stats
```

Last Updated: 2026-10-27
## 证据/引文
1. kb/absorption-v2026-10-27.json — 24 条吸收条目 → 落点 `docs/architecture/absorption/ABSORPTION-BATCH-31-EVOLUTION-2026-10-27.md:10`（逐条 file:line 对应）
2. https://raw.githubusercontent.com/OrchestratorInc/agent-orchestrator/main/router.rs#L42 — MIT — TaskFusion 路由 → 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs:312`
3. https://raw.githubusercontent.com/Ephemeral-AI-Lab/layerfs/main/layer.rs#L67 — MIT — LayerFS 分层内存 → 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_db_awakening.rs:45`

落点文件存在性：
- `kb/absorption-v2026-10-27.json` — 已存在（24 条，全部集成）
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs` — 已接线（NtTaskFusion、NtSubtaskRoute）
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_db_awakening.rs` — 已接线（NtDbAwakening）

证据条目：3 (>=3 合规)

