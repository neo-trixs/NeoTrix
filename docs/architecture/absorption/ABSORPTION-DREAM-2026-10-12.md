# 吸收批次：canmi21/rfcs + 3 仓 URL（记忆/梦境向，2026-10-12）

> **入参**：① 用户给出 `https://github.com/canmi21/rfcs` 并问「对 neotrix 记忆能力有什么启发」；
> ② 用户给出 3 条裸 URL（`danyuchn/asd-ste100-skill` / `KonghaYao/peri-fuse` / `tester-army/e2e`）
> 并要求「搜索相关信息完善记忆梦境机制 + 审计 neotrix 自身缺陷」。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10**（B10.1–B10.4）· 操作面 `plugins/skills/external-absorption/SKILL.md` §URL-only 熔炼模式。
> **⛔ 本批未取任何逐字代码，未取任何逐字散文。** 只取判据形状、字段形状、工具形状。

---

## 0. 信号初筛（B10.1：只记录，不否决）

许可核实**主路径是 `raw.githubusercontent.com`**，不是 API（BATCH-18 已实测匿名 API 403 会把可达误判为不可用）。

| 仓 | 分支 | LICENSE 首行 | 档 |
|---|---|---|---|
| `canmi21/rfcs` | main | `Attribution-NonCommercial-ShareAlike 4.0 International` | ⛔ **CC BY-NC-SA 4.0** |
| `danyuchn/asd-ste100-skill` | master | `MIT License` | ✅ MIT |
| `KonghaYao/peri-fuse` | main / master | `MIT License` | ✅ MIT |
| `tester-army/e2e` | main | `Apache License / Version 2.0, January 2004` | ✅ Apache-2.0 |

⚠️ **一次自测工具缺陷（记录在案，因为它是 B10.4 的反面教材）**：先用 `head -1` 取许可首行，
判 `tester-army/e2e` 为「首行空 ⇒ 疑似无许可」，差一步就把它误记成「无 LICENSE」。
实为 **Apache-2.0 的标题行是空格缩进的**，`head -1` 取到的是缩进空白。
⇒ **BATCH-18 §0 记的「取首行」这个方法本身有缺陷**：对缩进标题行无效。
正确做法是取首个**非空**行（`grep -m1 '[^[:space:]]'`）。
**既有记录（BATCH-18 / ts-G4 / repos.csv）对 `tester-army/e2e` 写的 Apache-2.0 是诚实的，
错的是我这次的探针，不是台账。**

### 许可对本次动作的硬约束

| 仓 | 与 NeoTrix(MIT) 的关系 | 本次取材 |
|---|---|---|
| `canmi21/rfcs` | **NC（非商用）+ SA（相同方式共享）双约束 ⇒ 与 MIT 不兼容** | ⛔ **只取设计形状**（status 阶梯 / commit 锚点 / declined 留档 / 只引用 id）。不复制其散文、不复制其文件名格式、不复制其 `references` 字段原文 |
| 另 3 仓 | 宽松 | 取判据与形状 |

> 依据 B10.4：「No-license sources take design, never verbatim code」。本仓更严一档
> —— `canmi21/rfcs` **有** LICENSE 但是 NC-SA，故按**更严**的一侧执行。

---

## 1. 与用户预期的偏差（必须写在最前面）

用户把 3 条 URL 与「记忆梦境机制」并列给出。**逐条 grounding 后的实测结论是：
三仓里没有任何一个是记忆/梦境系统。** 若照关键词硬映射，就是 B10.2 明令禁止的
「凭关键词猜」（历史上误映射率 37 源错 6、47 源错 32）。故按 B10.3「前置门降级为分流」处理：
**不丢弃，落到它们真正命中的既有节点上。**

| 仓 | 实际是什么 | 真正命中的既有节点 | 判定 |
|---|---|---|---|
| `asd-ste100-skill` | 一个把英文改写成 ASD-STE100 受控语言的 **Claude Code skill**，带 `ste-lint.py --baseline N` 棘轮 | `plugins/scripts/ops/*` 的 `PASS 0 new` 棘轮文化 + 「零命中只说明配置的检查没发现问题」的自律 | **强化**（已有一致形态） |
| `peri-fuse` | LLM 可观测服务器（Langfuse 式，embedded Turso + Drizzle） | **① 留存旋钮的诚实写法 ② 基准数字的可复现性标注** | **强化**（本次直接采纳，见 §3.2） |
| `tester-army/e2e` | e2e 测试框架，核心是**自终结回放缓存** | 「回放只在事后确认时才落盘」+「miss 词表封闭且总是降级到实跑、绝不报错」 | **ledger intake**（BATCH-18 / ts-G4 已记，本次仍未接线 ⇒ 见 §4） |

