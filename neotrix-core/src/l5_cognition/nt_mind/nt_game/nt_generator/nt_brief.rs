//! 路由（`GameRouter`）—— 把一段自然语言请求**解析**成一份可执行的游戏规格。
//!
//! ## 熔炼来源
//!
//! 上游 `gamedev-skills/awesome-gamedev-agent-skills`（Apache-2.0）的 `router/SKILL.md`：
//!
//! | 上游路由算法 | 此处对应 |
//! |---|---|
//! | ① 检测引擎（项目指纹 → **恰好一个**，首个命中即停） | 检测**目标运行时**（文件信号优先于文本信号） |
//! | ② 分类任务（discipline + 至多一个 genre + workflow） | 分类为**能力束**（可叠加）+ **原型**（至多一个）+ **工作流** |
//! | ③ 解析最小集 | `RouteOutcome` 给出规格 + 能力束 + 工作流 |
//! | ⑤ 组合序：引擎 → 概念 → 类型 → 流程 | 内核 → 能力 → 原型默认 → 工作流深度 |
//! | ⑥ 兜底：引擎未知就问一次 / 默认并**明说缺口** / 绝不编造 | 落到 `BoardDuel` 默认原型并把缺口写进 `notes` |
//!
//! ## 两处刻意改动（与上游不同，理由随代码）
//!
//! 1. **能力束指向仓内真实模块**：上游的 discipline 是「技能文档」，
//!    NeoTrix 没有等价的技能文档层 ⇒ 能力束改为**点名 `nt_game` 下真实存在的模块**
//!    （`Capability::module_path` 有单测钉住路径存在性），这样「计划书说要接哪些能力」
//!    是可核对的，不是散文。
//! 2. **英文短触发词按词边界匹配**：上游用关键词表；NeoTrix 侧若用裸子串，
//!    `ai` 会命中 `detail`/`main` ⇒ 分类被污染。故 ASCII 触发词按词边界匹配，
//!    中文触发词按子串匹配（中文无词边界）。

use std::fmt;

use serde::{Deserialize, Serialize};

use super::nt_spec::{Archetype, BoardSpec, GameSpec, TargetRuntime, WinCondition};

// ═══════════════════════════════════════════════════════════════════
// 能力（Capability）—— 计划书点名的既有 nt_game 模块
// ═══════════════════════════════════════════════════════════════════

/// 一项既有能力。**每一项都指向 `nt_game` 下真实存在的模块**
/// （路径正确性由单测 `capability_module_paths_exist` 钉住）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Capability {
    /// 实体组件系统 —— `nt_game/ecs/`。
    Ecs,
    /// 渲染与场景 —— `nt_game/render/`。
    Render,
    /// 界面与 HUD —— `nt_game/render/ui.rs`。
    Ui,
    /// 对手策略（行为树 / 效用 AI）—— `nt_game/ai/`。
    Ai,
    /// 战斗与装备 —— `nt_game/world/combat/`。
    Combat,
    /// 任务与战利品 —— `nt_game/world/quest/`。
    Quest,
    /// NPC 与对话 —— `nt_game/world/npc/`。
    Npc,
    /// 音频 —— `nt_game/world/audio/`。
    Audio,
    /// 粒子特效 —— `nt_game/world/particles/`。
    Particles,
    /// 天气 —— `nt_game/world/weather.rs`。
    Weather,
    /// 时间与季节 —— `nt_game/world/time_system.rs`。
    TimeSystem,
    /// 程序化生成 —— `nt_game/world/generation.rs`。
    Procedural,
    /// 小地图 —— `nt_game/world/minimap/`。
    Minimap,
    /// 通知提示 —— `nt_game/world/notification/`。
    Notification,
    /// 存档与回放 —— `nt_game/persistence/`。
    Persistence,
    /// 角色成长（属性 / 技能树 / 背包）—— `nt_game/rpg/`。
    Rpg,
}

impl Capability {
    /// 该能力在 `nt_game` 下的真实相对路径（供计划书与人工核对）。
    pub fn module_path(self) -> &'static str {
        match self {
            Capability::Ecs => "ecs/",
            Capability::Render => "render/",
            Capability::Ui => "render/ui.rs",
            Capability::Ai => "ai/",
            Capability::Combat => "world/combat/",
            Capability::Quest => "world/quest/",
            Capability::Npc => "world/npc/",
            Capability::Audio => "world/audio/",
            Capability::Particles => "world/particles/",
            Capability::Weather => "world/weather.rs",
            Capability::TimeSystem => "world/time_system.rs",
            Capability::Procedural => "world/generation.rs",
            Capability::Minimap => "world/minimap/",
            Capability::Notification => "world/notification/",
            Capability::Persistence => "persistence/",
            Capability::Rpg => "rpg/",
        }
    }

    /// 能力名（写进计划书「技术栈」节）。
    pub fn id(self) -> &'static str {
        match self {
            Capability::Ecs => "ecs",
            Capability::Render => "render",
            Capability::Ui => "ui",
            Capability::Ai => "ai",
            Capability::Combat => "combat",
            Capability::Quest => "quest",
            Capability::Npc => "npc",
            Capability::Audio => "audio",
            Capability::Particles => "particles",
            Capability::Weather => "weather",
            Capability::TimeSystem => "time_system",
            Capability::Procedural => "procedural",
            Capability::Minimap => "minimap",
            Capability::Notification => "notification",
            Capability::Persistence => "persistence",
            Capability::Rpg => "rpg",
        }
    }
}

impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// 能力束：**必接** + **可选**。
///
/// 上游 discipline 是「可叠加」概念，此处同理：能力束可叠加，但原型有且只有一个。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityBundle {
    /// 必须接上的能力。
    pub required: Vec<Capability>,
    /// 命中请求词的可选能力。
    pub optional: Vec<Capability>,
}

impl CapabilityBundle {
    /// 全部能力（必接在前）。
    pub fn all(&self) -> Vec<Capability> {
        let mut v = self.required.clone();
        v.extend(self.optional.iter().copied());
        v.dedup();
        v
    }
}

// ═══════════════════════════════════════════════════════════════════
// 工作流（Workflow）—— 上游 4 个 workflow 的对应物
// ═══════════════════════════════════════════════════════════════════

/// 工作流决定**计划书深度**与**止损纪律**。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Workflow {
    /// 原型：一次性、硬时间盒、先定「留 / 杀」判据（上游 `prototype-fast`）。
    Prototype,
    /// 比赛：限时 + 提交清单（上游 `game-jam`）。
    Jam,
    /// 正式：完整规格与里程碑（上游 `steam-publish`/`itch-publish` 的上游形态）。
    Production,
    /// 训练：目标是被自对弈 / RL 消费（NeoTrix 特有；`nt_game/play/` 那一族）。
    Training,
}

impl Workflow {
    pub fn id(self) -> &'static str {
        match self {
            Workflow::Prototype => "prototype",
            Workflow::Jam => "jam",
            Workflow::Production => "production",
            Workflow::Training => "training",
        }
    }

    /// 计划书里程碑的写法（工作流 ⇒ 计划形态）。
    pub fn milestone_shape(self) -> &'static str {
        match self {
            Workflow::Prototype => "单次冲刺：限时 60 分钟，只做核心动作可玩 + 判据可观测",
            Workflow::Jam => "限时冲刺：可玩切片 → 打包 → 提交清单",
            Workflow::Production => "分阶段：灰盒 → 规则 → 表现 → 打磨 → 发布",
            Workflow::Training => "接线：可复现环境 → 自对弈 → 优势估计 → 指标面板",
        }
    }
}

impl fmt::Display for Workflow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

// ═══════════════════════════════════════════════════════════════════
// 指纹与路由结果
// ═══════════════════════════════════════════════════════════════════

/// 宿主指纹 —— 上游的「项目指纹」在 NeoTrix 侧是
/// **请求文本 + 项目文件清单**（文件信号比文本信号可信）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostFingerprint {
    /// 请求原文。
    pub request: String,
    /// 项目文件清单（文件名即可，不需路径）。
    pub project_files: Vec<String>,
}

impl HostFingerprint {
    /// 只用请求文本构造指纹。
    pub fn new(request: impl Into<String>) -> Self {
        Self {
            request: request.into(),
            project_files: Vec::new(),
        }
    }

    /// 追加项目文件（链式）。
    pub fn with_files<I, S>(mut self, files: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.project_files
            .extend(files.into_iter().map(Into::into));
        self
    }
}

/// 路由结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RouteOutcome {
    /// 生成的规格。
    pub spec: GameSpec,
    /// 能力束。
    pub bundle: CapabilityBundle,
    /// 工作流。
    pub workflow: Workflow,
    /// 目标运行时。
    pub runtime: TargetRuntime,
    /// 触发证据（为什么选了这个原型 / 运行时）—— 上游「announce what you load and why」。
    pub evidence: Vec<String>,
    /// 缺口与降级说明（上游 §6「state the gap plainly」）。
    pub notes: Vec<String>,
}

// ═══════════════════════════════════════════════════════════════════
// 触发词表
// ═══════════════════════════════════════════════════════════════════

/// 原型触发词（ASCII 按词边界匹配，中文按子串匹配）。
const ARCHETYPE_TRIGGERS: &[(Archetype, &[&str])] = &[
    (
        Archetype::MergePuzzle,
        &[
            "2048", "merge", "合并", "滑动", "slide", "消除", "puzzle", "解谜", "number merge",
        ],
    ),
    (
        Archetype::CardDuel,
        &[
            "card",
            "deck",
            "卡牌",
            "纸牌",
            "扑克",
            "抽牌",
            "draft",
            "rpg",
            "回合制",
        ],
    ),
    (
        Archetype::BoardDuel,
        &[
            "tic-tac-toe",
            "tictactoe",
            "井字棋",
            "五子棋",
            "黑白棋",
            "gobang",
            "connect",
            "连线",
            "棋",
            "board duel",
            "hex",
        ],
    ),
];

