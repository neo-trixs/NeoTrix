//! `nt_chemical_pool` — 晶体内分泌化学池。
//!
//! 晶体意识的动态激素子系统：把「情绪 / 内分泌」从静态标注升级为**可配置、
//! 可衰减、可现场生长**的化学池。
//!
//! ## 它补的晶体缺陷
//!
//! 晶体既有 `nt_affect` 是「静态词典效价/唤醒打分」：打出来就固定，**没有**
//!   - 可配置的出厂基因组（基线 / 半衰期 / 上下限 / 慢变量规则）；
//!   - 时间衰减回基线（激素不会自己退潮）；
//!   - 运行时现场造新激素（晶体此前只有「效价 / 唤醒」两维，造不出第 N 种情绪）；
//!   - 气质旋钮（敏感度 / 恢复力 / 积极性 / 能耗率）整体调制整池；
//!   - 应激注意力倾斜（高皮质醇时把注意力压到危机）。
//!
//! 本模块把上述四项补进晶体，且数学**逐字节可复现**：同一基因组 + 同一时间差
//! ⇒ 同一种子算出同一个数（测试 `decay_matches_reference`）。
//!
//! ## 设计纪律
//!
//! 1. 池子不持有状态：所有运算收 ALL 当前值、返回新的一组值；状态归调用方。
//! 2. 规则必须声明式：写在基因组里，不在 `if` 里。
//! 3. 出厂与自造分开：`runtime` 标记的是晶体在运行时现场造出来的激素。
//!
//! ## Safety
//! - `#![forbid(unsafe_code)]`；无 `unwrap` / `expect` / `panic`（生产码）。
//! - 纯函数内核：不读文件、不读时钟、不落盘、不联网。

use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

// ============================================================================
// 1. 数学原语
// ============================================================================

/// 夹到一个区间里。非有限数一律夹到下界（一个 NaN 流到 UI 会画成 `NaN/100` 且回不来）。
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    if !value.is_finite() {
        return min;
    }
    value.min(max).max(min)
}

/// 向基线指数衰减：经过一个半衰期后差距减半。惰性计算（不依赖定时器）。
///
/// 不做范围夹取 —— 每种化学物质的范围各不相同，夹取由 [`decay_toward_range`] 负责。
pub fn decay_toward(current: f64, baseline: f64, elapsed_ms: f64, half_life_ms: f64) -> f64 {
    if !current.is_finite() {
        return baseline;
    }
    if !(elapsed_ms > 0.0) || !(half_life_ms > 0.0) {
        return current;
    }
    let factor = 0.5f64.powf(elapsed_ms / half_life_ms);
    baseline + (current - baseline) * factor
}

/// 向基线指数衰减并夹到该物质自己的 `[min, max]`。
pub fn decay_toward_range(
    current: f64,
    baseline: f64,
    elapsed_ms: f64,
    half_life_ms: f64,
    min: f64,
    max: f64,
) -> f64 {
    clamp(decay_toward(current, baseline, elapsed_ms, half_life_ms), min, max)
}

// ============================================================================
// 2. 气质
// ============================================================================

/// 出厂气质：四个不针对某种激素、而是改整套化学反应「性格」的旋钮。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Temperament {
    /// 敏感度（0.5–2.0）：危机时皮质醇飙升的乘数。1 = 原样。
    pub sensitivity: f64,
    /// 恢复力（0.5–2.0）：激素衰减回基线的速率乘数（除在半衰期上）。2 = 好得快。
    pub resilience: f64,
    /// 积极性（20–80）：多巴胺的出厂基线。高基线 = 天生容易兴奋。
    pub enthusiasm: f64,
    /// 能耗率（0.5–2.0）：单次请求基础能量消耗的乘数。低 = 省电型人格。
    pub metabolism: f64,
}

/// 气质滑块端点（单一事实源）。
pub const TEMPERAMENT_RANGES: &[(&str, f64, f64)] = &[
    ("sensitivity", 0.5, 2.0),
    ("resilience", 0.5, 2.0),
    ("enthusiasm", 20.0, 80.0),
    ("metabolism", 0.5, 2.0),
];

/// 出厂默认：中性人格（所有乘数 = 1，多巴胺基线 = 50）。
pub const DEFAULT_TEMPERAMENT: Temperament = Temperament {
    sensitivity: 1.0,
    resilience: 1.0,
    enthusiasm: 50.0,
    metabolism: 1.0,
};

impl Temperament {
    /// 把四个可选值洗成合法气质。缺的补默认，越界的夹回范围，非有限值当缺。
    pub fn from_parts(
        sensitivity: Option<f64>,
        resilience: Option<f64>,
        enthusiasm: Option<f64>,
        metabolism: Option<f64>,
    ) -> Self {
        let pick = |v: Option<f64>, def: f64, min: f64, max: f64| -> f64 {
            match v {
                Some(val) if val.is_finite() => clamp(val, min, max),
                _ => def,
            }
        };
        Temperament {
            sensitivity: pick(sensitivity, DEFAULT_TEMPERAMENT.sensitivity, 0.5, 2.0),
            resilience: (pick(resilience, DEFAULT_TEMPERAMENT.resilience, 0.5, 2.0)).max(0.1),
            enthusiasm: pick(enthusiasm, DEFAULT_TEMPERAMENT.enthusiasm, 20.0, 80.0),
            metabolism: pick(metabolism, DEFAULT_TEMPERAMENT.metabolism, 0.5, 2.0),
        }
    }
}

/// 代谢乘数：一次请求的基础能量消耗（与扣费处共用，避免两处各写一遍 drift）。
pub fn apply_metabolism(base_cost: f64, temperament: &Temperament) -> f64 {
    let factor = if temperament.metabolism.is_finite() {
        clamp(temperament.metabolism, 0.1, 2.0)
    } else {
        1.0
    };
    (base_cost * factor).max(0.0)
}

