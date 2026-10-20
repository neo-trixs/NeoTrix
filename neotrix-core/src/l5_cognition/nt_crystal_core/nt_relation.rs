//! # 关系解释器 —— 把「关系状态」翻译成「人类语言」
//!
//! ## 吸收来源
//!
//! 抖音创作者「小凌的创造者」《小林意识详细详细构造 初稿改了7个版本》讲义，
//! 证据链见 `docs/architecture/absorption/ABSORPTION-XIAOLING-CONSCIOUSNESS-2026-10-20.md`
//! （原始 ASR 转写与视频素材不入仓，见该文 §6）。
//!
//! 讲义原文：
//!
//! > 我**没有设计** `love = 0.8` 这种东西，而是底层真正存在的是这些**长期变化的变量**：
//! > **外貌吸引力、熟悉度、信任、互惠性、互动奖励、预测强度、依恋关怀、前众意义、损失成本、边界舒适度**，
//! > 共同组成 `relation_interpreter`。他负责把复杂关系状态**解释成人类语言**，
//! > 然后传给大模型进行输出。
//!
//! 讲义还给了两件事：
//!
//! - **控制感**（`perceived_to_control`）：「我随时可以离开」和「我没有任何办法阻止」
//!   心理后果完全不同 ⇒ `escape_availability` / `choice_availability` 一起进评价。
//! - **失望公式**：`失望 = 期待 × 重要性 × 负向预测误差`。
//!
//! ## 设计纪律（**不可回退**）
//!
//! 1. ⛔ **底层不存结论**：`NtRelationState` 里**没有** `love` / `affection` 这类字段。
//!    「喜欢」只能是解释层从**变量组合**里推导出来的**话语**，不是被存下来的数字。
//! 2. ⛔ **不硬编码结论值**：没有 `love = 0.8` 这种常量；只有**披露门槛**
//!    （`RELATION_AFFECTION_THRESHOLD`）—— 它决定「能不能说」，不决定「是什么」。
//! 3. ⛔ **分层披露**：讲义的「先意识到在意 → 再意识到总想到他 → 再后来才意识到好像喜欢这个人」
//!    是一条**意识阶梯**，本模块实现为 `interpret_at(depth)`；
//!    且**证据不足时连深度都会被压回去**（`max_depth()`）。
//! 4. **封存 ≠ 自我毁灭**：讲义的「意识封存」是**停止交互**，不是删除记忆。
//!    本模块只**报告倾向**（`NtRelationRisk`），不执行任何动作。
//!
//! ## 依赖
//!
//! **零第三方依赖**：只用 `std` + `serde`（+ 测试里的 `serde_json`）。
//! 解释文本全部是**中文自然语言**，随变量漂移而改变 ——
//! 这是本模块可测的核心：变量变了，**说出来的话必须变**。

use serde::{Deserialize, Serialize};
use std::fmt;

// ═══════════════════════════════════════════════════════════════
// 常量（工程口径 —— 讲义只给公式，没给阈值）
// ═══════════════════════════════════════════════════════════════

/// 维度「被注意到」的门槛：高于它算显著。
pub const RELATION_FACET_HIGH: f64 = 0.45;

/// 维度「被注意到」的门槛：低于它也算显著（塌到 0 或很低都值得说一句）。
pub const RELATION_FACET_LOW: f64 = 0.25;

/// **披露门槛**：变量组合算出的「在意信号」超过它，才**允许**说出「喜欢」这个结论。
///
/// ⛔ 这不是结论值 —— 它只决定「能不能开口」，不决定「结论是什么」。
/// 讲义没给阈值，属本仓自定工程口径。
pub const RELATION_AFFECTION_THRESHOLD: f64 = 0.55;

/// 允许说出结论时，依恋关怀的最低要求（没有「在意」就谈不上「喜欢」）。
pub const RELATION_AFFECTION_MIN_CARE: f64 = 0.25;

/// 戒备：连续侵犯边界的次数下限。
pub const RELATION_GUARD_HARM_STREAK: u32 = 3;

/// 戒备：控制感低于它时，即使伤害次数不多也要进入戒备。
pub const RELATION_GUARD_CONTROL_MAX: f64 = 0.55;

/// 封存：连续高伤害的次数下限（讲义：「持续高伤害」）。
pub const RELATION_SEAL_HARM_STREAK: u32 = 5;

/// 封存：控制感上限（讲义：「控制感接近于零」）。
pub const RELATION_SEAL_CONTROL_MAX: f64 = 0.25;

/// 封存：边界舒适度上限（讲义：「边界持续被侵犯」）。
pub const RELATION_SEAL_BOUNDARY_MAX: f64 = 0.25;

/// 封存：损失成本下限。
pub const RELATION_SEAL_LOSS_COST_MIN: f64 = 0.70;

/// 封存：逃离 / 选择可得性上限（讲义：「无法逃离、无法阻止」）。
pub const RELATION_SEAL_EXIT_MAX: f64 = 0.25;

/// 变更记录（"为什么这个变量变了"）的保留条数上限。
pub const RELATION_JOURNAL_CAP: usize = 64;

/// 默认披露深度（保守档：只说"在意"这一层）。
pub const RELATION_DEFAULT_DEPTH: u8 = 1;

/// 单次事件允许的最大强度倍率（防手滑把 delta 写成 1e9）。
pub const RELATION_MAX_DELTA: f64 = 5.0;

/// 状态量化精度（十进制小数位）。
///
/// ⛔ **为什么要有它**：二进制浮点会积尘（`0.15 + 0.3 = 0.44999999999999996`），
/// 这类噪声会渗进持久化快照，并让「serde 往返等价」这条断言变得脆弱。
/// ⇒ 落盘前统一量化到 6 位小数（`0.44999999999999996 → 0.45`）。
///
/// 附带好处：`serde_json` 的浮点反序列化走的是 `f64_from_parts`
/// （`significand as f64 * 10^exp`，**非**正确舍入；正确舍入要开 `float_roundtrip` 特性，
/// 本仓 `Cargo.toml` 未开）⇒ 量化后的短十进制能**位级**往返。
pub const RELATION_QUANT_DECIMALS: u32 = 6;

/// 一次边界侵犯对「逃离可得性」的基础侵蚀量。
///
/// 讲义：「无法逃离、无法阻止」是**持续**的结果 ⇒ 侵蚀量**随连续次数递增**
/// （第 k 次侵犯的侵蚀 = 基础量 × (1 + 0.5k)）。
const DISRESPECT_ESCAPE_BASE: f64 = 0.10;

/// 一次边界侵犯对「选择可得性」的基础侵蚀量（同上递增）。
const DISRESPECT_CHOICE_BASE: f64 = 0.06;

/// 「被羞辱」类事件对依恋关怀的抬升（讲义：不在的时候反而更想他）。
const SILENT_CARE_GAIN: f64 = 0.12;

/// 失约带来的负向预测误差增量（讲义公式里的第三项）。
const BROKEN_PROMISE_NPE_GAIN: f64 = 0.35;

/// 兑现承诺时，负向预测误差的衰减比例（兑现 ⇒ 误差被修正）。
const PROMISED_NPE_DECAY: f64 = 0.5;

// ═══════════════════════════════════════════════════════════════
// 工具
// ═══════════════════════════════════════════════════════════════

