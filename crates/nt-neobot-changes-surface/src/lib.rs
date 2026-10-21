//! neobot「本轮文件」**读取面** —— 数据形状与判定，零 NeoTrix 内部依赖。
//!
//! # 为什么是一个独立叶子 crate
//!
//! 判据照 `nt-jailbreak-detect` 的成文口径（`crates/nt-jailbreak-detect/src/lib.rs:3-13`）：
//! **一旦引入任何 NeoTrix 内部依赖，「谁都能用」这个唯一价值就没了**。
//! 本 crate 只依赖 `rusqlite` + std。
//!
//! # 为什么不是「把 neobot 的那几个方法搬出来」
//!
//! 两条硬边界（2026-10-21 侦察实测）：
//!
//! 1. `NeobotStore.conn` 是**私有字段**（`crates/neotrix-neobot/src/nt_store/mod.rs`），
//!    Rust 的字段隐私覆盖「定义模块 + 其后代模块」⇒ 把 `nt_store_changes.rs`
//!    **物理搬出** `nt_store` 模块树会立即编译失败。
//! 2. `neotrix-core` 已依赖 `neotrix-neobot` ⇒ 新 crate 若反向依赖 `neotrix-neobot`
//!    （为拿 `NeobotStore` / `NtBotError`）就**成环**。
//!
//! ⇒ 唯一可行形状：**自由函数 + `&rusqlite::Connection`**。
//! neobot 侧那四个方法退化为薄包装（`self.conn` 仍在 `nt_store` 内可见，封装不破），
//! 桌面端（`desktop-ui`）**不需要改**：它调的是 neobot 的方法，签名不变 ⇒ 行为等价。
//!
//! # 边界（刻意不做的事）
//!
//! - **不搬渲染**：diff 渲染与「省略态」分支必须留在 UI 侧由轨迹门覆盖。
//! - **不搬写面**：`record_change` 等写面留在 neobot（表与写面同属一处），
//!   本 crate **只读不建表**；但**表结构 DDL 在本 crate**（[`FILE_CHANGES_DDL`]），
//!   由 neobot 的 `migrate()` 引用 ⇒ 单一真源，测试与生产不会漂移。
//!
//! 依据与后续项见 `docs/plans/2026-10-21-neobot-changes-surface-split.md`
//! 与 `TODO.yml` 的 `neobot-changes-panel-ui`。

#![forbid(unsafe_code)]

use rusqlite::{params, Connection, OptionalExtension, Row};

/// 改动种类：**读**。
pub const KIND_READ: &str = "read";
/// 改动种类：**新建或整覆写**。
pub const KIND_WRITE: &str = "write";
/// 改动种类：**精确单次替换编辑**。
pub const KIND_EDIT: &str = "edit";

/// `file_changes` 表结构（DDL）—— **单一真源**。
///
/// neobot 的 `migrate()` 引用它建表，本 crate 的契约测试也用它建表
/// ⇒ 测试与生产**不会**因「各自抄一份 DDL」而漂移。
pub const FILE_CHANGES_DDL: &str = "\
CREATE TABLE IF NOT EXISTS file_changes(
  id TEXT PRIMARY KEY, task_id TEXT NOT NULL, at TEXT NOT NULL,
  path TEXT NOT NULL, kind TEXT NOT NULL,
  bytes INTEGER NOT NULL DEFAULT 0,
  content_omitted INTEGER NOT NULL DEFAULT 0,
  before TEXT, after TEXT);
CREATE INDEX IF NOT EXISTS file_changes_task
  ON file_changes(task_id, at);
CREATE INDEX IF NOT EXISTS file_changes_path
  ON file_changes(path, at);";

/// 列表行选取的列（`before`/`after` 是重物，不进列表行）。
const CHANGE_COLS: &str = "id, task_id, at, path, kind, bytes, content_omitted";

/// 本轮文件改动账目行（`file_changes` 表；**不含** before/after）。
///
/// 前后内容是重物（两侧各 256 KiB 上限），故不进列表行、按需走
/// [`FileChangeView`] 取 —— 列一百行账不该拖一百份文件内容。
#[derive(Debug, Clone)]
pub struct FileChange {
    pub id: String,
    pub task_id: String,
    pub at: String,
    /// 相对工作区根的路径（即便工作区整体搬走，历史账仍读得懂）。
    pub path: String,
    /// [`KIND_READ`] / [`KIND_WRITE`] / [`KIND_EDIT`]。
    pub kind: String,
    /// 读=读到的长度；写/改=**改后**内容长度（真实增删行数由前端 diff 算）。
    pub bytes: i64,
    /// 内容被略去（超体积律）⇒ 读方**必须**据此区分「新建」与「**没存**」，
    /// 不许渲染空 diff 假装「没变化」。
    ///
    /// 2026-10-21（T0-3）起它**已有真实读点**：桌面端「本轮文件」页按它分支
    /// （`desktop-ui/src/main.rs` + `desktop-ui/parts/08-script-loaders.html`）。
    pub content_omitted: bool,
}

