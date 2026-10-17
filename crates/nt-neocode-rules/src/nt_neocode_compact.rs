//! # nt_neocode_compact —— 会话压缩规划（纯规则）
//!
//! ## 吸收来源
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT）：`/compact`（压缩）＋ `/fork`
//! （压缩经由 fork 保留原会话）；OpenCode `/compact`（别名 `/summarize`）。
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 压缩将会话折叠为检查点，老会话保留 | dsh-TUI「`/model` switches by forking」＋ compaction checkpoint 语义 | [`CompactDecision::Compact`]（fold + checkpoint） |
//! | 只在需要时压缩 | OpenCode `/compact` 为显式动作；`CompactionPipeline.auto_compact_threshold` 为自动阈值 | [`should_compact`]（fraction ≥ threshold 才压） |
//! | 保留最近 N 条 | `addressable_store::compact(keep_recent)`（「仅保留最近 N 条完整内容，其余替换为引用」） | [`CompactPlan.keep_count`] |
//!
//! ## 与既有代码的关系（NTS-B10 化为已有）
//!
//! - **不重造压缩执行器**：`nt_core_gwt::CompactionPipeline`（5 层管线）与
//!   `addressable_store::compact(keep_recent)` 已存在。本模块只做**规划层**：
//!   「该不该压、压多少、留什么检查点」—— 执行仍走既有管线。
//! - 复用 `Turn::Compaction`（[`crate::nt_neocode_migrate::Turn`]）
//!   作检查点形状；复用 [`crate::nt_neocode_status::ContextReadout`]
//!   的 fraction 作阈值输入。
//!
//! ## Safety
//!
//! 纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

use crate::nt_neocode_migrate::Turn;

// ============================================================================
// 常量
// ============================================================================

/// 默认自动压缩阈值（占用率 ≥ 此值才压）。
///
/// 对齐 `CompactionPipeline.auto_compact_threshold` 的语义（显式动作不受此限，
/// 见 [`should_compact`] 的 `force` 参数）。
pub const DEFAULT_AUTO_THRESHOLD: f64 = 0.85;

/// 默认保留轮数（与 `addressable_store::compact` 的 `keep_recent` 同义）。
pub const DEFAULT_KEEP_RECENT: usize = 10;

// ============================================================================
// 规划
// ============================================================================

/// 压缩裁决。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompactDecision {
    /// 不压缩（附理由，供 `--dry-run` / 状态行展示）。
    NoOp { reason: &'static str },
    /// 压缩：折叠最旧的 `fold_count` 轮，保留最新的 `keep_count` 轮，
    /// 并写入 `checkpoint`（`Turn::Compaction`）。
    Compact {
        fold_count: usize,
        keep_count: usize,
        checkpoint: Turn,
    },
    /// 另起 part（DS-Bot 吸收）：已到停止点时**不折叠**，只写 handoff note
    /// 并在新 part 继续。note 只记轮数/去向，**不编造**被折叠的内容
    /// （与 `Compact` checkpoint 同一诚实律）。
    NewPart { handoff_note: String },
}

impl CompactDecision {
    /// 是否会实际改变会话状态（压缩或另起 part）。
    pub fn will_compact(&self) -> bool {
        matches!(
            self,
            CompactDecision::Compact { .. } | CompactDecision::NewPart { .. }
        )
    }
}

/// 压缩规划输入。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompactInput {
    /// 当前轮数。
    pub turn_count: usize,
    /// 上下文占用率（0.0–1.0，来自 `ContextReadout::fraction`）。
    pub fraction: f64,
    /// 保留最近 N 轮。
    pub keep_recent: usize,
    /// 自动阈值（显式调用时传 `force: true` 绕过）。
    pub threshold: f64,
    /// 是否强制（显式 `/compact` 命令）。
    pub force: bool,
    /// 是否已到停止点（DS-Bot 吸收：steward 判定工作已收敛）。
    /// true ⇒ 另起 part 写 handoff note，不折叠（见 `plan_compact` 顺序）。
    pub at_stopping_point: bool,
}

impl Default for CompactInput {
    fn default() -> Self {
        Self {
            turn_count: 0,
            fraction: 0.0,
            keep_recent: DEFAULT_KEEP_RECENT,
            threshold: DEFAULT_AUTO_THRESHOLD,
            force: false,
            at_stopping_point: false,
        }
    }
}

