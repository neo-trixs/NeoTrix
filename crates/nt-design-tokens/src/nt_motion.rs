//! 动效与交互物理常量（open-claude-ui CDS 熔炼，CODE-ENFORCED 级）。
//!
//! 来源：Claude Desktop 逆向实证数（生产行为，非散文）：
//! - 物理时间矩阵：70ms 触觉微震 / 120ms 几何咬合 / 300ms 面板滑入。
//! - 流式图钉：150ms 人工滚动冷却 + 40px 底部容差锁定。
//! - 指针死区：4px（拖拽/缩放手部微抖过滤，多处同值收敛）。
//!
//! 单位：时间 ms，距离 px。单调与等值由门锁死（改数必须同步改门 ——
//! 门里写的是同一批常量的交叉断言，不是重复值）。

/// 触觉微震（按钮按下等微反馈）。
pub const MOTION_TAP_MS: u32 = 70;
/// 几何咬合（展开/吸附等几何动画）。
pub const MOTION_SNAP_MS: u32 = 120;
/// 面板滑入（抽屉/面板级转场）。
pub const MOTION_PANEL_MS: u32 = 300;

/// 人工滚动冷却（流式生成中用户上滚即锁定权限时长）。
pub const SCROLL_PIN_COOLDOWN_MS: u32 = 150;
/// 底部容差（图钉锁定阈值）。
pub const SCROLL_PIN_TOLERANCE_PX: u32 = 40;

/// 指针移动死区（拖拽/缩放/重排统一阈值）。
pub const POINTER_DEAD_ZONE_PX: u32 = 4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_scale_ordered() {
        const { assert!(MOTION_TAP_MS < MOTION_SNAP_MS, "微震快于咬合") };
        const { assert!(MOTION_SNAP_MS < MOTION_PANEL_MS, "咬合快于面板") };
        assert_eq!((MOTION_TAP_MS, MOTION_SNAP_MS, MOTION_PANEL_MS), (70, 120, 300));
    }

    #[test]
    fn scroll_pin_and_dead_zone_pinned() {
        assert_eq!(SCROLL_PIN_COOLDOWN_MS, 150, "图钉冷却");
        assert_eq!(SCROLL_PIN_TOLERANCE_PX, 40, "底部容差");
        assert_eq!(POINTER_DEAD_ZONE_PX, 4, "指针死区");
    }
}
