//! L2 知识层 — 缓慢进化: 理论、因果链、矛盾、向量索引

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 理论条目 (IIT/GWT/FEP/CTM/HOT)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Theory {
    pub id: String,
    pub name: String,
    pub full_name: String,
    pub core_claim: String,
    pub mathematical_basis: String,
    pub neo_trix_mapping: String,
    pub confidence: f64, // 0.0 - 1.0
}

/// 因果推理链 If→Then→So
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CausalPattern {
    pub id: String,
    pub if_conditions: Vec<String>,
    pub then_consequences: Vec<String>,
    pub so_implications: Vec<String>,
    pub theory_origin: String,  // which theory this comes from
    pub confidence: f64,
}

/// 矛盾与解决方案
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contradiction {
    pub id: String,
    pub thesis: String,
    pub antithesis: String,
    pub resolution: String,
    pub category: String, // "engineering" | "ethical" | "practical" | "theoretical"
}

/// 反事实分析
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Counterfactual {
    pub id: String,
    pub if_condition: String,
    pub then_consequence: String,
    pub so_implication: String,
    pub domain: String, // "engineering" | "social" | "long-term"
}

/// 前向链输入事实（已知为真 + 置信）。
#[derive(Debug, Clone)]
pub struct NtInferenceFact {
    pub text: String,
    pub confidence: f64,
}

/// 前向链产出单步（哪条规则由哪些前提推出什么结论）。
#[derive(Debug, Clone)]
pub struct NtInferenceStep {
    pub rule_id: String,
    pub premises: Vec<String>,
    pub conclusion: String,
    pub confidence: f64,
}

/// 前向链停机原因（NTS-E13：先声明界，报告写明哪条触发）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtChainStop {
    /// 推出 query。
    Entailed,
    /// 议程清空仍未推出（注意：≠"不蕴含"，规则集只含定子句，超限表达推不出）。
    Saturated,
    /// 步数用尽。
    MaxSteps,
    /// 派生数用尽。
    MaxDerived,
}

/// 前向链报告。
#[derive(Debug, Clone)]
pub struct NtForwardChainReport {
    pub derived: Vec<NtInferenceStep>,
    pub entailed: Option<String>,
    pub steps: usize,
    pub stop: NtChainStop,
}

/// 归结反驳报告（`entailed` 仅在派生出空子句时为真）。
#[derive(Debug, Clone)]
pub struct NtResolutionReport {
    pub derived: usize,
    pub entailed: bool,
    pub empty_clause: bool,
    pub steps: usize,
    pub stop: NtChainStop,
}

/// L2 知识层 — 缓慢进化
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrystalKnowledge {
    pub theories: HashMap<String, Theory>,
    pub patterns: Vec<CausalPattern>,
    pub contradictions: Vec<Contradiction>,
    pub counterfactuals: Vec<Counterfactual>,
    pub domain_tags: Vec<String>,
}

impl Default for CrystalKnowledge {
    fn default() -> Self {
        Self::new()
    }
}

impl CrystalKnowledge {
    pub fn new() -> Self {
        let mut k = Self {
            theories: HashMap::new(),
            patterns: Vec::new(),
            contradictions: Vec::new(),
            counterfactuals: Vec::new(),
            domain_tags: Vec::new(),
        };
        k.init_default_theories();
        k.init_default_patterns();
        k
    }

    /// 初始化默认理论
    fn init_default_theories(&mut self) {
        let theories = vec![
            ("IIT".into(), Theory {
                id: "IIT".into(),
                name: "Integrated Information Theory".into(),
                full_name: "Integrated Information Theory of Consciousness".into(),
                core_claim: "Consciousness = integrated information (Φ)".into(),
                mathematical_basis: "Φ = I(system) - Σ I(parts)".into(),
                neo_trix_mapping: "HyperCube binding increases Φ, nt_core_cad_consciousness".into(),
                confidence: 0.7,
            }),
            ("GWT".into(), Theory {
                id: "GWT".into(),
                name: "Global Workspace Theory".into(),
                full_name: "Global Workspace Theory of Consciousness".into(),
                core_claim: "Consciousness = global broadcast of information".into(),
                mathematical_basis: "C = Σ(w_i * x_i) where broadcast is global".into(),
                neo_trix_mapping: "GWT attention router, nt_core_consciousness broadcast".into(),
                confidence: 0.8,
            }),
            ("FEP".into(), Theory {
                id: "FEP".into(),
                name: "Free Energy Principle".into(),
                full_name: "Free Energy Principle (Karl Friston)".into(),
                core_claim: "All adaptive systems minimize variational free energy".into(),
                mathematical_basis: "F = E_q[ln q(θ) - ln p(θ,x)]".into(),
                neo_trix_mapping: "nt_feel fep_iit_bridge, prediction error minimization".into(),
                confidence: 0.75,
            }),
            ("CTM".into(), Theory {
                id: "CTM".into(),
                name: "Global Neuronal Workspace".into(),
                full_name: "Global Neuronal Workspace Theory (Baars)".into(),
                core_claim: "Consciousness arises from global information broadcasting".into(),
                mathematical_basis: "Workspace = STM + LTM + Up-Tree + Down-Tree".into(),
                neo_trix_mapping: "stream_buffer, cognitive_load, specious_present".into(),
                confidence: 0.7,
            }),
            ("HOT".into(), Theory {
                id: "HOT".into(),
                name: "Higher-Order Thought".into(),
                full_name: "Higher-Order Thought Theory (Rosenthal)".into(),
                core_claim: "Consciousness requires higher-order representation".into(),
                mathematical_basis: "C = FirstOrder(x) AND HigherOrder(FirstOrder(x))".into(),
                neo_trix_mapping: "inner_critic, metacognitive_evaluator, self_audit".into(),
                confidence: 0.65,
            }),
        ];
        for (k, v) in theories {
            self.theories.insert(k, v);
        }
    }

