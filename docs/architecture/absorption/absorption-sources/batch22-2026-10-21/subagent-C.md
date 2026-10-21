# Absorption Batch 22 — Subagent C (2026-10-21)

**Scope**: 9 external repos, ZERO-CLONE (raw.githubusercontent.com + api.github.com tree/meta + raw source reads only).
**Method**: `raw.githubusercontent.com/<owner>/<repo>/main/...` for README/LICENSE/source; `api.github.com/repos/<o>/<r>` for stars/language; `api.github.com/repos/<o>/<r>/git/trees/main?recursive=1` for file inventory. No `git clone` performed.
**Ledger checked**: `docs/architecture/absorption-sources/repos.csv` (header `"repo","source","stars","language","boards"`).
**License rule applied**: first line of the *actual* raw LICENSE text is reported verbatim; SPDX only when the text is a recognizable standard.
**Evidence rule**: every upstream claim is marked `PROSE-ONLY` unless the code enforces it (`CODE-ENFORCED`). Every "NeoTrix already has X" claim cites a verified path under `/Users/neo/Downloads/neotrix` (all paths below were `ls`-verified in this session).

---

## 1. ai-boost/awesome-harness-engineering

- **URL**: https://github.com/ai-boost/awesome-harness-engineering
- **License**: `CC0 1.0 Universal` — first line of `raw.../main/LICENSE` is exactly `CC0 1.0 Universal`; body "The person who associated a work with this deed has dedicated the work to the public domain…". **SPDX: CC0-1.0** (public-domain dedication, OSI-compatible; no copyleft, no attribution clause).
- **stars / language**: `4903` stars, `679` forks, language **Python** (read from `api.github.com/repos/ai-boost/awesome-harness-engineering`; default branch `main`; pushed 2026-10-20). **VERIFIED** (read from a fetched page).
- **Already in our ledger?**: **NOT-IN-CENSUS** — `grep -F '"ai-boost/awesome-harness-engineering"' docs/architecture/absorption-sources/repos.csv` → 0 rows. (`"lopopolo/harness-engineering"` at row 325 is a *different* repo; do not conflate.)
- **Repo inventory** (API tree, 12 blobs): `README.md`, `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, `LICENSE`, `templates/{AGENTS,HARNESS_CHECKLIST,IMPLEMENT,PLAN}.md`, `verify_urls.py`, `assets/banner.jpg`.

**Mechanisms**

1. `templates/AGENTS.md` — project-level agent contract with an explicit three-tier permission taxonomy and a verification gate list. Quote: `## Tool permissions` … `Allowed:` / `Restricted (ask before proceeding):` / `Not allowed:` — `"- Modifying CI/CD pipeline configuration without explicit instruction"`; plus `## Verification gates` with `- [ ] Tests pass (\`<command>\`)`.
2. `templates/PLAN.md` — planning artifact whose every milestone carries its own verification command. Quote: `- [ ] **M1: <name>** — <what done looks like> | verify: \`<command or check>\`` and `"- [ ] **Final: all tests pass** — verify: \`<test command>\`"`.
3. `templates/IMPLEMENT.md` — append-only execution log with a deviations ledger and split open/resolved questions. Quote: `> Implementation log. … Append-only — do not edit past entries.` and table `| Deviation | Reason | Plan updated? |`.
4. `templates/HARNESS_CHECKLIST.md` — a *harness* review gate (not a code gate) that ends with a component-removal ledger. Quote: `## When this harness component should be removed` → `| Component | Exists because | Can be removed when |`; preamble `> A failing item is a blocker; a skipped item needs a written justification.`
5. `verify_urls.py` — CI link-rot gate for the list itself: `class URLStatus(Enum)` (success/redirected/not_found/timeout/error), `URLValidator(max_concurrent=10, timeout=10, max_retries=2, delay=0.1)` with `asyncio.Semaphore`, a JSON cache, and `--output results.json` for CI. Quote: `"""Verify all URLs in README.md.`

**Four-field line**

`ai-boost/awesome-harness-engineering | Plan/IMPLEMENT/HARNESS_CHECKLIST 三件套 + 显式三档工具权限 + 每里程碑自带 verify 命令 + URL 存活 CI 门 (templates/AGENTS.md, templates/PLAN.md, templates/IMPLEMENT.md, templates/HARNESS_CHECKLIST.md, verify_urls.py) | neotrix-core/src/l5_cognition/nt_core_agents_md.rs (AGENTS.md 发现与 \`<system-reminder>\` 注入), neotrix-core/src/l1_action/nt_act/tool_contract/mod.rs (\`ToolContract { name, version, input_schema, output_schema, required_permissions, max_execution_ms, cost_per_call }\`), docs/sessions/HANDOFF-TEMPLATE.md, neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/observability.rs | 强化 — consumer: plugins/skills/root + docs/sessions/HANDOFF-TEMPLATE.md + l1_action/nt_act/tool_contract`

**Landing cost (Rust side)**: **小** — 三个 markdown 模板 + 一处 tool_contract 字段补齐，无新运行时。

---

## 2. aicodeking/pandacode

- **URL**: https://github.com/aicodeking/pandacode
- **License**: first line of `raw.../main/LICENSE` is exactly `PandaCode License (MIT License with an attribution requirement)`, then `Copyright (c) 2026 PandaCode contributors`, then the MIT grant text, then the extra clause `If a modified version of the S…` (fork must say "This is a fork of PandaCode" and link the repo). **NOT stock MIT and NOT an OSI-approved identifier** — the attribution requirement is an additional distribution condition. GitHub API reports `license.spdx_id = NOASSERTION`. Treat as **source-available with a mandatory fork-attribution condition**; do not assume permissive MIT.
- **stars / language**: `185` stars, `17` forks, language **Rust** (read from `api.github.com/repos/aicodeking/pandacode`; created 2026-10-18, pushed 2026-10-21). **VERIFIED**.
- **Already in our ledger?**: **NOT-IN-CENSUS** — `grep -F '"aicodeking/pandacode"' repos.csv` → 0 rows. (`"aicodeking/leanrea"` @1094 is a different repo.)
- **Repo inventory**: 666 blobs; Rust core at `src-tauri/src/**`, TS UI at `src/**`, docs at `docs/**`.

**Mechanisms**

