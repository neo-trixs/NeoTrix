//! **合成器（synthesize）+ `Hole` 报告**（ADR §4.5.4）。
//!
//! # 这个模块回答唯一一个问题
//!
//! 给定一个**目标签名**（`A -> B`），在能力基 `(P, L)` 上**反向**找出一项，
//! 使它的签名与目标一致；找不到时给出**结构化缺口**（`Hole`），
//! 而不是「加一个模块」（ADR §4.5.4：找不到 ⇒ 报 `Hole`；§4.5.5：默认拒绝）。
//!
//! # ADR §4.5.4 的伪码 → 本实现的对照
//!
//! ```text
//! synthesize(goal G: A→B, budget, trust):
//!   1. typecheck(G)                    → parse_goal + 目标必须可解析（见下「权威在哪」）
//!   2. backward search from B to A over L, bounded depth
//!      cost = description_length(t) + latency(t) + risk(t)
//!   3. if found: return (t, proof/evidence)
//!   4. if not: return Hole(missing primitive/law)
//! ```
//!
//! # 权威在哪（**本模块最重要的一条纪律**）
//!
//! 搜索用的类型推断是**本模块自己写的**（类型串解析 + 合一），因为核内类型
//! 检查器 [`nt_term`] 的类型解析器是**私有**的，而反向代入必须拿到**结构化**
//! 的类型（见「为什么不复用核内的类型解析」）。
//!
//! 但**每一个候选项都必须再过一遍核内的类型检查器**
//! （[`nt_term::typecheck_term`]，目标签名也一起给）⇒ **合法性只由核内判定**。
//! ⇒ 本模块的类型解析即使有偏差，也只可能**少找**候选，**不可能**放进一个
//! 非法项（fail-closed 的方向是对的：搜索可以漏，验收不能松）。
//!
//! # 为什么不复用核内的类型解析
//!
//! [`nt_term::Ty`] 是公开类型，但**类型串的解析入口不是公开的**
//! （`nt_term::parse_ty` 是私有函数；公开面只有「拿类型检查器顺带解析目标」）。
//! 而合成器要做的是**反向代入**：把 law 签名的**结果侧**与目标合一，
//! 再把得到的要求**代换**回 law 的各参数侧 ⇒ 必须拿到结构化的类型树。
//! ⇒ 本模块自带一个**只够用**的解析器（类型变量 / 具体类型 / 箭头 / 元组 / 族），
//! 语义**逐条对齐**核内的三种语境（law 形参一律变量 / primitive 契约一律具体 /
//! 目标侧按基里出现过的具体类型名判定）。
//!
//! **代价（如实记账）**：两份解析器可能漂移 ⇒ 漂移的后果被上面那条纪律兜住
//! （只影响「找不找得到」，不影响「收不收进来」）。
//!
//! # 三个必须说清的口径
//!
//! ## ① 成本公式（ADR §4.5.4 的原文）
//!
//! ```text
//! cost(t) = description_length(t) + latency(t) + risk(t)
//! ```
//!
//! - `description_length(t)`：用 [`nt_term::description_length`]（口径见核内文档 ②：
//!   叶子 = 1，内部节点 = 1 + 子项长度之和）。
//! - `latency(t)` = 项内**每个 primitive 出现**的 `cost.latency_ms` 求和
//!   （**按出现次数**计：串两次 100ms 的 primitive 就是 200ms）。
//!   数字来自基台账 [`CostLedger`]，**不在 Rust 里硬编码**。
//! - `risk(t)` = 项内出现的**去重效果种类**的权重之和（见下表）。
//!
//! **单位口径（如实记账）**：三项单位不同（节点数 / 毫秒 / 权重点），
//! ADR 直接相加 ⇒ 本实现**照抄 ADR 的加法**，但它是一个**排序启发式**，
//! 不是物理量。排序主键 = `(总成本, 描述长度, 项文本)`：
//! 总成本相同时**描述长度优先**（ADR：优先短项，防止「能跑但臃肿」），
//! 再相同则按项文本定序（保证结果可复现）。
//!
//! ## ② 风险权重（**本模块的口径常量**，台账里没有这个字段）
//!
//! | 效果种类 | 权重 | 为什么 |
//! |---|---|---|
//! | `pure` | 0 | 无世界副作用 |
//! | `read` / `observe` / `clock` | 1 | 只读世界状态，可回放 |
//! | `wait` / `random` | 2 | 引入时序 / 不可复现性 |
//! | `call` / `emit` | 3 | 触碰外部系统 / 对外发消息 |
//! | `write` | 4 | 改世界状态（不可回滚最难） |
//!
//! 风险按**种类去重**求和（不是按出现次数）：风险是「触碰了哪几类世界副作用」
//! 的性质，次数效应由 `latency` 承担。
//!
//! ## ③ 边界与「不可达 vs 预算不足」
//!
//! 搜索有三道边界：**深度**（默认 3）、**描述长度预算**（默认 64）、
//! **展开数上限**（默认 512，防组合爆炸）。
//!
//! 三道边界的**可信度不一样**（如实记账）：
//!
//! - **描述长度预算**：**可靠**。描述长度对组合单调（`len(组合) = 1 + Σ len(子)`）
//!   ⇒ 子项超预算 ⇒ 任何含它的组合也超预算 ⇒ 这一刀确实切到了真解。
//! - **展开数上限**：**可靠**（撞上限 ⇒ 没穷尽 ⇒ 保守记「预算不足」）。
//! - **深度**：**不可靠**，必须用**经验判据**：深度上限切没切到真解，局部看不出来
//!   （子需求可解 ≠ 父链可通）⇒ 本实现**再加一层深度重搜一遍**：
//!   加层后有解 ⇒ 深度上限切掉了真解 ⇒ [`Verdict::LimitReached`]（并把那个更深的
//!   解写进 notes，调用方可直接用）；加层后仍无解 ⇒ [`Verdict::Unreachable`]
//!   （这**不等于**数学意义上的不可达，报告里如实写明）。
//!
//! **这两者必须分开**，否则会把「预算太小」误报成「能力不存在」。
//!
//! ## ④ 剪枝（**可证的投影不变式**）
//!
//! 每条 law 的结果签名的**输入侧 / 输出侧**都是它**某个操作数**对应侧的投影
//! （`l.seq` 的结果输入 = 第 1 个操作数的输入；`l.lift` 的结果 = 操作数本身；…）
//! ⇒ 一个项的输入/输出类型**最终一定来自某个 primitive 的契约**。
//! ⇒ 需求的一端若是**具体类型**且**没有任何 primitive** 接得上 ⇒ 整棵子树
//! 必然无解 ⇒ 可以剪枝。
//!
//! 这条剪枝是**可证的**（不是启发式），它把「死胡同」从搜索空间里剔掉
//! （否则一个不可达目标能把展开预算烧光，报告还会误判成「预算不足」）。
//! 剪枝发生时**如实记一笔**（`Hole` 报告的 notes + 缺口分类）。
//!
//! # 已知缺口（如实记账，不隐藏）
//!
//! - **`trust` 未参与决策**：ADR 的伪码有 `trust` 参数，但没定义它的语义
//!   ⇒ 本实现只把它**记账**进报告，不据此调整搜索范围（凭空发明语义比不实现更危险）。
//! - **law 方向不全**：本实现覆盖核内 9 条法则的**全部**参数形状，但
//!   `bind` 的第二操作数（替换项 `θ`）**合成不出来**（基里的 primitive 全是
//!   函数，产不出「值」）⇒ 报 `MissingSubstitution` 缺口，不假装能合成。
//! - **族（`compress`）只做类型级拼装**：反合一的**收益证明**
//!   （ADR §4.5.3 的 `description_length_gain`）核内检查器也核不了
//!   （项语法没有槽位）⇒ 合成出的 `compress` 项带一条「未核验前置」说明。
//! - **类型族多态未实现**：目标是**单个**签名，合成器不做「一族签名的参数化项」
//!   （`compress` 的真正价值所在）。
//! - **风险/延迟是静态台账值**：不建模运行期争用、重试与并发。
//! - **没有分支限界（branch & bound）**：搜索是**枚举**而非**带 incumbent 的剪枝**
//!   ⇒ 目标可达但候选很多时，仍会枚举较多组合（靠展开数上限兜底）。
//!   ⇒ 「最优解」的保证只在**枚举完整**时成立（撞上展开上限时不再保证最优）。
//! - **`l.lift` 不剪枝**（它不改变签名 ⇒ 对最优解无用，但本实现仍会枚举它
//!   ⇒ 候选列表里会出现 `lift(...)` 形态的更长项）。
//!
//! # 切片落格链（幻方台账 → 目标 → `implements`）
//!
//! 本模块除「给一个目标签名」外，还多一条入口：
//! [`synthesize_slice`] —— 目标**来自幻方台账的切片契约**（`contract.slices`），
//! 产物**自带机器生成的 `implements` 声明**（契约端口取自格，切片 id 取自切片）。
//! 口径与取舍见本文件「幻方台账 → 切片目标 → `implements` 声明」一节。
//!
//! 这条链上的**已知缺口（如实记账）**：
//!
//! - **投影是名字级的**：契约串的**字段结构不被解析**
//!   （项语言里没有记录类型）⇒ 同名不同形的记录会被当成同一个类型
//!   ⇒ **语义等价仍需人读**（静态可核的只有结构）。
//! - **核内那一关在切片类型名上更松**：核内 Goal 语境把「基里没声明过的名字」
//!   当变量 ⇒ 切片契约投影出来的两个类型名在核内不是具体类型
//!   ⇒ 收紧由**本模块**的搜索判据承担（更严 ⇒ 只可能少找，不可能放进非法项）。
//! - **机器生成的是清单的「项 + 契约 + implements + 坐标」这一层**：
//!   `pipeline`（真正的行为）、`selftest`、`fallback`、`cache`、`cost`、
//!   `source_refs`、`license` 与**实例端口** `provides` **都不是合成器能产的**。
//! - **落格声明 ≠ 语义等价**：机器生成的 `implements` 只声明
//!   「这个实现被指派为这个切片的覆盖者」⇒ 该实现**是否真的实现了该切片的行为**
//!   由 recipe 的 selftest + 单测 + 人读负责（ADR §4.8 已知缺口 ③ 同款）。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::nt_term::{self, Basis, Term, Ty};

// ─── 成本台账（真源 = config/capability-basis.json） ─────────────────────

/// 基台账里一个 primitive 的**成本条目**。
///
/// 为什么单独投影一份：核内 [`Basis`] 的 `Primitive` 只投影 `id/kind/contract`
/// （**不含成本**）⇒ 合成器要算 ADR 的 `latency(t)` 就必须再读一次**同一个**
/// 台账文件。两处读同一个文件 ⇒ 漂移风险由一道门兜住
/// （测试「成本台账与基台账的 primitive 集合必须一致」）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerEntry {
    /// primitive 全局 id（如 `p.pure.kernel`）。
    pub id: String,
    /// 世界接口种类（风险权重的输入）。
    pub kind: String,
    /// 台账声明的延迟（毫秒）。
    pub latency_ms: u64,
    /// 台账声明的 token 消耗（记账用；本轮不参与成本公式）。
    pub tokens: u64,
}

/// **成本台账**：primitive id → 成本条目。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CostLedger {
    entries: BTreeMap<String, LedgerEntry>,
}

impl CostLedger {
    /// 从指定路径载入成本台账。
    pub fn load_from(path: &Path) -> Result<CostLedger, SynthError> {
        let text = std::fs::read_to_string(path).map_err(|e| SynthError::LedgerLoad {
            path: path.display().to_string(),
            message: format!("读取失败: {e}"),
        })?;
        let doc: LedgerDoc = serde_json::from_str(&text).map_err(|e| SynthError::LedgerLoad {
            path: path.display().to_string(),
            message: format!("JSON 解析失败: {e}"),
        })?;
        let mut entries = BTreeMap::new();
        for p in doc.primitives {
            if p.id.trim().is_empty() {
                return Err(SynthError::LedgerLoad {
                    path: path.display().to_string(),
                    message: "primitive id 必须非空".to_owned(),
                });
            }
            if entries.contains_key(&p.id) {
                return Err(SynthError::LedgerLoad {
                    path: path.display().to_string(),
                    message: format!("primitive id 重复: `{}`", p.id),
                });
            }
            let cost = p.cost.unwrap_or_default();
            entries.insert(
                p.id.clone(),
                LedgerEntry {
                    id: p.id,
                    kind: p.kind,
                    latency_ms: cost.latency_ms,
                    tokens: cost.tokens,
                },
            );
        }
        Ok(CostLedger { entries })
    }

    /// 从仓内默认位置载入（`NT_CAPABILITY_BASIS` 可覆盖路径）。
    pub fn load() -> Result<CostLedger, SynthError> {
        let Some(path) = find_basis_path() else {
            return Err(SynthError::LedgerLoad {
                path: BASIS_REL.to_owned(),
                message: format!(
                    "找不到能力基文件（已找：{BASIS_REL}、可执行文件旁、源码树 ../../{BASIS_REL}）；\
                     可用环境变量 NT_CAPABILITY_BASIS 指定绝对路径"
                ),
            });
        };
        CostLedger::load_from(&path)
    }

    /// 按 id 取成本条目。
    pub fn get(&self, id: &str) -> Option<&LedgerEntry> {
        self.entries.get(id)
    }

    /// 台账里的全部 primitive id（排序后）。
    pub fn primitive_ids(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }
}

/// 基文件的默认相对路径（与核内同名常量保持一致）。
const BASIS_REL: &str = "config/capability-basis.json";

/// 台账文档（只取成本相关字段；其余忽略）。
#[derive(Debug, Deserialize)]
struct LedgerDoc {
    #[serde(default)]
    primitives: Vec<LedgerPrimitive>,
}

#[derive(Debug, Deserialize)]
struct LedgerPrimitive {
    id: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    cost: Option<LedgerCost>,
}

#[derive(Debug, Deserialize, Default)]
struct LedgerCost {
    #[serde(default)]
    latency_ms: u64,
    #[serde(default)]
    tokens: u64,
}

/// 查找基文件：env 显式路径 > cwd > 可执行文件旁 > 源码树。
///
/// 口径与核内 [`nt_term::Basis::load`] 一致（**同一个真源文件**）。
fn find_basis_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("NT_CAPABILITY_BASIS") {
        let p = p.trim();
        if !p.is_empty() {
            return Some(PathBuf::from(p));
        }
    }
    let mut candidates = vec![PathBuf::from(BASIS_REL)];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(BASIS_REL));
            candidates.push(dir.join("..").join(BASIS_REL));
        }
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(BASIS_REL),
    );
    candidates.into_iter().find(|p| p.is_file())
}

// ─── 风险权重（本模块的口径常量） ───────────────────────────────────────

/// 效果种类 → 风险权重（见模块文档 ②）。
///
/// **为什么是 Rust 常量而不是台账字段**：台账是**真源**，改它要动基预算
/// （`H_basis` 棘轮）+ ADR ⇒ 风险口径是**本模块的策略**，写在这里并说明口径，
/// 比塞进台账更诚实（台账里没有这个字段，别假装有）。
fn risk_weight(kind: &str) -> u64 {
    match kind {
        "pure" => 0,
        "read" | "observe" | "clock" => 1,
        "wait" | "random" => 2,
        "call" | "emit" => 3,
        "write" => 4,
        // 未知种类：按「最保守」计（fail-closed：不给未知副作用留便宜的口子）。
        _ => 4,
    }
}

// ─── 选项与结果 ──────────────────────────────────────────────────────────

/// 合成器的可调参数（对应 ADR 伪码的 `budget` / `trust` 与搜索边界）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SynthOptions {
    /// 描述长度预算（ADR §4.5.4：成本里必须含 description length）。
    pub budget: usize,
    /// 反向搜索的最大深度（law 应用层数）。
    pub max_depth: usize,
    /// 单个需求最多保留多少个候选（控组合爆炸）。
    pub max_candidates: usize,
    /// 一条 law 的参数交叉组合上限（控组合爆炸）。
    pub max_combos: usize,
    /// 搜索展开数上限（控组合爆炸）。
    pub max_expansions: usize,
    /// 信任级别（ADR 伪码的 `trust`）：本轮**只记账**，不参与决策。
    pub trust: String,
}

impl Default for SynthOptions {
    fn default() -> Self {
        SynthOptions {
            budget: 64,
            max_depth: 3,
            max_candidates: 12,
            max_combos: 32,
            max_expansions: 512,
            trust: String::new(),
        }
    }
}

/// 一项的成本明细（ADR §4.5.4 的三项）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostBreakdown {
    /// 描述长度（节点数）。
    pub description_length: usize,
    /// 延迟合计（毫秒；按 primitive 出现次数求和）。
    pub latency_ms: u64,
    /// 风险合计（按去重的效果种类求和）。
    pub risk: u64,
    /// 总成本 = 三项之和（ADR 的加法）。
    pub total: u64,
}

impl std::fmt::Display for CostBreakdown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "描述长度 {} + 延迟 {}ms + 风险 {} = 总成本 {}",
            self.description_length, self.latency_ms, self.risk, self.total
        )
    }
}

/// **合成成功**的产物：项 + 可复核的证据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SynthSolution {
    /// 规范化后的项文本。
    pub term: String,
    /// 项的 AST（便于调用方再加工）。
    pub ast: Term,
    /// 推断出的签名。
    pub signature: String,
    /// 成本明细。
    pub cost: CostBreakdown,
    /// 用到的 primitive id（按出现顺序）。
    pub primitives: Vec<String>,
    /// 用到的 law id（按出现顺序）。
    pub laws: Vec<String>,
    /// 用到的 law 应用层数（深度）。
    pub depth: usize,
    /// 证据与如实披露（核内检查器列出的「未核验前置」等）。
    pub notes: Vec<String>,
}

impl std::fmt::Display for SynthSolution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "synthesize: OK")?;
        self.write_detail(f)
    }
}

impl SynthSolution {
    /// 报告正文（不含 `synthesize: OK` 抬头）——切片视角的包装层要复用它。
    pub fn write_detail(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "  项: {}", self.term)?;
        writeln!(f, "  推断签名: {}", self.signature)?;
        writeln!(f, "  成本: {}", self.cost)?;
        writeln!(f, "  深度: {}", self.depth)?;
        if !self.primitives.is_empty() {
            writeln!(f, "  用到的 primitive: {}", self.primitives.join(", "))?;
        }
        if !self.laws.is_empty() {
            writeln!(f, "  用到的 law: {}", self.laws.join(", "))?;
        }
        for n in &self.notes {
            writeln!(f, "  注: {n}")?;
        }
        Ok(())
    }
}

/// 合成失败的结论（**不可达** vs **预算不足**）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// 穷尽搜索后仍不可达（候选全被类型判据排除）。
    Unreachable,
    /// 触到了深度 / 预算 / 展开上限 ⇒ **不能断言不可达**，只说明边界内没找到。
    LimitReached,
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Verdict::Unreachable => write!(f, "不可达（在给定深度/预算内穷尽搜索后仍无解）"),
            Verdict::LimitReached => {
                write!(f, "预算不足（触到了搜索边界 ⇒ 不能断言不可达）")
            }
        }
    }
}

/// 考察对象（primitive / law）及其结论。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Examined {
    /// primitive id 或 law id。
    pub id: String,
    /// 角色。
    pub role: ExaminedRole,
    /// 是在哪个需求签名下考察的（同一 id 在不同需求下的结论可能不同）。
    pub scope: String,
    /// 结论（中文，说清为什么没被选中）。
    pub verdict: String,
}

/// 考察对象的角色。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExaminedRole {
    /// 基里的 primitive（叶子）。
    Primitive,
    /// 基里的 law（组合算子）。
    Law,
    /// **剪枝**（不是某个基元素，而是「这棵子树被判死」的结论）。
    Prune,
}

impl std::fmt::Display for ExaminedRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExaminedRole::Primitive => write!(f, "primitive"),
            ExaminedRole::Law => write!(f, "law"),
            ExaminedRole::Prune => write!(f, "剪枝"),
        }
    }
}

