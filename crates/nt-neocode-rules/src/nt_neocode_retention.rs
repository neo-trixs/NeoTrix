//! # nt_neocode_retention —— 有界历史留存语义（纯规则，Z11）
//!
//! ## 吸收来源
//!
//! 上游 `Twigpine/zero`（MIT，1.7k★）README「Common Commands › `cron`」节
//! （CODE-ENFORCED —— 留存行为逐条文档化）：
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 每个任务只留最新 1000 条 run 结果 | 「Cron keeps the newest 1,000 run outcomes per job in `runs.jsonl`」 | [`RETAINED_RUNS`]／[`retain_tail`] |
//! | 每次新 run 用保留尾**原子替换**整份历史 | 「Each new run atomically replaces the history with the retained tail」 | [`retain_tail`]（算尾；原子 rename 是调用方 I/O，见边界） |
//! | 存量超大历史在**下一次 run 时**才修剪（不主动扫） | 「existing larger histories are trimmed on their next run」 | 同上（修剪时机＝写入时，非后台任务） |
//! | 脏行与 ≥1MiB 遗留行在读/压缩时跳过 | 「Malformed records and legacy lines of 1 MiB or more are skipped when reading or compacting history」 | [`should_skip_line`] |
//! | 新超大记录直接拒绝 | 「new records of that size are rejected」 | [`accept_record`] |
//! | 会话目录与触发计数不受影响 | 「This retention does not delete session directories or reset fire counts」 | 只碰记录行，不碰其他状态（本模块无其他状态可碰） |
//!
//! ## 与 `nt_neocode_undo` 的关系
//!
//! `undo` 是**内存撤销栈**（cap 100，丢最旧，调用方显式 `clear`）。
//! 本模块是** durable 历史留存**（cap 1000，脏行容错，读写双向门）。
//! 两者正交：undo 管"这一轮编辑"，retention 管"落盘历史别无限长、
//! 别被一行脏数据卡死"。不合并（NTS-B09 一模块一职责）。
//!
//! ## Safety
//!
//! 纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。
//! "原子替换"的文件系统部分（tmp＋rename）是调用方的事，本模块只算"留哪条尾"。

// ============================================================================
// 常量
// ============================================================================

/// 每个任务保留的最新 run 结果条数。上游：`newest 1,000`。
pub const RETAINED_RUNS: usize = 1_000;

/// 脏行阈值（字节）。≥ 此大小的行在读/压缩时跳过，新记录达此大小直接拒绝。
///
/// 上游：`1 MiB or more`。取 `1 << 20`（二进制 MiB，非十进制 MB ——
/// 与"1 MiB"字面一致；若上游指十进制，此常量改一处即可，判据不变）。
pub const MAX_RECORD_BYTES: u64 = 1 << 20;

// ============================================================================
// 留存
// ============================================================================

/// 算保留尾：留最新 `RETAINED_RUNS` 条，顺序不变（旧→新）。
///
/// 调用方拿此尾**原子替换**整份历史（tmp 写＋rename，上游语义）。
/// 存量超大的也在此时被修剪 —— **没有独立的后台修剪任务**
/// （上游："trimmed on their next run"）。
pub fn retain_tail(records: Vec<String>) -> Vec<String> {
    if records.len() <= RETAINED_RUNS {
        return records;
    }
    records[records.len() - RETAINED_RUNS..].to_vec()
}

/// 该行读/压缩时是否跳过：脏标记或字节数 ≥ 阈值。
///
/// `malformed` 由调用方的行解析器判定（本模块不定义"脏"的格式 ——
/// 那是各存储格式自己的事）；`byte_len` 是该行原始字节数。
pub fn should_skip_line(malformed: bool, byte_len: u64) -> bool {
    malformed || byte_len >= MAX_RECORD_BYTES
}

/// 新记录能否写入：字节数必须 **<** 阈值（等于阈值即拒，上游 "of that size"）。
pub fn accept_record(byte_len: u64) -> bool {
    byte_len < MAX_RECORD_BYTES
}

/// 过滤一批读到的行：去脏＋去超大，保序。
///
/// 返回 `(kept, skipped)` —— 跳过数供诊断（"历史里 N 行脏行被略过"），
/// 不静默（上游跳过是**有意的**，不是"没看见"）。
pub fn filter_lines(lines: Vec<(String, bool, u64)>) -> (Vec<String>, usize) {
    let mut kept = Vec::new();
    let mut skipped = 0usize;
    for (line, malformed, len) in lines {
        if should_skip_line(malformed, len) {
            skipped += 1;
        } else {
            kept.push(line);
        }
    }
    (kept, skipped)
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn numbered(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("run-{i}")).collect()
    }

    // ── 留存 ───────────────────────────────────────────────────────────

    #[test]
    fn under_cap_untouched() {
        let v = numbered(500);
        assert_eq!(retain_tail(v.clone()).len(), 500);
        assert_eq!(retain_tail(v.clone()), v, "顺序不得变");
    }

    #[test]
    fn exactly_at_cap_untouched() {
        assert_eq!(retain_tail(numbered(RETAINED_RUNS)).len(), RETAINED_RUNS);
    }

    #[test]
    fn over_cap_keeps_newest_tail_in_order() {
        // ★ 上游核心：留最新 1000，旧→新保序
        let out = retain_tail(numbered(RETAINED_RUNS + 50));
        assert_eq!(out.len(), RETAINED_RUNS);
        assert_eq!(out[0], format!("run-{}", 50), "最旧的 50 条被丢");
        assert_eq!(
            out[RETAINED_RUNS - 1],
            format!("run-{}", RETAINED_RUNS + 49),
            "最新一条必须在"
        );
    }

    #[test]
    fn empty_stays_empty() {
        assert!(retain_tail(vec![]).is_empty());
    }

    #[test]
    fn constants_match_upstream() {
        assert_eq!(RETAINED_RUNS, 1_000);
        assert_eq!(MAX_RECORD_BYTES, 1 << 20);
    }

    // ── 脏行 ───────────────────────────────────────────────────────────

    #[test]
    fn malformed_skipped_even_if_small() {
        assert!(should_skip_line(true, 10));
    }

    #[test]
    fn oversized_skipped_even_if_wellformed() {
        assert!(should_skip_line(false, MAX_RECORD_BYTES));
        assert!(should_skip_line(false, MAX_RECORD_BYTES + 1));
        assert!(!should_skip_line(false, MAX_RECORD_BYTES - 1), "阈值以下是合法行");
    }

    #[test]
    fn new_record_at_threshold_rejected() {
        // ★ "of that size are rejected" —— 等于阈值即拒（非 > 才拒）
        assert!(!accept_record(MAX_RECORD_BYTES));
        assert!(!accept_record(MAX_RECORD_BYTES + 100));
        assert!(accept_record(MAX_RECORD_BYTES - 1));
        assert!(accept_record(0));
    }

    #[test]
    fn filter_keeps_order_and_counts_skipped() {
        let lines = vec![
            ("ok-1".to_string(), false, 10),
            ("bad".to_string(), true, 10),
            ("big".to_string(), false, MAX_RECORD_BYTES),
            ("ok-2".to_string(), false, 20),
        ];
        let (kept, skipped) = filter_lines(lines);
        assert_eq!(kept, vec!["ok-1".to_string(), "ok-2".to_string()]);
        assert_eq!(skipped, 2, "跳过数必须上报，不静默");
    }

    #[test]
    fn filter_empty_is_empty() {
        let (kept, skipped) = filter_lines(vec![]);
        assert!(kept.is_empty());
        assert_eq!(skipped, 0);
    }
}