---

## 2. NeoTrix 自身审计：**梦在跑，忘没跑**

### 2.1 我自己犯的错，先记（`AGENTS.md` R-GRAN-1 的实例）

初判「`DreamConsolidation` 650 行、生产零调用」—— **错**。
错因：用 `rg … | head -40` 枚举调用点，同文件 14 处测试命中把前 40 行占满，
生产调用点 `handlers_core.rs:65` 被截掉。
这正是 `AGENTS.md`「R-GRAN 否定断言须无截断取证」警告的形态：
**截断的 grep 只能支持「存在某调用点」，不能支持「不存在」这类关于整体的断言。**
复盘：全部否定断言改用**按唯一符号名的无截断枚举**（`rg -c` 全仓计数 / 类型限定访问枚举）。

### 2.2 修正后的实测（无截断）

| 能力 | 生产接线？ | 证据 |
|---|---|---|
| `DreamConsolidation`（L2，650 行） | ✅ **是**（**我初判错**） | `handlers_core.rs:63/65/66` = `record_event` + `run_consolidation_cycle` + `prune_low_coherence`，`:67` 有真实 `log::info!` |
| `MemoryLifecycle::run_forgetting_cycle` | ❌ **否** | 门报红 + 类型限定枚举：`self.lifecycle` 全仓 16 处访问（`kb_search.rs:182` / `kb_nodes.rs:24,103,215`）**无一调用它**；唯二命中是本文件 `#[cfg(test)]`（`:225/:238/:248`） |
| `MemoryLifecycle::should_retain` | ❌ 否 | 同上，唯一命中 `:225/:238` = 自测 |
| `ConfidenceStore::apply_decay` / `auto_archive` / `_purge_archived` | ❌ **结构上恒空** | `ConfidenceStore::new` 起于空 HashMap（`:463`）；唯一写入方 `KnowledgeBase::store_node_confidence`（`kb_trust.rs:31`）**生产零调用方**（`search_with_confidence` 有活调用方 `nt_capability_eval.rs:214`，但那是**读**） |
| `privacy.data_retention_days: 90` | ❌ **声明未执行** | 全仓命中仅 3 处赋值 + 1 处自测断言，**无任何读取方** |
| `dream_replay()`（L6） | ❌ 否 | 全仓 `.dream_replay(` = 0 |
| `SleepEngine::sleep()` | ❌ 否 | 字段在 `seal_loop.rs:1213` 建好，`.sleep(` 在 `nt_core_stages.rs:296` 的**注释行**里（`//     match engine.sleep(`） |
| `HebbianGraph::hebbian_update` | ❌ 否 | 仅本文件测试 |

⇒ **缺陷的准确形状不是「记忆层没建」，而是「巩固/回放这一半在跑，衰减/清理那一半从未被驱动」。**

### 2.3 更糟的一层：**门看不见这一类**

`plugins/scripts/ops/check_capability_liveness.py`（2026-10-12 当日新立，判「导出≠接入」）
**判不出上述任何一条**，原因是结构性的：

- `check_tool_entrypoints.py` 的 `CALL_RE` 用前置否定 `(?<![A-Za-z0-9_:.]…)` **排除 `.`**，
  故方法调用 `x.foo()` 对裸名识别**完全不可见**；
- 活性门据此**「方法一律跳过」**（原注释：实测 `is_complete`/`reap`/`admit` 全是这类，判「零调用」是假阳性）。

⇒ 而 `DreamConsolidation` / `MemoryLifecycle` **整体写成 `impl` 方法** ⇒
**门对整类方法型能力结构性隐形 ⇒ 报 PASS 却结构上不可能失败**
（`AGENTS.md` 2026-10-12 立规「报 PASS 比报东西更危险」正指此形态）。
原注释里那三个被判为「假阳性」的方法，经本次修好正则后复核**确实有生产调用方**
（`reap()` → `nt_channel_serve.rs:291`、`has_prune_error()` → `neobot.rs:972` 等），
即当年的「跳过方法」**掩盖的是真阳性，不是假阳性**。

