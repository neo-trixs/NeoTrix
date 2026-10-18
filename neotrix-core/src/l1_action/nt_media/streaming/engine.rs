//! engine — 从 `streaming.rs` 拆分 (行为零变更).
//! 原文逐行搬运, 仅补可见性/导入。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use tokio::sync::mpsc;
use super::types::{AggregateProgress, DownloadConfig, DownloadProgressSnapshot, DownloadStatus, DownloadTask};
use super::dl_fs::{check_disk_space, detect_filename, is_done, make_dl_tmp_dir, merge_chunks, write_done_marker};
use super::parallel::http_chunk_download;
use super::{record_mirror_speed, resolve_mirror};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::SystemTime;
use super::super::router;
use crate::l1_action::nt_io::nt_io_http_factory;
use std::sync::atomic::AtomicU64;
use tokio::fs;

// ═══════════════════════════════════════════════════════════════════════════
// DownloadEngine — unified download engine (strengthens existing, R-P42)
//
// Merges nt_io_download's features into streaming.rs:
//   • Mirror speed profiling (EMA)
//   • HuggingFace adaptive resolution
//   • Temp-file merge (.dl_* directories)
//   • .done marker for resume
//   • Disk space pre-check
//   • Content-disposition filename detection
//   • Configurable retry/mirror/chunk settings
//   • Multi-task batch with dedup + aggregate progress
// ═══════════════════════════════════════════════════════════════════════════

pub struct DownloadEngine {
    config: DownloadConfig,
    client: reqwest::Client,
    task_semaphore: Arc<tokio::sync::Semaphore>,
    global_downloaded: Arc<AtomicU64>,
}

impl DownloadEngine {
    pub fn new(config: DownloadConfig) -> Self {
        let client = nt_io_http_factory::build_async_client_with_proxy(
            std::env::var("HTTPS_PROXY").ok().as_deref(),
        );
        Self {
            task_semaphore: Arc::new(tokio::sync::Semaphore::new(config.max_tasks)),
            global_downloaded: Arc::new(AtomicU64::new(0)),
            config,
            client,
        }
    }

    // ── Public API ──────────────────────────────────────────────────────

    pub async fn download(&self, task: &DownloadTask) -> DownloadStatus {
        self.download_with_progress(task, None).await
    }

    pub async fn download_with_progress(
        &self,
        task: &DownloadTask,
        progress_tx: Option<mpsc::Sender<DownloadProgressSnapshot>>,
    ) -> DownloadStatus {
        let cancelled = Arc::new(AtomicBool::new(false));
        let start = SystemTime::now();
        match self.download_inner(task, progress_tx, cancelled).await {
            Ok(bytes) => {
                let elapsed = start.elapsed().unwrap_or_default().as_secs_f64();
                DownloadStatus::Completed {
                    elapsed_secs: elapsed,
                    size_mb: bytes as f64 / 1048576.0,
                }
            }
            Err(e) => {
                if e == "cancelled" {
                    DownloadStatus::Cancelled
                } else {
                    DownloadStatus::Failed(e)
                }
            }
        }
    }

