//! # 精华记录 —— 晶体**只**吸收蒸馏后的逻辑与情感
//!
//! ## 为什么要有这一层（2026-10-21 用户裁决）
//!
//! > 「吸收到晶体的只能是**蒸馏后的精华逻辑知识和情感**。」
//!
//! ⇒ 原始转写（ASR 全文）是**素材**，不是**知识**：
//! - 它**词密度低**（一段话里只有一个论点 ⇒ 检索时被同域其它文档挤下去）；
//! - 它**没有情绪**（原材料不带 valence/arousal ⇒ 晶体的情感层接不上）；
//! - 它**不可衰减**（一整块原文没有 S/D 之分 ⇒ 讲义的遗忘模型用不上）。
//!
//! ⇒ 本模块定义**精华记录**的契约：每条精华 = **机制**（逻辑）＋ **情感标注** ＋ **出处**
//! ＋ **意义/细节**，并**用代码强制**「原始长文本进不来」。
//!
//! ## 守卫（`NtEssence::validate`）—— 这是硬约束，不是建议
//!
//! 1. `mechanism` 非空 ⇒ 没有「只有描述没有机制」的条目；
//! 2. `evidence.quote` 非空 ＋ `evidence.source_id` 非空 ⇒ **可回溯**（不许凭空断言）；
//! 3. `affect` 必须**显式**给出（valence/arousal 不得为"默认 0"混过去）；
//! 4. `significance` / `detail` 落在 (0,1] ⇒ 讲义的遗忘模型可直接作用；
//! 5. ⛔ **正文长度上限**（`MAX_ESSENCE_CHARS`）⇒ **原始转写进不来**：
//!    只允许"蒸馏后的一段话"，不允许"整篇原文"。

use serde::{Deserialize, Serialize};

use super::consciousness::MemoryType;
use super::nt_activation::MemoryDepth;
use super::nt_affect::NtAffect;

/// 一条精华的**机制**正文长度上限。
///
/// ⛔ 这才是真正拦住原始转写的那道门：一条**机制**是 1–3 句话（几百字以内）；
/// 超过 ⇒ 它是**素材**不是**机制** ⇒ 拒绝。
/// ⚠️ 教训（2026-10-21 实测）：初版把上限放在「整条正文 1200 字」，
/// 结果 900 字的转写片段**照样通过** ⇒ 门形同虚设（"结构上不可能失败"）。
pub const MAX_MECHANISM_CHARS: usize = 300;

/// 一条精华记录的**总正文**长度上限（含出处/原文/情感/标签）。
pub const MAX_ESSENCE_CHARS: usize = 700;

/// **原文引句**的长度上限 —— 引句是逐字，可长，但不许变成整篇。
pub const MAX_QUOTE_CHARS: usize = 400;

/// 精华的出处（可回溯到具体视频与时间点）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NtEssenceEvidence {
    /// 原文引句（可回溯到视频）。
    pub quote: String,
    /// 来源标识（视频 id / 文档路径 / 提交号）。
    pub source_id: String,
    /// 来源内的时间点（秒）或章节；未知则空串。
    #[serde(default)]
    pub source_ts: String,
    /// 来源类型：`video` / `doc` / `code` / `paper`。
    #[serde(default = "default_source_kind")]
    pub source_kind: String,
}

fn default_source_kind() -> String {
    "doc".to_string()
}

/// 一条**精华**：机制（逻辑）＋ 情感 ＋ 出处 ＋ 意义/细节。
///
/// ⛔ **不预置人格结论**：本条是**知识/机制**的记录，
/// 不是"小凌喜欢什么"那种人设（人设属 `nt_persona` 的涌现层）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtEssence {
    /// 稳定 id（内容派生 ⇒ 幂等）。
    pub id: String,
    /// 标题（一句话）。
    pub title: String,
    /// **机制**（蒸馏后的逻辑）：说清「什么变量、什么关系、什么后果」。
    pub mechanism: String,
    /// 出处（可回溯）。
    pub evidence: NtEssenceEvidence,
    /// **情感** —— 讲义里「意义强度」的一半：这件事对晶体的情绪重量。
    pub affect: NtAffect,
    /// **意义强度 S**（0..1）：长期还剩多少。
    #[serde(default = "default_one")]
    pub significance: f64,
    /// **细节完整度 D**（0..1）：细节还剩多少（衰减快）。
    #[serde(default = "default_one")]
    pub detail: f64,
    /// 领域（归入哪个知识域）。
    #[serde(default = "default_domain")]
    pub domain: String,
    /// 识海层位。
    #[serde(default = "default_depth")]
    pub depth: MemoryDepth,
    /// 标签（便于检索与聚类）。
    #[serde(default)]
    pub tags: Vec<String>,
    /// 记忆类型（默认 `Lesson`：它是一条被验证过的经验/机制）。
    #[serde(default = "default_memory_type")]
    pub memory_type: MemoryType,
}

