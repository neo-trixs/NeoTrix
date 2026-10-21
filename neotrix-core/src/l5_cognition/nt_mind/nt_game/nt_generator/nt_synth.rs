//! 合成（`Synthesizer`）—— 把一份 `GameSpec` **合成**成可玩、可复现、可审计的游戏。
//!
//! ## 熔炼来源
//!
//! - 上游 `gamedev-skills/awesome-gamedev-agent-skills`（Apache-2.0）
//!   `skills/genres/puzzle/SKILL.md`：板面即真源、先验后提交、种子化随机、级联到稳定。
//! - 已吸收公理 A（2026-09-23）：游戏 = 6 个纯函数（`meta` / `setup` / `validateAction` /
//!   `applyAction` / `isGameOver` / `viewFor`），逻辑无导入、无 wall-clock、JSON 可序列化。
//!
//! ## 本模块怎么落这六件事
//!
//! | 公理函数 | 本模块对应 |
//! |---|---|
//! | `meta` | `SpecGame::meta`（`GameMeta`） |
//! | `setup` | `SpecGame::reset`（同种子必得同局） |
//! | `validateAction` | `SpecGame::validate_action`（**唯一防线**） |
//! | `applyAction` | `SpecGame::apply_action`（只在验证通过后改状态） |
//! | `isGameOver` | `SpecGame::is_terminal` + `outcome` |
//! | `viewFor` | `SpecGame::player_view`（**信息隐藏**：只给本人私有信息） |
//!
//! ## 纯度门（`LogicPurityReport`）
//!
//! 合成后立即跑一遍**行为探针**，逐条检查上面那些性质。
//! 每条检查都必须**结构上能失败** —— 否则就是「报 PASS 却不可能红」的门。
//! 变异证据见 `docs/architecture/absorption/ABSORPTION-GAMEDEV-SKILLS-2026-10-21.md`。

use std::collections::HashMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::super::env::{
    CognitiveSkill, Difficulty, GameMeta, GameOutcome, GameState, NtGameEnv, RenderMode,
};
use super::super::framework::{Action, ActorId, Observation, StepResult, TurnIndex};
use super::nt_spec::{Archetype, GameSpec, GameSpecError, Kernel, WinCondition};

// ═══════════════════════════════════════════════════════════════════
// 确定性随机源
// ═══════════════════════════════════════════════════════════════════

/// SplitMix64 —— 状态就是一个 `u64`，因此**可序列化**（纯度门要求状态无损往返）。
///
/// 为什么不用仓内 `world/generation.rs` 的 `seed_shuffle`：那是私有的、
/// 只服务于噪声置换的线性同余实现，不提供可序列化的流状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeterministicRng {
    /// 当前流状态。
    pub state: u64,
}

impl DeterministicRng {
    /// 以给定种子构造。
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// 下一个 `u64`。
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// `[0, n)` 内的整数（`n > 0`）。
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        (self.next_u64() % (n as u64)) as usize
    }

    /// Fisher–Yates 洗牌（原地，确定性）。
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        if items.len() < 2 {
            return;
        }
        for i in (1..items.len()).rev() {
            let j = self.below(i + 1);
            items.swap(i, j);
        }
    }
}

// ═══════════════════════════════════════════════════════════════════
// 内核状态
// ═══════════════════════════════════════════════════════════════════

/// 占据内核的棋盘状态。`cells[i] == 0` 表示空，`1..=players` 表示玩家下标 + 1。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacementState {
    /// 格子占用（`0` = 空）。
    pub cells: Vec<u8>,
    /// 已落子数。
    pub moves: usize,
}

/// 滑动合并内核的棋盘状态。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlideState {
    /// 格子数值（`0` = 空）。
    pub grid: Vec<u32>,
    /// 当前得分。
    pub score: u64,
    /// 历史最高格。
    pub best: u64,
    /// 随机源状态（**在状态里**，故状态可无损往返、可精确复现）。
    pub rng: DeterministicRng,
    /// 已走步数。
    pub moves: usize,
}

/// 卡牌（抽取内核）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftCard {
    /// 卡牌唯一 id（信息隐藏检查靠它定位，不靠数值以免误判）。
    pub id: u32,
    /// 计分值。
    pub value: u64,
}

/// 抽取内核的状态。**手牌是私有的**（信息隐藏的实证场）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftState {
    /// 未发出去的牌堆。
    pub deck: Vec<DraftCard>,
    /// 各玩家手牌（私有）。
    pub hands: Vec<Vec<DraftCard>>,
    /// 各玩家得分（公开）。
    pub scores: Vec<u64>,
    /// 当前轮次（0 起）。
    pub round: usize,
    /// 总落子数。
    pub moves: usize,
}

/// 内核状态联合体 —— 整局游戏的**可序列化真源**。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GameCoreState {
    /// 占据内核。
    Placement(PlacementState),
    /// 滑动合并内核。
    Slide(SlideState),
    /// 抽取内核。
    Draft(DraftState),
}

impl GameCoreState {
    /// 当前玩家的私有手牌（仅抽取内核有）。
    pub fn private_hand(&self, player: usize) -> Option<&[DraftCard]> {
        match self {
            GameCoreState::Draft(d) => d.hands.get(player).map(|h| h.as_slice()),
            _ => None,
        }
    }

    /// 各玩家得分。
    pub fn scores(&self) -> Vec<u64> {
        match self {
            GameCoreState::Placement(_) => Vec::new(),
            GameCoreState::Slide(s) => vec![s.score],
            GameCoreState::Draft(d) => d.scores.clone(),
        }
    }
}

// ═══════════════════════════════════════════════════════════════════
// 玩家视图（信息隐藏）
// ═══════════════════════════════════════════════════════════════════

/// 玩家视图 —— `viewFor` 的产物。
///
/// **公开部分**（棋盘 / 分数 / 合法动作 / 对手手牌数）与**私有部分**（本人手牌）
/// 在结构上分开 ⇒ 「有没有泄露对手信息」可以被机械判定，而不是靠读文本。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerView {
    /// 观察者玩家下标。
    pub agent_id: ActorId,
    /// 当前回合数。
    pub turn: TurnIndex,
    /// 当前轮次（抽取内核用）。
    pub round: usize,
    /// 公开：棋盘行。
    pub board: Vec<String>,
    /// 公开：各玩家得分。
    pub scores: Vec<u64>,
    /// 公开：对手手牌张数。
    pub opponent_hand_size: usize,
    /// 私有：本人手牌（只含本人卡牌 id）。
    pub private_hand: Vec<DraftCard>,
    /// 公开：合法动作摘要。
    pub legal_actions: Vec<String>,
}

// ═══════════════════════════════════════════════════════════════════
// 内核纯函数（自由函数，避免与 `self` 的借用冲突）
// ═══════════════════════════════════════════════════════════════════

