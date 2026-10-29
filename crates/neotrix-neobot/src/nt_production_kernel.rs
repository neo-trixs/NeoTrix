//! `nt_production_kernel` — 跨域生产核.
//!
//! ## 一个核，而不是每种作品一套流水线
//!
//! 小说、短剧、游戏、讲解视频在表面上是四种产物，但它们的生产失败方式相同：
//! 目标没写清、设定前后矛盾、结果无法复现、把采样噪声当结论、改一处不知道
//! 要重跑哪些、费用只有估算没有实际。本模块把这六件事固化为类型与纯判定，
//! 产物格式只作为最后一步的投影（projection）。
//!
//! 因此这里的「核心生产能力」不是某个生成器，而是**验收与可重放的结构**：
//! 换一个生成器、换一种交付物，结构不变。
//!
//! ## 来源与取舍（NTS-B10：只取判据，不复制实现）
//!
//! | 来源 | 许可 | 取的是什么 |
//! |---|---|---|
//! | `looplj/reveric` | AGPL-3.0，只取设计 | 设定库 + 关系演变 + 连续性核验 |
//! | `ArcReel/ArcReel` | AGPL-3.0，只取设计 | 分阶段可恢复流水线 + 单资产回滚 + 估算/实际费用 |
//! | `chugligames/game-balance-audit` | MIT | 目标先写成可检查项；能精确算的精确算，其余固定种子模拟并报区间；采样噪声内的偏差记 borderline 而非发现 |
//! | `lightpanda-io/browser` | AGPL-3.0，只取设计 | 探索一次，产出确定性脚本零 token 重放 |
//! | `undefined-ui/explain-skill` | MIT | 简化不得丢事实 |
//! | `KeygraphHQ/shannon` | AGPL-3.0，只取设计 | 没有可复现证据就不算发现 |
//!
//! ## 边界
//!
//! 本模块**不调用模型、不读网络、不写文件**。它只做纯判定，
//! 因而同一输入必须得到同一结论（可重放、可单测）。
//!
//! ## 与既有模块的分工
//!
//! - `nt_determinism` 提供摘要与无状态采样；本模块只用它的 [`Digest`] 构造重放键。
//! - `nt_cost` / `nt_prices` 管计价；本模块只承载「估算与实际」这一对照对。
//! - `nt_evidence` 判一段文本有没有支撑；本模块判一条目标有没有被测量、是否越界。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::nt_determinism::Digest;

/// 交付物种类。它只影响默认计划的投影步，不影响验收结构。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliverableKind {
    Novel,
    Screenplay,
    Video,
    Game,
    Explainer,
    Document,
    Software,
    Other,
}

impl DeliverableKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Novel => "novel",
            Self::Screenplay => "screenplay",
            Self::Video => "video",
            Self::Game => "game",
            Self::Explainer => "explainer",
            Self::Document => "document",
            Self::Software => "software",
            Self::Other => "other",
        }
    }

    /// 解析交付物种类；未知值返回 `None`（不静默落到 Other）。
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        Some(match raw.trim().to_ascii_lowercase().as_str() {
            "novel" => Self::Novel,
            "screenplay" | "script" => Self::Screenplay,
            "video" | "film" => Self::Video,
            "game" => Self::Game,
            "explainer" => Self::Explainer,
            "document" | "doc" => Self::Document,
            "software" | "code" => Self::Software,
            "other" => Self::Other,
            _ => return None,
        })
    }
}

// ─────────────────────────── 目标契约 ───────────────────────────

/// 单条目标的判据。数值一律用 `f64`，整数指标由调用方自行转换。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckRule {
    /// 越大越好，至少达到阈值。
    AtLeast(f64),
    /// 越小越好，不得超过阈值。
    AtMost(f64),
    /// 落在闭区间内。
    Within { min: f64, max: f64 },
}

/// 一条可检查的目标。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GoalCheck {
    pub id: String,
    /// 用一句话写清这条目标，给人看，也是报告里的原文。
    pub statement: String,
    /// 对应 [`Measurement::metric`]。
    pub metric: String,
    pub rule: CheckRule,
    /// 浮点比较的绝对容差（默认 0）。它不是采样噪声，采样噪声看 `ci95`。
    #[serde(default)]
    pub tolerance: f64,
    /// 硬目标：未达标或未测量都会阻止发布。
    #[serde(default)]
    pub hard: bool,
}

impl GoalCheck {
    #[must_use]
    pub fn hard(id: &str, statement: &str, metric: &str, rule: CheckRule) -> Self {
        Self {
            id: id.to_owned(),
            statement: statement.to_owned(),
            metric: metric.to_owned(),
            rule,
            tolerance: 0.0,
            hard: true,
        }
    }

