//! # nt_term_query —— TUI 启动期终端能力查询（B11 首个查询发送点）
//!
//! ## 契约（DESIGN-NEOCODE-B11-INPUT §B1）
//!
//! 「谁发查询谁 arm」：本模块是 TUI 内**第一个真实查询发送点**，故不肯把
//! 证据门（[`InputReassembler`]）留在死字段状态——发查询、开证据门、
//! 收回复、把剩余字节**只延迟不丢弃**地交还调用方（交付路径见
//! [`decode_leftover_keys`]）。
//!
//! ## 读窗纪律（决定架构的三条事实）
//!
//! 1. **crossterm 的 mio 事件源注册了 SIGWINCH token**（`event/source/unix/
//!    mio.rs`）⇒ 公开 `event::poll` 可能仅因信号唤醒，而 crossterm 的
//!    raw mode 是 `VMIN=1/VTIME=0` 阻塞读 ⇒ 拿它的 poll 当「有字节」的
//!    门会有**裸读阻塞**窗口。
//! 2. 故本模块**自建 `mio::Poll` 只注册 tty 一个 token**（不注册任何
//!    信号 ⇒ 唤醒必为内核已有字节）⇒ 门为真时读不阻塞、线程不滞留。
//! 3. 读用**自己打开的 `/dev/tty`**（原生无缓冲 read）而**不是**
//!    `std::io::stdin()`——后者内部 `BufReader` 可能把字节吞进隐藏缓冲，
//!    crossterm 之后的裸 fd read 将永远看不到（丢失）。
//!
//! 窗口结束把持有的碎片经 `feed(&[], 窗后)` drain 成 `Released`（只延迟
//! 不丢弃），解得出按键的交付、解不出的（真协议/未知 CSI）丢弃并计数
//! （残差如实记录，见 [`TermQueryOutcome::leftovers`] 的消费方）。
//!
//! ## 为什么自适应
//!
//! 四类查询发出后**谁回答算谁**：`xterm-kitty` 走 env 直断不进本窗；
//! 其余终端在此窗里由真实回复定能力（kitty 图形 / Sixel / cell 像素），
//! 全部认领完即**早退**（非支持终端等满 ~100ms 窗——对齐 `img show` 的
//! OSC11 查询先例）。

// 2026-10-19（run-67 windows 编译实证）：以下导入只服务 `probe_term_caps`
//（/dev/tty fd-poll 通路，unix 专属）⇒ 随函数同门控，防非 unix unused。
#[cfg(unix)]
use std::io::Read as _;
#[cfg(unix)]
use std::io::Write as _;
#[cfg(unix)]
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyModifiers};
#[cfg(unix)]
use mio::unix::SourceFd;
#[cfg(unix)]
use mio::{Events, Interest, Poll, Token};
use nt_neocode_rules::nt_neocode_img_probe::{da1_has_sixel, kitty_reply_ok, pixel_report_dims};
// 2026-10-19（run-68 windows 腿实证）：`term_query_bytes` 与 reassembler 族只被
// `probe_term_caps`（unix）消费 —— cfg 门包了使用点没包 import ⇒ 非 unix
// -D warnings 下升 error（unused import）。此处随使用点同门控。
#[cfg(unix)]
use nt_neocode_rules::nt_neocode_img_probe::term_query_bytes;
use nt_neocode_rules::nt_neocode_input::ReplyKind;
#[cfg(unix)]
use nt_neocode_rules::nt_neocode_input::{FeedOutcome, InputReassembler};

/// 查询窗长度（毫秒）：本地终端回复通常 <1ms 到达；此窗是「非支持终端
/// 等多久才放弃」的上界（对齐 doctor OSC11 查询的 ~100ms 先例）。
pub const QUERY_WINDOW_MS: u64 = 100;

/// 读事件 token（只有一个注册源 ⇒ 任意可读事件都属于 tty）。
#[cfg(unix)]
const TTY_TOKEN: Token = Token(0);

