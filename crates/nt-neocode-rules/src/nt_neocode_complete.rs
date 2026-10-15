//! # nt_neocode_complete —— `@` 补全纯模型（L13，输入簇）
//!
//! ## 吸收来源
//!
//! dsh-TUI `docs/interaction.en.md`「File completion」（MIT，零逐字复制）：
//! `@` 任意位触发；纯片段 fuzzy（前缀/边界/短径加权）；路径形
//! （`@src/` `@./` `@../` `@~/` `@D:\` 或含分隔符）只读该目录；目录可深入；
//! `Esc` 只关当前 token；异步刷新保选中。
//!
//! ## 熔炼判断
//!
//! 本模块只做**query 分类＋排序**（纯）：数据源（workspace 文件枚举、
//! provider -owned workspaces）归调用方（neobot workspace＋store）。
//! 文本贴文本、图走附件（I2 管线，不进 `read_file` 文本路 —— 落点区分）。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// query 形状。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryKind {
    /// 纯片段 ⇒ fuzzy 全库。
    Fuzzy,
    /// 路径形 ⇒ 只读该目录（本地补全）。
    PathScoped,
}

/// 分类：含分隔符（`/` `\`）或 `./` `../` `~/` `盘符:` 前缀 ⇒ 路径形。
///
/// `@` 符本身由调用方剥离（本函数收的是 `@` 之后的部分）。
pub fn classify_query(fragment: &str) -> QueryKind {
    let t = fragment.trim();
    if t.contains('/') || t.contains('\\') || t.starts_with('.') || t.starts_with('~') {
        return QueryKind::PathScoped;
    }
    // Windows 盘符（`D:` 开头，单字母冒号）
    let mut chars = t.chars();
    if let (Some(a), Some(b)) = (chars.next(), chars.next()) {
        if a.is_ascii_alphabetic() && b == ':' {
            return QueryKind::PathScoped;
        }
    }
    QueryKind::Fuzzy
}

/// fuzzy 打分（低分优）：子序列命中才给分。
///
/// - 前缀命中 −10（`@ment` 首击 `mentions.ts`）；
/// - 分隔符边界命中（`/`,`_`,`-`,`.` 后首字）−5；
/// - 短径加分：路径越短越靠前（`len` 直接累加）；
/// - 不中 ⇒ `None`。
///
/// P-FUZZ（nucleo 原理熔炼）：调用方侧**预分段一次**（大小写归一在入口做一遍，
/// 见 [`rank`]）；ASCII 快径（字节运算，与通用路径等价，见 `ascii_equivalence`
/// 测试）；字位优先（按 grapheme 首码点匹配，`nt_term_viz::graphemes`，零新增依赖）；
/// 长匹配无需回退（本扫描本就是 O(n) 线性，无矩阵 blowup —— 不适用即不硬套）。
pub fn fuzzy_score(candidate: &str, query: &str) -> Option<u32> {
    score_prepped(&candidate.to_lowercase(), &query.to_lowercase())
}

/// 预分段后打分（两入参皆已小写；`rank` 批量复用本核）。
fn score_prepped(cand_lower: &str, q_lower: &str) -> Option<u32> {
    if q_lower.is_empty() {
        return Some(cand_lower.chars().count() as u32);
    }
    if cand_lower.is_ascii() && q_lower.is_ascii() {
        return score_ascii(cand_lower.as_bytes(), q_lower.as_bytes());
    }
    score_graphemes(cand_lower, q_lower)
}

/// ASCII 快径（字节运算；与 [`score_graphemes`] 等价，见等价测试）。
fn score_ascii(cand: &[u8], q: &[u8]) -> Option<u32> {
    let mut hits: Vec<usize> = Vec::new();
    let mut j = 0;
    for (i, b) in cand.iter().enumerate() {
        if j < q.len() && *b == q[j] {
            hits.push(i);
            j += 1;
        }
    }
    if j != q.len() {
        return None;
    }
    let mut score = cand.len() as u32;
    if hits.first() == Some(&0) {
        score = score.saturating_sub(10);
    }
    if let Some(&first) = hits.first() {
        if first > 0 && matches!(cand[first - 1], b'/' | b'_' | b'-' | b'.' | b'\\') {
            score = score.saturating_sub(5);
        }
    }
    Some(score)
}

