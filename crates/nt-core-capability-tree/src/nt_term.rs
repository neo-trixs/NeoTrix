//! **项语言 + 类型检查器**（ADR §4.5.4 / §4.5.5）—— 能力基 `(P, L)` 上的良类型项。
//!
//! # 为什么这个模块住在「核」里
//!
//! ADR §4.5.4 写死了一条分工：**合成器（search）可以在热层，类型检查器必须在核**
//! （soundness）。理由是本模块要回答的唯一问题是「这个项**合法吗**」——
//! 而「合法」的判据只能来自**有限基台账**（`config/capability-basis.json`）：
//! primitive 的契约、law 的类型规则、law 的 `requires` 前置条件。
//! ⇒ 一旦把判据放到可热替换的层，「基被悄悄扩张」就再也无法被察觉。
//!
//! # 本模块提供什么
//!
//! | 能力 | 位置 |
//! |---|---|
//! | 项语法（前缀 s-表达式）+ 递归下降解析 | [`parse_term`] |
//! | 类型系统（类型变量 + 合一） | [`Ty`] / [`unify`]（内部） |
//! | 类型检查（**fail-closed**） | [`typecheck_term`] |
//! | 描述长度预算（ADR §4.5.4：成本里必须含 description length） | [`description_length`] |
//! | 基加载（真源 = `config/capability-basis.json`） | [`Basis::load`] |
//!
//! # 三条硬纪律
//!
//! 1. **fail-closed（有一处刻意放宽，已在口径 ④ 完整披露）**：未知 primitive /
//!    未知 law / 类型不匹配 / 参数个数不对 / `par` 效果冲突 / 超预算 ⇒ 一律
//!    `Err`，**绝不**「类型检查失败就当通过」。
//!    一个恒真的类型检查器比没有检查器更危险（它会让人以为「有门」）。
//!    唯一例外：`bind` 的**第二**操作数若是**基里没有的名字** ⇒ 被当成
//!    **不透明替换占位符**（自由变量）⇒ 该处**不产生类型错误**。
//! 2. **基是唯一真源**：类型规则来自基里 law 的 `signature` 串，
//!    primitive 的签名来自它的 `contract`；本模块**不内联**任何一条规则。
//! 3. **错误必须能定位**：每条错误都带「哪个子项 / 哪条 law / 期望什么 / 实际什么」，
//!    并在可能时给出 `Hole` 线索（ADR §4.5.4：`Hole(missing primitive/law)` 是
//!    吸收任务单的输入）。
//!
//! # 口径上的四个刻意选择（复核请看这里）
//!
//! ## ① `Any` 是**不透明具体类型**，不是通配
//!
//! 若把 `Any` 当通配（与任何类型合一），则**任何**目标签名都能被满足
//! ⇒ 类型检查退化成恒真门 ⇒ 失去全部鉴别力。故本实现取 `Any ≢ Tuple`、
//! `Any ≢ Arrow` 的口径。
//!
//! **代价（如实记账）**：基台账当前 9 个 primitive 的契约全是 `Any -> Any`
//! ⇒ ① 类型系统只能核验**结构**（参数个数 / 元组形状 / 效果冲突 / 预算），
//! 不能核验数据形状；② `bind`（要求操作数是 `(A, Θ) -> B`）与
//! `guard`（要求验证器产出 `Evidence`）在当前基上**无法应用**
//! ⇒ 检查器如实报 `Hole`（缺一个二元组契约 / 产出 Evidence 的 primitive），
//! 不放宽判据去「让它通过」。

//! ## ② 描述长度的口径
//!
//! **叶子 = 1，内部节点 = 1 + 子项长度之和**：
//!
//! ```text
//! len(p)          = 1                    # primitive 叶子
//! len(替换占位符)  = 1                    # bind 的 θ（常量载荷也算一个叶子）
//! len(裸 law)     = 1                    # 未饱和的法则项
//! len(lift(t))    = 1 + len(t)
//! len(seq(t1,t2)) = 1 + len(t1) + len(t2)   # par / alt / bind / adapt / guard 同
//! len(iter(t,n))  = 1 + len(t)            # n 是运行期预算，不是结构节点
//! len(compress)   = 1 + Σ len(t_i)
//! ```
//!
//! 该口径是**可比**的（同一项的两种写法差异只来自结构），符合 ADR §4.5.4
//! 「优先短项，防止『能跑但臃肿』」。

//! ## ③ `par` 的效果冲突判据
//!
//! 效果种类取项内**所有 primitive 的 kind 的并集**（`pure` 也在内，但从不冲突）。
//! 冲突表只有两条，刻意保守（宁可误报不可漏报）：
//!
//! | 组合 | 冲突 | 理由 |
//! |---|---|---|
//! | `write` × `write` | | 并发写 ⇒ 落库次序不可知 ⇒ 结果依赖调度 |
//! | `write` × `read` | | 读写竞态 ⇒ 读到的值依赖调度 |
//! | 其余两两 | | 纯观察/幂等类可安全并行 |
//! | `pure` × 任意 | | 无世界副作用 |

//! ## ④ `bind` 第二操作数的「不透明占位符」放宽（如实披露，**这是记账不是缺陷**）
//!
//! `bind(t, θ)` 的第二操作数按 ADR §4.5.3 是**替换项** `θ:Θ`。本实现分两种：
//!
//! - 名字**在基里**（primitive / 裸法则）⇒ 照常推断其签名，参与合一；
//! - 名字**不在基里**（如 `schema`）⇒ 当成**不透明占位符**：给一个自由变量
//!   （`Theta_n`），**不产生任何约束，也不伪造约束**。
//!
//! **代价（如实记账）**：第二种情况下 `bind` 的类型检查**永远不会失败**
//! ——占位符可以与任何类型合一 ⇒ `bind` 这一处**不是 fail-closed**。
//! 纪律 1 里「fail-closed」**不是无条件成立**，就因为这一处；本模块
//! **不**把它包装成无条件成立（那才是危险项）：
//! ① 放宽只影响 `bind` 的**第二**操作数（第一操作数的契约仍严格核）；
//! ② **运行时可见**：用到占位符时报告的 [`TypeReport::notes`] 里会**如实列出**
//!    （不静默）；③ 真正的修法是让台账声明「替换项必须是某个具体契约」——
//!    那要动基预算（`H_basis` 棘轮），超出本轮边界（见下方「已知缺口」）。
//!
//! # 已知缺口（如实记账，不隐藏）
//!
//! - ADR §4.5.3 要求「`alt` 必须声明选择策略」「`adapt` 必须声明适配契约」
//!   「`compress` 必须证明描述长度增益」「`par` 必须声明效果合并策略」，但
//!   §4.5.4 的项语法 `alt(t,t)` / `adapt(t,c)` / `compress({t_i})` / `par(t,t)`
//!   **没有对应的策略槽位** ⇒ 本检查器**无法核验**这些声明。
//!   ⇒ 处理方式：**不拒绝**（否则这几条法则在当前语法下不可用），
//!   而是在 [`TypeReport::notes`] 里**如实列出未核验的 `requires`**。
//!   ⇒ 台账侧对应记录（2026-10-20 补记）：`l.alt` 的 `selection_policy`、
//!   `l.adapt` 的 `adapter_contract`、`l.compress` 的 `description_length_gain`、
//!   `l.par` 的 `effect_merge_policy`。
//! - 基台账里 9 个 primitive 的契约全是 `Any -> Any` ⇒ 类型系统只能核验
//!   **结构**（参数个数 / 元组形状 / 效果冲突 / 预算），核不了数据形状；
//!   且 `bind`（要求操作数是 `(A, Θ) -> B`）与 `guard`（要求验证器产出
//!   `Evidence`）在当前基上**没有可用 primitive** ⇒ 检查器如实报 `Hole`，
//!   不放宽判据去「让它通过」（口径 ①）。
//!   ⛔ 本轮**未新增 primitive**：ADR §4.5.5 要求「≥2 个生产消费者」，而仓内
//!   仅有的两个生产 recipe 的 `term` 都是 `p.pure.kernel`（没有用 `bind`/`guard`
//!   ⇒ 新 primitive 的生产消费者数为 0）⇒ 不满足准入条件 ⇒ 只在台账 `note`
//!   里记账。
//! - `l.compress` 的签名在 2026-10-20 之前写作 `{A_i -> B_i} -> ((A, Sigma) -> B)`
//!   （结果侧与族侧**不同名** ⇒ 按字面推，结果是一组与族无关的自由变量 = 零信息量）
//!   ⇒ 台账已改为 `{A_i -> B_i} -> ((A_i, Sigma) -> B_i)`，且本检查器**拒绝**
//!   结果侧与族侧不同名的族签名（见 `check_family_result`）⇒ 旧形状会红，
//!   不会被「按语义手工构造结果」悄悄放过。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

// ─── 类型表达式 ─────────────────────────────────────────────────────────

/// **项的签名类型**（类型系统里的「型」）。
///
/// 三种形态，覆盖 ADR 与基台账里出现的一切类型串：
///
/// | 形态 | 例子 | 语义 |
/// |---|---|---|
/// | [`Ty::Var`] | `A` / `B` / `Theta` | 类型变量（合一时被具体化） |
/// | [`Ty::Con`] | `Any` / `Evidence` / `Int` | 具体类型（不与别的具体类型合一） |
/// | [`Ty::Arrow`] | `A -> B` | 函数类型 |
/// | [`Ty::Tuple`] | `(A, C)` | 元组类型 |
/// | [`Ty::Family`] | `{A_i -> B_i}` | 族类型（`l.compress` 的参数） |
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ty {
    /// 类型变量（合一用）。
    Var(String),
    /// 具体类型。
    Con(String),
    /// 函数类型 `a -> b`。
    Arrow(Box<Ty>, Box<Ty>),
    /// 元组类型 `(a, b, ...)`。
    Tuple(Vec<Ty>),
    /// 族类型 `{a}`（`l.compress` 的族参数）。
    Family(Box<Ty>),
}

impl std::fmt::Display for Ty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // 变量名里的 alpha-改名后缀（`A_2`）是**内部机制** ⇒ 展示时去掉，
            // 免得人读报错要猜「?A_2 是什么」。逻辑层用原名，不受影响。
            Ty::Var(n) => write!(f, "?{}", strip_rename_suffix(n)),
            Ty::Con(n) => write!(f, "{n}"),
            Ty::Arrow(a, b) => {
                // 左参是元组/族时必须加括号，否则 `(A, C) -> (B, D)` 会读成
                // `A -> C -> (B, D)`（歧义）。
                let lhs = match a.as_ref() {
                    Ty::Tuple(_) | Ty::Family(_) => format!("({a})"),
                    _ => a.to_string(),
                };
                write!(f, "{lhs} -> {b}")
            }
            Ty::Tuple(xs) => {
                write!(f, "(")?;
                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{x}")?;
                }
                write!(f, ")")
            }
            Ty::Family(t) => write!(f, "{{{t}}}"),
        }
    }
}

/// 去掉变量名末尾的 alpha-改名后缀（`A_2` ⇒ `A`）。
///
/// 只在**展示层**用：`_` 后全是数字才认定是后缀（`A_i` 不是后缀）。
fn strip_rename_suffix(name: &str) -> &str {
    match name.rfind('_') {
        Some(i) if i + 1 < name.len() && name[i + 1..].chars().all(|c| c.is_ascii_digit()) => {
            &name[..i]
        }
        _ => name,
    }
}

/// 标识符在**何种语境**下被解释成变量还是具体类型。
///
/// 同一串字母在不同语境下语义不同 ⇒ 必须显式区分，否则要么把 law 的形参
/// `A` 误当具体类型（则合一退化为字面相等），要么把 primitive 契约里的
/// 具体类型名误当变量（则任何契约都能互相匹配 ⇒ 又变成恒真门）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TyMode {
    /// **law 签名**：除 `Any`/`Evidence` 外一律是类型变量
    /// （ADR §4.5.3 的 `A`/`B`/`C`/`Theta`/`Sigma` 就是形参）。
    LawVars,
    /// **primitive 契约**：`input`/`output` 说的是具体形状 ⇒ 一律具体类型。
    Contract,
    /// **期望签名（goal）**：写 `A -> B` 时是变量；若基里出现过同名具体类型
    /// （如某 primitive 契约声明了 `Int`），则按具体类型处理。
    Goal,
}

/// 类型词法单元。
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
fn lex_types(text: &str) -> Result<Vec<(TypeTok, usize)>, String> {
    let bytes = text.as_bytes();
    let mut out: Vec<(TypeTok, usize)> = Vec::new();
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
                    out.push((TypeTok::Arrow, i));
                    i += 2;
                } else {
                    return Err(format!("偏移 {i}: 孤立的 '-'（类型串里只允许 '->'）"));
                }
            }
            b'(' => {
                out.push((TypeTok::LParen, i));
                i += 1;
            }
            b')' => {
                out.push((TypeTok::RParen, i));
                i += 1;
            }
            b'{' => {
                out.push((TypeTok::LBrace, i));
                i += 1;
            }
            b'}' => {
                out.push((TypeTok::RBrace, i));
                i += 1;
            }
            b',' => {
                out.push((TypeTok::Comma, i));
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
                // 只在 ASCII 边界切 ⇒ 不会切坏 UTF-8。
                out.push((TypeTok::Ident(text[start..i].to_owned()), start));
            }
            _ => return Err(format!("偏移 {i}: 类型串里出现非法字符 {:?}", c as char)),
        }
    }
    Ok(out)
}

