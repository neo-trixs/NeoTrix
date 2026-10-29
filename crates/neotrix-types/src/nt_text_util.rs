//! 文本工具共享核心（`nt_` 命名门合规）。
//!
//! # 为什么收在这里
//! 三执行器（晶体任务环 / serve agent 环 / experience 概念向量）各手写了一套
//! 中英分词 + 字符截断。截断三处语义**逐字相同**（`snip`/`truncate_chars`），
//! 分词两处同源不同形（serve 有序 Vec 大小写敏感 / fusion 小写 `HashSet`）。
//! 分叉的代价是同查询在不同环路打出不同召回 —— 故分词核心与截断收至
//! 三方共同依赖的 `neotrix-types`，各环路只保留**适配形状**
//! （大小写、Set/Vec —— 查询语义，不合）。
//!
//! # 不收的（有理由）
//! - `exp_concept.rs` 分词：token 直接喂 GHRR 确定向量的键，改 token =
//!   静默换向量，不可动；
//! - `shanhai_query.rs::truncate_chars`：截断**不加**省略号，契约不同，不合。
//!
//! # 重建注记（2026-10-10 他窗回退后重建）
//! 本模块及两处委托曾被他窗整组回退（模块删除 + serve/fusion 恢复原实现，
//! 约 18:15–18:50 间；jepa/registry/gateway 未动）。经所有者裁决重建：
//! 内容与回退前逐字一致，重验（types 2 / serve bin 49 / fusion 15 全绿）。

/// 按字符截断，超长补 `…`（中文安全）。
///
/// 与 `serve::snip` / `fusion::truncate_chars` 逐字同义。
pub fn truncate_chars(s: &str, n: usize) -> String {
    let out: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        format!("{out}…")
    } else {
        out
    }
}

/// 中英混合召回分词（serve `recall_keywords` 算法的唯一实现）。
///
/// - ASCII 字母数字连续段（≥2 字保留；`_` 等标点只作边界，不吞入 token）；
/// - CJK（窄口径 `is_cjk_han`）**连续**段内二元字；标点/空格断开连续性
///   （跨标点组 bigram 是噪声，此处不产 —— fusion 旧实现产，迁移即修复）；
/// - `lowercase` 为真则先整体小写（fusion 形状；CJK 不受影响）。
///
/// 返回有序 `Vec`（serve 形状）；需集合语义的调用方自行 `.collect::<HashSet>()`。
pub fn recall_tokens(text: &str, lowercase: bool) -> Vec<String> {
    fn flush_ascii(buf: &mut String, out: &mut Vec<String>) {
        if buf.chars().count() >= 2 {
            out.push(buf.clone());
        }
        buf.clear();
    }
    fn flush_cjk(buf: &mut Vec<char>, out: &mut Vec<String>) {
        for w in buf.windows(2) {
            out.push(w.iter().collect());
        }
        buf.clear();
    }
    let lowered;
    let src: &str = if lowercase {
        lowered = text.to_lowercase();
        &lowered
    } else {
        text
    };
    let mut out = Vec::new();
    let mut ascii = String::new();
    let mut cjk: Vec<char> = Vec::new();
    for c in src.chars() {
        if c.is_ascii_alphanumeric() {
            if !cjk.is_empty() {
                flush_cjk(&mut cjk, &mut out);
            }
            ascii.push(c);
        } else if crate::core::nt_cjk::is_cjk_han(c) {
            flush_ascii(&mut ascii, &mut out);
            cjk.push(c);
        } else {
            flush_ascii(&mut ascii, &mut out);
            flush_cjk(&mut cjk, &mut out);
        }
    }
    flush_ascii(&mut ascii, &mut out);
    flush_cjk(&mut cjk, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_appends_ellipsis_only_on_cut() {
        assert_eq!(truncate_chars("abcdef", 6), "abcdef");
        assert_eq!(truncate_chars("abcdefg", 6), "abcdef…");
        assert_eq!(truncate_chars("中文测试名", 2), "中文…");
    }

    #[test]
    fn tokens_ascii_runs_and_cjk_bigrams() {
        // ASCII 连续段 ≥2 保留；单字丢弃；标点只作边界。
        assert_eq!(recall_tokens("a ab abc", false), vec!["ab", "abc"]);
        // CJK 连续段内 bigram。
        assert_eq!(recall_tokens("中文测试", false), vec!["中文", "文测", "测试"]);
        // 标点断开连续性：单字不成 bigram，不产跨标点 bigram。
        assert_eq!(recall_tokens("好,世界", false), vec!["世界"]);
        // lowercase 形状。
        assert_eq!(recall_tokens("Hello WORLD", true), vec!["hello", "world"]);
        assert_eq!(recall_tokens("Hello WORLD", false), vec!["Hello", "WORLD"]);
    }
}
