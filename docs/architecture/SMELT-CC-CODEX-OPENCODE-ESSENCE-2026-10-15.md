# 三源精华熔炼：Claude / Codex / OpenCode 最优代码架构（2026-10-15）

> **性质**：CC-H/CX-X 任务表（`TASKLIST-NEOCODE-TUI-IMAGE-FUSION-2026-10-15.md §CC/CX`）的**架构收口** —— 把三源机制压榨成不打架的一套：同一能力只许一个主人（治聚焦冗余）、同级模块按五簇归位（治扁平缺陷）、每条机制只许落在自己的域（治跨域错位）。
> 三病判据沿用 `ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md`（修裁判/结构可失败/真重复组/零读点）；首轮 dsh-TUI 三机制与 E/N/Z 系列不重复，本篇只收**三源交叉处的新结论**。
> **目标三字**：智能（懒加载＋食谱＋上限熔断）· 标准（开放 skill 标准＋单主表＋schema 配置）· 高效（零重复＋预算先行＋O(可见窗)）。
> 方法：URL-only 零克隆；Claude 本体 proprietary 只取公开文档形状；Codex Apache-2.0、OpenCode MIT（仓库 LICENSE 为准，逐字落地前复核），本篇**零逐字复制**。

---

## 1. 三源精华压榨表（一源一行精华，不列已收录项）

### Claude（`code.claude.com/docs/en/{hooks,skills,permissions}`）

| # | 精华一句话 | 锚点 | 我方对位 | 取舍 |
|---|---|---|---|---|
| CL-1 | 求值序 deny＞ask＞allow，专度**不改序**；裸工具名 deny = 移出模型上下文（`EndConversation` 除外） | permissions「Rules are evaluated in order…specificity doesn't change the order」+ Bare-name removal | `can_act` 二值 → 三值（§6 决策⑦ `Ask{rule,reason}` 已批已落） | ✅ 求值序进 D3；Ask 三态 once/always/reject 并入 W8 尾巴 |
| CL-2 | Bash 规则是**文本匹配**不是安全边界（`git -C . push` 绕过、`sh -c` 另形调用）；真边界是 sandbox | 「What a Bash rule doesn't match」+ sandboxing 指引 | `path_in_workspace` 纯词法（CX-X5 同律） | ✅ 注记进域契约，不新建制 |
| CL-3 | hooks 是**数据**不是执行：33 事件（三节律＋Standalone）＋5 handler 型＋逐事件 matcher 对象＋timeout 缺省表，会话级 `once` 只许 skill 携带 | hooks reference 全表 | N1（10 事件）→ CC-H2/H3/H4/H5/H10 | ✅ 已立项，不重复 |
| CL-4 | skill 是**懒加载的能力**：body 只在命中时进上下文（长引用零成本待用）；frontmatter 20 字段但跨工具只认 6 字段；消解 enterprise＞personal＞project、替 bundled 不替别名 | skills「body loads only when used」+ Agent Skills 标准 + 消解表 | neobot `nt_skills.rs:51-94`（解析 ✅）→ CC-H6（消解表） | ✅ 解析不动，只建消解 |
| CL-5 | `/verify+/run` 食谱闭环：跑通→记录 what-worked→提交 skill→后 runs 照食谱；跑偏才改文件；pre-commit 门三条件 | skills「Run and verify your app」+ commit 前置三条件 | N4 → CC-H8 | ✅ 已立项 |
| CL-6 | 答复可附言（Tab 留言随裁决走）、`/permissions` turn 内即时生效 | comment-on-answer + `/permissions` live-edit | TUI 浮层（L 系） | ✅ 记入 L 系验收，不单独立项 |

### Codex（`openai/codex` Apache-2.0＋社区矩阵；`developers.openai.com` 匿名 403 如实缺）

| # | 精华一句话 | 锚点 | 我方对位 | 取舍 |
|---|---|---|---|---|
| CX-1 | **矩阵即产品面**：沙箱×审批两轴正交（read-only/workspace-write/danger × untrusted/on-request/on-failure/never），Auto 预设只是其中一格 | 社区三预设表＋granular 六键 | E5 Preset 三档 → CX-X1（`Sandbox/ApprovalPolicy` 纯枚举＋组合表） | ✅ 已立项 |
| CX-2 | `codex exec --sandbox` 非交互 parity：headless 下 ask→deny，无静默放行 | exec 文档＋W8 顺序锁 | E3 委派 → CX-X2 透传 | ✅ 已立项 |
| CX-3 | 托管熔断：`allow_managed_hooks_only` 只认 `requirements.toml`，放错文件即无效 | config 生命周期 | CX-X3 一谓词 | ✅ 已立项 |
| CX-4 | Landlock 级强制才是真边界；trust 定审批**不定**沙箱 | sandbox 实现注记 | CX-X5 注记 | ⛔ 不建模块 |

