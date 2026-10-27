# 吸收批次（2026-10-27）：awesome-gamedev-agent-skills → nt_game 八职责位契约

> **许可裁决（NTS-B10.4）**：`raw.githubusercontent.com` 实读 `LICENSE:2`，声明
> **Apache License, Version 2.0**（宽松许可，可取机制/设计；本批不抄代码）。
>

---

## §0 吸收声明与范围

**来源**：`gamedev-skills/awesome-gamedev-agent-skills`（74 条游戏开发
`SKILL.md`，面向 Claude Code / Cursor / Codex 等 Agent Skills 载体的上游仓）。

**吸收方式**：机制判据吸收。只取「一个游戏职责位该对什么负责、验收口径长什么样」
这一层，**不移植任何 SKILL.md 正文、不引入依赖、不改 `Cargo.toml`**。

**为什么不照抄成技能文件**：NeoTrix 的 `#![forbid(unsafe_code)]` 与静态链接模型
挡住了运行期插件热加载（`docs/architecture/game/GAME-DOMAIN-PLUGIN-PLAN-2026-10-26.md`
§2 已裁决）。上游把知识放在 Markdown 里由宿主模型阅读；本仓把同一层知识落成
**可编译、可测试的契约**（`nt_disciplines.rs`），再由计划书与 MCP 回执带给模型。
所以这里是「同一机制的另一种实现形态」，不是文件级搬运。

**本批交付**：

1. `nt_disciplines.rs`：8 职责位唯一真源（静态契约 + 本局分工 + 设计契约）；
2. `nt_plan.rs` 第 5 节嵌设计契约、第 7 节嵌职责分工；
3. `nt_web_template.html`：HUD / 暂停 / 结算 / 键盘 / 手柄 / 触控 / 手感 / 静音；
4. `game_generate` 回执新增 `design` / `disciplines` 两字段。

**零新增产物代码之外的东西**：没有新 crate，没有新脚本，没有外部资源文件。

---

## §1 上游结构（实读）

| 上游分区 | README 行 | 条数 | 本批用到 |
|---|---|---|---|
| Disciplines（跨引擎概念） | `README.md:205` | 15 | 9 |
| Web engines（引擎专题） | `README.md:178` | 6 | 1（three.js） |
| Workflows（发布/原型流程） | `README.md:244` | 4 | 2（prototype-fast、itch-publish） |

**关键观察**：上游的「Disciplines」是**技术专题**（手感、输入、UI、性能……），
不是「岗位」。用户给的 8 个职责位是**产品口径**（玩法策划 / 底层程序 / 主程 /
UI 美术 / 交互调优 / Three.js UI / 手感 / 素材与部署）。本批做的是
**把技术专题聚合成岗位契约**，并给每个岗位挂上本仓真实落点与验收口径。
这个聚合关系是本仓的判断，不声称来自上游。

---

## §2 证据段（Evidence）

### 2.1 外部引文（raw.githubusercontent.com 实读，Apache-2.0）

| # | 上游文件:行 | 引文摘录 | 聚合成哪个职责位 |
|---|---|---|---|
| E1 | `skills/disciplines/game-feel/SKILL.md:35` | "feedback is layered and exaggerated" | game_feel |
| E2 | `skills/disciplines/game-feel/SKILL.md:51` | "Reserve hit-stop and shake for impact ... never on routine actions" | game_feel |
| E3 | `skills/disciplines/game-feel/SKILL.md:156` | 过度反馈会致不适，建议提供 "reduce screen shake" / "reduce flashing" 选项 | game_feel |
| E4 | `skills/disciplines/game-ui-ux/SKILL.md:41` | "Respect the safe area." | ui_design / ui_ux |
| E5 | `skills/disciplines/game-ui-ux/SKILL.md:43` | "Make every screen keyboard/gamepad navigable." | ui_ux |
| E6 | `skills/disciplines/game-ui-ux/SKILL.md:45` | "Model screens as a stack. Push (pause over game), pop (resume)" | ui_ux |
| E7 | `skills/disciplines/game-ui-ux/SKILL.md:47` | "Drive the HUD from events, not polling." | ui_design |
| E8 | `skills/disciplines/input-systems/SKILL.md:14` | "Never wire gameplay to raw keys. Map physical inputs ... to named actions" | ui_ux |
| E9 | `skills/disciplines/input-systems/SKILL.md:38` | "Bind per device."（键盘 / 手柄 / 触控各自绑定） | ui_ux |
| E10 | `skills/disciplines/input-systems/SKILL.md:43` | "Filter analog input."（摇杆死区） | ui_ux |
| E11 | `skills/disciplines/physics-tuning/SKILL.md:36` | "Run physics on a fixed timestep ... makes the simulation deterministic-ish" | engine |
| E12 | `skills/disciplines/create-game-assets/SKILL.md:13` | "Inspect before inventing." | assets_deploy / ui_design |
| E13 | `skills/disciplines/create-game-assets/SKILL.md:25` | "Approve one visual target." | ui_design |
| E14 | `skills/disciplines/create-game-assets/SKILL.md:29` | "Produce related assets as families."（复用已批准目标） | assets_deploy |
| E15 | `skills/disciplines/performance-optimization/SKILL.md:15` | "profile → find the one bottleneck → fix that → measure again" | developer |
| E16 | `skills/disciplines/audio-design/SKILL.md:48` | "Vary repeated SFX with small random pitch/volume offsets" | game_feel |
| E17 | `skills/disciplines/level-design/SKILL.md:46` | "Pace the experience. Alternate tension and rest in a deliberate curve" | design_theory |
| E18 | `skills/disciplines/level-design/SKILL.md:147` | "Testing a mechanic before teaching it."（先教会再考） | design_theory |
| E19 | `skills/web-engines/threejs-scene-setup/SKILL.md:37` | "Create the trio."（Scene / PerspectiveCamera / WebGLRenderer） | web_ui（未实现，见 §4） |
| E20 | `skills/web-engines/threejs-scene-setup/SKILL.md:42` | "Drive a render loop with `renderer.setAnimationLoop(fn)`." | web_ui（未实现，见 §4） |
| E21 | `skills/workflows/prototype-fast/SKILL.md:12` | "a prototype is a decision (keep / kill / refactor), not a product" | design_theory |
| E22 | `skills/workflows/prototype-fast/SKILL.md:43` | "Make the call against your kill criteria" | design_theory |
| E23 | `skills/workflows/itch-publish/SKILL.md:14` | "`butler push`. butler diffs against the previous build and uploads only what changed" | assets_deploy（参考，未接 butler） |

