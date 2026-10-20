# neocode 第一梯队对标与后续任务（2026-10-17）

> 方法：生产消费矩阵（无截断枚举，复跑命令见 §6）＋ 对 `NEOCODE-MATURITY-AUDIT-2026-10-16.md` 逐维重评 ＋ 对标（第一梯队共性口径 ＋ 审计已吸收项目矩阵）。
> 本文是**补充性文档**：不改审计原文；逐维重评以本表为准、可复算。数字均为快照。

---

> ## ⛔ 勘误（2026-10-20 12:1x–14:2x；**原判全部保留**）
>
> | 本篇位置 | 原文说法 | 今日事实 |
> |---|---|---|
> | §1 落账行 | 「跨进程 TTL 审批宿主」已落 | ✅ 与本篇一致（`ab0b3ebdb`）——**本篇此行未过期** |
> | §2 D3 重评 | 「keymap 已入 v1，v2 未接」 | ✅ v2 已接 `3ceae0614`（typed 闭环） |
> | §3 T4 落地记 | 「`@` 补全菜单不建」 | ✅ T9 `dcc97d61d` 已建 `@` 补全菜单 |
> | §1 七维重评（D1 4.5／D2 3.5／D3 3／D4 3／D5 4／D6 3.5／D7 3.5，均值 3.57） | 2026-10-17 口径 | 今日代码面复核 ≈ **4.0/5**（见 `NEOCODE-MATURITY-REFRESH-2026-10-20.md`）⇒ 差异主要来自 D3/D4/D6 的实证关闭 |


## 0. 一分钟结论

- **门控/审批/计量层 = 第一梯队级**（部分领先：跨进程 TTL 审批宿主、hooks `if` 执行面、managed-only 强制）。
- **断层在「纯部 → 生产」一段**：rules 41 模块中 **16 个零消费者、7 个部分消费**——主导缺陷模式从「判对了、显示了、没执行」升级为 **「纯部齐全、生产未接」**。
- 七维重评：D1 **4.5**／D2 **3.5**／D3 **3**／D4 **3**／D5 **4**／D6 **3.5**／D7 **3.5**；逐维算术平均 **3.29 → 3.57**（口径声明见 §6）。
- 后续任务 = **T1–T10**（§4），按「有现成积木 × 第一梯队落差」排序；**无一项需要新建模块**。
- 发布建议线（供拍板）：P0 五项中 ≥3 落地 ＋ T8/T10 清完，其余有书面 defer 理由。

## 1. 本周增量（10-16 夜 → 10-17，均已提交）

| 项 | 提交 | 效果 | 对应维 |
|---|---|---|---|
| release 侧崩溃终态（A） | `0ed31f130`＋`2f973795d` | 全局 panic hook＋`[nt-crash]` 标记行；链式前钩；"Broken pipe" 除外 | D2 |
| 跨进程 TTL 审批宿主（C） | `ab0b3ebdb` | `ApprovalFile` 磁盘宿主（tmp+rename、并档防互吞、过期剪除、时钟回拨 fail-closed） | D1/D6 |
| hooks `if` 执行面（B-if） | `ef50a56ad` | `if_rule` 解析携带＋配置往返不丢＋fire 门真过滤（malformed fail-closed） | D6/D7 |
| 记账（E） | `664ddfdba` | B-2 过报勘误＋defer 判据落文 | — |

## 2. 七维重评（2026-10-17）

| # | 维度 | 10-16 | 10-17 | 增量证据 | 仍存缺口（任务号见 §4） |
|---|---|---|---|---|---|
| D1 | 执行门控与审批 | 4 | **4.5** | 跨进程 TTL 宿主（`ab0b3ebdb`）＋`if` 门（`ef50a56ad`）＋hooks v2 投递面（`2907c0055`） | ~~HTTP/MCP 投递（依赖裁决）~~ → **2026-10-19 关（`2907c0055`，见 D6 行）**；模型评审员（已裁不判劣） |
| D2 | 会话与长任务 | 3 | **3.5** | 崩溃终态行（`0ed31f130`） | 持久 transcript 跨 abort（仍开）；压缩执行器 T3 ✅（`26528d0aa`） |
| D3 | 输入与编辑 | 3 | 3 | keymap 已入 v1＋ntcode 配置应用（v2 未接） | 证据门进真环（触发器未到）；v2 死字段（**T8**） |
| D4 | 渲染与图形 | 3 | 3 | — | 渲染四件套（**T1**）；I6 预览窗~~（既定 defer）~~→**2026-10-18 落地（`457add3ca`）** |
| D5 | 可观测与用量 | 4 | 4 | — | 观测线三件接生产 **T6 ✅**（`8883d75d3`） |
| D6 | 配置与托管 | 3 | **3.5** | TTL 宿主＋`if` 往返＋hooks v2 投递（HTTP/MCP＋六事件接线，`2907c0055`） | 27 无触发点事件（**2026-10-19 软关：留表＋装载期注记，设计 D8.7**；R-P79 反向口径不变） |
| D7 | 竞品功能覆盖 | 3 | **3.5** | hooks `if` 对齐 CC | agents 运行时 **T4 ✅**（`092af6443`）；rewind **T2 ✅**（`8fb84654e`）；skill **T5 ✅**（`aa0727e15`） |

## 3. 生产消费矩阵（本报告核心取证）

消费者全景（7 文件；枚举：`rg -ln "nt_neocode_rules" neotrix-core/src --glob '*.rs'`）：