/// 运行时触发词（按「文件信号 → 文本信号」的顺序查）。
const RUNTIME_TEXT_TRIGGERS: &[(TargetRuntime, &[&str])] = &[
    (TargetRuntime::Web, &["web", "browser", "html", "浏览器", "网页", "前端"]),
    (
        TargetRuntime::Text,
        &["cli", "terminal", "console", "终端", "命令行", "文本"],
    ),
];

/// 运行时文件信号（置信度高于文本信号）。
const RUNTIME_FILE_TRIGGERS: &[(TargetRuntime, &[&str])] = &[
    (TargetRuntime::Web, &["index.html", "package.json", "vite.config", "webpack.config"]),
    (TargetRuntime::Native, &["cargo.toml", "project.godot", ".uproject"]),
];

/// 能力触发词。
const CAPABILITY_TRIGGERS: &[(Capability, &[&str])] = &[
    (
        Capability::Ai,
        &[
            "ai",
            "enemy",
            "enemies",
            "npc",
            "行为树",
            "behavior",
            "pathfind",
            "寻路",
            "对手",
            "敌人",
        ],
    ),
    (
        Capability::Combat,
        &["combat", "攻击", "战斗", "damage", "伤害", "weapon", "武器", "装备", "怪物"],
    ),
    (Capability::Quest, &["quest", "任务", "目标物", "战利品"]),
    (Capability::Npc, &["npc", "对话", "dialogue", "conversation", "剧情"]),
    (Capability::Audio, &["audio", "music", "音乐", "音效", "sound", "混音"]),
    (Capability::Ui, &["ui", "hud", "菜单", "menu", "界面", "面板", "设置"]),
    (
        Capability::Render,
        &["render", "渲染", "sprite", "贴图", "animation", "动画", "camera", "相机", "画面"],
    ),
    (
        Capability::Persistence,
        &["save", "存档", "保存", "load", "读取存档", "persist", "slot", "存档位"],
    ),
    (Capability::Particles, &["particle", "粒子", "特效", "vfx"]),
    (Capability::Weather, &["weather", "天气", "下雨", "雪"]),
    (Capability::TimeSystem, &["time", "时间", "昼夜", "season", "季节"]),
    (
        Capability::Procedural,
        // 「生成」单独出现太泛（「生成式卡牌对战」会被误判成程序生成）⇒ 只认更具体的组合词。
        &[
            "procedural",
            "程序生成",
            "随机生成",
            "生成地图",
            "生成关卡",
            "dungeon",
            "迷宫",
            "地牢",
            "random",
            "随机",
        ],
    ),
    (Capability::Minimap, &["minimap", "小地图"]),
    (Capability::Notification, &["notification", "通知", "toast", "提示条"]),
    (
        Capability::Rpg,
        &["rpg", "角色", "character", "升级", "属性", "stats", "inventory", "背包", "技能树"],
    ),
    (
        Capability::Ecs,
        &["ecs", "entity", "实体", "component", "组件"],
    ),
];

/// 工作流触发词。
const WORKFLOW_TRIGGERS: &[(Workflow, &[&str])] = &[
    (
        Workflow::Training,
        &["训练", "train", "self-play", "selfplay", "自对弈", "强化学习", "rl", "策略梯度"],
    ),
    (
        Workflow::Prototype,
        &["原型", "prototype", "试玩", "mvp", "greybox", "灰盒", "快速验证"],
    ),
    (Workflow::Jam, &["game jam", "gamejam", "jam", "48 小时", "48h", "ludum dare", "gmtk"]),
];

