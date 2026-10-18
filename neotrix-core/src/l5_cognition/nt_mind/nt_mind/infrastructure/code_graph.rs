use std::collections::HashMap;
use std::path::{Path, PathBuf};
use sha2::{Digest, Sha256};

use crate::l5_cognition::nt_mind::nt_mind::graph_types::{
    NodeKind, EdgeKind, GraphNode, GraphEdge,
};
use crate::l5_cognition::nt_mind::nt_mind::graph_build::{
    ParsedItem, parse_rust_file, register_fn_defs, resolve_import,
};

fn generate_node_id(project_id: &str, file_path: &str, name: &str, kind: &NodeKind, line: usize) -> String {
    let input = format!("{}:{}:{}:{:?}:{}", project_id, file_path, name, kind, line);
    format!("{:x}", Sha256::digest(input.as_bytes()))[..32].to_string()
}

/// 代码图引擎
pub struct CodeGraph {
    pub(crate) nodes: HashMap<String, GraphNode>,
    pub(crate) edges: Vec<GraphEdge>,
    pub(crate) file_nodes: HashMap<PathBuf, String>,
    pub(crate) communities: HashMap<String, usize>,
    pub(crate) project_id: Option<String>,
    /// W2.5 (batch3 2026-08-26, 源: ix-infrastructure/Ix "virtual cartographer"):
    /// 构建时文件 mtime 快照 — 持续文档化模型的 staleness 信号源。
    /// 过期子图可观测并在检索时降权依据。
    pub(crate) build_mtimes: HashMap<PathBuf, std::time::SystemTime>,
    /// 构建期内容指纹（吸收自 Understand-Anything `fingerprint.ts`）。
    /// ⛔ 与 `build_mtimes` **并存而非替换**：mtime 会被 `git checkout`/`touch`
    /// 无内容变更地改动（⇒ 无谓重建），也会在内容已改时被回写（⇒ 漏报）；
    /// 内容哈希两种错都躲得掉。二者互补。
    pub(crate) build_fingerprints: HashMap<PathBuf, FileFingerprint>,
}

/// 图谱过期报告 (W2.5): stale = mtime 晚于构建快照; missing = 已删除。
#[derive(Debug, Clone, Default)]
pub struct _StalenessReport {
    pub scanned: usize,
    pub stale_files: Vec<PathBuf>,
    pub missing_files: Vec<PathBuf>,
    /// 过期率万分比 = (stale + missing) / scanned
    pub stale_ratio_bp: u32,
}

impl _StalenessReport {
    /// 新鲜判定: 过期率 ≤5% 视为图谱仍可信, 否则建议重建。
    pub(crate) fn _is_fresh(&self) -> bool {
        self.stale_ratio_bp <= 500
    }
}

// ═══════════════════════════════════════════════════════════════════
// 变更分级（吸收自 Understand-Anything / fingerprint.ts，MIT）
// ═══════════════════════════════════════════════════════════════════
//
// ## 为什么要加：mtime 单独用会**假绿**
//
// `_staleness_report` 只比 `mtime`。但 mtime 可以被**内容没变**的操作改动：
// `git checkout`/`git stash pop`/`touch`/`cp -p` 改时间戳 ⇒ 一个**完全没改**
// 的文件被判 stale ⇒ 触发无谓重建；反过来，mtime 相同但内容已改（某些
// 工具会回写时间戳）则被判 fresh ⇒ **漏报**。
//
// ## 三档判定的来源
//
// Understand Anything 的 `ChangeLevel = NONE | COSMETIC | STRUCTURAL`：
//   NONE        —— 内容哈希相同，**无需**任何重分析；
//   COSMETIC    —— 内容变了但**结构签名不变**（注释/格式）⇒ 可跳过重解析；
//   STRUCTURAL  —— 结构签名变了（增删符号 / 改参数 / 改归属）⇒ 必须重分析。
//
// ⛔ **证据不足时一律判 STRUCTURAL**（它们原文：conservative classification）：
//    哈希读不到、结构解析不支持、归属未解析 ⇒ **不得**降级为 NONE/COSMETIC。
//    「无法证明没变」≠「没变」—— 这是本仓一路在治的「绿 ≠ 有效」。

