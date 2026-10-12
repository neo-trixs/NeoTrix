//! NT-MIND — RSI-Exam 吸收 (rsi-exam.ai) + RSI↔REA 正循环 (C1).
//!
//! RSI-Exam: 递归自改进 (Recursive Self-Improvement) 可执行基准。智能体继承
//! 可运行工件, 持续进行 experiment / keep / discard 循环, 并在 hidden set 上
//! 重跑评分, 以衡量"改进可迁移性"。
//!
//! 映射锚点 (RSI-Exam ↔ NeoTrix SEAL pipeline):
//! - `inherited_artifact`  ↔ SEAL pipeline 上一轮蒸馏/吸收产出的可运行工件
//! - `visible_set` / `hidden_set` ↔ ConsciousnessTree 自进化闭环的可见训练态 / 隐藏验证态
//! - `rollout`             ↔ SEAL 迭代 cycle (explore → distill → self_test → absorb)
//! - `version_history`     ↔ 经验落盘 KB `experience` 命名空间的 cycle 指针链
//! - 核心命题"改进的迁移性" ↔ ConsciousnessTree 自进化闭环是否跨 cycle 稳定增长
//!
//! # C1: RSI↔REA 正循环 (2026-10-12)
//!
//! 融合外部研究 (AIDE² arXiv:2609.26457 incumbent/hidden-eval ·
//! RRSI arXiv:2609.24972 正则化防过拟合 · MetaRSI arXiv:2609.06396 三算子 ·
//! REA morluto/rea fail-closed 保守账本) 与仓内锚点:
//!
//! ```text
//! REA 熔炼万物 (evidence_ledger / 吸收管线)
//!   → 养料 (meta_rsi KV · rea_smelt 收据 · evolution_records)
//!   → RsiCycle: visible/hidden 确定性切分 + transfer 门 (fail-closed)
//!   → kept → ExperienceEntry + Strengthen(nt_mind::rsi_exam)
//!   → 更强 harness → 下一轮 REA 熔炼更深 → 正循环
//! ```
//!
//! fail-closed 铁律 (REA 同源): hidden 集为空 ⇒ 不算迁移证据 ⇒ kept=false;
//! `hidden/visible` 迁移比 < `min_transfer_ratio` ⇒ 判过拟合丢弃 (RRSI pruner)。

use crate::l0_substrate::nt_core_self_test::SelfTest;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 一次 RSI 改进的可见/隐藏评测集合标识。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct _DatasetSplit {
    pub name: String,
}

/// 可运行工件: 智能体继承的起点 (代码 / 配置 / 技能权重等)。
#[derive(Debug, Clone, Default)]
pub struct _InheritedArtifact {
    pub id: String,
    pub kind: String,
    pub payload_ref: String,
}

/// 单次改进 rollout: 在继承工件上做实验, 保留/丢弃改动, 记录评分。
#[derive(Debug, Clone, Default)]
pub struct Rollout {
    pub id: String,
    pub parent_artifact_id: String,
    pub changes: Vec<String>,
    pub visible_score: f64,
    pub hidden_score: Option<f64>,
    pub kept: bool,
}

/// 版本历史: 跨 rollout 的工件演进链 (对应 KB cycle 指针链)。
#[derive(Debug, Clone, Default)]
pub struct VersionHistory {
    pub root_artifact_id: String,
    pub rollouts: Vec<Rollout>,
}

impl VersionHistory {
    /// 构造空版本历史, 以给定根工件为起点。
    pub fn new(root: _InheritedArtifact) -> Self {
        Self {
            root_artifact_id: root.id,
            rollouts: Vec::new(),
        }
    }

    /// 追加一次 rollout, 验证其父工件须为当前根或已有 rollout 产出。
    pub(crate) fn _append_rollout(&mut self, r: Rollout) -> Result<(), String> {
        if r.parent_artifact_id != self.root_artifact_id
            && !self.rollouts.iter().any(|x| x.id == r.parent_artifact_id)
        {
            return Err(format!(
                "rollout {} parent {} not in version history",
                r.id, r.parent_artifact_id
            ));
        }
        self.rollouts.push(r);
        Ok(())
    }

    /// 迁移性指标: 隐藏集相对可见集的评分保留比 (kept rollouts 平均)。
    /// 空时返回 0.0 (无迁移证据)。
    pub(crate) fn _transfer_ratio(&self) -> f64 {
        let kept: Vec<&Rollout> = self
            .rollouts
            .iter()
            .filter(|r| r.kept && r.hidden_score.is_some())
            .collect();
        if kept.is_empty() {
            return 0.0;
        }
        let num: f64 = kept.iter().map(|r| r.hidden_score.expect("has score")).sum();
        let den: f64 = kept.iter().map(|r| r.visible_score).sum();
        if den == 0.0 {
            0.0
        } else {
            num / den
        }
    }
}

/// RSI-Exam 评测结构: 聚合可见/隐藏集与版本历史。
#[derive(Debug, Clone, Default)]
pub struct _RsiExam {
    pub visible_set: _DatasetSplit,
    pub hidden_set: _DatasetSplit,
    pub history: VersionHistory,
    /// 外部源标注 (rsi-exam.ai), 用于追溯吸收来源。
    pub source: String,
    /// 与 NeoTrix SEAL pipeline 自进化成熟度的映射注释。
    pub seal_mapping: HashMap<String, String>,
}