    /// 相对阈值的余量：正数表示满足，负数表示差多少。
    #[must_use]
    pub fn margin(&self, value: f64) -> f64 {
        match self.rule {
            CheckRule::AtLeast(t) => value - t,
            CheckRule::AtMost(t) => t - value,
            CheckRule::Within { min, max } => (value - min).min(max - value),
        }
    }
}

/// 一条实际测量。`value = None` 表示**未测量**，与「测得为 0」是两件事。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
    pub metric: String,
    pub value: Option<f64>,
    /// 该值是否由精确计算/穷举得到。
    #[serde(default)]
    pub exact: bool,
    /// 采样次数；精确值填 0。
    #[serde(default)]
    pub runs: u32,
    /// 95% 置信区间的半宽；只有采样值才需要。
    #[serde(default)]
    pub ci95: Option<f64>,
}

impl Measurement {
    #[must_use]
    pub fn exact(metric: &str, value: f64) -> Self {
        Self { metric: metric.to_owned(), value: Some(value), exact: true, runs: 0, ci95: None }
    }

    /// 未测量：知道自己该测，但没有可信来源。判定恒为 [`Verdict::NotMeasured`]。
    #[must_use]
    pub fn unmeasured(metric: &str) -> Self {
        Self { metric: metric.to_owned(), value: None, exact: true, runs: 0, ci95: None }
    }

    #[must_use]
    pub fn sampled(metric: &str, value: f64, runs: u32, ci95: f64) -> Self {
        Self {
            metric: metric.to_owned(),
            value: Some(value),
            exact: false,
            runs,
            ci95: Some(ci95),
        }
    }
}

/// 单条目标的判定结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// 达标。
    Pass,
    /// 未达标，且超出采样噪声。
    Fail,
    /// 未达标，但差距落在 95% 区间内：不算发现，算「证据不足」。
    Borderline,
    /// 没有测量值，或采样没有给区间：**未测量**，不得当成达标。
    NotMeasured,
}

impl Verdict {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Borderline => "borderline",
            Self::NotMeasured => "not_measured",
        }
    }
}

/// 判定一条目标。
///
/// 优先级：未测量 > 采样无区间 > 规则判定。
/// 采样未达标且差距在 `ci95` 内 ⇒ [`Verdict::Borderline`]。
#[must_use]
pub fn evaluate(check: &GoalCheck, measurement: &Measurement) -> Verdict {
    let Some(value) = measurement.value else {
        return Verdict::NotMeasured;
    };
    if !value.is_finite() {
        return Verdict::NotMeasured;
    }
    if !measurement.exact && (measurement.runs == 0 || measurement.ci95.is_none()) {
        // 采样值却没有次数或区间：可以看，但不能据此下结论。
        return Verdict::NotMeasured;
    }
    let margin = check.margin(value);
    if margin + check.tolerance.max(0.0) >= 0.0 {
        return Verdict::Pass;
    }
    let miss = -margin;
    match measurement.ci95 {
        Some(ci) if !measurement.exact && ci > 0.0 && ci >= miss => Verdict::Borderline,
        _ => Verdict::Fail,
    }
}

// ─────────────────────────── 设定与连续性 ───────────────────────────

/// 一个事实。`valid_to = None` 表示仍然有效；有效期按**半开区间** `[from, to)`，
/// 便于首尾相接的演变不判成冲突。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    pub id: String,
    pub subject: String,
    pub predicate: String,
    pub value: String,
    #[serde(default)]
    pub valid_from: i64,
    #[serde(default)]
    pub valid_to: Option<i64>,
    #[serde(default)]
    pub source: String,
    #[serde(default = "one")]
    pub confidence: f64,
}

fn one() -> f64 {
    1.0
}

impl Fact {
    #[must_use]
    pub fn new(id: &str, subject: &str, predicate: &str, value: &str, valid_from: i64) -> Self {
        Self {
            id: id.to_owned(),
            subject: subject.to_owned(),
            predicate: predicate.to_owned(),
            value: value.to_owned(),
            valid_from,
            valid_to: None,
            source: String::new(),
            confidence: 1.0,
        }
    }

    #[must_use]
    pub fn until(mut self, valid_to: i64) -> Self {
        self.valid_to = Some(valid_to);
        self
    }

    #[must_use]
    pub fn with_source(mut self, source: &str) -> Self {
        self.source = source.to_owned();
        self
    }

