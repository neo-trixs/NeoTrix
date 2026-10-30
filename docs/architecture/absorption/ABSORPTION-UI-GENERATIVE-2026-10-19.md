# UI 生成式熔炼（Generative UI）— 2026-10-19：nsh/nanoui 接线 + 新源登记 + 复提去重（19 源）

> **输入**：19 条用户裸 URL（连续投喂；含补充批 5 条：last30days / browser-act / layerfs / snapcn / super-hermes）。**主目标**：迭代 NeoTrix UI 框架，方向 = **Generative UI**（模型输出组件树 → NeoTrix 渲染）。
> **方法**：URL-only 熔炼（NTS-B10）——零克隆、raw 取证（许可主路径 `raw.githubusercontent.com`）、化为已有优先。
> **证据级**：§2 机制为 **crate/README 实读 + 本机实跑测试**；§3 为 **README 级（PROSE-ONLY，未克隆未跑其代码）**；§4 为记录对账（复提去重）。
> **本篇关键增量**：`longbridge/nsh` 于同日 [`ABSORPTION-USER-BATCH-9-2026-10-19.md`](ABSORPTION-USER-BATCH-9-2026-10-19.md) §2.6 曾是 **C（README 级登记）**；本会话深读 crate 级机制并把**布局机制接到生产**（F9 OpenUI 围栏）⇒ 判定从 C **升级为接线**。

---

## §1 源清单与许可（19 条，raw 实测 2026-10-19）

| # | 源 | ★（抓取时点） | 语言 | 许可（raw 实测） | 本轮判定 |
|---|---|---|---|---|---|
| 1 | `longbridge/nsh` | 198 | Rust+TSX | Apache-2.0（raw `LICENSE-APACHE` 直读；API 报 NOASSERTION 系文件名——raw 主路径胜） | **接线（F9）** |
| 2 | `justrach/nanoui` | 178 | Zig | MIT（raw+API 双证） | **接线（F9，同一落点）** |
| 3 | `openbin-ai/binny` | — | Go | **AGPL-3.0**（raw 直读） | ⛔ 设计级（禁抄码） |
| 4 | `google-research/harness2` | — | — | Apache-2.0 | **复访**（BATCH-19 维持，§4） |
| 5 | `WeZZard/secretary` | 3 | (无声明) | MIT（raw 直读） | 登记 + 对照（§3.2） |
| 6 | `Cookiezisg/Anselm` | 8 | Go | Apache-2.0（raw+API 双证） | 登记 + 对照（§3.3） |
| 7 | `K-Dense-AI/scientific-agent-skills` | 47701（repos.csv 登记时点） | Python | MIT-DESIGN-ONLY（`absorb-2026-10-06`） | **复访**（§4） |
| 8 | `siddontang/tisona` | 3 | JavaScript | Apache-2.0（raw+API 双证） | 登记 + 对照（§3.4） |
| 9 | gist `yibie/9c4003cc2c4e29823bf64804622e004a`（folders-as-code） | — | Markdown | ⛔ **无 LICENSE 声明**（gist 无许可证机制）⇒ DESIGN-ONLY | 登记（§3.5） |
| 10 | `DietrichGebert/ponytail` | 167275 | JavaScript | MIT | **复提去重**（§4） |
| 11 | `mattpocock/skills` | 296563 | Shell | MIT | **复提去重**（§4） |
| 12 | `bilawalsidhu/gods-eye-view` | 58047 | JavaScript | NOASSERTION（batch-16 已核：MIT 码 / 数据 CC-BY-NC-SA carve-out） | **复提去重**（§4） |
| 13 | `affaan-m/ECC` | 283478 | JavaScript | MIT | **复提去重**（§4） |
| 14 | `chenxiachan/textfold`（formerly PaperFold） | 365 | Python | Apache-2.0（raw LICENSE 直读 + NOTICE；API 双证） | **B 提名**（§3.6） |
| 15 | `mvanhorn/last30days-skill` | 64688 | Python | MIT（raw+API 双证） | **复提去重**（§4） |
| 16 | `browser-act/skills` | 6170 | Python | MIT（raw+API 双证） | 登记 + 对照（§3.7） |
| 17 | `Ephemeral-AI-Lab/layerfs` | 798 | Rust | MIT（BATCH-19 raw 实测） | **复提去重**（§4） |
| 18 | `shadcn-labs/snapcn` | 480 | TypeScript | MIT（raw+API 双证） | 登记 + 对照（§3.8） |
| 19 | `Cranot/super-hermes` | 498 | PowerShell | MIT（2026-10-07 全文核验） | **复提去重**（§4） |

