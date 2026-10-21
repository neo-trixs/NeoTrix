//! SKILL.md frontmatter 共享解析器（`nt_` 命名门合规）。
//!
//! # 为什么收在这里
//! `neotrix-core`（`skill_loader.rs` legacy 描述抽取）与
//! `neotrix-gateway`（`skill_registry.rs` 全量 frontmatter 解析）各手写了一套
//! `---` 围栏切分 + `key: value` 行解析。两套语义相同（同目录 SKILL.md 文件），
//! 分叉只会制造"同文件两处读出不同元数据"的漂移。故唯一实现收至两 crate
//! 共同依赖的 `neotrix-types`，两边只保留各自的**查询语义**
//! （触发匹配 vs 扫描/激活——机制不同，不合）。
//!
//! # 行为契约（从 gateway 原实现逐字迁移，测试同迁）
//! - 无 `---` 开头 → 空 frontmatter + 全文作 body；
//! - `key: value` 行解析，值去两侧引号；`tags`/`depends` 按逗号切分；
//! - 未知键进 `metadata`；空行/`#` 注释行跳过；
//! - **YAML 块标量**（`>` / `>-` / `|` / `|-`）：值不是字面量，而是其后所有
//!   缩进行的内容（`>` 折叠、`|` 字面、`-` 结尾去末尾换行）。
//!   语义与 `neotrix-neobot::nt_skills` 的同名实现**逐字对齐**（两边读同一个
//!   SKILL.md ⇒ 描述不能一个是一串符号、另一个是正文）。
//!   边界：只认这四种形态；`>+` / `|+`（keep chomping）当普通值处理
//!   （近似，不做 YAML 全部 chomping 语义）。

use std::collections::HashMap;

/// Parsed frontmatter from SKILL.md
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct SkillFrontmatter {
    /// Skill name
    pub name: Option<String>,
    /// Skill version
    pub version: Option<String>,
    /// Skill description
    pub description: Option<String>,
    /// Skill author
    pub author: Option<String>,
    /// Skill tags
    pub tags: Vec<String>,
    /// Skill dependencies (other skills)
    pub depends: Vec<String>,
    /// Custom metadata
    pub metadata: HashMap<String, String>,
}

/// Split `---` fenced frontmatter from body.
///
/// Returns `None` when the content does not start with a `---` fence or the
/// closing fence is missing — this is the single shared implementation of the
/// fence indexing both former hand-rolled parsers duplicated.
pub fn split_skill_frontmatter(content: &str) -> Option<(&str, &str)> {
    // `strip_prefix` 与旧的 `starts_with("---")` + `content[3..]` 逐字节等价；
    // 前缀不存在或收尾围栏缺失时都返回 `None`（与旧实现同）。
    let rest = content.strip_prefix("---")?;
    let end_idx = rest.find("---")?;
    let fm = &rest[..end_idx];
    let body = rest[end_idx + 3..].trim();
    Some((fm, body))
}
/// Parse `SKILL.md` content into `(frontmatter, body)`.
///
/// Simple YAML-subset parsing (avoids a yaml dependency); see module docs
/// for the exact contract.
pub fn parse_skill_md(content: &str) -> (SkillFrontmatter, String) {
    let mut frontmatter = SkillFrontmatter::default();
    let mut body = content.to_string();

    // Check for YAML frontmatter
    if let Some((frontmatter_str, rest)) = split_skill_frontmatter(content) {
        body = rest.to_string();

        // Simple YAML parsing (avoid dependency on yaml crate)
        // 逐行扫；遇到块标量头（`>` / `>-` / `|` / `|-`）时，把其后所有
        // 缩进行吃进来当该键的值（不是字面量）。
        let lines: Vec<&str> = frontmatter_str.lines().collect();
        let mut idx = 0usize;
        while idx < lines.len() {
            let line = lines[idx].trim();
            if line.is_empty() || line.starts_with('#') {
                idx += 1;
                continue;
            }

            if let Some((key, value)) = line.split_once(':') {
                let key = key.trim();
                let value = value.trim();

                if let Some(kind) = block_kind(value) {
                    let (block_lines, consumed) = take_block(&lines[idx + 1..]);
                    let rendered = render_block(&block_lines, kind);
                    match key {
                        "name" => frontmatter.name = Some(rendered),
                        "version" => frontmatter.version = Some(rendered),
                        "description" => frontmatter.description = Some(rendered),
                        "author" => frontmatter.author = Some(rendered),
                        _ => {
                            frontmatter.metadata.insert(key.to_string(), rendered);
                        }
                    }
                    idx += 1 + consumed;
                    continue;
                }

                let value = value.trim_matches('"').trim_matches('\'');
                match key {
                    "name" => frontmatter.name = Some(value.to_string()),
                    "version" => frontmatter.version = Some(value.to_string()),
                    "description" => {
                        frontmatter.description = Some(value.to_string());
                    }
                    "author" => frontmatter.author = Some(value.to_string()),
                    "tags" => {
                        frontmatter.tags = value
                            .split(',')
                            .map(|t| t.trim().to_string())
                            .filter(|t| !t.is_empty())
                            .collect();
                    }
                    "depends" => {
                        frontmatter.depends = value
                            .split(',')
                            .map(|d| d.trim().to_string())
                            .filter(|d| !d.is_empty())
                            .collect();
                    }
                    _ => {
                        frontmatter
                            .metadata
                            .insert(key.to_string(), value.to_string());
                    }
                }
            }
            idx += 1;
        }
    }

    (frontmatter, body)
}