/// 把一行非零格压紧并合并相等相邻；返回本次合并得分。
fn slide_line(cells: &mut [u32]) -> u64 {
    let vals: Vec<u32> = cells.iter().copied().filter(|v| *v != 0).collect();
    let mut merged: Vec<u32> = Vec::with_capacity(vals.len());
    let mut gained = 0u64;
    let mut i = 0usize;
    while i < vals.len() {
        if i + 1 < vals.len() && vals[i] == vals[i + 1] {
            // 块值翻倍可能溢出 u32（debug 下 panic、release 下回绕成 0 ⇒ 方块凭空消失）。
            // 溢出即视为「该行到达上限」：不再合并，原值照旧留在盘面。
            match vals[i].checked_mul(2) {
                Some(v) => {
                    merged.push(v);
                    gained += v as u64;
                }
                None => {
                    merged.push(vals[i]);
                }
            }
            i += 2;
        } else {
            merged.push(vals[i]);
            i += 1;
        }
    }
    for (idx, slot) in cells.iter_mut().enumerate() {
        *slot = merged.get(idx).copied().unwrap_or(0);
    }
    gained
}

/// 对某一行（`left`/`right`）或某一列（`up`/`down`）执行滑动。
fn slide_line_of(state: &mut SlideState, w: usize, h: usize, line: usize, dir: &str) -> u64 {
    let mut cells: Vec<u32> = Vec::with_capacity(w.max(h));
    match dir {
        "left" | "right" => {
            for x in 0..w {
                cells.push(state.grid[line * w + x]);
            }
            if dir == "right" {
                cells.reverse();
            }
        }
        _ => {
            for y in 0..h {
                cells.push(state.grid[y * w + line]);
            }
            if dir == "down" {
                cells.reverse();
            }
        }
    }
    let gained = slide_line(&mut cells);
    if dir == "right" || dir == "down" {
        cells.reverse();
    }
    match dir {
        "left" | "right" => {
            for (x, v) in cells.iter().enumerate() {
                state.grid[line * w + x] = *v;
            }
        }
        _ => {
            for (y, v) in cells.iter().enumerate() {
                state.grid[y * w + line] = *v;
            }
        }
    }
    gained
}

/// 该方向的滑动是否会改变棋盘（合法性判据）。
fn slide_would_change(s: &SlideState, w: usize, h: usize, dir: &str) -> bool {
    let mut probe = s.clone();
    match dir {
        "left" | "right" => {
            for line in 0..h {
                slide_line_of(&mut probe, w, h, line, dir);
            }
        }
        _ => {
            for line in 0..w {
                slide_line_of(&mut probe, w, h, line, dir);
            }
        }
    }
    probe.grid != s.grid
}

/// 执行一次完整滑动，返回得分增量。
fn slide_apply(s: &mut SlideState, w: usize, h: usize, dir: &str) -> u64 {
    let mut gained = 0u64;
    match dir {
        "left" | "right" => {
            for line in 0..h {
                gained += slide_line_of(s, w, h, line, dir);
            }
        }
        _ => {
            for line in 0..w {
                gained += slide_line_of(s, w, h, line, dir);
            }
        }
    }
    gained
}

/// 按种子撒入新块（90% 出 2，10% 出 4）。
fn spawn_tile(s: &mut SlideState) {
    let mut empties: Vec<usize> = Vec::new();
    for (i, v) in s.grid.iter().enumerate() {
        if *v == 0 {
            empties.push(i);
        }
    }
    if empties.is_empty() {
        return;
    }
    let pick = s.rng.below(empties.len());
    let roll = s.rng.below(10);
    s.grid[empties[pick]] = if roll == 0 { 4 } else { 2 };
}

/// 是否还有任何可走的滑动。
fn any_move_possible(s: &SlideState, w: usize, h: usize) -> bool {
    ["up", "down", "left", "right"]
        .iter()
        .any(|d| slide_would_change(s, w, h, d))
}

/// 占据内核：`(index, player)` 附近是否存在长度为 `length` 的连线。
fn has_line(
    p: &PlacementState,
    w: usize,
    h: usize,
    index: usize,
    player: u8,
    length: usize,
) -> bool {
    if w == 0 || h == 0 || index >= p.cells.len() {
        return false;
    }
    let x0 = index % w;
    let y0 = index / w;
    let dirs: [(i64, i64); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
    for (dx, dy) in dirs {
        let mut count = 1usize;
        for sign in [1i64, -1i64] {
            let mut step = 1i64;
            loop {
                let x = x0 as i64 + dx * step * sign;
                let y = y0 as i64 + dy * step * sign;
                if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
                    break;
                }
                let cell = p.cells[y as usize * w + x as usize];
                if cell != player {
                    break;
                }
                count += 1;
                step += 1;
            }
        }
        if count >= length {
            return true;
        }
    }
    false
}

// ═══════════════════════════════════════════════════════════════════
// 合成出来的游戏
// ═══════════════════════════════════════════════════════════════════

/// 由规格合成出来的游戏环境。
///
/// 实现 `NtGameEnv` ⇒ 与既有内置游戏（`HexCrucible` / `HexTicTacToe` / `2048`）
/// **同契约**，可直接进自对弈与 RL 训练闭环。
pub struct SpecGame {
    spec: GameSpec,
    core: GameCoreState,
    turn: usize,
    outcome: Option<GameOutcome>,
}

/// 动作被拒绝的原因（**唯一防线**的判词）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionRejection {
    /// 动作种类不认识。
    UnknownKind(String),
    /// 参数字段缺失或类型不对。
    BadParams(&'static str),
    /// 索引越界。
    OutOfRange { index: i64, len: usize },
    /// 格子已被占据。
    CellOccupied(usize),
    /// 该方向无格子可滑（移动非法）。
    NoMove(String),
    /// 游戏已终局。
    Terminal,
}

impl fmt::Display for ActionRejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ActionRejection::UnknownKind(k) => write!(f, "未知动作种类：{k}"),
            ActionRejection::BadParams(msg) => write!(f, "动作参数非法：{msg}"),
            ActionRejection::OutOfRange { index, len } => {
                write!(f, "索引越界：{index}（合法区间 0..{len}）")
            }
            ActionRejection::CellOccupied(i) => write!(f, "格子 {i} 已被占据"),
            ActionRejection::NoMove(d) => write!(f, "该方向无格子可滑：{d}"),
            ActionRejection::Terminal => write!(f, "游戏已终局"),
        }
    }
}

impl SpecGame {
    /// 用规格与种子构造（立即完成一次 setup）。
    pub fn new(spec: GameSpec, seed: u64) -> Result<Self, GameSpecError> {
        spec.validate()?;
        let mut game = Self {
            core: GameCoreState::Placement(PlacementState {
                cells: Vec::new(),
                moves: 0,
            }),
            spec,
            turn: 0,
            outcome: None,
        };
        game.setup(seed);
        Ok(game)
    }

    /// 规格引用。
    pub fn spec(&self) -> &GameSpec {
        &self.spec
    }

    /// 核心状态引用（真源）。
    pub fn core_state(&self) -> &GameCoreState {
        &self.core
    }

