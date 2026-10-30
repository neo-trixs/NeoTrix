# ABSORPTION-USER-BATCH-12-2026-10-19 —— 五源熔炼裁决（emil skills · 论文 2610.19264 · vercel design.md · Awesome-Robot-Use-Agent · Octop）

> 用户指令：吸收 `emilkowalski/skills` · `arXiv 2610.19264` · `vercel.com/design.md`（vercel-brand-guidelines）· `kairunwen/Awesome-Robot-Use-Agent` · `TencentCloud/Octop`。
> 战果：五源四字段裁决完成 —— **1×B（提名）+ 4×C（记录/对照）**，0 接线；台账三件套落账（repos.csv +3 · LICENSES.md「第六批」· PAPERS.md +1）；KB 5 节点（§6）。
> 协议：URL-only 熔炼（**零克隆**：raw/HTTPS 首证 + `git ls-remote` 钉版）；采集 = 两个并行子代理整编（A=emil+RUA / B=19264+Octop，只写 /tmp）+ 主代理 vercel 全文直取。
> 证据分级：README/SKILL.md/README 全文 + 仓内符号面 grep（「对照」列结论止于「文件/符号存在」；未读实现体。深吸收若启动须按 §0 钉版重新取源）。

## §0 钉版与许可（一手核实）

| 源 | 钉版（2026-10-19） | 许可 | 核实方式 / 备注 |
|---|---|---|---|
| emilkowalski/skills | `2d228630ba1446365f614a108cb8252f1feda202` | **MIT** | raw `LICENSE` 直读（HTTP 200）+ API `spdx_id` 双证；47,486★；已取 README + `emil-design-eng`/`review-animations`/`animation-performance`/`apple-design` 4 个 SKILL.md |
| arXiv 2610.19264 | `v1`（Subm. 2026-10-13） | **arXiv 默认非独占**（`licenses/nonexclusive-distrib/1.0`；⛔ **非 CC**） | abs 页 license 链接直取；⇒ **仅参考，禁整段转录**；⚠️ **利益声明**：扫描器为 Metano Labs 自建自评（无外部 ground truth）⇒ 比率皆为「自证量」 |
| vercel.com/design.md | 无版本制（活内容；抓取 2026-10-19） | Vercel 站点内容（skill 体；无 SPDX 声明） | ⇒ **仅参考**（⛔ 品牌资产/wordmark/logo 不可取用） |
| kairunwen/Awesome-Robot-Use-Agent | `caf2eecffc7c42a170e0ad5f967200257971a2df` | **MIT** | raw `LICENSE` 直读（HTTP 200）+ API 双证；164★；README 777 行 |
| TencentCloud/Octop | `dd9dce470844c25d59effb50615bb3c667ea25cd` | **MIT** | raw `LICENSE` 直读（HTTP 200）+ API 双证；10,036★；README v1.0.2 + `docs/expert-teams.md` + `AGENTS.md` |

## §1 emilkowalski/skills —— 设计/工程 agent 技能集（动画数值体系）

**它有什么**（47k★；"Agents don't have great taste"；`npx skills add emilkowalski/skills` 分发；README 列 15 技能，本批取 4 主件）：

