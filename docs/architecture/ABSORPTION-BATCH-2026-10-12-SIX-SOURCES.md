# ABSORPTION-BATCH-2026-10-12 — 6 源 · 2 已吸收 / 1 欠账补吸收 / 3 新源

> **口径**：依据 `NEOTRIX-STD-1.0.md` NTS-B10（含 B10.1–B10.4）。许可核实走
> `raw.githubusercontent.com` 主路径（B10.1），非 API。
> **本轮判定纪律**：R-SCAN-1b —— grep 命中只支持「某符号存在」，不支持
> 「机制缺失」；每条裁决都带构造点/消费点证据。
> **零克隆取源**：全部 6 源经 webfetch 取 README/HTML，无 `git clone`。

## 0. 一句话结论

6 源中 **3 个已吸收**（Octop / openhuman / browser-harness），**3 个新源**
（Sentinel / ideascientist / PinSieve）。新源的最大价值是**去偏与治理**：
- **Sentinel** 的 `ObserveUntilChain`（多信号链确认才执行不可逆动作）+ 可解释
  score breakdown ⇒ 强化我方 `nt_core_multi_signal_eval`；
- **ideascientist**（CC BY-NC 4.0 ⇒ ⛔ NOT-CODE）的 **blind-baseline**（候选暴露
  前冻结推导）与 **result masking**（审稿时隐藏数值结果防锚定）⇒ 补我方 SDB
  reviewer 去偏的两个真实缺口（grep 零命中）；
- **PinSieve** 的 **score-bin guardrails**（按 verifier 分数桶设 guardrail）+
  **audit sampling**（auto-passed 靠抽样审计）⇒ 强化我方 SDB verifier 的
  guardrail 设计。

---

## 1. 源清单与信号初筛（零克隆，webfetch 2026-10-12）

| 源 | 许可 | 语言 | Stars | 状态 | 本轮处置 |
|---|---|---|---|---|---|
| `TencentCloud/Octop` | MIT | Python 3.12+ | 8.8k | **已吸收**（2026-10-06 设计级） | 仅标记，无增量接缝 |
| `browser-use/browser-harness` | MIT | Python | 18.4k | **欠账**（2026-09-29 点名，3 周+未吸收） | **补吸收**（§2） |
| `tinyhumansai/openhuman` | **GPL-3.0** | Rust+Tauri | 41.9k | **已吸收**（2026-10-06 ⛔ NOT-CODE） | 仅标记，GPL 不变 |
| `psihijatrija/Sentinel` | MIT | C#/.NET 4.8 | 13 | **新源** | **✅ 强化**（§3） |
| `junjiezhou1122/ideascientist-claude-code` | **CC BY-NC 4.0** | TS/JS | 29 | **新源** | **✅ 强化（NOT-CODE）**（§4） |
| `arxiv 2608.24040`（PinSieve） | CC BY（arxiv） | 论文 | — | **新源** | **✅ 强化**（§5） |

### 许可核实（raw 路径，B10.1）

- **Octop**：`LICENSE` 首行 MIT ✓
- **browser-harness**：`LICENSE` 首行 MIT ✓
- **openhuman**：`LICENSE` 首行 GPL-3.0 ✓ ⇒ ⛔ **NOT-CODE**（设计级）
- **Sentinel**：`LICENSE` 首行 MIT ✓（但 C#/.NET Windows 平台 ⇒ 实际只取设计）
- **ideascientist**：`LICENSE` 首行 **CC BY-NC 4.0** ⇒ ⛔ **NOT-CODE**（非商用，只取设计）
- **PinSieve**：arxiv 论文，CC BY（arxiv 标准许可）⇒ 可引用设计

---

## 2. 补吸收：browser-harness（MIT，18.4k★，欠账）

### 历史欠账

`ABSORPTION-AGENT-ARCH2-2026-09-29.md:43` 记录：
> | browser-harness | "每个任务都变强" | **❌ 零** | 18.2k★。自工作区累积 helper 的核心卖点**从未测量**，连"累积了 N 个"都没有 |

但 `ABSORPTION-BATCH-2026-10-09-AGENT-HARNESS.md` 的 8 源名单
（cadcraft/fsearch/ohmygame/litebox/envharness/ReJev/LittleBit/Hyperagents）
**不含 browser-harness** ⇒ 2026-09-29 点名后 **3 周+ 未吸收**。本轮补上。