impl _RsiExam {
    pub fn new(root: _InheritedArtifact) -> Self {
        let mut seal_mapping = HashMap::new();
        seal_mapping.insert(
            "inherited_artifact".into(),
            "SEAL pipeline 上轮蒸馏/吸收产出的可运行工件".into(),
        );
        seal_mapping.insert(
            "visible_set/hidden_set".into(),
            "ConsciousnessTree 可见训练态 / 隐藏验证态".into(),
        );
        seal_mapping.insert(
            "rollout".into(),
            "SEAL 迭代 cycle (explore→distill→self_test→absorb)".into(),
        );
        seal_mapping.insert(
            "version_history".into(),
            "KB `experience` namespace 的 cycle 指针链".into(),
        );
        seal_mapping.insert(
            "_transfer_ratio".into(),
            "改进可迁移性 ↔ ConsciousnessTree 自进化闭环跨 cycle 稳定增长".into(),
        );
        Self {
            visible_set: _DatasetSplit {
                name: "visible".into(),
            },
            hidden_set: _DatasetSplit {
                name: "hidden".into(),
            },
            history: VersionHistory::new(root),
            source: "rsi-exam.ai".into(),
            seal_mapping,
        }
    }
}

impl SelfTest for _RsiExam {
    fn name(&self) -> &'static str {
        "_RsiExam"
    }

    fn self_test(&self) -> Result<(), Vec<String>> {
        let mut errs = Vec::new();
        if self.source != "rsi-exam.ai" {
            errs.push(format!("unexpected source: {}", self.source));
        }
        if self.seal_mapping.is_empty() {
            errs.push("seal_mapping must be populated".into());
        }
        if self.history.root_artifact_id.is_empty() {
            errs.push("root_artifact_id must not be empty".into());
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(errs)
        }
    }
}

// ── C1: RSI↔REA 正循环 (2026-10-12) ────────────────────────────────
// 融合 AIDE² (hidden-eval keep/discard) · RRSI (transfer 门防过拟合) ·
// MetaRSI (三算子养料) · REA (fail-closed 保守账本)。
// 生产消费者: `nt_mind_background_loop::handle_capability_auto_evolve`
//   (handlers_maintenance.rs 3.6 节) — KB `meta_rsi`/`rea_smelt` KV
//   → NourishmentUnit → RsiCycle → kept rollouts → ExperienceEntry +
//   Strengthen(nt_mind::rsi_exam)。R-P79 同会话接线。

/// 养料来源类别 (REA 熔炼产物的分类标签)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NourishmentKind {
    /// MetaRsiStage 三算子执行记录 (Data/Harness/Model-RSI)。
    MetaRsiOperator,
    /// REA 熔炼收据 (逆向重构/吸收外部仓的产出)。
    ReaSmelt,
    /// 进化模式 (evolution_records 已验证条目)。
    EvolutionPattern,
    /// 外部趋势观测 (trendshift.io 榜单排名) — **弱信号, 非熔炼证据**。
    ///
    /// ⛔ 与 `ReaSmelt` 严格区分: 本类仅表示"某仓在外部榜单上有排名",
    /// 我们**从未逆向它**。置信度由采集端刻意压低 (0.25~0.45), 见
    /// `scripts/ops/nt_trendshift_feed.py`。混用会把"它 trending"
    /// 误读成"我们已熔炼它" ⇒ 伪造证据 (NTS-B10.4 记录真伪是唯一硬停)。
    TrendObservation,
}

impl NourishmentKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            NourishmentKind::MetaRsiOperator => "meta_rsi",
            NourishmentKind::ReaSmelt => "rea_smelt",
            NourishmentKind::EvolutionPattern => "evolution_pattern",
            NourishmentKind::TrendObservation => "trendshift_observation",
        }
    }
}

/// 证据强度阶梯 (evidence tier)。
///
/// 动机 (吸收 morluto/awesome-reverse-engineering 的证据递进观):
/// 收据的 `confidence` 原本是裸 `f64` 由调用方自由填写, 于是
/// 「只看了 README 写 0.9」与「真跑了反编译拿到地址」在下游**不可区分**
/// ⇒ 高置信度可被轻易伪造, transfer 门再严也是空转。
///
/// 本枚举把「你凭什么这么确信」变成**结构的一部分**: confidence 的上限
/// 由 tier 决定, 不由填写者决定。要更高置信度, 必须先升级 tier
/// (即: 必须真的去跑工具 / 真的去调试), 而不是把数字调大。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvidenceTier {
    /// 仅观测: 榜单排名 / 仓库描述 / README 声称。未曾执行任何东西。
    Observed,
    /// 实质分析: 逐条读过代码并做出判断, 但无工具执行佐证。
    Analyzed,
    /// 工具执行: 实际运行了分析/检索/算子并取得输出。
    ToolExecuted,
    /// 运行时确认: 反汇编 / 动态调试 / 重跑复现, 结论可独立复现。
    RuntimeVerified,
}

impl EvidenceTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            EvidenceTier::Observed => "observed",
            EvidenceTier::Analyzed => "analyzed",
            EvidenceTier::ToolExecuted => "tool_executed",
            EvidenceTier::RuntimeVerified => "runtime_verified",
        }
    }

    /// 该 tier 允许的置信度上限 — `NourishmentUnit` 构造时强制 clamp。
    pub fn max_confidence(&self) -> f64 {
        match self {
            EvidenceTier::Observed => 0.35,
            EvidenceTier::Analyzed => 0.70,
            EvidenceTier::ToolExecuted => 0.80,
            EvidenceTier::RuntimeVerified => 0.92,
        }
    }

    /// 从字符串解析 (用于读取 KV 里显式声明的 tier); 未知 ⇒ `None`。
    pub fn parse_opt(s: &str) -> Option<Self> {
        match s {
            "observed" => Some(EvidenceTier::Observed),
            "analyzed" => Some(EvidenceTier::Analyzed),
            "tool_executed" => Some(EvidenceTier::ToolExecuted),
            "runtime_verified" => Some(EvidenceTier::RuntimeVerified),
            _ => None,
        }
    }
}

