//! # nt_neocode_input — 终端碎片输入重组 + 证据门控的回复认领
//!
//! ## 吸收来源（零克隆取源，2026-10-12）
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT，4.3k★）README「Keybindings & Mouse」
//! 一节 + `docs/architecture.en.md`（CODE-ENFORCED，机制描述经开码可引）。
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 不完整输入记录在**有界恢复窗**内保持：1 秒（自首次捕获起算，**不因后续输入延长**）、64 字节上限 | README「The window is bounded like the record hold (about a second, never extended by later input; 64 bytes max)」 | [`InputReassembler::feed`] 的窗口界 / 字节界 |
//! | **放行无计时器**：任一界被越过即按到达顺序把持有字节当普通按键重放，**只延迟、不丢弃** | 「Release has no timer: once a parse call sees either bound exceeded, it replays the held bytes as ordinary keys in arrival order」 | [`FeedOutcome::Released`] |
//! | **证据门控**：没有等待答复的查询就不认领 —— `Esc` 之后直接键入的 `[?61;4c` 仍原样进提示行 | 「That claim is evidence-gated… no query awaiting an answer means nothing is claimed」 | [`InputReassembler::pending_queries`] × [`FeedOutcome::Claimed`] 的判据 |
//! | 碎片化 SGR 鼠标回报不再作为文本落进提示行；**只在鼠标上报真正开启时武装** | 「The hold is armed only while mouse reporting is actually active」 | [`InputReassembler::arm`] |
//! | 完整但无法认领的 CSI 序列**不作为文本插入** | 「Unrecognized complete CSI sequences are not inserted as text」 | [`FeedOutcome::Consumed`] |
//!
//! ## 2026-10-18 扩展（B11 首个查询发送点）
//!
//! 终端能力查询（DESIGN-NEOCODE-B11-INPUT §B1 触发器）需要三类额外回复：
//! kitty 图形查询的 APC 回答（`ESC _ G … ESC \`）、`CSI 14t`/`CSI 16t` 的
//! 几何报告（`ESC [ 4|6 ; 高 ; 宽 t`）。本模块相应扩了
//! [`ReplyKind::KittyGraphicsReply`] / [`ReplyKind::TextAreaPixels`] /
//! [`ReplyKind::CellPixels`] 三种，并让 [`FeedOutcome::Claimed`] 携带被认领
//! 序列的本体（`seq`）——消费方（查询执行面）要从内容里取证据。证据门本身的
//! 判据未动：新类型同样**没有匹配等待就不得认领**。
//!
//! ## 为什么落 L1 且不新建平行模块
//!
//! `l1_action` 已持有人机接口层（`nt_stdin_human` / `nt_dialogue_tui` /
//! `nt_tui_app`，见 `l1_action/mod.rs:29-31`）。上游这条机制是**人机界面的
//! 输入卫生**，不是新的认知能力 ⇒ 落 L1 既有的人类接口簇（NTS-B10「化为已有」）。
//! 零新增依赖：只用 `std`。
//!
//! ## 为什么值得单独成文件
//!
//! 它是一条**纯规则、零 I/O**的不变量集合。本仓铁律（`RUST-STANDARDS.md §17.11`、
//! `LESSONS-20260929-checked-is-not-verified.md`）说：无 I/O 的纯规则实现，判据只能
//! 靠合成夹具缴获。这里的核心断言**结构上容易写错**——「认领」稍不留神就会退化成
//! 「看到 `ESC[…c` 就吃掉」，而那正是上游明确否定的旧缺陷形态。
//!
//! ## Safety
//!
//! 纯内存状态机：无 `unsafe`、无锁、无 I/O、无 `unwrap/expect/panic`（生产段）；
//! 所有容量有 [`MAX_HELD_BYTES`] 上限 ⇒ 不可能因上游乱序字节而无界增长。

use std::time::Duration;

// ============================================================================
// 常量
// ============================================================================

/// 恢复窗的毫秒表示（便于与调用方注入的 `now_ms` 直接比较）。
/// 上游：`(about a second, never extended by later input; 64 bytes max)`。
pub const RECOVERY_WINDOW_MS: u64 = 1_000;

/// 恢复窗：自**首次捕获**起算，**不因后续输入延长**。
pub const RECOVERY_WINDOW: Duration = Duration::from_millis(RECOVERY_WINDOW_MS);

/// 单次保持的字节上限。越过即放行，**不因界小而截断丢弃**。
pub const MAX_HELD_BYTES: usize = 64;

const ESC: u8 = 0x1b;

// ============================================================================
// 类型
// ============================================================================

