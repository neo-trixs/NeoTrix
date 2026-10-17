# 后续任务 TODO — 2026-10-09（唯一权威，实测口径）

> **本文取代**：`docs/architecture/TODO-2026-10-08.md` §文档/decision 等待、
> `docs/sessions/2026-10/handoff-2026-10-08.md` 的待办段、以及本文先前版本。
>
> **规则**：每条都给出**可重跑的验证命令**与**实测值**。
> 凡未实测的标 `未测`，并写明测它要花什么。门记录纪律（R-SCAN-3）要求**带核实时间戳** ——
> 陈旧门记录比没有门记录更危险。

- 生成：2026-10-09 · 分支 `feat/multi-agent-absorb-2026-10-08`
- 测量台：共享工作树（**dirty**）。共享树给不出可信信号者，一律注明
  「须在 `git worktree add --detach HEAD` 干净检出上量」。
- ⛔ **本文只写实测到的**。文档转述若与实测冲突，**以实测为准**并顺手修掉来源。

---

## 0. 一句话

架构门全绿；**3 个红门 + 1 个给不出信号的门**；
**10 项只有 owner 能解**；**文档层面有 1 项正在造成实际损失**（10 份文档未提交）。

---

## 第一部分 · 门状态（**2026-10-09 19:5x 全量重测**）

> ⚠️ 下面这张表**整体重写过一次**。原表写于当日早些时候，
> 其中 R2/R4 已被本窗口修掉，R1/R3 的**成因也被重新定位过**。
> **按旧表行动会做无用功。**

### 1.1 🔴 红门（rc≠0）

| ID | 门 | rc | 实测值 | 判定 |
|---|---|---|---|---|
| **R1** | `check-naming.sh` | **1** | **1620** 无前缀 vs baseline 1612 ⇒ **新增 8** | ⚠️ **归属他窗，勿动**。实测 8 个新增**全部**是另一窗口的 `trade_kb` 功能（6 个 `nt_trade_kb/*.rs` + 2 个 `bin/trade_kb_*.rs`）。且该计数在本窗口工作期间**从 1619 漂到 1620** ⇒ 该窗仍在写 |
| **R3** | `check-truth-surface.sh --strict` | **1** | 28 基线 / **7 UNCOMMITTED_DEP** | ⚠️ 7 条**全是** `nt_act_trade/nt_trade_kb/*.rs`，与 R1 **同一窗口同一功能**。⛔ 共享树口径下不可解读 |
| **R6** | `check-ci-refs.sh --strict` | **1** | 3 offender → **1** | ✅ 本窗口已修 2 个（见 §3.7 T21）。剩 1 个的引用方是**他窗未提交改动** |
| **R7** | `nt_check_bytes.mjs` | **1** | 7 站点 → **1** | ✅ 本窗口已修 6 个（见 §3.7 T22）。剩 1 个 `App.tsx:163`，mtime 秒级 ⇒ **他窗正在写** |
| **R8** | `neobot-check-emergence.mjs` | **1** | **1 项红** | `nt_agent_home` claimed=`c2integrationtest` supported=`c1unittest`。⚠️ 交接说 4 项 ⇒ **已自然收敛到 1 项** |

### 1.1b ⛔ **「新增 8 个命名违规」不等于「本窗口的债」** —— 一条重要的归属判据

原表把 R1 记作「新增 3 个」并列为 P1 待修。实测归属后**完全不同**：

```
comm -23 <当前无前缀文件集> <HEAD 里的文件集>
⇒ 8 条，全部落在 nt_act_trade/nt_trade_kb/ 与 bin/trade_kb_*
```

⇒ 判据不是「谁在门报告里出现」，而是「**这些文件在不在 HEAD 里**」。
用 `git ls-tree -r HEAD` 做集合差，才能区分
「新增违规」与「**他窗尚未提交的 WIP**」。

⛔ 若按原表去「修」这 8 个，会把别人的在制品改名/搬走，
正是 AGENTS §3 禁止的「无定点不改」。

### 1.2 🟢 绿门（**附实测值**，别只记「绿」）

| 门 | 实测 | 备注 |
|---|---|---|
| `check-layer-deps.sh --strict` | **12 sites / 13 基线 / 0 new / 1 可棘轮下降** | ⚠️ AGENTS.md §4.2 写「13 known」，实测 **12 sites** |
| `check-feature-gates.sh --quick` | **PASS，8 个非默认 feature** | `desktop gateway-http ios-bridge onnx sandbox simd-vsa telemetry wecom-channel`（本轮 6→8，因门扩到 2 crate） |
| `check-fake-signal.sh` | 17 findings / 17 baseline / **0 new / 无 STALE** | 门自述：只抓名字形状，**不证语义正确** |
| `nt_lock_audit.py` ×3 tree | **0 / 0 / 0** | neotrix-core / neobot / neotrix-types |
| `nt-registry-determinism.sh` | **PASS**，326 节点 / 43 边，5 进程逐字节一致（md5 `cf9b89de…`） | |
| `nt_map_reconcile.py` | **assertions=35 holds=35 violated=0 unknown=0** | |
| `nt_mapgen.py` / `nt_topology.py` | 已刷新：`CODE-TOPOLOGY.md` 265 行；rs=2890 loc=933,254 symbols=85,616 | |
| `nt_d2_adjudicate.py` | 39 字段：**wire 29 / spec 7 / review 1 / delete 2** | 报告器非门（恒 rc=0） |

