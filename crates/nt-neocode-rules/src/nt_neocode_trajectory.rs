//! # nt_neocode_trajectory —— 会话轨迹时间线投影（纯规则，E9 前半）
//!
//! ## 吸收来源
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT）`docs/interaction.en.md`
//! 「Trajectory scene (/trace)」节（CODE-ENFORCED）：
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 时间线／热点双视图，`{`/`}` 按轮跳转 | 「`{` / `}` Jump to previous / next turn」 | [`turn_bounds`]（轮边界） |
//! | `[`/`]` 跳上／下个失败点 | 「`[` / `]` Jump to previous / next failed point」 | [`prev_failed`]／[`next_failed`] |
//! | 投影模式：等分／墙钟／塌陷空闲 | 「`m` Cycle projection modes (equal / wall-clock / collapsed idle)」 | [`ProjectionMode`] |
//! | `g`/`G` 首尾跳转 | 「`g` / `G` Jump to top / bottom」 | 首行 `Some(0)`／尾行（调用方 `len-1`，本模块不包长度语义） |
//!
//! ## 刻意不建模（本轮之外）
//!
//! - `/` 查询前缀（`tool:`/`kind:`/`turn:`/`err:`）—— 后行，需另一套谓词。
//! - 热点视图排序（time/count/tokens）—— 后行，需聚合口径先定。
//! - 详情展开／内部分页（`Enter`/`j`/`k`）—— 渲染层行为，非纯规则。
//!
//! ## 诚实边界（本模块最重要的一节）
//!
//! 1. **turn 边界不推断**：`TraceRow.turn` 由调用方（会话宿主）填写。
//!    turn 切分是宿主事实（如 compaction 边界、fork 点），纯函数猜不得
//!    （猜 turn ＝猜 tool result 归属同类错误，见 `nt_neocode_migrate`）。
//! 2. **failed 标记不推断**：`TraceRow.failed` 由调用方填写
//!    （Error 变体、工具报错输出、exit 非零 —— 各宿主定义不同）。
//!    本模块只做"标记之上的导航"，标记本身的对错是调用方的。
//! 3. **不读 `AgentEvent`**：`nt_core` 的事件类型在 L6，本 crate 零 neotrix 依赖
//!    （抽离的全部意义）。调用方把事件**翻译**成 `TraceRow` 再喂进来；
//!    翻译错是调用方的 bug，本模块测不到也不负责。
//!
//! ## Safety
//!
//! 纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

// ============================================================================
// 行
// ============================================================================

/// 轨迹行（调用方把自家事件翻译成此形状后喂入）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceRow {
    /// 毫秒时间戳（单调，调用方保证；本模块不校验单调性 ——
    /// 乱序输入的投影仍是"按给定顺序"的投影，不静默重排）。
    pub t_ms: u64,
    /// 所属轮次（宿主事实，不推断）。
    pub turn: usize,
    pub kind: TraceKind,
    /// 人读标签（如工具名、模型名、决策节点）。
    pub label: String,
    /// 是否失败行（宿主判定）。
    pub failed: bool,
    /// 该行耗时毫秒（E9 真聚合口径）。`None` = 未知 —— **未知≠0**：
    /// 0 是“瞬间完成”的真值，无数据硬填 0 会让排序与 `>10s` 谓词撒谎。
    pub duration_ms: Option<u64>,
    /// 该行 token 数（E9）。同上，`None` = 未知。
    pub tokens: Option<u64>,
}

/// 行种类（上游时间线可展示的维度子集）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TraceKind {
    Tool,
    Llm,
    Decision,
    Error,
    Other,
}

// ============================================================================
// 投影
// ============================================================================

/// 投影模式（上游 `m` 键循环）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionMode {
    /// 等分：按轮成块，不看时间。
    Equal,
    /// 墙钟：按轮成块＋标注块间间隔。
    WallClock,
    /// 塌陷空闲：间隔超阈值的记入 `idle_collapsed_ms`（不 postpone，
    /// 块顺序不变，只记"塌掉了多少"）。
    CollapsedIdle {
        /// 空闲阈值（毫秒）。`0` ⇒ 所有间隔都算空闲（退化为全塌）。
        idle_threshold_ms: u64,
    },
}