/// **缺口**（`Hole` 的内容）：缺什么，按类别分。
///
/// 这里只描述**缺口**，不给「加一个模块」的建议
/// （ADR §4.5.4：找不到 ⇒ 报 `Hole`，不是「加一个模块」；
/// §4.5.5：是否补 primitive 由准入规则裁决，不在本模块的职权内）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gap {
    /// 缺能产出 `<类型>` 的 primitive。
    MissingProducer {
        /// 缺什么输出类型。
        ty: String,
        /// 说明。
        note: String,
    },
    /// 缺能接受 `<类型>` 输入的 primitive。
    MissingInput {
        /// 缺什么输入类型。
        ty: String,
        /// 说明。
        note: String,
    },
    /// 缺能把 `<X>` 连到 `<Y>` 的 law（两端都有能力，缺的是连接）。
    MissingLaw {
        /// 输入侧类型。
        from: String,
        /// 输出侧类型。
        to: String,
        /// 说明。
        note: String,
    },
    /// 缺二元组输入的 primitive（`bind` 的第一操作数要求 `(A, Θ) -> B`）。
    MissingTupleInput {
        /// 需要的二元组形状。
        ty: String,
        /// 关联的 law（若是在某个 law 的参数里发现的）。
        law: Option<String>,
        /// 说明。
        note: String,
    },
    /// 缺产出 `Evidence` 的 primitive（`guard` 的第二操作数要求 `B -> Evidence`）。
    MissingEvidenceProducer {
        /// 需要的输出类型。
        ty: String,
        /// 关联的 law。
        law: Option<String>,
        /// 说明。
        note: String,
    },
    /// 缺**替换项**（`bind` 的第二操作数是值，基里产不出来）。
    MissingSubstitution {
        /// 关联的 law。
        law: String,
        /// 说明。
        note: String,
    },
    /// 缺一族同签名的项（`compress` / `alt` 的前提：至少两个不同项）。
    MissingFamily {
        /// 需要的签名。
        signature: String,
        /// 关联的 law。
        law: String,
        /// 说明。
        note: String,
    },
}

impl Gap {
    /// 缺口的主题（**去重键**：同一件事只留一条 ⇒ 报告不会被同义措辞淹没）。
    ///
    /// 编号段 = 缺口族（不同族即便 ty 相同也是**两件事**，如「缺能产出 X 的
    /// primitive」与「缺产出 Evidence 的 primitive」）；字符串 = 该族内的具体对象。
    pub fn subject(&self) -> (u8, String) {
        match self {
            Gap::MissingProducer { ty, .. } => (0, ty.clone()),
            Gap::MissingInput { ty, .. } => (1, ty.clone()),
            Gap::MissingLaw { from, to, .. } => (2, format!("{from} -> {to}")),
            Gap::MissingTupleInput { ty, .. } => (3, ty.clone()),
            Gap::MissingEvidenceProducer { ty, .. } => (4, ty.clone()),
            Gap::MissingSubstitution { law, .. } => (5, law.clone()),
            Gap::MissingFamily { signature, .. } => (6, signature.clone()),
        }
    }

    /// 缺口类别（稳定标签，便于机器聚合多份 `Hole`）。
    pub fn category(&self) -> &'static str {
        match self {
            Gap::MissingProducer { .. } => "缺能产出该类型的 primitive",
            Gap::MissingInput { .. } => "缺能接受该类型输入的 primitive",
            Gap::MissingLaw { .. } => "缺能连接两端的 law",
            Gap::MissingTupleInput { .. } => "缺二元组输入的 primitive",
            Gap::MissingEvidenceProducer { .. } => "缺产出 Evidence 的 primitive",
            Gap::MissingSubstitution { .. } => "缺替换项（调用方须提供）",
            Gap::MissingFamily { .. } => "缺一族同签名的项",
        }
    }
}

impl std::fmt::Display for Gap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Gap::MissingProducer { ty, note } => {
                write!(f, "缺能产出 `{ty}` 的 primitive（{note}）")
            }
            Gap::MissingInput { ty, note } => {
                write!(f, "缺能接受 `{ty}` 输入的 primitive（{note}）")
            }
            Gap::MissingLaw { from, to, note } => {
                write!(f, "缺能把 `{from}` 连到 `{to}` 的 law（{note}）")
            }
            Gap::MissingTupleInput { ty, law, note } => {
                match law {
                    Some(l) => write!(f, "`{l}` 需要二元组输入的 primitive：{ty}（{note}）"),
                    None => write!(f, "缺二元组输入的 primitive：{ty}（{note}）"),
                }
            }
            Gap::MissingEvidenceProducer { ty, law, note } => {
                match law {
                    Some(l) => write!(f, "`{l}` 需要产出 `{ty}` 的 primitive（{note}）"),
                    None => write!(f, "缺产出 `{ty}` 的 primitive（{note}）"),
                }
            }
            Gap::MissingSubstitution { law, note } => {
                write!(f, "`{law}` 需要调用方提供替换项（{note}）")
            }
            Gap::MissingFamily { signature, law, note } => {
                write!(f, "`{law}` 需要一族同签名的项（至少两个不同项）：{signature}（{note}）")
            }
        }
    }
}

/// **`Hole` 报告**：合成失败时的结构化结论。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoleReport {
    /// 目标签名原文。
    pub goal_text: String,
    /// 目标签名输入侧。
    pub goal_input: String,
    /// 目标签名输出侧。
    pub goal_output: String,
    /// 已考察的 primitive / law（含结论）。
    pub examined: Vec<Examined>,
    /// 缺口（按类别去重后）。
    pub gaps: Vec<Gap>,
    /// 本次使用的描述长度预算。
    pub budget: usize,
    /// 本次使用的最大深度。
    pub max_depth: usize,
    /// 结论：不可达 / 预算不足。
    pub verdict: Verdict,
    /// 补充说明（如实披露边界）。
    pub notes: Vec<String>,
}

impl std::fmt::Display for HoleReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "synthesize: HOLE")?;
        self.write_detail(f)
    }
}

impl HoleReport {
    /// 报告正文（不含 `synthesize: HOLE` 抬头）——切片视角的包装层要复用它。
    pub fn write_detail(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "  目标签名: {} ({} -> {})", self.goal_text, self.goal_input, self.goal_output)?;
        writeln!(f, "  结论: {}", self.verdict)?;
        writeln!(f, "  边界: 描述长度预算 {}，最大深度 {}", self.budget, self.max_depth)?;
        if self.gaps.is_empty() {
            writeln!(f, "  缺口: （无归类缺口）")?;
        } else {
            writeln!(f, "  缺口:")?;
            for g in &self.gaps {
                writeln!(f, "    · [{}] {}", g.category(), g)?;
            }
        }
        if !self.examined.is_empty() {
            writeln!(f, "  已考察:")?;
            for e in &self.examined {
                writeln!(f, "    · {} {} ⇒ {}", e.role, e.id, e.verdict)?;
            }
        }
        for n in &self.notes {
            writeln!(f, "  注: {n}")?;
        }
        Ok(())
    }
}

/// 合成结果：成功给项与证据，失败给 `Hole`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SynthOutcome {
    /// 找到了项（附证据）。
    Found(SynthSolution),
    /// 没找到（附缺口）。
    Hole(HoleReport),
}

impl std::fmt::Display for SynthOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SynthOutcome::Found(s) => write!(f, "{s}"),
            SynthOutcome::Hole(h) => write!(f, "{h}"),
        }
    }
}

/// 合成器的**运行期错误**（与 `Hole` 严格区分）。
///
/// `Hole` 是「能力基里没有这条路」；运行期错误是「连判据都读不出来」
/// （目标串解析不了 / 台账读不到）⇒ 前者进吸收任务单，后者必须让调用方看见。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SynthError {
    /// 目标签名解析失败。
    GoalSyntax { message: String },
    /// 成本台账加载失败。
    LedgerLoad { path: String, message: String },
    /// **幻方台账**加载失败（读不到 / 解析不了 / schema 不对）。
    SquareLoad { path: String, message: String },
    /// 格或切片不存在（**不静默跳过**：调用方必须知道它引用的落格目标没有定义）。
    SliceNotFound { cell_id: String, slice_id: String, message: String },
    /// 切片被台账标成**不可由 recipe 覆盖**（`recipeable: false`）。
    SliceNotRecipeable { cell_id: String, slice_id: String },
    /// 切片契约串**投影不出**目标签名（⇒ 本模块不臆造类型名）。
    SliceContract { cell_id: String, slice_id: String, message: String },
    /// 调用方显式给的目标与切片契约**不一致**。
    GoalMismatch { cell_id: String, slice_id: String, message: String },
}

impl std::fmt::Display for SynthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SynthError::GoalSyntax { message } => write!(f, "目标签名解析失败：{message}"),
            SynthError::LedgerLoad { path, message } => write!(f, "成本台账加载失败（{path}）：{message}"),
            SynthError::SquareLoad { path, message } => {
                write!(f, "幻方台账加载失败（{path}）：{message}")
            }
            SynthError::SliceNotFound { cell_id, slice_id, message } => write!(
                f,
                "幻方台账里没有 `{cell_id}` 的切片 `{slice_id}`：{message}"
            ),
            SynthError::SliceNotRecipeable { cell_id, slice_id } => write!(
                f,
                "切片 `{cell_id}/{slice_id}` 被台账标成 `recipeable: false` ⇒ 不许由 recipe 认领"
            ),
            SynthError::SliceContract { cell_id, slice_id, message } => write!(
                f,
                "切片 `{cell_id}/{slice_id}` 的契约串投影不出目标签名：{message}"
            ),
            SynthError::GoalMismatch { cell_id, slice_id, message } => write!(
                f,
                "给定目标与切片 `{cell_id}/{slice_id}` 的契约不一致：{message}"
            ),
        }
    }
}

impl std::error::Error for SynthError {}

// ─── 类型串解析（只够用；语义对齐核内三种语境） ─────────────────────────

/// 标识符在何种语境下解释成变量还是具体类型（与核内一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// law 签名：除 `Any`/`Evidence` 外一律是类型变量（形参）。
    LawVars,
    /// primitive 契约：一律具体类型。
    Contract,
    /// 目标签名：基里出现过同名具体类型则按具体类型，否则按变量。
    Goal,
}

/// 类型串的词法单元。
#[derive(Debug, Clone, PartialEq, Eq)]
enum TypeTok {
    Ident(String),
    Arrow,
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
}

/// 类型串的词法分析（手写，不引新依赖）。
fn lex_types(text: &str) -> Result<Vec<TypeTok>, String> {
    let bytes = text.as_bytes();
    let mut out: Vec<TypeTok> = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        match c {
            b'-' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'>' {
                    out.push(TypeTok::Arrow);
                    i += 2;
                } else {
                    return Err(format!("偏移 {i}: 孤立的 '-'（类型串里只允许 '->'）"));
                }
            }
            b'(' => {
                out.push(TypeTok::LParen);
                i += 1;
            }
            b')' => {
                out.push(TypeTok::RParen);
                i += 1;
            }
            b'{' => {
                out.push(TypeTok::LBrace);
                i += 1;
            }
            b'}' => {
                out.push(TypeTok::RBrace);
                i += 1;
            }
            b',' => {
                out.push(TypeTok::Comma);
                i += 1;
            }
            _ if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                while i < bytes.len() {
                    let ch = bytes[i];
                    if ch.is_ascii_alphanumeric() || ch == b'_' || ch == b'\'' {
                        i += 1;
                    } else {
                        break;
                    }
                }
                out.push(TypeTok::Ident(text[start..i].to_owned()));
            }
            _ => return Err(format!("偏移 {i}: 类型串里出现非法字符 {:?}", c as char)),
        }
    }
    Ok(out)
}

/// 标识符 → 类型（按语境）。
fn ident_to_ty(name: &str, mode: Mode, concrete: &BTreeSet<String>) -> Ty {
    match name {
        "Any" | "Evidence" => Ty::Con(name.to_owned()),
        _ => match mode {
            Mode::LawVars => Ty::Var(name.to_owned()),
            Mode::Contract => Ty::Con(name.to_owned()),
            Mode::Goal => {
                if concrete.contains(name) {
                    Ty::Con(name.to_owned())
                } else {
                    Ty::Var(name.to_owned())
                }
            }
        },
    }
}

/// 类型串解析器（递归下降）。
struct TypeParser<'a> {
    toks: &'a [TypeTok],
    i: usize,
    mode: Mode,
    concrete: &'a BTreeSet<String>,
}

impl<'a> TypeParser<'a> {
    fn peek(&self) -> Option<&TypeTok> {
        self.toks.get(self.i)
    }

    fn bump(&mut self) {
        self.i += 1;
    }

    /// `a -> b`（右结合）。
    fn parse_arrow(&mut self) -> Result<Ty, String> {
        let lhs = self.parse_atom()?;
        if matches!(self.peek(), Some(TypeTok::Arrow)) {
            self.bump();
            let rhs = self.parse_arrow()?;
            return Ok(Ty::Arrow(Box::new(lhs), Box::new(rhs)));
        }
        Ok(lhs)
    }

    /// 原子：标识符 / `( ... )` / `{ ... }`。
    fn parse_atom(&mut self) -> Result<Ty, String> {
        match self.peek().cloned() {
            Some(TypeTok::Ident(name)) => {
                self.bump();
                Ok(ident_to_ty(&name, self.mode, self.concrete))
            }
            Some(TypeTok::LParen) => {
                self.bump();
                let first = self.parse_arrow()?;
                if matches!(self.peek(), Some(TypeTok::Comma)) {
                    let mut items = vec![first];
                    while matches!(self.peek(), Some(TypeTok::Comma)) {
                        self.bump();
                        items.push(self.parse_arrow()?);
                    }
                    match self.peek() {
                        Some(TypeTok::RParen) => {
                            self.bump();
                            Ok(Ty::Tuple(items))
                        }
                        _ => Err("类型串里 '(' 没有闭合".to_owned()),
                    }
                } else {
                    match self.peek() {
                        Some(TypeTok::RParen) => {
                            self.bump();
                            Ok(first)
                        }
                        _ => Err("类型串里 '(' 没有闭合".to_owned()),
                    }
                }
            }
            Some(TypeTok::LBrace) => {
                self.bump();
                let inner = self.parse_arrow()?;
                match self.peek() {
                    Some(TypeTok::RBrace) => {
                        self.bump();
                        Ok(Ty::Family(Box::new(inner)))
                    }
                    _ => Err("类型串里 '{' 没有闭合".to_owned()),
                }
            }
            _ => Err("类型串这里需要一个类型".to_owned()),
        }
    }
}

/// 解析一段类型串（`mode` 决定标识符是变量还是具体类型）。
fn parse_ty(text: &str, mode: Mode, concrete: &BTreeSet<String>) -> Result<Ty, String> {
    let toks = lex_types(text)?;
    if toks.is_empty() {
        return Err("类型串为空".to_owned());
    }
    let mut p = TypeParser { toks: &toks, i: 0, mode, concrete };
    let ty = p.parse_arrow()?;
    if p.i != toks.len() {
        return Err("类型串后面有多余内容".to_owned());
    }
    Ok(ty)
}

// ─── 代换与合一 ──────────────────────────────────────────────────────────

/// 类型变量的代换表。
#[derive(Debug, Default, Clone)]
struct Subst {
    map: BTreeMap<String, Ty>,
}

impl Subst {
    /// 把类型里的变量全部替换成当前代换（未绑定的变量保持原样）。
    fn resolve(&self, ty: &Ty) -> Ty {
        match ty {
            Ty::Var(n) => match self.map.get(n) {
                Some(t) => self.resolve(t),
                None => ty.clone(),
            },
            Ty::Con(n) => Ty::Con(n.clone()),
            Ty::Arrow(a, b) => Ty::Arrow(Box::new(self.resolve(a)), Box::new(self.resolve(b))),
            Ty::Tuple(xs) => Ty::Tuple(xs.iter().map(|x| self.resolve(x)).collect()),
            Ty::Family(t) => Ty::Family(Box::new(self.resolve(t))),
        }
    }

    /// 变量 `name` 是否出现在 `ty` 里（occurs check）。
    fn occurs(&self, name: &str, ty: &Ty) -> bool {
        match ty {
            Ty::Var(n) => n == name,
            Ty::Con(_) => false,
            Ty::Arrow(a, b) => self.occurs(name, a) || self.occurs(name, b),
            Ty::Tuple(xs) => xs.iter().any(|x| self.occurs(name, x)),
            Ty::Family(t) => self.occurs(name, t),
        }
    }

    /// 绑定变量（带 occurs check ⇒ 不会造出无穷类型）。
    fn bind(&mut self, name: &str, ty: &Ty) -> Result<(), String> {
        if self.occurs(name, ty) {
            return Err(format!("类型变量 `{name}` 不能与包含自身的类型合一"));
        }
        self.map.insert(name.to_owned(), ty.clone());
        Ok(())
    }

    /// 合并另一张代换表；**冲突即失败**（两个候选对同一变量给了不同类型 ⇒
    /// 这条组合不成立，必须丢掉而不是随便挑一个）。
    fn merge(&mut self, other: &Subst) -> Result<(), String> {
        for (k, v) in &other.map {
            if let Some(existing) = self.map.get(k) {
                if self.resolve(existing) != self.resolve(v) {
                    return Err(format!("类型变量 `{k}` 在两条路径上被绑成不同类型"));
                }
                continue;
            }
            self.map.insert(k.clone(), v.clone());
        }
        Ok(())
    }
}

/// 两个类型合一（口径与核内一致：`Con` 只与同名 `Con` 合一，`Any` 不是通配）。
fn unify(a: &Ty, b: &Ty, s: &mut Subst) -> Result<(), String> {
    let ra = s.resolve(a);
    let rb = s.resolve(b);
    match (&ra, &rb) {
        (Ty::Var(x), Ty::Var(y)) if x == y => return Ok(()),
        (Ty::Var(x), _) => return s.bind(x, &rb),
        (_, Ty::Var(y)) => return s.bind(y, &ra),
        _ => {}
    }
    match (&ra, &rb) {
        (Ty::Con(x), Ty::Con(y)) => {
            if x == y {
                Ok(())
            } else {
                Err(format!("具体类型 `{x}` 与具体类型 `{y}` 不匹配"))
            }
        }
        (Ty::Arrow(a1, a2), Ty::Arrow(b1, b2)) => {
            unify(a1, b1, s)?;
            unify(a2, b2, s)
        }
        (Ty::Tuple(xs), Ty::Tuple(ys)) => {
            if xs.len() != ys.len() {
                return Err(format!("元组长度不同: {} vs {}", xs.len(), ys.len()));
            }
            for (x, y) in xs.iter().zip(ys.iter()) {
                unify(x, y, s)?;
            }
            Ok(())
        }
        (Ty::Family(x), Ty::Family(y)) => unify(x, y, s),
        _ => Err(format!("`{ra}` 与 `{rb}` 不匹配")),
    }
}

/// 类型树里是否出现某个变量名。
fn occurs_in(name: &str, ty: &Ty) -> bool {
    match ty {
        Ty::Var(n) => n == name,
        Ty::Con(_) => false,
        Ty::Arrow(a, b) => occurs_in(name, a) || occurs_in(name, b),
        Ty::Tuple(xs) => xs.iter().any(|x| occurs_in(name, x)),
        Ty::Family(t) => occurs_in(name, t),
    }
}

// ─── 搜索 ────────────────────────────────────────────────────────────────

/// 一个候选（项 + 它的代换 + 成本）。
#[derive(Debug, Clone)]
struct Cand {
    term: Term,
    subst: Subst,
    cost: CostBreakdown,
    depth: usize,
}

/// 参数交叉组合的中间态。
#[derive(Debug, Clone)]
struct Combo {
    terms: Vec<Term>,
    subst: Subst,
}

/// law 的参数形状（决定怎么合成这个参数）。
#[derive(Debug, Clone)]
enum ParamShape {
    /// 一个函数签名要求（合成**一个**项）。
    Signature(Ty),
    /// 一族同签名的项（合成**至少两个不同**项）。
    Family(Ty),
    /// 一个「值」要求（基里产不出来 ⇒ 缺口）。
    Value(Ty),
}

/// law 的参数形状判定。
fn param_shape(ty: &Ty) -> ParamShape {
    match ty {
        Ty::Arrow(..) => ParamShape::Signature(ty.clone()),
        Ty::Family(elem) => match elem.as_ref() {
            Ty::Arrow(..) => ParamShape::Family((**elem).clone()),
            _ => ParamShape::Value(ty.clone()),
        },
        _ => ParamShape::Value(ty.clone()),
    }
}

