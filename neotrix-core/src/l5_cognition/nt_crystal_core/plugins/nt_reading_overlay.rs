//! NT-READING-OVERLAY — 阅读进度与覆盖定时模型（readest 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯数据模型（EPUB3 Media-Overlays 的定时高亮语义 + 并行阅读切分），
//! 不含渲染/同步 I/O。无 unwrap / expect / panic。

/// 覆盖片段：`[start_ms, end_ms)` 高亮 `text`。
#[derive(Debug, Clone, PartialEq)]
pub struct NtOverlaySegment {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

/// 某时刻命中的首个片段下标；空表/越界 ⇒ `None`。
pub fn nt_overlay_at(segments: &[NtOverlaySegment], t_ms: u64) -> Option<usize> {
    segments
        .iter()
        .position(|s| s.start_ms <= t_ms && t_ms < s.end_ms)
}

/// 阅读进度 `[0,1]`；总数为 0 ⇒ 0.0（不断言，由调用方解释"无内容"）。
pub fn nt_progress(total_units: u64, done_units: u64) -> f64 {
    if total_units == 0 {
        return 0.0;
    }
    (done_units.min(total_units) as f64) / (total_units as f64)
}

/// 并行阅读切分：总量按份均分 `[start, end)` 半开区间；份数为 0 ⇒ 空。
pub fn nt_split_parallel(total: u64, parts: usize) -> Vec<(u64, u64)> {
    if parts == 0 || total == 0 {
        return Vec::new();
    }
    let base = total / parts as u64;
    let rem = (total % parts as u64) as usize;
    let mut out = Vec::with_capacity(parts);
    let mut cur = 0u64;
    for i in 0..parts {
        let len = base + if i < rem { 1 } else { 0 };
        out.push((cur, cur + len));
        cur += len;
    }
    out
}

/// 热插拔标记：阅读覆盖。
pub struct NtReadingOverlayPlugin;

impl super::nt_plugin::CrystalPlugin for NtReadingOverlayPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_reading_overlay"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "perception"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["overlay_timing", "reading_progress", "parallel_split"]
    }
    fn speculation_safe(&self) -> bool {
        true
    }
    fn fan_out_safe(&self) -> bool {
        true
    }
    fn tool_quota(&self) -> u32 {
        20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nt_seg(s: u64, e: u64) -> NtOverlaySegment {
        NtOverlaySegment {
            start_ms: s,
            end_ms: e,
            text: "t".into(),
        }
    }

    #[test]
    fn test_overlay_at_hits_first() {
        let segs = vec![nt_seg(0, 100), nt_seg(100, 200)];
        assert_eq!(nt_overlay_at(&segs, 50), Some(0));
        assert_eq!(nt_overlay_at(&segs, 100), Some(1), "半开区间右端归属下一段");
        assert_eq!(nt_overlay_at(&segs, 200), None);
        assert_eq!(nt_overlay_at(&[], 10), None);
    }

    #[test]
    fn test_progress_bounds() {
        assert!((nt_progress(10, 3) - 0.3).abs() < 1e-9);
        assert_eq!(nt_progress(0, 5), 0.0);
        assert_eq!(nt_progress(10, 99), 1.0, "超量钳制");
    }

    #[test]
    fn test_split_parallel_covers_all() {
        let parts = nt_split_parallel(10, 3);
        assert_eq!(parts, vec![(0, 4), (4, 7), (7, 10)]);
        assert!(nt_split_parallel(10, 0).is_empty());
        assert!(nt_split_parallel(0, 3).is_empty());
    }
}
