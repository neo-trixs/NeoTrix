//! # 检索层 —— 晶体「问自己」的能力
//!
//! ## 定位（`ADR-CRYSTAL-RECALL-PLUGGABLE-2026-10-20.md` §2）
//!
//! 把**召回/检索**做成可插拔后端，**不动存储**：
//! - `NtBm25Index` —— 纯 Rust、零依赖、零外部服务（**默认**）；
//! - `NtFts5Index` —— SQLite **FTS5** 本地索引（语料大时下沉，**仍是本地**，不联网）。
//!
//! 两个后端都**不联网**：检索面 = 晶体自己知道的全部，而不是「再去问外面」
//! （外面 = 登录态/签名/反爬/账号风控 = 熵，见 `BLOCKERS-2026-10-20.md` §2）。
//!
//! ## 为什么两个后端共用同一套分词
//!
//! FTS5 的 `unicode61` 分词器**不切中文**（整句会变成一个 token ⇒ MATCH 必然落空）。
//! ⇒ 索引与查询**都**先过 `nt_tokenize`（CJK bigram），把 token 空格连接后入库。
//! ⇒ 好处：两个后端的**召回语义一致**（可直接对比），且中文可用。
//!
//! ## 规模
//!
//! - BM25：每次检索现算语料分词，**O(总词数)**；语料 ≲ 10 万条够用。
//! - FTS5：索引常驻 `~/.neotrix/crystal_core/crystal_fts.db`，检索 **O(log n)**。
//! - 切换阈值 `FTS5_MIN_CORPUS`；**后端不可用 ⇒ 退回 BM25，但必须可区分**（不静默假装"没命中"）。
//!
//! ## 增量同步（2026-10-21）
//!
//! 此前 `NtFts5Index::sync()` **每次检索前** `DELETE` 全表 + 全量 `INSERT`
//! ⇒ 23.5 万条语料 ⇒ 每次检索几十秒（本地索引库实测已涨到 113MB）。
//!
//! 现在按 **id + 内容指纹** 只更新**变化项**：
//! - 指纹用**既有**的 `nt_essence::content_fingerprint`（纯 FNV-1a，跨进程稳定）
//!   ⇒ 不新造一套哈希（两套哈希 ⇒ 两套口径 ⇒ 必然漂移）；
//! - 指纹口径 = `id \u{1} 正文 \u{1} 领域` —— **只覆盖进索引的字段**：
//!   `last_accessed` / `access_count` / `strength` **不进指纹**
//!   ⇒ 检索命中后刷新热度**不会**造成假变更（否则每次检索都要重写全表，等于没改）；
//! - 旁挂一张 `crystal_index_meta`（`mem_id → fts_rowid + 指纹`）⇒
//!   **变更项** = 「语料里有、索引里没有」∪「指纹对不上」；
//!   **删除项** = 「索引里有、语料里没有（含过期）」⇒ **索引不会留下已删记忆的鬼影**。
//!
//! ### 成本口径（为什么这次改动能把「几十秒」变成「几十毫秒」）
//!
//! 同步成本 = **O(语料字节数)**（哈希）+ **O(变化项数 × 词数)**（分词 + 写索引）。
//! 前者与语料规模成正比但**极快**（FNV-1a ≈ GB/s）；后者只与**变化量**成正比。
//! ⇒ 语料没变 ⇒ **零写入**（走「语料指纹相同」的快路径）。
//!
//! **自洽性探针只能用 O(1)/廉价查询**（实测真库 23.5 万行 / 328MB）：
//! - `SELECT count(*) FROM crystal_memories_fts` ⇒ **4.45 秒**（FTS5 虚表的 count
//!   要全扫内容表）⇒ **绝不能**放请求路径（否则本次改造的收益全被吐回去）；
//! - `SELECT max(rowid) FROM crystal_memories_fts` ⇒ **0.0000 秒**（走 rowid B-tree 的尾）；
//! - `SELECT count(*) FROM crystal_index_meta`（普通表）⇒ **0.6 毫秒**。
//!
//! ⇒ 漂移判据一律用后两者；「FTS 条数 vs meta 条数」的精确比对留给**离线门**
//!   （`plugins/scripts/ops/nt_index_freshness_gate.py`，可以慢）。
//!
//! ### 全量兜底（唯一会重来的场景）
//!
//! `crystal_index_meta` 是**新表**：本次改动之前建的库**没有**它 ⇒
//! FTS 表非空而 meta 表为空 ⇒ 索引状态**不可信**（rowid 对不上）⇒ 一次性全量重建；
//! 之后每次同步都是增量的。判据见 `sync_with_report` 的「全量兜底判据」。

use rusqlite::Connection;
use rusqlite::Statement;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use super::consciousness::{Memory, MemoryType};
use super::nt_essence::content_fingerprint;

/// 一次检索命中 —— 本地检索的结果单元。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtSearchHit {
    /// 命中的记忆 id。
    pub id: String,
    /// 所属领域。
    pub domain: String,
    /// 记忆正文。
    pub content: String,
    /// 记忆类型。
    pub memory_type: MemoryType,
    /// 识海层位（随眠层会被降权）。
    pub depth: super::nt_activation::MemoryDepth,
    /// 相关性得分（BM25 / FTS5 bm25 归一化后）。
    pub score: f64,
    /// 命中时的记忆强度。
    pub strength: f64,
}

/// 语料规模达到此值 ⇒ 优先用 FTS5（本地索引）而不是每次现算 BM25。
pub const FTS5_MIN_CORPUS: usize = 20_000;

/// FTS5 索引库的默认路径。
pub fn default_fts5_path() -> PathBuf {
    super::crystal_root().join("crystal_fts.db")
}

// ═══════════════════════════════════════════════════════════════
// 可观测：索引新鲜度 + 后端报告
// ═══════════════════════════════════════════════════════════════

/// **索引新鲜度** —— 索引与语料之间的差（可观测）。
///
/// ## 为什么必须单独一个结构
///
/// 静默的索引最容易被误读：查不到 ⇒ 到底是「不存在」还是「还没进索引」？
/// ⇒ 检索层必须能说清「索引里有几条 / 上次同步到哪儿 / 语料指纹是多少 /
/// 这次落后了几条」。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NtIndexFreshness {
    /// 索引里当前的条数（同步后）。
    pub indexed: usize,
    /// 本次同步**新增**的条数。
    pub inserted: usize,
    /// 本次同步**更新**的条数（指纹变了 ⇒ 正文被改过）。
    pub updated: usize,
    /// 本次同步判定为「没变」而跳过的条数。
    pub unchanged: usize,
    /// 本次同步从索引里**移除**的条数（语料已删除或已过期）。
    pub removed: usize,
    /// 语料里**过期**（保鲜期到期）而未入索引的条数。
    pub expired_skipped: usize,
    /// **滞后多少条**：本次同步**开始时**索引落后语料的条数（缺失 + 陈旧）。
    ///
    /// 本次同步已把它们补齐 ⇒ **同步之后恒为 0**；
    /// 这个字段回答的是「上一轮之后到现在，语料变了多少条」。
    pub lagging: usize,
    /// 语料指纹（全部存活条目的 `id + 正文 + 领域` 的聚合指纹）。
    pub corpus_fingerprint: String,
    /// 语料里最大的 `last_accessed`（同步时刻）。
    pub max_last_accessed: u64,
    /// 本次是否触发了**全量兜底重建**（一次性代价，见模块头「全量兜底」）。
    pub full_rebuild: bool,
    /// 本次同步完成的 unix 秒。
    pub synced_at: u64,
}

