# 吸收：`morluto/rea`（2026-10-11）

> **入参**：一条裸 URL（无其他信息）。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10**（含 B10.1–B10.4）· 操作面 `plugins/skills/external-absorption/SKILL.md` §URL-only 熔炼模式。
> **本篇取设计 + 判据语义，⛔ 未取任何逐字代码** —— rea 是 TypeScript 仓，本仓是 Rust；
> 落地形态是「把它的**闭合纪律**做成 Rust 类型上的不变量」，不是移植实现。

---

## 0. 信号初筛

| 项 | 值 | 取数方式 |
|---|---|---|
| 仓 | `morluto/rea` | 用户 URL |
| ★ / fork | **85,119** / 18,469 | `api.github.com/repos/morluto/rea` |
| 语言 / 形态 | TypeScript 单仓：MCP server + CLI + agent skills（**外部仓，非本仓**） | 文件树（2,988 entries：src 1,468 / tests 717 / scripts 272） |
| pushed_at | 2026-10-11T11:11:49Z（当日活跃，未归档） | API |
| **许可** | **MIT** | **双路**：API `license.spdx_id=MIT` + `raw.githubusercontent.com/morluto/rea/main/LICENSE`（"MIT License, Copyright (c) 2026 morluto"） |
| 定位 | "Reverse engineer anything with agents, from app behavior down to native binaries." | README |

⇒ 信号充分。按 NTS-B10.1，这些字段**只记录、不否决**；本篇照常完成吸收。

---

## 1. 这篇吸收的是什么：**不是逆向，是「不知道就不许说知道」**

rea 是个逆向工程 MCP（Ghidra/Hopper/IDA/JADX/pwntools bridge、二进制/JS/Electron/.NET/Android 分析）。
它的**逆向领域知识与本仓域不符** ⇒ 不接（见 §4）。真正可迁移的是它三处**判据形状**：

| rea 文档原话 | 出处 |
|---|---|
| "The ledger is **conservative by design**. Static Application Graph facts create candidate obligations; they **do not prove** runtime or process behavior." | rea 仓内 reconstruction-obligation-ledgers.md |
| "A **green unit test cannot close a `packaged-process` obligation**. A static-only source cannot close a runtime or process claim." | 同上 §Manifest and closure |
| "`fail`, `unknown`, `unsupported`, `truncated`, and `skipped` **never aggregate to `pass`**." | rea 仓内 reconstruction-readiness.md` §Required stages |
| "Return complete evidence inline, with artifact/provider identity, source locations, Evidence references, and relevant confidence **and limitations**. **Missing coverage is unknown, not absence.**" | rea 仓内 tool-design.md` §Define the contract |
| "The verifier must **enumerate the obligation ID** and its result must be present in the input Evidence bundle." | rea 仓内 reconstruction-obligation-ledgers.md |

⭐⭐ 这五条与本仓 `AGENTS.md` 的门禁纪律**同源同构**（R-SCAN-3「未测量 ≠ 测得为否」、
`Epistemic::LowerBound`「未解析」、「门必须先证明自己能红」）——但本仓此前只在**文档纪律**层
有这些判据，**记忆侧的声明**没有对应形态。本篇把它做成类型上的不变量。

---

## 2. 四字段吸收矩阵

