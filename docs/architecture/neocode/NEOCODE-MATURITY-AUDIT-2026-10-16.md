# neocode 完整成熟度审计（2026-10-16）

> 方法：source-comparison 对比矩阵＋全仓 grep 实证（无截断）。
> 数字均为快照：`rules 413 lib`（今测）、`tui_app 34`（今测，含 doom＋双 mouse）、
> `bin 49`／`dialogue 34`／`crystal 28`／`skill_loader 33`（2026-10-16 台账值）。
> 评分 1–5：1 缺位／2 展示级／3 可用（有缺口）／4 强／5 对标领先。

---

> ## ⛔ 勘误（2026-10-20 12:1x–14:2x，代码面复核；**原判全部保留**）
>
> 本审计的**快照日是 2026-10-16**；下列单元格已被后续提交关闭，**勿再当缺口开工**。
> 复核正典：`docs/architecture/neocode/NEOCODE-MATURITY-REFRESH-2026-10-20.md`（今日 ≈4.0/5）；
> 开放项的逐条裁决：`docs/architecture/misc/governance/ADJUDICATION-2026-10-20.md`。
>
> | 本审计位置 | 原文说法 | 今日事实 |
> |---|---|---|
> | §1 D1／D6 缺口列 | 「session-TTL **跨进程宿主**」缺 | ✅ 已落 `ab0b3ebdb`（`nt_dialogue_tui.rs` 的 `ApprovalFile`/`sweep_approved`/`with_approval_file`，测试含跨进程用例） |
> | §1 D2 缺口列 | 「崩溃终态记录无」 | ✅ 已落 `bdce2feed`＋`2f973795d` |
> | §1 D4 缺口列 | 「F8 占位（LaTeX→Unicode，defer）」 | ✅ 已落 `b72b45d96`＋`139b334c6`（占位退役） |
> | §2 对标矩阵「差」列 | 仍列 P0-3／P1-1／P1-2／P1-3／P2-doom 为缺口 | 五项均已关（见本审计 §0 落账表：P0-3 `04ffce277`、P1-1 `bf87103e7`、P1-2 `518b5b6ea`/`3ceae0614`、P1-3 `d436c74f3`、doom `0ed8d05e3`）⇒ **§2 是 10-16 快照** |
> | §3 P2 段 | 「doom 促触发」「T4-2 真机五格未做」「其余 DESIGN 未开码」 | doom ✅ `0ed8d05e3`；T4-2 ✅（TTY 矩阵 10-16）；B11/崩溃终态 ✅（§0 落账） |
> | §1 D1 缺口列 | 「模型评审员」 | 仍 open（trade 窗已记，不判劣）——**这一条未过期** |
> | §1 D4／D7 缺口列 | Sixel 编码器／daemon／消息分支 | **仍 open**（Sixel 仅探测；域内零 daemon；fork 不建）⇒ 已由裁决书 N1/N2/F6 裁「不做/维持 defer」 |


## 0. 核心结论（一句话）

**neocode 综合 3.7／5（2026-10-16 深夜连补后；审计时 3.0）：门控与路由层强，
执行面 display-only 缺口已关大半。**
主导缺陷模式只有一条：**判对了、显示了、没执行**（backend 判对但零发射、
requirements 照显不强制、keymap 照显未进输入环、doom 只观测不中断）。
补齐顺序即本报告 P0→P3；P0 两项关闭后可达 3.8。

落账（2026-10-16 夜，提交号见行）：

