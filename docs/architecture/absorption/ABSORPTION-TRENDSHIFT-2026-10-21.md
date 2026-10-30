# 吸收批次 21（2026-10-21）：Trendshift 全榜普查（70 榜）+ dsh-context 上下文组成账

- **方法**：`plugins/skills/external-absorption/SKILL.md` URL-only 熔炼模式（零克隆：榜单直解 + `raw.githubusercontent.com` 取证）
- **纪律**：上游量化声明一律标 PROSE-ONLY（未独立验证）；许可核实主路径 = raw（API 会 403/429，「未取到」≠「无许可」）
- **衔接**：接续 `ABSORPTION-BATCH-20-TRENDSHIFT-RSI-2026-10-18.md`（四榜 78 unique）与 10-19 census
- **用户源**：`bowenliang123/dsh-context`（本批唯一**同 session 接线落地**的来源）

---

## 0. 抓榜（观测层，非熔炼）

| 项 | 值 |
|---|---|
| 工具 | `plugins/scripts/ops/nt_trendshift_feed.py`（先跑 `--selftest` → PASS） |
| 榜面 | 4 主榜（daily/weekly/monthly/yearly）+ github-trending + **65 个 topics 榜 = 70 榜** |
| 写入 | KB `~/.neotrix/knowledge.db`，namespace `trendshift`，**1488 条**，0 榜失败 |
| 语义 | 观测层（`source=trendshift_observation`、`smelted=false`、confidence ≤0.45）——**不是** `rea_smelt`（那语义是「我方已逆向此仓」） |
| 消费方 | `rsi_exam.rs::nourishment_from_trendshift_kv`，另有 `EvidenceTier::Observed ≤0.35` 兜底 |

## 1. 对账（census）

| 项 | 值 |
|---|---|
| KB 现有 unique 仓 | 1752（今日 1488 条 + 旧快照 464 条） |
| `repos.csv` 登记 unique | 1927（追加前） |
| **本轮新增** | **379**（`repos.csv` 追加 379 行，`boards` 前缀 `census-2026-10-21`） |
| 榜单快照 | `trendshift-boards.csv` 追加 **1488 行**（仅今日 `fetched_at` 快照，旧快照不重复灌） |
| 新增仓主榜分布 | daily 28 / weekly 16 / topics 分布极散（最大 topics/game 16） |
| 新增仓跨 ≥3 榜者 | **0**（今日无跨榜复现的新仓） |

### 1.1 噪声甄别（不深吸收，仅登记）

| 模式 | 样本 | 判据 |
|---|---|---|
| 同作者同日多仓（疑似播种） | `manman4/OEIS_00..03`（4 仓同日占 daily#11–14 / weekly#23–25） | 与既有台账记录的「Jev/Laya 品牌播种 14/17 astroturf」同型 ⇒ **C 类普查，不深吸收** |
| SEO/垃圾仓 | `bitwarden-app312/.gitp3d`（daily#2，冒充 bitwarden）、`apex-pro12/.github`（daily#4，外挂作弊菜单） | 描述与仓名不符、蹭品牌 ⇒ 不吸收 |
| 领域无关 | `pengchujin/aerial-tv`、`Gathin23/cleanyourtv`、`simbasjungles/free-my-tv`、`UniXNU/UniXNU`、`Kruk2/jasna`、`bannedbook/fanqiang` | 与 NeoTrix 能力面无关 ⇒ 不吸收 |
| 已知大仓（补登记） | `Comfy-Org/ComfyUI`（weekly#14）、`deepseek-ai/deepseek-recipe`（weekly#19） | 已登记/已吸收范畴 ⇒ 只补榜位 |

## 2. 熔炼裁决（四字段模式）

### 2-A 已接线落地（本 session，R-P79 闭环）

