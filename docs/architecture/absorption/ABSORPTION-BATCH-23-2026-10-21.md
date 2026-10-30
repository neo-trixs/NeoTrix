# 吸收批次 23（2026-10-21）：判定优先的一次熔炼 —— 47+2 源、12 新源、1 处代码落地 + 6 条建议

- **方法**：`plugins/skills/external-absorption/SKILL.md` 的「URL-only 熔炼模式」（NTS-B10）
  —— 零 clone，raw/API 取源；许可只认 raw 正文；「化为已有」逐条**人工 grounding**（禁止凭关键词猜）。
- **取证纪律**：文档声称 ⇒ 必须开码核实那一行；否定断言用无截断枚举 + `rg -c` 计数；
  量化声明一律标 **CODE-ENFORCED / PROSE-ONLY**。
- **并行**：3 个子代理（批次22 断言复核 + 10 源接地矩阵 / raw 许可台账 / 零消费者靶子排名），
  主 agent 负责取源、判定、代码落地、落账与本报告。
- **底稿**：`docs/notes/batch-23/`（`subagent-A.md` 156 行 / `subagent-C.md` 183 行 /
  `licenses.tsv` 47 行 / `licenses-disagreements.md` 307 行 / `licenses-summary.md` 73 行 /
  `kb-nodes.json` / `build-kb-nodes.py` / `zero-consumer-head.txt`）。
- **产物**：KB 新增 **13 节点**（2 去重命中）· census 新增 **7 仓** · TODO 新增 **7 条**、退役 **1 条** ·
  代码落地 **1 处**（端点出网白名单守卫）+ **1 个门**（可自证见红）。

---

## 0. 一句话

> **这批 49 个源里，37 个是昨天（批次 22）已经熔炼过的，2 个仍 404，10 个与本仓能力面无关或已逐字吸收；**
> **真正新的机制只有 5 条，而本窗把时间花在了「判定」而不是「取源」上** ——
> 落地 1 处已有推荐（DIRECTION-RECOMMENDATIONS §1 的 SSRF 最小闭环），
> 并把其余 5 条新机制各自的**真实缺口位置**（file:line）钉进 TODO 与 KB 节点。

---

## 1. 输入、去重与分类

| 项 | 值 |
|---|---|
| 用户给出（首批） | 50 行 ⇒ **47 唯一**（`JoasASantos/REA-Prompts`、`pbakaus/impeccable`、Meta Thin Orchestrator 各重复一次） |
| 用户追加 | **4 条**（`headroomlabs-ai/headroom`、`browser-use/jev-ultrafast`、`CarterPerez-dev/Cybersecurity-Projects`、`zjunlp/SkillNet`、`SouravBeraAkaSpeed/xiryn`、`github.com/trending` 中的后 4 条为第二、三次追加） |
| **本批总源** | **53 唯一**（47 + 6：5 个仓 + 1 个 trending 页） |
| 其中 GitHub 仓 | 47（45 仓 + 2 文章/非仓） |
| 取源方式 | **零 clone**：`raw.githubusercontent.com` + `api.github.com`；`git clone` 零次 |
| 抓取结果 | 47 可达 · **2 仍 404**（`AndreSzymanski15/ai-jailbreaks`、`enwjx/artex-ymh` —— 批次 22 判 BLOCKED，本窗复检 api/raw/html 三路仍 404 ⇒ 维持 BLOCKED，**退役对应 TODO** `b22-blocked-sources-recheck`） |

### 与批次 22 的重叠（去重的真实形状）

| 类别 | 数 | 说明 |
|---|---|---|
| 批次 22 已熔炼（本窗复核） | 37 | 含 9 个已深吸收 + 2 个仍不可达 |
| **本批首次** | 10 | git-ai / leanrea / red-bean-qing-tuan / cloudflare-security-audit / nvx / kapitsa / nanoui / BitKindle / How-To-Secure-A-Linux-Server / MemCurrent 文章 |
| 追加的 2 条 | 2 | headroom（已深吸收但 KB 无节点 ⇒ 补节点）/ jev-ultrafast（首次） |

---

## 2. 许可核实（raw 正文实读，NTS-B10 主路径）

| 许可类 | 数 | 处置 |
|---|---|---|
| MIT | 25 | 可取机制 |
| Apache-2.0 | 9 | 可取机制 |
| CC0-1.0 / CDDL-1.0 / Elastic-2.0 / LGPL / AGPL / GPL | 各 1 | 只取设计（边界记录） |
| **CC-BY-SA-4.0** | 1 | `How-To-Secure-A-Linux-Server` —— copyleft ⇒ **只引条目名，不抄片段** |
| **专有**（Sourcegraph Enterprise License） | 1 | `sourcegraph-public-snapshot` —— 禁拷码 |
| 无 LICENSE 文件 | 1 | `JoasASantos/REA-Prompts` ⇒ 只取设计 |
| 不可达 | 2 | 记 BLOCKED，**不建节点**（给不存在的仓记条目 = 记录造假） |
| 文章（无 LICENSE） | 2 | Databricks MemCurrent ⇒ 只引论点、须署名 |

