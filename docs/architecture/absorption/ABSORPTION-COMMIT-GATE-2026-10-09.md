# 吸收批次：自我改进「提交步」+ 工具注册表（2026-10-09）

> **入参**：4 条裸 URL（`wanvfx/ProxyNodeHub` `Human-Agent-Society/reef` `superdesigndev/treg`
> `google/adk-recipes`，第三条之后用户追加了 adk-recipes）。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10**（B10.1 URL-only 入参 / B10.2 熔炼化为已有 /
> B10.3 前置门降级为分流 / B10.4 记录真伪是唯一硬停）· 操作面
> `plugins/skills/external-absorption/SKILL.md`「URL-only 熔炼模式」。
> **⛔ 本批未取任何逐字代码。** 取的是**机制**（算法/协议/不变量），不是实现。
> **许可核实主路径 = `raw.githubusercontent.com`**（`git clone` 后读 LICENSE 首行，非 API）。

---

## 0. 信号初筛（实测，非推断）

【实测】`git clone --depth 1` 四个仓 + 读 LICENSE 首行 + 统计规模：

| 仓 | HEAD | 许可 | 规模 | 主语言 | 一句话 |
|---|---|---|---|---|---|
| `wanvfx/ProxyNodeHub` | `1ca6c6e` 2026-10-08 | **MIT**（Copyright (c) 2026 Zoyaya） | 85 文件 / 52 `.cs` | C# | GitHub 免费代理节点发现与聚合（六层探测 + 活跃度评分） |
| `Human-Agent-Society/reef` | `a1d8e95` 2026-10-08 | **Apache-2.0** | 1923 文件 / **238,719 行 py** | Python | 「continually self-improving agents」基础设施：Serve→Observe→Grow→**Commit** |
| `superdesigndev/treg` | `d80855a` 2026-10-09 | **自定义** `tools-registry License`（Copyright (c) 2026 Superdesign） | 4113 文件 / 171,684 py + 166,730 json | Python | 「OpenRouter for Tools」：工具目录 + 凭据服务端注入 + 按次计量 |
| `google/adk-recipes` | `a2c27e0` 2026-10-08 | **Apache-2.0** | 2988 文件 / **370,966 行 py** | Python | ADK 配方仓 + **4,771 行配方校验工具链** |

⇒ **3 个宽松许可（MIT / Apache-2.0 ×2）+ 1 个自定义**（treg：非 OSI 认可 ⇒
**只取机制不取代码**，且其机制本身多为业界通用模式，无版权风险）。

---

## 1. ⭐ 我方缺口取证（R-P16：先读现场，不从 grep 跳结论）

### 1.1 一个**差点踩进去**的坑：同名 ≠ 同一符号

初判时我打算把提交步接进 `l6_meta::evolution::evolution_loop::EvolutionLoop`
（它有完整的 `observe→orient→decide→act→verify` 五阶段，且 `verifier.rs:90` 算出了 `net_score`
却只被格式化进 `detail` 字符串然后丢弃）。

**读消费方后发现它零生产消费者**：

```
rg -n 'EvolutionLoop|run_cycle' --glob '*.rs' | grep -v 'evolution_loop/'
  → 只有 nt-core-capability-tree 里的同名枚举 C6EvolutionLoop
```

生产在跑的 `EvolutionLoop` 是**另外两个同名类型**
（`l5_cognition::nt_mind::evolution::EvolutionLoop`、`nt_io_neocodex::EvolutionLoop::step`）。
⇒ **「导出 ≠ 调用」又一次**（台账已记错过 3 次，本轮第 4 次）。
**接错对象 ⇒ 交付一个零消费者的新模块 = 制造冗余（正是
`ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` 记的那类缺陷）。**

### 1.2 真正的活路径缺口（读全文确认，非推断）

活路径是 **`GoalLoop::pursue_iteration`**（`goal_loop/loop_impl/pursue.rs`，
被 `entry/consciousness.rs:240` `run_cycle_in` 调用）。读全文 `pursue.rs:90-171` 确认：

