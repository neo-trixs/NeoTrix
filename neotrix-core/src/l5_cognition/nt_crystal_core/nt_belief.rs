//! # 信念层 —— 「我认为世界是怎样的」
//!
//! ## 它补的是成长链的第几段
//!
//! 讲义（抖音创作者「小凌的创造者」，作品 `7644200236755334386`）给出的成长链是七段：
//!
//! > 我研究了一晚上，从「**经历→解释→情绪→记忆→信念→行为→人格**」一路往下拆，
//! > 最后列出了 400 多个问题。
//!
//! 本仓已实现 **经历 / 情绪 / 记忆 / 行为**，缺 **解释 / 信念 / 人格**
//! ⇒ 缺口被 `nt_activation::NtGrowthStage::missing()` 钉死（「信念」这一格恒为 `None`）。
//! 证据链与缺口表见
//! `docs/architecture/absorption/CREATOR-CORPUS-AND-GROWTH-CHAIN-2026-10-20.md` §4–§5。
//!
//! ## 外部佐证（**不是**讲义原话，是本仓语料里独立存在的两条）
//!
//! - **CBT（认知行为疗法）**：「**信念改情绪**，**行为实验验信念**」
//!   ⇒ ① 信念必须能**影响情绪**（本模块 `affect_bias`）；
//!   ② 信念必须能被**行动结果**验证与修正（本模块 `affirm` / `refute`）。
//!   本仓语料 `plugins/skills/assets/knowledge_data.json` 条目 211「Stoicism」带 `CBT` 标签
//!   （「控制你能控制的（judgments, actions）」⇒ 判断与行动互为验证）。
//! - **贝叶斯统计**（同语料条目 11）：「probability as **belief updated** via Bayes' theorem」
//!   ⇒ 信念不是常量，是**随证据更新的量化状态**（先验 → 后验）。
//!
//! ## 三条硬纪律（编码进类型，不只是注释）
//!
//! 1. **不预置信念**：`NtBeliefState::new()` ⇒ **零条信念**。
//!    讲义：「我给她起点，但**不替她写答案**」⇒ 信念只能由**经历**长出来。
//! 2. **没有直写接口**：全模块**不提供** `set_belief_directly` 之类入口；
//!    存储字段**私有**，外部只能读（`beliefs()` / `belief_of()`），
//!    写路径**只有一条**：`update(event)`（事件驱动漂移）。
//! 3. **每个变化都可解释**：每次改写都产出一条 `NtBeliefChange { key, before, after, reason }`，
//!    `reason` 是中文人话 ⇒「为什么这个信念变了」永远查得到。
//!
//! ## 语义归属：**本模块不发明语义**
//!
//! 讲义明确说「解释」层属于**上层模型**（LLM 负责"这对我意味着什么"）⇒
//! 本仓只提供**可解释的输入 + 可审计的落点**：
//! - **key**（信念键 / 命题标识）由**调用方**给出（上层模型或解释层产出）；
//! - 本模块只回答「**证据如何改写它**」与「**为什么改写**」；
//! - `delta` 的**符号**表示事件的**极性**（`+1` 正面信念 / `-1` 负面信念），
//!   `|delta|` 是**强度倍率**（1.0 = 一次普通事件）。
//!
//! ## 涌现算法（权重为什么不会一刷屏就固化）
//!
//! 统一的**目标模型**（凸组合 ⇒ 权重上限是**结构性**的，不是约定）：
//!
//! ```text
//! lr = base_gain(kind) × min(|delta|, 上限) / (1 + damp × 已有证据数)
//! w' = w + lr × (target − w)            // target ∈ {+1, −1} ⇒ |w'| ≤ 1 天然成立
//! ```
//!
//! - **Observed / Acted**：`target` = 事件极性 ⇒ **强化**；
//! - **Contradicted / Failed**：`target` = 事件极性的**反面** ⇒ **削弱**；
//! - **Revised**：换框架 ⇒ **让位**（权重与证据清零，**条目保留**）。
//!
//! 再叠加**半衰期衰减**（`half_life_secs`）：久未强化的信念会淡 ⇒ 权重趋近 0。
//!
//! ## 三条行为学约束
//!
//! 1. **削弱不删除**：反例只让权重下降，信念**仍在**（与 `nt_yunqi` 的偏好同理）——
//!    「反例也是证据」，它证明这条信念曾经被认真对待过。
//! 2. **证据门槛**：支持证据不足 `min_evidence`（默认 2）时**不建立**信念
//!    ⇒ ⛔ **一次事件造不出信念**。证据不足的假设只进**私有候选表**
//!    （`pending_evidence()` 可观测，但它**不是信念**）。
//! 3. **方向翻转时证据重数**：权重跨过 0 ⇒ 旧证据改支持相反方向 ⇒ 证据从 1 重新计。
//!
//! ## 与相邻模块的关系
//!
//! - `nt_affect`：本模块只借用它的**类型** `NtAffect`（不引词典打分实现）；
//!   输出是**偏置**（bias），不是情绪本身 —— 真实情绪仍由 `CrystalConsciousness::react()` 负责。
//! - `nt_yunqi`（偏好）：同样**涌现、同样不预置、同样削弱不删除**；
//!   区别是偏好挂在**域**上（我喜欢什么），信念挂在**命题**上（我认为世界是怎样的）。
//! - `nt_relation`（关系解释器）：同样**底层不存结论、只存变量 + 可解释话语**。
//!
//! ## 依赖
//!
//! **零第三方依赖**：只用 `std` + `serde`（+ 测试里的 `serde_json`）。

use std::borrow::Borrow;
use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use super::nt_affect::NtAffect;

// ═══════════════════════════════════════════════════════════════
// 常量（工程口径 —— 讲义给的是链条，不是数值）
// ═══════════════════════════════════════════════════════════════

/// 信念权重上限（绝对值）—— 权重恒在 `[-1, 1]`。
pub const BELIEF_WEIGHT_CAP: f64 = 1.0;

/// **证据门槛**：支持证据不足此数 ⇒ **不建立**信念（⛔ 一次事件造不出信念）。
pub const BELIEF_MIN_EVIDENCE: u32 = 2;

/// 基础步长（单次强化的最大改写幅度）。
pub const BELIEF_BASE_GAIN: f64 = 0.30;

/// 证据阻尼：证据越多，单次改写越轻（避免「刷屏就固化」）。
pub const BELIEF_EVIDENCE_DAMP: f64 = 0.35;

/// **行为实验**确认的步长倍数（`Acted` / `affirm`）。
pub const BELIEF_ACT_GAIN: f64 = 1.2;

/// 反例的削弱步长倍数（`Contradicted`）。
pub const BELIEF_CONTRADICT_GAIN: f64 = 0.65;

/// 行动失败的削弱步长倍数（`Failed` / `refute`）—— **大幅削弱**。
pub const BELIEF_FAIL_GAIN: f64 = 1.6;

/// 权重半衰期（秒）—— 久未强化的信念会淡（默认 30 天）。
pub const BELIEF_HALF_LIFE_SECS: f64 = 30.0 * 24.0 * 3600.0;

/// 单次事件强度上限（防手滑把 `delta` 写成 1e9）。
pub const BELIEF_MAX_EVENT_STRENGTH: f64 = 3.0;

/// **淡出阈值**：衰减后权重绝对值低于它 ⇒ 这条信念已「淡出」（**不删除**）。
pub const BELIEF_FADE_FLOOR: f64 = 0.02;

