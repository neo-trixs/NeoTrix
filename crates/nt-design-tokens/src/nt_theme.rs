//! Semantic 主题（语义引用；组件/样式只许消费本模块）。
//!
//! - Light：70% 奶油底 / 20% 墨 / 8% 浅金 / 2% 深金（正典单色相约束）。
//! - Dark：正典深色档。
//! - 光核渐变三连：`NUCLEUS_200 → GOLD_500 → GOLD_700`（克制，绝不霓虹；
//!   Anti-Slop：渐变只许出现在此三连，不许现场配新渐变）。
//!
//! GAP（2026-10-15 部分关闭）：radius 已由 CDS 实证数冻结（见 `nt_shape`）；
//! type scale、muted 文本色正典仍无数，不发明，待设计 P2 落数后补。

use crate::nt_color::*;

/// 语义主题（一档；字段即“语义槽位”，值恒为 primitive hex）。
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    /// 主表面。
    pub surface: &'static str,
    /// 主文本。
    pub ink: &'static str,
    /// 唯一强调（CTA/高亮；neobot 品牌金）。
    pub accent: &'static str,
    /// CDS 陶土橙强调（模型矩阵选中态等；与 `accent` 并存不互替）。
    pub clay_accent: &'static str,
    /// 激活/按下。
    pub accent_active: &'static str,
    /// 细线/分隔。
    pub hairline: &'static str,
    /// 悬停底。
    pub hover: &'static str,
    /// 状态成功前景（diff `+` 行、成功标签**正文**；WCAG AA 合格）。
    ///
    /// 与 `accent` 并存不互替：accent 是品牌强调，本槽位是**语义状态**。
    /// 不用装饰用的 `RAKAZO_*_SUCCESS`：那组对比度不达 AA（实测 4.17）。
    pub state_success: &'static str,
    /// 状态危险前景（diff `-` 行、错误标签**正文**；WCAG AA 合格）。
    pub state_danger: &'static str,
}

/// Light 档（奶油底 + 墨 + 浅金）。
pub const LIGHT: Theme = Theme {
    surface: CREAM_50,
    ink: INK_900,
    accent: GOLD_500,
    clay_accent: CLAY_600,
    accent_active: GOLD_700,
    hairline: CHAMPAGNE_300,
    hover: CHAMPAGNE_300,
    state_success: STATE_SUCCESS_FG,
    state_danger: STATE_DANGER_FG,
};

/// Dark 档（正典深色）。
pub const DARK: Theme = Theme {
    surface: DARK_CANVAS,
    ink: DARK_INK,
    accent: DARK_GOLD,
    clay_accent: CLAY_600,
    accent_active: GOLD_500,
    hairline: DARK_HAIRLINE,
    hover: DARK_SURFACE,
    state_success: STATE_SUCCESS_FG_DARK,
    state_danger: STATE_DANGER_FG_DARK,
};

/// 光核渐变三连（唯一合法渐变；顺序即渲染顺序）。
pub const NUCLEUS_GRADIENT: [&str; 3] = [NUCLEUS_200, GOLD_500, GOLD_700];

/// WCAG 相对亮度（测试内实现；产品消费走 `text_contrast_ok` 门，不直调）。
fn luminance(hex: &str) -> f64 {
    let h = hex.strip_prefix('#').unwrap_or(hex);
    let channel = |i: usize| {
        let v = u8::from_str_radix(&h[i..i + 2], 16).expect("hex") as f64 / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * channel(0) + 0.7152 * channel(2) + 0.0722 * channel(4)
}

/// 两色对比度（WCAG 定义）。
pub fn contrast_ratio(a: &str, b: &str) -> f64 {
    let (hi, lo) = {
        let (x, y) = (luminance(a), luminance(b));
        if x > y { (x, y) } else { (y, x) }
    };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_color::ALL_PRIMITIVES;

    /// L1 门：semantic 全引用 primitive（无孤儿 hex；加语义槽必须仍落在此集内）。
    #[test]
    fn semantic_resolves_to_primitive() {
        for theme in [LIGHT, DARK] {
            for v in [
                theme.surface,
                theme.ink,
                theme.accent,
                theme.clay_accent,
                theme.accent_active,
                theme.hairline,
                theme.hover,
                theme.state_success,
                theme.state_danger,
            ] {
                assert!(
                    ALL_PRIMITIVES.contains(&v),
                    "语义值不在 primitive 集内（漂移 hex）：{v}"
                );
            }
        }
        for g in NUCLEUS_GRADIENT {
            assert!(ALL_PRIMITIVES.contains(&g), "渐变引用漂移：{g}");
        }
    }

    /// L2 门：正文对比度 WCAG AA ≥ 4.5（亮/暗双档；实测 14.9/15.4）。
    #[test]
    fn text_contrast_aa() {
        let light = contrast_ratio(LIGHT.ink, LIGHT.surface);
        let dark = contrast_ratio(DARK.ink, DARK.surface);
        assert!(light >= 4.5, "亮档正文对比度不足：{light:.2}");
        assert!(dark >= 4.5, "暗档正文对比度不足：{dark:.2}");
    }

    /// 渐变纪律：三连有序且无霓虹位（首尾不同、中段为金；现场配新渐变无门可依 ⇒ 禁）。
    #[test]
    fn nucleus_gradient_pinned() {
        assert_eq!(NUCLEUS_GRADIENT, [NUCLEUS_200, GOLD_500, GOLD_700]);
    }
}