- **emil-design-eng（主件，数值逐条）**：
  - 频率决策表：100+ 次/天（快捷键/命令面板）→ **"No animation. Ever."**；数十次/天 → 移除或大幅减弱；偶尔（modal/drawer/toast）→ 标准动画；罕见/首次 → 可加 delight。键盘触发动作**永不动画**（引 Raycast 无开合动画为最优）。
  - 缓动决策树：进入/退出→`ease-out`；屏内位移/形变→`ease-in-out`；hover/变色→`ease`；匀速（marquee/progress）→`linear`；默认→`ease-out`。⛔ **永不 `ease-in`**（延迟"用户盯得最紧的那一瞬"）。内置曲线 too weak ⇒ 自定义：`--ease-out: cubic-bezier(0.23, 1, 0.32, 1)`；`--ease-in-out: cubic-bezier(0.77, 0, 0.175, 1)`；`--ease-drawer: cubic-bezier(0.32, 0.72, 0, 1)`（Ionic）。
  - 时长表：按压 100–160ms；tooltip/小 popover 125–200ms；dropdown/select 150–250ms；modal/drawer 200–500ms；**UI 动画总则 <300ms**。
  - 弹簧：适用=拖拽动量/应"活"元件/可打断手势；二式=Apple 式 `{type:"spring", duration:0.5, bounce:0.2}` 与物理式 `{mass:1, stiffness:100, damping:10}`；bounce 保持 0.1–0.3，多数 UI 不加；关键优势=**打断保持速度**（keyframes 打断归零）。
  - 组件细节：按压 `scale(0.97)`（0.95–0.98）+ `transition: transform 160ms ease-out`；⛔ **永不从 `scale(0)` 入场**（"Nothing in the real world ... come out of nowhere"）→ `scale(0.95)+opacity:0`；popover 从触发器缩放（`transform-origin: var(--transform-origin)`，Base UI；modal 例外留 center）；tooltip 首个延时、后续即时（`[data-instant]`，125ms）；stagger 间隔 **30–80ms**；入口 `@starting-style`；`clip-path` 按住删除 = 按住 2s linear / 松手 200ms ease-out（"slow where the user is deciding, fast where the system is responding"）；手势 dismiss 判定 `velocity = |drag| / time > 0.11`。
  - 性能：只动 `transform`/`opacity`；⛔ CSS 变量可继承——勿更新父级变量驱动子元素 transform；Framer Motion `x/y/scale` 简写不硬件加速（歧视）；crossfade 加 `filter: blur(2px)`（**<20px**，Safari 昂贵）；`prefers-reduced-motion` = **"减弱非归零"**（留 opacity/color、去位移）；hover 用 `@media (hover:hover) and (pointer:fine)` 门控。文末自带 Review Checklist 表。
- **review-animations（评审技能）**：`disable-model-invocation: true`；姿态="Default to flagging; approval is earned, not assumed."；**十条不可协商标准** + **13 即报即停触发器**（`transition: all`、`scale(0)`、UI 上 `ease-in`、键盘动作动画、无理由 >300ms、popover origin:center、高频元素 keyframes、动 layout 属性、FM 简写、父级变量驱动、缺 reduced-motion、缺 hover 门控、对称 enter/exit、缺 stagger）+ 修复优先序 9 级（删除→减弱→修缓动→…→a11y）；强制输出 = 单张 `| Before | After | Why |` 表 + 分层 verdict + 显式 **Block/Approve**；findings 须带 `file:line`。
- **animation-performance（掉帧诊断）**：两大失败模式（"It's smooth on my machine." / "Sprinkling `will-change` and calling it fixed."）；帧预算 60fps=**16.7ms**、120Hz=**8ms**；三级成本表（composite-only / paint+composite / layout+paint+composite）；**降级替换表**（width/height/padding→`scale()`；top/left/margin→`translate()`；`box-shadow`→`filter: drop-shadow()`）；症状表 9 行 + 诊断 7 步；"CPU throttling models a slow CPU, not a weak GPU"（须真中端手机验证）。
- **apple-design（WWDC 流体交互 → Web 翻译）**："an interface feels alive when motion starts from the current on-screen value, inherits the user's velocity, projects momentum forward, and can be grabbed and reversed at any instant."；Pointer-down 即反馈；可打断性（"single most important principle"）= 从 presentation 值起动画、反向速度混合；弹簧二参 **damping**（默认 1.0；动量 ~0.8）与 **response**（秒）——Apple 出货值：移动 1.0/0.4、旋转 0.8/0.4、抽屉 0.8/0.3；速度交接 `relativeVelocity = gestureVelocity / (target − current)`；动量投射 `project(v, d) = (v/1000)·d/(1−d)`（d≈0.998）；边界 rubber-band 公式 `(overshoot·dim·0.55)/(dim+0.55·|overshoot|)`；材质 `backdrop-filter: blur(20px) saturate(180%)`（"Never stack a light translucent surface on another"）；三查询 = reduced-motion / reduced-transparency / contrast。