/// 基里的 primitive 规格（解析好的契约）。
#[derive(Debug, Clone)]
struct PrimSpec {
    id: String,
    input: Ty,
    output: Ty,
}

/// 基里的 law 规格（解析好的签名）。
#[derive(Debug, Clone)]
struct LawSpec {
    id: String,
    /// 算子名（`l.seq` ⇒ `seq`；项构造按算子名分派）。
    op: String,
    params: Vec<Ty>,
    result: Ty,
}

/// 搜索上下文。
struct Ctx<'a> {
    basis: &'a Basis,
    ledger: &'a CostLedger,
    opts: &'a SynthOptions,
    prims: Vec<PrimSpec>,
    laws: Vec<LawSpec>,
    /// 基里是否有「输入是元组」的 primitive（`bind` 的前提）。
    has_tuple_input: bool,
    /// 基里是否有「产出 `Evidence`」的 primitive（`guard` 的前提）。
    has_evidence_producer: bool,
    trace: Vec<Examined>,
    gaps: Vec<Gap>,
    /// 剪枝记录（需求当场可判死 ⇒ 整棵子树无解）。
    prunes: Vec<String>,
    budget_hit: bool,
    expansion_hit: bool,
    expansions: usize,
}

impl<'a> Ctx<'a> {
    fn new(basis: &'a Basis, ledger: &'a CostLedger, opts: &'a SynthOptions) -> Ctx<'a> {
        let mut prims = Vec::new();
        let mut has_tuple_input = false;
        let mut has_evidence_producer = false;
        for p in &basis.primitives {
            let empty = BTreeSet::new();
            let (Ok(input), Ok(output)) = (
                parse_ty(&p.input, Mode::Contract, &empty),
                parse_ty(&p.output, Mode::Contract, &empty),
            ) else {
                // 契约不可解析 ⇒ 该 primitive 不可用（核内类型检查器同样会拒它）。
                continue;
            };
            if matches!(input, Ty::Tuple(_)) {
                has_tuple_input = true;
            }
            if matches!(&output, Ty::Con(n) if n == "Evidence") {
                has_evidence_producer = true;
            }
            prims.push(PrimSpec { id: p.id.clone(), input, output });
        }
        let mut laws = Vec::new();
        for l in &basis.laws {
            let empty = BTreeSet::new();
            let Ok(sig) = parse_ty(&l.signature, Mode::LawVars, &empty) else { continue };
            let Ty::Arrow(arg, res) = sig else { continue };
            let params = match *arg {
                Ty::Tuple(xs) => xs,
                other => vec![other],
            };
            let op = l.id.strip_prefix("l.").unwrap_or(&l.id).to_owned();
            laws.push(LawSpec { id: l.id.clone(), op, params, result: *res });
        }
        Ctx {
            basis,
            ledger,
            opts,
            prims,
            laws,
            has_tuple_input,
            has_evidence_producer,
            trace: Vec::new(),
            gaps: Vec::new(),
            prunes: Vec::new(),
            budget_hit: false,
            expansion_hit: false,
            expansions: 0,
        }
    }

    /// 记一条考察记录（trace 有上限，避免报告被组合爆炸淹没）。
    ///
    /// `scope` 记的是**在哪个需求签名下**考察的：同一个 primitive 在不同
    /// 需求下的结论可以不同（`Any -> Any` 合得上，`Any -> Evidence` 合不上）。
    fn note(&mut self, id: &str, role: ExaminedRole, scope: &str, verdict: &str) {
        const TRACE_CAP: usize = 400;
        if self.trace.len() < TRACE_CAP {
            self.trace.push(Examined {
                id: id.to_owned(),
                role,
                scope: scope.to_owned(),
                verdict: verdict.to_owned(),
            });
        }
    }

    /// 记一条缺口（去重：**同一主题**只留一条 ⇒ 报告不会被同义措辞淹没）。
    fn gap(&mut self, gap: Gap) {
        let subject = gap.subject();
        if !self.gaps.iter().any(|g| g.subject() == subject) {
            self.gaps.push(gap);
        }
    }

    /// **静态探测**：law 需要的形状在基里有没有（与目标无关）。
    ///
    /// 为什么要有这一步：`guard` 的第二操作数要 `B -> Evidence`、`bind` 的第一
    /// 操作数要 `(A, Θ) -> B` ⇒ 这两条 law 在当前基上**永远合不出来**。
    /// 若只在「目标恰好触到那条 law」时才报缺口，多数目标下这些缺口会**消失**
    /// ⇒ 读报告的人会以为基是完整的。⇒ 缺口要**独立于目标**地探测出来。
    fn probe_laws(&mut self) {
        for law in self.laws.clone() {
            for p in &law.params {
                match param_shape(p) {
                    ParamShape::Signature(t) => self.probe_shape(&t, Some(&law.id)),
                    ParamShape::Family(t) => self.probe_shape(&t, Some(&law.id)),
                    ParamShape::Value(t) => {
                        // 「签名变量」（出现在结果侧）可以由项提供；
                        // 「值参数」（不出现在结果侧）必须由调用方给 ⇒ 缺口。
                        if let Ty::Var(name) = &t {
                            if !occurs_in(name, &law.result) {
                                self.gap(Gap::MissingSubstitution {
                                    law: law.id.clone(),
                                    note: "该参数不是函数签名（基里的 primitive 全是函数，\
                                          产不出「值」）⇒ 只能由调用方提供"
                                        .to_owned(),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    /// 探测一个签名形状需要的 primitive 种类是否齐备。
    fn probe_shape(&mut self, sig: &Ty, law: Option<&str>) {
        let Ty::Arrow(input, output) = sig else { return };
        if matches!(input.as_ref(), Ty::Tuple(_)) && !self.has_tuple_input {
            self.gap(Gap::MissingTupleInput {
                ty: input.to_string(),
                law: law.map(str::to_owned),
                note: "基里没有任何 primitive 的契约以二元组为输入".to_owned(),
            });
        }
        if matches!(output.as_ref(), Ty::Con(n) if n == "Evidence") && !self.has_evidence_producer {
            self.gap(Gap::MissingEvidenceProducer {
                ty: output.to_string(),
                law: law.map(str::to_owned),
                note: "基里没有任何 primitive 产出 `Evidence`".to_owned(),
            });
        }
    }

    /// **反向搜索**：找出一个签名 ≡ `req` 的项。
    ///
    /// - `depth` = 剩余可用的 law 应用层数（0 ⇒ 只允许 primitive）。
    /// - `incoming` = 上层传下来的代换（**反向代入**的载体）。
    /// - `record` = 是否把考察记录写进 trace（**只有顶层写**）：
    ///   递归深处的记录会把报告淹没，而且同一个 id 在不同需求下的结论会混在一起
    ///   （`Any -> Any` 合得上，`Any -> Evidence` 合不上）⇒ 报告只留
    ///   「针对这个目标的**直接**候选」的考察结论。
    fn synth(
        &mut self,
        req: &Ty,
        incoming: &Subst,
        depth: usize,
        origin: Option<&str>,
        record: bool,
    ) -> Vec<Cand> {
        self.expansions += 1;
        if self.expansions > self.opts.max_expansions {
            self.expansion_hit = true;
            return Vec::new();
        }
        let req = incoming.resolve(req);
        // 需求侧的形状缺口（与目标无关，但与**要求**有关）。
        self.probe_shape(&req, origin);
        let scope = req.to_string();

        let mut out: Vec<Cand> = Vec::new();

        // ① 候选一：**单个 primitive**（叶子）。
        for prim in self.prims.clone() {
            let mut s = incoming.clone();
            let verdict = match self.match_primitive(&prim, &req, &mut s) {
                Ok(()) => {
                    let term = Term::Name(prim.id.clone());
                    let cost = self.cost_of(&term);
                    if cost.description_length > self.opts.budget {
                        self.budget_hit = true;
                        if record {
                            self.note(&prim.id, ExaminedRole::Primitive, &scope, "描述长度超预算");
                        }
                        continue;
                    }
                    if record {
                        self.note(&prim.id, ExaminedRole::Primitive, &scope, "已合成候选");
                    }
                    out.push(Cand { term, subst: s, cost, depth: 0 });
                    continue;
                }
                Err(v) => v,
            };
            if record {
                self.note(&prim.id, ExaminedRole::Primitive, &scope, &verdict);
            }
        }

        // 剪枝判据（只算一次）：需求当场可判死 ⇒ 整棵子树无解
        // （投影不变式 ⇒ 详见 `requirement_is_dead`）⇒ 不再在死胡同里烧预算。
        //
        // 剪枝**不跳过 law 的结论采集**：law 们照样逐条比对、照样记进 trace
        // （只是不展开）⇒ 报告里仍能回答「哪些 law 都试过了、为什么没用上」。
        let dead = self.requirement_is_dead(&req);
        if let Some((gap, reason)) = &dead {
            self.gap(gap.clone());
            self.prunes.push(format!(
                "剪枝：需求 `{}` 当场可判死（{reason}）⇒ 整棵子树无解\
                 （law 的结果侧是操作数对应侧的投影 ⇒ 没有 term 能接上这一端）",
                scope
            ));
            if record {
                self.note("需求", ExaminedRole::Prune, &scope, &format!("需求可判死：{reason}"));
            }
        }

        // ② 候选二：**一条 law 的应用**（组合算子）。
        for law in self.laws.clone() {
            // 反向代入的第一步：把 law 的**结果签名**与需求合一。
            let mut s0 = incoming.clone();
            if unify(&law.result, &req, &mut s0).is_err() {
                if record {
                    self.note(&law.id, ExaminedRole::Law, &scope, "结果签名与需求不合");
                }
                continue;
            }
            // 需求已死 ⇒ 这条 law 展开也没有意义（结论已拿到，不再往下走）。
            if let Some((_, reason)) = &dead {
                if record {
                    self.note(
                        &law.id,
                        ExaminedRole::Law,
                        &scope,
                        &format!("需求可判死（{reason}）⇒ 无需展开"),
                    );
                }
                continue;
            }
            // 参数侧的要求（**结果 ⇒ 参数**的反向代入）。
            let resolved: Vec<Ty> = law.params.iter().map(|p| s0.resolve(p)).collect();
            if depth == 0 {
                // **「深度不足」的构造性判据**：只有当「再深一层**确实**能拿到解」
                // （该 law 的**全部**参数需求在深度 0 下能同时被 primitive 满足）
                // 才算「预算不足」；否则（再深也补不出）仍算「不可达」。
                //
                // 为什么不能只看「law 本可应用」：`l.lift` 的结果签名是**裸变量**
                // （`A -> A` ⇒ 提升不改变签名）⇒ 它与**任何**需求都「合得上」
                // ⇒ 用那条判据会让「深度不足」恒真 ⇒ 不可达与预算不足就分不开了。
                let productive = self.params_satisfiable_at_depth0(&resolved, &s0);
                if record {
                    let verdict = if productive {
                        "深度不足（再深一层确有解）"
                    } else {
                        "深度不足（再深也补不出解）"
                    };
                    self.note(&law.id, ExaminedRole::Law, &scope, verdict);
                }
                continue;
            }
            // 预检：某个参数是「值」⇒ 这条 law 需要调用方提供 ⇒ 缺口并跳过。
            let mut veto = false;
            for p in &resolved {
                // 注意：两层 `if let` 合成一层模式（`ParamShape::Value(Ty::Var(name))`）
                // ⇒ 等价：外层臂的 `t` 只用于内层模式，未在别处使用。
                if let ParamShape::Value(Ty::Var(name)) = param_shape(p) {
                    if !occurs_in(&name, &law.result) {
                        self.gap(Gap::MissingSubstitution {
                            law: law.id.clone(),
                            note: "该参数不是函数签名（基里产不出「值」）⇒ 只能由调用方提供"
                                .to_owned(),
                        });
                        if record {
                            self.note(
                                &law.id,
                                ExaminedRole::Law,
                                &scope,
                                "需要调用方提供替换项（已报缺口）",
                            );
                        }
                        veto = true;
                    }
                }
            }
            if veto {
                continue;
            }
            // 参数的交叉组合（逐参数推进，代换随组合传递）。
            let mut combos: Vec<Combo> = vec![Combo { terms: Vec::new(), subst: s0 }];
            for param in &resolved {
                let mut next: Vec<Combo> = Vec::new();
                for combo in &combos {
                    let req_p = combo.subst.resolve(param);
                    match param_shape(&req_p) {
                        ParamShape::Signature(sig) => {
                            let cands = self.synth(&sig, &combo.subst, depth - 1, Some(&law.id), false);
                            for c in cands {
                                let mut st = combo.subst.clone();
                                if st.merge(&c.subst).is_err() {
                                    continue;
                                }
                                let mut terms = combo.terms.clone();
                                terms.push(c.term);
                                next.push(Combo { terms, subst: st });
                                if next.len() >= self.opts.max_combos {
                                    break;
                                }
                            }
                        }
                        ParamShape::Family(elem) => {
                            let cands = self.synth(&elem, &combo.subst, depth - 1, Some(&law.id), false);
                            let picked = pick_distinct(&cands, 2);
                            if picked.len() < 2 {
                                self.gap(Gap::MissingFamily {
                                    signature: elem.to_string(),
                                    law: law.id.clone(),
                                    note: "基里凑不出两个**不同**的同签名项".to_owned(),
                                });
                                if record {
                                    self.note(
                                        &law.id,
                                        ExaminedRole::Law,
                                        &scope,
                                        "凑不齐一族同签名的项（已报缺口）",
                                    );
                                }
                                continue;
                            }
                            let mut st = combo.subst.clone();
                            let mut terms = combo.terms.clone();
                            let mut ok = true;
                            for c in &picked {
                                if st.merge(&c.subst).is_err() {
                                    ok = false;
                                    break;
                                }
                                terms.push(c.term.clone());
                            }
                            if ok {
                                next.push(Combo { terms, subst: st });
                            }
                        }
                        ParamShape::Value(_) => {
                            // 走到这里说明上一步的参数把某个变量绑成了「值」。
                            self.gap(Gap::MissingSubstitution {
                                law: law.id.clone(),
                                note: "该参数需要的是一个值（基里产不出来）".to_owned(),
                            });
                            if record {
                                self.note(
                                    &law.id,
                                    ExaminedRole::Law,
                                    &scope,
                                    "需要调用方提供替换项（已报缺口）",
                                );
                            }
                        }
                    }
                }
                if next.is_empty() {
                    combos = next;
                    break;
                }
                combos = next;
            }

            // 组装成项 ⇒ **过核内类型检查器**（不通过就丢，绝不「检查失败就当通过」）。
            for combo in combos {
                let Some(term) = build_law_term(&law.op, &combo.terms) else {
                    if record {
                        self.note(&law.id, ExaminedRole::Law, &scope, "本合成器不认识该算子");
                    }
                    continue;
                };
                let len = nt_term::description_length(&term);
                if len > self.opts.budget {
                    self.budget_hit = true;
                    if record {
                        self.note(&law.id, ExaminedRole::Law, &scope, "描述长度超预算");
                    }
                    continue;
                }
                if let Err(e) = nt_term::typecheck_term(self.basis, &term, None, self.opts.budget) {
                    let verdict = match e {
                        nt_term::TermError::OverBudget { .. } => {
                            self.budget_hit = true;
                            "描述长度超预算"
                        }
                        _ => "类型不合（组合后不成立）",
                    };
                    if record {
                        self.note(&law.id, ExaminedRole::Law, &scope, verdict);
                    }
                    continue;
                }
                let cost = self.cost_of(&term);
                if record {
                    self.note(&law.id, ExaminedRole::Law, &scope, "已合成候选");
                }
                out.push(Cand { term, subst: combo.subst, cost, depth });
            }
        }

        // 排序（总成本 → 描述长度 → 项文本）+ 截断。
        // 注意：用 `sort_by_cached_key` 而不是 clippy 建议的 `sort_by_key` ——
        // `sort_key` 每次调用都 `term.render()` 分配一个 String；`sort_by_key` 会对每个
        // 元素**多次**调用键函数 ⇒ 分配次数从 O(n) 涨到 O(n log n)。
        // `sort_by_cached_key` 每元素算一次键并缓存 ⇒ 分配次数与原来的 `sort_by` 相同，
        // 且两者都是**稳定排序**（键相等时保持原相对次序）⇒ 排序结果一致。
        out.sort_by_cached_key(sort_key);
        out.truncate(self.opts.max_candidates);
        out
    }

    /// 候选签名与需求签名的比对（分「输出不合 / 输入不合」两种结论）。
    fn match_primitive(&self, prim: &PrimSpec, req: &Ty, s: &mut Subst) -> Result<(), String> {
        match req {
            Ty::Arrow(rin, rout) => {
                unify(&prim.output, rout, s).map_err(|_| "输出类型不合".to_owned())?;
                unify(&prim.input, rin, s).map_err(|_| "输入类型不合".to_owned())?;
                Ok(())
            }
            _ => {
                let sig = Ty::Arrow(Box::new(prim.input.clone()), Box::new(prim.output.clone()));
                unify(&sig, req, s).map_err(|_| "签名形状不合".to_owned())
            }
        }
    }

    /// **当场可判死**的需求（可证的投影不变式 ⇒ 剪枝依据）。
    ///
    /// 每条 law 的结果签名的**输入侧 / 输出侧**都是它**某个操作数**对应侧的投影
    /// （`l.seq` 的结果输入 = 第 1 个操作数的输入、`l.lift` 的结果 = 操作数本身，
    /// …）⇒ 一个项的输入/输出类型**最终一定来自某个 primitive 的契约**。
    /// ⇒ 需求的一端若是**具体类型**且**没有任何 primitive** 接得上 ⇒
    /// 整棵子树必然无解 ⇒ 可以剪枝（⇒ 搜索不再在死胡同里烧预算）。
    ///
    /// 只对**具体类型**（`Con`）判：变量还可能被实例化成能接上的类型。
    fn requirement_is_dead(&self, req: &Ty) -> Option<(Gap, String)> {
        let Ty::Arrow(input, output) = req else { return None };
        if let Ty::Con(name) = output.as_ref() {
            if !self.has_producer(output) {
                return Some((
                    Gap::MissingProducer {
                        ty: output.to_string(),
                        // 缺口说明用**统一措辞**（投影不变式的推理放在剪枝记录里）
                        // ⇒ 同一件事在报告里只出现一条，不因措辞不同而重复。
                        note: "基里没有任何 primitive 的契约能产出该类型".to_owned(),
                    },
                    format!("输出侧 `{name}` 没有任何 primitive 能产出"),
                ));
            }
        }
        if let Ty::Con(name) = input.as_ref() {
            if !self.has_consumer(input) {
                return Some((
                    Gap::MissingInput {
                        ty: input.to_string(),
                        note: "基里没有任何 primitive 的契约能接受该输入".to_owned(),
                    },
                    format!("输入侧 `{name}` 没有任何 primitive 能接受"),
                ));
            }
        }
        None
    }

    /// 有没有 primitive 能产出该类型（合一判定，口径与合成一致）。
    fn has_producer(&self, ty: &Ty) -> bool {
        self.prims.iter().any(|p| {
            let mut s = Subst::default();
            unify(&p.output, ty, &mut s).is_ok()
        })
    }

    /// 有没有 primitive 能接受该类型（合一判定）。
    fn has_consumer(&self, ty: &Ty) -> bool {
        self.prims.iter().any(|p| {
            let mut s = Subst::default();
            unify(&p.input, ty, &mut s).is_ok()
        })
    }

    /// **构造性判据**：在深度 0 下（只用 primitive），能否**同时**满足某条 law
    /// 的全部参数需求？
    ///
    /// 用途：**只用于 trace 的措辞**（「再深一层确有解」还是「再深也补不出」），
    /// **不用于判定「不可达 vs 预算不足」** —— 后者由**加一层深度再搜一遍**的
    /// 经验判据决定（见 [`build_hole_report`]）：局部判据会被祖先的待定约束
    /// 骗到（子需求 `A -> B` 单独看可解，但父 law 的另一个参数要求 `B -> 证据`
    /// ⇒ 整条路其实走不通）。
    fn params_satisfiable_at_depth0(&self, params: &[Ty], s0: &Subst) -> bool {
        /// 逐个参数回溯（参数之间共享变量 ⇒ 必须**联合**满足，不能各选各的）。
        fn rec(ctx: &Ctx<'_>, params: &[Ty], idx: usize, acc: &Subst) -> bool {
            if idx >= params.len() {
                return true;
            }
            let req = acc.resolve(&params[idx]);
            match param_shape(&req) {
                ParamShape::Signature(sig) => {
                    for prim in &ctx.prims {
                        let mut s = acc.clone();
                        if ctx.match_primitive(prim, &sig, &mut s).is_ok()
                            && rec(ctx, params, idx + 1, &s)
                        {
                            return true;
                        }
                    }
                    false
                }
                ParamShape::Family(elem) => {
                    // 族参数要**两个不同**的同签名项 ⇒ 至少两个 primitive 能匹配。
                    let hits = ctx
                        .prims
                        .iter()
                        .filter(|p| {
                            let mut s = acc.clone();
                            ctx.match_primitive(p, &elem, &mut s).is_ok()
                        })
                        .count();
                    hits >= 2 && rec(ctx, params, idx + 1, acc)
                }
                ParamShape::Value(_) => false,
            }
        }
        rec(self, params, 0, s0)
    }

    /// 一项的成本（三项见模块文档 ①）。
    fn cost_of(&self, term: &Term) -> CostBreakdown {
        let refs = collect_refs(term, self.basis);
        let description_length = nt_term::description_length(term);
        // 延迟按**出现次数**求和（串两次 100ms 的 primitive 就是 200ms）。
        let latency_ms: u64 = refs
            .primitives
            .iter()
            .filter_map(|id| self.ledger.get(id))
            .map(|e| e.latency_ms)
            .sum();
        // 风险按**去重的效果种类**求和（种类是性质，次数由延迟承担）。
        let risk: u64 = refs.effects.iter().map(|k| risk_weight(k)).sum();
        let total = description_length as u64 + latency_ms + risk;
        CostBreakdown { description_length, latency_ms, risk, total }
    }
}

/// 排序键（总成本 → 描述长度 → 项文本）。
///
/// 描述长度排在总成本之后作**第一平局键** ⇒ 等成本时优先短项
/// （ADR：优先短项，防止「能跑但臃肿」）；项文本保证结果可复现。
fn sort_key(c: &Cand) -> (u64, usize, String) {
    (c.cost.total, c.cost.description_length, c.term.render())
}

/// 取前 `n` 个**互不相同**的候选（`compress` / `alt` 的前提：至少两个不同项）。
fn pick_distinct(cands: &[Cand], n: usize) -> Vec<&Cand> {
    let mut picked: Vec<&Cand> = Vec::new();
    for c in cands {
        let text = c.term.render();
        if picked.iter().any(|p| p.term.render() == text) {
            continue;
        }
        picked.push(c);
        if picked.len() == n {
            break;
        }
    }
    picked
}

/// 由算子名与实参构造项（算子集合 = ADR §4.5.4 的 9 条闭集）。
fn build_law_term(op: &str, terms: &[Term]) -> Option<Term> {
    let first = terms.first()?;
    match (op, terms.len()) {
        ("lift", 1) => Some(Term::Lift(Box::new(first.clone()))),
        ("seq", 2) => Some(Term::Seq(
            Box::new(first.clone()),
            Box::new(terms.get(1)?.clone()),
        )),
        ("par", 2) => Some(Term::Par(
            Box::new(first.clone()),
            Box::new(terms.get(1)?.clone()),
        )),
        ("alt", 2) => Some(Term::Alt(
            Box::new(first.clone()),
            Box::new(terms.get(1)?.clone()),
        )),
        ("iter", 1) => {
            // 次数是**运行期预算**，不是结构节点（描述长度口径）⇒ 取最小合法值。
            Some(Term::Iter(Box::new(first.clone()), 1))
        }
        ("bind", 2) => Some(Term::Bind(
            Box::new(first.clone()),
            Box::new(terms.get(1)?.clone()),
        )),
        ("adapt", 2) => Some(Term::Adapt(
            Box::new(first.clone()),
            Box::new(terms.get(1)?.clone()),
        )),
        ("guard", 2) => Some(Term::Guard(
            Box::new(first.clone()),
            Box::new(terms.get(1)?.clone()),
        )),
        ("compress", n) if n >= 2 => Some(Term::Compress(terms.to_vec())),
        _ => None,
    }
}

/// 项里用到的基元素（primitive / law / 效果种类）。
#[derive(Debug, Default, Clone)]
struct Refs {
    primitives: Vec<String>,
    laws: Vec<String>,
    effects: BTreeSet<String>,
}

/// 收集项里用到的基元素。
fn collect_refs(term: &Term, basis: &Basis) -> Refs {
    let mut refs = Refs::default();
    walk_refs(term, basis, &mut refs);
    refs
}

fn walk_refs(term: &Term, basis: &Basis, out: &mut Refs) {
    match term {
        Term::Name(name) => {
            if let Some(p) = basis.primitive(name) {
                out.primitives.push(p.id.clone());
                out.effects.insert(p.kind.clone());
            } else if let Some(l) = basis.law_by_bare(name) {
                out.laws.push(l.id.clone());
            }
        }
        Term::Lift(a) => {
            push_law(basis, "lift", out);
            walk_refs(a, basis, out);
        }
        Term::Iter(a, _) => {
            push_law(basis, "iter", out);
            walk_refs(a, basis, out);
        }
        Term::Seq(a, b) => {
            push_law(basis, "seq", out);
            walk_refs(a, basis, out);
            walk_refs(b, basis, out);
        }
        Term::Par(a, b) => {
            push_law(basis, "par", out);
            walk_refs(a, basis, out);
            walk_refs(b, basis, out);
        }
        Term::Alt(a, b) => {
            push_law(basis, "alt", out);
            walk_refs(a, basis, out);
            walk_refs(b, basis, out);
        }
        Term::Bind(a, b) => {
            push_law(basis, "bind", out);
            walk_refs(a, basis, out);
            walk_refs(b, basis, out);
        }
        Term::Adapt(a, b) => {
            push_law(basis, "adapt", out);
            walk_refs(a, basis, out);
            walk_refs(b, basis, out);
        }
        Term::Guard(a, b) => {
            push_law(basis, "guard", out);
            walk_refs(a, basis, out);
            walk_refs(b, basis, out);
        }
        Term::Compress(items) => {
            push_law(basis, "compress", out);
            for it in items {
                walk_refs(it, basis, out);
            }
        }
    }
}

fn push_law(basis: &Basis, op: &str, out: &mut Refs) {
    if let Some(l) = basis.law_by_bare(op) {
        out.laws.push(l.id.clone());
    }
}

// ─── 公开入口 ────────────────────────────────────────────────────────────

/// **合成**（生产入口）：用仓内真源台账（`config/capability-basis.json`）。
///
/// - `goal`：目标签名（如 `Any -> Any`、`Int -> Bool`）。
/// - 返回 [`SynthOutcome::Found`]（项 + 证据）或 [`SynthOutcome::Hole`]（缺口）。
/// - 运行期错误（目标串解析不了 / 台账读不到）走 `Err` ⇒ **与 `Hole` 严格区分**。
pub fn synthesize(
    basis: &Basis,
    goal: &str,
    opts: &SynthOptions,
) -> Result<SynthOutcome, SynthError> {
    let ledger = CostLedger::load()?;
    synthesize_with_ledger(basis, &ledger, goal, opts)
}

/// **合成**（显式给定成本台账）：便于测试与热层注入台账投影。
pub fn synthesize_with_ledger(
    basis: &Basis,
    ledger: &CostLedger,
    goal: &str,
    opts: &SynthOptions,
) -> Result<SynthOutcome, SynthError> {
    let solutions = synthesize_all_with_ledger(basis, ledger, goal, opts)?;
    if let Some(best) = solutions.into_iter().next() {
        return Ok(SynthOutcome::Found(best));
    }
    let no_extra = BTreeSet::new();
    Ok(SynthOutcome::Hole(build_hole_report(basis, ledger, goal, &no_extra, opts)))
}

/// **合成并列出全部候选**（按成本排序）：第一个即最优解。
///
/// 为什么暴露「全部」：只给最优解的话，**没法证明**「更短的项没被漏掉」
/// ⇒ 最优性这条判据将永远无法被检验。
pub fn synthesize_all(
    basis: &Basis,
    goal: &str,
    opts: &SynthOptions,
) -> Result<Vec<SynthSolution>, SynthError> {
    let ledger = CostLedger::load()?;
    synthesize_all_with_ledger(basis, &ledger, goal, opts)
}

/// **合成并列出全部候选**（显式给定成本台账）。
pub fn synthesize_all_with_ledger(
    basis: &Basis,
    ledger: &CostLedger,
    goal: &str,
    opts: &SynthOptions,
) -> Result<Vec<SynthSolution>, SynthError> {
    let no_extra = BTreeSet::new();
    Ok(run_search(basis, ledger, goal, &no_extra, opts, opts.max_depth, true)?.solutions)
}

/// **目标语境下的具体类型名集合** = 基里声明过的 ∪ 目标自己声明的。
///
/// 为什么需要「目标自己声明的」这一项：Goal 语境下，基里**没出现过**的名字
/// 按**类型变量**处理（核内的既有口径）⇒ 一个切片契约里的类型名
/// （如 `AdmissionVerdict`）若不显式声明成具体类型，目标就会退化成
/// 「任意函数」⇒ 什么项都「合得上」⇒ **假通过**。
/// ⇒ 由切片投影把这两个名字显式声明为具体类型（**只影响找不找得到**，
/// 不影响收不收进来 —— 核内那一关仍然是唯一权威）。
fn goal_concrete(basis: &Basis, extra: &BTreeSet<String>) -> BTreeSet<String> {
    let mut out = basis.concrete_type_names();
    out.extend(extra.iter().cloned());
    out
}

/// 一次搜索的完整结果（候选 + 轨迹 + 缺口 + 边界命中情况）。
struct RunResult {
    /// 通过核内类型检查的候选（按成本排序）。
    solutions: Vec<SynthSolution>,
    /// 考察轨迹（只在 `record` 为真时收集）。
    trace: Vec<Examined>,
    /// 缺口。
    gaps: Vec<Gap>,
    /// 剪枝记录（需求当场可判死）。
    prunes: Vec<String>,
    /// 是否有候选因描述长度超预算被丢弃（**可靠**：描述长度对组合单调 ⇒
    /// 子项超预算 ⇒ 任何含它的组合也超预算 ⇒ 这一刀确实切到了真解）。
    budget_hit: bool,
    /// 是否撞到展开数上限（不确定 ⇒ 保守地当「没穷尽」）。
    expansion_hit: bool,
}

/// 跑一次搜索（深度可调；`record` 控制是否收集轨迹）。
fn run_search(
    basis: &Basis,
    ledger: &CostLedger,
    goal: &str,
    extra_concrete: &BTreeSet<String>,
    opts: &SynthOptions,
    depth: usize,
    record: bool,
) -> Result<RunResult, SynthError> {
    let concrete = goal_concrete(basis, extra_concrete);
    let goal_ty = parse_goal(goal, &concrete)?;
    let mut ctx = Ctx::new(basis, ledger, opts);
    // 与目标无关的缺口也要报出来（否则 `guard`/`bind` 的缺口会随目标消失）。
    ctx.probe_laws();
    let incoming = Subst::default();
    let cands = ctx.synth(&goal_ty, &incoming, depth, None, record);

    let mut solutions: Vec<SynthSolution> = Vec::new();
    for c in cands {
        // **核内类型检查器是唯一权威**：目标签名一起给。
        let Ok(report) = nt_term::typecheck_term(basis, &c.term, Some(goal), opts.budget) else {
            continue;
        };
        let refs = collect_refs(&c.term, basis);
        let mut notes: Vec<String> = report.notes.clone();
        notes.push(format!(
            "证据：该项已通过核内类型检查（目标 `{}`，描述长度 {} ≤ 预算 {}）",
            goal, report.description_length, opts.budget
        ));
        if !opts.trust.is_empty() {
            notes.push(format!(
                "信任级别 `{}` 本轮只记账（ADR 未定义 `trust` 的语义 ⇒ 未据此调整搜索范围）",
                opts.trust
            ));
        }
        solutions.push(SynthSolution {
            term: report.term,
            ast: c.term,
            signature: report.signature,
            cost: c.cost,
            primitives: refs.primitives,
            laws: refs.laws,
            depth: c.depth,
            notes,
        });
    }
    solutions.sort_by(|a, b| {
        (a.cost.total, a.cost.description_length, a.term.clone())
            .cmp(&(b.cost.total, b.cost.description_length, b.term.clone()))
    });
    solutions.dedup_by(|a, b| a.term == b.term);
    Ok(RunResult {
        solutions,
        trace: ctx.trace,
        gaps: ctx.gaps,
        prunes: ctx.prunes,
        budget_hit: ctx.budget_hit,
        expansion_hit: ctx.expansion_hit,
    })
}

/// 解析目标签名（必须是函数类型）。
fn parse_goal(text: &str, concrete: &BTreeSet<String>) -> Result<Ty, SynthError> {
    let ty = parse_ty(text, Mode::Goal, concrete)
        .map_err(|message| SynthError::GoalSyntax { message })?;
    match ty {
        Ty::Arrow(..) => Ok(ty),
        other => Err(SynthError::GoalSyntax {
            message: format!("目标签名必须是函数类型 `A -> B`，实得 `{other}`"),
        }),
    }
}

/// 造一份 `Hole` 报告（缺口 + 已考察 + 边界）。
///
/// # 「不可达 vs 预算不足」怎么判（**经验判据，不是启发式**）
///
/// 深度上限切没切到真解，**局部看不出来**（子需求可解 ≠ 父链可通）。
/// ⇒ 本实现**再加一层深度重搜一遍**：
/// - 加层后**有解** ⇒ 深度上限确实切掉了真解 ⇒ [`Verdict::LimitReached`]
///   （并把那个更深的解写进 notes，调用方可以直接用）。
/// - 加层后**仍无解** ⇒ 在 `max_depth + 1` 层内不可达 ⇒ [`Verdict::Unreachable`]
///   （这**不等于**数学意义上的不可达，报告里如实写明）。
/// - 另外两类边界是**可靠**的：描述长度预算（对组合单调 ⇒ 子项超预算 ⇒
///   整条组合也超）与展开数上限（撞上限 ⇒ 没穷尽 ⇒ 保守记「预算不足」）。
fn build_hole_report(
    basis: &Basis,
    ledger: &CostLedger,
    goal: &str,
    extra_concrete: &BTreeSet<String>,
    opts: &SynthOptions,
) -> HoleReport {
    let concrete = goal_concrete(basis, extra_concrete);
    let goal_ty = parse_goal(goal, &concrete).unwrap_or_else(|_| Ty::Arrow(
        Box::new(Ty::Var("A".to_owned())),
        Box::new(Ty::Var("B".to_owned())),
    ));
    // 主搜索（拿轨迹与缺口）。
    let primary = run_search(basis, ledger, goal, extra_concrete, opts, opts.max_depth, true)
        .unwrap_or_else(|_| RunResult {
            solutions: Vec::new(),
            trace: Vec::new(),
            gaps: Vec::new(),
            prunes: Vec::new(),
            budget_hit: false,
            expansion_hit: false,
        });

    // 目标两端的缺口（从基的直接事实推导，不靠搜索轨迹）。
    let (goal_in, goal_out) = match &goal_ty {
        Ty::Arrow(a, b) => ((**a).clone(), (**b).clone()),
        _ => (Ty::Var("A".to_owned()), Ty::Var("B".to_owned())),
    };
    let mut gaps = primary.gaps;
    let mut producers: Vec<String> = Vec::new();
    let mut consumers: Vec<String> = Vec::new();
    for p in &basis.primitives {
        let mut s1 = Subst::default();
        if let Ok(input) = parse_ty(&p.input, Mode::Contract, &BTreeSet::new()) {
            if let Ok(output) = parse_ty(&p.output, Mode::Contract, &BTreeSet::new()) {
                let mut s2 = Subst::default();
                if unify(&output, &goal_out, &mut s1).is_ok() {
                    producers.push(p.id.clone());
                }
                if unify(&input, &goal_in, &mut s2).is_ok() {
                    consumers.push(p.id.clone());
                }
            }
        }
    }
    if producers.is_empty() {
        gaps.push(Gap::MissingProducer {
            ty: goal_out.to_string(),
            note: "基里没有任何 primitive 的契约能产出该类型".to_owned(),
        });
    }
    if consumers.is_empty() {
        gaps.push(Gap::MissingInput {
            ty: goal_in.to_string(),
            note: "基里没有任何 primitive 的契约能接受该输入".to_owned(),
        });
    }
    if !producers.is_empty() && !consumers.is_empty() {
        gaps.push(Gap::MissingLaw {
            from: goal_in.to_string(),
            to: goal_out.to_string(),
            note: "两端都有能力，但基里没有把它们连起来的 law（且预算/深度内没搜到）".to_owned(),
        });
    }
    // 缺口去重（同一主题只留一条）。
    let mut seen: Vec<(u8, String)> = Vec::new();
    gaps.retain(|g| {
        let key = g.subject();
        if seen.contains(&key) {
            false
        } else {
            seen.push(key);
            true
        }
    });
    let prunes = primary.prunes.clone();

    // 加一层深度再搜一遍（经验判据：深度上限切没切到真解）。
    let deeper = run_search(basis, ledger, goal, extra_concrete, opts, opts.max_depth + 1, false);
    let deeper_hit = match &deeper {
        Ok(r) => !r.solutions.is_empty(),
        Err(_) => false,
    };
    let deeper_budget = deeper.as_ref().map(|r| r.budget_hit).unwrap_or(false);
    let deeper_expansion = deeper.as_ref().map(|r| r.expansion_hit).unwrap_or(false);

    let verdict = if deeper_hit
        || primary.budget_hit
        || deeper_budget
        || primary.expansion_hit
        || deeper_expansion
    {
        Verdict::LimitReached
    } else {
        Verdict::Unreachable
    };
    let mut notes: Vec<String> = Vec::new();
    match verdict {
        Verdict::LimitReached => {
            notes.push(
                "触到了搜索边界 ⇒ 本报告**不能断言不可达**（可能是预算太小或深度不够）"
                    .to_owned(),
            );
            if deeper_hit {
                if let Ok(r) = &deeper {
                    if let Some(s) = r.solutions.first() {
                        notes.push(format!(
                            "再加一层深度（{} 层）就能合成：`{}`（成本 {}）",
                            opts.max_depth + 1,
                            s.term,
                            s.cost
                        ));
                    }
                }
            }
            if primary.budget_hit || deeper_budget {
                notes.push("有候选因描述长度超预算被丢弃（描述长度对组合单调 ⇒ 这一刀切到了真解）".to_owned());
            }
            if primary.expansion_hit || deeper_expansion {
                notes.push("展开数上限命中（组合爆炸保护 ⇒ 没穷尽）".to_owned());
            }
        }
        Verdict::Unreachable => {
            notes.push(format!(
                "在 {} 层深度内穷尽搜索后仍无解（加一层到 {} 层仍无解）⇒ 报告为不可达；\
                 ⚠️ 这**不等于**数学意义上的不可达，只是「在给定边界内没找到」",
                opts.max_depth,
                opts.max_depth + 1
            ));
        }
    }
    notes.extend(prunes);
    if !opts.trust.is_empty() {
        notes.push(format!("信任级别 `{}` 本轮只记账", opts.trust));
    }

    HoleReport {
        goal_text: goal.to_owned(),
        goal_input: goal_in.to_string(),
        goal_output: goal_out.to_string(),
        examined: primary.trace,
        gaps,
        budget: opts.budget,
        max_depth: opts.max_depth,
        verdict,
        notes,
    }
}

// ─── 幻方台账 → 切片目标 → `implements` 声明（落格链） ───────────────────
//
// 「派生项真的从基长出来」这条链此前断在**目标**上：合成器只接受手写的
// `A -> B`，而幻方台账（`nt.square/v2`）已经把契约写成**具名切片**
// （`contract.slices`：`id`/`input`/`output`/`recipeable`）⇒ 合成器不知道
// 自己合出来的项实现了哪个切片 ⇒ 落格时 `implements` 仍要人补。
//
// 本节把两头接上：
//   ① **目标**来自切片的契约串（口径见 [`head_type_name`]）；
//   ② **产物**自带 `implements` 声明（契约端口来自格，切片 id 来自被选中的切片）。
//
// # 口径：「切片契约串 → 合成目标」
//
// 契约串是**人写的记录型描述**（`AdmissionVerdict { admitted: bool }`），
// **不是**类型表达式 ⇒ 解析它需要一套「记录类型」子语言（字段名 + 字段类型 +
// 泛型 `List<Violation>`），而项语言里**没有**这个概念 ⇒ 解析了也无处安放
// ⇒ **解析即臆造**。
//
// ⇒ 本节采用的口径是**名字级投影**：
//
// > 契约串 ⇒ 取它的**头部类型名**（`AdmissionVerdict { … }` ⇒ `AdmissionVerdict`）；
// > 字段结构**不被解析**（不被理解 ⇒ 不被声称理解）。
//
// **为什么不是「由切片 id 决定目标」**：那会让目标与契约**脱钩** ——
// 同一个 id 在台账里换了契约串，目标却不变 ⇒ 台账改了契约、合成器却按旧目标
// 给出项 ⇒ 落格声明与真实契约不符（谎报覆盖度）。名字级投影至少让目标
// **跟着契约串走**（契约串改 ⇒ 目标改 ⇒ 不一致会被发现）。
//
// **名字级投影的已知损失（如实记账）**：项语言是**按名字**判类型的 ⇒
// 同名不同形的记录会被当成同一个类型。仓内已有一例：切片
// `input_length_admission` 的输入是 `InputAdmission { text: String, max_length: Number }`，
// 而 recipe `nt.input_length_gate.pure` 自己的契约输入是 `InputAdmission { text: String }`
// —— **名字相同、字段不同** ⇒ 名字级投影分不出它们 ⇒ **语义仍需人读**。
//
// # 为什么契约串里的类型名必须按**具体类型**处理
//
// Goal 语境（核内既有口径）：基里**没出现过**的名字按**类型变量**处理 ⇒
// `AdmissionVerdict` 会被当成变量 ⇒ 目标退化成「任意函数」⇒
// `p.pure.kernel`（`Any -> Any`）也算「合得上」⇒ **假通过**。
// ⇒ 本节把切片契约投影出来的两个名字**显式声明为具体类型**
// （[`goal_concrete`]）⇒ 基里没有能产出它的 primitive 时，如实报 `Hole`。

/// 幻方台账的默认相对路径（与核内 `find_basis` 同一套候选顺序）。
const SQUARE_REL: &str = "config/capability-square.json";

/// 幻方台账的 schema（契约切片的语义由它定义 ⇒ 别的 schema 不猜）。
const SQUARE_SCHEMA: &str = "nt.square/v2";

/// 台账里的一个**契约切片**（ADR §4.8 裁决二）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliceSpec {
    /// 切片 id（如 `input_length_admission`）。
    pub id: String,
    /// 输入契约串（**人写的描述**，如 `AdmissionVerdict { admitted: bool }`）。
    pub input: String,
    /// 输出契约串。
    pub output: String,
    /// 该切片能否由 recipe 覆盖（`false` ⇒ 由 legacy 承担）。
    pub recipeable: bool,
}

/// **覆盖分区**的一条（切片 → recipe 或 legacy；ADR §4.8 裁决二）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageEntry {
    /// 被认领的切片 id。
    pub slice: String,
    /// 认领它的 recipe 清单 id（若有）。
    pub recipe: Option<String>,
    /// 承担它的 legacy 可执行项 id（若有）。
    pub legacy: Option<String>,
}

/// 幻方的一格（只投影本模块需要的字段）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellSpec {
    /// 格 id（如 `p_g`）。
    pub id: String,
    /// 行坐标（`P`/`K`/`A`/`E`）。
    pub row: String,
    /// 列坐标（`Q`/`T`/`V`/`G`）。
    pub col: String,
    /// **契约端口**（ADR §4.8 裁决一：由幻方台账唯一定义，不随实现变）。
    pub contract_port: String,
    /// 契约切片（legacy 格还没有契约 ⇒ 为空）。
    pub slices: Vec<SliceSpec>,
    /// 覆盖分区。
    pub coverage: Vec<CoverageEntry>,
}

/// **幻方台账**（只投影格 / 切片 / 覆盖；其余字段忽略）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SquareLedger {
    /// 16 格（顺序 = 台账里的顺序）。
    pub cells: Vec<CellSpec>,
}

impl SquareLedger {
    /// 从指定路径载入幻方台账。
    ///
    /// **读不到 / 解析不了 / schema 不对 ⇒ `Err`**：绝不静默用空台账
    /// （空台账会让「切片不存在」看起来像「台账是空的」⇒ 谎报覆盖度）。
    pub fn load_from(path: &Path) -> Result<SquareLedger, SynthError> {
        let text = std::fs::read_to_string(path).map_err(|e| SynthError::SquareLoad {
            path: path.display().to_string(),
            message: format!("读取失败: {e}"),
        })?;
        let doc: SquareDoc = serde_json::from_str(&text).map_err(|e| SynthError::SquareLoad {
            path: path.display().to_string(),
            message: format!("JSON 解析失败: {e}"),
        })?;
        if doc.schema != SQUARE_SCHEMA {
            return Err(SynthError::SquareLoad {
                path: path.display().to_string(),
                message: format!("台账 schema 必须是 {SQUARE_SCHEMA}，实得 {:?}", doc.schema),
            });
        }
        let mut cells: Vec<CellSpec> = Vec::with_capacity(doc.cells.len());
        for c in doc.cells {
            if c.id.trim().is_empty() {
                return Err(SynthError::SquareLoad {
                    path: path.display().to_string(),
                    message: "格 id 必须非空".to_owned(),
                });
            }
            if cells.iter().any(|x| x.id == c.id) {
                return Err(SynthError::SquareLoad {
                    path: path.display().to_string(),
                    message: format!("格 id 重复: `{}`", c.id),
                });
            }
            // **契约端口必须唯一**：机器生成 `implements` 需要它逐字确定
            // （ADR §4.8 裁决二：`implements.contract` 逐字等于格的 `provides`）。
            // 多于一个 ⇒ 无法确定该引用哪个 ⇒ 报错，不猜。
            let contract_port = match c.provides.len() {
                0 => String::new(),
                1 => c.provides[0].clone(),
                n => {
                    return Err(SynthError::SquareLoad {
                        path: path.display().to_string(),
                        message: format!(
                            "格 `{}` 的契约端口必须唯一（实得 {n} 个：{}）⇒ 机器生成 implements 无从下手",
                            c.id,
                            c.provides.join(", ")
                        ),
                    })
                }
            };
            let mut slices: Vec<SliceSpec> = Vec::new();
            for s in c.contract.map(|x| x.slices).unwrap_or_default() {
                if s.id.trim().is_empty() {
                    return Err(SynthError::SquareLoad {
                        path: path.display().to_string(),
                        message: format!("格 `{}` 的切片 id 必须非空", c.id),
                    });
                }
                if slices.iter().any(|x: &SliceSpec| x.id == s.id) {
                    return Err(SynthError::SquareLoad {
                        path: path.display().to_string(),
                        message: format!("格 `{}` 的切片 id 重复: `{}`", c.id, s.id),
                    });
                }
                slices.push(SliceSpec {
                    id: s.id,
                    input: s.input,
                    output: s.output,
                    recipeable: s.recipeable,
                });
            }
            let coverage = c
                .coverage
                .into_iter()
                .map(|e| CoverageEntry { slice: e.slice, recipe: e.recipe, legacy: e.legacy })
                .collect();
            cells.push(CellSpec {
                id: c.id,
                row: c.row,
                col: c.col,
                contract_port,
                slices,
                coverage,
            });
        }
        Ok(SquareLedger { cells })
    }

    /// 从仓内默认位置载入（`NT_CAPABILITY_SQUARE` 可覆盖路径）。
    pub fn load() -> Result<SquareLedger, SynthError> {
        let Some(path) = find_square_path() else {
            return Err(SynthError::SquareLoad {
                path: SQUARE_REL.to_owned(),
                message: format!(
                    "找不到幻方台账文件（已找：{SQUARE_REL}、可执行文件旁、源码树 ../../{SQUARE_REL}）；\
                     可用环境变量 NT_CAPABILITY_SQUARE 指定绝对路径"
                ),
            });
        };
        SquareLedger::load_from(&path)
    }

    /// 按 id 取格。
    pub fn cell(&self, id: &str) -> Option<&CellSpec> {
        self.cells.iter().find(|c| c.id == id)
    }

    /// 按「格 id + 切片 id」取切片。
    pub fn slice(&self, cell_id: &str, slice_id: &str) -> Option<(&CellSpec, &SliceSpec)> {
        let cell = self.cell(cell_id)?;
        let slice = cell.slices.iter().find(|s| s.id == slice_id)?;
        Some((cell, slice))
    }

    /// 某切片的覆盖分区条目（谁认领了它）。
    pub fn coverage_of(&self, cell_id: &str, slice_id: &str) -> Option<&CoverageEntry> {
        let cell = self.cell(cell_id)?;
        cell.coverage.iter().find(|e| e.slice == slice_id)
    }
}

/// 查找幻方台账文件：env 显式路径 > cwd > 可执行文件旁 > 源码树。
fn find_square_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("NT_CAPABILITY_SQUARE") {
        let p = p.trim();
        if !p.is_empty() {
            return Some(PathBuf::from(p));
        }
    }
    let mut candidates = vec![PathBuf::from(SQUARE_REL)];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(SQUARE_REL));
            candidates.push(dir.join("..").join(SQUARE_REL));
        }
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(SQUARE_REL),
    );
    candidates.into_iter().find(|p| p.is_file())
}

/// 台账文档（只取格 / 契约 / 覆盖；其余字段忽略）。
#[derive(Debug, Deserialize)]
struct SquareDoc {
    #[serde(default)]
    schema: String,
    #[serde(default)]
    cells: Vec<CellDoc>,
}

#[derive(Debug, Deserialize)]
struct CellDoc {
    id: String,
    #[serde(default)]
    row: String,
    #[serde(default)]
    col: String,
    #[serde(default)]
    provides: Vec<String>,
    #[serde(default)]
    contract: Option<CellContractDoc>,
    #[serde(default)]
    coverage: Vec<CoverageDoc>,
}

#[derive(Debug, Deserialize, Default)]
struct CellContractDoc {
    #[serde(default)]
    slices: Vec<SliceDoc>,
}

#[derive(Debug, Deserialize)]
struct SliceDoc {
    id: String,
    #[serde(default)]
    input: String,
    #[serde(default)]
    output: String,
    #[serde(default)]
    recipeable: bool,
}

#[derive(Debug, Deserialize)]
struct CoverageDoc {
    slice: String,
    #[serde(default)]
    recipe: Option<String>,
    #[serde(default)]
    legacy: Option<String>,
}

/// **投影口径**：契约串 → 合成目标签名。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Projection {
    /// 契约串的**头部类型名**（记录型描述 `Name { … }` ⇒ `Name`；字段不解析）。
    HeadTypeName,
    /// 调用方显式给定（契约串投影不出类型名时的唯一出路；一致性由本模块校验）。
    CallerProvided,
}

impl std::fmt::Display for Projection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Projection::HeadTypeName => write!(f, "契约串的头部类型名（名字级）"),
            Projection::CallerProvided => write!(f, "调用方显式给定（已与契约串逐字核对）"),
        }
    }
}

