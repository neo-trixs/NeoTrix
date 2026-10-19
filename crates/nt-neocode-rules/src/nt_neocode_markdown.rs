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
//! （围栏状态机＋行内切分（码/公式）＋围栏语言分类）。mermaid/latex 分类后
//! 交由渲染层真渲染（F7/F8 文本 tier；失败回退原文），不谎画。着色归渲染层，
//! 本表只给段形状。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 围栏语言分类（F7/F8 渲染分支在此分流）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FenceLang {
    /// mermaid 图围栏 → Unicode 图渲染（F7）。
    Mermaid,
    /// LaTeX 公式围栏 → Unicode 文本渲染（F8）。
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
    /// 普通行（含行内切分结果，见 [`split_inline`]）。
    Prose(Vec<InlinePart>),
}

/// 行内片段。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlinePart {
    /// 普通文本（原样透传）。
    Text(String),
    /// 行内码（成对反引号内容，去定界符）。
    Code(String),
    /// 行内公式（成对 `$`/`$$` 的**原始切片含定界符** —— 保留原文便于
    /// 渲染失败时原样回退上屏；剥离定界符属渲染层职责）。
    Math(String),
}

/// 是否围栏线（``` 或 ~~~ 开头；后跟语言标注）。
pub fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("```") || t.starts_with("~~~")
}

/// 围栏语言分类（大小写不敏感；`mermaid`/`latex|math|tex` 走渲染分支，其余原样）。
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

/// 行内切分：成对反引号内为 `Code`；成对 `$`/`$$` 内为 `Math`（原始切片含
/// 定界符）；余为 `Text`。先出现的定界符先配对（码内不解释 `$`，反之亦然）。
///
/// 未闭合的反引号 ⇒ 自该反引号起整段按 `Text`（不猜不断）。`Math` 配对须
/// 同长定界符收尾且内容非空、首尾无空白（`$5 与 $6` 这类货币串不误配）；
/// 不合规的开串按 `Text` 继续扫。空 `Code`（`` `` ``）与空公式（`$$`）
/// 视为 `Text`（无内容无着色）。长度 ≥3 的 `$` 串不是定界符。
pub fn split_inline(line: &str) -> Vec<InlinePart> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut rest = line;
    loop {
        // 选最早定界符：` 或长度 1/2 的 $ 串（两字符互异，无并列）。
        let (i, n, is_tick) = match (rest.find('`'), next_dollar_run(rest)) {
            (None, None) => break,
            (Some(i), None) => (i, 1, true),
            (None, Some((j, m))) => (j, m, false),
            (Some(i), Some((j, _))) if i < j => (i, 1, true),
            (Some(_), Some((j, m))) => (j, m, false),
        };
        buf.push_str(&rest[..i]);
        let after = &rest[i + n..];
        if is_tick {
            match after.find('`') {
                Some(j) => {
                    if !buf.is_empty() {
                        out.push(InlinePart::Text(std::mem::take(&mut buf)));
                    }
                    let code = &after[..j];
                    if !code.is_empty() {
                        out.push(InlinePart::Code(code.to_string()));
                    }
                    rest = &after[j + 1..];
                }
                None => {
                    // 未闭合：自定界符起整段按 Text（buf＋剩余原样）
                    buf.push_str(&rest[i..]);
                    rest = "";
                    break;
                }
            }
        } else {
            // $ 定界：要求同长收尾且内容非空、首尾无空白。
            let pair = next_same_run(after, n).filter(|&j| {
                let c = &after[..j];
                !c.is_empty() && c.trim() == c
            });
            match pair {
                Some(j) => {
                    if !buf.is_empty() {
                        out.push(InlinePart::Text(std::mem::take(&mut buf)));
                    }
                    out.push(InlinePart::Math(rest[i..i + n + j + n].to_string()));
                    rest = &after[j + n..];
                }
                None => {
                    // 不合规或无同长收尾：开串按 Text，从其后继续扫。
                    buf.push_str(&rest[i..i + n]);
                    rest = after;
                }
            }
        }
    }
    buf.push_str(rest);
    if !buf.is_empty() {
        out.push(InlinePart::Text(buf));
    } else if out.is_empty() {
        out.push(InlinePart::Text(String::new()));
    }
    out
}

/// 扫出 `$` 连续串（起点，长度），只认长度 1–2 的串为定界符候选；
/// 长度 ≥3 整串跳过（非定界符）。
fn next_dollar_run(s: &str) -> Option<(usize, usize)> {
    let b = s.as_bytes();
    let mut k = 0;
    while k < b.len() {
        if b[k] == b'$' {
            let mut m = 1;
            while k + m < b.len() && b[k + m] == b'$' {
                m += 1;
            }
            if m <= 2 {
                return Some((k, m));
            }
            k += m;
        } else {
            k += 1;
        }
    }
    None
}

/// 扫出与开串同长（1/2）的下一个 `$` 串起点（同长且为完整串）。
fn next_same_run(s: &str, n: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut k = 0;
    while k < b.len() {
        if b[k] == b'$' {
            let mut m = 1;
            while k + m < b.len() && b[k + m] == b'$' {
                m += 1;
            }
            if m == n {
                return Some(k);
            }
            k += m;
        } else {
            k += 1;
        }
    }
    None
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
        MdSeg::Prose(split_inline(line))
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
            split_inline("use `foo` now"),
            vec![
                InlinePart::Text("use ".to_string()),
                InlinePart::Code("foo".to_string()),
                InlinePart::Text(" now".to_string()),
            ]
        );
        // 未闭合 ⇒ 整行 Text
        assert_eq!(
            split_inline("open `foo bar"),
            vec![InlinePart::Text("open `foo bar".to_string())]
        );
        // 纯散文 ⇒ 单 Text（原样透传）
        assert_eq!(
            split_inline("plain prose here"),
            vec![InlinePart::Text("plain prose here".to_string())]
        );
    }

    #[test]
    fn inline_math_pairs_with_delims_kept_raw() {
        // 成对公式：原始切片含定界符（渲染层剥离转换；失败可原样回退）
        assert_eq!(
            split_inline("解 $x^2$ 得"),
            vec![
                InlinePart::Text("解 ".to_string()),
                InlinePart::Math("$x^2$".to_string()),
                InlinePart::Text(" 得".to_string()),
            ]
        );
        assert_eq!(
            split_inline("$$E=mc^2$$"),
            vec![InlinePart::Math("$$E=mc^2$$".to_string())]
        );
        // 码与公式混排；先出现者先配对（码内 $ 不解释）
        assert_eq!(
            split_inline("`c $x$` $m$"),
            vec![
                InlinePart::Code("c $x$".to_string()),
                InlinePart::Text(" ".to_string()),
                InlinePart::Math("$m$".to_string()),
            ]
        );
    }

    #[test]
    fn inline_math_fallbacks_stay_text() {
        // 货币串不误配（内容含边空白 ⇒ 不成对）
        assert_eq!(
            split_inline("价 $5 与 $6"),
            vec![InlinePart::Text("价 $5 与 $6".to_string())]
        );
        // 无同长收尾 ⇒ Text
        assert_eq!(split_inline("$x"), vec![InlinePart::Text("$x".to_string())]);
        // 空内容 ⇒ Text
        assert_eq!(split_inline("$$"), vec![InlinePart::Text("$$".to_string())]);
        // ≥3 连 $ 串不是定界符
        assert_eq!(
            split_inline("a $$$ b"),
            vec![InlinePart::Text("a $$$ b".to_string())]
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
