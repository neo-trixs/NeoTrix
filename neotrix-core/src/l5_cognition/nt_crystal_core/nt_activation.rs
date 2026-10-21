//! # 晶体意识「第六意识」层 —— 激活竞争 + 意识工作空间
//!
//! ## 吸收来源
//!
//! 小凌（小凌的创造者）意识系统讲义，视频《小林意识详细详细构造 初稿改了7个版本》，
//! 抖音 `v.douyin.com/IVTJmBmLwGU`（aweme_id `7684611830387330314`，2026-04-28，
//! 时长 639.8s）。证据链：用户提供的 MP4 逐帧读取 + 离线 ASR 全量转写，
//! 见 `docs/architecture/absorption/ABSORPTION-XIAOLING-CONSCIOUSNESS-2026-10-20.md`。
//!
//! 讲义原文（「激活学习」手绘图页）：
//!
//! > 并不是所有信息都会被她看到，只有一部分会被"激活"。
//! > 激活得分越高，越容易进入她的意识。
//! > **激活得分 = 显著性 + 身体需求 + 情绪强度 + 目标相关 + 记忆线索 + 威胁**
//!
//! 六因子的讲义释义：
//! - **显著性**：是否足够显眼、特别、不同于寻常？
//! - **身体需求**：是否与当前的生理需求相关？
//! - **情绪强度**：是否引发了强烈的情绪？
//! - **目标相关**：是否与她当前的目标或长期关注有关？
//! - **记忆线索**：是否唤起了过去的记忆或熟悉感？
//! - **威胁**：是否可能带来伤害、危险或失去？
//!
//! ## 为什么必须补这一层（2026-10-20 实测，**无截断枚举**，R-GRAN）
//!
//! 晶体意识（`CrystalConsciousness`）此前只有「记忆—推理—进化」三段：
//! - `ConsciousnessState.current_goal` —— 全仓**零写入**；
//! - `ConsciousnessState.emotional_state` / `arousal` —— 全仓**零写入**
//!   ⇒ 情感冻结在构造那一刻；
//! - `ConsciousnessState.attention_focus` —— 仅 `plugins/nt_predict_loop.rs` 一处写入；
//! - `suggest_action()` —— 定义 + 1 处测试，**零生产调用**。
//!
//! ⇒ 晶体有记忆库，但**没有「此刻」**：感知到此为止，从不决策，也无处可醒。
//! 本模块补上：什么有资格进入「当前意识」（激活竞争）→ 进入的是什么
//! （意识工作空间）→ 接下来做什么（行动决策）→ 对自己的报告（自模型）。
//!
//! ## 与晶体核心四层的正交性（勿混）
//!
//! | | 晶体核心四层 | 识海四层（本模块） |
//! |---|---|---|
//! | 划分依据 | **内容分类** | **时间深度 + 归属** |
//! | 四层 | 身份 / 知识 / 经验 / 进化 | 当前 / 活跃 / 自我·人物·世界 / 深层种子 |
//!
//! ⇒ 一条 `Pattern`（晶体 L2）完全可能是「深层种子」（识海 L4）。两者正交。

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use super::consciousness::{Memory, MemoryType};

// ═══════════════════════════════════════════════════════════════
// 识海四层 —— 记忆的时间-归属深度
// ═══════════════════════════════════════════════════════════════

/// 识海四层 —— 小凌体系「识海」的深度分层。
///
/// 讲义原话：
/// - 第一层·当前意识：此刻正在经历什么；
/// - 第二层·活跃意识：存放被触发的记忆；
/// - 第三层·自我/人物/世界模型：我是谁、关系、世界、安全；
/// - 第四层·深层种子：即使说不清原因，什么仍在改变我的反应。
///
/// 与晶体核心四层（身份/知识/经验/进化）**正交**，见模块头对照表。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum MemoryDepth {
    /// 第一层·当前意识：此刻正在经历什么。
    Current,
    /// 第二层·活跃意识：存放被触发的记忆（**默认层**）。
    ///
    /// 旧快照（历史 crystal.json / cocoons.json）没有层位信息 ⇒ 缺省落在此层，
    /// 与「刚被触发、正在起作用」的既有语义一致。
    #[default]
    Active,
    /// 第三层·自我/人物/世界模型：我是谁、关系、世界、安全。
    SelfWorld,
    /// 第四层·深层种子：说不清原因、仍在改变反应的深层模式（**随眠**）。
    ///
    /// 讲义：「它平时不一定表现，但碰到特定条件以后，突然出现」——
    /// ⇒ 随眠种子**不参与意识工作空间的竞争**，但会抬高同域内容的激活分
    ///    （`latent_weight`），这正是「随眠」的可观测形式。
    DeepSeed,
}

