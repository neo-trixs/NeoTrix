# 已废止 / 已被取代的文档索引 — 2026-10-09

> **目的**：`AGENTS.md §6.3` 只**口头**废止了两份 `EVOLUTION-ROADMAP-CODE-NODES`，
> 而本仓实际有 **30+ 份**已被取代的文档仍留在 `docs/architecture/` 与 `docs/sessions/`，
> 文件名与标题都看不出它们已过期 ⇒ 下一个 agent 读到它们并据以行动。
>
> 本文把这层知识**落成可检索的文件**，而不是留在某一份 handoff 的正文里。

## 判据（不是按日期猜）

一份文档进入本表，需满足**任一**：

1. **有带日期的继任者**，且继任者明确声明取代它；
2. 被 `AGENTS.md` / `ARCHITECTURE.md §13` / `DIR-REMEDY` **明文废止**；
3. 全部内容已被同主题的更新文档覆盖，且自身带有「已作废 / 已被推翻」的自述。

⛔ **不按「旧」进表**。一份 30 天前的文档如果仍准确，它是活账。

---

## A 类 · 明文废止（AGENTS §6.3 直接点名）

| 文档 | 废止依据 |
|---|---|
| `docs/architecture/evolution/EVOLUTION-ROADMAP-CODE-NODES-2026-09-28.md` | AGENTS §6.3「⛔ 勿读、勿实现」 |
| `docs/architecture/evolution/EVOLUTION-ROADMAP-CODE-NODES-2026-09-29.md` | 同上（两份同一 commit `b721a277`） |
| `docs/architecture/misc/misc/ARCHITECTURE.md` §1–§12 | 被**同文件 §13** 推翻 ⇒ 只读 §13 起 |

## B 类 · 已被带日期的继任者取代

| 文档 | 继任者 |
|---|---|
| `docs/architecture/misc/misc/TODO.md`（2026-10-06） | `FOLLOWUP-TASKS-2026-10-09.md` + `AGENTS.md §0` 决策树 |
| `docs/architecture/misc/roadmap/IGNITION-CHECKLIST.md` | `FINAL-ROADMAP-2026-09-29.md` |
| `docs/architecture/misc/misc/PHASE2-IMPLEMENTATION-DISPATCHER.md` | 同上 |
| `docs/architecture/five-entity/FIVE-ENTITY-TASK-CHECKLIST.md` | 同上 |
| `docs/architecture/misc/batch/BATCH-FIX-CHECKLIST-2026-09-28.md` | `TODO.md:1332` 记为已合并 |
| `docs/architecture/decision/DECISIONS-REQUIRED-2026-09-29.md` | `DEBT-LEDGER §757 裁决` |
| `docs/architecture/core/NEOTRIX-IMPLEMENTATION-ROADMAP.md` | `FINAL-ROADMAP-2026-09-29.md` |
| `docs/architecture/game/GAME-ROADMAP-2026-09-24.md` | `NT-GAME-CONVERGENCE-2026-10-06.md` |
| `docs/architecture/evolution/EVOLUTION-EXPERIMENT-DEBT-2026-09-29.md` | `FOLLOWUP-TASKS-2026-10-09.md` |
| `docs/architecture/misc/misc/LINGEE-INSPIRED-EVOLUTION-ROADMAP.md` | `EVOLUTION-EXPERIMENT-DEBT` → 本表 |
| `docs/architecture/emergence/EMERGENCE-ROADMAP-2026-10-03.md` | `FOLLOWUP-TASKS-2026-10-09.md` |
| `docs/architecture/followup/FOLLOWUP-TASKS-2026-10-06.md` | `FOLLOWUP-TASKS-2026-10-09.md` |

## C 类 · docs/sessions/ 里的 2026-09 下旬批量回填档（43 份）

以下 **43 份**由 bulk commit（主体为 `e06a5c2d`）批量回填，正文为一次性快照
（实测：`ls docs/sessions/handoff-*.md | rg '202609(2[0-9]|30)' | wc -l` = **43**，2026-10-09）：

