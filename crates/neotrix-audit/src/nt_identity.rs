//! `nt_identity` — 行号无关 finding 身份.
//!
//! 对标 `internal/session/compare.go:25-134`:
//! `findingKey = normalizePath(path) | lower(category) | normalizeSnippet`,
//! 空白塌缩, **故意不用行号**以抗漂移; 外加 sha256 指纹
//! (SARIF `partialFingerprints`, 用 `existing_code` 不用 prose).

use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

use crate::nt_finding::AuditFinding;

/// 路径归一: 反斜杠转斜杠 + 去 `./` 前缀 + 小写比较键.
pub fn normalize_path(path: &str) -> String {
    let slashed = path.replace('\\', "/");
    let trimmed = slashed.trim_start_matches("./");
    trimmed.to_owned()
}

/// 片段归一: 空白塌缩 (OCR `normalizeSnippet` 同语义).
pub fn normalize_snippet(snippet: &str) -> String {
    snippet.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ── 语义内容泄漏键 ────────────────────────────────────────────────────────
// 吸收自 `Joe-rq/ReJev`（MIT）`src/data/render.py:38-46`：
//
// ```python
// def normalized(text): return " ".join(re.findall(r"\w+",
//         unicodedata.normalize("NFKC", text).casefold()))
// def statehash(state):  return hashlib.sha256(normalized(text).encode()).hexdigest()
// ```
//
// **它回答的问题不是「这两条 finding 一样吗」（那是 `finding_key`），而是**
// 「这两条**内容**是不是同一个东西 —— 即 holdout 里的样本有没有混进训练集」。
//
// ⛔ 为什么不能用 `finding_key` 代替：它带 `path` 与 `category`。
// 同一段代码换个路径就是不同 key ⇒ 泄漏检测会**漏报**（最危险的失败方向）。
// 泄漏检测要的是**内容身份**，与它出现在哪无关。
//
// 为什么 NFKC + casefold + 词切分三层都要：NFKC 把全角/兼容字形折叠
// （`Ｆoo` ≡ `Foo`，全角括号 ≡ 半角）；casefold 抗大小写；词切分让
/// `let x = 1;` 与 `let  x=1;` 同键 —— 与既有 `normalize_snippet`
// 的「空白塌缩」同一个目标，但用 `\w+` 额外丢掉标点差异。

/// 语义归一: NFKC → casefold → 词切分 → 空格连接.
///
/// `normalize_snippet` 的语义版，但抗**字符集与标点**差异而不只是空白。
pub fn normalize_content(content: &str) -> String {
    let folded: String = content.nfkc().collect::<String>().to_lowercase();
    folded
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// 语义内容键 `sha256(normalize_content(..))` (hex) —— 泄漏检测的**主键**.
///
/// 用 sha256 而非直接存归一文本：归一文本可能很长，键要能进集合/索引。
pub fn content_leak_key(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(normalize_content(content).as_bytes());
    format!("{:x}", hasher.finalize())
}

/// 两个 `AuditFinding` 的**内容**是否同一（忽略 path / 行号 / 空白 / 全角）。
pub fn same_content(a: &AuditFinding, b: &AuditFinding) -> bool {
    content_leak_key(&semantic_payload(a)) == content_leak_key(&semantic_payload(b))
}

/// finding 的语义载荷：有代码取代码，否则取描述 —— 与 `finding_key` 同策略。
fn semantic_payload(f: &AuditFinding) -> String {
    if f.existing_code.trim().is_empty() {
        normalize_snippet(&f.content)
    } else {
        normalize_snippet(&f.existing_code)
    }
}

/// 跨两个集合的**内容泄漏**：`left` 里出现在 `right` 中的内容键。
///
/// 用途：holdout vs train 的污染检测（ReJev `cross_split_check` 的核心断言：
/// `assert not tr_states & ho_states`）。返回**排序去重**后的键，便于落盘取证。
///
/// ⛔ 只报内容键，不报原文：泄漏报告本身不该再复制一遍泄漏的内容。
pub fn detect_content_leak<'a, I, J>(left: I, right: J) -> Vec<String>
where
    I: IntoIterator<Item = &'a str>,
    J: IntoIterator<Item = &'a str>,
{
    let right_keys: std::collections::BTreeSet<String> =
        right.into_iter().map(content_leak_key).collect();
    let mut hits: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for item in left {
        let key = content_leak_key(item);
        if right_keys.contains(&key) {
            hits.insert(key);
        }
    }
    hits.into_iter().collect()
}

/// finding 身份键 — 身份演进不影响外部 alert 身份
/// (OCR `compare.go:82-86` 注释: 内部去重身份可演进).
pub fn finding_key(finding: &AuditFinding) -> String {
    let snippet = if finding.existing_code.trim().is_empty() {
        normalize_snippet(&finding.content)
    } else {
        normalize_snippet(&finding.existing_code)
    };
    format!(
        "{}|{}|{}",
        normalize_path(&finding.path).to_ascii_lowercase(),
        finding.category.as_str(),
        snippet
    )
}

/// 稳定指纹 `sha256(path|category|snippet)` (hex).
pub fn finding_fingerprint(finding: &AuditFinding) -> String {
    let mut hasher = Sha256::new();
    hasher.update(finding_key(finding).as_bytes());
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::{finding_fingerprint, finding_key};
    use crate::nt_finding::{AuditFinding, Category, Severity};

    fn finding(path: &str, code: &str, start: u32) -> AuditFinding {
        AuditFinding {
            path: path.to_owned(),
            category: Category::Bug,
            severity: Severity::High,
            content: "x".to_owned(),
            suggestion: String::new(),
            existing_code: code.to_owned(),
            start_line: start,
            end_line: start + 2,
        }
    }

    #[test]
    fn key_ignores_line_drift() {
        let before = finding("src/a.rs", "let x = 1;", 10);
        let after = finding("src/a.rs", "let  x  =  1;", 47);
        assert_eq!(finding_key(&before), finding_key(&after));
        assert_eq!(finding_fingerprint(&before), finding_fingerprint(&after));
    }

    #[test]
    fn key_separates_paths_and_categories() {
        let base = finding("src/a.rs", "let x = 1;", 10);
        let mut other_path = base.clone();
        other_path.path = "src/b.rs".to_owned();
        assert_ne!(finding_key(&base), finding_key(&other_path));
    }

    #[test]
    fn content_key_collapses_case_width_and_punctuation() {
        use super::{content_leak_key, normalize_content};
        // NFKC: 全角 Ｆ/（/： 与半角等价
        assert_eq!(normalize_content("Ｆoo（bar）"), normalize_content("foo(bar)"));
        // casefold
        assert_eq!(normalize_content("Foo BAR"), normalize_content("foo bar"));
        // 标点差异
        assert_eq!(normalize_content("let x = 1;"), normalize_content("let x=1"));
        // 全链：空格 + 全角 + 大小写 + 标点 一起变，键必须不变
        let a = content_leak_key("  Ｌｅｔ　ｘ　＝　１；");
        let b = content_leak_key("let x=1");
        assert_eq!(a, b, "NFKC+casefold+词切分必须合成同一个键");
    }

    #[test]
    fn content_key_is_sensitive_to_real_token_differences() {
        use super::content_leak_key;
        // ⛔ 归一不能把不同的东西抹成同一个键（那会制造假泄漏）。
        assert_ne!(content_leak_key("let x = 1;"), content_leak_key("let x = 2;"));
        assert_ne!(content_leak_key("foo bar"), content_leak_key("foo baz"));
        // 顺序不同 = 不同内容
        assert_ne!(content_leak_key("a b c"), content_leak_key("c b a"));
    }

    #[test]
    fn same_content_ignores_path_which_finding_key_does_not() {
        use super::same_content;
        let mut a = finding("src/alpha.rs", "let x = 1;", 10);
        let mut b = finding("src/beta.rs", "let  Ｘ  =  1", 900);
        // finding_key 因为 path 不同而不同
        assert_ne!(super::finding_key(&a), super::finding_key(&b));
        // 但内容是同一段 ⇒ 泄漏检测必须认出来
        assert!(same_content(&a, &b), "换路径换行号换全角仍是同一段代码");
        a.path = String::new();
        b.path = String::new();
    }

    #[test]
    fn detect_content_leak_finds_nothing_on_disjoint_sets() {
        use super::detect_content_leak;
        let train = ["fn alpha() {}", "fn beta() {}"];
        let holdout = ["fn gamma() {}", "fn delta() {}"];
        assert!(detect_content_leak(holdout, train).is_empty());
    }

    #[test]
    fn detect_content_leak_catches_a_masked_contamination() {
        use super::detect_content_leak;
        // ⛔ 这正是要用语义键的理由：污染品被全角/空白/大小小改写过，
        // 按字节比发现不了。
        let train = ["let secret = \"hunter2\";"];
        let holdout = ["ＬＥＴ　ＳＥＣＲＥＴ ＝  \"HUNTER2\"；"];
        let hits = detect_content_leak(holdout, train);
        assert_eq!(hits.len(), 1, "必须抓到 1 条，实际 {:?}", hits);
        // ⛔ 且只报键，不复制原文
        assert_eq!(hits[0].len(), 64, "泄漏报告只带键（sha256 hex）");
    }
}
