# 外部吸收批次 B4（2026-10-12）：earendil-works/pi · LMCache · goodnight000/api-anything · oil-oil/oil-ui

> 触发：用户粘贴 4 条裸 URL ⇒ 走 `plugins/skills/external-absorption/SKILL.md` **URL-only 熔炼模式**。
> 依据 `docs/standards/NEOTRIX-STD-1.0.md` NTS-B10（五段：信号初筛→零克隆取源→熔炼成束→化为已有→落账）。
> **零 clone**：全部经 GitHub HTML payload + `raw.githubusercontent.com` 取得，0 次 `git clone`。
> 深度研究落盘：`docs/notes/absorption-2026-10-12-b4-{pi,lmcache,apianything,oilui}.md`（1106 行，四份工件）。
> ⚠️ **注意 `docs/notes/` 被 `.gitignore:20` 忽略** ⇒ 那四份研究工件**不入库**；本文件是可入库的那份结论。

---

## 0. ⭐ 许可裁决（先于一切）

全部 4 仓**有明确开源许可** ⇒ NTS-B10 门常开，但门框上写清谁从哪儿来。

| 仓库 | 许可 | 证据（raw 主路径，非 API） | stars（双源） | 状态 |
|---|---|---|---|---|
| `earendil-works/pi` | **MIT** | `raw…/main/LICENSE` → MIT, © 2025 Mario Zechner | 114,359 | 活跃，default `main` |
| `LMCache/LMCache` | **Apache-2.0** | `raw…/main/LICENSE` → Apache License 2.0 | 12,003 | 活跃，default **`dev`** |
| `goodnight000/api-anything` | **MIT** | `raw…/main/LICENSE` + `package.json "license": "MIT"` | 647 | 活跃（创建于 2026-09-27） |
| `oil-oil/oil-ui` | **MIT** | `raw…/main/LICENSE` → MIT, © 2026 oil-oil | 1,276 | 活跃（创建于 2026-09-30） |

> ⚠️ **本批次全程撞上 GitHub REST API 403（共享 IP 限流）** ⇒ 信号取自仓库 HTML 内嵌 payload
> （`stargazerCount` / `createdAt` / `isArchived` / `isFork` / `defaultBranch`），
> 许可取自 `raw.githubusercontent.com`（**B10 正典路径**），stars 再用 `img.shields.io` **独立第三方源对账**。
> ⇒ 记录里写的是「查到的真值」，不是「API 没返回所以猜无许可」。

---

## 1. ⭐ 本批次的核心发现：**4 条 URL 里只有 1 条是新东西**

进 KB 前先查重，命中 2 条已存在记录 —— 而这 2 条**都是关键词自动映射**，逐条开码核实后：

| 仓库 | 旧记录（keyword 规则产出） | 核实结论 | 动作 |
|---|---|---|---|
| `pi` | `NT-IO/delegate`，evidence=`keyword_hits:11` | **映射对，证据空** —— pi 的 `packages/ai` 是统一多 provider LLM API，我方对应物 `nt_io_provider/gateway/{execution,routing,resilience,observability}` 确属同一面 | **保留映射，升级证据为代码接地** |
| `LMCache` | `NT-SHIELD/audit`，evidence=`keyword_hits:5` | **映射错** —— LMCache 不做任何审计/校验，它是 KV cache 分层 | **改判** `NT-IO/inference-cache-tiering` |
| `api-anything` | 无 | 真新领域 | 新建节点 |
| `oil-ui` | 无（但**代码树里早已吸收**） | 见 §3 | 新建溯源节点 |

**⇒ 两条旧记录的 metadata 里原本连 `license` 字段都没有。** 按 NTS-B10.4（记录真伪是唯一硬停）已补齐。

---

## 2. 化为已有：四源逐条 grounding

### 2.1 LMCache ⇒ **强化** `nt_io_inference::kv_cache_optimizer`（零新建）

我方 `neotrix-core/src/l1_action/nt_io/nt_io_inference/kv_cache_optimizer.rs:1-12` **已经**载明
PagedAttention、RadixAttention（前缀树共享）、TurboQuant、FlashAttention-3、MLA 低秩、滑动窗口。
LMCache 的**增量在存储维度**：

