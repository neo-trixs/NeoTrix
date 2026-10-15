//! NT-SKILL-LOADER — skill 就绪表（skill 懒加载熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯就绪账： manifest 登记 + 版本 + 加载计数（`read_skill` 触发时调用方
//! 递增）。实际文件装载是引擎的事，不在本模块。无 unwrap / expect / panic.

use std::collections::HashMap;

/// 单 skill 就绪记录。
#[derive(Debug, Clone, PartialEq)]
pub struct NtSkillReadiness {
    pub name: String,
    pub version: String,
    pub loads: u64,
    pub ready: bool,
}

/// 就绪表。
#[derive(Debug, Default)]
pub struct NtSkillLoader {
    table: HashMap<String, NtSkillReadiness>,
}

impl NtSkillLoader {
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记 manifest（名非法/版本空 ⇒ `false`，不入库）。
    pub fn register(&mut self, name: &str, version: &str) -> bool {
        if name.trim().is_empty() || version.trim().is_empty() {
            return false;
        }
        self.table
            .entry(name.to_string())
            .or_insert(NtSkillReadiness {
                name: name.to_string(),
                version: version.to_string(),
                loads: 0,
                ready: true,
            });
        true
    }

    /// 标记一次懒加载（未登记 ⇒ `false`）。
    pub fn note_load(&mut self, name: &str) -> bool {
        match self.table.get_mut(name) {
            Some(r) => {
                r.loads += 1;
                true
            }
            None => false,
        }
    }

    /// 就绪查询（未登记 ⇒ `None`）。
    pub fn readiness(&self, name: &str) -> Option<&NtSkillReadiness> {
        self.table.get(name)
    }
}

/// 热插拔标记：skill 加载器。
pub struct NtSkillLoaderPlugin;

impl super::nt_plugin::CrystalPlugin for NtSkillLoaderPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_skill_loader"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "integration"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["skill_register", "load_account"]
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
    fn test_register_and_account() {
        let mut l = NtSkillLoader::new();
        assert!(l.register("tdd", "1.0.0"));
        assert!(!l.register("", "1.0.0"));
        assert!(!l.register("x", ""));
        assert!(l.note_load("tdd"));
        assert!(!l.note_load("ghost"));
        let r = l.readiness("tdd").expect("已登记必须可查");
        assert_eq!(r.loads, 1);
        assert!(r.ready);
        assert!(l.readiness("ghost").is_none());
    }
}
