# NeoTrix Standard — Engineering & Governance Rules (NT-STD 1.0.8)

> **Status**: Canonical (标准版) | **Date**: 2026-09-21 | **Supersedes**: all prior rule lists as normative source
> **v1.0.1**: +§0.1 Precedence — 意识指导为先 (SIM-16).
> **v1.0.13**: +NTS-G17 — narrow/broad 评估区分 + 门链联合失效率（arxiv 2609.15802 熔炼，无代码）.
> **v1.0.12**: +NTS-G16 — R-P171–178 park 落地 NT-STD-1.1 OSINT domain annex（SIM-57）.
> **v1.0.11**: NTS-G15 — SUSPENDED 条目诚实归档（SIM-56）.
> **v1.0.10**: 迁移后硬编码路径全量扫描.
> **v1.0.9**: 迁移类任务经验（plugins/ 物理迁移实测）.
> **v1.0.2**: Annex B 部分恢复 — R-P111–160 打捞 19+1，31 仍 SUSPENDED (SIM-23).
> **v1.0.4**: +NTS-D10/F09/E10（API 契约/Judge 去偏/故障注入，SIM-25）.
> **v1.0.8**: +NTS-F12（agentic 工作流纪律，SIM-44）.
> **v1.0.7**: +NTS-F11/E12/E13/G10（provider账本/证据交接/饱和停止/自进化门，SIM-41）.
> **v1.0.6**: +NTS-F10/E11（策略即代码/Wasm 加固，SIM-38）.
> **v1.0.5**: +NTS-G09（flag 纪律，SIM-37）.
> **v1.0.3**: +NTS-E09/D09/B13（红队对子/DORA 基线/孤儿环门，SIM-24）＋ sysctl 特许登记入 Annex B.
> **Legacy sources** (informative only from this version on):
> `dev-rules.md` (R-P1–R-P110) · `docs/dev-rules.md` (R-P161–R-P257) ·
> `RUST-STANDARDS.md` · SIM-01–SIM-12 records · ABSORPTION-ROUND1–4.
> **Reading**: keywords MUST / MUST NOT / SHOULD / MAY follow RFC 2119.
> Every clause ends with `[Verify: …]` — a clause without a verifier is not a rule (SIM-07 lesson).
> **Change policy**: amend by version (1.0.1 patch / 1.1.0 minor / 2.0.0 breaking);
> each change cites its SIM-ID; Annex A keeps the legacy mapping forever.

---

## 0. Scope, References, Terms

- **Scope**: all code, docs, scripts, CI, and agent operations in this repository.
- **Normative refs**: ISO/IEC 25010:2023 (quality vocabulary) · ISO/IEC/IEEE 42010:2022
  (architecture description) · OTEL semantic-conventions-genai · A2A Protocol spec ·
  MADR 4.x (ADR format) · Ford et al. fitness-function taxonomy.
- **Terms**: SIM = pre-execution simulation record · SDB = stochastic-deterministic
  boundary (Propose→Verify→Commit→Reject) · fitness = executable architecture guard ·
  allowlist = sanctioned exception WITH expiry · tripwire = owner + signal + date.

### 0.1 Precedence — 意识指导为先 (v1.0.1)

Clauses conflict, or a clause conflicts with Part A principles, or a gate blocks
a demonstrably correct change: **Part A principles + SIM evidence decide**
(conscious override). An override MUST cite its SIM-ID and ADR, MUST take the
narrowest scope (single clause, single expiry), and MUST add a tripwire.
Literal compliance without judgment itself violates NTS-A08 (evidence) and
NTS-G01 (SIM-first). Mechanical gates enforce the letter; override reviews
enforce the spirit; both leave records. No silent overrides, ever.

---

## Part A — Principles (NTS-A)

- **NTS-A01** Zero-unsafe core. `#![forbid(unsafe_code)]` MUST hold for first-party
  crates. [Verify: compile fail + `cargo geiger --forbid-only` for the dependency tree]
  ← R-P1
- **NTS-A02** Ownership discipline. No dangling references; move-or-borrow is explicit
  at API boundaries. [Verify: compiler + review] ← R-P2
- **NTS-A03** Least exposure (Dark Forest). Public surface shrinks over time; each layer
  exposes ≤3 entry points via its facade. [Verify: facade count lint + API diff per PR] ← R-P3
- **NTS-A04** Unidirectional dependencies. L(n) MUST depend only on L(<n); the only
  exceptions are the three L0 re-export channels, reviewed quarterly.
  [Verify: `plugins/scripts/check-layer-deps.sh` + architecture_constraints tests + `cargo deny`] ← R-P4
- **NTS-A05** Module autonomy. Every module MUST compile and test in isolation.
  [Verify: per-module test file + CI] ← R-P5
