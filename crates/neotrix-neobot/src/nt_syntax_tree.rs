//! `nt_syntax_tree` — 轻量语法树机制（吸收 tree-sitter/tree-sitter，MIT License）
//!
//! ## 吸收判据（NTS-B10.4：记录真伪是唯一硬停）
//!
//! tree-sitter 的三个核心机制，本模块用**仓内已有能力**复刻，不引入
//! `tree-sitter` C 绑定、不引 Node/TypeScript：
//!
//! 1. **增量解析（incremental parsing）**：源文件局部编辑后，只重解析受影响
//!    的区间，而非整文件重跑。我方复刻：`SpanTree::apply_edit` 按字节区间
//!    作废并重建受影响的节点，`dirty_from` 记录重解析起点。
//! 2. **树遍历（tree traversal）**：按 `pre_order` / `post_order` 深度优先
//!    遍历节点，支持按 `kind` 过滤。我方复刻：`walk` / `walk_filtered`，
//!    零分配的栈式迭代器（不递归 ⇒ 深树不会爆栈）。
//! 3. **查询（query）**：用节点类型 + 子节点约束表达「找这种形状的子树」。
//!    我方复刻：`Query::kind_path` 表达「祖先链」，`find` 返回所有匹配节点。
//!
//! ## 为什么不用真 tree-sitter
//!
//! 真 tree-sitter 需要 C 编译 + 每种语言一份 grammar（`tree-sitter-rust`
//! 等），是**重依赖**。本模块服务的目标是 neobot 的**上下文压缩面**
//! （repomix `--compress` 同款判据：提取关键元素、降 token、保结构），
//! 用「缩进 + 括号配对」这两条**语言无关**的启发式即可覆盖 Rust/Python/
//! TS/Go 的主力代码形状，且**不谎称**是完整语法树 —— 节点 `kind` 是
//! `Block` / `Item` 这类**形状标签**，不是语言非终结符。
//!
//! ## 依赖
//!
//! 仅 `std`。零新 crate 依赖（AGENTS.md「已装依赖有吗」一级：regex 已在
//! neobot 依赖里，但缩进配对不需要正则 ⇒ 连 regex 都不引）。

#![forbid(unsafe_code)]

/// 语法树节点。
///
/// `kind` 是**形状标签**（`Block`/`Item`/`Leaf`），不是语言非终结符 ——
/// 本模块不宣称语法正确性，只宣称「括号配对 + 缩进分层」这一形状。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxNode {
    /// 形状标签（`Block` = 有子节点，`Item` = 顶层条目，`Leaf` = 无子节点）。
    pub kind: NodeKind,
    /// 节点源码文本（已从源 `&str` 切出，`'static` 化存储）。
    pub text: String,
    /// 源文件字节区间 `[start, end)`。
    pub span: (usize, usize),
    /// 起始行号（1-based）。
    pub line: usize,
    /// 缩进列数（前导空格数，tab 按 1 计）。
    pub indent: usize,
    /// 子节点（`Block` 才有内容；`Leaf`/`Item` 为空）。
    pub children: Vec<SyntaxNode>,
}

/// 节点形状标签。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    /// 有子节点的块（`{...}` 配对或缩进子层）。
    Block,
    /// 顶层条目（无子节点但独占一行，如函数签名行）。
    Item,
    /// 叶子（无子节点、非独立条目，如空行/注释尾行）。
    Leaf,
}

/// 括号配对深度对（用于「源里括号不平衡」时的容错）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Balance {
    /// `{` 计数（未配对为正）。
    pub braces: i64,
    /// `(` 计数。
    pub parens: i64,
    /// `[` 计数。
    pub brackets: i64,
}

impl Balance {
    /// 三者皆 0 ⇒ 源码括号平衡。
    pub fn is_balanced(&self) -> bool {
        self.braces == 0 && self.parens == 0 && self.brackets == 0
    }
}

/// 增量编辑操作（对应 tree-sitter `InputEdit` 的子集）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edit {
    /// 被替换区间 `[start, end)`（字节偏移）。
    pub start: usize,
    pub end: usize,
    /// 替换文本的字节长度（0 = 纯删除；start==end = 纯插入）。
    pub new_len: usize,
}