/// 标识符 → 类型（按语境）。
fn ident_to_ty(name: &str, mode: TyMode, concrete: &BTreeSet<String>) -> Ty {
    match name {
        // `Any` / `Evidence` 在任何语境都是具体类型。
        "Any" | "Evidence" => Ty::Con(name.to_owned()),
        _ => match mode {
            TyMode::LawVars => Ty::Var(name.to_owned()),
            TyMode::Contract => Ty::Con(name.to_owned()),
            TyMode::Goal => {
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
    toks: &'a [(TypeTok, usize)],
    i: usize,
    mode: TyMode,
    concrete: &'a BTreeSet<String>,
}

impl<'a> TypeParser<'a> {
    fn peek(&self) -> Option<&TypeTok> {
        self.toks.get(self.i).map(|(t, _)| t)
    }

    fn peek_pos(&self) -> usize {
        self.toks.get(self.i).map(|(_, p)| *p).unwrap_or(0)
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
                    match self.peek().cloned() {
                        Some(TypeTok::RParen) => {
                            self.bump();
                            Ok(Ty::Tuple(items))
                        }
                        _ => Err(format!("偏移 {}: 类型串里 '(' 没有闭合", self.peek_pos())),
                    }
                } else {
                    match self.peek().cloned() {
                        Some(TypeTok::RParen) => {
                            self.bump();
                            // 单元素括号 ⇒ 就是那个元素本身（`(A -> C)` 是箭头，不是元组）。
                            Ok(first)
                        }
                        _ => Err(format!("偏移 {}: 类型串里 '(' 没有闭合", self.peek_pos())),
                    }
                }
            }
            Some(TypeTok::LBrace) => {
                self.bump();
                let inner = self.parse_arrow()?;
                match self.peek().cloned() {
                    Some(TypeTok::RBrace) => {
                        self.bump();
                        Ok(Ty::Family(Box::new(inner)))
                    }
                    _ => Err(format!("偏移 {}: 类型串里 '{{' 没有闭合", self.peek_pos())),
                }
            }
            _ => Err(format!("偏移 {}: 类型串这里需要一个类型", self.peek_pos())),
        }
    }
}

/// 解析一段类型串（`mode` 决定标识符是变量还是具体类型）。
fn parse_ty(text: &str, mode: TyMode, concrete: &BTreeSet<String>) -> Result<Ty, String> {
    let toks = lex_types(text)?;
    if toks.is_empty() {
        return Err("类型串为空".to_owned());
    }
    let mut p = TypeParser {
        toks: &toks,
        i: 0,
        mode,
        concrete,
    };
    let ty = p.parse_arrow()?;
    if p.i != toks.len() {
        return Err(format!("偏移 {}: 类型串后面有多余内容", p.peek_pos()));
    }
    Ok(ty)
}

// ─── 合一（unification） ───────────────────────────────────────────────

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
                // 递归解引用（occurs check 保证无环 ⇒ 必终止）。
                Some(t) => self.resolve(t),
                None => ty.clone(),
            },
            Ty::Arrow(a, b) => Ty::Arrow(Box::new(self.resolve(a)), Box::new(self.resolve(b))),
            Ty::Tuple(xs) => Ty::Tuple(xs.iter().map(|x| self.resolve(x)).collect()),
            Ty::Family(t) => Ty::Family(Box::new(self.resolve(t))),
            Ty::Con(_) => ty.clone(),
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
            return Err(format!(
                "类型变量 `{name}` 不能与包含自身的类型合一（occurs check）"
            ));
        }
        self.map.insert(name.to_owned(), ty.clone());
        Ok(())
    }
}

/// 两个类型合一。
///
/// **不做隐式转换、不做子类型放宽**：`Con` 只能与同名 `Con` 合一；
/// `Any` 是具体类型（见模块文档的口径 ①）⇒ `Any` 与 `Tuple`/`Arrow` 不兼容。
fn unify(a: &Ty, b: &Ty, s: &mut Subst) -> Result<(), String> {
    let ra = s.resolve(a);
    let rb = s.resolve(b);
    // 变量优先（变量可与任何类型合一）。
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
        (Ty::Arrow(..), Ty::Tuple(_)) => Err(format!("函数类型 `{ra}` 与元组类型 `{rb}` 不匹配")),
        (Ty::Tuple(_), Ty::Arrow(..)) => Err(format!("元组类型 `{ra}` 与函数类型 `{rb}` 不匹配")),
        (Ty::Con(x), other) => Err(format!("具体类型 `{x}` 与 `{other}` 不匹配")),
        (other, Ty::Con(y)) => Err(format!("`{other}` 与具体类型 `{y}` 不匹配")),
        (Ty::Family(x), other) => Err(format!("族类型 `{{{x}}}` 与 `{other}` 不匹配")),
        (other, Ty::Family(y)) => Err(format!("`{other}` 与族类型 `{{{y}}}` 不匹配")),
        (other, other2) => Err(format!("`{other}` 与 `{other2}` 不匹配")),
    }
}

// ─── 基（CapabilityBasis = (P, L)） ────────────────────────────────────

/// 基里的一个 primitive。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Primitive {
    /// 全局 id（如 `p.pure.kernel`）。
    pub id: String,
    /// 世界接口种类（`read`/`write`/…/`pure`）。
    pub kind: String,
    /// 契约的输入类型串。
    pub input: String,
    /// 契约的输出类型串。
    pub output: String,
}

/// 基里的一条生成法则。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Law {
    /// 全局 id（如 `l.seq`）。
    pub id: String,
    /// 类型规则（类型规则串，如 `"(A -> B, B -> C) -> (A -> C)"`）。
    pub signature: String,
    /// 前置条件（`effect_non_conflict` / `selection_policy` / …）。
    pub requires: Vec<String>,
}

/// **能力基** `(P, L)` —— 类型规则与 primitive 契约的唯一真源。
#[derive(Debug, Clone, Default)]
pub struct Basis {
    /// primitive 集 `P`。
    pub primitives: Vec<Primitive>,
    /// 生成法则集 `L`（闭集 9 条）。
    pub laws: Vec<Law>,
    /// 世界接口种类（闭集 8 类；`pure` 不在其中，它是 primitive 的一种 kind）。
    pub effect_kinds: Vec<String>,
}

impl Basis {
    /// 从 JSON 载入基（`serde` 反序列化到文档结构再转成自有结构）。
    ///
    /// **读不到 / 解析不了 ⇒ `Err`**：绝不静默用空基
    /// （空基会让「所有项都不合法」，或更糟 —— 让检查器变成空转）。
    pub fn from_json(text: &str) -> Result<Basis, TermError> {
        let doc: BasisDoc = serde_json::from_str(text).map_err(|e| TermError::BasisLoad {
            path: "<内存>".to_owned(),
            message: format!("JSON 解析失败: {e}"),
        })?;
        if !doc.schema.is_empty() && doc.schema != BASIS_SCHEMA {
            return Err(TermError::BasisLoad {
                path: "<内存>".to_owned(),
                message: format!("基 schema 必须是 {BASIS_SCHEMA}，实得 {:?}", doc.schema),
            });
        }
        let effect_kinds: Vec<String> = doc.effect_kinds.into_iter().map(|k| k.id).collect();
        let mut primitives = Vec::with_capacity(doc.primitives.len());
        for p in doc.primitives {
            if p.id.trim().is_empty() {
                return Err(TermError::BasisLoad {
                    path: "<内存>".to_owned(),
                    message: "primitive id 必须非空".to_owned(),
                });
            }
            // primitive 的 kind 必须是 8 类世界接口之一或 `pure`（fail-closed：
            // 未知 kind 意味着「这个 primitive 触碰世界的方式没被声明」）。
            if p.kind != "pure" && !effect_kinds.contains(&p.kind) {
                return Err(TermError::BasisLoad {
                    path: "<内存>".to_owned(),
                    message: format!(
                        "primitive `{}` 的 kind `{}` 不在 effect_kinds ∪ {{pure}} 内",
                        p.id, p.kind
                    ),
                });
            }
            primitives.push(Primitive {
                id: p.id,
                kind: p.kind,
                input: p.contract.input,
                output: p.contract.output,
            });
        }
        let mut laws = Vec::with_capacity(doc.laws.len());
        for l in doc.laws {
            if l.id.trim().is_empty() {
                return Err(TermError::BasisLoad {
                    path: "<内存>".to_owned(),
                    message: "law id 必须非空".to_owned(),
                });
            }
            if l.signature.trim().is_empty() {
                return Err(TermError::BasisLoad {
                    path: "<内存>".to_owned(),
                    message: format!("law `{}` 的 signature 必须非空（它是类型规则来源）", l.id),
                });
            }
            laws.push(Law {
                id: l.id,
                signature: l.signature,
                requires: l.requires,
            });
        }
        Ok(Basis {
            primitives,
            laws,
            effect_kinds,
        })
    }

    /// 从磁盘载入基（默认路径 + `NT_CAPABILITY_BASIS` 覆盖）。
    pub fn load() -> Result<Basis, TermError> {
        let Some(path) = find_basis() else {
            return Err(TermError::BasisLoad {
                path: BASIS_REL.to_owned(),
                message: format!(
                    "找不到能力基文件（已找：{BASIS_REL}、可执行文件旁、源码树 ../../{BASIS_REL}）；\
                     可用环境变量 NT_CAPABILITY_BASIS 指定绝对路径"
                ),
            });
        };
        Basis::load_from(&path)
    }

    /// 从指定路径载入基。
    pub fn load_from(path: &Path) -> Result<Basis, TermError> {
        let text = std::fs::read_to_string(path).map_err(|e| TermError::BasisLoad {
            path: path.display().to_string(),
            message: format!("读取失败: {e}"),
        })?;
        Basis::from_json(&text).map_err(|e| match e {
            TermError::BasisLoad { message, .. } => TermError::BasisLoad {
                path: path.display().to_string(),
                message,
            },
            other => other,
        })
    }

    /// 按 id 查 primitive（也接受**裸名**：`pure.kernel` ⇒ `p.pure.kernel`）。
    pub fn primitive(&self, name: &str) -> Option<&Primitive> {
        self.primitives
            .iter()
            .find(|p| p.id == name)
            .or_else(|| self.primitives.iter().find(|p| p.id == format!("p.{name}")))
    }

    /// 按裸名查 law（`seq` ⇒ `l.seq`）。
    pub fn law_by_bare(&self, bare: &str) -> Option<&Law> {
        self.laws
            .iter()
            .find(|l| l.id == bare)
            .or_else(|| self.laws.iter().find(|l| l.id == format!("l.{bare}")))
    }

    /// 按全 id 查 law（`l.seq`）。
    pub fn law_by_id(&self, id: &str) -> Option<&Law> {
        self.laws.iter().find(|l| l.id == id)
    }

    /// 全部 primitive id（错误消息里用作「已考察的候选」）。
    pub fn primitive_ids(&self) -> Vec<String> {
        self.primitives.iter().map(|p| p.id.clone()).collect()
    }

    /// 全部 law id。
    pub fn law_ids(&self) -> Vec<String> {
        self.laws.iter().map(|l| l.id.clone()).collect()
    }

    /// 基里出现过的**具体类型名**集合（goal 语境用：`A -> B` 是变量，
    /// 但若基里声明过 `Int`，则 `Int` 按具体类型处理）。
    pub fn concrete_type_names(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        out.insert("Any".to_owned());
        out.insert("Evidence".to_owned());
        for p in &self.primitives {
            for raw in [&p.input, &p.output] {
                if let Ok(ty) = parse_ty(raw, TyMode::Contract, &BTreeSet::new()) {
                    collect_concrete(&ty, &mut out);
                }
            }
        }
        out
    }
}

/// 收集类型树里的具体类型名。
fn collect_concrete(ty: &Ty, out: &mut BTreeSet<String>) {
    match ty {
        Ty::Con(n) => {
            out.insert(n.clone());
        }
        Ty::Var(_) => {}
        Ty::Arrow(a, b) => {
            collect_concrete(a, out);
            collect_concrete(b, out);
        }
        Ty::Tuple(xs) => {
            for x in xs {
                collect_concrete(x, out);
            }
        }
        Ty::Family(t) => collect_concrete(t, out),
    }
}