1. `src-tauri/src/jev.rs` — an **externally installed** decision-assistance runtime pinned to an exact commit archive, with hard byte caps on every channel. Quote: `const SOURCE: &str = "https://github.com/browser-use/jev-ultrafast/archive/1231850a0bf1a0c0341fe408ef1668dbbfdfac46.zip";` and `const MAX_LINE: usize = 64 * 1024; const MAX_OUTPUT: usize = 8 * 1024 * 1024; const MAX_REPORT: usize = 256 * 1024; const MAX_SCREENSHOT: u64 = 2 * 1024 * 1024; const WATCH_TTL: Duration = Duration::from_secs(10);`. Module doc: `//! Optional, externally installed Jev browser testing. Secrets only cross private stdin.`
2. `src-tauri/src/jev_decisions.rs` — advisory-only verdict with an explicit non-authority statement and bounded evidence. Quote: `const ADVISORY: &str = "Advisory assessment of the evidence shown, not proof of correctness. No task state, files, permissions, or model selections were changed.";` plus `const STATE_BYTES: usize = 32 * 1024; const EVIDENCE_LIMIT: usize = 16; const REPORT_BYTES: usize = 128 * 1024;`. Evidence is bound to a task+project via `AssessmentGuard::begin` (`"The task moved projects. Prepare its evidence again."`).
3. `src-tauri/src/architect/watchdog.rs` — **silence watchdog** for team turns, with a principled threshold and an approval exemption. Quote: `/// Claude's longest tool timeout is 10 minutes, so a turn with no event for twice that is stuck. Approvals and questions that wait on the user never count as silence.` → `pub(crate) const SILENCE_MINUTES: i64 = 20; const CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(30);` and the filter `agent.silent_for(now) >= SILENCE_LIMIT_MS && !agent.stopped.load(...) && !agent.has_pending_approvals()`.
4. `src-tauri/src/providers/limits.rs` — rate-limit events carry the *reported* reset time and never guess one. Quote (module doc): `A \`limited\` event carries the reset time in milliseconds when the harness reports one, and \`null\` otherwise: a reset schedule is never guessed.` `codex_exhausted_reset` takes the max `resetsAt` among windows with `usedPercent >= 100`.
5. `src-tauri/src/context_recovery.rs` — **context replacement handoff** persisted in SQLite: `const HISTORY_BYTES: usize = 64 * 1024; const HISTORY_MESSAGES: usize = 200;` with table `context_recovery(session_id, through_message_id)` and `INSERT … ON CONFLICT(session_id) DO UPDATE SET through_message_id=MAX(...)` so a later retry keeps its referent.
6. `src-tauri/src/providers/acp.rs` — ACP v1 transport where **plan mode is enforced by declining permission requests**, not by a separate mechanism. Quote: `pub(super) const GROK_PLAN_PREFIX: &str = "Plan mode is on for this session: work read-only. … requests to do so will be declined.";` and `pub(crate) const ACP_STARTUP_TIMEOUT: &str = "ACP startup timed out after 60 seconds. …";`.
   - `docs/jev.md` (prose): "up to eight rules you write" → **PROSE-ONLY** (no constant in code); also prose-only: "These are probability-based judgments, not tests or proof of correctness."

**Four-field line**

`aicodeking/pandacode | 钉 commit 的外部 Jev 运行时 + 有界字节帽 + 明示"仅供参考非正确性证明"的 advisory 契约 + 静默看门狗(20min=2×10min 工具超时，且待审批不计静默) + rate-limit 只带上报的 resetsAt 从不猜 + 上下文替换的 SQLite through_message_id 交接 + plan-mode 用"拒绝权限请求"实现 (src-tauri/src/jev.rs, src-tauri/src/jev_decisions.rs, src-tauri/src/architect/watchdog.rs, src-tauri/src/providers/limits.rs, src-tauri/src/context_recovery.rs, src-tauri/src/providers/acp.rs) | neotrix-core/src/l5_cognition/nt_jev/ (action.rs audit.rs batch.rs eval.rs evolve.rs gate.rs primitives.rs risk.rs presets.rs), neotrix-core/src/l1_action/nt_io/nt_io_provider/health/rate_limiter.rs + health/circuit_breaker.rs, neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_context_shrink.rs, neotrix-core/src/l1_action/nt_act/acp_protocol.rs, neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/confirmation_gate | 强化 — consumer: l5_cognition/nt_jev + l1_action/nt_io/nt_io_provider/health + l1_action/nt_act/acp_protocol.rs`

**Landing cost (Rust side)**: **中** — JEV 接线已有落点；看门狗/上下文交接需新增状态与 SQLite schema 迁移。

---

## 3. pbakaus/impeccable

- **URL**: https://github.com/pbakaus/impeccable
- **License**: first line of `raw.../main/LICENSE` is `                                 Apache License` (leading whitespace preserved verbatim), second line `                           Version 2.0, January 2004`. **SPDX: Apache-2.0** (OSI-approved, permissive-with-patent). GitHub API confirms `spdx_id = Apache-2.0`.
- **stars / language**: `83898` stars, `5027` forks, language **Rust** (read from `api.github.com/repos/pbakaus/impeccable`; pushed 2026-10-20). **VERIFIED**.
- **Already in our ledger?**: **NOT-IN-CENSUS** — `grep -F '"pbakaus/impeccable"' repos.csv` → 0 rows.
- **Repo inventory**: 4078 blobs; Rust workspace `crates/{foundation,core,html,browser,context,comp,comp-verbs,cli,common,bundle,detect}/`, plus mirrored skill trees `.claude/ .cursor/ .gemini/ .agents/ .agent/ .dsh/ .github/skills/` (same 24-command skill vendored per host).

**Mechanisms**

1. `crates/foundation/src/rule_pack.rs` — **object-safe rule-pack extension trait** so downstream crates add detectors without forking the engine. Quote: `pub trait RulePack: Send + Sync + std::fmt::Debug` with `fn registry(&self) -> &'static [Antipattern];` and default-empty hooks `check_text` / `check_element_dom` / `check_page_dom`; doc: `A pack is one process-lifetime value (\`&'static dyn RulePack\`) … The built-in rules are never a pack: they are compiled in and always run.` Enforced 3-step: declare `static [Antipattern]` → call `install` once at startup → pass the pack into `TextOptions.rule_pack` / `ScanOptions.rule_pack` / `BrowserConfig.rule_pack`.
2. `crates/foundation/src/registry.rs` — the rule registry as data. Quote: `pub static ANTIPATTERNS: &[Antipattern] = &[` with fields `id / category / scopes / severity / name / description / skill_section / skill_guideline`; doc: `Rows a pack registers live in a separate list that every lookup consults after the built-ins, so an engine with no pack installed behaves exactly as before and a pack can never shadow a built-in id.` First rows: `side-tab`, `border-accent-on-rounded`, `overused-font`, `flat-type-hierarchy`, `gradient-text`, `ai-color-palette`, `cream-palette`, `nested-cards`, `monotonous-spacing`, `bounce-easing`.
   - **QUANTITATIVE**: README says "61 deterministic detector rules". I counted the registry source: **64** `id:` rows / **63** unique ids, of which `testpack/one` and `testpack/two` are fixture rows → built-in ≈ 60. The exact "61" is therefore **PROSE-ONLY** (no code asserts 61). The registry-as-data mechanism itself is **CODE-ENFORCED**.
3. `crates/core/src/checks/rules.rs` — JS→Rust port of the pure element checks, with the thresholds promoted to named constants and tri-state semantics kept. Quote: `pub const SIDE_ACCENT_MIN_RADIUS_PX: f64 = 4.0;` and `pub fn is_rounded_away_from_side(corners: Option<&Corners>, i: usize) -> bool` whose doc states `None` is unknown, not square — "a caller that could not read the corners … keeps its finding." `el: None` is attributed to `document.body`.
4. `crates/core/src/checks/text_rules.rs` — shared selector lists / thresholds / text parsers exported once for all engines: `pub use impeccable_foundation::rules::text::*;` and JS-parity regexes such as `KICKER_META_TEXT_RE` (`/[·•|]|\s[\/›»>]\s|\b(19|20)\d{2}\b/`).
5. `crates/context/src/design_parser.rs` — **canonical design-doc schema** parsed from a YAML subset. Quote: `pub const CANONICAL_SECTIONS: [&str; 8] = ["Overview", "Colors", "Typography", "Layout", "Elevation", "Shapes", "Components", "Do's and Don'ts"];` plus `parse_frontmatter` / `parse_yaml_subset` with a hand-written YAML subset parser (JS parity documented inline).
6. `crates/context/src/component_review/verify.rs` — **approval receipt bound to the capture digest**, so a stale approval cannot be reused. Quote: rejects unless `state["receipt"]["captureVerified"] == true` and `state["receipt"]["visualDecision"] == "approved"` and `state["receipt"]["submission"]["packetRevision"] == state["packet"]["revision"]`; and `if digest(&std::fs::read(manifest_file)?) != source { return Err("review manifest changed; capture a new round".into()); }`.