**对照（仓内接地 · 符号面）**：
- `plugins/skills/design/design-core/SKILL.md`（motion 模式：Framer Motion/CSS transitions 二选、fade-in/stagger/spring modal/drawer/skeleton/counter 模式清单、`@media (prefers-reduced-motion: reduce)` **强制**、反模式表含 "Motion without reduced-motion alternative"）
- `plugins/skills/design/ui-skill/SKILL.md`（5 模式含 motion + 7 类审计评分含 motion）
- `plugins/skills/SKILL-SPEC.md`（技能规范骨架；frontmatter `name`/`description`/别名）
⇒ **有「纪律壳」、无「数值骨」**：我们已声明 reduced-motion 与 "subtle and structural"，但**无**频率决策表/缓动决策树/时长表/弹簧参数/性能分级/评审触发清单。

**判定**：**B（提名：数值表注入 design-core motion 节）**。emil 核心资产 = 可机读的数值规则与即报即停清单（13 触发器 / Block-Approve / Symptom Table），与 design-core 的 motion 模式**互补而非重复**；`disable-model-invocation: true` 与「Initial Response → 规则 → Review Checklist」骨架可作 SKILL-SPEC 参考。⛔ 本轮**不改** design-core（活跃区：`design/previews/` 有他窗在改痕迹，同文件不并行改）。

**动作/落点**：登记台账（MIT）；KB 节点；提名入 §8-1（注入范围 + 复评条件）。

## §2 arXiv 2610.19264 —— Beyond Maliciousness（技能攻击面画像）

**它有什么**（v1 2026-10-13；cs.CR；Metano Labs / Purdue / VulNow；13 页）：

- **两阶段方法论**：①全束静态分析（读全 bundle）+ 依赖溯源 ②**无偏采样引爆**（选择不条件于任何先验 threat/risk 信号；沙盒执行记录进程/工具/网络/状态）③trace 由**与静态分析器不同的 judge 模型**评估（供应商/提示词/证据三重隔离）④分别记录 threat verdict / exposure score / capability / amplification（static 与 runtime 证据保持可区分）⑤人工二线抽审 410 条；判决升级自动、**降级一律人工**（防掩盖真阳）。
- **三量分轴**（刻意区隔）：threat = 恶意意图（malicious ≥0.70 / suspicious ≥0.50）；risk = 暴露严重度（0–10，四档）；**capability = 描述性**（"an action for which the bundle contains supporting evidence, irrespective of severity or intent"）——不贡献 threat 分。
- **实证数字**（6,309 listings；2,392 发布者；skillsmp 3,947 + ClawHub 2,362；2026-07-28~08-25）：静态推断 shell ≈ **50%**；fs read **35%**；fs write **31%**；network egress **31%**；credential access **13%**；**7/10 至少一项 elevated**（恰恰 = shell 下限性质："a shell is a general capability"）。组合型：credential+egress 双持 **397**；lethal trifecta **628**；exposure ≥7 分 1,621。运行时观测（单会话，**下界**）：file writing 2,571 / skill 互调 1,479 / shell 518 / credential reads 344 / outbound 286。
- **权限模型「接近惰性」**：pre-approve 效果 = **移除确认提示而非限制可达**（"It is a grant, not a restriction."）；6,061 条 frontmatter 可解析中仅 **770（12.7%）**有任何声明；词汇表**无法表达 credential/env**；**无人对照 bundle 校验**；770 声明者中 **59% 低估**（under-declared 457）/ 39% 高估 / 22% 一致；市场分化：ClawHub 声明率 17.7% ≈ skillsmp 9.9% 两倍，但低估率 **88% vs 31%** ⇒ "**Declaring often and declaring accurately come apart**"。方向规律：弥散类（shell/egress）被漏、具体类（fs read）被过度申请。
- **供应链**：2,871 条声明依赖中 **2,830（99%）至少一条未 pin**；75 条解析到 takeover-prone host ⇒ "a listing that is benign today becomes something else tomorrow without its author acting"。
- **顶层**：4,431 elevated capability / 3,089 risk（49.0%）/ 338 non-benign（5.4%）——"Capability is the common condition, exposure is frequent, and malicious intent is rare."；threat ⇒ risk 单向（1,306 benign 在 high/critical vs 315 flagged）；两阶段互不包含（both 978 / static-only 1,653 / detonation-only 708，两阶段同时看到的 <1/3）。triage 建议：**marketplace 边界不能依赖声明，须依赖 bundle 能做什么**（派生 capability profile + 绑定被检版本 + 评估方 attested，类比 in-toto；作者明言该系统本文未实现）。