/// 一次检索的**后端报告** —— 后端选择 + 降级原因 + 索引新鲜度。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtRecallReport {
    /// 实际使用的后端（`"bm25"` / `"fts5"`）。
    pub backend: String,
    /// **降级原因**：只有「FTS5 不可用 ⇒ 退回 BM25」才非空。
    ///
    /// 静默降级最危险（会把「换后端了」误读成「没命中」）⇒ 必有。
    pub fallback_reason: Option<String>,
    /// 后端选择的**完整说明**（策略切换也记 ⇒ 事后可复盘「当时为什么用 BM25」）。
    pub backend_note: String,
    /// 索引新鲜度（BM25 无常驻索引 ⇒ `None`）。
    pub freshness: Option<NtIndexFreshness>,
}

/// 进程内**最近一次**检索报告的存放槽。
///
/// 为什么要有这个全局快照：`CrystalConsciousness::search_with_report` 的签名是
/// 既有的 `(Vec<NtSearchHit>, Option<String>)` ⇒ 新鲜度字段塞不进那个元组；
/// ⇒ 用进程内快照把「上次同步了多少条 / 滞后多少条」暴露出来，
/// 调用方在 `search_with_report` 之后读一次 `NtRecallIndex::last_report()` 即可。
fn report_slot() -> &'static RwLock<Option<NtRecallReport>> {
    static SLOT: OnceLock<RwLock<Option<NtRecallReport>>> = OnceLock::new();
    SLOT.get_or_init(|| RwLock::new(None))
}

/// unix 秒（与 `consciousness::timestamp_now` 同口径；那个是私有的，此处不跨模块取）。
fn unix_now() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// 轻量分词 —— ASCII 词按边界切；CJK 连续段切成**字符二元组**（bigram）。
///
/// **不引分词器依赖**：CJK 没有空格，按空格切会把整句当一个词 ⇒ 中文检索必失效。
/// bigram 是无依赖场景下的标准折中（「意识」「识海」能命中「意识架构」「识海四层」）。
///
/// bigram 会让 1 字词命中很多文档 ⇒ 该词的打分被 `idf` 压低（罕见度权重），
/// 这正是期望行为（「的」不该和专有名词同权）。
pub fn nt_tokenize(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut ascii = String::new();
    let mut cjk: Vec<char> = Vec::new();

    for ch in text.chars() {
        if is_cjk_char(ch) {
            flush_ascii(&mut out, &mut ascii);
            cjk.push(ch);
        } else if ch.is_alphanumeric() {
            flush_cjk(&mut out, &mut cjk);
            ascii.push(ch.to_ascii_lowercase());
        } else {
            flush_ascii(&mut out, &mut ascii);
            flush_cjk(&mut out, &mut cjk);
        }
    }
    flush_ascii(&mut out, &mut ascii);
    flush_cjk(&mut out, &mut cjk);
    out
}

/// 是否是 CJK 统一表意文字（含扩展 A / 兼容表意文字）。
fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F
    )
}

fn flush_ascii(out: &mut Vec<String>, ascii: &mut String) {
    if !ascii.is_empty() {
        out.push(std::mem::take(ascii));
    }
}

fn flush_cjk(out: &mut Vec<String>, cjk: &mut Vec<char>) {
    if cjk.len() == 1 {
        out.push(cjk[0].to_string());
    } else {
        for w in cjk.windows(2) {
            out.push(w.iter().collect());
        }
    }
    cjk.clear();
}

// ═══════════════════════════════════════════════════════════════
// 后端一：BM25（纯内存，零依赖）
// ═══════════════════════════════════════════════════════════════

/// BM25 索引（**在内存里现算**）。
///
/// 打分：BM25 简化版（`k1=1.2`, `b=0.75`）× 强度加成 × 访问热度加成 × 随眠降权。
#[derive(Debug, Default)]
pub struct NtBm25Index {
    docs: Vec<Bm25Doc>,
}

#[derive(Debug)]
struct Bm25Doc {
    id: String,
    domain: String,
    content: String,
    mtype: MemoryType,
    depth: super::nt_activation::MemoryDepth,
    strength: f64,
    access_count: u32,
    tokens: Vec<String>,
    freq: HashMap<String, f64>,
}

impl NtBm25Index {
    /// 由记忆集合建索引（单趟扫描，O(总词数)）。
    pub fn build(memories: &HashMap<String, Memory>) -> Self {
        let mut docs: Vec<Bm25Doc> = Vec::with_capacity(memories.len());
        for m in memories.values() {
            if m.expired {
                continue; // 过期 ⇒ 不在当前意识里 ⇒ 不该被检索到
            }
            let mut tokens = nt_tokenize(&m.content);
            tokens.extend(nt_tokenize(&m.domain));
            let mut freq: HashMap<String, f64> = HashMap::new();
            for t in &tokens {
                *freq.entry(t.clone()).or_insert(0.0) += 1.0;
            }
            docs.push(Bm25Doc {
                id: m.id.clone(),
                domain: m.domain.clone(),
                content: m.content.clone(),
                mtype: m.memory_type.clone(),
                depth: m.depth,
                strength: m.strength,
                access_count: m.access_count,
                tokens,
                freq,
            });
        }
        Self { docs }
    }

    /// 语料规模（已索引条数）。
    pub fn len(&self) -> usize {
        self.docs.len()
    }

    /// 自由文本检索。
    pub fn search(&self, query: &str, limit: usize) -> Vec<NtSearchHit> {
        let q_tokens = nt_tokenize(query);
        if q_tokens.is_empty() || limit == 0 || self.docs.is_empty() {
            return Vec::new();
        }
        let n = self.docs.len() as f64;
        let mut df: HashMap<String, f64> = HashMap::new();
        for d in &self.docs {
            let mut seen: HashSet<&str> = HashSet::new();
            for t in &d.tokens {
                if seen.insert(t.as_str()) {
                    *df.entry(t.clone()).or_insert(0.0) += 1.0;
                }
            }
        }
        let avgdl = self.docs.iter().map(|d| d.tokens.len() as f64).sum::<f64>() / n;

        const K1: f64 = 1.2;
        const B: f64 = 0.75;
        let mut hits: Vec<NtSearchHit> = Vec::new();
        for d in &self.docs {
            let dl = d.tokens.len() as f64;
            let mut score = 0.0f64;
            for qt in &q_tokens {
                let f = d.freq.get(qt).copied().unwrap_or(0.0);
                if f <= 0.0 {
                    continue;
                }
                let df_q = df.get(qt).copied().unwrap_or(0.0);
                let idf = ((n - df_q + 0.5) / (df_q + 0.5) + 1.0).ln();
                score += idf * (f * (K1 + 1.0)) / (f + K1 * (1.0 - B + B * dl / avgdl.max(1.0)));
            }
            if score <= 0.0 {
                continue;
            }
            score *= (0.5 + 0.5 * d.strength) * (1.0 + 0.05 * (1.0 + d.access_count as f64).ln());
            if d.depth == super::nt_activation::MemoryDepth::DeepSeed {
                score *= 0.6; // 随眠降权（但仍可被找到）
            }
            hits.push(NtSearchHit {
                id: d.id.clone(),
                domain: d.domain.clone(),
                content: d.content.clone(),
                memory_type: d.mtype.clone(),
                depth: d.depth,
                score,
                strength: d.strength,
            });
        }
        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        hits.truncate(limit);
        hits
    }
}

// ═══════════════════════════════════════════════════════════════
// 后端二：SQLite FTS5（本地常驻索引）
// ═══════════════════════════════════════════════════════════════