| 消费者 | 消费什么 |
|---|---|
| `bin/nt_neocode.rs` | config/permission/hooks/hook_run/migrate/source/import_map/sessions/status/notify/img_probe/kitty/input（reassemble 取证口）/compact（**仅显示**） |
| `bin/ntcode.rs` | config（`apply_keymap` 等） |
| `l1_action/nt_tui_app.rs`（v2，主 TUI） | status 计量头／`DoomWatch`／`NtModelEntry`／input（**仅构造、从未被喂——死字段**） |
| `l1_action/nt_dialogue_tui.rs`（v1，回退） | esc／gate（steer）／vim 完整机／keymap／picker；held 为**语义镜像**（有意不直连，serde 原因，有文档注） |
| `l5_cognition/…/nt_crystal_dialogue.rs` | breaker（熔断） |
| `skill_loader.rs` | skill（仅 `normalize_skill_name`） |
| `l6_meta/nt_permission_profiles.rs` | agent（仅 `builtin_profiles` → 权限画像映射） |

41 模块三桶：

- **零消费者（16）**：`undo` `focus` `launchpad` `sidepanel` `complete` `replay` `truncate` `toolcard` `markdown` `img_stage` `trajectory` `trace_query` `retention` `wizard` `instructions` `cursor`。
- **部分消费（7）**：`skill`（消解引擎零消费）·`agent`（运行时零消费）·`theme`（仅 `parse_osc11_body`）·`esc`（仅 v1 阶梯）·`gate`（steer ✓／`preview_rewind`＋`rewind_boundary` ✗）·`input`（CLI 取证口 ✓／v2 死字段）·`compact`（决策 ✓／执行器 ✗）。
- **已接（17）**：`keymap` `picker` `permission` `hooks` `hook_run` `config` `doom` `breaker` `source` `migrate` `import_map` `sessions` `status` `notify` `img_probe` `kitty` `vim`（另镜像 1：`held`）。

**矩阵时效注（2026-10-17 晚；快照原文保留，只加增量）**：`552ab6832` 后——`markdown` **已接**（v2 实录投影）；`replay`/`truncate` 转**部分**（`fold_long_line`/`truncate_middle` 已接；`coalesce_chunks`/`render_segment` 记 defer，理由见 T1 落地记）；`undo` 桶归属**勘误**：经 `vim` 纯机消费、v1 `/vim` 可达（v2 不可达），非「零消费」（详见 T2 侦察记）。**`26528d0aa`/`8fb84654e` 再增量**：`compact` **已接**（执行器落地，T3 落地记）；`undo`＋`gate::preview_rewind`/`rewind_boundary` **已接**（v2 双击回退，T2 落地记）；`esc` 转**部分+**（v2 双击臂复用 `DOUBLE_ESC_MS`；`esc_step` 统一路由 defer，理由见 T2 落地记）。**`aa0727e15` 再增量**：`skill` 转**已接**（消解 `resolve_primary`/`SkillScope`→`skill_loader` legacy 多源合并（替「首见即胜」）＋`is_skill_gesture`→v2 手势臂＋`/skills` 菜单面；`gate` 同增 `is_skill_gesture` ✓；T5 落地记）。**`8883d75d3` 再增量**：观测线三件转**已接**（`trajectory`＋`trace_query`→`neocode trace` CLI（wire 转录→`TraceRow` 映射）；`retention`→wire `record`/`replay` 两路径（拒写 ≥1MiB 新事件＋读时跳过脏行/超大遗留行并计数）；T6 落地记）。**`092af6443` 再增量**：`agent`（8 画像表）转**已接**（Tab 切主（键位三作用域裁决）＋`@` 唤子会话（独立 drive 线程＋终态回灌）＋生效 preset 门（Ask 需求单自动驳回）＋steps 取小；T4 落地记）。**`dcc97d61d` 再增量**：四件转**已接**——`sidepanel`（`split()` 几何＋Alt+Z 缩放／F2＋Ctrl+B）、`launchpad`（Alt+L 模态＋FocusRing 5 槽）、`complete`（`@` 补全 `rank`＋Esc 静默令牌＋恰配抑制）、`focus`（命令板环）；T9 落地记。**`2907c0055` 再增量（2026-10-19）**：`hooks` 消费面扩展——v2 执行器（HTTP/MCP 投递＋六事件接线＋装载期注记；`hook_run` 增 `wired_events`／`hook_config_notes` 消费；deny 阻断臂入 TUI `finish_input`＋输入复原）；P0-1 v2 落地记（11 枚变异探针全红＋V 链）见交接段 19。**`db9cc5b80`＋`5a65365bc` 再增量（2026-10-19）**：F7 mermaid 文本 tier 真渲染落地——围栏内容 `parse_mermaid` 子集（`flowchart`/`graph`＋TD/TB/BT/LR/RL 5 向·5 形状·4 箭头形（含 `|标签|` 与 `-- 标签 -->` 两种标签形）·链式 `A --> B --> C`·`;` 分隔·`%%` 注释；子集外或 >40 节点／>80 边即拒）→ `render_mermaid_ascii` 块替换上屏；不可解析／未闭合⇒原文回退不谎画；TUI 接线（`mermaid_block_lines`＋滚动锚）。探针 6/6 红＋V 链（lib 14177p/0f/41i）＋漂移认领收尾见交接段 20。

