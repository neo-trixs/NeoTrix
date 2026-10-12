//! # Memory Lifecycle Orchestrator
//!
//! Unifies the three forgetting mechanisms into a single coordinator:
//! 1. **ForgettingCurve** (Ebbinghaus) — marks nodes in DB via `should_forget()` metadata
//! 2. **FreshnessLedger** (staleness tracking) — filters stale docs from in-memory index
//! 3. **ConfidenceStore::apply_decay** — reduces recency confidence over time
//!
//! Before this module, each mechanism ran independently with no coordination,
//! leading to inconsistent retention decisions across subsystems.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::KnowledgeBase;
use super::nt_memory_brain::ForgettingCurve;
use super::nt_memory_confidence::{ConfidenceStore, DecayConfig};
use super::nt_memory_sweep_20260815::FreshnessLedger;

/// Summary produced by a single `run_cycle` invocation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgettingReport {
    /// Nodes marked in DB metadata by the ForgettingCurve.
    pub curve_marked: usize,
    /// Confidence entries decayed by ConfidenceStore::apply_decay.
    pub confidence_decayed: u64,
    /// Documents explicitly marked as should-forget in the FreshnessLedger.
    pub ledger_marked: u64,
    /// Current FreshnessLedger clock tick after the cycle.
    pub current_tick: u64,
}

/// Unified memory lifecycle orchestrator.
///
/// Composes all three forgetting mechanisms and provides a single interface
/// for retention decisions. Each mechanism operates on its own data store
/// but the orchestrator coordinates their execution order.
#[derive(Debug, Clone)]
pub struct MemoryLifecycle {
    /// Ebbinghaus forgetting curve — time-based retention decay
    pub forgetting_curve: ForgettingCurve,
    /// Staleness tracking — clock-tick based freshness ledger
    pub freshness: FreshnessLedger,
    /// Confidence decay configuration — for `ConfidenceStore::apply_decay()`
    pub decay_config: DecayConfig,
    /// Default staleness threshold (ticks) for FreshnessLedger
    pub staleness_after: u64,
}

impl Default for MemoryLifecycle {
    fn default() -> Self {
        Self {
            forgetting_curve: ForgettingCurve::default(),
            freshness: FreshnessLedger::new(),
            decay_config: DecayConfig::default(),
            staleness_after: 100,
        }
    }
}

impl MemoryLifecycle {
    pub fn new(
        forgetting_curve: ForgettingCurve,
        decay_config: DecayConfig,
        staleness_after: u64,
    ) -> Self {
        Self {
            forgetting_curve,
            freshness: FreshnessLedger::new(),
            decay_config,
            staleness_after,
        }
    }

    /// Unified retention decision — checks all three mechanisms.
    ///
    /// A node is retained if ALL of:
    /// - ForgettingCurve says it should NOT be forgotten
    /// - FreshnessLedger says it is NOT stale
    /// - ConfidenceStore has NOT decayed it below threshold
    ///
    /// Returns `true` if the node should be retained (i.e., NOT forgotten).
    pub fn should_retain(
        &self,
        node_id: &str,
        last_access: i64,
        access_count: i64,
        confidence_store: &ConfidenceStore,
        now: i64,
    ) -> bool {
        // 1. ForgettingCurve: time-based retention
        if self
            .forgetting_curve
            .should_forget(last_access, access_count, now)
        {
            return false;
        }

        // 2. FreshnessLedger: explicit forget markers
        if self.freshness.should_forget(node_id) {
            return false;
        }

        // 3. ConfidenceStore: confidence-based retention
        if let Ok(Some(conf)) = confidence_store.get_confidence_by_str(node_id) {
            if conf.aggregate() < self.decay_config.min_confidence {
                return false;
            }
        }

        true
    }

    /// Run all three forgetting mechanisms and return a structured report.
    ///
    /// This is the primary entry point for periodic maintenance.
    /// Execution order mirrors `run_forgetting_cycle` but returns a
    /// richer `ForgettingReport` for observability.
    pub fn run_cycle(
        &mut self,
        conn: &Connection,
        confidence_store: &ConfidenceStore,
    ) -> Result<ForgettingReport, String> {
        // 1. ForgettingCurve: mark nodes that should be forgotten in DB
        let curve_marked = self.forgetting_curve.update_freshness(conn)?;

        // 2. ConfidenceStore: decay recency confidence for old records
        let lambda = self.decay_config.lambda_general;
        let older_than = self.decay_config.auto_archive_days;
        let confidence_decayed = confidence_store.apply_decay(lambda, older_than)?;

        // 3. FreshnessLedger: tick the clock
        let current_tick = self.freshness.tick();

        // Count documents explicitly marked as should-forget in the ledger.
        let ledger_marked = self.freshness.forget_count() as u64;

        Ok(ForgettingReport {
            curve_marked,
            confidence_decayed,
            ledger_marked,
            current_tick,
        })
    }