**Four-field line**

`pbakaus/impeccable | object-safe RulePack 扩展 trait(下游 crate 不 fork 引擎即可加规则，注册行不可遮蔽内建 id) + 规则即数据(ANTIPATTERNS: id/category/scopes/severity/name/description/skill_section) + JS→Rust 判定移植(阈值提为常量、None=未知而非方角) + 8 段 canonical 设计文档 schema + 审批凭据绑定 capture digest (crates/foundation/src/rule_pack.rs, crates/foundation/src/registry.rs, crates/core/src/checks/rules.rs, crates/core/src/checks/text_rules.rs, crates/context/src/design_parser.rs, crates/context/src/component_review/verify.rs) | plugins/skills/design/design-core/SKILL.md, plugins/skills/design/ (design-audit design-identity ui-direction blind-eval), crates/nt-core-capability-tree/src/registry.rs + node.rs, neotrix-core/src/l6_meta/nt_core_self_review/scanners.rs | 强化 (RulePack trait 为新增点) — consumer: plugins/skills/design/design-audit + crates/nt-core-capability-tree`

**Landing cost (Rust side)**: **中-大** — RulePack trait 与 registry-as-data 需新增 crate 层；判定规则本体是数据，搬运成本低。

---

## 4. MaryCache/imozuru

- **URL**: https://github.com/MaryCache/imozuru
- **License**: first line of `raw.../main/LICENSE` is exactly `MIT License`, then `Copyright (c) 2026 MaryCache`. **SPDX: MIT** (OSI-approved, permissive). API confirms `spdx_id = MIT`.
- **stars / language**: `970` stars, `38` forks, language **Python** (read from `api.github.com/repos/MaryCache/imozuru`; created 2026-10-13, pushed 2026-10-20). **VERIFIED**.
- **Already in our ledger?**: **FOUND-ROW** — `repos.csv` line **899**: `"MaryCache/imozuru","trendshift","","","census-2026-10-19 trendshift_daily#4 trendshift_weekly#11"`.
- **Repo inventory**: 29 blobs — `skills/imozuru/{SKILL.md, references/theory.md, scripts/{chain,fetch,report,watch}.py}`, `tests/{test_chain,test_fetch,test_file_boundaries,test_portability,test_security}.py`, `examples/demo/`.

**Mechanisms**

1. `skills/imozuru/scripts/fetch.py` — **content-based authenticity verdict** instead of trusting HTTP status. Quote (docstring): `検索結果の URL は古いことが多く、2026-10-09 の試行では 11 本中 5 本が 404・ログインの壁・PDF のふりをした HTML だった。拡張子や HTTP の成否では見分けられないので、中身の先頭と文字数で判定する。` Thresholds: `MIN_TEXT_CHARS = 3000`, `MIN_HTML_CHARS = 1000`, `CJK_RATIO_FOR_PDF = 0.3`, `MAX_BYTES = 40_000_000`, `TOOL_TIMEOUT = 300`, `OCR_MAX_PAGES = 60`, plus `WALL_PATTERNS` containing `"404 not found"`, `"sign in to continue"`, `"captcha"`, `"you're not a bot"` (Anubis). ⇒ **CODE-ENFORCED** (thresholds are constants). The "11 本中 5 本" figure is **PROSE-ONLY**.
2. `skills/imozuru/scripts/fetch.py` + `skills/imozuru/scripts/watch.py` — **SSRF guard by DNS resolution** with an explicit non-goal. Quote: `名前を引いた先が全部インターネット上の宛先のときだけ通す。10進や16進で書いた IP も、名前を引けば 127.0.0.1 などになるので同じく止まる。` and `ホストの部分に「@」か「%」があれば断る。` — plus the honest limit: `名前を引いてから接続するまでの間に引き先を変える手（DNS rebinding）は防げない。` Escape hatch `IMOZURU_ALLOW_PRIVATE=1` disables only the destination check.
3. `skills/imozuru/scripts/report.py` — **every extracted quote is mechanically verified against the cited source line** before the page is emitted. Quote: `言い換えが紛れ込まないよう、抜き書きの文が原文の指定の行にそのまま在るかを機械で確かめる。1つでも見つからなければ HTML は作らず、どれが合わないかを出して止まる。` Path guard: `if relative.is_absolute() or PureWindowsPath(q["file"]).is_absolute() or ".." in relative.parts: return False`; line guard `if not all(type(n) is int for n in (first, last)) or not 1 <= first <= last <= len(lines): return False`. ⇒ **CODE-ENFORCED**.
4. `skills/imozuru/scripts/chain.py` — **citation chaining with same-origin redirect restriction**. Quote: `転送は API と同じ場所（https://api.openalex.org）の中だけたどる。 … 応答が 127.0.0.1 へ転送すると、手元のサービスの中身を読んでしまう`. Title-only search + `cited_by_count:desc` sort (`題名に絞って被引用順に並べると本体が1位に来た`), `MAX_N = 200`, `MAX_BYTES = 20_000_000`, `WORK_ID = re.compile(r"W\d+")`. "OpenAlex は1日 1,000 回まで無料の枠 … API キーや支払いの登録はしない" → **PROSE-ONLY** quota claim; the same-origin restriction and byte caps are **CODE-ENFORCED**.
5. `skills/imozuru/scripts/watch.py` — **RSS/Atom monitoring instead of repeated search**, with per-feed seen-set and first-line-only excerpts. Quote: `検索ではなく RSS / Atom を引く。検索は結果が揺れて費用もかかるが、フィードは「その場所に新しく出たもの」をそのまま返す。` `HEAD_CHARS = 120`, `SEEN_LIMIT = 500`, `MAX_BYTES = 5_000_000`, and `新着には要約をつけない。` ⇒ **CODE-ENFORCED**.
6. `skills/imozuru/SKILL.md` — the research protocol itself: **2 searchers with deliberately different strategies**, 3–6 "claims needed", and two stop conditions (all claims sourced, or ≥70% saturation from two independent searches). Quote: `要る主張の全部に原文が付くか飽和したら止める。` `検索役を違う探し方で2本並べる。` `主張は … 3〜6個並べる`. The "7割" saturation threshold and the "3〜6" claim count live in the skill prose ⇒ **PROSE-ONLY**; the no-summarization rule `原文を要約せずに保存する` is an instruction, not code.

**Four-field line**

`MaryCache/imozuru | 按"内容首段+字数"判定原文真伪(非 HTTP 状态) + DNS 解析级 SSRF 守卫(并明写 DNS rebinding 不防) + 引用逐行机械核验(对不上就不出 HTML) + OpenAlex 引用链同源重定向限制 + RSS 监视只给首行不给摘要 + 2 异构搜索役/3~6 主张/双停止条件 (skills/imozuru/scripts/fetch.py, skills/imozuru/scripts/report.py, skills/imozuru/scripts/chain.py, skills/imozuru/scripts/watch.py, skills/imozuru/SKILL.md) | neotrix-core/src/l2_perception/nt_world/crawl/fetcher.rs + crawl/resilient.rs + crawl/stealth.rs + crawl/fingerprint.rs, neotrix-core/src/l2_perception/nt_world/osint/, neotrix-core/src/l2_perception/nt_core_code_search.rs (RRF 混合检索), neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs, neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/ | 强化 — consumer: l2_perception/nt_world/crawl + l4_emotion/nt_memory/evidence_ledger`

**Landing cost (Rust side)**: **中** — 真伪判定/SSRF/逐行核验都是纯函数，可直接落到既有 crawl 与 evidence_ledger。

