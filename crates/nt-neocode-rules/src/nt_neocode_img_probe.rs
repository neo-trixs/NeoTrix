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

// ============================================================================
// 运行时查询（B11 首个发送点：序列与回复解析的纯部）
// ============================================================================
//
// 分工（NTS：「判定归纯部，I/O 归执行面」）：本段只存**查询序列字节**与
// **回复解析**；真正把序列写进终端、读回复、走证据门的是执行面
// （`l1_action::nt_term_query`，TUI 启动期发送点）。
//
// 读窗纪律见 DESIGN-NEOCODE-TERM-QUERY-2026-10-18 §2：只读「内核已就绪」
// 的字节（mio 就绪门控），线程不滞留、不双读者。

/// DA1 查询：回答 `ESC [ ? … c`，参数 `4` = Sixel 图形。
pub const QUERY_DA1: &[u8] = b"\x1b[c";

/// Kitty 图形查询（`a=q` 探针）：回答 `ESC _ G i=31 ; OK ESC \`。
///
/// 载荷 `AAAA` = 3 字节零（`f=24` 三字节一像素 × `s=1,v=1`）——kitty 官方
/// 文档的规范例子；**支持图形协议的终端才会回答**，故这是直接证据
/// （不像键盘协议那样能把 foot 等「无图形」终端误判成有图形）。
pub const QUERY_KITTY: &[u8] = b"\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\";

/// `CSI 14 t`：回答 `ESC [ 4 ; 高 ; 宽 t`（文本区像素）。
pub const QUERY_TEXT_AREA_PX: &[u8] = b"\x1b[14t";

/// `CSI 16 t`：回答 `ESC [ 6 ; 高 ; 宽 t`（单 cell 像素）。
pub const QUERY_CELL_PX: &[u8] = b"\x1b[16t";

/// 一次查询窗要发送的全部序列（按序拼接；写一次 flush）。
pub fn term_query_bytes() -> Vec<u8> {
    let mut out = Vec::with_capacity(
        QUERY_DA1.len() + QUERY_KITTY.len() + QUERY_TEXT_AREA_PX.len() + QUERY_CELL_PX.len(),
    );
    out.extend_from_slice(QUERY_DA1);
    out.extend_from_slice(QUERY_KITTY);
    out.extend_from_slice(QUERY_TEXT_AREA_PX);
    out.extend_from_slice(QUERY_CELL_PX);
    out
}

/// DA1 回答里是否带 Sixel 参数（`4`）。
///
/// 逐字段**整值**比较（`?64c` 的 `64` 不算 `4`）；非 DA1 形状 ⇒ false。
pub fn da1_has_sixel(reply: &[u8]) -> bool {
    let Some(body) = reply
        .strip_prefix(b"\x1b[?")
        .and_then(|r| r.strip_suffix(b"c"))
    else {
        return false;
    };
    body.split(|b| *b == b';').any(|f| f == b"4")
}

/// Kitty APC 回答是否 `OK`（`ESC _ G i=… ; OK ESC \`；错误回复不以 OK 开头）。
pub fn kitty_reply_ok(reply: &[u8]) -> bool {
    let Some(body) = reply
        .strip_prefix(b"\x1b_G")
        .and_then(|r| r.strip_suffix(b"\x1b\\"))
    else {
        return false;
    };
    match body.splitn(2, |b| *b == b';').nth(1) {
        Some(msg) => msg.starts_with(b"OK"),
        None => false,
    }
}

/// 几何报告解析（`ESC [ 4|6 ; 高 ; 宽 t`）⇒ `(宽, 高)`。
///
/// 报告字段顺序是「高;宽」（xterm 反序），此处归一成 `(w, h)` 交还。
/// 首字段选型不校验（4/6 均可）——认领阶段的 [`crate::nt_neocode_input`]
/// 已按 `ReplyKind` 分流；本函数只做形状→数值。
pub fn pixel_report_dims(reply: &[u8]) -> Option<(u32, u32)> {
    let body = reply
        .strip_prefix(b"\x1b[")
        .and_then(|r| r.strip_suffix(b"t"))?;
    let mut it = body.split(|b| *b == b';');
    let _kind = it.next()?;
    let parse = |s: &[u8]| -> Option<u32> {
        if s.is_empty() || !s.iter().all(|b| b.is_ascii_digit()) {
            return None;
        }
        std::str::from_utf8(s).ok()?.parse().ok()
    };
    let h = parse(it.next()?)?;
    let w = parse(it.next()?)?;
    if it.next().is_some() || w == 0 || h == 0 {
        return None;
    }
    Some((w, h))
}