    /// Run all three forgetting mechanisms in sequence.
    ///
    /// Execution order:
    /// 1. ForgettingCurve marks stale nodes in DB metadata
    /// 2. ConfidenceStore decay reduces recency scores
    /// 3. FreshnessLedger tracks staleness for index filtering
    ///
    /// Returns `(nodes_marked_by_curve, confidences_decayed)`.
    pub fn run_forgetting_cycle(
        &mut self,
        conn: &Connection,
        confidence_store: &ConfidenceStore,
    ) -> Result<(usize, u64), String> {
        // 1. ForgettingCurve: mark nodes that should be forgotten in DB
        let marked = self.forgetting_curve.update_freshness(conn)?;

        // 2. ConfidenceStore: decay recency confidence for old records
        let lambda = self.decay_config.lambda_general;
        let older_than = self.decay_config.auto_archive_days;
        let decayed = confidence_store.apply_decay(lambda, older_than)?;

        // 3. FreshnessLedger: tick the clock (staleness is checked on read via is_stale())
        self.freshness.tick();

        Ok((marked, decayed))
    }

    /// Advance the freshness clock and return the new tick.
    pub fn tick(&mut self) -> u64 {
        self.freshness.tick()
    }

    /// Record that a document was updated at the given tick.
    pub fn note_updated(&mut self, doc_id: &str, at: u64) {
        self.freshness.note_updated(doc_id, at);
    }

    /// Mark a document as explicitly forgotten (removed from index).
    pub fn mark_should_forget(&mut self, doc_id: &str) {
        self.freshness.mark_should_forget(doc_id);
    }

    /// Check if a document is marked as should-forget.
    pub fn is_marked_forget(&self, doc_id: &str) -> bool {
        self.freshness.should_forget(doc_id)
    }

    /// Check if a document is stale (not updated within `staleness_after` ticks).
    pub fn is_stale(&self, doc_id: &str) -> bool {
        self.freshness.is_stale(doc_id, self.staleness_after)
    }

    /// Mark a document as fresh at the current clock tick (alias for `note_updated`).
    pub(crate) fn _mark_fresh(&mut self, doc_id: &str) {
        let tick = self.freshness.tick();
        self.freshness.note_updated(doc_id, tick);
    }
}

/// 生产入口：跑一轮遗忘。
///
/// **2026-10-12 接线（R-P79 补齐）**。此前 `run_cycle` / `run_forgetting_cycle`
/// / `should_retain` 全仓**零生产调用方**（唯一命中是本文件的 `#[cfg(test)]`），
/// 于是：
/// - `ForgettingCurve::update_freshness` —— 全仓**唯一**往
///   `nodes.metadata.$.should_forget` 写值的地方 —— 从不在生产跑；
/// - 而消费端 `kb_search.rs:188` 的 `is_marked_forget` 过滤**是**接线的。
///
/// ⇒ 「读端接了、写端没接」：`should_forget` 集合在生产里只由显式 `delete_node`
/// 填充（`kb_nodes.rs:103`），而被删节点本就不会再被检索到 ⇒ 那道过滤近乎恒真通过。
/// 这正是 `canmi/rfcs` `data/2026-1007-12-archiving-stops-unseen` 记的形状：
/// 「`/health` 一直答 healthy，而 archiving 早已停；只在 ledger 的失败行里看得见」。
///
/// 锁序：`conn` → `confidence_store` → `lifecycle`，与 `kb_nodes.rs` 的取锁序一致。
impl KnowledgeBase {
    pub fn run_forgetting_cycle(&self) -> Result<ForgettingReport, String> {
        let conn = self.conn.lock().map_err(|e| format!("Lock: {}", e))?;
        let confidence = self
            .confidence_store
            .read()
            .map_err(|e| format!("Lock: {}", e))?;
        let mut lifecycle = self.lifecycle.write().map_err(|e| format!("Lock: {}", e))?;
        lifecycle.run_cycle(&conn, &confidence)
    }

