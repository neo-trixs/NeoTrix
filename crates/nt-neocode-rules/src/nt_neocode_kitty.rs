//! # nt_neocode_kitty —— Kitty 图形协议编码（W3-B13，图像簇）
//!
//! ## 吸收来源（2026-10-16 外部复核）
//!
//! - Kitty 官方协议文档（`sw.kovidgoyal.net/kitty/graphics-protocol/`）：
//!   图形转义是 APC（`ESC _ G … ESC \`），控制部为逗号分隔 `k=v`，载荷为
//!   base64；首帧带全量控制、后续帧只带 `m`；分块 ≤4096 字节、非末块 4 对齐。
//! - kitty `tools/tui/graphics/command_test.go::test_chunked_payload`：
//!   编码→分帧→重组→解码→比对原载荷（本模块 round-trip 测试与之同构）。
//! - Ghostty `graphics_command.zig` 解析器测试、terminfo.dev「parser
//!   correctness vs rendering correctness」二分：无头环境能证到传输正确性；
//!   光子级像素渲染仍需 Kitty 类真机（TTY 矩阵 T6 如实标注，不冒充）。
//!
//! ## 2026-10-16 勘误（外部复核挖出的真 bug）
//!
//! 旧版三处违 spec：误用 DCS 帧（`ESC _ P` —— 那是 Sixel 的帧形）＋
//! 自造 `data=` 键（协议无此键，载荷在 `;` 之后）＋按原始字节分块
//! （base64 后单帧超 4096）。已按上源重写；旧 API（`kitty_header`／
//! `kitty_chunk`／`chunk_count`／`KittyFormat`）零生产调用方，整体替换不留死码。
//!
//! ## 熔炼判断
//!
//! 本模块只编码（纯字节生成），不发送（I/O 归未来预览渲染器；
//! 无消费者不硬接 —— dscode 吸收同例：`ABSORPTION-DSCODE-2026-10-16.md`）。
//! 编码正确性单测钉住；真机渲染效果归 TTY 矩阵。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// Kitty APC 起始（`ESC _ G`）。
const APC_START: &str = "\x1b_G";
/// APC 终止（ST：`ESC \`）。
const APC_END: &str = "\x1b\\";
/// 单帧载荷上限（协议规定 ≤4096 字节；4096 本身 4 对齐）。
const PAYLOAD_LIMIT: usize = 4096;

/// PNG 直传＋显示（`a=T,f=100`），按协议分帧。
///
/// - `png`：完整 PNG 文件字节（调用方保证 PNG 合法；空输入产单空帧，不陷阱）。
/// - `image_id`：图像 id（`i=`；0 由终端分配，>0 显式命名）。
///
/// 返回按序帧序列：首帧带全量控制（`a=T,f=100,i=,m=`），后续帧只带 `m=`。
/// 载荷先整体 base64 再切分：单帧 ≤4096 字符，非末帧为 4 的倍数。
///
/// # 示例
///
/// ```
/// use nt_neocode_rules::nt_neocode_kitty::nt_kitty_transmit_png;
/// let frames = nt_kitty_transmit_png(b"fakepng", 7);
/// assert_eq!(frames.len(), 1);
/// assert!(frames[0].starts_with("\x1b_G"));
/// assert!(frames[0].ends_with("\x1b\\"));
/// assert!(frames[0].contains("a=T"));
/// assert!(frames[0].contains("f=100"));
/// assert!(frames[0].contains("m=0"));
/// ```
pub fn nt_kitty_transmit_png(png: &[u8], image_id: u32) -> Vec<String> {
    nt_kitty_transmit_png_sized(png, image_id, None)
}