/// 收集类型树里的**全部变量名**。
///
/// 用途：核验「族参数的结果类型是否由族参数决定」——
/// 比的是**变量身份**（alpha-改名后的名字），不是合一后的类型
/// （合一会把自由变量绑上去 ⇒ 用合一后的类型比较会把
/// 「结果与族无关」这种自相矛盾的签名放过）。
fn collect_vars(ty: &Ty, out: &mut BTreeSet<String>) {
    match ty {
        Ty::Var(n) => {
            out.insert(n.clone());
        }
        Ty::Con(_) => {}
        Ty::Arrow(a, b) => {
            collect_vars(a, out);
            collect_vars(b, out);
        }
        Ty::Tuple(xs) => {
            for x in xs {
                collect_vars(x, out);
            }
        }
        Ty::Family(t) => collect_vars(t, out),
    }
}

/// 类型树里的全部变量名（集合）。
fn ty_vars(ty: &Ty) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    collect_vars(ty, &mut out);
    out
}

/// 基文件的默认相对路径（仓库布局）。
const BASIS_REL: &str = "config/capability-basis.json";
/// 基文件的 schema（与 `nt_basis_audit.py` 的判据一致）。
const BASIS_SCHEMA: &str = "nt.basis/v1";

/// 查找基文件：env 显式路径 > cwd > 可执行文件旁 > 源码树。
///
/// 写法照 `market.rs::find_runtime_manifest`（同 crate 的既有约定）。
fn find_basis() -> Option<PathBuf> {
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

/// 基文件文档（只取本模块需要的字段；其余字段忽略）。
#[derive(Debug, Deserialize)]
struct BasisDoc {
    #[serde(default)]
    schema: String,
    #[serde(default)]
    primitives: Vec<PrimitiveDoc>,
    #[serde(default)]
    laws: Vec<LawDoc>,
    #[serde(default)]
    effect_kinds: Vec<EffectKindDoc>,
}

#[derive(Debug, Deserialize)]
struct PrimitiveDoc {
    id: String,
    #[serde(default)]
    kind: String,
    contract: ContractDoc,
}

#[derive(Debug, Deserialize)]
struct ContractDoc {
    input: String,
    output: String,
}

#[derive(Debug, Deserialize)]
struct LawDoc {
    id: String,
    #[serde(default)]
    signature: String,
    #[serde(default)]
    requires: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct EffectKindDoc {
    id: String,
}

// ─── 项（Term） ────────────────────────────────────────────────────────

/// **能力项** —— ADR §4.5.4 的项语言。
///
/// ```text
/// t ::= p | lift | seq(t,t) | par(t,t) | alt(t,t)
///     | iter(t,n) | bind(t,θ) | adapt(t,c) | guard(t,v) | compress({t_i})
/// ```
///
/// ADR 的语法把 `lift` 写成**裸形**（无操作数）。本实现的取值口径：
/// - `lift(t)` = 对 `t` 施加提升（签名 = `t` 的签名）；
/// - 裸 `lift` = **未饱和的法则项**（名字解析到基里的 `l.lift`，
///   签名 = 法则自身签名）。
///
/// 其余 8 条法则的操作数形状与 ADR 语法**一字不差**。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    /// **名称引用**（primitive id / 裸法则名 / 替换占位符）。
    ///
    /// 解析期**无法**判定一个裸名字到底是什么：它可能是基里的 primitive
    /// （`p.pure.kernel`）、ADR §4.5.4 里的裸法则（`lift`），
    /// 也可能是 `bind` 的替换占位符（`schema`）。
    /// ⇒ 解析期只保留名字，含义由**基**在检查期决定（见 [`resolve_name`]）。
    Name(String),
    /// `lift(t)`。
    Lift(Box<Term>),
    /// `seq(t1, t2)`。
    Seq(Box<Term>, Box<Term>),
    /// `par(t1, t2)`。
    Par(Box<Term>, Box<Term>),
    /// `alt(t1, t2)`。
    Alt(Box<Term>, Box<Term>),
    /// `iter(t, n)`。
    Iter(Box<Term>, u32),
    /// `bind(t, θ)`。
    Bind(Box<Term>, Box<Term>),
    /// `adapt(t, c)`。
    Adapt(Box<Term>, Box<Term>),
    /// `guard(t, v)`。
    Guard(Box<Term>, Box<Term>),
    /// `compress({t_i})`。
    Compress(Vec<Term>),
}

impl Term {
    /// 规范化的 s-表达式文本（错误消息与报告里用）。
    pub fn render(&self) -> String {
        match self {
            Term::Name(n) => n.clone(),
            Term::Lift(a) => format!("lift({})", a.render()),
            Term::Seq(a, b) => format!("seq({}, {})", a.render(), b.render()),
            Term::Par(a, b) => format!("par({}, {})", a.render(), b.render()),
            Term::Alt(a, b) => format!("alt({}, {})", a.render(), b.render()),
            Term::Iter(a, n) => format!("iter({}, {n})", a.render()),
            Term::Bind(a, b) => format!("bind({}, {})", a.render(), b.render()),
            Term::Adapt(a, b) => format!("adapt({}, {})", a.render(), b.render()),
            Term::Guard(a, b) => format!("guard({}, {})", a.render(), b.render()),
            Term::Compress(items) => {
                let inner: Vec<String> = items.iter().map(|t| t.render()).collect();
                format!("compress({})", inner.join(", "))
            }
        }
    }
}

/// 名称引用的解析结果。
#[derive(Debug, Clone, Copy)]
enum NameRef<'a> {
    /// 命中基里的 primitive。
    Prim(&'a Primitive),
    /// 命中基里的法则（**未饱和**的法则项：签名 = 法则自身签名）。
    Law(&'a Law),
}

/// 按名字查基：先 primitive，后法则（`lift` ⇒ `l.lift`）。
///
/// 返回 `None` ⇒ 这个名字在基里不存在（此时只有 `bind` 的第二参数可以把它
/// 当成不透明替换占位符）。
fn resolve_name<'a>(basis: &'a Basis, name: &str) -> Option<NameRef<'a>> {
    if let Some(p) = basis.primitive(name) {
        return Some(NameRef::Prim(p));
    }
    basis.law_by_bare(name).map(NameRef::Law)
}

/// 项词法单元。
#[derive(Debug, Clone, PartialEq, Eq)]
enum TermTok {
    Ident(String),
    Int(u32),
    LParen,
    RParen,
    Comma,
    LBrace,
    RBrace,
}

/// 项的词法分析（手写，不引新依赖）。
fn lex_terms(text: &str) -> Result<Vec<(TermTok, usize)>, TermError> {
    let bytes = text.as_bytes();
    let mut out: Vec<(TermTok, usize)> = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        match c {
            b'(' => {
                out.push((TermTok::LParen, i));
                i += 1;
            }
            b')' => {
                out.push((TermTok::RParen, i));
                i += 1;
            }
            b',' => {
                out.push((TermTok::Comma, i));
                i += 1;
            }
            b'{' => {
                out.push((TermTok::LBrace, i));
                i += 1;
            }
            b'}' => {
                out.push((TermTok::RBrace, i));
                i += 1;
            }
            b'0'..=b'9' => {
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let digits = &text[start..i];
                match digits.parse::<u32>() {
                    Ok(n) => out.push((TermTok::Int(n), start)),
                    Err(_) => {
                        return Err(TermError::Syntax {
                            pos: start,
                            message: format!("整数 `{digits}` 过大（iter 的次数用 u32 表示）"),
                        })
                    }
                }
            }
            _ if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                while i < bytes.len() {
                    let ch = bytes[i];
                    if ch.is_ascii_alphanumeric() || ch == b'_' || ch == b'.' || ch == b'\'' {
                        i += 1;
                    } else {
                        break;
                    }
                }
                out.push((TermTok::Ident(text[start..i].to_owned()), start));
            }
            _ => {
                return Err(TermError::Syntax {
                    pos: i,
                    message: format!("项里出现非法字符 {:?}", c as char),
                })
            }
        }
    }
    Ok(out)
}

/// 项的递归下降解析器。
struct TermParser {
    toks: Vec<(TermTok, usize)>,
    i: usize,
    /// 原文长度（词法流用尽时的位置回报用 ⇒ 位置不能是 0，否则「缺右括号」
    /// 这类错误会指向开头，误导人去改对的地方）。
    len: usize,
}

impl TermParser {
    fn peek(&self) -> Option<&TermTok> {
        self.toks.get(self.i).map(|(t, _)| t)
    }

    fn peek_pos(&self) -> usize {
        match self.toks.get(self.i) {
            Some((_, p)) => *p,
            None => self.len,
        }
    }

    fn bump(&mut self) {
        self.i += 1;
    }

    fn expect_ident(&mut self) -> Result<(String, usize), TermError> {
        match self.peek().cloned() {
            Some(TermTok::Ident(name)) => {
                let pos = self.peek_pos();
                self.bump();
                Ok((name, pos))
            }
            _ => Err(TermError::Syntax {
                pos: self.peek_pos(),
                message: "这里需要一个标识符（primitive id 或法则名）".to_owned(),
            }),
        }
    }

    fn expect_comma(&mut self) -> Result<(), TermError> {
        match self.peek() {
            Some(TermTok::Comma) => {
                self.bump();
                Ok(())
            }
            _ => Err(TermError::Syntax {
                pos: self.peek_pos(),
                message: "这里需要一个 ','".to_owned(),
            }),
        }
    }

    fn expect_rparen(&mut self) -> Result<(), TermError> {
        match self.peek() {
            Some(TermTok::RParen) => {
                self.bump();
                Ok(())
            }
            _ => Err(TermError::Syntax {
                pos: self.peek_pos(),
                message: "这里需要一个 ')'".to_owned(),
            }),
        }
    }

    fn expect_int(&mut self) -> Result<u32, TermError> {
        match self.peek().cloned() {
            Some(TermTok::Int(n)) => {
                self.bump();
                Ok(n)
            }
            _ => Err(TermError::Syntax {
                pos: self.peek_pos(),
                message: "这里需要一个整数（iter 的迭代次数）".to_owned(),
            }),
        }
    }

    /// 解析一个项。
    fn parse_term(&mut self) -> Result<Term, TermError> {
        let (name, pos) = self.expect_ident()?;
        if !matches!(self.peek(), Some(TermTok::LParen)) {
            // 裸名字：解析期无法判定它是 primitive / 裸法则 / 替换占位符
            // ⇒ 统一留成名称引用，由基在检查期解析（见 `resolve_name`）。
            return Ok(Term::Name(name));
        }
        self.bump(); // '('
                     // `iter(t, n)`：第二个参数是整数，不是项 ⇒ 单独处理。
        if name == "iter" {
            let t = self.parse_term()?;
            self.expect_comma()?;
            let n = self.expect_int()?;
            self.expect_rparen()?;
            return Ok(Term::Iter(Box::new(t), n));
        }
        let mut args: Vec<Term> = Vec::new();
        if !matches!(self.peek(), Some(TermTok::RParen)) {
            // `compress({t_i})`：花括号是 ADR 原文的记法，逗号列表是等价写法。
            let braced = matches!(self.peek(), Some(TermTok::LBrace));
            if braced {
                self.bump();
            }
            loop {
                args.push(self.parse_term()?);
                if matches!(self.peek(), Some(TermTok::Comma)) {
                    self.bump();
                    continue;
                }
                break;
            }
            if braced {
                match self.peek() {
                    Some(TermTok::RBrace) => {
                        self.bump();
                    }
                    _ => {
                        return Err(TermError::Syntax {
                            pos: self.peek_pos(),
                            message: "这里需要一个 '}'".to_owned(),
                        })
                    }
                }
            }
        }
        self.expect_rparen()?;
        build_app(&name, pos, args)
    }
}

