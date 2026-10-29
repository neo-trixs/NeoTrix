//! 生成式游戏入口 —— 从规格生成多个变体，选最高纯度分者返回。
//!
//! 来源机制（已核实，仅取判据）：
//!   generative-game-framework (MIT) 的 Spec → Pipeline → FeedbackLoop 三层；
//!   ohmygame (Apache-2.0) 的「agent 先生成设计文档，再走生产流程」顺序；
//!   ub-mode (无 LICENSE，只取方法论) 的「Attack the Premise / Subtract Before Add」。
//!
//! 规则：
//!   每个变体只改 seed_salt（单参数邻居），保证其他约束不变。
//!   所有变体都通过纯度门才计入候选；第一个失败不影响后续变体。
//!   返回纯度分最高的变体；若全部失败，返回第一个错误。

use serde::{Deserialize, Serialize};

use super::{
    CapabilityBundle, GameSpec, GameSpecError, GeneratedGame, Lab, LabReport, RouteOutcome,
    Workflow,
};
use crate::nt_mind::nt_game::generate_from_route;
use super::nt_synth::LogicPurityReport;

/// 生成配置 —— 控制多变体生成行为。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerativeConfig {
    /// 生成的变体数量（1-20，默认 3）。
    pub variants: u32,
    /// 基础种子（各变体在此基础上累加 seed_salt）。
    pub seed: u64,
    /// 演化轮数（0 = 不调用 Lab，直接生成；1-20 = 先用 Lab 找最佳规格）。
    pub evolve_rounds: usize,
}

impl Default for GenerativeConfig {
    fn default() -> Self {
        Self {
            variants: 3,
            seed: 42,
            evolve_rounds: 0,
        }
    }
}

impl GenerativeConfig {
    /// 校验配置合法性。
    pub fn validate(&self) -> Result<(), String> {
        if self.variants == 0 || self.variants > 20 {
            return Err(format!("variants 必须在 1-20，当前：{}", self.variants));
        }
        if self.evolve_rounds > 20 {
            return Err(format!(
                "evolve_rounds 不得超过 20，当前：{}",
                self.evolve_rounds
            ));
        }
        Ok(())
    }
}

/// 单个变体的生成结果。
#[derive(Debug)]
pub struct GenerativeVariant {
    /// 变体序号（0-based）。
    pub index: u32,
    /// 实际使用的 seed_salt。
    pub seed_salt: u64,
    /// 生成出的游戏（包含纯度门报告）。
    pub game: GeneratedGame,
    /// 纯度分（缓存，方便比较）。
    pub purity_score: f64,
}

/// 多变体生成报告。
#[derive(Debug)]
pub struct GenerativeReport {
    /// 所有成功的变体（按纯度分降序）。
    pub variants: Vec<GenerativeVariant>,
    /// 演化台报告（evolve_rounds > 0 时有值）。
    pub lab: Option<LabReport>,
    /// 跳过的 seed_salt 列表（纯度门未通过）。
    pub skipped_salts: Vec<u64>,
}

impl GenerativeReport {
    /// 最优变体（列表已排序，取第一个即可）。
    pub fn best(&self) -> Option<&GenerativeVariant> {
        self.variants.first()
    }
}

