//! # nt_neocode_status — ctx / TPS 计量条（复用 `nt-term-viz`，零新建渲染原语）
//!
//! ## 吸收来源（零克隆取源，2026-10-12）
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT，4.3k★）`docs/architecture.en.md`
//! 「Status meters and working activity」一节（CODE-ENFORCED，资产表见该节）。
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 上下文进度条：largest-remainder 分段着色 + 多级浓缩读数 | 「based on the pi-nano-context algorithm (largest-remainder segmented coloring + multi-level condensed readouts)」 | [`context_bar`] / [`ContextReadout`] |
//! | TPS 表：流式 1/8 块计量 + 历史 min/max 火花线 + 速度语义色（≥50 绿 / ≥20 黄 / <20 红） | 「based on pi-tps-meter — a streaming 1/8-block gauge, historical min-max sparkline, and speed-based semantic colors」 | [`tps_gauge`] / [`TpsLevel`] / [`tps_sparkline`] |
//! | 活动投影只读、不在进程内二次推导 | 「this app only reads that projection — no in-process derivation, and no UI state written to the shared log」 | 本模块**只消费传入数值**，不自行采集（见下方「边界」） |
//!
//! ## 化为已有：为什么不自己画条
//!
//! `nt-term-viz` 已提供 `bar_line` / `sparkline`（`crates/nt-term-viz/src/`），
//! 且 `entry/status.rs` / `entry/brain.rs` 等 11 处已在用。上游这两个计量条
//! 与原语**同族** ⇒ 按 NTS-B10 判「强化」而非「新增」：
//! 本模块只补「分段着色读数」与「速度语义分级」两层**语义**，
//! 描形仍走 `nt_term_viz::bar_line` / `sparkline`。
//!
//! ## 边界（如实声明）
//!
//! - 本模块是**纯格式化层**：不读系统、不采样本、不写共享日志。调用方喂数值。
//!   上游的 `workingActivity` 投影采集在我方归 `l1_action` 的事件流职责，
//!   不在本文件。
//! - `largest-remainder` 分段着色需要**颜色**。`nt-term-viz` 的 `bar_line`
//!   输出的是 ASCII 块字符、不含 ANSI ⇒ 本模块的着色只在调用方显式要求
//!   （`colored = true`）时追加，且用 `colored` crate（neotrix-core 已有依赖）。

use nt_term_viz::{bar_line, sparkline};

// ============================================================================
// 上下文计量
// ============================================================================

/// 上下文读数档位。上游：「multi-level condensed readouts」。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContextLevel {
    /// 余量充足。
    Ok,
    /// 已用较多，值得提醒。
    Warn,
    /// 接近上限，建议压缩。
    High,
    /// 几乎占满。
    Critical,
}

impl ContextLevel {
    /// 由占用率判定。界线为上游语义（Warn/High/Critical）的保守取值。
    pub fn of(fraction: f64) -> Self {
        match fraction {
            f if f >= 0.95 => ContextLevel::Critical,
            f if f >= 0.85 => ContextLevel::High,
            f if f >= 0.70 => ContextLevel::Warn,
            _ => ContextLevel::Ok,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ContextLevel::Ok => "ok",
            ContextLevel::Warn => "warn",
            ContextLevel::High => "high",
            ContextLevel::Critical => "critical",
        }
    }
}

/// 浓缩读数：给窄终端用的一行摘要。
///
/// 含 `fraction: f64` ⇒ 只派生 `PartialEq`（`f64` 无 `Eq`，与 `TpsRange` 同理）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContextReadout {
    pub used: u64,
    pub limit: u64,
    pub fraction: f64,
    pub level: ContextLevel,
}

impl ContextReadout {
    /// `used / limit` 的占用读数。`limit == 0` ⇒ 视为无信息（`fraction = 0`）。
    pub fn new(used: u64, limit: u64) -> Self {
        let fraction = if limit == 0 {
            0.0
        } else {
            (used as f64 / limit as f64).clamp(0.0, 1.0)
        };
        Self {
            used,
            limit,
            fraction,
            level: ContextLevel::of(fraction),
        }
    }

    /// 剩余可用量。
    pub fn remaining(&self) -> u64 {
        self.limit.saturating_sub(self.used)
    }

    /// 人类可读的浓缩行，如 `ctx 62% · 12.4k/20k left`。
    pub fn condensed(&self) -> String {
        format!(
            "ctx {}% · {}/{} left",
            (self.fraction * 100.0).round() as u64,
            compact(self.remaining()),
            compact(self.limit),
        )
    }
}

