//! 游戏职责位 —— 8 个职责位与真实模块的对应关系。
//!
//! 来源：`gamedev-skills/awesome-gamedev-agent-skills`（Apache-2.0）的
//! `skills/disciplines/`、`skills/web-engines/`、`skills/workflows/` 三组技能；
//! 「玩法策划」位由 `level-design`（节奏曲线、先教会再考）+ `prototype-fast`
//! （留 / 杀判据）+ `puzzle`（板面即真源）合成。逐条引文见
//! `docs/architecture/absorption/ABSORPTION-GAME-DISCIPLINES-2026-10-27.md`。
//!
//! ## 为什么是「契约」而不是「文档表」
//!
//! 张表会漂，契约会红。每个职责位带四样东西：
//!
//! - `anchors`：本仓真实落点（测试逐条检查路径存在，写错就红）；
//! - `deliverables`：本局产物里能看到的交付物；
//! - `acceptance`：可判定的验收口径；
//! - `status`：`Live`（本仓已实现）或 `Adapter`（契约在位、第二实现未接）。
//!
//! 计划书与 MCP 回执都会列出这 8 条 ⇒ 「架构里写了」与「产物里有」是同一件事。
//! 只存在于文档里的职责位会被 [`DisciplinePlan::for_spec`] 的覆盖测试判红。

use serde::{Deserialize, Serialize};

use super::nt_generator::nt_brief::Workflow;
use super::nt_generator::nt_spec::{Archetype, GameSpec, Kernel, TargetRuntime, WinCondition};

/// 职责位现状。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisciplineStatus {
    /// 本仓已实现，产物里能看到交付物。
    Live,
    /// 契约在位、第一实现可用，但第二实现（换渲染器 / 换引擎）未接。
    Adapter,
}

impl DisciplineStatus {
    pub fn id(self) -> &'static str {
        match self {
            DisciplineStatus::Live => "live",
            DisciplineStatus::Adapter => "adapter",
        }
    }
}

/// 一个职责位的静态契约（与具体规格无关的部分）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisciplineSpec {
    /// 稳定 id（写进计划书与回执）。
    pub id: &'static str,
    /// 中文名。
    pub title: &'static str,
    /// 这个位负责什么（一句话）。
    pub duty: &'static str,
    /// 本仓真实落点，相对 `nt_game/`。
    pub anchors: &'static [&'static str],
    /// 交付物（产物里能看到的）。
    pub deliverables: &'static [&'static str],
    /// 可判定的验收口径。
    pub acceptance: &'static str,
    /// 现状。
    pub status: DisciplineStatus,
}

