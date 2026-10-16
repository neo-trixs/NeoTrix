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

// ============================================================================
// 环境证据组装（P-PICKER-PROTO：ratatui-image Picker 两阶段之 env 猜）
// ============================================================================

/// 环境证据（调用方从进程环境读值填入；本函数只判形状，可合成夹具全覆盖）。
///
/// ⚠️ 刻意没有 `TERM_PROGRAM` 字段：Ghostty/WezTerm/iTerm.app 一律走运行时
/// query（env 猜错的代价是像素垃圾）。要加程序名词典，先补"猜错回退"专测。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnvEvidence<'a> {
    /// `$TERM`。
    pub term: &'a str,
    /// `$TMUX` 非空。
    pub tmux: bool,
}

/// env 猜结果：`TermCaps` 初值＋是否仍需运行时 query。
///
/// 保守律（ratatui-image"先 env 猜，猜不中再 query"同律＋我方收紧）：
///
/// - `dumb` ⇒ 全 false 且不再 query（问也白问）；
/// - 复用器（`$TMUX`／`screen*`／`tmux*`）⇒ `multiplexer` 置位；
/// - 只有 `TERM == "xterm-kitty"` 才敢 env 直断 Kitty —— Ghostty/WezTerm/iTerm
///   一律走运行时 query（env 猜错的代价是像素垃圾，保守赢）；
/// - Sixel 永不 env 直断（foot/mlterm 也不猜，同上理由）；
/// - 其余 ⇒ 运行时 query（探针执行面，bin 侧；100ms 级超时见 termbg 同律）。
pub fn caps_from_env(ev: &EnvEvidence<'_>) -> (TermCaps, bool) {
    let term = ev.term.trim();
    if term == "dumb" {
        return (TermCaps::fallback(), false);
    }
    let multiplexer =
        ev.tmux || term.starts_with("screen") || term.starts_with("tmux");
    if multiplexer {
        let mut caps = TermCaps::fallback();
        caps.multiplexer = true;
        return (caps, false);
    }
    if term == "xterm-kitty" {
        let mut caps = TermCaps::fallback();
        caps.kitty_ok = true;
        return (caps, false);
    }
    (TermCaps::fallback(), true)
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

    // ── 环境证据（P-PICKER-PROTO） ──────────────────────────────────────

    fn env(term: &str, tmux: bool) -> EnvEvidence<'_> {
        EnvEvidence { term, tmux }
    }

    #[test]
    fn dumb_never_queries() {
        let (caps, query) = caps_from_env(&env("dumb", false));
        assert_eq!(caps, TermCaps::fallback());
        assert!(!query, "哑终端问也白问");
    }

    #[test]
    fn multiplexer_forces_fallback_without_query() {
        // ★ 三路复用器证据（变异探针：删任一路即红）
        for (term, tmux) in [("xterm-256color", true), ("screen-256color", false), ("tmux-256color", false)] {
            let (caps, query) = caps_from_env(&env(term, tmux));
            assert!(caps.multiplexer, "{term}");
            assert_eq!(select_backend(&caps), GraphicsBackend::TextFallback);
            assert!(!query, "复用器内不再 query（像素序列不可靠）");
        }
    }

    #[test]
    fn only_xterm_kitty_asserts_kitty() {
        let (caps, query) = caps_from_env(&env("xterm-kitty", false));
        assert!(caps.kitty_ok);
        assert!(!query);
        // Ghostty/WezTerm/iTerm 一律走运行时 query（env 不猜，像素垃圾代价）
        for term in ["xterm-ghostty", "wezterm", "xterm-256color", "foot", "mlterm"] {
            let (caps, query) = caps_from_env(&env(term, false));
            assert!(!caps.kitty_ok && !caps.sixel_ok, "{term} 不 env 直断");
            assert!(query, "{term} 需运行时 query");
        }
    }
}

// ============================================================================
// 文本回退元数据卡（图形路全败时的降级渲染）
// ============================================================================

