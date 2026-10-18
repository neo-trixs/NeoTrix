# DESIGN：B11 查询发送点真环（读窗纪律）＋ I4 预览卡 v1

> 状态：**已落地**（2026-10-18，提交 `518b5b6ea`）。兑现
> `DESIGN-NEOCODE-B11-INPUT-2026-10-16.md` §B1 契约——**触发器命中**：首个
> TUI 内查询发送点出现（`run_tui_session` 启动期）。前置：rules
> `nt_neocode_input` 证据门纯部（6 分支）＋ `nt_neocode_img_probe` 三分表
> ＋ `nt_neocode_kitty` 传输机证（`d436c74f3`）。

## Q1 读窗纪律（决定架构的三条事实）

1. crossterm 0.29 的 mio 事件源**注册了 SIGWINCH token**（`event/source/unix/
   mio.rs`）⇒ 公开 `event::poll` 可能仅因信号唤醒；crossterm raw mode 是
   `VMIN=1/VTIME=0` 阻塞读 ⇒ 拿它的 poll 当「有字节」的门会有**裸读阻塞**窗口。
2. 故窗内**自建 `mio::Poll` 只注册 tty 一个 token**（无任何信号注册）⇒
   「门触发 ⇒ 内核已有字节」是**结构保证**，不是约定。
3. 读用**自己打开的 `/dev/tty`**（原生无缓冲 read），⛔ 不用
   `std::io::stdin()`——其内部 `BufReader` 可能把字节吞进隐藏缓冲，crossterm
   之后的裸 fd read 将永远看不到（丢失）。
4. 查询回复必须在 **crossterm 解析器之前**读走（crossterm 会把非公开事件
   吞进 `skipped_events`）——窗独占读权，窗后交还。

**窗界与残差**：窗长 `QUERY_WINDOW_MS=100`（对齐 doctor OSC11 先例；非支持
终端等满即走，支持终端**全认领即早退**）。窗尾 `feed(&[], now+1001)` drain
把持有碎片逼成 `Released`——**只延迟不丢弃**：`leftovers` 交调用方经
`decode_leftover_keys` 逐字符解码（UTF-8 单字符消费，控制字节走各自臂——
⛔ 不得整段吞），解得出的按键按到达序 `app_key(..., t=0)` 交付；解不出的
真协议/未知 CSI **丢弃并计数**（残差如实记账）。

## Q2 查询集（发什么、何时算证据）

| 查询 | 字节 | 认领形状 | 判定（rules 纯部） |
|---|---|---|---|
| DA1 | `CSI c` | `CSI ? … c` | `da1_has_sixel`（参数含 `4`） |
| Kitty 图形 | `ESC _ G i=31,s=1,v=1,a=q,t=d,f=24;AAAA ESC \` | APC `ESC _ G … ESC \` | `kitty_reply_ok`（`OK`；`ENOENT` 等他形不算） |
| 文本区像素 | `CSI 14 t` | `CSI 4 ; h ; w t` | `pixel_report_dims`（h;w→(w,h)） |
| 单元像素 | `CSI 16 t` | `CSI 6 ; h ; w t` | 16t 直报**优先**；缺时 14t ÷ (cols,rows) 导出（除零/零尺寸判缺——不猜） |

- `resolve()` 纯判定：认领记录 → `(kitty_ok, sixel_ok, cell_px)`；证据
  全缺 ⇒ `TermCaps::fallback()`＋`cell_px=None`——**不猜终端**。
- env 直断先于窗：`caps_from_env`（`TERM`/`TMUX`）判 `needs_query`；
  `xterm-kitty` 等已可直断者**不进窗**。
- 单测不得调 `probe_term_caps`（会写测试跑者终端）；判定已抽纯函数。

## Q3 接线位（为什么在 `run_tui_session` 的 `_guard` 后）

- `TuiTerminalGuard`（raw mode＋alternate screen）之后、worker 线程与
  `app_main_loop` 之前：终端已进 raw（回复以字节到达）、crossterm 尚未开读
  ——窗独占读权；守卫 `stdin.is_terminal() && stdout.is_terminal()`，非 tty
  静默跳过。
- 代价：非支持终端启动延迟 ≤100ms（接受并记账）。
- **发送点即消费者**：`/img` 预览卡吃 `term_caps`/`cell_px`（像素发射缩放
  与回退判定）——R-P79「导出 ≠ 接入」的反面样板；旧 `shortcut:` 注回访点
  （@2026-10-17 删的死字段处）已按契约兑现。

## Q4 I4 预览卡 v1（单图）

- 状态：`NtImagePreview { path, name, id, zoom, emit_key, … }` ＋
  `NtPreviewZoom = Fit→100→200→400→800`（`+-` 循环；Fit **不上采样**——小图
  保持原生）。几何：预览区＝卡内减边框再减底 1 行（底行显示路径）；
  `preview_cells`（rules:230）缩放**箍卡**、退化尺寸防 panic。
- 发射：kitty 路径按 **emit-once** `key=(x,y,c,r)`——几何/缩放/移位变更
  ⇒ **先删后发**；`Save/RestorePosition` 包夹；删除序列
  `ESC _ G a=d,d=i,i=id ESC \`（关后待删经 `preview_delete` 画后清理）。
  尺寸化发射 `nt_kitty_transmit_png_sized`（首帧 `c=`/`r=`，0 箍 1）。
- 回退：**非 kitty / 无像素证据 ⇒ 文本回退卡**（诚实回退，不谎画）。
- 模态：臂在命令板/launchpad 之前（单模态律）；Esc/Enter/Ctrl+C 关；
  `+/-` 缩放；其余键吞（不进提示行）。打开经 `/img <png>` 斜杠 →
  `app_slash_at` 臂 → `open_image_preview`（读界 `PREVIEW_MAX_BYTES=64MiB`）。
- **I6（画廊/caret-peek）不在本窗**：其上游条件「TUI 预览窗」已就位——
  后续复用本卡状态机与发射器（不另起缝）。

## Q5 残差（如实记账，不冒充已闭）

- D-3 Sixel 编码器：**维持 defer**（触发＝Foot/mlterm 真用户出现；选路已
  预留位——`sixel_ok` 证据已能集）。
- Wave D 真机五格（D-1 流式撕裂／D-2 Esc·分栏·鼠标／D-4 光子级渲染／
  D-5 跨进程 TTL）：环境事实，**不变**（传输正确性机证 ≠ 光子级渲染）。
- 变异探针与验证记录：见 handoff 段 16（`docs/sessions/2026-10/`）。