### 1.3 测试

| 目标 | 结果 |
|---|---|
| `cargo test -p neotrix --lib` | **13692 passed / 0 failed / 38 ignored** |
| `cargo test -p neotrix-neobot --lib`（默认） | **684 passed / 0 failed / 1 ignored** |
| `cargo test -p neotrix-neobot --lib --features wecom-channel,gateway-http` | **715 passed / 0 failed** |
| `cargo test -p neotrix-neobot --bin neobot` | **9 passed** |
| `cargo test -p neotrix-types --lib` | **446 passed** |
| wecom 模块连续 8 次重跑 | **全绿**（此前 6 次里 5 次红） |

### 1.4 ⛔ 仓内**没有「门运行记录」**

baselines 是**库存**不是遥测（无 `.neotrix/*gate*` 之类）。
⇒「某门 N 天没跑」**不可测**。`git log` 给的是最后**编辑**时间，不是运行时间。
实测：143 个门中，最后编辑 ≥30 天者 **0**（最老 2026-09-21）；
**3 个门从未提交**（见 T5）。

---

## 第二部分 · 交接文档梳理（**这一节是此前完全缺失的**）

`docs/sessions/` 现有 **98 份** `handoff*.md`，但 `docs/sessions/README.md:26` 的索引写「全量清单（**73 份**）」
⇒ 索引落后 25 份。按可信度分三层：

### 2.1 Tier 1 — 活账（可作为行动依据，本轮逐条复核过）

| 文档 | 覆盖 | 复核方式 |
|---|---|---|
| `docs/architecture/FOLLOWUP-TASKS-2026-10-09.md` | **本文** | 每条附可重跑命令 |
| `docs/architecture/TODO-2026-10-08.md` | wecom/SSE/裁决器/层债 | 顶部已加取代声明；4 条代码主张已验证在树 |
| `docs/architecture/D2-WAVE23-TODO-2026-10-07.md` | D2 Wave-2/3 | **重跑裁决器复现 29/7/1/2 完全一致** |
| `docs/architecture/CAPABILITY-SOURCE-OF-TRUTH-TODO-2026-10-09.md` | S1–S4 | 6/6 引用的 commit 存在且主题相符 |
| `docs/architecture/NEOBOT-GAP-TODO-2026-10-09.md` | neobot M1–M6 | 2/2 commit 存在；文件数表已复现 |
| `docs/architecture/ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` | T0/T1/T2 | 8/8 commit 存在；3 处声称的删除确认已不存在 |
| `docs/sessions/OPEN-DEFECTS.md` | 遗留缺陷总账 | 每条的代码位置已核实存在/已消失 |
| `docs/sessions/HANDOFF-TEMPLATE.md` | 交接模板（§8 收工自查必填） | AGENTS.md §1 引用为活模板 |

> 判据：这些文档**每条都带 `file:line` + 可重跑命令 + commit 哈希**，本轮**证伪不了一条**。

### 2.2 Tier 2 — 被指定为权威但**内容有矛盾**（比纯过期更危险）

| 文档 | 矛盾 | 证据 |
|---|---|---|
| `FINAL-ROADMAP-2026-09-29.md` | **被 AGENTS §6 指定为「唯一排期真源」**，却自相矛盾：`:172` 说 A6「未动（需另开裁决）」，而 `ad3309ea`（2026-10-06）标题就是「执行批次 A 的 A3 + A6」 | `git log --format=%s ad3309ea` |
| `TODO.md`（根） | 头部 `:3-15` 自声明顶部区作废、最后同步 2026-09-30；但仍有约 19 处 `裁决/阻塞` 标记。**活的部分只有 `:1065+` 的 neobot N1–N7** | 直接读 |
| `DEBT-LEDGER-2026-10-07.md` | `check-naming` 在 `:16/:365/:367/:525` 写 1615、`:555/:626` 写 1612、`:432/:471` 写 1616；AGENTS.md 写 1646 ⇒ **四个互不一致的值**。另 `:418` 说 LICENSE-EXCEPTIONS 缺，被自己的 `:780` 否定 | 见 §1.1 R1 实测 1615 |
| `LAYER-DEBT-TIERS-2026-10-03.md` | `:11`/`:94` 写 **14 known**，实测基线 13 条 | `check-layer-deps --strict` |
| `FEATURE-MAP-TASKS-2026-09-29.md` | batch-E 引用根目录 `ARCHITECTURE.md`，实际在 `docs/architecture/` | `ls ARCHITECTURE.md` |
| `docs/sessions/README.md` | 索引写 73 份，实际 98 份 | `ls docs/sessions/handoff*.md \| wc -l` |
| `OPEN-DEFECTS.md` | `:33` P1-6 标「⛔ 需先接 nt_cost 预算」，`:65` 已标 ✅ 已修 ⇒ 汇总表未随明细更新 | 同行对读 |