fn default_one() -> f64 {
    1.0
}

fn default_domain() -> String {
    "essence".to_string()
}

fn default_depth() -> MemoryDepth {
    MemoryDepth::Active
}

fn default_memory_type() -> MemoryType {
    MemoryType::Lesson
}

impl NtEssence {
    /// 构造一条精华（`id` 留空 ⇒ 由内容派生）。
    pub fn new(
        title: impl Into<String>,
        mechanism: impl Into<String>,
        evidence: NtEssenceEvidence,
        affect: NtAffect,
    ) -> Self {
        let title = title.into();
        let mechanism = mechanism.into();
        let id = format!(
            "E-{}",
            &content_fingerprint(&format!("{title}\u{1}{mechanism}"))[..10]
        );
        Self {
            id,
            title,
            mechanism,
            evidence,
            affect,
            significance: 1.0,
            detail: 1.0,
            domain: "essence".to_string(),
            depth: MemoryDepth::Active,
            tags: Vec::new(),
            memory_type: MemoryType::Lesson,
        }
    }

    /// 精华正文（写进晶体记忆的内容）：机制 ＋ 出处 ＋ 情感 ＋ 标签。
    pub fn body(&self) -> String {
        let mut lines = vec![
            format!("【机制】{}", self.mechanism),
            format!(
                "【出处】{} {}",
                self.evidence.source_id, self.evidence.source_ts
            ),
        ];
        if !self.evidence.quote.is_empty() {
            lines.push(format!("【原文】{}", self.evidence.quote));
        }
        lines.push(format!(
            "【情感】valence={:+.2} arousal={:.2}",
            self.affect.valence, self.affect.arousal
        ));
        lines.push(format!(
            "【意义 S={:.2} / 细节 D={:.2}】",
            self.significance, self.detail
        ));
        if !self.tags.is_empty() {
            lines.push(format!("【标签】{}", self.tags.join(" · ")));
        }
        lines.join("\n")
    }

    /// **守卫**：不满足契约 ⇒ 返回 `Err`（拒绝入晶体）。
    ///
    /// ⛔ 关键项：正文长度上限 ⇒ **原始转写进不来**。
    pub fn validate(&self) -> Result<(), String> {
        if self.title.trim().is_empty() {
            return Err("精华缺标题".to_string());
        }
        if self.mechanism.trim().is_empty() {
            return Err("精华缺机制（只有描述没有机制的不许入晶体）".to_string());
        }
        if self.evidence.quote.trim().is_empty() {
            return Err("精华缺原文引句（不许凭空断言）".to_string());
        }
        if self.evidence.source_id.trim().is_empty() {
            return Err("精华缺出处标识（不可回溯的不许入晶体）".to_string());
        }
        // ⛔ 先看**机制**本身：一段机制最多 300 字 ⇒ 转写片段必然超限
        if self.mechanism.chars().count() > MAX_MECHANISM_CHARS {
            return Err(format!(
                "机制过长（{} > {} 字）—— 这是原始素材，不是蒸馏后的精华",
                self.mechanism.chars().count(),
                MAX_MECHANISM_CHARS
            ));
        }
        if self.evidence.quote.chars().count() > MAX_QUOTE_CHARS {
            return Err(format!(
                "原文引句过长（{} > {} 字）—— 引句须是片段，不是整篇",
                self.evidence.quote.chars().count(),
                MAX_QUOTE_CHARS
            ));
        }
        let body = self.body();
        if body.chars().count() > MAX_ESSENCE_CHARS {
            return Err(format!(
                "精华正文过长（{} > {}）—— 这是原始素材，不是蒸馏后的精华",
                body.chars().count(),
                MAX_ESSENCE_CHARS
            ));
        }
        if !(0.0..=1.0).contains(&self.significance) || !(0.0..=1.0).contains(&self.detail) {
            return Err("意义强度/细节完整度必须落在 0..1".to_string());
        }
        if !(-1.0..=1.0).contains(&self.affect.valence)
            || !(0.0..=1.0).contains(&self.affect.arousal)
        {
            return Err("情感标注越界（valence -1..1 / arousal 0..1）".to_string());
        }
        Ok(())
    }
}

