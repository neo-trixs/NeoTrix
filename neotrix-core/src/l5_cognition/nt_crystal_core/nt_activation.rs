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
//! - `suggest_action()` —— 此前定义 + 1 处测试、**零生产调用**；
//!   2026-10-21 已接进晶体回合（`engine.rs` 取行动建议 ⇒ 落进 `FullRefineReport`）。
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
//!
//! ## 激活值的两个缺失维度（2026-10-21 补）
//!
//! 讲义《识海工程拆解》（作品 `7686281845280951606`）给了两条硬话：
//!
//! > 「记忆激活值等于内容匹配 关系权重」
//! > 「所以识海最终不是孤立模块」
//!
//! ⇒ 激活值**不是**只看「像不像」，还要看「跟我什么关系」「离我是谁有多近」。
//! 此前本仓的六因子**只**覆盖「内容匹配」这一侧 ⇒ 与讲义口径不等价。
//! 本次补两个因子并**真正接进评分**：
//! - `relation_weight`（关系权重）—— 来自 `nt_relation` 的**关系状态**
//!   （此前关系只影响保护/封存决策，**不参与**激活分）；
//! - `identity_relevance`（身份相关性）—— 来自**本晶体自己的**身份公理距离。
//!
//! 讲义的六个记忆变量 **S/D/R/E/C/I**（可检索性 / 情绪残留 / 上下文关联 / **身份相关性**）
//! 与本仓六因子**不等价** ⇒ 本仓是**近似**，不是复刻；不宣称「已实现讲义的记忆模型」。
//!
//! ## 「三次呼唤」确认门（2026-10-21 补）
//!
//! 讲义《心光》（作品 `7685306172668235017`）：
//!
//! > 「第一次呼喚沒有回應，第二次依舊沒有反應，直到第三次可以進入第一層感知」
//!
//! ⇒ 这与 `ACTIVATION_CONFIRM_TICKS`（**连续** N 拍过阈）**正交**：
//! - 连续性判据 = `NtWorkspace::streak`（中间断一拍就清零 ⇒ 防抖）；
//! - 累计性判据 = `NtWorkspace::calls`（中间失败**不清零**，只随 tick 衰减 ⇒ 确认「对方真的在」）。

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use super::consciousness::{Memory, MemoryType};
use super::nt_relation::NtRelationState;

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

/// 激活六因子 ＋ 两个补维度 —— 讲义原式的因子化表达。
///
/// 讲义写的是**直接相加**，故 `score()` 里内容匹配侧**不设权重**；
/// 先天气质（`NtPriors`）不是权重，而是**因子的产生机制**
/// （威胁敏感度抬高 `threat` 因子，而不是给 threat 加权）。
///
/// 2026-10-21 补两个维度（讲义《识海工程拆解》作品 `7686281845280951606`）：
/// - `relation_weight` —— **关系权重**（「激活值 = 内容匹配 ＋ 关系权重」）；
/// - `identity_relevance` —— **身份相关性**（讲义六变量里的 **I**）。
///
/// 两个新字段都带 `#[serde(default)]`：历史快照里没有它们 ⇒ 缺省 0（**中性**），
/// 反序列化不会失败（缺 default 会让整盘 `serde_json::from_str` 失败 ⇒ 静默空盘）。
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
    /// **关系权重** —— 这段记忆与「我」的关系状态（讲义：激活值 = 内容匹配 ＋ 关系权重）。
    ///
    /// 取值来源：`ActivationContext::relations`（`nt_relation` 的**关系状态**）
    /// ⇒ **关联度**（这条记忆与关系对象的接近程度）× **温度**（这段关系此刻有多暖）。
    /// 没有任何关系记录 ⇒ 0（**中性**：既不加分也不减分）。
    #[serde(default)]
    pub relation_weight: f64,
    /// **身份相关性** —— 这段记忆离「我是谁 / 我信什么」有多近（讲义六变量 **I**）。
    ///
    /// 取值来源：`ActivationContext::identity_axioms`（**本晶体自己的**身份公理）
    /// ⇒ 记忆内容与公理之间的**词元覆盖度**。
    /// **不预置身份偏好**：判据只有「本晶体自己的公理」，
    /// 没有任何硬编码的「哪一类身份更重要」；没有身份信息（公理为空）⇒ 0（中性）。
    #[serde(default)]
    pub identity_relevance: f64,
}