    /// Multi-task parallel download with dedup + aggregate progress.
    pub async fn download_all(
        &self,
        tasks: &[DownloadTask],
        progress_tx: Option<mpsc::Sender<AggregateProgress>>,
    ) -> Vec<DownloadStatus> {
        // Deduplicate by URL
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut deduped: Vec<(usize, &DownloadTask)> = Vec::new();
        for (i, task) in tasks.iter().enumerate() {
            if seen.contains_key(&task.url) {
                continue;
            }
            seen.insert(task.url.clone(), i);
            deduped.push((i, task));
        }

        // Disk space pre-check
        if let Some((_, first)) = deduped.first() {
            if let Some(parent) = first.dest.parent() {
                if let Err(e) = check_disk_space(&first.dest, self.config.min_disk_space, 0) {
                    eprintln!("[dl] disk warning: {}", e);
                }
                if let Err(e) = fs::create_dir_all(parent).await {
                    eprintln!("[dl] failed to create parent dir {}: {}", parent.display(), e);
                }
            }
        }

        let total = tasks.len();
        let completed = Arc::new(AtomicUsize::new(0));
        let failed = Arc::new(AtomicUsize::new(0));
        let cancelled_count = Arc::new(AtomicUsize::new(0));
        let active = Arc::new(AtomicUsize::new(0));
        self.global_downloaded.store(0, Ordering::Relaxed);

        let mut handles = Vec::new();
        for (_, task) in deduped {
            let engine = self.spawn_child();
            let task = task.clone();
            let completed = completed.clone();
            let failed = failed.clone();
            let cancelled_c = cancelled_count.clone();
            let active = active.clone();
            let global_dl = self.global_downloaded.clone();
            let agg_tx = progress_tx.clone();

            handles.push(tokio::spawn(async move {
                let _permit = match engine.task_semaphore.clone().acquire_owned().await {
                    Ok(p) => p,
                    Err(_) => {
                        return DownloadStatus::Failed("semaphore closed".to_string())
                    }
                };
                active.fetch_add(1, Ordering::Relaxed);

                let status = engine.download(&task).await;

                active.fetch_sub(1, Ordering::Relaxed);
                match &status {
                    DownloadStatus::Completed { .. } => {
                        completed.fetch_add(1, Ordering::Relaxed);
                    }
                    DownloadStatus::Failed(_) => {
                        failed.fetch_add(1, Ordering::Relaxed);
                    }
                    DownloadStatus::Cancelled => {
                        cancelled_c.fetch_add(1, Ordering::Relaxed);
                    }
                    _ => {}
                }

                if let Some(tx) = &agg_tx {
                    let _ = tx.try_send(AggregateProgress {
                        total_tasks: total,
                        completed: completed.load(Ordering::Relaxed),
                        failed: failed.load(Ordering::Relaxed),
                        cancelled: cancelled_c.load(Ordering::Relaxed),
                        active: active.load(Ordering::Relaxed),
                        total_bytes: 0,
                        downloaded_bytes: global_dl.load(Ordering::Relaxed),
                        overall_speed_mbps: 0.0,
                        overall_percent: if total > 0 {
                            completed.load(Ordering::Relaxed) as f32 / total as f32 * 100.0
                        } else {
                            0.0
                        },
                    });
                }
                status
            }));
        }

        let mut results = vec![DownloadStatus::Pending; total];
        for (i, h) in handles.into_iter().enumerate() {
            if let Ok(status) = h.await {
                results[i] = status;
            }
        }
        results
    }

    /// Create a child engine sharing the same config and semaphores.
    fn spawn_child(&self) -> DownloadEngine {
        DownloadEngine {
            config: self.config.clone(),
            client: self.client.clone(),
            task_semaphore: self.task_semaphore.clone(),
            global_downloaded: self.global_downloaded.clone(),
        }
    }

    // ── Internal download implementation ────────────────────────────────

    async fn download_inner(
        &self,
        task: &DownloadTask,
        progress_tx: Option<mpsc::Sender<DownloadProgressSnapshot>>,
        cancelled: Arc<AtomicBool>,
    ) -> Result<u64, String> {
        let scheme = router::UrlScheme::parse(&task.url);

        match scheme {
            router::UrlScheme::Magnet => {
                return Err(
                    "magnet link: use aria2c --enable-rpc or add librqbit backend".into(),
                );
            }
            router::UrlScheme::Ftp => {
                return Err("ftp: not yet implemented, use HTTP mirror".into());
            }
            _ => {}
        }

        let mut url = reqwest::Url::parse(&task.url).map_err(|e| e.to_string())?;

        // Mirror resolution for HuggingFace
        if router::is_huggingface_url(&task.url) {
            url = reqwest::Url::parse(&resolve_mirror(&self.client, &task.url).await)
                .map_err(|e| e.to_string())?;
        }

        if let Some(parent) = task.dest.parent() {
            fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("mkdir: {}", e))?;
        }

        let dest = detect_filename(&self.client, &url, &task.dest).await;