---

## 5. openinterpreter/openinterpreter

- **URL**: https://github.com/openinterpreter/openinterpreter
- **License**: first line of `raw.../main/LICENSE` is `                                 Apache License` (leading whitespace preserved), second `Version 2.0, January 2004`. **SPDX: Apache-2.0** (OSI-approved). API confirms `spdx_id = Apache-2.0`.
- **stars / language**: `68625` stars, `5909` forks, language **Rust** (read from `api.github.com/repos/openinterpreter/openinterpreter`; created 2023-07-14, pushed 2026-10-11). **VERIFIED**.
- **Already in our ledger?**: **FOUND-ROW** — `repos.csv` line **87** records the same project under its other canonical name: `"OpenInterpreter/open-interpreter","user-list","","",""`. (The URL given in this batch, `openinterpreter/openinterpreter`, is the same GitHub project; the CSV row uses the `OpenInterpreter/open-interpreter` spelling. **No double-counting intended.**)
- **Repo inventory**: 8683 blobs — a full OpenAI-Codex fork (`codex-rs/` Rust workspace, `codex-cli/`, `bazel/`), plus `FORK_BRANDING.md`, `AGENTS.md`, `.codex/skills/`.

**Mechanisms**

1. `codex-rs/core/src/harness/mod.rs` — **harness emulation as a first-class module registry**: `pub(crate) mod claude_code; pub(crate) mod deepseek_tui; pub(crate) mod kimi_cli; pub(crate) mod kimi_code; pub(crate) mod little_coder; pub(crate) mod mini_swe_agent; pub(crate) mod minimal; pub(crate) mod opencode; pub(crate) mod pi; pub(crate) mod qwen_code; pub(crate) mod swe_agent; pub(crate) mod terminus_2; pub(crate) mod zcode;` plus `guidance / request / routing / session_skills`. (README's `/harness` menu lists 10 names ⇒ the menu is **PROSE-ONLY**; the 17-module registry is **CODE-ENFORCED**.)
2. `codex-rs/core/src/harness/routing.rs` — **wire × harness route matrix** as a typed enum, so a harness shape can be carried over a different transport. Quote: `pub(crate) enum StreamTransportRoute { ResponsesApi, ChatCompletionsCompat, ChatHarness(ChatHarnessRoute), MessagesHarness(MessagesHarnessRoute), ClaudeCodeResponses(ClaudeCodeProfileRoute), ClaudeCodeChat(ClaudeCodeProfileRoute) }` and `pub(crate) fn resolve_stream_transport_route(wire_api: WireApi, harness: &Harness) -> Result<StreamTransportRoute, CodexErr>`.
3. `codex-rs/core/src/harness/claude_code.rs` — per-harness **capability negotiation via beta headers**. Quote: `pub(crate) const CLAUDE_CODE_BETA_HEADER: &str = "claude-code-20250219,interleaved-thinking-2025-05-14,context-management-2025-06-27,prompt-caching-scope-2026-01-05,advisor-tool-2026-03-01,effort-2025-11-24";` and a narrower `CLAUDE_CODE_BARE_BETA_HEADER` (no `advisor-tool`) for the bare variant.
4. `codex-rs/core/src/compact_token_budget.rs` — **token-budget compaction modeled as the same lifecycle** as model summarization so hooks/turn-items see one event stream. Quote: `Token-budget compaction skips model/server summarization and installs a fresh context window instead. It is still modeled as compaction so compact hooks and \`ContextCompaction\` turn items observe the same lifecycle as local or remote compaction.` (`run_manual_compact_task`, `run_inline_auto_compact_task`, `CompactionTrigger::Manual`.)
5. `codex-rs/core/src/guardian/approval_request.rs` — **typed approval request enum** carrying attribution fields. Quote: `pub(crate) enum GuardianApprovalRequest { ExecCommand { id, environment_id, command, cwd, guardian_cwd, sandbox_permissions, additional_permissions, justification, tty }, WriteStdin {…}, Execve {…}, ApplyPatch { id, cwd, files, patch }, NetworkAccess { id, turn_id, environment_id, target, host, protocol, port, trigger }, McpToolCall { id, server, tool_name, arguments } }`.
6. `FORK_BRANDING.md` — **fork identity discipline** (no global rename). Quote: `Open Interpreter inherits internal crate, protocol, and compatibility names from OpenAI Codex, but those names are not the product identity shown to users. … Do not globally replace \`codex\` across the repository.` Identity funnels through `codex-rs/product-info/src/lib.rs` (`Product::current()`, `display_name()`, `command_name()`); installer vars table: `OPEN_INTERPRETER_PRODUCT_NAME`, `OPEN_INTERPRETER_COMMAND_NAME`, `OPEN_INTERPRETER_ALIAS_COMMAND_NAMES`, `OPEN_INTERPRETER_TAG_PREFIX`-equivalent `OPEN_INTERPRETER_RELEASE_TAG_PREFIX`, `INTERPRETER_HOME = ~/.openinterpreter`.

**Four-field line**

`openinterpreter/openinterpreter | harness 模拟做成模块注册表(17 模块) + wire×harness 路由矩阵(同一 harness 形状可跨传输承载) + 每 harness 的 beta 能力协商头 + token-budget 压缩并入同一 compaction 生命周期(钩子/turn-item 同事件流) + 类型化审批请求枚举(ExecCommand/Execve/ApplyPatch/NetworkAccess/McpToolCall) + fork 品牌纪律(禁全局改名，身份走 Product::current()) (codex-rs/core/src/harness/mod.rs, codex-rs/core/src/harness/routing.rs, codex-rs/core/src/harness/claude_code.rs, codex-rs/core/src/compact_token_budget.rs, codex-rs/core/src/guardian/approval_request.rs, FORK_BRANDING.md) | neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_context_shrink.rs, neotrix-core/src/l1_action/nt_io/nt_io_provider/routing/provider_swap.rs + routing/failover_history.rs, neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/human_approval.rs + nt_shield_approval/confirmation_gate, neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/, neotrix-core/src/l1_action/nt_act/acp_protocol.rs | 强化 — consumer: l1_action/nt_io/nt_io_provider/gateway + nt_shield/nt_shield_approval`

**Landing cost (Rust side)**: **大** — harness 注册表 + 路由矩阵需在 provider 层新增抽象；压缩并流需改 gateway 事件语义。

---

## 6. browser-use/browser-use

- **URL**: https://github.com/browser-use/browser-use
- **License**: first line of `raw.../main/LICENSE` is exactly `MIT License`, then `Copyright (c) 2024 Gregor Zunic`. **SPDX: MIT** (OSI-approved). API confirms `spdx_id = MIT`.
- **stars / language**: `118678` stars, `13183` forks, language **Python** (read from `api.github.com/repos/browser-use/browser-use`; pushed 2026-10-20). **VERIFIED**. (The CSV row 170 records `116545` — that CSV value is stale relative to the live API read.)
- **Already in our ledger?**: **FOUND-ROW** — `repos.csv` line **170**: `"browser-use/browser-use","user-list","116545","Python | Agents that use the browser.",""`.
- **Repo inventory**: 555 blobs; `browser_use/{agent,browser/watchdogs,controller,dom/serializer,llm,filesystem,integrations,mcp}/`.

**Mechanisms**

1. `browser_use/browser/watchdogs/security_watchdog.py` — **URL allowlist enforced twice**: pre-navigation and post-redirect. Quote: `async def on_NavigateToUrlEvent` → `if not self._is_url_allowed(event.url): … error_type='NavigationBlocked' … details={'url': event.url, 'reason': 'not_in_allowed_domains'} … raise ValueError(f"Navigation to {event.url} blocked by security policy")`; and `on_NavigationCompleteEvent` catches redirects, dispatching the error then navigating to `about:blank` so the session survives.
2. `browser_use/browser/watchdogs/captcha_watchdog.py` — **captcha wait gate** that blocks the agent step loop instead of letting the model act on a half-loaded page. Quote: `exposes a wait_if_captcha_solving() method that the agent step loop uses to block until a captcha is resolved (with a configurable timeout)`; returns `CaptchaWaitResult{waited, vendor, url, duration_ms, result}`. Honest limit: `NOTE: Only a single captcha solve is tracked at a time.`
3. `browser_use/dom/serializer/serializer.py` — **DOM→text serializer with explicit propagation semantics** to cut token cost. Quote: `PROPAGATING_ELEMENTS = [{'tag': 'a', …}, {'tag': 'button', …}, {'tag': 'div', 'role': 'button'}, {'tag': 'div', 'role': 'combobox'}, {'tag': 'input', 'role': 'combobox'}, …]` and `DEFAULT_CONTAINMENT_THRESHOLD = 0.99`, `MAX_CHILD_IMAGE_CONTEXTS = 3`, `MAX_CHILD_IMAGE_DESCENDANTS = 100`, `MAX_IMAGE_CONTEXT_ATTRIBUTE_LENGTH = 4096`; `PaintOrderRemover` strips paint-order noise.
4. `browser_use/agent/message_manager/service.py` — **message manager owns compaction + redaction**. The module imports `MessageCompactionSettings` and the shared helpers `collect_sensitive_data_values`, `redact_sensitive_string`, `match_url_with_domain_pattern` (⇒ redaction of URLs matching domain patterns before they leave the agent).
5. `browser_use/agent/judge.py` — **LLM judge over an execution trace** (not over the final answer only). Quote: `def construct_judge_messages(task, final_result, agent_steps, screenshot_paths, max_images=10, ground_truth=None, use_vision='auto')` with `task_truncated = _truncate_text(task, 40000)` and last-N screenshots selected.
6. `browser_use/agent/variable_detector.py` — **reusable-variable mining from past actions**. Quote: `Uses two strategies: 1. Element attributes (id, name, type, placeholder, aria-label) - most reliable 2. Value pattern matching (email, phone, date formats) - fallback` → `detect_variables_in_history(history)`.
   - README claim "top score (90.5%) on Stealth Bench V2" ⇒ **PROSE-ONLY** (benchmark number, not code).

**Four-field line**

`browser-use/browser-use | 看门狗式 URL 许可双检(导航前 + 重定向后，落 about:blank 保会话) + captcha 等待闸(阻塞 agent step loop 而非让模型在半加载页上动作) + DOM 序列化器显式定义 bounds 传播元素与 0.99 包含阈值 + 消息管理器兼管压缩与敏感数据脱敏 + 对执行轨迹(非仅最终答案)的 LLM judge + 从历史动作挖掘可复用变量 (browser_use/browser/watchdogs/security_watchdog.py, browser_use/browser/watchdogs/captcha_watchdog.py, browser_use/dom/serializer/serializer.py, browser_use/agent/message_manager/service.py, browser_use/agent/judge.py, browser_use/agent/variable_detector.py) | neotrix-core/src/l3_embodiment/nt_shield/shield_core/browser_security.rs + shield_core/guard.rs + shield_core/policy.rs, neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/judge.rs, neotrix-core/src/l2_perception/nt_world/crawl/dom_extractor, neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_context_shrink.rs, neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/observability.rs | 强化 — consumer: nt_shield/shield_core + nt_shield/nt_shield_sandbox/judge.rs + l2_perception/nt_world/crawl`

**Landing cost (Rust side)**: **中** — 看门狗与序列化语义可在既有 shield/crawl 上补齐；judge 已有 `nt_shield_sandbox/judge.rs` 落点。

---

## 7. OpenHands/OpenHands

- **URL**: https://github.com/OpenHands/OpenHands
- **License**: first line of `raw.../main/LICENSE` is exactly `The MIT License (MIT)`, then `Copyright © 2025 OpenHands contributors`. **SPDX: MIT** (OSI-approved). API confirms `spdx_id = MIT`.
- **stars / language**: `91420` stars, `12131` forks, language **TypeScript** (read from `api.github.com/repos/OpenHands/OpenHands`; pushed 2026-10-20). **VERIFIED**.
- **Already in our ledger?**: **NOT-IN-CENSUS** — `grep -F '"OpenHands/OpenHands"' repos.csv` → 0 rows; `grep -i openhands` → no rows at all.
- **Repo inventory**: 2769 blobs. The repo is now **"Agent Canvas"** — a React/TypeScript control-center frontend (`src/`), not the classic Python OpenHands runtime. Root also carries `.agents/skills/verify-openhands/**` (the verification harness), `__tests__/api/**`, `docs/`.

**Mechanisms**

1. `.agents/skills/verify-openhands/SKILL.md` — **a CLI "lever" as the sole way to drive the app**, with a stated exit-code contract. Quote: `**\`control-openhands\`** ([scripts/](scripts/)) is the lever. It launches this checkout as an isolated real stack (Agent Server, automation, static frontend, ingress), keeps one browser alive between commands, and turns every user step into a command you can rerun.` Exit codes: `Every command prints one JSON object; exit 0 ok, 1 action failed, 2 usage, 3 environment.` And the anti-oneshot rule: `If a user path cannot be driven with the CLI, that is a **harness gap**: extend \`scripts/control-openhands.mjs\` … Never work around a gap with an untracked one-off script the next agent cannot rerun.`
2. `.agents/skills/verify-openhands/references/mapping.md` — **feature-map authoring discipline**. Quote: `A recipe that was never executed is a draft, not an entry.` And `## 0. Build or check the lever first` — `launch`, `doctor`, drive one mapped recipe, `browser screenshot`, `evidence add`, `stop`, and confirm the evidence file still exists after `stop`; `If any step fails, fix the CLI or report the environment blocker before writing entries: a map written against a broken harness teaches wrong steps.` Entry schema: `what the feature is, how a user reaches it, how to drive it with \`control-openhands\`, and what observable end state proves it works.`
3. `.agents/skills/verify-openhands/references/feature-map/F01..F28` — **28 feature entries** (F01-first-run-and-sign-in … F28-automation-setup-page) with stable IDs, user entry points, exact recipes, observable results and gotchas ⇒ the count **28** is **CODE-ENFORCED** (file inventory), the per-entry quality claim is **PROSE-ONLY**.
4. `.agents/skills/verify-openhands/SKILL.md` — **evidence ledger with explicit tri-state outcome**. Quote: `**Evidence**: screenshots, ARIA snapshots and a pass/fail/blocked/not-run ledger (plus xfail/xpass for known bugs) that survive cleanup.` and `Neither this skill nor the map authorizes external writes, paid models beyond the budget you were given, or product fixes the user did not ask for.` (Backfill dirs `references/backfills/2026-10-1*/evidence/**` confirm artifacts are persisted.)
5. `src/api/backend-registry/active-store.ts` — **backend registry with a non-persistable sentinel and a health-aware fallback**. Quote: `export const NO_BACKEND: Backend = { id: NO_BACKEND_ID, name: "No Backend Available", … }` with doc `It must never be persisted, and callers must check \`isNoBackend()\` before interpreting fields like \`kind\`, \`host\`, or \`apiKey\`.` and `pickFallbackBackend()` preferring a healthy local backend over `backends[0]`.
6. `AGENTS.md` — **explicit multi-repo ownership boundaries** for the product split. Quote: `| [\`OpenHands/software-agent-sdk\`](…) | Python SDK, Agent Server, agents/tools, conversations, workspaces, events, canonical REST/WebSocket API … |` and `The normal dependency direction is Agent Server contract → TypeScript client → Agent Canvas. Do not reimplement Agent Server endpoints or contracts in Canvas.`

**Four-field line**

`OpenHands/OpenHands | "control-openhands" CLI 作唯一杠杆(每命令输出一个 JSON，退出码 0/1/2/3 分语义) + feature-map 撰写纪律(未实跑的配方只是草稿；先验杠杆 launch→doctor→drive→evidence→stop) + pass/fail/blocked/not-run(+xfail/xpass) 证据台账且清理后存活 + F01–F28 稳定 ID 功能图 + 多仓所有权边界(契约→TS client→Canvas，禁止在 Canvas 重实现端点) (.agents/skills/verify-openhands/SKILL.md, .agents/skills/verify-openhands/references/mapping.md, .agents/skills/verify-openhands/references/feature-map/, src/api/backend-registry/active-store.ts, AGENTS.md) | neotrix-core/src/l6_meta/nt_core_self_review/ (nt_review_runner.rs scanners.rs), neotrix-core/src/l6_meta/healing/self_healing, neotrix-core/src/l0_substrate/nt_core_schema_watchdog.rs, plugins/skills/dev-tools/real-window-probe/SKILL.md, neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/observability.rs | 强化 (tri-state 证据台账为新增点) — consumer: l6_meta/nt_core_self_review + plugins/skills/dev-tools/real-window-probe`

**Landing cost (Rust side)**: **中** — 证据台账与功能图方法论可直接映射到 `nt_core_self_review`；CLI 杠杆需另建。

---

## 8. kailashsr38/ascii-magic-art

- **URL**: https://github.com/kailashsr38/ascii-magic-art
- **License**: first line of `raw.../main/LICENSE` is exactly `MIT License`, then `Copyright (c) 2026 ASCII Magic (ascii-magic.com)`. **SPDX: MIT** (OSI-approved). API confirms `spdx_id = MIT`.
- **stars / language**: `191` stars, `6` forks, language **JavaScript** (read from `api.github.com/repos/kailashsr38/ascii-magic-art`; created 2026-10-19, pushed 2026-10-19). **VERIFIED**.
- **Already in our ledger?**: **NOT-IN-CENSUS** — `grep -F '"kailashsr38/ascii-magic-art"' repos.csv` → 0 rows.
- **Repo inventory**: 650 blobs — `lib/{kit,image}.js`, `runtime/{player,canvas,glyphs,ascii}.js`, `bin/cli.js`, `scripts/{validate,stress}.mjs`, `categories.json`, and `pieces/*.js` (the art corpus).

**Mechanisms**

1. `lib/kit.js` — **zero-dependency deterministic art toolkit**. Quote: `export const RAMPS = { classic: " .:-=+*#%@", fine: " .'`^\",:;Il!…", dots: " ·•●", blocks: " ░▒▓█", soft: " .,-~:;=!*#$@", lines: "-=≡" };` with `ramp(v, chars)` mapping 0..1→char, `export function rng(seed = 1)` = mulberry32 (`/** Deterministic PRNG (mulberry32). Same seed, same art on every load. */`), `noise2(x,y,seed)` and `fbm(x,y,octaves=4,seed=0)`.
2. `runtime/glyphs.js` — **re-shading an existing piece into another character set by measured ink coverage**. Quote: `Each cell's darkness = how much ink its glyph covers x how bright its colour is; the look's characters are sorted light to dark and the nearest one wins.` The coverage table is packed as `glyph + one char code: coverage = (code - 48) / 0.74`; Braille coverage is derived from the codepoint bits (`n * 7`).
3. `runtime/player.js` — **plays only while on screen; holds a still frame for reduced-motion users**. Quote: `player.js: draws a piece into a <pre>, plays it only while it is on screen, and holds the first frame for anyone who prefers reduced motion.` Colour runs become one `<span style="color:#hex">` per run (`frameHTML`); wide glyphs are boxed: `const WIDE = /[\u2800-\u28FF\u27CB\u27CD]/g; const BOX = 'display:inline-block;width:1ch;overflow:hidden;vertical-align:top';`.
4. `lib/image.js` — **photo → animated piece compiler** using eighth-block ink levels. Quote: `const LEVELS = "▁▂▃▄▅▆▇█";` (`Levels are drawn with the lower block characters … whose ink grows in eighths, so every look … can read each cell's brightness back out of it.`), with deterministic optional motions `glint / twinkle / water / waterLeft / breathe / drift / palms / birds / shooting`.
5. `scripts/validate.mjs` — **ship gate over the whole corpus**. Quote: `Checks: meta shape, slug = filename, exact cols x rows on every frame, colour layer the same shape and every key in meta.palette, no throws over 6 seconds of time, frames actually change (it animates), and the average frame costs under 12 ms in Node.` ⇒ **CODE-ENFORCED** (it is a hard gate); also enforces cell-width safety with an explicit allowed-char set (`EXTRA` list, `okChar`).
   - README claim "634 animated ASCII art pieces" ⇒ **PROSE-ONLY** (I did not count `pieces/`); the per-piece gate above is CODE-ENFORCED.