- **前缀哈希链**（`lmcache/v1/token_database.py::_prefix_hash`：对 token chunk 滚动哈希，从 `NONE_HASH` 起链）
  —— 这是跨实例共享的身份，不是内容寻址的普通 KV；
- **前缀连续性断链**（`storage_backend`：`if actual_chunks < expected_chunks { ref_count_down(); break; }`）
  —— **首个空洞作废更深层**，这条最容易写错；
- **淘汰 = 4 方法接口**跑在调用方给的 `MutableMapping` 上（`cache_policy/{base,lru,lfu,fifo,mru}.py`），
  决策输入是 `can_evict`（未 pin 且 ref_count=1），**不是字节/权重**；
- 多进程栈另有 **ARC + isolated-LRU + per-`cache_salt` 字节配额**。

> ⛔ **R-P79 警告（无截断枚举实证）**：`KVCacheOptimizer` 在自身文件外**零调用**
> （全仓 `rg` 仅命中定义文件自身）；`nt_io_inference/` **整个模块 3383 行零跨模块消费者**
> （`rg 'nt_io_inference::'` 模块外无命中），仅有的 2 处跨文件提及都是**文档注释里的类比**
> （`monitor.rs:58`、`salience.rs:71`）。`plugins/scripts/security-wiring-baseline.txt:218` 早已记录
> 同文件 `_SchedulePolicy` 为 `ZERO_CONSUMER`。
> ⇒ **本次是「强化一个自身无消费者的节点」**，按 2026-10-09 教训记为 design reference，
> **不强接**（强接只会制造新的零读点）。

### 2.2 pi ⇒ **保留** `NT-IO/delegate`，但真正的吸收物在四元组之外

pi 的可偷的不是运行时，是**门纪律**（已写入节点 `absorb_delta_not_in_capability_tuple`）：

1. ⭐ **生命周期脚本白名单是双向棘轮** —— `plugins/scripts/generate-coding-agent-install-lock.mjs:336-340`
   白名单里有一条已不存在的包就 **error**：`allowed install-script package X is no longer present; remove it from the allowlist`。
   **本次逐字核验通过。** 我方无等价物。
2. 入口即成本契约 + 图预算（`check-entry-graphs.mjs`，**无自测**）；
3. 生成物**逐字节**漂移门（`:434-447`）；
4. vendor-neutral span 契约带 `sensitive` + `cardinality` 字段（`packages/telemetry/src/index.ts:15-22,58-76`）
   + **runner 无关的 conformance 用例**与敌意 `Proxy unreadable()`（`src/testing/conformance.ts:43-58,61`）；
5. **基准测试对组被封 ⇒ 扣留结论并 exit nonzero**（`packages/evals/src/report.ts:50-51,379,442-450`）。

> ⛔ **一处自我纠错**：`agent-treeshake-smoke-entry.ts` **不是**「导出未调用」探测器，
> 它是 13 行 fixture，断言全在 `check-browser-smoke.mjs:88-142`，靠 esbuild `bytesInOutput>0`
> 证明**被打进 bundle 的模块图**，**看不见死导出**。
> ⇒ 我方反复吃过的「导出 ≠ 调用」亏，**这个工具解决不了**。

### 2.3 api-anything ⇒ 真新领域（`NT-WORLD/retrieve`），design-only

逐条开码核实后，README **说错了一处**：槽位推断**不是 diff**，
而是**值搜索**（`scalarHits()` `src/learn.ts:625`、`paramSlots()` `:696`、叶子 `walk()` `src/codec.ts:428`）；
两次运行的 diff 是另一回事 —— 是**证伪** pass 驱动不动点（`diffRuns()` `:1398`、`Disproved` map `:761`、
`src_learn.ts:1595` `if (found.size > disproved.size) return learn(input, found)`）。

三个值得偷的正确性性质：

