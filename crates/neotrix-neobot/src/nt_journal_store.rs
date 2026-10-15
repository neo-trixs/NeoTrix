//! `nt_journal_store` — SQLite 恢复日志表（durable 落盘熔炼）。
//!
//! `nt_resume_journal`（内存语义）在 neobot 侧的持久化宿主：`journal` 表
//! （seq 自增主键 + payload + done 标志），崩溃后按 seq 重放未完成项。
//! 纯 SQL 操作（`?` 传播进 `NtBotError`，已有 `From<rusqlite::Error>`）。

use rusqlite::{params, Connection};

use crate::nt_error::NtBotError;

/// 建表（幂等）。
pub fn ensure_journal_table(conn: &Connection) -> Result<(), NtBotError> {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS resume_journal (
            seq INTEGER PRIMARY KEY AUTOINCREMENT,
            payload TEXT NOT NULL,
            done INTEGER NOT NULL DEFAULT 0
        )",
        [],
    )?;
    Ok(())
}

/// 追加（空载荷拒绝 ⇒ `Err`，与内存版口径一致）。
pub fn journal_append(conn: &Connection, payload: &str) -> Result<i64, NtBotError> {
    if payload.is_empty() {
        return Err(NtBotError::Invalid("empty payload".into()));
    }
    conn.execute("INSERT INTO resume_journal (payload, done) VALUES (?1, 0)", params![payload])?;
    Ok(conn.last_insert_rowid())
}

/// 标记完成（影响 0 行 ⇒ `Ok(false)`，调用方解释"无此 seq"）。
pub fn journal_mark_done(conn: &Connection, seq: i64) -> Result<bool, NtBotError> {
    let n = conn.execute("UPDATE resume_journal SET done = 1 WHERE seq = ?1", params![seq])?;
    Ok(n > 0)
}

/// 未重放列表（seq 升序；调用方依序执行即恢复）。
pub fn journal_pending(conn: &Connection) -> Result<Vec<(i64, String)>, NtBotError> {
    let mut stmt = conn.prepare("SELECT seq, payload FROM resume_journal WHERE done = 0 ORDER BY seq")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memdb() -> Connection {
        let conn = Connection::open_in_memory().expect("memory db");
        ensure_journal_table(&conn).expect("ddl");
        conn
    }

    #[test]
    fn journal_append_replay_cycle() {
        let conn = memdb();
        let s1 = journal_append(&conn, "op-a").expect("append");
        journal_append(&conn, "op-b").expect("append");
        assert!(journal_append(&conn, "").is_err());
        assert_eq!(journal_pending(&conn).expect("pending").len(), 2);
        assert!(journal_mark_done(&conn, s1).expect("mark"));
        assert!(!journal_mark_done(&conn, 999).expect("missing=false"));
        let rest = journal_pending(&conn).expect("pending");
        assert_eq!(rest.len(), 1);
        assert_eq!(rest[0].1, "op-b");
    }
}
