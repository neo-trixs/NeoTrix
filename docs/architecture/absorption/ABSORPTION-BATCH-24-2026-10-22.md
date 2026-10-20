# 吸收批次 24（2026-10-22）：用户 47 行投喂 —— 38 行为 BATCH-22 原样复投，7 源首裁

> 用户输入：47 行裸 URL（默认走 URL-only 熔炼，NTS-B10）。
> 去重结论：**38 行 = `absorption-sources/batch22-2026-10-21/urls.txt` 逐字节相同**（`diff` 无输出）⇒ 不重做，指针见 §1；**本批实际新增 7 源**（另 1 源 `DietrichGebert/ponytail` 已在 BATCH-13 深吸收）。
> 战果：**1×B（提名）+ 6×C（对照/记录）**，0 跨层接线；台账三件套（`repos.csv` +6 · `LICENSES.md` 第八批表 · `.neotrix/absorption-audited.json` +7）；KB 7 节点。
> ⚠️ TODO 未写：`TODO.yml` 在 2026-10-22 10:28 仍被他窗修改（`git diff --stat` = 23 insertions / 9 deletions）⇒ 按「同文件不要两个窗口并行改」不落笔；B 提名条目全文见 §3.1 / §8-2，待该文件静默后由下一窗登记。
> 方法：零克隆（`raw.githubusercontent.com` + GitHub API 元数据 + `git ls-remote` 钉版；未 `git clone`）。
> 证据边界：README 与 LICENSE 全文或头段实读；未读实现体的地方标 **PROSE-ONLY**；星数为 2026-10-22 API 快照。

---

## §0 输入与去重

| 项 | 值 |
|---|---|
| 用户给出 | 47 行 |
| 唯一 URL | 45（重复 2：`JoasASantos/REA-Prompts` 行 5/35 · `MaryCache/imozuru` 行 23/39） |
| 与 BATCH-22 重合 | **38 行逐字节相同**（`diff` 实测空输出；BATCH-22 账见 `docs/architecture/absorption/ABSORPTION-BATCH-22-HARNESS-2026-10-21.md`） |
| 本批新增 | **7 源**：`ninetyhe-90/dsh-decision-review` · `celzero/rethink-app` · `ELY-Open-Source/ElyOffice` · `freestylefly/WeChatBridge` · `Innei/ryugi` · `blendi-remade/dioramas` · `MkThingsHQ/openfree-tools-dataset` |
| 已在册但非新增 | `DietrichGebert/ponytail`（BATCH-13 深吸收 Ladder，见 `ABSORPTION-BATCH-2026-10-13-NINE-SOURCES.md` §5；本仓 AGENTS.md「ponytail Ladder」即其落点） |

### §0.1 钉版与许可（本批 7 源，一手核实）

| 源 | 钉版（`git ls-remote` HEAD，2026-10-22） | 许可（raw 实读） | 元数据（GitHub API） |
|---|---|---|---|
| `ninetyhe-90/dsh-decision-review` | `81ba639b3fa8176e09d5eb5687d2c4489cdfe335` | **MIT**（`LICENSE` 1068 B，`Copyright (c) 2026 ninetyhe-90`） | 17★ · JavaScript · pushed `2026-10-22T02:03:28Z` · 未归档 |
| `celzero/rethink-app` | `36c4472af17fce54cf6cbf361f7cd52f6caedfaa` | **Apache-2.0**（`LICENSE` 11357 B 全文） | 5,687★ · Kotlin · pushed `2026-10-18T11:56:29Z` |
| `ELY-Open-Source/ElyOffice` | `9000a70cc1cd5544e484af6d01f8abdd13780b7b` | **MIT**（自有代码；`Cargo.toml` `license = "MIT"`）；**随包引擎另行许可**：MuPDF=AGPL-3.0 · LibreOffice=MPL-2.0 等 · Git=GPL-2.0（`docs/licenses.md` 实读） | 725★ · Rust · pushed `2026-10-21T20:49:02Z` |
| `freestylefly/WeChatBridge` | `b6303732924245811673c6d1a7f770b2567667e4` | **MIT**（`LICENSE` 1064 B，`Copyright (c) 2026 qzz0518`） | 1,560★ · Swift · pushed `2026-10-16T09:09:30Z` |
| `Innei/ryugi` | `e17f3616190d32433a1caf13faba6844ce8d41d0` | **MIT**（`LICENSE` 1120 B，含上游 `Copyright (c) 2025 Jesse Vincent` + `2026 Innei`；Superpowers v7.0.0 fork） | 13★ · TypeScript · pushed `2026-10-21T19:17:22Z` |
| `blendi-remade/dioramas` | `868539fb5b64a843071a2247d5d8bacb706a07b1` | **代码 MIT**；生成资产 **CC BY 4.0**（`ASSET-LICENSES.md` 实读，须署名）；第三方库另见 `THIRD_PARTY_NOTICES.md` | 419★ · JavaScript · pushed `2026-09-30T00:10:22Z` |
| `MkThingsHQ/openfree-tools-dataset` | `6a9fd5ec3fa2f25e50936501d3173834ee70f957` | **MIT 仅覆盖自动化代码与 README 模板**；⚠️ LICENSE 明文排除第三方项目内容/logo/导入的目录导语 ⇒ **内容按 NOASSERTION 处置**（GitHub API 亦报 `NOASSERTION`） | 0★ · JavaScript · pushed `2026-10-21T20:24:15Z` |