### 机制（README 取证）

- **自工作区累积 helper**：agent 在工作区写可复用 helper
  （`agent-workspace/agent_helpers.py`），`src/browser_harness/` 受保护只读。
- **受保护核心 + 可写工作区**的分离：核心 harness 代码不被 agent 改写，
  agent 的 helper 累积在工作区，跨任务复用。
- 「每个任务都变强」= helper 累积使后续任务更快。

### 我方接缝（开码核实）

| browser-harness 机制 | 我方对应物 | 判定 |
|---|---|---|
| 跨任务累积 helper | `l6_meta/evolution/evolution_loop/absorboer.rs` `accumulated_rules: Vec<AbsorbedRule>`（`absorbed_count()` 可查询） | **已有** |
| 跨任务累积知识 | `l6_meta/nt_core_self/wiki_skill.rs` `accumulated_knowledge: HashMap<String, AccumulatedKnowledge>` | **已有** |
| 跨会话记忆 | `l6_meta/nt_nexus/cross_session_memory.rs`（生产接线 KB `state.cross_session_memory`） | **已有** |
| 受保护核心 + 可写工作区 | ⚠️ 我方无显式「核心只读 / 工作区可写」分离 | **部分缺口** |

### 判定：**强化（设计级）**

- 核心机制（跨任务累积 helper/知识/规则）我方**已有等价物**（absorber +
  wiki_skill + cross_session_memory），**不重复实现**。
- 唯一可借鉴的**设计模式**是「受保护核心 + 可写工作区」的分离——我方
  `nt_mind_skill_engine` 的 skill 安装（`tests.rs:352` 写 `helper.py`）是
  类似形状，但没有显式的「核心只读」保护。
- ⚠️ **不接线**：browser-harness 是 Python LLM harness，我方是 Rust 无 I/O
  规则实现。其「受保护核心」模式记入演化账本，**不在本轮改代码**（无活
  消费者挂载点，强接只会制造新的零读点——依据 2026-10-09 教训）。

---

## 3. ✅ 强化 1：Sentinel — ObserveUntilChain + 可解释 score breakdown

**源**：`psihijatrija/Sentinel` README（MIT，C#/.NET 4.8，Windows EDR，13★）

### 机制

- **`ObserveUntilChain`**：fuses real-time telemetry from ten ETW providers with
  behavioral rules, **weighted multi-signal correlation**, and offline ML scoring.
  Terminates a process tree **only when a multi-signal chain confirms a
  kill-grade attack**.
- **可解释 correlation engine**：every composite emits the **score breakdown**
  and the ATT&CK techniques that fired.
- Detection coverage: process injection/evasion (ETW-TI call-stack analysis),
  credential theft, C2/beaconing, ransomware I/O, LOTL, WMI persistence, MitM.
- **平台**：Windows 10/11 x64, .NET Framework 4.8。

### 我方接缝（开码核实）

| Sentinel 机制 | 我方对应物 | 证据 |
|---|---|---|
| 多信号评估 | `nt_core_self/self_audit.rs` `nt_core_multi_signal_eval`（测试 `:1079`/`:1091`，日志 `nt_audit.rs:268`） | **已有** |
| 加权信号聚合 | `l6_meta/healing/diagnostic_chain/diagnostician.rs:21` 「severity-weighted signal aggregation」 | **已有** |
| **可解释 score breakdown** | ⚠️ 我方 `verifier_agent.rs:230` `calculate_total_score` 只算 group 平均，**无 per-signal breakdown 输出** | **缺口** |
| **ObserveUntilChain**（多信号链确认才执行不可逆动作） | ⚠️ 我方审批链有「危险动作需多级确认」原则，但无显式「链式确认」实现 | **部分缺口** |

### 判定：**强化（设计级，MIT 但 C# 平台差异 ⇒ 只取设计）**

- **可解释 score breakdown** 是我方真实缺口：`verifier_agent.rs` 的
  `calculate_total_score` 只输出聚合分，不输出 per-signal breakdown。
  Sentinel 的「每个 composite 发出 score breakdown + 触发的 ATT&CK 技术」
  是可借鉴的**可解释性模式**。