### 2.3 Tier 3 — 已废止 / 已被取代（⛔ 勿据其行动）

- `docs/architecture/EVOLUTION-ROADMAP-CODE-NODES-2026-09-{28,29}.md`
  —— AGENTS §6.3 **明文废止**。
- `docs/sessions/handoff-202609{23,24,25,26,27}-*.md` 及 13 份无日期档
  —— 单次 bulk commit `e06a5c2d` 批量回填，内容被 `DIR-REMEDY` /
  `ARCHITECTURE-MAP-ROADMAP-V2 §11` / `ARCHITECTURE.md §13` 取代。
- `docs/sessions/handoff-20260928-*.md`（7 份）—— 已陈旧，**但仍被 AGENTS §6.1 指定为必读**
  （`handoff-20260928-new-window-opening.md`、`handoff-20260928-consolidated.md`）。
  ⚠️ 尤其 `consolidated.md §2` 有**勘误表**，AGENTS 明写「⛔ 动手前必读其 §2 勘误表」
  —— 照原文做会重造已存在的东西。
- `docs/architecture/{TODO.md, IGNITION-CHECKLIST.md, PHASE2-IMPLEMENTATION-DISPATCHER.md,
  FIVE-ENTITY-TASK-CHECKLIST.md, BATCH-FIX-CHECKLIST-2026-09-28.md,
  DECISIONS-REQUIRED-2026-09-29.md, NEOTRIX-IMPLEMENTATION-ROADMAP.md,
  GAME-ROADMAP-2026-09-24.md, EVOLUTION-EXPERIMENT-DEBT-2026-09-29.md}`
  —— 2026-09-21 → 10-07，每份都有带日期的继任者。

---

## 第三部分 · 任务清单

### 3.1 🔴 P0 — 正在造成实际损失

| ID | 任务 | 证据 | 验证命令 | 归属 |
|---|---|---|---|---|
| **T1** | **提交 10 份未跟踪文档**（其中 **8 份已被已跟踪文档引用 ⇒ 现在丢就是断链**） | `git status --porcelain docs/sessions docs/` 的 10 个 `??`。实测引用数：`ABSORPTION-COMMIT-GATE-2026-10-09.md` **7 处**、`ABSORPTION-TRENDSHIFT-2026-10-09.md` 2、`LESSONS-2026-10-09-refusing-delivery.md` 2、`ROADMAP-ABSORPTION-NEXT-2026-10-09.md` 2、`TRENDSHIFT-ABSORPTION-PLAN-2026-10-08.md` 1、`handoff-{commit-gate,quantum-sharing,search-miss}-2026-10-09.md` 各 1；`handoff-{absorption-final,trendshift-absorb}-2026-10-09.md` 引用 0 | `for f in $(git status --porcelain docs/sessions docs/ \| awk '/^\?\?/{print $2}'); do echo "$f $(rg -l --fixed-strings "$(basename $f)" --glob '*.md' . \| wc -l)"; done` | ⛔ 他窗产物，**须各属主提交**。本窗口⛔不代提（LESSONS L9：`--only` 挡不住被扫进别人的 commit） |
| **T2** | ~~**回收 26.4G worktree**~~ ✅ **已完成**（2026-10-09） | 本窗口自建的两个取证 worktree `.worktrees/verify-0910`（24G）+ `verify-0910c`（2.4G）已 `git worktree remove --force` + `prune` 回收。复核：worktree 数 **5 → 4**，合计 27158M → **2053M** | `git worktree list` / `sh plugins/scripts/ops/nt_worktree_gate.sh check` | 本窗口 ✅ |

> T1/T2 是**唯一两件「不做就持续损失」的事**。其余都可以排序延后。

### 3.2 🟠 P1 — 红门收口（都在同一族命令上，可批量）

