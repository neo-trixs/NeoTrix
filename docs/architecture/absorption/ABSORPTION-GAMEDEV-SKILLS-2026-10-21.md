# ABSORPTION-GAMEDEV-SKILLS-2026-10-21 — 游戏引擎插件能力（生成式游戏）

> 源：`https://github.com/gamedev-skills/awesome-gamedev-agent-skills`
> 熔炼日：2026-10-21 · 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/`（L5 既有节点内，零新建平行模块）
> 依据：`NEOTRIX-STD-1.0.md` NTS-B10（含 B10.1 URL-only / B10.2 化为已有 / B10.3 前置门降级 / B10.4 记录真值是唯一硬停）
> 操作面：`plugins/skills/external-absorption/SKILL.md`「URL-only 熔炼模式」

## 一、来源与许可（记录真值）

| 字段 | 值 | 取证方式 |
|---|---|---|
| 仓库 | `gamedev-skills/awesome-gamedev-agent-skills` | 用户给定 URL |
| 许可 | **Apache-2.0** | `raw.githubusercontent.com/.../main/LICENSE` 首 200B + 全文末段（Copyright 2026 Abhishek Barali and the awesome-gamedev-agent-skills contributors）；另 shields.io `license` 徽章 = `Apache-2.0` |
| stars | 2067 | GitHub HTML 内嵌 payload `stargazerCount`；shields.io 独立第三方源给 `2.1k`（一致） |
| archived / fork | false / false | GitHub HTML 内嵌 payload `isArchived` / `isFork` |
| 默认分支 | `main` | GitHub HTML 内嵌 payload `defaultBranch` |
| 建仓 | 2026-06-24 | GitHub HTML 内嵌 payload `createdAt` |
| 最近提交 | 2026-10 | shields.io `last-commit` 徽章 |
| API 可达性 | `api.github.com` 本机 **不可达**（`SSL_ERROR_SYSCALL` / 证书校验错） | 实测；⇒ 元数据改走 GitHub HTML 内嵌 payload + shields.io 第三方源双证 |

**取源方式**：零克隆（`raw.githubusercontent.com` + GitHub HTML payload），未 `git clone`（B10.1）。
**取的是设计，不是逐字代码**：Apache-2.0 本可连代码一起取并附 NOTICE，但本轮**只取方法论**，
Rust 实现全部自写 ⇒ 记录为「取设计」。

### 取到的源文件（零克隆）

| 文件 | 用途 |
|---|---|
| `README.md`（19,980B） | 全目录（74 skills + router 的清单与定位） |
| `router/SKILL.md`（15,374B） | 路由算法六步 + 四类检测信号 + 组合序 + 兜底纪律 |
| `skills/disciplines/create-game-assets/SKILL.md`（7,968B） | 资产生产的十步工作流 + 质量门 |
| `skills/genres/puzzle/SKILL.md`（6,945B） | 棋盘模型的必需要素 + 解算到稳定的循环 + 8 个失效模式 |
| `skills/workflows/prototype-fast/SKILL.md`（≥6,000B） | 原型契约（唯一问题 / 一次性与否 / 时间盒 / 留杀判据） |
| `docs/SKILL-FORMAT.md`（5,674B） | 技能文档的验收标准（用于对照我方 skill 面） |

## 二、与 2026-09-23 已吸收批的关系（重复检测 ⇒ 不重复吸收）

`docs/architecture/absorption/ABSORPTION-GAME-SKILLS.md`（2026-09-23）已从同一上游家族
（当时 73 skills）吸了八条公理 A–H。本轮**不重复吸**，只做两件事：

1. **核对既有映射对不对**（查重命中 ≠ 可跳过）：逐条开码复核 A–H 的落点是否仍在。
2. **吸本版新增的部分**（上游此后加了 router 与 `create-game-assets`）。

| 2026-09-23 公理 | 本轮复核结论 | 处置 |
|---|---|---|
| A 游戏 = 6 个纯函数；唯一规划文件；STYLE FORMULA | 落点 `neotrix-game/src/nt_juice.rs` 等**已随 2026-09-30 回流 B 方案迁走**（`crates/neotrix-game` 与 `crates/neotrix-spire` 现已不存在，实测 `ls crates/` 无此二目录） | **强化**：六函数公理改落 `nt_game/nt_generator/nt_synth.rs` 的纯度门（见 §四） |
| B 物理定步长 / 渲染只管呈现 | `nt_game/nt_clock.rs` 在位 | 不动（与本轮无关） |
| C 先 profile 再动手；帧预算 | `nt_game/render/` 在位 | 不动 |
| D 锚点 + 容器，禁绝对像素 | `nt_game/render/ui.rs` 在位 | 不动 |
| E 数值全进数据；一次只调一个 | 本轮**直接继承**为 `GameSpec` 的设计原则 | 强化 |
| F game-feel（trauma² / 顿帧 / squash） | `nt_game/render/components.rs` 在位 | 不动 |
| G 服务端权威；客户端只发 intent | 无对应物 | **design-only**（本轮无消费面，不强接） |
| H PLAN.md 八要素 + AGENTS.md 工作流 | 本轮**直接继承**为 `GamePlan` 的八节结构 | 强化 |

⇒ **本轮零读点消灭数：1**（`GameToolRegistry` 从「模块级零消费者」变为有生产消费者，见 §五）。
   `GameSessionManager` 实测**仍只有自家文件内引用**（无截断 `rg` 全量枚举：仅 `nt_game/mcp.rs` +
   `nt_game/mod.rs` 的 re-export）⇒ 仍是零读点，**本轮未动**，如实记账。

## 三、逐项映射（四字段模式）

| Source | Pattern（机制） | NeoTrix 映射节点 | 判定 | 消费者（R-P79） |
|---|---|---|---|---|
| `router/SKILL.md` §1 | 项目指纹 → **恰好一个**引擎；文件信号优先于文本信号 | `nt_generator/nt_brief.rs::GameRouter::detect_runtime`（轴改为「目标运行时」：Native/Text/Web） | 强化（轴适配） | `game_generate` / `game_play` 工具 |
| `router/SKILL.md` §2 | 三类可叠加：discipline + 至多一个 genre + workflow | `nt_brief.rs` 的 `CapabilityBundle`（可叠加）+ `Archetype`（至多一个）+ `Workflow` | 强化（轴适配） | 同上 |
| `router/SKILL.md` §3c | genre 是**组合模板**，不重教原语 | `nt_spec.rs::Archetype::default_spec`（原型只给默认参数，不自带新规则） | 强化 | 同上 |
| `router/SKILL.md` §5 | 组合序：引擎 → 概念 → 类型 → 流程 | `nt_plan.rs::build_sections` 的七节（技术栈）逐项列出接哪些既有模块 | 强化 | 同上 |
| `router/SKILL.md` §6 | 兜底：引擎未知就问一次 / 默认并**明说缺口** / 绝不编造 | `GameRouter::route` 的 `notes`（兜底必写缺口）+ 多原型并列时取主导并说明次要 | 强化 | 同上 |
| `puzzle/SKILL.md` Pattern 1 | 板面即真源（逻辑与视觉分离） | `nt_spec.rs::GameSpec`（唯一真源）+ `nt_synth.rs::GameCoreState`（可序列化核心状态） | 强化 | 同上 |
| `puzzle/SKILL.md` Pattern 1 | **先验后提交**：合法性先判再改状态 | `nt_synth.rs::SpecGame::validate_action`（唯一防线）+ `apply_action` 只在校验通过后改状态 | 强化 | 纯度门第⑤项 |
| `puzzle/SKILL.md` Pattern 2 | 解算到稳定（级联到不再变化） | `slide_apply` + `spawn_tile` 的循环（每次滑动重解算并判定是否还有合法滑动） | 强化 | `game_play` |
| `puzzle/SKILL.md` Pitfalls | 未播种的补位随机 ⇒ 不可复现 | `SlideState.rng`（随机源状态**在状态里** ⇒ 状态可无损往返） | 强化 | 纯度门第①②③项 |
| `puzzle/SKILL.md` Pitfalls | 死局检测（无合法步 ⇒ 结束而非软锁） | `any_move_possible` ⇒ 判 `Draw` 终局 | 强化 | `game_play` |
| `create-game-assets` §4 | 资产清单（角色/尺寸/轴心/碰撞/出处/许可/状态） | `nt_plan.rs::AssetManifest` + `AssetEntry` | 强化 | 计划书第⑥节 |
| `create-game-assets` §5 | **批准一个视觉目标** | `AssetManifest::approved_target()`（恰好一条 `Approved`，单测钉住） | 强化 | 计划书第⑥节 |
| `create-game-assets` §4 | 生产资产与灰盒占位分开登记 | `AssetStatus::{Approved, Planned, Greybox}` + `greybox_count()` | 强化 | 计划书第⑥节 |
| `create-game-assets` §10 | 记录出处与许可 | `AssetEntry.source` / `.license` 必填 | 强化 | 计划书第⑥节 |
| 公理 A（已吸收） | STYLE FORMULA 逐字节复用，无 FORMULA 无视觉 | `nt_plan.rs::StyleFormula`（按原型确定性生成，`to_text()` 可被外部逐字节复用） | 强化 | 计划书第⑥节 |
| 公理 A（已吸收） | 游戏 = 6 个纯函数；无导入 / 无 wall-clock / JSON 可序列化 | `nt_synth.rs` 的纯度门 6 项检查（行为探针，非散文声明） | 强化 | `game_generate` 回执 |
| `prototype-fast` §1 | 原型先写**唯一问题** + 先定「留 / 杀」判据 + 硬时间盒 | `Workflow::Prototype` ⇒ 计划书第①节内嵌 `QUESTION / CORE VERB / THROWAWAY? / TIMEBOX / KEEP IF / KILL IF` | 强化 | 计划书第①节 |
| `prototype-fast` §4 | 原型里除核心动作外全是灰盒 | 资产清单默认只有一条 `Approved`，其余全 `Greybox` | 强化 | 计划书第⑥节 |
| 上游 46 个引擎专属 skill | Godot/Unity/Unreal/Phaser/Bevy… 的 API 细节 | —— | **design-only** | 无消费面 ⇒ **不强接**（我方生成的是 NeoTrix 原生 `NtGameEnv`，不是第三方引擎工程） |

## 四、落地物

新增（`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/`）：

| 文件 | 行数 | 职责 |
|---|---|---|
| `mod.rs` | 209 | 模块门面 + `generate()` 端到端入口 + `GeneratedGame` / `GenerationReport` |
| `nt_spec.rs` | 544 | `GameSpec`（唯一真源）+ `Archetype` / `Kernel` / `WinCondition` / `TargetRuntime` + 校验 |
| `nt_brief.rs` | 1,097 | `GameRouter`（路由）+ `Capability`（点名仓内真实模块）+ `Workflow` |
| `nt_synth.rs` | 1,731 | 三个内核的纯函数实现 + `SpecGame`（实现 `NtGameEnv`）+ 纯度门 |
| `nt_plan.rs` | 630 | `GamePlan`（八节）+ `StyleFormula` + `AssetManifest` |

改动（既有文件）：

| 文件 | 改动 |
|---|---|
| `nt_game/mod.rs` | 加 `pub mod nt_generator;` + 20 条 re-export |
| `nt_game/mcp.rs` | 加 `game_generate` / `game_play` 两个工具 + `GameCreateTool` 支持 `spec` + `GameSessionManager::create_generated_session`；注册表 7 → 9 工具 |
| `entry/nt_mcp_server.rs` | 发布面 5 → 7 工具；派发走 `GameToolRegistry` |
| `neotrix-core/tests/nt_mcp_server_e2e.rs` | 发布面工具名单同步（冻结面契约） |
| `config/mcp-tools-snapshot.json` | 由 `check-mcp-schema.sh --dump` 从 live 重新生成（**非手写**） |
| `TODO.yml` | 新收 2 条（Web 运行时无产物出口 · 内核覆盖度），87 → 89 |

### 纯度门 = 公理 A 的「六函数」落地

| 公理 | 纯度门检查项 id | 判据（行为探针，非散文） |
|---|---|---|
| `setup` 确定性 | `deterministic_reset` | 同种子两次 setup 的核心状态逐字段相等 |
| 无 wall-clock | `no_wall_clock` | 走步后重置 ⇒ 与全新实例状态相等 |
| 可复现 | `seeded_replay` | 同动作序列重放 ⇒ 终局状态与逐步观测**逐字**相同 |
| JSON 可序列化 | `json_roundtrip` | 序列化 → 反序列化 → 再序列化，字节一致 |
| `validateAction` 是唯一防线 | `illegal_action_rejected` | 提交必然非法的动作 ⇒ 被拒 **且状态未变** |
| `viewFor` 信息隐藏 | `information_hiding` | 抽取内核：每个玩家视角**不含**他人手牌 id（公开内核记 `n/a`） |

## 五、生产接线（R-P79 同 session 消费者）

1. **`nt_game/mcp.rs` → `GameToolRegistry`**：`game_generate`（brief → 规格 + PLAN.md + 纯度报告）、
   `game_play`（无头推演一局）。注册表 7 → 9 工具。
2. **`entry/nt_mcp_server.rs` → 发布面**：MCP stdio 服务新增 `game_generate` / `game_play`，
   派发**经 `GameToolRegistry`**（插件面单一真源 ⇒ 发布面与进程内面不会漂移）。
   ⇒ **发布面从 5 工具变 7 工具**，冻结面契约同步更新（e2e + 快照）。
3. **`GameSessionManager::create_generated_session`**：`game_generate` 的产物可直接开一局，
   接既有 `game_step` / `game_observe` / `game_legal_actions`。
4. **`nt_game/mod.rs` re-export**：`nt_game::generate` 等 20 个名字对外可达。

**零读点消灭**：`GameToolRegistry` 此前**模块级零消费者**（无截断 `rg` 全量枚举：仅
`nt_game/mod.rs` 的 re-export + 自家文件）⇒ 本轮由 `entry/nt_mcp_server.rs` 消费 ⇒ 消灭 1 个。

### 建造中修掉的真实缺陷（失败来自测试与推演，不是编译器代劳）

| # | 症状 | 根因 | 修法 |
|---|---|---|---|
| 1 | 卡牌对决内核开局即判 `DegenerateBoard` | 校验只看板面大小，不看**该内核是否用板面** | `Kernel::needs_board()`，校验按内核感知 |
| 2 | 抽取抉择内核局卡死（推到某轮后无可行动作） | 手牌数按轮数取，轮数大于手牌数时第 N 轮空手 | `hand_size = max(rounds, 3)` |
| 3 | 连线类断言在严格轮换下失败 | 测试假设「同一玩家可连动」 | 断言按真实轮换节奏写 |
| 4 | 路由兜底分支无证据 | 兜底路径没记录选中理由 | 兜底也写 `evidence` |
| 5 | `scan_triggers` 生命周期告警 | 借用跨过状态改写 | 先收集触发再改状态 |
| 6 | `dstart2` 被重赋值（首值无效） | 初值后被条件分支覆盖 | 去掉无效初值，单点赋值 |
| 7 | `GameSpec` 无法用于断言比较 | 缺 `Eq` 派生 | 补派生（不影响序列化格式） |
| 8 | 轮次计数 `u32` 强转 `u64` | 两处计数宽度不一致 | 统一宽度，去掉强转 |
| 9 | `required_capabilities` 漏掉非相邻重复 | `Vec::dedup` 只去**相邻**重复（`[Render, Ui, Render]` 漏网） | 保序的显式去重 + 单测（该单测同时点名校验模块路径真实存在） |

第 9 条是吸收面最值得记的一条：上游 router 的「三类可叠加」语义要求能力束**集合化**，
而 `dedup` 的语义是**相邻**去重 —— **同名函数 ≠ 同一语义**，与仓内「同名 ≠ 同一符号」同源。

### 独立审查轮（2026-10-21，非作者代理复核）发现并修掉的缺陷

派了**非本窗作者**的审查代理逐条核对 9 个文件（判据：硬规 / 状态机 / 纯度门恒绿通道 /
路由召回 / `NtGameEnv` 契约 / 注释纪律）。它用**逐字副本 + 独立编译**复现（不改正仓文件），
报出 4 个真缺陷 + 4 个口径/接线问题，本轮全部修掉：

| # | 严重度 | 症状（复现口径） | 根因 | 修法 |
|---|---|---|---|---|
| A | 高 | 抽取抉择内核终局奖励发给**输家**（复现 238/500 = 47.6% 的局） | 终局奖励无条件给「刚刚行动的人」，而赢家是另算的 | 奖励归赢家（+1.0），输家 −1.0，和棋 0.0（与另两个内核同口径） |
| B | 高 | brief 里的超长数字可触发**整数溢出 panic**（`4294967296x4294967296`），发布面 `game_generate` 直达该行 | `parse_dimensions` 不限位数 + `w * h` 裸乘 | 解析只认 1..=3 位数字；面积用 `checked_mul`（debug 不 panic、release 不回绕） |
| C | 中 | 纯度门 `information_hiding` 用**子串**判泄露 ⇒ 对手卡牌 #1 误判成泄露了 #12 ⇒ rounds ≥ 6 的卡牌游戏**恒假红** | 拿序列化文本做 `contains` 匹配（十进制前缀相同） | 改成结构化比对：视角私有手牌 id 集合 vs 对手手牌 id 集合 |
| D | 中 | `WinCondition::Fill`（填满即和棋）实际回落成「3 连判胜」 | 判胜代码只认 `Line`，其余走 `_ => 3` 魔数 | `Fill` 单独成臂：填满前不判连线胜 |
| E | 中 | `WinCondition::Score`（改名 `Tile`）文案写「合成出 N 分」，实现判的是**最大方块值** | 三个量（块值 / 累计得分 / 目标刻度）互不相干 | 变体改名 `Tile`、文案改「合成出 N 的方块即胜」、并在规格层给 `target` 上界（2^31） |
| F | 警告 | 工作流选择用「表序首个命中」，与原型的「命中数最多者胜」口径不一致，且多命中不记账 | 两个分支两套口径 | 工作流也走主导者规则 + 次要者写 `notes` |
| G | 警告 | 能力词表漏「敌人」（中文最自然的对手词）且「生成」太泛（「生成式卡牌对战」被误判成程序生成） | 词表来自上游英文词直译 | 补「敌人」；「生成」收窄为「程序生成/随机生成/生成地图/生成关卡」 |
| H | 警告 | 滑动合并的 `vals[i] * 2` 无溢出保护（块值 ≥ 2^31 时 debug panic、release 变 0 ⇒ 方块凭空消失） | 裸乘 | `checked_mul`，溢出即不合并；配合 E 的 `target` 上界让「块值不可达」成为规格层保证 |

另有两条**口径/接线**问题按「诚实记账」处理：

- `GameSessionManager::create_generated_session` 此前**零消费者**（文档却宣称
  「game_generate → game_create → game_step」链路）⇒ 现由发布面 `game_play` 真实消费
  （`game_play` 改走会话管理层，不再自己 `new` 一个 env）；`game_create` 的 spec 分支回执
  加 `hint` 说明「MCP 工具无状态」，不给出会话号冒充句柄。
- `entry/nt_mcp_server.rs` 的注释原写「走注册表 ⇒ 不会出现发布面与内部面漂移」——
  **这句是假的**：`tools/list` 的目录与 schema 仍在本文件手写（注册表只出 name/description）⇒
  注释改成实话实说（执行侧单一真源，目录侧靠快照冻结面 + e2e 名单比对兜）。

**这 4 个真缺陷都配了变异证据**（`nt_game_harness/fix_mutation_probe.py`）：
把实现改回缺陷形态 ⇒ 对应回归测试必须转红；还原后全绿。4/4 转红、还原全绿。
⇒ 纪律复现：**「我以为测住了」不等于「测得住」**——A/C 两条在写测试时都以为已经覆盖，
是变异探针把「测试照绿」这件事本身判成红的。

## 六、纯度门的变异证据（门必须先证明自己会失败）

> 依据 AGENTS.md「新门必须先证明自己会失败」＋「报 PASS 比报东西更危险」。
> 探针跑在**一次性 harness 副本**上（`nt_game/env.rs` + `nt_game/framework.rs` +
> 4 个新模块的隔离测试台），工作树**不留任何变异探针**。

每条变异改的是**实现**（不是检查的判据），跑 `purity_gate_passes_for_all_archetypes` ⇒ 必须见红。

| # | 变异（改实现） | 期望被哪项抓住 | 实测 |
|---|---|---|---|
| M1 | `setup` 的种子掺入墙上时钟 | `deterministic_reset` | 转红，且**只**红这一项 |
| M2 | `setup` 的种子掺入实例内历史（`self.turn`） | `no_wall_clock` | 转红，且只红这一项 |
| M3 | `apply_action` 的得分掺入全局计数器 | `seeded_replay` | 转红，且只红这一项 |
| M4 | `rng` 字段反序列化时被改写（状态 JSON 往返有损） | `json_roundtrip` | 转红，且只红这一项 |
| M5 | 非法动作被拒时仍改写核心状态 | `illegal_action_rejected` | 转红 |
| M6 | `player_view` 把**所有**玩家手牌塞进视角 | `information_hiding` | 转红（9 条泄露全被点名） |
| — | 全部还原 | —— | **还原后全绿**（探针没留在树里，也没改坏实现） |

**结论：6/6 变异全部被捕获 ⇒ 纯度门不存在「结构上不可能失败」的恒绿通道。**

### 一次无效变异（诚实记账）

M4 的**第一版**变异用 `#[serde(default)]` 标注 `rng` 字段 —— 该标注只在字段**缺失**时生效，
而字段一直在 JSON 里 ⇒ **变异无效**（编译通过、测试照样绿）。
⇒ 这正是仓内纪律「变异必须能编译**且命中被测分支**，否则什么也证明不了」的复现：
**「变异没让测试变红」不等于「门是好的」，先怀疑变异本身**。
改用 `#[serde(deserialize_with = ...)]`（真让往返有损）后 M4 转红。

