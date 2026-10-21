# DSH-TUI 交互能力续取清单（2026-10-21）

> **性质**：只读取证 + 清单。不改任何 `.rs`、不跑 cargo、不提交。
> **方向依据**：`docs/architecture/misc/governance/DIRECTION-RECOMMENDATIONS-2026-10-21.md` §5
> （接，但先出清单，逐条标「本地判据能否覆盖」，只接能自证的）。
> **成熟度台账**：`docs/architecture/neocode/NEOCODE-MATURITY-REFRESH-2026-10-20.md` §3.1 F 组
> （上游 913 行「剩余 ~240 行」未续取）与 §3.3（已取 3 机制 / 明示未取清单）。
> **前序交接**：`docs/sessions/2026-10/handoff-neocli-dsh-tui-continue-2026-10-12.md`
> （差量吸收两条纯规则：回放合并 + 消息投递门控/rewind 边界）。

---

## 1. 上游文件与版本说明

| 项 | 值 |
|---|---|
| 上游仓 | `https://github.com/ccch1mneyyy/dsh-TUI`（MIT） |
| 上游文件 | `docs/interaction.en.md` |
| 本地副本 | `/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/dsh/interaction.en.md` |
| 行数 | 924 行（`wc -l` 实测） |
| 字节数 | 72525 字节 |
| 抓取/落盘时间 | 2026-10-21 12:45（文件 mtime 实测） |
| sha256 | `72089b7b7cfd24efab49048573290a3f2d5554cff72471ec674d1d1b46f803fc` |
| 内容校验 | 文件内 `dsh-tui` 字样 16 处、`DSH` 45 处；含 launchpad / `/btw` / 双击 Esc rewind 等 dsh-TUI 专属语义 ⇒ 确为 dsh-TUI 交互规范 |

**诚实边界（出处）**：本地副本**无上游 commit SHA 落款**。同目录下 `meta.json` / `tree.json` /
`README.md` / `LICENSE` / `src/` 属于**另一个仓** `YuJunZhiXue/dsh-purge`
（`tree.json` 里 `dsh-TUI|ccch1mneyyy` 命中数 = 0；`README.md`/`LICENSE` 内容是 `404: Not Found`）
⇒ 这批文件**不可**用作 `interaction.en.md` 的出处证据，本清单只以文件内容本身为据。
仓内引用的 dsh-TUI 快照口径为「10-15 快照，4.6k★／1,716 commits」
（`NEOCODE-MATURITY-REFRESH-2026-10-20.md` §3.3），本清单**不**声称本地副本即该快照。

---

## 2. 判据口径

**「判据可覆盖」标记（两档，附具体判据形态）**

| 标记 | 含义 | 具体能写什么 |
|---|---|---|
| `可` | 能写成**纯规则**并用合成夹具单测 | 纯函数 / 纯状态机 / 纯几何 ⇒ `cargo test -p nt-neocode-rules` 里一条带夹具的用例；判据随代码进仓，不靠肉眼 |
| `不可` | 判据只能落在**真机**或**执行面** | 依赖真终端（Kitty 图形、真鼠标、剪贴板、原生光标、系统查看器、真机渲染）⇒ 只能真机格 / 伪终端探针，代码面无法自证 |

**「落点」列**：未吸且判据为 `可` 的条目，给出落点文件 + 是新函数还是扩现有函数 + 量级（S/M/L）。
已吸条目的落点列写 `—`。

**「量级」**：S ≈ 单文件 ≤120 行；M ≈ 单文件 120~400 行；L ≈ >400 行或需改宿主装配。

---

## 3. 清单表

### 3.1 输入与全局快捷键（上游 L5–36）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 1 | Enter：空闲发送／运行中 steer 到下一个 step 边界／已知 `/` 命令则执行／确认打开的菜单 | L9 | 已吸 `nt_neocode_gate.rs:147` ⇒ `decide` | 可（纯分类器 ⇒ 单测） | — | — |
| 2 | Tab：补全 `/` 命令与 `@` 文件；模型忙时把非空输入排为后续 | L10 | 部分：`nt_neocode_gate.rs:179` ⇒ `QueueFollowUp`；补全侧 `nt_neocode_complete.rs:32` | 可（纯函数 ⇒ 单测） | — | — |
| 3 | Ctrl+Enter：打断运行中的 turn 并立即处理该输入 | L11 | 已吸 `nt_neocode_gate.rs:180` ⇒ `InterruptAndDeliver` | 可（纯分类器 ⇒ 单测） | — | — |
| 4 | Shift+Enter / Ctrl+J 在光标处插换行；Ctrl+J 是终端报不出 Shift 时的回落；macOS Terminal.app 用 Option+Enter | L12 | 部分：`nt_dialogue_tui.rs:670` ⇒ Ctrl+J 换行；Shift+Enter 未建模 | 可（键 → 动作纯映射 ⇒ 单测） | `nt_neocode_edit.rs`（新，输入簇）新增 `newline_action(code, mods)` | S |
| 5 | Shift+Tab 循环配置的会话模式（默认 default → plan → full-access） | L13 | 已吸 `nt_neocode_permission.rs:88` ⇒ `Preset::cycle` | 可（纯函数 ⇒ 单测） | — | — |
| 6 | Alt/Option+Up 把最新一条未投递消息拉回编辑器 | L14 | 未吸 | 可（纯队列取件 ⇒ 单测） | `nt_neocode_held.rs` 新增 `take_latest()` | S |
| 7 | Up/Down：选菜单项；普通输入里翻历史或在多行文本中移动 | L15 | 已吸 `nt_dialogue_tui.rs:619/635` ⇒ 历史 + `move_cursor_row` | 可（纯状态机 ⇒ 单测） | — | — |
| 8 | Ctrl+V / Alt+V 插入剪贴板文本或文件；图片作持久附件发送；终端拦截 Ctrl+V 时用 Alt+V | L16 | 部分：`nt_neocode_keymap.rs:220` ⇒ `Action::Paste` 默认绑 ctrl+v；`nt_dialogue_tui.rs:951` 是「[paste]」占位；Alt+V 回落未建模 | 可（改键表纯数据 ⇒ 单测；真剪贴板读取另属真机） | `nt_neocode_keymap.rs` 扩默认表加 `alt+v` 同绑 + `nt_neocode_edit.rs` 粘贴入口判定 | S |
| 9 | Ctrl+G 用外部编辑器编辑当前输入（`$VISUAL` → `$EDITOR`）；保存退出回填；`:cq`/非零退出保留草稿；两者都没设就要求配置（**无 vi 回落**） | L17 | 未吸（`nt_neocode_keymap.rs` 有 `Action::ExternalEditor` 键位，但 `nt_dialogue_tui.rs:964` 是空占位） | 可（编辑器选择与退出码判定是纯函数 ⇒ 单测；真起进程属执行面） | `nt_neocode_edit.rs` 新增 `pick_editor(env)` + `editor_outcome(exit_code, content)` | S |
| 10 | Ctrl+Shift+E 展开全屏草稿编辑器（行号槽 + 当前行高亮 + 实时行/字符统计；Enter 插换行、Ctrl+Enter 发送、Esc 保留草稿；滚轮自由滚动；可改键） | L18 | 未吸 | 不可（依赖全屏 ratatui 布局与真机渲染） | 不接，走真机窗口 | — |
| 11 | Esc 阶梯：关帮助 → 关图片预览 → 关命令菜单 → 关文件菜单（仅当前 `@` token）→ 输入框有选区时**只清选区** → 保持队列选择器只离开选择器 → 打断 turn 并保持排队消息 → 清非空输入 → 空输入双击 = rewind；fullscreen 下先清鼠标选区（不复制） | L19 | 已吸 `nt_neocode_esc.rs:139` ⇒ `esc_step`（10 级纯优先级） | 可（纯状态机 ⇒ 单测） | — | — |
| 12 | Ctrl+Z 撤销草稿末次**词级**编辑（文本/光标/图片整体）；提交、历史回话、会话切换终止撤销史；与 Esc Esc 的对话 rewind 不是一回事；可改键 | L20 | 部分：`nt_neocode_undo.rs:27/31` ⇒ `UNDO_CAP=100` + `UndoStack`（通用快照栈）；「词级」粒度与「提交终止史」接线未建模 | 可（纯栈 ⇒ 单测） | `nt_neocode_undo.rs` 新增 `push_word_snapshot` + `nt_neocode_edit.rs` 接线提交/回话/切会话时 `clear()` | S |
| 13 | 图片预览开着时 Esc / Ctrl+C / Enter 关预览并恢复底下的界面；其它键**不透传** | L21 | 已吸 `nt_tui_app.rs:1790-1814` ⇒ 预览模态臂吞键 | 可（模态吞键纯判定 ⇒ 单测） | — | — |
| 14 | 图片模态里 Left/Right 上/下一图，不回绕；caret peek 时箭头归提示行 | L22 | 已吸 `nt_tui_app.rs:1808-1809` ⇒ `nav_gallery`（不回绕） | 可（纯导航 ⇒ 单测） | — | — |
| 15 | 空输入时按 ← 打开会话管理器（同 `/bg`） | L23 | 未吸 | 可（键 → 动作映射 ⇒ 单测） | `nt_neocode_sessions.rs` 新增 `open_manager_on_empty_left` 判定 + TUI 接线 | S |
| 16 | Ctrl+C 阶梯：工作中打断；打断仍在落定时再按一次强制退出；空闲清非空输入；空闲且有选区则复制到剪贴板（保留选区可继续编辑）；空输入按两次退出 | L24 | 部分：`nt_dialogue_tui.rs:596` ⇒ Ctrl+C/D 直接 `Finish`（结束本轮），四段阶梯未建模 | 可（阶梯判定纯函数 ⇒ 单测；剪贴板写入腿属真机） | `nt_neocode_esc.rs` 旁新增 `nt_neocode_ctrlc.rs`（输入簇）`ctrl_c_step()` | S |
| 17 | Ctrl+D 与 Ctrl+C 同一套阶梯 | L25 | 未吸（与 #16 同一条实现，不另计一条规则） | 可（同 #16：阶梯判定纯函数 ⇒ 单测） | 同 #16（`nt_neocode_ctrlc.rs`） | S |
| 18 | Ctrl+O 切换实录/详细（含完整推理与工具参数输出）；也是长行折叠的逃生口（点折叠行也切换） | L26 | 部分：`nt_neocode_replay.rs:100` ⇒ `fold_long_line`（1000 字符 + `… N chars folded`）；`nt_dialogue_tui.rs:968` ⇒ `Action::Details` 布尔切换 | 可（纯折叠 ⇒ 单测） | `nt_neocode_replay.rs` 扩「可展开折叠」双向态（`FoldState`） | S |
| 19 | Ctrl+P 切换启动时显示的已载上下文面板 | L27 | 未吸（仓内 `ctrl+p` 绑到 `Action::CommandPalette`，与上游语义**不同**，见 §5 不接说明） | 可（面板开关纯状态 ⇒ 单测） | `nt_neocode_status.rs` 扩 `ContextPanelState` | S |
| 20 | Ctrl+B 侧栏三态：关 → 开并聚焦右列 → 已开且聊天聚焦则聚焦右列 → 面板聚焦则关并回聊天；仅 fullscreen 且内容宽 ≥93 列才分栏，窄端/行内该键无操作 | L28 | 部分：`nt_neocode_sidepanel.rs:43` ⇒ `split`（93 列阈值 + zoom 几何）已吸；三态焦点机未吸；`nt_dialogue_tui.rs:976` 只有布尔 toggle | 可（三态纯状态机 ⇒ 单测） | `nt_neocode_sidepanel.rs` 新增 `focus_step()`（三态） | S |
| 21 | Alt+Z 缩放活动侧栏（聊天列保最小宽）；再按还原 | L29 | 已吸 `nt_neocode_sidepanel.rs:43`（zoomed 分支）+ `nt_dialogue_tui.rs:980` | 可（纯几何 ⇒ 单测） | — | — |
| 22 | Ctrl+T 打开轨迹场景（同 `/trace`）；`q`/`Esc` 返回会话 | L30 | 部分：`nt_neocode_trajectory.rs` 纯模块已吸；`nt_dialogue_tui.rs:972` ⇒ `Action::Trajectory` 是空占位 | 可（场景键位纯状态机 ⇒ 单测） | `nt_neocode_trajectory.rs` 扩场景键位映射 + TUI 接线 | M |
| 23 | Ctrl+R 打开输入历史搜索；重复按或按 Down 取下一条结果 | L31 | 部分：`nt_neocode_keymap.rs:221` ⇒ `Action::HistorySearch` 已绑；`nt_dialogue_tui.rs:960` 无面板 | 可（搜索结果游标纯函数 ⇒ 单测） | `nt_neocode_edit.rs` 新增历史搜索游标 + TUI 接线 | S |
| 24 | Ctrl+L 清屏并强制物理终端重绘 | L32 | 未吸（全仓 `ctrl+l`/`redraw` 命中数 = 0） | 不可（物理重绘是终端 I/O，代码面只能验证「发出了重绘请求」而非真重绘） | 不接（真机格） | — |
| 25 | 输入为空时按 `?` 打开快捷键与命令帮助 | L33 | 已吸 `nt_neocode_keymap.rs:227` + `nt_dialogue_tui.rs:985` ⇒ `Action::Help`（非空输入时落回插入臂） | 可（纯判定 ⇒ 单测） | — | — |
| 26 | 帮助内 ↑/↓、PgUp/PgDn、Home/End 按行/页/跳端滚动；Esc 关 | L34 | 未吸（`nt_dialogue_tui.rs:932` 只有 pageup/pagedown 标签字符串，无帮助内滚动律） | 可（滚动目标计算纯函数 ⇒ 单测） | `nt_neocode_focus.rs` 或新建 `nt_neocode_help.rs` 增滚动目标计算 | S |
| 27 | 实录 PgUp/PgDn 按整屏翻页（每次少一行）；让位给帮助与打开的浮层（它们翻自己的列表）；行内模式不接管（历史归终端原生回滚） | L35 | 未吸 | 可（翻页目标纯函数 ⇒ 单测） | `nt_neocode_focus.rs` 增翻页目标计算 | S |
| 28 | Shift+Up 进入消息选择；方向键移动，Enter 展开一行，Esc 退出 | L36 | 未吸 | 可（纯选择状态机 ⇒ 单测） | `nt_neocode_sessions.rs` 或新建 `nt_neocode_msgsel.rs` | M |

### 3.2 改键与平台修饰键（上游 L38–51）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 29 | 可改键集合：粘贴、历史搜索、外部编辑器、`Ctrl+O/T/P/R/L`、侧栏（`Ctrl+B`/`Alt+Z`）、子 agent 面板、显示全部、todo 折叠 | L38-40 | 部分：`nt_neocode_keymap.rs:38` ⇒ `Action` 14 项（含我方 D8 会话导航 4 项），与上游集合不完全对应 | 可（纯数据 ⇒ 单测） | `nt_neocode_keymap.rs` 扩 `Action` 子集对齐上游命名 | S |
| 30 | 改键写法：逗号分隔多个组合；留空恢复默认；保存即时生效 | L42 | 部分：`nt_neocode_config.rs:354` 解析 + `nt_neocode_keymap.rs:297` `remap` 即时写入；「逗号分隔多组合」「留空恢复默认」未见 | 可（纯解析 ⇒ 单测） | `nt_neocode_config.rs` 扩 `[keymap]` 多值解析 + `Keymap::restore_defaults()` | S |
| 31 | 与固定编辑键或另一动作冲突的组合被拒绝 | L43 | 已吸 `nt_neocode_keymap.rs:297` ⇒ `RemapError::FixedKey` / `Duplicate` | 可（纯函数 ⇒ 单测） | — | — |
| 32 | 部署可用 `shortcuts.<action>` 在 cordis.yml 里钉住组合 | L44 | 未吸 | 可（配置解析纯函数 ⇒ 单测） | `nt_neocode_config.rs` 扩 `shortcuts` 段解析 | S |
| 33 | macOS 上 `Ctrl+<key>` 绑定同时接受 `⌘<key>`；只有 Ctrl+C / Ctrl+D 留在 Ctrl（避免撞系统级 ⌘C 复制） | L48-49 | 未吸 | 不可（依赖终端是否发扩展键序列） | 不接（真机格） | — |
| 34 | `⌘` 需要终端支持扩展键盘协议（iTerm2 / kitty / WezTerm / ghostty / tmux） | L50-51 | 未吸 | 不可（依赖真机终端能力） | 不接（真机格） | — |