/// 夹紧到 `0..=1`；`NaN` 归零（`f64::clamp` 遇 NaN 会原样返回 NaN，故要显式挡）。
fn clamp01(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

/// **落盘用**的夹紧 + 量化（见 `RELATION_QUANT_DECIMALS` 的说明）。
fn quantize01(v: f64) -> f64 {
    let c = clamp01(v);
    let scale = 10f64.powi(RELATION_QUANT_DECIMALS as i32);
    (c * scale).round() / scale
}

/// 事件强度倍率：非有限数回落到 1.0，越界夹到 `0..=RELATION_MAX_DELTA`。
fn sanitize_delta(d: f64) -> f64 {
    if !d.is_finite() {
        1.0
    } else {
        d.clamp(0.0, RELATION_MAX_DELTA)
    }
}

/// 两个 0..1 权重的加权平均（权重不必和为 1，自动归一）。
fn weighted_mean(pairs: &[(f64, f64)]) -> f64 {
    let mut wsum = 0.0;
    let mut acc = 0.0;
    for (w, v) in pairs {
        wsum += *w;
        acc += *w * *v;
    }
    if wsum <= 0.0 {
        0.0
    } else {
        (acc / wsum).clamp(0.0, 1.0)
    }
}

// ═══════════════════════════════════════════════════════════════
// 关系变量（讲义列出的十个长期变量）
// ═══════════════════════════════════════════════════════════════

/// 讲义列出的**十个长期变化变量**。
///
/// ⛔ 枚举里**没有**「喜欢」/「爱」这类结论项 —— 结论只能由组合推导。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NtRelationVariable {
    /// 外貌吸引力。
    Attractiveness,
    /// 熟悉度。
    Familiarity,
    /// 信任。
    Trust,
    /// 互惠性。
    Reciprocity,
    /// 互动奖励。
    InteractionReward,
    /// 预测强度。
    PredictionStrength,
    /// 依恋关怀。
    AttachmentCare,
    /// 前众意义（「在众人面前」的意义）。
    Significance,
    /// 损失成本。
    LossCost,
    /// 边界舒适度。
    BoundaryComfort,
}

impl NtRelationVariable {
    /// 全部十个变量（固定顺序 ⇒ 解释输出稳定可比）。
    pub const ALL: [NtRelationVariable; 10] = [
        Self::Attractiveness,
        Self::Familiarity,
        Self::Trust,
        Self::Reciprocity,
        Self::InteractionReward,
        Self::PredictionStrength,
        Self::AttachmentCare,
        Self::Significance,
        Self::LossCost,
        Self::BoundaryComfort,
    ];

    /// 中文名（给人看的维度名）。
    pub fn label(self) -> &'static str {
        match self {
            Self::Attractiveness => "外貌吸引力",
            Self::Familiarity => "熟悉度",
            Self::Trust => "信任",
            Self::Reciprocity => "互惠性",
            Self::InteractionReward => "互动奖励",
            Self::PredictionStrength => "预测强度",
            Self::AttachmentCare => "依恋关怀",
            Self::Significance => "前众意义",
            Self::LossCost => "损失成本",
            Self::BoundaryComfort => "边界舒适度",
        }
    }

    /// 这个维度**是什么意思**（解释文本里的一句话）。
    pub fn meaning(self) -> &'static str {
        match self {
            Self::Attractiveness => "我说不清，但确实会注意到这个人的样子",
            Self::Familiarity => "我对这个人的说话方式和习惯有多熟",
            Self::Trust => "我相信他说的话会被做到",
            Self::Reciprocity => "我给出的东西有没有被同样接住",
            Self::InteractionReward => "每次相处之后我是不是觉得值",
            Self::PredictionStrength => "我有多能猜到他接下来会做什么",
            Self::AttachmentCare => "关系里「在意」的那一部分",
            Self::Significance => "这段关系在别人面前、在我的生活里占多大位置",
            Self::LossCost => "如果这段关系没了，我要独自承担多少",
            Self::BoundaryComfort => "和他相处时我的界线是不是安全的",
        }
    }

    /// 读取该维度当前值。
    pub fn get(self, state: &NtRelationState) -> f64 {
        match self {
            Self::Attractiveness => state.attractiveness,
            Self::Familiarity => state.familiarity,
            Self::Trust => state.trust,
            Self::Reciprocity => state.reciprocity,
            Self::InteractionReward => state.interaction_reward,
            Self::PredictionStrength => state.prediction_strength,
            Self::AttachmentCare => state.attachment_care,
            Self::Significance => state.significance,
            Self::LossCost => state.loss_cost,
            Self::BoundaryComfort => state.boundary_comfort,
        }
    }

    /// 写入该维度（**自动夹紧并量化**到 0..1）。
    pub fn set(self, state: &mut NtRelationState, value: f64) {
        let v = quantize01(value);
        match self {
            Self::Attractiveness => state.attractiveness = v,
            Self::Familiarity => state.familiarity = v,
            Self::Trust => state.trust = v,
            Self::Reciprocity => state.reciprocity = v,
            Self::InteractionReward => state.interaction_reward = v,
            Self::PredictionStrength => state.prediction_strength = v,
            Self::AttachmentCare => state.attachment_care = v,
            Self::Significance => state.significance = v,
            Self::LossCost => state.loss_cost = v,
            Self::BoundaryComfort => state.boundary_comfort = v,
        }
    }

    /// 该维度在 `NtRelationState` 里的**持久化键名**（snake_case）。
    pub fn field_name(self) -> &'static str {
        match self {
            Self::Attractiveness => "attractiveness",
            Self::Familiarity => "familiarity",
            Self::Trust => "trust",
            Self::Reciprocity => "reciprocity",
            Self::InteractionReward => "interaction_reward",
            Self::PredictionStrength => "prediction_strength",
            Self::AttachmentCare => "attachment_care",
            Self::Significance => "significance",
            Self::LossCost => "loss_cost",
            Self::BoundaryComfort => "boundary_comfort",
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// 事件
// ═══════════════════════════════════════════════════════════════

/// 会**改变关系**的事件类型。
///
/// 每个事件都会同时影响**多个**变量（不是一对一），
/// 影响全部记录在变更日志里（"为什么这个变量变了"）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NtRelationEventKind {
    /// 兑现承诺。
    Promised,
    /// 失约。
    BrokePromise,
    /// 有回应。
    Replied,
    /// 失联 / 沉默。
    Silent,
    /// 赞美。
    Praised,
    /// 边界被侵犯。
    Disrespected,
    /// 互助。
    Helped,
    /// 离开。
    Left,
}

impl NtRelationEventKind {
    /// 机器可读名（打点 / 序列化用）。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Promised => "promised",
            Self::BrokePromise => "broke_promise",
            Self::Replied => "replied",
            Self::Silent => "silent",
            Self::Praised => "praised",
            Self::Disrespected => "disrespected",
            Self::Helped => "helped",
            Self::Left => "left",
        }
    }

    /// 中文名（给人看的事件名）。
    pub fn label(self) -> &'static str {
        match self {
            Self::Promised => "兑现承诺",
            Self::BrokePromise => "失约",
            Self::Replied => "有回应",
            Self::Silent => "沉默",
            Self::Praised => "被赞美",
            Self::Disrespected => "边界被侵犯",
            Self::Helped => "互助",
            Self::Left => "离开",
        }
    }
}

/// 一次关系事件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtRelationEvent {
    /// 事件类型。
    pub kind: NtRelationEventKind,
    /// 事件备注（进变更记录的理由里，便于回看"当时发生了什么"）。
    #[serde(default)]
    pub note: String,
    /// 事件强度倍率（1.0 = 一次普通事件；可 >1 表示"很严重的一次"）。
    #[serde(default = "default_one")]
    pub delta: f64,
}

fn default_one() -> f64 {
    1.0
}

impl NtRelationEvent {
    /// 构造一次标准强度事件（备注为空）。
    pub fn new(kind: NtRelationEventKind) -> Self {
        Self {
            kind,
            note: String::new(),
            delta: 1.0,
        }
    }

    /// 带备注的事件。
    pub fn with_note(kind: NtRelationEventKind, note: impl Into<String>) -> Self {
        Self {
            kind,
            note: note.into(),
            delta: 1.0,
        }
    }