/// FTS5 本地索引。
///
/// 索引里存的是**分词后**的 token（空格连接）⇒ 与 BM25 后端**同一套分词** ⇒ 召回语义一致。
///
/// ## 增量同步的落地（三张表）
///
/// ```text
/// crystal_memories_fts(id UNINDEXED, tokens, domain)   ← FTS5 虚表（检索用）
/// crystal_index_meta(fts_rowid PK, mem_id UNIQUE, fingerprint, last_accessed, synced_at)
/// crystal_index_state(id PK=1, corpus_fingerprint, corpus_count, synced_at)
/// ```
///
/// - `meta` 是**逐条**的状态（`mem_id → 指纹 + FTS 行号`）⇒ 用来算「变化项 / 删除项」；
/// - `state` 是**整库**的状态（语料指纹）⇒ 用来走「语料没变 ⇒ 零写入」的快路径；
/// - `fts_rowid` = FTS5 虚表那一行的 rowid ⇒ **按 rowid 删**是 O(log n)
///   （FTS5 虚表没有 `id` 上的索引，`WHERE id=?` 会全表扫 ⇒ 不用）。
#[derive(Debug)]
pub struct NtFts5Index {
    conn: Connection,
    indexed: usize,
    freshness: NtIndexFreshness,
}

/// 单条记忆的**内容指纹** —— 口径 = `id \u{1} 正文 \u{1} 领域`。
///
/// 只覆盖**进索引的字段**：`last_accessed` / `access_count` / `strength` / `depth`
/// **不进指纹** ⇒ 检索命中后刷新热度**不会**造成假变更
/// （若把热度算进指纹 ⇒ 每次检索都要重写全表 ⇒ 等于没做增量）。
///
/// 用**既有**的 `nt_essence::content_fingerprint`（纯 FNV-1a，跨进程稳定）
/// ⇒ 不新造一套哈希：两套哈希 ⇒ 两套口径 ⇒ 必然漂移。
fn item_fingerprint(m: &Memory) -> String {
    let mut key = String::with_capacity(m.id.len() + m.content.len() + m.domain.len() + 2);
    key.push_str(&m.id);
    key.push('\u{1}');
    key.push_str(&m.content);
    key.push('\u{1}');
    key.push_str(&m.domain);
    content_fingerprint(&key)
}

/// 指纹串（16 位十六进制）⇒ `u64`，用于**顺序无关**的聚合。
fn fingerprint_u64(fp: &str) -> u64 {
    u64::from_str_radix(fp, 16).unwrap_or(0)
}

/// 语料的一次扫描结果（指纹 + 存活条数 + 最大 `last_accessed`）。
struct CorpusScan {
    fingerprint: String,
    live_count: usize,
    max_last_accessed: u64,
}

/// 扫一遍语料，算出**聚合指纹**。
///
/// ## 口径（为什么这样聚合）
///
/// 聚合 = 「全部存活条目的单条指纹按 `u64` **求和**」⇒ **顺序无关**
/// （`HashMap` 的迭代顺序每次进程都不同 ⇒ 求和不能用顺序敏感的串联哈希）。
///
/// ## 漏检概率
///
/// 单条变更 ⇒ 聚合变化量 = `新指纹 - 旧指纹`（随机 64 位 ⇒ 撞零概率 ≈ 2⁻⁶⁴）；
/// 多条同时变更要恰好抵消才漏检 ⇒ 概率同阶。
/// ⇒ 这是**工程启发式**（不是密码学承诺），但足以做「要不要做增量」的快路径判据。
fn scan_corpus(memories: &HashMap<String, Memory>) -> CorpusScan {
    let mut sum: u64 = 0;
    let mut live_count: usize = 0;
    let mut max_last_accessed: u64 = 0;
    for m in memories.values() {
        if m.expired {
            continue; // 过期 ⇒ 不在索引里 ⇒ 不参与指纹（否则每次过期都会触发全量 diff）
        }
        sum = sum.wrapping_add(fingerprint_u64(&item_fingerprint(m)));
        live_count += 1;
        max_last_accessed = max_last_accessed.max(m.last_accessed);
    }
    CorpusScan {
        fingerprint: content_fingerprint(&format!("{live_count}:{sum:016x}")),
        live_count,
        max_last_accessed,
    }
}