⛔ 记录纪律：`openfree` 的 GitHub API `spdx_id` 是 `NOASSERTION`，若按 README 徽标写成「MIT」即为低报实际条款（B10.4 记录真伪）⇒ 本表按「代码 MIT / 内容 NOASSERTION」两分记账。

---

## §1 复投声明（38 行不重做，附唯一理由）

**判据**：用户前 38 行与 BATCH-22 的输入文件**逐字节相同**（实测 `diff` 空输出），且 BATCH-22 已于 2026-10-21 完成全量四字段裁决（36 仓 + 1 文章；底稿 `absorption-sources/batch22-2026-10-21/subagent-{A,B,C,D}.md` 共 1,388 行）。同一输入隔日重跑不会产生新证据 ⇒ **不重复吸收、不重复登记**。

复投中需要单独点名的三件：

| 项 | 现状（2026-10-22 复核） |
|---|---|
| Facebook《Thin Orchestrator》 | 已在 BATCH-22 §3 判「强化 + 2 实缺口」，缺口已入 TODO：`thin-orchestrator-phase-template`（`TODO.yml:916`，仍 `pending`） |
| `AndreSzymanski15/ai-jailbreaks` | **仍 404**（GitHub API `Not Found`）；BATCH-22 判 BLOCKED，未建 KB 节点 —— 本次复核结论不变 |
| `enwjx/artex-ymh` | **仍 404**（同上）；结论不变 |

其余 35 行按 BATCH-22 的分类处理：9 个已深吸收、4 个已在 census、21 个当批首裁。其判定与待做项（D1–D10）以 BATCH-22 为准，本批不另立账。

---

## §2 七源四字段矩阵

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `ninetyhe-90/dsh-decision-review` | 第二模型**只复核不拍板**；`off/shadow/advisory` 三模式；`minConfidence/abstainBelow` 双阈值三出口；复核方**不见推理链**且无工具/网络/审批权限；失败不重试 | `GateDecision`（Allow/Escalate/Reject）+ `JudgePanel` 已在生产；`nt_jev` 单阈值 + margin 弃权；`nt_agent` 已有「只记录不改行为」影子层先例 | **B（提名）** | 增量 = 评审门三档模式 + 双阈值三出口 + 盲审；提名 `judge-gate-review-modes`（见 §8-2） |
| `celzero/rethink-app` | 防火墙按**谁在连接**而非连接五元组归因；策略以**上下文事件**为条件（亮屏/息屏、前台/后台、计费网络）；三模式 VPN/DNS/Firewall；按应用分流多上游 | `EgressPolicy::check(host, port)` 以目标为键；`Preset{Standard,Plan,FullAccess}` 以工具调用+风险为键；无「按主体归因」（我方 principal 只有 agent 自身） | **C（对照）** | 无（Android/Kotlin，主体模型不同） |
| `ELY-Open-Source/ElyOffice` | 离线优先桌面 Office 套件（Rust + GPUI）；自有代码 MIT、**随包引擎各自许可**；按应用出 `Resources/Licenses` + `rust-crates.txt`；发布带**钉版上游源码包 + 补丁**；版本化兼容矩阵与性能记录 | `nt_file_ability` 已覆盖 Office 6 格式（`office_oxide`，纯 Rust）＋ PDF/Excel 合并/模板；无「按发行物收集第三方许可」清单 | **C（对照）** | 无（引擎路线相反：原生 Rust vs LibreOfficeKit/MuPDF） |
| `freestylefly/WeChatBridge` | 宿主分享菜单入口（12 个原生入口）；Share Extension **沙盒内无网络权限**；不读微信库/不解密/不注入；场景提示词 + 技能中心按来源绑定；分批收集、本地记录、失败落剪贴板 | `nt_channel_wecom` 为渠道适配器（企微无拉取 API ⇒ 回调队列）；`nt_memory_resource_ingest` 为摄入面；SkillRegistry 已在服务端装载 | **C（对照）** | 无（macOS Swift 应用；我方入口是 API/渠道，不是 OS 分享菜单） |
| `Innei/ryugi` | Superpowers v7.0.0 fork 收束为单一工作流；产物三型（document/artboard/HTML test bench）＋本地产物库服务器；**判断台账跨压缩存活**；整支「一次新评审」；UI 变更**逐组人工 pass/reject**；落地默认 squash、**永不 merge commit**；worktree 只在冲突时开 | `nt_jev/audit.rs` 已是可重放决策记录（state hash + policy version）；`design/blind-eval` 有截图清单与判定文件；`real-window-probe` 有真窗取证；worktree 门已有 | **C（对照）** | 无（技能工作流层；本仓已有同源能力） |
| `blendi-remade/dioramas` | 三层：资产管线（文生图→图生 3D→优化，可续跑）· three.js 引擎（N8AO/泛光/AgX/体积光/平面反射）· 方法（brief→build→**固定机位截图电池**→美术复审） | 设计技能族＋`blind-eval`（R1–R3 清单/判定）＋`real-window-probe` 截图；无 3D 引擎、无固定滚停点截图电池 | **C（对照）** | 无（代码 MIT / 资产 CC BY 4.0，仅取方法） |
| `MkThingsHQ/openfree-tools-dataset` | 每日同步的开源 AI 工具目录：179 项目 / 80 子类 / 中英双语 / `data/dataset.json`（schemaVersion 2，~1.31 MB） | `repos.csv`（2,350 行 intake）＋`nt_absorption_enrich.py`（元数据补全）＋`nt_absorption_live.py`（存活检查） | **C（记录）** | 无（内容 NOASSERTION ⇒ 只能当发现索引，不可转载导语） |