/// 图像元数据（调用方从文件头探测填入；本函数只格式化）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageMeta {
    /// 文件名（含扩展名）。
    pub filename: String,
    /// 像素宽。
    pub width: u32,
    /// 像素高。
    pub height: u32,
    /// 像素格式（如 "RGBA"、"RGB"）。
    pub format: String,
}

/// 文本回退卡（多行字符串，布局占位与图形路同高）。
///
/// 回退不是"不显示"，是"显示元数据"——文件名/尺寸/格式三要素齐全，
/// 用户至少知道"这里有一张图，多大，什么格式"。
///
/// # 示例
///
/// ```
/// use nt_neocode_rules::nt_neocode_img_probe::{image_meta, text_fallback_card};
/// let meta = image_meta("photo.png", 1920, 1080, "RGBA");
/// let card = text_fallback_card(&meta, 40);
/// assert!(card.contains("photo.png"));
/// assert!(card.contains("1920×1080"));
/// ```
pub fn text_fallback_card(meta: &ImageMeta, max_width: u16) -> String {
    let w = max_width as usize;
    let border: String = format!("┌{}┐", "─".repeat(w.saturating_sub(2)));
    let blank = format!("│{:width$}│", "", width = w.saturating_sub(2));
    let size_line = format!("{}×{}", meta.width, meta.height);
    let size = format!("│ {:<width$} │", size_line, width = w.saturating_sub(4));
    let fmt = format!("│ {:<width$} │", meta.format, width = w.saturating_sub(4));
    let name = format!("│ {:<width$} │", meta.filename, width = w.saturating_sub(4));
    let bottom = format!("└{}┘", "─".repeat(w.saturating_sub(2)));
    format!("{border}\n{name}\n{size}\n{fmt}\n{blank}\n{bottom}")
}

/// 构造 `ImageMeta`（调用方探测后填入）。
pub fn image_meta(filename: &str, width: u32, height: u32, format: &str) -> ImageMeta {
    ImageMeta {
        filename: filename.to_string(),
        width,
        height,
        format: format.to_string(),
    }
}

/// PNG 尺寸探针（P1-3：只读 IHDR 宽高，不校验 CRC／完整性 ——
/// 完整性是渲染终端的事，本函数只回答"是不是 PNG＋多大"）。
///
/// 形状：8 字节签名＋`IHDR` 块（长度 13 BE＋`IHDR`＋宽 BE＋高 BE）。
/// 短于 26 字节／签名错／首块非 IHDR／长度≠13 ⇒ `None`（调用方按非 PNG 报错，不猜）。
pub fn png_dims(png: &[u8]) -> Option<(u32, u32)> {
    const SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if png.len() < 26 || png[0..8] != SIG[..] {
        return None;
    }
    let len = u32::from_be_bytes([png[8], png[9], png[10], png[11]]);
    if len != 13 || &png[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
    if w == 0 || h == 0 {
        return None;
    }
    Some((w, h))
}

/// 预览输出（三选一，调用方直接写 stdout）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImgPreview {
    /// Kitty 帧序列（按序直写，无多余换行）。
    KittyFrames(Vec<String>),
    /// 文本回退卡（含未建 Sixel 编码器的注记位）。
    TextCard(String),
    /// 非 PNG 输入（调用方按用法错返回，不静默）。
    NotPng,
}