---

## 3. 本批实际落到生产的改动

### 3.1 活性门不再瞎（P0，机制层）

| 文件 | 改动 |
|---|---|
| `plugins/scripts/ops/check_tool_entrypoints.py` | 新增 `METHOD_CALL_RE` + `Unit.method_calls` + `in_trait_impl`；**只喂活性门，不并入 `Unit.calls`**（`calls` 参与本文件的入口可达性传播，并进去等于给那个门加边、可能把 FAIL 悄悄变 PASS） |
| `plugins/scripts/ops/check_capability_liveness.py` | 判据从「方法一律跳过」改为「按 `method_calls` 判**固有**方法」；`WATCHED_MODULES` 纳入 `dream_consolidation` / `nt_memory_lifecycle` / `dream_replay` / `sleep` |

**变异证据（AGENTS.md「新门必须先证明自己会失败」）**：`--selftest` 夹具新增三态
（死方法必报 / 活方法放行 / `impl Trait for T` 放行）。该自测**当场抓到本门两个自身缺陷**：
① 前置否定写成了 `(?<![A-Za-z0-9_])`，把 `pool.reap()` 的前置字符 `l` 一起吞了
   ⇒ 6 个**确有生产调用方**的方法被误报成死的（改为只排数字 `(?<![0-9])` 即排浮点）；
② 夹具模块名不在 `WATCHED_MODULES` 里 ⇒ 死方法根本没进判定 ⇒ 自测红。
修复后：自测 PASS，真扫 `PASS 0 new`，而豁免项**逐条打印可见**（不静默）。

### 3.2 遗忘侧接到生产（P0，R-P79 同会话接线）

落点选**既有** `sysops` 运维入口（B10.2：零新建平行模块），与 `kb-guard`/`kb-backup` 同款：

- `KnowledgeBase::run_forgetting_cycle()` / `confidence_entry_count()` / `declared_retention_days()`
  落在 `nt_memory_lifecycle.rs`（该域既有文件），锁序 `conn → confidence_store → lifecycle`。
- `neotrix sysops forget` 子命令 + `com.neotrix.kb-forget.plist`（StartInterval 6h，
  与 `kb-backup` 同节奏），并入 install / rewire / uninstall / status 四处。
- **失败必须响地退出**（`exit(1)`）：周期任务静默失败 = 「archiving 已停但 /health 一直答 healthy」，
  正是 `canmi21/rfcs` `data/2026-1007-12` 记的形状。
- **报告自带分母**：`confidence_decayed: 0` 单看像健康，故同时打印置信库条目数，
  为 0 时明写「**无输入**，不是「无过期项」」—— 取 `peri-fuse` 的
  `PERIFUSE_TELEMETRY_RETENTION_DAYS`（unset/0 **关闭**清理并在文档写明）同一自律。
- `data_retention_days` 在 `privacy.rs` 标注「**声明了，未执行**」，
  并由 `declared_retention_days()` 让它在运维面可见。

### 3.3 canmi 落地面熔炼进既有 `docs/adr/`（P1，B10.2：不新建 `rfcs/` 树）

canmi 的 `status` 阶梯绑形态、`landed` 必须有**可验到**的 commit、`declined` 留档、
只按 id 引用不按路径引用。熔炼为：

- `docs/adr/README.md`：枚举加 `declined`、加约定 6（`commits:` 仅 `landed` 强制且每个 hash
  必须 `git cat-file -e` 验到）、约定 7（引用只走 ADR 号）。
- `docs/adr/0000-template.md`：加 `commits:` 字段。
- **`plugins/scripts/ops/check_adr_landing.py`**（新门，自带 `--selftest`）：状态枚举、`landed ⇒ ≥1 commits`
  且 hash 可验、supersession 双向、**每篇必须在索引里**。
- 真扫**当场抓到 5 项真违反**：5 篇 ADR **一篇都没登记进 `docs/adr/README.md` 索引**
  （索引里只有模板 0000）⇒ 已修（补索引表）。
- 自测同样抓到自身两个缺陷：① frontmatter 不在第 0 行（真 ADR 是「标题在前」）而夹具照想当然写
  ⇒ 5 篇真 ADR 全报「status 缺失」；② `check()` 不自过滤，把 `README.md` 当 ADR 判。
  ⇒ 修法：**夹具必须照仓里真实文件的形状写**，否则门测的是夹具不是仓。