- **凭证间接引用**：spec 只存 `{"ref":"cookie:JSESSIONID"}`，值在 `~/.api-anything/docs/sessions/<site>.json`（0600，
  临时文件+rename 原子写），调用时解析仅 2 行（`resolveRef()` `http.ts:78`），cookie 按 PSL/RFC-6265 定域；
- **重放门（本次逐字核验 `heal.ts:984`）**：`saveHealed()` 是**唯一的站点文件写者**，
  `scanSecrets()` 不过就返回 `outcome:"failed"`；`learnOperation()`(`:1111`) 到门(`:1191`) 之间**零写入**
  ⇒ **重放失败可证旧 spec 原封不动**；
- **宁可拒绝也不产出**：`refuseLeftover()` `learn.ts:1245` ——
  「No name exempts a leaf, one marked public included」。

> 我方对应物核查结论：`nt_world_urlhaus` 是**威胁情报 feed**（读了，不是同类，别按名字猜），
> `crawl/fetcher.rs`(650 行) 只有 session pool + identity cookie + 指数退避重试，
> **无重放修复、无凭证引用、无 spec 学习** ⇒ 确属新领域。
> **但本会话不接线**（无挂载点即强接 = 制造零读点）。

### 2.4 oil-ui ⇒ **早已吸收**（v0.5.2），本次只做对账

`plugins/skills/design/ui-direction/SKILL.md:10` 已写明来源 `oil-oil/oil-ui` v0.5.2 / MIT / 2026 oil-oil，
且 `plugins/skills/design/ui-direction/scripts/build_explorer.py` + `assets/style-explorer.html` + `tests/test_build_explorer.py`
是**逐字节引入**、上游 18/18 测试一致；`recommend_once.py`（付费推广）**被明确拒绝**且理由写清了。
**⇒ 不重复吸收。**

缺口是**精确计数**的（不是估计）：

| | 上游 | 我方副本 | 差 |
|---|---|---|---|
| `plugins/scripts/` | 5 | 1 | 缺 `shoot.mjs`、`check_update.py/.sh` |
| `tests/` | 3 | 1 | 缺 `test_shoot.py`、`test_check_update.py` |
| `references/` | 12 | 4 | 缺 8 篇 |

⇒ **值得偷**：`shoot.mjs` 里的 `lintPage()` 13 条「模型默认审美」规则 +
**它的 5 个假阳性测试**（没有后者，linter 立刻退化成可忽略的噪声）。
⇒ **不该偷**：`check_update.py/.sh` 是给 `ui.oiloil.org` 打电话的第三方更新轮询器，本仓有自有 skill 更新纪律。

> ⭐ **README 最能引用的两条，恰恰是纯散文没有代码支撑**：
> 「任意两个方向至多共享一项（布局/字体/色/主图）」= **PROSE-ONLY**
> （`references/design-direction.md:145`；代码里 4 处命中全是把 `typography`/`palette` 当**显示字段**用，
> **没有任何代码拿候选互相比**）；
> 「每页一个视觉焦点」= **PROSE-ONLY**（`reviewer-manual.md:36`、`SKILL.md:122`；
> `shoot.mjs:568-574` 的 13 条 `LABELS` 规则里**没有一条层级规则**）。
> ⇒ 文档可信度治理：引用其设计方法论可以，引用其**量化声明**不行。

---

## 3. 落账（全部经 Rust CLI，R-P97 单一写入事实源；写后回读校验）

| 动作 | 节点 | 结果 |
|---|---|---|
| 新建 | `batch_1791775464_5adee6b65c3e3b54` API Anything | `NT-WORLD/retrieve`，MIT，647★ |
| 新建 | `batch_1791775464_6680eaf97ce71ee0` Oil UI | `NT-IO/ui`，MIT，1,276★ |
| 改判 | `3ad48c36-…` LMCache | `NT-SHIELD/audit` → **`NT-IO/inference-cache-tiering`**，Apache-2.0 |
| 升级证据 | `356f5a9e-…` pi | 映射保留，evidence `keyword_hits:11` → 代码接地 |

