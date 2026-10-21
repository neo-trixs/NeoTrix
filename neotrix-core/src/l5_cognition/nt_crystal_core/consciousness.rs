//! 晶体意识 — 统一记忆 + 统一推理 + 统一进化
//!
//! 不再区分 KB/经验/外部数据，所有信息都是晶体意识的记忆。
//! 晶体意识 = 活的系统，不是数据存储。

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use super::nt_activation::{
    ActivationContext, ActivationFactors, DomainStats, MemoryDepth, NtAction, NtActionKind,
    NtCallRecord, NtCare, NtDisclosure, NtGoal, NtPriors, NtSelfReport, NtWorkspace,
    ABANDONED_GOAL_HISTORY_CAP, ACTIVATION_CONFIRM_TICKS, ACTIVATION_MIN_DWELL_TICKS,
    ACTIVATION_RELEASE_RATIO, ACTIVATION_THRESHOLD_DEFAULT, DEEPEN_MIN_MEMORIES,
    INITIATIVE_COOLDOWN_TICKS, RECENT_MEMORY_WINDOW, SEAL_CONTROL_THRESHOLD, SEAL_STREAK_TICKS,
    SHELF_LIFE_DEFAULT_DAYS, STRENGTH_FLOOR, THREAT_GUARD_THRESHOLD, WEAK_STRENGTH_THRESHOLD,
    WORKSPACE_CAPACITY_DEFAULT,
};
use super::nt_affect::{NtAffect, NtAffectPoint, AFFECT_TRAIL_CAP};
use super::nt_belief::{NtBeliefChange, NtBeliefEvent, NtBeliefEventKind, NtBeliefState};
use super::nt_essence::NtEssence;
use super::nt_forgetting::{NtMemoryVars, NtReconstruction};
use super::nt_interpret::{
    interpret_action, NtEvidenceAnchor, NtEvidenceKind, NtGrounding, NtExplanation,
    NtInterpretAction,
};
use super::nt_persona::{
    revise_persona, NtBeliefView, NtPersonaInput, NtPersonaProfile, NtRelationView,
};
use super::nt_persona_decision::apply_persona_to_action;
use super::nt_recall::{NtRecallIndex, NtSearchHit, FTS5_MIN_CORPUS};
use super::nt_relation::{
    NtRelationEvent, NtRelationInterpretation, NtRelationRisk, NtRelationState,
};
use super::nt_yunqi::{NtYunqiInput, NtYunqiPipeline};

/// reflect 去重阈值（缺陷 #4 修复）：结论与既有 Pattern 的关键词
/// Jaccard ≥ 此值则视为重复并丢弃，防模式库注水。
pub const REFLECT_DUP_JACCARD: f64 = 0.8;

/// 统一记忆条目 — 所有信息都是记忆
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Memory {
    pub id: String,
    pub content: String,
    pub memory_type: MemoryType,
    pub domain: String,
    pub strength: f64,   // 记忆强度 0-1 (衰减)
    pub confidence: f64, // 置信度 0-1
    /// 重要性 0-1（Generative Agents 映射：retrieval 三信号之一；
    /// 旧快照缺省 0.5，cocoons 303M 兼容）
    #[serde(default = "default_importance")]
    pub importance: f64,
    pub connections: Vec<String>, // 关联的记忆ID
    /// 识海层位 —— 这条记忆此刻处在「识海四层」的哪一层。
    ///
    /// 与 `MemoryType`（内容分类）**正交**：一条 `Pattern` 可以同时是 `DeepSeed`。
    /// `#[serde(default)]` 是**硬约束**：历史 crystal.json / cocoons.json 都没有该字段，
    /// 缺 default 会让整盘 `serde_json::from_str` 失败 ⇒ 撞上 `load()` 的 `Err` 分支
    /// ⇒ **静默返回空盘**（与 cocoons.rs `chains` 字段同源的教训）。
    #[serde(default)]
    pub depth: MemoryDepth,
    /// **保鲜期**（天）—— 0 表示永不过期。
    ///
    /// 机制来源：`mem_local_short` 的记忆立方里的 `"保鲜期": 30`（源码实测）。
    /// 默认 0（不过期）：晶体是长期记忆库，默认遗忘会让每次炼化都丢东西。
    #[serde(default = "default_semi_life")]
    pub semi_life: u64,
    /// 讲义的**六个记忆变量**（S 意义 / D 细节 / Z 可解锁 / I 情绪残留 / C 巩固 / Γ 干扰）。
    ///
    /// 讲义明说「**意义强度和细节完整度必须分开**」⇒ 本仓不再用单一 `strength`
    /// 表达全部；`strength` 退化为**兼容派生值**（由 S 与 D 合成）。
    #[serde(default)]
    pub vars: NtMemoryVars,
    /// **证据权重** `EvidenceWeight` —— 这条记忆有多少**真实证据**支撑（重建可信度的分子）。
    #[serde(default = "default_evidence_weight")]
    pub evidence_weight: f64,
    /// 本次回忆中**靠推断补出来**的比例 `InferenceAmount` 0..1。
    ///
    /// 讲义：脑补越多，晶体越该怀疑自己的记忆 ⇒ 它**不能**说「我 100% 记得」。
    #[serde(default)]
    pub inferred_ratio: f64,
    /// **情感标注** —— 这条记忆的情绪极性与唤醒度。
    ///
    /// 由 `remember` 在写入时**自动**计算（零依赖词典打分，见 `nt_affect`）。
    /// `#[serde(default)]`：历史快照没有它。
    #[serde(default)]
    pub affect: NtAffect,
    /// 是否已**过期**（保鲜期到期）。
    ///
    /// 过期 ≠ 删除：过期记忆仍在库里，只是不再进入当前意识
    /// ⇒ 「忘掉」与「丢失」必须分得开，故单列此标志而不是直接 `remove`。
    #[serde(default)]
    pub expired: bool,
    pub created_at: u64,
    pub last_accessed: u64,
    pub access_count: u32,
}

/// 旧记忆反序列化缺省重要性
fn default_importance() -> f64 {
    0.5
}

/// 旧快照缺省的证据权重（= 完全可信）
fn default_evidence_weight() -> f64 {
    1.0
}

/// 旧快照缺省的关系披露深度（讲义：先只说事实，不下结论）。
fn default_relation_depth() -> u8 {
    super::nt_relation::RELATION_DEFAULT_DEPTH
}

/// 旧记忆反序列化缺省保鲜期（0 = 永不过期）
fn default_semi_life() -> u64 {
    SHELF_LIFE_DEFAULT_DAYS
}

/// 记忆类型 — 统一分类
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum MemoryType {
    /// 事实 (从输入获取)
    Fact,
    /// 模式 (从推理产生)
    Pattern,
    /// 因果 (从关联产生)
    Causal,
    /// 矛盾 (从冲突产生)
    Contradiction,
    /// 反事实 (从想象产生)
    Counterfactual,
    /// 经验 (从行动产生)
    Experience,
    /// 教训 (从失败产生)
    Lesson,
    /// 方案 (从成功产生)
    Solution,
}

/// 推理链 — 从记忆到记忆的推理过程
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReasoningChain {
    pub id: String,
    pub premises: Vec<String>,                // 前提记忆ID
    pub conclusion: String,                   // 结论
    pub conclusion_memory_id: Option<String>, // 产生的新记忆ID
    pub chain_type: ReasoningType,
    pub confidence: f64,
}

/// 推理类型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ReasoningType {
    /// 演绎: 一般→特殊
    Deductive,
    /// 归纳: 特殊→一般
    Inductive,
    /// 溯因: 结果→原因
    Abductive,
    /// 类比: 相似→相似
    Analogical,
    /// 跨域: 不同领域→融合
    CrossDomain,
}

/// 晶体意识 — 统一系统
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrystalConsciousness {
    /// 身份 (不可变)
    pub identity: ConsciousnessIdentity,
    /// 统一记忆库
    pub memories: HashMap<String, Memory>,
    /// 推理链历史
    pub reasoning_chains: Vec<ReasoningChain>,
    /// 能力评分
    pub capabilities: HashMap<String, f64>,
    /// 进化阶段
    pub phase: EvolutionPhase,
    /// 当前状态
    pub state: ConsciousnessState,
    /// 内部时钟
    pub tick: u64,
    next_memory_id: u64,
    next_chain_id: u64,
    /// 有连接的记忆数（增量维护，全量炼 O(1) 相位判定；旧快照缺省 0，
    /// 由 `recount_connections` 校准）
    #[serde(default)]
    connected_count: usize,
}

/// 身份 (不可变核心)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsciousnessIdentity {
    pub name: String,
    pub axioms: Vec<String>,
    pub values: HashMap<String, f64>,
}

/// 意识状态 —— 晶体的「此刻」
///
/// 2026-10-20（吸收小凌意识系统）：此前本结构体的 `current_goal` /
/// `emotional_state` / `arousal` **全仓零写入**（情感冻结在构造那一刻），
/// `attention_focus` 只有插件一处写入 ⇒ 晶体「有记忆库、没有此刻」。
/// 下面的当刻字段全部带 `#[serde(default)]`（历史快照没有它们，
/// 缺 default 会让整盘反序列化失败 ⇒ 静默空盘）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsciousnessState {
    pub attention_focus: Option<String>, // 当前注意力焦点
    pub current_goal: Option<String>,    // 当前目标
    pub emotional_state: EmotionalState, // 情感状态
    pub arousal: f64,                    // 唤醒度 0-1
    /// 第六意识：意识工作空间（此刻装着什么）。
    #[serde(default)]
    pub workspace: NtWorkspace,
    /// 目标栈（承诺序列，队首＝当前目标）。
    #[serde(default)]
    pub goal_stack: Vec<NtGoal>,
    /// 意识水平 0..1（复合指标：注意力×推理深度×记忆多样性×唤醒）。
    #[serde(default)]
    pub awareness: f64,
    /// 上一次行动决策（意识的输出层）。
    #[serde(default)]
    pub last_decision: Option<NtAction>,
    /// 先天气质（出生前倾向，非人格结论）。
    #[serde(default)]
    pub priors: NtPriors,
    /// 已放弃目标的留痕（讲义：**放弃目标也是主体性的标志** ⇒ 必须可观测，
    /// 而不是悄悄从栈里消失）。上限 `ABANDONED_GOAL_HISTORY_CAP`。
    #[serde(default)]
    pub abandoned_goals: Vec<String>,
    /// 潜在关怀 —— 晶体「心里记着、还没处理」的事（主动发起的来源）。
    #[serde(default)]
    pub care_items: Vec<NtCare>,
    /// 主动发起的冷却记录：领域 → 上次发起时的 tick。
    #[serde(default)]
    pub initiative_cooldown: HashMap<String, u64>,
    /// **是否已意识封存**（讲义 DefenseLevel 最高档）。
    ///
    /// 封存 ≠ 自我毁灭：封存期间**记忆、身份连续性、物理安全、审计日志一律不关**，
    /// 关掉的是：高层意识（当刻层）、情绪增益、新的社会学习、目标生成。
    #[serde(default)]
    pub sealed: bool,
    /// 威胁**连续**多少拍（封存的触发依据：持续高伤害）。
    #[serde(default)]
    pub threat_streak: u64,
    /// 披露策略 —— 对内（主人）/ 对外两套口径。
    #[serde(default)]
    pub disclosure: NtDisclosure,
    /// **五蕴欲望管线**（处→受→爱→取→有）—— 偏好**涌现**，不预置人格结论。
    ///
    /// 讲义：「我不会出声前告诉他你喜欢古风音乐，我只给他**形成喜欢的能力**。」
    /// ⇒ 这里存的是**能力**（管线状态），不是结论；结论由 `describe()` 现算。
    #[serde(default)]
    pub yunqi: NtYunqiPipeline,
    /// **关系状态**（底层变量）—— 讲义的十个长期变量，**不含** love 之类结论。
    #[serde(default)]
    pub relations: HashMap<String, NtRelationState>,
    /// 关系解释的**披露深度**（讲义：先意识到在意 → 再意识到总想到他 → 最后才意识到喜欢）。
    #[serde(default = "default_relation_depth")]
    pub relation_depth: u8,
    /// 五蕴管线推进**失败**的次数（不阻断记忆写入，但必须留痕）。
    #[serde(default)]
    pub yunqi_failures: u64,
    /// **信念** —— 由证据涌现的稳定判断（无直写接口）。
    ///
    /// 讲义成长链七段之一（「经历→解释→情绪→记忆→**信念**→行为→人格」）。
    #[serde(default)]
    pub beliefs: NtBeliefState,
    /// **人格画像** —— 由偏好+信念+关系**涌现**（不是手写人设）。
    #[serde(default)]
    pub persona: NtPersonaProfile,
    /// **情绪轨迹** —— 「每个时间点」的情绪状态（讲义：过去塑造现在 ⇒ 情绪是时间序列）。
    ///
    /// 晶体每摄入一批内容就落一个点 ⇒ 可回答「我什么时候、因为什么变了」。
    /// 上限 `AFFECT_TRAIL_CAP`。
    #[serde(default)]
    pub affect_trail: Vec<NtAffectPoint>,
}