**发现的 8 处「raw ≠ API」**（API 的 `license.spdx_id` 不可单独当证据）：
`pandacode`（自定义 MIT+强制署名 ⇒ NOASSERTION）、`12-factor-agents`（文件头 CC-BY-SA-4.0，与 README 徽章不同）、
`git-ai`（`ee/` 目录另有条款）、`serena`（按组件分许可）、`graphify`（双许可）、`artex-global`（AGPL + 附加限制）等。
**0 处「徽章族」自相矛盾**（即 README 徽章与 raw 正文没有互相打脸的情况）。

---

## 3. 批次 22 断言复核（子代理开码核实，主 agent 抽验）

| # | 批次 22 断言 | 复核结论 |
|---|---|---|
| D1 | `nt_cas.rs` 文档称 SHA-256 实为 FNV-1a | **已修**（`nt_cas.rs:88` 真 `sha2::Sha256` + 回归） |
| D2 | `nt-locate/SKILL.md` 声称 AST 层与 `--no-ast` | **已修**（改三层真口径；脚本里 `rg "ast"` 退出码 1） |
| D3 | 脚本路径错 | **已修**（`plugins/scripts/ops/nt_locate.py`） |
| D4 | 技能契约执行率 7% | **已修**（同批 14:51 另窗：71/71 有 `tests/contract.json` + 门） |
| D5 | multi_agent 五模块零跨文件消费者 | **仍成立** |
| D6 | 路由缺 `unknown` 价态 | **仍成立**，但**路径漂移**（批次 22 写的 `gateway/routing/semantic_routing` **不存在**）；真实情况：价表层有 `None`（`pricing.rs:278/434`），但选路层**无声折叠** `selection.rs:46 .unwrap_or(0.01)` |
| D7 | 缺 scope 化隔离 | **仍成立**（`guard.rs:254` denylist 全局无作用域） |
| D8 | 编排器厚、无阶段模板 | **部分已修**：`nt_phase_template.rs:37` 已入 HEAD（15:16），但 `step_with_phase_template` **零调用**；`react_loop` 仍在 |
| D9 | `context_bundle` 零消费者 | **已修**（`nt_agent_exec.rs:1178` 接线） |
| D10 | 2 源不可达 | **仍成立**（本窗复检三路 404） |

> **元发现**：批次 22 的 file:line 有 4 处漂移（D8 漂 59/6/6、D7 漂 1）。
> ⇒ 再次印证本仓纪律：**文档里的行号是待验证的断言，不是事实**。

---

## 4. 本批 12 个新源的四字段矩阵（摘录；全量见底稿 A + KB 节点）