    /// 两个有效期是否重叠（半开区间 `[from, to)`）。
    fn overlaps(&self, other: &Self) -> bool {
        let a_end = self.valid_to.unwrap_or(i64::MAX);
        let b_end = other.valid_to.unwrap_or(i64::MAX);
        self.valid_from < b_end && other.valid_from < a_end
    }
}

/// 一处设定冲突。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contradiction {
    pub subject: String,
    pub predicate: String,
    pub left: String,
    pub left_value: String,
    pub right: String,
    pub right_value: String,
}

/// 设定库。`single_valued` 列出「同一主体同一时间只能有一个值」的谓词对。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Canon {
    #[serde(default)]
    pub facts: Vec<Fact>,
    /// `(subject, predicate)`：同一主体同一时间只能取一个值。
    #[serde(default)]
    pub single_valued: BTreeSet<(String, String)>,
}

impl Canon {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_facts(facts: Vec<Fact>) -> Self {
        Self { facts, single_valued: BTreeSet::new() }
    }

    /// 声明某个主体的某谓词为单值。
    pub fn single_valued(&mut self, subject: &str, predicate: &str) {
        self.single_valued.insert((subject.to_owned(), predicate.to_owned()));
    }

    /// 同一主体、同一谓词、有效期重叠、值不同 ⇒ 冲突。
    ///
    /// 只在 `single_valued` 声明过的谓词上判；一对冲突只报一次。
    #[must_use]
    pub fn contradictions(&self) -> Vec<Contradiction> {
        let mut out = Vec::new();
        for (i, a) in self.facts.iter().enumerate() {
            if !self.single_valued.contains(&(a.subject.clone(), a.predicate.clone())) {
                continue;
            }
            for b in self.facts.iter().skip(i + 1) {
                if a.subject != b.subject || a.predicate != b.predicate || a.value == b.value {
                    continue;
                }
                if !a.overlaps(b) {
                    continue;
                }
                out.push(Contradiction {
                    subject: a.subject.clone(),
                    predicate: a.predicate.clone(),
                    left: a.id.clone(),
                    left_value: a.value.clone(),
                    right: b.id.clone(),
                    right_value: b.value.clone(),
                });
            }
        }
        out
    }

    /// 某个主体某谓词的时间线（按 `valid_from` 升序）。
    #[must_use]
    pub fn timeline(&self, subject: &str, predicate: &str) -> Vec<&Fact> {
        let mut rows: Vec<&Fact> = self
            .facts
            .iter()
            .filter(|f| f.subject == subject && f.predicate == predicate)
            .collect();
        rows.sort_by_key(|f| (f.valid_from, f.id.clone()));
        rows
    }

    /// 某时刻的有效取值（单值谓词应当最多一个）。
    #[must_use]
    pub fn value_at(&self, subject: &str, predicate: &str, at: i64) -> Option<&str> {
        self.facts
            .iter()
            .find(|f| {
                f.subject == subject
                    && f.predicate == predicate
                    && f.valid_from <= at
                    && f.valid_to.map_or(true, |end| at < end)
            })
            .map(|f| f.value.as_str())
    }
}

// ─────────────────────────── 计划与选择性重跑 ───────────────────────────

/// 阶段种类。八段是跨域不变的部分；`Adapt` / `Simulate` 按交付物插入。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageKind {
    /// 读入任务与材料，产出目标契约。
    Intake,
    /// 建设定库。
    Canon,
    /// 拆阶段、定依赖。
    Plan,
    /// 生成草稿/素材。
    Materialize,
    /// 改编（小说到剧本、剧本到分镜）。
    Adapt,
    /// 模拟（游戏平衡、规则推演）。
    Simulate,
    /// 一致性审计。
    Audit,
    /// 目标验收。
    Evaluate,
    /// 合成母版。
    Compose,
    /// 投影为交付物。
    Project,
}

impl StageKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Intake => "intake",
            Self::Canon => "canon",
            Self::Plan => "plan",
            Self::Materialize => "materialize",
            Self::Adapt => "adapt",
            Self::Simulate => "simulate",
            Self::Audit => "audit",
            Self::Evaluate => "evaluate",
            Self::Compose => "compose",
            Self::Project => "project",
        }
    }
}

/// 一个计划阶段。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stage {
    pub id: String,
    pub kind: StageKind,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub produces: Vec<String>,
    /// 执行该阶段所需的生成能力（如 `text.generate`）。
    #[serde(default)]
    pub capability: String,
}

impl Stage {
    #[must_use]
    pub fn new(id: &str, kind: StageKind) -> Self {
        Self {
            id: id.to_owned(),
            kind,
            depends_on: Vec::new(),
            produces: Vec::new(),
            capability: String::new(),
        }
    }