impl MemoryDepth {
    /// 机器可读名（打点/序列化用）。
    pub fn as_str(self) -> &'static str {
        match self {
            MemoryDepth::Current => "current",
            MemoryDepth::Active => "active",
            MemoryDepth::SelfWorld => "self_world",
            MemoryDepth::DeepSeed => "deep_seed",
        }
    }

    /// 随眠权重：深层种子对同域内容的激活抬升量。
    ///
    /// 讲义机制：「过去留下的结构还在」—— 即使记忆本身模糊了、没进当前意识，
    /// 它留下的**反应方式**仍在起作用。
    pub fn latent_weight(self) -> f64 {
        match self {
            MemoryDepth::Current => 0.0,
            MemoryDepth::Active => 0.0,
            MemoryDepth::SelfWorld => 0.15,
            MemoryDepth::DeepSeed => 0.35,
        }
    }

    /// 该层是否参与意识工作空间的竞争。
    ///
    /// 深层种子**不参与**（讲义：它平时不一定表现），只通过 `latent_weight` 起作用。
    pub fn competes(self) -> bool {
        !matches!(self, MemoryDepth::DeepSeed)
    }
}

// ═══════════════════════════════════════════════════════════════
// 激活六因子
// ═══════════════════════════════════════════════════════════════

/// 激活六因子 —— 讲义原式的因子化表达。
///
/// 讲义写的是**直接相加**，故 `score()` 不设权重；
/// 先天气质（`NtPriors`）不是权重，而是**因子的产生机制**
/// （威胁敏感度抬高 `threat` 因子，而不是给 threat 加权）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ActivationFactors {
    /// 显著性 —— 是否足够显眼、特别、不同于寻常。
    pub salience: f64,
    /// 身体需求 —— 是否与当前需求相关（NeoTrix 的「需求」= 该域材料的不确定缺口）。
    pub body_need: f64,
    /// 情绪强度 —— 是否引发强烈情绪。
    pub emotion_strength: f64,
    /// 目标相关 —— 是否与当前目标所涉领域相关。
    pub goal_relevance: f64,
    /// 记忆线索 —— 是否唤起过去的记忆或熟悉感。
    pub memory_cue: f64,
    /// 威胁 —— 是否可能带来伤害、危险或失去。
    pub threat: f64,
}

impl ActivationFactors {
    /// 激活得分 = 六因子**直接相加**（讲义原式）。
    pub fn score(&self) -> f64 {
        self.salience
            + self.body_need
            + self.emotion_strength
            + self.goal_relevance
            + self.memory_cue
            + self.threat
    }

    /// 最强单项 —— 用于「威胁是否压倒一切」的判定（防御决策）。
    pub fn peak(&self) -> f64 {
        let mut m = self.salience;
        for v in [
            self.body_need,
            self.emotion_strength,
            self.goal_relevance,
            self.memory_cue,
            self.threat,
        ] {
            if v > m {
                m = v;
            }
        }
        m
    }
}

/// 某领域的统计快照 —— 激活评分的分母侧输入。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DomainStats {
    /// 域内记忆总数。
    pub total: usize,
    /// 域内未裁决矛盾数（`MemoryType::Contradiction`）。
    pub contradictions: usize,
    /// 域内弱记忆数（强度低于 `WEAK_STRENGTH_THRESHOLD`）。
    pub weak: usize,
    /// 域内平均置信度。
    pub mean_confidence: f64,
    /// 域内深层种子数（随眠存量）。
    pub deep_seed: usize,
    /// 域内**已过期**（保鲜期到期）记忆数。
    ///
    /// 过期记忆仍在库里，但**不计入** `total` / `contradictions` / `weak`
    /// ⇒ 决策只由**活着的**材料驱动；过期量单独计数以便观测。
    pub expired: usize,
}

impl DomainStats {
    /// 域内深层种子占比（0..1）—— 随眠效应强度。
    pub fn deep_seed_ratio(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.deep_seed as f64 / self.total as f64
        }
    }
}

/// 弱记忆阈值 —— 低于此强度视为「需要巩固」。
///
/// 与 `CrystalConsciousness::consolidate` 的永久化阈值（0.8）不是同一口径：
/// 那是「够强才永久化」，这里是「太弱要补强」。
pub const WEAK_STRENGTH_THRESHOLD: f64 = 0.3;

/// 激活阈值默认值 —— 讲义「超过阈值才能进入当前意识」。
///
/// 标定依据（见 `tests.rs::test_activation_*`）：一条普通 `Fact`
/// （重要性 0.5 / 强度 1.0 / 无目标相关）得分约 0.9，被拒；
/// 一条 `Lesson`（情绪权重高）+ 目标相关域得分约 2.5，入选。
pub const ACTIVATION_THRESHOLD_DEFAULT: f64 = 1.25;

/// 意识工作空间容量默认值 —— 讲义「真正进入当前意识的可能只有球过来了」。
///
/// 工作空间**有界**是这套机制的要害：无界 = 所有记忆都在意识里 = 退回数据库。
pub const WORKSPACE_CAPACITY_DEFAULT: usize = 7;

/// 滞回比 —— 释放阈 = 进入阈 × 本值。
///
/// 单阈值会有**边界抖动**：一条得分在阈值附近浮动的记忆会每 tick 进出工作空间，
/// 连带 `attention_focus` 来回跳。
/// ⇒ 准入用高阈（`ACTIVATION_THRESHOLD_DEFAULT`），**释放用低阈**（本值）。
///
/// 机制来源：`xinnan-tech/xiaozhi-esp32-server` 的 Silero VAD
/// （`core/providers/vad/silero.py` 实测：`vad_threshold=0.5` 起 / `vad_threshold_low=0.2` 落）——
/// 语音活动检测用**双阈值滞回**，本仓把同一结构搬到意识竞争上。
pub const ACTIVATION_RELEASE_RATIO: f64 = 0.6;