| Source | Pattern（机制） | NeoTrix 映射 | 判定 + 消费者 |
|---|---|---|---|
| `feder-cr/git-ai` MIT | 提案只在**将要落地的确切树**上 verify 通过才落 | `nt_core_approval.rs:148` `ActionFingerprint` + `nt_approval.rs:585` | **强化 + 缺口**：`approve_if_unchanged` **零生产消费**（7 命中全在同文件） |
| `MalganisWu/red-bean-qing-tuan` MIT | fencing/CAS checkpoint/requestId 幂等/**interrupt 屏障**/SSRF 每跳复核/rooted read | `event_driven_claim.rs:221`（陈旧认领拒）· `nt_http.rs:140`（逐跳复核，core 侧） | **强化 3 + 缺口 3**：审批不是屏障（`nt_loop_core.rs:378` continue）· neobot 抓取链不逐跳复核 · 无通用 CAS checkpoint |
| `cloudflare/security-audit-skill` MIT | 三档判定 · **验证者≠发现者** · 覆盖账本 · 无沙箱留 `needs_validation` | `plugins/skills/security-audit/`（**已逐字吸收**，`PROVENANCE.md:1-5`）· `evidence_ledger/mod.rs:345` 八态 · `coverage_ledger.rs:1-40` | **去重命中 ⇒ 不重复吸收**；唯一缺口=「验证者≠发现者」**无代码判据**（`verifier_id` 只记不比） |
| `browser-use/jev-ultrafast` MIT | 编号元素表 · 闭集操作（含 BLOCKED）· **模型输出永不成为 selector/坐标/命令/JS** · 目标复核 · DONE 需独立验证 | `nt_snapshot.rs:1/100/121/151`（EVO-04 步骤1-3，**源头即本仓**） | **强化 + 缺口**：零生产消费者；`resolve()` 只回显 id（文档所称「映回 selector 语义」**未实现**） |
| `Databricks《MemCurrent》` 文章 | episodic+derived · 会话开始注索引 · 离线 dreaming（合并/拆分/解冲突）· search+fetch 两级 · **记忆喂动作不是答案** | `experience_tree/mod.rs:1011 hub()`（**零消费者**）· `context_fs.rs:1-40`（无注入器）· `distiller.rs:96`（只合并） | **强化 3 + 缺口 3** |
| `aicodeking/leanrea` MIT | 1 份 SKILL.md 取代 207 个 MCP 工具定义 · 渐进披露 · 「每条断言标 seen/inferred/unknown」 | `skill_quality.rs:109-114 resident_tokens` · `progressive_disclosure/mod.rs:22-28` 工具预算 2/10/100 | **强化 + 缺口**：工具 schema 侧驻留 token 无计量；resident token 审计**无门消费者**（只 warn） |
| `nace-ai/kapitsa` Apache-2.0 | KFlash = 草稿候选**树**一次前向校验，**输出与普通解码逐 token 相同** | `speculative_decoding.rs:62-73`（线性链）`:170-184`（自陈「未接入」） | **缺口**：零消费者 + 无树层 |
| `microsoft/nvx` MIT | 硬件强制隔离 micro-VM 跑不可信负载 | `nt_shield_sandbox/device.rs:10-20`（Ish/Proot/Chroot）+ `docker.rs:188-197` | **缺口**：进程/容器级，**非 VM 级**（TODO `neobot-tool-exec-isolation` 已在账） |
| `justrach/nanoui` MIT | 无窗口可测视图 · `nui snapshot --script` 脚本化离屏快照 | `nt_shot_state.mjs:94-96/170-177/203-204`（headless + 真 click + PNG） | **强化**（Web UI 侧等价物在位）；原生 UI 侧无离屏快照 |
| `tombkeeper/BitKindle` MIT | 3,584 字节种子自举 C 编译器 + 代际**字节同一性**自证 | 无对应物 | **design-only**（与本仓能力面无关，强接只会造零读点） |
| `imthenachoman/How-To-Secure-A-Linux-Server` CC-BY-SA-4.0 | 主机加固清单 | `nt_shield/nt_security/*` | **design-only**（copyleft ⇒ 只引条目名） |
| `headroomlabs-ai/headroom` Apache-2.0 | 上下文压缩层（按类型压缩 + hash 可取回） | `gateway/nt_context_shrink.rs` + `ShrinkProvider`（**已接线**） | **强化**（补 KB 节点；5 条 headroom TODO 已在账） |

**量化声明全部标 PROSE-ONLY**：git-ai 的 50-agent 基准、leanrea 的「400.7k → 34.5k tokens」、
kapitsa 的 tok/s、MemCurrent 的 pass-rate（68.4% / 22.3%）——**没有一个能被上游源码证明**；
jev-ultrafast 的 README 自己就写了「三次重复、一个任务、一个浏览器配置，不是通用可靠性基准」。

### 4.1 后追加的 4 个源（第三、四次追加）

| Source | Pattern（机制） | NeoTrix 映射 | 判定 + 消费者 |
|---|---|---|---|
| `zjunlp/SkillNet` MIT | 技能全生命周期六操作（search/download/create/evaluate/analyze/route）+ 五维质量门（安全·完整·可执行·可维护·成本意识）+ `validate` 与 `--evaluate` 分离 + 「stars 是信号不是证明」 | `skill_quality.rs:8`「A5 五维技能质量评分 (SkillNet 语义)」· `skill_scan.rs:44`「A5 安全门 (SkillNet absorb, R-P79)」· `nt_skill_gym.rs:1`（Gym 基准） | **去重命中 ⇒ 已吸收**（2026-10-15 批次）。本窗**开码复核映射仍成立**（按「查重命中 ≠ 可跳过」纪律）；剩余缺口 Fabric task-Wiki 路由 / Gym 可执行基准已在路线图 |
| `SouravBeraAkaSpeed/xiryn` MIT | ① **每 agent 一台 Docker 里的 Linux 桌面**（后台跑不抢本机）② **加密金库 + OS 持钥 ⇒ agent 永远看不到明文** ③ `--local` 用 Ollama 本地模型当默认（prompt 不出本机）④ agent 之间互相交接 | 隔离：neobot 工具**在进程内执行**（TODO `neobot-tool-exec-isolation`）；金库：`Provider::read_key`（`nt_provider.rs:120` 起）**把明文交回调用方**；本地模型：`nt_llama.rs` + `LOCAL-LLAMA-2026-09-28.md`；交接：`multi_agent/{delegation,crew}` 零消费者 | **强化 2 + 缺口 2**：**金库模型差一级**（我方只保证「不落库」，不保证「运行期不可见」）⇒ 新登记 TODO `secret-vault-key-not-agent-visible` |
| `CarterPerez-dev/Cybersecurity-Projects` **AGPL-3.0** | 70 个安全项目按难度递进的学习目录（42/70 带完整源码）+ 认证路线图 | `nt_shield/nt_security/*` | **design-only**（学习目录不是可执行机制；AGPL ⇒ 禁抄码） |
| `https://github.com/trending` | —— | —— | **不可作为吸收源**：它是**逐时变化的动态榜页**，建节点即刻过期 ⇒ 与「记录必须与事实一致」冲突。仓内已有对应机制（`trendshift-census-*.json` + `repos.csv` 的 `source=trendshift` 列）⇒ **走既有 census 管线，不另建节点** |

