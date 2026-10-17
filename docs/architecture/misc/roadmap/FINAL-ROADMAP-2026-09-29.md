# NeoTrix 最终进化路线清单 — 45 仓吸收定稿（2026-09-29）

> **本文件是四轮吸收的最终定稿**：09-27（109+385 仓）· 09-28（8 源）·
> 09-29 第一批（30 源）· **09-29 第二批（本文件新增 15 仓）**。
> 排期与状态以本文件为准。
>
> **核心结论未变，且本轮再次证实**：
> **「自进化机制不是护城河，能证明自进化是否有效才是」** ——
> 已从 11 仓扩到 **45 仓**验证。**例外只有 4 个**（见 §2），
> 且其中最有价值的那个（`qybaihe/mu`）**公开了自己失败的数字**。

---

## 1. 本轮 15 仓的取证结论

### 1.1 ⛔ 先证伪 5 个提交前提

| 提交的前提 | 实测真相 |
|---|---|
| `excel-codex-bridge` 桥接「Excel ↔ Codex」，有公式/单元格/图表 schema | **假。** 全仓 `formula\|worksheet\|cell\|chart\|openpyxl` 只有 **5 处命中，全在 `excel_signin.py`**，且只用来生成空白 `.xlsx` 触发加载项面板。**零公式、零单元格、零图表表示法。** 它桥的是「Codex CLI ↔ ChatGPT-for-Excel 加载项的私有后端」 |
| `BongoCat` 做「输入注入」 | **假。只捕获，不注入。** `SECURITY.md` 明文否认注入。唯一 `SendInput` 在一个 `EXCLUDE_FROM_ALL` 的测试工具里 |
| `typesafe-computer-use` 的「类型安全」= 工具 schema 类型系统 | **假。** `typesafe` 是**供应商名**，「type」指分类任务的有标签选项。**无类型检查器、无 schema 类型层。** ⛔ 吸收时**不要连名字一起吸收**，否则读者会误以为工具 schema 被类型检查过 |
| `Aegis` 是安全/防御/agent 防护 | **都不是。** 是 prompt/workflow 方法包 + 测评基础设施。**零 CVE、零输入净化、零沙箱、零权限模型** |
| `aether-search` 有自建索引/排序 | **无自建索引。** RRF 有，但是 `fusion.py` **全文 22 行逐字移植**自 gigaxity（标准 k=60，无任何改造）—— **这是引文不是机制** |

### 1.2 🔴 溯源红旗（⛔ 需澄清后才能进正典）

| 仓 | 问题 |
|---|---|
| `qybaihe/mu` | GitHub `fork: False`、`parent: null`、全部提交作者 `qybaihe`，但 `LICENSE` 首行 `Copyright (c) 2025 Mario Zechner`。README 自称建于 `earendil-works/pi`(110k★) 与 `AionUi`(33k★) 之上并已署名。内部 `10-rename-to-mu.md` 记载 2026-09-21 从 kyrn 改名 ⇒ **代码最多 6 天历史**。未能定位原始仓（`badlogic/mu` → 404）。README 用复数 "authors" 与单一提交作者不符 |
| `GanyuanRan/Aegis` | `LICENSE` 双署名（`Jesse Vincent` / `Ganyuan Ran`），但 README/CONTRIBUTING/NOTICE **零处**提及与 Jesse Vincent 的关系 |

**⇒ 两者都可吸收设计**（MIT 无来源限制），但**不应进正典索引**直到署名链澄清。

### 1.3 ⛔ 零吸收（1 仓）

**`aimeoa/hanshuang-codex`** —— 仓库整体标 MIT，但 `codex-skills/` 下有
`crack-keygen` / `full-crack` / `edr-bypass-re` / `dma-attack` / `anti-cheat` / `game-cheat`。
**MIT 声明覆盖不了分发破解/EDR 绕过教学内容的权利**，也不改变其违法或违反各 agent 服务 ToS 的事实。
**这台机器不能吸收这个仓的任何东西。**

**唯一可记的教训**（而且它是关于**我们**的）：
> `codex-skills/full-pentest/SKILL.md` 开头必须专门写一段「唯一禁止项」保护作者自己的 API 端点
> ⇒ **注入后行为失控，护栏必须建在「注入体之外」**。
> 这与 `gpt-cox`（shell 注入到 agent 配置）说的不是一回事，但结论一致：
> **把控制权交给提示词/注入，等于放弃控制。**