- 写入路径：`neotrix-experience absorb-node` / `update-node-metadata`（**均先 `--dry-run` 再实跑**）；
- 校验：回读 `nodes` 确认四元组 / license / stars 落位，`nodes_fts` 显式双写命中 2 行
  （FTS5 rebuild 不会拉新数据，**只有显式插入是检索可用的唯一路径**）。

---

## 4. ⛔ 本批次附带查出的**工作树事故**（比吸收物本身更值钱）

本文件**第一次写完就消失了**：`Write` 报成功，随后 `ls` 报 `No such file or directory`。
取证结论（模式一致，非猜测）：

| 观测 | 解释 |
|---|---|
| `docs/notes/absorption-…-b4-*.md`（4 份）**存活** | `.gitignore:20` 忽略 `docs/notes/` ⇒ `git clean`（不带 `-x`）**不碰**被忽略文件 |
| `docs/architecture/ABSORPTION-B4-2026-10-12.md`（新建未跟踪）**消失** | 未跟踪文件是 `git clean -fd` 的标准猎物 |
| `plugins/skills/external-absorption/SKILL.md`（已跟踪已修改）**存活** | 已跟踪文件不被 `git clean` 触碰 |
| `docs/architecture/` 目录可写、`mtime` 持续变化（11:27） | 目录正常，**不是权限问题**；有他窗在并发写入 |

⇒ **共享工作树里 `git clean` 会静默吃掉他窗未跟踪的新文件。**
这是 AGENTS.md 收工义务第 ① 条（2026-09-28 实测 850 处未提交改动不在任何提交里）的**新变种**：
上次的教训是「改了没提交」，这次是「**新建了没提交**」。

**⇒ 纪律补充：新写的文档/脚本，在同一会话内要么 `git add`（哪怕不 commit，add 进 index 就脱离
`git clean -fd` 的射程），要么放被忽略目录，要么落 `/tmp` 备份。**
本次的教训代价是：第一次 `Write` 之后我没有**立刻回读**（R-P16），是在几分钟后做收工自查时才发现的。
**R-P16 的「编辑后重读」不是形式主义，它当场抓到了这次事故。**

---

## 5. 核心建议的执行结果（2026-10-12 同会话）

### 5.1 ① 防护 —— 已执行

4 个文件全部 `git add` 进 index（index 是同时躲过 `git clean -fd` 与工作树还原的唯一位置），
另在 `/tmp/nt_absorb_tmp/` 留 `BACKUP-*.md` 备份。

> ⛔ **执行中发现第二次静默抹除**：`plugins/skills/external-absorption/SKILL.md` 的 8 行新增
> 在写入并回读确认（`grep -c` = 8）之后**被整体还原** —— `git diff` 为空、HEAD 与工作树都没有该内容。
> 该文件是**已跟踪**文件，`git clean` 解释不了；只能是 `checkout --` / `stash` 类操作。
> ⇒ 与 §4 合并结论：**「未跟踪新建」与「已跟踪未提交」两类产出都会被他窗操作抹掉**，
> 唯一可靠防护是**当场 `git add`**，不是留到最后。已重新写入并进 index。

### 5.2 ② `nt_io_inference` 缺口报告 —— 已执行（结论：路由回既有债台账，不新开决策）

| 问题 | 实测结论 |
|---|---|
| 它「应该」被谁消费？ | **本仓从未指定过消费者**。`NEOTRIX-PYRAMID-ARCHITECTURE.md:240` 只列了「Speculative decoding」一项，标 **P2** |
| 本仓是否已知？ | ⛔ **早已入账**：`DEBT-LEDGER-2026-10-07.md:96` 记「2 零读点，`detect()` 零系统调用，恒返回 M5/16GB」；`FAKE-SIGNAL-SOLUTION-2026-10-07.md:18` 同记 |
| 引入意图 | 文件头自述「Absorbs KV cache optimization technologies」⇒ **本身就是一次吸收的产物**，落库即孤儿 |
| 兄弟模块对照 | `nt_io/` 下 30 个模块，`nt_io_provider` / `nt_io_llm` 等有消费者，**只有 `nt_io_inference` 是整块孤儿** |