**Four-field line**

`kailashsr38/ascii-magic-art | 零依赖确定性字符画内核(mulberry32 种子 PRNG + 值噪声 fbm + 6 套明暗 ramp) + 按"墨迹覆盖率×亮度"实测重映射字形(把一幅画换一套字符重画) + 仅在屏内播放且对 reduced-motion 停首帧 + 位图→八分块墨阶→可动 piece + 全量 pieces 出厂门(meta/尺寸/调色键/6s 不抛/确实在动/平均帧 <12ms) (lib/kit.js, runtime/glyphs.js, runtime/player.js, lib/image.js, scripts/validate.mjs) | desktop-ui/ (仅视觉资产), plugins/skills/design/ (README/CLI banner 资产), neotrix-core 无生产落点 | design-only — consumer: desktop-ui + plugins/skills/design (资产层，不进 neotrix-core)`

**Landing cost (Rust side)**: **小** — 仅资产层；无 Rust 生产接线需求。

---

## 9. CopilotKit/OpenBot

- **URL**: https://github.com/CopilotKit/OpenBot
- **License**: first line of `raw.../main/LICENSE` is exactly `MIT License`, then `Copyright (c) 2026 CopilotKit`. **SPDX: MIT** (OSI-approved). API confirms `spdx_id = MIT`. (README badge also reads `License: MIT`.) No "All rights reserved" text ⇒ **not PROPRIETARY**; MIT ⇒ not a non-OSI license.
- **stars / language**: `6761` stars, `927` forks, language **TypeScript** (read from `api.github.com/repos/CopilotKit/OpenBot`; created 2026-08-17, pushed 2026-10-20). **VERIFIED**.
- **Already in our ledger?**: **NOT-IN-CENSUS** — `grep -F '"CopilotKit/OpenBot"' repos.csv` → 0 rows, and `grep -F '"CopilotKit/openbot"'` → 0 rows. (`"regnull/openbot"` @1688 is a **different owner/repo**; `"CopilotKit/CopilotKit"` @1907, `"CopilotKit/OpenMuse"` @22, `"CopilotKit/OpenDots"` @615 are also different repos.)
- **Repo inventory**: 1904 blobs; per-agent adapters `agent-{adk,ag2,agno,antigravity,bot,claude-sdk,computer,crewai,langgraph,langgraph-agui,langroid,llamaindex,...}/`, the interesting one being `agent-computer/` (TypeScript, the per-Bot browser/file/shell service) with 40+ source files and a mirrored test suite.