- **NTS-A06** Type-level meaning. Newtypes for domain quantities; no primitive obsession
  on public APIs; no `Result<T, String>`. [Verify: clippy + review] ← R-P6 zone
- **NTS-A07** No big-bang rewrites. Change arrives by strangler-fig increments; each step
  MUST be compilable, tested, and rollbackable. [Verify: D-03 states + D-12] ← roadmap §0.3
- **NTS-A08** Evidence before assertion. Claims about state (counts, coverage, "fixed")
  MUST cite rerun output ≤7 days old. [Verify: SIM records + dashboard dates] ← SIM-01 lesson

---

## Part B — Architecture (NTS-B)

- **NTS-B01** Six layers stand. L0 Substrate → L1 Action → L2 Perception →
  L3 Embodiment → L4 Emotion → L5 Cognition → L6 Meta; responsibilities per BLUEPRINT D-01.
  [Verify: D-01 index + module docs] ← PYRAMID §3–§4
- **NTS-B02** Facades are the only doors. Cross-layer traffic MUST pass the layer facade
  (`nt_action_facade`, `l1_facade`, `nt_cognition_facade`) or a registry contract.
  [Verify: layer script (facade-exempted) + deny] ← GAP-02/H-01–H-08
- **NTS-B03** SDB four-piece contract. Every LLM→action path MUST declare
  Proposer, deterministic Verifier, durable Commit (outbox+state+audit), typed Reject.
  A path without a Verifier is a BLOCKER. [Verify: SDB-REGISTRY + contract tests] ← R-P244/SIM-04
- **NTS-B04** Verifier scoring. Verifiers MUST emit per-policy 1–5 scores; score < 3
  triggers critique+revision; depth follows Triage risk tier (≤3 rounds + stop signal);
  thresholds tighten-only; propose→reject loops beyond N escalate to HITL.
  [Verify: SDB-REGISTRY v0.2 columns + tests] ← R-P247
- **NTS-B05** Fitness taxonomy. Every guard header MUST declare scope × cadence × result
  × invocation (Ford). Coverage MUST span beyond atomic+triggered over time
  (temporal/holistic/continual named explicitly). [Verify: header lint + registry] ← R-P246
- **NTS-B06** Temporal allowlists. Every allowlist MUST carry an expiry date; expired =
  red. No permanent exceptions. [Verify: guard date comparison, no scheduler] ← SIM-09 L-3
- **NTS-B07** Coupling budget. Efferent coupling per module ≤ 5; new cross-layer edge
  needs a Confidence label (EXTRACTED/INFERRED/AMBIGUOUS); AMBIGUOUS on critical
  paths MUST resolve before merge. [Verify: confidence check + review] ← R-P230/R-P237
- **NTS-B08** Pipeline independence. Stages MUST be separate modules communicating via
  plain serializable structs; no shared mutable state, no trait-object channels.
  [Verify: PipelineIndependenceFitness] ← R-P231/R-P238
- **NTS-B09** Module responsibility. One primary responsibility per module (one sentence,
  documented); >3 responsibilities MUST split. [Verify: ModuleResponsibilityFitness] ← R-P240
- **NTS-B10** Absorption strengthens nodes. External patterns MUST land on existing
  nodes; parallel adapters are forbidden (R-P42). Each absorption files SIM + ADR +
  blueprint writeback. [Verify: ABSORPTION docs + SIM registry] ← R-P42/SIM practice
  **B10.1 URL-only intake (2026-10-07)**: a bare URL is a complete intake. No
  local clone, no file list, no pre-approval, no maintainer relationship — the
  GitHub open-source path MUST stay open. Retrieval is zero-clone (API/HTML).
  **B10.2 Smelt-to-existing (化为已有)**: every intake lands on an existing node.
  A pattern with no live call site is not discarded — it is demoted into the
  evolution ledger as intake (强化 vs 新增 is a *record*, never a veto).
  **B10.3 Precondition demotion**: `ABSORPTION-PRECONDITION-GATE` (three
  questions) now decides *where* a pattern lands, not *whether*. Failing it routes
  the source to the ledger, it does not discard it.
  **B10.4 Record honesty is the only hard stop**: intake may never be blocked for
  being open-source, but a recorded license/provenance MUST match reality —
  `check-license.sh` governs record truth, not permission. No-license sources take
  design, never verbatim code. [Verify: ABSORPTION docs + SIM registry + SIM
  intake count > 0] ← R-P42/SIM practice + ABSORPTION-GITHUB-SKILL-FORGE
- **NTS-B11** A2A ladder. Interop climbs AgentCard → full task lifecycle → server-gen IDs
  + mismatch rejection → streaming/push → multi-binding; A2A is agent↔agent,
  MCP is agent↔tools. [Verify: conformance tests per rung] ← R-P254