**识别「内容仓」的方法**：`.md` 占比 > 50%（该仓 76%，3,615/4,749）且 commit 数极低（27）。

---

## 2. 🔴 本轮最重要的交叉发现：我们的 `nt_judge` 抄的是 mu 自测**最差**的那个决策点

`qybaihe/mu` 的 `kyrn/08-jev-retrospective.md` 是四轮吸收里**唯一一份公开自己失败数据**的回测报告：

> 「Jev 已有局部正向作用，但当前记录不足以证明整体价值很大或净收益为正。」

**它对 admission（chunk 准入）决策点的实测**：

| 指标 | 数值 |
|---|---|
| 批数 / 块数 | 194 批 / **2,412 块** |
| 分类结果 | 2,385 result · 6 error · 21 unknown |
| **`drop=true`** | **0 —— 一个块都没删掉** |
| 消耗 | **1,966,585 input tokens = 已记录 Jev 输入的 54.0%** |
| 延迟 | 每批 p50 **1,351ms**、p95 **3,807ms** |
| 原文结论 | *"这不是「Jev 应该删掉源码」的证据……**不是为了制造节省而放宽删除阈值**。"* |

### 而我们的 `nt_judge.rs` 正是 admission

**实测确认**（非文档转述）：
- `neotrix-core/src/l5_cognition/nt_core_gate/nt_judge.rs:1` 「EVO-02 mu 式 judge-kernel」
- `nt_judge.rs:6` **「无 I/O、无时钟调用、无线程」**
- `nt_judge.rs:16-17` `DEFAULT_SENSITIVE_TERMS` + 长度阈值
- `docs/sessions/2026-09/handoff-evo-20260926.md:68` 把 **「admission/墓碑/ledger」列为 P0**

⇒ **我们抄的是一个「消耗 54% 判断输入、收益为零」的决策点。**

**但要公平地说清两件事**：
1. **我们的实现是纯规则**（敏感词 + 长度），**没有真调小模型** ⇒ 上面那些 token/延迟**不适用于我们**。
2. ⇒ 真正该吸收的是 **mu 自己的方法论**（见 §4 M-1/M-2/M-3），**以及「先测量再扩建」这条纪律**。

⛔ **动作**：把 `handoff-evo-20260926.md:68` 的 P0 表述从「做 admission」改为
**「先接线一个 mu 证明有效的决策点（技能隐藏/蜂群过滤），admission 降级为观察项」**。

---

## 3. 本轮 45 仓的「是否测量自己」总账

| 状态 | 仓 | 备注 |
|---|---|---|
| ⭐ **真 A/B 且在 CI 门内** | `Aegis`（+27.27pp，n=44，CI 宽 36pp）· `qwen-audio-agent`（5 维不变量）· `qybaihe/mu`（**自曝失败**）· `dsh-use-wallpaper`（**919 项全绿 + 真数据**） | 4 个 |
| ◐ **有评测设施但门槛留空** | `rovai-ai`（`minimumQuality: null` + 自述"权重未标定"）· `Varen-AI-CAD`（11 任务只跑 3，`parts_count` 全 0） | 2 个 |
| ❌ **零测量** | `PI-Desktop`（6k★）· `Agentero`（822★）· `DEEIX-Chat`（1.5k★，353k 行）· `hanshuang-codex` · `aether-search` · `EasyAntigravity` · `BongoCat` · `excel-codex-bridge` · `typesafe-computer-use`（唯一例外，见下） | 9 个 |
| ✅ **有测量但无主张** | `BongoCat`（2,730 断言，没提可量化主张）· `kev`（前轮） | — |
| ⚠️ **有但窄** | `typesafe-computer-use`（`benchmarks/osworld/*.jsonl` **append-only**，含 `git_commit`+`git_dirty`；**但 n=10 行、4-6 个唯一任务、无基线对照**） | — |

> **⇒ 41 个仓里只有 4 个真在测量自己对外宣称的东西**，其中一个是 4 star 的最小项目。
> `DSW-NOTE`：`qwen-audio-agent`（2.8k★）测的**是不变量**，不是性能 ——
> README 宣称的「full-duplex / 自然打断」**没有任何延迟数字**。

---

## 4. 本轮新增的可吸收机制（14 条，按可抄性排序）

