//! # nt_neocode_launchpad —— 落地页纯状态机（F9，输入簇）
//!
//! ## 吸收来源
//!
//! dsh-TUI `docs/interaction.en.md`「Launchpad and first-run guide」
//! （MIT，零逐字复制）：真输入框＋param 行（model·effort·mode·permission）＋
//! entry 行＋tips 轮转（~10s，手动转重置计时）＋corner plates；
//! param 段超长尾部截断（permission 永不截断）；整行超预算尾部整段丢弃
//! （permission→mode→effort→model）；覆盖层干净切口。
//!
//! ## 熔炼判断
//!
//! 本模块只算**行布局**（哪段留、哪段截、哪段丢）：列宽用
//! `nt_term_viz::display_width`（CJK 安全）；渲染（ratatui 切口、hover 卡、
//! tips 计时器）归 W3。丢弃序与截断律见 [`layout_row`]，判据逐条可测。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// param 行四段（顺序即行序：model·effort·mode·permission）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParamRow {
    pub model: String,
    pub effort: String,
    pub mode: String,
    pub permission: String,
}

/// 段输出：留（`kept` 文本）或整段丢弃。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SegOut {
    Kept(String),
    Dropped,
}

/// 布局行输出（与输入同序）。
pub type RowOut = [SegOut; 4];

/// 尾部截断（`…` 占 1 列；预算不足 1 列 ⇒ 空串）。
fn truncate_tail_ellipsis(s: &str, budget_cols: usize) -> String {
    use nt_term_viz::{display_width, truncate_to};
    if display_width(s) <= budget_cols {
        return s.to_string();
    }
    if budget_cols == 0 {
        return String::new();
    }
    truncate_to(s, budget_cols)
}

/// param 行布局（`budget_cols`＝行可用列）。
///
/// 上游律（interaction.en.md launchpad param row）：
///
/// 1. 全行 fits ⇒ 原样四段；
/// 2. 超预算 ⇒ **先截断**超长段（尾部 `…`；**permission 永不截断**）；
/// 3. 仍超 ⇒ 尾部**整段丢弃**（permission→mode→effort→model），回到 2；
/// 4. 分隔符（`·`＋两侧空格＝3 列/间隔）计入预算；预算＜2 列 ⇒ 整行丢弃。
///
/// 最小占位：非 permission 段 2 列（1 内容＋`…`），permission 按原宽。
pub fn layout_row(row: &ParamRow, budget_cols: usize) -> RowOut {
    use nt_term_viz::display_width;
    let segs = [&row.model, &row.effort, &row.mode, &row.permission];
    let width: usize = segs.iter().map(|s| display_width(s)).sum::<usize>() + 3 * 3;
    if width <= budget_cols {
        return [
            SegOut::Kept(row.model.clone()),
            SegOut::Kept(row.effort.clone()),
            SegOut::Kept(row.mode.clone()),
            SegOut::Kept(row.permission.clone()),
        ];
    }
    // 尾部整段丢弃（permission→mode→effort→model），每轮试"截断后能否 fits"
    for drop in 0..4 {
        let n: usize = 4 - drop; // 幸存数（前缀）
        let gaps = n.saturating_sub(1) * 3;
        let mut min: usize = gaps;
        for i in 0..n {
            min += if i == 3 {
                display_width(&row.permission)
            } else {
                2
            };
        }
        if min > budget_cols {
            continue;
        }
        // Materialize：permission 留 whole，其余按序分剩余预算
        let mut remaining = budget_cols - gaps;
        let mut out = [SegOut::Dropped, SegOut::Dropped, SegOut::Dropped, SegOut::Dropped];
        let srcs = [&row.model, &row.effort, &row.mode, &row.permission];
        for i in 0..n {
            if i == 3 {
                remaining = remaining.saturating_sub(display_width(&row.permission));
                out[i] = SegOut::Kept(row.permission.clone());
                continue;
            }
            // 后续幸存段的最小预留
            let mut rest_min = 0;
            for j in (i + 1)..n {
                rest_min += if j == 3 { display_width(&row.permission) } else { 2 };
            }
            let alloc = display_width(srcs[i]).min(remaining.saturating_sub(rest_min));
            let t = truncate_tail_ellipsis(srcs[i], alloc.max(1).min(remaining.max(1)));
            remaining = remaining.saturating_sub(display_width(&t));
            out[i] = SegOut::Kept(t);
        }
        return out;
    }
    [SegOut::Dropped, SegOut::Dropped, SegOut::Dropped, SegOut::Dropped]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> ParamRow {
        ParamRow {
            model: "deepseek-v3".to_string(),
            effort: "medium".to_string(),
            mode: "Standard".to_string(),
            permission: "workspace-write".to_string(),
        }
    }

    #[test]
    fn fits_verbatim() {
        let out = layout_row(&row(), 200);
        assert!(out.iter().all(|s| matches!(s, SegOut::Kept(_))));
    }

    #[test]
    fn drop_order_tail_first() {
        // ★ 先截断、再整段丢；丢弃尾先行：permission→mode→effort→model
        // 预算 40：全留，mode 被截（12+6+2+15＋9＝44＞40，截 mode 到 2 列即 fits）
        let out = layout_row(&row(), 40);
        assert_eq!(out[3], SegOut::Kept("workspace-write".to_string()));
        match &out[2] {
            SegOut::Kept(t) => assert!(t.ends_with('…'), "mode 先被截：{t}"),
            SegOut::Dropped => panic!("40 列不应丢段"),
        }
        // 预算 20：permission 整段丢（mode/effort/model 截断后仍超才丢尾）
        let out = layout_row(&row(), 20);
        assert_eq!(out[3], SegOut::Dropped);
        assert!(matches!(out[0], SegOut::Kept(_)));
        assert!(matches!(out[1], SegOut::Kept(_)));
        assert!(matches!(out[2], SegOut::Kept(_)));
        // 预算 8：连丢 permission＋mode
        let out = layout_row(&row(), 8);
        assert_eq!(out[3], SegOut::Dropped);
        assert_eq!(out[2], SegOut::Dropped);
        assert!(matches!(out[0], SegOut::Kept(_)));
        // 预算 1：整行丢弃（无段能满足最小占位）
        let out = layout_row(&row(), 1);
        assert!(out.iter().all(|s| *s == SegOut::Dropped));
    }

    #[test]
    fn permission_never_truncated() {
        // ★ permission：留 whole 或整段丢，永不截断
        let mut r = row();
        r.permission = "a-very-long-permission-name-that-exceeds".to_string();
        let out = layout_row(&r, 200);
        assert_eq!(
            out[3],
            SegOut::Kept("a-very-long-permission-name-that-exceeds".to_string())
        );
        let out = layout_row(&r, 30);
        match &out[3] {
            SegOut::Kept(t) => assert!(!t.ends_with('…'), "permission 永不截断"),
            SegOut::Dropped => {}
        }
    }

    #[test]
    fn survivors_truncated_with_ellipsis() {
        let mut r = row();
        r.model = "a-very-long-model-name-here".to_string();
        let out = layout_row(&r, 40);
        match &out[0] {
            SegOut::Kept(t) => assert!(t.ends_with('…'), "截断标记：{t}"),
            SegOut::Dropped => panic!("model 不该在 40 列被丢"),
        }
        assert_eq!(out[3], SegOut::Kept("workspace-write".to_string()));
    }
}