---

## §3 逐源对照（含源内定位）

### 3.1 `dsh-decision-review` —— 复核是工具，不是决策者

- **输入边界**：工具入参 `question` / `primaryChoice` / `evidence` / `constraints` / `options`；请求体顶层只有 `{ model, state, questions }`。复核方**不接收**主模型推理链（README「为什么做这个插件」段）。
- **三模式**（配置表）：`off` 默认、不注册；`shadow` 只记录不回灌；`advisory` 返回结构化建议。
- **双阈值**：`minConfidence=0.75`（可采纳）· `abstainBelow=0.5`（弃权，不得高于前者）⇒ `ok` / `not_adoptable` / `abstained` 三出口。
- **失败语义**：失败码 15 项（`timeout` … `provider_error`），**失败不重试**，主模型按原判断继续（fail-open）。
- **权限隔离**：复核方不获得工具、文件、网络、审批权限；写操作/网络目标/工具白名单不进复核范围。
- **日志脱敏**：只记点位、状态、原因码、模型、HTTP 状态、请求 id、输入指纹、耗时；不记请求正文与原始错误。

我方对照（开码核实）：

- `crates/neotrix-gateway/src/gate.rs:1213` `GateDecision` / `:1222` `decide`：三出口 `Allow` / `Escalate` / `Reject`，机械检查（`GuardrailReport::evaluate`）压过 LLM 分数。
- 生产消费者：`neotrix-core/src/l5_cognition/nt_mind/nt_mind/meta_panel/engine.rs:101`（`JudgePanel::default_panel()` + `GateDecision::decide`）；红蓝对抗 `nt_panel_debate.rs:608` `deliberate` 的首个真实调用点 `l6_meta/coordination/nt_arch_rules.rs:405`。
- `neotrix-core/src/l5_cognition/nt_jev/gate.rs:37` 只有**单**阈值 `confidence_threshold`；`:171` 低于阈值 ⇒ `needs_review`；`:244` `abstain_if_contested` 是 **margin 口径**的弃权，不是「置信度带」。
- 影子模式先例：`crates/neotrix-neobot/src/nt_agent.rs:47` 影子层「不改变任何执行行为」、`:257` `timeout_policy` 只被日志消费 ⇒ 本仓已有「先测量再执行」的姿态，但**未用在评审门**。
- 盲审差异：`JudgeInput.trajectory`（`gate.rs:448`）被 `AnalyticPanelJudge` 读取（`gate.rs:709`）⇒ 评委看得到生产方轨迹；这与源「复核方只见问题＋预选＋证据＋约束」相反。⚠️ 这不是缺陷断言：当前 panel 的用途是**给候选打分**，轨迹 soundness 是合法信号；只在「独立复核决策」这个用途下才构成偏差。