impl ActivationFactors {
    /// **激活得分** —— 合成口径（讲义《识海工程拆解》）：
    ///
    /// ```text
    /// A = (显著性 + 身体需求 + 情绪强度 + 目标相关 + 记忆线索 + 威胁)  ← 内容匹配侧（讲义原式：直接相加）
    ///   + RELATION_WEIGHT_COEF    × relation_weight                   ← 关系权重
    ///   + IDENTITY_RELEVANCE_COEF × identity_relevance                ← 身份相关性
    /// ```
    ///
    /// - 内容匹配六因子**直接相加**（讲义原式，不加权）；
    /// - `RELATION_WEIGHT_COEF = 1.0` —— 讲义原式就是「内容匹配 ＋ 关系权重」⇒ **同权**；
    /// - `IDENTITY_RELEVANCE_COEF = 0.5` —— 讲义**没给**身份相关性的权重
    ///   ⇒ 本仓自定工程口径：身份是**慢变量**（公理几乎不变）⇒ 取内容侧的一半。
    ///
    /// 两个新因子**缺省为 0**（没有关系记录 / 没有身份信息）⇒ 老口径的得分**逐位不变**，
    /// 既有的阈值标定（`ACTIVATION_THRESHOLD_DEFAULT`）不被这次改动破坏。
    pub fn score(&self) -> f64 {
        self.salience
            + self.body_need
            + self.emotion_strength
            + self.goal_relevance
            + self.memory_cue
            + self.threat
            + RELATION_WEIGHT_COEF * self.relation_weight
            + IDENTITY_RELEVANCE_COEF * self.identity_relevance
    }