/// **切片目标**：契约 → 合成目标的投影结果（**名字级**）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliceGoal {
    /// 格 id。
    pub cell_id: String,
    /// 切片 id。
    pub slice_id: String,
    /// 契约端口（= 格的 `provides[0]`；`implements.contract` 逐字取它）。
    pub contract_port: String,
    /// 投影口径。
    pub projection: Projection,
    /// 目标签名串（如 `InputAdmission -> AdmissionVerdict`）。
    pub goal_text: String,
    /// 输入契约串原文（留证：字段结构**未被解析**）。
    pub contract_input: String,
    /// 输出契约串原文。
    pub contract_output: String,
    /// 目标里**按具体类型处理**的名字（基里没声明过的也在内）。
    pub concrete_names: BTreeSet<String>,
    /// 如实披露（投影的损失、一致性是否核过）。
    pub notes: Vec<String>,
}

impl SliceGoal {
    /// 目标签名串（切片视角的「目标」）。
    pub fn goal_text(&self) -> &str {
        &self.goal_text
    }
}

/// **`implements` 声明**（ADR §4.8 裁决二：recipe 侧声明「我实现哪个契约端口的哪个切片」）。
///
/// **机器生成**：契约端口来自**格**（`provides[0]`），切片 id 来自**被选中的切片**
/// ⇒ 落格时不再需要人抄这两个值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Implements {
    /// 契约端口（逐字等于格的 `provides[0]`）。
    pub contract: String,
    /// 切片 id。
    pub slice: String,
}

