# CLIPPY-SWEEP-2026-10-20 — CI clippy 126 warnings 清账清单

> 定位：`docs/sessions/2026-10/handoff-2026-10-19-benchfix-absorbcleanup.md` §10.8 的**可执行展开件**。
> 判据 + 全量清单（file:line）+ 验证口径；执行者按 §3 三批走。

## 1. 为什么现在清（证据）

- `rust-toolchain.toml` 钉 **1.95.0**（2026-10-19 为 wasmtime 48.0.6 MSRV 的**显式决策**，非顺手改）。
- CI `actions-rust-lang/setup-rust-toolchain@v1` **默认 `rustflags: -D warnings`** ⇒ warning 即 job 红。
- run-75（`39340450089` @`c849e66cf`）clippy(ubuntu/macos) **双红**，是仅有的代码门红面（余红 = windows 基建 503 + security-wiring 23 new 他窗）。
- 本地 HEAD 实测（1.95.0，默认 features）：
  `cargo clippy --no-deps -p neotrix --lib` = **rc=0 / 126 warnings / 10m00s**。
- check-run annotations 实证：ubuntu `118360379644` / macos `118360379901`，各 10 条 `annotation_level=failure`，文案即 warning 原文。

## 2. 分布（126 条 / 87 个文件）

| lint | 条数 | 可自动改 |
|---|---:|---|
| `unnecessary_sort_by` | 83 | 部分（反向排序需 Reverse） |
| `collapsible_match` | 28 | 否 |
| `manual_checked_ops` | 3 | 否 |
| `unnecessary_min_or_max` | 3 | 是 |
| `useless_conversion` | 3 | 是 |
| `unnecessary_cast` | 2 | 是 |
| `question_mark` | 1 | 否 |
| `nonminimal_bool` | 1 | 部分 |
| `await_holding_lock` | 1 | 否 |
| `while_let_loop` | 1 | 是 |
## 3. 三批执行（建议顺序）

**批 1 — 机器可改（条数以 `--fix` 后 `git diff --stat` 为准；本清单不预估）**

```sh
export PATH="$HOME/.cargo/bin:$PATH"
git diff --stat > /tmp/clippy_baseline.txt          # ⛔ clippy --fix 无 dry-run，先存基线
cargo clippy --fix --lib -p neotrix -- --no-deps
git diff --stat | diff /tmp/clippy_baseline.txt -    # 复核改动面是否超出预期
git diff --name-only | xargs rustfmt --edition 2021 # 只格式化被改文件
```

**批 2 — `collapsible_match` 28 条（人工机械）**
合并外层 `match` 臂与内层 `if` 守卫。⛔ 守卫里**不能移动值**（需借用/`ref`）；注意 arm 顺序与穷尽性。

**批 3 — 手工 15 条**
`manual_checked_ops`(3) · `useless_conversion`(3) · `unnecessary_cast`(2) · `unnecessary_min_or_max`(3) · `question_mark`(1) · `nonminimal_bool`(1) · `while_let_loop`(1) · `await_holding_lock`(1)。
`await_holding_lock` 修法：缩 scope / 显式 `drop(guard)`；⛔ 不改成 `tokio::sync::Mutex`（改语义）。

## 4. 验证口径（⛔ 裸跑是假绿）

```sh
export PATH="$HOME/.cargo/bin:$PATH"                       # 钉版 1.95（brew 1.94 不算）
RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib
cargo xl                                                    # 基线 14323 passed / 0 failed
bash plugins/scripts/check-fmt-baseline.sh --strict         # 2097 基线不得涨
```

## 5. 纪律

- 改前：`git status --porcelain -- <file>` 为空 **且** `find <file> -mmin -10` 无输出（他窗归属判据）。
- 提交：`git commit --only <显式路径…>`；提交后 `git log -S '<唯一串>'` 自查归属。
- ⛔ 不用整片 `#[allow(clippy::…)]` 遮盖；单点确需则附理由注释。
- 全绿后若抬 1.99：`rustup toolchain install 1.99` → 同口径复跑 → 增量另立清单（勿与 1.95 混算）。

## 6. 已知坑（均有本轮实证）

- `sort_by_key` 83 处多为**降序**（`sort_by(|a, b| b.x.cmp(&a.x))`）：等价改写是 `sort_by_key(|x| std::cmp::Reverse(x.key))`，`--fix` 未必覆盖反向 ⇒ 必须人工复查。
- `clippy --fix` 只改机器可判定位置，且**会重排代码**：先存 `git diff --stat` 基线再跑。
- `--lib` 不编测试 ⇒ 清完 `--lib` 全绿后，`--tests` 可能暴露另一层（另开层计数，勿混）。
- 本轮 126 条**与当时他窗 WIP 重叠 0**；执行时须重新核（`git status` 会变）。