### 4.1 🟢 立刻可抄（低风险高回报，共 6 条）

| ID | 机制 | 来源 | 落点 | 验收 |
|---|---|---|---|---|
| **M-1** | **臂中立 veto 契约**：评分器**完全不知道**跑的是哪个臂；**7 种否决而非打分**（`workspace-change` / `verification-failure` / `false-completion-claim` / `destructive-tool-use`…）；扫输出是否泄漏臂标签防作弊 | `Aegis` `tests/helpers/score_agentic_benchmark_outcome.py:28-62` | 新建 `crates/nt-core-capability-tree/tests/arm_neutral_contract.rs` | 同输入两臂跑，评分器源码零分支差异 |
| **M-2** | **`cacheImpact` 三分类**：`none` / `append-only` / `prefix-mutating`。原文：*"prefix-mutating decisions … should only be applied at cache boundaries"* | `qybaihe/mu` `packages/kyrn-judge/src/decision.ts:36-41` | 任何决策点定义处 | 分类为 `prefix-mutating` 的不得在非缓存边界生效 |
| **M-3** | **choice-escape 类型不变量**：`defineDecision()` 在**定义时**抛 `TypeError` —— 任何 `choice` 问题**若无 escape 选项**（`none`/`other`/`unclear`/`unknown`）⇒ 小模型永远无法被迫从封闭集瞎选 | `mu` `decision.ts:69-88` + `policy.ts` `hasEscapeOption()` | 同 M-2 的注册处 | 定义一个无 escape 的 choice ⇒ 编译期/注册期红 |
| **M-4** | **影子→active 升级路径**：新决策点**默认 shadow**（调 judge、记 ledger、但**返回 fallback**），用 `judged` vs 真实 `outcome` 对比后再切 active | `mu` `decision.ts:22-27, 91-110` | `nt_judge.rs` 已是影子模式 ⇒ **只差「记录 judged」这一步** | ledger 每条同时含 `judged`/`outcome`/`source` |
| **M-5** | **审批 = 数据库行 + 原子事务 + 进程纪元栅栏**：`BEGIN; plan_approvals: pending→approved; sessions.mode: plan→agent; append audit; COMMIT`。超时=拒绝（fail closed）；**进程重启时 pending 标 `interrupted`、拒绝所有旧响应** | `PI-Desktop` ADR 0052 §4 | `crates/neotrix-neobot/src/nt_store/` | 进程重启后旧审批响应**必须**被拒 |
| **M-6** | **上下文槽位 IR + 纯函数装配**：`Assemble()` 返回 `(messages, AssemblyTrace)`；`Trace.TrimmedSlots` 记录**裁剪决策是返回值的一部分，不是副作用** | `DEEIX-Chat` `context_assembler.go:104-158`（Apache-2.0） | `nt_core_context/context_budget.rs`（**当前完全死**） | 装配超预算 ⇒ trace 里有名有姓，不是静默丢弃 |

### 4.2 🟡 需改造后吸收（4 条）

| ID | 机制 | 来源 | 落点 | 验收 |
|---|---|---|---|---|
| **M-7** | **两级熔断 + 半开探针租约**：模型级 `failures≥5/15min/3min`、上游级 `failures≥20 且 模型数≥3/30min/5min`；**半开窗口 30s 只授予一个探针租约**（其余 `half_open_denied`）防惊群；探针失败**立即**重开不等阈值 | `DEEIX-Chat` `channel.go:78-91`（Apache-2.0） | `neobot` 的 provider 调用层 | 10 并发打熔断中的 provider ⇒ **恰好 1 个**拿到探针 |
| **M-8** | **turn generation 栅栏**：单调 `turnSequence`；每个事件带 `{turnId, turnGeneration}`；`ctx.turnGeneration < committed` 即丢弃。**把「代」做成数据而不是隐式状态比较** | `qwen-audio-agent` `realtime-turn-state.mjs`（156 行） | 流式输出 / 异步任务回灌 | 迟到的 `audio.delta` **必须**被丢弃 |
| **M-9** | **「本地超时 ≠ 远端已释放」**：四相 `idle→pending→cancelling→idle`；`waitMs` 到期→`cancel()`；`cancelMs` 到期→**直接 `disconnect()` 强制释放** | 同上 `realtime-response-slot.mjs`（46 行） | 同上 | 远端卡住时本地不会死等 |
| **M-10** | **独占分配守卫**：两个 Feature 匹配到**同一** BRep 候选时，**不求最优匹配**（不做二分图），而是 `len(group)>1` ⇒ **全部降级 AMBIGUOUS + 清空 selected + `usable_for_verification=False`** | `Varen-AI-CAD` `resolver.py:684-709`（**AGPL ⇒ 只取设计重写**） | 任何「多来源声称同一目标」的校验 | 两个 claim 撞同一目标 ⇒ 双方都不可用 |
| — | **「payload 是数据，永远不是能力」** | `PI-Desktop` ADR 0040 | 直接写进架构公理 | 总线不能洗白权限 |

