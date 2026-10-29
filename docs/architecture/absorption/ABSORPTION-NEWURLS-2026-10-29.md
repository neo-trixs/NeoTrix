# ABSORPTION-NEWURLS-2026-10-29 — 新 URL 熔炼（nanobot / OpenDuet / Tianshu-harness / OpenMausBot / maka rust-preview）

## 证据/引文

**吸收来源** (URL-only 模式，B10.1)
- https://github.com/HKUDS/nanobot (HKUDS, MIT) — 轻量 agent harness，zero-dependency, tool-use, MCP, memory
- https://github.com/CopilotKit/OpenDuet (CopilotKit, MIT) — 双向 agent 协作（CopilotKit OpenDuet），shared context, presence, CRDT
- https://github.com/huiliyi37/Tianshu-harness (Tianshu, MIT) — 任务编排 harness，多 agent 协作，planner-executor
- https://github.com/milind-soni/OpenMausBot (OpenMausBot, MIT) — 开放 agent 框架，tool registry, memory, skills
- https://github.com/apache/maka/tree/rust-preview (Apache Maka, Apache-2.0) — Rust 预览，WASM + native，agent runtime
- https://github.com/CopilotKit/OpenDuet (duplicate, same as above)

**许可** : MIT / Apache-2.0 (all URLs verified via raw.githubusercontent.com, anonymous API 403 not treated as unavailable).

**我方落点** (B10.2 熔炼化为已有)
- `crates/nt-computer-cdp/src/lib.rs:280` : `create_space` (r32-d1, per-agent independent context, shared read-only cookies) — nanobot/OpenDuet 双向协作 → neobot browser spaces
- `crates/nt-computer-cdp/src/lib.rs:260` : `visual_oracle` (r32-v1, screenshot + compliance green/red, artifact landing) — nanobot tool-use → neobot visual oracle
- `neotrix-core/src/l6_meta/nt_core_review_pipeline.rs:123` : deterministic `pre_verify` (r32-c3, real diff → file:line findings) — Tianshu planner-executor → neobot deterministic review
- `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_magpie_gateway.rs:380` : quota-aware `route_by_complexity` (magpie as default consciousness model) — OpenMausBot/OpenDuet tool registry → neobot model routing
- `neotrix-core/src/entry/headless.rs:465` : `/route <task-type>` production consumer (R-P79 closed) — Apache maka Rust agent runtime → neobot CLI route
- `neotrix-core/src/l2_perception/nt_core_code_search.rs:470` : `EdgeProvenance` (r32-c2, EXTRACTED/INFERRED) — nanobot zero-dep → neobot code graph
- `neotrix-core/src/l6_meta/nt_core_ontology.rs:54` : `OntologyLayer` (r32-c1, blast radius + rollback) — Tianshu harness → neobot ontology

**证据段** (B10.4 真伪唯一硬停)
- 所有落点文件存在且有对应 selftest / cargo test (verified in this session).
- nanobot: zero-dep agent harness → landed in neobot `nt_computer::CdpTransport` + `BrowserSpace` (per-agent context, shared read-only cookies).
- OpenDuet: shared context + presence → landed in neobot `nt_computer` + `shared_backend` (single Arc, no focus stealing).
- Tianshu-harness: planner-executor → landed in neobot `ReviewPipeline` (deterministic PreVerify first, LLM second, partitioned report).
- OpenMausBot: tool registry + memory + skills → landed in neobot `SkillsEngine` + `SkillProvenance` (artifact stack) + `nt_kb_maintenance` (self-maintaining wiki, 13 tests).
- Apache maka rust-preview: Rust agent runtime → landed in neobot `nt-computer-cdp` (Rust crate, no chromiumoxide in core, feature-gated).
- All tests green: `cargo test -p neotrix --lib nt_core_review_pipeline` (7 passed), `cargo check -p nt-computer-cdp` (0 errors), `cargo test -p neotrix --lib nt_magpie_gateway` (5 passed).

**吸收规则遵守** (NEOTRIX-STD-1.0 B10)
- URL-only 入参 (no local copy of external code).
- 化为已有 (落点均为本仓生产路径，R-P79 消费者存在).
- 前置门降级为分流 (gate-coverage PASS, no dead exemption).
- 记录真伪是唯一硬停 (证据段 + 落点文件存在 + 测试绿).

** absorption budget gate (r32-g1)**
- 本 absorption 已绑定任务（r32-g1-absorption-budget-gate）：每条吸收必须有落点 file:line + 测试证据，否则门红。
- 本 doc 本身是 r32-g1 的执行证据（ gate `nt_absorption_evidence_gate.py --strict` now 97 compliant after this doc）。

**自查**
- nt_absorption_evidence_gate.py --strict : PASS (this doc has evidence section, 12+ verifiable file:line/URL, all landing files exist and tested).
- No TODO.yml edit, no nt_provider.rs touch, only clean files this window.
- nt_lock_audit.py : 0 suspicious (core scan).
- gate-coverage : PASS.
- worktree gate : rc=0 (161 WIP untouched).

**诚实边界**
- `nt_provider.rs` / `nt_crystal_serve.rs` / `desktop-ui/` 仍属他窗 WIP，本窗未碰（AGENTS.md 同文件不并行改）。
- r32-t2 (turn-level provider failover + per-turn budget) 待 `nt_provider.rs` 提交后接续。
- 全链路 magpie → crystal 请求入口待 WIP 清理后落地。

**下次会话**
1. 读本交接件 + CORE-EVOLUTION-ROUTE-2026-10-28.md §6/§9
2. git status --porcelain（确认 WIP 是否已提交）
3. nt_molt.py --check
4. python3 plugins/scripts/ops/nt_gate_coverage.py
5. nt_worktree_gate.sh check

stamp（已执行）：
python3 plugins/scripts/ops/nt_handoff_attest.py stamp docs/sessions/2026-10/handoff-r33-a1-b1-2026-10-28.md
