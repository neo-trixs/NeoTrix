//! 生成能力实验台 —— 冻结评测集 + 候选版本 + 记分板。
//!
//! ## 熔炼来源
//!
//! `Prism-Shadow/penguin-harness`（Apache-2.0，2026-10-26 取源）
//! `plugins/default-rsi-toolkit/skills/agent-optimization/SKILL.md`：
//!
//! | 上游机制 | 此处落点 |
//! |---|---|
//! | 冻结 Benchmark（published 才可用） | [`FROZEN_CASES`]：常量表，运行期不可改 |
//! | Reference = 当前最佳 + 完整评测 | [`Lab::reference`] |
//! | 每轮只做一个有界 Candidate | [`neighbors`]：一次只改一个参数 |
//! | 改前快照、版本只增不复用 | `version` 单调递增；拒绝的版本不回收 |
//! | 严格更高才接受，否则回滚 | [`Lab::run`] 的 `>` 比较；候选不原地改参考 |
//! | 记分板只收被接受的候选 | `LabReport::scoreboard` 与 `rejected` 分开 |
//! | 不接受就以原参考继续 | `self.reference` 只在接受时替换 |
//!
//! 刻意不熔炼的部分：LLM 优化器、私有评分材料、跨进程评测。本模块是**纯 Rust 规则**
//! 评测器，不读墙钟、不读网络、不读环境变量 ⇒ 同一 spec 必得同一分数。
//!
//! ## 评分口径（每局 0..100）
//!
//! - 纯度门通过 20
//! - 两次重放状态一致（确定性）20
//! - 在预算内到达终局 20
//! - 决策深度 30（`steps / min(turn_budget, 64)`，封顶 1）
//! - 非退化开局 10（至少 3 手）
//!
//! 这些分项都能被真实行为证伪：改坏规则会让终局/确定性/纯度任一项掉分。

use serde::{Deserialize, Serialize};

use super::super::env::{GameOutcome, NtGameEnv};
use super::super::framework::Action;
use super::nt_spec::{GameSpec, GameSpecError, WinCondition};
use super::nt_synth::{SpecGame, Synthesizer};

/// 评测策略：同一局用不同选法走子，覆盖「总是第一手 / 轮换 / 总是最后一手」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolicyKind {
    /// 总是选第一个合法动作。
    First,
    /// 按步数轮换合法动作。
    Rotate,
    /// 总是选最后一个合法动作。
    Last,
}

impl PolicyKind {
    /// 稳定标识（写进报告）。
    pub fn id(self) -> &'static str {
        match self {
            PolicyKind::First => "first",
            PolicyKind::Rotate => "rotate",
            PolicyKind::Last => "last",
        }
    }
}

/// 一个冻结评测用例。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabCase {
    /// 用例下标（稳定）。
    pub index: usize,
    /// 运行种子。
    pub seed: u64,
    /// 走子策略。
    pub policy: PolicyKind,
    /// 单局步数上限（安全帽，不是游戏规则）。
    pub max_steps: usize,
}

/// 冻结评测集：3 种策略 × 多个种子。运行期不可增删。
pub const FROZEN_CASES: [LabCase; 9] = [
    LabCase { index: 0, seed: 1, policy: PolicyKind::First, max_steps: 96 },
    LabCase { index: 1, seed: 2, policy: PolicyKind::First, max_steps: 96 },
    LabCase { index: 2, seed: 3, policy: PolicyKind::First, max_steps: 96 },
    LabCase { index: 3, seed: 4, policy: PolicyKind::Rotate, max_steps: 96 },
    LabCase { index: 4, seed: 5, policy: PolicyKind::Rotate, max_steps: 96 },
    LabCase { index: 5, seed: 6, policy: PolicyKind::Rotate, max_steps: 96 },
    LabCase { index: 6, seed: 7, policy: PolicyKind::Last, max_steps: 96 },
    LabCase { index: 7, seed: 8, policy: PolicyKind::Last, max_steps: 96 },
    LabCase { index: 8, seed: 9, policy: PolicyKind::Last, max_steps: 96 },
];

/// 单用例得分。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CaseScore {
    /// 用例下标。
    pub index: usize,
    /// 运行种子。
    pub seed: u64,
    /// 策略标识。
    pub policy: String,
    /// 是否在预算内到达终局。
    pub terminal: bool,
    /// 实际步数。
    pub steps: usize,
    /// 两次重放状态是否一致。
    pub deterministic: bool,
    /// 纯度门是否通过。
    pub purity_ok: bool,
    /// 本用例得分（0..100）。
    pub score: f64,
}

/// 一次完整评测（冻结集上的平均分）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Evaluation {
    /// 平均分（两位小数）。
    pub score: f64,
    /// 逐用例。
    pub cases: Vec<CaseScore>,
}

