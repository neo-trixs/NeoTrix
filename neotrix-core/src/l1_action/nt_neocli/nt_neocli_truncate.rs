//! # nt_neocli_truncate —— 尾部截断 + 中部截断（窄终端契约，纯规则）
//!
//! ## 吸收来源（零克隆取源，2026-10-12）
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT，4.3k★）`docs/interaction.en.md`
//! 「Launchpad」+「Image preview card」两节（CODE-ENFORCED）：
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 超长段落在**尾部**截断 + 尾随 `…`（permission 段**永不**截断） | 「over-long segments are truncated at the tail with a trailing `…` (the permission segment is never truncated)」 | [`truncate_tail`] |
//! | 窄终端用**中部截断**契约（保留头尾） | 「narrow terminal truncate-middle contract」 | [`truncate_middle`] |
//! | 标题过宽时**先缩文件名中部** | 「a title wider than the transcript area shortens the file name in its middle first」 | [`truncate_middle`] |
//!
//! ## 为什么单独成文件，而不是塞进 `nt-term-viz`
//!
//! `nt-term-viz` 已有 [`nt_term_viz::truncate_to`]（**只保头部**）。
//! 上游明确有**两种**截断形态（尾部 / 中部），且**用途不同**：
//! 尾部用于段落成行，中部用于窄终端与标题。
//! 若把中部截断塞进 `nt-term-viz`，会让那个 crate 的「显示原语」职责变胖
//! （它已有 bar/panel/table/tree/sparkline 五族）。
//! ⇒ 本模块是 `nt_neocli` 的**终端呈现规则**层，与渲染原语分层。
//!
//! ## ⚠️ 与 `nt-term-viz` 的边界
//!
//! 本模块按**字符**计宽（上游写的 `chars`）；`nt-term-viz` 的 `truncate_to`
//! 按**显示列**（`display_width`，含 East Asian wide / emoji）。
//! 两者**不可互换**：中文/emoji 在 `display_width` 下占 2 格。
//! 本模块的 `max_chars` 语义是「字符数」，**不是列宽** —— 显式命名区分。
//!
//! ## Safety
//!
//! 纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。
//! 所有切分都校验 char boundary ⇒ 不会在多字节字符中间切断。

use crate::l1_action::nt_neocli::nt_neocli_status::ContextReadout;

// ============================================================================
// 尾部截断（段落成行）
// ============================================================================

/// 尾部截断：超过 `max_chars` 个字符 ⇒ 保留前 `max_chars - 1` + `…`。
///
/// `max_chars == 0` ⇒ 返回空串（无空间可显示）。
///
/// ⚠️ `max_chars` 是**字符数**，不是显示列宽。需要列宽语义请用
/// `nt_term_viz::truncate_to`（它按 `display_width` 计）。
pub fn truncate_tail(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    // 留 1 格给省略号
    let head: String = s.chars().take(max_chars - 1).collect();
    format!("{head}…")
}

// ============================================================================
// 中部截断（窄终端 / 标题）
// ============================================================================

/// 中部截断：超过 `max_chars` 个字符 ⇒ 保留**头尾** + `…`。
///
/// 头得 `(max_chars - 1) / 2`，尾得 `(max_chars - 1 + 1) / 2` ——
/// 头尾合计 `max_chars - 1`，加省略号恰好 `max_chars`。
///
/// 窄终端契约的理由：只保头部会让用户**看不到结尾**（结尾常是版本号、
/// 状态、扩展名等关键信息）；只保尾部则认不出是什么。头尾都留一点，
/// 是窄宽度下的最优折中。
pub fn truncate_middle(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    let budget = max_chars - 1; // 省略号占 1
    let head = budget / 2;
    let tail = budget - head;
    let head_s: String = s.chars().take(head).collect();
    let tail_s: String = s.chars().skip(count - tail).collect();
    format!("{head_s}…{tail_s}")
}

/// 按显示列宽做尾部截断（代理到 `nt-term-viz`）。
///
/// 需要「中文/emoji 占 2 列」语义时用 `nt_term_viz::truncate_to`，
/// **不要**用 [`truncate_tail`]（后者按字符计）。
pub fn truncate_tail_cols(s: &str, max_cols: usize) -> String {
    nt_term_viz::truncate_to(s, max_cols)
}

// ============================================================================
// 上游那条硬规则：permission 段永不截断
// ============================================================================

/// 段的显示裁决。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentPolicy {
    /// 永不截断（permission 段）。
    NeverTruncate,
    /// 按尾部截断。
    Tail,
}