/// 同上，但首帧控制部带 `c=`/`r=`（列/行 cell 数）——预览卡按卡片几何缩放用。
///
/// `cells = None` 时与 [`nt_kitty_transmit_png`] 逐字节相同；`Some((c, r))`
/// 时首帧控制为 `a=T,f=100,i=,c=,r=,m=`（kitty 放置尺寸参数）。
pub fn nt_kitty_transmit_png_sized(
    png: &[u8],
    image_id: u32,
    cells: Option<(u16, u16)>,
) -> Vec<String> {
    let encoded = base64_encode(png);
    let mut chunks: Vec<&str> = Vec::new();
    if encoded.is_empty() {
        chunks.push("");
    } else {
        let mut rest = encoded.as_str();
        while !rest.is_empty() {
            let take = rest.len().min(PAYLOAD_LIMIT);
            // 非末帧必须 4 对齐（base64 量子）；末帧可余。
            // PAYLOAD_LIMIT 为 4 的倍数 ⇒ 非末帧 take 恒 4096，对齐为恒等；
            // 取模写法把不变量钉在代码里（改 LIMIT 即此处先红）。
            let mut n = take;
            if take != rest.len() {
                n = take - take % 4;
                if n == 0 {
                    n = take;
                }
            }
            chunks.push(&rest[..n]);
            rest = &rest[n..];
        }
    }
    let total = chunks.len();
    let size = match cells {
        Some((c, r)) => format!(",c={},r={}", c.max(1), r.max(1)),
        None => String::new(),
    };
    chunks
        .iter()
        .enumerate()
        .map(|(idx, payload)| {
            let m = if idx + 1 == total { 0 } else { 1 };
            if idx == 0 {
                format!("{APC_START}a=T,f=100,i={image_id}{size},m={m};{payload}{APC_END}")
            } else {
                format!("{APC_START}m={m};{payload}{APC_END}")
            }
        })
        .collect()
}

// ============================================================================
// Base64 编码（手写，零新增依赖）
// ============================================================================