/// 一个候选版本。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidateRecord {
    /// 版本号（只增）。
    pub version: u32,
    /// 父版本号（0 = 基线）。
    pub parent: u32,
    /// 相对父版本的**一处**改动。
    pub change: String,
    /// 候选规格。
    pub spec: GameSpec,
    /// 完整评测。
    pub evaluation: Evaluation,
    /// 是否被接受。
    pub accepted: bool,
}

/// 实验报告。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LabReport {
    /// 基线得分。
    pub initial_score: f64,
    /// 最终参考得分。
    pub best_score: f64,
    /// 实际评测的候选数。
    pub evaluated: usize,
    /// 被接受的候选数。
    pub accepted: usize,
    /// 最终参考版本号。
    pub best_version: u32,
    /// 最终参考规格。
    pub best_spec: GameSpec,
    /// 记分板：只含基线与被接受的候选（按版本升序）。
    pub scoreboard: Vec<CandidateRecord>,
    /// 被拒绝的候选（证据，不进记分板）。
    pub rejected: Vec<CandidateRecord>,
}

impl LabReport {
    /// JSON 投影（写进工具回执）。
    pub fn to_json(&self) -> serde_json::Value {
        match serde_json::to_value(self) {
            Ok(value) => value,
            Err(_) => serde_json::Value::Null,
        }
    }
}

/// 生成能力实验台。
pub struct Lab {
    reference: CandidateRecord,
    next_version: u32,
    cursor: usize,
    target: f64,
}

impl Lab {
    /// 以一份规格建立基线（立即跑完冻结集）。
    pub fn new(spec: GameSpec, target: f64) -> Result<Self, GameSpecError> {
        spec.validate()?;
        let evaluation = evaluate(&spec);
        Ok(Self {
            reference: CandidateRecord {
                version: 1,
                parent: 0,
                change: "baseline".to_string(),
                spec,
                evaluation,
                accepted: true,
            },
            next_version: 2,
            cursor: 0,
            target,
        })
    }

    /// 当前参考得分。
    pub fn score(&self) -> f64 {
        self.reference.evaluation.score
    }

    /// 跑至多 `rounds` 轮；达到目标分提前停。
    ///
    /// 每轮只取一个邻居候选；只有严格更高才替换参考，否则原参考不动。
    pub fn run(mut self, rounds: usize) -> LabReport {
        let initial_score = self.reference.evaluation.score;
        let mut scoreboard = vec![self.reference.clone()];
        let mut rejected = Vec::new();
        let mut evaluated = 0usize;
        let mut accepted = 0usize;
        for _ in 0..rounds {
            if self.reference.evaluation.score >= self.target {
                break;
            }
            let candidates = neighbors(&self.reference.spec);
            if candidates.is_empty() {
                break;
            }
            let (change, candidate_spec) = candidates[self.cursor % candidates.len()].clone();
            self.cursor += 1;
            let version = self.next_version;
            self.next_version += 1;
            let evaluation = evaluate(&candidate_spec);
            evaluated += 1;
            let improved = evaluation.score > self.reference.evaluation.score;
            let record = CandidateRecord {
                version,
                parent: self.reference.version,
                change,
                spec: candidate_spec,
                evaluation,
                accepted: improved,
            };
            if improved {
                self.reference = record.clone();
                scoreboard.push(record);
                accepted += 1;
            } else {
                rejected.push(record);
            }
        }
        LabReport {
            initial_score,
            best_score: self.reference.evaluation.score,
            evaluated,
            accepted,
            best_version: self.reference.version,
            best_spec: self.reference.spec,
            scoreboard,
            rejected,
        }
    }
}

/// 在冻结集上评测一份规格。
pub fn evaluate(spec: &GameSpec) -> Evaluation {
    if spec.validate().is_err() {
        return Evaluation { score: 0.0, cases: Vec::new() };
    }
    let mut cases = Vec::with_capacity(FROZEN_CASES.len());
    for case in FROZEN_CASES {
        cases.push(evaluate_case(spec, case));
    }
    let score = if cases.is_empty() {
        0.0
    } else {
        cases.iter().map(|c| c.score).sum::<f64>() / cases.len() as f64
    };
    Evaluation { score: round2(score), cases }
}

