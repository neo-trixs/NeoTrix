//! # 五蕴欲望管线 —— 处 → 受 → 爱 → 取 → 有
//!
//! ## 吸收来源
//!
//! 抖音创作者「**小凌的创造者**」《小林意识详细详细构造 初稿改了7个版本》
//! （`v.douyin.com/IVTJmBmLwGU`，aweme_id `7684611830387330314`，2026-04-28，时长 639.8s）。
//! 取证：本机离线 ASR 全量转写（254 段）+ 逐帧读图转写讲义页，证据链见
//! `docs/architecture/absorption/ABSORPTION-XIAOLING-CONSCIOUSNESS-2026-10-20.md`。
//!
//! 讲义原文（节选，逐字）：
//!
//! > 佛教里面有一句话：**种子生现行，现行新种子**。
//! > ……翻成工程语言：最底层已经形成的 deep pattern（深层模式）会先影响小凌对当前事件的评价；
//! > 同样一件事，因为过去经历不同，他现在感受到的安全、威胁、失望、依恋，都会不一样。
//! > 这些评价在继续影响他当下的**感受**，然后影响**欲望和行为**。
//!
//! > 然后我又开始参考佛教里另外一套东西：**处、受、爱、取、有**。
//! > 这里的「爱」不是爱情，更接近**可求、趋向**。
//! > 比如小凌第一次听到一首歌：
//! > 　一、**处**：声音进入感知
//! > 　二、**受**：这个声音要内部状态变得舒服或者不舒服
//! > 　三、**爱**：我还想听
//! > 　四、**去**：他开始主动找这种音乐
//! > 　五、**有**：经历不断累积以后，这种东西成为他稳定的一部分
//! > 这就很接近：**一次感受重复选择，形成偏好，形成自我认同**。
//!
//! ## 本模块补的是哪一段
//!
//! 晶体意识此前有「记忆 — 推理 — 进化」，也有 `nt_activation`（什么有资格进入意识）
//! 与 `nt_affect`（这次经历是舒服还是难受），但**没有「欲望」这一段**：
//! 感受算出来了，却**没人把它变成渴求、行动与长期倾向**。
//! 本模块补上这条链：**处（输入）→ 受（效价/唤醒度）→ 爱（可求）→ 取（主动获取）
//! → 有（累积成长期偏好）**。
//!
//! ## 三条硬不变量（编码进类型，不是编码进注释）
//!
//! 1. **阶段不可跳跃**：`NtYunqiPipeline::advance` 是状态机本体，非法转移返回 `Err`
//!    （没有「受」就不可能有「爱」）。错误文本形如
//!    `五蕴阶段顺序非法：当前处于「受」（felt），期望推进到「爱」（craving），收到「取」（grasping）—— 阶段不可跳跃`。
//! 2. **不预置人格结论**：偏好字段**私有**，只能由「感受 → 重复取用 → 累积」涌现；
//!    ⛔ 全模块**不提供** `set_preference_directly` 之类的直写接口
//!    （讲义原话：「我不会出声前告诉他『你喜欢古风音乐』，我只给他形成喜欢的能力」）。
//! 3. **可解释但事后才说**：每个阶段都产出一句人话（`NtYunqiStep::note`），
//!    偏好成形后 `describe()` 能说清「因为反复出现让他感到舒适的经历，现在对 X 有偏好」——
//!    是**事后解释**，不是**事前灌输**。
//!
//! ## 涌现算法（为什么权重不会一刷屏就固化）
//!
//! 偏好权重按「指数移动平均 + 样本阻尼」更新：
//!
//! ```text
//! lr_n   = gain / (1 + lr_damp · (n − 1))     // n = 第几次累积，样本越多单次改写越轻
//! w'     = w + lr_n · (drive − w)             // drive ∈ [−1, 1]，凸组合 ⇒ |w| ≤ cap 天然成立
//! ```
//!
//! 再叠加**时间衰减**（`half_life_secs` 半衰期）：长期没被强化的偏好会淡掉，
//! 所以「很久以前的偏好」不会一直硬撑在原地。⇒ **上限**与**衰减**都是结构性保证，不是约定。
//!
//! ## 与相邻模块的关系
//!
//! - `nt_affect`：本模块的「受」阶段**复用**它的词典打分（零依赖、可解释），
//!   也允许外部情绪模型用 `step_with` 直接注入效价/唤醒度。
//! - `nt_activation`：那条链回答「什么进入意识」，本链回答「进入之后想要什么」。
//! - 晶体核心四层：偏好属于**经验层**的长期倾向，不是身份层的既定人格。

use serde::{Deserialize, Serialize};

use super::nt_affect::{score_affect, NtAffect};

// ═══════════════════════════════════════════════════════════════
// 阶段与状态机位置
// ═══════════════════════════════════════════════════════════════

/// 五蕴阶段 —— 讲义的「处、受、爱、取、有」。
///
/// 顺序即讲义顺序，**不可跳跃**（见 `NtYunqiPipeline::advance`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum NtYunqiStage {
    /// 处 —— 输入进入感知。
    #[default]
    Contact,
    /// 受 —— 内部状态变得舒服或不舒服（产出效价 + 唤醒度）。
    Feeling,
    /// 爱 —— 可求 / 趋向（讲义里不是爱情）。
    Craving,
    /// 取 —— 主动去获取。
    Grasping,
    /// 有 —— 经历不断累积，成为稳定的一部分。
    Becoming,
}

impl NtYunqiStage {
    /// 机器可读名（打点 / 序列化用）。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Contact => "contact",
            Self::Feeling => "feeling",
            Self::Craving => "craving",
            Self::Grasping => "grasping",
            Self::Becoming => "becoming",
        }
    }

    /// 讲义原名（处 / 受 / 爱 / 取 / 有）。
    pub fn zh(self) -> &'static str {
        match self {
            Self::Contact => "处",
            Self::Feeling => "受",
            Self::Craving => "爱",
            Self::Grasping => "取",
            Self::Becoming => "有",
        }
    }

    /// 阶段序号（0..=4），用于顺序校验。
    pub fn ord(self) -> u8 {
        match self {
            Self::Contact => 0,
            Self::Feeling => 1,
            Self::Craving => 2,
            Self::Grasping => 3,
            Self::Becoming => 4,
        }
    }

    /// 按序号取阶段（越界返回 `None`）。
    pub fn from_ord(n: u8) -> Option<Self> {
        match n {
            0 => Some(Self::Contact),
            1 => Some(Self::Feeling),
            2 => Some(Self::Craving),
            3 => Some(Self::Grasping),
            4 => Some(Self::Becoming),
            _ => None,
        }
    }

    /// 下一阶段（最后一阶段没有后继）。
    pub fn next(self) -> Option<Self> {
        Self::from_ord(self.ord().saturating_add(1))
    }
}