★ 为 API 抓取时点值，**不作吸收优先级信号**（对齐 batch-9 §4.4）；本会话内数分钟内已见漂移（ponytail 167254→167275），此即「快照非真相」实证。

---

## §2 主熔炼：nsh + nanoui 机制 → F9 OpenUI 围栏（本会话唯一取码动作）

### 2.1 外部机制（实读级证据）

**nsh**（crate 实读）：`nsh-core/reactive.rs` = Solid 1.9 式信号图（Signal/Memo/Effect、arena+generation）；`grid.rs` 走 taffy 解析 CSS grid/flex；README 三律：「hot updates that preserve state」「model-readable documentation（llms.txt）」、TSX 运行时可加载**签名包**插件。

**nanoui**（README 实读，Zig）：immediate-mode（view = f(state)，每事件重跑）；「Widgets answer from the previous frame's layout」（布局来自父容器）；flex grow/shrink；**无窗口可测**。

### 2.2 落点矩阵（四字段）

| Source pattern（来源） | 我方落点 (file:line) | 判定 | 消费者/证据 |
|---|---|---|---|
| **布局从父容器取宽**（nsh taffy flex/grid；nanoui prev-frame layout） | `nt_openui.rs:115 render_at_width`（Row 列分配 / Text 折行 / Chart 条长缩放 / Card 边框全按 width 算）；`nt_tui_app.rs:3265 transcript_lines(.., width)` 透传，生产调用 `nt_tui_app.rs:3428`（`area.width as usize`） | **接线** | `test_openui_fence_honors_transcript_width`（窄/宽两帧换行数不同）+ `render_at_width_*` ×5 |
| **模型可读组件文档**（nsh llms.txt / 生成式 `.d.ts`） | 线上格式 = **tagged JSON**（`nt_openui.rs:42` `#[serde(tag="type", rename_all="snake_case")]` —— serde 即规范真源）；`markdown.rs:79 classify_fence` 加 `openui` ⇒ `FenceKind::OpenUi`（`nt_tui_app.rs:3352`） | **接线** | `parse_accepts_tagged_json_tree` + `parse_roundtrips_via_serialize`（序列化往返等价） |
| **immediate-mode：view = f(state)**（nanoui） | `render_at_width` 纯函数（无状态、无 I/O、无 unsafe）；每帧由转录重算 | **强化（对照）** | 纯函数纪律；`render_at_width_clamps_to_min` |
| **解析失败不谎画**（我方既有律，F7/F8 同） | 围栏渲染失败 ⇒ **原文回退**（开/收栏 dim、内容 meta——与替换前逐行同律） | **接线** | `test_openui_fence_fallback_keeps_raw_on_bad_json` |
| **热更新保留状态**（nsh「hot updates that preserve state」） | 📋 路线图：`apply_patch` 未接线（重评条件 = 出现**非追加式** UI 更新消费者；当前唯一消费者 TUI 转录为追加式——见 `nt_openui.rs` 模块文档） | 路线图 | 模块文档 §路线图 |
| schema_prompt（模型先出 schema 再填） | 📋 路线图（同条件：无生产消费者；重评点写入模块文档） | 路线图 | 同上 |
| **reactive signal graph**（nsh `reactive.rs`） | TUI 有 repaint 调度（`NtRepaintCause` / `request_repaint`）；细粒度依赖图 = 无对应物 | 对照 | — |
| **签名 TSX 插件包 + 宿主沙箱**（nsh） | ❌ **拒**：与 `neotrix-neobot::nt_surface::SurfaceKind`（闭合枚举：Sidebar/Conversation/Statusline；宿主只渲染本表声明过的面）+ `assemble_with_plugins`（装配期门）的纪律相反——「插件自绘 UI」不在架构面（同 `nt_desktop_shell.rs:915-934` 对 mygo `ui` 工具包的拒绝先例） | 拒 | `nt_desktop_shell.rs:915,918,934` |