⇒ **核心建议：不新开「接/退」决策**。它已有 P2 定级、已在债台账、且已有一个**更硬的缺陷**
（`detect()` 恒返回 M5/16GB = 假信号，比「没人调用」更严重）。
**正确顺序是先修 `detect()` 的假信号，再谈接线**——在假探测器上接线，只会把假数据接进生产。
本会话**未改任何 `.rs`**（他窗有 3 个 `.rs` WIP，文件归属冲突）。

### 5.3 ③ 白名单双向棘轮 —— 已执行并实证

查到对应物 `plugins/scripts/ops/nt_security_wiring.py`（1446 行），其棘轮**是单向的**：

| 方向 | 原行为 | 证据 |
|---|---|---|
| `fresh`（新造资产无人调用） | `FAIL` / `return 1` | `main()` 内 `if fresh:` 分支 |
| `stale`（基线条目已消失） | `ℹ️ 不判红，可清理` / **return 0** | 同一分支，`if stale:` 只打印 |

**实测当前有 15 条 stale。** stale 的两种成因本门**无法区分**：
(a) 资产真被修好（该清理）vs (b) **判据失配**（模块改名/搬家/词表变 ⇒ 门对整类资产失明，却照样打印 `PASS: 无新增`）——
(b) 正是本仓反复记录的「报 PASS 却结构上不可能失败」那一类。

**已实现的改动（最小、可证、默认不改变既有 CI 行为）**：

1. 抽 `stale_verdict(stale, fail_on_stale) -> (should_fail, reason)` —— 判红逻辑独立成函数，便于单测；
2. 新增 `--fail-on-stale` 开关：stale 非空 ⇒ `return 1`（**默认关闭**，不改变现有 CI 裁决）；
3. stale 提示从「可清理」升级为**点名盲区**，写明 (a)/(b) 两种成因；
4. `--self-test` 加 4 条断言，**同时锁住「能红」与「不误红」两侧**。

**证明它会失败**（新门纪律，非事后补）：

| 变异 | 植入 | 结果 |
|---|---|---|
| 变异 1 | 删 `if not fail_on_stale: return False`（flag 恒失效） | `SELFTEST FAIL` ✅ 被「未开 flag ⇒ 不判红」抓到 |
| 变异 2 | 删 `if not stale: return False`（恒红） | `SELFTEST FAIL` ✅ 被「无 stale ⇒ 不判红」抓到 |
| 真实数据 | `--fail-on-stale` 实跑 | 列出 15 条 stale，`exit=1` ✅ |
| 默认行为 | 不加 flag | 仍只告警，裁决不变 ✅（当前 `exit=1` 来自**既有**的 103 条 fresh，属他窗 WIP，与本改动无关） |

⇒ 搬的是 pi 的**性质**（白名单条目失效必须能报错），**不是**它的机制
（Cargo 没有 npm 的「生命周期脚本」概念，故不搬那个具体检查）。

### 5.4 ④ oil-ui `shoot.mjs` —— ⛔ 调查推翻了我自己的建议前提，**未落地**

原建议是「吸 13 条规则 + 5 个假阳性测试，另立脚本」。开码后**该建议的前提是错的**：

- `plugins/scripts/shoot.mjs` 实为 **1721 行 / 111 KB**，不是静态 linter —— `lintPage()`(shoot.mjs:567) 是
  **在浏览器页面内运行**的注入函数（用 `getComputedStyle`、`<canvas>` + `getImageData` 读回颜色）。
  ⇒ 13 条规则**不能**单独抽成一个静态脚本，它依赖 Chrome 注入 + 临时 HTTP 服务这套外壳。
  （子代理给的 `shoot.mjs:567` 引用**已逐字核实为准确**。）
- 我方 `plugins/scripts/ops/nt_check_visual.mjs`(364 行) **已具备同一套 CDP 机制**
  （`/usr/bin/chromium` + `Runtime.evaluate` + `getComputedStyle`/`getBoundingClientRect` 注入探针），
  但它的 3 条规则**硬绑 neobot 的 DOM 选择器**（`.nb-shell` / `[data-testid=neobot-root]` / 会话行高），
  **不是通用页面门**。

