//! # 能力树星座层级 (Capability Constellation)
//!
//! 能力树星座层级: C0(编译) → C1(单测) → C2(集成) → C3(基准) → C4(主流) → C5(自愈) → C6(自主)。
//! 整合自 `l6_meta/evolution/evolution_loop/self_evolver.rs`（系统 B）。
//!
//! 本模块与建议池评分（0.0-1.0）为两个独立维度：
//! - 建议池评分：决定进化建议的执行优先级
//! - 星座层级：决定模块的成熟度与晋升/降级
//!
//! 诚实原则：晋升必须有构造点证据（单测覆盖率、使用次数、集成测试），不凭 mod 声明。

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 星座层级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Constellation {
    C0Compile = 0,   // 仅编译通过
    C1UnitTest = 1,  // 单测通过
    C2Integration = 2, // 集成测试通过
    C3Benchmark = 3,   // 基准测试通过
    C4Mainstream = 4,  // 主流使用，有多处消费者
    C5SelfHealing = 5, // 自愈能力
    C6Autonomous = 6,  // 自主进化
}

impl Constellation {
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Constellation::C0Compile),
            1 => Some(Constellation::C1UnitTest),
            2 => Some(Constellation::C2Integration),
            3 => Some(Constellation::C3Benchmark),
            4 => Some(Constellation::C4Mainstream),
            5 => Some(Constellation::C5SelfHealing),
            6 => Some(Constellation::C6Autonomous),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Constellation::C0Compile => "C0(编译)",
            Constellation::C1UnitTest => "C1(单测)",
            Constellation::C2Integration => "C2(集成)",
            Constellation::C3Benchmark => "C3(基准)",
            Constellation::C4Mainstream => "C4(主流)",
            Constellation::C5SelfHealing => "C5(自愈)",
            Constellation::C6Autonomous => "C6(自主)",
        }
    }
}

/// 晋升动作
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Promotion {
    pub module_id: String,
    pub current_constellation: u8,
    pub target_constellation: u8,
    pub rationale: String,
}

/// 降级动作
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Demotion {
    pub module_id: String,
    pub reason: String,
}

/// 进化计划
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvolutionPlan {
    pub promotions: Vec<Promotion>,
    pub demotions: Vec<Demotion>,
    pub new_modules: Vec<String>,
}

/// 模块成熟度指标
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleMaturity {
    pub module_id: String,
    pub constellation: u8,
    pub test_coverage: f64,
    pub usage_count: u64,
    pub age_cycles: u64,
}

/// 自进化引擎：分析模块成熟度，生成进化计划
pub struct SelfEvolver {
    /// 晋升阈值：test_coverage 需达到此值才可晋升
    pub promotion_threshold: f64,
    /// 最低使用次数阈值
    pub min_usage_threshold: u64,
    /// 降级：连续 N 周期无使用则降级
    pub stale_cycle_threshold: u64,
}

impl Default for SelfEvolver {
    fn default() -> Self {
        Self {
            promotion_threshold: 0.7,
            min_usage_threshold: 3,
            stale_cycle_threshold: 10,
        }
    }
}

impl SelfEvolver {
    pub fn new() -> Self {
        Self::default()
    }

    /// 分析当前系统状态，生成进化计划
    pub fn evolve(&self, state: &ConstellationState) -> EvolutionPlan {
        let maturities = self.analyze_modules(state);
        let mut promotions = Vec::new();
        let mut demotions = Vec::new();
        let mut new_modules = Vec::new();

        // 识别 C1→C2 可晋升模块
        for m in &maturities {
            if m.constellation == 1
                && m.test_coverage >= self.promotion_threshold
                && m.usage_count >= self.min_usage_threshold
            {
                promotions.push(Promotion {
                    module_id: m.module_id.clone(),
                    current_constellation: 1,
                    target_constellation: 2,
                    rationale: format!(
                        "C1 module {} meets promotion criteria: coverage={:.2}, usage={}",
                        m.module_id, m.test_coverage, m.usage_count
                    ),
                });
            }
        }

        // 识别需降级的模块（过期且无使用）
        for m in &maturities {
            if m.age_cycles >= self.stale_cycle_threshold && m.usage_count == 0 {
                demotions.push(Demotion {
                    module_id: m.module_id.clone(),
                    reason: format!(
                        "Stale for {} cycles with zero usage",
                        m.age_cycles
                    ),
                });
            }
        }

        // 记录新模块（constellation 为 0 且无使用）
        for m in &maturities {
            if m.constellation == 0 && m.usage_count == 0 {
                new_modules.push(m.module_id.clone());
            }
        }

        EvolutionPlan {
            promotions,
            demotions,
            new_modules,
        }
    }

