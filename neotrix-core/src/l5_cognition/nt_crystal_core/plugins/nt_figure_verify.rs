//! NT-FIGURE-VERIFY — 图形成品几何门（diagram-design `verify-geometry.py` 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯几何判定（输入是线段表与节点表，非 SVG 解析）：
//! 正交连线（每段水平或垂直）+ 密度上限（节点数阈值）。
//! PROSE-ONLY 量化声明（"至多共享一项"类）永不编码为判定。无 unwrap / expect / panic。

/// 折线（点列）；空/单点 ⇒ 视为正交（无段可违）。
pub fn nt_is_orthogonal(points: &[(i32, i32)]) -> bool {
    points.windows(2).all(|w| {
        let dx = w[1].0 - w[0].0;
        let dy = w[1].1 - w[0].1;
        dx == 0 || dy == 0
    })
}

/// 连线检查：返回违规线段下标（空 = 全正交）。
pub fn nt_connector_check(polylines: &[Vec<(i32, i32)>]) -> Vec<usize> {
    polylines
        .iter()
        .enumerate()
        .filter(|(_, p)| !nt_is_orthogonal(p))
        .map(|(i, _)| i)
        .collect()
}

/// 密度检查：节点数 ≤ 上限 ⇒ `true`；上限为 0 ⇒ `false`（零上限即不允许任何节点）。
pub fn nt_density_ok(node_count: usize, max_nodes: usize) -> bool {
    max_nodes > 0 && node_count <= max_nodes
}

/// 包围盒重叠：两矩形 `(x0, y0, x1, y1)` 相交（边接触不算重叠）⇒ `true`。
/// 逆序坐标（x0 > x1）⇒ `false`（非法输入不猜）。
pub fn nt_bbox_overlap(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    if a.0 > a.2 || a.1 > a.3 || b.0 > b.2 || b.1 > b.3 {
        return false;
    }
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

/// 网格吸附值：网格向下取整（diagram-design 4px 网格口径；floor 语义，负数亦然）。
pub fn nt_snap_to_grid(v: i32, grid: i32) -> i32 {
    if grid <= 0 {
        return v;
    }
    v.div_euclid(grid) * grid
}

/// 热插拔标记：图形校验。
pub struct NtFigureVerifyPlugin;

impl super::nt_plugin::CrystalPlugin for NtFigureVerifyPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_figure_verify"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "observability"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["connector_check", "density_check", "bbox_overlap", "grid_snap"]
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
    fn test_orthogonal_pass_and_fail() {
        assert!(nt_is_orthogonal(&[(0, 0), (0, 5), (3, 5)]));
        assert!(!nt_is_orthogonal(&[(0, 0), (2, 3)]), "斜线必须判红");
        assert!(nt_is_orthogonal(&[]));
        assert!(nt_is_orthogonal(&[(1, 1)]));
    }

    #[test]
    fn test_connector_check_reports_indices() {
        let lines = vec![
            vec![(0, 0), (0, 4)],
            vec![(0, 0), (1, 1)],
            vec![(2, 2), (5, 2)],
        ];
        assert_eq!(nt_connector_check(&lines), vec![1]);
        assert!(nt_connector_check(&[]).is_empty());
    }

    #[test]
    fn test_density_bounds() {
        assert!(nt_density_ok(8, 10));
        assert!(!nt_density_ok(11, 10));
        assert!(!nt_density_ok(0, 0));
    }

    #[test]
    fn test_bbox_overlap_and_snap() {
        assert!(nt_bbox_overlap((0, 0, 4, 4), (2, 2, 6, 6)));
        assert!(!nt_bbox_overlap((0, 0, 4, 4), (4, 0, 8, 4)), "边接触不算重叠");
        assert!(!nt_bbox_overlap((5, 5, 1, 1), (0, 0, 9, 9)), "逆序非法");
        assert_eq!(nt_snap_to_grid(7, 4), 4);
        assert_eq!(nt_snap_to_grid(8, 4), 8);
        assert_eq!(nt_snap_to_grid(-3, 4), -4);
        assert_eq!(nt_snap_to_grid(5, 0), 5);
    }
}
