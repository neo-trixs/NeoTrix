//! `nt_workflow` — 确定性工作流编排（agent / parallel / pipeline / phase）。
//!
//! 吸收 claude-code 批次调度模式（`src/skills/bundled/batch.ts`）的**编排判据**，
//! 落到 neobot 已有调度机制上：**间隔解析完全复用 `nt_routine::parse_loop_interval`**
//! （ponytail Ladder ②：仓内已有且已测），本模块只在其上叠「阶段标签 + 并发上限
//! + budget/meta 声明」，**不造第二套解析器、不造第二套调度器**。
//!
//! # 吸收边界（诚实）
//!
//! claude-code 的 workflow 是「JS 脚本 + agent/parallel/pipeline/phase 四类节点」的
//! 完整编排引擎；本仓当前落地的是**判据子集**：
//!
//! - ✅ 间隔三态语法（复用 `nt_routine`，已实测三态 + 负例）；
//! - ✅ 阶段标签（`phase`）—— 让上层知道这一步属于哪一类；
//! - ✅ 并发上限常量 `MAX_CONCURRENT`（超限须显式确认，见下）；
//! - ✅ budget / meta 透传（不臆测语义，交给上层）；
//! - ⛔ **没有** JS 解释器、没有四类节点的 DAG 求值器、没有 barrier 语义 ——
//!   这些需要独立的「编排引擎」立项，不在本模块范围内。
//!
//! # 并发上限判据
//!
//! claude-code batch.ts 用 `MIN_AGENTS=5 / MAX_AGENTS=30` 划带，并让编排者
//! 先出计划再放 worker。本仓裁决：**并发上限 3**（`MAX_CONCURRENT`）——
//! 超过 3 个并行 worker 必须由用户显式确认（`--confirm-high-concurrency`
//! 语义由上层 CLI 承载），否则排队不执行。取 3 而不是上游 5：neobot 的单机
//! 资源面与 SQLite 单写者模型（见 `nt_handoff`）不支持无确认的高并发写。
//!
//! # CLI
//!
//! ```sh
//! neobot workflow --script "5m /debug gc"           # 首位 token 间隔
//! neobot workflow --script "check deploy every 20m" # every 从句间隔
//! echo "check every PR" | neobot workflow            # stdin；默认间隔
//! ```
//!
//! `--budget <N>` / `--meta <JSON>` 可选覆盖，原样透传给上层。

use crate::NtBotError;

/// 并行 worker 并发上限（默认 3）。
///
/// 超过此值必须用户显式确认，否则排队不执行。取 3 的裁决依据见模块头
/// 「并发上限判据」。
pub const MAX_CONCURRENT: i64 = 3;

/// 阶段标签 —— 上层据此决定这一步怎么跑。
///
/// 本模块**不求值** DAG，只把 claude-code 四类节点的**分类**透传：
/// `agent`（单 agent 轮）/ `parallel`（可并行）/ `pipeline`（有先后依赖）
/// / `phase`（编排阶段标记）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowPhase {
    /// 单 agent 轮（缺省）。
    Agent,
    /// 可并行的同层步骤。
    Parallel,
    /// 有先后依赖的链式步骤。
    Pipeline,
    /// 编排阶段标记（自身不执行）。
    Phase,
}

impl WorkflowPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            WorkflowPhase::Agent => "agent",
            WorkflowPhase::Parallel => "parallel",
            WorkflowPhase::Pipeline => "pipeline",
            WorkflowPhase::Phase => "phase",
        }
    }

    /// 从脚本文本的标签前缀解析（如 `parallel: 5m /x`）；无标签 ⇒ `Agent`。
    pub fn from_prefix(text: &str) -> (Option<Self>, &str) {
        let trimmed = text.trim_start();
        for phase in [
            WorkflowPhase::Agent,
            WorkflowPhase::Parallel,
            WorkflowPhase::Pipeline,
            WorkflowPhase::Phase,
        ] {
            let tag = format!("{}:", phase.as_str());
            if trimmed.len() > tag.len() && trimmed[..tag.len()].eq_ignore_ascii_case(&tag) {
                return (Some(phase), trimmed[tag.len()..].trim_start());
            }
        }
        (None, trimmed)
    }
}

