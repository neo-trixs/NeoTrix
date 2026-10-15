//! 图标规范常量（Lucide 系；正典：24×24 网格 / 1.6px 笔画 / round 连接 / currentColor）。
//!
//! 单源 SVG 派生全平台（docs favicon / Tauri / iOS / Android），禁止各平台各画一份 ——
//! 本模块只锁几何规约，画稿仍归 `icon-design` 分支；规约漂移（改网格/笔触）必须同步此门。

/// 网格边长（px）。
pub const GRID: u32 = 24;
/// 笔画宽度（px）。
pub const STROKE: f32 = 1.6;
/// 端点/连接形态（SVG `stroke-linecap/linejoin` 取值）。
pub const CAP: &str = "round";
/// 颜色形态（图标只用当前色，不自带色）。
pub const COLOR: &str = "currentColor";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_spec_pinned() {
        assert_eq!(GRID, 24);
        assert!((STROKE - 1.6).abs() < f32::EPSILON);
        assert_eq!(CAP, "round");
        assert_eq!(COLOR, "currentColor");
    }
}