### 2.3 落点文件（3 个 .rs，全部本会话内改 + 实跑验证）

| 文件 | 改动 |
|---|---|
| `neotrix-core/src/l1_action/nt_openui.rs` | 150→529 行：serde tagged 真源（`:42`）、`parse`+`OpenUiError`（`:92`）、`MIN_RENDER_WIDTH=8`（`:100`）、`render_at_width`/`wrap_text`/`wrap_line`/`pad_to`（`:115`）；旧 `render` 保留（兼容面，行为被既有测试钉住） |
| `neotrix-core/src/l1_action/nt_tui_app.rs` | `FenceKind::OpenUi` + `of` 臂；`fenced_block_lines(.., width)`（`:3341`）；`render_openui_ascii(source, width)`（`:3374`）；`transcript_lines(.., width)`（`:3265`）从实录区真宽透传 |
| `crates/nt-neocode-rules/src/nt_neocode_markdown.rs` | `FenceLang::OpenUi`（`:28`）+ `classify_fence` 分支（`:79`）+ 测试（`:244-245`） |

### 2.4 验证证据（本机实跑 2026-10-19）

| 命令 | 结果 |
|---|---|
| `cargo test -p neotrix --lib nt_openui` | **16 passed**（5 旧保留 + 11 新，0 failed） |
| `cargo test -p neotrix --lib nt_tui_app` | **101 passed**（含 3 新 F9 接线/回退/宽度证明 + mermaid/latex/transcript 全回归） |
| `cargo test -p nt-neocode-rules`（全量） | **481 passed**（含 2 新 openui 分类断言） |
| `cargo test -p neotrix --lib`（全量档） | **14232 passed / 1 failed / 41 ignored**；唯一 fail = `gateway::tests::test_egress_observer_jsonl_roundtrip` —— 属**他窗 WIP 中间态**（`gateway/observability.rs` 当时未提交在改），**隔离复跑已过**（`1 passed`）；非本会话改动面 |

F9 接线证明的变异粒度：把 `fenced_block_lines` 的 `FenceKind::OpenUi` 臂摘成恒 `None` ⇒ `test_openui_fence_renders_components_replacing_source` 必红（断言源 JSON 被替换、组件上屏、样式形状）；把 width 透传摘掉 ⇒ `test_openui_fence_honors_transcript_width` 必红。

### 2.5 二批并行修复（同日 2026-10-19：冒烟发现 ×2 + 工具缺陷 ×1）

**(a) Demands 入档折叠毁围栏源。** `nt_tui_app.rs` Demands 臂原对每行无条件 `fold_long_line`；模型单行长 JSON（> `FOLD_LIMIT`=1000）入档即被截 `… N chars folded` ⇒ OpenUI 解析必败、只能原文回退（组件永远不上屏 = F9 主路真实失效）。修复：围栏态用与渲染侧同源 `MdStream` 逐行判定——**围栏内行原样入档**、围栏外行照折（replay 契约不变）。边界：跨窗未闭合围栏按窗新起态（模型整轮成对输出是常态；渲染侧全量重扫兜底）。

**(b) 实录内区宽直传外宽。** `render_transcript_app` 把 `area.width`（外宽）直传 `transcript_lines`，而 List 带 `Borders::ALL` ⇒ 内区 = 外宽−2，OpenUI 卡片按外宽渲染、右边框被裁 2 列。修复：改走仓内正典 `block.inner(area)`。

**(c) 真实失败态冒烟 ×2 新增。** `test_openui_smoke_realistic_model_output_dashboard`（多组件 pretty JSON 全链：卡/行/图表上屏、源 JSON 不上屏）、`test_openui_smoke_truncated_model_output_falls_back_raw`（半截 JSON 带收栏 + 未完 JSON 无收栏 ⇒ 原文回退、不吞行）。