## 七、诚实审计（没做什么 / 已知缺口）

- **`TargetRuntime::Web` 没有产物出口**：Web 只影响计划书措辞与能力束，**不产出可玩网页**。
  声明与能力不匹配 ⇒ 已登记 TODO `game-generator-web-artifact`。
- **只做 3 个内核**（占据 / 滑动合并 / 抽取抉择），上游 9 个 genre 未逐一覆盖。
  有意取舍（内核 = 转移函数形态，题材不进内核）⇒ 已登记 TODO `game-generator-archetype-coverage`。
- **纯度门是行为探针，不是形式证明**：它能证伪「同种子不同局」「状态经 JSON 往返不一致」
  「非法动作改了状态」「对手视角泄露手牌」，但**不能证明**代码里不存在任何 wall-clock 读取
  （只能说当前可达路径上无环境时间依赖）。
- **未吸收上游的引擎专属 skill**（46 个）：design-only，无消费面 ⇒ 不强接（避免造新的零读点）。
- **发布面是冻结面**：本轮从 5 改 7 ⇒ 快照由 `--dump` 从 live 重新生成（未手写），
  e2e 名单同步；这是**契约变更**，不是绕过契约。
- **上游文档里的量化声明一律未采信**：本轮只把上游当**机制来源**，
  不引用其任何「多少条规则 / 覆盖多少引擎」类计数作为我方能力证据。

