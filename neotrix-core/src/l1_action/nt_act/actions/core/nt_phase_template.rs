//! 阶段模板（Phase Template）—— 吸收 Meta《Thin Orchestrator》的 **workflow template** 思想。
//!
//! 依据（2026-10-21，`docs/architecture/absorption/BATCH-22-ITERATION-ROADMAP-2026-10-21.md`
//! §建议 2）：Meta 把「**要发生什么**」与「**每步怎么做**」分开 —— 阶段序是**数据**
//! （workflow template，确定性状态机），领域推理留在**上下文隔离**的专职 agent 里。
//! 新增一个用例只写模板、**不新增 agent 代码**。
//!
//! 我方现状（实读）：`nt_act_workflow.rs` 有 `TaskEdge`/`TaskState`/`step()`，
//! 但**没有阶段概念** ⇒ 任务能做什么完全由调用方决定，编排器不设边界。
//!
//! 本模块提供三件事（全部 fail-closed）：
//! 1. **阶段序是数据**：`PhaseTemplate` = 有序阶段 + 每阶段允许的动作集。
//! 2. **边界显式**：动作不在本阶段允许集 ⇒ 拒绝（不是静默跳过）。
//! 3. **前置依赖**：阶段可声明 `requires`（必须更早的阶段）⇒ 依赖不满足则任务不进入就绪。
//!
//! 诚实边界：本模块只约束**工作流层**的任务编排；对话主路径（`react_loop`）
//! 的阶段化是后续工作（见 TODO `thin-orchestrator-phase-template`）。

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// 一个阶段：id、允许的动作、必须更早完成的阶段。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PhaseSpec {
    pub id: String,
    /// 本阶段允许执行的动作名；空集 ⇒ 该阶段是**纯闸门**（不放行任何动作）。
    #[serde(default)]
    pub allowed_actions: Vec<String>,
    /// 必须**更早**完成的阶段 id（⇒ 天然无环，顺序即依赖）。
    #[serde(default)]
    pub requires: Vec<String>,
}

/// 阶段模板：有序阶段 + 名字（模板是**数据**，可注册/版本化/复用）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PhaseTemplate {
    pub name: String,
    pub phases: Vec<PhaseSpec>,
}

impl PhaseTemplate {
    /// 构造模板并做 **fail-closed 校验**。
    ///
    /// 拒绝：空阶段列表、阶段 id 重复、`requires` 指向未知阶段、
    /// `requires` 指向**不更早**的阶段（否则依赖成环/顺序不定）。
    pub fn new(name: impl Into<String>, phases: Vec<PhaseSpec>) -> Result<Self, String> {
        let tpl = Self {
            name: name.into(),
            phases,
        };
        tpl.validate()?;
        Ok(tpl)
    }

    /// 校验模板自洽（幂等；`new` 已调用）。
    pub fn validate(&self) -> Result<(), String> {
        if self.phases.is_empty() {
            return Err("阶段模板不能为空".into());
        }
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for (i, p) in self.phases.iter().enumerate() {
            if p.id.trim().is_empty() {
                return Err("阶段 id 不能为空".into());
            }
            if let Some(prev) = seen.insert(&p.id, i) {
                return Err(format!(
                    "阶段 id 重复：{}（第 {} 与第 {} 处）",
                    p.id, prev, i
                ));
            }
        }
        for (i, p) in self.phases.iter().enumerate() {
            for req in &p.requires {
                let Some(&idx) = seen.get(req.as_str()) else {
                    return Err(format!("阶段 {} 依赖未知阶段 {}", p.id, req));
                };
                if idx >= i {
                    return Err(format!(
                        "阶段 {} 依赖的阶段 {} 必须更早（当前顺序不满足）",
                        p.id, req
                    ));
                }
            }
        }
        Ok(())
    }

    /// 取阶段定义。
    pub fn phase(&self, id: &str) -> Option<&PhaseSpec> {
        self.phases.iter().find(|p| p.id == id)
    }

