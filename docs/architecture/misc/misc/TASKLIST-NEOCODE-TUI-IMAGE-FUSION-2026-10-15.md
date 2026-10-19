# neocode UI / 布局交互 / 图片渲染 融合任务清单（2026-10-15）

> **性质**：dsh-TUI 全量对标 + neobot/neocode/TUI 实码基线 + 底层逆向推理，三合一后的唯一任务真源。
> 既有清单不删：`NEOCLI-MASTER-TASKLIST-2026-10-13.md`（E/N/Z 系列）、`ABSORPTION-DSH-TUI-2026-10-12.md`（首轮三机制）、`ABSORPTION-OPENCODE-2026-10-14.md`（agents/service 双轨）、`ABSORPTION-UI-INTERACTION-2026-10-09.md`（grok-bot/OpenMausBot 令牌束）与本篇是**互补**关系 —— 本篇只收「UI 设计 → 布局交互 → 图片渲染」这一竖切面的**未落地部分**，已 DONE 项只列证据引用不重复建任务。
> **状态图例**：✅ DONE（有绿证据）· ▶️ TODO（可直接做）· ❓ PROPOSED（待裁决/需设计）· ⛔ 不吸（有理由）。
> **方法**：URL-only 零克隆（`webfetch` 读 raw + 仓库页 HTML，全程 0 clone）；上游 MIT 允许取码，但本篇**零逐字复制**，机制均按本仓风格重写 + 合成夹具重取证（NTS-B10「化为已有」）。

---

## 0. 外部对标物（取数方式 + 许可）

| # | 对标物 | 取到的技术资料 | 许可 | 处置 |
|---|---|---|---|---|
| S1 | `ccch1mneyyy/dsh-TUI`（4.6k★ / 249 fork / 1,716 commits，TS+React+Ink/Yoga） | 仓库页 About + README 全文（Highlights/Preview/QuickStart/CLI/migrate 双后端/Keybindings/Commands/Config/HowItWorks/Limitations）+ `docs/interaction.en.md`（913 行：输入键表/Esc 阶梯/vim/全屏编辑器/@补全/图片 token+预览/投递语义/会话管理/rewind//btw//trace//settings//model//channel/工作区/全屏鼠标）+ `docs/architecture.en.md`（runtime 路径/模块归属/channel core 表/会话日志真源/渲染性能 9 条/状态计量/inline+fullscreen/光标/持久化/VSCode 通道/权限边界/图片预算）+ `docs/themes.en.md`（2 系 6 主题 + auto + OSC11 + 约 70 色键 + 插件主题缝） | MIT | ✅ 机制吸收，零逐字复制 |
| S2 | `anomalyco/opencode`（213k★，TS+Bun，TUI+headless+ACP） | `ABSORPTION-OPENCODE-2026-10-14.md` 双轨结论（agents 轨 plan/ask/child、service 轨 daemon/doctor/config 分层；本轮已落 E1 重绘调度 + 路由重启提示） | MIT | ✅ 只取本篇未覆盖的 UI 余量（重绘调度已用，不重复） |
| S3 | grok-bot-0.18（无许可）/ OpenMausBot-0.1.100（Apache-2.0，`enterprise/` 与 noVNC 除外） | `ABSORPTION-UI-INTERACTION-2026-10-09.md` 三束（A 设计令牌已接生产、B 颜色vs几何判据、C 12 条纯概念零字节） | 见左 | ✅ 设计令牌结论复用；grok-bot 仅概念 |