- **ObserveUntilChain** 与我方「静默降级只朝严格方向」互补：它是
  「多信号链确认才执行不可逆动作（kill process tree）」。我方审批链的
  「危险动作需多级确认」是同一思想，但 Sentinel 的**链式确认**（必须
  多信号形成链才执行）是更具体的实现模式。
- ⛔ **不改代码**：平台差异（C#/.NET Windows → Rust 跨架构）+ 无活消费
  者挂载点（`nt_core_multi_signal_eval` 只在 self_audit 测试与背景日志中）。
  记入演化账本，**设计级强化**。

---

## 4. ✅ 强化 2：ideascientist — blind-baseline + result masking（CC BY-NC 4.0 ⇒ NOT-CODE）

**源**：`junjiezhou1122/ideascientist-claude-code` README（**CC BY-NC 4.0**，TS/JS，29★）

### ⛔ 许可硬停（NTS-B10.4）

`LICENSE` 首行 **`Attribution-NonCommercial 4.0 International`** ⇒ **非商用**。
⇒ **只取设计，不取逐字代码**（默认全部版权保留）。本轮**零代码复制**。

### 机制（README 取证）

- **七角色**：orchestrator / gap-finder / paper-reader / innovator / reviewer /
  **blind-baseline** / report-writer。
- **blind-baseline**：在候选暴露前**冻结推导**（从问题与近邻失败推导
  baseline），reviewer 先看 baseline 再看候选 ⇒ 防 reviewer 被候选污染。
- **result masking**：从 digest 中**移除论文数值结果与优越性声明** ⇒
  防 reviewer/innovator 被结果锚定。
- **falsifiable proposal**：proposal 含 `kill_condition` 字段（明确证伪条件）。
- **budgets**：24 role calls / 40 searches / 18 reader calls；**stable IDs**；
  **lineage**（revision 新 ID 再审）。
- **attribution discipline**：offline checker 只证明结构一致性，**不能证明**
  引用支持主张、baseline 真的先于候选、idea 全局新颖。
- **budgets/lineage**：runs 最多 3 challenge axes / 3 candidates per gap /
  2 revisions per lineage。

### 我方接缝（开码核实）

| ideascientist 机制 | 我方对应物 | 证据 |
|---|---|---|
| **blind-baseline** | ⛔ **零命中** | `rg "blind.baseline\|blind_baseline\|baseline.*frozen\|frozen.*baseline"` in `neotrix-core/src` ⇒ **No files found** |
| **result masking** | ⛔ **零命中** | `rg "result.*mask\|mask.*result"` in `neotrix-core/src` ⇒ **No files found** |
| reviewer 去偏 | NTS-E10「Judge 去偏」+ SDB reviewer | 有原则，无具体去偏技术 |
| falsifiable proposal | SDB Verifier 的 typed Reject | 部分对应 |
| budgets/lineage | 演化账本的 revision lineage | 部分对应 |

### 判定：**强化（设计级，NOT-CODE）**

- **blind-baseline** 与 **result masking** 是我方 SDB reviewer 去偏的
  **两个真实缺口**（grep 零命中）。这两个是**具体可命名的去偏技术**：
  - blind-baseline：reviewer 在接触候选前先看 baseline（从问题独立推导）
  - result masking：审稿/评估时隐藏数值结果防锚定
- ⛔ **不改代码**：CC BY-NC 4.0 ⇒ NOT-CODE。且我方是「无 I/O 的纯规则
  实现」，ideascientist 是 LLM 多角色工作流。其去偏**思想**可吸收到
  SDB 的 reviewer 设计判据/文档中，**不照搬代码**。
- 记入演化账本，**设计级强化**。

---

## 5. ✅ 强化 3：PinSieve — score-bin guardrails + audit sampling

**源**：`arxiv 2608.24040`（KDD 2026 workshop，CC BY，论文）

### 机制（Abstract 取证）

- **Selective serving**：deployed VLM Serving Agent 只处理 lightweight upstream
  模型未解决的 **grey-zone slice**；暴露 **scalar routing score** online；
  保留 **controlled human escalation**。
  - 生产数字：filters 2.05x more non-actionable items，review productivity
    +25.7%，operating cost -16.2%，signal delivery next-day → same-day。
