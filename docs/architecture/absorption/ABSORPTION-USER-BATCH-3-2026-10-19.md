# 用户提交第二批 4 源 — 2026-10-19（mubeng / cinematic-shot / orca / OpenGCUA）

> **输入**：4 个裸 URL（user-submitted，续 USER-BATCH-9 之后）。**方法**：URL-only 熔炼（NTS-B10）。
> **关键前置结论**：前 3 源（mubeng/cinematic-shot/orca）**全部已在册** ⇒ 复核 + 增量记录、不重复吸收；
> 第 4 源（OpenGCUA）为**全零新源** ⇒ 新增 §6 深熔炼。
> 同日专档：`ABSORPTION-USER-BATCH-9-2026-10-19.md` · `ABSORPTION-XERJ-2026-10-19.md` · `ABSORPTION-TRIM1-2026-10-19.md`。

---

## §1 清单与状态（2026-10-19 实核）

| # | 源 | ★ | 语言 | 许可（raw 直读） | 在册状态 |
|---|---|---|---|---|---|
| 1 | `mubeng/mubeng` | 2749 | Go | Apache-2.0（raw 直读今日复核） | repos.csv L560（`user-submitted`，10-09 世代）+ boards 3 行（daily/weekly/monthly） |
| 2 | `1weiho/cinematic-shot` | 166 | Markdown 技能 | MIT（raw 直读） | repos.csv L671（今日 census 带入：`topics_ai-skills#2`）+ boards 1 行 —— **双通道捕获**（榜单+用户） |
| 3 | `stablyai/orca` | 96768 | TypeScript | MIT（raw 直读复核；`LICENSES.md` L278 早有） | repos.csv L425 + boards 3 行 + **BATCH-20（10-18）§6 已深吸收** |
| 4 | `Tongyi-MAI/OpenGCUA` | 120 | Python/Rust/Swift（GitHub API 语言字段报 HTML——静态站素材主导，勿照抄） | Apache-2.0（raw `LICENSE` 11358B 直读） | **全零新源**（repos.csv/boards/LICENSES 均 0 命中）；见 §6 |

## §2 mubeng — 复核（10-09 intake 的前提已过时）

**2026-10-08 原裁决**（引 `ABSORPTION-TASKLIST-2026-10-08.md` §A6 原文）：
> 「仓内 `ProxyPool` 仅以 imported asset（`import_proxy_pool` 导入 KB）存在，**无活的健康检查/轮换循环消费者**；
> `proxy_daemon` 只是 env 查询的薄壳。裁决 2026-10-08：**📋 intake（无消费者）**——待某组件真正按 pool 轮询时再落实 checker」。

**2026-10-19 复核（实测）**：前提已被**第一方实现取代**——
- `l3_embodiment/nt_shield/nt_shield_stealth_net/`：`proxy_pool.rs`（`check_proxy` 健康检查，并发 100 / 超时 3s / 池上限 200，实现 l1 `ResourcePool` trait）、`proxy_heartbeat.rs`（协调轮换心跳：geo/latency/指纹/DNS flush 记录）、`ip_rotator.rs`/`geo_proxy.rs`/`ip_privacy.rs`/`proxy_chain/*`；
- `l1_action/nt_core_resource_pool/pool_trait.rs:81` `health_check()` + `discovery.rs:68` `check_and_mark`；
- 生产消费者：`bin/proxy_daemon.rs`、`entry/proxy_cmd.rs`（L104/152 resolve_daemon_path）、`entry/headless.rs`、`l2_perception/nt_world/l1_facade.rs`、`l5_cognition/nt_mind/nt_mind_background_loop/config.rs`、`l1_action/nt_action_facade.rs`（grep 无截断枚举）。

**裁决更新**：**checker/轮换面我方已自建且有消费者** ⇒ mubeng 降级为**对照参照**；上游自 10-09 无新提交（pushed 2026-09-10），不取码、无新动作。
**保留对照的独有机制**（供将来补强轮换语义时回访）：auto-switch transport（http/https/socks4a/socks5/aws 单池混装）、`rotate-on-error`/`remove-on-error`、**max-errors ≠ max-retries 语义**（重试不触发轮换、错误才触发）、`-w/--watch` 热载、verbose **cookie 自动脱敏且不显示 body**、模板 `{{VAR}}` + `uint32/uint32n` 线程安全伪随机（Tor 流隔离用例）、daemon 服务安装、`--only-cc` ISO-3166 过滤、fasttemplate 自定义输出格式。
（另注：本日全榜爬取遭 Cloudflare 限流的工程化解法之一即代理池——我方 stealth_net 已在手，此源与本经历同域，记录关联。）

## §3 cinematic-shot — B 提名（方法论技能包）