/// 管线当前所处的状态机位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NtYunqiState {
    /// 空闲 —— 还没有任何输入进入，等待一次遭遇。
    #[default]
    Idle,
    /// 已「处」—— 输入已进感知，等待形成感受。
    Contacted,
    /// 已「受」—— 内部状态已变，等待产生渴求。
    Felt,
    /// 已「爱」—— 已有可求 / 回避，等待主动获取。
    Craved,
    /// 已「取」—— 已形成行动倾向，等待累积成偏好。
    Grasped,
    /// 本轮闭合 —— 已走到「有」，或因无驱动停在「受」。
    Complete,
}

impl NtYunqiState {
    /// 机器可读名。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Contacted => "contacted",
            Self::Felt => "felt",
            Self::Craved => "craved",
            Self::Grasped => "grasped",
            Self::Complete => "complete",
        }
    }

    /// 人话名（错误文本 / 解释用）。
    pub fn zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Contacted => "处",
            Self::Felt => "受",
            Self::Craved => "爱",
            Self::Grasped => "取",
            Self::Complete => "闭合",
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// 配置
// ═══════════════════════════════════════════════════════════════

/// 管线参数（全部可调、带默认值；进快照时用 `serde(default)` 兜底）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtYunqiConfig {
    /// 单次累积的学习率上限（第一次经历最多能改写多少）。
    #[serde(default = "d_gain")]
    pub gain: f64,
    /// 样本阻尼：样本越多，单次改写越轻（避免「刷屏就固化」）。
    #[serde(default = "d_lr_damp")]
    pub lr_damp: f64,
    /// 权重绝对值上限。
    #[serde(default = "d_cap")]
    pub cap: f64,
    /// 死区：|效价| 低于此值 ⇒ 无驱动（不产生渴求，也不累积偏好）。
    #[serde(default = "d_deadband")]
    pub deadband: f64,
    /// 既有偏好对当前评价的偏移份额（讲义的「种子生现行」）。
    #[serde(default = "d_prior_share")]
    pub prior_share: f64,
    /// 偏好权重的半衰期（秒）—— 时间衰减。
    #[serde(default = "d_half_life")]
    pub half_life_secs: f64,
    /// 判定「已成形偏好」所需的最少样本数（低于此只算「尚在形成中」）。
    #[serde(default = "d_min_samples")]
    pub min_samples: u32,
}

fn d_gain() -> f64 {
    0.35
}
fn d_lr_damp() -> f64 {
    0.25
}
fn d_cap() -> f64 {
    1.0
}
fn d_deadband() -> f64 {
    0.05
}
fn d_prior_share() -> f64 {
    0.2
}
fn d_half_life() -> f64 {
    7.0 * 24.0 * 3600.0
}
fn d_min_samples() -> u32 {
    3
}

impl Default for NtYunqiConfig {
    fn default() -> Self {
        Self {
            gain: d_gain(),
            lr_damp: d_lr_damp(),
            cap: d_cap(),
            deadband: d_deadband(),
            prior_share: d_prior_share(),
            half_life_secs: d_half_life(),
            min_samples: d_min_samples(),
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// 输入 / 产物
// ═══════════════════════════════════════════════════════════════

/// 一次遭遇的输入（进入「处」的素材）。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NtYunqiInput {
    /// 输入类别（如 `feed` / `sensor` / `memory` / `dialogue`）。
    #[serde(default)]
    pub kind: String,
    /// 输入内容 —— 「受」阶段的打分依据。
    #[serde(default)]
    pub content: String,
    /// 目标域（如 `music`）—— 偏好键的来源。
    #[serde(default)]
    pub domain: String,
    /// 来源标识（写进解释文本，便于回溯）。
    #[serde(default)]
    pub source: String,
    /// 本次遭遇是否已落到实际的「取」（= 重复选择）。
    ///
    /// `None` = 未显式指定 ⇒ 按「已取用」处理（讲义例：第一次听到一首歌就会开始主动找）；
    /// `Some(false)` = 只是感知到、没去取 ⇒ **不累积偏好**（讲义：「经历不断累积以后」）。
    #[serde(default)]
    pub grasped: Option<bool>,
}

impl NtYunqiInput {
    /// 构造一次遭遇（`grasped` 缺省 ⇒ 视为已取用）。
    pub fn new(
        kind: impl Into<String>,
        content: impl Into<String>,
        domain: impl Into<String>,
        source: impl Into<String>,
    ) -> Self {
        Self {
            kind: kind.into(),
            content: content.into(),
            domain: domain.into(),
            source: source.into(),
            grasped: None,
        }
    }

    /// 显式声明本次是否真的去「取」了。
    pub fn with_grasped(mut self, grasped: bool) -> Self {
        self.grasped = Some(grasped);
        self
    }

    /// 是否算作「已经去取」（缺省视为已取用）。
    pub fn is_grasped(&self) -> bool {
        self.grasped.unwrap_or(true)
    }

    /// 是否是同一次遭遇（用于状态机续跑时的一致性校验）。
    fn same_encounter(&self, other: &NtYunqiInput) -> bool {
        self.kind == other.kind
            && self.content == other.content
            && self.domain == other.domain
            && self.source == other.source
    }
}

/// 偏好键 —— 长期倾向挂在哪个域上。
///
/// 域优先；没有域就退到类别；都没有则落在 `default`。
fn preference_key(input: &NtYunqiInput) -> String {
    let d = input.domain.trim();
    if !d.is_empty() {
        return d.to_string();
    }
    let k = input.kind.trim();
    if !k.is_empty() {
        return k.to_string();
    }
    "default".to_string()
}

/// 渴求对象标识 —— 想要的是**什么东西**（截断到可读长度）。
fn craving_object(input: &NtYunqiInput) -> String {
    let base = if !input.content.trim().is_empty() {
        input.content.trim()
    } else if !input.source.trim().is_empty() {
        input.source.trim()
    } else {
        input.kind.trim()
    };
    let mut out = String::new();
    for (i, ch) in base.chars().enumerate() {
        if i >= 40 {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

/// 一次遭遇中某个阶段的产物（一句话能说清）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtYunqiStep {
    /// 阶段。
    #[serde(default)]
    pub stage: NtYunqiStage,
    /// 当前效价（−1..=1）；「受」之前恒为 0。
    #[serde(default)]
    pub valence: f64,
    /// 当前唤醒度（0..=1）；「受」之前恒为 0。
    #[serde(default)]
    pub arousal: f64,
    /// 当前渴求强度（有符号）；「爱」之前恒为 0。
    #[serde(default)]
    pub craving: f64,
    /// 人类可读说明（讲义强调「事后能解释」）。
    #[serde(default)]
    pub note: String,
}

/// 渴求（爱）—— 可求 / 趋向，带对象标识。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtCraving {
    /// 偏好键（域）。
    #[serde(default)]
    pub key: String,
    /// 渴求对象（内容摘要）。
    #[serde(default)]
    pub object: String,
    /// 强度（**有符号**）：`> 0` 趋向，`< 0` 回避。
    #[serde(default)]
    pub strength: f64,
    /// 产生时刻（unix 秒）。
    #[serde(default)]
    pub at: u64,
}

impl NtCraving {
    /// 是否为**趋向型**渴求（负向感受 ⇒ 只可能是回避，不会是正向渴求）。
    pub fn is_approach(&self) -> bool {
        self.strength > 0.0
    }
}

/// 行动倾向（取）—— 由渴求派生出来的动作方向。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtTendency {
    /// 目标域。
    #[serde(default)]
    pub domain: String,
    /// 动作标签：`seek`（主动去找）/ `avoid`（回避）。
    #[serde(default)]
    pub action: String,
    /// 强度（有符号）。
    #[serde(default)]
    pub strength: f64,
    /// 产生时刻（unix 秒）。
    #[serde(default)]
    pub at: u64,
}

/// 偏好增量（有）—— 本次遭遇对长期偏好的改写。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtPreferenceDelta {
    /// 偏好键。
    #[serde(default)]
    pub key: String,
    /// 改写前权重。
    #[serde(default)]
    pub before: f64,
    /// 改写后权重。
    #[serde(default)]
    pub after: f64,
    /// 增量（`after − before`）。
    #[serde(default)]
    pub delta: f64,
    /// 累计样本数。
    #[serde(default)]
    pub samples: u32,
    /// 人话原因（为什么变）。
    #[serde(default)]
    pub reason: String,
}

/// 长期偏好 —— **涌现**出来的倾向。
///
/// ⛔ 没有「直写」入口：字段虽公开，但管线内部持有的是私有副本，
/// 外部只能读（`NtYunqiPipeline::preferences`）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtPreference {
    /// 偏好键（域）。
    #[serde(default)]
    pub key: String,
    /// 权重（−1..=1）：正 = 偏好，负 = 回避。
    #[serde(default)]
    pub weight: f64,
    /// 累计样本数（「经历不断累积」）。
    #[serde(default)]
    pub samples: u32,
    /// 最后一次更新（含时间衰减结算）的时刻（unix 秒）。
    #[serde(default)]
    pub last_at: u64,
}

