//! 间距 scale（8pt 网格；正典 L2 验证链点名 8pt grid，契约例 `--space-4: 16px`）。
//!
//! 单位 px（ivatives 按 8pt 网格；`SPACE_0` 是“无间距”的具名零，
//! 调用方写 token 而不是字面 `0` —— 零也是设计决策）。

/// 无间距（具名零）。
pub const SPACE_0: u32 = 0;
/// 4px（密排 hairline 间隙）。
pub const SPACE_1: u32 = 4;
/// 8px（网格基）。
pub const SPACE_2: u32 = 8;
/// 16px（卡片内边距基；正典契约例 `--space-4: 16px`）。
pub const SPACE_4: u32 = 16;
/// 24px（组间距）。
pub const SPACE_6: u32 = 24;
/// 32px（区块间距）。
pub const SPACE_8: u32 = 32;
/// 48px（大区块）。
pub const SPACE_12: u32 = 48;
/// 64px（屏级留白）。
pub const SPACE_16: u32 = 64;

#[cfg(test)]
mod tests {
    use super::*;

    /// 网格纪律：除具名零外全是 4 的倍数（8pt 网格的半步容差；破格即红）。
    #[test]
    fn spacing_on_grid() {
        for v in [SPACE_1, SPACE_2, SPACE_4, SPACE_6, SPACE_8, SPACE_12, SPACE_16] {
            assert_eq!(v % 4, 0, "破格间距：{v}");
        }
        const { assert!(SPACE_2 < SPACE_4 && SPACE_4 < SPACE_8 && SPACE_8 < SPACE_16, "单调") };
    }
}