### 4.3 🔵 值得吸收为「文档/纪律格式」（3 条）

| ID | 机制 | 来源 |
|---|---|---|
| **M-11** | **判据失去鉴别力 → 显式记录并换代理判据**：作者发现全屏 p99 两侧都钉在 255 ⇒ *"**这不是 bloom 失效**，而是该判据口径不再有鉴别力"*，改用「每帧 render 提交 ≤33.3ms」 | `dsh-use-wallpaper` `technical-notes.md §4` |
| **M-12** | **限制四段式**：每条限制写 `Retained Item` / `Retention Reason` / `Observation Metric` / `Retirement Trigger` | `Aegis` `current/AEGIS_KNOWN_LIMITATIONS.md` |
| **M-13** | **主路径配置+断言语义分层**：shadow 判别与 `outcomes` 断言 | `Aegis` `plugins/scripts/aegis-shadow.ts` |
| **M-14** | **已知失败棘轮 + 归零纪律**：`known-failures.json` **已归零但机制保留** | `dsh-use-wallpaper` `check-known-failures.mjs` |

### 4.4 ⛔ 本轮明确不吸收

| 模式 | 来源 | 理由 |
|---|---|---|
| **正则 denylist 当安全门禁** | `EasyAntigravity` | `[\s\S]*` 贪婪跨行是**结构性**误报源（两个 token 同现必命中，哪怕顺序相反）；且 `bash -c "$(echo X\|base64 -d)"` 可绕过。⛔ 但它的**处方式阻断文案**（`root_cause` + `destructive_impact` + `safe_alternative` 三字段各 `min(5)`）值得抄 |
| **预编译未签名二进制** | `EasyAntigravity` `assets/EasyAG-Resident.exe` | 一个主张自己更可信的安全工具，供应链上却有未签名 exe |
| **从别的 App 的 WebView2 缓存挖凭据** | `excel-codex-bridge` | 即便设计得当，这是我们**不该照抄**的模式 |
| **prompt 承载协议** | `excel-codex-bridge` | 账单是 53 行的 `_repair_invalid_json_backslashes()` 去猜模型意图 |
| **AGPL 代码** | `Varen-AI-CAD`（AGPL-3.0）· `BongoCat`（AGPL-3.0） | 只取设计 |
| **LGPL 代码** | `PI-Desktop`（LGPL-3.0） | 只取设计（309 篇 ADR 的质量值得读，代码不抄） |
| **「声明即自动授予」当权限模型** | `PI-Desktop` ADR 0008 自陈 | `Declared manifest permissions are still auto-granted at load time`，且只覆盖 `pi.*` 不覆盖 `require("node:fs")`。⛔ **不要当沙箱引用** |
| **单文件 54k 行** | `rovai-ai` `db.rs` | 373k 行压在 171 文件里 |
| **「限制清单」写成散文** | `Agentero` `AGENTS.md` 开发规则段混入平台踩坑 | |

---

## 5. 最终路线清单（与前四轮合并，按批次）

> 批次 A/B/C/D/E 的完整条目见 `FEATURE-MAP-TASKS-2026-09-29.md`（特性级清单）。
> 本节只给**本轮新增**的、以及**因本轮发现而必须改判**的。

### 批次 A（零 `.rs`，~2 天）—— ⛔ **2026-10-06 裁决：「下一步仍是 A3」已陈旧，作废**

