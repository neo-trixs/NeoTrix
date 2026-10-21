//! kb_locks — 从 `nt_memory_kb/mod.rs` 拆分 (行为零变更).
//! `impl KnowledgeBase` 按域搬运, 原文逐行, 仅补可见性/导入。


use super::KnowledgeBase;
use super::nt_memory_commitment;
use super::shared_utils;
use fs2::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// 抢锁重试参数（2026-10-10 修 P0，见 docs/architecture/P0-kb-flock-blocks-runtime-2026-10-10.md）。
///
/// 原实现用阻塞式 `lock_exclusive()`：KB 被别的进程占锁时**永久 park**，
///    且 park 的是 **tokio worker 线程**（不是单个 task）⇒ 整个 runtime 饿死，
///    `BackgroundLoop::start()` 不返回、daemon 启动挂死、信号无法被 poll。
///    本机 KB 为全局共享 `~/.neotrix/knowledge.db`，多进程并行必然触发。
///
/// 改为 `try_lock_exclusive()` + **有界**退避重试：最坏情形阻塞 ~250ms，
/// 抢不到即返回 `Err`，由既有调用方（9 处 kb_nodes 写路径，均 `?` 传播）各自降级告警。
/// 与 KB open 路径「拿不到锁就 continue without exclusive lock」的既有语义保持一致。
const LOCK_RETRY_ATTEMPTS: u32 = 5;
const LOCK_RETRY_BACKOFF_MS: u64 = 50;

// ─────────────────────────────────────────────────────────────────────────────
// 进程级共享锁注册表（2026-10-10 修 P0 结构性根因）
//
// 问题：`file_lock_held` 是**每个 KnowledgeBase 实例各一份**的 AtomicBool，
// 而 daemon 在**一个进程内 open 了 3 次 KB**。flock 按 open-file-description
// 生效 ⇒ **同进程的这 3 个实例也互斥**：实测 1 个 `acquired exclusive file lock`、
// 2 个 `file lock busy/failed`，并让 `insert_or_get_node` 直接失败。
// 换言之 daemon 一直在和自己抢锁，跨进程只是把概率推高。
//
// 解法：同一路径**全进程只 flock 一次**，持有者计数；实例 acquire ⇒ refs+1，
// release ⇒ refs-1，末位（refs 回 0）才真正 unlock。这样同进程多实例共用一把锁，
// 既保住跨进程互斥语义，又消除进程内自相争抢。
//
// 这是对**语义**的修正而非纯重构：改动前同进程第 2/3 个实例写不进去，
// 改动后能写进去了（此前它们在静默降级）。
// ─────────────────────────────────────────────────────────────────────────────

struct LockSlot {
    file: std::fs::File,
    refs: usize,
}

fn lock_registry() -> &'static Mutex<std::collections::HashMap<PathBuf, LockSlot>> {
    static REG: OnceLock<Mutex<std::collections::HashMap<PathBuf, LockSlot>>> = OnceLock::new();
    REG.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

/// 进程级 acquire：refs 0→1 时真正 flock；否则复用既有锁。
pub(crate) fn registry_acquire(
    path: &Path,
    fallback: &std::fs::File,
) -> std::io::Result<()> {
    let mut reg = match lock_registry().lock() {
        Ok(g) => g,
        // 注册表毒化：退化为「本实例自己抢」，不因注册表问题让写路径整体失败。
        Err(_) => return try_lock_bounded(fallback),
    };
    match reg.get_mut(path) {
        Some(slot) => {
            slot.refs += 1;
            Ok(())
        }
        None => {
            try_lock_bounded(fallback)?;
            reg.insert(
                path.to_path_buf(),
                LockSlot {
                    file: fallback.try_clone()?,
                    refs: 1,
                },
            );
            Ok(())
        }
    }
}

/// 进程级 release：refs 回 0 才真正 unlock 并摘除。
pub(crate) fn registry_release(path: &Path) -> std::io::Result<()> {
    let mut reg = match lock_registry().lock() {
        Ok(g) => g,
        Err(e) => return Err(std::io::Error::other(format!("KB lock registry poisoned: {e}"))),
    };
    let drop_and_unlock = match reg.get_mut(path) {
        Some(slot) => {
            slot.refs = slot.refs.saturating_sub(1);
            slot.refs == 0
        }
        None => false,
    };
    if drop_and_unlock {
        if let Some(slot) = reg.remove(path) {
            let _ = FileExt::unlock(&slot.file);
        }
    }
    Ok(())
}

/// 非阻塞抢锁 + 有界退避（不再使用会 park 住 worker 的阻塞式 flock）。
fn try_lock_bounded(f: &std::fs::File) -> std::io::Result<()> {
    let mut blocked = false;
    for attempt in 0..LOCK_RETRY_ATTEMPTS {
        match f.try_lock_exclusive() {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                blocked = true;
                if attempt + 1 < LOCK_RETRY_ATTEMPTS {
                    std::thread::sleep(Duration::from_millis(LOCK_RETRY_BACKOFF_MS));
                }
            }
            Err(e) => return Err(e),
        }
    }
    // 只在此处告警一次：调用方会各自带上下文传播 Err，此处不重复 log 以免刷屏。
    if blocked {
        log::warn!(
            "[KB] 独占锁被其它进程占用，重试 {} 次仍失败；本次写已降级跳过（不阻塞 runtime）",
            LOCK_RETRY_ATTEMPTS
        );
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::WouldBlock,
        "KB exclusive lock unavailable after bounded retry",
    ))
}

