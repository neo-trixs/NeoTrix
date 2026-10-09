//! # 共享量子态寄存器 (Shared Quantum Register)
//!
//! 让**多个检测源**把自己的观测发布到一处，任何消费方读到**同一个**已坍缩视图 ——
//! 这就是「量子态共享」：叠加态不再由每个消费方各自临时拼装。
//!
//! ## 为什么需要它（缺口取证，非推断）
//!
//! 改造前，`_ScaffoldAwareRLStage::compute_solution_score`
//! （`pipeline/nt_optimize_stages.rs:71-82`）把四个源**手写加权求和**：
//!
//! ```text
//! 0.4 * champion_score + 0.3 * prm_reward + 0.2 * cap_mean + entropy_penalty
//! ```
//!
//! 读该函数确认四个缺陷（每一项都可在本仓代码里复现）：
//!
//! 1. **缺失 ≡ 零**：`brain.champion.as_ref().map(|c| c.score).unwrap_or(0.0)`
//!    把「**还没有 champion**」和「champion 恰好得 0 分」压成同一个数。
//!    于是一个尚无基线的大脑与一个确实很糟的大脑在打分上不可区分。
//! 2. **看不见冲突**：四个源若互相矛盾（`champion=0.9` 而 `cap_mean=0.05`），
//!    加权和会把矛盾**静默平均**掉。没有任何一个量能告诉调用方「源之间打架了」。
//! 3. **结果未夹紧**：`cap_mean` 是能力向量的均值，其分量可 > 1；
//!    故 `solution_score` 可 > 1，直接进 `compute_grpo_loss` 当 advantage 用。
//! 4. **不共享**：分数写进 `scaffold_history` 后即被丢弃，
//!    其它 stage 无法读取「此刻大脑健康度」这一**共有视图**。
//!
//! ## 本模块如何逐条对上
//!
//! | 缺陷 | 解法 |
//! |---|---|
//! | 缺失 ≡ 零 | 「缺失」表达为 `confidence = 0.0`，被 `confidence_floor` **排除**而非按 0 计入 |
//! | 看不见冲突 | 坍缩同时给出**离散度**（熵型）与 `conflict` 判定 |
//! | 结果未夹紧 | `fused()` 的值恒在 `[0,1]` |
//! | 不共享 | 寄存器挂在 `SelfIteratingBrain` 上 —— 每个 stage 本来就收到同一个 `&mut SelfIteratingBrain` |
//!
//! ## ⭐ 共享化本身会引入的一个新错误（必须防）
//!
//! `QuantumSuperposition` 的纠缠度度量的是**信号之间的一致性**。
//! 若寄存器对同一来源**追加**而非覆盖，一个话多的检测源每轮多发一次，
//! 就会把 `participating` 撑大、把离散度压向 0 —— 制造出**虚假的共识**，
//! 于是冲突检测彻底失效。**共享存储越久，这个偏差越大。**
//!
//! ⇒ [`QuantumRegister::publish`] 采用**同源覆盖（latest-wins）**语义：
//! 一个来源在寄存器里**最多占一票**。见 `same_source_overwrites_rather_than_accumulates` 测试。
//!
//! ## 边界
//!
//! ⛔ 无 `unsafe`；⛔ 生产路径无 `unwrap`/`expect`/`panic!`；⛔ 不做 I/O、不引外部依赖。
//! ⛔ 与 `l5_cognition::nt_core_quantum_fusion` 是**互补而非重复**：那个模块是
//!    「一次性融合一个已拼好的叠加态」的纯算法；本模块是「跨调用点共享状态」。
//!    消费方可用 [`QuantumFusionView::to_superposition`] 把本寄存器交给那个算法，
//!    或直接用本模块的 [`QuantumFusionView`]。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 比较用 epsilon：低于此差值视为「没动」。
const EPS: f64 = 1e-9;

/// 一个已发布信号的快照。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PublishedSignal {
    /// 检测源标识（如 `champion` / `prm` / `capability` / `entropy`）。
    pub source: String,
    /// 观测值 `[0,1]`。
    pub value: f64,
    /// 置信度 `[0,1]`。**`0.0` 表示「该源本次不存在」**，不是「该源值为零」。
    pub confidence: f64,
    /// 发布时的逻辑时钟（由调用方传入 ⇒ 纯函数、可测）。
    pub published_at: u64,
    /// 该源连续发布次数（同源覆盖，不加票）。
    pub publish_count: u64,
}

