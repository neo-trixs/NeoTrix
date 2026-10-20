//! # 人格层 —— 由偏好 + 信念 + 关系涌现出来的「我」
//!
//! ## 吸收来源
//!
//! 抖音创作者「小凌的创造者」意识系统讲义的成长链七段：
//! **经历 → 解释 → 情绪 → 记忆 → 信念 → 行为 → 人格**。
//! 本仓已落地 经历 / 情绪 / 记忆 / 行为（见 `nt_activation::NtGrowthStage::crystal_node()`），
//! 缺口被显式钉住：**解释 / 信念 / 人格**三段。本模块补的是**人格**这一段。
//!
//! 讲义原文（逐字）：
//!
//! > 我给她起点，**但不替她写答案**！
//! > 不是给 AI 写一个「人设」，而是真的让它**通过经历慢慢形成性格**。
//!
//! ## 三条硬不变量（编码进类型，不是编码进注释）
//!
//! 1. **人格只能被算出来，不能被写进去**
//!    —— 本模块**没有** `set_trait` / `new_manual` 之类直写接口；
//!    画像的唯一来源是 `NtPersonaInput`（偏好 / 信念 / 关系 / 当前情感）。
//! 2. **不预置人格**
//!    —— 空输入 ⇒ 空画像 + `confidence = 0` + 自述明说「还没有足够的经历」。
//!    trait 名字是**坐标系**（给人看的维度名），**分数与「是否出现」才是涌现出来的**。
//! 3. **证据不足不许强断言**
//!    —— 每个维度的分数 = `信号 × 证据折减`；证据少 ⇒ 分数被压低 ⇒
//!    过不了死区（|score| < `PERSONA_TRAIT_MIN_SCORE`）就**根本不进画像**。
//!
//! ## 涌现规则（哪类输入 ⇒ 哪个维度、怎么加权）
//!
//! | 维度 | 正极 / 负极 | 来源 | 信号算法 |
//! |---|---|---|---|
//! | `聚焦` | 心思集中 / 兴趣分散 | 偏好键分布 | 注意力份额的**归一化熵**取反（份额 = \|权重\|×样本数）|
//! | `热望` | 渴望强烈 / 比较淡漠 | 偏好强度 | `2·平均\|权重\| − 1`（按样本数加权）|
//! | `开放` | 愿意靠近 / 倾向回避 | 偏好极性 | 按样本数加权的**带符号均值** |
//! | `笃定` | 信念坚定 / 还在犹疑 | 信念强度 | `2·平均\|权重\| − 1`（按证据数加权）|
//! | `开阔` | 见识得广 / 认准一点 | 信念键分布 | 信念份额的**归一化熵** |
//! | `亲近` | 亲近依赖 / 保持距离 | 关系 | `亲密度 − 疏远度`（信任 / 依恋 / 边界 vs 失信 / 边界受损 / 负效价）|
//! | `心境` | 此刻心情明亮 / 此刻有些低落 | 当前情感 | 效价（**此刻**读数）|
//! | `起伏` | 情绪外放 / 情绪内敛 | 当前情感 | `(唤醒度 − 0.5) × 2`（**此刻**读数）|
//!
//! - **证据折减** `temper(e) = 1 − exp(−e / PERSONA_EVIDENCE_SCALE)`：
//!   同一份信号，经历越多越敢下结论；只有 1 次经历 ⇒ 分数被压到很扁。
//! - **可信度** `confidence = 1 − exp(−总证据量 / PERSONA_CONFIDENCE_SCALE)`：
//!   整体证据量（偏好样本 + 信念证据 + 关系互动）决定「我有多确定」。
//! - **死区**：|量化后分数| < `PERSONA_TRAIT_MIN_SCORE` 的维度**不进画像**。
//!
//! ## 「revision」（人格变过几次）的判定口径
//!
//! `revision` **只统计长期维度的签名变化**，签名 = 进入画像的长期维度名单 + 各自的量化分数。
//!
//! - **计入**：偏好/信念/关系变了 ⇒ 长期维度分数变了 ⇒ 签名变了 ⇒ `revision + 1`。
//! - **不计入**：`confidence`（证据量）与 `summary`（措辞、计数）属**记账**，
//!   它们变了不说明「我变成了另一个人」。
//! - **不计入**：`心境` / `起伏` 是**此刻**读数（`PERSONA_MOMENTARY_AXES`），
//!   情绪波动不算人格变化。
//! - **去抖**：分数先量化到 2 位小数再比签名 ⇒ 微小波动不进画像 ⇒ 不会每拍都 +1。
//!
//! ## 依赖
//!
//! - `nt_affect::NtAffect` —— 当前情感标注（只读）。
//! - `nt_yunqi::NtPreference` —— 长期偏好（只读引用；偏好**涌现**，不预置）。
//! - 信念 / 关系用本文件自带的**最小只读视图**（`NtBeliefView` / `NtRelationView`），
//!   **不与** `nt_belief` / `nt_relation` 抢定义（接线时由上层做转换）。
//!
//! **零第三方依赖**：只用 `std` + `serde`（+ 测试里的 `serde_json`）。

use serde::{Deserialize, Serialize};

use super::nt_affect::NtAffect;
use super::nt_yunqi::NtPreference;

// ═══════════════════════════════════════════════════════════════
// 常量（工程口径 —— 讲义只给原则，没给阈值）
// ═══════════════════════════════════════════════════════════════

/// 维度「进入画像」的死区：|量化后分数| 低于它就不说。
///
/// 讲义：「我给她起点，但不替她写答案」⇒ 证据不够时**不说**，而不是换个说法绕过去。
pub const PERSONA_TRAIT_MIN_SCORE: f64 = 0.15;

/// 证据折减的特征规模（条）。
///
/// 折减函数 `1 − exp(−e / SCALE)`：`e = 1` ⇒ 0.15 倍，`e = 3` ⇒ 0.39，
/// `e = 6` ⇒ 0.63，`e = 12` ⇒ 0.86。⇒ 一次经历撑不起一个强断言。
pub const PERSONA_EVIDENCE_SCALE: f64 = 6.0;

/// 整体可信度的特征规模（条）。
///
/// 比 `PERSONA_EVIDENCE_SCALE` 大 ⇒ 「我有多确定」比「某个维度多确定」更保守。
pub const PERSONA_CONFIDENCE_SCALE: f64 = 12.0;