/// 是否该压缩。**纯谓词**，供调用方在规划前快速判断。
///
/// 判据（按优先级）：
/// 1. `force` ⇒ 总是 true（显式命令）；
/// 2. `fraction < threshold` ⇒ false（还有空间）；
/// 3. 否则 true。
pub fn should_compact(input: CompactInput) -> bool {
    if input.force {
        return true;
    }
    input.fraction >= input.threshold
}

/// 规划一次压缩。**纯函数**。
///
/// 判据（按优先级）：
/// 1. 不该压（`!should_compact`）⇒ `NoOp { "below-threshold" }`；
/// 2. 已到停止点 ⇒ `NewPart`（写 handoff note，另起 part，**不折叠**；
///    DS-Bot 吸收：收敛处另起比原地 checkpoint 更干净）；
/// 3. `turn_count <= keep_recent` ⇒ `NoOp { "nothing-to-fold" }`（全保留，无可折叠）；
/// 4. 否则折叠最旧的 `turn_count - keep_recent` 轮，保留最新 `keep_recent` 轮，
///    检查点摘要如实记录折叠数（**不编造**被折叠的内容）。
pub fn plan_compact(input: CompactInput) -> CompactDecision {
    if !should_compact(input) {
        return CompactDecision::NoOp {
            reason: "below-threshold",
        };
    }
    if input.at_stopping_point {
        return CompactDecision::NewPart {
            handoff_note: format!(
                "stopping point reached at {} turns; continue in a new part",
                input.turn_count
            ),
        };
    }
    if input.turn_count <= input.keep_recent {
        return CompactDecision::NoOp {
            reason: "nothing-to-fold",
        };
    }
    let fold_count = input.turn_count - input.keep_recent;
    CompactDecision::Compact {
        fold_count,
        keep_count: input.keep_recent,
        checkpoint: Turn::Compaction(format!(
            "compacted {fold_count} turns, kept latest {}",
            input.keep_recent
        )),
    }
}

/// 预览（不执行）：返回人类可读的一行摘要。
///
/// 供 `--dry-run` / 确认提示使用，与 `migrate --dry-run` 同构。
pub fn preview(input: CompactInput) -> String {
    match plan_compact(input) {
        CompactDecision::NoOp { reason } => format!("no compaction ({reason})"),
        CompactDecision::NewPart { handoff_note } => format!("new part ({handoff_note})"),
        CompactDecision::Compact {
            fold_count,
            keep_count,
            ..
        } => format!("will fold {fold_count} turns, keep latest {keep_count}"),
    }
}

// ============================================================================
// 应用（executor 纯部）
// ============================================================================
//
// 契约与不变量见 `docs/architecture/design/DESIGN-NEOCODE-T3-COMPACT-2026-10-17.md`
// §T3-5：折叠对象＝会话轮记录（行格式 `[round{N}-…`）；checkpoint 行至多一条
// `[compacted] …`（替换式更新）；只折轮行、`[system]` 等非轮行不参与计数与折叠；
// 不编造被折内容（文本仍由规划层 `Turn::Compaction` 直出）；纯函数无 I/O。

