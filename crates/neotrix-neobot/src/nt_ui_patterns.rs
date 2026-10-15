//! `nt_ui_patterns` — S2 进化环：模式库 + 提案评估机（L3 第二块砖）。
//!
//! 输入是 [`crate::nt_store::UiEventRow`] 切片（调用方从 `list_ui_events` 拿，
//! 本模块不碰库 —— **纯函数**，同样的行永远算出同样的结论，可单测、可复算）。
//!
//! ## 两件东西
//!
//! 1. **模式查询**：`override_rate_by_surface`（分表面的否决率，
//!    进化环的风险排序键，见 R3-d 同律：先看风险最高处）与
//!    `most_overridden_surface`（否决之王：第一个该被改版的表面）。
//!    分母太小（< [`MIN_SAMPLES`]）即 `None` —— 样本不足就说不足，
//!    不拿 1 次否决/共 2 次展示编出“80% 否决率”这种幻觉数。
//! 2. **提案评估机**：`evaluate_proposal`（基线 vs 候选 + 最小增益 →
//!    `Land` / `Rollback`）。对照是亲生的（同口径两数），不是拿来的：
//!    无对照的“优化了”一律 `Rollback`（理由写清缺什么），与 R-P 门纪律同构。
//!
//! ## 非目标（诚实边界）
//!
//! - 不做自动改版（那是 S2 后半圈，有人工确认门之后再谈）。
//! - 不存模式库（模式是算出来的，不是落库的 —— 落库即快照，快照即漂移源。
//!   需要持久化审计时读 ledger 原行，不读二手结论）。

#![forbid(unsafe_code)]

use std::collections::HashMap;

use crate::nt_store::{UiAction, UiEventRow};

/// 模式判定的最小样本（展示数；低于此数结论为 None，不编数）。
pub const MIN_SAMPLES: usize = 10;

/// 单表面画像（views/overrides 均为原始计数，率是算出来的）。
#[derive(Debug, Clone)]
pub struct SurfacePattern {
    pub surface_id: String,
    pub views: usize,
    pub overrides: usize,
}

impl SurfacePattern {
    /// 否决率（`None` = 样本不足，不给数）。
    pub fn override_rate(&self) -> Option<f64> {
        if self.views < MIN_SAMPLES {
            return None;
        }
        Some(self.overrides as f64 / self.views as f64)
    }
}

/// 按表面聚合（只数 view 与 override；command/undo 不进分母 ——
/// 否决率的分母必须是“被看过的次数”，把执行次数混进来是掺水）。
pub fn patterns_by_surface(events: &[UiEventRow]) -> Vec<SurfacePattern> {
    let mut views: HashMap<&str, usize> = HashMap::new();
    let mut overrides: HashMap<&str, usize> = HashMap::new();
    for e in events {
        match e.action {
            UiAction::View => *views.entry(e.surface_id.as_str()).or_insert(0) += 1,
            UiAction::Override => *overrides.entry(e.surface_id.as_str()).or_insert(0) += 1,
            UiAction::Command | UiAction::Undo => {}
        }
    }
    let mut out: Vec<SurfacePattern> = views
        .iter()
        .map(|(sid, v)| SurfacePattern {
            surface_id: (*sid).to_owned(),
            views: *v,
            overrides: overrides.get(sid).copied().unwrap_or(0),
        })
        .collect();
    out.sort_by(|a, b| a.surface_id.cmp(&b.surface_id));
    out
}

/// 否决之王（有 rates 中最高者；全不足样本 ⇒ `None`）。
/// 并列取 id 字典序首个（确定性，防“每次圈出不同表面”的摆设环）。
pub fn most_overridden_surface(patterns: &[SurfacePattern]) -> Option<&SurfacePattern> {
    patterns
        .iter()
        .filter(|p| p.override_rate().is_some())
        .max_by(|a, b| {
            a.override_rate()
                .partial_cmp(&b.override_rate())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.surface_id.cmp(&a.surface_id))
        })
}

/// 提案裁决。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposalVerdict {
    /// 落盘（候选相对基线增益达标）。
    Land,
    /// 回滚（理由写清：退化 / 增益不足 / 无对照）。
    Rollback(String),
}

