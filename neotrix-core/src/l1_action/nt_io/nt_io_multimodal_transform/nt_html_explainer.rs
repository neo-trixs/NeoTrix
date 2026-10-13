//! NT-IO multimodal_transform — Markdown 草稿→单文件离线 HTML 解释器 (`nt_html_explainer`).
//!
//! 吸收源: QingYunA/answer-me-with-html (MIT) —— 化为已有: 仅吸收其机制
//! (模型写 Markdown 草稿 → CLI 算布局出单离线 HTML、按形状选组件、STE 句长
//! 检查默认 warn、错返行号+示例、每页内嵌源 Markdown), 实现为本仓自研 pure
//! 无 I/O Rust (只用 std、无新增依赖、不复用对方代码)。
//! 路线图 (本版不实现): er/timeline/video 组件、STE strict 拒稿、always-on 常驻。
#![forbid(unsafe_code)]

// ─── 草稿模型 (命名风格复用 DiagramNode/TransformConfig: 纯数据 + Default) ───

/// HTML 解释页草稿: 标题 + 面板序列。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NtHtmlDraft {
    pub title: String,
    pub panels: Vec<NtHtmlPanel>,
}

/// 单面板: 标题 + 组件种类 + Markdown 体 + 跨列宽 (`span` 仅定排序, 不定像素)。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NtHtmlPanel {
    pub heading: String,
    pub kind: NtPanelKind,
    pub body_markdown: String,
    pub span: u8,
}

/// 首批 5 种面板组件 (er/timeline/video 记路线图, 不实现)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NtPanelKind {
    #[default]
    Flow,
    Sequence,
    Table,
    Code,
    Callout,
}

// ─── 基础转义 (pure) ───

/// 转义 `&<>"'` (pure, 无 I/O)。
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

// ─── Flow / Sequence (按形状选组件: `A -> B : label` 行) ───

/// 解析单行 `A -> B : label`; 无 `->` 则整行作单节点 (永不失败, 无 Result)。
fn parse_flow_edge(line: &str) -> (String, String, String) {
    let t = line.trim();
    let mut sides = t.splitn(2, "->");
    let from = match sides.next() {
        Some(s) => s.trim().to_string(),
        None => String::new(),
    };
    let after = match sides.next() {
        Some(s) => s,
        None => "",
    };
    let mut tail = after.splitn(2, ':');
    let to = match tail.next() {
        Some(s) => s.trim().to_string(),
        None => String::new(),
    };
    let label = match tail.next() {
        Some(s) => s.trim().to_string(),
        None => String::new(),
    };
    (from, to, label)
}

fn flow_items(body: &str, list_tag: &str, list_class: &str) -> String {
    let mut out = String::from("<");
    out.push_str(list_tag);
    out.push_str(" class=\"");
    out.push_str(list_class);
    out.push_str("\">");
    for raw in body.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let (from, to, label) = parse_flow_edge(line);
        out.push_str("<li>");
        out.push_str(&escape_html(&from));
        if !to.is_empty() {
            out.push_str(" → ");
            out.push_str(&escape_html(&to));
        }
        if !label.is_empty() {
            out.push_str(": ");
            out.push_str(&escape_html(&label));
        }
        out.push_str("</li>");
    }
    out.push_str("</");
    out.push_str(list_tag);
    out.push_str(">");
    out
}

/// Flow 面板渲染: 空输入返回空 `<ul>` (不 panic)。
pub fn render_flow(body: &str) -> String {
    flow_items(body, "ul", "nt-flow")
}

/// Sequence 面板渲染: 同 Flow 语法, 有序列表。
pub fn render_sequence(body: &str) -> String {
    flow_items(body, "ol", "nt-seq")
}

// ─── Table (管道表 → <table>) ───

/// `ok`/`no`/`warn` 整格映射 (大小写不敏感, 去首尾空白后精确匹配)。
fn map_status_cell(cell: &str) -> String {
    let lower = cell.to_lowercase();
    match lower.as_str() {
        "ok" => "✓".to_string(),
        "no" => "✗".to_string(),
        "warn" => "!".to_string(),
        _ => cell.to_string(),
    }
}