| Source | Pattern（机制） | NeoTrix 映射节点 | 判定 | 消费者（R-P79） |
|---|---|---|---|---|
| rea `ReconstructionObligationAuthority.ts:35` `proofAuthoritySatisfies` | **权威格**：9 值 ProofAuthority 单调格，`accepted[required].includes(actual)`；`unit` 接受全部，`packaged-process` 只接受 `packaged-process`/`live-observation`，`native-abi` 只接受自己 | `l4_emotion/nt_memory/evidence_ledger/mod.rs` → `ProofAuthority::accepts_proof` | **强化** | 见 §3 接线 |
| rea 同文件 `:18-27` `proofEvidenceAuthorities` | **取得边界表**：静态制品不能闭合运行时/进程级声明（`packaged-process` 需 `controlled-replay`） | 同模块 → `EvidenceAuthority` + `ProofAuthority::accepts_evidence` | **强化** | 同上 |
| rea 同文件 `:66-92` `evidenceAuthoritySupportsProof` | **观察级 + 枚举**：`confidence !== "observed"` 一律不可认证；verifier 结果必须 `includes("obligation_ids", expected.obligationId)` | 同模块 → `EvidenceConfidence` + `VerificationRecord::authenticates`（`enumerated_claims`） | **强化** | 同上 |
| rea `ReconstructionObligationLedgerEvaluation.ts:468-478` `obligationStatus` | **状态格**：`out-of-scope > blocked > contradicted > unknown > unowned > verified > implemented` | 同模块 → `ClaimStatus`（8 态）+ `SessionLedger::evaluate_closure` | **强化** | 同上 |
| rea 同文件 `:419-432` `evaluateDisposition` / `:486-491` `dependencyStatus` | **记录而不计为已验证**（blocked/out-of-scope 划掉仍可见）；依赖未闭合 ⇒ blocked 传播 | 同模块 → `Disposition` + `ClaimStatus::counts_as_verified` + `add_dependency` | **强化** | 同上 |
| rea `evidenceCompletionLedger.ts:69-85` `summarize` | **fail-closed 聚合**：`complete = counts.pass === records.length`；记录强制 `evidence_ids.min(1)`；空集合不是 complete | 同模块 → `CompletionSummary`（`complete = total>0 && verified==total`） | **强化** | 同上 |
| rea 同文件 `:96-101` `computeLedgerId` | **确定性账本身份**：canonical(sorted-unique) + sha256，summary/ledger_id 与 records 自校验（防篡改） | 同模块 → `SessionLedger::ledger_digest` | **强化** | 同上 |
| rea `tool-design.md:50-53` | **证据带 limitations 内联**；"Missing coverage is unknown, not absence" | 同模块 → `add_limitation`/`add_unknown`/`to_json` | **强化（部分）** | 同上 |

---

## 3. R-P79 接线（同 session 生产消费者）

### 3.1 吸收前本模块的洞（读函数体实证）

`l4_emotion/nt_memory/evidence_ledger/mod.rs`（吸收前 210 行）的 `verify_claim` 是**纯数量闸**：

```rust
let gates_passed = avg_confidence > 0.6 && supporting_evidence.len() >= 2;
if gates_passed { ClaimStatus::Verified } else { ClaimStatus::Refuted }
```

三个洞：① `EvidenceType::Inference` 与 `Observation` **同权**闭合（无权威概念）；
② 证据不足被打成 `Refuted`（= 有反证）——把「没查」说成「查过了且不成立」；
③ 无 disposition / 无聚合 / 无 digest。

### 3.2 落点（零新建平行模块）

全部注入既有 `evidence_ledger`：`ProofAuthority` / `EvidenceAuthority` / `EvidenceConfidence` /
`Disposition` / `VerificationRecord` / `CompletionSummary` 六类型 + `Claim` 七字段 +
`evaluate_one` / `evaluate_closure` / `completion` / `ledger_digest` / `to_json` 五方法。
原公开签名 `add_evidence` / `add_claim` / `verify_claim` / `detect_stall` / `get_stats` **保持兼容**；
`verify_claim` 语义改为保守（无认证记录 ⇒ `Open`，返回 false）。

⚠️ **同名≠同一符号**（`RUST-STANDARDS.md §17`）：`SourceTier` 本仓已有两份且变体完全不同
（`nt_memory_historian/nt_evidence_credibility.rs:5` Primary…Anonymous 与
`nt_memory_kb/nt_memory_sweep_20260815.rs:331` PeerReviewed…Crowdsourced）。
rea 的 authority 是**另一根轴**（证明权威 vs 证据取得边界）⇒ 本篇**不碰**任一同名类型，
在 `evidence_ledger` 内新建 `ProofAuthority`/`EvidenceAuthority`，避免第三次同名污染。

### 3.3 生产消费者

`l5_cognition/nt_mind/nt_mind/experience_tree/mod.rs` `SessionEndHook`（G3，后台循环 60s tick 驱动）：

- 原缺陷（源码注释自述）：「刚构造好的 SessionLedger **从未被序列化**，这个文件是它唯一的耐久载体」
  ⇒ 账本构造抽为纯函数 `build_session_end_ledger(session_id, cycle)`，以 `evidence_ledger` 块
  **内联**进 `~/.neotrix/pending-absorb.json`。