**对照（仓内接地 · 符号面）**：`skill_registry.rs`/`skill_loader.rs`（加载+注册）、`l6_meta/coordination/nt_governance/skill_validator/`（`SkillValidator::validate` + `ValidationReport`/`ValidationFinding`——**结构验证**）、`nt_shield/shield_core/nt_shield_skill_router.rs`；neobot `nt_skills.rs` / `nt_secret_scan.rs`（密钥扫描）/ `nt_prompt_guard.rs` / `nt_policy.rs`。⇒ 有「结构验证 + 单点安全工具」；**无**「能力画像（capability ≠ intent）+ 无偏引爆 + 声明对账 + 组合门」。

**判定**：**C 强化（方法论级）+ 数字记录**。（本仓吸收管线就在持续摄入外部技能——本批即是。）可迁移四条：①**能力画像须带证据与不确定性**、绑定被检版本（"rest on what the bundle can do"）②**声明—事实对账**（59% 低估；"声明率 ≠ 声明准确率"）③**引爆采样不条件于先验信号**（unconditioned）④**组合门**（credential+egress / lethal trifecta，"small enough to read by hand"）。⚠️ **COI 随判**：所有比率 = 自建扫描器自证量（无外部 ground truth），引用须带此限定。与 R-GRAN「声明 ≠ 验证」同族。

**动作/落点**：PAPERS.md 登记；KB 节点；备忘 §8-2（复评条件 = 吸收管线引入 skill 安全扫描 / `skill_validator` 下轮迭代）。

## §3 vercel.com/design.md —— vercel-brand-guidelines（报告型站点设计规）

**它有什么**（Vercel 官方托管 skill 全文直取；"Design report websites like Vercel"）：

- **四遍法**：①Frame the reader's job（谁在什么上下文决定什么；最强可支撑答案；改变解读的 caveat）②Choose the composition（**先私下命名类别显而易见的构图，再拒绝它**；两种实质不同构图假设先比较；开场五型：结论型/对比型/趋势型/计算器型/无结论 brief 型）③Authoritative visual system④**Inspect and revise privately**（8 步自审序；"Do not expose an evaluation matrix unless asked"）。
- **优先级序**：事实/公式/单位/隐私第一 → 宿主框架第二 → 读者问题与证据第三 → 品牌第四。
- **双速阅读**：executive path（标题/关键值/结论可复述）+ audit path（精确表/假设/方法/caveat/sources 留档）；"**One evidence home per claim**"（同一答案不得在多个等高位置复述）。
- **构图纪律**：squint test / text-mask test（模糊文字后层级仍可读）；视觉变量映射表（量级→位置或长度；时间→水平序；构成→比例；阈值→边界距离；流程→连接与序列）；每个产物须有**一个属于自己的证据组织动作**；"Create presence through commitment, not additional effects"。
- **Skill 工程**：公开 CSS 只作为 **公共 API**（类名清单 + `--vbg-*` token 家族白名单）——"do not read the stylesheet implementation into context"；页面自建类不得触碰发布类；"Treat only the listed names as the public API"。
- **反 AI-slop 清单**（20+ 条）：禁全大写 eyebrow/kicker、em dash、渐变/glow/blob/glass、卡片套卡片、任意图标块、过小灰字、narrow-table-in-wide-section、装饰性图表、重复的推荐/总结章节、"Authoring-process narration" 等；且明确 "Do not compensate ... by producing a sterile anti-design template"（restraint ≠ 空白）。
- **表格/计算器/动效**：表格全宽、列头与单元格对齐一致（数值列右对齐含表头）、行分组、默认过滤须声明且中立；计算器 = 单一规范 state model、原子更新、保留无效输入与最后有效结果；动效默认静止（只解释状态变化），禁 marquee/模拟输入光标/装饰性脉冲。
- **a11y/responsive**：WCAG AA、skip link、reduced-motion、min-width:0 重排优先于缩小。