/// 8 个职责位的唯一真源。
///
/// 顺序即计划书里的展示顺序。增删必须同步：
/// ① 本数组；② 计划书测试（数量与锚点）；③ 吸收文档的落点表。
pub const DISCIPLINES: [DisciplineSpec; 8] = [
    DisciplineSpec {
        id: "design_theory",
        title: "玩法策划",
        duty: "核心循环、难度阶梯、奖励钩子、再来一局的理由",
        anchors: &[
            "play/adaptive.rs",
            "nt_generator/nt_plan.rs",
            "framework.rs",
        ],
        deliverables: &[
            "计划书里的设计契约（循环 / 一局时长 / 难度阶梯 / 奖励钩子 / 再来一局）",
            "一次只调一个旋钮的调参清单",
        ],
        acceptance:
            "计划书第 5 节含难度阶梯、奖励钩子、再来一局理由；同 spec 同 workflow 逐字节相同",
        status: DisciplineStatus::Live,
    },
    DisciplineSpec {
        id: "engine",
        title: "底层程序",
        duty: "规则转移、确定性随机、碰撞与物理、渲染地基",
        anchors: &[
            "nt_generator/nt_web_engine.js",
            "env.rs",
            "render/physics.rs",
            "ecs/",
        ],
        deliverables: &[
            "三种规则内核（占据 / 滑动合并 / 抽取抉择）",
            "确定性 RNG 与状态 JSON 往返",
        ],
        acceptance: "跨运行时门逐手一致；同种子同局；非法动作不改变状态",
        status: DisciplineStatus::Live,
    },
    DisciplineSpec {
        id: "developer",
        title: "主程",
        duty: "把规格合成为可玩环境、守住纯度门、控制内存与性能",
        anchors: &[
            "nt_generator/nt_synth.rs",
            "nt_generator/nt_spec.rs",
            "nt_generator/nt_lab.rs",
            "play/buffer.rs",
        ],
        deliverables: &[
            "SpecGame（实现 NtGameEnv）",
            "纯度门报告",
            "冻结评测集上的进程内进化报告",
        ],
        acceptance: "纯度门全绿；非法动作不改变状态；轨迹缓冲有上限",
        status: DisciplineStatus::Live,
    },
    DisciplineSpec {
        id: "ui_design",
        title: "UI 美术",
        duty: "HUD、血条 / 分数 / 进度、手牌、图标、弹窗的信息层级",
        anchors: &["render/ui.rs", "nt_generator/nt_web_template.html"],
        deliverables: &[
            "唯一批准的视觉目标（资产清单里恰好一条 approved）",
            "风格公式（颜色 / 明度 / 边缘 / 动效）",
            "Web HUD（回合、比分或最高块、进度）",
        ],
        acceptance: "三种内核的 Web 产物都有 HUD；资产清单恰好一个 approved 目标",
        status: DisciplineStatus::Live,
    },
    DisciplineSpec {
        id: "ui_ux",
        title: "交互调优",
        duty: "键鼠 / 手柄 / 触控映射、焦点导航、菜单与暂停、多端适配",
        anchors: &[
            "render/input.rs",
            "render/ui.rs",
            "nt_generator/nt_web_template.html",
        ],
        deliverables: &[
            "动作映射（动作名而非裸键）",
            "键盘 / 手柄 / 触控三条输入路径",
            "暂停与结算的屏幕栈",
        ],
        acceptance: "三种内核都能只用键盘完成一次合法动作；手柄与触控映射到同一动作集",
        status: DisciplineStatus::Live,
    },
    DisciplineSpec {
        id: "web_ui",
        title: "Web 渲染位",
        duty: "浏览器表现层：暂停页、结算面板、触控按钮；渲染器与规则解耦",
        anchors: &[
            "nt_generator/nt_web_template.html",
            "nt_generator/nt_web_engine.js",
            "nt_generator/nt_web.rs",
        ],
        deliverables: &[
            "DOM 渲染器（当前实现）",
            "只读 game.state() 的渲染器契约（three.js / WebGL 可替换位）",
        ],
        acceptance: "结算面板显示终局与重开；渲染器不复制规则，只消费 state()",
        status: DisciplineStatus::Adapter,
    },
    DisciplineSpec {
        id: "game_feel",
        title: "手感",
        duty: "分层反馈：动作冲击、震屏、音高、减动效开关",
        anchors: &[
            "nt_generator/nt_web_template.html",
            "world/particles/",
            "world/audio/",
        ],
        deliverables: &[
            "动作被接受才有脉冲 / 震屏 / 音高",
            "奖励阶梯音高（新最高块或连子数）",
            "prefers-reduced-motion 下关闭动画",
        ],
        acceptance: "被拒绝的动作只有文字原因，没有声光反馈；减动效模式不播动画",
        status: DisciplineStatus::Live,
    },
    DisciplineSpec {
        id: "assets_deploy",
        title: "素材与部署",
        duty: "资产清单、确定性打包、单文件产物与哈希回执",
        anchors: &[
            "nt_generator/nt_plan.rs",
            "nt_generator/nt_web.rs",
            "persistence/",
        ],
        deliverables: &[
            "逐条资产登记（尺寸 / 轴心 / 碰撞 / 出处 / 许可 / 状态）",
            "自包含 HTML（无外链、离线可开）",
            "sha256 回执",
        ],
        acceptance: "同 spec + seed 的产物哈希相同；产物无外部请求",
        status: DisciplineStatus::Live,
    },
];

/// 全部职责位（顺序稳定）。
pub fn catalog() -> &'static [DisciplineSpec] {
    &DISCIPLINES
}

/// 难度阶梯的一级。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DifficultyStep {
    /// 这一级的名字。
    pub label: String,
    /// 相对上一级改了什么（一次只改一个旋钮）。
    pub change: String,
    /// 这一级的验收口径。
    pub target: String,
}