- **fail-closed 结论**：会话钩子的自观察**不能闭合它自己的声明** ⇒ 声明恒为 `Open`、
  `complete=false`，`log::warn!` 留痕，limitation 显式落账。
- 消费方兼容性**已实证**（非推断）：`bin/experience/exp_absorb.rs:138-207` 的 `cmd_absorb`
  以 `serde_json::Value` 按键取值、无 `deny_unknown_fields` ⇒ 新增顶层键安全。

---

## 4. 未接线项与理由（R-P79 不是「都接」）

| 项 | 理由 |
|---|---|
| rea 的 provider bridge（Ghidra/Hopper/IDA/JADX/JEB/pwntools）+ `mcpDoctor.ts` | **域不符**：rea 的 provider 是逆向引擎域；本仓 `l1_action/nt_io` 是 IO 域。硬接只会造零读点平行模块。**拒绝** |
| rea `error-contract.schema.json` 的 10 category 枚举 + `retryable` + `remediation.action` | 本仓已有错误面（`crates/neotrix-types/src/nt_error.rs`）；rea 的枚举是其 MCP 域专用。**降级**到 ledger，待有真实消费场景再议 |
| rea 逆向领域知识（反汇编/反编译/EVM/固件/APK） | 与 NeoTrix 意识架构域**完全不符**。**拒绝** |
| limitations 的完整 epistemic 面 | 部分接入：成熟度侧已有 `crates/nt-core-capability-tree/src/epistemic.rs` 的 `Epistemic::LowerBound`（未解析），本篇只给记忆侧补 `limitations`/`unknowns`，**不建平行 epistemic 类型**。**降级** |

---

## 5. 验证证据（不是「应该能跑」，是实测）

| 项 | 实测 |
|---|---|
| `cargo check -p neotrix --lib` | **RC=0，0 error** |
| `cargo test -p neotrix --lib`（全量日常档） | **13,250 passed / 0 failed / 38 ignored** |
| `evidence_ledger` 模块单测 | **21 passed**（原 3 + 新增 18） |
| `experience_tree` 单测 | **29 passed**（含新增 3 条 G3 接线回归） |
| `plugins/scripts/ops/nt_lock_audit.py`（改 `.rs` 后重跑） | **可疑 0 处，RC=0** |
| **变异测试**（「门必须先证明自己能红」） | 3 处植入全部实测见红后还原：A `NativeAbi => true` ⇒ 1 failed；B `complete = true` 恒真 ⇒ 4 failed；C `counts_as_verified` 放宽 ⇒ 8 failed。还原后复跑 21/21 绿 |
| 生产代码 `unsafe`/`expect`/`panic!` | **0 处**（顺带修掉原 `add_evidence` 里一处生产 `expect`：时钟异常降级为 0 而非 panic） |

取证实录：`docs/notes/absorption-rea-2026-10-11.md`（含 §5「未接线项与理由」与取证纪律自记）。

---

## 6. 元教训（回写给 skill 的经验）

1. **子代理连败时兜底协议真的有用**：两度连接重置后按 skill §「子代理失败兜底协议」改主 agent 手工
   webfetch + 逐条 artifact 落盘，未卡死、未提问、未半途而废。
2. **「吸收 = 补纪律」比「吸收 = 抄功能」更常见可落地**：rea 85k★ 的体量里，与 NeoTrix 域相交的
   只有判据形状；把「领域工具」整体搬过来只会制造零读点。**先问「挂哪里」再动手**。
3. **canonical digest 不能依赖 `serde_json::to_string`**：本仓 `Cargo.toml:31` 开了
   `preserve_order` ⇒ `Map` 是插入序而非字母序。digest 必须显式 `BTreeMap` + 向量 sorted-unique
   构造，否则「与构造顺序无关」这条性质 silently 不成立（且测试会假装通过）。


## 证据

- 落点：plugins/skills/external-absorption/SKILL.md:1
- 落点：crates/neotrix-types/src/nt_error.rs:1
- 落点：crates/nt-core-capability-tree/src/epistemic.rs:1
- 落点：plugins/scripts/ops/nt_lock_audit.py:1
- 参考 https://github.com/neo-trixs/NeoTrix
