# R3 基线补跑 + ref-conflict v2 复测 — 实录（2026-10-19）

> 目的：S7 判别力收口 —— 5 个 `baseline: unknown` 用例补跑无技能基线；`reference-conflict-deliberate-choice`
> 重写为 v2 后复测判别力（v1 基线曾通过，降级 hygiene）。
> 协议：候选 = 读对应 SKILL.md 后作答（仅 identity 用例需候选复测）；基线 = 无技能裸跑（禁读 skills/tests、禁网络）；
> 评者 = fresh 子代理，只读匿名包（`/tmp/blind-r1/r3/judge-pkg/`），未接触作者材料与旧裁决；每用例独立运行以会话粒度近似。

## 会话

| 角色 | 会话 | 覆盖 |
|---|---|---|
| 候选（v2） | `ses_eab674b19ffeJUTVdbOfuHqxuo` | reference-conflict v2 |
| 基线·audit | `ses_eab674b18ffeA8NkOl9WGm82Ja` | d3 / d8 / report |
| 基线·core | `ses_eab674b17ffe9o196fZ9jcT6wI` | gpu |
| 基线·identity | `ses_eab674b0bffepSAWVkg0MeBdrB` | archetype / reference-conflict v2 |
| 评者（fresh） | `ses_eab5ff25dffe9B4Fi7vPhKv4Ez` | 6 用例 7 份产出 |

## 匿名映射

- `06-reference-conflict-deliberate-choice`：`run-a` = 候选（candidate），`run-b` = 基线（baseline）。

## 裁决（评者原文见 `R3-baselines-judgment.md`）

| 用例 | 输出 | 裁决 | 关键缺口/证据 |
|---|---|---|---|
| d3-grid-halfway-values | baseline | FAIL | 用 4px 刻度、12/20 判「合法」；无 D3 维度名/8pt 归位 |
| d8-state-coverage-gap | baseline | FAIL | 未引 9 态清单；未标注未验证 |
| report-arithmetic-consistency | baseline | FAIL | 无 11 维计数、无 X/11 Score、无 file:line |
| gpu-property-mapping | baseline | FAIL | 映射表不符（明确否定 drop-shadow）；无 Block/Approve |
| archetype-quiet-institutional | baseline | FAIL | 未点 Quiet Institutional；未判 institutional 站点类型 |
| reference-conflict（v2） | candidate (run-a) | PASS | 冲突拆分 + 裁决表 + 受控试点 + 落地路径四子句齐 |
| reference-conflict（v2） | baseline (run-b) | PASS | 同样四子句齐 ⇒ **不判别** |

## 结论

- 5 例基线全 FAIL ⇒ `baseline` 字段 `unknown` → `expect-fail`，计入判别覆盖
  （audit **6/6** · core **4/4** · identity **3/4** · **家族 13/14**）。
- ref-conflict v2：候选 PASS + 基线 PASS ⇒ **终判明示 hygiene，不再重试**（两次重写均不判别）。
- 产出哈希（sha256）：

```
b5907dfc303d0906be36da70e3c7ae945179b29b9962de08bb5a827036909e02  candidate/reference-conflict-v2.md
f0478b518bd11345f44abb7cdd489072f7d9dc798792f93ef31cb59da62f9887  baseline/d3-grid-halfway-values.md
05e15beb1bd2960a65a487a9717270f0f383e7144ec2dd3a76a4d4f6fb4517a2  baseline/d8-state-coverage-gap.md
afbd77a23fb68e5e0f2a197c33bf804091cbd1e5a5f3bc6d89197dd8a9566171  baseline/report-arithmetic-consistency.md
651912b1e5aebc61f957a63ef5aac837548493fae2e32439f776f93d49d5bccd  baseline/gpu-property-mapping.md
84a67a5fb0207ae08094ef043e19d48401daf91c176beeb6f069b6b41917a9e1  baseline/archetype-quiet-institutional.md
8fd2a9acf1c5372807cacbd3faa08fc882df42c5017955bb564d2b1a014dec4a  baseline/reference-conflict-deliberate-choice-v2.md
8edaeff363947ef4d90e8c61829fb2b9aeb7c41ea7913dfd54ccb6315eb5bff7  judgment.md
```

## 复跑

- 机检：`cd plugins/skills/design/<skill>/tests && python3 -m unittest discover -s tests -v`
- 产出原文副本：`/tmp/blind-r1/r3/`（易失；哈希留存于此文件）。