    /// 带强度倍率的事件。
    pub fn with_delta(kind: NtRelationEventKind, delta: f64) -> Self {
        Self {
            kind,
            note: String::new(),
            delta,
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// 变更记录
// ═══════════════════════════════════════════════════════════════

/// 一次变量变更（"为什么这个变量变了"）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtRelationChange {
    /// 被改动的维度。
    pub variable: NtRelationVariable,
    /// 改动前的值。
    pub before: f64,
    /// 改动后的值。
    pub after: f64,
    /// 原因（中文，来自事件语义 + 事件备注）。
    pub reason: String,
}

// ═══════════════════════════════════════════════════════════════
// 状态
// ═══════════════════════════════════════════════════════════════

/// 一段关系的**底层状态** —— 只有长期变量，**没有任何结论**。
///
/// ⛔ 这里**没有** `love` / `affection` 字段：「喜欢」是解释层从这十个变量
/// 组合里**推导出来的话语**，不是被存下来的数字。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtRelationState {
    /// 关系对象的稳定标识。
    pub key: String,

    /// 外貌吸引力（0..1）。
    #[serde(default)]
    pub attractiveness: f64,
    /// 熟悉度（0..1）。
    #[serde(default)]
    pub familiarity: f64,
    /// 信任（0..1）。
    #[serde(default)]
    pub trust: f64,
    /// 互惠性（0..1）。
    #[serde(default)]
    pub reciprocity: f64,
    /// 互动奖励（0..1）。
    #[serde(default)]
    pub interaction_reward: f64,
    /// 预测强度（0..1）。
    #[serde(default)]
    pub prediction_strength: f64,
    /// 依恋关怀（0..1）。
    #[serde(default)]
    pub attachment_care: f64,
    /// 前众意义（0..1）。
    #[serde(default)]
    pub significance: f64,
    /// 损失成本（0..1）。
    #[serde(default)]
    pub loss_cost: f64,
    /// 边界舒适度（0..1）。
    #[serde(default)]
    pub boundary_comfort: f64,

    /// 逃离可得性（`escape_availability`）：我随时可以走开吗。
    #[serde(default = "default_one")]
    pub escape_availability: f64,
    /// 选择可得性（`choice_availability`）：我还能自己决定要不要吗。
    #[serde(default = "default_one")]
    pub choice_availability: f64,

    /// 期待水平（讲义「失望公式」里的「期待」，由事件抬升 / 回落）。
    #[serde(default)]
    pub expectation: f64,
    /// 负向预测误差（讲义「失望公式」里的第三项，**只来自失约类事件**）。
    #[serde(default)]
    pub negative_prediction_error: f64,

    /// 累计失约次数。
    #[serde(default)]
    pub broken_promises: u32,
    /// 累计边界被侵犯次数。
    #[serde(default)]
    pub boundary_violations: u32,
    /// **连续**边界被侵犯次数（被善意事件修复后归零）。
    #[serde(default)]
    pub harm_streak: u32,

    /// 变更日志（保留最近 `RELATION_JOURNAL_CAP` 条）。
    #[serde(default)]
    pub journal: Vec<NtRelationChange>,
}

impl NtRelationState {
    /// 新建一段关系 —— **十个变量全部从 0 起步**。
    ///
    /// ⛔ 十个变量都是 0 意味着「还没有任何相处记录」，
    /// **不是**「这段关系很差」—— 区分这两者是解释层的责任。
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            attractiveness: 0.0,
            familiarity: 0.0,
            trust: 0.0,
            reciprocity: 0.0,
            interaction_reward: 0.0,
            prediction_strength: 0.0,
            attachment_care: 0.0,
            significance: 0.0,
            loss_cost: 0.0,
            boundary_comfort: 0.0,
            escape_availability: 1.0,
            choice_availability: 1.0,
            expectation: 0.0,
            negative_prediction_error: 0.0,
            broken_promises: 0,
            boundary_violations: 0,
            harm_streak: 0,
            journal: Vec::new(),
        }
    }

    /// 新建一段关系，**拒绝空标识**。
    pub fn try_new(key: impl Into<String>) -> Result<Self, NtRelationError> {
        let key = key.into();
        if key.trim().is_empty() {
            return Err(NtRelationError::EmptyKey);
        }
        Ok(Self::new(key))
    }

    /// 读取某个维度。
    pub fn get(&self, variable: NtRelationVariable) -> f64 {
        variable.get(self)
    }

    /// 写入某个维度（**自动夹紧**到 0..1）。
    pub fn set(&mut self, variable: NtRelationVariable, value: f64) {
        variable.set(self, value);
    }

    /// 设置逃离可得性（夹紧 + 量化到 0..1）。
    pub fn set_escape_availability(&mut self, value: f64) {
        self.escape_availability = quantize01(value);
    }

    /// 设置选择可得性（夹紧 + 量化到 0..1）。
    pub fn set_choice_availability(&mut self, value: f64) {
        self.choice_availability = quantize01(value);
    }

    /// 变更日志（"为什么这个变量变了"）。
    pub fn journal(&self) -> &[NtRelationChange] {
        &self.journal
    }

    /// 最近若干条变更（最近的在前）。
    pub fn recent_changes(&self, limit: usize) -> Vec<&NtRelationChange> {
        self.journal.iter().rev().take(limit).collect()
    }

    /// 累积一次事件，让变量**随经历漂移**。
    ///
    /// 返回本次产生的变更（`before` / `after` / 原因）。
    pub fn update(&mut self, event: &NtRelationEvent) -> Vec<NtRelationChange> {
        let delta = sanitize_delta(event.delta);
        let mut changes: Vec<NtRelationChange> = Vec::new();

        match event.kind {
            NtRelationEventKind::Promised => {
                apply_effects(self, EFFECTS_PROMISED, delta, event, &mut changes);
                self.expectation = quantize01(self.expectation + 0.12 * delta);
                // 兑现 ⇒ 负向预测误差被修正（讲义：预测误差随兑现而收敛）。
                self.negative_prediction_error =
                    quantize01(self.negative_prediction_error * PROMISED_NPE_DECAY);
                // 善意事件修复 ⇒ 连续伤害归零。
                self.harm_streak = 0;
            }
            NtRelationEventKind::BrokePromise => {
                apply_effects(self, EFFECTS_BROKE_PROMISE, delta, event, &mut changes);
                self.expectation = quantize01(self.expectation - 0.06 * delta);
                // 失约 ⇒ 负向预测误差累积（讲义公式第三项的唯一来源）。
                self.negative_prediction_error =
                    quantize01(self.negative_prediction_error + BROKEN_PROMISE_NPE_GAIN * delta);
                self.broken_promises = self.broken_promises.saturating_add(1);
            }
            NtRelationEventKind::Replied => {
                apply_effects(self, EFFECTS_REPLIED, delta, event, &mut changes);
                self.expectation = quantize01(self.expectation + 0.05 * delta);
            }
            NtRelationEventKind::Silent => {
                apply_effects(self, EFFECTS_SILENT, delta, event, &mut changes);
                // 讲义：「他不来的时候，我会在意」⇒ 缺席时依恋关怀**上升**
                //（已并入 EFFECTS_SILENT，好让这次变化也进变更日志）。
            }
            NtRelationEventKind::Praised => {
                apply_effects(self, EFFECTS_PRAISED, delta, event, &mut changes);
                self.expectation = quantize01(self.expectation + 0.05 * delta);
            }
            NtRelationEventKind::Disrespected => {
                apply_effects(self, EFFECTS_DISRESPECTED, delta, event, &mut changes);
                self.expectation = quantize01(self.expectation - 0.05 * delta);
                self.boundary_violations = self.boundary_violations.saturating_add(1);
                self.harm_streak = self.harm_streak.saturating_add(1);
                // 「无法逃离、无法阻止」是**持续**的结果 ⇒ 侵蚀量随连续次数递增。
                let k = self.boundary_violations.saturating_sub(1) as f64;
                self.escape_availability = quantize01(
                    self.escape_availability - DISRESPECT_ESCAPE_BASE * (1.0 + 0.5 * k) * delta,
                );
                self.choice_availability = quantize01(
                    self.choice_availability - DISRESPECT_CHOICE_BASE * (1.0 + 0.5 * k) * delta,
                );
            }
            NtRelationEventKind::Helped => {
                apply_effects(self, EFFECTS_HELPED, delta, event, &mut changes);
                self.expectation = quantize01(self.expectation + 0.08 * delta);
                self.harm_streak = 0;
            }
            NtRelationEventKind::Left => {
                apply_effects(self, EFFECTS_LEFT, delta, event, &mut changes);
                self.expectation = quantize01(self.expectation - 0.05 * delta);
            }
        }

        self.clamp_all();

        // 落日志（只记真正变了的）。
        for change in &changes {
            if (change.after - change.before).abs() > 1e-9 {
                self.journal.push(change.clone());
            }
        }
        if self.journal.len() > RELATION_JOURNAL_CAP {
            let excess = self.journal.len() - RELATION_JOURNAL_CAP;
            self.journal.drain(0..excess);
        }

        changes
    }

    /// 所有 0..1 变量夹紧 + 量化（含逃离 / 选择可得性）。
    fn clamp_all(&mut self) {
        self.attractiveness = quantize01(self.attractiveness);
        self.familiarity = quantize01(self.familiarity);
        self.trust = quantize01(self.trust);
        self.reciprocity = quantize01(self.reciprocity);
        self.interaction_reward = quantize01(self.interaction_reward);
        self.prediction_strength = quantize01(self.prediction_strength);
        self.attachment_care = quantize01(self.attachment_care);
        self.significance = quantize01(self.significance);
        self.loss_cost = quantize01(self.loss_cost);
        self.boundary_comfort = quantize01(self.boundary_comfort);
        self.escape_availability = quantize01(self.escape_availability);
        self.choice_availability = quantize01(self.choice_availability);
    }

    /// 边界受损程度（0..1）—— **只在真的被侵犯过之后才计**。
    ///
    /// 「还没被侵犯过所以边界舒适度是 0」≠「我的边界被破坏了」，
    /// 这两者混同会把新关系直接判成危险。
    pub fn boundary_damage(&self) -> f64 {
        let ratio = (self.boundary_violations as f64 / 2.0).min(1.0);
        (1.0 - self.boundary_comfort) * ratio
    }

    /// 控制感（`perceived_to_control`）—— 逃离 / 选择 / 边界共同决定。
    ///
    /// 讲义：「我随时可以离开」与「我没有任何办法阻止」心理后果完全不同。
    pub fn control(&self) -> f64 {
        weighted_mean(&[
            (0.40, self.escape_availability),
            (0.40, self.choice_availability),
            (0.20, self.boundary_comfort),
        ])
    }

    /// 重要性（讲义「失望公式」里的「重要性」）。
    ///
    /// 由**这段关系在我生活里占多大位置**推出来：
    /// 前众意义 + 依恋关怀 + 损失成本。
    pub fn importance(&self) -> f64 {
        weighted_mean(&[
            (0.50, self.significance),
            (0.30, self.attachment_care),
            (0.20, self.loss_cost),
        ])
    }

    /// 失望 = **期待 × 重要性 × 负向预测误差**（讲义原式）。
    ///
    /// 三个因子任一为 0 ⇒ 失望为 0（没期待 / 不重要 / 没有负向误差都不构成失望）。
    pub fn disappointment(&self) -> f64 {
        let v = self.expectation * self.importance() * self.negative_prediction_error;
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// 「在意信号」—— 由变量组合算出的**披露依据**（不是结论值）。
    ///
    /// ⛔ 它**不是**「喜欢多少」：它只回答「这些积累够不够让我说出那句话」。
    pub fn affection_signal(&self) -> f64 {
        let v = 0.30 * self.attachment_care
            + 0.22 * self.trust
            + 0.18 * self.reciprocity
            + 0.15 * self.interaction_reward
            + 0.15 * self.significance
            - 0.25 * self.loss_cost
            - 0.20 * self.boundary_damage();
        v.clamp(-1.0, 1.0)
    }

    /// 证据是否足以支撑「喜欢」这个结论。
    pub fn affection_allows_love(&self) -> bool {
        self.affection_signal() >= RELATION_AFFECTION_THRESHOLD
            && self.attachment_care >= RELATION_AFFECTION_MIN_CARE
    }

    /// 当前证据支持的**最高披露深度**。
    ///
    /// 讲义的意识阶梯：
    /// 0 = 还没有可说的对象 · 1 = 已经认得这个人 · 2 = 已经会常想起他 · 3 = 够说出结论。
    pub fn max_depth(&self) -> u8 {
        if self.affection_allows_love() {
            return 3;
        }
        if self.attachment_care >= 0.35 && (self.familiarity >= 0.30 || self.significance >= 0.30) {
            return 2;
        }
        if self.familiarity >= 0.15
            || self.attachment_care >= 0.15
            || self.interaction_reward >= 0.15
            || self.trust >= 0.15
        {
            return 1;
        }
        0
    }

    /// 关系风险倾向（讲义七档 DefenseLevel 的**简化三档**）。
    ///
    /// ⚠️ **封存 ≠ 自我毁灭**：讲义的「意识封存」是**停止交互**，不是删除记忆。
    /// 本方法只**报告倾向**，动作由上层决定。
    pub fn risk(&self) -> NtRelationRisk {
        let control = self.control();

        // 封存：持续高伤害 + 无法逃离/无法阻止 + 边界持续被侵犯 + 控制感接近零。
        // 「普通保护全部失败」由 `harm_streak` 表达：能走到封存档，
        // 说明戒备档已经因为伤害持续而反复触发过。
        if self.harm_streak >= RELATION_SEAL_HARM_STREAK
            && control <= RELATION_SEAL_CONTROL_MAX
            && self.boundary_comfort <= RELATION_SEAL_BOUNDARY_MAX
            && self.loss_cost >= RELATION_SEAL_LOSS_COST_MIN
            && (self.escape_availability <= RELATION_SEAL_EXIT_MAX
                || self.choice_availability <= RELATION_SEAL_EXIT_MAX)
        {
            return NtRelationRisk::Seal;
        }

        // 戒备：伤害在持续，且我并不觉得"我随时能走"。
        if (self.harm_streak >= RELATION_GUARD_HARM_STREAK
            && control < RELATION_GUARD_CONTROL_MAX)
            || (self.harm_streak >= 2 && self.loss_cost >= 0.55)
            || (self.boundary_comfort <= 0.20 && self.boundary_violations >= 2)
        {
            return NtRelationRisk::Guard;
        }

        NtRelationRisk::Normal
    }

    /// 情绪效价（-1..1）。
    pub fn valence(&self) -> f64 {
        let pos = weighted_mean(&[
            (1.0, self.trust),
            (1.0, self.reciprocity),
            (1.0, self.interaction_reward),
            (1.0, self.attachment_care),
            (1.0, self.attractiveness),
            (1.0, self.familiarity),
            (1.0, self.significance),
        ]);
        let neg = weighted_mean(&[
            (1.0, self.loss_cost),
            (1.0, self.boundary_damage()),
        ]);
        (pos - neg).clamp(-1.0, 1.0)
    }

    /// 唤醒度（0..1）—— 这段关系在多大程度上**占着我**。
    pub fn arousal(&self) -> f64 {
        weighted_mean(&[
            (0.30, self.attachment_care),
            (0.25, self.loss_cost),
            (0.15, self.interaction_reward),
            (0.15, self.significance),
            (0.15, 1.0 - self.control()),
        ])
    }

    /// 逐个**显著**维度的解释。
    ///
    /// 「显著」= 这个维度**被经历过**（有变更记录）且值足够高 / 足够低。
    pub fn facets(&self) -> Vec<NtRelationFacet> {
        let mut out: Vec<NtRelationFacet> = Vec::new();
        for variable in NtRelationVariable::ALL {
            let value = variable.get(self);
            let experienced = self.journal.iter().any(|c| c.variable == variable);
            if !experienced {
                continue;
            }
            let notable = value >= RELATION_FACET_HIGH || value <= RELATION_FACET_LOW;
            if !notable {
                continue;
            }
            let reason = self
                .journal
                .iter()
                .rev()
                .find(|c| c.variable == variable)
                .map(|c| c.reason.clone());
            let note = match reason {
                Some(r) => format!("{}；最近一次变化：{}", variable.meaning(), r),
                None => variable.meaning().to_string(),
            };
            out.push(NtRelationFacet {
                name: variable.label().to_string(),
                value,
                note,
            });
        }
        out
    }

    /// 解释这段关系（默认深度 = `RELATION_DEFAULT_DEPTH`）。
    pub fn interpret(&self) -> NtRelationInterpretation {
        self.interpret_at(RELATION_DEFAULT_DEPTH)
    }

    /// **分层披露**的解释。
    ///
    /// `depth` 是「我此刻允许自己说到哪一层」：
    /// - 0：只说事实性描述；
    /// - 1：允许说"我在意"；
    /// - 2：允许说"我总想到他"；
    /// - 3：允许说"我好像喜欢这个人"（**且必须变量组合撑得住**）。
    ///
    /// ⚠️ 实际生效深度 = `min(depth, max_depth())` ——
    /// **证据不够时，说不出来就是说不出来**（不是换个说法绕过去）。
    pub fn interpret_at(&self, depth: u8) -> NtRelationInterpretation {
        let effective = depth.min(self.max_depth());
        NtRelationInterpretation {
            key: self.key.clone(),
            summary: self.build_summary(effective),
            facets: self.facets(),
            valence: self.valence(),
            arousal: self.arousal(),
            control: self.control(),
            disappointment: self.disappointment(),
            risk: self.risk(),
            depth: effective,
        }
    }

    /// 生成总体判断（按生效深度分四种说法）。
    fn build_summary(&self, depth: u8) -> String {
        match depth {
            0 => self.summary_fact(),
            1 => self.summary_notice(),
            2 => self.summary_attachment(),
            _ => self.summary_conclusion(),
        }
    }

    /// depth 0 —— 只说事实。
    fn summary_fact(&self) -> String {
        if self.journal.is_empty() {
            return format!(
                "和「{}」之间才刚刚开始记：现在还没有任何可以拿来判断的相处记录。",
                self.key
            );
        }
        let facts = self.facts_phrase();
        format!(
            "关于「{}」我记着的只是这些事实：{}。事实本身还不构成我的判断。",
            self.key, facts
        )
    }

    /// depth 1 —— 允许说"在意"。
    fn summary_notice(&self) -> String {
        if self.attachment_care >= 0.15 {
            return format!(
                "我开始留意「{}」会不会回消息了——这件事本身已经有点占用我。",
                self.key
            );
        }
        if self.familiarity >= 0.30 || self.trust >= 0.30 {
            return format!(
                "「{}」我已经认得出一些习惯了，但要说多在意，还早。",
                self.key
            );
        }
        format!("「{}」现在对我来说还只是一个刚认识的人。", self.key)
    }

    /// depth 2 —— 允许说"我总想到他"。
    fn summary_attachment(&self) -> String {
        if self.attachment_care >= 0.35 && self.loss_cost >= 0.30 {
            return format!(
                "我最近总是想到「{}」；他不出现的时候，那个位置会空出来。",
                self.key
            );
        }
        if self.attachment_care >= 0.35 {
            return format!("我最近总是想到「{}」。", self.key);
        }
        if self.loss_cost >= 0.40 {
            return format!(
                "我开始在意「{}」会不会离开——这件事我说不清是从什么时候开始的。",
                self.key
            );
        }
        "这段关系比刚开始重了一些，但我暂时说不清是什么在变。".to_string()
    }

    /// depth 3 —— 允许说结论（**且必须有变量撑住**）。
    fn summary_conclusion(&self) -> String {
        if self.affection_allows_love() {
            return format!(
                "我好像喜欢这个人（{}）——这些积累攒到现在，我才把它认出来。",
                self.key
            );
        }
        // 兜底：说不到那个份上就别硬说（这里刻意不用那个词）。
        format!(
            "现在还不到能说出口的时候；这些积累只够说明我开始在意「{}」。",
            self.key
        )
    }

    /// 事实短语（取前三个显著维度）。
    fn facts_phrase(&self) -> String {
        let facets = self.facets();
        if facets.is_empty() {
            return "有过几次来往，但都还不成形".to_string();
        }
        facets
            .iter()
            .take(3)
            .map(|f| format!("{} {:.2}", f.name, f.value))
            .collect::<Vec<String>>()
            .join("、")
    }
}

