//! # nt_neocode_img_stage —— 图片暂存 token 机＋预算（I2＋I5，图像簇）
//!
//! ## 吸收来源
//!
//! dsh-TUI `docs/architecture.en.md`「Image rendering budgets」＋
//! `docs/interaction.en.md`「Pasted files and staged image tokens」
//! （MIT，零逐字复制）。
//!
//! ## 熔炼判断
//!
//! transport 与 display 分离（SMELT §2 结论一）：neobot 读路
//! （`nt_vision`→`ImagePart`→`TranscriptItem.image`）解决"图怎么进模型"，
//! 本模块解决"图怎么上屏" —— 中间是**纯 token 模型**：
//!
//! - prompt 里永远无 base64、无路径，只有 `[Image #N]` token；
//! - token 是原子单位：caret 永不停留其内，退格/删除整枚移除；
//! - 手打 `[Image #N]` 无附件能力＝普通文本（关键反例，见测试）；
//! - 超 128 枚驱逐变 stale 占位（三处告警：点/提交/当命令参）。
//!
//! 预算（I5，先行于渲染器，G1）：
//!
//! | 项 | 值 | 出处 |
//! |---|---|---|
//! | 预览大边／上限 | 2048px／2,097,152px（8 MiB RGBA） | 上游 budgets 原文 |
//! | 缩略解码边 | 384 | 同上 |
//! | 插件图 | 1024 边／4 MiB | 同上 |
//! | 帧 | 16 MiB | 同上 |
//! | Sixel 输出 | 4 MiB | 同上 |
//! | 单检视编码原图／输入上限 | 64 MiB／64MP，无全尺寸 RGBA 缓存 | 同上 |
//! | 暂存驱逐 | 128 枚 | 上游 stale 占位原文 |
//!
//! 超预算只缩视口，不拉伸原像素（`fit_into` 只缩小；放大是预览层 zoom 的事）。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 暂存驱逐线：新 id 减旧 id达此数 ⇒ 旧 token 变 stale 占位。
pub const STALE_AFTER_IMAGES: usize = 128;

/// 预览大边（px）。
pub const PREVIEW_MAX_EDGE: u32 = 2048;
/// 预览像素上限（8 MiB RGBA）。
pub const PREVIEW_MAX_PIXELS: u64 = 2_097_152;
/// 缩略解码边（px）。
pub const THUMB_DECODE_EDGE: u32 = 384;
/// 插件图边上限（px）／字节上限。
pub const PLUGIN_MAX_EDGE: u32 = 1024;
pub const PLUGIN_MAX_BYTES: u64 = 4 * 1024 * 1024;
/// 帧预算（字节）。
pub const FRAME_MAX_BYTES: u64 = 16 * 1024 * 1024;
/// Sixel 输出预算（字节）。
pub const SIXEL_MAX_BYTES: u64 = 4 * 1024 * 1024;
/// 单检视编码原图上限（字节）／输入像素上限（MP 数）。
pub const ENCODED_MAX_BYTES: u64 = 64 * 1024 * 1024;
pub const INPUT_MAX_MEGAPIXELS: u64 = 64;

/// 缩放档（预览卡：Fit 起步；100% 为原像素；`+`/`-` 按档切）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomLevel {
    Fit,
    P100,
    P200,
    P400,
    P800,
}

impl ZoomLevel {
    /// 放大倍率（Fit 无固定倍率 ⇒ `None`）。
    pub fn factor(self) -> Option<u32> {
        match self {
            ZoomLevel::Fit => None,
            ZoomLevel::P100 => Some(1),
            ZoomLevel::P200 => Some(2),
            ZoomLevel::P400 => Some(4),
            ZoomLevel::P800 => Some(8),
        }
    }

    /// 下一档（`+`；P800 封顶，保持）。
    pub fn zoom_in(self) -> Self {
        match self {
            ZoomLevel::Fit | ZoomLevel::P100 => ZoomLevel::P200,
            ZoomLevel::P200 => ZoomLevel::P400,
            ZoomLevel::P400 | ZoomLevel::P800 => ZoomLevel::P800,
        }
    }

    /// 上一档（`-`；Fit 下无更小，保持 Fit）。
    pub fn zoom_out(self) -> Self {
        match self {
            ZoomLevel::Fit => ZoomLevel::Fit,
            ZoomLevel::P100 | ZoomLevel::P200 => ZoomLevel::Fit,
            ZoomLevel::P400 => ZoomLevel::P200,
            ZoomLevel::P800 => ZoomLevel::P400,
        }
    }
}

