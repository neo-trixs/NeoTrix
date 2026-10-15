//! # 晶体更新（nt_crystal_renew）：蜕皮 / 新生 / 量子化漂移检测
//!
//! 仿生来源（设计借鉴，无逐字代码 — 外部理论只取机制形态）：
//! - **新生 → 模式分离**：海马新生神经元增强相似情境辨别，中等新生水平
//!   最优（过多则噪声）。落点：`NewbornGate` 以新颖度决定是否开新槽位，
//!   并设 `cap` 上限（默认 8），满则拒收。
//! - **蜕皮 → 主动修剪**：遗忘是保留信噪比的主动修剪，选择性而非全局
//!   （灭迹系综被选择性接合，而非全回路）。落点：`MoltScan` 只列弱条目
//!   （episode quality / theory confidence < floor），**dry-run 只报不删** —
//!   删除是调用方裁决（对齐 `nt_cleaner` 的 dry-run 纪律）。
//! - **量子化 → 离散等级＋迟滞**：漂移量离散为 Q0–Q4 离散等级，决策只看
//!   等级不看裸值；`QuantMonitor` 带回滞带防抖（小抖动不翻转）。
//!
//! 纯内存、无 IO、无锁、无 unsafe；生产代码无 `unwrap/expect/panic`。
//! 星系投影一致性：本模块能力以 `star-molt` / `star-newborn` 两星辰
//! 登记进 `nt_star_atlas` 种子表（证据即本文件），与既有星图同口径。

use super::experience::Episode;
use super::knowledge::Theory;
use std::collections::{HashMap, HashSet};

/// 量子化漂移等级：决策只看等级，不看裸值（防抖第一道）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantLevel {
    Q0 = 0,
    Q1 = 1,
    Q2 = 2,
    Q3 = 3,
    Q4 = 4,
}

impl QuantLevel {
    pub fn label(self) -> &'static str {
        match self {
            QuantLevel::Q0 => "静息",
            QuantLevel::Q1 => "微澜",
            QuantLevel::Q2 => "漂移",
            QuantLevel::Q3 => "显著",
            QuantLevel::Q4 => "剧变",
        }
    }

    /// Q3 起值得行动（复核/修剪/告警由调用方定）。
    pub fn needs_action(self) -> bool {
        self >= QuantLevel::Q3
    }
}

/// 漂移量 x（任意实数，先 clamp 到 0..=1）→ 离散等级。
/// 阈值 0.2 / 0.4 / 0.6 / 0.8 五档均分。
pub fn quantize(x: f64) -> QuantLevel {
    let v = x.clamp(0.0, 1.0);
    if v < 0.2 {
        QuantLevel::Q0
    } else if v < 0.4 {
        QuantLevel::Q1
    } else if v < 0.6 {
        QuantLevel::Q2
    } else if v < 0.8 {
        QuantLevel::Q3
    } else {
        QuantLevel::Q4
    }
}

/// 量子化动态检测器：等级＋迟滞双判据，防抖第二道。
/// 小抖动（|x − anchor| < band）不翻转等级；越过才更新 anchor。
#[derive(Debug, Clone)]
pub struct QuantMonitor {
    level: QuantLevel,
    anchor: f64,
    band: f64,
}

impl QuantMonitor {
    pub fn new(band: f64) -> Self {
        Self {
            level: QuantLevel::Q0,
            anchor: 0.0,
            band: if band > 0.0 { band } else { 0.05 },
        }
    }

    pub fn level(&self) -> QuantLevel {
        self.level
    }

    /// 返回 (当前等级，是否翻转)。纯函数外加状态推进，确定性。
    pub fn update(&mut self, x: f64) -> (QuantLevel, bool) {
        let v = x.clamp(0.0, 1.0);
        if (v - self.anchor).abs() < self.band {
            return (self.level, false);
        }
        self.anchor = v;
        let next = quantize(v);
        let flipped = next != self.level;
        self.level = next;
        (self.level, flipped)
    }
}

