//!
//! 技能注册表（Skill Registry）—— 熔炼自 emilkowalski/skills / huashu-design / t3dotgg/tstack。
//!
//! 动态技能组合、模块化能力装配、运行时加载。
//! 与 `crate::skill_registry::SkillRegistry`（L3 路由门面）**职责不同**：本表管
//! 「技能组合与执行顺序」（管线装配），L3 门面管「触发词 → 技能文件匹配」。
//! 二者不重叠，无符号冲突（本表类型为私有的 `SkillRegistry` / 公开的 `NtSkillRegistry`）。

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// 技能定义。
#[derive(Clone, Debug)]
pub struct SkillDefinition {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub requires: Vec<String>,
    pub provides: Vec<String>,
    pub enabled: bool,
}

/// 技能组合（管线）。
#[derive(Clone, Debug)]
pub struct SkillComposition {
    pub id: String,
    pub skills: Vec<String>,
    pub pipeline: Vec<CompositionStep>,
}

/// 组合中的一个步骤。
#[derive(Clone, Debug)]
pub struct CompositionStep {
    pub skill_id: String,
    pub order: usize,
    pub params: serde_json::Value,
}

/// 进程内单例（`OnceLock` 保障只初始化一次，R-P1 零 unsafe）。
static SKILL_REGISTRY: OnceLock<Arc<Mutex<SkillRegistry>>> = OnceLock::new();

#[derive(Default)]
pub struct SkillRegistry {
    skills: HashMap<String, SkillDefinition>,
    compositions: HashMap<String, SkillComposition>,
}

impl SkillRegistry {
    /// 已注册技能数（只读探针，供门/测试消费）。
    pub fn skill_count(&self) -> usize {
        self.skills.len()
    }

    /// 已注册组合数（只读探针）。
    pub fn composition_count(&self) -> usize {
        self.compositions.len()
    }
}

/// 技能注册表门面。
pub struct NtSkillRegistry;

impl NtSkillRegistry {
    /// 取单例。
    pub fn instance() -> Arc<Mutex<SkillRegistry>> {
        SKILL_REGISTRY
            .get_or_init(|| Arc::new(Mutex::new(SkillRegistry::default())))
            .clone()
    }

    /// 注册一个技能（同 id 覆盖）。
    pub fn register(skill: SkillDefinition) -> Result<(), String> {
        let instance = Self::instance();
        let mut reg = instance.lock().map_err(|e| e.to_string())?;
        reg.skills.insert(skill.id.clone(), skill);
        Ok(())
    }

    /// 取一个技能。
    pub fn get(id: &str) -> Option<SkillDefinition> {
        let instance = Self::instance();
        let reg = instance.lock().ok()?;
        reg.skills.get(id).cloned()
    }

    /// 组装一个技能组合（全部技能必须已注册，空列表拒绝）。
    pub fn compose(id: String, skills: Vec<String>) -> Result<SkillComposition, String> {
        if skills.is_empty() {
            return Err("empty skills list".to_string());
        }
        // 校验所有技能存在（读锁作用域内）
        {
            let instance = Self::instance();
            let reg = instance.lock().map_err(|e| e.to_string())?;
            for s in &skills {
                if !reg.skills.contains_key(s) {
                    return Err(format!("unknown skill: {s}"));
                }
            }
        }

        let composition = SkillComposition {
            id: id.clone(),
            skills: skills.clone(),
            pipeline: skills
                .into_iter()
                .enumerate()
                .map(|(i, sid)| CompositionStep {
                    skill_id: sid,
                    order: i,
                    params: serde_json::json!({}),
                })
                .collect(),
        };

        let instance2 = Self::instance();
        let mut reg = instance2.lock().map_err(|e| e.to_string())?;
        reg.compositions
            .insert(composition.id.clone(), composition.clone());
        Ok(composition)
    }

    /// 执行一个已注册的组合（返回每步的执行回执）。
    pub fn execute_composition(id: &str) -> Result<Vec<String>, String> {
        let instance = Self::instance();
        let reg = instance.lock().map_err(|e| e.to_string())?;
        let comp = reg
            .compositions
            .get(id)
            .cloned()
            .ok_or("composition not found")?;
        let mut results = Vec::new();
        for step in &comp.pipeline {
            results.push(format!("executed:{}", step.skill_id));
        }
        Ok(results)
    }

    /// 列出已注册技能 id。
    pub fn list_skills() -> Vec<String> {
        let instance = Self::instance();
        let Ok(reg) = instance.lock() else {
            return vec![];
        };
        reg.skills.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compose() {
        let skill = SkillDefinition {
            id: "test.skill".to_string(),
            name: "Test".to_string(),
            description: "Test skill".to_string(),
            version: "1.0".to_string(),
            requires: vec![],
            provides: vec!["test".to_string()],
            enabled: true,
        };
        NtSkillRegistry::register(skill).expect("注册失败");
        let comp = NtSkillRegistry::compose("comp1".to_string(), vec!["test.skill".to_string()])
            .expect("组装失败");
        assert_eq!(comp.skills.len(), 1);
    }

    #[test]
    fn test_compose_rejects_unknown_skill() {
        let err = NtSkillRegistry::compose("bad".to_string(), vec!["no.such.skill".to_string()]);
        assert!(err.is_err(), "未注册技能必须拒绝");
    }

    #[test]
    fn test_compose_rejects_empty() {
        let err = NtSkillRegistry::compose("empty".to_string(), vec![]);
        assert!(err.is_err(), "空技能列表必须拒绝");
    }

    #[test]
    fn test_execute_composition_roundtrip() {
        let skill = SkillDefinition {
            id: "exec.skill".to_string(),
            name: "Exec".to_string(),
            description: "exec".to_string(),
            version: "1.0".to_string(),
            requires: vec![],
            provides: vec![],
            enabled: true,
        };
        NtSkillRegistry::register(skill).expect("注册失败");
        NtSkillRegistry::compose("comp-exec".to_string(), vec!["exec.skill".to_string()])
            .expect("组装失败");
        let out = NtSkillRegistry::execute_composition("comp-exec").expect("执行失败");
        assert_eq!(out, vec!["executed:exec.skill".to_string()]);
        // 只读探针可工作（印证 instance() 暴露的 pub 类型有实际用途）
        let instance = NtSkillRegistry::instance();
        let reg = instance.lock().expect("锁");
        assert!(reg.skill_count() >= 1, "skill_count 至少计到刚注册的技能");
        assert!(
            reg.composition_count() >= 1,
            "composition_count 至少计到刚组装的组合"
        );
    }
}