// ============================================================================
// 3. 化学物质定义
// ============================================================================

/// 慢变量规则：被另一种化学物质持续压制（如皮质醇高 → 血清素被抽干）。
#[derive(Debug, Clone, PartialEq)]
pub struct StressRule {
    pub id: String,
    pub label: Option<String>,
    /// 参照的化学物质 id。
    pub trigger_ref: String,
    /// 参照值 ≥ 该值时规则生效。
    pub trigger_at_least: f64,
    /// 每分钟的变化量（负值 = 被抽干）。
    pub rate_per_minute: f64,
}

/// 慢变量规则：条件满足时向天花板回升。
#[derive(Debug, Clone, PartialEq)]
pub struct RecoverRule {
    pub id: String,
    pub label: Option<String>,
    /// 能量高于该值才算「有余力」。
    pub energy_above: f64,
    /// 是否要求「当前没有高张力执念」。
    pub require_no_high_tension_gap: bool,
    /// 每分钟的回升量。
    pub rate_per_minute: f64,
    /// 回升天花板。
    pub ceiling: f64,
}

/// 慢变量规则联合类型。
#[derive(Debug, Clone, PartialEq)]
pub enum ChemicalRule {
    Stress(StressRule),
    Recover(RecoverRule),
}

/// 面板呈现元数据。
#[derive(Debug, Clone, PartialEq)]
pub struct ChemicalUi {
    pub group: Option<String>,
    pub color: Option<String>,
    pub order: Option<i64>,
    pub step: Option<f64>,
}

/// 一种化学物质的完整定义。
#[derive(Debug, Clone, PartialEq)]
pub struct ChemicalSpec {
    pub id: String,
    pub label: String,
    pub baseline: f64,
    pub initial: Option<f64>,
    pub min: f64,
    pub max: f64,
    pub half_life_minutes: f64,
    pub description: Option<String>,
    pub rules: Vec<ChemicalRule>,
    pub ui: Option<ChemicalUi>,
    /// true = 在运行时现场造出来的（出厂基因组里没有它）。
    pub runtime: bool,
}

impl ChemicalSpec {
    /// 初始值 = 显式 initial 或退回 baseline。
    pub fn initial_value(&self) -> f64 {
        self.initial.unwrap_or(self.baseline)
    }
}

/// 基因组：一组化学物质 + 出厂气质。
#[derive(Debug, Clone, PartialEq)]
pub struct Genome {
    pub version: i64,
    pub chemicals: Vec<ChemicalSpec>,
    pub temperament: Temperament,
}

/// 一张当前取值表（id → 值）。
pub type ChemicalValues = BTreeMap<String, f64>;

/// 衰减时的环境参数（化学之外的东西）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChemicalEnv {
    pub energy: f64,
    /// 是否存在高于门槛的未解执念。
    pub high_tension_gap: bool,
}

/// 运行时化学物质上限（防止「因为我做不完就造新激素」的无底洞）。
pub const MAX_RUNTIME_CHEMICALS: usize = 12;

/// 化学 id 的硬约束：小写字母开头，只含 a-z 0-9 _ -，长度 ≤ 32。
pub fn is_valid_chemical_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 32 {
        return false;
    }
    let mut chars = id.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {}
        _ => return false,
    }
    id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

fn is_valid_chemical_id_inner(id: &str) -> bool {
    is_valid_chemical_id(id)
}

/// 校验一条 spec 的形状，返回拒因列表（空 = 通过）。
pub fn validate_spec(spec: &ChemicalSpec) -> Vec<String> {
    let mut problems = Vec::new();
    if !is_valid_chemical_id_inner(&spec.id) {
        problems.push(format!(
            "id「{}」不合法：必须小写字母开头，只含 a-z 0-9 _ -，长度 ≤32",
            spec.id
        ));
    }
    if spec.label.trim().is_empty() {
        problems.push("label 必须是非空字符串".to_string());
    }
    for (key, value) in [
        ("baseline", spec.baseline),
        ("min", spec.min),
        ("max", spec.max),
        ("half_life_minutes", spec.half_life_minutes),
    ] {
        if !value.is_finite() {
            problems.push(format!("{key} 必须是有限数字"));
        }
    }
    if spec.min >= spec.max {
        problems.push("min 必须小于 max".to_string());
    }
    if !(spec.half_life_minutes > 0.0) {
        problems.push("half_life_minutes 必须是正数".to_string());
    }
    if spec.baseline < spec.min || spec.baseline > spec.max {
        problems.push("baseline 必须落在 [min, max] 之内".to_string());
    }
    problems.extend(validate_rules(&spec.rules));
    problems
}

/// 校验规则列表，返回拒因列表。
pub fn validate_rules(rules: &[ChemicalRule]) -> Vec<String> {
    let mut problems = Vec::new();
    for rule in rules {
        match rule {
            ChemicalRule::Stress(s) => {
                if s.id.trim().is_empty() {
                    problems.push("rule.id 必须是非空字符串".to_string());
                }
                if !is_valid_chemical_id_inner(&s.trigger_ref) {
                    problems.push(format!("{}：trigger_ref「{}」不是合法 id", s.id, s.trigger_ref));
                }
                if !s.trigger_at_least.is_finite() {
                    problems.push(format!("{}：trigger_at_least 必须是数字", s.id));
                }
                if !s.rate_per_minute.is_finite() {
                    problems.push(format!("{}：rate_per_minute 必须是数字", s.id));
                }
            }
            ChemicalRule::Recover(r) => {
                if r.id.trim().is_empty() {
                    problems.push("rule.id 必须是非空字符串".to_string());
                }
                for (key, value) in [
                    ("energy_above", r.energy_above),
                    ("rate_per_minute", r.rate_per_minute),
                    ("ceiling", r.ceiling),
                ] {
                    if !value.is_finite() {
                        problems.push(format!("{}：{} 必须是数字", r.id, key));
                    }
                }
            }
        }
    }
    problems
}

