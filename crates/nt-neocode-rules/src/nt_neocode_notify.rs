//! # nt_neocode_notify —— 通知路由纯规则（C1 最小件第一部分）
//!
//! 对标 cmux 通知系统（28k★ GPL，**只取机制不取代码**）：
//! * 通知有三条来路 —— **终端 OSC 序列**（9/99/777）、**CLI**（`cmux notify`）、
//!   **agent hooks**（Claude Code / OpenCode 等）。本文件管「形状 + 路由」，
//!   CLI 与 OSC 直写已接（2026-10-19）；OSC 99（Kitty 多段协议）与壳接线仍在后件。
//! * 通知即数据：标题 + 正文 + 来源 + 目标（哪个会话/pane）。
//!   字段全可选是有意的（越简单越好发），但**至少得有标题**（空通知无意义）。
//! * 路由四档：`silent`（记档不进人眼，测试/CI 默认）→ `log`
//!   （只写 stderr 一行，单测可断言）→ `desktop`（交 OS 通知中心，CI 永不生效）
//!   → `osc`（终端 OSC 序列直写，仅 TTY，方言 777/9/bel ＋ 2048B 序列预算 ——
//!   dsh-TUI 增量吸收 2026-10-19：序列级**字节**预算与字段级 char 封顶互补）。
//!   ⛔ **任何时候都不许“看起来发了但没发”** —— 路由档位由 emit 的调用方
//!   显式声明，缺档即 `silent`（记录可查，不假装通知过）。

/// 通知路由档位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyRoute {
    /// 静默只落档（测试/CI/无环境）。
    Silent,
    /// stderr 单行（本地可观测，不进通知中心）。
    Log,
    /// OS 桌面通知（真人前台环境）。
    Desktop,
    /// 终端 OSC 序列直写（仅 TTY；方言见 [`OscNotifyKind`]）。
    Osc,
}

impl NotifyRoute {
    /// 从环境变量解析路由档。**未设=Silent**（不许默认打扰用户）。
    /// `NEOCODE_NOTIFY_ROUTE`，合法值：`silent` / `log` / `desktop` / `osc`；
    /// 未知名 ⇒ Silent + `false`（调用方应记 warning，不得静默容错）。
    pub fn from_env(raw: Option<&str>) -> (Self, bool) {
        match raw.map(str::trim) {
            None => (Self::Silent, true),
            Some("silent") | Some("") => (Self::Silent, true),
            Some("log") => (Self::Log, true),
            Some("desktop") => (Self::Desktop, true),
            Some("osc") => (Self::Osc, true),
            Some(_) => (Self::Silent, false),
        }
    }
}

/// 一条通知（字段全可选，标题必填 —— 空标题即非法）。
///
/// `target` 对标 cmux 的 pane/workspace 定位：本仓首期填会话 id 或
/// agent 名（“谁需要你看什么”）；`source` 填发起工具/hook 名。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub body: String,
    pub source: String,
    pub target: String,
}

/// 形状校验：标题 trim 后非空。其余字段可空（空 body = 只报个事由）。
pub fn valid_notice(notice: &Notice) -> bool {
    !notice.title.trim().is_empty()
}

/// 渲染成单行人读文本（`log`/`desktop` 两档共用；行内含 target 与 source，
/// 不做花式排版 —— 通知的价值是“点亮一眼”不是“读完全文”）。
/// 空字段跳过（不渲染空壳 like `[]`）。
///
/// grok-build 吸收（xai-grok-hooks 尺寸上限）：逐字段封顶（title 256 / body
/// 4000 / source·target 各 128 字符，超了截断加 `…`）—— 无界行会淹 stderr
/// 单行落档与 osascript 实参（flood 路径）。截断走字符边界（中文不断半）。
pub fn render_line(notice: &Notice) -> String {
    let mut line = cut_field(notice.title.trim(), 256);
    let body = cut_field(notice.body.trim(), 4000);
    if !body.is_empty() {
        line.push_str(&format!("：{body}"));
    }
    let mut meta = String::new();
    let target = cut_field(notice.target.trim(), 128);
    if !target.is_empty() {
        meta.push_str(&format!("target={target} "));
    }
    let source = cut_field(notice.source.trim(), 128);
    if !source.is_empty() {
        meta.push_str(&format!("source={source}"));
    }
    if !meta.is_empty() {
        line.push_str(&format!(" [{meta}]"));
    }
    line
}