/// 分数量化的小数位（口径步长）。
///
/// 量化到 2 位 ⇒ ① 微小波动不改变签名（去抖）；② 落盘是**短十进制** ⇒ serde 位级往返。
pub const PERSONA_SCORE_DECIMALS: u32 = 2;

/// 「此刻」类维度（来自当前情感，不是长期经历）—— **不计入人格版本**。
pub const PERSONA_MOMENTARY_AXES: [&str; 2] = ["心境", "起伏"];

// ── 维度名（公开常量，便于上层按名查询）─────────────────────────

/// 维度：偏好注意力有多集中。
pub const PERSONA_AXIS_FOCUS: &str = "聚焦";
/// 维度：偏好有多强烈。
pub const PERSONA_AXIS_DRIVE: &str = "热望";
/// 维度：偏好偏趋近还是偏回避。
pub const PERSONA_AXIS_OPEN: &str = "开放";
/// 维度：信念有多笃定。
pub const PERSONA_AXIS_CONFIRM: &str = "笃定";
/// 维度：信念覆盖面有多广。
pub const PERSONA_AXIS_BREADTH: &str = "开阔";
/// 维度：关系上有多亲近。
pub const PERSONA_AXIS_CLOSE: &str = "亲近";
/// 维度：此刻的心境。
pub const PERSONA_AXIS_MOOD: &str = "心境";
/// 维度：此刻的情绪起伏。
pub const PERSONA_AXIS_AROUSAL: &str = "起伏";

/// 维度措辞表：`(维度名, 正极措辞, 负极措辞)`。
///
/// ⚠️ 这里存的是**坐标系**（给人看的维度与措辞），**不是人格结论**：
/// 每个维度的分数与「是否出现」完全由 `NtPersonaInput` 现算（见 `derive_persona`）。
const PERSONA_AXES: &[(&str, &str, &str)] = &[
    (PERSONA_AXIS_FOCUS, "心思集中", "兴趣分散"),
    (PERSONA_AXIS_DRIVE, "渴望强烈", "比较淡漠"),
    (PERSONA_AXIS_OPEN, "愿意靠近", "倾向回避"),
    (PERSONA_AXIS_CONFIRM, "信念坚定", "还在犹疑"),
    (PERSONA_AXIS_BREADTH, "见识得广", "认准一点"),
    (PERSONA_AXIS_CLOSE, "亲近依赖", "保持距离"),
    (PERSONA_AXIS_MOOD, "此刻心情明亮", "此刻有些低落"),
    (PERSONA_AXIS_AROUSAL, "情绪外放", "情绪内敛"),
];

// ═══════════════════════════════════════════════════════════════
// 工具
// ═══════════════════════════════════════════════════════════════

/// 夹紧到 `-1..=1`；`NaN` 归零（`f64::clamp` 遇 `NaN` 会原样返回 `NaN`，故要显式挡）。
fn clamp_pm1(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(-1.0, 1.0)
    }
}

/// 夹紧到 `0..=1`；`NaN` 归零。
fn clamp01(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

/// 量化到指定小数位（落盘口径；短十进制才能 serde 位级往返）。
fn quantize(v: f64, decimals: u32) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    let scale = 10f64.powi(decimals as i32);
    (v * scale).round() / scale
}

/// 证据折减：证据越少，信号被压得越扁。
fn evidence_temper(evidence: u32) -> f64 {
    clamp01(1.0 - (-(evidence as f64) / PERSONA_EVIDENCE_SCALE).exp())
}

/// 整体可信度：证据量决定「我有多确定」。
fn confidence_from_evidence(evidence: u32) -> f64 {
    clamp01(1.0 - (-(evidence as f64) / PERSONA_CONFIDENCE_SCALE).exp())
}

/// 维度措辞（正极 / 负极）。
fn axis_phrases(name: &str) -> (&'static str, &'static str) {
    for (n, pos, neg) in PERSONA_AXES {
        if *n == name {
            return (pos, neg);
        }
    }
    ("", "")
}

/// 某个维度是不是「此刻」读数（不计入人格版本）。
fn is_momentary(name: &str) -> bool {
    PERSONA_MOMENTARY_AXES.contains(&name)
}

// ═══════════════════════════════════════════════════════════════
// 输入（只读）
// ═══════════════════════════════════════════════════════════════

/// 信念的**最小只读视图** —— 刻意不与 `nt_belief` 抢定义。
///
/// 上层接线时把 `nt_belief` 的信念转成本视图即可（**单向依赖**：本模块不认识信念模块）。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NtBeliefView {
    /// 信念键（主题 / 域）。
    #[serde(default)]
    pub key: String,
    /// 信念强度（`-1..=1`，带符号：正 = 相信，负 = 怀疑）。
    #[serde(default)]
    pub weight: f64,
    /// 支撑这条信念的证据条数（**证据量**，决定可信度）。
    #[serde(default)]
    pub evidence: u32,
}

impl NtBeliefView {
    /// 造一条信念视图。
    pub fn new(key: impl Into<String>, weight: f64, evidence: u32) -> Self {
        Self {
            key: key.into(),
            weight,
            evidence,
        }
    }
}

/// 关系的**最小只读视图** —— 刻意不与 `nt_relation` 抢定义。
///
/// ⚠️ 与 `nt_relation::NtRelationState` 的差别：本视图**多带一个 `evidence`**
/// （这段关系里发生过多少件事）—— 那是「证据量」的来源，
/// 关系模块自己**不存**这个数（它的日志长度可由上层换算）。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NtRelationView {
    /// 关系对象标识。
    #[serde(default)]
    pub key: String,
    /// 关系效价（`-1..=1`）。
    #[serde(default)]
    pub valence: f64,
    /// 信任（`0..=1`）。
    #[serde(default)]
    pub trust: f64,
    /// 依恋关怀（`0..=1`）。
    #[serde(default)]
    pub attachment: f64,
    /// 边界舒适度（`0..=1`；低 = 边界被侵犯过）。
    #[serde(default)]
    pub boundary_comfort: f64,
    /// 互动记录条数（**证据量**；0 ⇒ 这段关系还没真正发生过 ⇒ 不进画像）。
    #[serde(default)]
    pub evidence: u32,
}

impl NtRelationView {
    /// 造一段关系视图。
    pub fn new(
        key: impl Into<String>,
        valence: f64,
        trust: f64,
        attachment: f64,
        boundary_comfort: f64,
        evidence: u32,
    ) -> Self {
        Self {
            key: key.into(),
            valence,
            trust,
            attachment,
            boundary_comfort,
            evidence,
        }
    }
}

