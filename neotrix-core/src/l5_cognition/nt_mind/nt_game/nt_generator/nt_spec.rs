//! 游戏规格（`GameSpec`）—— 生成式游戏的**唯一真源**。
//!
//! ## 熔炼来源
//!
//! - 上游：`gamedev-skills/awesome-gamedev-agent-skills`（Apache-2.0，2026-10-21 取源，
//!   raw LICENSE 首段实证）· `skills/genres/puzzle/SKILL.md`（板面即真源、先验后提交、
//!   种子化随机、生成后须可解）· `router/SKILL.md`（检测 → 分类 → 最小集 → 组合序）。
//! - 已吸收公理（2026-09-23 `ABSORPTION-GAME-SKILLS.md` A/E）：游戏 = 6 个纯函数；
//!   唯一规划文件；数值全进数据，一次只调一个。
//!
//! ## 公理（逐条可追）
//!
//! 1. **板面即真源**（puzzle skill：「The board model is the single source of truth
//!    (logic, not visuals)」）⇒ 本模块只描述**逻辑**，渲染是消费者。
//! 2. **数值全进数据**（公理 E）⇒ 可调参数全在 `GameSpec`，代码里不写死数值。
//! 3. **先验后提交**（公理 A：`validateAction` 是唯一防线）⇒ 动作合法性由规格判定。
//! 4. **确定性**（公理 B + puzzle skill：「Unseeded refill RNG → 不可复现」）⇒
//!    随机源是规格的一部分（`seed_salt`），同种子必得同局。

use std::fmt;

use serde::{Deserialize, Serialize};

// ═══════════════════════════════════════════════════════════════════
// 规则内核（Kernel）—— 决定一局游戏的**转移函数**形态
// ═══════════════════════════════════════════════════════════════════

/// 规则内核：同一内核下换参数 = 换一局游戏。
///
/// 内核是「转移函数形态」而非「题材」：题材（西部/太空/侦探）不进内核，
/// 那是美术与叙事层的事（见 `nt_plan.rs` 的风格公式与资产清单）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kernel {
    /// 位置占据：在格子上落子，连成一线即胜（井字棋 / 连五 / 黑白棋）。
    Placement,
    /// 滑动合并：整行整列滑动并合并同类数字（2048 / 滑动方块）。
    SlideMerge,
    /// 抽取抉择：每回合从**私有手牌**里选一张计分，多回合后最高分胜（卡牌 / RPG 抉择）。
    Draft,
}

impl Kernel {
    /// 该内核**是否用棋盘**。
    ///
    /// 抽取抉择内核（卡牌）没有棋盘 ⇒ 它的 `board` 合法值是 `0x0`，
    /// 校验不得拿「棋盘退化」去拒它（否则卡牌类规格永远生成不出来）。
    pub fn needs_board(self) -> bool {
        matches!(self, Kernel::Placement | Kernel::SlideMerge)
    }

    /// 该内核的合法终局条件集合（规格校验用）。
    pub fn accepts(self, win: &WinCondition) -> bool {
        matches!(
            (self, win),
            (Kernel::Placement, WinCondition::Line { .. } | WinCondition::Fill)
                | (Kernel::SlideMerge, WinCondition::Tile { .. })
                | (Kernel::Draft, WinCondition::HighestScore { .. })
        )
    }

    /// 内核的稳定标识（写进规格 JSON 与档案名）。
    pub fn id(self) -> &'static str {
        match self {
            Kernel::Placement => "placement",
            Kernel::SlideMerge => "slide_merge",
            Kernel::Draft => "draft",
        }
    }
}

impl fmt::Display for Kernel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

// ═══════════════════════════════════════════════════════════════════
// 原型（Archetype）—— 上游「genre」的对应物
// ═══════════════════════════════════════════════════════════════════

/// 原型：一套内核 + 一组默认参数的模板。
///
/// 上游 router 的 genre 是「组合模板」（composes engine + disciplines），
/// 不重教原语；此处同理：**原型只给默认参数，不自带新规则**。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Archetype {
    /// 棋盘对弈：轮流落子，连线或填满为终局。
    BoardDuel,
    /// 数字合并：滑动合并同类，合成目标值即胜。
    MergePuzzle,
    /// 卡牌对战：每回合从私有手牌里选一张，多回合比总分。
    CardDuel,
}