**判定：B（提名）**。增量最小且可测：`ReviewMode{Off,Shadow,Advisory}` × `GateDecision`，加双阈值三出口；盲审作为第二候选点（需先确定用途）。无同会话接线 —— 因为「模式从哪读」尚无真装载点，只加字段会造新的零读点。

### 3.2 `rethink-app` —— 策略的键是「谁」，不是「连到哪」

- 防火墙按**发起连接的应用**归因：Android 10+ 用 `ConnectivityService` 查 owner；≤9 读 `procfs`（`/proc/net/tcp`、`/proc/net/udp`）。
- 条件化：亮屏/息屏、前台/后台、计费/非计费、应用商店分类、用户域名/IP 名单。
- 三模式：VPN（多 WireGuard 上游 + 按应用分流 SOCKS5/HTTP CONNECT）、DNS（DoH/ODoH/DoT/DNSCrypt）、Firewall。
- 供应链透明度：README 直接列出 Play/Izzy/Alpha 三个发行签名的 SHA-256。

我方对照：`neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/mod.rs:98` `EgressPolicy::check(&self, host, port)` —— 以**目标**为键，deny 压 allow（同文件注释记录 2026-09-27 的「白名单形同虚设」修复）；`crates/nt-neocode-rules/src/nt_neocode_permission.rs:35` `Preset{Standard,Plan,FullAccess}` —— 以工具调用与风险为键。二者都不回答「是哪个主体发起的」。

**判定：C**。差异点是策略键（主体归因 / 上下文事件），但我方 principal 是单一 agent，照搬会造无住户字段。发布签名摘要的做法可作发布清单参考（非本批动作）。

### 3.3 `ElyOffice` —— 离线优先 + 引擎许可分层

- 六个应用：ElyDoc/ElyTable/ElyShow（LibreOfficeKit）· ElyPDF（MuPDF + Tesseract）· ElyTree（Git）· ElyMark（markdown-rs/RaTeX/mermaid）。
- 构建从**钉版上游提交 + 补丁**开始（`scripts/fetch-references.sh`、`patches/libreoffice`、`patches/mupdf`），发布同时出「自有源码包」与「上游源码包」。
- 许可分层（`docs/licenses.md` 实读）：自有 MIT；ElyPDF 因 MuPDF AGPL-3.0 **整包按 AGPL 履行**；Doc/Table/Show 的 LibreOffice 仍 MPL-2.0 等；Git GPL-2.0；每应用 `Resources/Licenses/` 缺一份即打包失败。
- 兼容性/性能以 `docs/compatibility.md`、`docs/perf/` 版本化记录。

我方对照：`neotrix-core/src/l1_action/nt_file_ability.rs:4` 覆盖 DOCX/XLSX/PPTX/DOC/XLS/PPT（`office_oxide`，纯 Rust，`:247` 依赖 `office_oxide = "0.1"`）＋ `excel`/`merge`/`pdf`/`template_engine` 子模块；无「按发行物收集第三方许可」的清单，也无版本化兼容矩阵。

**判定：C**。两条差异：(a) 引擎路线相反（原生 Rust vs 打包 C++ 引擎）；(b) 发行物级许可清单与钉版源码包是可借的**记录形状**，但本仓当前无桌面发行物，接线无消费者。

### 3.4 `WeChatBridge` —— 零网络权限的入口

- 入口：微信「转发到其他应用」里的 **12 个原生入口**（Codex/Claude/豆包/千问/WorkBuddy/WeSight/DeepSeek Harness/Obsidian/文件夹/分批收集/剪贴板/自定义）。
- 隐私边界（README 实读）：只处理微信主动导出的 ZIP；不读微信数据库、不解密、不注入、不修改微信进程；**Share Extension 在 macOS 沙盒中运行且无网络权限**；屏幕录制只用于内存中识别聊天标题；辅助功能只用于激活目标应用与粘贴。
- 场景与技能：为不同群聊保存场景提示词与适用 Agent；技能中心给 Agent 装能力包（如读群里的链接/视频）。
- 批处理：>100 条时按批收集，浮条显示已收批次与首尾参考，收齐后一次发送；失败保留在剪贴板。

我方对照：`crates/neotrix-neobot/src/nt_channel_wecom/mod.rs:18` —— 企微**没有拉取 API**，`poll()` 实为回调队列；`neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_resource_ingest/mod.rs` 为摄入面；`neotrix-core/src/bin/nt_crystal_serve.rs:44` 已装载 `SkillRegistry`。

**判定：C**。「入口侧最小权限 + 场景/技能按来源绑定」是好形状，但落点是 macOS Swift 分享扩展；本仓没有对应宿主，强接只会造新平台壳。

### 3.5 `ryugi` —— 工作流收束，而非新能力