/// 人格画像的**唯一输入** —— 全部是只读引用。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NtPersonaInput<'a> {
    /// 长期偏好（来自 `nt_yunqi`；偏好是**涌现**出来的，字段私有不可直写）。
    pub preferences: &'a [NtPreference],
    /// 信念（最小只读视图）。
    pub beliefs: &'a [NtBeliefView],
    /// 关系（最小只读视图）。
    pub relations: &'a [NtRelationView],
    /// 当前情感标注。
    pub affect: NtAffect,
}

impl<'a> NtPersonaInput<'a> {
    /// 构造一份输入。
    pub fn new(
        preferences: &'a [NtPreference],
        beliefs: &'a [NtBeliefView],
        relations: &'a [NtRelationView],
        affect: NtAffect,
    ) -> Self {
        Self {
            preferences,
            beliefs,
            relations,
            affect,
        }
    }

    /// 空输入（**还没有任何经历**）⇒ 画像为空。
    pub fn empty() -> NtPersonaInput<'static> {
        NtPersonaInput {
            preferences: &[],
            beliefs: &[],
            relations: &[],
            affect: NtAffect::default(),
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// 输出
// ═══════════════════════════════════════════════════════════════

/// 一个涌现出来的维度（**没有**「人设」那种手写描述）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtPersonaTrait {
    /// 维度名（坐标系里的名字）。
    #[serde(default)]
    pub name: String,
    /// 分数（`-1..=1`）：正 = 落在正极，负 = 落在负极。
    #[serde(default)]
    pub score: f64,
    /// 支撑这个维度的**证据条数**。
    #[serde(default)]
    pub evidence: u32,
    /// 人话依据（来自哪几类证据、多少样本）。
    #[serde(default)]
    pub note: String,
}

/// 人格画像 —— 一次「我是谁」的现算结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtPersonaProfile {
    /// 涌现出来的维度（按 |score| 降序）。
    #[serde(default)]
    pub traits: Vec<NtPersonaTrait>,
    /// 一句中文自述（随输入变化而变化）。
    #[serde(default)]
    pub summary: String,
    /// 可信度 `0..=1`（由证据量决定）。
    #[serde(default)]
    pub confidence: f64,
    /// 画像版本号（长期维度签名变化次数 ⇒ 「人格变过几次」）。
    #[serde(default)]
    pub revision: u64,
}

/// `Default` = **空画像**（还没有任何经历 ⇒ 不预置人格）。
impl Default for NtPersonaProfile {
    fn default() -> Self {
        Self::empty()
    }
}

impl NtPersonaProfile {
    /// 空画像 —— **还没有任何经历**。
    ///
    /// 与 `derive_persona(&NtPersonaInput::empty())` 完全一致。
    pub fn empty() -> Self {
        derive_persona(&NtPersonaInput::empty())
    }

    /// 画像是否为空（一个维度都没涌现出来）。
    pub fn is_empty(&self) -> bool {
        self.traits.is_empty()
    }

    /// 按名字取一个维度。
    pub fn trait_of(&self, name: &str) -> Option<&NtPersonaTrait> {
        self.traits.iter().find(|t| t.name == name)
    }

    /// **长期维度签名** —— `revision` 的判定依据。
    ///
    /// 只含长期维度（不含 `心境` / `起伏` 这类此刻读数）的名字与量化分数。
    pub fn long_term_signature(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for t in &self.traits {
            if is_momentary(&t.name) {
                continue;
            }
            parts.push(format!(
                "{}:{}",
                t.name,
                quantize(t.score, PERSONA_SCORE_DECIMALS)
            ));
        }
        parts.join(";")
    }

    /// 人话解释（逐维度 + 自述 + 可信度）。
    pub fn describe(&self) -> String {
        let mut s = format!("人格画像（第 {} 版）：\n", self.revision);
        if self.traits.is_empty() {
            s.push_str("- （还没有涌现出任何维度）\n");
        } else {
            for t in &self.traits {
                let (pos, neg) = axis_phrases(&t.name);
                let phrase = if t.score >= 0.0 { pos } else { neg };
                s.push_str(&format!(
                    "- {} {:+.2}（{}）：{}\n",
                    t.name, t.score, phrase, t.note
                ));
            }
        }
        s.push_str(&format!("自述：{}\n", self.summary));
        s.push_str(&format!("可信度：{:.2}\n", self.confidence));
        s
    }

    /// 拼成一段可直接交给大模型的文本。
    pub fn to_prompt(&self) -> String {
        let mut s = String::from("【我现在的样子】\n");
        s.push_str(&self.summary);
        s.push('\n');
        for t in &self.traits {
            s.push_str(&format!("- {} {:+.2}：{}\n", t.name, t.score, t.note));
        }
        s.push_str(&format!(
            "（可信度 {:.2}，这是第 {} 版）",
            self.confidence, self.revision
        ));
        s
    }
}

// ═══════════════════════════════════════════════════════════════
// 统计（各证据类的汇总）
// ═══════════════════════════════════════════════════════════════

/// 偏好侧的汇总。
struct PrefStats {
    /// 证据量（样本数之和）。
    samples: u32,
    /// 有分量的偏好键个数。
    keys: usize,
    /// 按样本数加权的带符号均值（`-1..=1`）。
    signed_mean: f64,
    /// 按样本数加权的绝对强度均值（`0..=1`）。
    abs_mean: f64,
    /// 注意力集中度（`1..=-1`：+1 = 全押一个方向，−1 = 完全铺开）。
    concentration: f64,
    /// 主导偏好键。
    top_key: Option<String>,
    /// 主导偏好的注意力份额（`0..=1`）。
    top_share: f64,
}

/// 信念侧的汇总。
struct BeliefStats {
    /// 证据量。
    evidence: u32,
    /// 有分量的信念键个数。
    keys: usize,
    /// 按证据数加权的绝对强度均值（`0..=1`）。
    abs_mean: f64,
    /// 信念分散度（`1..=-1`：+1 = 见多识广，−1 = 认准一点）。
    spread: f64,
    /// 主导信念键。
    top_key: Option<String>,
}

/// 关系侧的汇总。
struct RelationStats {
    /// 证据量（互动记录条数之和）。
    evidence: u32,
    /// 真正发生过互动的关系段数。
    count: usize,
    /// 亲疏信号（`-1..=1`）。
    closeness: f64,
    /// 主导关系键。
    top_key: Option<String>,
}