        // .done marker check
        if let Some(existing_size) = is_done(&dest).await {
            return Ok(existing_size);
        }

        // HEAD for size
        let total_size = self.head_size(&url).await.unwrap_or(0);

        // Disk space pre-check（**只查，不预分配**）
        //
        // 2026-10-02 删除了原来的 `dest` 预分配（`File::…set_len(total_size)`），
        //    它是一个 **P0 正确性缺陷**，链条闭合：
        //      ① 预分配把 `dest` 撑成 `total_size` 字节零填充
        //      ② 下面的 `existing = metadata(dest).len()` 于是 **恒等于 total_size**
        //      ③ 紧跟的早退条件 `existing >= total_size` **必然成立**
        //      ④ ⇒ **一个字节都没下**就 `write_done_marker` + `return Ok(existing)`
        //      ⑤ `.done` 落盘 ⇒ `is_done()` 此后**永久**返回 `Some`
        //      ⑥ ⇒ `:293` 起的分块下载与 `merge_chunks` **永不可达**
        //    触发条件只是 HEAD 返回 `Content-Length`（`head_size()` 成功），
        //    即**绝大多数媒体文件**。
        //
        // 为什么预分配本就多余：`merge_chunks`（`dl_fs.rs:127`）用
        //   `File::create(dest)` **整体覆写** `dest` ⇒ 预分配的内容必被丢弃。
        //   真正的「早失败」价值由上面的 `check_disk_space` 提供；
        //   真 ENOSPC 会在 `merge_chunks` 的 `create` 处以可读错误浮出。
        // ⛔ 不用 let-chain（本仓 edition < 2024， 编译不过）。
        if total_size > 0 && !dest.exists() {
            check_disk_space(&dest, total_size, self.config.min_disk_space)?
        }

        // Resume: existing bytes
        let existing = if dest.exists() {
            fs::metadata(&dest).await.map(|m| m.len()).unwrap_or(0)
        } else {
            0
        };

        // ⛔⛔ 2026-10-02 **删除**了这里的「长度够就算完成」早退。
        //    原码：`if total_size > 0 && existing >= total_size { write_done_marker(…); return Ok(existing); }`
        //    它本意是「续传时发现已经下完」；但在上面预分配被删之后，
        //    这个条件仍会在**上一次崩溃留下半截 dest** 时误判为完成
        //    —— 「文件够长」从来**不是**完成的证据，**`.done` 才是**。
        //    ⓰ 「已完成」的权威判据在函数开头 `:236` 的 `is_done(&dest)`，
        //       它读 `.done` marker ⇒ 那里已覆盖真正的完成态，**这里不需要第二份**。
        //    ⛔ 保留它就是保留一个「零字节下载报成功」的入口。

        // Chunk sizing
        let remaining = total_size.saturating_sub(existing);
        let chunk_size = if remaining > 0 {
            (remaining / self.config.max_concurrent as u64)
                .min(self.config.max_chunk_bytes)
                .max(1)
        } else {
            self.config.max_chunk_bytes
        };
        // 2026-10-15：`remaining == 0 && total_size > 0`（dest 已满长但缺有效 `.done`，
        // 如手工拷贝/他进程落盘）曾在下一行 panic（`remaining - 1` 下溢，实测 9B 权重触发）。
        // 处理：信任长度并补 `.done` 后返回 —— 这**不是** 2026-10-02 删掉的那个早退的复活：
        // 当时预分配把 dest 撑成 total_size（假满长），existing 恒等于 total；
        // 预分配已删，此处 existing 来自真实 metadata ⇒ 是真满长（引擎自身崩溃只会留下
        // **半截** dest，因为 merge 是 `File::create` 覆写流式写入，不可能恰好满长）。
        // panic 永远比信任更糟；内容真伪由调用方校验（如模型 LFS oid），引擎只保证长度。
        if total_size > 0 && remaining == 0 {
            eprintln!(
                "[dl] dest 已满长但缺 .done，信任长度并补标记: {}",
                dest.display()
            );
            write_done_marker(&dest).await;
            let _ = fs::remove_dir_all(make_dl_tmp_dir(&dest)).await;
            return Ok(existing);
        }
        let n_chunks = if total_size > 0 {
            ((remaining - 1) / chunk_size + 1).min(self.config.max_concurrent as u64) as usize
        } else {
            1
        };