/// 查询窗结论：三样能力证据 + 未认领的剩余字节（按到达序）。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TermQueryOutcome {
    /// kitty 图形协议可用（`a=q` 探针收到 `OK`）。
    pub kitty_ok: bool,
    /// Sixel 可用（DA1 参数里带 `4`）。
    pub sixel_ok: bool,
    /// 单 cell 物理像素（16t 直接给；否则 14t ÷ 行列数导出）。
    pub cell_px: Option<(u32, u32)>,
    /// 窗内未经认领的字节（用户提前键入/真协议残差）——**只延迟不丢弃**，
    /// 由调用方经 [`decode_leftover_keys`] 交付；解不出的残差由解码器计数。
    pub leftovers: Vec<u8>,
}

/// 打开 `/dev/tty`、发四类查询、在 `window_ms` 窗内收回复；拿不到 tty
/// （无控制终端）⇒ `None`（调用方静默跳过，不视为错误）。
///
/// ⛔ 单测**不得**调用本函数（会写测试跑者的终端）；判定部分已抽为纯函数
/// [`resolve`]，直接测它。
#[cfg(unix)]
pub fn probe_term_caps(window_ms: u64) -> Option<TermQueryOutcome> {
    let mut file = std::fs::File::options()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .ok()?;

    let mut poll = Poll::new().ok()?;
    let fd = {
        use std::os::unix::io::AsRawFd as _;
        file.as_raw_fd()
    };
    poll.registry()
        .register(&mut SourceFd(&fd), TTY_TOKEN, Interest::READABLE)
        .ok()?;

    file.write_all(&term_query_bytes()).ok()?;
    file.flush().ok()?;

    let start = Instant::now();
    let deadline = start + Duration::from_millis(window_ms);
    let now_ms = |t: Instant| t.duration_since(start).as_millis() as u64;

    let mut reassembler = InputReassembler::new();
    reassembler.arm(true);
    reassembler.note_query(ReplyKind::PrimaryDeviceAttributes);
    reassembler.note_query(ReplyKind::KittyGraphicsReply);
    reassembler.note_query(ReplyKind::TextAreaPixels);
    reassembler.note_query(ReplyKind::CellPixels);

    let mut records: Vec<(ReplyKind, Vec<u8>)> = Vec::new();
    let mut leftovers: Vec<u8> = Vec::new();

    loop {
        // 全部认领完 ⇒ 早退（支持终端不等满窗）。
        if reassembler.pending_queries().is_empty() {
            break;
        }
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let mut events = Events::with_capacity(4);
        match poll.poll(&mut events, Some(deadline - now)) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
        if !events.iter().any(|ev| ev.token() == TTY_TOKEN) {
            continue;
        }
        let mut buf = [0u8; 256];
        let n = match file.read(&mut buf) {
            // 就绪门已为真 ⇒ 必有字节；0 视为瞬态（不 break，窗兜底）。
            Ok(0) => continue,
            Ok(n) => n,
            Err(e)
                if e.kind() == std::io::ErrorKind::Interrupted
                    || e.kind() == std::io::ErrorKind::WouldBlock =>
            {
                continue
            }
            Err(_) => break,
        };

        // 一次读可能带回多段：按裁决链把 tail / remainder 再喂回去。
        let mut chunk = buf[..n].to_vec();
        loop {
            match reassembler.feed(&chunk, now_ms(Instant::now())) {
                FeedOutcome::Claimed { kind, seq, tail } => {
                    reassembler.clear_query(kind);
                    records.push((kind, seq));
                    if tail.is_empty() {
                        break;
                    }
                    chunk = tail;
                }
                FeedOutcome::Consumed { bytes, remainder } => {
                    // 协议字节不作文本；但 remainder 是真实输入 ⇒ 交还。
                    leftovers.extend_from_slice(&bytes);
                    if remainder.is_empty() {
                        break;
                    }
                    chunk = remainder;
                }
                FeedOutcome::Unclaimed { replay } => {
                    leftovers.extend_from_slice(&replay);
                    break;
                }
                FeedOutcome::Released { replay } => {
                    leftovers.extend_from_slice(&replay);
                    break;
                }
                FeedOutcome::PassThrough => {
                    leftovers.extend_from_slice(&chunk);
                    break;
                }
                FeedOutcome::Held => break,
            }
        }
    }

    // 窗口结束：把还持有的碎片 drain 成 Released（只延迟不丢弃）。
    let drain_at = now_ms(Instant::now()) + 1001;
    if let FeedOutcome::Released { replay } = reassembler.feed(&[], drain_at) {
        leftovers.extend_from_slice(&replay);
    }

    let cols_rows = crossterm::terminal::size().ok();
    let (kitty_ok, sixel_ok, cell_px) = resolve(&records, cols_rows);
    Some(TermQueryOutcome {
        kitty_ok,
        sixel_ok,
        cell_px,
        leftovers,
    })
}

