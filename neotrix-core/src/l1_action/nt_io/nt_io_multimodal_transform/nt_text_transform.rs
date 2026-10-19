//! NT-IO multimodal_transform — 文本模态: 图表语义模型与渲染 (`nt_text_transform`).
//!
//! G17 吸收 (pretty-mermaid-skills + diagram-design): 27 种视觉类型分类、
//! 语义/布局解耦 (`DiagramModel` + ASCII 框线 / Mermaid 文本)。零外部渲染依赖。

// ────────────────────────────────────────────────────────────────────────────
// Diagram/Chart Rendering (G17) — 语义模型与布局表现解耦
// ────────────────────────────────────────────────────────────────────────────

/// 27 种视觉类型分类 (吸收自 pretty-mermaid-skills / diagram-design)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum VisualType {
    #[default]
    Flowchart,
    Sequence,
    Class,
    State,
    EntityRelation,
    Gantt,
    Pie,
    Quadrant,
    Architecture,
    Network,
    Timeline,
    Radar,
    Sankey,
    Mindmap,
    GitGraph,
    ERDiagram,
    BarChart,
    LineChart,
    Scatter,
    Histogram,
    Heatmap,
    TreeMap,
    Bubble,
    DecisionTree,
    VenDiagram,
    C4Model,
    Other,
}

impl VisualType {
    /// 全量 27 类 (供分类/校验/测试)。
    pub const ALL: [VisualType; 27] = [
        VisualType::Flowchart,
        VisualType::Sequence,
        VisualType::Class,
        VisualType::State,
        VisualType::EntityRelation,
        VisualType::Gantt,
        VisualType::Pie,
        VisualType::Quadrant,
        VisualType::Architecture,
        VisualType::Network,
        VisualType::Timeline,
        VisualType::Radar,
        VisualType::Sankey,
        VisualType::Mindmap,
        VisualType::GitGraph,
        VisualType::ERDiagram,
        VisualType::BarChart,
        VisualType::LineChart,
        VisualType::Scatter,
        VisualType::Histogram,
        VisualType::Heatmap,
        VisualType::TreeMap,
        VisualType::Bubble,
        VisualType::DecisionTree,
        VisualType::VenDiagram,
        VisualType::C4Model,
        VisualType::Other,
    ];

    pub fn name(self) -> &'static str {
        match self {
            VisualType::Flowchart => "flowchart",
            VisualType::Sequence => "sequence",
            VisualType::Class => "class",
            VisualType::State => "state",
            VisualType::EntityRelation => "entity_relation",
            VisualType::Gantt => "gantt",
            VisualType::Pie => "pie",
            VisualType::Quadrant => "quadrant",
            VisualType::Architecture => "architecture",
            VisualType::Network => "network",
            VisualType::Timeline => "timeline",
            VisualType::Radar => "radar",
            VisualType::Sankey => "sankey",
            VisualType::Mindmap => "mindmap",
            VisualType::GitGraph => "git_graph",
            VisualType::ERDiagram => "er_diagram",
            VisualType::BarChart => "bar_chart",
            VisualType::LineChart => "line_chart",
            VisualType::Scatter => "scatter",
            VisualType::Histogram => "histogram",
            VisualType::Heatmap => "heatmap",
            VisualType::TreeMap => "tree_map",
            VisualType::Bubble => "bubble",
            VisualType::DecisionTree => "decision_tree",
            VisualType::VenDiagram => "venn_diagram",
            VisualType::C4Model => "c4_model",
            VisualType::Other => "other",
        }
    }

    /// 从源文本关键词分类。语义先行: 命中即返回, 兜底 Other。
    pub fn classify(source: &str) -> VisualType {
        let s = source.to_lowercase();
        // 精确 Mermaid 类型头 (如 `flowchart TD` / `sequenceDiagram`)。
        if s.contains("sequencediagram") || s.contains("sequence diagram") {
            return VisualType::Sequence;
        }
        if s.contains("classdiagram") {
            return VisualType::Class;
        }
        if s.contains("statediagram") || s.contains("state diagram") {
            return VisualType::State;
        }
        if s.contains("gantt") {
            return VisualType::Gantt;
        }
        if s.contains("pie ") || s.starts_with("pie\n") || s.contains("piechart") {
            return VisualType::Pie;
        }
        if s.contains("erdiagram") || s.contains("entity relation") {
            return VisualType::ERDiagram;
        }
        if s.contains("mindmap") || s.contains("mind map") {
            return VisualType::Mindmap;
        }
        if s.contains("gitgraph") || s.contains("git graph") {
            return VisualType::GitGraph;
        }
        if s.contains("sankey") {
            return VisualType::Sankey;
        }
        if s.contains("radar") {
            return VisualType::Radar;
        }
        if s.contains("timeline") {
            return VisualType::Timeline;
        }
        if s.contains("heatmap") {
            return VisualType::Heatmap;
        }
        if s.contains("histogram") {
            return VisualType::Histogram;
        }
        if s.contains("scatter") {
            return VisualType::Scatter;
        }
        if s.contains("bubble chart") || s.contains("bubblechart") {
            return VisualType::Bubble;
        }
        if s.contains("tree map") || s.contains("treemap") {
            return VisualType::TreeMap;
        }
        if s.contains("bar chart") || s.contains("barchart") {
            return VisualType::BarChart;
        }
        if s.contains("line chart") || s.contains("linechart") {
            return VisualType::LineChart;
        }
        if s.contains("venn") || s.contains("ven diagram") {
            return VisualType::VenDiagram;
        }
        if s.contains("decision tree") {
            return VisualType::DecisionTree;
        }
        if s.contains("c4 model") || s.contains("c4model") {
            return VisualType::C4Model;
        }
        if s.contains("quadrant") {
            return VisualType::Quadrant;
        }
        if s.contains("architecture") || s.contains("arch diagram") {
            return VisualType::Architecture;
        }
        if s.contains("network") || s.contains("topology") {
            return VisualType::Network;
        }
        if s.contains("flowchart") || s.contains("flow chart") || s.contains("->") {
            return VisualType::Flowchart;
        }
        VisualType::Other
    }
}