    /// 初始化默认因果链
    fn init_default_patterns(&mut self) {
        self.patterns = vec![
            CausalPattern {
                id: "CP-001".into(),
                if_conditions: vec!["HyperCube binding occurs".into()],
                then_consequences: vec!["Φ increases".into(), "New concepts emerge".into()],
                so_implications: vec!["Binding is a consciousness amplifier".into()],
                theory_origin: "IIT".into(),
                confidence: 0.8,
            },
            CausalPattern {
                id: "CP-002".into(),
                if_conditions: vec!["Global broadcast occurs".into(), "Information is novel".into()],
                then_consequences: vec!["Attention shifts".into(), "Learning occurs".into()],
                so_implications: vec!["Broadcast is the trigger for consciousness".into()],
                theory_origin: "GWT".into(),
                confidence: 0.75,
            },
            CausalPattern {
                id: "CP-003".into(),
                if_conditions: vec!["Prediction error is high".into()],
                then_consequences: vec!["Learning rate increases".into(), "Model updates".into()],
                so_implications: vec!["Error drives adaptation".into()],
                theory_origin: "FEP".into(),
                confidence: 0.85,
            },
            CausalPattern {
                id: "CP-004".into(),
                if_conditions: vec!["Task completes successfully".into()],
                then_consequences: vec!["Success recorded in KB".into(), "Pattern reused".into()],
                so_implications: vec!["Success builds capability".into()],
                theory_origin: "NeoTrix".into(),
                confidence: 0.9,
            },
            CausalPattern {
                id: "CP-005".into(),
                if_conditions: vec!["Task fails".into()],
                then_consequences: vec!["Failure analyzed".into(), "Root cause identified".into()],
                so_implications: vec!["Failure drives learning".into()],
                theory_origin: "NeoTrix".into(),
                confidence: 0.9,
            },
        ];
    }

    /// 添加新理论
    pub fn add_theory(&mut self, theory: Theory) {
        self.theories.insert(theory.id.clone(), theory);
    }

    /// 添加新因果链
    pub fn add_pattern(&mut self, mut pattern: CausalPattern) {
        // id 唯一化：`patterns.len()+1` 式编号在四个前缀（KC-/FP-/KB-/FUSED-）间会撞
        // id（各自都从 1 起算）⇒ `nt_crystal_reasoning.rs:127` 的
        // `provenance: format!("Causal:{}", p.id)` 溯源会指向两个不同模式。
        // 在唯一收口（本方法）内统一消歧：同 id 已存在则追加 `-2`/`-3` 后缀。
        if self.patterns.iter().any(|p| p.id == pattern.id) {
            let base = pattern.id.clone();
            let mut n = 2usize;
            loop {
                let candidate = format!("{}-{}", base, n);
                if !self.patterns.iter().any(|p| p.id == candidate) {
                    pattern.id = candidate;
                    break;
                }
                n += 1;
            }
        }
        self.patterns.push(pattern);
    }

    /// 添加新矛盾
    pub fn add_contradiction(&mut self, c: Contradiction) {
        self.contradictions.push(c);
    }

