//! NtVerdict: 加权证据裁决 (QuorumForge 熔炼, MIT, StoopwenpueNq/QuorumForge)。
//!
//! QuorumForge 解决"多智能体争论后谁来落判": position 加权投票 →
//! polarity/dissent/mass → consensus/split/contested/unsupported 四档。
//! 本模块化为已有 (原生 Rust, 零拷贝): 取其裁决数学, 不取其 .qf/JSON 编解码与 viewer。
//!
//! 核心公式 (与其 README worked example 逐项对齐, 见单测):
//!   vote = sign(stance) · weight · clamp(confidence, 0, 1)
//!   S = Σsupport, C = Σcontradiction, mass = S + C
//!   polarity = (S − C) / mass ∈ [−1, 1]
//!   dissent  = min(S, C) / mass ∈ [0, 0.5]
//!   unsupported ⟸ mass ≤ min_mass
//!   contested   ⟸ dissent ≥ dissent_ceiling
//!   consensus   ⟸ |polarity| ≥ consensus_threshold 且 dissent < ceiling
//!   split       ⟸ 其他
//!
//! 与源设计的差异 (诚实记录):
//! - 无 FNV bundle digest / float snapping: 本模块输出 verdict 结构供调用方
//!   显示与排序, 不做字节级存证 (存证是 audit-maturity / registry 写回的职责)。
//! - 确定性来源: 纯函数 + 调用方排序输入 (mature_candidates 已排序), 无 HashMap 遍历。
//! - 置信度只 clamp 不校准 (与其 Limitations 一致: 自报置信无法验准,
//!   校准是 EvaluatorCoevolution 的职责, 不在本模块)。

use serde::{Deserialize, Serialize};

/// 立场方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stance {
    Support,
    Contradict,
}

/// 一个加权立场 (QuorumForge: position)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub stance: Stance,
    /// 可信度权重 (外生, 调用方给定; 本模块不学习权重)。
    pub weight: f64,
    /// 自报置信度 ( clamp 到 [0,1]; 过度自信检测不在本模块 )。
    pub confidence: f64,
    /// 立场来源说明 (审计用, 如 "provides:3tags" / "missing wiring_evidence")。
    pub note: String,
}

/// 裁决政策 (与其 CLI --consensus/--dissent/--min-mass 同名同义)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerdictPolicy {
    pub consensus_threshold: f64,
    pub dissent_ceiling: f64,
    pub minimum_mass: f64,
}

impl Default for VerdictPolicy {
    fn default() -> Self {
        // minimum_mass 1e-9 与源一致 (非 0.0): 质量子 eps 的输入仍算 unsupported。
        Self {
            consensus_threshold: 0.66,
            dissent_ceiling: 0.34,
            minimum_mass: 1e-9,
        }
    }
}

impl VerdictPolicy {
    /// 政策校验 (与其 Policy::validate 同义): 阈值越界 ⇒ 拒绝, 防误配。
    pub fn validate(&self) -> Result<(), String> {
        if !(0.0..=1.0).contains(&self.consensus_threshold) {
            return Err(format!(
                "consensus_threshold must be in [0,1], got {}",
                self.consensus_threshold
            ));
        }
        if !(0.0..=1.0).contains(&self.dissent_ceiling) {
            return Err(format!(
                "dissent_ceiling must be in [0,1], got {}",
                self.dissent_ceiling
            ));
        }
        if self.minimum_mass < 0.0 {
            return Err(format!("minimum_mass must be non-negative, got {}", self.minimum_mass));
        }
        Ok(())
    }
}

/// 裁决带 (与其 prism 四出口一致)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerdictBand {
    Consensus,
    Split,
    Contested,
    Unsupported,
}

impl VerdictBand {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Consensus => "consensus",
            Self::Split => "split",
            Self::Contested => "contested",
            Self::Unsupported => "unsupported",
        }
    }
    /// 排序秩 (展示用: consensus 优先)。
    pub fn rank(&self) -> u8 {
        match self {
            Self::Consensus => 0,
            Self::Split => 1,
            Self::Contested => 2,
            Self::Unsupported => 3,
        }
    }
}