    /// 合成后的种子（运行种子与规格盐的混合）。
    fn mixed_seed(&self, seed: u64) -> u64 {
        seed.wrapping_add(self.spec.seed_salt.wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    /// setup：按规格铺初始局面（**纯函数**：只依赖 spec + seed）。
    fn setup(&mut self, seed: u64) {
        let s = self.mixed_seed(seed);
        self.core = match self.spec.kernel {
            Kernel::Placement => GameCoreState::Placement(PlacementState {
                cells: vec![0; self.spec.board.area()],
                moves: 0,
            }),
            Kernel::SlideMerge => {
                let mut st = SlideState {
                    grid: vec![0; self.spec.board.area()],
                    score: 0,
                    best: 0,
                    rng: DeterministicRng::new(s),
                    moves: 0,
                };
                // 开局撒两块 ⇒ 第一手就有合法滑动（空盘死锁不是合法开局）。
                spawn_tile(&mut st);
                spawn_tile(&mut st);
                GameCoreState::Slide(st)
            }
            Kernel::Draft => {
                let players = self.spec.players.max(1);
                let rounds = match self.spec.win {
                    WinCondition::HighestScore { rounds } => rounds.max(1),
                    _ => 5,
                };
                // 手牌张数必须够用满轮数 ⇒ 否则某人手牌先空 ⇒ 无合法动作 ⇒ 局卡死。
                let hand_size = rounds.max(3);
                let total = players.saturating_mul(hand_size).max(players);
                const LADDER: [u64; 9] = [10, 15, 20, 30, 40, 50, 60, 80, 100];
                let mut deck: Vec<DraftCard> = (0..total)
                    .map(|i| DraftCard {
                        id: i as u32,
                        value: LADDER[i % LADDER.len()],
                    })
                    .collect();
                let mut rng = DeterministicRng::new(s);
                rng.shuffle(&mut deck);
                let mut hands: Vec<Vec<DraftCard>> = vec![Vec::new(); players];
                for _ in 0..hand_size {
                    for hand in hands.iter_mut() {
                        if deck.is_empty() {
                            break;
                        }
                        hand.push(deck.remove(0));
                    }
                }
                GameCoreState::Draft(DraftState {
                    deck,
                    hands,
                    scores: vec![0; players],
                    round: 0,
                    moves: 0,
                })
            }
        };
        self.turn = 0;
        self.outcome = None;
    }

    /// 当前玩家下标。
    pub fn current_player_index(&self) -> usize {
        match self.spec.kernel {
            // 滑动合并是单人游戏。
            Kernel::SlideMerge => 0,
            _ => self.turn % self.spec.players.max(1),
        }
    }

    /// validateAction —— **唯一防线**。不通过则状态一律不动。
    pub fn validate_action(&self, action: &Action) -> Result<(), ActionRejection> {
        if self.is_terminal() {
            return Err(ActionRejection::Terminal);
        }
        match self.spec.kernel {
            Kernel::Placement => {
                if action.kind != "Claim" {
                    return Err(ActionRejection::UnknownKind(action.kind.clone()));
                }
                let idx = action
                    .params
                    .get("cell")
                    .and_then(|v| v.as_i64())
                    .ok_or(ActionRejection::BadParams("Claim 需要整数参数 cell"))?;
                let len = self.spec.board.area();
                if idx < 0 || idx as usize >= len {
                    return Err(ActionRejection::OutOfRange { index: idx, len });
                }
                let i = idx as usize;
                if let GameCoreState::Placement(p) = &self.core {
                    if p.cells[i] != 0 {
                        return Err(ActionRejection::CellOccupied(i));
                    }
                }
                Ok(())
            }
            Kernel::SlideMerge => {
                if action.kind != "Move" {
                    return Err(ActionRejection::UnknownKind(action.kind.clone()));
                }
                let dir = action
                    .params
                    .get("dir")
                    .and_then(|v| v.as_str())
                    .ok_or(ActionRejection::BadParams("Move 需要字符串参数 dir"))?;
                if !["up", "down", "left", "right"].contains(&dir) {
                    return Err(ActionRejection::BadParams(
                        "Move 的 dir 必须是 up / down / left / right",
                    ));
                }
                if let GameCoreState::Slide(s) = &self.core {
                    if !slide_would_change(s, self.spec.board.width, self.spec.board.height, dir) {
                        return Err(ActionRejection::NoMove(dir.to_string()));
                    }
                }
                Ok(())
            }
            Kernel::Draft => {
                if action.kind != "Pick" {
                    return Err(ActionRejection::UnknownKind(action.kind.clone()));
                }
                let idx = action
                    .params
                    .get("index")
                    .and_then(|v| v.as_i64())
                    .ok_or(ActionRejection::BadParams("Pick 需要整数参数 index"))?;
                let p = self.current_player_index();
                let hand_len = match &self.core {
                    GameCoreState::Draft(d) => d.hands.get(p).map(|h| h.len()).unwrap_or(0),
                    _ => 0,
                };
                if idx < 0 || idx as usize >= hand_len {
                    return Err(ActionRejection::OutOfRange { index: idx, len: hand_len });
                }
                Ok(())
            }
        }
    }

    /// applyAction —— 只在验证通过后改状态。
    pub fn apply_action(&mut self, action: &Action) -> Result<f64, ActionRejection> {
        self.validate_action(action)?;
        let player = self.current_player_index();
        let spec = self.spec.clone();
        // 自借用回避：把核心状态取出来在局部变量上算，再放回。
        let mut core = std::mem::replace(
            &mut self.core,
            GameCoreState::Placement(PlacementState {
                cells: Vec::new(),
                moves: 0,
            }),
        );
        let mut outcome: Option<GameOutcome> = None;
        let mut reward = 0.0f64;

        match &mut core {
            GameCoreState::Placement(p) => {
                let i = action.params["cell"].as_i64().unwrap_or(-1).max(0) as usize;
                let mark = player as u8 + 1;
                // 越界索引会让 `p.cells[i]` panic（请求里的 cell 是不可信输入）⇒ 显式兜底。
                let in_range = i < p.cells.len();
                if in_range {
                    p.cells[i] = mark;
                }
                p.moves += 1;
                // 终局条件按变体分派：`Fill`（填满即和棋）**不做连线判胜**，
                // 回落成「3 连」会让游戏在填满前就结束，与规格文本矛盾。
                match spec.win {
                    WinCondition::Line { length } => {
                        if in_range && has_line(p, spec.board.width, spec.board.height, i, mark, length)
                        {
                            outcome = Some(GameOutcome::Win(player));
                            reward = 1.0;
                        } else if p.cells.iter().all(|c| *c != 0) {
                            outcome = Some(GameOutcome::Draw);
                        }
                    }
                    WinCondition::Fill => {
                        if p.cells.iter().all(|c| *c != 0) {
                            outcome = Some(GameOutcome::Draw);
                        }
                    }
                    _ => {
                        if p.cells.iter().all(|c| *c != 0) {
                            outcome = Some(GameOutcome::Draw);
                        }
                    }
                }
            }
            GameCoreState::Slide(s) => {
                let dir = action.params["dir"]
                    .as_str()
                    .unwrap_or("left")
                    .to_string();
                let gained = slide_apply(s, spec.board.width, spec.board.height, &dir);
                s.score += gained;
                s.moves += 1;
                spawn_tile(s);
                if let Some(v) = s.grid.iter().copied().max() {
                    s.best = s.best.max(v as u64);
                }
                let target = match spec.win {
                    WinCondition::Tile { target } => target,
                    _ => u64::MAX,
                };
                if s.best >= target {
                    outcome = Some(GameOutcome::Win(0));
                    reward = 1.0;
                } else if !any_move_possible(s, spec.board.width, spec.board.height) {
                    outcome = Some(GameOutcome::Draw);
                }
            }
            GameCoreState::Draft(d) => {
                let idx = action.params["index"].as_i64().unwrap_or(-1).max(0) as usize;
                let mut value = 0u64;
                if let Some(card) = d.hands.get_mut(player).and_then(|h| h.get_mut(idx)) {
                    value = card.value;
                }
                if let Some(hand) = d.hands.get_mut(player) {
                    if idx < hand.len() {
                        hand.remove(idx);
                    }
                }
                if let Some(score) = d.scores.get_mut(player) {
                    *score += value;
                }
                d.moves += 1;
                let rounds = match spec.win {
                    WinCondition::HighestScore { rounds } => rounds,
                    _ => 5,
                };
                d.round = d.moves / spec.players.max(1);
                if d.round >= rounds {
                    let best = d.scores.iter().copied().max().unwrap_or(0);
                    let winners: Vec<usize> = d
                        .scores
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| **s == best)
                        .map(|(i, _)| i)
                        .collect();
                    outcome = Some(if winners.len() == 1 {
                        GameOutcome::Win(winners[0])
                    } else {
                        GameOutcome::Draw
                    });
                    // 奖励归**赢家**，不是「刚刚行动的人」：终局那一手常由输家走出，
                    // 无条件发 1.0 等于给失败方发正反馈（自对弈的 RL 信号会学反）。
                    // 和棋按 0.0 记（与占据/合并两个内核同一口径）。
                    reward = match winners.first() {
                        Some(w) if winners.len() == 1 => {
                            if *w == player {
                                1.0
                            } else {
                                -1.0
                            }
                        }
                        _ => 0.0,
                    };
                }
            }
        }

        self.core = core;
        self.outcome = outcome;
        self.turn += 1;
        Ok(reward)
    }

    /// viewFor —— 信息隐藏的唯一出口。
    pub fn player_view(&self, agent_id: ActorId) -> PlayerView {
        let player = agent_id as usize;
        let legal_summaries: Vec<String> = self
            .legal_actions()
            .iter()
            .map(|a| match a.kind.as_str() {
                "Claim" => format!(
                    "Claim(cell={})",
                    a.params.get("cell").and_then(|v| v.as_i64()).unwrap_or(-1)
                ),
                "Move" => format!(
                    "Move(dir={})",
                    a.params.get("dir").and_then(|v| v.as_str()).unwrap_or("?")
                ),
                "Pick" => format!(
                    "Pick(index={})",
                    a.params.get("index").and_then(|v| v.as_i64()).unwrap_or(-1)
                ),
                other => other.to_string(),
            })
            .collect();
        let (board, private_hand, opponent_hand_size, round) = match &self.core {
            GameCoreState::Placement(p) => {
                let w = self.spec.board.width.max(1);
                let rows = (0..p.cells.len().div_ceil(w))
                    .map(|r| {
                        let end = ((r + 1) * w).min(p.cells.len());
                        p.cells[r * w..end]
                            .iter()
                            .map(|c| {
                                if *c == 0 {
                                    '.'.to_string()
                                } else {
                                    ((b'a' + (c - 1)) as char).to_string()
                                }
                            })
                            .collect::<Vec<String>>()
                            .join(" ")
                    })
                    .collect();
                (rows, Vec::new(), 0, 0)
            }
            GameCoreState::Slide(s) => {
                let w = self.spec.board.width.max(1);
                let rows = (0..s.grid.len().div_ceil(w))
                    .map(|r| {
                        let end = ((r + 1) * w).min(s.grid.len());
                        s.grid[r * w..end]
                            .iter()
                            .map(|c| {
                                if *c == 0 {
                                    ".".to_string()
                                } else {
                                    c.to_string()
                                }
                            })
                            .collect::<Vec<String>>()
                            .join(" ")
                    })
                    .collect();
                (rows, Vec::new(), 0, 0)
            }
            GameCoreState::Draft(d) => {
                let rounds = match self.spec.win {
                    WinCondition::HighestScore { rounds } => rounds,
                    _ => 5,
                };
                let rows = vec![format!("round {}/{}", d.round + 1, rounds)];
                let mine = d.hands.get(player).cloned().unwrap_or_default();
                let others = d
                    .hands
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != player)
                    .map(|(_, h)| h.len())
                    .sum();
                (rows, mine, others, d.round)
            }
        };
        PlayerView {
            agent_id,
            turn: self.turn,
            round,
            board,
            scores: self.core.scores(),
            opponent_hand_size,
            private_hand,
            legal_actions: legal_summaries,
        }
    }

