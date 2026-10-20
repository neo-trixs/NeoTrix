//! 贸易面 HTTP 幂等 —— **存储与裁决层**（贸易面 D4 的可独立交付面）。
//!
//! 背景：贸易面 HTTP 层此前**完全没有幂等**，同一个
//! `POST /v1/trade/purchase-orders` 重放会**再建一单**。本模块提供
//! 「幂等键 → 已存响应」的**落库裁决**原语，供 HTTP 中间件接线。
//!
//! # ① 为什么不能用 `event_bus` 的进程内幂等
//!
//! 同目录 `event_bus.rs` 里已有 `idempotency_key` / `publish_once`，但那层是
//! **进程内内存去重**（`seen_keys: RwLock<HashMap<String, String>>` + 事件历史，
//! 容量与 `max_history` 同界）。它的语义是「同一进程内、同一事件总线的发布去重」，
//! 有三重不匹配：
//!
//! - **不落库** ⇒ 进程一重启，去重表全空 ⇒ 重放照样建第二单；
//! - **不跨进程** ⇒ 多实例/多副本部署时，两个实例各有一张表 ⇒ 互相看不见；
//! - **粒度不同** ⇒ 它去重的是「事件发布」，不是「HTTP 写请求」，
//!   也没有「同键异参 ⇒ 冲突」的裁决语义。
//!
//! HTTP 面的幂等要求是**跨重启、跨进程**的 ⇒ 必须落库 ⇒ 本模块独立成层。
//!
//! # ② 为什么是两层：幂等裁决 ≠ 审计
//!
//! - **幂等裁决在业务写之前**（`check`）。裁决的唯一作用是**阻止**重复的
//!   业务写：放在业务写之后，订单已经建出来了，再查表只能「事后知道」
//!   却**无法阻止** ⇒ 重放照样建第二单。顺序恒为
//!   `check（裁决）→ 业务写 → remember（记录响应）`。
//! - **审计在业务写之后**（`nt_io_web/api.rs` 的 `audit_or_warn`）。审计要记的
//!   是「这次业务写实际做了什么」，其**存在性本身就是「写发生过」的证据**
//!   ⇒ 只能写完之后记；且审计失败**不改判**（P3-3：审计失败不改业务结果）。
//!
//! 两层不可互相替代：裁决是**前置闸门**（幂等 / 冲突），审计是**后置留痕**。
//! 本模块**只做前者**（存储与裁决），不碰审计。
//!
//! # ③ 边界：本模块只管存储与裁决，HTTP 接线在 `nt_io_web/server.rs`
//!
//! 本模块是**纯存储 + 纯裁决**，不含任何 HTTP 概念（不读 header、不拼
//! status/body、不认识 axum）。HTTP 中间件的接线 —— 从 `Idempotency-Key`
//! 头取键、读 body 算哈希、`Proceed` 放行 / `Replay` 回放已存响应 /
//! `Conflict` 回 409 —— 落在 `l1_action/nt_io/nt_io_web/server.rs`，
//! **由主代理负责**，本轮不做。
//!
//! 本模块**自建表**（`CREATE TABLE IF NOT EXISTS`），**不改动
//! `nt_trade_store.rs` 的任何表**；库文件路径由调用方给定（可与
//! `trade.sqlite` 同文件，也可独立文件）。
//!
//! # 已知限制（本轮明确不做，留痕）
//!
//! - **表会单调增长**：本轮**不实现自动清理 / TTL**（后续任务）。
//!   `created_at` 列与 `idx_trade_idem_created` 索引已就位，为将来的
//!   按时间窗清理留出抓手。
//! - **裁决与业务写不在同一事务**：业务写在 `TradeStore` 那边，本模块在
//!   自己的连接上 ⇒ 进程若在「业务写成功、`remember` 之前」崩溃，重放
//!   **仍会再建一单**（存在窗口期）。彻底消除需把幂等表与业务表并入同一
//!   事务，或引入「处理中（in-flight）」状态机 —— 本轮不做，仅记录事实。
//! - **覆盖语义**：`remember` 用 `INSERT OR REPLACE`（后写者胜），并发
//!   同键异参时后者会覆盖前者的记录；本轮不做乐观锁（条件更新）。
//!
//! # 表结构（自建，幂等可重复执行）
//!
//! ```sql
//! CREATE TABLE IF NOT EXISTS trade_idempotency_keys (
//!   key TEXT PRIMARY KEY,
//!   request_hash TEXT NOT NULL,
//!   status INTEGER NOT NULL,
//!   content_type TEXT NOT NULL DEFAULT 'application/json',
//!   response_body TEXT NOT NULL,
//!   created_at INTEGER NOT NULL
//! );
//! CREATE INDEX IF NOT EXISTS idx_trade_idem_created ON trade_idempotency_keys(created_at);
//! ```

