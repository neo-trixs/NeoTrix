//! nt_skill_gym — 可执行技能生命周期基准（SkillNet-Gym 吸收，SIM-61 R3）。
//! 2026-10-15 改名：`skill_gym` → `nt_skill_gym`（nt_ 前缀规约；内容零改，只改名。）
//!
//! 静态评分（`SkillQualityScorer`）只看文本；Gym 跑起来才算数：三任务固定
//! fixture，全纯函数，常驻 `cargo test`（零 I/O，无模型调用 ——
//! model-based evaluation 违零 I/O 纪律，不做）。
//!
//! - 构造（construct）：给定候选产出正文，结构检查打分（name/description/正文）。
//! - 检索（retrieve）：给定任务触发词，在固定技能表里取回，命中率。
//! - 组合（compose）：给定技能对，`SkillComposer` 判定与期望关系一致率。

use std::path::Path;

use super::skill_compose::{SkillComposer, SkillRelationship};
use super::skill_doc::SkillDocEntry;

/// 三任务分数（0..1）+ 均值。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GymScores {
    pub construct: f64,
    pub retrieve: f64,
    pub compose: f64,
}

impl GymScores {
    /// 均值。
    pub fn overall(&self) -> f64 {
        (self.construct + self.retrieve + self.compose) / 3.0
    }

    /// 三门：每项 ≥ 0.5 且均值 ≥ 0.6（fixture 级门槛，非生产拦截线）。
    pub fn passes(&self) -> bool {
        self.construct >= 0.5 && self.retrieve >= 0.5 && self.compose >= 0.5 && self.overall() >= 0.6
    }
}

/// 构造任务：候选正文结构分（name 0.4 + description 0.4 + 正文非空 0.2）。
pub fn gym_construct_score(content: &str) -> f64 {
    match SkillDocEntry::from_content(Path::new("gym.md"), content) {
        None => 0.0,
        Some(entry) => {
            let mut score = 0.8; // 解析成功 = name + description 齐
            if !entry.body().trim().is_empty() {
                score += 0.2;
            }
            score
        }
    }
}

/// 检索任务：在固定表里按触发词取回，返回命中率。
/// `queries` 为 (触发词, 期望技能名) 对；期望缺席（""）表示应无命中。
pub fn gym_retrieve_score(queries: &[(&str, &str)], skills: &[SkillDocEntry]) -> f64 {
    if queries.is_empty() {
        return 1.0;
    }
    let mut hits = 0usize;
    for (trigger, want) in queries {
        let found = skills.iter().find(|s| {
            s.triggers.iter().any(|t| t.eq_ignore_ascii_case(trigger))
        });
        match (found, *want) {
            (Some(s), w) if s.name == w => hits += 1,
            (None, "") => hits += 1,
            _ => {}
        }
    }
    hits as f64 / queries.len() as f64
}

/// 组合任务：固定技能对的判定一致率。
pub fn gym_compose_score(cases: &[(&SkillDocEntry, &SkillDocEntry, SkillRelationship)]) -> f64 {
    if cases.is_empty() {
        return 1.0;
    }
    let mut hits = 0usize;
    for (a, b, want) in cases {
        if SkillComposer::compose(a, b) == *want {
            hits += 1;
        }
    }
    hits as f64 / cases.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, triggers: &[&str]) -> SkillDocEntry {
        let trig = triggers
            .iter()
            .map(|t| format!("\"{t}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let content = format!(
            "---\nname: {name}\ndescription: {name} helper\ntriggers: [{trig}]\n---\nBody for {name}.\n"
        );
        SkillDocEntry::from_content(Path::new("gym.md"), &content).expect("fixture parses")
    }

    #[test]
    fn test_gym_construct_good_scores_full() {
        assert_eq!(
            gym_construct_score("---\nname: x\ndescription: y\n---\nBody.\n"),
            1.0
        );
    }

    #[test]
    fn test_gym_construct_broken_scores_zero() {
        // 缺 description ⇒ 解析失败 ⇒ 0（结构门，见 from_content）。
        assert_eq!(gym_construct_score("---\nname: x\n---\nBody.\n"), 0.0);
        assert_eq!(gym_construct_score("no frontmatter at all"), 0.0);
    }

    #[test]
    fn test_gym_retrieve_accuracy() {
        let skills = vec![entry("pdf-reader", &["pdf", "read"]), entry("csv-check", &["csv"])];
        let queries = [("pdf", "pdf-reader"), ("csv", "csv-check"), ("docx", "")];
        assert_eq!(gym_retrieve_score(&queries, &skills), 1.0);
    }

    #[test]
    fn test_gym_compose_accuracy() {
        let a = entry("a", &["t"]);
        let b = entry("b", &["t"]);
        // 同类 + 共享触发词 ⇒ Complement（compose 规则第二臂；期望动态取，不硬编码）。
        let want = SkillComposer::compose(&a, &b);
        assert_eq!(want, SkillRelationship::Complement);
        assert_eq!(gym_compose_score(&[(&a, &b, want)]), 1.0);
        // 故意错期望 ⇒ 0（门能红）。
        let wrong = match want {
            SkillRelationship::Handoff => SkillRelationship::Substitute,
            _ => SkillRelationship::Handoff,
        };
        assert_eq!(gym_compose_score(&[(&a, &b, wrong)]), 0.0);
    }

    #[test]
    fn test_gym_scores_pass_gate() {
        let s = GymScores { construct: 1.0, retrieve: 1.0, compose: 1.0 };
        assert!(s.passes());
        assert_eq!(s.overall(), 1.0);
        let bad = GymScores { construct: 1.0, retrieve: 1.0, compose: 0.0 };
        assert!(!bad.passes());
    }
}