**Mechanisms**

1. `agent-computer/src/authorisation.ts` — **constant-time secret comparison + a closed set of open paths**. Quote: `Constant-time comparison prevents prefix timing leaks. Length still leaks, but not token content.` (`matchesToken` XOR-accumulates over `charCodeAt`); `offeredToken(headers, url)` accepts `x-openbot-computer-token` **or** `?token=` (WebSocket clients cannot set upgrade headers) and `.trim()`s both paths; `isOpenPath(pathname)` returns true only for `/health` (`An orchestrator has to be able to check whether this process is up without holding a secret`). A per-request list decides which paths act on the computer (so `/exec` cannot bypass the human-hold guard).
2. `agent-computer/src/action-barrier.ts` — **synchronous admission, asynchronous drain, no queueing or replay**. Quote: `/** Synchronous admission, asynchronous draining. No work is queued or replayed. */` `createActionBarrier()`; `enter()` throws `Action admission is closed for this computer.`; `drain(timeoutMs = 30_000)` rejects with `An admitted action is still finishing; human control has not been granted. Try taking control again.`
3. `agent-computer/src/secret-masking.ts` — **three-place secret containment** (snapshot value, screenshot mask, live render). Quote: `Playwright's aria snapshot reports a textbox's current value, and for \`<input type=password>\` that is the password in plain text (checked against Playwright 1.62: \`textbox [ref=e4]: hunter2\`).` Rules: `MASKED_VALUE = "[hidden: sensitive field]"`; `SECRET_ATTRIBUTE = "data-openbot-secret"`; `SENSITIVE_FIELD_SELECTOR` covers `input[type=password]`, `autocomplete~=one-time-code`, `current-password`, `new-password`, `cc-number`, `cc-csc`.
4. `agent-computer/src/egress.ts` — **per-Bot egress identity** so traffic is attributable to the Bot that caused it. Quote: `Per-Bot egress identity makes traffic attributable to the Bot that caused it.` `egressVariableFor(botId)` → `EGRESS_PROXY_${botId.replace(/[^a-zA-Z0-9]/g,"_").toUpperCase()}` with `EGRESS_PROXY_DEFAULT` fallback; the local filter carries `username: botId, password: filter.secret` so one filter holds a policy per Bot. Honest scope: `This does not anonymise anything and it is not a security boundary by itself.`
5. `agent-computer/src/browser-eviction.ts` — **LRU + idle browser eviction**, with the memory-pressure rationale written down. Quote: `There was no cap and no timeout: … A deployment where every employee has a Bot trends toward one resident Chromium per employee in a single container, at a few hundred MB each, until it is killed for memory and relaunches its way back to the same state.` `chooseEvictions(running, max)` sorts by `usedAt` ascending (least-recently-used first); the idle half is the same file's second function.
6. `agent-computer/src/control.ts` + `sign-in.ts` + `virtual-display.ts` + `screencast.ts` — **human-takeover control plane** ("watch it work on its own screen, take the wheel … then hand it back"), with a dedicated virtual display and screencast rather than VNC-style sharing.