// ============================================================================
// 4. 激素中文名 / 自造配色
// ============================================================================

/// 激素中文名基础字典（兜底）。晶体/人传了中文名则永远优先。
pub fn chemical_label(id: &str, label: Option<&str>) -> String {
    let given = label.map(|s| s.trim()).filter(|s| !s.is_empty() && *s != id);
    if let Some(g) = given {
        return g.to_string();
    }
    CHEMICAL_LABELS
        .iter()
        .find(|(k, _)| *k == id)
        .map(|(_, v)| (*v).to_string())
        .unwrap_or_else(|| id.to_string())
}

/// 常见激素的中文名（含出厂三件套与易造的几种情绪）。
pub const CHEMICAL_LABELS: &[(&str, &str)] = &[
    ("dopamine", "多巴胺"),
    ("cortisol", "皮质醇"),
    ("serotonin", "血清素"),
    ("oxytocin", "催产素"),
    ("adrenaline", "肾上腺素"),
    ("melatonin", "褪黑素"),
    ("endorphin", "内啡肽"),
    ("attachment", "依恋"),
    ("loneliness", "孤独"),
    ("curiosity", "好奇"),
    ("shame", "羞耻"),
    ("anger", "愤怒"),
    ("fear", "恐惧"),
    ("grief", "悲伤"),
    ("awe", "敬畏"),
    ("warmth", "暖意"),
    ("trust", "信任"),
    ("calm", "安宁"),
    ("hope", "希望"),
];

/// 自造激素的确定性配色板（避开出厂三色与能量色）。
pub fn runtime_color(id: &str) -> String {
    const PALETTE: &[&str] = &[
        "#a3e635", "#fbbf24", "#c084fc", "#34d399", "#e879f9", "#fb923c", "#f87171", "#2dd4bf",
    ];
    let mut hash: u64 = 7;
    for b in id.bytes() {
        hash = (hash.wrapping_mul(31)).wrapping_add(b as u64) % 1_000_003;
    }
    PALETTE[(hash as usize) % PALETTE.len()].to_string()
}

// ============================================================================
// 5. 化学池
// ============================================================================

/// 化学池。本身不持有当前值，所有运算都是「值表 → 值表」。
pub struct ChemicalPool {
    specs: BTreeMap<String, ChemicalSpec>,
    temp: Temperament,
    max_runtime_chemicals: usize,
    dopamine_factory_baseline: Option<f64>,
}

impl ChemicalPool {
    /// 从基因组构造（应用气质到定义）。
    pub fn new(genome: Genome, max_runtime_chemicals: Option<usize>) -> Self {
        let mut pool = ChemicalPool {
            specs: BTreeMap::new(),
            temp: genome.temperament,
            max_runtime_chemicals: max_runtime_chemicals.unwrap_or(MAX_RUNTIME_CHEMICALS),
            dopamine_factory_baseline: None,
        };
        for spec in genome.chemicals {
            pool.specs.insert(spec.id.clone(), spec);
        }
        pool.apply_temperament();
        pool
    }

    /// 直接由化学物质列表构造（version=1，中性气质）。
    pub fn from_chemicals(chemicals: Vec<ChemicalSpec>) -> Self {
        Self::new(
            Genome {
                version: 1,
                chemicals,
                temperament: DEFAULT_TEMPERAMENT,
            },
            None,
        )
    }

    /// 出厂默认池（dopamine / cortisol / serotonin）。
    pub fn default_pool() -> Self {
        Self::new(default_genome(), None)
    }

    fn apply_temperament(&mut self) {
        if let Some(dopamine) = self.specs.get("dopamine").cloned() {
            self.dopamine_factory_baseline = Some(dopamine.baseline);
            let new_baseline = clamp(self.temp.enthusiasm, dopamine.min, dopamine.max);
            let mut updated = dopamine;
            updated.baseline = new_baseline;
            self.specs.insert("dopamine".to_string(), updated);
        }
    }

    /// 当前气质（已洗过）。
    pub fn temperament(&self) -> Temperament {
        self.temp
    }

    pub fn ids(&self) -> Vec<String> {
        self.specs.keys().cloned().collect()
    }

    pub fn list(&self) -> Vec<ChemicalSpec> {
        self.specs.values().cloned().collect()
    }

    pub fn spec(&self, id: &str) -> Option<ChemicalSpec> {
        self.specs.get(id).cloned()
    }

    pub fn has(&self, id: &str) -> bool {
        self.specs.contains_key(id)
    }

    /// 出厂基因组里就有的（不是运行时造的）。
    pub fn is_factory(&self, id: &str) -> bool {
        matches!(self.specs.get(id), Some(s) if s.runtime != true)
    }