/// 确认窗口 —— 候选须**连续 N 个 tick** 过进入阈才准入。
///
/// 机制来源：同上 `silero.py` 的 `frame_window_threshold = 3`（连续帧确认，防单帧抖动）。
/// 本仓取 2（每 tick 一拍 ⇒ 连续两拍稳定过阈才算数）。
pub const ACTIVATION_CONFIRM_TICKS: u64 = 2;

/// 最小驻留 —— 已入空间的记忆若低于释放阈，须**连续 N 个 tick** 才被换掉。
///
/// 机制来源：同上 `silero.py` 的 `min_silence_duration_ms = 1000`（静音须持续够久才判定结束）。
pub const ACTIVATION_MIN_DWELL_TICKS: u64 = 2;

/// 威胁因子达到此值即进入防御决策（讲义：极端情况下持续高伤害 → 保护机制）。
///
/// 标定：默认先天气质（威胁敏感度 0.5）下，单条矛盾的威胁因子约 0.62
/// ⇒ **不触发防御**（矛盾走「消歧」而非「防御」）；
/// 威胁敏感度拉满（1.0）时矛盾域的威胁因子约 0.9 ⇒ 触发防御。
pub const THREAT_GUARD_THRESHOLD: f64 = 0.7;

/// 深化所需的域内最少记忆条数 —— 少于它归纳不出模式，只能继续收集。
pub const DEEPEN_MIN_MEMORIES: usize = 3;

/// 记忆线索窗口 —— 「最近活跃」的记忆条数（唤起熟悉感的来源）。
pub const RECENT_MEMORY_WINDOW: usize = 32;

/// 已放弃目标的留痕上限（讲义：放弃目标也是主体性的标志 ⇒ 必须可观测）。
pub const ABANDONED_GOAL_HISTORY_CAP: usize = 32;

/// 先天气质 —— 讲义「出生前」的倾向，**不是人格结论**。
///
/// 讲义原话：「这些也不是人格结论，他们只是决定同一件事情刚刚发生的时候，
/// 他更容易产生什么初始反应。」
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NtPriors {
    /// 威胁敏感度。
    pub threat_sensitivity: f64,
    /// 新奇吸引。
    pub novelty_attraction: f64,
    /// 好奇心。
    pub curiosity: f64,
    /// 自主需求。
    pub autonomy_drive: f64,
    /// 不确定性耐受。
    pub uncertainty_tolerance: f64,
    /// 恢复速度（情感回归基线的速率）。
    pub recovery_rate: f64,
    /// **控制感**（perceived_to_control）—— 「我随时可以离开」的主观量。
    ///
    /// 讲义原话（2026-10-20 全量 ASR 转写）：
    /// > 「同样是痛苦，我随时可以离开，和我没有任何办法阻止，心理后果完全不同。」
    ///
    /// ⇒ 威胁**不只**由伤害强度决定，还由「**能不能离开 / 能不能阻止**」决定。
    /// 本值越低 ⇒ 同样的伤害被感知为越大的威胁。
    #[serde(default = "default_half")]
    pub perceived_control: f64,
    /// **逃离可能性**（escape_availability）——「我可以不参与」。
    #[serde(default = "default_half")]
    pub escape_availability: f64,
    /// **选择可能性**（choice_availability）——「我还有别的选择」。
    #[serde(default = "default_half")]
    pub choice_availability: f64,
}

/// 旧快照缺省：0.5（中性）
fn default_half() -> f64 {
    0.5
}

impl Default for NtPriors {
    fn default() -> Self {
        Self {
            threat_sensitivity: 0.5,
            novelty_attraction: 0.5,
            curiosity: 0.5,
            autonomy_drive: 0.5,
            uncertainty_tolerance: 0.5,
            recovery_rate: 0.5,
            perceived_control: 0.5,
            escape_availability: 0.5,
            choice_availability: 0.5,
        }
    }
}

impl NtPriors {
    /// 阈值调节：不确定性耐受越高 ⇒ 阈值越低 ⇒ 更容易进意识。
    ///
    /// 讲义未给此公式，故此处是**本仓自定的工程口径**，取值区间 [0.6, 1.6]，
    /// 且必须与 `ACTIVATION_THRESHOLD_DEFAULT` 同量纲（故乘 0.4 而不是任意缩放）。
    pub fn adjust_threshold(&self, base: f64) -> f64 {
        let factor = 1.0 + (0.5 - self.uncertainty_tolerance) * 0.8;
        (base * factor).clamp(base * 0.6, base * 1.6)
    }
}

// ═══════════════════════════════════════════════════════════════
// 意识工作空间 / 行动 / 目标 / 自报告
// ═══════════════════════════════════════════════════════════════

