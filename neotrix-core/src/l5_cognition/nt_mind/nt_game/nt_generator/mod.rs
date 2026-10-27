//! NT-GAME 生成器 —— 把一句自然语言变成**可玩、可复现、可审计**的游戏。
//!
//! ## 这是什么
//!
//! `nt_game` 原本是**玩**游戏的框架（自对弈训练用，内置三个手写游戏）。
//! 本模块补上**造**游戏的那一半：一句 brief → 路由 → 规格 → 合成可玩环境 →
//! 纯度门自证 → 计划书。
//!
//! ## 分层
//!
//! ```text
//! brief（自然语言）
//!   │  nt_brief::GameRouter      路由：运行时 / 原型 / 能力束 / 工作流
//!   ▼
//! GameSpec（纯数据、唯一真源）   nt_spec
//!   │  nt_synth::Synthesizer     合成：可玩环境 + 纯度门
//!   ▼
//! SpecGame（实现 NtGameEnv）
//!   │  nt_plan::GamePlan          计划书：8 节 + 风格公式 + 资产清单
//!   ▼
//! PLAN.md
//! ```
//!
//! ## 熔炼来源
//!
//! `gamedev-skills/awesome-gamedev-agent-skills`（Apache-2.0，2026-10-21 取源）
//! 的 `router/SKILL.md` + `skills/genres/puzzle/SKILL.md` +
//! `skills/disciplines/create-game-assets/SKILL.md` +
//! `skills/workflows/prototype-fast/SKILL.md`；
//! 以及 2026-09-23 已吸收的公理 A/E（游戏 = 6 个纯函数、唯一规划文件、数值全进数据）。
//!
//! 逐条对应见 `docs/architecture/absorption/ABSORPTION-GAMEDEV-SKILLS-2026-10-21.md`。

pub mod nt_brief;
pub mod nt_generative;
pub mod nt_lab;
pub mod nt_plan;
pub mod nt_spec;
pub mod nt_synth;
pub mod nt_web;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::nt_disciplines::{DesignContract, DisciplinePlan};

pub use nt_brief::{
    Capability, CapabilityBundle, GameRouter, HostFingerprint, RouteOutcome, Workflow,
};
pub use nt_lab::{evaluate as evaluate_lab, Lab, LabReport, PolicyKind, FROZEN_CASES};
pub use nt_plan::{
    AssetEntry, AssetKind, AssetManifest, AssetStatus, GamePlan, PlanSection, StyleFormula,
};
pub use nt_spec::{
    Archetype, BoardSpec, GameSpec, GameSpecError, Kernel, TargetRuntime, WinCondition,
};
pub use nt_synth::{
    DeterministicRng, DraftCard, DraftState, GameCoreState, LogicPurityReport, PlacementState,
    PlayerView, PurityCheck, PurityStatus, SlideState, SpecGame, Synthesizer,
};
pub use nt_web::{export_web, parity_fingerprint, WebArtifact, WebExportError};

/// 生成出来的游戏 —— 规格 + 环境 + 计划书 + 纯度报告的合体。
///
/// 这是「生成游戏」这件事的**交付物**：拿到它就能玩、能测、能审计、能写计划书。
	pub struct GeneratedGame {
	    /// 规格（唯一真源）。
	    pub spec: GameSpec,
	    /// 计划书。
	    pub plan: GamePlan,
	    /// 纯度门报告（自证）。
	    pub purity: LogicPurityReport,
	    /// 生成时使用的种子（Web 产物与重放共用）。
	    pub seed: u64,
	    /// 可玩环境（实现 `NtGameEnv`）。
	    env: Box<dyn super::env::NtGameEnv>,
	}

	impl std::fmt::Debug for GeneratedGame {
	    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
	        f.debug_struct("GeneratedGame")
	            .field("spec", &self.spec)
	            .field("plan", &self.plan)
	            .field("purity", &self.purity)
	            .field("seed", &self.seed)
	            .field("env", &"<NtGameEnv>")
	            .finish()
	    }
	}

impl GeneratedGame {
    /// 借出环境。
    pub fn env(&self) -> &dyn super::env::NtGameEnv {
        self.env.as_ref()
    }

    /// 取出环境（转移所有权）。
    pub fn into_env(self) -> Box<dyn super::env::NtGameEnv> {
        self.env
    }

    /// 导出可玩网页（`TargetRuntime::Web` 的真实产物）。
    ///
    /// 纯函数；落盘由入口层决定。
    pub fn web(&self) -> Result<WebArtifact, WebExportError> {
        export_web(&self.spec, self.seed)
    }