/// 解析后的工作流计划。
#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowPlan {
    /// 间隔秒（复用 `nt_routine::parse_loop_interval` 的三态语法）。
    pub interval_secs: i64,
    /// 剥离间隔语法与阶段标签后的 prompt。
    pub prompt: String,
    /// 阶段标签（缺省 `Agent`）。
    pub phase: WorkflowPhase,
}

/// 解析工作流脚本。
///
/// 返回 `None` 当且仅当输入为空（与 `nt_routine::parse_loop_interval` 同口径：
/// 空 prompt 不产生计划）。
///
/// **解析完全委托 `nt_routine::parse_loop_interval`** —— 不复制三态逻辑，
/// 避免两套解析器漂移（`nt_routine` 侧已有 `5m /x` / `every 20m` / `check every PR`
/// 负例三态实测，见其单测）。
pub fn parse_workflow_script(script: &str) -> Option<WorkflowPlan> {
    let (phase, body) = WorkflowPhase::from_prefix(script);
    let (interval_secs, prompt) = crate::nt_routine::parse_loop_interval(body)?;
    Some(WorkflowPlan {
        interval_secs,
        prompt,
        phase: phase.unwrap_or(WorkflowPhase::Agent),
    })
}

/// 并发上限检查：超过 `MAX_CONCURRENT` ⇒ 拒绝（fail-closed）。
///
/// 调用方（CLI 或上层编排）在放 worker 前必须先过这道门；超限时的
/// 「显式确认」由调用方承载，本函数只回答「这个数量允不允许无确认执行」。
pub fn concurrency_allowed(workers: i64) -> Result<(), NtBotError> {
    if workers > MAX_CONCURRENT {
        return Err(NtBotError::Invalid(format!(
            "concurrency {workers} exceeds MAX_CONCURRENT {MAX_CONCURRENT}: \
             reduce workers or pass explicit confirmation"
        )));
    }
    Ok(())
}