另：**`nt-neocli-rules` 孤儿 crate**（22 模块与 neocode 双胞胎）：不在 workspace members（15 成员核对）、不在 `Cargo.lock`、两种命名形式（`-`/`_`）零消费者；仅存于改名提交 `d538588fe` 的「兼容」遗留位（旧 bin 已由 `e909ed2b2` 删除）⇒ **T10 退役裁决**（2026-10-18 已删——见 §4 T10 落地记）。

## 4. 后续任务 T1–T10

### P0（纯部现成 → 接入即对齐第一梯队）

**T1 转录渲染四件套**（`markdown`＋`toolcard`＋`truncate`＋`replay` → v2 绘制管线）
- 对标：CC/OpenCode 的工具调用卡片、代码围栏、长行折叠（第一梯队共性）。
- 现状：v2 全走 ratatui `Paragraph` 纯文本段落路径，零 md/卡片渲染；四纯部就绪。
- ⚠️ 先读后裁：v2「合并绘制」是**重绘节流**，与 `replay::coalesce_chunks`（流式块合并）职责不同；接入前定点二者关系（消费或归并），⛔ 不留双实现。
- 验收：渲染臂单测＋真机一格；探针摘接线变红。量级 Tier2。
- ✅ **落地记（2026-10-17，提交 `552ab6832`）**——四部分档，非全接：
  - **已接 3**：① `markdown`→`transcript_lines`/`md_line`（围栏态**从第 0 行全量推进**——只喂可见段会让代码行退化为散文，探针 `:1912` 实测；围栏线 dim、围栏内代码/行内码 meta；F7/F8 文本 tier 已落（2026-10-19：mermaid→ASCII 图、latex→Unicode 转换文，失败均回退原文；占位已退役），`mathRendering:image` 像素排版仍 P2 需 I3 探针）；② `replay::fold_long_line`→**入档处**四处（`▶`/doom/窗口行/`[旁问]`；>1000 字符截断＋`… N chars folded`；全链只折一层防二次折叠）；③ `truncate::truncate_middle`→实录块标题（上游「标题过宽先缩中部」契约）。
  - **记 defer**（接不进去的诚实理由）：`coalesce_chunks`＝v2 以 `push_str` **到达时**已合并、「逐 chunk 重放」路径不存在 ⇒ 无触发点（R-P79 反向）；`toolcard`＝种类属**数据源**（drive subtask 无 kind，按内容猜＝谎画）⇒ 待 T4 类型化事件；`render_segment`/permission 永不截断＝v2 无权限段承载位 ⇒ 随 T4 权限显示一并裁。
  - 「合并绘制」勘定：v2 节流（重绘调度）与 `coalesce_chunks`（流式块合并）职责不同 ⇒ 不改、不并（防双实现）。
  - 验证：主树因子窗 trade WIP 结构性不可编译 ⇒ 按「只信干净检出」在 `git worktree add --detach d33cac297`＋本文件副本上跑全量 `--lib`＝**14027/0**；探针 ×4 均在精确断言处红后逐字节还原（md5 `7ec510…`）。
  - 残留（如实记）：真机一格未做（本窗无交互终端；渲染已由纯函数测试钉住，日常使用验收留后）；v1 回退路径样式未接（v1 实录渲染独立）。

**T2 Rewind/撤销闭环**（`UndoStack`＋`esc` 阶梯＋`gate::preview_rewind`/`rewind_boundary`）
- 对标：CC Esc-Esc 回退、OpenCode `/undo`。
- 现状：v2 的 Esc 仅「取消/中断」；`UndoStack`/`rewind_boundary` 全零消费；v1 有 esc 阶梯与 steer 分类可参照。
- 验收：撤一步／撤到边界／Esc 阶梯与既有取消语义不互吞；探针红。量级 Tier2。
- 🔎 **侦察记（2026-10-17，未改码）**——两半前置分离：
  - **对话级 rewind**：`rewind_boundary`/`preview_rewind` 需**消息索引＋回合起点**模型；`NtTuiState` 只有平铺 `transcript: Vec<String>`（显示行）＋`history`（已提交输入）＋`round_no`（计数）——**无消息/回合承载位**，硬接只能猜 ⇒ 与 **T3 会话宿主（turn 模型）同前置**：先裁「谁持回合」，再一并接 rewind 与自动压缩。
  - **Esc 双击 arm**（`DOUBLE_ESC_MS`）：需调用方时钟；`apply_key` 无时钟（该臂在 v1 亦不可达，注释已声明），v2 主循环有时钟但**动作无模型可施** ⇒ 随模型一并接。
  - **勘误（本表原文口径）**：`UndoStack` 非「全零消费」——已被 `nt_neocode_vim` 纯机消费、**v1** `/vim` 可达；**v2 不可达**（`rg vim nt_tui_app.rs` 零命中，v2 无 /vim 路由）。原表述按「neotrix-core 直连」口径成立，按「模块有无活消费」口径不成立（R-GRAN：断言粒度）。
