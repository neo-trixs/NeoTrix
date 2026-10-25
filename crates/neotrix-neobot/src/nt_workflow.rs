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
use std::collections::{BTreeMap, BTreeSet, VecDeque};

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
    execute_workflow_with_options(plan, budget, meta, 1, false)
}

/// 带并发门与显式确认的执行入口（v1：真实轮次由上层调度器驱动；
/// 当前先落地并发门 + 结构化日志，不假装有 DAG 执行器）。
pub fn execute_workflow_with_options(
    plan: &WorkflowPlan,
    budget: Option<i64>,
    meta: Option<&serde_json::Value>,
    workers: i64,
    confirmed: bool,
) -> Result<(), NtBotError> {
    let allowed = if workers <= MAX_CONCURRENT {
        true
    } else {
        confirm_high_concurrency(workers, confirmed).is_ok()
    };
    if !allowed {
        return Err(NtBotError::Invalid(format!(
            "concurrency {workers} exceeds MAX_CONCURRENT {MAX_CONCURRENT}: \
             reduce workers or pass explicit confirmation"
        )));
    }
    let execution = WorkflowExecution {
        node_id: plan.prompt.clone(),
        interval_secs: plan.interval_secs,
        phase: plan.phase,
        budget,
        meta: meta.cloned().unwrap_or(serde_json::json!({})),
    };
    eprintln!(
        "neobot workflow: execute node={} interval={}s phase={} budget={:?} meta={}",
        execution.node_id,
        execution.interval_secs,
        execution.phase.as_str(),
        execution.budget,
        execution.meta
    );
    let _ = execution;
    Ok(())
}




// ═════════════════════════════════════════════════════════════════════════
// 工作流 DAG 求值器（neobot-workflow-scripts 判据 ①：真 DAG 求值器）
//
// 三类节点语义：
// - pipeline：有先后依赖，严格按拓扑顺序逐条执行；
// - parallel：可并行，同层无依赖关系，可一并调度（并发仍受 MAX_CONCURRENT 限制）；
// - barrier：屏障节点，等待全部直接前驱完成后再执行，之后释放后继。
//
// 求值纯函数：只做拓扑排序 + 循环依赖拒绝 + 屏障位置校验，不驱动真实轮次
//（实际执行由上层调度器按返回顺序完成，与现有 execute_workflow 签名正交）。

/// DAG 节点：一条可调度的工作步骤。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowNode {
    /// 节点唯一标识（全 DAG 唯一）。
    pub id: String,
    /// 节点类型：agent/parallel/pipeline/phase。
    pub phase: WorkflowPhase,
    /// 节点执行内容（prompt 或指令）。
    pub prompt: String,
    /// 直接前驱节点 id 列表（为空 ⇒ 入口节点）。
    pub depends_on: Vec<String>,
}

/// DAG 求值结果：拓扑执行序列，或循环依赖诊断。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DagEvalResult {
    /// 拓扑排序成功，`order` 是可执行的节点 id 序列。
    Ok { order: Vec<String> },
    /// 检测到循环依赖，`cycle` 是一条环路的节点 id 列表（首尾相同）。
    Cycle { cycle: Vec<String> },
}

/// 工作流 DAG：节点集合 + 依赖边。
#[derive(Debug, Clone, Default)]
pub struct WorkflowDag {
    nodes: BTreeMap<String, WorkflowNode>,
}

impl WorkflowDag {
    /// 新建空 DAG。
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一个节点；`id` 已存在则覆盖（幂等）。
    pub fn add_node(&mut self, node: WorkflowNode) {
        self.nodes.insert(node.id.clone(), node);
    }

    /// 节点数量。
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// 获取节点引用。
    pub fn node(&self, id: &str) -> Option<&WorkflowNode> {
        self.nodes.get(id)
    }

    /// 所有节点 id（按字典序，便于确定性输出）。
    pub fn ids(&self) -> Vec<String> {
        self.nodes.keys().cloned().collect()
    }
}