### 3.4 梦境面补一条可观测性

`handlers_core.rs` 的 `[bg-dream]` 日志原先只打**本轮 delta**，不报存量 ⇒
「跑了一堆 0」和「什么都没进来」读起来一样。补 `event_count` / `consolidated_patterns().len()`
（同时把这两个零调用访问器真正接上了），并在注释里写明判读纪律：
**这行是「这轮跑了什么」，不是「记忆库健康吗」**。

---

## 4. 缺口登记（未做 ≠ 不重要）

| # | 缺口 | 为什么没做 | 接入条件 |
|---|---|---|---|
| G-1 | `ConfidenceStore` 生产无人写入 ⇒ 置信衰减一路**结构性恒空** | 给它加写入方 = 改检索打分行为，属产品决策 | 产品决定置信是否参与检索 |
| G-2 | `should_retain` 三合一判据未用（检索只查台账） | 接进检索会**改变检索行为** | 同 G-1 |
| G-3 | `privacy.data_retention_days` 无执行方 | 同 G-1 的家族：清理策略未定 | 定下保留策略后补 |
| G-4 | `SleepEngine::sleep()` 字段建好从未驱动 | 睡眠巩固是跨层（L5→L6）产品决策 | SIM 后实施 |
| G-5 | `dream_replay()` / `HebbianGraph::hebbian_update` 零调用 | 同上 | 同上 |
| G-6 | ~~`tester-army/e2e` 的**自终结回放缓存**~~ **已否决（2026-10-12）** | 连续 **3 轮**进台账（BATCH-18 / ts-G4 / 本档）无落点 | **否决理由**：本仓是**无 I/O 的纯规则实现**，没有「agent 步骤回放」这条真实路径 —— 回放缓存的前提（记录动作轨迹→事后确认→重放）在本仓**不存在主体**。硬接等于造一个假回放路径。⇒ 从缺口表移除，不再登记。若将来引入 session 回放（`nt_io_session_recovery.rs` 已有雏形）再评估 |

> ⛔ **门能兜住 G-1…G-5 的「不许静默增长」**（棘轮 + 豁免逐条打印），
> 兜不住「该不该做」——那是产品决策。

---

## 5. 取材对照（只列形状，不复制内容）

| 外部形状 | 出处（设计层） | 我方落点 |
|---|---|---|
| `status` 阶梯绑形态 + `landed` 须有可验 commit | `process/2026-1011-12` | `check_adr_landing.py` 判据 2 |
| 被否决的决定也留档（`declined`） | `process/2026-1011-10` | 状态枚举 + `README` 约定 2 |
| 只按 id 引用，不按会变的路径引用 | `process/2026-1011-01` | `README` 约定 7 |
| 备份**先于**不可逆变更 | `content/2026-0922-13` | **已满足**（`guardian.rs:12` rusqlite `.backup`，非 `cp`；`entry/sysops.rs` 接线）⇒ 记为「已有」 |
| 健康答「它做的事」而非「它的状态」 | `data/2026-1007-12` | `sysops forget` 失败 exit(1) + 报告带分母 |
| 留存旋钮明说自己是否生效 | `peri-fuse` `.env` 表 | `privacy.rs` 标注 + `declared_retention_days()` |
| 基准数字标注「不可复现」而非假装可复现 | `peri-fuse` Performance 节 | 与 `AGENTS.md` R-GRAN-2 同向（未改代码，记录为准） |
| 零命中只说明「配置的检查没发现问题」 | `asd-ste100-skill` SKILL.md | 强化既有门边界声明 |
| 回放只在事后确认时才落盘；miss 降级到实跑绝不报错 | `tester-army/e2e` | G-6，未接线 |

---

## 6. 收尾自查

- [x] 许可全部走 `raw.githubusercontent.com` 主路径核实，记录与事实一致（并记录了我自己那次探针缺陷）
- [x] 三仓逐条 grounding，**明确写下「它们不是记忆系统」**，不按关键词硬映射
- [x] 外部技术同会话接到生产（R-P79）：活性门判据 + `sysops forget` + plist + ADR 落地门
- [x] 新门均带 `--selftest` 且**实测报红过**（活性门 2 次、ADR 门 2 次，共 4 次自测失败记录在案）
- [x] 否定断言全部无截断（R-GRAN）；**并公开记录了我自己那一次截断误判**
- [x] 未取任何逐字代码/散文；NC-SA 仓按更严一侧执行
---