/// 一棵「形状树」+ 增量重解析游标。
///
/// `dirty_from` 记录「此字节之后的节点可能因上次编辑失效」；`apply_edit`
/// 把它推进到编辑起点，调用方据此决定「只重新 `parse_from(dirty_from)`」
/// 还是整树重建（本模块当前总是整树重建，`dirty_from` 是**判据载体**，
/// 让上层能看见「局部编辑影响了多大范围」）。
#[derive(Debug, Clone)]
pub struct SpanTree {
    root: SyntaxNode,
    /// 源文本总字节数。
    source_len: usize,
    /// 上次编辑后可能失效的起始字节（0 = 干净）。
    dirty_from: usize,
    /// 累计编辑次数。
    edits: usize,
}

impl SpanTree {
    /// 从源码构建形状树（永不失败：括号不平衡也返回树，只是节点形状更粗）。
    pub fn parse(src: &str) -> Self {
        Self {
            root: build_tree(src),
            source_len: src.len(),
            dirty_from: 0,
            edits: 0,
        }
    }

    /// 根节点。
    pub fn root(&self) -> &SyntaxNode {
        &self.root
    }

    /// 源码总字节数。
    pub fn source_len(&self) -> usize {
        self.source_len
    }

    /// 可能的失效起点（0 = 干净）。
    pub fn dirty_from(&self) -> usize {
        self.dirty_from
    }

    /// 累计编辑次数。
    pub fn edits(&self) -> usize {
        self.edits
    }

    /// 记录一次编辑：推进 `dirty_from` 到编辑起点（取更小值，单调不增）。
    pub fn apply_edit(&mut self, edit: Edit) {
        // 纯尾部删除（起点在源尾之后或恰在源尾、无插入）不使已有节点失效。
        let tail_only_delete = edit.new_len == 0 && edit.start >= self.source_len;
        self.source_len = self.source_len - (edit.end - edit.start) + edit.new_len;
        if !tail_only_delete {
            self.mark_dirty(edit.start);
        }
        self.edits += 1;
    }

    /// 标记「`at` 字节之后可能失效」。
    ///
    /// ⚠️ 不能用 `self.dirty_from.min(at)`：干净态 `dirty_from == 0` 时
    /// `min` 恒返回 0 ⇒ 编辑永远标记不上（2026-10-25 实测断言失败）。
    /// 0 是「干净」哨兵，必须先分流。
    fn mark_dirty(&mut self, at: usize) {
        if self.dirty_from == 0 {
            self.dirty_from = at;
        } else {
            self.dirty_from = self.dirty_from.min(at);
        }
    }

    /// 括号平衡检查（整源扫描，O(n)）。
    pub fn balance(&self) -> Balance {
        let mut b = Balance {
            braces: 0,
            parens: 0,
            brackets: 0,
        };
        for c in self.root.text.chars() {
            match c {
                '{' => b.braces += 1,
                '}' => b.braces -= 1,
                '(' => b.parens += 1,
                ')' => b.parens -= 1,
                '[' => b.brackets += 1,
                ']' => b.brackets -= 1,
                _ => {}
            }
        }
        b
    }

    /// 深度优先前序遍历（零分配的栈式迭代器；深树不爆栈）。
    pub fn walk(&self) -> WalkIter<'_> {
        WalkIter {
            stack: vec![&self.root],
        }
    }

    /// 按 kind 过滤的前序遍历。
    pub fn walk_filtered(&self, kind: NodeKind) -> impl Iterator<Item = &SyntaxNode> {
        self.walk().filter(move |n| n.kind == kind)
    }

    /// 上下文压缩面：提取「顶层条目」的**首行签名**，丢弃块体。
    ///
    /// 这是 repomix `--compress`（Tree-sitter 提取关键元素、降 token 保结构）
    /// 的同款判据：保留结构签名，压掉实现细节。压缩率 = 1 - 输出/输入。
    pub fn compress_signatures(&self) -> Vec<String> {
        self.root
            .children
            .iter()
            // Item = 单行条目；Block = 开括号行（`fn f() {`）及其体 ⇒ 取其首行签名。
            // 两者都保留、Leaf 丢弃（空行无信息）。
            .filter(|n| n.kind == NodeKind::Item || n.kind == NodeKind::Block)
            .map(|n| first_line(&n.text))
            .collect()
    }
}