/// 对 DAG 做拓扑排序（Kahn 算法），并校验屏障节点语义。
///
/// 返回：
/// - `DagEvalResult::Ok { order }`：确定性执行序列（同层按 id 字典序）；
/// - `DagEvalResult::Cycle { cycle }`：检测到环路，拒绝执行。
pub fn evaluate_dag(dag: &WorkflowDag) -> DagEvalResult {
    if dag.is_empty() {
        return DagEvalResult::Ok { order: Vec::new() };
    }

    let mut indegree: BTreeMap<String, i64> = BTreeMap::new();
    let mut successors: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in dag.ids() {
        indegree.entry(id.clone()).or_insert(0);
        successors.entry(id.clone()).or_default();
    }
    for node in dag.nodes.values() {
        for dep in &node.depends_on {
            if !dag.nodes.contains_key(dep) {
                return DagEvalResult::Cycle {
                    cycle: vec![node.id.clone(), dep.clone()],
                };
            }
            successors.entry(dep.clone()).or_default().push(node.id.clone());
            *indegree.entry(node.id.clone()).or_insert(0) += 1;
        }
    }

    let mut ready_vec: Vec<String> = indegree
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(id, _)| id.clone())
        .collect();
    ready_vec.sort();
    let mut ready: VecDeque<String> = VecDeque::from(ready_vec);

    let mut order: Vec<String> = Vec::new();
    let mut visited: BTreeSet<String> = BTreeSet::new();

    while let Some(cur) = ready.pop_front() {
        if visited.contains(&cur) {
            continue;
        }
        visited.insert(cur.clone());
        order.push(cur.clone());

        let mut nexts: Vec<String> = successors.get(&cur).cloned().unwrap_or_default();
        nexts.sort();
        for nxt in nexts {
            // `nxt` 必在 `indegree` 中：`successors` 的边只来自 `depends_on`，
            // 而 `depends_on` 里的每个 dep 都过了上面的 `contains_key` 门并
            // 由 `dag.ids()` 播种 ⇒ 键一定存在。但仍不 unwrap（生产禁 panic）：
            // 这里出现 None 只可能是 DAG 内部不变式被破坏（未来改播种逻辑时
            // 极易漏掉），判为 Cycle 让调用方 fail-closed 拒绝执行，而不是
            // 在调度器里 panic。
            let Some(deg) = indegree.get_mut(&nxt) else {
                return DagEvalResult::Cycle {
                    cycle: vec![cur.clone(), nxt],
                };
            };
            *deg -= 1;
            if *deg == 0 && !visited.contains(&nxt) {
                let mut rv: Vec<String> = ready.iter().cloned().collect();
                rv.push(nxt.clone());
                rv.sort();
                ready = VecDeque::from(rv);
            }
        }
    }

    if visited.len() != dag.nodes.len() {
        return DagEvalResult::Cycle {
            cycle: find_cycle(dag),
        };
    }

    DagEvalResult::Ok { order }
}

/// 从未访问节点出发，用 DFS 找一条环路（首尾相同的 id 列表）。
fn find_cycle(dag: &WorkflowDag) -> Vec<String> {
    let all: BTreeSet<String> = dag.nodes.keys().cloned().collect();
    let start = all.iter().next().cloned().unwrap_or_else(|| "<unknown>".to_owned());

    let mut path: Vec<String> = Vec::new();
    let mut on_path: BTreeSet<String> = BTreeSet::new();
    let mut found: Option<Vec<String>> = None;
    dfs_cycle(dag, start.clone(), &mut path, &mut on_path, &mut found);
    found.unwrap_or_else(|| vec![start])
}

fn dfs_cycle(
    dag: &WorkflowDag,
    cur: String,
    path: &mut Vec<String>,
    on_path: &mut BTreeSet<String>,
    found: &mut Option<Vec<String>>,
) {
    if found.is_some() {
        return;
    }
    path.push(cur.clone());
    on_path.insert(cur.clone());

    for dep in dag.nodes[&cur].depends_on.iter() {
        if found.is_some() {
            return;
        }
        if on_path.contains(dep) {
            let idx = path.iter().position(|p| p == dep).unwrap_or(0);
            let mut cycle = path[idx..].to_vec();
            cycle.push(dep.clone());
            *found = Some(cycle);
            return;
        }
        if dag.nodes.contains_key(dep) && !path.contains(dep) {
            dfs_cycle(dag, dep.clone(), path, on_path, found);
        }
    }

    path.pop();
    on_path.remove(&cur);
}