    /// 视图的文本渲染（`get_text_state` 的实现，读的是 `player_view`）。
    fn render_view(&self, view: &PlayerView) -> String {
        let mut s = String::new();
        s.push_str(&format!(
            "{} | turn {} | {}\n",
            self.spec.name,
            view.turn,
            self.spec.archetype.describe()
        ));
        for row in &view.board {
            s.push_str(row);
            s.push('\n');
        }
        if !view.scores.is_empty() {
            let scores: Vec<String> = view
                .scores
                .iter()
                .enumerate()
                .map(|(i, v)| format!("P{}={}", i, v))
                .collect();
            s.push_str(&format!("scores: {}\n", scores.join(" ")));
        }
        if !view.private_hand.is_empty() {
            let hand: Vec<String> = view
                .private_hand
                .iter()
                .map(|c| format!("#{}={}", c.id, c.value))
                .collect();
            s.push_str(&format!("your hand: {}\n", hand.join(", ")));
            s.push_str(&format!(
                "opponent holds {} card(s)\n",
                view.opponent_hand_size
            ));
        }
        s.push_str(&format!("legal: {}\n", view.legal_actions.join(", ")));
        s
    }

    /// 当前观测（文本 + 合法动作）。
    fn observe_current(&self) -> Observation {
        let view = self.player_view(self.current_player());
        Observation {
            text: self.render_view(&view),
            legal_actions: self.legal_actions(),
            hexagram: None,
            phi: None,
        }
    }
}

impl NtGameEnv for SpecGame {
    fn meta(&self) -> GameMeta {
        let skills = match self.spec.archetype {
            Archetype::BoardDuel => vec![
                CognitiveSkill::Planning,
                CognitiveSkill::PatternRecognition,
                CognitiveSkill::AdversarialThinking,
            ],
            Archetype::MergePuzzle => vec![
                CognitiveSkill::Planning,
                CognitiveSkill::Optimization,
            ],
            Archetype::CardDuel => vec![
                CognitiveSkill::Optimization,
                CognitiveSkill::MultiStepReasoning,
                CognitiveSkill::AdversarialThinking,
            ],
        };
        GameMeta {
            name: self.spec.name.clone(),
            description: self.spec.archetype.describe().to_string(),
            min_constellation: 0,
            max_constellation: 5,
            target_skills: skills,
            is_builtin: false,
        }
    }