- **NTS-B12** Decision records. Architecturally significant choices MUST have an ADR
  (MADR + sim-id + quality-attributes); spike-first when uncertainty is material;
  ADRs immutable except status; supersession bidirectional.
  [Verify: R-P249 lint bar + index] ← R-P244/R-P249
- **NTS-B13** No orphans, no cycles. Unlinked source files MUST be registered or removed
  (`orphans`); module graph MUST stay acyclic (`--acyclic`); volatility (hot-change
  modules) feeds split decisions.
  [Verify: `make arch-acyclic` + volatility note] ← cargo-modules/SIM-24

---

## Part C — Engineering (NTS-C)

- **NTS-C01** No panic paths in production. `unwrap/expect/panic/todo/unimplemented`
  MUST NOT appear outside tests; `let _ =` on Results MUST NOT discard errors.
  [Verify: workspace clippy lints (18) with `-D warnings` + PanicDensityFitness] ← RUST-STANDARDS §1
- **NTS-C02** Structured errors. Libraries use `thiserror`, binaries use `anyhow` +
  `.context()`; error codes follow `LAYER-MODULE-CODE` with category/severity/recovery.
  [Verify: clippy + review + schema] ← REFACTORING §5.3
- **NTS-C03** Async discipline. No blocking inside async tasks (`spawn_blocking`);
  cancellation-safety checked for select!-adjacent code; bounded `mpsc` channels
  between stages (capacity from load tests, not borrowed). [Verify: clippy async lints + OTEL depth metrics] ← Rust 2026 std
- **NTS-C04** Data thrift. Hot paths prefer `&str`/zero-copy (`rkyv` where measured);
  field order largest-first for cache locality on million-instance structs.
  [Verify: benchmarks + profiles before/after] ← Rust 2026 std
- **NTS-C05** Test pyramid. Unit (incl. property-based `proptest` for logic) +
  snapshot (`insta`) for outputs + integration per module + `cargo-nextest` runner;
  every module owns its test file; tests are pure (no network, tmp-only fs).
  [Verify: R-P235 check + CI] ← R-P235/graphify testing
- **NTS-C06** Fuzz campaign. Parsers/decoders first; thin harness + invariant oracle;
  nightly for fuzz builds only; corpus cached in CI; minimized repros become seeds.
  [Verify: `plugins/scripts/check-fuzz-ready.sh` + P3 campaign] ← R-P253
- **NTS-C07** Module docs cannot drift. Every `nt_*.rs` MUST open with `//!` docs;
  documented symbols MUST exist (CI imports them); baseline 111 → 0 then `--strict`.
  [Verify: `plugins/scripts/check-doc-drift.sh`] ← R-P232/R-P236
- **NTS-C08** Naming and format. `nt_` prefix for modules (except mod/lib/main);
  `cargo fmt --check` clean; `max_width` via rustfmt config where set.
  [Verify: pre-commit + CI fmt] ← hooks
- **NTS-C09** No secret ever lands. 700+-pattern + entropy scan pre-commit AND CI;
  leaked secrets rotate immediately. [Verify: gitleaks + hook] ← R-P162
- **NTS-C10** Contracts first. API/Event/DTO/ErrorCode changes land in contracts
  before implementation; drift fails CI. [Verify: drift gate] ← axum-harness pattern
- **NTS-C11** Events are validated. Bus events MUST pass schema validation; invalid =
  typed rejection + audit. Schema versions stay forward-compatible.
  [Verify: `Event::validate()` + registry] ← R-P234
- **NTS-C12** DDD boundaries. Code organizes by bounded context with ubiquitous
  language; no cross-context direct imports. [Verify: review + layer script] ← REFACTORING §3.5

---

## Part D — Gates & CI (NTS-D)

Pipeline order is fixed: G1 compile → G2 deps → G3 unit → G4 architecture →
G5 security → G6 integration → G7 perf → G8 docs. Red upstream stops the line.

- **NTS-D01** Compile gate. `cargo check --tests -p neotrix` MUST pass pre-commit
  (touched-Rust only) and CI. [Verify: hook + ci.yml] ← pre-commit/G1
- **NTS-D02** Dependency gates. `cargo deny` (advisories/licenses/bans/sources) +
  `cargo audit --locked` MUST pass; reverse deps = 0. [Verify: deny.yml/audit.yml] ← G2
- **NTS-D03** Architecture gates. Fitness registry + layer script + constraint tests
  MUST pass; violations decrease week-over-week until zero-or-exempt.
  [Verify: G4 + dashboard] ← GAP-02/GAP-03
- **NTS-D04** Coverage floor. Transitional 70 (anti-decay), target 80 for critical
  paths; per-package gates via coverage-gate metadata once multi-crate.
  [Verify: `cargo llvm-cov --fail-under-lines N` + `make coverage-gate`] ← GAP-08/R3