/// 时间线块（一轮）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineBlock {
    pub turn: usize,
    pub rows: Vec<TraceRow>,
    /// 与上一块的时间间隔（Equal 模式恒 0 —— 不看时间就不编造）。
    pub gap_before_ms: u64,
    /// 本块之前被塌陷的空闲毫秒（仅 CollapsedIdle 非零）。
    pub idle_collapsed_ms: u64,
}

/// 投影。空输入 ⇒ 空输出（不产空块）。
pub fn project(rows: &[TraceRow], mode: ProjectionMode) -> Vec<TimelineBlock> {
    let mut blocks: Vec<TimelineBlock> = Vec::new();
    let mut prev_end_ms: Option<u64> = None;

    // 按 turn 聚块（输入已按 turn 升序是调用方契约；乱序则按出现序成块，不重排）。
    let mut idx = 0;
    while idx < rows.len() {
        let turn = rows[idx].turn;
        let mut group: Vec<TraceRow> = Vec::new();
        while idx < rows.len() && rows[idx].turn == turn {
            group.push(rows[idx].clone());
            idx += 1;
        }
        let first_ms = group.first().map(|r| r.t_ms).unwrap_or(0);
        let gap = match (mode, prev_end_ms) {
            (ProjectionMode::Equal, _) => 0,
            (_, None) => 0,
            (_, Some(prev)) => first_ms.saturating_sub(prev),
        };
        let idle = match mode {
            ProjectionMode::CollapsedIdle { idle_threshold_ms } if gap > idle_threshold_ms => gap,
            _ => 0,
        };
        prev_end_ms = group.last().map(|r| r.t_ms);
        blocks.push(TimelineBlock {
            turn,
            rows: group,
            gap_before_ms: gap,
            idle_collapsed_ms: idle,
        });
    }
    blocks
}

// ============================================================================
// 导航
// ============================================================================

/// 失败行下标（升序）。
pub fn failed_indices(rows: &[TraceRow]) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, r)| r.failed)
        .map(|(i, _)| i)
        .collect()
}

/// 上一个失败点（`[`）。无 ⇒ `None`（含 `idx == 0` 与空表）。
pub fn prev_failed(rows: &[TraceRow], idx: usize) -> Option<usize> {
    failed_indices(rows).into_iter().filter(|&i| i < idx).last()
}

/// 下一个失败点（`]`）。无 ⇒ `None`（含尾部与空表）。
pub fn next_failed(rows: &[TraceRow], idx: usize) -> Option<usize> {
    failed_indices(rows).into_iter().find(|&i| i > idx)
}

/// 某轮的行区间 `[start, end)`。轮不存在 ⇒ `None`。
pub fn turn_bounds(rows: &[TraceRow], turn: usize) -> Option<(usize, usize)> {
    let start = rows.iter().position(|r| r.turn == turn)?;
    let end = rows
        .iter()
        .skip(start)
        .position(|r| r.turn != turn)
        .map(|off| start + off)
        .unwrap_or(rows.len());
    Some((start, end))
}