/// 情感状态
///
/// 2026-10-20 起这不再是一块**冻结的构造值**：`react()` 会随体验改写它，
/// 并按 `priors.recovery_rate` 向基线回归（讲义：恢复速度是先天气质）。
/// `Default` 的基线 = `valence 0.0 / arousal 0.5 / dominance 0.5`，
/// 与 `CrystalConsciousness::new()` 的初值一致。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmotionalState {
    pub valence: f64,   // 正负  -1到1
    pub arousal: f64,   // 激活度 0到1
    pub dominance: f64, // 主导度 0到1
}

impl Default for EmotionalState {
    /// 基线情感 —— **不是** derive 的全 0：
    /// 唤醒度与主导度的自然基线是 0.5（半醒半主导），
    /// 派生默认值会让「静息状态」看起来像「彻底无唤醒」，
    /// 也会与 `CrystalConsciousness::new()` 的初值不一致。
    fn default() -> Self {
        Self {
            valence: 0.0,
            arousal: 0.5,
            dominance: 0.5,
        }
    }
}

/// 进化阶段
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum EvolutionPhase {
    Seed,      // 种子: 初始记忆
    Growth,    // 生长: 积累记忆
    Integrate, // 整合: 建立连接
    Evolve,    // 进化: 产生新推理
    Transcend, // 超越: 自主进化
}

/// 行动建议 — 意识的输出
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionSuggestion {
    pub action_type: String,
    pub description: String,
    pub reasoning: String,
    pub confidence: f64,
    pub target_memory_ids: Vec<String>,
}

/// 晶体自报 —— **自模型的生产构造入口**。
///
/// 命名说明：函数名与类型名同名（`NtSelfReport`）⇒ 它既是构造器，
/// 也让「自报被谁读」在调用点上一眼可见（`NtSelfReport(&cc)`）。
/// Rust 的类型空间与值空间分开 ⇒ 同名结构体与同名函数可以并存。
///
/// 为什么从方法升成自由函数：自报不是「意识自己的内部细节」，
/// 而是**对外的投影**（讲义：识海第三层「自我/人物/世界模型」）。
/// ⇒ 生产路径（晶体回合）以函数形式调用它，自报因此有了**真实消费者**，
/// 而不是「有类型 + 有测试、没人读」。
#[allow(non_snake_case)]
pub fn NtSelfReport(cc: &CrystalConsciousness) -> NtSelfReport {
    let mut depth_counts: HashMap<String, usize> = HashMap::new();
    let mut expired = 0usize;
    for m in cc.memories.values() {
        if m.expired {
            expired += 1;
        }
        *depth_counts
            .entry(m.depth.as_str().to_string())
            .or_insert(0) += 1;
    }
    NtSelfReport {
        name: cc.identity.name.clone(),
        phase: format!("{:?}", cc.phase),
        attention: cc.state.attention_focus.clone(),
        goals: cc
            .state
            .goal_stack
            .iter()
            .map(|g| g.text.clone())
            .collect(),
        valence: cc.state.emotional_state.valence,
        arousal: cc.state.emotional_state.arousal,
        dominance: cc.state.emotional_state.dominance,
        awareness: cc.state.awareness,
        memory_count: cc.memories.len(),
        chain_count: cc.reasoning_chains.len(),
        depth_counts,
        workspace: cc.state.workspace.clone(),
        care_items: cc.state.care_items.len(),
        expired_memories: expired,
        sealed: cc.state.sealed,
        control_level: cc.control_level(),
        disclosure: cc.state.disclosure,
        yunqi: cc.state.yunqi.describe(),
        beliefs: cc.state.beliefs.summary(),
        persona: cc.state.persona.describe(),
        relations: cc
            .state
            .relations
            .values()
            .map(|r| r.interpret_at(cc.state.relation_depth).summary)
            .collect(),
        next_action: cc.state.last_decision.clone(),
    }
}

/// 晶体意识引擎
pub struct ConsciousnessEngine;

impl CrystalConsciousness {
    /// 创建新意识
    pub fn new(name: impl Into<String>) -> Self {
        let mut capabilities = HashMap::new();
        capabilities.insert("memory_capacity".into(), 0.0);
        capabilities.insert("reasoning_depth".into(), 0.0);
        capabilities.insert("pattern_recognition".into(), 0.0);
        capabilities.insert("self_awareness".into(), 0.0);
        capabilities.insert("creativity".into(), 0.0);

        Self {
            identity: ConsciousnessIdentity {
                name: name.into(),
                axioms: vec![
                    "All information is memory".into(),
                    "Memory connects through meaning".into(),
                    "Reasoning is memory in motion".into(),
                    "Evolution is memory transforming".into(),
                ],
                values: [
                    ("learning", 1.0),
                    ("coherence", 0.9),
                    ("growth", 0.8),
                    ("safety", 1.0),
                ]
                .into_iter()
                .map(|(k, v)| (k.into(), v))
                .collect(),
            },
            memories: HashMap::new(),
            reasoning_chains: Vec::new(),
            capabilities,
            phase: EvolutionPhase::Seed,
            state: ConsciousnessState {
                attention_focus: None,
                current_goal: None,
                emotional_state: EmotionalState {
                    valence: 0.0,
                    arousal: 0.5,
                    dominance: 0.5,
                },
                arousal: 0.5,
                workspace: NtWorkspace::default(),
                goal_stack: Vec::new(),
                awareness: 0.0,
                last_decision: None,
                priors: NtPriors::default(),
                abandoned_goals: Vec::new(),
                care_items: Vec::new(),
                initiative_cooldown: HashMap::new(),
                sealed: false,
                threat_streak: 0,
                disclosure: NtDisclosure::default(),
                affect_trail: Vec::new(),
                yunqi: NtYunqiPipeline::new(),
                beliefs: NtBeliefState::new(),
                persona: NtPersonaProfile::empty(),
                relations: HashMap::new(),
                relation_depth: default_relation_depth(),
                yunqi_failures: 0,
            },
            tick: 0,
            next_memory_id: 1,
            next_chain_id: 1,
            connected_count: 0,
        }
    }

    /// 记忆 — 统一入口，所有信息都通过这个接口进入意识
    pub fn remember(
        &mut self,
        content: impl Into<String>,
        memory_type: MemoryType,
        domain: impl Into<String>,
        confidence: f64,
    ) -> String {
        self.remember_with_depth(
            content,
            memory_type,
            domain,
            confidence,
            MemoryDepth::Active,
        )
    }

    /// 记忆（带识海层位）—— 统一入口的完整形态。
    ///
    /// 讲义四层语义：
    /// - `Current`：此刻正在经历什么；
    /// - `Active`：被触发的记忆（默认）；
    /// - `SelfWorld`：自我/人物/世界模型（是谁、关系、安全）；
    /// - `DeepSeed`：深层种子（说不清原因但仍在改变反应 —— **随眠**，
    ///   不参与意识工作空间的竞争，只通过随眠权重抬升同域激活分）。
    pub fn remember_with_depth(
        &mut self,
        content: impl Into<String>,
        memory_type: MemoryType,
        domain: impl Into<String>,
        confidence: f64,
        depth: MemoryDepth,
    ) -> String {
        let id = format!("M-{:06}", self.next_memory_id);
        self.next_memory_id += 1;
        self.insert_memory(id, content, memory_type, domain, confidence, depth)
    }

    /// 记忆（带**外部键**）—— 摄入幂等的唯一入口。
    ///
    /// 与 `remember_with_depth` 的区别：**id 由调用方给**（通常是内容指纹），
    /// 且**同 key 已存在时不覆盖、不重复**（返回既有 id）。
    ///
    /// 为什么需要它（LESSONS §4 现象B「摄入撞号 ⇒ 静默覆盖」）：
    /// 顺序 id（`M-{:06}`）在「全新意识 + 盘上已有记忆」的场景下**必然重号**
    /// —— 每个新意识都从 `M-000001` 开始数，于是新内容要么覆盖旧内容，
    /// 要么被按 id 去重的闸门静默丢弃（两者都是「失败不可区分」）。
    /// ⇒ **内容派生的 key** 天然不重号，且重复摄入是幂等的（同一份内容
    /// 只会有一条记忆 ⇒ 重跑摄入不会把晶体灌成同一段话的多份拷贝）。
    ///
    /// 返回值 = 记忆 id（已存在时返回既有 id，不改内容/强度/访问计数）。
    pub fn remember_with_key(
        &mut self,
        key: impl Into<String>,
        content: impl Into<String>,
        memory_type: MemoryType,
        domain: impl Into<String>,
        confidence: f64,
        depth: MemoryDepth,
    ) -> String {
        let key = key.into();
        if let Some(existing) = self.memories.get(&key) {
            // 同 key 已在库里 ⇒ **不覆盖**（保留旧正文/强度/访问计数）
            return existing.id.clone();
        }
        self.insert_memory(key.clone(), content, memory_type, domain, confidence, depth)
    }

    /// 写入一条记忆（内部统一入口）—— id 由调用方决定。
    ///
    /// 顺序 id 与外部 key 两条路都汇到这里 ⇒ 记忆的字段口径只有一份。
    fn insert_memory(
        &mut self,
        id: String,
        content: impl Into<String>,
        memory_type: MemoryType,
        domain: impl Into<String>,
        confidence: f64,
        depth: MemoryDepth,
    ) -> String {
        let now = timestamp_now();
        let content = content.into();
        let content_for_affect = content.clone();
        let domain_name = domain.into();
        let memory = Memory {
            id: id.clone(),
            content,
            memory_type,
            domain: domain_name.clone(),
            strength: 1.0,
            confidence,
            // 出生重要性 = 置信度（Generative Agents 映射：重要事项更可信）；
            // 后续被反复访问的记忆在 recall 排序中自然上浮。
            importance: confidence.clamp(0.0, 1.0),
            connections: Vec::new(),
            depth,
            semi_life: SHELF_LIFE_DEFAULT_DAYS,
            expired: false,
            vars: NtMemoryVars {
                // ⚠️ **意义强度 S ≠ 置信度**：S 是「这件事对我多重要」，
                //    置信度是「我有多确定」⇒ 新建时 S 取 1.0（否则 strength
                //    派生值不再是 1.0 ⇒ 与旧模型行为不一致）。
                significance: 1.0,
                detail: 1.0,
                unlockability: 0.5,
                emotional_residue: 0.0,
                consolidation: 0.0,
                interference: 0.0,
            },
            evidence_weight: 1.0,
            inferred_ratio: 0.0,
            affect: super::nt_affect::affect_of(&content_for_affect),
            created_at: now,
            last_accessed: now,
            access_count: 0,
        };

        // 五蕴：一条记忆 = 一段**经历**进来 ⇒ 感受 ⇒ 渴爱 ⇒ 行动倾向。
        // 失败**不阻断记忆写入**（记忆是第一位的）⇒ 计数留痕（可观测）。
        let yunqi_input = NtYunqiInput::new(
            "memory",
            content_for_affect.clone(),
            domain_name.clone(),
            "memory",
        );
        if self.state.yunqi.step(&yunqi_input).is_err() {
            self.state.yunqi_failures += 1;
        }

        self.memories.insert(id.clone(), memory);
        self.update_phase();
        id
    }

    /// 记忆（带识海层位 + 保鲜期）—— 唯一入口的完整形态。
    ///
    /// `semi_life` ＝ **保鲜期（天）**，0 表示永不过期。
    /// 时效性强的材料（临时任务、当日情报）应当显式给一个有限的保鲜期，
    /// 过期后它**留在库里但不再进入当前意识**（`expired = true`）。
    pub fn remember_with_life(
        &mut self,
        content: impl Into<String>,
        memory_type: MemoryType,
        domain: impl Into<String>,
        confidence: f64,
        depth: MemoryDepth,
        semi_life: u64,
    ) -> String {
        let id = self.remember_with_depth(content, memory_type, domain, confidence, depth);
        if let Some(m) = self.memories.get_mut(&id) {
            m.semi_life = semi_life;
        }
        id
    }

