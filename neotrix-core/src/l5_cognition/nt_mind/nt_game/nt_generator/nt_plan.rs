//! 计划书（`GamePlan`）—— 生成式游戏的**可执行设计文档**。
//!
//! ## 熔炼来源
//!
//! - 上游 `gamedev-skills/awesome-gamedev-agent-skills`（Apache-2.0）：
//!   - `docs/` 与 `skills/workflows/prototype-fast/SKILL.md`：原型必须**先写下唯一问题**、
//!     决定「一次性还是可留」、给硬时间盒、**先定留 / 杀判据**。
//!   - `skills/disciplines/create-game-assets/SKILL.md`：先勘察再发明 → 锁技术框架 →
//!     定视觉系统 → 做资产清单 → **批准一个视觉目标** → 按家族产出 → 确定性归一化 →
//!     场景内验证 → 记录出处。
//! - 已吸收公理 A（2026-09-23）：**唯一规划文件**；STYLE FORMULA 逐字节复用，
//!   无 FORMULA 无视觉。

use std::fmt;

use serde::{Deserialize, Serialize};

use super::super::nt_disciplines::{DesignContract, DisciplinePlan};
use super::nt_brief::{CapabilityBundle, Workflow};
use super::nt_spec::{Archetype, GameSpec};

// ═══════════════════════════════════════════════════════════════════
// 资产清单
// ═══════════════════════════════════════════════════════════════════

/// 资产种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssetKind {
    /// 精灵图。
    Sprite,
    /// 图块集。
    Tileset,
    /// 界面件。
    Ui,
    /// 图标。
    Icon,
    /// 背景贴图。
    Background,
}

impl AssetKind {
    pub fn id(self) -> &'static str {
        match self {
            AssetKind::Sprite => "sprite",
            AssetKind::Tileset => "tileset",
            AssetKind::Ui => "ui",
            AssetKind::Icon => "icon",
            AssetKind::Background => "background",
        }
    }
}

/// 资产状态 —— 上游要求「生产资产」与「一次性灰盒」分开登记。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssetStatus {
    /// 已批准的**视觉目标**（上游：approve one visual target）。
    Approved,
    /// 计划中。
    Planned,
    /// 一次性灰盒占位（上游：disposable greybox placeholders）。
    Greybox,
}

impl AssetStatus {
    pub fn id(self) -> &'static str {
        match self {
            AssetStatus::Approved => "approved",
            AssetStatus::Planned => "planned",
            AssetStatus::Greybox => "greybox",
        }
    }
}

/// 一条资产登记（上游 `asset-manifest.json` 的字段集合）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetEntry {
    /// 资产 id。
    pub id: String,
    /// 在玩法里的角色。
    pub role: String,
    /// 种类。
    pub kind: AssetKind,
    /// 尺寸（宽, 高）。
    pub size: (u32, u32),
    /// 锚点 / 轴心。
    pub pivot: String,
    /// 碰撞角色（无则 `None`）。
    pub collision: Option<String>,
    /// 出处（上游：record provenance）。
    pub source: String,
    /// 许可（上游：license）。
    pub license: String,
    /// 状态。
    pub status: AssetStatus,
}

/// 资产清单。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetManifest {
    /// 逐条登记。
    pub entries: Vec<AssetEntry>,
}

impl AssetManifest {
    /// 已批准的视觉目标（上游：只批准一个）。
    pub fn approved_target(&self) -> Option<&AssetEntry> {
        self.entries
            .iter()
            .find(|e| e.status == AssetStatus::Approved)
    }

    /// 灰盒占位数量（上游：与生产资产分开计数）。
    pub fn greybox_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.status == AssetStatus::Greybox)
            .count()
    }
}

// ═══════════════════════════════════════════════════════════════════
// 风格公式（STYLE FORMULA）
// ═══════════════════════════════════════════════════════════════════