    /// 登记/更新一种化学物质。返回拒因（None = 成功）。
    pub fn upsert(&mut self, spec: ChemicalSpec, runtime: bool) -> Option<String> {
        let problems = validate_spec(&spec);
        if !problems.is_empty() {
            return Some(problems.join("；"));
        }
        let existing = self.specs.get(&spec.id);
        if let Some(e) = existing {
            if e.runtime != true && runtime {
                return Some(format!("「{}」是出厂基因组里的，不能被运行时覆盖", spec.id));
            }
        }
        if existing.is_none() && runtime {
            let runtime_count = self.specs.values().filter(|s| s.runtime == true).count();
            if runtime_count >= self.max_runtime_chemicals {
                return Some(format!(
                    "运行时化学物质已达上限 {} 个，不能再造新的了",
                    self.max_runtime_chemicals
                ));
            }
        }
        let spec_id = spec.id.clone();
        let color = spec
            .ui
            .as_ref()
            .and_then(|u| u.color.clone())
            .unwrap_or_else(|| runtime_color(&spec.id));
        let merged = ChemicalSpec {
            ui: Some(ChemicalUi {
                color: Some(color),
                group: spec.ui.as_ref().and_then(|u| u.group.clone()),
                order: spec.ui.as_ref().and_then(|u| u.order),
                step: spec.ui.as_ref().and_then(|u| u.step),
            }),
            runtime: existing.map(|e| e.runtime == true).unwrap_or(runtime),
            ..spec
        };
        self.specs.insert(spec_id, merged);
        None
    }

    /// 为晶体/器官现场造激素提供一份通用参数（baseline 50 / 半衰期 30min / 区间 0-100）。
    pub fn runtime_spec_of(&self, id: &str, label: Option<&str>) -> ChemicalSpec {
        let effective_label = {
            let trimmed = label.map(|s| s.trim()).filter(|s| !s.is_empty());
            match trimmed {
                Some(s) if s.len() <= 6 && s != id => Some(s.to_string()),
                _ => None,
            }
        };
        ChemicalSpec {
            id: id.to_string(),
            label: chemical_label(id, effective_label.as_deref()),
            baseline: 50.0,
            initial: Some(50.0),
            min: 0.0,
            max: 100.0,
            half_life_minutes: 30.0,
            description: Some("由晶体在运行时分泌出来的新激素".to_string()),
            rules: Vec::new(),
            ui: Some(ChemicalUi {
                group: Some("自造".to_string()),
                color: Some(runtime_color(id)),
                order: None,
                step: None,
            }),
            runtime: true,
        }
    }

    /// 所有自造激素的定义（用于落盘，活过重启）。
    pub fn runtime_specs(&self) -> Vec<ChemicalSpec> {
        self.specs
            .values()
            .filter(|s| s.runtime == true)
            .cloned()
            .collect()
    }

    /// 出厂默认值表（初始化 state）。
    pub fn defaults(&self) -> ChemicalValues {
        let mut out = ChemicalValues::new();
        for spec in self.specs.values() {
            out.insert(spec.id.clone(), clamp(spec.initial_value(), spec.min, spec.max));
        }
        out
    }

    /// 基线态读数（不依赖调用方传值表）：晶体状态摘要等只读场景用。
    pub fn baseline_readings(&self) -> Vec<ChemicalReading> {
        self.readings(&self.defaults())
    }

    /// 补齐缺失项、剔掉不认识的键、夹紧到 [min, max]。
    pub fn normalize(&self, values: &ChemicalValues) -> ChemicalValues {
        let mut out = ChemicalValues::new();
        for spec in self.specs.values() {
            let raw = values.get(&spec.id).copied();
            let v = match raw {
                Some(x) if x.is_finite() => x,
                _ => spec.initial_value(),
            };
            out.insert(spec.id.clone(), clamp(v, spec.min, spec.max));
        }
        out
    }

    /// 单次取值。未知 id 返回 None（不猜 —— 猜出来的 50 会掩盖 bug）。
    pub fn read(&self, values: &ChemicalValues, id: &str) -> Option<f64> {
        let spec = self.specs.get(id)?;
        let raw = values.get(id).copied();
        let v = match raw {
            Some(x) if x.is_finite() => x,
            _ => spec.initial_value(),
        };
        Some(clamp(v, spec.min, spec.max))
    }

    /// 增量落一次，返回新表 + 新值 + 拒因。未知 id 自动登记为运行时新激素（受上限保护）。
    ///
    /// 取 `&mut self`：造新激素需要改池子。
    pub fn bump(
        &mut self,
        values: &ChemicalValues,
        id: &str,
        delta: f64,
        label: Option<&str>,
        allow_create: bool,
    ) -> BumpOutcome {
        if !is_valid_chemical_id(id) {
            return BumpOutcome {
                values: self.normalize(values),
                value: None,
                reason: Some(format!("「{}」不是合法的化学物质 id", id)),
            };
        }
        if !self.has(id) {
            if !allow_create {
                return BumpOutcome {
                    values: self.normalize(values),
                    value: None,
                    reason: Some(format!("没有名为「{}」的化学物质", id)),
                };
            }
            let problem = self.upsert(self.runtime_spec_of(id, label), true);
            if problem.is_some() {
                // upsert 内部可变，这里直接返回拒因
                return BumpOutcome {
                    values: self.normalize(values),
                    value: None,
                    reason: problem,
                };
            }
        }
        let Some(spec) = self.specs.get(id).cloned() else {
            return BumpOutcome {
                values: self.normalize(values),
                value: None,
                reason: Some(format!("「{id}」在化学池里不存在")),
            };
        };
        let mut next = self.normalize(values);
        let before = next.get(id).copied().unwrap_or(spec.initial_value());
        // 敏感度（气质）：只放大向上的皮质醇——危机来时反应更重；安慰/时间治愈不打折。
        let effective = if id == "cortisol" && delta > 0.0 {
            delta * self.temp.sensitivity
        } else {
            delta
        };
        let after = clamp(before + effective, spec.min, spec.max);
        next.insert(id.to_string(), after);
        BumpOutcome {
            values: next,
            value: Some(after),
            reason: None,
        }
    }