| ID | 任务 | 验证命令 | 备注 |
|---|---|---|---|
| **T3** | 修 R2 那 2 条 NEW | `bash plugins/scripts/check-unwrap.sh --strict` ⇒ rc=0 | ⛔ 他人文件。`quantization_engine.rs:454` 建议 `if let Some(s)` |
| **T4** | 棘轮下降 layer 基线 13 → 12 | `bash plugins/scripts/check-layer-deps.sh --update-baseline` 后 `--strict` 仍 `PASS: 0 new` | 纯棘轮，安全 |
| **T5** | **提交或删除 3 个从未提交的门** | `git log --oneline -- plugins/scripts/ops/nt_absorption_ranked.py plugins/scripts/ops/nt_affected_gates.py plugins/scripts/ops/nt_trusted_gate.sh` 全空 | 无版本 = 无法 diff = **门本身不可审计** |
| **T6** | `check-gate-satisfiable.sh` 给每个探测加 `timeout` | 跑它一次能结束即算通过 | 见 §1.1 R4。它是唯一元门却**无法自证** |
| **T7** | R1 `check-naming`：3 个新增无前缀文件 | `bash plugins/scripts/check-naming.sh` ⇒ 1615 ≤ baseline | 合法出路二选一：① 改名 ② 若有意为之**先改规约再改基线**（⛔ 不要直接抬基线，那是新增债） |
| **T8** | `check-truth-surface` 须在干净检出上量 | 干净检出里跑 ⇒ 4 条 UNCOMMITTED_DEP 应消失 | 共享树口径下它**必然红**，不可解读 |

### 3.3 🟡 P2 — 文档矛盾订正（不花钱，但它们是**下一个 agent 的坑**）

| ID | 任务 | 位置 |
|---|---|---|
| **T9** | 订正 `check-naming` 的四个互不一致值 → 统一为实测 1615 | `DEBT-LEDGER:16,365,367,432,471,525,555,626` + AGENTS §4.2（1646）+ `TODO-2026-10-08:79`（1612） |
| **T10** | 订正 `FINAL-ROADMAP:172` 的 A6「未动」 | 与 `ad3309ea` 冲突；它是**被指定的排期真源**，错比旧更危险 |
| **T11** | 订正 `LAYER-DEBT-TIERS:11,94` 的 14 → 13 | 与 AGENTS §4.2 矛盾 |
| **T12** | 订正 `OPEN-DEFECTS:33`（P1-6 已修） | `:65` 已标 ✅ |
| **T13** | `docs/sessions/README.md` 索引 73 → 98 并补全清单 | `ls docs/sessions/handoff*.md \| wc -l` |
| **T14** | `DEBT-LEDGER:418`（LICENSE-EXCEPTIONS 缺）与 `:780`（非问题）自相矛盾 | 二者择一 |
| **T15** | `FEATURE-MAP-TASKS` batch-E 的 `ARCHITECTURE.md` 路径修正 | 实际在 `docs/architecture/` |
| **T16** | **Tier 3 清单落进 `ARCHITECTURE.md §13` 或新建「已废止索引」** | ⛔ 目前只有 AGENTS §6.3 口头废止，下一个 agent 仍可能读到那 30+ 份并行动 |

### 3.4 🟢 P3 — 能力债（需人读码，不要与别的改动混在同一 commit）

| ID | 任务 | 证据 |
|---|---|---|
| **T17** | D2 Wave-3 剩 10 项逐项裁决：`spec 7`（interval 规格）+ `review 1`（`whale_interval_secs`）+ `delete 2`（`tor_crawler_interval_secs:76`、`tor_crawler_search_queries:77`） | `python3 plugins/scripts/ops/nt_d2_adjudicate.py --list`。⛔ **2 条 delete 必须逐条读码后再动** —— 该工具自证误判过 3 次（§5.3） |
| **T18** | ~~`nt_governance::human_oversight` 的 `wiring_evidence` 指向已删函数~~ ✅ **已完成 2026-10-09** | `constellation` c2→c1；虚假 `wiring_evidence` 移除、改记 `wiring_note`；依据 `nt_governance/mod.rs:7-18`。复核：`nt-registry-determinism.sh` PASS（326 节点/43 边零丢失） |
| **T19** | 4 个死 feature 取证：`anydoc` / `anyhow` / `mail` / `research` | `nt_feature_matrix.py --list` 判「零门控」。⚠️ `anyhow`/`anydoc` 很可能是**依赖转发旗标**，不是债 —— 别照删 |
| **T20** | 278 处 TODO/FIXME（85 文件）分诊并**定 owner** | `rg -c 'TODO\|FIXME' --stats -g '*.rs'`。⚠️ 无 owner 的 TODO 等于没有 TODO |

### 3.5 ⛔ O1–O10 — **只有 owner 能做**（agent 不可自裁）