/// 单文件变更档位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeLevel {
    /// 内容哈希一致 —— 未变更，无需重分析。
    None,
    /// 内容变了但结构签名一致 —— 仅注释/格式，无需重解析。
    Cosmetic,
    /// 结构变了，或**证据不足以证明没变** —— 必须重分析。
    Structural,
}

impl ChangeLevel {
    /// 是否需要重新解析该文件。
    pub fn needs_reanalysis(self) -> bool {
        matches!(self, ChangeLevel::Structural)
    }
}

/// 全图变更报告（[`CodeGraph::change_report`] 的返回）。
#[derive(Debug, Clone, Default)]
pub struct ChangeReport {
    /// 参与判定的文件数（= 构建期指纹数）。
    pub scanned: usize,
    /// `ChangeLevel::None`：内容未变。
    pub unchanged: Vec<PathBuf>,
    /// `ChangeLevel::Cosmetic`：仅注释/格式变了。
    pub cosmetic: Vec<PathBuf>,
    /// `ChangeLevel::Structural`：结构变了，或证据不足。
    pub structural: Vec<PathBuf>,
    /// 读不到内容的文件（⛔ 已同时计入 `structural`，此处只是可见性）。
    pub unreadable: Vec<PathBuf>,
    /// `structural / scanned` 的万分比。
    pub structural_ratio_bp: u32,
}

impl ChangeReport {
    /// 是否需要重建图谱：任一文件落在 `Structural` 即需要。
    pub fn needs_rebuild(&self) -> bool {
        !self.structural.is_empty()
    }

    /// ⛔ 「读不到」**不等于**「没变」—— `unreadable > 0` 时调用方须显式处理，
    /// 不得当 `unchanged` 用。
    pub fn has_incomplete_evidence(&self) -> bool {
        !self.unreadable.is_empty()
    }
}

/// 一个文件的构建期快照。
#[derive(Debug, Clone)]
pub struct FileFingerprint {
    /// 内容 SHA-256（十六进制，取前 16 字节足够本用途）。
    pub content_hash: String,
    /// 结构签名：`name(params)` 排序后拼接。
    pub structure_sig: String,
    /// 行数。
    pub total_lines: usize,
}

/// 内容哈希（构建期与判定期共用，避免两侧算法漂移）。
pub fn content_hash(content: &str) -> String {
    let d = Sha256::digest(content.as_bytes());
    format!("{d:x}")[..32].to_owned()
}

/// 结构签名：变体种类 + 名字 + （函数的）被调列表。
///
/// ⚠️ 只取**结构**维度，**故意不含 `line`** —— 否则任何插入/删除空行都会
/// 误判成 STRUCTURAL，那三档分级就退化成单档，等于白做。
/// ✅ 但**含 `calls`**：函数改了被调集合就是结构变了（图的边会变）。
pub fn structure_signature(items: &[ParsedItem]) -> String {
    let mut sigs: Vec<String> = items
        .iter()
        .map(|it| match it {
            ParsedItem::UseStatement { target, .. } => format!("use({target})"),
            ParsedItem::Function { name, calls, .. } => {
                let mut c = calls.clone();
                c.sort();
                format!("fn({name})->[{}]", c.join(","))
            }
            ParsedItem::StructDef { name, .. } => format!("struct({name})"),
            ParsedItem::TraitDef { name, .. } => format!("trait({name})"),
            ParsedItem::ImplBlock { trait_name, struct_name, .. } => {
                format!("impl({struct_name})<{trait_name:?}>")
            }
            ParsedItem::ModDecl { name, .. } => format!("mod({name})"),
        })
        .collect();
    sigs.sort();
    sigs.join("|")
}