/// 解析轮行前缀 `[round{N}-`，返回轮号。非轮行（`[compacted]`/`[system]`…）⇒ `None`。
fn round_of(line: &str) -> Option<u64> {
    let rest = line.strip_prefix("[round")?;
    let digits_len = rest.find('-')?;
    let (digits, _) = rest.split_at(digits_len);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// 实录中现存的轮组数（**连续同轮行**算一组；轮按序推进，故与「折到第几轮」同构）。
pub fn count_rounds(lines: &[String]) -> usize {
    let mut n = 0usize;
    let mut last: Option<u64> = None;
    for line in lines {
        if let Some(r) = round_of(line) {
            if last != Some(r) {
                n += 1;
                last = Some(r);
            }
        }
    }
    n
}

/// 折叠实录头部最旧的 `to_remove` 个轮组为 head 处一条 `[compacted]` 行。
///
/// - 头部既有 checkpoint 行（如有）随折叠一并被替换 ⇒ 结果**至多一条** `[compacted]`。
/// - 切点＝第 `to_remove + 1` 个轮组的起始行；非轮行（如 `[system]` 尾行）不折。
/// - 调用点保证 `to_remove < count_rounds(lines)`（`to_remove = present − keep`，
///   `keep ≥ 1`）；越界按「全折轮行、保留非轮行」处理，不 panic。
/// - `to_remove == 0` 或实录无轮行 ⇒ 原样返回（幂等）。
pub fn fold_transcript(lines: &[String], to_remove: usize, checkpoint_text: &str) -> Vec<String> {
    if to_remove == 0 {
        return lines.to_vec();
    }
    let groups = count_rounds(lines);
    if groups == 0 {
        return lines.to_vec();
    }
    let target = to_remove.min(groups);
    let mut seen = 0usize;
    let mut last: Option<u64> = None;
    let mut last_round_end = 0usize;
    let mut cut: Option<usize> = None;
    for (idx, line) in lines.iter().enumerate() {
        if let Some(r) = round_of(line) {
            last_round_end = idx + 1;
            if last != Some(r) {
                last = Some(r);
                seen += 1;
                if seen == target + 1 {
                    cut = Some(idx);
                    break;
                }
            }
        }
    }
    let cut = cut.unwrap_or(last_round_end);
    let mut out = Vec::with_capacity(lines.len().saturating_sub(cut) + 1);
    out.push(format!("[compacted] {checkpoint_text}"));
    out.extend(lines[cut..].iter().cloned());
    out
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn input(turns: usize, frac: f64) -> CompactInput {
        CompactInput {
            turn_count: turns,
            fraction: frac,
            ..Default::default()
        }
    }

    // ── 阈值 ───────────────────────────────────────────────────────────

    #[test]
    fn below_threshold_is_noop() {
        let d = plan_compact(input(50, 0.5));
        assert_eq!(d, CompactDecision::NoOp {
            reason: "below-threshold"
        });
        assert!(!d.will_compact());
    }

    #[test]
    fn at_threshold_compacts() {
        // 边界：fraction == threshold ⇒ 压（>= 语义）
        let d = plan_compact(input(50, DEFAULT_AUTO_THRESHOLD));
        assert!(d.will_compact());
    }

    #[test]
    fn force_bypasses_threshold() {
        // ★ 显式 /compact 不受自动阈值限制
        let mut i = input(50, 0.1);
        i.force = true;
        assert!(should_compact(i));
        assert!(plan_compact(i).will_compact());
    }

    #[test]
    fn default_threshold_matches_pipeline_semantics() {
        assert_eq!(DEFAULT_AUTO_THRESHOLD, 0.85);
        assert_eq!(DEFAULT_KEEP_RECENT, 10);
    }

    // ── 停止点（DS-Bot 吸收）─────────────────────────────────────────

    #[test]
    fn stopping_point_yields_new_part_without_folding() {
        let mut i = input(50, 0.9);
        i.at_stopping_point = true;
        match plan_compact(i) {
            CompactDecision::NewPart { handoff_note } => {
                assert!(handoff_note.contains("50"), "note 记录轮数: {handoff_note}");
                assert!(!handoff_note.contains("fold"), "不折叠，不提折叠: {handoff_note}");
            }
            other => panic!("停止点应另起 part，got {other:?}"),
        }
        assert!(plan_compact(i).will_compact());
    }

    #[test]
    fn stopping_point_beats_nothing_to_fold() {
        // 轮数不足折叠，但已收敛仍值得 handoff note（顺序 2 在 3 之前）。
        let mut i = input(3, 0.9);
        i.at_stopping_point = true;
        assert!(matches!(plan_compact(i), CompactDecision::NewPart { .. }));
    }

    #[test]
    fn below_threshold_stopping_point_stays_noop() {
        // 未过线时 steward 根本不会问：阈值优先（顺序 1 在 2 之前）。
        let mut i = input(50, 0.5);
        i.at_stopping_point = true;
        assert_eq!(plan_compact(i), CompactDecision::NoOp {
            reason: "below-threshold"
        });
    }

    #[test]
    fn preview_names_new_part() {
        let mut i = input(50, 0.9);
        i.at_stopping_point = true;
        assert!(preview(i).starts_with("new part"));
    }

    // ── 折叠 ───────────────────────────────────────────────────────────

    #[test]
    fn folds_oldest_keeps_newest() {
        match plan_compact(input(25, 0.9)) {
            CompactDecision::Compact {
                fold_count,
                keep_count,
                checkpoint,
            } => {
                assert_eq!(fold_count, 15, "25 - 10 keep = 15 folded");
                assert_eq!(keep_count, 10);
                match checkpoint {
                    Turn::Compaction(s) => {
                        assert!(s.contains("15"), "checkpoint must record fold count: {s}");
                        assert!(s.contains("10"), "checkpoint must record keep count: {s}");
                    }
                    other => panic!("expected Compaction checkpoint, got {other:?}"),
                }
            }
            other => panic!("expected Compact, got {other:?}"),
        }
    }

    #[test]
    fn nothing_to_fold_when_all_kept() {
        // turn 数 ≤ keep_recent ⇒ 全保留，无可折叠
        let d = plan_compact(input(8, 0.95));
        assert_eq!(d, CompactDecision::NoOp {
            reason: "nothing-to-fold"
        });
    }

    #[test]
    fn exact_boundary_keeps_everything() {
        let d = plan_compact(input(DEFAULT_KEEP_RECENT, 0.99));
        assert_eq!(d, CompactDecision::NoOp {
            reason: "nothing-to-fold"
        });
    }

    #[test]
    fn empty_session_is_noop() {
        let d = plan_compact(input(0, 0.0));
        assert!(!d.will_compact());
    }

    // ── 预览 ───────────────────────────────────────────────────────────

    #[test]
    fn preview_matches_decision() {
        assert_eq!(preview(input(50, 0.5)), "no compaction (below-threshold)");
        assert_eq!(preview(input(8, 0.95)), "no compaction (nothing-to-fold)");
        assert_eq!(preview(input(25, 0.9)), "will fold 15 turns, keep latest 10");
    }

    #[test]
    fn custom_keep_recent_is_respected() {
        let mut i = input(30, 0.9);
        i.keep_recent = 5;
        match plan_compact(i) {
            CompactDecision::Compact {
                fold_count,
                keep_count,
                ..
            } => {
                assert_eq!(fold_count, 25);
                assert_eq!(keep_count, 5);
            }
            other => panic!("expected Compact, got {other:?}"),
        }
    }

    // ── 应用（count_rounds / fold_transcript，T3 executor 纯部）─────────

    fn lines(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn count_rounds_counts_consecutive_groups() {
        let t = lines(&[
            "[round1-system] 内需1项已上窗。",
            "[round1-human] 总体：批准",
            "[round2-system] 人沉默，挂起。",
            "[system] 达到最大轮次3，仍有内需未清。",
        ]);
        assert_eq!(count_rounds(&t), 2, "连续同轮算一组；[system] 非轮行不计");
        assert_eq!(count_rounds(&[]), 0);
        assert_eq!(count_rounds(&lines(&["[compacted] x", "[system] y"])), 0);
    }

    #[test]
    fn fold_transcript_replaces_oldest_groups_with_checkpoint() {
        let t = lines(&[
            "[round1-system] a",
            "[round1-human] 总体：批准",
            "[round2-system] b",
            "[round3-system] c",
            "[round3-human] 总体：批准",
        ]);
        let out = fold_transcript(&t, 1, "compacted 1 turns, kept latest 2");
        assert_eq!(out[0], "[compacted] compacted 1 turns, kept latest 2");
        assert_eq!(
            &out[1..],
            &lines(&[
                "[round2-system] b",
                "[round3-system] c",
                "[round3-human] 总体：批准"
            ])[..],
            "round1 组（含人 reply 行）整体入折"
        );
    }

    #[test]
    fn fold_transcript_replaces_existing_checkpoint_to_single_line() {
        let t = lines(&[
            "[compacted] compacted 1 turns, kept latest 2",
            "[round2-system] b",
            "[round3-system] c",
        ]);
        let out = fold_transcript(&t, 1, "compacted 2 turns, kept latest 1");
        assert_eq!(
            out.iter().filter(|l| l.starts_with("[compacted]")).count(),
            1,
            "head 至多一条 checkpoint（替换式更新）"
        );
        assert_eq!(out[0], "[compacted] compacted 2 turns, kept latest 1");
        assert_eq!(&out[1..], &lines(&["[round3-system] c"])[..]);
    }

    #[test]
    fn fold_transcript_is_pure_and_zero_is_noop() {
        let t = lines(&["[round1-system] a", "[round2-system] b"]);
        assert_eq!(fold_transcript(&t, 0, "c"), t, "to_remove=0 ⇒ 原样");
        assert_eq!(
            fold_transcript(&t, 1, "c1"),
            fold_transcript(&t, 1, "c1"),
            "同输入同输出（幂等）"
        );
    }

    #[test]
    fn fold_transcript_overfold_keeps_system_lines() {
        let t = lines(&["[round1-system] a", "[system] 尾"]);
        let out = fold_transcript(&t, 9, "c");
        assert_eq!(out, lines(&["[compacted] c", "[system] 尾"]), "越界全折轮行，非轮行保留");
    }

    #[test]
    fn fold_transcript_without_rounds_is_noop() {
        let t = lines(&["[system] 尾"]);
        assert_eq!(fold_transcript(&t, 3, "c"), t, "无轮行不动（不注入假 checkpoint）");
    }
}
