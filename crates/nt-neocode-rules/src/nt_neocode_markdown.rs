//! # nt_neocode_markdown —— 流式 Markdown 终端投影（F6，计量簇）
//!
//! ## 吸收来源
//!
//! dsh-TUI README「Markdown rendering」（MIT，零逐字复制）：
//! 有明确 Markdown 信号（围栏/标题/列表/引用/分割线/表格/链接/加粗/行内码）
//! 才着色；纯散文原样透传。
//!
//! ## 熔炼判断
//!
//! 本模块**不是 markdown 解析器**：输入是已分块的行事件，只做**终端投影**
//! （围栏状态机＋行内码切分＋围栏语言分类）。mermaid/latex 只分类占位
//! （F7/F8 P2），不谎画。着色归渲染层，本表只给段形状。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 围栏语言分类（F7/F8 占位分支在此分流）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FenceLang {
    /// mermaid 图围栏 → Unicode 图占位（F7）。
    Mermaid,
    /// LaTeX 公式围栏 → Unicode 文本占位（F8）。
    Latex,
    /// 其他语言（原样代码块）。
    Other(String),
    /// 无标注。
    Plain,
}

/// 行形状（投影单位）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MdSeg {
    /// 围栏线本身（```＋标注）。
    Fence { open: bool, lang: FenceLang },
    /// 普通行（含行内码切分结果，见 [`split_inline_code`]）。
    Prose(Vec<InlinePart>),
}

/// 行内片段。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlinePart {
    Text(String),
    Code(String),
}

/// 是否围栏线（``` 或 ~~~ 开头；后跟语言标注）。
pub fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("```") || t.starts_with("~~~")
}

/// 围栏语言分类（大小写不敏感；`mermaid`/`latex|math|tex` 占位，其余原样）。
pub fn classify_fence(line: &str) -> FenceLang {
    let t = line.trim_start();
    let rest = t
        .strip_prefix("```")
        .or_else(|| t.strip_prefix("~~~"))
        .unwrap_or("")
        .trim()
        .to_lowercase();
    let lang = rest.split_whitespace().next().unwrap_or("");
    if lang == "mermaid" {
        return FenceLang::Mermaid;
    }
    if matches!(lang, "latex" | "math" | "tex") {
        return FenceLang::Latex;
    }
    if lang.is_empty() {
        return FenceLang::Plain;
    }
    FenceLang::Other(lang.to_string())
}

/// 行内码切分：成对反引号内为 `Code`，余为 `Text`。
///
/// 未闭合的反引号 ⇒ 整体 `Text`（不猜不断，整行原样透传）。
/// 空 `Code`（`` `` ``）视为 `Text`（无内容无着色）。
pub fn split_inline_code(line: &str) -> Vec<InlinePart> {
    let mut out = Vec::new();
    let mut rest = line;
    let mut buf = String::new();
    while let Some(i) = rest.find('`') {
        buf.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('`') {
            Some(j) => {
                let code = &after[..j];
                if !buf.is_empty() {
                    out.push(InlinePart::Text(std::mem::take(&mut buf)));
                }
                if !code.is_empty() {
                    out.push(InlinePart::Code(code.to_string()));
                }
                rest = &after[j + 1..];
            }
            None => {
                // 未闭合：整行按 Text 处理（buf＋剩余原样）
                buf.push_str(&rest[i..]);
                rest = "";
                break;
            }
        }
    }
    buf.push_str(rest);
    if !buf.is_empty() || out.is_empty() {
        if !buf.is_empty() {
            out.push(InlinePart::Text(buf));
        } else if out.is_empty() {
            out.push(InlinePart::Text(String::new()));
        }
    }
    out
}

/// 流式围栏状态机（跨行 feeding；调用方逐行喂）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MdStream {
    in_fence: bool,
}

impl MdStream {
    pub fn new() -> Self {
        Self::default()
    }