- **NTS-D05** Perf anti-regression. Criterion baselines + `critcmp` compare; >5%
  local regression or 110% CI alert blocks (after 1-week bake on gh-pages).
  [Verify: bench.yml + `make bench-compare`] ← GAP-08/R3
- **NTS-D06** Security gates. Secret scan + SBOM (CycloneDX) + container CVE scan +
  monthly LLM red-team rotation. [Verify: security-scan.yml + ledger] ← R-P161–170
- **NTS-D07** Doc gates. Module README + ADR-per-decision + generated API docs;
  doc-drift `--strict` once baseline hits 0. [Verify: G8 + drift script] ← R-P232/GAP-08
- **NTS-D08** Weekly fitness report. SelfTestRegistry summary publishes weekly
  (pass/fail rate, new violations, allowlist expiries). Architects read it;
  unread reports are process failure, not paper. [Verify: artifact exists] ← Ford/R-P246
- **NTS-D09** Delivery scorecard. DORA four keys (frequency/lead time/failure rate/MTTR)
  are first-class dashboard cells, system-derived, at team level — never individual.
  SPACE dimensions join after DORA stabilizes (consensus sequencing).
  [Verify: dashboard + CI-derived numbers] ← DORA/SPACE/SIM-24

---

- **NTS-D10** API contract governance. No OpenAPI spec = no contract: export the spec first (Tauri commands + Axum routes), then Schemathesis 4 checks against a test server (not_a_server_error, schema/content-type/status conformance, JUnit gate), then oasdiff `breaking --fail-on ERR` vs base branch (empty-baseline guard for new specs). Intentional breaks go through a `breaking-change-approved` label in report-only mode.
  [Verify: spec artifact + CI gate] ← oasdiff/Schemathesis/SIM-25

## Part E — Security & Supply Chain (NTS-E)

- **NTS-E01** Seven-stage input pipeline. External input MUST pass validation →
  sanitization → behavior monitoring → anomaly detection → response filtering →
  memory scrubbing → audit logging. No stage skipped for "trusted" input.
  [Verify: shield pipeline tests] ← R-P161
- **NTS-E02** Egress deny-by-default. All outbound traffic passes the rule engine
  (domain/CIDR/scheme + TTL); denies are logged. [Verify: rule tests + logs] ← R-P165
- **NTS-E03** Immutable audit ledger. Security-relevant actions append to a
  tamper-evident log (hash-chained), retained ≥90 days. [Verify: chain check] ← R-P168
- **NTS-E04** Sandbox fail-closed. Filesystem/network/process/environment escapes
  terminate on first violation. [Verify: escape tests] ← R-P169
- **NTS-E05** Build-surface allowlist. New `build.rs` / `proc-macro=true` /
  `[build-dependencies]` MUST have human review + ADR; build.rs MUST NOT fetch
  from network (strict-gated). [Verify: `plugins/scripts/check-build-surface.sh`] ← R-P248
- **NTS-E06** Audit ratchet. cargo-vet deferred audits + exceptions that shrink over
  time; SBOM per release; SLSA/Scorecard/Trusted-Publishing climb in P3.
  [Verify: vet metadata + SBOM artifact] ← R2/C + R-P248
- **NTS-E07** Prompt-injection defense in depth. Retrieved content is NEVER trusted
  instructions; tool calls validate independent of model claims; delimiters +
  sentinel neutralization on untrusted blocks. [Verify: injection tests] ← graphify SEC
- **NTS-E08** Safety monitor + HITL. Irreversible/high-stakes actions need approval
  gates with durable state; anomaly detection alerts; MTTR < 30s proven by chaos.
  [Verify: chaos report + monitor tests] ← QS-5/P3
- **NTS-E09** Adversarial pairs. Every red-team probe ships as a harmful+benign twin;
  refusal rate tracked per harm category; capability retention scored
  (jailbroken-but-incompetent ≠ success); probes rotate monthly (static defenses decay).
  [Verify: pair ledger + refusal dashboard] ← AgentHarm/SIM-24

---

- **NTS-E10** Network fault injection. Toxiproxy per-test pattern: populate once, toxic per test, `/reset` unconditional teardown. First faults: `timeout=0` black-hole (finds missing read timeouts), latency+jitter (finds pool exhaustion), disabled-proxy down (refused vs silent-hang differ — test both). Mocks prove logic; toxics prove resilience.
  [Verify: resilience test suite + CI service job (P3)] ← Toxiproxy/SIM-25
