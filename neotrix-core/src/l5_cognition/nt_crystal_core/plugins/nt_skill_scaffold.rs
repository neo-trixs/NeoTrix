//! NT-SKILL-SCAFFOLD — skill 脚手架构建（skill-creator 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯模板构建：SkillSpec → SKILL.md 骨架 + 名合法性检查。
//! 索引入库是 skill 引擎的事，不在本模块。无 unwrap / expect / panic.

/// skill 规格（调用方供给）。
#[derive(Debug, Clone, PartialEq)]
pub struct NtSkillSpec {
    pub name: String,
    pub description: String,
    pub triggers: Vec<String>,
}

/// 名合法性：非空 + kebab-case（小写字母/数字/`-`，首尾字母数字）。
pub fn nt_skill_name_ok(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let b = name.as_bytes();
    if !b[0].is_ascii_alphanumeric() || !b[b.len() - 1].is_ascii_alphanumeric() {
        return false;
    }
    b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-')
}

/// 构建 SKILL.md 骨架；名非法 ⇒ `None`。
pub fn nt_scaffold_build(spec: &NtSkillSpec) -> Option<String> {
    if !nt_skill_name_ok(&spec.name) || spec.description.trim().is_empty() {
        return None;
    }
    let triggers = spec.triggers.join(", ");
    Some(format!(
        "---\nname: \"{name}\"\ndescription: \"{desc}\"\ntriggers: {triggers}\n---\n\n# {name}\n\n<!-- 目的 / 流程 / 验证，三段必填 -->\n",
        name = spec.name,
        desc = spec.description,
        triggers = triggers,
    ))
}

/// 热插拔标记：skill 脚手架。
pub struct NtSkillScaffoldPlugin;

impl super::nt_plugin::CrystalPlugin for NtSkillScaffoldPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_skill_scaffold"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "integration"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["scaffold_build", "name_validate"]
    }
    fn speculation_safe(&self) -> bool {
        true
    }
    fn fan_out_safe(&self) -> bool {
        true
    }
    fn tool_quota(&self) -> u32 {
        20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_name_validate() {
        assert!(nt_skill_name_ok("tdd-loop2"));
        assert!(!nt_skill_name_ok(""));
        assert!(!nt_skill_name_ok("-bad"));
        assert!(!nt_skill_name_ok("has space"));
        assert!(!nt_skill_name_ok("under_score"));
    }

    #[test]
    fn test_scaffold_builds_or_refuses() {
        let spec = NtSkillSpec {
            name: "x-y".into(),
            description: "d".into(),
            triggers: vec!["a".into(), "b".into()],
        };
        let md = nt_scaffold_build(&spec).expect("合法规格必须出骨架");
        assert!(md.contains("name: \"x-y\""));
        assert!(md.contains("triggers: a, b"));
        let bad = NtSkillSpec {
            name: "bad name".into(),
            description: "d".into(),
            triggers: vec![],
        };
        assert!(nt_scaffold_build(&bad).is_none());
    }
}