---

## 5. 本窗同 session 落地（代码）

### 5.1 端点出网白名单守卫（SSRF 最小闭环）—— DIRECTION-RECOMMENDATIONS §1

> 该推荐 2026-10-21 已由用户按推荐采纳，原文写明「⛔ 实施受阻：网关/provider 目录正被别的窗口改」。
> 本窗改走**真正的写入口**：端点是在 `neotrix-neobot` 的 store 里登记的，守卫就落在那里 ——
> 既不碰他窗的网关目录，又让 CLI `provider add --base-url` / `dialog core pair --base-url` /
> 桌面端与 ACP 的 provider 登记**共用同一道闸**。

| 项 | 内容 |
|---|---|
| 新文件 | `crates/neotrix-neobot/src/nt_base_url_guard.rs`（纯函数 `classify_base_url`，无 IO） |
| 判据 | ① `https` 强制，`http` **只允许本机回环**；② 私网（10/8·172.16/12·192.168/16）、链路本地（169.254/16·fe80::/10，含云元数据接口）、CGNAT（100.64/10）、组播、未指定段**默认拒**；③ 显式白名单 `NEOBOT_BASE_URL_ALLOWLIST` 放行（自建内网模型的唯一合法口） |
| 接线 1 | `nt_provider.rs`：`Provider::validate_with_allowlist`（新）→ `validate()` 委托它；写入口 `upsert_provider` 必经 ⇒ **CLI / ACP / gateway / 配对四条写路同一道闸** |
| 接线 2 | `nt_core.rs::pair_core`：**探活之前**判（否则「拒绝」发生在一个已经发出的请求之后 ⇒ 守卫就晚了） |
| 门 | `plugins/scripts/ops/check-base-url-guard.py`：5 条接线判据 + `--selftest`（合成夹具：完整接线判绿 / 摘掉守卫调用判红于 G2 ⇒ **2/2 见红**） |
| 单测 | 14 条（含「逐段各测各的」与「非真空判据」：公网 https 放行 + 私网/元数据逐条拒 ⇒ 守卫不是全拒也不是空判） |

**诚实边界（写进模块文档，不当覆盖面）**：
1. **不解析 DNS** ⇒ 域名形式指向 `169.254.169.254` 仍能过（补法：在 HTTP 客户端层解析后复核）；
2. 私有段按**字面 IP** 判定；
3. 回环只放行 `127.0.0.1` / `::1` / `localhost`，`127.0.0.2` 起按私有段拒（推荐文里「127/8 需白名单」的口径差异，已在代码注释写明取舍）；
4. 白名单按**主机名精确匹配**（不含端口）。

**与本批上游的对应**：red-bean-qing-tuan（MIT）内置工具的默认安全面
「默认拒绝私网、回环、链路本地、组播、CGNAT 和未指定地址」——
本守卫在**端点登记**这一面实现了它；**抓取链每跳复核**那一面是另一条缺口（见 §6-R2）。

### 5.2 落账

| 落点 | 结果 |
|---|---|
| KB（`neotrix-experience absorb-node --apply-capability`） | **13 inserted / 2 duplicated**（`justrach/nanoui`、`CarterPerez-dev/Cybersecurity-Projects` 早已在库，URL 去重生效）· 13 mapped（四元组写入）· SQL 计数对账一致 ✔ |
| census `repos.csv` | 新增 **7 仓**（5 仓早已在册，正确跳过） |
| `TODO.yml` | 新增 **7 条**（含 file:line 证据与验收口径）· 退役 **1 条**（`b22-blocked-sources-recheck`，复检完成）· `nt_molt.py --check` **OK（95 条在账，0 违规）** |