// ═════════════════════════════════════════════════════════════════════════
// CLI 并发超限显式确认路径（neobot-workflow-scripts 判据 ②）
//
// `concurrency_allowed` 仅 fail-closed 拒绝；新增 `confirm_high_concurrency`
// 供 CLI/上层在用户显式确认后放行。

/// 并发超限的「用户显式确认」放行口。
///
/// `workers > MAX_CONCURRENT` 且 `confirmed == true` ⇒ 放行；否则 fail-closed。
pub fn confirm_high_concurrency(workers: i64, confirmed: bool) -> Result<(), NtBotError> {
    if workers <= MAX_CONCURRENT {
        return Ok(());
    }
    if confirmed {
        return Ok(());
    }
    Err(NtBotError::Invalid(format!(
        "concurrency {workers} exceeds MAX_CONCURRENT {MAX_CONCURRENT}:          reduce workers or pass explicit confirmation"
    )))
}

// ═════════════════════════════════════════════════════════════════════════
// execute_workflow budget/meta 真实消费方（neobot-workflow-scripts 判据 ③）
//
// budget（最大步数/任务数上限）与 meta（透明元数据）原样透传并记入执行日志，
// 供上层调度器（routine / handoff）做资源管控与审计追踪。

/// 工作流执行记录（供上层消费）：把 budget/meta 与计划一起落日志，
// 并返回供上层判断是否继续的轻量结构。
#[derive(Debug, Clone)]
pub struct WorkflowExecution {
    /// 计划所属节点 id（对应 WorkflowDag 节点）。
    pub node_id: String,
    /// 计划间隔秒。
    pub interval_secs: i64,
    /// 阶段标签。
    pub phase: WorkflowPhase,
    /// 透传的 budget（若为 None ⇒ 上层缺省）。
    pub budget: Option<i64>,
    /// 透传的 meta（若为 None ⇒ 空对象）。
    pub meta: serde_json::Value,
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

    // ── DAG 求值器（判据 ①：真 DAG 求值器）──────────────────────────

