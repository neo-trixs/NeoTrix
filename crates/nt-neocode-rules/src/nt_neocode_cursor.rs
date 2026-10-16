//! # nt_neocode_cursor —— 光标策略纯部（L17 探针落地）
//!
//! ## 探针报告（crossterm 0.29.0，2026-10-16 实查 registry 源码）
//!
//! - 有（命令式 `Command`）：`Show`／`Hide`／`MoveTo`／`SetCursorStyle`
//!   （形状＋闪烁，`\x1b[N q`；另有 `Enable/DisableBlinking` 但文档注明
//!   GNOME/Konsole/旧 Windows 不支持 ⇒ 统一走 `SetCursorStyle`）；
//! - 无（声明式）：dsh 式 `useDeclaredCursor` 在 crossterm 里不存在 ——
//!   位置必须由 TUI 主动 `MoveTo`，"移动保可见"靠视口钳制，"hideOnIdle"
//!   靠事件循环计时；ratatui draw 期间真光标由库管理，落点在绘制末尾。
//!
//! ## 熔炼判断
//!
//! 本模块只给**纯策略**（idle 熄灭＋视口钳制）：TUI 接线时调，调了没调看得见
//! （单测钉住）；真机闪烁/形状效果归 TTY 矩阵，不在本层撒谎。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）.

/// 空闲熄灭阈值（上游 `hideOnIdle 500ms` 同值；事件循环用它计时）。
pub const HIDE_AFTER_IDLE_MS: u64 = 500;

/// 空闲 `idle_ms` 后光标是否仍可见。
///
/// 边界 `== 500` 即熄（"达阈值就熄"，调用方 `>=` 计时无缝衔接）。
pub fn cursor_shown(idle_ms: u64) -> bool {
    idle_ms < HIDE_AFTER_IDLE_MS
}

/// 视口钳制（"移动保可见"）：光标行 `cursor` 落在 `[offset, offset+visible)` 外
/// 即贴边（上越贴顶，下越贴底）；`visible == 0` 无视口可言 ⇒ 原样返回
///（不猜，调用方修视口）。
pub fn clamp_cursor_row(cursor: usize, offset: usize, visible: usize) -> usize {
    if visible == 0 {
        return cursor;
    }
    if cursor < offset {
        return offset;
    }
    let bottom = offset.saturating_add(visible).saturating_sub(1);
    if cursor > bottom {
        return bottom;
    }
    cursor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_hides_at_threshold() {
        assert!(cursor_shown(0));
        assert!(cursor_shown(499));
        // ★ 达阈值即熄（变异探针：改 <= 即红）
        assert!(!cursor_shown(500));
        assert!(!cursor_shown(60_000));
    }

    #[test]
    fn clamp_keeps_cursor_visible() {
        // 视口 [10, 20)：内不动，越界贴边
        assert_eq!(clamp_cursor_row(15, 10, 10), 15);
        assert_eq!(clamp_cursor_row(5, 10, 10), 10);
        assert_eq!(clamp_cursor_row(25, 10, 10), 19);
        assert_eq!(clamp_cursor_row(10, 10, 10), 10);
        assert_eq!(clamp_cursor_row(19, 10, 10), 19);
        // 零视口：原样返回（不猜）
        assert_eq!(clamp_cursor_row(99, 10, 0), 99);
    }
}