- ✅ **落地记（2026-10-17 晚三，代码 `8fb84654e`；DESIGN `fd360c210`）**——「无承载位」缺口按「UI 侧回合镜像」结案（回合真身仍归 drive，T3 §T3-8；本窗只镜像不篡）：
  - **模型**（v2 私有瞬态，不进 checkpoint）：`messages`（已呈递 raw 行——`ok/no` 前缀原文保真，`parse_lines` 无损重发）＋`turn_starts`（`UiEvent::Demands` 窗＝轮界，与 drive 每轮一一对应）＋`undo: UndoStack<Vec<String>>`（呈递批次）＋`last_esc_ms`（双击时钟，主循环 `t0.elapsed()` 供）。
  - **接线**：`app_key` 新增双击臂（**先于既有各臂的加法臂**）：仅「双击 ∧ 输入空 ∧ 可回退」消费，否则逐字节落回原臂 ⇒ **单击全臂零变更＝验收「不互吞」的形式化**。`try_rewind`：`preview_rewind` 算边界＋`undo()` 弹批次回填输入区；首轮不可退＝CC 硬限制（拒绝提示、镜像/输入不动）。实录出真实数字行（replayed/dropped_turns 直出）。
  - **可达性矩阵写死**（设计 §T2-2）：主路径＝「稿件双击」（首击＝清稿非终态 → 快速第二击 ⇒ 回退）；空输入直接双击**结构性不可达**（首击＝既有 `Finish` 空回终态）⇒ `esc_step` 统一路由 **defer**（改判条件：若定裁「空 Esc 改 Noop、结束轮走 Ctrl+C/D」可升级）。⛔ 未动任何既有终态臂。
  - **验证**：隔离树 `nt-verify-t2`（`--detach 0b1f9dfd1`＋单文件副本）全量 `--lib`＝**14057/0/41 ignored**；**提交态复验**（树 checkout `8fb84654e`，含他窗漂移两提交）＝**14057/0/41 ignored**（70.56s）；模块 `nt_tui_app::tests` 43/43；探针（摘双击臂）⇒ `test_double_esc_rewinds_last_send` **红**（`left: ""` vs `right: "第二条"`）→ 逐字节还原，md5＝`73f74610…`＝基线；提交 blob md5 三查一致；`-S`（`fn try_rewind`/测试名）唯一指向 `8fb84654e`。
  - **不做清单**（如实）：drive 重放/fork 不建（一轮一经运行不可撤回、本架构无会话 fork；回退只回填输入区，重发走正常通道）；显示实录不回滚（运行记录，回滚它＝用户失现场）；镜像不进 checkpoint（`/resume` 重建为空，与 vim 态同处理）；`held` 不接（v2 零消费，R-P79）；多行批次以 `\n` 拼接回填（文本零改，渲染多行表现留观）。

**T3 自动压缩执行器（U5）**——先 DESIGN 再码
- 对标：CC auto-compact／Codex compaction。
- 现状：`plan_compact` 决策纯部已绿；bin `cmd_compact` 输出自述「执行器待设计：本命令只规划不改状态」。
- 定题：谁折叠（会话宿主＝ntcode drive？）、checkpoint 落地、handoff note、失败回退、与 park/resume 的关系。
- 验收：跨阈值自动折叠＋续跑无损（turn 保留策略测试）。量级 Tier3（设计先行）。
- ✅ **落地记（2026-10-17 晚二，提交 `26528d0aa`；DESIGN `c0bafd461`）**——「执行器待设计」自述**已失效**（bin 已同步更新）：
  - **执行点**：drive `run_rounds` 循环体尾（轮尾、用量记账后）；折叠对象＝**会话轮记录**（`transcript`）——本架构模型调用逐 subtask 组 prompt、无累积消息列表 ⇒ CC 式上下文压缩无对应物（DESIGN §T3-1/2）。
  - **触发源**：fraction＝**轮预算占用率** `rounds_done/max_rounds`（口径诚实声明，非模型上下文占用；真实窗通路实测不存在——`with_context_window` 零生产消费，防发明默认窗）。
  - **纯部**：`count_rounds`（连续同轮算一组）＋`fold_transcript`（切点＝第 to_remove+1 个轮组起始；checkpoint 单条 `[compacted] …` 替换式更新；只折轮行、`[system]` 等非轮行保留；越界全折轮行；无轮行 no-op 不注入假 checkpoint）；不编造被折内容（文本由规划层 `Turn::Compaction` 直出）。
  - **默认开零行为变更**：`compact_keep=DEFAULT_KEEP_RECENT=10`——现有调用轮数 n∈{1,3,4,5}、smelter clamp(1,10) 恒不触发折叠。
  - **不变量**：逻辑判据字段（resolved/extra/carry/rounds_done）零接触 ⇒ park/resume 无损（transcript 对逻辑只写不读；`record_outcome` 取尾 3 行不受折头影响）。
  - **验证**：隔离树 `nt-verify-t3`（`--detach d164596d2`＋4 文件副本）全量 `--lib`＝**14038/0/41 ignored**（70.05s）；**提交态复验**（树 checkout `26528d0aa`，含漂移两提交）＝**14044/0/41 ignored**（71.29s）；rules＝**432/0**；`--bins` 编译过；探针（摘轮尾折叠调用）⇒ `test_compact_folds_old_rounds_past_threshold` **红**（checkpoint 实折 0 条 vs 期望 1 条）→ 逐字节还原，md5＝`f29b70ed…`＝基线。
  - **不做清单**（如实）：NewPart/handoff note 执行器不建（自动路径 `at_stopping_point=false` 不产此分支；显式 /compact 触发点＝v2 `dispatch_slash` 未接——随 T2 会话宿主一并）；失败回退不建（纯内存无 I/O，DESIGN §T3-6）；bin `cmd_compact` 仍只规划（CLI 无会话句柄，自述已同步）。