/// 执行工作流计划（v1：只做「声明 + 日志」，不驱动真实轮次）。
///
/// ⚠️ **这不是调度器**：真实轮次由上层（`nt_routine` / `nt_handoff`）驱动，
/// 本函数只把计划落到日志，供调用方确认解析结果。后续接入真实引擎时在此
/// 处叠加，不改签名语义（`budget`/`meta` 已预留）。
pub fn execute_workflow(
    plan: &WorkflowPlan,
    budget: Option<i64>,
    meta: Option<&serde_json::Value>,
) -> Result<(), NtBotError> {
    concurrency_allowed(1)?;
    eprintln!(
        "neobot workflow: interval={}s phase={} prompt={:?} budget={:?} meta={}",
        plan.interval_secs,
        plan.phase.as_str(),
        plan.prompt,
        budget,
        meta.map(|m| m.to_string()).unwrap_or_else(|| "none".to_owned()),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── 三态语法（委托 nt_routine，本模块只验透传正确）─────────────────

    #[test]
    fn empty_input_is_rejected() {
        assert!(parse_workflow_script("").is_none());
        assert!(parse_workflow_script("   ").is_none());
    }

    #[test]
    fn leading_token_is_interval() {
        let plan = parse_workflow_script("5m /debug gc").expect("leading token");
        assert_eq!(plan.interval_secs, 300);
        assert_eq!(plan.prompt, "/debug gc");
        assert_eq!(plan.phase, WorkflowPhase::Agent);
    }

    #[test]
    fn leading_token_units_parse() {
        // 30s 被 nt_routine 的地板向上取整到 1 分钟（cron/interval 地板）。
        assert_eq!(parse_workflow_script("30s /x").expect("s").interval_secs, 60);
        assert_eq!(parse_workflow_script("2h /x").expect("h").interval_secs, 7200);
        assert_eq!(parse_workflow_script("1d /x").expect("d").interval_secs, 86400);
    }

    #[test]
    fn trailing_every_clause_is_interval() {
        let plan = parse_workflow_script("check the deploy every 20m").expect("trailing every");
        assert_eq!(plan.interval_secs, 1200);
        // every 从句从 prompt 剥除（口径同 nt_routine 实测）。
        assert_eq!(plan.prompt, "check the deploy");
    }

    #[test]
    fn default_interval_when_no_time_expression() {
        // `check every PR`：`every` 后不是时间表达 ⇒ 默认 15min 地板。
        let plan = parse_workflow_script("check every PR").expect("default");
        assert_eq!(plan.interval_secs, crate::nt_routine::LOOP_EFFECTIVE_DEFAULT_SECS);
        assert_eq!(plan.prompt, "check every PR");
    }

    #[test]
    fn non_time_head_falls_through_to_default() {
        let plan = parse_workflow_script("deploy the thing now").expect("non-time head");
        assert_eq!(plan.interval_secs, crate::nt_routine::LOOP_EFFECTIVE_DEFAULT_SECS);
        assert_eq!(plan.prompt, "deploy the thing now");
    }

    #[test]
    fn bare_interval_without_prompt_is_rejected() {
        // 与 nt_routine 同口径：空 prompt 不产生计划（不静默跑空轮）。
        assert!(parse_workflow_script("15m").is_none());
    }

    // ── 阶段标签 ─────────────────────────────────────────────────────

    #[test]
    fn phase_prefix_is_parsed_and_stripped() {
        let plan = parse_workflow_script("parallel: 5m /x").expect("parallel prefix");
        assert_eq!(plan.phase, WorkflowPhase::Parallel);
        assert_eq!(plan.interval_secs, 300);
        assert_eq!(plan.prompt, "/x");
    }

    #[test]
    fn phase_prefix_is_case_insensitive() {
        let plan = parse_workflow_script("PIPELINE: 5m /x").expect("case-insensitive");
        assert_eq!(plan.phase, WorkflowPhase::Pipeline);
    }

    #[test]
    fn no_phase_prefix_defaults_to_agent() {
        let plan = parse_workflow_script("5m /x").expect("no prefix");
        assert_eq!(plan.phase, WorkflowPhase::Agent);
    }

    #[test]
    fn phase_labels_round_trip() {
        for phase in [
            WorkflowPhase::Agent,
            WorkflowPhase::Parallel,
            WorkflowPhase::Pipeline,
            WorkflowPhase::Phase,
        ] {
            assert_eq!(WorkflowPhase::from_prefix(&format!("{}: 5m /x", phase.as_str())).0, Some(phase));
        }
    }

    // ── 并发上限（fail-closed）───────────────────────────────────────

    #[test]
    fn max_concurrent_is_three() {
        assert_eq!(MAX_CONCURRENT, 3);
    }

    #[test]
    fn concurrency_at_limit_is_allowed() {
        assert!(concurrency_allowed(1).is_ok());
        assert!(concurrency_allowed(2).is_ok());
        assert!(concurrency_allowed(3).is_ok());
    }

    #[test]
    fn concurrency_above_limit_is_refused() {
        for n in [4, 5, 30] {
            let err = concurrency_allowed(n).expect_err("must refuse");
            assert!(err.to_string().contains("exceeds MAX_CONCURRENT"));
        }
    }

    // ── execute_workflow：不炸 ───────────────────────────────────────

    #[test]
    fn execute_workflow_does_not_panic() {
        let plan = parse_workflow_script("5m /x").expect("plan");
        assert!(execute_workflow(&plan, None, None).is_ok());
        let meta = serde_json::json!({"key": "value"});
        assert!(execute_workflow(&plan, Some(10), Some(&meta)).is_ok());
    }
}