/// 图节点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramNode {
    pub id: String,
    pub label: String,
    pub kind: NodeKind,
}

/// 节点形状。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Process,
    Decision,
    Terminator,
    Data,
    Subprocess,
}

impl NodeKind {
    fn shape(self) -> (char, char) {
        // (左右框符) — Process 用方框, Decision 用尖括号, 数据用双线。
        match self {
            NodeKind::Process => ('[', ']'),
            NodeKind::Decision => ('<', '>'),
            NodeKind::Terminator => ('(', ')'),
            NodeKind::Data => ('{', '}'),
            NodeKind::Subprocess => ('(', ')'),
        }
    }
}

/// 有向边。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagramEdge {
    pub from: String,
    pub to: String,
    pub label: Option<String>,
}

/// 语义图模型 — 与布局表现解耦。
#[derive(Debug, Clone, Default)]
pub struct DiagramModel {
    pub title: Option<String>,
    pub vtype: VisualType,
    pub nodes: Vec<DiagramNode>,
    pub edges: Vec<DiagramEdge>,
}

impl DiagramModel {
    pub fn new(vtype: VisualType) -> Self {
        Self {
            title: None,
            vtype,
            nodes: Vec::new(),
            edges: Vec::new(),
        }
    }

    pub fn with_title(mut self, title: &str) -> Self {
        self.title = Some(title.to_string());
        self
    }

    pub fn add_node(&mut self, node: DiagramNode) {
        self.nodes.push(node);
    }

    pub fn add_edge(&mut self, edge: DiagramEdge) {
        self.edges.push(edge);
    }

    pub fn node(&self, id: &str) -> Option<&DiagramNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// 出边邻接 (供遍历/布局)。
    pub fn out_edges(&self, id: &str) -> Vec<&DiagramEdge> {
        self.edges.iter().filter(|e| e.from == id).collect()
    }
}

/// 渲染选项。
#[derive(Debug, Clone)]
pub struct RenderOptions {
    /// 是否输出标题横幅。
    pub with_title: bool,
    /// 框线宽度 (字符数)。
    pub box_width: usize,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            with_title: true,
            box_width: 40,
        }
    }
}

/// 从 text-based source 语法解析语义模型。
/// 语法 (每行):
///   `title: <文本>`
///   `<id>: <标签>`   → 节点 (Process)
///   `<id>:<kind>: <标签>` → 节点 (kind ∈ process|decision|terminator|data|subprocess)
///   `<from> -> <to>` 或 `<from> -> <to> [: <label>]` → 边
pub fn parse_diagram(source: &str) -> DiagramModel {
    let vtype = VisualType::classify(source);
    let mut model = DiagramModel::new(vtype);
    for line in source.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("title:") {
            model.title = Some(rest.trim().to_string());
            continue;
        }
        // 边: `a -> b` / `a -> b: label`
        if let Some(arrow) = line.find("->") {
            let from = line[..arrow].trim().to_string();
            let after = line[arrow + 2..].trim();
            let (to, label) = match after.find(':') {
                Some(idx) => (after[..idx].trim().to_string(), Some(after[idx + 1..].trim().to_string())),
                None => (after.to_string(), None),
            };
            if !from.is_empty() && !to.is_empty() {
                model.add_edge(DiagramEdge { from, to, label });
            }
            continue;
        }
        // 节点: `id[:kind]: label`
        let (id, rest) = match line.find(':') {
            Some(idx) => (line[..idx].trim().to_string(), line[idx + 1..].trim()),
            None => {
                // 裸标签 → 以标签为 id
                model.add_node(DiagramNode {
                    id: line.to_string(),
                    label: line.to_string(),
                    kind: NodeKind::Process,
                });
                continue;
            }
        };
        let (kind, label) = match rest.find(':') {
            Some(idx) => {
                let kind = match rest[..idx].trim() {
                    "decision" => NodeKind::Decision,
                    "terminator" => NodeKind::Terminator,
                    "data" => NodeKind::Data,
                    "subprocess" => NodeKind::Subprocess,
                    _ => NodeKind::Process,
                };
                (kind, rest[idx + 1..].trim().to_string())
            }
            None => (NodeKind::Process, rest.to_string()),
        };
        model.add_node(DiagramNode { id, label, kind });
    }
    model
}

/// 渲染主入口: 解析 → ASCII 框线渲染。失败 (空图) 返回 None。
pub fn render_diagram(source: &str) -> Option<String> {
    let model = parse_diagram(source);
    if model.nodes.is_empty() && model.edges.is_empty() {
        return None;
    }
    Some(render_ascii(&model, &RenderOptions::default()))
}