/// 可被认领的终端回复类型。
///
/// 关键性质：**类型必须与正在等待答复的查询匹配**才算证据充分（见
/// [`InputReassembler::feed`] 的证据门）。上游：「with a query of the matching
/// response type outstanding」。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReplyKind {
    /// DA1 —— `ESC [ ? … c`
    PrimaryDeviceAttributes,
    /// DA2 —— `ESC [ > … c`
    SecondaryDeviceAttributes,
    /// DSR —— `ESC [ … n`
    DeviceStatusReport,
    /// DECRPM —— `ESC [ ? … ; … $ y`
    DecPrivateModeReport,
    /// SGR 鼠标回报 —— `ESC [ < … M` / `… m`
    MouseReport,
    /// Kitty 图形查询回复 —— APC `ESC _ G … ESC \`（`a=q` 探针的回答）。
    ///
    /// 唯一的**非 CSI** 形态：APC 引导＋`G` 内应＋ST 终止（kitty 协议）。
    KittyGraphicsReply,
    /// `CSI 14 t` 的回答（文本区像素）—— `ESC [ 4 ; 高 ; 宽 t`。
    TextAreaPixels,
    /// `CSI 16 t` 的回答（单 cell 像素）—— `ESC [ 6 ; 高 ; 宽 t`。
    CellPixels,
}

impl ReplyKind {
    /// 供状态栏/诊断展示的稳定标签。
    pub fn label(self) -> &'static str {
        match self {
            ReplyKind::PrimaryDeviceAttributes => "DA1",
            ReplyKind::SecondaryDeviceAttributes => "DA2",
            ReplyKind::DeviceStatusReport => "DSR",
            ReplyKind::DecPrivateModeReport => "DECRPM",
            ReplyKind::MouseReport => "SGR-mouse",
            ReplyKind::KittyGraphicsReply => "kitty-APC",
            ReplyKind::TextAreaPixels => "14t-reply",
            ReplyKind::CellPixels => "16t-reply",
        }
    }
}

/// 持有缓冲区的形态判定。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CsiShape {
    /// 缓冲区头部不是 CSI 引导序列（既非 `ESC[`，也非孤立的 `ESC`）。
    NotCsi,
    /// 有 CSI 引导序列，但还没等到终止字节 —— 可继续持有。
    Incomplete,
    /// 已终止，且是本模块**能够认领**的回复类型。
    Complete {
        kind: ReplyKind,
        /// 该序列占用的字节数。
        len: usize,
    },
    /// 已终止，但形态不是可认领回复（陌生的参数字段/终止字节）。
    /// 上游：此类序列**不作为文本插入**。
    Unrecognized {
        len: usize,
    },
}

/// `feed()` 的裁决。**所有分支都必须让上游字节有着落**：
/// 要么被本模块接管（`Held`）、要么被归还给调用方（`Unclaimed.replay` /
/// `Released.replay` / `Claimed.tail` / `Consumed.remainder`）、要么被判定为
/// 协议字节而**显式**丢弃（`Consumed.bytes`，绝不静默）。
///
/// `PassThrough` 表示本模块完全没接手，`bytes` 参数仍归调用方。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FeedOutcome {
    /// 未武装且无等待答复的查询 ⇒ **不认领也不保持**，字节原样交还调用方。
    ///
    /// 上游正例：`Esc` 后直接键入 `[?61;4c`「仍原样进入提示行」。
    PassThrough,
    /// 字节被接管，正在等待补齐或窗口到期。
    Held,
    /// 补全成 `kind`，且**存在类型匹配的等待答复查询** ⇒ 认领为终端回复。
    ///
    /// `seq` 是**被认领序列的本体字节**（含引导与终止，原样）——首个真实
    /// 消费者（终端能力查询）要从 DA1/几何回答里取证据，故必须携带；
    /// `tail` 是该回复之后**多余**的字节，须交还调用方按普通输入处理
    /// （一次 `read()` 可能同时带回回复与真实键入）。
    Claimed {
        kind: ReplyKind,
        seq: Vec<u8>,
        tail: Vec<u8>,
    },
    /// 补全成**可认领形状但没有匹配的等待答复查询** ⇒ 不得认领，
    /// 按普通按键原样交还（证据不足 ⇒ 当作文本）。
    ///
    /// 上游：「without a query awaiting an answer … nothing is claimed」。
    Unclaimed {
        replay: Vec<u8>,
    },
    /// 形态不是可认领回复 ⇒ 按协议消费，**不插入文本**。
    ///
    /// `bytes` 是被判定为协议而丢弃的序列本体；`remainder` 是序列之后
    /// 多余的字节，仍须交还调用方（**不丢弃任何真实输入**）。
    Consumed {
        bytes: Vec<u8>,
        remainder: Vec<u8>,
    },
    /// 窗口界或字节界被越过 ⇒ 按到达顺序把持有字节**当普通按键重放**。
    /// 上游放行**无计时器**；放行可能延迟，但**永不丢弃**。
    Released {
        replay: Vec<u8>,
    },
}

// ============================================================================
// 解析器（纯函数）
// ============================================================================

#[inline]
fn is_param_byte(b: u8) -> bool {
    (0x30..=0x3f).contains(&b)
}

#[inline]
fn is_intermediate_byte(b: u8) -> bool {
    (0x20..=0x2f).contains(&b)
}

/// CSI 终止字节区间 `0x40..=0x7e`。
fn is_final_byte(b: u8) -> bool {
    (0x40..=0x7e).contains(&b)
}