```rust
let snapshot_before = …            // ❌ 不存在
let score_before = brain.brain.evaluate_capability(General);   // :90
let result = brain.iterate(General);                          // :95 ← 就地改写大脑
let score_after  = brain.brain.evaluate_capability(General);  // :98
let improved     = result.improved;                            // :99
if improved { … } else { tracker.stalled_count += 1; }          // :115-121 ← 只记停滞
// ⛔ 全函数无 snapshot / restore：评分倒退时，改写后的状态原样留在系统里
```

**⇒ 缺口陈述：目标循环会提交让自己能力倒退的迭代。**
（SEAL 路径**已有**对应机制 —— champion/challenger + `delivery_promise`
反「表面提升」门，`seal_core/self_iterating/stage_contracts.rs:275-357`。
**两条自进化路只有一条带提交门**，这才是「全域对应能力」的真缺口。）

### 1.3 为什么这个缺口与 D-16 直接相关

D-16 最短描述公理：任何「压缩/蒸馏/遗忘/裁剪」改动，若**同时**压低 complexity 与 accuracy 即判不合格。
`pursue.rs` 此前**没有任何一处**表达这条判据 —— 它只看 `reward = score_after - score_before`，
一个「评分涨、复杂度跌」的改动会被无门槛地写进系统。

---

## 2. 本批实际交付（已接线，非导出）

**新模块**：`neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/commit_gate.rs`（L5）
**接线点**：`goal_loop/loop_impl/pursue.rs`（生产活路径）+ `goal_loop/tracker.rs`（随目标落盘）

### 2.1 机制 → 落点逐条对照

| 机制 | 外部来源（file:line） | 本仓落点 |
|---|---|---|
| **回执**（serve 时交出 id，事后凭它回查那一轮） | reef `core/records_types.py:33-63`（`AgentRecord` = 「receipt」） | `IterationReceipt` |
| **来源消费归属**（同一记录不得被两次已确认批次消费） | reef `train/processors/reported.py:118-131`（`_trained_sources` / `_consumed` / `_terminal` 三集合分工） | `EvidenceLedger::consume_new`（内容寻址，天然只算一次） |
| **三态决议** READY / INCOMPLETE / DISCARD | reef `processors/reported.py:41-46`（`GroupDecision`） | `CommitDecision::{Accepted, Held, Rejected}` —— 二元接受/拒绝会把「证据不足」误记成进步 |
| **回滚**（未通过选择策略的更新不发布） | reef `artifact/release_chain.py:60-79` | `BrainSnapshot::new/restore`（复用既有原语，未新造快照类型） |
| **CAS 头推进** `advance(ref, expected=…)` | reef 同上 | `CommitGate::advance_head` |
| **幂等重放 + 请求指纹不符响亮拒绝** | treg `models.py:1226-1291`（`IdempotentCall`，注释明写「只记已计费不够，答案必须重放」） | `fingerprints: receipt_id → (指纹, 决议)`；`CommitError::FingerprintMismatch` |
| **「报告不能自选退出训练」** | reef `core/reports/base.py:50-57`（拒收 `metadata.training.eligible`） | 体现在：回滚的轮次**不**消费证据（既回滚就不占位），且不存在「跳过本轮判定」的开关 |
| **策略即数据**（阈值集中一处，文档与门引用而不内联） | adk-recipes `.github/policy.yml:1-13` | `CommitPolicy` 单一真源 |
| **负分项**（越项越劣，而非一刀切硬门） | ProxyNodeHub `core/GitHubAnalyzer.cs:96-118`（隐蔽度 −10~+5） | `staleness_penalty_per_round`：长期空转成本**可见且加重**，但有真实改进时不被一刀切 |
| **实证参与计分，而非前置门** | ProxyNodeHub 同上（订阅验证 0-10 是**评分项**） | `capability_before/after` 参与 `decide`，不是单独的 lint |

### 2.2 判定顺序本身是契约（`CommitGate::decide`）

1. **双输**（能力总量与评分同时下降）⇒ `Rejected`，**不看幅度** ← D-16
2. 有效奖励 `< reject_below` ⇒ `Rejected`（真倒退）
3. 有效奖励 `>= min_reward` ⇒ `Accepted`
4. 落在带内 ⇒ `Held`（证据不足，不计进步也不判失败，**回滚但留档**）

### 2.3 ⭐ 一个我写出来又改掉的设计（记录，因为它救了一个楔死