/// 预览卡图像占位计算（I4；纯函数）：由图像像素、cell 像素与卡内可用
/// cell 数算出 kitty `c`/`r`（列/行）参数。
///
/// - `zoom_pct = None`（Fit）：**等比收进** `max_cells`，不上采样
///   （小图保持原生大小——放大成糊图不是"fit"）；
/// - `Some(p)`：按原生 cell 数的 `p%` 缩放（100/200/400/800），仍箍在
///   `max_cells` 内（防溢出卡片压到别的文字）。
pub fn preview_cells(
    img_px: (u32, u32),
    cell_px: (u32, u32),
    max_cells: (u16, u16),
    zoom_pct: Option<u16>,
) -> (u16, u16) {
    let (cw, ch) = (cell_px.0.max(1) as u64, cell_px.1.max(1) as u64);
    let (mc, mr) = (max_cells.0.max(1) as u64, max_cells.1.max(1) as u64);
    let c0 = ((img_px.0 as u64 + cw - 1) / cw).max(1);
    let r0 = ((img_px.1 as u64 + ch - 1) / ch).max(1);
    let (c, r) = match zoom_pct {
        None => {
            // 等比收进：k 为 千分比，上限 1000（不上采样）。
            let k = ((mc * 1000) / c0).min((mr * 1000) / r0).min(1000);
            (((c0 * k) / 1000).max(1), ((r0 * k) / 1000).max(1))
        }
        Some(p) => {
            let p = p.max(1) as u64;
            (((c0 * p) / 100).max(1), ((r0 * p) / 100).max(1))
        }
    };
    (c.min(mc).min(u16::MAX as u64) as u16, r.min(mr).min(u16::MAX as u64) as u16)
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

    // ── 运行时查询（B11 首发送点纯部） ───────────────────────────────────

    #[test]
    fn query_bytes_carry_all_four_sequences() {
        let q = term_query_bytes();
        // 四条查询按序都在（DA1 / kitty APC / 14t / 16t），且 kitty 查询
        // 在 DA1 之后（kitty 官方「先图形后 DA1」惯例无害；此处只钉成分）。
        assert!(q.starts_with(QUERY_DA1));
        assert_eq!(
            q,
            [QUERY_DA1, QUERY_KITTY, QUERY_TEXT_AREA_PX, QUERY_CELL_PX].concat()
        );
        assert!(q.windows(QUERY_KITTY.len()).any(|w| w == QUERY_KITTY));
        assert!(q.windows(QUERY_TEXT_AREA_PX.len()).any(|w| w == QUERY_TEXT_AREA_PX));
        assert!(q.windows(QUERY_CELL_PX.len()).any(|w| w == QUERY_CELL_PX));
    }

    #[test]
    fn da1_sixel_flag_is_whole_field_match() {
        assert!(da1_has_sixel(b"\x1b[?62;4c"), "带 4 参数");
        assert!(da1_has_sixel(b"\x1b[?4c"), "单参数 4");
        assert!(!da1_has_sixel(b"\x1b[?64c"), "64 ≠ 4（整值比较，非子串）");
        assert!(!da1_has_sixel(b"\x1b[?62;1;6c"));
        assert!(!da1_has_sixel(b"\x1b[>0;276;0c"), "DA2 形状不算");
        assert!(!da1_has_sixel(b"junk"));
    }

    #[test]
    fn kitty_ok_reply_detection() {
        assert!(kitty_reply_ok(b"\x1b_Gi=31;OK\x1b\\"));
        assert!(kitty_reply_ok(b"\x1b_G;OK\x1b\\"), "无 id 也认");
        assert!(!kitty_reply_ok(b"\x1b_Gi=31;ENOENT:no such file\x1b\\"), "错误回复");
        assert!(!kitty_reply_ok(b"\x1b_Gi=31\x1b\\"), "无消息体");
        assert!(!kitty_reply_ok(b"\x1b_Gi=31;OK"), "缺 ST");
    }

    #[test]
    fn pixel_report_dims_normalizes_height_width() {
        // 报告是「高;宽」，交还归一成 (宽, 高)。
        assert_eq!(pixel_report_dims(b"\x1b[4;768;1024t"), Some((1024, 768)));
        assert_eq!(pixel_report_dims(b"\x1b[6;16;8t"), Some((8, 16)));
        assert_eq!(pixel_report_dims(b"\x1b[6;16t"), None, "字段不齐");
        assert_eq!(pixel_report_dims(b"\x1b[6;16;8;1t"), None, "多余字段");
        assert_eq!(pixel_report_dims(b"\x1b[6;0;8t"), None, "零非法");
        assert_eq!(pixel_report_dims(b"junk"), None);
    }

    #[test]
    fn preview_cells_fit_never_upscales_and_clamps() {
        let cell = (8, 16);
        // 16×32 像素 = 2×2 cell；Fit 在 10×5 内 ⇒ 不上采样，原生 2×2。
        assert_eq!(preview_cells((16, 32), cell, (10, 5), None), (2, 2));
        // 大图 Fit：800×800 像素 ⇒ 原生 100×50 cell，收进 20×20 ⇒ 收敛且保比。
        let (c, r) = preview_cells((800, 800), cell, (20, 20), None);
        assert!(c <= 20 && r <= 20, "箍在卡内: {c}×{r}");
        assert!(c >= r, "宽图宽向不缩反（保比）: {c}×{r}");
        // 缩放：100% = 原生 cell（受箍）；200% 常为 2 倍（未逾箍时）。
        assert_eq!(preview_cells((16, 32), cell, (10, 5), Some(100)), (2, 2));
        assert_eq!(preview_cells((16, 32), cell, (10, 5), Some(200)), (4, 4));
        // 逾箍仍箍住（绝不溢出卡片）。
        assert_eq!(preview_cells((160, 160), cell, (6, 6), Some(800)), (6, 6));
        // 退化输入不 panic：1×1 像素 ⇒ 至少 1×1 cell。
        assert_eq!(preview_cells((1, 1), (0, 0), (10, 5), None), (1, 1));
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
    img_preview_sized(backend, filename, png, image_id, None)
}

/// 同上，但 Kitty 路的发射帧带 `c=`/`r=`（列/行 cell 数）——预览卡按卡片
/// 几何缩放的入口。`cells = None` 时与 [`img_preview`] 逐字节相同。
pub fn img_preview_sized(
    backend: GraphicsBackend,
    filename: &str,
    png: &[u8],
    image_id: u32,
    cells: Option<(u16, u16)>,
) -> ImgPreview {
    let Some((w, h)) = png_dims(png) else {
        return ImgPreview::NotPng;
    };
    match backend {
        GraphicsBackend::Kitty => ImgPreview::KittyFrames(
            super::nt_neocode_kitty::nt_kitty_transmit_png_sized(png, image_id, cells),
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
