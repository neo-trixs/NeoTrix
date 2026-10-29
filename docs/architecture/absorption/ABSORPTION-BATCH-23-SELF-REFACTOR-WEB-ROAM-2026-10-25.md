# 吸收批次 23：自我重构提案 + 外网漫游自主抓取（2026-10-25）

## 吸收前状态（缺口）

晶体核心在 2026-10-25 已具备：自回归生成（`NtCrystalGenerator`）、内置推理
（`NtCrystalReasoner` 前向/反向链）、代码执行（`NtCodeSandbox` 白名单/超时/DryRun
默认）—— 见 `ABSORPTION-BATCH-22-REASONING-EXEC-2026-10-25.md`。

但用户指令「**搜索外部信息，自我重构自己的缺陷**」仍有两条**结构性未接线**：

1. **外网漫游是人工两步衔接**：`nt-crystal-smelter` 只被动读
   `~/.neotrix/crawl_queue.jsonl`，队列必须由人先跑 `nt-crystal-crawl` 才有料。
   bin 头注自认「真机外网漫游是后续接线点」⇒ 晶体**不能自主发起**搜索。
   （`nt-crystal-serve` 有 `web_fetch`/`web_search` 能力，但 smelter 够不着。）
2. **缺陷发现之后没有下一环**：晶体能发现缺陷（`MoltScan` 弱记忆、
   `contradictions` 未裁决项、推理反向链缺口），但**没有一个把「缺陷」翻译成
   「该改什么、怎么改、凭什么改、怎么回滚」的结构化产物** ⇒ 发现停在 report
   字段里，操作员看不到可裁决的行动项。

## 来源（逐条引文 + 许可）

| 外部源 | 许可 | 引文（file:line / URL） | 我方落点 |
|---|---|---|---|
| `Adam-AtlasSoftware/kraken` | GPL-3.0-or-later | README「Safety model」段：*"Code a model writes for the rewrite pipeline builds and runs **only in a sandbox**, and **only you can accept it**"*（https://github.com/Adam-AtlasSoftware/kraken） | `nt_self_refactor.rs` **只提案不自动改码**：`NtRefactorProposal` 带 `rollback_hint`，采纳权在操作员 |
| `anthropics/knowledge-work-plugins` | Apache-2.0 | 仓库结构约定：每插件含 `SKILL.md` + `tests/contract.json`，能力以「契约 + 自证」交付（https://github.com/anthropics/knowledge-work-plugins） | `nt_self_refactor.rs` 每条提案 `is_complete()` 出厂自检（四字段齐备才允许出现） |
| `langfuse/langfuse` | MIT | 可观测性三件套「trace → score → dataset」：**观测结果必须落成可对账的记录**，不只打点（https://github.com/langfuse/langfuse） | bin 侧把提案 append 到 `refactor_proposals.jsonl`（可对账、可跨轮 diff） |
| `nicobailon/pi-subagents` | MIT | README Builtin agents 表：*"**evidence-auditor** \| Independently checks whether important research claims are supported by their sources"*（https://github.com/nicobailon/pi-subagents） | `inference_gaps()` 复用推理内核 `reason_backward` 的 `missing_premises`（不自造第二套缺口判据） |
| `Cranot/super-hermes` | MIT | README Skills 表：*"`/prism-full` \| Multi-pass pipeline with **mandatory adversarial self-correction** — later passes attack earlier findings"*（https://github.com/Cranot/super-hermes） | 提案排序 `severity` 降序 + `destructive` 单列 ⇒ 「破坏性动作」不会被淹没在建议级里 |

## 熔炼为已有（B10.2）

- ⛔ **零新增依赖**：外网抓取复用仓内既有安全原语
  `nt_http::fetch_safe_http_with_retry`（SSRF guard + DNS pin + 429/503 指数退避），
  与 `nt-crystal-crawl` 同口径 ⇒ 不自造第二个取数器。
- ⛔ **不动内核热路径**：`NtSmelter::run_once` 签名不变（仍收单个
  `&dyn NtExternalFetch`），「本地四源优先、外网补缺口」的顺序策略由 bin 侧
  组合器 `NtChainFetch` 承担 ⇒ 内核零改动、既有测试零改动。
