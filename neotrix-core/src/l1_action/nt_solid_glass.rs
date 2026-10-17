//! Solid Glass Components — AI 应用设计系统（solid-glass 熔炼）。
//!
//! 四规则：finish at the edge / heavy not airy / depth is thickness / one state。
//! 组件：StatusGlyph / TurnStatus / ToolSteps / DiffView / AskCard / ContextRing。

use serde::{Deserialize, Serialize};

/// Solid Glass 材质参数
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlassMaterial {
    pub thickness: u8,
    pub tint: String,
    pub radius: u8,
    pub rim: bool,
    pub blur: u8,
}

impl Default for GlassMaterial {
    fn default() -> Self {
        Self { thickness: 2, tint: "#e8e4df".into(), radius: 12, rim: true, blur: 8 }
    }
}

/// 状态 glyph
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusGlyph {
    pub state: GlyphState,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum GlyphState {
    Thinking,
    Working,
    Waiting,
    Done,
    Error,
}

impl GlyphState {
    /// 状态的 ASCII/Unicode 符号表示
    pub fn render(&self) -> &'static str {
        match self {
            GlyphState::Thinking => "◌◌◌",
            GlyphState::Working => "●●○",
            GlyphState::Waiting => "◐◐◐",
            GlyphState::Done => "●●●",
            GlyphState::Error => "✕✕✕",
        }
    }
}

impl StatusGlyph {
    pub fn render(&self) -> String {
        format!("{} {}", self.state.render(), self.label)
    }
}

/// Turn 状态行
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnStatus {
    pub turn_id: String,
    pub state: GlyphState,
    pub steps_completed: u32,
    pub steps_total: u32,
    pub tokens_used: u32,
}

impl TurnStatus {
    pub fn render(&self) -> String {
        format!(
            "[{}] turn={} steps={}/{} tokens={}",
            self.state.render(), self.turn_id,
            self.steps_completed, self.steps_total, self.tokens_used
        )
    }
}

/// 工具步骤追踪
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolStep {
    pub name: String,
    pub state: StepState,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum StepState { Pending, Running, Done, Failed }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSteps {
    pub steps: Vec<ToolStep>,
}

impl ToolSteps {
    pub fn render(&self) -> String {
        self.steps.iter().map(|s| {
            let icon = match s.state {
                StepState::Pending => "○",
                StepState::Running => "◐",
                StepState::Done => "●",
                StepState::Failed => "✕",
            };
            let dur = s.duration_ms.map(|d| format!(" ({}ms)", d)).unwrap_or_default();
            format!("{} {}{}", icon, s.name, dur)
        }).collect::<Vec<_>>().join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_glyph_thinking() {
        let g = StatusGlyph { state: GlyphState::Thinking, label: "分析".into() };
        assert_eq!(g.render(), "◌◌◌ 分析");
    }

    #[test]
    fn status_glyph_done() {
        let g = StatusGlyph { state: GlyphState::Done, label: "完成".into() };
        assert!(g.render().contains("●●●"));
    }

    #[test]
    fn turn_status_render() {
        let t = TurnStatus {
            turn_id: "t1".into(), state: GlyphState::Working,
            steps_completed: 2, steps_total: 5, tokens_used: 1024,
        };
        let s = t.render();
        assert!(s.contains("t1"));
        assert!(s.contains("2/5"));
        assert!(s.contains("1024"));
    }

    #[test]
    fn tool_steps_render() {
        let ts = ToolSteps {
            steps: vec![
                ToolStep { name: "read".into(), state: StepState::Done, duration_ms: Some(100) },
                ToolStep { name: "edit".into(), state: StepState::Running, duration_ms: None },
            ],
        };
        let s = ts.render();
        assert!(s.contains("● read (100ms)"));
        assert!(s.contains("◐ edit"));
    }

    #[test]
    fn glass_material_default() {
        let m = GlassMaterial::default();
        assert_eq!(m.thickness, 2);
        assert!(m.rim);
    }
}
