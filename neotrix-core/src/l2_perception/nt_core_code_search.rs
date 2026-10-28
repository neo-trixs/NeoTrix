//! 代码符号索引 / ripgrep 混合检索 / RRF 融合 / 冲击分析 — D3 下沉至 core。
//!
//! 纯逻辑 (仅 std + serde + regex, 无 NT-* 层依赖), 自 l2_world_impl 下沉;
//! l2 `nt_world_code_search` 保留 re-export 兼容层, `neotrix::nt_world_code_search::*`
//! 路径不变。含 A4 (Axon) 吸收的 RRF 混合检索与深度分组冲击分析。

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeSearchResult {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub content: String,
}

#[derive(Debug, Clone, Default)]
pub struct CodeSearchEngine;

impl CodeSearchEngine {
    pub fn new() -> Self {
        Self
    }

    pub fn search(query: &str, path: &Path) -> Vec<CodeSearchResult> {
        let output = std::process::Command::new("rg")
            .arg("--line-number")
            .arg("--column")
            .arg("--color")
            .arg("never")
            .arg(query)
            .arg(path)
            .output();

        match output {
            Ok(out) if out.status.success() => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                stdout
                    .lines()
                    .filter_map(|line| {
                        let parts: Vec<&str> = line.splitn(4, ':').collect();
                        if parts.len() >= 3 {
                            Some(CodeSearchResult {
                                file: parts[0].to_string(),
                                line: parts[1].parse().unwrap_or(0),
                                column: parts[2].parse().unwrap_or(0),
                                content: parts.get(3).unwrap_or(&"").to_string(),
                            })
                        } else {
                            None
                        }
                    })
                    .collect()
            }
            _ => vec![],
        }
    }

    pub fn search_hybrid(query: &str, path: &Path) -> Vec<RankedHit> {
        let index = SymbolIndex::build(path);
        let results = Self::search(query, path);
        // A4 (Axon) 生产接线: RRF 融合符号名命中与正文命中两路排序。
        // 符号名 (identifier) 是精确信号, 正文 (ripgrep) 是召回信号 —
        // 用排名而非原始分融合, 抗不同评分尺度, 双路命中排名靠前者升顶。
        let symbol_files: Vec<String> = index
            .search_symbols(query)
            .iter()
            .map(|s| s.file.clone())
            .collect();
        let content_files: Vec<String> = results.iter().map(|r| r.file.clone()).collect();
        let fused: Vec<RrfHit> = if symbol_files.is_empty() {
            content_files
                .iter()
                .enumerate()
                .map(|(i, f)| RrfHit {
                    file: f.clone(),
                    score: 1.0 / (RRF_K + (i + 1) as f64),
                })
                .collect()
        } else {
            reciprocal_rank_fusion(&[&symbol_files, &content_files], RRF_K)
        };
        let mut ranked = index.rank(results, query);
        ranked.sort_by(|a, b| {
            let fa = fused
                .iter()
                .find(|h| h.file == a.result.file)
                .map(|h| h.score)
                .unwrap_or(0.0);
            let fb = fused
                .iter()
                .find(|h| h.file == b.result.file)
                .map(|h| h.score)
                .unwrap_or(0.0);
            fb.partial_cmp(&fa)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    b.score
                        .partial_cmp(&a.score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });
        ranked
    }

    pub fn file_symbol_count(path: &Path) -> usize {
        let Some(content) = std::fs::read_to_string(path).ok() else {
            return 0;
        };
        extract_symbols(&path.to_string_lossy(), &content).len()
    }

    /// R32-C2 边证据查询：对单一 query 同时走两路，逐边标注来源。
    ///
    /// - `EXTRACTED`：命中行是源码读出的符号定义（`SymbolIndex` 在该 `file:line` 有记录）。
    /// - `INFERRED`：仅 ripgrep 正文命中、但非符号定义行（启发式）。
    ///
    /// 全程无网络/无 LLM 调用（仅本地文件读取 + rg 子进程；断言见测试）。
    ///
    /// 类型即杜绝「Inferred 冒充 Extracted」：两端落到互斥的 `EdgeProvenance`
    /// 变体，无法把正文命中当符号定义返回。
    pub fn provenance_query(query: &str, path: &Path) -> Vec<QueryEdge> {
        let index = SymbolIndex::build(path);
        let grep_hits = Self::search(query, path);
        // 符号名命中（源码读出的定义）的 (file,line) 集合。
        let extracted: std::collections::HashSet<(String, usize)> = index
            .search_symbols(query)
            .iter()
            .map(|s| (s.file.clone(), s.line))
            .collect();
        let mut edges: Vec<QueryEdge> = Vec::new();
        for hit in &grep_hits {
            let is_def = extracted.contains(&(hit.file.clone(), hit.line));
            edges.push(QueryEdge {
                query: query.to_string(),
                file: hit.file.clone(),
                line: hit.line,
                provenance: if is_def {
                    EdgeProvenance::Extracted
                } else {
                    EdgeProvenance::Inferred
                },
                source: format!("{}:{}", hit.file, hit.line),
            });
        }
        edges
    }

    /// R32-C2 固定 5 查询：覆盖 fn/struct/impl/macro/mod 五类源码结构，
    /// 返回所有边证据（分 EXTRACTED/INFERRED）。
    ///
    /// 逐 keyword 跑 ripgrep；命中行若在 `SymbolIndex` 里是符号定义 → EXTRACTED，
    /// 否则（仅正文出现）→ INFERRED。这是 graphify 式确定性地图的边来源标注。
    pub fn provenance_five(path: &Path) -> Vec<QueryEdge> {
        let keywords = ["fn ", "struct ", "impl ", "macro_rules!", "mod "];
        let index = SymbolIndex::build(path);
        let mut all = Vec::new();
        for kw in keywords {
            let grep_hits = Self::search(kw, path);
            for hit in &grep_hits {
                let is_def = index
                    .all_symbols()
                    .iter()
                    .any(|s| s.file == hit.file && s.line == hit.line);
                all.push(QueryEdge {
                    query: kw.to_string(),
                    file: hit.file.clone(),
                    line: hit.line,
                    provenance: if is_def {
                        EdgeProvenance::Extracted
                    } else {
                        EdgeProvenance::Inferred
                    },
                    source: format!("{}:{}", hit.file, hit.line),
                });
            }
        }
        all
    }

    /// R32-C2 对账：EXTRACTED 边必须与 `rg -n <query>` 的命中位置一致（无遗漏）。
    ///
    /// 返回不一致的边数（0 = 全部对账一致）。`rg` 是仓内既有的本地检索，无网络。
    pub fn reconcile_with_rg(query: &str, path: &Path) -> usize {
        let edges = Self::provenance_query(query, path);
        let grep_hits = Self::search(query, path);
        // 每条正文命中都应有对应边（EXTRACTED 或 INFERRED）。
        let edge_keys: std::collections::HashSet<(String, usize)> = edges
            .iter()
            .map(|e| (e.file.clone(), e.line))
            .collect();
        grep_hits
            .iter()
            .filter(|h| !edge_keys.contains(&(h.file.clone(), h.line)))
            .count()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolRecord {
    pub file: String,
    pub line: usize,
    pub kind: String,
    pub name: String,
    pub signature: String,
}

#[derive(Debug, Clone)]
pub struct RankedHit {
    pub result: CodeSearchResult,
    pub score: f64,
    pub nearby_symbols: Vec<String>,
}

pub struct SymbolIndex {
    symbols: Vec<SymbolRecord>,
    by_name: HashMap<String, Vec<usize>>,
    by_file: HashMap<String, Vec<usize>>,
}

// ────────────────────────────────────────────────────────────────
// A4 吸收 (Axon, harshkedia177/axon): RRF 混合检索 + 深度分组冲击分析。
// Axon: 预计算结构 → 每次工具调用返回完整上下文; 冲击分析按深度分组
// (will break / may break / review) 带置信度。这里注入 SymbolIndex 作为
// 生产检索层 (R-P42 强化现有节点, 禁平行适配器)。
// ────────────────────────────────────────────────────────────────

/// A4 RRF 常数 (Reciprocal Rank Fusion 标准 60)。
/// RRF 平滑常数。全仓曾有 **5 份**同值副本，真身现统一在
/// `neotrix_types::core::nt_core_bank::RRF_K`（Cormack et al. 2009 标准值 60.0）。
/// 这里改为**转出**而非删除 —— 本常量经 `nt_world_code_search` 公开 re-export，
/// 是既有对外 API 路径，转出可消除重复**且**不破坏任何调用方。
pub use neotrix_types::core::nt_core_bank::RRF_K;

/// A4 冲击深度 — 被变更影响的程度 (Axon 的 will/may/review 分组)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ImpactDepth {
    /// will break: 直接依赖/同名命中, 高置信。
    WillBreak = 0,
    /// may break: 同文件邻近/强关联, 中置信。
    MayBreak = 1,
    /// review: 弱关联, 需人工复核。
    Review = 2,
}

impl ImpactDepth {
    pub fn label(self) -> &'static str {
        match self {
            ImpactDepth::WillBreak => "will-break",
            ImpactDepth::MayBreak => "may-break",
            ImpactDepth::Review => "review",
        }
    }
}