    /// 置信库当前条目数 —— **判读 `run_forgetting_cycle` 报告的必要分母**。
    ///
    /// `ConfidenceStore` 是纯内存的（`ConfidenceStore::new` 起于空 HashMap），
    /// 而唯一写入方 `KnowledgeBase::store_node_confidence`（`kb_trust.rs`）生产
    /// 调用方为零 ⇒ **生产里它恒为空**，`confidence_decayed: 0` 是「没东西可衰减」
    /// 而不是「衰减了 0 条有问题」。少这个数，报告会**读起来像健康**——
    /// `peri-fuse` 的做法（`PERIFUSE_TELEMETRY_RETENTION_DAYS` 明写
    /// 「unset 或 0 关闭自动清理」）是同一个自律：旋钮要么生效，要么说清自己没生效。
    pub fn confidence_entry_count(&self) -> Result<usize, String> {
        let confidence = self
            .confidence_store
            .read()
            .map_err(|e| format!("Lock: {}", e))?;
        Ok(confidence.len())
    }

    /// 声明的留存天数（`privacy.rs` 的 `data_retention_days`）。
    ///
    /// ⛔ **该字段声明了 90 天但全仓无任何读取方**（2026-10-12 实测：仅
    /// `privacy.rs:21/30` 与 `kb_trust.rs:127` 三处赋值，唯一另一处命中是
    /// `privacy.rs:358` 断言默认值本身）⇒ **声明了，未执行**。
    /// 本方法只做「让它可见」，**不假装它生效**；执行方缺失是登记在
    /// `check_capability_liveness.py` 的缺口，不是这个读方法的债。
    pub fn declared_retention_days(&self) -> Result<u64, String> {
        let privacy = self.privacy.read().map_err(|e| format!("Lock: {}", e))?;
        Ok(privacy.config().data_retention_days)
    }

    /// 留存审计：逐命名空间统计「已超期」的 kv_store 行数。
    ///
    /// 2026-10-12：把 `data_retention_days` 从**纯声明**变成**可核验的数字**。
    /// 只读，不删。删除走 [`Self::purge_expired_kv`]，须显式 opt-in。
    ///
    /// ⛔ 为什么不默认就删：`kv_store` 的 `experience` 命名空间实测有 1.9 万行，
    ///   而它们的 `updated_at` 语义是「这条经验最近一次被写入的时刻」，不是
    ///   「它描述的事件发生时刻」⇒ 按墙钟删可能删掉**仍然有效**的经验。
    ///   本仓只有 `canmi/rfcs` 的先例可循：**不可重算的东西先备份再动**
    ///   （那篇讲的是先备份，我们这里对应的是先**看见**）。
    pub fn retention_report(&self) -> Result<Vec<(String, usize)>, String> {
        let days = self.declared_retention_days()?;
        let conn = self.conn.lock().map_err(|e| format!("Lock: {}", e))?;
        let cutoff = (now_secs() as i64) - (days as i64) * 86_400;
        let mut stmt = conn
            .prepare(
                "SELECT namespace, COUNT(*) FROM kv_store WHERE updated_at < ?1 \
                 GROUP BY namespace ORDER BY COUNT(*) DESC",
            )
            .map_err(|e| format!("prepare: {}", e))?;
        let rows = stmt
            .query_map([cutoff], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize))
            })
            .map_err(|e| format!("query: {}", e))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("row: {}", e))?);
        }
        Ok(out)
    }

    /// 真正删除超期行。**默认不执行**——须调用方显式确认。
    ///
    /// 返回删除行数。⚠️ 不可逆：删除前请确认 [`Self::retention_report`] 的数字
    /// 就是你想删的那些。
    pub fn purge_expired_kv(&self) -> Result<usize, String> {
        let days = self.declared_retention_days()?;
        let conn = self.conn.lock().map_err(|e| format!("Lock: {}", e))?;
        let cutoff = (now_secs() as i64) - (days as i64) * 86_400;
        conn.execute("DELETE FROM kv_store WHERE updated_at < ?1", [cutoff])
            .map_err(|e| format!("purge: {}", e))
    }
}