## 10. §9 那个既有缺陷的处置结果（2026-10-12 执行）

`ci.yml` 里 `apps/neobot-desktop/neobot-ui` 那个已删路径的处置，**不是「删两个死 job」**——
现场比初判复杂，先更正：

| 初判 | 实测 |
|---|---|
| 「两个死 job」 | **一个 394 行的混合 job**（`desktop:`）里的 28 个死步骤，夹着 14 个活步骤 |
| 「7 道 UI 门」 | 实际 **15 道**（我先按猜的文件名数的） |
| 删掉即可 | 其中 10 道**依赖 playwright**，而新仓前端 devDeps 只有 typescript/vite |

**删除方式**：逐个**实跑看退出码**，不用「脚本里提到该路径」推断 ——
文本推断误判两处（`nt_scan_surface.py` 文本像死、实跑 rc=0；
`nt_check_bytes.mjs` 文本像活、实跑 rc=1）。
同时**不删**当前因他窗 WIP 而红的 `nt-handoff-hygiene` / `nt-no-star-noise`：那是别人的账。

**顺带修掉两个门自身的缺陷**：
1. `nt_ci_wiring.py` **自指误判** —— 它靠「被引用脚本源码含 `requireFreshDist(`」判硬依赖，
   而该标记串必然出现在它自己源码里 ⇒ 把自己判成 dist 依赖门。此前被「前面有 build 步骤」
   掩盖，build 步骤一删就显形（`84272bf20`）。
2. `nt_gate_coverage.py` 元门一度被同批误删，已回填 —— 它是唯一判定
   「门是否接了 CI」的机制，且当前**只有 P4 一条失效**，P1 实测仍通过。

**迁移实测**（`Neo/neobot` `d5ba16f`，15 门 + 共享件）：
PASS 2（selfcontained / payload-shape）· 真实债 1（typography 22/40 处字号不在定档）·
需适配 2（layout-scale / ipc-keys 正则）· 被依赖阻塞 10（playwright 未声明）。
⇒ **刻意不接 CI**：把依赖未声明的门接进 CI = 干净检出必红。

**纪律**：本批清掉 ci.yml 251 个 + 迁移源文件 633 个字符的装饰星号，
且**不新增任何装饰星号**（`nt-no-star-noise.sh` 判据：确有必要强调用 `⛔` 或单个 `★` 标记）。

---

## 11. G-6 与 amend 归属的最终处置（2026-10-12）

### G-6 e2e 回放缓存：**已否决**

连续 3 轮进台账（BATCH-18 / ts-G4 / 本档）无落点。**否决理由**：本仓是**无 I/O 的
纯规则实现**，没有「agent 步骤回放」这条真实路径 —— 回放缓存的前提
（记录动作轨迹 → 事后确认 → 重放）在本仓**不存在主体**。硬接等于造一个假回放路径。
⇒ 从缺口表移除，不再登记。若将来引入 session 回放
（`nt_io_session_recovery.rs` 已有雏形）再评估。

### amend 归属（G-12）：**不拆，记录在案**

`a46256e6a` 含本会话 1 行改动（他窗的 handoff 提交被我的 `--amend` 嫁接）。
**决定不拆**，理由：
- 该提交之上有 **41 个提交**，且他窗正在活跃提交；
- `rebase -i` 拆分需重写这 41 个提交 ⇒ 在并发窗口下**本身会制造问题**
  （可能与他窗的在途提交冲突）；
- 内容零丢失、他窗文件完好、分支**未推送** ⇒ 损害仅为**提交归属**，非功能缺陷。

⇒ **最优解是留着**：等分支静止（他窗收工、推送前）再 `rebase -i a46256e6a~1` 拆分。
**在分支静止前强行拆，才是遗留问题。**


## 证据

- 落点：plugins/skills/external-absorption/SKILL.md:1
- 落点：plugins/scripts/ops/check_capability_liveness.py:1
- 落点：plugins/scripts/ops/check_tool_entrypoints.py:1
- 落点：docs/adr/README.md:1
- 落点：docs/adr/0000-template.md:1
- 落点：plugins/scripts/ops/check_adr_landing.py:1
- 参考 https://github.com/neo-trixs/NeoTrix