    fn reset(&mut self, seed: Option<u64>) -> Observation {
        self.setup(seed.unwrap_or(0));
        self.observe_current()
    }

    fn step(&mut self, action: &Action) -> StepResult {
        if self.is_terminal() {
            return StepResult {
                observation: self.observe_current(),
                reward: 0.0,
                done: true,
                info: json!({"applied": false, "reason": "terminal"}),
            };
        }
        match self.apply_action(action) {
            Ok(reward) => StepResult {
                observation: self.observe_current(),
                reward,
                done: self.is_terminal(),
                info: json!({"applied": true}),
            },
            Err(reason) => StepResult {
                observation: self.observe_current(),
                reward: 0.0,
                done: self.is_terminal(),
                info: json!({"applied": false, "reason": reason.to_string()}),
            },
        }
    }

    fn state(&self) -> GameState {
        let scores: HashMap<ActorId, f64> = self
            .core
            .scores()
            .iter()
            .enumerate()
            .map(|(i, v)| (i as ActorId, *v as f64))
            .collect();
        GameState {
            turn: self.turn,
            current_player: self.current_player_index() as ActorId,
            is_terminal: self.is_terminal(),
            scores,
            energy: HashMap::new(),
            hexagram_states: Vec::new(),
            board_size: (self.spec.board.width, self.spec.board.height),
            difficulty: Difficulty::from_constellation(0),
            custom: serde_json::to_value(&self.core).unwrap_or(Value::Null),
        }
    }

    fn legal_actions(&self) -> Vec<Action> {
        if self.is_terminal() {
            return Vec::new();
        }
        let actor = self.current_player_index() as ActorId;
        match &self.core {
            GameCoreState::Placement(p) => (0..p.cells.len())
                .filter(|i| p.cells[*i] == 0)
                .map(|i| Action {
                    kind: "Claim".to_string(),
                    params: json!({"cell": i}),
                    actor_id: actor,
                })
                .collect(),
            GameCoreState::Slide(s) => ["left", "right", "up", "down"]
                .iter()
                .filter(|d| {
                    slide_would_change(s, self.spec.board.width, self.spec.board.height, d)
                })
                .map(|d| Action {
                    kind: "Move".to_string(),
                    params: json!({"dir": d}),
                    actor_id: actor,
                })
                .collect(),
            GameCoreState::Draft(d) => {
                let p = self.current_player_index();
                let hand_len = d.hands.get(p).map(|h| h.len()).unwrap_or(0);
                (0..hand_len)
                    .map(|i| Action {
                        kind: "Pick".to_string(),
                        params: json!({"index": i}),
                        actor_id: actor,
                    })
                    .collect()
            }
        }
    }

    fn is_terminal(&self) -> bool {
        self.outcome.is_some()
    }

    fn current_player(&self) -> ActorId {
        self.current_player_index() as ActorId
    }

    fn num_players(&self) -> usize {
        self.spec.players.max(1)
    }

    fn get_text_state(&self, agent_id: ActorId) -> String {
        let view = self.player_view(agent_id);
        self.render_view(&view)
    }

    fn get_game_rules(&self) -> String {
        self.spec.rules_text()
    }

    fn outcome(&self) -> Option<GameOutcome> {
        self.outcome
    }

    fn turn_budget(&self) -> Option<usize> {
        Some(self.spec.turn_budget())
    }

    fn render(&self, mode: RenderMode) -> String {
        match mode {
            RenderMode::None => String::new(),
            _ => self.get_text_state(self.current_player()),
        }
    }
}

// ═══════════════════════════════════════════════════════════════════
// 纯度门
// ═══════════════════════════════════════════════════════════════════

/// 单项检查的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PurityStatus {
    /// 通过。
    Pass,
    /// 不通过。
    Fail,
    /// 该内核不适用（如公开信息内核的「信息隐藏」检查）。
    NotApplicable,
}

impl PurityStatus {
    pub fn id(self) -> &'static str {
        match self {
            PurityStatus::Pass => "pass",
            PurityStatus::Fail => "fail",
            PurityStatus::NotApplicable => "n/a",
        }
    }
}

/// 一项纯度检查。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PurityCheck {
    /// 检查 id（稳定标识）。
    pub id: String,
    /// 检查名。
    pub title: String,
    /// 结论。
    pub status: PurityStatus,
    /// 证据 / 失败原因。
    pub detail: String,
}

/// 纯度报告 —— 生成式游戏的**自证**。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogicPurityReport {
    /// 逐项检查。
    pub checks: Vec<PurityCheck>,
}

impl LogicPurityReport {
    /// 全部检查都通过（或不适用）才算通过。
    pub fn passed(&self) -> bool {
        self.checks.iter().all(|c| c.status != PurityStatus::Fail)
    }

    /// 失败的检查。
    pub fn failures(&self) -> Vec<&PurityCheck> {
        self.checks
            .iter()
            .filter(|c| c.status == PurityStatus::Fail)
            .collect()
    }

    /// JSON 摘要（写进 MCP 回执与计划书）。
    pub fn to_json(&self) -> Value {
        json!({
            "passed": self.passed(),
            "checks": self.checks.iter().map(|c| json!({
                "id": c.id,
                "title": c.title,
                "status": c.status.id(),
                "detail": c.detail,
            })).collect::<Vec<Value>>(),
        })
    }
}

/// 纯度探针：跑一局贪心对局，记录动作序列与终局状态。
fn probe_run(
    spec: &GameSpec,
    seed: u64,
    max_steps: usize,
) -> (Vec<Action>, GameCoreState, Vec<String>) {
    let mut game = match SpecGame::new(spec.clone(), seed) {
        Ok(g) => g,
        Err(_) => {
            return (
                Vec::new(),
                GameCoreState::Placement(PlacementState {
                    cells: Vec::new(),
                    moves: 0,
                }),
                Vec::new(),
            )
        }
    };
    let mut actions: Vec<Action> = Vec::new();
    let mut texts: Vec<String> = Vec::new();
    for _ in 0..max_steps {
        if game.is_terminal() {
            break;
        }
        let legal = game.legal_actions();
        let Some(action) = legal.first().cloned() else {
            break;
        };
        let result = game.step(&action);
        actions.push(action);
        texts.push(result.observation.text);
        if result.done {
            break;
        }
    }
    (actions, game.core.clone(), texts)
}