/// 设计契约 —— 玩法策划位的交付物，由规格确定性推导。
///
/// 数值不是凭空写的：一局时长由板面 / 回合预算推导，奖励阶梯由终局目标
/// 推导，调参旋钮就是 `GameSpec` 的字段名。改规则必须先改规格，再重生成
/// 夹具（`fixtures/web_parity.json`），这是本仓的既有纪律。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignContract {
    /// 核心循环（一句话）。
    pub core_loop: String,
    /// 一局时长目标。
    pub session_target: String,
    /// 难度阶梯。
    pub difficulty: Vec<DifficultyStep>,
    /// 奖励钩子（与 Web 产物的声光反馈一一对应）。
    pub reward_hooks: Vec<String>,
    /// 为什么愿意再来一局。
    pub one_more_run: String,
    /// 可调旋钮（一次只调一个）。
    pub tuning_knobs: Vec<String>,
}

impl DesignContract {
    /// 由规格 + 工作流推导设计契约。
    pub fn for_spec(spec: &GameSpec, workflow: Workflow) -> Self {
        let session_target = match workflow {
            Workflow::Training => format!(
                "训练环境：{} 手/局的确定性回合预算（不按分钟计）",
                spec.turn_budget()
            ),
            _ => match spec.archetype {
                Archetype::BoardDuel => format!(
                    "1-3 分钟一局（{} 格，最多 {} 手）",
                    spec.board.area(),
                    spec.turn_budget()
                ),
                Archetype::MergePuzzle => {
                    format!("3-6 分钟一局（{}）", spec.win.describe())
                }
                Archetype::CardDuel => {
                    format!("2-4 分钟一局（{}）", spec.win.describe())
                }
            },
        };

        let (core_loop, difficulty, reward_hooks, one_more_run, tuning_knobs) = match spec.kernel {
            Kernel::Placement => (
                "选一个空位落子 → 判定连线 → 换手".to_string(),
                vec![
                    DifficultyStep {
                        label: "当前规格".to_string(),
                        change: format!(
                            "{}x{} 棋盘，{}；先让玩家在 3 手里看懂规则",
                            spec.board.width,
                            spec.board.height,
                            spec.win.describe()
                        ),
                        target: "新玩家第一手不需要解释，第二手开始有威胁感".to_string(),
                    },
                    DifficultyStep {
                        label: "扩一格".to_string(),
                        change: format!(
                            "棋盘每边 +1（{}x{}），胜线 +1；只动这两个旋钮",
                            spec.board.width + 1,
                            spec.board.height + 1
                        ),
                        target: "同样的核心动作，决策空间变大而规则不变".to_string(),
                    },
                    DifficultyStep {
                        label: "对手升级".to_string(),
                        change: "对手从随机落子换成堵截策略（`ai/behavior_tree.rs`）".to_string(),
                        target: "玩家开始需要做两步计划，而不是只看眼前".to_string(),
                    },
                ],
                vec![
                    "落子被接受：棋盘脉冲 + 音高随「最大连子数」上行".to_string(),
                    "连成 2 子：音高明显升一档（威胁提示）".to_string(),
                    "终局：胜利三音上行，和棋低音收束".to_string(),
                ],
                "输在最后一手 → 同种子重开，换一条落子路线".to_string(),
                vec![
                    "board.width / board.height".to_string(),
                    "win.length".to_string(),
                    "players".to_string(),
                ],
            ),
            Kernel::SlideMerge => {
                let target = match spec.win {
                    WinCondition::Tile { target } => target,
                    _ => 2048,
                };
                let mut ladder: Vec<u64> = Vec::new();
                let mut value = 2u64;
                while value <= target {
                    ladder.push(value);
                    value = value.saturating_mul(2);
                }
                let keep = ladder.len().saturating_sub(6);
                ladder.drain(..keep);
                let ladder_text = ladder
                    .iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<String>>()
                    .join(" / ");
                (
                    "选一个方向滑动 → 合并同类 → 结算得分 → 撒入新块".to_string(),
                    vec![
                        DifficultyStep {
                            label: "当前规格".to_string(),
                            change: format!(
                                "{}x{} 棋盘，目标块 {}",
                                spec.board.width, spec.board.height, target
                            ),
                            target: "玩家在一局内至少见到一次「差一步就成」".to_string(),
                        },
                        DifficultyStep {
                            label: "目标翻倍".to_string(),
                            change: format!(
                                "目标块 {} → {}，棋盘不动",
                                target,
                                target.saturating_mul(2)
                            ),
                            target: "核心动作不变，追求线变长".to_string(),
                        },
                        DifficultyStep {
                            label: "换撒块序列".to_string(),
                            change: "seed_salt +1（撒块顺序变体），棋盘与目标不动".to_string(),
                            target: "同一条策略要重新适应，而不是背答案".to_string(),
                        },
                    ],
                    vec![
                        format!("新最高块每上一个阶梯音高上行：{ladder_text}"),
                        "每次成功合并：得分立即结算 + 棋盘闪一下".to_string(),
                        "达成目标：三音上行；无路可走：低音收束".to_string(),
                    ],
                    "差一步到目标 → 同种子重开，试另一个方向".to_string(),
                    vec![
                        "board.width / board.height".to_string(),
                        "win.target".to_string(),
                        "seed_salt".to_string(),
                    ],
                )
            }
            Kernel::Draft => (
                "看自己的手牌 → 选一张计分 → 弃牌 → 轮次推进 → 比总分".to_string(),
                vec![
                    DifficultyStep {
                        label: "当前规格".to_string(),
                        change: format!(
                            "{} 回合 × {} 人，{}",
                            match spec.win {
                                WinCondition::HighestScore { rounds } => rounds,
                                _ => 5,
                            },
                            spec.players,
                            spec.win.describe()
                        ),
                        target: "每一张牌的选择都能立刻看到分数变化".to_string(),
                    },
                    DifficultyStep {
                        label: "加两个回合".to_string(),
                        change: "回合数 +2；牌值与人数不动".to_string(),
                        target: "追分窗口变长，落后不等于结束".to_string(),
                    },
                    DifficultyStep {
                        label: "拉大牌差".to_string(),
                        change: "牌值阶梯上限提高一档；回合数不动".to_string(),
                        target: "高风险高回报的抉择开始出现".to_string(),
                    },
                ],
                vec![
                    "选牌被接受：本轮得分立即高亮 + 音高随牌值变化".to_string(),
                    "领先 / 落后：HUD 用前景色与危险色区分".to_string(),
                    "终局：胜者三音上行".to_string(),
                ],
                "总分差一点 → 同种子重开，换一张关键牌".to_string(),
                vec![
                    "win.rounds".to_string(),
                    "players".to_string(),
                    "seed_salt".to_string(),
                ],
            ),
        };

        Self {
            core_loop,
            session_target,
            difficulty,
            reward_hooks,
            one_more_run,
            tuning_knobs,
        }
    }