### 3.3 `/` 的两种含义与插件扩展面（上游 L53–75）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 35 | 正常输入里 `/` 开斜杠命令补全 | L55 | 已吸 `nt_neocode_complete.rs:32` + `nt_dialogue_tui.rs:762` 补全菜单 | 可（纯分类 ⇒ 单测） | — | — |
| 36 | 在 Ctrl+O 的实录视图里 `/` 开全会话搜索；`n`/`N` 前后跳匹配 | L56 | 未吸 | 可（查询与游标纯函数 ⇒ 单测） | `nt_neocode_trace_query.rs` 扩「全文搜索」谓词 + 游标 | M |
| 37 | 插件可经 `tuiShortcuts` 注册额外组合，必须带 Ctrl 或 Alt；内置绑定优先；冲突组合在注册时被拒 | L60-62 | 未吸 | 可（注册表合并与冲突判定纯函数 ⇒ 单测） | `nt_neocode_keymap.rs` 扩插件绑定合并 + 冲突拒收 | M |
| 38 | 托管插件对话框（选择/确认/输入）开着时独占键盘：↑↓ 移动、Enter 确认、Esc 取消 | L63 | 未吸 | 可（模态吞键纯判定 ⇒ 单测） | `nt_neocode_edit.rs` 增模态键路由 | S |
| 39 | 插件可贡献提示行上方一行文本，或至多三行的紧凑富状态视图（宿主暴露 `tuiStatus.registerView`） | L64 | 未吸 | 可（行数上限纯判定 ⇒ 单测） | 新建 `nt_neocode_plugin.rs`（输入簇） | M |
| 40 | 富视图只收宿主 Box/Text/Image 与终端尺寸；fullscreen 下 click/hover/drag 可用；视图**不占**键盘 | L65 | 未吸 | 不可（富视图渲染与鼠标依赖真机） | 不接（真机格） | — |
| 41 | Kitty 探针成功后，宿主把图放大/降采样到保留 cell 框的物理像素，保持宽高比居中透明留白；用终端报告的 cell 几何（或保守默认）；超像素预算则降采样 | L67-71 | 部分：`nt_neocode_img_probe.rs:509` ⇒ `img_preview_sized`；`nt_neocode_img_stage.rs` ⇒ `fit_into` | 不可（真机几何测量 ⇒ 只能伪终端探针/真机） | 不接（真机格；纯算式已在仓） | — |
| 42 | 16 MiB 帧预算同时约束解码源与拟合后栅格；超预算的图保留文本 fallback | L72-73 | 已吸 `nt_neocode_img_stage.rs:51` ⇒ `FRAME_MAX_BYTES = 16 MiB` | 可（纯常量与判定 ⇒ 单测） | — | — |

### 3.4 落地页与首次向导（上游 L77–153）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 43 | 启动落地页与首次向导各自独占键盘；两者只把结果交回聊天屏，不加新行为 | L79-80 | 部分：`nt_tui_app.rs:1839-1864` 落地页键臂；`nt_neocode_wizard.rs` 步骤流转 | 可（独占键判定纯函数 ⇒ 单测） | — | — |
| 44 | 落地页可打印输入进输入框；行首是 `/` 时前缀从 `❯` 变 `⌘` | L82-83 | 未吸 | 可（前缀判定纯函数 ⇒ 单测） | `nt_neocode_launchpad.rs` 新增 `prefix_for(line)` | S |
| 45 | 落地页用终端原生光标，继承终端的形状/颜色/闪烁/拖尾；光标移动不加格也不吞字符；静态渲染保留主题回退 | L84-85 | 部分：`nt_neocode_cursor.rs:27` ⇒ `cursor_shown`（0.5s 熄灭）纯策略 | 不可（真机光标形态/拖尾） | 不接（真机格；纯策略已在仓） | — |
| 46 | Alt+R 继续最近会话（落地页独占键，无可继续时无操作，可在 `/settings` 改键） | L86-88 | 未吸 | 可（键 → 动作映射 ⇒ 单测） | `nt_neocode_launchpad.rs` 新增 `continue_slot()` 判定 | S |
| 47 | 前导 `/` 开命令面板（与聊天编辑器同数据源同组件）：↑↓ 移选、Tab 把选中命令**补全**到输入框且光标在末尾、Enter/点击**运行**并清空输入、Esc 只关面板保留草稿 | L89-92 | 未吸（仓内 `Alt+L` 命令板 `nt_tui_app.rs:1914` 是另一入口，非命令面板） | 可（面板交互纯状态机 ⇒ 单测） | `nt_neocode_complete.rs` 扩「命令面板」查询域 + `nt_neocode_launchpad.rs` 面板状态 | M |
| 48 | 面板关掉后 Enter 直接发送该行；前导 `/` 的行（含插件/注册表命令）走聊天页的合并命令表，**永不进模型** | L93-94 | 部分：`nt_neocode_gate.rs:147` 已把「前导 / 且不在命令表」判为非命令（空闲发模型） | 可（纯判定 ⇒ 单测） | `nt_neocode_gate.rs` 扩「命令表成员」判定（表外 `/word` 的去向） | S |
| 49 | ↑/↓/Tab 走焦点环（输入框 → 下方四段参数 → 快捷动作 → 提示行）；Enter 激活焦点项（提示行上 Enter 轮转提示）；打字回输入框；Esc 清非空行、空时开会话；空行 Ctrl+C 走退出通道 | L95-98 | 部分：`nt_neocode_focus.rs` ⇒ `FocusRing`（环形）已吸；其余行为腿未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_focus.rs` 扩「焦点项 → 动作」映射 | S |
| 50 | 参数行四段（model·effort·mode·permission）各段可点，开与聊天页**同一** picker；picker 渲染在落地页上方并独占键盘（Esc 回到落地页）；选中值就地更新行且草稿不动；点别处关闭它、点另一段换 picker | L99-105 | 部分：`nt_neocode_launchpad.rs:62` ⇒ `layout_row`（行布局）已吸；picker 交互未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_launchpad.rs` 新增 `ParamPickerState` | M |
| 51 | 四段**全部留在行上**：放不下时只截超长段尾部加 `…`；permission 段**永不截断**；悬停超长段约 600ms 显示全名卡；只有当完整 permission 名都放不下时，才从尾部**整段丢弃**（permission → mode → effort → model），并同时把它们移出焦点环 | L106-113 | 已吸 `nt_neocode_launchpad.rs:62` ⇒ `layout_row`（`SegOut` 截断/丢弃序） | 可（纯布局 ⇒ 单测） | — | — |
| 52 | 入口行：`Continue "…"`（Alt+R，无可继续时该槽不存在）· `Sessions & workspaces` · `Settings` · `Kernel · <当前内核>` · 条件槽（后台作业运行中 > 检测到更新 > 达成用星里程碑且未点星 > 回落 Help） | L114-119 | 未吸 | 可（条件优先级纯函数 ⇒ 单测） | `nt_neocode_launchpad.rs` 新增 `entry_slots()` | M |
| 53 | 从落地页打开的全屏页渲染在落地页**上方**，Esc 带回（草稿、参数、焦点完整）；离开落地页进入聊天的**唯一**方式是提交一行非命令文本 | L120-122 | 未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_launchpad.rs` 扩屏幕栈 | M |
| 54 | 落地页上的覆盖层是**干净切口**：覆盖矩形内每格填空格（宿主字形不渗透），但不发背景色（无白块；Kitty 启动图仍透出；聊天页 picker 不受影响） | L122-125 | 未吸 | 不可（真机渲染） | 不接（真机格） | — |
| 55 | 提示行：点击轮转（三条提示循环，首次运行提示优先且不轮转）；键盘路径＝焦点环 + Enter；约 10s 自动轮转，手动轮转重置计时；切换只换文本，不改行高与居中 | L126-128 | 部分：`nt_neocode_launchpad.rs` 行布局已吸；轮转计时器未吸 | 可（计时与轮转序纯状态机 ⇒ 单测） | `nt_neocode_launchpad.rs` 新增 `TipsState` | S |
| 56 | 左下工作目录板可点 ⇒ 开 `/workspace` 菜单；右下板首行 `dsh-tui v<TUI>`，随后**每个已注册后端**一行（`▸ DSH · dsh-core v<kernel>` / `Claude · claude-code v<CLI>` / `Codex · codex-cli v<CLI>`）；`▸` 标当前内核、其余行暗色；不可用内核追加原因；版本读不出只显示名；探测中显示 *Checking…*；**签入状态不进板**；整块可点开内核选择器；所有行右缘齐平；窄端按既有 truncate-middle 截 | L129-141 | 未吸 | 不可（需探测后端版本 + 真机渲染） | 不接（执行面 + 真机格） | — |
| 57 | 向导：←→ 换步（第 3 步的努力度滑块与深入后的模型列表除外，横向键归子控件）；Tab 在「语言/主题」与「模型/努力度/工作区」两面板间切；↑↓ 移选；Enter 执行当步（第 1 步重查连通性、第 3 步钻 provider/换模型/开工作区选择器——**努力度不经 Enter**，只由 ←→ 且随移动生效）；主题面板光标移动即预览，**语言面板 Enter 才应用**；最后一步 Enter 完成并记录（焦点在快捷键卡时记录指南，在命令卡时试命令）；Esc 跳过（**不记录**，下次启动再问） | L142-149 | 部分：`nt_neocode_wizard.rs` 步骤流转（含跳过不记录）已吸；子控件键归属未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_wizard.rs` 扩「步骤 → 键动作」映射 | M |
| 58 | 鼠标：落地页快捷动作（悬停变强调蓝加粗，离开恢复暗色）、参数段、命令面板、提示行、向导「Try it」卡片、工作区选择器都可点，点击走与键盘相同的命令路径 | L150-153 | 未吸 | 不可（真鼠标） | 不接（真机格） | — |

### 3.5 编辑键（上游 L155–168）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 59 | Left/Right 按字符移动；**有选区时塌缩到对应边** | L159 | 部分：`nt_dialogue_tui.rs:654/658` 逐字符移动已吸；仓内无选区状态 | 可（纯光标算式 ⇒ 单测） | `nt_neocode_edit.rs` 新增 `move_caret(dir, has_selection)` | S |
| 60 | Ctrl+Left/Right、Alt/Option+Left/Right 按**空白分隔词**移动；落地页也支持 | L160 | 未吸 | 可（纯边界算式 ⇒ 单测） | `nt_neocode_edit.rs` 新增 `word_boundary(text, caret, dir)`（与 vim 的 w/b 同源，单主表共用） | S |
| 61 | Home/End 移到当前**逻辑行**首/尾 | L161 | 已吸 `nt_dialogue_tui.rs:662/666` ⇒ `line_start`/`line_end` | 可（纯函数 ⇒ 单测） | — | — |
| 62 | Ctrl+A 开子 agent 面板（编辑器里 Mod+A 仍移到行首）；Ctrl+E 移到行尾，并展开或折叠长实录里的隐藏旧行 | L162 | 未吸 | 可（纯键 → 动作映射 ⇒ 单测） | `nt_neocode_edit.rs` 新增 Ctrl+A / Ctrl+E 动作 | S |
| 63 | Ctrl+U 删除光标前的内容 | L163 | 未吸 | 可（纯删除算式 ⇒ 单测） | `nt_neocode_edit.rs` 新增 `delete_before_caret` | S |
| 64 | Ctrl+K 删除光标后的内容 | L164 | 未吸 | 可（纯删除算式 ⇒ 单测） | `nt_neocode_edit.rs` 新增 `delete_after_caret` | S |
| 65 | Ctrl+W / Alt+Option+Backspace 删除前一个词；**已暂存的图片附件整体删除** | L165 | 未吸 | 可（纯删除算式 ⇒ 单测） | `nt_neocode_edit.rs` 新增 `delete_prev_word`（附件 token 按整体删） | S |
| 66 | Backspace/Delete 删光标前/后一个字符；**有选区时删整个选区** | L166 | 部分：`nt_dialogue_tui.rs:726/735` 逐字符删除已吸；选区语义未吸 | 可（纯删除算式 ⇒ 单测） | `nt_neocode_edit.rs` 新增 `delete_at(dir, selection)` | S |
| 67 | 输入**替换活动选区**（标准编辑器语义），光标落在插入文本之后 | L167 | 未吸 | 可（纯编辑算式 ⇒ 单测） | `nt_neocode_edit.rs` 新增 `insert_replacing_selection` | S |

### 3.6 vim 编辑模式（上游 L169–197）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 68 | `/vim` 切换提示输入的 vim 编辑（**会话级**，不持久化） | L171 | 已吸 `nt_neocode_vim.rs`（会话级状态机）+ `nt_dialogue_tui.rs` vim 门 | 可（纯状态机 ⇒ 单测） | — | — |
| 69 | 提示显示 `INSERT` 徽，输入照常 | L173 | 部分：`nt_neocode_vim.rs` 有 INSERT/NORMAL 态 | 可（纯状态 ⇒ 单测） | — | — |
| 70 | Esc 切到 `NORMAL` 徽，裸键走 vim 语义 | L174 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 71 | `h`/`l` 左右移一个字符 | L178 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 72 | `j`/`k` 上下移一行（多行输入） | L179 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 73 | `0`/`^`/`$` 行首 / 首个非空白 / 行尾 | L180 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 74 | `w`/`b` 下一个/上一个词首（空白分隔） | L181 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 75 | `x`/`X` 删光标处/前字符（行尾时 `x` 删最后一个字符） | L182 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 76 | `d`+第二键：`dd` 删整行（含换行）、`d$` 删到行尾、`d0`/`d^` 删到行首、`dw` 删到词尾 | L183 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 77 | `u` 撤销上一次 vim 编辑（栈上限 100） | L184 | 已吸 `nt_neocode_undo.rs:27` ⇒ `UNDO_CAP = 100` | 可（纯栈 ⇒ 单测） | — | — |
| 78 | `i`/`I`/`a`/`A` 在光标处 / 首个非空白 / 光标后 / 行尾进入 INSERT | L185 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 79 | `o`/`O` 在下方/上方开新行后进 INSERT | L186 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 80 | `/` 插入 `/` 并回 INSERT（同时打开命令菜单） | L187 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 81 | NORMAL 下 Esc 取消待定的 `d`；否则无操作（清空/双 Esc rewind 语义停用） | L188 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 82 | Enter/Tab/方向键/`Ctrl+*` 组合**原样透传**（提交、补全、历史、编辑快捷键等） | L189 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 83 | 其它裸键忽略，**绝不插入** | L190 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |
| 84 | vim 开着时 Esc 归 vim：时间回退用 `/rewind`（或退出 vim 后双 Esc） | L192-194 | 部分：vim 门已吸；`/rewind` 不在命令表 | 可（纯键映射 ⇒ 单测） | `nt_neocode_gate.rs:41` `UI_COMMANDS` 加 `/rewind` + TUI `dispatch_slash` 同步 | S |
| 85 | 运行中，INSERT 态的 Esc 只回 NORMAL；打断用 Ctrl+C / Ctrl+Enter | L195 | 已吸 `nt_neocode_vim.rs` + `nt_dialogue_tui.rs:543` vim 门前置 | 可（纯状态机 ⇒ 单测） | — | — |
| 86 | NORMAL 态用 Ctrl+C 或 `dd` 清草稿 | L196 | 已吸 `nt_neocode_vim.rs` | 可（纯状态机 ⇒ 单测） | — | — |

