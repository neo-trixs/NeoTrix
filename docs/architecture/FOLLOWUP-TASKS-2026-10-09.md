# 后续任务 TODO — 2026-10-09（唯一权威，实测口径）

> **本文取代**：`docs/architecture/TODO-2026-10-08.md` §文档/decision 等待、
> `sessions/handoff-2026-10-08.md` 的待办段、以及本文先前版本。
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

## 第一部分 · 门状态（实测）

### 1.1 🔴 红门（rc≠0）

| ID | 门 | rc | 实测值 | 判定 |
|---|---|---|---|---|
| **R1** | `check-naming.sh` | **1** | **1615** 无前缀文件 vs baseline **1612** ⇒ 新增 3 | 🔴 真红。新增 3 个都在 `l4_emotion/nt_memory/{add_only_writes,consolidation,typed_memory,dmn_consolidation}/` |
| **R2** | `check-unwrap.sh --strict` | **1** | 515 生产站点 / 513 基线 / **0 stale** / **2 NEW** | 🔴 真红，但 2 条 NEW **都不是本窗口的** |
| **R3** | `check-truth-surface.sh --strict` | **1** | 28 基线 / 0 stale / **UNDECLARED 0** / **4 UNCOMMITTED_DEP** | ⚠️ 4 条全是**他人未跟踪 WIP** ⇒ 共享树口径下不可解读 |
| **R4** | `check-gate-satisfiable.sh` | **124（超时）** | **零输出** | ⛔ **给不出任何信号** |

**R2 的 2 条 NEW（均他人文件，⛔ 不要顺手改）**：
- `neotrix-core/src/bin/nt_crystal_serve.rs:800` — `spine.lock().expect("脊柱锁")`
- `neotrix-core/src/l1_action/nt_io/nt_io_inference/quantization_engine.rs:454`
  — `selected.as_ref().expect(...)`，被 `selected.is_none() ||` 短路保护，属**防御性**；
  建议改 `if let Some(s)` 消掉 expect（不改语义）。

**R4 为什么无信号**（本轮读码得出）：
- 它是**元门**（证明其它门非空壳），却被自己的探测卡死：
  `check-test-baseline` 单项约 174s，而探测用 `eval` **无超时** ⇒ 任一门挂住即整个挂住。
- 它**故意把自己排除在登记表外**（防递归）⇒ **无法自证**。
- ⚠️ 它是本清单**唯一会写仓库**的门：`sed -i` 注入 `security-scan.yml`、
  append `arch-rules.tsv`、写 `ZZZ-probe.md`、Python 注入 `nt_review_runner.rs`。
  **本轮未运行它**（按 R-SCAN-4：先读码确认副作用，再决定跑不跑）。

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

`sessions/` 现有 **98 份** `handoff*.md`，但 `sessions/README.md:26` 的索引写「全量清单（**73 份**）」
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
| `sessions/OPEN-DEFECTS.md` | 遗留缺陷总账 | 每条的代码位置已核实存在/已消失 |
| `sessions/HANDOFF-TEMPLATE.md` | 交接模板（§8 收工自查必填） | AGENTS.md §1 引用为活模板 |

> 判据：这些文档**每条都带 `file:line` + 可重跑命令 + commit 哈希**，本轮**证伪不了一条**。

### 2.2 Tier 2 — 被指定为权威但**内容有矛盾**（比纯过期更危险）

| 文档 | 矛盾 | 证据 |
|---|---|---|
| `FINAL-ROADMAP-2026-09-29.md` | **被 AGENTS §6 指定为「唯一排期真源」**，却自相矛盾：`:172` 说 A6「未动（需另开裁决）」，而 `ad3309ea`（2026-10-06）标题就是「执行批次 A 的 A3 + A6」 | `git log --format=%s ad3309ea` |
| `TODO.md`（根） | 头部 `:3-15` 自声明顶部区作废、最后同步 2026-09-30；但仍有约 19 处 `裁决/阻塞` 标记。**活的部分只有 `:1065+` 的 neobot N1–N7** | 直接读 |
| `DEBT-LEDGER-2026-10-07.md` | `check-naming` 在 `:16/:365/:367/:525` 写 1615、`:555/:626` 写 1612、`:432/:471` 写 1616；AGENTS.md 写 1646 ⇒ **四个互不一致的值**。另 `:418` 说 LICENSE-EXCEPTIONS 缺，被自己的 `:780` 否定 | 见 §1.1 R1 实测 1615 |
| `LAYER-DEBT-TIERS-2026-10-03.md` | `:11`/`:94` 写 **14 known**，实测基线 13 条 | `check-layer-deps --strict` |
| `FEATURE-MAP-TASKS-2026-09-29.md` | batch-E 引用根目录 `ARCHITECTURE.md`，实际在 `docs/architecture/` | `ls ARCHITECTURE.md` |
| `sessions/README.md` | 索引写 73 份，实际 98 份 | `ls sessions/handoff*.md \| wc -l` |
| `OPEN-DEFECTS.md` | `:33` P1-6 标「⛔ 需先接 nt_cost 预算」，`:65` 已标 ✅ 已修 ⇒ 汇总表未随明细更新 | 同行对读 |