/// 由算子名与实参构造项（ADR §4.5.4 的项语法：操作数个数是**语法**的一部分）。
///
/// **闭集与元数的唯一真源 = [`LAW_CLOSURE]`**（不在表里 ⇒ `UnknownLaw`）。
fn build_app(name: &str, pos: usize, mut args: Vec<Term>) -> Result<Term, TermError> {
    fn arity(name: &str, expected: usize, got: usize, pos: usize) -> TermError {
        TermError::Syntax {
            pos,
            message: format!(
                "law `{name}` 需要 {expected} 个参数，实得 {got}（ADR §4.5.4 的项语法）"
            ),
        }
    }
    // ① 闭集先查（唯一真源）：不在闭集 ⇒ 未知 law（fail-closed）。
    let Some((_, min_arity)) = LAW_CLOSURE.iter().find(|(n, _)| *n == name) else {
        return Err(TermError::UnknownLaw {
            name: name.to_owned(),
            known: law_closure_names(),
        });
    };
    let min_arity = *min_arity;
    // ② 元数先查（与具体构造无关）：`compress` 是**下限**（≥2 才构成反合一）。
    if name == "compress" {
        if args.len() < min_arity {
            return Err(TermError::Syntax {
                pos,
                message: format!(
                    "law `compress` 至少需要 {min_arity} 个子项（反合一才有意义），实得 {}",
                    args.len()
                ),
            });
        }
    } else if args.len() != min_arity {
        return Err(arity(name, min_arity, args.len(), pos));
    }
    match name {
        "lift" => Ok(Term::Lift(Box::new(args.remove(0)))),
        "seq" => {
            let b = args.remove(1);
            let a = args.remove(0);
            Ok(Term::Seq(Box::new(a), Box::new(b)))
        }
        "par" => {
            let b = args.remove(1);
            let a = args.remove(0);
            Ok(Term::Par(Box::new(a), Box::new(b)))
        }
        "alt" => {
            let b = args.remove(1);
            let a = args.remove(0);
            Ok(Term::Alt(Box::new(a), Box::new(b)))
        }
        "iter" => {
            // `iter(t, n)` 的 `n` 是次数**字面量** ⇒ 由解析器单独处理（见
            // `TermParser::parse_term`）⇒ 走到这里说明解析器与本表脱节。
            Err(TermError::Syntax {
                pos,
                message: "内部不变式被破坏：`iter` 由解析器单独处理，不该进 build_app".to_owned(),
            })
        }
        "bind" => {
            let b = args.remove(1);
            let a = args.remove(0);
            Ok(Term::Bind(Box::new(a), Box::new(b)))
        }
        "adapt" => {
            let b = args.remove(1);
            let a = args.remove(0);
            Ok(Term::Adapt(Box::new(a), Box::new(b)))
        }
        "guard" => {
            let b = args.remove(1);
            let a = args.remove(0);
            Ok(Term::Guard(Box::new(a), Box::new(b)))
        }
        "compress" => Ok(Term::Compress(args)),
        other => Err(TermError::Syntax {
            pos,
            message: format!(
                "内部不变式被破坏：闭集里的 `{other}` 在 build_app 没有构造分支 \
                 （LAW_CLOSURE 与 match 不同步）"
            ),
        }),
    }
}

/// 项语言的法则闭集（ADR §4.5.3 的 9 条）—— **唯一真源**。
///
/// 每项 = `(算子名, 项参数个数)`：
/// - `build_app` **先查这张表**（不在表里 ⇒ `UnknownLaw`，fail-closed）；
/// - 元数也由这张表给出 ⇒ 「算子存在」与「算子要几个参数」不会各写一份。
///
/// 曾经这里有**两份名单**（本常量 + `build_app` 的 `match` 分支）
/// ⇒ 改一处忘另一处 ⇒ 闭集与真源悄悄漂移（ADR §4.5.3 的「9 条是闭集」被破坏，
/// 且没有任何东西会红）。现在：
/// - `build_app` 的 `match` 必须覆盖本表的每一项；漏覆盖时它报
///   「内部不变式被破坏」而不是静默放过；
/// - 测试 `闭集与基里的law集合逐项一致` 把 **本表 ⇄ 解析器 ⇄ 基里的 law id**
///   三方逐项钉死（基少一条 / 多一条都红）。
///
/// 注：`iter` 的项参数是 1（`iter(t, n)` 的 `n` 是次数**字面量**，不是项）
/// ⇒ 由解析器单独处理，不进 `build_app` 的 `match`。
const LAW_CLOSURE: [(&str, usize); 9] = [
    ("lift", 1),
    ("seq", 2),
    ("par", 2),
    ("alt", 2),
    ("iter", 1),
    ("bind", 2),
    ("adapt", 2),
    ("guard", 2),
    ("compress", 2),
];

/// 闭集里的算子名（错误消息用）。
fn law_closure_names() -> Vec<String> {
    LAW_CLOSURE
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .collect()
}

/// 解析项文本（前缀 s-表达式）。
///
/// 解析失败**必须报错并给位置**，绝不返回「空项」或「默认项」
/// —— 一个被默认为「空项」的解析失败会被下游当成合法项。
pub fn parse_term(text: &str) -> Result<Term, TermError> {
    let toks = lex_terms(text)?;
    if toks.is_empty() {
        return Err(TermError::Syntax {
            pos: 0,
            message: "项文本为空".to_owned(),
        });
    }
    let mut p = TermParser {
        toks,
        i: 0,
        len: text.len(),
    };
    let term = p.parse_term()?;
    if p.i != p.toks.len() {
        return Err(TermError::Syntax {
            pos: p.peek_pos(),
            message: "项后面有多余内容".to_owned(),
        });
    }
    Ok(term)
}

// ─── 错误 ──────────────────────────────────────────────────────────────

/// `Hole` 线索（ADR §4.5.4：`Hole(missing primitive/law)` 是吸收任务单的输入）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoleHint {
    /// 缺口描述（缺什么形状的 primitive / law）。
    pub required: String,
    /// 候选 id（基内已考察的 primitive；或可直接满足目标的 primitive）。
    pub candidates: Vec<String>,
    /// 补充说明。
    pub note: String,
}

/// `TypeMismatch` 的载荷（**装箱**存放，见 [`TermError::TypeMismatch`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeMismatchDetail {
    /// 出错位置（路径描述）。
    pub path: String,
    /// 期望的类型（展示用户写的原文）。
    pub expected: String,
    /// 实际判定的类型。
    pub actual: String,
    /// 补充说明。
    pub note: String,
    /// 缺口线索（可为空）。
    pub hole: Option<HoleHint>,
}

/// 项语言与类型检查的错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TermError {
    /// 语法错误（含字节偏移）。
    Syntax { pos: usize, message: String },
    /// 基加载失败（读不到 / 解析不了 / 结构非法）。
    BasisLoad { path: String, message: String },
    /// 未知 primitive。
    UnknownPrimitive { name: String, known: Vec<String> },
    /// 未知 law（不在 9 条闭集内）。
    UnknownLaw { name: String, known: Vec<String> },
    /// 基里缺少该 law（项语法认识它，基里没有 ⇒ 基不完整）。
    LawMissing { law: String, known: Vec<String> },
    /// law 的签名串解析不了。
    LawSignature { law: String, message: String },
    /// 参数个数不对。
    Arity {
        law: String,
        expected: usize,
        got: usize,
        path: String,
    },
    /// 类型不匹配。
    ///
    /// 载荷**装箱**：本变体是整个枚举里最大的（4 个 String ＋ 一个 `Option<HoleHint>`）
    /// ⇒ 不装箱则 `TermError` 本身约 184 字节 ⇒ 本文件 17 处 `Result<_, TermError>`
    /// 全部触发 clippy 的 `result_large_err`。装箱后枚举降到约 56 字节，
    /// 而**所有函数签名不变**（错误类型仍是 `TermError`，不是 `Box<TermError>`）。
    TypeMismatch(Box<TypeMismatchDetail>),
    /// `par` 的两个分支效果冲突。
    EffectConflict {
        path: String,
        pairs: Vec<(String, String)>,
    },
    /// 迭代次数非法。
    IterationBound { path: String, count: u32 },
    /// 描述长度超预算。
    OverBudget { length: usize, budget: usize },
    /// 期望签名（goal）解析失败。
    GoalSyntax { message: String },
}

impl std::fmt::Display for TermError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax { pos, message } => write!(f, "语法错误（偏移 {pos}）：{message}"),
            Self::BasisLoad { path, message } => write!(f, "基加载失败（{path}）：{message}"),
            Self::UnknownPrimitive { name, known } => write!(
                f,
                "未知 primitive `{name}`；基内 primitive：{}",
                if known.is_empty() {
                    "（无）".to_owned()
                } else {
                    known.join(", ")
                }
            ),
            Self::UnknownLaw { name, known } => write!(
                f,
                "未知 law `{name}`；项语言的闭集是 {} 条法则：{}",
                known.len(),
                known.join(", ")
            ),
            Self::LawMissing { law, known } => write!(
                f,
                "基内缺少 law `{law}`；基内 law：{}",
                if known.is_empty() {
                    "（无）".to_owned()
                } else {
                    known.join(", ")
                }
            ),
            Self::LawSignature { law, message } => {
                write!(f, "law `{law}` 的签名串解析失败：{message}")
            }
            Self::Arity {
                law,
                expected,
                got,
                path,
            } => {
                write!(f, "{path}：law `{law}` 需要 {expected} 个参数，实得 {got}")
            }
            Self::TypeMismatch(detail) => {
                let TypeMismatchDetail {
                    path,
                    expected,
                    actual,
                    note,
                    hole,
                } = &**detail;
                write!(
                    f,
                    "{path}：类型不匹配 —— 期望 {expected}，实际 {actual}{note}"
                )?;
                if let Some(h) = hole {
                    write!(f, "\n  Hole 线索：{}", h.required)?;
                    if !h.candidates.is_empty() {
                        write!(f, "\n  候选 id：{}", h.candidates.join(", "))?;
                    }
                    write!(f, "\n  说明：{}", h.note)?;
                }
                Ok(())
            }
            Self::EffectConflict { path, pairs } => {
                let detail: Vec<String> = pairs.iter().map(|(a, b)| format!("{a} × {b}")).collect();
                write!(
                    f,
                    "{path}：par 的两个分支效果冲突 —— {}（并行执行的结果会依赖调度次序）",
                    detail.join(", ")
                )
            }
            Self::IterationBound { path, count } => write!(
                f,
                "{path}：iter 的迭代次数必须 ≥ 1（实得 {count}；0 不构成有界迭代 ⇒ 无终止度量）"
            ),
            Self::OverBudget { length, budget } => {
                write!(
                    f,
                    "描述长度 {length} 超出预算 {budget}（ADR §4.5.4：成本里必须含描述长度）"
                )
            }
            Self::GoalSyntax { message } => write!(f, "期望签名解析失败：{message}"),
        }
    }
}

impl std::error::Error for TermError {}

// ─── 类型检查 ──────────────────────────────────────────────────────────

/// 类型检查的产物（人读 + 机器可读）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeReport {
    /// 规范化后的项文本。
    pub term: String,
    /// 推断出的签名（未约束的变量显示为 `?A`）。
    pub signature: String,
    /// 描述长度（口径见模块文档 ②）。
    pub description_length: usize,
    /// 本次使用的预算。
    pub budget: usize,
    /// 项内出现的效果种类（排序后）。
    pub effects: Vec<String>,
    /// **未由本检查器核验**的 law 前置条件（如实列出，不隐藏）。
    pub notes: Vec<String>,
}

impl std::fmt::Display for TypeReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "term-check: OK")?;
        writeln!(f, "  项: {}", self.term)?;
        writeln!(f, "  推断签名: {}", self.signature)?;
        writeln!(
            f,
            "  描述长度: {} / 预算 {}",
            self.description_length, self.budget
        )?;
        if !self.effects.is_empty() {
            writeln!(f, "  效果种类: {}", self.effects.join(", "))?;
        }
        for n in &self.notes {
            writeln!(f, "  注: {n}")?;
        }
        Ok(())
    }
}

/// **项的描述长度**（ADR §4.5.4：成本里必须含 description length）。
///
/// 口径：叶子 = 1，内部节点 = 1 + 子项长度之和（详见模块文档 ②）。
pub fn description_length(term: &Term) -> usize {
    match term {
        Term::Name(_) => 1,
        Term::Lift(a) => 1 + description_length(a),
        Term::Seq(a, b)
        | Term::Par(a, b)
        | Term::Alt(a, b)
        | Term::Bind(a, b)
        | Term::Adapt(a, b)
        | Term::Guard(a, b) => 1 + description_length(a) + description_length(b),
        Term::Iter(a, _) => 1 + description_length(a),
        Term::Compress(items) => 1 + items.iter().map(description_length).sum::<usize>(),
    }
}

/// 检查上下文（基 + 代换 + 自由变量计数 + 用到的 law）。
struct Ctx<'a> {
    basis: &'a Basis,
    subst: Subst,
    fresh: u32,
    used_laws: BTreeSet<String>,
    /// **放宽点的运行时披露**（口径 ④）：`bind` 的第二操作数若是基外名字，
    /// 它被当成不透明占位符 ⇒ 该处不产生类型约束 ⇒ 必须**在报告里如实写出**
    /// （不静默）。
    placeholders: Vec<String>,
}

impl<'a> Ctx<'a> {
    fn fresh_var(&mut self, prefix: &str) -> Ty {
        self.fresh += 1;
        Ty::Var(format!("{prefix}_{}", self.fresh))
    }
}