- ⛔ **不自动改源码**：自我重构的产物是提案而非 patch。依据
  `DEADCODE-ADJUDICATION-2026-10-09.md` 实测：三处「死代码」裁决**三次全部
  在取证阶段翻转** ⇒「删掉一段没找到消费者的代码」不可逆，而「没找到消费者」
  是最容易取错证的断言。
- HTML→文本 / title 抽取在 bin 内自建最小实现（10 行级纯函数）：
  `nt-crystal-crawl` 已有同功能但 **bin 间不共享模块**，按「能一行吗」级
  不值得为此提共享 crate。

## 落点（file:line）

- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_self_refactor.rs`（新，532 行）
  — `NtSelfRefactor::propose` 四类缺陷 → `NtRefactorProposal`；
    `NtRefactorKind`（含 `is_destructive`）、`NtRefactorSeverity`、
    `NtRefactorReport::sorted` / `destructive_count`。
- `neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs:36` — `pub mod nt_self_refactor;` + glob re-export
- `neotrix-core/src/bin/nt_crystal_smelter.rs` — `NtWebRoamFetch`（URL 提取 +
  安全抓取 + 落 crawl 队列）、`NtChainFetch`（本地优先/外网补缺）、
  `--roam-web` / `--roam-web-max-urls` 参数、每轮 `refactor_proposals.jsonl` 落盘。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_smelter.rs`
  — `NtSmelterReport::goals` 新字段（外网拉取器需要本轮 goal 文本；
    trait `fetch(&self, budget)` 不传上下文的固有限制）。

## 测试（变异证据）

`nt_self_refactor`（lib，7 条，全绿）：
- `test_propose_finds_all_three_defect_classes`：三类缺陷各至少一条 +
  **区间互补**（`confidence ∈ [molt_floor, cfloor)` 才提「复核」，低于
  `molt_floor` 由第 1 类提「蜕皮」）。
- `test_propose_never_proposes_incomplete`：出厂自检（四字段齐备）。
- `test_propose_is_read_only`：提案器零副作用（前后 episodes/theories/
  contradictions 条数一致）。
- `test_severity_ordering_is_deterministic`：两次 `propose` 排序逐项相同。
- `test_no_duplicate_proposal_per_target`：同一 target 不出两条提案。
- `test_propose_empty_core_yields_empty` / `test_prune_proposal_is_destructive_only_for_prune`。

`nt-crystal-smelter`（bin，14 条，全绿，含 5 条新增）：
- `test_extract_urls_scheme_and_punctuation` / `_cap_and_dedup`
- `test_html_to_text_strips_script_style_and_tags` / `_truncates_on_chars`
- `test_chain_fetch_local_only_when_web_absent`

**变异证据（2026-10-25 实测，均先探针后还原）**：

| 变异 | 结果 |
|---|---|
| `is_url_char` 加入中文句号 `\u{3002}` | `test_extract_urls_scheme_and_punctuation` **FAILED**（left: `https://example.com/a。`）⇒ 测试真的能判红 |
| 矛盾过滤反转（`is_empty` → `!is_empty`） | `test_propose_finds_all_three_defect_classes` **FAILED** |
| 区间判据退化为只看 `cfloor` | `test_no_duplicate_proposal_per_target` + `test_propose_finds_all_three_defect_classes` **双 FAILED** ⇒ 「同一目标两条打架提案」这个真病被抓到 |

还原后复跑：lib 7/7、bin 14/14 全绿。

**设计缺陷自查（本轮实测抓到并修掉）**：
第一版用 `already_prune` 去重替代区间判据，导致 `molt_floor=0.30` 时
`confidence=0.20` 的理论被第 1 类提走 ⇒ 「复核」类**结构性不可达**
（与 `try_local` 第②级被反向链挤成死代码是**同型病**：兜底放在主路径之后）。
已改为区间互补并加变异证据锁死。

## 合规

- 过 `plugins/scripts/ops/nt_absorption_evidence_gate.py`（引文段 + 逐条 URL + 落点文件存在）。
- 生产代码无 `unsafe` / `unwrap` / `expect` / `panic!`。
- `python3 plugins/scripts/ops/nt_lock_audit.py neotrix-core/src` ⇒ 可疑 0。
- 层归属：`nt_self_refactor.rs` 在 `l5_cognition/nt_crystal_core`（内核），
  不引用 `plugins::`（G1 方向律）；IO 全在 bin（组装层），与
  `NtVerifierAdapter` 同位。
