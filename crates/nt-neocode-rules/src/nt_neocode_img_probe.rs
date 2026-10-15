//! # nt_neocode_img_probe —— 图形能力探针判定表（I1，图像簇）
//!
//! ## 吸收来源
//!
//! dsh-TUI `docs/architecture.en.md`「Image rendering budgets」＋
//! `docs/interaction.en.md` 图片预览卡（MIT，零逐字复制）：Kitty 图形／Sixel
//! 探针＋cell 几何实测或保守默认＋multiplexer/无障碍/行内一律文本回退。
//!
//! ## 熔炼判断
//!
//! 本模块只存**判定表**（纯数据）：给定终端能力证据，回答"走哪条渲染路"。
//! 真探针（发 Kitty 查询序列、读 cell 几何）是 I/O，归 bin 执行面 ——
//! 探针跑完把证据填进 [`TermCaps`]，判定走 [`select_backend`]。
//! 全败 ⇒ 文本回退（布局占位不变，见 I3；回退不是"不显示"，是"显示元数据"）。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 图形后端（三选一）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsBackend {
    /// Kitty 图形协议（HiDPI 按 cell 物理像素缩放，见 I3）。
    Kitty,
    /// Sixel（256 色量化注记：100% 指空间像素，非无损色）。
    Sixel,
    /// 文本回退（元数据卡；布局占位与图形路同高）。
    TextFallback,
}

/// 终端能力证据（探针执行面填写，本表只读）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermCaps {
    /// Kitty 图形探针成功。
    pub kitty_ok: bool,
    /// Sixel 探针成功。
    pub sixel_ok: bool,
    /// 复用器会话（tmux/screen：像素序列不可靠）。
    pub multiplexer: bool,
    /// 行内模式（滚动/选择归终端）。
    pub inline_mode: bool,
    /// 无障碍模式（读屏：图形无意义）。
    pub accessibility: bool,
}

impl TermCaps {
    /// 全败回退态（未知终端的保守初值）。
    pub fn fallback() -> Self {
        Self {
            kitty_ok: false,
            sixel_ok: false,
            multiplexer: false,
            inline_mode: false,
            accessibility: false,
        }
    }
}

/// 选路：复用器/行内/无障碍一律回退；否则 Kitty 优先于 Sixel。
///
/// ★ 顺序即优先级（Kitty＞Sixel＞文本），变异探针见测试。
pub fn select_backend(caps: &TermCaps) -> GraphicsBackend {
    if caps.multiplexer || caps.inline_mode || caps.accessibility {
        return GraphicsBackend::TextFallback;
    }
    if caps.kitty_ok {
        return GraphicsBackend::Kitty;
    }
    if caps.sixel_ok {
        return GraphicsBackend::Sixel;
    }
    GraphicsBackend::TextFallback
}

/// 实测 cell 几何（宽×高，像素）；`None` ⇒ 保守默认。
///
/// 保守默认 8×16（我方取值；上游只说"conservative default"未公开数值，
/// 如实注记）。回退路不消费几何（文本卡无像素运算），但调用方仍可传默认。
pub fn cell_geometry_or_default(measured: Option<(u32, u32)>) -> (u32, u32) {
    match measured {
        Some((w, h)) if w > 0 && h > 0 => (w, h),
        _ => (8, 16),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_caps_select_text() {
        assert_eq!(select_backend(&TermCaps::fallback()), GraphicsBackend::TextFallback);
    }

    #[test]
    fn kitty_beats_sixel() {
        // ★ 优先级：Kitty＞Sixel（变异探针：调换即红）
        let caps = TermCaps { kitty_ok: true, sixel_ok: true, ..TermCaps::fallback() };
        assert_eq!(select_backend(&caps), GraphicsBackend::Kitty);
        let caps = TermCaps { kitty_ok: false, sixel_ok: true, ..TermCaps::fallback() };
        assert_eq!(select_backend(&caps), GraphicsBackend::Sixel);
    }

    #[test]
    fn hostile_environments_force_fallback() {
        // ★ 复用器/行内/无障碍：探针再成功也回退
        for caps in [
            TermCaps { multiplexer: true, kitty_ok: true, sixel_ok: true, ..TermCaps::fallback() },
            TermCaps { inline_mode: true, kitty_ok: true, ..TermCaps::fallback() },
            TermCaps { accessibility: true, kitty_ok: true, ..TermCaps::fallback() },
        ] {
            assert_eq!(select_backend(&caps), GraphicsBackend::TextFallback);
        }
    }

    #[test]
    fn geometry_default_and_passthrough() {
        assert_eq!(cell_geometry_or_default(None), (8, 16));
        assert_eq!(cell_geometry_or_default(Some((0, 0))), (8, 16), "零几何非法");
        assert_eq!(cell_geometry_or_default(Some((10, 20))), (10, 20));
    }
}