/// 账目行 + 前后内容（渲染 diff 的唯一入口）。
#[derive(Debug, Clone)]
pub struct FileChangeView {
    pub change: FileChange,
    /// `None` = 新建（此前不存在）或内容被略去；靠 `content_omitted` 区分。
    pub before: Option<String>,
    pub after: Option<String>,
}

/// 按文件分组的汇总（「本轮文件」列表的一行）。
#[derive(Debug, Clone)]
pub struct PathTally {
    pub path: String,
    pub reads: i64,
    pub writes: i64,
    pub edits: i64,
    /// 最近一次改动的字节数。
    pub bytes: i64,
    pub last_at: String,
    /// 最近一条账的 id（点开即取 before/after）。
    pub last_change: String,
}

fn row_to_change(row: &Row<'_>) -> rusqlite::Result<FileChange> {
    Ok(FileChange {
        id: row.get(0)?,
        task_id: row.get(1)?,
        at: row.get(2)?,
        path: row.get(3)?,
        kind: row.get(4)?,
        bytes: row.get(5)?,
        content_omitted: row.get::<_, i64>(6)? != 0,
    })
}

/// 列账（`task_id` 为 `None` 即全量；按时间倒序）。
pub fn list_changes(
    conn: &Connection,
    task_id: Option<&str>,
    limit: i64,
) -> rusqlite::Result<Vec<FileChange>> {
    let sql = match task_id {
        Some(_) => format!(
            "SELECT {CHANGE_COLS} FROM file_changes WHERE task_id=?1 ORDER BY at DESC, rowid DESC LIMIT ?2"
        ),
        None => format!(
            "SELECT {CHANGE_COLS} FROM file_changes ORDER BY at DESC, rowid DESC LIMIT ?1"
        ),
    };
    let mut stmt = conn.prepare(&sql)?;
    let rows = match task_id {
        Some(task) => stmt
            .query_map(params![task, limit], row_to_change)?
            .collect::<Result<Vec<_>, _>>()?,
        None => stmt
            .query_map(params![limit], row_to_change)?
            .collect::<Result<Vec<_>, _>>()?,
    };
    Ok(rows)
}

/// 取单条账 + 前后内容（渲染 diff 的唯一入口）。
pub fn get_change(conn: &Connection, id: &str) -> rusqlite::Result<Option<FileChangeView>> {
    let sql = format!(
        "SELECT {CHANGE_COLS}, before, after FROM file_changes WHERE id=?1"
    );
    let found = conn
        .query_row(&sql, params![id], |row| {
            Ok(FileChangeView {
                change: row_to_change(row)?,
                // `CHANGE_COLS` 占 0..=6，故 before=7 / after=8。
                before: row.get(7)?,
                after: row.get(8)?,
            })
        })
        .optional()?;
    Ok(found)
}