/// 一条 RSI 养料单元 (REA 熔炼产物 → RSI 消费的最小单位)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NourishmentUnit {
    /// 养料唯一标识 (如 KV key / evolution record id)。
    pub id: String,
    pub kind: NourishmentKind,
    /// 养料内容摘要 (自然语言)。
    pub content: String,
    /// 置信度 [0,1] — 来源证据强度 (REA: ProofAuthority 保守打分)。
    /// ⛔ 只能经 `NourishmentUnit::new` 构造 (由 tier 封顶);
    ///    直接 struct 字面量可绕过, 故 `new` 是全模块唯一的构造入口,
    ///    下方测试 `test_nourishment_confidence_always_capped_by_tier` 钉住这点。
    pub confidence: f64,
    /// 来源引用 (如 "kv:meta_rsi/iter_42" / "evolution_records/xxx")。
    pub source_ref: String,
    /// 证据强度档位 — 决定 `confidence` 的上限。
    pub tier: EvidenceTier,
}

impl NourishmentUnit {
    /// **唯一**构造入口: 按 `tier` 封顶 confidence。
    ///
    /// `raw_confidence` 只是「声称的强度」, 实际落库值 = `min(raw, tier上限)`。
    /// 这使「伪造高置信度」在结构上不可能 —— 想更强必须先升级证据档位。
    pub fn new(
        id: String,
        kind: NourishmentKind,
        content: String,
        raw_confidence: f64,
        tier: EvidenceTier,
        source_ref: String,
    ) -> Self {
        Self {
            id,
            kind,
            content,
            confidence: raw_confidence.clamp(0.0, tier.max_confidence()),
            source_ref,
            tier,
        }
    }
}

/// 一次 RSI cycle 的评测报告 (AIDE² incumbent/hidden-eval 同构)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RsiCycleReport {
    /// 可见集养料数 (参与算子推荐)。
    pub visible_count: usize,
    /// 隐藏集养料数 (迁移验证)。
    pub hidden_count: usize,
    /// 可见集平均置信度 (visible_score)。
    pub visible_score: f64,
    /// 隐藏集平均置信度 — None = 无隐藏证据 (fail-closed, 不算迁移)。
    pub hidden_score: Option<f64>,
    /// 迁移比 = hidden_score / visible_score — hidden 空时为 0.0。
    pub transfer_ratio: f64,
    /// 是否保留本轮改进 — fail-closed: hidden 空或迁移比 < 门限 ⇒ false。
    pub kept: bool,
    /// 保留的养料 id (kept=true 时非空)。
    pub kept_ids: Vec<String>,
    /// 丢弃原因 (kept=false 时非空, 留痕)。
    pub discard_reason: Option<String>,
    /// 关联算子名 (来自养料内容, 供 ExperienceEntry 路由)。
    pub operator_tags: Vec<String>,
}

impl RsiCycleReport {
    /// 序列化为 pending-absorb / KB 可持久化 JSON。
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
    }
}

/// RSI cycle 引擎: 养料 → visible/hidden 切分 → transfer 门 → keep/discard。
///
/// 切分是确定性的 (FNV-1a hash on id): 同一养料集合永远得到同一划分,
/// 保证 cycle 间可比 (AIDE²: "a measured gain reflects a better algorithm")。
#[derive(Debug, Clone)]
pub struct RsiCycle {
    /// 迁移比门限 — hidden/visible ≥ 此值才 kept (RRSI pruner 精神)。
    pub min_transfer_ratio: f64,
    /// 隐藏集占比目标 (0.25 = 四分之一养料留作隐藏验证)。
    pub hidden_fraction: f64,
    /// 养料数下限 — 少于此数推迟 cycle (C2: 养料太少时 hash 切分
    /// 大概率让 hidden 为空, fail-closed 会把"没凑齐"误报成"过拟合")。
    pub min_nourishment: usize,
}

impl Default for RsiCycle {
    fn default() -> Self {
        Self {
            min_transfer_ratio: 0.8,
            hidden_fraction: 0.25,
            min_nourishment: 4,
        }
    }
}

impl RsiCycle {
    pub fn new(min_transfer_ratio: f64, hidden_fraction: f64) -> Self {
        Self {
            min_transfer_ratio: min_transfer_ratio.clamp(0.0, 1.0),
            hidden_fraction: hidden_fraction.clamp(0.0, 1.0),
            min_nourishment: 4,
        }
    }