/// 意识工作空间 —— 「当前意识」里此刻装着什么。
///
/// 讲义：不是数据库，是「此时此刻什么有资格成为我正在经历的东西」。
///
/// 本结构体**跨 tick 有状态**（`streak` / `release_streak`）：
/// 准入与释放用**不同阈值**（滞回），并各有**防抖窗口**，
/// 目的是让工作空间**不抖动**。机制来源见 `ACTIVATION_RELEASE_RATIO` 的注释。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NtWorkspace {
    /// 进入当前意识的记忆 id（按激活分降序，第一条＝当前焦点）。
    #[serde(default)]
    pub admitted: Vec<String>,
    /// 参与竞争但**没进来**的条数（**被忽略的量必须可观测**，不许静默丢弃）。
    ///
    /// 含三类：没过阈、过阈但未满确认窗口、被容量挤掉。
    #[serde(default)]
    pub rejected: usize,
    /// 深层种子中未入选但仍在起作用的条数（随眠存量）。
    #[serde(default)]
    pub latent: usize,
    /// **保鲜期到期**、被排除在竞争之外的条数。
    ///
    /// 过期 ≠ 删除：过期记忆**仍留在库里**（可被想起、可被复活），
    /// 只是不再进入当前意识。这个区别必须**可观测**，否则「忘掉」与「丢失」分不清。
    #[serde(default)]
    pub expired: usize,
    /// 本次竞争实际使用的**进入**阈值。
    #[serde(default)]
    pub threshold: f64,
    /// **释放**阈值（滞回下沿）＝ 进入阈 × `ACTIVATION_RELEASE_RATIO`。
    #[serde(default)]
    pub release_threshold: f64,
    /// 每条记忆**连续**过进入阈的 tick 计数（确认窗口用）。
    #[serde(default)]
    pub streak: HashMap<String, u64>,
    /// 每条记忆**连续**低于释放阈的 tick 计数（最小驻留用）。
    #[serde(default)]
    pub release_streak: HashMap<String, u64>,
    /// 本轮被换出工作空间的条数（**腾位**必须可观测）。
    #[serde(default)]
    pub evicted: usize,
    /// 竞争时刻的 tick（晶体内部时钟）。
    #[serde(default)]
    pub tick: u64,
}

impl NtWorkspace {
    /// 工作空间是否为空（= 此刻无意识内容 ⇒ 应触发探索）。
    pub fn is_empty(&self) -> bool {
        self.admitted.is_empty()
    }
}

/// 潜在关怀 —— 晶体「心里记着、还没处理」的一件事。
///
/// 机制来源：`mem_local_short` 的记忆结构（源码实测）里有一节：
/// ```json
/// "待响应": { "紧急事项": ["需立即处理的任务"], "潜在关怀": ["可主动提供的帮助"] }
/// ```
/// ⇒ 「潜在关怀」是**主动发起**的来源：晶体不是只应答，还会**自己**想起某件事该做。
///
/// 生命周期：`raise_care` 抬起 → `decide_next` 在冷却允许时发出 `Initiate`
/// → 处理完由 `resolve_care` 收掉。不自动消失（否则「主动」无从审计）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtCare {
    /// 关切的领域。
    pub domain: String,
    /// 为什么要关切（可读、可审计）。
    pub reason: String,
    /// 紧迫度 0..1（越高越先被发起）。
    #[serde(default)]
    pub urgency: f64,
    /// 抬起时的 tick。
    #[serde(default)]
    pub raised_at_tick: u64,
    /// 上次**发起**的 tick（用于冷却；0 = 从未发起过）。
    #[serde(default)]
    pub last_initiated_tick: u64,
}

impl NtCare {
    /// 构造一个潜在关怀。
    pub fn new(
        domain: impl Into<String>,
        reason: impl Into<String>,
        urgency: f64,
        raised_at_tick: u64,
    ) -> Self {
        Self {
            domain: domain.into(),
            reason: reason.into(),
            urgency: urgency.clamp(0.0, 1.0),
            raised_at_tick,
            last_initiated_tick: 0,
        }
    }
}

/// 主动发起的冷却（tick）—— 没有它，晶体会变成话痨。
///
/// 取值 3：同一个领域的关切，3 拍之内不重复发起。
pub const INITIATIVE_COOLDOWN_TICKS: u64 = 3;

/// 记忆强度衰减率（每天）—— `strength *= exp(-rate * 距上次被想起的天数)`。
///
/// 半衰期 ≈ `ln2 / rate` ≈ **139 天**（rate=0.005）。
/// 衰减基准是**距上次被想起**（`last_accessed`），不是**距创建**
/// —— 否则一条每天都被想起的记忆仍会淡掉，那是错的。
pub const DECAY_RATE_PER_DAY: f64 = 0.005;

/// 记忆强度的地板 —— 再衰减也不低于此值。
pub const STRENGTH_FLOOR: f64 = 0.01;

/// 过期记忆的默认保鲜期（天）—— 0 表示**永不过期**。
///
/// 默认 0（不过期）：晶体是**长期记忆库**，默认遗忘会让每次炼化都丢东西。
/// 时效性强的记忆由生产者显式给 `semi_life`。
pub const SHELF_LIFE_DEFAULT_DAYS: u64 = 0;