    /// 计划书里的设计契约段（逐行可读）。
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("- 核心循环：{}\n", self.core_loop));
        out.push_str(&format!("- 一局时长：{}\n", self.session_target));
        out.push_str("- 难度阶梯（一次只改一个旋钮）：\n");
        for (i, step) in self.difficulty.iter().enumerate() {
            out.push_str(&format!(
                "  {}. {}：{}（验收：{}）\n",
                i + 1,
                step.label,
                step.change,
                step.target
            ));
        }
        out.push_str("- 奖励钩子：\n");
        for hook in &self.reward_hooks {
            out.push_str(&format!("  - {hook}\n"));
        }
        out.push_str(&format!("- 再来一局：{}\n", self.one_more_run));
        out.push_str(&format!("- 可调旋钮：{}\n", self.tuning_knobs.join(" / ")));
        out
    }
}

/// 一个职责位在**本局**里的具体分工。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisciplineAssignment {
    /// 静态契约 id。
    pub id: String,
    /// 中文名。
    pub title: String,
    /// 现状。
    pub status: DisciplineStatus,
    /// 本局具体做什么（依规格与工作流派生）。
    pub scope: String,
    /// 本仓落点（`nt_game/` 相对路径）。
    pub anchors: Vec<String>,
    /// 验收口径。
    pub acceptance: String,
}

/// 8 个职责位的本局分工。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisciplinePlan {
    /// 与 [`DISCIPLINES`] 同序、同数量。
    pub assignments: Vec<DisciplineAssignment>,
}

impl DisciplinePlan {
    /// 依规格 + 工作流 + 设计契约生成本局分工。
    pub fn for_spec(spec: &GameSpec, workflow: Workflow, design: &DesignContract) -> Self {
        let assignments = DISCIPLINES
            .iter()
            .map(|d| DisciplineAssignment {
                id: d.id.to_string(),
                title: d.title.to_string(),
                status: d.status,
                scope: scope_for(d.id, spec, workflow, design),
                anchors: d.anchors.iter().map(|p| (*p).to_string()).collect(),
                acceptance: d.acceptance.to_string(),
            })
            .collect();
        Self { assignments }
    }

