# 吸收记录：ECC 注入预算 / Graphify 边置信 / claude-mem 渐进披露 / Trendshift 派生层（2026-10-22）

## 0. 摘要

本轮从 trendshift.io 榜单高信号仓提炼 4 条核心机制，全部接到生产路径并有可判死单测：

| # | 上游机制 | 上游许可 | 我方落点 | 判定 |
|---|---|---|---|---|
| 1 | ECC：会话开始只注入置信达标的前 N 条 + 栈相关加权 | MIT | `skill_loader.rs` `SkillFilter::max_results` · `skill_registry.rs` `match_trigger_bounded`/`DEFAULT_TRIGGER_BUDGET` · `skill_evolution.rs` `session_start_candidates` | 强化（补注入预算） |
| 2 | Graphify：每条图谱边带 EXTRACTED / INFERRED 置信标签 | Apache-2.0 | `plugins/scripts/ops/nt_topology.py` `compute_edges` + `--edges` | 新增 |
| 3 | claude-mem：三层渐进披露（索引行 → 时间线 → 全文） | Apache-2.0 | `exp_query.rs` `index_summary`/`cmd_query_index`/`cmd_get`/`get_observation` · CLI `--index` / `get` | 新增 |
| 4 | Trendshift：跨榜动量聚合（上榜频次/最优排名/时间窗） | 自产 KB，无外部许可 | `plugins/scripts/ops/nt_trendshift_derive.py` · `rsi_exam.rs` `nourishment_from_trendshift_momentum_kv` | 强化（弱信号→含持续关注度） |

## 1. 许可核实表（B10.4：主路径 = raw.githubusercontent.com）

| 源 | raw 路径 | 首行 | 处置 |
|---|---|---|---|
| affaan-m/ECC | `raw.githubusercontent.com/affaan-m/ECC/HEAD/LICENSE` | `MIT License` | 可抄码（本轮只取机制，未逐字抄） |
| Graphify-Labs/graphify | `raw.githubusercontent.com/Graphify-Labs/graphify/master/LICENSE` | `Apache License Version 2.0` | 可抄码（只取机制） |
| thedotmack/claude-mem | `raw.githubusercontent.com/thedotmack/claude-mem/main/LICENSE` | `Apache License Version 2.0` | 可抄码（只取机制） |
| pathwaycom/pathway | `.../pathway/main/LICENSE.txt` | `License: BSL 1.1` | 只取思想（非 OSI） |
| exo-explore/exo | `.../exo/dev/LICENSE` | `404 Not Found` | 未采纳（无许可，本轮未用） |
| langgenius/dify | `.../dify/main/LICENSE` | `# Open Source License`（modified Apache-2.0） | 本轮未采纳（非标准 Apache，需逐条核） |

## 2. 机制矩阵（逐条：上游证据 → 我方落点 → 最小改动）

### 2.1 ECC 注入预算（MIT）

- **上游证据**：`affaan-m/ECC` README "What's Inside" 段 — continuous-learning-v2 的 instinct 带 confidence，SessionStart 只注入 ≥阈值的 Top-N，并按栈相关加权。
- **失效模式**：注入面越大越等于没注入 —— 命中几十条技能时，模型要在描述堆里挑真正相关的那条。
- **我方落点（3 处，全在生产路径）**：
  1. `neotrix-core/src/skill_loader.rs:334` `SkillFilter::max_results: Option<usize>`；`:640-655` 截断放在**排序之后**，同分按 name 定序保证稳定。
  2. `neotrix-core/src/skill_registry.rs:36-58` `DEFAULT_TRIGGER_BUDGET = Some(3)` + `match_trigger_bounded`；`match_trigger` 走缺省预算。生产消费者：`l5_cognition/consciousness_core/dispatch/nt_dispatch_entity.rs:23`。
  3. `neotrix-core/src/l6_meta/coordination/skill_evolution.rs:407-478` `session_start_candidates(ctx, k, min_confidence)`：fail-closed 阈值过滤 + Retired 排除 + `k=0` 零注入 + 栈命中 ×1.5 加权。
- **证据缺口（诚实记录）**：`SkillEvolver` 在仓内**无 bin/生产实例化点**（`rg "SkillEvolver::new"` 只命中测试）⇒ 第 3 处是**能力就绪但无生产调用方**，不构成 R-P79 意义上的「已接入」。前两处在生产路径上。

### 2.2 Graphify 边置信（Apache-2.0）

- **上游证据**：`Graphify-Labs/graphify` README — tree-sitter AST 确定性解析，每条边标 `EXTRACTED` / `INFERRED`；"歧义拒绝，不猜"。
- **失效模式**：推断当事实 —— 按名字相似度猜出来的依赖与源码里字面的 `use` 语句混在一起，下游无法区分证据强度（对应本仓 R-GRAN）。
- **我方落点**：`plugins/scripts/ops/nt_topology.py:42-43` 常量、`:438` `compute_edges`、`:453-576` EXTRACTED（`pub mod` / `use` 字面路径 / `crate::` 路径 / layer-map 显式声明）、`:578-599` INFERRED（modpath 前缀启发）、`--edges` 子命令。
- **实测**：36885 条边；`--selftest` L4 报 `EXTRACTED=3, INFERRED=3`（活/死两态）。

### 2.3 claude-mem 渐进披露（Apache-2.0）

