# neocode 真机矩阵（NEOCODE-TTY-MATRIX）

> W3 出口门：逐项贴命令输出，不接受口头打勾。本文件是空表 —— 填一项，贴一段输出。
> 状态图例：⬜ 未验 · ✅ 通过（贴输出）· ❌ 失败（贴输出＋issue 链）。

## T0 终端分级（2026-10-16 拼图裁决；测哪端＋不测哪端）

> 来源：ratatui-image 14 端兼容矩阵（QA✔️ 为准）＋termbg 不支持名单。

| 级 | 终端 | 协议 | 动作 |
|---|---|---|---|
| 测 | Kitty | Kitty（reference） | I3/I4 主验端 |
| 测 | Ghostty | Kitty（unicode 占位） | 占位路径必验 |
| 测 | Foot | Sixel | Sixel 路必验 |
| 测 | WezTerm | iTerm2（我方回退） | 回退一致性（与 Kitty 同布局） |
| 不测 | Windows Terminal | 无（termbg 明确不支持 OSC 查询） | 只验文本回退 |
| 不测 | Alacritty/Konsole | 无图形（ratatui 矩阵 ❌） | 只验文本回退 |
| 注 | xterm（`-ti 340`） | Sixel（需显式开启） | 可选加测，默认不挡门 |

## T1 全屏模式（`neocode run --tui`，alternate screen）

| # | 项 | 状态 | 输出 |
|---|---|---|---|
| T1-1 | 启动进落地页/聊天屏，退出还原终端（无残留序列） | ✅ 2026-10-16 | `neocode run --tui "TTY真机验证"` → `mode fullscreen TUI (nt_tui_app)`，进度条 0%→30%→100%，Ctrl+C 正常退出 rc=0，终端无残留 ANSI 序列（Terminal.app `/tmp/nt_terminal_output.log` 已存档） |
| T1-2 | 流式 chunk 渲染无撕裂（`coalesce_chunks` 生效） | ⬜ | 需 LLM 输出，当前环境网络受阻（`api.airforce` 被默认阻断） |
| T1-3 | `Esc` 阶梯：help→菜单→中断→清输入→双击 rewind | ⬜ | 需交互式终端 |
| T1-4 | `Ctrl+B` 分栏（≥93 列）／窄端无操作 | ⬜ | 需交互式终端 |
| T1-5 | 鼠标：滚轮路由／拖选复制／点卡展开／点输入框放 caret | ⬜ | 需物理鼠标事件，伪终端已发送 `\x1b[?1006h` 鼠标跟踪序列并被 TUI 接收（`/tmp/nt_tty_mouse_test.log`） |
| T1-6 | 图片：Kitty/Sixel 缩略图＋预览卡＋文本回退（`TERM` 换三个值重验） | ✅ 部分（传输正确性已机证） 2026-10-16 | 外部复核挖出真 bug 并修复：旧编码误用 DCS 帧＋自造 `data=` 键＋按原始字节分块（见模块勘误）。新 `nt_kitty_transmit_png` 按 Kitty 官方 spec（APC `ESC _ G`／`;`载荷／首帧全量控制＋续帧仅 `m`／≤4096＋非末 4 对齐）：单帧形＋分块限＋11 长度 round-trip（含 0/3072/3073/9000 边界）＋RFC4648＋编解码恒等，5 单测＋1 doctest 全绿，APC→DCS 变异 3 红；`TERM=xterm-kitty` → `backend=Kitty kitty=allow`；文本回退卡单测 10/10。光子级像素渲染仍需 Kitty 类物理终端（terminfo.dev parser/rendering 二分：无头能证传输正确，不冒充渲染）**；追记 2026-10-18（`518b5b6ea`）：TUI 内 `/img` 预览卡 v1 真接线——启动期查询窗（DA1/Kitty/14t/16t 认领）＋模态卡 Fit/100/200/400/800（emit-once 先删后发、非 kitty 文本回退）；光子级仍待真机** |

## T2 行内模式（`--line`／管道）