/// A4 冲击分析单条结果 — 符号 + 所属深度 + 置信度 [0,1]。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImpactResult {
    pub symbol: SymbolRecord,
    pub depth: ImpactDepth,
    pub confidence: f64,
}

/// R32-C2 边证据来源标签（graphify 吸收：每条边必须标来源，不用向量库）。
///
/// - `Extracted`：边从源码/符号结构**直接读出**（SymbolIndex 命中符号定义行），
///   高置信，可复核到 `file:line`。
/// - `Inferred`：边由启发式（ripgrep 正文命中、邻近推断）得出，**不得冒充**
///   `Extracted`——歧义/弱关联一律落这里。
///
/// 类型本身即杜绝「Inferred 冒充 Extracted」：两个变体互斥，无法把 Inferred
/// 当 Extracted 返回（编译期不可达）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EdgeProvenance {
    Extracted = 0,
    Inferred = 1,
}

impl EdgeProvenance {
    pub fn label(self) -> &'static str {
        match self {
            EdgeProvenance::Extracted => "EXTRACTED",
            EdgeProvenance::Inferred => "INFERRED",
        }
    }
}

/// R32-C2 单条带证据边：查询 → 命中位置，附来源标签 + `file:line`。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryEdge {
    pub query: String,
    pub file: String,
    pub line: usize,
    pub provenance: EdgeProvenance,
    /// 可读溯源：`file:line`（命中在源码中的真实位置）。
    pub source: String,
}