**Four-field line**

`CopilotKit/OpenBot | 每 Bot 一台"电脑"(浏览器+文件+受限工具)，出网按 Bot 归因(EGRESS_PROXY_<BOT>，凭据带 botId 供单一策略过滤器按 Bot 分派) + 常量时间令牌比较且仅 /health 免认证 + 动作闸"同步准入/异步排空、不排队不重放" + 密钥三处封堵(快照置占位符/截图打码/实时以 -webkit-text-security: disc 绘制) + LRU+空闲双轨浏览器淘汰 + 人类接管控制面 (agent-computer/src/authorisation.ts, agent-computer/src/action-barrier.ts, agent-computer/src/secret-masking.ts, agent-computer/src/egress.ts, agent-computer/src/browser-eviction.ts, agent-computer/src/control.ts) | neotrix-core/src/l3_embodiment/nt_shield/nt_shield_stealth_net/ (ip_rotator.rs proxy_pool.rs rotation_coordinator.rs local_proxy.rs), neotrix-core/src/l3_embodiment/nt_shield/nt_shield_traffic/fingerprint.rs, neotrix-core/src/l3_embodiment/nt_shield/shield_core/redaction.rs + shield_core/nt_secrets.rs + shield_core/browser_security.rs, neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/ (human_approval.rs confirmation_gate), neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/ | 强化 — consumer: nt_shield/nt_shield_stealth_net + nt_shield/shield_core + nt_shield/nt_shield_approval`

**Landing cost (Rust side)**: **中-大** — 按 Bot 归因的出网与动作闸需在既有 shield 体系上建模；密钥封堵可较直接搬运。

---

## Summary table

| # | Repo | License (first line / SPDX) | Stars·Lang | Ledger | Mechanisms (file-path grounded) | 判定 | Landing |
|---|---|---|---|---|---|---|---|
| 1 | ai-boost/awesome-harness-engineering | `CC0 1.0 Universal` / **CC0-1.0** | 4903 · Python | NOT-IN-CENSUS | 5 (`templates/{AGENTS,PLAN,IMPLEMENT,HARNESS_CHECKLIST}.md`, `verify_urls.py`) | 强化 | 小 |
| 2 | aicodeking/pandacode | `PandaCode License (MIT License with an attribution requirement)` / **NOT OSI-approved, SPDX NOASSERTION** | 185 · Rust | NOT-IN-CENSUS | 6 (`src-tauri/src/{jev,jev_decisions,context_recovery}.rs`, `src-tauri/src/architect/watchdog.rs`, `src-tauri/src/providers/{limits,acp}.rs`) | 强化 | 中 |
| 3 | pbakaus/impeccable | `Apache License` / **Apache-2.0** | 83898 · Rust | NOT-IN-CENSUS | 6 (`crates/foundation/src/{rule_pack,registry}.rs`, `crates/core/src/checks/{rules,text_rules}.rs`, `crates/context/src/{design_parser,component_review/verify}.rs`) | 强化 (+RulePack 新增) | 中-大 |
| 4 | MaryCache/imozuru | `MIT License` / **MIT** | 970 · Python | **FOUND-ROW** (L899) | 6 (`skills/imozuru/scripts/{fetch,report,chain,watch}.py`, `skills/imozuru/SKILL.md`) | 强化 | 中 |
| 5 | openinterpreter/openinterpreter | `Apache License` / **Apache-2.0** | 68625 · Rust | **FOUND-ROW** (L87, alias `OpenInterpreter/open-interpreter`) | 6 (`codex-rs/core/src/harness/{mod,routing,claude_code}.rs`, `codex-rs/core/src/{compact_token_budget,guardian/approval_request}.rs`, `FORK_BRANDING.md`) | 强化 | 大 |
| 6 | browser-use/browser-use | `MIT License` / **MIT** | 118678 · Python | **FOUND-ROW** (L170, CSV star stale) | 6 (`browser_use/browser/watchdogs/{security,captcha}_watchdog.py`, `browser_use/dom/serializer/serializer.py`, `browser_use/agent/{message_manager/service,judge,variable_detector}.py`) | 强化 | 中 |
| 7 | OpenHands/OpenHands | `The MIT License (MIT)` / **MIT** | 91420 · TypeScript | NOT-IN-CENSUS | 6 (`.agents/skills/verify-openhands/**`, `src/api/backend-registry/active-store.ts`, `AGENTS.md`) | 强化 (+tri-state 证据台账 新增) | 中 |
| 8 | kailashsr38/ascii-magic-art | `MIT License` / **MIT** | 191 · JavaScript | NOT-IN-CENSUS | 5 (`lib/{kit,image}.js`, `runtime/{glyphs,player}.js`, `scripts/validate.mjs`) | **design-only** | 小 |
| 9 | CopilotKit/OpenBot | `MIT License` / **MIT** | 6761 · TypeScript | NOT-IN-CENSUS | 6 (`agent-computer/src/{authorisation,action-barrier,secret-masking,egress,browser-eviction,control}.ts`) | 强化 | 中-大 |