const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// 标准 base64 编码（无换行）。
fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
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

    /// 测试专用 base64 解码（与编码器独立手写；生产段无解码需求，不进生产）。
    fn base64_decode(input: &str) -> Vec<u8> {
        let val = |c: u8| -> u32 {
            match c {
                b'A'..=b'Z' => (c - b'A') as u32,
                b'a'..=b'z' => (c - b'a' + 26) as u32,
                b'0'..=b'9' => (c - b'0' + 52) as u32,
                b'+' => 62,
                b'/' => 63,
                _ => 0,
            }
        };
        let bytes = input.as_bytes();
        let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
        for quad in bytes.chunks(4) {
            let pad = quad.iter().filter(|&&c| c == b'=').count();
            let n = (val(quad[0]) << 18)
                | (val(*quad.get(1).unwrap_or(&b'A')) << 12)
                | (val(*quad.get(2).unwrap_or(&b'A')) << 6)
                | val(*quad.get(3).unwrap_or(&b'A'));
            out.push((n >> 16) as u8);
            if pad < 2 {
                out.push((n >> 8) as u8);
            }
            if pad < 1 {
                out.push(n as u8);
            }
        }
        out
    }

    /// 拆一帧 →（控制部， 载荷）。帧形不对即 panic（测试段允许）。
    fn split_frame(frame: &str) -> (String, String) {
        assert!(frame.starts_with(APC_START), "非 APC 起始: {frame:?}");
        assert!(frame.ends_with(APC_END), "非 ST 终止: {frame:?}");
        let inner = &frame[APC_START.len()..frame.len() - APC_END.len()];
        let (ctl, payload) = inner.split_once(';').expect("缺 ; 分隔");
        (ctl.to_string(), payload.to_string())
    }

    #[test]
    fn transmit_single_frame_shape() {
        let frames = nt_kitty_transmit_png(b"fakepng", 7);
        assert_eq!(frames.len(), 1);
        let (ctl, payload) = split_frame(&frames[0]);
        assert!(ctl.contains("a=T"), "ctl={ctl}");
        assert!(ctl.contains("f=100"), "ctl={ctl}");
        assert!(ctl.contains("i=7"), "ctl={ctl}");
        assert!(ctl.contains("m=0"), "ctl={ctl}");
        assert_eq!(base64_decode(&payload), b"fakepng");
    }

    #[test]
    fn transmit_chunks_obey_limits() {
        // 9000 原始字节 → base64 12000 字符 → 4096＋4096＋3808 三帧。
        let png = vec![0x42u8; 9000];
        let frames = nt_kitty_transmit_png(&png, 3);
        assert_eq!(frames.len(), 3);
        let mut chain = String::new();
        for (idx, f) in frames.iter().enumerate() {
            let (ctl, payload) = split_frame(f);
            assert!(payload.len() <= PAYLOAD_LIMIT, "帧{idx}超限");
            if idx == 0 {
                assert!(ctl.contains("a=T") && ctl.contains("f=100"), "首帧全量控制: {ctl}");
                assert!(ctl.contains("m=1"), "首帧 m=1: {ctl}");
            } else {
                // 后续帧只带 m（变异探针：多带任一键即红）
                assert_eq!(ctl, if idx + 1 == frames.len() { "m=0" } else { "m=1" }, "续帧超带: {ctl}");
            }
            if idx + 1 != frames.len() {
                assert_eq!(payload.len() % 4, 0, "非末帧须 4 对齐");
            }
            chain.push_str(&payload);
        }
        assert_eq!(base64_decode(&chain), png, "重组解码须还原原字节");
    }

    #[test]
    fn transmit_round_trip_matches_kitty_pattern() {
        // 同构 kitty test_chunked_payload：边界长度全覆盖往返。
        for len in [0usize, 1, 2, 3, 100, 3000, 3072, 3073, 4096, 9000, 12345] {
            let png: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            let frames = nt_kitty_transmit_png(&png, 1);
            let mut chain = String::new();
            for (idx, f) in frames.iter().enumerate() {
                let (ctl, payload) = split_frame(f);
                let last = idx + 1 == frames.len();
                assert!(ctl.contains(if last { "m=0" } else { "m=1" }), "len={len} 帧{idx}: {ctl}");
                assert!(payload.len() <= PAYLOAD_LIMIT, "len={len} 帧{idx}超限");
                chain.push_str(&payload);
            }
            assert_eq!(base64_decode(&chain), png, "len={len} 往返失真");
        }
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

    #[test]
    fn base64_decode_round_trip() {
        // 解码器自证：编码→解码恒等（与上游实现独立）。
        for s in [b"".as_slice(), b"a", b"ab", b"abc", b"hello world", &[0u8, 255, 16, 32]] {
            assert_eq!(base64_decode(&base64_encode(s)), s);
        }
    }

    #[test]
    fn sized_transmit_puts_c_r_in_first_control_only() {
        // 预览卡几何：首帧带 c=/r=，后续帧仍只带 m=（协议：控制只在首帧）。
        let png: Vec<u8> = (0..9000u32).map(|i| (i % 251) as u8).collect();
        let frames = nt_kitty_transmit_png_sized(&png, 7, Some((12, 5)));
        assert!(frames.len() >= 2, "9000B 应分帧");
        let (ctl, _) = split_frame(&frames[0]);
        assert!(ctl.contains("c=12") && ctl.contains("r=5"), "首帧控制: {ctl}");
        assert!(ctl.contains("a=T") && ctl.contains("f=100") && ctl.contains("i=7"));
        for f in &frames[1..] {
            let (ctl, _) = split_frame(f);
            assert!(!ctl.contains("c=") && !ctl.contains("r="), "后续帧不带尺寸: {ctl}");
        }
        // None ⇒ 与旧 API 逐字节相同（零行为变更）。
        assert_eq!(
            nt_kitty_transmit_png(&png, 7),
            nt_kitty_transmit_png_sized(&png, 7, None)
        );
        // 0 尺寸被箍到 1（不产 c=0/r=0 的非法控制）。
        let (ctl, _) = split_frame(&nt_kitty_transmit_png_sized(b"x", 1, Some((0, 0)))[0]);
        assert!(ctl.contains("c=1") && ctl.contains("r=1"), "{ctl}");
    }
}