/// 渲染一个段。`NeverTruncate` ⇒ 原样返回（**永不截断**）。
///
/// 上游：「the permission segment is **never truncated**」——
/// 这是硬规则，因为截断 permission 会让用户误判当前权限模式。
pub fn render_segment(s: &str, max_chars: usize, policy: SegmentPolicy) -> String {
    match policy {
        SegmentPolicy::NeverTruncate => s.to_string(),
        SegmentPolicy::Tail => truncate_tail(s, max_chars),
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // ── 尾部截断 ───────────────────────────────────────────────────────

    #[test]
    fn short_string_is_untouched() {
        assert_eq!(truncate_tail("hello", 10), "hello");
        assert_eq!(truncate_tail("hello", 5), "hello", "exactly at limit");
    }

    #[test]
    fn over_limit_trims_tail_with_ellipsis() {
        assert_eq!(truncate_tail("hello world", 8), "hello w…");
        assert_eq!(truncate_tail("abcdef", 1), "…", "only the ellipsis fits");
    }

    #[test]
    fn zero_max_returns_empty() {
        assert_eq!(truncate_tail("hello", 0), "");
    }

    #[test]
    fn tail_counts_chars_not_bytes() {
        // 2000 个 'é' = 2000 字符 / 4000 字节
        let s = "é".repeat(50);
        let out = truncate_tail(&s, 10);
        assert_eq!(out.chars().count(), 10, "must be 10 chars, not bytes");
        assert!(out.ends_with('…'));
    }

    #[test]
    fn tail_never_splits_a_char() {
        let s = "你好世界".repeat(20); // 80 字符
        let out = truncate_tail(&s, 7);
        assert!(out.is_char_boundary(6));
        assert!(out.ends_with('…'));
    }

    // ── 中部截断 ───────────────────────────────────────────────────────

    #[test]
    fn middle_keeps_head_and_tail() {
        assert_eq!(truncate_middle("abcdefghij", 7), "abc…hij");
    }

    #[test]
    fn middle_short_string_is_untouched() {
        assert_eq!(truncate_middle("abc", 10), "abc");
        assert_eq!(truncate_middle("abc", 3), "abc");
    }

    #[test]
    fn middle_odd_budget_puts_extra_in_tail() {
        // max 9 ⇒ budget 8 ⇒ head 4 / tail 4
        assert_eq!(truncate_middle("0123456789ABCDEFGHIJ", 9), "0123…GHIJ");
    }

    #[test]
    fn middle_zero_max_returns_empty() {
        assert_eq!(truncate_middle("hello", 0), "");
    }

    #[test]
    fn middle_never_splits_a_char() {
        let s = "你好世界".repeat(30);
        let out = truncate_middle(&s, 9);
        // 头 4 + … + 尾 4
        assert_eq!(out.chars().count(), 9);
        assert!(out.starts_with("你好世"));
        assert!(out.ends_with("好世界"));
    }

    #[test]
    fn middle_preserves_total_length() {
        // 关键性质：输出长度 == max_chars（不超）
        for max in [5usize, 9, 15, 40] {
            let s = "x".repeat(100);
            assert_eq!(
                truncate_middle(&s, max).chars().count(),
                max,
                "middle truncation must fit max_chars"
            );
        }
    }

    // ── permission 段永不截断 ─────────────────────────────────────────

    #[test]
    fn permission_segment_is_never_truncated() {
        let long = "very-long-permission-name-that-exceeds-budget";
        assert_eq!(
            render_segment(long, 8, SegmentPolicy::NeverTruncate),
            long,
            "permission must never be truncated"
        );
    }

    #[test]
    fn tail_policy_does_truncate() {
        assert_eq!(
            render_segment("abcdef", 4, SegmentPolicy::Tail),
            "abc…"
        );
    }

    // ── 与 ContextReadout 的协作 ───────────────────────────────────────

    #[test]
    fn readout_condensed_survives_truncation() {
        // condensed() 自身可能超宽，调用方应再截断。
        // 本例 condensed() 只有 26 字符 < 40 ⇒ 原样返回（不截断）。
        let ro = ContextReadout::new(12_400, 20_000);
        let s = ro.condensed();
        let out = truncate_tail(&s, 40);
        assert!(
            out.chars().count() <= 40,
            "truncation must never exceed max_chars"
        );
        assert_eq!(out, s, "under-limit input is returned verbatim");
    }

    #[test]
    fn long_condensed_string_gets_truncated() {
        // 构造一个必然超宽的输入
        let long = "x".repeat(100);
        let out = truncate_tail(&long, 40);
        assert_eq!(out.chars().count(), 40);
        assert!(out.ends_with('…'));
    }
}