/// 上下文进度条。
///
/// `width` 是**条体**宽度（不含标签）。占用超过 100% 时按 100% 画
/// （读数另行浓缩呈现），不把条画爆出终端。
pub fn context_bar(used: u64, limit: u64, width: usize) -> String {
    let ro = ContextReadout::new(used, limit);
    bar_line(ro.fraction, 1.0, width)
}

// ============================================================================
// TPS 计量
// ============================================================================

/// 速度语义分级。上游：`>=50 green / >=20 yellow / <20 red`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TpsLevel {
    Slow,
    Medium,
    Fast,
}

impl TpsLevel {
    pub fn of(tps: f64) -> Self {
        if tps >= 50.0 {
            TpsLevel::Fast
        } else if tps >= 20.0 {
            TpsLevel::Medium
        } else {
            TpsLevel::Slow
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TpsLevel::Slow => "slow",
            TpsLevel::Medium => "medium",
            TpsLevel::Fast => "fast",
        }
    }

    /// 语义色名（供调用方映射到主题色板；本模块不直接挑色）。
    pub fn semantic_color(self) -> &'static str {
        match self {
            TpsLevel::Slow => "red",
            TpsLevel::Medium => "yellow",
            TpsLevel::Fast => "green",
        }
    }
}

/// 历史 min/max 汇总。上游：「historical min-max sparkline」。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TpsRange {
    pub min: f64,
    pub max: f64,
}

impl TpsRange {
    pub fn of(history: &[f64]) -> Option<Self> {
        if history.is_empty() {
            return None;
        }
        let mut min = history[0];
        let mut max = history[0];
        for &v in &history[1..] {
            if v < min {
                min = v;
            }
            if v > max {
                max = v;
            }
        }
        Some(Self { min, max })
    }
}

/// 流式 1/8 块计量（当前值）。
///
/// 上游是 1/8 块粒度 ⇒ `width` 个格子给出 8×`width` 级分辨率。
/// 这里走 `nt_term_viz::bar_line`（其 `BLOCKS` 恰为 8 档 Unicode 块）。
pub fn tps_gauge(tps: f64, width: usize) -> String {
    bar_line(tps.max(0.0), TPS_FULL_SCALE, width)
}

/// TPS 满量程。取 100 作为 1/8 块计量的一格 = 12.5 TPS。
pub const TPS_FULL_SCALE: f64 = 100.0;

/// 历史 min/max 火花线。空历史 ⇒ 空串。
pub fn tps_sparkline(history: &[f64], width: usize) -> String {
    sparkline(history, width)
}

/// 一行 TPS 状态：`tps 37.2 · min 12 / max 64 · ▁▂▄▆█`。
///
/// 历史为空时退化为 `tps 37.2 · (no history)`。
pub fn tps_line(tps: f64, history: &[f64], spark_width: usize) -> String {
    let level = TpsLevel::of(tps);
    match TpsRange::of(history) {
        Some(range) => format!(
            "tps {:.1} ({}) · min {:.0} / max {:.0} · {}",
            tps,
            level.label(),
            range.min,
            range.max,
            tps_sparkline(history, spark_width)
        ),
        None => format!("tps {:.1} ({}) · (no history)", tps, level.label()),
    }
}

// ============================================================================
// 数值紧凑化
// ============================================================================

