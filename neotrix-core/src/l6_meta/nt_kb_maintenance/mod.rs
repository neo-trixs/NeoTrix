//! # KB 维护钩子 (KB maintenance hook)
//!
//! 幂等、fail-open 的 KB 清理与 decay 接入。五步：
//! 1. 标记空内容节点（content 为空 → archived，保留 edges 引用，可回滚）
//! 2. 修复断边（删除 edges 中 source/target 不存在的行）
//! 3. URL 去重标记（同一 url 保留 updated_at 最新者，其余 archived，不合并内容）
//! 4. decay 归档（按 access_count boosted retention，低于阈值 → archived；pinned 节点豁免）
//! 5. 嵌入清理（删除指向不存在节点或 archived 节点的 embeddings）
//!
//! 每步独立事务，失败跳过记入 `errors`，不中断后续步骤（fail-open）。
//! `dry_run=true` 时只统计不写入，供预检。
//!
//! 零新建依赖：复用 `decay_forgetting::pruner::{compute_retention, DecayPruneConfig}`，
//! 与 `pruner.rs` 的 `MAX_BOOSTED_ACCESS=255` 钳同源，防无界增长。

#![forbid(unsafe_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use log::warn;
use rusqlite::params;
use rusqlite::Connection;
use serde::Deserialize;

use crate::l4_emotion::nt_memory::decay_forgetting::pruner::{compute_retention, DecayPruneConfig};

/// 维护配置。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaintenanceConfig {
    /// decay 阈值，低于此分数者归档（默认 0.1，与 pruner 一致）。
    pub min_retention: f64,
    /// 半衰期（小时，默认 168h = 7 天）。
    pub half_life_hours: f64,
    /// 只统计不写入（用于预检）。
    pub dry_run: bool,
}

impl Default for MaintenanceConfig {
    fn default() -> Self {
        Self {
            min_retention: 0.1,
            half_life_hours: 168.0,
            dry_run: false,
        }
    }
}

/// 维护触发判据（纯函数，可单测）：自上次运行已过 `ticks_elapsed` 个心跳 tick，
/// 当且仅当周期已配置（`every_ticks > 0`）且周期到达时返回 true。
/// `every_ticks == 0`＝未配置＝永不触发（默认关闭，零行为变更）。
pub fn maintenance_due(ticks_elapsed: u64, every_ticks: u64) -> bool {
    every_ticks > 0 && ticks_elapsed >= every_ticks
}

/// 节点 metadata 中的 pinned 标记（解构后）。
#[derive(Debug, Clone, Default, Deserialize)]
struct NodeMeta {
    pinned: bool,
}

/// 维护报告。
#[derive(Debug, Clone, Default)]
pub struct MaintenanceReport {
    /// 因空内容被归档的节点数。
    pub archived_empty_nodes: usize,
    /// 删除的断边数。
    pub fixed_broken_edges: usize,
    /// 因 URL 重复被归档的节点数。
    pub deduped_urls: usize,
    /// 因 decay 过期被归档的节点数。
    pub archived_decay_nodes: usize,
    /// 删除的嵌入向量数。
    pub pruned_embeddings: usize,
    /// 各步骤失败记录（fail-open，不中断后续步骤）。
    pub errors: Vec<String>,
}

impl MaintenanceReport {
    pub fn total_changes(&self) -> usize {
        self.archived_empty_nodes
            + self.fixed_broken_edges
            + self.deduped_urls
            + self.archived_decay_nodes
            + self.pruned_embeddings
    }

    pub fn is_clean(&self) -> bool {
        self.errors.is_empty() && self.total_changes() == 0
    }
}

/// 当前秒级时间戳。
fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

/// 确保 `nodes` 表有 `status` 列（归档标记）。
/// 缺失列时尝试 `ALTER TABLE ADD COLUMN`；失败则返回 false，归档步骤将跳过并 WARN。
fn ensure_status_column(conn: &mut Connection) -> bool {
    match conn.execute_batch("ALTER TABLE nodes ADD COLUMN status TEXT DEFAULT 'active'") {
        Ok(()) => true,
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("duplicate column") {
                return true;
            }
            warn!("[kb_maintenance] 无法为 nodes 添加 status 列（{msg}），归档步骤将跳过");
            false
        }
    }
}