/// 风格公式 —— 视觉系统的**唯一真源**，逐字节可复用。
///
/// 公理 A：「STYLE FORMULA 逐字节复用，无 FORMULA 无视觉」⇒
/// 视觉不是每次临场发挥，而是引用同一份公式。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StyleFormula {
    /// 背景色。
    pub background: String,
    /// 前景色。
    pub foreground: String,
    /// 强调色。
    pub accent: String,
    /// 危险色。
    pub danger: String,
    /// 剪影优先级。
    pub silhouette_priority: String,
    /// 明度结构。
    pub value_structure: String,
    /// 边缘处理。
    pub edge_treatment: String,
    /// 动效时长（毫秒）。
    pub motion_snap_ms: u32,
    /// 缓动。
    pub motion_easing: String,
}

impl StyleFormula {
    /// 按原型给出确定性风格公式。
    pub fn for_archetype(archetype: Archetype) -> Self {
        let accent = match archetype {
            Archetype::BoardDuel => "#C8A96A",
            Archetype::MergePuzzle => "#7FB3D5",
            Archetype::CardDuel => "#B4553C",
        };
        Self {
            background: "#0E1116".to_string(),
            foreground: "#E9E3D2".to_string(),
            accent: accent.to_string(),
            danger: "#B4553C".to_string(),
            silhouette_priority: "primary > secondary > tertiary".to_string(),
            value_structure: "3-step (dark / mid / light)".to_string(),
            edge_treatment: "1px outline, 2px round".to_string(),
            motion_snap_ms: 120,
            motion_easing: "ease-out".to_string(),
        }
    }

    /// 公式的逐行文本（写进计划书，可被外部工具逐字节复用）。
    pub fn to_text(&self) -> String {
        format!(
            "palette.background={}\npalette.foreground={}\npalette.accent={}\npalette.danger={}\nsilhouette.priority={}\nvalue.structure={}\nedge.treatment={}\nmotion.snap_ms={}\nmotion.easing={}",
            self.background,
            self.foreground,
            self.accent,
            self.danger,
            self.silhouette_priority,
            self.value_structure,
            self.edge_treatment,
            self.motion_snap_ms,
            self.motion_easing
        )
    }
}

// ═══════════════════════════════════════════════════════════════════
// 计划书
// ═══════════════════════════════════════════════════════════════════

/// 一节计划（标题 + 正文）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanSection {
    /// 序号（1..=8）。
    pub index: u8,
    /// 标题。
    pub title: String,
    /// 正文。
    pub body: String,
}

/// 游戏计划书 —— PLAN.md 的数据形态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GamePlan {
    /// 规格。
    pub spec: GameSpec,
    /// 工作流。
    pub workflow: Workflow,
    /// 能力束。
    pub bundle: CapabilityBundle,
    /// 风格公式。
    pub style: StyleFormula,
    /// 资产清单。
    pub assets: AssetManifest,
    /// 设计契约（玩法策划位的交付物）。
    pub design: DesignContract,
    /// 8 个职责位的本局分工。
    pub disciplines: DisciplinePlan,
    /// 八个章节。
    pub sections: Vec<PlanSection>,
}

impl GamePlan {
    /// 依据规格 + 路由结果生成计划书。
    pub fn build(spec: &GameSpec, workflow: Workflow, bundle: &CapabilityBundle) -> Self {
        let style = StyleFormula::for_archetype(spec.archetype);
        let assets = build_manifest(spec);
        let design = DesignContract::for_spec(spec, workflow);
        let disciplines = DisciplinePlan::for_spec(spec, workflow, &design);
        let sections = build_sections(
            spec,
            workflow,
            bundle,
            &style,
            &assets,
            &design,
            &disciplines,
        );
        Self {
            spec: spec.clone(),
            workflow,
            bundle: bundle.clone(),
            style,
            assets,
            design,
            disciplines,
            sections,
        }
    }

