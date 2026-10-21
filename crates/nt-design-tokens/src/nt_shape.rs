//! 圆角矩阵（open-claude-ui CDS 熔炼：外框 Composer 20 / 气泡 18 / 面板 10 / 按钮 6-8-10）。
//!
//! GAP 已关：正典原先未给 radius 数，此处以 CDS 实证数冻结 ——
//! 后续改数走正常改版（改值必须同步改门）。

/// 输入框外框。
pub const RADIUS_COMPOSER_PX: u32 = 20;
/// 会话气泡。
pub const RADIUS_BUBBLE_PX: u32 = 18;
/// 面板/卡片。
pub const RADIUS_PANEL_PX: u32 = 10;
/// 按钮小。
pub const RADIUS_BUTTON_SM_PX: u32 = 6;
/// 按钮中。
pub const RADIUS_BUTTON_MD_PX: u32 = 8;
/// 按钮大。
pub const RADIUS_BUTTON_LG_PX: u32 = 10;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radius_matrix_pinned_and_ordered() {
        assert_eq!(
            (
                RADIUS_COMPOSER_PX,
                RADIUS_BUBBLE_PX,
                RADIUS_PANEL_PX,
                RADIUS_BUTTON_SM_PX,
                RADIUS_BUTTON_MD_PX,
                RADIUS_BUTTON_LG_PX
            ),
            (20, 18, 10, 6, 8, 10)
        );
        const {
            assert!(
                RADIUS_BUTTON_SM_PX <= RADIUS_BUTTON_MD_PX
                    && RADIUS_BUTTON_MD_PX <= RADIUS_BUTTON_LG_PX,
                "按钮阶梯单调"
            );
        };
    }
}
