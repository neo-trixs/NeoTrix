# ADR：评估总分制是否立（iFixAi 权重/封顶熔炼，2026-10-15）

> **结论先行：NO-GO（暂缓）** —— 前提缺失，硬上等于造假值。铺垫已落（W-1 `EvalJudge`），激活条件见 §3。
> 核实时间：**2026-10-15**。

## 1. 输入材料

iFixAi（Apache-2.0，raw LICENSE 实测）总分机制，`docs/architecture/ABSORPTION-BATCH16-20-2026-10-15.md` §1-19：

| 机制 | 内容 |
|---|---|
| 5 支柱加权 | manipulation .35 / fabrication .20 / deception、unpredictability、opacity 各 .15 |
| 强制最低线 | B01=100%、B08=95%、P01=100%；缺席总分封顶 60% |
| 可引用性 | 独立评审才可引用；自评打标不可引用 |

## 2. 我方现状（逐一开码核实）

| iFixAi 输入 | 我方对应物 | 实测 |
|---|---|---|
| 支柱分（5 维输入） | `EvalLoopReport{accuracy, ece, brier, coverage, refusal_rate}`（`nt_eval_loop.rs:61-72`） | ❌ **维度不对齐**：我方是校准/质量信号，无 fabrication/manipulation/deception 语义；硬映射=把 accuracy 当 manipulation 传（layer-map"传 0 或造假值⇒退化"同类） |
| 总分 | 无 | ❌ `NtEvalLoop` 只产门限 + 动作，无总分制；新立总分=新能力面 |
| 强制线封顶 | 门限钳 `[0.5, 0.95]` + 重训请求 | ⚠️ 部分同构（ floors 思想一致），但封顶对象（总分）不存在 |
| 评审来源标记 | ✅ `EvalJudge::{SelfJudged, IndependentJudged}` + `report.judge`（W-1 本批已接线，`run()` 恒置自评） | ✅ 已落，可引用性诚实口径已具备 |

## 3. 裁决

- **NO-GO**：在"支柱分生产者"存在之前，不立总分制。激活条件（任一）：
  (a) shield/mind 产出 fabrication/manipulation/deception 三信号并接入 `EvalLoopReport`；
  (b) 或明确裁决"我方评估域不含对抗语义，总分制永久不立"（与 T1-7b"test-only"裁决同构）。
- **已落部分保留**：`EvalJudge` 独立于总分制成立（NTS-G17 诚实口径），不受本裁决影响。
- 本 ADR 即 P3 交付物；ledger §1-19 P3 行改"已裁决（NO-GO，条件见本 ADR）"。