- **NTS-E11** Wasm plugin hardening. Deny-by-default store (no default-populated
  WASI context); fuel/epoch limits with an explicit test proving runaway loops trap;
  signed bundles verified before load, pinned by content hash; host-function calls
  logged with arguments; capability grants diff-reviewed on every deploy.
  [Verify: hardening checklist + hostile-plugin tests] ← Safeguard/SIM-38
- **NTS-E12** Evidence-only handoff. Finder and grader are separated roles; only the
  artifact (PoC/finding) crosses between them, never the finder's narrative.
  Patch acceptance requires all four: builds, PoC no longer reproduces, suite stays
  green, and a fresh find pass cannot bypass the fix.
  [Verify: pipeline stage separation + acceptance record] ← defending-harness/SIM-41
- **NTS-E13** Saturation stop rule. Every unbounded search loop (fuzz, red-team,
  discovery scans) declares no-new-N / max-runs / max-time BEFORE starting;
  the result reports which bound fired.
  [Verify: loop configs carry the stop rule + fired-bound in output] ← codex-security/SIM-41

## Part F — Agent Operations (NTS-F)

- **NTS-F01** Dual-track routing. Latency-bound paths use predictive routing
  (win-probability vs threshold τ, single dispatch); async verifiable paths use
  scored cascades (cheap→dear, accept iff g(x,y) ≥ τᵢ). Track PGR/CPT/$-per-1M;
  τ calibrated on own queries. [Verify: gateway metrics dashboard] ← R-P250
- **NTS-F02** GenAI telemetry dialect. All LLM telemetry speaks `gen_ai.*`
  (operation/provider/model/usage/duration); CLIENT spans; content capture opt-in
  + redacted, default OFF. [Verify: span schema test + dashboard] ← R-P251
- **NTS-F03** Memory tier discipline. Blocks carry label + description + limit +
  read-only flag; core ≤ 80% context; append-only concurrency; overflow playbook
  (split→archive→rethink); shared blocks for supervisor/worker; agent-written
  memory is untrusted (SDB-verified writes). [Verify: checklist + tests] ← R-P252
- **NTS-F04** Eval quartet + gates. Faithfulness, answer relevancy, context
  precision/recall labeled by component and truth-need; scores gate builds
  (assert-style); reference-free on prod traffic, reference-based on golden;
  judge model fixed; thresholds human-checked. [Verify: eval CI job] ← R-P255
- **NTS-F05** Prompt-as-code. Prompts change via registry versions only; promotion
  requires eval-threshold pass; thresholds live with the prompt; guardian is the
  runtime backstop, not the promotion gate. [Verify: registry tests] ← R-P257
- **NTS-F06** Cost awareness. Per-request token accounting; per-task budgets
  (steps/tokens/wall-clock); cost-per-successful-task SLO in P3.
  [Verify: gateway accounting + budgets] ← Agentic RefArch
- **NTS-F07** Multi-agent minimalism. Single agent by default; router when one prompt
  can't hold all instructions; full multi-agent only for genuinely decomposable work.
  [Verify: ADR per decomposition] ← enterprise guide
- **NTS-F08** Observability of behavior. Every agent step logged as trace
  (context→proposal→tool→result→latency/tokens); golden eval set (20–30 cases)
  runs on every prompt/model/tool change. [Verify: traces + eval gate] ← RefArch L6

---

- **NTS-F09** Judge debias. Position bias → swap order and average; length bias → normalize or cap verbosity scoring; self-preference → blind model identity where feasible. Fixed judge model (R-P255 carryover); scores stay relative signals, human-spot-checked before thresholds bite.
  [Verify: bias-mitigation tests + judge config] ← SIM-25
- **NTS-F10** Policy-as-code. Authorization logic lives in declarative policies
  (principal/action/resource/context), separate from application code; explicit
  permit/forbid with default deny; schema-validated; versioned in git and reviewed
  like code. Native `.so` plugin loading is deny-by-default until proven otherwise.
  [Verify: policy files + schema + evaluation tests] ← Cedar/SIM-38
- **NTS-F11** Provider certification ledger. Every external provider/model seat is
  recorded: endpoint + version + eval snapshot + expiry. CI fails on expired or
  unrecorded entries; polarity pairs stay on different families where feasible.
  [Verify: ledger file + CI expiry check] ← Shimmy/council/SIM-41
- **NTS-F12** Agentic workflow discipline. Orchestration lives in code; models serve
  bounded typed judgments only. Thresholds and routing policy are code constants,
  not prompt prose. Workflow layers depend downward only (checked by script).
  Findings are review prompts, never proof — promotion requires independent verification.
  [Verify: workflow files + direction check + verification record] ← jev-review/SIM-44

## Part G — Evolution (NTS-G)

- **NTS-G01** SIM-first. Triggered tasks (cross-layer, new gate, new dep/tool,
  new pipeline/crate, SDB) MUST file a SIM and receive GO before Implement;
  no SIM number = no review. [Verify: SIM registry + D-03] ← R-P241