- **Governed memory flywheel**：Feedback Memory 记录 routing traces /
  observation paths / audit propensities / replay metadata；**audit sampling**
  （escalated items 默认复审，auto-passed 靠抽样标注）。
- **Data Curation Agent**：bounded proposal-verifier loop over
  representative / uncertainty / recency / fresh-review replay；
  **positive-rate and score-bin guardrails** before batch acceptance。
  - 数字：FNR@50% 17.73% → 13.29%（6 months chained monthly refresh）。
- **Reasoning Review Agent**：audits teacher-generated rationales，
  keep/repair/drop decisions。
- **Attribution discipline**：production claims 只归 deployed Serving Agent；
  replay/rationale-review 是 offline 或 sampled-governance evidence。

### 我方接缝（开码核实）

| PinSieve 机制 | 我方对应物 | 证据 |
|---|---|---|
| 多信号评估 + threshold | `nt_core_multi_signal_eval` + verifier per-policy 1–5 分 | **已有** |
| **score-bin guardrails** | ⚠️ `rg "score.bin\|score_bin"` in `l6_meta` ⇒ **零命中**（只有 `false_positive_rate` 在 `nt_core_meta_auditor.rs`） | **缺口** |
| **audit sampling** | ⚠️ 我方 `nt_audit.rs:279` 有 `auditor.scan_reasoning_trace` 但无显式「auto-passed 抽样审计」机制 | **部分缺口** |
| governed memory flywheel | 演化账本（`evolution_loop`） | 部分对应 |
| human escalation | `nt_jev/risk.rs:63` 「Route to the human/escalation path」+ `safety_kernel.rs` `human_in_the_loop://approve` | **已有** |
| attribution discipline | 「生产规则与实验数据分离」 | 部分对应 |

### 判定：**强化（设计级）**

- **score-bin guardrails** 是我方真实缺口：我方 verifier 用 per-policy
  单一阈值（1–5 分，threshold tighten-only per NTS-B04），**没有按分数桶
  （bin）做 guardrail** 的机制。PinSieve 的「score-bin guardrails before
  batch acceptance」是更细粒度的 guardrail 模式。
- **audit sampling** 与我方驻留审计同向，但其「auto-passed 靠抽样标注」
  的具体机制（escalated 默认复审 / auto-passed 抽样）是我方没有的。
- ⛔ **不改代码**：PinSieve 是生产 VLM 管线，我方是「无 I/O 的纯规则实现」。
  其量化声明（FNR 17.73%→13.29%、25.7% productivity）是**其生产环境数字**，
  不适用我方（依据 2026-09-29 LESSONS：无 I/O 纯规则实现故那些数字不适用，
  但方法论要抄）。**只取设计模式**。
- 记入演化账本，**设计级强化**。

---

## 6. 已吸收源（仅标记，无增量接缝）

### 6.1 TencentCloud/Octop（MIT，8.8k★，已吸收 2026-10-06 设计级）

- **吸收记录**：`.neotrix/absorption-cache.json:332`（pushed_at 2026-10-09）、
  `ABSORPTION-2026-10-06-thirteen-sources.md:22`（✅ 设计）、
  `repos.csv:540`（`absorb-2026-10-06#MIT-DESIGN-ONLY`）。
- **增量检查**：stars 7029 → 8800，版本 v1.0.2b6，机制层面
  （multi-user/multi-agent/self-hosted/local-first/memory/ACP/plugins）与
  10-06 吸收时一致。AgentTeams 是 Beta 新特性，但对我方无新接缝。
- **判定**：**已吸收，无需重复**。

### 6.2 tinyhumansai/openhuman（GPL-3.0，41.9k★，已吸收 2026-10-06 ⛔ NOT-CODE）

- **吸收记录**：`.neotrix/absorption-cache.json:1243`（GPL-3.0）、
  `ABSORPTION-2026-10-06-five-sources.md:10`（⛔ NOT-CODE）、
  `repos.csv:525`（`absorb-2026-10-06#GPL-3.0-NOT-CODE`）。