**对照（仓内接地 · 符号面）**：本仓 des 家族（`design/design-core`、`design/ui-skill`、`design/ui-direction` + `SKILL-SPEC.md`）；`ABSORPTION-UI-GENERATIVE-2026-10-19.md` 批已建「token 两层（Primitive→Semantic）/Anti-Slop」对照先例（见该文 §2 UI Pattern 对账）。⇒ 结构同族（我们 token 体系 vs `--vbg-*` 公共 token API）；vercel 的差异化 = **skill 输出即公共 API 的纪律**（白名单类名 + 禁读实现 + 页面类不可触发布类）。

**判定**：**C 记录（对照级）**。三项参考：①**「skill = 公共 API」纪律**（类名/token 家族白名单 + 实现不进上下文）——对照我们 SKILL-SPEC 的资源引用方式；②**双速阅读**（executive/audit path）——对照 ppt-design/doc 类技能叙事分层；③**反 slop 交叉校验清单**——与 des 家族 anti-slop 纪律同族，可作未来交叉校验。⛔ 品牌资产（wordmark/triangle/logo）不可取用；无 SPDX ⇒ 仅参考、不抄码。

**动作/落点**：登记（仅参考）；KB 节点；备忘 §8-3。

## §4 kairunwen/Awesome-Robot-Use-Agent —— 机器人使用 agent 全景列表

**它有什么**（MIT；164★；README 777 行）：

- **定义原句**："A robot-use agent is an AI system that reasons about user-specified goals, plans actions, and acts in the physical world by using robots as tools through available skills and perception/control interfaces."（≈ Computer-Use Agent 的物理世界版）。
- **分类法**：Articles（标类型+日期+机构）· Papers（**按贡献分组**：Surveys 5 / Methods & Frameworks ~94，含 embodied-harnesses / planning-and-code-as-policies / execution-feedback 三锚点组 / Datasets / Benchmarks ~8）· Projects→OSS 三子类（Systems & Frameworks ~14 / Environment & Sandbox ~14 / Tools & Utilities ~29）· Social Demos（真机+仿真，**附 Evaluation/Failure/Recovery 标签与评分**，如 "46/100 vs 12/100"）· Datasets 表 · Benchmarks 表 ~31（含 Live leaderboard）· Learning Resources。
- **代表条目**：SayCan / Code as Policies / Inner Monologue / ProgPrompt / VoxPoser / Eureka / ReKep / RoboCat（自改进）/ ENPIRE（真机自改进）/ **RoboHarness**（"A Simple Harness Outperforms VLA"）/ CarryOn（dual-loop）/ EmbodiedSWE（long-horizon）/ RoboQuest / LIBERO-Agent / ALFWorld 等。
- **harness 词族**（Harness² / HarnessPAI / PhysicalRSI…）与 code-as-policy 群 = 机器人域对 agent-harness/自演化模式的映射。

**对照（仓内接地 · 符号面）**：仓内**无机器人域**（`rg -il 'robot'` 命中均 robots.txt（`nt_politeness.rs`）/词汇假阳性）；相关者为跨域同构——harness / code-as-policy / 自演化与 l6 能力网主题。

**判定**：**C 记录（跨域参考）**。价值 = ①**组织法参考**（Papers 按贡献分组 + 证据标签 + 条目四元组「名字/角色/接口/证据」——与其自设 Contributing 规则同旨）②harness 词族观察窗。⚠️ **引用纪律**：列表条目为**二手转述**，引用时须回溯原始源（不把列表转述当首证）。

**动作/落点**：登记台账；KB 节点。

## §5 TencentCloud/Octop —— 自托管多用户多智能体助理

**它有什么**（MIT；10,036★；Python 3.12+ / FastAPI + React 18；数据全在 `~/.octop/`）：

