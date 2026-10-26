//! OperatorExecutor — Full tool set execution with parallel operations.
//!
//! Provides the broadest tool execution capability with support for
//! parallel tool operations. Uses the full tool set available to the
//! agent for maximum throughput.

use crate::l1_action::traits::CapabilityError;
use super::trait_::{
    AgentLoop, AgentPlan, Adaptation, AdaptationStrategy, Objective, ExecutionResult,
    VerificationCheck, VerificationResult, PlanStep, StepOutput,
};
use super::config::LoopConfig;

/// OperatorExecutor — Full tool set execution with parallel operations.
///
/// Uses the complete tool inventory for maximum execution capability.
/// Supports parallel tool execution when steps are independent.
pub struct OperatorExecutor {
    config: LoopConfig,
    available_tools: Vec<String>,
    parallelism: usize,
}

impl OperatorExecutor {
    /// Create a new OperatorExecutor with the given configuration.
    pub fn new(config: LoopConfig, available_tools: Vec<String>, parallelism: usize) -> Self {
        Self {
            config,
            available_tools,
            parallelism,
        }
    }

    /// Create a quick-mode operator executor with no pre-registered tools.
    pub fn quick() -> Self {
        Self::new(LoopConfig::quick(), Vec::new(), 1)
    }

    /// Get the number of available tools.
    pub fn tool_count(&self) -> usize {
        self.available_tools.len()
    }

    /// Execute a step with full tool access.
    fn execute_with_tools(&self, step: &PlanStep) -> String {
        let tool_count = self.available_tools.len();
        format!(
            "Executed step {} with {} tools (parallelism: {})",
            step.id, tool_count, self.parallelism
        )
    }

    /// Determine if steps can be executed in parallel.
    fn can_parallelize(&self, steps: &[PlanStep]) -> bool {
        if steps.len() < 2 {
            return false;
        }
        // Check if any step depends on another
        for step in steps {
            if !step.depends_on.is_empty() {
                return false;
            }
        }
        true
    }

    /// Group steps by dependency for parallel execution.
    fn group_by_dependency<'a>(&self, steps: &'a [PlanStep]) -> Vec<Vec<&'a PlanStep>> {
        let mut groups: Vec<Vec<&'a PlanStep>> = Vec::new();
        let mut remaining: Vec<&'a PlanStep> = steps.iter().collect();

        while !remaining.is_empty() {
            let mut group: Vec<&'a PlanStep> = Vec::new();
            let mut next_remaining: Vec<&'a PlanStep> = Vec::new();

            for step in remaining.iter().copied() {
                let deps_satisfied = step.depends_on.iter().all(|d| {
                    group.iter().any(|g: &&PlanStep| g.id == *d)
                        || groups.iter().any(|g: &Vec<&PlanStep>| g.iter().any(|s| s.id == *d))
                });
                if deps_satisfied {
                    group.push(step);
                } else {
                    next_remaining.push(step);
                }
            }

            if group.is_empty() {
                // Circular dependency or missing dep, push all remaining
                groups.push(remaining.to_vec());
                break;
            }

            groups.push(group);
            remaining = next_remaining;
        }

        groups
    }
}

impl Default for OperatorExecutor {
    fn default() -> Self {
        Self::new(
            LoopConfig::orchestrated(),
            vec!["tool1".to_string(), "tool2".to_string()],
            4,
        )
    }
}

impl AgentLoop for OperatorExecutor {
    fn plan(&self, objective: &Objective) -> Result<AgentPlan, CapabilityError> {
        let steps = self.decompose_objective(objective);
        let parallelizable = self.can_parallelize(&steps);
        let estimated_iterations = if parallelizable {
            (steps.len() / self.parallelism.max(1)).max(1)
        } else {
            steps.len()
        };

        Ok(AgentPlan {
            steps,
            milestones: vec![],
            estimated_iterations,
        })
    }

    fn execute(&self, plan: &AgentPlan) -> Result<ExecutionResult, CapabilityError> {
        let groups = self.group_by_dependency(&plan.steps);
        let mut outputs = Vec::new();
        let errors: Vec<String> = Vec::new();
        let mut iterations = 0;

        for group in &groups {
            iterations += 1;
            for step in group.iter().copied() {
                let output = self.execute_with_tools(step);
                let assertions_passed = step.verify_assertions.len();
                let assertions_failed = 0;

                outputs.push(StepOutput {
                    step_id: step.id.clone(),
                    success: true,
                    output: output.clone(),
                    assertions_passed,
                    assertions_failed,
                });
            }
        }

        let success = errors.is_empty();
        Ok(ExecutionResult {
            success,
            outputs,
            iterations_used: iterations,
            errors,
        })
    }