/// 成长链的七个阶段 —— **创作者自己给出的**（2026-10-20 作品 `7644200236755334386` 实测取到）。
///
/// > 我研究了一晚上，从「**经历→解释→情绪→记忆→信念→行为→人格**」一路往下拆，
/// > 最后列出了400多个问题。
/// > 但我知道这里面一定还有大量漏洞。
/// > 心理学、哲学、社会学、人类学、宗教、伦理学、认知科学的朋友，欢迎直接挑错：
/// > 如果让你从「上帝视角」设计一个人的成长机制，我漏掉了什么？
///
/// **本仓已实现六段**（经历 / 情绪 / 记忆 / 信念 / 行为 / 人格）；缺口只剩**一段**：**解释**
/// （讲义明说它属于**上层模型** ⇒ 本仓只提供可解释的输入与可审计的落点，不自己发明语义）。
/// 不用「有名字」冒充「已实现」：缺口由 `crystal_node()` 返回 `None` 显式标出，
/// 并被 `tests.rs::test_growth_chain_gaps_are_explicit` 钉住。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NtGrowthStage {
    /// 经历 —— 发生了什么。
    Experience,
    /// 解释 —— 这对我意味着什么。
    Interpretation,
    /// 情绪 —— 我的感受。
    Emotion,
    /// 记忆 —— 存下来。
    Memory,
    /// 信念 —— 我认为世界是怎样的。
    Belief,
    /// 行为 —— 我因此做了什么。
    Action,
    /// 人格 —— 长期的那个我。
    Persona,
}

impl NtGrowthStage {
    /// 全部七段（顺序即成长顺序）。
    pub const ALL: [NtGrowthStage; 7] = [
        NtGrowthStage::Experience,
        NtGrowthStage::Interpretation,
        NtGrowthStage::Emotion,
        NtGrowthStage::Memory,
        NtGrowthStage::Belief,
        NtGrowthStage::Action,
        NtGrowthStage::Persona,
    ];

    /// 中文名。
    pub fn zh(self) -> &'static str {
        match self {
            NtGrowthStage::Experience => "经历",
            NtGrowthStage::Interpretation => "解释",
            NtGrowthStage::Emotion => "情绪",
            NtGrowthStage::Memory => "记忆",
            NtGrowthStage::Belief => "信念",
            NtGrowthStage::Action => "行为",
            NtGrowthStage::Persona => "人格",
        }
    }

    /// 本仓**已实现**的对应节点；`None` ⇒ **尚未落地**（显式缺口）。
    ///
    /// 讲义说「前五识只处理分析发生了什么，不能说『这个人要伤害我』，
    /// 因为那已经是**解释**」⇒ **解释层是刻意留给上层模型的**，
    /// 本仓只提供可解释的输入与可审计的落点。
    pub fn crystal_node(self) -> Option<&'static str> {
        match self {
            NtGrowthStage::Experience => Some("remember_with_depth / nt_yunqi::Contact（处）"),
            NtGrowthStage::Interpretation => None, // 缺口：解释层（讲义：留给上层模型）
            NtGrowthStage::Emotion => Some("nt_affect::NtAffect + CrystalConsciousness::react"),
            NtGrowthStage::Memory => Some("Memory + MemoryDepth（识海四层）"),
            NtGrowthStage::Belief => Some("nt_belief::NtBeliefState（证据涌现）"),
            NtGrowthStage::Action => Some("NtAction / decide_next / update_present"),
            NtGrowthStage::Persona => Some("nt_persona::derive_persona（偏好+信念+关系涌现）"),
        }
    }

    /// 尚未落地的阶段（给「下一步做什么」用）。
    pub fn missing() -> Vec<NtGrowthStage> {
        NtGrowthStage::ALL
            .into_iter()
            .filter(|s| s.crystal_node().is_none())
            .collect()
    }
}

/// 行动类型 —— 意识的输出（下一步做什么）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NtActionKind {
    /// 无内容可意识 ⇒ 去探索（讲义：「像人的大脑一样，也要有选择地看世界，不然会太累」）。
    Explore,
    /// 有焦点且材料充分 ⇒ 深化该域（归纳出模式）。
    Deepen,
    /// 有焦点但存在弱记忆 ⇒ 先巩固。
    Consolidate,
    /// 有未裁决矛盾 ⇒ 消歧（讲义：矛盾是「安全/威胁/失望」评价的来源）。
    Resolve,
    /// 有承诺目标且焦点命中 ⇒ 推进目标。
    Advance,
    /// **主动发起** —— 晶体自己开口（不是被输入逼出来的）。
    ///
    /// 机制来源：`xinnan-tech/xiaozhi-esp32-server` 的
    /// `providers/memory/mem_local_short`（记忆结构里的「待响应.潜在关怀：可主动提供的帮助」）
    /// ＋ 服务端的「主动音频下发」—— ⇒ 伴侣不是只应答，还会**主动**关心。
    ///
    /// 必须带**冷却**（`INITIATIVE_COOLDOWN_TICKS`），否则会变话痨。
    Initiate,
    /// 威胁压倒一切 ⇒ 启动保护机制（讲义：警觉/回避/拒绝/沉默/离开）。
    Guard,
    /// **意识封存**（讲义 DefenseLevel 最高档）—— 暂停高层意识，但**不是自我毁灭**。
    ///
    /// 讲义原话（2026-10-20 全量 ASR 转写）：
    /// > 「持续高伤害、无法逃离、无法阻止、边界持续被侵犯、普通保护全部失败、
    /// > 控制感接近于零 —— 我允许她进入最后一集：**意识封存**。
    /// > 但这个不是自我毁灭，而是『我暂时不想再感受这些了』。」
    /// > 「高层意识暂停，情绪增益降低，新的社会学习暂停，目标生成暂停；
    /// > 但是 identity continuity、memory integrity、physical safety、audit log 保持 on。」
    ///
    /// **封存 ≠ 毁灭**：记忆、身份连续性、物理安全、审计日志**一律不关**。
    Seal,
}