## 八、待办与复评条件

- TODO `game-generator-web-artifact`：Web 运行时补 HTML/JS 导出器（同种子同局为验收口径）。
- TODO `game-generator-archetype-coverage`：按真实需求加内核（每个新内核自带纯度门 6 项 + 单测）。
- 复评条件：出现「要生成某类具体游戏」的真实需求时，才扩内核；不预先铺开。

## 九、证据与引文（逐条可核：外部文件:行 + 许可 + 我方落点）

**许可**：上游 `gamedev-skills/awesome-gamedev-agent-skills` 为 **Apache-2.0**
（证据：`LICENSE:1-3`「Apache License / Version 2.0, January 2004 / http://www.apache.org/licenses/」；
仓库根 `LICENSE` 全文 201 行；另经 shields.io 与 raw 双向取证，见 §一）。
**取源方式**：URL-only（raw.githubusercontent.com 零克隆），
base = `https://raw.githubusercontent.com/gamedev-skills/awesome-gamedev-agent-skills/main/`。

### 路由轴（引擎 → 概念 → 类型 → 流程）

- 源：`router/SKILL.md:47`（Apache-2.0）—— 「Scan for the highest-confidence signal; **choose exactly one** engine. Stop at the first match.」
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_brief.rs:610`（`GameRouter::detect_runtime`：文件信号优先于文本信号，至多一个目标运行时）
- 源：`router/SKILL.md:178-180`（Apache-2.0）—— 「Exactly one engine skill set; add the disciplines the task needs and usually **at most one** genre. Workflows attach independently.」
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_spec.rs:127`（`Archetype::default_spec`：原型只给默认参数，至多一个原型；工作流独立可叠加）
- 源：`router/SKILL.md:40`（Apache-2.0）—— 「**Compose** — order: engine fundamentals → discipline concept → genre glue → workflow.」
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_plan.rs:369`（`build_sections`：计划书七节按同一顺序逐项列出接哪些既有模块）

### 棋盘/规则内核（板面即真源、先验后提交）

- 源：`skills/genres/puzzle/SKILL.md:35`（Apache-2.0）—— 「**Board model** — a grid of cells holding pieces; the single source of truth (logic, not visuals).」
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_spec.rs:127`（`GameSpec` 是唯一真源；核心状态可序列化）
- 源：`skills/genres/puzzle/SKILL.md:36`（Apache-2.0）—— 「Move input — swap, push, drag, rotate, or place; **validate legality before applying**.」
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_synth.rs:522`（`SpecGame::validate_action` 是唯一防线）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_synth.rs:592`（`SpecGame::apply_action` 只在校验通过后改状态）
- 源：`skills/genres/puzzle/SKILL.md:120`（Apache-2.0）—— 「**Unseeded refill RNG** → can't reproduce a level … Seed it.」
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_synth.rs:1131`（`run_purity_gate`：`seeded_replay` / `deterministic_reset` 两项直接证伪「同种子不同局」）

### 资产清单与来源追溯

- 源：`skills/disciplines/create-game-assets/SKILL.md:22-23`（Apache-2.0）—— 「list every required asset, state, variant, size, pivot, collision role, **source, license**, and approval status.」
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_plan.rs:98`（`AssetManifest` / `AssetEntry`：含来源、许可、批准状态）
- 源：`skills/disciplines/create-game-assets/SKILL.md:41-42`（Apache-2.0）—— 「**Record provenance.** Keep the source URL/tool, license or generation note, edit history, and restrictions beside the manifest.」
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_plan.rs:237`（`GamePlan::to_markdown`：计划书第⑥节把资产出处与许可写进正文）

### 快速原型（先灰盒、其余为桩）

- 源：`skills/workflows/prototype-fast/SKILL.md:63`（Apache-2.0）—— 「Only the CORE VERB is real. Visuals are primitives; systems are stubs.」
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_synth.rs:1131`（纯度门只测**逻辑内核**，不假装有渲染/资产；计划书第⑧节把未实现的部分写成待接模块）