/// YAML 块标量的两种接法（折叠 / 字面）与末尾换行处理（strip / clip）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    /// `>`：相邻非空行折成空格，空行折成换行；末尾留一个换行。
    Folded,
    /// `>-`：同折叠，但去掉末尾换行。
    FoldedStrip,
    /// `|`：行间一律换行；末尾留一个换行。
    Literal,
    /// `|-`：同字面，但去掉末尾换行。
    LiteralStrip,
}

/// 值是不是块标量头（只认 `>` / `>-` / `|` / `|-` 四种；别的写法当普通值）。
fn block_kind(value: &str) -> Option<BlockKind> {
    match value {
        ">" => Some(BlockKind::Folded),
        ">-" => Some(BlockKind::FoldedStrip),
        "|" => Some(BlockKind::Literal),
        "|-" => Some(BlockKind::LiteralStrip),
        _ => None,
    }
}

/// 取块标量的内容行：其后所有缩进行与空行，直到下一个顶格行为止。
///
/// 返回内容行与已消费的行数（调用方据此继续扫顶格键）。
fn take_block(rest: &[&str]) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    let mut consumed = 0usize;
    for line in rest {
        if line.trim().is_empty() || line.starts_with([' ', '\t']) {
            out.push((*line).to_owned());
            consumed += 1;
            continue;
        }
        break;
    }
    (out, consumed)
}

/// 去掉块内容行的公共缩进（缩进量取首个非空行；比它更深的缩进保留）。
fn strip_block_indent(lines: &[String]) -> Vec<String> {
    let indent = lines
        .iter()
        .find(|line| !line.trim().is_empty())
        .map(|line| line.chars().take_while(|c| *c == ' ' || *c == '\t').count())
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| strip_prefix_ws(line, indent))
        .collect()
}

/// 去掉行首至多 `count` 个空白字符。
fn strip_prefix_ws(line: &str, count: usize) -> String {
    let mut rest = line;
    let mut removed = 0usize;
    while removed < count {
        if let Some(next) = rest.strip_prefix(' ') {
            rest = next;
        } else if let Some(next) = rest.strip_prefix('\t') {
            rest = next;
        } else {
            break;
        }
        removed += 1;
    }
    rest.to_owned()
}

/// 块标量内容渲染：折叠/字面两种接法，再按有没有 `-` 决定末尾换行。
fn render_block(lines: &[String], kind: BlockKind) -> String {
    let stripped = strip_block_indent(lines);
    let mut out = String::new();
    match kind {
        BlockKind::Literal | BlockKind::LiteralStrip => {
            for (i, line) in stripped.iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                }
                out.push_str(line.trim_end());
            }
        }
        BlockKind::Folded | BlockKind::FoldedStrip => {
            let mut breaks = 0usize;
            for line in stripped.iter() {
                if line.trim().is_empty() {
                    breaks += 1;
                    continue;
                }
                if breaks > 0 {
                    for _ in 0..breaks {
                        out.push('\n');
                    }
                    breaks = 0;
                } else if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(line.trim_end());
            }
        }
    }
    match kind {
        // 无 `-`：留一个末尾换行；带 `-`：去掉末尾换行。
        BlockKind::Folded | BlockKind::Literal => {
            if !out.ends_with('\n') {
                out.push('\n');
            }
        }
        BlockKind::FoldedStrip | BlockKind::LiteralStrip => {
            while out.ends_with('\n') {
                out.pop();
            }
        }
    }
    out
}