    /// 动作是否在本阶段允许集内。
    pub fn allows(&self, phase_id: &str, action: &str) -> bool {
        self.phase(phase_id)
            .map(|p| p.allowed_actions.iter().any(|a| a == action))
            .unwrap_or(false)
    }

    /// 某阶段之后的下一个阶段（线性序）。
    pub fn next_after(&self, phase_id: &str) -> Option<&PhaseSpec> {
        let i = self.phases.iter().position(|p| p.id == phase_id)?;
        self.phases.get(i + 1)
    }

    /// 动作是否被放行；不放行时给出**可读原因**。
    pub fn validate_action(&self, phase_id: &str, action: &str) -> Result<(), String> {
        let Some(p) = self.phase(phase_id) else {
            return Err(format!("阶段模板 {} 中没有阶段 {}", self.name, phase_id));
        };
        if p.allowed_actions.iter().any(|a| a == action) {
            return Ok(());
        }
        Err(format!(
            "阶段 {} 不允许动作 {}（允许集：{}）",
            phase_id,
            action,
            if p.allowed_actions.is_empty() {
                "（无，纯闸门）".to_string()
            } else {
                p.allowed_actions.join(", ")
            }
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(id: &str, actions: &[&str], requires: &[&str]) -> PhaseSpec {
        PhaseSpec {
            id: id.into(),
            allowed_actions: actions.iter().map(|s| s.to_string()).collect(),
            requires: requires.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn 模板校验拒绝重复阶段() {
        let err = PhaseTemplate::new(
            "dup",
            vec![spec("a", &["x"], &[]), spec("a", &["y"], &[])],
        )
        .expect_err("重复阶段 id 必须被拒");
        assert!(err.contains("重复"), "原因要可读：{err}");
    }

    #[test]
    fn 模板校验拒绝未知依赖与自依赖() {
        let err = PhaseTemplate::new("unknown", vec![spec("a", &["x"], &["nope"])])
            .expect_err("未知依赖必须被拒");
        assert!(err.contains("未知"), "原因要可读：{err}");
        let err = PhaseTemplate::new("selfdep", vec![spec("a", &["x"], &["a"])])
            .expect_err("自依赖必须被拒");
        assert!(err.contains("更早"), "原因要可读：{err}");
    }

    #[test]
    fn 只有本阶段允许集里的动作被放行() {
        let tpl = PhaseTemplate::new(
            "t",
            vec![
                spec("schema", &["read_spec"], &[]),
                spec("population", &["generate"], &["schema"]),
            ],
        )
        .expect("模板应合法");
        assert!(tpl.allows("population", "generate"));
        assert!(!tpl.allows("population", "read_spec"), "跨阶段动作必须被拒");
        assert!(!tpl.allows("nonexistent", "generate"), "未知阶段不放行");
        assert_eq!(tpl.next_after("schema").map(|p| p.id.as_str()), Some("population"));
    }

    #[test]
    fn 放行失败给出可读原因() {
        let tpl = PhaseTemplate::new("t", vec![spec("a", &["ok"], &[])]).unwrap();
        assert!(tpl.validate_action("a", "ok").is_ok());
        let err = tpl
            .validate_action("a", "nope")
            .expect_err("不在允许集的动作必须被拒");
        assert!(err.contains("不允许动作"), "原因要可读：{err}");
        let err = tpl
            .validate_action("ghost", "ok")
            .expect_err("未知阶段必须被拒");
        assert!(err.contains("没有阶段"), "原因要可读：{err}");
    }

    #[test]
    fn 空动作集是纯闸门() {
        let tpl = PhaseTemplate::new("gate", vec![spec("gate", &[], &[])]).unwrap();
        let err = tpl.validate_action("gate", "anything").unwrap_err();
        assert!(err.contains("纯闸门"), "原因要可读：{err}");
    }
}
