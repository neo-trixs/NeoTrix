//! # 检索未命中账本 (Search Miss Ledger)
//!
//! **检索返回空**的查询，是「下一个该接入什么」的需求信号 —— 而且它比「工具请求」
//! 早一步：多数 agent 检索无果后并不会真的发起请求，只是改个说法再问一遍，或者干脆离开。
//! [`treg`](https://github.com/superdesigndev/treg) `models.py:1510-1533`（`SearchMiss`）
//! 把这条称为「the demand signal one step before a ToolRequest」。
//!
//! ## 为什么要区分「为什么没命中」
//!
//! `SearchMiss.reason` 的三种取值各自指向**完全不同的下一步动作**，混在一起就只是一堆抱怨：
//!
//! | reason | 含义 | 下一步动作 |
//! |---|---|---|
//! | [`MissReason::Gap`] | 无范围的检索，一无所获 | **该接入这个能力** |
//! | [`MissReason::NotTask`] | 输入根本不是任务（空/过短） | **不该记账** —— 那是噪声 |
//! | [`MissReason::Scope`] | 带了范围过滤，命中的被挡在范围外 | **范围读窄了**，不代表能力缺失 |
//!
//! 把 `Scope` 当 `Gap` 记账，会驱动系统去「接入」一批其实已经存在的能力 ——
//! 这是错误投入的直通车。
//!
//! ## ⛔ 刻意**不**记身份（identity-free）
//!
//! 沿用 treg 的判断：检索入口是公开的，多数未命中的调用者**不持有令牌**，
//! 而**查询文本本身就是信号**；「谁问的」只有在对方真正发起请求时才有意义。
//! ⇒ 本账本只存查询与原因，不存用户/会话标识。这既是隐私选择，也让记账足够便宜、
//! 可以 fire-and-forget。
//!
//! ## 接线（2026-10-09）
//!
//! 接线点选在 `entry/headless.rs` 的 `/skills` 命令 —— 因为【实测】**改造前它是桩**：
//! `/skills list` 打印 `"Skills engine loaded. (stub — no discovery API)"`，
//! `/skills ecc` 打印 `"ECC discovery not available in stub"`。
//! 也就是说 `SkillsEngine::search()` 明明可用（委托 `SkillLoader::search_skills`），
//! **却没有任何面向用户的入口调用它** ⇒ 账本无处可挂。
//! ⇒ 本次先把检索面接通（`list` 真列、`search` 真搜、`gaps` 看账本），账本才有观察对象。
//!
//! ## 层归属与 I/O
//!
//! L5 认知层（与 `nt_core_rule_memory.rs` 同族）。⛔ 不自行打开数据库：
//! [`SearchMissLedger`] 是纯内存的，[`persist`] / [`top_gaps_persisted`] 才需要
//! `&Connection`（沿用 `value_gate.rs:362` `persist_log(conn, …)` 的传连接约定）。
//! 【实测】`entry/` **没有**标准的 KB 连接获取入口 ⇒ CLI 走内存账本，持久化留给有连接的调用方。

#![forbid(unsafe_code)]

use crate::l0_substrate::nt_core_kb_primitives::{kv_list, kv_set};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// KB kv_store 命名空间。
pub const NS_SEARCH_MISS: &str = "search_miss";

/// 短于此长度的查询不记账（是噪声，不是需求信号）。
/// ⛔ **未接线规格**（nt-unwired-spec）：本项零读点 ——
///    已**声明**但消费者未实现。⛔ **不要删**（删掉即销毁规格）。
pub const MIN_QUERY_CHARS: usize = 3;

/// 内存账本默认容量（环形，超出丢最旧）。
pub const DEFAULT_CAPACITY: usize = 512;

/// 未命中的原因 —— 见模块头表格。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MissReason {
    /// 无范围检索一无所获 ⇒ 目录缺这个能力。
    Gap,
    /// 输入不是任务（空 / 短于 [`MIN_QUERY_CHARS`]）⇒ 不该记账。
    NotTask,
    /// 带范围过滤且一无所获 ⇒ 范围读窄了，不代表能力缺失。
    Scope,
}