### 发布面接线（本仓内部，非上游）

- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/mcp.rs:461`（`GameGenerateTool`：brief → 规格 + 计划书 + 纯度报告）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/mcp.rs:497`（`GamePlayTool`：无头推演一局）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/mcp.rs:667`（`GameSessionManager::create_generated_session`：会话层唯一入口）
- 落点：`neotrix-core/src/entry/nt_mcp_server.rs:68`（`tool_catalog`：发布面 7 工具，描述取自注册表）
- 落点：`neotrix-core/src/entry/nt_mcp_server.rs:255`（`game_dispatch`：派发经 `GameToolRegistry`）
- 参考：`config/mcp-tools-snapshot.json`（冻结面快照，由 `plugins/scripts/check-mcp-schema.sh --dump` 从 live 生成，非手写）

### 明确**未**引用的上游内容（诚实边界）

- 源：`README.md:124-143`（Apache-2.0）—— 46 个引擎专属 skill（Godot/Unity/Unreal/…）为**引擎 API 手册**，
  与本仓「引擎中立 + 已有模块接线」的路线不同 ⇒ **未吸收**（只在本节留档，便于日后复核）。
- 源：`README.md:10`（Apache-2.0）—— 上游自述「74 skills」等计数类声明，本轮**未采信**为我方能力证据。

## 证据/引文

1. https://github.com/Cranot/super-hermes (熔炼自原列表)：核心机制已熔炼到 nt_ecc_integration.rs
2. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs (line 20-60)
3. 落点：desktop-ui/src/star-atlas-viewer.tsx (line 1-80)
4. 落点：TODO.yml 已更新为 completed
5. https://github.com/stanford-oval/storm (本次新吸收)：研究代理系统已熔炼到 nt_cron_gate.rs
6. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_cron_gate.rs (line 1-80)
7. 落点：docs/architecture/absorption/ABSORPTION-STANFORD-OVAL-STORM-2026-10-27.md (证据文档)