- **上游证据**：`thedotmack/claude-mem` README — `search` 返回索引行、`timeline` 返回时间线、`get_observations(id)` 按 ID 取全文；称 ~10x token 节省。
- **失效模式**：全文塞进上下文 ⇒ token 爆炸；而只给摘要又无法深读。
- **我方落点**：
  - `neotrix-core/src/bin/experience/exp_query.rs:173-186` `INDEX_SUMMARY_MAX = 40` + `index_summary()`（字符级，不切坏 UTF-8）
  - `:188-481` `cmd_query_inner(..., index_only)`；`:483-495` `cmd_query` 保持原签名（`NT_EXP_INDEX_ONLY=1` 或 `--index` 切换）+ `cmd_query_index`
  - `:941` `get_observation()`、`:957-1016` `cmd_get()`（全文不截断，`GET_HIT=1` / `GET_MISSING=2`）
  - CLI 接线：`neotrix-core/src/bin/experience.rs:188-191`（`--index`）、`:236-243`（`get` 子命令）、`:346-356`
- **实测**：索引层 41 字符 vs 全文 151 字符（3.68x）；`experience get no_such_key` ⇒ rc=1。

### 2.4 Trendshift 跨榜动量（自产）

- **上游证据**：无外部代码。数据来自 KB `trendshift` namespace（本仓采集器写入）。
- **失效模式**：单条榜单排名是「某一刻看到它在榜上」；无法表达「持续受关注」。
- **我方落点**：
  - `plugins/scripts/ops/nt_trendshift_derive.py`（独立脚本，见 §4 变更史）
  - `neotrix-core/src/l5_cognition/nt_mind/mind_modules/other/rsi_exam.rs:1532+` `nourishment_from_trendshift_momentum_kv`（tier=Observed，`kind=momentum` 与 `entity=repo` 双过滤）
  - 消费端：`bin/nt_rsi_cycle.rs`（读取 + 经验注入 + `n_momentum`）、`nt_mind_background_loop/handlers_maintenance.rs`（后台养料）
- **实测**：3777 条 momentum（972 条多榜）、784 条 topic_pulse；分数梯度 0.0478 ~ 0.35，32 个不同分值。

## 3. 变异证据（AGENTS.md：新判据必须先证明自己会失败）

| 判据 | 探针 | 结果 |
|---|---|---|
| gateway `search()` 相关性排序 | 删掉 `results.sort_by(...)` | `test_search_limit_keeps_most_relevant` / `test_search_results_sorted_by_relevance` / `test_search_trigger_boosts_matching_kind` 三条**确定性变红** |
| `query.trigger` 活字段 | 去掉 trigger 同类加权 | `test_search_trigger_boosts_matching_kind` 变红 |
| `skill_loader` 排序后截断 | truncate 挪到排序前 + 删排序 | `test_search_skills_max_results_keeps_top_scored` 变红（实得 `aaa` 而非 `zzz`） |
| momentum 分数区分度 | 分数恒返回常数 | selftest 变红（`(0.35, 0.35, 0.35)`） |
| momentum `entity` 语义 | topic 伪装成 repo | selftest 变红 |
| momentum `smelted` 语义 | 观测伪装成熔炼收据 | selftest 变红 |
| `index_summary` 上限 | `INDEX_SUMMARY_MAX` 40→200 | `test_index_summary_length_capped` 变红（子代理实测） |
| `cmd_get` 全文语义 | 让 `get_observation` 也截断 | `test_cmd_get_returns_full_content_longer_than_index_layer` 变红（子代理实测） |

**一条恒真断言被当场抓出并重写**：初版 `test_search_limit_keeps_most_relevant` 的夹具里文本过滤后只剩 1 条命中 ⇒ 截断无差别 ⇒ 探针下仍 PASS。已改为「8 条全部命中、相关度互不相同」的夹具。

## 4. 变更史（诚实记录：一次工作丢失）

`nt_trendshift_feed.py` 的 `--derive` 派生层（`merge_momentum` / `derive_momentum` / `derive_topic_pulse`）曾于本日实现并被 `--selftest` 验证通过，但：
- 它**从未进入任何提交**（三次提交的 name-only 均不含该文件）；
- 工作树副本随后被同期另一批抓取改动**整体覆盖**回 347 行 v1 ⇒ 实现丢失。

处置：改为**独立脚本** `nt_trendshift_derive.py`（纯本地计算、不联网），与联网抓取脚本职责分离，避免再被抓取改版带走。Rust 消费端与 KB 数据未受影响（`git show HEAD:...rsi_exam.rs` 有 9 处 momentum 符号；KB 3777/784 条在库）。

## 5. 验证

```
cargo test -p neotrix-gateway --lib skill_registry   → 8 passed
cargo test -p neotrix --bin neotrix-experience       → 32 passed
python3 nt_trendshift_derive.py --selftest           → ok
python3 nt_topology.py --selftest                    → L1..L5 ok (EXTRACTED=3, INFERRED=3)
python3 nt_trendshift_derive.py                      → momentum=3777 topic_pulse=784 (幂等)
```

lib 全量 `cargo test -p neotrix --lib` 本轮**未能跑绿**：7 个编译错误全在同期其他改动未完成的文件（`l4_emotion/nt_memory/.../nt_memory_embed.rs`、`nt_core_memory_budget`），本文件集零错误。

## 6. 已吸收复核（避免重复）

- `ABSORPTION-BATCH-20-TRENDSHIFT-RSI-2026-10-18.md`：已深吸收 claude-mem（3 层披露）、graphify（EXTRACTED/INFERRED）、ECC（instinct 注入）、deepseek-harness、superpowers 等 22 源。本轮为**缺口对账 + 生产接线**，不重复建表。
- `ABSORPTION-GRAPHIFY.md`（2026-09-21）：graphify 机制已记录，落点 `nt_topology.py` + `layer-map.json`，与本轮一致。
- `ABSORPTION-TRENDSHIFT-MOMENTUM-2026-10-22.md`：本轮 §2.4 的前身记录（当时派生层内嵌于抓取脚本）。