    /// 渲染成 PLAN.md。
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("# PLAN — {}\n\n", self.spec.name));
        out.push_str(&format!(
            "- 原型：`{}`\n- 内核：`{}`\n- 运行时：`{}`\n- 工作流：`{}`\n\n",
            self.spec.archetype.id(),
            self.spec.kernel.id(),
            self.spec.runtime.id(),
            self.workflow.id()
        ));
        for s in &self.sections {
            out.push_str(&format!("## {}. {}\n\n", s.index, s.title));
            out.push_str(&s.body);
            out.push_str("\n\n");
        }
        out
    }
}

/// 依原型拼出资产清单。
fn build_manifest(spec: &GameSpec) -> AssetManifest {
    let source = "generated-from-spec (deterministic)".to_string();
    let license = "project-owned (NeoTrix generated)".to_string();
    let mut entries: Vec<AssetEntry> = Vec::new();

    let (hero_id, hero_role, hero_kind, hero_size, extra): (
        &str,
        &str,
        AssetKind,
        (u32, u32),
        Vec<AssetEntry>,
    ) = match spec.archetype {
        Archetype::BoardDuel => (
            "board_cell",
            "主视觉目标：棋盘格（决定整体观感）",
            AssetKind::Tileset,
            (64, 64),
            vec![
                AssetEntry {
                    id: "piece_p0".to_string(),
                    role: "玩家 0 棋子".to_string(),
                    kind: AssetKind::Sprite,
                    size: (48, 48),
                    pivot: "center".to_string(),
                    collision: Some("cell-occupied".to_string()),
                    source: source.clone(),
                    license: license.clone(),
                    status: AssetStatus::Greybox,
                },
                AssetEntry {
                    id: "piece_p1".to_string(),
                    role: "玩家 1 棋子".to_string(),
                    kind: AssetKind::Sprite,
                    size: (48, 48),
                    pivot: "center".to_string(),
                    collision: Some("cell-occupied".to_string()),
                    source: source.clone(),
                    license: license.clone(),
                    status: AssetStatus::Greybox,
                },
            ],
        ),
        Archetype::MergePuzzle => (
            "cell_tile",
            "主视觉目标：数字块（决定整体观感）",
            AssetKind::Tileset,
            (64, 64),
            vec![AssetEntry {
                id: "board_bg".to_string(),
                role: "棋盘背景".to_string(),
                kind: AssetKind::Background,
                size: (512, 512),
                pivot: "top-left".to_string(),
                collision: None,
                source: source.clone(),
                license: license.clone(),
                status: AssetStatus::Greybox,
            }],
        ),
        Archetype::CardDuel => (
            "card_frame",
            "主视觉目标：卡面（决定整体观感）",
            AssetKind::Sprite,
            (128, 176),
            vec![AssetEntry {
                id: "card_back".to_string(),
                role: "牌背（对手手牌只显示背面）".to_string(),
                kind: AssetKind::Sprite,
                size: (128, 176),
                pivot: "center".to_string(),
                collision: None,
                source: source.clone(),
                license: license.clone(),
                status: AssetStatus::Greybox,
            }],
        ),
    };

    entries.push(AssetEntry {
        id: hero_id.to_string(),
        role: hero_role.to_string(),
        kind: hero_kind,
        size: hero_size,
        pivot: "center".to_string(),
        collision: None,
        source,
        license,
        status: AssetStatus::Approved,
    });
    entries.extend(extra);
    entries.push(AssetEntry {
        id: "hud_panel".to_string(),
        role: "HUD 面板".to_string(),
        kind: AssetKind::Ui,
        size: (256, 64),
        pivot: "top-left".to_string(),
        collision: None,
        source: "generated-from-spec (deterministic)".to_string(),
        license: "project-owned (NeoTrix generated)".to_string(),
        status: AssetStatus::Greybox,
    });
    entries.push(AssetEntry {
        id: "icon_reset".to_string(),
        role: "重开按钮图标".to_string(),
        kind: AssetKind::Icon,
        size: (32, 32),
        pivot: "center".to_string(),
        collision: None,
        source: "generated-from-spec (deterministic)".to_string(),
        license: "project-owned (NeoTrix generated)".to_string(),
        status: AssetStatus::Greybox,
    });

    AssetManifest { entries }
}