| 项 | 状态 | 提交 |
|---|---|---|
| P0-3 熔断＋预算＋用量 | ✅ 关 | `04ffce277`（rules breaker＋drive 轮出口＋BreakerTripped＋park 保连击，三探针红） |
| P0-2 交互问 | ✅ 关（切片） | `b28696b3d`（TTY 当面 y/N＋note，非 TTY 沿旧路） |
| P0-2b Ask TTL | ✅ 关（进程内宿主） | TTL 15min＋清扫／记录双接线门（探针 2 红）；跨进程文件宿主仍 open |
| P0-1 hooks 引擎 | ✅ v2 关 | DESIGN `dcef31321`＋v1 运行时 `fab64a6b1`＋**v2 `2907c0055`**（HTTP/MCP 投递＋六事件接线＋`if` 扩 PostToolUse＋装载期注记；11 枚变异探针全红＋V 链见交接段 19）＋**v2.1 收口 `dc826e24a`**（`cmd_run`/`cmd_exec` 加 `managed_only` 门参，五站点行为级钉；5 枚探针全红，见交接段 23；27 事件按设计 D8.7 留表）＋**v2.1 头插值 `8b3ebfdbb`**（HTTP 头 `${VAR}`＋`allowed_env_vars` 白名单；A-M1～A-M4 探针全红＋真机 E2E，见交接段 25） |
| P1-1 检查点 | ✅ 关 | 存取 `bf87103e7`＋slash 接线（`/checkpoint`／`/resume`＋help 契约） |
| P1-3 Kitty 发射 | ✅ 关 | `d436c74f3`（`img` 子命令＋真机 163 字节 APC 验证） |
| P1-4 rounds 语义 | ✅ 关（10-19 修复） | 原判「注记＋单测锁」被 f49c241b2（10-17 12:40）误改透传且未验；10-19 实证 `neotrix run` 无此旗（真机 RC=2：`unexpected argument`）⇒ 回退注记 `e2814dcfb`（Bare 透传保留＝ntcode `NtInnerLoop` 真 honor；NeotrixRun 注记锁＋「勿再改回」留痕）；探针 M1/M2 恰 1 红＋E2E RC=0＋注记打印 |
| P1-5 迁移执行 | ✅ 本就落地（`execute_import` 写库＋map） | 读码核实，零代码 |
| P2 doom 促触发 | ✅ 关 | `0ed8d05e3`（连击实录 ⚠，只提示不阻断，探针红） |

## 1. 七维评分卡

| # | 维度 | 分 | 证据（现状） | 最大缺口 |
|---|---|---|---|---|
| D1 | 执行门控与审批 | 4 | `gate_exec/gate_run`＋合成序＋`--auto`＋交互问＋hooks PreToolUse 门＋doom 观测提示＋permission 展示矩阵 | 模型评审员（trade 已记，**仍 open**，不判劣）；session-TTL 跨进程宿主 ⇒ 2026-10-21 订正：已关（`ab0b3ebdb`；`nt_dialogue_tui.rs:1321` `APPROVAL_FILE_SUFFIX`＋`:1325` `ApprovalFile`＋`:1393` `sweep_approved`＋`:1445` `with_approval_file`） |
| D2 | 会话与长任务 | 3 | Session 列表/看/删＋`sort_newest_first`；`ParkedLoop`＋`drive_parked`；TUI `/checkpoint`／`/resume` 已接；neobot 侧 L5 已关 | `--max-rounds` 后端定（注记锁）；崩溃终态记录无 ⇒ 2026-10-21 订正：已关（`bdce2feed`＋`2f973795d`；`nt_crystal_dialogue.rs:249` `NtLoopStatus::Crashed`＋`:619` 终态＋transcript 留痕） |
| D3 | 输入与编辑 | 3 | 证据门纯部已绿（neocli 侧 49 测）；vim 纯机＋TUI 门（`/vim` 开关＋门臂 14 测）；L13 补全排序；keymap 照显→**消费闭环（2026-10-18，`3ceae0614`：typed 表贯穿 rules→bin→TUI＋CLI 写路径）**；**证据门真环已落（2026-10-18，`518b5b6ea`）** | ~~证据门未进真输入环（W3-B11 首任务）~~ → **2026-10-18 真环落地（`518b5b6ea`）**；~~Keymap→TUI 零消费~~ → **2026-10-18 接入已落（`3ceae0614`）**；L10 需 E10 provider |
| D4 | 渲染与图形 | 3 | ratatui 全屏＋合并绘制＋`coalesce_chunks`；Kitty 传输机证＋`img` 子命令真发射（163 字节 APC 实测）；文本回退卡；TTY 矩阵机器可证全关；doom 连击实录提示；**TUI 启动期查询窗＋`/img` 模态预览卡 I4 v1（2026-10-18，`518b5b6ea`）**；**I6 画廊＋caret-peek（2026-10-18，`457add3ca`：图源三路／`/gallery`／←→ 不回绕切图／peek 浮层升级不改稿·拒按／stale 删除守卫）**；**F7 mermaid 文本 tier 真渲染（2026-10-19，`db9cc5b80`＋`5a65365bc`：`parse_mermaid` 子集→`render_mermaid_ascii`＋TUI 围栏块替换／回退／滚动锚；失败原文回退不谎画）** | ~~TUI 预览窗发射仍缺（I6 联动）~~ → **2026-10-18 I4 v1 落地（`518b5b6ea`）**；~~I6 画廊（既定 defer）~~ → **2026-10-18 落地（`457add3ca`）**；Sixel 无编码器（D-3 defer）；~~F7/F8 诚实占位~~ → **2026-10-19 F7 文本 tier 落地（零依赖，非外部引擎）**；F8 占位（LaTeX→Unicode，评估后 defer 新批） ⇒ 2026-10-21 订正：已关（`b72b45d96`＋`139b334c6`；`nt_tui_app.rs:3395` `render_latex_ascii`＋`:3436` `render_latex_inline`；`mermaid_placeholder`/`latex_placeholder` 占位已退役） |
| D5 | 可观测与用量 | 4 | ctx/TPS 计量头＋`observe_chunk` 全链；用量账本（rounds/prompts/demands/replies/批准/驳回全实喂）随终态交付；`--json` 纯净已验 | 轮级 ledger 已有关；M3 全对齐 |
| D6 | 配置与托管 | 3 | `config_schema`＋漂移门（含 [hooks] 节）；`managed_hooks_only` 已强制（托管令下非托管 hook 跳过）；`TERM=xterm-kitty` 直断其余走 query；hooks v1 运行中；**hooks v2 运行中（2026-10-19，`2907c0055`：HTTP/MCP 投递＋六事件接线＋装载期注记）** | ~~HTTP/MCP 投递、27 无触发点事件（v2）~~ → **2026-10-19 关（`2907c0055`；27 事件按 D8.7 留表＋装载注记）**；跨进程 TTL 文件宿主 ⇒ 2026-10-21 订正：已关（`ab0b3ebdb`，同 D1 格） |
| D7 | 竞品功能覆盖 | 3 | headless exec（Pi `-p` 同构）＋plan 拒＋sandbox/approval 透传＋doctor 只读预检 | daemon/服务（未决策）／ask 三态＋TTL（部分）／子会话权限（design-only）／消息分支（无） |