### 2.3 Tier 3 — 已废止 / 已被取代（⛔ 勿据其行动）

- `docs/architecture/EVOLUTION-ROADMAP-CODE-NODES-2026-09-{28,29}.md`
  —— AGENTS §6.3 **明文废止**。
- `sessions/handoff-202609{23,24,25,26,27}-*.md` 及 13 份无日期档
  —— 单次 bulk commit `e06a5c2d` 批量回填，内容被 `DIR-REMEDY` /
  `ARCHITECTURE-MAP-ROADMAP-V2 §11` / `ARCHITECTURE.md §13` 取代。
- `sessions/handoff-20260928-*.md`（7 份）—— 已陈旧，**但仍被 AGENTS §6.1 指定为必读**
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
| **T1** | **提交 10 份未跟踪文档**（其中 **8 份已被已跟踪文档引用 ⇒ 现在丢就是断链**） | `git status --porcelain sessions/ docs/` 的 10 个 `??`。实测引用数：`ABSORPTION-COMMIT-GATE-2026-10-09.md` **7 处**、`ABSORPTION-TRENDSHIFT-2026-10-09.md` 2、`LESSONS-2026-10-09-refusing-delivery.md` 2、`ROADMAP-ABSORPTION-NEXT-2026-10-09.md` 2、`TRENDSHIFT-ABSORPTION-PLAN-2026-10-08.md` 1、`handoff-{commit-gate,quantum-sharing,search-miss}-2026-10-09.md` 各 1；`handoff-{absorption-final,trendshift-absorb}-2026-10-09.md` 引用 0 | `for f in $(git status --porcelain sessions/ docs/ \| awk '/^\?\?/{print $2}'); do echo "$f $(rg -l --fixed-strings "$(basename $f)" --glob '*.md' . \| wc -l)"; done` | ⛔ 他窗产物，**须各属主提交**。本窗口⛔不代提（LESSONS L9：`--only` 挡不住被扫进别人的 commit） |
| **T2** | ~~**回收 26.4G worktree**~~ ✅ **已完成**（2026-10-09） | 本窗口自建的两个取证 worktree `.worktrees/verify-0910`（24G）+ `verify-0910c`（2.4G）已 `git worktree remove --force` + `prune` 回收。复核：worktree 数 **5 → 4**，合计 27158M → **2053M** | `git worktree list` / `sh scripts/ops/nt_worktree_gate.sh check` | 本窗口 ✅ |

> T1/T2 是**唯一两件「不做就持续损失」的事**。其余都可以排序延后。

### 3.2 🟠 P1 — 红门收口（都在同一族命令上，可批量）

| ID | 任务 | 验证命令 | 备注 |
|---|---|---|---|
| **T3** | 修 R2 那 2 条 NEW | `bash scripts/check-unwrap.sh --strict` ⇒ rc=0 | ⛔ 他人文件。`quantization_engine.rs:454` 建议 `if let Some(s)` |
| **T4** | 棘轮下降 layer 基线 13 → 12 | `bash scripts/check-layer-deps.sh --update-baseline` 后 `--strict` 仍 `PASS: 0 new` | 纯棘轮，安全 |
| **T5** | **提交或删除 3 个从未提交的门** | `git log --oneline -- scripts/ops/nt_absorption_ranked.py scripts/ops/nt_affected_gates.py scripts/ops/nt_trusted_gate.sh` 全空 | 无版本 = 无法 diff = **门本身不可审计** |
| **T6** | `check-gate-satisfiable.sh` 给每个探测加 `timeout` | 跑它一次能结束即算通过 | 见 §1.1 R4。它是唯一元门却**无法自证** |
| **T7** | R1 `check-naming`：3 个新增无前缀文件 | `bash scripts/check-naming.sh` ⇒ 1615 ≤ baseline | 合法出路二选一：① 改名 ② 若有意为之**先改规约再改基线**（⛔ 不要直接抬基线，那是新增债） |
| **T8** | `check-truth-surface` 须在干净检出上量 | 干净检出里跑 ⇒ 4 条 UNCOMMITTED_DEP 应消失 | 共享树口径下它**必然红**，不可解读 |