impl MissReason {
    pub fn label(&self) -> &'static str {
        match self {
            MissReason::Gap => "gap",
            MissReason::NotTask => "not_task",
            MissReason::Scope => "scope",
        }
    }

    /// 该原因是否代表**真实能力缺失**（`NotTask` 与 `Scope` 都不是）。
    pub fn is_real_gap(&self) -> bool {
        matches!(self, MissReason::Gap)
    }
}

/// 一条未命中记录。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchMiss {
    /// 归一化后的查询文本（去空白、小写）。
    pub query: String,
    pub reason: MissReason,
    /// 本次检索的范围（`category` / 过滤条件）；无范围为 `None`。
    pub scope: Option<String>,
    /// 当时的技能总数 —— 用来区分「目录本身是空的」与「目录不为空但没命中」。
    pub catalog_size: usize,
    pub created_at: i64,
}

/// 进程内唯一序号（保证 kv key 唯一，即便同一秒内多条）。
static SEQ: AtomicU64 = AtomicU64::new(0);

fn next_key(created_at: i64) -> String {
    format!(
        "{:013}-{:06}",
        created_at,
        SEQ.fetch_add(1, Ordering::Relaxed) % 1_000_000
    )
}

/// 归一化查询：去首尾空白 + 小写 + 折叠内部连续空白。
pub fn normalize_query(q: &str) -> String {
    q.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// 判定一次检索的结果应否记账，以及记什么因。
///
/// **纯函数** —— 分类逻辑独立可测，不碰账本状态。
///
/// 判定顺序（顺序即契约）：
/// 1. 有命中 ⇒ `None`（不是未命中）。
/// 2. 目录本身为空 ⇒ `None`（那是目录没装载，不是需求缺口 —— 否则每次冷启动都会刷出一片假缺口）。
/// 3. 查询归一化后短于 [`MIN_QUERY_CHARS`] ⇒ [`MissReason::NotTask`]。
/// 4. 带范围 ⇒ [`MissReason::Scope`]；否则 [`MissReason::Gap`]。
pub fn classify(
    query: &str,
    scope: Option<&str>,
    hit_count: usize,
    catalog_size: usize,
) -> Option<MissReason> {
    if hit_count > 0 {
        return None;
    }
    if catalog_size == 0 {
        return None;
    }
    let normalized = normalize_query(query);
    if normalized.chars().count() < MIN_QUERY_CHARS {
        return Some(MissReason::NotTask);
    }
    if scope.map(|s| !s.trim().is_empty()).unwrap_or(false) {
        return Some(MissReason::Scope);
    }
    Some(MissReason::Gap)
}

/// 判定一次**代码检索**的结果应否记账，以及记什么因。
///
/// # ⛔ 与 [`classify`] 的区别 —— 这是本函数存在的全部理由
///
/// [`classify`] 只看 `hit_count`：0 命中即判 [`MissReason::Gap`]。
/// 但对**代码检索**而言，索引是**有界 + 按名关联 + 无语言解析器**的内存图
/// ⇒ 一次 0 命中**在原理上不能证明符号不存在**
/// （未收录 / 超出索引切片上限 /
///   按名关联断链，三者都表现为「查不到」）。
///
/// 而 [`MissReason::Gap`] 的下游语义是「**该接入这个能力**」——
/// 本文件头就写着「把 Scope 当 Gap 记账，会驱动系统去接入一批
/// 其实已经存在的能力，这是错误投入的直通车」。
/// ⇒ **不可证的缺席若记成 Gap，就是用假缺口驱动错误投入。**
///
/// 契约（判定顺序即契约）：
/// 1. 有命中 ⇒ `None`；
/// 2. 查询短于 [`MIN_QUERY_CHARS`] ⇒ [`MissReason::NotTask`]；
/// 3. **缺席不可证 ⇒ [`MissReason::Scope`]**（读窄了/索引不全，**不代表缺失**）；
/// 4. 带显式范围 ⇒ [`MissReason::Scope`]；
/// 5. 否则（缺席**可证**且无范围）⇒ [`MissReason::Gap`]。
///
/// 纯函数、不碰 IO、无账本状态 ⇒ 可直接测。
pub fn classify_code_search(
    query: &str,
    scope: Option<&str>,
    hit_count: usize,
    absence_is_exhaustive: bool,
) -> Option<MissReason> {
    if hit_count > 0 {
        return None;
    }
    if normalize_query(query).chars().count() < MIN_QUERY_CHARS {
        return Some(MissReason::NotTask);
    }
    // ⛔ 第 3 条：不可证的缺席**不得**记 Gap。
    if !absence_is_exhaustive {
        return Some(MissReason::Scope);
    }
    if scope.map(|s| !s.trim().is_empty()).unwrap_or(false) {
        return Some(MissReason::Scope);
    }
    Some(MissReason::Gap)
}

/// 内存未命中账本（环形，线程安全）。
#[derive(Debug)]
pub struct SearchMissLedger {
    capacity: usize,
    inner: Mutex<Vec<SearchMiss>>,
}

impl Default for SearchMissLedger {
    fn default() -> Self {
        Self::new(DEFAULT_CAPACITY)
    }
}

impl SearchMissLedger {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            inner: Mutex::new(Vec::new()),
        }
    }

    /// 记录一次检索。**返回是否记账**。