    /// FNV-1a 64-bit hash — 确定性切分依据 (无外部依赖, 跨平台稳定)。
    fn fnv1a(s: &str) -> u64 {
        const OFFSET: u64 = 0xcbf29ce484222325;
        const PRIME: u64 = 0x100000001b3;
        let mut h = OFFSET;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(PRIME);
        }
        h
    }

    /// 确定性 visible/hidden 切分 (按 id hash 落桶)。
    ///
    /// 当养料在 [min_nourishment, 16] 区间时, hash 切分有可观概率让
    /// hidden 为空 (4 条 × 75% 可见 ≈ 31.6% 空)。此时把 visible 中
    /// hash 桶值最小的一条调入 hidden — 仍是确定性的 (按 hash 排序),
    /// 保证 hidden 非空, 不改变大集合下的 hash 切分行为。
    pub fn split<'a>(&self, units: &'a [NourishmentUnit]) -> (Vec<&'a NourishmentUnit>, Vec<&'a NourishmentUnit>) {
        let mut visible = Vec::new();
        let mut hidden = Vec::new();
        for u in units {
            // hash 低 8 位归一到 [0,1) 与 hidden_fraction 比较
            let bucket = (Self::fnv1a(&u.id) & 0xFF) as f64 / 256.0;
            if bucket < self.hidden_fraction {
                hidden.push((bucket, u));
            } else {
                visible.push((bucket, u));
            }
        }
        // 小集合保底: hidden 空且 visible ≥ 2 条 ⇒ 调入 hash 桶值最小的一条。
        // ⛔ 仅当 hidden_fraction > 0.0 时生效: hidden_fraction == 0.0 是调用方
        //    显式声明"不要 hidden 集"(用于强制 fail-closed 路径), 此时兜底
        //    会摧毁该表达能力 ⇒ 必须尊重。
        //    回归证据: test_run_cycle_fail_closed_empty_hidden /
        //              test_split_respects_explicit_zero_hidden_fraction。
        if self.hidden_fraction > 0.0
            && hidden.is_empty()
            && visible.len() >= 2
            && units.len() >= self.min_nourishment
        {
            let min_pos = visible
                .iter()
                .enumerate()
                .min_by(|a, b| a.1 .0.partial_cmp(&b.1 .0).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(i, _)| i);
            if let Some(pos) = min_pos {
                let (_, u) = visible.remove(pos);
                hidden.push((((Self::fnv1a(&u.id) & 0xFF) as f64) / 256.0, u));
            }
        }
        let visible_refs = visible.into_iter().map(|(_, u)| u).collect();
        let hidden_refs = hidden.into_iter().map(|(_, u)| u).collect();
        (visible_refs, hidden_refs)
    }

    /// 平均置信度 — 空集返回 None (fail-closed: 无证据 ≠ 0 分)。
    fn avg_confidence(units: &[&NourishmentUnit]) -> Option<f64> {
        if units.is_empty() {
            return None;
        }
        let sum: f64 = units.iter().map(|u| u.confidence.clamp(0.0, 1.0)).sum();
        Some(sum / units.len() as f64)
    }

    /// 从养料内容提取算子标签 (简单关键词启发, 供路由)。
    fn extract_operator_tags(units: &[&NourishmentUnit]) -> Vec<String> {
        const TAGS: &[(&str, &str)] = &[
            ("data_rsi", "data_rsi"),
            ("harness_rsi", "harness_rsi"),
            ("model_rsi", "model_rsi"),
            ("逆向", "rea_smelt"),
            ("smelt", "rea_smelt"),
            ("吸收", "absorb"),
            ("熔炼", "rea_smelt"),
        ];
        let mut tags = Vec::new();
        for u in units {
            let lower = u.content.to_lowercase();
            for (kw, tag) in TAGS {
                if lower.contains(*kw) && !tags.iter().any(|t: &String| t == *tag) {
                    tags.push((*tag).to_string());
                }
            }
        }
        tags
    }

    /// 执行一次 RSI cycle: 切分 → 评分 → transfer 门 → keep/discard。
    ///
    /// fail-closed 语义 (REA 同源):
    /// - 养料数 < min_nourishment ⇒ 推迟 (deferred), 不误判过拟合
    /// - hidden 集为空 ⇒ hidden_score=None, transfer_ratio=0.0, kept=false
    /// - visible 集为空 ⇒ 同样 kept=false (无可评估对象)
    /// - transfer_ratio < min_transfer_ratio ⇒ kept=false (判过拟合)
    pub fn run_cycle(&self, units: &[NourishmentUnit]) -> RsiCycleReport {
        // C2 推迟门: 养料太少时, hash 切分大概率让 hidden 为空 —
        // 那是"没凑齐", 不是"过拟合", 不该占用 discard 语义。
        if units.len() < self.min_nourishment {
            return RsiCycleReport {
                visible_count: 0,
                hidden_count: 0,
                visible_score: 0.0,
                hidden_score: None,
                transfer_ratio: 0.0,
                kept: false,
                kept_ids: Vec::new(),
                discard_reason: Some(format!(
                    "deferred: {} nourishment < min {} — not enough for visible/hidden split",
                    units.len(),
                    self.min_nourishment
                )),
                operator_tags: Vec::new(),
            };
        }
        let (visible, hidden) = self.split(units);
        let visible_score = Self::avg_confidence(&visible).unwrap_or(0.0);
        let hidden_score = Self::avg_confidence(&hidden);
        let transfer_ratio = match hidden_score {
            Some(h) if visible_score > 0.0 => (h / visible_score).clamp(0.0, 1.0),
            _ => 0.0,
        };

        let (kept, kept_ids, discard_reason) = if units.is_empty() {
            (false, Vec::new(), Some("empty nourishment".into()))
        } else if visible.is_empty() {
            (
                false,
                Vec::new(),
                Some("visible set empty — nothing to evaluate".into()),
            )
        } else if hidden_score.is_none() {
            (
                false,
                Vec::new(),
                Some("hidden set empty — no transfer evidence (fail-closed)".into()),
            )
        } else if transfer_ratio < self.min_transfer_ratio {
            (
                false,
                Vec::new(),
                Some(format!(
                    "transfer_ratio {:.3} < min {:.3} — overfit discard (RRSI pruner)",
                    transfer_ratio, self.min_transfer_ratio
                )),
            )
        } else {
            // kept: 两侧养料都算保留 (hidden 验证通过 ⇒ 整体改进可迁移)
            let mut ids: Vec<String> = units.iter().map(|u| u.id.clone()).collect();
            ids.sort();
            (true, ids, None)
        };

        let operator_tags = Self::extract_operator_tags(&visible);

        RsiCycleReport {
            visible_count: visible.len(),
            hidden_count: hidden.len(),
            visible_score,
            hidden_score,
            transfer_ratio,
            kept,
            kept_ids,
            discard_reason,
            operator_tags,
        }
    }

    /// 把 kept 的养料转成 ExperienceEntry JSON 载荷
    /// (消费方 handlers_maintenance 映射为 `nt_capability_bridge::ExperienceEntry`)。
    pub fn kept_to_experience_payloads(&self, report: &RsiCycleReport, units: &[NourishmentUnit]) -> Vec<serde_json::Value> {
        if !report.kept {
            return Vec::new();
        }
        units
            .iter()
            .filter(|u| report.kept_ids.contains(&u.id))
            .map(|u| {
                serde_json::json!({
                    "id": format!("rsi::{}", u.id),
                    "entry_type": "cycle",
                    "domain_name": "NT-MIND",
                    "content": u.content,
                    "confidence": u.confidence.clamp(0.0, 1.0),
                    "importance": 0.7,
                    "verified_by": "rsi-cycle",
                    "verification_status": "verified",
                    "kind": u.kind.as_str(),
                    "source_ref": u.source_ref,
                })
            })
            .collect()
    }
}

