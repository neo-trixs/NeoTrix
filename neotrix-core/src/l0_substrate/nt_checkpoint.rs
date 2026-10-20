//! 检查点库 — 每次工具调用的 before/after 树 + 分支头 CAS（layerfs 1.0.0 熔炼）。
//!
//! 取的是上游的三条机制，不取它的实现形态：
//! 1. 内容寻址 + 不可变对象：对象按 SHA-256 命名，写入后只读，读时重新校验字节；
//! 2. Commit 对 Branch 头做 compare-and-swap：头被别人动过 ⇒ 拒绝（不是合并）；
//! 3. 每步一个检查点：可回到任意一步之前的文件状态。
//!
//! 与上游的差异（诚实边界，不要当成同一件东西）：
//! - 上游 Commit 是**整树快照**；我方是「本 turn 触碰路径」的**增量集**，
//!   所以一个检查点存 before / after 两棵树（path -> hash），不是整仓树。
//! - 上游 Store 用 `journal_mode=MEMORY` / `synchronous=OFF`（README 明说
//!   没有崩溃与掉电持久性）；我方用 WAL + FULL —— 检查点是丢不起的证据。
//! - 没有 FUSE、没有 daemon、没有 CDC / 打包压缩。macOS 上不引入 FUSE。
//!
//! 落盘布局：
//! ```text
//! ~/.neotrix/checkpoints.db         元数据（checkpoints / branches / cas_objects）
//! ~/.neotrix/cas/objects/ab/<rest>  对象字节（完整 SHA-256 的 hex）
//! ```

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};

use crate::l0_substrate::nt_cas::hash_bytes;

/// 单对象上限。超过就不进检查点（避免把大二进制灌进历史）。
pub const MAX_OBJECT_BYTES: u64 = 2 * 1024 * 1024;

/// 一棵树：相对路径 -> 内容哈希（None = 该路径在此树中不存在）。
pub type Tree = BTreeMap<String, Option<String>>;

/// 检查点库错误。生产代码不 panic，全部经 `?` 传播。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckpointError {
    Io(String),
    Db(String),
    NotFound(String),
    /// 分支头与预期不符（上游的 `Conflict`）。
    Conflict {
        expected: Option<String>,
        actual: Option<String>,
    },
    /// 读回字节与 ObjectId 不符（上游的 authenticated read）。
    Tampered(String),
    /// 路径是绝对路径 / 含 `..` / 空串。
    UnsafePath(String),
    StoreUnavailable,
}

impl std::fmt::Display for CheckpointError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "checkpoint io: {e}"),
            Self::Db(e) => write!(f, "checkpoint db: {e}"),
            Self::NotFound(id) => write!(f, "checkpoint not found: {id}"),
            Self::Conflict { expected, actual } => write!(
                f,
                "branch head conflict: expected {:?}, actual {:?}",
                expected, actual
            ),
            Self::Tampered(hash) => write!(f, "object bytes do not authenticate: {hash}"),
            Self::UnsafePath(p) => write!(f, "unsafe checkpoint path: {p}"),
            Self::StoreUnavailable => write!(f, "checkpoint store unavailable"),
        }
    }
}

impl std::error::Error for CheckpointError {}

impl From<std::io::Error> for CheckpointError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

impl From<rusqlite::Error> for CheckpointError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Db(e.to_string())
    }
}

/// 一条检查点记录（元数据）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointRecord {
    pub id: String,
    pub branch: String,
    pub parent: Option<String>,
    pub before_tree: String,
    pub after_tree: String,
    pub label: String,
    pub cwd: String,
    pub created_at_ms: i64,
}