/// 由「私有前缀 + 参数字段 + 终止字节」判出可认领的回复类型。
///
/// 判据（逐条对齐上游协议）：
/// - `ESC [ ? … c` ⇒ DA1；`ESC [ > … c` ⇒ DA2；裸 `ESC [ c`（DA）**不是**回复 ⇒ `None`
/// - `ESC [ … n` ⇒ DSR（公有前缀，否则不算）
/// - `ESC [ ? … y` ⇒ DECRPM（私有前缀必需）
/// - `ESC [ < … M/m` ⇒ SGR 鼠标回报（`<` 前缀必需）
/// - `ESC [ 4 ; 高 ; 宽 t` ⇒ 14t 回答；`ESC [ 6 ; 高 ; 宽 t` ⇒ 16t 回答
///   （首字段选型，恰 3 字段全数字；其它 `t` 报告如 8t 窗口尺寸判 `None`）
fn reply_kind(private: Option<u8>, params: &[u8], final_byte: u8) -> Option<ReplyKind> {
    match final_byte {
        b'c' => match private {
            Some(b'?') => Some(ReplyKind::PrimaryDeviceAttributes),
            Some(b'>') => Some(ReplyKind::SecondaryDeviceAttributes),
            _ => None,
        },
        b'n' => match private {
            None => Some(ReplyKind::DeviceStatusReport),
            _ => None,
        },
        b'y' => match private {
            Some(b'?') => Some(ReplyKind::DecPrivateModeReport),
            _ => None,
        },
        b'M' | b'm' => match private {
            Some(b'<') => Some(ReplyKind::MouseReport),
            // 旧式 X10 鼠标回报（`ESC [ M` + 3 原始字节）不在本模块声称范围内：
            // 上游只覆盖 "Fragmented SGR mouse reports" ⇒ 判 Unrecognized。
            _ => None,
        },
        b't' => {
            if private.is_some() {
                return None;
            }
            // 恰 3 字段、全数字；首字段 4/6 选型（14t/16t 回答形状）。
            let mut it = params.split(|b| *b == b';');
            let head = it.next()?;
            let h = it.next()?;
            let w = it.next()?;
            if it.next().is_some() {
                return None;
            }
            let all_digits = |s: &[u8]| !s.is_empty() && s.iter().all(|b| b.is_ascii_digit());
            match head {
                b"4" if all_digits(h) && all_digits(w) => Some(ReplyKind::TextAreaPixels),
                b"6" if all_digits(h) && all_digits(w) => Some(ReplyKind::CellPixels),
                _ => None,
            }
        }
        _ => None,
    }
}

/// 把持有缓冲区按回复形态分类（CSI 与 Kitty APC 两类）。**纯函数**，可直接喂合成夹具。
///
/// APC 形态（`ESC _ G … ESC \`）是 kitty 图形查询的回答形状；其余 APC
/// （非 `_G` 引导）判 [`CsiShape::Unrecognized`]（协议字节，不作文本）。
///
/// # 边界（如实声明，勿当它不存在）
///
/// 只解析**缓冲区头部的第一条**序列。若一次 `read()` 带回多段序列，
/// 由调用方在拿到 `Claimed.tail` / `Consumed.remainder` 后再次 `feed`。
pub fn classify_csi(buf: &[u8]) -> CsiShape {
    // APC 分支：`ESC _` 引导，扫 `ESC \`（ST）终止；内应须为 `G`（kitty 图形）。
    if buf.first() == Some(&ESC) && buf.get(1) == Some(&b'_') {
        if buf.len() < 3 {
            return CsiShape::Incomplete;
        }
        let is_kitty = buf[2] == b'G';
        let mut idx = 2;
        while idx < buf.len() {
            if buf[idx] == ESC {
                if idx + 1 >= buf.len() {
                    // ST 的前半，等待 `\`。
                    return CsiShape::Incomplete;
                }
                if buf[idx + 1] == b'\\' {
                    let len = idx + 2;
                    return if is_kitty {
                        CsiShape::Complete {
                            kind: ReplyKind::KittyGraphicsReply,
                            len,
                        }
                    } else {
                        CsiShape::Unrecognized { len }
                    };
                }
            }
            idx += 1;
        }
        // 未见 ST：继续持有（有界放行兜底）。
        return CsiShape::Incomplete;
    }

    // 引导序列判定：头字节必须是 `ESC`，且（已到第 2 字节时）必须是 `[`。
    // 孤立 `ESC` 是「引导序列进行中」⇒ 仍可持有。
    if buf.first() != Some(&ESC) {
        return CsiShape::NotCsi;
    }
    if buf.len() < 2 {
        return CsiShape::Incomplete;
    }
    if buf[1] != b'[' {
        // ESC 后接非 `[`（且非 `_`）：不是本模块可认领的形态（SS3/DCS/OSC 均不在册）。
        return CsiShape::NotCsi;
    }

    let params = &buf[2..];
    if params.is_empty() {
        return CsiShape::Incomplete;
    }
    let private = match params[0] {
        b'?' | b'<' | b'>' | b'=' => Some(params[0]),
        _ => None,
    };

    for (idx, &b) in params.iter().enumerate() {
        if is_param_byte(b) || is_intermediate_byte(b) {
            continue;
        }
        if is_final_byte(b) {
            let len = 2 + idx + 1;
            let kind_params = &params[..idx];
            return match reply_kind(private, kind_params, b) {
                Some(kind) => CsiShape::Complete { kind, len },
                None => CsiShape::Unrecognized { len },
            };
        }
        // 既不是参数/中间字节也不是终止字节 ⇒ CSI 已损坏。
        // 上游：「after a damaged CSI prefix, a bare ASCII letter can be consumed
        // as its terminator」——ASCII 字母落在 is_final_byte 区间内，已被上一支收掉；
        // 走到这里的是真正的非法字节（如控制字符），按协议消费到该处为止。
        return CsiShape::Unrecognized { len: 2 + idx };
    }
    CsiShape::Incomplete
}