impl NtFts5Index {
    /// 打开（或创建）索引库。
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("建索引目录失败: {e}"))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("打开 FTS5 库失败: {e}"))?;
        conn.execute_batch(
            "CREATE VIRTUAL TABLE IF NOT EXISTS crystal_memories_fts USING fts5(
                id UNINDEXED,
                tokens,
                domain,
                tokenize='unicode61'
             );
             CREATE TABLE IF NOT EXISTS crystal_index_meta (
                fts_rowid INTEGER PRIMARY KEY,
                mem_id TEXT NOT NULL UNIQUE,
                fingerprint TEXT NOT NULL,
                last_accessed INTEGER NOT NULL,
                synced_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS crystal_index_state (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                corpus_fingerprint TEXT NOT NULL,
                corpus_count INTEGER NOT NULL,
                synced_at INTEGER NOT NULL
             );",
        )
        .map_err(|e| format!("建 FTS5 表失败: {e}"))?;
        let mut idx = Self {
            conn,
            indexed: 0,
            freshness: NtIndexFreshness::default(),
        };
        // 开库时读回「上次同步了多少条」⇒ 进程重启后也不谎报 indexed=0
        idx.indexed = idx.stored_state()?.map(|s| s.1).unwrap_or(0);
        Ok(idx)
    }

    /// 已索引条数。
    pub fn len(&self) -> usize {
        self.indexed
    }

    /// 是否为空（无条目）。
    pub fn is_empty(&self) -> bool {
        self.indexed == 0
    }

    /// **上次同步的新鲜度快照**。
    pub fn freshness(&self) -> &NtIndexFreshness {
        &self.freshness
    }

    /// 读 `crystal_index_state` 那一行（`None` = 从没同步过）。
    fn stored_state(&self) -> Result<Option<(String, usize)>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT corpus_fingerprint, corpus_count FROM crystal_index_state WHERE id = 1",
            )
            .map_err(|e| format!("准备读状态失败: {e}"))?;
        let mut rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, usize>(1)?)))
            .map_err(|e| format!("读状态失败: {e}"))?;
        match rows.next() {
            Some(Ok(v)) => Ok(Some(v)),
            Some(Err(e)) => Err(format!("读状态行失败: {e}")),
            None => Ok(None),
        }
    }

    /// **全量同步**语料 —— **兼容旧调用方**的薄封装（内部走增量）。
    ///
    /// 语义变化（有意）：返回值从「语料条数」改成「**索引里的条数**」
    /// （旧实现把过期记忆也算了进去 ⇒ 报出来的数比实际可检索的大）。
    pub fn sync(&mut self, memories: &HashMap<String, Memory>) -> Result<usize, String> {
        let report = self.sync_with_report(memories)?;
        Ok(report.indexed)
    }

    /// **增量同步**语料 —— 只更新**变化项**，并返回**新鲜度**。
    ///
    /// ## 流程（与模块头「增量同步」一节一一对应）
    ///
    /// 1. 扫一遍语料 ⇒ 聚合指纹 + 存活条数 + 最大 `last_accessed`；
    /// 2. **快路径**：聚合指纹 == 库里记的指纹 ⇒ 语料没变 ⇒ **零写入**（直接返回）；
    /// 3. 慢路径：读 `crystal_index_meta`（逐条指纹 + FTS rowid）
    ///    ⇒ 算出「变化项 / 删除项」⇒ 只写这些；
    /// 4. 写回 `crystal_index_state`（新的聚合指纹）。
    ///
    /// ## 全量兜底
    ///
    /// FTS 表非空而 meta 表为空 ⇒ 本次改动之前建的库（没有 meta 表）
    /// ⇒ 索引状态不可信 ⇒ **一次性全量重建**（`full_rebuild = true` 会记进报告）。
    pub fn sync_with_report(
        &mut self,
        memories: &HashMap<String, Memory>,
    ) -> Result<NtIndexFreshness, String> {
        let now = unix_now();
        let scan = scan_corpus(memories);

        // ── 快路径：语料指纹没变 ⇒ 索引必然是新的 ⇒ 零写入 ──
        // 快路径也要**自证**：三处视图（FTS 虚表 / meta / state）必须对得上，
        // 否则「语料没变」会掩盖「索引已被外力改坏」⇒ 增量同步直接跳过 ⇒ 漏召回。
        // 自证只能用**廉价探针**：
        //   实测真库（23.5 万行 / 328MB）`SELECT count(*) FROM crystal_memories_fts`
        //   要 **4.45 秒**（FTS5 虚表的 count 要全扫内容表）⇒ 放请求路径上
        //   等于把本次改造的收益全部吐回去。
        //   ⇒ 改用 `max(rowid)`（走 rowid B-tree 的尾 ⇒ **O(1)**）＋
        //     meta 普通表的 `count(*)`（实测 23.5 万行 **0.6ms**）。
        if let Some((stored_fp, stored_count)) = self.stored_state()? {
            if stored_fp == scan.fingerprint {
                let meta_rows = self.meta_row_count()?;
                let fts_max = self.fts_max_rowid()?;
                let meta_max = self.meta_max_rowid()?;
                if meta_rows == stored_count && fts_max == meta_max {
                    let mut f = self.freshness.clone();
                    f.indexed = stored_count;
                    f.inserted = 0;
                    f.updated = 0;
                    f.unchanged = scan.live_count;
                    f.removed = 0;
                    f.expired_skipped = memories.len().saturating_sub(scan.live_count);
                    f.lagging = 0; // 语料没变 ⇒ 没落后
                    f.full_rebuild = false; // 快路径**不做**重建（别继承上一轮的全量标记）
                    f.corpus_fingerprint = scan.fingerprint.clone();
                    f.max_last_accessed = scan.max_last_accessed;
                    f.synced_at = now;
                    self.freshness = f.clone();
                    self.indexed = stored_count;
                    return Ok(f);
                }
            }
        }

        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("开事务失败: {e}"))?;

        // ── 读逐条状态 ──
        let mut meta: HashMap<String, (i64, String)> = HashMap::new();
        {
            let mut stmt = tx
                .prepare("SELECT mem_id, fts_rowid, fingerprint FROM crystal_index_meta")
                .map_err(|e| format!("准备读元数据失败: {e}"))?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })
                .map_err(|e| format!("读元数据失败: {e}"))?;
            for row in rows {
                let (id, rowid, fp) = row.map_err(|e| format!("读元数据行失败: {e}"))?;
                meta.insert(id, (rowid, fp));
            }
        }

        // ── 全量兜底判据：FTS 表的「尾」与 meta 的「尾」对不上 ⇒ 索引状态不可信 ──
        // 只用**廉价探针**（`max(rowid)`，O(1)）—— 理由见快路径的注释。
        // 对不上的三种情形：
        //   ① FTS 有行、meta 没有 ⇒ 老库（本次改动之前建的）⇒ 必须全量重建；
        //   ② meta 有行、FTS 没有 ⇒ FTS 表被清空 ⇒ 重建；
        //   ③ 两边尾不等 ⇒ 一边的行号对不上 ⇒ 重建。
        let fts_max: Option<i64> = tx
            .query_row("SELECT max(rowid) FROM crystal_memories_fts", [], |r| {
                r.get(0)
            })
            .map_err(|e| format!("数 FTS 最大 rowid 失败: {e}"))?;
        let meta_max = meta.values().map(|(rowid, _)| *rowid).max();
        let full_rebuild = fts_max != meta_max;
        if full_rebuild {
            tx.execute("DELETE FROM crystal_memories_fts", [])
                .map_err(|e| format!("清 FTS 表失败: {e}"))?;
            tx.execute("DELETE FROM crystal_index_meta", [])
                .map_err(|e| format!("清元数据失败: {e}"))?;
            meta.clear();
        }

        let mut inserted = 0usize;
        let mut updated = 0usize;
        let mut unchanged = 0usize;
        let mut removed = 0usize;
        let mut expired_skipped = 0usize;
        let mut live: HashSet<&str> = HashSet::with_capacity(memories.len());

        {
            let mut ins = tx
                .prepare(
                    "INSERT INTO crystal_memories_fts (id, tokens, domain) VALUES (?1, ?2, ?3)",
                )
                .map_err(|e| format!("准备插入失败: {e}"))?;
            let mut del = tx
                .prepare("DELETE FROM crystal_memories_fts WHERE rowid = ?1")
                .map_err(|e| format!("准备删除失败: {e}"))?;
            let mut meta_ins = tx
                .prepare(
                    "INSERT INTO crystal_index_meta
                     (fts_rowid, mem_id, fingerprint, last_accessed, synced_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )
                .map_err(|e| format!("准备写元数据失败: {e}"))?;
            let mut meta_upd = tx
                .prepare(
                    "UPDATE crystal_index_meta
                     SET fts_rowid = ?1, fingerprint = ?2, last_accessed = ?3, synced_at = ?4
                     WHERE mem_id = ?5",
                )
                .map_err(|e| format!("准备改元数据失败: {e}"))?;

            for m in memories.values() {
                if m.expired {
                    expired_skipped += 1;
                    continue; // 过期的记忆**不进索引**；已入索引的会在下面的删除趟里被清掉
                }
                let fp = item_fingerprint(m);
                live.insert(m.id.as_str());
                match meta.get(&m.id) {
                    Some((rowid, old_fp)) if *old_fp == fp => {
                        unchanged += 1; // 没变 ⇒ 零写入
                    }
                    Some((rowid, _old_fp)) => {
                        // 变了 ⇒ 删旧行 + 插新行（指纹只覆盖「进索引的字段」）
                        del.execute(rusqlite::params![rowid])
                            .map_err(|e| format!("删旧行失败: {e}"))?;
                        let new_rowid = insert_fts_row(&tx, &mut ins, m)?;
                        meta_upd
                            .execute(rusqlite::params![
                                new_rowid,
                                fp,
                                m.last_accessed as i64,
                                now as i64,
                                m.id
                            ])
                            .map_err(|e| format!("改元数据失败: {e}"))?;
                        updated += 1;
                    }
                    None => {
                        let new_rowid = insert_fts_row(&tx, &mut ins, m)?;
                        meta_ins
                            .execute(rusqlite::params![
                                new_rowid,
                                m.id,
                                fp,
                                m.last_accessed as i64,
                                now as i64
                            ])
                            .map_err(|e| format!("写元数据失败: {e}"))?;
                        inserted += 1;
                    }
                }
            }

            // ── 删除趟：索引里有、语料里没有（含过期）⇒ 从索引里移除 ──
            for (id, (rowid, _fp)) in meta.iter() {
                if !live.contains(id.as_str()) {
                    del.execute(rusqlite::params![rowid])
                        .map_err(|e| format!("删过期行失败: {e}"))?;
                    tx.execute(
                        "DELETE FROM crystal_index_meta WHERE mem_id = ?1",
                        rusqlite::params![id],
                    )
                    .map_err(|e| format!("删元数据失败: {e}"))?;
                    removed += 1;
                }
            }
        }

        let indexed = inserted + updated + unchanged;
        tx.execute(
            "INSERT OR REPLACE INTO crystal_index_state (id, corpus_fingerprint, corpus_count, synced_at)
             VALUES (1, ?1, ?2, ?3)",
            rusqlite::params![scan.fingerprint, indexed as i64, now as i64],
        )
        .map_err(|e| format!("写状态失败: {e}"))?;

        tx.commit().map_err(|e| format!("提交失败: {e}"))?;

        self.indexed = indexed;
        let report = NtIndexFreshness {
            indexed,
            inserted,
            updated,
            unchanged,
            removed,
            expired_skipped,
            lagging: inserted + updated, // 本次同步前落后语料的条数
            corpus_fingerprint: scan.fingerprint,
            max_last_accessed: scan.max_last_accessed,
            full_rebuild,
            synced_at: now,
        };
        self.freshness = report.clone();
        Ok(report)
    }

    /// `crystal_index_meta` 的条数（普通表 `count(*)` ⇒ 实测 23.5 万行 **0.6ms**）。
    fn meta_row_count(&self) -> Result<usize, String> {
        let n: i64 = self
            .conn
            .query_row("SELECT count(*) FROM crystal_index_meta", [], |r| r.get(0))
            .map_err(|e| format!("数元数据失败: {e}"))?;
        Ok(n.max(0) as usize)
    }

    /// FTS5 虚表的最大 rowid（**O(1)**：`max(rowid)` 走 rowid B-tree 的尾）。
    ///
    /// **不用 `count(*)`**：实测真库（23.5 万行 / 328MB）`count(*)` 要 **4.45 秒**
    /// （FTS5 虚表的 count 要全扫内容表）⇒ 放请求路径上等于把本次改造的收益吐回去。
    fn fts_max_rowid(&self) -> Result<Option<i64>, String> {
        let v: Option<i64> = self
            .conn
            .query_row("SELECT max(rowid) FROM crystal_memories_fts", [], |r| {
                r.get(0)
            })
            .map_err(|e| format!("数 FTS 最大 rowid 失败: {e}"))?;
        Ok(v)
    }

    /// `crystal_index_meta` 的最大 `fts_rowid`（**O(1)**：该列是本表 rowid 的别名）。
    fn meta_max_rowid(&self) -> Result<Option<i64>, String> {
        let v: Option<i64> = self
            .conn
            .query_row("SELECT max(fts_rowid) FROM crystal_index_meta", [], |r| {
                r.get(0)
            })
            .map_err(|e| format!("数元数据最大 rowid 失败: {e}"))?;
        Ok(v)
    }

    /// 自由文本检索（FTS5 `MATCH` + `bm25()` 排序）。
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<NtSearchHit>, String> {
        let terms: Vec<String> = nt_tokenize(query)
            .into_iter()
            .map(|t| format!("\"{}\"", t.replace('"', "")))
            .filter(|t| t.len() > 2)
            .collect();
        if terms.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        let match_expr = terms.join(" OR ");
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, domain, bm25(crystal_memories_fts) AS rank
                 FROM crystal_memories_fts
                 WHERE crystal_memories_fts MATCH ?1
                 ORDER BY rank
                 LIMIT ?2",
            )
            .map_err(|e| format!("准备查询失败: {e}"))?;
        let rows = stmt
            .query_map(rusqlite::params![match_expr, limit as i64], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, f64>(2)?,
                ))
            })
            .map_err(|e| format!("查询失败: {e}"))?;

        let mut out: Vec<NtSearchHit> = Vec::new();
        for row in rows {
            let (id, domain, rank) = row.map_err(|e| format!("读行失败: {e}"))?;
            // bm25() 返回**负值**（越小越相关）⇒ 取反并归一化到正分
            let score = (-rank).max(0.0);
            out.push(NtSearchHit {
                id: id.clone(),
                domain: domain.clone(),
                content: String::new(), // FTS5 不回传正文（省 IO）；调用方按 id 回填
                memory_type: MemoryType::Fact,
                depth: super::nt_activation::MemoryDepth::Active,
                score,
                strength: 1.0,
            });
        }
        Ok(out)
    }
}