### OpenCode（`anomalyco/opencode` MIT＋`opencode.ai/docs/{agents,permissions,keybinds}`，2026-10-14 实取）

| # | 精华一句话 | 锚点 | 我方对位 | 取舍 |
|---|---|---|---|---|
| OC-1 | **两级求值**：跨表 deny/ask/allow 定性，表内 glob **last-match-wins**（`"*"` 通配先行、精确后置）—— 与 Claude「专度不改序」**正交不打架**（见 §3 D3 最优解） | permissions「last matching rule winning」+ agents task permissions 同律 | `can_act` 求值器 | ✅ D3 两级求值（本篇核心综合） |
| OC-2 | `external_directory` 独立键：出工作区路径**另行显式放行**，与工具规则解耦；`~` 展开只改写法不改归属 | permissions external-directories | jail 同律（`nt_workspace::check_rel`＋`join_workspace` 双保险） | ✅ D4 一键（纯谓词） |
| OC-3 | `doom_loop`：同一工具调用连续 3 次完全相同输入即触发（默认 ask）—— **卡死检测是权限事件**，不是日志事后看 | available-permissions `doom_loop` | run_facts/retention（只记不拦） | ✅ D5 纯计数器（3 冲程），喂权限层 |
| OC-4 | ask 三 outcome：`once`（本次）/`always`（**本 session**，工具给建议模式）/`reject` —— `always` 的有效期=会话，与 Claude 文件改批准同律 | What "Ask" Does | W8 Ask 三态尾巴＋`nt_panel` 版本不变量 | ✅ 并入 D3 验收 |
| OC-5 | `--auto`：deny 照拦，只把 ask 改自动放行＋输入框 `auto` 弱指示 —— auto≠bypass，且必须有指示器 | auto-mode | Preset 扩展（§6 Ask 落后下一步） | ❓ PROPOSED（D9，待拍板延续） |
| OC-6 | agent 画像表：mode（primary/subagent/all）＋permission 画像＋model＋steps 上限＋hidden＋color；Tab 切主、@ 唤子、`<leader>+Down/Right/Left/Up` 穿父子会话；deny 子 agent 即移出 Task 描述（模型不尝试＝Claude bare-deny 同律） | agents 全页（build/plan/general/explore/scout/compaction-title-summary 三隐藏系） | Preset＋keymap＋L2（子会话） | ✅ D6 画像纯表＋D7 隐藏统一律 |
| OC-7 | `steps` 上限：agent 最多迭代轮数，超限转摘要 —— **成本控制是画像字段**，不是事后账单 | agents steps | CostTracker（事后）＋retention | ✅ D6 同表（画像含 `steps`，执行面计数） |
| OC-8 | leader 键：`ctrl+x` 前缀＋2000ms 超时＋`"none"` 显式禁用＋which_key；桌面端 readline/emacs 编辑集内置 | keybinds 全表（~100 动作按 session/model/messages/input/dialog 域分组） | L18 keymap（三拒 ✅） | ✅ D8 前缀 token＋禁用值（默认不绑定，避与已发 `Ctrl+X` 撞车，见 §4） |

---

## 2. 最优架构（目标态）

```text
会话日志（唯一真源：neobot store + JSONL 事件）
  → 纯规则投影（nt-neocode-rules：零 I/O·零模型·零文件读；五簇见下）
  → 宿主装配（nt_surface：SurfaceKind 闭合枚举；宿主拥有几何/分栏/预算）
  → 唯一渲染（nt_tui_app v2 + nt-term-viz + nt-tui_theme；⛔ 第三渲染器禁令沿用）
  → ANSI 终端（OSC11/Kitty-Sixel/SGR-鼠标/焦点上报探测，全败回文本）
执行面（bin/TUI/engines：派生进程·读文件·调模型·落盘）┆ OS 强制（沙箱/Landlock：真边界）
模型侧（classifier/auto-review：建议权，无裁决权）
```

五簇（逻辑分组，**零搬目录** —— D2 只加 `lib.rs` 簇注释，治扁平不制造 diff）：