impl Implements {
    /// **单行** JSON 片段（可直接粘进 recipe 清单的 `implements` 字段）。
    ///
    /// 为什么是单行：落格时人要把它**照抄**进清单 ⇒ 越短越不容易抄错；
    /// 逐字可核性由「解析回同一份对象」保证（不是靠排版）。
    pub fn to_json(&self) -> String {
        format!(
            "{{\"contract\": {}, \"slice\": {}}}",
            json_string(&self.contract),
            json_string(&self.slice)
        )
    }
}

/// **可直接落进 recipe 清单的机器生成部分**。
///
/// 为什么只有一部分：清单里 `pipeline`（真正的行为）、`selftest`、`fallback`、
/// `cache`、`cost`、`source_refs`、`license`、`id`、`version`、`trust`、
/// `provides`（**实例端口**，运行期按动词集合派生）**都不是合成器能产的**
/// ⇒ 机器生成只覆盖「项 + 契约 + implements + 坐标」这一层。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestDraft {
    /// `implements` 声明。
    pub implements: Implements,
    /// 项（核内规范化文本 ⇒ 与清单 `term` 字段同形，可直接落）。
    pub term: String,
    /// 用到的基元素（primitive + law；与 ADR §6.1 示例同形）。
    pub basis_refs: Vec<String>,
    /// 契约串（输入侧，原文）。
    pub contract_input: String,
    /// 契约串（输出侧，原文）。
    pub contract_output: String,
    /// 格的行坐标。
    pub row: String,
    /// 格的列坐标。
    pub col: String,
}

impl ManifestDraft {
    /// 清单片段（JSON 对象；只含机器能生成的字段）。
    pub fn to_json(&self) -> String {
        let refs = self
            .basis_refs
            .iter()
            .map(|r| json_string(r))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "{{\n  \"implements\": {},\n  \"term\": {},\n  \"basis_refs\": [{}],\n  \
             \"contract\": {{\n    \"input\": {},\n    \"output\": {}\n  }},\n  \"row\": {},\n  \"col\": {}\n}}",
            self.implements.to_json(),
            json_string(&self.term),
            refs,
            json_string(&self.contract_input),
            json_string(&self.contract_output),
            json_string(&self.row),
            json_string(&self.col),
        )
    }
}

/// JSON 字符串字面量（最小转义；不引新依赖）。
fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 切片视角的缺口排序：**指名这个切片的目标类型**的缺口排前面。
///
/// 为什么：合成器会报一批**与目标无关**的缺口（`bind` 的二元组、`guard` 的
/// `Evidence`……，来自 `probe_laws`）⇒ 混在前面会盖住「这个切片缺什么」的真话。
fn slice_gap_order<'a>(gaps: &'a [Gap], goal: &SliceGoal) -> Vec<&'a Gap> {
    let mut specific: Vec<&Gap> = Vec::new();
    let mut rest: Vec<&Gap> = Vec::new();
    for g in gaps {
        let names_goal = match g {
            Gap::MissingProducer { ty, .. } | Gap::MissingInput { ty, .. } => {
                goal.concrete_names.contains(ty)
            }
            _ => false,
        };
        if names_goal {
            specific.push(g);
        } else {
            rest.push(g);
        }
    }
    specific.extend(rest);
    specific
}

/// **合成成功（切片视角）**：项 + 机器生成的 `implements` + 清单片段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliceSolution {
    /// 目标（契约 → 签名的投影结果）。
    pub goal: SliceGoal,
    /// 合成出的项与证据。
    pub solution: SynthSolution,
    /// **机器生成**的 `implements` 声明。
    pub implements: Implements,
    /// 可直接落进 recipe 清单的机器生成部分。
    pub draft: ManifestDraft,
    /// 该切片当前由谁覆盖（`coverage` 分区；已有覆盖 ⇒ 别再叠一个）。
    pub covered_by: Option<String>,
}

impl std::fmt::Display for SliceSolution {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "synthesize: OK（切片投影）")?;
        writeln!(
            f,
            "  格: {}（{}-{}）  契约端口: {}",
            self.goal.cell_id, self.draft.row, self.draft.col, self.goal.contract_port
        )?;
        writeln!(f, "  切片: {}", self.goal.slice_id)?;
        writeln!(
            f,
            "  目标签名: {}（投影口径：{}）",
            self.goal.goal_text, self.goal.projection
        )?;
        self.solution.write_detail(f)?;
        writeln!(f, "  implements: {}", self.implements.to_json())?;
        if let Some(c) = &self.covered_by {
            writeln!(f, "  注: 该切片当前由 `{c}` 覆盖（⇒ 别再叠一个实现）")?;
        }
        writeln!(f, "  清单片段: {}", self.draft.to_json())?;
        for n in &self.goal.notes {
            writeln!(f, "  注: {n}")?;
        }
        Ok(())
    }
}

/// **合成失败（切片视角）**：缺口 + 「这个切片缺什么」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliceHole {
    /// 目标（契约 → 签名的投影结果）。
    pub goal: SliceGoal,
    /// 合成器的原始缺口报告。
    pub report: HoleReport,
    /// 该切片当前由谁覆盖。
    pub covered_by: Option<String>,
}

impl std::fmt::Display for SliceHole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "synthesize: HOLE（切片投影）")?;
        writeln!(
            f,
            "  格: {}  契约端口: {}",
            self.goal.cell_id, self.goal.contract_port
        )?;
        writeln!(f, "  切片: {}", self.goal.slice_id)?;
        writeln!(
            f,
            "  目标签名: {}（投影口径：{}）",
            self.goal.goal_text, self.goal.projection
        )?;
        writeln!(f, "  契约串: 输入 = `{}`", self.goal.contract_input)?;
        writeln!(f, "          输出 = `{}`", self.goal.contract_output)?;
        if self.report.gaps.is_empty() {
            writeln!(f, "  这个切片缺什么: （无归类缺口）")?;
        } else {
            writeln!(f, "  这个切片缺什么:")?;
            // **切片自己的缺口排前面**：`probe_laws` 报的缺口（`bind`/`guard`/`Evidence`）
            // 与目标无关 ⇒ 混在前面会盖住「这个切片缺什么」的真话。
            for g in slice_gap_order(&self.report.gaps, &self.goal) {
                writeln!(f, "    · {}", slice_gap_phrase(g))?;
            }
        }
        if let Some(c) = &self.covered_by {
            writeln!(f, "  注: 该切片当前由 `{c}` 覆盖")?;
        }
        self.report.write_detail(f)?;
        for n in &self.goal.notes {
            writeln!(f, "  注: {n}")?;
        }
        Ok(())
    }
}