**T4 agent 运行时**（Tab 切／`@` 唤／steps 计）
- 对标：OpenCode agents 全页（Tab 切主、`@` 唤子、steps 上限、deny 即移出 Task 描述）。
- 现状：8 画像纯表＋`nt_permission_profiles` 只接「画像→权限」半段；TUI 零消费。
- ⚠️ 键位冲突：Tab 已被模型 picker 作用域占用（v2 `Tab切`）⇒ 键位裁决进 DESIGN。
- 验收：Tab 切换改变生效 preset＋`@` 唤起子会话＋steps 上限截断；探针红。量级 Tier3。
- ✅ **落地记（2026-10-18，代码 `092af6443`；DESIGN `4b6c9385b`）**——「TUI 零消费」自述**已失效**（8 画像表首个生产消费建立）：
  - **Tab 键位裁决**：三作用域表（picker 开＝provider 切＞`turn_running`∧草稿＝L11 排队＞**其余（v2 实际＝空闲）＝切主 agent**）——空闲态由「Ignore」**有意识改判**（`primary_next` build↔plan 环回；`state.active_agent` 落检查点 `#[serde(default)]`）。⚠️ 侦察追加事实：`set_turn_running` 生产**零置位** ⇒ v2 排队臂结构性不可达（零接触保留）——改的恰是无语义槽位。既有测试 `test_tab_queues_when_running_idle_ignores` 按新契约改判（运行+草稿半段零变更）。
  - **生效 preset 的活消费点**（drive 无工具执行面 ⇒ 唯一真实语义位）：`Ask`（执行审批）需求单准入门——`gate_demands` 纯函数＋`NtAgentGate{Arc<AtomicU8>}` 跨线程（UI Tab 后幂等写／工作线程 prompt 读，越界 fail-closed 取 `Plan`）：`!can_act(Risk::Execute, 画像.preset)` ⇒ **不进人面、直接驳回**（理由含 preset 键）＋`UiEvent::Note` 留痕；全拦短路不阻塞、不发空窗；**账本口径**：被拦单不进账本（账本＝「人审了什么」，不冒充人的决定）；子会话同律（其画像自身 preset）。
  - **`@` 唤子会话**：消费纪律表（`@@` 转义去一穿透／合法唤起消费秒起／已知·不可唤起消费＋提示防误发／**未知名逐字节落回**——`//` 纪律同律「消费 ≠ 吞文本」）；子会话＝独立 `NtInnerLoop` 新线程（own `CrystalCore`＋own `NtChannelHuman`（带自身画像门）；**无 sink**＝流式不并网，defer）；终态经 `mpsc<NtAgentDone>` 回灌父 `rep_tx`（`NtHumanReply{demand_id:None, approved:true}`＝「总体意见」0.95 权重参与重熔，**零新造通道**；前缀 `[@名 子会话 status｜n 轮]`）；活跃期 UI 人应答路由子口（`reply_target`），终态/失联回父（失联如实回灌「勿当完成」）；子会话**不发** `UiEvent::Finished`（父专属退出信号）；结果不进 T2 镜像。
  - **steps 截断**：`effective_steps(画像, CLI 上限)` **取小**（None⇒仅 CLI；OC-7「上限非目标」）；接点＝子会话 `NtInnerLoop::new(config, …)`；内置全 None ⇒ 现行为零变更；主会话暂不接（主画像全 None，defer）。
  - **验证**：隔离树 `nt-verify-t4`（`--detach efcd2cffa`＋三文件副本）全量 `--lib`＝**14081/0/41**（66.65s；基线 14072＋新 9）、rules＝**438/0**（＋6）、bin `neocode`＝**69/0**（未动）；探针 P1–P4（gate 判据／Tab 循环体／steps 取小／可唤起校验）全红→逐字节还原（md5 三查）→还原字节复跑全绿；`git show 092af6443:<file>|md5`＝工作树 md5（提交字节＝已验证字节）；`-S` 五符号唯一指向 `092af6443`；改 `.rs` 后 `nt_lock_audit.py`＝0 可疑。
  - **不做清单**（如实）：子会话流式不并网（`UiEvent` 无会话来源标签）；`<leader>+↓/→/←/↑` 父子穿行不建（单子会话无第二焦点）；deny 即移出 Task 描述不接（v2 无 Task 工具面）；主会话 steps 不接；`@` 补全菜单不建；当前主 agent 不常显渲染（实录留痕替代）。改判条件见 DESIGN §T4-7。