/// 生成八个章节。
fn build_sections(
    spec: &GameSpec,
    workflow: Workflow,
    bundle: &CapabilityBundle,
    style: &StyleFormula,
    assets: &AssetManifest,
    design: &DesignContract,
    disciplines: &DisciplinePlan,
) -> Vec<PlanSection> {
    let mut sections: Vec<PlanSection> = Vec::new();

    // ① 目标
    let mut goal = format!(
        "做一款 {}。核心主张：{}。\n",
        spec.name,
        spec.archetype.describe()
    );
    match workflow {
        Workflow::Prototype => {
            goal.push_str(
                "\n原型契约（上游 `prototype-fast`）：\n```text\nQUESTION:     这局游戏必须证明的一件事（二元可判）\nCORE VERB:    玩家反复做的那一个动作\nTHROWAWAY?:   yes -> 硬编码 freely，事后删；no -> 最小结构以便长大\nTIMEBOX:      60 分钟；到点即停，未完成也停\nKEEP IF:      新玩家 30 秒内自发做出核心动作，且愿意再来一局\nKILL IF:      核心动作需要解释才会爽，或让它变有趣所需的系统远超本原型范围\n```\n",
            );
        }
        Workflow::Jam => {
            goal.push_str(
                "\n比赛约束（上游 `game-jam`）：限时、范围先砍后补、结尾必须能打包提交。\n",
            );
        }
        Workflow::Production => {
            goal.push_str("\n交付形态：可发布版本（规格完整、里程碑分期、指标可观测）。\n");
        }
        Workflow::Training => {
            goal.push_str(
                "\n训练目标：作为 `NtGameEnv` 被自对弈 / RL 消费 ⇒ 要求确定性、\n可复现回合预算、可枚举合法动作。\n",
            );
        }
    }
    sections.push(PlanSection {
        index: 1,
        title: "目标".to_string(),
        body: goal,
    });

    // ② 主循环
    let loop_body = match spec.kernel {
        super::nt_spec::Kernel::Placement => {
            "读棋盘 → 选一个空格落子 → 判定连线 / 填满 → 换手 → 直到终局。".to_string()
        }
        super::nt_spec::Kernel::SlideMerge => {
            "读棋盘 → 选一个方向滑动合并 → 结算得分 → 撒入新块 → 直到合成目标或无路可走。"
                .to_string()
        }
        super::nt_spec::Kernel::Draft => {
            "读自己的手牌 → 选一张 → 计分 → 弃牌 → 轮次推进 → 回合结束比总分。".to_string()
        }
    };
    sections.push(PlanSection {
        index: 2,
        title: "主循环".to_string(),
        body: loop_body,
    });

    // ③ 输入
    let input_body = match spec.kernel {
        super::nt_spec::Kernel::Placement => {
            "动作：`Claim(cell=<下标>)`，合法范围 = 当前所有空格。"
        }
        super::nt_spec::Kernel::SlideMerge => {
            "动作：`Move(dir=up|down|left|right)`，仅当该方向会改变棋盘时合法。"
        }
        super::nt_spec::Kernel::Draft => {
            "动作：`Pick(index=<手牌下标>)`，合法范围 = 当前玩家手牌。"
        }
    };
    sections.push(PlanSection {
        index: 3,
        title: "输入".to_string(),
        body: format!("{input_body}\n\n校验规则：非法动作一律拒绝且**不改变状态**（validateAction 是唯一防线）。"),
    });

    // ④ 胜负
    sections.push(PlanSection {
        index: 4,
        title: "胜负".to_string(),
        body: format!(
            "终局条件：{}\n\n玩家数：{}；回合预算：{}（由规格推导，外层安全帽只能更宽松）。\n\n终局后 `outcome()` 给出胜者或和棋；无胜者即 `Draw`。",
            spec.win.describe(),
            spec.players,
            spec.turn_budget()
        ),
    });

    // ⑤ 成长
    let growth = format!(
        "{}\n\n设计契约（玩法策划位，由规格推导）：\n{}",
        match workflow {
            Workflow::Training => {
                "成长轴 = 难度层级：同一规格下按 constellation 0..5 调整对手策略强度；\n生成器只保证规则层自洽，难度曲线由训练循环推进。"
            }
            _ => "成长轴 = 关卡 / 分数阶梯；本原型不引入成长系统（数值一次只调一个，先把核心动作做对）。",
        },
        design.to_markdown()
    );
    sections.push(PlanSection {
        index: 5,
        title: "成长".to_string(),
        body: growth,
    });

    // ⑥ 视觉
    let mut visual = format!(
        "风格公式（唯一真源，逐字节复用）：\n```text\n{}\n```\n",
        style.to_text()
    );
    visual.push_str(&format!(
        "\n资产清单（{} 条，其中灰盒 {} 条）：\n",
        assets.entries.len(),
        assets.greybox_count()
    ));
    if let Some(target) = assets.approved_target() {
        visual.push_str(&format!(
            "- 已批准视觉目标：`{}`（{}）\n",
            target.id, target.role
        ));
    }
    for e in &assets.entries {
        visual.push_str(&format!(
            "- `{}` — {} / {} / {}x{} / pivot={} / 状态={} / 出处={} / 许可={}\n",
            e.id,
            e.role,
            e.kind.id(),
            e.size.0,
            e.size.1,
            e.pivot,
            e.status.id(),
            e.source,
            e.license
        ));
    }
    sections.push(PlanSection {
        index: 6,
        title: "视觉".to_string(),
        body: visual,
    });

    // ⑦ 技术栈
    let caps: Vec<String> = bundle
        .all()
        .iter()
        .map(|c| format!("- `{}` → `nt_game/{}`", c.id(), c.module_path()))
        .collect();
    sections.push(PlanSection {
        index: 7,
        title: "技术栈".to_string(),
        body: format!(
            "运行时：{}\n内核：`{}`（纯函数转移；状态 JSON 可序列化；同种子同局）\n\n要接入的既有能力（均为 `nt_game` 下真实模块）：\n{}\n\n职责分工（8 个职责位，逐条可审计）：\n{}",
            spec.runtime.describe(),
            spec.kernel.id(),
            caps.join("\n"),
            disciplines.to_markdown()
        ),
    });

    // ⑧ 里程碑
    sections.push(PlanSection {
        index: 8,
        title: "里程碑".to_string(),
        body: format!(
            "{}\n\n验收口径：\n1. 纯度门全绿（确定性 / 无墙钟 / 可复现 / JSON 往返 / 非法动作不改状态 / 信息隐藏）。\n2. 合法动作枚举与规格一致。\n3. 终局判定与终局条件一致。",
            workflow.milestone_shape()
        ),
    });

    sections
}