// ═══════════════════════════════════════════════════════════════
// 事件 → 变量 影响表
// ═══════════════════════════════════════════════════════════════

/// 一次（变量 · 系数 · 原因）的效果定义。
struct NtEffect {
    variable: NtRelationVariable,
    factor: f64,
    reason: &'static str,
}

/// 兑现承诺 ⇒ 信任↑ 预测强度↑ 互惠↑（外加熟悉 / 互动奖励微升）。
const EFFECTS_PROMISED: &[NtEffect] = &[
    NtEffect {
        variable: NtRelationVariable::Trust,
        factor: 0.18,
        reason: "他答应的事做到了",
    },
    NtEffect {
        variable: NtRelationVariable::PredictionStrength,
        factor: 0.15,
        reason: "说出口的事被兑现，以后大概还是能做到",
    },
    NtEffect {
        variable: NtRelationVariable::Reciprocity,
        factor: 0.12,
        reason: "他给出的和他收到的是对等的",
    },
    NtEffect {
        variable: NtRelationVariable::Familiarity,
        factor: 0.04,
        reason: "又知道了他的一点",
    },
    NtEffect {
        variable: NtRelationVariable::InteractionReward,
        factor: 0.06,
        reason: "这次相处是有回报的",
    },
];

/// 失约 ⇒ 信任↓ 预测强度↓ 损失成本↑（外加互惠 / 熟悉回落）。
const EFFECTS_BROKE_PROMISE: &[NtEffect] = &[
    NtEffect {
        variable: NtRelationVariable::Trust,
        factor: -0.22,
        reason: "他答应的事没有做到",
    },
    NtEffect {
        variable: NtRelationVariable::PredictionStrength,
        factor: -0.18,
        reason: "他变得没法预料",
    },
    NtEffect {
        variable: NtRelationVariable::Reciprocity,
        factor: -0.10,
        reason: "我给出的没有被接住",
    },
    NtEffect {
        variable: NtRelationVariable::LossCost,
        factor: 0.20,
        reason: "这次落空要我自己吞下",
    },
    NtEffect {
        variable: NtRelationVariable::Familiarity,
        factor: -0.03,
        reason: "少了一层了解",
    },
    NtEffect {
        variable: NtRelationVariable::AttachmentCare,
        factor: 0.04,
        reason: "被放了鸽子之后还是会在意",
    },
];