---

## 6. 核心建议（按「这一轮消灭了几个零读点」排序）

> **本轮答案：1 个。** 端点登记的出网守卫从「零读点」变成「写路径必经」，
> 并**没有**新造零读点（守卫有生产调用方：4 条 provider 写路 + 配对探活）。
> 其余 6 条缺口**只记不接**（记进 TODO + KB 节点），理由逐条写在「触发条件」里。

| 序 | 建议 | 为什么现在 | 触发条件 / 成本 |
|---|---|---|---|
| **R1** | **把「审批」从逐调用闸升级为回合级屏障** | 本批三源（git-ai / cloudflare / red-bean-qing-tuan）**独立收敛**到同一原则：**提议不是裁决**。我方现状是「拒绝后 `continue` ⇒ 同轮兄弟 tool 照跑」（`nt_loop_core.rs:378`），审批语义与上游的 interrupt 屏障**正好相反** | 与 `approve-if-unchanged-zero-consumer` 一起做（成本中–大，改 agent loop 主控制流） |
| **R2** | **抓取链逐跳复核重定向** | 这是**当前唯一「现在就有绕过路径」**的洞：首跳合法、末跳落私网即可绕（`nt_web.rs` 的 ureq agent 未设 `.redirects(0)`，默认跟 5 跳）。core 侧已有可复用实现（`nt_http.rs:140 resolve_redirects_safely`），neobot 因循环依赖不能直接引 | ⛔ 本窗**未代改**（`nt_web.rs` 属他窗未提交 WIP，按文件归属约定）· 成本中 |
| **R3** | **执行点改走内容指纹复核** | git-ai 的机制我方已有**一半**（指纹算法 + `matches`），但 `approve_if_unchanged` **零生产消费** ⇒ 指纹是「只记不校」。⚠️ 子代理明确警告：**单改指纹是结构上不可能失败**（唯一调用点零外部调用方）⇒ 必须与 R1 同落，否则造一个「报 PASS 却永远不会红」的门 | 与 R1 同批做 · 成本中 |
| **R4** | **浏览器动作空间改成「表内下标」** | jev-ultrafast 的要点不是快，是**模型输出永不变成 selector/坐标/命令/JS**。我方 EVO-04 步骤1-3 的数据契约**已经写好**（源头就是 jev），却零消费者，且 `resolve()` 只回显 id ⇒ 动作空间仍以 CSS selector 为输入 | 先出清单再分批接（DIRECTION-RECOMMENDATIONS §5 的口径）· 成本中 |
| **R5** | **给记忆装上「索引注入 + 有用性」两件套** | MemCurrent 的中心难题不是「存」，是「**怎么量有没有用**」。我方 `hub()` 已建成但**零消费者**、`ExperienceEngine::new` **零构造点** ⇒ 「会话开始注入索引」是**文档上有、代码里没** | hub 接线 30-60 行；有用性计量需新回传通道（150+） |
| **R6** | **投机解码要么接线要么标 design-only** | 零消费者 + 只有线性链（无 kapitsa 的树层）。按本仓纪律「不许既不接线也不标」 | 成本中 |
| **R7** | **把「密钥在运行期对 agent 不可见」补上** | xiryn 把私密做成结构：**金库 + OS 持钥 ⇒ agent 只见密文**。我方只保证「key 不落库」（nvapi 事故复发门），**不保证运行期不可见** —— `Provider::read_key` 把明文交回调用方 | 与审批/出网守卫同族（都是「看起来安全，实际留一道口」）· 成本中–大 |

### 6.1 三条「不要做」的判断（避免把 49 个源变成 49 个零读点）

| 源 | 判 | 理由 |
|---|---|---|
| `tombkeeper/BitKindle`（3584 字节种子自举编译器） | **design-only** | 与本仓能力面无交集；强接只会造零读点 |
| `imthenachoman/How-To-Secure-A-Linux-Server` | **design-only** | CC-BY-SA-4.0 copyleft ⇒ 只引条目名不抄片段；且加固清单不构成可执行机制 |
| `nace-ai/kapitsa` / `microsoft/nvx` | **design-only（带触发条件）** | 树形投机解码 = 大件；micro-VM = 隔离层级差两级（本仓进程/容器级）⇒ 等真有「跑不可信代码」的产品需求再上 |

### 6.2 这批源给出的**总判断**

1. **吸收的边际收益在下降**：49 个源里 37 个是昨天熔炼过的，10 个与能力面无关或已逐字吸收，
   真正新的机制只有 5 条。⇒ **「判定优先于取源」在本批再次被证实**（批次 22 是 37 源 1 接线）。