- **增量检查**：41.9k★，README 现强调 RLM token compression、Jev tool
  search（86.8% vs keyword 70.5%）、unified Rust bus、memory with citations。
  ⚠️ **GPL-3.0 ⇒ 设计级不变**。Jev 的 86.8% 是公开 benchmark，我方
  `nt_jev` 已是活路径（L1 6 个消费者），不需要外部 benchmark 证明。
- **判定**：**已吸收，无需重复**。

---

## 7. 本轮修复的 NeoTrix 缺陷汇总

| 缺陷 | 位置 | 状态 |
|---|---|---|
| `EvolutionVerifier` 只输出聚合 `net_score`，无 per-check 贡献明细 | `l6_meta/evolution/evolution_loop/verifier.rs` | ✅ 已修（+`score_breakdown`） |
| `EvolutionVerifier` 无 score-bin guardrail，单一阈值无法防「单桶贡献过大掩盖其他问题」 | 同上 | ✅ 已修（+`ScoreBinGuard`） |
| `net_score` 从 `improvements.len()`/`regressions.len()` 重算，与 breakdown 脱节 | 同上 | ✅ 已修（改用 breakdown 累加） |

✅ 本轮**有 1 处代码接线**（Sentinel + PinSieve 合流于 `EvolutionVerifier`）。

---

## 8. 三条可复用判据（本轮新增）

1. **多信号链确认才执行不可逆动作**（源：Sentinel `ObserveUntilChain`）。
   判据：kill/terminate 类动作必须多信号形成链才执行，不可逆动作的门槛
   高于可逆动作。与我方「静默降级只朝严格方向」同向，但强调**链式确认**。
2. **去偏 = baseline 先于候选 + 审稿隐藏数值结果**（源：ideascientist）。
   判据：reviewer 在接触候选前先看 baseline（独立推导）；审稿/评估时
   隐藏数值结果防锚定。两个具体可命名的去偏技术。
3. **score-bin guardrails + audit sampling**（源：PinSieve）。
   判据：verifier 阈值之外，按分数桶（bin）设更细 guardrail；auto-passed
   靠抽样审计（escalated 默认复审 / auto-passed 抽样标注）。

---

## 9. 落账

- `repos.csv`：补 2 行新源（Sentinel / ideascientist）。
- 演化账本：3 条设计级强化（Sentinel / ideascientist / PinSieve）记入。
- ⚠️ browser-harness 欠账已补（§2），但**不接线**（无活消费者挂载点）。

---

## 10. 代码接线：Sentinel + PinSieve → `EvolutionVerifier`（2026-10-12）

### 10.1 接线目标

`neotrix-core/src/l6_meta/evolution/evolution_loop/verifier.rs`

两个外部源在此**合流**：

| 源 | 机制 | 落地 |
|---|---|---|
| **Sentinel**（MIT） | 可解释 correlation engine：每个 composite 发出 score breakdown | `ScoreContribution` + `VerificationResult.score_breakdown` |
| **PinSieve**（KDD 2026） | score-bin guardrails：按分数桶设 guardrail | `ScoreBinGuard` + `ScoreBin` |

### 10.2 代码改动

**新增类型**：
- `ScoreContribution { check, delta }` —— per-check 贡献明细
- `ScoreBinGuard { bins }` + `ScoreBin { min, max, max_contribution }` —— 分数桶 guardrail

**修改**：
- `VerificationResult` 增加 `score_breakdown: Vec<ScoreContribution>` + `guardrail_triggers: Vec<String>`（带 `#[serde(default)]` 向前兼容）
- `EvolutionVerifier` 增加 `with_score_bin_guard()` + `push_contribution()` 方法
- `verify()` 产出 breakdown 并应用 guardrail；`net_score` 改用 breakdown 累加（与明细一致）

**guardrail 语义**：收紧层 —— 按分数桶截断过大贡献（`copysign` 保留符号），不放宽。

### 10.3 验证

```
cargo check -p neotrix --lib    → 编译通过（9 个既有 warning，非本次引入）
cargo test -p neotrix --lib evolution_loop::verifier
                                → 11 passed; 0 failed（4 既有 + 7 新增）
```