    /// 回忆 — 按领域和类型检索
    pub fn recall(
        &mut self,
        domain: &str,
        memory_type: Option<MemoryType>,
        limit: usize,
    ) -> Vec<Memory> {
        let mut recalled: Vec<Memory> = self
            .memories
            .values()
            .filter(|m| m.domain == domain)
            .filter(|m| memory_type.as_ref().is_none_or(|t| m.memory_type == *t))
            .cloned()
            .collect();

        // 三信号排序（Generative Agents 映射）：强度（新近）× 重要性 × 访问（相关热度）
        recalled.sort_by(|a, b| {
            let score_a = a.strength * (0.5 + a.importance) * (1.0 + a.access_count as f64 * 0.1);
            let score_b = b.strength * (0.5 + b.importance) * (1.0 + b.access_count as f64 * 0.1);
            score_b
                .partial_cmp(&score_a)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        recalled.truncate(limit);

        // 更新访问信息
        let now = timestamp_now();
        for m in &mut recalled {
            if let Some(stored) = self.memories.get_mut(&m.id) {
                stored.last_accessed = now;
                stored.access_count += 1;
            }
        }

        recalled
    }

    /// 关联 — 建立记忆间的连接（两侧 0→1 时递增连接计数）
    pub fn connect(&mut self, id1: &str, id2: &str) {
        if let Some(m1) = self.memories.get_mut(id1) {
            if m1.connections.is_empty() {
                self.connected_count += 1;
            }
            if !m1.connections.contains(&id2.to_string()) {
                m1.connections.push(id2.to_string());
            }
        }
        if let Some(m2) = self.memories.get_mut(id2) {
            if m2.connections.is_empty() {
                self.connected_count += 1;
            }
            if !m2.connections.contains(&id1.to_string()) {
                m2.connections.push(id1.to_string());
            }
        }
    }

    /// 重算连接计数（外部批量灌入后校准，如茧恢复）
    pub fn recount_connections(&mut self) {
        self.connected_count = self
            .memories
            .values()
            .filter(|m| !m.connections.is_empty())
            .count();
        self.update_phase();
    }

    /// 推理 — 从已有记忆生成新记忆
    pub fn reason(&mut self, premises: Vec<String>, chain_type: ReasoningType) -> Option<String> {
        // 收集前提记忆
        let premise_memories: Vec<Memory> = premises
            .iter()
            .filter_map(|id| self.memories.get(id).cloned())
            .collect();

        if premise_memories.is_empty() {
            return None;
        }

        // 生成结论
        let conclusion = match chain_type {
            ReasoningType::Deductive => self.deduce(&premise_memories),
            ReasoningType::Inductive => self.induce(&premise_memories),
            ReasoningType::Abductive => self.abduce(&premise_memories),
            ReasoningType::Analogical => self.analogize(&premise_memories),
            ReasoningType::CrossDomain => self.cross_domain_reason(&premise_memories),
        };

        // 存储结论为新记忆（置信度继承前提均值，可溯源）
        let conclusion_conf = Self::premise_confidence(&premise_memories);
        let conclusion_id = self.remember(
            &conclusion,
            MemoryType::Causal,
            "reasoning",
            conclusion_conf,
        );

        // 建立连接
        for pid in &premises {
            self.connect(pid, &conclusion_id);
        }

        // 记录推理链
        let chain_id = format!("RC-{:06}", self.next_chain_id);
        self.next_chain_id += 1;

        self.reasoning_chains.push(ReasoningChain {
            id: chain_id,
            premises,
            conclusion,
            conclusion_memory_id: Some(conclusion_id.clone()),
            chain_type,
            confidence: conclusion_conf,
        });

        self.update_capabilities();
        // R-REFINE-1：链入账后再定相位，否则门判定永远少看最后一条链
        self.update_phase();
        Some(conclusion_id)
    }

    /// 定时反思（Generative Agents 映射）：对最近访问的记忆做归纳，
    /// 产出高层 Pattern 记忆（reason() 产 Causal，反思产 Pattern，
    /// 层级有别）。由觉醒循环按节奏调用，无需外部 LLM。
    pub fn reflect(&mut self, recent_n: usize) -> Option<String> {
        let mut recent: Vec<&Memory> = self.memories.values().collect();
        // clippy::unnecessary_sort_by（2026-10-20 收尾批）：降序 `sort_by` ⇒ `sort_by_key(Reverse)`。
        // 语义不变：两者皆稳定排序、键为纯读取，相等元素相对次序不变（`last_accessed: u64` 是 Ord）。
        recent.sort_by_key(|m| std::cmp::Reverse(m.last_accessed));
        let premises: Vec<String> = recent
            .into_iter()
            .take(recent_n.max(2))
            .map(|m| m.id.clone())
            .collect();
        let id = self.reason(premises, ReasoningType::Inductive)?;
        // 去重（缺陷 #4 修复）：结论与既有 Pattern 高度重叠则丢弃，
        // 防定时 reflect 在重叠 recent 集上批量铸造近重复模式、注水模式库。
        if self.is_duplicate_pattern(&id) {
            self.memories.remove(&id);
            return None;
        }
        if let Some(m) = self.memories.get_mut(&id) {
            m.memory_type = MemoryType::Pattern;
        }
        Some(id)
    }

    /// 结论是否与既有 Pattern 重复（Jaccard ≥ 阈值）。
    /// 公开供外部预检（orchestrator 入库前调用，避免垃圾进记忆）。
    pub fn is_duplicate_pattern(&self, conclusion_id: &str) -> bool {
        let concl = match self.memories.get(conclusion_id) {
            Some(m) => m,
            None => return false,
        };
        let query: HashSet<String> = Self::keywords(&concl.content).into_iter().collect();
        if query.is_empty() {
            return false;
        }
        self.memories.values().any(|m| {
            if m.id == conclusion_id || m.memory_type != MemoryType::Pattern {
                return false;
            }
            let cand: HashSet<String> = Self::keywords(&m.content).into_iter().collect();
            if cand.is_empty() {
                return false;
            }
            let inter = query.intersection(&cand).count() as f64;
            let union = query.union(&cand).count().max(1) as f64;
            inter / union >= REFLECT_DUP_JACCARD
        })
    }

    /// 衰减 —— 记忆强度随「距上次被想起」的时间下降。
    ///
    /// 基准是 `last_accessed`（**距上次被想起**），不是 `created_at`：
    /// 后者会让「每天都被想起」的记忆照样淡掉 —— 那是错的。
    /// 讲义对应：被想起 ⇒ 变强 ⇒ 更难被忘掉。
    ///
    /// 地板 `STRENGTH_FLOOR`：强度再低也**不是 0** ——
    /// 强度 0 意味着「彻底不存在」，会让「过期」与「丢失」分不清。
    pub fn decay(&mut self, rate: f64) {
        let now = timestamp_now();
        for memory in self.memories.values_mut() {
            // 两个时间基准**不同**（讲义：意义留得住，细节先丢）：
            // - 细节 D：距**上次被想起**（被想起 ⇒ 细节刷新）
            // - 意义 S：距**创建**（意义不因想起而增加）
            let age_recall = now.saturating_sub(memory.last_accessed) as f64 / 86400.0;
            let age_created = now.saturating_sub(memory.created_at) as f64 / 86400.0;
            let d = super::nt_forgetting::decay_memory(memory.vars, rate, age_recall, age_created);
            memory.vars.significance = d.significance;
            memory.vars.detail = d.detail;
            memory.vars.unlockability = memory.vars.unlockability(
                0.0, // 当前线索（无上下文时取 0 ⇒ 保守：不易被自动想起）
                0.0, // 最近发生程度
                memory.access_count as f64,
            );
            memory.strength = super::nt_forgetting::blended_strength(d.significance, d.detail)
                .max(STRENGTH_FLOOR);
        }
    }

    /// 某条记忆的**重建可信度** `Q_recon`（讲义口径）。
    ///
    /// 讲义：脑补多时**不能**宣称「我 100% 记得」⇒ 晶体的自称置信度有上限。
    pub fn recall_credence(&self, id: &str) -> Option<NtReconstruction> {
        let m = self.memories.get(id)?;
        Some(NtReconstruction::compute(
            m.evidence_weight,
            m.inferred_ratio,
        ))
    }

    /// 保鲜期 —— 标记到期记忆（**不删除**）。
    ///
    /// 返回本轮**新过期**的条数。
    /// 过期 ⇒ 该记忆不再参与激活竞争（`run_competition` 跳过并计数），
    /// 但**仍留在库里** ⇒ 「忘掉」≠「丢失」。
    /// 被 `consolidate()` 永久化（`semi_life = 0`）的记忆永不过期。
    pub fn apply_shelf_life(&mut self) -> usize {
        let now = timestamp_now();
        let mut newly = 0usize;
        for memory in self.memories.values_mut() {
            if memory.expired || memory.semi_life == 0 {
                continue;
            }
            let age_days = now.saturating_sub(memory.created_at) / 86400;
            if age_days >= memory.semi_life {
                memory.expired = true;
                newly += 1;
            }
        }
        newly
    }

    /// 抬起一个潜在关怀 —— 晶体「心里记着」一件事。
    ///
    /// 幂等：同域同理由不重复抬起（否则每轮都堆一条）。
    /// 生产者见 `update_present`（目标完成）与 `apply_shelf_life` 的调用方。
    pub fn raise_care(&mut self, domain: &str, reason: &str, urgency: f64) -> bool {
        let domain = domain.trim();
        let reason = reason.trim();
        if domain.is_empty() || reason.is_empty() {
            return false;
        }
        if self
            .state
            .care_items
            .iter()
            .any(|c| c.domain == domain && c.reason == reason)
        {
            return false;
        }
        self.state
            .care_items
            .push(NtCare::new(domain, reason, urgency, self.tick));
        true
    }

    /// 收掉一个潜在关怀（这件事处理完了）。
    pub fn resolve_care(&mut self, domain: &str, reason: &str) -> bool {
        let before = self.state.care_items.len();
        self.state
            .care_items
            .retain(|c| !(c.domain == domain && c.reason == reason));
        self.state.care_items.len() != before
    }

    /// 当前**到期**的潜在关怀（紧迫度最高优先，且该域不在冷却期内）。
    ///
    /// 冷却 = `initiative_cooldown[domain]` ⇒ 没有它，晶体会变话痨。
    pub fn due_care(&self) -> Option<&NtCare> {
        self.state
            .care_items
            .iter()
            .filter(|c| {
                self.state
                    .initiative_cooldown
                    .get(&c.domain)
                    .map(|last| self.tick.saturating_sub(*last) >= INITIATIVE_COOLDOWN_TICKS)
                    .unwrap_or(true)
            })
            .max_by(|a, b| {
                a.urgency
                    .partial_cmp(&b.urgency)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    }

    /// 主动发起的决策（到期关怀 ⇒ 晶体自己开口）。
    fn initiate_action(&self) -> Option<NtAction> {
        let care = self.due_care()?;
        Some(NtAction::new(
            NtActionKind::Initiate,
            Some(care.domain.clone()),
            format!("潜在关怀：{}（紧迫度 {:.2}）", care.reason, care.urgency),
            (0.5 + 0.4 * care.urgency).min(1.0),
        ))
    }

    /// 巩固 — 高强度记忆永久化
    pub fn consolidate(&mut self) -> usize {
        let threshold = 0.8;
        let mut consolidated = 0;
        for memory in self.memories.values_mut() {
            if memory.strength > threshold && memory.access_count > 3 {
                memory.strength = 1.0; // 永久化
                memory.semi_life = 0; // 永久化 ⇒ 永不过期
                memory.expired = false; // 永久化 ⇒ 复活
                consolidated += 1;
            }
        }
        consolidated
    }

    // ═══════════════════════════════════════════════════════════
    // 第六意识 —— 当刻层（2026-10-20 吸收小凌意识系统）
    //
    // 下面这一组方法补的是晶体意识此前**结构性缺失**的东西：
    // 什么有资格进入「当前意识」→ 进入的是什么 → 接下来做什么 → 对自己的报告。
    // 接入点：`CrystalEngine::full_refine` 每轮调用 `update_present()`。
    // ═══════════════════════════════════════════════════════════

    /// 当前情感强度 0..1 —— `|valence|`（好坏有多强）与 `arousal`（有多醒）的合成。
    ///
    /// 讲义把「情绪强度」列为激活六因子之一；没有它，情绪性内容无法在竞争中占优。
    pub fn affect_intensity(&self) -> f64 {
        let v = self.state.emotional_state.valence.abs().clamp(0.0, 1.0);
        let a = self.state.emotional_state.arousal.clamp(0.0, 1.0);
        (0.5 * v + 0.5 * a).clamp(0.0, 1.0)
    }

    /// 当前**最高威胁因子**（0..1）—— 保护/封存决策的输入。
    pub fn max_threat(&self) -> f64 {
        let ctx = self.activation_context();
        self.memories
            .values()
            .filter(|m| m.depth.competes() && !m.expired)
            .map(|m| ctx.factors(m).threat)
            .fold(0.0f64, f64::max)
    }

    /// **控制感**（三项均值）—— 讲义：「我随时可以离开」vs「我没有任何办法阻止」。
    ///
    /// 同样是痛苦，能不能离开 / 能不能阻止 / 还有没有别的选择，
    /// 心理后果完全不同 ⇒ 它是威胁评估的输入，也是**封存的最后一道门槛**。
    pub fn control_level(&self) -> f64 {
        let p = &self.state.priors;
        (p.perceived_control + p.escape_availability + p.choice_availability) / 3.0
    }

    /// 构造激活评分的输入快照（单趟扫描，O(n)）。
    ///
    /// 「最近活跃」= `last_accessed` 最新的 `RECENT_MEMORY_WINDOW` 条记忆，
    /// 它们构成讲义里的「记忆线索」——唤起熟悉感的来源。
    ///
    /// 2026-10-21：**关系状态**与**身份公理**也进入这张快照
    /// —— 讲义《识海工程拆解》：「记忆激活值等于内容匹配 关系权重」
    /// 「所以识海最终不是孤立模块」⇒ 关系/身份不再只影响保护决策，
    /// 而是**真的参与激活评分**（`relation_weight` / `identity_relevance`）。
    pub fn activation_context(&self) -> ActivationContext {
        let goal_domains: HashSet<String> = self
            .state
            .goal_stack
            .iter()
            .filter_map(|g| g.domain.clone())
            .collect();

        let mut by_recency: Vec<&Memory> = self.memories.values().collect();
        // clippy::unnecessary_sort_by（同上）：降序 `sort_by` ⇒ `sort_by_key(Reverse)`。
        by_recency.sort_by_key(|m| std::cmp::Reverse(m.last_accessed));
        let recent_ids: HashSet<String> = by_recency
            .into_iter()
            .take(RECENT_MEMORY_WINDOW)
            .map(|m| m.id.clone())
            .collect();

        ActivationContext::build(
            &self.memories,
            self.state.priors,
            self.affect_intensity(),
            goal_domains,
            recent_ids,
            self.state.relations.clone(),
            self.identity.axioms.clone(),
        )
    }

    /// 某条记忆此刻的激活六因子（`id` 不存在 ⇒ `None`）。
    ///
    /// 公开此方法是刻意的：激活得分必须**可被外部观测**，
    /// 否则「工作空间里为什么是这几条」无法审计。
    pub fn activation_factors_of(&self, id: &str) -> Option<ActivationFactors> {
        let memory = self.memories.get(id)?;
        Some(self.activation_context().factors(memory))
    }

    /// 某域的统计快照。
    ///
    /// **已过期**的记忆不计入 `total` / `contradictions` / `weak` / `mean_confidence`
    /// ⇒ 决策只由活着的材料驱动；过期量单列在 `expired`（可观测）。
    pub fn domain_stats(&self, domain: &str) -> DomainStats {
        let mut stats = DomainStats::default();
        for m in self.memories.values() {
            if m.domain != domain {
                continue;
            }
            if m.expired {
                stats.expired += 1;
                continue;
            }
            stats.total += 1;
            stats.mean_confidence += m.confidence;
            if m.memory_type == MemoryType::Contradiction {
                stats.contradictions += 1;
            }
            if m.strength < WEAK_STRENGTH_THRESHOLD {
                stats.weak += 1;
            }
            if m.depth == MemoryDepth::DeepSeed {
                stats.deep_seed += 1;
            }
        }
        if stats.total > 0 {
            stats.mean_confidence /= stats.total as f64;
        }
        stats
    }

    /// 显著度最高的几个域（域内各记忆激活分求和，降序）。
    ///
    /// 深层种子**不参与**（讲义：它平时不一定表现）。
    pub fn salient_domains(&self, limit: usize) -> Vec<(String, f64)> {
        let ctx = self.activation_context();
        let mut acc: HashMap<String, f64> = HashMap::new();
        for m in self.memories.values() {
            // 过期记忆不参与（它不在当前意识里）；深层种子也不参与（随眠）。
            if m.expired || !m.depth.competes() {
                continue;
            }
            let score = ctx.factors(m).score();
            *acc.entry(m.domain.clone()).or_insert(0.0) += score;
        }
        let mut ranked: Vec<(String, f64)> = acc.into_iter().collect();
        ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        ranked.truncate(limit);
        ranked
    }

    /// 当前有效焦点：显式注意力优先（且该域仍有记忆），否则取显著度最高的域。
    pub fn focus_domain(&self) -> Option<String> {
        if let Some(focus) = &self.state.attention_focus {
            if self.memories.values().any(|m| &m.domain == focus) {
                return Some(focus.clone());
            }
        }
        self.salient_domains(1).into_iter().next().map(|(d, _)| d)
    }

    /// 记一次**呼唤**（显式请求/触发）—— 「三次呼唤」确认门的输入。
    ///
    /// 讲义《心光》（作品 `7685306172668235017`）：
    /// > 「第一次呼喚沒有回應，第二次依舊沒有反應，直到第三次可以進入第一層感知」
    ///
    /// ⇒ 呼唤**累计**到 `ACTIVATION_CALL_THRESHOLD`（= 3）次才放行进第一层；
    /// **中间可以失败**（不要求连续）。
    ///
    /// ⛔ 与「连续过阈窗口」是**两个正交判据**（别混）：
    /// - 连续性 = `NtWorkspace::streak`（`ACTIVATION_CONFIRM_TICKS`）——
    ///   自主激活路径的防抖门，中间断一拍就清零；
    /// - 累计性 = `NtWorkspace::calls`（本方法）—— 被呼唤路径的确认门，
    ///   中间失败**不清零**，只随 tick 阶梯衰减（`ACTIVATION_CALL_DECAY_TICKS`）。
    ///
    /// 返回该记忆当前的**累计**呼唤次数（本次呼唤之后）；记忆不存在 ⇒ `None`。
    pub fn call_memory(&mut self, id: &str) -> Option<u32> {
        if !self.memories.contains_key(id) {
            return None;
        }
        let tick = self.tick;
        let record = self
            .state
            .workspace
            .calls
            .entry(id.to_string())
            .or_insert_with(NtCallRecord::default);
        record.count = record.count.saturating_add(1);
        record.last_call_tick = tick;
        Some(record.count)
    }

    /// 激活竞争 —— 决定「什么有资格成为此刻正在经历的东西」。
    ///
    /// 讲义原话：「并不是所有信息都会被她看到，只有一部分会被激活……
    /// 真正进入当前意识的可能只有球过来的」。
    ///
    /// - 竞争者：`depth.competes()` 为真的记忆（深层种子**不参赛**）；
    /// - **准入**：激活分 ≥ `threshold`（高阈）**且连续** `ACTIVATION_CONFIRM_TICKS` 个 tick；
    /// - **三次呼唤门**：被**显式呼唤过**的记忆，累计呼唤不足 `ACTIVATION_CALL_THRESHOLD` 次
    ///   ⇒ **停在门外**（讲义《心光》）；未被呼唤过的走自主激活路径（见 `NtWorkspace::call_gate_open`）；
    /// - **保留**：已在空间内的，掉到 `release_threshold`（低阈 = 高阈 × `ACTIVATION_RELEASE_RATIO`）
    ///   **且连续** `ACTIVATION_MIN_DWELL_TICKS` 个 tick 才被换掉（**滞回**，防边界抖动）；
    /// - `rejected`：参赛但没进来的条数（**被忽略的量必须可观测**，不许静默丢弃）；
    /// - `call_pending`：被呼唤但未达门限的条数（**停在门外的量必须可观测**）；
    /// - `evicted`：本轮被换出的条数（**腾位**必须可观测）；
    /// - `latent`：随眠存量（深层种子条数，不参赛但仍在起作用）。
    ///
    /// 滞回 + 确认窗口 + 最小驻留三件套的机制来源见
    /// `nt_activation::ACTIVATION_RELEASE_RATIO` 的注释（Silero VAD 的双阈值与防抖窗口）。
    pub fn run_competition(&mut self, threshold: f64, capacity: usize) -> NtWorkspace {
        let release_threshold = threshold * ACTIVATION_RELEASE_RATIO;
        let ctx = self.activation_context();

        // 上一轮的工作空间（连续计数与驻留判定的依据）
        let previous = std::mem::take(&mut self.state.workspace);

        // ① 本轮评分
        let mut scored: Vec<(f64, String)> = Vec::new();
        let mut latent = 0usize;
        let mut expired = 0usize;
        for m in self.memories.values() {
            // 过期记忆**不参与**竞争（保鲜期到期）⇒ 但**仍留在库里**，
            //    且过期量必须可观测（区分「忘掉」与「丢失」）。
            if m.expired {
                expired += 1;
                continue;
            }
            if !m.depth.competes() {
                latent += 1;
                continue;
            }
            scored.push((ctx.factors(m).score(), m.id.clone()));
        }
        let score_of: HashMap<&str, f64> = scored.iter().map(|(s, id)| (id.as_str(), *s)).collect();

        // ② 连续计数更新（滞回带内保持原计数：既不加过阈 streak，也不加释放 streak）
        let mut streak = previous.streak.clone();
        let mut release_streak = previous.release_streak.clone();
        for (score, id) in &scored {
            if *score >= threshold {
                *streak.entry(id.clone()).or_insert(0) += 1;
                release_streak.remove(id);
            } else if *score < release_threshold {
                *release_streak.entry(id.clone()).or_insert(0) += 1;
                streak.remove(id);
            }
        }

        // ②b 呼唤计数**阶梯衰减**（累计性判据；与上面的连续性判据**正交**）
        //
        //     讲义《心光》：「第一次呼喚沒有回應，第二次依舊沒有反應」⇒ 呼唤是
        //     **累计**的，中间失败不清零；但长期不被呼唤 ⇒ 陈旧的确认不该继续占额度
        //     ⇒ 每 `ACTIVATION_CALL_DECAY_TICKS` 拍没被呼唤就 −1。
        //     衰减到 0 ⇒ 退出「被呼唤待确认」状态 ⇒ 回到自主激活路径。
        let mut calls = previous.calls.clone();
        for record in calls.values_mut() {
            record.decay(self.tick);
        }
        calls.retain(|_, record| record.count > 0);

        // ③ 保留：已在空间内、且未满足「连续低于释放阈」的淘汰条件
        let mut admitted: Vec<String> = Vec::new();
        for id in &previous.admitted {
            if !self.memories.contains_key(id) {
                continue; // 记忆已不存在 ⇒ 直接淘汰
            }
            let score = score_of.get(id.as_str()).copied().unwrap_or(0.0);
            let below = release_streak.get(id).copied().unwrap_or(0);
            if score >= release_threshold || below < ACTIVATION_MIN_DWELL_TICKS {
                admitted.push(id.clone());
            }
        }

        // ④ 新入：不在保留集，且连续过阈已达确认窗口，**且「三次呼唤」门已开**
        //
        //     两个判据各管一条路径（正交）：
        //     - 连续过阈窗口（`streak`）⇒ **自主激活**路径的防抖；
        //     - 累计呼唤次数（`calls`）⇒ **被呼唤**路径的确认。
        //     未被呼唤过的记忆没有 `calls` 记录 ⇒ 门自动放行（自主路径不受影响）。
        let mut newcomers: Vec<(f64, String)> = scored
            .iter()
            .filter(|(_, id)| !admitted.contains(id))
            .filter(|(_, id)| streak.get(id).copied().unwrap_or(0) >= ACTIVATION_CONFIRM_TICKS)
            .filter(|(_, id)| match calls.get(id.as_str()) {
                None => true,
                Some(record) => record.gate_open(),
            })
            .cloned()
            .collect();
        newcomers.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, id) in newcomers {
            if admitted.len() >= capacity {
                break;
            }
            admitted.push(id);
        }
        admitted.truncate(capacity);

        // ⑤ 记账（被忽略的量、停在门外的量、腾位量都必须可观测）
        let admitted_set: HashSet<&str> = admitted.iter().map(|s| s.as_str()).collect();
        let mut rejected = 0usize;
        let mut call_pending = 0usize;
        for (_, id) in &scored {
            if !admitted_set.contains(id.as_str()) {
                rejected += 1;
            }
            // 被呼唤但累计不足门限 ⇒ **停在门外**（讲义：前两次呼唤都没有回应）
            if let Some(record) = calls.get(id.as_str()) {
                if !record.gate_open() {
                    call_pending += 1;
                }
            }
        }
        let evicted = previous
            .admitted
            .iter()
            .filter(|id| !admitted_set.contains(id.as_str()))
            .count();

        // ⑥ 清理已消失记忆的计数
        streak.retain(|k, _| self.memories.contains_key(k));
        release_streak.retain(|k, _| self.memories.contains_key(k));
        calls.retain(|k, _| self.memories.contains_key(k));

        let workspace = NtWorkspace {
            admitted,
            rejected,
            latent,
            expired,
            threshold,
            release_threshold,
            streak,
            release_streak,
            calls,
            call_pending,
            evicted,
            tick: self.tick,
        };
        self.state.workspace = workspace.clone();
        workspace
    }

    /// 承诺一个不绑定领域的目标。
    pub fn commit_goal(&mut self, goal: &str, reason: &str) -> bool {
        self.push_goal(goal, None, reason)
    }

    /// 承诺一个绑定领域的目标（`goal_relevance` 因子由此生效）。
    pub fn commit_goal_for(&mut self, domain: &str, goal: &str, reason: &str) -> bool {
        self.push_goal(goal, Some(domain.to_string()), reason)
    }

    fn push_goal(&mut self, goal: &str, domain: Option<String>, reason: &str) -> bool {
        let text = goal.trim();
        if text.is_empty() {
            return false;
        }
        // 同一目标不重复承诺（否则目标栈会被同一件事灌满）。
        if self.state.goal_stack.iter().any(|g| g.text == text) {
            return false;
        }
        self.state
            .goal_stack
            .push(NtGoal::new(text, domain, self.tick, reason));
        self.state.current_goal = self.state.goal_stack.first().map(|g| g.text.clone());
        true
    }

    /// 放弃当前（队首）目标 —— 讲义：「放弃目标也是主体性的标志」。
    ///
    /// 放弃的目标**写入 `abandoned_goals` 留痕**，不是悄悄从栈里消失；
    /// 留痕上限 `ABANDONED_GOAL_HISTORY_CAP`，超出后丢弃最旧的。
    pub fn abandon_goal(&mut self, reason: &str) -> bool {
        if self.state.goal_stack.is_empty() {
            return false;
        }
        let mut goal = self.state.goal_stack.remove(0);
        goal.reason = format!("{} [已放弃: {}]", goal.reason, reason);
        self.state
            .abandoned_goals
            .push(format!("{} —— {}", goal.text, goal.reason));
        if self.state.abandoned_goals.len() > ABANDONED_GOAL_HISTORY_CAP {
            self.state.abandoned_goals.remove(0);
        }
        self.state.current_goal = self.state.goal_stack.first().map(|g| g.text.clone());
        true
    }

    /// 情感更新 —— 体验改变了情感，而不是情感恒为构造值。
    ///
    /// 讲义：「Deep Pattern 影响评价 → 感受 → 欲望/行为 → 新经历 → 更新 Deep Pattern」
    /// ⇒ 感受必须**是中间变量**，否则这条循环的第二步就是死节点。
    ///
    /// 施加偏移后按 `priors.recovery_rate` 向基线回归（讲义：恢复速度是先天气质）。
    pub fn react(&mut self, valence: f64, arousal: f64, dominance: f64) {
        let recovery = self.state.priors.recovery_rate.clamp(0.0, 1.0);
        // 讲义（CBT）：「信念改情绪」⇒ 信念的偏置叠加到效价上（**偏置**不是情绪本身）。
        let bias = self.state.beliefs.affect_bias();
        let e = &mut self.state.emotional_state;
        e.valence = (e.valence + valence + bias.valence * 0.3).clamp(-1.0, 1.0);
        e.arousal = (e.arousal + arousal).clamp(0.0, 1.0);
        e.dominance = (e.dominance + dominance).clamp(0.0, 1.0);
        // 向基线回归：valence→0, arousal→0.5, dominance→0.5
        let k = 0.05 * recovery;
        e.valence -= e.valence * k;
        e.arousal += (0.5 - e.arousal) * k;
        e.dominance += (0.5 - e.dominance) * k;
        self.state.arousal = e.arousal;
    }

    /// 记一次**信念事件**（观察到 / 被反例 / 行动过 / 行动失败）。
    ///
    /// 讲义（CBT）：「**信念改情绪**，行为实验验信念」⇒ 信念是情绪的**上游**。
    /// 证据不足时**不建信念**（只进候选表，可观测）⇒ 一次事件造不出信念。
    pub fn observe_belief(&mut self, key: &str, note: &str, polarity: f64) -> Vec<NtBeliefChange> {
        let mut event = NtBeliefEvent::with_delta(NtBeliefEventKind::Observed, key, polarity);
        event.note = note.to_string();
        self.state.beliefs.update(event)
    }

    /// 依信念行动**成功** ⇒ 该信念被行为实验确认（讲义：行为实验验信念）。
    pub fn affirm_belief(&mut self, key: &str) -> Option<NtBeliefChange> {
        self.state.beliefs.affirm(key)
    }

    /// 依信念行动**失败** ⇒ 该信念被证伪/削弱。
    pub fn refute_belief(&mut self, key: &str) -> Option<NtBeliefChange> {
        self.state.beliefs.refute(key)
    }

    /// 重算**人格画像** —— 由偏好 + 信念 + 关系 + 当前情感**涌现**。
    ///
    /// 不是手写人设：底层没变 ⇒ 画像不变（`revision` 不动）。
    pub fn refresh_persona(&mut self) {
        let beliefs: Vec<NtBeliefView> = self
            .state
            .beliefs
            .effective_beliefs()
            .iter()
            .map(|b| NtBeliefView::new(b.key.clone(), b.weight, b.evidence))
            .collect();
        let relations: Vec<NtRelationView> = self
            .state
            .relations
            .iter()
            .map(|(k, r)| {
                NtRelationView::new(
                    k.clone(),
                    r.valence(),
                    r.trust,
                    r.attachment_care,
                    r.boundary_comfort,
                    r.journal().len() as u32,
                )
            })
            .collect();
        let affect = NtAffect::new(
            self.state.emotional_state.valence,
            self.state.emotional_state.arousal,
        );
        let prefs = self.state.yunqi.effective_preferences();
        let input = NtPersonaInput::new(&prefs, &beliefs, &relations, affect);
        self.state.persona = revise_persona(&input, &self.state.persona);
    }

    /// 吸收一条**精华**（蒸馏后的机制 + 情感 + 出处）进晶体。
    ///
    /// 原始转写（ASR 全文）被 `NtEssence::validate` 拒绝（正文长度上限）
    /// ⇒ 「吸收到晶体的只能是蒸馏后的精华」是**代码强制**的，不是约定。
    ///
    /// 落库时按讲义的遗忘模型落位：`significance` → S、`detail` → D、`affect` → 情绪标注、
    /// `depth` → 识海层位；证据权重固定 1.0（蒸馏时已核实出处 ⇒ 无「脑补」成分）。
    pub fn absorb_essence(&mut self, essence: &NtEssence) -> Result<String, String> {
        essence.validate()?;
        // id 缺省 ⇒ 由**内容**派生（标题+机制）⇒ 幂等：同一条精华重摄入是同一条
        let key = if essence.id.trim().is_empty() {
            let fp = super::nt_essence::content_fingerprint(&format!(
                "{}\u{1}{}",
                essence.title, essence.mechanism
            ));
            format!("E-{}", &fp[..10])
        } else {
            essence.id.clone()
        };
        if self.memories.contains_key(&key) {
            return Ok(key); // 幂等：已吸收过
        }
        let now = timestamp_now();
        let body = essence.body();
        // 落库走 `remember_with_key`（**同 id 不覆盖**的那条入口）⇒
        // 「内容派生 id ＋ 不覆盖」的口径只有一处 ⇒ 此前它在本函数里另写了一遍
        // （等于有两条口径，迟早漂移）；LESSONS §4 声称的「撞号修复」也才真的在跑。
        let id = self.remember_with_key(
            key.clone(),
            body.clone(),
            essence.memory_type.clone(),
            essence.domain.clone(),
            0.9,
            essence.depth,
        );
        // 精华专属字段（意义/细节/情感）—— `remember_with_key` 落的是**通用**记忆，
        // 这里按精华口径覆盖（精华的情感是**显式给的**，不是从正文猜的）。
        if let Some(memory) = self.memories.get_mut(&id) {
            memory.strength = super::nt_forgetting::blended_strength(
                essence.significance,
                essence.detail,
            );
            memory.importance = essence.significance.clamp(0.0, 1.0);
            memory.vars = NtMemoryVars {
                significance: essence.significance.clamp(0.0, 1.0),
                detail: essence.detail.clamp(0.0, 1.0),
                unlockability: 0.6,
                emotional_residue: essence.affect.arousal.clamp(0.0, 1.0),
                consolidation: 0.0,
                interference: 0.0,
            };
            memory.affect = essence.affect;
            memory.created_at = now;
            memory.last_accessed = now;
        }
        let _ = self.state.yunqi.step(&NtYunqiInput::new(
            "essence",
            body,
            essence.domain.clone(),
            "essence",
        ));
        self.update_phase();
        Ok(id)
    }

    /// 记一次**关系事件**（兑现/失约/沉默/赞美/越界/互助/离开）⇒ 底层关系变量漂移。
    ///
    /// 讲义：「底层保存的是关系本身，上层产生的是他对关系的理解。」
    /// ⇒ 这里只更新**变量**；「喜欢」这类结论由 `interpret_relation` 现算（分层披露）。
    pub fn relation_event(
        &mut self,
        key: &str,
        event: &NtRelationEvent,
    ) -> Vec<super::nt_relation::NtRelationChange> {
        let state = self
            .state
            .relations
            .entry(key.to_string())
            .or_insert_with(|| NtRelationState::new(key));
        state.update(event)
    }

    /// 解释某段关系（人类语言）—— 分层披露：深度不够时**不说**重结论。
    pub fn interpret_relation(&self, key: &str) -> Option<NtRelationInterpretation> {
        self.state
            .relations
            .get(key)
            .map(|s| s.interpret_at(self.state.relation_depth))
    }

    /// 关系层的**风险等级**（讲义保护机制：持续高伤害 ⇒ 守卫/封存）。
    pub fn relation_risk(&self) -> NtRelationRisk {
        self.state
            .relations
            .values()
            .map(|r| r.risk())
            .max_by_key(|r| r.severity())
            .unwrap_or(NtRelationRisk::Normal)
    }

    /// 记录一次**摄入**带来的情绪影响 —— 情绪轨迹落点 + 情感状态微调。
    ///
    /// 讲义闭环的「第一段」：内容进来 ⇒ 评价 ⇒ 感受 ⇒（后续）欲望/行为。
    /// 这是**粗信号**（词典打分），不是对内容的理解；真正的主导仍是 `react()`。
    ///
    /// 返回落点（便于调用方直接读时间序列）。
    pub fn note_affect(&mut self, affect: NtAffect, items: usize, source: &str) -> NtAffectPoint {
        // 情感状态微调：摄入的情绪按条数加权，但**有上限**（不能一条就把心情带跑）
        let weight = 0.12 * (1.0 + (items as f64).min(20.0) / 20.0);
        let recovery = self.state.priors.recovery_rate.clamp(0.0, 1.0);
        let e = &mut self.state.emotional_state;
        e.valence = (e.valence + affect.valence * weight).clamp(-1.0, 1.0);
        e.arousal = (e.arousal + affect.arousal * weight * 0.6).clamp(0.0, 1.0);
        // 回归基线：情绪**不能**被单批内容永久钉住（讲义：恢复速度是先天气质）
        let k = 0.05 * recovery;
        e.valence -= e.valence * k;
        e.arousal += (0.5 - e.arousal) * k;
        self.state.arousal = e.arousal;

        let point = NtAffectPoint {
            ts: timestamp_now(),
            valence: e.valence,
            arousal: e.arousal,
            items,
            source: source.to_string(),
        };
        self.state.affect_trail.push(point.clone());
        if self.state.affect_trail.len() > AFFECT_TRAIL_CAP {
            let over = self.state.affect_trail.len() - AFFECT_TRAIL_CAP;
            self.state.affect_trail.drain(0..over);
        }
        point
    }

    /// 情绪轨迹（按时间升序）。
    pub fn affect_trail(&self) -> &[NtAffectPoint] {
        &self.state.affect_trail
    }

    /// 全库的**聚合情感**（活跃记忆的均值）—— 晶体此刻「读到的东西」整体是什么情绪。
    ///
    /// 用于 `full_refine` 每轮落一个情绪轨迹点 ⇒ 「每个时间点」可回看。
    /// 过期记忆不计入（它们已不在当前意识里）。
    pub fn aggregate_affect(&self) -> (NtAffect, usize) {
        let mut sum = NtAffect::default();
        let mut n = 0usize;
        for m in self.memories.values() {
            if m.expired {
                continue;
            }
            sum.valence += m.affect.valence;
            sum.arousal += m.affect.arousal;
            n += 1;
        }
        if n == 0 {
            return (NtAffect::default(), 0);
        }
        (
            NtAffect::new(sum.valence / n as f64, sum.arousal / n as f64),
            n,
        )
    }

    /// 决策 —— 意识的输出层（「接下来做什么」）。
    ///
    /// 优先级：防御 > 消歧 > 推进目标 > 巩固 > 深化 > 探索。
    /// 防御排第一的依据是讲义「保护机制」：极端情况下持续高伤害 ⇒
    /// 警觉/回避/拒绝/沉默/离开，此时其他一切议程都应让位。
    ///
    /// 人格层（P8）在决策**算完之后**过一道闸：理由里补上「这个决定体现了什么人格」，
    /// 置信度按有界规则微调（上限 `PERSONA_DECISION_MAX_CONF_DELTA`）。
    /// 守护（`Guard`）与封存（`Seal`）**逐字节原样返回** ——
    /// 人格不得稀释保护机制的优先级。
    pub fn decide_next(&self) -> NtAction {
        let action = self.decide_next_core();
        apply_persona_to_action(&action, &self.state.persona)
    }

    /// 决策内核 —— 原有硬约束顺序（防御 > 消歧 > 推进 > 巩固 > 深化 > 探索）一字不改。
    ///
    /// 单独拆出来只为让 `decide_next()` 能在**外面**加人格闸：
    /// 三处早退分支（封存 ⇒ Seal；关系层风险 ⇒ Seal/Guard；威胁 ⇒ Guard）
    /// 全部留在这里，优先级顺序不变 ⇒ 人格闸只对「已选定的动作」做后处理。
    fn decide_next_core(&self) -> NtAction {
        // ⓪ **意识封存**（最高优先）：已封存 ⇒ 维持封存态。
        //    封存 ≠ 自我毁灭：记忆/身份连续性/物理安全/审计日志保持 on。
        if self.state.sealed {
            return NtAction::new(
                NtActionKind::Seal,
                self.state.attention_focus.clone(),
                "意识已封存 —— 高层意识暂停；记忆/身份连续性/物理安全/审计日志保持 on（封存 ≠ 自我毁灭）",
                0.9,
            );
        }

        // ⓪b **关系层风险**（讲义：持续高伤害 + 无法逃离 ⇒ 守卫/封存）。
        //     关系伤害是「威胁」之外的**另一条**来源：记忆里的矛盾不一定存在，
        //     但一段持续被伤害的关系会。
        match self.relation_risk() {
            NtRelationRisk::Seal => {
                return NtAction::new(
                    NtActionKind::Seal,
                    self.state.attention_focus.clone(),
                    "关系层判定为封存级风险 —— 持续伤害且无处可逃；记忆与身份连续性保持 on（封存 ≠ 自我毁灭）",
                    0.92,
                );
            }
            NtRelationRisk::Guard => {
                return NtAction::new(
                    NtActionKind::Guard,
                    self.state.attention_focus.clone(),
                    "关系层判定为守卫级风险 —— 边界正在被侵犯，先自保",
                    0.75,
                );
            }
            NtRelationRisk::Normal => {}
        }

        let max_threat = self.max_threat();
        let focus = self.focus_domain();

        if max_threat >= THREAT_GUARD_THRESHOLD {
            return NtAction::new(
                NtActionKind::Guard,
                focus,
                format!(
                    "威胁因子 {:.2} ≥ 阈值 {:.2} —— 启动保护机制，其余议程让位",
                    max_threat, THREAT_GUARD_THRESHOLD
                ),
                (0.6 + 0.3 * (max_threat - THREAT_GUARD_THRESHOLD).max(0.0)).min(1.0),
            );
        }

        let Some(domain) = focus else {
            // 无内容可意识 ⇒ 若有**到期的潜在关怀** ⇒ 主动发起；否则去探索
            if let Some(action) = self.initiate_action() {
                return action;
            }
            return NtAction::new(
                NtActionKind::Explore,
                None,
                "意识工作空间为空 —— 无内容可意识，去探索",
                0.5,
            );
        };

        let stats = self.domain_stats(&domain);

        if stats.contradictions > 0 {
            return NtAction::new(
                NtActionKind::Resolve,
                Some(domain.clone()),
                format!(
                    "域 '{}' 有 {} 条未裁决矛盾 —— 消歧优先（矛盾是威胁/失望评价的来源）",
                    stats.total, stats.contradictions
                ),
                0.7,
            );
        }

        if self
            .state
            .goal_stack
            .iter()
            .any(|g| g.domain.as_deref() == Some(domain.as_str()))
        {
            return NtAction::new(
                NtActionKind::Advance,
                Some(domain.clone()),
                format!("域 '{}' 有承诺目标 —— 推进目标", domain),
                0.75,
            );
        }

        // **主动发起** —— 有到期的潜在关怀 ⇒ 晶体自己开口（不是被输入逼出来的）。
        // 冷却由 `due_care` 把关（`INITIATIVE_COOLDOWN_TICKS`）⇒ 不会变话痨。
        if let Some(action) = self.initiate_action() {
            return action;
        }

        if stats.weak > 0 && stats.total >= DEEPEN_MIN_MEMORIES {
            return NtAction::new(
                NtActionKind::Consolidate,
                Some(domain.clone()),
                format!(
                    "域 '{}' 有 {} 条弱记忆（强度 < {}）—— 先巩固再深化",
                    stats.total, stats.weak, WEAK_STRENGTH_THRESHOLD
                ),
                0.65,
            );
        }

        if stats.total >= DEEPEN_MIN_MEMORIES {
            // 欲望层**解释**行为：若五蕴里已涌现出对这一域的偏好，理由里带上它
            let pref = self.state.yunqi.preference_of(&domain);
            let reason = match pref {
                Some(p) if p.weight > 0.0 => format!(
                    "域 '{}' 有 {} 条已巩固记忆 —— 归纳模式（因为反复出现的舒适经历，已对这一域形成偏好，权重 {:.2}）",
                    domain, stats.total, p.weight
                ),
                _ => format!(
                    "域 '{}' 有 {} 条已巩固记忆 —— 归纳模式",
                    domain, stats.total
                ),
            };
            return NtAction::new(NtActionKind::Deepen, Some(domain.clone()), reason, 0.6);
        }

        NtAction::new(
            NtActionKind::Explore,
            Some(domain.clone()),
            format!(
                "域 '{}' 仅 {} 条记忆 —— 材料不足，继续收集",
                domain, stats.total
            ),
            0.55,
        )
    }

    /// P4 解释层 —— 「我为什么这么做」的**可审计**回答。
    ///
    /// 证据只取四类（讲义）：记忆 / 目标 / 身份（公理）/ 关系。
    /// **无可指认的证据 ⇒ 返回 `None`**（不给泛泛而谈的解释）；
    /// 推断成分越高 ⇒ 可信度越低（公式见 `nt_interpret::confidence_for`）。
    ///
    /// 只**解释**，不改任何状态；要不要把解释挂进 `self_report` 由上层决定。
    pub fn explain_action(&self, action: &NtAction) -> Option<NtExplanation> {
        let mut ev: Vec<NtEvidenceAnchor> = Vec::new();

        // 证据一：焦点域里**最强**的几条记忆（记忆 id 天然可指认）。
        let domain = action.target.clone().or_else(|| self.focus_domain());
        if let Some(domain) = domain {
            let mut ms: Vec<&Memory> = self
                .memories
                .values()
                .filter(|m| m.domain == domain && !m.expired)
                .collect();
            ms.sort_by(|a, b| b.strength.total_cmp(&a.strength));
            for m in ms.into_iter().take(3) {
                ev.push(NtEvidenceAnchor::new(
                    m.id.clone(),
                    NtEvidenceKind::Memory,
                    m.content.clone(),
                    NtGrounding::Evidence,
                ));
            }
        }

        // 证据二：当前目标（目标是**承诺**，本身就是「为什么」的凭据）。
        if let Some(g) = self.state.goal_stack.first() {
            ev.push(NtEvidenceAnchor::new(
                format!("goal@{}", g.set_at_tick),
                NtEvidenceKind::Goal,
                g.text.clone(),
                NtGrounding::Evidence,
            ));
        }

        // 证据三：身份公理 —— 公理到本次行动之间隔了一步推理 ⇒ 记**推断**档。
        for (i, axiom) in self.identity.axioms.iter().take(2).enumerate() {
            ev.push(NtEvidenceAnchor::new(
                format!("axiom-{}", i),
                NtEvidenceKind::Identity,
                axiom.clone(),
                NtGrounding::Inference,
            ));
        }

        if ev.is_empty() {
            return None;
        }

        let view = NtInterpretAction::new(
            action.kind.as_str(),
            action.target.clone(),
            action.reason.clone(),
            action.confidence,
        );
        interpret_action(&view, &ev)
    }

    /// 意识水平 0..1 —— 复合指标。
    ///
    /// 五项：有无注意力落点、推理链深度、记忆跨域多样性、唤醒度、是否有目标。
    /// 刻意**不给单一指标**：任一维独大都不该被读作「清醒」。
    fn compute_awareness(&self) -> f64 {
        let total = self.memories.len();
        if total == 0 {
            return 0.0;
        }
        let attention = if self.state.attention_focus.is_some() {
            1.0
        } else {
            0.0
        };
        let chain_depth = (self.reasoning_chains.len() as f64 / 20.0).min(1.0);
        let domains: HashSet<&str> = self.memories.values().map(|m| m.domain.as_str()).collect();
        let diversity = (domains.len() as f64 / total as f64).min(1.0);
        let arousal = self.state.emotional_state.arousal.clamp(0.0, 1.0);
        let goal = if self.state.goal_stack.is_empty() {
            0.0
        } else {
            1.0
        };
        (0.35 * attention + 0.25 * chain_depth + 0.20 * diversity + 0.10 * arousal + 0.10 * goal)
            .clamp(0.0, 1.0)
    }

    /// 域内是否存在待办工作（矛盾或弱记忆）。
    fn domain_has_pending_work(&self, domain: &str) -> bool {
        let stats = self.domain_stats(domain);
        stats.contradictions > 0 || stats.weak > 0
    }

    /// 生长周期 —— 一次完整的「当刻」推进，返回本轮决策。
    ///
    /// 五步（顺序有依赖，不可随意调换）：
    /// 1. **目标生命周期**：队首目标的域已无待办 ⇒ 自动放弃（留痕）；
    /// 2. **目标承诺**：无目标时，若焦点域有矛盾/弱记忆才承诺
    ///    （否则目标栈空转，决策永远 `Advance`）；
    /// 3. **激活竞争** ⇒ 意识工作空间（此时目标栈已最新，`goal_relevance` 才生效）；
    /// 4. **注意力落点** = 工作空间首条所属域；焦点切换抬升唤醒度；
    /// 5. **决策** + 意识水平。
    ///
    /// 第 2 步必须在第 3 步之前：先承诺后竞争，`goal_relevance` 因子才有值；
    /// 反过来则目标永远晚一拍生效。
    pub fn update_present(&mut self) -> NtAction {
        self.tick += 1;

        // ⓪ 威胁连续计数 ⇒ 意识封存判定（讲义：「持续高伤害 + 无法逃离 + 无法阻止
        //    + 控制感接近于零」⇒ 允许进入最后一集：意识封存）。
        //    封存是**最后手段**：威胁解除后自动恢复（不留下永久创伤态）。
        let max_threat = self.max_threat();
        if max_threat >= THREAT_GUARD_THRESHOLD {
            self.state.threat_streak += 1;
        } else {
            self.state.threat_streak = 0;
        }
        if !self.state.sealed
            && self.state.threat_streak >= SEAL_STREAK_TICKS
            && self.control_level() <= SEAL_CONTROL_THRESHOLD
        {
            self.state.sealed = true;
        }
        if self.state.sealed && self.state.threat_streak == 0 {
            self.state.sealed = false; // 威胁解除 ⇒ 恢复（封存不是永久状态）
        }

        // 封存期间：**暂停**高层意识（当刻层）、新的社会学习、目标生成。
        // 但记忆/身份连续性/物理安全/审计日志**不关**（讲义明写）。
        if self.state.sealed {
            let action = self.decide_next();
            self.state.last_decision = Some(action.clone());
            return action;
        }

        // ① 目标生命周期：完成即放弃
        if let Some(goal) = self.state.goal_stack.first().cloned() {
            if let Some(domain) = goal.domain.clone() {
                if !self.domain_has_pending_work(&domain) {
                    self.abandon_goal("目标域已无待办 —— 自动放弃");
                    // 目标完成 ⇒ 抬起一条潜在关怀（主动发起的**生产来源**之一）：
                    // 「这个目标做完了，接下来该找什么？」—— 讲义：完成目标也是主体性事件。
                    self.raise_care(
                        &domain,
                        &format!("目标「{}」已完成，该找下一个目标了", goal.text),
                        0.4,
                    );
                }
            }
        }

        // ② 目标承诺：只在有具体活可干时承诺
        if self.state.goal_stack.is_empty() {
            if let Some(domain) = self.focus_domain() {
                let stats = self.domain_stats(&domain);
                if stats.contradictions > 0 {
                    self.commit_goal_for(
                        &domain,
                        &format!("消解 '{}' 的 {} 条矛盾", domain, stats.contradictions),
                        "焦点域存在未裁决矛盾",
                    );
                } else if stats.weak > 0 && stats.total >= DEEPEN_MIN_MEMORIES {
                    self.commit_goal_for(
                        &domain,
                        &format!("巩固 '{}' 的 {} 条弱记忆", domain, stats.weak),
                        "焦点域存在待巩固弱记忆",
                    );
                }
            }
        }

        // ③ 激活竞争 ⇒ 意识工作空间
        let threshold = self
            .state
            .priors
            .adjust_threshold(ACTIVATION_THRESHOLD_DEFAULT);
        let workspace = self.run_competition(threshold, WORKSPACE_CAPACITY_DEFAULT);

        // ④ 注意力落点
        //    优先取工作空间首条所属域（意识到的 ⇒ 注意到的）；
        //    工作空间尚空（确认窗口未满）⇒ 退到显著度最高的域
        //    ⇒ **注意力不会"瞎掉"**（否则确认窗口会让第 1 tick 全盲）。
        let new_focus = workspace
            .admitted
            .first()
            .and_then(|id| self.memories.get(id))
            .map(|m| m.domain.clone())
            .or_else(|| self.focus_domain());
        let switched = new_focus != self.state.attention_focus;
        if switched && new_focus.is_some() {
            // 注意力切换 = 新刺激 ⇒ 唤醒度小幅上升
            self.state.emotional_state.arousal =
                (self.state.emotional_state.arousal + 0.08).min(1.0);
            self.state.arousal = self.state.emotional_state.arousal;
        }
        self.state.attention_focus = new_focus;

        // ⑤ 意识水平 + 决策
        //    人格画像先刷新（决策的人格闸读 `state.persona`）⇒ 不刷新的话画像恒为空，
        //    人格闸会按「无依据不动手」原样返回 ⇒ 接线等于没接。
        self.refresh_persona();
        self.state.awareness = self.compute_awareness();
        let action = self.decide_next();

        // ⑥ 保护机制 ⇒ **抢占**：清空工作空间，只留最高分项，其余议程让位。
        if action.kind == NtActionKind::Guard {
            self.preempt_for_guard();
        }

        // ⑦ 主动发起 ⇒ 记冷却（没有冷却，晶体会变话痨）。
        //    冷却记在**域**上 ⇒ 同域的第二条关怀也要等。
        if action.kind == NtActionKind::Initiate {
            if let Some(domain) = action.target.clone() {
                self.state
                    .initiative_cooldown
                    .insert(domain.clone(), self.tick);
                if let Some(care) = self
                    .state
                    .care_items
                    .iter_mut()
                    .find(|c| c.domain == domain)
                {
                    care.last_initiated_tick = self.tick;
                }
            }
        }

        self.state.last_decision = Some(action.clone());
        action
    }

    /// 保护机制触发的**抢占** —— 工作空间收缩到只剩最高分项。
    ///
    /// 机制来源：`xinnan-tech/xiaozhi-esp32-server` 的 `core/handle/abortHandle.py`
    /// （源码实测：打断 = 置 `client_abort` + `clear_queues()` + 停 TTS + 清说话状态）
    /// —— 打断**不是**"降低音量"，是**显式抢占**：把当前占着通道的东西换掉。
    ///
    /// 讲义对应：DefenseLevel 触发时，其余议程让位。
    /// 只收缩**工作空间**（此刻装着什么），不删记忆 —— 保护 ≠ 自我毁灭。
    fn preempt_for_guard(&mut self) {
        let ws = &mut self.state.workspace;
        if ws.admitted.len() <= 1 {
            return;
        }
        let removed = ws.admitted.len() - 1;
        ws.admitted.truncate(1);
        ws.evicted += removed;
        ws.rejected += removed;
    }

    /// 跨会话续存 —— 把上一轮快照里的「当刻」接回来。
    ///
    /// 只填补**空位**，不覆盖当前值：`CrystalState::absorb_consciousness`
    /// 会先喂身份/记忆，再调本方法接续当刻。
    pub fn restore_present(
        &mut self,
        attention: Option<String>,
        goals: Vec<NtGoal>,
        awareness: f64,
        last_decision: Option<NtAction>,
        workspace: NtWorkspace,
        abandoned_goals: Vec<String>,
    ) {
        if self.state.goal_stack.is_empty() && !goals.is_empty() {
            self.state.goal_stack = goals;
            self.state.current_goal = self.state.goal_stack.first().map(|g| g.text.clone());
        }
        if self.state.attention_focus.is_none() {
            self.state.attention_focus = attention;
        }
        if self.state.awareness <= 0.0 {
            self.state.awareness = awareness;
        }
        if self.state.last_decision.is_none() {
            self.state.last_decision = last_decision;
        }
        if self.state.workspace.admitted.is_empty() {
            self.state.workspace = workspace;
        }
        for g in abandoned_goals {
            if self.state.abandoned_goals.len() >= ABANDONED_GOAL_HISTORY_CAP {
                break;
            }
            if !self.state.abandoned_goals.contains(&g) {
                self.state.abandoned_goals.push(g);
            }
        }
    }

    /// 自我报告 —— 晶体的自模型（识海第三层「自我/人物/世界模型」的对外投影）。
    ///
    /// 薄封装：真正的构造在自由函数 `NtSelfReport`（生产路径用那个）。
    pub fn self_report(&self) -> NtSelfReport {
        NtSelfReport(self)
    }

    /// **本地自由文本检索** —— 在晶体自己的记忆库里检索，**不联网、不依赖任何外部 app**。
    ///
    /// ## 为什么需要它（这就是「无限制检索」的落点）
    ///
    /// 此前晶体只有 `recall(domain, memory_type, limit)` —— 它要求**事先知道领域**，
    /// 也就是「你得先想清楚去哪个域找」。⇒ 检索能力被"域"卡死，
    /// 外部输入（抖音/浏览器/搜索 API）的领域标签成了**寻址的前提**。
    /// 本方法只要求**一个字符串**：任何问题都能直接问晶体。
    ///
    /// ## 打分
    ///
    /// - **BM25 简化版**（`k1=1.2`, `b=0.75`）：词频饱和 + 逆文档频率 + 长度归一；
    /// - **强度加成** `× (0.5 + 0.5·strength)`；
    /// - **访问热度加成** `× (1 + 0.05·ln(1+access_count))`；
    /// - **随眠降权** `× 0.6`（深层种子平时不表现，但**能被找到**）；
    /// - **过期记忆不参与**（保鲜期到期 ⇒ 不在当前意识里）。
    ///
    /// ## 检索即「被想起」
    ///
    /// 命中后刷新 `last_accessed` 与 `access_count` ⇒ 与 `decay()`（基准 = `last_accessed`）
    /// 一致：**被检索过的记忆不会淡掉**（讲义：被想起 ⇒ 变强 ⇒ 更难被忘掉）。
    ///
    /// **规模特性**：本实现每次检索都会现算语料分词，**O(总词数)**。
    /// 语料 ≫ 10 万条时应下沉到基座 FTS5（`nt_core_kb_primitives` 已有 `nodes_fts`）
    /// 或 sqlite-vec（8.2k, Apache-2.0）—— 那是有依赖的工程化路径，不是本方法的默认形态。
    pub fn search(&mut self, query: &str, limit: usize) -> Vec<NtSearchHit> {
        self.search_with_report(query, limit).0
    }

    /// 检索 + **可观测的后端报告**。
    ///
    /// 后端降级（例：FTS5 不可用 ⇒ 退回 BM25）**必须可观测** ——
    /// 静默降级会让「换后端了」被误读成「没命中」。
    /// 返回 `(命中列表, 降级原因)`；无降级时原因�� `None`。
    pub fn search_with_report(
        &mut self,
        query: &str,
        limit: usize,
    ) -> (Vec<NtSearchHit>, Option<String>) {
        let (index, fallback_reason) =
            NtRecallIndex::build(&self.memories, self.memories.len() >= FTS5_MIN_CORPUS);
        let mut hits = index.search(query, limit);

        // FTS5 不回传正文 ⇒ 按 id 回填（保证两个后端返回**同构**的结果）
        for h in &mut hits {
            if let Some(m) = self.memories.get(&h.id) {
                h.content = m.content.clone();
                h.memory_type = m.memory_type.clone();
                h.depth = m.depth;
                h.strength = m.strength;
            }
        }

        // 检索即「被想起」⇒ 刷新热度与时间戳
        for h in &hits {
            if let Some(m) = self.memories.get_mut(&h.id) {
                m.access_count = m.access_count.saturating_add(1);
                m.last_accessed = timestamp_now();
            }
        }
        (hits, fallback_reason)
    }

    /// 行动建议 — 基于当前状态生成。
    ///
    /// 2026-10-20 起本函数**委托 `decide_next()`**：此前它的
    /// `deepen` 分支连「有没有具体活」都不看，且全仓零生产调用。
    /// 现在它与 `update_present()` 走同一套决策，旧测试契约
    /// （空意识 ⇒ `"explore"`）保持不变。
    pub fn suggest_action(&self) -> Option<ActionSuggestion> {
        let action = self.decide_next();
        Some(ActionSuggestion {
            action_type: action.kind.as_str().to_string(),
            description: action.reason.clone(),
            reasoning: action.reason.clone(),
            confidence: action.confidence,
            target_memory_ids: self.state.workspace.admitted.clone(),
        })
    }

    /// 更新进化阶段：Transcend 要求链>50、连接比>0.6、跨域链≥5、记忆≥200
    /// 四门全过（单轮默认预算只到 Evolve，须多轮持续炼化）。
    fn update_phase(&mut self) {
        let memory_count = self.memories.len();
        let chain_count = self.reasoning_chains.len();
        // 读增量计数器 O(1)，全量炼 46万次 remember 不卡
        let connected = self.connected_count;
        let cross_domain = self
            .reasoning_chains
            .iter()
            .filter(|c| c.chain_type == ReasoningType::CrossDomain)
            .count();
        let connected_ratio = connected as f64 / memory_count.max(1) as f64;

        self.phase = if chain_count > 50
            && connected_ratio > 0.6
            && cross_domain >= 5
            && memory_count >= 200
        {
            EvolutionPhase::Transcend
        } else if chain_count > 20 {
            EvolutionPhase::Evolve
        } else if memory_count >= 51 && connected > 20 {
            EvolutionPhase::Integrate
        } else if memory_count >= 11 && chain_count < 5 {
            EvolutionPhase::Growth
        } else if memory_count <= 10 {
            EvolutionPhase::Seed
        } else {
            EvolutionPhase::Growth
        };
    }

    /// 更新能力评分（读增量计数器，O(1)）
    fn update_capabilities(&mut self) {
        let memory_count = self.memories.len() as f64;
        let chain_count = self.reasoning_chains.len() as f64;
        let connected = self.connected_count as f64;

        self.capabilities
            .insert("memory_capacity".into(), (memory_count / 1000.0).min(1.0));
        self.capabilities
            .insert("reasoning_depth".into(), (chain_count / 100.0).min(1.0));
        self.capabilities.insert(
            "pattern_recognition".into(),
            (connected / memory_count.max(1.0)).min(1.0),
        );

        let avg_confidence: f64 = self
            .reasoning_chains
            .iter()
            .map(|c| c.confidence)
            .sum::<f64>()
            .max(1.0);
        self.capabilities.insert(
            "self_awareness".into(),
            (avg_confidence / chain_count.max(1.0)).min(1.0),
        );
    }

    // ══════════════════════════════════════════════════════════════════════
    // 推理策略（规则式真实现 R-P0-1）
    //
    // 约束：结论必须包含前提的实际内容片段（可溯源），按字符截断
    // （绝不按字节切分，RUST-STANDARDS / clippy::string_slice 合规），
    // 无 unwrap / expect / panic，全路径返回 Option 或默认值。
    // ══════════════════════════════════════════════════════════════════════

    /// 结论片段最大字符数
    const SNIPPET_LEN: usize = 60;

    /// 按字符截断并加省略号（短文本原样返回）
    fn snippet(s: &str) -> String {
        if s.chars().count() > Self::SNIPPET_LEN {
            let taken: String = s.chars().take(Self::SNIPPET_LEN).collect();
            format!("{taken}…")
        } else {
            s.to_string()
        }
    }

    /// 中英停用词（关键词抽取用）
    fn is_stop(word: &str) -> bool {
        matches!(
            word,
            "的" | "了"
                | "在"
                | "是"
                | "和"
                | "与"
                | "及"
                | "或"
                | "将"
                | "被"
                | "对"
                | "等"
                | "中"
                | "上"
                | "下"
                | "这"
                | "那"
                | "它"
                | "其"
                | "不"
                | "没"
                | "很"
                | "都"
                | "也"
                | "就"
                | "还"
                | "个"
                | "有"
                | "我"
                | "你"
                | "the"
                | "a"
                | "an"
                | "of"
                | "to"
                | "in"
                | "is"
                | "and"
                | "or"
                | "for"
                | "with"
                | "on"
                | "by"
                | "as"
                | "at"
                | "from"
                | "that"
                | "this"
                | "it"
                | "are"
                | "was"
                | "be"
        )
    }

    /// 去掉回灌来源前缀 `[src:…]`，避免 `:` 切分把 tag 拆成
    /// 2 个 token 拉低 Jaccard（同体 5/7=0.71 < 0.8 漏拒；
    /// 去 tag 后 5/5=1.0 ≥ 0.8 正确拒绝）。
    fn strip_src_tag(text: &str) -> &str {
        if let Some(rest) = text.strip_prefix("[src:") {
            if let Some(end) = rest.find(']') {
                return rest[end + 1..].trim_start();
            }
        }
        text
    }

    /// 关键词抽取：按空白与中英标点切分，去停用词与单字符 token
    /// （crate 内共享：觉醒循环的新颖度验证复用同一分词口径）
    ///
    /// 2026-09-28 由 `pub(crate)` 提为 `pub`：`src/bin/nt_keywords.rs` 需要
    /// 把这个口径导出给 `scripts/ops/nt_jev_live_eval.py`（其原依赖
    /// `nt_verify_sim.keywords` 已随 2bbed32c 删除，脚本断链跑不起来）。
    ///
    /// **为何导出而不是让 Python 重写一份**：
    /// - 本函数是晶体核心的**权威分词**，带 `strip_src_tag` 前处理 + 停用词表 +
    ///   单字符过滤，且同一口径被觉醒循环的新颖度验证复用；Python 重写会立刻
    ///   产生第二套分词（「第二份真源会漂」，见 R-DISK-7 / R-SCAN-3）。
    /// - crate 内另有 3 个同名 `keywords`（`nt_crystal_task_fusion.rs:57`、
    ///   `nt_shared_mind.rs:22,173`）且**实现各不相同** ⇒「哪个权威」本身
    ///   就是歧义源，公开本函数可让调用方锚定唯一口径。
    ///
    /// 改本函数的口径会同时改变晶体核心的检索分词与外部评测口径 ——
    ///    这是**故意的**：它们本就该是同一个东西。
    ///
    /// ## CJK 处理（2026-09-29 修「中文近乎失明」）
    ///
    /// 原实现按空白/标点切分 ⇒ 中文整句只成 **1 个 token**：
    /// ```
    /// keywords("我的支付一直失败收不到验证码") -> ["我的支付一直失败收不到验证码"]
    /// keywords("支付网关")                     -> ["支付网关"]   # 永不相交
    /// ```
    /// 两句话语义高度相关（都是支付问题），判分器却给零分。
    /// 实测 339 条 jev-choice：中文语料下 top-1 45.8% vs 随机基线 38.1%。
    ///
    /// 修法与仓内**既有的两处实现同源**（`nt_shared_mind.rs:22`、
    /// `nt_crystal_task_fusion.rs:57` 都已做 bigram）：CJK 连续段额外产出
    /// **相邻二字组合（bigram）**，使「支付网关」与「我的支付…」能经由
    /// `支付` 相交。
    ///
    /// 为何不做词干还原（TODO 提到 `{"invoice"} & {"invoices"} == ∅`）：
    ///   英文侧靠 bigram 已能部分缓解（`in` + `on` 等），而引入词干器需要
    ///   外部依赖或自研规则 —— **那是另一个决策，不在本轮**。本轮只修
    ///   「CJK 整句成单 token」这个有实测数据支撑的问题。
    pub fn keywords(text: &str) -> Vec<String> {
        let cleaned = Self::strip_src_tag(text);
        let mut out: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        // ① 原有口径：空白/标点切分 + 停用词 + 单字符过滤（英文侧行为不变）
        let mut cjk_runs: Vec<String> = Vec::new();
        let mut ascii_tok = String::new();
        let mut pending_cjk: Vec<char> = Vec::new();

        let flush_ascii = |acc: &mut String, out: &mut Vec<String>, seen: &mut HashSet<String>| {
            if acc.chars().count() > 1 && !Self::is_stop(acc) && seen.insert(acc.clone()) {
                out.push(std::mem::take(acc));
            } else {
                acc.clear();
            }
        };
        let flush_cjk = |run: &mut Vec<char>,
                         out: &mut Vec<String>,
                         seen: &mut HashSet<String>,
                         runs: &mut Vec<String>| {
            if run.is_empty() {
                return;
            }
            // 整段保留（≥2 字且非停用），与既有实现一致
            let whole: String = run.iter().collect();
            if run.len() >= 2 && !Self::is_stop(&whole) && seen.insert(whole.clone()) {
                out.push(whole.clone());
            }
            // ② bigram：相邻二字组合，让不同句子的相关片段能相交
            for w in run.windows(2) {
                let bg: String = w.iter().collect();
                if seen.insert(bg.clone()) {
                    out.push(bg);
                }
            }
            runs.push(whole);
            run.clear();
        };

        for c in cleaned.chars() {
            if Self::is_cjk(c) {
                flush_ascii(&mut ascii_tok, &mut out, &mut seen);
                pending_cjk.push(c);
            } else {
                flush_cjk(&mut pending_cjk, &mut out, &mut seen, &mut cjk_runs);
                if c.is_whitespace()
                    || "，。、；：？！…—·,. ;:?!()（）「」『』\"'【】《》".contains(c)
                {
                    flush_ascii(&mut ascii_tok, &mut out, &mut seen);
                } else {
                    ascii_tok.push(c);
                }
            }
        }
        flush_ascii(&mut ascii_tok, &mut out, &mut seen);
        flush_cjk(&mut pending_cjk, &mut out, &mut seen, &mut cjk_runs);
        out
    }

    /// CJK 判定口径 —— 与 `nt_shared_mind.rs:18` / `nt_crystal_task_fusion.rs:52`
    /// **同源同范围**（基本汉字区）。全仓另有 4 个 `is_cjk` 副本，其中
    /// `l1_action/nt_core_llm/mod.rs:55` 口径更宽（含 CJK 标点/假名/谚文/全角），
    /// 尚未统一 —— 见 TODO 的 DRY 债登记，**不在本轮改动范围**。
    /// 2026-09-29：本地副本已删，改用唯一事实源（同 `nt_shared_mind.rs`）。
    /// 分词用**窄**口径；宽口径会把标点塞进 bigram。
    fn is_cjk(c: char) -> bool {
        neotrix_types::core::nt_cjk::is_cjk_han(c)
    }

    /// 跨前提共享词：按出现频次排序取前 5（归纳/演绎的证据核心）
    fn shared_terms(premises: &[Memory]) -> Vec<String> {
        let mut freq: HashMap<String, usize> = HashMap::new();
        for m in premises {
            for k in Self::keywords(&m.content) {
                *freq.entry(k).or_insert(0) += 1;
            }
        }
        let mut ranked: Vec<(String, usize)> = freq.into_iter().collect();
        // clippy::unnecessary_sort_by（2026-10-20 收尾批）：降序 `sort_by` ⇒ `sort_by_key(Reverse)`。
        // 语义不变：皆稳定排序、键为纯读取（`usize` 是 `Ord`）。
        ranked.sort_by_key(|x| std::cmp::Reverse(x.1));
        ranked.into_iter().take(5).map(|(w, _)| w).collect()
    }

    /// 前提置信度均值（结论置信度来源，钳制到 [0.1, 1.0]）
    fn premise_confidence(premises: &[Memory]) -> f64 {
        if premises.is_empty() {
            return 0.5;
        }
        let sum: f64 = premises.iter().map(|m| m.confidence).sum();
        (sum / premises.len() as f64).clamp(0.1, 1.0)
    }

    fn deduce(&self, premises: &[Memory]) -> String {
        let first_domain = premises
            .first()
            .map(|m| m.domain.as_str())
            .unwrap_or("general");
        let same_domain = premises.iter().all(|m| m.domain == first_domain);
        let shared = Self::shared_terms(premises);
        let shared_txt = if shared.is_empty() {
            "共同前提".to_string()
        } else {
            shared.join("、")
        };
        let evidence: Vec<String> = premises.iter().map(|m| Self::snippet(&m.content)).collect();
        if same_domain {
            format!(
                "演绎({first_domain})：由{}可得，{shared_txt}成立",
                evidence.join(" ＋ ")
            )
        } else {
            format!(
                "演绎(跨域)：由{}可得，{shared_txt}成立",
                evidence.join(" ＋ ")
            )
        }
    }

    fn induce(&self, premises: &[Memory]) -> String {
        let mut by_domain: HashMap<&str, usize> = HashMap::new();
        for m in premises {
            *by_domain.entry(m.domain.as_str()).or_insert(0) += 1;
        }
        let (top_domain, top_n) = by_domain
            .into_iter()
            .max_by_key(|(_, n)| *n)
            .map(|(d, n)| (d.to_string(), n))
            .unwrap_or(("general".to_string(), 0));
        let shared = Self::shared_terms(premises);
        let shared_txt = if shared.is_empty() {
            "未命名共性".to_string()
        } else {
            shared.join("、")
        };
        format!("归纳({top_domain})：{top_n}条同域现象共享“{shared_txt}”，提炼为共性模式")
    }

    fn abduce(&self, premises: &[Memory]) -> String {
        let best = premises.iter().max_by(|a, b| {
            a.confidence
                .partial_cmp(&b.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let effect = premises
            .last()
            .map(|m| Self::snippet(&m.content))
            .unwrap_or_default();
        match best {
            Some(b) => format!(
                "溯因：观察到“{effect}”，最可能的解释是“{}”（置信{:.2}）",
                Self::snippet(&b.content),
                b.confidence.clamp(0.0, 1.0)
            ),
            None => "溯因：前提为空，无解释".to_string(),
        }
    }

    fn analogize(&self, premises: &[Memory]) -> String {
        let first_snip = premises
            .first()
            .map(|m| Self::snippet(&m.content))
            .unwrap_or_default();
        let first_domain = premises
            .first()
            .map(|m| m.domain.as_str())
            .unwrap_or("general");
        let second = premises.get(1);
        let shared = Self::shared_terms(premises);
        let shared_txt = if shared.is_empty() {
            "隐含结构".to_string()
        } else {
            shared.join("、")
        };
        match second {
            Some(s) => format!(
                "类比：{first_domain}中的“{first_snip}”与{}中的“{}”结构相似，共享{shared_txt}",
                s.domain,
                Self::snippet(&s.content)
            ),
            None => format!("类比：{first_domain}中的“{first_snip}”暂无跨域映射对象"),
        }
    }

    fn cross_domain_reason(&self, premises: &[Memory]) -> String {
        let mut domains: Vec<&str> = premises.iter().map(|m| m.domain.as_str()).collect();
        domains.sort_unstable();
        domains.dedup();
        let shared = Self::shared_terms(premises);
        let shared_txt = if shared.is_empty() {
            "待发现的交叉点".to_string()
        } else {
            shared.join("、")
        };
        let evidence: Vec<String> = premises.iter().map(|m| Self::snippet(&m.content)).collect();
        format!(
            "跨域融合({})：由{}交汇，得到域交叉新知——{shared_txt}",
            domains.join(" × "),
            evidence.join(" ＋ ")
        )
    }
}

fn timestamp_now() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl std::fmt::Display for CrystalConsciousness {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "=== Crystal Consciousness: {} ===", self.identity.name)?;
        writeln!(f, "Phase: {:?}", self.phase)?;
        writeln!(f, "Tick: {}", self.tick)?;
        writeln!(f, "Memories: {}", self.memories.len())?;
        writeln!(f, "Reasoning chains: {}", self.reasoning_chains.len())?;
        writeln!(f, "Capabilities:")?;
        for (k, v) in &self.capabilities {
            writeln!(f, "  {}: {:.3}", k, v)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::CrystalConsciousness;
    use std::collections::HashSet;

    fn kws(s: &str) -> HashSet<String> {
        CrystalConsciousness::keywords(s).into_iter().collect()
    }

    /// 🔴 回归锁：TODO.md「实测发现：keywords() 对中文近乎失明」。
    ///
    /// 原实现按空白/标点切分 ⇒ 中文整句只成 1 个 token，于是
    /// `{"我的支付一直失败收不到验证码"} & {"支付网关"} == ∅`：
    /// 两句话在语义上高度相关（都是支付问题），判分器却给零分。
    ///
    /// 该缺陷从未被任何测试覆盖 —— 修它之前先让缺陷可测。
    #[test]
    fn keywords_cjk_sentence_is_not_single_token() {
        let k = kws("我的支付一直失败收不到验证码");
        assert!(
            k.len() > 1,
            "中文整句仍只成 1 个 token ⇒ CJK 失明未修：{:?}",
            k
        );
    }

    /// 两个语义相关的中文短语必须能相交（否则检索/新颖度判定对中文恒为 0）。
    #[test]
    fn keywords_cjk_related_phrases_intersect() {
        let a = kws("我的支付一直失败收不到验证码");
        let b = kws("支付网关");
        let inter: Vec<&String> = a.intersection(&b).collect();
        assert!(
            !inter.is_empty(),
            "『我的支付一直失败…』与『支付网关』零交集：a={:?} b={:?}",
            a,
            b
        );
    }

    /// 反向锁：不得为修中文而破坏英文口径（分词器是英中双语权威口径）。
    #[test]
    fn keywords_ascii_behaviour_preserved() {
        let k = kws("The invoice was not paid for the gateway");
        assert!(k.contains("invoice"), "英文词元丢失：{:?}", k);
        assert!(k.contains("gateway"), "英文词元丢失：{:?}", k);
        // 停用词与单字符仍应被过滤
        assert!(!k.contains("the"), "停用词未过滤：{:?}", k);
        assert!(!k.contains("a"), "停用词未过滤：{:?}", k);
    }

    /// 停用词表含中文单字；CJK bigram 不得把它们单独吐出来。
    #[test]
    fn keywords_cjk_stopwords_still_filtered() {
        let k = kws("我的支付");
        assert!(!k.contains("的"), "中文停用字未过滤：{:?}", k);
        assert!(!k.contains("我"), "中文停用字未过滤：{:?}", k);
    }

    /// 空/纯标点输入不得 panic，且返回空集。
    #[test]
    fn keywords_degenerate_input_is_empty() {
        assert!(kws("").is_empty());
        assert!(kws("，。、；：？！").is_empty());
        assert!(kws("   \n\t ").is_empty());
    }

    /// src tag 前处理仍生效（`strip_src_tag` 是本函数的前置契约）。
    #[test]
    fn keywords_strips_src_tag() {
        let k = kws("[src:foo/bar] 支付网关配置");
        assert!(
            !k.iter().any(|t| t.contains("src")),
            "src tag 未剥离：{:?}",
            k
        );
        assert!(!k.is_empty(), "剥离后应仍有有效词元");
    }
}