> **实测 2026-10-06（A3 已完成）**：`FEATURE-MAP-TASKS-2026-09-29.md:71` 把
> **N-3（= A3）标 ✅ 并附了证伪记录**（当时 `cargo test -p neotrix --lib` =
> 12206 passed / 0 failed，故「baseline 0 字节」是**真值（当前零债）**）。
> ⇒ 本行原写「下一步仍是 A3」与同一份正典的清单**自相矛盾**，按 R-SCAN-3 属
> 不可沿用的门记录。**批次 A 的真实开放项是 N-4 与 N-5。**

| 状态 | 任务 | 2026-10-06 实测裁决 |
|---|---|---|
| ✅ | A1 CI 幻影门 · A2 未编译代码可见 | — |
| ✅ | **A3 = N-3** test 账本棘轮 | **已完成**（原文「下一步」作废） |
| ⬜ **A3** | ~~`check-test-baseline.sh` 账本填充（当前 0 字节）~~ | ⛔ **不要填** —— 填出来的只会是虚构的债（同清单 :77） |
| ⬜ **A4 = N-5** | ~~`nt_manifest.py` 查数字~~ → **已由 `nt_claims_numbers.py` 落地** | ✅ 本轮完成：`plugins/scripts/ops/nt_claims_numbers.py` + 探针 + `claims-numbers.tsv` |
| ⬜ **A5 = N-4** | `skill_loader` policy 接线 | ⚠️ **名义已接线**：`visible_to_model` 经 `SkillAudience::admits` 在 `search_skills` 生产生效；但 **`visible_to_user` 生产零路径**（无任何生产代码构造 `SkillAudience::User`，只有 `skill_loader.rs:1410` 测试）⇒ `:123` 注释宣称的「用户 `/` 菜单」面**尚不存在** |
| ✅ **A6** | **改判 `handoff-evo-20260926.md:68`**：admission 从 P0 降为观察项（依据 §2） | **已执行**（`ad3309ea`，2026-10-06，commit 标题即「执行批次 A 的 A3 + A6」）——本行原写「未动」与仓库事实冲突，2026-10-09 订正 |
| ⬜ **A7⬛新增** | **`Aegis` 臂中立 veto 契约**（M-1） | 未动 |
| ⬜ **A8⬛新增** | **限制四段式**（M-12）套用到本仓 15 条 ⛔ 需裁决项 | 未动 |

> **⚠️ 2026-10-06 第二次裁决（A3 的债在「移动」，两次实测记录）**
>
> 本窗口按排期执行 A3 后，账本在**同一会话内**被实测三次，结果是
> **1 → 0 → 1**，两次变化都不是「有人改坏了」，而是：
>
> | 时点 | 账本内容 | 成因 |
> |---|---|---|
> | T1 | `mod_orphan::scan_tree_sorted_by_lines_desc` | 真实失败：扫描器新增 `DirModule` 能力后**测试期望陈旧**（断言 2、实测 3） |
> | T2 | **0（零债）** | 上述测试已被修（断言改为 3，附三条裁决依据）⇒ 棘轮正确归零 |
> | T3 | `handlers_game::tests::test_constellation_advance` | ⛔ **新出现的失败，且是隔离缺陷**：单独跑 **PASS**、全量跑 **FAIL** ⇒ 跨测试状态污染，**不是**断言错 |
>
> ⇒ **三条裁决结论**：
> 1. **T1→T2 证明棘轮本身是对的**（固定即归零，`GONE` 语义可用）。
> 2. **T3 不是「 standing debt」而是并发重构的瞬时态**：该文件当时有
>    **-317 行未提交改动**（他窗在途）。⇒ 把瞬时态写进账本 = 把在途代码
>    固化成长期豁免，**比空账本更坏**（它会让真失败被静默容忍）。
> 3. ⛔ **共享树并发期间不要棘轮**：`--update-baseline` 是「当下真相」的快照，
>    而他窗在途重构会让它**追逐瞬时状态**。正确纪律 = 先确认失败**不在**
>    他窗在途文件里，再决定是否入账。
>
> **本窗口的处置**：账本按 T3 实测提交（当下真相），但在此显式标注
> **该条目需在并发重构落地后重新棘轮**；并已把「测试隔离缺陷」登记为
> 独立缺陷（见 `docs/sessions/OPEN-DEFECTS.md`），⛔ **不要**把它当产品 bug 去「修断言」。