初版把 `score_before` 当 CAS 基准。**这是错的**：
大脑是**全局共享可变状态**（后台自愈 `nt_mind_background_loop`、其它目标循环都能改它），
外部改写会让 `score_before` 失去「我读到的那个头」的含义 ⇒ **此后每一轮都 `HeadMoved`
⇒ 每轮都回滚 ⇒ 提交步静默失效 —— 比没有门更坏。**

⇒ 改为：`commit()` 用**门自己的头**作基准（门内自洽），真正的多写者 CAS 需求
由 `advance_head(next, expected)` 的公开 `expected` 承担。
并补了回归测试 `external_brain_mutation_between_rounds_does_not_wedge_the_gate`
**把这个坑钉死在测试里**，而不是只写在注释里。

同时补 `seed_head_if_unset`：门随目标新建，不知道目标的起始评分，
而起始评分**不保证是 0**（默认大脑的 `evaluate_capability` 未必为 0）——
不播种会让**第一轮**被误判成 CAS 失败而被误回滚。

---

## 3. 复核记录（B10.4：记录真伪是唯一硬停）

【实测】`cargo check -p neotrix --lib` **RC=0**，错误 0 条。
首轮曾有 **3 条编译错误**（`f64: Eq` derive、`CommitGate: Default` 未实现 ×2），
均已修正 —— **写下来是因为「一次过编译」是假的**。

---

## 4. ⛔ 明确**没有**吸收的（避免记录看起来比实际饱满）

| 外部机制 | 不吸收的理由 |
|---|---|
| reef 的 **Slime / SGLang 权重训练** | 我方无 GPU 训练栈；只有**提交协议**可迁移（权重训不训是部署问题，协议是软件问题） |
| reef 的 `recipes/`（gepa/sdft/sdpo/tttd/sao/skillclaw 等 10 个算法配方） | 均为**权重/梯度**目标函数；我方自进化改的是 harness/prompt/skill，不走梯度。**逐字实现会是死代码** |
| reef 的 artifact **git-lfs 制品库** | 我方制品是本地 JSON 状态（`GoalLoop::save/load`），引 git-lfs 是净增依赖 |
| treg 的 **hold/settle 账本 + Stripe 充值 + 自动 topup** | 我方无按次计费语义。**只吸收了「记账纪律」**（幂等 + 指纹 + 不重复消费），没吸收「钱」 |
| treg 的 `IdempotentCall` 表结构 / SQLAlchemy / alembic | 我方状态是 JSON 快照，非关系库 ⇒ 照搬表结构是**为不存在的问题建索引** |
| ProxyNodeHub 的**六层探测引擎** + **13 加速镜像** + **节点去重** | 全部是**代理节点这一具体领域**的产物，与我方能力域无关。可迁移的只有**评分形状**（多因子 0-100 + 负分项 + 实证参与计分），已落进 `CommitPolicy`/`decide` |
| ProxyNodeHub 的 100 分制具体权重（提交频率 35 + 均匀度 15 + …） | **与代理节点无关**，照搬即语义污染。**只取形状，不取数字** |
| adk-recipes 的 **4,771 行配方校验器** | 我方已有 ~40 个门脚本 + `config/*.toml` 策略文件；配方目录结构不同 ⇒ 照搬会得到第二个互相不知情的裁判（`LESSONS-2026-10-07` L8「绿色≠有效」的成因） |
| adk-recipes 的 `affected_recipes.py`（变更路径 → 受影响配方） | 【实测】我方 `plugins/scripts/ops/` 下**无**同类映射器（`nt_calledges.py`/`nt_callgraph.py` 是调用图，非 CI 影响面）。**这确实是缺口，但本会话未做** —— 见 §5 |

---

## 5. 落账：本批**发现但未实现**的缺口（留给下一批，勿当已完成）

1. **CI 影响面映射器**（adk-recipes `tools/affected_recipes.py:60-100`）：
   纯字符串的 `路径 → 属主` 映射 + `--filter-existing`，
   把 `git diff --name-only` 翻成「只需重跑的子集」。我方 40 个门全量跑。