    #[must_use]
    pub fn after(mut self, deps: &[&str]) -> Self {
        self.depends_on = deps.iter().map(|d| (*d).to_owned()).collect();
        self
    }

    #[must_use]
    pub fn producing(mut self, out: &[&str]) -> Self {
        self.produces = out.iter().map(|o| (*o).to_owned()).collect();
        self
    }

    #[must_use]
    pub fn requiring(mut self, capability: &str) -> Self {
        self.capability = capability.to_owned();
        self
    }
}

/// 计划错误。不静默修复。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    Empty,
    DuplicateStage(String),
    UnknownDependency { stage: String, dependency: String },
    Cycle(Vec<String>),
}

impl std::fmt::Display for PlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "计划为空"),
            Self::DuplicateStage(id) => write!(f, "阶段 id 重复: {id}"),
            Self::UnknownDependency { stage, dependency } => {
                write!(f, "阶段 {stage} 依赖不存在的 {dependency}")
            }
            Self::Cycle(ids) => write!(f, "计划有环: {}", ids.join(" -> ")),
        }
    }
}

/// 一条生产计划（有向无环图）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductionPlan {
    #[serde(default)]
    pub stages: Vec<Stage>,
}

impl ProductionPlan {
    #[must_use]
    pub fn new(stages: Vec<Stage>) -> Self {
        Self { stages }
    }

    /// 拓扑序。同层按 id 排序，保证同一计划每次得到同一顺序。
    pub fn topo_order(&self) -> Result<Vec<&Stage>, PlanError> {
        if self.stages.is_empty() {
            return Err(PlanError::Empty);
        }
        let mut by_id: BTreeMap<&str, &Stage> = BTreeMap::new();
        for stage in &self.stages {
            if by_id.insert(stage.id.as_str(), stage).is_some() {
                return Err(PlanError::DuplicateStage(stage.id.clone()));
            }
        }
        for stage in &self.stages {
            for dep in &stage.depends_on {
                if !by_id.contains_key(dep.as_str()) {
                    return Err(PlanError::UnknownDependency {
                        stage: stage.id.clone(),
                        dependency: dep.clone(),
                    });
                }
            }
        }
        let mut indegree: BTreeMap<&str, usize> = by_id
            .iter()
            .map(|(id, stage)| (*id, stage.depends_on.len()))
            .collect();
        let mut ready: BTreeSet<&str> =
            indegree.iter().filter(|(_, n)| **n == 0).map(|(id, _)| *id).collect();
        let mut order = Vec::with_capacity(self.stages.len());
        while let Some(id) = ready.iter().next().copied() {
            ready.remove(id);
            if let Some(stage) = by_id.get(id) {
                order.push(*stage);
            }
            for stage in &self.stages {
                if stage.depends_on.iter().any(|d| d == id) {
                    if let Some(n) = indegree.get_mut(stage.id.as_str()) {
                        *n = n.saturating_sub(1);
                        if *n == 0 {
                            ready.insert(stage.id.as_str());
                        }
                    }
                }
            }
        }
        if order.len() != self.stages.len() {
            let stuck: Vec<String> = self
                .stages
                .iter()
                .filter(|s| !order.iter().any(|o| o.id == s.id))
                .map(|s| s.id.clone())
                .collect();
            return Err(PlanError::Cycle(stuck));
        }
        Ok(order)
    }

    /// 某个产出被改动后，需要重跑的全部阶段（含直接与传递依赖）。
    #[must_use]
    pub fn invalidated_by(&self, changed_stage: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut queue = VecDeque::from([changed_stage.to_owned()]);
        while let Some(id) = queue.pop_front() {
            if out.insert(id.clone()) {
                for stage in &self.stages {
                    if stage.depends_on.iter().any(|d| d == &id) {
                        queue.push_back(stage.id.clone());
                    }
                }
            }
        }
        out
    }

    /// 计划需要但当前不可用的能力（按 id 排序、去重）。
    #[must_use]
    pub fn missing_capabilities(&self, available: &[String]) -> Vec<String> {
        let have: BTreeSet<&str> = available.iter().map(String::as_str).collect();
        let mut need = BTreeSet::new();
        for stage in &self.stages {
            if !stage.capability.is_empty() && !have.contains(stage.capability.as_str()) {
                need.insert(stage.capability.clone());
            }
        }
        need.into_iter().collect()
    }
}

