//! 对话期外部观测入账（2026-10-20）—— web 工具结果 → 知识库 → 意识树土壤。
//!
//! **修的是断链**：MCP `web_search` / `web_fetch` / `web_act` 的成功结果此前只
//! 回给模型，KB 与自循环完全看不见（tool_dispatch 零落库）。本模块把每次成功
//! 调用的**摘要**写成一条 `NodeType::Source` 节点，复用既有通道（无新树字段、
//! 无快照 schema 变更）：
//!
//! ```text
//! web 工具成功 → ingest() → nodes(+fts) 新增 Source 节点
//!   → 下一 tick: kb.stats().total_nodes → tree.soil.kb_node_count
//!   → DataFoundation::data_nourishment_factor
//!   → 果实 quality（base_quality * data_nourishment）
//! ```
//!
//! 量级诚实：`data_nourishment_factor` 里 KB 项为 `(kb_node_count / 1000).min(0.5)`，
//! 单次观测 ≈ +0.001 —— 本接线的价值是「对话研究不再对自循环不可见」，不是
//! 即时增幅；显著效果需观测累积。
//!
//! ## 为什么用原生连接而不是 `KnowledgeBase::write_memory_entry`
//!
//! daemon 长期持有 KB 的跨进程 flock 时，`lock_before_write` 会在有界重试后
//! 返回 `KB exclusive lock unavailable`，`write_memory_entry` 直接放弃 ⇒ 观测
//! **静默丢失**。CORE 快照落盘走的是同一「原生连接 + WAL busy_timeout」先例
//! （`consciousness_core/kb_persistence.rs::open_kb`），跨进程并发由 SQLite 自身
//! 的文件锁串行化。故本模块对齐该先例：只落主库 `nodes`（+FTS），不走
//! SVAF/GraphRAG/版本链 —— 观测节点是证据存根，不是知识提炼产物。
//!
//! 边界：
//! - 只存摘要（≤ [`MAX_OBSERVATION_CHARS`] 字符，按 char 截断，CJK 不切半）。
//! - 去重由 `insert_or_get_node` 保证：URL 优先，否则 `(title, type)` 复用。
//! - 失败不阻断工具返回；诊断写 stderr（MCP stdout 只出协议帧）。
//! - 延迟：`busy_timeout` 5s 是**上限**（WAL 提交通常毫秒级，只在极端争用下逼近）。
//! - 路径与 `KnowledgeBase::open(None)` 同源（[`default_db_path`]），尊重
//!   `NEOTRIX_HOME` profile 隔离。

use std::time::Duration;

use crate::l0_substrate::nt_core_kb_primitives::schema_initialize;
use crate::l4_emotion::nt_memory::nt_memory_kb::kb_core::default_db_path;
use crate::l4_emotion::nt_memory::nt_memory_kb::{nt_memory_store, NodeType};

/// 单次观测入账的最大字符数（超出截断）。
pub const MAX_OBSERVATION_CHARS: usize = 4096;

/// 标题里 subject 的最大字符数。
pub const MAX_SUBJECT_CHARS: usize = 96;

/// KB `domain` 标记 —— 可据此筛出「对话期 web 观测」。
pub const OBSERVATION_DOMAIN: &str = "nt_mcp_web";

/// 构造入账标题（纯函数；`web:<kind>:<subject>`）。
pub fn observation_title(kind: &str, subject: &str) -> String {
    let subj: String = subject.chars().take(MAX_SUBJECT_CHARS).collect();
    format!("web:{kind}:{subj}")
}

/// 截断正文（纯函数，按字符而非字节 —— CJK 不切半）。
pub fn observation_snippet(text: &str) -> String {
    text.chars().take(MAX_OBSERVATION_CHARS).collect()
}

/// 写入一条观测到指定连接（测试注入点；生产走 [`ingest`]）。
pub fn ingest_into(
    conn: &rusqlite::Connection,
    kind: &str,
    subject: &str,
    url: Option<&str>,
    text: &str,
) -> Result<String, String> {
    let title = observation_title(kind, subject);
    let snippet = observation_snippet(text);
    nt_memory_store::insert_or_get_node(
        conn,
        &title,
        NodeType::Source,
        Some(&snippet),
        url,
        Some(OBSERVATION_DOMAIN),
    )
    .map_err(|e| format!("insert_or_get_node: {e}"))
}

/// 生产入口：打开默认 KB（profile 感知）并写入。
pub fn ingest(kind: &str, subject: &str, url: Option<&str>, text: &str) -> Result<String, String> {
    let conn = open_default_conn()?;
    ingest_into(&conn, kind, subject, url, text)
}

/// 打开默认 KB 原生连接（不持 flock；WAL + busy_timeout 处理跨进程并发）。
fn open_default_conn() -> Result<rusqlite::Connection, String> {
    let path = default_db_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("KB dir {}: {e}", parent.display()))?;
    }
    let conn = rusqlite::Connection::open(&path)
        .map_err(|e| format!("KB open {}: {e}", path.display()))?;
    conn.busy_timeout(Duration::from_secs(5))
        .map_err(|e| format!("KB busy_timeout: {e}"))?;
    schema_initialize(&conn).map_err(|e| format!("KB schema: {e}"))?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l0_substrate::nt_core_kb_primitives::count_nodes;

    fn mem_conn() -> rusqlite::Connection {
        let conn = rusqlite::Connection::open_in_memory().expect("in-memory sqlite");
        schema_initialize(&conn).expect("schema");
        conn
    }

    #[test]
    fn snippet_truncates_by_chars_not_bytes() {
        let text = "知".repeat(MAX_OBSERVATION_CHARS + 10);
        let cut = observation_snippet(&text);
        assert_eq!(cut.chars().count(), MAX_OBSERVATION_CHARS);
        assert!(text.starts_with(&cut), "截断必须是前缀，不能切半字符");
    }

    #[test]
    fn short_snippet_is_kept_verbatim() {
        assert_eq!(observation_snippet("short text"), "short text");
    }

    #[test]
    fn title_caps_subject_len() {
        let subject = "q".repeat(MAX_SUBJECT_CHARS + 20);
        let title = observation_title("search", &subject);
        let prefix = "web:search:".chars().count();
        assert_eq!(title.chars().count(), prefix + MAX_SUBJECT_CHARS);
        assert!(title.starts_with("web:search:"));
    }

    #[test]
    fn ingest_writes_source_node_and_dedups_repeat() {
        let conn = mem_conn();
        let before = count_nodes(&conn).expect("count");

        let id1 = ingest_into(&conn, "search", "rust iit", None, "结果文本").expect("ingest");
        let mid = count_nodes(&conn).expect("count");
        assert_eq!(mid, before + 1, "首写应 +1 节点");

        let id2 = ingest_into(&conn, "search", "rust iit", None, "结果文本").expect("重复 ingest");
        assert_eq!(id1, id2, "同标题复用节点 id");
        assert_eq!(count_nodes(&conn).expect("count"), mid, "重复调用不再增点");
    }

    #[test]
    fn ingest_marks_domain_and_url() {
        let conn = mem_conn();
        let url = "https://example.com";
        ingest_into(&conn, "fetch", url, Some(url), "hello").expect("ingest");
        let (domain, stored_url): (String, String) = conn
            .query_row(
                "SELECT domain, url FROM nodes WHERE title = ?1",
                [observation_title("fetch", url)],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .expect("节点必须存在");
        assert_eq!(domain, OBSERVATION_DOMAIN);
        assert_eq!(stored_url, url);
    }
}
