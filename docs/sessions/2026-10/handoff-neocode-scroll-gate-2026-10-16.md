# handoff-neocode-scroll-gate-2026-10-16

## 本窗做了什么
- `nt_tui_app.rs`: 滚轮契约收敛为 `nt_apply_mouse_scroll` 纯函数（生产循环与单测共用）；
  新增双单测 `test_mouse_scroll_updates_scroll_offset`＋`test_mouse_event_kind_matching`；
  同提交含 doom 接线（`DoomWatch`＋`tool_key`＋双 observe）及 `test_app_doom_watch`（上会话未落盘代码，本窗一并提交）。
- `NEOCODE-TTY-MATRIX.md`: T2-1 标 ◐ 部分通过（契约单测双绿＋伪终端鼠标跟踪已接收；物理滚轮端到端仍待真机）。

## 验证证据
- `cargo test -p neotrix --lib nt_tui_app::tests::test_mouse` → 2 passed
- `cargo test -p neotrix --lib nt_tui_app::tests::test_app_doom` → 1 passed
- `cargo test -p nt-neocode-rules --lib` → 413 passed
- 变异探针：`saturating_add(3)→(1)` 即红（FAILED），已干净还原（diff IDENTICAL-RESTORED），复测双绿
- `nt_lock_audit.py` → 可疑 0 处
- 提交 `7bb5971e0`，`git show --stat` 仅 2 自有文件，无夹带

## 他窗注意
- `crates/neotrix-neobot` 正由他窗热写（曾见未闭合括号中间态，已冷勿动）；`cargo test -p neotrix --lib` 全量仍受其影响，过滤单测不受影响。
- T2-2／T6 真实像素渲染仍需物理终端＋鼠标（硬件限制，非代码问题）。

## 收工自查
- [x] `nt_worktree_gate.sh check` 未跑（本窗未开 worktree，无需 prune）
- [x] 探针无停留（两次均 IDENTICAL-RESTORED）
- [x] 提交后归属自查（仅 2 文件）
- [x] `.rs` 改后重跑 lock audit