/// 寄存器配置（策略即数据）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegisterConfig {
    /// 低于该置信度的信号不参与坍缩（`0.0` 的「缺失」因此被排除）。
    pub confidence_floor: f64,
    /// 信号有效期（逻辑时钟单位）。共享寄存器不得永远供陈旧信号。
    pub ttl: u64,
    /// 最多保留多少个来源（超出淘汰最旧发布的那个）。
    pub capacity: usize,
    /// 离散度高于该值判为「源之间冲突」。
    pub conflict_threshold: f64,
}

impl Default for RegisterConfig {
    fn default() -> Self {
        Self {
            confidence_floor: 0.05,
            ttl: 64,
            capacity: 32,
            conflict_threshold: 0.25,
        }
    }
}

/// 坍缩后的共有视图 —— **任何消费方读到的都是这一份**。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuantumFusionView {
    /// 融合值，恒在 `[0,1]`（夹紧后）。
    pub value: f64,
    /// 融合置信度 `[0,1]`（含一致性调节）。
    pub confidence: f64,
    /// 信号间离散度 `[0,1]`：0 = 全部一致，1 = 互相矛盾。
    pub dispersion: f64,
    /// `1 - dispersion`：多源佐证强度。
    pub agreement: f64,
    /// 是否判定为**冲突**。
    pub conflict: bool,
    /// 实际参与坍缩的来源数。
    pub participating: usize,
    /// 因过期被剔除的来源。
    pub stale_sources: Vec<String>,
    /// 因低置信（**含「缺失」**）被剔除的来源 —— 调用方据此区分
    /// 「没有这个源」与「这个源值很低」。
    pub missing_sources: Vec<String>,
}

impl QuantumFusionView {
    /// 无任何有效信号时的空视图（值 0、置信度 0、`participating` 0）。
    pub fn empty() -> Self {
        Self {
            value: 0.0,
            confidence: 0.0,
            dispersion: 0.0,
            agreement: 1.0,
            conflict: false,
            participating: 0,
            stale_sources: Vec::new(),
            missing_sources: Vec::new(),
        }
    }

    /// 本视图是否可用（至少有源参与）。
    pub fn is_usable(&self) -> bool {
        self.participating > 0
    }
}

/// 共享量子态寄存器。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantumRegister {
    config: RegisterConfig,
    /// `BTreeMap` 而非 `HashMap`：`missing_sources` / `stale_sources` 的输出顺序
    /// 因此**确定**，测试与日志可复现。
    signals: BTreeMap<String, PublishedSignal>,
    /// 逻辑时钟（由调用方驱动，不读系统时间 ⇒ 纯函数）。
    clock: u64,
}

impl Default for QuantumRegister {
    fn default() -> Self {
        Self::new(RegisterConfig::default())
    }
}

impl QuantumRegister {
    pub fn new(config: RegisterConfig) -> Self {
        Self {
            config,
            signals: BTreeMap::new(),
            clock: 0,
        }
    }

    pub fn config(&self) -> &RegisterConfig {
        &self.config
    }

    /// 当前逻辑时钟。
    pub fn clock(&self) -> u64 {
        self.clock
    }

    /// 推进逻辑时钟（发布时自动调用；也可显式调用以便批量对齐）。
    pub fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// 发布一个检测源的观测 —— **同源覆盖，不加票**。
    ///
    /// `confidence = 0.0` 是「该源本次不存在」的正规表达：它会被 `fused()`
    /// 列入 `missing_sources` 而不是以 0 参与平均。
    ///
    /// 返回该源连续发布次数（`1` = 首次）。
    pub fn publish(
        &mut self,
        source: &str,
        value: f64,
        confidence: f64,
    ) -> u64 {
        let now = self.tick();
        self.publish_at(source, value, confidence, now)
    }