| ID | 事项 | 证据 | 解锁条件 |
|---|---|---|---|
| **O1** | `LICENSE-EXCEPTIONS.md` 的 `status: void` | `.neotrix/LICENSE-EXCEPTIONS.md:98`（`:100` 明写「决定由所有者作出」） | 所有者签署 |
| **O2** | D5：5 个 trade 能力只有**外部权威 schema** 才能实现 | `DEBT-LEDGER:789-812`「不可由 agent 解」 | 业务侧给 schema |
| **O3** | P1-3 `capability_invoke` 执行端口 A/B/C | `OPEN-DEFECTS:29` | ✅ **2026-10-09 已裁决：追认 B**（见 `ADR-capability-port-B-ratification-2026-10-09.md`；async 端口+单存储脊柱+3 真实注册方+serve 端到端已通；A 重 C 逆方向均否决） |
| **O4** | 19 条种子知识是否恢复 | `TODO.md:86-88` | 产品判断 |
| **O5** | `neotrix-types` frozen fork（185.8 KB）方向 | `TODO.md:104` | 方向裁决 |
| **O6** | `Aegis` 22 个 skill 是否吸收（会造成 skill 目录冲突） | `FINAL-ROADMAP:246-250` §6 #9 | 裁决 |
| **O7** | `qybaihe/mu` 署名链 / `Aegis` 与 Jesse Vincent 关系 | 同上 §6 #7/#8 | 澄清后再进正典 |
| **O8** | FEATURE-MAP §4 六项（212 未编 `.rs` 处置、`hybrid_retrieval/` 6 文件修或删、`nt_meta/eval_engine/` 接线或孤儿、vitepress 站点是否恢复、batch-E 落地、N-6b/N-7 排期） | `FEATURE-MAP-TASKS:254-263` | 逐项裁决 |
| **O9** | T0-4 / T2 三套层词汇 + `EmotionLabel` 归属（4 个同名 `EmotionEngine`） | `ROADMAP-REDUNDANCY:229,251-253` | 裁决 |
| **O10** | 移动端 PWA / LAN 前端（N5-3） | `TODO.md:1126` | 跨仓授权 |

### 3.6 🔵 能力诚实边界（**不是缺陷，是必须如实声明的限制**）

| ID | 限制 | 出处 |
|---|---|---|
| **H1** | `/v1/embeddings` 是**词法级**（char n-gram hash），非语义模型；模型名已诚实标为 `nt-hash-kernel-384` | `neotrix-types/src/core/nt_core_embedder.rs` 文件头 |
| **H2** | SSE 粒度取决于引擎：`echo`/`cli` 走 trait 默认（一次性吐全文）⇒ **格式正确但无真增量**；真增量需 `HttpEngine` | `nt_engine.rs:67-77` |
| **H3** | 企业微信 `WecomInbox` **不持久化**，进程重启丢未处理推送 | `nt_channel_wecom/mod.rs` |
| **H4** | wecom 智能机器人 WebSocket 长连接（JSON、无加密、仅 bot、**无官方 Rust SDK**）**未覆盖** | 同文件头 |
| **H5** | 生产 `unimplemented!()` 实测 **0**。⛔ 但 `rg -v '#\[cfg\(test\)\]'` 这类**行过滤不可信**（认不出字符串里的标记）⇒ 须用 `check-unwrap` 的 `test_ranges()` | 8 处命中里 6 处是字符串/文档注释 |
| **H6** | 仓内**无门运行记录** ⇒「某门 N 天没跑」不可测（见 §1.4） | |

---

## 3.7 🧭 **统一待办总账**（2026-10-09 20:0x 重建）

> 口径：全部 `docs/sessions/handoff*.md`（**100 份**）+ `docs/architecture/*TODO*` +
> `docs/sessions/OPEN-DEFECTS.md` + 本窗口自己的发现，去重后 **27 项仍开放**
> （18 技术可做 / 9 需 owner 裁决）。
> ⛔ 另有 **44 份 handoff 已废止**，清单在 `DEPRECATED-DOC-INDEX-2026-10-09.md` §C，**勿据其行动**。

### ✅ 本窗口已完成（原表 T1–T18 全部结清）

| 原 ID | 结论 |
|---|---|
| T1 | 10 份未跟踪文档已提交（含 3 个从未提交的门） |
| T2 | 26.4G worktree 已回收 |
| T3 | unwrap 2 条 NEW 已修 ⇒ 现 **513 = 基线，0 NEW** |
| T4 | layer 基线 **13 → 12** |
| T5 | 3 个从未提交的门已入库 |
| T6 | `check-gate-satisfiable` **rc=124 已修** ⇒ 现 3m22s 跑完 rc=0 |
| T7 | naming 两处改名（`nt_source_score` / `nt_commit_gate`）⇒ 净 1612 = 基线 |
| T8 | truth-surface 已在干净检出量 |
| T9–T13 | 文档数值统一为 **1612**；`FINAL-ROADMAP` A6、`LAYER-DEBT-TIERS`、`OPEN-DEFECTS` 均已订正；`docs/sessions/README.md` 索引已更新 |
| T14 | ✅ `LICENSE-EXCEPTIONS` 矛盾：**归入下方 O1**（需 owner 签署，非技术项） |
| T15–T16 | `FEATURE-MAP` 路径已修；废止索引已建立并挂进 `AGENTS.md` |
| T17 | D2 Wave-3 逐项裁决完毕（**且纠正了原表的错误前提**，见下） |
| T18 | `human_oversight` C2→C1、去虚假 `wiring_evidence` |

