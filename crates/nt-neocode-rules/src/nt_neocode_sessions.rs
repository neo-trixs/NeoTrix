//! # nt_neocode_sessions —— 统一会话目录纯模型（L1，会话簇）
//!
//! ## 吸收来源
//!
//! dsh-TUI `docs/interaction.en.md`「Session management」（MIT，零逐字复制）：
//! workspace rail＋sessions＋live 状态＋过滤＋pin＋source strip 他 agent 页签；
//! `held by pid` 红行不可点；occupancy 2s tick；`Unknown directory` 组；
//! 新会话卡；手动选择刷新保持；标题优先级（log title→ledger→首消息→未命名）。
//!
//! ## 熔炼判断
//!
//! 本模块只建模**目录**（行、过滤、排序、可进性），不碰：
//! 会话存储（neobot store／JSONL，W6 数据源）、导入执行（`plan_batch`
//! 确定性 id，`/migrate` 同 id 双入口同会话）、后台 park（L2 P2）。
//! 他 agent 源页签只建"存在性＋首漆快照"语义，不读源存储（读即执行面）。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 会话 live 状态（channel agent-view 投影同源，状态栏"needs input"同律）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveState {
    Working,
    NeedsInput,
    Idle,
    Completed,
    Failed,
    Stopped,
}

/// 目录行（一行即一个会话的可显示事实）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionRow {
    /// 稳定 id（进入用它；导入会话与源会话同 id，见 `plan_batch`）。
    pub id: String,
    /// 标题（调用方按 log title→ledger→首消息→未命名排好传进来，本表不猜）。
    pub title: String,
    /// 工作区名（无登记 ⇒ [`UNKNOWN_DIR`]）。
    pub workspace: String,
    /// 模型名（过滤用；未知为空串）。
    pub model: String,
    pub live: LiveState,
    /// 最近活跃（秒级时间戳；目录排序键）。
    pub last_active: u64,
    pub pinned: bool,
    /// 被另一进程持有（红行，不可点 —— 两进程写同一 append-only 日志会交错）。
    pub held_by_other: bool,
}

/// 未登记目录组名（"无登记"≠"无历史"，照常列出可进）。
pub const UNKNOWN_DIR: &str = "Unknown directory";

/// 可进性：被他进程持有即不可点（其余皆可进，含 failed/stopped —— 看得到才能查）。
pub fn enterable(row: &SessionRow) -> bool {
    !row.held_by_other
}

/// 过滤：query 为空 ⇒ 全量；否则标题/目录/模型大小写不敏感子串。
/// pinned 行不受过滤影响（钉住的永远可见）。
pub fn filter_sessions<'a>(rows: &'a [SessionRow], query: &str) -> Vec<&'a SessionRow> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return rows.iter().collect();
    }
    rows.iter()
        .filter(|r| {
            r.pinned
                || r.title.to_lowercase().contains(&q)
                || r.workspace.to_lowercase().contains(&q)
                || r.model.to_lowercase().contains(&q)
        })
        .collect()
}

/// 最近优先排序（`last_active` 倒序；pinned 不提权 —— 排序只按时间，
/// 钉住只影响过滤可见性，两权分离）。
pub fn sort_newest_first(rows: &mut [SessionRow]) {
    // 降序 ⇒ `sort_by_key(Reverse)`（稳定排序 ⇒ 同时间时保留原序，与旧写法等价）
    rows.sort_by_key(|r| std::cmp::Reverse(r.last_active));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, title: &str, ws: &str, active: u64) -> SessionRow {
        SessionRow {
            id: id.to_string(),
            title: title.to_string(),
            workspace: ws.to_string(),
            model: "m".to_string(),
            live: LiveState::Idle,
            last_active: active,
            pinned: false,
            held_by_other: false,
        }
    }

    #[test]
    fn held_row_not_enterable() {
        // 红行不可点（两 writer 交错日志，不猜不进）
        let mut r = row("a", "t", "w", 1);
        assert!(enterable(&r));
        r.held_by_other = true;
        assert!(!enterable(&r));
        r.live = LiveState::Failed;
        assert!(!enterable(&r), "失败也不改变不可进（held 优先）");
    }

    #[test]
    fn filter_matches_title_workspace_model() {
        let rows = vec![
            row("1", "Fix login bug", "web", 3),
            row("2", "Refactor", "api", 2),
            {
                let mut r = row("3", "Other", "web", 1);
                r.model = "opus-5".to_string();
                r
            },
        ];
        assert_eq!(filter_sessions(&rows, "").len(), 3, "空串全量");
        assert_eq!(filter_sessions(&rows, "login").len(), 1);
        assert_eq!(filter_sessions(&rows, "WEB").len(), 2, "大小写不敏感");
        assert_eq!(filter_sessions(&rows, "opus").len(), 1, "模型可滤");
        assert!(filter_sessions(&rows, "nope").is_empty());
    }

    #[test]
    fn pinned_survives_filter() {
        let mut pinned = row("1", "Unrelated", "w", 1);
        pinned.pinned = true;
        let rows = vec![pinned, row("2", "Match me", "w", 2)];
        let out = filter_sessions(&rows, "match");
        assert_eq!(out.len(), 2, "钉住的行不过滤");
    }

    #[test]
    fn sort_newest_first_only_by_time() {
        let mut rows = vec![row("a", "t", "w", 1), row("b", "t", "w", 3), row("c", "t", "w", 2)];
        rows[0].pinned = true;
        sort_newest_first(&mut rows);
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        // pinned 不提权：排序只看时间（变异探针：pinned 置顶即红）
        assert_eq!(ids, vec!["b", "c", "a"]);
    }

    #[test]
    fn unknown_dir_is_group_not_error() {
        let r = row("a", "未命名会话", UNKNOWN_DIR, 1);
        assert!(enterable(&r), "无登记照常可进");
        assert_eq!(UNKNOWN_DIR, "Unknown directory");
    }
}