impl Archetype {
    /// 全部原型（遍历用；顺序 = 路由表的默认优先级）。
    pub const ALL: [Archetype; 3] = [Archetype::BoardDuel, Archetype::MergePuzzle, Archetype::CardDuel];

    /// 该原型使用的规则内核。
    pub fn kernel(self) -> Kernel {
        match self {
            Archetype::BoardDuel => Kernel::Placement,
            Archetype::MergePuzzle => Kernel::SlideMerge,
            Archetype::CardDuel => Kernel::Draft,
        }
    }

    /// 原型名（写进规格 JSON）。
    pub fn id(self) -> &'static str {
        match self {
            Archetype::BoardDuel => "board_duel",
            Archetype::MergePuzzle => "merge_puzzle",
            Archetype::CardDuel => "card_duel",
        }
    }

    /// 一句话描述（写进 `GameMeta.description` 与计划书）。
    pub fn describe(self) -> &'static str {
        match self {
            Archetype::BoardDuel => "轮流落子的棋盘对弈：连成一线或填满棋盘为终局",
            Archetype::MergePuzzle => "滑动并合并同类数字：合成目标值即胜",
            Archetype::CardDuel => "每回合从私有手牌里选一张计分：多回合后总分最高者胜",
        }
    }

    /// 该原型的**默认规格**（参数化生成的基线）。
    pub fn default_spec(self) -> GameSpec {
        match self {
            Archetype::BoardDuel => GameSpec {
                name: "Board Duel".to_string(),
                archetype: self,
                kernel: self.kernel(),
                players: 2,
                board: BoardSpec { width: 3, height: 3 },
                win: WinCondition::Line { length: 3 },
                runtime: TargetRuntime::Native,
                seed_salt: 0,
            },
            Archetype::MergePuzzle => GameSpec {
                name: "Merge Puzzle".to_string(),
                archetype: self,
                kernel: self.kernel(),
                players: 1,
                board: BoardSpec { width: 4, height: 4 },
                win: WinCondition::Tile { target: 2048 },
                runtime: TargetRuntime::Native,
                seed_salt: 0,
            },
            Archetype::CardDuel => GameSpec {
                name: "Card Duel".to_string(),
                archetype: self,
                kernel: self.kernel(),
                players: 2,
                board: BoardSpec { width: 0, height: 0 },
                win: WinCondition::HighestScore { rounds: 5 },
                runtime: TargetRuntime::Native,
                seed_salt: 0,
            },
        }
    }
}

impl fmt::Display for Archetype {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

// ═══════════════════════════════════════════════════════════════════
// 终局条件 / 板面 / 运行时
// ═══════════════════════════════════════════════════════════════════

/// 终局条件（数值全进数据；每个内核只接受自己那一种）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WinCondition {
    /// 连成 `length` 个即胜（占据内核）。`length` 不得大于棋盘短边。
    Line { length: usize },
    /// 棋盘填满且无人连线 ⇒ 和棋（占据内核）。
    Fill,
    /// 合成出 `target` **块**（方块值）即胜（滑动合并内核）。
    ///
    /// 口径说明：判胜用的是**盘面最大方块的值**（`SlideState::best`），
    /// 不是累计得分（`GameState::scores` 装的是累计得分，两者不同刻度）⇒
    /// 变体名与描述都按「块」写，避免文案与实现打架。
    Tile { target: u64 },
    /// 固定 `rounds` 回合后总分最高者胜（抽取抉择内核）。
    HighestScore { rounds: usize },
}

impl WinCondition {
    /// 终局条件的一句话描述（写进规则文本与计划书）。
    pub fn describe(self) -> String {
        match self {
            WinCondition::Line { length } => format!("连成 {length} 个即胜"),
            WinCondition::Fill => "填满棋盘且无人连线为和棋".to_string(),
            WinCondition::Tile { target } => format!("合成出 {target} 的方块即胜"),
            WinCondition::HighestScore { rounds } => format!("{rounds} 回合后总分最高者胜"),
        }
    }
}