/// 往 FTS5 虚表插一行，返回它的 rowid。
///
/// 为什么自己拿 rowid：`crystal_index_meta` 要按 rowid 定位并删除这一行
/// （FTS5 虚表的 `id` 列是 UNINDEXED ⇒ 按 `id` 查会全表扫）。
fn insert_fts_row(
    tx: &rusqlite::Transaction,
    stmt: &mut Statement,
    m: &Memory,
) -> Result<i64, String> {
    let mut tokens = nt_tokenize(&m.content);
    tokens.extend(nt_tokenize(&m.domain));
    stmt.execute(rusqlite::params![&m.id, tokens.join(" "), &m.domain])
        .map_err(|e| format!("插入失败: {e}"))?;
    Ok(tx.last_insert_rowid())
}

// ═══════════════════════════════════════════════════════════════
// 统一入口
// ═══════════════════════════════════════════════════════════════

/// 检索后端（可插拔）。
#[derive(Debug)]
pub enum NtRecallIndex {
    /// 内存 BM25（默认，零依赖零外部）。
    Bm25(NtBm25Index),
    /// 本地 SQLite FTS5（语料大时下沉）。
    Fts5(NtFts5Index),
}

impl NtRecallIndex {
    /// 按语料规模选后端；FTS5 **不可用时退回 BM25**（但会记下原因，不静默）。
    ///
    /// ## 与 `build_with_report` 的关系
    ///
    /// 这是**既有签名**（`CrystalConsciousness::search_with_report` 调它）⇒
    /// 保持不变；完整报告（含新鲜度）走 `build_with_report`。
    pub fn build(memories: &HashMap<String, Memory>, prefer_fts5: bool) -> (Self, Option<String>) {
        let (index, report) = Self::build_with_report(memories, prefer_fts5);
        (index, report.fallback_reason)
    }

    /// **按策略**选后端 + 给出完整报告（后端 / 降级原因 / 索引新鲜度）。
    ///
    /// ## 策略口径（三条，缺一不可）
    ///
    /// 1. 语料 `< FTS5_MIN_CORPUS` ⇒ **BM25**（现算分词比维护索引更划算）；
    /// 2. 语料 `>= FTS5_MIN_CORPUS` ⇒ **FTS5**（下沉到本地常驻索引）；
    /// 3. FTS5 **不可用**（开库失败 / 同步失败）⇒ 退回 BM25，
    ///    且**降级原因必须可观测**（`fallback_reason`）—— 静默降级会把
    ///    「换后端了」误读成「没命中」。
    ///
    /// `prefer_fts5` 只是**许可**（调用方可以强制不用 FTS5），**不覆盖**策略：
    /// 小语料即使被许可也仍走 BM25（阈值就是策略本身）。
    pub fn build_with_report(
        memories: &HashMap<String, Memory>,
        prefer_fts5: bool,
    ) -> (Self, NtRecallReport) {
        Self::build_with_report_at(memories, prefer_fts5, &default_fts5_path())
    }

    /// 同 `build_with_report`，但**显式指定**索引库路径（测试用：可指向坏路径 ⇒ 验降级）。
    pub fn build_with_report_at(
        memories: &HashMap<String, Memory>,
        prefer_fts5: bool,
        fts_path: &Path,
    ) -> (Self, NtRecallReport) {
        let (index, report) = Self::build_inner(memories, prefer_fts5, fts_path);
        Self::record_report(&report);
        (index, report)
    }

