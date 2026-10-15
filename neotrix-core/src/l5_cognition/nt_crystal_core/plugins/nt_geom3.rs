//! NT-GEOM3 — 三维几何基础（text-to-cad 内核熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯变换数学（B-rep 内核是完整 CAD 程序的事，不在本模块）：
//! 平移/缩放/Z 旋转矩阵 + 点应用 + 包围盒变换。无 unwrap / expect / panic.

/// 4x4 行主矩阵。
pub type NtMat4 = [[f64; 4]; 4];

/// 单位阵。
pub fn nt_mat_identity() -> NtMat4 {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// 平移。
pub fn nt_mat_translate(dx: f64, dy: f64, dz: f64) -> NtMat4 {
    [
        [1.0, 0.0, 0.0, dx],
        [0.0, 1.0, 0.0, dy],
        [0.0, 0.0, 1.0, dz],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// 缩放（0/负/非有限 ⇒ 单位阵，不猜意图）。
pub fn nt_mat_scale(sx: f64, sy: f64, sz: f64) -> NtMat4 {
    if !(sx > 0.0 && sy > 0.0 && sz > 0.0) {
        return nt_mat_identity();
    }
    [
        [sx, 0.0, 0.0, 0.0],
        [0.0, sy, 0.0, 0.0],
        [0.0, 0.0, sz, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// 绕 Z 旋转（弧度）。
pub fn nt_mat_rot_z(rad: f64) -> NtMat4 {
    let (s, c) = rad.sin_cos();
    [
        [c, -s, 0.0, 0.0],
        [s, c, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// 矩阵乘（a 先作用则 `nt_mat_mul(b, a)`；顺序由调用方负责，文档化）。
pub fn nt_mat_mul(a: &NtMat4, b: &NtMat4) -> NtMat4 {
    let mut out = [[0.0; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            out[r][c] = (0..4).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    out
}

/// 点应用（含齐次除法；w≈0 ⇒ 原点返回，不 panic）。
pub fn nt_apply(m: &NtMat4, p: (f64, f64, f64)) -> (f64, f64, f64) {
    let w = m[3][0] * p.0 + m[3][1] * p.1 + m[3][2] * p.2 + m[3][3];
    if w.abs() < 1e-12 {
        return (0.0, 0.0, 0.0);
    }
    (
        (m[0][0] * p.0 + m[0][1] * p.1 + m[0][2] * p.2 + m[0][3]) / w,
        (m[1][0] * p.0 + m[1][1] * p.1 + m[1][2] * p.2 + m[1][3]) / w,
        (m[2][0] * p.0 + m[2][1] * p.1 + m[2][2] * p.2 + m[2][3]) / w,
    )
}

/// 包围盒变换（8 角点全变换取极值；空角点不可能，8 点恒定）。
pub fn nt_bbox_transform(
    min: (f64, f64, f64),
    max: (f64, f64, f64),
    m: &NtMat4,
) -> ((f64, f64, f64), (f64, f64, f64)) {
    let corners = [
        (min.0, min.1, min.2),
        (min.0, min.1, max.2),
        (min.0, max.1, min.2),
        (min.0, max.1, max.2),
        (max.0, min.1, min.2),
        (max.0, min.1, max.2),
        (max.0, max.1, min.2),
        (max.0, max.1, max.2),
    ];
    let mut lo = (f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut hi = (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for c in corners {
        let p = nt_apply(m, c);
        lo = (lo.0.min(p.0), lo.1.min(p.1), lo.2.min(p.2));
        hi = (hi.0.max(p.0), hi.1.max(p.1), hi.2.max(p.2));
    }
    (lo, hi)
}

/// 热插拔标记：三维几何。
pub struct NtGeom3Plugin;

impl super::nt_plugin::CrystalPlugin for NtGeom3Plugin {
    fn plugin_id(&self) -> &'static str {
        "nt_geom3"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "perception"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["mat_build", "point_apply", "bbox_transform"]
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
    fn test_translate_and_identity() {
        let p = nt_apply(&nt_mat_translate(1.0, 2.0, 3.0), (0.0, 0.0, 0.0));
        assert_eq!(p, (1.0, 2.0, 3.0));
        assert_eq!(
            nt_apply(&nt_mat_identity(), (4.0, 5.0, 6.0)),
            (4.0, 5.0, 6.0)
        );
    }

    #[test]
    fn test_rot_z_90_and_scale_guard() {
        let p = nt_apply(&nt_mat_rot_z(std::f64::consts::FRAC_PI_2), (1.0, 0.0, 0.0));
        assert!(p.0.abs() < 1e-9 && (p.1 - 1.0).abs() < 1e-9);
        assert_eq!(
            nt_mat_scale(0.0, 1.0, 1.0),
            nt_mat_identity(),
            "非法缩放回单位阵"
        );
    }

    #[test]
    fn test_bbox_translate() {
        let m = nt_mat_translate(10.0, 0.0, 0.0);
        let (lo, hi) = nt_bbox_transform((0.0, 0.0, 0.0), (2.0, 2.0, 2.0), &m);
        assert_eq!(lo, (10.0, 0.0, 0.0));
        assert_eq!(hi, (12.0, 2.0, 2.0));
    }
}
