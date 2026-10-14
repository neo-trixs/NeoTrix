//! # nt_neocode_instructions —— 指令文件组装上限（纯规则，Z-props）
//!
//! ## 吸收来源
//!
//! 上游 `Twigpine/zero`（MIT）README「Extending Zero」节（CODE-ENFORCED）：
//!
//! > Zero appends project-specific guidance … from the first `AGENTS.md`,
//! > `ZERO.md`, or `.zero/AGENTS.md` file found in each directory from the
//! > git root down to your current working directory … Files are injected
//! > general-to-specific, **capped at 8 KiB per file and 32 KiB total**.
//!
//! | 上游机制 | 本模块对应符号 |
//! |---|---|
//! | 单件 8 KiB 上限 | [`PER_FILE_CAP_BYTES`]／[`truncate_to_cap`] |
//! | 总量 32 KiB 上限 | [`TOTAL_CAP_BYTES`]／[`assemble_capped`] |
//! | general-to-specific 顺序注入 | 调用方给序（本模块保序不重排） |
//!
//! ## 口径裁决（超总额时整件丢弃，不截半）
//!
//! 总量将超 ⇒ 丢弃剩余整件（记入 `dropped`），**不**把边界件截到"刚好塞满"。
//! 理由：半截文档（ mid-sentence ）比缺文档更误导 —— 调用方见 dropped 表
//! 可调顺序/精简源；残文无声混入则无从察觉。本判据由测试锁死。
//!
//! ## 字节与字符
//!
//! 上限单位是 **KiB（字节）**，故按字节截。但截断点必须落在字符边界上
//! （中文 3 字节/字，按字节硬切会留孤立 UTF-8 序列 —— 与 `truncate_tail`
//! 按字符计不同，此处是"字节预算＋字符边界"，见测试）。
//!
//! ## Safety
//!
//! 纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。
//! 文件发现（git root→cwd  walk）是调用方的事（需 I/O），本模块只做组装。

// ============================================================================
// 常量
// ============================================================================

/// 单件上限（字节）。上游：`8 KiB per file`。
pub const PER_FILE_CAP_BYTES: usize = 8 * 1024;

/// 总量上限（字节）。上游：`32 KiB total`。
pub const TOTAL_CAP_BYTES: usize = 32 * 1024;

// ============================================================================
// 组装
// ============================================================================

/// 组装结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Assembled {
    /// 留下的（路径，保留内容），**输入顺序不变**。
    pub included: Vec<(String, String)>,
    /// 留下内容的总字节数。
    pub total_bytes: usize,
    /// 因超总额丢弃的路径（按输入序）。
    pub dropped: Vec<String>,
    /// 被截到单件上限的路径。
    pub truncated: Vec<String>,
}

/// 按字节截到上限（落在字符边界上）。返回（保留部分，是否被截）。
///
/// `text.len() <= cap` ⇒ 原样返回 `(text, false)`。
pub fn truncate_to_cap(text: &str, cap: usize) -> (&str, bool) {
    if text.len() <= cap {
        return (text, false);
    }
    // 向下找字符边界（中文等多字节场景；最多回退 3 字节即命中）。
    let mut end = cap;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    (&text[..end], true)
}

/// 组装（默认上限）。输入按 general-to-specific 排好序喂入。
pub fn assemble(files: &[(String, String)]) -> Assembled {
    assemble_capped(files, PER_FILE_CAP_BYTES, TOTAL_CAP_BYTES)
}