/// 只读检测 `nodes.status` 列是否存在（dry_run 用：PRAGMA 不写盘）。
fn has_status_column(conn: &Connection) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare("PRAGMA table_info(nodes)")?;
    let cols = stmt.query_map([], |r| r.get::<_, String>(1))?;
    for c in cols {
        if c? == "status" {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 执行 KB 维护（五步幂等，fail-open）。
pub fn run_maintenance(conn: &mut Connection, config: &MaintenanceConfig) -> MaintenanceReport {
    let mut report = MaintenanceReport::default();

    // 第 0 步：确保 status 列。dry_run 下只读检测（ALTER 是写操作，预检不得改 schema）。
    let has_status = if config.dry_run {
        has_status_column(conn).unwrap_or(false)
    } else {
        ensure_status_column(conn)
    };

    // 第 1 步：空内容节点归档。
    if let Err(e) = step_archive_empty_content(conn, config, &mut report, has_status) {
        report.errors.push(format!("空内容节点归档失败: {e}"));
    }

    // 第 2 步：断边修复。
    if let Err(e) = step_fix_broken_edges(conn, config, &mut report) {
        report.errors.push(format!("断边修复失败: {e}"));
    }

    // 第 3 步：URL 去重标记。
    if let Err(e) = step_dedup_urls(conn, config, &mut report, has_status) {
        report.errors.push(format!("URL 去重失败: {e}"));
    }

    // 第 4 步：decay 归档。
    if let Err(e) = step_decay_archive(conn, config, &mut report, has_status) {
        report.errors.push(format!("decay 归档失败: {e}"));
    }

    // 第 5 步：嵌入清理。
    if let Err(e) = step_prune_embeddings(conn, config, &mut report, has_status) {
        report.errors.push(format!("嵌入清理失败: {e}"));
    }

    report
}

// ── 第 1 步：空内容节点归档 ───────────────────────────────────────────

fn step_archive_empty_content(
    conn: &mut Connection,
    config: &MaintenanceConfig,
    report: &mut MaintenanceReport,
    has_status: bool,
) -> rusqlite::Result<()> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM nodes WHERE content IS NULL OR content = ''",
        [],
        |r| r.get(0),
    )?;
    report.archived_empty_nodes = count as usize;

    if config.dry_run || !has_status || count == 0 {
        return Ok(());
    }

    let tx = conn.transaction()?;
    let affected = tx.execute(
        "UPDATE nodes SET status='archived', updated_at=?1
           WHERE (content IS NULL OR content = '')
             AND (status IS NULL OR status <> 'archived')",
        params![now_secs()],
    )?;
    tx.commit()?;
    report.archived_empty_nodes = affected as usize;
    Ok(())
}

// ── 第 2 步：断边修复 ─────────────────────────────────────────────────

fn step_fix_broken_edges(
    conn: &mut Connection,
    config: &MaintenanceConfig,
    report: &mut MaintenanceReport,
) -> rusqlite::Result<()> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM edges e
           WHERE NOT EXISTS (SELECT 1 FROM nodes n WHERE n.id = e.source_id)
              OR NOT EXISTS (SELECT 1 FROM nodes n WHERE n.id = e.target_id)",
        [],
        |r| r.get(0),
    )?;
    report.fixed_broken_edges = count as usize;

    if config.dry_run || count == 0 {
        return Ok(());
    }

    let tx = conn.transaction()?;
    let affected = tx.execute(
        "DELETE FROM edges
           WHERE NOT EXISTS (SELECT 1 FROM nodes n WHERE n.id = edges.source_id)
              OR NOT EXISTS (SELECT 1 FROM nodes n WHERE n.id = edges.target_id)",
        [],
    )?;
    tx.commit()?;
    report.fixed_broken_edges = affected as usize;
    Ok(())
}

