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
pub fn fuzzy_score(candidate: &str, query: &str) -> Option<u32> {
    if query.is_empty() {
        return Some(candidate.len() as u32);
    }
    let cand = candidate.to_lowercase();
    let q: Vec<char> = query.to_lowercase().chars().collect();
    let c: Vec<char> = cand.chars().collect();
    // 子序列匹配，记命中位
    let mut hits: Vec<usize> = Vec::new();
    let mut j = 0;
    for (i, ch) in c.iter().enumerate() {
        if j < q.len() && *ch == q[j] {
            hits.push(i);
            j += 1;
        }
    }
    if j != q.len() {
        return None;
    }
    let mut score = cand.len() as u32;
    // 前缀命中
    if hits.first() == Some(&0) {
        score = score.saturating_sub(10);
    }
    // 边界命中（首命中落在分隔符后）
    if let Some(&first) = hits.first() {
        if first > 0 {
            let prev = c[first - 1];
            if matches!(prev, '/' | '_' | '-' | '.' | '\\') {
                score = score.saturating_sub(5);
            }
        }
    }
    Some(score)
}

/// 排序：有分者按分升序（稳定保序），无分者剔除。
pub fn rank<'a>(candidates: &[&'a str], query: &str) -> Vec<&'a str> {
    let mut scored: Vec<(u32, usize, &'a str)> = Vec::new();
    for (i, cand) in candidates.iter().enumerate() {
        if let Some(s) = fuzzy_score(cand, query) {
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
}