#![forbid(unsafe_code)]

use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};

/// 幂等裁决。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdempotencyDecision {
    /// 无记录 ⇒ 放行（调用方执行业务写，成功后 `remember`）。
    Proceed,
    /// 同 key + **同**请求哈希 ⇒ 重放已存响应（不产生新的业务写）。
    Replay {
        /// 首次响应状态码。
        status: u16,
        /// 首次响应的 `Content-Type`（重放须**原样带回**，否则 JSON 变纯文本）。
        content_type: String,
        /// 首次响应体（原文）。
        body: String,
    },
    /// 同 key + **异**请求哈希 ⇒ 冲突（调用方回 409）。
    Conflict,
}

/// 幂等裁决存储（SQLite 落库 ⇒ 跨重启 / 跨进程可用）。
pub struct IdempotencyStore {
    conn: Arc<Mutex<Connection>>,
}

/// 自建表 DDL（幂等：可重复执行）。
const IDEMPOTENCY_DDL: &str = "CREATE TABLE IF NOT EXISTS trade_idempotency_keys (
    key TEXT PRIMARY KEY,
    request_hash TEXT NOT NULL,
    status INTEGER NOT NULL,
    content_type TEXT NOT NULL DEFAULT 'application/json',
    response_body TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_trade_idem_created ON trade_idempotency_keys(created_at);";

/// 请求哈希：method + path + body ⇒ **SHA-256 小写 hex**。
///
/// 三段（method / path / body）各带 **8 字节小端长度前缀**后再喂进摘要器
/// ⇒ 分帧无歧义：不会出现 `("POST/a", "bc")` 与 `("POST", "/abc")` 撞同一
/// 摘要（无前缀的裸拼接会撞）。输出为小写十六进制（64 字符）。
pub fn request_hash(method: &str, path: &str, body: &[u8]) -> String {
    let mut hasher = Sha256::new();
    for part in [method.as_bytes(), path.as_bytes(), body] {
        hasher.update((part.len() as u64).to_le_bytes());
        hasher.update(part);
    }
    hex::encode(hasher.finalize())
}