// ── 第 3 步：URL 去重标记 ─────────────────────────────────────────────

fn step_dedup_urls(
    conn: &mut Connection,
    config: &MaintenanceConfig,
    report: &mut MaintenanceReport,
    has_status: bool,
) -> rusqlite::Result<()> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM nodes n1
           WHERE url IS NOT NULL AND url <> ''
             AND EXISTS (
               SELECT 1 FROM nodes n2
               WHERE n2.url = n1.url AND n2.id <> n1.id
                 AND (n2.updated_at > n1.updated_at
                      OR (n2.updated_at = n1.updated_at AND n2.id > n1.id))
             )",
        [],
        |r| r.get(0),
    )?;
    report.deduped_urls = count as usize;

    if config.dry_run || !has_status || count == 0 {
        return Ok(());
    }

    let tx = conn.transaction()?;
    let affected = tx.execute(
        "UPDATE nodes SET status='archived', updated_at=?1
           WHERE url IS NOT NULL AND url <> ''
             AND EXISTS (
               SELECT 1 FROM nodes n2
               WHERE n2.url = nodes.url AND n2.id <> nodes.id
                 AND (n2.updated_at > nodes.updated_at
                      OR (n2.updated_at = nodes.updated_at AND n2.id > nodes.id))
             )
             AND (status IS NULL OR status <> 'archived')",
        params![now_secs()],
    )?;
    tx.commit()?;
    report.deduped_urls = affected as usize;
    Ok(())
}

// ── 第 4 步：decay 归档 ───────────────────────────────────────────────

fn step_decay_archive(
    conn: &mut Connection,
    config: &MaintenanceConfig,
    report: &mut MaintenanceReport,
    has_status: bool,
) -> rusqlite::Result<()> {
    let rows: Vec<(String, i64, u32, Option<String>)> = {
        let mut stmt = conn.prepare("SELECT id, updated_at, access_count, metadata FROM nodes")?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .filter_map(|r| r.ok())
            .collect::<Vec<_>>();
        rows
    };

    let now = now_secs() as f64;
    let decay_cfg = DecayPruneConfig {
        half_life_hours: config.half_life_hours,
        min_retention: config.min_retention,
    };

    let mut to_archive: Vec<String> = Vec::new();
    for (id, updated_at, access_count, metadata) in rows {
        // pinned 节点豁免（metadata JSON 中 pinned=true）。
        let pinned = metadata
            .as_deref()
            .and_then(|m| serde_json::from_str::<NodeMeta>(m).ok())
            .map(|m| m.pinned)
            .unwrap_or(false);
        if pinned {
            continue;
        }
        let age_hours = (now - updated_at as f64) / 3600.0;
        let retention = compute_retention(age_hours.max(0.0), access_count, &decay_cfg);
        if retention < config.min_retention {
            to_archive.push(id);
        }
    }

    report.archived_decay_nodes = to_archive.len();

    if config.dry_run || !has_status || to_archive.is_empty() {
        return Ok(());
    }

    let now = now_secs();
    let tx = conn.transaction()?;
    for id in &to_archive {
        tx.execute(
            "UPDATE nodes SET status='archived', updated_at=?1
               WHERE id=?2 AND (status IS NULL OR status <> 'archived')",
            params![now, id.as_str()],
        )?;
    }
    tx.commit()?;
    Ok(())
}

// ── 第 5 步：嵌入清理 ─────────────────────────────────────────────────

/// 只读检测表是否存在（缺表环境用：查 sqlite_master，不写盘）。
/// 真库现状（2026-10-16）：无 embeddings 表，dry_run 不得因此报噪音错误。
fn has_table(conn: &Connection, table: &str) -> bool {
    conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
        params![table],
        |r| r.get::<_, i64>(0),
    )
    .map(|n| n > 0)
    .unwrap_or(false)
}