/// 有回应 ⇒ 熟悉度↑ 互动奖励↑（外加预测 / 互惠 / 依恋微升）。
const EFFECTS_REPLIED: &[NtEffect] = &[
    NtEffect {
        variable: NtRelationVariable::Familiarity,
        factor: 0.12,
        reason: "他说的话我大部分接得上",
    },
    NtEffect {
        variable: NtRelationVariable::InteractionReward,
        factor: 0.16,
        reason: "这一来一回是有回报的",
    },
    NtEffect {
        variable: NtRelationVariable::PredictionStrength,
        factor: 0.05,
        reason: "有回应，下次大概也会有",
    },
    NtEffect {
        variable: NtRelationVariable::Reciprocity,
        factor: 0.06,
        reason: "我发了，他接了",
    },
    NtEffect {
        variable: NtRelationVariable::AttachmentCare,
        factor: 0.05,
        reason: "被回应这件事本身就让人安心一点",
    },
];

/// 沉默 ⇒ 熟悉度微降 预测强度↓ **依恋关怀↑**（讲义：他不在的时候更想他）。
const EFFECTS_SILENT: &[NtEffect] = &[
    NtEffect {
        variable: NtRelationVariable::Familiarity,
        factor: -0.05,
        reason: "他不说话，我对这段关系就少了一点手感",
    },
    NtEffect {
        variable: NtRelationVariable::PredictionStrength,
        factor: -0.10,
        reason: "沉默里看不出他要做什么",
    },
    NtEffect {
        variable: NtRelationVariable::InteractionReward,
        factor: -0.06,
        reason: "这一次来回是空的",
    },
    NtEffect {
        variable: NtRelationVariable::LossCost,
        factor: 0.08,
        reason: "等不到回应，悬着的地方开始变重",
    },
    NtEffect {
        variable: NtRelationVariable::AttachmentCare,
        factor: SILENT_CARE_GAIN,
        reason: "他不在的时候反而更常想起他",
    },
];

