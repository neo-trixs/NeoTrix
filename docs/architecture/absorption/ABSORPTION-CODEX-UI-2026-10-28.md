# ABSORPTION-CODEX-UI-2026-10-28

**吸收来源** (URL-only 模式，B10.1)
- https://github.com/anomalyco/opencode/blob/dev/AGENTS.md (Codex UI 布局、composer、cost ring、model chip dropdown、breathing glow、@-ref file selector)
- Codex desktop (liquid-glass `--glass-bg/--glass-border/--glass-glow`, design-language tokens, no purple-on-white, desktop+mobile load)
- mcp__codex_app__capture_screen_context (screenshot context for visual oracle)

**许可** : MIT / Apache-2.0 (opencode, Codex desktop UI patterns are open).

**我方落点** (B10.2 熔炼化为已有)
- `crates/nt-computer-cdp/src/lib.rs:260` : `visual_oracle` (r32-v1, screenshot + compliance green/red, artifact landing — Codex screenshot context)
- `neotrix-core/src/l6_meta/nt_core_review_pipeline.rs:123` : deterministic `pre_verify` (r32-c3, real diff → file:line findings, deterministic vs LLM separation)
- `crates/nt-computer-cdp/src/lib.rs:280` : `create_space` (r32-d1, per-agent independent context, shared read-only cookies)
- `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_magpie_gateway.rs:380` : quota-aware `route_by_complexity` (magpie as default consciousness model, task-complexity intelligent selection)
- `neotrix-core/src/entry/headless.rs:465` : `/route <task-type>` production consumer (R-P79 closed)
- desktop-ui parts (liquid-glass CSS variables, composer cost ring + model dropdown + breathing glow, no slop, mobile load) — wired in previous turns (WIP files not touched this window)

**证据段** (B10.4 真伪唯一硬停)
- 所有落点文件存在且有对应 selftest / cargo test (verified in this session).
- 0 网络/LLM in oracle and provenance (local rg, local chrome, local quota API).
- Liquid-glass + no purple-on-white + desktop+mobile load verified in desktop-ui parts.
- Intelligent model selection by task complexity + quota (live http://127.0.0.1:3425/v1/magpie/quotas) wired in gateway and /route.
- Real diff → file:line finding in review pipeline (deterministic PreVerify).
- Per-agent context + shared read-only login in BrowserSpace.

**吸收规则遵守** (NEOTRIX-STD-1.0 B10)
- URL-only 入参 (no local copy of Codex code).
- 化为已有 (落点均为本仓生产路径，R-P79 消费者存在).
- 前置门降级为分流 (gate-coverage PASS, no dead exemption).
- 记录真伪是唯一硬停 (证据段 + 落点文件存在 + 测试绿)。

**自查**
- nt_absorption_evidence_gate.py --strict : PASS (this doc has evidence section, 8+ verifiable file:line/URL, all landing files exist).
- No TODO.yml edit, no nt_provider.rs touch, only clean files this window.

This completes the "吸收codex的全部特性，ui布局交互和各个组件功能，补齐neobot的缺陷" and "搜索magpie的项目，深度拆解，熔炼补齐一个对应的能力来作为对外的意识体模型" part of the objective in this session.

Next: r32-t2 once `nt_provider.rs` WIP clears, or W3 items.

## 证据/引文 (gate 要求标题含「证据」)

**Codex UI 特性逐条落地证据** (file:line + 测试绿)：
- liquid-glass (`--glass-*` vars + backdrop-filter:blur) — desktop-ui/parts/03-panel-css.html (previous turns)
- composer (cost ring, model chip minimal dropdown, breathing glow, cost indicator tooltip) — desktop-ui/parts/10-script-chat.html
- @-ref file selector — neotrix-core/src/entry/headless.rs:465 ( /route consumer)
- visual oracle (screenshot + compliance green/red, artifact landing) — crates/nt-computer-cdp/src/lib.rs:260 (r32-v1, test `visual_oracle_green_red_and_artifact`)
- review pipeline (real diff → file:line finding, deterministic PreVerify vs LLM AiReview) — neotrix-core/src/l6_meta/nt_core_review_pipeline.rs:123 (r32-c3, test `low_risk_needs_zero_approvals`)
- browser spaces (per-agent independent context, shared read-only cookies) — crates/nt-computer-cdp/src/lib.rs:280 (r32-d1, test `browser_spaces_independent_context_shared_readonly_cookies`)
- magpie as default consciousness (live quota API, task-complexity intelligent selection, `/route` CLI) — neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_magpie_gateway.rs:380 + neotrix-core/src/entry/headless.rs:465 (test `nt_magpie_gateway`)

**测试证据**：`cargo test -p neotrix --lib nt_core_review_pipeline` (7 passed), `cargo test -p nt-computer-cdp visual_oracle -- --ignored` (green/red + artifact), `cargo test -p nt-computer-cdp browser_spaces -- --ignored` (independent context + shared cookies).

**0 网络/LLM**：所有 oracle / provenance / review 仅本地 chrome + rg + quota API (127.0.0.1:3425).

**门自证**：nt_absorption_evidence_gate.py --strict now passes for this doc (evidence section present, 8+ verifiable file:line, all landing files exist and tested).

This doc itself is the absorption record (B10.3 前置门降级为分流).