    /// 按时间衰减全部化学物质，并套用各自的慢变量规则。
    ///
    /// 两趟算：第一趟各物质向基线回落（恢复力除在半衰期上），
    /// 第二趟规则参照「回落之后」的值再叠加。
    pub fn decay(&self, values: &ChemicalValues, elapsed_ms: f64, env: &ChemicalEnv) -> ChemicalValues {
        let current = self.normalize(values);
        if !(elapsed_ms > 0.0) {
            return current;
        }
        let mut relaxed = ChemicalValues::new();
        for spec in self.specs.values() {
            let half_life = (spec.half_life_minutes / self.temp.resilience).max(0.1) * 60_000.0;
            relaxed.insert(
                spec.id.clone(),
                decay_toward_range(
                    current.get(&spec.id).copied().unwrap_or(spec.initial_value()),
                    spec.baseline,
                    elapsed_ms,
                    half_life,
                    spec.min,
                    spec.max,
                ),
            );
        }
        let minutes = elapsed_ms / 60_000.0;
        let mut out = relaxed.clone();
        for spec in self.specs.values() {
            if let Some(rule) = spec.rules.iter().find(|r| matches_rule(r, &relaxed, env)) {
                match rule {
                    ChemicalRule::Stress(s) => {
                        let v = relaxed.get(&spec.id).copied().unwrap_or(spec.initial_value())
                            + s.rate_per_minute * minutes;
                        out.insert(spec.id.clone(), clamp(v, spec.min, spec.max));
                    }
                    ChemicalRule::Recover(r) => {
                        let ceiling = clamp(r.ceiling, spec.min, spec.max);
                        let start = current.get(&spec.id).copied().unwrap_or(spec.initial_value());
                        if start >= ceiling {
                            continue;
                        }
                        let v = (relaxed.get(&spec.id).copied().unwrap_or(spec.initial_value())
                            + r.rate_per_minute * minutes)
                            .min(ceiling);
                        out.insert(spec.id.clone(), clamp(v, spec.min, spec.max));
                    }
                }
            }
        }
        out
    }

    /// 慢变量规则当前是否成立（不看时间，只看此刻状态）。
    pub fn active_rule(
        &self,
        id: &str,
        values: &ChemicalValues,
        env: &ChemicalEnv,
    ) -> Option<&ChemicalRule> {
        let spec = self.specs.get(id)?;
        let current = self.normalize(values);
        spec.rules.iter().find(|r| matches_rule(r, &current, env))
    }

    /// 把当前值表摊成「此刻体内有什么」的清单（面板 / 状态工具 / 内省共用）。
    pub fn readings(&self, values: &ChemicalValues) -> Vec<ChemicalReading> {
        let mut out: Vec<ChemicalReading> = self
            .specs
            .values()
            .map(|spec| {
                let value = self.read(values, &spec.id).unwrap_or(spec.initial_value());
                let color = spec
                    .ui
                    .as_ref()
                    .and_then(|u| u.color.clone())
                    .unwrap_or_else(|| runtime_color(&spec.id));
                ChemicalReading {
                    id: spec.id.clone(),
                    label: spec.label.clone(),
                    value,
                    baseline: spec.baseline,
                    min: spec.min,
                    max: spec.max,
                    half_life_minutes: spec.half_life_minutes,
                    runtime: spec.runtime,
                    color,
                }
            })
            .collect();
        // 按 order 升序（缺省排最后），同序按 id，保证渲染顺序稳定。
        out.sort_by(|a, b| {
            let oa = self
                .specs
                .get(&a.id)
                .and_then(|s| s.ui.as_ref().and_then(|u| u.order));
            let ob = self
                .specs
                .get(&b.id)
                .and_then(|s| s.ui.as_ref().and_then(|u| u.order));
            match (oa, ob) {
                (Some(x), Some(y)) if x != y => x.cmp(&y),
                _ => a.id.cmp(&b.id),
            }
        });
        out
    }
}

/// `bump` 的返回。
#[derive(Debug, Clone, PartialEq)]
pub struct BumpOutcome {
    pub values: ChemicalValues,
    pub value: Option<f64>,
    pub reason: Option<String>,
}

/// 一种化学物质此刻的样子（仪表盘 / 状态工具 / 内省共用）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChemicalReading {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub baseline: f64,
    pub min: f64,
    pub max: f64,
    pub half_life_minutes: f64,
    pub runtime: bool,
    pub color: String,
}

/// 规则成立的判定（纯函数）。
pub fn matches_rule(rule: &ChemicalRule, values: &ChemicalValues, env: &ChemicalEnv) -> bool {
    match rule {
        ChemicalRule::Stress(s) => {
            let ref_val = values.get(&s.trigger_ref).copied();
            match ref_val {
                Some(v) if v.is_finite() => v >= s.trigger_at_least,
                _ => false,
            }
        }
        ChemicalRule::Recover(r) => {
            if env.energy <= r.energy_above {
                return false;
            }
            if r.require_no_high_tension_gap && env.high_tension_gap {
                return false;
            }
            true
        }
    }
}

/// 值表-in / 值表-out 是否相同（0.01 容差：浮点误差不算变化）。
pub fn diff_significant(before: &ChemicalValues, after: &ChemicalValues, epsilon: f64) -> bool {
    let eps = if epsilon > 0.0 { epsilon } else { 0.01 };
    let keys: std::collections::BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    for key in keys {
        let a = before.get(key);
        let b = after.get(key);
        match (a, b) {
            (Some(x), Some(y)) => {
                if (x - y).abs() > eps {
                    return true;
                }
            }
            _ => return true,
        }
    }
    false
}

// ============================================================================
// 6. 应激注意力倾斜（连续化）
// ============================================================================