/// 跑纯度门。
pub fn run_purity_gate(spec: &GameSpec, seed: u64) -> LogicPurityReport {
    let mut checks: Vec<PurityCheck> = Vec::new();
    let max_steps = spec.turn_budget().min(256);

    // ① 确定性重置：同种子两次 setup 必须完全一致。
    let a = SpecGame::new(spec.clone(), seed);
    let b = SpecGame::new(spec.clone(), seed);
    let (ok, detail) = match (&a, &b) {
        (Ok(x), Ok(y)) => {
            let same = x.core_state() == y.core_state();
            (
                same,
                if same {
                    "同种子两次 setup 的核心状态逐字段相等".to_string()
                } else {
                    format!(
                        "同种子两次 setup 状态不同：{:?} vs {:?}",
                        x.core_state(),
                        y.core_state()
                    )
                },
            )
        }
        (Err(e), _) | (_, Err(e)) => (false, format!("构造失败：{e}")),
    };
    checks.push(PurityCheck {
        id: "deterministic_reset".to_string(),
        title: "同种子重置得同局".to_string(),
        status: if ok { PurityStatus::Pass } else { PurityStatus::Fail },
        detail,
    });

    // ② 无 wall-clock：走步后重置，重置后的状态必须与全新实例一致。
    {
        let mut g = match SpecGame::new(spec.clone(), seed) {
            Ok(g) => g,
            Err(e) => {
                checks.push(PurityCheck {
                    id: "no_wall_clock".to_string(),
                    title: "重置不受墙上时钟影响".to_string(),
                    status: PurityStatus::Fail,
                    detail: format!("构造失败：{e}"),
                });
                checks.extend(other_checks(spec, seed, max_steps));
                return LogicPurityReport { checks };
            }
        };
        if let Some(action) = g.legal_actions().first().cloned() {
            let _ = g.step(&action);
        }
        g.reset(Some(seed));
        let after_reset = g.core_state().clone();
        let fresh = match SpecGame::new(spec.clone(), seed) {
            Ok(f) => f.core_state().clone(),
            Err(_) => after_reset.clone(),
        };
        let ok = after_reset == fresh;
        checks.push(PurityCheck {
            id: "no_wall_clock".to_string(),
            title: "重置不受墙上时钟影响".to_string(),
            status: if ok { PurityStatus::Pass } else { PurityStatus::Fail },
            detail: if ok {
                "走步后重置 ⇒ 与全新实例状态相等（无环境时间依赖）".to_string()
            } else {
                "走步后重置 ⇒ 状态与全新实例不同（疑似依赖环境时间）".to_string()
            },
        });
    }

    checks.extend(other_checks(spec, seed, max_steps));
    LogicPurityReport { checks }
}

/// 除①②之外的全部检查。
fn other_checks(spec: &GameSpec, seed: u64, max_steps: usize) -> Vec<PurityCheck> {
    let mut checks: Vec<PurityCheck> = Vec::new();
    let (actions, final_state, texts) = probe_run(spec, seed, max_steps);

    // ③ 可复现对局：同一动作序列重放 ⇒ 终局状态与观测文本逐字相同。
    {
        match SpecGame::new(spec.clone(), seed) {
            Ok(mut replay) => {
                let mut replay_state = replay.core_state().clone();
                let mut replay_texts: Vec<String> = Vec::new();
                for action in &actions {
                    let result = replay.step(action);
                    replay_texts.push(result.observation.text);
                    replay_state = replay.core_state().clone();
                }
                let ok = replay_state == final_state && replay_texts == texts;
                checks.push(PurityCheck {
                    id: "seeded_replay".to_string(),
                    title: "同动作序列重放得同结果".to_string(),
                    status: if ok { PurityStatus::Pass } else { PurityStatus::Fail },
                    detail: if ok {
                        format!("重放 {} 步后状态与观测逐字相同", actions.len())
                    } else {
                        "重放后状态或观测与原局不同（不可复现）".to_string()
                    },
                });
            }
            Err(e) => checks.push(PurityCheck {
                id: "seeded_replay".to_string(),
                title: "同动作序列重放得同结果".to_string(),
                status: PurityStatus::Fail,
                detail: format!("构造失败：{e}"),
            }),
        }
    }

    // ④ JSON 无损往返。
    {
        let encoded = serde_json::to_string(&final_state);
        let decoded = encoded
            .as_ref()
            .ok()
            .and_then(|s| serde_json::from_str::<GameCoreState>(s).ok());
        let ok = match (&encoded, &decoded) {
            (Ok(s), Some(d)) => {
                serde_json::to_string(d).map(|s2| s2 == *s).unwrap_or(false)
            }
            _ => false,
        };
        checks.push(PurityCheck {
            id: "json_roundtrip".to_string(),
            title: "状态可 JSON 无损往返".to_string(),
            status: if ok { PurityStatus::Pass } else { PurityStatus::Fail },
            detail: if ok {
                "序列化 → 反序列化 → 再序列化，字节一致".to_string()
            } else {
                "状态经 JSON 往返后不一致（或无法序列化）".to_string()
            },
        });
    }

    // ⑤ 非法动作不得改状态（validateAction 是唯一防线）。
    {
        match SpecGame::new(spec.clone(), seed) {
            Ok(mut g) => {
                let before = g.core_state().clone();
                let illegal = illegal_action(spec);
                let result = g.step(&illegal);
                let after = g.core_state().clone();
                let applied = result
                    .info
                    .get("applied")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                let ok = before == after && !applied && !result.done;
                checks.push(PurityCheck {
                    id: "illegal_action_rejected".to_string(),
                    title: "非法动作不改变状态".to_string(),
                    status: if ok { PurityStatus::Pass } else { PurityStatus::Fail },
                    detail: if ok {
                        format!("提交非法动作 {:?} 被拒且状态未变", illegal.kind)
                    } else {
                        format!("非法动作 {:?} 竟被接受或改了状态", illegal.kind)
                    },
                });
            }
            Err(e) => checks.push(PurityCheck {
                id: "illegal_action_rejected".to_string(),
                title: "非法动作不改变状态".to_string(),
                status: PurityStatus::Fail,
                detail: format!("构造失败：{e}"),
            }),
        }
    }

    // ⑥ 信息隐藏：私有手牌不得泄露给对手视角。
    match spec.kernel {
        Kernel::Draft => match SpecGame::new(spec.clone(), seed) {
            Ok(mut g) => {
                if let Some(action) = g.legal_actions().first().cloned() {
                    let _ = g.step(&action);
                }
                let mut leaked: Vec<String> = Vec::new();
                for viewer in 0..spec.players {
                    let view = g.player_view(viewer as ActorId);
                    // 判据用**结构化**比对（本人手牌 id 集合 ⊆ 视角私有手牌 id 集合），
                    // 不用「序列化文本里有没有这个 id 子串」—— 子串匹配会把
                    // 对手卡牌 #1 误判成泄露了 #12（十进制前缀相同）⇒ 对正确实现报假红。
                    let own_ids: Vec<u32> = view.private_hand.iter().map(|c| c.id).collect();
                    if let GameCoreState::Draft(d) = g.core_state() {
                        for (pi, hand) in d.hands.iter().enumerate() {
                            if pi == viewer {
                                continue;
                            }
                            for card in hand {
                                if own_ids.contains(&card.id) {
                                    leaked.push(format!(
                                        "P{viewer} 视角泄露了 P{pi} 的卡牌 #{}",
                                        card.id
                                    ));
                                }
                            }
                        }
                    }
                }
                let ok = leaked.is_empty();
                checks.push(PurityCheck {
                    id: "information_hiding".to_string(),
                    title: "对手视角不泄露私有手牌".to_string(),
                    status: if ok { PurityStatus::Pass } else { PurityStatus::Fail },
                    detail: if ok {
                        "每个玩家视角只含本人手牌 id".to_string()
                    } else {
                        leaked.join("; ")
                    },
                });
            }
            Err(e) => checks.push(PurityCheck {
                id: "information_hiding".to_string(),
                title: "对手视角不泄露私有手牌".to_string(),
                status: PurityStatus::Fail,
                detail: format!("构造失败：{e}"),
            }),
        },
        _ => checks.push(PurityCheck {
            id: "information_hiding".to_string(),
            title: "对手视角不泄露私有手牌".to_string(),
            status: PurityStatus::NotApplicable,
            detail: format!("内核 {} 无私有信息，该项不适用", spec.kernel.id()),
        }),
    }

    checks
}