## 2. 对标矩阵（吸收项目 × 能力）

| 能力 | dscode 995★ | dsh-TUI 4.6k★（10-15 快照） | OpenCode 213k★ | CC/Codex 系 | Pi 731★ | neocode 现状 | 差 |
|---|---|---|---|---|---|---|---|
| 逐调用审批 | 模型评审员 per-call allow | — | ask once/always/reject | plan 模式＋TTL | auto approval | allowlist＋`--auto`＋D9 note | 无模型审（trade 已记，不判劣） |
| 熔断 | 3 连拒取消 run | — | — | — | — | 只记总量，无连击 | **P0-3** ⇒ 2026-10-21 订正：已关（`04ffce277`；`nt_neocode_breaker.rs:24` `TRIP_LIMIT`＋`:27` `DEMANDS_PER_ROUND_CAP`＋`nt_crystal_dialogue.rs:246` `NtLoopStatus::BreakerTripped`） |
| 用量账本 | `/review-usage` 决策/token/耗时 | — | 成本表方法论 | — | — | 审计行无用量字段；但 meter 有 TPS/chunk 可喂 | **P0-3（可喂，不造零读点）** ⇒ 2026-10-21 订正：已关（`04ffce277`＋`93dac238e`；`nt_crystal_dialogue.rs:258-278` `NtRunUsage` 含 `tokens_in`/`tokens_out`/`duration_ms`） |
| 预算帽 | 20＋100／轮转人工 | token 机＋预算 I2/I5 | MCP 1MiB 拒派发 | — | — | 规则有预算表，drive 轮出口未接 | **P0-3（打包）** ⇒ 2026-10-21 订正：已关（`04ffce277`；`nt_neocode_breaker.rs:27` `DEMANDS_PER_ROUND_CAP=20`＋`nt_crystal_dialogue.rs:838-840` drive 轮出口接 `BreakerTripped`） |
| 会话锁 | 读不取写锁＋0600 sidecar | — | — | 计时器重置 issue | 任消息分支 | `held_by_other`＋`enterable` 已认领 | ✅ 持平 |
| 凭据拦截 | 像凭据转人工 | — | 后果动词表 | — | — | `redact_assigned_secrets`＋Deny 已认领 | ✅ 持平 |
| 输入证据门 | — | 6 分支认领律 | — | — | — | 纯部绿，未进 TUI 真环 | **P1-2 首任务** ⇒ 2026-10-21 订正：已关（`518b5b6ea` 证据门真输入环＋`3ceae0614` keymap 消费＋`0b6f469e7`/`e402616f3` vim；`nt_neocode_input.rs:370` `arm`＋`:468` `Claimed`） |
| 确定性导入 | — | UUIDv5＋`\u{1f}` | — | — | — | migrate 规划＋幂等绿；执行段待真 existing | P1（B5 系） |
| 计量头 | — | ctx 条＋TPS 1/8 块 | — | — | — | ctx/TPS＋合并绘制＋火花线 | ✅ 持平偏强 |
| headless | `npm run doctor` | — | `-p`/print＋CI 语义 | — | print 模式 | `exec --json` stdout 0 字节已验 | ✅ 持平 |
| ask 非交互 | 失败转人工 | — | ask→deny 消费者形态 | — | — | exec 非交互按拒（CX-X2） | ✅ 持平 |
| 图形传输 | — | 预算＋回退律 | — | — | — | 选路＋回退＋Kitty 传输机证；零发射 | **P1-3** ⇒ 2026-10-21 订正：已关（`d436c74f3`；`nt_neocode_kitty.rs:58` `nt_kitty_transmit_png`＋`img` 子命令真发射 163B APC） |
| 终端分级 | — | — | — | — | — | ratatui-image 14 端矩阵＋T0 分级＋保守 query 律 | ✅ 对标领先 |
| 流式呈现 | — | — | 流式＋中断 | turning 中断 | — | Chunk＋合并绘制＋steer/打断＋held | ✅ 持平 |
| 检查点恢复 | — | — | — | checkpoint Lunar 模式 | worktree 侧栏 | neobot L5 已关；TUI 未落盘 | **P1-1** ⇒ 2026-10-21 订正：已关（`bf87103e7`；`nt_tui_app.rs:549-550` `/checkpoint`＋`/resume` 接线＋`:2141`/`:2154` 存取＋`:5182` `test_checkpoint_resume_roundtrip`） |
| 完成定义 | auditor 背书才 done | — | 意图 review | — | — | doom 只观测；done 无背书门 | P2（doom 促触发） ⇒ 2026-10-21 订正：已关（`0ed8d05e3`；`nt_tui_app.rs:1250-1261` 连击达限实录提示）⇒ 余「done 无背书门」**仍 open** |
| 服务形态 | 常驻 | 插件主机 | daemon＋API | — | loopback 默认 | 文件即真源；无 daemon（未决策） | 记账（架构决策先行） |
| 跨端动作层 | — | 禁止复制宿主服务 | 共享动作层 Tier4 | — | — | TUI 命令 vs agent 工具两套（已记 Tier4） | 不做（已裁） |