    /// JSON 摘要（写进 MCP 回执）。
    pub fn summary(&self) -> Value {
        json!({
            "spec": self.spec,
            "plan_markdown": self.plan.to_markdown(),
            "purity": self.purity.to_json(),
            "design": &self.plan.design,
            "disciplines": &self.plan.disciplines,
            "legal_actions": self.env.legal_actions().iter().map(|a| json!({
                "kind": a.kind,
                "params": a.params,
            })).collect::<Vec<Value>>(),
        })
    }
}

/// 一句话生成一局游戏。
///
/// 流程：路由 → 合成 → 纯度门 → 计划书。
/// 失败时返回规格错误（规格不自洽 ⇒ **不产出**半成品）。
pub fn generate(brief: &str, seed: u64) -> Result<GeneratedGame, GameSpecError> {
    let fp = HostFingerprint::new(brief);
    let route = GameRouter::route_with(&fp, seed);
    generate_from_route(route, seed)
}

/// 由路由结果生成（可复用已有路由，避免重复解析）。
pub fn generate_from_route(route: RouteOutcome, seed: u64) -> Result<GeneratedGame, GameSpecError> {
    route.spec.validate()?;
    let (env, purity) = Synthesizer::synthesize(&route.spec, seed)?;
    let plan = GamePlan::build(&route.spec, route.workflow, &route.bundle);
    Ok(GeneratedGame {
        spec: route.spec,
        plan,
        purity,
        seed,
        env: Box::new(env),
    })
}

/// 生成结果的 JSON 形态（供 MCP / CLI 回执复用）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationReport {
    /// 路由证据。
    pub evidence: Vec<String>,
    /// 缺口说明。
    pub notes: Vec<String>,
    /// 规格。
    pub spec: GameSpec,
    /// 纯度门结论（是否全绿）。
    pub purity_passed: bool,
    /// 纯度门逐项。
    pub purity: Value,
    /// 计划书（Markdown）。
    pub plan_markdown: String,
    /// 设计契约（玩法策划位）。
    pub design: DesignContract,
    /// 8 个职责位的本局分工。
    pub disciplines: DisciplinePlan,
}

impl GenerationReport {
    /// 由生成结果构造（`GeneratedGame` 的可序列化投影）。
    pub fn from_generated(game: &GeneratedGame, route: &RouteOutcome) -> Self {
        Self {
            evidence: route.evidence.clone(),
            notes: route.notes.clone(),
            spec: game.spec.clone(),
            purity_passed: game.purity.passed(),
            purity: game.purity.to_json(),
            plan_markdown: game.plan.to_markdown(),
            design: game.plan.design.clone(),
            disciplines: game.plan.disciplines.clone(),
        }
    }
}

// ═══════════════════════════════════════════════════════════════════
// 测试
// ═══════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brief_to_playable_game_end_to_end() {
        let game = generate("做一个 4x4 的 2048 合并游戏", 42).expect("生成");
        assert_eq!(game.spec.archetype, Archetype::MergePuzzle);
        assert_eq!(game.spec.board.width, 4);
        assert!(
            game.purity.passed(),
            "纯度门必须全绿：{:?}",
            game.purity.failures()
        );
        assert!(game.plan.to_markdown().contains("## 1. 目标"));
        // 可玩：合法动作可枚举。
        assert!(!game.env().legal_actions().is_empty());
    }

    #[test]
    fn generation_is_reproducible() {
        let a = generate("井字棋", 7).expect("生成");
        let b = generate("井字棋", 7).expect("生成");
        assert_eq!(a.spec, b.spec);
        assert_eq!(a.plan.to_markdown(), b.plan.to_markdown());
    }

    #[test]
    fn generated_game_plays_to_terminal() {
        let mut game = generate("井字棋", 1).expect("生成");
        let env = game.into_env();
        let mut env = env;
        let mut steps = 0;
        while !env.is_terminal() && steps < 64 {
            let Some(action) = env.legal_actions().first().cloned() else {
                break;
            };
            env.step(&action);
            steps += 1;
        }
        assert!(env.is_terminal(), "贪心对局必须在有限步内终局");
        assert!(env.outcome().is_some());
    }

    #[test]
    fn report_contains_evidence_and_notes() {
        let route = GameRouter::route(&HostFingerprint::new("随便做点东西"));
        let game = generate_from_route(route.clone(), 3).expect("生成");
        let report = GenerationReport::from_generated(&game, &route);
        assert!(!report.evidence.is_empty());
        assert!(!report.notes.is_empty(), "兜底必须留下缺口说明");
        let s = serde_json::to_string(&report).expect("序列化");
        assert!(s.contains("purity_passed"));
    }

    #[test]
    fn card_game_generation_keeps_private_hands() {
        let game = generate("一个卡牌对战", 5).expect("生成");
        assert_eq!(game.spec.archetype, Archetype::CardDuel);
        assert!(game.purity.passed());
    }
}