    /// 分析所有模块的成熟度
    pub fn analyze_modules(&self, state: &ConstellationState) -> Vec<ModuleMaturity> {
        state
            .modules
            .iter()
            .map(|(module_id, info)| ModuleMaturity {
                module_id: module_id.clone(),
                constellation: info.constellation,
                test_coverage: info.test_coverage,
                usage_count: info.usage_count,
                age_cycles: info.age_cycles,
            })
            .collect()
    }
}

/// 星座状态：所有模块的成熟度快照
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConstellationState {
    /// module_id -> 成熟度信息
    pub modules: HashMap<String, ModuleInfo>,
}

/// 单个模块的星座信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleInfo {
    pub constellation: u8,
    pub test_coverage: f64,
    pub usage_count: u64,
    pub age_cycles: u64,
}

impl ModuleInfo {
    pub fn new(constellation: u8, test_coverage: f64, usage_count: u64, age_cycles: u64) -> Self {
        Self {
            constellation,
            test_coverage,
            usage_count,
            age_cycles,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constellation_ordering() {
        assert!(Constellation::C6Autonomous > Constellation::C0Compile);
        assert_eq!(Constellation::C2Integration.as_u8(), 2);
        assert_eq!(Constellation::from_u8(4).unwrap(), Constellation::C4Mainstream);
        assert_eq!(Constellation::from_u8(99), None);
    }

    #[test]
    fn test_self_evolver_promotion_c1_to_c2() {
        let mut state = ConstellationState::default();
        state.modules.insert(
            "nt_jev".into(),
            ModuleInfo::new(1, 0.85, 5, 2), // C1, 高覆盖，有使用
        );
        state.modules.insert(
            "nt_crystal_core".into(),
            ModuleInfo::new(1, 0.5, 1, 2), // C1, 低覆盖，不应晋升
        );

        let evolver = SelfEvolver::new();
        let plan = evolver.evolve(&state);

        assert_eq!(plan.promotions.len(), 1);
        assert_eq!(plan.promotions[0].module_id, "nt_jev");
        assert_eq!(plan.promotions[0].current_constellation, 1);
        assert_eq!(plan.promotions[0].target_constellation, 2);
        assert!(plan.demotions.is_empty());
    }

    #[test]
    fn test_self_evolver_demotion_stale() {
        let mut state = ConstellationState::default();
        state.modules.insert(
            "dead-module".into(),
            ModuleInfo::new(3, 0.9, 0, 15), // 过期且无使用
        );
        state.modules.insert(
            "active-module".into(),
            ModuleInfo::new(3, 0.9, 5, 15), // 过期但有使用，不应降级
        );

        let evolver = SelfEvolver::new();
        let plan = evolver.evolve(&state);

        assert_eq!(plan.demotions.len(), 1);
        assert_eq!(plan.demotions[0].module_id, "dead-module");
        assert!(plan.promotions.is_empty());
    }

    #[test]
    fn test_self_evolver_new_modules() {
        let mut state = ConstellationState::default();
        state.modules.insert(
            "new-module".into(),
            ModuleInfo::new(0, 0.0, 0, 1), // C0 且无使用
        );

        let evolver = SelfEvolver::new();
        let plan = evolver.evolve(&state);

        assert_eq!(plan.new_modules.len(), 1);
        assert_eq!(plan.new_modules[0], "new-module");
    }

    #[test]
    fn test_self_evolver_custom_thresholds() {
        let mut state = ConstellationState::default();
        state.modules.insert(
            "mod".into(),
            ModuleInfo::new(1, 0.5, 3, 2), // coverage=0.5，低于默认 0.7
        );

        // 默认阈值：不应晋升
        let evolver = SelfEvolver::new();
        let plan = evolver.evolve(&state);
        assert!(plan.promotions.is_empty());

        // 自定义低阈值：应晋升
        let evolver_low = SelfEvolver {
            promotion_threshold: 0.4,
            ..Default::default()
        };
        let plan_low = evolver_low.evolve(&state);
        assert_eq!(plan_low.promotions.len(), 1);
    }
}