**(d) 工具面缺陷（同批顺带）：dry-run 谎报。** `neotrix-experience absorb-node --dry-run` 早退于去重检查之前（`exp_absorb.rs` 旧序）⇒ 恒报 `would_insert`、`duplicated` 恒 0。**本批同 payload 实测**：dry-run「11 inserted, 0 duplicated」vs 实跑「10 inserted, 1 duplicated」（`browser-act/skills` 命中既有节点 `c2070cbe-…`）。修复：抽出 `url_exists()` 作两分支**共用判据** + 批内重复集；裁决计数经 `AbsorbNodeReport` 返回值化（供测试断言）。新测试 `test_absorb_node_dry_run_reports_duplicate_faithfully`（既存 URL ⇒ (0,1)；批内重复 ⇒ dry-run 与实跑同报 (1,1)）。⚠️ 附注：`external-absorption/SKILL.md` 存有同症状历史记录（Cycle 1208「38 源 dry-run 全显示 would_insert」归因「并发竞态」），该次走的是**已不存在**的 Python 管线（`kb_batch_absorb.py`），证据不足以合并归因，仅并列存档。

**验证（本机实跑，二批）**：

| 命令 | 结果 |
|---|---|
| `cargo test -p neotrix --lib nt_tui_app` | **105 passed**（101 旧 + 4 新），rc=0 |
| `cargo test -p neotrix --lib nt_openui` | **16 passed**，rc=0 |
| `cargo test -p neotrix --bin neotrix-experience` | **24 passed**（含新忠实性测试），0 failed |
| pinned `test_transcript_fold_long_window_line` | 绿（围栏外长行照折，豁免未越界） |

**变异证明（三探针同批，探针跑完即还原）**：
- **A+B 红**（干净 worktree `f9-red-ab-2026-10-19` @ `d4634d5ab` + 本批文件 byte 植入；注入 `post-check=3`）：`cargo test --lib nt_tui_app` = **103 passed / 2 failed**，恰两目标（`test_openui_smoke_long_single_line_survives_ingest_fold` + `test_openui_smoke_transcript_frame_right_border_fits`），rc=101（19:59:05）。
- **C 红**：`cargo test --bin neotrix-experience test_absorb_node_dry_run` = **1 failed**，恰目标（`test_absorb_node_dry_run_reports_duplicate_faithfully`）——panic `tests.rs:232:13: dry-run on existing URL must not claim would_insert`（left:1 / right:0），rc=101（20:11:18）；panic 签名与主树首链 [6] 逐字一致（双源互证）。
- **还原复绿**：`nt_tui_app` = **105 passed / 0 failed**（rc=0，20:04:36）；bin 全量 = **24 passed / 0 failed**（rc=0，20:11:16）；探针还原 `probes=0`，固定态 hash 守恒。
- ⚠️ 过程注：Plan C 首轮 W3/W7 未编译（worktree 基座缺 `experience.rs:326` callsite 适配的 E0308）——本修复集实含**第 5 文件** `experience.rs`（`AbsorbNodeReport` 调用点，由他窗提交 `da9d93834` 补齐主树）；salvage 轮补丁后重测如上（详见交接 §10.5）。

---

## §3 新源登记矩阵（README 级）

### 3.1 openbin-ai/binny（AGPL-3.0 ⇒ ⛔ 禁抄码，设计引用）

**身份**：自托管自主研究 agent；triage→investigate→draft 循环；预算/检查点/恢复；Docker 沙箱（无网、只读根、降权）；自主模式分级；「既有报告 = 待核主张非事实」。