**T5 skill 消解运行时**
- 对标：CC skills（7 级消解＋调用注入）。
- 现状：7 级消解纯表已落；`skill_loader` 只接 `normalize_skill_name`；`gate::is_skill_gesture` 已识别手势。
- 验收：同名 shadow 消解正确＋手势/命令→注入；探针红。量级 Tier2–3。
- ✅ **落地记（2026-10-17 晚四，代码 `aa0727e15`；DESIGN `2c7cda421`）**——「注入无模型缝」缺口按「**已设计的人文字通道**」结案（`NtHumanReply.text`→drive `extra.push(NtScoredAnswer{conf 0.95, model:"human"})`「人的文字＝最高权重选民，直接参与重熔」——`nt_crystal_dialogue.rs` 现场；零新造通道）：
  - **消解（半 1）**：`skill_loader` legacy 多源合并改 `resolve_primary` scope 消解（**Personal＞Project＞Synced**，替「首见即胜」）；顺手修 `scan_legacy` stale 字面量 `"skills"`→`WORKSPACE_SKILLS_DIR`（搬迁断链且旧测试 vacuous；新 `test_scan_legacy` 以「有工作区目录却零发现＝断链」锁回归）；新增 `scan_legacy_from`（可注入核，测试用临时源）/`menu_skills`（索引用户面→legacy 回退）/`skill_source_label`。`bundled_shadowed` **不接**（loader 无 alias 域，硬接＝发明字段；改判条件见 DESIGN §T5-6）。
  - **手势→注入（半 2）**：v2 斜杠层新增 `/skills` 菜单＋`/名 [补充]` 手势臂（`is_skill_gesture` 消费；`SLASH_COMMANDS` 表＋同步锁测试防漂移）：命中→读 `SKILL.md` 组文（正文＋补充）→`NtHumanReply{demand_id:None, approved:true}`→rep_tx（重熔可见）；未命中→技能提示；**非手势形→原「未知命令」零变更**（既有 `test_single_slash_unknown_still_hints` 有意识细化：手势形走技能提示、非手势形保留原断言）。bin `ntcode` 侧 `menu_skills`→`NtSkillBrief` 构造期注入（TUI 不引 loader 类型——层界）。
  - **验证**：隔离树 `nt-verify-t5`（`--detach c201e196c`＋三文件副本）全量 `--lib`＝**14069/0/41**（68.82s）；**提交态复验**（树 checkout `aa0727e15`）＝**14069/0/41**（68.99s）；探针①（摘 scope 取胜⇒shadow 测试红 `left: proj` vs `right: personal`）／②（摘 `rep_tx.send`⇒通道 `Empty`）→逐字节还原绿（md5 三查 `352eb7d8…`/`53675c47…`/`968eb5af…`）；`-S`（`fn scan_legacy_from`/`fn app_slash_skill`）唯一指向 `aa0727e15`；bin `ntcode` 测试 9/0。
  - **不做清单**（如实）：注入**不直插当轮已发 prompt**（本架构一轮一经运行；走重熔＝语义最近可行解）；不落 checkpoint／不进 T2 镜像（瞬态手势，非批次呈递）；索引路径**单索引边界**（跨源遮挡不合成，见 DESIGN §T5-6）；Plugin 命名空间手势（`/plugin:name`，字符集不含 `:`）随列表面扩展再裁。

### P1

**T6 观测线三件接生产**（`trajectory`＋`trace_query`＋`retention`）
- 对标：长会话可观测（时间线／失败跳转／转录清理）。产物：`neocode trace` CLI 或 TUI 面板（二选一先裁）。量级 Tier2。
- ✅ **落地记（2026-10-18，代码 `8883d75d3`；DESIGN `b150b706c`）**——「CLI vs 面板」裁 **CLI**（面板宿主须有会话文件意识，v2 TUI 无；改判条件在 DESIGN §T6-2）：
  - **数据源裁决**（三候选实测）：**wire 转录**（`<data_dir>/neocodex/sessions/*.jsonl`；消息真时戳（秒）＋`ToolCall.success` 真标志；desktop app 生产写入、`resume_session()` 生产读回）＞ neobot runs 表（`nt_run_trace` 零消费且 **`steps` 无逐步时戳**——接它＝编造时间）＞ 外族 JSONL（`Turn` 无时戳字段）⇒ 选 wire（`>10s`／墙钟／热点时间档**只有它有不撒谎的数据**）。
  - **映射**（`wire.rs::events_to_rows` 纯函数，1:1 保序）：`t_ms`＝自身时戳秒→ms、无时戳行（ToolCall/GoalUpdate/ModeChange）继承前序（运行时钟，不插值）；`turn`＝用户消息开轮；⛔ **`duration_ms`：生产端两处硬编码 0＝未测占位 ⇒ `0→None`**（模块自述「硬填 0 会让 `>10s` 谓词撒谎」；真实测量接入后 `>0→Some` 自动生效）；`failed`＝`!success` 或 `system:*error*`（`provider_error` 真命中）；`tokens` 恒 `None`（wire 无此数据，`tok>` 永不命中＝诚实）。
  - **retention 接线（读/写两路径成对）**：`replay` 脏行/≥1MiB 遗留行**跳过＋计数告警**（替旧静默 `.ok()`——「没看见」与「有意略过」不再混同）；`record` ≥1MiB 新事件**拒落盘**（上游 zero「new records rejected」）⇒ 本文件此后永不含超大行。`filter_lines`/`retain_tail`(N=1000) **defer**（近邻＝`nt_memory::push_revision` 的 N=20 手写裁剪，硬套＝改语义；改判条件见 DESIGN §T6-6）。
  - **CLI（真机实测）**：`trace` 列 30 会话；`trace <id>` 时间线（真机 3994 行／1996 轮）；`--query` 命中标 `»`＋计数（错→exit 2）；`--sort` 热点（真机抓到 `[error] system:provider_error`×2）；失败点页脚（真机 `失败点 4 处：行 2287, 2290, 2297, 2299`）；id 字符集门防路径穿越；无此会话（exit 1）与「存在但无事件」两种处境分报。
  - **验证**：隔离树 `nt-verify-t6`（`--detach c36866179`＋2 文件副本）全量 `--lib`＝**14072/0/41**（含新增 3；基线 14069）、bin `neocode`＝**69/0**（含新增 6；基线 63）；探针 P1–P4（摘 failed 映射／摘 replay 跳过／摘 record 拒写／摘失败页脚）全红→逐字节还原绿（md5 `186e0c1f…`/`a0b7369e…`）；`-S`（`fn events_to_rows`/`fn cmd_trace`）唯一指向 `8883d75d3`。
  - **不做清单**（如实）：`nt_run_trace`（neobot 轨迹读口）消费＝跨子系统独立任务；TUI 面板 defer；附件（≥1MiB）线外存储 defer（改判条件在 DESIGN §T6-6）。