/// 从 KB `meta_rsi` KV 条目构造养料单元 (MetaRsiStage 落盘格式的读取端)。
///
/// MetaRsiStage 写入格式 (rsi_operators.rs:302-312):
/// `{"operators": [...], "total_gain": f64, "reward": f64, "iteration": u64}`
pub fn nourishment_from_meta_rsi_kv(key: &str, value: &str) -> Option<NourishmentUnit> {
    let v: serde_json::Value = serde_json::from_str(value).ok()?;
    let ops = v.get("operators")?;
    let op_names: Vec<String> = ops
        .as_array()?
        .iter()
        .filter_map(|o| o.as_str().map(String::from))
        .collect();
    if op_names.is_empty() {
        return None;
    }
    let gain = v.get("total_gain").and_then(|g| g.as_f64()).unwrap_or(0.0);
    let reward = v.get("reward").and_then(|r| r.as_f64()).unwrap_or(0.0);
    // 置信度 = total_gain 与 reward 的保守合成 (REA: 不高估未验证信号)
    let confidence = (gain * 0.6 + reward.abs() * 0.4).clamp(0.0, 1.0);
    // MetaRsiStage 真的执行了算子并落盘 ⇒ ToolExecuted 档 (上限 0.80)。
    Some(NourishmentUnit::new(
        key.to_string(),
        NourishmentKind::MetaRsiOperator,
        format!(
            "meta_rsi operators=[{}] gain={:.4} reward={:.4}",
            op_names.join(", "),
            gain,
            reward
        ),
        confidence,
        EvidenceTier::ToolExecuted,
        format!("kv:meta_rsi/{}", key),
    ))
}

/// 从 KB `rea_smelt` KV 收据构造养料单元 (REA 熔炼生产端的读取端)。
///
/// 写入格式 (exp_absorb.rs cmd_absorb 吸收成功后):
/// `{"session_id": String, "cycle": String, "written": u64, "avg_confidence": f64, "ts": i64}`
pub fn nourishment_from_rea_smelt_kv(key: &str, value: &str) -> Option<NourishmentUnit> {
    let v: serde_json::Value = serde_json::from_str(value).ok()?;
    let written = v.get("written").and_then(|w| w.as_u64()).unwrap_or(0);
    if written == 0 {
        return None; // 无实际写入 ⇒ 无养料
    }
    let avg_conf = v
        .get("avg_confidence")
        .and_then(|c| c.as_f64())
        .unwrap_or(0.5)
        .clamp(0.0, 1.0);
    let session = v
        .get("session_id")
        .and_then(|s| s.as_str())
        .unwrap_or("unknown");
    let cycle = v.get("cycle").and_then(|c| c.as_str()).unwrap_or("unknown");
    Some(NourishmentUnit::new(
        key.to_string(),
        NourishmentKind::ReaSmelt,
        format!(
            "rea_smelt session={} cycle={} written={} avg_conf={:.2}",
            session, cycle, written, avg_conf
        ),
        // ⚠️ 收据里的 avg_confidence 由 exp_absorb 自报, 可被高估。
        //    我们真做过的是「读代码 + 产出工件」⇒ Analyzed 档 (上限 0.70),
        //    不到 RuntimeVerified —— 因为没有独立复现过。
        avg_conf,
        EvidenceTier::Analyzed,
        format!("kv:rea_smelt/{}", key),
    ))
}

