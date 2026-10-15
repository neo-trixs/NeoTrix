//! Primitive 色值（无语义原始值；语义引用见 [`crate::nt_theme`]）。
//!
//! 正典：Superbody Minimal · Light Gold（单色相约束 70 奶油 / 20 墨 / 8 浅金 / 2 深金）。
//! 每色给 hex（`&str`，CSS/前端直用）+ rgb（三元组，GPU/原生直用，两边同源，
//! 手工推导已用脚本核对，见 S0 落盘记录）。

/// 主金（accent/CTA/logo 核心）。
pub const GOLD_500: &str = "#D6AC58";
/// 主金 rgb。
pub const GOLD_500_RGB: (u8, u8, u8) = (214, 172, 88);
/// 深金（active/pressed/渐变深度）。
pub const GOLD_700: &str = "#C2933F";
/// 深金 rgb。
pub const GOLD_700_RGB: (u8, u8, u8) = (194, 147, 63);
/// 香槟（hairline/hover）。
pub const CHAMPAGNE_300: &str = "#F0E3C4";
/// 香槟 rgb。
pub const CHAMPAGNE_300_RGB: (u8, u8, u8) = (240, 227, 196);
/// 奶油底（light surface）。
pub const CREAM_50: &str = "#FCFAF3";
/// 奶油底 rgb。
pub const CREAM_50_RGB: (u8, u8, u8) = (252, 250, 243);
/// 墨（light primary text）。
pub const INK_900: &str = "#262419";
/// 墨 rgb。
pub const INK_900_RGB: (u8, u8, u8) = (38, 36, 25);
/// 光核浅（渐变起点）。
pub const NUCLEUS_200: &str = "#EBD7AC";
/// 光核浅 rgb。
pub const NUCLEUS_200_RGB: (u8, u8, u8) = (235, 215, 172);

// ── 深色档 primitive ──

/// 深色 canvas。
pub const DARK_CANVAS: &str = "#1B1813";
/// 深色 canvas rgb。
pub const DARK_CANVAS_RGB: (u8, u8, u8) = (27, 24, 19);
/// 深色 surface。
pub const DARK_SURFACE: &str = "#242018";
/// 深色 surface rgb。
pub const DARK_SURFACE_RGB: (u8, u8, u8) = (36, 32, 24);
/// 深色 hairline。
pub const DARK_HAIRLINE: &str = "#3A3324";
/// 深色 hairline rgb。
pub const DARK_HAIRLINE_RGB: (u8, u8, u8) = (58, 51, 36);
/// 深色 ink。
pub const DARK_INK: &str = "#F3EFE4";
/// 深色 ink rgb。
pub const DARK_INK_RGB: (u8, u8, u8) = (243, 239, 228);
/// 深色 gold（深色档强调）。
pub const DARK_GOLD: &str = "#E7D2A0";
/// 深色 gold rgb。
pub const DARK_GOLD_RGB: (u8, u8, u8) = (231, 210, 160);

/// 全部 primitive hex（L1 门的比对全集；加色必须同步进此表，否则门即红）。
pub const ALL_PRIMITIVES: &[&str] = &[
    GOLD_500,
    GOLD_700,
    CHAMPAGNE_300,
    CREAM_50,
    INK_900,
    NUCLEUS_200,
    DARK_CANVAS,
    DARK_SURFACE,
    DARK_HAIRLINE,
    DARK_INK,
    DARK_GOLD,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// hex↔rgb 同源（手写三元组错一位即静默错色；逐项锁死）。
    #[test]
    fn hex_rgb_pairs_agree() {
        for (hex, rgb) in [
            (GOLD_500, GOLD_500_RGB),
            (GOLD_700, GOLD_700_RGB),
            (CHAMPAGNE_300, CHAMPAGNE_300_RGB),
            (CREAM_50, CREAM_50_RGB),
            (INK_900, INK_900_RGB),
            (NUCLEUS_200, NUCLEUS_200_RGB),
            (DARK_CANVAS, DARK_CANVAS_RGB),
            (DARK_SURFACE, DARK_SURFACE_RGB),
            (DARK_HAIRLINE, DARK_HAIRLINE_RGB),
            (DARK_INK, DARK_INK_RGB),
            (DARK_GOLD, DARK_GOLD_RGB),
        ] {
            let h = hex.strip_prefix('#').expect("hex 形");
            let (r, g, b) = (
                u8::from_str_radix(&h[0..2], 16).expect("r"),
                u8::from_str_radix(&h[2..4], 16).expect("g"),
                u8::from_str_radix(&h[4..6], 16).expect("b"),
            );
            assert_eq!((r, g, b), rgb, "hex↔rgb 失配：{hex}");
        }
        assert_eq!(ALL_PRIMITIVES.len(), 11, "加色必须同步此数");
    }
}