// ============================================================================
// 状态机
// ============================================================================

/// 终端输入重组器。
///
/// 线程模型：**单线程、调用方驱动**。`feed` 由读输入的同一线程按序调用
/// （`now_ms` 也由调用方注入，便于用合成夹具缴获时间界这一支）。
#[derive(Clone, Debug)]
pub struct InputReassembler {
    held: Vec<u8>,
    /// 首次捕获时刻；**一旦写入不再刷新**（上游：never extended by later input）。
    first_capture_ms: Option<u64>,
    /// 输入保持是否武装。上游：只在鼠标上报真正开启（或有记录已解码）时才武装。
    armed: bool,
    /// 正在等待答复的查询。**空 ⇒ 证据门关闭 ⇒ 不得认领任何字节。**
    pending: Vec<ReplyKind>,
}

impl Default for InputReassembler {
    fn default() -> Self {
        Self::new()
    }
}

impl InputReassembler {
    pub fn new() -> Self {
        Self {
            held: Vec::new(),
            first_capture_ms: None,
            armed: false,
            pending: Vec::new(),
        }
    }

    /// 武装/解除「输入记录保持」。上游：inline 会话与未开启上报的终端
    /// 保持既有行为 ⇒ 不武装时**不产生任何 `Held`**。
    pub fn arm(&mut self, on: bool) {
        self.armed = on;
    }

    /// 登记一次已发出的查询（等待其答复）。**只有登记过的类型可被认领。**
    pub fn note_query(&mut self, kind: ReplyKind) {
        if !self.pending.contains(&kind) {
            self.pending.push(kind);
        }
    }

    /// 答复到达（或查询作废）后注销；注销后该类型立即失去认领资格。
    pub fn clear_query(&mut self, kind: ReplyKind) {
        self.pending.retain(|k| *k != kind);
    }

    /// 当前等待答复的查询类型。
    pub fn pending_queries(&self) -> &[ReplyKind] {
        &self.pending
    }

    /// 是否武装。
    /// ⛔ **未接线规格**（nt-unwired-spec）：本方法零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    （2026-10-20 F9 零消费普查登记：armed 状态已实现却无人咨询 ⇒ DSH-TUI `--armed` 语义只落了状态、未落消费者）
    pub fn is_armed(&self) -> bool {
        self.armed
    }

    /// 当前持有的字节数。
    pub fn held_len(&self) -> usize {
        self.held.len()
    }

    /// 清空保持状态（会话切换/终端重建时调用）。**不吞字节由调用方保证**：
    /// 本方法只用于调用方已另行处理持有字节的场景。
    pub fn clear(&mut self) {
        self.held.clear();
        self.first_capture_ms = None;
    }