    /// 按 id 取一条（计划书与测试共用）。
    pub fn get(&self, id: &str) -> Option<&DisciplineAssignment> {
        self.assignments.iter().find(|a| a.id == id)
    }

    /// 计划书里的分工段。
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        for a in &self.assignments {
            let anchors = a
                .anchors
                .iter()
                .map(|p| format!("`nt_game/{p}`"))
                .collect::<Vec<String>>()
                .join("、");
            out.push_str(&format!(
                "- `{}` {}（{}）：{}\n  - 落点：{}\n  - 验收：{}\n",
                a.id,
                a.title,
                a.status.id(),
                a.scope,
                anchors,
                a.acceptance
            ));
        }
        out
    }
}

/// 本局分工文案。
///
/// 每个分支都必须说清「这一局里具体做什么」，不写套话：
/// 训练工作流与发布工作流的分工不同，Web 与原生也不同。
fn scope_for(id: &str, spec: &GameSpec, workflow: Workflow, design: &DesignContract) -> String {
    let web = matches!(spec.runtime, TargetRuntime::Web);
    match id {
        "design_theory" => format!(
            "核心循环「{}」；一局 {}；{} 级难度阶梯；{} 条奖励钩子；{}",
            design.core_loop,
            design.session_target,
            design.difficulty.len(),
            design.reward_hooks.len(),
            if workflow == Workflow::Training {
                "训练档不引入成长系统，只保证回合预算可复现".to_string()
            } else {
                format!("再来一局：{}", design.one_more_run)
            }
        ),
        "engine" => format!(
            "{} 内核；{}；同种子同局",
            spec.kernel.id(),
            if web {
                "浏览器规则镜像 `nt_generator/nt_web_engine.js` 与 Rust 逐手对账"
            } else {
                "原生 `env.rs` + `SpecGame`，无浏览器依赖"
            }
        ),
        "developer" => format!(
            "规格先验后提交（{} 项校验）；合成后过纯度门；回合预算 {} 手",
            "validate",
            spec.turn_budget()
        ),
        "ui_design" => format!(
            "{}；HUD 显示{}",
            "唯一批准视觉目标 + 风格公式逐字节复用",
            match spec.kernel {
                Kernel::Placement => "回合、当前玩家、棋盘",
                Kernel::SlideMerge => "得分、最高块、目标进度",
                Kernel::Draft => "回合数、双方总分、手牌",
            }
        ),
        "ui_ux" => format!(
            "{}；键盘{}；手柄方向键 / 触控按钮映射到同一动作集",
            "暂停与结算走屏幕栈（覆盖而非替换）",
            match spec.kernel {
                Kernel::Placement => "数字键选格",
                Kernel::SlideMerge => "方向键滑动",
                Kernel::Draft => "数字键选牌",
            }
        ),
        "web_ui" => format!(
            "{}；渲染器只读 state()；three.js / WebGL 适配位保留（当前 DOM 实现）",
            if web {
                "本局目标运行时 = web：暂停页、结算面板、触控按钮全部启用"
            } else {
                "本局目标运行时不是 web，但 export=web 时同一套渲染器直接可用"
            }
        ),
        "game_feel" => format!(
            "{}；奖励钩子音高：{} 档",
            if workflow == Workflow::Training {
                "训练档关闭声光（避免训练回路的非确定性副作用）"
            } else {
                "动作被接受才给脉冲 / 震屏 / 音高；被拒绝只给文字"
            },
            design.reward_hooks.len()
        ),
        "assets_deploy" => format!(
            "资产清单逐条登记（恰好一个批准目标）；{}；sha256 回执",
            if web {
                "自包含 HTML（无外链、离线可开）"
            } else {
                "原生产物 + 需要时导出同一份自包含 HTML"
            }
        ),
        _ => "未登记职责位（应被覆盖测试拦住）".to_string(),
    }
}