/// **类型检查**（fail-closed）。
///
/// - `basis`：能力基（真源）。
/// - `term`：待检查的项。
/// - `goal`：期望签名（如 `Any -> Any`、`A -> B`）；`None` = 只验良构。
/// - `budget`：描述长度预算。
///
/// 任何不确定 ⇒ `Err`。绝不返回「检查失败但当作通过」。
pub fn typecheck_term(
    basis: &Basis,
    term: &Term,
    goal: Option<&str>,
    budget: usize,
) -> Result<TypeReport, TermError> {
    // 预算先查（最便宜，且与基无关）。
    let length = description_length(term);
    if length > budget {
        return Err(TermError::OverBudget { length, budget });
    }
    let mut ctx = Ctx {
        basis,
        subst: Subst::default(),
        fresh: 0,
        used_laws: BTreeSet::new(),
        placeholders: Vec::new(),
    };
    let sig = infer(term, &mut ctx, "项")?;
    let sig = ctx.subst.resolve(&sig);

    // 期望签名（goal）与推断签名合一。
    if let Some(goal_text) = goal {
        let concrete = basis.concrete_type_names();
        let goal_ty = parse_ty(goal_text, TyMode::Goal, &concrete)
            .map_err(|message| TermError::GoalSyntax { message })?;
        if let Err(reason) = unify(&sig, &goal_ty, &mut ctx.subst) {
            return Err(TermError::TypeMismatch(Box::new(TypeMismatchDetail {
                path: "项根（与期望签名比对）".to_owned(),
                // 展示**用户写的原文**（而不是解析后的 `?A -> (?B, ?C)`）：
                // 报错要让人一眼看到「我写的是什么、你判定成了什么」。
                expected: goal_text.to_owned(),
                actual: sig.to_string(),
                note: format!("（{reason}）"),
                hole: Some(goal_hole_hint(basis, &goal_ty, &ctx.subst, goal_text)),
            })));
        }
    }

    let effects: Vec<String> = effect_kinds(term, basis).into_iter().collect();
    let mut notes = unenforced_requires(basis, &ctx.used_laws);
    // 口径 ④ 的放宽点也进 notes ⇒ 运行时可见（不静默）。
    notes.extend(ctx.placeholders.iter().cloned());
    Ok(TypeReport {
        term: term.render(),
        signature: sig.to_string(),
        description_length: length,
        budget,
        effects,
        notes,
    })
}

/// 便捷入口：文本 → 检查。
pub fn check_term_text(
    basis: &Basis,
    text: &str,
    goal: Option<&str>,
    budget: usize,
) -> Result<TypeReport, TermError> {
    let term = parse_term(text)?;
    typecheck_term(basis, &term, goal, budget)
}

/// 推断一个项的签名。
fn infer(t: &Term, ctx: &mut Ctx<'_>, path: &str) -> Result<Ty, TermError> {
    match t {
        Term::Name(name) => {
            let resolved =
                resolve_name(ctx.basis, name).ok_or_else(|| TermError::UnknownPrimitive {
                    name: name.clone(),
                    known: ctx.basis.primitive_ids(),
                })?;
            match resolved {
                NameRef::Prim(p) => {
                    let concrete = BTreeSet::new();
                    let input =
                        parse_ty(&p.input, TyMode::Contract, &concrete).map_err(|message| {
                            TermError::TypeMismatch(Box::new(TypeMismatchDetail {
                                path: path.to_owned(),
                                expected: format!("primitive `{}` 的契约可解析", p.id),
                                actual: format!("`{}`", p.input),
                                note: format!("（{message}）"),
                                hole: None,
                            }))
                        })?;
                    let output =
                        parse_ty(&p.output, TyMode::Contract, &concrete).map_err(|message| {
                            TermError::TypeMismatch(Box::new(TypeMismatchDetail {
                                path: path.to_owned(),
                                expected: format!("primitive `{}` 的契约可解析", p.id),
                                actual: format!("`{}`", p.output),
                                note: format!("（{message}）"),
                                hole: None,
                            }))
                        })?;
                    Ok(Ty::Arrow(Box::new(input), Box::new(output)))
                }
                NameRef::Law(law) => {
                    // 未饱和的法则项：签名 = 法则自身签名（如裸 `lift` ⇒ `?A -> ?A`）。
                    ctx.used_laws.insert(law.id.clone());
                    parse_ty(&law.signature, TyMode::LawVars, &BTreeSet::new()).map_err(|message| {
                        TermError::LawSignature {
                            law: law.id.clone(),
                            message,
                        }
                    })
                }
            }
        }
        Term::Lift(a) => {
            let s = infer(a, ctx, &format!("{path}·lift 的操作数"))?;
            apply_law(ctx, "l.lift", &[s], path)
        }
        Term::Seq(a, b) => {
            let sa = infer(a, ctx, &format!("{path}·第 1 个参数"))?;
            let sb = infer(b, ctx, &format!("{path}·第 2 个参数"))?;
            apply_law(ctx, "l.seq", &[sa, sb], path)
        }
        Term::Par(a, b) => {
            let sa = infer(a, ctx, &format!("{path}·第 1 个参数"))?;
            let sb = infer(b, ctx, &format!("{path}·第 2 个参数"))?;
            // 效果冲突是 law 的前置条件（`effect_non_conflict`）⇒ 单独判。
            check_effect_conflict(a, b, ctx, path)?;
            apply_law(ctx, "l.par", &[sa, sb], path)
        }
        Term::Alt(a, b) => {
            let sa = infer(a, ctx, &format!("{path}·第 1 个参数"))?;
            let sb = infer(b, ctx, &format!("{path}·第 2 个参数"))?;
            apply_law(ctx, "l.alt", &[sa, sb], path)
        }
        Term::Iter(a, n) => {
            if *n < 1 {
                return Err(TermError::IterationBound {
                    path: path.to_owned(),
                    count: *n,
                });
            }
            let sa = infer(a, ctx, &format!("{path}·被迭代项"))?;
            apply_law(ctx, "l.iter", &[sa], path)
        }
        Term::Bind(a, b) => {
            let sa = infer(a, ctx, &format!("{path}·第 1 个参数"))?;
            // 第二参数是**替换项**（ADR §4.5.3 的 `θ:Θ`）：
            //  · 若是项 ⇒ 其签名参与合一；
            //  · 若是基里没有的名字 ⇒ 不透明占位符，类型未知 ⇒ 给一个自由
            //    变量（不产生任何约束，也不伪造约束）。
            //    口径 ④：这一处**不是 fail-closed** ⇒ 报告里必须如实写出。
            let sb = match b.as_ref() {
                Term::Name(n) if resolve_name(ctx.basis, n).is_none() => {
                    let var = ctx.fresh_var("Theta");
                    ctx.placeholders.push(format!(
                        "`bind` 的第 2 个参数 `{n}` 不在基里 ⇒ 当作**不透明替换占位符**\
                         （自由变量 `{}`）⇒ 该处不产生任何类型约束\
                         （口径 ④：`bind` 的这一处不是 fail-closed）",
                        var
                    ));
                    var
                }
                other => infer(other, ctx, &format!("{path}·第 2 个参数"))?,
            };
            apply_law(ctx, "l.bind", &[sa, sb], path)
        }
        Term::Adapt(a, b) => {
            let sa = infer(a, ctx, &format!("{path}·第 1 个参数"))?;
            let sb = infer(b, ctx, &format!("{path}·第 2 个参数"))?;
            apply_law(ctx, "l.adapt", &[sa, sb], path)
        }
        Term::Guard(a, b) => {
            let sa = infer(a, ctx, &format!("{path}·第 1 个参数"))?;
            let sb = infer(b, ctx, &format!("{path}·第 2 个参数"))?;
            apply_law(ctx, "l.guard", &[sa, sb], path)
        }
        Term::Compress(items) => {
            let mut sigs = Vec::with_capacity(items.len());
            for (i, it) in items.iter().enumerate() {
                sigs.push(infer(it, ctx, &format!("{path}·第 {} 个子项", i + 1))?);
            }
            apply_law(ctx, "l.compress", &sigs, path)
        }
    }
}

/// 把类型里的**所有变量**改成名（alpha-改名）。
///
/// 用途：law 签名的形参（`A`/`B`/`C`）是**该次应用专属**的，
/// 共用一张代换表 ⇒ 不同 law 的同名变量会互相污染（实测：
/// `lift` 先把 `A` 绑成 `Any -> Any`，`seq` 随后就误判）。
/// ⇒ 每次应用 law 前先改名 ⇒ 形参互不干扰。
///
/// 同名变量在**同一次签名内必须共享**（`(A -> B, B -> C)` 的两个 `B`
/// 是同一个变量）⇒ 用 `map` 记录「原名 → 新名」，而不是每个出现各改各的。
fn rename_vars(ty: &Ty, map: &mut BTreeMap<String, String>, counter: &mut u32) -> Ty {
    match ty {
        Ty::Var(n) => {
            let fresh = match map.get(n) {
                Some(v) => v.clone(),
                None => {
                    *counter += 1;
                    let v = format!("{n}_{counter}");
                    map.insert(n.clone(), v.clone());
                    v
                }
            };
            Ty::Var(fresh)
        }
        Ty::Con(c) => Ty::Con(c.clone()),
        Ty::Arrow(a, b) => Ty::Arrow(
            Box::new(rename_vars(a, map, counter)),
            Box::new(rename_vars(b, map, counter)),
        ),
        Ty::Tuple(xs) => Ty::Tuple(xs.iter().map(|x| rename_vars(x, map, counter)).collect()),
        Ty::Family(t) => Ty::Family(Box::new(rename_vars(t, map, counter))),
    }
}

/// 应用一条 law 的类型规则（规则来自基里 law 的 `signature` 串）。
///
/// 规则形态（ADR §4.5.3 的 9 条）：
///
/// ```text
/// A -> A                          （lift：参数与结果同型）
/// (A -> B, B -> C) -> (A -> C)    （seq：串联）
/// (A -> B, C -> D) -> ((A,C)->(B,D))  （par：并行积）
/// (A -> B, A -> B) -> (A -> B)    （alt：同签名择一）
/// (A -> A) -> (A -> A)            （iter：同型迭代）
/// ((A, Theta) -> B, Theta) -> (A -> B)  （bind：特化）
/// (A -> B, B -> B') -> (A -> B')  （adapt：适配）
/// (A -> B, B -> Evidence) -> (A -> B)  （guard：证据包装）
/// {A_i -> B_i} -> ((A, Sigma) -> B)     （compress：反合一，族参数）
/// ```
fn apply_law(ctx: &mut Ctx<'_>, law_id: &str, args: &[Ty], path: &str) -> Result<Ty, TermError> {
    ctx.used_laws.insert(law_id.to_owned());
    let law = ctx
        .basis
        .law_by_id(law_id)
        .ok_or_else(|| TermError::LawMissing {
            law: law_id.to_owned(),
            known: ctx.basis.law_ids(),
        })?;
    let sig = parse_ty(&law.signature, TyMode::LawVars, &BTreeSet::new()).map_err(|message| {
        TermError::LawSignature {
            law: law.id.clone(),
            message,
        }
    })?;
    // **必须 alpha-改名**：law 签名里的 `A`/`B`/`C` 是**该次应用专属**的形参。
    // 若共用同一个代换表，`lift` 的 `A`（= `Any -> Any`）会污染 `seq` 的 `A`
    // ⇒ `seq(p, lift(p))` 会被误判成「`A` 已经是 `Any -> Any`」而报类型不匹配。
    let mut rename_map: BTreeMap<String, String> = BTreeMap::new();
    let sig = rename_vars(&sig, &mut rename_map, &mut ctx.fresh);
    let (arg_ty, res_ty) = match sig {
        Ty::Arrow(a, b) => (*a, *b),
        other => {
            return Err(TermError::LawSignature {
                law: law.id.clone(),
                message: format!("签名不是函数类型（实得 `{other}`）"),
            })
        }
    };

    match arg_ty {
        // 族参数（compress）：结果类型必须**由族元素类型直接构造** ⇒ 先核 law
        // 自身的形状（不依赖实参）⇒ 自相矛盾的族签名在此被拒（fail-closed）。
        Ty::Family(elem) => {
            check_family_result(&elem, &res_ty).map_err(|message| TermError::LawSignature {
                law: law.id.clone(),
                message,
            })?;
            // 所有实参必须与族元素类型合一 ⇒ 全体同签名（反合一的前提）。
            for (i, a) in args.iter().enumerate() {
                if let Err(reason) = unify(&elem, a, &mut ctx.subst) {
                    return Err(TermError::TypeMismatch(Box::new(TypeMismatchDetail {
                        path: format!("{path}·第 {} 个子项", i + 1),
                        expected: elem.to_string(),
                        actual: ctx.subst.resolve(a).to_string(),
                        note: format!("（{reason}）"),
                        hole: Some(HoleHint {
                            required: "与其它子项同签名的项（compress 要求反合一的前提：同签名）"
                                .to_owned(),
                            candidates: ctx.basis.primitive_ids(),
                            note: "compress 的各子项必须能合一到同一个签名".to_owned(),
                        }),
                    })));
                }
            }
            // 结果取**基里声明的结果类型**（alpha-改名后）⇒ 合一代换自动把族
            // 参数绑成实参类型；自由压缩轴保持自由（未被任何合一约束）。
            Ok(ctx.subst.resolve(&res_ty))
        }
        Ty::Tuple(xs) => {
            if args.len() != xs.len() {
                return Err(TermError::Arity {
                    law: law.id.clone(),
                    expected: xs.len(),
                    got: args.len(),
                    path: path.to_owned(),
                });
            }
            for (i, (expected, actual)) in xs.iter().zip(args.iter()).enumerate() {
                if let Err(reason) = unify(expected, actual, &mut ctx.subst) {
                    return Err(TermError::TypeMismatch(Box::new(TypeMismatchDetail {
                        path: format!("{path}·第 {} 个参数", i + 1),
                        expected: expected.to_string(),
                        actual: ctx.subst.resolve(actual).to_string(),
                        note: format!("（{reason}）"),
                        hole: law_hole_hint(ctx.basis, law, expected, actual),
                    })));
                }
            }
            Ok(ctx.subst.resolve(&res_ty))
        }
        other => {
            if args.len() != 1 {
                return Err(TermError::Arity {
                    law: law.id.clone(),
                    expected: 1,
                    got: args.len(),
                    path: path.to_owned(),
                });
            }
            let actual = &args[0];
            if let Err(reason) = unify(&other, actual, &mut ctx.subst) {
                return Err(TermError::TypeMismatch(Box::new(TypeMismatchDetail {
                    path: format!("{path}·操作数"),
                    expected: other.to_string(),
                    actual: ctx.subst.resolve(actual).to_string(),
                    note: format!("（{reason}）"),
                    hole: law_hole_hint(ctx.basis, law, &other, actual),
                })));
            }
            Ok(ctx.subst.resolve(&res_ty))
        }
    }
}