    /// 前向链式推演（基础推演能力 · 纯函数）。
    ///
    /// 方法论熔炼自：
    /// - CMU 15281 命题逻辑讲义：Modus Ponens + 前向链（agenda/count/inferred，
    ///   仅定子句 definite clauses）；
    /// - `PedrobyJoao/proplog-inference`（MIT）：`kb |= q` 的规则搜索思想
    ///   （其 V2 自认不完备会假阴性 → 这里如实报告 `Saturated` 而非"不蕴含"）。
    ///
    /// 映射：`CausalPattern{ if_conditions: 前提合取，then_consequences[0]: 结论 }`
    /// 即一条定子句。前提匹配为规整化字符串精确相等（无合一、无否定 ——
    /// 与 CMU 前向链的定子句限制一致，超限输入直接不触发，不瞎推）。
    /// 置信传播：演绎保真 → 瓶颈为最弱前提 `min(premise) * rule.confidence`。
    /// 有界停机（NTS-E13）：调用方先声明 `max_steps/max_derived`，报告写明哪条界触发。
    pub fn nt_forward_chain(
        &self,
        facts: &[NtInferenceFact],
        query: Option<&str>,
        max_steps: usize,
        max_derived: usize,
    ) -> NtForwardChainReport {
        use std::collections::{HashMap, HashSet, VecDeque};
        let norm = |s: &str| s.trim().to_string();
        let mut known: HashMap<String, f64> = HashMap::new();
        for f in facts {
            let k = norm(&f.text);
            if k.is_empty() {
                continue;
            }
            let c = f.confidence.clamp(0.0, 1.0);
            match known.get(&k) {
                Some(old) if *old >= c => {}
                _ => {
                    known.insert(k, c);
                }
            }
        }
        // 规则预处理：空前提/空结论的规则跳过（前者会无条件点火爆炸，后者无产出）。
        struct Rule<'a> {
            id: &'a str,
            premises: Vec<String>,
            conclusion: String,
            conf: f64,
            remaining: usize,
        }
        let mut rules: Vec<Rule<'_>> = Vec::new();
        for p in &self.patterns {
            if p.if_conditions.is_empty() || p.then_consequences.is_empty() {
                continue;
            }
            let premises: Vec<String> = p.if_conditions.iter().map(|s| norm(s)).collect();
            let conclusion = norm(&p.then_consequences[0]);
            if conclusion.is_empty() || premises.iter().any(|s| s.is_empty()) {
                continue;
            }
            let remaining = premises.len();
            rules.push(Rule {
                id: p.id.as_str(),
                premises,
                conclusion,
                conf: p.confidence.clamp(0.0, 1.0),
                remaining,
            });
        }
        let mut agenda: VecDeque<String> = known.keys().cloned().collect();
        let mut inferred: HashSet<String> = known.keys().cloned().collect();
        let mut fired: HashSet<String> = HashSet::new();
        let mut derived: Vec<NtInferenceStep> = Vec::new();
        let mut steps = 0usize;
        let query_norm = query.map(norm);
        // 首查：query 本来就是事实 → 直接蕴含（0 步）。
        if let Some(q) = &query_norm {
            if known.contains_key(q) {
                return NtForwardChainReport {
                    derived,
                    entailed: Some(q.clone()),
                    steps: 0,
                    stop: NtChainStop::Entailed,
                };
            }
        }
        while let Some(sym) = agenda.pop_front() {
            if steps >= max_steps || derived.len() >= max_derived {
                break;
            }
            steps += 1;
            for r in rules.iter_mut() {
                if fired.contains(r.id) {
                    continue;
                }
                if !r.premises.iter().any(|p| p == &sym) {
                    continue;
                }
                if r.remaining > 0 {
                    r.remaining -= 1;
                }
                if r.remaining != 0 {
                    continue;
                }
                // 全部前提已知 → Modus Ponens 点火（取点火时刻各前提置信最小值）。
                let mut min_prem = 1.0f64;
                let mut all_known = true;
                for p in &r.premises {
                    match known.get(p) {
                        Some(c) => {
                            if *c < min_prem {
                                min_prem = *c;
                            }
                        }
                        None => {
                            all_known = false;
                            break;
                        }
                    }
                }
                if !all_known {
                    continue;
                }
                fired.insert(r.id.to_string());
                let conf = (min_prem * r.conf).clamp(0.0, 1.0);
                // 多源同结论融合（归纳语义）：链内用 min（演绎保真），链间用
                // noisy-OR（独立支撑叠加，而非 `fuse` 的投票权重求和 —— 后者是
                // 共识排序分，不是概率，口径不同故此处不用求和）。
                if let Some(old) = known.get(&r.conclusion).copied() {
                    let fused = Self::nt_fuse_confidences(old, conf);
                    known.insert(r.conclusion.clone(), fused);
                    derived.push(NtInferenceStep {
                        rule_id: r.id.to_string(),
                        premises: r.premises.clone(),
                        conclusion: r.conclusion.clone(),
                        confidence: fused,
                    });
                } else {
                    derived.push(NtInferenceStep {
                        rule_id: r.id.to_string(),
                        premises: r.premises.clone(),
                        conclusion: r.conclusion.clone(),
                        confidence: conf,
                    });
                    inferred.insert(r.conclusion.clone());
                    known.insert(r.conclusion.clone(), conf);
                    agenda.push_back(r.conclusion.clone());
                }
                // query 命中只记录不提前返回：继续跑完议程以收集全部独立支撑
                // （融合置信需要所有路径；界仍由 max_steps/max_derived 约束）。
                if derived.len() >= max_derived {
                    break;
                }
            }
        }
        // 终判：query 在已知集（含派生）即蕴含 —— 全部支撑已融合，置信最完备。
        if let Some(q) = query_norm {
            if known.contains_key(&q) {
                return NtForwardChainReport {
                    derived,
                    entailed: Some(q),
                    steps,
                    stop: NtChainStop::Entailed,
                };
            }
        }
        let stop = if steps >= max_steps {
            NtChainStop::MaxSteps
        } else if derived.len() >= max_derived {
            NtChainStop::MaxDerived
        } else {
            NtChainStop::Saturated
        };
        NtForwardChainReport {
            derived,
            entailed: None,
            steps,
            stop,
        }
    }

    /// 多源置信融合（noisy-OR）：独立支撑路径叠加。
    ///
    /// 口径说明（与 `fuse` 的权重求和区分）：`task_fusion.fuse` 的 `weight`
    /// 是共识排序分（谁重谁当代表），不是概率；这里是同一结论被多条规则
    /// 独立推出时的概率融合：`1 − Π(1−cᵢ)`。链内单步仍用 min（演绎保真）。
    pub fn nt_fuse_confidences(a: f64, b: f64) -> f64 {
        let a = a.clamp(0.0, 1.0);
        let b = b.clamp(0.0, 1.0);
        (1.0 - (1.0 - a) * (1.0 - b)).clamp(0.0, 1.0)
    }

    /// 干预效应（Pearl 因果阶梯 L2 `do()` 的最小可计算子集，纯函数）。
    ///
    /// 阶梯映射（公共因果理论，只取设计）：L1 关联 = 共现/Jaccard（`verify`
    /// 的 coverage 语义）；L2 干预 = 剔除某前提后结论分数的变化量，即本函数
    /// `full − without`；L3 反事实 = `Counterfactual` 记录（`cross_source`
    /// 已有生成器）。活 L2 算子是 `NtAwakenLoop::premise_necessity`
    ///（逐条剔除重验，delta 即本函数；其改用本函数重构待树绿后做，本轮不动它）。
    ///
    /// 读法：`≈0` 搭便车前提；为负说明该前提拖累结论；越大越必要。
    pub fn nt_intervention_effect(full: f64, without_premise: f64) -> f64 {
        (full - without_premise).clamp(-1.0, 1.0)
    }

    /// 矛盾筛查：文本与库内 `Contradiction.antithesis` 的 Jaccard 命中。
    ///
    /// 前向链只含定子句（无否定/析取），完整归结反驳超出口径 —— 此处只做
    /// 筛查层（调用方对派生结论调用本函数，命中即转人工/复核，不自动否决），
    /// 完备归结明确降级（见测试 `test_contradiction_screening_is_advisory_only`）。
    pub fn nt_contradiction_hits(&self, text: &str) -> Vec<&Contradiction> {
        use std::collections::HashSet;
        let qt: HashSet<String> =
            neotrix_types::nt_text_util::recall_tokens(text, true).into_iter().collect();
        if qt.is_empty() {
            return Vec::new();
        }
        self.contradictions
            .iter()
            .filter(|c| {
                let ct: HashSet<String> =
                    neotrix_types::nt_text_util::recall_tokens(&c.antithesis, true)
                        .into_iter()
                        .collect();
                if ct.is_empty() {
                    return false;
                }
                let inter = qt.intersection(&ct).count() as f64;
                let union = (qt.len() + ct.len()) as f64 - inter;
                if union <= 0.0 {
                    return false;
                }
                inter / union >= 0.5
            })
            .collect()
    }

    /// 蒸馏模式召回（E-C1 匹配核，纯函数）：`suggest()` 未来的调用点。
    ///
    /// 只收录 `theory_origin` 以 `distill:` 开头（对话/归档蒸馏，非手工理论）
    /// 且 `confidence ≥ min_conf` 的模式，按与 goal 的 Jaccard 降序
    ///（与 `fuse`/蒸馏去重同口径 `recall_tokens`，不自造分词器），
    /// 同分按 confidence 降序、再按 id 升序（全定序，无 HashMap 序漂移）。
    /// 无交叠（score≤0）直接不收录，防噪声候选稀释 `verify` 新颖度。
    /// 调用方只需 5 行：遍历返回 → 转候选 → provenance 记 `Pattern:<id>`。
    pub fn nt_matching_patterns(
        &self,
        goal: &str,
        min_conf: f64,
        cap: usize,
    ) -> Vec<&CausalPattern> {
        use std::collections::HashSet;
        let gt: HashSet<String> =
            neotrix_types::nt_text_util::recall_tokens(goal, true).into_iter().collect();
        if gt.is_empty() || cap == 0 {
            return Vec::new();
        }
        let mut scored: Vec<(f64, f64, &str, &CausalPattern)> = Vec::new();
        for p in &self.patterns {
            if !p.theory_origin.starts_with("distill:") || p.confidence < min_conf {
                continue;
            }
            let pt: HashSet<String> = p
                .then_consequences
                .iter()
                .flat_map(|s| neotrix_types::nt_text_util::recall_tokens(s, true))
                .collect();
            if pt.is_empty() {
                continue;
            }
            let inter = gt.intersection(&pt).count() as f64;
            let union = (gt.len() + pt.len()) as f64 - inter;
            let score = if union <= 0.0 { 0.0 } else { inter / union };
            if score <= 0.0 {
                continue;
            }
            scored.push((score, p.confidence, p.id.as_str(), p));
        }
        scored.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    b.1.partial_cmp(&a.1)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.2.cmp(b.2))
        });
        scored.into_iter().take(cap).map(|(_, _, _, p)| p).collect()
    }

    /// 按理论查找因果链
    pub fn patterns_by_theory(&self, theory: &str) -> Vec<&CausalPattern> {
        self.patterns.iter().filter(|p| p.theory_origin == theory).collect()
    }

    /// 文字取反（`!P` ↔ `P`；`!!P` 取反得 `!P`，天然处理双重否定）。
    ///
    /// 约定：前导单个 `!` 表否定（熔炼自 RustSAT `Lit` 的取反位思想，
    /// 零依赖、零 unsafe，只取类型设计不取实现）。
    pub fn nt_complement(lit: &str) -> String {
        let t = lit.trim();
        if let Some(rest) = t.strip_prefix('!') {
            rest.to_string()
        } else {
            format!("!{t}")
        }
    }

    /// 单步归结：两子句全部互补对的归结式（去重定序；重言式丢弃）。
    ///
    /// 子句 = 文字集（`Vec<String>`，空串文字忽略）。归结式含互补对
    /// （`y` 与 `!y` 并存）即重言式，对反驳无用，直接丢弃。
    pub fn nt_resolve_clause(a: &[String], b: &[String]) -> Vec<Vec<String>> {
        use std::collections::HashSet;
        let norm = |xs: &[String]| -> Vec<String> {
            let mut v: Vec<String> = xs.iter().map(|s| s.trim().to_string()).collect();
            v.retain(|s| !s.is_empty());
            v.sort();
            v.dedup();
            v
        };
        let na = norm(a);
        let nb = norm(b);
        let set_b: HashSet<&str> = nb.iter().map(|s| s.as_str()).collect();
        let mut out: Vec<Vec<String>> = Vec::new();
        for x in &na {
            let nx = Self::nt_complement(x);
            if !set_b.contains(nx.as_str()) {
                continue;
            }
            let mut r: Vec<String> = na
                .iter()
                .filter(|s| *s != x)
                .chain(nb.iter().filter(|s| *s != &nx))
                .cloned()
                .collect();
            r.sort();
            r.dedup();
            // 重言式筛：归结式内再无互补对才保留。
            let set_r: HashSet<&str> = r.iter().map(|s| s.as_str()).collect();
            if r.iter().any(|s| set_r.contains(Self::nt_complement(s).as_str())) {
                continue;
            }
            if !out.contains(&r) {
                out.push(r);
            }
        }
        out
    }

    /// 归结反驳蕴含判定（命题逻辑完备方向的第一步：CNF + ¬query ⊢ ⊥）。
    ///
    /// 输入子句集 + 查询；内部追加 `¬query` 后做归结饱和。新归结式入议程
    /// （已有则跳过），派生空子句即得证。停机界先声明（NTS-E13），报告写明
    /// 触发界；`Saturated` 且无空子句 = 有限原子空间内饱和，可读作不蕴含，
    /// 撞界（MaxSteps/MaxDerived）= 未知，**不谎报为不蕴含**。
    pub fn nt_resolution_entails(
        clauses: &[Vec<String>],
        query: &str,
        max_steps: usize,
        max_derived: usize,
    ) -> NtResolutionReport {
        use std::collections::{HashSet, VecDeque};
        let norm_clause = |xs: &[String]| -> Vec<String> {
            let mut v: Vec<String> = xs.iter().map(|s| s.trim().to_string()).collect();
            v.retain(|s| !s.is_empty());
            v.sort();
            v.dedup();
            v
        };
        let key = |xs: &[String]| -> String { xs.join("\u{1f}") };
        let mut known: HashSet<String> = HashSet::new();
        let mut agenda: VecDeque<Vec<String>> = VecDeque::new();
        for c in clauses {
            let nc = norm_clause(c);
            if nc.is_empty() {
                continue;
            }
            if known.insert(key(&nc)) {
                agenda.push_back(nc);
            }
        }
        // ¬query 入库（空 query 视为无目标：只做饱和，不判蕴含）。
        let q = query.trim().to_string();
        let has_query = !q.is_empty();
        if has_query {
            let nq = vec![Self::nt_complement(&q)];
            if known.insert(key(&nq)) {
                agenda.push_back(nq);
            }
        }
        let mut derived = 0usize;
        let mut steps = 0usize;
        let mut empty_clause = false;
        let mut processed: Vec<Vec<String>> = Vec::new();
        while let Some(cur) = agenda.pop_front() {
            if steps >= max_steps || derived >= max_derived {
                break;
            }
            steps += 1;
            // cur × 已处理集（自配对由下方自归结块专管，此处不 chain cur 自身）。
            for old in processed.iter() {
                for r in Self::nt_resolve_clause(&cur, old) {
                    if derived >= max_derived {
                        break;
                    }
                    derived += 1;
                    if r.is_empty() {
                        empty_clause = true;
                    }
                    if known.insert(key(&r)) {
                        agenda.push_back(r);
                    }
                    if empty_clause {
                        break;
                    }
                }
                if empty_clause || derived >= max_derived {
                    break;
                }
            }
            // 自归结：cur 与自身（因子化方向，重言式已在单步内丢弃）。
            if !empty_clause {
                for r in Self::nt_resolve_clause(&cur, &cur) {
                    if derived >= max_derived {
                        break;
                    }
                    derived += 1;
                    if r.is_empty() {
                        empty_clause = true;
                    }
                    if known.insert(key(&r)) {
                        agenda.push_back(r);
                    }
                    if empty_clause {
                        break;
                    }
                }
            }
            processed.push(cur);
            if empty_clause {
                break;
            }
        }
        let entailed = has_query && empty_clause;
        let stop = if empty_clause {
            NtChainStop::Entailed
        } else if steps >= max_steps {
            NtChainStop::MaxSteps
        } else if derived >= max_derived {
            NtChainStop::MaxDerived
        } else {
            NtChainStop::Saturated
        };
        NtResolutionReport {
            derived,
            entailed,
            empty_clause,
            steps,
            stop,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pat(id: &str, premises: &[&str], conclusion: &str, conf: f64) -> CausalPattern {
        CausalPattern {
            id: id.to_string(),
            if_conditions: premises.iter().map(|s| s.to_string()).collect(),
            then_consequences: vec![conclusion.to_string()],
            so_implications: Vec::new(),
            theory_origin: "test".to_string(),
            confidence: conf,
        }
    }

    fn fact(text: &str, conf: f64) -> NtInferenceFact {
        NtInferenceFact {
            text: text.to_string(),
            confidence: conf,
        }
    }

    fn kb(patterns: Vec<CausalPattern>) -> CrystalKnowledge {
        let mut k = CrystalKnowledge::new();
        k.patterns.retain(|p| p.id.starts_with("CP-"));
        for p in patterns {
            k.add_pattern(p);
        }
        k
    }

    #[test]
    fn test_modus_ponens_single_hop_entails() {
        let k = kb(vec![pat("R1", &["下雨"], "地面湿", 0.9)]);
        let rep = k.nt_forward_chain(&[fact("下雨", 0.8)], Some("地面湿"), 10, 10);
        assert_eq!(rep.entailed.as_deref(), Some("地面湿"));
        assert_eq!(rep.stop, NtChainStop::Entailed);
        assert_eq!(rep.derived.len(), 1);
        // 置信 = min(0.8) * 0.9 = 0.72
        assert!((rep.derived[0].confidence - 0.72).abs() < 1e-9);
    }

    #[test]
    fn test_two_hop_chain_derives_final() {
        let k = kb(vec![
            pat("R1", &["下雨"], "地面湿", 1.0),
            pat("R2", &["地面湿"], "路滑", 0.9),
        ]);
        let rep = k.nt_forward_chain(&[fact("下雨", 1.0)], Some("路滑"), 10, 10);
        assert_eq!(rep.entailed.as_deref(), Some("路滑"));
        assert_eq!(rep.derived.len(), 2);
        assert_eq!(rep.derived[1].conclusion, "路滑");
    }

    #[test]
    fn test_missing_premise_saturates_not_entailed() {
        let k = kb(vec![pat("R1", &["下雨", "刮风"], "地面湿", 0.9)]);
        let rep = k.nt_forward_chain(&[fact("下雨", 0.8)], Some("地面湿"), 10, 10);
        assert!(rep.entailed.is_none());
        assert_eq!(rep.stop, NtChainStop::Saturated);
        assert!(rep.derived.is_empty());
    }

    #[test]
    fn test_max_derived_bound_fires() {
        let k = kb(vec![
            pat("R1", &["A"], "B", 1.0),
            pat("R2", &["B"], "C", 1.0),
            pat("R3", &["C"], "D", 1.0),
        ]);
        let rep = k.nt_forward_chain(&[fact("A", 1.0)], None, 100, 2);
        assert_eq!(rep.derived.len(), 2);
        assert_eq!(rep.stop, NtChainStop::MaxDerived);
        assert!(rep.entailed.is_none());
    }

    #[test]
    fn test_empty_premise_rule_skipped_no_explosion() {
        let k = kb(vec![pat("R-BAD", &[], "万能结论", 1.0)]);
        let rep = k.nt_forward_chain(&[fact("下雨", 0.8)], None, 10, 10);
        assert!(rep.derived.is_empty());
        assert_eq!(rep.stop, NtChainStop::Saturated);
    }

    #[test]
    fn test_fuse_confidences_noisy_or_bounds() {
        // 独立支撑叠加：0.72 ⊕ 0.8 = 1-(0.28*0.2) = 0.944
        let f = CrystalKnowledge::nt_fuse_confidences(0.72, 0.8);
        assert!((f - 0.944).abs() < 1e-9);
        // 边界：0 不动，1 吸收
        assert!((CrystalKnowledge::nt_fuse_confidences(0.0, 0.6) - 0.6).abs() < 1e-9);
        assert!((CrystalKnowledge::nt_fuse_confidences(1.0, 0.6) - 1.0).abs() < 1e-9);
        // 单调：双源 ≥ 任一单源
        assert!(f >= 0.8 && f >= 0.72);
    }

    #[test]
    fn test_multi_source_same_conclusion_fuses() {
        // 两条独立规则同推"地面湿"：先 0.72，后 0.8 → 融合 0.944，且议程不重复推
        let k = kb(vec![
            pat("R1", &["下雨"], "地面湿", 0.9),
            pat("R2", &["洒水车过"], "地面湿", 0.8),
        ]);
        let rep = k.nt_forward_chain(
            &[fact("下雨", 0.8), fact("洒水车过", 1.0)],
            Some("地面湿"),
            10,
            10,
        );
        assert_eq!(rep.entailed.as_deref(), Some("地面湿"));
        assert_eq!(rep.derived.len(), 2);
        assert!((rep.derived[1].confidence - 0.944).abs() < 1e-9);
    }

    #[test]
    fn test_contradiction_screening_is_advisory_only() {
        // 筛查命中矛盾但不自动否决前向链（完备归结超出口径，如实降级）。
        let mut k = kb(vec![pat("R1", &["下雨"], "地面湿滑", 0.9)]);
        k.add_contradiction(Contradiction {
            id: "CT-1".to_string(),
            thesis: "晴天".to_string(),
            antithesis: "地面湿滑难行".to_string(),
            resolution: "待复核".to_string(),
            category: "practical".to_string(),
        });
        let hits = k.nt_contradiction_hits("地面湿滑难行走");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "CT-1");
        // 无关文本零命中
        assert!(k.nt_contradiction_hits("量子纠缠贝尔不等式").is_empty());
        // 前向链本身不受筛查阻断（筛查是调用方的前置动作）
        let rep = k.nt_forward_chain(&[fact("下雨", 0.8)], Some("地面湿滑"), 10, 10);
        assert_eq!(rep.entailed.as_deref(), Some("地面湿滑"));
    }

    fn clause(lits: &[&str]) -> Vec<String> {
        lits.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_complement_double_negation() {
        assert_eq!(CrystalKnowledge::nt_complement("P"), "!P");
        assert_eq!(CrystalKnowledge::nt_complement("!P"), "P");
        assert_eq!(CrystalKnowledge::nt_complement("!!P"), "!P");
    }

    #[test]
    fn test_resolve_unit_step_derives() {
        // [P] + [¬P ∨ Q] ⊢ [Q]
        let r = CrystalKnowledge::nt_resolve_clause(&clause(&["P"]), &clause(&["!P", "Q"]));
        assert_eq!(r.len(), 1);
        assert_eq!(r[0], vec!["Q".to_string()]);
    }

    #[test]
    fn test_resolve_tautology_discarded() {
        // [P ∨ Q] + [¬P ∨ ¬Q] 的两个归结式都是重言式 → 全丢弃
        let r = CrystalKnowledge::nt_resolve_clause(&clause(&["P", "Q"]), &clause(&["!P", "!Q"]));
        assert!(r.is_empty());
    }

    #[test]
    fn test_resolution_refutation_entails() {
        // {P, ¬P∨Q} |= Q（反驳：+¬Q → [¬P] → []）
        let rep = CrystalKnowledge::nt_resolution_entails(
            &[clause(&["P"]), clause(&["!P", "Q"])],
            "Q",
            20,
            20,
        );
        assert!(rep.entailed);
        assert!(rep.empty_clause);
        assert_eq!(rep.stop, NtChainStop::Entailed);
    }

    #[test]
    fn test_resolution_saturates_without_proof() {
        // {P∨Q} ⊭ R：饱和，无空子句，如实报 Saturated（≠谎报不蕴含的只有撞界情形）
        let rep =
            CrystalKnowledge::nt_resolution_entails(&[clause(&["P", "Q"])], "R", 20, 20);
        assert!(!rep.entailed);
        assert!(!rep.empty_clause);
        assert_eq!(rep.stop, NtChainStop::Saturated);
    }

    #[test]
    fn test_intervention_effect_reads() {
        // 必要前提：剔除后大跌 → 大正效应
        let e = CrystalKnowledge::nt_intervention_effect(0.8, 0.3);
        assert!((e - 0.5).abs() < 1e-9);
        // 搭便车：剔除几乎无影响 → ≈0
        assert!(CrystalKnowledge::nt_intervention_effect(0.8, 0.79).abs() < 0.02);
        // 拖累型前提：剔除反而涨 → 为负
        assert!(CrystalKnowledge::nt_intervention_effect(0.5, 0.7) < 0.0);
    }

    fn dpat(id: &str, origin: &str, then: &str, conf: f64) -> CausalPattern {
        CausalPattern {
            id: id.to_string(),
            if_conditions: vec!["条件".to_string()],
            then_consequences: vec![then.to_string()],
            so_implications: Vec::new(),
            theory_origin: origin.to_string(),
            confidence: conf,
        }
    }

    #[test]
    fn test_matching_patterns_filters_origin_and_conf() {
        let mut k = CrystalKnowledge::new();
        k.patterns.retain(|p| p.id.starts_with("CP-"));
        k.add_pattern(dpat("DP-1", "distill:stub-a", "地面湿滑注意慢行", 0.85));
        k.add_pattern(dpat("DP-2", "distill:stub-b", "地面湿滑注意慢行", 0.5));
        k.add_pattern(dpat("TH-1", "IIT", "地面湿滑注意慢行", 0.95));
        // 只收 distill: 且 ≥0.7 → 仅 DP-1（手工理论/低置信全滤）
        let r = k.nt_matching_patterns("地面湿滑怎么办", 0.7, 10);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].id, "DP-1");
    }

    #[test]
    fn test_matching_patterns_rank_and_cap() {
        let mut k = CrystalKnowledge::new();
        k.patterns.retain(|p| p.id.starts_with("CP-"));
        k.add_pattern(dpat("DP-lo", "distill:a", "地面湿滑", 0.99));
        k.add_pattern(dpat("DP-hi", "distill:b", "地面湿滑难行走路滑", 0.7));
        // DP-hi 交叠更高（分子 5 vs 3，Jaccard 0.625 vs 0.6）→ 排前；cap=1 截断
        let r = k.nt_matching_patterns("地面湿滑难行", 0.7, 1);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].id, "DP-hi");
        let r2 = k.nt_matching_patterns("地面湿滑难行", 0.7, 10);
        assert_eq!(r2.len(), 2);
        assert_eq!(r2[0].id, "DP-hi");
    }

    #[test]
    fn test_matching_patterns_no_overlap_empty_and_deterministic() {
        let mut k = CrystalKnowledge::new();
        k.patterns.retain(|p| p.id.starts_with("CP-"));
        k.add_pattern(dpat("DP-1", "distill:a", "地面湿滑注意慢行", 0.9));
        assert!(k.nt_matching_patterns("量子纠缠贝尔不等式", 0.7, 10).is_empty());
        assert!(k.nt_matching_patterns("", 0.7, 10).is_empty());
        assert!(k.nt_matching_patterns("地面湿滑", 0.7, 0).is_empty());
        // 定序：同输入两次同序
        let a: Vec<String> = k.nt_matching_patterns("地面湿滑", 0.7, 10).iter().map(|p| p.id.clone()).collect();
        let b: Vec<String> = k.nt_matching_patterns("地面湿滑", 0.7, 10).iter().map(|p| p.id.clone()).collect();
        assert_eq!(a, b);
    }

    #[test]
    fn test_resolution_bound_is_honest_unknown() {
        // 界内派生不完即报 MaxDerived，不谎报不蕴含
        let rep = CrystalKnowledge::nt_resolution_entails(
            &[clause(&["P"]), clause(&["!P", "Q"])],
            "Q",
            20,
            1,
        );
        assert_eq!(rep.stop, NtChainStop::MaxDerived);
        assert!(!rep.entailed);
    }
}