| Source pattern | 我方映射节点 | 判定 |
|---|---|---|
| 自主模式分级（autonomous/supervised/collaborative） | `l1_action/nt_act/nt_act_autonomy/`（oracle_gate + per_agent：PlanExecuteReflectLoop 全链、TaskPlan/StepStatus） | 强化（对照：我方按门控/编排表达，非模式字符串） |
| 预算/检查点/恢复 | `neotrix-neobot` `nt_store/nt_store_run_facts.rs`（task_id 口径轮事实整行 upsert；重启可对账）+ 进化 checkpoint（seal 面） | 强化（对照） |
| Docker 沙箱（无网/只读根/降权） | `l3_embodiment/nt_shield`（策略/护栏面） | 对照（我方为策略面，非容器执行面） |
| 「既有报告 = 待核主张」 | R-GRAN（取证粒度纪律）+ `nt_store/nt_store_review.rs`（带版本审批队列：作答携用户所见版本、过期即拒、fail-closed） | 强化（独立确认同一纪律） |

### 3.2 WeZZard/secretary（MIT）

**身份**：skills 集合（`skills/`）；`visual-design`（随机字符串作私用灵感种子）；`presentation`（一个量只用一个公式；数字出现处必标公式；修测量不修公式）。

| Source pattern | 我方映射节点 | 判定 |
|---|---|---|
| 「一个量一个公式 + 数值必附口径 + 修测量不修公式」 | `RUST-STANDARDS.md §17.11` R-GRAN-2（数量必须附复跑命令+甄别说明）+ §17.11-5（判据变更后数量变化不得用方向判好坏） | 强化（对照：同一纪律已成正典） |
| 随机灵感种子（设计发散） | design 技能族（design-language 等） | 对照（本轮无动作） |

### 3.3 Cookiezisg/Anselm（Apache-2.0）

**身份**：自建 agentic workflow 平台；durable execution（节点结果落 SQLite，崩溃后重走复用、副作用不重放）；审批节点挂起运行（持久化）+ 超时；自我构建（AI 建版本化实体）。

| Source pattern | 我方映射节点 | 判定 |
|---|---|---|
| durable execution（节点结果持久 / 崩溃恢复重走） | `nt_store_run_facts.rs`（轮事实持久，同 task_id 整行覆盖；与 ledger **对照而非归一**） | 强化（对照） |
| 审批挂起（运行等外部决定、重启后仍在） | `nt_store_review.rs`（版本绑定审批队列：重启仍在、作答版本比对、过期即拒） | 强化（与 tisona 两独立源同构确认） |
| 自我构建工作流（AI 创建版本化实体） | 进化面（seal / 版本化落盘） | 对照 |

### 3.4 siddontang/tisona（Apache-2.0）

**身份**：durable execution for AI agents（Resonate + TiDB）；durable waits（限流→持久等待）；saga 补偿；审批存活于 worker 离线；计划跨重试保留。

| Source pattern | 我方映射节点 | 判定 |
|---|---|---|
| durable waits（等待不占 worker） | `nt_circuit_breaker`（l2 韧性面）/ 重试-退避 | 对照 |
| saga 补偿（跨步撤销） | **无对应物**（我方无跨步补偿事务面） | 对照（路线图候选；重评条件 = 多步外部副作用工作流出现） |
| 审批存活于 worker 离线 | `nt_store_review.rs`（内存外持久） | 强化（独立确认，同 §3.3） |
| 计划跨重试保留 | 轮事实 / 检查点 | 对照 |

### 3.5 gist folders-as-code（⛔ 无许可声明 ⇒ DESIGN-ONLY）

**身份**：目录树即规格；结构操作（移动/重命名）即需求变更；每叶可独立跑（run-per-leaf）；计划本身是产物（树）。

| Source pattern | 我方映射节点 | 判定 |
|---|---|---|
| 树即规格（结构承载语义） | 本仓目录门：`.neotrix/layer-map.json`（层归属真源）+ `plugins/scripts/check-layer-deps.sh`（棘轮：PASS 0 new）+ `check-naming.sh` | 强化（对照：同哲学已是门，非空缺） |
| 「计划是产物」 | 排期真源（`FINAL-ROADMAP-2026-09-29.md` / `TODO.yml`）+ 吸收记录本身即产物 | 对照 |

### 3.6 chenxiachan/textfold（Apache-2.0）— 五级折叠 + 开放格式