    /// 建索引本体（不记快照）。
    fn build_inner(
        memories: &HashMap<String, Memory>,
        prefer_fts5: bool,
        fts_path: &Path,
    ) -> (Self, NtRecallReport) {
        let corpus = memories.len();
        let policy_fts5 = corpus >= FTS5_MIN_CORPUS;

        if !prefer_fts5 || !policy_fts5 {
            let note = if !policy_fts5 {
                format!("语料 {corpus} 条 < 阈值 {FTS5_MIN_CORPUS} ⇒ 策略选 BM25")
            } else {
                format!("调用方未许可 FTS5 ⇒ 语料 {corpus} 条也用 BM25")
            };
            let report = NtRecallReport {
                backend: "bm25".to_string(),
                fallback_reason: None, // 策略切换**不是**降级
                backend_note: note,
                freshness: None, // BM25 无常驻索引 ⇒ 没有「新鲜度」可言
            };
            return (NtRecallIndex::Bm25(NtBm25Index::build(memories)), report);
        }

        match NtFts5Index::open(fts_path) {
            Ok(mut idx) => match idx.sync_with_report(memories) {
                Ok(fresh) => {
                    let report = NtRecallReport {
                        backend: "fts5".to_string(),
                        fallback_reason: None,
                        backend_note: format!(
                            "语料 {corpus} 条 ≥ 阈值 {FTS5_MIN_CORPUS} ⇒ 策略选 FTS5（增量同步后索引 {} 条）",
                            fresh.indexed
                        ),
                        freshness: Some(fresh),
                    };
                    (NtRecallIndex::Fts5(idx), report)
                }
                Err(e) => {
                    let report = NtRecallReport {
                        backend: "bm25".to_string(),
                        fallback_reason: Some(format!("FTS5 同步失败，退回 BM25: {e}")),
                        backend_note: format!("FTS5 同步失败 ⇒ 退回 BM25: {e}"),
                        freshness: None,
                    };
                    (NtRecallIndex::Bm25(NtBm25Index::build(memories)), report)
                }
            },
            Err(e) => {
                let report = NtRecallReport {
                    backend: "bm25".to_string(),
                    fallback_reason: Some(format!("FTS5 不可用，退回 BM25: {e}")),
                    backend_note: format!("FTS5 不可用 ⇒ 退回 BM25: {e}"),
                    freshness: None,
                };
                (NtRecallIndex::Bm25(NtBm25Index::build(memories)), report)
            }
        }
    }

    /// **进程内最近一次**检索的后端报告（快照）。
    ///
    /// 为什么需要它：`CrystalConsciousness::search_with_report` 的返回是既有的
    /// `(Vec<NtSearchHit>, Option<String>)` ⇒ 新鲜度字段塞不进去；
    /// ⇒ 调用方在检索之后读一次本快照即可拿到「上次同步了多少条 / 滞后多少条」。
    pub fn last_report() -> Option<NtRecallReport> {
        report_slot()
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// 记下本次的后端报告（进程内快照）。
    fn record_report(report: &NtRecallReport) {
        let mut slot = report_slot().write().unwrap_or_else(|e| e.into_inner());
        *slot = Some(report.clone());
    }

    /// 后端名（可观测）。
    pub fn backend_name(&self) -> &'static str {
        match self {
            NtRecallIndex::Bm25(_) => "bm25",
            NtRecallIndex::Fts5(_) => "fts5",
        }
    }

    /// 语料规模。
    pub fn len(&self) -> usize {
        match self {
            NtRecallIndex::Bm25(i) => i.len(),
            NtRecallIndex::Fts5(i) => i.len(),
        }
    }

    /// 是否为空（无条目）。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// **索引新鲜度**（BM25 无常驻索引 ⇒ `None`）。
    pub fn freshness(&self) -> Option<&NtIndexFreshness> {
        match self {
            NtRecallIndex::Bm25(_) => None,
            NtRecallIndex::Fts5(i) => Some(i.freshness()),
        }
    }