| 簇 | 成员（既有 ✅ / 新增 ▶️） | 主任（单主） |
|---|---|---|
| 输入 | input✅ held✅ gate✅ esc✅ undo✅ focus✅ keymap✅ complete✅ picker✅ launchpad✅ sidepanel✅（L15 意图路由需 crossterm 类型，放纯 crate 即错位 → 归 W3 执行面，不建模块） | `nt_neocode_input` 族：字节→意图 |
| 政策 | permission✅ hooks✅ hook_run✅（H10 已并入，无独立 hook_policy） skill✅ agent✅（＋D7 helper） doom✅ config✅ retention✅ instructions✅ theme✅ | `nt_neocode_permission`：给定画像＋风险→裁决 |
| 会话 | source✅ migrate✅ import_map✅ compact✅ trajectory✅ trace_query✅ replay✅ truncate✅ sessions▶️（L1） | `nt_neocode_migrate` 系：确定性 id＋边界 |
| 计量 | status✅ notify✅ toolcard▶️ markdown▶️（含 fence 占位） | `nt_neocode_status`：只读投影 |
| 图像 | img_probe▶️ img_stage▶️（预算常量同模块） | `nt_neocode_img_stage`：token＋预算唯一主 |

单主表（聚焦冗余的杀虫剂 —— 新立项先查表，主人已存在即强化，禁立平行）：

| 能力 | 唯一主 | 禁区（已备案的第二主/候选） |
|---|---|---|
| 权限纯判定 | `nt_neocode_permission`（会话 UX 门） | 同站另两门各有主人：neobot `nt_policy`＝agent 回路工具门（ToolName 键，`nt_agent.rs:1138,1705` 活消费）；shield `policy.rs`＝内核动作门（action 串键＋单调收紧＋网络域，`safety_kernel.rs:299-313` 活消费）；`human_approval` 是记录型非裁决器 —— D10 已裁决三者非冗余，见 §4 |
| skill 解析 | neobot `nt_skills` | 消解归 `nt_neocode_skill`，禁第二解析器 |
| hook 匹配 | `nt_neocode_hooks` | 执行（派生/HTTP/MCP）禁入 rules crate（CC-H3 纯数据） |
| 会话真源 | neobot store（convos/messages） | TUI 只持投影（dsh 律）；`last-used/pins` 文件归 sessions 模块 |
| 计量 | `nt_neocode_status`＋L0 `CostTracker` | neobot ledger/quota 在途只读（W7） |
| 主题语义 | `nt_tui_theme` | `nt_neocode_theme` 只做 precedence＋校验纯表（F1/F2） |
| 图片读 | `nt_vision`（魔数＋4MiB） | 显示归 img_stage＋TUI（I7）；prompt 永无 base64（I2） |

---

## 3. 三病防治（判据＋门＋落点）

- **聚焦冗余**：判据「同一能力两主」→ 门「立项先 `grep` 单主表，无主人才可建，有主人即强化」（G1 自证沿用：去守卫必红）；本架构落点＝上表 7 行。已知三权限站点（`nt_policy` bash 黑名单 / shield approval / `can_act`）由 D10 裁决 —— §6 决策⑦（Ask＋bash 默认问）已把 neocode 侧钉在"默认问"上，裁决时以它为锚。
- **扁平缺陷**：判据「同级＞8 无簇」→ 门「36 模块按五簇注释分组（审计校准：初稿写 22 系旧基线），新增模块必须写簇归属行」；零搬移（搬目录是结构性改动，另行 `cargo clean＋build×2` 窗口）。OpenCode ~100 keybind 按 session/model/messages/input/dialog 分域是同律旁证（OC-8）。
- **跨域错位**：判据「某域断言别域的事」→ 四域契约（纯规则禁 I/O·模型·读文件；执行禁替 OS 强制做保证；OS 强制是唯一真边界；模型侧只有建议权）；已备案 CX-X5（词法≠边界）＋CC-H9（Bash 文本≠边界）＋I2（base64 永不进 prompt）；新增 D3/D5 验收各带一条反例单测（`git -C . push` 绕过、`echo $(date)` 照跑、同工具×3 触发）。

---

## 4. 增量任务（D 系列，接 CC/CX 之后；R-P79 消费者同表，G1–G4 沿用）

> 审计 2026-10-15：D1/D2/D3/D4/D5/D6（＋D7 helper）✅ DONE（lib，落账见 `EXEC-PLAN-NEOCODE-FUSION-2026-10-15.md` §5）；D7 描述过滤留 W3；D8–D11 open。下表 ▶️ TODO 中已落袋者以落账为准，不逐格改（防表账双写漂移）。