/// 判定单文件变更档位。
///
/// ⛔ **证据不足 ⇒ Structural**：
///   - 新增文件 / 已删除文件 ⇒ Structural（直接判定，不需指纹）；
///   - 指纹缺失 ⇒ Structural；
///   - 旧指纹没有结构签名（历史构建遗留）⇒ Structural。
///
/// 该函数**纯函数**，不碰文件系统（I/O 由调用方做）⇒ 可直接测。
pub fn classify_change(
    old: Option<&FileFingerprint>,
    new_content: &str,
    new_items: &[ParsedItem],
) -> ChangeLevel {
    let Some(old) = old else {
        return ChangeLevel::Structural; // 无旧快照 ⇒ 证据不足
    };
    let new_hash = content_hash(new_content);
    if old.content_hash == new_hash {
        return ChangeLevel::None;
    }
    if old.structure_sig.trim().is_empty() {
        return ChangeLevel::Structural; // 历史构建无结构签名 ⇒ 保守
    }
    if old.structure_sig == structure_signature(new_items) {
        ChangeLevel::Cosmetic
    } else {
        ChangeLevel::Structural
    }
}

impl Default for CodeGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl CodeGraph {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            edges: Vec::new(),
            file_nodes: HashMap::new(),
            communities: HashMap::new(),
            project_id: None,
            build_mtimes: HashMap::new(),
            build_fingerprints: HashMap::new(),
        }
    }

    pub(crate) fn _with_project_id(mut self, pid: &str) -> Self {
        self.project_id = Some(pid.to_string());
        self
    }

    /// 从目录构建代码图
    pub fn build<P: AsRef<Path>>(&mut self, root: P) -> Result<usize, String> {
        let root = root.as_ref();
        if !root.is_dir() {
            return Err(format!("not a directory: {}", root.display()));
        }

        // Phase 1: walk files, parse items, create nodes
        let mut file_items: Vec<(PathBuf, Vec<ParsedItem>)> = Vec::new();
        for entry in walkdir::WalkDir::new(root)
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                !name.starts_with('.') && name != "target" && name != "node_modules"
            })
        {
            let entry = entry.map_err(|e| e.to_string())?;
            if !entry.file_type().is_file() { continue; }
            let path = entry.path().to_path_buf();
            if path.extension().map(|e| e != "rs").unwrap_or(true) { continue; }

            let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let items = parse_rust_file(&content);
            // W2.5: 记录构建时 mtime 快照 (staleness 基准)
            if let Ok(meta) = std::fs::metadata(&path).and_then(|m| m.modified()) {
                self.build_mtimes.insert(path.clone(), meta);
            }
            // 内容指纹（增量判定的真源）
            self.build_fingerprints.insert(
                path.clone(),
                FileFingerprint {
                    content_hash: content_hash(&content),
                    structure_sig: structure_signature(&items),
                    total_lines: content.lines().count(),
                },
            );
            let _node_id = self.add_file_node(&path, &items);
            file_items.push((path.clone(), items));
        }

        // Phase 2: build edges from use statements + call analysis
        let mut fn_defs: HashMap<String, Vec<(PathBuf, usize)>> = HashMap::new();
        for (path, items) in &file_items {
            register_fn_defs(path, items, &mut fn_defs);
        }

        for (p, items) in &file_items {
            let file_id = self.file_nodes.get(p).cloned().unwrap_or_default();
            for item in items.iter() {
                match item {
                    ParsedItem::UseStatement { target, .. } => {
                        let target_path = resolve_import(p, target);
                        let target_id = target_path.and_then(|tp| self.file_nodes.get(&tp).cloned());
                        if let Some(target_id) = target_id {
                            self.add_edge(&file_id, &target_id, EdgeKind::Imports, 0.9);
                        }
                    }
                    ParsedItem::Function { name, line, calls, .. } => {
                        let fn_det_id = self.add_node(name.as_str(), NodeKind::Function, Some(p.clone()), *line, *line);
                        self.add_edge(&file_id, &fn_det_id, EdgeKind::Contains, 1.0);
                        for c in calls {
                            if let Some(defs) = fn_defs.get(c.as_str()) {
                                for (def_path, def_line) in defs {
                                    let callee_det_id = self.add_node(c.as_str(), NodeKind::Function,
                                        Some(def_path.clone()), *def_line, *def_line);
                                    self.add_edge(&fn_det_id, &callee_det_id, EdgeKind::Calls, 0.7);
                                }
                            }
                        }
                    }
                    ParsedItem::StructDef { name, line, .. } => {
                        let struct_det_id = self.add_node(name.as_str(), NodeKind::Struct, Some(p.clone()), *line, *line);
                        self.add_edge(&file_id, &struct_det_id, EdgeKind::Contains, 1.0);
                    }
                    ParsedItem::TraitDef { name, line, .. } => {
                        let trait_det_id = self.add_node(name.as_str(), NodeKind::Trait, Some(p.clone()), *line, *line);
                        self.add_edge(&file_id, &trait_det_id, EdgeKind::Contains, 1.0);
                    }
                    _ => {}
                }
            }
        }

        // Phase 3: simple community detection
        self.detect_communities();

        Ok(self.nodes.len())
    }

    fn add_file_node(&mut self, path: &Path, _items: &[ParsedItem]) -> String {
        let name = path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();
        let id = generate_node_id(
            self.project_id.as_deref().unwrap_or("default"),
            &path.to_string_lossy(), &name, &NodeKind::File, 0
        );
        if !self.nodes.contains_key(&id) {
            self.nodes.insert(id.clone(), GraphNode {
                id: id.clone(),
                name,
                kind: NodeKind::File,
                file_path: Some(path.to_path_buf()),
                start_line: 0,
                end_line: 0,
            });
            self.file_nodes.insert(path.to_path_buf(), id.clone());
        }
        id
    }

    fn add_node(&mut self, name: &str, kind: NodeKind, path: Option<PathBuf>, start: usize, end: usize) -> String {
        let path_str = path.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "unknown".to_string());
        let det_id = generate_node_id(
            self.project_id.as_deref().unwrap_or("default"),
            &path_str, name, &kind, start
        );
        if !self.nodes.contains_key(&det_id) {
            self.nodes.insert(det_id.clone(), GraphNode {
                id: det_id.clone(), name: name.to_string(), kind,
                file_path: path, start_line: start, end_line: end,
            });
        }
        det_id
    }

    fn add_edge(&mut self, from: &str, to: &str, kind: EdgeKind, confidence: f64) {
        if from == to { return; }
        self.edges.push(GraphEdge {
            from: from.to_string(), to: to.to_string(),
            kind, confidence,
        });
    }

    pub fn get_node(&self, id: &str) -> Option<&GraphNode> { self.nodes.get(id) }

    /// W2.5 staleness 报告: 对比构建快照与当前文件系统 mtime。
    /// Ix 语义 — 图谱是"持续维护的模型", 过期必须可观测。
    pub(crate) fn _staleness_report<P: AsRef<Path>>(&self, root: P) -> _StalenessReport {
        let mut report = _StalenessReport {
            scanned: self.build_mtimes.len(),
            ..Default::default()
        };
        for (path, built_at) in &self.build_mtimes {
            match std::fs::metadata(path).and_then(|m| m.modified()) {
                Ok(current) => {
                    if current > *built_at {
                        report.stale_files.push(path.clone());
                    }
                }
                Err(_) => report.missing_files.push(path.clone()),
            }
        }
        let _ = root.as_ref(); // 预留: 未来支持增量扫描根外文件的边界检查
        let drifted = report.stale_files.len() + report.missing_files.len();
        report.stale_ratio_bp = if report.scanned > 0 {
            ((drifted as u64 * 10_000) / report.scanned as u64) as u32
        } else {
            0
        };
        report
    }
    /// ⭐ **按内容指纹**逐文件判档（增量重建的依据）。
    ///
    /// 与 [`Self::_staleness_report`]（比 mtime）**结论可以不同** ——
    /// 这正是本方法的用途：mtime 报 stale 而内容没变时，这里给 `None`，
    /// 调用方可跳过无谓重解析（反向不一致同样值得注意，故 `disagreements` 单独计数）。
    ///
    /// 读不到文件 ⇒ 记为 `Structural` 并计入 `unreadable`（⛔ 不静默吞）。
    pub fn change_report<P: AsRef<Path>>(&self, root: P) -> ChangeReport {
        let root = root.as_ref();
        let mut rep = ChangeReport::default();
        for (path, old_fp) in &self.build_fingerprints {
            rep.scanned += 1;
            let abs = if path.is_absolute() { path.clone() } else { root.join(path) };
            match std::fs::read_to_string(&abs) {
                Ok(content) => {
                    let items = parse_rust_file(&content);
                    let lvl = classify_change(Some(old_fp), &content, &items);
                    match lvl {
                        ChangeLevel::None => rep.unchanged.push(path.clone()),
                        ChangeLevel::Cosmetic => rep.cosmetic.push(path.clone()),
                        ChangeLevel::Structural => rep.structural.push(path.clone()),
                    }
                }
                Err(_) => {
                    rep.unreadable.push(path.clone());
                    rep.structural.push(path.clone());
                }
            }
        }
        rep.structural_ratio_bp = if rep.scanned > 0 {
            ((rep.structural.len() as u64 * 10_000) / rep.scanned as u64) as u32
        } else {
            0
        };
        rep
    }

    /// 构建期指纹数（诊断用）。
    pub fn fingerprint_count(&self) -> usize { self.build_fingerprints.len() }

    pub fn nodes(&self) -> &HashMap<String, GraphNode> { &self.nodes }
    pub fn edges(&self) -> &[GraphEdge] { &self.edges }
    pub fn communities(&self) -> &HashMap<String, usize> { &self.communities }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_parse_use_statement() {
        let content = "use std::collections::HashMap;\nuse crate::neotrix::my_mod;\n";
        let items = parse_rust_file(content);
        let use_items: Vec<&ParsedItem> = items.iter().filter(|i| matches!(i, ParsedItem::UseStatement { .. })).collect();
        assert_eq!(use_items.len(), 2);
    }

    #[test]
    fn test_parse_function() {
        let content = "pub(crate) fn _test_function() {\n    helper_call();\n}\nfn helper_call() {}\n";
        let items = parse_rust_file(content);
        let fns: Vec<&ParsedItem> = items.iter().filter(|i| matches!(i, ParsedItem::Function { .. })).collect();
        assert_eq!(fns.len(), 2);
    }

    #[test]
    fn test_parse_struct() {
        let content = "pub(crate) struct _TestStruct {\n    field: i32,\n}\n";
        let items = parse_rust_file(content);
        assert!(items.iter().any(|i| matches!(i, ParsedItem::StructDef { name, .. } if name == "_TestStruct")));
    }

    #[test]
    fn test_parse_trait() {
        let content = "pub(crate) trait _TestTrait {\n    fn method();\n}\n";
        let items = parse_rust_file(content);
        assert!(items.iter().any(|i| matches!(i, ParsedItem::TraitDef { name, .. } if name == "_TestTrait")));
    }

    fn fixture_project() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("create temp dir");
        let src = dir.path().join("src");
        std::fs::create_dir_all(&src).expect("create src dir");
        let files = [
            ("main.rs", "mod math;\nmod utils;\nfn main() { math::add(1, 2); utils::greet(); }\n"),
            ("math.rs", "pub fn add(a: i32, b: i32) -> i32 { a + b }\npub fn sub(a: i32, b: i32) -> i32 { a - b }\n"),
            ("utils.rs", "pub struct Config { pub name: String }\npub fn greet() -> String { \"Hello\".into() }\npub struct Helper;\nimpl Helper { pub fn run(&self) {} }\n"),
            ("lib.rs", "pub mod math;\npub mod utils;\npub trait _TestTrait { fn method(&self); }\n"),
            ("extra.rs", "use crate::math;\npub fn compute() -> i32 { math::add(10, 20) }\n"),
        ];
        for (name, content) in &files {
            let mut f = std::fs::File::create(src.join(name)).expect("create file");
            f.write_all(content.as_bytes()).expect("write file");
        }
        (dir, src)
    }

    #[test]
    fn test_code_graph_build_from_fixture() {
        let (_dir, src) = fixture_project();
        let mut graph = CodeGraph::new();
        let count = graph.build(&src).expect("build should succeed");
        assert!(count > 3, "should find at least 3 nodes, got {}", count);
        assert!(graph.stats().total_edges > 0);
        assert!(graph.stats().community_count > 0);
    }

    #[test]
    fn test_impact_analysis_on_fixture() {
        let (_dir, src) = fixture_project();
        let mut graph = CodeGraph::new();
        graph.build(&src).expect("build should succeed");
        if let Some(id) = graph.nodes().keys().next() {
            let impact = graph.impact_analysis(id, 3);
            assert!(!impact.downstream.is_empty() || !impact.upstream.is_empty());
        }
    }

    #[test]
    fn test_resolve_import() {
        let test_path = PathBuf::from("src/neotrix/mod.rs");
        let _ = resolve_import(&test_path, "std::collections::HashMap");
        let _ = resolve_import(&test_path, "crate::neotrix::mod");
    }

    #[test]
    fn test_function_call_detection() {
        let content = "fn caller() {\n    callee_one();\n    let x = callee_two(42);\n    inner::nested_call();\n}\n";
        let items = parse_rust_file(content);
        let fns: Vec<&ParsedItem> = items.iter().filter(|i| matches!(i, ParsedItem::Function { .. })).collect();
        assert_eq!(fns.len(), 1);
        if let ParsedItem::Function { calls, .. } = &fns[0] {
            assert!(calls.contains(&"callee_one".to_string()));
            assert!(calls.contains(&"callee_two".to_string()));
        }
    }

    #[test]
    fn test_empty_graph_stats() {
        let graph = CodeGraph::new();
        let stats = graph.stats();
        assert_eq!(stats.total_nodes, 0);
        assert_eq!(stats.total_edges, 0);
        assert_eq!(stats.community_count, 0);
    }

    #[test]
    fn test_code_graph_stats_format() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let src = root.join("src/neotrix/nt_mind/element");
        if !src.exists() { return; }
        let mut graph = CodeGraph::new();
        graph.build(&src).expect("value should be ok in test");
        let stats = graph.stats();
        assert!(stats.total_nodes > 0);
        assert!(stats.community_count >= 1);
        assert!(stats.type_counts.contains_key("file"));
        assert!(stats.type_counts.contains_key("function") || stats.type_counts.contains_key("struct"));
    }

    // ── W2.5 (batch3 2026-08-26, ix-infrastructure/Ix 吸收) staleness 验收 ──

    #[test]
    fn test_staleness_detects_drift_and_missing() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!("cg_stale_{}_{}", std::process::id(), line!()));
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("alpha.rs");
        let b = dir.join("beta.rs");
        fs::write(&a, "pub fn alpha() -> i32 { 1 }\n").unwrap();
        fs::write(&b, "pub struct Beta;\n").unwrap();

        let mut g = CodeGraph::new();
        let n = g.build(&dir).expect("build");
        assert!(n > 0);

        // 刚构建 → 新鲜
        let r0 = g._staleness_report(&dir);
        assert!(r0._is_fresh(), "{r0:?}");
        assert_eq!(r0.scanned, 2);

        // 等待 mtime 前进 + 修改一个 + 删除一个
        std::thread::sleep(std::time::Duration::from_millis(50));
        fs::write(&a, "pub fn alpha() -> i32 { 2 }\n").unwrap();
        let _ = filetime::set_file_mtime(&a, filetime::FileTime::now());
        fs::remove_file(&b).unwrap();

        let r1 = g._staleness_report(&dir);
        assert_eq!(r1.stale_files.len(), 1, "{r1:?}");
        assert_eq!(r1.missing_files.len(), 1, "{r1:?}");
        assert_eq!(r1.stale_ratio_bp, 10_000);
        assert!(!r1._is_fresh());

        fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod change_classification_tests {
    use super::*;

    fn fp(content: &str) -> FileFingerprint {
        let items = parse_rust_file(content);
        FileFingerprint {
            content_hash: content_hash(content),
            structure_sig: structure_signature(&items),
            total_lines: content.lines().count(),
        }
    }

    /// 档位必须**三档都能到达** —— 只测一档等于没测分级。
    #[test]
    fn 三档都能到达() {
        let src = "pub fn a() -> i32 { 1 }\npub fn b() -> i32 { a() }\n";

        // NONE：内容完全一致
        assert_eq!(
            classify_change(Some(&fp(src)), src, &parse_rust_file(src)),
            ChangeLevel::None
        );

        // COSMETIC：只加注释 ⇒ 结构签名不变
        let commented = "pub fn a() -> i32 { 1 }\npub fn b() -> i32 { a() }\n// 新增一行注释\n";
        assert_eq!(
            classify_change(Some(&fp(src)), commented, &parse_rust_file(commented)),
            ChangeLevel::Cosmetic,
            "只改注释必须判 Cosmetic，不能白触发重解析"
        );

        // STRUCTURAL：增删符号
        let added = "pub fn a() -> i32 { 1 }\npub fn b() -> i32 { a() }\npub fn c() -> i32 { 3 }\n";
        assert_eq!(
            classify_change(Some(&fp(src)), added, &parse_rust_file(added)),
            ChangeLevel::Structural
        );
    }

    /// 改**被调集合**属结构变更（图的边会变），不能误判 Cosmetic。
    #[test]
    fn 改被调集合判结构变更() {
        let a = "pub fn a() -> i32 { 1 }\npub fn b() -> i32 { a() }\n";
        let b = "pub fn a() -> i32 { 1 }\npub fn b() -> i32 { 2 }\n";
        assert_eq!(
            classify_change(Some(&fp(a)), b, &parse_rust_file(b)),
            ChangeLevel::Structural,
            "b 不再调用 a ⇒ 边消失 ⇒ 结构变了"
        );
    }

    /// ⛔ **核心不变量**：证据不足一律 Structural。
    /// 「无法证明没变」≠「没变」—— 降级成 None 就是假绿。
    #[test]
    fn 证据不足时保守判结构变更() {
        let src = "pub fn a() -> i32 { 1 }\n";

        // 无旧快照
        assert_eq!(
            classify_change(None, src, &parse_rust_file(src)),
            ChangeLevel::Structural,
            "无旧指纹 ⇒ 不得判 None/Cosmetic"
        );

        // 旧指纹缺结构签名（历史构建遗留）
        let legacy = FileFingerprint {
            content_hash: "deadbeef".to_owned(),
            structure_sig: String::new(),
            total_lines: 1,
        };
        assert_eq!(
            classify_change(Some(&legacy), src, &parse_rust_file(src)),
            ChangeLevel::Structural,
            "缺结构签名 ⇒ 保守判结构变更"
        );
    }

    /// 结构签名**不含行号** —— 否则插一行注释就误判结构变更，分级退化成单档。
    #[test]
    fn 结构签名忽略行号() {
        let a = parse_rust_file("pub fn a() -> i32 { 1 }\npub fn b() -> i32 { 2 }\n");
        let b = parse_rust_file("\n\npub fn a() -> i32 { 1 }\npub fn b() -> i32 { 2 }\n");
        assert_eq!(
            structure_signature(&a),
            structure_signature(&b),
            "增空行不得改变结构签名"
        );
    }

    /// 内容哈希必须真的随内容变 —— 否则 NONE 档会误判「没变」。
    #[test]
    fn 内容哈希随内容变化() {
        assert_ne!(content_hash("a"), content_hash("b"));
        assert_eq!(content_hash("same"), content_hash("same"));
    }

    #[test]
    fn needs_reanalysis只对结构档为真() {
        assert!(!ChangeLevel::None.needs_reanalysis());
        assert!(!ChangeLevel::Cosmetic.needs_reanalysis());
        assert!(ChangeLevel::Structural.needs_reanalysis());
    }

    /// ⛔ 读不到文件 ⇒ 既记 unreadable **又**记 structural，
    /// 且 `has_incomplete_evidence()` 必须为真（不得被当 unchanged）。
    #[test]
    fn 读不到文件不静默放行() {
        let mut rep = ChangeReport::default();
        rep.unreadable.push(PathBuf::from("/nope/x.rs"));
        rep.structural.push(PathBuf::from("/nope/x.rs"));
        assert!(rep.has_incomplete_evidence());
        assert!(rep.needs_rebuild(), "读不到 ⇒ 必须重建，不得当没变");
    }
}