fn evaluate_case(spec: &GameSpec, case: LabCase) -> CaseScore {
    let (mut game, purity) = match Synthesizer::synthesize(spec, case.seed) {
        Ok(pair) => pair,
        Err(_) => {
            return CaseScore {
                index: case.index,
                seed: case.seed,
                policy: case.policy.id().to_string(),
                terminal: false,
                steps: 0,
                deterministic: false,
                purity_ok: false,
                score: 0.0,
            }
        }
    };
    let first = playout(&mut game, case.policy, case.max_steps);
    let second = match SpecGame::new(spec.clone(), case.seed) {
        Ok(mut replay) => playout(&mut replay, case.policy, case.max_steps),
        Err(_) => Playout { terminal: false, steps: 0, fingerprint: String::from("<spec-error>") },
    };
    let deterministic = first.fingerprint == second.fingerprint;
    let purity_ok = purity.passed();

    let mut score = 0.0;
    if purity_ok {
        score += 20.0;
    }
    if deterministic {
        score += 20.0;
    }
    if first.terminal {
        score += 20.0;
    }
    let depth_budget = spec.turn_budget().clamp(1, 64) as f64;
    score += 30.0 * (first.steps as f64 / depth_budget).min(1.0);
    if first.steps >= 3 {
        score += 10.0;
    }
    CaseScore {
        index: case.index,
        seed: case.seed,
        policy: case.policy.id().to_string(),
        terminal: first.terminal,
        steps: first.steps,
        deterministic,
        purity_ok,
        score: round2(score),
    }
}

struct Playout {
    terminal: bool,
    steps: usize,
    fingerprint: String,
}

fn playout(game: &mut SpecGame, policy: PolicyKind, max_steps: usize) -> Playout {
    let mut steps = 0usize;
    while !game.is_terminal() && steps < max_steps {
        let legal = game.legal_actions();
        if legal.is_empty() {
            break;
        }
        let chosen: Option<&Action> = match policy {
            PolicyKind::First => legal.first(),
            PolicyKind::Rotate => legal.get(steps % legal.len()),
            PolicyKind::Last => legal.last(),
        };
        let Some(action) = chosen.cloned() else {
            break;
        };
        let result = game.step(&action);
        steps += 1;
        if result.done {
            break;
        }
    }
    Playout {
        terminal: game.is_terminal(),
        steps,
        fingerprint: fingerprint(game),
    }
}

/// 确定性指纹：内核状态 + 回合 + 终局，JSON 序列化后逐字节比较。
fn fingerprint(game: &SpecGame) -> String {
    let core = match serde_json::to_string(game.core_state()) {
        Ok(text) => text,
        Err(_) => return String::from("<encode-error>"),
    };
    let outcome = match game.outcome() {
        Some(GameOutcome::Win(player)) => format!("win:{player}"),
        Some(GameOutcome::Draw) => "draw".to_string(),
        None => "null".to_string(),
    };
    format!("turn={}|outcome={}|core={}", game.state().turn, outcome, core)
}

/// 单步邻居：每个候选只改一个参数，且必须通过规格校验。
///
/// 顺序固定（不依赖 HashMap 迭代序）⇒ 同样的起点必得同样的探索顺序。
pub fn neighbors(spec: &GameSpec) -> Vec<(String, GameSpec)> {
    let mut out: Vec<(String, GameSpec)> = Vec::new();

    let mut salt = spec.clone();
    salt.seed_salt = salt.seed_salt.wrapping_add(1);
    push_if_valid(&mut out, "seed_salt+1", salt);

    if spec.kernel.needs_board() {
        for delta in [1i64, -1] {
            let mut wide = spec.clone();
            let width = spec.board.width as i64 + delta;
            if (2..=32).contains(&width) {
                wide.board.width = width as usize;
                push_if_valid(&mut out, &format!("board.width{delta:+}"), wide);
            }
            let mut tall = spec.clone();
            let height = spec.board.height as i64 + delta;
            if (2..=32).contains(&height) {
                tall.board.height = height as usize;
                push_if_valid(&mut out, &format!("board.height{delta:+}"), tall);
            }
        }
    }

    for delta in [1i64, -1] {
        let players = spec.players as i64 + delta;
        if (1..=4).contains(&players) {
            let mut candidate = spec.clone();
            candidate.players = players as usize;
            push_if_valid(&mut out, &format!("players{delta:+}"), candidate);
        }
    }

    match spec.win {
        WinCondition::Line { length } => {
            for delta in [1i64, -1] {
                let next = length as i64 + delta;
                if (2..=spec.board.short_side() as i64).contains(&next) {
                    let mut candidate = spec.clone();
                    candidate.win = WinCondition::Line { length: next as usize };
                    push_if_valid(&mut out, &format!("win.length{delta:+}"), candidate);
                }
            }
        }
        WinCondition::Tile { target } => {
            let mut doubled = spec.clone();
            doubled.win = WinCondition::Tile { target: target.saturating_mul(2) };
            push_if_valid(&mut out, "win.target*2", doubled);
            if target >= 4 {
                let mut halved = spec.clone();
                halved.win = WinCondition::Tile { target: target / 2 };
                push_if_valid(&mut out, "win.target/2", halved);
            }
        }
        WinCondition::HighestScore { rounds } => {
            for delta in [1i64, -1] {
                let next = rounds as i64 + delta;
                if (1..=32).contains(&next) {
                    let mut candidate = spec.clone();
                    candidate.win = WinCondition::HighestScore { rounds: next as usize };
                    push_if_valid(&mut out, &format!("win.rounds{delta:+}"), candidate);
                }
            }
        }
        WinCondition::Fill => {}
    }

    out
}