**T7 MCP/ACP 挂载裁决**（设计先行）
- 现状：neotrix 已有基建——`nt_mcp_bridge`（mcp.json 热插拔＋`McpStdioSession` 真握手＋默认 deny）与 `nt_acp`（ACP 最小闭环），均只挂 neobot 侧；neocode/ntcode 工具面未挂。
- 对标：第一梯队共性 MCP；此为生态位复用（NTS-B10），非从零工程。
- 先决：依赖/信任门裁决（沿 `ADR-RUST-PYTHON-SEAM` 改判条件路径）。量级 Tier3（设计）。
- ✅ **落地记（2026-10-18，设计类：DESIGN `4c3c35d92`／零代码）**——「均只挂 neobot 侧」**精确化**：「活执行环唯一＝neobot `execute_tool`＋单脊（在册）；core 侧＝构造面**零派发**（`ToolOrchestrator.call` 仅测试在调——四处注释在册）＋`entry/dialog.rs` 一处注册；neocode/ntcode 双 bin **零引用**（`rg -c` rc=1 实测）；`run/exec` 委派后端＝间接继承线」。六候选挂载**全「不挂」**（含一条已间接）：
  - **裁决**：① drive 直挂 MCP 客户端＝不挂（结构性无处：无工具面，注入缝与派发环俱无）；② `run/exec`＝已间接（委派 `ntcode`/`neotrix` 后端继承）；③ ntcode TUI＝同 ①；④ 作 MCP server／⑤ 作 ACP server／⑥ 作 ACP client＝零需求证据。逐条改判条件挂五个触发事件（DESIGN §T7-7）。
  - **信任门口径十项冻结**（未来挂载窗逐条套用，只可紧不可松）：默认 deny／mcp.json 唯一入口／1 MiB fail-closed／脱敏五键／超时＋串行锁／config＋manifest 双漂移／`configured_absent` 显形／`risk_level`＋`required_permission`（接 T4 预设门同律）／无人类执行链（2026-09-29 裁决）／stdio 默认（SSE 单独立裁决）。
  - **依赖门**：零依赖增量 ⇒ 不触发 ADR 改判；白名单五节点（`nt_mcp_bridge`／`McpStdioSession`／`McpSessionTool`／`agent::tool`／`nt_assembly_audit`；禁平行适配器 R-P42）；未来新 bin ⇒ ADR §3.2「≥2 生产调用方」门先行。
  - **被否候选三**（防重造）：neocode `mcp` 诊断子命令（信息零新增＝平行第二面）／SSE 直挂（新信任面无证据）／人类 `/mcp call` 复活（逆向 2026-09-29 裁决）。

**T8 v2 死字段去留**（小）
- 现状：`nt_tui_app.rs` `reassembler` 字段构造后从未被喂（`.reassembler` 全零引用）。
- 二选一：删字段＋`shortcut:` 注（B11 触发器到时再建缝）或接 `feed`（＝提前建 B11 缝，违 B11 DESIGN §B1 纪律）⇒ 建议**删**。
- ✅ **落地记（2026-10-17，提交 `9548eba3d`）**——按建议**删**（4+/6−，仅 `nt_tui_app.rs` 一文件）：import＋字段（含旧 doc 注）＋构造三处删净；原址留 `shortcut:` 注（回访点＝B11 DESIGN §B1 触发器「首个 TUI 内查询发送点」到时按 `nt_neocode_input::InputReassembler` 重缝，契约指 `DESIGN-NEOCODE-B11-INPUT-2026-10-16.md`）。验证：干净检出隔离树全量 `--lib`＝**14027/0/41 ignored**（两跑：`2ee3af976`+文件 93.85s；**提交态 `9548eba3d` 复验 66.49s**，均 exit 0）。

**T9 布局与补全四件**（`complete`（L13 纯部 `4db7c0d62`）＋`launchpad`＋`sidepanel`＋`focus` → v2）
- 对标：分栏、命令板、`@` 补全排序。建议与 T4 同窗（同动 v2 布局/键位）。量级 Tier2–3。
- ✅ **落地记（2026-10-18，提交 `dcc97d61d`）**——四件全接，两文件 +966/−11（`nt_dialogue_tui.rs` +354／`nt_tui_app.rs` +623），rules crate 零改动：sidepanel＝`sidebar_geom`＝`split()`（93 列阈值／32%／Alt+Z 缩放，保 chat≥40）＋F2／Ctrl+B 别名；launchpad＝Alt+L 模态＋FocusRing 5 槽＋param 行值源全真（E10：effort 只展示）；complete＝`apply_key` 收口重算＋`rank`＋接受保留 `@`＋Esc 静默令牌＋恰配抑制（防 Enter 陷阱）；focus 环＝命令板消费。设计 `DESIGN-NEOCODE-T9-LAYOUT-2026-10-18.md`（§T9-8 含 P1 诚实注记：反向变异）。验证：隔离树提交态 `--lib`＝**14100/0/41**＋bin `neocode` 69/0＋rules 438/0（doc 3/0）＋`ntcode` 编译；探针 P1–P6 全红-还原 6/6。