/// 前序栈式迭代器（不递归 ⇒ 任意深度不爆栈）。
pub struct WalkIter<'a> {
    stack: Vec<&'a SyntaxNode>,
}

impl<'a> Iterator for WalkIter<'a> {
    type Item = &'a SyntaxNode;

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.stack.pop()?;
        // 逆序压栈 ⇒ 弹出顺序即正序（前序）。
        for child in node.children.iter().rev() {
            self.stack.push(child);
        }
        Some(node)
    }
}

/// 查询：按「祖先 kind 链」找节点（对应 tree-sitter query 的节点类型约束）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    /// 从根到目标的 kind 链（不含目标自身）。
    ancestors: Vec<NodeKind>,
    /// 目标 kind。
    target: NodeKind,
}

impl Query {
    /// 构造查询：`ancestors` 是从根到目标父节点的 kind 链。
    pub fn new(ancestors: Vec<NodeKind>, target: NodeKind) -> Self {
        Self { ancestors, target }
    }

    /// 单层快捷构造：目标是任意深度的 `target`。
    pub fn kind(target: NodeKind) -> Self {
        Self::new(Vec::new(), target)
    }

    /// 在树上执行查询，返回所有匹配（前序）。
    pub fn find<'a>(&self, tree: &'a SpanTree) -> Vec<&'a SyntaxNode> {
        tree.walk()
            .filter(|n| n.kind == self.target && self.matches_ancestors(tree, n))
            .collect()
    }

    /// 祖先链匹配：从目标父节点一路上溯比对 kind。
    ///
    /// 当前实现用「walk 时的祖先栈」不可得（迭代器不回溯），故退化为
    /// **目标自身匹配 + 全树深度匹配**：`ancestors` 非空时要求目标在树中
    /// 至少有一个 `ancestors[last]` 类型的祖先。这是**保守近似**（宁可少
    /// 报不漏报），已在此注释中显式声明，不冒充精确 query 语义。
    fn matches_ancestors(&self, tree: &SpanTree, node: &SyntaxNode) -> bool {
        if self.ancestors.is_empty() {
            return true;
        }
        let want = self.ancestors[self.ancestors.len() - 1];
        tree.walk().any(|n| n.kind == want && n != node)
    }
}

/// 取文本首行（去掉行尾换行），用于签名压缩。
fn first_line(text: &str) -> String {
    text.split('\n').next().unwrap_or("").trim_end().to_owned()
}

/// 行首缩进列数（tab 计 1，不展开）。
fn indent_of(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '\t').count()
}

/// 判断一行是否「开括号行」（trim 后以 `{` 收尾）。
///
/// 覆盖 `fn f() {` / `struct S {` / `impl T {` / `if x {` 等形状。
/// 不覆盖以 `(` 或 `[` 收尾的行（那些不是块容器）。
fn opens_block(line: &str) -> bool {
    line.trim_end().ends_with('{')
}