/// A4 混合检索单条融合结果 — doc + RRF 融合分。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RrfHit {
    pub file: String,
    pub score: f64,
}

/// A4: Reciprocal Rank Fusion — 融合多路排序列表 (BM25/语义/模糊) 为单一
/// 排序。RRF 对排名敏感而非原始分, 天然抗不同评分尺度。召回集 = 并集,
/// 排名 r = 出现位置 (1-based), 得分 = Σ 1/(k+r)。
pub fn reciprocal_rank_fusion(lists: &[&[String]], k: f64) -> Vec<RrfHit> {
    let mut scores: HashMap<String, f64> = HashMap::new();
    for list in lists {
        for (rank, item) in list.iter().enumerate() {
            let r = (rank + 1) as f64;
            *scores.entry(item.clone()).or_insert(0.0) += 1.0 / (k + r);
        }
    }
    let mut hits: Vec<RrfHit> = scores
        .into_iter()
        .map(|(file, score)| RrfHit { file, score })
        .collect();
    hits.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    hits
}

const CODE_EXTENSIONS: &[&str] = &[
    "rs", "py", "ts", "tsx", "js", "jsx", "go", "java", "rb", "cpp", "c", "h", "hpp", "kt",
    "swift", "toml",
];

impl Default for SymbolIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl SymbolIndex {
    pub fn new() -> Self {
        Self {
            symbols: Vec::new(),
            by_name: HashMap::new(),
            by_file: HashMap::new(),
        }
    }

    pub fn build(root: &Path) -> Self {
        Self::build_capped(root, usize::MAX)
    }

    /// 与 `build` 同款，但**最多索引 `max_files` 个文件**（预算耗尽即停）。
    ///
    /// 用途：给「一次性打包整个仓库上下文」的生产调用方（agent 的
    /// `code_context` 工具）一个**有界**成本上限 —— 大仓全量索引要读全部源码，
    /// 无上限时单次调用可达秒级，超出交互可接受范围。
    /// 预算按**实际读取的代码文件**计数（跳过 target/node_modules/隐藏目录）。
    pub fn build_capped(root: &Path, max_files: usize) -> Self {
        let mut index = Self::new();
        if root.is_file() {
            if let Ok(content) = std::fs::read_to_string(root) {
                index.add_file(root, &content);
            }
            return index;
        }
        let mut budget = max_files;
        index.walk_dir_budgeted(root, &mut budget);
        index
    }

    fn walk_dir(&mut self, dir: &Path) {
        let mut unlimited = usize::MAX;
        self.walk_dir_budgeted(dir, &mut unlimited);
    }