/// 板面尺寸。`width * height` 即格子总数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BoardSpec {
    pub width: usize,
    pub height: usize,
}

impl BoardSpec {
    /// 格子总数。
    pub fn area(self) -> usize {
        self.width.saturating_mul(self.height)
    }

    /// 短边长度（连成一线所需格数不得超过它）。
    pub fn short_side(self) -> usize {
        self.width.min(self.height)
    }
}

/// 目标运行时 —— 对应上游 router 的「engine 轴」，在 NeoTrix 里是
/// **生成出来的游戏跑在哪**（不是上游那十个第三方引擎）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TargetRuntime {
    /// NeoTrix 原生：无头环境，接自对弈/RL 训练闭环（默认，最快）。
    Native,
    /// 文本渲染：CLI / 日志 / agent 对局。
    Text,
    /// Web 渲染：浏览器可玩。
    Web,
}

impl TargetRuntime {
    pub fn id(self) -> &'static str {
        match self {
            TargetRuntime::Native => "native",
            TargetRuntime::Text => "text",
            TargetRuntime::Web => "web",
        }
    }

    /// 一句话说明（写进计划书「技术栈」节）。
    pub fn describe(self) -> &'static str {
        match self {
            TargetRuntime::Native => "NeoTrix 原生无头环境（可接入自对弈与 RL 训练）",
            TargetRuntime::Text => "文本渲染（CLI / 日志 / agent 对局）",
            TargetRuntime::Web => "Web 渲染（浏览器可玩）",
        }
    }
}

// ═══════════════════════════════════════════════════════════════════
// 规格
// ═══════════════════════════════════════════════════════════════════

/// 游戏规格 —— 一局游戏的完整、纯数据、可序列化描述。
///
/// 这是生成式游戏的**唯一真源**：计划书、可玩环境、规则文本、档案都从它派生。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameSpec {
    /// 游戏名（写进 `GameMeta.name`）。
    pub name: String,
    /// 原型。
    pub archetype: Archetype,
    /// 规则内核（与 `archetype.kernel()` 必须一致，见 `validate`）。
    pub kernel: Kernel,
    /// 玩家数。
    pub players: usize,
    /// 板面尺寸。
    pub board: BoardSpec,
    /// 终局条件。
    pub win: WinCondition,
    /// 目标运行时。
    pub runtime: TargetRuntime,
    /// 随机盐：与运行种子合成 ⇒ 同盐同种必得同局。
    pub seed_salt: u64,
}

impl GameSpec {
    /// 校验规格自洽性。**生成路径必须先过这道门**（先验后提交）。
    pub fn validate(&self) -> Result<(), GameSpecError> {
        if self.name.trim().is_empty() {
            return Err(GameSpecError::EmptyName);
        }
        if !(1..=4).contains(&self.players) {
            return Err(GameSpecError::PlayerCountOutOfRange(self.players));
        }
        if self.kernel.needs_board() {
            if self.board.area() == 0 {
                return Err(GameSpecError::DegenerateBoard);
            }
            if self.board.area() > 256 {
                return Err(GameSpecError::BoardTooLarge(self.board.area()));
            }
        }
        if self.kernel != self.archetype.kernel() {
            return Err(GameSpecError::KernelArchetypeMismatch {
                archetype: self.archetype,
                expected: self.archetype.kernel(),
                got: self.kernel,
            });
        }
        if !self.kernel.accepts(&self.win) {
            return Err(GameSpecError::WinConditionKernelMismatch {
                kernel: self.kernel,
                got: self.win,
            });
        }
        match self.win {
            WinCondition::Line { length } => {
                if length < 2 {
                    return Err(GameSpecError::InvalidWinParameter("连成长度不得小于 2"));
                }
                if length > self.board.short_side() {
                    return Err(GameSpecError::InvalidWinParameter("连成长度不得大于棋盘短边"));
                }
            }
            WinCondition::Tile { target } => {
                if target < 2 {
                    return Err(GameSpecError::InvalidWinParameter("目标方块值不得小于 2"));
                }
                // 上界：方块值翻倍用 u32 承载，超过 2^31 的目标在实现层不可达
                // （且会让翻倍乘法逼近溢出）⇒ 在**规格层**挡住，不靠运行时运气。
                if target > (1u64 << 31) {
                    return Err(GameSpecError::InvalidWinParameter("目标方块值过大"));
                }
            }
            WinCondition::HighestScore { rounds } => {
                if rounds == 0 {
                    return Err(GameSpecError::InvalidWinParameter("回合数不得为 0"));
                }
            }
            WinCondition::Fill => {}
        }
        Ok(())
    }