**身份**（README + `docs/format.md` + `ladder.py` 头注实读）：本地优先文档折叠阅读器（Python 3.9+，`textfold/*.py` 模块面：`fold.py`/`ladder.py`/`engine.py`/`llm.py`/`agents.py`…）；**五级保真度** Full→Brief→Key→Takeaway→Topic；「author's words（verbatim）与 model's words（written）**从不混合**」；每条 written 行**必须锚定** `evidence`（full 中句子索引——"A reader can always unfold a written line into the words it came from, and a checker can compare the two"）；`textfold/doc` v0 开放格式（任何程序可读可写；`python3 -m textfold get --json`）；Claude Code mod 一键逐级折叠 **agent 回复**；机读 AI 标记 `ai_generated`+`model`（明示动机 = EU AI Act 50(2)）；token 级锚定 `m` 字段（UI morph：词随缩放滑动而非替换）。

| Source pattern | 我方映射节点 | 判定 |
|---|---|---|
| 「两类文本从不混合」+ 每 written 行 `evidence` 锚定回 full 句索引 | 取证纪律正典化：R-GRAN-2（数量附复跑命令+甄别）+ cite-ledger 技能（URL→编号账本）+ KB 节点引用字段 | 强化（对照：同纪律已成正典；其「格式级不变量」表达为设计参考） |
| 机读 AI 标记（`ai_generated`/`model`，EU AI Act 50(2)） | `nt_store_run_facts`（engine/model/in/out tokens 轮级持久 = 「哪个模型写的」已可对账） | 强化（对照） |
| 「agent 花 context 前先取 gist」（上下文经济学） | experience-tree 按需加载（hub 索引 + 分支按需读）+ 指针守恒 | 强化（对照；与 ECC「Optimize the context window」同指） |
| 五级 ladder 的 UI 面（回复一键逐级折叠；token 锚定 morph） | 📋 路线图：TUI 语义折叠（重评条件 = 出现语义压缩源；当前仅机械 `fold_long_line` 字符折行）；morph 动画面对 TUI 不适用 | 路线图 / 对照 |
| `textfold/doc` 开放格式（程序互读写） | `nt_openui` tagged JSON（同为开放数据格式：组件树 vs 折叠文档） | 对照（未来联动候选：折叠文档 → openui 展示；**无消费者不动手**） |

⚠️ **名义漂移注**：上游 `ladder.py` 头注与 `docs/format.md` 对 Brief/Key 的 verbatim/written 归属**相反**（PaperFold→TextFold 改名期漂移）——引用以 `format.md`（格式真源）为准；本记录不仲裁其代码面。

### 3.7 browser-act/skills（MIT）— 「agent 用浏览器」技能包

**身份**（README 实读）：BrowserAct 技能包（云控 + 本地 CLI 双模式）；四律：「破墙三渐进层」「卡住时人工接管（跨平台）」「并行任务不串」「多账号独立浏览器隔离」；隐身指纹 / TLS 轮换 / 住宅代理 / CAPTCHA 解；`get-skills` 发现 + 本地直跑。

| Source pattern | 我方映射节点 | 判定 |
|---|---|---|
| 「为 LLM 推理设计，非人写脚本」 | 本仓 agent-first CLI/skill 纪律（`plugins/skills/` + 任务索引） | 对照 |
| 反爬渐进层 + 隐身指纹/TLS 轮换/住宅代理 | 既有吸收面：camofox-browser 技能族（本会话技能目录在用）+ stealth-browser-mcp（BATCH-20 §2-T）+ `l1_action/nt_io/nt_io_browser_engine/engine/nt_politeness.rs`（限速/robots 缓存/SSRF 常闭） | 强化（对照；云控为外部服务 ⛔ 不接——无消费者且属外部账号面） |
| 卡住时人工接管（跨平台） | `nt_store_review`（版本绑定审批队列）+ `real-window-probe` 技能（真窗操控判据） | 对照（我方为审批/取证面，无接管通道） |
| 并行任务不串 + 多账号隔离 | 多窗纪律（worktree 隔离 + 文件归属约定 + 单 watcher） | 对照 |

### 3.8 shadcn-labs/snapcn（MIT）— 演示视频组件 registry（装进仓即拥有）

