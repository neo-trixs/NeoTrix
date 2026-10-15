//! NT-CAD-HANDOFF — CAD 导出交接校验（text-to-cad 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯交接检查（无几何内核）：导出目标矩阵 + 单位约定（mm XY / +Z）+
//! 快照证据记录（repair-loop "失败计算≠通过"：无快照的成功断言无效）。
//! 无 unwrap / expect / panic。

/// 支持的导出目标（`supported-exports.md` 对应面）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtCadExport {
    Step,
    Stl,
    Threemf,
    Glb,
}

impl NtCadExport {
    pub fn as_str(&self) -> &'static str {
        match self {
            NtCadExport::Step => "step",
            NtCadExport::Stl => "stl",
            NtCadExport::Threemf => "3mf",
            NtCadExport::Glb => "glb",
        }
    }
}

/// 导出目标是否受支持（未知字符串 ⇒ `None`，由调用方解释）。
pub fn nt_export_supported(target: &str) -> Option<NtCadExport> {
    match target.trim().to_ascii_lowercase().as_str() {
        "step" | ".step" => Some(NtCadExport::Step),
        "stl" | ".stl" => Some(NtCadExport::Stl),
        "3mf" | ".3mf" => Some(NtCadExport::Threemf),
        "glb" | ".glb" => Some(NtCadExport::Glb),
        _ => None,
    }
}

/// 单位约定检查：模型单位必须为 mm（XY 平面 / +Z 朝上由调用方保证，此处只验单位声明）。
pub fn nt_unit_is_mm(unit: &str) -> bool {
    unit.trim().to_ascii_lowercase() == "mm"
}

/// 交接有效性：目标受支持 + 单位 mm + 有快照证据。三者缺一 ⇒ `false`
///（无快照的"成功"按 repair-loop 哲学判无效）。
pub fn nt_handoff_valid(target: &str, unit: &str, has_snapshot: bool) -> bool {
    nt_export_supported(target).is_some() && nt_unit_is_mm(unit) && has_snapshot
}

/// 三维包围盒合法：每轴 min ≤ max（制造前置检查；逆序 ⇒ `false`）。
pub fn nt_bbox3_valid(min: (f64, f64, f64), max: (f64, f64, f64)) -> bool {
    min.0 <= max.0 && min.1 <= max.1 && min.2 <= max.2
        && min.0.is_finite()
        && max.0.is_finite()
        && min.1.is_finite()
        && max.1.is_finite()
        && min.2.is_finite()
        && max.2.is_finite()
}

/// 热插拔标记：CAD 交接。
pub struct NtCadHandoffPlugin;

impl super::nt_plugin::CrystalPlugin for NtCadHandoffPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_cad_handoff"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "integration"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["export_validate", "handoff_record", "bbox3_valid"]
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
    fn test_export_matrix() {
        assert_eq!(nt_export_supported("STEP"), Some(NtCadExport::Step));
        assert_eq!(nt_export_supported(".stl"), Some(NtCadExport::Stl));
        assert_eq!(nt_export_supported("obj"), None, "不支持的目标必须 None");
        assert_eq!(nt_export_supported(""), None);
    }

    #[test]
    fn test_handoff_requires_all_three() {
        assert!(nt_handoff_valid("step", "mm", true));
        assert!(!nt_handoff_valid("step", "mm", false), "无快照的成功无效");
        assert!(!nt_handoff_valid("step", "cm", true));
        assert!(!nt_handoff_valid("obj", "mm", true));
    }

    #[test]
    fn test_bbox3_valid() {
        assert!(nt_bbox3_valid((0.0, 0.0, 0.0), (10.0, 5.0, 2.0)));
        assert!(!nt_bbox3_valid((10.0, 0.0, 0.0), (1.0, 5.0, 2.0)), "逆序拒");
        assert!(!nt_bbox3_valid((0.0, 0.0, 0.0), (f64::INFINITY, 1.0, 1.0)));
        assert!(!nt_bbox3_valid((f64::NAN, 0.0, 0.0), (1.0, 1.0, 1.0)));
    }
}