/// 定长截断（字符计数；超限尾加 `…`；短的不动 —— 空串与短串零行为变化）。
fn cut_field(raw: &str, max_chars: usize) -> String {
    if raw.chars().count() <= max_chars {
        return raw.to_owned();
    }
    let mut cut = raw
        .char_indices()
        .nth(max_chars)
        .map(|(i, _)| i)
        .unwrap_or(raw.len());
    while cut > 0 && !raw.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}…", &raw[..cut])
}

/// stderr 单行落档（`log` 档；测试断言它 = 断言“真的通知了”）。
/// 返回写出的行内容（测试用；生产忽略）。
pub fn emit_log_line(notice: &Notice) -> Option<String> {
    valid_notice(notice).then(|| format!("[nt_notify] {}", render_line(notice)))
}

// ---------------------------------------------------------------------------
// OSC 直写（`route=osc`；dsh-TUI 增量吸收 —— 序列构造纯规则，TTY 门在 bin 层）
// ---------------------------------------------------------------------------

/// OSC 通知序列的**总字节预算**（dsh-TUI 同数值：「OSC 777/9 apply an
/// additional 2048-byte sequence budget」）。
///
/// 部分终端对超长 OSC 整条丢弃或截出乱码 ⇒ 整条序列 ≤ 此预算，超了先裁正文。
/// 与 [`render_line`] 的字段级 char 封顶**互补**：那是「行不淹」，这是「序列不爆」。
pub const OSC_NOTIFY_BUDGET_BYTES: usize = 2048;

/// OSC 通知的终端方言。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscNotifyKind {
    /// OSC 777：`ESC ] 777 ; notify ; 标题 ; 正文 BEL`（Ghostty/WezTerm 系，有标题槽）。
    Osc777,
    /// OSC 9：`ESC ] 9 ; 标题：正文 BEL`（iTerm2/Warp 显式 osc9 系，标题前缀 ⇒
    /// 正文为空时仅标题 —— 绝不发空载荷通知）。
    Osc9,
    /// OSC bel：单发 `BEL`（不认 OSC 的终端响铃兜底，无载荷）。
    Bel,
}

impl OscNotifyKind {
    /// 从 env 值解析方言。**未设=777**（支持面最宽）；`777`/`9`/`bel` 合法；
    /// 未知名 ⇒ 777 + `false`（调用方应记 warning，不得静默容错）。
    pub fn from_env(raw: Option<&str>) -> (Self, bool) {
        match raw.map(str::trim) {
            None | Some("") | Some("777") => (Self::Osc777, true),
            Some("9") => (Self::Osc9, true),
            Some("bel") => (Self::Bel, true),
            Some(_) => (Self::Osc777, false),
        }
    }
}