- 流程：brainstorming → artifacts（artboard/document/HTML test bench）→ 已批准 spec → executing-specs（逐任务 TDD + **判断台账**）→ **一次**整支新评审 → verifying-ui（真截图/录像与设计并排，逐组 pass/reject）→ 落地（squash 默认，**永不 merge commit**）。
- worktree 只在**会撞车**时开：他人未提交的文件、他 agent 正在探索的路径、lockfile/切分支/全仓改动。
- 安装覆盖 12 个 harness；本地产物库 `npx ryugi-artifacts`（读 `.ryugi/artifacts/`，带类型筛选/搜索/预览）。
- 来源：Superpowers v7.0.0 fork（MIT，`UPSTREAM.md` 记基线与移植方式）。

我方对照：`neotrix-core/src/l5_cognition/nt_jev/audit.rs:23` `JEV_POLICY_VERSION` / `:26` `state_hash_of` —— 可重放决策记录（置信度之外保留状态哈希、问题版本、策略版本、模型版本）；`plugins/skills/design/blind-eval/`（R1–R3 清单与判定文件）、`plugins/skills/dev-tools/real-window-probe/SKILL.md`（真窗取证配方）；worktree 双闸在 `plugins/scripts/ops/WORKTREE-GATE.md`。

**判定：C**。判断台账与 UI 复核在本仓**已有更硬的实现**（审计记录带策略版本；截图有清单与判定文件）；唯一缺的是「本地产物库 + 活 HTML 试验台」这种**可浏览产物层**，其价值取决于是否要长期沉淀设计产物 —— 当前无消费者，记入 §7 重评条件。

### 3.6 `dioramas` —— 固定机位截图电池

- 资产管线：Nano Banana 2（产品图）→ Meshy 7.1（图生 3D，60k–250k 三角面）→ `scripts/optimize.mjs`（meshopt + WebP，25 MB → 3–8 MB）；任务可续跑，prompt 全在 `assets/jobs/`。
- 引擎：three.js + N8AO、mip-chain bloom、AgX、grain、vignette、raymarched 体积光、平面反射 + roughness blur、Lenis + GSAP 滚动编排。
- 方法：每例从一页 brief 出发，由 agent 对着引擎实现，再用**无头 GPU 截图电池**（`scripts/review.mjs`）与美术复审迭代到「每个滚停点都是一帧构图」。
- 许可分层：代码 MIT；生成模型/图片 CC BY 4.0（须署名）；第三方库另见 notices。

我方对照：设计技能族（`plugins/skills/design/`）＋ `blind-eval`（截图清单/判定）+ `real-window-probe`（真窗截图与对账）。**无** 3D 引擎，也**无**固定滚停点截图电池。

**判定：C**。「固定机位/固定滚停点 + 逐帧构图判据」可移植到 UI 盲评（把「随便截一张」变成「同一组机位可比」），但本批无 UI 交付物，接线无消费者。

### 3.7 `openfree-tools-dataset` —— 目录数据源，不是代码源

- 形态：OpenFree 的每日公开快照；179 项目 / 80 子类 / 中英双语；机器可读 `data/dataset.json`（schemaVersion 2；实读 1,309,661 B；顶层 `source`、`categories[]`、项目条目）。
- 许可：`LICENSE` 明文「Applies to the automation code and README templates. Does not apply to third-party project content, logos, or imported catalog editorial text.」⇒ 代码 MIT、**内容 NOASSERTION**。
- 信号：0★（新仓），只能当**发现索引**，不能当质量证据。

我方对照：`docs/architecture/absorption-sources/repos.csv:1` 表头 `"repo","source","stars","language","boards"`（2,350 行）；`plugins/scripts/ops/nt_absorption_enrich.py:1` 负责 stars/license/archived/pushed_at/topics 补全（60 次/小时配额 + 缓存增量）；`nt_absorption_live.py:1` 负责「已吸收技术是否还活着」。

**判定：C（记录）**。它可作为 intake 的候选发现源，但内容许可禁止转载导语；若接入，只能取「仓库 URL + 事实元数据」，并保留 `NOASSERTION` 标记。

---

## §4 判定与动作汇总

| 判定 | 数量 | 源 | 动作 |
|---|---|---|---|
| **A（深吸收 + 接线）** | 0 | — | — |
| **B（提名）** | 1 | `dsh-decision-review` | 提名 `judge-gate-review-modes`（条目全文见 §3.1；⚠️ 未写 `TODO.yml`，原因见文首注） |
| **C（对照/记录）** | 6 | rethink-app · ElyOffice · WeChatBridge · ryugi · dioramas · openfree | 台账 + KB + 本档 §3；无接线义务 |
| **D（不可用）** | 0 | — | — |