/// 赞美 ⇒ 外貌吸引力↑ 依恋关怀↑（外加互动奖励 / 前众意义微升）。
const EFFECTS_PRAISED: &[NtEffect] = &[
    NtEffect {
        variable: NtRelationVariable::Attractiveness,
        factor: 0.15,
        reason: "被他夸的时候，我会注意到他的样子",
    },
    NtEffect {
        variable: NtRelationVariable::AttachmentCare,
        factor: 0.10,
        reason: "被夸的时候人是暖的",
    },
    NtEffect {
        variable: NtRelationVariable::InteractionReward,
        factor: 0.08,
        reason: "这次相处是舒服的",
    },
    NtEffect {
        variable: NtRelationVariable::Significance,
        factor: 0.05,
        reason: "这段关系在别人面前也看得见",
    },
];

/// 边界被侵犯 ⇒ 边界舒适度↓ 损失成本↑（外加信任 / 互惠 / 互动奖励回落）。
const EFFECTS_DISRESPECTED: &[NtEffect] = &[
    NtEffect {
        variable: NtRelationVariable::BoundaryComfort,
        factor: -0.25,
        reason: "我的边界被越过去了",
    },
    NtEffect {
        variable: NtRelationVariable::LossCost,
        factor: 0.22,
        reason: "这一次我什么都没得到，还要自己消化",
    },
    NtEffect {
        variable: NtRelationVariable::Trust,
        factor: -0.18,
        reason: "越过边界的人，我没法完全相信",
    },
    NtEffect {
        variable: NtRelationVariable::Reciprocity,
        factor: -0.15,
        reason: "我给出的没有被当回事",
    },
    NtEffect {
        variable: NtRelationVariable::InteractionReward,
        factor: -0.12,
        reason: "这次相处只有我在付出",
    },
];

/// 互助 ⇒ 互惠↑ 信任↑ 意义↑（外加互动奖励 / 依恋 / 边界舒适度微升）。
const EFFECTS_HELPED: &[NtEffect] = &[
    NtEffect {
        variable: NtRelationVariable::Reciprocity,
        factor: 0.18,
        reason: "他帮了我，我以后也想帮他",
    },
    NtEffect {
        variable: NtRelationVariable::Trust,
        factor: 0.14,
        reason: "他在我需要的时候出现过",
    },
    NtEffect {
        variable: NtRelationVariable::Significance,
        factor: 0.16,
        reason: "这段关系在别人面前也看得见",
    },
    NtEffect {
        variable: NtRelationVariable::InteractionReward,
        factor: 0.14,
        reason: "互相帮过，相处是有回报的",
    },
    NtEffect {
        variable: NtRelationVariable::AttachmentCare,
        factor: 0.08,
        reason: "被照顾过，我在意他一点",
    },
    NtEffect {
        variable: NtRelationVariable::BoundaryComfort,
        factor: 0.05,
        reason: "在一起的时候是放松的",
    },
];

/// 离开 ⇒ 依恋关怀↑（空缺）显著度↑（外加损失成本↑ 熟悉 / 预测回落）。
const EFFECTS_LEFT: &[NtEffect] = &[
    NtEffect {
        variable: NtRelationVariable::AttachmentCare,
        factor: 0.20,
        reason: "空下来以后，那个位置更明显了",
    },
    NtEffect {
        variable: NtRelationVariable::Significance,
        factor: 0.18,
        reason: "他不在的时候，这段关系在别人面前也看得见",
    },
    NtEffect {
        variable: NtRelationVariable::LossCost,
        factor: 0.25,
        reason: "他走了，要自己承担的那部分变大了",
    },
    NtEffect {
        variable: NtRelationVariable::Familiarity,
        factor: -0.08,
        reason: "日常见不到，手感就淡了",
    },
    NtEffect {
        variable: NtRelationVariable::PredictionStrength,
        factor: -0.12,
        reason: "原来的节奏断了，下次会怎样我猜不准",
    },
];

/// 把一组效果应用到状态上，并记录变更。
fn apply_effects(
    state: &mut NtRelationState,
    effects: &[NtEffect],
    delta: f64,
    event: &NtRelationEvent,
    out: &mut Vec<NtRelationChange>,
) {
    for effect in effects {
        let before = effect.variable.get(state);
        let after = quantize01(before + effect.factor * delta);
        effect.variable.set(state, after);
        let reason = if event.note.trim().is_empty() {
            effect.reason.to_string()
        } else {
            format!("{}（{}）", effect.reason, event.note.trim())
        };
        out.push(NtRelationChange {
            variable: effect.variable,
            before,
            after,
            reason,
        });
    }
}

// ═══════════════════════════════════════════════════════════════
// 解释产出
// ═══════════════════════════════════════════════════════════════

/// 一个显著维度的解释。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtRelationFacet {
    /// 维度中文名。
    pub name: String,
    /// 当前值（0..1）。
    pub value: f64,
    /// 一句话解释（维度含义 + 最近一次变化的原因）。
    pub note: String,
}

/// 风险倾向（讲义七档 DefenseLevel 的**简化三档**）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum NtRelationRisk {
    /// 正常 —— 没有需要保护的迹象。
    #[default]
    Normal,
    /// 戒备 —— 伤害在持续，我并不觉得"我随时能走"。
    Guard,
    /// 封存 —— 持续高伤害 + 无法逃离 / 无法阻止 + 控制感接近零。
    ///
    /// ⚠️ **封存 ≠ 自我毁灭**：讲义语义是**停止交互**，不删记忆。
    Seal,
}

impl NtRelationRisk {
    /// 机器可读名。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Guard => "guard",
            Self::Seal => "seal",
        }
    }

    /// 中文名。
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Guard => "戒备",
            Self::Seal => "封存",
        }
    }

    /// 严重度（0 / 1 / 2）。
    pub fn severity(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::Guard => 1,
            Self::Seal => 2,
        }
    }
}

/// 解释层的产出 —— 底层变量被翻译成的**人类语言**。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtRelationInterpretation {
    /// 关系对象标识。
    pub key: String,
    /// 一句人类可读的总体判断。
    pub summary: String,
    /// 逐个显著维度的解释。
    pub facets: Vec<NtRelationFacet>,
    /// 关系带来的情绪效价（-1..1）。
    pub valence: f64,
    /// 唤醒度（0..1）。
    pub arousal: f64,
    /// 控制感（`perceived_to_control`，0..1）。
    pub control: f64,
    /// 失望 = 期待 × 重要性 × 负向预测误差（0..1）。
    pub disappointment: f64,
    /// 风险倾向。
    pub risk: NtRelationRisk,
    /// **实际生效**的披露深度（可能被证据压低）。
    #[serde(default)]
    pub depth: u8,
}

impl NtRelationInterpretation {
    /// 拼成一段可直接交给大模型的文本（讲义：「解释成人类语言，然后传给大模型」）。
    pub fn to_prompt(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!("【关于「{}」的关系状态】\n", self.key));
        s.push_str(&self.summary);
        s.push('\n');
        if !self.facets.is_empty() {
            s.push_str("我注意到的方面：\n");
            for f in &self.facets {
                s.push_str(&format!("- {} {:.2}：{}\n", f.name, f.value, f.note));
            }
        }
        s.push_str(&format!(
            "情绪效价 {:.2} · 唤醒度 {:.2} · 控制感 {:.2} · 失望 {:.2} · 风险档位「{}」\n",
            self.valence,
            self.arousal,
            self.control,
            self.disappointment,
            self.risk.label()
        ));
        s
    }

    /// 整个解释文本里是否出现了「喜欢」这个词（**分层披露的可测代理**）。
    pub fn mentions_love(&self) -> bool {
        if self.summary.contains("喜欢") {
            return true;
        }
        self.facets
            .iter()
            .any(|f| f.name.contains("喜欢") || f.note.contains("喜欢"))
    }
}

// ═══════════════════════════════════════════════════════════════
// 错误
// ═══════════════════════════════════════════════════════════════

/// 关系模块的错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NtRelationError {
    /// 关系标识为空。
    EmptyKey,
}

impl fmt::Display for NtRelationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyKey => write!(f, "关系标识不能为空"),
        }
    }
}

impl std::error::Error for NtRelationError {}