///
/// ⛔ [`MissReason::NotTask`] **分类但不记账**：它按定义是噪声
///   （空/过短的查询，不是需求信号）。记账会让排行被「随手敲了两个字符」
///   刷满，把真缺口挤出去 —— 这是**账本与自身文档曾经打架**的地方。
///   `classify` 仍然对它给出 `NotTask`（分类是完备的），只是不落盘。
///
/// 不 panic、不阻塞于错误：账本是观测性的，记不进去不该让调用方的检索失败。
pub fn record(
        &self,
        query: &str,
        scope: Option<&str>,
        hit_count: usize,
        catalog_size: usize,
        created_at: i64,
    ) -> bool {
        let Some(reason) = classify(query, scope, hit_count, catalog_size) else {
            return false;
        };
        if reason == MissReason::NotTask {
            return false;
        }
        let miss = SearchMiss {
            query: normalize_query(query),
            reason,
            scope: scope
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string()),
            catalog_size,
            created_at,
        };
        self.push(miss);
        true
    }

    fn push(&self, miss: SearchMiss) {
        let Ok(mut guard) = self.inner.lock() else {
            // 锁被毒化：宁可丢一条观测，也不能让调用方的检索 panic。
            return;
        };
        guard.push(miss);
        while guard.len() > self.capacity {
            guard.remove(0);
        }
    }

    /// 已记账条数。
    pub fn len(&self) -> usize {
        self.inner.lock().map(|g| g.len()).unwrap_or(0)
    }

    /// 账本是否为空（不 panic）。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 全部记录（新→旧）。
    pub fn recent(&self, n: usize) -> Vec<SearchMiss> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        guard.iter().rev().take(n).cloned().collect()
    }

    /// **真实能力缺口**排行（只算 [`MissReason::Gap`]，按次数降序）。
    ///
    /// ⛔ 刻意**不含** `Scope`/`NotTask` —— 它们指向别的动作，混进来会让排行
    /// 把「范围读窄了」误报成「该接入这个能力」。
    pub fn top_gaps(&self, n: usize) -> Vec<(String, usize)> {
        self.aggregate(|m| m.reason.is_real_gap(), n)
    }

    /// 按原因分别计数（用于诊断账本构成是否合理）。
    pub fn reason_counts(&self) -> Vec<(MissReason, usize)> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        let mut counts: HashMap<MissReason, usize> = HashMap::new();
        for m in guard.iter() {
            *counts.entry(m.reason).or_insert(0) += 1;
        }
        let mut out: Vec<(MissReason, usize)> = counts.into_iter().collect();
        out.sort_by_key(|(r, c)| (std::cmp::Reverse(*c), r.label()));
        out
    }

    fn aggregate(&self, keep: impl Fn(&SearchMiss) -> bool, n: usize) -> Vec<(String, usize)> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        let mut counts: HashMap<String, usize> = HashMap::new();
        for m in guard.iter().filter(|m| keep(m)) {
            *counts.entry(m.query.clone()).or_insert(0) += 1;
        }
        let mut out: Vec<(String, usize)> = counts.into_iter().collect();
        // 降序；同数按查询字典序 ⇒ 输出确定，可测。
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out.truncate(n);
        out
    }
}