**上游实读口径**：以上行号按 2026-10-27 的 `main` 分支 raw 内容计；上游改版后
行号会漂，引文文字仍可 `rg` 定位。

### 2.2 我方落点（存在性由 `nt_absorption_evidence_gate.py` 校验）

| # | 落点 file:line | 做了什么 |
|---|---|---|
| L1 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_disciplines.rs:67` | `DISCIPLINES`：8 职责位唯一真源（id / anchors / deliverables / acceptance / status） |
| L2 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_disciplines.rs:215` | `DesignContract`：核心循环 / 一局时长 / 难度阶梯 / 奖励钩子 / 再来一局 / 调参旋钮 |
| L3 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_disciplines.rs:444` | `DisciplinePlan`：依规格与工作流生成本局分工 |
| L4 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_disciplines.rs:596` | `every_anchor_exists_on_disk`：落点写错即红 |
| L5 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_disciplines.rs:676` | `web_renderer_role_is_adapter_not_a_false_claim`：three.js 适配位未接前不许标 Live |
| L6 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_plan.rs:218` | `GamePlan.design` 字段 |
| L7 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_plan.rs:466` | 计划书第 5 节嵌设计契约 |
| L8 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_plan.rs:524` | 计划书第 7 节嵌职责分工 |
| L9 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_web_template.html:152` | `prefers-reduced-motion` 关闭动画与过渡 |
| L10 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_web_template.html:398` | `renderHud`：三种内核各自的 HUD 口径 |
| L11 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_web_template.html:544` | 暂停 / 结算共用的屏幕栈（`openOverlay`） |
| L12 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_web_template.html:702` | `pollGamepad`：手柄方向键 / 左摇杆 / A / Start |
| L13 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_web.rs:285` | `emit_web_demo`：人工浏览器验收用的写盘测试（默认 ignored） |
| L14 | `neotrix-core/src/l5_cognition/nt_mind/nt_game/mcp.rs:210` | `game_generate` 回执带 `disciplines`（模型拿得到，不只是文档里有） |

### 2.3 许可

- 上游 `LICENSE:2`：Apache License, Version 2.0；
- 上游 `LICENSE:191`：`Licensed under the Apache License, Version 2.0`；
- 本批**未复制**任何源代码或大段文本，只引用短句做判据映射，
  按 Apache-2.0 第 4 条无需附带 NOTICE。

---

## §3 八职责位映射矩阵

| 职责位 | 上游技能 | 取的机制 | 我方实现 | 状态 |
|---|---|---|---|---|
| 玩法策划 | `level-design`、`prototype-fast` | 张力/休息曲线；先教会再考；keep/kill 判据 | `DesignContract` 的难度阶梯与「再来一局」，写进计划书第 5 节 | Live |
| 底层程序 | `physics-tuning` | 固定步长 ⇒ 可复现；规则与渲染分离 | `nt_web_engine.js` 规则镜像 + Rust `SpecGame`，跨运行时夹具对账 | Live |
| 主程 | `performance-optimization` | 先测量再优化；找唯一瓶颈 | 规格先验、纯度门、轨迹缓冲上限、冻结评测集上的进化报告 | Live |
| UI 美术 | `create-game-assets`、`game-ui-ux` | 先看再发明；只批准一个视觉目标；HUD 信息层级 | 资产清单恰好一个 `approved`；Web HUD 三内核各自口径 | Live |
| 交互调优 | `input-systems`、`game-ui-ux` | 动作名而非裸键；每设备绑定；屏幕栈 | 键盘 / 手柄 / 触控映射到同一动作集；暂停与结算走覆盖层 | Live |
| Web 渲染位 | `threejs-scene-setup` | Scene / Camera / Renderer 三件套与 `setAnimationLoop` | 当前是 DOM 渲染器；渲染器契约只读 `state()` | Adapter |
| 手感 | `game-feel`、`audio-design` | 分层反馈；只在重要事件给强反馈；重复音效变音高；减动效选项 | 脉冲 / 震屏 / 程序化音高；被拒绝的动作只给文字；`prefers-reduced-motion` | Live |
| 素材与部署 | `create-game-assets`、`itch-publish` | 资产逐条登记；确定性打包；增量上传（参考） | 自包含 HTML（无外链）+ sha256 回执；butler 未接 | Live |

**「Live」判据**：计划书与产物里能看到对应交付物，且至少有 1 个测试锁住。
**「Adapter」判据**：契约在位、第一实现可用，但换渲染器/换引擎的第二实现未接。

---

## §4 明确不声称的能力（three.js）

上游 `threejs-scene-setup` 是**引擎专题**，本仓当前 Web 产物是 DOM 渲染器，
没有任何 WebGL / three.js 代码。因此：

- `web_ui` 职责位状态固定为 `Adapter`；
- `web_renderer_role_is_adapter_not_a_false_claim` 测试锁死这条，改成 `Live` 会红；
- 渲染器契约（只读 `game.state()`、不复制规则）已写进 `web_ui.duty` 与
  `web_ui.acceptance`，接 three.js 时替换渲染层即可，规则层不动。

**回访条件**：当 Web 产物需要 3D 场景、或被要求「用 three.js 重写表现层」时，
按上游 E19/E20 起一个真实 `WebGLRenderer` 适配器，并先加一个能判红的
渲染器契约测试（渲染器不得直接改状态），再把状态从 `Adapter` 改 `Live`。

---

## §5 本批可验证判据

| 判据 | 测试 |
|---|---|
| 职责位恰好 8 个且 id 不重复 | `nt_disciplines::tests::catalog_has_exactly_eight_disciplines` |
| 每个落点在磁盘上真实存在 | `nt_disciplines::tests::every_anchor_exists_on_disk` |
| 每个职责位都有交付物与验收口径 | `nt_disciplines::tests::every_discipline_declares_deliverable_and_acceptance` |
| 三种原型 × 四种工作流都被 8 条分工覆盖 | `nt_disciplines::tests::assignments_cover_catalog_for_every_archetype` |
| 设计契约确定性 | `nt_disciplines::tests::design_contract_is_deterministic` |
| 训练档与发布档的一局时长口径不同 | `nt_disciplines::tests::design_contract_adapts_to_workflow_and_archetype` |
| three.js 位不得标 Live | `nt_disciplines::tests::web_renderer_role_is_adapter_not_a_false_claim` |
| 计划书列全 8 位与验收 | `nt_disciplines::tests::plan_markdown_lists_all_eight_roles` |
| 计划书带设计契约与分工 | `nt_generator::nt_plan::tests::plan_carries_eight_disciplines` / `plan_markdown_shows_design_and_roster` |
| Web 产物无外链、无网络调用 | `nt_generator::nt_web::tests::artifact_is_self_contained` |

**变异取证**（2026-10-27 实测）：把 `ui_design.anchors` 里
`render/ui.rs` 临时改成 `render/ui_missing.rs`，
`every_anchor_exists_on_disk` 判红（报错文案点名该职责位与缺失路径）；
还原后该测试恢复绿，文件 sha256 与变异前一致。

---

## §6 后续（本批未吸收）

| 项 | 为什么后置 | 回访条件 |
|---|---|---|
| three.js / WebGL 渲染器 | 当前产物是 2D DOM，接 3D 需要新的状态投影契约 | 有 3D 需求时按 §4 起适配器 |
| 手柄死区的完整实现 | 当前只有 0.5 阈值，无曲线与灵敏度 | 有真实手柄验收环境时补 |
| butler 增量上传 | 需要外部凭据与 itch 项目页 | 真上架时接；当前只做单文件产物 |
| 触控手势（滑动方向） | 当前是按钮点击，无 swipe | 移动端实机验收后补 |