/// 内容指纹（用于派生稳定 id）—— 纯 FNV-1a，**不依赖** `DefaultHasher`
/// （后者每个进程种子不同 ⇒ 跨进程 id 不稳定 ⇒ 幂等失效）。
pub fn content_fingerprint(s: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> NtEssence {
        NtEssence::new(
            "记忆衰减要分开意义与细节",
            "细节 D 按距上次被想起衰减，意义 S 按距创建衰减；情绪残留与巩固程度减缓衰减，干扰加速细节流失。",
            NtEssenceEvidence {
                quote: "意义强度和细节完整度必须分开".to_string(),
                source_id: "video:7683930568145161506".to_string(),
                source_ts: "00:01:37".to_string(),
                source_kind: "video".to_string(),
            },
            NtAffect::new(-0.2, 0.4),
        )
    }

    #[test]
    fn test_valid_essence_passes() {
        assert!(sample().validate().is_ok());
    }

    #[test]
    fn test_missing_mechanism_rejected() {
        let mut e = sample();
        e.mechanism = "   ".to_string();
        assert!(e.validate().is_err(), "只有描述没有机制的不许入晶体");
    }

    #[test]
    fn test_missing_evidence_rejected() {
        let mut e = sample();
        e.evidence.quote = String::new();
        assert!(e.validate().is_err(), "没有原文引句的不许入晶体");
        let mut e2 = sample();
        e2.evidence.source_id = String::new();
        assert!(e2.validate().is_err(), "不可回溯的不许入晶体");
    }

    #[test]
    fn test_long_mechanism_rejected_even_if_body_fits() {
        // ⛔ 2026-10-21 实测的漏洞：初版只限「整条正文 1200 字」，
        //    ⇒ 900 字的转写片段能通过 ⇒ 门形同虚设。现在机制本身限 300 字。
        let mut e = sample();
        e.mechanism = "很长很长的机制".repeat(120);
        let err = e.validate().expect_err("超长机制必须被拒");
        assert!(
            err.contains("原始素材"),
            "错误信息应指出是原始素材：{}",
            err
        );
    }

    #[test]
    fn test_raw_transcript_rejected_by_length() {
        // ⛔ 核心守卫：把整篇转写塞进来 ⇒ 必须被拒
        let mut e = sample();
        e.mechanism = "原始转写。".to_string() + &"很长".repeat(2000);
        let err = e.validate().expect_err("原始长文本必须被拒");
        assert!(
            err.contains("原始素材"),
            "错误信息应指出是原始素材：{}",
            err
        );
    }

    #[test]
    fn test_affect_bounds_enforced() {
        let mut e = sample();
        e.affect.valence = 2.0;
        assert!(e.validate().is_err());
        let mut e2 = sample();
        e2.affect.arousal = -0.5;
        assert!(e2.validate().is_err());
    }

    #[test]
    fn test_significance_detail_bounds_enforced() {
        let mut e = sample();
        e.significance = 1.5;
        assert!(e.validate().is_err());
        let mut e2 = sample();
        e2.detail = -0.1;
        assert!(e2.validate().is_err());
    }

    #[test]
    fn test_id_is_content_derived_and_stable() {
        // 同一份内容 ⇒ 同一个 id（幂等：重摄入是同一条）
        let a = sample();
        let b = sample();
        assert_eq!(a.id, b.id, "id 必须由内容派生（⇒ 幂等）");
        assert!(a.id.starts_with("E-"), "id 应带精华前缀，实际={}", a.id);
        // **构造时**内容不同 ⇒ id 不同。
        //
        // ⛔ 推导（2026-10-21 P1 诊断）：id 是 `NtEssence::new` 里
        //    `content_fingerprint(format!("{title}\u{1}{mechanism}"))[..10]`
        //    **一次性派生**的 ⇒ 事后改 `mechanism` **不会**改已派生的 id
        //    （原断言正是这么写的 ⇒ 它与实现的真实语义矛盾 ⇒ 判红）。
        //    ⇒ 正确的比较方式是「用**不同的内容构造**另一个 essence」。
        let mut c = sample();
        c.mechanism = "另一个机制".to_string();
        // 事后改字段 ⇒ id 不变（这是实现的真实语义：id 在构造时定）。
        assert_eq!(a.id, c.id, "id 在构造时由内容派生 ⇒ 事后改字段不改 id");
        // 构造时内容不同 ⇒ id 必须不同。
        let different = NtEssence::new(
            "另一个标题",
            "另一个机制",
            NtEssenceEvidence {
                quote: "意义强度和细节完整度必须分开".to_string(),
                source_id: "video:7683930568145161506".to_string(),
                source_ts: "00:01:37".to_string(),
                source_kind: "video".to_string(),
            },
            NtAffect::new(-0.2, 0.4),
        );
        assert_ne!(
            a.id, different.id,
            "构造时内容不同 ⇒ id 不同（内容派生 ⇒ 幂等且区分）"
        );
    }

    #[test]
    fn test_body_contains_mechanism_affect_and_source() {
        let body = sample().body();
        assert!(body.contains("机制"));
        assert!(body.contains("valence="));
        assert!(body.contains("7683930568145161506"));
    }

    #[test]
    fn test_fingerprint_stable_across_calls() {
        assert_eq!(content_fingerprint("abc"), content_fingerprint("abc"));
        assert_ne!(content_fingerprint("abc"), content_fingerprint("abd"));
    }
}