- **AgentTeams（Beta）**：团队 = `agents.kind="team"` 的特殊专家；**`team_id` = 主持人 `agent_id`**；成员编制**只写主持人工作区 `.octop/manifest.json`**（无成员表）；创建需 ≥2 成员；**"主持人只调度"**（专业工作一律异步派给成员；一轮可并行 `dispatch`）；用户新消息**一律先到主持人**；`@` 只提示优先；成员结束回叫主持人、主持人总结并判断收工；harness 新增 `peer_invoke_mode: "sync" | "async" | "both"`。
- **房间与并发**：房间 ID = 主持人 `thread_id`；成员 checkpoint = `主thread~成员id`；流式帧带说话人；IM 通道**只绑主持人**（强制 `response_mode=stream`）；inbox **按 callee 并发**（同一成员串行/不同成员并行）；`TeamJobTracker` 按 `job_id` 幂等；**重启丢在途**（in-process tracker 非持久）。非目标（第一版）：团队分享/嵌套团队/自动拉起/共享团队工作区。
- **最小权能实例**：主持人权能**只有**成员相关工具（`agent_list` + 异步 `ask_agent` + 记忆/时间）——**不挂文件系统/浏览器/搜索/MCP/技能/插件**；启动 `init_workspace=False`（不拷贝内置 skills/subagent）；任务改写纪律（"先消化再改写"，禁原样转发）。
- **工具批准/护栏**：JWT 多用户隔离 + 工具批准 + shell 命令 allow/deny 规则（`~/.octop/security/tool_guard/`）+ PII 脱敏（"sensitive data is redacted before it leaves the workspace"）；ACP 外派**亦带 permission gates**。
- **Memory**：便携（随 workspace 迁移）+ 分层召回 + 全文搜索；per-agent workspace；团队场景"各写各的工作区、团队准则只在主持人侧"；后端分叉（PostgreSQL 控制面 / per-agent schema 或 sqlite 文件记忆）；维护命令 `octop memory slim`。
- **ACP 双向**：入 = `octop acp --agent main` 起 **stdio ACP server**（供 Zed/OpenCode 等接入）；出 = Dashboard 配置 runners（OpenCode / CodeBuddy / Claude Code / Codex），按 agent 启用 `acp_runner` 在聊天派工；依赖 `agent-client-protocol`。
- **单进程 restart-safe**："routes every surface — Web UI, IM, and cron — through one in-process `HarnessProcessor`"；"entire state is rebuilt from the control-plane database on boot"；装配树 OctopServer → DatabasePool → SharedServices → ExpertCatalog → UserManager → HarnessAgentManager（per user）→ AgentRuntime（per agent）；SQLite WAL 默认 / PostgreSQL 可选（同 schema；编号迁移 SQL 对）；`octop update` 保留 database/workspaces/secrets。

**对照（仓内接地 · 符号面）**：neobot crate 满谱系 —— `nt_acp.rs`（**ACP 已实现**）、`nt_agent.rs`/`nt_agent_home.rs`、`nt_channel*`（telegram/wecom 等）、`nt_capability_hub.rs`/`nt_capability_market.rs`/`nt_capability_registry.rs`、`nt_policy.rs`、`nt_prompt_guard.rs`、`nt_secret_scan.rs`、`nt_review.rs`、`nt_run_trace.rs`、`nt_budget.rs`、`nt_cancel.rs`、`nt_stale_guard.rs`、`nt_workspace.rs`；core 侧 `nt_agents_guard.rs`、`nt_approval.rs`。

**判定**：**C 强化对照**。四条对照点：①**团队 = 特殊 agent**（编制挂主持人、`kind` 门、无成员表）——对照我方 agent/专家模型；②**主持人最小权能**（"只调度"的权能裁剪实例）——对照 `nt_agents_guard` 权限裁剪；③**单进程 restart-safe**（boot 从控制面 DB 重建全部状态）——对照 neobot store 设计；④**ACP 双向 + 外派权限门**——**我们已有 `nt_acp.rs`**（对应关系确认，精确功能差异未读实现体）。⛔ 纪律：重启丢在途等非目标记录在案。

**动作/落点**：登记（MIT）；KB 节点；备忘 §8-4（复评条件 = neobot 团队/ACP 外派迭代时逐条对账）。

## §6 落账与钩子