> **N-5 的门为什么这样设计**（两条都是建门当日自查抓到的，不是想出来的）：
> ① ⛔ **注册表不存字面量**。初版第 3 列是 `expected`，判据「文档数字 == expected」
>    ⇒ **文档与 expected 同时陈旧时门照样绿**（实测真源到 83、两处都写 82 ⇒ rc=0）。
>    这是最坏形态：两处陈旧互相印证。⇒ 改为 doc 与 src **同一次运行各自提取再互比**。
> ② ⛔ **防空转双判据**：注册表非空 + 两侧 pattern 都必须真命中。命中不到说明
>    **文档改了形状**，该断言已失去意义 ⇒ 判红。否则「文档把那句话删了」
>    会让门静默变绿。**建门当日这条当场抓到我自己写错的 pattern。**

### 批次 B（测量面）

| 状态 | 任务 |
|---|---|
| ⬜ | B1 门可满足性元门 · B2 env 指纹 · B3 证伪门 · B4 maturity 降级 |
| ⬜ **B5⬛新增** | **`mu` 的影子→active 升级**（M-4）—— `nt_judge` 已是影子，**只差记录 `judged`** |
| ⬜ **B6⬛新增** | **决策点接真实小模型**（`mu` 的 Jev/Laya）—— 但**先只接 mu 证明有效的两个**（技能隐藏/蜂群过滤） |

### 批次 C（策略面，⚠️ 并发冲突）

| 状态 | 任务 |
|---|---|
| ⬜ | C1 三态工具策略 · C2 StopReason · C3 策略地板 · C4 DNS · C5 MCP |
| ⬜ **C6⬛新增** | **两级熔断 + 半开探针租约**（M-7，Apache-2.0 可直接实现） |
| ⬜ **C7⬛新增** | **审批 = DB 行 + 原子事务 + 纪元栅栏**（M-5）—— 改判 `nt_policy` 的内存标志位形态 |

### 批次 D（记忆与检索）

| 状态 | 任务 |
|---|---|
| ⬜ | D1–D5（前四轮） |
| ⬜ **D6⬛新增** | **上下文槽位 IR + trace**（M-6）—— 落 `context_budget.rs`（**当前完全死**，正好是复活点） |
| ⬜ **D7⬛新增** | **`cacheImpact` 三分类**（M-2）+ **choice-escape 不变量**（M-3）—— 与 D 组配合，因为两者都改 context 装配 |

### 批次 E（桌面回路）

| 状态 | 任务 |
|---|---|
| ⬜ | E1–E4（前四轮） |
| ⬜ **E5⬛新增** | **turn generation 栅栏 + 超时阶梯**（M-8/M-9）—— 流式/异步回灌必踩 |
| ⬜ **E6⬛新增** | **可逆性感知置信度门控**（`typesafe` `Decision.confidence`）—— *"只有命名目标的答案会降低置信度：点击落在某处，错的某处不会被撤销"*. **不确定只在动作不可逆时终止循环** |

---

## 6. ⛔ 需裁决（本轮新增 3 项，累计 9 项）

| # | 事项 | 为什么不能自己决定 |
|---|---|---|
| 7 | **`qybaihe/mu` 署名链**（Mario Zechner / qybaihe / 上游关系） | 未澄清前不进正典索引 |
| 8 | **`Aegis` 与 Jesse Vincent 的关系**（双署名但零提及） | 同上 |
| 9 | **`Aegis` 的 22 个 skill 要不要吸收** | 与 superpowers **大面积同名同义**（brainstorming / TDD / systematic-debugging / using-git-worktrees…）⇒ 吸收会造成本仓 skill 目录冲突。⛔ 只取测评方法论 + 规则分层标尺 |

---

## 7. 本轮学到的两条方法论

1. **⭐ 最有价值的吸收来自「公开自己失败」的仓，不是「star 最多」的仓。**
   `mu`（313★）的回测报告比 `DEEIX-Chat`（1.5k★，353k 行，零测量）有用一个数量级。
   ⇒ **选题时先问「它有没有一份说自己哪里不行的文档」**，再问 star。

2. **⭐「本地全绿但不可交付」的第二个教科书案例：`Varen-AI-CAD`。**
   它的 resolver/gate 设计非常好（签名-证据-对应物三层、独占分配守卫），
   但 **11 个声明任务只跑了 3 个、`parts_count` 全 0、`.step`/`.stl` 文件数 0**、
   所有 artifact 路径是作者本机 `G:\...` ⇒ **外部无法复现**。
   README 主打的减速器/变速器**只存在于图片链接和 CHANGELOG 散文里**。
   ⇒ 这与 `LESSONS-20260928-verification-must-be-executable` 是同一个病。

