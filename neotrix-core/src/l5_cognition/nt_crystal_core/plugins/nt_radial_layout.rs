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

/// ASCII 画布：径向点光栅化为字符网格（TUI/日志渲染宿主，纯函数）。
/// `w`/`h` 为 0 ⇒ 空；点按 x/y∈[-1,1] 映射到格，越界钳制；重叠格标 `*` 计数封顶显示 `#`。
pub fn nt_ascii_canvas(points: &[NtRadialPoint], w: usize, h: usize) -> Vec<String> {
    if w == 0 || h == 0 || points.is_empty() {
        return Vec::new();
    }
    let mut grid = vec![vec![' '; w]; h];
    for p in points {
        let gx = ((p.x + 1.0) / 2.0 * (w as f64 - 1.0)).round() as i64;
        let gy = ((p.y + 1.0) / 2.0 * (h as f64 - 1.0)).round() as i64;
        let gx = gx.clamp(0, w as i64 - 1) as usize;
        let gy = gy.clamp(0, h as i64 - 1) as usize;
        grid[gy][gx] = if grid[gy][gx] == ' ' { '*' } else { '#' };
    }
    grid.into_iter()
        .map(|row| row.into_iter().collect())
        .collect()
}

/// TUI 径向视图（ratatui 宿主）：ASCII 画布行 → `Paragraph` 渲染到指定区域。
/// 纯组合（布局数学 + 画布均已单测），本函数只做 ratatui 接线。
pub fn nt_draw_radial(
    frame: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    points: &[NtRadialPoint],
) {
    use ratatui::text::Text;
    use ratatui::widgets::Paragraph;
    let w = area.width.max(1) as usize;
    let h = area.height.max(1) as usize;
    let lines = nt_ascii_canvas(points, w, h);
    frame.render_widget(Paragraph::new(Text::from(lines.join("\n"))), area);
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
        vec![
            "radial_layout",
            "timeline_buckets",
            "parallel_split",
            "ascii_canvas",
            "tui_view",
        ]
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

    #[test]
    fn test_split_parallel_covers_all() {
        let parts = nt_split_parallel(10, 3);
        assert_eq!(parts, vec![(0, 4), (4, 7), (7, 10)]);
        assert!(nt_split_parallel(10, 0).is_empty());
        assert!(nt_split_parallel(0, 3).is_empty());
    }

    #[test]
    fn test_ascii_canvas_plots_and_clamps() {
        let pts = nt_radial_layout(4);
        let canvas = nt_ascii_canvas(&pts, 9, 5);
        assert_eq!(canvas.len(), 5);
        assert!(canvas.iter().all(|r| r.chars().count() == 9));
        let stars: usize = canvas
            .iter()
            .map(|r| r.chars().filter(|c| *c == '*' || *c == '#').count())
            .sum();
        assert_eq!(stars, 4, "4 点各落一格");
        assert!(nt_ascii_canvas(&pts, 0, 5).is_empty());
        assert!(nt_ascii_canvas(&[], 9, 5).is_empty());
    }

    #[test]
    fn test_tui_view_renders_stars() {
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;
        let pts = nt_radial_layout(4);
        let mut term = Terminal::new(TestBackend::new(9, 5)).expect("test backend");
        term.draw(|f| nt_draw_radial(f, f.area(), &pts))
            .expect("draw");
        let buf = term.backend().buffer().clone();
        let hits = buf
            .content()
            .iter()
            .filter(|c| c.symbol() == "*" || c.symbol() == "#")
            .count();
        assert_eq!(hits, 4, "缓冲区的星数必须等于点数");
    }
}