    /// 同 [`Self::publish`]，但由调用方指定逻辑时钟（便于确定性测试）。
    pub fn publish_at(
        &mut self,
        source: &str,
        value: f64,
        confidence: f64,
        now: u64,
    ) -> u64 {
        if now > self.clock {
            self.clock = now;
        }
        let count = match self.signals.get_mut(source) {
            Some(prev) => {
                let c = prev.publish_count.saturating_add(1);
                *prev = PublishedSignal {
                    source: source.to_string(),
                    value: value.clamp(0.0, 1.0),
                    confidence: confidence.clamp(0.0, 1.0),
                    published_at: now,
                    publish_count: c,
                };
                c
            }
            None => {
                self.signals.insert(
                    source.to_string(),
                    PublishedSignal {
                        source: source.to_string(),
                        value: value.clamp(0.0, 1.0),
                        confidence: confidence.clamp(0.0, 1.0),
                        published_at: now,
                        publish_count: 1,
                    },
                );
                1
            }
        };
        self.evict_overflow();
        count
    }

    /// 溢出淘汰：超出 `capacity` 时丢掉**发布最早**的那个源。
    fn evict_overflow(&mut self) {
        while self.signals.len() > self.config.capacity.max(1) {
            let oldest = self
                .signals
                .values()
                .min_by_key(|s| (s.published_at, s.source.clone()))
                .map(|s| s.source.clone());
            match oldest {
                Some(name) => {
                    self.signals.remove(&name);
                }
                None => break,
            }
        }
    }

    /// 某源当前是否有**有效**（未过期且置信达标）信号。
    pub fn has_live(&self, source: &str, now: u64) -> bool {
        self.signals
            .get(source)
            .is_some_and(|s| self.is_fresh(s, now) && s.confidence >= self.config.confidence_floor)
    }

    fn is_fresh(&self, sig: &PublishedSignal, now: u64) -> bool {
        now.saturating_sub(sig.published_at) <= self.config.ttl
    }

    /// 清空（换目标 / 重置基线时用）。
    pub fn reset(&mut self) {
        self.signals.clear();
    }

    /// 坍缩为共有视图 —— **消费方的统一入口**。
    ///
    /// 步骤：
    /// 1. 按 `ttl` 剔除过期（列入 `stale_sources`）；
    /// 2. 按 `confidence_floor` 剔除噪声/缺失（列入 `missing_sources`）；
    /// 3. 置信度加权均值得 `value`，并**夹紧到 `[0,1]`**；
    /// 4. 置信度加权的标准差得 `dispersion`，据此给 `confidence` 加成/惩罚，
    ///    并与 `conflict_threshold` 比出 `conflict`。
    pub fn fused(&self, now: u64) -> QuantumFusionView {
        let mut view = QuantumFusionView::empty();
        let mut live: Vec<&PublishedSignal> = Vec::new();
        for sig in self.signals.values() {
            if !self.is_fresh(sig, now) {
                view.stale_sources.push(sig.source.clone());
                continue;
            }
            if sig.confidence < self.config.confidence_floor {
                view.missing_sources.push(sig.source.clone());
                continue;
            }
            live.push(sig);
        }
        if live.is_empty() {
            return view;
        }
        view.participating = live.len();

        let total_conf: f64 = live.iter().map(|s| s.confidence).sum();
        if total_conf <= EPS {
            return view;
        }
        let mean: f64 = live.iter().map(|s| s.value * s.confidence).sum::<f64>() / total_conf;
        let variance: f64 = live
            .iter()
            .map(|s| s.confidence * (s.value - mean).powi(2))
            .sum::<f64>()
            / total_conf;
        let dispersion = variance.sqrt().clamp(0.0, 1.0);

        // 一致 → 置信度加成；冲突 → 惩罚。二者都夹紧。
        let agreement = (1.0 - dispersion).clamp(0.0, 1.0);
        let scaled = total_conf / live.len() as f64;
        let confidence = ((agreement * 0.7 + scaled * 0.3) * (1.0 - dispersion * 0.5))
            .clamp(0.0, 1.0);

        view.value = mean.clamp(0.0, 1.0);
        view.dispersion = dispersion;
        view.agreement = agreement;
        view.conflict = dispersion > self.config.conflict_threshold;
        view.confidence = confidence;
        view
    }

    /// 把当前有效信号交给 `QuantumSuperposition`（跨模块桥，见模块头「边界」）。
    ///
    /// 返回 `(source, value, confidence)` 三元组；已剔除过期与低置信信号。
    pub fn active_triples(&self, now: u64) -> Vec<(String, f64, f64)> {
        self.signals
            .values()
            .filter(|s| self.is_fresh(s, now) && s.confidence >= self.config.confidence_floor)
            .map(|s| (s.source.clone(), s.value, s.confidence))
            .collect()
    }