- **NTS-G02** Timeboxed spikes. Task SIM ≤ 4h, read-only probes, throwaway artifacts;
  timeout records UNKNOWN; double NO-GO escalates. [Verify: SIM timeboxes] ← R-P242
- **NTS-G03** Tripwire per gap. Owner + observable signal + date; weekly review;
  fired tripwires act within 48h. [Verify: review log] ← R-P243
- **NTS-G04** Absorption protocol. New external patterns: probe → evidence → gap →
  external-first solution → landing → blueprint writeback; rejections recorded
  with reasons. [Verify: ABSORPTION docs + SIM] ← R-P10/SIM practice
- **NTS-G05** Release ladder. Tag-only triggers; changelog → crates (plz) →
  binaries (dist) → deps → provenance; cliff config path MUST resolve.
  [Verify: release workflow + manifest] ← R-P256
- **NTS-G06** Blueprint maintenance. Diagrams and index tables change together;
  IDs stable, additions only; every version cites SIMs; no orphan outputs
  (one deliverable = one owner node). [Verify: changelog + mapping] ← R-P245
- **NTS-G07** Experience absorption. Sessions distill to the KB hub; stale notes
  (>30d) merge-or-delete; AGENTS.md stays pointer-thin (≤130 lines/22KB).
  [Verify: hub + hook] ← experience-tree/R-P218
- **NTS-G08** Missing-canonical action. R-P111–R-P160 had no central source file
  (found 2026-09-21); SIM-23 harvested 19 + 1 ambiguous from module docs
  (see `archive/R-P111-160-RECOVERY.md`). The recovered texts are informative;
  the 31 still-missing IDs stay SUSPENDED until located-or-reratified
  (not enforceable, not ignorable — see Annex B).
  [Verify: Annex B cleared] ← SIM-13 finding, SIM-23 partial recovery
- **NTS-G09** Flag discipline. Release flags carry TTL at creation and die on schedule;
  kill switches tested in non-production on a cadence; progressive rollout 1%→100%
  with sticky bucketing and per-stage metrics; evaluation never in the availability
  critical path (fail-open default + tight timeout); permission checks are NOT flags.
  Start backend: Flagd-style file rules in repo, graduate only on pain.
  [Verify: flag registry with TTLs + kill-switch test log] ← OpenFeature/SIM-37
- **NTS-G10** Self-evolution gate. Self-modifying artifacts (skills, prompts,
  policies) change only via bounded edits accepted on strict held-out improvement;
  rejected edits are buffered and reviewable, never silently dropped. Offline
  consolidation (sleep-style) runs behind the same gate.
  [Verify: gate record + rejected-edit buffer] ← SkillOpt/SIM-41

| Legacy | NTS | Notes |
|--------|-----|-------|
| R-P1–R-P6 axioms | NTS-A01–A06 | verbatim elevation |
| R-P8 make_stage / R-P16 reread / R-P42 absorb-nodes / R-P79 same-session wiring | NTS-C08 note / NTS-C preamble / NTS-B10 / NTS-B10 | folded, IDs retired as normative |
| R-P161–170 security | NTS-E01–E04, NTS-D06 | E01←161, E02←165, E03←168, E04←169; rest → shield test plan |
| R-P171–178 OSINT | (domain annex, future NT-STD-1.1) | out of core scope; NOT dropped, parked |
| R-P179–185 memory-opt | NTS-F03 | folded with Letta controls |
| R-P186–190 coordination | NTS-F07, NTS-B11 | split by topic |
| R-P191–195 testing | NTS-C05 | + fuzz moved to NTS-C06 |
| R-P196–200 docs | NTS-C07, NTS-D07 | split gate vs content |
| R-P201–205 perf | NTS-D05, NTS-F01/F06 | split gate vs ops |
| R-P206–211 secops | NTS-D06, NTS-E06 | split |
| R-P212–220 doc-mgmt | NTS-D07, NTS-G07 | split |
| R-P230–240 graphify wave | NTS-B07/B08/C07/C11, NTS-E07 | confidence←230/237, pipeline←231/238, docdrift←232/236, schema←234, secthreat←233/239, responsibility←240, test-per-module←235→NTS-C05 |
| R-P241–245 SIM wave | NTS-G01–G04 (G04 covers 244), NTS-B06 (allowlist part of 245-era), NTS-B12 (ADR part) | registry/writeback → NTS-G06 |
| R-P246–249 round 2 | NTS-B05/B04(note)/NTS-E05/NTS-B12 | taxonomy←246, scoring←247→NTS-B04, build-surface←248→NTS-E05, ADR←249→NTS-B12 |
| R-P250–253 round 3 | NTS-F01/F02/F03, NTS-C06 | routing←250, OTEL←251→NTS-F02, memory←252→NTS-F03, fuzz←253→NTS-C06 |
| R-P254–257 round 4 | NTS-B11, NTS-F04, NTS-G05, NTS-F05 | A2A←254, eval←255→NTS-F04, release←256→NTS-G05, prompt←257→NTS-F05 |
| RUST-STANDARDS §§ | NTS-C01–C04 | error/async/data/style folded |