/// 构造 OSC 通知序列（`route=osc` 专用；**TTY 判断在调用方**，本函数零 I/O）。
///
/// 卫生：控制字符（Cc 类：C0+C1+DEL）先替空格再嵌 —— BEL（0x07）与 ESC
/// （0x1B）是 OSC 的**定界符**，标题/正文里出现即错帧（注入）；其余 Cc 无
/// 显示意义且可能被终端解释，一并不放行。
/// 预算：整条 ≤ [`OSC_NOTIFY_BUDGET_BYTES`] 字节；超了先裁正文、再裁标题
/// （正文是信息、标题是身份 —— 预算紧张先保身份）；裁点走字符边界
/// （中文不断半）并补 `…`（计入预算）。
/// 标题非法（[`valid_notice`] == false）⇒ `None`。
pub fn osc_sequence(kind: OscNotifyKind, notice: &Notice) -> Option<String> {
    if !valid_notice(notice) {
        return None;
    }
    let title = sanitize_control(notice.title.trim());
    let body = sanitize_control(notice.body.trim());
    match kind {
        OscNotifyKind::Osc777 => {
            // 固定开销 15B：ESC(1) + "]777;notify;"(12) + 标题↔正文 ";"(1) + BEL(1)。
            const OVERHEAD: usize = 15;
            let title = truncate_to_bytes(&title, OSC_NOTIFY_BUDGET_BYTES.saturating_sub(OVERHEAD));
            let body_budget = OSC_NOTIFY_BUDGET_BYTES.saturating_sub(OVERHEAD + title.len());
            let body = truncate_to_bytes(&body, body_budget);
            Some(format!("\u{1b}]777;notify;{title};{body}\u{7}"))
        }
        OscNotifyKind::Osc9 => {
            // 固定开销 5B：ESC(1) + "]9;"(3) + BEL(1)。显式 osc9 走「标题：正文」前缀
            // （iTerm2/Warp 语法）⇒ 正文空则仅标题 —— 绝不发空载荷通知。
            let message = if body.is_empty() {
                title
            } else {
                format!("{title}：{body}")
            };
            let message = truncate_to_bytes(&message, OSC_NOTIFY_BUDGET_BYTES - 5);
            Some(format!("\u{1b}]9;{message}\u{7}"))
        }
        OscNotifyKind::Bel => {
            // 无载荷：单发 BEL 让不认 OSC 的终端响铃（dsh-TUI bel 兜底语义）。
            Some("\u{7}".to_owned())
        }
    }
}

/// 按**字节**预算裁字段（终端按字节看 OSC 序列）：不超→原样；超→字符边界
/// 截断并补 `…`（`…` 计入预算）。预算小到放不下 `…`（<3B）⇒ 空串
/// （宁缺勿以无标记的截断冒充全文）。
fn truncate_to_bytes(s: &str, max_bytes: usize) -> String {
    const ELLIPSIS: &str = "…";
    if s.len() <= max_bytes {
        return s.to_owned();
    }
    if max_bytes < ELLIPSIS.len() {
        return String::new();
    }
    let keep = max_bytes - ELLIPSIS.len();
    let mut cut = keep;
    while cut > 0 && !s.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}…", &s[..cut])
}