**身份**：`1weiho/cinematic-shot`，★166，MIT；skills.sh 分发（`npx skills add 1weiho/cinematic-shot`）；三件式（上游仓）：`SKILL.md`（19KB 方法）+ `references/look.md`（17KB 配方）+ `references/shot-list-example.md`（5KB 示例）。
**机制（已读 SKILL.md 前 150 行 + README）**：产品发布影片导演法——story → stage（暗/亮双舞台，按产品真实主题选，**从不伪造暗主题**）→ shot list（45-55s、8-10 镜、四级 scale 表、卡片式参数：tilt 30-50°/in-plane 10-20°/yaw ±5-15°/透视 0.6-0.75×画幅宽）→ light/grade（暗舞台低键 7-10% 亮度；亮舞台高键 75-90%）→ 镜内运动（无光标；打字 12-13 cps；流式 stipple）→ **录真站**（headless + **假时钟**：`document.getAnimations()` 手动步进使每帧=时间的纯函数；`element.click()` 触发；CDP `Page.captureScreenshot` `clip.scale` 任意倍率截图）→ 收尾（一行 copy 去模糊入场 → 静态 logo）；另含 sound direction / preview 与 verification / what-not-to-do（README 表）。

| # | Source pattern | 我方映射节点 | 判定 | 说明 |
|---|---|---|---|---|
| 1 | 技能包三件式结构（SKILL.md 方法 + references 配方 + 示例） | 本仓 `plugins/skills/SKILL-SPEC.md` + 既有技能惯例 | **强化**（同构惯例在册） | 技能面 |
| 2 | 「every frame a pure function of time」确定性渲染 | motion-prompt「要素=纯时间函数」（同日 USER-BATCH-9 §2.8）+ 确定性纪律 | **强化**（**两独立源同日同指**，跨批收敛） | — |
| 3 | CDP 录真站（假时钟/元素实点/clip.scale 截图） | 我方 `real-window-probe` 技能（内容截图/raise-click/cliclick 配方，2026-10-18 立） | **对照/互证** | 真窗取证面 |
| 4 | 产品发布影片承载面 | `ghost-mvp`（发布/内容工程）近日标；媒体生成技能（minimax-multimodal-toolkit / gemini-image，会话技能目录） | **对照**（若做发布片回访取方法） | — |

**判定 B（提名）**：无码、纯方法论；采用时属文案级引用（保留 MIT 署名）。

## §4 orca — 复提复核（BATCH-20 已吸收）

**已在册证据**：`ABSORPTION-BATCH-20-TRENDSHIFT-RSI-2026-10-18.md` §6 专节（并行 worktree 扇出对比→胜者合并 / worktree 全生命周期 + SSH / Orca CLI 反向驱动 / Design Mode / diff 注释回传 / 用量跟踪）；同档 §111 映射表：`l6_meta/nt_auto_orchestrator.rs` + `plugins/scripts/ops/nt_worktree_gate.sh`，**强化 ×2**。
**2026-10-19 复核**：两映射目标在册（`nt_auto_orchestrator.rs` 32KB、`nt_worktree_gate.sh` 19KB，后者 2026-10-18 更新过）；今日 README 增记：**支持 30+ CLI agent（含 opencode）**、mobile companion、terminal splits、SSH worktrees、account switcher/usage tracking。
**数字陷阱注**：96,768★（created 2026-03-17，半年量级）= 传播信号；产品以签名 build 分发为主（repo 1.4GB 含 cloud/mobile 子工程），**可抄码面实际有限**，引用数字须带此声明。
**裁决**：无新动作，不重复建表。

## §6 OpenGCUA — B 提名（计算机使用全栈，Tongyi-MAI / 阿里通义）

**身份**：`Tongyi-MAI/OpenGCUA`（Open Generalist CUA），★120，Apache-2.0（raw `LICENSE` 11358B 直读），
created 2026-10-15 / pushed 2026-10-17（研究预览版）；多语言：Python SDK + **Rust core** + Swift macOS app；
GitHub API 语言字段报 HTML（静态站素材主导——**勿照抄为技术判断**）。Tech report arXiv:2610.22200。
定位：**通用计算机使用 agent（GCUA）全栈开源**——代码执行 + GUI 交互 + 跨设备控制。

**机制（README 级，2026-10-19 实读）**：
- **GCUA 三决策框架**（L258-262）：What to observe（`screenshot()` 按需调用 vs 每步截图）/
  How to act（**一个程序**组合 ax tree+app API+shell+GUI，带循环与条件 vs 单步点击）/
  How to organize（模型自持 `todo` + 每程序先声明 `<intent>` vs harness 固定）——
  「**harness-to-model decision transfer**」。
- **代码执行作为动作**（L270-301 真步示例）：脚本先 `assert current==original`（工作区未变才继续）
  → 29 处 API 编辑 → 逐条校验 → 才记 `claimed_verified`——与 R-GRAN「先取证后断言」同构。
- **Cross-Device SDK**（L200-224，`qwen_intelligence`/`mai_ui`）：每操作显式绑定 device/app/window/tab；
  **ax 与视觉分离**为两条观察/动作路径；适配 macOS/Android/浏览器/Linux；Rust core + Python bindings。
- **真机 harness**：macOS 菜单栏应用 + **CuaDriver.app**（trycua/cua 外部驱动；需辅助功能+录屏授权，L154-155）；
  demo studio 绑 **`127.0.0.1:8800`**；终端 agent 自适应（交互 tty→视觉界面，管道/`TERM=dumb`→纯文本，L161-163）。