/// 默认计划：八段不变，按交付物插入一个专门阶段。
///
/// 这是本模块对「不同作品共享同一套底层逻辑」的可执行表述；
/// 换交付物只换插入阶段与投影能力，验收结构不换。
#[must_use]
pub fn default_plan(kind: DeliverableKind) -> ProductionPlan {
    let (extra_kind, extra_id, extra_cap, project_cap) = match kind {
        DeliverableKind::Novel => {
            (StageKind::Adapt, "revision", "text.generate", "text.export")
        }
        DeliverableKind::Screenplay => {
            (StageKind::Adapt, "adapt", "text.generate", "screenplay.export")
        }
        DeliverableKind::Video => {
            (StageKind::Adapt, "storyboard", "image.generate", "video.render")
        }
        DeliverableKind::Game => {
            (StageKind::Simulate, "simulate", "code.execute", "game.package")
        }
        DeliverableKind::Explainer => {
            (StageKind::Adapt, "rung", "text.generate", "explainer.render")
        }
        DeliverableKind::Document => {
            (StageKind::Materialize, "draft", "text.generate", "document.export")
        }
        DeliverableKind::Software => {
            (StageKind::Materialize, "implement", "code.generate", "software.build")
        }
        DeliverableKind::Other => {
            (StageKind::Materialize, "materialize", "text.generate", "artifact.export")
        }
    };
    let materialize_cap = match kind {
        DeliverableKind::Video => "video.generate",
        DeliverableKind::Game | DeliverableKind::Software => "code.generate",
        _ => "text.generate",
    };
    ProductionPlan::new(vec![
        Stage::new("goals", StageKind::Intake)
            .producing(&["goal-contract"])
            .requiring("intake.parse"),
        Stage::new("canon", StageKind::Canon)
            .after(&["goals"])
            .producing(&["canon"])
            .requiring("memory.write"),
        Stage::new("plan", StageKind::Plan)
            .after(&["goals", "canon"])
            .producing(&["production-plan"]),
        Stage::new("materialize", StageKind::Materialize)
            .after(&["plan", "canon"])
            .producing(&["draft"])
            .requiring(materialize_cap),
        Stage::new(extra_id, extra_kind)
            .after(&["materialize"])
            .producing(&["adapted"])
            .requiring(extra_cap),
        Stage::new("audit", StageKind::Audit)
            .after(&[extra_id])
            .producing(&["audit-report"])
            .requiring("verify.continuity"),
        Stage::new("evaluate", StageKind::Evaluate)
            .after(&["audit"])
            .producing(&["evaluation"]),
        Stage::new("compose", StageKind::Compose)
            .after(&["audit", "evaluate"])
            .producing(&["master"]),
        Stage::new("project", StageKind::Project)
            .after(&["compose"])
            .producing(&["deliverable"])
            .requiring(project_cap),
    ])
}

// ─────────────────────────── 可重放 ───────────────────────────

/// 一次执行的复现键。相同键 ⇒ 相同输入、相同模型、相同种子。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunManifest {
    pub stage: String,
    pub seed: u64,
    pub model: String,
    pub prompt_hash: String,
    pub inputs_hash: String,
    #[serde(default)]
    pub engine_version: String,
}

impl RunManifest {
    /// 稳定重放键（十六进制）。字段逐个显式纳入，顺序固定。
    #[must_use]
    pub fn replay_key(&self) -> String {
        let digest = Digest::new()
            .section("stage")
            .field_str(&self.stage)
            .section("seed")
            .field_u64(self.seed)
            .section("model")
            .field_str(&self.model)
            .section("prompt")
            .field_str(&self.prompt_hash)
            .section("inputs")
            .field_str(&self.inputs_hash)
            .section("engine")
            .field_str(&self.engine_version)
            .finish();
        format!("{digest:016x}")
    }

    /// 两次执行是否可视为同一次（可重放）。
    #[must_use]
    pub fn is_replay_of(&self, other: &Self) -> bool {
        self.replay_key() == other.replay_key()
    }
}

// ─────────────────────────── 费用对照 ───────────────────────────

/// 估算与实际。`measured = false` 表示实际费用没有可信来源，不得当 0 报。
/// 派生 `Default` 是为了让持有它的结构能 `#[serde(default)]` 吸收旧记录。
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct CostPair {
    #[serde(default)]
    pub estimated_usd: Option<f64>,
    #[serde(default)]
    pub actual_usd: Option<f64>,
    #[serde(default)]
    pub measured: bool,
}

impl CostPair {
    #[must_use]
    pub fn new(estimated_usd: Option<f64>, actual_usd: Option<f64>, measured: bool) -> Self {
        Self { estimated_usd, actual_usd, measured }
    }