/// 一任务内按文件分组（读/写/改计数 + 最近一笔）。
///
/// 「最近一笔」用 `MAX(rowid)` 而不是 `MAX(at)`：同秒内多笔时 `at` 撞车，
/// `rowid` 单调且精确，取出来的才是真·最后一次改动。
pub fn tally_task_paths(conn: &Connection, task_id: &str) -> rusqlite::Result<Vec<PathTally>> {
    let sql = "SELECT path,
                      SUM(CASE WHEN kind='read'  THEN 1 ELSE 0 END),
                      SUM(CASE WHEN kind='write' THEN 1 ELSE 0 END),
                      SUM(CASE WHEN kind='edit'  THEN 1 ELSE 0 END),
                      MAX(bytes),
                      MAX(at),
                      MAX(rowid)
               FROM file_changes WHERE task_id=?1
               GROUP BY path ORDER BY MAX(rowid) DESC";
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params![task_id], |row| {
        let path: String = row.get(0)?;
        let last_rowid: i64 = row.get(6)?;
        Ok((
            path,
            row.get::<_, i64>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, i64>(4)?,
            row.get::<_, String>(5)?,
            last_rowid,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (path, reads, writes, edits, bytes, last_at, last_rowid) = row?;
        let last_change: String = conn.query_row(
            "SELECT id FROM file_changes WHERE rowid=?1",
            params![last_rowid],
            |r| r.get(0),
        )?;
        out.push(PathTally {
            path,
            reads,
            writes,
            edits,
            bytes,
            last_at,
            last_change,
        });
    }
    Ok(out)
}

/// 按文件分组，跨**最近若干任务**。
///
/// 为什么不复用 [`tally_task_paths`]：那个要求调用方**先知道** task_id，
/// 而「本轮文件」页没有「当前任务」这个概念（任务列表是另一个页签），
/// 硬传空串会让整页恒为空 —— 看起来能用、实际永远没有数据。
/// 故这里从「最近 N 个任务」反推，前端只要给 N。
pub fn tally_recent_task_paths(
    conn: &Connection,
    task_limit: i64,
) -> rusqlite::Result<Vec<PathTally>> {
    let task_limit = task_limit.clamp(1, 50);
    // 最近 N 个任务（有改动的优先在前 —— 改了东西的任务才是用户想看的）。
    let mut stmt = conn.prepare(
        "SELECT task_id FROM file_changes GROUP BY task_id
         ORDER BY MAX(rowid) DESC LIMIT ?1",
    )?;
    let task_ids: Vec<String> = stmt
        .query_map(params![task_limit], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);
    if task_ids.is_empty() {
        return Ok(Vec::new());
    }
    let placeholders = vec!["?"; task_ids.len()].join(",");
    let sql = format!(
        "SELECT c.path,
                SUM(CASE WHEN c.kind='read'  THEN 1 ELSE 0 END),
                SUM(CASE WHEN c.kind='write' THEN 1 ELSE 0 END),
                SUM(CASE WHEN c.kind='edit'  THEN 1 ELSE 0 END),
                MAX(c.bytes), MAX(c.at), MAX(c.rowid)
         FROM file_changes c
         WHERE c.task_id IN ({placeholders})
         GROUP BY c.path ORDER BY MAX(c.rowid) DESC"
    );
    let mut stmt2 = conn.prepare(&sql)?;
    let bound: Vec<&dyn rusqlite::ToSql> = task_ids
        .iter()
        .map(|id| id as &dyn rusqlite::ToSql)
        .collect();
    let rows = stmt2.query_map(bound.as_slice(), |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, i64>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, i64>(6)?,
        ))
    })?;
    let mut out: Vec<PathTally> = Vec::new();
    for row in rows {
        let (path, reads, writes, edits, bytes, last_at, last_rowid) = row?;
        let last_change: String = conn.query_row(
            "SELECT id FROM file_changes WHERE rowid=?1",
            params![last_rowid],
            |r| r.get(0),
        )?;
        out.push(PathTally {
            path,
            reads,
            writes,
            edits,
            bytes,
            last_at,
            last_change,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    //! **契约测试** —— 这是「读取面可编译验证」的落点。
    //!
    //! 原来这套断言只能靠桌面端真机/浏览器探针（desktop-ui 不是 workspace 成员
    //! ⇒ Rust 侧的门编不进 CI）⇒ 现在它在本 crate 内，可 `cargo test` 断言。

    use super::*;

    fn mem_db() -> Connection {
        let conn = Connection::open_in_memory().expect("内存库");
        conn.execute_batch(FILE_CHANGES_DDL).expect("建表");
        conn
    }

    fn insert(
        conn: &Connection,
        id: &str,
        task: &str,
        at: &str,
        path: &str,
        kind: &str,
        bytes: i64,
        omitted: bool,
        before: Option<&str>,
        after: Option<&str>,
    ) {
        conn.execute(
            "INSERT INTO file_changes(id,task_id,at,path,kind,bytes,content_omitted,before,after)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                id,
                task,
                at,
                path,
                kind,
                bytes,
                i64::from(omitted),
                before,
                after
            ],
        )
        .expect("插入账目");
    }

    #[test]
    fn list_changes_限条数且按时间倒序() {
        let conn = mem_db();
        insert(&conn, "a", "t1", "2026-01-01T00:00:00Z", "p1", KIND_WRITE, 10, false, None, Some("x"));
        insert(&conn, "b", "t1", "2026-01-02T00:00:00Z", "p2", KIND_WRITE, 20, false, None, Some("y"));
        insert(&conn, "c", "t2", "2026-01-03T00:00:00Z", "p3", KIND_EDIT, 30, false, Some("y"), Some("z"));

        let all = list_changes(&conn, None, 10).expect("列账");
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].id, "c", "按 at 倒序 ⇒ 最新的在前");

        let lim = list_changes(&conn, None, 2).expect("限条数");
        assert_eq!(lim.len(), 2, "limit 必须生效");

        let one_task = list_changes(&conn, Some("t1"), 10).expect("按任务列账");
        assert_eq!(one_task.len(), 2);
        assert!(one_task.iter().all(|c| c.task_id == "t1"));
    }

    #[test]
    fn get_change_缺条目返_none_有条目给前后内容() {
        let conn = mem_db();
        insert(&conn, "a", "t1", "2026-01-01T00:00:00Z", "p1", KIND_EDIT, 10, false, Some("old"), Some("new"));

        let hit = get_change(&conn, "a").expect("取账目").expect("存在");
        assert_eq!(hit.before.as_deref(), Some("old"));
        assert_eq!(hit.after.as_deref(), Some("new"));
        assert!(!hit.change.content_omitted);

        let miss = get_change(&conn, "nope").expect("取不存在的账目");
        assert!(miss.is_none(), "不存在的 id 必须返 None 而不是报错");
    }

    #[test]
    fn content_omitted_透传且内容为空() {
        let conn = mem_db();
        // 超体积律：整笔不存内容 ⇒ before/after 皆 None，但位必须为 1
        insert(&conn, "big", "t1", "2026-01-01T00:00:00Z", "p1", KIND_WRITE, 999_999, true, None, None);

        let hit = get_change(&conn, "big").expect("取账目").expect("存在");
        assert!(hit.change.content_omitted, "省略位必须透传");
        assert!(hit.before.is_none() && hit.after.is_none());
    }

    #[test]
    fn tally_task_paths_计数与最近一笔() {
        let conn = mem_db();
        insert(&conn, "a", "t1", "2026-01-01T00:00:00Z", "p1", KIND_READ, 5, false, None, None);
        insert(&conn, "b", "t1", "2026-01-02T00:00:00Z", "p1", KIND_WRITE, 7, false, None, Some("v"));
        insert(&conn, "c", "t1", "2026-01-03T00:00:00Z", "p1", KIND_EDIT, 9, false, Some("v"), Some("w"));
        insert(&conn, "d", "t1", "2026-01-04T00:00:00Z", "p2", KIND_READ, 1, false, None, None);

        let rows = tally_task_paths(&conn, "t1").expect("分组统计");
        assert_eq!(rows.len(), 2, "按 path 分组 ⇒ 两个 path");
        let p1 = rows.iter().find(|r| r.path == "p1").expect("p1 行");
        assert_eq!((p1.reads, p1.writes, p1.edits), (1, 1, 1), "读/写/改计数");
        assert_eq!(p1.last_change, "c", "最近一笔取 rowid 最大者（不是 at）");
        assert_eq!(p1.bytes, 9);
    }

    #[test]
    fn tally_recent_task_paths_跨任务合并同路径() {
        let conn = mem_db();
        insert(&conn, "a", "t1", "2026-01-01T00:00:00Z", "p1", KIND_WRITE, 5, false, None, Some("v"));
        insert(&conn, "b", "t2", "2026-01-02T00:00:00Z", "p1", KIND_EDIT, 6, false, Some("v"), Some("w"));
        insert(&conn, "c", "t3", "2026-01-03T00:00:00Z", "p2", KIND_READ, 1, false, None, None);

        let rows = tally_recent_task_paths(&conn, 2).expect("跨任务统计");
        // 最近 2 个任务 = t2、t3（按 MAX(rowid) 倒序）⇒ p2 在内，p1 的 t1 那笔不在内
        assert_eq!(rows.len(), 2, "只统计最近 N 个任务涉及的 path");
        let p1 = rows.iter().find(|r| r.path == "p1").expect("p1 行");
        assert_eq!((p1.reads, p1.writes, p1.edits), (0, 0, 1), "只并入落在窗口内的那笔");
    }

    #[test]
    fn tally_recent_task_paths_空库返空() {
        let conn = mem_db();
        let rows = tally_recent_task_paths(&conn, 5).expect("空库统计");
        assert!(rows.is_empty(), "空库必须返空而不是报错");
    }
}