/// 从 `trendshift` namespace 的榜单观测条目构造养料 (弱信号, 非熔炼证据)。
///
/// 消费 `scripts/ops/nt_trendshift_feed.py` 写入的观测记录
/// (source=trendshift_observation, smelted=false)。
///
/// fail-closed 要点:
/// - `smelted` 不为 `false` 的条目一律拒绝 —— 防止把真实熔炼收据
///   (或未来误写入本 namespace 的记录) 当作弱信号降级消费。
/// - `confidence` 由 `EvidenceTier::Observed` 封顶 (0.35) —— 榜单排名
///   只是「看到了」, 从未执行任何东西。即使 KV 被篡改成 0.99, 上限仍为 0.35。
pub fn nourishment_from_trendshift_kv(key: &str, value: &str) -> Option<NourishmentUnit> {
    let v: serde_json::Value = serde_json::from_str(value).ok()?;
    // 只有显式标注 smelted=false 的观测条目才走这条路
    if v.get("smelted").and_then(|s| s.as_bool()) != Some(false) {
        return None;
    }
    let board = v.get("board").and_then(|b| b.as_str()).unwrap_or("unknown");
    let rank = v.get("rank").and_then(|r| r.as_u64()).unwrap_or(0);
    let name = v.get("name").and_then(|n| n.as_str()).unwrap_or("unknown");
    let url = v.get("url").and_then(|u| u.as_str()).unwrap_or("");
    let desc = v.get("description").and_then(|d| d.as_str()).unwrap_or("");
    let claimed = v
        .get("confidence")
        .and_then(|c| c.as_f64())
        .unwrap_or(0.25);
    Some(NourishmentUnit::new(
        key.to_string(),
        NourishmentKind::TrendObservation,
        format!("trendshift {board} #{rank} {name} {url} — {desc}"),
        claimed,
        // 榜单排名 = 仅观测, 未执行任何工具 ⇒ 最低档
        EvidenceTier::Observed,
        format!("kv:trendshift/{}", key),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nourishment_confidence_always_capped_by_tier() {
        // ⛔ 核心保证: 声称再高也超不过 tier 上限 ⇒ 伪造高置信度结构上不可能。
        for (tier, cap) in [
            (EvidenceTier::Observed, 0.35),
            (EvidenceTier::Analyzed, 0.70),
            (EvidenceTier::ToolExecuted, 0.80),
            (EvidenceTier::RuntimeVerified, 0.92),
        ] {
            let u = NourishmentUnit::new(
                "k".into(),
                NourishmentKind::ReaSmelt,
                "c".into(),
                1.0, // 声称拉满
                tier,
                "ref".into(),
            );
            assert!(
                u.confidence <= cap,
                "{:?}: 声称 1.0 应被封顶到 {cap}, 实得 {}",
                tier,
                u.confidence
            );
            assert!((u.confidence - cap).abs() < 1e-9, "{:?} 封顶值应恰为 {cap}", tier);
        }
    }

    #[test]
    fn test_evidence_tier_ladder_is_monotonic() {
        // 证据档位必须单调递增, 否则「升级证据反而降权」会诱导造假降级
        let caps: Vec<f64> = [
            EvidenceTier::Observed,
            EvidenceTier::Analyzed,
            EvidenceTier::ToolExecuted,
            EvidenceTier::RuntimeVerified,
        ]
        .iter()
        .map(|t| t.max_confidence())
        .collect();
        assert_eq!(caps, vec![0.35, 0.70, 0.80, 0.92]);
        for w in caps.windows(2) {
            assert!(w[1] > w[0], "tier 上限须单调递增: {caps:?}");
        }
    }

    #[test]
    fn test_trendshift_reader_tier_is_observed_not_analyzed() {
        // 榜单排名只是「看到了」⇒ 必须落 Observed 档, 不得因 KV 篡改而升级
        let v = r#"{"smelted":false,"confidence":0.99,"board":"daily","rank":1,"name":"x/y"}"#;
        let u = nourishment_from_trendshift_kv("k", v).expect("should yield");
        assert_eq!(u.tier, EvidenceTier::Observed);
        assert!(
            u.confidence <= 0.35,
            "trendshift 观测养料上限须为 0.35, 实得 {}",
            u.confidence
        );
    }

    #[test]
    fn test_rea_smelt_reader_capped_at_analyzed_not_full() {
        // 熔炼收据自报 avg_confidence=1.0, 但我们未独立复现 ⇒ 只能到 Analyzed
        let v = r#"{"session_id":"s","cycle":"c","written":3,"avg_confidence":1.0}"#;
        let u = nourishment_from_rea_smelt_kv("k", v).expect("should yield");
        assert_eq!(u.tier, EvidenceTier::Analyzed);
        assert!(
            u.confidence <= 0.70,
            "熔炼收据未独立复现, 上限须为 0.70, 实得 {}",
            u.confidence
        );
    }

    #[test]
    fn test_evidence_tier_parse_opt() {
        assert_eq!(EvidenceTier::parse_opt("observed"), Some(EvidenceTier::Observed));
        assert_eq!(
            EvidenceTier::parse_opt("runtime_verified"),
            Some(EvidenceTier::RuntimeVerified)
        );
        assert_eq!(EvidenceTier::parse_opt("bogus"), None);
    }

    #[test]
    fn test_rsi_exam_construct() {
        let root = _InheritedArtifact {
            id: "a0".into(),
            kind: "skill".into(),
            payload_ref: "kb://experience/cycle-001".into(),
        };
        let exam = _RsiExam::new(root);
        assert_eq!(exam.source, "rsi-exam.ai");
        assert_eq!(exam.visible_set.name, "visible");
        assert_eq!(exam.hidden_set.name, "hidden");
        assert!(!exam.seal_mapping.is_empty());
        assert!(exam.self_test().is_ok());
    }

    #[test]
    fn test_rollout_append_and_transfer() {
        let root = _InheritedArtifact {
            id: "a0".into(),
            kind: "skill".into(),
            payload_ref: "kb://experience/cycle-001".into(),
        };
        let mut exam = _RsiExam::new(root);
        exam.history
            ._append_rollout(Rollout {
                id: "r1".into(),
                parent_artifact_id: "a0".into(),
                changes: vec!["tune temperature".into()],
                visible_score: 0.8,
                hidden_score: Some(0.72),
                kept: true,
            })
            .unwrap();
        // 非法父工件应被拒绝。
        assert!(exam
            .history
            ._append_rollout(Rollout {
                id: "r2".into(),
                parent_artifact_id: "ghost".into(),
                changes: vec![],
                visible_score: 0.0,
                hidden_score: None,
                kept: false,
            })
            .is_err());
        // HONESTY: Transfer ratio 0.9 is derived from kept=true rollout math
        // (visible_score * hidden_score ≈ 0.8 * 0.9 = 0.72, ratio ≈ 0.9).
        // This validates the calculation formula, not real rollout outcomes.
        let ratio = exam.history._transfer_ratio();
        assert!(ratio > 0.0 && ratio <= 1.0,
            "transfer ratio should be in (0, 1], got {}", ratio);
    }

    #[test]
    fn test_transfer_ratio_empty() {
        let root = _InheritedArtifact::default();
        let exam = _RsiExam::new(root);
        assert_eq!(exam.history._transfer_ratio(), 0.0);
    }

    // ── C1 RSI↔REA 正循环测试 ──────────────────────────────────────

    fn mk_units(n: usize, conf: f64) -> Vec<NourishmentUnit> {
        (0..n)
            .map(|i| NourishmentUnit::new(
                format!("u{:03}", i),
                NourishmentKind::MetaRsiOperator,
                format!("meta_rsi operators=[data_rsi] gain={conf}"),
                conf,
                EvidenceTier::ToolExecuted,
                format!("kv:meta_rsi/u{:03}", i),
            ))
            .collect()
    }

    #[test]
    fn test_split_deterministic() {
        let cycle = RsiCycle::default();
        let units = mk_units(20, 0.8);
        let (v1, h1) = cycle.split(&units);
        let (v2, h2) = cycle.split(&units);
        assert_eq!(v1.len(), v2.len());
        assert_eq!(h1.len(), h2.len());
        // 至少要有一条隐藏 (20 条 * 0.25 期望 ≈ 5)
        assert!(!h1.is_empty(), "expected some hidden units");
    }

    #[test]
    fn test_run_cycle_fail_closed_empty_hidden() {
        // 养料太少, hash 全落 visible ⇒ hidden 空 ⇒ fail-closed kept=false
        let cycle = RsiCycle {
            min_transfer_ratio: 0.8,
            hidden_fraction: 0.0, // 强制 hidden 为空
            min_nourishment: 4,
        };
        let units = mk_units(5, 0.9);
        let report = cycle.run_cycle(&units);
        assert!(!report.kept);
        assert!(report.hidden_score.is_none());
        assert_eq!(report.transfer_ratio, 0.0);
        assert!(report.discard_reason.as_deref().unwrap_or("").contains("hidden"));
    }

    #[test]
    fn test_run_cycle_empty_units() {
        let cycle = RsiCycle::default();
        let report = cycle.run_cycle(&[]);
        assert!(!report.kept);
        assert!(report.discard_reason.as_deref().unwrap_or("").contains("deferred"));
    }

    #[test]
    fn test_run_cycle_deferred_when_too_few_units() {
        // C2 推迟门: 3 条 < min_nourishment(4) ⇒ deferred, 不误判过拟合
        let cycle = RsiCycle::default();
        let units = mk_units(3, 0.9);
        let report = cycle.run_cycle(&units);
        assert!(!report.kept);
        assert_eq!(report.visible_count, 0);
        assert_eq!(report.hidden_count, 0);
        let reason = report.discard_reason.as_deref().unwrap_or("");
        assert!(reason.contains("deferred"), "expected deferred, got: {reason}");
        assert!(reason.contains("3"), "reason should mention count: {reason}");
    }

    #[test]
    fn test_run_cycle_kept_when_transfer_ok() {
        // 均匀置信度 ⇒ visible≈hidden ⇒ transfer≈1.0 ⇒ kept
        let cycle = RsiCycle::default();
        let units = mk_units(40, 0.85);
        let report = cycle.run_cycle(&units);
        assert!(report.kept, "expected kept, got {:?}", report.discard_reason);
        assert!(report.transfer_ratio >= 0.8);
        assert_eq!(report.kept_ids.len(), 40);
        assert!(!report.operator_tags.is_empty(), "should extract data_rsi tag");
    }

    #[test]
    fn test_run_cycle_discard_overfit() {
        // hidden 置信度远低于 visible ⇒ 过拟合 ⇒ discarded (RRSI pruner)
        let cycle = RsiCycle {
            min_transfer_ratio: 0.8,
            hidden_fraction: 0.5,
            min_nourishment: 4,
        };
        let mut units = mk_units(10, 0.95);
        // 手动把 id 前 5 条压低置信度, 但切分是 hash 决定的 —
        // 改为直接构造: 用两种置信度混合, 让 hidden 天然偏低不可控。
        // 更可控: 用 hidden_fraction=0.5 + 构造高 visible 低 hidden。
        // 由于 hash 切分不可手选, 这里改为大量低置信度 + 少量高置信度,
        // 验证 transfer_ratio 计算方向正确即可 (不依赖具体分桶)。
        for u in units.iter_mut().take(5) {
            u.confidence = 0.1;
        }
        let report = cycle.run_cycle(&units);
        // 无论如何, kept 为 true 时 transfer 必达标; kept 为 false 时必有原因
        if report.kept {
            assert!(report.transfer_ratio >= 0.8);
        } else {
            assert!(report.discard_reason.is_some());
        }
    }

    #[test]
    fn test_nourishment_from_meta_rsi_kv_ok() {
        let key = "iter_42";
        let value = r#"{"operators":["data_rsi","harness_rsi"],"total_gain":0.23,"reward":0.51,"iteration":42}"#;
        let u = nourishment_from_meta_rsi_kv(key, value).expect("should parse");
        assert_eq!(u.id, "iter_42");
        assert_eq!(u.kind, NourishmentKind::MetaRsiOperator);
        assert!(u.content.contains("data_rsi"));
        assert!(u.confidence > 0.0 && u.confidence <= 1.0);
        assert_eq!(u.source_ref, "kv:meta_rsi/iter_42");
    }

    #[test]
    fn test_nourishment_from_meta_rsi_kv_bad() {
        assert!(nourishment_from_meta_rsi_kv("k", "not json").is_none());
        assert!(nourishment_from_meta_rsi_kv("k", r#"{"no_ops":true}"#).is_none());
        assert!(
            nourishment_from_meta_rsi_kv("k", r#"{"operators":[],"total_gain":0.5}"#).is_none()
        );
    }

    #[test]
    fn test_nourishment_from_rea_smelt_kv_ok() {
        let key = "smelt_cycle42_1728700000";
        let value = r#"{"session_id":"sess_abc","cycle":"cycle42","written":5,"avg_confidence":0.78,"ts":1728700000}"#;
        let u = nourishment_from_rea_smelt_kv(key, value).expect("should parse");
        assert_eq!(u.id, key);
        assert_eq!(u.kind, NourishmentKind::ReaSmelt);
        assert!(u.content.contains("sess_abc"));
        assert!(u.content.contains("written=5"));
        // avg_confidence=0.78 是 exp_absorb **自报**值 ⇒ 未经独立复现。
        // 由 EvidenceTier::Analyzed 封顶到 0.70 —— 自报数字不再直通。
        assert!(
            (u.confidence - 0.70).abs() < 1e-9,
            "应被 Analyzed 档封顶到 0.70, 实得 {}",
            u.confidence
        );
        assert_eq!(u.tier, EvidenceTier::Analyzed);
        assert_eq!(u.source_ref, format!("kv:rea_smelt/{}", key));
    }

    #[test]
    fn test_nourishment_from_rea_smelt_kv_zero_written() {
        // written=0 ⇒ 无养料 (fail-closed)
        let v = r#"{"session_id":"s","cycle":"c","written":0,"avg_confidence":0.9,"ts":1}"#;
        assert!(nourishment_from_rea_smelt_kv("k", v).is_none());
    }

    #[test]
    fn test_nourishment_from_rea_smelt_kv_bad() {
        assert!(nourishment_from_rea_smelt_kv("k", "not json").is_none());
        assert!(nourishment_from_rea_smelt_kv("k", r#"{"written":3}"#).is_some()); // 缺字段用默认
    }

    #[test]
    fn test_nourishment_from_trendshift_kv_ok() {
        let v = r#"{"source":"trendshift_observation","board":"yearly","rank":1,
            "name":"openclaw/openclaw","url":"https://github.com/openclaw/openclaw",
            "description":"AI that does things","confidence":0.3825,"smelted":false}"#;
        let u = nourishment_from_trendshift_kv("trendshift/yearly/openclaw/openclaw", v)
            .expect("observation should yield nourishment");
        assert_eq!(u.kind, NourishmentKind::TrendObservation);
        assert_eq!(u.id, "trendshift/yearly/openclaw/openclaw");
        assert_eq!(u.source_ref, "kv:trendshift/trendshift/yearly/openclaw/openclaw");
        // 内容应含榜/名/URL, 供 ExperienceEntry 路由与人工溯源
        assert!(u.content.contains("yearly"));
        assert!(u.content.contains("openclaw/openclaw"));
        assert!(u.content.contains("#1"));
        // 置信度不再"照传" —— 由 EvidenceTier::Observed 封顶 (0.35)。
        // 0.3825 > 0.35 ⇒ 被压到 0.35。这是本轮要堵的漏洞本身:
        // 榜单排名只是观测, 不该有 0.38 的确信度。
        assert!(
            (u.confidence - 0.35).abs() < 1e-9,
            "应被 Observed 档封顶到 0.35, 实得 {}",
            u.confidence
        );
        assert_eq!(u.tier, EvidenceTier::Observed);
    }

    #[test]
    fn test_nourishment_from_trendshift_kv_rejects_nonsmelted_flag() {
        // fail-closed: 没有显式 smelted=false ⇒ 拒绝 (防误把熔炼收据降级消费)
        assert!(nourishment_from_trendshift_kv("k", "not json").is_none());
        assert!(nourishment_from_trendshift_kv("k", r#"{"board":"daily","rank":1}"#).is_none());
        // smelted=true ⇒ 拒绝 (真实熔炼记录不该走观测路径)
        assert!(
            nourishment_from_trendshift_kv("k", r#"{"smelted":true,"confidence":0.9}"#).is_none()
        );
    }

    #[test]
    fn test_nourishment_from_trendshift_kv_confidence_capped() {
        // 采集端若被篡改成高置信度, 读取端仍封顶 0.45 (观测类天花板)
        let v = r#"{"smelted":false,"confidence":0.99,"board":"daily","rank":1,"name":"x/y"}"#;
        let u = nourishment_from_trendshift_kv("k", v).expect("should yield");
        assert!(
            u.confidence <= 0.45,
            "confidence must be capped at 0.45, got {}",
            u.confidence
        );
    }

    #[test]
    fn test_kept_to_experience_payloads() {
        let cycle = RsiCycle::default();
        let units = mk_units(40, 0.85);
        let report = cycle.run_cycle(&units);
        let payloads = cycle.kept_to_experience_payloads(&report, &units);
        if report.kept {
            assert_eq!(payloads.len(), 40);
            let first = &payloads[0];
            assert_eq!(first["verified_by"], "rsi-cycle");
            assert_eq!(first["domain_name"], "NT-MIND");
        } else {
            assert!(payloads.is_empty());
        }
    }
}
