//! kb_locks — 从 `nt_memory_kb/mod.rs` 拆分 (行为零变更).
//! `impl KnowledgeBase` 按域搬运, 原文逐行, 仅补可见性/导入。


use super::KnowledgeBase;
use super::nt_memory_commitment;
use super::shared_utils;
use fs2::FileExt;
use std::sync::atomic::Ordering;
use std::time::Duration;

/// 抢锁重试参数（2026-10-10 修 P0，见 docs/architecture/P0-kb-flock-blocks-runtime-2026-10-10.md）。
///
/// ⛔ 原实现用阻塞式 `lock_exclusive()`：KB 被别的进程占锁时**永久 park**，
///    且 park 的是 **tokio worker 线程**（不是单个 task）⇒ 整个 runtime 饿死，
///    `BackgroundLoop::start()` 不返回、daemon 启动挂死、信号无法被 poll。
///    本机 KB 为全局共享 `~/.neotrix/knowledge.db`，多进程并行必然触发。
///
/// 改为 `try_lock_exclusive()` + **有界**退避重试：最坏情形阻塞 ~250ms，
/// 抢不到即返回 `Err`，由既有调用方（9 处 kb_nodes 写路径，均 `?` 传播）各自降级告警。
/// 与 KB open 路径「拿不到锁就 continue without exclusive lock」的既有语义保持一致。
const LOCK_RETRY_ATTEMPTS: u32 = 5;
const LOCK_RETRY_BACKOFF_MS: u64 = 50;

impl KnowledgeBase {
    /// Acquire an exclusive file lock before a write operation.
    /// 使用 AtomicBool 跟踪锁状态，避免 macOS flock() 不可重入死锁。
    ///
    /// ⛔ **不使用阻塞式 `lock_exclusive()`**：那会把 tokio worker 线程钉死在 flock 上，
    ///    别的进程占着 KB 锁时 daemon 启动即挂死（2026-10-10 实测栈底为 `flock`）。
    ///    改为非阻塞 `try_lock_exclusive()` + 有界退避；抢不到返回 `Err`，
    ///    由调用方降级，**绝不**在无锁状态下继续写。
    pub(crate) fn lock_before_write(&self) -> std::io::Result<()> {
        if self.file_lock_held.load(Ordering::Relaxed) {
            // 锁已持有，跳过 (flock 不可重入)
            return Ok(());
        }
        let Some(ref f) = self.db_file else {
            return Ok(());
        };

        let mut blocked = false;
        for attempt in 0..LOCK_RETRY_ATTEMPTS {
            match f.try_lock_exclusive() {
                Ok(()) => {
                    self.file_lock_held.store(true, Ordering::Relaxed);
                    return Ok(());
                }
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

    /// Release the file lock after a write operation.
    pub(crate) fn unlock_after_write(&self) -> std::io::Result<()> {
        if !self.file_lock_held.load(Ordering::Relaxed) {
            return Ok(());
        }
        if let Some(ref f) = self.db_file {
            f.unlock()?;
            self.file_lock_held.store(false, Ordering::Relaxed);
        }
        Ok(())
    }

    // ── Embedding Commitment ──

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

    pub fn persist_commitments(&self) -> Result<(), String> {
        let store = self
            .commitment_store
            .read()
            .map_err(|e| format!("Lock: {}", e))?;
        shared_utils::save_kv_state(self, "commitment", "store", &*store)
    }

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