⇒ 所以「另立脚本」意味着**新写一个 ~300 行模块 + 重建上游夹具来复现那 5 个假阳性用例**。
按本仓「零新建平行模块」与「新门必须先证明自己会失败」的要求，
这属于**该由你拍板的投入**，不是本会话能顺手带过的 ⇒ **未擅自落地**。
唯一已完成的是**上游事实核实**（`shoot.mjs` 与 `test_shoot.py`(101,904 B) 均可达、内容属实）。

> ⚠️ 另记一次自己的错：我先按 `shoot.mjs`（根路径）取文件得 404，差点据此写成
> 「子代理编造了 `shoot.mjs:567`」。实际它在 `plugins/scripts/shoot.mjs`。
> ⇒ **否定断言（「某文件不存在 / 某引用是编造的」）必须用正确路径复验**，
> 否则就会把一条准确的证据错判成幻觉——这正是 `L1 看签名翻车` 的同类。

### 5.5 ⑤ api-anything —— 按原建议「暂不接线」

无挂载点即强接 = 制造新零读点。已 design-only 落账，节点 metadata 内含可复核的机制引用。

---

## 6. ⭐ 能力缺口评测：按「万物熔炼 → RSI 进化」这条主干逐环节对账

> 定位（`docs/sessions/2026-10/handoff-rsi-rea-cycle-2026-10-12.md:10-11`）：
> **REA 熔炼万物 → 养料喂 RSI → RSI 强化 harness → 更强 REA**。
> 本节按这条链的**每个环节**问一句：**这一环缺不缺能力？**

### 6.1 五个环节的缺口对账

| # | 环节 | 会话前状态 | 判定 |
|---|---|---|---|
| 1 | REA 熔炼万物（`absorb-node`） | 完备 | ✅ 无缺口 |
| 2 | **`rea_smelt` 收据生产端** | ⛔ **仅 `cmd_absorb`（会话经验）有；`absorb-node`（外部仓库）零** | 🔴 **主干断点，本会话已补** |
| 3 | 后台读取端（`handlers_maintenance.rs` 3.6 节） | 完备，4 类养料源 | ✅ 无缺口 |
| 4 | **`RsiCycle` transfer 门** | ⚠️ **同质批次恒不失败**（见 6.3） | 🔴 **本会话新发现，待修** |
| 5 | `kept` → `ExperienceEntry` + `Strengthen`/`Mature` | 完备，晋升门自行裁决 | ✅ 无缺口 |

### 6.2 环节 2：断点的准确形状与修复

**取证（无截断枚举）**：全文件枚举 `kv_set(` 调用并归属到函数，结果只有 3 处——
`cmd_close`（L57）、`cmd_absorb`（L434，**唯一**一处写 `rea_smelt`）、`cmd_feedback`（L653）。
`absorb_node_value` 里**零处**。

⇒ **症状可查**：KB `rea_smelt` namespace 的真实收据数为 **0**。
⇒ 而本批 4 个仓走的就是 `absorb-node` ⇒ **熔炼得越多，RSI 养料越少**。

**已实现的修复**（`exp_absorb.rs`，+1 累加器 +1 收据块）：

- 真插入时累加 `importance`，收据形状 `{session_id:"absorb-node", cycle:"absorb_node", written, avg_confidence, ts}`，
  **与既有读取端 `nourishment_from_rea_smelt_kv()` 字段契约完全一致 ⇒ 零新建消费者**（R-P79 由构造满足）；
- **三条 fail-closed**：① `dry_run` 不写（试跑不是熔炼）；② `inserted == 0` 不写
  （⛔ **防自喂料**——否则反复重跑同一批 URL 就能把养料刷高，迁移门再严也会被喂饱）；
  ③ 置信度取**已写节点的 importance 均值**，非调用方自报。