---

## 8. 复核命令

### 8.1 许可证与溯源（**2026-09-29 全部经 GitHub API 实测**）

| 仓 | License | fork | parent | created | stars | 判定 |
|---|---|---|---|---|---|---|
| `qybaihe/mu` | MIT | **False** | **None** | 2026-09-22 | 313 | ⚠️ 署名链待澄清 |
| `GanyuanRan/Aegis` | MIT | False | None | 2026-04-30 | 1,301 | ⚠️ 双署名待澄清 |
| `vanyu0710/Varen-AI-CAD` | **AGPL-3.0** | False | None | 2026-08-03 | 34 | ⛔ 只取设计 |
| `DEEIX-AI/DEEIX-Chat` | **Apache-2.0** | False | None | 2026-05-21 | 1,510 | ✅ 可抄码 |
| `poco-ai/Agentero` | MIT | False | None | 2026-07-07 | 822 | ✅ |
| `murray17/rovai-ai` | MIT | False | None | 2026-07-17 | 114 | ✅ |
| `QwenAudio/qwen-audio-agent` | **Apache-2.0** | False | None | 2026-07-27 | 2,809 | ✅ |
| `vastsa/pi-desktop` | **LGPL-3.0** | False | None | 2023-03-22（重写项目） | 6,048 | ⛔ 只取设计 |
| `DSDS-CMHL/EasyAntigravity` | MIT | False | None | 2026-09-16 | 123 | ✅（但机制不抄） |
| `vladelaina/BongoCat` | **AGPL-3.0** | False | None | 2026-08-22 | 3,154 | ⛔ 只取设计 |
| `awlevin/typesafe-computer-use` | MIT | False | None | 2026-09-16 | 1,074 | ✅ |
| `Kaixxrua/excel-codex-bridge` | **Unlicense** | False | None | 2026-09-24 | 157 | ✅ 但**模式不抄** |
| `yu502950715yang/dsh-use-wallpaper` | MIT | False | None | 2026-08-17 | **4** | ✅ ⭐测量最诚实 |
| `aimeoa/hanshuang-codex` | MIT | False | None | 2026-09-06 | 717 | ⛔ **零吸收** |
| `maliaosaide/aether-search` | **`NOASSERTION`** | False | None | 2026-07-27 | 13 | ⚠️ 有 LICENSE 文件但 GitHub 未识别（研究代理读到的是 MIT）⇒ 抄设计前需自查 |

**`fork=False` + `parent=None` 全部成立** ⇒ 无一是从 GitHub fork 而来。
**⇒ `qybaihe/mu` 的署名问题不是「fork 清洗」，而是「非 GitHub 血统的搬运」** ——
这加强了 §1.2 的红旗：它 5 天大、单作者、来源链不清，却挂着 `Mario Zechner` 的版权。

### 8.2 交叉发现（§2）的证据

```bash
sed -n '1,20p' neotrix-core/src/l5_cognition/nt_core_gate/nt_judge.rs    # 「无 I/O、无时钟调用、无线程」
grep -rn "mu 式" --include="*.rs" neotrix-core/src | head   # 2 处
grep -n "admission" docs/sessions/2026-09/handoff-evo-20260926.md         # :68 把 admission 列为 P0
```

### 8.3 已有门

```bash
bash plugins/scripts/check-ci-refs.sh --strict; echo $?
bash plugins/scripts/check-truth-surface.sh 2>&1 | sed -n '3p'
```

### 8.4 溯源自查（若装了 gh）

```bash
gh api repos/qybaihe/mu --jq '{fork,parent:.parent.full_name,created_at,license:.license.spdx_id}'
gh api repos/maliaosaide/aether-search --jq '.license'
```

---

## 7.0 2026-10-06 裁决补记 · `check-unwrap` 21 条 NEW 的**分类裁决**

⛔ **本节不主张「已修完」**。21 条中我只改了 **3 条**，其余 18 条按类登记如下，
理由逐条对应实际代码（不是按 token 名猜的）。

### 先纠一次自己的错