/// 构造一个**必然非法**的动作（用于纯度门第⑤项）。
fn illegal_action(spec: &GameSpec) -> Action {
    match spec.kernel {
        Kernel::Placement => Action {
            kind: "Claim".to_string(),
            params: json!({"cell": spec.board.area() + 100}),
            actor_id: 0,
        },
        Kernel::SlideMerge => Action {
            kind: "Move".to_string(),
            params: json!({"dir": "sideways"}),
            actor_id: 0,
        },
        Kernel::Draft => Action {
            kind: "Pick".to_string(),
            params: json!({"index": 9999}),
            actor_id: 0,
        },
    }
}

// ═══════════════════════════════════════════════════════════════════
// 合成器
// ═══════════════════════════════════════════════════════════════════

/// 合成器：规格 → 可玩环境 + 纯度报告。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Synthesizer;

impl Synthesizer {
    /// 只合成可玩环境（不跑纯度门）。
    pub fn build(spec: &GameSpec, seed: u64) -> Result<SpecGame, GameSpecError> {
        SpecGame::new(spec.clone(), seed)
    }

    /// 合成并跑纯度门。
    pub fn synthesize(
        spec: &GameSpec,
        seed: u64,
    ) -> Result<(SpecGame, LogicPurityReport), GameSpecError> {
        let game = SpecGame::new(spec.clone(), seed)?;
        let report = run_purity_gate(spec, seed);
        Ok((game, report))
    }
}