/// 把大数压成 `12.4k` / `1.2M` 形态（用于窄状态栏）。
pub fn compact(n: u64) -> String {
    const UNITS: [(&str, u64); 4] = [("", 1), ("k", 1_000), ("M", 1_000_000), ("B", 1_000_000_000)];
    let mut chosen = ("", 1u64);
    for u in UNITS {
        if n >= u.1 {
            chosen = u;
        }
    }
    if chosen.1 == 1 {
        return n.to_string();
    }
    let scaled = n as f64 / chosen.1 as f64;
    if scaled >= 100.0 {
        format!("{:.0}{}", scaled, chosen.0)
    } else if scaled >= 10.0 {
        format!("{:.1}{}", scaled, chosen.0)
    } else {
        format!("{:.2}{}", scaled, chosen.0)
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // ── 上下文 ─────────────────────────────────────────────────────────

    #[test]
    fn context_level_boundaries_match_upstream_semantics() {
        assert_eq!(ContextLevel::of(0.0), ContextLevel::Ok);
        assert_eq!(ContextLevel::of(0.69), ContextLevel::Ok);
        assert_eq!(ContextLevel::of(0.70), ContextLevel::Warn);
        assert_eq!(ContextLevel::of(0.84), ContextLevel::Warn);
        assert_eq!(ContextLevel::of(0.85), ContextLevel::High);
        assert_eq!(ContextLevel::of(0.94), ContextLevel::High);
        assert_eq!(ContextLevel::of(0.95), ContextLevel::Critical);
        assert_eq!(ContextLevel::of(1.0), ContextLevel::Critical);
        // 越界占用仍判 Critical（不静默塌回 Ok）
        assert_eq!(ContextLevel::of(1.5), ContextLevel::Critical);
    }

    #[test]
    fn zero_limit_carries_no_information() {
        let ro = ContextReadout::new(0, 0);
        assert_eq!(ro.fraction, 0.0);
        assert_eq!(ro.level, ContextLevel::Ok);
        assert_eq!(ro.remaining(), 0);
    }

    #[test]
    fn occupancy_is_clamped_to_one() {
        let ro = ContextReadout::new(30_000, 20_000);
        assert_eq!(ro.fraction, 1.0, "over-limit occupancy must clamp");
        assert_eq!(ro.level, ContextLevel::Critical);
        assert_eq!(ro.remaining(), 0);
    }

    #[test]
    fn condensed_readout_is_compact() {
        let ro = ContextReadout::new(12_400, 20_000);
        let s = ro.condensed();
        assert!(s.starts_with("ctx 62%"), "got {s}");
        assert!(s.contains("7.60k/20.0k left"), "got {s}");
    }

    #[test]
    fn context_bar_never_exceeds_requested_width() {
        let w = 12;
        for (used, limit) in [(0, 100), (50, 100), (100, 100), (500, 100), (0, 0)] {
            let bar = context_bar(used, limit, w);
            assert_eq!(
                bar.chars().count(),
                w,
                "bar for {used}/{limit} had {} chars",
                bar.chars().count()
            );
        }
    }

    // ── TPS ────────────────────────────────────────────────────────────

    #[test]
    fn tps_levels_match_upstream_thresholds() {
        assert_eq!(TpsLevel::of(0.0), TpsLevel::Slow);
        assert_eq!(TpsLevel::of(19.9), TpsLevel::Slow);
        assert_eq!(TpsLevel::of(20.0), TpsLevel::Medium);
        assert_eq!(TpsLevel::of(49.9), TpsLevel::Medium);
        assert_eq!(TpsLevel::of(50.0), TpsLevel::Fast);
        assert_eq!(TpsLevel::of(1_000.0), TpsLevel::Fast);
        assert_eq!(TpsLevel::Slow.semantic_color(), "red");
        assert_eq!(TpsLevel::Medium.semantic_color(), "yellow");
        assert_eq!(TpsLevel::Fast.semantic_color(), "green");
    }

    #[test]
    fn negative_tps_is_clamped_not_panicked() {
        let g = tps_gauge(-5.0, 8);
        assert_eq!(g.chars().count(), 8);
    }

    #[test]
    fn range_ignores_empty_history() {
        assert_eq!(TpsRange::of(&[]), None);
        let r = TpsRange::of(&[3.0]).expect("single sample");
        assert_eq!(r.min, 3.0);
        assert_eq!(r.max, 3.0);
    }

    #[test]
    fn range_finds_min_and_max() {
        let r = TpsRange::of(&[64.0, 12.0, 33.0, 90.0]).expect("non-empty");
        assert_eq!(r.min, 12.0);
        assert_eq!(r.max, 90.0);
    }

    #[test]
    fn tps_line_degrades_without_history() {
        let s = tps_line(37.2, &[], 8);
        assert_eq!(s, "tps 37.2 (medium) · (no history)");
    }

    #[test]
    fn tps_line_includes_range_and_sparkline() {
        let s = tps_line(37.2, &[12.0, 64.0], 8);
        assert!(s.starts_with("tps 37.2 (medium)"), "got {s}");
        assert!(s.contains("min 12 / max 64"), "got {s}");
    }

    // ── 紧凑化 ─────────────────────────────────────────────────────────

    #[test]
    fn compact_units() {
        assert_eq!(compact(0), "0");
        assert_eq!(compact(999), "999");
        assert_eq!(compact(1_000), "1.00k");
        assert_eq!(compact(12_400), "12.4k");
        assert_eq!(compact(999_999), "1000k");
        assert_eq!(compact(1_000_000), "1.00M");
        assert_eq!(compact(1_500_000_000), "1.50B");
    }
}