impl IdempotencyStore {
    /// 打开文件库（不存在即建；建表幂等）。
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| format!("打开幂等库失败: {e}"))?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.init_schema()?;
        Ok(store)
    }

    /// 打开内存库（测试形；与 `nt_trade_store` 的 `open_memory` 同律）。
    pub fn open_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("打开内存幂等库失败: {e}"))?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.init_schema()?;
        Ok(store)
    }

    /// 获取连接锁；毒锁（持锁线程曾 panic）⇒ Err，不 panic。
    fn conn(&self) -> Result<std::sync::MutexGuard<'_, Connection>, String> {
        self.conn.lock().map_err(|e| format!("lock: {e}"))
    }

    /// 建表 + 建索引（`CREATE ... IF NOT EXISTS` ⇒ 可重复执行）。
    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn()?;
        conn.execute_batch(IDEMPOTENCY_DDL)
            .map_err(|e| format!("建幂等表失败: {e}"))
    }

    /// 裁决（**只读**，不写库）。空 key / 空 hash ⇒ Err。
    ///
    /// 三分支严格：
    /// - 无记录 ⇒ `Proceed`（放行；调用方去执行业务写）；
    /// - 有记录且 `request_hash` **相同** ⇒ `Replay { status, content_type, body }`
    ///   （回放首次的响应，**不产生新的业务写**）；
    /// - 有记录且 `request_hash` **不同** ⇒ `Conflict`（调用方回 409）。
    pub fn check(&self, key: &str, request_hash: &str) -> Result<IdempotencyDecision, String> {
        let key = normalize_field(key, "幂等键为空")?;
        let request_hash = normalize_field(request_hash, "请求哈希为空")?;
        let conn = self.conn()?;
        let row: Option<(String, i64, String, String)> = conn
            .query_row(
                "SELECT request_hash, status, content_type, response_body
                   FROM trade_idempotency_keys
                  WHERE key = ?1",
                params![key],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| format!("查询幂等键失败: {e}"))?;
        match row {
            None => Ok(IdempotencyDecision::Proceed),
            Some((stored_hash, status, content_type, body)) => {
                if stored_hash == request_hash {
                    let status = u16::try_from(status)
                        .map_err(|_| format!("幂等响应状态码越界: {status}"))?;
                    Ok(IdempotencyDecision::Replay {
                        status,
                        content_type,
                        body,
                    })
                } else {
                    log::warn!(
                        "幂等键冲突: 同一幂等键收到不同请求哈希，拒绝重复写入 (key={})",
                        log_safe_key(&key)
                    );
                    Ok(IdempotencyDecision::Conflict)
                }
            }
        }
    }

    /// 记录（业务写**成功后**调用）。同 key 已存在 ⇒ 覆盖。
    ///
    /// 覆盖语义 = `INSERT OR REPLACE`（后写者胜）：并发同键异参时，后者会
    /// 覆盖前者的记录（本轮不做乐观锁 / 条件更新）。同理，`created_at`
    /// 记录的是**最后写入时刻**（覆盖写会刷新）——将来的 TTL 清理须注意。
    pub fn remember(
        &self,
        key: &str,
        request_hash: &str,
        status: u16,
        content_type: &str,
        body: &str,
    ) -> Result<(), String> {
        let key = normalize_field(key, "幂等键为空")?;
        let request_hash = normalize_field(request_hash, "请求哈希为空")?;
        // 时间戳用 `SystemTime` 而非 SQL 的 `unixepoch()`：
        // ① 与同目录 `nt_trade_store.rs` 的写库时间戳口径一致（同仓两处
        //    时间戳不同源 ⇒ 排查时对不上账）；
        // ② `duration_since` 是可失败 API ⇒ 时钟异常（早于 epoch）能用 `?`
        //    传播，而不是静默取 0；
        // ③ 不依赖 SQLite 编译版本是否带 `unixepoch()`（该函数 3.38 才引入）。
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("取系统时间失败: {e}"))?
            .as_secs() as i64;
        let conn = self.conn()?;
        conn.execute(
            "INSERT OR REPLACE INTO trade_idempotency_keys
                (key, request_hash, status, content_type, response_body, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![key, request_hash, i64::from(status), content_type, body, now],
        )
        .map_err(|e| format!("写入幂等键失败: {e}"))?;
        Ok(())
    }
}

/// 入参规范化：去首尾空白；**去空白后为空 ⇒ Err**。
///
/// 空 key 必须拒绝的理由：若允许空 key，**所有不带幂等键的请求会共用同一个
/// 键** ⇒ 彼此被判成「同键异参冲突」，第二个不带键的请求直接吃 409，
/// 正常的无幂等流量被误杀。
/// 空 request_hash 必须拒绝的理由：空哈希无法区分请求 ⇒ 任意两个请求都会被
/// 判成「同键同参」而互相重放对方的响应（或判成冲突），裁决失去意义。
fn normalize_field(field: &str, empty_msg: &str) -> Result<String, String> {
    let trimmed = field.trim();
    if trimmed.is_empty() {
        return Err(empty_msg.to_owned());
    }
    Ok(trimmed.to_owned())
}