**身份**（README 实读）：shadcn registry（Remotion 4）——产品演示视频组件（AI 聊天流 / 终端会话 / 设备框 / 字幕 / 文字揭示 / logo sting…）；`npx shadcn@latest add @snapcn/…` 源码落入**自有仓**、无运行时包依赖（"components you install with the shadcn CLI and **own outright**"）；浏览器编辑器可直接合片导出 MP4；已进官方 registry 目录（shadcn-ui/ui PR #11471）。

| Source pattern | 我方映射节点 | 判定 |
|---|---|---|
| 「装进仓即拥有」的 registry 分发模型（源码语义，非运行时包） | 已引模型：ppt-design 技能（「21st.dev/shadcn registry 模型」参考面）+ 本仓技能分发（`plugins/skills/` 装进仓即用） | 强化（对照：同模型不同生态） |
| 演示视频组件面（终端会话/聊天流/设备框/字幕） | 设计家族（data-viz / frontend-dev / minimax-multimodal 视频面） | 对照（Remotion/TS 不在取码面；无视频生产消费者） |

---

## §4 复提 URL 去重（10 行；除 nsh 升级外全部维持原判）

| URL | 既有记录 | 处置 |
|---|---|---|
| `harness2` | BATCH-19（2026-10-18，强化 ×3；消费者 `cli.rs:916-918`） | 复提复核：无新增量，维持 |
| `scientific-agent-skills` | `repos.csv` L533（`absorb-2026-10-06#MIT-DESIGN-ONLY`）+ batch-20（18 条 A 类在册仓清单） | 维持；其「逐技能测试 + security scan」约定对照我方 `l5_cognition/nt_mind/nt_mind_skill_engine/skill_scan.rs`（`SkillQualityScorer` + `evomal_poison_scan`）| 
| `longbridge/nsh` | batch-9 §2.6（C 登记） | **升级**：crate 级深读 + 布局机制接线（§2） |
| `ponytail` | batch-20 §0/§1（许可表 + 采样边界）+ AGENTS.md「ponytail Ladder」正典引用 | 去重命中，维持 |
| `mattpocock/skills` | batch-20 §0/§1 | 去重命中，维持（其 `writing-for-agents`＝「指针的字面措辞决定命中率」与本仓指针守恒同域，对照级） |
| `gods-eye-view` | batch-16（MIT 码 / 数据 CC-BY-NC-SA carve-out） | 去重命中，维持 |
| `affaan-m/ECC` | batch-20 §1 许可表 + §2 映射行（强化 ×3：`l6_meta/coordination/skill_evolution.rs` · `nt_core_smart_context.rs` · `plugins/skills/SKILL-SPEC.md`） | 去重命中，维持；其安防面 AgentShield（扫 prompts/hooks/MCP 配置/权限/密钥）对照 `skill_scan.rs`（同上，无本轮动作） |
| `mvanhorn/last30days-skill` | `ABSORPTION-AI-AGENT-SKILLS-2026-10-18.md`（research-and-summarize 对照行）+ 会话技能目录在用（`last30days`/`open`） | 维持（技能面已在用；★64688 数字陷阱同律） |
| `Ephemeral-AI-Lab/layerfs` | BATCH-19（CAS→`nt_cas.rs`、fork/rewind→checkpoint、COW 路线图、dsh 插件束；KB 节点在册） | 维持（★542→798 漂移实证） |
| `Cranot/super-hermes` | `ABSORPTION-2026-10-07-TRACE-AND-HONEST-INCREMENT.md` §2.7（机制「按行数省略」**已接线 neobot-ui**：`STEP_LINES=6` + `trace.moreLines` 可逆收起） | 维持（上游 pushed 2026-07-27 停滞） |

---

## §5 边界声明（记录真伪）

