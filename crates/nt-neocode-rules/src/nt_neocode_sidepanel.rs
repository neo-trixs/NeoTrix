//! # nt_neocode_sidepanel —— 侧栏纯几何（L6，布局＝输入簇述形）
//!
//! ## 吸收来源
//!
//! dsh-TUI `docs/interaction.en.md`「`Ctrl+B` Side panel」＋
//! `docs/architecture.en.md` sidePanel 几何（MIT，零逐字复制）：三态
//! （关→开＋聚焦右列→聚焦右列→关回聊天）、`Alt+Z` 缩放（chat 保最小宽）、
//! 内容宽 ≥93 列才分栏（窄端/行内键无操作）、拖 divider 改宽。
//!
//! ## 熔炼判断
//!
//! 几何归宿主（SMELT §2 结论二）：本模块只算**列数**，不排组件。
//! 面板内容走 `nt_surface::SurfaceKind::Sidebar` 装配，尺寸走本表。
//! chat 最小宽我方取值 40（上游未公开数值，如实注记）。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 分栏最小内容宽（列；不足 ⇒ `split` 返回 `None` ＝键无操作）。
pub const SPLIT_MIN_COLS: u32 = 93;

/// chat 列最小宽（缩放时 chat 保留；我方取值，上游未公开，如实注记）。
pub const CHAT_MIN_COLS: u32 = 40;

/// 面板最小宽（拖拽 clamp 下限；过窄的面板无内容可排）。
pub const PANEL_MIN_COLS: u32 = 20;

/// 分栏几何（列数；渲染层按此切 `Layout`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidePanelGeom {
    pub chat_cols: u32,
    pub panel_cols: u32,
    /// 缩放态（Alt+Z：面板取除 chat 最小宽外的全部）。
    pub zoomed: bool,
}

/// 分栏：`divider`＝面板期望宽（拖拽值）；`zoomed`＝缩放态。
///
/// - 总宽＜93 ⇒ `None`（窄端/行内键无操作，不是"挤一挤"）；
/// - 面板宽 clamp 到 `[PANEL_MIN, total-CHAT_MIN]`；
/// - 缩放态忽略 `divider`（面板＝total−CHAT_MIN）。
pub fn split(total_cols: u32, divider: u32, zoomed: bool) -> Option<SidePanelGeom> {
    if total_cols < SPLIT_MIN_COLS {
        return None;
    }
    // 93−40＝53 ≥ 面板最小 20 恒成立（常量联动，改任一常量须重验本表）。
    let max_panel = total_cols.saturating_sub(CHAT_MIN_COLS);
    let panel = if zoomed {
        max_panel
    } else {
        divider.clamp(PANEL_MIN_COLS, max_panel)
    };
    Some(SidePanelGeom {
        chat_cols: total_cols.saturating_sub(panel),
        panel_cols: panel,
        zoomed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_terminal_no_split() {
        // ★ 92 列不分栏（变异探针：阈值改 92/94 即红）
        assert_eq!(split(92, 30, false), None);
        assert!(split(93, 30, false).is_some());
    }

    #[test]
    fn divider_clamped_both_ends() {
        // 拖拽 clamp：过小抬到面板最小，过大留 chat 最小
        let g = split(100, 5, false).expect("split");
        assert_eq!(g.panel_cols, PANEL_MIN_COLS);
        assert_eq!(g.chat_cols, 100 - PANEL_MIN_COLS);
        let g = split(100, 90, false).expect("split");
        assert_eq!(g.chat_cols, CHAT_MIN_COLS);
        assert_eq!(g.panel_cols, 100 - CHAT_MIN_COLS);
        // 中间值原样
        let g = split(120, 40, false).expect("split");
        assert_eq!((g.chat_cols, g.panel_cols), (80, 40));
    }

    #[test]
    fn zoom_ignores_divider_keeps_chat_min() {
        // ★ 缩放忽略 divider，chat 保最小宽
        let g = split(120, 40, true).expect("split");
        assert_eq!(g.chat_cols, CHAT_MIN_COLS);
        assert_eq!(g.panel_cols, 120 - CHAT_MIN_COLS);
        assert!(g.zoomed);
        let g2 = split(120, 40, false).expect("split");
        assert!(!g2.zoomed);
    }

    #[test]
    fn degenerate_total_fails_closed() {
        assert_eq!(split(0, 30, false), None);
        assert_eq!(split(60, 30, false), None, "不足 93 列一律无分栏");
    }
}