/// Box-drawing ASCII 渲染 — 节点框 + 边 (带标签)。
pub fn render_ascii(model: &DiagramModel, opts: &RenderOptions) -> String {
    let mut out = String::new();
    if opts.with_title {
        if let Some(title) = &model.title {
            out.push_str(&format!("# {title} [{}]\n", model.vtype.name()));
        } else {
            out.push_str(&format!("# diagram [{}]\n", model.vtype.name()));
        }
    }
    // 画布宽度 = max(框线宽度, 内容)。简化: 每节点单行框。
    let width = opts.box_width.max(8);
    let render_box = |label: &str, kind: NodeKind| -> String {
        let (l, r) = kind.shape();
        let label = if label.is_empty() { "(?)" } else { label };
        let inner = width.saturating_sub(2).max(label.len());
        let pad = inner.saturating_sub(label.chars().count());
        let left_pad = pad / 2;
        let right_pad = pad - left_pad;
        format!(
            "{l}{0}{1}{2}{r}",
            " ".repeat(left_pad),
            label,
            " ".repeat(right_pad),
        )
    };
    let top = format!("{}{}{}", "┌", "─".repeat(width.saturating_sub(2)), "┐");
    let bottom = format!("{}{}{}", "└", "─".repeat(width.saturating_sub(2)), "┘");
    for node in &model.nodes {
        out.push_str(&top);
        out.push('\n');
        out.push_str(&render_box(&node.label, node.kind));
        out.push('\n');
        out.push_str(&bottom);
        out.push('\n');
    }
    for edge in &model.edges {
        let from = model.node(&edge.from).map(|n| n.id.clone()).unwrap_or_else(|| edge.from.clone());
        let to = model.node(&edge.to).map(|n| n.id.clone()).unwrap_or_else(|| edge.to.clone());
        if let Some(label) = &edge.label {
            out.push_str(&format!("{from} ──({label})──▶ {to}\n"));
        } else {
            out.push_str(&format!("{from} ──────▶ {to}\n"));
        }
    }
    out
}

/// 从语义模型生成 Mermaid 文本 (flowchart)。
pub fn to_mermaid(model: &DiagramModel) -> String {
    let mut out = String::new();
    out.push_str("flowchart TD\n");
    for node in &model.nodes {
        let shape = match node.kind {
            NodeKind::Process => format!("[{}]", node.label),
            NodeKind::Decision => format!("{{{}}}", node.label),
            NodeKind::Terminator => format!("(({}))", node.label),
            NodeKind::Data => format!("[{}]", node.label),
            NodeKind::Subprocess => format!("[[{}]]", node.label),
        };
        out.push_str(&format!("    {} {shape}\n", node.id));
    }
    for edge in &model.edges {
        let label = edge.label.as_ref().map(|l| format!("|{l}|")).unwrap_or_default();
        out.push_str(&format!("    {} --{label}--> {}\n", edge.from, edge.to));
    }
    out
}

/// 渲染为 Mermaid 文本的便捷入口 (KB 落盘 / CLI 展示)。
pub fn render_mermaid(source: &str) -> Option<String> {
    let model = parse_diagram(source);
    if model.nodes.is_empty() && model.edges.is_empty() {
        return None;
    }
    Some(to_mermaid(&model))
}

// ============================================================================
// F7：Mermaid 子集 → DiagramModel（TUI 实录文本 tier 真渲染；fail-closed）
// ============================================================================

/// 每语句解析位置的字节游标。
struct MermaidCur<'a> {
    s: &'a str,
    i: usize,
}

impl<'a> MermaidCur<'a> {
    fn rest(&self) -> &'a str {
        &self.s[self.i..]
    }

    fn skip_ws(&mut self) {
        while self.rest().starts_with(' ') || self.rest().starts_with('\t') {
            self.i += 1;
        }
    }
}

/// 前导连续 `ch` 字节数。
fn run_len(s: &str, ch: u8) -> usize {
    s.bytes().take_while(|b| *b == ch).count()
}

/// 定义/更新节点（保首见序：已存在则原位改标签与形状）。
fn define_mermaid_node(model: &mut DiagramModel, id: &str, kind: NodeKind, label: String) {
    if let Some(n) = model.nodes.iter_mut().find(|n| n.id == id) {
        n.kind = kind;
        n.label = label;
    } else {
        model.add_node(DiagramNode {
            id: id.to_string(),
            label,
            kind,
        });
    }
}

/// 管道标签 `|标签|`（可缺省）；开 `|` 未闭 ⇒ `None`（fail-closed）。
fn parse_pipe_label(s: &str) -> Option<(Option<String>, usize)> {
    if !s.starts_with('|') {
        return Some((None, 0));
    }
    let rel = s[1..].find('|')?;
    let label = s[1..1 + rel].trim();
    let label = if label.is_empty() {
        None
    } else {
        Some(label.to_string())
    };
    Some((label, 1 + rel + 1))
}

/// 嵌标签箭头 `-- 标签 -->` / `== 标签 ==>`：在 `start` 后找「run≥2 且紧跟 `>`」
/// 的下一段；其前文本即标签（空/含 `>` ⇒ `None`，防吞拓扑）。
fn find_embedded_label(s: &str, start: usize, ch: u8) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    let mut j = start;
    while j < bytes.len() {
        if bytes[j] == ch {
            let run = run_len(&s[j..], ch);
            if run >= 2 && bytes.get(j + run) == Some(&b'>') {
                let label = s[start..j].trim();
                if label.is_empty() || label.contains('>') {
                    return None;
                }
                return Some((label.to_string(), j + run + 1));
            }
            j += run;
        } else {
            j += 1;
        }
    }
    None
}

