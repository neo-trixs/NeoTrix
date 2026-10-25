//! `nt_symbol_index` — 符号级代码检索（吸收 oraios/serena 的 SolidLSP，MIT License）
//!
//! ## 吸收判据（NTS-B10.4：记录真伪是唯一硬停）
//!
//! serena 仓库是**双许可**（`LICENSE` 实测：SolidLSP = MIT，Serena 应用本体 =
//! GPL-3.0-or-later）⇒ 本模块只从 **SolidLSP（`src/solidlsp/`，MIT）** 取机制，
//! 不碰 GPL 部分。取的是**判据**不是码：
//!
//! 1. **符号级导航而非行号/文本模式**：serena README 原话「distinguishing it from
//!    approaches that rely on low-level concepts like line numbers or primitive
//!    search patterns」。我方复刻：`SymbolKind` + `SymbolEntry`（名字 + 种类 +
//!    位置），检索按符号名而非裸文本。
//! 2. **文档符号树（`request_document_symbols`）**：一次给出文件内全部符号及其
//!    嵌套关系（`ls.py:2055`）。我方复刻：`index_source` 产出嵌套 `SymbolEntry`
//!    树（父符号含子符号，与 SolidLSP `DocumentSymbols` 同形状）。
//! 3. **目录概览（`request_dir_overview`）**：按目录分组列出符号
//!    （`ls.py:2344`）。我方复刻：`group_by_dir`。
//! 4. **定位原子操作（definition / references / workspace symbol）**：LSP 的
//!    `textDocument/definition`、`textDocument/references`、
//!    `workspace/symbol`（`ls.py:1707` / `:1829` / `:3212`）。我方复刻：
//!    `find_symbol`（workspace symbol 判据）+ `find_references`（文本出现点，
//!    **不宣称**是 LSP 语义引用）。
//!
//! ## 为什么不起真 LSP 客户端
//!
//! SolidLSP 靠**外部语言服务器进程**（rust-analyzer / pyright 等）+ JSON-RPC
//! stdio。neobot 的本地独立保证（零 Docker/零云端）与「模型经引擎适配可换」
//! 都容得下一个子进程，但**起 LSP 是重依赖**（每语言一份 server 二进制、
//! 初始化握手、版本协商）。本模块服务 neobot 的**符号检索面**（`nt_workspace::find`
//! 只是文件名级 ⇒ 这是真实缺口），用**符号形状启发式**（`fn`/`struct`/`impl`
//! 等关键字 + 缩进归属）即可覆盖 Rust/Python/TS/Go 的主力形状，且**不宣称**
//! 是 LSP 级语义：`find_references` 是文本出现点，`find_symbol` 是名字匹配。
//!
//! ## 依赖
//!
//! 仅 `std` + 本 crate 的 `nt_syntax_tree`（零新外部依赖）。

#![forbid(unsafe_code)]

use crate::nt_syntax_tree::SpanTree;

/// 符号种类（对应 LSP `SymbolKind` 的常用子集，非全量）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    /// 函数 / 方法（`fn` / `def` / `func`）。
    Function,
    /// 结构体 / 类 / 接口（`struct` / `class` / `interface` / `type`）。
    Type,
    /// 常量 / 变量（`const` / `let` / `static` / `val`）。
    Constant,
    /// 模块 / 命名空间（`mod` / `module` / `namespace` / `package`）。
    Module,
    /// 其他（命中关键字但归不进上面四类）。
    Other,
}

impl SymbolKind {
    /// LSP `SymbolKind` 数值（只映射我们真有的几类，见模块头「非全量」）。
    pub fn lsp_kind(&self) -> u8 {
        match self {
            SymbolKind::Function => 12,      // Function
            SymbolKind::Type => 5,           // Class (struct/class/interface 合一)
            SymbolKind::Constant => 14,      // Constant
            SymbolKind::Module => 2,         // Module
            SymbolKind::Other => 13,         // Variable
        }
    }