dsh-TUI 一句话定位（逆向推理的起点）：**`dsh profile → dsh-base → Cordis patch → Agent preset + DSH services → session/event → Channel projection → React → Ink/Yoga → ANSI 终端**，会话日志是唯一真源，TUI 只做交互与呈现（`architecture.en.md` 原文 + "Do not duplicate DSH Agent, session, or tool services in a component" 禁令）。

---

## 1. 我方基线（全部开码核实，file:line）

| 域 | 现状 | 证据 |
|---|---|---|
| 终端前端 | `neocode` 二进制：TTY 走 v2 ratatui、非 TTY 走行式；`migrate/status/doctor/reassemble/compact/config` 俱全 | `neotrix-core/src/bin/nt_neocode.rs:1-60`（消费点表 + R-P79 三接线） |
| 纯规则 crate | `nt-neocode-rules` **36 模块**（审计校准：初稿写 22 系旧基线；五簇：输入 11／政策 10／会话 9／计量 4／图像 2） | `crates/nt-neocode-rules/src/lib.rs`（单主表＋五簇声明；落账见 EXEC-PLAN §5） |
| TUI v1/v2 | v1 `NtTuiState`（goal/fused/transcript/demands/pool/round/input/cursor/scroll/history/picker/collected）+ `NtPicker` 模糊过滤 + `apply_key` 状态机；v2 `TuiApp::run` spawn `drive_with_sink`，`UiEvent` 五变体，`NtUiSink` mpsc + AtomicBool 取消旗；E1 `NtRepaintScheduler`（egui 式 `begin_pass` 合并绘制） | `l1_action/nt_dialogue_tui.rs:49-117`、`l1_action/nt_tui_app.rs:1-100`、`ABSORPTION-OPENCODE §7 E1` |
| 配色 | `nt_tui_theme` 叶子模块：active(Yellow)/meta(Cyan)/status(Cyan)/dim(DarkGray)/cursor/selected/normal + `demand()`；**只允许 2 条 import**（ratatui style + NtDemandKind），零回边 | `l1_action/nt_tui_theme.rs:1-100` |
| 终端原语 | `nt-term-viz`：`display_width`（CJK=2）、`graphemes`（ZWJ 安全）、`truncate_to`、`bar_line/bar_row`、`sparkline`、`panel`、`table`、`tree` | `crates/nt-term-viz/src/lib.rs:1-120` |
| 输入卫生 | 碎片重组 + 六分支证据门（PassThrough/Held/Claimed/Unclaimed/Consumed/Released，1s 窗 + 64B 界 + 同类型查询认领） | 首轮吸收 `nt_neocode_input`（`ABSORPTION-DSH-TUI §4.1`） |
| 投递/保持/撤销 | 运行中门控 + rewind 边界预览 + HeldQueue 恰好一次 + undo 有界 100 + Esc 阶梯 + 焦点环 + 长行折叠 + 截断 | `nt_neocode_gate/held/esc/undo/focus/replay/truncate`（总表 E 系列 ✅） |
| 计量 | ctx 条（largest-remainder）+ TPS（1/8 块 + sparkline + ≥50绿/≥20黄）+ 通知路由（CLI/OSC/hooks） | `nt_neocode_status/notify`（E6 ✅，C1 ✅） |
| neobot 图像读路 | 魔数认种（png/jpeg/gif/webp）+ 4MiB 上限 + 手写 base64（零新依赖）+ `ImagePart{media_type,base64}` + `TranscriptItem.image`（**仅 Tool**）+ `HttpEngine` 升级 content 为 `[{text},{image_url}]` + `vision_capable` 缺省 false 诚实失败 | `neotrix-neobot/src/nt_vision.rs:1-80`、`nt_types.rs:396-439`、`nt_engine.rs:42-52` |
| neobot 侧栏/表面 | 内置 viewers（code/markdown/data/**image**/binary 兜底，顺序即优先级，image 只读）；`nt_surface` 装配点（`SurfaceKind::{Sidebar,Conversation,Statusline}` 闭合枚举，**宿主拥有几何**）；⚠️ 三处「有能力没接线」：`TabRegistry::register` 生产调用方为零、`nt_plugins::init` 生产调用方为零、`neobot:panel` 前端零消费 | `nt_sidebar.rs:72-150`、`nt_surface.rs:1-35` |
| 缺口总览 | TUI 侧**零图片显示**（无 Kitty/Sixel 探针、无缩略图、无预览卡）；无 launchpad；无统一会话管理屏；无 side panel 分栏；无 trajectory 场景渲染；无全屏编辑器；SGR 鼠标报表重组缺失（input 只覆盖 CSI/DA1/DSR/DECRPM/XTVERSION + Win32 记录）；原生光标动画归终端（crossterm 无声明式 cursor API） | 本轮实测（`grep -r "sixel|kitty|Image" l1_action/` 空 + 上表） |

---

## 2. 逆向推理：融合架构（从底层模型倒推，不照抄 React/Ink）

```text
会话日志（唯一真源：neobot nt_store_convos/messages + JSONL 事件）
  → 投影层（纯规则：nt-neocode-rules —— 合并/折叠/门控/计量/目录/几何）
  → 宿主装配（nt_surface：SurfaceKind 闭合枚举；宿主拥有几何/分栏/预算，组件只排内容）
  → 渲染器（唯一：nt_tui_app v2 + nt_term_viz 原语 + nt_tui_theme 语义色；⛔ 不建第三渲染器）
  → ANSI 终端（能力探测：OSC11 背景 / Kitty/Sixel 图形 / SGR 鼠标 / 焦点上报；全失败即文本回退）
