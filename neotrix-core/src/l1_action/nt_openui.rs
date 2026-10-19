//! OpenUI Rendering — 生成式 UI 组件渲染（open-intelligent-ui 熔炼）。
//!
//! 模型流式输出 OpenUI Lang → NeoTrix 渲染为交互式组件。
//! 组件作为原语，模型自行排列布局。
//!
//! # 2026-10-19 迭代：Generative UI 闭环（nsh / nanoui 熔炼）
//!
//! | 外部机制（来源） | 本模块落点 | 判定 |
//! |---|---|---|
//! | 模型可读组件文档：模型按约定格式产出屏幕（nsh「model-readable documentation」/ llms.txt） | 线上格式 = **tagged JSON**（`{"type":"card",…}`，serde 即规范真源，见下§） | 接线（TUI F9 围栏消费） |
//! | 布局从父容器取宽，`1fr` 式分配（nsh taffy flex；nanoui「widgets answer from the previous frame's layout」） | [`TerminalUiRenderer::render_at_width`]：Row = 等宽多行并排列、Text = 按宽折行、Chart = 条长随宽缩放、Card = 边框随宽 | 接线（同上） |
//! | 热更新保留状态（nsh「hot updates that preserve state」） | 📋 路线图：`apply_patch`（状态保留增量更新） | 未接线 |
//!
//! ## 线上格式（v1 = JSON，`OpenUiComponent` 的 serde 真源）
//!
//! 模型在 ```` ```openui ```` 围栏内输出**单棵 tagged JSON 组件树**：
//!
//! ```json
//! {"type":"card","title":"Deals","children":[
//!   {"type":"row","children":[
//!     {"type":"text","content":"hello"},
//!     {"type":"chart","chart_type":"bar","data":[{"label":"A","value":10}]}]}]}
//! ```
//!
//! ⛔ 解析失败 = **原文回退**（与 mermaid/latex 围栏同律，不谎画 —— 见
//! `nt_tui_app::fenced_block_lines`）。紧凑 DSL 是后续迭代，重评条件：
//! 模型直写 JSON 的错误率数据到手。
//!
//! ## 路线图（未接线，勿当已建成）
//!
//! - `apply_patch`（nsh 热更新同律）：重评条件 = 出现**非追加式** UI 更新
//!   消费者。当前唯一消费者（TUI 转录）是追加式的，整块重渲染即正确
//!   行为，patch 会制造新的零读点。
//!
//! # Safety
//! - 纯数据 + 纯函数：无 unsafe（R-P1）、无 I/O、无 `unwrap/expect/panic`。

use serde::{Deserialize, Serialize};

/// OpenUI 组件类型（serde tagged：`{"type":"<variant_snake>", …}`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OpenUiComponent {
    Map { lat: f64, lng: f64, markers: Vec<Marker> },
    Chart { chart_type: ChartType, data: Vec<DataPoint> },
    Form { fields: Vec<FormField> },
    Tool { name: String, params: std::collections::HashMap<String, String> },
    Text { content: String },
    Card { title: String, children: Vec<OpenUiComponent> },
    Row { children: Vec<OpenUiComponent> },
    Col { children: Vec<OpenUiComponent> },
}

