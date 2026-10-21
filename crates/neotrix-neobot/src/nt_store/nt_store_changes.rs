//! `nt_store_changes` — 本轮文件改动账（侧边栏「本轮文件」视角的底账）。
//!
//! 吸收 `dsh-better-sidebar` 的「本轮文件」视角：`steps` 只记
//! `wrote 812 bytes` 这种**结果摘要**，看不出改了哪个文件、改前改后是什么，
//! 渲染不出 diff。本表补上这条链：`task_id` → `path` → `kind` → `before/after`。
//!
//! 体积律：`before`/`after` 各有 `CHANGE_CONTENT_CAP` 上限（`nt_changes` 里定），
//! 超限则**不存内容、只存元信息**并置 `content_omitted`——**不截断存半份**：
//! 半份 diff 比没有 diff 更骗人。
//!
//! `content_omitted` 自 2026-10-21（T0-3）起**已有消费方**：桌面端「本轮文件」
//! 页按它分支（`desktop-ui/src/main.rs` + `desktop-ui/parts/08-script-loaders.html`），
//! 即「不存内容时读方知道没存」这件事已落地。
//! 它的**用途**是确定的：不存内容时必须能让读方知道「**没存**」，
//! 否则界面会渲染空 diff 假装「没变化」——那才是说谎。
//! 落地账见 `TODO.yml` 的 `neobot-changes-panel-ui`。
//!
//! 留存律：`prune_changes` 按任务保留最近 N 条 + 按时间切掉老账，
//! 与 `prune_audit` 同律（append-only 但要留得住也放得掉）。

use rusqlite::params;

use crate::nt_error::NtBotError;
use crate::nt_store::{FileChange, FileChangeView, NeobotStore, PathTally};

impl NeobotStore {
    /// 记一笔改动。`before`/`after` 传 `None` 即不存内容。
    pub fn record_change(
        &self,
        change: &FileChange,
        before: Option<&str>,
        after: Option<&str>,
    ) -> Result<(), NtBotError> {
        self.conn.execute(
            "INSERT INTO file_changes(id,task_id,at,path,kind,bytes,content_omitted,before,after)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                change.id,
                change.task_id,
                change.at,
                change.path,
                change.kind,
                change.bytes,
                i64::from(change.content_omitted),
                before,
                after,
            ],
        )?;
        Ok(())
    }

    /// 列账（`task_id` 为 `None` 即全量；按时间倒序）。
    pub fn list_changes(
        &self,
        task_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<FileChange>, NtBotError> {
        nt_neobot_changes_surface::list_changes(&self.conn, task_id, limit)
            .map_err(NtBotError::from)
    }

    /// 取单条账 + 前后内容（渲染 diff 的唯一入口）。
    pub fn get_change(&self, id: &str) -> Result<Option<FileChangeView>, NtBotError> {
        nt_neobot_changes_surface::get_change(&self.conn, id).map_err(NtBotError::from)
    }

    /// 一任务内按文件分组（读/写/改计数 + 最近一笔）。
    ///
    /// 「最近一笔」用 `MAX(rowid)` 而不是 `MAX(at)`：同秒内多笔时 `at` 撞车，
    /// `rowid` 单调且精确，取出来的才是真·最后一次改动。
    pub fn tally_task_paths(&self, task_id: &str) -> Result<Vec<PathTally>, NtBotError> {
        nt_neobot_changes_surface::tally_task_paths(&self.conn, task_id)
            .map_err(NtBotError::from)
    }

    /// 按文件分组，跨**最近若干任务**。
    ///
    /// 为什么不复用 `tally_task_paths`：那个要求调用方**先知道** task_id，
    /// 而「本轮文件」页没有「当前任务」这个概念（任务列表是另一个页签），
    /// 硬传空串会让整页恒为空 —— 看起来能用、实际永远没有数据。
    /// 故这里从「最近 N 个任务」反推，前端只要给 N。
    pub fn tally_recent_task_paths(
        &self,
        task_limit: i64,
    ) -> Result<Vec<PathTally>, NtBotError> {
        nt_neobot_changes_surface::tally_recent_task_paths(&self.conn, task_limit)
            .map_err(NtBotError::from)
    }

    /// 最近有改动的那个任务（`None` = 从没改过文件）。
    ///
    /// 「本轮文件」页的标题要写清是**哪一轮**，不然用户不知道在看什么。
    pub fn latest_changed_task(&self) -> Result<Option<(String, String)>, NtBotError> {
        Ok(self
            .conn
            .query_row(
                "SELECT c.task_id, COALESCE(t.title, c.task_id)
                 FROM file_changes c LEFT JOIN tasks t ON t.id = c.task_id
                 GROUP BY c.task_id ORDER BY MAX(c.rowid) DESC LIMIT 1",
                [],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .ok())
    }

    /// 清账：`at < cutoff` 的老账删掉；每任务只留最近 `keep_per_task` 条。
    ///
    /// 先按时间切、再按任务保尾，两步都幂等。返回删掉的行数。
    pub fn prune_changes(&self, cutoff: &str, keep_per_task: i64) -> Result<usize, NtBotError> {
        // 2026-09-29 审计修复：两处 `if let Ok(n)` 让本函数**永不返回 Err** ——
        // 签名承诺 `Result` 却把错误全吞了，等于「签名在撒谎」。
        // 后果：SQL 失败时调用方看到 `Ok(0)`，以为「无需清理」，
        // 而实际账目在持续膨胀且无人知晓（`prune_best_effort` 的
        // `unwrap_or(0)` 又吞了第二层）。改为 `?` 传播。
        let mut removed = self
            .conn
            .execute("DELETE FROM file_changes WHERE at < ?1", params![cutoff])?;
        // 每任务保尾：`rowid` 不在「最近 keep 条」里的即删。
        //
        // `rid` 这个别名不是装饰：SQLite 里派生表没有真 `rowid` 列，
        // 直接写 `SELECT rowid FROM (SELECT rowid, ...)` 会让外层那个
        // `rowid` 绑定到**外层**的 `file_changes`，条件退化成
        // `rowid NOT IN (全体 rowid)` = 恒假 = 一行都删不掉。给内层起名
        // `rid` 才能让外层绑到派生表的真列上。
        let sql = "DELETE FROM file_changes WHERE rowid NOT IN (
                     SELECT rid FROM (
                       SELECT rowid AS rid, ROW_NUMBER() OVER (
                         PARTITION BY task_id ORDER BY rowid DESC) AS rn
                       FROM file_changes
                     ) WHERE rn <= ?1
                   )";
        let by_tail = self.conn.execute(sql, params![keep_per_task])?;
        removed = removed.saturating_add(by_tail);
        Ok(removed)
    }

    /// 账目计数（导出 / doctor 用）。
    pub fn count_changes(&self) -> Result<i64, NtBotError> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM file_changes", [], |r| r.get(0))?)
    }
}