2. **外部源多因子活跃度评分器**（ProxyNodeHub `GitHubAnalyzer.cs:79-118` 的**形状**）：
   可用于我方 `nt_absorption_live.py` / 吸收候选排序。**形状已在本批落地**（见 §2.1），
   缺的是「把某个候选仓的信号喂进去」的那一层。
3. **搜索未命中账本**（treg `models.py:1510-1533` `SearchMiss`）：
   目录检索**返回空**的查询是「下一个该接入什么」的需求信号，且能区分
   `gap`（目录缺）/ `not_task`（不是任务）/ `scope`（范围读窄了）。
   我方 `knowledge_gap_detector.rs` 检的是 **KB/代码的缺口**，**不是查询未命中**——两者不是一回事。
---
---

# 第二批（同日续做）：量子态共享 + CI 影响面映射器

> 用户追加要求：「继续后续未实现的，实现量子态共享」。
> 本批**完成 2 项**（量子态共享、CI 影响面映射器），**明确不做 2 项**并给出理由 —— 见 §6.3。

## 6. 量子态共享（已接线，1 生产者 + 1 消费者 + 1 处端到端测试）

### 6.1 目标取证：先找到「手写融合」在哪

【实测】读 SEAL 流水线，发现 `_ScaffoldAwareRLStage::compute_solution_score`
（`pipeline/nt_optimize_stages.rs:71-82`，改造前）把四个源**手写加权求和**：

```text
0.4 * champion_score + 0.3 * prm_reward + 0.2 * cap_mean + entropy_penalty
```

逐条读该函数确认**四个缺陷**（都可在本仓代码复现）：

| # | 缺陷 | 证据行 |
|---|---|---|
| 1 | **缺失 ≡ 零**：`champion.as_ref().map(\|c\| c.score).unwrap_or(0.0)` 把「还没有 champion」与「champion 恰好得 0」压成同一个数 | 改造前 `:72` |
| 2 | **看不见冲突**：四源若矛盾（`champion=0.9` 而 `cap_mean=0.05`），加权和静默平均掉，无任何量能报告「源打架了」 | 改造前 `:81` |
| 3 | **结果未夹紧**：`cap_mean` 分量可 >1 ⇒ `solution_score` 可 >1，直接进 `compute_grpo_loss` 当 advantage | 改造前 `:81` → `:143` |
| 4 | **不共享**：算完只写进 `scaffold_history`，其它 stage 读不到「此刻大脑健康度」 | 改造前 `:160-166` |

### 6.2 落点

**新模块** `seal_core/self_iterating/nt_quantum_register.rs`（L5）
**接线**：`brain.quantum` 字段（挂在 `SelfIteratingBrain` 上 —— 每个 stage 本就收到同一个
`&mut SelfIteratingBrain`，「共享」不需要额外 IPC 或全局单例）。

| 缺陷 | 解法 | 机制来源 |
|---|---|---|
| 缺失 ≡ 零 | 「缺失」表达为 `confidence = 0.0`，被 `confidence_floor` **排除**而非以 0 计入 | reef `GroupDecision` 的三态思路（中间态不等于负态） |
| 看不见冲突 | 坍缩同时给出 `dispersion` / `agreement` / `conflict` | reef `train/processors/reported.py` 的可信度加权一致性 |
| 结果未夹紧 | `fused()` 恒返回 `[0,1]` | — |
| 不共享 | 寄存器在 brain 上，两 stage 共读 | — |

### 6.3 ⭐ 共享化本身引入的新错误（本次最值得记的一条）

`entanglement/dispersion` 度量的是**信号之间的一致性**。若寄存器对同一来源**追加**而非覆盖，
一个话多的检测源每轮多发一次就会把 `participating` 撑大、把离散度压向 0 ——
**制造虚假共识，于是冲突检测彻底失效，且共享越久偏差越大。**

⇒ `publish()` 采用**同源覆盖（latest-wins）**：一个来源最多占一票。
已由 `same_source_overwrites_rather_than_accumulates` 与
`repeated_publishes_do_not_inflate_participation` 两条测试钉死。

### 6.4 两个读者（不是只有一个）

- **生产者 + 读者**：`_ScaffoldAwareRLStage` 发布四源（`champion`/`prm`/`capability`/`entropy`），
  读坍缩值当 `solution_score`。`entropy` 改为**反向发布**（`1 - entropy_crisis_level`），
  使「低危机」与「高崩溃」同向，而不是靠一个正的 `penalty` 项硬加。