> ⇒ 2026-10-21 订正：上表「neocode 现状」列＝**2026-10-16 快照**（本文档头已声明），
> 本轮只更新「差」列并逐格标 commit ⇒ **两列勿混读**（例：「熔断」行现状列的「只记总量，无连击」
> 是 10-16 说法，今日已是连击计数＋熔断终态；「图形传输」行的「零发射」同理）。
> 「差」列现为 10-21 代码面判定，权威复核对账表见 `NEOCODE-MATURITY-REFRESH-2026-10-20.md` §2。
> （本篇新引行号＝**HEAD `6ee07fc18` 实测**；工作树含他窗未提交 WIP（`nt_tui_app.rs` 等）会漂移 ⇒ 复核以符号名为准。）

## 3. 缺陷总表（按优先级，验收标准＋量级）

### P0（结构项，不做则 D6/D1 永远展示级）

| ID | 缺陷 | 对标 | 验收 | 量级 |
|---|---|---|---|---|
| P0-1 | hooks 执行引擎缺席（W3-B10／B10）：derive/HTTP/MCP 执行面无运行时；`managed_hooks_only` 照显不强制 | OpenCode service 轨（daemon 未定同理记账）；CC-H3 运行表已有超时律可复用 | `requirements.toml` 置 `allow_managed_hooks_only` 后，非托管 hook 被拒＋原因行；单测：托管放行／非托管拒／坏文件 fail-closed；变异：摘执行调用红 | Tier3（运行时，需设计窗；先出 DESIGN 再码） |
| P0-2 | Ask→TUI 浮层未接（D10 TTL 宿主）：交互式 TUI 里 Ask 同样按拒，与 W3-B9 的 `approved` 记忆断裂 | dscode M1 转人工位（我方对应位是 TUI 浮层）；OpenCode ask 三态 | TUI 中 Ask 弹浮层，allow_once 记 `approved`，TTL 过期重问；单测：浮层 allow→放行／deny→拒／过期→重问；变异：断浮层调用红 | Tier2（D10 三站点已定点，UI 接线） |
| P0-3 | 熔断＋预算＋用量三件套未接（dscode M2/M3/M6，打包同一 drive 轮出口） | dscode auto-review Model and cost 章 | 连 3 deny 取消本轮 run＋原因行；每轮评审计数超 20 转人工；审计行含决策数/token/耗时（**从 `NtMeterState` 现成数据喂，不造零读点**）；变异：计数器摘除红 | Tier2（需 drive 改动窗；M3 字段今可加，M2/M6 与 drive 窗同批） |