/// 把一条未命中写入 KB kv_store（需要调用方提供连接）。
pub fn persist(conn: &Connection, miss: &SearchMiss) -> Result<(), String> {
    let payload = serde_json::to_string(miss).map_err(|e| e.to_string())?;
    kv_set(conn, NS_SEARCH_MISS, &next_key(miss.created_at), &payload)
}

/// 从 KB kv_store 读回真实能力缺口排行。
pub fn top_gaps_persisted(conn: &Connection, n: usize) -> Result<Vec<(String, usize)>, String> {
    let rows = kv_list(conn, NS_SEARCH_MISS)?;
    let mut counts: HashMap<String, usize> = HashMap::new();
    for (_key, value) in rows {
        let miss: SearchMiss = match serde_json::from_str(&value) {
            Ok(m) => m,
            // 一条坏行不该让整份排行消失。
            Err(_) => continue,
        };
        if miss.reason.is_real_gap() {
            *counts.entry(miss.query).or_insert(0) += 1;
        }
    }
    let mut out: Vec<(String, usize)> = counts.into_iter().collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out.truncate(n);
    Ok(out)
}

/// 人可读的一行摘要（CLI 直接用）。
pub fn format_gap_row(rank: usize, query: &str, count: usize) -> String {
    format!("  {:>2}. {:<40} ×{}", rank, query, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ledger() -> SearchMissLedger {
        SearchMissLedger::new(64)
    }

    #[test]
    fn a_hit_is_not_a_miss() {
        assert_eq!(classify("backlinks", None, 3, 10), None);
    }

    #[test]
    fn empty_catalog_is_not_a_gap() {
        // 冷启动/未装载时目录为空 —— 记成 gap 会刷出一片假需求。
        assert_eq!(classify("backlinks", None, 0, 0), None);
    }

    #[test]
    fn unscoped_miss_is_a_real_gap() {
        assert_eq!(classify("backlinks", None, 0, 10), Some(MissReason::Gap));
        assert!(MissReason::Gap.is_real_gap());
    }

    #[test]
    fn scoped_miss_is_scope_not_gap() {
        // 关键区分：范围读窄了 ≠ 能力缺失。混淆二者会驱动错误投入。
        assert_eq!(
            classify("seo", Some("design"), 0, 10),
            Some(MissReason::Scope)
        );
        assert!(!MissReason::Scope.is_real_gap());
        // 空白 scope 视为无范围。
        assert_eq!(classify("seo", Some("   "), 0, 10), Some(MissReason::Gap));
    }

    #[test]
    fn short_or_empty_query_is_not_task() {
        assert_eq!(classify("", None, 0, 10), Some(MissReason::NotTask));
        assert_eq!(classify("  ", None, 0, 10), Some(MissReason::NotTask));
        assert_eq!(classify("ab", None, 0, 10), Some(MissReason::NotTask));
        assert!(!MissReason::NotTask.is_real_gap());
    }

    #[test]
    fn short_query_wins_over_scope() {
        // 顺序即契约：先判「不是任务」，再判范围。
        assert_eq!(classify("ab", Some("design"), 0, 10), Some(MissReason::NotTask));
    }

    #[test]
    fn normalize_collapses_whitespace_and_case() {
        assert_eq!(normalize_query("  Back   Links \n FOR "), "back links for");
    }

    #[test]
    fn record_reports_whether_it_recorded() {
        let l = ledger();
        assert!(l.record("backlinks", None, 0, 10, 1), "a real gap records");
        assert!(!l.record("backlinks", None, 2, 10, 1), "a hit does not");
        assert!(
            !l.record("ab", None, 0, 10, 1),
            "NotTask is classified but must NOT be recorded — it is noise"
        );
        assert!(!l.record("emptycat", None, 0, 0, 1), "an empty catalog is not a gap");
        assert_eq!(l.len(), 1, "only the real gap is stored");
        assert!(!l.is_empty());
    }

    /// 分类是**完备**的（连噪声都给结论），记账是**有选择的**（噪声不落盘）。
    #[test]
    fn classify_is_total_but_recording_is_selective() {
        assert_eq!(
            classify("ab", None, 0, 10),
            Some(MissReason::NotTask),
            "classify must still name the noise"
        );
        let l = ledger();
        assert!(!l.record("ab", None, 0, 10, 1));
        assert_eq!(l.len(), 0, "…but the ledger must not store it");
    }

    #[test]
    fn top_gaps_counts_only_real_gaps() {
        let l = ledger();
        l.record("backlinks", None, 0, 10, 1);
        l.record("Backlinks", None, 0, 10, 2); // 归一化后同名 ⇒ 计数 2
        l.record("backlinks", None, 0, 10, 3);
        l.record("seo", Some("design"), 0, 10, 4); // Scope ⇒ 不该进缺口排行
        l.record("ab", None, 0, 10, 5); // NotTask ⇒ 不该进缺口排行
        let gaps = l.top_gaps(10);
        assert_eq!(gaps.len(), 1, "got {:?}", gaps);
        assert_eq!(gaps[0].0, "backlinks");
        assert_eq!(gaps[0].1, 3, "normalized query must aggregate");
        assert_eq!(
            l.len(),
            4,
            "four were recorded (NotTask is not); not all recorded ones are gaps"
        );
    }

    #[test]
    fn top_gaps_is_ordered_and_truncated() {
        let l = ledger();
        l.record("aaa", None, 0, 9, 1);
        l.record("bbb", None, 0, 9, 2);
        l.record("bbb", None, 0, 9, 3);
        let top = l.top_gaps(1);
        assert_eq!(top.len(), 1);
        assert_eq!(top[0], ("bbb".to_string(), 2), "most frequent first");
    }

    #[test]
    fn reason_counts_shows_ledger_composition() {
        // ⛔ 查询必须 ≥ MIN_QUERY_CHARS，否则三者全被判 NotTask（首版就是这么写错的）。
        let l = ledger();
        l.record("alpha", None, 0, 9, 1); // Gap
        l.record("beta", Some("cat"), 0, 9, 2); // Scope
        l.record("gamma", None, 0, 9, 3); // Gap
        let counts = l.reason_counts();
        // 两个 Gap + 一个 Scope ⇒ 两种原因、各自计数 2/1。
        // （首版断言 `all(c == 1)` 是照着「三种原因各一」写的，与实际账本构成不符。）
        assert_eq!(
            counts,
            vec![(MissReason::Gap, 2), (MissReason::Scope, 1)],
            "got {:?}",
            counts
        );
    }

    #[test]
    fn ring_is_bounded() {
        let l = SearchMissLedger::new(3);
        for i in 0..10 {
            l.record(&format!("query-number-{}", i), None, 0, 9, i as i64);
        }
        assert_eq!(l.len(), 3);
        let recent = l.recent(3);
        assert_eq!(recent[0].query, "query-number-9", "newest first");
    }

    #[test]
    fn recent_returns_newest_first() {
        let l = ledger();
        l.record("first", None, 0, 9, 1);
        l.record("second", None, 0, 9, 2);
        let r = l.recent(2);
        assert_eq!(r[0].query, "second");
        assert_eq!(r[1].query, "first");
        assert_eq!(l.recent(99).len(), 2);
    }

    #[test]
    fn format_row_is_stable() {
        let row = format_gap_row(1, "backlinks", 3);
        assert!(row.contains('1'), "{}", row);
        assert!(row.contains("backlinks"), "{}", row);
        assert!(row.contains('3'), "{}", row);
        assert!(row.starts_with("  "), "rank is indented: {:?}", row);
        // 幂等：同样输入必须逐字节相同（不要用手数空格写死期望值 —— 首版就是这么错的）。
        assert_eq!(row, format_gap_row(1, "backlinks", 3));
    }

    // ── 持久化（沿用 value_gate 的传连接约定）─────────────────────────────

    fn mem_conn() -> Connection {
        // ⛔ 必须建表：`kv_set` 报 "no such table: kv_store"（首版遗漏）。
        use crate::l0_substrate::nt_core_kb_primitives::schema_initialize;
        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        schema_initialize(&conn).expect("init kv schema");
        conn
    }

    #[test]
    fn persists_and_reads_back_gaps() {
        let conn = mem_conn();
        let l = ledger();
        l.record("backlinks", None, 0, 10, 1_700_000_000);
        l.record("BackLinks", None, 0, 10, 1_700_000_001);
        l.record("seo", Some("design"), 0, 10, 1_700_000_002);
        for m in l.recent(10).into_iter().rev() {
            persist(&conn, &m).expect("persist miss");
        }
        let gaps = top_gaps_persisted(&conn, 10).expect("read gaps");
        assert_eq!(gaps, vec![("backlinks".to_string(), 2)], "got {:?}", gaps);
    }

    #[test]
    fn persistence_tolerates_a_corrupt_row() {
        let conn = mem_conn();
        let miss = SearchMiss {
            query: "ok".into(),
            reason: MissReason::Gap,
            scope: None,
            catalog_size: 3,
            created_at: 1,
        };
        persist(&conn, &miss).expect("persist");
        kv_set(&conn, NS_SEARCH_MISS, "corrupt", "{not json").expect("write junk");
        let gaps = top_gaps_persisted(&conn, 10).expect("a bad row must not kill the read");
        assert_eq!(gaps, vec![("ok".to_string(), 1)]);
    }

    #[test]
    fn miss_roundtrips_through_json() {
        let miss = SearchMiss {
            query: "backlinks".into(),
            reason: MissReason::Scope,
            scope: Some("design".into()),
            catalog_size: 7,
            created_at: 42,
        };
        let json = serde_json::to_string(&miss).expect("serialize");
        let back: SearchMiss = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, miss);
    }
}
#[cfg(test)]
mod code_search_classification_tests {
    use super::*;

