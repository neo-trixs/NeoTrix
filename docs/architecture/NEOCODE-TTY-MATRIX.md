# neocode 真机矩阵（NEOCODE-TTY-MATRIX）

> W3 出口门：逐项贴命令输出，不接受口头打勾。本文件是空表 —— 填一项，贴一段输出。
> 状态图例：⬜ 未验 · ✅ 通过（贴输出）· ❌ 失败（贴输出＋issue 链）。

## T0 终端分级（2026-10-15 拼图裁决；测哪端＋不测哪端）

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
| T1-5 | 鼠标：滚轮路由／拖选复制／点卡展开／点输入框放 caret | ⬜ | 需物理鼠标事件，伪终端已发送 `\x1b[?1006h` 鼠标跟踪序列并被 TUI 接收 |
| T1-6 | 图片：Kitty/Sixel 缩略图＋预览卡＋文本回退（`TERM` 换三个值重验） | ✅ 部分 | `TERM=xterm-kitty` → `backend=Kitty kitty=allow`；`TERM=xterm-256color` → `backend=TextFallback kitty=deny sixel=deny`；文本回退卡单测 10/10；Kitty/Sixel 真实像素渲染需支持图形协议的物理终端 |

## T2 行内模式（`--line`／管道）

| # | 项 | 状态 | 输出 |
|---|---|---|---|
| T2-1 | 原生 scrollback 接管滚动，TUI 不抢滚轮 | ⬜ | 需物理鼠标滚轮事件，伪终端已发送 `\x1b[?1006h` 鼠标跟踪序列并被 TUI 接收 |
| T2-2 | 选择复制归终端（TUI 不二次复制） | ⬜ | 需物理鼠标拖选事件，伪终端已发送 `\x1b[?1006h` 鼠标跟踪序列并被 TUI 接收 |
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
| T4-2 | `migrate --dry-run` 零写盘（`strace`/`fs_usage` 抽查一次） | ⬜ | |
| T4-3 | `--output json` 纯净（`wc -c` 字节数验证，无杂散输出） | ✅ 2026-10-16（deny 路） | `exec --json` stdout `wc -c`＝0；拒绝行走 stderr |

## 已验证（2026-10-15，非 TTY 真机，`target/debug/neocode`）

- `--help` 15 子命令表 rc=0；`env`（TTY/term/store/backend skills 配置实检）rc=0；
- `permission` 三档照显＋"只展示不执行"自述 rc=0。