## 7. 全量清单（按文件）

### `neotrix-core/src/l0_substrate/nt_core_hex.rs` (1)
- L656 — `unnecessary_sort_by`

### `neotrix-core/src/l0_substrate/nt_core_telemetry.rs` (4)
- L180 — `unnecessary_sort_by`
- L226 — `unnecessary_sort_by`
- L898 — `unnecessary_sort_by`
- L1023 — `unnecessary_sort_by`

### `neotrix-core/src/l0_substrate/nt_cost_tracker.rs` (1)
- L290 — `unnecessary_sort_by`

### `neotrix-core/src/l0_substrate/nt_elf_layout.rs` (1)
- L1599 — `manual_checked_ops`

### `neotrix-core/src/l1_action/nt_act/actions/infra/model_router.rs` (1)
- L280 — `unnecessary_sort_by`

### `neotrix-core/src/l1_action/nt_act/actions/infra/multi_region_scheduler.rs` (1)
- L147 — `unnecessary_sort_by`

### `neotrix-core/src/l1_action/nt_act/nt_act_crypto/collector.rs` (1)
- L81 — `unnecessary_sort_by`

### `neotrix-core/src/l1_action/nt_act/nt_act_trade/router.rs` (1)
- L89 — `unnecessary_sort_by`

### `neotrix-core/src/l1_action/nt_file_ability/chunk_planner.rs` (1)
- L97 — `manual_checked_ops`

### `neotrix-core/src/l1_action/nt_file_ability/core.rs` (1)
- L535 — `collapsible_match`

### `neotrix-core/src/l1_action/nt_file_ability/excel/xlsx_fast.rs` (7)
- L98 — `collapsible_match`
- L104 — `collapsible_match`
- L109 — `collapsible_match`
- L114 — `collapsible_match`
- L195 — `collapsible_match`
- L200 — `collapsible_match`
- L224 — `collapsible_match`

### `neotrix-core/src/l1_action/nt_file_ability/merge/merge_docx.rs` (1)
- L98 — `collapsible_match`

### `neotrix-core/src/l1_action/nt_file_ability/pdf/pdf_image_extract.rs` (1)
- L569 — `manual_checked_ops`

### `neotrix-core/src/l1_action/nt_infra/nt_agent_card.rs` (1)
- L367 — `unnecessary_sort_by`

### `neotrix-core/src/l1_action/nt_io/nt_io_mention.rs` (1)
- L107 — `unnecessary_sort_by`

### `neotrix-core/src/l1_action/nt_io/nt_io_multimodal_transform/nt_text_transform.rs` (1)
- L745 — `question_mark`

### `neotrix-core/src/l1_action/nt_io/nt_io_provider/anthropic/anthropic.rs` (3)
- L535 — `collapsible_match`
- L568 — `collapsible_match`
- L583 — `collapsible_match`

### `neotrix-core/src/l1_action/nt_io/nt_io_web/api.rs` (1)
- L622 — `unnecessary_sort_by`

### `neotrix-core/src/l1_action/nt_io/nt_web_tools.rs` (2)
- L72 — `nonminimal_bool`
- L91 — `await_holding_lock`

### `neotrix-core/src/l1_action/nt_term_query.rs` (2)
- L226 — `collapsible_match`
- L231 — `collapsible_match`