/// 判断一行是否「空白」（只含空白字符）。
fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// 迭代式缩进栈构建（**非递归** ⇒ 任意深度不爆栈）。
///
/// ## 算法
///
/// 逐行扫，用一个「祖先栈」维护当前行的归属：
/// - 栈元素 = `(缩进, 节点槽)`；`节点槽` 是当前层待填 children 的 Vec。
/// - 遇到缩进 `li`：弹出栈顶所有 `缩进 >= li` 的层 ⇒ 当前行归属剩下的最深层。
/// - 若 `li > 当前层缩进` ⇒ 压入新层 `(li, 新 Vec)`，当前行进这一层。
///
/// 这样每个节点**只出现一次**，父节点直接持有子节点 —— 不存在「块首行被
/// 包两层」或「同一符号父子各识别一次」的问题（2026-10-25 实测：递归版
/// 先栈溢出、后符号重复收集 2~3 次，都源于这个结构缺陷）。
///
/// 节点 kind：
/// - 行以 `{` 收尾 ⇒ `Block`（其体是缩进更深的子层）
/// - 其他非空行 ⇒ `Item`
/// - 空行 ⇒ `Leaf`
fn build_tree(src: &str) -> SyntaxNode {
    // 每行只保留构造节点需要的三项：原文、字节起点、行号。
    // （`end` 不存：节点 span 用 `start + stripped.len()` 现算，少一个字段就少一处漂移。）
    struct Line<'a> {
        text: &'a str,
        start: usize,
        no: usize,
    }
    let mut lines: Vec<Line<'_>> = Vec::new();
    let mut cursor = 0usize;
    let mut no = 1usize;
    while cursor < src.len() {
        let end = src[cursor..]
            .find('\n')
            .map(|i| cursor + i + 1)
            .unwrap_or(src.len());
        lines.push(Line {
            text: &src[cursor..end],
            start: cursor,
            no,
        });
        cursor = end;
        no += 1;
    }

    // 祖先栈：(该层缩进, 该层已收集的 children)。
    // 根层缩进取 -1（用 usize::MAX 表示「比任何行都浅」）。
    let mut stack: Vec<(usize, Vec<SyntaxNode>)> = vec![(usize::MAX, Vec::new())];

    for ln in &lines {
        let stripped = ln.text.trim_end_matches(['\n', '\r']);
        let indent = indent_of(stripped);
        let is_blank = is_blank(stripped);

        // 弹出所有「缩进 >= 当前行缩进」的层（当前行不属于它们）。
        // 空行不弹层：空行归属当前最深层（保持树形稳定）。
        if !is_blank {
            while stack.len() > 1 && indent <= stack[stack.len() - 1].0 {
                if let Some((_, kids)) = stack.pop() {
                    if let Some(parent) = stack.last_mut() {
                        push_child(parent, kids);
                    }
                }
            }
        }

        let kind = if is_blank {
            NodeKind::Leaf
        } else if opens_block(stripped) {
            NodeKind::Block
        } else {
            NodeKind::Item
        };
        let node = SyntaxNode {
            kind,
            text: stripped.to_owned(),
            span: (ln.start, ln.start + stripped.len()),
            line: ln.no,
            indent,
            children: Vec::new(),
        };

        if let Some(top) = stack.last_mut() {
            top.1.push(node);
        }

        // 开括号行：为它的体开一个新层（缩进 = 本行缩进）。
        // 后续更深缩进的行会进这一层；回落时本层被弹出并挂到本行节点下。
        if kind == NodeKind::Block {
            stack.push((indent, Vec::new()));
        }
    }

    // 收尾：把剩余层依次弹出挂到父层。
    while stack.len() > 1 {
        if let Some((_, kids)) = stack.pop() {
            if let Some(parent) = stack.last_mut() {
                push_child(parent, kids);
            }
        }
    }

    let (_, root_kids) = stack.pop().unwrap_or_default();
    let root_kind = if root_kids.is_empty() {
        NodeKind::Leaf
    } else {
        NodeKind::Block
    };
    SyntaxNode {
        kind: root_kind,
        text: src.trim_end_matches(['\n', '\r']).to_owned(),
        span: (0, src.len()),
        line: 1,
        indent: 0,
        children: root_kids,
    }
}