/// 核验「族参数」的结果类型（`l.compress` 的类型规则形状）。
///
/// 语义：`compress` 吃一族**同签名**的项，产出「同型输入 + 一个自由压缩轴 → 同型输出」
/// ⇒ 结果类型必须**由族元素类型直接构造**：
/// - 结果是函数类型；
/// - 结果的输入是二元组 `(族元素的输入, 自由压缩轴)`；
/// - 结果的输出与族元素的输出**逐字同一个类型**（变量身份相同）。
///
/// 比的是**alpha-改名后的类型**（变量身份），**不是**合一后的类型：
/// 合一会把自由变量绑上去 ⇒ 用合一后的类型比较，会把「结果侧与族侧不同名」
/// 这种自相矛盾的签名放过（实测：旧签名 `{A_i -> B_i} -> ((A, Sigma) -> B)`
/// 在合一后「看起来能对上」⇒ 结果与族无关 = 零信息量）。
/// ⇒ 本函数是台账里 `l.compress` 签名的**形状门**：旧签名会红。
fn check_family_result(elem: &Ty, res: &Ty) -> Result<(), String> {
    let (elem_in, elem_out) = match elem {
        Ty::Arrow(a, b) => (a.as_ref(), b.as_ref()),
        other => return Err(format!("族元素的类型不是函数类型（实得 `{other}`）")),
    };
    let (res_in, res_out) = match res {
        Ty::Arrow(a, b) => (a.as_ref(), b.as_ref()),
        other => return Err(format!("族参数的结果类型不是函数类型（实得 `{other}`）")),
    };
    let items = match res_in {
        Ty::Tuple(xs) => xs.as_slice(),
        other => {
            return Err(format!(
                "族参数的结果输入必须是二元组（族元素的输入 + 自由压缩轴），实得 `{other}`"
            ))
        }
    };
    if items.len() != 2 {
        return Err(format!(
            "族参数的结果输入必须恰有 2 个分量（族元素的输入 + 自由压缩轴），实得 {}",
            items.len()
        ));
    }
    if &items[0] != elem_in {
        return Err(format!(
            "族参数的结果输入侧（`{}`）与族元素的输入侧（`{}`）不是同一个类型 \
             ⇒ 结果与族无关（零信息量）",
            items[0], elem_in
        ));
    }
    if res_out != elem_out {
        return Err(format!(
            "族参数的结果输出侧（`{}`）与族元素的输出侧（`{}`）不是同一个类型 \
             ⇒ 结果与族无关（零信息量）",
            res_out, elem_out
        ));
    }
    let elem_vars = ty_vars(elem);
    match &items[1] {
        Ty::Var(name) => {
            if elem_vars.contains(name) {
                return Err(format!(
                    "自由压缩轴 `{name}` 与族元素的变量同名 ⇒ 它不是「额外的」轴"
                ));
            }
        }
        other => {
            return Err(format!("自由压缩轴必须是类型变量（实得 `{}`）", other));
        }
    }
    Ok(())
}

/// law 前置条件失败时的 `Hole` 线索（缺什么形状的 primitive）。
fn law_hole_hint(basis: &Basis, law: &Law, expected: &Ty, actual: &Ty) -> Option<HoleHint> {
    let required = match law.id.as_str() {
        "l.guard" => format!(
            "产出 `Evidence` 的 primitive（`{}` 的第二参数要求 `B -> Evidence`，实得 `{}`）",
            law.id, actual
        ),
        "l.bind" => format!(
            "接受二元组输入的 primitive（`{}` 的第一参数要求 `(A, Θ) -> B`，实得 `{}`）",
            law.id, actual
        ),
        _ => format!(
            "契约形如 `{expected}` 的 primitive（`{}` 要求 `{expected}`）",
            law.id
        ),
    };
    Some(HoleHint {
        required,
        candidates: basis.primitive_ids(),
        note: "基内现有 primitive 均不满足该形状 ⇒ Hole(missing primitive)；\
               按 ADR §4.5.5，补 primitive 需 ≥2 生产消费者 + ADR + 基预算"
            .to_owned(),
    })
}

/// 期望签名不匹配时的 `Hole` 线索。
fn goal_hole_hint(basis: &Basis, goal: &Ty, subst: &Subst, goal_text: &str) -> HoleHint {
    let concrete = basis.concrete_type_names();
    let mut matching = Vec::new();
    for p in &basis.primitives {
        let mut probe = subst.clone();
        let sig = Ty::Arrow(
            Box::new(
                parse_ty(&p.input, TyMode::Contract, &concrete)
                    .unwrap_or_else(|_| Ty::Con(p.input.clone())),
            ),
            Box::new(
                parse_ty(&p.output, TyMode::Contract, &concrete)
                    .unwrap_or_else(|_| Ty::Con(p.output.clone())),
            ),
        );
        if unify(&sig, goal, &mut probe).is_ok() {
            matching.push(p.id.clone());
        }
    }
    if matching.is_empty() {
        HoleHint {
            required: format!("契约形如 `{goal_text}` 的 primitive"),
            candidates: basis.primitive_ids(),
            note: "基内没有任何 primitive 的契约能匹配期望签名 ⇒ Hole(missing primitive)；\
                   上列 id 是已考察的全部 primitive"
                .to_owned(),
        }
    } else {
        HoleHint {
            required: format!("契约形如 `{goal_text}` 的 primitive"),
            candidates: matching,
            note: "基内已有可直接满足该期望签名的 primitive ⇒ 无需扩基".to_owned(),
        }
    }
}

/// 项内出现的**效果种类**（primitive 的 kind 的并集）。
fn effect_kinds(term: &Term, basis: &Basis) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    collect_effects(term, basis, &mut out);
    out
}

fn collect_effects(term: &Term, basis: &Basis, out: &mut BTreeSet<String>) {
    match term {
        Term::Name(name) => {
            if let Some(NameRef::Prim(p)) = resolve_name(basis, name) {
                out.insert(p.kind.clone());
            }
        }
        Term::Lift(a) | Term::Iter(a, _) => collect_effects(a, basis, out),
        Term::Seq(a, b)
        | Term::Par(a, b)
        | Term::Alt(a, b)
        | Term::Bind(a, b)
        | Term::Adapt(a, b)
        | Term::Guard(a, b) => {
            collect_effects(a, basis, out);
            collect_effects(b, basis, out);
        }
        Term::Compress(items) => {
            for it in items {
                collect_effects(it, basis, out);
            }
        }
    }
}

/// 效果冲突判据（口径见模块文档 ③）。
fn effects_conflict(a: &str, b: &str) -> bool {
    matches!(
        (a, b),
        ("write", "write") | ("write", "read") | ("read", "write")
    )
}

/// `par` 的两个分支效果冲突检查。
fn check_effect_conflict(a: &Term, b: &Term, ctx: &Ctx<'_>, path: &str) -> Result<(), TermError> {
    let left = effect_kinds(a, ctx.basis);
    let right = effect_kinds(b, ctx.basis);
    let mut pairs = Vec::new();
    for k1 in &left {
        for k2 in &right {
            if effects_conflict(k1, k2) {
                pairs.push((k1.clone(), k2.clone()));
            }
        }
    }
    if pairs.is_empty() {
        Ok(())
    } else {
        Err(TermError::EffectConflict {
            path: path.to_owned(),
            pairs,
        })
    }
}

/// 本检查器**核验得了**的 law 前置条件。
fn enforced_requires(law_id: &str) -> &'static [&'static str] {
    match law_id {
        // par：效果不冲突（机械可判）
        "l.par" => &["effect_non_conflict"],
        // iter：有界迭代次数（≥1）+ 全局描述长度预算
        "l.iter" => &["termination_measure", "budget"],
        // bind：替换项必须存在（第二个参数）
        "l.bind" => &["substitution"],
        // guard：验证器必须产出 Evidence（类型规则强制）
        "l.guard" => &["evidence"],
        // compress：反合一的前提（同签名）
        "l.compress" => &["anti_unification"],
        _ => &[],
    }
}

/// 用到的 law 里**未被本检查器核验**的前置条件（如实列出）。
fn unenforced_requires(basis: &Basis, used: &BTreeSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    for id in used {
        let Some(law) = basis.law_by_id(id) else {
            continue;
        };
        let enforced = enforced_requires(id);
        for req in &law.requires {
            if enforced.contains(&req.as_str()) {
                continue;
            }
            out.push(format!(
                "`{id}` 的前置条件 `{req}` 未能核验（ADR §4.5.4 的项语法没有承载它的槽位；\
                 台账只记了名字，没有可机械核验的声明）"
            ));
        }
    }
    out
}

