//! nt_skill_renames — 技能 slug 重命名迁移表 (吸收 `anthropics/claude-plugins-official`).
//! 2026-10-15 改名：`skill_renames` → `nt_skill_renames`（nt_ 前缀规约；
//! 原名在 451e438fc 系 staged 批次里漏了前缀，命名门棘轮变红。内容零改，只改名。）
//!
//! 上游模型: marketplace 条目的 `name` 是不可变 slug；重命名不可避免时在顶层
//! `renames` 表声明 `old → new`，加载器透明改写旧 slug（用户下次同步自动迁移）。
//! 本实现把该表收敛为 SkillEngine 的一个字段 + 全部按名查找的统一 choke point。
//!
//! 语义（与上游一致）:
//! - 空表 = 恒等函数，零行为变更（既有测试不受影响）。
//! - 单跳解析：只查一次表，不追链（`a→b, b→c` 时 `a` 得 `b`，不是 `c`）。
//! - 未登记 = 原样返回（未知≠缺席：调用方仍走原 "not found" 路径，不编造命中）。

use std::collections::HashMap;

use super::SkillEngine;
#[cfg(test)]
use super::SkillDocEntry;

impl SkillEngine {
    /// 注册一条重命名：旧 slug → 新 slug。覆盖同名旧条目（后注册为准）。
    /// 空串任一边直接拒绝（防脏数据进表）。
    pub fn register_rename(&mut self, old: impl Into<String>, new: impl Into<String>) -> Result<(), String> {
        let (old, new) = (old.into(), new.into());
        if old.is_empty() || new.is_empty() {
            return Err("rename endpoints must be non-empty".to_string());
        }
        if old == new {
            return Err("rename is identity (old == new)".to_string());
        }
        self.renames.insert(old, new);
        Ok(())
    }

    /// 解析技能名：命中迁移表返回新 slug，否则原样返回。
    /// 所有按名查找（get/activate/deactivate/uninstall）都经此函数，
    /// 即上游 "transparently rewrites the old slug" 的本地实现。
    pub fn resolve_skill_name<'a>(&'a self, name: &'a str) -> &'a str {
        self.renames.get(name).map(|s| s.as_str()).unwrap_or(name)
    }

    /// 当前迁移表快照（巡检/审计用）。返回 (old, new) 对。
    pub fn list_renames(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .renames
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        out.sort();
        out
    }
}

/// 迁移表本体：SkillEngine 的字段类型别名（语义标注用）。
pub type SkillRenameMap = HashMap<String, String>;

/// 构造一个最小 SkillDocEntry（测试脚手架；生产路径走 from_content）。
#[cfg(test)]
pub(crate) fn test_skill_entry(name: &str) -> SkillDocEntry {
    SkillDocEntry {
        name: name.to_string(),
        description: "rename test skill".to_string(),
        triggers: vec![],
        e8_modes: vec![],
        tools: vec![],
        hooks: vec![],
        priority: 50,
        path: std::path::PathBuf::from(format!("/tmp/__rename_test_{}", name)),
        content: format!("---\nname: {}\ndescription: rename test skill\n---\nbody", name),
        active: false,
        references: vec![],
        category: "general".to_string(),
        parent: String::new(),
        verified: false,
        source: String::new(),
        source_type: String::new(),
        source_hash: String::new(),
        version: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine_with(skill_name: &str) -> SkillEngine {
        let mut eng = SkillEngine::new(std::env::temp_dir().join(format!(
            "__rename_test_{}_{}",
            skill_name,
            std::process::id()
        )));
        eng.skills.push(test_skill_entry(skill_name));
        eng
    }

    #[test]
    fn empty_map_is_identity() {
        // 空表必须恒等：未登记的 slug 原样返回，不编造、不 panic。
        let eng = engine_with("some-skill");
        assert_eq!(eng.resolve_skill_name("some-skill"), "some-skill");
        assert_eq!(eng.resolve_skill_name("ghost"), "ghost");
    }

    #[test]
    fn registered_rename_resolves() {
        let mut eng = engine_with("new-slug");
        eng.register_rename("old-slug", "new-slug").unwrap();
        assert_eq!(eng.resolve_skill_name("old-slug"), "new-slug");
        // 未登记项不受影响
        assert_eq!(eng.resolve_skill_name("new-slug"), "new-slug");
        assert_eq!(eng.resolve_skill_name("other"), "other");
    }

    #[test]
    fn rename_rejects_empty_and_identity() {
        let mut eng = engine_with("s");
        assert!(eng.register_rename("", "new").is_err());
        assert!(eng.register_rename("old", "").is_err());
        assert!(eng.register_rename("same", "same").is_err());
        // 拒绝后表仍空：解析保持恒等（门必须能红：脏数据进不了表）
        assert_eq!(eng.resolve_skill_name("same"), "same");
    }

    #[test]
    fn single_hop_no_chain_chase() {
        // 上游语义：只查一次表。a→b 且 b→c 时，a 得 b。
        let mut eng = engine_with("c");
        eng.register_rename("a", "b").unwrap();
        eng.register_rename("b", "c").unwrap();
        assert_eq!(eng.resolve_skill_name("a"), "b");
    }

    #[test]
    fn activate_through_old_slug() {
        // 端到端门：注册迁移后，用旧 slug 能激活新 slug 下的技能。
        // 变异探针（删掉 activate_skill 内的解析行）必使本测试变红。
        let mut eng = engine_with("new-slug");
        assert!(eng.activate_skill("old-slug").is_err(), "未注册时旧 slug 必须 not found");
        eng.register_rename("old-slug", "new-slug").unwrap();
        eng.activate_skill("old-slug").unwrap();
        let got = eng.get_skill("new-slug").unwrap();
        assert!(got.active);
    }

    #[test]
    fn deactivate_and_lookup_through_old_slug() {
        let mut eng = engine_with("new-slug");
        eng.register_rename("old-slug", "new-slug").unwrap();
        eng.activate_skill("new-slug").unwrap();
        eng.deactivate_skill("old-slug").unwrap();
        assert!(!eng.get_skill("old-slug").unwrap().active);
        // list 快照可审计
        assert_eq!(
            eng.list_renames(),
            vec![("old-slug".to_string(), "new-slug".to_string())]
        );
    }
}