/// 变更日志保留条数上限（「为什么这个信念变了」的历史）。
pub const BELIEF_JOURNAL_CAP: usize = 64;

/// 落盘量化精度（小数位）—— 见 [`quantize`] 的说明。
pub const BELIEF_QUANT_DECIMALS: u32 = 6;

// ═══════════════════════════════════════════════════════════════
// 工具
// ═══════════════════════════════════════════════════════════════

/// 符号函数：正 / 负 / 零。
fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// 夹紧到 `[-BELIEF_WEIGHT_CAP, BELIEF_WEIGHT_CAP]`；`NaN` 归零。
///
/// `f64::clamp` 遇 `NaN` 会**原样返回 NaN** ⇒ 必须显式挡（否则 NaN 会渗进快照）。
fn clamp_weight(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(-BELIEF_WEIGHT_CAP, BELIEF_WEIGHT_CAP)
    }
}

/// **落盘用**的量化（见 [`BELIEF_QUANT_DECIMALS`]）。
///
/// **为什么要有它**：二进制浮点会积尘（`0.15 + 0.3 = 0.44999999999999996`），
/// 这类噪声会渗进持久化快照，并让「serde 往返等价」这条断言变得脆弱。
/// ⇒ 落盘前统一量化到 6 位小数。
///
/// 附带好处：`serde_json` 的浮点反序列化走的是 `f64_from_parts`
/// （`significand as f64 * 10^exp`，**非**正确舍入；正确舍入要开 `float_roundtrip` 特性，
/// 本仓 `Cargo.toml` 未开）⇒ 量化后的短十进制能**位级**往返。
fn quantize(v: f64) -> f64 {
    let c = clamp_weight(v);
    let scale = 10f64.powi(BELIEF_QUANT_DECIMALS as i32);
    (c * scale).round() / scale
}

/// 半衰期衰减系数：`gap` 秒后剩多少比例。
fn decay_factor(gap_secs: f64, half_life_secs: f64) -> f64 {
    if half_life_secs <= 0.0 || gap_secs <= 0.0 {
        return 1.0;
    }
    0.5f64.powf(gap_secs / half_life_secs)
}

// ═══════════════════════════════════════════════════════════════
// 信念
// ═══════════════════════════════════════════════════════════════

/// 一条信念 —— 「我认为世界是怎样的」。
///
/// **不预置**：`NtBeliefState::new()` 里一条都没有；每条信念都由
/// 「支持证据达到门槛」的**事件流**长出来。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtBelief {
    /// 信念键（命题标识）—— 由**上层模型 / 解释层**给出，本模块不发明语义。
    #[serde(default)]
    pub key: String,
    /// 权重 `[-1, 1]`：正 = **正信念**，负 = **负信念**，0 = 立场未决 / 已让位。
    #[serde(default)]
    pub weight: f64,
    /// 支持该信念（**当前方向**）的独立证据条数（不是次数，是条数）。
    #[serde(default)]
    pub evidence: u32,
    /// 最后一次被事件改写的时刻（unix 秒）。
    #[serde(default)]
    pub last_at: u64,
}

impl NtBelief {
    /// 信念强度（权重绝对值）。
    pub fn strength(&self) -> f64 {
        self.weight.abs()
    }

    /// 方向：`+1` / `-1` / `0`（未决）。
    pub fn direction(&self) -> f64 {
        sign(self.weight)
    }

    /// 是否已**淡出**（权重绝对值低于 `BELIEF_FADE_FLOOR`）。
    ///
    /// 淡出 ≠ 删除：条目仍在，只是「已经不太相信它了」。
    pub fn is_faded(&self) -> bool {
        self.weight.abs() < BELIEF_FADE_FLOOR
    }
}

// ═══════════════════════════════════════════════════════════════
// 事件
// ═══════════════════════════════════════════════════════════════

/// 信念事件类型 —— **信念凭什么变**。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum NtBeliefEventKind {
    /// 观察到某事实 ⇒ 强化 / 新建信念。
    #[default]
    Observed,
    /// 观察到反例 ⇒ 削弱（**不删除**：反例也是证据）。
    Contradicted,
    /// 依信念行动了 ⇒ 该信念被「行为实验」确认。
    Acted,
    /// 依信念行动但失败 ⇒ 大幅削弱。
    Failed,
    /// 换了一个解释框架 ⇒ 旧信念让位给新信念。
    Revised,
}

impl NtBeliefEventKind {
    /// 机器可读名（打点 / 序列化用）。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Observed => "observed",
            Self::Contradicted => "contradicted",
            Self::Acted => "acted",
            Self::Failed => "failed",
            Self::Revised => "revised",
        }
    }

    /// 中文名（给人看的事件名）。
    pub fn label(self) -> &'static str {
        match self {
            Self::Observed => "观察到",
            Self::Contradicted => "遇到反例",
            Self::Acted => "依信念行动",
            Self::Failed => "行动失败",
            Self::Revised => "换了框架",
        }
    }
}

/// 一次信念事件。
///
/// **极性约定**：`delta` 的**符号**表示事件作用在哪个极性的信念上
/// （`+1` 正面信念 / `-1` 负面信念），**绝对值**是强度倍率。
/// 例：`Observed{delta: -1.0}` = 「观察到的事支持**负面**命题」。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtBeliefEvent {
    /// 事件类型。
    #[serde(default)]
    pub kind: NtBeliefEventKind,
    /// 信念键（命题标识）。
    #[serde(default)]
    pub key: String,
    /// 事件备注（进变更理由，便于回看「当时发生了什么」）。
    #[serde(default)]
    pub note: String,
    /// **有符号**强度：符号 = 极性，绝对值 = 强度倍率（1.0 = 一次普通事件）。
    #[serde(default)]
    pub delta: f64,
}

impl NtBeliefEvent {
    /// 构造一次标准强度事件（备注为空、极性为正）。
    pub fn new(kind: NtBeliefEventKind, key: impl Into<String>) -> Self {
        Self {
            kind,
            key: key.into(),
            note: String::new(),
            delta: 1.0,
        }
    }

    /// 带备注的事件。
    pub fn with_note(
        kind: NtBeliefEventKind,
        key: impl Into<String>,
        note: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            key: key.into(),
            note: note.into(),
            delta: 1.0,
        }
    }

    /// 带极性 / 强度的事件（`delta < 0` ⇒ 负面极性）。
    pub fn with_delta(kind: NtBeliefEventKind, key: impl Into<String>, delta: f64) -> Self {
        Self {
            kind,
            key: key.into(),
            note: String::new(),
            delta,
        }
    }

    /// 事件极性（`+1` / `-1`；`delta == 0` 视为**正面**）。
    pub fn polarity(&self) -> f64 {
        if self.delta < 0.0 {
            -1.0
        } else {
            1.0
        }
    }

    /// 事件强度（`|delta|`，夹到 `max_strength`；非有限数回落到 1.0）。
    pub fn strength(&self, max_strength: f64) -> f64 {
        if !self.delta.is_finite() {
            return 1.0;
        }
        self.delta.abs().clamp(0.0, max_strength)
    }
}

// ═══════════════════════════════════════════════════════════════
// 变更记录
// ═══════════════════════════════════════════════════════════════

/// 一次信念变更 ——「**为什么这个信念变了**」。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtBeliefChange {
    /// 被改动的信念键。
    #[serde(default)]
    pub key: String,
    /// 改写前的权重（**新建**时为 `0.0`）。
    #[serde(default)]
    pub before: f64,
    /// 改写后的权重。
    #[serde(default)]
    pub after: f64,
    /// 人话原因（中文，来自事件语义 + 事件备注）。
    #[serde(default)]
    pub reason: String,
}