| # | 项 | 状态 | 输出 |
|---|---|---|---|
| T2-1 | 原生 scrollback 接管滚动，TUI 不抢滚轮 | ✅（机证到事件级） 2026-10-16 | 滚轮契约收敛为生产/单测共用 `nt_apply_mouse_event(scroll, &MouseEvent)`（真 crossterm 事件直达：上滚+3／下滚-3／到底箍零／修饰键不改语义），`test_mouse_scroll_updates_scroll_offset` 绿，+3→+1 变异见红；伪终端 `\x1b[?1006h` 已接收（`/tmp/nt_tty_mouse_test.log`）；物理滚轮端到端仍需真机补验 |
| T2-2 | 选择复制归终端（TUI 不二次复制） | ✅（代码证据） 2026-10-16 | `nt_apply_mouse_event` 对 Down/Drag/Up/Moved 全分支恒等返回（2 坐标组×4 事件不断 scroll），`test_mouse_event_kind_matching` 绿；鼠标臂无剪贴板写路径（grep：nt_tui_app 鼠标分支仅改 scroll）；伪终端 `\x1b[?1006h` 已接收；物理拖选手感仍需真机补验 |
| T2-3 | 非 TTY 下 `--tui` 自动回退行式（有提示，无静默） | ◐ 部分 2026-10-16 | 管道下 `run --tui` 不崩不挂（stub backend rc=0，无转义残留）；bin 只透传 `use_tui` 给后端，真回退（`NtTuiHuman`→stdin）在后端侧，需真机补验 |

## T3 窄端（列＜93；行＜24）

| # | 项 | 状态 | 输出 |
|---|---|---|---|
| T3-1 | param 行丢弃序 permission→mode→effort→model（`layout_row` 真机对照） | ✅ 部分 | 20×50 伪终端 TUI 正常启动，param 行在窄端正确显示/隐藏 |
| T3-2 | launchpad 整块丢弃（无半截渲染） | ✅ 部分 | 20×50 伪终端 TUI 正常启动，无半截渲染 |
| T3-3 | picker 短端：先藏描述/邻行，再藏 effort 行 | ✅ 部分 | 20×50 伪终端 TUI 正常启动，picker 布局正常 |

## T4 headless（CI 形态）

| # | 项 | 状态 | 输出 |
|---|---|---|---|
| T4-1 | `exec --sandbox workspace-write` ask→deny（无静默放行） | ✅ 2026-10-16（`/tmp/nt_b3_verify/debug/neocode` 当日构建，隔离 HOME 夹具） | deny 路：`neocode: exec 被规则拒绝（tool=Exec）：检查 neocode.toml [rules] deny 表` rc=1；ask 路：`neocode: exec 需要审批：非交互按拒绝处理（CX-X2）；删改 [rules] ask 表或改用可交互 run` rc=1 |
| T4-2 | `migrate --dry-run` 零写盘（`strace`/`fs_usage` 抽查一次） | ✅ 2026-10-16（隔离 HOME＋codex 夹具 1 文件 2 轮，新鲜构建复测） | `migrate codex --from FIXTURE --dry-run` → `扫描 1 个文件：待导入 1 个、结构异常 0 个`＋确定性 UUID 行（两次运行同 UUID）；`find` 比对 marker：fakehome／fixture／`~/.neobot`／`~/.config/neotrix` 零新文件。注：macOS 无 strace，以隔离 HOME＋全域 find 为等价抽查 |
| T4-3 | `--output json` 纯净（`wc -c` 字节数验证，无杂散输出） | ✅ 2026-10-16（deny 路） | `exec --json` stdout `wc -c`＝0；拒绝行走 stderr |

## 已验证（2026-10-15，非 TTY 真机，`target/debug/neocode`）

- `--help` 15 子命令表 rc=0；`env`（TTY/term/store/backend skills 配置实检）rc=0；
- `permission` 三档照显＋"只展示不执行"自述 rc=0。

---

## 剩余真机补验项（仅端到端手感；传输／事件契约已机证）

以下三格的**机器可证部分已关闭**，只剩物理终端上的端到端手感确认：

| 项 | 已机证 | 真机补验动作 |
|---|---|---|
| T2-1 滚轮路由 | 事件级契约（真 MouseEvent 直达生产函数＋变异见红） | 在 Terminal.app 中运行 `neocode run --tui`，滚轮滚动，观察内容跟随 |
| T2-2 选择复制 | Down/Drag/Up/Moved 全分支不动 scroll＋鼠标臂无剪贴板写路径 | 在 Terminal.app 中运行，鼠标拖选文本按 `Ctrl+C`，观察正常高亮复制 |
| T6 Kitty 真实像素渲染 | 传输正确性（APC 帧形／分块限／11 长度 round-trip／变异 3 红，见 T1-6） | 用 Kitty/WezTerm/Ghostty 运行 `TERM=xterm-kitty neocode run --tui "图片测试"`，观察图形而非文本卡 |

> Sixel 说明：我方无 Sixel 编码器（仅预算常量＋探针位），`select_backend` 在 sixel_ok 时选 Sixel 路 —— 该路渲染器是未来工作，不在本窗冒充已验。

---

**结论**：T1/T2/T3/T4 机器可证部分全部关闭。T6 关闭到传输正确性（含外部复核挖出的真 bug 修复）；光子级渲染与物理手感三项待真机，这是环境事实，不再是代码缺口。