2. **上游的新共识是同一条**：git-ai（提案须在确切工件上验证才落）、cloudflare（验证者≠发现者）、
   red-bean-qing-tuan（interrupt 是屏障）、jev-ultrafast（DONE 仍需独立验证）——
   **四个互不相干的仓都指向「自证不算数」**。我方在**审批**（R1/R3）、**证据账本**（验证者≠发现者）、
   **浏览器**（R4）三处都存在同一种缺口：**自观测被当成了裁决**。
   ⇒ **一条跨模块的通则建议**（不属任何单一源，故不进上面的编号表）：
   **凡「本进程自己观测到的」都不该单独构成「已验证 / 已完成 / 可落地」**。
   这是本批 49 源给出的**最有价值的一句话**，也是下一批吸收的**默认判据**。
3. **守卫的形状比守卫的数量重要**：本轮唯一落地的守卫是**纯函数 + 一个写入口 + 一个能红的门**，
   不是「在 5 个地方各加一个 if」⇒ 呼应推荐文 §1 的「⛔ 不散落成各处 if」。

---

### 6.3 本轮执行结果（2026-10-21 晚，按建议并行落地）

> 分区原则：**按文件分区**（共享工作树下按建议分区必然撞车），共享台账由主代理单写。
> 落地事实见 `docs/sessions/2026-10/handoff-batch23-r1-r7-execution-2026-10-21.md` §5。

| 建议 | 本轮结果 | 剩余缺口 |
|---|---|---|
| R1 审批回合级屏障 | **已落地**：一次拒绝后同回合兄弟 tool 不执行、不再审批，逐个补 Tool 占位消息保 API 配对（含测试） | 无 |
| R3 指纹复核接线 | **已落地**：执行点改走 `approve_if_unchanged`（复核「即将执行的那一份」），失败一律朝严格方向，错误只带指纹摘要（含测试） | 无 |
| R6 投机解码 | **已落地（按纪律标 design-only）**：模块文档写明理由/前置条件/成本/出处，入口标注零生产调用方；并标注 `RuntimeConfig.speculative_decoding` 是**死字段** | 无 |
| R2 逐跳重定向复核 | **部分落地**：neobot 的 provider 出口已关自动重定向并逐跳重判 `Location`（不带 Authorization）；**`nt_web.rs` 那一面留待他窗 WIP 收敛后接** | `nt_web.rs:63` `agent_for` |
| R4 浏览器表内下标 | **部分落地**：动作清单已出（逐条标本地判据覆盖度 + 批次）；`resolve()` 未知 id 改为明确 Err（原为回显） | 动作空间全面下标化（清单已分批） |
| R7 密钥运行期不可见 | **部分落地**：`SecretHandle` 脱敏（`Debug` 恒 `SecretHandle(***)`），明文只经显式消费接口取出 | 调用方在 core 的跨 crate 路径 + 「释放给执行进程而非对话面」 |
| R5 记忆索引注入 | **未落地（降级）**：四条硬因——定义文件与注册点均在他窗 WIP、`SessionStartHook` 类型不存在、neobot 无 core 依赖路径 | 见交接件 §4.2 的 5 步前置条件 |

**本轮的门与 CI 补强**（据非作者读证伪）：新增 **G4b** 判据（`INSERT OR IGNORE INTO providers` 也在守卫覆盖内，
且必须是字面回环常量）⇒ 门 6/6、`--selftest` 4/4 全见红；该门此前**未被任何 CI 消费**（「绿色≠有效」第三条缺失）
⇒ 已接入 `.github/workflows/ci.yml` 的 `security-wiring` job。

**本轮被证伪并已纠正的三处（本窗自身）**：交接件的 `git log -S` 证据行复现不出（裸串搜索会命中别窗文档的「提及」，
已改路径限定版）· 报告内部两套数字（§8 已改为 13/2/95）· 抽审命令口径错（会造假警报，已改无截断枚举 + 逐条归类）。

## 7. 证据与引文

> 纪律来源：2026-10-21 立规「吸收引文必须落在 `docs/architecture/absorption/` 的仓内文档」——
> 只留在 `docs/notes/` 的引文底稿在目录清理时会被误删且不可复原。
> 本段是本批的**引文级证据**：外部源（URL ＋ raw LICENSE ＋ 机制出处）→ 我方落点（file:line）。

### 7.1 落地与强化的五条机制（外部 → 我方落点）