    /// 喂入一段刚读到的字节，返回裁决。
    ///
    /// `now_ms` 是调用方的单调时钟读数（毫秒）。窗口界用它与
    /// [`RECOVERY_WINDOW_MS`] 比较。
    pub fn feed(&mut self, bytes: &[u8], now_ms: u64) -> FeedOutcome {
        // ── 证据门总闸 ────────────────────────────────────────────────
        // 既不武装、也没有任何等待答复的查询 ⇒ 什么都不认领、什么都不保持。
        // 这是本模块最硬的判据：上游把它作为新旧构建的分界线
        // （"That claim is evidence-gated, and this is the difference from
        //   earlier builds"）。
        if !self.armed && self.pending.is_empty() {
            return FeedOutcome::PassThrough;
        }
        if bytes.is_empty() {
            return FeedOutcome::Held;
        }

        // ── 有界放行（放行无计时器：检查点就是本次 feed）────────────────
        if !self.held.is_empty() {
            let start = self.first_capture_ms.unwrap_or(now_ms);
            let over_window = now_ms.saturating_sub(start) > RECOVERY_WINDOW_MS;
            let over_bytes = self.held.len().saturating_add(bytes.len()) > MAX_HELD_BYTES;
            if over_window || over_bytes {
                return FeedOutcome::Released {
                    replay: self.take_all_with(bytes),
                };
            }
        }

        let fresh = self.held.is_empty();
        self.held.extend_from_slice(bytes);
        if fresh {
            self.first_capture_ms = Some(now_ms);
        }

        // 一次 `read()` 可能同时带回「回复 + 真实键入」：本支只消化缓冲区**头部**
        // 那一条，多余字节经 `Claimed.tail` / `Consumed.remainder` 由调用方再喂回来。
        match classify_csi(&self.held) {
            CsiShape::Incomplete => FeedOutcome::Held,
            CsiShape::NotCsi => {
                // 头部根本不是 CSI ⇒ 不是协议字节，整段按普通输入交还。
                FeedOutcome::Released {
                    replay: self.take_all(),
                }
            }
            CsiShape::Unrecognized { len } => {
                let (seq, remainder) = self.split_off(len);
                FeedOutcome::Consumed {
                    bytes: seq,
                    remainder,
                }
            }
            CsiShape::Complete { kind, len } => {
                if self.armed && self.pending.contains(&kind) {
                    // ★ 证据充分：类型匹配的查询正在等待 ⇒ 认领（序列本体随
                    //   裁决交还——消费者需从回复内容里取证据，不只看类型）。
                    let (seq, tail) = self.split_off(len);
                    FeedOutcome::Claimed { kind, seq, tail }
                } else {
                    // ★ 证据不足：形状对得上，但没有任何匹配查询在等 ⇒ 不得认领，
                    //   当普通按键原样交还（绝不能静默吃掉）。
                    FeedOutcome::Unclaimed {
                        replay: self.take_all(),
                    }
                }
            }
        }
    }

    /// 取走全部持有字节，并在其后追加 `extra`（放行路径用）。
    fn take_all_with(&mut self, extra: &[u8]) -> Vec<u8> {
        let mut out = self.take_all();
        out.extend_from_slice(extra);
        out
    }

    /// 取走全部持有字节并复位保持状态。
    fn take_all(&mut self) -> Vec<u8> {
        let out = std::mem::take(&mut self.held);
        self.first_capture_ms = None;
        out
    }