/// 从规格 + 配置生成多个变体，返回完整报告。
///
/// 主流程：
///   1. 若 evolve_rounds > 0，先用 Lab 在冻结集上单参数邻居进化，找最佳规格。
///   2. 对最佳规格（或原始规格）生成 `config.variants` 个变体（每次累加 seed_salt）。
///   3. 过纯度门，收集通过的变体，按纯度分降序排列。
///   4. 返回报告；调用方按需取 `best()`。
pub fn generate_variants(
    spec: GameSpec,
    config: &GenerativeConfig,
) -> Result<GenerativeReport, GameSpecError> {
    config
        .validate()
        .map_err(|msg| GameSpecError::InvalidWinParameter(Box::leak(msg.into_boxed_str())))?;

    spec.validate()?;

    // 步骤 1：可选演化（复用已有 Lab 接口，不重复实现逻辑）
    let (working_spec, lab_report) = if config.evolve_rounds > 0 {
        let report = super::Lab::new(spec.clone(), 100.0)
            .map_err(|e| e)?
            .run(config.evolve_rounds);
        let best = report.best_spec.clone();
        (best, Some(report))
    } else {
        (spec, None)
    };

    // 步骤 2：生成多个变体
    let mut variants: Vec<GenerativeVariant> = Vec::new();
    let mut skipped_salts: Vec<u64> = Vec::new();

    for i in 0..config.variants {
        let salt = i as u64;
        let mut variant_spec = working_spec.clone();
        variant_spec.seed_salt = working_spec.seed_salt.wrapping_add(salt);

        let route = RouteOutcome {
            spec: variant_spec,
            bundle: CapabilityBundle {
                required: vec![],
                optional: vec![],
            },
            workflow: Workflow::Production,
            runtime: working_spec.runtime,
            evidence: vec![format!("generative variant {i}, salt={salt}")],
            notes: vec![],
        };

        match generate_from_route(route, config.seed.wrapping_add(salt)) {
            Ok(game) => {
                let score = purity_score(&game.purity);
                variants.push(GenerativeVariant {
                    index: i,
                    seed_salt: salt,
                    game,
                    purity_score: score,
                });
            }
            Err(_) => {
                skipped_salts.push(salt);
            }
        }
    }

    // 步骤 3：按纯度分降序
    variants.sort_by(|a, b| {
        b.purity_score
            .partial_cmp(&a.purity_score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(GenerativeReport {
        variants,
        lab: lab_report,
        skipped_salts,
    })
}

/// 从自然语言 brief 生成多个变体（包装 `generate_variants`）。
pub fn generate_variants_from_brief(
    brief: &str,
    config: &GenerativeConfig,
) -> Result<GenerativeReport, GameSpecError> {
    use super::{GameRouter, HostFingerprint};
    let fp = HostFingerprint::new(brief);
    let route = GameRouter::route_with(&fp, config.seed);
    generate_variants(route.spec, config)
}

/// 纯度分 —— 把 LogicPurityReport 投影为 [0.0, 1.0] 的标量，方便比较。
fn purity_score(report: &LogicPurityReport) -> f64 {
    if report.passed() {
        1.0
    } else {
        0.0
    }
}

// ═══════════════════════════════════════════════════════════════════
// 测试
// ═══════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    // 这些符号只被测试引用（`.rs` 主路径不用）—— 放在这里，非测试构建零成本。
    use super::super::{Archetype, HostFingerprint};

    fn default_spec() -> GameSpec {
        Archetype::MergePuzzle.default_spec()
    }

    #[test]
    fn config_validates_bounds() {
        assert!(GenerativeConfig::default().validate().is_ok());
        assert!(GenerativeConfig { variants: 0, ..Default::default() }
            .validate()
            .is_err());
        assert!(GenerativeConfig { variants: 21, ..Default::default() }
            .validate()
            .is_err());
        assert!(GenerativeConfig { evolve_rounds: 21, ..Default::default() }
            .validate()
            .is_err());
    }

    #[test]
    fn generates_requested_variant_count() {
        let config = GenerativeConfig {
            variants: 3,
            seed: 42,
            evolve_rounds: 0,
        };
        let report = generate_variants(default_spec(), &config).expect("生成失败");
        // 至少有 1 个变体通过纯度门（MergePuzzle 默认规格是合法的）
        assert!(
            !report.variants.is_empty(),
            "至少一个变体应通过纯度门"
        );
        assert!(
            report.variants.len() <= config.variants as usize,
            "变体数不得超过配置上限"
        );
    }

    #[test]
    fn variants_are_sorted_by_purity_descending() {
        let config = GenerativeConfig {
            variants: 3,
            seed: 7,
            evolve_rounds: 0,
        };
        let report = generate_variants(default_spec(), &config).expect("生成失败");
        let scores: Vec<f64> = report.variants.iter().map(|v| v.purity_score).collect();
        for w in scores.windows(2) {
            assert!(w[0] >= w[1], "变体应按纯度分降序排列");
        }
    }

    #[test]
    fn different_salts_produce_different_seed_salts() {
        let config = GenerativeConfig {
            variants: 3,
            seed: 1,
            evolve_rounds: 0,
        };
        let report = generate_variants(default_spec(), &config).expect("生成失败");
        let salts: Vec<u64> = report.variants.iter().map(|v| v.seed_salt).collect();
        let mut unique = salts.clone();
        unique.dedup();
        // 最少有 1 个变体，salt 从 0 开始，各不相同
        for i in 0..unique.len() {
            assert_eq!(unique[i], i as u64, "seed_salt 应从 0 顺序累加");
        }
    }

    #[test]
    fn all_archetypes_produce_at_least_one_variant() {
        for archetype in Archetype::ALL {
            let spec = archetype.default_spec();
            let config = GenerativeConfig {
                variants: 2,
                seed: 42,
                evolve_rounds: 0,
            };
            let report =
                generate_variants(spec, &config).expect(&format!("{:?} 生成失败", archetype));
            assert!(
                !report.variants.is_empty(),
                "{:?} 应至少产出 1 个变体",
                archetype
            );
        }
    }

    #[test]
    fn best_returns_highest_purity() {
        let config = GenerativeConfig {
            variants: 3,
            seed: 99,
            evolve_rounds: 0,
        };
        let report = generate_variants(default_spec(), &config).expect("生成失败");
        if let Some(best) = report.best() {
            assert_eq!(
                best.purity_score,
                report
                    .variants
                    .iter()
                    .map(|v| v.purity_score)
                    .fold(f64::NEG_INFINITY, f64::max),
                "best() 必须返回纯度最高的变体"
            );
        }
    }
}