/// 汇总偏好。
fn pref_stats(prefs: &[NtPreference]) -> PrefStats {
    let mut samples = 0u32;
    let mut weight_total = 0.0f64;
    let mut signed_total = 0.0f64;
    let mut abs_total = 0.0f64;
    let mut mass_total = 0.0f64;
    let mut shares: Vec<(String, f64)> = Vec::new();

    for p in prefs {
        let w = clamp_pm1(p.weight);
        let raw = p.samples as f64;
        if raw <= 0.0 && w == 0.0 {
            // 完全空的记录：既没有经历也没有倾向 ⇒ 不算证据。
            continue;
        }
        let n = if raw > 0.0 { raw } else { 1.0 };
        samples = samples.saturating_add(p.samples);
        weight_total += n;
        signed_total += w * n;
        let mass = w.abs() * n;
        abs_total += mass;
        mass_total += mass;
        if mass > 0.0 {
            shares.push((p.key.clone(), mass));
        }
    }

    let signed_mean = if weight_total > 0.0 {
        clamp_pm1(signed_total / weight_total)
    } else {
        0.0
    };
    let abs_mean = if weight_total > 0.0 {
        clamp01(abs_total / weight_total)
    } else {
        0.0
    };

    // 注意力份额的归一化熵 ⇒ 集中度。
    let keys = shares.len();
    let mut entropy = 0.0f64;
    let mut top_key: Option<String> = None;
    let mut top_mass = 0.0f64;
    for (k, m) in &shares {
        let p = m / mass_total;
        if p > 0.0 {
            entropy -= p * p.ln();
        }
        if *m > top_mass {
            top_mass = *m;
            top_key = Some(k.clone());
        }
    }
    let h_norm = if keys > 1 {
        entropy / (keys as f64).ln()
    } else {
        0.0
    };
    let concentration = clamp_pm1(1.0 - 2.0 * h_norm * (1.0 - 1.0 / keys.max(1) as f64));
    let top_share = if mass_total > 0.0 {
        top_mass / mass_total
    } else {
        0.0
    };

    PrefStats {
        samples,
        keys,
        signed_mean,
        abs_mean,
        concentration,
        top_key,
        top_share,
    }
}

/// 汇总信念。
fn belief_stats(beliefs: &[NtBeliefView]) -> BeliefStats {
    let mut evidence = 0u32;
    let mut weight_total = 0.0f64;
    let mut abs_total = 0.0f64;
    let mut mass_total = 0.0f64;
    let mut shares: Vec<(String, f64)> = Vec::new();

    for b in beliefs {
        let w = clamp_pm1(b.weight);
        let raw = b.evidence as f64;
        if raw <= 0.0 && w == 0.0 {
            continue;
        }
        let n = if raw > 0.0 { raw } else { 1.0 };
        evidence = evidence.saturating_add(b.evidence);
        weight_total += n;
        let mass = w.abs() * n;
        abs_total += mass;
        mass_total += mass;
        if mass > 0.0 {
            shares.push((b.key.clone(), mass));
        }
    }

    let abs_mean = if weight_total > 0.0 {
        clamp01(abs_total / weight_total)
    } else {
        0.0
    };

    let keys = shares.len();
    let mut entropy = 0.0f64;
    let mut top_key: Option<String> = None;
    let mut top_mass = 0.0f64;
    for (k, m) in &shares {
        let p = m / mass_total;
        if p > 0.0 {
            entropy -= p * p.ln();
        }
        if *m > top_mass {
            top_mass = *m;
            top_key = Some(k.clone());
        }
    }
    let h_norm = if keys > 1 {
        entropy / (keys as f64).ln()
    } else {
        0.0
    };
    // 信念的分散度 = 集中度的反面（+ 广 / − 单一）。
    let spread = clamp_pm1(2.0 * h_norm * (1.0 - 1.0 / keys.max(1) as f64) - 1.0);

    BeliefStats {
        evidence,
        keys,
        abs_mean,
        spread,
        top_key,
    }
}

/// 汇总关系。
fn relation_stats(rels: &[NtRelationView]) -> RelationStats {
    let mut evidence = 0u32;
    let mut weight_total = 0.0f64;
    let mut signal_total = 0.0f64;
    let mut count = 0usize;
    let mut top_key: Option<String> = None;
    let mut top_strength = 0.0f64;

    for r in rels {
        if r.evidence == 0 {
            // 还没有任何互动记录 ⇒ 这段关系「不存在」，不是「关系很差」。
            continue;
        }
        let trust = clamp01(r.trust);
        let attachment = clamp01(r.attachment);
        let boundary = clamp01(r.boundary_comfort);
        let valence = clamp_pm1(r.valence);

        // 亲密度：信任 / 依恋 / 边界安全。
        let close = 0.5 * trust + 0.3 * attachment + 0.2 * boundary;
        // 疏远度：不信 / 边界受损 / 负效价。
        let far = 0.5 * (1.0 - trust) + 0.3 * (1.0 - boundary) + 0.2 * (-valence).max(0.0);

        let n = r.evidence as f64;
        evidence = evidence.saturating_add(r.evidence);
        weight_total += n;
        signal_total += (close - far).clamp(-1.0, 1.0) * n;
        count += 1;

        if n > top_strength {
            top_strength = n;
            top_key = Some(r.key.clone());
        }
    }

    let closeness = if weight_total > 0.0 {
        clamp_pm1(signal_total / weight_total)
    } else {
        0.0
    };

    RelationStats {
        evidence,
        count,
        closeness,
        top_key,
    }
}

// ═══════════════════════════════════════════════════════════════
// 涌现
// ═══════════════════════════════════════════════════════════════