/// 非 unix（windows 等）形态：无 `/dev/tty` fd-poll 通路 ⇒ 静默 `None`
///（与「拿不到 tty」同语义；消费方 `nt_tui_app` 本就允许 None 跳过）。
/// 纯判定 [`resolve`] 不受影响，仍可用于单测/别的数据源。
#[cfg(not(unix))]
pub fn probe_term_caps(_window_ms: u64) -> Option<TermQueryOutcome> {
    None
}

/// 纯判定：认领记录 ⇒ 能力结论（可单测，无 I/O）。
///
/// cell 像素优先取 16t 直报；缺时用 14t 文本区像素 ÷ 行列数导出
/// （除零与零尺寸都判缺——不猜）。
pub(crate) fn resolve(
    records: &[(ReplyKind, Vec<u8>)],
    cols_rows: Option<(u16, u16)>,
) -> (bool, bool, Option<(u32, u32)>) {
    let mut kitty_ok = false;
    let mut sixel_ok = false;
    let mut cell_px = None;
    let mut area_px = None;
    for (kind, seq) in records {
        match kind {
            ReplyKind::PrimaryDeviceAttributes => {
                if da1_has_sixel(seq) {
                    sixel_ok = true;
                }
            }
            ReplyKind::KittyGraphicsReply => {
                if kitty_reply_ok(seq) {
                    kitty_ok = true;
                }
            }
            ReplyKind::CellPixels => {
                if let Some(dims) = pixel_report_dims(seq) {
                    cell_px = Some(dims);
                }
            }
            ReplyKind::TextAreaPixels => {
                if let Some(dims) = pixel_report_dims(seq) {
                    area_px = Some(dims);
                }
            }
            _ => {}
        }
    }
    if cell_px.is_none() {
        if let (Some((aw, ah)), Some((c, r))) = (area_px, cols_rows) {
            if c > 0 && r > 0 {
                cell_px = Some(((aw / u32::from(c)).max(1), (ah / u32::from(r)).max(1)));
            }
        }
    }
    (kitty_ok, sixel_ok, cell_px)
}