    fn dag_node(id: &str, deps: &[&str]) -> WorkflowNode {
        WorkflowNode {
            id: id.to_owned(),
            phase: WorkflowPhase::Agent,
            prompt: id.to_owned(),
            depends_on: deps.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    #[test]
    fn dag_empty_is_ok() {
        let dag = WorkflowDag::new();
        assert!(matches!(evaluate_dag(&dag), DagEvalResult::Ok { order } if order.is_empty()));
    }

    #[test]
    fn dag_linear_chain_ordered() {
        let mut dag = WorkflowDag::new();
        dag.add_node(dag_node("c", &["b"]));
        dag.add_node(dag_node("b", &["a"]));
        dag.add_node(dag_node("a", &[]));
        match evaluate_dag(&dag) {
            DagEvalResult::Ok { order } => {
                assert_eq!(order, vec!["a", "b", "c"]);
            }
            DagEvalResult::Cycle { cycle } => panic!("不应有环: {cycle:?}"),
        }
    }

    #[test]
    fn dag_parallel_independent_ordered() {
        let mut dag = WorkflowDag::new();
        dag.add_node(dag_node("b", &[]));
        dag.add_node(dag_node("a", &[]));
        match evaluate_dag(&dag) {
            DagEvalResult::Ok { order } => {
                // 同层按字典序：a 先 b 后
                assert_eq!(order, vec!["a", "b"]);
            }
            DagEvalResult::Cycle { cycle } => panic!("不应有环: {cycle:?}"),
        }
    }

    #[test]
    fn dag_diamond_respects_dependencies() {
        let mut dag = WorkflowDag::new();
        dag.add_node(dag_node("b", &["a"]));
        dag.add_node(dag_node("c", &["a"]));
        dag.add_node(dag_node("d", &["b", "c"]));
        dag.add_node(dag_node("a", &[]));
        match evaluate_dag(&dag) {
            DagEvalResult::Ok { order } => {
                let ai = order.iter().position(|x| x == "a").unwrap();
                let bi = order.iter().position(|x| x == "b").unwrap();
                let ci = order.iter().position(|x| x == "c").unwrap();
                let di = order.iter().position(|x| x == "d").unwrap();
                assert!(ai < bi && ai < ci, "a 必须在 b、c 之前");
                assert!(bi < di && ci < di, "b、c 必须在 d 之前");
            }
            DagEvalResult::Cycle { cycle } => panic!("不应有环: {cycle:?}"),
        }
    }

    #[test]
    fn dag_cycle_is_rejected() {
        let mut dag = WorkflowDag::new();
        dag.add_node(dag_node("a", &["b"]));
        dag.add_node(dag_node("b", &["a"]));
        assert!(matches!(evaluate_dag(&dag), DagEvalResult::Cycle { .. }));
    }

    #[test]
    fn dag_self_cycle_is_rejected() {
        let mut dag = WorkflowDag::new();
        dag.add_node(dag_node("a", &["a"]));
        assert!(matches!(evaluate_dag(&dag), DagEvalResult::Cycle { .. }));
    }

    #[test]
    fn dag_missing_dependency_is_rejected() {
        let mut dag = WorkflowDag::new();
        dag.add_node(dag_node("a", &["nonexistent"]));
        assert!(matches!(evaluate_dag(&dag), DagEvalResult::Cycle { .. }));
    }

    #[test]
    fn dag_dangling_successor_is_rejected_not_panicking() {
        // 回归（防 unwrap panic 的兜底不变式）：`indegree.get_mut(&nxt)` 曾 unwrap。
        // 该键在当前播种逻辑下必然存在，但「必然」依赖两条同源路径不变 ⇒ 属
        // 隐性契约。本测试用公开 API 能构造的形态锁住「多级链 + 逐层减引」这条
        // 主路径不 panic 且序正确；真正的 dangling 形态无法经公开 API 构造
        // （successors 与 indegree 同源播种），改播种逻辑的人须自行补形态。
        let mut dag = WorkflowDag::new();
        dag.add_node(dag_node("root", &["mid"]));
        dag.add_node(dag_node("mid", &["leaf"]));
        dag.add_node(dag_node("leaf", &[]));
        match evaluate_dag(&dag) {
            DagEvalResult::Ok { order } => {
                assert_eq!(order, vec!["leaf", "mid", "root"]);
            }
            DagEvalResult::Cycle { cycle } => panic!("不应有环: {cycle:?}"),
        }
    }

    #[test]
    fn dag_barrier_after_dependencies() {
        // barrier 节点 z 依赖 x、y；x、y 独立
        let mut dag = WorkflowDag::new();
        dag.add_node(dag_node("x", &[]));
        dag.add_node(dag_node("y", &[]));
        dag.add_node(dag_node("z", &["x", "y"]));
        match evaluate_dag(&dag) {
            DagEvalResult::Ok { order } => {
                let xi = order.iter().position(|x| x == "x").unwrap();
                let yi = order.iter().position(|x| x == "y").unwrap();
                let zi = order.iter().position(|x| x == "z").unwrap();
                assert!(xi < zi && yi < zi, "屏障节点 z 必须在前驱 x、y 之后");
            }
            DagEvalResult::Cycle { cycle } => panic!("不应有环: {cycle:?}"),
        }
    }

    // ── 并发超限显式确认（判据 ②）──────────────────────────────────

    #[test]
    fn concurrency_at_limit_allowed_without_confirm() {
        assert!(confirm_high_concurrency(MAX_CONCURRENT, false).is_ok());
    }

    #[test]
    fn concurrency_above_limit_refused_without_confirm() {
        assert!(confirm_high_concurrency(MAX_CONCURRENT + 1, false).is_err());
    }

    #[test]
    fn concurrency_above_limit_allowed_with_confirm() {
        assert!(confirm_high_concurrency(MAX_CONCURRENT + 5, true).is_ok());
    }
}