fn step_prune_embeddings(
    conn: &mut Connection,
    config: &MaintenanceConfig,
    report: &mut MaintenanceReport,
    has_status: bool,
) -> rusqlite::Result<()> {
    // 无 embeddings 表（如真库）直接记 0 返回，不碰 sqlite_master 之外任何东西。
    if !has_table(conn, "embeddings") {
        report.pruned_embeddings = 0;
        return Ok(());
    }
    let count1: i64 = conn.query_row(
        "SELECT COUNT(*) FROM embeddings e
           WHERE NOT EXISTS (SELECT 1 FROM nodes n WHERE n.id = e.node_id)",
        [],
        |r| r.get(0),
    )?;

    let count2: i64 = if has_status {
        conn.query_row(
            "SELECT COUNT(*) FROM embeddings e
               WHERE node_id IN (SELECT id FROM nodes WHERE status = 'archived')",
            [],
            |r| r.get(0),
        )?
    } else {
        0
    };

    report.pruned_embeddings = (count1 + count2) as usize;

    if config.dry_run {
        return Ok(());
    }

    let tx = conn.transaction()?;
    tx.execute(
        "DELETE FROM embeddings
           WHERE NOT EXISTS (SELECT 1 FROM nodes n WHERE n.id = embeddings.node_id)",
        [],
    )?;
    if has_status {
        tx.execute(
            "DELETE FROM embeddings
               WHERE node_id IN (SELECT id FROM nodes WHERE status = 'archived')",
            [],
        )?;
    }
    tx.commit()?;
    Ok(())
}