/// 把查询窗剩余字节解码为可交付的按键。返回 `(按键序列, 未识别字节数)`。
///
/// 这是「只延迟不丢弃」的最后一环：`Consumed`（协议形状但不被认领的
/// 序列，例如用户提前按的**方向键** `CSI A`）必须经此救回；解不出的
/// 真协议/未知 CSI 计入第二返回值（残差如实计数，不假装零）。
///
/// 覆盖（对齐 crossterm 常规映射）：UTF-8 文本、Ctrl+字母、Enter/Tab/
/// Backspace、`ESC[`/`ESC O` 的方向/Home/End/PageUp/PageDown/Insert/
/// Delete/BackTab、`ESC x` Alt+字符。未覆盖的整段计入未识别。
pub fn decode_leftover_keys(bytes: &[u8]) -> (Vec<(KeyCode, KeyModifiers)>, usize) {
    let mut keys: Vec<(KeyCode, KeyModifiers)> = Vec::new();
    let mut undecoded = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        match b {
            0x1b => {
                match decode_escape(&bytes[i..]) {
                    EscDecode::Key(key, mods, len) => {
                        keys.push((key, mods));
                        i += len;
                    }
                    EscDecode::AltChar(c, len) => {
                        keys.push((KeyCode::Char(c), KeyModifiers::ALT));
                        i += len;
                    }
                    EscDecode::Unknown(len) => {
                        undecoded += len;
                        i += len;
                    }
                    EscDecode::Incomplete => {
                        undecoded += bytes.len() - i;
                        break;
                    }
                }
            }
            b'\r' | b'\n' => {
                keys.push((KeyCode::Enter, KeyModifiers::NONE));
                i += 1;
            }
            b'\t' => {
                keys.push((KeyCode::Tab, KeyModifiers::NONE));
                i += 1;
            }
            0x7f | 0x08 => {
                keys.push((KeyCode::Backspace, KeyModifiers::NONE));
                i += 1;
            }
            0x01..=0x1a => {
                // Ctrl+字母（0x01 = Ctrl+A … 0x1a = Ctrl+Z）。
                let c = (b'a' + (b - 1)) as char;
                keys.push((KeyCode::Char(c), KeyModifiers::CONTROL));
                i += 1;
            }
            0x00..=0x1f => {
                undecoded += 1;
                i += 1;
            }
            _ => {
                // UTF-8 **单字符**解码（⛔ 不得整段吞：后续控制字节要留给
                // 各自的臂——整段吞会把 `\r`/`\t`/ESC 变 Char，管道语义错）。
                match std::str::from_utf8(&bytes[i..]) {
                    Ok(s) => match s.chars().next() {
                        Some(c) => {
                            keys.push((KeyCode::Char(c), KeyModifiers::NONE));
                            i += c.len_utf8();
                        }
                        None => break,
                    },
                    Err(e) => {
                        let valid = e.valid_up_to();
                        if valid > 0 {
                            if let Ok(s) = std::str::from_utf8(&bytes[i..i + valid]) {
                                for c in s.chars() {
                                    keys.push((KeyCode::Char(c), KeyModifiers::NONE));
                                }
                            }
                            i += valid;
                        }
                        match e.error_len() {
                            Some(len) => {
                                undecoded += len;
                                i += len;
                            }
                            None => {
                                undecoded += bytes.len() - i;
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    (keys, undecoded)
}

/// `ESC` 族解码结果。
enum EscDecode {
    /// 已知控制序列（键、修饰、消费字节数）。
    Key(KeyCode, KeyModifiers, usize),
    /// `ESC x` 形态（Alt+字符，消费字节数）。
    AltChar(char, usize),
    /// 完整但未知的序列（消费字节数，计入未识别）。
    Unknown(usize),
    /// 缓冲区到尾部还没补全（整段计入未识别）。
    Incomplete,
}

/// 解码 `ESC` 开头的字节（`bytes[0]` 必须是 `ESC`）。
fn decode_escape(bytes: &[u8]) -> EscDecode {
    debug_assert_eq!(bytes.first(), Some(&0x1b));
    if bytes.len() < 2 {
        return EscDecode::Incomplete;
    }
    match bytes[1] {
        b'[' | b'O' => {
            // 找终止字节（0x40..=0x7e）；找不到 = 未补全。
            let mut j = 2usize;
            while j < bytes.len() && !(0x40..=0x7e).contains(&bytes[j]) {
                j += 1;
            }
            if j >= bytes.len() {
                return EscDecode::Incomplete;
            }
            let final_byte = bytes[j];
            let params = &bytes[2..j];
            let len = j + 1;
            let key = match (bytes[1], final_byte) {
                (_, b'A') => Some(KeyCode::Up),
                (_, b'B') => Some(KeyCode::Down),
                (_, b'C') => Some(KeyCode::Right),
                (_, b'D') => Some(KeyCode::Left),
                (b'[', b'H') | (b'O', b'H') => Some(KeyCode::Home),
                (b'[', b'F') | (b'O', b'F') => Some(KeyCode::End),
                (b'[', b'Z') => Some(KeyCode::BackTab),
                (b'[', b'~') => match params {
                    b"1" | b"7" => Some(KeyCode::Home),
                    b"2" => Some(KeyCode::Insert),
                    b"3" => Some(KeyCode::Delete),
                    b"4" | b"8" => Some(KeyCode::End),
                    b"5" => Some(KeyCode::PageUp),
                    b"6" => Some(KeyCode::PageDown),
                    _ => None,
                },
                _ => None,
            };
            match key {
                Some(k) => EscDecode::Key(k, KeyModifiers::NONE, len),
                None => EscDecode::Unknown(len),
            }
        }
        0x1b => {
            // 连续 ESC：交付一个 Esc（第二个由下一轮处理）。
            EscDecode::Key(KeyCode::Esc, KeyModifiers::NONE, 1)
        }
        c if c < 0x20 => EscDecode::Unknown(1),
        _ => match std::str::from_utf8(&bytes[1..]) {
            Ok(s) => match s.chars().next() {
                Some(ch) => EscDecode::AltChar(ch, 1 + ch.len_utf8()),
                None => EscDecode::Unknown(1),
            },
            Err(e) => {
                let valid = e.valid_up_to();
                if valid == 0 {
                    EscDecode::Unknown(1)
                } else if let Ok(s) = std::str::from_utf8(&bytes[1..1 + valid]) {
                    match s.chars().next() {
                        Some(ch) => EscDecode::AltChar(ch, 1 + ch.len_utf8()),
                        None => EscDecode::Unknown(1),
                    }
                } else {
                    EscDecode::Unknown(1)
                }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(c: char) -> KeyCode {
        KeyCode::Char(c)
    }

    // ── 纯判定 resolve ────────────────────────────────────────────────

    #[test]
    fn resolve_reads_all_three_evidence_kinds() {
        let records = vec![
            (ReplyKind::PrimaryDeviceAttributes, b"\x1b[?62;4c".to_vec()),
            (ReplyKind::KittyGraphicsReply, b"\x1b_Gi=31;OK\x1b\\".to_vec()),
            (ReplyKind::CellPixels, b"\x1b[6;16;8t".to_vec()),
        ];
        let (kitty, sixel, cell) = resolve(&records, None);
        assert!(kitty && sixel);
        assert_eq!(cell, Some((8, 16)));
    }

    #[test]
    fn resolve_cell_from_text_area_over_grid() {
        // 16t 缺 ⇒ 由 14t ÷ (cols,rows) 导出；本例 1024/128=8, 768/48=16。
        let records = vec![(ReplyKind::TextAreaPixels, b"\x1b[4;768;1024t".to_vec())];
        let (_, _, cell) = resolve(&records, Some((128, 48)));
        assert_eq!(cell, Some((8, 16)));
        // 无行列数 ⇒ 判缺（不猜）。
        let (_, _, cell) = resolve(&records, None);
        assert_eq!(cell, None);
    }

    #[test]
    fn resolve_error_kitty_reply_is_not_capability() {
        let records = vec![(
            ReplyKind::KittyGraphicsReply,
            b"\x1b_Gi=31;ENOENT\x1b\\".to_vec(),
        )];
        let (kitty, _, _) = resolve(&records, None);
        assert!(!kitty, "错误回复不算能力证据");
    }

    #[test]
    fn resolve_prefers_direct_cell_report_over_derived() {
        let records = vec![
            (ReplyKind::TextAreaPixels, b"\x1b[4;768;1024t".to_vec()),
            (ReplyKind::CellPixels, b"\x1b[6;18;9t".to_vec()),
        ];
        let (_, _, cell) = resolve(&records, Some((128, 48)));
        assert_eq!(cell, Some((9, 18)), "16t 直报优先");
    }

    // ── 剩余字节解码 ─────────────────────────────────────────────────

    #[test]
    fn decode_plain_text_and_control_keys() {
        let (keys, und) = decode_leftover_keys(b"hi\r\t\x7f");
        assert_eq!(
            keys,
            vec![
                (key('h'), KeyModifiers::NONE),
                (key('i'), KeyModifiers::NONE),
                (KeyCode::Enter, KeyModifiers::NONE),
                (KeyCode::Tab, KeyModifiers::NONE),
                (KeyCode::Backspace, KeyModifiers::NONE),
            ]
        );
        assert_eq!(und, 0);
    }

    #[test]
    fn decode_utf8_cjk() {
        let (keys, und) = decode_leftover_keys("好a".as_bytes());
        assert_eq!(keys, vec![(key('好'), KeyModifiers::NONE), (key('a'), KeyModifiers::NONE)]);
        assert_eq!(und, 0);
        // 截断的多字节尾部：前缀交付，残差计数。
        let mut bad = "好".as_bytes().to_vec();
        bad.pop();
        let (keys, und) = decode_leftover_keys(&bad);
        assert!(keys.is_empty());
        assert_eq!(und, 2);
    }

    #[test]
    fn decode_ctrl_letters() {
        let (keys, und) = decode_leftover_keys(&[0x01, 0x1a]);
        assert_eq!(
            keys,
            vec![
                (key('a'), KeyModifiers::CONTROL),
                (key('z'), KeyModifiers::CONTROL),
            ]
        );
        assert_eq!(und, 0);
    }

    #[test]
    fn decode_arrows_csi_and_ss3() {
        let (keys, und) = decode_leftover_keys(b"\x1b[A\x1bOB\x1b[3~\x1b[5~");
        assert_eq!(
            keys,
            vec![
                (KeyCode::Up, KeyModifiers::NONE),
                (KeyCode::Down, KeyModifiers::NONE),
                (KeyCode::Delete, KeyModifiers::NONE),
                (KeyCode::PageUp, KeyModifiers::NONE),
            ]
        );
        assert_eq!(und, 0);
    }

    #[test]
    fn decode_alt_char() {
        let (keys, und) = decode_leftover_keys(b"\x1bx");
        assert_eq!(keys, vec![(key('x'), KeyModifiers::ALT)]);
        assert_eq!(und, 0);
    }

    #[test]
    fn decode_unknown_sequence_counted_not_delivered() {
        // 未知 CSI（真协议残差）⇒ 计数不交付（不假装解出）。
        let (keys, und) = decode_leftover_keys(b"\x1b[?61;4c");
        assert!(keys.is_empty());
        assert_eq!(und, 8);
        // 窗尾孤立 ESC ⇒ 整段残差。
        let (keys, und) = decode_leftover_keys(b"a\x1b");
        assert_eq!(keys, vec![(key('a'), KeyModifiers::NONE)]);
        assert_eq!(und, 1);
    }

    #[test]
    fn decode_mixed_leftovers_arrival_order() {
        // 真实场景：DA1 回复后紧跟用户方向键（Consumed 链）+ 键入。
        let (keys, und) = decode_leftover_keys(b"\x1b[?62;4c\x1b[Aok");
        assert_eq!(
            keys,
            vec![
                (KeyCode::Up, KeyModifiers::NONE),
                (key('o'), KeyModifiers::NONE),
                (key('k'), KeyModifiers::NONE),
            ]
        );
        assert_eq!(und, 8, "DA1 字节计入残差");
    }
}
