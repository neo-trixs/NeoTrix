# handoff-neocode-spec-fix-2026-10-16

## 本窗做了什么（用户令：搜外部信息，终结遗留项）
- 外部复核（Kitty 官方 graphics-protocol 文档＋kitty `command_test.go`＋Ghostty 解析器测试＋terminfo.dev parser/rendering 二分）挖出真 bug：旧 Kitty 编码误用 DCS 帧＋自造 `data=` 键＋按原始字节分块。
- `nt_neocode_kitty.rs` 按 spec 重写为 `nt_kitty_transmit_png`（APC／`;`载荷／首帧全量＋续帧仅 `m`／≤4096＋非末 4 对齐）；旧 API 零调用方，整体替换。
- `nt_tui_app.rs` 鼠标处理升级为事件级 `nt_apply_mouse_event(scroll, &MouseEvent)`（真事件直达生产函数）。
- TTY 矩阵 T2-1/T2-2/T6 机器可证部分关闭；EXEC-PLAN W3-B13  stale 指针更新。

## 验证证据（粘贴输出，非口头）
- `cargo test -p nt-neocode-rules --lib` → `ok. 413 passed`
- kitty doctest → `ok. 1 passed`
- `cargo test -p neotrix --lib nt_tui_app::tests::` → `ok. 34 passed`（含 doom＋双 mouse）
- 变异探针两枚皆红后还原：APC→DCS（3 failed）／滚轮 +3→+1（1 failed），还原均 IDENTICAL-RESTORED，复测绿
- 自抓现行：首版 split_frame 复用生产常量致变异不红，已改为字面量 spec 真值后重探见红
- T2-2 否定断言：两 TUI 文件剪贴板符号族无截断枚举零命中
- `nt_lock_audit.py` → 可疑 0 处；提交 `4cf96f31c` 仅 4 自有文件

## 他窗注意
- 未碰 `neotrix-neobot`（热写中）；未新增依赖；生产段无 unwrap/expect/panic。
- Sixel 无编码器（仅预算＋探针位），矩阵已如实注记未来工作，未冒充。
- 真机三动作（滚轮手感／拖选手感／Kitty 光子渲染）待物理终端，是环境事实。

## 收工自查
- [x] 探针无停留（两次 IDENTICAL-RESTORED）
- [x] 提交后归属自查（仅 4 文件）
- [x] `.rs` 改后重跑 lock audit＋R-P16 重读