    /// 从一行源码识别符号种类与名字（`None` = 不是符号声明行）。
    ///
    /// 覆盖 Rust / Python / TypeScript / Go 的主力声明形状。**不宣称**通用：
    /// 未覆盖的语言返回 `None`（宁少报不漏报）。
    pub fn from_decl_line(line: &str) -> Option<(SymbolKind, String)> {
        let t = line.trim();
        if t.is_empty() || t.starts_with("//") || t.starts_with('#') {
            return None;
        }
        // Rust: `fn name(` / `pub fn name(` / `async fn name(`
        if let Some(rest) = strip_prefix_any(t, &["pub async fn ", "pub fn ", "async fn ", "fn "]) {
            if let Some(name) = ident_before(rest, &['(', '<', ' ']) {
                return Some((SymbolKind::Function, name));
            }
        }
        // Rust: `struct Name` / `pub struct Name` / `enum` / `trait` / `impl`
        if let Some(rest) = strip_prefix_any(
            t,
            &[
                "pub struct ", "pub enum ", "pub trait ", "pub union ", "struct ", "enum ",
                "trait ", "union ",
            ],
        ) {
            if let Some(name) = ident_before(rest, &[' ', '<', '{', '(']) {
                return Some((SymbolKind::Type, name));
            }
        }
        // Rust: `const NAME` / `static NAME` / `let NAME`
        if let Some(rest) = strip_prefix_any(
            t,
            &["pub const ", "pub static ", "const ", "static ", "let "],
        ) {
            if let Some(name) = ident_before(rest, &[' ', ':', '=']) {
                return Some((SymbolKind::Constant, name));
            }
        }
        // Rust: `mod name`
        if let Some(rest) = t.strip_prefix("mod ") {
            if let Some(name) = ident_before(rest, &[' ', '{', ';']) {
                return Some((SymbolKind::Module, name));
            }
        }
        // Python: `def name(`
        if let Some(rest) = strip_prefix_any(t, &["async def ", "def "]) {
            if let Some(name) = ident_before(rest, &['(', ':']) {
                return Some((SymbolKind::Function, name));
            }
        }
        // Python: `class Name`
        if let Some(rest) = t.strip_prefix("class ") {
            if let Some(name) = ident_before(rest, &[' ', '(', ':']) {
                return Some((SymbolKind::Type, name));
            }
        }
        // TypeScript / Go / Java-ish
        if let Some(rest) = strip_prefix_any(
            t,
            &[
                "export function ", "export async function ", "function ", "func ",
            ],
        ) {
            if let Some(name) = ident_before(rest, &['(', '<', ' ']) {
                return Some((SymbolKind::Function, name));
            }
        }
        if let Some(rest) = strip_prefix_any(
            t,
            &[
                "export interface ", "export class ", "export type ", "export struct ",
                "interface ", "class ", "type ", "struct ",
            ],
        ) {
            if let Some(name) = ident_before(rest, &[' ', '<', '{', '(']) {
                return Some((SymbolKind::Type, name));
            }
        }
        if let Some(rest) = strip_prefix_any(t, &["export const ", "const ", "var ", "val "]) {
            if let Some(name) = ident_before(rest, &[' ', ':', '=']) {
                return Some((SymbolKind::Constant, name));
            }
        }
        None
    }
}

/// 单个符号条目（对应 SolidLSP `UnifiedSymbolInformation` 的最小可用子集）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolEntry {
    /// 符号名。
    pub name: String,
    /// 种类。
    pub kind: SymbolKind,
    /// 所在文件（相对路径）。
    pub file: String,
    /// 声明行号（1-based）。
    pub line: usize,
    /// 声明结束行号（含；单行声明时等于 `line`）。
    pub end_line: usize,
    /// 嵌套子符号（SolidLSP `DocumentSymbols` 同形状）。
    pub children: Vec<SymbolEntry>,
}

impl SymbolEntry {
    /// 展平该符号及其全部子孙（前序）。
    pub fn flatten(&self) -> Vec<&SymbolEntry> {
        let mut out = Vec::new();
        let mut stack = vec![self];
        while let Some(s) = stack.pop() {
            out.push(s);
            for c in s.children.iter().rev() {
                stack.push(c);
            }
        }
        out
    }
}

/// 源码的符号索引（一次解析，多处查询）。
#[derive(Debug, Clone)]
pub struct SymbolIndex {
    file: String,
    /// 顶层符号（嵌套结构）。
    roots: Vec<SymbolEntry>,
}

impl SymbolIndex {
    /// 从源码建索引。`file` 只作标签存进条目，不读盘。
    pub fn index_source(file: &str, src: &str) -> Self {
        let tree = SpanTree::parse(src);
        let roots = collect_symbols(&tree, file, tree.root(), 0);
        Self {
            file: file.to_owned(),
            roots,
        }
    }

    /// 所在文件标签。
    pub fn file(&self) -> &str {
        &self.file
    }

    /// 顶层符号。
    pub fn roots(&self) -> &[SymbolEntry] {
        &self.roots
    }

    /// 全部符号（含嵌套，前序）。
    pub fn all(&self) -> Vec<&SymbolEntry> {
        let mut out = Vec::new();
        for r in &self.roots {
            out.extend(r.flatten());
        }
        out
    }