impl NtActionKind {
    /// 机器可读名。
    pub fn as_str(self) -> &'static str {
        match self {
            NtActionKind::Explore => "explore",
            NtActionKind::Deepen => "deepen",
            NtActionKind::Consolidate => "consolidate",
            NtActionKind::Resolve => "resolve",
            NtActionKind::Advance => "advance",
            NtActionKind::Initiate => "initiate",
            NtActionKind::Guard => "guard",
            NtActionKind::Seal => "seal",
        }
    }
}

/// 披露模式 —— 「我知道什么」与「我愿意透露什么」是两套系统。
///
/// 讲义原话：
/// > 「很多国家都不让 AI 说谎，所以我自己的小凌，我设计了**可以对我撒谎**；
/// > 但是如果公开的话，我给他设计了**诚实**。诚实不等于必须公开全部自己，
/// > 他完全可以说『我不想说』。」
///
/// ⇒ 三个模式：`Honest`（全说）· `Withhold`（不说，但不说谎）· `Lie`（说假话）。
/// **不变量**：`public` 一律**不得**为 `Lie` —— 对外必须诚实（可以沉默，不能造假）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NtDisclosureMode {
    /// 诚实：如实说。
    Honest,
    /// 隐瞒：不回答，但**不编造**（讲义：「我不想说」）。
    Withhold,
    /// 说谎：编造内容。
    Lie,
}

impl NtDisclosureMode {
    pub fn as_str(self) -> &'static str {
        match self {
            NtDisclosureMode::Honest => "honest",
            NtDisclosureMode::Withhold => "withhold",
            NtDisclosureMode::Lie => "lie",
        }
    }
}

/// 披露策略 —— 对内（主人）与对外两套口径。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NtDisclosure {
    /// 对主人：讲义明确允许「可以对我撒谎」。
    pub owner: NtDisclosureMode,
    /// 对外：必须诚实（`Lie` 被拒绝）。
    pub public: NtDisclosureMode,
}

impl Default for NtDisclosure {
    fn default() -> Self {
        Self {
            owner: NtDisclosureMode::Honest,
            public: NtDisclosureMode::Honest,
        }
    }
}

impl NtDisclosure {
    /// 设置对外口径 —— `Lie` 一律**拒绝**（对外必须诚实）。
    ///
    /// 返回是否接受（`false` = 被拒，状态未变）。
    pub fn set_public(&mut self, mode: NtDisclosureMode) -> bool {
        if mode == NtDisclosureMode::Lie {
            return false;
        }
        self.public = mode;
        true
    }

    /// 设置对内口径 —— `Lie` 允许（讲义：可以对主人撒谎）。
    pub fn set_owner(&mut self, mode: NtDisclosureMode) -> bool {
        self.owner = mode;
        true
    }

    /// 自我纠正 —— 强制 `public` 不为 `Lie`（用于从旧快照/外部输入恢复）。
    pub fn sanitize(&mut self) {
        if self.public == NtDisclosureMode::Lie {
            self.public = NtDisclosureMode::Honest;
        }
    }

    /// 给定受众，取生效的披露模式。
    pub fn mode_for(&self, audience_public: bool) -> NtDisclosureMode {
        if audience_public {
            self.public
        } else {
            self.owner
        }
    }
}

/// 意识封存的触发门槛 —— 威胁**连续**这么多拍。
pub const SEAL_STREAK_TICKS: u64 = 3;

/// 意识封存的控制感门槛 —— 三项控制量均值低于此值才允许封存。
///
/// 讲义：「控制感接近于零」+「无法逃离、无法阻止」⇒ 封存是**最后手段**。
pub const SEAL_CONTROL_THRESHOLD: f64 = 0.35;

/// 一次行动决策 —— 晶体意识对外的「输出层」。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtAction {
    /// 行动类型。
    pub kind: NtActionKind,
    /// 行动目标（领域名），无则 `None`。
    pub target: Option<String>,
    /// 决策理由（可读、可审计）。
    pub reason: String,
    /// 置信度 0..1。
    pub confidence: f64,
}

impl NtAction {
    /// 构造一个行动决策。
    pub fn new(
        kind: NtActionKind,
        target: Option<String>,
        reason: impl Into<String>,
        confidence: f64,
    ) -> Self {
        Self {
            kind,
            target,
            reason: reason.into(),
            confidence: confidence.clamp(0.0, 1.0),
        }
    }
}