    /// 本局要求的回合预算（`NtGameEnv::turn_budget` 的**唯一权威**）。
    ///
    /// 由规格推导而非另存一份 —— `env.rs` 记载过「回合上限双重权威互相矛盾」
    /// 的实测事故（外层安全帽 50 砍掉了星座 4/5 需要的 60/80 回合）。
    /// 这里给出的是**本局自己需要的**回合数，外层安全帽只能更宽松。
    pub fn turn_budget(&self) -> usize {
        match self.kernel {
            Kernel::Placement => self.board.area(),
            Kernel::SlideMerge => self.board.area().saturating_mul(512).max(64),
            Kernel::Draft => match self.win {
                WinCondition::HighestScore { rounds } => rounds.saturating_mul(self.players),
                _ => self.players.saturating_mul(8),
            },
        }
    }

    /// 规则文本（`NtGameEnv::get_game_rules` 的数据来源）。
    pub fn rules_text(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!("{}（{}）\n", self.name, self.archetype.id()));
        s.push_str(&format!("{}\n", self.archetype.describe()));
        s.push_str(&format!("玩家数：{}\n", self.players));
        if self.board.area() > 0 {
            s.push_str(&format!("棋盘：{}x{}\n", self.board.width, self.board.height));
        }
        s.push_str(&format!("终局：{}\n", self.win.describe()));
        s.push_str(&format!("运行时：{}\n", self.runtime.describe()));
        s
    }
}

// ═══════════════════════════════════════════════════════════════════
// 错误
// ═══════════════════════════════════════════════════════════════════

/// 规格错误（校验与合成共用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameSpecError {
    /// 名为空。
    EmptyName,
    /// 玩家数越界（合法区间 1..=4）。
    PlayerCountOutOfRange(usize),
    /// 棋盘退化（面积为 0）。
    DegenerateBoard,
    /// 棋盘过大（面积 > 256）。
    BoardTooLarge(usize),
    /// 内核与原型不一致（规格被手改过）。
    KernelArchetypeMismatch {
        archetype: Archetype,
        expected: Kernel,
        got: Kernel,
    },
    /// 终局条件与内核不匹配。
    WinConditionKernelMismatch { kernel: Kernel, got: WinCondition },
    /// 终局条件参数非法。
    InvalidWinParameter(&'static str),
}

impl fmt::Display for GameSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GameSpecError::EmptyName => write!(f, "游戏名不得为空"),
            GameSpecError::PlayerCountOutOfRange(n) => {
                write!(f, "玩家数 {n} 越界（合法区间 1..=4）")
            }
            GameSpecError::DegenerateBoard => write!(f, "棋盘退化：面积为 0"),
            GameSpecError::BoardTooLarge(n) => write!(f, "棋盘过大：面积 {n}（上限 256）"),
            GameSpecError::KernelArchetypeMismatch {
                archetype,
                expected,
                got,
            } => write!(
                f,
                "原型 {} 要求的内核是 {}，规格写的是 {}",
                archetype.id(),
                expected.id(),
                got.id()
            ),
            GameSpecError::WinConditionKernelMismatch { kernel, got } => {
                write!(f, "内核 {} 不接受终局条件 {:?}", kernel.id(), got)
            }
            GameSpecError::InvalidWinParameter(msg) => write!(f, "终局条件参数非法：{msg}"),
        }
    }
}