    /// 自由文本检索。
    pub fn search(&self, query: &str, limit: usize) -> Vec<NtSearchHit> {
        match self {
            NtRecallIndex::Bm25(i) => i.search(query, limit),
            NtRecallIndex::Fts5(i) => i.search(query, limit).unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_crystal_core::nt_activation::MemoryDepth;

    fn mem(id: &str, content: &str, domain: &str) -> Memory {
        Memory {
            id: id.to_string(),
            content: content.to_string(),
            memory_type: MemoryType::Fact,
            domain: domain.to_string(),
            strength: 1.0,
            confidence: 0.8,
            importance: 0.8,
            connections: Vec::new(),
            depth: MemoryDepth::Active,
            vars: crate::l5_cognition::nt_crystal_core::NtMemoryVars::default(),
            evidence_weight: 1.0,
            inferred_ratio: 0.0,
            semi_life: 0,
            expired: false,
            affect: Default::default(),
            created_at: 0,
            last_accessed: 0,
            access_count: 0,
        }
    }

    fn corpus() -> HashMap<String, Memory> {
        let mut m = HashMap::new();
        m.insert(
            "M-1".to_string(),
            mem(
                "M-1",
                "激活得分等于六项因子之和：显著性、情绪强度、目标相关",
                "activation",
            ),
        );
        m.insert(
            "M-2".to_string(),
            mem("M-2", "完全无关的金融数据：利率与汇率", "finance"),
        );
        m.insert(
            "M-3".to_string(),
            mem(
                "M-3",
                "识海四层：当前意识、活跃意识、自我世界模型、深层种子",
                "haishai",
            ),
        );
        m
    }

    #[test]
    fn test_tokenizer_cjk_bigram() {
        let t = nt_tokenize("激活得分");
        assert!(
            t.contains(&"激活".to_string()),
            "应有 bigram 激活，实际={:?}",
            t
        );
        assert!(
            t.contains(&"得分".to_string()),
            "应有 bigram 得分，实际={:?}",
            t
        );
        let a = nt_tokenize("hello world");
        assert!(a.contains(&"hello".to_string()));
    }

    #[test]
    fn test_bm25_finds_cjk_and_ranks_first() {
        let idx = NtBm25Index::build(&corpus());
        let hits = idx.search("识海四层", 5);
        assert!(!hits.is_empty(), "中文查询必须有命中");
        assert_eq!(hits[0].id, "M-3", "相关文档必须排第一");
    }

    #[test]
    fn test_bm25_excludes_expired() {
        let mut c = corpus();
        if let Some(m) = c.get_mut("M-1") {
            m.expired = true;
        }
        let idx = NtBm25Index::build(&c);
        let hits = idx.search("激活得分", 5);
        assert!(
            hits.iter().all(|h| h.id != "M-1"),
            "过期记忆不该被检索到，实际={:?}",
            hits.iter().map(|h| &h.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn test_fts5_backend_roundtrip() {
        let dir = std::env::temp_dir().join(format!("nt-recall-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("tmp dir");
        let path = dir.join("t.db");
        let mut idx = NtFts5Index::open(&path).expect("open");
        idx.sync(&corpus()).expect("sync");
        let hits = idx.search("识海四层", 5).expect("search");
        assert!(!hits.is_empty(), "FTS5 必须能命中中文");
        assert!(
            hits[0].id.starts_with('M'),
            "命中 id 形如 M-xxx，实际={}",
            hits[0].id
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_fts5_and_bm25_agree_on_relevance() {
        // 同一套分词 ⇒ 两个后端对同一查询应给出**一致的命中集合**
        let dir = std::env::temp_dir().join(format!("nt-recall2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("tmp dir");
        let mut fts = NtFts5Index::open(&dir.join("t.db")).expect("open");
        fts.sync(&corpus()).expect("sync");
        let bm = NtBm25Index::build(&corpus());
        let a: Vec<String> = bm.search("识海四层", 5).into_iter().map(|h| h.id).collect();
        let b: Vec<String> = fts
            .search("识海四层", 5)
            .expect("search")
            .into_iter()
            .map(|h| h.id)
            .collect();
        assert_eq!(a, b, "两个后端必须给出相同命中（同一套分词）");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_backend_fallback_is_reported() {
        // 语料小 ⇒ 不用 FTS5；且退回原因必须**可观测**（不静默）
        let (idx, reason) = NtRecallIndex::build(&corpus(), false);
        assert_eq!(idx.backend_name(), "bm25");
        assert!(reason.is_none());
        assert_eq!(idx.len(), 3);
    }

    // ═══════════════════════════════════════════════════════════
    // 增量同步（2026-10-21）
    // ═══════════════════════════════════════════════════════════

    /// 造 n 条语料（阈值夹具 / 性能夹具共用）。
    fn big_corpus(n: usize) -> HashMap<String, Memory> {
        let mut m = HashMap::with_capacity(n);
        for i in 0..n {
            let id = format!("M-{i:06}");
            let content = format!("第{i}条记忆：晶体检索层的增量同步与指纹口径，语料规模测试样本");
            m.insert(id.clone(), mem(&id, &content, "perf"));
        }
        m
    }

    /// 刚好跨过 `FTS5_MIN_CORPUS` 的语料（**只造一次**：20k 条不便宜）。
    fn threshold_corpus() -> &'static HashMap<String, Memory> {
        static C: OnceLock<HashMap<String, Memory>> = OnceLock::new();
        C.get_or_init(|| big_corpus(FTS5_MIN_CORPUS))
    }

    /// 临时目录（带进程 id ⇒ 并行测试互不干扰）。
    fn tmp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nt-recall-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("tmp dir");
        dir
    }

    #[test]
    fn test_incremental_sync_updates_only_changed_items() {
        let dir = tmp_dir("inc");
        let mut idx = NtFts5Index::open(&dir.join("t.db")).expect("open");
        let mut c = corpus();

        // ── 首次：全进索引 ──
        let first = idx.sync_with_report(&c).expect("sync 1");
        assert_eq!(first.inserted, 3, "首次应插入 3 条");
        assert_eq!(first.updated, 0);
        assert_eq!(first.unchanged, 0);
        assert_eq!(first.removed, 0);
        assert_eq!(first.indexed, 3);
        assert_eq!(first.lagging, 3, "首次索引前落后 3 条");
        assert!(!first.corpus_fingerprint.is_empty(), "必须有语料指纹");

        // 旧内容的**判别查询**（改之前必须能命中 ⇒ 否则下面「旧内容不再命中」的判据是假的）。
        // 判据要用**只有旧文才有**的 bigram：CJK 是 bigram 切分，
        // 「六项因子」与「七项因子」共享「项因/因子」⇒ 用「六项」才判别得了。
        let pre = idx.search("六项", 5).expect("search 旧内容");
        assert!(
            pre.iter().any(|h| h.id == "M-1"),
            "改之前旧内容必须能命中（否则判据是假的），实际={:?}",
            pre.iter().map(|h| &h.id).collect::<Vec<_>>()
        );

        // ── 语料没变 ⇒ 零写入 ──
        let second = idx.sync_with_report(&c).expect("sync 2");
        assert_eq!(second.inserted, 0, "没变不该插入");
        assert_eq!(second.updated, 0, "没变不该更新");
        assert_eq!(second.unchanged, 3, "3 条都该判定为未变");
        assert_eq!(second.removed, 0);
        assert_eq!(second.lagging, 0, "没变 ⇒ 不落后");
        assert_eq!(
            second.corpus_fingerprint, first.corpus_fingerprint,
            "语料没变 ⇒ 指纹必须不变"
        );

        // ── 改一条 + 加一条 + 删一条 ⇒ 只动这三条 ──
        if let Some(m) = c.get_mut("M-1") {
            m.content = "激活得分改成七项因子之和：新增了节律项".to_string();
        }
        c.insert(
            "M-4".to_string(),
            mem("M-4", "新增记忆：黄金分割的神经经济学解释", "new"),
        );
        c.remove("M-2");

        let third = idx.sync_with_report(&c).expect("sync 3");
        assert_eq!(third.inserted, 1, "只应新增 1 条");
        assert_eq!(third.updated, 1, "只应更新 1 条");
        assert_eq!(third.unchanged, 1, "M-3 没变 ⇒ 跳过");
        assert_eq!(third.removed, 1, "M-2 被删 ⇒ 必须从索引移除");
        assert_eq!(third.lagging, 2, "同步前落后 2 条（新增 + 陈旧）");
        assert_eq!(third.indexed, 3, "索引里应剩 3 条");
        assert_ne!(
            third.corpus_fingerprint, first.corpus_fingerprint,
            "语料变了 ⇒ 指纹必须变"
        );

        // ── 验收 2 的后半：第二次检索能查到新增内容 ──
        let hits = idx.search("黄金分割", 5).expect("search");
        assert!(
            hits.iter().any(|h| h.id == "M-4"),
            "新增记忆必须可检索，实际={:?}",
            hits.iter().map(|h| &h.id).collect::<Vec<_>>()
        );
        // ── 删除的记忆不留鬼影 ──
        let gone = idx.search("利率", 5).expect("search");
        assert!(
            gone.iter().all(|h| h.id != "M-2"),
            "已删记忆不该还在索引里，实际={:?}",
            gone.iter().map(|h| &h.id).collect::<Vec<_>>()
        );
        // ── 改过的记忆按**新内容**命中 ──
        let updated = idx.search("节律项", 5).expect("search");
        assert!(
            updated.iter().any(|h| h.id == "M-1"),
            "改过的记忆必须按新内容命中"
        );
        // ── 旧内容不该再命中（否则索引里留了旧行）──
        let stale = idx.search("六项", 5).expect("search");
        assert!(
            stale.iter().all(|h| h.id != "M-1"),
            "旧内容不该再命中（索引里留了旧行），实际={:?}",
            stale.iter().map(|h| &h.id).collect::<Vec<_>>()
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_expired_memory_is_removed_from_index() {
        let dir = tmp_dir("expired");
        let mut idx = NtFts5Index::open(&dir.join("t.db")).expect("open");
        let mut c = corpus();
        idx.sync_with_report(&c).expect("sync 1");

        // M-1 过期 ⇒ 不在当前意识里 ⇒ 必须从索引里移除
        if let Some(m) = c.get_mut("M-1") {
            m.expired = true;
        }
        let r = idx.sync_with_report(&c).expect("sync 2");
        assert_eq!(r.removed, 1, "过期的记忆必须从索引移除");
        assert_eq!(r.expired_skipped, 1, "过期的记忆不计入索引");
        assert_eq!(r.indexed, 2);
        let hits = idx.search("激活得分", 5).expect("search");
        assert!(
            hits.iter().all(|h| h.id != "M-1"),
            "过期记忆不该被检索到，实际={:?}",
            hits.iter().map(|h| &h.id).collect::<Vec<_>>()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_legacy_db_without_meta_triggers_one_full_rebuild() {
        // 造一个「本次改动之前」建的库：只有 FTS 表，没有 meta / state
        let dir = tmp_dir("legacy");
        let path = dir.join("legacy.db");
        {
            let conn = rusqlite::Connection::open(&path).expect("open");
            conn.execute_batch(
                "CREATE VIRTUAL TABLE crystal_memories_fts USING fts5(
                    id UNINDEXED, tokens, domain, tokenize='unicode61');
                 INSERT INTO crystal_memories_fts (id, tokens, domain)
                    VALUES ('M-OLD','旧 索引 内容','old');",
            )
            .expect("legacy db");
        }
        let mut idx = NtFts5Index::open(&path).expect("open");
        let r = idx.sync_with_report(&corpus()).expect("sync");
        assert!(r.full_rebuild, "老库没有 meta 表 ⇒ 必须一次性全量兜底");
        assert_eq!(r.inserted, 3, "兜底后应全量插入");
        assert_eq!(r.indexed, 3);
        // 兜底只发生一次
        let r2 = idx.sync_with_report(&corpus()).expect("sync 2");
        assert!(!r2.full_rebuild, "兜底不该反复发生");
        assert_eq!(r2.unchanged, 3);
        assert_eq!(r2.inserted, 0);
        // 老库那条「M-OLD」不该还留在索引里
        let hits = idx.search("旧 索引 内容", 5).expect("search");
        assert!(
            hits.iter().all(|h| h.id != "M-OLD"),
            "兜底重建后不该有旧行残留"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_backend_policy_threshold() {
        // 阈值下 ⇒ BM25（即便调用方许可了 FTS5）；且**策略切换不是降级**
        let dir = tmp_dir("policy");
        let small = big_corpus(FTS5_MIN_CORPUS - 1);
        let (idx, report) =
            NtRecallIndex::build_with_report_at(&small, true, &dir.join("small.db"));
        assert_eq!(idx.backend_name(), "bm25", "阈值下必须走 BM25");
        assert!(
            report.fallback_reason.is_none(),
            "策略切换不是降级，实际={:?}",
            report.fallback_reason
        );
        assert!(
            report.backend_note.contains("BM25"),
            "notes 要说清为什么用 BM25：{}",
            report.backend_note
        );
        drop(small);

        // 阈值上 ⇒ FTS5
        let (idx, report) =
            NtRecallIndex::build_with_report_at(threshold_corpus(), true, &dir.join("big.db"));
        assert_eq!(idx.backend_name(), "fts5", "阈值上必须走 FTS5");
        assert!(report.fallback_reason.is_none());
        let fresh = report.freshness.expect("FTS5 必须给出新鲜度");
        assert_eq!(fresh.indexed, FTS5_MIN_CORPUS);
        assert_eq!(fresh.inserted, FTS5_MIN_CORPUS, "首次全进索引");
        assert_eq!(fresh.lagging, FTS5_MIN_CORPUS);
        assert!(!fresh.corpus_fingerprint.is_empty());
        // 进程内快照能拿到报告（`search_with_report` 的返回塞不下 ⇒ 用快照）。
        // 快照是**进程级**的「最近一次」⇒ 并行测试下可能是**别的**那次构建写的
        // ⇒ 这里只断言**任何**一次构建都该满足的不变量（不依赖顺序 ⇒ 不 flaky）。
        let snap = NtRecallIndex::last_report().expect("快照必须有");
        assert!(
            snap.backend == "bm25" || snap.backend == "fts5",
            "快照后端名非法：{}",
            snap.backend
        );
        assert!(
            snap.backend_note.contains("BM25") || snap.backend_note.contains("FTS5"),
            "快照必须说明后端选择：{}",
            snap.backend_note
        );
        if snap.backend == "fts5" {
            assert!(snap.freshness.is_some(), "FTS5 报告必须带新鲜度");
        } else {
            assert!(snap.freshness.is_none(), "BM25 无常驻索引 ⇒ 没有新鲜度");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_fts5_unavailable_falls_back_to_bm25_with_reason() {
        // 造「FTS5 不可用」：父路径是一个**文件** ⇒ 建索引目录必失败
        let dir = tmp_dir("badpath");
        let blocker = dir.join("not-a-dir");
        std::fs::write(&blocker, b"x").expect("write blocker");
        let bad_path = blocker.join("crystal_fts.db");

        let (idx, report) =
            NtRecallIndex::build_with_report_at(threshold_corpus(), true, &bad_path);
        assert_eq!(idx.backend_name(), "bm25", "FTS5 不可用 ⇒ 必须退回 BM25");
        let reason = report
            .fallback_reason
            .expect("降级原因必须可观测（不许静默）");
        assert!(
            reason.contains("退回 BM25"),
            "原因必须说清退回了 BM25：{}",
            reason
        );
        assert!(
            reason.contains("FTS5"),
            "原因必须说清是 FTS5 出问题了：{}",
            reason
        );
        assert!(
            report.backend_note.contains("退回 BM25"),
            "note 也要说清：{}",
            report.backend_note
        );
        // 退回后检索仍然可用（不是「静默没命中」）
        let hits = idx.search("增量同步", 3);
        assert!(!hits.is_empty(), "退回 BM25 后检索仍须可用");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **性能验收**：10 万条语料下单次检索（含索引维护）< 1s。
    ///
    /// 手动跑：`cargo test -p neotrix --lib nt_recall -- --ignored --nocapture`
    #[test]
    #[ignore = "性能验收：需手动跑（--ignored --nocapture）"]
    fn test_fts5_100k_warm_search_under_1s() {
        use std::time::Instant;
        let dir = tmp_dir("perf");
        let path = dir.join("perf.db");
        let mut corpus = big_corpus(100_000);

        let mut idx = NtFts5Index::open(&path).expect("open");

        // ── 冷建（一次性代价）──
        let t0 = Instant::now();
        let cold = idx.sync_with_report(&corpus).expect("cold sync");
        let cold_ms = t0.elapsed().as_millis();
        assert_eq!(cold.inserted, 100_000, "冷建应全量插入 10 万条");
        drop(idx);

        // ── 暖路径 1：语料没变 ⇒ 零写入 ──
        let mut idx = NtFts5Index::open(&path).expect("reopen");
        let t1 = Instant::now();
        let warm = idx.sync_with_report(&corpus).expect("warm sync");
        let warm_ms = t1.elapsed().as_millis();
        assert_eq!(warm.inserted, 0);
        assert_eq!(warm.updated, 0);
        assert_eq!(warm.lagging, 0);
        drop(idx);

        // ── 暖路径 2：语料变了 20 条（10 改 + 10 增）──
        for i in 0..10 {
            let id = format!("M-{i:06}");
            if let Some(m) = corpus.get_mut(&id) {
                m.content = format!("改动后的第{i}条记忆：增量同步的指纹口径变了");
            }
        }
        for i in 0..10 {
            let id = format!("M-NEW-{i:06}");
            corpus.insert(
                id.clone(),
                mem(&id, &format!("新增记忆{i}：增量补齐测试"), "perf"),
            );
        }
        let mut idx = NtFts5Index::open(&path).expect("reopen 2");
        let t2 = Instant::now();
        let delta = idx.sync_with_report(&corpus).expect("delta sync");
        let delta_ms = t2.elapsed().as_millis();
        assert_eq!(delta.inserted, 10);
        assert_eq!(delta.updated, 10);
        assert_eq!(delta.lagging, 20, "同步前落后 20 条");
        drop(idx);

        // ── 生产路径：单次检索（含索引维护）──
        let t3 = Instant::now();
        let (index, report) = NtRecallIndex::build_with_report_at(&corpus, true, &path);
        let build_ms = t3.elapsed().as_millis();
        let t4 = Instant::now();
        let hits = index.search("增量同步", 10);
        let search_ms = t4.elapsed().as_millis();
        let total_ms = build_ms + search_ms;

        println!("[perf] 冷建索引（10 万条全量插入）: {cold_ms} ms");
        println!(
            "[perf] 暖同步（语料未变 ⇒ 零写入）: {warm_ms} ms (unchanged={} lagging={})",
            warm.unchanged, warm.lagging
        );
        println!(
            "[perf] 增量同步（20 条变更）: {delta_ms} ms (inserted={} updated={} removed={} lagging={})",
            delta.inserted, delta.updated, delta.removed, delta.lagging
        );
        println!("[perf] 生产路径 建索引(含维护) {build_ms} ms ＋ 检索 {search_ms} ms = 单次检索 {total_ms} ms");
        println!(
            "[perf] 命中 {} 条；索引条数={:?}",
            hits.len(),
            report.freshness.as_ref().map(|f| f.indexed)
        );

        assert_eq!(
            report.freshness.as_ref().map(|f| f.indexed),
            Some(corpus.len()),
            "索引条数必须等于语料条数"
        );
        assert!(
            total_ms < 1000,
            "单次检索（含索引维护）必须 < 1s，实际 {total_ms} ms"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