- **诚实边界（引原文）**：「operations already sent to applications or the shell are **not rolled back**」
  （L178-179）；「We do **not** commit to dates」（L246）；真机 4 任务上 Qwen3.8-Max 用 **19.4×** GPT-6 Astra
  的推理 token 仍完成更少任务——差距**归因模型行为**（下版 GCUA model 专攻，L75-80）。

**结果（PROSE-ONLY，自报，未复现）**：OSWorld-v2 offline：8 前沿模型均提升（均分 45.3→64.9，
+19.6；步数 -53%，GPT-6 Astra 102→34 步）；弱模型增益大（GLM-5.3-Flash +35.2 / DeepSeek-V4.1-Flash
+29.8）；模型间差距 39.1→18.0；**代码执行 > 仅 shell**（同 GUI+shell 条件 +6.1 分、-14.8% 步数）。

| # | Source pattern | 我方映射节点 | 判定 | 说明 |
|---|---|---|---|---|
| 1 | 真机 GUI 操控（ax tree + 点击/输入 + 权限门） | `plugins/skills/dev-tools/real-window-probe/SKILL.md`（真窗操控/取证：winlist/内容截图/raise-click/cliclick/原子键盘/对账，2026-10-18 立） | **对照/互证**（同域：真窗操控须自证——我方偏取证配方，其为全栈产品） | 真窗面 |
| 2 | 代码执行作为动作（程序化 GUI 操作 + 循环条件 + 自校验） | 我方 agent 循环执行面（`l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs` 的 shell/exec 路径）+「先证后断」纪律 | **强化**（设计确认：代码执行超越 shell 的增益有量化背书——自报） | 执行面 |
| 3 | loopback-only demo studio（127.0.0.1:8800） | `neotrix-core/src/bin/nt_crystal_serve.rs:2197`（127.0.0.1 硬编码） | **强化**（**第三源独立同指**：motion-prompt §2.8 → xerj §3 → 本源） | 安全面 |
| 4 | Cross-Device SDK（显式设备绑定 + ax/视觉分离 + 多适配器） | **无对应物**（我方桌面为 Tauri/Web + CLI 单机面） | **对照**（路线图参考；若做跨设备控制回访） | — |
| 5 | 终端能力自适应（tty→视觉 / 管道→纯文本） | 我方 CLI/TUI 惯例（非强制规范） | **对照**（设计参考） | CLI 面 |
| 6 | CuaDriver 外部驱动 app（系统授权门 + doctor 自检） | camofox 类外部浏览器驱动技能（会话技能目录）+ real-window-probe 的授权纪律 | **对照**（同模式：外部驱动 + 权限门 + 自检） | 驱动面 |
| 7 | 诚实边界文化（不回滚声明/不承诺日期/差距归因模型） | 记录真伪纪律（NT-GOVERNANCE；同 xerj field-report 负评文化） | **强化**（外部独立确认） | 治理面 |

**判定 B（提名）**：同域深参考（计算机使用 + 真窗操控 + 驱动模式）；研究预览期（created 仅 3 天），
**未装未试**（本批未克隆）；若将来做「计算机使用能力」或 ax-tree 级控制，回访其 SDK 设计。

## §5 落账（2026-10-19 实况）

- **repos.csv**：mubeng/cinematic-shot/orca 均在册**无改动**；**OpenGCUA 本轮补录**（`user-submitted` 行）。
  （另 7 行补录——USER-BATCH-9 的 6 源 + trim-1——见 9-doc §5 更正段。）
- **LICENSES.md**：追加 3 行（`mubeng`——此前仅批文档内记许可、本表缺失；`cinematic-shot`；`OpenGCUA`）；
  `orca` 已有（L278）。
- **KB**：本轮写入 3 条载体节点——cinematic-shot 与 OpenGCUA 为**新增**；orca 实跑回 `duplicate`
  （`id=batch_1792326748_3e2a40e6e862c19`）⇒ **节点已于 BATCH-20 在册**（比预想更早落账，实证）。
  批次 REA→RSI 养料收据：`smelt_node_1792376899_12`（该批 12 写入 = 9 源 + xerj + trim-1 + cinematic-shot）。
- **mubeng**：不建节点（10-09 已吸收）；本次以本档为增强复核记录。
- **本文档**：`docs/architecture/absorption/ABSORPTION-USER-BATCH-3-2026-10-19.md`（原 3 源，现 4 源）。


## 证据

- 落点：plugins/skills/SKILL-SPEC.md:1
- 落点：plugins/scripts/ops/nt_worktree_gate.sh:1
- 落点：plugins/skills/dev-tools/real-window-probe/SKILL.md:1
- 落点：neotrix-core/src/bin/nt_crystal_serve.rs:1
- 落点：docs/architecture/absorption/ABSORPTION-USER-BATCH-3-2026-10-19.md:1
- 参考 https://github.com/neo-trixs/NeoTrix