/// 由输入**现算**一份人格画像（**唯一**的画像来源）。
///
/// ⛔ 全模块**没有**直写接口：想让画像变，只能改输入（经历）。
pub fn derive_persona(input: &NtPersonaInput) -> NtPersonaProfile {
    let ps = pref_stats(input.preferences);
    let bs = belief_stats(input.beliefs);
    let rs = relation_stats(input.relations);
    let total_evidence = ps
        .samples
        .saturating_add(bs.evidence)
        .saturating_add(rs.evidence);

    let mut traits: Vec<NtPersonaTrait> = Vec::new();

    // ── 偏好 → 聚焦 / 热望 / 开放 ──────────────────────────────
    if ps.samples > 0 && ps.keys > 0 {
        let temper = evidence_temper(ps.samples);
        push_trait(
            &mut traits,
            PERSONA_AXIS_FOCUS,
            ps.concentration * temper,
            ps.samples,
            format!(
                "偏好集中在 {} 个方向（主导「{}」占 {:.0}%，共 {} 次偏好样本）",
                ps.keys,
                ps.top_key.as_deref().unwrap_or("未命名"),
                ps.top_share * 100.0,
                ps.samples
            ),
        );
        push_trait(
            &mut traits,
            PERSONA_AXIS_DRIVE,
            (2.0 * ps.abs_mean - 1.0) * temper,
            ps.samples,
            format!(
                "偏好的平均强度 {:.2}（按样本数加权，{} 次样本、{} 个方向）",
                ps.abs_mean, ps.samples, ps.keys
            ),
        );
        push_trait(
            &mut traits,
            PERSONA_AXIS_OPEN,
            ps.signed_mean * temper,
            ps.samples,
            format!(
                "偏好整体偏{}（带符号均值 {:+.2}，{} 次样本）",
                if ps.signed_mean >= 0.0 {
                    "趋近"
                } else {
                    "回避"
                },
                ps.signed_mean,
                ps.samples
            ),
        );
    }

    // ── 信念 → 笃定 / 开阔 ────────────────────────────────────
    if bs.evidence > 0 && bs.keys > 0 {
        let temper = evidence_temper(bs.evidence);
        push_trait(
            &mut traits,
            PERSONA_AXIS_CONFIRM,
            (2.0 * bs.abs_mean - 1.0) * temper,
            bs.evidence,
            format!(
                "信念的平均强度 {:.2}（按证据数加权，{} 条证据、{} 个主题）",
                bs.abs_mean, bs.evidence, bs.keys
            ),
        );
        push_trait(
            &mut traits,
            PERSONA_AXIS_BREADTH,
            bs.spread * temper,
            bs.evidence,
            format!(
                "信念覆盖 {} 个主题（主导「{}」，共 {} 条证据）",
                bs.keys,
                bs.top_key.as_deref().unwrap_or("未命名"),
                bs.evidence
            ),
        );
    }

    // ── 关系 → 亲近 ───────────────────────────────────────────
    if rs.evidence > 0 && rs.count > 0 {
        let temper = evidence_temper(rs.evidence);
        push_trait(
            &mut traits,
            PERSONA_AXIS_CLOSE,
            rs.closeness * temper,
            rs.evidence,
            format!(
                "{} 段关系整体偏{}（主要「{}」，共 {} 条互动记录）",
                rs.count,
                if rs.closeness >= 0.0 {
                    "亲近"
                } else {
                    "疏远"
                },
                rs.top_key.as_deref().unwrap_or("未命名"),
                rs.evidence
            ),
        );
    }

    // ── 当前情感 → 心境 / 起伏（此刻读数）─────────────────────
    if total_evidence > 0 {
        let mood = clamp_pm1(input.affect.valence);
        push_trait(
            &mut traits,
            PERSONA_AXIS_MOOD,
            mood,
            total_evidence,
            format!(
                "此刻的情感标注（效价 {:+.2}，共 {} 条经历垫着）",
                input.affect.valence, total_evidence
            ),
        );
        // 唤醒度 0.0 = 没有情感信息（`NtAffect::default()`）⇒ 不说话。
        if input.affect.arousal > 0.0 {
            push_trait(
                &mut traits,
                PERSONA_AXIS_AROUSAL,
                clamp_pm1((input.affect.arousal - 0.5) * 2.0),
                total_evidence,
                format!(
                    "此刻的情感标注（唤醒度 {:.2}，共 {} 条经历垫着）",
                    input.affect.arousal, total_evidence
                ),
            );
        }
    }

    // 按 |score| 降序（同分按名字，保证输出稳定可比）。
    traits.sort_by(|a, b| {
        let ord = b
            .score
            .abs()
            .partial_cmp(&a.score.abs())
            .unwrap_or(std::cmp::Ordering::Equal);
        if ord == std::cmp::Ordering::Equal {
            a.name.cmp(&b.name)
        } else {
            ord
        }
    });

    let confidence = quantize(
        confidence_from_evidence(total_evidence),
        PERSONA_SCORE_DECIMALS,
    );
    let summary = build_summary(&traits, &ps, &bs, &rs, confidence, total_evidence);

    NtPersonaProfile {
        traits,
        summary,
        confidence,
        revision: 0,
    }
}

/// 追加一个维度：量化 → 过死区 → 保留。
fn push_trait(out: &mut Vec<NtPersonaTrait>, name: &str, score: f64, evidence: u32, note: String) {
    let q = quantize(clamp_pm1(score), PERSONA_SCORE_DECIMALS);
    if q.abs() < PERSONA_TRAIT_MIN_SCORE {
        // 证据不足 / 信号太弱 ⇒ 不说（不是换个说法绕过去）。
        return;
    }
    out.push(NtPersonaTrait {
        name: name.to_string(),
        score: q,
        evidence,
        note,
    });
}

/// 生成自述（中文；随输入变化而变化）。
fn build_summary(
    traits: &[NtPersonaTrait],
    ps: &PrefStats,
    bs: &BeliefStats,
    rs: &RelationStats,
    confidence: f64,
    total_evidence: u32,
) -> String {
    if traits.is_empty() {
        return String::from(
            "还没有足够的经历，我说不清自己是什么样子——只能等经历真的累积起来，再慢慢长出自己的样子。",
        );
    }

    let phrases: Vec<String> = traits
        .iter()
        .map(|t| {
            let (pos, neg) = axis_phrases(&t.name);
            if t.score >= 0.0 {
                pos.to_string()
            } else {
                neg.to_string()
            }
        })
        .collect();

    let long_term = traits.iter().any(|t| !is_momentary(&t.name));
    let mut s = String::new();
    if long_term {
        s.push_str(&format!(
            "到目前为止，我的经历把我推成了这样：{}。",
            phrases.join("、")
        ));
    } else {
        s.push_str(&format!(
            "长期的那部分我还没长出来，眼下只是{}。",
            phrases.join("、")
        ));
    }

    let mut evidence_bits: Vec<String> = Vec::new();
    if let Some(k) = ps.top_key.as_deref() {
        evidence_bits.push(format!("「{}」的偏好 {} 次", k, ps.samples));
    }
    if bs.keys > 0 {
        evidence_bits.push(format!("{} 条信念证据", bs.evidence));
    }
    if let Some(k) = rs.top_key.as_deref() {
        evidence_bits.push(format!("「{}」这段关系", k));
    }
    if !evidence_bits.is_empty() {
        s.push_str(&format!(
            "让我变成这样的主要是{}。",
            evidence_bits.join("、")
        ));
    }
    s.push_str(&format!(
        "这些话我现在只有 {:.0}% 的底气（共 {} 条经历）——还只是现在的我，不是定论。",
        confidence * 100.0,
        total_evidence
    ));
    s
}