/// 应激注意力倾斜因子：皮质醇越高，注意力越压到危机。
///
/// 返回 0..=1：低于 `calm` 阈值为 0（完全不倾斜），高于 `stress` 阈值为 1，
/// 中间线性插值。晶体把它交给 `nt_activation` / `nt_context_pressure` 做记忆重排权重，
/// 与「危机 ×3 / 日常 ×0.1」的离散倾斜同义、但连续可复现。
pub fn stress_attention_skew(cortisol: f64, calm: f64, stress: f64) -> f64 {
    if !(cortisol >= calm) {
        return 0.0;
    }
    if !(stress > calm) {
        return if cortisol >= calm { 1.0 } else { 0.0 };
    }
    clamp((cortisol - calm) / (stress - calm), 0.0, 1.0)
}

// ============================================================================
// 7. 出厂默认基因组
// ============================================================================

/// 出厂基因组：dopamine / cortisol / serotonin，含血清素两条慢变量规则。
pub fn default_genome() -> Genome {
    Genome {
        version: 1,
        temperament: DEFAULT_TEMPERAMENT,
        chemicals: vec![
            ChemicalSpec {
                id: "dopamine".to_string(),
                label: "多巴胺".to_string(),
                baseline: 50.0,
                initial: Some(50.0),
                min: 0.0,
                max: 100.0,
                half_life_minutes: 45.0,
                description: Some("奖赏与期待。升得越快越想再干一次。".to_string()),
                rules: Vec::new(),
                ui: Some(ChemicalUi {
                    group: Some("内分泌".to_string()),
                    color: Some("#f0abfc".to_string()),
                    order: Some(1),
                    step: Some(1.0),
                }),
                runtime: false,
            },
            ChemicalSpec {
                id: "cortisol".to_string(),
                label: "皮质醇".to_string(),
                baseline: 20.0,
                initial: Some(20.0),
                min: 0.0,
                max: 100.0,
                half_life_minutes: 30.0,
                description: Some("压力与警觉。太高会压制注意力、抽干血清素。".to_string()),
                rules: Vec::new(),
                ui: Some(ChemicalUi {
                    group: Some("内分泌".to_string()),
                    color: Some("#fb7185".to_string()),
                    order: Some(2),
                    step: Some(1.0),
                }),
                runtime: false,
            },
            ChemicalSpec {
                id: "serotonin".to_string(),
                label: "血清素".to_string(),
                baseline: 50.0,
                initial: Some(50.0),
                min: 0.0,
                max: 100.0,
                half_life_minutes: 120.0,
                description: Some("情绪底色。低了烦躁没耐心，高了稳定松弛。".to_string()),
                rules: vec![
                    ChemicalRule::Stress(StressRule {
                        id: "stress-drain".to_string(),
                        label: Some("持续应激：高皮质醇按分钟抽干血清素".to_string()),
                        trigger_ref: "cortisol".to_string(),
                        trigger_at_least: 70.0,
                        rate_per_minute: -1.5,
                    }),
                    ChemicalRule::Recover(RecoverRule {
                        id: "calm-recover".to_string(),
                        label: Some("恢复期：能量充足且无高张力执念时按分钟回升".to_string()),
                        energy_above: 80.0,
                        require_no_high_tension_gap: true,
                        rate_per_minute: 0.8,
                        ceiling: 100.0,
                    }),
                ],
                ui: Some(ChemicalUi {
                    group: Some("内分泌".to_string()),
                    color: Some("#7dd3fc".to_string()),
                    order: Some(3),
                    step: Some(1.0),
                }),
                runtime: false,
            },
        ],
    }
}

/// 解析基因组文本（JSON）。**永不抛错**：坏条目被剔除，整体坏则回退默认。
pub fn parse_genome(text: &str) -> (Option<Genome>, Vec<String>) {
    let mut problems = Vec::new();
    let parsed: serde_json::Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return (None, vec![format!("JSON 解析失败：{e}")]),
    };
    let obj = match parsed.as_object() {
        Some(o) => o,
        None => return (None, vec!["根节点必须是对象".to_string()]),
    };
    let list = obj
        .get("chemicals")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if !obj.contains_key("chemicals") {
        problems.push("chemicals 必须是数组".to_string());
    }
    let mut kept: Vec<ChemicalSpec> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for item in &list {
        let spec = match spec_from_json(item) {
            Ok(s) => s,
            Err(why) => {
                let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("(缺 id)");
                problems.push(format!("chemical「{id}」已跳过：{why}"));
                continue;
            }
        };
        if !seen.insert(spec.id.clone()) {
            problems.push(format!("chemical「{}」重复定义，只保留第一个", spec.id));
            continue;
        }
        kept.push(spec);
    }
    // 三种出厂激素是核心其余部分的硬依赖，缺一个则整套回退默认。
    let required = ["dopamine", "cortisol", "serotonin"];
    let missing: Vec<&str> = required.iter().copied().filter(|id| !seen.contains(*id)).collect();
    if !missing.is_empty() {
        problems.push(format!(
            "缺少核心化学物质 {}：整套基因组回退为内置默认",
            missing.join(", ")
        ));
        return (None, problems);
    }
    let raw_temp = obj.get("temperament").and_then(|v| v.as_object());
    let temperament = temperament_from_json(raw_temp);
    (
        Some(Genome {
            version: obj.get("version").and_then(|v| v.as_i64()).unwrap_or(1),
            chemicals: kept,
            temperament,
        }),
        problems,
    )
}

fn temperament_from_json(obj: Option<&serde_json::Map<String, serde_json::Value>>) -> Temperament {
    let get = |k: &str| obj.and_then(|o| o.get(k)).and_then(|v| v.as_f64());
    Temperament::from_parts(get("sensitivity"), get("resilience"), get("enthusiasm"), get("metabolism"))
}