| 外部源 | 引文（raw 实读） | 许可 | 我方落点（file:line） |
|---|---|---|---|
| `feder-cr/git-ai` | https://github.com/feder-cr/git-ai ・ https://raw.githubusercontent.com/feder-cr/git-ai/HEAD/LICENSE | MIT | 落点 `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs:211`（执行点改走 `approve_if_unchanged` ⇒ 提议须在确切工件上复核） |
| `MalganisWu/red-bean-qing-tuan` | https://github.com/MalganisWu/red-bean-qing-tuan ・ https://raw.githubusercontent.com/MalganisWu/red-bean-qing-tuan/HEAD/LICENSE | MIT | 落点 `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_core.rs:19`（回合级屏障常量）＋ 落点 `crates/neotrix-neobot/src/nt_base_url_guard.rs:226`（私网段默认拒） |
| `zjunlp/SkillNet` | https://github.com/zjunlp/SkillNet ・ https://raw.githubusercontent.com/zjunlp/SkillNet/HEAD/LICENSE | MIT | 落点 `neotrix-core/src/l5_cognition/nt_mind/nt_mind_skill_engine/skill_quality.rs:8`（五维质量门，SkillNet 语义）＋ 落点 `neotrix-core/src/l5_cognition/nt_mind/nt_mind_skill_engine/skill_scan.rs:44` |
| `SouravBeraAkaSpeed/xiryn` | https://github.com/SouravBeraAkaSpeed/xiryn ・ https://raw.githubusercontent.com/SouravBeraAkaSpeed/xiryn/HEAD/LICENSE | MIT | 落点 `crates/neotrix-neobot/src/nt_provider.rs:43`（`SecretHandle` 脱敏句柄）—— 上游「金库 + OS 持钥 ⇒ agent 只见密文」我方第一步 |
| `browser-use/jev-ultrafast` | https://github.com/browser-use/jev-ultrafast ・ https://raw.githubusercontent.com/browser-use/jev-ultrafast/HEAD/LICENSE | MIT | 落点 `neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/nt_snapshot.rs:63`（`resolve()` 未知 id 明确 Err）＋ 清单 `docs/architecture/BROWSER-ACTION-SPACE-INVENTORY-2026-10-21.md` |

### 7.2 逐跳重定向与出网守卫（本批落地 1 处 + 后续 2 处）

| 外部源 | 引文 | 许可 | 我方落点（file:line） |
|---|---|---|---|
| `MalganisWu/red-bean-qing-tuan`（每跳复核） | https://raw.githubusercontent.com/MalganisWu/red-bean-qing-tuan/HEAD/LICENSE | MIT | 落点 `crates/neotrix-neobot/src/nt_redirect_guard.rs:89`（`decide_redirect` ⇒ 每跳重过 `classify_base_url`）＋ 落点 `crates/neotrix-neobot/src/nt_http_engine.rs:1073`（关自动重定向） |
| `nace-ai/kapitsa`（树层投机解码） | https://github.com/nace-ai/kapitsa ・ https://raw.githubusercontent.com/nace-ai/kapitsa/main/LICENSE | **Apache-2.0**（raw 实读；任务书曾误写 MIT，已按 raw 更正） | 落点 `neotrix-core/src/l1_action/nt_io/nt_io_inference/speculative_decoding.rs:3`（design-only 标注 + 接线前置条件） |
| `CarterPerez-dev/Cybersecurity-Projects` | https://github.com/CarterPerez-dev/Cybersecurity-Projects ・ https://raw.githubusercontent.com/CarterPerez-dev/Cybersecurity-Projects/HEAD/LICENSE | **AGPL-3.0** ⇒ 只取设计 | 落点 `neotrix-core/src/l1_action/nt_io/nt_io_inference/speculative_decoding.rs:3`（同批 design-only 判定的对照） |

### 7.3 许可台账（47 行 raw 实读）

完整台账（含 raw 首 200 字、API 声明、是否一致、stars）在仓内吸收文档旁的
`docs/notes/batch-23/licenses.tsv`（**易被清理目录**）⇒ 按 2026-10-21 纪律，
**逐源结论已提升到本节与 §2**，其中三处「raw ≠ API」与一处专有许可（Sourcegraph Enterprise License）单列于 §2。

---

## 8. 明确未做（附触发条件）

> 本节已按 2026-10-21 晚的并行执行轮**重写**（原文把 R1/R3/R4/R6 列为未做，现已落地，见 §6.3）。

1. **抓取链逐跳复核的 `nt_web.rs` 那一面**（R2 剩余）—— ⛔ 该文件属他窗未提交 WIP，按文件归属约定未代改；
   下一窗的改法：把 `agent_for` 的 agent 关掉自动重定向，收到 3xx 取 `Location` 后复用
   `nt_base_url_guard::classify_base_url` 重判（`nt_http_engine.rs` 那一面已按此法落地，可照抄）。