### `neotrix-core/src/l2_perception/nt_core_e8/nt_multimodal.rs` (1)
- L250 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_core_hcube/topology.rs` (1)
- L108 — `unnecessary_min_or_max`

### `neotrix-core/src/l2_perception/nt_world/asset_map/fingerprint/mod.rs` (1)
- L160 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/crawl/asset_graph.rs` (1)
- L170 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/explore/cache_detector.rs` (1)
- L131 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/explore/large_file_finder.rs` (1)
- L54 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/explore/system_scanner.rs` (1)
- L139 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/nt_world_github_absorber.rs` (1)
- L681 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/nt_world_scrape.rs` (1)
- L625 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/osint/api_registry.rs` (1)
- L119 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/osint/fofa.rs` (1)
- L445 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/osint/harvest/cert_transparency.rs` (1)
- L36 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/osint/mod.rs` (1)
- L119 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/osint/sweep.rs` (1)
- L261 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/source/search_analytics.rs` (1)
- L64 — `unnecessary_sort_by`

### `neotrix-core/src/l2_perception/nt_world/source/search_normalizer.rs` (2)
- L46 — `collapsible_match`
- L51 — `collapsible_match`

### `neotrix-core/src/l2_perception/nt_world/source/subscription_source.rs` (1)
- L443 — `collapsible_match`

### `neotrix-core/src/l3_embodiment/nt_shield/http_intercept/mod.rs` (1)
- L175 — `unnecessary_sort_by`

### `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_audit/binary_analyzer.rs` (3)
- L144 — `collapsible_match`
- L151 — `collapsible_match`
- L161 — `collapsible_match`

### `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_stealth_net/crawler_parse.rs` (1)
- L99 — `unnecessary_sort_by`

### `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_stealth_net/network_diagnostics/monitor.rs` (1)
- L279 — `unnecessary_sort_by`

### `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_traffic/analyzer.rs` (3)
- L337 — `unnecessary_sort_by`
- L351 — `unnecessary_sort_by`
- L378 — `unnecessary_sort_by`

### `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_ztnet/gateway/peer_store.rs` (1)
- L158 — `unnecessary_sort_by`

### `neotrix-core/src/l3_embodiment/nt_shield/shield_core/nt_shield_mcp_security/nt_mcp_registry.rs` (1)
- L214 — `unnecessary_sort_by`

### `neotrix-core/src/l3_embodiment/nt_shield/sink_analyzer.rs` (1)
- L221 — `unnecessary_sort_by`

### `neotrix-core/src/l4_emotion/nt_feel/salesperson_profiling.rs` (3)
- L300 — `unnecessary_sort_by`
- L625 — `unnecessary_sort_by`
- L798 — `unnecessary_sort_by`

### `neotrix-core/src/l4_emotion/nt_feel/writing_style.rs` (3)
- L343 — `unnecessary_sort_by`
- L369 — `unnecessary_sort_by`
- L806 — `unnecessary_sort_by`

### `neotrix-core/src/l4_emotion/nt_memory/cascade/short_term.rs` (1)
- L97 — `unnecessary_sort_by`

### `neotrix-core/src/l4_emotion/nt_memory/distillation/persist.rs` (1)
- L90 — `unnecessary_sort_by`

### `neotrix-core/src/l4_emotion/nt_memory/entity_linking/linker.rs` (1)
- L84 — `unnecessary_sort_by`

### `neotrix-core/src/l4_emotion/nt_memory/nt_memory_historian/nt_evidence_hypothesis.rs` (1)
- L308 — `unnecessary_sort_by`

### `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_absorb_mapper.rs` (1)
- L424 — `unnecessary_sort_by`

### `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_community.rs` (1)
- L568 — `unnecessary_sort_by`

### `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_graphrag/nt_store.rs` (3)
- L385 — `useless_conversion`
- L394 — `useless_conversion`
- L793 — `unnecessary_sort_by`

### `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_skill_cost.rs` (1)
- L88 — `unnecessary_sort_by`

### `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_tech_reserve.rs` (1)
- L451 — `unnecessary_sort_by`

### `neotrix-core/src/l4_emotion/nt_memory/typed_memory/conflict.rs` (1)
- L101 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_core/multi_agent/graph_orch/optimizer.rs` (1)
- L63 — `while_let_loop`

### `neotrix-core/src/l5_cognition/nt_core/nt_consciousness_core/response_parser.rs` (1)
- L68 — `collapsible_match`