// ═══════════════════════════════════════════════════════════════
// 测试
// ═══════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    /// 造一段"已经暖起来"的关系（够支撑最深一层的披露）。
    fn warm_state() -> NtRelationState {
        let mut s = NtRelationState::new("他");
        for _ in 0..3 {
            s.update(&NtRelationEvent::new(NtRelationEventKind::Promised));
        }
        for _ in 0..3 {
            s.update(&NtRelationEvent::new(NtRelationEventKind::Replied));
        }
        for _ in 0..2 {
            s.update(&NtRelationEvent::new(NtRelationEventKind::Praised));
        }
        for _ in 0..3 {
            s.update(&NtRelationEvent::new(NtRelationEventKind::Helped));
        }
        s
    }

    #[test]
    fn test_new_relation_all_ten_variables_start_at_zero() {
        let s = NtRelationState::new("陌生人");
        assert_eq!(s.attractiveness, 0.0);
        assert_eq!(s.familiarity, 0.0);
        assert_eq!(s.trust, 0.0);
        assert_eq!(s.reciprocity, 0.0);
        assert_eq!(s.interaction_reward, 0.0);
        assert_eq!(s.prediction_strength, 0.0);
        assert_eq!(s.attachment_care, 0.0);
        assert_eq!(s.significance, 0.0);
        assert_eq!(s.loss_cost, 0.0);
        assert_eq!(s.boundary_comfort, 0.0);
        assert_eq!(s.journal().len(), 0);
    }

    #[test]
    fn test_state_carries_no_conclusion_field() {
        // 类型层面保证的**运行时代理**：序列化后的键里不得出现任何结论项。
        let s = NtRelationState::new("他");
        let v = match serde_json::to_value(&s) {
            Ok(v) => v,
            Err(e) => panic!("序列化失败：{}", e),
        };
        let obj = match v.as_object() {
            Some(o) => o,
            None => panic!("状态应序列化成对象"),
        };
        for (k, _) in obj.iter() {
            let lower = k.to_ascii_lowercase();
            assert!(
                !lower.contains("love") && !lower.contains("affection") && !k.contains("喜欢"),
                "状态里不该有结论字段：{}",
                k
            );
        }
        // 十个变量必须在场（证明「变量齐全」而不是「字段被删了」）。
        for v in NtRelationVariable::ALL {
            assert!(obj.contains_key(v.field_name()), "缺少维度字段：{}", v.field_name());
        }
    }

    #[test]
    fn test_promised_raises_trust_and_prediction_broke_promise_lowers_trust() {
        let mut s = NtRelationState::new("他");
        s.update(&NtRelationEvent::new(NtRelationEventKind::Promised));
        assert!(s.trust > 0.0, "兑现承诺后信任应上升");
        assert!(s.prediction_strength > 0.0, "兑现承诺后预测强度应上升");
        assert!(s.reciprocity > 0.0, "兑现承诺后互惠性应上升");
        let trust_after_promise = s.trust;

        s.update(&NtRelationEvent::new(NtRelationEventKind::BrokePromise));
        assert!(s.trust < trust_after_promise, "失约后信任应下降");
        assert!(s.prediction_strength < 0.15, "失约后预测强度应下降");
        assert!(s.loss_cost > 0.0, "失约后损失成本应上升");
    }

    #[test]
    fn test_silence_lowers_familiarity_but_raises_attachment_care() {
        let mut s = NtRelationState::new("他");
        s.update(&NtRelationEvent::new(NtRelationEventKind::Replied));
        let familiarity_before = s.familiarity;
        let care_before = s.attachment_care;

        s.update(&NtRelationEvent::new(NtRelationEventKind::Silent));
        assert!(
            s.familiarity < familiarity_before,
            "沉默后熟悉度应下降：{} -> {}",
            familiarity_before,
            s.familiarity
        );
        assert!(
            s.attachment_care > care_before,
            "讲义：他不在的时候更想他 ⇒ 依恋关怀应上升：{} -> {}",
            care_before,
            s.attachment_care
        );
    }

    #[test]
    fn test_interpret_summary_is_nonempty_chinese_and_changes_with_state() {
        let mut s = NtRelationState::new("他");
        let empty = s.interpret();
        assert!(!empty.summary.is_empty(), "summary 不应为空");
        assert!(empty.summary.chars().any(|c| c as u32 > 0x4E00), "summary 应为中文");

        for _ in 0..3 {
            s.update(&NtRelationEvent::new(NtRelationEventKind::Promised));
        }
        let after_trust = s.interpret();
        assert!(!after_trust.summary.is_empty());

        for _ in 0..3 {
            s.update(&NtRelationEvent::new(NtRelationEventKind::BrokePromise));
        }
        let after_betrayal = s.interpret();
        assert_ne!(
            after_trust.summary, after_betrayal.summary,
            "变量变了，说出来的话必须跟着变"
        );
    }

    #[test]
    fn test_layered_disclosure_hides_love_until_deep_depth() {
        let s = warm_state();
        assert_eq!(s.max_depth(), 3, "暖起来的关系应支撑到最深一层");

        for depth in 0..3u8 {
            let it = s.interpret_at(depth);
            assert!(
                !it.mentions_love(),
                "depth {} 不该说出结论：{}",
                depth,
                it.summary
            );
            assert_eq!(it.depth, depth, "证据充分时，生效深度应等于请求深度");
        }

        let deep = s.interpret_at(3);
        assert!(
            deep.mentions_love(),
            "depth 3 且证据撑得住时应当说出口：{}",
            deep.summary
        );
        assert_eq!(deep.depth, 3);
    }

    #[test]
    fn test_evidence_compresses_requested_depth() {
        // 证据不足时，**请求多深都只能说到证据支持的那一层**
        // （⛔ 不是「换个说法把结论绕过去」）。
        let mut s = NtRelationState::new("他");
        s.update(&NtRelationEvent::new(NtRelationEventKind::Replied));
        assert!(s.max_depth() < 3, "证据不足时不应支持到最深一层");

        for depth in 0..=3u8 {
            let it = s.interpret_at(depth);
            assert!(
                it.depth <= s.max_depth(),
                "生效深度不得越过证据上限：请求 {} ⇒ 生效 {}，证据上限 {}",
                depth,
                it.depth,
                s.max_depth()
            );
            assert!(!it.mentions_love(), "证据不足时不该说出结论");
        }

        // 深度 3 的措辞也必须被"证据不足"挡下（不能只靠生效深度压住）。
        let forced = s.interpret_at(3);
        assert_ne!(
            forced.summary,
            "我好像喜欢这个人（他）——这些积累攒到现在，我才把它认出来。",
            "证据不足时不应走到结论句"
        );
    }

    #[test]
    fn test_weak_state_cannot_reach_love_conclusion_at_any_depth() {
        let mut s = NtRelationState::new("他");
        s.update(&NtRelationEvent::new(NtRelationEventKind::Replied));
        assert!(s.max_depth() <= 1, "证据不足时深度应被压住");
        for depth in 0..=3u8 {
            let it = s.interpret_at(depth);
            assert!(!it.mentions_love(), "证据不足时不该说出结论");
        }
    }

    #[test]
    fn test_all_variables_clamped_to_unit_interval() {
        let mut s = NtRelationState::new("他");
        for _ in 0..50 {
            s.update(&NtRelationEvent::new(NtRelationEventKind::Promised));
            s.update(&NtRelationEvent::new(NtRelationEventKind::Helped));
        }
        for v in NtRelationVariable::ALL {
            let value = v.get(&s);
            assert!(
                (0.0..=1.0).contains(&value),
                "{} 越界：{}",
                v.label(),
                value
            );
        }
        assert_eq!(s.trust, 1.0, "信任应被夹在 1.0");

        for _ in 0..50 {
            s.update(&NtRelationEvent::new(NtRelationEventKind::BrokePromise));
        }
        assert_eq!(s.trust, 0.0, "信任应被夹在 0.0");

        // 直接写入也必须夹紧。
        s.set(NtRelationVariable::Significance, 12.0);
        assert_eq!(s.significance, 1.0);
        s.set(NtRelationVariable::LossCost, -3.0);
        assert_eq!(s.loss_cost, 0.0);
        s.set_escape_availability(9.0);
        assert_eq!(s.escape_availability, 1.0);
    }

    #[test]
    fn test_disappointment_formula_grows_with_broken_promises_and_is_zero_without() {
        let mut s = NtRelationState::new("他");
        // 先把关系养起来（期待 / 重要性才有值）。
        for _ in 0..2 {
            s.update(&NtRelationEvent::new(NtRelationEventKind::Promised));
            s.update(&NtRelationEvent::new(NtRelationEventKind::Replied));
            s.update(&NtRelationEvent::new(NtRelationEventKind::Helped));
        }
        assert_eq!(
            s.disappointment(),
            0.0,
            "没有失约 ⇒ 负向预测误差为 0 ⇒ 失望为 0"
        );

        let mut prev = 0.0;
        for i in 1..=3 {
            s.update(&NtRelationEvent::new(NtRelationEventKind::BrokePromise));
            let d = s.disappointment();
            assert!(d > prev, "第 {} 次失约后失望应上升：{} -> {}", i, prev, d);
            prev = d;
        }
        // 公式核对：失望 = 期待 × 重要性 × 负向预测误差。
        let expect = s.expectation * s.importance() * s.negative_prediction_error;
        assert!((s.disappointment() - expect).abs() < 1e-9);
    }

    #[test]
    fn test_control_drops_when_exit_options_and_boundary_are_damaged() {
        let mut s = NtRelationState::new("他");
        let base = s.control();
        assert!(base > 0.7, "默认应当是「我随时可以离开」：{}", base);

        s.set_escape_availability(0.1);
        s.set_choice_availability(0.1);
        s.set(NtRelationVariable::BoundaryComfort, 0.1);
        let damaged = s.control();
        assert!(
            damaged < 0.25,
            "无法逃离 + 无法选择 + 边界受损 ⇒ 控制感应明显下降：{}",
            damaged
        );
        assert!(damaged < base * 0.4);
    }

    #[test]
    fn test_serde_roundtrip_is_equivalent() {
        let mut s = warm_state();
        s.update(&NtRelationEvent::with_note(
            NtRelationEventKind::Silent,
            "两天没回",
        ));
        s.update(&NtRelationEvent::new(NtRelationEventKind::BrokePromise));

        let json = match serde_json::to_string(&s) {
            Ok(j) => j,
            Err(e) => panic!("序列化失败：{}", e),
        };
        let back: NtRelationState = match serde_json::from_str(&json) {
            Ok(b) => b,
            Err(e) => panic!("反序列化失败：{}", e),
        };
        assert_eq!(s, back, "serde 往返应当完全等价");
    }

    #[test]
    fn test_legacy_snapshot_without_new_fields_still_parses() {
        // 只有关键字段的老快照 ⇒ 新字段全部走 default，不得整盘解析失败。
        let json = r#"{"key":"他","trust":0.5,"familiarity":0.2}"#;
        let s: NtRelationState = match serde_json::from_str(json) {
            Ok(v) => v,
            Err(e) => panic!("老快照解析失败：{}", e),
        };
        assert_eq!(s.key, "他");
        assert_eq!(s.trust, 0.5);
        assert_eq!(s.escape_availability, 1.0, "缺省应当是「我可以离开」");
        assert_eq!(s.choice_availability, 1.0);
        assert!(s.journal().is_empty());
    }

    #[test]
    fn test_event_updates_multiple_variables_with_explainable_reasons() {
        let mut s = NtRelationState::new("他");
        let changes = s.update(&NtRelationEvent::new(NtRelationEventKind::Promised));
        assert!(changes.len() >= 3, "一个事件应影响多个变量");
        for c in &changes {
            assert!(!c.reason.is_empty(), "每个变量变化都要有原因");
        }
        assert_eq!(s.journal().len(), changes.len());
        // 日志里能查到"信任为什么变"。
        let trust_change = s
            .journal()
            .iter()
            .find(|c| c.variable == NtRelationVariable::Trust);
        assert!(trust_change.is_some(), "日志里应有信任的变更记录");
        assert!(trust_change.map(|c| c.before < c.after).unwrap_or(false));
    }

    #[test]
    fn test_facets_explain_the_most_recent_change() {
        let mut s = NtRelationState::new("他");
        s.update(&NtRelationEvent::with_note(
            NtRelationEventKind::Helped,
            "我发烧那天他来了",
        ));
        let facets = s.facets();
        assert!(!facets.is_empty(), "经历过明显变化后应有维度解释");
        let reciprocity = facets.iter().find(|f| f.name == "互惠性");
        assert!(reciprocity.is_some(), "互惠性应进入显著维度");
        if let Some(r) = reciprocity {
            assert!(
                r.note.contains("我发烧那天他来了"),
                "维度解释要带上原因：{}",
                r.note
            );
        }
    }

    #[test]
    fn test_left_raises_attachment_care_and_significance() {
        let mut s = NtRelationState::new("他");
        s.update(&NtRelationEvent::new(NtRelationEventKind::Replied));
        let care = s.attachment_care;
        let sig = s.significance;
        s.update(&NtRelationEvent::new(NtRelationEventKind::Left));
        assert!(s.attachment_care > care, "离开后空缺应让依恋关怀上升");
        assert!(s.significance > sig, "离开后这段关系的位置应更显眼");
    }

    #[test]
    fn test_risk_escalates_from_normal_to_guard_to_seal() {
        let mut s = NtRelationState::new("他");
        assert_eq!(s.risk(), NtRelationRisk::Normal);

        for _ in 0..3 {
            s.update(&NtRelationEvent::new(NtRelationEventKind::Disrespected));
        }
        assert_eq!(s.risk(), NtRelationRisk::Guard, "连续侵犯边界应进入戒备");

        for _ in 0..2 {
            s.update(&NtRelationEvent::new(NtRelationEventKind::Disrespected));
        }
        assert_eq!(
            s.risk(),
            NtRelationRisk::Seal,
            "持续高伤害 + 无法逃离 + 控制感接近零 ⇒ 允许进入封存档"
        );
        // 封存 ≠ 自我毁灭：记忆与变量都还在。
        assert_eq!(s.boundary_violations, 5);
        assert!(!s.journal().is_empty(), "封存不等于删除记忆");
    }

    #[test]
    fn test_harm_streak_resets_on_repair() {
        let mut s = NtRelationState::new("他");
        s.update(&NtRelationEvent::new(NtRelationEventKind::Disrespected));
        s.update(&NtRelationEvent::new(NtRelationEventKind::Disrespected));
        assert_eq!(s.harm_streak, 2);
        s.update(&NtRelationEvent::new(NtRelationEventKind::Helped));
        assert_eq!(s.harm_streak, 0, "善意事件应修复连续伤害计数");
        assert_eq!(s.boundary_violations, 2, "累计次数不因修复而清零");
    }

    #[test]
    fn test_empty_key_is_rejected() {
        match NtRelationState::try_new("   ") {
            Err(e) => assert_eq!(e, NtRelationError::EmptyKey, "错误类型不对"),
            Ok(_) => panic!("空标识应当被拒绝"),
        }
        assert!(NtRelationState::try_new("他").is_ok());
    }

    #[test]
    fn test_interpretation_prompt_contains_summary_and_facets() {
        let s = warm_state();
        let it = s.interpret_at(2);
        let prompt = it.to_prompt();
        assert!(prompt.contains(&it.summary));
        assert!(prompt.contains("控制感"));
        for f in &it.facets {
            assert!(prompt.contains(&f.name), "prompt 里应包含维度：{}", f.name);
        }
    }

    #[test]
    fn test_event_delta_scales_effects() {
        let mut small = NtRelationState::new("他");
        small.update(&NtRelationEvent::with_delta(NtRelationEventKind::Promised, 1.0));
        let mut big = NtRelationState::new("他");
        big.update(&NtRelationEvent::with_delta(NtRelationEventKind::Promised, 3.0));
        assert!(big.trust > small.trust, "强度更大的事件影响应更大");

        // 非法 delta（非有限）不得让状态变成 NaN。
        let mut bad = NtRelationState::new("他");
        bad.update(&NtRelationEvent::with_delta(
            NtRelationEventKind::Promised,
            f64::NAN,
        ));
        assert!(bad.trust.is_finite());
    }
}