/// 裁决结果 (全部中间量保留, 与其"auditability over cleverness"一致)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Verdict {
    pub band: VerdictBand,
    /// affirmed = polarity ≥ 0 (主张成立方向), negated 反之。
    pub affirmed: bool,
    pub polarity: f64,
    pub dissent_ratio: f64,
    pub decisive_mass: f64,
}

/// 加权裁决 (纯函数, 确定性)。
pub fn adjudicate(positions: &[Position], policy: &VerdictPolicy) -> Verdict {
    let mut s = 0.0f64;
    let mut c = 0.0f64;
    for p in positions {
        let conf = p.confidence.clamp(0.0, 1.0);
        let v = p.weight * conf;
        match p.stance {
            Stance::Support => s += v,
            Stance::Contradict => c += v,
        }
    }
    let mass = s + c;
    if mass <= policy.minimum_mass {
        return Verdict {
            band: VerdictBand::Unsupported,
            affirmed: false,
            polarity: 0.0,
            dissent_ratio: 0.0,
            decisive_mass: mass,
        };
    }
    let polarity = (s - c) / mass;
    let dissent = s.min(c) / mass;
    let band = if dissent >= policy.dissent_ceiling {
        VerdictBand::Contested
    } else if polarity.abs() >= policy.consensus_threshold {
        VerdictBand::Consensus
    } else {
        VerdictBand::Split
    };
    Verdict {
        band,
        affirmed: polarity >= 0.0,
        polarity,
        dissent_ratio: dissent,
        decisive_mass: mass,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(stance: Stance, weight: f64, confidence: f64) -> Position {
        Position { stance, weight, confidence, note: String::new() }
    }

    #[test]
    fn worked_micro_example_from_readme() {
        // ⛔ grounding 锚点: 与其 README 一字不差 —— Ada(1.5×0.8) 支持,
        // Bo(1.0×0.6) 反对 ⇒ S=1.20 C=0.60 mass=1.80 polarity=+0.333
        // dissent=0.333 ⇒ 默认政策下 split/affirmed。
        let v = adjudicate(
            &[pos(Stance::Support, 1.5, 0.8), pos(Stance::Contradict, 1.0, 0.6)],
            &VerdictPolicy::default(),
        );
        assert_eq!(v.band, VerdictBand::Split);
        assert!(v.affirmed);
        assert!((v.polarity - 1.0 / 3.0).abs() < 1e-9, "polarity {}", v.polarity);
        assert!((v.dissent_ratio - 1.0 / 3.0).abs() < 1e-9, "dissent {}", v.dissent_ratio);
        assert!((v.decisive_mass - 1.8).abs() < 1e-9, "mass {}", v.decisive_mass);
    }

    #[test]
    fn classifier_bands() {
        let p = VerdictPolicy::default();
        // 强一致 ⇒ consensus
        let v = adjudicate(&[pos(Stance::Support, 3.0, 1.0), pos(Stance::Contradict, 1.0, 0.2)], &p);
        assert_eq!(v.band, VerdictBand::Consensus);
        // 势均力敌 ⇒ contested
        let v = adjudicate(&[pos(Stance::Support, 1.0, 1.0), pos(Stance::Contradict, 1.0, 1.0)], &p);
        assert_eq!(v.band, VerdictBand::Contested);
        // 空 ⇒ unsupported (finding, 非 failure)
        let v = adjudicate(&[], &p);
        assert_eq!(v.band, VerdictBand::Unsupported);
        // 置信度钳制: 1.5 按 1.0 计
        let v = adjudicate(&[pos(Stance::Support, 1.0, 1.5)], &p);
        assert!((v.decisive_mass - 1.0).abs() < 1e-9);
    }
}