impl std::error::Error for GameSpecError {}

// ═══════════════════════════════════════════════════════════════════
// 测试
// ═══════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_specs_are_valid() {
        for a in Archetype::ALL {
            let spec = a.default_spec();
            assert!(spec.validate().is_ok(), "{} 默认规格应自洽", a.id());
        }
    }

    #[test]
    fn kernel_matches_archetype_in_defaults() {
        for a in Archetype::ALL {
            assert_eq!(a.default_spec().kernel, a.kernel());
        }
    }

    #[test]
    fn empty_name_rejected() {
        let mut spec = Archetype::BoardDuel.default_spec();
        spec.name = "   ".to_string();
        assert_eq!(spec.validate(), Err(GameSpecError::EmptyName));
    }

    #[test]
    fn player_count_bounds_enforced() {
        let mut spec = Archetype::BoardDuel.default_spec();
        spec.players = 5;
        assert_eq!(
            spec.validate(),
            Err(GameSpecError::PlayerCountOutOfRange(5))
        );
        spec.players = 0;
        assert!(spec.validate().is_err());
    }

    #[test]
    fn degenerate_and_oversized_board_rejected() {
        let mut spec = Archetype::BoardDuel.default_spec();
        spec.board = BoardSpec { width: 0, height: 5 };
        assert_eq!(spec.validate(), Err(GameSpecError::DegenerateBoard));
        spec.board = BoardSpec { width: 32, height: 32 };
        assert_eq!(spec.validate(), Err(GameSpecError::BoardTooLarge(1024)));
    }

    #[test]
    fn win_condition_must_match_kernel() {
        let mut spec = Archetype::BoardDuel.default_spec();
        spec.win = WinCondition::Tile { target: 2048 };
        assert!(matches!(
            spec.validate(),
            Err(GameSpecError::WinConditionKernelMismatch { .. })
        ));
    }

    #[test]
    fn kernel_archetype_mismatch_detected() {
        let mut spec = Archetype::BoardDuel.default_spec();
        spec.kernel = Kernel::Draft;
        assert!(matches!(
            spec.validate(),
            Err(GameSpecError::KernelArchetypeMismatch { .. })
        ));
    }

    #[test]
    fn line_length_cannot_exceed_short_side() {
        let mut spec = Archetype::BoardDuel.default_spec();
        spec.win = WinCondition::Line { length: 4 };
        assert!(matches!(
            spec.validate(),
            Err(GameSpecError::InvalidWinParameter(_))
        ));
        spec.board = BoardSpec { width: 4, height: 4 };
        assert!(spec.validate().is_ok());
    }

    #[test]
    fn zero_rounds_and_low_target_rejected() {
        let mut spec = Archetype::CardDuel.default_spec();
        spec.win = WinCondition::HighestScore { rounds: 0 };
        assert!(spec.validate().is_err());
        let mut spec2 = Archetype::MergePuzzle.default_spec();
        spec2.win = WinCondition::Tile { target: 1 };
        assert!(spec2.validate().is_err());
    }

    #[test]
    fn turn_budget_is_derived_not_stored() {
        let spec = Archetype::BoardDuel.default_spec();
        assert_eq!(spec.turn_budget(), 9);
        let card = Archetype::CardDuel.default_spec();
        assert_eq!(card.turn_budget(), 10);
        let merge = Archetype::MergePuzzle.default_spec();
        assert_eq!(merge.turn_budget(), 4 * 4 * 512);
    }

    #[test]
    fn spec_roundtrips_through_json() {
        let spec = Archetype::CardDuel.default_spec();
        let s = serde_json::to_string(&spec).expect("序列化");
        let back: GameSpec = serde_json::from_str(&s).expect("反序列化");
        assert_eq!(spec, back);
    }

    #[test]
    fn rules_text_mentions_players_and_win() {
        let spec = Archetype::BoardDuel.default_spec();
        let text = spec.rules_text();
        assert!(text.contains("玩家数：2"), "text={text}");
        assert!(text.contains("连成 3 个即胜"), "text={text}");
    }
}