    /// 喂一行，返回其形状（并推进围栏态）。
    pub fn feed_line(&mut self, line: &str) -> MdSeg {
        if is_fence(line) {
            if self.in_fence {
                self.in_fence = false;
                return MdSeg::Fence { open: false, lang: classify_fence(line) };
            }
            self.in_fence = true;
            return MdSeg::Fence { open: true, lang: classify_fence(line) };
        }
        MdSeg::Prose(split_inline_code(line))
    }

    pub fn in_fence(&self) -> bool {
        self.in_fence
    }
}

// ============================================================================
// 占位行（F7/F8：fence 检出即占位，不谎画）
// ============================================================================

/// mermaid 图占位（三行 Unicode 框；内容行数未知，不谎报行数）。
///
/// 调用方在 `Fence{open:true, lang:Mermaid}` 处用此三行**代替**围栏内
/// 代码行（收起）；`Fence{open:false}` 处照常结束。真图形渲染是 P2
///（需 TTY 探针），本函数只保证"有图位、无假图"。
pub fn mermaid_placeholder() -> [&'static str; 3] {
    [
        "┌─ mermaid ────────┐",
        "│ 图形占位，不渲染 │",
        "└──────────────────┘",
    ]
}

/// LaTeX 公式占位（单行文本；`n`＝围栏内代码行数，如实告知量级）。
///
/// `mathRendering:image`（像素排版）需 I3 探针先行 —— 本函数只做文本占位，
/// 不碰像素。`n == 0`（空公式）同样占位（空≠无，行位保留）。
pub fn latex_placeholder(n: usize) -> String {
    format!("已有公式（{n} 行），占位不渲染")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fence_detect_and_classify() {
        assert!(is_fence("```rust"));
        assert!(is_fence("  ~~~"));
        assert!(!is_fence("``code``"));
        assert!(!is_fence("plain"));
        assert_eq!(classify_fence("```mermaid"), FenceLang::Mermaid);
        assert_eq!(classify_fence("```MERMAID graph"), FenceLang::Mermaid);
        assert_eq!(classify_fence("```latex"), FenceLang::Latex);
        assert_eq!(classify_fence("```"), FenceLang::Plain);
        assert_eq!(
            classify_fence("```rust"),
            FenceLang::Other("rust".to_string())
        );
    }

    #[test]
    fn inline_code_splits_pairs() {
        assert_eq!(
            split_inline_code("use `foo` now"),
            vec![
                InlinePart::Text("use ".to_string()),
                InlinePart::Code("foo".to_string()),
                InlinePart::Text(" now".to_string()),
            ]
        );
        // 未闭合 ⇒ 整行 Text
        assert_eq!(
            split_inline_code("open `foo bar"),
            vec![InlinePart::Text("open `foo bar".to_string())]
        );
        // 纯散文 ⇒ 单 Text（原样透传）
        assert_eq!(
            split_inline_code("plain prose here"),
            vec![InlinePart::Text("plain prose here".to_string())]
        );
    }

    #[test]
    fn placeholders_mark_not_render() {
        // ★ F7/F8：占位必须明示"不渲染"（删字即红；谎画比无图更危险）
        let ph = mermaid_placeholder();
        assert_eq!(ph.len(), 3);
        assert!(ph[0].contains("mermaid"), "首行报身份");
        assert!(ph[1].contains("不渲染"), "内容行明示占位");
        assert!(latex_placeholder(5).contains("5"), "行数量级如实");
        assert!(latex_placeholder(5).contains("不渲染"));
        assert!(latex_placeholder(0).contains("0"), "空公式同样占位");
    }

    #[test]
    fn stream_tracks_fence_state() {        // ★ 状态机：开→关配对（变异探针：关不复位即红）
        let mut s = MdStream::new();
        assert!(matches!(
            s.feed_line("```rust"),
            MdSeg::Fence { open: true, .. }
        ));
        assert!(s.in_fence());
        assert!(matches!(s.feed_line("let x = 1;"), MdSeg::Prose(_)));
        assert!(s.in_fence());
        assert!(matches!(
            s.feed_line("```"),
            MdSeg::Fence { open: false, .. }
        ));
        assert!(!s.in_fence());
    }
}