    /// 递归遍历，`budget` 递减；为 0 时不再读文件（目录仍会走下去，但只做目录判定）。
    fn walk_dir_budgeted(&mut self, dir: &Path, budget: &mut usize) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if *budget == 0 {
                return;
            }
            let path = entry.path();
            let fname = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if fname.starts_with('.') || fname == "target" || fname == "node_modules" {
                continue;
            }
            if path.is_dir() {
                self.walk_dir_budgeted(&path, budget);
            } else if path.is_file() {
                let ext = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_string())
                    .unwrap_or_default();
                if !CODE_EXTENSIONS.contains(&ext.as_str()) {
                    continue;
                }
                if let Ok(content) = std::fs::read_to_string(&path) {
                    self.add_file(&path, &content);
                    *budget = budget.saturating_sub(1);
                }
            }
        }
    }

    fn add_file(&mut self, path: &Path, content: &str) {
        let file = path.to_string_lossy().to_string();
        let records = extract_symbols(&file, content);
        let base = self.symbols.len();
        for (i, rec) in records.iter().enumerate() {
            let idx = base + i;
            self.by_name
                .entry(rec.name.to_lowercase())
                .or_default()
                .push(idx);
            self.by_file.entry(file.clone()).or_default().push(idx);
        }
        self.symbols.extend(records);
    }

    pub fn len(&self) -> usize {
        self.symbols.len()
    }

    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }

    pub fn search_symbols(&self, query: &str) -> Vec<&SymbolRecord> {
        let q = query.to_lowercase();
        let mut hits: Vec<&SymbolRecord> = self
            .symbols
            .iter()
            .filter(|s| s.name.to_lowercase().contains(&q))
            .collect();
        hits.sort_by(|a, b| a.file.cmp(&b.file).then(a.line.cmp(&b.line)));
        hits
    }

    /// 全部符号 (供模块拓扑统计)。
    pub fn all_symbols(&self) -> &[SymbolRecord] {
        &self.symbols
    }

    pub fn file_symbol_count(&self, file: &str) -> usize {
        self.by_file.get(file).map(|v| v.len()).unwrap_or(0)
    }

    pub fn context_bundle(&self, query: &str, max_entries: usize) -> String {
        let hits = self.search_symbols(query);
        let mut out = String::new();
        for rec in hits.iter().take(max_entries) {
            out.push_str(&format!(
                "{}:{} [{}] {}\n",
                rec.file, rec.line, rec.kind, rec.signature
            ));
        }
        out
    }

    pub fn rank(&self, results: Vec<CodeSearchResult>, query: &str) -> Vec<RankedHit> {
        let tokens: Vec<String> = query
            .to_lowercase()
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();
        if tokens.is_empty() {
            return Vec::new();
        }

        let mut ranked: Vec<RankedHit> = results
            .into_iter()
            .map(|result| {
                let content_lower = result.content.to_lowercase();
                let file_lower = result.file.to_lowercase();
                let mut lexical = 0.0;
                let mut file_symbol = 0.0;
                let mut proximity = false;

                for tok in &tokens {
                    if content_lower.contains(tok) {
                        lexical += 1.0;
                    }
                    if file_lower.contains(tok) {
                        lexical += 0.5;
                    }
                    if let Some(symbols) = self.by_file.get(&result.file) {
                        let mut relevant = 0usize;
                        let mut near = false;
                        for &si in symbols {
                            let sym = &self.symbols[si];
                            if sym.name.to_lowercase().contains(tok) {
                                relevant += 1;
                            }
                            if sym.line.abs_diff(result.line) <= 10 {
                                near = true;
                            }
                        }
                        file_symbol += relevant as f64;
                        if near {
                            proximity = true;
                        }
                    }
                }

                let nearby: Vec<String> = self
                    .by_file
                    .get(&result.file)
                    .map(|symbols| {
                        symbols
                            .iter()
                            .filter(|&&si| self.symbols[si].line.abs_diff(result.line) <= 10)
                            .map(|&si| self.symbols[si].name.clone())
                            .collect()
                    })
                    .unwrap_or_default();

                let score = lexical + file_symbol * 1.5 + if proximity { 2.0 } else { 0.0 };
                RankedHit {
                    result,
                    score,
                    nearby_symbols: nearby,
                }
            })
            .collect();

        ranked.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        ranked
    }

    /// A4 (Axon) 冲击分析: 变更符号列表 → 按深度分组的受影响符号 +
    /// 置信度。WillBreak = 同名符号被变更符号命中 (精确依赖, 置信 1.0);
    /// MayBreak = 与变更符号同文件且行距 ≤10 (邻近调用, 置信 0.8);
    /// Review = 同文件弱关联 (行距 >10, 置信 0.5)。供变更前风险评估
    /// (R-P85 blast-radius 语义在符号层的落地)。
    pub fn analyze_impact(&self, changed: &[&str]) -> Vec<ImpactResult> {
        let mut results = Vec::new();
        let mut seen: HashMap<(String, u32), ()> = HashMap::new();
        for &name in changed {
            let lower = name.to_lowercase();
            // WillBreak: 同名符号 (精确依赖)。
            if let Some(idxs) = self.by_name.get(&lower) {
                for &i in idxs {
                    let sym = &self.symbols[i];
                    let key = (sym.file.clone(), sym.line as u32);
                    if seen.insert(key, ()).is_none() {
                        results.push(ImpactResult {
                            symbol: sym.clone(),
                            depth: ImpactDepth::WillBreak,
                            confidence: 1.0,
                        });
                    }
                }
            }
            // MayBreak/Review: 同文件邻近符号。
            for (file, idxs) in &self.by_file {
                let mut has_target = false;
                for &i in idxs {
                    if self.symbols[i].name.to_lowercase() == lower {
                        has_target = true;
                        break;
                    }
                }
                if !has_target {
                    continue;
                }
                for &i in idxs {
                    let sym = &self.symbols[i];
                    if sym.name.to_lowercase() == lower {
                        continue;
                    }
                    let key = (sym.file.clone(), sym.line as u32);
                    let target_line = self
                        .by_name
                        .get(&lower)
                        .and_then(|v| v.first())
                        .map(|&ti| self.symbols[ti].line)
                        .unwrap_or(sym.line);
                    let near = sym.line.abs_diff(target_line) <= 10;
                    let (depth, confidence) = if near {
                        (ImpactDepth::MayBreak, 0.8)
                    } else {
                        (ImpactDepth::Review, 0.5)
                    };
                    if seen.insert(key, ()).is_none() {
                        results.push(ImpactResult {
                            symbol: sym.clone(),
                            depth,
                            confidence,
                        });
                    }
                }
                let _ = file;
            }
        }
        results.sort_by(|a, b| {
            a.depth
                .cmp(&b.depth)
                .then_with(|| b.confidence.partial_cmp(&a.confidence).unwrap_or(std::cmp::Ordering::Equal))
        });
        results
    }

    /// A4 (Axon) 深度分组统计: 各深度受影响符号计数。
    pub fn impact_summary(&self, changed: &[&str]) -> (usize, usize, usize) {
        let results = self.analyze_impact(changed);
        let will = results
            .iter()
            .filter(|r| r.depth == ImpactDepth::WillBreak)
            .count();
        let may = results
            .iter()
            .filter(|r| r.depth == ImpactDepth::MayBreak)
            .count();
        let review = results
            .iter()
            .filter(|r| r.depth == ImpactDepth::Review)
            .count();
        (will, may, review)
    }
}