```

三条倒推结论（决定任务切分）：

1. ** transport 与 display 分离**：neobot 读路（`nt_vision`→`ImagePart`→`TranscriptItem.image`）已解决「图怎么进模型」；TUI 缺的是「图怎么上屏」—— 中间缺一个**纯 token 模型**（`[Image #N]` 原子单位：prompt 里永远无 base64、无路径，只有 token；caret 永不停留其内；退格/删除整枚移除），显示层只消费 token + 附件元数据。
2. **几何归宿主**：dsh-TUI 的 sidePanel 几何（`dimensions` + seam + PanelBar + ≥93 列才分栏）与本仓 `nt_surface`「宿主拥有几何」同律 ⇒ 所有分栏/预览卡/编辑器尺寸先有**纯几何函数**（可单测），再进 `nt_tui_app` 排版，组件不得自带 height/padding。
3. **预算先行**：图片四预算（探针/缩略图/预览/画廊）在写渲染器前先落**纯常量 + 纯判定表**（G1 新门自证：每表配 `--selftest` 双态 + 变异证据），否则「报 PASS 却结构上不可能失败」重演。

---

## 3. 完整任务表

### F — 前端 UI 设计（主题/计量/卡片/Markdown/launchpad/通知/i18n）

| # | 任务 | 状态 | 落点（`nt_` 前缀） | 消费者 R-P79 | 验收 | 备注 |
|---|---|---|---|---|---|---|
| F1 | 主题系扩展：2 系 + auto + `ENV > json > OSC11 > dark` + 自定义 JSON（base+colors 部分覆写）+ 运行时注册缝 | ❓ PROPOSED（大） | 强化 `nt_tui_theme`（先加 `nt_neocode_theme` 纯规则：precedence 解析 + 文件校验 fail-soft） | `neocode theme` 子命令 + `/theme` picker | `cargo test -p nt-neocode-rules theme` + 真机 OSC11 回退验 | 先做 precedence + 校验两张纯表；70 色键映射分批，不一次全上 |
| F2 | 语义色键映射（accent/activity/permission/promptBorder/toolDot*/toolCard/diff*/syntax*/contextBar×5/ignition/cursor/selection…）到既有 `active/meta/status/dim/cursor/selected/demand` | ❓ PROPOSED | `nt_neocode_theme` 映射表（纯） | `nt_tui_theme` 消费 | 单测锁 `Yellow=进行中/选中`、`Cyan=元信息/状态行` 同色事实不漂移 | 照搬色值不改行为，已被测试钉住的分支不动 |
| F3 | ctx 条五段（system/prompt/assistant/thinking/tools，largest-remainder） | ✅ DONE（lib） | `nt_neocode_status::context_bar` | `cmd_status --live` + TUI 底栏（待接） | 既有单测绿 | 剩 TUI 底栏接线（L 系） |
| F4 | TPS 表（1/8 块 + min/max sparkline + 语义色） | ✅ DONE（lib） | `nt_neocode_status::tps_*` | 同上 | 既有单测绿 | 同上 |
| F5 | 工具卡（terminal/diff/read/search/web + thinking/compact 摘要，单击展开/折叠，hover 高亮头） | ▶️ TODO | 新 `nt_neocode_toolcard`（纯：kind→边色/标题/折叠态）→ `nt_tui_app` 渲染 | `run_tui_session` 实录区 | 单测 5 kind + 真机 click 展开 | 先纯模型，后渲染；`callId` 绑定（migrate 同律），禁按数组位置猜 |
| F6 | 流式 Markdown（fenced/headers/lists/quotes/rules/tables/links/bold/inline code 着色；纯散文原样透传；wrapText LRU 后续） | ▶️ TODO | 新 `nt_neocode_markdown`（纯：事件→span 模型，零 crossterm 依赖） | 同上 | 合成夹具含 CJK 宽表 + 代码块 | 不自研 markdown 解析器：只做**终端投影**（输入是已分块事件） |
| F7 | Mermaid 围栏 → Unicode 图真渲染（文本 tier） | ✅ DONE（2026-10-19） | `nt_text_transform`（`parse_mermaid`／`render_mermaid_ascii`）→ `nt_tui_app`（围栏缓冲＋块替换＋回退＋滚动锚）；原计划 `nt_neocode_markdown` 分支未走 | `run_tui_session` 实录区（v2） | fence 检出→真渲染；失败回退原文不谎画；探针 6/6 红＋V 链 5/5 绿 | 提交 `db9cc5b80`＋`5a65365bc` |
| F8 | LaTeX `$…$/$$…$$` → Unicode 文本真渲染（文本 tier；含行内 `$…$` 切分） | ✅ DONE（2026-10-19） | `nt_text_transform`（`render_latex_ascii`／`render_latex_inline` fail-closed 子集）→ `nt_neocode_markdown`（`split_inline` 切 `InlinePart::Math`）→ `nt_tui_app`（FenceKind 泛化＋md_line Math 臂）；占位 `latex_placeholder`／`mermaid_placeholder` 退役 | `run_tui_session` 实录区（v2） | fence/行内检出→真渲染；失败回退原文不谎画；探针 6/6 红＋V 链 3/3 绿（R3 他窗 WIP 1 failed 已取证非本批） | 提交 `b72b45d96`＋`139b334c6`；`mathRendering:image`（像素排版）仍 P2 需 I3 探针 |
| F9 | Launchpad（真输入框 + param 行 model·effort·mode·permission + entry 行 + tips 轮转 + corner plates；窄端整块丢弃；overlay 干净切口） | ▶️ TODO | 新 `nt_neocode_launchpad`（纯状态机：焦点环/截断规则/条件槽优先级）→ bin 首屏 | `neocode run` 首屏（`--no-launchpad` 回退直进 chat） | 单测：param 尾段丢弃序 permission→mode→effort→model + permission 永不截断 | 本体最大的 P1；先纯状态机 + 单测，渲染第二步 |
| F10 | 首次向导 4 步（key/语言主题/模型工作区/快捷键，`/setup` 可重跑，Esc 跳过不记录） | ❓ PROPOSED | 同上扩展 | 同上 | 跳过语义单测 | P2 |
| F11 | 任务完成通知（OSC777/9 + BEL + `taskNotifications: unfocused/always/off` + 200 字去 Markdown 预览 + 2048B 预算按 grapheme 保整） | ▶️ TODO（lib ✅，接线缺） | `nt_neocode_notify`（✅）→ TUI settle 点调用 | `drive_with_sink Finished` | 无队列跟随/无目标时才发；replay/取消/失败不发 | tmux 需 `allow-passthrough/focus-events` 文档注记 |
| F12 | 中英双语 + `/lang`（`DSH_TUI_LANG` 常胜） | ▶️ TODO | 复用 neobot `nt_i18n`（若口径合）否则 `nt_neocode` 内小表 | 全 TUI 字符串 | 切换即时生效 + 持久 | 先盘 `nt_i18n` 口径，合不上就小表起步 |

### L — 布局交互（会话管理/rewind/btw/trajectory/分栏/编辑器/投递/补全/鼠标/双模/光标/改键）

| # | 任务 | 状态 | 落点 | 消费者 | 验收 | 备注 |
|---|---|---|---|---|---|---|
| L1 | 统一会话管理屏（一屏一选择模型：workspace rail + sessions + live 状态 + 过滤 + ★pin + source strip 他 agent 页签按需读；`held by pid` 红行不可点；2s occupancy tick） | ▶️ TODO | 新 `nt_neocode_sessions`（纯：目录/过滤/pin/源页签）复用 `plan_batch` 确定性 id（`/migrate` 同 id） | `neocode resume/home/bg` + `←` 空输入 | 单测：过滤/最近优先/手动选择刷新保持/`Unknown directory` 组 | DSH 背景化 vs Claude/Codex 只看不搬：我方先做「park 本进程会话」最小语义（L2 联动） |
| L2 | 后台会话（park 不结束、在飞续跑、底栏 `← N agents`、审批标 needs input + 会话名） | ❓ PROPOSED | `nt_tui_app` drive 改造（大） | 同上 | park 后切回续跑单测（mock engine） | P2；退出即停（与上游同约束，如实声明） |
| L3 | Rewind（空编辑双击 Esc → 用户消息列 → 定转折起点 → fork 分支 → 界前回放 → 原消息回编） | ▶️ TODO（边界预览 ✅） | `gate::preview_rewind/rewind_boundary`（✅）+ 会话 fork 执行（缺） | `/rewind` | 不可越首条；运行中先取消（30s 上限）；分支记 `parentSession` 无 `origin` | 先接 DSH 式 fork；插件式 `tui/rewind-prompt` 干预 P2 |
| L4 | `/btw` 旁问（复用上下文、单次无工具调用、不写日志、不计 token、不打断 streaming、`c` 复制、再触发打断上次） | ▶️ TODO（分发+arm ✅，TUI 行为待验） | 既有 arm → TUI 浮层 | `/btw` | 面板内 `↑↓` 滚/`Space Enter Esc` 关 | 总表 E7 的尾巴 |
| L5 | Trajectory 场景（`/trace`/Ctrl+T：timeline/hotspot 双视图、`[]` 失败跳、`{}` 转跳、查询前缀 `tool: kind: turn: err: run: >10s tok>1k` AND、`m` 投影三模、`t` 热点排序、`Enter` 展开） | ▶️ TODO（lib ✅，场景缺） | `nt_neocode_trace_query/trajectory`（✅）→ 全屏场景 | `/trace` | 空进空出；长会话 O(可见窗) | 总表 E9 的本体；先时间线后查询（已裁决） |
| L6 | Side panel（Ctrl+B 三态 + Alt+Z 缩放；**≥93 列才分栏**，窄端/行内键无操作；几何宿主拥有；拖拽 divider 改宽；8 面板默认全开 + header 符号 + hover 名） | ▶️ TODO | 新 `nt_neocode_sidepanel`（纯几何：宽/缝/最小 chat 宽/缩放）→ `nt_tui_app` 分栏 | Ctrl+B / Alt+Z | 92 列不分栏单测 + 拖拽改宽 | 与 `nt_surface::SurfaceKind::Sidebar` 对齐：面板内容走装配，几何走本表 |
| L7 | Timeline rail（每 turn 可点；timeline/scrollbar/隐藏 gutter 三态） | ❓ PROPOSED | 并入 L5（同一场景） | 同上 | 点击 = 跳转（键盘 Enter 同路） | 不单独排期 |
| L8 | 全屏草稿编辑器（Ctrl+Shift+E / `⛶`：共享 caret/selection/fold/vim、行号 gutter、行列统计、Enter 换行不误发、Ctrl+Enter 发送、Esc 先清选再收起、Tab 4 空格、滚轮自由浏览 + caret 动回跟） | ▶️ TODO | 扩展 `nt_dialogue_tui` 状态机（`NtTuiState` 加编辑器视口）或新 `nt_neocode_editor` 纯视口 | 同键 | gutter 宽几何修正单测 | 与折叠块互斥语义（展开即 unfold，收起不重 fold）照抄 |
| L9 | Vim 模式（`/vim` 会话级；INSERT/NORMAL 徽；`hjkl0^$wb xX d+ u iIaA oO /`；Esc 归 vim；NORMAL 下 Ctrl+C/dd 清稿） | ✅（2026-10-19 收口：机＋v1/v2 门＋搜索条） | `nt_neocode_vim` 纯机（✅ `fd5d12920`）→ v1 门/徽（✅ `30f179421`）→ v2 路由＋`app_key` 前置门（✅ `0b6f469e7`）→ 搜索条 v2.1（✅ `e402616f3`） | `/vim` | vim 滤测 17/17（v1 15＋v2 2）；变异 P37/P38a/P38b/P39＋B-M1～B-M3 全红 | 总表 E13；`apply_key` 冲突实证化解（前置门置于模态臂后、Esc 钟前）；`/` 搜索条 ✅（`e402616f3`）；L8 编辑器共用待做 |
| L10 | Pickers（`/model` provider tabs + Recently used 置顶去重 + `↑↓` 选 + `←→` effort + Enter 生效/Esc 弃；`/preset` 空会话就地换；`/permission` 注册表序；`/effort`；`/kernel` DSH/Claude/Codex 重启切换） | ▶️ TODO（半） | `NtPicker`（✅ 模糊过滤）+ `nt_neocode_keymap/permission`（✅）→ tabs/effort 状态机（缺） | F2/Alt+P/`/model` | 运行中拒绝切换；park 保持选择；无请求的选择只存全局默认 | 多 backend 内核 picker 需 provider 抽象先行（E10 联动，P2） |
| L11 | 投递语义（运行中 Enter=steer 下步边界、Tab=排队、Ctrl+Enter=打断即发；命令永远是命令；held 队列选择器 + Alt+Up 取回 + 空回 exactly-once + Ctrl+C 保队列） | ▶️ TODO（lib ✅，TUI 接线缺） | `gate/held/esc`（✅）→ 主循环门 | 主输入环 | 二次 take 空；draft 与 held 永不打包 | 上游最硬判据，已有变异探针背书 |
| L12 | Esc/Ctrl+C/D 阶梯 + `?` 帮助 + PgUp/Dn 分页 + Shift+Up 消息选择 | ▶️ TODO（lib ✅，覆盖层缺） | `esc`（✅ 11 级）→ 覆盖层栈 | 全局键 | help 内 `↑↓ PgUpDn HomeEnd` + Esc 关 | 全屏 mouse 选择优先清选不复制（L15 联动） |
| L13 | `@` 补全（任意位触发、fuzzy（前缀/边界/短径加权）、路径形只读该目录、目录可深入、Esc 只关当前 token、异步刷新保选中；文本贴文本、图走附件） | ▶️ TODO | 新 `nt_neocode_complete`（纯：query 分类 + 排序）+ neobot workspace/store 文件源 | 输入环 | `@ment` 命中深径单测 | 与 `read_image` 落点区分：`@图` 进附件管线，不进 `read_file` 文本路 |
| L14 | `/settings` 自存编辑器 + `/workspace`（resume/rename/open，file:// 本地，余下 URI 归插件） + `/channel` | ❓ PROPOSED（分） | settings：`nt_neocode_config`（✅ TOML 读写+原子）→ 编辑器（缺）；workspace：复用 neobot workspace（ jail 同律） | `/settings /workspace` | 自存即时生效；坏文件修（既有 roundtrip ✅） | `/channel` Claude 专属 → ⛔ 不吸（无对应账号体系，总表 N 系已裁） |
| L15 | 全屏鼠标（wheel 按位路由 ±3 行、trajectory ±3/±1、拖选复制留选 + `Copied N`、双/三击词/行、点卡/点行/点输入框放 caret（CJK 对齐）、点图开预览、Shift+click 扩展、Ctrl+C=OSC52 复制留选、scrollbar 拖 scrub vs 修饰拖选文） | ▶️ TODO | 新 `nt_neocode_mouse`（纯：事件→意图路由）+ SGR 不完整报表 hold（1s/64B，**新缺口**）→ crossterm 事件环 | 全屏环 | 越界不滚背后 overlay；输入框可见行才映射（无边缘自滚如实声明） | input 已有 CSI/回复门；SGR mouse hold 是本表唯一新增协议分支 |
| L16 | 行内/全屏双模 + 窄端合同（行内滚动/选择归终端；全屏 TUI 接管 + OSC52 + 退出还原；pickers 短端先藏描述/邻行/effort 行） | ▶️ TODO | `neocode run --line/--tui` 裁决（✅ 既有）+ 各场景最小行列单测 | 同上 | ConPTY/窄宽真机表（上游 L4 也未做，如实列） | 改输入/滚动/鼠标/光标/resize/cleanup 必双模验 |
| L17 | 原生光标（`useDeclaredCursor` + 移动保可见 + `hideOnIdle` 500ms + 形状闪烁归终端；静态渲染主题漆回退） | ❓ PROPOSED | 调研（crossterm 无声明式 cursor API；先探针后定） | 输入框/picker/会话管理 | 行动前先出探针报告，不直接排期 | P2；无障碍模式保留可见锚点 |
| L18 | 改键（paste/历史/外编/Ctrl+O/T/P/R/L、侧栏 Ctrl+B/Alt+Z、subagent 面板、show-all、todo 折叠；固定编辑键不可撞；`shortcuts.<action>` 可 pin；即时生效） | ▶️ TODO（lib ✅，持久缺） | `nt_neocode_keymap`（✅ 三拒：固定键/重复/形状）→ `nt_neocode_config` 持久（缺） | `/settings → Shortcuts` | 冲突拒绝单测（✅ 既有） | E8 bin 接线（总表 E8 尾巴）在此收口 |

### I — 图片渲染（探针/暂存/缩略图/预览/预算/画廊 + neobot 读路接线）

| # | 任务 | 状态 | 落点 | 消费者 | 验收 | 备注 |
|---|---|---|---|---|---|---|
| I1 | 能力探针（Kitty 图形 / Sixel / 元数据回退三分；终端 cell 几何实测或保守默认；multiplexer/无障碍/行内一律回退） | ▶️ TODO | 新 `nt_neocode_img_probe`（纯判定表 + env/terminfo 证据；I/O 限 bin） | 渲染分支开关 | 无图形终端永不发像素序列单测 | 先纯表，后接 `Kitty probe` 真机 |
| I2 | 暂存 token（`[Image #N]` 原子单位：caret 永不停留内、←→ 步过、Backspace/Del/Ctrl+W 整枚移除、选中边沿吞整枚、主题 accent 染 + caret 首位整枚反白、点 token 放 caret 首 + 开预览、caret  peek 自开自关；prompt 永无 base64；粘贴折叠 chip；drop 经 OSC8 `file://` 还原 + fail-closed；Ghostty PTY 单图才 stage） | ▶️ TODO | 新 `nt_neocode_img_stage`（纯 token 机；平台剪贴板读/文件 stage 留 bin） | 输入环 + 粘贴/拖放 | 越 128 枚驱逐变 stale 占位（三处告警：点/提交/当命令参） | 与 `nt_vision` 对偶：那边管「进模型」，这边管「上屏」 |
| I3 | 缩略图（fullscreen + 探针 ok 才解码；定比有界；同布局文本占位；仅可见附件解码；Sixel 滚动作可见裁剪（不压全图、不盖 prompt）；开预览收回缩略图、关后缓存恢复；无关文本更新不重传；并发/队列/字节有界，溢出回退文本） | ▶️ TODO | `nt_tui_app` 实录区（I1 开关 + I5 预算） | 会话转录 + 工具结果图块 | 滚动不撕裂（mock 帧验） | dsh-TUI 性能 9 条中可移植的只有本条 + I5（差分输出/virtualization 在 ratatui 侧另议，禁当判据抄数） |
| I4 | 预览卡（居中 ~95% 保比；卡外对话 fade（显色混半/无色 faint）；标题 `Image #N — format·WxH·size·name`（小图不挤名、超宽中省）；底行源径（头尾留中省）；Open original 调系统 viewer（私 tmp 导出）；←/→ 切图不回绕 + 计数；Fit/100%/200/400/800%；拖/轮/方向键 pan；cell 实测才有真像素；会话切/阻塞 dialog 关预览；Esc/点外关 + 底层恢复） | ▶️ TODO | 同上（预览层） | 点 token/缩略图 | 纯文本手打 `[Image #N]` 无附件能力 = 普通文本（关键反例单测） | Esc/Ctrl+C/Enter 关预览时**其他键不透传**（照抄） |
| I5 | 像素/内存预算（预览 2048 边 + ≤2,097,152px；缩略解码 384；插件图 1024/4MiB；帧 16MiB；Sixel 输出 4MiB；单检视编码原图 ≤64MiB + 64MP 输入上限 + 无全尺寸 RGBA 缓存；Sixel 256 色量化注记；裁剪先于最近邻 zoom；pan 突发合并 + 弃 stale） | ▶️ TODO | `nt_neocode_img_stage` 常量 + 纯 `fit()`（保比 letterbox + 降采样） | I3/I4 | 超预算只缩视口不拉伸原像素单测 | G1 自证：去预算恒红（新门必须先证会失败） |
| I6 | 画廊（转录按消息序、草稿按 token 序、永不预取未访图、caret-peek 点导航升级 modal 不改稿、stale job 取消） | ❓ PROPOSED | 并入 I4（同预览层） | 同上 | 不单独排期 | P2 |
| I7 | neobot 读路 → TUI 显示接线（`nt_vision::load_image` 魔数+4MiB → `ImagePart` → `TranscriptItem.image`（Tool）→ I2 token（元数据上屏，base64 永不进 prompt）→ I3/I4；`vision_capable=false` 引擎诚实失败透传到 UI 文案） | ▶️ TODO | 显示侧新代码（读侧 ✅ 不动） | 用户发图 / `read_image` 命中 / 助手工具结果图 | 假图（zip 套 png 壳）拒文案带 `describe_unknown` | 读路三硬律（认魔数/jail/看不见就说）原样保留 |
| I8 | Qwen-MM（`nt_qwen_mm`）与 HMR 回归（工具 `image` 块不塞返回串防炸上下文） | ❓ PROPOSED | 先读 `nt_qwen_mm.rs` 现状再定 | 待定 | 不读码不定案 | P2 |

### W — neobot 接线（R-P79 生产消费者，跨窗文件只读不抢）

| # | 任务 | 状态 | 落点 | 验收 | 备注 |
|---|---|---|---|---|---|
| W1 | `vision_capable=true` 路打通（HttpEngine 已升级 content 数组；补 TUI 预览消费者 + e2e：发图→token→缩略图→预览→进模型） | ▶️ TODO | 显示侧（I 系） | 真机（图形终端）+ 文本回退双验 | Echo/CLI 保持 false（拿不准就说拿不准纪律不碰） |
| W2 | 侧栏 image viewer → TUI 图行（`viewer_for` id=image 只读；扩展名仅做初筛，真种走魔数） | ▶️ TODO | I2/I3 | `logo.PNG` 命中单测（✅ 既有）+ 上屏验 | 扩展名 vs 魔数职责分离不混 |
| W3 | `TabRegistry::register` 生产接线（`nt_surface` finding #1：现全仓生产调用方为零） | ▶️ TODO | `nt_surface::assemble` 启动期 | 页面出现 + 拒绝可见（`SurfaceRejection` 带判据出处） | 在 W4 之前（注册表先有人调） |
| W4 | `nt_plugins::init` 生产接线（finding #2：`data_dir/plugins/*.json` 加载无人调） | ▶️ TODO | 同上 | 同上 + 错误隔离（单条失败标 failed 不拦其余） | 跨窗文件：动手前 `find -mmin -30` + 只读复核，他窗在动即停 |
| W5 | `neobot:panel` 消费（finding #3：534 行版本不变量界面零像素）或显式落「不做」 | ❓ PROPOSED | 待定（先定高危清单，SMELT B3 同律） | 界面可见或书面不做 | 不做也要落字，避免后人重挖 |
| W6 | 会话目录 → L1 管理屏（`nt_store_convos/messages` + last-used + pins 文件；标题优先级：log title → ledger → 首消息 → 未命名） | ▶️ TODO | `nt_neocode_sessions` 数据源 | 快照首漆 + 后台更新保手动选择 | 他 agent 页签复用 `plan_batch` 同 id（双入口同会话） |
| W7 | 账本/配额 → 状态栏（`CostTracker::status_line` ✅；neobot ledger/quota JSON 他窗在途） | ⛔ 不碰（只读） | — | — | 他窗工作未稳前只消费 L0 单例，不读在途 JSON |
| W8 | 审批/权限 parity（opencode 账遗留：plan 只读例外口、ask-bash 默认问翻转、Ask 三态 once/always/reject） | ❓ 待用户拍板 | 跨 `neobot gate + neocode can_act`（需设计写位） | 用户签字后才排期 | 顺序锁：Ask 先存在 → 再翻默认 → 再接 headless ask→deny（`ABSORPTION-OPENCODE §5`） |

### CC — Claude Code 增量（2026-10-15，公开文档形状；本体 proprietary，零逐字复制）

> 取源：`code.claude.com/docs/en/hooks`（hooks reference，全量事件表 + 5 handler 类型 + matcher/`if` 判定表）＋ `/en/skills`（SKILL.md + 20 前置字段 + 7 落点 + 消解表 + bundled `/doctor /verify /run`）＋ `/en/permissions`（6 模式 + deny>ask>allow + Bash/Read/Edit/WebFetch 专节）。既有 N1（10 事件 + matcher 三分支 + `if` + Silent + dedup，`nt_neocode_hooks.rs:1-80` ✅）是本节的前置子集，下表只收**增量**，不重复 N1。
>
> 审计 2026-10-15：H2/H3/H4/H5/H6/H10 ✅ DONE（lib，落账见 `EXEC-PLAN-NEOCODE-FUSION-2026-10-15.md` §5）；H9 仅①落地（D3 两级求值），②–⑥ open；H7/H8 文档级（随 N3/N4 落码，不硬塞）。下表其余 ▶️ TODO 有效，冲突以落账为准。

| # | 上游机制（CODE-ENFORCED 锚点） | 状态 | 落点（`nt_` 前缀） | 验收 |
|---|---|---|---|---|
| CC-H2 | 事件 10→33（计划初稿写 30 系笔误，审计校准；全数断言 `event_count_is_33` 在位） | ✅ DONE（lib） | `nt_neocode_hooks::HookEvent` + matcher 字段表 | 未知事件 `parse→None`＋`CwdChanged` 忽略＋33 全数 |
| CC-H3 | 5 handler 型：command（exec/args 式 vs shell 式）/http（POST + `allowedEnvVars` 头插值）/mcp_tool（`${tool_input.*}` 代入；SessionStart-at-launch 跳过）/prompt（单轮模型裁决）/agent（可调工具验条件，实验态）＋逐事件 timeout 缺省（600/30/60；UserPromptSubmit 30；MessageDisplay 10；SessionEnd 共享 1.5s）＋`async/asyncRewake`＋`onFailure: continue/block`＋`once`（仅 skill frontmatter） | ▶️ TODO | 新 `nt_neocode_hook_run`（纯数据：类型枚举 + 超时表 + 生效域） | 执行面零代码（不派生进程）；超时表单测 |
| CC-H4 | matcher 精度：`,` 亦作列表分隔（含包围空白）；`FileChanged/StopFailure` 窄集（仅 `\|` 分隔，`-`/空格/逗号走正则）；MCP 工具 `mcp__<server>__<tool>`（`.*` 必需，裸前缀永不中）＋插件域 `mcp__plugin_<plugin>_<server>__*`；逐事件 matcher 对象表（工具名/会话起因/通知型/压缩触发/目标模型正名…） | ▶️ TODO | 强化 `Matcher::classify` + `match_mcp_scoped` | `mcp__memory` 零命中专测；`Edit\|Write` 与 `Edit, Write` 等价专测 |
| CC-H5 | `if` 单规则（无 `&&`/`\|\|`/列表，多条件拆 handler）＋Bash 形态表（首部 `VAR=` 剥离、`&&` 逐子命令、`$()`/反引号内亦查、不可判定时**照跑**——`if` 是尽力过滤，硬边界归权限系）＋目录深律（allow `Edit(src/**)` 仅 cwd、`**/src/**` 才跨深；deny/ask 单段同形跨深） | ▶️ TODO | 强化 `IfRule::matches` | `FOO=bar git push` 命中 / `npm test && git push` 逐段 / `echo $(date)` 配 `git push *` 照跑三专测 |
| CC-H6 | skill 前置 20 字段 + 可移植子集（Agent Skills 开放标准仅 6 字段：`name/description/license/compatibility/metadata/allowed-tools`）＋消解表（enterprise＞personal＞project；个人替 bundled 但**替不掉别名**；project-root vs nested 并存（目录限定调用）；plugin 命名空间；skill 胜 `.claude/commands/` 同名；大小写/空白/不可见字符归一）＋`disable-model-invocation/user-invocable/paths/context:fork/background`＋`allowed/disallowed-tools` 当轮有效 | ▶️ TODO | 新 `nt_neocode_skill`（纯消解表；解析侧复用 neobot `nt_skills.rs:51-94` 的 frontmatter 双形状，不重写解析器） | N2 PROPOSED 在此收口为纯表；归一冲突专测 |
| CC-H7 | bundled `/doctor` 四区（安装健康/扩展vs上下文成本/CLAUDE.md 审计/权限预批）＋`claude doctor` 免会话诊断＋`/doctor prompt-audit` 指令审计 | ▶️ TODO | 喂入 N3 doctor 深化（清单行，不建模块） | 逐区一单测（只断言清单存在 + 顺序） |
| CC-H8 | `/verify + /run + /run-skill-generator` 食谱闭环（跑通一次→记录 what-worked→提交成 skill→后 runs 照食谱；仅当 steering 跑偏才改文件；pre-commit `verify/simplify` 门三条件：位置×可唤×`includeGitInstructions` 未关） | ▶️ TODO | 喂入 N4 落点设计（食谱格式：install/env/launch 三段 + 触发重录条件） | 格式 fixture roundtrip |
| CC-H9 | 权限 parity 六步（顺序锁定）：① 求值序 deny＞ask＞allow（专度不改序）＋裸工具名 deny 即移出上下文（`EndConversation` 除外）；② Bash（compound 切分/白名单 wrapper 剥离/exec-wrapper 与 `find -exec/-delete` 须精确匹配/只读集 + 7 提示态/tee 与重定向目标按 Edit/Read 复查）；③ Read/Edit（gitignore 四锚＋源定锚＋allow-cwd-only/deny-跨深＋`!` 同源 carve-out 两限制＋symlink 双径＋网络径 UNC/`/net` 独立提示）；④ WebFetch（`domain:` 通配 + allow/d 沙箱名单差）；⑤ 6 模式（default/acceptEdits/plan/auto/dontAsk/bypass＋双 `disable*` 熔断）对我方 Preset 三档的差（auto 分类器/dontAsk/bypass 需用户拍板，见 W8）；⑥ 答复附言（Tab 留言）＋ `/permissions` turn 内即时生效 | ▶️ TODO（①②③④纯规则先行；⑤后半待拍板） | 强化 `nt_neocode_permission`（`can_act` 求值序 + Bash 形态 + 路径锚表；模式枚举扩展与 W8 联动） | 每步一专测；Bash `git -C . push` 绕过 `git push *` 反例单测（词法≠安全边界注记） |
| CC-H10 | 信任 + 托管（project skill/subagent frontmatter hooks 须 workspace 信任后才跑；`allowManagedHooksOnly` 熔断用户/项目/插件 hooks；`SessionEnd` 1.5s 预算；`SessionStart`-at-launch 跳过 mcp_tool 并记 debug） | ▶️ TODO | 新 `nt_neocode_hook_policy`（纯策略表）或并入 CC-H3 | 信任前零执行专测 |

### CX — Codex CLI 增量（2026-10-15，`openai/codex` Apache-2.0，129k★；Rust `codex-rs` + TS CLI）

> 我方基线：E5 `Preset::{Standard,Plan,FullAccess}`（workspace-write 问询语义 ✅，`nt_neocode_permission.rs:33-80`）＋总表 Codex 四行收敛（sandbox/approval/exec/skills）。下表只收**矩阵级增量**。
>
> 审计 2026-10-15：X1/X3 ✅ DONE（lib，落账见 `EXEC-PLAN-NEOCODE-FUSION-2026-10-15.md` §5）；X5 注记即交付；X2/X4 open。下表其余 ▶️ TODO 有效，冲突以落账为准。

| # | 上游机制（锚点） | 状态 | 落点 | 验收 |
|---|---|---|---|---|
| CX-X1 | 沙箱×审批矩阵：`read-only/workspace-write/danger-full-access` × `untrusted/on-request/on-failure/never`；Auto 预设 = workspace-write + on-request（读+改+跑在工作区内自动，越界/联网才问）；`[sandbox_workspace_write] network_access` 独立钮；writable roots 另配；granular `approval_policy={sandbox_approval,rules,mcp_elicitations,request_permissions,skill_approval}`；`approvals_reviewer=auto_review` 代审；trust 定审批不定沙箱；`/permissions` 会话内切换；`-s/-a` 短旗；`on-failure` 档 | ▶️ TODO | 扩展 `nt_neocode_permission`（新 `Sandbox/ApprovalPolicy` 纯枚举 + 预设组合表 + `-s/-a` 映射；bash 默认问翻转仍锁 W8 用户拍板） | 组合表全覆盖单测；`never+danger-full-access` 显式高亮（隔离实验专用注记） |
| CX-X2 | 非交互 `codex exec --sandbox workspace-write`（headless 下 ask→deny） | ▶️ TODO | `neocode exec` 透传 `--sandbox`（文档 + 单测断言透传串） | 与 E3 委派测试同律 |
| CX-X3 | `allow_managed_hooks_only`（仅 `requirements.toml` 生效，`config.toml` 同名不算） | ▶️ TODO | `nt_neocode_config` 一谓词（纯） | 放错文件即不生效专测 |
| CX-X4 | 安全组合表（plan/review→read-only+untrusted；实现→workspace-write+on-request；CI→workspace-write+never；隔离实验→danger+never）＋`allow_login_shell=false` 加固 | ▶️ TODO | 文档表 + 预设组合复用 CX-X1 | 组合即引，不另建模块 |
| CX-X5 | Landlock 级强制 vs 我方纯词法 `path_in_workspace`：词法检查**不是安全边界**（与 CC-H9 Bash 规则同律）—— OS 沙箱才是真边界 | ⛔ 不建模块（架构注记） | 本行即注记；真沙箱待 LXC/Landlock 运行时立项 | 防"词法过了=安全"的假信号 |

### G — 门与纪律（每任务附带，不单独立项）

- **G1 新门自证**：每个新增纯模块配 `--selftest` 双态夹具 + 变异证据（去守卫必红），沿用 2026-10-12「摘掉被拦的接线仍 PASS 即无效门」规。
- **G2 不建第三渲染器**：一切像素经 `nt_tui_app` + `nt_term_viz` + `nt_tui_theme`；`check-layer-deps.sh --strict` 棘轮不新增；新模块名一律 `nt_` 前缀；生产代码 `#![forbid(unsafe_code)]` + 无 `unwrap/expect/panic!`。
- **G3 R-P79 同 session 接生产**：每个 ▶️ TODO 必须在同一 session 写到生产消费者（上表「消费者」列）；只建模不接线 = 未完成。
- **G4 共享树纪律**：动他窗文件前 `find -mmin -10` + `git diff` 确认无 WIP；提交 `git commit --only <己文件>` + 事后 `git log -S` 自查归属；变异探针不隔夜。

---

## 4. 执行序（P0 纯规则 → P1 TUI 接线 → P2 架构决策）

- **P0（零 TUI 依赖，随时可做）**：I1 探针表 → I2 token 机 + I5 预算 → L1 目录/过滤/pin → L6 纯几何 → F5 卡模型 → F6 markdown 投影 → L13 补全分类 → L15 SGR-hold（input 扩展，变异探针先行）→ CC-H2 事件表/H4 matcher/H5 `if`/H6 消解表/H10 策略表 → CX-X1 矩阵/X3 托管谓词。
- **P1（需树绿 + TTY 真机）**：L6 分栏 → I3/I4 上屏 → F5/F6 渲染 → L8 编辑器 → L11 投递接线 → L3 fork 执行 → L4/L12 浮层 → F9 launchpad（纯机先行，渲染压后）→ L10 tabs/effort → L16 双模窄端表 → F11 settle 调用 → L14 settings 编辑器。
- **P2（另行排期）**：L2 后台会话、L9 vim、L17 原生光标、F7/F8 图表公式图、F10 向导、I6 画廊、I8 Qwen-MM、W5 取舍、W8 用户拍板、L10 多 backend 内核 picker（需 provider 抽象）、Codex app-server 深挖（总表已裁）。

下一窗口第一动作（按序，不跳步）：`cargo check -p neotrix --bin neocode` 绿 → P0 依序取顶（I1→I2/I5→L1→L6 几何）；红 → 读错误归属，他窗即停只报不碰。

---

## 5. 许可与红线（NTS-B10.4 真伪唯一硬停）

- dsh-TUI **MIT**：可取机制，仍零逐字复制（本篇形状全部重写 + 合成夹具重取证）。
- grok-bot **无许可**：12 条概念仅列清单（`ABSORPTION-UI-INTERACTION §束C`），⛔ 一个字节不取。
- OpenMausBot **Apache-2.0**：`enterprise/`（source-available）与 noVNC（MPL-2.0）⛔ 豁免区不碰；设计令牌结论沿用旧账。
- Claude Code 本体 proprietary：只用过公开 hooks/skills 文档形状（总表 N 系），⛔ `/channel` 中继账号体系不吸。
- Codex CLI **Apache-2.0**：可取实现，仍零逐字复制（重写 + 合成夹具重取证；真用逐字段落时补 NOTICE 署名）。

## 6. 诚实未闭合

- dsh-TUI 后续 interaction 913 行中「剩余 ~240 行」（命令全表/用户指南 §2.8/§5 长行折叠细则）本轮只读到鼠标段；余量待下一吸收窗按 URL-only 续取。
- 上游 L4 自述「未手动验真 TTY（inline/fullscreen/窄宽/ConPTY）」⇒ 本篇所有「真机验」均为我方义务，不继承其 CI 绿为证据。
- `frontend/src/**` 与 `neobot-ui/src/**` 在本检出**不存在**（`nt_sidebar/panel` 头注引用的前端树是归档/外部树）⇒ W3–W5 的「界面可见」验收以 `neocode` TUI 为准，不以缺席的前端为准。
- CC/CX 全系取自**公开文档**（Claude hooks/skills/permissions 三页 + Codex 仓库页/config 生命周期/Rust-core README  stub + 社区沉淀的 sandbox×approval 矩阵；`developers.openai.com` 匿名 403 未取得，矩阵以仓库侧 + 社区交叉印证为准，如实记录）⇒ 执行面（hook 派生/MCP 传输/沙箱强制）一律不在本表建模块。
- neobot `nt_skills.rs:51-94` 已有 frontmatter 双形状解析（name/description + `# 标题` 回落 + jail 拒）⇒ CC-H6 只建消解表，**不重写解析器**。
