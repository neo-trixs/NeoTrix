//! OpenUI Rendering — 生成式 UI 组件渲染（open-intelligent-ui 熔炼）。
//!
//! 模型流式输出 OpenUI Lang → NeoTrix 渲染为交互式组件。
//! 组件作为原语，模型自行排列布局。

use serde::{Deserialize, Serialize};

/// OpenUI 组件类型
#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Marker { pub lat: f64, pub lng: f64, pub label: String }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartType { Bar, Line, Area, Pie, Donut, Scatter }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataPoint { pub label: String, pub value: f64 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormField {
    pub name: String,
    pub field_type: FormFieldType,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormFieldType {
    Text,
    Number,
    Select { options: Vec<String> },
    Date,
}

/// 渲染 trait（生产接前端框架）
pub trait OpenUiRenderer {
    fn render(&self, component: &OpenUiComponent) -> String;
}

/// 终端渲染器（TUI 对位）
pub struct TerminalUiRenderer;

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
            OpenUiComponent::Chart { chart_type, data } => {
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
}