**为什么不硬凑 A**：7 源里 6 个是「平台/宿主不同」（Android、macOS 分享扩展、GPUI 桌面、three.js 站点、目录数据），其机制在本仓**没有同构消费者**；唯一同构的 `dsh-decision-review` 落在已有 `GateDecision` 上，但「模式从哪读」尚无真装载点 ⇒ 按 R-P79 只提名、不造零读点。

---

## §5 落账

| 台账 | 动作 | 结果 |
|---|---|---|
| `docs/architecture/absorption-sources/repos.csv` | +6 行（`source=user-batch-2026-10-22-b24`，`boards=batch24-seven-source-delta`；`dioramas` 已有 census 行 ⇒ 不重复登记） | 见提交 |
| `docs/architecture/absorption-sources/LICENSES.md` | 新增「2026-10-22 追加（第八批：BATCH-24 七源）」 | 见该表 |
| `.neotrix/absorption-audited.json` | +7 条（`read_level=readme`，逐条 `read_evidence` + `took` + `landed`/`not_adopted_reason`） | 见 JSON |
| `TODO.yml` | **未改**（并发写保护：该文件 2026-10-22 10:28 仍有他窗 23+/9- 的未提交改动） | 条目全文备于 §8-2 |
| KB nodes | `neotrix-experience absorb-node --url …` ×7（**不带 `--apply-capability`**） | 7 inserted · 0 duplicated（节点 ID 见 §8-6） |

---

## §6 证据与引文

外部源（raw 全文或头段，HTTP 200；钉版见 §0.1）：

- https://raw.githubusercontent.com/ninetyhe-90/dsh-decision-review/main/README.md（配置表/协议/失败码/安全边界全文）
- https://raw.githubusercontent.com/ninetyhe-90/dsh-decision-review/main/LICENSE（MIT 全文）
- https://raw.githubusercontent.com/celzero/rethink-app/main/README.md（三模式/按应用归因/签名摘要）
- https://raw.githubusercontent.com/ELY-Open-Source/ElyOffice/main/docs/licenses.md（MuPDF AGPL-3.0 / LibreOffice MPL-2.0 / Git GPL-2.0）
- https://raw.githubusercontent.com/ELY-Open-Source/ElyOffice/main/Cargo.toml（`license = "MIT"`、`gpui-pre` 依赖）
- https://raw.githubusercontent.com/freestylefly/WeChatBridge/main/README.md（12 入口/沙盒无网络/隐私边界）
- https://raw.githubusercontent.com/Innei/ryugi/main/README.md（工作流/台账/verifying-ui/落地策略）
- https://raw.githubusercontent.com/Innei/ryugi/main/LICENSE（上游 Jesse Vincent + Innei）
- https://raw.githubusercontent.com/blendi-remade/dioramas/main/ASSET-LICENSES.md（CC BY 4.0 + 署名）
- https://raw.githubusercontent.com/MkThingsHQ/openfree-tools-dataset/main/LICENSE（MIT 仅代码/模板）
- https://raw.githubusercontent.com/MkThingsHQ/openfree-tools-dataset/main/data/dataset.json（1,309,661 B，schemaVersion 2）

我方落点（全部实存）：

- `crates/neotrix-gateway/src/gate.rs:1213`（`GateDecision`）· `:1222`（`decide`）· `:448`（`JudgeInput.trajectory`）· `:709`（`AnalyticPanelJudge` 读轨迹）
- `neotrix-core/src/l5_cognition/nt_mind/nt_mind/meta_panel/engine.rs:101`（`JudgePanel::default_panel()` 生产消费者）
- `neotrix-core/src/l5_cognition/nt_core_gate/nt_panel_debate.rs:608`（`deliberate`）· `neotrix-core/src/l6_meta/coordination/nt_arch_rules.rs:405`（首个生产调用点）
- `neotrix-core/src/l5_cognition/nt_jev/gate.rs:37`（单阈值）· `:171`（阈值应用）· `:244`（margin 弃权）
- `neotrix-core/src/l5_cognition/nt_jev/audit.rs:23`（策略版本）· `:26`（状态哈希）
- `crates/neotrix-neobot/src/nt_agent.rs:47`（影子层）· `:257`（`timeout_policy`）
- `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/mod.rs:98`（`EgressPolicy::check`）
- `crates/nt-neocode-rules/src/nt_neocode_permission.rs:35`（`Preset` 三档）
- `neotrix-core/src/l1_action/nt_file_ability.rs:4`（Office 6 格式）· `neotrix-core/Cargo.toml:247`（`office_oxide`）
- `crates/neotrix-neobot/src/nt_channel_wecom/mod.rs:18`（无拉取 API ⇒ 回调队列）
- `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_resource_ingest/mod.rs`（摄入面）
- `neotrix-core/src/bin/nt_crystal_serve.rs:44`（`SkillRegistry` 装载）
- `docs/architecture/absorption-sources/repos.csv:1`（intake 表头）· `plugins/scripts/ops/nt_absorption_enrich.py:1` · `plugins/scripts/ops/nt_absorption_live.py:1`
- `plugins/skills/design/blind-eval/R1-manifest.md` · `plugins/skills/dev-tools/real-window-probe/SKILL.md`