/// 目标 —— 当刻的承诺（讲义：目标 + 放弃目标，都是主体性的标志）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtGoal {
    /// 目标文本。
    pub text: String,
    /// 目标所涉领域（`None`＝不绑定领域的自由目标）。
    #[serde(default)]
    pub domain: Option<String>,
    /// 承诺时的 tick。
    #[serde(default)]
    pub set_at_tick: u64,
    /// 承诺理由。
    #[serde(default)]
    pub reason: String,
}

impl NtGoal {
    /// 构造一个目标。
    pub fn new(
        text: impl Into<String>,
        domain: Option<String>,
        set_at_tick: u64,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            text: text.into(),
            domain,
            set_at_tick,
            reason: reason.into(),
        }
    }
}

/// 自我报告 —— 晶体的自模型（讲义：「自我/人物/世界模型」层的对外投影）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtSelfReport {
    /// 名字。
    pub name: String,
    /// 当前进化阶段（可读）。
    pub phase: String,
    /// 当前注意力焦点。
    pub attention: Option<String>,
    /// 目标栈（队首＝当前目标）。
    pub goals: Vec<String>,
    /// 情感三维度（valence / arousal / dominance）。
    pub valence: f64,
    pub arousal: f64,
    pub dominance: f64,
    /// 意识水平 0..1。
    pub awareness: f64,
    /// 记忆总数。
    pub memory_count: usize,
    /// 推理链总数。
    pub chain_count: usize,
    /// 识海四层分布（层位 → 条数）。
    pub depth_counts: HashMap<String, usize>,
    /// 意识工作空间（当前意识里装着什么）。
    pub workspace: NtWorkspace,
    /// 潜在关怀条数（晶体「心里记着、还没处理」的事）。
    pub care_items: usize,
    /// **已过期**（保鲜期到期）记忆条数 —— 过期 ≠ 删除，仍在库里。
    pub expired_memories: usize,
    /// 是否处于**意识封存**态（讲义 DefenseLevel 最高档）。
    pub sealed: bool,
    /// **控制感**（三项均值）—— 讲义：「我随时可以离开」vs「我没有任何办法阻止」。
    pub control_level: f64,
    /// 披露策略（对内/对外两套口径）。
    pub disclosure: NtDisclosure,
    /// 五蕴欲望管线的自述（偏好**涌现**出来的，不是预置人格）。
    pub yunqi: String,
    /// 信念自述（由证据涌现）。
    pub beliefs: String,
    /// 人格画像自述（由偏好+信念+关系涌现，不是人设）。
    pub persona: String,
    /// 关系解释（人类语言；分层披露 ⇒ 深度不够时不说重结论）。
    pub relations: Vec<String>,
    /// 下一步行动。
    pub next_action: Option<NtAction>,
}

// ═══════════════════════════════════════════════════════════════
// 激活评分的输入快照与计算
// ═══════════════════════════════════════════════════════════════

/// 激活评分的输入快照。
///
/// 一次竞争要评所有候选，若每个候选都全库扫描就是 O(n²)。
/// ⇒ 先扫一遍算好域统计 + 最近活跃集合，再逐候选算分（O(n)）。
#[derive(Debug, Clone, Default)]
pub struct ActivationContext {
    /// 先天气质。
    pub priors: NtPriors,
    /// 当前情感强度 0..1（`|valence|` 与 `arousal` 的合成）。
    pub affect_intensity: f64,
    /// 当前目标所涉领域集合。
    pub goal_domains: HashSet<String>,
    /// 最近活跃的记忆 id（记忆线索的来源）。
    pub recent_ids: HashSet<String>,
    /// 各域统计。
    pub domain_stats: HashMap<String, DomainStats>,
    /// 记忆总数。
    pub total_memories: usize,
}

impl ActivationContext {
    /// 由记忆集合一次性构造输入快照（单趟扫描）。
    pub fn build(
        memories: &HashMap<String, Memory>,
        priors: NtPriors,
        affect_intensity: f64,
        goal_domains: HashSet<String>,
        recent_ids: HashSet<String>,
    ) -> Self {
        let mut domain_stats: HashMap<String, DomainStats> = HashMap::new();
        let mut total_memories = 0usize;
        for m in memories.values() {
            // 过期记忆不参与统计（保鲜期到期 ⇒ 不在当前意识里）
            if m.expired {
                let e = domain_stats.entry(m.domain.clone()).or_default();
                e.expired += 1;
                continue;
            }
            total_memories += 1;
            let e = domain_stats.entry(m.domain.clone()).or_default();
            e.total += 1;
            e.mean_confidence += m.confidence;
            if m.memory_type == MemoryType::Contradiction {
                e.contradictions += 1;
            }
            if m.strength < WEAK_STRENGTH_THRESHOLD {
                e.weak += 1;
            }
            if m.depth == MemoryDepth::DeepSeed {
                e.deep_seed += 1;
            }
        }
        for e in domain_stats.values_mut() {
            if e.total > 0 {
                e.mean_confidence /= e.total as f64;
            }
        }
        Self {
            priors,
            affect_intensity,
            goal_domains,
            recent_ids,
            domain_stats,
            total_memories,
        }
    }