// ═══════════════════════════════════════════════════════════════
// 配置
// ═══════════════════════════════════════════════════════════════

/// 信念层参数（全部可调、带默认值；进快照时用 `serde(default)` 兜底）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtBeliefConfig {
    /// **证据门槛**：支持证据达到此数才**建立**信念（默认 2 ⇒ 一次事件造不出信念）。
    #[serde(default = "d_min_evidence")]
    pub min_evidence: u32,
    /// 基础步长（单次强化的最大改写幅度）。
    #[serde(default = "d_gain")]
    pub gain: f64,
    /// 证据阻尼：证据越多，单次改写越轻。
    #[serde(default = "d_damp")]
    pub evidence_damp: f64,
    /// **行为实验**确认的步长倍数。
    #[serde(default = "d_act_gain")]
    pub act_gain: f64,
    /// 反例的削弱步长倍数。
    #[serde(default = "d_contradict_gain")]
    pub contradict_gain: f64,
    /// 行动失败的削弱步长倍数（**大幅削弱**）。
    #[serde(default = "d_fail_gain")]
    pub fail_gain: f64,
    /// 权重半衰期（秒）—— 时间衰减。
    #[serde(default = "d_half_life")]
    pub half_life_secs: f64,
    /// 单次事件强度上限。
    #[serde(default = "d_max_strength")]
    pub max_event_strength: f64,
    /// **淡出阈值**：权重绝对值低于它 ⇒ 这条信念已「淡出」（不删除）。
    #[serde(default = "d_fade_floor")]
    pub fade_floor: f64,
}

fn d_min_evidence() -> u32 {
    BELIEF_MIN_EVIDENCE
}

fn d_gain() -> f64 {
    BELIEF_BASE_GAIN
}

fn d_damp() -> f64 {
    BELIEF_EVIDENCE_DAMP
}

fn d_act_gain() -> f64 {
    BELIEF_ACT_GAIN
}

fn d_contradict_gain() -> f64 {
    BELIEF_CONTRADICT_GAIN
}

fn d_fail_gain() -> f64 {
    BELIEF_FAIL_GAIN
}

fn d_half_life() -> f64 {
    BELIEF_HALF_LIFE_SECS
}

fn d_max_strength() -> f64 {
    BELIEF_MAX_EVENT_STRENGTH
}

fn d_fade_floor() -> f64 {
    BELIEF_FADE_FLOOR
}

