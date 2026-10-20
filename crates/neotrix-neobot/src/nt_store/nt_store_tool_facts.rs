//! `nt_store_tool_facts` — 会话级「工具事实」：跨轮记忆的最小载体。
//!
//! # 为什么需要
//!
//! 工具输出目前只活在**轮内**（`run_loop` 的内存 history 环）：同一会话的下一轮，
//! 模型看不见「上一轮我读过哪个文件、拿到了什么结论」⇒ 跨轮记忆缺一半
//! （桌面多轮场景最明显：用户问「刚才那个文件里写了什么」，模型答不上来）。
//!
//! # 为什么存「摘要」而不是完整 tool 消息
//!
//! `messages` 表**不存** `tool_calls` / `tool_call_id` ⇒ 硬编 tool 行会产生没有配对的
//! 孤儿 tool 消息（OpenAI 兼容端点直接 400，见 `history_seed` 的注释）。
//! ⇒ 这里另立一张表，只存「工具名 + 成功与否 + 截断摘要」，
//! 读侧（[`crate::nt_tool_memory`]）把它拼成**文本块**注入下一轮 prompt ——
//! 走纯文本通道，不碰 transcript 形状 ⇒ 不产生孤儿 tool 消息。
//!
//! # 安全
//!
//! ⛔ 摘要入库前一律过 [`crate::nt_secrets::redact_excerpt`]：工具输出可能含
//! 密钥/口令（读 `~/.aws/credentials`、`printenv` 之类）⇒ 不涂就等于把密钥写进 DB。

use super::NeobotStore;
use crate::nt_error::NtBotError;
use rusqlite::{OptionalExtension, params};

/// 单条摘要最大字符数（读侧注入时再裁一次，保证 prompt 有界）。
pub const TOOL_FACT_EXCERPT_MAX: usize = 300;

/// 一条工具事实（成功与否都记：失败也是事实，下轮别再踩同一个坑）。
#[derive(Debug, Clone)]
pub struct ToolFact {
    pub id: String,
    pub convo_id: String,
    /// 会话内递增序号（比时间戳稳：同毫秒写入不乱序）。
    pub seq: i64,
    pub tool: String,
    pub ok: bool,
    /// 已脱敏 + 已截断的输出摘要。
    pub excerpt: String,
    pub created_at: String,
}

impl NeobotStore {
    /// 记一条工具事实。会话不存在即 Err（不留孤儿行）。
    pub fn record_tool_fact(
        &self,
        convo_id: &str,
        tool: &str,
        ok: bool,
        excerpt: &str,
    ) -> Result<String, NtBotError> {
        let exists: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM conversations WHERE id=?1",
                params![convo_id],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Err(NtBotError::Store(format!(
                "no such conversation '{convo_id}'"
            )));
        }
        let now = chrono::Utc::now().to_rfc3339();
        let id = uuid::Uuid::new_v4().to_string();
        let seq: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(seq),0)+1 FROM convo_tool_facts WHERE convo_id=?1",
            params![convo_id],
            |r| r.get(0),
        )?;
        let clean = crate::nt_secrets::redact_excerpt(excerpt);
        let clean: String = clean.chars().take(TOOL_FACT_EXCERPT_MAX).collect();
        self.conn.execute(
            "INSERT INTO convo_tool_facts(id,convo_id,seq,tool,ok,excerpt,created_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                id,
                convo_id,
                seq,
                tool,
                if ok { 1i64 } else { 0i64 },
                clean,
                now
            ],
        )?;
        Ok(id)
    }

    /// 最近 N 条事实（**正序**返回：旧 → 新，便于直接拼块）。
    pub fn recent_tool_facts(
        &self,
        convo_id: &str,
        limit: i64,
    ) -> Result<Vec<ToolFact>, NtBotError> {
        let limit = limit.clamp(1, 50);
        let mut stmt = self.conn.prepare(
            "SELECT id,convo_id,seq,tool,ok,excerpt,created_at FROM convo_tool_facts
             WHERE convo_id=?1 ORDER BY seq DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![convo_id, limit], |r| {
            Ok(ToolFact {
                id: r.get(0)?,
                convo_id: r.get(1)?,
                seq: r.get(2)?,
                tool: r.get(3)?,
                ok: r.get::<_, i64>(4)? != 0,
                excerpt: r.get(5)?,
                created_at: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        out.reverse();
        Ok(out)
    }

    /// 删某会话的全部事实（会话删除/归档时用；无行即成功）。
    pub fn delete_tool_facts(&self, convo_id: &str) -> Result<usize, NtBotError> {
        Ok(self.conn.execute(
            "DELETE FROM convo_tool_facts WHERE convo_id=?1",
            params![convo_id],
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_with_convo(tag: &str) -> (NeobotStore, String) {
        let store = NeobotStore::open(":memory:").expect("open");
        let cid = store
            .create_conversation("dm", tag, &[])
            .expect("create convo");
        (store, cid)
    }

    #[test]
    fn 工具事实按会话隔离且正序返回() {
        let (store, cid) = store_with_convo("facts");
        let other = store
            .create_conversation("dm", "other", &[])
            .expect("create other");
        store
            .record_tool_fact(&cid, "fs.read", true, "hello")
            .expect("r1");
        store
            .record_tool_fact(&cid, "shell", false, "boom")
            .expect("r2");
        store
            .record_tool_fact(&other, "fs.read", true, "not mine")
            .expect("r3");

        let rows = store.recent_tool_facts(&cid, 10).expect("read");
        assert_eq!(rows.len(), 2, "只取本会话：{rows:?}");
        assert_eq!(rows[0].seq, 1, "正序（旧→新）：{rows:?}");
        assert_eq!(rows[0].tool, "fs.read");
        assert!(rows[0].ok);
        assert!(!rows[1].ok, "失败也是事实：{rows:?}");
    }

    #[test]
    fn 摘要入库前脱敏且截断() {
        let (store, cid) = store_with_convo("redact");
        let long = format!("sk-{} tail", "A".repeat(64));
        store
            .record_tool_fact(&cid, "shell", true, &long)
            .expect("record");
        let rows = store.recent_tool_facts(&cid, 1).expect("read");
        let excerpt = &rows[0].excerpt;
        assert!(!excerpt.contains("sk-AAAA"), "密钥不得落库：{excerpt}");
        assert!(excerpt.len() <= TOOL_FACT_EXCERPT_MAX + 8, "摘要有界：{excerpt}");
    }

    #[test]
    fn 不存在的会话拒记() {
        let store = NeobotStore::open(":memory:").expect("open");
        assert!(
            store
                .record_tool_fact("no-such-convo", "fs.read", true, "x")
                .is_err(),
            "孤儿行不得落库"
        );
    }
}