/// 当前墙钟秒（与 `now_ts()` 同族；此处独立以免给该模块引入跨文件依赖）。
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl KnowledgeBase {
    /// 打开置信写入方（2026-10-12，G-1b）。
    ///
    /// **默认关闭**，与 `KnowledgeBase::retrieval_gate` 默认 `NoGate` 同一取舍：
    /// 我们**没有实测过** `EpistemicConfidence::from_node_baseline` 算出的置信
    /// 与检索质量相关（`LESSONS-20260929-checked-is-not-verified.md` 警告过
    /// 「塞一个未测的启发式」）⇒ **先接线、后测量**。
    ///
    /// 关闭时 `insert_node` 的行为与本特性引入前**逐字节一致**
    /// （`should_write_confidence()` 为假 ⇒ 不写、不算）。
    ///
    /// 开启后的影响面（**这是它需要你点头的原因**）：
    /// · `search_with_confidence` 不再给每条结果 `unknown()` ⇒
    ///   `ConfidenceWeighted` 的排序**首次真正生效**、`Conservative` 不再静默返回空；
    /// · `nt_capability_eval` 的 `confidence-backed=N/M` 从此可能非 0。
    /// ⇒ 属**检索行为变更**，测量前不建议开。
    pub fn enable_confidence_writer(&self) {
        if let Ok(mut w) = self.confidence_writer.write() {
            *w = true;
        }
    }

    /// 置信写入方当前是否开启（供 `sysops` 打印，避免「以为已开」）。
    pub fn confidence_writer_enabled(&self) -> bool {
        self.confidence_writer
            .read()
            .map(|w| *w)
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod confidence_writer_tests {
    use super::*;
    use crate::l4_emotion::nt_memory::nt_memory_kb::nt_memory_confidence::EpistemicConfidence;

    /// 默认关 ⇒ `insert_node` 不写置信（与引入本特性前逐字节一致）。
    #[test]
    fn writer_is_off_by_default() {
        let kb = KnowledgeBase::open(None).expect("open kb");
        assert!(
            !kb.confidence_writer_enabled(),
            "置信写入方必须默认关闭（未测量的启发式不改变行为）"
        );
    }

    /// 开启 ⇒ `from_node_baseline` 的 `last_confirmed_at` 非 0，
    /// 且四维都在 [0,1] 内。哨兵位可判：0 ⇒ unknown()。
    #[test]
    fn baseline_marks_real_data_not_unknown() {
        let c = EpistemicConfidence::from_node_baseline(0.8, 400);
        assert_ne!(c.last_confirmed_at, 0, "必须不是 unknown() 哨兵");
        assert_eq!(c.consensus_confidence, 0.5, "缺共识维度时取中性，不假装齐全");
        for (name, v) in [
            ("source", c.source_confidence),
            ("grounding", c.grounding_confidence),
            ("recency", c.recency_confidence),
        ] {
            assert!((0.0..=1.0).contains(&v), "{name} 越界: {v}");
        }
    }

    /// 夹具越界输入必须被夹紧，而不是溢出成 1.0001 这类脏值。
    #[test]
    fn baseline_clamps_out_of_range_input() {
        let hi = EpistemicConfidence::from_node_baseline(5.0, 100_000);
        assert_eq!(hi.source_confidence, 1.0);
        assert_eq!(hi.grounding_confidence, 1.0);
        let lo = EpistemicConfidence::from_node_baseline(-3.0, 0);
        assert_eq!(lo.source_confidence, 0.0);
        assert_eq!(lo.grounding_confidence, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_memory_lifecycle_default() {
        let lifecycle = MemoryLifecycle::default();
        assert_eq!(lifecycle.staleness_after, 100);
        assert_eq!(lifecycle.forgetting_curve.forget_threshold, 0.1);
    }

    #[test]
    fn test_should_retain_fresh_node() {
        let lifecycle = MemoryLifecycle::default();
        let store = ConfidenceStore::new(DecayConfig::default());

        // Fresh node: just accessed, high access count → should retain
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        assert!(lifecycle.should_retain("node1", now, 10, &store, now));
    }

    #[test]
    fn test_should_forget_very_old_node() {
        let lifecycle = MemoryLifecycle::default();
        let store = ConfidenceStore::new(DecayConfig::default());

        // Very old node: last accessed long ago, low access count → should forget
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        assert!(!lifecycle.should_retain("node2", 0, 1, &store, now));
    }

    #[test]
    fn test_update_all_returns_counts() {
        let mut lifecycle = MemoryLifecycle::default();
        let conn = Connection::open_in_memory().unwrap();
        super::super::nt_memory_schema::initialize(&conn).unwrap();
        let store = ConfidenceStore::new(DecayConfig::default());

        let (marked, _decayed) = lifecycle.run_forgetting_cycle(&conn, &store).unwrap();
        // With empty DB, nothing to mark
        assert_eq!(marked, 0);
    }
}