### P1（功能闭环，本季度）

| ID | 缺陷 | 验收 | 量级 |
|---|---|---|---|
| P1-1 | TUI 状态无落盘（C1 neocode 侧）：`NtTuiApp` 实录＋需求＋定点落盘＋`/resume` | LongHorizon 每轮独立账＋resume；neobot L5 `/checkpoint` 同构（derives＋REPLACE＋路径注入＋help 棘轮） | Tier2（抄 L5 范式） |
| P1-2 | W3-B11 输入簇：证据门进真输入环（首任务，✅ 2026-10-18 `518b5b6ea`）＋Keymap→TUI 接线（✅ 2026-10-18 `3ceae0614`：typed 表确立，隔离链 V1-V5 全绿）＋L9 vim（✅ 2026-10-19 `0b6f469e7`：v2 路由断层修复＝SLASH_COMMANDS/dispatch/`app_slash` 臂＋`app_key` 前置门＋`toggle_vim` 提取共用；机/门 `fd5d12920`＋`30f179421`；搜索条 v2.1 ✅ `e402616f3`） | dsh-TUI 六分支律在真环可测；`/vim` 全键可达（✅ v1+v2，含 `/` 搜索条 ✅ 2026-10-19）；改键持久往返 | Tier2–3（输入环改动面大，分三批） |
| P1-3 | Kitty 零发射：`nt_kitty_transmit_png` 生产 0 调用 | 最小闭环二选一：① TUI 预览卡渲染器（backend=Kitty 发射，否则回退卡——回退卡已存在）；② `neocode img show <png>`（读字节→backend 路由→发射／回退，二者单测＋真机各一）。有消费者才算关，R-P79 | Tier2（①需 I6 预览窗联动；②独立可先行） |
| P1-4 | `--max-rounds` 被后端忽略（有 note 但语义悬空） | 二选一并落文：透传后端支持值，或删旗（删旗需 D11 schema 同步＋漂移门）；不留第三状态。✅ **10-19 收口裁定**：Bare 透传（ntcode 真 honor）；NeotrixRun 注记＋单测锁（透传前提已证伪——`neotrix run` 无此旗，真机 RC=2）＝「透传后端**支持**值」的逐形态落地（`e2814dcfb`） | Tier1 |
| P1-5 | migrate 执行段（B5 系）：`existing` 传空＋源侧内容枚举未接 | dsh-TUI 确定性律端到端：重导入跳过已存在（UUIDv5 审计）；单测＋一次真仓演练 | Tier2 |

### P2（补强，按需）

- ~~E10 provider 抽象~~ → **落地 2026-10-17**（`4e1101f21`＋`8e69e904e`；provider 维可用，effort 待执行面）。
- ~~F7/F8 真渲染（mermaid/latex 需外部引擎；预览窗（I6/I4）已就位——条件收窄为引擎接入；占位已诚实，不谎画）~~ → **F7 文本 tier 已落（2026-10-19，`db9cc5b80`＋`5a65365bc`；零依赖 `parse_mermaid` 子集→`render_mermaid_ascii`，失败回退原文不谎画；解析器 5 测＋TUI 3 测＋变异探针 6/6 红）**；F8（LaTeX→Unicode＋内联 `$…$` 切分）**新能力批已落（2026-10-19，`b72b45d96`＋`139b334c6`）**：零依赖 fail-closed 子集 `render_latex_ascii`／`render_latex_inline`（希腊字母/运算/上下标/frac/√∛/text 族/mathbb；未知⇒`None` 回退原文）＋`split_inline` 行内切 `InlinePart::Math`＋TUI `FenceKind` 泛化；占位 `latex_placeholder`／`mermaid_placeholder` 退役（全仓零消费者实证）；探针 6/6 红。`mathRendering:image`（像素排版）仍 P2 需 I3 探针。
- Sixel 编码器（仅当 Foot/mlterm 真用户出现；选路已预留位）。
- doom 促触发（观测→中断提示端到端，mock engine；W3-B3 原验收）。
- plan 输出例外口（OpenCode Tier-2 票：跨 neobot gate＋can_act，需设计写位）。
- T1-2 流式撕裂／T1-3 Esc／T1-4 分栏／T1-5／T4-2：真机五格（LLM＋物理终端到位即关）。