    fn verify(&self, result: &ExecutionResult, depth: u8) -> Result<VerificationResult, CapabilityError> {
        let mut checks = Vec::new();
        let mut all_passed = true;

        for output in &result.outputs {
            let check = VerificationCheck {
                name: format!("operator_{}_check", output.step_id),
                passed: output.success,
                detail: format!(
                    "Tools executed with {} parallelism, assertions_passed={}",
                    self.parallelism, output.assertions_passed
                ),
            };
            if !check.passed {
                all_passed = false;
            }
            checks.push(check);
        }

        let score = if result.outputs.is_empty() {
            0.0
        } else {
            result.outputs.iter().map(|o| o.success as u8 as f64).sum::<f64>() / result.outputs.len() as f64
        };

        Ok(VerificationResult {
            passed: all_passed,
            depth,
            checks,
            score,
        })
    }

    fn adapt(&self, feedback: &VerificationResult) -> Result<Adaptation, CapabilityError> {
        let failed_count = feedback.checks.iter().filter(|c| !c.passed).count();
        let plan_modified = failed_count > 0;

        let strategy = if failed_count > feedback.checks.len() / 2 {
            AdaptationStrategy::Reformulate
        } else if failed_count > 0 {
            AdaptationStrategy::Retry
        } else {
            AdaptationStrategy::ReduceScope
        };

        let new_steps = if plan_modified {
            feedback.checks.iter().filter_map(|c| {
                if !c.passed {
                    Some(PlanStep {
                        id: format!("retry_{}", c.name),
                        action: format!("Retry: {}", c.detail),
                        expected_outcome: "retry success".to_string(),
                        verify_assertions: vec!["retry_ok".to_string()],
                        depends_on: vec![],
                    })
                } else {
                    None
                }
            }).collect()
        } else {
            Vec::new()
        };

        Ok(Adaptation {
            plan_modified,
            new_steps,
            strategy,
            confidence: feedback.score,
        })
    }

    fn verification_depth(&self) -> u8 {
        self.config.verification_depth
    }
}

/// 目标摘要：把长描述截到 `max` 字符（步骤文案给人读，禁灌长文）。
/// 多字节安全：按 char 边界截断，避免把 UTF-8 序列切断。
fn brief(text: &str, max: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = collapsed.chars().count();
    if count <= max {
        return collapsed;
    }
    let kept: String = collapsed.chars().take(max).collect();
    format!("{kept}…")
}

