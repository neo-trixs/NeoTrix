//! NT-COVERAGE-MATRIX — 覆盖缺口表（BOF 检测对账熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯集合运算：面 × 已有检测器 ⇒ 缺口面列表。检测器内容是 shield 的事。
//! 无 unwrap / expect / panic.

/// 缺口面：areas 中无任一 detector 覆盖者（保输入序）。
pub fn nt_coverage_gaps(areas: &[String], covered: &[String]) -> Vec<String> {
    let have: std::collections::HashSet<&str> = covered.iter().map(|s| s.as_str()).collect();
    areas
        .iter()
        .filter(|a| !have.contains(a.as_str()))
        .cloned()
        .collect()
}

/// 覆盖率 `[0,1]`；空面 ⇒ 1.0（无面可缺即全覆盖，调用方解释）。
pub fn nt_coverage_ratio(areas: &[String], covered: &[String]) -> f64 {
    if areas.is_empty() {
        return 1.0;
    }
    let gaps = nt_coverage_gaps(areas, covered);
    (areas.len() - gaps.len()) as f64 / areas.len() as f64
}

/// 热插拔标记：覆盖矩阵。
pub struct NtCoverageMatrixPlugin;

impl super::nt_plugin::CrystalPlugin for NtCoverageMatrixPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_coverage_matrix"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "observability"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["coverage_gaps", "coverage_ratio"]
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
    fn test_gaps_and_ratio() {
        let areas = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let covered = vec!["a".to_string(), "c".to_string()];
        assert_eq!(nt_coverage_gaps(&areas, &covered), vec!["b".to_string()]);
        assert!((nt_coverage_ratio(&areas, &covered) - 2.0 / 3.0).abs() < 1e-9);
        assert!(nt_coverage_gaps(&areas, &areas).is_empty());
        assert_eq!(nt_coverage_ratio(&[], &[]), 1.0);
    }
}