/// 恢复报告。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RestoreReport {
    pub checkpoint: String,
    pub restored: Vec<String>,
    pub deleted: Vec<String>,
    /// 当前内容与检查点记录的 after 不一致，拒绝覆盖（可能是别窗的新改动）。
    pub skipped_changed: Vec<String>,
    pub skipped_unsafe: Vec<String>,
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS cas_objects (
    hash      TEXT PRIMARY KEY,
    size      INTEGER NOT NULL,
    ref_count INTEGER NOT NULL DEFAULT 1
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS checkpoints (
    id          TEXT PRIMARY KEY,
    branch      TEXT NOT NULL,
    parent      TEXT,
    before_tree TEXT NOT NULL,
    after_tree  TEXT NOT NULL,
    label       TEXT NOT NULL,
    cwd         TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS idx_checkpoints_branch_time
    ON checkpoints(branch, created_at_ms DESC);
CREATE INDEX IF NOT EXISTS idx_checkpoints_cwd_time
    ON checkpoints(cwd, created_at_ms DESC);
CREATE TABLE IF NOT EXISTS branches (
    name TEXT PRIMARY KEY,
    head TEXT NOT NULL
) WITHOUT ROWID;
"#;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 对象文件相对路径：`objects/ab/<rest>`（同 git loose object 的分片方式）。
fn object_rel_path(hash: &str) -> PathBuf {
    let (head, tail) = hash.split_at(hash.len().min(2));
    PathBuf::from("objects").join(head).join(tail)
}

/// 把相对路径安全地拼到 base 下。拒绝绝对路径、`..`、空路径。
fn safe_join(base: &Path, rel: &str) -> Result<PathBuf, CheckpointError> {
    if rel.is_empty() {
        return Err(CheckpointError::UnsafePath(rel.to_string()));
    }
    let candidate = Path::new(rel);
    if candidate.is_absolute() {
        return Err(CheckpointError::UnsafePath(rel.to_string()));
    }
    for component in candidate.components() {
        match component {
            Component::Normal(_) => {}
            Component::CurDir => {}
            _ => return Err(CheckpointError::UnsafePath(rel.to_string())),
        }
    }
    Ok(base.join(candidate))
}

/// 规范化树序列化：`BTreeMap` 保证键序稳定 ⇒ 同一棵树永远同一字节、同一 ObjectId。
fn canonical_tree_bytes(tree: &Tree) -> Result<Vec<u8>, CheckpointError> {
    serde_json::to_vec(tree).map_err(|e| CheckpointError::Io(format!("serialize tree: {e}")))
}

/// 持久化检查点库。
#[derive(Debug)]
pub struct CheckpointStore {
    conn: Connection,
    cas_root: PathBuf,
}

impl CheckpointStore {
    /// 打开（或创建）一个检查点库。
    pub fn open(db_path: &Path, cas_root: &Path) -> Result<Self, CheckpointError> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::create_dir_all(cas_root.join("objects"))?;
        let conn = Connection::open(db_path)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        let _ = conn.pragma_update(None, "synchronous", "FULL");
        conn.execute_batch(SCHEMA)?;
        Ok(Self {
            conn,
            cas_root: cas_root.to_path_buf(),
        })
    }

    /// 默认位置：`~/.neotrix/checkpoints.db` + `~/.neotrix/cas`（与 KB 同根）。
    pub fn open_default() -> Result<Self, CheckpointError> {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let base = PathBuf::from(home).join(".neotrix");
        Self::open(&base.join("checkpoints.db"), &base.join("cas"))
    }

    pub fn cas_root(&self) -> &Path {
        &self.cas_root
    }

    pub fn put(&self, bytes: &[u8]) -> Result<crate::l0_substrate::nt_cas::ContentHash, CheckpointError> {
        let hash = hash_bytes(bytes);
        let path = self.cas_root.join(object_rel_path(&hash.0));
        if !path.exists() {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
            std::fs::write(&tmp, bytes)?;
            std::fs::rename(&tmp, &path)?;
        }
        self.conn.execute(
            "INSERT INTO cas_objects(hash, size, ref_count) VALUES (?1, ?2, 1)
             ON CONFLICT(hash) DO UPDATE SET ref_count = ref_count + 1",
            params![hash.0, bytes.len() as i64],
        )?;
        Ok(hash)
    }

    pub fn read(&self, hash: &str) -> Result<Option<Vec<u8>>, CheckpointError> {
        let path = self.cas_root.join(object_rel_path(hash));
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(CheckpointError::Io(e.to_string())),
        };
        if hash_bytes(&bytes).0 != hash {
            return Err(CheckpointError::Tampered(hash.to_string()));
        }
        Ok(Some(bytes))
    }

    pub fn has(&self, hash: &str) -> bool {
        self.cas_root.join(object_rel_path(hash)).exists()
    }

    pub fn head(&self, branch: &str) -> Result<Option<String>, CheckpointError> {
        Ok(self
            .conn
            .query_row(
                "SELECT head FROM branches WHERE name = ?1",
                params![branch],
                |row| row.get::<_, String>(0),
            )
            .optional()?)
    }

    pub fn commit(
        &self,
        branch: &str,
        expected_head: Option<&str>,
        before: &Tree,
        after: &Tree,
        label: &str,
        cwd: &Path,
    ) -> Result<String, CheckpointError> {
        let before_hash = self.put(&canonical_tree_bytes(before)?)?.0;
        let after_hash = self.put(&canonical_tree_bytes(after)?)?.0;
        let current = self.head(branch)?;
        if current.as_deref() != expected_head {
            return Err(CheckpointError::Conflict {
                expected: expected_head.map(|s| s.to_string()),
                actual: current,
            });
        }
        let id = format!("cp-{}", uuid::Uuid::new_v4());
        let cwd = cwd.to_string_lossy().to_string();
        let created = now_ms();
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO checkpoints(id, branch, parent, before_tree, after_tree, label, cwd, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![id, branch, expected_head, before_hash, after_hash, label, cwd, created],
        )?;
        let advanced = match expected_head {
            Some(expected) => tx.execute(
                "UPDATE branches SET head = ?1 WHERE name = ?2 AND head = ?3",
                params![id, branch, expected],
            )?,
            None => tx.execute(
                "INSERT INTO branches(name, head) VALUES (?1, ?2) ON CONFLICT(name) DO NOTHING",
                params![branch, id],
            )?,
        };
        if advanced == 0 {
            let actual = self.head(branch)?;
            drop(tx);
            return Err(CheckpointError::Conflict {
                expected: expected_head.map(|s| s.to_string()),
                actual,
            });
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn get(&self, id: &str) -> Result<Option<CheckpointRecord>, CheckpointError> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, branch, parent, before_tree, after_tree, label, cwd, created_at_ms
                 FROM checkpoints WHERE id = ?1",
                params![id],
                row_to_record,
            )
            .optional()?)
    }

    pub fn latest(
        &self,
        branch: Option<&str>,
        cwd: Option<&Path>,
    ) -> Result<Option<CheckpointRecord>, CheckpointError> {
        let cwd_s = cwd.map(|p| p.to_string_lossy().to_string());
        let sql = match (branch.is_some(), cwd_s.is_some()) {
            (true, true) => {
                "SELECT id, branch, parent, before_tree, after_tree, label, cwd, created_at_ms
                 FROM checkpoints WHERE branch = ?1 AND cwd = ?2
                 ORDER BY created_at_ms DESC LIMIT 1"
            }
            (true, false) => {
                "SELECT id, branch, parent, before_tree, after_tree, label, cwd, created_at_ms
                 FROM checkpoints WHERE branch = ?1
                 ORDER BY created_at_ms DESC LIMIT 1"
            }
            (false, true) => {
                "SELECT id, branch, parent, before_tree, after_tree, label, cwd, created_at_ms
                 FROM checkpoints WHERE cwd = ?1
                 ORDER BY created_at_ms DESC LIMIT 1"
            }
            (false, false) => {
                "SELECT id, branch, parent, before_tree, after_tree, label, cwd, created_at_ms
                 FROM checkpoints ORDER BY created_at_ms DESC LIMIT 1"
            }
        };
        let mut stmt = self.conn.prepare(sql)?;
        let record = match (branch, cwd_s.as_deref()) {
            (Some(b), Some(c)) => stmt.query_row(params![b, c], row_to_record).optional()?,
            (Some(b), None) => stmt.query_row(params![b], row_to_record).optional()?,
            (None, Some(c)) => stmt.query_row(params![c], row_to_record).optional()?,
            (None, None) => stmt.query_row([], row_to_record).optional()?,
        };
        Ok(record)
    }

    pub fn recent(&self, cwd: Option<&Path>, limit: usize) -> Result<Vec<CheckpointRecord>, CheckpointError> {
        let limit = limit.clamp(1, 200) as i64;
        let mut out = Vec::new();
        match cwd {
            Some(dir) => {
                let mut stmt = self.conn.prepare(
                    "SELECT id, branch, parent, before_tree, after_tree, label, cwd, created_at_ms
                     FROM checkpoints WHERE cwd = ?1
                     ORDER BY created_at_ms DESC LIMIT ?2",
                )?;
                let rows = stmt.query_map(params![dir.to_string_lossy(), limit], row_to_record)?;
                for row in rows {
                    out.push(row?);
                }
            }
            None => {
                let mut stmt = self.conn.prepare(
                    "SELECT id, branch, parent, before_tree, after_tree, label, cwd, created_at_ms
                     FROM checkpoints ORDER BY created_at_ms DESC LIMIT ?1",
                )?;
                let rows = stmt.query_map(params![limit], row_to_record)?;
                for row in rows {
                    out.push(row?);
                }
            }
        }
        Ok(out)
    }

    pub fn load_tree(&self, hash: &str) -> Result<Tree, CheckpointError> {
        let bytes = self
            .read(hash)?
            .ok_or_else(|| CheckpointError::NotFound(hash.to_string()))?;
        serde_json::from_slice(&bytes).map_err(|e| CheckpointError::Io(format!("parse tree: {e}")))
    }

    pub fn restore(&self, checkpoint_id: &str) -> Result<RestoreReport, CheckpointError> {
        let rec = self
            .get(checkpoint_id)?
            .ok_or_else(|| CheckpointError::NotFound(checkpoint_id.to_string()))?;
        let before = self.load_tree(&rec.before_tree)?;
        let after = self.load_tree(&rec.after_tree)?;
        let base = PathBuf::from(&rec.cwd);
        self.restore_tree(&base, &before, Some((&after, checkpoint_id)))
    }

    pub fn restore_tree(
        &self,
        base: &Path,
        tree: &Tree,
        guard: Option<(&Tree, &str)>,
    ) -> Result<RestoreReport, CheckpointError> {
        let mut report = RestoreReport {
            checkpoint: guard.map(|(_, id)| id.to_string()).unwrap_or_default(),
            ..RestoreReport::default()
        };
        for (rel, before_hash) in tree {
            let path = match safe_join(base, rel) {
                Ok(p) => p,
                Err(_) => {
                    report.skipped_unsafe.push(rel.clone());
                    continue;
                }
            };
            if let Some((after, _)) = guard {
                let current_hash = std::fs::read(&path).ok().map(|b| hash_bytes(&b).0);
                if current_hash != after.get(rel).cloned().flatten() {
                    report.skipped_changed.push(rel.clone());
                    continue;
                }
            }
            match before_hash {
                Some(hash) => {
                    let bytes = self
                        .read(hash)?
                        .ok_or_else(|| CheckpointError::NotFound(hash.clone()))?;
                    neotrix_types::core::fs_util::atomic_write(&path, &bytes)
                        .map_err(CheckpointError::Io)?;
                    report.restored.push(rel.clone());
                }
                None => {
                    match std::fs::remove_file(&path) {
                        Ok(()) => report.deleted.push(rel.clone()),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                        Err(e) => return Err(CheckpointError::Io(e.to_string())),
                    }
                }
            }
        }
        Ok(report)
    }

    pub fn stats(&self) -> Result<(i64, i64, i64), CheckpointError> {
        let (objects, physical, refs) = self.conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(size),0), COALESCE(SUM(ref_count),0) FROM cas_objects",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )?;
        Ok((objects, physical, refs))
    }
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<CheckpointRecord> {
    Ok(CheckpointRecord {
        id: row.get(0)?,
        branch: row.get(1)?,
        parent: row.get(2)?,
        before_tree: row.get(3)?,
        after_tree: row.get(4)?,
        label: row.get(5)?,
        cwd: row.get(6)?,
        created_at_ms: row.get(7)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempStore {
        dir: PathBuf,
        store: CheckpointStore,
    }

    impl TempStore {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("nt-cp-test-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).expect("temp dir");
            let store = CheckpointStore::open(&dir.join("checkpoints.db"), &dir.join("cas"))
                .expect("open store");
            Self { dir, store }
        }
    }

    impl Drop for TempStore {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn tree(entries: &[(&str, Option<&str>)]) -> Tree {
        entries
            .iter()
            .map(|(k, v)| (k.to_string(), v.map(|s| s.to_string())))
            .collect()
    }

    #[test]
    fn put_dedups_and_reads_back() {
        let t = TempStore::new();
        let h1 = t.store.put(b"hello").expect("put");
        let h2 = t.store.put(b"hello").expect("put");
        assert_eq!(h1, h2);
        assert_eq!(t.store.read(&h1.0).expect("read"), Some(b"hello".to_vec()));
        let (objects, physical, refs) = t.store.stats().expect("stats");
        assert_eq!((objects, physical, refs), (1, 5, 2));
    }

    #[test]
    fn tampered_object_is_rejected() {
        let t = TempStore::new();
        let h = t.store.put(b"hello").expect("put");
        let path = t.store.cas_root().join(object_rel_path(&h.0));
        std::fs::write(&path, b"tampered").expect("write");
        assert_eq!(
            t.store.read(&h.0),
            Err(CheckpointError::Tampered(h.0.clone()))
        );
    }

    #[test]
    fn commit_advances_head_and_enforces_cas() {
        let t = TempStore::new();
        let before = tree(&[("a.txt", None)]);
        let after = tree(&[("a.txt", Some("h1"))]);
        let id = t
            .store
            .commit("main", None, &before, &after, "t1", &t.dir)
            .expect("commit");
        assert_eq!(t.store.head("main").expect("head"), Some(id.clone()));
        let again = t.store.commit(
            "main",
            Some("someone-else"),
            &before,
            &after,
            "t2",
            &t.dir,
        );
        assert!(matches!(again, Err(CheckpointError::Conflict { .. })));
        assert_eq!(t.store.head("main").expect("head"), Some(id));
    }

    #[test]
    fn restore_writes_before_images_and_deletes_new_files() {
        let t = TempStore::new();
        let cwd = t.dir.join("work");
        std::fs::create_dir_all(&cwd).expect("cwd");
        std::fs::write(cwd.join("a.txt"), b"v2").expect("write a");
        std::fs::write(cwd.join("new.txt"), b"new").expect("write new");
        let old = t.store.put(b"v1").expect("put old");
        let new = t.store.put(b"v2").expect("put new");
        let new_file = t.store.put(b"new").expect("put new file");
        let before = tree(&[("a.txt", Some(&old.0)), ("new.txt", None)]);
        let after = tree(&[("a.txt", Some(&new.0)), ("new.txt", Some(&new_file.0))]);
        let id = t
            .store
            .commit("main", None, &before, &after, "t1", &cwd)
            .expect("commit");
        let report = t.store.restore(&id).expect("restore");
        assert_eq!(report.restored, vec!["a.txt".to_string()]);
        assert_eq!(report.deleted, vec!["new.txt".to_string()]);
        assert_eq!(std::fs::read(cwd.join("a.txt")).expect("read"), b"v1");
        assert!(!cwd.join("new.txt").exists());
    }

    #[test]
    fn restore_skips_when_current_no_longer_matches_after() {
        let t = TempStore::new();
        let cwd = t.dir.join("work");
        std::fs::create_dir_all(&cwd).expect("cwd");
        std::fs::write(cwd.join("a.txt"), b"someone-else").expect("write");
        let old = t.store.put(b"v1").expect("put old");
        let new = t.store.put(b"v2").expect("put new");
        let before = tree(&[("a.txt", Some(&old.0))]);
        let after = tree(&[("a.txt", Some(&new.0))]);
        let id = t
            .store
            .commit("main", None, &before, &after, "t1", &cwd)
            .expect("commit");
        let report = t.store.restore(&id).expect("restore");
        assert_eq!(report.skipped_changed, vec!["a.txt".to_string()]);
        assert_eq!(
            std::fs::read(cwd.join("a.txt")).expect("read"),
            b"someone-else"
        );
    }

    #[test]
    fn unsafe_paths_are_refused() {
        assert!(safe_join(Path::new("/tmp"), "../etc/passwd").is_err());
        assert!(safe_join(Path::new("/tmp"), "/etc/passwd").is_err());
        assert!(safe_join(Path::new("/tmp"), "").is_err());
        assert!(safe_join(Path::new("/tmp"), "a/b.txt").is_ok());
    }
}