/// 日志用键摘要（滤控制字符 + 截断）——防日志伪造（换行注入）。
fn log_safe_key(key: &str) -> String {
    key.chars().filter(|c| !c.is_control()).take(64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 便捷：建内存库（各用例独立 ⇒ 互不干扰）。
    fn mem_store() -> IdempotencyStore {
        IdempotencyStore::open_memory().expect("打开内存幂等库")
    }

    #[test]
    fn 空幂等键_拒绝() {
        let store = mem_store();
        assert!(store.check("", "h1").is_err(), "空 key 须拒绝");
        assert!(store.check("   ", "h1").is_err(), "纯空白 key 须拒绝");
        assert!(store.remember(
                "",
                "h1",
                200,
                "application/json",
                "{}").is_err(), "空 key 记须拒绝");
        let err = store.check("", "h1").expect_err("空 key 须 Err");
        assert!(err.contains("幂等键为空"), "错误短语须可辨识: {err}");
    }

    #[test]
    fn 空请求哈希_拒绝() {
        let store = mem_store();
        assert!(store.check("k1", "").is_err(), "空 hash 须拒绝");
        assert!(store.check("k1", "  ").is_err(), "纯空白 hash 须拒绝");
        assert!(store.remember(
                "k1",
                "",
                200,
                "application/json",
                "{}").is_err(), "空 hash 记录须拒绝");
        let err = store.check("k1", "").expect_err("空 hash 须 Err");
        assert!(err.contains("请求哈希为空"), "错误短语须可辨识: {err}");
    }

    #[test]
    fn 无记录_放行() {
        let store = mem_store();
        let d = store.check("k-never-seen", "h1").expect("查询须成功");
        assert_eq!(d, IdempotencyDecision::Proceed, "无记录 ⇒ Proceed");
    }

    #[test]
    fn 记录后同哈希_回放原响应() {
        let store = mem_store();
        store
            .remember(
                "k1",
                "h1",
                201,
                "application/json",
                "{\"id\":\"PO-1\",\"note\":\"中文\"}")
            .expect("记录幂等键");
        let d = store.check("k1", "h1").expect("查询须成功");
        assert_eq!(
            d,
            IdempotencyDecision::Replay {
                    status: 201,
                    content_type: "application/json".to_string(),
                    body: "{\"id\":\"PO-1\",\"note\":\"中文\"}".to_owned(),
            },
            "同键同哈希 ⇒ 回放已存响应"
        );
        if let IdempotencyDecision::Replay { status, content_type, body } = d {
            assert_eq!(status, 201, "状态码须原样回来");
            assert_eq!(body, "{\"id\":\"PO-1\",\"note\":\"中文\"}", "响应体须原样回来");
        }
    }

    #[test]
    fn 记录后异哈希_冲突() {
        let store = mem_store();
        store.remember(
                "k1",
                "h1",
                200,
                "application/json",
                "{}").expect("记录幂等键");
        let d = store.check("k1", "h-other").expect("查询须成功");
        assert_eq!(d, IdempotencyDecision::Conflict, "同键异哈希 ⇒ Conflict");
    }

    #[test]
    fn 不同键_互不干扰() {
        let store = mem_store();
        store.remember(
                "k1",
                "h1",
                200,
                "application/json",
                "{\"a\":1}").expect("记录 k1");
        assert_eq!(
            store.check("k1", "h1").expect("查 k1"),
            IdempotencyDecision::Replay {
                    status: 200,
                    content_type: "application/json".to_string(),
                    body: "{\"a\":1}".to_owned(),
            },
            "k1 须回放"
        );
        assert_eq!(
            store.check("k2", "h1").expect("查 k2"),
            IdempotencyDecision::Proceed,
            "k2 未记录 ⇒ Proceed（不因 k1 而冲突）"
        );
        assert_eq!(
            store.check("k2", "h2").expect("查 k2 异哈希"),
            IdempotencyDecision::Proceed,
            "k2 未记录 ⇒ Proceed"
        );
    }

    #[test]
    fn 重复记录_覆盖为最新响应() {
        let store = mem_store();
        store.remember(
                "k1",
                "h1",
                200,
                "application/json",
                "old").expect("首次记录");
        store.remember(
                "k1",
                "h1",
                500,
                "application/json",
                "new").expect("覆盖记录");
        assert_eq!(
            store.check("k1", "h1").expect("查 k1"),
            IdempotencyDecision::Replay {
                    status: 500,
                    content_type: "application/json".to_string(),
                    body: "new".to_owned(),
            },
            "同键重复 remember ⇒ 覆盖为最新响应"
        );
    }

    #[test]
    fn 请求哈希_同输入同摘要() {
        let a = request_hash("POST", "/v1/trade/purchase-orders", b"{\"qty\":2}");
        let b = request_hash("POST", "/v1/trade/purchase-orders", b"{\"qty\":2}");
        assert_eq!(a, b, "同 method/path/body ⇒ 同摘要");
        assert_eq!(a.len(), 64, "SHA-256 ⇒ 64 个十六进制字符");
        assert!(
            a.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
            "摘要须为小写 hex: {a}"
        );
    }

    #[test]
    fn 请求哈希_正文不同则不同() {
        let a = request_hash("POST", "/v1/trade/purchase-orders", b"{\"qty\":2}");
        let b = request_hash("POST", "/v1/trade/purchase-orders", b"{\"qty\":3}");
        assert_ne!(a, b, "body 不同 ⇒ 摘要不同");
    }

    #[test]
    fn 请求哈希_方法不同则不同() {
        let a = request_hash("POST", "/v1/trade/purchase-orders", b"{}");
        let b = request_hash("PUT", "/v1/trade/purchase-orders", b"{}");
        assert_ne!(a, b, "method 不同 ⇒ 摘要不同");
    }

    #[test]
    fn 请求哈希_路径不同则不同() {
        let a = request_hash("POST", "/v1/trade/purchase-orders", b"{}");
        let b = request_hash("POST", "/v1/trade/purchase-requests", b"{}");
        assert_ne!(a, b, "path 不同 ⇒ 摘要不同");
    }

    #[test]
    fn 请求哈希_空正文与非空正文不同() {
        let empty = request_hash("POST", "/v1/trade/purchase-orders", b"");
        let non_empty = request_hash("POST", "/v1/trade/purchase-orders", b"{}");
        assert_ne!(empty, non_empty, "空 body 与非空 body ⇒ 摘要不同");
    }

    #[test]
    fn 请求哈希_分帧无歧义() {
        // 无长度前缀的裸拼接会让这两组撞在一起；长度前缀分帧必须区分。
        let a = request_hash("POST/a", "bc", b"");
        let b = request_hash("POST", "/abc", b"");
        assert_ne!(a, b, "拼接歧义须被长度前缀消解");
    }

    #[test]
    fn 落盘持久性_重开库仍回放() {
        let dir = tempfile::tempdir().expect("创建临时目录");
        let db_path = dir.path().join("idempotency.sqlite");
        {
            let store = IdempotencyStore::open(&db_path).expect("打开文件库");
            store
                .remember(
                "po-key-1",
                "hash-1",
                201,
                "application/json",
                "{\"id\":\"PO-1\"}")
                .expect("记录幂等键");
        } // ← 显式关闭连接（模拟进程重启）
        let store = IdempotencyStore::open(&db_path).expect("重开文件库");
        assert_eq!(
            store.check("po-key-1", "hash-1").expect("重开后查询"),
            IdempotencyDecision::Replay {
                    status: 201,
                    content_type: "application/json".to_string(),
                    body: "{\"id\":\"PO-1\"}".to_owned(),
            },
            "重开库后仍须回放（跨重启可用）"
        );
        assert_eq!(
            store.check("po-key-1", "hash-2").expect("重开后查询异哈希"),
            IdempotencyDecision::Conflict,
            "重开库后异哈希仍须冲突"
        );
    }

    #[test]
    fn 内存库_记录查询往返() {
        let store = mem_store();
        store
            .remember(
                "mem-1",
                "hash-mem",
                202,
                "application/json",
                "{\"ok\":true}")
            .expect("记录幂等键");
        assert_eq!(
            store.check("mem-1", "hash-mem").expect("查询"),
            IdempotencyDecision::Replay {
                    status: 202,
                    content_type: "application/json".to_string(),
                    body: "{\"ok\":true}".to_owned(),
            },
            "内存库须能往返"
        );
    }

    #[test]
    fn 建表幂等_重复打开不报错() {
        let dir = tempfile::tempdir().expect("创建临时目录");
        let db_path = dir.path().join("idempotency.sqlite");
        {
            let _first = IdempotencyStore::open(&db_path).expect("首次打开");
        }
        let _second = IdempotencyStore::open(&db_path).expect("重复打开（DDL 须幂等）");
    }

    #[test]
    fn 空白包裹的键与哈希_归一化后一致() {
        let store = mem_store();
        store.remember(
                "k1",
                "h1",
                200,
                "application/json",
                "{}").expect("记录幂等键");
        assert_eq!(
            store.check("  k1  ", " h1 ").expect("查询"),
            IdempotencyDecision::Replay {
                    status: 200,
                    content_type: "application/json".to_string(),
                    body: "{}".to_owned(),
            },
            "首尾空白须归一化（读写口径一致）"
        );
    }
}
