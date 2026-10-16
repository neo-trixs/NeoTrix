//! # nt_neocode_kitty —— Kitty 图形协议编码（W3-B13，图像簇）
//!
//! ## 吸收来源
//!
//! Kitty 图形协议（MIT，2026-10-15 实取）：终端↔应用间传输像素图像的
//! 控制序列协议。核心：DCS（Device Control String）`\x1b_P ... \x1b\\`
//! 封装 key=value 对，图像数据 base64 编码分块传输。
//!
//! ## 熔炼判断
//!
//! 本模块只编码（纯字节生成），不发送（I/O 归 bin 执行面）。
//! 编码正确性可单测钉住；真机渲染效果归 TTY 矩阵（16 格等实际 TTY）。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// Kitty DCS 起始序列（ESC + `_`）。
const DCS_START: &str = "\x1b_P";
/// Kitty DCS 终止序列（ESC + `\`）。
const DCS_END: &str = "\x1b\\";
/// 数据块大小上限（Kitty 协议规定 ≤4096 字节/块）。
const CHUNK_SIZE: usize = 4096;

/// 图像像素格式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KittyFormat {
    /// RGBA（f=32）。
    Rgba,
    /// RGB（f=24）。
    Rgb,
}

/// Kitty 传输头（DCS 控制序列）。
///
/// 参数：
/// - `width`、`height`：图像尺寸（像素）。
/// - `format`：像素格式。
/// - `chunk_id`：分块 ID（首块 0，后续递增；单块传 0）。
///
/// 返回完整 DCS 头序列（含终止符）。
///
/// # 示例
///
/// ```
/// use nt_neocode_rules::nt_neocode_kitty::{kitty_header, KittyFormat};
/// let header = kitty_header(100, 50, KittyFormat::Rgba, 0);
/// assert!(header.starts_with("\x1b_P"));
/// assert!(header.ends_with("\x1b\\"));
/// ```
pub fn kitty_header(width: u32, height: u32, format: KittyFormat, chunk_id: u32) -> String {
    let f = match format {
        KittyFormat::Rgba => 32,
        KittyFormat::Rgb => 24,
    };
    format!(
        "{DCS_START}f={f},a=T,s={width},v={height},i={chunk_id}{DCS_END}"
    )
}

/// Kitty 数据块（base64 编码 + DCS 封装）。
///
/// 参数：
/// - `data`：原始像素字节（调用方保证 ≤CHUNK_SIZE）。
/// - `chunk_id`：分块 ID（0=首块，后续递增）。
/// - `more`：是否还有后续块（`m=1` 表示有，`m=0` 表示末块）。
///
/// 返回完整 DCS 数据序列（含终止符）。
///
/// # 示例
///
/// ```
/// use nt_neocode_rules::nt_neocode_kitty::kitty_chunk;
/// let chunk = kitty_chunk(&[0u8; 16], 0, false);
/// assert!(chunk.starts_with("\x1b_P"));
/// assert!(chunk.contains("m=0"));
/// ```
pub fn kitty_chunk(data: &[u8], chunk_id: u32, more: bool) -> String {
    let m = if more { 1 } else { 0 };
    let encoded = base64_encode(data);
    format!("{DCS_START}f=32,a=T,m={m},i={chunk_id},data={encoded}{DCS_END}")
}

/// 计算总块数（向上取整）。
pub fn chunk_count(data_len: usize) -> usize {
    if data_len == 0 {
        1
    } else {
        (data_len + CHUNK_SIZE - 1) / CHUNK_SIZE
    }
}

// ============================================================================
// Base64 编码（手写，零新增依赖）
// ============================================================================

const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// 标准 base64 编码（无换行）。
fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ALPHABET[(triple >> 18) as usize & 0x3F] as char);
        out.push(B64_ALPHABET[(triple >> 12) as usize & 0x3F] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[(triple >> 6) as usize & 0x3F] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[triple as usize & 0x3F] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kitty_header_format() {
        let h = kitty_header(100, 50, KittyFormat::Rgba, 0);
        assert!(h.starts_with("\x1b_P"));
        assert!(h.contains("f=32"));
        assert!(h.contains("s=100"));
        assert!(h.contains("v=50"));
        assert!(h.contains("i=0"));
        assert!(h.ends_with("\x1b\\"));
    }

    #[test]
    fn kitty_header_rgb() {
        let h = kitty_header(200, 100, KittyFormat::Rgb, 1);
        assert!(h.contains("f=24"));
        assert!(h.contains("i=1"));
    }

    #[test]
    fn kitty_chunk_flags() {
        let c0 = kitty_chunk(&[0u8; 10], 0, true);
        assert!(c0.contains("m=1"));
        let c1 = kitty_chunk(&[0u8; 10], 1, false);
        assert!(c1.contains("m=0"));
        assert!(c1.contains("i=1"));
    }

    #[test]
    fn chunk_count_ceil() {
        assert_eq!(chunk_count(0), 1);
        assert_eq!(chunk_count(1), 1);
        assert_eq!(chunk_count(4096), 1);
        assert_eq!(chunk_count(4097), 2);
        assert_eq!(chunk_count(8192), 2);
    }

    #[test]
    fn base64_known_vectors() {
        // RFC 4648 测试向量
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }
}
