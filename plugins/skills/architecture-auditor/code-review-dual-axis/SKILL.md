---
name: "code-review-dual-axis"
description: "双轴并行代码审查 — Standards 轴（合规）与 Spec 轴（是否做出了要求的事）互盲独立出证，合并取并集"
version: "1.0.0"
author: "NeoTrix (melted from mattpocock/skills two-axis code review, MIT, 2026-10-20)"
triggers: 双轴审查, code review, standards vs spec, 互盲审查, review 两轴
---

# Dual-Axis Code Review — 互盲的两条轴

> **为什么存在**：单份报告会**锚定** —— 审查者一旦看到别人的结论，就停止寻找自己那类问题；
> 把两条轴写进一份报告，实际发生的不是「两种视角」，而是「先写的那个视角 + 附和」。
> 本技能把两条轴做成**互盲并行**：同一份 diff，**各自只看自己那轴的输入**，各自独立出证。

## 两轴（缺一不可）

| 轴 | 问的问题 | 输入（互盲：不给对轴的输入） | 典型 finding |
|---|---|---|---|
| **Standards** | 这处改动**合规**吗？ | diff + `docs/standards/NEOTRIX-STD-1.0.md` · `RUST-STANDARDS.md §17` · `.neotrix/layer-map.json` · `docs/architecture/OWNERSHIP.md` · 命名/分层门 | 加 `unsafe`、`unwrap/expect/panic!`、跨层直连（应走**消费方那层**的 facade）、模块名缺 `nt_` 前缀、层归属错 |
| **Spec** | 这处改动**做出了要求的事**吗？ | diff + 任务/ADR/issue **原文**（含验收条件） | 漏验收项、范围蔓延（做了没要求的事）、「部分完成」当完成、断言口径与任务不一致 |

⛔ 两轴**不得互读**对方结论（含中途状态）；⛔ 不得做成「一份报告写两栏」。

## 流程

1. **冻结输入** —— 定 `base..head`（`git diff <base>..<head>`）；任务原文与验收条件抄成 Spec 轴输入；
   标准清单（上述正典 + 相关门）抄成 Standards 轴输入。**冻结后才开审**（避免边审边改输入）。
2. **并行开审（两轴各一代理）** —— 两条轴**同时**跑，互不可见。每条 finding 必须带：
   `file:line` + 轴 + 严重度 + 断言 + **可复跑命令/输出**。
   ⛔ 无证据的 finding 不许进报告（取证粒度纪律：`RUST-STANDARDS.md §17.11` —
   截断的 grep 只能支持「存在」，不能支持「不存在」；数量必须附复跑命令）。
3. **合并 = 并集** —— 只对「同一 `file:line` + 同一成因」去重；**两轴冲突时显式记录对峙**
   （各自证据都写上），⛔ 不许取平均、不许静默摘掉一方。
4. **裁决** —— 每轴独立给 verdict（pass/fail）；**任一轴 fail ⇒ 整体 fail**。
5. **事后校准（推荐）** —— 用一个**已知缺陷**的合成 diff（一处标准违规 + 一处 Spec 偏离）验
   两轴各自能抓到**自己那轴**的；抓不到 ⇒ 该轴本轮**不可信**，⛔ 不许用「看过了没问题」代替。

## 判据（Dead / Live）

- **Dead**：单代理一份报告自称两视角；两轴在报告里互相引用对方结论；findings 无 `file:line`
  或无可复跑证据；severity 取平均；冲突被静默消解；只跑了 Standards（或只跑了 Spec）就说「审完了」。
- **Live**：两轴各自独立成文并落盘（带时间戳）；每条 finding 带 `file:line` + 证据命令；
  合并表显式列并集与冲突；任一轴 fail 即整体 fail。

## Exclusions（不适用）

- 7 维系统/架构健康审计 ⇒ 用 `rev-officer`（它是**单轴报告**；本技能不替代它）。
- 真窗 UI 回归 ⇒ `plugins/skills/dev-tools/real-window-probe/SKILL.md`（⛔ mock 不算）。
- 纯事实门（层依赖/命名/契约/漂移）⇒ 直接跑对应门；本技能审的是**门覆盖不到的语义面**。

## 输出契约

```
findings: [{axis: "standards"|"spec", file, line, severity, claim, evidence}]
union:    合并表（去重后）
conflicts: [{file, line, standards_claim, spec_claim, evidence_both}]   # 有则必列
verdict:  {standards: pass|fail, spec: pass|fail, overall: pass|fail}  # 任一 fail ⇒ overall fail
```