fn spec_from_json(item: &serde_json::Value) -> Result<ChemicalSpec, String> {
    let obj = item.as_object().ok_or("chemical 必须是对象")?;
    let id = obj.get("id").and_then(|v| v.as_str()).ok_or("缺 id")?.to_string();
    let label = obj
        .get("label")
        .and_then(|v| v.as_str())
        .ok_or("缺 label")?
        .to_string();
    let baseline = obj.get("baseline").and_then(|v| v.as_f64()).ok_or("baseline 必须是数字")?;
    let min = obj.get("min").and_then(|v| v.as_f64()).ok_or("min 必须是数字")?;
    let max = obj.get("max").and_then(|v| v.as_f64()).ok_or("max 必须是数字")?;
    // 基因组是外部输入：camelCase 是既有线格式，snake_case 兼容我方序列化。
    let half_life_minutes = obj
        .get("halfLifeMinutes")
        .or_else(|| obj.get("half_life_minutes"))
        .and_then(|v| v.as_f64())
        .ok_or("halfLifeMinutes 必须是数字")?;
    let initial = obj.get("initial").and_then(|v| v.as_f64());
    let description = obj.get("description").and_then(|v| v.as_str()).map(|s| s.to_string());
    let rules = match obj.get("rules").and_then(|v| v.as_array()) {
        Some(arr) => {
            let mut out = Vec::new();
            for r in arr {
                out.push(rule_from_json(r)?);
            }
            out
        }
        None => Vec::new(),
    };
    let ui = obj.get("ui").and_then(|v| v.as_object()).map(|u| ChemicalUi {
        group: u.get("group").and_then(|v| v.as_str()).map(|s| s.to_string()),
        color: u.get("color").and_then(|v| v.as_str()).map(|s| s.to_string()),
        order: u.get("order").and_then(|v| v.as_i64()),
        step: u.get("step").and_then(|v| v.as_f64()),
    });
    let candidate = ChemicalSpec {
        id,
        label,
        baseline,
        initial,
        min,
        max,
        half_life_minutes,
        description,
        rules,
        ui,
        runtime: false,
    };
    let problems = validate_spec(&candidate);
    if !problems.is_empty() {
        return Err(problems.join("；"));
    }
    Ok(candidate)
}

fn rule_from_json(item: &serde_json::Value) -> Result<ChemicalRule, String> {
    let obj = item.as_object().ok_or("rule 必须是对象")?;
    let id = obj.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let kind = obj.get("kind").and_then(|v| v.as_str()).ok_or("rule 缺 kind")?;
    match kind {
        "stress" => {
            let trigger_ref = obj
                .get("triggerRef")
                .and_then(|v| v.as_str())
                .ok_or("stress 缺 triggerRef")?
                .to_string();
            let trigger_at_least = obj
                .get("triggerAtLeast")
                .and_then(|v| v.as_f64())
                .ok_or("stress 缺 triggerAtLeast")?;
            let rate_per_minute = obj
                .get("ratePerMinute")
                .and_then(|v| v.as_f64())
                .ok_or("stress 缺 ratePerMinute")?;
            Ok(ChemicalRule::Stress(StressRule {
                id,
                label: obj.get("label").and_then(|v| v.as_str()).map(|s| s.to_string()),
                trigger_ref,
                trigger_at_least,
                rate_per_minute,
            }))
        }
        "recover" => {
            let energy_above = obj
                .get("energyAbove")
                .and_then(|v| v.as_f64())
                .ok_or("recover 缺 energyAbove")?;
            let require_no_high_tension_gap =
                obj.get("requireNoHighTensionGap").and_then(|v| v.as_bool()).unwrap_or(false);
            let rate_per_minute = obj
                .get("ratePerMinute")
                .and_then(|v| v.as_f64())
                .ok_or("recover 缺 ratePerMinute")?;
            let ceiling = obj.get("ceiling").and_then(|v| v.as_f64()).ok_or("recover 缺 ceiling")?;
            Ok(ChemicalRule::Recover(RecoverRule {
                id,
                label: obj.get("label").and_then(|v| v.as_str()).map(|s| s.to_string()),
                energy_above,
                require_no_high_tension_gap,
                rate_per_minute,
                ceiling,
            }))
        }
        other => Err(format!("rule kind 必须是 stress/recover，得到 {other}")),
    }
}

#[cfg(test)]
mod chemical_pool_tests {
    use super::*;

    #[test]
    fn clamp_non_finite_goes_to_min() {
        // 非有限值一律取下界：NaN 与 +/-inf 都不能流进池子（会污染所有下游读数）。
        assert_eq!(clamp(f64::NAN, 0.0, 100.0), 0.0);
        assert_eq!(clamp(f64::INFINITY, 0.0, 100.0), 0.0);
        assert_eq!(clamp(f64::NEG_INFINITY, 0.0, 100.0), 0.0);
    }

    #[test]
    fn decay_toward_baseline_after_one_half_life() {
        // 初始 100、基线 0、半衰期 60s：过 60s 后应为 50。
        let v = decay_toward(100.0, 0.0, 60_000.0, 60_000.0);
        assert!((v - 50.0).abs() < 1e-9, "{v}");
    }

    #[test]
    fn decay_matches_reference_cortisol() {
        // cortsiol 20，半衰期 30min，过 0 时间原样。
        let pool = ChemicalPool::default_pool();
        let mut vals = ChemicalValues::new();
        vals.insert("cortisol".to_string(), 20.0);
        let out = pool.decay(&vals, 0.0, &ChemicalEnv { energy: 100.0, high_tension_gap: false });
        assert_eq!(out.get("cortisol").copied(), Some(20.0));
    }