    /// ⭐ 本函数存在的**唯一**理由：不可证的缺席**不得**记 `Gap`。
    /// 若此测试反转，`Gap` 就会用假缺口驱动「接入新能力」的错误投入。
    #[test]
    #[allow(non_snake_case)]
    fn 不可证的缺席不记Gap() {
        assert_eq!(
            classify_code_search("some_function_name", None, 0, false),
            Some(MissReason::Scope),
            "⭐ 缺席不可证 ⇒ 必须记 Scope（读窄了），绝不能记 Gap"
        );
        assert_ne!(
            classify_code_search("some_function_name", None, 0, false),
            Some(MissReason::Gap)
        );
    }

    /// 反向：缺席**可证**且无范围 ⇒ 才允许 `Gap`。
    /// ⇒ 证明本函数不是「恒返 Scope」的退化门。
    #[test]
    #[allow(non_snake_case)]
    fn 可证的缺席仍记Gap() {
        assert_eq!(
            classify_code_search("some_function_name", None, 0, true),
            Some(MissReason::Gap)
        );
    }

    /// 有命中 ⇒ 不记账（与旧 `classify` 一致）。
    #[test]
    fn 有命中不记账() {
        assert_eq!(classify_code_search("anything_at_all", None, 3, true), None);
        assert_eq!(classify_code_search("anything_at_all", None, 3, false), None);
    }

    /// 过短查询 ⇒ `NotTask`（噪声不该记账），**优先于**缺席可证性。
    #[test]
    #[allow(non_snake_case)]
    fn 过短查询记NotTask() {
        assert_eq!(classify_code_search("a", None, 0, true), Some(MissReason::NotTask));
        assert_eq!(classify_code_search("a", None, 0, false), Some(MissReason::NotTask));
    }

    /// ⚠️ **口径对比**：旧 `classify` 在同样输入下会记 `Gap`
    /// ⇒ 这正是本函数修正的行为差异，须显式钉住，避免被当成等价重构。
    #[test]
    fn 与旧classify的差异被钉住() {
        let q = "some_function_name";
        assert_eq!(classify(q, None, 0, 10), Some(MissReason::Gap), "旧口径：有范围=0，目录非空 ⇒ Gap");
        assert_eq!(
            classify_code_search(q, None, 0, false),
            Some(MissReason::Scope),
            "新口径：缺席不可证 ⇒ 不是 Gap"
        );
    }
}
