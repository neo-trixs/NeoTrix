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
//! - 未知键进 `metadata`；空行/`#` 注释行跳过。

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
            for line in frontmatter_str.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }

                if let Some((key, value)) = line.split_once(':') {
                    let key = key.trim();
                    let value = value.trim().trim_matches('"').trim_matches('\'');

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
            }
    }

    (frontmatter, body)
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