    /// 全部已注册来源（含被剔除者），按名称序 —— 便于诊断。
    pub fn sources(&self) -> Vec<String> {
        self.signals.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reg() -> QuantumRegister {
        QuantumRegister::default()
    }

    #[test]
    fn publish_then_fuse_returns_weighted_value() {
        let mut r = reg();
        r.publish_at("a", 0.8, 0.9, 1);
        r.publish_at("b", 0.6, 0.9, 2);
        let v = r.fused(2);
        assert!(v.is_usable());
        assert_eq!(v.participating, 2);
        // 置信度相同 ⇒ 简单均值 0.7
        assert!((v.value - 0.7).abs() < 1e-9, "got {}", v.value);
        assert!(!v.conflict, "agreeing sources must not be flagged as conflict");
        assert!(v.value >= 0.0 && v.value <= 1.0);
    }

    #[test]
    fn missing_is_not_zero() {
        // 「无 champion」与「champion 值 0」必须可区分。
        let mut r = reg();
        r.publish_at("champion", 0.0, 0.0, 1); // 缺失
        r.publish_at("prm", 0.7, 0.9, 2);
        let v = r.fused(2);
        assert_eq!(v.participating, 1, "the missing source must not participate");
        assert!(v.missing_sources.contains(&"champion".to_string()));
        assert!(
            (v.value - 0.7).abs() < 1e-9,
            "a missing source must not drag the mean toward 0, got {}",
            v.value
        );

        // 同一来源真的报 0 分 ⇒ 参与、且把均值拉低。
        let mut r2 = reg();
        r2.publish_at("champion", 0.0, 0.9, 1);
        r2.publish_at("prm", 0.7, 0.9, 2);
        let v2 = r2.fused(2);
        assert_eq!(v2.participating, 2);
        assert!(v2.missing_sources.is_empty());
        assert!((v2.value - 0.35).abs() < 1e-9, "got {}", v2.value);
    }

    #[test]
    fn conflicting_sources_are_detected_and_penalized() {
        let mut agree = reg();
        agree.publish_at("a", 0.80, 0.9, 1);
        agree.publish_at("b", 0.78, 0.9, 2);
        let va = agree.fused(2);

        let mut clash = reg();
        clash.publish_at("a", 0.95, 0.9, 1);
        clash.publish_at("b", 0.05, 0.9, 2);
        let vc = clash.fused(2);

        assert!(!va.conflict, "tight agreement must not be a conflict");
        assert!(vc.conflict, "0.95 vs 0.05 is a conflict");
        assert!(vc.dispersion > va.dispersion);
        assert!(
            vc.confidence < va.confidence,
            "conflict must cost confidence ({} vs {})",
            vc.confidence,
            va.confidence
        );
    }

    #[test]
    fn same_source_overwrites_rather_than_accumulates() {
        // ⭐ 反「虚假共识」回归：话多的源不得靠重复发布把离散度压成 0。
        let mut r = reg();
        r.publish_at("chatty", 0.9, 0.9, 1);
        r.publish_at("other", 0.1, 0.9, 2);
        let before = r.fused(2);
        assert!(before.conflict);
        assert_eq!(before.participating, 2);

        for i in 0..20 {
            r.publish_at("chatty", 0.9, 0.9, 3 + i);
        }
        let after = r.fused(30);
        assert_eq!(
            after.participating, 2,
            "one source must never hold more than one vote"
        );
        assert!(
            (after.dispersion - before.dispersion).abs() < 1e-9,
            "republishing must not change dispersion ({} → {})",
            before.dispersion,
            after.dispersion
        );
        assert!(after.conflict, "conflict must survive the chattiness");
        let sig = r.signals.get("chatty").expect("source retained");
        assert_eq!(sig.publish_count, 21);
    }

    #[test]
    fn expired_signals_are_dropped_and_reported() {
        // 显式 ttl，不依赖默认值 —— 否则改默认 ttl 就会把这几条测试悄悄改成另一种断言。
        let mut cfg = RegisterConfig::default();
        cfg.ttl = 5;
        let mut r = QuantumRegister::new(cfg);
        r.publish_at("old", 0.9, 0.9, 1); // now=20 时 age=19 > 5 ⇒ 过期
        r.publish_at("fresh", 0.5, 0.9, 20); // age=0 ⇒ 有效
        let v = r.fused(20);
        assert_eq!(v.participating, 1);
        assert!(v.stale_sources.contains(&"old".to_string()));
        assert!(!v.missing_sources.contains(&"old".to_string()));
        assert!(r.has_live("fresh", 20));
        assert!(!r.has_live("old", 20));
    }

    #[test]
    fn value_is_always_clamped() {
        let mut r = reg();
        // 输入被 publish 端夹紧；融合端再夹一次，双保险。
        r.publish_at("a", 5.0, 0.9, 1);
        r.publish_at("b", -3.0, 0.9, 2);
        let v = r.fused(2);
        assert!((0.0..=1.0).contains(&v.value), "got {}", v.value);
        assert!((0.0..=1.0).contains(&v.confidence));
        assert!((0.0..=1.0).contains(&v.dispersion));
    }

    #[test]
    fn empty_register_is_not_usable() {
        let v = reg().fused(7);
        assert!(!v.is_usable());
        assert_eq!(v.participating, 0);
        assert_eq!(v.value, 0.0);
    }

    #[test]
    fn all_missing_yields_empty_view_not_a_zero_average() {
        let mut r = reg();
        r.publish_at("a", 0.9, 0.0, 1);
        r.publish_at("b", 0.1, 0.0, 2);
        let v = r.fused(2);
        assert!(!v.is_usable());
        assert_eq!(v.missing_sources.len(), 2);
        assert!(
            !v.conflict,
            "with nothing participating there is nothing to conflict about"
        );
    }

    #[test]
    fn capacity_evicts_the_oldest_source() {
        let mut cfg = RegisterConfig::default();
        cfg.capacity = 3;
        let mut r = QuantumRegister::new(cfg);
        r.publish_at("a", 0.1, 0.9, 1);
        r.publish_at("b", 0.2, 0.9, 2);
        r.publish_at("c", 0.3, 0.9, 3);
        r.publish_at("d", 0.4, 0.9, 4);
        let names = r.sources();
        assert_eq!(names.len(), 3);
        assert!(!names.contains(&"a".to_string()), "oldest must be evicted");
        assert!(names.contains(&"d".to_string()));
    }

    #[test]
    fn reset_clears_everything() {
        let mut r = reg();
        r.publish_at("a", 0.5, 0.9, 1);
        assert!(r.has_live("a", 1));
        r.reset();
        assert!(r.sources().is_empty());
        assert!(!r.has_live("a", 1));
    }

    #[test]
    fn active_triples_excludes_stale_and_missing() {
        let mut cfg = RegisterConfig::default();
        cfg.ttl = 5;
        let mut r = QuantumRegister::new(cfg);
        r.publish_at("live", 0.5, 0.9, 10); // 有效
        r.publish_at("gone", 0.5, 0.0, 10); // 置信 0 ⇒ 缺失
        r.publish_at("old", 0.5, 0.9, 1); // age=9 > 5 ⇒ 过期
        let t = r.active_triples(10);
        let names: Vec<&str> = t.iter().map(|(n, _, _)| n.as_str()).collect();
        assert_eq!(names, vec!["live"], "got {:?}", names);
    }

    #[test]
    fn shared_view_is_identical_for_every_reader() {
        // 「共享」的最小可测断言：两次读同一时刻 ⇒ 逐字段相同（无隐式重算/漂移）。
        let mut r = reg();
        r.publish_at("a", 0.7, 0.8, 3);
        r.publish_at("b", 0.6, 0.8, 4);
        let first = r.fused(4);
        let second = r.fused(4);
        assert_eq!(first, second);
    }

    #[test]
    fn register_roundtrips_through_json() {
        let mut r = reg();
        r.publish_at("a", 0.7, 0.8, 3);
        r.publish_at("b", 0.6, 0.8, 4);
        let json = serde_json::to_string(&r).expect("serialize register");
        let back: QuantumRegister = serde_json::from_str(&json).expect("deserialize register");
        assert_eq!(back.sources(), r.sources());
        assert_eq!(back.fused(4), r.fused(4));
    }
}