2. **浏览器动作空间全面下标化**（R4 剩余）—— 清单已出（`docs/architecture/BROWSER-ACTION-SPACE-INVENTORY-2026-10-21.md`），
   按清单分批接；触发条件：清单里标「本地判据可完全覆盖」的动作类型优先。
3. **记忆索引注入 + 有用性计量**（R5）—— ⛔ 四条硬因（定义文件/注册点在他窗 WIP、`SessionStartHook` 类型不存在、
   neobot 无 core 依赖路径）⇒ 接线前置条件见交接件 §4.2。
4. **密钥在运行期对 agent 完全不可见**（R7 剩余）—— `SecretHandle` 脱敏已落地；
   剩余：跨 crate 调用方（`neotrix-core` 侧）与「明文只释放给执行进程、不进对话面/日志/回执」。
5. **DNS 解析后复核**（守卫的已知洞）—— 需在 HTTP 客户端层做，与 R2 同一层 ⇒ 建议与 R2 剩余面一起做。
6. **投机解码树层**（R6 的「接线」分支）—— 本轮按纪律**标 design-only**（不接线也不算欠账），
   触发条件：token/s 成为真实瓶颈且负载可预测（详见模块文档的接线前置条件）。
7. **两个 404 源**（`ai-jailbreaks`、`artex-ymh`）—— 维持 BLOCKED，不建节点。
8. **全量 lib / feature 门** —— 本窗只跑定向档（并发下全量构建会与他窗抢锁）；全量档留给锁窗口期。

---

## 9. 复跑入口

```sh
# 1) 出网白名单守卫单测（14 条）
cargo test -p neotrix-neobot --lib nt_base_url_guard -- --test-threads=1
# 2) 接线门（5 判据）
python3 plugins/scripts/ops/check-base-url-guard.py
# 3) 门自证（合成夹具，必须见红）
python3 plugins/scripts/ops/check-base-url-guard.py --selftest
# 4) 任务台账门
python3 plugins/scripts/ops/nt_molt.py --check
# 5) 许可台账复核（47 行 raw 实读）
column -t -s $'\t' docs/notes/batch-23/licenses.tsv | head -20
# 6) KB 落账对账
sqlite3 ~/.neotrix/knowledge.db "SELECT url, json_extract(metadata,'\$.absorbed_capability.branch')||'/'||json_extract(metadata,'\$.absorbed_capability.capability') FROM nodes WHERE json_extract(metadata,'\$.source')='user-batch-2026-10-21-b23';"
```

**本窗实测（2026-10-21）**：
`cargo check -p neotrix-neobot --lib` → **rc=0**（7m02s）；
`cargo test -p neotrix-neobot --lib nt_base_url_guard` → **14 passed / 0 failed**；
`check-base-url-guard.py` → **5/5**；`--selftest` → **2/2 见红**；
`nt_molt.py --check` → **OK（95 条，0 违规）**〔本批落账时刻的实测值；此后别窗新增条目，现为 97 条〕；
`absorb-node --apply-capability` → **13 inserted / 2 duplicated / 13 mapped**（第一批 11/1 + 第二批 2/1）。

**并发说明**：本窗两次撞到**他窗未提交 WIP**（`nt-core-capability-tree` 31→1 个编译错误、
`neotrix-neobot/nt_store/mod.rs` 29 个测试编译错误）⇒ 按文件归属约定**只报不碰**，
并用「同文件名归属核对」确认报错文件均非本窗改动集；本窗的定向单测在依赖修好后已实跑通过。

---

## 10. 零读点账（收工必答）

| 问 | 答 |
|---|---|
| 这一轮**消灭**了几个零读点？ | **1**（端点出网守卫：从「文档里有、无人在用」变成「4 条 provider 写路 + 配对探活必经」） |
| 这一轮**新增**了几个零读点？ | **0**（守卫有生产调用方；其余 7 条缺口一律只记不接） |
| KB 账 | +13 节点（2 去重命中）· census +7 仓 · TODO +7 / 退役 1 |
| 本轮最值钱的一句话 | **「凡本进程自己观测到的，都不该单独构成『已验证 / 已完成 / 可落地』」** —— 四个互不相干的上游仓独立收敛到同一条 |


## 证据

- 落点：plugins/skills/external-absorption/SKILL.md:1
- 落点：plugins/scripts/ops/nt_locate.py:1
- 落点：crates/neotrix-neobot/src/nt_base_url_guard.rs:1
- 落点：plugins/scripts/ops/check-base-url-guard.py:1
- 落点：docs/sessions/2026-10/handoff-batch23-r1-r7-execution-2026-10-21.md:1
- 落点：.github/workflows/ci.yml:1
- 参考 https://github.com/neo-trixs/NeoTrix