/// 箭头（`-->`/`---`/`-.->`/`==>` ＋两种标签形）；返回 (标签, 消费字节)。
fn parse_mermaid_arrow(s: &str) -> Option<(Option<String>, usize)> {
    // 字面箭头（可带管道标签）。
    for lit in ["-.->", "==>", "-->"] {
        if let Some(after) = s.strip_prefix(lit) {
            let (label, extra) = parse_pipe_label(after)?;
            return Some((label, lit.len() + extra));
        }
    }
    // 斜点嵌标签 `-. 标签 .->`。
    if let Some(after) = s.strip_prefix("-.") {
        let pos = after.find(".->")?;
        let label = after[..pos].trim();
        if label.is_empty() || label.contains('-') || label.contains('.') {
            return None;
        }
        return Some((Some(label.to_string()), 2 + pos + 3));
    }
    // 破折号家族。
    let dashes = run_len(s, b'-');
    if dashes >= 2 {
        let rest = &s[dashes..];
        if let Some(after) = rest.strip_prefix('>') {
            let (label, extra) = parse_pipe_label(after)?;
            return Some((label, dashes + 1 + extra));
        }
        if dashes >= 3 {
            // 开放边 `---`（可更长）：其后直接是目标节点。
            return Some((None, dashes));
        }
        // 恰两 dash：必为嵌标签 `-- 标签 -->`。
        let (label, consumed) = find_embedded_label(s, dashes, b'-')?;
        return Some((Some(label), consumed));
    }
    // 等号嵌标签 `== 标签 ==>`。
    let eq = run_len(s, b'=');
    if eq >= 2 {
        let (label, consumed) = find_embedded_label(s, eq, b'=')?;
        return Some((Some(label), consumed));
    }
    None
}

/// 节点引用 `id` 或 `id[标签]`（五形状）；带形状即定义/更新，裸引用首见即合成
/// （标签＝id，mermaid 同律）。未支持形状（体育场/六角/斜边）显式拒绝。
fn parse_mermaid_node(c: &mut MermaidCur<'_>, model: &mut DiagramModel) -> Option<String> {
    c.skip_ws();
    let start = c.i;
    let b = c.s.as_bytes();
    while c.i < b.len() && (b[c.i].is_ascii_alphanumeric() || b[c.i] == b'_') {
        c.i += 1;
    }
    if c.i == start {
        return None;
    }
    let id = c.s[start..c.i].to_string();
    let rest = c.rest();
    if rest.starts_with("([")
        || rest.starts_with("{{")
        || rest.starts_with("[/")
        || rest.starts_with("[\\")
    {
        return None;
    }
    let shapes: [(&str, &str, NodeKind); 5] = [
        ("[[", "]]", NodeKind::Subprocess),
        ("((", "))", NodeKind::Terminator),
        ("[", "]", NodeKind::Process),
        ("(", ")", NodeKind::Process),
        ("{", "}", NodeKind::Decision),
    ];
    for (open, close, kind) in shapes {
        if let Some(after) = rest.strip_prefix(open) {
            let rel = after.find(close)?;
            let raw = after[..rel].trim();
            let raw = raw
                .strip_prefix('"')
                .and_then(|l| l.strip_suffix('"'))
                .unwrap_or(raw);
            if raw.contains('[') || raw.contains(']') || raw.contains('{') || raw.contains('}') {
                return None;
            }
            let label = if raw.is_empty() {
                id.clone()
            } else {
                raw.to_string()
            };
            define_mermaid_node(model, &id, kind, label);
            c.i += open.len() + rel + close.len();
            return Some(id);
        }
    }
    if model.node(&id).is_none() {
        define_mermaid_node(model, &id, NodeKind::Process, id.clone());
    }
    Some(id)
}

/// 单语句（`;` 分隔后的单位）：`节点 [箭头 节点]*`。
fn parse_mermaid_stmt(stmt: &str, model: &mut DiagramModel) -> Option<()> {
    let mut c = MermaidCur { s: stmt, i: 0 };
    let mut prev = parse_mermaid_node(&mut c, model)?;
    loop {
        c.skip_ws();
        if c.i >= stmt.len() {
            break;
        }
        let (label, consumed) = parse_mermaid_arrow(c.rest())?;
        c.i += consumed;
        let to = parse_mermaid_node(&mut c, model)?;
        model.add_edge(DiagramEdge {
            from: prev.clone(),
            to: to.clone(),
            label,
        });
        prev = to;
    }
    Some(())
}

/// Mermaid 子集解析（F7 文本 tier）。支持：
/// `flowchart/graph` 头（TD/TB/BT/LR/RL）· 语句（`;` 分隔）· 五形状节点 ·
/// `-->`/`---`/`-.->`/`==>`（含 `|标签|` 与 `-- 标签 -->` 两种标签形）·
/// 链式 `A --> B --> C` · `%%` 注释。
///
/// 任一语句不属于上述形态（subgraph/click/sequenceDiagram/双向箭头等）⇒ 整体
/// `None` —— 宁回退原文，不错画拓扑。超规模（>40 节点 / >80 边）同样 `None`。
pub fn parse_mermaid(source: &str) -> Option<DiagramModel> {
    let mut model = DiagramModel::new(VisualType::classify(source));
    let mut header = false;
    for raw in source.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        if !header {
            let lower = line.to_ascii_lowercase();
            let toks: Vec<&str> = lower.split_whitespace().collect();
            let ok = matches!(toks.first().copied(), Some("flowchart") | Some("graph"))
                && toks.len() <= 2
                && (toks.len() == 1
                    || matches!(toks.get(1).copied(), Some("td" | "tb" | "bt" | "lr" | "rl")));
            if !ok {
                return None;
            }
            header = true;
            continue;
        }
        for stmt in line.split(';') {
            let stmt = stmt.trim();
            if stmt.is_empty() {
                continue;
            }
            parse_mermaid_stmt(stmt, &mut model)?;
        }
    }
    if !header || (model.nodes.is_empty() && model.edges.is_empty()) {
        return None;
    }
    if model.nodes.len() > 40 || model.edges.len() > 80 {
        return None;
    }
    Some(model)
}