impl fmt::Display for GamePlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_markdown())
    }
}

// ═══════════════════════════════════════════════════════════════════
// 测试
// ═══════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_mind::nt_game::nt_generator::nt_brief::{
        Capability, GameRouter, HostFingerprint,
    };
    use crate::l5_cognition::nt_mind::nt_game::nt_generator::nt_spec::Archetype;

    fn plan_of(a: Archetype) -> GamePlan {
        let spec = a.default_spec();
        let bundle = CapabilityBundle {
            required: vec![Capability::Render],
            optional: vec![Capability::Audio],
        };
        GamePlan::build(&spec, Workflow::Production, &bundle)
    }

    #[test]
    fn plan_has_exactly_eight_sections() {
        let plan = plan_of(Archetype::BoardDuel);
        assert_eq!(plan.sections.len(), 8);
        for (i, s) in plan.sections.iter().enumerate() {
            assert_eq!(s.index as usize, i + 1, "章节序号必须连续");
            assert!(!s.title.is_empty());
            assert!(!s.body.is_empty(), "第 {} 节正文为空", s.index);
        }
    }

    #[test]
    fn plan_carries_eight_disciplines() {
        for archetype in Archetype::ALL {
            let plan = plan_of(archetype);
            assert_eq!(
                plan.disciplines.assignments.len(),
                8,
                "{:?} 的计划书必须带 8 个职责位",
                archetype
            );
            assert_eq!(plan.design.difficulty.len(), 3);
            assert!(plan.design.reward_hooks.len() >= 2);
            assert!(!plan.design.one_more_run.is_empty());
            assert!(!plan.design.tuning_knobs.is_empty());
        }
    }

    #[test]
    fn plan_markdown_shows_design_and_roster() {
        let plan = plan_of(Archetype::MergePuzzle);
        let md = plan.to_markdown();
        assert!(md.contains("设计契约（玩法策划位"), "第 5 节缺设计契约");
        assert!(md.contains("难度阶梯"), "缺难度阶梯");
        assert!(md.contains("再来一局"), "缺再来一局理由");
        assert!(md.contains("职责分工"), "第 7 节缺职责分工");
        for title in [
            "玩法策划",
            "底层程序",
            "主程",
            "UI 美术",
            "交互调优",
            "Web 渲染位",
            "手感",
            "素材与部署",
        ] {
            assert!(md.contains(title), "计划书缺职责位：{title}");
        }
    }

    #[test]
    fn prototype_workflow_embeds_kill_criteria() {
        let spec = Archetype::BoardDuel.default_spec();
        let plan = GamePlan::build(&spec, Workflow::Prototype, &CapabilityBundle::default());
        let goal = &plan.sections[0].body;
        assert!(
            goal.contains("KILL IF"),
            "原型工作流必须写留 / 杀判据：{goal}"
        );
        assert!(goal.contains("TIMEBOX"));
    }

    #[test]
    fn training_workflow_states_env_contract() {
        let spec = Archetype::CardDuel.default_spec();
        let plan = GamePlan::build(&spec, Workflow::Training, &CapabilityBundle::default());
        assert!(plan.sections[0].body.contains("NtGameEnv"));
    }

    #[test]
    fn manifest_has_exactly_one_approved_target() {
        for a in Archetype::ALL {
            let plan = plan_of(a);
            let approved = plan
                .assets
                .entries
                .iter()
                .filter(|e| e.status == AssetStatus::Approved)
                .count();
            assert_eq!(approved, 1, "{:?} 必须只批准一个视觉目标", a);
            assert!(plan.assets.approved_target().is_some());
        }
    }

    #[test]
    fn manifest_separates_greybox_from_production() {
        let plan = plan_of(Archetype::MergePuzzle);
        assert!(plan.assets.greybox_count() > 0);
        assert!(plan
            .assets
            .entries
            .iter()
            .all(|e| !e.source.is_empty() && !e.license.is_empty()));
    }

    #[test]
    fn style_formula_is_deterministic_per_archetype() {
        let a = StyleFormula::for_archetype(Archetype::BoardDuel);
        let b = StyleFormula::for_archetype(Archetype::BoardDuel);
        assert_eq!(a, b);
        assert_ne!(
            a.accent,
            StyleFormula::for_archetype(Archetype::CardDuel).accent
        );
        assert!(a.to_text().contains("palette.accent="));
    }

    #[test]
    fn plan_markdown_lists_real_module_paths() {
        let out = GameRouter::route(&HostFingerprint::new("a card duel with audio"));
        let plan = GamePlan::build(&out.spec, out.workflow, &out.bundle);
        let md = plan.to_markdown();
        assert!(
            md.contains("nt_game/rpg/"),
            "能力路径必须出现在计划书：{md}"
        );
        assert!(md.contains("## 1. 目标"));
        assert!(md.contains("## 8. 里程碑"));
    }
}