        // Temp directory for chunks
        let tmp_dir = make_dl_tmp_dir(&dest);
        fs::create_dir_all(&tmp_dir)
            .await
            .map_err(|e| format!("tmp dir: {}", e))?;

        // Concurrent chunk download
        let semaphore = Arc::new(tokio::sync::Semaphore::new(n_chunks));
        let mut handles = Vec::with_capacity(n_chunks);

        for i in 0..n_chunks {
            let start_byte = existing + i as u64 * chunk_size;
            let end_byte = if i == n_chunks - 1 {
                if total_size > 0 {
                    total_size - 1
                } else {
                    0
                }
            } else {
                existing + (i + 1) as u64 * chunk_size - 1
            };

            let chunk_file = tmp_dir.join(format!("c{:04}.tmp", i));
            let url = url.clone();
            let client = self.client.clone();
            let timeout_secs = self.config.timeout_secs;
            let permit = semaphore
                .clone()
                .acquire_owned()
                .await
                .map_err(|e| format!("semaphore: {}", e))?;
            let cancelled = cancelled.clone();

            handles.push(tokio::spawn(async move {
                let _permit = permit;
                if cancelled.load(Ordering::Relaxed) {
                    return Err("cancelled".into());
                }
                http_chunk_download(
                    &client,
                    &url,
                    start_byte,
                    end_byte,
                    total_size,
                    &chunk_file,
                    timeout_secs,
                )
                .await
            }));
        }

        // Wait + progress
        let mut total_downloaded = existing;
        let loop_start = Instant::now();
        for (i, h) in handles.into_iter().enumerate() {
            if cancelled.load(Ordering::Relaxed) {
                return Err("cancelled".into());
            }
            let chunk_bytes = h
                .await
                .map_err(|e| format!("join {}: {}", i, e))?
                .map_err(|e| format!("chunk {}: {}", i, e))?;
            total_downloaded += chunk_bytes;
            self.global_downloaded
                .fetch_add(chunk_bytes, Ordering::Relaxed);

            let elapsed = loop_start.elapsed().as_secs_f64();
            let speed = if elapsed > 0.5 {
                (total_downloaded - existing) as f64 / elapsed
            } else {
                0.0
            };
            let pct = if total_size > 0 {
                total_downloaded as f32 / total_size as f32 * 100.0
            } else {
                0.0
            };
            let eta = if speed > 0.0 && total_size > total_downloaded {
                Some((total_size - total_downloaded) as f64 / speed)
            } else {
                None
            };

            let progress = DownloadProgressSnapshot {
                percent: pct,
                downloaded: total_downloaded,
                total: total_size,
                speed_mbps: speed / 1048576.0,
                eta_secs: eta,
            };
            if let Some(tx) = &progress_tx {
                let _ = tx.try_send(progress);
            }

            let eta_str = eta
                .map(|e| format!("{:.0}s", e))
                .unwrap_or_else(|| "?".into());
            eprintln!(
                "\r[dl] chunk {} +{}MB {:.1}% {:.1}MiB/s ETA:{}",
                i,
                chunk_bytes / 1048576,
                pct,
                speed / 1048576.0,
                eta_str
            );
        }
        eprintln!();

        // Merge chunks into final file
        merge_chunks(&tmp_dir, &dest, n_chunks)
            .await
            .map_err(|e| format!("merge: {}", e))?;

        // Record mirror speed (EMA)
        let final_elapsed = loop_start.elapsed().as_secs_f64();
        if let Some(host) = url.host_str() {
            if total_size > 0 && final_elapsed > 0.5 {
                let bps = (total_downloaded - existing) as f64 / final_elapsed;
                record_mirror_speed(host, bps);
            }
        }

        // Write .done marker + cleanup tmp
        write_done_marker(&dest).await;
        let _ = fs::remove_dir_all(&tmp_dir).await;