/// 块内行数统计（供"轮内 N 行"展示）。
pub fn block_row_count(block: &TimelineBlock) -> usize {
    block.rows.len()
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn row(t: u64, turn: usize, failed: bool) -> TraceRow {
        TraceRow {
            t_ms: t,
            turn,
            kind: TraceKind::Tool,
            label: format!("r{t}"),
            failed,
            // 旧用例 = 未知数据路径（不断言时长/token，只走 span/count 老口径）。
            duration_ms: None,
            tokens: None,
        }
    }

    fn sample() -> Vec<TraceRow> {
        vec![
            row(0, 0, false),
            row(100, 0, false),
            row(5_000, 1, true),
            row(5_100, 1, false),
            row(50_000, 2, false),
        ]
    }

    // ── 投影 ───────────────────────────────────────────────────────────

    #[test]
    fn equal_groups_by_turn_ignoring_time() {
        let blocks = project(&sample(), ProjectionMode::Equal);
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0].turn, 0);
        assert_eq!(blocks[1].turn, 1);
        assert_eq!(blocks[2].turn, 2);
        assert_eq!(block_row_count(&blocks[0]), 2);
        assert_eq!(block_row_count(&blocks[1]), 2);
        // Equal 不看时间 ⇒ gap 恒 0（不编造）
        assert!(blocks.iter().all(|b| b.gap_before_ms == 0));
        assert!(blocks.iter().all(|b| b.idle_collapsed_ms == 0));
    }

    #[test]
    fn wall_clock_annotates_gaps() {
        let blocks = project(&sample(), ProjectionMode::WallClock);
        assert_eq!(blocks[0].gap_before_ms, 0, "首块无间隔");
        assert_eq!(blocks[1].gap_before_ms, 4_900, "5000-100");
        assert_eq!(blocks[2].gap_before_ms, 44_900, "50000-5100");
        assert!(blocks.iter().all(|b| b.idle_collapsed_ms == 0));
    }

    #[test]
    fn collapsed_idle_accounts_but_keeps_order() {
        let blocks = project(
            &sample(),
            ProjectionMode::CollapsedIdle {
                idle_threshold_ms: 10_000,
            },
        );
        assert_eq!(blocks.len(), 3, "塌陷不改变块数与顺序");
        assert_eq!(blocks[0].idle_collapsed_ms, 0);
        assert_eq!(blocks[1].idle_collapsed_ms, 0, "4900 < 阈值");
        assert_eq!(blocks[2].idle_collapsed_ms, 44_900, "44900 > 阈值");
    }

    #[test]
    fn zero_threshold_collapses_everything() {
        let blocks = project(&sample(), ProjectionMode::CollapsedIdle { idle_threshold_ms: 0 });
        // 首块 gap 0（无前块），其余 gap>0 全塌
        assert_eq!(blocks[0].idle_collapsed_ms, 0);
        assert!(blocks[1].idle_collapsed_ms > 0);
    }

    #[test]
    fn empty_in_empty_out() {
        assert!(project(&[], ProjectionMode::Equal).is_empty());
        assert!(project(&[], ProjectionMode::WallClock).is_empty());
    }

    // ── 导航 ───────────────────────────────────────────────────────────

    #[test]
    fn failed_indices_in_order() {
        assert_eq!(failed_indices(&sample()), vec![2]);
    }

    #[test]
    fn jump_prev_next_failed() {
        assert_eq!(prev_failed(&sample(), 4), Some(2));
        assert_eq!(prev_failed(&sample(), 2), None, "不含自身");
        assert_eq!(prev_failed(&sample(), 0), None);
        assert_eq!(next_failed(&sample(), 0), Some(2));
        assert_eq!(next_failed(&sample(), 2), None, "不含自身");
        assert_eq!(next_failed(&sample(), 4), None, "尾部之后无");
    }

    #[test]
    fn jumps_on_empty_are_none() {
        let v: Vec<TraceRow> = vec![];
        assert_eq!(prev_failed(&v, 0), None);
        assert_eq!(next_failed(&v, 0), None);
        assert_eq!(failed_indices(&v), Vec::<usize>::new());
    }

    #[test]
    fn turn_bounds_cover_exact_range() {
        assert_eq!(turn_bounds(&sample(), 0), Some((0, 2)));
        assert_eq!(turn_bounds(&sample(), 1), Some((2, 4)));
        assert_eq!(turn_bounds(&sample(), 2), Some((4, 5)));
        assert_eq!(turn_bounds(&sample(), 9), None, "不存在的轮");
        assert_eq!(turn_bounds(&[], 0), None);
    }
}