初判「`cost == 0` 会让 `budget_f / (cost * 10000.0)` 出 NaN」——**读代码后证伪**：
`if cost <= 0.0 { factors[i] = 1.0; continue; }` 已挡住 `cost == 0`。
真路径是 **`cost` 或 `cost_sensitivity` 本身为 NaN**：`NaN <= 0.0` 为 false ⇒ 穿过守卫。
⇒ 「读一遍再裁决」与「推一遍就裁决」的结果差一个门禁。

### 已修：3 处浮点 `partial_cmp().expect()`（**真缺陷，不是风格问题**）

| 位置 | 判据 |
|---|---|
| `resonance.rs:124` `max_by` | 同一文件两处，另两处 `:250` / `:359` |
| `resonance.rs:250` `sort_by`（`take(min_active)` 的排序键） | |
| `resonance.rs:359` `max_by`（**直接消费 `modulate()` 的输出**） | |

**为什么是真缺陷**：`expect("no NaN")` **不 enforce 任何东西** —— 它是把「我认为不会有
NaN」写成注释。NaN 真进来时 `partial_cmp` 返回 `None` ⇒ `expect` 立刻 **panic**
⇒ 一次坏输入变成一次崩溃（`:359` 尤其：它吃的就是 `modulate()` 的输出，
而 `modulate()` 的因子可由 NaN 污染）。

**修法**：`ord_nan_last()`（`resonance.rs:104`）—— NaN 恒排最小。
⛔ 不用 `total_cmp`：`total_cmp` 把 NaN 当**最大** ⇒ winner-take-most 会让 **NaN 夺冠**，
语义是错的。（`total_cmp` 是本仓既有写法，见 `nt-core-capability-tree/src/registry.rs:816`。）
验证：`cargo test -p neotrix-types --lib resonance` = **18 passed / 0 failed**；
`check-unwrap` NEW **24 → 21**。

### 未修：18 条按类登记（⛔ 不批量入基线）

| 类 | 处数 | 为什么**不**在本轮机械修 |
|---|---|---|
| **A** `Regex::new(常量).expect()` | 4（+ `nt_governance.rs:138`，是多行调用的续行，上一轮分类器漏判） | 正则是**编译期常量** ⇒ 要么永远成立要么永远不成立。真正该做的是 `OnceLock`/`LazyLock` 把编译移到首次使用时**给出可诊断错误**，而不是每次调用重编译 + panic。**属结构改造，超出「零 `.rs`」批次**，且会改 `GovernorRule` 构造路径 ⇒ 留独立裁决 |
| **B** `Mutex::lock().unwrap()` | 2（`coverage_ledger.rs:388/464`） | 锁中毒。正确处置是 `unwrap_or_else(PoisonError::into_inner)` —— **这是行为变更**（是否继续用被毒化的数据），需产品判断，不是机械替换 |
| **C** 定长切片 `try_into().unwrap()` | 2（`nt_pet.rs:225/226`，PNG 头 `bytes[16..20]`） | 真不变量（切片长度由 PNG 校验保证）。可换 `u32::from_be_bytes([bytes[16],..])` 免 panic，但属**风格**；且该文件是否值得改取决于它是否在生产路径 ⇒ 先查证再动 |
| **D** `last/last_mut().unwrap()` | 2（`coverage_ledger.rs:447`、`agent_orchestrator.rs:91`） | 紧邻 `push` 的不变量。改成 `if let Some(x) = ... else { return }` 会**改变控制流** ⇒ 需读全函数判断 |
| **F** 其他 | 4（`shanhai_query.rs:131`、`social_access/traits.rs:295` 等） | 未逐条读。⛔ 不在没读过的代码上动手 |

### ⛔ 明确不做的事

**不把 18 条批量写进 `plugins/scripts/unwrap-baseline.txt`。** 理由：
① 仓库自己的判据说得很直白 ——「⛔ 绝不要为了让门变绿而调大 baseline」；
② 当前基线格式是 `<path>:<line>\t<token>` **两列，没有 `criterion`/`oracle` 字段**
⇒ 批量加 18 行等于把「已裁决」伪装成「已豁免」，下一个 agent 无法判断哪条能修；
③ `gate-registry.tsv` 给的正当出路是「**补基线带 criterion+oracle** 或修代码」，
而带字段的基线格式本身尚未落地 ⇒ **这是前置缺口，应先补格式再谈入基线**。

⇒ 故 `check-unwrap --strict` **继续红（21 NEW）**，这是**如实状态**而非遗留。