impl Default for NtBeliefConfig {
    fn default() -> Self {
        Self {
            min_evidence: d_min_evidence(),
            gain: d_gain(),
            evidence_damp: d_damp(),
            act_gain: d_act_gain(),
            contradict_gain: d_contradict_gain(),
            fail_gain: d_fail_gain(),
            half_life_secs: d_half_life(),
            max_event_strength: d_max_strength(),
            fade_floor: d_fade_floor(),
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// 候选（证据不足，尚未成立）
// ═══════════════════════════════════════════════════════════════

/// **候选信念** —— 支持证据不足、**尚未成为信念**的假设。
///
/// ⛔ 它**不是**信念：只有支持证据达到 `min_evidence` 才会升格为 `NtBelief`。
/// 之所以保留它，是为了让「为什么现在还没有这个信念」**可解释**（可观测但不可读成结论）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct NtBeliefCandidate {
    /// 候选的信念键。
    #[serde(default)]
    key: String,
    /// 若成立，本该有的权重（尚未获准成为信念）。
    #[serde(default)]
    weight: f64,
    /// 已积累的支持证据条数。
    #[serde(default)]
    evidence: u32,
    /// 最后一次累积的时刻（unix 秒）。
    #[serde(default)]
    last_at: u64,
}

// ═══════════════════════════════════════════════════════════════
// 状态
// ═══════════════════════════════════════════════════════════════

/// 信念层状态 —— **已成立的信念 + 候选 + 变更日志**。
///
/// 三个存储字段**全部私有**：外部**没有直写接口**，只能读 + 投事件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct NtBeliefState {
    /// 已成立的信念 —— **私有**。
    #[serde(default)]
    beliefs: Vec<NtBelief>,
    /// 候选（证据不足）—— **私有**。
    #[serde(default)]
    candidates: Vec<NtBeliefCandidate>,
    /// 变更日志（「为什么这个信念变了」的历史）。
    #[serde(default)]
    journal: Vec<NtBeliefChange>,
    /// 参数。
    #[serde(default)]
    config: NtBeliefConfig,
    /// 手动时钟（unix 秒）；`None` ⇒ 用系统时间。
    #[serde(default)]
    manual_now: Option<u64>,
}

impl NtBeliefState {
    /// 新建 —— **零条信念**（不预置任何人格结论）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 用指定参数新建（仍然**零条信念**）。
    pub fn with_config(config: NtBeliefConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    /// 当前参数。
    pub fn config(&self) -> &NtBeliefConfig {
        &self.config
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

    // ── 对外只读 ────────────────────────────────────────────────

    /// 已成立的信念（**只读**；顺序为成立先后）。
    ///
    /// 这里返回的是**存储值**（未做时间衰减）⇒ 想看「此刻还信多少」用
    /// [`NtBeliefState::effective_beliefs`]。
    pub fn beliefs(&self) -> &[NtBelief] {
        &self.beliefs
    }

    /// 已成立的信念（按当前时刻做时间衰减后，按 `|权重|` 降序）。
    pub fn effective_beliefs(&self) -> Vec<NtBelief> {
        let now = self.now();
        let mut out: Vec<NtBelief> = self
            .beliefs
            .iter()
            .map(|b| {
                let mut q = b.clone();
                q.weight = self.effective_weight(b, now);
                q
            })
            .collect();
        out.sort_by(|a, b| {
            b.weight
                .abs()
                .partial_cmp(&a.weight.abs())
                .unwrap_or(Ordering::Equal)
        });
        out
    }

    /// 取某个键的（衰减后的）信念。
    pub fn belief_of(&self, key: &str) -> Option<NtBelief> {
        let now = self.now();
        self.beliefs.iter().find(|b| b.key == key).map(|b| {
            let mut q = b.clone();
            q.weight = self.effective_weight(b, now);
            q
        })
    }

    /// 某个键的**候选**证据条数（证据不足 ⇒ 还没成为信念）。
    ///
    /// `0` ⇒ 该键既不是信念、也不是候选。
    pub fn pending_evidence(&self, key: &str) -> u32 {
        self.candidates
            .iter()
            .find(|c| c.key == key)
            .map(|c| c.evidence)
            .unwrap_or(0)
    }

    /// 候选总数（还在等证据的假设数）。
    pub fn pending_count(&self) -> usize {
        self.candidates.len()
    }

    /// 候选键列表。
    pub fn pending_keys(&self) -> Vec<String> {
        self.candidates.iter().map(|c| c.key.clone()).collect()
    }

    /// 人话解释：为什么这个键**还没有**成为信念。
    pub fn explain_pending(&self, key: &str) -> Option<String> {
        let c = self.candidates.iter().find(|c| c.key == key)?;
        let need = self.config.min_evidence.saturating_sub(c.evidence);
        Some(format!(
            "「{}」已经积累了 {} 条支持证据，还差 {} 条才成立（证据不足 ⇒ 不建立信念）",
            key, c.evidence, need
        ))
    }

    /// 变更日志（「为什么这个信念变了」）。
    pub fn journal(&self) -> &[NtBeliefChange] {
        &self.journal
    }

    /// 最近若干条变更（最近的在前）。
    pub fn recent_changes(&self, limit: usize) -> Vec<&NtBeliefChange> {
        self.journal.iter().rev().take(limit).collect()
    }

    // ── 事件驱动的漂移（**唯一**的写路径）────────────────────────

    /// 投一次事件，让信念**随经历漂移**。
    ///
    /// 返回本次产生的变更（`before` / `after` / 中文原因）；
    /// **候选**阶段的变化不产变更（候选还不是信念），
    /// 用 [`NtBeliefState::pending_evidence`] 观察。
    ///
    /// 参数同时接受 `&NtBeliefEvent` 与 `NtBeliefEvent`（`Borrow`），
    /// 接线时不必为了「不额外 clone」而改调用形状。
    pub fn update(&mut self, event: impl Borrow<NtBeliefEvent>) -> Vec<NtBeliefChange> {
        let ev = event.borrow();
        let key = ev.key.trim().to_string();
        if key.is_empty() {
            // 空键 ⇒ 无从解释 ⇒ 不建信念、不改任何东西。
            return Vec::new();
        }
        let now = self.now();
        let mut changes: Vec<NtBeliefChange> = Vec::new();

        match ev.kind {
            NtBeliefEventKind::Revised => self.revise(&key, ev, now, &mut changes),
            NtBeliefEventKind::Observed | NtBeliefEventKind::Acted => {
                let target = ev.polarity();
                if let Some(change) = self.apply_drift(&key, ev, target, now) {
                    changes.push(change);
                }
            }
            NtBeliefEventKind::Contradicted | NtBeliefEventKind::Failed => {
                // 反例 / 失败 ⇒ 削弱的是「事件极性」那一侧 ⇒ 目标取反面。
                let target = -ev.polarity();
                if let Some(change) = self.apply_drift(&key, ev, target, now) {
                    changes.push(change);
                }
            }
        }

        // 落日志（只记真正变了的）。
        for change in &changes {
            if (change.after - change.before).abs() > 1e-9 {
                self.journal.push(change.clone());
            }
        }
        if self.journal.len() > BELIEF_JOURNAL_CAP {
            let excess = self.journal.len() - BELIEF_JOURNAL_CAP;
            self.journal.drain(0..excess);
        }

        changes
    }

    /// **行为实验确认**：按这条信念行动**成功** ⇒ 该信念被确认（强化）。
    ///
    /// 没有这条信念 ⇒ `None`（⛔ 不凭空确认一条不存在的东西）。
    pub fn affirm(&mut self, key: &str) -> Option<NtBeliefChange> {
        let key = key.trim();
        let belief = self.belief_of(key)?;
        let polarity = belief.direction();
        let polarity = if polarity == 0.0 { 1.0 } else { polarity };
        let ev = NtBeliefEvent {
            kind: NtBeliefEventKind::Acted,
            key: key.to_string(),
            note: String::from("行动成功"),
            delta: polarity,
        };
        self.update(&ev).into_iter().next()
    }

    /// **行为实验证伪**：按这条信念行动**失败** ⇒ 该信念被削弱（**大幅**）。
    ///
    /// 没有这条信念 ⇒ `None`（⛔ 不凭空证伪一条不存在的东西）。
    pub fn refute(&mut self, key: &str) -> Option<NtBeliefChange> {
        let key = key.trim();
        let belief = self.belief_of(key)?;
        let polarity = belief.direction();
        let polarity = if polarity == 0.0 { 1.0 } else { polarity };
        let ev = NtBeliefEvent {
            kind: NtBeliefEventKind::Failed,
            key: key.to_string(),
            note: String::from("行动失败"),
            delta: polarity,
        };
        self.update(&ev).into_iter().next()
    }

    // ── 情绪接口（CBT 链路：信念改情绪）──────────────────────────

    /// 信念对情绪的**偏置**（CBT：信念改情绪）。
    ///
    /// 口径：
    /// - **效价** = 全部信念（衰减后）的**置信加权均值**
    ///   `Σ(w·|w|) / Σ|w|` ⇒ 强信念主导，弱信念稀释；正信念 ⇒ 偏正，负信念 ⇒ 偏负。
    /// - **唤醒度** = 最强的一条信念的 `|权重|`（信念越强，越占据注意力）。
    ///
    /// 这是**偏置**不是情绪本身：真实情绪仍由 `CrystalConsciousness::react()` 负责。
    pub fn affect_bias(&self) -> NtAffect {
        let now = self.now();
        let mut num = 0.0f64;
        let mut den = 0.0f64;
        let mut peak = 0.0f64;
        for b in &self.beliefs {
            let w = self.effective_weight(b, now);
            let mag = w.abs();
            if mag <= 0.0 {
                continue;
            }
            num += w * mag;
            den += mag;
            if mag > peak {
                peak = mag;
            }
        }
        let valence = if den > 0.0 {
            (num / den).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        NtAffect::new(valence, peak)
    }

    // ── 解释输出 ────────────────────────────────────────────────

    /// 人类可读的解释：为什么现在**这样认为**。
    pub fn explain(&self, key: &str) -> Option<String> {
        let key = key.trim();
        let b = self.belief_of(key)?;
        let stance = if b.weight > 0.0 {
            "成立"
        } else if b.weight < 0.0 {
            "不成立"
        } else {
            "还没定"
        };
        let mut s = format!(
            "因为反复观察到与「{}」有关的经历，现在倾向于认为它{}（证据 {} 条，权重 {:.2}）",
            key, stance, b.evidence, b.weight
        );
        if let Some(last) = self.journal.iter().rev().find(|c| c.key == key) {
            s.push_str(&format!("；最近一次变化：{}", last.reason));
        }
        Some(s)
    }

    /// 整体自述（我目前都相信些什么）。
    pub fn summary(&self) -> String {
        let beliefs = self.effective_beliefs();
        if beliefs.is_empty() {
            let pending = self.pending_count();
            if pending > 0 {
                return format!(
                    "信念层：还没有任何信念（{} 条候选还在等证据，证据不足 ⇒ 不成立）。信念只能由经历长出来，不能预置。",
                    pending
                );
            }
            return String::from("信念层：还没有任何信念。信念只能由经历长出来，不能预置。");
        }
        let pos = beliefs.iter().filter(|b| b.weight > 0.0).count();
        let neg = beliefs.iter().filter(|b| b.weight < 0.0).count();
        let bias = self.affect_bias();
        let mut s = format!(
            "信念层：共 {} 条信念（正面 {} / 负面 {}），情绪偏置 {:+.2}。",
            beliefs.len(),
            pos,
            neg,
            bias.valence
        );
        for b in &beliefs {
            let line = self.explain(&b.key).unwrap_or_default();
            s.push('\n');
            s.push_str(&format!("· {}", line));
        }
        if self.pending_count() > 0 {
            s.push_str(&format!(
                "\n（另有 {} 条候选还在等证据，证据不足 ⇒ 不成立。）",
                self.pending_count()
            ));
        }
        s
    }

    // ── 内部实现 ────────────────────────────────────────────────

    /// 一次漂移计算（**信念与候选共用同一套公式** ⇒ 升格时权重连续）。
    ///
    /// 返回 `(新权重, 新证据数)`。
    fn drift(
        &self,
        before: f64,
        evidence_before: u32,
        target: f64,
        strength: f64,
        base_gain: f64,
    ) -> (f64, u32) {
        // lr ≤ 1 ⇒ 更新是**凸组合** ⇒ |w'| ≤ 1 **天然成立**（上限是结构性的，不是约定）。
        let lr = (base_gain * strength
            / (1.0 + self.config.evidence_damp * evidence_before as f64))
            .min(1.0);
        let after = quantize(before + lr * (target - before));
        let dir_before = sign(before);
        let dir_after = sign(after);
        let evidence_after = match (dir_after, dir_before) {
            // 权重归零 ⇒ 立场未决，证据数不动。
            (0.0, _) => evidence_before,
            // 方向翻转 ⇒ 旧证据改支持相反方向 ⇒ 从 1 重新计。
            (d, db) if d != db => 1,
            // 本事件支持当前方向 ⇒ 证据 +1。
            (d, _) if d == target => evidence_before.saturating_add(1),
            // 本事件反对当前方向且没翻转 ⇒ 不计入支持证据。
            _ => evidence_before,
        };
        (after, evidence_after)
    }

    /// 某类事件的步长基数。
    fn base_gain(&self, kind: NtBeliefEventKind) -> f64 {
        match kind {
            NtBeliefEventKind::Observed => self.config.gain,
            NtBeliefEventKind::Acted => self.config.gain * self.config.act_gain,
            NtBeliefEventKind::Contradicted => self.config.gain * self.config.contradict_gain,
            NtBeliefEventKind::Failed => self.config.gain * self.config.fail_gain,
            NtBeliefEventKind::Revised => 0.0,
        }
    }

    /// 对某个键施加一次漂移；必要时把候选**升格**为信念。
    fn apply_drift(
        &mut self,
        key: &str,
        ev: &NtBeliefEvent,
        target: f64,
        now: u64,
    ) -> Option<NtBeliefChange> {
        let strength = ev.strength(self.config.max_event_strength);
        let base_gain = self.base_gain(ev.kind);

        if let Some(idx) = self.beliefs.iter().position(|b| b.key == key) {
            // 先结算衰减（久未强化的信念不该被旧权重复活）。
            let before = self.settle_decay(idx, now);
            let evidence_before = self.beliefs[idx].evidence;
            let (after, evidence_after) =
                self.drift(before, evidence_before, target, strength, base_gain);
            self.beliefs[idx].weight = after;
            self.beliefs[idx].evidence = evidence_after;
            self.beliefs[idx].last_at = now;
            let reason = self.reason_for(ev, evidence_after, before, after);
            return Some(NtBeliefChange {
                key: key.to_string(),
                before,
                after,
                reason,
            });
        }

        // ── 还没有信念 ──
        let cidx = self.candidates.iter().position(|c| c.key == key);
        match cidx {
            Some(ci) => {
                let before = self.candidates[ci].weight;
                let evidence_before = self.candidates[ci].evidence;
                let (after, evidence_after) =
                    self.drift(before, evidence_before, target, strength, base_gain);
                if after.abs() < self.config.fade_floor {
                    // 候选被削弱到可以忽略 ⇒ 散掉（它**从未**成为信念 ⇒ 不算删除）。
                    self.candidates.remove(ci);
                    return None;
                }
                self.candidates[ci].weight = after;
                self.candidates[ci].evidence = evidence_after;
                self.candidates[ci].last_at = now;
                if evidence_after >= self.config.min_evidence {
                    // 门槛达成 ⇒ 候选**升格**为信念。
                    self.candidates.remove(ci);
                    self.beliefs.push(NtBelief {
                        key: key.to_string(),
                        weight: after,
                        evidence: evidence_after,
                        last_at: now,
                    });
                    let reason = format!(
                        "已经积累了 {} 条独立证据 ⇒ 「{}」这条信念成立（权重 {:.2}）",
                        evidence_after, key, after
                    );
                    return Some(NtBeliefChange {
                        key: key.to_string(),
                        before: 0.0,
                        after,
                        reason,
                    });
                }
                None
            }
            None => {
                // 开一个新候选：**只限支持性事件**（反例 / 失败不能凭空造出假设）。
                if !matches!(
                    ev.kind,
                    NtBeliefEventKind::Observed | NtBeliefEventKind::Acted
                ) {
                    return None;
                }
                let (after, evidence_after) = self.drift(0.0, 0, target, strength, base_gain);
                self.candidates.push(NtBeliefCandidate {
                    key: key.to_string(),
                    weight: after,
                    evidence: evidence_after,
                    last_at: now,
                });
                if evidence_after >= self.config.min_evidence {
                    // 门槛为 1（或更小）时，候选当场成立（就是刚推入的那条）。
                    if let Some(cand) = self.candidates.pop() {
                        self.beliefs.push(NtBelief {
                            key: key.to_string(),
                            weight: cand.weight,
                            evidence: cand.evidence,
                            last_at: now,
                        });
                        let reason = format!(
                            "已经积累了 {} 条独立证据 ⇒ 「{}」这条信念成立（权重 {:.2}）",
                            cand.evidence, key, cand.weight
                        );
                        return Some(NtBeliefChange {
                            key: key.to_string(),
                            before: 0.0,
                            after: cand.weight,
                            reason,
                        });
                    }
                }
                None
            }
        }
    }

    /// **换框架**：旧信念让位（权重与证据清零，**条目保留**）。
    ///
    /// 新框架下的新信念**不会**被凭空造出来 ——
    /// 它必须由新的观察重新积累证据（走正常的事件路径）。
    fn revise(
        &mut self,
        key: &str,
        ev: &NtBeliefEvent,
        now: u64,
        changes: &mut Vec<NtBeliefChange>,
    ) {
        // 候选在新框架下一律作废（旧假设的证据不作数）。
        if let Some(ci) = self.candidates.iter().position(|c| c.key == key) {
            self.candidates.remove(ci);
        }
        let Some(idx) = self.beliefs.iter().position(|b| b.key == key) else {
            return;
        };
        let before = self.settle_decay(idx, now);
        self.beliefs[idx].weight = 0.0;
        self.beliefs[idx].evidence = 0;
        self.beliefs[idx].last_at = now;
        let note = ev.note.trim();
        let reason = if note.is_empty() {
            format!(
                "换了新的解释框架 ⇒ 旧的「{}」信念让位（权重与证据清零，需要在新框架下重新积累证据）",
                key
            )
        } else {
            format!(
                "换了新的解释框架（{}）⇒ 旧的「{}」信念让位（权重与证据清零，需要在新框架下重新积累证据）",
                note, key
            )
        };
        changes.push(NtBeliefChange {
            key: key.to_string(),
            before,
            after: 0.0,
            reason,
        });
    }

    /// 某条信念在 `now` 时刻的（衰减后）权重。
    fn effective_weight(&self, b: &NtBelief, now: u64) -> f64 {
        let gap = now.saturating_sub(b.last_at) as f64;
        clamp_weight(b.weight * decay_factor(gap, self.config.half_life_secs))
    }

    /// 把第 `idx` 条信念的衰减结算到 `now`（并返回结算后的权重）。
    fn settle_decay(&mut self, idx: usize, now: u64) -> f64 {
        let gap = now.saturating_sub(self.beliefs[idx].last_at) as f64;
        let w =
            clamp_weight(self.beliefs[idx].weight * decay_factor(gap, self.config.half_life_secs));
        self.beliefs[idx].weight = w;
        self.beliefs[idx].last_at = now;
        w
    }

    /// 变更理由（中文人话）。
    fn reason_for(&self, ev: &NtBeliefEvent, evidence: u32, before: f64, after: f64) -> String {
        let note = ev.note.trim();
        let note = if note.is_empty() {
            String::new()
        } else {
            format!("（{}）", note)
        };
        let key = ev.key.trim();
        match ev.kind {
            NtBeliefEventKind::Observed => format!(
                "又观察到一次与「{}」有关的事实{} ⇒ 强化这条信念（证据 {} 条，权重 {:.2} → {:.2}）",
                key, note, evidence, before, after
            ),
            NtBeliefEventKind::Acted => format!(
                "按「{}」行动了一次{} ⇒ 行为实验支持这条信念（证据 {} 条，权重 {:.2} → {:.2}）",
                key, note, evidence, before, after
            ),
            NtBeliefEventKind::Contradicted => format!(
                "出现了一个与「{}」相反的反例{} ⇒ 削弱这条信念，但不删除（反例也是证据；权重 {:.2} → {:.2}）",
                key, note, before, after
            ),
            NtBeliefEventKind::Failed => format!(
                "按「{}」行动但失败了{} ⇒ 行为实验证伪这条信念，大幅削弱（权重 {:.2} → {:.2}）",
                key, note, before, after
            ),
            NtBeliefEventKind::Revised => format!(
                "换了新的解释框架{} ⇒ 旧的「{}」信念让位（权重 {:.2} → {:.2}）",
                note, key, before, after
            ),
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// 测试
// ═══════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    /// 固定时钟 + 空状态（不预置任何信念）。
    fn fresh() -> NtBeliefState {
        let mut st = NtBeliefState::new();
        st.set_now(1_000);
        st
    }

    /// 投 `n` 次正向观察（第一次只开候选，第二次才成立）。
    fn observe_n(st: &mut NtBeliefState, key: &str, n: u32) {
        for _ in 0..n {
            st.update(NtBeliefEvent::with_delta(
                NtBeliefEventKind::Observed,
                key,
                1.0,
            ));
        }
    }

    // ── 1. 初始不预置任何信念 ──────────────────────────────────

    #[test]
    fn test_new_state_has_no_beliefs() {
        let st = fresh();
        assert!(st.beliefs().is_empty(), "初始不得有任何信念");
        assert!(st.belief_of("k").is_none(), "初始查不到任何信念");
        assert!(st.explain("k").is_none(), "初始不应有解释");
        assert_eq!(st.pending_count(), 0, "初始不应有候选");
        assert!(st.summary().contains("还没有任何信念"), "{}", st.summary());
        // 情绪偏置必须是**中性**（没有信念 ⇒ 没有偏置）。
        let bias = st.affect_bias();
        assert_eq!(bias.valence, 0.0, "没有信念时情绪偏置应为 0");
        assert_eq!(bias.arousal, 0.0, "没有信念时唤醒度应为 0");
    }

    // ── 2. 证据不足 ⇒ 不建立信念 ────────────────────────────────

    #[test]
    fn test_single_event_cannot_create_belief() {
        let mut st = fresh();
        let changes = st.update(NtBeliefEvent::with_delta(
            NtBeliefEventKind::Observed,
            "trust",
            1.0,
        ));
        assert!(
            changes.is_empty(),
            "一次事件不该产出信念变更（证据不足）：{changes:?}"
        );
        assert!(st.beliefs().is_empty(), "证据不足 ⇒ 不建立信念");
        assert_eq!(st.pending_evidence("trust"), 1, "应有 1 条候选证据");
        assert!(st.belief_of("trust").is_none(), "候选还不是信念");
        assert!(
            st.explain_pending("trust").is_some(),
            "候选应可解释（为什么还没成立）"
        );

        // 第二条独立证据 ⇒ 门槛达成 ⇒ 信念成立。
        let changes = st.update(NtBeliefEvent::with_delta(
            NtBeliefEventKind::Observed,
            "trust",
            1.0,
        ));
        assert_eq!(changes.len(), 1, "门槛达成应产出一条变更");
        assert_eq!(changes[0].before, 0.0, "新建前权重应为 0");
        assert!(changes[0].after > 0.0, "新建后权重应为正：{changes:?}");
        assert_eq!(st.beliefs().len(), 1, "此时应有 1 条信念");
        assert_eq!(st.belief_of("trust").map(|b| b.evidence), Some(2));
    }

    #[test]
    fn test_contradiction_alone_cannot_create_belief() {
        let mut st = fresh();
        st.update(NtBeliefEvent::with_delta(
            NtBeliefEventKind::Contradicted,
            "trust",
            1.0,
        ));
        assert!(st.beliefs().is_empty(), "反例不能凭空造出信念");
        assert_eq!(st.pending_count(), 0, "反例不该开出候选");
    }

    // ── 3. 多次观察 ⇒ 权重上升、证据递增 ────────────────────────

    #[test]
    fn test_repeated_observations_raise_weight_and_evidence() {
        let mut st = fresh();
        // 第一条观察只开出候选 ⇒ 还没有信念（证据门槛）。
        observe_n(&mut st, "trust", 1);
        assert!(st.belief_of("trust").is_none(), "一条证据还不足以成立");
        assert_eq!(st.pending_evidence("trust"), 1);

        let mut last = 0.0f64;
        let mut last_evidence = 1u32; // 候选已积累的 1 条
        for _ in 0..4 {
            observe_n(&mut st, "trust", 1);
            let b = st.belief_of("trust").expect("门槛达成后应有信念");
            assert!(b.weight > last, "权重应逐次上升：{b:?}");
            assert_eq!(b.evidence, last_evidence + 1, "证据应逐次递增：{b:?}");
            last = b.weight;
            last_evidence = b.evidence;
        }
        assert!(last > 0.0, "最终权重应为正");
    }

    #[test]
    fn test_negative_belief_can_be_formed() {
        let mut st = fresh();
        observe_n(&mut st, "trust", 3);
        assert!(st.belief_of("trust").map(|b| b.weight) > Some(0.0));

        // 换成负面极性的观察 ⇒ 长出**负信念**。
        let mut st2 = fresh();
        for _ in 0..3 {
            st2.update(NtBeliefEvent::with_delta(
                NtBeliefEventKind::Observed,
                "trust",
                -1.0,
            ));
        }
        let b = st2.belief_of("trust").expect("应长出信念");
        assert!(b.weight < 0.0, "负面极性 ⇒ 负信念：{b:?}");
    }

    // ── 4. 反例 ⇒ 削弱但不删除 ──────────────────────────────────

    #[test]
    fn test_contradiction_weakens_but_keeps_belief() {
        let mut st = fresh();
        observe_n(&mut st, "trust", 3);
        let before = st.belief_of("trust").expect("应有信念").weight;
        assert!(before > 0.0);

        let changes = st.update(NtBeliefEvent::with_note(
            NtBeliefEventKind::Contradicted,
            "trust",
            "又一次说了没做到",
        ));
        assert_eq!(changes.len(), 1, "反例应产出一条变更：{changes:?}");
        let after = changes[0].after;
        assert!(after < before, "反例 ⇒ 权重下降：{changes:?}");
        assert!(
            st.belief_of("trust").is_some(),
            "反例只削弱、不删除（信念仍在）"
        );
        assert!(
            !changes[0].reason.is_empty(),
            "每次变化都必须可解释（中文原因）"
        );
        assert!(
            changes[0].reason.contains("反例"),
            "原因应说明是反例：{}",
            changes[0].reason
        );
    }

    #[test]
    fn test_contradiction_never_deletes_belief_even_when_repeated() {
        let mut st = fresh();
        observe_n(&mut st, "trust", 4);
        for _ in 0..20 {
            st.update(NtBeliefEvent::with_delta(
                NtBeliefEventKind::Contradicted,
                "trust",
                1.0,
            ));
        }
        let b = st.belief_of("trust").expect("反例再多也不能删除信念");
        assert!(
            b.weight <= 1.0 && b.weight >= -1.0,
            "权重仍应在区间内：{b:?}"
        );
    }

    // ── 5. 行为实验回路：affirm / refute ────────────────────────

    #[test]
    fn test_affirm_strengthens_and_explains() {
        let mut st = fresh();
        observe_n(&mut st, "trust", 3);
        let before = st.belief_of("trust").expect("应有信念").weight;

        let change = st.affirm("trust").expect("affirm 应产出变更");
        assert!(change.after > before, "行动成功 ⇒ 权重上升：{change:?}");
        assert!(
            change.reason.contains("行为实验"),
            "原因应说明是行为实验：{}",
            change.reason
        );
        assert!(st.belief_of("trust").is_some(), "确认不删除信念");
    }

    #[test]
    fn test_refute_weakens_hard_and_explains() {
        let mut st = fresh();
        observe_n(&mut st, "trust", 3);
        let before = st.belief_of("trust").expect("应有信念").weight;

        let change = st.refute("trust").expect("refute 应产出变更");
        assert!(change.after < before, "行动失败 ⇒ 权重下降：{change:?}");
        assert!(
            change.reason.contains("失败"),
            "原因应说明是失败：{}",
            change.reason
        );
        // 「大幅削弱」：失败一步造成的下降应明显大于一次普通反例。
        let mut st2 = fresh();
        observe_n(&mut st2, "trust", 3);
        let b2_before = st2.belief_of("trust").expect("应有信念").weight;
        let contra = st2
            .update(NtBeliefEvent::with_delta(
                NtBeliefEventKind::Contradicted,
                "trust",
                1.0,
            ))
            .remove(0);
        let contra_drop = b2_before - contra.after;
        let fail_drop = before - change.after;
        assert!(
            fail_drop > contra_drop,
            "失败应比普通反例削弱得更多（大幅削弱）：失败 {fail_drop} vs 反例 {contra_drop}"
        );
        assert!(st.belief_of("trust").is_some(), "证伪不删除信念");
    }

    #[test]
    fn test_affirm_refute_on_unknown_key_returns_none() {
        let mut st = fresh();
        assert!(st.affirm("nope").is_none(), "不存在的信念无从确认");
        assert!(st.refute("nope").is_none(), "不存在的信念无从证伪");
        assert!(st.beliefs().is_empty(), "不应凭空造出信念");
    }

    // ── 6. 信念影响情绪（CBT 链路）──────────────────────────────

    #[test]
    fn test_positive_belief_biases_affect_positive() {
        let mut st = fresh();
        observe_n(&mut st, "trust", 3);
        let bias = st.affect_bias();
        assert!(bias.valence > 0.0, "正信念 ⇒ 情绪偏正：{bias:?}");
        assert!(bias.arousal > 0.0, "信念有强度 ⇒ 唤醒度 > 0：{bias:?}");
    }

    #[test]
    fn test_negative_belief_biases_affect_negative() {
        let mut st = fresh();
        for _ in 0..3 {
            st.update(NtBeliefEvent::with_delta(
                NtBeliefEventKind::Observed,
                "trust",
                -1.0,
            ));
        }
        let bias = st.affect_bias();
        assert!(bias.valence < 0.0, "负信念 ⇒ 情绪偏负：{bias:?}");
    }

    #[test]
    fn test_affect_bias_tracks_belief_direction_after_contradiction() {
        let mut st = fresh();
        observe_n(&mut st, "trust", 3);
        assert!(st.affect_bias().valence > 0.0);
        for _ in 0..12 {
            st.update(NtBeliefEvent::with_delta(
                NtBeliefEventKind::Contradicted,
                "trust",
                1.0,
            ));
        }
        assert!(
            st.affect_bias().valence < 0.0,
            "信念被反例翻转 ⇒ 情绪偏置跟着翻：{:?}",
            st.affect_bias()
        );
    }

    #[test]
    fn test_affect_bias_is_confidence_weighted() {
        // 口径守卫：**强信念主导，弱信念稀释**（置信加权，不是简单平均）。
        // 直接构造状态（测试在模块内 ⇒ 可写私有字段）。
        let mut st = fresh();
        st.beliefs.push(NtBelief {
            key: String::from("strong"),
            weight: 0.9,
            evidence: 9,
            last_at: 1_000,
        });
        for i in 0..5 {
            st.beliefs.push(NtBelief {
                key: format!("weak{i}"),
                weight: -0.3,
                evidence: 1,
                last_at: 1_000,
            });
        }
        let bias = st.affect_bias();
        assert!(
            bias.valence > 0.0,
            "强信念应主导情绪偏置（置信加权，不是简单平均）：{bias:?}"
        );
    }

    // ── 7. 久未强化 ⇒ 衰减（半衰期）─────────────────────────────

    #[test]
    fn test_belief_decays_when_not_reinforced() {
        let mut st = fresh();
        observe_n(&mut st, "trust", 3);
        let w0 = st.belief_of("trust").expect("应有信念").weight;
        assert!(w0 > 0.0);

        // 推进**一个半衰期** ⇒ 权重应减半。
        let half = BELIEF_HALF_LIFE_SECS as u64;
        st.set_now(1_000 + half);
        let w1 = st.belief_of("trust").expect("应有信念").weight;
        assert!(
            (w1 - w0 * 0.5).abs() < 1e-3,
            "一个半衰期后应约减半：{w0} → {w1}"
        );
        assert!(w1 < w0, "久未强化 ⇒ 权重下降：{w0} → {w1}");

        // 再过一个半衰期 ⇒ 再减半。
        st.set_now(1_000 + 2 * half);
        let w2 = st.belief_of("trust").expect("应有信念").weight;
        assert!(
            (w2 - w0 * 0.25).abs() < 1e-3,
            "两个半衰期后应约剩 1/4：{w2}"
        );
    }

    #[test]
    fn test_reinforcement_stops_the_decay() {
        let mut st = fresh();
        observe_n(&mut st, "trust", 3);
        let half = BELIEF_HALF_LIFE_SECS as u64;
        st.set_now(1_000 + half / 2);
        observe_n(&mut st, "trust", 1);
        st.set_now(1_000 + half);
        let w = st.belief_of("trust").expect("应有信念").weight;
        let w0 = st.beliefs().first().map(|b| b.weight).unwrap_or(0.0);
        assert!(
            w >= w0 * 0.5,
            "中途被强化 ⇒ 不该按整段半衰期衰减：{w0} → {w}"
        );
    }

    // ── 8. 权重恒在 [-1, 1] ─────────────────────────────────────

    #[test]
    fn test_weight_always_within_bounds() {
        let mut st = fresh();
        for _ in 0..100 {
            st.update(NtBeliefEvent::with_delta(
                NtBeliefEventKind::Observed,
                "trust",
                100.0, // 手滑的大强度
            ));
            st.update(NtBeliefEvent::with_delta(
                NtBeliefEventKind::Contradicted,
                "trust",
                -100.0,
            ));
        }
        for b in st.beliefs() {
            assert!(
                b.weight >= -BELIEF_WEIGHT_CAP && b.weight <= BELIEF_WEIGHT_CAP,
                "权重越界：{b:?}"
            );
        }
        // 单独狂刷正向 ⇒ 也不能超过 1。
        let mut st2 = fresh();
        for _ in 0..200 {
            st2.update(NtBeliefEvent::with_delta(
                NtBeliefEventKind::Observed,
                "trust",
                1.0,
            ));
        }
        let b = st2.belief_of("trust").expect("应有信念");
        assert!(b.weight <= 1.0, "权重不得超过 1：{b:?}");
        assert!(b.weight > 0.9, "反复强化应逼近上限：{b:?}");
    }

    #[test]
    fn test_overshoot_case_stays_in_bounds() {
        // 「让位」后的信念权重为 0、证据为 0 ⇒ 此时一次**最大强度**的失败事件
        // 会让 lr 逼近 1（凸组合的上界）⇒ 是最容易冲破 ±1 的路径。
        let mut st = fresh();
        observe_n(&mut st, "trust", 3);
        st.update(NtBeliefEvent::new(NtBeliefEventKind::Revised, "trust"));
        let b = st.belief_of("trust").expect("让位不删除条目");
        assert_eq!(b.weight, 0.0);
        st.update(NtBeliefEvent::with_delta(
            NtBeliefEventKind::Failed,
            "trust",
            BELIEF_MAX_EVENT_STRENGTH,
        ));
        let b = st.belief_of("trust").expect("应有信念");
        assert!(
            b.weight >= -BELIEF_WEIGHT_CAP && b.weight <= BELIEF_WEIGHT_CAP,
            "最大强度事件也不得冲破区间：{b:?}"
        );
    }

    #[test]
    fn test_out_of_range_snapshot_weight_is_clamped() {
        // 防御性兜底：外部写坏的快照（越界权重）读出来必须被夹住。
        // ⛔ 必须冻结时钟：否则「距上次更新太久 ⇒ 衰减到 0」会把越界值抹平，
        //    夹紧这条守卫就永远测不到（变异探针验证过：去掉夹紧 ⇒ 本测试变红）。
        let json = r#"{"beliefs":[{"key":"k","weight":5.0,"evidence":3,"last_at":1000}]}"#;
        let mut st: NtBeliefState = serde_json::from_str(json).expect("反序列化不应失败");
        st.set_now(1000);
        let b = st.belief_of("k").expect("应有信念");
        assert_eq!(b.weight, 1.0, "越界权重必须被夹到上限：{b:?}");
    }

    #[test]
    fn test_nan_weight_is_neutralized() {
        // `f64::clamp` 遇 NaN 会**原样返回 NaN** ⇒ 必须显式挡，
        // 否则一枚 NaN 就能让整条信念链变成 NaN（并且污染快照）。
        let mut st = fresh();
        st.beliefs.push(NtBelief {
            key: String::from("k"),
            weight: f64::NAN,
            evidence: 3,
            last_at: 1_000,
        });
        let b = st.belief_of("k").expect("应有信念");
        assert!(b.weight.is_finite(), "NaN 权重必须被中和：{b:?}");
        assert_eq!(b.weight, 0.0, "NaN 权重应归零：{b:?}");
    }

    // ── 9. 换框架 ⇒ 让位 ───────────────────────────────────────

    #[test]
    fn test_revised_yields_position_to_new_framework() {
        let mut st = fresh();
        observe_n(&mut st, "trust", 3);
        assert!(st.belief_of("trust").is_some());

        let changes = st.update(NtBeliefEvent::with_note(
            NtBeliefEventKind::Revised,
            "trust",
            "换了个说法",
        ));
        assert_eq!(changes.len(), 1, "换框架应产出一条变更：{changes:?}");
        assert_eq!(changes[0].after, 0.0, "让位 ⇒ 权重清零");
        let b = st.belief_of("trust").expect("让位不删除条目");
        assert_eq!(b.weight, 0.0, "让位后权重为 0");
        assert_eq!(b.evidence, 0, "让位后证据清零（旧证据在新框架下不作数）");
        assert!(
            changes[0].reason.contains("框架"),
            "原因应说明换了框架：{}",
            changes[0].reason
        );
    }

    // ── 10. serde 往返 + 缺字段 default ────────────────────────

    #[test]
    fn test_serde_roundtrip_equivalent() {
        let mut st = fresh();
        observe_n(&mut st, "trust", 3);
        st.update(NtBeliefEvent::with_delta(
            NtBeliefEventKind::Contradicted,
            "trust",
            1.0,
        ));
        st.update(NtBeliefEvent::with_delta(
            NtBeliefEventKind::Observed,
            "care",
            -1.0,
        ));
        let json = serde_json::to_string(&st).expect("序列化不应失败");
        let back: NtBeliefState = serde_json::from_str(&json).expect("反序列化不应失败");
        assert_eq!(st, back, "serde 往返应完全等价");
        assert_eq!(back.beliefs().len(), st.beliefs().len());
        assert_eq!(back.journal().len(), st.journal().len());
    }

    #[test]
    fn test_missing_fields_use_defaults() {
        // 缺 weight / evidence / last_at ⇒ 走 default。
        let b: NtBelief = serde_json::from_str(r#"{"key":"k"}"#).expect("反序列化不应失败");
        assert_eq!(b.key, "k");
        assert_eq!(b.weight, 0.0);
        assert_eq!(b.evidence, 0);
        assert_eq!(b.last_at, 0);

        // 整份旧快照缺字段 ⇒ 状态退回「零信念」，而不是反序列化失败。
        let st: NtBeliefState = serde_json::from_str("{}").expect("反序列化不应失败");
        assert!(st.beliefs().is_empty(), "缺字段 ⇒ 零信念（不静默空盘）");
        assert_eq!(st.pending_count(), 0);
        assert_eq!(st.config().min_evidence, BELIEF_MIN_EVIDENCE);

        // 事件缺字段 ⇒ 默认类型 / 备注 / 强度。
        let ev: NtBeliefEvent = serde_json::from_str(r#"{"key":"k"}"#).expect("反序列化不应失败");
        assert_eq!(ev.kind, NtBeliefEventKind::Observed);
        assert_eq!(ev.note, "");
        assert_eq!(ev.delta, 0.0);
    }

    // ── 11. 调用形状与不变量 ────────────────────────────────────

    #[test]
    fn test_update_accepts_both_owned_and_borrowed_event() {
        let ev = NtBeliefEvent::with_delta(NtBeliefEventKind::Observed, "trust", 1.0);
        let mut owned_state = fresh();
        owned_state.update(ev.clone());
        owned_state.update(ev.clone());
        let mut borrowed_state = fresh();
        borrowed_state.update(&ev);
        borrowed_state.update(&ev);
        assert_eq!(
            owned_state, borrowed_state,
            "两种调用形状（收所有权 / 收引用）应产生同一状态"
        );
        assert_eq!(owned_state.beliefs().len(), 1, "两次观察后应成立 1 条信念");
    }

    #[test]
    fn test_empty_key_is_ignored() {
        let mut st = fresh();
        let changes = st.update(NtBeliefEvent::new(NtBeliefEventKind::Observed, "   "));
        assert!(changes.is_empty(), "空键不该产出任何变更");
        assert!(st.beliefs().is_empty(), "空键不该建出信念");
    }

    #[test]
    fn test_summary_lists_beliefs() {
        let mut st = fresh();
        observe_n(&mut st, "trust", 3);
        let s = st.summary();
        assert!(s.contains("信念"), "自述应提到信念：{s}");
        assert!(s.contains("trust"), "自述应点到信念键：{s}");
    }
}