### P2

**T10 `nt-neocli-rules` 退役裁决**
- 证据已备（§3 末）；动作：删或归档＋`check-layout.sh` 过时注记修正（该注释仍称其属「12 成员」，与现 15 成员清单不符；⚠️ 改该文件先避他窗 WIP）＋`doc-drift-baseline` 死路径清理。量级 Tier1（有据可裁）。
- ✅ **落地记（2026-10-18，提交 `3f1c2fe32`；30 文件 +10/−7633）**——**已删**（`crates/nt-neocli-rules`；归档＝git 历史，`git rm -r` 24 文件）：① 删前四证：不在 workspace 15 成员／`Cargo.lock` 零命中／`nt_neocli_rules` 外部 use 零（`rg -c` 口径）／CI＋`.neotrix` 零引用；② `check-layout.sh` 注记修正（12→15 成员：crates/ 下 14＋根 neotrix-core，注明已删）；③ `doc-drift-baseline.txt` 清 5 条 neocli 死链条目＋3 处引用文档注「已删」（`ABSORPTION-DSH-TUI`／`TODO-2026-10-13-REMAINING`／`CORE-PLUGIN-REVIEW-FULL`）⇒ 门前后对账：known 118→113、dead 90→90、skipped 43→48，死链集逐行 diff 空；④ `l1_action/mod.rs` 注释补退役行（锁审计 0 可疑）。隔离树 @`3f1c2fe32` 复验：checkout status 空＋`cargo check -p neotrix --lib --bin neocode`＝0 error（1m30s；10 警告均在他域文件与既有 dead fn，非本改动引入）。注：`check-drift-count.sh` 棘轮「账本外 90 > max 0」为 2026-10-15 后累积预存债（本窗前后 90→90 未变），未引入未处置——跨窗批量裁决事项。【2026-10-19 段 20 勘误追记：该预存债已全链收口——`88a6607a4`（90+1 认领）＋`2f760ac96`（+6）清偿、`71ee80e3f`（+2）收尾；干净检出 `--strict` DEAD 0／drift-count 0/0 绿。原判保留。】

## 5. 既定关口（不动，条件触发）

- B11 证据门真环：**触发器命中，已落（2026-10-18，`518b5b6ea`）**——TUI 启动期查询发送点＋读窗＋残差解码；设计 `docs/architecture/design/DESIGN-NEOCODE-TERM-QUERY-2026-10-18.md`（读窗纪律／查询集／残差）。
  - ✅ 落地记（2026-10-18 探针后验证）——隔离树 `.worktrees/b11-verify-da67`@`518b5b6ea` 复验：`--lib`＝**14109/0/41**（首跑 1 fail＝`test_xlsx_sheet_index_boundaries` 夹具竞态，复跑绿）；`--all-targets` 唯一残错＝bin `ntcode` E0614 **继承破损**（他窗 `8f1130ee3` 半箱化；`3af568d7a` 补 Box 配对后 HEAD 自愈——非本提交）；**变异探针 5 枚全红-还原**（A decoder 吞序列⇒红 2；B `preview_cells` 去 1000 箍⇒红 1；C `Claimed.seq` 置空⇒红 6；D `4|6` 换向⇒红 1；E zoom Fit 起跳⇒红 2；红名单见 handoff 段 16）；`nt_lock_audit`＝0 可疑。
- I6 预览窗：P2 排期；`img_stage` 纯部正是为它备的（与 T1 联动评审）。**2026-10-18 更新：上游条件「TUI 预览窗」已由 I4 v1 就位（`518b5b6ea`）——I6 可直接并入其状态机/发射器，不再等排期。** **2026-10-18 落地：I6 画廊＋caret-peek（`457add3ca`）——五性质全落地；偏离（I2 附件表／I7 结构化转录／I3 缩略图）已在设计文档 §1/§6 记账。**
- HTTP/MCP 投递＋27 无触发点事件：依赖裁决／R-P79 反向。
- daemon、web 面板、图表渲染器、模型评审员：承接审计「明确不做」。

## 6. 口径与复跑

- 消费矩阵复跑：

  ```sh
  rg -ln "nt_neocode_rules" neotrix-core/src --glob '*.rs'   # 消费者全景（应 7 文件）
  for m in undo focus launchpad sidepanel complete replay truncate toolcard \
           markdown img_stage trajectory trace_query retention wizard \
           instructions cursor; do echo "== $m"; rg -l "nt_neocode_$m" neotrix-core/src --glob '*.rs'; done
  ```

- neocli 孤儿复跑：`rg -n "nt-neocli-rules" --glob '**/Cargo.toml' .`（仅自身）＋ root `Cargo.toml [workspace] members`（15 成员）＋`rg -n neocli Cargo.lock`（零）。
- 七维算术平均：10-16 为 (4+3+3+3+4+3+3)/7≈3.29；10-17 为 (4.5+3.5+3+3+4+3.5+3.5)/7≈3.57。与审计头注 3.7 的加权口径不可直接比（其权重未公开，本表不追认也不推翻）；逐维变化以 §2 为准。
- 外部对标口径：第一梯队/吸收项目的能力主张取自本仓已落账证据（审计 §2 矩阵＋吸收文档），**未对上游做当日复核**；只用机制级引用，不用性能数字（PROSE-ONLY 纪律）。
- 本矩阵为 2026-10-17 快照；改 `.rs` 后须复跑（R-P16 近亲：结论必须可复算）。