/// 改版提案（同口径两数 + 最小增益；metric 如 "override_rate" 只作标注，
/// 比较只看数字 —— 口径一致性由调用方保证，评估机不猜语义）。
#[derive(Debug, Clone)]
pub struct Proposal {
    pub metric: String,
    pub baseline: Option<f64>,
    pub candidate: Option<f64>,
    /// 最小增益（direction-dependent 见 `higher_is_better`）。
    pub min_gain: f64,
    /// true = 数越大越好（如采用率），false = 越小越好（如否决率）。
    pub higher_is_better: bool,
}

/// 评估（纯函数；无对照即 Rollback，不猜）。
pub fn evaluate_proposal(p: &Proposal) -> ProposalVerdict {
    let (Some(b), Some(c)) = (p.baseline, p.candidate) else {
        return ProposalVerdict::Rollback("无对照（基线/候选缺数），不猜".to_owned());
    };
    if !b.is_finite() || !c.is_finite() {
        return ProposalVerdict::Rollback("对照含非有限数，不猜".to_owned());
    }
    let gain = if p.higher_is_better { c - b } else { b - c };
    if gain >= p.min_gain {
        ProposalVerdict::Land
    } else {
        ProposalVerdict::Rollback(format!(
            "增益 {gain:.4} 未达 {min_gain}（基线 {b:.4} vs 候选 {c:.4}）",
            min_gain = p.min_gain
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{MIN_SAMPLES, Proposal, ProposalVerdict, evaluate_proposal, most_overridden_surface, patterns_by_surface};
    use crate::nt_store::{UiAction, UiEventRow};

    fn row(surface: &str, action: UiAction) -> UiEventRow {
        UiEventRow {
            at: "2026-10-15T00:00:00Z".to_owned(),
            actor: "human".to_owned(),
            surface_id: surface.to_owned(),
            action,
            detail: None,
        }
    }

    fn many(surface: &str, action: UiAction, n: usize) -> Vec<UiEventRow> {
        (0..n).map(|_| row(surface, action)).collect()
    }

    #[test]
    fn override_rate_needs_samples_no_hallucinated_rates() {
        // 2 次展示 1 次否决 ⇒ 样本不足 ⇒ None（不许编出 50%）。
        let mut ev = many("chat", UiAction::View, 2);
        ev.push(row("chat", UiAction::Override));
        let pats = patterns_by_surface(&ev);
        assert_eq!(pats.len(), 1);
        assert_eq!(pats[0].views, 2);
        assert_eq!(pats[0].overrides, 1);
        assert!(pats[0].override_rate().is_none(), "小样本不给数");
        assert!(most_overridden_surface(&pats).is_none());
    }

    #[test]
    fn most_overridden_picks_highest_risk_deterministically() {
        let mut ev = many("chat", UiAction::View, MIN_SAMPLES);
        ev.extend(many("chat", UiAction::Override, 2)); // 20%
        ev.extend(many("trace", UiAction::View, MIN_SAMPLES));
        ev.extend(many("trace", UiAction::Override, 5)); // 50%
        let pats = patterns_by_surface(&ev);
        let top = most_overridden_surface(&pats).expect("有结论");
        assert_eq!(top.surface_id, "trace");
        assert!((top.override_rate().expect("率") - 0.5).abs() < 1e-9);
    }

    #[test]
    fn evaluator_lands_real_gain_rolls_back_regression() {
        let land = Proposal {
            metric: "override_rate".to_owned(),
            baseline: Some(0.5),
            candidate: Some(0.3),
            min_gain: 0.1,
            higher_is_better: false,
        };
        assert_eq!(evaluate_proposal(&land), ProposalVerdict::Land);
        let regress = Proposal { candidate: Some(0.6), ..land.clone() };
        assert!(matches!(evaluate_proposal(&regress), ProposalVerdict::Rollback(_)));
        let thin = Proposal { candidate: Some(0.45), ..land.clone() };
        assert!(matches!(evaluate_proposal(&thin), ProposalVerdict::Rollback(_)), "增益不足即回滚");
    }

    #[test]
    fn evaluator_refuses_without_control() {
        let no_base = Proposal {
            metric: "m".to_owned(),
            baseline: None,
            candidate: Some(0.1),
            min_gain: 0.0,
            higher_is_better: true,
        };
        assert!(matches!(evaluate_proposal(&no_base), ProposalVerdict::Rollback(_)), "无基线不猜");
        let nan = Proposal {
            metric: "m".to_owned(),
            baseline: Some(f64::NAN),
            candidate: Some(0.1),
            min_gain: 0.0,
            higher_is_better: true,
        };
        assert!(matches!(evaluate_proposal(&nan), ProposalVerdict::Rollback(_)), "非有限数不猜");
    }

    /// S2 第一圈闭环演习（2026-10-15）：记→读→挖→裁全走生产 API。
    ///
    /// ⛔ 行为数据是演习合成的（有机流量尚未积累，标明此处）——
    /// 但行经 `log_ui_event` 生产校验、经 `list_ui_events` 真读、
    /// 经 `patterns_by_surface`/`most_overridden_surface` 真挖、
    /// 经 `evaluate_proposal` 真裁。演的是用户，练的是环：
    /// 环若连合成的退化都逮不住，有机流量来了也白搭。
    #[test]
    fn evolution_first_circle_drill() {
        use crate::nt_store::NeobotStore;
        let store = NeobotStore::open(":memory:").expect("内存库");
        // —— 基线期：chat 健康（12v1o≈8%），settings 高否决（12v6o=50%）。
        for _ in 0..12 {
            store.log_ui_event("human", "chat", UiAction::View, None).expect("记");
            store.log_ui_event("human", "settings", UiAction::View, None).expect("记");
        }
        store.log_ui_event("human", "chat", UiAction::Override, Some("o1")).expect("记");
        for i in 0..6 {
            store.log_ui_event("human", "settings", UiAction::Override, Some(&format!("o{i}"))).expect("记");
        }
        // —— 挖：圈出 settings。
        let mine = || -> (Vec<crate::nt_store::UiEventRow>, Vec<super::SurfacePattern>) {
            let ev = store.list_ui_events(None, 1000).expect("读");
            let pats = patterns_by_surface(&ev);
            (ev, pats)
        };
        let (_, pats) = mine();
        let top = most_overridden_surface(&pats).expect("圈出否决之王");
        assert_eq!(top.surface_id, "settings");
        let base = top.override_rate().expect("基线率");
        assert!((base - 0.5).abs() < 1e-9, "基线 50%");
        // —— 裁（好改版：否决率 50%→20%，增益 0.3 ≥ 0.1）⇒ Land。
        let good = Proposal {
            metric: "override_rate:settings".to_owned(),
            baseline: Some(base),
            candidate: Some(0.2),
            min_gain: 0.1,
            higher_is_better: false,
        };
        assert_eq!(evaluate_proposal(&good), ProposalVerdict::Land, "真增益即落盘");
        // —— 坏 rollout 演习：又添 8 次否决（改版把 settings 改崩了），
        // 重挖得率 14/12（一次展示多次否决，率可超 100%，口径一致即可比），
        // 拿它当“候选”去比基线 50% ⇒ 必须 Rollback。
        for i in 0..8 {
            store.log_ui_event("human", "settings", UiAction::Override, Some(&format!("bad{i}"))).expect("记坏");
        }
        let (_, pats2) = mine();
        let top2 = most_overridden_surface(&pats2).expect("仍圈出 settings");
        assert_eq!(top2.surface_id, "settings");
        let bad_rate = top2.override_rate().expect("坏率");
        assert!((bad_rate - 14.0 / 12.0).abs() < 1e-9, "坏率 14/12");
        let bad = Proposal {
            metric: "override_rate:settings".to_owned(),
            baseline: Some(base),
            candidate: Some(bad_rate),
            min_gain: 0.1,
            higher_is_better: false,
        };
        match evaluate_proposal(&bad) {
            ProposalVerdict::Rollback(reason) => {
                assert!(!reason.is_empty(), "回滚必须写清理由");
            }
            ProposalVerdict::Land => panic!("退化改版竟 Land，环瞎了"),
        }
    }
}