/// 把一条缺口翻译成**切片视角**的一句话。
///
/// **为什么不新增 `Gap` 类别**：既有七类已经覆盖切片视角的全部缺口
/// （缺产出者 / 缺输入方 / 缺连接 / 缺二元组 / 缺 Evidence / 缺替换项 / 缺一族），
/// 切片身份由 [`SliceHole`] 携带 ⇒ 新增类别只会让类别表膨胀而不增加信息。
fn slice_gap_phrase(gap: &Gap) -> String {
    match gap {
        Gap::MissingProducer { ty, .. } => {
            format!("缺一个能产出 `{ty}` 的 primitive（这个切片的输出侧没人接）")
        }
        Gap::MissingInput { ty, .. } => {
            format!("缺一个能接受 `{ty}` 输入的 primitive（这个切片的输入侧没人接）")
        }
        Gap::MissingLaw { from, to, .. } => {
            format!("缺一条能把 `{from}` 连到 `{to}` 的 law（两端都有能力，缺的是连接）")
        }
        Gap::MissingTupleInput { ty, .. } => {
            format!("缺二元组输入的 primitive（需要 `{ty}`）")
        }
        Gap::MissingEvidenceProducer { ty, .. } => {
            format!("缺产出 `{ty}` 的 primitive（`guard` 的前提）")
        }
        Gap::MissingSubstitution { law, .. } => {
            format!("`{law}` 需要调用方提供替换项（基里产不出「值」）")
        }
        Gap::MissingFamily { signature, .. } => {
            format!("缺一族同签名的项（至少两个不同项）：`{signature}`")
        }
    }
}

/// **切片合成**的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SliceOutcome {
    /// 找到了项（附机器生成的 `implements`）。
    ///
    /// 注意：载荷**装箱**（`Box`）—— `SliceSolution` 比 `SliceHole` 大出一个量级
    /// （clippy 的 large_enum_variant：变体尺寸差 >200 字节）⇒ 不装箱则每个
    /// `SliceOutcome` 值都要按大变体的尺寸搬运。消费方不受影响：`Box<T>` 自动解引用，
    /// 字段访问与 `Display` 都照旧。
    Found(Box<SliceSolution>),
    /// 没找到（附「这个切片缺什么」）。
    ///
    /// 同样**装箱**：`SliceHole` 也带一份 `HoleReport`（3 个 String ＋ 2 个 Vec ＋
    /// 2 个 usize）⇒ 与 `Found` 的尺寸差仍 >200 字节 ⇒ 只箱一边 clippy 仍会报
    /// `large_enum_variant`。两个变体都箱 ⇒ 枚举本体降到 2 个字。
    Hole(Box<SliceHole>),
}

impl std::fmt::Display for SliceOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SliceOutcome::Found(s) => write!(f, "{s}"),
            SliceOutcome::Hole(h) => write!(f, "{h}"),
        }
    }
}

/// **按切片合成**（生产入口）：目标来自切片的契约串，`implements` 机器生成。
///
/// - `square`：幻方台账（`nt.square/v2`）。
/// - `cell_id` / `slice_id`：要落格的格与切片。
/// - 返回 [`SliceOutcome::Found`]（项 + 机器生成的 `implements` + 清单片段）
///   或 [`SliceOutcome::Hole`]（这个切片缺什么）。
/// - 台账读不到 / 格或切片不存在 / 切片不可由 recipe 覆盖 / 契约串投影不出类型名
///   ⇒ **运行期错误**（`Err`），**不静默跳过**（跳过 = 谎报覆盖度）。
pub fn synthesize_slice(
    basis: &Basis,
    ledger: &CostLedger,
    square: &SquareLedger,
    cell_id: &str,
    slice_id: &str,
    opts: &SynthOptions,
) -> Result<SliceOutcome, SynthError> {
    synthesize_slice_inner(basis, ledger, square, cell_id, slice_id, None, opts)
}

/// **按切片合成（目标由调用方显式给定）**。
///
/// 什么时候用：契约串**投影不出**头部类型名时（如 `&str (untrusted text) - …`
/// 或 `ScanReport { … } + verdict() -> …`）⇒ 本模块**不臆造**类型名 ⇒
/// 由调用方给出目标签名，本模块只负责**校验一致性**
/// （给定的目标两端必须逐字等于切片契约串的头部类型名 —— 若契约串投影得出来；
/// 投影不出来时**如实披露「一致性未核」**，不假装核过）。
pub fn synthesize_slice_with_goal(
    basis: &Basis,
    ledger: &CostLedger,
    square: &SquareLedger,
    cell_id: &str,
    slice_id: &str,
    goal_text: &str,
    opts: &SynthOptions,
) -> Result<SliceOutcome, SynthError> {
    synthesize_slice_inner(basis, ledger, square, cell_id, slice_id, Some(goal_text), opts)
}

/// 切片合成的共同实现（目标来源二选一，其余步骤一致）。
fn synthesize_slice_inner(
    basis: &Basis,
    ledger: &CostLedger,
    square: &SquareLedger,
    cell_id: &str,
    slice_id: &str,
    goal_override: Option<&str>,
    opts: &SynthOptions,
) -> Result<SliceOutcome, SynthError> {
    let (cell, slice) = square.slice(cell_id, slice_id).ok_or_else(|| {
        let message = match square.cell(cell_id) {
            Some(c) => {
                let ids: Vec<&str> = c.slices.iter().map(|s| s.id.as_str()).collect();
                if ids.is_empty() {
                    format!("格 `{cell_id}` 存在，但它还没有声明任何契约切片")
                } else {
                    format!("格 `{cell_id}` 的切片有：{}", ids.join(", "))
                }
            }
            None => format!("台账里没有格 `{cell_id}`"),
        };
        SynthError::SliceNotFound {
            cell_id: cell_id.to_owned(),
            slice_id: slice_id.to_owned(),
            message,
        }
    })?;
    // `recipeable: false` 的切片**不许**由 recipe 认领（ADR §4.8 裁决二/四：
    // 纯谓词覆盖不了的那类切片必须诚实留在 legacy）⇒ 先拒，再谈合成。
    if !slice.recipeable {
        return Err(SynthError::SliceNotRecipeable {
            cell_id: cell_id.to_owned(),
            slice_id: slice_id.to_owned(),
        });
    }
    let goal = match goal_override {
        Some(text) => caller_goal(cell, slice, text)?,
        None => derive_slice_goal(cell, slice)?,
    };
    let covered_by = square
        .coverage_of(cell_id, slice_id)
        .and_then(|e| e.recipe.clone().or_else(|| e.legacy.clone()));

    // 目标里的两个类型名按**具体类型**处理（否则 Goal 语境把它们当变量 ⇒
    // 目标退化成「任意函数」⇒ 假通过）。
    let outcome = synthesize_concrete(basis, ledger, &goal.goal_text, &goal.concrete_names, opts)?;
    match outcome {
        SynthOutcome::Found(sol) => {
            let implements = Implements {
                contract: cell.contract_port.clone(),
                slice: slice.id.clone(),
            };
            let draft = ManifestDraft {
                implements: implements.clone(),
                term: sol.term.clone(),
                basis_refs: merged_basis_refs(&sol),
                contract_input: slice.input.clone(),
                contract_output: slice.output.clone(),
                row: cell.row.clone(),
                col: cell.col.clone(),
            };
            Ok(SliceOutcome::Found(Box::new(SliceSolution {
                goal,
                solution: sol,
                implements,
                draft,
                covered_by,
            })))
        }
        SynthOutcome::Hole(report) => Ok(SliceOutcome::Hole(Box::new(SliceHole {
            goal,
            report,
            covered_by,
        }))),
    }
}

/// 合成（目标的具体类型名由调用方追加）。
fn synthesize_concrete(
    basis: &Basis,
    ledger: &CostLedger,
    goal: &str,
    concrete: &BTreeSet<String>,
    opts: &SynthOptions,
) -> Result<SynthOutcome, SynthError> {
    let solutions = run_search(basis, ledger, goal, concrete, opts, opts.max_depth, true)?.solutions;
    if let Some(best) = solutions.into_iter().next() {
        return Ok(SynthOutcome::Found(best));
    }
    Ok(SynthOutcome::Hole(build_hole_report(
        basis, ledger, goal, concrete, opts,
    )))
}

/// 契约串 → 头部类型名（**名字级投影**；字段结构不解析）。
///
/// 口径（唯一且可测）：
/// - 整串是一个标识符 ⇒ 它就是头部类型名；
/// - 整串形如 `Name { … }`（花括号配平、其后**没有别的内容**）⇒ `Name`；
/// - 其余（`&str (untrusted text) - …`、`ScanReport { … } + verdict() -> …`、
///   空串、括号不配平……）⇒ **投影失败**（返回 `None`）⇒ 调用方必须报错
///   或显式给定目标，**不许**在这里编一个类型名。
fn head_type_name(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let bytes = t.as_bytes();
    let first = bytes[0];
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return None;
    }
    let mut end = 1usize;
    while end < bytes.len() {
        let c = bytes[end];
        if c.is_ascii_alphanumeric() || c == b'_' || c == b'\'' {
            end += 1;
        } else {
            break;
        }
    }
    let name = t[..end].to_owned();
    let rest = t[end..].trim();
    if rest.is_empty() {
        return Some(name);
    }
    if !rest.starts_with('{') || !rest.ends_with('}') || !braces_balanced(rest) {
        return None;
    }
    Some(name)
}

/// 花括号是否配平（记录型描述的边界检查）。
fn braces_balanced(text: &str) -> bool {
    let mut depth: i32 = 0;
    for c in text.chars() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

/// 由切片契约派生目标（**名字级投影**）。
fn derive_slice_goal(cell: &CellSpec, slice: &SliceSpec) -> Result<SliceGoal, SynthError> {
    let input_head = head_type_name(&slice.input).ok_or_else(|| SynthError::SliceContract {
        cell_id: cell.id.clone(),
        slice_id: slice.id.clone(),
        message: format!(
            "输入契约串投影不出头部类型名：`{}`（本模块不臆造类型名 ⇒ 请改台账的契约串，\
             或由调用方显式给定目标签名）",
            slice.input
        ),
    })?;
    let output_head = head_type_name(&slice.output).ok_or_else(|| SynthError::SliceContract {
        cell_id: cell.id.clone(),
        slice_id: slice.id.clone(),
        message: format!(
            "输出契约串投影不出头部类型名：`{}`（本模块不臆造类型名 ⇒ 请改台账的契约串，\
             或由调用方显式给定目标签名）",
            slice.output
        ),
    })?;
    // 头部名必须是项语言里的合法类型名（否则核内那一关根本解析不了它）。
    let empty = BTreeSet::new();
    for name in [&input_head, &output_head] {
        let ok = matches!(parse_ty(name, Mode::Contract, &empty), Ok(Ty::Con(ref n)) if n == name);
        if !ok {
            return Err(SynthError::SliceContract {
                cell_id: cell.id.clone(),
                slice_id: slice.id.clone(),
                message: format!("头部类型名 `{name}` 不是项语言里的合法类型名"),
            });
        }
    }
    let mut concrete = BTreeSet::new();
    concrete.insert(input_head.clone());
    concrete.insert(output_head.clone());
    Ok(SliceGoal {
        cell_id: cell.id.clone(),
        slice_id: slice.id.clone(),
        contract_port: cell.contract_port.clone(),
        projection: Projection::HeadTypeName,
        goal_text: format!("{input_head} -> {output_head}"),
        contract_input: slice.input.clone(),
        contract_output: slice.output.clone(),
        concrete_names: concrete,
        notes: vec![
            "目标由**契约串的头部类型名**投影而来（记录型描述的字段结构**未被解析** ⇒ 投影是名字级的）"
                .to_owned(),
            "这两个类型名按**具体类型**参与搜索（否则 Goal 语境会把基里没声明过的名字当变量 ⇒ 假通过）"
                .to_owned(),
        ],
    })
}

/// 由调用方显式给定的目标（并**校验**与切片契约的一致性）。
fn caller_goal(cell: &CellSpec, slice: &SliceSpec, text: &str) -> Result<SliceGoal, SynthError> {
    // 显式目标里的名字一律按**具体类型**解析（调用方给的是类型名，不是形参）。
    let empty = BTreeSet::new();
    let ty = parse_ty(text, Mode::Contract, &empty).map_err(|message| SynthError::GoalSyntax {
        message: format!("显式目标签名 `{text}` 解析失败: {message}"),
    })?;
    let mut concrete = BTreeSet::new();
    collect_con_names(&ty, &mut concrete);
    let Ty::Arrow(input, output) = ty else {
        return Err(SynthError::GoalSyntax {
            message: format!("显式目标签名必须是函数类型 `A -> B`，实得 `{ty}`"),
        });
    };
    let mut notes: Vec<String> = Vec::new();
    match (head_type_name(&slice.input), head_type_name(&slice.output)) {
        (Some(in_head), Some(out_head)) => {
            if *input != Ty::Con(in_head.clone()) || *output != Ty::Con(out_head.clone()) {
                return Err(SynthError::GoalMismatch {
                    cell_id: cell.id.clone(),
                    slice_id: slice.id.clone(),
                    message: format!(
                        "给定目标 `{text}` 与切片契约不一致（契约串投影出的目标是 `{in_head} -> {out_head}`）"
                    ),
                });
            }
            notes.push("显式目标与切片契约的**头部类型名**逐字相符（一致性已核）".to_owned());
        }
        _ => {
            notes.push(
                "⚠️ 契约串投影不出头部类型名 ⇒ 显式目标与切片契约的一致性**未核**（只记账，不假装核过）"
                    .to_owned(),
            );
        }
    }
    Ok(SliceGoal {
        cell_id: cell.id.clone(),
        slice_id: slice.id.clone(),
        contract_port: cell.contract_port.clone(),
        projection: Projection::CallerProvided,
        goal_text: text.to_owned(),
        contract_input: slice.input.clone(),
        contract_output: slice.output.clone(),
        concrete_names: concrete,
        notes,
    })
}

/// 收集类型树里的具体类型名。
fn collect_con_names(ty: &Ty, out: &mut BTreeSet<String>) {
    match ty {
        Ty::Con(n) => {
            out.insert(n.clone());
        }
        Ty::Var(_) => {}
        Ty::Arrow(a, b) => {
            collect_con_names(a, out);
            collect_con_names(b, out);
        }
        Ty::Tuple(xs) => {
            for x in xs {
                collect_con_names(x, out);
            }
        }
        Ty::Family(t) => collect_con_names(t, out),
    }
}

/// 清单 `basis_refs` 用的基元素清单（primitive + law；与 ADR §6.1 示例同形）。
fn merged_basis_refs(sol: &SynthSolution) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in sol.primitives.iter().chain(sol.laws.iter()) {
        if !out.contains(r) {
            out.push(r.clone());
        }
    }
    out
}