### 明确不做（已裁决，不重议）

daemon/服务（架构未决策）／web 面板（W5 已裁）／图表渲染器＋共享动作层（Tier4）／
模型评审员 LLM 环（allowlist trade 已记）／bash 默认问翻转（用户拍板项，串联 Ask 已关一半）／
Sixel env 直断＋Ghostty/WezTerm env 猜（保守律：猜错代价像素垃圾）。

### DESIGN→落地（2026-10-17）

- E10 provider 抽象 **落地（`4e1101f21`＋`8e69e904e`）**：`NtModelEntry`（rules，serde）
  ＋`with_entries`/`model_entries` 装配＋state 扁平冻结（`model_ids()` 逐字不变）
  ＋picker provider 维（Tab/BackTab 回绕圈定、作用域过滤、标题即时可见、
  serde default 前向兼容）。**effort 草稿未接**（无执行面，接了即假承诺），
  E10 收口条件不变。探针 4 枚全红（entries 空池合成、注入行、tab 回绕、作用域）。

### DESIGN→落地（2026-10-18）

- B11 查询发送点真环＋I4 预览卡 v1 **落地（`518b5b6ea`，9 文件 +1633/−25）**：
  读窗纪律（mio 只注册 tty 一 token／自开 `/dev/tty`／窗尾 drain＋残差按字符
  解码交付——「只延迟不丢弃」）＋四类查询（DA1／Kitty APC／14t／16t；env 可
  直断者不进窗）＋`/img` 模态预览卡（emit-once、变更先删后发、非 kitty 文本
  回退；预算 64MiB）。设计 `docs/architecture/design/DESIGN-NEOCODE-TERM-QUERY-2026-10-18.md`。
  探针/验证见 handoff 段 16。I6 画廊其后并入其状态机（下条）。Sixel 维持 D-3 defer。

- I6 画廊＋caret-peek **落地（`457add3ca`，3 文件 +1341/−26）**：rules 新模块
  `nt_neocode_gallery`（图源三路：草稿 token 序／实录行序／会话打开序；引用扫描
  含 `[Image #N]` token 形；caret 含尾端；merge 去重首现胜；不回绕导航＋跳坏项；
  CAP=256；17 单测）＋TUI 接线（`/gallery`；←/→ 切图（i/n 计数）；caret-peek
  非模态浮层（`sync_peek` 绘制前同步；Enter 升级 modal 不改稿；Esc 拒按；离开
  引用自清记忆；失败引用不重试）；stale 守卫＝未发射 id 不排队删除）。设计
  `docs/architecture/design/DESIGN-NEOCODE-I6-GALLERY-2026-10-18.md`；补强提交
  `02a126a2d`（+37：已知坏项不重试断言）。探针 7 枚（R1-R4／T1-T3）＋补强 1 枚
  （T1″）全红＋字节还原，验证见 handoff 段 18。

### 其余 DESIGN（未开码）

- B11 输入簇（`DESIGN-NEOCODE-B11-INPUT`）：证据门查询发送点契约＋L9 定序＋已关件确认。
- 崩溃终态记录（D2 余项）：`catch_unwind` precedent 仅到 subtask 级；drive 级 panic
  需全局 hook＋共享 transcript，属进程级副作用设计，记 P1，不 hacking。

## 4. 方法论记账（本审计自证）

- 否定断言（T2-2 无剪贴板路径、零发射、零调用方）均用无截断枚举，R-GRAN 合规。
- 数字皆快照＋日期；干净检出可复跑（`cargo test -p nt-neocode-rules --lib` 今测 413）。
- 引用外部量化（dscode 995★／dsh 4.6k★（10-15 快照）／OpenCode 213k★／Pi 731★／kitty spec／terminfo 二分）只用其机制与分类，不用其性能数字（PROSE-ONLY 纪律）。
  ⇒ 2026-10-21 订正：dsh-TUI 量化**统一取 10-15 快照（4.6k★／1,716 commits，`TASKLIST-NEOCODE-TUI-IMAGE-FUSION-2026-10-15.md:14`）**；
  10-12 快照（4.3k★／1,692 commits，`ABSORPTION-DSH-TUI-2026-10-12.md:17-18`）为更早值，引用时须带日期。
