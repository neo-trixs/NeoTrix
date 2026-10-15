//! # nt_neocode_skill —— skill 消解纯表（CC-H6，政策簇）
//!
//! ## 吸收来源
//!
//! Claude Code skills 文档（`code.claude.com/docs/en/skills`，proprietary 本体，
//! 只取公开文档的机制形状，零逐字复制）：
//!
//! - 落点 7 级：enterprise＞personal＞project＋nested＋`--add-dir`＋plugin＋claude.ai；
//! - 消解：enterprise 压 personal 压 project；个人 skill 替换同名 bundled
//!   （**替不掉别名**）；project-root vs nested 并存（目录限定调用）；
//!   plugin 命名空间隔离；skill 胜 `.claude/commands/` 同名；
//!   大小写/空白/不可见字符归一；
//! - 可移植子集（Agent Skills 开放标准）仅 6 字段：
//!   `name/description/license/compatibility/metadata/allowed-tools`。
//!
//! ## 与 neobot `nt_skills` 的关系（单主表 D1）
//!
//! 解析（frontmatter 双形状＋jail 拒）归 neobot `nt_skills` —— 本模块
//! **不重写解析器**，只做消解（给定候选名＋来源，回答"裸 `/name` 跑谁"）。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// skill 来源（rank 小者胜；`Plugin` 自成命名空间，不参与裸名竞争）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillScope {
    Enterprise,
    Personal,
    Project,
    Nested,
    Plugin,
    Synced,
}

impl SkillScope {
    /// 消解优先级（小胜）。`Plugin` 返回 `None` —— 命名空间隔离，
    /// 不与裸名同场（`resolve_primary` 直接跳过）。
    pub fn rank(self) -> Option<u8> {
        match self {
            SkillScope::Enterprise => Some(0),
            SkillScope::Personal => Some(1),
            SkillScope::Project => Some(2),
            SkillScope::Nested => Some(3),
            SkillScope::Plugin => None,
            SkillScope::Synced => Some(4),
        }
    }
}

/// 一个候选 skill（解析侧给名＋来源，消解侧只看这两项）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillCandidate<'a> {
    pub scope: SkillScope,
    pub name: &'a str,
}

/// 名归一：小写＋去全部 ASCII 空白。
///
/// ⚠️ 边界：零宽/全角等不可见字符**不处理** —— 无 unicode 表依赖，
/// 归一不了的即视为不同名（宁可并存，不许误替）。调用方如需全归一，
/// 先行规范化再入本表。
pub fn normalize_skill_name(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// 裸 `/name` 跑谁：在同名候选中取 rank 最小者；同 rank 取首个。
///
/// `Plugin` 候选直接跳过（命名空间隔离，须用 `/plugin:name`）。
/// 空集 ⇒ `None`。返回下标（调用方自取，避免生命周期纠缠）。
pub fn resolve_primary(candidates: &[SkillCandidate<'_>], name: &str) -> Option<usize> {
    let want = normalize_skill_name(name);
    let mut best: Option<(u8, usize)> = None;
    for (i, c) in candidates.iter().enumerate() {
        let rank = match c.scope.rank() {
            Some(r) => r,
            None => continue,
        };
        if normalize_skill_name(c.name) != want {
            continue;
        }
        match best {
            Some((br, _)) if br <= rank => {}
            _ => best = Some((rank, i)),
        }
    }
    best.map(|(_, i)| i)
}

/// bundled 被替否＋存活别名：本地同名 skill 替换 bundled 本体，
/// 但**替不掉它的别名**；本地连别名都占了，别名才死。
///
/// 返回 `(replaced, surviving_aliases)`。
pub fn bundled_shadowed(
    bundled_name: &str,
    bundled_aliases: &[&str],
    local_names: &[&str],
) -> (bool, Vec<String>) {
    let want = normalize_skill_name(bundled_name);
    let locals: Vec<String> = local_names.iter().map(|s| normalize_skill_name(s)).collect();
    let replaced = locals.iter().any(|l| *l == want);
    let surviving: Vec<String> = bundled_aliases
        .iter()
        .filter(|a| !locals.contains(&normalize_skill_name(a)))
        .map(|s| s.to_string())
        .collect();
    (replaced, surviving)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_rank_order() {
        assert!(SkillScope::Enterprise.rank() < SkillScope::Personal.rank());
        assert!(SkillScope::Personal.rank() < SkillScope::Project.rank());
        assert!(SkillScope::Project.rank() < SkillScope::Nested.rank());
        assert!(SkillScope::Nested.rank() < SkillScope::Synced.rank());
        assert_eq!(SkillScope::Plugin.rank(), None, "插件自成命名空间");
    }

    #[test]
    fn enterprise_beats_personal_beats_project() {
        // ★ 变异探针：rank 换位即红
        let cs = [
            SkillCandidate { scope: SkillScope::Project, name: "deploy" },
            SkillCandidate { scope: SkillScope::Personal, name: "deploy" },
            SkillCandidate { scope: SkillScope::Enterprise, name: "deploy" },
        ];
        assert_eq!(resolve_primary(&cs, "deploy"), Some(2));
        assert_eq!(resolve_primary(&cs, "/deploy"), None, "斜杠不是名的一部分");
    }

    #[test]
    fn plugin_excluded_from_bare_name() {
        let cs = [
            SkillCandidate { scope: SkillScope::Plugin, name: "review" },
        ];
        assert_eq!(resolve_primary(&cs, "review"), None);
        // 命名空间候选＋本地同名：本地胜，插件仍在（互不干扰不断言此处）
        let cs2 = [
            SkillCandidate { scope: SkillScope::Plugin, name: "review" },
            SkillCandidate { scope: SkillScope::Project, name: "review" },
        ];
        assert_eq!(resolve_primary(&cs2, "review"), Some(1));
    }

    #[test]
    fn nested_loses_to_project_root() {
        // ★ project-root vs nested 并存：裸名跑 root（nested 走目录限定调用）
        let cs = [
            SkillCandidate { scope: SkillScope::Nested, name: "deploy" },
            SkillCandidate { scope: SkillScope::Project, name: "deploy" },
        ];
        assert_eq!(resolve_primary(&cs, "deploy"), Some(1));
    }

    #[test]
    fn name_normalization() {
        assert_eq!(normalize_skill_name("Deploy"), "deploy");
        assert_eq!(normalize_skill_name("  code review "), "codereview");
        let cs = [SkillCandidate { scope: SkillScope::Project, name: "Commit" }];
        assert_eq!(resolve_primary(&cs, "commit"), Some(0));
        assert!(normalize_skill_name("a\u{200b}b") != "ab", "零宽不断言归一：并存");
    }

    #[test]
    fn bundled_replace_keeps_aliases() {
        // ★ 个人 skill 替本体，不替别名
        let (replaced, surviving) = bundled_shadowed("code-review", &["review"], &["code-review"]);
        assert!(replaced);
        assert_eq!(surviving, vec!["review".to_string()]);
        // 本地连别名都占了：别名死
        let (replaced2, surviving2) =
            bundled_shadowed("code-review", &["review"], &["code-review", "review"]);
        assert!(replaced2);
        assert!(surviving2.is_empty());
        // 本地无关：本体不替
        let (replaced3, surviving3) = bundled_shadowed("code-review", &["review"], &["deploy"]);
        assert!(!replaced3);
        assert_eq!(surviving3, vec!["review".to_string()]);
    }

    #[test]
    fn empty_candidates_resolve_none() {
        let cs: [SkillCandidate<'_>; 0] = [];
        assert_eq!(resolve_primary(&cs, "deploy"), None);
    }
}