// ── 单元测试 ──────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn test_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE nodes (
                id TEXT PRIMARY KEY, node_type TEXT NOT NULL, title TEXT NOT NULL,
                content TEXT, url TEXT, updated_at INTEGER NOT NULL,
                access_count INTEGER DEFAULT 0, metadata TEXT, tier TEXT NOT NULL DEFAULT 'warm'
            );
            CREATE TABLE edges (
                id TEXT PRIMARY KEY, source_id TEXT NOT NULL, target_id TEXT NOT NULL,
                relation_type TEXT NOT NULL
            );
            CREATE TABLE embeddings (
                node_id TEXT PRIMARY KEY, vector BLOB NOT NULL, dimension INTEGER NOT NULL
            );",
        )
        .unwrap();
        conn
    }

    #[test]
    fn empty_kb_is_clean() {
        let mut conn = test_conn();
        let report = run_maintenance(&mut conn, &MaintenanceConfig::default());
        assert!(report.is_clean(), "空 KB 应无变更: {:?}", report);
    }

    #[test]
    fn archives_empty_content_nodes() {
        let mut conn = test_conn();
        let now = now_secs();
        conn.execute(
            "INSERT INTO nodes (id, node_type, title, content, updated_at)
             VALUES ('n1', 'Article', 't1', '', ?1), ('n2', 'Article', 't2', '有内容', ?1)",
            params![now],
        )
        .unwrap();
        let report = run_maintenance(&mut conn, &MaintenanceConfig::default());
        assert_eq!(report.archived_empty_nodes, 1);
        assert!(report.errors.is_empty());
        let status: Option<String> = conn
            .query_row("SELECT status FROM nodes WHERE id='n1'", [], |r| r.get(0))
            .ok();
        assert_eq!(status, Some("archived".to_string()));
    }

    #[test]
    fn fixes_broken_edges() {
        let mut conn = test_conn();
        conn.execute(
            "INSERT INTO nodes (id, node_type, title, content, updated_at)
             VALUES ('n1', 'Article', 't1', 'c', 1000)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO edges (id, source_id, target_id, relation_type)
             VALUES ('e1', 'n1', 'nonexistent', 'rel')",
            [],
        )
        .unwrap();
        let report = run_maintenance(&mut conn, &MaintenanceConfig::default());
        assert_eq!(report.fixed_broken_edges, 1);
        assert!(report.errors.is_empty());
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM edges", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn dedup_urls_keeps_latest() {
        let mut conn = test_conn();
        let now = now_secs();
        conn.execute(
            "INSERT INTO nodes (id, node_type, title, content, url, updated_at)
             VALUES ('n1', 'Article', 't1', 'c1', 'http://a.com', ?1),
                    ('n2', 'Article', 't2', 'c2', 'http://a.com', ?2)",
            [now - 100, now],
        )
        .unwrap();
        let report = run_maintenance(&mut conn, &MaintenanceConfig::default());
        assert_eq!(report.deduped_urls, 1);
        let s1: Option<String> = conn
            .query_row("SELECT status FROM nodes WHERE id='n1'", [], |r| r.get(0))
            .ok();
        let s2: Option<String> = conn
            .query_row("SELECT status FROM nodes WHERE id='n2'", [], |r| r.get(0))
            .ok();
        assert_eq!(s1, Some("archived".to_string()), "旧重复 URL 应被归档");
        assert_ne!(s2, Some("archived".to_string()), "新重复 URL 应保留");
    }

    #[test]
    fn decay_archives_old_unused_but_not_hot() {
        let mut conn = test_conn();
        let now = now_secs();
        // 很老且未访问 → 归档
        conn.execute(
            "INSERT INTO nodes (id, node_type, title, content, updated_at, access_count)
             VALUES ('n1', 'Article', 't1', 'c', 1, 0)",
            [],
        )
        .unwrap();
        // 最近且高频访问（255 钳）→ retention 高，不归档
        conn.execute(
            "INSERT INTO nodes (id, node_type, title, content, updated_at, access_count)
             VALUES ('n2', 'Article', 't2', 'c', ?1, 255)",
            [&now],
        )
        .unwrap();
        let report = run_maintenance(
            &mut conn,
            &MaintenanceConfig {
                min_retention: 0.5,
                ..Default::default()
            },
        );
        let s1: Option<String> = conn
            .query_row("SELECT status FROM nodes WHERE id='n1'", [], |r| r.get(0))
            .ok();
        assert_eq!(s1, Some("archived".to_string()), "老冷节点应被 decay 归档");
        let s2: Option<String> = conn
            .query_row("SELECT status FROM nodes WHERE id='n2'", [], |r| r.get(0))
            .ok();
        assert_ne!(
            s2,
            Some("archived".to_string()),
            "高频新节点不应被 decay 归档，got {s2:?}"
        );
    }

    #[test]
    fn dry_run_does_not_write() {
        let mut conn = test_conn();
        conn.execute(
            "INSERT INTO nodes (id, node_type, title, content, updated_at)
             VALUES ('n1', 'Article', 't1', '', 1000)",
            [],
        )
        .unwrap();
        let report = run_maintenance(
            &mut conn,
            &MaintenanceConfig {
                dry_run: true,
                ..Default::default()
            },
        );
        assert_eq!(report.archived_empty_nodes, 1);
        let status: Option<String> = conn
            .query_row("SELECT status FROM nodes WHERE id='n1'", [], |r| r.get(0))
            .ok();
        assert_ne!(
            status,
            Some("archived".to_string()),
            "dry_run 不应实际写入 status"
        );
    }

    #[test]
    fn pinned_node_exempt_from_decay() {
        let mut conn = test_conn();
        let now = now_secs();
        conn.execute(
            "INSERT INTO nodes (id, node_type, title, content, updated_at, access_count, metadata)
             VALUES ('n1', 'Article', 't1', 'c', 1, 0, '{\"pinned\": true}')",
            [],
        )
        .unwrap();
        let report = run_maintenance(
            &mut conn,
            &MaintenanceConfig {
                min_retention: 0.5,
                ..Default::default()
            },
        );
        assert_eq!(report.archived_decay_nodes, 0);
        let status: Option<String> = conn
            .query_row("SELECT status FROM nodes WHERE id='n1'", [], |r| r.get(0))
            .ok();
        assert_ne!(
            status,
            Some("archived".to_string()),
            "pinned 节点不应被 decay 归档"
        );
    }

    #[test]
    fn prunes_embeddings_for_missing_nodes() {
        let mut conn = test_conn();
        conn.execute(
            "INSERT INTO embeddings (node_id, vector, dimension) VALUES ('missing', X'0102', 2)",
            [],
        )
        .unwrap();
        let report = run_maintenance(&mut conn, &MaintenanceConfig::default());
        assert_eq!(report.pruned_embeddings, 1);
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM embeddings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn maintenance_due_gating() {
        assert!(!maintenance_due(0, 0), "未配置必须永不触发");
        assert!(!maintenance_due(1_000_000, 0), "再久未配置也不触发");
        assert!(!maintenance_due(0, 60), "刚运行过不得触发");
        assert!(!maintenance_due(59, 60), "周期未到不得触发");
        assert!(maintenance_due(60, 60), "周期到达触发");
        assert!(maintenance_due(61, 60), "超周期触发（调用方负责重置计数）");
    }

    #[test]
    fn dry_run_creates_no_schema_change() {
        // dry_run 不得改 schema：无 status 列的库跑完仍无该列（此前版本会 ALTER）。
        let mut conn = test_conn();
        let report = run_maintenance(
            &mut conn,
            &MaintenanceConfig {
                dry_run: true,
                ..Default::default()
            },
        );
        assert!(report.errors.is_empty());
        assert!(!has_status_column(&conn).expect("PRAGMA 可读"));
    }

    /// 生产形 schema 快照（2026-10-16 自真库 `sqlite_master` 原样导出；
    /// 真库现状：无 status 列、无 embeddings 表。漂移时人工同步本串）。
    const PROD_SHAPE_DDL: &str = "CREATE TABLE nodes (
    id TEXT PRIMARY KEY,
    node_type TEXT NOT NULL,
    title TEXT NOT NULL,
    summary TEXT,
    content TEXT,
    url TEXT,
    domain TEXT,
    language TEXT DEFAULT 'en',
    confidence REAL DEFAULT 1.0,
    importance REAL DEFAULT 0.5,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    access_count INTEGER DEFAULT 0,
    metadata TEXT,
    data_tier TEXT NOT NULL DEFAULT 'core',
    temporal TEXT,
    supersedes TEXT,
    source_episode TEXT,
    tier TEXT NOT NULL DEFAULT 'warm'
, img_hash TEXT, recall_weight REAL DEFAULT 1.0, norm_title TEXT, parent_id TEXT, cluster_id TEXT, valid_start_time INTEGER DEFAULT 0, valid_end_time INTEGER DEFAULT 0, transaction_time INTEGER NOT NULL DEFAULT 0, depth INTEGER NOT NULL DEFAULT 0);
CREATE TABLE edges (
    id TEXT PRIMARY KEY,
    source_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    target_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    relation_type TEXT NOT NULL,
    weight REAL DEFAULT 1.0,
    description TEXT,
    created_at INTEGER NOT NULL,
    metadata TEXT,
    valid_from INTEGER DEFAULT 0,
    valid_until INTEGER DEFAULT 0,
    superseded_by TEXT
, updated_at INTEGER, valid_start_time INTEGER, valid_end_time INTEGER, transaction_time INTEGER NOT NULL DEFAULT 0);";

    #[test]
    fn daemon_path_e2e_on_file_db_with_prod_shape() {
        // daemon 路径证明：文件连接＋默认配置（dry_run=false，在内存合成库
        // 之外）。覆盖 status 列迁移＋五步＋embeddings 缺表守卫在真库形态下
        // 的互作。库落 /tmp 隔离，跑后删除；断言失败残留即调试物。
        let db = std::env::temp_dir()
            .join(format!("nt_kb_e2e_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&db);
        let mut conn = Connection::open(&db).expect("建隔离库");
        // 断边正因为"曾经关着 FK 写进去"才存在：复刻该条件，否则 ghost 边插不进。
        conn.execute_batch("PRAGMA foreign_keys=OFF").expect("关FK");
        conn.execute_batch(PROD_SHAPE_DDL).expect("建真库形态表");
        let now = now_secs();
        conn.execute(
            "INSERT INTO nodes (id,node_type,title,content,created_at,updated_at)
             VALUES ('e1','Article','te','',?1,?1)",
            [&now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO nodes (id,node_type,title,content,url,created_at,updated_at)
             VALUES ('d1','Article','t','c','https://x/y',?1,1000)",
            [&now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO nodes (id,node_type,title,content,url,created_at,updated_at)
             VALUES ('d2','Article','t','c','https://x/y',?1,?1)",
            [&now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO nodes (id,node_type,title,content,created_at,updated_at,access_count)
             VALUES ('o1','Article','t','c',1,1,0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO edges (id,source_id,target_id,relation_type,created_at)
             VALUES ('x1','o1','ghost','rel',?1)",
            [&now],
        )
        .unwrap();
        let report = run_maintenance(&mut conn, &MaintenanceConfig::default());
        assert!(report.errors.is_empty(), "daemon 路径应零错误: {:?}", report.errors);
        assert_eq!(report.archived_empty_nodes, 1);
        assert_eq!(report.fixed_broken_edges, 1);
        assert_eq!(report.deduped_urls, 1);
        assert_eq!(report.archived_decay_nodes, 1);
        assert_eq!(report.pruned_embeddings, 0);
        assert!(has_status_column(&conn).expect("迁移后 status 列应存在"));
        // 落盘持久：重开验证 e1/o1 已归档（文件库与 :memory: 语义一致）。
        drop(conn);
        let conn2 = Connection::open(&db).expect("重开隔离库");
        let n: i64 = conn2
            .query_row(
                "SELECT COUNT(*) FROM nodes WHERE status='archived'
                 AND id IN ('e1','o1')",
                [],
                |r| r.get(0),
            )
            .expect("重读归档态");
        assert_eq!(n, 2, "e1/o1 应持久归档");
        drop(conn2);
        std::fs::remove_file(&db).ok();
    }

    #[test]
    fn dry_run_without_embeddings_table_is_clean() {
        // 真库现状（2026-10-16 实测 7.27G／861k nodes）：无 embeddings 表。
        // dry_run 不得报 spurious 错误——fail-open 会吞错继续，但门噪音不可接受。
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE nodes (
                id TEXT PRIMARY KEY, node_type TEXT NOT NULL, title TEXT NOT NULL,
                content TEXT, url TEXT, updated_at INTEGER NOT NULL,
                access_count INTEGER DEFAULT 0, metadata TEXT, tier TEXT NOT NULL DEFAULT 'warm'
            );
            CREATE TABLE edges (
                id TEXT PRIMARY KEY, source_id TEXT NOT NULL, target_id TEXT NOT NULL,
                relation_type TEXT NOT NULL
            );",
        )
        .unwrap();
        let report = run_maintenance(
            &mut conn,
            &MaintenanceConfig {
                dry_run: true,
                ..Default::default()
            },
        );
        assert!(
            report.errors.is_empty(),
            "缺 embeddings 表的 dry_run 应零错误: {:?}",
            report.errors
        );
        assert_eq!(report.pruned_embeddings, 0);
    }

    #[test]
    fn fail_open_does_not_interrupt() {
        let mut conn = test_conn();
        conn.execute(
            "INSERT INTO nodes (id, node_type, title, content, updated_at)
             VALUES ('n1', 'Article', 't1', '', 1000)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO edges (id, source_id, target_id, relation_type)
             VALUES ('e1', 'n1', 'ghost', 'rel')",
            [],
        )
        .unwrap();
        let report = run_maintenance(&mut conn, &MaintenanceConfig::default());
        assert_eq!(report.archived_empty_nodes, 1);
        assert_eq!(report.fixed_broken_edges, 1);
        assert!(report.errors.is_empty());
    }
}