/// Mermaid 子集 → ASCII 框线渲染（F7 TUI 实录入口；无标题行）。
///
/// 失败（含超规模）返回 `None` —— 调用方应回退原文展示（不谎画）。
pub fn render_mermaid_ascii(source: &str) -> Option<String> {
    let model = parse_mermaid(source)?;
    Some(render_ascii(
        &model,
        &RenderOptions {
            with_title: false,
            ..RenderOptions::default()
        },
    ))
}

// ── F8：LaTeX 子集 → Unicode 文本（fail-closed，零依赖） ─────────────────────

/// LaTeX 围栏体 → Unicode 文本（F8 TUI 实录入口）。
///
/// 接受裸显示式或整体 `$$…$$`/`\[…\]`/`$…$` 包裹；`\\` 产出换行（行首尾
/// 修剪）、`%` 起行注释。子集之外（未知命令/环境/对齐符/括号不配对/散
/// `$`）⇒ `None` —— 调用方回退原文，不谎画。超规模（>4000 字符）同样 `None`。
pub fn render_latex_ascii(source: &str) -> Option<String> {
    if source.chars().count() > 4000 {
        return None;
    }
    let body = unwrap_latex_body(source);
    let mut joined = String::new();
    for raw in body.lines() {
        let line = strip_latex_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if !joined.is_empty() {
            joined.push(' ');
        }
        joined.push_str(line);
    }
    if joined.is_empty() {
        return None;
    }
    let mut c = LatexCursor::new(&joined);
    let out = render_latex_seq(&mut c, false)?;
    if !c.done() {
        return None;
    }
    let out = out
        .split('\n')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n");
    if out.is_empty() {
        return None;
    }
    Some(out)
}

/// 行内公式（`split_inline` 的 `Math` 原始切片，含 `$…$`/`$$…$$` 定界符）
/// → Unicode 文本。非整体包裹或转换含换行 ⇒ `None`（调用方回退原始切片）。
pub fn render_latex_inline(raw: &str) -> Option<String> {
    let t = raw.trim();
    let inner = if let Some(x) = t.strip_prefix("$$").and_then(|r| r.strip_suffix("$$")) {
        x
    } else if let Some(x) = t.strip_prefix('$').and_then(|r| r.strip_suffix('$')) {
        x
    } else {
        return None;
    };
    let out = render_latex_ascii(inner)?;
    if out.contains('\n') {
        return None;
    }
    Some(out)
}

/// 剥整体包裹（`$$…$$` / `\[…\]` / `$…$`）→ 内层；未整体包裹 ⇒ 原样
/// （裸显示式）。残留散定界符由扫描器判失败。
fn unwrap_latex_body(src: &str) -> &str {
    let t = src.trim();
    if let Some(x) = t.strip_prefix("$$").and_then(|r| r.strip_suffix("$$")) {
        return x;
    }
    if let Some(x) = t.strip_prefix("\\[").and_then(|r| r.strip_suffix("\\]")) {
        return x;
    }
    if let Some(x) = t.strip_prefix('$').and_then(|r| r.strip_suffix('$')) {
        return x;
    }
    t
}

/// 去 LaTeX 行注释：首个未被 `\` 转义的 `%` 起截断（`\%` 是字面 %）。
fn strip_latex_comment(line: &str) -> &str {
    let b = line.as_bytes();
    let mut k = 0;
    while k < b.len() {
        if b[k] == b'%' && (k == 0 || b[k - 1] != b'\\') {
            return &line[..k];
        }
        k += 1;
    }
    line
}

/// 扫描游标（字符级；围栏体规模有限，`Vec<char>` 直存）。
struct LatexCursor {
    chars: Vec<char>,
    i: usize,
}

impl LatexCursor {
    fn new(s: &str) -> Self {
        Self {
            chars: s.chars().collect(),
            i: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.i).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek();
        if ch.is_some() {
            self.i += 1;
        }
        ch
    }

    fn done(&self) -> bool {
        self.i >= self.chars.len()
    }
}

/// 顺序扫描（`stop`＝停在 `}` 收束组内层；顶层须到达串尾）。
fn render_latex_seq(c: &mut LatexCursor, stop: bool) -> Option<String> {
    let mut out = String::new();
    loop {
        let ch = match c.peek() {
            Some(ch) => ch,
            None => return if stop { None } else { Some(out) },
        };
        match ch {
            '}' => {
                if stop {
                    c.bump();
                    return Some(out);
                }
                return None; // 游离右括号
            }
            '{' => {
                c.bump();
                out.push_str(&render_latex_seq(c, true)?);
            }
            '\\' => {
                c.bump();
                out.push_str(&render_latex_command(c)?);
            }
            '^' | '_' => {
                c.bump();
                out.push_str(&render_latex_script(c, ch)?);
            }
            '$' | '%' | '&' | '#' => return None, // 散定界/对齐/宏参：fail-closed
            '~' => {
                c.bump();
                out.push(' ');
            }
            _ => {
                c.bump();
                out.push(ch);
            }
        }
    }
}