| Source | Pattern (机制) | NeoTrix mapping node | 判定 + consumer |
|---|---|---|---|
| `bowenliang123/dsh-context` | **组成分带**（`src/shared/types.ts` 的 `Category` + `system`/`tools` 两带） | `neotrix-core/.../gateway/nt_context_composition.rs`（新） | **新增面**（同一能力节点）→ `CallEvent.composition` → JSONL `ctx_composition` → `nt_egress_report.py` |
| 同上 | **比例 + 锚定**（`src/client/categories.ts` 的 `officialParts`/`anchoredParts`：启发式给比例、provider 给总量、余数落**最大带**） | 同上 `anchored_tokens()` | **强化** → 出口账每带 token 之和 = provider 实报 `prompt_tokens` |
| 同上 | **字符密度估算**（`src/shared/estimate.ts`：4 字符 ≈ 1 token） | 同上 `estimate_tokens()` | **强化**（仅兜底口径，账上标 `chars_only`） |

**接线证据**（同 session 落地，非 design-only）：

- `gateway/nt_context_composition.rs`：`ContextComposition`（5 带字符账）、
  `CompositionReport`（字符 + provider 锚定 token + 来源标记）、
  `CallContext`（压缩账 + 组成账一起传递）、`composition_of()`、`anchored_tokens()`、`estimate_tokens()`。
- `gateway/execution.rs`：`call_provider_traced` / `call_provider_stream` 返回
  `(Result, CallContext)`；组成账按**实际发出**的请求统计（隐私闸 + 压缩之后）。
- `gateway/types.rs`：`CallEvent.composition: CompositionReport`。
- `gateway/observability.rs`：JSONL 新键 `ctx_composition`
  （`source` / `anchor_prompt_tokens` / `chars` / `tokens`）。
- `plugins/scripts/ops/nt_egress_report.py`：聚合 `ctx_reported_calls` /
  `ctx_anchored_calls` / 各带 chars+tokens / 占比；**旧行无该键 ⇒ 按「未上报」**，
  不误报 0 组成。

**口径诚实性**：锚定用 `usage.prompt_tokens`，我方已把它归一为**总输入**
（Anthropic 求和含 cache 读写、OpenAI 原生即含缓存，见 `gateway/types.rs::CallEvent::usage` 注释）
⇒ 同 provider 内可比；跨家绝对值仍受 system prompt 与工具序列化差异影响。

### 2-B design-only / 路线图（**无消费者 ⇒ 强接只会造新的零读点**）

> 依据：2026-10-09「子代理『未接线项』多半是没挂载点」教训；2026-10-12「已建成 ≠ 已接线」。
> 下列机制**只记方法论**，本 session 不接线；接线条件写在「触发条件」列。

| Source | Pattern (机制) | NeoTrix mapping node | 判定 + consumer / 触发条件 |
|---|---|---|---|
| `StoopwenpueNq/QuorumForge`（MIT） | 有符号加权投票 `polarity=(S−C)/mass`、弃权零权重、四档 `Consensus/Contested/Split/Unsupported`（`src/adjudicate.rs`） | `l5_cognition/nt_core/multi_agent/aggregation.rs`（现仅字符串 plurality，**零生产调用方**） | **新增**（先强化聚合层本身，再谈裁决层）；触发：聚合层出现生产调用方 |
| 同上 | 词法归一化 + `cluster_by_normalized` 归并（`src/normalize.rs`） | `l5_cognition/nt_crystal_core/nt_belief.rs` | **新增**；触发：claim 归一需求出现 |
| 同上 | 确定性 bundle（canonical body + `round6` + `fnv1a_hex` + `verify()`） | `l4_emotion/nt_memory/nt_memory_kb/nt_field_ledger.rs` | **强化**（链式账已有）；触发：裁决结果要落盘时 |
| `Parcha-ai/agentrun`（Apache-2.0） | 闭集词汇表（17 node kinds × 允许字段 × 谓词，验证器/文档共用常量） | `l1_action/nt_act/actions/core/nt_act_workflow.rs` | **新增**（图 DSL 层）；触发：工作流需要图语义时 |
| 同上 | 决策回执 `DecisionReceipt` + `rederiveDecision` **不调模型**重算 | `l5_cognition/nt_jev/gate.rs`（`evaluate`/`dry_run`） | **强化**；触发：决策要可复算时 |
| 同上 | 凭据**形状**脱敏（词切分 + 相邻词对 + `sk-`/`AKIA`/`AIza`/JWT） | `l3_embodiment/nt_shield/shield_core/redaction.rs` | **强化**；触发：交接写入路径接入时 |
| `ctoldigital/axuse`（**PolyForm Noncommercial 1.0.0** ⛔ 禁抄码） | 元素身份 ref 注册表 + 动作时实时解引用 + `state_id` 陈旧守卫 | `l1_action/nt_io/nt_io_browser_engine/nt_snapshot.rs` | **新增**（clean-room 复现机制）；触发：浏览器引擎做元素级差分时 |
| `feder-cr/invisible_selenium`（MIT 包装层） | 种子单一决策点 → 确定性指纹档案；出口一致性硬不变量 WebRTC↔Remote IP | `l2_perception/nt_world/crawl/{fingerprint,stealth}.rs`、`l3_embodiment/nt_shield/nt_shield_stealth_net/` | **强化**；触发： stealth 路线从「每次随机」改「可复现 seed」时 |
| `deepseek-ai/DeepInfer`（Apache-2.0） | 结构化输出统一 `CompiledGrammar` + 缓存字节上限（DoS 闸门） | `l1_action/nt_io/nt_io_provider/{openai,anthropic}` | **强化**（现仅远端请求侧约束）；触发：本地推理侧接入时 |
| 同上 | 置信度调度 MTP 验证预算 | `gateway/resilience/nt_policy.rs` | **新增**；触发：多端点池需要按不确定性分配重试预算时 |
| `JoasASantos/REA-Prompts`（LICENSE-UNVERIFIED） | 事实/推断/未知三桶 + 未确认标 UNKNOWN；提示八槽契约 | `l3_embodiment/nt_shield/dual_evidence.rs`、`l5_cognition/nt_core_prm/verifier.rs` | **强化**（三桶显式分离）；触发：证据结构要三桶化时 |