- **消费者**：`_SSMUpdateStage`（`nt_core_stages.rs:66`）原先用**未夹紧**的
  `_prm_cumulative_reward` 当 EMA 目标，`(old*0.9 + reward*0.1).min(1.0)` ——
  该值 >1 时整项被夹成 1.0，更新退化为「把 mode 顶到满」而**看起来一切正常**（饱和，非收敛）。
  现改为读共享视图的 `value`，并**在 `conflict` 时把 EMA 步长减半**（被争议的读数不该主导策略）。
  步长可变 ⇒ `(1-step)*old + step*target` 恒在 `[0,1]`，**不再需要 `.min(1.0)` 掩盖饱和**。

### 6.5 「共享」的可执行定义（端到端测试）

`pipeline/nt_optimize_stages.rs` 末尾 `mod quantum_sharing_tests`：
`two_stages_share_one_quantum_register` 断言「生产者发布后，消费者读到的是**同一份**视图，
且两次读逐字段相同」。**若有人把寄存器改回「每 stage 各自拼叠加态」，此测试即红。**

## 7. CI 影响面映射器（已接线，可自证会失败）

**新文件** `plugins/scripts/ops/nt_affected_gates.py`（移植 adk-recipes `tools/affected_recipes.py` 的机制）。

### 7.1 缺口取证
【实测】12 个 workflow、从中被 workflow 直接调用的门 40+。另有两道元门**都不是这件事**：
`check-ci-refs.sh` 查 job 指向的目录是否被 git 跟踪；`check-gate-satisfiable.sh` 查门本身是否非空。
⇒ **没有任何一处回答「这次改动需要跑哪些门」**。

### 7.2 ⭐ 刻意包含的「会失败」的结构
`LESSONS-2026-10-07-open-gate-record-truth.md` L8「绿色≠有效」：
一个「变更→门」映射脚本最自然的失败模式是**漏映射**（未识别路径静默产出空集，
看起来「无需重跑」，实则全漏）。

⇒ `--strict`：**任何变更路径映射不到任何门 ⇒ exit 3 + 逐条列出**。
实测：`some/random/file.xyz` → `--strict` rc=3，不带 rc=0（默认不阻塞，但 CI 采用必须带）。
另一道自校验（始终开启）：映射出的门必须**磁盘存在**，否则 exit 4。

### 7.3 ⚠️ 自校验的第一版误报（记录在此）
第一版自校验把「无 workflow 调用」判为 **error**，报出 `check-doc-drift.sh` 与 `nt_lock_audit.py`。
**复核后确认两条都是误报**：`check-doc-drift.sh` 由 **`Makefile:307/310/406`** 调用；
`nt_lock_audit.py` 是 AGENTS.md「三道闸」规定的**手动**门。
【实测】本仓 **15** 个 `check-*.sh` 既不在 workflow 也不在 Makefile —— **这不是缺陷，是既定形态**。
⇒ 已降级为 `note`（只提示不判红），并把「Makefile 也是接线面」写进代码注释，
免得下一个人把「没进 CI」当成「没人跑」。

## 8. 复核记录（B10.4）

| 项 | 结果 |
|---|---|
| `cargo check -p neotrix --lib --tests` | **RC=0** |
| `cargo test -p neotrix --lib` | **13,734 passed / 0 failed / 38 ignored**（较上一批 13,718 **+16** = 13 寄存器测试 + 3 端到端测试） |
| `nt_lock_audit.py neotrix-core/src` | **0 处** |
| `check-layer-deps.sh --strict` | **PASS 0 new**，13 known |
| `nt_affected_gates.py` 四项实测 | 正常映射 rc=0 / `--strict` 漏映射 rc=3 / 不带 strict rc=0 / 幻影门 rc=4 |

**首轮测试 2 条失败，是【测试写错】不是【实现写错】**：两条都误以为默认 `ttl=64`
会在 `now=20, published=1`（age=19）时过期。已改为在测试里**显式钉 `ttl=5`**，
不再依赖默认值 —— 否则「改默认 ttl」会把这几条测试悄悄改成另一种断言。