## Annex B — Withdrawn / Reserved / Suspended

| Item | Disposition | Reason |
|------|-------------|--------|
| TODO.md "12 compile errors" baseline (2026-09-20) | WITHDRAWN | stale; SIM-01 proved ≥6 fixed. Replaced by NTS-D01 + 7-day freshness (NTS-A08) |
| BLUEPRINT v1.0.0 D-03 (no SIM state) | WITHDRAWN | superseded by v1.2.0 D-03 + D-14 |
| R-P221–R-P229 | RESERVED | number gap kept for future security annex |
| R-P111–R-P160 canonical text | PARTIALLY RECOVERED (SIM-23) | 19 recovered + R-P128 ambiguous, see `archive/R-P111-160-RECOVERY.md`; remaining 31 (111–115, 131, 133–138, 140, 143–160) stay SUSPENDED |
| neotrix-sysctl unsafe FFI | SANCTIONED (permanent, annual re-ratification) | macOS sysctl FFI, crate-level allow + written justification header; neotrix-core keeps forbid (SIM-24 audit §3) |
| R-P171–R-P178 OSINT rules | PARKED → ANNEXED (NT-STD-1.1, v1.0.12) | annex 已建（5/1/2 grounding，informative 非强制）；激活条件见 annex §3 |
| `cargo deny` duplicate workflows (deny.yml vs security-audit.yml) | FLAG | consolidate in P3; not a rule change |

## Annex C — Conformance Levels

| Level | Requires | Maps To |
|-------|----------|---------|
| L1 Build-safe | NTS-A01/A04, NTS-C01/C08/C09, NTS-D01/D02 | pre-commit + G1/G2 |
| L2 Architected | + NTS-B01–B04/B07–B10, NTS-C05/C07/C11, NTS-D03, NTS-G01–G04 | G3/G4 + SIM |
| L3 Production | + all remaining; thresholds live (D04/D05/E08/F04/F05) | G5–G8 + P3 drills |

A claim of "NT-STD 1.0 L2" MUST show the gate evidence; level inflation is a process violation.

---

## v1.0.9 patch — 迁移类任务经验（2026-10-13，来源：plugins/ 物理迁移实测）

> 变更类型：patch（经验沉淀，不改既有条款语义）。SIM 引用：SIM-56（回溯补记，见 `docs/architecture/SIM-56-RETROACTIVE-2026-10-13.md`）。

- **NTS-G09** 物理迁移必须全套落地。`git mv` 完成 ≠ 迁移完成：389 rename 暂存
  但 0 改写 = 断树（门仍指旧目录）。迁移 = 移动 + R1-R7 全套机械改写（Rust 常量
  / 门常量 / 双表 source 列 / CI+Makefile / 门发现 glob / gitignore / 文档指针）。
  [Verify: `cargo check -p neotrix --lib` + 受影响门全绿]
- **NTS-G10** 目录深度感知。迁移加深目录层后，所有 `ROOT = dirname(...)` 层数
  必须同步 +1；硬编码目录名（如 `os.walk("skills")`）必须搜索全量而非只改常量。
  本次实测：ROOT 少一层致 C1 误报"登记表缺失"；walk 目标未改致 C5 实测 0。
  [Verify: 门 `--strict` PASS + C5 计数非零]
- **NTS-G11** `--only` 提交后必须复核 index。漏传路径致文件滞留共享 index，
  被他窗先提交即卷走。复核：`git status --porcelain | grep "^M " | wc -l` 必须 0。
  [Verify: 提交后 index 无滞留]
- **NTS-G12** 验证顺序：先门后 cargo。门快（秒级）且抓硬编码路径类 bug；
  cargo check 慢（分钟级）但抓编译错误。先跑门定位路径断裂面，再跑 cargo 确认。
  [Verify: 门全绿 + cargo check 0 error]

---

## v1.0.10 patch — 迁移后硬编码路径全量扫描（2026-10-13，来源：plugins/ 迁移 12 轮扫尾实测）

> 变更类型：patch（经验沉淀，不改既有条款语义）。SIM 引用：SIM-56（回溯补记，见 `docs/architecture/SIM-56-RETROACTIVE-2026-10-13.md`）。