---

## §7 复跑入口

```sh
# 1) 本档证据门（引文完整性 + 落点文件存在性）
python3 plugins/scripts/ops/nt_absorption_evidence_gate.py

# 2) 吸收台账门（只登记真读过；read_evidence 必填）
python3 plugins/scripts/ops/nt_absorption_audit.py

# 3) 许可记录一致性
bash plugins/scripts/check-license.sh

# 4) 复投结论复核（应无输出 = 前 38 行逐字节相同）
diff docs/architecture/absorption/absorption-sources/batch22-2026-10-21/urls.txt \
     <(head -38 /path/to/user-batch24.txt)

# 5) 两源仍 404（应输出 Not Found）
curl -s https://api.github.com/repos/AndreSzymanski15/ai-jailbreaks | rg -n 'Not Found'
curl -s https://api.github.com/repos/enwjx/artex-ymh | rg -n 'Not Found'
```

---

## §8 未做 / 重评条件

1. **38 行复投不重做**：证据 = 逐字节相同 + BATCH-22 已全量裁决；若用户要求「复核而非重做」，按 BATCH-22 §4 的 D1–D10 逐条复跑即可，入口见其 §7。
2. **`dsh-decision-review` 三模式**：提名 `judge-gate-review-modes`（未写 `TODO.yml`，见文首注；待该文件静默后由下一窗登记）。重评触发 = 出现「新门需要灰度上线」的真实需求（届时先定模式装载点，再加类型）。条目全文（可直接贴入 `TODO.yml`）：
   ```yaml
   - id: judge-gate-review-modes
     title: "评审门缺三档运行模式（off/shadow/advisory）与双阈值三出口"
     status: pending
     priority: medium
     created: '2026-10-22'
     updated: '2026-10-22'
     evidence: "2026-10-22 吸收 BATCH-24（源 ninetyhe-90/dsh-decision-review，MIT，钉版 81ba639b…；BATCH-24 §3.1）：该复核工具默认 off（零调用）、shadow（只记录不回灌）、advisory（回传建议），且 minConfidence=0.75 / abstainBelow=0.5 形成 ok / not_adoptable / abstained 三出口；复核方不见推理链、无工具/网络/审批权限。我方开码核实：GateDecision 只有 Allow/Escalate/Reject（crates/neotrix-gateway/src/gate.rs:1213 / :1222；生产消费者 neotrix-core/src/l5_cognition/nt_mind/nt_mind/meta_panel/engine.rs:101）；nt_jev 只有单阈值 confidence_threshold（neotrix-core/src/l5_cognition/nt_jev/gate.rs:37 / :171）＋ margin 口径 abstain_if_contested（:244）；「只记录不改行为」影子层先例已有（crates/neotrix-neobot/src/nt_agent.rs:47 / :257）。完成定义：① GateDecision 增 ReviewMode{Off,Shadow,Advisory}：Shadow 只写审计不改 action，Advisory 不改 action 但把 verdict 附在结果里，Off 不建评审组 ② 双阈值三出口（adopt/keep/abstain）落为类型而非注释 ③ 生产接线点至少 meta_panel/engine.rs 一处 ④ 每档一条变异测试（改档 ⇒ action 变化可断言）⑤ 模式来源必须是真装载点，禁止只加字段无读点。"
   ```