    /// 实际相对估算的偏差比例；缺任一侧或估算为 0 时返回 `None`。
    #[must_use]
    pub fn drift_ratio(&self) -> Option<f64> {
        let (Some(est), Some(act)) = (self.estimated_usd, self.actual_usd) else {
            return None;
        };
        if !self.measured || !est.is_finite() || !act.is_finite() || est <= 0.0 {
            return None;
        }
        Some((act - est) / est)
    }
}

// ─────────────────────────── 总报告 ───────────────────────────

/// 单条目标的落地结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GoalOutcome {
    pub id: String,
    pub statement: String,
    /// 从 [`GoalCheck::hard`] 复制而来，使报告自身可独立判定发布。
    pub hard: bool,
    pub verdict: Verdict,
    pub observed: Option<f64>,
    pub detail: String,
}

/// 生产核的报告。纯数据，可直接序列化给 UI 或 CI。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProductionReport {
    pub objective: String,
    pub deliverable: DeliverableKind,
    pub outcomes: Vec<GoalOutcome>,
    pub contradictions: Vec<Contradiction>,
    pub missing_capabilities: Vec<String>,
    pub plan_order: Vec<String>,
    pub plan_error: Option<String>,
    #[serde(default)]
    pub cost: Option<CostPair>,
}

impl ProductionReport {
    /// 是否可发布：计划有效、无设定冲突、所有硬目标都达标（borderline 不算发现）。
    ///
    /// 软目标只记录、不阻断；硬目标未测量同样阻断（未测量不等于达标）。
    #[must_use]
    pub fn release_ready(&self) -> bool {
        if self.plan_error.is_some() || !self.contradictions.is_empty() {
            return false;
        }
        self.outcomes
            .iter()
            .all(|o| !o.hard || matches!(o.verdict, Verdict::Pass | Verdict::Borderline))
    }

    /// 阻止发布的全部原因；空表示可发布。
    #[must_use]
    pub fn blocking_reasons(&self) -> Vec<String> {
        let mut reasons = Vec::new();
        if let Some(err) = &self.plan_error {
            reasons.push(format!("计划无效: {err}"));
        }
        for c in &self.contradictions {
            reasons.push(format!(
                "设定冲突: {} 的 {} 同时为 {} 与 {}",
                c.subject, c.predicate, c.left_value, c.right_value
            ));
        }
        for o in &self.outcomes {
            if !o.hard {
                continue;
            }
            match o.verdict {
                Verdict::Fail => reasons.push(format!("硬目标未达标: {} ({})", o.id, o.statement)),
                Verdict::NotMeasured => {
                    reasons.push(format!("硬目标未测量: {} ({})", o.id, o.statement))
                }
                Verdict::Pass | Verdict::Borderline => {}
            }
        }
        reasons
    }

    /// 给人看的紧凑摘要（每行一件事）。
    #[must_use]
    pub fn summary_lines(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "objective: {} | deliverable: {}",
            self.objective,
            self.deliverable.as_str()
        )];
        lines.push(format!("plan: {}", self.plan_order.join(" -> ")));
        for o in &self.outcomes {
            let observed = o.observed.map_or_else(|| "n/a".to_owned(), |v| format!("{v}"));
            lines.push(format!("goal {}: {} (observed {observed})", o.id, o.verdict.as_str()));
        }
        for c in &self.contradictions {
            lines.push(format!(
                "contradiction: {} {} = {} / {}",
                c.subject, c.predicate, c.left_value, c.right_value
            ));
        }
        if !self.missing_capabilities.is_empty() {
            lines.push(format!("missing capabilities: {}", self.missing_capabilities.join(", ")));
        }
        if let Some(cost) = self.cost {
            let drift = cost
                .drift_ratio()
                .map_or_else(|| "n/a".to_owned(), |d| format!("{:+.1}%", d * 100.0));
            lines.push(format!(
                "cost: estimated {:?} actual {:?} measured {} drift {}",
                cost.estimated_usd, cost.actual_usd, cost.measured, drift
            ));
        }
        lines.push(format!("release_ready: {}", self.release_ready()));
        lines
    }
}

/// 内部辅助已删除：报告的 `hard` 字段是单一真源。