// ─── 测试 ──────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// **真实基文件**（仓内真源）——测试必须用它，不能只靠自造基。
    fn real_basis() -> Basis {
        Basis::load().expect("仓内必须存在 config/capability-basis.json")
    }

    /// **带具体类型**的基（补充夹具，**不是**唯一依据）：
    /// 仓内基的契约全是 `Any -> Any` ⇒ 只能测结构；链式推导要测出
    /// 「输入类型接得上」这类真类型关系，必须有一个声明了具体类型的基。
    fn typed_basis() -> Basis {
        Basis {
            primitives: vec![
                Primitive {
                    id: "p.int.read".to_owned(),
                    kind: "read".to_owned(),
                    input: "Int".to_owned(),
                    output: "Text".to_owned(),
                },
                Primitive {
                    id: "p.text.write".to_owned(),
                    kind: "write".to_owned(),
                    input: "Text".to_owned(),
                    output: "Bool".to_owned(),
                },
                Primitive {
                    id: "p.bool.read".to_owned(),
                    kind: "read".to_owned(),
                    input: "Bool".to_owned(),
                    output: "Int".to_owned(),
                },
                Primitive {
                    id: "p.loop.read".to_owned(),
                    kind: "read".to_owned(),
                    input: "Int".to_owned(),
                    output: "Int".to_owned(),
                },
                Primitive {
                    id: "p.pair.read".to_owned(),
                    kind: "read".to_owned(),
                    input: "(Int, Int)".to_owned(),
                    output: "Text".to_owned(),
                },
                Primitive {
                    id: "p.ev.produce".to_owned(),
                    kind: "call".to_owned(),
                    input: "Text".to_owned(),
                    output: "Evidence".to_owned(),
                },
                Primitive {
                    id: "p.pure.kernel".to_owned(),
                    kind: "pure".to_owned(),
                    input: "Any".to_owned(),
                    output: "Any".to_owned(),
                },
            ],
            laws: vec![
                Law {
                    id: "l.lift".to_owned(),
                    signature: "A -> A".to_owned(),
                    requires: vec![],
                },
                Law {
                    id: "l.seq".to_owned(),
                    signature: "(A -> B, B -> C) -> (A -> C)".to_owned(),
                    requires: vec![],
                },
                Law {
                    id: "l.par".to_owned(),
                    signature: "(A -> B, C -> D) -> ((A, C) -> (B, D))".to_owned(),
                    requires: vec![
                        "effect_non_conflict".to_owned(),
                        "effect_merge_policy".to_owned(),
                    ],
                },
                Law {
                    id: "l.alt".to_owned(),
                    signature: "(A -> B, A -> B) -> (A -> B)".to_owned(),
                    requires: vec!["selection_policy".to_owned()],
                },
                Law {
                    id: "l.iter".to_owned(),
                    signature: "(A -> A) -> (A -> A)".to_owned(),
                    requires: vec!["termination_measure".to_owned(), "budget".to_owned()],
                },
                Law {
                    id: "l.bind".to_owned(),
                    signature: "((A, Theta) -> B, Theta) -> (A -> B)".to_owned(),
                    requires: vec!["substitution".to_owned()],
                },
                Law {
                    id: "l.adapt".to_owned(),
                    signature: "(A -> B, B -> B') -> (A -> B')".to_owned(),
                    requires: vec!["adapter_contract".to_owned()],
                },
                Law {
                    id: "l.guard".to_owned(),
                    signature: "(A -> B, B -> Evidence) -> (A -> B)".to_owned(),
                    requires: vec!["evidence".to_owned()],
                },
                Law {
                    id: "l.compress".to_owned(),
                    // 与仓内台账同形（2026-10-20 修订：结果侧必须**引用族参数**）。
                    signature: "{A_i -> B_i} -> ((A_i, Sigma) -> B_i)".to_owned(),
                    requires: vec![
                        "anti_unification".to_owned(),
                        "description_length_gain".to_owned(),
                    ],
                },
            ],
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

    // ── 合法项 ──────────────────────────────────────────────────────

    #[test]
    fn 合法项通过检查() {
        let basis = real_basis();
        let report = check_term_text(
            &basis,
            "seq(p.pure.kernel, lift(p.pure.kernel))",
            Some("Any -> Any"),
            64,
        )
        .expect("合法项必须通过");
        assert_eq!(report.signature, "Any -> Any");
        assert!(report.description_length > 0);
    }

    #[test]
    fn 真实基的闭集数量符合台账() {
        let basis = real_basis();
        assert_eq!(basis.primitives.len(), 9, "基台账 P 应为 9 个 primitive");
        assert_eq!(basis.laws.len(), 9, "基台账 L 应为 9 条 law");
        assert_eq!(basis.effect_kinds.len(), 8, "世界接口应为 8 类");
        assert!(basis.primitive("p.pure.kernel").is_some());
        assert!(basis.law_by_bare("seq").is_some());
    }

    #[test]
    fn 描述长度口径是叶子一加子项之和() {
        let t = parse_term("seq(p.pure.kernel, lift(p.pure.kernel))").expect("解析");
        // seq(1 + 1 + (1 + 1)) = 4
        assert_eq!(description_length(&t), 4);
        let c = parse_term("compress(p.pure.kernel, p.pure.kernel)").expect("解析");
        assert_eq!(description_length(&c), 3, "compress = 1 + 1 + 1");
        let it = parse_term("iter(p.pure.kernel, 3)").expect("解析");
        assert_eq!(description_length(&it), 2, "iter = 1 + 1（次数不计入结构）");
    }

    // ── 非法项（逐类） ──────────────────────────────────────────────

    #[test]
    fn 未知primitive报错() {
        let basis = real_basis();
        let err = check_term_text(&basis, "p.ghost.kernel", None, 64)
            .expect_err("未知 primitive 必须报错");
        assert!(
            matches!(&err, TermError::UnknownPrimitive { name, .. } if name == "p.ghost.kernel"),
            "实得 {err:?}"
        );
        let text = err.to_string();
        assert!(text.contains("未知 primitive"), "{text}");
        assert!(
            text.contains("p.pure.kernel"),
            "错误里应列出基内已知的 primitive：{text}"
        );
    }

    #[test]
    fn 未知law报错() {
        let basis = real_basis();
        let err =
            check_term_text(&basis, "foo(p.pure.kernel)", None, 64).expect_err("未知 law 必须报错");
        assert!(
            matches!(&err, TermError::UnknownLaw { name, .. } if name == "foo"),
            "实得 {err:?}"
        );
        let text = err.to_string();
        assert!(text.contains("未知 law"), "{text}");
        assert!(text.contains("seq"), "错误里应列出 9 条闭集：{text}");
    }

    #[test]
    fn 类型不匹配报错() {
        let basis = real_basis();
        // 期望签名带元组，而 primitive 的契约是 `Any -> Any`（`Any` 不是通配）。
        let err = check_term_text(&basis, "p.pure.kernel", Some("A -> (B, C)"), 64)
            .expect_err("类型不匹配必须报错");
        assert!(
            matches!(&err, TermError::TypeMismatch(_)),
            "实得 {err:?}"
        );
        let text = err.to_string();
        assert!(text.contains("期望"), "{text}");
        assert!(text.contains("实际"), "{text}");
        assert!(text.contains("Hole"), "类型不匹配应给出 Hole 线索：{text}");
    }

    #[test]
    fn 参数个数不对报错() {
        let basis = real_basis();
        let err = check_term_text(&basis, "seq(p.pure.kernel)", None, 64)
            .expect_err("参数个数不对必须报错");
        assert!(matches!(&err, TermError::Syntax { .. }), "实得 {err:?}");
        let text = err.to_string();
        assert!(text.contains("需要 2 个参数"), "{text}");
        assert!(text.contains("实得 1"), "{text}");
    }

    #[test]
    fn par效果冲突报错() {
        let basis = real_basis();
        // 写 × 读 ⇒ 读写竞态（口径 ③）。
        let err = check_term_text(&basis, "par(p.write.kernel, p.read.kernel)", None, 64)
            .expect_err("效果冲突必须报错");
        assert!(
            matches!(&err, TermError::EffectConflict { .. }),
            "实得 {err:?}"
        );
        let text = err.to_string();
        assert!(text.contains("效果冲突"), "{text}");
        assert!(text.contains("write"), "{text}");
        assert!(text.contains("read"), "{text}");
    }

    #[test]
    fn par无冲突通过() {
        let basis = real_basis();
        let report = check_term_text(&basis, "par(p.read.kernel, p.pure.kernel)", None, 64)
            .expect("读 × 纯不得冲突");
        assert!(
            report.signature.contains('('),
            "par 的结果应是元组签名：{}",
            report.signature
        );
    }

    #[test]
    fn 超预算报错() {
        let basis = real_basis();
        let err = check_term_text(&basis, "p.pure.kernel", None, 0).expect_err("超预算必须报错");
        assert!(
            matches!(&err, TermError::OverBudget { length, budget } if *length == 1 && *budget == 0)
        );
        let text = err.to_string();
        assert!(text.contains("描述长度"), "{text}");
        assert!(text.contains("预算"), "{text}");
    }

    #[test]
    fn iter次数必须至少为一() {
        let basis = real_basis();
        let err = check_term_text(&basis, "iter(p.pure.kernel, 0)", None, 64)
            .expect_err("iter 次数 0 必须报错");
        assert!(matches!(&err, TermError::IterationBound { count, .. } if *count == 0));
    }

    // ── 类型规则（用带具体类型的基测真类型关系） ────────────────────

    #[test]
    fn seq链式类型推导() {
        let basis = typed_basis();
        // int.read : Int -> Text ; text.write : Text -> Bool
        let report = check_term_text(
            &basis,
            "seq(p.int.read, p.text.write)",
            Some("Int -> Bool"),
            64,
        )
        .expect("链式推导必须通过");
        assert_eq!(report.signature, "Int -> Bool");

        // 三级链：int.read → text.write → bool.read
        let report2 = check_term_text(
            &basis,
            "seq(seq(p.int.read, p.text.write), p.bool.read)",
            Some("Int -> Int"),
            64,
        )
        .expect("三级链必须通过");
        assert_eq!(report2.signature, "Int -> Int");
    }

    #[test]
    fn seq输入输出接不上时报错() {
        let basis = typed_basis();
        // int.read : Int -> Text ；bool.read : Bool -> Int ⇒ 接不上
        let err = check_term_text(&basis, "seq(p.int.read, p.bool.read)", None, 64)
            .expect_err("接不上必须报错");
        assert!(
            matches!(&err, TermError::TypeMismatch(_)),
            "实得 {err:?}"
        );
    }

    #[test]
    fn alt要求同签名() {
        let basis = typed_basis();
        let ok = check_term_text(
            &basis,
            "alt(p.int.read, p.int.read)",
            Some("Int -> Text"),
            64,
        )
        .expect("同签名 alt 必须通过");
        assert_eq!(ok.signature, "Int -> Text");
        let err = check_term_text(&basis, "alt(p.int.read, p.text.write)", None, 64)
            .expect_err("异签名 alt 必须报错");
        assert!(
            matches!(&err, TermError::TypeMismatch(_)),
            "实得 {err:?}"
        );
    }

    #[test]
    fn iter要求输入输出同型() {
        let basis = typed_basis();
        // 同型（Int -> Int）⇒ 可迭代
        let ok =
            check_term_text(&basis, "iter(p.loop.read, 3)", None, 64).expect("同型迭代必须通过");
        assert_eq!(ok.signature, "Int -> Int");
        // 非同型（Int -> Text）⇒ 无终止度量 ⇒ 报错
        let err = check_term_text(&basis, "iter(p.int.read, 3)", None, 64)
            .expect_err("非同型迭代必须报错");
        assert!(
            matches!(&err, TermError::TypeMismatch(_)),
            "实得 {err:?}"
        );
    }

    #[test]
    fn compress要求各子项同签名() {
        let basis = typed_basis();
        let ok = check_term_text(&basis, "compress(p.int.read, p.int.read)", None, 64)
            .expect("同签名 compress 必须通过");
        assert!(
            ok.signature.contains("Sigma"),
            "compress 的结果应带自由压缩轴：{}",
            ok.signature
        );

        let err = check_term_text(&basis, "compress(p.int.read, p.text.write)", None, 64)
            .expect_err("异签名 compress 必须报错");
        assert!(
            matches!(&err, TermError::TypeMismatch(_)),
            "实得 {err:?}"
        );
        let text = err.to_string();
        assert!(text.contains("同签名"), "{text}");
    }

    #[test]
    fn guard要求验证器产出证据() {
        let basis = typed_basis();
        let ok = check_term_text(&basis, "guard(p.int.read, p.ev.produce)", None, 64)
            .expect("产出 Evidence 的验证器必须通过");
        assert_eq!(ok.signature, "Int -> Text");
        // 产出 Bool 的验证器不是证据 ⇒ 报错并给 Hole 线索。
        let err = check_term_text(&basis, "guard(p.int.read, p.text.write)", None, 64)
            .expect_err("非 Evidence 验证器必须报错");
        assert!(
            matches!(&err, TermError::TypeMismatch(_)),
            "实得 {err:?}"
        );
        assert!(err.to_string().contains("Evidence"), "{}", err);
    }

    #[test]
    fn bind要求二元组契约() {
        let basis = typed_basis();
        // p.pair.read : (Int, Int) -> Text ⇒ bind 后是 Int -> Text
        let ok = check_term_text(&basis, "bind(p.pair.read, schema)", None, 64)
            .expect("二元组契约必须能 bind");
        assert!(ok.signature.starts_with("Int"), "实得 {}", ok.signature);
        // 非二元组契约 ⇒ 报错 + Hole 线索
        let err = check_term_text(&basis, "bind(p.int.read, schema)", None, 64)
            .expect_err("非二元组契约必须报错");
        assert!(
            matches!(&err, TermError::TypeMismatch(_)),
            "实得 {err:?}"
        );
        assert!(err.to_string().contains("Hole"), "{}", err);
    }

    #[test]
    fn adapt要求适配器输入接上() {
        let basis = typed_basis();
        let ok = check_term_text(&basis, "adapt(p.int.read, p.text.write)", None, 64)
            .expect("适配必须通过");
        assert_eq!(ok.signature, "Int -> Bool");
        let err = check_term_text(&basis, "adapt(p.int.read, p.bool.read)", None, 64)
            .expect_err("接不上必须报错");
        assert!(
            matches!(&err, TermError::TypeMismatch(_)),
            "实得 {err:?}"
        );
    }

    // ── 基加载 ──────────────────────────────────────────────────────

    #[test]
    fn 基文件缺失时报错() {
        let missing = std::env::temp_dir().join("nt_term_缺基的路径_不存在.json");
        let err = Basis::load_from(&missing).expect_err("基缺失必须报错");
        assert!(matches!(&err, TermError::BasisLoad { .. }), "实得 {err:?}");
        let text = err.to_string();
        assert!(text.contains("基加载失败"), "{text}");
    }

    #[test]
    fn 基文件损坏时报错() {
        let broken =
            std::env::temp_dir().join(format!("nt_term_broken_basis_{}.json", std::process::id()));
        std::fs::write(&broken, "{ 这不是 JSON").expect("写坏基");
        let err = Basis::load_from(&broken).expect_err("坏基必须报错");
        assert!(matches!(&err, TermError::BasisLoad { .. }), "实得 {err:?}");
        let _ = std::fs::remove_file(&broken);
    }

    // ── 解析 ────────────────────────────────────────────────────────

    #[test]
    fn 解析失败必须给位置() {
        let err = parse_term("seq(p.pure.kernel").expect_err("缺右括号必须报错");
        match err {
            TermError::Syntax { pos, .. } => assert!(pos > 0, "位置必须给出，实得 {pos}"),
            other => panic!("实得 {other:?}"),
        }
    }

    #[test]
    fn 解析失败不得返回空项() {
        assert!(parse_term("").is_err(), "空文本必须报错");
        assert!(parse_term("   ").is_err(), "空白必须报错");
        assert!(parse_term("seq()").is_err(), "缺参数必须报错");
    }

    #[test]
    fn 未核验的前置条件如实列出() {
        let basis = real_basis();
        let report = check_term_text(&basis, "alt(p.pure.kernel, p.pure.kernel)", None, 64)
            .expect("alt 仍可用");
        assert!(
            report.notes.iter().any(|n| n.contains("selection_policy")),
            "alt 的选择策略无法核验，必须如实列出：{:?}",
            report.notes
        );
    }

    #[test]
    fn 基内缺law必须报错() {
        // 基不完整（少一条 law）⇒ 必须 fail-closed，而不是「跳过这条法则」。
        let mut basis = real_basis();
        basis.laws.retain(|l| l.id != "l.seq");
        let err = check_term_text(&basis, "seq(p.pure.kernel, p.pure.kernel)", None, 64)
            .expect_err("基内缺 law 必须报错");
        assert!(
            matches!(&err, TermError::LawMissing { law, .. } if law == "l.seq"),
            "实得 {err:?}"
        );
        let text = err.to_string();
        assert!(text.contains("基内缺少 law"), "{text}");
        assert!(text.contains("l.alt"), "错误里应列出基内现有的 law：{text}");
    }

    #[test]
    fn 裸lift是未饱和的法则项() {
        let basis = real_basis();
        // ADR §4.5.4 的语法把 `lift` 写成裸形 ⇒ 它是**未饱和**的法则项，
        // 签名 = 法则自身签名（`?A -> ?A`）。
        let report = check_term_text(&basis, "lift", None, 64).expect("裸 lift 必须是合法项");
        assert_eq!(report.signature, "?A -> ?A");
        // 而 `lift(t)` 是对 t 施加提升 ⇒ 签名 = t 的签名。
        let applied =
            check_term_text(&basis, "lift(p.pure.kernel)", None, 64).expect("lift(t) 必须通过");
        assert_eq!(applied.signature, "Any -> Any");
    }

    /// **闭集里某个算子的最小合法样例项**（用于「解析器认识它」这条判据）。
    fn closure_sample_term(name: &str, arity: usize) -> String {
        match name {
            // `iter(t, n)` 的 `n` 是次数字面量，不是项 ⇒ 由解析器单独处理。
            "iter" => "iter(p.pure.kernel, 1)".to_owned(),
            _ => {
                let args: Vec<&str> = std::iter::repeat("p.pure.kernel").take(arity).collect();
                format!("{name}({})", args.join(", "))
            }
        }
    }

    /// **闭集 ⇄ 解析器 ⇄ 基**：三方是否逐项一致（少一条 / 多一条都要红）。
    ///
    /// 为什么要有这道判据：`LAW_CLOSURE` 与 `build_app` 的分派曾经各写一份
    /// ⇒ 改一处忘另一处 ⇒ 闭集漂移（ADR §4.5.3 的「9 条是闭集」被破坏，
    /// 而没有任何东西会红）。现在三方由同一判据钉死。
    fn closure_matches_basis(basis: &Basis) -> Result<(), String> {
        // ① law id 集合逐项一致（基多一条 / 少一条都红）。
        let basis_ids: BTreeSet<String> = basis.laws.iter().map(|l| l.id.clone()).collect();
        let closure_ids: BTreeSet<String> = LAW_CLOSURE
            .iter()
            .map(|(name, _)| format!("l.{name}"))
            .collect();
        if basis_ids != closure_ids {
            let extra: Vec<&String> = basis_ids.difference(&closure_ids).collect();
            let missing: Vec<&String> = closure_ids.difference(&basis_ids).collect();
            return Err(format!(
                "闭集与基里的 law id 集合不一致：基多出 {extra:?}，闭集多出 {missing:?}"
            ));
        }
        // ② 裸名一致（`l.foo` ⇒ `foo`）⇒ 换元（改 id 但名字还在）也红。
        for law in &basis.laws {
            let bare = law.id.strip_prefix("l.").unwrap_or(&law.id);
            if !LAW_CLOSURE.iter().any(|(name, _)| *name == bare) {
                return Err(format!("基里的 law `{}` 不在闭集里", law.id));
            }
        }
        // ③ 闭集里的每个算子都能被**解析器**接受（闭集与项语法没脱节）。
        for (name, arity) in LAW_CLOSURE.iter() {
            let text = closure_sample_term(name, *arity);
            if let Err(e) = parse_term(&text) {
                return Err(format!("闭集里的 `{name}` 无法被解析器接受（{text}）：{e}"));
            }
        }
        Ok(())
    }

    #[test]
    fn 闭集与基里的law集合逐项一致() {
        let basis = real_basis();
        closure_matches_basis(&basis).expect("闭集 ⇄ 解析器 ⇄ 基 必须逐项一致");
        // 变异证据：判据本身必须会红（否则这道门是空转）。
        let mut fewer = basis.clone();
        fewer.laws.retain(|l| l.id != "l.seq");
        assert!(
            closure_matches_basis(&fewer).is_err(),
            "基里少一条 law 必须判红"
        );
        let mut more = basis.clone();
        more.laws.push(Law {
            id: "l.ghost".to_owned(),
            signature: "A -> A".to_owned(),
            requires: vec![],
        });
        assert!(
            closure_matches_basis(&more).is_err(),
            "基里多一条 law 必须判红"
        );
        let mut renamed = basis.clone();
        if let Some(law) = renamed.laws.iter_mut().find(|l| l.id == "l.alt") {
            law.id = "l.alt2".to_owned();
        }
        assert!(
            closure_matches_basis(&renamed).is_err(),
            "law id 换元必须判红"
        );
    }

    #[test]
    fn par的效果合并策略前置必须如实列出() {
        let basis = real_basis();
        // ADR §4.5.3 明写「`par` 必须声明效果合并策略」⇒ 台账里必须有这条
        // requires ⇒ 检查器必须**如实列入未核验前置**（不得静默忽略）。
        let law = basis.law_by_id("l.par").expect("基里必须有 l.par");
        assert!(
            law.requires.iter().any(|r| r == "effect_merge_policy"),
            "台账里 l.par 缺 `effect_merge_policy`：{:?}",
            law.requires
        );
        let report = check_term_text(&basis, "par(p.read.kernel, p.pure.kernel)", None, 64)
            .expect("par 必须通过");
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("effect_merge_policy")),
            "效果合并策略必须如实列入未核验前置：{:?}",
            report.notes
        );
    }

    #[test]
    fn compress的结果必须由族参数决定() {
        let basis = typed_basis();
        let ok = check_term_text(&basis, "compress(p.int.read, p.int.read)", None, 64)
            .expect("同签名 compress 必须通过");
        // 结果 = (族统一后的输入, 自由压缩轴) -> 族统一后的输出。
        assert!(ok.signature.contains("Sigma"), "实得 {}", ok.signature);
        assert!(ok.signature.contains("Int"), "实得 {}", ok.signature);
        assert!(ok.signature.contains("Text"), "实得 {}", ok.signature);

        // 变异证据：**旧的自相矛盾签名**（结果侧 `A`/`B` 与族侧 `A_i`/`B_i`
        // 不同名 ⇒ 结果与族无关 = 零信息量）必须被拒 ⇒ 证明这道门不是空转。
        let mut broken = typed_basis();
        if let Some(law) = broken.laws.iter_mut().find(|l| l.id == "l.compress") {
            law.signature = "{A_i -> B_i} -> ((A, Sigma) -> B)".to_owned();
        }
        let err = check_term_text(&broken, "compress(p.int.read, p.int.read)", None, 64)
            .expect_err("结果侧与族侧不同名的族签名必须被拒");
        assert!(
            matches!(&err, TermError::LawSignature { .. }),
            "实得 {err:?}"
        );
        let text = err.to_string();
        assert!(text.contains("零信息量"), "{text}");
    }

    #[test]
    fn 台账里每条requires要么被核验要么被如实列出() {
        // 用带具体类型的基（能真正用上 bind/guard）；其 requires 与仓内台账一致。
        let basis = typed_basis();
        let cases: [(&str, &str); 9] = [
            ("l.lift", "lift(p.int.read)"),
            ("l.seq", "seq(p.int.read, p.text.write)"),
            ("l.par", "par(p.int.read, p.bool.read)"),
            ("l.alt", "alt(p.int.read, p.int.read)"),
            ("l.iter", "iter(p.loop.read, 2)"),
            ("l.bind", "bind(p.pair.read, schema)"),
            ("l.adapt", "adapt(p.int.read, p.text.write)"),
            ("l.guard", "guard(p.int.read, p.ev.produce)"),
            ("l.compress", "compress(p.int.read, p.int.read)"),
        ];
        for (law_id, text) in cases {
            let report = check_term_text(&basis, text, None, 64)
                .unwrap_or_else(|e| panic!("{law_id} 的样例项 `{text}` 应当合法: {e}"));
            let law = basis.law_by_id(law_id).expect("样例 law 必须存在");
            let enforced = enforced_requires(law_id);
            for req in &law.requires {
                if enforced.contains(&req.as_str()) {
                    continue;
                }
                assert!(
                    report.notes.iter().any(|n| n.contains(req.as_str())),
                    "{law_id} 的未核验前置 `{req}` 必须出现在 notes 里（不得静默忽略）：{:?}",
                    report.notes
                );
            }
        }
    }

    #[test]
    fn bind的基外占位符必须如实披露() {
        // 口径 ④：`bind` 的第二操作数若是基外名字 ⇒ 不透明占位符 ⇒
        // 该处**不产生类型错误** ⇒ 必须**在报告里如实写出**（不静默）。
        let basis = typed_basis();
        let report = check_term_text(&basis, "bind(p.pair.read, schema)", None, 64)
            .expect("基外占位符不产生类型错误");
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.contains("不透明替换占位符") && n.contains("schema")),
            "口径 ④ 的放宽点必须在报告里如实写出：{:?}",
            report.notes
        );
    }

    /// **闭集门（生产接线）**：仓里**每一份** CellManifest 的 `term` 必须
    /// 通过类型检查，且 `basis_refs` 里的每个 id 必须是基里真实存在的
    /// primitive / law。
    ///
    /// # 为什么这道门必须有（不是「有测试就够了」）
    ///
    /// 类型检查器若只在自己的单测里跑 ⇒ 它与**真实语料**没有绑定：
    /// 清单里写一个不存在的 primitive / 一个类型不合的项，**没有任何东西会红**。
    /// ⇒ 把「仓里现存的清单」当语料跑一遍 ⇒ 语料坏了，门就红。
    /// （与 `market.rs` 的 `json清单是编译期清单的超集` 同一思路：门对**真源**，
    /// 不对夹具。）
    ///
    /// 语料路径按 `CARGO_MANIFEST_DIR/../../config/cell-manifests` 取
    /// （crate 在 `crates/nt-core-capability-tree/` ⇒ 上两级是仓根）。
    /// 目录不存在 ⇒ **跳过并说明**（不是所有 checkout 都有它），
    /// 但**存在却解析不了** ⇒ 必须红。
    #[test]
    fn 仓内每份CellManifest的项都必须类型正确() {
        let basis = real_basis();
        // 语料目录：环境变量优先（与 `nt_data_cell::cell_manifest_dir()` 同一口径），
        // 否则仓内默认位置。环境变量存在的**唯一正当用途**是**验证这道门会红**
        // （拿一份坏清单喂它）—— 正例语料永远是仓内那份。
        let dir = match std::env::var_os("NT_CELL_MANIFESTS") {
            Some(d) => std::path::PathBuf::from(d),
            None => {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/cell-manifests")
            }
        };
        if !dir.is_dir() {
            eprintln!(
                "[nt_term] 跳过：没有 {}（本 checkout 无 cell 清单）",
                dir.display()
            );
            return;
        }
        let mut checked = 0usize;
        let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
            .expect("读 cell 清单目录")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
            .collect();
        files.sort();
        for path in files {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("读 {} 失败: {e}", path.display()));
            let value: serde_json::Value = serde_json::from_str(&text)
                .unwrap_or_else(|e| panic!("解析 {} 失败: {e}", path.display()));
            let term = value
                .get("term")
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| panic!("{} 缺 term", path.display()));
            let report = check_term_text(&basis, term, None, 64).unwrap_or_else(|e| {
                panic!("⛔ {} 的 term `{term}` 未通过类型检查: {e}", path.display())
            });
            assert!(
                report.description_length <= 64,
                "⛔ {} 的描述长度 {} 超预算",
                path.display(),
                report.description_length
            );
            // basis_refs 的每个 id 必须是基里真实存在的 primitive / law。
            if let Some(refs) = value.get("basis_refs").and_then(|v| v.as_array()) {
                for r in refs {
                    let id = r
                        .as_str()
                        .unwrap_or_else(|| panic!("{} 的 basis_refs 含非字符串", path.display()));
                    assert!(
                        basis.primitive(id).is_some() || basis.law_by_id(id).is_some(),
                        "⛔ {} 的 basis_refs `{id}` 不是基里的 primitive/law",
                        path.display()
                    );
                }
            }
            checked += 1;
        }
        assert!(
            checked > 0,
            "⛔ cell 清单目录存在却一份都没检查到（语料为空 ⇒ 门形同虚设）"
        );
        eprintln!("[nt_term] 已类型检查 {checked} 份 cell 清单");
    }
}