**Ledger tally**: 3 FOUND-ROW (imozuru L899, openinterpreter L87, browser-use L170) · 6 NOT-IN-CENSUS.
**Verdict tally**: 8 强化 (2 with a genuinely-new sub-mechanism: impeccable `RulePack` trait, OpenHands tri-state evidence ledger) · 1 design-only (ascii-magic-art) · 0 全新增模块.
**Non-OSI / restrictive-license note**: only #2 (pandacode) carries a non-standard condition — MIT **plus** a mandatory "This is a fork of PandaCode" attribution on commercial/public forks. Not a stock MIT; treat as source-available-with-attribution. No repo in this batch is AGPL/PolyForm/Elastic, and none is proprietary ("All rights reserved").

**Quantitative-claim ledger (PROSE-ONLY vs CODE-ENFORCED)**

| Claim | Source | Status |
|---|---|---|
| "61 deterministic detector rules" | impeccable README | **PROSE-ONLY** — `crates/foundation/src/registry.rs` yields 64 `id:` rows / 63 unique (incl. `testpack/one`, `testpack/two`); no code asserts 61 |
| "up to eight rules" (project-rule review) | pandacode `docs/jev.md` | **PROSE-ONLY** — no constant in `src-tauri/src/jev_decisions.rs` |
| "11 本中 5 本が 404・ログインの壁・PDF のふり" | imozuru `scripts/fetch.py` docstring | **PROSE-ONLY**; the *thresholds* that replace it (`MIN_TEXT_CHARS=3000` etc.) are **CODE-ENFORCED** |
| "7割が飽和" / "3〜6個の主張" | imozuru `SKILL.md` | **PROSE-ONLY** (skill instruction, no code) |
| OpenAlex "1日 1,000 回まで無料" | imozuru `scripts/chain.py` docstring | **PROSE-ONLY**; same-origin redirect restriction is **CODE-ENFORCED** |
| "634 animated ASCII art pieces" | ascii-magic-art README | **PROSE-ONLY** (not counted); the per-piece gate in `scripts/validate.mjs` is **CODE-ENFORCED** |
| "top score (90.5%) on Stealth Bench V2" | browser-use README | **PROSE-ONLY** (benchmark marketing) |
| "24 commands" (impeccable) | impeccable README | **PROSE-ONLY** as a count; `crates/context/src/design_parser.rs::CANONICAL_SECTIONS` (8 canonical sections) is **CODE-ENFORCED** |
| F01–F28 feature map | openhands `.agents/skills/verify-openhands/references/feature-map/` | **CODE-ENFORCED** (28 files present in tree) |
| `/harness` menu lists 10 harnesses | openinterpreter README | **PROSE-ONLY** (partial); `codex-rs/core/src/harness/mod.rs` registers **17** modules — **CODE-ENFORCED** |

**NeoTrix-side "already has X" claims — all paths verified in this session**

| Claimed NeoTrix node | Verification |
|---|---|
| AGENTS.md discovery + `<system-reminder>` injection | `neotrix-core/src/l5_cognition/nt_core_agents_md.rs` (header comment: "Content is wrapped in `<system-reminder>` XML and attached to conversation messages, NOT injected into the system prompt.") |
| Tool contract with permissions + cost + timeout | `neotrix-core/src/l1_action/nt_act/tool_contract/mod.rs` (`ToolContract{required_permissions, max_execution_ms, cost_per_call}`) |
| Context shrink at the egress boundary | `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_context_shrink.rs` ("必须在 `egress_privacy_guard` **之后**调用"; "压缩率不足 30% … 原样返回") |
| Provider routing / failover | `neotrix-core/src/l1_action/nt_io/nt_io_provider/routing/provider_swap.rs`, `routing/failover_history.rs` |
| Rate limit / circuit breaker / context budget | `neotrix-core/src/l1_action/nt_io/nt_io_provider/health/{rate_limiter,circuit_breaker,compaction,context_budget}.rs` |
| JEV | `neotrix-core/src/l5_cognition/nt_jev/` (action/audit/batch/eval/evolve/gate/multilabel/presets/primitives/risk) |
| ACP | `neotrix-core/src/l1_action/nt_act/acp_protocol.rs` |
| Approval / human-in-the-loop | `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/{human_approval.rs, confirmation_gate}` |
| Sandbox + judge | `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/{judge.rs, docker.rs, provider.rs, remote.rs}` |
| Browser security / policy / redaction / secrets | `neotrix-core/src/l3_embodiment/nt_shield/shield_core/{browser_security.rs, policy.rs, redaction.rs, nt_secrets.rs, guard.rs}` |
| Stealth / egress / proxy / rotation | `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_stealth_net/{ip_rotator.rs, proxy_pool.rs, rotation_coordinator.rs, local_proxy.rs, geo_proxy.rs}` |
| TLS/HTTP2 fingerprint | `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_traffic/fingerprint.rs` ("客户端级 TLS/HTTP2 指纹复刻 (JA3/JA4)") |
| Crawl / stealth fetch / resilient fetch | `neotrix-core/src/l2_perception/nt_world/crawl/{fetcher.rs, stealth.rs, fingerprint.rs, resilient.rs, dom_extractor/}` |
| OSINT | `neotrix-core/src/l2_perception/nt_world/osint/` |
| Code search (RRF hybrid) | `neotrix-core/src/l2_perception/nt_core_code_search.rs` ("含 A4 (Axon) 吸收的 RRF 混合检索") |
| Evidence ledger / KB | `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs`, `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/` |
| Self-review / self-healing / watchdog | `neotrix-core/src/l6_meta/nt_core_self_review/{nt_review_runner.rs, scanners.rs}`, `neotrix-core/src/l6_meta/healing/self_healing`, `neotrix-core/src/l0_substrate/nt_core_schema_watchdog.rs` |
| Design skill family | `plugins/skills/design/design-core/SKILL.md`, `plugins/skills/design/{design-audit,design-identity,ui-direction,blind-eval}/` |
| Capability tree | `crates/nt-core-capability-tree/src/{registry.rs, node.rs, dispatch.rs}` |
| Desktop UI shell | `desktop-ui/src/main.rs`, `desktop-ui/ui-contract.json` |

**Not verified / 未核实** (no claim made): any NeoTrix-side equivalent of impeccable's `RulePack` trait (grep for `rule_pack|RulePack` in `neotrix-core/src` returned only `nt_core_self/nt_evolution_sources.rs` session-log `Antipattern` matches, an unrelated mechanism); any NeoTrix-side equivalent of OpenHands' pass/fail/blocked/not-run UI-verification ledger; any NeoTrix-side equivalent of pandacode's `through_message_id` context-recovery table; any production (non-asset) consumer of ascii art inside `neotrix-core` (`grep -rli ascii desktop-ui/src desktop-ui/parts` → no hits).

---

*Method note: zero clones performed. Every upstream fact above came from `raw.githubusercontent.com` file reads or `api.github.com` metadata/tree reads executed during this session; every local path claim was `ls`-verified under `/Users/neo/Downloads/neotrix` before being written down.*