/// 由输入重算画像，并**沿用上一版的版本号**（除非画像内容真的变了）。
///
/// 去抖口径见模块头：「revision 只统计长期维度签名变化」。
pub fn revise_persona(input: &NtPersonaInput, previous: &NtPersonaProfile) -> NtPersonaProfile {
    let mut next = derive_persona(input);
    let changed = next.long_term_signature() != previous.long_term_signature();
    next.revision = if changed {
        previous.revision.saturating_add(1)
    } else {
        previous.revision
    };
    next
}

// ═══════════════════════════════════════════════════════════════
// 测试
// ═══════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    /// 造一条偏好。
    fn pref(key: &str, weight: f64, samples: u32) -> NtPreference {
        NtPreference {
            key: key.to_string(),
            weight,
            samples,
            last_at: 1_700_000_000,
        }
    }

    /// 造一条信念。
    fn belief(key: &str, weight: f64, evidence: u32) -> NtBeliefView {
        NtBeliefView::new(key, weight, evidence)
    }

    /// 造一段关系。
    fn relation(
        key: &str,
        valence: f64,
        trust: f64,
        attachment: f64,
        boundary: f64,
        evidence: u32,
    ) -> NtRelationView {
        NtRelationView::new(key, valence, trust, attachment, boundary, evidence)
    }

    /// 强偏好输入（正向、单一方向、样本充足）。
    fn strong_preference_input<'a>(prefs: &'a [NtPreference]) -> NtPersonaInput<'a> {
        NtPersonaInput {
            preferences: prefs,
            beliefs: &[],
            relations: &[],
            affect: NtAffect::new(0.4, 0.5),
        }
    }

    // ── 1. 空输入 ⇒ 不预置人格 ────────────────────────────────

    #[test]
    fn test_empty_input_yields_no_trait_zero_confidence_and_honest_summary() {
        let profile = derive_persona(&NtPersonaInput::empty());
        assert!(
            profile.traits.is_empty(),
            "还没有经历时不得涌现出任何维度：{:?}",
            profile.traits
        );
        assert_eq!(profile.confidence, 0.0, "没有证据 ⇒ 可信度必须是 0");
        assert_eq!(profile.revision, 0);
        assert!(
            profile.summary.contains("还没有"),
            "自述必须明说经历不够：{}",
            profile.summary
        );
        assert!(
            profile.summary.contains("经历"),
            "自述应点明缺的是经历：{}",
            profile.summary
        );
    }

    #[test]
    fn test_profile_carries_no_preset_trait_names() {
        // 「不预置人格」的可测代理：空画像的序列化结果里不得出现任何维度名。
        let profile = NtPersonaProfile::empty();
        let json = match serde_json::to_string(&profile) {
            Ok(j) => j,
            Err(e) => panic!("序列化失败：{}", e),
        };
        for (name, _, _) in PERSONA_AXES {
            assert!(
                !json.contains(*name),
                "空画像里不该出现维度名「{}」：{}",
                name,
                json
            );
        }
        // 同样，输入全空时不得凭空冒出维度。
        let profile = derive_persona(&NtPersonaInput::empty());
        assert!(profile.is_empty());
        assert_eq!(profile.confidence, 0.0);
    }

    #[test]
    fn test_empty_profile_equals_derive_on_empty_input() {
        assert_eq!(
            NtPersonaProfile::empty(),
            derive_persona(&NtPersonaInput::empty())
        );
    }

    // ── 2. 偏好 ⇒ 维度 ────────────────────────────────────────

    #[test]
    fn test_strong_preference_produces_trait() {
        let prefs = vec![pref("music", 0.9, 8)];
        let profile = derive_persona(&strong_preference_input(&prefs));
        assert!(!profile.traits.is_empty(), "强偏好应涌现出维度");
        let drive = profile
            .trait_of(PERSONA_AXIS_DRIVE)
            .expect("应有「热望」维度");
        assert!(drive.score > 0.0, "强偏好 ⇒ 热望为正：{drive:?}");
        assert!(drive.evidence >= 8, "证据数应来自样本数：{drive:?}");
        let open = profile
            .trait_of(PERSONA_AXIS_OPEN)
            .expect("应有「开放」维度");
        assert!(open.score > 0.0, "正向偏好 ⇒ 开放为正：{open:?}");
        let focus = profile
            .trait_of(PERSONA_AXIS_FOCUS)
            .expect("应有「聚焦」维度");
        assert!(focus.score > 0.0, "单一方向的偏好 ⇒ 聚焦为正：{focus:?}");
    }

    #[test]
    fn test_negative_preference_pushes_open_negative() {
        let prefs = vec![pref("crowding", -0.8, 8)];
        let profile = derive_persona(&strong_preference_input(&prefs));
        let open = profile
            .trait_of(PERSONA_AXIS_OPEN)
            .expect("应有「开放」维度");
        assert!(open.score < 0.0, "负向偏好 ⇒ 开放为负：{open:?}");
    }

    #[test]
    fn test_trait_note_states_the_evidence() {
        let prefs = vec![pref("music", 0.9, 8)];
        let profile = derive_persona(&strong_preference_input(&prefs));
        for t in &profile.traits {
            assert!(!t.note.trim().is_empty(), "维度必须能说明依据：{t:?}");
            assert!(
                t.note.contains("8") || t.note.contains("0.9") || t.note.contains("music"),
                "依据里应能看到样本数/来源：{t:?}"
            );
        }
    }

    // ── 3. 信念 ⇒ 维度 ────────────────────────────────────────

    #[test]
    fn test_strong_belief_produces_trait() {
        let beliefs = vec![belief("causality", 0.85, 6)];
        let profile = derive_persona(&NtPersonaInput {
            preferences: &[],
            beliefs: &beliefs,
            relations: &[],
            affect: NtAffect::default(),
        });
        let confirm = profile
            .trait_of(PERSONA_AXIS_CONFIRM)
            .expect("应有「笃定」维度");
        assert!(confirm.score > 0.0, "强信念 ⇒ 笃定为正：{confirm:?}");
        assert_eq!(confirm.evidence, 6, "证据数应来自信念的证据数");
        let breadth = profile
            .trait_of(PERSONA_AXIS_BREADTH)
            .expect("应有「开阔」维度");
        assert!(breadth.score < 0.0, "单一主题 ⇒ 开阔为负：{breadth:?}");
    }

    // ── 4. 关系 ⇒ 维度 ────────────────────────────────────────

    #[test]
    fn test_high_trust_relation_produces_trait() {
        let rels = vec![relation("他", 0.7, 0.9, 0.8, 1.0, 4)];
        let profile = derive_persona(&NtPersonaInput {
            preferences: &[],
            beliefs: &[],
            relations: &rels,
            affect: NtAffect::default(),
        });
        let close = profile
            .trait_of(PERSONA_AXIS_CLOSE)
            .expect("应有「亲近」维度");
        assert!(close.score > 0.0, "高信任高依恋 ⇒ 亲近为正：{close:?}");
        assert_eq!(close.evidence, 4);
    }

    #[test]
    fn test_harmed_relation_pushes_close_negative() {
        let rels = vec![relation("他", -0.8, 0.0, 0.1, 0.05, 4)];
        let profile = derive_persona(&NtPersonaInput {
            preferences: &[],
            beliefs: &[],
            relations: &rels,
            affect: NtAffect::default(),
        });
        let close = profile
            .trait_of(PERSONA_AXIS_CLOSE)
            .expect("应有「亲近」维度");
        assert!(close.score < 0.0, "被伤害过的关系 ⇒ 亲近为负：{close:?}");
    }

    #[test]
    fn test_relation_without_evidence_is_ignored() {
        // 还没发生过互动的关系 = 「不存在」，不是「关系很差」。
        let rels = vec![relation("陌生人", 0.0, 0.0, 0.0, 0.0, 0)];
        let profile = derive_persona(&NtPersonaInput {
            preferences: &[],
            beliefs: &[],
            relations: &rels,
            affect: NtAffect::default(),
        });
        assert!(
            profile.trait_of(PERSONA_AXIS_CLOSE).is_none(),
            "没有互动记录的关系不该进画像：{:?}",
            profile.traits
        );
        assert_eq!(profile.confidence, 0.0);
    }

    // ── 5. 证据量 ⇒ 可信度 ────────────────────────────────────

    #[test]
    fn test_more_evidence_raises_confidence() {
        let thin = vec![pref("music", 0.5, 1)];
        let thick = vec![pref("music", 0.5, 20)];
        let c_thin = derive_persona(&strong_preference_input(&thin)).confidence;
        let c_thick = derive_persona(&strong_preference_input(&thick)).confidence;
        assert!(c_thick > c_thin, "证据量↑ ⇒ 可信度↑：{c_thin} → {c_thick}");
        assert!(c_thin > 0.0, "有一份证据就不该是 0：{c_thin}");
        assert!(c_thick <= 1.0, "可信度不得越界：{c_thick}");
    }

    #[test]
    fn test_thin_evidence_cannot_produce_a_strong_claim() {
        // 同一条强信号，证据只有 1 次 vs 12 次 ⇒ 分数必须被压低。
        let thin = vec![pref("music", 0.9, 1)];
        let thick = vec![pref("music", 0.9, 12)];
        let s_thin = derive_persona(&strong_preference_input(&thin))
            .trait_of(PERSONA_AXIS_DRIVE)
            .map(|t| t.score)
            .unwrap_or(0.0);
        let s_thick = derive_persona(&strong_preference_input(&thick))
            .trait_of(PERSONA_AXIS_DRIVE)
            .map(|t| t.score)
            .unwrap_or(0.0);
        assert!(
            s_thick > s_thin,
            "同样的信号，证据多才敢下重话：{s_thin} → {s_thick}"
        );
    }

    // ── 6. 可塑性 ─────────────────────────────────────────────

    #[test]
    fn test_profile_is_plastic_when_underlying_state_changes() {
        let before_prefs = vec![pref("music", 0.9, 8)];
        let before = derive_persona(&strong_preference_input(&before_prefs));
        let after_prefs = vec![pref("music", 0.1, 8)];
        let after = derive_persona(&strong_preference_input(&after_prefs));
        let b = before.trait_of(PERSONA_AXIS_DRIVE).expect("应有热望").score;
        let a = after
            .trait_of(PERSONA_AXIS_DRIVE)
            .map(|t| t.score)
            .unwrap_or(0.0);
        assert!(a < b, "底层偏好变了 ⇒ 画像必须跟着变：{b} → {a}");
    }

    #[test]
    fn test_summary_changes_with_input() {
        let warm = vec![pref("music", 0.9, 8)];
        let cold = vec![pref("music", -0.9, 8)];
        let s_warm = derive_persona(&strong_preference_input(&warm)).summary;
        let s_cold = derive_persona(&strong_preference_input(&cold)).summary;
        assert_ne!(s_warm, s_cold, "输入变了，说出来的话必须变");
        assert!(s_warm.chars().any(|c| c as u32 > 0x4E00), "自述应为中文");
    }

    // ── 7. revision 去抖 ──────────────────────────────────────

    #[test]
    fn test_revision_does_not_increase_when_profile_unchanged() {
        let prefs = vec![pref("music", 0.9, 8)];
        let first = derive_persona(&strong_preference_input(&prefs));
        // 同样的输入再算一遍 ⇒ 内容一模一样 ⇒ 版本号不该动。
        let again = revise_persona(&strong_preference_input(&prefs), &first);
        assert_eq!(again.revision, first.revision, "内容没变不得 +1");
        assert_eq!(again.traits, first.traits, "内容没变画像应完全一致");
        // 反复重算也不该涨版本。
        let mut current = first.clone();
        for _ in 0..5 {
            current = revise_persona(&strong_preference_input(&prefs), &current);
        }
        assert_eq!(current.revision, first.revision);
    }

    #[test]
    fn test_revision_increases_when_profile_changes() {
        let prefs = vec![pref("music", 0.9, 8)];
        let first = derive_persona(&strong_preference_input(&prefs));
        let changed = vec![pref("music", -0.9, 8)];
        let second = revise_persona(&strong_preference_input(&changed), &first);
        assert_eq!(
            second.revision,
            first.revision + 1,
            "画像内容变了 ⇒ 版本号 +1"
        );
        assert_ne!(second.long_term_signature(), first.long_term_signature());
    }

    #[test]
    fn test_revision_counts_long_term_changes_only() {
        // 此刻读数（心境 / 起伏）变化**不算**人格变化。
        let prefs = vec![pref("music", 0.9, 8)];
        let calm = derive_persona(&NtPersonaInput {
            preferences: &prefs,
            beliefs: &[],
            relations: &[],
            affect: NtAffect::new(0.3, 0.5),
        });
        let excited = revise_persona(
            &NtPersonaInput {
                preferences: &prefs,
                beliefs: &[],
                relations: &[],
                affect: NtAffect::new(0.9, 0.5),
            },
            &calm,
        );
        assert_eq!(excited.revision, calm.revision, "情绪波动不算「人格变了」");
    }

    // ── 8. 区间夹紧 ────────────────────────────────────────────

    #[test]
    fn test_all_scores_are_clamped_to_legal_range() {
        let prefs = vec![pref("music", 99.0, 1000), pref("code", -99.0, 1000)];
        let beliefs = vec![belief("x", 42.0, 1000)];
        let rels = vec![relation("他", 7.0, 5.0, 5.0, -3.0, 1000)];
        let profile = derive_persona(&NtPersonaInput {
            preferences: &prefs,
            beliefs: &beliefs,
            relations: &rels,
            affect: NtAffect::new(9.0, 9.0),
        });
        for t in &profile.traits {
            assert!(
                (-1.0..=1.0).contains(&t.score),
                "{} 的分数越界：{}",
                t.name,
                t.score
            );
            assert!(t.score.is_finite(), "{} 的分数不是有限数", t.name);
        }
        assert!(
            (0.0..=1.0).contains(&profile.confidence),
            "可信度越界：{}",
            profile.confidence
        );
    }

    #[test]
    fn test_nan_input_does_not_poison_the_profile() {
        let prefs = vec![pref("music", f64::NAN, 4)];
        let beliefs = vec![belief("x", f64::NAN, 4)];
        let rels = vec![relation("他", f64::NAN, f64::NAN, f64::NAN, f64::NAN, 4)];
        let profile = derive_persona(&NtPersonaInput {
            preferences: &prefs,
            beliefs: &beliefs,
            relations: &rels,
            affect: NtAffect::new(f64::NAN, f64::NAN),
        });
        for t in &profile.traits {
            assert!(t.score.is_finite(), "{} 的分数必须是有限数", t.name);
        }
        assert!(profile.confidence.is_finite());
    }

    // ── 9. 排序 ────────────────────────────────────────────────

    #[test]
    fn test_traits_are_sorted_by_absolute_score_descending() {
        let prefs = vec![pref("music", 0.9, 8), pref("code", 0.6, 6)];
        let profile = derive_persona(&strong_preference_input(&prefs));
        for w in profile.traits.windows(2) {
            assert!(
                w[0].score.abs() >= w[1].score.abs(),
                "维度必须按 |score| 降序：{:?} 然后 {:?}",
                w[0],
                w[1]
            );
        }
    }

    // ── 10. serde ─────────────────────────────────────────────

    #[test]
    fn test_serde_roundtrip_is_equivalent() {
        let prefs = vec![pref("music", 0.9, 8), pref("code", -0.4, 5)];
        let beliefs = vec![belief("causality", 0.7, 6)];
        let rels = vec![relation("他", 0.6, 0.8, 0.7, 0.9, 5)];
        let profile = derive_persona(&NtPersonaInput {
            preferences: &prefs,
            beliefs: &beliefs,
            relations: &rels,
            affect: NtAffect::new(0.35, 0.55),
        });
        let json = match serde_json::to_string(&profile) {
            Ok(j) => j,
            Err(e) => panic!("序列化失败：{}", e),
        };
        let back: NtPersonaProfile = match serde_json::from_str(&json) {
            Ok(b) => b,
            Err(e) => panic!("反序列化失败：{}", e),
        };
        assert_eq!(profile, back, "serde 往返应当完全等价");
    }

    #[test]
    fn test_missing_fields_default() {
        // 老快照 / 残缺快照 ⇒ 缺字段全部走 default，不得整盘解析失败。
        let raw = r#"{"traits":[],"summary":"还没有足够的经历"}"#;
        let profile: NtPersonaProfile = match serde_json::from_str(raw) {
            Ok(p) => p,
            Err(e) => panic!("缺字段的老快照应可读：{}", e),
        };
        assert_eq!(profile.traits.len(), 0);
        assert_eq!(profile.confidence, 0.0, "缺省可信度应为 0");
        assert_eq!(profile.revision, 0, "缺省版本号应为 0");
        // 视图类型同样要能兜底。
        let view: NtBeliefView = match serde_json::from_str(r#"{"key":"x"}"#) {
            Ok(v) => v,
            Err(e) => panic!("信念视图缺字段应可读：{}", e),
        };
        assert_eq!(view.key, "x");
        assert_eq!(view.weight, 0.0);
        assert_eq!(view.evidence, 0);
    }

    // ── 11. 解释文本 ──────────────────────────────────────────

    #[test]
    fn test_describe_and_prompt_are_useful() {
        let prefs = vec![pref("music", 0.9, 8)];
        let profile = derive_persona(&strong_preference_input(&prefs));
        let d = profile.describe();
        assert!(
            d.contains("聚焦") || d.contains("热望"),
            "解释应列出维度：{d}"
        );
        assert!(d.contains("可信度"), "解释应给出可信度：{d}");
        let p = profile.to_prompt();
        assert!(p.contains(&profile.summary), "prompt 应包含自述：{p}");
    }

    #[test]
    fn test_momentary_axes_are_excluded_from_signature() {
        let prefs = vec![pref("music", 0.9, 8)];
        let calm = derive_persona(&NtPersonaInput {
            preferences: &prefs,
            beliefs: &[],
            relations: &[],
            affect: NtAffect::new(0.2, 0.5),
        });
        let sig = calm.long_term_signature();
        assert!(!sig.contains(PERSONA_AXIS_MOOD), "此刻读数不入签名：{sig}");
        assert!(
            !sig.contains(PERSONA_AXIS_AROUSAL),
            "此刻读数不入签名：{sig}"
        );
        assert!(sig.contains(PERSONA_AXIS_DRIVE), "长期维度应入签名：{sig}");
    }
}