/// 对齐行判定: 非空且全由 `-`/`:` 组成 (`|:---|:---:|` 类)。
fn is_align_cell(cell: &str) -> bool {
    let t = cell.trim();
    if t.is_empty() {
        return false;
    }
    t.chars().all(|c| c == '-' || c == ':')
}

/// 管道表 → `<table>`; 对齐行识别后跳过; 首个非对齐行作表头。
pub fn render_table(body: &str) -> String {
    let mut out = String::from("<table class=\"nt-table\">");
    let mut header_done = false;
    for raw in body.lines() {
        let line = raw.trim();
        if !line.starts_with('|') {
            continue;
        }
        let cells: Vec<String> = line
            .trim_matches('|')
            .split('|')
            .map(|c| map_status_cell(c.trim()))
            .collect();
        if !cells.is_empty() && cells.iter().all(|c| is_align_cell(c)) {
            continue;
        }
        out.push_str("<tr>");
        for c in &cells {
            if header_done {
                out.push_str("<td>");
                out.push_str(&escape_html(c));
                out.push_str("</td>");
            } else {
                out.push_str("<th>");
                out.push_str(&escape_html(c));
                out.push_str("</th>");
            }
        }
        out.push_str("</tr>");
        header_done = true;
    }
    out.push_str("</table>");
    out
}

// ─── STE 句长检查 (默认 warn 不拒稿; strict 记路线图) ───

/// STE 句长上限 (词, 按空白切分)。
pub const STE_MAX_WORDS: usize = 25;

/// 含 CJK/全角标点即判中文行 (跳过, 不计数)。
fn has_cjk(line: &str) -> bool {
    line.chars().any(|c| matches!(c,
        '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}'
        | '\u{F900}'..='\u{FAFF}' | '\u{3000}'..='\u{303F}'
        | '\u{FF00}'..='\u{FFEF}'))
}

/// 英文行超 25 词逐条 warn `STE-LEN line N: X words`; 中文/空行跳过。
pub fn ste_warn_sentence_len(body: &str) -> Vec<String> {
    let mut warns = Vec::new();
    for (idx, raw) in body.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || has_cjk(line) {
            continue;
        }
        let n = line.split_whitespace().count();
        if n > STE_MAX_WORDS {
            warns.push(format!("STE-LEN line {}: {} words", idx + 1, n));
        }
    }
    warns
}

// ─── 单文件 HTML 组装 ───

/// 内联样式三类 (`.nt-flow`/`.nt-table`/`.nt-callout`): 无 CDN、无 webfont、无外链。
const NT_STYLE: &str = ".nt-flow{list-style:square;margin:0 0 1em 1.2em}.nt-seq{margin:0 0 1em 1.2em}.nt-table{border-collapse:collapse;margin:0 0 1em 0}.nt-table th,.nt-table td{border:1px solid #999;padding:4px 8px}.nt-callout{border-left:4px solid #c90;padding:8px 12px;margin:0 0 1em 0}";

fn render_panel(p: &NtHtmlPanel) -> String {
    let mut out = String::from("<section data-span=\"");
    out.push_str(&p.span.to_string());
    out.push_str("\">\n<h2>");
    out.push_str(&escape_html(&p.heading));
    out.push_str("</h2>\n");
    let inner = match p.kind {
        NtPanelKind::Flow => render_flow(&p.body_markdown),
        NtPanelKind::Sequence => render_sequence(&p.body_markdown),
        NtPanelKind::Table => render_table(&p.body_markdown),
        NtPanelKind::Code => format!("<pre><code>{}</code></pre>", escape_html(&p.body_markdown)),
        NtPanelKind::Callout => format!("<div class=\"nt-callout\">{}</div>", escape_html(&p.body_markdown)),
    };
    out.push_str(&inner);
    out.push_str("\n</section>\n");
    out
}

/// 草稿源 Markdown 重组 (对方 Copy source 思想); `--` 转写防注释提前闭合。
fn draft_source(draft: &NtHtmlDraft) -> String {
    let mut src = String::from("# ");
    src.push_str(&draft.title);
    src.push('\n');
    for p in &draft.panels {
        src.push_str("\n## ");
        src.push_str(&p.heading);
        src.push('\n');
        src.push_str(&p.body_markdown);
        src.push('\n');
    }
    src.replace("--", "- -")
}