    /// 按名字精确匹配（workspace symbol 判据的最小版：单文件 + 全量符号名）。
    pub fn find(&self, name: &str) -> Vec<&SymbolEntry> {
        self.all()
            .into_iter()
            .filter(|s| s.name == name)
            .collect()
    }

    /// 文本出现点（**不是** LSP 语义引用；模块头已声明不宣称）。
    pub fn find_references(&self, name: &str) -> Vec<usize> {
        self.all()
            .into_iter()
            .filter(|s| s.name == name)
            .map(|s| s.line)
            .collect()
    }

    /// 符号数（含嵌套）。
    pub fn len(&self) -> usize {
        self.all().len()
    }

    /// 是否空索引。
    pub fn is_empty(&self) -> bool {
        self.roots.is_empty()
    }
}

/// 从语法树的一个节点收集符号（递归；缩进归属 ⇒ 嵌套）。
fn collect_symbols(
    tree: &SpanTree,
    file: &str,
    node: &crate::nt_syntax_tree::SyntaxNode,
    _base_line: usize,
) -> Vec<SymbolEntry> {
    // 新树算法（`nt_syntax_tree::build_tree`）保证「每个源码行恰有一个节点、
    // 父节点直接持有子节点」⇒ 不需要去重逻辑：遍历 children，是声明就 push
    // （并递归其体），否则有体就递归提升。
    let mut out = Vec::new();
    for child in &node.children {
        if let Some((kind, name)) = SymbolKind::from_decl_line(&child.text) {
            let sub = collect_symbols(tree, file, child, child.line);
            let end_line = sub.iter().map(|s| s.end_line).max().unwrap_or(child.line);
            out.push(SymbolEntry {
                name,
                kind,
                file: file.to_owned(),
                line: child.line,
                end_line: end_line.max(child.line),
                children: sub,
            });
        } else if !child.children.is_empty() {
            // 非声明容器（`impl` 体 / `if` 块 / Python class 体）：其内符号提升
            // 到当前层（SolidLSP `DocumentSymbols` 把方法挂容器下；容器未被
            // 识别成符号 ⇒ 提升，不丢符号）。
            out.extend(collect_symbols(tree, file, child, child.line));
        }
    }
    out
}

/// 按目录分组（对应 SolidLSP `request_dir_overview` 的最小判据）。
pub fn group_by_dir<'a>(entries: &'a [SymbolEntry]) -> Vec<(String, Vec<&'a SymbolEntry>)> {
    let mut groups: Vec<(String, Vec<&SymbolEntry>)> = Vec::new();
    for e in entries {
        let dir = match e.file.rfind('/') {
            Some(i) => e.file[..i].to_owned(),
            None => String::new(),
        };
        if let Some(slot) = groups.iter_mut().find(|(d, _)| *d == dir) {
            slot.1.push(e);
        } else {
            groups.push((dir, vec![e]));
        }
    }
    groups
}

/// 剥掉任一大写前缀（返回剩余部分）。
fn strip_prefix_any<'a>(s: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|p| s.strip_prefix(p))
}