/// 蜕皮候选种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoltKind {
    Episode,
    Theory,
}

/// 蜕皮候选：dry-run 条目，不删除任何东西。
#[derive(Debug, Clone)]
pub struct MoltCandidate {
    pub kind: MoltKind,
    pub id: String,
    pub label: String,
    /// 越小越弱；排序最弱在前。
    pub score: f64,
    pub level: QuantLevel,
    pub reason: String,
}

/// 蜕皮扫描：只列弱条目（quality/confidence < floor），选择性修剪。
/// 解读：floor 之上全保留（全局修剪是 bug，不是功能）。
pub struct MoltScan;

impl MoltScan {
    pub fn scan(
        episodes: &[Episode],
        theories: &HashMap<String, Theory>,
        floor: f64,
    ) -> Vec<MoltCandidate> {
        let f = floor.clamp(0.0, 1.0);
        let mut out = Vec::new();
        for ep in episodes {
            if ep.quality < f {
                out.push(MoltCandidate {
                    kind: MoltKind::Episode,
                    id: ep.id.clone(),
                    label: ep.context.clone(),
                    score: ep.quality,
                    level: quantize(f - ep.quality),
                    reason: format!("episode quality {:.2} < floor {:.2}", ep.quality, f),
                });
            }
        }
        // HashMap 迭代无序 → 按 id 排序保确定性。
        let mut th: Vec<&Theory> = theories.values().collect();
        th.sort_by(|a, b| a.id.cmp(&b.id));
        for t in th {
            if t.confidence < f {
                out.push(MoltCandidate {
                    kind: MoltKind::Theory,
                    id: t.id.clone(),
                    label: t.name.clone(),
                    score: t.confidence,
                    level: quantize(f - t.confidence),
                    reason: format!("theory confidence {:.2} < floor {:.2}", t.confidence, f),
                });
            }
        }
        // 最弱在前；同分按 id（确定性）。
        out.sort_by(|a, b| {
            a.score
                .partial_cmp(&b.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.id.cmp(&b.id))
        });
        out
    }
}

/// 蜕皮执行面（P1 缺口关闭）：按已批准 id 真删弱条目。
///
/// 为什么此前只有 dry-run：`MoltScan` 只报不删是纪律（删除是调用方裁决），
/// 但"调用方"从不存在 ⇒ 弱记忆只增不减。本结构即缺失的调用方抽象 ——
/// **纯函数**：调用方传已批准的候选子集，本函数只删这些，其余不动。
///
/// 三条 fail-closed 护栏（删错比不删贵一个数量级）：
/// 1. 空批准集 ⇒ no-op（不删任何东西，不报错）；
/// 2. 单次删除上限 `NT_MOLT_APPLY_CAP`（默认 32）：超限整批拒绝（不删一半留一半，
///    部分执行比全拒绝更难审计）；
/// 3. 按**值 id** 匹配删除（episodes 按 `ep.id`，theories 按 `t.id`），不按 map 键 ——
///    键/id 偏斜时按错键会删错条目（`knowledge.rs` 有非 id 键的插入路径）。
#[derive(Debug, Clone, Default)]
pub struct MoltApplyReport {
    pub removed_episodes: usize,
    pub removed_theories: usize,
    pub kept_candidates: usize,
}

/// 单次执行上限（防 floor 误配成 1.0 时一键清空；超限整批拒绝）。
pub const NT_MOLT_APPLY_CAP: usize = 32;

pub struct MoltApply;

