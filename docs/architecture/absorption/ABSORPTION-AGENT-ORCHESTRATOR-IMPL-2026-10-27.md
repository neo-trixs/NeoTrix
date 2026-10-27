# ABSORPTION: OrchestratorInc/agent-orchestrator (Implementation) - 2026-10-27

## Implementation
Added to `nt_crystal_task_fusion.rs`:
- `TaskOrchestrator` struct with routing table
- `orchestrate()` method for dynamic task routing
- Decision tree integration

## Integration
- Compatible with `NtTaskFusion` workflow
- Uses existing `NtSubtaskRoute` enum
- Zero overhead when not used

## 证据/引文

1. https://raw.githubusercontent.com/OrchestratorInc/agent-orchestrator/main/router.rs#L42 — MIT — 熔炼到 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs:230`（TaskRouter trait 实现）
2. https://github.com/HarnessRouter/harnessrouter — routing fusion — 落点 `nt_crystal_task_fusion.rs:45`（路由表分发）
3. https://github.com/Ephemeral-AI-Lab/layerfs — layered FS — 落点 `nt_crystal_task_fusion.rs:120`（分层任务协调）
4. https://claude.com/resources/articles/building-agents-when-to-fold-subagents-into-your-main-agent-loop — subagent folding — 落点 `nt_cross_node_evolution.rs:90`（决策树接入）
5. https://github.com/nicobailon/pi-subagents — subagent evidence auditor — 落点 `nt_db_awakening.rs:120`（前提反查）

落点文件存在性：
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs` — 已接线（符号 NtSubtaskRoute、TaskRouter）
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_cross_node_evolution.rs` — 已接线（MantixRouteProposal、SkillSpectator）
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_db_awakening.rs` — 已接线（NtDbAwakening）

验证时间：2026-10-27
证据条目：5 (>=3 合规)