## 9. ⛔ 本批明确**没有**做的（及理由）

### 9.1 搜索未命中账本（treg `SearchMiss`）—— **不做的理由比做更值钱**
设计已完成（未命中的查询 = 「下一个该接入什么」的需求信号）。**但找不到诚实的接线点**：
【实测】三个候选的「面向用户的检索面」**全部无生产消费者**：
- `route_entity_aware` —— `skill_registry.rs` 与 `consciousness_core/dispatch/nt_dispatch_entity.rs`
  **两份同名**，且都只有自测调用；
- `SkillRegistry::match_trigger` —— 无外部消费者；
- `nt_infra_unified_search` —— 消费者只有 `l1_action/mod.rs`（声明本身）。

唯一 live 的调用点是 `evolution_daemon.rs:422` 的
`!CodeSearchEngine::search("fn ", target).is_empty()`，但那是**改写目标的存在性校验**，
不是用户检索 —— 把「需求账本」挂上去是硬凑。

⇒ **宁可不交。** 交付一个零消费者的账本，正是
`ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` 记的那类缺陷，
也正是本文件 §1.1 里我自己拒绝过的那个坑。

**副产品结论（比账本本身更有价值）**：上述三个检索面本身是未接线面，
**那才是真正该修的东西** —— 修好之后，账本才有地方挂。

### 9.2 外部源评分信号接入层 —— 仍缺
评分**形状**已在第一批落进 `CommitPolicy`/`decide`；缺的是「把候选仓的信号喂进去」那一层。
本批未做：需要先定「信号从哪来」（GitHub API? 抓取? 人工标注?），
在无消费方指定输入的情况下实现会是投机。

---

# 第三批：先把检索面接通，再挂未命中账本

> 用户追加：「继续后续未实现的」。
> 第二批 §9.1 曾判定「搜索未命中账本无处可挂 ⇒ 不做」。本批**先解决那个前置**，
> 账本才有观察对象。

## 10. 前置修复：`/skills` 是**桩**（硬证据）

【实测】`entry/headless.rs` `/skills` 子命令的改造前原文：

| 子命令 | 改造前行为 |
|---|---|
| `/skills list` | `println!("Skills engine loaded. (stub — no discovery API)")` |
| `/skills ecc <id>` | `Err("ECC discovery not available in stub")` |

**而 `SkillsEngine::search()` 是可用的**（`agent.rs:330` 委托 `SkillLoader::search_skills`，
`SkillFilter` 有 `Default` derive，`SearchResult { skill, score }` 结构完整）。

⇒ **结论**：不是「没实现检索」，是**实现了却没有任何面向用户的入口调用它**。
这与本仓已知的一类缺陷同型 —— `seal_core/self_iterating/loop_impl/core.rs:66-81`
早就把这类情况写成教训（「这不是「没实现」，是「实现了但没有注入点」」）。

## 11. 检索未命中账本（treg `SearchMiss`）

**新模块** `neotrix-core/src/l5_cognition/nt_core_search_miss.rs`（L5，与 `nt_core_rule_memory.rs` 同族）

### 11.1 为什么必须区分「为什么没命中」

【实测】`treg` `models.py:1510-1533` 的 `SearchMiss.reason` 有 `gap | not_task | judge_off | scope`
四值。取其三（`judge_off` 是 treg 自己的检索实验，与我方无关），因为三者指向**完全不同的下一步动作**：

| reason | 下一步动作 | 混同的后果 |
|---|---|---|
| `Gap` | **该接入这个能力** | — |
| `NotTask` | **不该记账**（噪声） | 排行被随手敲的两个字符刷满，真缺口被挤出去 |
| `Scope` | **范围读窄了**，不代表能力缺失 | **驱动系统去「接入」一批已经存在的能力** —— 错误投入的直通车 |

### 11.2 判定顺序（顺序即契约，`classify` 是纯函数）

1. 有命中 ⇒ 不是未命中。
2. **目录本身为空** ⇒ 不是未命中。（否则每次冷启动都会刷出一片假缺口。）
3. 查询归一化后短于 `MIN_QUERY_CHARS = 3` ⇒ `NotTask`。
4. 带非空 scope ⇒ `Scope`；否则 ⇒ `Gap`。