/// 通用路径：按 grapheme 首码点匹配（字位优先），长度按字符数。
fn score_graphemes(cand_lower: &str, q_lower: &str) -> Option<u32> {
    // 首码点序列（grapheme 簇只取首码点；ZWJ 序列不拆散计分）
    let units: Vec<char> = nt_term_viz::graphemes(cand_lower)
        .filter_map(|g| g.chars().next())
        .collect();
    let q: Vec<char> = q_lower.chars().collect();
    let mut hits: Vec<usize> = Vec::new();
    let mut j = 0;
    for (i, ch) in units.iter().enumerate() {
        if j < q.len() && *ch == q[j] {
            hits.push(i);
            j += 1;
        }
    }
    if j != q.len() {
        return None;
    }
    let mut score = units.len() as u32;
    if hits.first() == Some(&0) {
        score = score.saturating_sub(10);
    }
    if let Some(&first) = hits.first() {
        if first > 0 {
            // 边界判定回落字符级（分隔符皆 ASCII，首码点即字符；与 ASCII 路径同集）
            let prev = units[first - 1];
            if matches!(prev, '/' | '_' | '-' | '.' | '\\') {
                score = score.saturating_sub(5);
            }
        }
    }
    Some(score)
}

/// 排序：有分者按分升序（稳定保序），无分者剔除。
///
/// P-FUZZ 预分段：query 只小写一次，各候选只小写一次（n 候选下省 n−1 次重复归一）。
pub fn rank<'a>(candidates: &[&'a str], query: &str) -> Vec<&'a str> {
    let q_lower = query.to_lowercase();
    let mut scored: Vec<(u32, usize, &'a str)> = Vec::new();
    for (i, cand) in candidates.iter().enumerate() {
        let c_lower = cand.to_lowercase();
        if let Some(s) = score_prepped(&c_lower, &q_lower) {
            scored.push((s, i, cand));
        }
    }
    scored.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, c)| c).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_shapes() {
        assert_eq!(classify_query("ment"), QueryKind::Fuzzy);
        assert_eq!(classify_query("src/"), QueryKind::PathScoped);
        assert_eq!(classify_query("./x"), QueryKind::PathScoped);
        assert_eq!(classify_query("../x"), QueryKind::PathScoped);
        assert_eq!(classify_query("~/proj"), QueryKind::PathScoped);
        assert_eq!(classify_query("D:\\proj"), QueryKind::PathScoped);
        assert_eq!(classify_query("a/b"), QueryKind::PathScoped);
    }

    #[test]
    fn fuzzy_prefix_beats_deep_path() {
        // ★ `@ment` 首击短径/前缀（变异探针：去加权即红）
        let cands = ["src/utils/mentions.ts", "ment.ts", "docs/appendix.md"];
        let out = rank(&cands, "ment");
        assert_eq!(out[0], "ment.ts");
        assert!(out.contains(&"src/utils/mentions.ts"));
        assert!(!out.contains(&"docs/appendix.md"), "不中即剔除");
    }

    #[test]
    fn boundary_boost_orders() {
        // 分隔符边界命中排前面（同前缀时）
        let cands = ["xmentions", "x-mentions"];
        let out = rank(&cands, "ment");
        assert_eq!(out[0], "x-mentions");
        // 同长时前缀胜（探针：删前缀加权即此处见红）
        let cands = ["xmentyy", "ment-xx"];
        assert_eq!(rank(&cands, "ment")[0], "ment-xx");
    }

    #[test]
    fn empty_query_keeps_all_short_first() {
        let cands = ["long/path/file.ts", "a.ts"];
        assert_eq!(rank(&cands, ""), vec!["a.ts", "long/path/file.ts"]);
    }

    // ── P-FUZZ 等价＋字位 ──────────────────────────────────────────────

    #[test]
    fn ascii_fast_path_equals_unicode_path() {
        // ★ 快径分叉即红：ASCII 下两路必须同分
        let pairs = [
            ("src/utils/mentions.ts", "ment"),
            ("x-mentions", "ment"),
            ("README.md", "read"),
            ("mentions-are-long-here", "ment"),
            ("a", "z"),
            ("AbC", "abc"),
        ];
        for (cand, q) in pairs {
            let lower_c = cand.to_lowercase();
            let lower_q = q.to_lowercase();
            assert_eq!(
                score_ascii(lower_c.as_bytes(), lower_q.as_bytes()),
                score_graphemes(&lower_c, &lower_q),
                "快径与通用路分叉：{cand}/{q}"
            );
        }
    }

    #[test]
    fn cjk_prefix_orders() {
        // 字位优先：CJK 同为多字节怀疑对象，前缀仍胜
        let cands = ["x中文文档", "中文说明"];
        assert_eq!(rank(&cands, "中文")[0], "中文说明");
        // 大小写归一（预分段一次，rank 内完成）
        let cands = ["README.md", "readme.txt"];
        assert_eq!(rank(&cands, "READ")[0], "README.md");
    }
}
