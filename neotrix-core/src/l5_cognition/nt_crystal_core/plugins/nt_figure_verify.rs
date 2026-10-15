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
        vec!["connector_check", "density_check"]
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
}