impl MoltApply {
    pub fn apply(
        episodes: &mut Vec<Episode>,
        theories: &mut HashMap<String, Theory>,
        approved: &[MoltCandidate],
    ) -> MoltApplyReport {
        if approved.is_empty() {
            return MoltApplyReport::default();
        }
        if approved.len() > NT_MOLT_APPLY_CAP {
            return MoltApplyReport {
                kept_candidates: approved.len(),
                ..MoltApplyReport::default()
            };
        }
        let mut ep_ids = HashSet::new();
        let mut th_ids = HashSet::new();
        for c in approved {
            match c.kind {
                MoltKind::Episode => {
                    ep_ids.insert(c.id.clone());
                }
                MoltKind::Theory => {
                    th_ids.insert(c.id.clone());
                }
            }
        }
        let ep_before = episodes.len();
        episodes.retain(|ep| !ep_ids.contains(&ep.id));
        let removed_episodes = ep_before - episodes.len();
        let th_before = theories.len();
        theories.retain(|_, t| !th_ids.contains(&t.id));
        let removed_theories = th_before - theories.len();
        MoltApplyReport {
            removed_episodes,
            removed_theories,
            kept_candidates: approved.len() - removed_episodes - removed_theories,
        }
    }
}

/// 新生裁决。
#[derive(Debug, Clone)]
pub enum NewbornVerdict {
    /// 开新槽位（模式分离成功）。
    Admit { novelty: f64, level: QuantLevel },
    /// 与既有模式过近 → 并入既有，不开槽（附最相近者）。
    Similar { best: String, novelty: f64 },
    /// 存活槽已满（中等新生水平最优，满则拒收）。
    Capped { live: usize, cap: usize },
}

/// 新生门：新颖度 ≥ floor 且未满 cap 才开槽。
#[derive(Debug, Clone)]
pub struct NewbornGate {
    pub floor: f64,
    pub cap: usize,
}

impl Default for NewbornGate {
    fn default() -> Self {
        Self {
            floor: 0.5,
            cap: 8,
        }
    }
}

fn token_set(text: &str) -> HashSet<String> {
    neotrix_types::nt_text_util::recall_tokens(text, true)
        .into_iter()
        .collect()
}

fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(b).count() as f64;
    let union = (a.len() + b.len()) as f64 - inter;
    if union <= 0.0 {
        0.0
    } else {
        (inter / union).clamp(0.0, 1.0)
    }
}