/// 保比适配：原图进盒子（letterbox，不拉伸；只缩小，放大归 zoom）。
///
/// 超预算（`PREVIEW_MAX_PIXELS`）⇒ 继续等比缩小（降视口，不拉伸原像素）。
/// 零宽高输入 ⇒ `(0, 0)`（调用方 fail-closed，不猜）。
pub fn fit_into(src_w: u32, src_h: u32, box_w: u32, box_h: u32) -> (u32, u32) {
    if src_w == 0 || src_h == 0 || box_w == 0 || box_h == 0 {
        return (0, 0);
    }
    let (mut w, mut h) = if src_w <= box_w && src_h <= box_h {
        (src_w, src_h)
    } else {
        let scale_w = box_w as f64 / src_w as f64;
        let scale_h = box_h as f64 / src_h as f64;
        let s = scale_w.min(scale_h);
        ((src_w as f64 * s) as u32, (src_h as f64 * s) as u32)
    };
    if w == 0 {
        w = 1;
    }
    if h == 0 {
        h = 1;
    }
    // 像素预算：等比压到线内
    let mut pixels = w as u64 * h as u64;
    while pixels > PREVIEW_MAX_PIXELS && w > 1 && h > 1 {
        w /= 2;
        h /= 2;
        pixels = w as u64 * h as u64;
    }
    (w, h)
}

/// token 是否已 stale（新 id 减旧 id 达驱逐线）。
pub fn is_stale(token_id: u32, newest_id: u32) -> bool {
    newest_id.saturating_sub(token_id) as usize >= STALE_AFTER_IMAGES
}

/// 文本是否为手打 `[Image #N]` 仿冒（无附件能力 ⇒ 普通文本）。
///
/// ★ 关键反例：长得像 token 不是 token —— 调用方须先查附件表，
/// 本函数只回答"形状像不像"（形状像＋表里无＝文本）。
pub fn looks_like_image_token(text: &str) -> bool {
    let t = text.trim();
    if !(t.starts_with("[Image #") && t.ends_with(']')) {
        return false;
    }
    let inner = &t["[Image #".len()..t.len() - 1];
    !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_steps_clamp_at_ends() {
        assert_eq!(ZoomLevel::Fit.zoom_in(), ZoomLevel::P200);
        assert_eq!(ZoomLevel::P800.zoom_in(), ZoomLevel::P800);
        assert_eq!(ZoomLevel::Fit.zoom_out(), ZoomLevel::Fit);
        assert_eq!(ZoomLevel::P800.zoom_out(), ZoomLevel::P400);
        assert_eq!(ZoomLevel::P400.zoom_out(), ZoomLevel::P200);
        assert_eq!(ZoomLevel::P200.zoom_out(), ZoomLevel::Fit);
        assert_eq!(ZoomLevel::Fit.factor(), None);
        assert_eq!(ZoomLevel::P100.factor(), Some(1));
    }

    #[test]
    fn fit_preserves_aspect_never_upscales() {
        // 小图进大盒：原样（放大归 zoom，不管 fit）
        assert_eq!(fit_into(100, 50, 800, 600), (100, 50));
        // 宽图压宽：等比
        let (w, h) = fit_into(1600, 900, 800, 600);
        assert_eq!((w, h), (800, 450));
        // 高图压高
        let (w, h) = fit_into(900, 1600, 800, 600);
        assert_eq!(h, 600);
        assert_eq!(w, 600 * 900 / 1600);
        // 零输入零盒 ⇒ (0,0)，不猜
        assert_eq!(fit_into(0, 50, 800, 600), (0, 0));
        assert_eq!(fit_into(100, 50, 0, 600), (0, 0));
    }

    #[test]
    fn fit_respects_pixel_budget() {
        // ★ 超预算只缩视口：8000×8000 进 2048 盒仍超 2M ⇒ 继续减半
        let (w, h) = fit_into(8000, 8000, 2048, 2048);
        assert!(w as u64 * h as u64 <= PREVIEW_MAX_PIXELS, "{w}×{h}");
        assert_eq!(w, h, "方形等比");
        // 预算常数即上游值（变异探针：改任一值即红）
        assert_eq!(PREVIEW_MAX_EDGE, 2048);
        assert_eq!(PREVIEW_MAX_PIXELS, 2_097_152);
        assert_eq!(THUMB_DECODE_EDGE, 384);
        assert_eq!(FRAME_MAX_BYTES, 16 * 1024 * 1024);
        assert_eq!(SIXEL_MAX_BYTES, 4 * 1024 * 1024);
    }

    #[test]
    fn stale_after_128() {
        assert!(!is_stale(1, 100));
        assert!(is_stale(1, 129));
        assert!(is_stale(1, 200));
        assert!(!is_stale(50, 30), "新 id 反超不算 stale（saturating）");
    }

    #[test]
    fn lookalike_without_attachment_is_text() {
        // ★ 形状像＋表里无＝文本（调用方须先查附件表，本函数只判形状）
        assert!(looks_like_image_token("[Image #3]"));
        assert!(looks_like_image_token("  [Image #12]  "));
        assert!(!looks_like_image_token("[Image #]"));
        assert!(!looks_like_image_token("[Image #x]"));
        assert!(!looks_like_image_token("Image #3"));
        assert!(!looks_like_image_token("see [Image #3] here"));
    }
}