/// 图片预览路由（P1-3：`nt_kitty_transmit_png` 首个生产消费者）。
///
/// - `Kitty` ⇒ 发射帧；`TextFallback` ⇒ 回退卡；
/// - `Sixel` ⇒ 回退卡＋注记（编码器未建，不冒充发射）；
/// - 非 PNG ⇒ `NotPng`。
///
/// # 示例
///
/// ```
/// use nt_neocode_rules::nt_neocode_img_probe::{img_preview, GraphicsBackend, ImgPreview};
/// let png = [
///     0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A,
///     0, 0, 0, 13, b'I', b'H', b'D', b'R',
///     0, 0, 0, 2, 0, 0, 0, 3, 8, 6, 0, 0, 0,
/// ];
/// let out = img_preview(GraphicsBackend::Kitty, "a.png", &png, 7);
/// assert!(matches!(out, ImgPreview::KittyFrames(ref f) if f.len() == 1 && f[0].contains("i=7")), "{out:?}");
/// ```
pub fn img_preview(
    backend: GraphicsBackend,
    filename: &str,
    png: &[u8],
    image_id: u32,
) -> ImgPreview {
    let Some((w, h)) = png_dims(png) else {
        return ImgPreview::NotPng;
    };
    match backend {
        GraphicsBackend::Kitty => ImgPreview::KittyFrames(
            super::nt_neocode_kitty::nt_kitty_transmit_png(png, image_id),
        ),
        GraphicsBackend::TextFallback => {
            ImgPreview::TextCard(text_fallback_card(&image_meta(filename, w, h, "PNG"), 40))
        }
        GraphicsBackend::Sixel => ImgPreview::TextCard(format!(
            "{}\n(sixel 注记：编码器未建，按文本回退)",
            text_fallback_card(&image_meta(filename, w, h, "PNG"), 40)
        )),
    }
}

#[cfg(test)]
mod fallback_tests {
    use super::*;

    #[test]
    fn text_fallback_card_contains_all_fields() {
        let meta = image_meta("photo.png", 1920, 1080, "RGBA");
        let card = text_fallback_card(&meta, 40);
        assert!(card.contains("photo.png"), "got: {card}");
        assert!(card.contains("1920"), "got: {card}");
        assert!(card.contains("1080"), "got: {card}");
        assert!(card.contains("RGBA"), "got: {card}");
    }

    #[test]
    fn text_fallback_card_respects_max_width() {
        let meta = image_meta("a.png", 10, 10, "RGB");
        let card = text_fallback_card(&meta, 20);
        for line in card.lines() {
            assert!(line.chars().count() <= 21, "line too wide: {line}");
        }
    }

    #[test]
    fn image_meta_fields() {
        let m = image_meta("x.jpg", 100, 200, "RGB");
        assert_eq!(m.filename, "x.jpg");
        assert_eq!(m.width, 100);
        assert_eq!(m.height, 200);
        assert_eq!(m.format, "RGB");
    }

    fn tiny_png(w: u32, h: u32) -> Vec<u8> {
        let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        v.extend_from_slice(&13u32.to_be_bytes());
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0]);
        v
    }

    #[test]
    fn png_dims_reads_ihdr() {
        assert_eq!(png_dims(&tiny_png(2, 3)), Some((2, 3)));
        // 坏签名／截断／非 IHDR／零尺寸 ⇒ None（不猜）。
        assert_eq!(png_dims(b"not a png at all.............."), None);
        assert_eq!(png_dims(&tiny_png(2, 3)[..10]), None);
        let mut bad = tiny_png(2, 3);
        bad[12..16].copy_from_slice(b"IDAT");
        assert_eq!(png_dims(&bad), None);
        assert_eq!(png_dims(&tiny_png(0, 3)), None);
    }

    #[test]
    fn img_preview_routes_by_backend() {
        // ★ P1-3 接线证明：Kitty 发射／回退成卡／Sixel 注记／非 PNG 拒。
        let png = tiny_png(2, 3);
        let out = img_preview(GraphicsBackend::Kitty, "a.png", &png, 7);
        assert!(
            matches!(out, ImgPreview::KittyFrames(ref f) if f[0].contains("i=7")),
            "kitty 应发射: {out:?}"
        );
        let out = img_preview(GraphicsBackend::TextFallback, "a.png", &png, 7);
        assert!(
            matches!(out, ImgPreview::TextCard(ref c) if c.contains("a.png") && c.contains("2×3")),
            "回退应成卡: {out:?}"
        );
        let out = img_preview(GraphicsBackend::Sixel, "a.png", &png, 7);
        assert!(
            matches!(out, ImgPreview::TextCard(ref c) if c.contains("sixel 注记")),
            "sixel 无编码器，只注记: {out:?}"
        );
        assert_eq!(
            img_preview(GraphicsBackend::Kitty, "a.png", b"junk", 7),
            ImgPreview::NotPng
        );
    }
}