// ═══════════════════════════════════════════════════════════════════
// 测试
// ═══════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_mind::nt_game::nt_generator::nt_spec::BoardSpec;

    fn spec_of(a: Archetype) -> GameSpec {
        let mut s = a.default_spec();
        s.name = format!("{} Test", a.id());
        s
    }

    #[test]
    fn rng_is_deterministic_and_serializable() {
        let mut r1 = DeterministicRng::new(7);
        let mut r2 = DeterministicRng::new(7);
        for _ in 0..16 {
            assert_eq!(r1.next_u64(), r2.next_u64());
        }
        let r = DeterministicRng::new(3);
        let s = serde_json::to_string(&r).expect("序列化");
        let back: DeterministicRng = serde_json::from_str(&s).expect("反序列化");
        assert_eq!(r, back);
    }

    #[test]
    fn same_seed_same_game() {
        let spec = spec_of(Archetype::MergePuzzle);
        let g1 = SpecGame::new(spec.clone(), 42).expect("构造");
        let g2 = SpecGame::new(spec.clone(), 42).expect("构造");
        assert_eq!(g1.core_state(), g2.core_state());
    }

    #[test]
    fn different_seed_changes_slide_game() {
        let spec = spec_of(Archetype::MergePuzzle);
        let g1 = SpecGame::new(spec.clone(), 1).expect("构造");
        let g2 = SpecGame::new(spec.clone(), 2).expect("构造");
        let ra = match g1.core_state() {
            GameCoreState::Slide(s) => s.rng,
            _ => unreachable!(),
        };
        let rb = match g2.core_state() {
            GameCoreState::Slide(s) => s.rng,
            _ => unreachable!(),
        };
        assert_ne!(ra, rb, "不同种子必须给出不同的随机流状态");
    }

    #[test]
    fn slide_game_starts_playable() {
        let spec = spec_of(Archetype::MergePuzzle);
        let g = SpecGame::new(spec.clone(), 5).expect("构造");
        assert!(
            !g.legal_actions().is_empty(),
            "开局必须有合法滑动（空盘死锁不是合法开局）"
        );
    }

    #[test]
    fn placement_rejects_occupied_cell_and_keeps_state() {
        let spec = spec_of(Archetype::BoardDuel);
        let mut g = SpecGame::new(spec.clone(), 1).expect("构造");
        let act = Action {
            kind: "Claim".to_string(),
            params: json!({"cell": 0}),
            actor_id: 0,
        };
        g.step(&act);
        let before = g.core_state().clone();
        let again = g.step(&act);
        assert_eq!(g.core_state(), &before, "非法动作不得改状态");
        assert_eq!(
            again.info.get("applied").and_then(|v| v.as_bool()),
            Some(false)
        );
    }

    #[test]
    fn placement_line_win_is_detected() {
        let spec = spec_of(Archetype::BoardDuel);
        let mut g = SpecGame::new(spec.clone(), 1).expect("构造");
        // 回合严格轮换（P0 / P1 / P0 / P1 / P0）⇒ P0 拿 0/1/2 连成第一行 ⇒ 胜。
        let moves: [(usize, usize); 5] = [(0, 0), (8, 1), (1, 0), (6, 1), (2, 0)];
        for (cell, _player) in moves {
            let act = Action {
                kind: "Claim".to_string(),
                params: json!({"cell": cell}),
                actor_id: 0,
            };
            g.step(&act);
        }
        assert!(g.is_terminal(), "连成 3 个必须判终局");
        assert_eq!(g.outcome(), Some(GameOutcome::Win(0)));
    }

    #[test]
    fn placement_turn_alternates_between_players() {
        let spec = spec_of(Archetype::BoardDuel);
        let mut g = SpecGame::new(spec.clone(), 1).expect("构造");
        assert_eq!(g.current_player(), 0);
        let act = Action {
            kind: "Claim".to_string(),
            params: json!({"cell": 0}),
            actor_id: 0,
        };
        g.step(&act);
        assert_eq!(g.current_player(), 1, "回合必须轮换到对手");
    }

    #[test]
    fn slide_move_scores_and_spawns_tile() {
        let spec = spec_of(Archetype::MergePuzzle);
        let mut g = SpecGame::new(spec.clone(), 5).expect("构造");
        let before = g.core_state().clone();
        let act = Action {
            kind: "Move".to_string(),
            params: json!({"dir": "left"}),
            actor_id: 0,
        };
        let r = g.step(&act);
        assert_eq!(r.info.get("applied").and_then(|v| v.as_bool()), Some(true));
        assert_ne!(g.core_state(), &before, "合法滑动必须改变状态");
    }

    #[test]
    fn draft_hands_are_private_per_player() {
        let spec = spec_of(Archetype::CardDuel);
        let rounds = match spec.win {
            WinCondition::HighestScore { rounds } => rounds,
            _ => 5,
        };
        let g = SpecGame::new(spec.clone(), 9).expect("构造");
        let view0 = g.player_view(0);
        let view1 = g.player_view(1);
        assert_eq!(view0.private_hand.len(), rounds.max(3));
        assert_eq!(view1.private_hand.len(), rounds.max(3));
        let ids0: Vec<u32> = view0.private_hand.iter().map(|c| c.id).collect();
        let ids1: Vec<u32> = view1.private_hand.iter().map(|c| c.id).collect();
        for id in &ids1 {
            assert!(!ids0.contains(id), "P0 视角不得含 P1 的卡牌 id {id}");
        }
    }

    #[test]
    fn draft_scoring_and_terminal_outcome() {
        let spec = spec_of(Archetype::CardDuel);
        let mut g = SpecGame::new(spec.clone(), 9).expect("构造");
        let rounds = match spec.win {
            WinCondition::HighestScore { rounds } => rounds,
            _ => 5,
        };
        for _ in 0..(rounds * spec.players) {
            if g.is_terminal() {
                break;
            }
            let Some(act) = g.legal_actions().first().cloned() else {
                break;
            };
            g.step(&act);
        }
        assert!(g.is_terminal(), "{} 回合后必须终局", rounds);
        assert!(g.outcome().is_some());
    }

    #[test]
    fn draft_terminal_reward_goes_to_the_winner() {
        // 回归：终局那一手常由**输家**走出，无条件发 +1.0 等于给失败方发正反馈
        // （自对弈的 RL 信号会学反）⇒ 奖励必须归赢家，和棋记 0.0。
        // 覆盖多个种子：必须同时出现「赢家是最后一手」与「赢家不是最后一手」两种局面，
        // 否则单一种子可能碰巧落在同一分支上，测不出归属错误。
        let spec = spec_of(Archetype::CardDuel);
        let rounds = match spec.win {
            WinCondition::HighestScore { rounds } => rounds,
            _ => 5,
        };
        let mut saw_winner_acted = false;
        let mut saw_winner_did_not_act = false;
        for seed in 1..=12u64 {
            let mut g = SpecGame::new(spec.clone(), seed).expect("构造");
            let mut last_actor = 0usize;
            let mut last_reward = 0.0f64;
            for _ in 0..(rounds * spec.players) {
                if g.is_terminal() {
                    break;
                }
                let Some(act) = g.legal_actions().first().cloned() else {
                    break;
                };
                last_actor = act.actor_id as usize;
                last_reward = g.step(&act).reward;
            }
            assert!(g.is_terminal(), "seed {seed}：{rounds} 回合后必须终局");
            match g.outcome() {
                Some(GameOutcome::Win(winner)) => {
                    let winner = winner as usize;
                    let expected = if winner == last_actor { 1.0 } else { -1.0 };
                    assert_eq!(
                        last_reward, expected,
                        "seed {seed}：赢家是 P{winner}，最后一手是 P{last_actor} ⇒ 奖励应为 {expected}，实际 {last_reward}"
                    );
                    if winner == last_actor {
                        saw_winner_acted = true;
                    } else {
                        saw_winner_did_not_act = true;
                    }
                }
                _ => {
                    assert_eq!(last_reward, 0.0, "seed {seed}：和棋的终局奖励必须是 0.0");
                }
            }
        }
        assert!(
            saw_winner_acted && saw_winner_did_not_act,
            "两种局面都要覆盖到（赢家是最后一手 / 赢家不是最后一手），否则测不出归属错误"
        );
    }

    #[test]
    fn placement_fill_condition_does_not_end_on_three_in_a_row() {
        // 回归：`Fill`（填满即和棋）曾回落成「3 连判胜」⇒ 3 连时游戏必须**还没结束**。
        let mut spec = spec_of(Archetype::BoardDuel);
        spec.win = WinCondition::Fill;
        spec.board = BoardSpec {
            width: 4,
            height: 4,
        };
        let mut g = SpecGame::new(spec.clone(), 3).expect("构造");
        let moves: [(usize, usize); 5] = [(0, 0), (8, 1), (1, 0), (6, 1), (2, 0)];
        for (cell, _player) in moves {
            let act = Action {
                kind: "Claim".to_string(),
                params: json!({"cell": cell}),
                actor_id: 0,
            };
            g.step(&act);
        }
        assert!(
            !g.is_terminal(),
            "Fill 条件下 3 连不得判胜（棋盘未填满）"
        );
    }

    #[test]
    fn placement_ignores_out_of_range_cell() {
        // 回归：请求里的 cell 是不可信输入，越界索引不得 panic。
        let spec = spec_of(Archetype::BoardDuel);
        let mut g = SpecGame::new(spec.clone(), 3).expect("构造");
        let act = Action {
            kind: "Claim".to_string(),
            params: json!({"cell": 9999}),
            actor_id: 0,
        };
        let r = g.step(&act);
        assert_eq!(r.info.get("applied").and_then(|v| v.as_bool()), Some(false));
    }

    #[test]
    fn purity_gate_has_no_false_red_for_many_rounds() {
        // 回归：信息隐藏曾用「序列化文本里有没有这个 id 子串」判泄露 ⇒ 对手卡牌 #1
        // 会误判成泄露了 #12 ⇒ rounds >= 6 的卡牌游戏纯度门恒假红。
        let mut spec = spec_of(Archetype::CardDuel);
        spec.win = WinCondition::HighestScore { rounds: 12 };
        let report = run_purity_gate(&spec, 42);
        let fails = report.failures();
        assert!(fails.is_empty(), "12 回合的卡牌游戏不得误报：{:?}", fails);
    }

    #[test]
    fn purity_gate_passes_for_all_archetypes() {
        for a in Archetype::ALL {
            let spec = spec_of(a);
            let report = run_purity_gate(&spec, 42);
            let fails = report.failures();
            assert!(fails.is_empty(), "{:?} 纯度门失败：{:?}", a, fails);
            assert!(report.passed());
        }
    }

    #[test]
    fn purity_gate_has_all_expected_checks() {
        let spec = spec_of(Archetype::CardDuel);
        let report = run_purity_gate(&spec, 42);
        let ids: Vec<&str> = report.checks.iter().map(|c| c.id.as_str()).collect();
        for expected in [
            "deterministic_reset",
            "no_wall_clock",
            "seeded_replay",
            "json_roundtrip",
            "illegal_action_rejected",
            "information_hiding",
        ] {
            assert!(ids.contains(&expected), "缺检查项 {expected}：{ids:?}");
        }
    }

    #[test]
    fn purity_gate_information_hiding_is_na_for_public_kernels() {
        let spec = spec_of(Archetype::BoardDuel);
        let report = run_purity_gate(&spec, 42);
        let check = report
            .checks
            .iter()
            .find(|c| c.id == "information_hiding")
            .expect("检查项存在");
        assert_eq!(check.status, PurityStatus::NotApplicable);
    }

    #[test]
    fn generated_game_conforms_to_env_contract() {
        let spec = spec_of(Archetype::BoardDuel);
        let mut g = SpecGame::new(spec.clone(), 1).expect("构造");
        assert!(!g.meta().name.is_empty());
        assert!(!g.meta().is_builtin, "生成的游戏不是内置游戏");
        assert_eq!(g.num_players(), 2);
        assert!(g.turn_budget().is_some());
        assert!(!g.get_game_rules().is_empty());
        let obs = g.reset(Some(3));
        assert!(!obs.text.is_empty());
        assert!(!obs.legal_actions.is_empty());
        let st = g.state();
        assert!(!st.custom.is_null());
    }
}