    /// 切走缓冲区前 `len` 字节，返回**（协议本体, 其后多余字节）**。
    ///
    /// 保持状态一次只容纳一条序列，故 `len` 之后不会再有第二条待消化序列；
    /// 多余部分只会来自「一次 read 带回回复 + 真实键入」。
    fn split_off(&mut self, len: usize) -> (Vec<u8>, Vec<u8>) {
        let cut = len.min(self.held.len());
        let tail = self.held.split_off(cut);
        let head = std::mem::take(&mut self.held);
        self.first_capture_ms = None;
        (head, tail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造一条完整 DA1 回复。
    fn da1() -> &'static [u8] {
        b"\x1b[?61;4c"
    }

    #[test]
    fn bounds_are_the_documented_values() {
        assert_eq!(RECOVERY_WINDOW, Duration::from_millis(1_000));
        assert_eq!(RECOVERY_WINDOW_MS, 1_000);
        assert_eq!(MAX_HELD_BYTES, 64);
    }

    // ── 证据门：本模块最硬的三条 ───────────────────────────────────────

    #[test]
    fn no_query_means_nothing_is_claimed_and_literal_survives_verbatim() {
        let mut r = InputReassembler::new();
        r.arm(true);
        // 形状是完整 DA1，但没有任何等待答复的查询 ⇒ 不得认领，
        // 必须按普通按键原样交还（上游：still enters the prompt exactly as before）。
        match r.feed(da1(), 0) {
            FeedOutcome::Unclaimed { replay } => assert_eq!(replay, da1()),
            other => panic!("expected Unclaimed, got {other:?}"),
        }
    }

    #[test]
    fn matching_query_claims_the_reply() {
        let mut r = InputReassembler::new();
        r.arm(true);
        r.note_query(ReplyKind::PrimaryDeviceAttributes);
        match r.feed(da1(), 0) {
            FeedOutcome::Claimed { kind, seq, tail } => {
                assert_eq!(kind, ReplyKind::PrimaryDeviceAttributes);
                assert_eq!(seq, da1(), "认领序列本体必须随裁决交还（消费者要取证据）");
                assert!(tail.is_empty(), "tail should be empty: {:?}", tail);
            }
            other => panic!("expected Claimed, got {other:?}"),
        }
        assert_eq!(r.held_len(), 0, "claimed reply must not stay held");
    }

    #[test]
    fn wrong_kind_query_does_not_claim() {
        let mut r = InputReassembler::new();
        r.arm(true);
        // 等的是 DSR，来的是 DA1 ⇒ 类型不匹配 ⇒ 证据不足。
        r.note_query(ReplyKind::DeviceStatusReport);
        match r.feed(da1(), 0) {
            FeedOutcome::Unclaimed { replay } => assert_eq!(replay, da1()),
            other => panic!("expected Unclaimed, got {other:?}"),
        }
    }

    #[test]
    fn clearing_the_query_closes_the_gate() {
        let mut r = InputReassembler::new();
        r.arm(true);
        r.note_query(ReplyKind::PrimaryDeviceAttributes);
        r.clear_query(ReplyKind::PrimaryDeviceAttributes);
        assert!(r.pending_queries().is_empty());
        match r.feed(da1(), 0) {
            FeedOutcome::Unclaimed { .. } => {}
            other => panic!("expected Unclaimed after clear, got {other:?}"),
        }
    }

    #[test]
    fn disarmed_and_idle_passes_everything_through() {
        let mut r = InputReassembler::new();
        // 未武装、无查询：连鼠标回报都不该被持有。
        assert_eq!(r.feed(da1(), 0), FeedOutcome::PassThrough);
        assert_eq!(r.feed(b"\x1b[<0;1;1M", 0), FeedOutcome::PassThrough);
        assert_eq!(r.feed(b"hello", 0), FeedOutcome::PassThrough);
        assert_eq!(r.held_len(), 0);
    }

    // ── 持有 / 放行 ────────────────────────────────────────────────────

    #[test]
    fn incomplete_fragment_is_held_then_completed() {
        let mut r = InputReassembler::new();
        r.arm(true);
        r.note_query(ReplyKind::PrimaryDeviceAttributes);
        assert_eq!(r.feed(b"\x1b[?", 0), FeedOutcome::Held);
        assert_eq!(r.held_len(), 3, "ESC [ ? 是 3 字节");
        match r.feed(b"61;4c", 10) {
            FeedOutcome::Claimed { kind, seq, tail } => {
                assert_eq!(kind, ReplyKind::PrimaryDeviceAttributes);
                assert_eq!(seq, da1());
                assert!(tail.is_empty());
            }
            other => panic!("expected Claimed, got {other:?}"),
        }
    }

    #[test]
    fn window_bound_releases_without_dropping_and_never_extends() {
        let mut r = InputReassembler::new();
        r.arm(true);
        assert_eq!(r.feed(b"\x1b[?", 0), FeedOutcome::Held);
        // 第 900ms 再喂一段：不得刷新首次捕获时刻
        assert_eq!(r.feed(b"61", 900), FeedOutcome::Held);
        // 第 1001ms 越过 1 秒界 ⇒ 放行，且**按到达顺序**、一字不丢
        match r.feed(b";4c", 1_001) {
            FeedOutcome::Released { replay } => {
                assert_eq!(replay, b"\x1b[?61;4c".to_vec(), "replay must be in arrival order");
            }
            other => panic!("expected Released, got {other:?}"),
        }
        assert_eq!(r.held_len(), 0);
    }

    #[test]
    fn byte_bound_releases_without_dropping() {
        let mut r = InputReassembler::new();
        r.arm(true);
        // 先喂 60 字节的不完整 CSI
        let mut head = vec![0x1b, b'['];
        head.extend(std::iter::repeat(b'0').take(58));
        assert_eq!(r.feed(&head, 0), FeedOutcome::Held);
        assert_eq!(r.held_len(), 60);
        // 再喂 5 字节 ⇒ 60+5=65 > 64 ⇒ 放行且不丢
        match r.feed(b"12345", 0) {
            FeedOutcome::Released { replay } => {
                assert_eq!(replay.len(), 65, "nothing may be dropped");
                assert_eq!(&replay[..2], b"\x1b[");
                assert_eq!(&replay[replay.len() - 5..], b"12345");
            }
            other => panic!("expected Released, got {other:?}"),
        }
    }

    #[test]
    fn claim_carries_the_trailing_bytes_back() {
        let mut r = InputReassembler::new();
        r.arm(true);
        r.note_query(ReplyKind::PrimaryDeviceAttributes);
        // 一次 read 同时带回回复与真实键入
        match r.feed(b"\x1b[?61;4cX", 0) {
            FeedOutcome::Claimed { kind, seq, tail } => {
                assert_eq!(kind, ReplyKind::PrimaryDeviceAttributes);
                assert_eq!(seq, da1(), "seq 只含被认领的序列本体，不含 tail");
                assert_eq!(tail, b"X".to_vec());
            }
            other => panic!("expected Claimed with tail, got {other:?}"),
        }
    }

    // ── 协议形态 ───────────────────────────────────────────────────────

    #[test]
    fn unrecognized_complete_csi_is_not_inserted_as_text() {
        let mut r = InputReassembler::new();
        r.arm(true);
        // `ESC [ Z` 是合法 CSI 但不是可认领回复 ⇒ 消费掉，不当文本
        match r.feed(b"\x1b[Z", 0) {
            FeedOutcome::Consumed { bytes, remainder } => {
                assert_eq!(bytes, b"\x1b[Z".to_vec());
                assert!(remainder.is_empty());
            }
            other => panic!("expected Consumed, got {other:?}"),
        }
    }

    #[test]
    fn consumed_sequence_carries_its_remainder_back() {
        let mut r = InputReassembler::new();
        r.arm(true);
        // 不可认领的 CSI 之后紧跟真实键入 ⇒ remainder 必须交还，不得丢弃
        match r.feed(b"\x1b[Zhi", 0) {
            FeedOutcome::Consumed { bytes, remainder } => {
                assert_eq!(bytes, b"\x1b[Z".to_vec());
                assert_eq!(remainder, b"hi".to_vec());
            }
            other => panic!("expected Consumed with remainder, got {other:?}"),
        }
    }

    #[test]
    fn damaged_csi_prefix_consumes_the_letter_as_terminator() {
        let mut r = InputReassembler::new();
        r.arm(true);
        // `ESC [` 之后紧跟裸 ASCII 字母：该字母落在终止字节区间内，成为终止字节。
        // 上游：「after a damaged CSI prefix, a bare ASCII letter can be consumed as
        // its terminator」。len = ESC + [ + Z = 3。
        match r.feed(b"\x1b[Z", 0) {
            FeedOutcome::Consumed { bytes, remainder } => {
                assert_eq!(bytes, b"\x1b[Z".to_vec());
                assert!(remainder.is_empty());
            }
            other => panic!("expected Consumed, got {other:?}"),
        }
    }

    #[test]
    fn lone_esc_is_incomplete_not_consumed() {
        assert_eq!(classify_csi(b"\x1b"), CsiShape::Incomplete);
        assert_eq!(classify_csi(b"\x1b["), CsiShape::Incomplete);
        assert_eq!(classify_csi(b""), CsiShape::NotCsi);
        assert_eq!(classify_csi(b"plain text"), CsiShape::NotCsi);
        assert_eq!(classify_csi(b"\x1bO"), CsiShape::NotCsi);
    }

    #[test]
    fn sgr_mouse_report_is_held_while_armed() {
        let mut r = InputReassembler::new();
        r.arm(true);
        r.note_query(ReplyKind::MouseReport);
        assert_eq!(r.feed(b"\x1b[<0;", 0), FeedOutcome::Held);
        assert_eq!(r.held_len(), 5);
        match r.feed(b"1;1M", 10) {
            FeedOutcome::Claimed { kind, .. } => {
                assert_eq!(kind, ReplyKind::MouseReport)
            }
            other => panic!("expected Claimed, got {other:?}"),
        }
    }

    #[test]
    fn dsr_decrpm_da2_shapes() {
        assert_eq!(
            classify_csi(b"\x1b[0n"),
            CsiShape::Complete {
                kind: ReplyKind::DeviceStatusReport,
                len: 4
            }
        );
        assert_eq!(
            classify_csi(b"\x1b[?2026;2$y"),
            CsiShape::Complete {
                kind: ReplyKind::DecPrivateModeReport,
                len: 11
            }
        );
        assert_eq!(
            classify_csi(b"\x1b[>0;276;c"),
            CsiShape::Complete {
                kind: ReplyKind::SecondaryDeviceAttributes,
                len: 10
            }
        );
        // 裸 ESC [ c 是 DA，不是回复 ⇒ Unrecognized
        assert_eq!(classify_csi(b"\x1b[c"), CsiShape::Unrecognized { len: 3 });
        // 公有前缀的 DECRPM 不算
        assert_eq!(
            classify_csi(b"\x1b[2026;2$y"),
            CsiShape::Unrecognized { len: 10 }
        );
    }

    #[test]
    fn state_resets_between_independent_runs() {
        let mut r = InputReassembler::new();
        r.arm(true);
        r.note_query(ReplyKind::PrimaryDeviceAttributes);
        assert!(matches!(r.feed(da1(), 0), FeedOutcome::Claimed { .. }));
        assert_eq!(r.held_len(), 0);
        // 认领后状态归零：紧接着的 CSI 碎片可重新持有（首次捕获时刻已重置）
        assert_eq!(r.feed(b"\x1b[?", 1), FeedOutcome::Held);
        assert_eq!(r.held_len(), 3);
        // 认领后旧的查询注销 ⇒ 新 DA1 不再被认领，原样放行
        r.clear_query(ReplyKind::PrimaryDeviceAttributes);
        match r.feed(b"61;4c", 2) {
            FeedOutcome::Unclaimed { replay } => {
                assert_eq!(replay, b"\x1b[?61;4c".to_vec())
            }
            other => panic!("expected Unclaimed, got {other:?}"),
        }
    }

    /// 门自证：把证据门判据关掉时，本断言必须见红。
    /// （变异探针见会话记录；本条是常驻回归。）
    #[test]
    fn evidence_gate_cannot_be_silently_removed() {
        let mut r = InputReassembler::new();
        r.arm(true);
        let out = r.feed(da1(), 0);
        assert!(
            !matches!(
                out,
                FeedOutcome::Claimed {
                    kind: ReplyKind::PrimaryDeviceAttributes,
                    ..
                }
            ),
            "evidence gate broken: claimed a DA1 reply with no outstanding query"
        );
    }

    // ── 2026-10-18 扩展：Kitty APC 回复 + 几何报告（B11 首发送点）────────
    //
    // 触发器：DESIGN-NEOCODE-B11-INPUT §B1「首个 TUI 内查询发送点出现时」——
    // 终端能力查询（kitty `a=q` 探针 / 14t / 16t / DA1 六色旗）需要这三类回复。

    #[test]
    fn kitty_apc_reply_claimed_only_when_awaited() {
        let reply = b"\x1b_Gi=31;OK\x1b\\";
        // 有等待 ⇒ 认领，且序列本体随裁决交还（消费者要解析 `;OK`）。
        let mut r = InputReassembler::new();
        r.arm(true);
        r.note_query(ReplyKind::KittyGraphicsReply);
        match r.feed(reply, 0) {
            FeedOutcome::Claimed { kind, seq, tail } => {
                assert_eq!(kind, ReplyKind::KittyGraphicsReply);
                assert_eq!(seq, reply.to_vec());
                assert!(tail.is_empty());
            }
            other => panic!("expected Claimed, got {other:?}"),
        }
        // 无等待 ⇒ 证据不足，原样交还（同 DA1 铁律，绝不静默吃掉）。
        let mut r = InputReassembler::new();
        r.arm(true);
        match r.feed(reply, 0) {
            FeedOutcome::Unclaimed { replay } => assert_eq!(replay, reply.to_vec()),
            other => panic!("expected Unclaimed, got {other:?}"),
        }
    }

    #[test]
    fn kitty_apc_fragment_is_held_then_completed() {
        let mut r = InputReassembler::new();
        r.arm(true);
        r.note_query(ReplyKind::KittyGraphicsReply);
        assert_eq!(r.feed(b"\x1b_Gi=31;", 0), FeedOutcome::Held);
        match r.feed(b"OK\x1b\\", 5) {
            FeedOutcome::Claimed { kind, seq, .. } => {
                assert_eq!(kind, ReplyKind::KittyGraphicsReply);
                assert_eq!(seq, b"\x1b_Gi=31;OK\x1b\\".to_vec());
            }
            other => panic!("expected Claimed, got {other:?}"),
        }
    }

    #[test]
    fn non_kitty_apc_is_consumed_not_text() {
        let mut r = InputReassembler::new();
        r.arm(true);
        // 非 `_G` 引导的 APC：协议字节，不作为文本插入。
        match r.feed(b"\x1b_Xjunk\x1b\\", 0) {
            FeedOutcome::Consumed { bytes, remainder } => {
                assert_eq!(bytes, b"\x1b_Xjunk\x1b\\".to_vec());
                assert!(remainder.is_empty());
            }
            other => panic!("expected Consumed, got {other:?}"),
        }
    }

    #[test]
    fn geometry_replies_claimed_by_leading_field() {
        let mut r = InputReassembler::new();
        r.arm(true);
        r.note_query(ReplyKind::TextAreaPixels);
        r.note_query(ReplyKind::CellPixels);
        match r.feed(b"\x1b[4;768;1024t", 0) {
            FeedOutcome::Claimed { kind, seq, .. } => {
                assert_eq!(kind, ReplyKind::TextAreaPixels);
                assert_eq!(seq, b"\x1b[4;768;1024t".to_vec());
            }
            other => panic!("expected Claimed 14t, got {other:?}"),
        }
        match r.feed(b"\x1b[6;16;8t", 1) {
            FeedOutcome::Claimed { kind, seq, .. } => {
                assert_eq!(kind, ReplyKind::CellPixels);
                assert_eq!(seq, b"\x1b[6;16;8t".to_vec());
            }
            other => panic!("expected Claimed 16t, got {other:?}"),
        }
        // 其它 `t` 报告（8t 窗口尺寸）不冒充几何回答 ⇒ 消费不认领。
        match r.feed(b"\x1b[8;24;80t", 2) {
            FeedOutcome::Consumed { bytes, .. } => assert_eq!(bytes, b"\x1b[8;24;80t".to_vec()),
            other => panic!("expected Consumed for 8t, got {other:?}"),
        }
        // 形状不整（字母落入终止区间，按损坏 CSI 律消费）⇒ 同样不认领。
        assert_eq!(
            classify_csi(b"\x1b[4;7x8;1024t"),
            CsiShape::Unrecognized { len: 6 }
        );
    }

    #[test]
    fn user_arrow_during_query_window_is_consumed_not_claimed() {
        // 管道决策记录（broker 侧契约）：查询窗内用户按方向键 ⇒ `CSI A`
        // 形状完整但非可认领回复 ⇒ Consumed。消费方（broker）**必须**把
        // Consumed.bytes 解码为按键交付，不得连同类判定一起丢弃。
        let mut r = InputReassembler::new();
        r.arm(true);
        r.note_query(ReplyKind::KittyGraphicsReply);
        match r.feed(b"\x1b[A", 0) {
            FeedOutcome::Consumed { bytes, .. } => assert_eq!(bytes, b"\x1b[A".to_vec()),
            other => panic!("expected Consumed, got {other:?}"),
        }
    }
}