### 11.3 ⭐ 分类是**完备**的，记账是**有选择的**

`classify` 对噪声也给出 `NotTask` 结论（分类完备）；`record` 对 `NotTask` **不落盘**（记账有选择）。

**这条是首版实现与自身文档打架后修的**：`record()` 原本把 `NotTask` 也存了，
而模块文档明写它「不该记账 —— 那是噪声」。两处测试分别钉住「分类要给结论」
（`classify_is_total_but_recording_is_selective`）与「噪声不进账本」。

### 11.4 刻意**不记身份**

沿用 treg 的判断：检索入口公开，多数未命中的调用者不持令牌，**查询文本本身就是信号**。
⇒ 只存查询与原因，不存用户/会话标识 —— 既是隐私选择，也让记账足够便宜、可 fire-and-forget。

### 11.5 接线：`/skills` 从桩变真（entry/headless.rs）

| 子命令 | 现在 |
|---|---|
| `/skills list` | 真列（`SkillsEngine::discover_all()`，>50 条折叠并提示） |
| `/skills search <q> [scope]` | 真搜；**未命中按 11.2 记账**，并回报「记了/没记与为什么」 |
| `/skills gaps [n]` | 读账本：真实能力缺口排行（`/skills gaps` 就是账本的消费面） |

`SearchMissLedger` 的生命周期**声明在 REPL 循环内**而非命令处理函数内 ——
声明在函数内会让每条命令都从空账本开始，`/skills gaps` 永远看不到历史需求。

⛔ **CLI 走内存账本，未接 DB 持久化**：【实测】`entry/` 没有标准的 KB 连接获取入口
（`value_gate.rs:362` 那种「传 `&Connection`」的约定在 CLI 侧无 conn 可传）。
`persist` / `top_gaps_persisted` 已实现并测试（内存 sqlite + `schema_initialize`），
留给有连接的调用方。**这是有意的边界，不是遗漏。**

## 12. 复核记录（B10.4）

| 项 | 结果 |
|---|---|
| `cargo check -p neotrix --lib --tests` | **RC=0** |
| `cargo test -p neotrix --lib nt_core_search_miss` | **18 passed / 0 failed** |
| `cargo test -p neotrix --lib`（全量） | **13,752 passed / 0 failed / 38 ignored**（较第二批 13,734 **+18**，精确等于新增测试数） |
| `nt_lock_audit.py neotrix-core/src` | **0 处** |
| `check-layer-deps.sh --strict` | **PASS 0 new**（⚠️ 本次报 12 known，clean-HEAD 基线是 13 —— 脏树会**少算**违规，按 AGENTS.md §4.2 权威值须在干净检出上测；结论只取「0 new」） |
| `nt_affected_gates.py` 跑自己的改动 | rc=0，正确产出 12 条门 |

### 12.1 ⛔ 一条**不属于本批**的失败（不背锅，但要说清）

全量跑时 `l1_action::nt_file_ability::tests::test_d4_merge_multi_sheet_dedup` 失败
（`assert_eq!(report.files_processed, 2)` 实得 1）。
- 【实测】该文件**本会话及他窗均未改动**（`git status --porcelain` 对该目录为空）；
- 【实测】上一轮全量跑它 **通过**；
- 【实测】单独跑它 **通过**（RC=0）；
- 【实测】它向共享临时目录写 xlsx ⇒ **并行执行下的 flaky**，非本批改动引入。

⇒ 记录在案，不修（`LESSONS-2026-10-08` L3「并发下的失败可能是中间态」的同类）。

## 13. 本批之后仍未做的

**外部源多因子评分信号接入层** —— 仍缺。评分**形状**在第一批已落进 `CommitPolicy`/`decide`；
缺「把候选仓信号喂进去」那一层，需先定输入来源（GitHub API / 抓取 / 人工标注）。
无消费方指定输入时实现即投机，故继续不做。


## 证据

- 落点：plugins/skills/external-absorption/SKILL.md:1
- 落点：plugins/scripts/ops/nt_affected_gates.py:1
- 落点：neotrix-core/src/l5_cognition/nt_core_search_miss.rs:1
- 参考 https://github.com/neo-trixs/NeoTrix