**测试**：`test_absorb_node_writes_rea_smelt_receipt_fail_closed`，四条断言：
dry-run 不写 / 真写产出且字段合规 / **RSI 读取端真的能把它变成养料**（端到端，非自说自话）/ 重复吸收不产第二条。
**已实测通过**。

> ⚠️ **这个测试当场抓到我自己两个 bug**（不是事后复盘）：
> ① 累加器被 8 空格 `oldString` 子串匹配到 `dry_run` 分支里 ⇒ 真跑路径恒不累加 ⇒
> 收据 `avg_confidence` 恒 `0.00`。**Rust 不管缩进，所以它编译通过、静默失真**——
> 这正是「报 PASS 却结构上不可能失败」的同类，只不过这次在**我自己的新代码**里；
> ② `kv_store.value` 是 **BLOB** 不是 TEXT，测试按 String 读直接 `InvalidColumnType`。

### 6.3 环节 4：⛔ transfer 门对同质批次**结构上不可能失败**

**取证链**：

1. `NourishmentUnit::new`（rsi_exam.rs:462）是**唯一**构造入口，按 `min(raw, tier上限)` 封顶；
2. `EvidenceTier::Analyzed.max_confidence() == 0.70`（rsi_exam.rs:256-257）；
3. `nourishment_from_rea_smelt_kv` 恒传 `EvidenceTier::Analyzed`；
   ⇒ **凡 `avg_confidence ≥ 0.70` 的收据，落库 confidence 恒等于 0.70**；
4. `run_cycle`：`visible_score = avg(visible)`，`hidden_score = avg(hidden)`，
   `transfer_ratio = hidden_score / visible_score`（rsi_exam.rs:801-806）。

⇒ **同一批次里所有收据 importance 均值 ≥ 0.70 时，两集 confidence 完全相同
⇒ `transfer_ratio` 恒 = 1.0 ⇒ 永远 ≥ 门限 0.8 ⇒ 永远 `kept`。**

即：**迁移门此时度量的不是「迁移性」，而是 FNV-1a 切分的运气。**
而 `min_transfer_ratio` 这个防过拟合机制，在最常见的同质输入下**完全失效**。

**与外部知识的同构**：这与 `api-anything` 的设计**完全同形**——
它把校验封顶在 `tier ≤ 2`（`execute.ts:316` `Math.min(a.tier, 2)`），
理由写在代码注释里：**不让被测对象给自己打分**。
⇒ RSI 侧同一原则应当是：**不让同质养料给自己打分**。

**核心建议的修法（fail-closed，零新建）**：在 `run_cycle` 里加**退化守卫**——
若 visible/hidden 两集的 confidence **无离散度**（全同 / 极差 ≈ 0），
则 `transfer_ratio` **不构成迁移证据** ⇒ 判 `kept=false`，
`discard_reason = "degenerate: homogeneous confidence — transfer unmeasurable"`。
（与既有的 `deferred:` / `"hidden set empty"` 同构，都走 fail-closed 分支。）

> ⛔ **本会话未实施**，原因不是判断而是**文件归属**：`rsi_exam.rs` 当前有**他窗未提交改动**
> （`git diff --stat` = 24+/5-），且该窗正在 REA 方向推进
> （最近提交 `04f5aa506`「二进制静态分析 → RSI 养料 — 补 REA 最后一公里」）。
> 本仓 handoff §9.4 已就同一模块给出警告：「若后续仍需并行改同一模块，应先开独立 worktree 隔离」。
> ⇒ **按并发公约只报不碰**，并给出隔离方案（见 §7 的确认指令）。

### 6.4 四仓能力在 RSI 主干上的定位

| 仓 | 对 RSI 的可偷之处 | 状态 |
|---|---|---|
| `pi` | **白名单双向棘轮**（条目失效必须报错） | ✅ 本会话已落 `nt_security_wiring.py --fail-on-stale` |
| `LMCache` | 前缀哈希链 + **前缀连续性断链**（首空洞作废深层） | ⚠️ 强化 `kv_cache_optimizer`，但该节点**零消费者** ⇒ design-only |
| `api-anything` | **重放门**（验证重放成功才落盘）+ **拒绝式学习**（6 个拒绝出口） | ⏳ design-only；**重放门与 6.3 的退化守卫同族**，可一并做 |
| `oil-ui` | —— | ✅ 早已吸收，只补了缺口对账 |