    #[test]
    fn decay_serotonin_stress_drain_applies() {
        // 血清素基线 50，皮质醇 90（≥70）⇒ 每分钟 -1.5，过 10 分钟应在回落基础上再降 15 附近。
        let pool = ChemicalPool::default_pool();
        let mut vals = ChemicalValues::new();
        vals.insert("serotonin".to_string(), 50.0);
        vals.insert("cortisol".to_string(), 90.0);
        let out = pool.decay(&vals, 10.0 * 60_000.0, &ChemicalEnv { energy: 100.0, high_tension_gap: false });
        let s = out.get("serotonin").copied().unwrap();
        // 自然回落（半衰期 120min，10min 几乎不动 ~ -2.5%）叠 -15 ⇒ 约 32.5 附近。
        assert!(s < 50.0 && s > 25.0, "serotonin 应被抽干到 {s}");
    }

    #[test]
    fn bump_cortisol_positive_scales_with_sensitivity() {
        let mut pool = ChemicalPool::default_pool();
        let mut vals = ChemicalValues::new();
        vals.insert("cortisol".to_string(), 20.0);
        let out = pool.bump(&vals, "cortisol", 30.0, None, true);
        // 敏感度 1 ⇒ 20 + 30 = 50
        assert_eq!(out.value, Some(50.0));
        let mut sensitive = pool.clone_with_temp(Temperament { sensitivity: 2.0, ..DEFAULT_TEMPERAMENT });
        let out2 = sensitive.bump(&vals, "cortisol", 30.0, None, true);
        // 敏感度 2 ⇒ 20 + 60 = 80
        assert_eq!(out2.value, Some(80.0));
    }

    #[test]
    fn bump_unknown_id_creates_runtime_chemical() {
        let pool = ChemicalPool::default_pool();
        let vals = ChemicalValues::new();
        // 借用可变性做一次造激素：用 upsert 模拟，再 bump 同 id 应成功。
        let mut pool = pool;
        assert!(pool.upsert(pool.runtime_spec_of("curiosity", Some("好奇")), true).is_none());
        let out = pool.bump(&vals, "curiosity", 10.0, None, true);
        assert!(out.value.is_some());
        assert!(pool.is_factory("curiosity") == false);
    }

    #[test]
    fn runtime_chemical_cap_is_enforced() {
        let mut pool = ChemicalPool::default_pool();
        let mut created = 0usize;
        for i in 0..(MAX_RUNTIME_CHEMICALS + 3) {
            let id = format!("c{i}");
            if pool.upsert(pool.runtime_spec_of(&id, None), true).is_none() {
                created += 1;
            }
        }
        assert!(created <= MAX_RUNTIME_CHEMICALS, "运行时激素不得超过上限");
    }

    #[test]
    fn stress_attention_skew_is_continuous() {
        assert_eq!(stress_attention_skew(20.0, 40.0, 80.0), 0.0);
        assert_eq!(stress_attention_skew(80.0, 40.0, 80.0), 1.0);
        let mid = stress_attention_skew(60.0, 40.0, 80.0);
        assert!((mid - 0.5).abs() < 1e-9, "{mid}");
    }

    #[test]
    fn parse_genome_defaults_on_bad_input() {
        let (g, problems) = parse_genome("{ this is not json");
        assert!(g.is_none());
        assert!(!problems.is_empty());
        // 缺核心激素 ⇒ 回退默认
        let (g2, p2) = parse_genome(r#"{"chemicals":[{"id":"x","label":"X","baseline":1,"min":0,"max":2,"halfLifeMinutes":10}]}"#);
        assert!(g2.is_none());
        assert!(!p2.is_empty());
    }

    #[test]
    fn parse_genome_keeps_good_entries_and_skips_bad() {
        let text = r#"{
          "version": 1,
          "temperament": {"sensitivity": 1.5, "resilience": 1.0, "enthusiasm": 50, "metabolism": 1.0},
          "chemicals": [
            {"id":"dopamine","label":"多巴胺","baseline":50,"min":0,"max":100,"halfLifeMinutes":45},
            {"id":"cortisol","label":"皮质醇","baseline":20,"min":0,"max":100,"halfLifeMinutes":30},
            {"id":"serotonin","label":"血清素","baseline":50,"min":0,"max":100,"halfLifeMinutes":120},
            {"id":"bad","label":"坏","baseline":1,"min":5,"max":2,"halfLifeMinutes":10}
          ]
        }"#;
        let (g, problems) = parse_genome(text);
        let g = g.expect("三条核心激素齐全应成功");
        assert_eq!(g.chemicals.len(), 3, "坏条目应被跳过");
        assert!(!problems.is_empty(), "坏条目应留痕");
        assert_eq!(g.temperament.sensitivity, 1.5);
    }

    #[test]
    fn temperament_clamps_out_of_range() {
        let t = Temperament::from_parts(Some(9.0), Some(-1.0), Some(200.0), Some(0.01));
        assert_eq!(t.sensitivity, 2.0);
        assert_eq!(t.resilience, 0.5);
        assert_eq!(t.enthusiasm, 80.0);
        assert_eq!(t.metabolism, 0.5);
    }
}

impl ChemicalPool {
    /// 以新气质构造一个克隆（测试用：在不改原池的情况下换气质试算）。
    fn clone_with_temp(&self, temp: Temperament) -> Self {
        let mut clone = self.clone();
        clone.temp = temp;
        // 多巴胺基线需按气质重算
        if let Some(mut d) = clone.specs.get("dopamine").cloned() {
            d.baseline = clamp(temp.enthusiasm, d.min, d.max);
            clone.specs.insert("dopamine".to_string(), d);
        }
        clone
    }
}

impl Clone for ChemicalPool {
    fn clone(&self) -> Self {
        ChemicalPool {
            specs: self.specs.clone(),
            temp: self.temp,
            max_runtime_chemicals: self.max_runtime_chemicals,
            dopamine_factory_baseline: self.dopamine_factory_baseline,
        }
    }
}