> 深度底稿（证据引用 / CODE-ENFORCED vs PROSE-ONLY 逐条分级）：
> `docs/architecture/absorption/absorption-sources/batch21-reconstructed-2026-10-21/subagent-A.md`、`subagent-B.md`（**重建版**，见下方勘误）。
>
> ⚠️ **2026-10-21 勘误**：这两份底稿的**原文件**（476/317 行全文）于同日被**误删**
> （本窗清理 `notes/` 目录时误伤，该目录当时未被 `.gitignore` 覆盖）。
> 现存的是**重建版**（保留四字段表，标注 RECONSTRUCTED），**引文级证据已丢失**，
> 需重跑深读方可复原（TODO `b22-recover-batch21-deepread-artifacts`）。
> **不影响**本账的机制结论与许可结论（二者已落在本文 §2-B/§3）。

### 2-C 路线图降级（现有能力已覆盖）

| 机制 | 覆盖依据 |
|---|---|
| dsh-context 的**上下文事件**分类（compaction/prune/inject/model/mode + turn/step 归因） | 我方有压缩账与出口账，但**没有** compaction 事件账 ⇒ 属**新增**而非已覆盖；但当前无消费者 ⇒ 先记 design-only（触发：出现「窗口为什么变小」的需求时） |
| dsh-context 的 Fleet/Agent Network UI | 我方多 agent 有 `nt_core/multi_agent`，但无 UI 消费面 ⇒ design-only |
| dsh-context 的 Context Browser（逐元素内容展开） | 我方有 `nt_context_shrink::retrieve`（进程内、按 id 取回），语义不同 ⇒ design-only |

## 3. 许可核实表（raw 实测，B10.4）

| 源 | raw 结果 | 处置 |
|---|---|---|
| `bowenliang123/dsh-context` | `LICENSE` = **Apache-2.0** 全文（Copyright 2025 bowenliang123） | 可取机制与代码 |
| `StoopwenpueNq/QuorumForge` | **MIT** | 可取机制 |
| `Parcha-ai/agentrun` | **Apache-2.0** | 可取机制（保留 NOTICE + 标注变更） |
| `ctoldigital/axuse` | **PolyForm Noncommercial 1.0.0** | ⛔ **禁抄码**，只 clean-room 复现机制 |
| `feder-cr/invisible_selenium` | **MIT**（包装层） | 可取机制 |
| `deepseek-ai/DeepInfer` | **Apache-2.0** | 可取机制 |
| `JoasASantos/REA-Prompts` | **LICENSE-UNVERIFIED**（raw 404） | ⛔ 只取设计，不取逐字代码 |