        eprintln!(
            "[dl] complete: {} ({:.1}MB)",
            dest.display(),
            total_downloaded as f64 / 1048576.0
        );
        Ok(total_downloaded)
    }

    async fn head_size(&self, url: &reqwest::Url) -> Option<u64> {
        let resp = self.client.head(url.clone()).send().await.ok()?;
        let len = resp.headers().get(reqwest::header::CONTENT_LENGTH)?;
        len.to_str().ok()?.parse().ok()
    }
}

impl Default for DownloadEngine {
    fn default() -> Self {
        Self::new(DownloadConfig::default())
    }
}

#[cfg(test)]
mod p0_regression_tests {
    use super::*;
    use crate::l1_action::nt_media::done_marker_path;
    use crate::l1_action::nt_media::streaming::types::DownloadTask;

    /// P0 回归（2026-10-02）：**HEAD 返回 Content-Length 时，
    /// 一次字节都不许下就报 `Completed`**。
    ///
    /// ## 原缺陷的链条（闭合）
    /// `dest` 预分配 `set_len(total_size)` → `existing = metadata.len()` 恒等于
    /// `total_size` → 早退条件 `existing >= total_size` 必然成立 →
    /// `write_done_marker` + `return Ok(existing)` ⇒ 零字节下载报成功，
    /// 且 `.done` 让 `is_done()` 此后永久返回 `Some` ⇒ 分块下载永不可达。
    ///
    /// 判据用**「服务端实际发出的字节数」**而不是「落盘文件大小」：
    /// 前者是「有没有真的传输」的**唯一**可观测信号 —— 落盘大小可以被
    /// 预分配/零填充伪造，正是原缺陷能藏住的原因。
    #[tokio::test]
    #[allow(non_snake_case)]
    async fn 有ContentLength时必须真的传输字节() {
        use axum::routing::get;
        use axum::Router;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        const N: usize = 4096;
        let served = Arc::new(AtomicUsize::new(0));
        let body: Vec<u8> = (0..N as u32).map(|i| (i % 251) as u8).collect();
        let served_c = Arc::clone(&served);
        let app = Router::new().route(
            "/blob",
            get(move || {
                let b = body.clone();
                let s = Arc::clone(&served_c);
                async move {
                    s.fetch_add(b.len(), Ordering::SeqCst);
                    b
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback");
        let addr = listener.local_addr().expect("local_addr");
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let dir = tempfile::tempdir().expect("tmpdir");
        let dest = dir.path().join("blob.bin");
        let url = format!("http://{addr}/blob");
        let status = DownloadEngine::default()
            .download(&DownloadTask::new(url, &dest))
            .await;

        assert!(
            served.load(Ordering::SeqCst) >= N,
            "服务端只发出 {} 字节，期望 ≥ {N} ⇒ 客户端**零字节下载却报成功**（原 P0）",
            served.load(Ordering::SeqCst)
        );
        match status {
            DownloadStatus::Completed { .. } => {}
            other => panic!("期望 Completed，实际 {other:?}"),
        }
        // 落盘内容必须**真的是那份 blob** —— 这条比「大小相等」更强：
        // 零填充文件的前 N 字节是 0，与 blob 的 `(i % 251)` 必然不同。
        let bytes = std::fs::read(&dest).expect("read dest");
        // 这条断言在 parallel.rs 的 Range 修复**之前**是失败的
        //（实测落盘 65536 = 16 chunk × 4096，服务端忽略 Range 导致每块写全量）。
        // 加回来是因为它才是「文件没被撑大」的**直接**判据；
        //   只断「传输 ≥ N」会漏掉「传输过量」这个方向的损坏。
        assert_eq!(
            bytes.len(), N,
            "落盘 {} 字节 ≠ Content-Length {N} ⇒ chunk 未按 Range 切片（服务端忽略 Range 时会成倍写长）",
            bytes.len()
        );
        assert!(
            bytes[..N].iter().enumerate().all(|(i, b)| *b == (i as u32 % 251) as u8),
            "落盘前 {N} 字节与 blob 不符 ⇒ 很可能是零填充而非真实传输（原 P0 的伪装形态）"
        );
    }

    /// 2026-10-15 回归：dest 已满长但缺有效 `.done`（手工拷贝/他进程落盘）时，
    /// `:291` 的 `(remaining - 1)` 在 `remaining == 0` 处下溢 panic（9B 权重实测触发）。
    ///
    /// 判据：必须返回 `Completed`（信任长度并补 `.done`），而不是 panic；
    /// 且 dest 内容必须原样保留（不得被截断/覆写）。
    #[tokio::test]
    async fn 满长无done标记时不panic且补标记() {
        use axum::routing::get;
        use axum::Router;

        const N: usize = 4096;
        let body: Vec<u8> = (0..N as u32).map(|i| (i as u8).wrapping_mul(7)).collect();
        let app = Router::new().route(
            "/blob",
            get(move || {
                let b = body.clone();
                async move { b }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback");
        let addr = listener.local_addr().expect("local_addr");
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        // 预置满长 dest（模拟手工拷贝），刻意不写 `.done`。
        let dir = tempfile::tempdir().expect("tmpdir");
        let dest = dir.path().join("blob.bin");
        let expect: Vec<u8> = (0..N as u32).map(|i| (i as u8).wrapping_mul(7)).collect();
        std::fs::write(&dest, &expect).expect("seed dest");
        assert!(!done_marker_path(&dest).exists(), "预置 dest 不得带 .done");
        assert!(!dest.with_extension("done").exists(), "预置 dest 不得带旧口径标记");

        let url = format!("http://{addr}/blob");
        let status = DownloadEngine::default()
            .download(&DownloadTask::new(url, &dest))
            .await;
        match status {
            DownloadStatus::Completed { .. } => {}
            other => panic!("满长无 .done 应信任长度返回 Completed，实际 {other:?}"),
        }
        // 内容原样保留。
        let bytes = std::fs::read(&dest).expect("read dest");
        assert_eq!(bytes, expect, "满长信任路径不得改写 dest 内容");
        // `.done` 已补，复跑应走 `is_done` 快捷路径同样成功。
        assert!(
            done_marker_path(&dest).exists(),
            "信任长度后必须补新口径 `.done` 标记，否则下次仍走慢路径"
        );
        let status2 = DownloadEngine::default()
            .download(&DownloadTask::new(format!("http://{addr}/blob"), &dest))
            .await;
        match status2 {
            DownloadStatus::Completed { .. } => {}
            other => panic!("补标记后复跑应经 is_done 直接 Completed，实际 {other:?}"),
        }
    }

    /// 2026-10-15 口径统一：新口径 `<dest>.done`（内容 `ok`，与 Python 同约）必须被
    /// `is_done` 认出 —— 且认出发生在任何网络 I/O 之前（指向拒连端口也应 Completed）。
    #[tokio::test]
    async fn 新口径标记免网络直接完成() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let dest = dir.path().join("blob.bin");
        let bytes = vec![7u8; 1024];
        std::fs::write(&dest, &bytes).expect("seed dest");
        std::fs::write(done_marker_path(&dest), "ok\n").expect("seed marker");
        // 127.0.0.1:1 恒拒连 —— 若实现敢碰网络，此调用必失败而非 Completed。
        // 非 HF 地址不触发镜像探测（直接返回原 URL），dest 有 stem 不触发文件名探测，
        // is_done 在 head_size 之前 ⇒ 全程零网络。
        let status = DownloadEngine::default()
            .download(&DownloadTask::new("http://127.0.0.1:1/blob", &dest))
            .await;
        match status {
            DownloadStatus::Completed { .. } => {}
            other => panic!("新口径标记应免网络直接 Completed，实际 {other:?}"),
        }
        assert_eq!(std::fs::read(&dest).expect("read dest"), bytes);
    }

    /// 旧口径 `stem.done`（`size=` 行）过渡兼容：认出并 Completed，不强制重下。
    #[tokio::test]
    async fn 旧口径标记过渡兼容() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let dest = dir.path().join("blob.bin");
        let bytes = vec![9u8; 2048];
        std::fs::write(&dest, &bytes).expect("seed dest");
        std::fs::write(dest.with_extension("done"), "size=2048\nurl=x\n").expect("seed legacy");
        assert!(!done_marker_path(&dest).exists());
        let status = DownloadEngine::default()
            .download(&DownloadTask::new("http://127.0.0.1:1/blob", &dest))
            .await;
        match status {
            DownloadStatus::Completed { .. } => {}
            other => panic!("旧口径标记应过渡兼容 Completed，实际 {other:?}"),
        }
    }
}

#[cfg(test)]
mod range_honoured_tests {
    use super::*;
    use crate::l1_action::nt_media::streaming::types::DownloadTask;

    /// 补上「服务端**遵守** Range」那一半的覆盖。
    ///
    /// ## 为什么必须有这条（这是上一个 bug 能长期存活的根因）
    /// `aa921122` 修的「N 倍长损坏文件」之所以长期没人发现：
    /// 现有 20 个 streaming 测试的回环端点**全都忽略 Range**（返回 `200` + 完整实体），
    /// 而**代码的默认假设恰恰是「服务端会遵守 Range」（206）**。
    /// ⇒ 测试只覆盖了它**不成立**的那一半 ⇒ 真 compliant 服务端那条路径
    /// **从来没被执行过**，里面的任何错都不会被门抓到。
    /// 这条测试让两端都被钉住：`aa921122` 的测试钉「忽略 Range」，
    /// 本条钉「遵守 Range」。
    #[tokio::test]
    #[allow(non_snake_case)]
    async fn 服务端遵守Range时按区间精确落盘() {
        use axum::http::{header, HeaderMap, StatusCode};
        use axum::response::Response;
        use axum::routing::get;
        use axum::Router;

        const N: usize = 8192;
        let body: Vec<u8> = (0..N as u32).map(|i| (i % 251) as u8).collect();
        // 真·支持 Range 的 handler：解析 `bytes=start-end` ⇒ 回 206 + Content-Range。
        let app = Router::new().route(
            "/blob",
            get(move |h: HeaderMap| {
                let b = body.clone();
                async move {
                    let full = b.len();
                    let rng = h
                        .get(header::RANGE)
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.strip_prefix("bytes="))
                        .and_then(|s| s.split_once('-'))
                        .and_then(|(a, z)| {
                            let start: usize = a.parse().ok()?;
                            let end: usize = if z.is_empty() { full - 1 } else { z.parse().ok()? };
                            Some((start, end.min(full - 1)))
                        });
                    match rng {
                        // 206：告诉客户端这是**部分内容**，且给出确切区间。
                        Some((start, end)) => {
                            let slice = b[start..=end].to_vec();
                            let mut resp = Response::new(axum::body::Body::from(slice));
                            *resp.status_mut() = StatusCode::PARTIAL_CONTENT;
                            resp.headers_mut().insert(
                                header::CONTENT_RANGE,
                                format!("bytes {start}-{end}/{full}").parse().unwrap(),
                            );
                            resp.headers_mut().insert(
                                header::CONTENT_LENGTH,
                                (end - start + 1).to_string().parse().unwrap(),
                            );
                            resp
                        }
                        None => Response::new(axum::body::Body::from(b)),
                    }
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let dir = tempfile::tempdir().expect("tmpdir");
        let dest = dir.path().join("blob.bin");
        let status = DownloadEngine::default()
            .download(&DownloadTask::new(format!("http://{addr}/blob"), &dest))
            .await;

        match status {
            DownloadStatus::Completed { .. } => {}
            other => panic!("期望 Completed，实际 {other:?}"),
        }
        let bytes = std::fs::read(&dest).expect("read dest");
        assert_eq!(
            bytes.len(),
            N,
            "遵守 Range 时落盘应恰为 {N} 字节；不等说明区间拼接有错"
        );
        assert!(
            bytes.iter().enumerate().all(|(i, b)| *b == (i as u32 % 251) as u8),
            "落盘内容与源不符（区间顺序或偏移拼错）"
        );
    }
}