impl KnowledgeBase {
    /// Acquire an exclusive file lock before a write operation.
    /// 使用 AtomicBool 跟踪锁状态，避免 macOS flock() 不可重入死锁。
    ///
    /// **不使用阻塞式 `lock_exclusive()`**：那会把 tokio worker 线程钉死在 flock 上，
    ///    别的进程占着 KB 锁时 daemon 启动即挂死（2026-10-10 实测栈底为 `flock`）。
    ///    改为非阻塞 `try_lock_exclusive()` + 有界退避；抢不到返回 `Err`，
    ///    由调用方降级，**绝不**在无锁状态下继续写。
    pub(crate) fn lock_before_write(&self) -> std::io::Result<()> {
        if self.file_lock_held.load(Ordering::Relaxed) {
            // 本实例已持有（flock 不可重入，跳过）
            return Ok(());
        }
        let Some(ref f) = self.db_file else {
            return Ok(());
        };

        // 走进程级注册表：同路径全进程只 flock 一次，其余实例复用（refs+1）。
        registry_acquire(&self.db_path, f)?;
        self.file_lock_held.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Release the file lock after a write operation.
    pub(crate) fn unlock_after_write(&self) -> std::io::Result<()> {
        if !self.file_lock_held.load(Ordering::Relaxed) {
            return Ok(());
        }
        self.file_lock_held.store(false, Ordering::Relaxed);
        if self.db_file.is_some() {
            // 引用计数回 0 者才真正 unlock（见文件头「进程级共享锁注册表」）。
            registry_release(&self.db_path)?;
        }
        Ok(())
    }

    // ── Embedding Commitment ──

    /// 未接线规格（2026-10-21 处置）：全仓零消费者 ⇒ 保留并登记，不删。
    pub fn store_commitment(
        &self,
        node_id: String,
        vector: &[f32],
        model_name: String,
    ) -> Result<nt_memory_commitment::EmbeddingCommitment, String> {
        let mut store = self
            .commitment_store
            .write()
            .map_err(|e| format!("Lock: {}", e))?;
        store.commit_vector(node_id, vector, model_name, "neotrix".to_string())
    }

    pub fn verify_commitment(
        &self,
        node_id: &str,
        vector: &[f32],
    ) -> Result<nt_memory_commitment::CommitmentProof, String> {
        let store = self
            .commitment_store
            .read()
            .map_err(|e| format!("Lock: {}", e))?;
        store.verify_commitment(node_id, vector)
    }

    /// 未接线规格（2026-10-21 处置）：全仓零消费者 ⇒ 保留并登记，不删。
    pub fn persist_commitments(&self) -> Result<(), String> {
        let store = self
            .commitment_store
            .read()
            .map_err(|e| format!("Lock: {}", e))?;
        shared_utils::save_kv_state(self, "commitment", "store", &*store)
    }

    /// 未接线规格（2026-10-21 处置）：全仓零消费者 ⇒ 保留并登记，不删。
    pub fn load_commitments(&self) -> Result<(), String> {
        let loaded: Option<nt_memory_commitment::EmbeddingCommitmentStore> =
            shared_utils::load_kv_state(self, "commitment", "store")?;
        if let Some(data) = loaded {
            let mut store = self
                .commitment_store
                .write()
                .map_err(|e| format!("Lock: {}", e))?;
            *store = data;
        }
        Ok(())
    }

    // ── Confidence Store ──
}

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::super::NodeType;
    use super::*;

    /// P0 回归测试（2026-10-10）：**同一进程内两个 KnowledgeBase 实例指向同一文件**，
    /// 两者都必须能写。
    ///
    /// 修复前：`file_lock_held` 是每实例一份，而 flock 按 open-file-description 生效
    /// ⇒ 两个实例互相把对方的锁抢成「busy」，第二个实例写失败
    /// （生产实测报 `File lock: KB exclusive lock unavailable`，session 节点写不进去）。
    /// 修复后：进程级注册表让两者共用同一把锁，refs 计数，末位才 unlock。
    #[test]
    fn two_instances_same_path_both_can_write() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = dir.path().join("kb_shared.db");

        let a = KnowledgeBase::open(Some(db.clone())).expect("open A");
        let b = KnowledgeBase::open(Some(db.clone())).expect("open B");

        // 关键断言：B 的写**不得**因 A 已持锁而失败。
        a.insert_or_get_node("n-a", NodeType::Concept, Some("a"), None, None)
            .expect("A must write");
        b.insert_or_get_node("n-b", NodeType::Concept, Some("b"), None, None)
            .expect("B must write even while A holds the lock");
    }

    /// 引用计数必须配平：两实例各 acquire 一次后 refs=2；释放一个仍持有；
    /// 全部释放后槽位必须摘除，否则锁泄漏（后续实例会永远认为「已有人持锁」）。
    #[test]
    fn registry_refcount_balanced_and_entry_removed() {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = dir.path().join("kb_refcount.db");

        let a = KnowledgeBase::open(Some(db.clone())).expect("open A");
        let b = KnowledgeBase::open(Some(db.clone())).expect("open B");

        a.lock_before_write().expect("A lock");
        b.lock_before_write().expect("B lock");

        {
            let reg = lock_registry().lock().expect("registry lock");
            let refs = reg.get(&db).map(|s| s.refs).unwrap_or(0);
            assert_eq!(refs, 2, "两实例应共用同一把锁（refs=2），而非互相抢成 busy");
        }

        a.unlock_after_write().expect("A unlock");
        {
            let reg = lock_registry().lock().expect("registry lock");
            assert_eq!(
                reg.get(&db).map(|s| s.refs),
                Some(1),
                "释放一个后应仍持有"
            );
        }

        b.unlock_after_write().expect("B unlock");
        {
            let reg = lock_registry().lock().expect("registry lock");
            assert!(
                !reg.contains_key(&db),
                "全部释放后槽位必须摘除，否则锁泄漏"
            );
        }
    }
}