/// 组装（显式上限，供测试小数字＋调用方调参）。
///
/// 1. 每件先截到 `per_file_cap`（记入 `truncated`）；
/// 2. 按序累加，`total + 件 > total_cap` 即停，剩余全记 `dropped`。
pub fn assemble_capped(files: &[(String, String)], per_file_cap: usize, total_cap: usize) -> Assembled {
    let mut out = Assembled::default();
    for (path, content) in files.iter() {
        let (kept, was_truncated) = truncate_to_cap(content, per_file_cap);
        if out.total_bytes + kept.len() > total_cap {
            // 整件丢弃：本件及之后全部（下标推进，不回查 —— 重名路径安全）。
            // 注意：本件虽算过截断形，但因未留用而不记入 `truncated`
            // （`truncated` ＝ "被截且留下"，丢件的截断形无意义）。
            let started = out.included.len() + out.dropped.len();
            for (p, _) in files.iter().skip(started) {
                out.dropped.push(p.clone());
            }
            break;
        }
        if was_truncated {
            out.truncated.push(path.clone());
        }
        out.total_bytes += kept.len();
        out.included.push((path.clone(), kept.to_string()));
    }
    out
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, size: usize) -> (String, String) {
        (path.to_string(), "x".repeat(size))
    }

    // ── 常量 ───────────────────────────────────────────────────────────

    #[test]
    fn caps_match_upstream() {
        assert_eq!(PER_FILE_CAP_BYTES, 8 * 1024);
        assert_eq!(TOTAL_CAP_BYTES, 32 * 1024);
    }

    // ── 截断 ───────────────────────────────────────────────────────────

    #[test]
    fn under_cap_untouched() {
        let (kept, t) = truncate_to_cap("hello", 100);
        assert_eq!(kept, "hello");
        assert!(!t);
    }

    #[test]
    fn exactly_at_cap_untouched() {
        let s = "y".repeat(64);
        let (kept, t) = truncate_to_cap(&s, 64);
        assert_eq!(kept, s);
        assert!(!t);
    }

    #[test]
    fn over_cap_trims_and_flags() {
        let big = "z".repeat(100);
        let (kept, t) = truncate_to_cap(&big, 64);
        assert_eq!(kept.len(), 64);
        assert!(t);
    }

    #[test]
    fn trim_lands_on_char_boundary() {
        // 中文 3 字节/字：cap=10 时 9 字节（3 字）是合法边界，10 不是
        let s = "你好世界测试";
        let (kept, t) = truncate_to_cap(s, 10);
        assert!(t);
        assert!(kept.is_char_boundary(kept.len()));
        assert_eq!(kept, "你好世", "9 字节三字，合法且最长");
        // 输出恒为合法 UTF-8（&str 契约天然保证，切分正确即成立）
        assert_eq!(kept.chars().count(), 3);
    }

    // ── 组装 ───────────────────────────────────────────────────────────

    #[test]
    fn empty_in_empty_out() {
        let out = assemble_capped(&[], 100, 200);
        assert!(out.included.is_empty());
        assert!(out.dropped.is_empty());
        assert_eq!(out.total_bytes, 0);
    }

    #[test]
    fn order_preserved_and_total_accounted() {
        let files = vec![file("a", 10), file("b", 20), file("c", 30)];
        let out = assemble_capped(&files, 100, 1000);
        assert_eq!(out.included.len(), 3);
        assert_eq!(out.total_bytes, 60);
        assert!(out.dropped.is_empty());
        assert!(out.truncated.is_empty());
    }

    #[test]
    fn per_file_truncation_recorded() {
        let files = vec![file("big", 200)];
        let out = assemble_capped(&files, 100, 1000);
        assert_eq!(out.included.len(), 1);
        assert_eq!(out.included[0].1.len(), 100);
        assert_eq!(out.truncated, vec!["big".to_string()]);
        assert_eq!(out.total_bytes, 100);
    }

    #[test]
    fn over_total_drops_whole_tail() {
        // ★ 口径：超总额整件丢，不截半凑数
        let files = vec![file("a", 60), file("b", 60), file("c", 60)];
        let out = assemble_capped(&files, 100, 100);
        assert_eq!(out.included.len(), 1, "只留 a");
        assert_eq!(out.dropped, vec!["b".to_string(), "c".to_string()]);
        assert_eq!(out.total_bytes, 60);
    }

    #[test]
    fn truncated_then_dropped_both_recorded() {
        let files = vec![file("big", 200), file("next", 200)];
        let out = assemble_capped(&files, 100, 100);
        // big 截到 100 占满总额，next 整件丢
        assert_eq!(out.truncated, vec!["big".to_string()]);
        assert_eq!(out.dropped, vec!["next".to_string()]);
    }
}