/// `\` 之后：命令名（字母串）或单字符转义 → Unicode/文本；未知 ⇒ `None`。
/// 带参命令（frac/sqrt/text 族）在此就地取 `{…}` 参数。
fn render_latex_command(c: &mut LatexCursor) -> Option<String> {
    let first = c.bump()?;
    if !first.is_ascii_alphabetic() {
        return match first {
            '\\' => Some("\n".to_string()), // `\\` 换行
            '{' => Some("{".to_string()),
            '}' => Some("}".to_string()),
            '%' => Some("%".to_string()),
            '&' => Some("&".to_string()),
            '#' => Some("#".to_string()),
            '$' => Some("$".to_string()),
            '_' => Some("_".to_string()),
            '|' => Some("‖".to_string()),
            ' ' => Some(" ".to_string()),
            ',' | ';' | ':' => Some(" ".to_string()),
            '!' => Some(String::new()),
            _ => None,
        };
    }
    let mut name = String::from(first);
    while let Some(ch) = c.peek() {
        if ch.is_ascii_alphabetic() {
            name.push(ch);
            c.bump();
        } else {
            break;
        }
    }
    match name.as_str() {
        "frac" => {
            let a = render_latex_group(c)?;
            let b = render_latex_group(c)?;
            Some(format!("({a})/({b})"))
        }
        "sqrt" => {
            // 可选 `[3]` 指数 → ∛；其余指数 ⇒ None（子集外）。
            let is_cube = if c.peek() == Some('[') {
                c.bump();
                let mut v = String::new();
                loop {
                    match c.bump() {
                        Some(']') => break,
                        Some(ch) => v.push(ch),
                        None => return None,
                    }
                }
                if v.trim() != "3" {
                    return None;
                }
                true
            } else {
                false
            };
            let inner = render_latex_group(c)?;
            Some(if is_cube {
                format!("∛({inner})")
            } else {
                format!("√({inner})")
            })
        }
        "text" | "mathrm" | "mathbf" | "mathcal" | "operatorname" => render_latex_group(c),
        "mathbb" => {
            let inner = render_latex_group(c)?;
            Some(match inner.as_str() {
                "R" => "ℝ".to_string(),
                "C" => "ℂ".to_string(),
                "N" => "ℕ".to_string(),
                "Q" => "ℚ".to_string(),
                "Z" => "ℤ".to_string(),
                "H" => "ℍ".to_string(),
                _ => inner,
            })
        }
        _ => latex_glyph(&name).map(str::to_string),
    }
}

/// 取一个 `{…}` 参数组 → 渲染内层（`\frac 12` 省略花括号式不在子集内）。
fn render_latex_group(c: &mut LatexCursor) -> Option<String> {
    if c.peek() != Some('{') {
        return None;
    }
    c.bump();
    render_latex_seq(c, true)
}

/// 上/下标参数：`{…}` 组、单命令（如 `^\alpha`）或单字符；逐字符映射
/// Unicode；有一个映射不上 ⇒ `^(…)`/`_(…)` 形状回退（仍是真文本）。
fn render_latex_script(c: &mut LatexCursor, marker: char) -> Option<String> {
    let inner = match c.peek() {
        Some('{') => {
            c.bump();
            render_latex_seq(c, true)?
        }
        Some('\\') => {
            c.bump();
            render_latex_command(c)?
        }
        Some(ch) => {
            c.bump();
            ch.to_string()
        }
        None => return None, // `x^` 后无参
    };
    if inner.is_empty() {
        return Some(String::new());
    }
    if marker == '^' && inner == "∘" {
        return Some("°".to_string()); // `^\circ`＝度数（45^\circ → 45°）
    }
    let mapped: Option<String> = inner
        .chars()
        .map(|ch| if marker == '^' { superscript(ch) } else { subscript(ch) })
        .collect();
    Some(mapped.unwrap_or_else(|| format!("{marker}({inner})")))
}

/// 上标映射（子集；不可映射由调用方回退 `^(…)`）。
fn superscript(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'n' => 'ⁿ',
        'i' => 'ⁱ',
        'x' => 'ˣ',
        't' => 'ᵗ',
        _ => return None,
    })
}

/// 下标映射（子集；不可映射由调用方回退 `_(…)`）。
fn subscript(ch: char) -> Option<char> {
    Some(match ch {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '-' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        'a' => 'ₐ',
        'e' => 'ₑ',
        'h' => 'ₕ',
        'i' => 'ᵢ',
        'j' => 'ⱼ',
        'k' => 'ₖ',
        'l' => 'ₗ',
        'm' => 'ₘ',
        'n' => 'ₙ',
        'o' => 'ₒ',
        'p' => 'ₚ',
        'r' => 'ᵣ',
        's' => 'ₛ',
        't' => 'ₜ',
        'u' => 'ᵤ',
        'v' => 'ᵥ',
        'x' => 'ₓ',
        _ => return None,
    })
}