impl NewbornGate {
    pub fn admit(&self, pattern: &str, existing: &[String], live: usize) -> NewbornVerdict {
        if live >= self.cap {
            return NewbornVerdict::Capped {
                live,
                cap: self.cap,
            };
        }
        let pt = token_set(pattern);
        let mut best = 0.0f64;
        let mut best_pat = String::new();
        for e in existing {
            let j = jaccard(&pt, &token_set(e));
            if j > best {
                best = j;
                best_pat = e.clone();
            }
        }
        let novelty = 1.0 - best;
        if novelty >= self.floor {
            NewbornVerdict::Admit {
                novelty,
                level: quantize(novelty),
            }
        } else {
            NewbornVerdict::Similar {
                best: best_pat,
                novelty,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quantize_boundaries() {
        assert_eq!(quantize(0.0), QuantLevel::Q0);
        assert_eq!(quantize(0.19), QuantLevel::Q0);
        assert_eq!(quantize(0.2), QuantLevel::Q1);
        assert_eq!(quantize(0.59), QuantLevel::Q2);
        assert_eq!(quantize(0.6), QuantLevel::Q3);
        assert_eq!(quantize(1.0), QuantLevel::Q4);
        assert_eq!(quantize(-3.0), QuantLevel::Q0);
        assert_eq!(quantize(99.0), QuantLevel::Q4);
        assert!(!QuantLevel::Q2.needs_action());
        assert!(QuantLevel::Q3.needs_action());
    }

    #[test]
    fn test_monitor_hysteresis_holds_small_jitter() {
        let mut m = QuantMonitor::new(0.05);
        assert_eq!(m.update(0.10), (QuantLevel::Q0, false));
        // 0.10 → 0.13：抖动 0.03 < band，不翻转
        assert_eq!(m.update(0.13), (QuantLevel::Q0, false));
        // 0.10 → 0.50：越过 band，翻转到 Q2
        assert_eq!(m.update(0.50), (QuantLevel::Q2, true));
        assert_eq!(m.level(), QuantLevel::Q2);
    }

    fn ep(id: &str, q: f64) -> Episode {
        Episode {
            id: id.to_string(),
            context: format!("ctx-{id}"),
            action: "a".to_string(),
            result: "r".to_string(),
            reflection: "f".to_string(),
            domain: "d".to_string(),
            quality: q,
            timestamp: "0".to_string(),
            autopilot: false,
        }
    }

    fn th(id: &str, c: f64) -> Theory {
        Theory {
            id: id.to_string(),
            name: format!("th-{id}"),
            full_name: String::new(),
            core_claim: String::new(),
            mathematical_basis: String::new(),
            neo_trix_mapping: String::new(),
            confidence: c,
        }
    }

    fn cand(kind: MoltKind, id: &str) -> MoltCandidate {
        MoltCandidate {
            kind,
            id: id.to_string(),
            label: String::new(),
            score: 0.0,
            level: QuantLevel::Q0,
            reason: String::new(),
        }
    }

    #[test]
    fn test_molt_apply_removes_only_approved() {
        // 只删批准的：E-weak/T-weak 被批 ⇒ 删；E-good/T-good 未批 ⇒ 留。
        let mut eps = vec![ep("E-weak", 0.1), ep("E-good", 0.9)];
        let mut ths = HashMap::from([
            ("T-weak".to_string(), th("T-weak", 0.1)),
            ("T-good".to_string(), th("T-good", 0.9)),
        ]);
        let r = MoltApply::apply(
            &mut eps,
            &mut ths,
            &[cand(MoltKind::Episode, "E-weak"), cand(MoltKind::Theory, "T-weak")],
        );
        assert_eq!(r.removed_episodes, 1);
        assert_eq!(r.removed_theories, 1);
        assert_eq!(r.kept_candidates, 0);
        assert_eq!(eps.len(), 1);
        assert_eq!(eps[0].id, "E-good");
        assert_eq!(ths.len(), 1);
        assert!(ths.values().all(|t| t.id == "T-good"));
    }

    #[test]
    fn test_molt_apply_empty_is_noop_and_over_cap_refuses_whole_batch() {
        // 空批准 ⇒ no-op（连计数都不动，不报错）。
        let mut eps = vec![ep("E-1", 0.0)];
        let mut ths = HashMap::new();
        let r = MoltApply::apply(&mut eps, &mut ths, &[]);
        assert_eq!(r.removed_episodes, 0);
        assert_eq!(r.removed_theories, 0);
        assert_eq!(eps.len(), 1);

        // 超限 ⇒ 整批拒绝（不删一半留一半：部分执行不可审计）。
        // 33 个批准（cap 32）⇒ 一个都不删，kept 全记。
        let many: Vec<MoltCandidate> = (0..NT_MOLT_APPLY_CAP + 1)
            .map(|i| cand(MoltKind::Episode, &format!("E-{i}")))
            .collect();
        let r2 = MoltApply::apply(&mut eps, &mut ths, &many);
        assert_eq!(r2.removed_episodes, 0);
        assert_eq!(r2.kept_candidates, NT_MOLT_APPLY_CAP + 1);
        assert_eq!(eps.len(), 1);
    }

    #[test]
    fn test_molt_apply_stale_ids_count_as_kept() {
        // 批准了不存在的 id ⇒ 不删东西，但 kept 记下（调用方可观测到"批了个空"）。
        let mut eps = vec![ep("E-1", 0.9)];
        let mut ths = HashMap::new();
        let r = MoltApply::apply(&mut eps, &mut ths, &[cand(MoltKind::Episode, "E-gone")]);
        assert_eq!(r.removed_episodes, 0);
        assert_eq!(r.kept_candidates, 1);
        assert_eq!(eps.len(), 1);
    }

    #[test]
    fn test_molt_flags_only_weak_and_weakest_first() {
        let eps = vec![ep("EP-1", 0.9), ep("EP-2", 0.1), ep("EP-3", 0.25)];
        let mut theories = HashMap::new();
        theories.insert("T-1".to_string(), th("T-1", 0.8));
        theories.insert("T-2".to_string(), th("T-2", 0.05));
        let out = MoltScan::scan(&eps, &theories, 0.3);
        let ids: Vec<&str> = out.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["T-2", "EP-2", "EP-3"], "最弱在前");
        assert!(out.iter().all(|c| c.score < 0.3));
    }

    #[test]
    fn test_molt_empty_in_empty_out() {
        let out = MoltScan::scan(&[], &HashMap::new(), 0.3);
        assert!(out.is_empty());
        let eps = vec![ep("EP-9", 0.95)];
        let out2 = MoltScan::scan(&eps, &HashMap::new(), 0.3);
        assert!(out2.is_empty(), "floor 之上全保留");
    }

    #[test]
    fn test_newborn_admits_distinct_declines_dup_and_capped() {
        let gate = NewbornGate::default();
        let existing = vec!["支付网关幂等下单流程".to_string()];
        match gate.admit("量子退火调度退火温度曲线", &existing, 2) {
            NewbornVerdict::Admit { novelty, .. } => assert!(novelty >= 0.5),
            other => panic!("应开槽，得 {other:?}"),
        }
        match gate.admit("支付网关幂等下单", &existing, 2) {
            NewbornVerdict::Similar { .. } => {}
            other => panic!("应并入既有，得 {other:?}"),
        }
        match gate.admit("全新领域知识蒸馏", &existing, 8) {
            NewbornVerdict::Capped { live: 8, cap: 8 } => {}
            other => panic!("满槽应拒收，得 {other:?}"),
        }
    }

    // ── 金色夹具（C5）：参数基线 cap=8 / floor=0.5（新生）/0.3（蜕皮）＋
    // 分词器口径一并钉死。任何默认参数或分词变更都会先红此处，再谈调参。
    #[test]
    fn test_golden_defaults_frozen() {
        let gate = NewbornGate::default();
        assert!((gate.floor - 0.5).abs() < f64::EPSILON);
        assert_eq!(gate.cap, 8);
        let mon = QuantMonitor::new(0.05);
        assert_eq!(mon.level(), QuantLevel::Q0);
    }

    #[test]
    fn test_golden_molt_fixture_exact_order() {
        // 固定输入 → 精确输出序列（id 序＋等级），改排序/阈值/分档即红。
        let eps = vec![ep("EP-a", 0.05), ep("EP-b", 0.29), ep("EP-c", 0.30)];
        let mut theories = HashMap::new();
        theories.insert("T-a".to_string(), th("T-a", 0.0));
        let out = MoltScan::scan(&eps, &theories, 0.3);
        let ids: Vec<&str> = out.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["T-a", "EP-a", "EP-b"]);
        assert_eq!(out[0].level, QuantLevel::Q1); // 0.30-0.00=0.30 → Q1
        assert_eq!(out[1].level, QuantLevel::Q1); // 0.30-0.05=0.25 → Q1
        assert_eq!(out[2].level, QuantLevel::Q0); // 0.30-0.29=0.01 → Q0
    }

    #[test]
    fn test_golden_monitor_sequence() {
        // 固定输入序列 → 精确（等级，翻转）序列，改 band/分档即红。
        let mut m = QuantMonitor::new(0.05);
        let seq = [0.10, 0.13, 0.50, 0.52, 0.10];
        let got: Vec<(QuantLevel, bool)> = seq.iter().map(|&x| m.update(x)).collect();
        assert_eq!(
            got,
            vec![
                (QuantLevel::Q0, false),
                (QuantLevel::Q0, false),
                (QuantLevel::Q2, true),
                (QuantLevel::Q2, false),
                (QuantLevel::Q0, true),
            ]
        );
    }
}
