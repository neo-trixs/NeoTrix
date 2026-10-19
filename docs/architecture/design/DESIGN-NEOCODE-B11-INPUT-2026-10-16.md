# DESIGN：W3-B11 输入簇收尾（证据门／vim／keymap）

> 状态：DESIGN（keymap 件已关，其余未开码）。前置：rules `nt_neocode_input`
> （6 分支证据门，49 测）／`bin reassemble` 取证口／L9 冲突评估表
> （EXEC-PLAN §5：9 冲突＋1 结构）／B11 改键注入已接线（`with_keymap`＋help 行）。

## B1 证据门：真缝不在事件环，在查询发送点

- 实测：TUI 主环吃 crossterm 解析后事件（`event::read`），字节级重组无处插 —
  硬插等于跟 crossterm 解析器打架（跨域错位，L15 教训）。
- 真缝：**谁发终端查询，谁 arm 证据门**。今日查询发送点只有两处：
  doctor OSC11（已有 100ms 超时＋认输回退，不动）、鼠标跟踪（SGR 回报走
  crossterm 鼠标事件，无需认领）。
- 契约（未来查询发送者遵守，违规即 bug）：
  1. 发序列前 `arm(查询种)`（DA1/DA2/DSR/DECRPM/SGR-mouse 五种已在 `reassemble` 口径内）；
  2. 同类型补全即 `Claimed`，`tail` 交还输入环；
  3. 窗口界／64B 界到即 `Released` 原样重放（一字不丢）；
  4. 无等待查询的补全序列一律 `Unclaimed` 交还（`no query awaiting an answer
     means nothing is claimed` —— 禁止"顺手认领"）。
- 开码触发器：首个 TUI 内查询发送点出现时（Kitty query／键盘协议 query），
  本契约即其接线验收；此前不造缝（R-P79 反向）。

## B2 L9 完整 vim（专用窗，今只定序）

按 EXEC-PLAN L9 表：模式旗＋pending 键进 `NtTuiState`（serde skip？vim 态本就
skip，pending 键同例 skip —— 瞬态不进检查点），`apply_key` 主 match 按模式分叉，
30 单测联动。Esc 阶梯与 NORMAL 的分叉点即第一冲突行，先动。

**【2026-10-19 v2.1 落地（`e402616f3`）】**L9 最后余量「`/` 搜索条」收口——最小语义：
NORMAL 下 `/` 开搜索子态（草稿存机内 `search_draft`）：可打印字符入草稿、Backspace 删尾、
Esc/Ctrl+C 取消、Enter 确认（非空＝立 `last_search`＋从光标后跳首命中；空＝取消不动 last）；
NORMAL 下 `n`/`N` 以 `last_search` 环形巡靶（wrapscan；无 last／无命中＝光标不动）；
字面量匹配（非正则、大小写敏感）、字符下标 CJK 安全。提示条＝status_line 尾缀 ` · /{draft}`
（v1/v2 共用同一 status_line，v2 零改动）。正则／高亮／回溯／智能大小写＝后续候选（未记）。

## B3 已关（本窗确认，零代码）

keymap→TUI（`with_keymap`＋help 一览行＋漂移门）、F2/Alt+P picker 开、
`/vim` 开关＋Esc 回退。help 假广告门（v1 文案只许真实现）在位。