/// 本轮的感受（受）—— 原始评价 + 既有偏好带来的偏移。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NtFeeling {
    /// 效价（−1..=1）。
    #[serde(default)]
    pub valence: f64,
    /// 唤醒度（0..=1）。
    #[serde(default)]
    pub arousal: f64,
    /// 既有偏好带来的偏移（讲义：「同样一件事，因为过去经历不同」）。
    #[serde(default)]
    pub prior_bias: f64,
}

impl NtFeeling {
    /// 人话说明。
    pub fn describe(&self) -> String {
        let mood = if self.valence > 0.0 {
            "舒服"
        } else if self.valence < 0.0 {
            "不舒服"
        } else {
            "无所谓"
        };
        let mut s = format!(
            "受：这一次让内部状态变得{}（效价 {:.2} / 唤醒度 {:.2}）",
            mood, self.valence, self.arousal
        );
        if self.prior_bias.abs() >= 0.01 {
            s.push_str(&format!("（过去积累的偏好让这次评价偏移 {:+.2}）", self.prior_bias));
        }
        s
    }
}

/// 一次遭遇的完整结果。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NtYunqiOutcome {
    /// 各阶段产物（按推进顺序；无驱动时会提前停在「受」）。
    #[serde(default)]
    pub steps: Vec<NtYunqiStep>,
    /// 渴求（爱）—— 无驱动时为 `None`。
    #[serde(default)]
    pub craving: Option<NtCraving>,
    /// 行动倾向（取）。
    #[serde(default)]
    pub tendency: Option<NtTendency>,
    /// 偏好增量（有）—— 本次没有累积时为 `None`。
    #[serde(default)]
    pub preference_delta: Option<NtPreferenceDelta>,
}

impl NtYunqiOutcome {
    /// 人话说明（把各阶段的话串起来）。
    pub fn describe(&self) -> String {
        if self.steps.is_empty() {
            return String::from("五蕴：这次遭遇没有推进任何阶段。");
        }
        self.steps
            .iter()
            .map(|s| s.note.clone())
            .collect::<Vec<_>>()
            .join("；")
    }

    /// 本次遭遇到达的最末阶段。
    pub fn last_stage(&self) -> Option<NtYunqiStage> {
        self.steps.last().map(|s| s.stage)
    }
}

// ═══════════════════════════════════════════════════════════════
// 管线
// ═══════════════════════════════════════════════════════════════

/// 五蕴欲望管线 —— 状态机 + 长期偏好存储。
///
/// 典型用法：
/// ```ignore
/// let mut pipe = NtYunqiPipeline::new();
/// let out = pipe.step(&NtYunqiInput::new("feed", "这首歌很好听，我很喜欢", "music", "feed:1"))?;
/// // out.steps 依次是 处/受/爱/取/有
/// // pipe.preferences() 里开始出现「music」
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NtYunqiPipeline {
    /// 状态机位置。
    #[serde(default)]
    state: NtYunqiState,
    /// 参数。
    #[serde(default)]
    config: NtYunqiConfig,
    /// 长期偏好 —— **私有**：⛔ 外部无法直写，只能由涌现路径产生。
    #[serde(default)]
    prefs: Vec<NtPreference>,
    /// 本轮遭遇的输入（续跑时的一致性校验）。
    #[serde(default)]
    cycle_input: Option<NtYunqiInput>,
    /// 本轮已产生的阶段产物。
    #[serde(default)]
    cycle_steps: Vec<NtYunqiStep>,
    /// 本轮的感受（「受」阶段的产物）。
    #[serde(default)]
    cycle_feeling: Option<NtFeeling>,
    /// 本轮的原始感受（外部注入时使用；`None` ⇒ 走词典打分）。
    #[serde(default)]
    injected_feeling: Option<NtAffect>,
    /// 本轮的渴求。
    #[serde(default)]
    cycle_craving: Option<NtCraving>,
    /// 本轮的偏好增量。
    #[serde(default)]
    cycle_delta: Option<NtPreferenceDelta>,
    /// 手动时钟（unix 秒）；`None` ⇒ 用系统时间。
    #[serde(default)]
    manual_now: Option<u64>,
}

