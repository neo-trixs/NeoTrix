//! NT-RADIAL-LAYOUT — 径向布局与时间分桶（radial-map + timeline 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯布局数学：节点均角分布（首节点朝上，顺时针）+ 事件按桶聚合计数。
//! 渲染是 TUI 层的事，不在本模块。无 unwrap / expect / panic.

/// 径向坐标（单位圆；角度弧度，0 = 正上方，顺时针为正）。
#[derive(Debug, Clone, PartialEq)]
pub struct NtRadialPoint {
    pub index: usize,
    pub angle_rad: f64,
    pub x: f64,
    pub y: f64,
}

/// 均角布局；空输入 ⇒ 空输出（不断言）。
pub fn nt_radial_layout(count: usize) -> Vec<NtRadialPoint> {
    if count == 0 {
        return Vec::new();
    }
    let n = count as f64;
    (0..count)
        .map(|i| {
            let a = i as f64 / n * std::f64::consts::TAU;
            NtRadialPoint {
                index: i,
                angle_rad: a,
                x: a.sin(),
                y: -a.cos(),
            }
        })
        .collect()
}

/// 时间分桶计数：`bucket_ms` 为 0 ⇒ 空（除零由类型拒绝，不 panic）。
pub fn nt_timeline_buckets(events_ms: &[u64], bucket_ms: u64) -> Vec<(u64, usize)> {
    if bucket_ms == 0 || events_ms.is_empty() {
        return Vec::new();
    }
    use std::collections::BTreeMap;
    let mut map: BTreeMap<u64, usize> = BTreeMap::new();
    for t in events_ms {
        *map.entry(t / bucket_ms).or_insert(0) += 1;
    }
    map.into_iter().collect()
}

/// 热插拔标记：径向布局。
pub struct NtRadialLayoutPlugin;

impl super::nt_plugin::CrystalPlugin for NtRadialLayoutPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_radial_layout"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "perception"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["radial_layout", "timeline_buckets"]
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
    fn test_radial_even_and_up_first() {
        let pts = nt_radial_layout(4);
        assert_eq!(pts.len(), 4);
        assert!((pts[0].x - 0.0).abs() < 1e-9 && (pts[0].y + 1.0).abs() < 1e-9);
        assert!((pts[1].angle_rad - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        assert!(nt_radial_layout(0).is_empty());
        assert_eq!(nt_radial_layout(1).len(), 1);
    }

    #[test]
    fn test_buckets_count_per_window() {
        let b = nt_timeline_buckets(&[0, 50, 100, 150, 1000], 100);
        assert_eq!(b, vec![(0, 2), (1, 2), (10, 1)]);
        assert!(nt_timeline_buckets(&[1, 2], 0).is_empty());
        assert!(nt_timeline_buckets(&[], 100).is_empty());
    }
}