- **台账三件套**：`repos.csv`（emil/RUA/Octop +3 行；星数 GitHub API 实测 47486/164/10036）、`LICENSES.md`（「2026-10-19 追加（第六批）」表）、`PAPERS.md`（`2610.19264` 条目）。**已落**。
- **KB（nodes）**：5 节点 payload 备于 `/tmp/nodes_batch12_2026-10-19.json`（node_type=repository×3 + article×2；judgment=B×1/C×4；doc=本文件）。**实写完成（2026-10-19，固定态 bin sha256 `d6a2364e…`，三段式）**：dry-run `4 would_insert + 1 dup` → 实跑 **4 inserted / 1 duplicated**（命中既有节点 `batch_1792382491_ba1cb824690a9264`＝emil，他窗更早写入；URL 去重裁决，属预期内含，并顺带实证实跑去重路径；收据 `smelt_node_1792406271_4`，written=4, conf=0.53）→ 复跑 dry-run `0 would_insert / 5 would_duplicate`（忠实镜像闭环）。
- **R-P79 四元组**：五源均完成 原语→对照→判定→动作；**1×B（提名，复评条件 §8-1）+ 4×C** ⇒ 无接线义务。
- **TODO 新录**：无（未达立项线；备忘 §8）。
- **复访标记**（2026-10-19 晚外审回填）：`TencentCloud/Octop` 检出前批痕迹 —— `repos.csv` **L540**（2026-10-06 行，旧标签 `MIT-DESIGN-ONLY`，7029★）⇒ 本批 §5 深读后升 `#analyzed`（10036★），两行并存＝台账史；emil 前迹已记（KB 既有节点 `batch_1792382491_ba1cb824690a9264` + batch-10 §2.2 提名）。
- **子代理痕迹**：两整编子代理只写 `/tmp`（`b12_src_digest_A.md` / `b12_src_digest_B.md`），未碰仓库（自述 git status 中 M 项均他窗既有 WIP，复核过）。

## §7 方法论注记

- 本批首次采用「**两路并行子代理整编 + 主代理仓内接地判定**」形态：子代理只写 /tmp（零仓库污染），主代理独立复核钉版（`git ls-remote`）/许可（raw 直读）/星数（API 实测），不采信子代理的路径即定论。
- **利益冲突必采**：2610.19264 的比率全部是扫描器自建自评产物（无外部 ground truth）⇒ 数字入档但标注「自证量」，判定随 COI 限定。
- **许可必到「许可形态」粒度**：2610.19264 = arXiv 默认非独占（**≠ CC0**）⇒ 仅参考、禁整段转录（同批复核 2610.16838 = `zero-1.0` **CC0** ✓）。
- vercel design.md 为**活内容**（无版本制）：钉版栏记「抓取日 2026-10-19」，深吸收启动时须重取。

## §8 未达立项线备忘（重评条件）

1. **emil 数值表注入 design-core motion 节**：频率表 / 缓动决策树（含 ⛔ ease-in）/ 时长表 / 弹簧参数 / GPU 降级替换表 / 13 即报即停触发器 / review 输出格式（Before-After-Why 表 + Block/Approve）——**2026-10-19 跟进轮已注入 ✅**（`plugins/skills/design/design-core/SKILL.md` Step 4；注入前活跃判定 = design 目录近 30min 零改动 + `git status` 零 WIP；commit `bfbe6c6e4`）。余项（README 另 11 技能未逐件取源 / 15→9 全量映射表）归 TODO `motion-taste-merge` 跟踪。
2. **2610.19264 四模式**（能力画像带证据 / 声明—事实对账 / 无偏引爆 / 组合门）——重评条件：吸收管线引入 skill 安全扫描或 `skill_validator` 迭代。
3. **vercel 三参考**（skill=公共 API 纪律 / 双速阅读 / 反 slop 交叉校验清单）——重评条件：SKILL-SPEC 或 ppt-design 迭代。
4. **Octop 四对照**（团队=特殊 agent / 主持人最小权能 / 单进程重建 / ACP 双向）——重评条件：neobot 团队或 ACP 外派迭代时逐条对账。


## 证据

- 落点：plugins/skills/design/design-core/SKILL.md:1
- 落点：plugins/skills/design/ui-skill/SKILL.md:1
- 落点：plugins/skills/SKILL-SPEC.md:1
- 参考 https://github.com/neo-trixs/NeoTrix