/// 命令名 → Unicode/文本字形表（子集外 ⇒ `None`）。带参命令不在此表；
/// `left`/`right` 无字形（其后定界符为普通字符，原样流过）。
fn latex_glyph(name: &str) -> Option<&'static str> {
    Some(match name {
        // 希腊字母（小写）
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" => "ε",
        "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "vartheta" => "ϑ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "omicron" => "ο",
        "pi" => "π",
        "varpi" => "ϖ",
        "rho" => "ρ",
        "sigma" => "σ",
        "varsigma" => "ς",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" => "φ",
        "varphi" => "ϕ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        // 希腊字母（大写）
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        // 运算/关系/集合/箭头/点/括号
        "int" => "∫",
        "oint" => "∮",
        "sum" => "∑",
        "prod" => "∏",
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "pm" => "±",
        "mp" => "∓",
        "times" => "×",
        "cdot" => "·",
        "div" => "÷",
        "leq" => "≤",
        "le" => "≤",
        "geq" => "≥",
        "ge" => "≥",
        "neq" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "simeq" => "≃",
        "propto" => "∝",
        "ll" => "≪",
        "gg" => "≫",
        "to" => "→",
        "rightarrow" => "→",
        "leftarrow" => "←",
        "leftrightarrow" => "↔",
        "Rightarrow" => "⇒",
        "Leftarrow" => "⇐",
        "Leftrightarrow" => "⇔",
        "mapsto" => "↦",
        "uparrow" => "↑",
        "downarrow" => "↓",
        "in" => "∈",
        "notin" => "∉",
        "ni" => "∋",
        "subset" => "⊂",
        "supset" => "⊃",
        "subseteq" => "⊆",
        "supseteq" => "⊇",
        "cup" => "∪",
        "cap" => "∩",
        "setminus" => "∖",
        "emptyset" => "∅",
        "varnothing" => "∅",
        "forall" => "∀",
        "exists" => "∃",
        "neg" => "¬",
        "lnot" => "¬",
        "wedge" => "∧",
        "land" => "∧",
        "vee" => "∨",
        "lor" => "∨",
        "angle" => "∠",
        "perp" => "⊥",
        "circ" => "∘",
        "langle" => "⟨",
        "rangle" => "⟩",
        "ldots" => "…",
        "dots" => "…",
        "cdots" => "⋯",
        "vdots" => "⋮",
        "ddots" => "⋱",
        // 文本式算子（原样词）
        "sin" => "sin",
        "cos" => "cos",
        "tan" => "tan",
        "log" => "log",
        "ln" => "ln",
        "exp" => "exp",
        "lim" => "lim",
        "max" => "max",
        "min" => "min",
        "det" => "det",
        // 排版控制（无字形；`\quad` 系给空格）
        "left" => "",
        "right" => "",
        "quad" => "  ",
        "qquad" => "    ",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── G17 Diagram rendering ───────────────────────────────────────────

    #[test]
    fn visual_type_classify_flowchart_and_sequence() {
        assert_eq!(VisualType::classify("flowchart TD\nA -> B"), VisualType::Flowchart);
        assert_eq!(VisualType::classify("sequenceDiagram\nA->>B: hi"), VisualType::Sequence);
    }

    #[test]
    fn visual_type_classify_chart_family() {
        assert_eq!(VisualType::classify("gantt\n title"), VisualType::Gantt);
        assert_eq!(VisualType::classify("pie chart 标题"), VisualType::Pie);
        assert_eq!(VisualType::classify("radar chart"), VisualType::Radar);
        assert_eq!(VisualType::classify("network topology"), VisualType::Network);
        assert_eq!(VisualType::classify("something unknown here"), VisualType::Other);
    }

    #[test]
    fn all_types_have_unique_names() {
        let mut names = std::collections::HashSet::new();
        for t in VisualType::ALL {
            assert!(names.insert(t.name()), "duplicate name for {t:?}");
        }
        assert_eq!(names.len(), 27);
    }

    #[test]
    fn parse_diagram_nodes_edges_title() {
        let src = "title: 支付流程\n\
                   A: 下单\n\
                   B: 支付\n\
                   C:decision: 校验通过?\n\
                   A -> B: 去支付\n\
                   B -> C\n";
        let m = parse_diagram(src);
        assert_eq!(m.title.as_deref(), Some("支付流程"));
        assert_eq!(m.nodes.len(), 3);
        assert_eq!(m.edges.len(), 2);
        assert_eq!(m.node("C").unwrap().kind, NodeKind::Decision);
        assert_eq!(m.edges[0].label.as_deref(), Some("去支付"));
    }

    #[test]
    fn render_diagram_produces_box_drawing() {
        let src = "title: demo\nA: 起点\nB: 终点\nA -> B\n";
        let out = render_diagram(src).expect("renders");
        assert!(out.contains("┌"));
        assert!(out.contains("┐"));
        assert!(out.contains("└"));
        assert!(out.contains("▶"));
        assert!(out.contains("# demo [flowchart]"));
    }

    #[test]
    fn render_diagram_empty_returns_none() {
        assert!(render_diagram("").is_none());
        assert!(render_diagram("# just a comment").is_none());
    }

    #[test]
    fn render_mermaid_roundtrip() {
        let src = "title: flow\nA: 开始\nB: 处理\nA -> B: 数据\n";
        let mermaid = render_mermaid(src).expect("mermaid");
        assert!(mermaid.starts_with("flowchart TD"));
        assert!(mermaid.contains("A --|数据|--> B"));
        assert!(mermaid.contains("B [处理]"));
    }

    #[test]
    fn node_kind_shapes_distinct() {
        assert_ne!(NodeKind::Process.shape(), NodeKind::Decision.shape());
        assert_ne!(NodeKind::Data.shape(), NodeKind::Terminator.shape());
    }

    // ── F7：Mermaid 子集解析（fail-closed） ─────────────────────────────

    #[test]
    fn parse_mermaid_flow_nodes_edges_labels() {
        let src = "flowchart TD\nA[开始] --> B{判断}\nB -->|是| C(结束)\nB -- 否 --> D[[子过程]]";
        let m = parse_mermaid(src).expect("parses");
        assert_eq!(m.nodes.len(), 4);
        assert_eq!(m.edges.len(), 3);
        assert_eq!(m.node("A").unwrap().kind, NodeKind::Process);
        assert_eq!(m.node("B").unwrap().kind, NodeKind::Decision);
        assert_eq!(m.node("D").unwrap().kind, NodeKind::Subprocess);
        assert_eq!(m.edges[1].label.as_deref(), Some("是"));
        assert_eq!(m.edges[2].label.as_deref(), Some("否"));
    }

    #[test]
    fn parse_mermaid_chain_semicolon_dotted_comments() {
        let src = "graph LR\n%% 注释\nA --> B --> C; D -.-> E";
        let m = parse_mermaid(src).expect("parses");
        assert_eq!(m.edges.len(), 3);
        assert_eq!(m.edges[0].from, "A");
        assert_eq!(m.edges[0].to, "B");
        // 链式：第二边必须从上一目标续（删 `prev = to;` 即红）。
        assert_eq!(m.edges[1].from, "B");
        assert_eq!(m.edges[1].to, "C");
        assert_eq!(m.edges[2].from, "D");
        assert_eq!(m.edges[2].to, "E");
    }

    #[test]
    fn parse_mermaid_open_edge_and_synthesized_refs() {
        let m = parse_mermaid("flowchart TD\nA --- B\nB --> C").expect("parses");
        assert_eq!(m.nodes.len(), 3);
        assert_eq!(m.node("B").unwrap().label, "B");
        assert_eq!(m.edges.len(), 2);
    }

    #[test]
    fn parse_mermaid_fail_closed_matrix() {
        for bad in [
            "",
            "A --> B",
            "sequenceDiagram\nA->>B: hi",
            "flowchart TD\nsubgraph S\nA-->B\nend",
            "flowchart TD\nA<-->B",
            "flowchart TD\nA -->|未闭合 B",
            "flowchart TD\nclick A call f()",
            "flowchart TD\nA[未闭合",
            "flowchart XX\nA-->B",
            "flowchart TD\nA([体育场])",
        ] {
            assert!(parse_mermaid(bad).is_none(), "must be None: {bad:?}");
        }
    }

    #[test]
    fn render_mermaid_ascii_boxes_and_edges() {
        let out = render_mermaid_ascii("flowchart TD\nA[开始] --> B{判断}").expect("renders");
        assert!(out.contains('┌'));
        assert!(out.contains("开始"));
        assert!(out.contains("判断"));
        assert!(out.contains('▶'));
        assert!(!out.contains("flowchart"), "源语法不上屏");
    }

    // ── F8：LaTeX 子集 ──────────────────────────────────────────────────

    #[test]
    fn render_latex_symbols_and_scripts() {
        assert_eq!(
            render_latex_ascii("\\alpha^2 + \\beta_i = \\gamma").expect("renders"),
            "α² + βᵢ = γ"
        );
        assert_eq!(
            render_latex_ascii("\\int_0^1 x\\,dx").expect("renders"),
            "∫₀¹ x dx"
        );
        assert_eq!(
            render_latex_ascii("\\sum_{i=1}^{n} i").expect("renders"),
            "∑ᵢ₌₁ⁿ i"
        );
        assert_eq!(
            render_latex_ascii("x^{ab}").expect("renders"),
            "x^(ab)" // 上标集外 ⇒ 形状回退（仍为真文本）
        );
        assert_eq!(
            render_latex_ascii("90^\\circ").expect("renders"),
            "90°" // `^\circ`＝度数
        );
    }

    #[test]
    fn render_latex_frac_sqrt_text_mathbb() {
        assert_eq!(render_latex_ascii("\\frac{1}{2}").expect("renders"), "(1)/(2)");
        assert_eq!(render_latex_ascii("\\sqrt{x+1}").expect("renders"), "√(x+1)");
        assert_eq!(render_latex_ascii("\\sqrt[3]{y}").expect("renders"), "∛(y)");
        assert_eq!(render_latex_ascii("\\text{单位}").expect("renders"), "单位");
        assert_eq!(render_latex_ascii("\\mathbb{R}").expect("renders"), "ℝ");
    }

    #[test]
    fn render_latex_wrap_breaks_and_comments() {
        assert_eq!(
            render_latex_ascii("$$x = 1 \\\\ y = 2$$").expect("renders"),
            "x = 1\ny = 2"
        );
        assert_eq!(render_latex_ascii("\\[a+b\\]").expect("renders"), "a+b");
        assert_eq!(render_latex_ascii("a % b\nc").expect("renders"), "a c");
    }

    #[test]
    fn render_latex_fail_closed_matrix() {
        for bad in [
            "",
            "\\unknowncmd",
            "x^{a",
            "\\frac{1}",
            "\\begin{align}x\\end{align}",
            "a & b",
            "a # b",
            "x $ y",
            "\\sqrt[2]{x}",
            "% 只有注释",
        ] {
            assert!(render_latex_ascii(bad).is_none(), "must be None: {bad:?}");
        }
    }

    #[test]
    fn render_latex_inline_strip_and_newline_guard() {
        assert_eq!(render_latex_inline("$x^2$").expect("renders"), "x²");
        assert_eq!(render_latex_inline("$$E=mc^2$$").expect("renders"), "E=mc²");
        assert!(render_latex_inline("x^2").is_none(), "非整体包裹");
        assert!(render_latex_inline("$a \\\\ b$").is_none(), "换行 ⇒ 行内拒绝");
    }
}