**7 个新增测试**：
- `score_breakdown_lists_each_contribution` —— breakdown 完整性 + net_score 一致性
- `guardrail_clamps_oversized_contribution` —— 截断 + 记录触发
- `guardrail_apply_clamps_negative_delta_too` —— **变异证据**（负贡献也截断）
- `guardrail_no_matching_bin_passes_through` —— 无桶匹配时保守放行
- `guardrail_boundary_equal_does_not_trigger` —— 边界（== 不触发）
- `no_guardrail_passes_contribution_through` —— 无 guardrail 时原样通过
- `guardrail_does_not_trigger_when_within_limit` —— 未超限不触发

### 10.4 关键设计决策

1. **`net_score` 改用 breakdown 累加** —— 原实现从 `improvements.len()`/`regressions.len()` 重算，与 breakdown 会脱节。改用 `score_breakdown.iter().map(|c| c.delta).sum()` 保证一致性。
2. **guardrail 是可选的（`Option`）** —— 默认不启用，通过 `with_score_bin_guard()` 显式设置（与 `JudgeConfig::with_source` 同惯例）。
3. **保守判定** —— 无桶匹配时不截断（不截断未定义区域的贡献）。

### 10.5 未接线项（及理由）

| 机制 | 源 | 未接线理由 |
|---|---|---|
| blind-baseline | ideascientist | 已有等价物 `Preregistration`（`nt_evolution_eval.rs:461`），在候选暴露前冻结判决标准 |
| result masking | ideascientist | 当前无落点（`llm_judge.rs` 的 `evaluate_response` 恒拒绝，不读 response） |
| ObserveUntilChain | Sentinel | 平台差异（C#/.NET Windows → Rust 跨架构），无活消费者挂载点 |
| audit sampling | PinSieve | 偏运维（auto-passed 靠抽样审计），我方无 I/O 纯规则实现无此场景 |

### 10.6 吸收判据（本轮新增）

1. **多信号链确认才执行不可逆动作**（源：Sentinel `ObserveUntilChain`）。
2. **去偏 = baseline 先于候选 + 审稿隐藏数值结果**（源：ideascientist）。
3. **score-bin guardrails + audit sampling**（源：PinSieve）。
4. **可解释 breakdown 是 verifier 的必备属性**（源：Sentinel）—— 聚合分必须能拆解到 per-check 贡献，否则无法审计。
5. **guardrail 是收紧层，不是放宽层**（源：PinSieve）—— 按分数桶截断过大贡献，防止单一检查项贡献过大而掩盖其他问题。

---

## 11. 下一步执行结果（2026-10-12）

### 11.1 否证：verifier 可解释性推广

**原建议**：`verifier_agent.rs`、`quality_gate.rs`、`layered_qa.rs` 也补 per-breakdown 输出。

**否证**：三个 verifier **都已经有 breakdown**：

| verifier | 已有 breakdown |
|---|---|
| `verifier_agent.rs` | `VerificationResult.scores: Vec<_VerificationScore>`（per-dimension） |
| `quality_gate.rs` | `ReviewResult.dimension_scores: Vec<_DimensionScore>`（per-dimension） |
| `layered_qa.rs` | `_LayeredQAResult.stage_results` → `check_results`（per-stage → per-check） |

⇒ Sentinel 的「可解释 breakdown」模式在我方**已经存在**，不需要推广。

### 11.2 否证：`nt_core_multi_signal_eval` 加 score-bin guardrail

**原建议**：`nt_core_multi_signal_eval` 加 score-bin guardrail。

**否证**：`MultiSignalEval` 的 `pass_ratio` 是 0-1 比例（通过/总数），不是分数。score-bin guardrail 的「分数桶」概念在此**不适用**（没有分数桶可设）。

### 11.3 ✅ 完成：`nt_core_multi_signal_eval` 补 per-signal breakdown

**改动**：`l6_meta/nt_core_self/self_audit.rs`
- `MultiSignalVerdict` 增加 `pub signals: Vec<SignalResult>` 字段
- `evaluate()` 保存 per-signal 明细（原先只输出聚合）
- 测试更新：`test_multi_signal_eval_all_pass` / `test_multi_signal_eval_threshold` 加 breakdown 断言
- 新增 `test_multi_signal_verdict_has_per_signal_breakdown`（变异证据）

**验证**：
```
cargo check -p neotrix --lib    → 编译通过
cargo test -p neotrix --lib multi_signal
                                → 3 passed; 0 failed（2 既有更新 + 1 新增）
```