fn push_if_valid(out: &mut Vec<(String, GameSpec)>, label: &str, candidate: GameSpec) {
    if candidate.validate().is_ok() {
        out.push((label.to_string(), candidate));
    }
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_mind::nt_game::nt_generator::nt_spec::{Archetype, BoardSpec};

    fn merge_spec() -> GameSpec {
        let mut spec = Archetype::MergePuzzle.default_spec();
        spec.name = "Lab Merge".to_string();
        spec.board = BoardSpec { width: 2, height: 2 };
        spec.win = WinCondition::Tile { target: 2048 };
        spec
    }

    #[test]
    fn frozen_cases_are_stable() {
        assert_eq!(FROZEN_CASES.len(), 9);
        for (i, case) in FROZEN_CASES.iter().enumerate() {
            assert_eq!(case.index, i);
            assert!(case.max_steps >= 16);
        }
    }

    #[test]
    fn evaluation_is_reproducible() {
        let spec = merge_spec();
        let a = evaluate(&spec);
        let b = evaluate(&spec);
        assert_eq!(a, b, "同一 spec 必得同一评测");
        assert!(a.score > 0.0);
    }

    #[test]
    fn deterministic_and_purity_flags_are_set() {
        let evaluation = evaluate(&merge_spec());
        for case in &evaluation.cases {
            assert!(case.deterministic, "case {} 重放不一致", case.index);
            assert!(case.purity_ok, "case {} 纯度门失败", case.index);
        }
    }

    #[test]
    fn invalid_spec_scores_zero() {
        let mut spec = merge_spec();
        spec.board = BoardSpec { width: 0, height: 0 };
        let evaluation = evaluate(&spec);
        assert_eq!(evaluation.score, 0.0);
        assert!(evaluation.cases.is_empty());
    }

    #[test]
    fn neighbors_are_one_step_and_valid() {
        for archetype in Archetype::ALL {
            let spec = archetype.default_spec();
            for (label, candidate) in neighbors(&spec) {
                assert!(candidate.validate().is_ok(), "{label} 产出非法规格");
                assert_eq!(candidate.archetype, spec.archetype);
                assert_eq!(candidate.kernel, spec.kernel);
            }
        }
    }

    #[test]
    fn lab_versions_only_increase_and_scores_never_drop() {
        let report = Lab::new(merge_spec(), 100.0).expect("基线").run(8);
        let mut last_score = 0.0;
        for record in report.scoreboard.iter() {
            assert!(record.evaluation.score >= last_score, "记分板分数不得下降");
            last_score = record.evaluation.score;
        }
        // 版本号全局唯一且只增：接受与被拒共用一条序列（被拒的号不得回收复用）。
        let mut versions: Vec<u32> = report
            .scoreboard
            .iter()
            .chain(report.rejected.iter())
            .map(|r| r.version)
            .collect();
        versions.sort_unstable();
        let mut deduped = versions.clone();
        deduped.dedup();
        assert_eq!(versions, deduped, "版本号不得复用");
        for record in report.rejected.iter() {
            assert!(record.version > record.parent, "被拒版本也必须晚于父版本");
            assert!(!record.accepted, "拒绝项不得标成接受");
        }
        assert!(report.best_score >= report.initial_score);
    }

    #[test]
    fn lab_is_deterministic() {
        let a = Lab::new(merge_spec(), 100.0).expect("基线").run(6);
        let b = Lab::new(merge_spec(), 100.0).expect("基线").run(6);
        assert_eq!(a.best_spec, b.best_spec);
        assert_eq!(a.best_score, b.best_score);
        assert_eq!(a.accepted, b.accepted);
        assert_eq!(a.scoreboard.len(), b.scoreboard.len());
    }

    #[test]
    fn accepted_candidate_must_be_strictly_better() {
        let report = Lab::new(merge_spec(), 100.0).expect("基线").run(8);
        let mut previous = report.initial_score;
        for record in report.scoreboard.iter().skip(1) {
            assert!(
                record.evaluation.score > previous,
                "接受必须严格更高：{} <= {}",
                record.evaluation.score,
                previous
            );
            previous = record.evaluation.score;
        }
    }
}