### 6.5 评测总结（一句话）

**「万物熔炼」这条主干此前只有会话经验一条支路通电，外部仓库熔炼完全不通电**（环节 2，本会话已修）；
**RSI 的防过拟合迁移门在最常见的同质输入下结构性失效**（环节 4，待修，需 worktree 隔离）。
其余三个环节完备。⇒ **缺的不是「引擎」，是「接线」与「门的可失败性」**——与 2026-10-09 那次结论同形。

---

## 7. 收口

### 7.1 ⭐ 预演 cherry-pick 的结论（退化守卫已可合，暂缓落地）

他窗的 `rsi_exam.rs` 重构**至今未完成**（`fault_localization` 字段未入库，
`deferred` 早返回 `rsi_exam.rs:872` 漏该字段 ⇒ 主树 E0063 编译红），
故**不能**在主树 cherry-pick：接手等于替人收半成品，
且该 bug 会被记进我的提交（正是 `--only` 夹带的同族风险）。

**已在干净检出预演通过**（`/tmp/nt-verify-cherry`，HEAD `1eba114a0`，已清理）：

| 项 | 结果 |
|---|---|
| `git cherry-pick 9bf03942d` | **干净应用，无冲突**（auto-merging 成功，+186/-9） |
| `cargo test -p neotrix --lib rsi_exam` | **43 passed / 0 failed** |
| `cargo test -p neotrix --lib`（全量） | **13325 passed / 1 failed / 38 ignored** |

ⓘ **那 1 条失败不是本会话引入**，且用**同环境对照**证明（非推断）：
在**撤掉本会话 cherry-pick** 的干净 HEAD `1eba114a0` 上，
`l1_action::nt_act::nt_act_cleanup::scan_engine::tests::test_dedupe_parent_wins`
以**完全相同**的断言失败（`scan_engine.rs:278`，`left: 2, right: 1`），
与 `rsi_exam.rs` 无任何关系。
⇒ **下一窗口跑全量 lib 时会撞到它，别误判成自己改坏的。**

⇒ 待他窗 `rsi_exam` 重构落地后，一行即可：
`git cherry-pick 9bf03942d`

### 7.2 暂存与提交

- **主树 `0aa0f2715`**（6 文件 724 行）：`absorb-node → rea_smelt` 接线 + 测试 ·
  `nt_security_wiring.py --fail-on-stale` · 批次结论 · 交接 · `SKILL.md` +10 行经验
  （提交后 `git log -S "smelt_node_"` 自查归属；已确认仍为当前 HEAD 的祖先）
- **分支 `rsi-degenerate-guard` → `9bf03942d`**：退化守卫 +3 测试 + helper 注释
  （已锚定分支，worktree 按收工义务 `prune --force` 收掉，提交不会成孤儿）
- **本会话未改任何他人文件**；`rsi_exam.rs` 的未提交 WIP 全程未碰

### 7.3 仍未做（且不是本会话能做的）

- 主树**全量** lib 回归：被**他窗未完成的 `rsi_exam` 重构**编译红阻断
- 实际 cherry-pick 落地：同上（同文件并行编辑，公约「只报不碰」）


5. 本文件与 `SKILL.md` 改动是否现在提交（防 §4 那类事故重演）。


## 证据

- 落点：plugins/skills/external-absorption/SKILL.md:1
- 落点：docs/standards/NEOTRIX-STD-1.0.md:1
- 落点：neotrix-core/src/l1_action/nt_io/nt_io_inference/kv_cache_optimizer.rs:1
- 落点：plugins/scripts/security-wiring-baseline.txt:1
- 落点：plugins/skills/design/ui-direction/SKILL.md:1
- 落点：plugins/skills/design/ui-direction/scripts/build_explorer.py:1
- 参考 https://github.com/neo-trixs/NeoTrix
