//! Behavioral Recipe Compiler — 行为配方编译（gpt-with-taste 熔炼）。
//!
//! 单一配方文件 → 编译为 AGENTS.md / CLAUDE.md / REVIEW.md 的对应段落。
//! 支持 hooks：UserSubmission / ChildStartup / WaitResult。

use std::collections::HashMap;

/// 行为配方（单一真源）
#[derive(Debug, Clone)]
pub struct BehaviorRecipe {
    pub priorities: Vec<RecipePriority>,
    pub hooks: Vec<RecipeHook>,
    pub collaboration_rules: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RecipePriority {
    pub name: String,
    pub description: String,
    pub standing: bool,
}

#[derive(Debug, Clone)]
pub struct RecipeHook {
    pub event: HookEvent,
    pub action: String,
    pub target: HookTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum HookEvent {
    UserSubmission,
    ChildStartup,
    WaitResult,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookTarget {
    Main,
    Child,
    Input,
}

impl BehaviorRecipe {
    pub fn compile_agents_md(&self) -> String {
        let mut out = String::from("## 行为优先级\n\n");
        for p in &self.priorities {
            if p.standing {
                out.push_str(&format!("- **{}**: {}\n", p.name, p.description));
            }
        }
        out.push_str("\n## 事件 Hooks\n\n");
        for h in &self.hooks {
            out.push_str(&format!("- {:?} → {:?}: {}\n", h.event, h.target, h.action));
        }
        out
    }

    pub fn compile_claude_md(&self) -> String {
        let mut out = String::from("## Recipe Priorities\n\n");
        for p in &self.priorities {
            out.push_str(&format!("- {}: {}\n", p.name, p.description));
        }
        out
    }

    pub fn compile_review_md(&self) -> String {
        let mut out = String::from("## Review Focus\n\n");
        for p in &self.priorities {
            if p.standing {
                out.push_str(&format!("- Check: {}\n", p.description));
            }
        }
        out
    }

    pub fn hook_routing_table(&self) -> HashMap<HookEvent, HookTarget> {
        self.hooks.iter()
            .map(|h| (h.event.clone(), h.target.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_recipe() -> BehaviorRecipe {
        BehaviorRecipe {
            priorities: vec![
                RecipePriority { name: "judgment".into(), description: "Make sensible defaults".into(), standing: true },
                RecipePriority { name: "craft".into(), description: "Deliver with care".into(), standing: true },
            ],
            hooks: vec![
                RecipeHook { event: HookEvent::UserSubmission, action: "remind priorities".into(), target: HookTarget::Main },
                RecipeHook { event: HookEvent::ChildStartup, action: "scope reminder".into(), target: HookTarget::Child },
            ],
            collaboration_rules: vec![],
        }
    }

    #[test]
    fn compile_agents_md_contains_priorities() {
        let r = test_recipe();
        let md = r.compile_agents_md();
        assert!(md.contains("judgment"));
        assert!(md.contains("craft"));
    }

    #[test]
    fn compile_review_md_contains_standing_only() {
        let r = test_recipe();
        let md = r.compile_review_md();
        assert!(md.contains("Check: Make sensible defaults"));
    }

    #[test]
    fn hook_routing_table_correct() {
        let r = test_recipe();
        let table = r.hook_routing_table();
        assert_eq!(table.get(&HookEvent::UserSubmission), Some(&HookTarget::Main));
        assert_eq!(table.get(&HookEvent::ChildStartup), Some(&HookTarget::Child));
    }

    #[test]
    fn compile_claude_md_contains_all_priorities() {
        let r = test_recipe();
        let md = r.compile_claude_md();
        assert!(md.contains("judgment"));
        assert!(md.contains("craft"));
    }
}