/// 信号匹配：ASCII 触发词按**词边界**，非 ASCII（中文）按子串。
///
/// 理由：`ai` 这类短英文词若按子串匹配会命中 `detail`/`main`/`again`，
/// 分类被污染 ⇒ 能力束与原型都可能被错判（上游教训：关键词误映射）。
fn signal_hit(haystack_lower: &str, signal: &str) -> bool {
    let sig = signal.to_ascii_lowercase();
    if sig.is_ascii() {
        // 词边界匹配：信号前后不得紧邻字母数字。
        let bytes = haystack_lower.as_bytes();
        let mut from = 0usize;
        while let Some(rel) = haystack_lower[from..].find(&sig) {
            let start = from + rel;
            let end = start + sig.len();
            let before_ok = start == 0 || !is_word_byte(bytes[start - 1]);
            let after_ok = end >= bytes.len() || !is_word_byte(bytes[end]);
            if before_ok && after_ok {
                return true;
            }
            from = start + 1;
            if from >= haystack_lower.len() {
                break;
            }
        }
        false
    } else {
        haystack_lower.contains(&sig)
    }
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// 在触发词表里找命中项，返回（命中项 id, 命中词）。
///
/// 触发词表的信号是 `'static` 字符串字面量；本函数用显式生命周期参数，
/// 免得把匿名借用塞进返回值里制造生命周期噪声。
fn scan_triggers<'a>(
    table: &[(&'static str, &'a [&'a str])],
    text: &str,
) -> Vec<(&'static str, Vec<&'a str>)> {
    let mut out = Vec::new();
    for &(id, signals) in table {
        let hits: Vec<&'a str> = signals
            .iter()
            .copied()
            .filter(|s| signal_hit(text, s))
            .collect();
        if !hits.is_empty() {
            out.push((id, hits));
        }
    }
    out
}

// ═══════════════════════════════════════════════════════════════════
// 路由器
// ═══════════════════════════════════════════════════════════════════

/// 路由器：请求 → 规格 + 能力束 + 工作流。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GameRouter;

impl GameRouter {
    /// 路由（随机盐 = 0）。
    pub fn route(fp: &HostFingerprint) -> RouteOutcome {
        Self::route_with(fp, 0)
    }

    /// 路由（带随机盐）。
    pub fn route_with(fp: &HostFingerprint, seed_salt: u64) -> RouteOutcome {
        let request_lower = fp.request.to_ascii_lowercase();
        let mut evidence: Vec<String> = Vec::new();
        let mut notes: Vec<String> = Vec::new();

        // ── ① 运行时（文件信号优先，文本信号次之，都无则默认 Native）──
        let runtime = Self::detect_runtime(fp, &request_lower, &mut evidence, &mut notes);

        // ── ② 原型（至多一个）：命中词最多者胜；并列按表序 ──
        let archetype_table: Vec<(&'static str, &'static [&'static str])> = ARCHETYPE_TRIGGERS
            .iter()
            .map(|(a, s)| (a.id(), *s))
            .collect();
        let hits = scan_triggers(&archetype_table, &request_lower);
        let archetype = match hits.len() {
            0 => {
                notes.push(format!(
                    "未命中任何原型触发词 ⇒ 落到默认原型 {}（缺口明说，不编造）",
                    Archetype::BoardDuel.id()
                ));
                evidence.push(format!(
                    "原型：{}（默认兜底；未命中任何触发词）",
                    Archetype::BoardDuel.id()
                ));
                Archetype::BoardDuel
            }
            1 => {
                let id = hits[0].0;
                evidence.push(format!("原型命中：{}（{}）", id, hits[0].1.join(" / ")));
                ARCHETYPE_TRIGGERS
                    .iter()
                    .find(|(a, _)| a.id() == id)
                    .map(|(a, _)| *a)
                    .unwrap_or(Archetype::BoardDuel)
            }
            _ => match hits.first() {
                // 理论不可达（本臂只在 len >= 2 时进入）；生产代码禁 panic，落默认原型并记账。
                None => {
                    notes.push("原型判定异常：命中计数与命中列表不一致 ⇒ 落默认原型".to_string());
                    Archetype::BoardDuel
                }
                Some(first_hit) => {
                    // 上游 §6：多个 genre ⇒ 取主导者，说明次要者，不并列加载。
                    let best = hits.iter().skip(1).fold(first_hit, |acc, h| {
                        if h.1.len() > acc.1.len() {
                            h
                        } else {
                            acc
                        }
                    });
                    let others: Vec<&str> = hits
                        .iter()
                        .filter(|(id, _)| *id != best.0)
                        .map(|(id, _)| *id)
                        .collect();
                    evidence.push(format!(
                        "原型命中多个 ⇒ 取主导 {}（{}）；次要：{}",
                        best.0,
                        best.1.join(" / "),
                        others.join(", ")
                    ));
                    notes.push(format!(
                        "检测到多个原型（{}），已按主导者 {} 路由；次要原型需显式确认后再加载",
                        others.join(", "),
                        best.0
                    ));
                    ARCHETYPE_TRIGGERS
                        .iter()
                        .find(|(a, _)| a.id() == best.0)
                        .map(|(a, _)| *a)
                        .unwrap_or(Archetype::BoardDuel)
                }
            },
        };

        // ── ③ 工作流 ──
        // 口径与原型一致：**命中词最多者胜**，并列按表序；多命中时次要者要记账，不静默丢弃。
        let workflow_table: Vec<(&'static str, &'static [&'static str])> = WORKFLOW_TRIGGERS
            .iter()
            .map(|(w, s)| (w.id(), *s))
            .collect();
        let workflow_hits = scan_triggers(&workflow_table, &request_lower);
        // 主导者 = 命中词最多者（并列按表序，与原型同一口径）。
        let dominant = workflow_hits.iter().fold(None::<&(&'static str, Vec<&str>)>, |acc, h| {
            match acc {
                None => Some(h),
                Some(a) if h.1.len() > a.1.len() => Some(h),
                Some(a) => Some(a),
            }
        });
        let workflow = match dominant {
            Some((id, hs)) => {
                evidence.push(format!("工作流命中：{}（{}）", id, hs.join(" / ")));
                if workflow_hits.len() > 1 {
                    let others: Vec<&str> = workflow_hits
                        .iter()
                        .filter(|(other, _)| other != id)
                        .map(|(other, _)| *other)
                        .collect();
                    evidence.push(format!(
                        "工作流命中多个 ⇒ 取主导 {}；次要：{}",
                        id,
                        others.join(", ")
                    ));
                    notes.push(format!(
                        "检测到多个工作流（{}），已按主导者 {} 路由；次要工作流需显式确认后再切换",
                        others.join(", "),
                        id
                    ));
                }
                WORKFLOW_TRIGGERS
                    .iter()
                    .find(|(w, _)| w.id() == *id)
                    .map(|(w, _)| *w)
                    .unwrap_or(Workflow::Production)
            }
            None => Workflow::Production,
        };

        // ── ④ 能力束（可叠加）──
        let cap_table: Vec<(&'static str, &'static [&'static str])> = CAPABILITY_TRIGGERS
            .iter()
            .map(|(c, s)| (c.id(), *s))
            .collect();
        let cap_hits = scan_triggers(&cap_table, &request_lower);
        let mut optional: Vec<Capability> = Vec::new();
        for (id, hs) in &cap_hits {
            if let Some(cap) = CAPABILITY_TRIGGERS
                .iter()
                .find(|(c, _)| c.id() == *id)
                .map(|(c, _)| *c)
            {
                optional.push(cap);
                evidence.push(format!("能力命中：{}（{}）", id, hs.join(" / ")));
            }
        }
        let required = Self::required_capabilities(archetype, runtime);
        let bundle = CapabilityBundle {
            required: required.clone(),
            optional: optional
                .into_iter()
                .filter(|c| !required.contains(c))
                .collect(),
        };

        // ── ⑤ 规格（数值全进数据）──
        let mut spec = archetype.default_spec();
        spec.runtime = runtime;
        spec.seed_salt = seed_salt;
        Self::apply_request_numbers(&mut spec, &request_lower, &mut evidence);

        RouteOutcome {
            spec,
            bundle,
            workflow,
            runtime,
            evidence,
            notes,
        }
    }

    /// 检测目标运行时（文件信号 → 文本信号 → 默认 Native）。
    fn detect_runtime(
        fp: &HostFingerprint,
        request_lower: &str,
        evidence: &mut Vec<String>,
        notes: &mut Vec<String>,
    ) -> TargetRuntime {
        for (runtime, patterns) in RUNTIME_FILE_TRIGGERS {
            let hit = fp
                .project_files
                .iter()
                .any(|f| patterns.iter().any(|p| f.to_ascii_lowercase().contains(p)));
            if hit {
                evidence.push(format!("运行时来自文件信号：{}", runtime.id()));
                return *runtime;
            }
        }
        for (runtime, signals) in RUNTIME_TEXT_TRIGGERS {
            let hits: Vec<&str> = signals
                .iter()
                .copied()
                .filter(|s| signal_hit(request_lower, s))
                .collect();
            if !hits.is_empty() {
                evidence.push(format!("运行时来自文本信号：{}（{}）", runtime.id(), hits.join(" / ")));
                return *runtime;
            }
        }
        notes.push("未指定运行时 ⇒ 默认 native（NeoTrix 原生无头环境）".to_string());
        TargetRuntime::Native
    }

    /// 原型 + 运行时 ⇒ 必接能力。
    ///
    /// 必接 = 「不接就不是这个游戏」的那几项：运行时决定呈现方式，
    /// 原型决定题材所需的对手段。
    fn required_capabilities(
        archetype: Archetype,
        runtime: TargetRuntime,
    ) -> Vec<Capability> {
        let mut v: Vec<Capability> = match runtime {
            TargetRuntime::Native => vec![Capability::Ecs],
            TargetRuntime::Text | TargetRuntime::Web => vec![Capability::Render, Capability::Ui],
        };
        match archetype {
            Archetype::BoardDuel => v.push(Capability::Ai),
            Archetype::MergePuzzle => v.push(Capability::Render),
            Archetype::CardDuel => v.push(Capability::Rpg),
        }
        // 去重必须去掉**全部**重复（`Vec::dedup` 只去相邻重复 ⇒ 会出现
        // [Render, Ui, Render] 这种漏网的）。保持首次出现的顺序。
        let mut out: Vec<Capability> = Vec::with_capacity(v.len());
        for c in v {
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }

    /// 从请求里抽数值（板面尺寸 / 连成长度 / 目标分 / 回合数 / 玩家数）。
    ///
    /// 只认**显式写法**（`4x4` / `2048` / `5 rounds` / `双人`），
    /// 不猜「大概多大」—— 上游教训：数值是一次只调一个，且必须写进数据。
    fn apply_request_numbers(
        spec: &mut GameSpec,
        request_lower: &str,
        evidence: &mut Vec<String>,
    ) {
        // 板面尺寸 `NxM`（N、M 为 1..=3 位数字 ⇒ 面积上界自带的靠调用方再判一次）。
        if let Some((w, h)) = parse_dimensions(request_lower) {
            // 面积用 checked 乘法：请求文本是**不可信输入**，乘法溢出在 debug 下会 panic
            // （发布面 `game_generate` 的 brief 直接到这里）⇒ 不许裸乘。
            if let Some(area) = w.checked_mul(h) {
                if w >= 1 && h >= 1 && area <= 256 {
                    spec.board = BoardSpec { width: w, height: h };
                    evidence.push(format!("板面尺寸来自请求：{w}x{h}"));
                }
            }
        }

        match spec.archetype {
            Archetype::BoardDuel => {
                spec.players = 2;
                // 连成长度：默认取短边（上限 5）；「五子棋/connect5」⇒ 5。
                let mut length = spec.board.short_side().clamp(2, 5);
                if signal_hit(request_lower, "五子棋")
                    || signal_hit(request_lower, "gomoku")
                    || signal_hit(request_lower, "connect5")
                    || signal_hit(request_lower, "connect-5")
                {
                    length = 5;
                }
                spec.win = WinCondition::Line { length };
            }
            Archetype::MergePuzzle => {
                spec.players = 1;
                let mut target = 2048u64;
                for candidate in [4096u64, 2048, 1024, 512] {
                    if request_lower.contains(&candidate.to_string()) {
                        target = candidate;
                        break;
                    }
                }
                spec.win = WinCondition::Tile { target };
            }
            Archetype::CardDuel => {
                spec.players = 2;
                let mut rounds = 5usize;
                if let Some(n) = parse_count(request_lower, &["round", "回合", "轮"]) {
                    if (1..=50).contains(&n) {
                        rounds = n;
                    }
                }
                spec.win = WinCondition::HighestScore { rounds };
            }
        }

        // 玩家数：显式写出才生效。
        if let Some(n) = parse_player_count(request_lower) {
            if (1..=4).contains(&n) && spec.archetype != Archetype::MergePuzzle {
                spec.players = n;
                evidence.push(format!("玩家数来自请求：{n}"));
            }
        }
    }
}

/// 抽 `NxM` 尺寸。
///
/// 数字串**只认 1..=3 位**（板面尺寸的现实域）⇒ 超长数字串直接跳过，
/// 避免 `4294967296x4294967296` 这类输入把解析结果推到 usize 边界之外
/// （请求文本是不可信输入，不许靠调用方兜底）。
fn parse_dimensions(text: &str) -> Option<(usize, usize)> {
    const MAX_DIGITS: usize = 3;
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i - start > MAX_DIGITS {
                continue;
            }
            let first: usize = text[start..i].parse().ok()?;
            if i < bytes.len() && bytes[i] == b'x' {
                let mut j = i + 1;
                let dstart = j;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if j > dstart {
                    if j - dstart > MAX_DIGITS {
                        continue;
                    }
                    let second: usize = text[dstart..j].parse().ok()?;
                    return Some((first, second));
                }
            }
            continue;
        }
        i += 1;
    }
    None
}

/// 抽「N 个回合 / N rounds」。
fn parse_count(text: &str, words: &[&str]) -> Option<usize> {
    for w in words {
        let wl = w.to_ascii_lowercase();
        let mut from = 0usize;
        while let Some(rel) = text[from..].find(&wl) {
            let start = from + rel;
            // 数字在词后（`5 rounds` / `5 回合`）
            let mut j = start + wl.len();
            while j < text.len() && text.as_bytes()[j] == b' ' {
                j += 1;
            }
            let dstart = j;
            while j < text.len() && text.as_bytes()[j].is_ascii_digit() {
                j += 1;
            }
            if j > dstart {
                if let Ok(n) = text[dstart..j].parse::<usize>() {
                    return Some(n);
                }
            }
            // 数字在词前（`rounds 5`）
            let mut b = start;
            while b > 0 && text.as_bytes()[b - 1] == b' ' {
                b -= 1;
            }
            let mut dstart2 = b;
            while dstart2 > 0 && text.as_bytes()[dstart2 - 1].is_ascii_digit() {
                dstart2 -= 1;
            }
            if dstart2 < b {
                if let Ok(n) = text[dstart2..b].parse::<usize>() {
                    return Some(n);
                }
            }
            from = start + wl.len();
            if from >= text.len() {
                break;
            }
        }
    }
    None
}

/// 抽玩家数（`2 players` / `2p` / `双人` / `两人` / `三`）。
fn parse_player_count(text: &str) -> Option<usize> {
    for (needle, n) in [
        ("2 players", 2usize),
        ("two players", 2),
        ("2p", 2),
        ("3 players", 3),
        ("three players", 3),
        ("4 players", 4),
        ("four players", 4),
        ("双人", 2),
        ("两人", 2),
        ("三人", 3),
        ("四人", 4),
    ] {
        if text.contains(needle) {
            return Some(n);
        }
    }
    None
}

// ═══════════════════════════════════════════════════════════════════
// 测试
// ═══════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_mind::nt_game::nt_generator::nt_spec::Kernel;

    #[test]
    fn merge_request_routes_to_merge_puzzle() {
        let out = GameRouter::route(&HostFingerprint::new("做一个 2048 合并游戏"));
        assert_eq!(out.spec.archetype, Archetype::MergePuzzle);
        assert_eq!(out.spec.kernel, Kernel::SlideMerge);
        assert!(out.evidence.iter().any(|e| e.contains("2048")), "{:?}", out.evidence);
    }

    #[test]
    fn card_request_routes_to_card_duel() {
        let out = GameRouter::route(&HostFingerprint::new("a card deck duel"));
        assert_eq!(out.spec.archetype, Archetype::CardDuel);
        assert_eq!(out.spec.kernel, Kernel::Draft);
    }

    #[test]
    fn board_request_routes_to_board_duel() {
        let out = GameRouter::route(&HostFingerprint::new("井字棋"));
        assert_eq!(out.spec.archetype, Archetype::BoardDuel);
        assert_eq!(out.spec.win, WinCondition::Line { length: 3 });
    }

    #[test]
    fn unmatched_request_falls_back_and_states_the_gap() {
        let out = GameRouter::route(&HostFingerprint::new("随便来点什么"));
        assert_eq!(out.spec.archetype, Archetype::BoardDuel);
        assert!(
            out.notes.iter().any(|n| n.contains("缺口")),
            "兜底必须明说缺口：{:?}",
            out.notes
        );
    }

    #[test]
    fn conflicting_genres_pick_dominant_and_mention_secondary() {
        let out = GameRouter::route(&HostFingerprint::new("a 2048 merge card game"));
        assert_eq!(out.spec.archetype, Archetype::MergePuzzle);
        assert!(
            out.notes.iter().any(|n| n.contains("多个原型")),
            "并列命中必须说明：{:?}",
            out.notes
        );
    }

    #[test]
    fn huge_dimension_numbers_do_not_overflow() {
        // 回归：请求文本是**不可信输入**（发布面 `game_generate` 的 brief 直接进解析器），
        // 曾经的 `w * h` 在 debug 下乘法溢出 panic、release 下回绕。
        for brief in [
            "4294967296x4294967296 合并游戏",
            "18446744073709551615x2 合并游戏",
            "99999999999999x99999999999999 井字棋",
        ] {
            let out = GameRouter::route(&HostFingerprint::new(brief));
            assert!(
                out.spec.board.area() <= 256,
                "{brief} ⇒ 板面面积越界：{}",
                out.spec.board.area()
            );
        }
    }

    #[test]
    fn moderate_dimensions_still_apply() {
        // 反向：上界不能把正常尺寸也挡掉。
        let out = GameRouter::route(&HostFingerprint::new("做一个 8x8 的合并游戏"));
        assert_eq!(out.spec.board.width, 8);
        assert_eq!(out.spec.board.height, 8);
    }

    #[test]
    fn chinese_enemy_word_triggers_ai_capability() {
        // 回归：「敌人」是中文里最自然的对手词，词表里缺席 ⇒ 对手 AI 模块根本没被提出来。
        let out = GameRouter::route(&HostFingerprint::new("做一个有敌人和音乐的回合制游戏"));
        assert!(
            out.bundle.optional.contains(&Capability::Ai),
            "「敌人」必须命中 AI 能力：{:?}",
            out.bundle.optional
        );
    }

    #[test]
    fn generic_generation_word_does_not_trigger_procedural() {
        // 回归：「生成」单独太泛（「生成式卡牌对战」会被误判成程序生成）。
        let out = GameRouter::route(&HostFingerprint::new("做一个生成式卡牌对战游戏"));
        assert!(
            !out.bundle.optional.contains(&Capability::Procedural),
            "泛用「生成」不得命中程序生成：{:?}",
            out.bundle.optional
        );
    }

    #[test]
    fn conflicting_workflows_pick_dominant_and_mention_secondary() {
        let out = GameRouter::route(&HostFingerprint::new("a prototype for self-play training"));
        assert!(
            out.notes.iter().any(|n| n.contains("多个工作流")),
            "多工作流命中必须记账：{:?}",
            out.notes
        );
    }

    #[test]
    fn file_signal_beats_text_signal() {
        let fp = HostFingerprint::new("make it a cli game").with_files(["index.html"]);
        let out = GameRouter::route(&fp);
        assert_eq!(out.runtime, TargetRuntime::Web);
    }

    #[test]
    fn text_signal_selects_runtime() {
        let out = GameRouter::route(&HostFingerprint::new("做一个网页版游戏"));
        assert_eq!(out.runtime, TargetRuntime::Web);
        let out2 = GameRouter::route(&HostFingerprint::new("做一个终端里的游戏"));
        assert_eq!(out2.runtime, TargetRuntime::Text);
    }

    #[test]
    fn short_english_triggers_use_word_boundary() {
        // `ai` 不得命中 `detail` / `main` / `again`。
        assert!(!signal_hit("the detail is main again", "ai"));
        assert!(signal_hit("enemy ai behaviour", "ai"));
    }

    #[test]
    fn chinese_triggers_use_substring() {
        assert!(signal_hit("给敌人加行为树", "行为树"));
        assert!(signal_hit("保存进度", "保存"));
    }

    #[test]
    fn dimensions_parsed_from_request() {
        let out = GameRouter::route(&HostFingerprint::new("5x5 井字棋"));
        assert_eq!(out.spec.board.width, 5);
        assert_eq!(out.spec.board.height, 5);
    }

    #[test]
    fn capability_module_paths_exist() {
        // 能力束点名的模块路径必须**真的存在** ⇒ 计划书里写的「要接哪些模块」不是散文。
        // 定位 nt_game 根目录：向上找含 `nt_generator/mod.rs` 的目录。
        let mut dir: Option<&std::path::Path> = Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR")));
        let mut root: Option<std::path::PathBuf> = None;
        while let Some(d) = dir {
            if d.join("nt_generator").join("mod.rs").is_file() {
                root = Some(d.to_path_buf());
                break;
            }
            dir = d.parent();
        }
        // 隔离测试台里没有 `mod.rs`（不是真 crate）⇒ 跳过（不假装通过，也不误报）。
        let Some(root) = root else { return };
        if !root.join("mod.rs").is_file() {
            return;
        }
        for cap in [
            Capability::Ecs,
            Capability::Render,
            Capability::Ui,
            Capability::Ai,
            Capability::Combat,
            Capability::Quest,
            Capability::Npc,
            Capability::Audio,
            Capability::Particles,
            Capability::Weather,
            Capability::TimeSystem,
            Capability::Procedural,
            Capability::Minimap,
            Capability::Notification,
            Capability::Persistence,
            Capability::Rpg,
        ] {
            assert!(
                root.join(cap.module_path()).exists(),
                "能力 {} 点名的模块路径不存在：nt_game/{}",
                cap.id(),
                cap.module_path()
            );
        }
    }

    #[test]
    fn capability_bundle_never_duplicates() {
        for req in [
            "2048 merge web",
            "2048 merge cli",
            "card duel web",
            "井字棋 web",
            "井字棋 native",
        ] {
            let out = GameRouter::route(&HostFingerprint::new(req));
            let mut seen = out.bundle.required.clone();
            let n = seen.len();
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), n, "req={req} 必接能力出现重复：{:?}", out.bundle.required);
            let mut opt = out.bundle.optional.clone();
            let m = opt.len();
            opt.sort();
            opt.dedup();
            assert_eq!(opt.len(), m, "req={req} 可选能力出现重复：{:?}", out.bundle.optional);
            for c in &out.bundle.optional {
                assert!(
                    !out.bundle.required.contains(c),
                    "req={req} 能力既在必接又在可选：{c}"
                );
            }
        }
    }

    #[test]
    fn capability_bundle_is_additive_and_names_real_modules() {
        let out = GameRouter::route(&HostFingerprint::new("a card duel with audio and save slots"));
        assert!(out.bundle.required.contains(&Capability::Rpg));
        assert!(out.bundle.optional.contains(&Capability::Audio));
        assert!(out.bundle.optional.contains(&Capability::Persistence));
    }

    #[test]
    fn workflow_detected_from_request() {
        let out = GameRouter::route(&HostFingerprint::new("quick prototype mvp"));
        assert_eq!(out.workflow, Workflow::Prototype);
        let out2 = GameRouter::route(&HostFingerprint::new("用自对弈训练这个游戏"));
        assert_eq!(out2.workflow, Workflow::Training);
    }

    #[test]
    fn routed_spec_is_valid() {
        for req in [
            "2048 merge",
            "card deck duel",
            "井字棋",
            "web puzzle with audio",
            "随便",
        ] {
            let out = GameRouter::route(&HostFingerprint::new(req));
            assert!(
                out.spec.validate().is_ok(),
                "req={req} spec={:?} err={:?}",
                out.spec,
                out.spec.validate()
            );
        }
    }
}