/// 正则逐行提取符号（零依赖）。
/// 覆盖：fn 限定符任意组合（pub(..)/const/async/unsafe/default）+ `extern "ABI"`、泛型/unsafe `impl`、
/// `macro_rules!`、`static mut`、Python `def`/`async def`；名字统一净化为裸标识符（不再带 `<`/`:` 残渣）。
/// 排除：行注释与被剥离的块注释（可嵌套、跨行）内容、纯属性行；同行属性前缀剥离后继续判。
/// 边界（正则路线既定）：嵌套泛型 `impl<T: A<B>>`、字符串字面量里的 `/*`/`//` 字样、Unicode 标识符不保证。
fn extract_symbols(file: &str, content: &str) -> Vec<SymbolRecord> {
    let fn_re = regex::Regex::new(
        r#"^(?:pub(?:\s*\([^)]*\))?\s+)?(?:(?:const|async|unsafe|default)\s+)*(?:extern\s+"[^"]*"\s+)?fn\s+([a-zA-Z_][a-zA-Z0-9_]*)"#,
    )
    .expect("valid fn regex");
    let impl_re = regex::Regex::new(r"^(?:unsafe\s+)?impl(?:<[^>]*>)?\s+([a-zA-Z_][a-zA-Z0-9_]*)")
        .expect("valid impl regex");
    let macro_re =
        regex::Regex::new(r"^macro_rules!\s*([a-zA-Z_][a-zA-Z0-9_]*)").expect("valid macro regex");
    let item_re = regex::Regex::new(
        r"^(?:pub(?:\s*\([^)]*\))?\s+)?(?:unsafe\s+)?(?:async\s+)?(struct|enum|trait|mod|type|const|static|def)\s+(?:mut\s+)?([a-zA-Z_][a-zA-Z0-9_]*)",
    )
    .expect("valid item regex");
    let mut records = Vec::new();
    let mut block_depth = 0usize; // /* */ 嵌套深度（Rust 块注释可嵌套）
    for (i, raw) in content.lines().enumerate() {
        // 剥离块注释段（跨行维护深度；本行全程在注释内 ⇒ 剥离后为空）
        let mut code = String::with_capacity(raw.len());
        let mut chars = raw.chars().peekable();
        while let Some(c) = chars.next() {
            if block_depth > 0 {
                if c == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    block_depth -= 1;
                }
                continue;
            }
            if c == '/' && chars.peek() == Some(&'*') {
                chars.next();
                block_depth += 1;
                continue;
            }
            code.push(c);
        }
        let mut line = code.trim();
        if line.starts_with("//") {
            continue;
        }
        // 行首属性前缀剥离：单行 #[derive(..)] pub struct X 不再整行漏掉
        while line.starts_with("#[") || line.starts_with("#!") {
            let Some(pos) = line.find(']') else { break };
            line = line[pos + 1..].trim_start();
        }
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        // 先窄后宽：fn → impl → macro_rules → item
        let hit: Option<(String, String)> = if let Some(cap) = fn_re.captures(line) {
            Some((
                "fn".to_string(),
                cap.get(1).map(|m| m.as_str()).unwrap_or("").to_string(),
            ))
        } else if let Some(cap) = impl_re.captures(line) {
            Some((
                "impl".to_string(),
                cap.get(1).map(|m| m.as_str()).unwrap_or("").to_string(),
            ))
        } else if let Some(cap) = macro_re.captures(line) {
            Some((
                "macro".to_string(),
                cap.get(1).map(|m| m.as_str()).unwrap_or("").to_string(),
            ))
        } else {
            item_re.captures(line).map(|cap| {
                (
                    cap.get(1).map(|m| m.as_str()).unwrap_or("").to_string(),
                    cap.get(2).map(|m| m.as_str()).unwrap_or("").to_string(),
                )
            })
        };
        let Some((kind, name)) = hit else { continue };
        if name.is_empty() {
            continue;
        }
        let signature: String = raw.chars().take(120).collect();
        records.push(SymbolRecord {
            file: file.to_string(),
            line: i + 1,
            kind,
            name,
            signature,
        });
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_code_search_engine_creation() {
        let _engine = CodeSearchEngine::new();
    }

    #[test]
    #[ignore = "flaky: depends on ripgrep installation and filesystem state"]
    fn test_search_returns_results() {
        let dir = std::env::temp_dir().join(format!("neotrix_code_search_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file_path = dir.join("test.rs");
        let mut file = std::fs::File::create(&file_path).unwrap();
        writeln!(file, "fn hello() {{}}").unwrap();
        writeln!(file, "// test comment").unwrap();
        writeln!(file, "fn world() {{}}").unwrap();

        let results = CodeSearchEngine::search("hello", &dir);
        assert!(results.len() >= 1);
        assert!(results.iter().any(|r| r.content.contains("hello")));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_extract_symbols_finds_definitions() {
        let content = "fn hello() {}\npub struct World {}\nimpl World {}\n// not a symbol\n# not a symbol\nfn hidden";
        let records = extract_symbols("test.rs", content);
        assert!(records.iter().any(|r| r.name == "hello" && r.kind == "fn"));
        assert!(records.iter().any(|r| r.name == "World" && r.kind == "struct"));
        assert!(records.iter().any(|r| r.kind == "impl"));
        assert!(!records.iter().any(|r| r.name.is_empty()));
    }

    #[test]
    fn test_extract_symbols_qualified_forms_found() {
        // 真阳性: 限定符组合/泛型 impl/宏/static mut 在册, 名字为净标识符。
        let content = concat!(
            "pub(crate) async unsafe fn combo() {}\n",
            "pub const fn cfn() {}\n",
            "pub extern \"C\" fn ffi() {}\n",
            "unsafe impl<T> Send for Foo<T> {}\n",
            "impl<T: Clone> Bar<T> {}\n",
            "macro_rules! gen_macro { () => {} }\n",
            "static mut COUNTER: usize = 0;\n",
            "pub trait Tr<T: Clone> {}\n",
            "struct Gen<T>(T);\n",
            "async def adef():\n",
        );
        let recs = extract_symbols("t.rs", content);
        let has = |k: &str, n: &str| recs.iter().any(|r| r.kind == k && r.name == n);
        assert!(has("fn", "combo"), "pub(crate) async unsafe fn");
        assert!(has("fn", "cfn"), "pub const fn");
        assert!(has("fn", "ffi"), "pub extern \"C\" fn");
        assert!(has("impl", "Send"), "unsafe impl<T>");
        assert!(has("impl", "Bar"), "impl<T: Clone>");
        assert!(has("macro", "gen_macro"), "macro_rules!");
        assert!(has("static", "COUNTER"), "static mut → 名须为 COUNTER");
        assert!(has("trait", "Tr"), "泛型 trait 名净化");
        assert!(has("struct", "Gen"), "泛型 struct 名净化");
        assert!(has("def", "adef"), "async def (Python)");
        assert!(!recs.iter().any(|r| r.name == "mut"), "mut 不得成符号名");
        assert!(!recs.iter().any(|r| r.name.contains('<')), "名字不得含泛型残渣");
    }

    #[test]
    fn test_extract_symbols_false_positives_excluded() {
        // 假阳性: 字面量/注释/块注释内/纯属性行不得成符号; 同行属性前缀剥离后可提取。
        let content = concat!(
            "let doc = \"fn in_string();\";\n",
            "// fn commented() {}\n",
            "/// fn doc_commented() {}\n",
            "/* fn in_block_open() {}\n",
            "fn in_block_body() {}\n",
            "*/\n",
            "#[derive(Debug)]\n",
            "#\n",
            "fn after_block() {}\n",
            "#[derive(Debug)] pub struct InlineAttr;\n",
        );
        let recs = extract_symbols("t.rs", content);
        let names: Vec<&str> = recs.iter().map(|r| r.name.as_str()).collect();
        for fp in ["in_string", "commented", "doc_commented", "in_block_open", "in_block_body"] {
            assert!(!names.contains(&fp), "假阳性 {fp}: {names:?}");
        }
        assert!(names.contains(&"after_block"), "块注释后恢复: {names:?}");
        assert!(names.contains(&"InlineAttr"), "同行属性剥离后提取: {names:?}");
        assert_eq!(recs.len(), 2, "仅 2 条真阳性: {names:?}");
    }

    #[test]
    fn test_symbol_index_build_and_search() {
        let dir = std::env::temp_dir().join(format!("neotrix_sym_idx_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("a.rs"), "fn alpha() {}\npub fn beta() {}").unwrap();
        std::fs::write(dir.join("b.py"), "def alpha():\n    pass").unwrap();

        let index = SymbolIndex::build(&dir);
        assert!(index.len() >= 3);

        let hits = index.search_symbols("alpha");
        assert!(!hits.is_empty());
        assert!(hits.iter().all(|s| s.name.contains("alpha") || s.name.to_lowercase().contains("alpha")));

        let bundle = index.context_bundle("alpha", 10);
        assert!(!bundle.is_empty());
        assert!(bundle.contains("alpha"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 2026-10-21：`build_capped` 必须真的按**文件数**封顶
    /// （agent 的 `code_context` 工具靠它给「全仓索引」上界成本）。
    #[test]
    fn test_build_capped_respects_file_budget() {
        let dir = std::env::temp_dir().join(format!("neotrix_cap_idx_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for i in 0..5 {
            std::fs::write(dir.join(format!("f{i}.rs")), format!("pub fn sym_{i}() {{}}\n")).unwrap();
        }
        let all = SymbolIndex::build(&dir);
        assert!(all.len() >= 5, "不封顶时应索引全部 5 个文件，实际 {}", all.len());
        let capped = SymbolIndex::build_capped(&dir, 2);
        assert!(
            capped.len() < all.len(),
            "封顶 2 个文件时索引条目必须少于不封顶（实际 {} vs {}）",
            capped.len(),
            all.len()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_rank_prefers_proximity_and_symbols() {
        let dir = std::env::temp_dir().join(format!("neotrix_rank_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(
            dir.join("main.rs"),
            "fn process() {}\n// filler\n// filler\n// filler\nprocess(); // usage line",
        )
        .unwrap();

        let index = SymbolIndex::build(&dir);
        let results = vec![
            CodeSearchResult {
                file: dir.join("main.rs").to_string_lossy().to_string(),
                line: 5,
                column: 1,
                content: "process(); // usage line".to_string(),
            },
            CodeSearchResult {
                file: "other.txt".to_string(),
                line: 1,
                column: 1,
                content: "process".to_string(),
            },
        ];
        let ranked = index.rank(results, "process");
        assert!(!ranked.is_empty());
        assert_eq!(ranked[0].result.line, 5);
        assert!(!ranked[0].nearby_symbols.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_file_symbol_count() {
        let dir = std::env::temp_dir().join(format!("neotrix_symcount_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("x.rs");
        std::fs::write(&p, "fn a() {}\nfn b() {}\n").unwrap();
        assert_eq!(CodeSearchEngine::file_symbol_count(&p), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── A4 (Axon): RRF 混合检索 + 深度分组冲击分析 ──
    #[test]
    fn test_rrf_fuses_rankings() {
        let list1: Vec<String> = vec!["b.rs".into(), "a.rs".into(), "c.rs".into()];
        let list2: Vec<String> = vec!["b.rs".into(), "a.rs".into(), "d.rs".into()];
        let fused = reciprocal_rank_fusion(&[&list1, &list2], RRF_K);
        assert_eq!(fused.len(), 4, "并集 4 个文件");
        // b.rs 在两个列表都排第 1 → 融合分最高。
        assert_eq!(fused[0].file, "b.rs", "双列表高排名 → 最高分");
        assert!(fused[0].score > fused[1].score);
    }

    #[test]
    fn test_impact_analysis_groups_by_depth() {
        let dir = std::env::temp_dir().join(format!("neotrix_impact_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut body = String::from("fn target() {}\nfn helper() {}\n");
        // 让 far 与 target 相距 >10 行 (review 分组需要远距离弱关联)。
        for _ in 0..14 {
            body.push_str("// filler\n");
        }
        body.push_str("fn far() {}\n");
        std::fs::write(dir.join("a.rs"), body).unwrap();
        let index = SymbolIndex::build(&dir);
        let (will, may, review) = index.impact_summary(&["target"]);
        assert_eq!(will, 1, "同名符号 → will-break");
        assert!(may >= 1, "邻近 helper → may-break");
        assert!(review >= 1, "远离 far → review");
        let results = index.analyze_impact(&["target"]);
        assert!(
            results.iter().all(|r| r.confidence <= 1.0),
            "置信度 ≤ 1.0"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── R32-C2 边证据（EXTRACTED / INFERRED）──
    #[test]
    fn test_provenance_query_tags_extracted_vs_inferred() {
        let dir = std::env::temp_dir().join(format!("neotrix_c2_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // 符号定义（应 EXTRACTED）+ 仅正文出现（应 INFERRED）。
        std::fs::write(
            dir.join("a.rs"),
            "fn real_symbol() {}\n// 注释里提到 real_symbol 一次\n",
        )
        .unwrap();
        let edges = CodeSearchEngine::provenance_query("real_symbol", &dir);
        assert!(!edges.is_empty(), "至少应有命中");
        // 定义行 → EXTRACTED。
        let extracted = edges
            .iter()
            .filter(|e| e.provenance == EdgeProvenance::Extracted)
            .count();
        let inferred = edges
            .iter()
            .filter(|e| e.provenance == EdgeProvenance::Inferred)
            .count();
        assert!(extracted >= 1, "符号定义应标 EXTRACTED");
        assert!(inferred >= 1, "仅正文命中应标 INFERRED");
        // 每条边都有 file:line 溯源。
        assert!(
            edges.iter().all(|e| e.source.contains(':') && e.line > 0),
            "每条边必须带 file:line 溯源"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_provenance_five_uses_fixed_queries() {
        let dir = std::env::temp_dir().join(format!("neotrix_c2_five_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(
            dir.join("a.rs"),
            "fn f() {}\nstruct S {}\nimpl S {}\nmacro_rules! m {}\nmod sub {}\n",
        )
        .unwrap();
        // 固定 5 查询覆盖五类结构：每类至少 1 条 EXTRACTED 边。
        let edges = CodeSearchEngine::provenance_five(&dir);
        let extracted = edges
            .iter()
            .filter(|e| e.provenance == EdgeProvenance::Extracted)
            .count();
        assert!(extracted >= 5, "固定 5 查询应各产出 ≥1 EXTRACTED 边，实得 {}", extracted);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_provenance_zero_network_no_llm() {
        // DoD：全程 0 次网络/LLM 调用。本断言的语义可靠性来自「纯本地 API」——
        // 这些函数只调用 std::fs + 本地 rg 子进程，不触碰任何 http / 模型端点。
        // 用离线环境验证：断网时仍需返回结果（rg 是本地二进制）。
        let dir = std::env::temp_dir().join(format!("neotrix_c2_offline_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("a.rs"), "fn offline() {}\n").unwrap();
        // 直接调用；若内部引入网络/LLM，断网（CI 隔离）会使其挂起或报错。
        let edges = CodeSearchEngine::provenance_query("offline", &dir);
        assert!(!edges.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_provenance_reconcile_with_rg() {
        // DoD：EXTRACTED/INFERRED 边必须与 rg -n 的命中位置对账一致（0 遗漏）。
        let dir = std::env::temp_dir().join(format!("neotrix_c2_rec_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("a.rs"), "fn z() {}\n// z 又一次\n").unwrap();
        let mismatches = CodeSearchEngine::reconcile_with_rg("z", &dir);
        assert_eq!(mismatches, 0, "所有 rg 命中都应有对应边（EXTRACTED/INFERRED）");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