impl OperatorExecutor {
    /// 目标 ⇒ 并行执行计划。
    ///
    /// 2026-10-26 修复：旧实现收了 `objective` 却完全不读（`unused_variables`
    /// 告警即是实证）⇒ 无论目标是什么，产出的都是同一串模板步骤 ——
    /// 计划与目标脱钩，`AgentPlan` 失去可解释性。
    /// 最小可用修法（不引入 LLM 依赖）：把 objective 的真实内容
    /// （description 摘要 + 约束）编入步骤文案，使计划可回指目标。
    fn decompose_objective(&self, objective: &Objective) -> Vec<PlanStep> {
        let mut steps = Vec::new();
        let objective_brief = brief(&objective.description, 120);

        steps.push(PlanStep {
            id: "tool_bootstrap".to_string(),
            action: "Initialize all available tools".to_string(),
            expected_outcome: "tools ready".to_string(),
            verify_assertions: vec!["ready".to_string()],
            depends_on: vec![],
        });

        steps.push(PlanStep {
            id: "parallel_execute".to_string(),
            action: format!(
                "Execute objective in parallel (concurrency: {}): {}",
                self.parallelism, objective_brief
            ),
            expected_outcome: "parallel tasks done".to_string(),
            verify_assertions: vec!["parallel".to_string(), "done".to_string()],
            depends_on: vec!["tool_bootstrap".to_string()],
        });

        steps.push(PlanStep {
            id: "merge_results".to_string(),
            action: "Merge parallel execution results".to_string(),
            expected_outcome: "results merged".to_string(),
            verify_assertions: vec!["merged".to_string()],
            depends_on: vec!["parallel_execute".to_string()],
        });

        // 约束收口：operator 与 planner 同律 —— 有约束就必须有一步显式满足它，
        // 否则「约束」在计划里无声消失（调用方无法核对是否被满足）。
        if !objective.constraints.is_empty() {
            steps.push(PlanStep {
                id: "satisfy_constraints".to_string(),
                action: format!(
                    "Satisfy {} constraint(s) for objective: {}",
                    objective.constraints.len(),
                    objective_brief
                ),
                expected_outcome: "all constraints met".to_string(),
                verify_assertions: vec!["constraints".to_string(), "satisfied".to_string()],
                depends_on: vec!["optimize".to_string()],
            });
        }

        steps.push(PlanStep {
            id: "optimize".to_string(),
            action: "Optimize based on tool feedback".to_string(),
            expected_outcome: "optimized".to_string(),
            verify_assertions: vec!["optimized".to_string()],
            depends_on: vec!["merge_results".to_string()],
        });

        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_operator_executor_plan() {
        // 归因守门：计划必须回指目标。旧实现收 objective 却整段不读
        // （unused_variables 告警即实证）⇒ 任何目标都产出同一串模板步骤；
        // 本断言让「计划与目标脱钩」这类回归变红。
        // 变异：把 `objective_brief` 从 parallel_execute 的 action 里摘掉 ⇒ 红。
        let executor = OperatorExecutor::new(
            LoopConfig::quick(),
            vec!["tool1".to_string(), "tool2".to_string()],
            2,
        );
        let objective = Objective {
            description: "重构 nt_store 的索引层".to_string(),
            constraints: vec![],
            priority: 1,
        };
        let plan = executor.plan(&objective).unwrap();
        assert!(!plan.steps.is_empty());
        let has_objective = plan
            .steps
            .iter()
            .any(|s| s.action.contains("重构 nt_store 的索引层"));
        assert!(
            has_objective,
            "计划步骤必须回指 objective.description，否则计划与目标脱钩"
        );
    }

    #[test]
    fn test_operator_executor_constraints_become_step() {
        // 约束收口：有约束 ⇒ 必须有一步显式声明满足它（与 planner_executor 同律）。
        // 变异：摘掉 satisfy_constraints 分支 ⇒ 末断言红（约束无声消失）。
        let executor = OperatorExecutor::default();
        let with = Objective {
            description: "启用 stealth 网络".to_string(),
            constraints: vec!["不改公共 API".to_string(), "零 unsafe".to_string()],
            priority: 1,
        };
        let plan = executor.plan(&with).unwrap();
        let satisfy = plan
            .steps
            .iter()
            .find(|s| s.id == "satisfy_constraints")
            .expect("有约束必须产出 satisfy_constraints 步");
        assert!(satisfy.action.contains('2'), "步骤须写明约束条数：{satisfy:?}");
        // 依赖闭合：satisfy_constraints 依赖的 optimize 必须真实存在，
        // 否则 group_by_dependency 会拿到悬空依赖。
        let ids: Vec<&str> = plan.steps.iter().map(|s| s.id.as_str()).collect();
        for dep in &satisfy.depends_on {
            assert!(ids.contains(&dep.as_str()), "依赖 {dep} 必须是计划里的真实步骤");
        }

        // 无约束 ⇒ 不产出该步（不凭空加噪声步骤）。
        let without = Objective {
            description: "无约束目标".to_string(),
            constraints: vec![],
            priority: 1,
        };
        let plan2 = executor.plan(&without).unwrap();
        assert!(
            plan2.steps.iter().all(|s| s.id != "satisfy_constraints"),
            "无约束不得产出 satisfy_constraints 步"
        );
    }

    #[test]
    fn test_brief_truncates_multibyte_safely() {
        // 多字节安全：截断必须落在 char 边界（切坏 UTF-8 会让 action 变乱码）。
        // 变异：把 `collapsed.chars().take(max)` 换成字节切片 ⇒ 下面是红或 panic。
        let long = "重".repeat(200);
        let out = brief(&long, 120);
        assert_eq!(out.chars().count(), 121, "截到 120 字 + 1 个省略号");
        assert!(out.ends_with('…'), "截断须有省略号标记");
        assert_eq!(out.matches('重').count(), 120, "恰好保留 120 个完整字符");
        assert!(
            out.chars().all(|c| c == '重' || c == '…'),
            "截断不得把字符切成乱码：{out}"
        );
        // 回归锚：截点远在字节边界之间；若实现退化成字节切片，构造 String 会 panic。
        let _ = brief(&long, long.chars().count() - 1);
    }

    #[test]
    fn test_operator_executor_plan_parallel_tools() {
        let executor = OperatorExecutor::new(
            LoopConfig::quick(),
            vec!["tool1".to_string(), "tool2".to_string()],
            2,
        );
        let objective = Objective {
            description: "Test parallel".to_string(),
            constraints: vec![],
            priority: 1,
        };
        let plan = executor.plan(&objective).unwrap();
        assert!(!plan.steps.is_empty());
    }

    #[test]
    fn test_operator_executor_execute() {
        let executor = OperatorExecutor::default();
        let objective = Objective {
            description: "Test execute".to_string(),
            constraints: vec![],
            priority: 1,
        };
        let plan = executor.plan(&objective).unwrap();
        let result = executor.execute(&plan).unwrap();
        assert!(result.success);
    }

    #[test]
    fn test_operator_executor_parallel() {
        let executor = OperatorExecutor::new(
            LoopConfig::quick(),
            vec!["a".to_string(), "b".to_string()],
            4,
        );
        let objective = Objective {
            description: "Test parallel".to_string(),
            constraints: vec![],
            priority: 1,
        };
        let plan = executor.plan(&objective).unwrap();
        let result = executor.execute(&plan).unwrap();
        assert!(result.success);
        assert!(!result.outputs.is_empty());
    }

    #[test]
    fn test_operator_executor_run() {
        let executor = OperatorExecutor::quick();
        let objective = Objective {
            description: "Quick operator run".to_string(),
            constraints: vec![],
            priority: 1,
        };
        let result = executor.run(&objective).unwrap();
        assert!(result.success);
    }
}