1. **证据级**：§2 = crate/README 实读 + 本机实跑；§3 = README 级（PROSE-ONLY，未克隆、未运行、未验证自报数字）；§4 = 记录对账。
2. **许可**：`binny` AGPL-3.0 ⇒ ⛔ 禁抄码（含「设计再实现」；上表为设计引用）；gist 无 LICENSE 声明 ⇒ DESIGN-ONLY；其余以 raw 直读为准。
3. **数字陷阱**：★ 均为抓取时点值（**本会话内 ponytail 数分钟漂移实证**）；167K/296K/283K 级星数为社群/历史信号，与本仓技术含量/吸收优先级无因果（对齐 batch-9 §4.4；agency-agents 161k★ 已有同类记录）。
4. **未验项**：nanoui「~0.7MB 零依赖」、tisona「Resonate+TiDB」等自报数字未复现；本记录不引用其数字作能力证据。
5. **过程注**：本会话一次 `write` 因环境关闭被中断，**落盘未发生**（文件仍为 150 行旧态）——R-P16「编辑后重读验证落盘」在实践中拦截了「以为写了」的假象；另因他窗 WIP 中断（`nt_neocode_config.rs`/`nt_neocode_vim.rs`/`neotrix-neobot` 编译中间态）两次阻塞测试构建——**只报不碰**，等其稳定后复跑成功。
6. **并发归属注（nsh 双落点）**：同日他窗亦熔炼 `longbridge/nsh`（commit `f8b0588d3` = `nt_ui_contract.py` desktop-ui 契约生成器 + 静态门；`db2d2d90a` = 交接补充十三），其落点 = **契约/纪律面**（UI 契约门、插件未知键上桌）；本会话落点 = **布局/宽度渲染面**（`render_at_width` + F9 围栏）——同源不同机制，互不覆盖；本记录仅声明本会话落点。
7. **列宽口径（二批补）**：OpenUI 渲染的 CJK/全角按**字符≈列宽**近似（仓内既有口径，非本轮引入）；`nt_openui.rs` 模块注记录固有边界与 unicode-width 重评条件——纯 CJK 内容下居中/图表条长会偏窄。

## §6 落账

- `repos.csv`：追加 9 行（第一批 5：`justrach/nanoui` / `WeZZard/secretary` / `Cookiezisg/Anselm` / `siddontang/tisona` / `chenxiachan/textfold`；补充批 4：`mvanhorn/last30days-skill` / `Ephemeral-AI-Lab/layerfs` / `browser-act/skills` / `shadcn-labs/snapcn`；均 `user-submitted`）；其余已在册（nsh/binny/harness2/scientific-agent-skills/ponytail/mattpocock/gods-eye-view/ECC/super-hermes + gist 不入 csv）。
- `LICENSES.md`：追加「2026-10-19 追加（第三批 + 第四批）」两段（第三批 = 第一批 10 源处置；第四批 = 补充 5 源）。
- **KB（nodes）**：11 候选已写（payload `/tmp/nodes_ui_generative_2026-10-19.json`）。dry-run/实跑对照：旧态 dry-run「11 would_insert, 0 duplicated」vs 实跑 **10 inserted + 1 duplicated**（`browser-act/skills` 命中既有节点 `c2070cbe-96bf-428f-b52b-9318121bc8fa`——URL 去重裁决，属预期内含，非漏写）；批收据 `smelt_node_1792396620_10`（written=10, conf=0.54）；写后按 11 URL 计数 = 11（10 新 + 1 既有）。工具修复（§2.5d）后 dry-run 复跑 = **0 would_insert + 11 would_duplicate**（固定态 bin `d6a2364e…` 实测；11/11 命中既有节点）——复跑在**写后**进行：全部 11 URL 已在库。「期望忠实镜像 10+1」是**写前**时点口径；写前跑=10+1、写后跑=0+11，两相皆为忠实镜像，不矛盾。
- 本文档：`docs/architecture/absorption/ABSORPTION-UI-GENERATIVE-2026-10-19.md`。


## 证据

- 落点：neotrix-core/src/l1_action/nt_openui.rs:1
- 落点：neotrix-core/src/l1_action/nt_tui_app.rs:1
- 落点：crates/nt-neocode-rules/src/nt_neocode_markdown.rs:1
- 落点：.neotrix/layer-map.json:1
- 落点：plugins/scripts/check-layer-deps.sh:1
- 落点：plugins/skills/SKILL-SPEC.md:1
- 参考 https://github.com/neo-trixs/NeoTrix