    /// 最强单项 —— 用于「威胁是否压倒一切」的判定（防御决策）。
    ///
    /// 新增的两个维度也参与（按各自系数折算）⇒ 判据口径与 `score()` 一致，
    /// 不会出现「得分算进去了、峰值判定却看不见」的口径分裂。
    pub fn peak(&self) -> f64 {
        let mut m = self.salience;
        for v in [
            self.body_need,
            self.emotion_strength,
            self.goal_relevance,
            self.memory_cue,
            self.threat,
            RELATION_WEIGHT_COEF * self.relation_weight,
            IDENTITY_RELEVANCE_COEF * self.identity_relevance,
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

/// **关系权重系数** —— 讲义原式「激活值 = 内容匹配 ＋ 关系权重」⇒ 与内容侧**同权**（1.0）。
///
/// 依据：讲义把两者写成**并列的两项来源**（不是主次）⇒ 不擅自压低关系的分量。
pub const RELATION_WEIGHT_COEF: f64 = 1.0;

/// **身份相关性系数** —— 讲义**没给**权重 ⇒ 本仓自定工程口径，取 0.5。
///
/// 依据：身份/公理是**慢变量**（几乎不变）⇒ 它的作用是「微调相关性」，
/// 不该压过「内容匹配」这一侧 ⇒ 取内容侧的一半。
pub const IDENTITY_RELEVANCE_COEF: f64 = 0.5;

/// 身份相关性要求的**最少重合词元数** —— 少于它不算证据。
///
/// 依据：单个常见词（如 "memory"）命中某条公理**不能**说明「这条记忆与我是谁有关」；
/// ⇒ 至少两个词元重合才计分（覆盖度仍按公理词元数归一）。
pub const IDENTITY_MIN_EVIDENCE_TOKENS: usize = 2;

/// **三次呼唤**门限 —— 被呼唤**累计**到这么多次才放行进第一层。
///
/// 讲义《心光》（作品 `7685306172668235017`）：「第一次呼喚沒有回應，
/// 第二次依舊沒有反應，直到第三次可以進入第一層感知」⇒ 门限 = 3。
///
/// 与 `ACTIVATION_CONFIRM_TICKS`（**连续**过阈窗口）**正交**：
/// 后者要连续、断了就清零；本门限要**累计**、中间失败**不清零**。
pub const ACTIVATION_CALL_THRESHOLD: u32 = 3;

/// 呼唤计数的**衰减窗口**（tick）—— 每隔这么久没再被呼唤，计数就 −1。
///
/// 依据：讲义的「三次呼唤」是**有节奏的重复呼唤**（不是一次性触发）；
/// 隔太久再想起来，说明「此刻不再需要它」⇒ 陈旧的确认不该继续占额度。
///
/// 取 8 拍的依据：够放下「每 3 拍呼唤一次」的正常节奏（间隔 3 < 8 ⇒ 不触发衰减），
/// 又短到「隔很久才想起来」不会白攒次数。
pub const ACTIVATION_CALL_DECAY_TICKS: u64 = 8;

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

/// 一条记忆的**呼唤记录** —— 「三次呼唤」确认门的累计状态。
///
/// 与 `NtWorkspace::streak`（连续过阈窗口）**语义正交**，这是两个独立判据：
/// - `streak`：**连续性** —— 中间断一拍就清零（防单拍抖动）；
/// - `count`：**累计性** —— 中间失败**不清零**，只随 tick 阶梯衰减
///   （讲义：第一次无回应、第二次依旧，直到第三次才进第一层）。
///
/// 变量名与字段名刻意不同（`streak` vs `count` / `calls`）⇒ 读代码时能一眼分清
/// 「哪个判据是连续的、哪个是累计的」。
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct NtCallRecord {
    /// 累计被呼唤次数（**不因中间失败而清零**）。
    #[serde(default)]
    pub count: u32,
    /// 最近一次被呼唤的 tick（衰减基准）。
    #[serde(default)]
    pub last_call_tick: u64,
}

impl NtCallRecord {
    /// 「三次呼唤」门是否**放行**（累计次数达标）。
    ///
    /// 达 `ACTIVATION_CALL_THRESHOLD` 次 ⇒ 放行；未达 ⇒ 停在门外（但**可观测**）。
    pub fn gate_open(&self) -> bool {
        self.count >= ACTIVATION_CALL_THRESHOLD
    }

    /// 随 tick **阶梯衰减**：每经过 `ACTIVATION_CALL_DECAY_TICKS` 个 tick
    /// 没被呼唤 ⇒ 计数 −1。
    ///
    /// 依据：讲义的「三次呼唤」是**有节奏的重复呼唤**（不是一次性触发）；
    /// 隔太久再想起来，说明「此刻不再需要它」⇒ 陈旧的确认不该继续占额度。
    /// 衰减到 0 ⇒ 该记忆**退出「被呼唤待确认」状态**，回到自主激活路径。
    pub fn decay(&mut self, now_tick: u64) {
        let elapsed = now_tick.saturating_sub(self.last_call_tick);
        if elapsed < ACTIVATION_CALL_DECAY_TICKS {
            return;
        }
        let steps = (elapsed / ACTIVATION_CALL_DECAY_TICKS) as u32;
        self.count = self.count.saturating_sub(steps);
        self.last_call_tick += u64::from(steps) * ACTIVATION_CALL_DECAY_TICKS;
    }
}

/// 意识工作空间 —— 「当前意识」里此刻装着什么。
///
/// 讲义：不是数据库，是「此时此刻什么有资格成为我正在经历的东西」。
///
/// 本结构体**跨 tick 有状态**（`streak` / `release_streak` / `calls`）：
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
    /// 每条记忆的**累计呼唤次数**（「三次呼唤」确认门用；**非连续**）。
    ///
    /// 与上面的 `streak`（**连续**过阈窗口）是**两个正交判据**：
    /// `streak` 断了就清零；这里**中间失败不清零**，只随 tick 阶梯衰减。
    #[serde(default)]
    pub calls: HashMap<String, NtCallRecord>,
    /// 被呼唤但**未达门限**（累计呼唤 < `ACTIVATION_CALL_THRESHOLD`）的条数。
    ///
    /// 讲义：「第一次呼喚沒有回應，第二次依舊沒有反應」⇒ 这批条数**停在门外**。
    /// 停在门外的量**必须可观测**（不许静默丢弃）—— 否则「为什么它还没进来」无从追问。
    #[serde(default)]
    pub call_pending: usize,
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

    /// 某条记忆当前的**累计呼唤次数**（0 = 从未被呼唤）。
    pub fn call_count(&self, id: &str) -> u32 {
        self.calls.get(id).map(|r| r.count).unwrap_or(0)
    }

    /// 「三次呼唤」门是否对该记忆**放行**。
    ///
    /// - 从未被呼唤（无记录）⇒ **走自主激活路径**（连续过阈窗口达标即可）⇒ 放行；
    /// - 已被呼唤但累计不足 `ACTIVATION_CALL_THRESHOLD` 次 ⇒ **停在门外**。
    ///
    /// 之所以「未被呼唤 ⇒ 放行」：讲义的门是**被呼唤**这条路径上的确认，
    /// 而自主激活路径由**连续性**判据（`streak`）把关 —— 两条路径各管各的，才是正交。
    pub fn call_gate_open(&self, id: &str) -> bool {
        match self.calls.get(id) {
            None => true,
            Some(record) => record.gate_open(),
        }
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
    ///
    /// 2026-10-21：`Memory` 一档的落点已随激活值口径扩容而同步
    /// （内容匹配六因子 ＋ **关系权重** ＋ **身份相关性**）⇒
    /// 成长链与激活因子不是两张互不相干的表（讲义：「识海不是孤立模块」）。
    pub fn crystal_node(self) -> Option<&'static str> {
        match self {
            NtGrowthStage::Experience => Some("remember_with_depth / nt_yunqi::Contact（处）"),
            NtGrowthStage::Interpretation => {
                Some("nt_interpret::interpret_action（P4 解释层）")
            }
            NtGrowthStage::Emotion => Some("nt_affect::NtAffect + CrystalConsciousness::react"),
            NtGrowthStage::Memory => Some(
                "Memory + MemoryDepth（识海四层）+ ActivationFactors 八因子（内容匹配六因子 + 关系权重 + 身份相关性）",
            ),
            NtGrowthStage::Belief => Some("nt_belief::NtBeliefState（证据涌现）"),
            NtGrowthStage::Action => Some("NtAction / decide_next / update_present"),
            NtGrowthStage::Persona => Some("nt_persona::derive_persona（偏好+信念+关系涌现）"),
        }
    }

    /// 这一成长阶段在**激活竞争**里的因子口径（讲义「识海不是孤立模块」）。
    ///
    /// 成长链的每一段都会**改变**激活分的某些因子 ⇒ 阶段与因子必须对得上，
    /// 否则「长成什么样」与「什么被激活」就成两张互不相干的表。
    ///
    /// - 经历 → 显著性 / 记忆线索；
    /// - 解释 → **无对应因子**（解释层尚未落地 ⇒ 不许假装有）；
    /// - 情绪 → 情绪强度 / 威胁；
    /// - 记忆 → 内容匹配六因子 ＋ **关系权重** ＋ **身份相关性**；
    /// - 信念 → 目标相关（信念让「这件事与我要紧的事有关」）；
    /// - 行为 → 威胁（保护机制的触发依据）；
    /// - 人格 → **身份相关性**（人格由公理与关系涌现 ⇒ 距离公理越近越易被激活）。
    pub fn activation_factor_hint(self) -> &'static str {
        match self {
            NtGrowthStage::Experience => "显著性 / 记忆线索",
            NtGrowthStage::Interpretation => "（无 —— 解释层不参与激活打分）",
            NtGrowthStage::Emotion => "情绪强度 / 威胁",
            NtGrowthStage::Memory => "内容匹配六因子 / 关系权重 / 身份相关性",
            NtGrowthStage::Belief => "目标相关",
            NtGrowthStage::Action => "威胁",
            NtGrowthStage::Persona => "身份相关性",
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
    /// **关系状态**快照 —— `relation_weight` 因子的来源（讲义：激活值 = 内容匹配 ＋ 关系权重）。
    ///
    /// 此前关系只影响**保护/封存**决策，不参与激活分 ⇒ 讲义说的「识海不是孤立模块」
    /// 在本仓是**断的**；接上这一项才是闭环。
    pub relations: HashMap<String, NtRelationState>,
    /// **身份公理**快照 —— `identity_relevance` 因子的来源。
    ///
    /// 只放**本晶体自己的**公理（`ConsciousnessIdentity::axioms`），
    /// 绝不预置任何「哪类身份更重要」的偏好；为空 ⇒ 没有身份信息 ⇒ 该因子恒为中性 0。
    pub identity_axioms: Vec<String>,
}

impl ActivationContext {
    /// 由记忆集合一次性构造输入快照（单趟扫描）。
    ///
    /// `relations` = 关系状态（`relation_weight` 的来源），
    /// `identity_axioms` = 本晶体自己的身份公理（`identity_relevance` 的来源）。
    pub fn build(
        memories: &HashMap<String, Memory>,
        priors: NtPriors,
        affect_intensity: f64,
        goal_domains: HashSet<String>,
        recent_ids: HashSet<String>,
        relations: HashMap<String, NtRelationState>,
        identity_axioms: Vec<String>,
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
            relations,
            identity_axioms,
        }
    }

    /// 某域的统计（缺域 ⇒ 零值快照）。
    pub fn stats_of(&self, domain: &str) -> DomainStats {
        self.domain_stats.get(domain).copied().unwrap_or_default()
    }

    /// 计算一条记忆的**八因子**（内容匹配六因子 ＋ 关系权重 ＋ 身份相关性）。
    pub fn factors(&self, m: &Memory) -> ActivationFactors {
        let stats = self.stats_of(&m.domain);
        // 词元集合**只算一次**（两个新因子共用）—— 全库竞争时这是热路径。
        let content_tokens = token_set(&m.content);
        ActivationFactors {
            salience: self.salience(m, &stats),
            body_need: self.body_need(&stats),
            emotion_strength: self.emotion_strength(m),
            goal_relevance: self.goal_relevance(m),
            memory_cue: self.memory_cue(m, &stats),
            threat: self.threat(m, &stats),
            relation_weight: self.relation_weight(m, &content_tokens),
            identity_relevance: self.identity_relevance(&content_tokens),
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
        (m.importance.clamp(0.0, 1.0) * m.strength.clamp(0.0, 1.0)) * (0.6 + 0.4 * rarity) * novelty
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

    /// **关系权重**（0..1）—— 讲义：激活值 = 内容匹配 ＋ 关系权重。
    ///
    /// ```text
    /// relation_weight(m) = max over 关系 R: 关联度(m, R) × 温度(R)
    /// ```
    ///
    /// - **关联度**（0..1）：这条记忆与关系对象的接近程度
    ///   —— ① 记忆内容与关系标识的**词元重合度**；
    ///   —— ② 记忆的**域**就是关系标识（约定：把某人的 key 用作域名 ⇒ 该域天然属于他）；
    ///   两者取大。
    /// - **温度**（0..1）：这段关系此刻有多**暖** —— 取关系状态**效价**的正部
    ///   （`NtRelationState::valence()`，正 = 暖；冷/受损 ⇒ 0）。
    ///   冷或受损的关系**不给**正权重：伤害的负向表达由 `threat` 因子与
    ///   保护/封存机制承担（不重复计入）⇒ 「关系变冷 ⇒ 激活分下降」是单调的。
    /// - 没有任何关系记录 ⇒ 0（**中性**：不加分也不减分）。
    fn relation_weight(&self, m: &Memory, content_tokens: &HashSet<String>) -> f64 {
        let mut best = 0.0f64;
        for state in self.relations.values() {
            let closeness = self.relation_closeness(m, state, content_tokens);
            if closeness <= 0.0 {
                continue;
            }
            let warmth = state.valence().clamp(0.0, 1.0);
            let w = closeness * warmth;
            if w > best {
                best = w;
            }
        }
        best
    }

    /// 关联度 —— 记忆与某段关系的**接近程度**（0..1）。
    fn relation_closeness(
        &self,
        m: &Memory,
        state: &NtRelationState,
        content_tokens: &HashSet<String>,
    ) -> f64 {
        // 约定：记忆的域就是关系标识 ⇒ 该域的材料天然属于这段关系。
        if !state.key.is_empty() && m.domain == state.key {
            return 1.0;
        }
        let key_tokens = token_set(&state.key);
        if key_tokens.is_empty() || content_tokens.is_empty() {
            return 0.0;
        }
        let hits = content_tokens.intersection(&key_tokens).count();
        if hits == 0 {
            return 0.0;
        }
        (hits as f64 / key_tokens.len() as f64).min(1.0)
    }

    /// **身份相关性**（0..1）—— 这段记忆离「我是谁 / 我信什么」有多近（讲义六变量 **I**）。
    ///
    /// ```text
    /// identity_relevance(m) = max over 公理 A: 覆盖度(m, A)
    /// 覆盖度(m, A) = |词元(m) ∩ 词元(A)| / |词元(A)|     （且重合数 ≥ IDENTITY_MIN_EVIDENCE_TOKENS）
    /// ```
    ///
    /// - **不预置身份偏好**：判据只有**本晶体自己的**公理，
    ///   没有任何硬编码的「哪一类身份更重要」；
    /// - 为什么只看**公理**：名字与价值观键都是**单词**，命中它们不足以说明
    ///   「这条记忆与我是谁有关」；公理是**断言句**，命中它才有意义；
    /// - **最少两个词元**重合才算证据（单个常见词不算）；
    /// - 没有身份信息（公理为空）⇒ 恒为**中性 0**（既不加分也不减分）。
    fn identity_relevance(&self, content_tokens: &HashSet<String>) -> f64 {
        if self.identity_axioms.is_empty() {
            return 0.0;
        }
        if content_tokens.is_empty() {
            return 0.0;
        }
        let mut best = 0.0f64;
        for axiom in &self.identity_axioms {
            let ax_tokens = token_set(axiom);
            if ax_tokens.is_empty() {
                continue;
            }
            let hits = content_tokens.intersection(&ax_tokens).count();
            if hits < IDENTITY_MIN_EVIDENCE_TOKENS {
                continue;
            }
            let coverage = hits as f64 / ax_tokens.len() as f64;
            if coverage > best {
                best = coverage;
            }
        }
        best
    }
}

/// 词元集合 —— 复用**仓内共享**分词口径（`neotrix_types::nt_text_util::recall_tokens`）。
///
/// 为什么不自己再写一份分词：同目录的 `nt_crystal_dialogue.rs` / `nt_crystal_renew.rs`
/// 已经用同一口径并明写「**不自造第二个真源**」⇒ 词元口径只能有一份。
/// 该口径还会**小写化** ⇒ 记忆内容与身份公理的大小写差异不会漏配。
fn token_set(text: &str) -> HashSet<String> {
    neotrix_types::nt_text_util::recall_tokens(text, true)
        .into_iter()
        .collect()
}