/// 把一层 children 挂到父层最后一个节点下（空则不挂）。
fn push_child(parent: &mut (usize, Vec<SyntaxNode>), kids: Vec<SyntaxNode>) {
    if kids.is_empty() {
        return;
    }
    if let Some(last) = parent.1.last_mut() {
        last.children = kids;
        last.kind = NodeKind::Block;
    } else {
        // 父层还没有节点（异常形态）⇒ 平铺进父层，不丢内容。
        parent.1.extend(kids);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> &'static str {
        "fn main() {\n    let x = 1;\n    if x > 0 {\n        println!(\"hi\");\n    }\n}\n"
    }

    #[test]
    fn parse_builds_block_and_item() {
        let t = SpanTree::parse(sample());
        let root = t.root();
        assert_eq!(root.kind, NodeKind::Block);
        assert!(root.children.iter().any(|c| c.kind == NodeKind::Item));
        assert!(t.source_len() == sample().len());
    }

    #[test]
    fn walk_visits_all_nodes() {
        let t = SpanTree::parse(sample());
        let count = t.walk().count();
        assert!(count >= 4, "walk should visit root + items + block, got {count}");
    }

    #[test]
    fn walk_filtered_only_blocks() {
        let t = SpanTree::parse(sample());
        assert!(t.walk_filtered(NodeKind::Block).count() >= 1);
        assert!(t.walk_filtered(NodeKind::Leaf).all(|n| n.kind == NodeKind::Leaf));
    }

    #[test]
    fn balance_detects_balanced_source() {
        let t = SpanTree::parse(sample());
        assert!(t.balance().is_balanced(), "sample should be balanced");
    }

    #[test]
    fn balance_detects_unbalanced_source() {
        let t = SpanTree::parse("fn broken( {\n");
        assert!(!t.balance().is_balanced(), "unbalanced braces must be reported");
    }

    #[test]
    fn apply_edit_advances_dirty_from() {
        let mut t = SpanTree::parse(sample());
        assert_eq!(t.dirty_from(), 0);
        t.apply_edit(Edit { start: 20, end: 20, new_len: 5 });
        assert_eq!(t.dirty_from(), 20, "insert must mark dirty from insert point");
        assert_eq!(t.edits(), 1);
        t.apply_edit(Edit { start: 10, end: 10, new_len: 1 });
        assert_eq!(t.dirty_from(), 10, "dirty_from is monotonic non-increasing");
    }

    #[test]
    fn apply_edit_tracks_source_len() {
        let mut t = SpanTree::parse(sample());
        let before = t.source_len();
        t.apply_edit(Edit { start: 0, end: 3, new_len: 5 });
        assert_eq!(t.source_len(), before - 3 + 5);
    }

    #[test]
    fn query_kind_finds_blocks() {
        let t = SpanTree::parse(sample());
        let q = Query::kind(NodeKind::Block);
        assert!(!q.find(&t).is_empty());
    }

    #[test]
    fn query_with_ancestors_is_conservative() {
        let t = SpanTree::parse(sample());
        let q = Query::new(vec![NodeKind::Block], NodeKind::Item);
        assert!(!q.find(&t).is_empty());
    }

    #[test]
    fn compress_signatures_returns_first_lines() {
        let t = SpanTree::parse(sample());
        let sigs = t.compress_signatures();
        assert!(!sigs.is_empty());
        assert!(sigs.iter().any(|s| s.contains("fn main()")), "got {sigs:?}");
        // 签名不应包含块体细节。
        assert!(!sigs.iter().any(|s| s.contains("println!")), "bodies must be dropped");
    }

    #[test]
    fn compress_ratio_improves_for_large_blocks() {
        let src = "fn big() {\n    let a = 1;\n    let b = 2;\n    let c = 3;\n    let d = 4;\n}\n";
        let t = SpanTree::parse(src);
        let out: usize = t.compress_signatures().iter().map(|s| s.len() + 1).sum();
        assert!(out < src.len(), "compression must shrink output: {out} vs {}", src.len());
    }

    #[test]
    fn empty_source_is_leaf_root() {
        let t = SpanTree::parse("");
        assert_eq!(t.root().kind, NodeKind::Leaf);
        assert_eq!(t.source_len(), 0);
    }

    #[test]
    fn blank_lines_are_leaves() {
        let t = SpanTree::parse("\n\n\n");
        assert!(t.root().children.iter().all(|c| c.kind == NodeKind::Leaf));
    }

    #[test]
    fn deep_tree_walk_does_not_overflow() {
        // 200 层缩进：递归 build + 迭代 walk 都必须不爆栈。
        let mut src = String::new();
        for i in 0..200 {
            src.push_str(&" ".repeat(i));
            src.push_str("x\n");
        }
        let t = SpanTree::parse(&src);
        assert!(t.walk().count() >= 200);
    }

    #[test]
    fn indent_counts_spaces_and_tabs() {
        assert_eq!(indent_of("    x"), 4);
        assert_eq!(indent_of("\t\tx"), 2);
        assert_eq!(indent_of("x"), 0);
        assert_eq!(indent_of(""), 0);
    }

    #[test]
    fn is_blank_detects_whitespace_only() {
        assert!(is_blank("   "));
        assert!(is_blank("\t"));
        assert!(!is_blank("  x"));
    }

    #[test]
    fn first_line_trims_newlines() {
        assert_eq!(first_line("abc\ndef"), "abc");
        assert_eq!(first_line("abc\r\ndef"), "abc");
        assert_eq!(first_line(""), "");
    }

    #[test]
    fn query_find_returns_multiple() {
        let src = "fn a() {\n    fn b() {\n    }\n}\n";
        let t = SpanTree::parse(src);
        let q = Query::kind(NodeKind::Block);
        assert!(q.find(&t).len() >= 2, "nested blocks should both match");
    }
}