/// Legacy 兼容：仅取 `description`，frontmatter 缺失时回退逐行扫描。
///
/// `skill_loader.rs::extract_description_legacy` 的逐字迁移（经共享围栏）：
/// fence 分支无前导 trim、去双引号、找到即返（含空）；回退分支不去引号。
pub fn extract_skill_description(content: &str) -> String {
    // Try YAML frontmatter first
    if let Some((frontmatter, _)) = split_skill_frontmatter(content) {
        for line in frontmatter.lines() {
            if let Some(val) = line.strip_prefix("description:") {
                return val.trim().to_string().trim_matches('"').to_string();
            }
        }
    }
    // Fallback to line-by-line
    for line in content.lines() {
        if let Some(val) = line.strip_prefix("description:") {
            return val.trim().to_string();
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_skill_md_with_frontmatter() {
        let content = r#"---
name: test-skill
version: 1.0.0
description: A test skill
author: Test Author
tags: test, example
---

# Test Skill

This is a test skill content.
"#;

        let (frontmatter, body) = parse_skill_md(content);
        assert_eq!(frontmatter.name, Some("test-skill".to_string()));
        assert_eq!(frontmatter.version, Some("1.0.0".to_string()));
        assert_eq!(frontmatter.description, Some("A test skill".to_string()));
        assert_eq!(frontmatter.author, Some("Test Author".to_string()));
        assert_eq!(frontmatter.tags, vec!["test", "example"]);
        assert!(body.contains("This is a test skill content."));
    }

    #[test]
    fn test_parse_skill_md_without_frontmatter() {
        let content = "# Test Skill\n\nThis is a test skill without frontmatter.\n";

        let (frontmatter, body) = parse_skill_md(content);
        assert!(frontmatter.name.is_none());
        assert!(body.contains("This is a test skill without frontmatter."));
    }

    #[test]
    fn test_block_scalar_description_reads_content_not_marker() {
        // `description: >-` 必须是**内容**，不是字面量 ">-"。
        let content = "---\nname: folded\ndescription: >-\n  第一行\n  第二行\n---\n\n正文\n";
        let (frontmatter, _body) = parse_skill_md(content);
        assert_eq!(
            frontmatter.description,
            Some("第一行 第二行".to_string()),
            "折叠块标量应读到内容"
        );

        // 字面块：保留换行；`-` 去掉末尾换行。
        let literal = "---\ndescription: |-\n  行一\n  行二\n---\n";
        let (frontmatter, _body) = parse_skill_md(literal);
        assert_eq!(frontmatter.description, Some("行一\n行二".to_string()));

        // 无 `-` 的字面块：末尾留一个换行。
        let clipped = "---\ndescription: |\n  行一\n  行二\n---\n";
        let (frontmatter, _body) = parse_skill_md(clipped);
        assert_eq!(frontmatter.description, Some("行一\n行二\n".to_string()));

        // 块之后还有顶格键 ⇒ 块只吃缩进行，后面的键照常解析。
        let after = "---\ndescription: >-\n  描述\nauthor: 我\n---\n";
        let (frontmatter, _body) = parse_skill_md(after);
        assert_eq!(frontmatter.description, Some("描述".to_string()));
        assert_eq!(frontmatter.author, Some("我".to_string()));

        // 变异点：把 `block_kind` 恒返回 None（摘掉块标量支持）⇒ 上一条断言必须红
        // （那时 description 会变成字面量 ">-"）。
    }

    #[test]
    fn test_extract_skill_description_legacy_semantics() {
        // frontmatter 分支：去引号
        let quoted = "---\ndescription: \"Quoted desc\"\n---\n# T";
        assert_eq!(extract_skill_description(quoted), "Quoted desc");
        // 回退分支：不去引号（原语义保留）
        let bare = "# T\ndescription: Bare desc";
        assert_eq!(extract_skill_description(bare), "Bare desc");
        // 空
        assert_eq!(extract_skill_description("# T\nnope"), "");
    }
}
