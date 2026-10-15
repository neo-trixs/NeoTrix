//! NT-THRESHOLD-CALIBRATE — 阈值校准（健康门校准熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯分位统计：实测值序列 → p50/p75/p90 + 候选阈值建议。
//! "先出直方图再定阈值"（6.5.1 教训）：本模块出数，定阈值的是调用方的人。
//! 无 unwrap / expect / panic.

/// 分位点（0-100）；空输入 ⇒ `None`。
pub fn nt_percentile(sorted: &[f64], pct: u8) -> Option<f64> {
    if sorted.is_empty() || pct > 100 {
        return None;
    }
    let idx = (pct as f64 / 100.0 * (sorted.len() - 1) as f64).round() as usize;
    sorted.get(idx).copied()
}

/// 校准建议：输入**必须已排序**（未排序 ⇒ `None`，垃圾进垃圾出，不断言排序）。
/// 返回 (p50, p75, p90)。
pub fn nt_calibrate(sorted: &[f64]) -> Option<(f64, f64, f64)> {
    if sorted.is_empty() {
        return None;
    }
    let mut prev = f64::NEG_INFINITY;
    for v in sorted {
        if *v < prev || !v.is_finite() {
            return None;
        }
        prev = *v;
    }
    Some((
        nt_percentile(sorted, 50)?,
        nt_percentile(sorted, 75)?,
        nt_percentile(sorted, 90)?,
    ))
}

/// 热插拔标记：阈值校准。
pub struct NtThresholdCalibratePlugin;

impl super::nt_plugin::CrystalPlugin for NtThresholdCalibratePlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_threshold_calibrate"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "observability"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["percentile", "calibrate"]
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

    #[test]
    fn test_percentile_bounds() {
        let v = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
        assert_eq!(nt_percentile(&v, 50), Some(5.0));
        assert_eq!(nt_percentile(&v, 0), Some(1.0));
        assert_eq!(nt_percentile(&v, 100), Some(9.0));
        assert!(nt_percentile(&[], 50).is_none());
        assert!(nt_percentile(&v, 101).is_none());
    }

    #[test]
    fn test_calibrate_rejects_unsorted() {
        assert!(nt_calibrate(&[3.0, 1.0, 2.0]).is_none(), "未排序拒算");
        assert!(nt_calibrate(&[]).is_none());
        let (p50, p75, p90) = nt_calibrate(&[1.0, 2.0, 3.0, 4.0]).expect("有序必出数");
        assert!(p50 <= p75 && p75 <= p90);
    }
}