### 3.7 括号粘贴（上游 L198–206）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 87 | 右键或终端原生粘贴命令送来的括号粘贴保留普通文本与换行，**不被误当成 Enter 键** | L198-199 | 未吸（仓内无粘贴入口；`paste` 只命中改键动作与「[paste]」占位） | 可（纯字节处理 ⇒ 单测） | 新建 `nt_neocode_paste.rs`（输入簇） | M |
| 88 | 终端 ANSI 控制字符在入口被剥除 | L202 | 未吸（`nt-term-viz/src/table.rs:108` 有 `strip_ansi`，但不在粘贴路径） | 可（纯字符串 ⇒ 单测） | `nt_neocode_paste.rs` 新增 `strip_ansi_controls`（复用 nt-term-viz 原语） | S |
| 89 | 多行粘贴不留游离 `_`、不丢字符：Windows 终端以 win32-input-mode 记录送来的粘���，其泄漏进负载的键记录按 `Uc` 字段解码回字符（含换行，经同一 CR+LF 折叠），故 chip 行数等于真实行数 | L203 | 未吸 | 可（纯记录解码 ⇒ 单测） | `nt_neocode_paste.rs` 新增 win32 记录解码器 | M |
| 90 | 解码**需要证据**：只有**过渡对**（同一个 `Uc` 的按下与释放）才解码回字符；孤立记录（无成对证据）仍整条当协议 token 剥除且**不恢复** `Uc`；无字符意义的记录（`Uc=0` 合成的、无文本的键记录）同理 | L203 | 未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_paste.rs` 新增「证据对」状态机 | M |
| 91 | 剥离与解码都需要证据：完整记录**先于** ESC-less 尾被消费（记录永不被切半、孤儿 ESC 不吃掉它后面的负载字符）；尾必须能独立成一个 token；焊进负载自身单词里的类记录串**按字节保留**（可见残留优于静默丢失）；只有五分隔符记录文法匹配，故真下划线与形似记录的括号文本不受影响 | L204 | 未吸 | 可（纯文法 ⇒ 单测） | `nt_neocode_paste.rs` 新增记录文法与切分顺序 | M |
| 92 | 粘贴的 CRLF 折叠：一个 CR+LF 对产生**一个**换行而非两个；仅 LF 与孤立 CR 保持原行为 | L205 | 未吸 | 可（纯字符串 ⇒ 单测） | `nt_neocode_paste.rs` 新增 `fold_crlf` | S |
| 93 | 制表符在入口展开为空格 | L206 | 未吸（全仓 `expand_tab`/`tab_expand` 命中数 = 0） | 可（纯字符串 ⇒ 单测） | `nt_neocode_paste.rs` 新增 `expand_tabs` | S |

### 3.8 全屏草稿编辑器（上游 L208–234）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 94 | Ctrl+Shift+E（或输入行末的 `⛶`）把当前草稿展开成整屏编辑器，与行内提示**共享同一编辑状态**（光标/选区/折叠/vim 模式） | L210-213 | 未吸（全仓 `fullscreen_editor\|expand_editor\|draft_editor` 命中数 = 0） | 不可（整屏布局与真机渲染） | 不接（真机格） | — |
| 95 | 可在 `/settings` → `dsh-tui`（`expandEditor`，默认开）关掉；关掉后两个入口（`⛶` 与快捷键）同时消失 | L215 | 未吸 | 可（开关纯状态 ⇒ 单测） | `nt_neocode_config.rs` 扩 `expandEditor` 配置项 | S |
| 96 | 外观：圆形边框（会话强调色/plan 色）；左侧行号槽（宽度随行数缩放，光标行号高亮）；光标行柔和背景；标题行实时行/字符统计；状态行 `Ln L, Col C` + vim 徽 | L216-220 | 未吸 | 不可（真机渲染） | 不接（真机格） | — |
| 97 | 键：Enter 插换行（**永不误发**）；Ctrl+Enter 或 `⏎ Send` 发送并折叠；Esc 分层（先清选区，再折叠并保留草稿）；Tab 插 4 空格缩进；其余编辑键与行内一致 | L221-226 | 未吸 | 不可（整屏编辑器与行内共享状态的接线需要真机） | 不接（真机格；Tab=4 空格可单测，另见 §4 批次建议） | — |
| 98 | 折叠块与全屏编辑器**互斥**：折叠态下大粘贴仍折成 chip，展开编辑器则把它展开（同点 chip）；编辑器里的粘贴是普通可直接编辑文本；折叠回来**不重新折** | L227-229 | 未吸 | 不可（依赖全屏编辑器） | 不接（真机格） | — |
| 99 | 鼠标：点击定位光标、拖拽建选区、双击选词、Ctrl+C 复制；几何按行号槽宽修正；滚轮自由滚视口（浏览不回弹到光标，任何光标移动重新跟随）；Send/Collapse 按钮可点并带悬停反馈 | L230-233 | 未吸 | 不可（真鼠标 + 真机渲染） | 不接（真机格） | — |
| 100 | 与 Ctrl+G 互补：不需要 `$VISUAL/$EDITOR`，**不离开终端** | L234 | 未吸 | 不可（依赖全屏编辑器存在） | 不接（真机格） | — |

### 3.9 `@` 文件引用与图片（上游 L236–288）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 101 | 消息**任意位置**输入 `@` 即开文件补全 | L240 | 已吸 `nt_neocode_complete.rs:32` + `nt_dialogue_tui.rs` 补全单点重算 | 可（纯分类 ⇒ 单测） | — | — |
| 102 | 继续输入即过滤；Tab/Enter 选；目录可再深入 | L242 | 部分：`nt_neocode_complete.rs:135` ⇒ `rank`；目录枚举属执行面 | 可（排序纯函数 ⇒ 单测） | — | — |
| 103 | 纯片段**模糊**匹配（前缀/边界与短路径加权）：`@ment` 命中 `src/utils/mentions.ts` | L243 | 已吸 `nt_neocode_complete.rs:58` ⇒ `fuzzy_score` | 可（纯打分 ⇒ 单测） | — | — |
| 104 | 路径形查询（`@src/`、`@./`、`@../`、`@~/`、`@D:\`，或任何含分隔符的）**只读该目录**做本地补全 | L244 | 已吸 `nt_neocode_complete.rs:22/32` ⇒ `QueryKind::PathScoped` | 可（纯分类 ⇒ 单测） | — | — |
| 105 | Esc 只关当前 `@` token 的菜单；异步刷新保留已选候选 | L245 | 部分：`nt_dialogue_tui.rs:762` ⇒ Esc 只关菜单 | 可（纯状态机 ⇒ 单测） | `nt_neocode_complete.rs` 扩「刷新保选中」判定 | S |
| 106 | 文本文件与目录列表按**文本**附；PNG/JPEG/WebP/GIF 按持久 Harness 图像块发送 | L246 | 部分：`nt_neocode_img_stage.rs` + `nt_neocode_gallery.rs`（图片侧已吸）；文本侧未吸 | 可（类型判定纯函数 ⇒ 单测） | `nt_neocode_gallery.rs` 新增 `attachment_kind(path)` | S |
| 107 | 读取使用活动工作区文件系统，含 provider 自有工作区 | L247 | 未吸 | 不可（执行面 + provider 工作区） | 不接（执行面） | — |
| 108 | Ctrl+V 时，从文件管理器复制的**文件**插入为路径 | L251 | 未吸 | 不可（真剪贴板） | 不接（真机格） | — |
| 109 | 文件管理器范围：Finder、Windows Explorer、GNOME Files、KDE Dolphin 等 | L253 | 未吸 | 不可（真剪贴板） | 不接（真机格） | — |
| 110 | 复制的图片文件与剪贴板位图一样进附件仓，显示为 `[Image #N]` | L254 | 部分：`nt_neocode_gallery.rs:200/207` ⇒ `ref_at`/`ref_text` | 可（纯文本扫描 ⇒ 单测） | — | — |
| 111 | 暂存失败时该 token **回落为 `@` 引用** | L255 | 未吸 | 可（纯回落判定 ⇒ 单测） | `nt_neocode_gallery.rs` 新增回落规则 | S |
| 112 | 提交提示时发送真实图像块；**提示里永不含 base64** | L256-257 | 已吸 `nt_neocode_img_stage.rs`（`ENCODED_MAX_BYTES` 等预算常量）+ `nt_neocode_gallery.rs` | 可（纯常量/扫描 ⇒ 单测） | — | — |
| 113 | 终端把拖放转发为粘贴文本时（Ghostty 走 PTY 的 shell 转义路径），**仅当**它恰好是一个存在的本地图像路径才暂存；有歧义保持逐字文本 | L259-261 | 未吸 | 可（纯判定 ⇒ 单测；「路径存在」属执行面） | `nt_neocode_gallery.rs` 新增 `single_existing_image_path` 判定 | S |
| 114 | 已暂存的 `[Image #N]` 在编辑器里是**一个整体**：光标绝不落在其内；←/→ 跨过它；末位 Backspace / 首位 Delete / Ctrl+W 整体删除它；选区边缘落入其中则扩张到覆盖整个 token | L262-266 | 未吸 | 可（纯 token 边界算式 ⇒ 单测） | `nt_neocode_edit.rs` 新增图片 token 边界算式 | M |
| 115 | 它用主题强调色渲染，光标停在其首时整体反转；点击它把光标置首并开预览 | L267 | 部分：`nt_neocode_gallery.rs` 已建模 token | 不可（真机渲染 + 真点击） | 不接（真机格） | — |
| 116 | token 被选中（光标在其首）时预览**自动打开**，光标离开即关；紧跟 token 的那一格不算 | L268-269 | 未吸 | 可（纯状态判定 ⇒ 单测） | `nt_neocode_gallery.rs` 新增 `peek_open_for(caret)` | S |
| 117 | 预览开着时键盘仍归提示行，←/→ 在图之间走，卡片跟随 | L270 | 已吸 `nt_tui_app.rs:1808` ⇒ `nav_gallery` | 可（纯导航 ⇒ 单测） | — | — |
| 118 | 点已暂存的 `[Image #N]` token 或实录缩略图 ⇒ 打开**一个共享的居中预览**；Esc 或点卡外关掉它（直到光标离开再回来）；点 token 一定显示 | L274-276 | 部分：`nt_tui_app.rs:2251/2701` ⇒ `open_image_preview`；「直到光标离开再回」的抑制态未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_gallery.rs` 扩预览抑制态 | S |
| 119 | 预览时提示行、状态行与粘性头**仍可见** | L277 | 未吸 | 不可（真机渲染） | 不接（真机格） | — |
| 120 | Open original 用系统查看器打开原始字节，保留颜色与动画 | L278 | 未吸 | 不可（真系统查看器） | 不接（真机格） | — |
| 121 | 没有 Kitty/Sixel 图形时，预览回落为**仅元数据**卡；窄终端同样 | L279 | 已吸 `nt_neocode_img_probe.rs:498` ⇒ `img_preview` 的 `TextFallback` 分支 | 可（纯路由判定 ⇒ 单测） | — | — |
| 122 | Left/Right（或底部 ‹/› 控件）上/下一图，**不回绕**，并带当前/总数计数 | L283 | 已吸 `nt_neocode_gallery.rs:315/330` ⇒ `counter`/`nav` | 可（纯导航 ⇒ 单测） | — | — |
| 123 | 每张图初始为 Fit；Fit 回整图；100% 显示原始像素；`+/-` 选 100%/200%/400%/800%，标题显示当前档 | L284-285 | 已吸 `nt_neocode_img_stage.rs:60` ⇒ `ZoomLevel`（Fit/P100/P200/P400/P800） | 可（纯枚举/算式 ⇒ 单测） | — | — |
| 124 | 用拖拽、滚轮或箭头按钮平移 | L286 | 未吸 | 不可（真鼠标 + 真机渲染） | 不接（真机格） | — |
| 125 | 显示**实际像素**需要实测终端 cell 尺寸 | L287 | 部分：`nt_neocode_img_probe.rs` ⇒ `cell_geometry_or_default`（保守默认）已吸 | 不可（实测几何） | 不接（真机格） | — |
| 126 | 会话切换或阻塞对话框会关闭预览 | L288 | 未吸 | 可（纯状态迁移 ⇒ 单测） | `nt_neocode_gallery.rs` 扩会话切换时的预览关闭 | S |

### 3.10 界面语言（上游 L290–295）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 127 | `/lang` 在简体中文与英文之间切换界面（影响所有 UI 字符串）；选择跨重启保持（0.3.7+） | L292 | 未吸（`/lang` 不在 `UI_COMMANDS`；全仓 `DSH_TUI_LANG` 命中数 = 0） | 可（纯查表 + 配置读写 ⇒ 单测） | 新建 `nt_neocode_i18n.rs`（输入簇）+ `UI_COMMANDS` 加 `/lang` | M |
| 128 | `/settings` → `dsh-tui` → `Language` 选择也能切：即时生效并把 `dsh-tui.lang` 存进活动 profile 配置 | L294 | 未吸 | 可（纯配置读写 ⇒ 单测） | `nt_neocode_config.rs` 扩 `lang` 字段 + `nt_neocode_i18n.rs` 接线 | S |
| 129 | `DSH_TUI_LANG` 环境变量**总是优先** | L295 | 未吸 | 可（纯优先级判定 ⇒ 单测） | `nt_neocode_i18n.rs` 新增 `resolve_lang(env, file)` | S |

### 3.11 消息投递语义（上游 L297–329）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 130 | Enter：已知 `/` 命令（带不带参数都行）⇒ 执行它，由它自己的门决定；其它 ⇒ steer，在运行 turn 的下一个 step 边界投递 | L303 | 已吸 `nt_neocode_gate.rs:147` ⇒ `decide` | 可（纯分类器 ⇒ 单测） | — | — |
| 131 | Tab：后续消息，等当前 turn 结束 | L304 | 已吸 `nt_neocode_gate.rs:179` ⇒ `QueueFollowUp` | 可（纯分类器 ⇒ 单测） | — | — |
| 132 | Ctrl+Enter：打断，立即投递 | L305 | 已吸 `nt_neocode_gate.rs:180` ⇒ `InterruptAndDeliver` | 可（纯分类器 ⇒ 单测） | — | — |
| 133 | **turn 运行时命令永远是命令**；只有两类输入能 steer：非命令的纯文本，和直接的 skill 手势（`/skill-name …`） | L307 | 已吸 `nt_neocode_gate.rs:75` ⇒ `is_skill_gesture(input, cmd_table)` + `:147` ⇒ `decide`（靠命令表区分，2026-10-12 修正过一次） | 可（纯分类器 ⇒ 单测） | — | — |
| 134 | 补全面板按对当前会话的影响分组：无害命令留在顶部、正常样式；有门/打断/替换/steer 的命令**沉到**底部，用主题的灰（`subtle`，无标题行）——且在那里仍可选 | L307 | 未吸 | 可（纯分组排序 ⇒ 单测） | `nt_neocode_gate.rs` 新增 `group_for_overlay()` | S |
| 135 | 未投递的消息显示在编辑器**上方** | L309 | 部分：`nt_neocode_held.rs` + TUI `held_view` | 可（纯状态 ⇒ 单测） | — | — |
| 136 | Alt/Option+Up 取回最新一条 | L310 | 未吸（与 #6 同一条） | 可（同 #6） | 同 #6 | S |
| 137 | 模型工作时按 Esc：打断 turn，并把排队消息**保持在输入上方**而不是重发；提示行写 `Press ↑ to edit queued messages, ⏎ to send now`；DSH 与 Claude 行为相同 | L311-313 | 部分：`nt_neocode_esc.rs:163` ⇒ `InterruptAndHold`；提示行文案未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_held.rs` 或 TUI 状态行加提示文案常量 | S |
| 138 | 有保持消息且空闲时，空输入按 ↑ 打开排队消息选择器：↑↓ 移动、⏎ 把选中消息取回输入框编辑、Esc 离开选择器；也可点击保持消息（取回编辑；输入框里有草稿时两者互换，Ctrl+Z 再换回来）；点提示行则全部发送 | L314-318 | 部分：`nt_neocode_held.rs` 队列语义已吸；选择器 UI 与互换规则未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_held.rs` 新增 `HeldSelector` | M |
| 139 | 空输入按 ⏎：按序发送**全部**保持消息，**恰好一次**；输入框有草稿时 ⏎ 只发草稿，保持消息留下，**永不被打包**在一起 | L319-321 | 已吸 `nt_neocode_held.rs:64/72` ⇒ `take_all`/`send_draft` | 可（纯队列 ⇒ 单测） | — | — |
| 140 | Ctrl+Enter（带草稿）：打断 turn，并把保持消息**连同草稿一起**立即发出 | L322-323 | 已吸 `nt_neocode_held.rs:77` ⇒ `take_all_with_draft` | 可（纯队列 ⇒ 单测） | — | — |
| 141 | turn 正常结束时排队消息仍流入下一个 turn；Ctrl+C 保留队列 | L324-325 | 已吸 `nt_neocode_held.rs`（`take_*` 之外不碰队列） | 可（纯队列 ⇒ 单测） | — | — |
| 142 | 只有后端**确认撤回**的消息才被保持；用不能撤回的旧 Claude CLI、或撤回请求失败时，后端仍会在下一 turn 跑它们 ⇒ dsh-TUI 停止保持、明说此事、且**绝不发送两次** | L326-329 | 部分：`nt_neocode_held.rs:14` 明确「调用方前置条件」，本仓无后端撤回通道 | 可（撤回确认位纯数据 ⇒ 单测） | `nt_neocode_held.rs` 扩 `hold()` 接受「已确认撤回」标志 | S |

### 3.12 会话工作流（上游 L331–430）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 143 | 四个命令与提示行头的 `⌸` 入口开**同一屏**：左边工作区轨，右边当前工作区的会话（每行带实时状态）；焦点从当前工作区最近用过的会话开始，无历史则从新会话卡开始 | L335-339 | 部分：`nt_neocode_sessions.rs` 目录模型已吸（行/过滤/排序/可进性）；同屏实现未吸 | 可（纯目录模型 ⇒ 单测；同屏装配属宿主） | `nt_neocode_sessions.rs` 扩「列焦点 + 默认焦点行」判定 | M |
| 144 | 切走只是**PARK** 会话，不结束它；在飞的 turn 继续跑，回来时还在 | L347 | 未吸 | 可（纯 park 状态 ⇒ 单测） | `nt_neocode_sessions.rs` 新增 park 状态 | M |
| 145 | 离开会话因此不需要确认，也没有「停止」的含义 | L348 | 未吸 | 可（纯状态 ⇒ 单测） | 同 #144 | S |
| 146 | 打开该屏**不丢未发送草稿**：编辑器随屏卸载，Chat 保留草稿（文本、光标位置、已暂存图像引用、折叠块/全屏草稿编辑器/vim 模式等编辑状态），直到 Esc 把它带回来 | L350-353 | 未吸 | 可（纯草稿归属模型 ⇒ 单测） | `nt_neocode_sessions.rs` 新增草稿归属结构 | M |
| 147 | 草稿属于**它的会话**，绝不跟着你进另一个会话；`/rewind` 交还的消息属于 rewind 创建的会话，所以它留在输入里 | L355-356 | 未吸 | 可（同 #146） | 同 #146 | S |
| 148 | 会话屏键位：←→ 选列（rail / sessions，保留同一工作区里选中的会话；屏幕上恰好一个 `❯`）；↑↓/PgUp/PgDn/滚轮移动（行 0 是新会话卡）；输入即实时过滤当前工作区会话（标题/目录/分支/模型）；Enter 进入光标行（行 0 = 在此工作区开会话）/ 轨上则开工作区动作菜单；Ctrl+Enter 在光标所在工作区开会话；Ctrl+N 在光标所在工作区开会话；Ctrl+X 停**后台**会话（附着的那个不能停）；Ctrl+L 重读工作区注册表与会话列表；Tab/Shift+Tab 换源页签；Esc 逐级（消通知 → 清过滤 → 离开屏） | L358-369 | 未吸 | 可（键 → 动作映射 ⇒ 单测；列表渲染属宿主） | `nt_neocode_sessions.rs` 新增会话屏键位映射 | M |
| 149 | 每个工作区从它最近的可见会话开始，无匹配则新会话卡；换列或鼠标移入列表都保留当前选择；换工作区选该工作区最新会话，回来仍选最新，**不按工作区记历史选择**；在选定某行之前，部分结果、完整读取与后续刷新都跟随最新可见会话；选定会话或新会话卡后，刷新保持该选择 | L371 | 部分：`nt_neocode_sessions.rs:78` ⇒ `sort_newest_first`；选择保持律未吸 | 可（纯选择状态机 ⇒ 单测） | `nt_neocode_sessions.rs` 新增选择保持状态 | M |
| 150 | 原生光标跟随最后用过的区域（工作区导航停在工作区行，会话导航停在会话行或新会话卡，打字或点过滤器时停在文本光标）；行光标静止 0.5 秒后隐藏，搜索光标常显；动画与拖尾由终端设置决定；窄布局在轨隐藏时仍把光标留在可见目标上 | L373 | 部分：`nt_neocode_cursor.rs:22/34` ⇒ `HIDE_AFTER_IDLE_MS = 500` + `clamp_cursor_row` 已吸 | 可（纯策略 ⇒ 单测） | — | — |
| 151 | 标题行右侧是**源条** `DSH │ Claude Code  Codex …`：只为本机上确有会话的其他编码 agent 出现，顺序固定；没有则无条；开屏只检查每个源有无会话，源的列表在页签打开时才读 | L375-378 | 未吸 | 可（纯存在性 + 页签序 ⇒ 单测） | `nt_neocode_sessions.rs` 新增源条模型 | M |
| 152 | 窄终端先舍副标题，再把尾部页签折成 `+N`（点它看其余）；**活动页签永不折叠** | L379 | 未吸 | 可（纯布局 ⇒ 单测） | `nt_neocode_sessions.rs` 或 `nt_neocode_truncate.rs` | S |
| 153 | 源页签同样是两列结构：轨按工作目录分组会话（已注册目录保留工作区名，无记录目录的会话共享一个「Unknown directory」组），列表显示该目录的会话，按标题与目录实时过滤 | L380 | 部分：`nt_neocode_sessions.rs:52` ⇒ `UNKNOWN_DIR` 已吸 | 可（纯分组 ⇒ 单测） | `nt_neocode_sessions.rs` 扩分组 | S |
| 154 | 源页签**没有**新会话卡；Enter 或点击**导入并打开**——只把那一段会话写进 DSH 会话库并进入；导入前已打开过的直接打开，不产生第二份副本 | L381 | 部分：`nt_neocode_migrate.rs` ⇒ `decide`/`plan_batch` 已吸 | 可（纯幂等 ⇒ 单测） | — | — |
| 155 | 若会话的工作目录已不存在，则不导入，并在通知行说明 | L382 | 未吸 | 可（纯判定 ⇒ 单测） | `nt_neocode_migrate.rs` 扩「目录不存在则不导入」判定 | S |
| 156 | 源页签上 `Ctrl+N`、`Ctrl+X` 与 pin **无效**；`Ctrl+L` 改为重扫该源 | L383 | 未吸 | 可（纯键 → 动作映射 ⇒ 单测） | `nt_neocode_sessions.rs` 扩源页签键位 | S |
| 157 | 导入用与 `/migrate` **相同**的解析与确定性 id ⇒ 两个入口落到同一 DSH 会话 | L384 | 已吸 `nt_neocode_migrate.rs` ⇒ `target_conversation_id`（UUIDv5 + `\u{1f}` 分隔） | 可（纯幂等 ⇒ 单测） | — | — |
| 158 | 工作区轨有四个动作：edit（选中该工作区，右列列它的会话）、new session、rename、remove from list（**只删注册**，目录与每个会话日志都留存） | L386-391 | 未吸 | 可（纯菜单模型 ⇒ 单测） | `nt_neocode_sessions.rs` 新增轨菜单模型 | S |
| 159 | 工作区的加入方式是**在那个目录里启动 dsh-tui**（启动即附着）；该屏没有「添加工作区」选择器 | L393 | 未吸 | 不可（目录附着语义 + 宿主启动流程） | 不接（属宿主启动面） | — |
| 160 | 会话行的实时状态来自通道自身的 agent-view 投影——与状态栏「needs input」提示同源：working / needs input / idle / completed / failed / stopped；本终端附着的会话标 `current` | L395-397 | 部分：`nt_neocode_sessions.rs` ⇒ `LiveState` 已建模 | 可（纯投影 ⇒ 单测） | — | — |
| 161 | 点击行即进入该会话（同 Enter） | L399 | 未吸 | 不可（真点击） | 不接（真机格；键盘腿见 #148） | — |
| 162 | 点行内的 `★`/`☆` **只**切换 pin（持久化在 `~/.dsh-tui/session-pins.json`），绝不进入会话 | L400 | 部分：`nt_neocode_sessions.rs:46` ⇒ `pinned` 字段 + `:60` 钉住行不受过滤影响；持久化未吸 | 可（持久化格式纯函数 ⇒ 单测） | `nt_neocode_sessions.rs` 新增 pin 存取（JSON） | S |
| 163 | 被**另一个** TUI 终端持有的会话仍会列出，但该行变红、结尾带 `held by pid <pid>`、**不可点击**（两个进程驱动一条追加日志会交错事件、损坏实录） | L402-404 | 部分：`nt_neocode_sessions.rs:55` ⇒ `enterable` 已建模 | 可（纯判定 ⇒ 单测） | — | — |
| 164 | 占用状态在该屏**自己的 2 秒 tick** 上重读 ⇒ 那进程退出后该行自行恢复可进入；本进程 park 的会话不算「被占」 | L406-407 | 未吸 | 可（纯节流判定 ⇒ 单测） | `nt_neocode_sessions.rs` 新增 tick 节流判定 | S |
| 165 | 工作区服务缺席（裸组合）或会话目录**未注册**时，轨里带一个「Unregistered」组：该组照常列出与恢复这些会话——「没有注册」不等于「没有历史」；该组只活在此屏，**从不写回注册表** | L411-415 | 部分：`nt_neocode_sessions.rs:52` ⇒ `UNKNOWN_DIR` | 可（纯分组 ⇒ 单测） | — | — |
| 166 | 明示移除的旧行为（刻意删除，且不再有回归覆盖）：会话级右键菜单（重命名/删除单个会话）、`Ctrl+P` pin 快捷键、`Ctrl+S` 显露委派运行、`Ctrl+A` 本项目/全部项目、`Ctrl+B` 分支过滤、`Tab` 预览、`Ctrl+R` 重命名、`Ctrl+D` 删除、`Ctrl+X` 清空空会话 | L417-424 | 不适用（本仓无这些旧行为） | 不适用 | 不接 | — |
| 167 | 未带回新屏的行为：派发后台会话并回复、`Space` peek 面板、`Shift+Enter` 派发并附着；`/bg` 之后在工作区列表按 Enter 进入后台会话 | L426-428 | 不适用 | 不适用 | 不接 | — |
| 168 | Windows 上 `dsh-tui.cmd --resume` 用 `~/.dsh-tui/resume.txt` 里最后写的会话 ID | L430 | 不适用（平台专有） | 不适用 | 不接 | — |

### 3.13 后台会话（上游 L432–440）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 169 | DSH 上 `/bg`（别名 `/background`）把当前会话移到后台继续运行、把终端切到新会话、并打开会话管理屏；空提示行按 ← 同理；在 Claude/Codex 上两个入口只开会话管理器，**不**后台化附着的会话 | L434-437 | 未吸（`/bg` 不在 `UI_COMMANDS`） | 可（纯行为差异表 ⇒ 单测） | `nt_neocode_sessions.rs` 新增 `bg_action(backend_kind)` | S |
| 170 | 后台会话在等你时，提示行显示 `← N agents` | L439 | 未吸 | 可（纯计数文案 ⇒ 单测） | `nt_neocode_sessions.rs` 新增后台计数投影 | S |
| 171 | 等待批准的后台会话显示为 **needs input**，且批准面板标注它来自哪个会话 | L440 | 未吸 | 可（纯投影 ⇒ 单测） | `nt_neocode_sessions.rs` 新增来源标注 | S |

### 3.14 Rewind（上游 L442–462）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 172 | 空编辑器双击 Esc 打开用户消息列表；确认选中后 TUI：找到含该消息的 turn 的起点 → 经 DSH session fork 建分支会话 → 回放边界之前的历史 → 把原消息恢复到编辑器供修改重发 | L444-449 | 部分：`nt_neocode_gate.rs:215` ⇒ `rewind_boundary`；`nt_tui_app.rs:1880-1888` ⇒ 双击 Esc + `try_rewind` | 可（边界纯函数 ⇒ 单测；fork/回放属执行面） | — | — |
| 173 | 边界取在**含该消息的 turn 之前**；**不能越过首条消息** | L451 | 已吸 `nt_neocode_gate.rs:215` ⇒ `rewind_boundary`（首 turn ⇒ `None`） | 可（纯函数 ⇒ 单测） | — | — |
| 174 | 模型正在工作时，TUI 先取消该 turn 并等它落定（至多 30 秒） | L452 | 未吸 | 可（超时阈值 + 状态机纯函数 ⇒ 单测） | `nt_neocode_gate.rs` 新增 `rewind_settle_deadline_ms` 常量与等待态判定 | S |
| 175 | 回退出来的分支**不是**子 agent（它记录 `parentSession` 但没有 `origin`），并继续使用当前模型路由与该会话自己的预设 | L453 | 未吸 | 可（纯数据形状 ⇒ 单测） | `nt_neocode_migrate.rs` 或 `nt_neocode_sessions.rs` 新增分支会话元数据 | S |
| 176 | 插件可经 `tui/rewind-prompt` 决策事件介入：**否决**回退（带理由），或提供额外的回退模式（例如「回退对话**并**恢复自那以后改动的文件」） | L455-458 | 未吸 | 可（决策事件裁决纯函数 ⇒ 单测） | `nt_neocode_gate.rs` 新增 `RewindDecision` 与模式注册表 | M |
| 177 | 第一个选项永远是「仅对话」；选了插件模式时，插件在回退完成后收到 `tui/rewind-done`（带所选模式 id 与两个会话 id），可回一条摘要 toast | L460-462 | 未吸 | 可（纯事件载荷 ⇒ 单测） | `nt_neocode_gate.rs` 新增 `rewind_done_payload` | S |

### 3.15 旁问 `/btw`（上游 L464–487）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 178 | `/btw <question>` 问一个不打扰主任务的旁问：复用当前会话上下文（系统提示 + 既有历史）做**一次无工具、单轮**模型调用，答案显示在可滚动面板（侧栏面板或会话内浮层） | L466-469 | 部分：`nt_tui_app.rs:2201` ⇒ `NtSlash::Btw`，但只把问题写进实录、**不调模型** | 可（旁问请求形状纯函数 ⇒ 单测；模型调用属执行面） | 新建 `nt_neocode_btw.rs`（会话簇） | M |
| 179 | **永不进入会话历史**：这次交换不写会话日志，也不到主上下文或 token 计数里；关掉面板即丢弃 | L473-474 | 部分：`nt_tui_app.rs:4965` ⇒ `test_app_slash_btw_records_without_history`（不写历史已证） | 可（纯隔离判定 ⇒ 单测） | — | — |
| 180 | **永不打断运行中的 turn**：可在模型流式输出期间触发，主任务继续 | L475 | 未吸（因为还没有真调用） | 可（纯隔离判定 ⇒ 单测） | `nt_neocode_btw.rs` | S |
| 181 | 面板内：↑↓ 滚动，`Space`/`Enter`/`Esc` 关闭，`c` 复制答案；答案还在等待时 `Esc` 取消 | L476 | 未吸 | 可（纯面板键位映射 ⇒ 单测） | `nt_neocode_btw.rs` | S |
| 182 | 侧栏面板有两层：默认**阅读层**（←→ 切面板、↑↓ 在 turn 之间移动**选择**、PgUp/PgDn 翻页、`n` 开新话题、`s` 把**选中** turn 的答案送到主编辑器（再按 `s` 收回）、`c` 复制选中 turn 的答案）；`Enter`/`Tab`（或点输入框）进入**编辑层**（`Esc` 逐层退出：先退编辑层、草稿保留），编辑层里 ←→ 先移光标，一旦光标已在首/尾，同键落到切面板，↑ 直接回到标题 | L477 | 未吸 | 可（双层状态机 ⇒ 单测） | `nt_neocode_btw.rs` 新增 `BtwPanel` 双层状态机 | L |
| 183 | 侧栏底部提示行**跟随层**：光标在**列表**时写 `↑/↓ select · s to chat · c copy`（已附上的 turn 写 `s unsend`）；光标在**输入**时去掉 s/c 改写 `↑ select`（那里 `s` 只是个字母）；空线程不提示；输入框只留 `Enter to ask` 占位 | L478 | 未吸 | 可（纯文案查表 ⇒ 单测） | `nt_neocode_btw.rs` | S |
| 184 | 选择只以两种方式自我呈现：标题的**文本**反转（不是整行），且终端光标停在该行；光标在主输入或侧栏编辑器时两者都隐藏（意思是「列表占着键盘」）；**点击标题行**也会移动选择 | L479 | 未吸 | 可（纯状态 ⇒ 单测；真光标属真机） | `nt_neocode_btw.rs` | M |
| 185 | 只在必要时滚动：目标标题已在视口内就完全不滚；在视口外就**刚好**滚到露出那一行（向上走贴顶边、向下走贴底边） | L480 | 未吸 | 可（纯滚动目标算式 ⇒ 单测） | `nt_neocode_btw.rs` | S |
| 186 | 发送后焦点**回到主编辑器**：chip 就在那儿，可以继续打字，`Esc` 立即把它移除（在面板内 `Esc` 是离开面板而不是丢 chip） | L481 | 未吸 | 可（纯焦点迁移 ⇒ 单测） | `nt_neocode_btw.rs` | S |
| 187 | 点击**消息区**（问题或答案文本）只把列焦点交给面板，和点面板里别处一样——**绝不注入任何内容**；只有 `s` 是入口 | L482 | 未吸 | 不可（真点击） | 不接（真机格；`s` 键盘腿见 #182） | — |
| 188 | `⤢` 全屏场景与侧栏共享键与选择状态（两者读同一 thread store）；唯一差别是发送后它让开并回到主编辑器 | L483 | 未吸 | 可（纯共享状态 ⇒ 单测） | `nt_neocode_btw.rs` | M |
| 189 | 再次触发 `/btw` 会中止上一个旁问 | L484 | 未吸 | 可（纯状态 ⇒ 单测） | `nt_neocode_btw.rs` | S |
| 190 | 答案显示在哪个面，取决于分栏能否真渲染：fullscreen 且内容宽 ≥93 列、`sidePanel.splitEnabled` 开、没有全屏草稿编辑器打开、btw 面板启用 ⇒ 走侧栏面板；否则落到会话内浮层；一次交流**绝不**在两处同时显示；分栏回来时浮层只在侧栏**正显示 btw 面板**时让位，分栏停在别的面板上时浮层留在原地；别的浮层或全屏视图占着屏时，旁问仍会发出，但唯一反馈是一条通知（全屏草稿编辑器会盖住那条通知） | L485 | 部分：`nt_neocode_sidepanel.rs:21` ⇒ `SPLIT_MIN_COLS = 93` 已吸；分流判据未吸 | 可（纯分流判定 ⇒ 单测） | `nt_neocode_btw.rs` 新增 `surface_choice()` | M |
| 191 | 打开的旁问浮层让位给主任务问卷或全屏草稿编辑器；回答问卷或折叠编辑器后按当前布局恢复旁问，保留运行中的旁问与编辑器草稿；问卷可见时 `Enter` 作答 | L486 | 未吸 | 可（纯优先级 ⇒ 单测） | `nt_neocode_btw.rs` | S |

### 3.16 轨迹场景（上游 L488–503）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 192 | 全屏场景覆盖整条会话时间线，不污染回滚缓冲 | L490 | 已吸 `nt_neocode_trajectory.rs:102` ⇒ `project` | 可（纯投影 ⇒ 单测） | — | — |
| 193 | ←/→（或 `h`）切换时间线 / 热点视图 | L494 | 已吸 `nt_neocode_trajectory.rs`（两视图投影） | 可（纯状态机 ⇒ 单测） | — | — |
| 194 | ↑↓ / PgUp PgDn 移动与翻页 | L495 | 部分：`nt_neocode_trajectory.rs:172` ⇒ `block_row_count`；翻页未吸 | 可（纯算式 ⇒ 单测） | `nt_neocode_trajectory.rs` 扩翻页目标 | S |
| 195 | `[` / `]` 跳到上一个 / 下一个失败点 | L496 | 已吸 `nt_neocode_trajectory.rs:150/155` ⇒ `prev_failed`/`next_failed` | 可（纯函数 ⇒ 单测） | — | — |
| 196 | `{` / `}` 跳到上一个 / 下一个 turn | L497 | 未吸 | 可（纯跳转算式 ⇒ 单测） | `nt_neocode_trajectory.rs` 新增 `prev_turn`/`next_turn` | S |
| 197 | `/` 查询行：前缀 `tool:` `kind:` `turn:` `err:` `run:` `>10s` `tok>1k`，多个条件 AND 起来；命中就地高亮 | L498 | 已吸 `nt_neocode_trace_query.rs:50/110/120` ⇒ `Predicate`/`Query::parse`/`matches` | 可（纯解析 ⇒ 单测） | — | — |
| 198 | `m` 循环投影模式（等分 / 墙钟 / 折叠空闲） | L499 | 已吸 `nt_neocode_trajectory.rs:77` ⇒ `ProjectionMode` | 可（纯枚举 ⇒ 单测） | — | — |
| 199 | `g` / `G` 跳到顶部 / 底部 | L500 | 未吸 | 可（纯跳转算式 ⇒ 单测） | `nt_neocode_trajectory.rs` 新增 `top`/`bottom` | S |
| 200 | `Enter` 展开详情；`j`/`k` 在详情内翻页 | L501 | 未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_trajectory.rs` 新增详情展开态 | M |
| 201 | `t`（热点视图）循环排序（时间 / 次数 / 令牌） | L502 | 已吸 `nt_neocode_trace_query.rs:240/290` ⇒ `HotspotSort`/`sort_hotspots` | 可（纯排序 ⇒ 单测） | — | — |
| 202 | `q` / `Esc` 退出；Esc 分层：折详情 → 清查询 → 关闭 | L503 | 未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_trajectory.rs` 新增退出分层 | S |

### 3.17 设置编辑器（上游 L505–511）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 203 | `/settings` 打开按命名空间读/改的插件设置编辑器 | L507 | 未吸 | 可（纯命名空间模型 ⇒ 单测） | `nt_neocode_config.rs` 扩命名空间视图模型 | M |
| 204 | 编辑**自动保存**：↑↓ 移动、Enter 展开/切换/编辑，布尔与选择项就地写，文本草稿按 Enter 确认，`Esc` 只是退出 | L509 | 未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_config.rs` 扩编辑器状态机 | M |
| 205 | dsh-tui 命名空间下的字段写到活动 profile 配置（旧宿主为 settings.yaml 用户层），并**立即生效**（`lang`、`statusBar.*` 等） | L510 | 部分：`nt_neocode_config.rs:340/536` 已有 load/save + `:781/810` ⇒ `apply_keymap`/`apply_preset` 即时生效；命名空间分段未吸 | 可（纯配置读写 ⇒ 单测） | `nt_neocode_config.rs` 扩分段 | M |
| 206 | 没有声明 TUI 段的命名空间**只读**列出，需要手改 profile 配置 | L511 | 未吸 | 可（纯只读视图 ⇒ 单测） | 同 #203 | S |

### 3.18 模型与预设（上游 L513–527）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 207 | `/model` 一页同时显示模型列表与高亮模型的推理努力度 | L515 | 已吸 `nt_neocode_picker.rs:44` ⇒ `ModelPicker` | 可（纯状态机 ⇒ 单测） | — | — |
| 208 | DSH 还有 provider 页签，**Recently used** 置前；打开即把当前模型记为最近使用并移到前面去重，若它仍在目录中则初始聚焦它 | L515 | 已吸 `nt_neocode_picker.rs:125` ⇒ `record_use`（去重置前） | 可（纯函数 ⇒ 单测） | — | — |
| 209 | Codex 与 Claude 直接显示完整模型目录，没有 provider/recents 页签；目录加载后当前模型初始聚焦 | L516 | 未吸 | 可（纯目录视图 ⇒ 单测） | `nt_neocode_picker.rs` 扩后端分支 | S |
| 210 | DSH 中 `Tab` 选下一个 provider、`Shift+Tab` 上一个，首尾回绕；所有后端用 ↑↓ 选模型、←→ 调努力度 | L517 | 已吸 `nt_neocode_picker.rs:77/84/92/99` | 可（纯状态机 ⇒ 单测） | — | — |
| 211 | 原生终端光标跟随**最近用过的区域**（Tab/Shift+Tab 到 provider 页签、↑↓ 到聚焦模型的 `❯`、←→ 到努力度档位）；移动时显示终端原有光标形状、闪烁与动画/拖尾；静止 **0.5 秒**后光标隐藏，下次移动重新出现并重启计时；普通重绘**不**延长该窗口；文本输入光标常显；无障碍模式保留可见焦点锚；被裁剪的页签或不可用的努力度档回落到模型行；反向页签与 `❯` 指针常显（含静态渲染） | L518 | 部分：`nt_neocode_cursor.rs:22/27/34` ⇒ 0.5s 熄灭 + 视口钳制已吸；区域跟随与回落未吸 | 可（纯策略 ⇒ 单测） | `nt_neocode_cursor.rs` 扩「区域 → 光标锚点」映射 | M |
| 212 | 确认只提交**显式**的努力度草稿；只改模型时把已存努力度的校验留给后端；候选默认值**不**变成新偏好；选择器开着时 `Ctrl+B` 与 `Alt+Z` 仍控制侧栏，选择器导航归模型选择器 | L519 | 未吸 | 可（纯提交语义 ⇒ 单测） | `nt_neocode_picker.rs` 扩 `confirm()` 的「只提交显式草稿」律 | S |
| 213 | `Enter` 应用模型与努力度；`Esc` 弃草稿；快捷键在标题下，独立的努力度标题与档位条在模型下，`←/→` 提示紧挨努力度标题；可选档位用正文色、当前档高亮；DSH/Claude/Codex 都用终端背景盖住下方文字 | L520 | 部分：`nt_neocode_picker.rs:115` ⇒ `confirm()`；排版未吸 | 可（纯状态 ⇒ 单测；排版属渲染） | `nt_neocode_picker.rs` 扩草稿态 | S |
| 214 | 点页签、模型、努力度档位，再点标题下的 select 或 cancel；滚轮在模型列表里移动；输入框上方空间紧张时省略导航提示、模型描述与相邻模型，努力度折成一行，Select/Cancel 留在底部；只有两行时努力度也隐藏，保留聚焦模型与动作 | L521 | 未吸 | 不可（真鼠标 + 真机布局） | 不接（真机格） | — |
| 215 | `/model` 在**同一** DSH 会话内选下一次请求的路由，保留其 ID、历史与标题；运行中的 turn 拒绝切换；下一次请求记录实际路由与一条模型变更通知；park 的 agent 重新附着时保留其选择；进程退出后没有后续请求的选择**只**存为全局默认；磁盘 resume 解析最后记录的请求路由 | L523 | 部分：`nt_neocode_picker.rs:125` 有 `record_use`（内存）；拒绝运行中切换与路由持久化未吸 | 可（纯判定 + 持久化格式 ⇒ 单测） | `nt_neocode_picker.rs` 扩路由记录与 `model-recents.json` 读写 | M |
| 216 | `/preset` 只在**空白**会话里就地切换；在已开始会话里，该选择成为下一个 `/new` 或下次启动的默认 | L525 | 未吸 | 可（纯判定 ⇒ 单测） | `nt_neocode_picker.rs` 或 `nt_neocode_permission.rs` 扩 preset 语义 | S |

### 3.19 通道档案（上游 L529–600）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 217 | 通道档案记录每个通道的模型映射与连接（Claude 专有，`~/.dsh-tui/backends/claude/channels.json`） | L531-533 | 不适用（本仓无 Claude CLI 通道档案面） | 不适用 | 不接 | — |
| 218 | `models` 是精确映射：先精确匹配，再去 `[1m]` 后缀并忽略大小写；`tiers` 匹配档位关键词（haiku/opus/sonnet/fable），保留的 `default` 匹配其余模型；两字段都可选 | L551-554 | 不适用 | 不适用 | 不接 | — |
| 219 | `id` 由 `name` 派生（小写、非字母数字折成 `-`）；再次导入更新同 id 通道 | L555-556 | 不适用 | 不适用 | 不接 | — |
| 220 | 显示名的取值顺序：活动通道的 `models` > 其 `tiers` > 旧 `model-names.json` > Claude 设置 `env` 里的档位变量 > 原始 id；没有活动通道时等同于该文件不存在 | L558-560 | 不适用 | 不适用 | 不接 | — |
| 221 | 连接（`baseUrl`/`tokenRef`/通道私有 `env`）进子进程环境**和** SDK `settings` 选项；为别的端点签发的 `ANTHROPIC_API_KEY`/`ANTHROPIC_AUTH_TOKEN` **绝不**带到新主机 | L561-571 | 不适用 | 不适用 | 不接 | — |
| 222 | `/channel` 选择器顺序：通道列表（活动打勾、子行显示映射数）→ 从 settings.json 导入 → 添加通道 → 管理通道 → 查看映射 | L573-593 | 不适用 | 不适用 | 不接 | — |
| 223 | 损坏文件读作空；写失败只进调试日志；写走同目录临时文件 + 原子改名；dsh-tui **永不**改 `~/.claude/settings.json`；冲突时会话启动给一条通知 | L595-600 | 不适用 | 不适用 | 不接 | — |

### 3.20 工作区（上游 L602–619）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 224 | `/workspace resume` 开工作区选择器；`/workspace rename <name>` 重命名当前工作区；`/workspace open <target>` 打开工作区并开始一个全新会话 | L604-606 | 未吸（`/workspace` 不在 `UI_COMMANDS`） | 可（纯子命令解析 ⇒ 单测） | `nt_neocode_complete.rs` 扩「斜杠子命令域」；`UI_COMMANDS` 加 `/workspace` | M |
| 225 | `/resume` 与 `/rename` 继续在当前工作区内切会话与重命名当前会话 | L607 | 未吸（仓内 `/resume` 语义是**检查点恢复**，见 `nt_tui_app.rs:2223`，与上游不同） | 可（纯语义区分 ⇒ 单测） | 需先裁决仓内 `/resume` 语义冲突 | S |
| 226 | 本地目标可以是绝对路径、相对当前本地工作区的路径，或标准 `file://` URL；其它 URI 方案与 `/workspace` 子命令由可选插件注册，TUI 内置**不认**任何外部协议 | L608-610 | 未吸 | 可（纯目标解析 ⇒ 单测） | 新建 `nt_neocode_workspace.rs`（会话簇） | M |
| 227 | 插件拥有当前工作区时，它也用自己的路径空间解析相对路径 | L610 | 未吸 | 可（纯解析 ⇒ 单测） | 同 #226 | S |
| 228 | `/workspace ` 之后的补全菜单包含内置与插件贡献的子命令；输入前缀按 Tab 补全（例 `/workspace rem`）；插件别名也参与匹配 | L612-616 | 部分：`nt_neocode_complete.rs` 是通用 fuzzy 补全，无「子命令域」概念 | 可（纯补全域 ⇒ 单测） | `nt_neocode_complete.rs` 扩 `QueryKind::SubCommand` | M |
| 229 | 启动器接受同样的目标（`dsh-tui .`、`dsh-tui ../project`、`dsh-tui file:///path/to/project`） | L617 | 未吸 | 可（纯解析 ⇒ 单测） | 同 #226 | S |
| 230 | 没有安装任何工作区插件时，本地路径、`!command` 与所有正常 TUI 会话流仍然可用 | L619 | 不适用 | 不适用 | 不接 | — |

### 3.21 全屏与鼠标（上游 L621–707）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 231 | `fullscreen: false` 恢复行内模式（终端模拟器拥有原生回滚与选择）；`fullscreen: true` 使用备用屏并开启应用内鼠标处理 | L623-626 | 未吸（仓内无 fullscreen/行内模式开关） | 不可（真机渲染模式） | 不接（真机格） | — |
| 232 | 滚轮**按位置路由**：在指针下的补全/命令菜单里移动选中行；滚最上层的滚动容器（实录/帮助/子 agent 面板）；其它处滚消息列表（每格 ±3 行）；**绝不**滚开浮层后面的实录；轨迹场景里移动光标（时间线 ±3 行、热点 ±1 行，展开时滚详情）；`/settings` 里走焦点行 | L628-633 | 未吸 | 不可（真鼠标 + 真机几何） | 不接（真机格） | — |
| 233 | 拖拽：选中文字并在释放时复制，保留选中；弹出「Copied N characters」通知；新选区替换旧选区；`scrollGutter: scrollbar` 时右缘滚动条是拖拽目标（未修饰左拖拽按轨道位置擦洗实录，与轨道点击同一映射；`Shift`/`Alt`/`Ctrl` + 拖拽仍选文字——拖拽协议只为未修饰左键按下打开） | L634-639 | 未吸 | 不可（真鼠标 + 剪贴板） | 不接（真机格） | — |
| 234 | 双击/三击：选词/选行（例外：`scrollGutter: scrollbar` 轨道是拖拽目标，多击那里不再选行） | L640-641 | 未吸 | 不可（真鼠标） | 不接（真机格） | — |
| 235 | `Esc` 取消活动拖拽（或已有选区），**不复制** | L642 | 部分：`nt_neocode_esc.rs:152` ⇒ `ClearMouseSelection`（纯规则已吸） | 可（纯状态机 ⇒ 单测） | — | — |
| 236 | 代码块：贴正文锚定的选区把软换行行并起来（不含框内边距或多余换行），轻框与全框都适用；硬换行与硬行缩进保持既有屏拷行为；**这不是**逐字节源码导出 | L643 | 未吸 | 不可（真机屏拷） | 不接（真机格） | — |
| 237 | 单击普通文本消息行（用户/助手）**什么都不做**——实录是阅读面，选择是鼠标在那里的活 | L644-645 | 未吸 | 不可（真鼠标） | 不接（真机格） | — |
| 238 | 单击工具卡/思考/紧凑摘要 ⇒ 展开/折叠（悬停时头部变亮；尾部空白格不触发） | L646-647 | 未吸 | 不可（真鼠标） | 不接（真机格） | — |
| 239 | 单击子 agent 卡 ⇒ 打开该子 agent 的详情场景（状态字形悬停变亮） | L648-649 | 未吸 | 不可（真鼠标） | 不接（真机格） | — |
| 240 | 单击输入框 ⇒ 把文本光标放到点击处（多行、折行行与 CJK 全按宽度对齐） | L650-651 | 未吸 | 不可（真鼠标 + 真机几何） | 不接（真机格） | — |
| 241 | 点输入框里的 `[Image #N]` token 或实录缩略图 ⇒ 打开居中图片预览（无 Kitty/Sixel 图形时用图像元数据）；点预览外关闭它 | L652-654 | 部分：`nt_tui_app.rs:2251/2701` ⇒ `open_image_preview` | 可（纯状态机 ⇒ 单测；真点击属真机） | — | — |
| 242 | 提示输入内拖拽 ⇒ 建立输入内选区（渲染高亮，光标跟随拖拽端）；`Backspace`/`Delete` 删它、输入替换它、←/→ 把它塌缩到对应边、`Esc` 只清它；拖拽只映射可见行（尚无边缘自动滚动）；折叠的粘贴块保留点击那一侧的选区（绝不跨 chip 行） | L655-659 | 未吸 | 不可（真鼠标 + 真机渲染） | 不接（真机格） | — |
| 243 | 提示输入内 `Shift`+点击 ⇒ 从选区起始边（或光标）延展到点击位置 | L660-661 | 未吸 | 不可（真鼠标） | 不接（真机格） | — |
| 244 | 提示输入内双击一个词 ⇒ 选中整词（组件内检测，500 ms / 1 格；路径与标点串算一个） | L662-663 | 未吸 | 不可（真鼠标 + 计时） | 不接（真机格） | — |
| 245 | `Ctrl+C` 且提示框里有选区 ⇒ 把选区复制到剪贴板（OSC 52 + 原生回落），并保留它供继续编辑 | L664-665 | 未吸 | 不可（真剪贴板） | 不接（真机格） | — |
| 246 | 全屏编辑器（`Ctrl+Shift+E` 展开）：点/拖/双击跟随提示输入的路径（几何按行号槽宽修正）；滚轮滚编辑器视口（按位置路由；光标移动重新启用跟随）；Send/Collapse 按钮点击执行、悬停变亮；输入行的 `⛶` 负责展开 | L666-669 | 未吸 | 不可（真鼠标 + 真机渲染） | 不接（真机格） | — |
| 247 | 单击「load earlier messages」/「ctrl+e show previous N」⇒ 加载更早消息 / 全部展开 | L670-671 | 未吸 | 不可（真鼠标） | 不接（真机格；键盘腿见 #62） | — |
| 248 | 单击粘性头 /「↓ N new messages」⇒ 跳回被钉住的消息 / 滚到底部 | L672-673 | 未吸 | 不可（真鼠标） | 不接（真机格） | — |
| 249 | 单击超链接 ⇒ 在浏览器里打开 | L674 | 未吸 | 不可（真鼠标 + 系统浏览器） | 不接（真机格） | — |
| 250 | 单击选择器/菜单行 ⇒ 立即选择并应用（模型/技能/活动帧/预设/权限/计划/语言/主题/努力度/命令与文件补全/历史/会话行/思考模式/工作区目标、子菜单与流程选择）＝键盘 Enter 路径；选择器正忙或处于输入中时这些行失效 | L675-678 | 未吸 | 不可（真鼠标） | 不接（真机格） | — |
| 251 | 单击回退候选/确认行 ⇒ 列表页点击**只选择**（进入确认态仍要显式键盘 Enter）；确认页点击消息/模式行直接执行回退（确认面板本身就是确认层） | L679-682 | 未吸 | 不可（真鼠标） | 不接（真机格；键盘腿见 #148/#172） | — |
| 252 | 单击批准/问卷/计划复核/插件对话框行 ⇒ 直接提交该决定（用鼠标解阻等待中的 agent） | L683-684 | 未吸 | 不可（真鼠标） | 不接（真机格） | — |
| 253 | 单击轨迹场景 ⇒ 时间线/热点行移动光标（热点行跳回该组的时间线，同 Enter；悬停显示暗色 `▸` 指针）；页签切视图；排序/投影标签循环；查询行与页签间隙打开 `/` 搜索；波带列（含标尺）跳到最近事件 | L685-688 | 未吸 | 不可（真鼠标 + 真机渲染） | 不接（真机格） | — |
| 254 | 单击 `/settings` 字段/组行 ⇒ 聚焦该行并执行该行的 Enter 动作（布尔/选择循环，文本进入编辑，组打开）；悬停移动焦点（lazygit 风格）；编辑模式完全忽略鼠标 | L689-691 | 未吸 | 不可（真鼠标） | 不接（真机格） | — |
| 255 | 单击会话浏览器确认行 ⇒ 确认删除/清理（同 Enter）；取消仍走键盘 `Esc` | L692-693 | 未吸 | 不可（真鼠标） | 不接（真机格） | — |
| 256 | 单击帮助菜单命令行 ⇒ 把 `/name ` 填进提示并关闭帮助（Tab 补全的鼠标等价） | L694-695 | 未吸 | 不可（真鼠标） | 不接（真机格） | — |
| 257 | 点击时间线轨上的刻度 ⇒ 跳到那个 turn（轨覆盖每个 turn，含折叠的；折叠的刻度先展开该 turn 再滚到位） | L696-697 | 未吸 | 不可（真鼠标 + 真机渲染） | 不接（真机格） | — |
| 258 | 键盘选择扩展：有选区时 `Shift`+←/→/↑/↓/Home/End 扩展或收缩选区（跨行回绕） | L698-699 | 未吸 | 可（纯选区算式 ⇒ 单测） | `nt_neocode_edit.rs` 新增 `extend_selection` | S |
| 259 | 这些鼠标行为**只在** `fullscreen: true`（备用屏）下生效；行内模式不开鼠标上报，滚动条拖拽不适用，终端的原生回滚与选择掌权 | L701-703 | 未吸 | 不可（真机渲染模式） | 不接（真机格） | — |
| 260 | 复制优先 OSC 52；本地回落含 `wl-copy`、`xclip`、`xsel`；tmux 用 `load-buffer -w` | L705-706 | 未吸 | 不可（真剪贴板） | 不接（真机格） | — |
| 261 | `DSH_TUI_DISABLE_MOUSE=1` 临时关掉 fullscreen 鼠标处理 | L707 | 未吸 | 不可（依赖 fullscreen 鼠标面） | 不接（真机格） | — |

### 3.22 问卷（上游 L709–731）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 262 | 模型调用问卷工具时，其面板**临时接管键盘** | L711 | 未吸（全仓 `ask_user_question`/`questionnaire` 只在无关的技能引擎命中 1 次） | 可（模态接管纯判定 ⇒ 单测） | 新建 `nt_neocode_ask.rs`（输入簇） | M |
| 263 | ↑↓ 在选项间移动；`Space` 切换多选项；`Tab` 切到自定义文本作答；`Enter` 提交当前问题 | L715-718 | 未吸 | 可（纯面板状态机 ⇒ 单测） | `nt_neocode_ask.rs` | M |
| 264 | ←/→ 切换问题并保留当前草稿（**不提交**）；在自由文本行上箭头仍移动光标，只在光标已在首/尾时才切问题 | L719 | 未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_ask.rs` | M |
| 265 | `Esc`（从第 2 题起）回上一题并保留草稿；`Esc`（第 1 题）取消整批，模型收到 `ASK_CANCELLED` | L720-721 | 未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_ask.rs` | M |
| 266 | `Ctrl+C` 从任一题取消整批，模型收到 `ASK_CANCELLED`（宿主侧 abort 仍报 `ASK_ABORTED`） | L722 | 未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_ask.rs` | S |
| 267 | `Ctrl+K` 折叠/展开问卷面板（问仍在等待；折叠时 `Esc`/`Ctrl+C` 先展开再执行） | L723 | 未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_ask.rs` | S |
| 268 | 末行是自由输入行；在选项行上**直接输入**会连同自定义文本一起提交该选项的标签（不必先 `Tab`）；`Tab` 直接跳到输入行 | L725-728 | 未吸 | 可（纯提交语义 ⇒ 单测） | `nt_neocode_ask.rs` | S |
| 269 | 批量问题与并发的子 agent 问按 FIFO **一次显示一个** | L730 | 未吸 | 可（纯队列 ⇒ 单测） | `nt_neocode_ask.rs` | S |
| 270 | 事后在本地实录里加一段紧凑的问答摘要 | L731 | 未吸 | 可（纯文本 ⇒ 单测） | `nt_neocode_ask.rs` | S |

### 3.23 计划复核（上游 L733–752）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 271 | 模型在 plan 模式调 `exit_plan_mode` 时，完整 plan 以 markdown 渲染在复核面板（`intent: plan-review` 的专用决策布局） | L735-736 | 未吸（全仓 `exit_plan_mode`/`plan_review` 命中数 = 0） | 可（面板状态机 ⇒ 单测） | 新建 `nt_neocode_planreview.rs`（输入簇） | M |
| 272 | ↑↓ 在选项与底部反馈输入行之间移动；鼠标滚轮滚 plan 正文，Approve / Keep planning / 反馈行保持可见 | L740-741 | 未吸 | 可（纯状态机 ⇒ 单测；滚轮属真机） | `nt_neocode_planreview.rs` | M |
| 273 | `1`/`2` 直接提交对应选项（**仅当**反馈缓冲为空；否则数字被当作反馈字符） | L742 | 未吸 | 可（纯判定 ⇒ 单测） | `nt_neocode_planreview.rs` | S |
| 274 | 输入进入底部反馈输入行 | L743 | 未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_planreview.rs` | S |
| 275 | `Enter`（选项行）提交该选项；**带反馈的批准行会报错**——批准必须不带反馈，否则协议把它当作「继续规划」 | L744 | 未吸 | 可（纯校验 ⇒ 单测） | `nt_neocode_planreview.rs` | S |
| 276 | `Enter`（输入行）以反馈文本提交「继续规划」 | L745 | 未吸 | 可（纯判定 ⇒ 单测） | `nt_neocode_planreview.rs` | S |
| 277 | `Esc` 中断复核以对话（`ASK_CANCELLED`）；模型**留在** plan 模式 | L746 | 未吸 | 可（纯判定 ⇒ 单测） | `nt_neocode_planreview.rs` | S |
| 278 | 批准 plan 或运行 `/plan off` 会恢复进入 plan 之前的实际沙箱与审批策略 | L748 | 未吸 | 可（纯恢复序 ⇒ 单测） | `nt_neocode_permission.rs` 扩「plan 前原子恢复」 | M |
| 279 | `Shift+Tab` 保持所选目标模式，包括运行 turn 期间**推迟**的切换 | L749 | 未吸 | 可（纯状态机 ⇒ 单测） | `nt_neocode_permission.rs` 扩延后切换 | S |
| 280 | 恢复的会话从事件历史找回 plan 之前的权限；未知的历史权限**保持不变**，而不是回落到全访问 | L750-752 | 未吸 | 可（纯查表 ⇒ 单测） | `nt_neocode_permission.rs` 扩历史权限恢复 | M |

### 3.24 工具批准（上游 L754–771）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 281 | 权限层发出 `approval/request` 时，批准面板显示工具名、从配对工具调用抽出的**完整命令**与理由；它临时接管键盘（同时有待答问卷时，**批准优先**） | L756-758 | 部分：`nt_neocode_permission.rs` 有审批求值（`:278` ⇒ `Decision`、`:546` ⇒ `decide_ask_answer`）；面板未吸 | 可（纯面板状态机 ⇒ 单测） | 新建 `nt_neocode_approvalpanel.rs`（输入簇） | M |
| 282 | ↑↓ 移动选项；`1`/`2` 表示「只允许这一次」/「拒绝」；`Enter` 提交焦点项；`Esc`/`Ctrl+C` 拒绝（**fail closed**） | L762-765 | 未吸 | 可（纯面板状态机 ⇒ 单测） | `nt_neocode_approvalpanel.rs` | M |
| 283 | 协议只提供「允许一次 / 拒绝」——**没有「总是允许」** | L767 | 部分：`nt_neocode_permission.rs` ⇒ `Approval`/`Decision` 枚举存在；「无 always」这一约束未单列断言 | 可（枚举封闭性 ⇒ 单测） | `nt_neocode_permission.rs` 加断言（枚举变体数锁定） | S |
| 284 | Claude 后端的批准来自 CLI：CLI 建议规则时它加上「永远允许」，焦点在拒绝行时可以输入理由 | L769-771 | 不适用（本仓无 Claude CLI 批准面） | 不适用 | 不接 | — |

### 3.25 斜杠命令（上游 L773–924）

| # | 上游规则（一句话） | 上游行 | 仓内状态 | 判据 | 落点 | 量级 |
|---|---|---|---|---|---|---|
| 285 | 命令菜单把本地命令与 DSH 命令注册表**合并**；输入 `/` 可查看当前组合下完整的可用面 | L775 | 部分：`nt_neocode_gate.rs:41` ⇒ `UI_COMMANDS`（13 条）+ `nt_tui_app.rs:536` ⇒ `SLASH_COMMANDS`（同一常量，TUI 侧同步）；无「注册表合并」概念 | 可（纯合并表 ⇒ 单测） | `nt_neocode_gate.rs` 扩「注册表来源」合并 | M |
| 286 | 运行中时覆盖层按对当前会话的影响分组（见 #134） | L777 | 未吸 | 可（纯分组 ⇒ 单测） | 同 #134 | S |
| 287 | 命令描述跟随 UI 语言（`/lang`） | L778 | 未吸 | 可（纯查表 ⇒ 单测） | `nt_neocode_i18n.rs` | S |
| 288 | 内置命令与已映射的注册表命令（`/plan`、`/goal`、`/feedback`）在中文界面显示中文翻译；未映射的注册表命令回落注册表自己的文本 | L779-780 | 未吸 | 可（纯查表 ⇒ 单测） | `nt_neocode_i18n.rs` | M |
| 289 | 未知命令作为**普通消息**发给模型 | L847 | 已吸：`nt_neocode_gate.rs:61` ⇒ `is_command` + `nt_tui_app.rs:2308` ⇒ `is_skill_gesture` 分流 | 可（纯分类器 ⇒ 单测） | — | — |
| 290 | `/permission` 切换**优先**走官方 `/permission <preset>` 命令；当命令行到不了本 agent 的注册表时，回落到服务自身的官方写路径（同一个处理器、真实事件）并通过事件/回读确认；两者都不可用时**响亮失败**，而不是把输入发给模型 | L874-877 | 未吸 | 可（纯三级回退判定 ⇒ 单测） | `nt_neocode_permission.rs` 扩回退决策 | M |
| 291 | 退出 plan 模式时**先**恢复 plan 前的原子，**再**恢复你之前所在的那个持久预设（注册表仍提供它时） | L878 | 未吸 | 可（纯恢复序 ⇒ 单测） | 同 #278 | M |
| 292 | `/permission` 的选择持久化在 `~/.dsh-tui/permission.json`：每个持久预设切换都教它（选择器、打字命令、`Shift+Tab` 静态模式、或官方命令自己做的切换）；从未自定义过权限面的会话从记住的预设开始——「从未自定义」指 **USER 从未碰过**：组合自身在每个新会话创建时写入其默认预设属组合默认、不是用户选择；只有跑过 turn、或身份不是组合默认的会话保留自己的权限面；plan 模式的瞬态被排除（进入 plan 保留 plan 前记忆，退出恢复时再教一次）；`DSH_PERMISSION_MODE` 是本次启动的初始权限面且**优先于**文件；挂载名册不再提供的身份被跳过 | L879-888 | 未吸（`nt_neocode_permission.rs:20` 明写「不读环境变量、不碰文件系统、不调模型」⇒ 持久化面在别处；`DSH_PERMISSION_MODE` 全仓命中数 = 2，均在注释里） | 可（纯持久化与身份判定 ⇒ 单测） | `nt_neocode_permission.rs` 扩持久化层（或新建 `nt_neocode_permpersist.rs`） | L |
| 293 | 注册表服务缺席时，TUI 用它自己的**三行兼容名册**；已挂载但坏掉的服务是不可用，且 **fail closed** | L889 | 未吸 | 可（纯回退名册 ⇒ 单测） | `nt_neocode_permission.rs` | M |
| 294 | 非 DSH 后端（Claude）声明原生权限模式时，`/permission` 用它自己的模式：`default`（每个风险动作前询问）、`acceptEdits`（自动接受文件编辑）、`plan`（只读规划）、`bypassPermissions`（跳过每次权限检查），模型支持时再加 `auto`，每项带一行说明；`bypassPermissions` 只能在这里被显式挑选，`Shift+Tab` 循环（default → acceptEdits → plan（→ auto））**永远到不了它**；页脚常显当前模式（`bypassPermissions`/`dontAsk` 用警告色），Minimal UI 除外；克隆仓库里 `defaultMode: bypassPermissions` 的 Claude 设置被降级为 `default` 并在实录给提示，避免悄悄关掉所有提示 | L890-900 | 未吸（本仓 `Shift+Tab` 循环语义是 default → plan → full-access，见 `nt_neocode_permission.rs:88`，与上游 Claude 侧不同） | 可（纯降级判定 ⇒ 单测） | 不接（后端专有语义）⇒ 见 §5 | — |
| 295 | `/model` 开两级选择器：置顶**Recently used** 组（最后 10 个切换过的模型，持久化在 `~/.dsh-tui/model-recents.json`），随后是 provider 组；`Enter` 钻进某个组的模型；只有一个 provider 且没有 recents 时直接进列表；切换保留当前会话与历史，新模型用于下一次请求 | L863-866 | 部分：`nt_neocode_picker.rs:55/125` ⇒ `recent` 字段 + `record_use`（去重置前）；无「上限 10」、无持久化（全仓 `model.recents\|recents` 命中数 = 0） | 可（纯上限 + 持久化格式 ⇒ 单测） | `nt_neocode_picker.rs` 扩上限 10 + `model-recents.json` 读写 | M |
| 296 | `/effort` 开推理努力度滑块（←→ 实时调）；`/effort <id>` 直接设一档；`/effort status` 报当前档 | L862 | 部分：`nt_neocode_picker.rs:99` ⇒ `adjust_effort`；无 `/effort` 命令入口 | 可（纯档位模型 ⇒ 单测） | `nt_neocode_picker.rs` 扩 effort 档位与命令入口 | S |
| 297 | `/activity` 开动画选择器；`/activity frames <name>` 直接选；名字集合固定（`random`、`star2`、`sand`、`triangle`、`box`、`box2`、`corners`、`point`、`layer`、`flip`、`aesthetic`、`hamburger`、`moon`、`moon8`、`whale-spout`、`whale-spin`、`whale-bubbles`、`clock`、`traffic_lights`、`comet`、`breathe`、`dots`、`arrow`、`spark`、`bar`、`braille`、`arc`、`circle`、`grow`、`noise`、`bounce`、`rainbow`、`bar2`、`dqpb`、`toggle`）；默认 `moon8`；旧的本地 `claude` 设置读作 `moon8`，且选择器**不显示**该旧预设 | L853-860 | 未吸 | 可（纯枚举表 ⇒ 单测） | 新建 `nt_neocode_activity.rs`（输入簇） | M |
| 298 | `/preset <id>` 与 `/preset status` 在配置指南里描述（`/preset` 只在空白会话就地切换，见 #216） | L861 | 未吸 | 可（纯判定 ⇒ 单测） | 同 #216 | S |
| 299 | `/plugin` 的生命周期语义：`list` 只列你加的插件（安装自带的 bundle 不出）；`install <spec>` 装进本 profile（预装通知 + 信任确认；一手包在打包源上跳过确认；`esc` 关面板，安装进行时会尝试取消并等写入落定，太晚就不取消；已写下的豁免保留；被拦的构建脚本可在面板里批准，不兼容版本可为该确切版本豁免）；`remove <bundle>`/`enable`/`disable` 是生命周期动作（bundle 名优先于行身份；模块名匹配多行时需要具体行 ID；闸 2 拒绝提供本应用的 bundle、宿主层 `dsh-base` 与本包自己的行，给出理由且不调服务，而每次 enable 与 removal 都先问——已装来源无法验证；**无取消**——`esc` 只关面板，写继续，removal 不删你自己的数据）；`check <path>` 校验插件清单，`info <id>` 描述已装条目或安装规格，`registries` 列出安装询问的位置；裸 `/plugin` 给完整诊断 | L816 | 不适用（本仓无插件安装/信任/豁免/注册源面） | 不适用 | 不接 | — |
| 300 | `/compact` 压缩会话历史；在 kernel 的 Minimal agent 预设（`minimal`，单个常驻 shell 工具）下**不可用**——它不挂压缩也不裁剪工具结果，长会话会撞上下文上限、超大工具输出原样保留（Help 与 `/` 补全会标注该入口，进入该预设时说明一次）；这与显示侧的 Minimal UI 开关无关 | L907 | 部分：`nt_neocode_compact.rs:111/127` ⇒ `should_compact`/`plan_compact` 已吸；无「Minimal 预设禁用」门 | 可（纯前置门 ⇒ 单测） | `nt_neocode_compact.rs` 扩 Minimal 预设门 | S |
| 301 | `/thinking` 切换扩展推理显示；**仅 UI 状态，不持久化** | L908 | 未吸 | 可（纯开关 ⇒ 单测） | `nt_neocode_status.rs` 或新建小模块 | S |
| 302 | 启动后 TUI 在后台检查 npm 上有没有新版本，有就发通知；检查遵循 npm registry 配置（`NPM_CONFIG_REGISTRY` 或 `~/.npmrc`），镜像用户看到的是他们的包管理器真正装的版本 | L909-911 | 未吸 | 不可（需联网 + npm registry 探测） | 不接（执行面 + 网络） | — |
| 303 | `/update` 更新已装的 `@deepseek-harness-tui/dsh-tui`，然后重启并自动 resume 当前会话；须先等活动 turn 结束；只在 `dsh --profile <name>` 启动下可用（源码签出给一条不可用通知），已是最新则如实报告而不重启 | L912-916 | 不适用（本仓无 dsh npm 包；本仓自身的更新是另一议题） | 不适用 | 不接 | — |
| 304 | `/plan [off\|message]` 与 `/goal ...` 由 DSH 命令插件处理，并记为会话事件 | L917 | 未吸 | 可（纯命令形状 ⇒ 单测） | `nt_neocode_gate.rs` 扩命令形状 | S |
| 305 | 技能命令由宿主注入对应 `SKILL.md` 正文，参数原样透传；技能内容与发现由 DSH 与活动组合拥有 | L918-920 | 部分：`nt_neocode_skill.rs:63/74` ⇒ 技能名归一与主技能解析已吸；注入执行面未吸 | 可（纯解析 ⇒ 单测） | `nt_neocode_skill.rs` | S |
| 306 | dsh-TUI 不预装通用技能 | L849 | 已吸 `nt_neocode_skill.rs:97` ⇒ `bundled_shadowed` | 可（纯函数 ⇒ 单测） | — | — |
| 307 | `/connect` 与 `/hooks` 目前是兼容占位 | L922 | 不适用 | 不适用 | 不接 | — |
| 308 | 组合里没有匹配能力时，每个命令要**明确说明**这一点，而不是静默什么都不做 | L924 | 部分：`nt_tui_app.rs:2207` ⇒ `/btw` 空参数给用法文本；其余未实现命令走 `NtSlash::Unknown` 静默 | 可（纯判定 ⇒ 单测） | `nt_tui_app.rs` 扩 `NtSlash` 的「不支持」变体 + 文案 | S |

---

## 4. 统计

| 分类 | 条数 | 说明 |
|---|---|---|
| 总条数 | **308** | 按上游章节逐条抽出（表格型内容按规则条目抽，不照抄整表）；序号 1–308 连续无缺号 |
| 已吸 | **59** | 仓内已有对应符号，逐条给出 file:line ⇒ 符号 |
| 部分已吸 | **63** | 机制骨架在仓，缺一条腿（文案/接线/边界/上限/选区语义等），逐条写明缺什么 |
| 未吸 · 判据可覆盖 ⇒ 可接 | **115** | 判据为「可」（纯函数 / 纯状态机 / 纯几何 ⇒ 单测自证）且仓内无对应物 |
| 未吸 · 判据不可覆盖 ⇒ 不接 | **53** | 依赖真机（真鼠标/真剪贴板/真机渲染/系统查看器/扩展键盘协议）或宿主启动面/执行面 |
| 未吸 · 语义冲突（需先裁决） | **3** | #19 `Ctrl+P`、#225 `/resume`、#294 Claude 权限模式：两边**含义不同**，直接接会改坏仓内已有语义 |
| 不适用 / 上游明示已移除 | **15** | 通道档案 7 条（#217–223）、旧行为移除 2 条（#166–167）、平台专有 1 条（#168）、无插件可用 1 条（#230）、Claude 批准 1 条（#284）、`/plugin` 生命周期 1 条（#299）、`/update` 1 条（#303）、`/connect` 占位 1 条（#307） |

> **口径说明（必须读，否则会误读这张表）**：
>
> - 「已吸 59 + 部分已吸 63 = 122」代表**机制骨架在本仓**（部分已吸的 63 条里，59 条判据为「可」、4 条判据为「不可」：
>   #41 Kitty 缩放算法、#45 原生光标形态、#115 图片 token 反转、#125 实测 cell 尺寸 —— 这 4 条已列入 §6 真机专属）。
> - 剩下 186 条未吸里：**115 条可接**（纯规则 ⇒ 单测自证）、**53 条不可接**（只能真机格 / 执行面）、**3 条待裁决**。
> - 「部分已吸」**不**重复计入可接/不可接合计：它们已在「仓内状态」列写明缺哪一条腿，按 §5 分批接即可补齐。
> - 本表数字由脚本对文档表格逐行复算得出（复跑命令见 §8 末），非手工填写。

---

## 5. 建议的接取批次

> 排序原则：**纯函数优先，依赖真机靠后**。每批 ≤5 条。
> 每批给出「接完后的判据命令」。
> **硬前置（沿用仓库既有纪律）**：每条必须**同会话接到生产可用**（真调用点 + 真判据），
> 否则不叫接完（`AGENTS.md` R-P79「导出 ≠ 接入」）。
> 新门必须先证明自己会失败（变异探针），且探针**不得在工作树里停留**。

### 批次 1（纯规则，全部落在既有 crate 的纯函数面）

| # | 规则 | 落点 | 量级 | 判据命令（接完必须绿） |
|---|---|---|---|---|
| 6 | Alt+Up 取回最新一条未投递消息 | `crates/nt-neocode-rules/src/nt_neocode_held.rs` 新增 `take_latest()` | S | `cargo test -p nt-neocode-rules nt_neocode_held` |
| 134 | 命令覆盖层按会话影响分组（无害在顶、有门/打断/替换/steer 沉底 subtle） | `crates/nt-neocode-rules/src/nt_neocode_gate.rs` 新增 `group_for_overlay()` | S | `cargo test -p nt-neocode-rules nt_neocode_gate` |
| 196 / 199 / 200 / 202 | 轨迹场景补齐：`{}` turn 跳转、`g`/`G` 跳顶跳底、`Enter` 展开详情、`Esc` 分层退出 | `crates/nt-neocode-rules/src/nt_neocode_trajectory.rs` 新增 4 个纯函数 + 场景键位映射 | S | `cargo test -p nt-neocode-rules nt_neocode_trajectory` |
| 20 | `Ctrl+B` 侧栏三态焦点机（关 → 开并聚焦右列 → 聚焦右列 → 关回聊天） | `crates/nt-neocode-rules/src/nt_neocode_sidepanel.rs` 新增 `focus_step()` | S | `cargo test -p nt-neocode-rules nt_neocode_sidepanel` |
| 16 / 17 | `Ctrl+C` / `Ctrl+D` 四段阶梯（打断 / 强制退出 / 清非空输入 / 空输入两次退出；空闲有选区则复制） | 新建 `crates/nt-neocode-rules/src/nt_neocode_ctrlc.rs`（输入簇）`ctrl_c_step()` | S | `cargo test -p nt-neocode-rules nt_neocode_ctrlc` |

**批次 1 收尾门**：`cargo test -p nt-neocode-rules`（整 crate 全绿）＋ `bash plugins/scripts/check-naming.sh`（advisory，看告警）＋ `python3 plugins/scripts/ops/nt_lock_audit.py`（改了 `.rs` 必须重跑）。

### 批次 2（纯规则，需要新模块）

| # | 规则 | 落点 | 量级 | 判据命令 |
|---|---|---|---|---|
| 262–270 | 问卷面板键位律（接管键盘、↑↓/Space/Tab/Enter、←→ 切题保草稿、Esc 逐级、`Ctrl+C` 整批取消且 `ASK_CANCELLED`、`Ctrl+K` 折叠、末行自由输入、FIFO、事后摘要） | 新建 `crates/nt-neocode-rules/src/nt_neocode_ask.rs` | M | `cargo test -p nt-neocode-rules nt_neocode_ask` |
| 271–277 | 计划复核面板键位律（选项/反馈行、`1`/`2` 直提、批准不得带反馈、`Esc` 中断但模型留在 plan 模式） | 新建 `crates/nt-neocode-rules/src/nt_neocode_planreview.rs` | M | `cargo test -p nt-neocode-rules nt_neocode_planreview` |
| 281–283 | 工具批准面板（工具名 + 完整命令 + 理由；`1`/`2`；`Esc`/`Ctrl+C` 拒绝且 fail closed；**无「总是允许」**的枚举封闭性断言） | 新建 `crates/nt-neocode-rules/src/nt_neocode_approvalpanel.rs` ＋ `nt_neocode_permission.rs` 加枚举变体数锁定 | M | `cargo test -p nt-neocode-rules nt_neocode_approvalpanel` |
| 87–93 | 粘贴入口消毒（ANSI 剥离、CRLF 折叠成单换行、Tab 展开空格、win32 记录文法 + 过渡对证据才解码、完整记录先于 ESC-less 尾、类记录串按字节保留） | 新建 `crates/nt-neocode-rules/src/nt_neocode_paste.rs` | M | `cargo test -p nt-neocode-rules nt_neocode_paste` |
| 127–129 | `/lang` 中英切换（`DSH_TUI_LANG` 优先于 profile 配置）+ `/settings → dsh-tui → Language` 即时生效并持久化 | 新建 `crates/nt-neocode-rules/src/nt_neocode_i18n.rs` ＋ `nt_neocode_config.rs` 扩 `lang` 字段 ＋ `UI_COMMANDS` 加 `/lang` | M | `cargo test -p nt-neocode-rules nt_neocode_i18n` ＋ `cargo test -p nt-neocode-rules nt_neocode_gate`（命令表同步断言） |

**批次 2 收尾门**：同批次 1，另加「`/lang`、`/ask`、`/plan` 新命令进表 ⇒ `nt_tui_app.rs` 侧 `test_slash_commands_table_sync` 必须同步」。

### 批次 3（纯规则，但需要宿主接线或裁决）

| # | 规则 | 落点 | 量级 | 判据命令 |
|---|---|---|---|---|
| 59–67 | 编辑键补齐：选区塌缩、词级移动、Ctrl+U/K/W、Ctrl+A、Ctrl+E、输入替换选区、图片 token 整体删除 | 新建 `crates/nt-neocode-rules/src/nt_neocode_edit.rs`（纯编辑算式层）＋ `nt_dialogue_tui.rs` 接线 | M | `cargo test -p nt-neocode-rules nt_neocode_edit` ＋ `cargo test -p neotrix --lib nt_dialogue_tui` |
| 222 | `/workspace` 子命令与目标解析（绝对路径 / 相对路径 / `file://`；其它 URI 方案不认） | 新建 `crates/nt-neocode-rules/src/nt_neocode_workspace.rs` ＋ `nt_neocode_complete.rs` 扩 `QueryKind::SubCommand` | M | `cargo test -p nt-neocode-rules nt_neocode_workspace` |
| 148 / 149 | 会话屏键位映射与「选择保持」律 | `crates/nt-neocode-rules/src/nt_neocode_sessions.rs` 扩 | M | `cargo test -p nt-neocode-rules nt_neocode_sessions` |
| 178–191 | 旁问 `/btw`：不入历史、不打断、面板双层键位、显示面分流（≥93 列 + split 开 + 无全屏编辑器 ⇒ 侧栏，否则浮层） | 新建 `crates/nt-neocode-rules/src/nt_neocode_btw.rs` | L | `cargo test -p nt-neocode-rules nt_neocode_btw` |
| 292 | `/permission` 持久化与「从未自定义」身份判定（`DSH_PERMISSION_MODE` 优先于文件） | `crates/nt-neocode-rules/src/nt_neocode_permpersist.rs`（新） | L | `cargo test -p nt-neocode-rules nt_neocode_permpersist` |

**批次 3 收尾门**：同批次 1，另加「每次改 `UI_COMMANDS` 都要跑 `cargo test -p neotrix --lib nt_tui_app`（命令表同步断言）」。

### 批次 4（走真机窗口，不在本仓写规则）

统一归到 `DIRECTION-RECOMMENDATIONS-2026-10-21.md` §4 的真机格队列（顺序：桌面选文件 → Kitty 像素 → 手感三项 → T1-3 臂）。
本批**不在本仓落纯规则代码**，只在真机格记录表里登记：
全屏草稿编辑器（#10/#94–100）、鼠标面（#40/#58/#115/#119/#124/#161/#187/#214/#232–261）、剪贴板（#108/#109/#233/#245/#260）、
原生光标形态与 macOS `⌘` 映射（#33/#34/#45/#150/#211）、物理重绘（#24）、系统查看器（#120）。

---

## 6. 明确不接（不在本仓做，别在下一窗重开讨论）

| 类别 | 条目 | 理由 |
|---|---|---|
| 后端专有 | #217–#223 通道档案（`/channel`） | 本仓无 Claude CLI 通道档案面（`channels.json` / `CHANNEL_*_TOKEN` / SDK settings 层全不存在）；接它等于造第二套凭据与连接面 |
| 后端专有 | #284 Claude 后端批准（「永远允许」+ 拒绝理由输入） | 本仓无 Claude CLI 批准通道；且本仓的 `Shift+Tab` 循环语义（default → plan → full-access）与之不同（见 #294） |
| 后端专有 | #302 npm 更新检查 / #303 `/update` 更新 dsh-tui 包 | 本仓无 `@deepseek-harness-tui/dsh-tui` 包；本仓自身更新是另一议题，不在 dsh 交互清单内 |
| 平台专有 | #168 Windows `resume.txt` | 平台专有，且与本仓 `/resume`（检查点恢复）语义不同 |
| 平台专有 | #261 `DSH_TUI_DISABLE_MOUSE` | 依赖 fullscreen 鼠标面，而本仓**没有** fullscreen/行内模式开关（#231 未接）；等鼠标面真落地再议 |
| 上游明示已移除 | #166 会话级右键菜单 / `Ctrl+P` pin / `Ctrl+S` 委派 / `Ctrl+A` 本项目 / `Ctrl+B` 分支过滤 / `Tab` 预览 / `Ctrl+R` 重命名 / `Ctrl+D` 删除 / `Ctrl+X` 清空会话；#167 派发后台会话、`Space` peek、`Shift+Enter` 派发并附着 | 上游**刻意删除**且不再有回归覆盖；本仓也没有这些旧行为 ⇒ 接它等于把已删行为接回来 |
| 上游明示已移除 | #230 无插件时仍可用；#307 `/connect` `/hooks` 兼容占位 | 无实质规则可接 |
| 本仓无对应面 | #299 `/plugin` 生命周期（安装/信任确认/构建脚本豁免/注册源/闸 2 自我保护） | 本仓无插件安装、信任、豁免与注册源面；接它等于造一整套插件供应链判定面，超出「交互规则续取」范围 |
| 架构冲突 | 上游 React/Ink 渲染器本体 | 仓库既有禁令：不得造第三个渲染器（`crates/nt-neocode-rules/src/lib.rs:29-35`「为什么不是新建平行 TUI」）。上游交互规范里与渲染**强耦合**的部分（#96 边框/行号槽/高亮、#54 干净切口、#119 粘性头、#236 代码块屏拷、#259 备用屏模式）**不得**为了「像上游」而重写渲染栈 |
| 语义冲突（需裁决，不在本批） | #19 `Ctrl+P` 的语义（上游＝切换已载上下文面板；仓内 `ctrl+p` 绑到 `Action::CommandPalette`）、#225 `/resume` 的语义（上游＝会话管理；仓内＝检查点恢复）、#294 Claude 权限模式 | 这三条**不是「未吸」而是「两边含义不同」**。直接接会把仓内已有语义改坏 ⇒ 需先出裁决（改仓内语义 or 换键），裁决前不接 |
| 真机专属（53 条中的一部分） | #10、#94–#100 全屏草稿编辑器（整屏布局/边框/行号槽/真机渲染）、#24 物理重绘、#33–34 macOS `⌘` 与扩展键盘协议、#40 插件富视图、#45 原生光标形态、#54 落地页覆盖层干净切口、#56 内核/后端版本板、#58 落地页鼠标、#108–109 文件管理器粘贴、#115 图片 token 反转、#119 粘性头可见、#120 系统查看器、#124 图片平移、#161 点会话行、#187 点旁问消息区、#214 模型选择器点选、#231 fullscreen/行内模式、#232–#261 鼠标与剪贴板面 | 判据只能落在真机 ⇒ 违反「只接能自证的」；登记进真机格队列（§5 批次 4），**不在纯规则 crate 里造无法验证的代码** |
| 执行面 / 宿主专属 | #107 读 provider 自有工作区、#159 工作区「在那个目录里启动即附着」的启动流程 | 需要工作区服务与进程启动流程，纯规则 crate 装不下；接它等于做一层工作区服务，超出交互规则续取范围 |

---

## 7. 诚实边界（哪些没能判定）

| # | 条目 | 没能判定的原因 |
|---|---|---|
| #41 | Kitty 图按保留 cell 框物理像素放大/降采样 + 居中透明留白 | 仓内有 `img_preview_sized`（`nt_neocode_img_probe.rs:509`）与 `fit_into`（`nt_neocode_img_stage.rs`），但**我未逐行核对**其缩放算法是否与上游的「按终端报告 cell 几何 + 居中透明留白 + 超预算降采样」逐条一致 ⇒ 标「部分已吸」，一致度未判定 |
| #45 | 落地页原生光标继承终端形状/颜色/闪烁/拖尾 | 仓内 `nt_neocode_cursor.rs` 只有**纯策略**（0.5s 熄灭 + 视口钳制），**没有**「继承终端形状」的接线证据；我未找到落地页光标渲染代码 ⇒ 标「部分已吸」 |
| #105 | `Esc` 只关当前 `@` token 的菜单；**异步刷新保留已选候选** | 仓内 `nt_dialogue_tui.rs:762` 的注释写「Esc 只关菜单（不落 Esc 阶梯——吸收律「Esc 只关当前 token」）」，但**异步刷新保选中**这条我未找到对应实现或断言 ⇒ 标「部分已吸」 |
| #118 | 预览被 Esc/点卡外关掉后「直到光标离开并返回」才再显示 | `nt_tui_app.rs:2251/2701/2838` 有开/关，但我**未确认**存在「光标离开后恢复可再开」的抑制态 ⇒ 标「部分已吸」 |
| #142 | 只有后端**确认撤回**的消息才被保持 | `nt_neocode_held.rs:14` 把它列为「调用方前置条件」；本仓是否有撤回确认通道我**未查证**（agent 侧 `nt_io_neocodex/` 我只做了入口级检索，未逐文件核对）⇒ 标「部分已吸」 |
| #178–191 | 旁问 `/btw` 全组 | 仓内 `NtSlash::Btw` **只把问题写进实录、不调模型** ⇒ 上游描述的「一次无工具单轮模型调用 + 侧栏面板 + 双层键位」整条链在仓内**不存在**。我把它整组标「未吸」而非「部分已吸」，但**若** `nt_io_neocodex/` 下已有未被 `/btw` 接线的模型调用原语，则落点可更小 —— 我未确认 |
| #285 | 命令菜单与「DSH 命令注册表」合并 | 仓内只有单张 `UI_COMMANDS`（13 条），**没有**注册表概念。注册表在本仓是否存在（可能在 `neobot` 侧）我**未查证** ⇒ 落点未定 |
| #292 | `/permission` 持久化与「从未自定义」身份判定 | `nt_neocode_permission.rs:20` 明写「不读环境变量、不碰文件系统、不调模型」⇒ 持久化面确定不在该模块。但仓内**是否已有**别的权限持久化载体（配置文件或 neobot store）我**未查证** ⇒ 落点定为「新模块」是暂定 |
| 上游快照 | 本地副本与仓内记录的「10-15 快照，4.6k★／1,716 commits」是否同一版本 | 本地副本**无 commit SHA 落款**，同目录其它文件属另一个仓（见 §1）⇒ **无法判定**。本清单所有上游引用只以文件内容行号为据 |
| #166–167 / #217–223 / #284 / #299–303 / #307 / #230 | 「不适用」的判定 | 基于「本仓无该后端/平台/插件面」的观察，**未逐条穷举**本仓是否真的完全没有对应物（如「插件面」在 `neobot` 侧是否有部分实现）⇒ 结论按「不适用」登记，若后续发现本仓已有部分对应物，应重开 |
| 全部 | 上游**渲染细节**与**行为**是否与本仓实际观感一致 | 本次只做**代码面**核对，未起真机、未跑 TUI ⇒ 任何「已吸」都只证明**规则形状**在仓，不证明**终端观感**一致 |

---

## 8. 复跑命令清单（本轮实际跑过）

```bash
# 上游文件
wc -l  /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/dsh/interaction.en.md   # 924
shasum -a 256 .../interaction.en.md
rg -c "dsh-tui|dsh-TUI|DSH" .../interaction.en.md          # 45
rg -n "dsh-tui" .../interaction.en.md | wc -l              # 16
rg -c "dsh-TUI|ccch1mneyyy" .../tree.json                 # 0（证同目录文件属他仓）

# 仓内枚举（均为无截断 rg；命中数已记入正文）
rg -n -i "shift.?tab" --glob '!.backup/**' --glob '*.rs' | wc -l                      # 8
rg -n -i "full.?access" --glob '!.backup/**' --glob '*.rs' | wc -l                    # 89
rg -n -i "alt\+up|alt_up|undelivered" --glob '!.backup/**' --glob '*.rs' | wc -l      # 2
rg -n -i "ctrl\+l|redraw" --glob '!.backup/**' --glob '*.rs' | wc -l                  # 0（rc=1）
rg -n -i "expand_tab|tabs_to_space|tab_expand" --glob '!.backup/**' --glob '*.rs' | wc -l  # 0
rg -n "VISUAL|EDITOR" --glob '!.backup/**' --glob '*.rs' | wc -l                      # 0
rg -n -i "fullscreen_editor|expand_editor|draft_editor" --glob '!.backup/**' --glob '*.rs' | wc -l  # 0
rg -n "DSH_PERMISSION_MODE" --glob '!.backup/**' --glob '*.rs' | wc -l                # 2（均在注释）
rg -n -i "model.recents|recents" --glob '!.backup/**' --glob '*.rs' | wc -l           # 0
rg -n -i "ask_user_question|questionnaire|ASK_CANCELLED" --glob '!.backup/**' --glob '*.rs' | wc -l  # 1（无关处）
rg -n -i "exit_plan_mode|plan_review|plan-review" --glob '!.backup/**' --glob '*.rs' | wc -l      # 0
rg -n -i "bypassPermissions|bypass_permissions|BypassPermissions" --glob '!.backup/**' --glob '*.rs' | wc -l  # 19
rg -n "Char\('x'\)" --glob '!.backup/**' --glob '*.rs' neotrix-core/src/l1_action crates/nt-neocode-rules | wc -l  # 9（无 CONTROL 臂）
rg -o "KeyCode::[A-Za-z]+" neotrix-core/src/l1_action/nt_tui_app.rs | sort | uniq -c | sort -rn
rg -o "KeyCode::[A-Za-z]+" neotrix-core/src/l1_action/nt_dialogue_tui.rs | sort | uniq -c | sort -rn
rg -n "fn apply_keymap_action" -A 60 neotrix-core/src/l1_action/nt_dialogue_tui.rs
rg -n "pub fn|pub const|pub struct|pub enum" crates/nt-neocode-rules/src/*.rs   # 逐文件 API 面
wc -l crates/nt-neocode-rules/src/*.rs | sort -rn
```

**否定断言的口径**：本篇所有「仓内没有 X」的陈述都来自上面这些**无截断** `rg`（`| wc -l` 计数），
未使用 `| head` 截断后再下结论；命中数 0 的项一律附了退出码为 1 的确认。

**本篇表格自身的复算命令**（统计表数字由它逐行算出，非手工填写）：

```bash
F=docs/plans/2026-10-21-dsh-tui-interaction-checklist.md
python3 - "$F" <<'PY'
import re,sys
from collections import Counter
lines=open(sys.argv[1],encoding='utf-8').read().split('\n')
s=next(i for i,l in enumerate(lines) if l.startswith('## 3. 清单表'))
e=next(i for i,l in enumerate(lines) if l.startswith('## 4. 统计'))
rows=[]
for i in range(s,e):
    l=lines[i]
    if not l.startswith('| '): continue
    c=[x.strip() for x in re.split(r'(?<!\\)\|',l)[1:-1]]
    if len(c)!=7 or not re.fullmatch(r'\d+',c[0]): continue
    rows.append((int(c[0]),c[3],c[4]))
def cat(st):
    if st.startswith('已吸'): return '已吸'
    if st.startswith('部分'): return '部分已吸'
    if st.startswith('不适用'): return '不适用'
    if st.startswith('未吸'): return '未吸'
    return 'OTHER'
print('total',len(rows))
print(Counter(cat(r[1]) for r in rows))
print('未吸判据',Counter('不可' if r[2].startswith('不可') else '可' for r in rows if cat(r[1])=='未吸'))
print('部分已吸判据',Counter('不可' if r[2].startswith('不可') else '可' for r in rows if cat(r[1])=='部分已吸'))
nums=[r[0] for r in rows]; print('缺号',[n for n in range(1,max(nums)+1) if n not in nums])
print('OTHER',[(r[0],r[1][:40]) for r in rows if cat(r[1])=='OTHER'])
PY
```

复算实测输出（2026-10-21）：`total 308` · `已吸 59 / 部分已吸 63 / 未吸 171 / 不适用 15` ·
`未吸判据 {可: 118, 不可: 53}` · `部分已吸判据 {可: 59, 不可: 4}` · `缺号 []` · `OTHER []`。
（其中「未吸 · 可 118」再扣 3 条语义冲突条目 ⇒ 净可接 115，与 §4 统计表一致。）