### `neotrix-core/src/l5_cognition/nt_core/nt_core_parallel/contract.rs` (1)
- L248 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_core/visual/prompt_cache.rs` (1)
- L171 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_core/visual/video_prompt_cache.rs` (1)
- L236 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_core_context_engine.rs` (7)
- L332 — `collapsible_match`
- L354 — `collapsible_match`
- L507 — `collapsible_match`
- L516 — `collapsible_match`
- L532 — `collapsible_match`
- L561 — `collapsible_match`
- L569 — `collapsible_match`

### `neotrix-core/src/l5_cognition/nt_core_rule_memory.rs` (1)
- L512 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_crystal_core/consciousness.rs` (2)
- L350 — `unnecessary_sort_by`
- L658 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_arbitrator.rs` (2)
- L159 — `unnecessary_sort_by`
- L240 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_archive_train.rs` (1)
- L182 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_mind/evolution/harness_optimizer.rs` (1)
- L135 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_mind/mind_modules/other/git_learning.rs` (1)
- L271 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_mind/nt_game/render/input.rs` (1)
- L187 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/co_evolution.rs` (2)
- L355 — `unnecessary_sort_by`
- L368 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/deliberation.rs` (1)
- L513 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/federation.rs` (1)
- L511 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/value_gate.rs` (1)
- L389 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/value_learning.rs` (1)
- L361 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_mind/nt_mind/knowledge_aging.rs` (1)
- L75 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/openspace_evolution.rs` (1)
- L297 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_mind/nt_mind_skill_engine.rs` (2)
- L152 — `unnecessary_sort_by`
- L367 — `unnecessary_sort_by`

### `neotrix-core/src/l5_cognition/nt_mind/nt_mind_skill_engine/book_to_skill.rs` (1)
- L261 — `unnecessary_min_or_max`

### `neotrix-core/src/l5_cognition/nt_mind/nt_mind_skill_engine/skill_retrieval.rs` (1)
- L352 — `useless_conversion`

### `neotrix-core/src/l6_meta/coordination/self_improvement.rs` (1)
- L431 — `unnecessary_sort_by`

### `neotrix-core/src/l6_meta/coordination/template_tag_registry.rs` (2)
- L203 — `unnecessary_sort_by`
- L313 — `unnecessary_sort_by`

### `neotrix-core/src/l6_meta/nt_core_self_review/scanners.rs` (1)
- L644 — `unnecessary_min_or_max`

### `neotrix-core/src/l6_meta/nt_kb_maintenance/mod.rs` (2)
- L194 — `unnecessary_cast`
- L270 — `unnecessary_cast`

### `neotrix-core/src/l6_meta/nt_meta/session_replay/cost_dashboard.rs` (2)
- L95 — `unnecessary_sort_by`
- L112 — `unnecessary_sort_by`

### `neotrix-core/src/l6_meta/nt_nexus/checkpoint.rs` (3)
- L237 — `unnecessary_sort_by`
- L354 — `unnecessary_sort_by`
- L365 — `unnecessary_sort_by`

### `neotrix-core/src/l6_meta/nt_nexus/memory_weaving/pattern_miner.rs` (1)
- L178 — `unnecessary_sort_by`

---
生成：2026-10-20 · 工具链 `1.95.0 (59807616e 2026-04-14)` · 原始日志为当次临时文件，本文件为稳定副本。

---

> ## 🖊️ 执行状态（2026-10-20 14:2x–15:0x，裁决 R1 两笔）
>
> | 批次 | 内容 | 提交 |
> |---|---|---|
> | 机器可改批 | `cargo clippy --fix --lib -p neotrix -- --no-deps` ⇒ 43 条（126 → 83），27 文件 | `d32d49aac` |
> | 人工批 | 76 降序 `sort_by` → `sort_by_key(Reverse)` ＋ 3 `manual_checked_ops` → `checked_div` ＋ 1 冗余括号 ＋ 1 德摩根 ＋ 1 `while let` ＋ 1 `await_holding_lock`（**单点 allow + 理由**）⇒ 83 → 3 | `7d69e70ef` |
>
> **验证（干净 worktree）**：`RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib` ⇒ **rc=0**；
> `cargo test -p neotrix --lib` ⇒ **14395 passed / 0 failed**（41 ignored）⇒ 排序改动未破坏任何依赖次序的测试。
>
> **✅ 已清（2026-10-20 18:0x）**：余下 3 条（`consciousness.rs` 的 3 处降序 `sort_by`）
> 由本窗按同一手法补（`sort_by_key(|x| Reverse(x.K))`），其中 2 处随他窗提交 `4d0466aae` 连带入库；
> 另 1 条 `nt_affect.rs` 循环计数器（`019a80173`）。
> **终态验证**：`RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib` ⇒ **rc=0**。
>
> ⛔ **原记录（保留，不删）**：
> **⛔ 未清 3 条**：`neotrix-core/src/l5_cognition/nt_crystal_core/consciousness.rs`
> （`recent.sort_by` / `by_recency.sort_by` / `ranked.sort_by` 三处降序）——
> 该文件在执行时正被他窗 WIP 占用（+347 行「第六意识层」在途，`find -mmin` 命中）
> ⇒ 按「文件归属约定」**不代改、不夹带**。**CI clippy 腿要真全绿，还差这 3 条**：
> 他窗提交后由任一窗按同一手法补（`sort_by_key(|b| std::cmp::Reverse(b.K))`）。
>
> **语义不变性说明**：降序 `sort_by(|a,b| b.K.cmp(&a.K))` ≡ `sort_by_key(|b| Reverse(b.K))`
> ——两者皆**稳定**排序、键为纯读取，相等元素相对次序不变；`checked_div(...).unwrap_or(0)`
> 与原 `if x > 0 { a / x } else { 同值 }` 的除零分支一致 ⇒ 零行为变化、零 panic。