- **NTS-G13** 迁移后必须全仓扫描硬编码路径，逐轮修复直到零残留。
  本次实测：`git grep -n '"skills/\|"scripts/'` 12 轮才清零，涉及 20+ 文件
  （BASELINE/REG/glob/门常量/测试夹具/检测逻辑/白名单）。
  [Verify: `git grep -n '"skills/\|"scripts/' -- '*.rs' '*.sh' '*.py' '*.toml' '*.yml' 'Makefile'` 输出仅剩已知不改项]
- **NTS-G14** 不改项白名单（防误改考古记录）：C6 判据模式字符串（故意匹配旧字面量）/
  `KNOWN_GONE` 历史映射 / 测试数据（session.json 内容）/ 字符串匹配
  （`content.contains("scripts/...")`）/ 检测逻辑（`startswith`/`re.finditer`）。
  判定原则：实际文件路径/门常量/glob/白名单 → 改；历史事实/检测逻辑 → 不动。
  [Verify: 逐文件读上下文判定，非裸 grep 命中即改]

*End of NT-STD 1.0.10 — next: NT-STD-1.1 (OSINT domain annex + remaining 31 resolution).*

---


## v1.0.11 patch — SUSPENDED 条目诚实归档（2026-10-13）

> 变更类型：patch（状态标注，不改既有条款语义）。SIM 引用：SIM-56（回溯补记）。

- **NTS-G15** SUSPENDED 条目归档规则。经 SIM-23（2026-09-21）+ 后续多轮恢复，
  以下 31 个 R-P 编号**正文从未在任何入库源中定位**：
  R-P111–115（治理域 5 个）、R-P131/133–138/140（8 个）、R-P143–160（18 个）。
  
  **处置**：标记为 `ARCHIVED-UNRESOLVED`，不再计为"待恢复"。
  理由：编号存在但正文缺失 ≠ 规则仍有效；保留空编号只会制造"已有规则"的错觉。
  若未来在任何历史提交/分支/外部源中找到正文，可按 NT-STD-1.1 流程重新激活。
  
  ⛔ 不删除编号本身（R-45：考古信息有价值）；不假装它们仍有效。
  
  [Verify: `grep -c "ARCHIVED-UNRESOLVED" docs/standards/NEOTRIX-STD-1.0.md` ≥ 1]

---

## v1.0.12 patch — R-P171–178 park 落地为 NT-STD-1.1 domain annex（2026-10-13）

> 变更类型：minor（新增附录引用，不改既有条款语义）。SIM 引用：SIM-57（grounding 取证）。

- **NTS-G16** PARKED 条目落地规则。Annex B 中「R-P171–R-P178 OSINT rules」行
  已从 `PARKED to NT-STD-1.1` 更新为 `PARKED → ANNEXED (NT-STD-1.1, v1.0.12)`：
  **annex 本体已创建** `docs/standards/NT-STD-1.1-OSINT.md`（8 条正文照录 + grounding 台账）。

  Annex 状态：**informative，非 core edition 强制条款**（core crate 只承载零 I/O
  纯规则，OSINT 属领域能力）。park 落地 ≠ 已实现：grounding 实测
  **5 GROUNDED / 1 PARTIAL / 2 NOT-GROUNDED**（R-P172 分区缺、R-P174/R-P178
  元规则无落点）。激活条件见 annex §3。

  ⛔ 不得把本附录引用当作「OSINT 能力已建成」的宣称（R-GRAN-1：读签名 ≠ 读调用点）。
  [Verify: `test -f docs/standards/NT-STD-1.1-OSINT.md` && grep -c "GROUNDED" docs/standards/NT-STD-1.1-OSINT.md` ≥ 5]

---

## v1.0.13 patch — narrow/broad 评估区分 + 门链联合失效率（2026-10-13）

> 变更类型：patch（概念先行，不改既有条款语义）。来源：arxiv 2609.15802 熔炼（无代码、无实测数据）。

- **NTS-G17** narrow/broad 评估区分 + 门链联合失效率。(a) 门在窄指标上绿（narrow）不得直接宣称为宽目标上有效（broad），此为门绿≠有效（L8）的经济学表述；门绿报告 MUST 同时声明窄指标口径与宽目标边界，缺任一者视为无效证据。
  [Verify: `grep -c "narrow" docs/standards/NEOTRIX-STD-1.0.md` ≥ 1 && `grep -c "broad" docs/standards/NEOTRIX-STD-1.0.md` ≥ 1]
  (b) 门链串联时总漏报服从乘积关系（单门绿不稀释他门漏报）；门链全绿时 MUST 报告联合置信度，暂无数据时 MUST 明示"未计算"，⛔ 不得编造数字填充。
  [Verify: `grep -c "未计算" docs/standards/NEOTRIX-STD-1.0.md` ≥ 1]