/// 生产核的入口：一次纯判定。
///
/// 不做 IO、不调模型。计划、检查项、测量、设定库都是入参。
#[must_use]
pub fn audit(
    objective: &str,
    deliverable: DeliverableKind,
    checks: &[GoalCheck],
    measurements: &[Measurement],
    canon: &Canon,
    plan: &ProductionPlan,
    available_capabilities: &[String],
    cost: Option<CostPair>,
) -> ProductionReport {
    let by_metric: BTreeMap<&str, &Measurement> =
        measurements.iter().map(|m| (m.metric.as_str(), m)).collect();
    let outcomes = checks
        .iter()
        .map(|check| {
            let measurement = by_metric.get(check.metric.as_str()).copied();
            let verdict = match measurement {
                Some(m) => evaluate(check, m),
                None => Verdict::NotMeasured,
            };
            let observed = measurement.and_then(|m| m.value);
            let detail = match (verdict, measurement) {
                (Verdict::NotMeasured, None) => format!("没有指标 {} 的测量", check.metric),
                (Verdict::NotMeasured, Some(m)) => format!(
                    "指标 {} 不可判定 (exact={}, runs={}, ci95={:?})",
                    check.metric, m.exact, m.runs, m.ci95
                ),
                (Verdict::Borderline, Some(m)) => format!(
                    "差距落在 95% 区间内 (ci95={:?})，记为证据不足而非发现",
                    m.ci95
                ),
                (Verdict::Pass, Some(m)) => format!("余量 {}", check.margin(m.value.unwrap_or_default())),
                (Verdict::Fail, Some(m)) => format!("差距 {}", -check.margin(m.value.unwrap_or_default())),
                _ => String::new(),
            };
            GoalOutcome {
                id: check.id.clone(),
                statement: check.statement.clone(),
                hard: check.hard,
                verdict,
                observed,
                detail,
            }
        })
        .collect();
    let (plan_order, plan_error) = match plan.topo_order() {
        Ok(order) => (order.iter().map(|s| s.id.clone()).collect(), None),
        Err(err) => (Vec::new(), Some(err.to_string())),
    };
    ProductionReport {
        objective: objective.to_owned(),
        deliverable,
        outcomes,
        contradictions: canon.contradictions(),
        missing_capabilities: plan.missing_capabilities(available_capabilities),
        plan_order,
        plan_error,
        cost,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(rule: CheckRule) -> GoalCheck {
        GoalCheck::hard("g", "目标", "m", rule)
    }

    #[test]
    fn exact_pass_and_fail() {
        assert_eq!(
            evaluate(&check(CheckRule::AtLeast(10.0)), &Measurement::exact("m", 10.0)),
            Verdict::Pass
        );
        assert_eq!(
            evaluate(&check(CheckRule::AtLeast(10.0)), &Measurement::exact("m", 9.0)),
            Verdict::Fail
        );
    }

    #[test]
    fn sampled_miss_inside_interval_is_borderline() {
        let m = Measurement::sampled("m", 9.5, 1000, 0.6);
        assert_eq!(evaluate(&check(CheckRule::AtLeast(10.0)), &m), Verdict::Borderline);
    }

    #[test]
    fn sampled_miss_outside_interval_is_fail() {
        let m = Measurement::sampled("m", 9.0, 1000, 0.5);
        assert_eq!(evaluate(&check(CheckRule::AtLeast(10.0)), &m), Verdict::Fail);
    }

    #[test]
    fn missing_value_is_not_measured_not_zero() {
        let m = Measurement {
            metric: "m".into(),
            value: None,
            exact: true,
            runs: 0,
            ci95: None,
        };
        assert_eq!(evaluate(&check(CheckRule::AtMost(0.0)), &m), Verdict::NotMeasured);
    }

    #[test]
    fn sampled_without_interval_is_not_measured() {
        let m = Measurement {
            metric: "m".into(),
            value: Some(5.0),
            exact: false,
            runs: 0,
            ci95: None,
        };
        assert_eq!(evaluate(&check(CheckRule::AtLeast(1.0)), &m), Verdict::NotMeasured);
    }

    #[test]
    fn tolerance_applies_to_float_equality() {
        let mut c = check(CheckRule::AtLeast(1.0));
        assert_eq!(evaluate(&c, &Measurement::exact("m", 0.999)), Verdict::Fail);
        c.tolerance = 0.01;
        assert_eq!(evaluate(&c, &Measurement::exact("m", 0.999)), Verdict::Pass);
    }

    #[test]
    fn within_rule_checks_both_edges() {
        let c = check(CheckRule::Within { min: 1.0, max: 3.0 });
        assert_eq!(evaluate(&c, &Measurement::exact("m", 2.0)), Verdict::Pass);
        assert_eq!(evaluate(&c, &Measurement::exact("m", 0.5)), Verdict::Fail);
    }

    #[test]
    fn contradiction_only_for_single_valued_overlapping() {
        let mut canon = Canon::with_facts(vec![
            Fact::new("f1", "林昭", "身份", "刑警", 1).until(10),
            Fact::new("f2", "林昭", "身份", "逃犯", 5).until(20),
        ]);
        assert!(canon.contradictions().is_empty(), "未声明单值时不判冲突");
        canon.single_valued("林昭", "身份");
        assert_eq!(canon.contradictions().len(), 1);
    }

    #[test]
    fn non_overlapping_facts_are_evolution_not_contradiction() {
        let mut canon = Canon::with_facts(vec![
            Fact::new("f1", "林昭", "身份", "刑警", 1).until(10),
            Fact::new("f2", "林昭", "身份", "逃犯", 10).until(20),
        ]);
        canon.single_valued("林昭", "身份");
        assert!(canon.contradictions().is_empty(), "首尾相接是演变，不是冲突");
        assert_eq!(canon.value_at("林昭", "身份", 12), Some("逃犯"));
        assert_eq!(canon.timeline("林昭", "身份").len(), 2);
    }

    #[test]
    fn plan_topo_is_stable_and_detects_cycles() {
        let plan = default_plan(DeliverableKind::Video);
        let order: Vec<_> = plan.topo_order().expect("default plan").iter().map(|s| s.id.clone()).collect();
        assert_eq!(order.first().map(String::as_str), Some("goals"));
        assert_eq!(order.last().map(String::as_str), Some("project"));

        let cyclic = ProductionPlan::new(vec![
            Stage::new("a", StageKind::Intake).after(&["b"]),
            Stage::new("b", StageKind::Canon).after(&["a"]),
        ]);
        assert!(matches!(cyclic.topo_order(), Err(PlanError::Cycle(_))));
    }

    #[test]
    fn invalidation_is_transitive() {
        let plan = default_plan(DeliverableKind::Novel);
        let hit = plan.invalidated_by("materialize");
        assert!(hit.contains("revision"));
        assert!(hit.contains("audit"));
        assert!(hit.contains("project"));
        assert!(!hit.contains("goals"));
    }

    #[test]
    fn missing_capabilities_are_sorted_unique() {
        let plan = default_plan(DeliverableKind::Game);
        let missing = plan.missing_capabilities(&["intake.parse".to_owned()]);
        assert!(missing.contains(&"code.generate".to_owned()));
        let mut sorted = missing.clone();
        sorted.sort();
        assert_eq!(missing, sorted);
    }

    #[test]
    fn replay_key_depends_on_every_field() {
        let base = RunManifest {
            stage: "materialize".into(),
            seed: 7,
            model: "m".into(),
            prompt_hash: "p".into(),
            inputs_hash: "i".into(),
            engine_version: "v1".into(),
        };
        assert!(base.is_replay_of(&base.clone()));
        let mut other = base.clone();
        other.seed = 8;
        assert!(!base.is_replay_of(&other));
    }

    #[test]
    fn unmeasured_is_not_measured_and_zero_is_measured() {
        let check = GoalCheck::hard("x", "x 至少 0", "x", CheckRule::AtLeast(0.0));
        assert_eq!(evaluate(&check, &Measurement::unmeasured("x")), Verdict::NotMeasured);
        assert_eq!(evaluate(&check, &Measurement::exact("x", 0.0)), Verdict::Pass);
    }

    #[test]
    fn audit_marks_hard_not_measured_as_blocking() {
        let checks = vec![GoalCheck::hard("episodes", "集数达标", "episodes", CheckRule::AtLeast(12.0))];
        let report = audit(
            "12 集短剧",
            DeliverableKind::Video,
            &checks,
            &[],
            &Canon::new(),
            &default_plan(DeliverableKind::Video),
            &[],
            None,
        );
        assert!(!report.release_ready());
        assert!(report.blocking_reasons()[0].contains("未测量"));
    }

    #[test]
    fn audit_borderline_does_not_block_but_is_reported() {
        let checks = vec![GoalCheck::hard("rtp", "RTP 不超过 0.96", "rtp", CheckRule::AtMost(0.96))];
        let measurements = vec![Measurement::sampled("rtp", 0.965, 1000, 0.01)];
        let report = audit(
            "老虎机",
            DeliverableKind::Game,
            &checks,
            &measurements,
            &Canon::new(),
            &default_plan(DeliverableKind::Game),
            &["code.generate".to_owned()],
            None,
        );
        assert_eq!(report.outcomes[0].verdict, Verdict::Borderline);
        assert!(report.release_ready());
    }

    #[test]
    fn cost_drift_is_none_when_unmeasured() {
        assert_eq!(CostPair::new(Some(1.0), Some(2.0), false).drift_ratio(), None);
        let drift = CostPair::new(Some(1.0), Some(1.2), true).drift_ratio();
        assert!(drift.is_some_and(|d| (d - 0.2).abs() < 1e-9));
    }
}