3. **`ryugi` 本地产物库**：重评触发 = 设计/UI 产物需要长期沉淀并能被非 agent 浏览时；届时与 `plugins/skills/design/blind-eval` 合并考虑，不新建平行技能。
4. **`dioramas` 固定机位截图电池**：重评触发 = 有一次「同一页面多方案可比」的 UI 评审需求时；落点应是 `real-window-probe` 的取证配方扩展，不是新工具。
5. **`openfree` 作为 intake 发现源**：重评触发 = 需要外部候选池时；只取 URL + 事实元数据，内容标 `NOASSERTION`，不复述导语。
6. **KB 落账（已执行 2026-10-22）**：7 源全部 `inserted`、`0 duplicated`，节点类型 `external-absorption`（URL 候选节点），逐个核对存在性（`nodes.url` 计数 = 1）；BLOCKED 的 2 源不建节点（源不存在时建节点 = 给不存在的仓记账）。⛔ 刻意不加 `--apply-capability`：该开关对任意 URL 硬编码 `{"branch":"NT-ACT","capability":"self-forge"}` 四元组，对本批 7 源全是假映射（本批 6 判 C、1 判 B 提名，无一落到 `self-forge`），写进去等于制造零读点噪声。
   | source | node_id |
   |---|---|
   | `ninetyhe-90/dsh-decision-review` | `batch_1792636451_a77915f9b7992168` |
   | `celzero/rethink-app` | `batch_1792636451_d1671f2497f0e7f0` |
   | `ELY-Open-Source/ElyOffice` | `batch_1792636451_44be757bd67c70a3` |
   | `freestylefly/WeChatBridge` | `batch_1792636451_28a63c7a967d6f5f` |
   | `Innei/ryugi` | `batch_1792636451_5f5c5d071d941866` |
   | `blendi-remade/dioramas` | `batch_1792636451_b161c3e4d3dc224c` |
   | `MkThingsHQ/openfree-tools-dataset` | `batch_1792636451_71e19fe93a068914` |

---

## §9 采纳 / 否证 / 暂缓台账（本批实际产出）

本批共 7 项落点候选，按「是否有真生产读点」分三类：

| 项目 | 判定 | 产出（已落盘） | 证据（file:line） | 重评触发 |
|---|---|---|---|---|
| ElyOffice：钉版上游 + 本地补丁记录 | **采纳** | `plugins/scripts/check-license.sh` 新增 `pin_of`（钉版字段：commit/tag/revision/rev/version/钉版/版本）与 `patch_recorded`（`.patch`/`.diff` 存在时来源记录须体现）两检；`--selftest` 四态（有钉版/无钉版/补丁有记录/补丁无记录）全部 PASS；实跑 `clean` rc=0 | `plugins/scripts/check-license.sh:19,97,103,148-207,336-361` | 新增 vendored 树 |
| dioramas：固定机位多变体截图 | **采纳** | `plugins/skills/dev-tools/real-window-probe/SKILL.md` recipe 8：先 `./winlist` 取 bounds、同裁剪多变体 `screencapture -x -o -l <windowID>`、PIL 一致裁剪、差异落裁剪外则废组重拍；Failure Modes 新增一行 | `plugins/skills/dev-tools/real-window-probe/SKILL.md:114-140` + Failure Modes 新行 | 第一次「同一页面多方案可比」的 UI 评审需求 |
| dsh-decision-review：三模式 + 双阈值三出口 | **暂缓** | 零实现（未加 `ReviewMode`，未加二阈值）。取证：nt_jev `GateConfig` 单阈值 `confidence_threshold`（:37/:171），已有 `abstain_if_contested`（:244）单一 margin 口径；`route_choice` 的 margin 全是常量（0.25/0.45/0.50/0.85，`nt_crystal_task_fusion.rs:1285-1303`），中间档不可达；Noul 三档与现有 0.7 单阈值路由结果相同（都 HumanReview，`nt_jev/primitives.rs:48-49`）⇒ 双阈值在本仓当前无行为差异，加了 = 零读点，违反 R-P79。B 提名 `judge-gate-review-modes` 条目全文已备于 §8-2，待 `TODO.yml` 静默后由下一窗登记 | `nt_jev/gate.rs:37,171,244`；`nt_crystal_task_fusion.rs:1285-1303`；`nt_jev/primitives.rs:48-49` | 出现「新门需要灰度上线」的真实需求（届时先定模式装载点，再加类型） |
| rethink-app：按主体归因 | **否证** | 无实现。取证：本仓 egress `is_allowed(host, port)` 无生产调用（19 处 `is_allowed(` 命中全部属其他模块的 `Verdict::is_allowed`，`egress_types.rs:72` 零生产调用方）；主体归因已由 `AccessMode`/`allow_list` + `sender` 兜底（`nt_channel.rs:280-292`，`nt_channel_dispatch.rs:582`）⇒ 新增 egress 主体字段也会制造零读点，与本仓「主体只有 agent 自身」的模型不一致 | `nt_io_provider/common/egress_types.rs:72`；`nt_channel.rs:280-292`；`nt_channel_dispatch.rs:582` | 真出现多主体共享同一进程的生产场景 |
| WeChatBridge / ryugi / openfree | 无动作（已列重评条件于 §8-2~§8-5） | 见 §8 | 见 §8 | 见 §8-2~§8-5 |
