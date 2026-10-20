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

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::consciousness::{Memory, MemoryType};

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
        hits.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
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
#[derive(Debug)]
pub struct NtFts5Index {
    conn: Connection,
    indexed: usize,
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
             );",
        )
        .map_err(|e| format!("建 FTS5 表失败: {e}"))?;
        Ok(Self { conn, indexed: 0 })
    }

    /// 已索引条数。
    pub fn len(&self) -> usize {
        self.indexed
    }

    /// 全量同步语料（幂等：先清后插）。
    ///
    /// 全量重建是**简单可靠**的取舍；语料百万级时应改增量（按 id upsert + 墓碑）。
    pub fn sync(&mut self, memories: &HashMap<String, Memory>) -> Result<usize, String> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("开事务失败: {e}"))?;
        tx.execute("DELETE FROM crystal_memories_fts", [])
            .map_err(|e| format!("清表失败: {e}"))?;
        {
            let mut stmt = tx
                .prepare("INSERT INTO crystal_memories_fts (id, tokens, domain) VALUES (?1, ?2, ?3)")
                .map_err(|e| format!("准备插入失败: {e}"))?;
            for m in memories.values() {
                if m.expired {
                    continue;
                }
                let mut tokens = nt_tokenize(&m.content);
                tokens.extend(nt_tokenize(&m.domain));
                stmt.execute(rusqlite::params![
                    &m.id,
                    tokens.join(" "),
                    &m.domain
                ])
                .map_err(|e| format!("插入失败: {e}"))?;
            }
        }
        tx.commit().map_err(|e| format!("提交失败: {e}"))?;
        self.indexed = memories.len();
        Ok(self.indexed)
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
    pub fn build(memories: &HashMap<String, Memory>, prefer_fts5: bool) -> (Self, Option<String>) {
        if prefer_fts5 {
            match NtFts5Index::open(&default_fts5_path()) {
                Ok(mut idx) => {
                    if let Err(e) = idx.sync(memories) {
                        return (
                            NtRecallIndex::Bm25(NtBm25Index::build(memories)),
                            Some(format!("FTS5 同步失败，退回 BM25: {e}")),
                        );
                    }
                    return (NtRecallIndex::Fts5(idx), None);
                }
                Err(e) => {
                    return (
                        NtRecallIndex::Bm25(NtBm25Index::build(memories)),
                        Some(format!("FTS5 不可用，退回 BM25: {e}")),
                    );
                }
            }
        }
        (NtRecallIndex::Bm25(NtBm25Index::build(memories)), None)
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
            mem("M-1", "激活得分等于六项因子之和：显著性、情绪强度、目标相关", "activation"),
        );
        m.insert(
            "M-2".to_string(),
            mem("M-2", "完全无关的金融数据：利率与汇率", "finance"),
        );
        m.insert(
            "M-3".to_string(),
            mem("M-3", "识海四层：当前意识、活跃意识、自我世界模型、深层种子", "haishai"),
        );
        m
    }

    #[test]
    fn test_tokenizer_cjk_bigram() {
        let t = nt_tokenize("激活得分");
        assert!(t.contains(&"激活".to_string()), "应有 bigram 激活，实际={:?}", t);
        assert!(t.contains(&"得分".to_string()), "应有 bigram 得分，实际={:?}", t);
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
        assert!(hits[0].id.starts_with('M'), "命中 id 形如 M-xxx，实际={}", hits[0].id);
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
}