```
20260927-final            20260928-algo-extraction    20260928-consolidated
20260928-merge-readiness  20260928-new-window-opening 20260928-ratchet-final
20260929-absorption-round2 20260929-b2-noise-final   20260929-salvage-archive
20260930-second-tree-final 20260930-silentfix-imstop 20260930-tier1-struct-pilot
EVO04-browse-20260926     S39-20260926                absorption-round24-20260930
cocoons-health-20260928   codemap-20260927            consolidate-all-windows-20260928
crystal-consolidate-20260928 decision-20260927        decompose-parity-20260930
dialog-spec-20260927      dir-arch-20260927           disease-list-20260927
evo-20260926              evolution-20260929          fiveentity-20260923
generative-20260924       global-todo-20260926        hf-batch-absorb-20260928
layout-spec-20260927      loop-20260927              medical-absorb-20260928
mimo-rlenv-absorb-20260928 neobot-absorption-20260928 neobot-desktop-20260930
ntbrowse-20260923         qwen-mm-20260928            secondtree-reflow-20260930
spire-restore-20260923    test-debt-20260928          type-fusion-20260929
ui-opt-20260927           loop-20250925（⚠️ 年份疑似笔误 2025）
```

**继任者**：`docs/architecture/misc/directory/DIR-REMEDY-2026-09-28.md`、
`ARCHITECTURE-MAP-ROADMAP-V2 §11`、`ARCHITECTURE.md §13`。

⚠️ **两处例外**（见 D 类）：`20260928-new-window-opening` 与 `20260928-consolidated`
仍被 AGENTS §6.1 指定为必读。另 `disease-list-20260927` 被 AGENTS §6 引为**历史教训**
—— 读它是为了学教训，**不是**为了取行动项。

## D 类 · ⚠️ **陈旧但仍被 AGENTS §6.1 指定为必读**（最容易踩）

| 文档 | 状态 | 正确用法 |
|---|---|---|
| `docs/sessions/2026-09/handoff-20260928-new-window-opening.md` | 陈旧 | 只取「主工作树不是可信地面真相」这条纪律 |
| `docs/sessions/2026-09/handoff-20260928-consolidated.md` | 陈旧 | ⛔ **动手前必读其 §2 勘误表** —— 4.1/2.1/2.2/5.2/4.4 的台账前提已被实测证伪；照原文做会重造已存在的东西 |

ⓘ D 类这两份是本仓**最容易造成实际损失**的一类：
它们既被指定必读，又已被证伪。`AGENTS §6.1` 已写「⛔ 动手前必读其 §2 勘误表」，
本文只是把该警告再落一次到可检索的位置。

---

## E 类 · 与本文相邻的活账（**别误伤**）

| 文档 | 为什么不是废止 |
|---|---|
| `docs/sessions/handoff-2026-10-0[5-9]-*.md` | 带日期、带证据、当月；`FOLLOWUP-TASKS-2026-10-09.md` 逐条复核过 |
| `docs/sessions/handoff-20260928-*` 其余 | 见 D 类 —— 陈旧但被指定必读，取用方式受限而非禁用 |
| `docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md` | 被 AGENTS §6 指定为排期真源 ⇒ 虽陈旧**不可废止**，只能订正（见 `FOLLOWUP-TASKS §3.3` T10） |
| `docs/architecture/misc/misc/DEBT-LEDGER-2026-10-07.md` | 活账；个别条目陈旧但整体在维护 |
| `docs/architecture/misc/misc/TODO.md`（根） | 活账；顶部区自声明作废，`:1065+` 仍活 |

---

## 复核命令

```sh
# 本表是否仍准确（文件名是否还在）
git ls-files docs/architecture sessions | while read -r f; do :; done
ls docs/architecture/evolution/EVOLUTION-ROADMAP-CODE-NODES-*.md   # 应存在（A 类已废止但文件保留）
ls ARCHITECTURE.md 2>&1 | head -1                          # 应「不存在」⇒ 证明 FEATURE-MAP 那处路径确为笔误
ls docs/architecture/misc/misc/ARCHITECTURE.md | head -1             # 真实位置
```

## 变更纪律

新增/删除本表条目时，提交里必须带**一条失效依据**（哪份继任者的哪一行声明了取代）。
⛔ 不要因为「这份文档看起来旧」就加进来 —— 那会让本表退化成日期排序。

*2026-10-09 建。本表只列**已核实**的取代关系；不确定的一律不进表。*