/// 模型面（```` ```openui ```` 教学文本）可引用的节点 type 清单 —— **serde 线上名**。
///
/// ## 为什么需要它（而不是让教学文本自己抄一份）
///
/// serde 真源在本模块，但模型面提示词住在 `neotrix-neobot`（依赖方向固定：
/// core → neobot，反向是循环依赖，Cargo 直接拒绝）。⇒ 提示词侧无法 import
/// 本枚举。这里暴露**只读清单**作为唯一桥，锁定测试放在 core 侧（能同时读到
/// 两边）：`openui_prompt_types_match_enum` 用本清单 ↔ neobot 的
/// `OPENUI_PROMPT` 双向对账，改任一侧都会红。
///
/// ## 与 enum 的同源判据
///
/// `openui_node_types_match_serde_wire_names` 对每个变体做**穷举 match**
/// （新增/改名变体不更新 = 非穷尽 match 编译错），再逐项序列化取 `type`
/// 字段与本清单比对；`parse` 反向接受同一批线上名。
pub fn openui_node_types() -> &'static [&'static str] {
    // 顺序 = `OpenUiComponent` 变体声明顺序（便于人工对账；语义上是集合）。
    &["map", "chart", "form", "tool", "text", "card", "row", "col"]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Marker { pub lat: f64, pub lng: f64, pub label: String }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartType { Bar, Line, Area, Pie, Donut, Scatter }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataPoint { pub label: String, pub value: f64 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormField {
    pub name: String,
    pub field_type: FormFieldType,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormFieldType {
    Text,
    Number,
    Select { options: Vec<String> },
    Date,
}

/// 解析错误（闭合枚举：调用方按种类分流，不给自由字符串第二出口）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenUiError {
    /// 空输入（含纯空白）。
    Empty,
    /// 非合法 tagged JSON（serde 报错原文，含行列位置）。
    Json(String),
}

/// 模型输出（```` ```openui ```` 围栏体）→ 组件树。
///
/// 确定性纯函数：同一输入永远同一结果。格式见模块文档 §线上格式。
pub fn parse(text: &str) -> Result<OpenUiComponent, OpenUiError> {
    if text.trim().is_empty() {
        return Err(OpenUiError::Empty);
    }
    serde_json::from_str(text).map_err(|e| OpenUiError::Json(e.to_string()))
}

/// 渲染的最小可用宽度（低于此按此裁 —— 防除零、防负宽）。
pub const MIN_RENDER_WIDTH: usize = 8;

/// 渲染 trait（生产接前端框架）
pub trait OpenUiRenderer {
    fn render(&self, component: &OpenUiComponent) -> String;
}

/// 终端渲染器（TUI 对位）。
///
/// - [`TerminalUiRenderer::render`]：无宽上下文（兼容面，行为被既有测试钉住）。
/// - [`TerminalUiRenderer::render_at_width`]：宽度感知布局（F9 生产路径）。
pub struct TerminalUiRenderer;

impl TerminalUiRenderer {
    /// 定宽布局渲染（纯函数；宽度收窄永不出宽 —— 折行/裁剪/缩放）。
    pub fn render_at_width(&self, component: &OpenUiComponent, width: usize) -> String {
        self.render_w(component, width.max(MIN_RENDER_WIDTH))
    }

    /// 宽度感知递归渲染（`width` 已保证 ≥ [`MIN_RENDER_WIDTH`]）。
    fn render_w(&self, component: &OpenUiComponent, width: usize) -> String {
        let w = width.max(MIN_RENDER_WIDTH);
        match component {
            OpenUiComponent::Text { content } => wrap_text(content, w),
            OpenUiComponent::Card { title, children } => {
                let inner_w = w.saturating_sub(2).max(1);
                let mut out = String::new();
                // 顶框：┌─ TITLE ─…┐（恰为 w 列；title 超宽按字符裁）。
                let title_budget = w.saturating_sub(5);
                let t: String = title.chars().take(title_budget).collect();
                let head = format!("┌─ {t} ");
                let dashes = w.saturating_sub(head.chars().count() + 1);
                out.push_str(&head);
                out.push_str(&"─".repeat(dashes));
                out.push_str("┐\n");
                for c in children {
                    for line in self.render_w(c, inner_w).lines() {
                        out.push('│');
                        out.push_str(&pad_to(line, inner_w));
                        out.push_str("│\n");
                    }
                }
                out.push('└');
                out.push_str(&"─".repeat(inner_w));
                out.push('┘');
                out
            }
            OpenUiComponent::Row { children } => {
                // flex 行（列分配）：可用宽扣分隔符后等分；逐列独立折行，
                // 行数不等时以空行补齐（多行并排对齐）。
                let sep = " │ ";
                let n = children.len();
                if n == 0 {
                    return String::new();
                }
                let sep_total = sep.chars().count() * (n - 1);
                let each = (w.saturating_sub(sep_total).max(n) / n).max(1);
                let blocks: Vec<Vec<String>> = children
                    .iter()
                    .map(|c| self.render_w(c, each).lines().map(str::to_string).collect())
                    .collect();
                let height = blocks.iter().map(Vec::len).max().unwrap_or(0);
                let empty = String::new();
                let mut out = Vec::with_capacity(height);
                for i in 0..height {
                    let cols: Vec<String> = blocks
                        .iter()
                        .map(|b| pad_to(b.get(i).unwrap_or(&empty), each))
                        .collect();
                    out.push(cols.join(sep).trim_end().to_string());
                }
                out.join("\n")
            }
            OpenUiComponent::Col { children } => children
                .iter()
                .map(|c| self.render_w(c, w))
                .collect::<Vec<_>>()
                .join("\n"),
            OpenUiComponent::Chart { chart_type: _, data } => {
                if data.is_empty() {
                    return String::new();
                }
                let max = data.iter().map(|d| d.value).fold(0.0_f64, f64::max);
                let label_max = data.iter().map(|d| d.label.chars().count()).max().unwrap_or(0);
                let budget = w.saturating_sub(label_max + 1).max(1);
                data.iter()
                    .map(|d| {
                        let len = if max > 0.0 {
                            ((d.value / max) * budget as f64) as usize
                        } else {
                            0
                        };
                        format!("{} {}", "█".repeat(len), d.label)
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }
            OpenUiComponent::Map { .. } => "[Map]".to_string(),
            OpenUiComponent::Form { fields } => {
                let text = fields
                    .iter()
                    .map(|f| format!("{}: {}", f.name, f.value))
                    .collect::<Vec<_>>()
                    .join("\n");
                wrap_text(&text, w)
            }
            OpenUiComponent::Tool { name, .. } => format!("[Tool: {name}]"),
        }
    }
}

impl OpenUiRenderer for TerminalUiRenderer {
    fn render(&self, component: &OpenUiComponent) -> String {
        match component {
            OpenUiComponent::Text { content } => content.clone(),
            OpenUiComponent::Card { title, children } => {
                let inner: Vec<String> = children.iter()
                    .map(|c| self.render(c)).collect();
                format!("┌─ {} ─{}\n{}",
                    title,
                    "─".repeat(20),
                    inner.join("\n"))
            }
            OpenUiComponent::Row { children } => {
                children.iter().map(|c| self.render(c)).collect::<Vec<_>>().join(" │ ")
            }
            OpenUiComponent::Col { children } => {
                children.iter().map(|c| self.render(c)).collect::<Vec<_>>().join("\n")
            }
            OpenUiComponent::Chart { chart_type: _, data } => {
                let max = data.iter().map(|d| d.value).fold(0.0, f64::max);
                data.iter().map(|d| {
                    let bar = "█".repeat((d.value / max * 20.0) as usize);
                    format!("{} {}", bar, d.label)
                }).collect::<Vec<_>>().join("\n")
            }
            OpenUiComponent::Map { .. } => "[Map]".to_string(),
            OpenUiComponent::Form { fields } => {
                fields.iter().map(|f| format!("{}: {}", f.name, f.value))
                    .collect::<Vec<_>>().join("\n")
            }
            OpenUiComponent::Tool { name, .. } => format!("[Tool: {}]", name),
        }
    }
}

// ============================================================================
// 折行 / 补宽（宽按**字符**近似列宽，与仓内既有口径一致）
//
// ⚠️ 近似口径固有边界（F9 真实输出冒烟记录）：CJK 字形占 2 列 ⇒ 含 CJK 的
// 卡片按「字符数」补宽仍会越出目标**显示列宽**（右边框错位）。精确列宽需
// unicode-width 口径；重评条件：CJK 面板边框错位成为用户可见问题。
// ============================================================================

/// 按宽折行（保留既有 `\n`；逐行独立折）。
fn wrap_text(text: &str, width: usize) -> String {
    let w = width.max(1);
    text.split('\n')
        .flat_map(|line| wrap_line(line, w))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 单行折行：空格优先断（词边界），断点不得早于半行（防碎行）；
/// 无空格（如 CJK）按字符硬断。
fn wrap_line(line: &str, width: usize) -> Vec<String> {
    let w = width.max(1);
    if line.chars().count() <= w {
        return vec![line.to_string()];
    }
    let mut out = Vec::new();
    let mut buf: Vec<char> = Vec::new();
    for ch in line.chars() {
        buf.push(ch);
        if buf.len() == w {
            let break_at = buf
                .iter()
                .rposition(|c| c.is_whitespace())
                .filter(|&i| i + 1 >= w / 2)
                .map(|i| i + 1);
            match break_at {
                Some(i) => {
                    let tail = buf.split_off(i);
                    out.push(buf.iter().collect::<String>().trim_end().to_string());
                    buf = tail;
                }
                None => {
                    out.push(buf.iter().collect());
                    buf.clear();
                }
            }
        }
    }
    if !buf.is_empty() {
        out.push(buf.iter().collect());
    }
    out
}

/// 补宽/截宽到恰好 `w` 字符（对齐用；中英混排按字符近似列宽）。
fn pad_to(s: &str, w: usize) -> String {
    let mut t: String = s.chars().take(w).collect();
    let n = t.chars().count();
    if n < w {
        t.push_str(&" ".repeat(w - n));
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_text() {
        let r = TerminalUiRenderer;
        let c = OpenUiComponent::Text { content: "hello".into() };
        assert_eq!(r.render(&c), "hello");
    }

    #[test]
    fn render_card_with_children() {
        let r = TerminalUiRenderer;
        let c = OpenUiComponent::Card {
            title: "Test".into(),
            children: vec![OpenUiComponent::Text { content: "child".into() }],
        };
        let out = r.render(&c);
        assert!(out.contains("Test"));
        assert!(out.contains("child"));
    }

    #[test]
    fn render_row_joins_with_separator() {
        let r = TerminalUiRenderer;
        let c = OpenUiComponent::Row {
            children: vec![
                OpenUiComponent::Text { content: "a".into() },
                OpenUiComponent::Text { content: "b".into() },
            ],
        };
        assert_eq!(r.render(&c), "a │ b");
    }

    #[test]
    fn render_chart_contains_labels() {
        let r = TerminalUiRenderer;
        let c = OpenUiComponent::Chart {
            chart_type: ChartType::Bar,
            data: vec![
                DataPoint { label: "A".into(), value: 10.0 },
                DataPoint { label: "B".into(), value: 5.0 },
            ],
        };
        let out = r.render(&c);
        assert!(out.contains("A"));
        assert!(out.contains("B"));
    }

    #[test]
    fn render_form_contains_fields() {
        let r = TerminalUiRenderer;
        let c = OpenUiComponent::Form {
            fields: vec![FormField {
                name: "email".into(),
                field_type: FormFieldType::Text,
                value: "test@example.com".into(),
            }],
        };
        assert!(r.render(&c).contains("email"));
    }

    // ------------------------------------------------------------------
    // 2026-10-19 迭代（parse / 宽度感知布局）
    // ------------------------------------------------------------------

    /// 线上格式用例（即模型会被要求写出的样例）：tagged JSON 可解析。
    #[test]
    fn parse_accepts_tagged_json_tree() {
        let src = r#"{"type":"card","title":"Deals","children":[
            {"type":"row","children":[
                {"type":"text","content":"hello"},
                {"type":"chart","chart_type":"bar","data":[{"label":"A","value":10}]}]}]}"#;
        let c = parse(src).expect("合法 tagged JSON 必须可解析");
        let out = TerminalUiRenderer.render(&c);
        assert!(out.contains("Deals") && out.contains("hello") && out.contains("A"));
    }

    /// serde 真源一致性：序列化 → parse 往返等价（枚举变体全覆盖抽查）。
    #[test]
    fn parse_roundtrips_via_serialize() {
        let c = OpenUiComponent::Col {
            children: vec![
                OpenUiComponent::Text { content: "x".into() },
                OpenUiComponent::Tool {
                    name: "search".into(),
                    params: std::collections::HashMap::new(),
                },
                OpenUiComponent::Form {
                    fields: vec![FormField {
                        name: "n".into(),
                        field_type: FormFieldType::Select { options: vec!["a".into()] },
                        value: "a".into(),
                    }],
                },
            ],
        };
        let json = serde_json::to_string(&c).expect("序列化必须成功");
        let back = parse(&json).expect("自身序列化产物必须可解析");
        let (a, b) = (TerminalUiRenderer.render(&c), TerminalUiRenderer.render(&back));
        assert_eq!(a, b);
    }

    #[test]
    fn parse_rejects_empty_and_garbage() {
        assert!(matches!(parse("   \n "), Err(OpenUiError::Empty)));
        assert!(matches!(parse("not json"), Err(OpenUiError::Json(_))));
        // 合法 JSON 但形状不符（缺 type）也是 Json 错，不是 panic。
        assert!(matches!(parse(r#"{"title":"no type"}"#), Err(OpenUiError::Json(_))));
    }

    /// 按宽折行：永不出宽（硬断长串）。
    #[test]
    fn wrap_line_never_exceeds_width() {
        let out = wrap_text("abcdefghij", 4);
        for l in out.lines() {
            assert!(l.chars().count() <= 4, "超宽行：{l}");
        }
        assert_eq!(out, "abcd\nefgh\nij");
    }

    /// 空格优先断：词完整（断点不早于半行才启用）。
    #[test]
    fn wrap_line_prefers_space_boundary() {
        let out = wrap_text("hello world", 8);
        assert_eq!(out, "hello\nworld");
    }

    /// flex 行：宽度在子元素间分配（两文本各占一段，总宽不超 w）。
    #[test]
    fn render_at_width_splits_row_across_children() {
        let r = TerminalUiRenderer;
        let c = OpenUiComponent::Row {
            children: vec![
                OpenUiComponent::Text { content: "aaaa".into() },
                OpenUiComponent::Text { content: "bbbb".into() },
            ],
        };
        let out = r.render_at_width(&c, 17);
        assert!(!out.contains('\n'), "单行：{out}");
        assert!(out.contains("aaaa") && out.contains("bbbb"), "{out}");
        assert!(out.contains('│'), "{out}");
        assert!(out.chars().count() <= 17, "超宽：{out}");
    }

    /// 多行子元素并排对齐（列式，不是字面拼接）。
    #[test]
    fn render_at_width_row_columns_align_multiline_children() {
        let r = TerminalUiRenderer;
        let c = OpenUiComponent::Row {
            children: vec![
                OpenUiComponent::Text { content: "a\nb".into() },
                OpenUiComponent::Text { content: "c".into() },
            ],
        };
        let out = r.render_at_width(&c, 21);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2, "两行并排：{out}");
        assert!(lines[0].contains('a') && lines[0].contains('c'), "{out}");
        assert!(lines[1].contains('b'), "{out}");
    }

    /// 图表条长随宽缩放（同数据，宽越大条越长）。
    #[test]
    fn render_at_width_chart_bars_scale_with_width() {
        let r = TerminalUiRenderer;
        let c = OpenUiComponent::Chart {
            chart_type: ChartType::Bar,
            data: vec![DataPoint { label: "A".into(), value: 10.0 }],
        };
        let narrow = r.render_at_width(&c, 12);
        let wide = r.render_at_width(&c, 40);
        let bars = |s: &str| s.chars().filter(|&ch| ch == '█').count();
        assert!(bars(&wide) > bars(&narrow), "wide={wide:?} narrow={narrow:?}");
        assert!(narrow.chars().count() <= 12, "狭窄口不出宽：{narrow}");
    }

    #[test]
    fn render_at_width_chart_zero_max_no_panic() {
        let r = TerminalUiRenderer;
        let zero = OpenUiComponent::Chart {
            chart_type: ChartType::Bar,
            data: vec![DataPoint { label: "A".into(), value: 0.0 }],
        };
        assert!(r.render_at_width(&zero, 20).contains('A'));
        let empty = OpenUiComponent::Chart {
            chart_type: ChartType::Line,
            data: vec![],
        };
        assert_eq!(r.render_at_width(&empty, 20), "");
    }

    /// 卡片边框恰为 w 列（上框/下框/正文行都不出宽）。
    #[test]
    fn render_at_width_card_border_fits_width() {
        let r = TerminalUiRenderer;
        let c = OpenUiComponent::Card {
            title: "A very long title beyond budget".into(),
            children: vec![OpenUiComponent::Text { content: "body".into() }],
        };
        let out = r.render_at_width(&c, 24);
        for l in out.lines() {
            assert!(l.chars().count() <= 24, "超宽行：{l}");
        }
        assert!(out.contains('┌') && out.contains('└'), "{out}");
        assert!(out.contains("body"), "{out}");
    }

    /// 极小宽收窄到 MIN_RENDER_WIDTH（防除零；行为全覆盖）。
    #[test]
    fn render_at_width_clamps_to_min() {
        let r = TerminalUiRenderer;
        let c = OpenUiComponent::Text { content: "abcdefghijkl mn".into() };
        assert_eq!(r.render_at_width(&c, 0), r.render_at_width(&c, MIN_RENDER_WIDTH));
        let row = OpenUiComponent::Row {
            children: vec![
                OpenUiComponent::Text { content: "a".into() },
                OpenUiComponent::Text { content: "b".into() },
            ],
        };
        let out = r.render_at_width(&row, 0);
        assert!(out.contains('a') && out.contains('b'), "{out}");
    }

    // ------------------------------------------------------------------
    // 2026-10-19 O2/O5（open-intelligent-ui 吸收）：模型面契约锁定 + 语料
    //
    // O2 的双向锁为什么住在 core（而不是 neobot）：依赖方向是 core → neobot，
    // 反向 import 会成环。core 能同时读到「serde 真源」（本模块）与「教学文本」
    // （`neotrix_neobot::nt_http_engine::OPENUI_PROMPT`）⇒ 唯一能同时断言两侧的点。
    // neobot 侧另有一条显式清单测试，保证改提示词本身也会在 neobot crate 内见红。
    // ------------------------------------------------------------------

    use neotrix_neobot::nt_http_engine::OPENUI_PROMPT;

    /// 教学段「可用节点 type」行里反引号括起的 type（保留出现顺序）。
    fn prompt_type_names(prompt: &str) -> Vec<String> {
        let line = prompt
            .lines()
            .find(|l| l.contains("可用节点 type"))
            .expect("OPENUI_PROMPT 必须有一行「可用节点 type」清单");
        line.split('`')
            .enumerate()
            .filter(|(i, _)| i % 2 == 1)
            .map(|(_, s)| s.to_owned())
            .collect()
    }

    /// 取教学段里 ```openui 示例围栏的 JSON 体（与桌面壳 `openui_fence_in` 同形）。
    fn prompt_example(prompt: &str) -> &str {
        let marker = "```openui\n";
        let start = prompt.find(marker).expect("教学段必须含一个 ```openui 示例") + marker.len();
        let rest = &prompt[start..];
        let end = rest.find("\n```").expect("示例围栏必须闭合");
        &rest[..end]
    }

    /// **编译期穷举**：新增/改名枚举变体时必须来这里补/改（漏改 = 非穷尽 match
    /// 编译错）。这是「改 enum ⇒ 测试红」的第一道锁，比运行期断言更早。
    fn wire_name_of(node: &OpenUiComponent) -> &'static str {
        match node {
            OpenUiComponent::Map { .. } => "map",
            OpenUiComponent::Chart { .. } => "chart",
            OpenUiComponent::Form { .. } => "form",
            OpenUiComponent::Tool { .. } => "tool",
            OpenUiComponent::Text { .. } => "text",
            OpenUiComponent::Card { .. } => "card",
            OpenUiComponent::Row { .. } => "row",
            OpenUiComponent::Col { .. } => "col",
        }
    }

    /// 按线上名造一个最小样本（只用于序列化对账）。
    fn sample_node(type_name: &str) -> OpenUiComponent {
        match type_name {
            "map" => OpenUiComponent::Map { lat: 0.0, lng: 0.0, markers: vec![] },
            "chart" => OpenUiComponent::Chart { chart_type: ChartType::Bar, data: vec![] },
            "form" => OpenUiComponent::Form { fields: vec![] },
            "tool" => OpenUiComponent::Tool {
                name: "x".into(),
                params: std::collections::HashMap::new(),
            },
            "text" => OpenUiComponent::Text { content: "x".into() },
            "card" => OpenUiComponent::Card { title: "t".into(), children: vec![] },
            "row" => OpenUiComponent::Row { children: vec![] },
            "col" => OpenUiComponent::Col { children: vec![] },
            other => panic!("openui_node_types() 列了本测试未覆盖的 type: {other}"),
        }
    }

    /// O2 锁①：`openui_node_types()` 的每一项都真的是 serde 线上名。
    ///
    /// 双向：清单 → 序列化取 `type`（必须相等）→ parse 回来（必须接受）。
    /// 变异探针：给任一变体加 `#[serde(rename = "...")]` ⇒ 本测试红。
    #[test]
    fn openui_node_types_match_serde_wire_names() {
        let listed = openui_node_types();
        assert!(!listed.is_empty(), "清单不能为空");
        for name in listed {
            let node = sample_node(name);
            let value = serde_json::to_value(&node).expect("序列化必须成功");
            let wire = value["type"].as_str().expect("tagged enum 必须有 type 字段");
            assert_eq!(wire, *name, "openui_node_types 与 serde 线上名漂移：{name}");
            assert_eq!(
                wire_name_of(&node),
                wire,
                "穷举 match 与 serde 线上名漂移：{name}"
            );
            let back = parse(&serde_json::to_string(&node).expect("json"))
                .expect("自身序列化产物必须可解析");
            assert_eq!(
                serde_json::to_value(&back).expect("v")["type"],
                value["type"],
                "parse 反向不接受 `{name}`"
            );
        }
        // 清单无重复（重复会让渲染器/提示词对账出现假集合）。
        let mut uniq = listed.to_vec();
        uniq.sort_unstable();
        uniq.dedup();
        assert_eq!(uniq.len(), listed.len(), "openui_node_types 有重复项：{listed:?}");
    }

    /// O2 锁②（双向）：枚举接受的每个 type 都出现在教学文本中；
    /// 教学文本提到的每个 type 都被枚举接受。显式逐项断言，不靠模糊的
    /// 「文本包含」——任一侧多/少一个都会见红。
    #[test]
    fn openui_prompt_types_match_enum() {
        let enum_types = openui_node_types();
        let prompt_types = prompt_type_names(OPENUI_PROMPT);
        assert_eq!(
            prompt_types.len(),
            enum_types.len(),
            "教学清单与枚举数量不一致：prompt={prompt_types:?} enum={enum_types:?}"
        );
        for name in enum_types {
            assert!(
                prompt_types.iter().any(|p| p == name),
                "枚举接受的 type `{name}` 未出现在 OPENUI_PROMPT 教学清单里"
            );
        }
        for name in &prompt_types {
            assert!(
                enum_types.contains(&name.as_str()),
                "教学文本提到了枚举不接受的 type `{name}`（模型会写出一棵必被整树拒绝的树）"
            );
        }
    }

    /// O2 附带：教学段的示例围栏必须真能 parse（示例写错 = 教模型写错）。
    /// 这条同时把 `chart_type` / `field_type`（含 select 的外部标签形状）钉在
    /// 真实 serde 行为上，避免教学文本与解析器各说各话。
    #[test]
    fn openui_prompt_example_parses() {
        let body = prompt_example(OPENUI_PROMPT);
        let parsed = parse(body).expect("OPENUI_PROMPT 的 ```openui 示例必须是合法 tagged JSON");
        assert!(
            matches!(parsed, OpenUiComponent::Card { .. }),
            "示例顶层应为 card，实际: {parsed:?}"
        );
    }

    /// O5-1：pretty 多行围栏（缩进/换行，模型最常见的输出形态）必须能解析。
    /// 围栏剥离与 `desktop-ui/src/main.rs::openui_fence_in` 同形：标签行 →
    /// 下一行起 → 下一个 ``` 之前（trim）。
    #[test]
    fn parse_accepts_pretty_multiline_fence() {
        let fenced = r#"```openui
{
  "type": "card",
  "title": "周报",
  "children": [
    {
      "type": "text",
      "content": "第一行\n第二行"
    }
  ]
}
```"#;
        let body = fenced
            .strip_prefix("```openui\n")
            .and_then(|s| s.strip_suffix("\n```"))
            .expect("测试夹具本身必须是合法围栏");
        let parsed = parse(body).expect("pretty 多行 JSON 必须可解析");
        let out = TerminalUiRenderer.render(&parsed);
        assert!(out.contains("周报") && out.contains("第一行"), "{out}");
    }

    /// O5-2：未知**字段**宽容 —— 按 serde 当前实际行为（默认忽略未知字段，
    /// 未开 `deny_unknown_fields`）钉成显式断言：后端/模型多带字段不会炸旧输出。
    /// ⛔ 这是有意的前向兼容，不是漏检；未知 **type** 仍整树硬拒（下一条）。
    #[test]
    fn parse_ignores_unknown_fields() {
        let src = r##"{
          "type": "card",
          "title": "t",
          "future_layout": "grid",
          "children": [
            {"type": "text", "content": "x", "emphasis": true},
            {"type": "chart", "chart_type": "bar", "legend": false,
             "data": [{"label": "A", "value": 1, "color": "#fff"}]}
          ]
        }"##;
        let parsed = parse(src).expect("未知字段必须被 serde 默认忽略");
        let out = TerminalUiRenderer.render(&parsed);
        assert!(out.contains('t') && out.contains('x') && out.contains('A'), "{out}");
    }

    /// O5-3：未知 **type** ⇒ **整树拒绝**，不得部分渲染。
    /// `parse` 是原子操作：Err 时调用方拿不到任何子树，面板侧没有半棵树可画。
    #[test]
    fn parse_rejects_unknown_type_whole_tree() {
        let src = r#"{"type":"card","title":"t","children":[
            {"type":"text","content":"ok"},
            {"type":"hologram","children":[]}
        ]}"#;
        match parse(src) {
            Err(OpenUiError::Json(msg)) => {
                assert!(msg.contains("hologram"), "报错必须点名未知 type：{msg}")
            }
            other => panic!("未知 type 必须整树拒绝，实际: {other:?}"),
        }
    }
}