// ═══════════════════════════════════════════════════════════════════
// 测试
// ═══════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_mind::nt_game::nt_generator::Archetype;
    use std::path::PathBuf;

    fn nt_game_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/l5_cognition/nt_mind/nt_game")
    }

    #[test]
    fn catalog_has_exactly_eight_disciplines() {
        assert_eq!(catalog().len(), 8, "职责位数量是契约的一部分");
        let mut ids: Vec<&str> = catalog().iter().map(|d| d.id).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "职责位 id 重复会让覆盖测试永远绿");
    }

    #[test]
    fn every_anchor_exists_on_disk() {
        let root = nt_game_dir();
        for d in catalog() {
            assert!(
                !d.anchors.is_empty(),
                "{} 没有落点 ⇒ 文档表而不是契约",
                d.id
            );
            for anchor in d.anchors {
                let path = root.join(anchor);
                assert!(
                    path.exists(),
                    "{} 的落点不存在：nt_game/{}（写错路径或删了模块）",
                    d.id,
                    anchor
                );
            }
        }
    }

    #[test]
    fn every_discipline_declares_deliverable_and_acceptance() {
        for d in catalog() {
            assert!(!d.title.is_empty(), "{} 缺中文名", d.id);
            assert!(!d.duty.is_empty(), "{} 缺职责描述", d.id);
            assert!(!d.deliverables.is_empty(), "{} 没有交付物", d.id);
            assert!(!d.acceptance.is_empty(), "{} 没有验收口径", d.id);
        }
    }

    #[test]
    fn assignments_cover_catalog_for_every_archetype() {
        for archetype in Archetype::ALL {
            let spec = archetype.default_spec();
            for workflow in [
                Workflow::Prototype,
                Workflow::Jam,
                Workflow::Production,
                Workflow::Training,
            ] {
                let design = DesignContract::for_spec(&spec, workflow);
                let plan = DisciplinePlan::for_spec(&spec, workflow, &design);
                assert_eq!(
                    plan.assignments.len(),
                    catalog().len(),
                    "{:?} / {:?} 分工条数与职责位数量不一致",
                    archetype,
                    workflow
                );
                for (a, d) in plan.assignments.iter().zip(catalog().iter()) {
                    assert_eq!(a.id, d.id, "分工必须保持职责位顺序");
                    assert!(!a.scope.is_empty(), "{} 的本局分工为空", a.id);
                    assert!(!a.anchors.is_empty(), "{} 的本局落点为空", a.id);
                }
            }
        }
    }

    #[test]
    fn design_contract_is_deterministic() {
        let spec = Archetype::MergePuzzle.default_spec();
        let a = DesignContract::for_spec(&spec, Workflow::Production);
        let b = DesignContract::for_spec(&spec, Workflow::Production);
        assert_eq!(a, b, "设计契约必须确定性（写进计划书，计划书要可复现）");
    }

    #[test]
    fn design_contract_adapts_to_workflow_and_archetype() {
        let spec = Archetype::MergePuzzle.default_spec();
        let production = DesignContract::for_spec(&spec, Workflow::Production);
        let training = DesignContract::for_spec(&spec, Workflow::Training);
        assert_ne!(production.session_target, training.session_target);
        assert!(training.session_target.contains("回合预算"));

        let board =
            DesignContract::for_spec(&Archetype::BoardDuel.default_spec(), Workflow::Production);
        assert_ne!(production.core_loop, board.core_loop);
        assert!(board.difficulty.iter().any(|s| s.change.contains("胜线")));
    }

    #[test]
    fn web_renderer_role_is_adapter_not_a_false_claim() {
        let web_ui = catalog()
            .iter()
            .find(|d| d.id == "web_ui")
            .expect("web_ui 必须在目录里");
        assert_eq!(
            web_ui.status,
            DisciplineStatus::Adapter,
            "three.js / WebGL 适配器未接之前不许标 Live"
        );
        assert!(
            web_ui.deliverables.iter().any(|d| d.contains("DOM")),
            "必须说清当前实现是 DOM"
        );
    }

    #[test]
    fn plan_markdown_lists_all_eight_roles() {
        let spec = Archetype::CardDuel.default_spec();
        let design = DesignContract::for_spec(&spec, Workflow::Production);
        let plan = DisciplinePlan::for_spec(&spec, Workflow::Production, &design);
        let md = plan.to_markdown();
        for d in catalog() {
            assert!(md.contains(d.title), "计划书缺职责位：{}", d.title);
            assert!(md.contains(d.acceptance), "计划书缺验收：{}", d.id);
        }
        assert!(md.contains("nt_game/nt_generator/nt_web_template.html"));
    }
}
