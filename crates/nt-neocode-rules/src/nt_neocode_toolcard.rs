//! # nt_neocode_toolcard —— 工具卡纯模型（F5，计量簇）
//!
//! ## 吸收来源
//!
//! dsh-TUI README「Tool-call cards」＋`docs/interaction.en.md` 全屏鼠标
//! （MIT，零逐字复制）：terminal/diff/read/search/web 按工具类型卡片，
//! 单击展开/折叠（头 hover 高亮），thinking/compact 摘要同律。
//!
//! ## 熔炼判断
//!
//! 本模块只建模**卡片状态**（种类→标签/折叠态）：结果按 `callId` 绑定
//! （migrate 同律，禁按数组位置猜 —— 关联是数据源的事，不归卡片）。
//! 颜色/边框/hover 归渲染层（`nt_tui_theme` 语义色），本表只给种类。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 工具卡种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Terminal,
    Diff,
    Read,
    Search,
    Web,
    /// 流式思考折叠卡。
    Thinking,
    /// 压缩摘要卡。
    CompactSummary,
}

impl ToolKind {
    /// 卡头标签（渲染层取用，文案稳定）。
    pub fn label(self) -> &'static str {
        match self {
            ToolKind::Terminal => "terminal",
            ToolKind::Diff => "diff",
            ToolKind::Read => "read",
            ToolKind::Search => "search",
            ToolKind::Web => "web",
            ToolKind::Thinking => "thinking",
            ToolKind::CompactSummary => "compact",
        }
    }

    /// 初始是否展开：工具卡默认展开（内容即证据），思考/摘要默认折叠
    /// （长流不挡路；点头即展开）。
    pub fn starts_expanded(self) -> bool {
        match self {
            ToolKind::Thinking | ToolKind::CompactSummary => false,
            _ => true,
        }
    }
}

/// 一张卡的状态（`call_id` 绑定由数据源保证，见模块头注）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolCard {
    pub kind: ToolKind,
    pub title: String,
    pub expanded: bool,
}

impl ToolCard {
    pub fn new(kind: ToolKind, title: &str) -> Self {
        Self { kind, title: title.to_string(), expanded: kind.starts_expanded() }
    }

    /// 单击头：展开/折叠互转（hover 高亮是渲染层的事）。
    pub fn toggle(&mut self) {
        self.expanded = !self.expanded;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_stable() {
        assert_eq!(ToolKind::Terminal.label(), "terminal");
        assert_eq!(ToolKind::Thinking.label(), "thinking");
        assert_eq!(ToolKind::CompactSummary.label(), "compact");
    }

    #[test]
    fn thinking_and_compact_start_folded() {
        // ★ 长流不挡路（变异探针：默认全展开即红）
        assert!(!ToolKind::Thinking.starts_expanded());
        assert!(!ToolKind::CompactSummary.starts_expanded());
        assert!(ToolKind::Diff.starts_expanded());
        assert!(ToolKind::Web.starts_expanded());
    }

    #[test]
    fn toggle_flips() {
        let mut c = ToolCard::new(ToolKind::Diff, "git diff");
        assert!(c.expanded);
        c.toggle();
        assert!(!c.expanded);
        c.toggle();
        assert!(c.expanded);
        let t = ToolCard::new(ToolKind::Thinking, "reasoning");
        assert!(!t.expanded, "思考卡初始折叠");
    }
}