## 4. 复跑入口

**2026-10-21 实测**（定向测试在独立 worktree：HEAD + 本轮 6 文件，独立 target）：

- `cargo test -p neotrix --lib nt_context_composition -- --test-threads=1`：
  **6 passed / 0 failed**，rc=0
- `cargo test -p neotrix --lib gateway::observability -- --test-threads=1`：
  **12 passed / 0 failed**，rc=0（含 `test_egress_event_line_carries_context_composition`）
- `cargo check -p neotrix --lib`（主树）：**PASS**（2m 05s）
- `python3 plugins/scripts/ops/nt_egress_report.py --selftest`：**SELFTEST PASS**
- `nt_lock_audit.py` 0 处可疑；`check-layer-deps.sh --strict` PASS；`check-naming.sh` 1528 < 1530；
  `nt_molt.py --check` 60 条 0 违规；`git diff --check` rc=0

> ⛔ 踩坑记录（已修 + 回归钉住）：锚定的余数**必须是有符号**的 —— 初版用
> `saturating_sub` 算余数，四舍五入导致 `assigned > total` 时余数被吞成 0，
> 各带之和变成 1001（provider 实报 1000）。回归测试
> `anchored_sum_always_equals_provider_total` 覆盖 total ∈ {1,7,13,99,100,333,1000,1001,4096,65537}。

```sh
# 1) 解析器自测（改动后必跑）
python3 plugins/scripts/ops/nt_trendshift_feed.py --selftest
# 2) 全榜抓取（写 KB trendshift 观测层）
python3 plugins/scripts/ops/nt_trendshift_feed.py
# 3) 组成账单测
cd neotrix-core && cargo test -p neotrix --lib nt_context_composition -- --test-threads=1
# 4) 出口账单测（含 ctx_composition 断言）
cd neotrix-core && cargo test -p neotrix --lib gateway::observability -- --test-threads=1
# 5) 报表合成夹具
python3 plugins/scripts/ops/nt_egress_report.py --selftest
# 6) 能力图 overlay 真探针（临时副本，⛔ 不指向主树）
tmp="$(mktemp -d)"; cp .neotrix/capability_registry.json .neotrix/capability_overrides.json "$tmp"/
cargo run -q -p nt_core_capability_tree --bin neotrix-capability -- \
  --registry "$tmp/capability_registry.json" get nt_io_provider::context_shrink
```

## 5. 审计判据

① 抓榜 0 失败且 selftest PASS；② 新增仓数与 `repos.csv` 增量一致（379）；
③ 组成账各带 token 之和 = provider 实报 `prompt_tokens`（Rust 单测）；
④ 出口账含 `ctx_composition` 且旧行按「未上报」（Rust + Python 双测）；
⑤ 无 `unsafe` / 生产 `unwrap`；⑥ 许可与 raw 原文一致，禁抄码项已标。

## 6. 未做 / 触发条件

1. **上下文事件账**（compaction/prune/inject 分类 + 归因到 turn/step）：design-only，
   触发条件 = 出现「窗口为什么变小/谁注入了什么」的产品需求。
2. **Fleet UI / Context Browser**：design-only，同上。
3. **2-B 全部条目**：design-only，触发条件见各行「触发条件」列。
4. **全量 lib 回归** 与 feature 门：本批只跑定向测试（见 §4），
   全量 `cargo test -p neotrix --lib` 与 `check-feature-gates.sh --quick` 待后续窗口补跑。
5. **census 许可字段**：`repos.csv` 新增 379 行的 `stars`/`language` 为空（与既有
   79% 存量同况）；需要评估时用 `plugins/scripts/ops/nt_absorption_enrich.py` 补齐。


## 证据

- 落点：plugins/skills/external-absorption/SKILL.md:1
- 落点：plugins/scripts/ops/nt_trendshift_feed.py:1
- 落点：plugins/scripts/ops/nt_egress_report.py:1
- 落点：docs/architecture/absorption/absorption-sources/batch21-reconstructed-2026-10-21/subagent-A.md:1
- 落点：.neotrix/capability_registry.json:1
- 落点：.neotrix/capability_overrides.json:1
- 参考 https://github.com/neo-trixs/NeoTrix