### ✅ 本窗口**新**完成（不在原 T1–T20 内）

| ID | 任务 | 提交 |
|---|---|---|
| **T21** | `ci.yml` 删除 2 个引用**已退役脚本**的 CI 步骤（脚本曾被有意删除，CI 却没跟着删 ⇒ **CI 每次运行都崩在这一步**）+ 提交 `check-table-oracle.sh` | `856f5caf` |
| **T22** | 6 处 U+FFFD 字节损坏（7 → 1，剩 1 处属他窗在写文件） | `6949198c` |
| **T23** | ⭐ **Chrome CDP 端口动态分配** —— 修「A 门测了 B 门的界面」这个**元问题** | `b70d1da8` |
| **T24** | 6 个继承 WIP 文件（**3874 行**）连同其 4 个 `mod.rs` 声明一并入库 | `69411618` |

### 🔴 仍开放 · 技术可做（按「信噪比」排序）

| ID | 任务 | 证据 / 归属 |
|---|---|---|
| **U1** | ⭐ **给 `nt_game::evolution::tick()` 接真策略** —— 现状 `idx=(ep_seed+steps)%actions.len()` 是**对种子取模**的占位策略，注释却自称 "simulating a policy network" | `evolution.rs:188`。⛔ **但该缺陷已被 `evolution.rs:272-284` 详细记录**（含原因与后果）。仓内已有 `play/self_play_loop.rs::SelfPlayLoop`，其 `run_iteration(&dyn Fn(u64)->Box<dyn NtGameEnv>, usize)` 与 `tick()` 的 `create_game()` **同抽象**，接线可行。⛔ **本窗口不擅自改**：会让 constellation 进阶**真的开始触发**，属行为变更，需 owner 拍板 |
| **U2** | 修 8 处 `ALLOW` 注释指向错误行号 `l1_facade.rs:125-128`（真实理由在 `:138`） | `handoff-build-cache-opt-2026-10-09.md:191-204`。**行号锚点必腐化**，指向错行会误导接手者 |
| **U3** | `nt_ipc_keys.py`（64KB）孤儿脚本：rc=2 ABORT 且硬编码到**另一个仓库** `~/Downloads/Neo/neobot` | `NEOBOT-GAP-TODO:76,190`。不在 task-index、不在 CI ⇒ 删或改指向，二选一 |
| **U4** | 修 `neobot-check-emergence` 剩 1 项：`nt_agent_home` claimed=c2 但 supported=c1 | 本窗口刚修过同族（`human_oversight`），路径已知 |
| **U5** | `neobot-ui-smoke.mjs` 10 项红 | `NEOBOT-GAP-TODO:175`。⚠️ 该文件属 `neobot-ui`，**他窗正在重写** ⇒ 需协调 |
| **U6** | 4 个疑似死 feature 取证：`anydoc`/`anyhow`/`mail`/`research` | `nt_feature_matrix.py --list` 判「零门控」。⚠️ `anyhow`/`anydoc` 很可能是**依赖转发旗标**而非债 ⇒ 先取证再动 |
| **U7** | 建「模块可达性门」：逐项零引用扫描**答不出**「这个子系统从生产入口可达吗」 | `handoff-2026-10-05-authorization-audit:530-545`。已知孤岛：`nt_shield_ztnet`（26 文件/5077 行/19 测试/**0 外部消费者**）|
| **U8** | 删 1466 行死 patch（`git apply --reverse --check` 已失败 ⇒ 恢复价值为 0，其中 1 个 **0 字节**） | `.neotrix/patches/`。⛔ 需明确 go-ahead |
| **U9** | 278 处 TODO/FIXME 分诊并**定 owner** | ⚠️ **无 owner 的 TODO 等于没有 TODO** |
| **U10** | `InteractiveAgentCli` 真调用 0 ⇒ 接线或删（**破坏性变更**） | `handoff-freebuff-cli-plugin-2026-10-08.md:74,238` |
| **U11** | `UnifiedDefenseLayer::defend` 输出审计段是硬编码 stub，且 `OutputSentinel` 无生产调用方 ⇒ **整条输出侧安全链是惰性的** | `handoff-2026-10-06-security-wiring:152-156`。⚠️ 交接标注**本会话未复核**，动手前须先证实 |
| **U12** | 5 个 trade 能力调用现状（原标题已过期，改现状表述）⇒「接线还是删除」待 trade owner 裁决 | ✅ **2026-10-09 部分解决**：3/5 已接线（`tree_dispatch.rs:149-153` 真执行+金丝雀；serve `capability-call` 端到端通）；剩余 `production_logistics`/`finance_compliance`/`product_spec` 未在注册表；另删 `genoffice` 旧工厂双函数（`create/register_genoffice_capability` 零调用，执行走脊柱端口）。**2026-10-14 复核补充**：register 系两函数全仓零构造调用（仅 `pub use` 转出，`l1_facade.rs:22-41`）；canary 监视 5/5（`consciousness_runtime.rs:121-130` 金丝雀登记含三者 ID）；编排层类型级引用（`orchestrator.rs:24-27`，用量在 `#[cfg(test)]` 内）；`product_spec` 无结构体／构造点，仅 canary 字符串与依赖图注。 |

### ⭐ 6b 🔴 **未解**：`requires` 语义该由谁拥有（生成物 vs overlay）

本轮实测出一条**架构级事实**，它推翻了一个我先前以为已修好的状态：

| 事实 | 证据 |
|---|---|
| `.neotrix/capability_registry.json` 是**生成物** | `nt-core-capability-tree/src/cli.rs:445-450` `fs::write(&self.registry, …)`；`neobot-check-emergence.mjs` 每次调用 `neotrix-capability` 即重生成 |
| `66db875ab`「requires 语义收敛 326 → **67**」**并不持久** | 跑一次门重生成后，`requires` 回到 **326** 个节点 |
| ⇒ 那个提交与我此前的 `human_oversight` C2→C1，**是同一种无效功** | 都只改了生成物，下一次生成即被覆盖 |

**本轮做对的部分**：5 处虚标改记 **overlay**（`.neotrix/capability_overrides.json`），
并**跑完重生成后再验证仍为 `c1unittest`** ⇒ 这次修正真的站住了。

**仍未解**：`requires` 的语义收敛（326 → 67）应该落在哪一层？
- 若语义属**生成器**：应改 `nt-core-capability-tree` 的 Rust 侧，重新生成即持久；
- 若属**人工裁决**：应写进 overlay（与本轮 5 处同法）。

⛔ **不要**再改 base JSON 去「修」它 —— 已实测证明会被覆盖。
⇒ 记为 U13，需先定性再动手。

### ⭐ 6c 本轮踩了三次的同一个坑（方法论固化）

改结构化生成物时，因为「读工作树 + `json.dumps` 写回」而制造巨大假 diff，**连续三次**：

| 次数 | 现象 | 根因 |
|---|---|---|
| 1 | diff **10627** 行（只想改 4 节点） | 读到工作树里**陈旧副本**，`requires` 326 ⇒ 撤销了 `66db875ab` 的收敛 |
| 2 | diff **19530** 行（overlay） | 顶层键序被重排 + **多加了尾换行**（原件没有） |
| 3 | diff 又是 **10143** 行（base） | 注册表被重生成，内容回到生成器口径 |

⇒ 固化两条：
1. **改 JSON 前先做逐字节往返校验**（读 HEAD → 原样序列化 → 与 HEAD 比对），
   确认自己的序列化器与原件同构；
2. **diff 规模与预期严重不符时（改 N 个却上万行），先查清多出来的是什么**，
   必要时直接 `git checkout HEAD -- <file>` 重来。

### ⛔ 仍开放 · **需 owner 裁决**（agent 不可自裁）

O1 `LICENSE-EXCEPTIONS` status:void 签署 · O2 5 个 trade 能力的外部权威 schema ·
~~O3 `capability_invoke` 端口 A/B/C~~（✅ 2026-10-09 追认 B，已关） · O4 19 条种子知识是否恢复 · O5 `neotrix-types`
frozen fork 方向 · O6 Aegis 22 skill 是否吸收 · O7 qybaihe/mu 署名链 ·
O8 FEATURE-MAP §4 六项 · O9 三套层词汇 + `EmotionLabel` 归属 · O10 移动端 PWA ·
**＋新增 O11**：`nt_game` 真策略选型（见 U1）· **＋O12** `.project-map/` 354M 的
git-attr/LFS 策略 · **＋O13** SKILL-SPEC 是否强制 `plugins/scripts/`（ARIS 是纯 markdown）。

### ⛔ **不属本仓 / 不得代劳**（实测确认）

| 事实 | 结论 |
|---|---|
| R1 的 8 个命名违规 + R3 的 7 个 truth-surface  offender | **全部**是另一窗口 `trade_kb` 在制品（`store.rs` mtime 与我动手时刻**同秒**）⇒ 按并发公约**不碰** |
| `App.tsx:163` 的 U+FFFD | 同上，属正在重写的 `neobot-ui` |
| `nt-audit.yml:26` 的 ci-refs offender | 引用方是**他窗未提交改动**，随那窗落库后自解 |

## 第四部分 · 执行顺序（含依赖）

```
第 0 步（零风险、立刻做、且是收工义务）
  T2 回收 worktree（26.4G）                        ✅ 已完成 2026-10-09

第 1 步（止损失）
  T1 催各属主提交 10 份未跟踪文档   ← 依赖：需联系他窗，⛔ 不能自己 --only 提交别人的文档

第 2 步（同族命令，批量）
  T4 → T3 → T5 → T6 → T7         ← 各自独立，可并行

第 3 步（不花钱，但它们是下一个 agent 的坑）
  T9 → T10 → T11 → T12 → T13 → T14 → T15 → T16

第 4 步（需人读码，⛔ 单独会话、单独 commit）
  T17 → T18 → T19 → T20

第 5 步（交给 owner，不要 agent 猜）
  O1–O10 整理成一页
```

⛔ **不要**把第 3 步与第 4 步混在一个 commit —— 前者改文档、后者改代码，
混在一起会让「这批改动到底动了什么」不可审。

---

## 第五部分 · 方法论产出（比结论更值钱）

### 5.1 共享工作树的三次「绿 ≠ 有效」

| # | 现象 | 真相 | 处置 |
|---|---|---|---|
| A | 共享树 `cargo check -p neotrix --lib` 绿 | **HEAD 编译不过**（E0061）。绿是因为**别人有未提交的修复** | 已提交 `84792546`（归属已声明） |
| B | `check-feature-gates.sh` 全绿 | 该门此前**只扫 `neotrix-core`、只编 `-p neotrix`** ⇒ neobot 的 `gateway-http`/`wecom-channel` **从未被这个门编过** | 已扩到 2 crate（按 `root:pkg` 配对） |
| C | `check-unwrap` 报我 3 处「生产违规」 | 门只认 `#[cfg(test)] mod`，**不认裸 fn** ⇒ `#[cfg(test)] pub(crate) fn` 被误报 | 已补 C 形态（518→515） |

⇒ **元教训**：一条保证要同时满足「能被触发 + 被消费为门 + 抑制器不遮视野」。本轮三条全踩第 3 条。

### 5.2 门抓到了**我自己**引入的回归

`check-truth-surface` 报 `UNDECLARED l6_meta/nt_cost_tracker.rs` ——
那是我用 `#[path]` 从 L0 指回 L6 留下的**孤儿文件**：文件还在，但 `l6_meta/mod.rs`
里已没有对应 `pub mod`。**已修**：文件真搬到 `l0_substrate/`，UNDECLARED 归零。
⇒ 上一批我只跑了 feature 门 + 测试，**没跑 truth-surface**，自己的幻影文件就漏网了。
**门不是负担，是自己看不见的那部分。**

### 5.3 裁决器自己错了三次

`nt_d2_adjudicate.py`：① 缺读点扫描（把注释明写「✅ 已接线」的字段判 delete）
② 写读不分（把 `impl Default` 的 `field: value` 当读点 ⇒ 39 个全 wire）
③ 判据只看魔标词（把注释写着「每间隔运行一次 WHALE phase detection →…」的字段判 delete）。
⇒ **凡要据此删代码的判据，必须有一条独立的「肯定读点」证据**；
零命中只能是「待查」，永远不是「可删」。

### 5.4 测试 flake 的真因不是并发

`send` 相关三条**偶发**红（6 次里 5 次）。真因：假 HTTP 服务器 `read()` 一次就关连接，
socket 里还剩未读请求体 ⇒ `close()` 发 **RST** ⇒ 客户端写 body 时被打断。
修法：读完整请求（含 `Content-Length`）+ 按**请求路径**应答（顺带变成端点断言）。
⓰ 修后连续 8 次全绿。

### 5.5 ⛔ 不要把「记忆里的官方样例」写进 fixture

我曾写下一个「看起来像官方 EncodingAESKey」的 40 字符串，它 base64 解码后只有 30 字节
⇒ 5 条测试红。**那串是我编的。** ⇒ 自己生成可验证的 fixture，并**如实标注它是自己生成的**。

### 5.6 ⛔ 纯 grep 的命中不构成证据

`rg 'system_proxy_enabled|…' neotrix-core/src crates` 的 **rc=1（零命中）** 只支持
「这些符号不存在」；而 `rg 'no_stall|cadence_ok'` 的命中只支持「某符号存在」，
**不能**支持「它已被接线」。本轮两次都是**零命中 + 读那一行**双证才下的结论。

---

> 本文只以**实测**为准。若与其它文档冲突，以本文 + 重跑命令为准，
> 并顺手修掉冲突来源（本轮已修 §3.3 列的同类）。