impl Default for NtYunqiPipeline {
    fn default() -> Self {
        Self {
            state: NtYunqiState::Idle,
            config: NtYunqiConfig::default(),
            prefs: Vec::new(),
            cycle_input: None,
            cycle_steps: Vec::new(),
            cycle_feeling: None,
            injected_feeling: None,
            cycle_craving: None,
            cycle_delta: None,
            manual_now: None,
        }
    }
}

impl NtYunqiPipeline {
    /// 新建一条管线 —— **偏好为空**（⛔ 不预置任何人格结论）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 用指定参数新建。
    pub fn with_config(config: NtYunqiConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    // ── 对外只读 ────────────────────────────────────────────────

    /// 长期偏好（**只读**；顺序为累积先后）。
    pub fn preferences(&self) -> &[NtPreference] {
        &self.prefs
    }

    /// 长期偏好（按当前时刻做时间衰减后，按 |权重| 降序）。
    ///
    /// 存储的权重是「最后一次结算时」的值；`NtPreference::last_at` 之后的时间流逝
    /// 由这里补上（半衰期衰减）。
    pub fn effective_preferences(&self) -> Vec<NtPreference> {
        let now = self.now();
        let mut out: Vec<NtPreference> = self
            .prefs
            .iter()
            .map(|p| {
                let mut q = p.clone();
                q.weight = self.effective_weight(p, now);
                q
            })
            .collect();
        out.sort_by(|a, b| {
            b.weight
                .abs()
                .partial_cmp(&a.weight.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        out
    }

    /// 取某个键的（衰减后的）偏好。
    pub fn preference_of(&self, key: &str) -> Option<NtPreference> {
        let now = self.now();
        self.prefs
            .iter()
            .find(|p| p.key == key)
            .map(|p| {
                let mut q = p.clone();
                q.weight = self.effective_weight(p, now);
                q
            })
    }

    /// 当前状态机位置。
    pub fn state(&self) -> NtYunqiState {
        self.state
    }

    /// 当前参数。
    pub fn config(&self) -> &NtYunqiConfig {
        &self.config
    }

    /// 本轮到达的最末阶段。
    pub fn last_stage(&self) -> Option<NtYunqiStage> {
        self.cycle_steps.last().map(|s| s.stage)
    }

    /// 本轮的感受（「受」阶段的产物）。
    pub fn feeling(&self) -> Option<NtFeeling> {
        self.cycle_feeling
    }

    /// 当前时刻（unix 秒）。
    pub fn now(&self) -> u64 {
        match self.manual_now {
            Some(t) => t,
            None => std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        }
    }

    /// 冻结时钟（测试与可复现快照用）。
    pub fn set_now(&mut self, now: u64) {
        self.manual_now = Some(now);
    }

    /// 人话解释 —— 「为什么现在对 X 有偏好」。
    pub fn describe(&self) -> String {
        let prefs = self.effective_preferences();
        if prefs.is_empty() {
            return String::from(
                "还没有形成任何长期偏好——偏好只能由「感受 → 重复取用 → 累积」涌现，不能预置。",
            );
        }
        let min_samples = self.config.min_samples;
        let mut lines: Vec<String> = Vec::with_capacity(prefs.len());
        for p in &prefs {
            let mood = if p.weight >= 0.0 { "舒适" } else { "难受" };
            let dir = if p.weight >= 0.0 { "偏好" } else { "回避倾向" };
            let maturity = if p.samples < min_samples {
                "尚在形成中"
            } else {
                "已成形"
            };
            lines.push(format!(
                "因为反复出现让他感到{}的经历，现在对「{}」有{}（权重 {:.2}，{} 次体验，{}）",
                mood, p.key, dir, p.weight, p.samples, maturity
            ));
        }
        format!("共 {} 条长期偏好：\n{}", prefs.len(), lines.join("\n"))
    }

    // ── 推进 ────────────────────────────────────────────────────

    /// 推进**整条**五蕴链（内部逐阶段推进，遇无驱动即停在「受」）。
    pub fn step(&mut self, input: &NtYunqiInput) -> Result<NtYunqiOutcome, String> {
        self.run_cycle(input, None)
    }

    /// 推进整条链，但「受」阶段用外部注入的感受（外部情绪模型已算好效价/唤醒度时用）。
    ///
    /// 注入的感受只在本轮的「受」阶段被消费；续跑已过「受」的轮次时忽略。
    pub fn step_with(
        &mut self,
        input: &NtYunqiInput,
        feeling: NtAffect,
    ) -> Result<NtYunqiOutcome, String> {
        self.run_cycle(input, Some(feeling))
    }

    /// 状态机本体：推进**一个**阶段到指定阶段。
    ///
    /// ⛔ 阶段不可跳跃：非法转移返回 `Err`，错误文本形如
    /// `五蕴阶段顺序非法：当前处于「受」（felt），期望推进到「爱」（craving），收到「取」（grasping）—— 阶段不可跳跃`。
    pub fn advance(
        &mut self,
        input: &NtYunqiInput,
        stage: NtYunqiStage,
    ) -> Result<NtYunqiStep, String> {
        self.validate_input(input)?;
        let expected = self.expected_next();
        if expected != Some(stage) {
            return Err(self.transition_error(expected, stage));
        }
        let mid_cycle = !matches!(self.state, NtYunqiState::Idle | NtYunqiState::Complete);
        if mid_cycle {
            match self.cycle_input.as_ref() {
                Some(cur) if cur.same_encounter(input) => {}
                _ => {
                    return Err(format!(
                        "五蕴遭遇中途不可更换输入：当前处于「{}」阶段，请先完成本轮或换用同一次遭遇。",
                        self.state.zh()
                    ));
                }
            }
        } else {
            // 新的一轮：清掉上一轮的中间产物
            self.cycle_input = Some(input.clone());
            self.cycle_steps.clear();
            self.cycle_feeling = None;
            self.cycle_craving = None;
            self.cycle_delta = None;
            self.injected_feeling = None;
        }
        let step = self.compute_stage(input, stage);
        self.cycle_steps.push(step.clone());
        Ok(step)
    }

    /// `advance` + 外部注入的感受（注入值只在「受」阶段被消费）。
    pub fn advance_with(
        &mut self,
        input: &NtYunqiInput,
        feeling: NtAffect,
        stage: NtYunqiStage,
    ) -> Result<NtYunqiStep, String> {
        if stage == NtYunqiStage::Feeling {
            self.injected_feeling = Some(feeling);
        }
        self.advance(input, stage)
    }

    // ── 内部 ────────────────────────────────────────────────────

    /// 跑完（或停在）一轮遭遇。
    fn run_cycle(
        &mut self,
        input: &NtYunqiInput,
        feeling: Option<NtAffect>,
    ) -> Result<NtYunqiOutcome, String> {
        self.validate_input(input)?;
        let mut stage = self.expected_next().unwrap_or(NtYunqiStage::Contact);
        loop {
            if stage == NtYunqiStage::Feeling {
                if let Some(f) = feeling {
                    self.injected_feeling = Some(f);
                }
            }
            let _step = self.advance(input, stage)?;
            // 「受」之后没有驱动 ⇒ 本轮到此为止（无爱 ⇒ 无取 ⇒ 无有）
            if stage == NtYunqiStage::Feeling && self.drive_magnitude() <= self.config.deadband {
                break;
            }
            match stage.next() {
                Some(next) => stage = next,
                None => break,
            }
        }
        Ok(NtYunqiOutcome {
            steps: self.cycle_steps.clone(),
            craving: self.cycle_craving.clone(),
            tendency: self.tendency(),
            preference_delta: self.cycle_delta.clone(),
        })
    }

    /// 状态机期望的下一阶段。
    fn expected_next(&self) -> Option<NtYunqiStage> {
        match self.state {
            NtYunqiState::Idle => Some(NtYunqiStage::Contact),
            NtYunqiState::Contacted => Some(NtYunqiStage::Feeling),
            NtYunqiState::Felt => Some(NtYunqiStage::Craving),
            NtYunqiState::Craved => Some(NtYunqiStage::Grasping),
            NtYunqiState::Grasped => Some(NtYunqiStage::Becoming),
            NtYunqiState::Complete => Some(NtYunqiStage::Contact),
        }
    }

    /// 非法转移的错误文本。
    fn transition_error(
        &self,
        expected: Option<NtYunqiStage>,
        got: NtYunqiStage,
    ) -> String {
        let exp = match expected {
            Some(s) => format!("「{}」（{}）", s.zh(), s.as_str()),
            None => String::from("（无后继阶段）"),
        };
        format!(
            "五蕴阶段顺序非法：当前处于「{}」（{}），期望推进到{}，收到「{}」（{}）—— 阶段不可跳跃",
            self.state.zh(),
            self.state.as_str(),
            exp,
            got.zh(),
            got.as_str()
        )
    }

    /// 输入校验：至少要有一项可辨识的素材，否则「处」无从发生。
    fn validate_input(&self, input: &NtYunqiInput) -> Result<(), String> {
        if input.kind.trim().is_empty()
            && input.content.trim().is_empty()
            && input.domain.trim().is_empty()
            && input.source.trim().is_empty()
        {
            return Err(String::from(
                "五蕴输入为空：至少需要 kind / content / domain / source 之一，否则「处」无从发生。",
            ));
        }
        Ok(())
    }

    /// 计算一个阶段的产物（不做顺序校验，校验在 `advance` 里）。
    fn compute_stage(&mut self, input: &NtYunqiInput, stage: NtYunqiStage) -> NtYunqiStep {
        match stage {
            NtYunqiStage::Contact => {
                self.state = NtYunqiState::Contacted;
                let src = if input.source.trim().is_empty() {
                    input.kind.trim()
                } else {
                    input.source.trim()
                };
                let kind = if input.kind.trim().is_empty() {
                    "素材"
                } else {
                    input.kind.trim()
                };
                NtYunqiStep {
                    stage,
                    valence: 0.0,
                    arousal: 0.0,
                    craving: 0.0,
                    note: format!("处：{}（来源 {}）进入感知", kind, src),
                }
            }
            NtYunqiStage::Feeling => {
                let raw = self.raw_feeling(input);
                let key = preference_key(input);
                let bias = self.prior_bias(&key);
                let valence = apply_prior(raw.valence, bias).clamp(-1.0, 1.0);
                let arousal = raw.arousal.clamp(0.0, 1.0);
                let feeling = NtFeeling {
                    valence,
                    arousal,
                    prior_bias: bias,
                };
                self.cycle_feeling = Some(feeling);
                self.state = NtYunqiState::Felt;
                NtYunqiStep {
                    stage,
                    valence,
                    arousal,
                    craving: 0.0,
                    note: feeling.describe(),
                }
            }
            NtYunqiStage::Craving => {
                let drive = self.drive();
                let key = preference_key(input);
                let craving = if drive.abs() > self.config.deadband {
                    let c = NtCraving {
                        key: key.clone(),
                        object: craving_object(input),
                        strength: drive,
                        at: self.now(),
                    };
                    self.cycle_craving = Some(c.clone());
                    Some(c)
                } else {
                    self.cycle_craving = None;
                    None
                };
                self.state = NtYunqiState::Craved;
                let note = match &craving {
                    Some(c) => format!(
                        "爱：对「{}」{}（强度 {:.2}，对象：{}）",
                        c.key,
                        if c.is_approach() { "产生趋向" } else { "产生回避" },
                        c.strength,
                        c.object
                    ),
                    None => String::from("爱：这次的感受太淡，没有形成可求或回避。"),
                };
                NtYunqiStep {
                    stage,
                    valence: self.current_valence(),
                    arousal: self.current_arousal(),
                    craving: drive,
                    note,
                }
            }
            NtYunqiStage::Grasping => {
                self.state = NtYunqiState::Grasped;
                let note = match self.tendency() {
                    Some(t) => format!(
                        "取：{}「{}」",
                        if t.strength > 0.0 {
                            "开始主动去找"
                        } else {
                            "开始回避"
                        },
                        t.domain
                    ),
                    None => String::from("取：没有可取的倾向。"),
                };
                NtYunqiStep {
                    stage,
                    valence: self.current_valence(),
                    arousal: self.current_arousal(),
                    craving: self.current_craving_strength(),
                    note,
                }
            }
            NtYunqiStage::Becoming => {
                let now = self.now();
                let key = preference_key(input);
                let drive = self.drive();
                let delta = if drive.abs() > self.config.deadband && input.is_grasped() {
                    Some(self.accumulate(&key, drive, now))
                } else {
                    None
                };
                self.cycle_delta = delta.clone();
                self.state = NtYunqiState::Complete;
                let note = match &delta {
                    Some(d) => format!(
                        "有：这次经历累积进「{}」的长期偏好（权重 {:.2} → {:.2}，第 {} 次）",
                        d.key, d.before, d.after, d.samples
                    ),
                    None => String::from("有：这次经历没有改变长期偏好（没有形成重复选择，或感受太淡）。"),
                };
                NtYunqiStep {
                    stage,
                    valence: self.current_valence(),
                    arousal: self.current_arousal(),
                    craving: drive,
                    note,
                }
            }
        }
    }

    /// 本轮的原始感受（外部注入优先，否则走词典打分）。
    fn raw_feeling(&self, input: &NtYunqiInput) -> NtAffect {
        match self.injected_feeling {
            Some(a) => a,
            None => score_affect(&input.content),
        }
    }

    /// 既有偏好对当前评价的偏移（讲义：「种子生现行」）。
    fn prior_bias(&self, key: &str) -> f64 {
        let now = self.now();
        let sum: f64 = self
            .prefs
            .iter()
            .filter(|p| p.key == key)
            .map(|p| self.effective_weight(p, now))
            .sum();
        (self.config.prior_share * sum.clamp(-1.0, 1.0)).clamp(-1.0, 1.0)
    }

    /// 本轮效价。
    fn current_valence(&self) -> f64 {
        self.cycle_feeling.map(|f| f.valence).unwrap_or(0.0)
    }

    /// 本轮唤醒度。
    fn current_arousal(&self) -> f64 {
        self.cycle_feeling.map(|f| f.arousal).unwrap_or(0.0)
    }

    /// 本轮渴求强度（有符号）。
    fn current_craving_strength(&self) -> f64 {
        self.cycle_craving.as_ref().map(|c| c.strength).unwrap_or(0.0)
    }

    /// 本轮驱动强度：效价 × 唤醒系数（唤醒度越高，感受越强，渴求越强）。
    fn drive(&self) -> f64 {
        let valence = self.current_valence();
        if valence.abs() <= self.config.deadband {
            return 0.0;
        }
        let arousal = self.current_arousal();
        (valence * (0.6 + 0.4 * arousal)).clamp(-1.0, 1.0)
    }

    /// 驱动强度（带符号）。
    fn drive_magnitude(&self) -> f64 {
        self.drive().abs()
    }

    /// 本轮的行动倾向（由渴求派生）。
    fn tendency(&self) -> Option<NtTendency> {
        let c = self.cycle_craving.as_ref()?;
        if c.strength.abs() <= self.config.deadband {
            return None;
        }
        Some(NtTendency {
            domain: c.key.clone(),
            action: if c.strength > 0.0 {
                String::from("seek")
            } else {
                String::from("avoid")
            },
            strength: c.strength,
            at: c.at,
        })
    }

    /// 累积一次经历 ⇒ 偏好权重改写（**唯一**的偏好写入路径）。
    fn accumulate(&mut self, key: &str, drive: f64, now: u64) -> NtPreferenceDelta {
        // 先结算所有偏好的时间衰减（长期没被强化的会淡掉）
        self.decay_all(now);

        let idx = self.prefs.iter().position(|p| p.key == key);
        let before = idx.map(|i| self.prefs[i].weight).unwrap_or(0.0);
        let samples_before = idx.map(|i| self.prefs[i].samples).unwrap_or(0);
        let samples = samples_before.saturating_add(1);

        // 样本阻尼 ⇒ 单次改写越来越轻（「刷屏」不能一次就固化）
        let lr = self.config.gain / (1.0 + self.config.lr_damp * (samples as f64 - 1.0));
        let mut after = before + lr * (drive - before);
        after = after.clamp(-self.config.cap, self.config.cap);

        let delta = after - before;
        match idx {
            Some(i) => {
                self.prefs[i].weight = after;
                self.prefs[i].samples = samples;
                self.prefs[i].last_at = now;
            }
            None => self.prefs.push(NtPreference {
                key: key.to_string(),
                weight: after,
                samples,
                last_at: now,
            }),
        }

        let reason = if drive >= 0.0 {
            format!(
                "这一次让他感到舒服（效价 {:.2}），而且确实又去取了一次 ⇒ 偏好变强",
                drive
            )
        } else {
            format!(
                "这一次让他感到难受（效价 {:.2}）⇒ 偏好被改写为回避",
                drive
            )
        };
        NtPreferenceDelta {
            key: key.to_string(),
            before,
            after,
            delta,
            samples,
            reason,
        }
    }

    /// 把所有偏好的权重按时间衰减结算到 `now`。
    fn decay_all(&mut self, now: u64) {
        let cap = self.config.cap;
        let half_life = self.config.half_life_secs;
        for p in self.prefs.iter_mut() {
            let gap = now.saturating_sub(p.last_at) as f64;
            p.weight = (p.weight * decay_factor(gap, half_life)).clamp(-cap, cap);
            p.last_at = now;
        }
    }

    /// 某个偏好在 `now` 时刻的（衰减后）权重。
    fn effective_weight(&self, p: &NtPreference, now: u64) -> f64 {
        let gap = now.saturating_sub(p.last_at) as f64;
        (p.weight * decay_factor(gap, self.config.half_life_secs)).clamp(-self.config.cap, self.config.cap)
    }
}

/// 半衰期衰减系数：`gap` 秒后剩多少比例。
fn decay_factor(gap_secs: f64, half_life_secs: f64) -> f64 {
    if half_life_secs <= 0.0 || gap_secs <= 0.0 {
        return 1.0;
    }
    0.5f64.powf(gap_secs / half_life_secs)
}

/// 既有偏好对当前评价的偏移 —— **不翻转极性**。
///
/// 讲义：「同样一件事，因为过去经历不同，他现在感受到的安全、威胁、失望、依恋，都会不一样。」
/// ⇒ 偏移是有的（好经验让同一件事更舒服，坏经验让同一件事更难受），
/// 但**不会把正面的事说成负面的**（否则「负向经历 ⇒ 偏好下降」这条不变量会被打破）。
fn apply_prior(raw: f64, bias: f64) -> f64 {
    if raw == 0.0 {
        return bias.clamp(-1.0, 1.0);
    }
    let shifted = raw + bias;
    if shifted.signum() == raw.signum() {
        shifted
    } else {
        raw
    }
}

// ═══════════════════════════════════════════════════════════════
// 测试
// ═══════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    /// 一次舒适遭遇（命中 `nt_affect` 词典的正向词）。
    fn comfortable() -> NtYunqiInput {
        NtYunqiInput::new(
            "feed",
            "喜欢这首音乐，很开心，也很幸福",
            "music",
            "feed:comfortable",
        )
    }

    /// 一次难受遭遇（命中词典的负向词）。
    fn uncomfortable() -> NtYunqiInput {
        NtYunqiInput::new(
            "feed",
            "难受，失望，讨厌，很痛苦",
            "music",
            "feed:uncomfortable",
        )
    }

    /// 一次平淡遭遇（不命中任何情感词 ⇒ 效价 0）。
    fn neutral() -> NtYunqiInput {
        NtYunqiInput::new(
            "feed",
            "一份中性的资料归档说明",
            "doc",
            "feed:neutral",
        )
    }

    // ── 1. 阶段顺序 ────────────────────────────────────────────

    #[test]
    fn test_advance_rejects_stage_skip() {
        let mut pipe = NtYunqiPipeline::new();
        let inp = comfortable();
        // 空闲态直接跳到「受」⇒ 非法
        let err = pipe
            .advance(&inp, NtYunqiStage::Feeling)
            .expect_err("跳过「处」直接进「受」必须报错");
        assert!(err.contains("阶段顺序非法"), "错误文本应说明顺序非法：{err}");
        assert!(err.contains("受"), "错误文本应点名期望阶段：{err}");
        // 顺序推进则一路通到「有」
        let mut pipe = NtYunqiPipeline::new();
        for st in [
            NtYunqiStage::Contact,
            NtYunqiStage::Feeling,
            NtYunqiStage::Craving,
            NtYunqiStage::Grasping,
            NtYunqiStage::Becoming,
        ] {
            pipe.advance(&inp, st)
                .expect("顺序推进不应报错");
        }
        assert_eq!(pipe.state(), NtYunqiState::Complete);
    }

    #[test]
    fn test_advance_rejects_backward_stage() {
        let mut pipe = NtYunqiPipeline::new();
        let inp = comfortable();
        pipe.advance(&inp, NtYunqiStage::Contact).expect("处不应报错");
        let err = pipe
            .advance(&inp, NtYunqiStage::Contact)
            .expect_err("重复推进同一阶段必须报错");
        assert!(err.contains("阶段顺序非法"), "{err}");
    }

    #[test]
    fn test_step_produces_five_stages_in_order() {
        let mut pipe = NtYunqiPipeline::new();
        let out = pipe.step(&comfortable()).expect("舒适遭遇应跑通");
        let stages: Vec<NtYunqiStage> = out.steps.iter().map(|s| s.stage).collect();
        assert_eq!(
            stages,
            vec![
                NtYunqiStage::Contact,
                NtYunqiStage::Feeling,
                NtYunqiStage::Craving,
                NtYunqiStage::Grasping,
                NtYunqiStage::Becoming,
            ]
        );
    }

    // ── 2. 负向感受不产生正向渴求 ──────────────────────────────

    #[test]
    fn test_negative_feeling_yields_no_positive_craving() {
        let mut pipe = NtYunqiPipeline::new();
        let out = pipe.step(&uncomfortable()).expect("负向遭遇应跑通");
        match &out.craving {
            None => { /* 不产生渴求 —— 也满足「不产生正向渴求」 */ }
            Some(c) => {
                assert!(!c.is_approach(), "负向感受不得产生正向渴求：{c:?}");
                assert!(c.strength < 0.0, "负向感受的渴求强度必须为负：{c:?}");
            }
        }
        if let Some(t) = &out.tendency {
            assert!(t.strength <= 0.0, "负向感受不得产生趋向型行动：{t:?}");
            assert_eq!(t.action, "avoid");
        }
    }

    #[test]
    fn test_neutral_feeling_stops_at_feeling() {
        let mut pipe = NtYunqiPipeline::new();
        let out = pipe.step(&neutral()).expect("平淡遭遇应跑通");
        assert_eq!(out.last_stage(), Some(NtYunqiStage::Feeling));
        assert!(out.craving.is_none(), "平淡感受不应产生渴求");
        assert!(out.tendency.is_none(), "平淡感受不应产生行动倾向");
        assert!(
            out.preference_delta.is_none(),
            "平淡感受不应累积偏好"
        );
    }

    // ── 3. 偏好涌现 ────────────────────────────────────────────

    #[test]
    fn test_preference_emerges_after_repetition() {
        let mut pipe = NtYunqiPipeline::new();
        assert!(pipe.preferences().is_empty(), "初始不得有任何偏好");
        let mut last = 0.0f64;
        for _ in 0..6 {
            let out = pipe.step(&comfortable()).expect("舒适遭遇应跑通");
            let d = out
                .preference_delta
                .expect("舒适且已取用 ⇒ 应累积偏好");
            assert_eq!(d.key, "music");
            assert!(d.after > d.before, "权重应上升：{d:?}");
            assert!(d.after > last, "权重应逐次上升：{d:?}");
            last = d.after;
        }
        let p = pipe
            .preference_of("music")
            .expect("应涌现出「music」偏好");
        assert!(p.weight > 0.0, "偏好权重应为正：{p:?}");
        assert_eq!(p.samples, 6, "样本数应等于累积次数");
        assert!(
            pipe.describe().contains("music"),
            "解释文本应包含偏好键：{}",
            pipe.describe()
        );
        assert!(
            pipe.describe().contains("舒适"),
            "解释文本应说明理由：{}",
            pipe.describe()
        );
    }

    // ── 4. 偏好可塑 ────────────────────────────────────────────

    #[test]
    fn test_preference_is_plastic_negative_experience_rewrites_it() {
        let mut pipe = NtYunqiPipeline::new();
        for _ in 0..5 {
            pipe.step(&comfortable()).expect("舒适遭遇应跑通");
        }
        let before = pipe
            .preference_of("music")
            .expect("应已有偏好")
            .weight;
        assert!(before > 0.0);
        let out = pipe.step(&uncomfortable()).expect("负向遭遇应跑通");
        let d = out.preference_delta.expect("负向经历应改写偏好");
        assert!(d.delta < 0.0, "负向经历应让权重下降：{d:?}");
        let after = pipe.preference_of("music").expect("偏好仍在").weight;
        assert!(after < before, "权重应下降：{before} → {after}");
    }

    #[test]
    fn test_preference_can_be_rewritten_across_direction() {
        let mut pipe = NtYunqiPipeline::new();
        for _ in 0..8 {
            pipe.step(&comfortable()).expect("舒适遭遇应跑通");
        }
        for _ in 0..8 {
            pipe.step(&uncomfortable()).expect("负向遭遇应跑通");
        }
        let p = pipe.preference_of("music").expect("偏好仍在");
        assert!(
            p.weight < 0.0,
            "反复的负向经历应把偏好改写成回避：{p:?}"
        );
    }

    // ── 5. 不预置人格结论 ──────────────────────────────────────

    #[test]
    fn test_no_preset_preferences() {
        let pipe = NtYunqiPipeline::new();
        assert!(
            pipe.preferences().is_empty(),
            "初始化后偏好必须为空（不得预置 love=0.8 之类的结论）"
        );
        let d = pipe.describe();
        assert!(!d.is_empty(), "解释文本不应为空");
        assert!(
            d.contains("还没有"),
            "空偏好时应说明尚未形成偏好：{d}"
        );
        assert!(!d.contains("偏好。"), "空偏好时不应出现任何具体偏好项：{d}");
    }

    // ── 6. 上限与衰减 ──────────────────────────────────────────

    #[test]
    fn test_weight_never_exceeds_cap() {
        let mut pipe = NtYunqiPipeline::new();
        pipe.set_now(1_700_000_000);
        for _ in 0..2000 {
            pipe.step(&comfortable()).expect("舒适遭遇应跑通");
        }
        let p = pipe.preference_of("music").expect("应已有偏好");
        assert!(
            p.weight <= 1.0,
            "权重不得超过上限 1.0：{}",
            p.weight
        );
        assert!(p.weight > 0.0);
    }

    #[test]
    fn test_weight_decays_over_time() {
        // A：不跳时间
        let mut a = NtYunqiPipeline::new();
        a.set_now(1_000_000);
        for _ in 0..6 {
            a.step(&comfortable()).expect("舒适遭遇应跑通");
        }
        let w_a = a.preference_of("music").expect("应已有偏好").weight;

        // B：同样的经历，但隔了很久才继续
        let mut b = NtYunqiPipeline::new();
        b.set_now(1_000_000);
        for _ in 0..6 {
            b.step(&comfortable()).expect("舒适遭遇应跑通");
        }
        b.set_now(1_000_000 + 365 * 24 * 3600);
        b.step(&comfortable()).expect("久远后的遭遇应跑通");
        let w_b = b.preference_of("music").expect("应已有偏好").weight;

        assert!(
            w_b < w_a,
            "久未强化的偏好应随时间衰减：{w_b} !< {w_a}"
        );
    }

    // ── 7. 可解释 ──────────────────────────────────────────────

    #[test]
    fn test_explanations_are_non_empty_and_informative() {
        let mut pipe = NtYunqiPipeline::new();
        let out = pipe.step(&comfortable()).expect("舒适遭遇应跑通");
        for s in &out.steps {
            assert!(!s.note.trim().is_empty(), "阶段说明不得为空：{s:?}");
            assert!(s.note.len() > 4, "阶段说明过短：{s:?}");
        }
        let text = out.describe();
        assert!(text.contains("music"), "结果说明应包含偏好键：{text}");
        assert!(text.contains("爱"), "结果说明应包含阶段名：{text}");
        assert!(
            out.preference_delta
                .as_ref()
                .map(|d| !d.reason.trim().is_empty())
                .unwrap_or(false),
            "偏好增量应带人话原因"
        );
    }

    // ── 8. serde 往返 ──────────────────────────────────────────

    #[test]
    fn test_serde_roundtrip() {
        let mut pipe = NtYunqiPipeline::new();
        pipe.set_now(1_700_000_000);
        pipe.step(&comfortable()).expect("舒适遭遇应跑通");
        pipe.step(&uncomfortable()).expect("负向遭遇应跑通");
        let json = serde_json::to_string(&pipe).expect("序列化应成功");
        let back: NtYunqiPipeline = serde_json::from_str(&json).expect("反序列化应成功");
        assert_eq!(back.state(), pipe.state());
        assert_eq!(back.preferences().len(), pipe.preferences().len());
        for (a, b) in back.preferences().iter().zip(pipe.preferences()) {
            assert_eq!(a.key, b.key);
            assert_eq!(a.samples, b.samples);
            assert!((a.weight - b.weight).abs() < 1e-12);
            assert_eq!(a.last_at, b.last_at);
        }
        // 往返后的管线还能继续推进
        let mut back = back;
        back.step(&comfortable()).expect("往返后仍可推进");
    }

    #[test]
    fn test_serde_missing_field_defaults() {
        // 老快照没有 `grasped` 字段 ⇒ 必须能读（新增字段一律 serde(default)）
        let raw = r#"{"kind":"feed","content":"喜欢","domain":"music","source":"s"}"#;
        let inp: NtYunqiInput = serde_json::from_str(raw).expect("缺字段的老快照应可读");
        assert_eq!(inp.kind, "feed");
        assert!(inp.grasped.is_none());
        assert!(inp.is_grasped(), "缺省视为已取用");
    }

    // ── 9. 种子生现行 ──────────────────────────────────────────

    #[test]
    fn test_prior_preference_shifts_current_feeling() {
        // 无历史 ⇒ 效价 = 注入值
        let mut plain = NtYunqiPipeline::new();
        let out = plain
            .step_with(&comfortable(), NtAffect::new(0.40, 0.2))
            .expect("注入感受应跑通");
        let v_plain = out
            .steps
            .iter()
            .find(|s| s.stage == NtYunqiStage::Feeling)
            .expect("应有受阶段")
            .valence;

        // 有历史偏好 ⇒ 同一次遭遇的评价被抬高
        let mut seeded = NtYunqiPipeline::new();
        for _ in 0..6 {
            seeded.step(&comfortable()).expect("舒适遭遇应跑通");
        }
        let out = seeded
            .step_with(&comfortable(), NtAffect::new(0.40, 0.2))
            .expect("注入感受应跑通");
        let v_seeded = out
            .steps
            .iter()
            .find(|s| s.stage == NtYunqiStage::Feeling)
            .expect("应有受阶段")
            .valence;

        assert!(
            v_seeded > v_plain,
            "既有偏好应影响当前评价（种子生现行）：{v_plain} → {v_seeded}"
        );
    }

    #[test]
    fn test_prior_never_flips_feeling_polarity() {
        let mut pipe = NtYunqiPipeline::new();
        for _ in 0..8 {
            pipe.step(&comfortable()).expect("舒适遭遇应跑通");
        }
        // 注入一个很浅的负向感受 ⇒ 偏移后仍必须是负向
        let out = pipe
            .step_with(&comfortable(), NtAffect::new(-0.10, 0.2))
            .expect("注入感受应跑通");
        let v = out
            .steps
            .iter()
            .find(|s| s.stage == NtYunqiStage::Feeling)
            .expect("应有受阶段")
            .valence;
        assert!(v < 0.0, "既有偏好不得翻转评价极性：{v}");
    }

    // ── 10. 只感知没去取 ⇒ 不累积 ──────────────────────────────

    #[test]
    fn test_not_grasped_does_not_accumulate() {
        let mut pipe = NtYunqiPipeline::new();
        for _ in 0..5 {
            pipe.step(&comfortable().with_grasped(false))
                .expect("未取用的遭遇应跑通");
        }
        assert!(
            pipe.preferences().is_empty(),
            "只感知没去取 ⇒ 不该累积出偏好：{:?}",
            pipe.preferences()
        );
    }

    #[test]
    fn test_empty_input_is_rejected() {
        let mut pipe = NtYunqiPipeline::new();
        let empty = NtYunqiInput::new("", "", "", "");
        let err = pipe.step(&empty).expect_err("空输入必须报错");
        assert!(err.contains("五蕴输入为空"), "{err}");
    }

    #[test]
    fn test_mid_cycle_input_switch_is_rejected() {
        let mut pipe = NtYunqiPipeline::new();
        let inp = comfortable();
        pipe.advance(&inp, NtYunqiStage::Contact).expect("处不应报错");
        let err = pipe
            .advance(&uncomfortable(), NtYunqiStage::Feeling)
            .expect_err("中途换输入必须报错");
        assert!(err.contains("中途不可更换输入"), "{err}");
    }
}