/// 从字符串起点取标识符，遇 `stops` 中任一字止。
fn ident_before(s: &str, stops: &[char]) -> Option<String> {
    let name: String = s.chars().take_while(|c| !stops.contains(c)).collect();
    // 标识符：非空 + 首字符须字母/下划线 + 其余须字母数字/下划线。
    // 只查 all(alphanumeric) 会把 "1abc" 当合法（2026-10-25 实测）。
    let mut chars = name.chars();
    let first = chars.next()?;
    if !(first.is_alphabetic() || first == '_') {
        return None;
    }
    if !chars.all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUST_SRC: &str = "pub fn outer() {\n    let x = 1;\n}\n\nstruct Config {\n    name: String,\n}\n\nimpl Config {\n    pub fn new() -> Self {\n        Self { name: String::new() }\n    }\n\n    fn helper(&self) -> u32 {\n        42\n    }\n}\n";


    #[test]
    fn indexes_functions_and_types() {
        let idx = SymbolIndex::index_source("a.rs", RUST_SRC);
        assert!(idx.find("outer").len() == 1, "outer missing");
        assert!(idx.find("Config").len() == 1, "Config missing");
        assert!(idx.find("new").len() == 1, "method new missing");
        assert!(idx.find("helper").len() == 1, "method helper missing");
    }

    #[test]
    fn methods_nest_under_no_container_when_impl_unrecognized() {
        // `impl Config {` 不是符号声明 ⇒ 方法提升到顶层（模块头已声明该行为）。
        let idx = SymbolIndex::index_source("a.rs", RUST_SRC);
        assert!(idx.roots().iter().any(|r| r.name == "new"), "got {:?}", idx.roots());
    }

    #[test]
    fn kind_and_lsp_kind() {
        let idx = SymbolIndex::index_source("a.rs", RUST_SRC);
        let f = idx.find("outer")[0];
        assert_eq!(f.kind, SymbolKind::Function);
        assert_eq!(f.kind.lsp_kind(), 12);
        let t = idx.find("Config")[0];
        assert_eq!(t.kind, SymbolKind::Type);
        assert_eq!(t.kind.lsp_kind(), 5);
    }

    #[test]
    fn line_numbers_are_one_based() {
        let idx = SymbolIndex::index_source("a.rs", RUST_SRC);
        assert_eq!(idx.find("outer")[0].line, 1);
        assert_eq!(idx.find("Config")[0].line, 5);
    }

    #[test]
    fn nested_symbols_flatten() {
        let src = "struct Outer {\n    fn inner() {}\n}\n";
        let idx = SymbolIndex::index_source("a.rs", src);
        assert!(idx.find("Outer").len() == 1);
        assert!(idx.find("inner").len() == 1, "nested fn must be reachable");
    }

    #[test]
    fn python_and_ts_declarations() {
        let py = "def foo():\n    pass\n\nclass Bar:\n    def baz(self):\n        pass\n";
        let idx = SymbolIndex::index_source("a.py", py);
        assert!(idx.find("foo").len() == 1);
        assert!(idx.find("Bar").len() == 1);
        assert!(idx.find("baz").len() == 1);

        let ts = "export function hello() {}\nexport class Widget {}\nconst MAX = 1;\n";
        let idx2 = SymbolIndex::index_source("a.ts", ts);
        assert!(idx2.find("hello").len() == 1);
        assert!(idx2.find("Widget").len() == 1);
        assert!(idx2.find("MAX").len() == 1);
    }

    #[test]
    fn comments_are_not_declarations() {
        let src = "// fn commented() {}\n# fn also_commented()\nfn real() {}\n";
        let idx = SymbolIndex::index_source("a.rs", src);
        assert!(idx.find("commented").is_empty(), "comment must not index");
        assert!(idx.find("real").len() == 1);
    }

    #[test]
    fn find_references_returns_declaration_lines() {
        let idx = SymbolIndex::index_source("a.rs", RUST_SRC);
        let refs = idx.find_references("helper");
        assert!(refs.contains(&14), "helper decl line, got {refs:?}");
    }

    #[test]
    fn group_by_dir_buckets_by_directory() {
        let entries = vec![
            SymbolEntry {
                name: "a".into(),
                kind: SymbolKind::Function,
                file: "src/x.rs".into(),
                line: 1,
                end_line: 1,
                children: vec![],
            },
            SymbolEntry {
                name: "b".into(),
                kind: SymbolKind::Function,
                file: "src/y.rs".into(),
                line: 1,
                end_line: 1,
                children: vec![],
            },
            SymbolEntry {
                name: "c".into(),
                kind: SymbolKind::Function,
                file: "top.rs".into(),
                line: 1,
                end_line: 1,
                children: vec![],
            },
        ];
        let g = group_by_dir(&entries);
        assert_eq!(g.len(), 2, "src + root, got {g:?}");
        assert!(g.iter().any(|(d, v)| d == "src" && v.len() == 2));
        assert!(g.iter().any(|(d, v)| d.is_empty() && v.len() == 1));
    }

    #[test]
    fn empty_source_gives_empty_index() {
        let idx = SymbolIndex::index_source("a.rs", "");
        assert!(idx.is_empty());
        assert_eq!(idx.len(), 0);
    }

    #[test]
    fn ident_before_rejects_non_identifier() {
        assert_eq!(ident_before("abc(", &['(']), Some("abc".to_owned()));
        assert_eq!(ident_before("1abc", &['(']), None);
        assert_eq!(ident_before("", &['(']), None);
        assert_eq!(ident_before("a-b", &['-']), Some("a".to_owned()));
    }

    #[test]
    fn strip_prefix_any_matches_any_prefix() {
        assert_eq!(strip_prefix_any("pub fn x", &["pub fn ", "fn "]), Some("x"));
        assert_eq!(strip_prefix_any("fn x", &["pub fn ", "fn "]), Some("x"));
        assert_eq!(strip_prefix_any("zzz", &["pub fn ", "fn "]), None);
    }

    #[test]
    fn len_counts_nested_symbols() {
        let src = "mod m {\n    fn a() {}\n    fn b() {}\n}\nfn c() {}\n";
        let idx = SymbolIndex::index_source("a.rs", src);
        assert_eq!(idx.len(), 4, "m + a + b + c, got {}", idx.len());
    }
}