/// 单 HTML 骨架: `<title>` 转义、面板按 `span` 升序、页尾 `<!--source-->` 内嵌源。
pub fn render_page(draft: &NtHtmlDraft) -> String {
    let mut panels: Vec<&NtHtmlPanel> = draft.panels.iter().collect();
    panels.sort_by_key(|p| p.span);
    let mut out = String::from(
        "<!DOCTYPE html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"utf-8\">\n<title>",
    );
    out.push_str(&escape_html(&draft.title));
    out.push_str("</title>\n<style>");
    out.push_str(NT_STYLE);
    out.push_str("</style>\n</head>\n<body>\n<h1>");
    out.push_str(&escape_html(&draft.title));
    out.push_str("</h1>\n");
    for p in panels {
        out.push_str(&render_panel(p));
    }
    out.push_str("<!--source\n");
    out.push_str(&draft_source(draft));
    out.push_str("\n-->\n</body>\n</html>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_covers_five_entities_exact() {
        assert_eq!(escape_html("a&b<c>d\"e'f"), "a&amp;b&lt;c&gt;d&quot;e&#39;f");
        assert_eq!(escape_html("plain 123"), "plain 123");
    }

    #[test]
    fn flow_empty_input_yields_empty_ul() {
        assert_eq!(render_flow(""), "<ul class=\"nt-flow\"></ul>");
        assert_eq!(render_flow("   \n\t\n  "), "<ul class=\"nt-flow\"></ul>");
    }

    #[test]
    fn flow_edge_parses_nodes_and_label() {
        let html = render_flow(" A -> B : label\nSolo");
        assert!(html.contains("<li>A → B: label</li>"), "got: {html}");
        assert!(html.contains("<li>Solo</li>"), "got: {html}");
    }

    #[test]
    fn table_maps_status_and_skips_align_row() {
        let body = "| s | r |\n|---|---|\n| ok | no |\n| warn | fine |";
        let html = render_table(body);
        assert!(html.contains("<th>"), "header must use th, got: {html}");
        assert!(html.contains("✓") && html.contains("✗") && html.contains("!"), "got: {html}");
        assert!(html.contains("<td>fine</td>"), "got: {html}");
        assert!(!html.contains("---"), "align row must be skipped, got: {html}");
    }

    #[test]
    fn ste_long_warns_short_silent_chinese_skipped() {
        let long_en = (0..26).map(|_| "word").collect::<Vec<_>>().join(" ");
        let body = format!("short line ok\n{long_en}\n这是一个很长很长很长很长很长很长很长很长很长很长的中文句子应该被跳过不计词数");
        let warns = ste_warn_sentence_len(&body);
        assert_eq!(warns.len(), 1, "got: {warns:?}");
        assert_eq!(warns[0], "STE-LEN line 2: 26 words");
    }

    #[test]
    fn page_skeleton_inline_sorted_sourced() {
        let draft = NtHtmlDraft {
            title: "T&A <demo>".to_string(),
            panels: vec![
                NtHtmlPanel {
                    heading: "First".to_string(),
                    kind: NtPanelKind::Flow,
                    body_markdown: "A -> B".to_string(),
                    span: 2,
                },
                NtHtmlPanel {
                    heading: "Second".to_string(),
                    kind: NtPanelKind::Callout,
                    body_markdown: "hi".to_string(),
                    span: 1,
                },
            ],
        };
        let html = render_page(&draft);
        assert!(html.contains("<title>T&amp;A &lt;demo&gt;</title>"), "got title?");
        assert!(html.contains("<style>") && html.contains(".nt-callout"), "inline style?");
        assert!(!html.contains("http"), "must stay offline, got http?");
        assert!(html.contains("<!--source"), "missing source comment");
        assert!(html.contains("## Second"), "source must embed markdown");
        let p1 = match html.find(">Second<") {
            Some(v) => v,
            None => usize::MAX,
        };
        let p2 = match html.find(">First<") {
            Some(v) => v,
            None => usize::MAX,
        };
        assert!(p1 < p2, "span=1 must precede span=2");
    }
}