| # | 任务 | 状态 | 落点 | 验收 |
|---|---|---|---|---|
| D1 | 单主表门：上表 7 行进 `lib.rs` 头注＋立项检查清单（`grep` 单主表→无主人才建） | ▶️ TODO | `nt-neocode-rules/src/lib.rs` 文档 | 新模块缺簇归属行即 review 红（人工门，先不写脚本） |
| D2 | 五簇注释分组（零搬移）：`lib.rs` 按输入/政策/会话/计量/图像五段重排 `pub mod`＋簇头注 | ▶️ TODO | 同上 | `cargo check/test -p nt-neocode-rules` 双绿即收 |
| D3 | **两级求值**（最优解综合）：L1 跨表 deny＞ask＞allow（CL-1）× L2 表内 last-match-wins（OC-1）＋ask 三 outcome（once/本次·always/会话·reject，OC-4）＋deny 即隐藏（CL-1 bare-removal × OC-6 task-deny 统一律） | ▶️ TODO | 强化 `can_act`（求值器）＋`Approval` 扩展 | 反例：`Bash(git * main)` 警告态（`*` 前置子命令）专测；隐藏后模型侧零尝试（描述移除断言） |
| D4 | `external_directory` 独立键（出工作区另行显式放行；`~` 只改写法） | ▶️ TODO | `path_in_workspace` 旁一谓词 | jail 双保险测试沿用 |
| D5 | `nt_neocode_doom`：同工具＋完全相同输入连 3 次→触发（默认 ask；纯计数器，禁自带阻断） | ▶️ TODO | 新模块（政策簇）→ permission 消费 | 2 次不触发/第 3 次触发/输入差一字节即重置 |
| D6 | `nt_neocode_agent` 画像纯表：mode/permission 画像/model/steps/hidden（build 配 FullAccess＋steps 缺省；plan 配 Plan＋edit/bash ask；explore/scout 只读；compaction/title/summary 隐藏系→映射 compact/status/notify；scout 托管缓存→映射 migrate/source 只读） | ▶️ TODO | 新模块（政策簇） | 画像 fixture roundtrip；steps 超限转摘要由执行面计数（画像只给数） |
| D7 | deny-隐藏统一律：permission deny 的工具/子 agent 从模型可见描述中移除（CL-1 × OC-6 同一律的两面） | ▶️ TODO | permission＋agent 画像联动 | 描述快照 diff 单测 |
| D8 | leader 前缀 token＋`"none"` 禁用＋2000ms 超时（概念采纳；默认**不绑定** leader 键 —— 已发 `Ctrl+X`（dsh 传承：停后台）优先，避撞车；`session_timeline <leader>g` 等动作先进表、无键） | ❓ PROPOSED | `Keymap` 扩展（政策/输入交界，先设计） | 固定键冲突拒绝沿用三拒 |
| D9 | `--auto`（deny 照拦＋ask 转自动＋输入框弱指示）：§6 Ask 落地后的下一步，需拍板（分类器缺席时 auto＝allowlist 明示放行，其余仍问） | ❓ 待拍板 | Preset 扩展 | 与 W8 同一拍板包 |
| D10 | 三权限站点裁决 ✅ 已裁决（读码 2026-10-15） | neocode rules 会话门 →（若有后端会话）neobot 工具门 → shield 内核门；Deny 任一处即拒；Ask/RequireConfirmation 走确认链（reason 合并；`RequireConfirmation`≈`Ask(Once)`，reason 载荷差已注记） | 非冗余：三门键不同（ToolName／action 串／risk×preset）、执行点不同、除 neocode 外皆活；W3-B14 只碰 neocode 门，深链归各主；TTL 语义宿主待查（`approval_workflow` 已退役），本裁决不定 TTL |
| D11 | tui.json/`$schema` 对等：`nt_neocode_config` 加 schema 注释导出（不断 TOML 真源，W7 单源律保留） | ❓ PROPOSED | config 扩展 | schema 漂移即红（由 config 单测生成） |

执行序：P0＝D1→D2→D3→D4→D5→D6（全纯规则零依赖）；P1＝D7→L 系接线（TUI 描述移除＋ask 三态浮层）；P2＝D8/D9/D10/D11＋L2 子会话＋auto 分类器远景。
下一窗口第一动作：`cargo check -p neotrix --bin neocode` 绿→D1/D2（文档零风险）→D3；红→他窗即停。

---

## 5. 许可与未闭合

- Claude proprietary：形状＋判定表可取，零逐字；Codex Apache-2.0 / OpenCode MIT：重写＋重取证，逐字落前复核 LICENSE＋补 NOTICE。
- `developers.openai.com` 匿名 403（CX 矩阵以仓库＋社区交叉为准）；OpenCode v2 docs 与 v1 键位并存，D8 以 v1 `tui.json` 实表为准。
- 本篇新增 2 模块（`nt_neocode_agent` 画像、`nt_neocode_doom` 计数）＋ 0 移动；目录重排（若日后真搬五簇成目录）是结构性改动，走 `cargo clean && cargo build ×2` 窗口，本篇不做。