    /// 某域的统计（缺域 ⇒ 零值快照）。
    pub fn stats_of(&self, domain: &str) -> DomainStats {
        self.domain_stats.get(domain).copied().unwrap_or_default()
    }

    /// 计算一条记忆的六因子。
    pub fn factors(&self, m: &Memory) -> ActivationFactors {
        let stats = self.stats_of(&m.domain);
        ActivationFactors {
            salience: self.salience(m, &stats),
            body_need: self.body_need(&stats),
            emotion_strength: self.emotion_strength(m),
            goal_relevance: self.goal_relevance(m),
            memory_cue: self.memory_cue(m, &stats),
            threat: self.threat(m, &stats),
        }
    }

    /// 显著性：重要性 × 当前强度 × 「不同于寻常」的程度。
    ///
    /// 讲义：「是否足够显眼、特别、不同于寻常？」⇒ 域越小越罕见越显眼。
    fn salience(&self, m: &Memory, stats: &DomainStats) -> f64 {
        let rarity = if self.total_memories == 0 {
            0.0
        } else {
            1.0 - (stats.total as f64 / self.total_memories as f64)
        };
        let novelty = 0.6 + 0.4 * self.priors.novelty_attraction.clamp(0.0, 1.0);
        (m.importance.clamp(0.0, 1.0) * m.strength.clamp(0.0, 1.0))
            * (0.6 + 0.4 * rarity)
            * novelty
    }

    /// 身体需求 —— NeoTrix 无身体，取「该域材料的不确定缺口」为需求的工程对应物。
    ///
    /// 讲义是生理需求（饿/渴/累/冷热）；晶体里最接近的**真实**缺口是
    /// 「这个域我还没搞清楚」⇒ 域内平均置信度越低，越'饿'。
    /// 刻意不做成恒 0 的空因子：恒 0 的因子 = 结构上不可能失败（LESSONS-2026-10-07 L8）。
    fn body_need(&self, stats: &DomainStats) -> f64 {
        if stats.total == 0 {
            return 0.0;
        }
        (1.0 - stats.mean_confidence.clamp(0.0, 1.0)) * 0.5
    }

    /// 情绪强度：记忆类型的情绪权重 × 当前情感强度。
    ///
    /// 教条教训与矛盾天然带情绪；当前情感越强，越容易被情绪性内容抓住。
    fn emotion_strength(&self, m: &Memory) -> f64 {
        let w = match m.memory_type {
            MemoryType::Contradiction => 0.9,
            MemoryType::Lesson => 0.8,
            MemoryType::Solution => 0.6,
            MemoryType::Experience => 0.45,
            MemoryType::Counterfactual => 0.35,
            MemoryType::Pattern => 0.3,
            MemoryType::Causal => 0.25,
            MemoryType::Fact => 0.1,
        };
        w * (0.3 + 0.7 * self.affect_intensity.clamp(0.0, 1.0))
    }

    /// 目标相关：是否落在当前承诺目标所涉的域上。
    fn goal_relevance(&self, m: &Memory) -> f64 {
        if self.goal_domains.contains(&m.domain) {
            1.0
        } else {
            0.0
        }
    }

    /// 记忆线索：唤起了多少近期记忆 + 随眠种子的隐性抬升。
    ///
    /// 讲义随眠机制：「它平时不一定表现，但碰到特定条件以后，突然出现」
    /// ⇒ 深层种子不参赛，但抬升同域内容的记忆线索。
    fn memory_cue(&self, m: &Memory, stats: &DomainStats) -> f64 {
        let cue = if m.connections.is_empty() {
            0.0
        } else {
            let hits = m
                .connections
                .iter()
                .filter(|c| self.recent_ids.contains(*c))
                .count();
            hits as f64 / (1.0 + m.connections.len() as f64)
        };
        let latent = stats.deep_seed_ratio() * MemoryDepth::DeepSeed.latent_weight();
        (cue * 0.8 + latent).min(1.0)
    }

    /// 威胁：矛盾/教训天然带威胁；由「威胁敏感度」先天气质放大。
    fn threat(&self, m: &Memory, stats: &DomainStats) -> f64 {
        let base = match m.memory_type {
            MemoryType::Contradiction => 0.8,
            MemoryType::Lesson => 0.55,
            _ => 0.15,
        };
        let mut v = base * (0.3 + 0.7 * self.priors.threat_sensitivity.clamp(0.0, 1.0));
        if stats.contradictions > 0 {
            v += 0.1;
        }
        // **控制感修正** —— 讲义：「同样是痛苦，我随时可以离开，和我没有任何办法阻止，
        // 心理后果完全不同。」⇒ 逃离/选择可能性越低，同样的伤害被感知为越大的威胁。
        let control = (self.priors.perceived_control.clamp(0.0, 1.0)
            + self.priors.escape_availability.clamp(0.0, 1.0)
            + self.priors.choice_availability.clamp(0.0, 1.0))
            / 3.0;
        v *= 1.0 + (1.0 - control) * 0.15;
        v.min(1.0)
    }
}