### 3.3 🟡 P2 — 文档矛盾订正（不花钱，但它们是**下一个 agent 的坑**）

| ID | 任务 | 位置 |
|---|---|---|
| **T9** | 订正 `check-naming` 的四个互不一致值 → 统一为实测 1615 | `DEBT-LEDGER:16,365,367,432,471,525,555,626` + AGENTS §4.2（1646）+ `TODO-2026-10-08:79`（1612） |
| **T10** | 订正 `FINAL-ROADMAP:172` 的 A6「未动」 | 与 `ad3309ea` 冲突；它是**被指定的排期真源**，错比旧更危险 |
| **T11** | 订正 `LAYER-DEBT-TIERS:11,94` 的 14 → 13 | 与 AGENTS §4.2 矛盾 |
| **T12** | 订正 `OPEN-DEFECTS:33`（P1-6 已修） | `:65` 已标 ✅ |
| **T13** | `sessions/README.md` 索引 73 → 98 并补全清单 | `ls sessions/handoff*.md \| wc -l` |
| **T14** | `DEBT-LEDGER:418`（LICENSE-EXCEPTIONS 缺）与 `:780`（非问题）自相矛盾 | 二者择一 |
| **T15** | `FEATURE-MAP-TASKS` batch-E 的 `ARCHITECTURE.md` 路径修正 | 实际在 `docs/architecture/` |
| **T16** | **Tier 3 清单落进 `ARCHITECTURE.md §13` 或新建「已废止索引」** | ⛔ 目前只有 AGENTS §6.3 口头废止，下一个 agent 仍可能读到那 30+ 份并行动 |

### 3.4 🟢 P3 — 能力债（需人读码，不要与别的改动混在同一 commit）

| ID | 任务 | 证据 |
|---|---|---|
| **T17** | D2 Wave-3 剩 10 项逐项裁决：`spec 7`（interval 规格）+ `review 1`（`whale_interval_secs`）+ `delete 2`（`tor_crawler_interval_secs:76`、`tor_crawler_search_queries:77`） | `python3 scripts/ops/nt_d2_adjudicate.py --list`。⛔ **2 条 delete 必须逐条读码后再动** —— 该工具自证误判过 3 次（§5.3） |
| **T18** | ~~`nt_governance::human_oversight` 的 `wiring_evidence` 指向已删函数~~ ✅ **已完成 2026-10-09** | `constellation` c2→c1；虚假 `wiring_evidence` 移除、改记 `wiring_note`；依据 `nt_governance/mod.rs:7-18`。复核：`nt-registry-determinism.sh` PASS（326 节点/43 边零丢失） |
| **T19** | 4 个死 feature 取证：`anydoc` / `anyhow` / `mail` / `research` | `nt_feature_matrix.py --list` 判「零门控」。⚠️ `anyhow`/`anydoc` 很可能是**依赖转发旗标**，不是债 —— 别照删 |
| **T20** | 278 处 TODO/FIXME（85 文件）分诊并**定 owner** | `rg -c 'TODO\|FIXME' --stats -g '*.rs'`。⚠️ 无 owner 的 TODO 等于没有 TODO |

### 3.5 ⛔ O1–O10 — **只有 owner 能做**（agent 不可自裁）

| ID | 事项 | 证据 | 解锁条件 |
|---|---|---|---|
| **O1** | `LICENSE-EXCEPTIONS.md` 的 `status: void` | `.neotrix/LICENSE-EXCEPTIONS.md:98`（`:100` 明写「决定由所有者作出」） | 所有者签署 |
| **O2** | D5：5 个 trade 能力只有**外部权威 schema** 才能实现 | `DEBT-LEDGER:789-812`「不可由 agent 解」 | 业务侧给 schema |
| **O3** | P1-3 `capability_invoke` 执行端口 A/B/C | `OPEN-DEFECTS:29` | 裁决（涉及 crate 依赖方向） |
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