/// 控制字符（Cc 类：C0+C1+DEL）替空格；其余原样（含 CJK/全角标点）。
fn sanitize_control(raw: &str) -> String {
    raw.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_env_defaults_silent_and_rejects_unknown() {
        assert_eq!(NotifyRoute::from_env(None), (NotifyRoute::Silent, true));
        assert_eq!(NotifyRoute::from_env(Some("")), (NotifyRoute::Silent, true));
        assert_eq!(NotifyRoute::from_env(Some("log")), (NotifyRoute::Log, true));
        assert_eq!(
            NotifyRoute::from_env(Some("desktop")),
            (NotifyRoute::Desktop, true)
        );
        assert_eq!(NotifyRoute::from_env(Some("osc")), (NotifyRoute::Osc, true));
        // 未知名：静默 + false（调用方必须 warning）。
        assert_eq!(
            NotifyRoute::from_env(Some("loud")),
            (NotifyRoute::Silent, false)
        );
    }

    #[test]
    fn empty_title_is_invalid() {
        assert!(!valid_notice(&Notice {
            title: "   ".into(),
            body: "x".into(),
            source: "s".into(),
            target: "t".into(),
        }));
        assert!(valid_notice(&Notice {
            title: "x".into(),
            body: String::new(),
            source: String::new(),
            target: String::new(),
        }));
    }

    #[test]
    fn render_skips_empty_fields_and_keeps_order() {
        let notice = Notice {
            title: "needs you".into(),
            body: "waiting on approval".into(),
            source: "run".into(),
            target: "convo-1".into(),
        };
        assert_eq!(
            render_line(&notice),
            "needs you：waiting on approval [target=convo-1 source=run]"
        );
        let bare = Notice {
            title: "t".into(),
            body: String::new(),
            source: String::new(),
            target: String::new(),
        };
        assert_eq!(render_line(&bare), "t");
    }

    /// grok-build 吸收守门：超长字段封顶（中文不断半）+ 短串零行为。
    /// 变异：摘截断 ⇒ 超长红；截断按字节 ⇒ 中文断半红（测试含 CJK）。
    #[test]
    fn render_line_caps_long_fields() {
        let big_body = "测".repeat(5000);
        let line = render_line(&Notice {
            title: "t".into(),
            body: big_body,
            source: String::new(),
            target: String::new(),
        });
        assert_eq!(line.chars().count(), 1 + 1 + 4000 + 1, "t+：+4000字+…：{}", line.chars().count());
        assert!(line.starts_with("t：测"), "头不断：{line}");
        assert!(line.ends_with('…'), "截断须打标记：{line}");
        // 短串零行为：与既有样例逐位一致（ caps 不得改短串）。
        assert_eq!(
            render_line(&Notice {
                title: "t".into(),
                body: "b".into(),
                source: String::new(),
                target: String::new(),
            }),
            "t：b"
        );
        // title 256 封顶。
        let line = render_line(&Notice {
            title: "x".repeat(300),
            body: String::new(),
            source: String::new(),
            target: String::new(),
        });
        assert_eq!(line.chars().count(), 256 + 1, "256 字 + …：{line}");
    }

    #[test]
    fn emit_log_only_when_valid() {
        assert!(emit_log_line(&Notice {
            title: "  ".into(),
            body: String::new(),
            source: String::new(),
            target: String::new(),
        })
        .is_none());
        assert_eq!(
            emit_log_line(&Notice {
                title: "ok".into(),
                body: String::new(),
                source: "s".into(),
                target: "t".into(),
            }),
            Some("[nt_notify] ok [target=t source=s]".to_owned())
        );
    }

    /// OSC 方言解析：`777`（默认）/ `9` / `bel` 合法；其余（含 Kitty `99` 未实现）
    /// 回退 777 + false ⇒ 调用方 warning。
    #[test]
    fn osc_kind_env_defaults_to_777_and_rejects_unknown() {
        assert_eq!(OscNotifyKind::from_env(None), (OscNotifyKind::Osc777, true));
        assert_eq!(
            OscNotifyKind::from_env(Some("777")),
            (OscNotifyKind::Osc777, true)
        );
        assert_eq!(
            OscNotifyKind::from_env(Some("9")),
            (OscNotifyKind::Osc9, true)
        );
        assert_eq!(
            OscNotifyKind::from_env(Some("bel")),
            (OscNotifyKind::Bel, true)
        );
        assert_eq!(
            OscNotifyKind::from_env(Some("99")),
            (OscNotifyKind::Osc777, false)
        );
    }

    /// OSC 777 定帧：`ESC ]777;notify;标题;正文 BEL` 逐字节形状。
    #[test]
    fn osc_777_sequence_shape() {
        let notice = Notice {
            title: "needs you".into(),
            body: "waiting on approval".into(),
            source: "run".into(),
            target: "convo-1".into(),
        };
        assert_eq!(
            osc_sequence(OscNotifyKind::Osc777, &notice).unwrap(),
            "\u{1b}]777;notify;needs you;waiting on approval\u{7}"
        );
    }

    /// OSC 9 标题前缀（iTerm2/Warp 显式 osc9 语义）：`标题：正文`；空正文仅标题。
    #[test]
    fn osc_9_sequence_uses_title_prefix_and_title_fallback() {
        let with_body = Notice {
            title: "t".into(),
            body: "b".into(),
            source: String::new(),
            target: String::new(),
        };
        assert_eq!(
            osc_sequence(OscNotifyKind::Osc9, &with_body).unwrap(),
            "\u{1b}]9;t：b\u{7}"
        );
        let title_only = Notice {
            title: "t".into(),
            body: "  ".into(),
            source: String::new(),
            target: String::new(),
        };
        assert_eq!(
            osc_sequence(OscNotifyKind::Osc9, &title_only).unwrap(),
            "\u{1b}]9;t\u{7}"
        );
    }

    /// dsh-TUI 增量守门：2048 字节**字节级**预算（非字符数）＋正文先裁标题保身份。
    /// 变异：摘预算 ⇒ 超长红；改按字符数裁 ⇒ CJK 夹具超预算红。
    #[test]
    fn osc_sequence_respects_byte_budget_and_keeps_title_identity() {
        let big_body = Notice {
            title: "T".into(),
            body: "测".repeat(3000), // 9000B（≥2048）
            source: String::new(),
            target: String::new(),
        };
        let seq = osc_sequence(OscNotifyKind::Osc777, &big_body).unwrap();
        assert!(
            seq.len() <= OSC_NOTIFY_BUDGET_BYTES,
            "序列 {}B 超预算",
            seq.len()
        );
        let prefix = "\u{1b}]777;notify;T;";
        assert!(seq.starts_with(prefix), "标题身份须完整保留");
        assert!(seq.ends_with("…\u{7}"), "正文截断须有标记");
        // 极限：标题也巨大 ⇒ 仍 ≤ 预算，标题被裁成带标记、正文让位为空。
        let huge_title = Notice {
            title: "题".repeat(3000),
            body: "测".repeat(3000),
            source: String::new(),
            target: String::new(),
        };
        let seq2 = osc_sequence(OscNotifyKind::Osc777, &huge_title).unwrap();
        assert!(seq2.len() <= OSC_NOTIFY_BUDGET_BYTES);
        assert!(seq2.starts_with("\u{1b}]777;notify;题"));
        assert!(seq2.contains('…'));
    }

    /// 卫生守门：定界符（BEL/ESC）与控制字符不得从标题/正文漏进序列中间。
    /// 变异：摘 sanitize ⇒ 本测红（BEL 提前结帧 / ESC 注入）。
    #[test]
    fn osc_sequence_sanitizes_control_chars() {
        let dirty = Notice {
            title: "a\u{7}b\u{1b}c".into(),
            body: "d\u{1b}e\u{0}f".into(),
            source: String::new(),
            target: String::new(),
        };
        let seq = osc_sequence(OscNotifyKind::Osc777, &dirty).unwrap();
        assert_eq!(seq, "\u{1b}]777;notify;a b c;d e f\u{7}");
        // 中段不得再出现定界符（去首 ESC/尾 BEL 后）。
        let mid = &seq[1..seq.len() - 1];
        assert!(!mid.contains('\u{7}'));
        assert!(!mid.contains('\u{1b}'));
    }

    /// 非法标题对 OSC 面同样拒绝（None，不构造序列）。
    #[test]
    fn osc_sequence_none_when_title_invalid() {
        let bad = Notice {
            title: "   ".into(),
            body: "x".into(),
            source: String::new(),
            target: String::new(),
        };
        assert!(osc_sequence(OscNotifyKind::Osc777, &bad).is_none());
        assert!(osc_sequence(OscNotifyKind::Osc9, &bad).is_none());
        assert!(osc_sequence(OscNotifyKind::Bel, &bad).is_none());
    }

    /// OSC bel：单发 `BEL`（无载荷；卫生与预算不适用）。
    #[test]
    fn osc_bel_sequence_is_single_bell() {
        let notice = Notice {
            title: "anything".into(),
            body: "ignored".into(),
            source: String::new(),
            target: String::new(),
        };
        assert_eq!(osc_sequence(OscNotifyKind::Bel, &notice).unwrap(), "\u{7}");
    }
}