// ─── 测试 ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// **真实基台账**（仓内真源）——测试必须用它，不能只靠自造基。
    fn real_basis() -> Basis {
        Basis::load().expect("仓内必须存在 config/capability-basis.json")
    }

    /// **真实成本台账**（同一个文件）。
    fn real_ledger() -> CostLedger {
        CostLedger::load().expect("仓内必须存在 config/capability-basis.json")
    }

    /// **带具体类型的基**（补充夹具，**不是**唯一依据）。
    ///
    /// 仓内基的 9 个 primitive 契约全是 `Any -> Any` ⇒ 只能测结构；
    /// 「输入类型接得上」这类真类型关系必须有一个声明了具体类型的基。
    fn typed_basis() -> Basis {
        Basis {
            primitives: vec![
                nt_term::Primitive {
                    id: "p.int.read".to_owned(),
                    kind: "read".to_owned(),
                    input: "Int".to_owned(),
                    output: "Text".to_owned(),
                },
                nt_term::Primitive {
                    id: "p.text.write".to_owned(),
                    kind: "write".to_owned(),
                    input: "Text".to_owned(),
                    output: "Bool".to_owned(),
                },
                nt_term::Primitive {
                    id: "p.bool.read".to_owned(),
                    kind: "read".to_owned(),
                    input: "Bool".to_owned(),
                    output: "Int".to_owned(),
                },
                nt_term::Primitive {
                    id: "p.pure.kernel".to_owned(),
                    kind: "pure".to_owned(),
                    input: "Any".to_owned(),
                    output: "Any".to_owned(),
                },
            ],
            laws: typed_laws(),
            effect_kinds: vec![
                "read".to_owned(),
                "write".to_owned(),
                "call".to_owned(),
                "emit".to_owned(),
                "observe".to_owned(),
                "wait".to_owned(),
                "random".to_owned(),
                "clock".to_owned(),
            ],
        }
    }

    fn typed_laws() -> Vec<nt_term::Law> {
        vec![
            nt_term::Law { id: "l.lift".to_owned(), signature: "A -> A".to_owned(), requires: vec![] },
            nt_term::Law {
                id: "l.seq".to_owned(),
                signature: "(A -> B, B -> C) -> (A -> C)".to_owned(),
                requires: vec![],
            },
            nt_term::Law {
                id: "l.par".to_owned(),
                signature: "(A -> B, C -> D) -> ((A, C) -> (B, D))".to_owned(),
                requires: vec!["effect_non_conflict".to_owned()],
            },
            nt_term::Law {
                id: "l.alt".to_owned(),
                signature: "(A -> B, A -> B) -> (A -> B)".to_owned(),
                requires: vec!["selection_policy".to_owned()],
            },
            nt_term::Law {
                id: "l.iter".to_owned(),
                signature: "(A -> A) -> (A -> A)".to_owned(),
                requires: vec!["termination_measure".to_owned()],
            },
            nt_term::Law {
                id: "l.bind".to_owned(),
                signature: "((A, Theta) -> B, Theta) -> (A -> B)".to_owned(),
                requires: vec!["substitution".to_owned()],
            },
            nt_term::Law {
                id: "l.adapt".to_owned(),
                signature: "(A -> B, B -> B') -> (A -> B')".to_owned(),
                requires: vec!["adapter_contract".to_owned()],
            },
            nt_term::Law {
                id: "l.guard".to_owned(),
                signature: "(A -> B, B -> Evidence) -> (A -> B)".to_owned(),
                requires: vec!["evidence".to_owned()],
            },
            nt_term::Law {
                id: "l.compress".to_owned(),
                signature: "{A_i -> B_i} -> ((A_i, Sigma) -> B_i)".to_owned(),
                requires: vec!["anti_unification".to_owned()],
            },
        ]
    }

    /// 目标签名可达 ⇒ 给出项 + 成本明细 + 基元素 id 列表。
    #[test]
    fn 目标可达时给出项与成本明细() {
        let basis = real_basis();
        let ledger = real_ledger();
        let outcome = synthesize_with_ledger(&basis, &ledger, "Any -> Any", &SynthOptions::default())
            .expect("合成不该报运行期错误");
        let SynthOutcome::Found(sol) = outcome else {
            panic!("`Any -> Any` 必须可达（基里有 9 个 `Any -> Any` 的 primitive）");
        };
        assert_eq!(sol.term, "p.pure.kernel", "应挑最便宜的那一个");
        assert_eq!(sol.cost.description_length, 1);
        assert_eq!(sol.cost.latency_ms, 0);
        assert_eq!(sol.cost.risk, 0, "pure 的风险权重是 0");
        assert_eq!(sol.cost.total, 1);
        assert_eq!(sol.primitives, vec!["p.pure.kernel".to_owned()]);
        assert!(sol.laws.is_empty(), "最优解不该用到 law");
        assert_eq!(sol.signature, "Any -> Any");
        assert!(!sol.notes.is_empty(), "证据（核内检查结论）必须给出");
    }

    /// 目标不可达 ⇒ 返回 `Hole` 且缺口描述非空。
    ///
    /// 目标用 `Any -> Evidence`：`Evidence` 是基里**声明过**的具体类型
    /// （⇒ 目标侧按具体类型处理，不是变量），而基里**没有任何 primitive
    /// 产出 `Evidence`** ⇒ 真的不可达。
    ///
    /// 口径提醒：目标侧的名字若基里**没声明过**（如 `Int`），它按**变量**处理
    /// （与核内 `TyMode::Goal` 一致）⇒ `Int -> Any` 其实是「任意函数」⇒ 可达。
    /// 这是核内的既有口径，本模块不擅自改。
    #[test]
    fn 目标不可达时给出非空缺口描述() {
        let basis = real_basis();
        let ledger = real_ledger();
        let outcome = synthesize_with_ledger(&basis, &ledger, "Any -> Evidence", &SynthOptions::default())
            .expect("合成不该报运行期错误");
        let SynthOutcome::Hole(hole) = outcome else {
            panic!("`Any -> Evidence` 在当前基上不可达（没有 primitive 产出 `Evidence`）");
        };
        assert!(!hole.gaps.is_empty(), "缺口描述不得为空");
        assert!(
            hole.gaps.iter().any(|g| matches!(g, Gap::MissingProducer { ty, .. } if ty == "Evidence")),
            "必须指出「缺能产出 Evidence 的 primitive」：{:?}",
            hole.gaps
        );
        assert_eq!(hole.verdict, Verdict::Unreachable, "穷尽搜索后应判不可达");
        assert_eq!(hole.goal_text, "Any -> Evidence");
        assert_eq!(hole.goal_input, "Any");
        assert_eq!(hole.goal_output, "Evidence");
        assert!(!hole.examined.is_empty(), "必须列出已考察的 primitive/law");
        // 不得变成「建议加一个模块」。
        let text = hole.to_string();
        assert!(!text.contains("建议加模块"), "Hole 不得变成「加模块」建议：{text}");
    }

    /// 类型不合的候选**被丢弃**（不得「检查失败就当通过」）。
    #[test]
    fn 类型不合的候选被丢弃() {
        let basis = real_basis();
        let ledger = real_ledger();
        // 真实基：所有 primitive 的输出都是 `Any` ⇒ `Evidence` 输出全部不合。
        let outcome =
            synthesize_with_ledger(&basis, &ledger, "Any -> Evidence", &SynthOptions::default())
                .expect("合成不该报运行期错误");
        let SynthOutcome::Hole(hole) = outcome else {
            panic!("`Any -> Evidence` 必须不可达");
        };
        let rejected: Vec<&Examined> = hole
            .examined
            .iter()
            .filter(|e| e.role == ExaminedRole::Primitive && e.verdict.contains("输出类型不合"))
            .collect();
        assert!(
            rejected.len() >= 9,
            "9 个 primitive 都应因输出类型不合被丢弃，实得 {}",
            rejected.len()
        );
        assert!(
            !hole.examined.iter().any(|e| e.verdict.contains("已合成候选")),
            "不合的候选不得出现在成功记录里：{:?}",
            hole.examined
        );

        // 带具体类型的基：形状相近但接不上的候选（`p.bool.read`）不得被选中。
        let tb = typed_basis();
        let tl = CostLedger::load().expect("成本台账");
        let sol = synthesize_with_ledger(&tb, &tl, "Int -> Bool", &SynthOptions::default())
            .expect("合成不该报运行期错误");
        let SynthOutcome::Found(sol) = sol else {
            panic!("`Int -> Bool` 在带类型的基上可达（int.read → text.write）");
        };
        assert!(sol.term.contains("p.text.write"), "实得 {}", sol.term);
        assert!(
            !sol.term.contains("p.bool.read"),
            "接不上的候选不得被选中：{}",
            sol.term
        );
        assert_eq!(sol.signature, "Int -> Bool");
    }

    /// 预算太小 ⇒ 明确报「预算不足」而不是「找不到」。
    #[test]
    fn 预算太小时报预算不足() {
        let basis = real_basis();
        let ledger = real_ledger();
        let opts = SynthOptions { budget: 0, ..SynthOptions::default() };
        let outcome = synthesize_with_ledger(&basis, &ledger, "Any -> Any", &opts)
            .expect("合成不该报运行期错误");
        let SynthOutcome::Hole(hole) = outcome else {
            panic!("预算 0 时任何项都超预算 ⇒ 必须报 Hole");
        };
        assert_eq!(
            hole.verdict,
            Verdict::LimitReached,
            "预算不足必须与「不可达」分开：{:?}",
            hole.notes
        );
        assert!(
            hole.notes.iter().any(|n| n.contains("不能断言不可达")),
            "必须明写「不能断言不可达」：{:?}",
            hole.notes
        );
        assert_eq!(hole.budget, 0);
    }

    /// 深度上限生效。
    #[test]
    fn 深度上限生效() {
        let tb = typed_basis();
        let tl = CostLedger::load().expect("成本台账");
        // 深度 0 ⇒ 只允许 primitive ⇒ `Int -> Bool` 需要组合 ⇒ 不可达。
        let shallow = SynthOptions { max_depth: 0, ..SynthOptions::default() };
        let outcome = synthesize_with_ledger(&tb, &tl, "Int -> Bool", &shallow)
            .expect("合成不该报运行期错误");
        let SynthOutcome::Hole(hole) = outcome else {
            panic!("深度 0 时不得用 law 组合出 `Int -> Bool`");
        };
        assert_eq!(hole.verdict, Verdict::LimitReached, "深度不足须与不可达分开");
        assert!(hole.notes.iter().any(|n| n.contains("深度")), "{:?}", hole.notes);

        // 深度 1 ⇒ 够用。
        let deep = SynthOptions { max_depth: 1, ..SynthOptions::default() };
        let outcome = synthesize_with_ledger(&tb, &tl, "Int -> Bool", &deep)
            .expect("合成不该报运行期错误");
        assert!(
            matches!(outcome, SynthOutcome::Found(_)),
            "深度 1 必须够用：{outcome:?}"
        );

        // 真实基：深度 0 时最优解不得用到任何 law。
        let basis = real_basis();
        let ledger = real_ledger();
        let outcome = synthesize_with_ledger(&basis, &ledger, "Any -> Any", &shallow)
            .expect("合成不该报运行期错误");
        let SynthOutcome::Found(sol) = outcome else {
            panic!("深度 0 时 primitive 仍可用");
        };
        assert_eq!(sol.depth, 0);
        assert!(sol.laws.is_empty(), "深度 0 时不得用 law：{}", sol.term);
    }

    /// 最优性：两个候选都满足时取**描述长度更短**的。
    #[test]
    fn 最优解取描述长度更短的() {
        let basis = real_basis();
        let ledger = real_ledger();
        let all = synthesize_all_with_ledger(&basis, &ledger, "Any -> Any", &SynthOptions::default())
            .expect("合成不该报运行期错误");
        assert!(all.len() >= 2, "应有多个候选可比：{:?}", all.len());
        let min_len = all.iter().map(|s| s.cost.description_length).min().expect("非空");
        let min_total = all.iter().map(|s| s.cost.total).min().expect("非空");
        assert_eq!(
            all[0].cost.description_length, min_len,
            "最优解必须是最短的：{} vs {:?}",
            all[0].term,
            all.iter().map(|s| s.term.clone()).collect::<Vec<_>>()
        );
        assert_eq!(all[0].cost.total, min_total, "最优解必须是最便宜的");
        assert_eq!(all[0].term, "p.pure.kernel");
        // 必须存在**更长的**合法候选（否则「更短者胜」这条判据是空转）。
        assert!(
            all.iter().any(|s| s.cost.description_length > min_len),
            "应有更长的候选可比：{:?}",
            all.iter().map(|s| s.term.clone()).collect::<Vec<_>>()
        );
        // 更长的候选确实满足同一目标（⇒ 两条判据真的在同一个集合上比较）。
        let longer = all
            .iter()
            .find(|s| s.cost.description_length > min_len)
            .expect("更长的候选");
        assert_eq!(longer.signature, "Any -> Any");
    }

    /// 成本台账与基台账必须一致（防两处投影漂移）。
    #[test]
    fn 成本台账与基台账的primitive集合一致() {
        let basis = real_basis();
        let ledger = real_ledger();
        let mut from_basis = basis.primitive_ids();
        let mut from_ledger = ledger.primitive_ids();
        from_basis.sort();
        from_ledger.sort();
        assert_eq!(
            from_basis, from_ledger,
            "成本台账与基台账的 primitive 集合必须一致（同一份真源文件的两次投影）"
        );
    }

    /// 风险权重按效果种类递增（`write`/`call`/`emit` 高于 `read`/`observe`/`pure`）。
    #[test]
    fn 风险权重按效果种类递增() {
        assert!(risk_weight("pure") < risk_weight("read"));
        assert!(risk_weight("read") < risk_weight("call"));
        assert!(risk_weight("call") <= risk_weight("write"));
        assert!(risk_weight("emit") <= risk_weight("write"));
        assert!(risk_weight("observe") < risk_weight("emit"));
        // 未知种类按最保守计（fail-closed）。
        assert_eq!(risk_weight("不存在的种类"), risk_weight("write"));
    }

    /// `bind`/`guard` 的缺口必须被如实报出（基里没有二元组 / Evidence primitive）。
    #[test]
    fn bind与guard的缺口被如实报出() {
        let basis = real_basis();
        let ledger = real_ledger();
        let outcome =
            synthesize_with_ledger(&basis, &ledger, "Any -> Evidence", &SynthOptions::default())
                .expect("合成不该报运行期错误");
        let SynthOutcome::Hole(hole) = outcome else {
            panic!("必须报 Hole");
        };
        assert!(
            hole.gaps.iter().any(|g| matches!(g, Gap::MissingTupleInput { .. })),
            "必须报「缺二元组输入的 primitive」：{:?}",
            hole.gaps
        );
        assert!(
            hole.gaps.iter().any(|g| matches!(g, Gap::MissingEvidenceProducer { .. })),
            "必须报「缺产出 Evidence 的 primitive」：{:?}",
            hole.gaps
        );
        assert!(
            hole.gaps.iter().any(|g| matches!(g, Gap::MissingSubstitution { .. })),
            "必须报「缺替换项」：{:?}",
            hole.gaps
        );
    }

    /// `Hole` 报告的「已考察」必须**针对这个目标**（不是把递归深处的记录混进来）。
    #[test]
    fn Hole报告的已考察清单针对本目标() {
        let basis = real_basis();
        let ledger = real_ledger();
        let outcome =
            synthesize_with_ledger(&basis, &ledger, "Any -> Evidence", &SynthOptions::default())
                .expect("合成不该报运行期错误");
        let SynthOutcome::Hole(hole) = outcome else {
            panic!("必须报 Hole");
        };
        assert!(
            hole.examined.iter().any(|e| e.role == ExaminedRole::Primitive),
            "必须列出考察过的 primitive：{:?}",
            hole.examined
        );
        assert!(
            hole.examined.iter().any(|e| e.role == ExaminedRole::Law),
            "必须列出考察过的 law：{:?}",
            hole.examined
        );
        for e in &hole.examined {
            assert_eq!(
                e.scope, "Any -> Evidence",
                "考察记录必须标出是在哪个需求下考察的（实得 `{}`）",
                e.scope
            );
        }
        // 报告里必须有「剪枝」的如实披露（当场可判死）。
        assert!(
            hole.notes.iter().any(|n| n.contains("剪枝")),
            "必须如实披露剪枝：{:?}",
            hole.notes
        );
    }

    /// 合成出的项必须能被**独立的**核内检查复核（证据可复核性）。
    #[test]
    fn 合成出的项能被独立复核() {
        let tb = typed_basis();
        let tl = CostLedger::load().expect("成本台账");
        let sol = synthesize_with_ledger(&tb, &tl, "Int -> Bool", &SynthOptions::default())
            .expect("合成不该报运行期错误");
        let SynthOutcome::Found(sol) = sol else {
            panic!("`Int -> Bool` 必须可达");
        };
        let report = nt_term::check_term_text(&tb, &sol.term, Some("Int -> Bool"), 64)
            .expect("合成出的项必须能独立通过核内类型检查");
        assert_eq!(report.signature, "Int -> Bool");
        // 成本明细必须与台账对得上：写操作的 primitive 风险权重是 4。
        let sol2 = synthesize_with_ledger(&tb, &tl, "Text -> Bool", &SynthOptions::default())
            .expect("合成不该报运行期错误");
        let SynthOutcome::Found(sol2) = sol2 else {
            panic!("`Text -> Bool` 必须可达（p.text.write）");
        };
        assert_eq!(sol2.term, "p.text.write");
        assert_eq!(sol2.cost.description_length, 1);
        assert_eq!(sol2.cost.risk, risk_weight("write"), "写操作的风险权重必须计入");
        assert_eq!(sol2.cost.total, 1 + risk_weight("write"));
    }

    /// 「预算不足」的结论必须**可操作**：报告里要给出「再加一层深度就能合成」的项。
    #[test]
    fn 预算不足的结论可操作() {
        let tb = typed_basis();
        let tl = CostLedger::load().expect("成本台账");
        let shallow = SynthOptions { max_depth: 0, ..SynthOptions::default() };
        let outcome = synthesize_with_ledger(&tb, &tl, "Int -> Bool", &shallow)
            .expect("合成不该报运行期错误");
        let SynthOutcome::Hole(hole) = outcome else {
            panic!("深度 0 时必须报 Hole");
        };
        assert_eq!(hole.verdict, Verdict::LimitReached);
        assert!(
            hole.notes
                .iter()
                .any(|n| n.contains("再加一层深度") && n.contains("p.text.write")),
            "必须给出「再加一层深度就能合成」的项：{:?}",
            hole.notes
        );
    }

    /// 目标串解析不了 ⇒ 运行期错误（与 `Hole` 严格区分）。
    #[test]
    fn 目标串解析不了时报运行期错误() {
        let basis = real_basis();
        let ledger = real_ledger();
        let err = synthesize_with_ledger(&basis, &ledger, "这不是类型", &SynthOptions::default())
            .expect_err("坏目标必须报错");
        assert!(matches!(err, SynthError::GoalSyntax { .. }), "实得 {err:?}");
        let err2 = synthesize_with_ledger(&basis, &ledger, "Any", &SynthOptions::default())
            .expect_err("非函数类型的目标必须报错");
        assert!(matches!(err2, SynthError::GoalSyntax { .. }), "实得 {err2:?}");
    }

    /// **语料门**：仓内现存的 recipe 的目标签名，合成器给出的项必须类型正确、
    /// 描述长度不超预算。
    ///
    /// 为什么这道门要有（不是「有测试就够了」）：合成器若只在自己的单测里跑 ⇒
    /// 它与**真实语料**没有绑定 ⇒ 清单里的目标签名坏了，没有任何东西会红。
    /// ⇒ 把「仓里现存的清单」当语料跑一遍（门对**真源**，不对夹具）。
    fn corpus_gate(dir: &Path, basis: &Basis, ledger: &CostLedger) -> Result<usize, String> {
        let opts = SynthOptions::default();
        let mut checked = 0usize;
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .map_err(|e| format!("读 cell 清单目录失败: {e}"))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
            .collect();
        files.sort();
        for path in files {
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("读 {} 失败: {e}", path.display()))?;
            let value: serde_json::Value = serde_json::from_str(&text)
                .map_err(|e| format!("解析 {} 失败: {e}", path.display()))?;
            let term = value
                .get("term")
                .and_then(|v| v.as_str())
                .ok_or_else(|| format!("{} 缺 term", path.display()))?;
            // 清单里的项本身必须类型正确（核内判定）。
            let report = nt_term::check_term_text(basis, term, None, opts.budget)
                .map_err(|e| format!("⛔ {} 的 term `{term}` 未通过类型检查: {e}", path.display()))?;
            assert!(
                report.description_length <= opts.budget,
                "⛔ {} 的描述长度 {} 超预算",
                path.display(),
                report.description_length
            );
            // **合成器必须能为这份清单的签名再合成一次**（合成 ≠ 只验良构）。
            let goal = report.signature.clone();
            let outcome = synthesize_with_ledger(basis, ledger, &goal, &opts)
                .map_err(|e| format!("⛔ {} 的签名 `{goal}` 合成报错: {e}", path.display()))?;
            let SynthOutcome::Found(sol) = outcome else {
                return Err(format!(
                    "⛔ {} 的签名 `{goal}` 合成失败（清单里的能力不该是合不出来的）",
                    path.display()
                ));
            };
            // 合成出的项必须**类型正确**且**描述长度不超预算**。
            nt_term::check_term_text(basis, &sol.term, Some(&goal), opts.budget).map_err(|e| {
                format!("⛔ {} 合成出的项 `{}` 类型不正确: {e}", path.display(), sol.term)
            })?;
            if sol.cost.description_length > opts.budget {
                return Err(format!(
                    "⛔ {} 合成出的项描述长度 {} 超预算 {}",
                    path.display(),
                    sol.cost.description_length,
                    opts.budget
                ));
            }
            checked += 1;
        }
        if checked == 0 {
            return Err("⛔ cell 清单目录存在却一份都没检查到（语料为空 ⇒ 门形同虚设）".to_owned());
        }
        Ok(checked)
    }

    #[test]
    fn 仓内每份CellManifest的目标都必须能合成() {
        let basis = real_basis();
        let ledger = real_ledger();
        // 语料目录：环境变量优先（与核内那条语料门同一口径），
        // 否则仓内默认位置。环境变量存在的**唯一正当用途**是**验证这道门会红**。
        let dir = match std::env::var_os("NT_CELL_MANIFESTS") {
            Some(d) => PathBuf::from(d),
            None => PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../config/cell-manifests"),
        };
        if !dir.is_dir() {
            eprintln!("[nt_synth] 跳过：没有 {}（本 checkout 无 cell 清单）", dir.display());
            return;
        }
        let checked = corpus_gate(&dir, &basis, &ledger).expect("仓内清单必须都能合成");
        eprintln!("[nt_synth] 已合成 {checked} 份 cell 清单");
    }

    /// **变异证据**：语料门对坏清单必须判红（否则这道门是空转）。
    ///
    /// 为什么用显式目录而不是环境变量：Rust 测试是**并行**的 ⇒ 在测试里改
    /// 环境变量会与别的测试抢同一个变量 ⇒ 变异证据走**显式目录入口**。
    #[test]
    fn 语料门对坏清单必须判红() {
        let basis = real_basis();
        let ledger = real_ledger();
        let dir = std::env::temp_dir().join(format!("nt_synth_bad_corpus_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("建临时语料目录");
        // 坏清单 1：项引用了基里不存在的 primitive。
        let bad_term = serde_json::json!({
            "schema": "nt.cell/v1",
            "id": "nt.bad.term",
            "term": "p.ghost.kernel",
            "basis_refs": []
        });
        std::fs::write(
            dir.join("nt.bad_term.json"),
            serde_json::to_string_pretty(&bad_term).expect("序列化"),
        )
        .expect("写坏清单");
        // 坏清单 2：项合法，但**删掉了 term 字段**。
        let no_term = serde_json::json!({ "schema": "nt.cell/v1", "id": "nt.no.term" });
        std::fs::write(
            dir.join("nt.no_term.json"),
            serde_json::to_string_pretty(&no_term).expect("序列化"),
        )
        .expect("写坏清单");

        let err = corpus_gate(&dir, &basis, &ledger).expect_err("坏清单必须判红");
        assert!(!err.is_empty(), "错误消息不得为空");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ─── 切片目标 / `implements` 落格链 ───────────────────────────────────

    /// **真实幻方台账**（仓内真源，schema v2）。
    fn real_square() -> SquareLedger {
        SquareLedger::load().expect("仓内必须存在 config/capability-square.json")
    }

    /// 仓内 cell 清单目录（环境变量优先，与既有语料门同一口径）。
    fn manifest_dir() -> PathBuf {
        match std::env::var_os("NT_CELL_MANIFESTS") {
            Some(d) => PathBuf::from(d),
            None => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/cell-manifests"),
        }
    }

    /// 造一个**内存台账**（变体测试用：仓内台账是只读真源，不能改）。
    fn synth_square(cell_id: &str, port: &str, slices: Vec<SliceSpec>) -> SquareLedger {
        SquareLedger {
            cells: vec![CellSpec {
                id: cell_id.to_owned(),
                row: "P".to_owned(),
                col: "G".to_owned(),
                contract_port: port.to_owned(),
                slices,
                coverage: Vec::new(),
            }],
        }
    }

    fn slice_spec(id: &str, input: &str, output: &str, recipeable: bool) -> SliceSpec {
        SliceSpec {
            id: id.to_owned(),
            input: input.to_owned(),
            output: output.to_owned(),
            recipeable,
        }
    }

    /// 基里有没有能产出该具体类型的 primitive（测试用的「诚实性判据」）。
    fn basis_has_producer(basis: &Basis, ty: &str) -> bool {
        let empty = BTreeSet::new();
        basis.primitives.iter().any(|p| {
            match parse_ty(&p.output, Mode::Contract, &empty) {
                Ok(out) => {
                    let mut s = Subst::default();
                    unify(&out, &Ty::Con(ty.to_owned()), &mut s).is_ok()
                }
                Err(_) => false,
            }
        })
    }

    /// 头部类型名的口径是**唯一且可测**的（投影不出来就不许猜）。
    #[test]
    fn 头部类型名的口径是唯一的() {
        assert_eq!(
            head_type_name("AdmissionVerdict { admitted: bool }"),
            Some("AdmissionVerdict".to_owned()),
            "记录型描述取头部类型名"
        );
        assert_eq!(head_type_name("Any"), Some("Any".to_owned()), "裸标识符就是类型名");
        assert_eq!(
            head_type_name("  MatchVerdict { match: bool }  "),
            Some("MatchVerdict".to_owned()),
            "首尾空白不算内容"
        );
        // 后面还有别的内容 ⇒ 投影不出来（不猜哪一段是类型名）。
        assert_eq!(
            head_type_name("ScanReport { hits: Vec<Hit> } + verdict() -> Verdict"),
            None,
            "带尾巴的描述投影不出来"
        );
        // 非标识符开头 ⇒ 投影不出来（仓内真实存在这种契约串）。
        assert_eq!(head_type_name("&str (untrusted text) - nt_x::scan(input: &str)"), None);
        // 花括号不配平 ⇒ 投影不出来。
        assert_eq!(head_type_name("Foo { bar: String"), None);
        // 空串 ⇒ 投影不出来。
        assert_eq!(head_type_name("   "), None);
    }

    /// 切片契约能投影成目标签名（**名字级**），契约端口取自格。
    ///
    /// 期望值**从台账现读**（不写死类型名）：台账里的契约串是**别的窗口**
    /// 也会改的活数据 ⇒ 写死类型名会让本测试在台账演进时假红。
    #[test]
    fn 切片契约能投影成目标签名() {
        let square = real_square();
        let (cell, slice) = square
            .slice("p_g", "input_length_admission")
            .expect("仓内必须有这个切片");
        assert!(!cell.contract_port.is_empty(), "契约端口必须非空");
        let goal = derive_slice_goal(cell, slice).expect("契约串必须投影得出");
        // 期望值由**契约串自己**推出（口径 = 头部类型名）。
        let in_head = head_type_name(&slice.input).expect("输入契约串必须投影得出");
        let out_head = head_type_name(&slice.output).expect("输出契约串必须投影得出");
        assert_eq!(goal.projection, Projection::HeadTypeName);
        assert_eq!(goal.goal_text, format!("{in_head} -> {out_head}"));
        assert!(goal.concrete_names.contains(&in_head));
        assert!(goal.concrete_names.contains(&out_head));
        assert_eq!(goal.contract_port, cell.contract_port);
        // 字段结构**没有被解析**（契约串原文留着 ⇒ 投影的损失可见）。
        assert_eq!(goal.contract_input, slice.input);
        assert_eq!(goal.contract_output, slice.output);
    }

    /// 契约串投影不出类型名 ⇒ **运行期错误**（不许臆造，不许静默跳过）。
    #[test]
    fn 契约串投影不出类型名时不臆造() {
        let square = synth_square(
            "t_x",
            "perception.test.v1",
            vec![slice_spec(
                "prose_slice",
                "&str (untrusted text) - nt_x::scan(input: &str)",
                "ScanReport { hits: Vec<Hit> }",
                true,
            )],
        );
        let basis = real_basis();
        let ledger = real_ledger();
        let err = synthesize_slice(
            &basis,
            &ledger,
            &square,
            "t_x",
            "prose_slice",
            &SynthOptions::default(),
        )
        .expect_err("投影不出就必须报错");
        assert!(matches!(err, SynthError::SliceContract { .. }), "实得 {err:?}");
    }

    /// 格或切片不存在 ⇒ 运行期错误（**不静默跳过**）。
    #[test]
    fn 格或切片不存在时报运行期错误() {
        let basis = real_basis();
        let ledger = real_ledger();
        let square = real_square();
        let err = synthesize_slice(
            &basis,
            &ledger,
            &square,
            "p_g",
            "no_such_slice",
            &SynthOptions::default(),
        )
        .expect_err("不存在的切片必须报错");
        assert!(matches!(err, SynthError::SliceNotFound { .. }), "实得 {err:?}");
        let err2 = synthesize_slice(
            &basis,
            &ledger,
            &square,
            "no_such_cell",
            "input_length_admission",
            &SynthOptions::default(),
        )
        .expect_err("不存在的格必须报错");
        assert!(matches!(err2, SynthError::SliceNotFound { .. }), "实得 {err2:?}");
    }

    /// `recipeable: false` 的切片**不许**由 recipe 认领 ⇒ 合成器先拒。
    #[test]
    fn 不可由recipe覆盖的切片被拒绝() {
        let basis = real_basis();
        let ledger = real_ledger();
        let square = real_square();
        let err = synthesize_slice(
            &basis,
            &ledger,
            &square,
            "p_g",
            "content_security",
            &SynthOptions::default(),
        )
        .expect_err("recipeable=false 的切片必须被拒");
        assert!(matches!(err, SynthError::SliceNotRecipeable { .. }), "实得 {err:?}");
    }

    /// 合成成功 ⇒ **机器生成** `implements` + 可落清单的片段。
    #[test]
    fn 合成成功时直接产出implements声明() {
        let basis = real_basis();
        let ledger = real_ledger();
        // `Any -> Any` 是当前基里唯一能被合成的签名（9 个 primitive 全是它）。
        let square = synth_square(
            "t_z",
            "perception.test.v1",
            vec![slice_spec("any_slice", "Any", "Any", true)],
        );
        let outcome = synthesize_slice(
            &basis,
            &ledger,
            &square,
            "t_z",
            "any_slice",
            &SynthOptions::default(),
        )
        .expect("投影与合成都不该报运行期错误");
        let SliceOutcome::Found(sol) = outcome else {
            panic!("`Any -> Any` 在当前基上必须可达");
        };
        assert_eq!(
            sol.implements,
            Implements {
                contract: "perception.test.v1".to_owned(),
                slice: "any_slice".to_owned()
            },
            "implements 必须由「格 + 切片」机器生成"
        );
        assert_eq!(sol.draft.term, "p.pure.kernel");
        assert_eq!(sol.draft.basis_refs, vec!["p.pure.kernel".to_owned()]);
        assert_eq!(sol.draft.row, "P");
        assert_eq!(sol.draft.col, "G");
        // 清单片段必须是合法 JSON，且 `implements` 与声明逐字相符。
        let parsed: serde_json::Value =
            serde_json::from_str(&sol.draft.to_json()).expect("清单片段必须是合法 JSON");
        let im = parsed.get("implements").expect("片段必须含 implements");
        assert_eq!(im.get("contract").and_then(|v| v.as_str()), Some("perception.test.v1"));
        assert_eq!(im.get("slice").and_then(|v| v.as_str()), Some("any_slice"));
    }

    /// **机器生成的 `implements` 必须与仓内已落地 recipe 手写的逐字相符**
    /// （⇒ 机器生成与人写同形 ⇒ 落格时不必再抄）。
    #[test]
    fn 机器生成的implements与仓内手写值逐字相符() {
        let square = real_square();
        let (cell, slice) = square
            .slice("p_g", "input_length_admission")
            .expect("仓内必须有这个切片");
        let generated = Implements {
            contract: cell.contract_port.clone(),
            slice: slice.id.clone(),
        };
        let path = manifest_dir().join("nt.input_length_gate.pure.json");
        let text = std::fs::read_to_string(&path).expect("仓内清单必须存在");
        let value: serde_json::Value = serde_json::from_str(&text).expect("清单必须是 JSON");
        let declared = value.get("implements").expect("清单必须声明 implements");
        assert_eq!(
            declared.get("contract").and_then(|v| v.as_str()),
            Some(generated.contract.as_str()),
            "契约端口必须逐字相符"
        );
        assert_eq!(
            declared.get("slice").and_then(|v| v.as_str()),
            Some(generated.slice.as_str()),
            "切片 id 必须逐字相符"
        );
        // 机器生成的 JSON 片段能被解析回同一份声明（逐字可核）。
        let parsed: serde_json::Value =
            serde_json::from_str(&generated.to_json()).expect("片段必须是合法 JSON");
        assert_eq!(parsed, *declared);
    }

    /// **切片视角的 `Hole`**：基里若没有任何 primitive 产出该切片的输出类型
    /// ⇒ 必须**如实报 Hole**，并点名这个切片缺什么（不许拿 `Any -> Any` 冒充）。
    ///
    /// 期望值**从台账现读**：输出类型名由契约串投影得出（台账是活数据）。
    #[test]
    fn 切片契约在当前基上如实报Hole() {
        let basis = real_basis();
        let ledger = real_ledger();
        let square = real_square();
        let outcome = synthesize_slice(
            &basis,
            &ledger,
            &square,
            "p_g",
            "input_length_admission",
            &SynthOptions::default(),
        )
        .expect("投影必须成功");
        // 判据跟着基与台账走（任一变了，结论跟着变 ⇒ 测试不会假红）。
        let (_, slice) = square
            .slice("p_g", "input_length_admission")
            .expect("仓内必须有这个切片");
        let out_head = head_type_name(&slice.output).expect("输出契约串必须投影得出");
        let has_producer = basis_has_producer(&basis, &out_head);
        match outcome {
            SliceOutcome::Hole(hole) => {
                assert!(!has_producer, "基里若有产出者，报 Hole 就是谎报");
                assert!(
                    hole.report.gaps.iter().any(|g| matches!(g, Gap::MissingProducer { ty, .. } if *ty == out_head)),
                    "必须指名道姓说出缺什么（期望 `{out_head}`）：{:?}",
                    hole.report.gaps
                );
                // 切片视角：报告要点名切片、契约端口，并给出「这个切片缺什么」。
                let text = hole.to_string();
                assert!(text.contains("input_length_admission"), "{text}");
                assert!(text.contains("perception.guard.v1"), "{text}");
                assert!(text.contains("这个切片缺什么"), "{text}");
            }
            SliceOutcome::Found(sol) => {
                assert!(has_producer, "基里没有产出者却给出项 ⇒ 假通过");
                assert_eq!(sol.solution.signature, sol.goal.goal_text);
            }
        }
    }

    /// **变体**：仓里**没有任何 primitive 能产出**的类型 ⇒ 必须报 `Hole`（不是通过）。
    #[test]
    fn 仓里没有任何primitive能产出的类型必须报Hole() {
        let basis = real_basis();
        let ledger = real_ledger();
        let square = synth_square(
            "t_y",
            "perception.phantom.v1",
            vec![slice_spec(
                "phantom_slice",
                "PhantomInput { text: String }",
                "PhantomVerdict { admitted: bool }",
                true,
            )],
        );
        let outcome = synthesize_slice(
            &basis,
            &ledger,
            &square,
            "t_y",
            "phantom_slice",
            &SynthOptions::default(),
        )
        .expect("投影必须成功（契约串是记录型）");
        let SliceOutcome::Hole(hole) = outcome else {
            panic!("仓里没有任何 primitive 能产出 `PhantomVerdict` ⇒ 必须报 Hole，不许通过");
        };
        assert!(
            hole.report.gaps.iter().any(|g| matches!(g, Gap::MissingProducer { ty, .. } if ty == "PhantomVerdict")),
            "缺口必须点名 `PhantomVerdict`：{:?}",
            hole.report.gaps
        );
        assert_eq!(hole.report.verdict, Verdict::Unreachable);
    }

    /// **对照夹具**：有产出者的切片必须给出项（⇒ 上一条不是「恒 Hole」的空门）。
    #[test]
    fn 有产出者的切片必须给出项() {
        let basis = real_basis();
        let ledger = real_ledger();
        let square = synth_square(
            "t_w",
            "perception.live.v1",
            vec![slice_spec("live_slice", "Any", "Any", true)],
        );
        let outcome = synthesize_slice(
            &basis,
            &ledger,
            &square,
            "t_w",
            "live_slice",
            &SynthOptions::default(),
        )
        .expect("合成不该报运行期错误");
        let SliceOutcome::Found(sol) = outcome else {
            panic!("`Any -> Any` 在当前基上必须可达：{outcome:?}");
        };
        assert_eq!(sol.solution.signature, "Any -> Any");
        assert_eq!(sol.goal.goal_text, "Any -> Any");
    }

    /// **切片语料门**的结论（可核对：真跑了几份、哪几份没有台账背书）。
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct SliceCorpusReport {
        /// 真正跑了切片合成的清单数。
        checked: usize,
        /// 台账里**还没声明**对应切片的清单（**不判红**，但必须喊出来）。
        unbacked: Vec<String>,
    }

    /// **切片语料门**：仓内已落地 recipe（带 `implements` 的那些）⇒ 用它的切片契约
    /// 当目标跑合成 ⇒ 要么给出项（类型正确 + 描述长度不超预算），
    /// 要么**如实报 Hole**（不许「通过」）。
    ///
    /// **判红的范围（为什么不是「一切不一致都判红」）**：
    /// - `implements` 缺字段 / 契约端口与切片**不配对** / 切片 id 在多格里出现
    ///   ⇒ **判红**（这些是清单与台账之间的真实矛盾）；
    /// - 切片 id **台账里还没声明** ⇒ **不判红，但必须喊出来**
    ///   （台账↔清单的对账归 `nt_square_audit.py` 那道门；共享工作树里
    ///   「清单先落、台账后补」是常态 ⇒ 在这里判红只会制造假红）。
    fn slice_corpus_gate(
        dir: &Path,
        basis: &Basis,
        ledger: &CostLedger,
        square: &SquareLedger,
    ) -> Result<SliceCorpusReport, String> {
        let opts = SynthOptions::default();
        let mut checked = 0usize;
        let mut unbacked: Vec<String> = Vec::new();
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .map_err(|e| format!("读 cell 清单目录失败: {e}"))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
            .collect();
        files.sort();
        for path in files {
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("读 {} 失败: {e}", path.display()))?;
            let value: serde_json::Value = serde_json::from_str(&text)
                .map_err(|e| format!("解析 {} 失败: {e}", path.display()))?;
            let Some(implements) = value.get("implements") else { continue; };
            let contract = implements
                .get("contract")
                .and_then(|v| v.as_str())
                .ok_or_else(|| format!("⛔ {} 的 implements 缺 contract", path.display()))?;
            let slice_id = implements
                .get("slice")
                .and_then(|v| v.as_str())
                .ok_or_else(|| format!("⛔ {} 的 implements 缺 slice", path.display()))?;
            // 切片 id 由台账里的**哪一格**声明 ⇒ 那一格的契约端口必须与清单逐字相符。
            let owners: Vec<&CellSpec> = square
                .cells
                .iter()
                .filter(|c| c.slices.iter().any(|s| s.id == slice_id))
                .collect();
            match owners.len() {
                0 => {
                    unbacked.push(format!(
                        "{}: 切片 `{slice_id}` 台账里还没声明（无台账背书 ⇒ 本门不判它）",
                        path.display()
                    ));
                    continue;
                }
                1 => {
                    let owner = owners[0];
                    if owner.contract_port != contract {
                        return Err(format!(
                            "⛔ {} 声明的契约端口 `{contract}` 与切片 `{slice_id}` 所属格 `{}` 的端口 `{}` 不配对",
                            path.display(),
                            owner.id,
                            owner.contract_port
                        ));
                    }
                }
                n => {
                    return Err(format!(
                        "⛔ {} 的切片 `{slice_id}` 在幻方台账的 {n} 格里都出现（implements 必须逐字可核 ⇒ 端口需消歧）",
                        path.display()
                    ));
                }
            }
            let cell = owners[0];
            let outcome = synthesize_slice(basis, ledger, square, &cell.id, slice_id, &opts)
                .map_err(|e| format!("⛔ {} 的切片 `{slice_id}` 合成报错: {e}", path.display()))?;
            match outcome {
                SliceOutcome::Found(sol) => {
                    if sol.solution.signature != sol.goal.goal_text {
                        return Err(format!(
                            "⛔ {} 合成出的项类型 `{}` 与切片契约 `{}` 不符",
                            path.display(),
                            sol.solution.signature,
                            sol.goal.goal_text
                        ));
                    }
                    if sol.solution.cost.description_length > opts.budget {
                        return Err(format!(
                            "⛔ {} 合成出的项描述长度 {} 超预算 {}",
                            path.display(),
                            sol.solution.cost.description_length,
                            opts.budget
                        ));
                    }
                    let declared = Implements {
                        contract: contract.to_owned(),
                        slice: slice_id.to_owned(),
                    };
                    if sol.implements != declared {
                        return Err(format!(
                            "⛔ {} 机器生成的 implements 与清单里手写的值不符",
                            path.display()
                        ));
                    }
                }
                SliceOutcome::Hole(hole) => {
                    if hole.report.gaps.is_empty() {
                        return Err(format!(
                            "⛔ {} 的切片 `{slice_id}` 报了 Hole 却没给缺口",
                            path.display()
                        ));
                    }
                }
            }
            checked += 1;
        }
        if checked == 0 {
            return Err(
                "⛔ 一份带 implements 的清单都没能跑切片合成（语料为空 ⇒ 门形同虚设）".to_owned(),
            );
        }
        for u in &unbacked {
            eprintln!("[nt_synth] 切片语料门跳过（台账未声明该切片）：{u}");
        }
        Ok(SliceCorpusReport { checked, unbacked })
    }

    #[test]
    fn 仓内每份带implements的清单都能对着切片契约合成() {
        let basis = real_basis();
        let ledger = real_ledger();
        let square = real_square();
        let dir = manifest_dir();
        if !dir.is_dir() {
            eprintln!("[nt_synth] 跳过：没有 {}（本 checkout 无 cell 清单）", dir.display());
            return;
        }
        let report = slice_corpus_gate(&dir, &basis, &ledger, &square)
            .expect("仓内带 implements 的清单必须能对着切片契约合成（或如实报 Hole）");
        eprintln!(
            "[nt_synth] 已对 {} 份带 implements 的清单跑过切片合成（无台账背书 {} 份）",
            report.checked,
            report.unbacked.len()
        );
    }

    /// **变异证据**：切片语料门对坏清单必须判红（否则这道门是空转）。
    #[test]
    fn 切片语料门对坏清单必须判红() {
        let basis = real_basis();
        let ledger = real_ledger();
        let square = real_square();
        let dir = std::env::temp_dir().join(format!("nt_synth_bad_slice_corpus_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("建临时语料目录");
        // 坏清单 1：`implements` 缺 `slice` 字段（声明残缺 ⇒ 不可核）。
        let missing = serde_json::json!({
            "schema": "nt.cell/v1",
            "id": "nt.bad.missing_slice",
            "implements": {"contract": "perception.guard.v1"}
        });
        std::fs::write(
            dir.join("nt.bad_missing.json"),
            serde_json::to_string_pretty(&missing).expect("序列化"),
        )
        .expect("写坏清单");
        // 坏清单 2：契约端口与切片**不配对**（切片属于 `perception.guard.v1`，
        // 清单却声明 `cognition.policy.v1` ⇒ 落格声明是假的）。
        let mismatched = serde_json::json!({
            "schema": "nt.cell/v1",
            "id": "nt.bad.mismatched",
            "implements": {"contract": "cognition.policy.v1", "slice": "input_length_admission"}
        });
        std::fs::write(
            dir.join("nt.bad_mismatched.json"),
            serde_json::to_string_pretty(&mismatched).expect("序列化"),
        )
        .expect("写坏清单");

        let err = slice_corpus_gate(&dir, &basis, &ledger, &square).expect_err("坏清单必须判红");
        assert!(!err.is_empty(), "错误消息不得为空");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 显式目标与切片契约**不一致** ⇒ 报错（合成器只负责校验一致性）。
    #[test]
    fn 显式目标与切片契约不一致时报错() {
        let basis = real_basis();
        let ledger = real_ledger();
        let square = real_square();
        let err = synthesize_slice_with_goal(
            &basis,
            &ledger,
            &square,
            "p_g",
            "input_length_admission",
            "Foo -> Bar",
            &SynthOptions::default(),
        )
        .expect_err("不一致的目标必须报错");
        assert!(matches!(err, SynthError::GoalMismatch { .. }), "实得 {err:?}");
    }

    /// 幻方台账读不到 ⇒ 运行期错误（不静默用空台账）。
    #[test]
    fn 幻方台账读不到时报运行期错误() {
        let err = SquareLedger::load_from(Path::new("/nonexistent/capability-square.json"))
            .expect_err("台账读不到必须报错");
        assert!(matches!(err, SynthError::SquareLoad { .. }), "实得 {err:?}");
    }
}
