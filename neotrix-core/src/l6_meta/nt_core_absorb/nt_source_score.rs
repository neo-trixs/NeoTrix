//! # 外部源多因子评分 (Source Multi-Factor Scoring)
//!
//! 回答一个具体问题：**在一批候选外部源里，先读哪个。**
//!
//! ## 来源与「取形状不取数字」
//!
//! 机制形状取自 `wanvfx/ProxyNodeHub`（MIT）`core/GitHubAnalyzer.cs:79-118` 的
//! `CalculateScore`。⛔ **刻意不取它的权重与措辞**：那是**代理节点**这一具体领域的
//! 调参（提交频率 35 / 均匀度 15 / 隐蔽度 −10~+5），照搬即语义污染。
//! 取的是四条**形状**：
//!
//! 1. **多因子 + 负分项**：总分不只是「加分之和」，还含一个可正可负的项。
//! 2. **实证参与计分，而不是前置门**：未核实的源照样能被排序，只是分低 ——
//!    这样「潜力高但未核实」与「已核实」是**可比较的两个数**，而不是二元的取舍。
//! 3. **均匀度按「窗口内有更新的天数」算，不按提交条数** —— 条数可以被一次批量提交刷高。
//! 4. **自动化是加分项**：自动更新的源在维护者离开后仍会活着。
//!
//! ## 为什么「不起眼」要加分
//!
//! 负分项（[`ScoreBreakdown::conspicuity`]）给**高人气**扣分。这不是反直觉的洁癖：
//! 对「吸收候选」而言，名气大的往往是综述/教程/导航站，而**机制在冷门处**。
//! 把它做成**软负分**而非硬性排除，是为了不把「大仓里确有新机制」的情况一刀切掉。
//!
//! ## 分工：信号从哪来
//!
//! ⛔ 本模块**不联网、不克隆、不读磁盘** —— 它只对调用方填好的 [`SourceSignals`] 做纯函数评分。
//! 采集由 `scripts/ops/nt_absorption_ranked.py` 负责（GitHub REST API + 条件请求），
//! 输出 JSON 交给 `nt-source-score` 二进制或直接调用本模块。
//! 这样「信号从哪来」可以换采集器而不动评分语义 —— 也让评分可被穷举测试。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// 更新是否由自动化产生。
///
/// 取值与 ProxyNodeHub 的 `DetectProcessingType` 同形（自动 / 人工 / 混合 / 无），
/// 但判定方式由采集侧决定（提交者名/邮箱模式、消息里的 `[bot]`、工作流文件存在性）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Automation {
    /// 采集不到提交信息。
    #[default]
    Unknown,
    /// 全是人写的 —— 维护者离开即停止。
    Human,
    /// 全自动 —— 维护者离开仍继续。
    Automated,
    /// 混合：既有自动也有人工介入（最常见的健康形态）。
    Mixed,
}

impl Automation {
    pub fn label(&self) -> &'static str {
        match self {
            Automation::Unknown => "unknown",
            Automation::Human => "human",
            Automation::Automated => "automated",
            Automation::Mixed => "mixed",
        }
    }
}

/// 一个候选外部源的**可观测信号**（不含评分）。
///
/// 全部字段都有 `serde(default)` ⇒ 采集侧可以只填它能拿到的部分，
/// 拿不到的按「最保守」取值（`0` / `Unknown`），而不是让整批解析失败。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceSignals {
    /// 候选源标识（仓 `owner/name` 或 URL）。
    pub source_id: String,
    /// 观测窗口长度（天）。用于把提交速率归一化，避免窗口大小影响评分。
    pub window_days: u32,
    /// 窗口内提交数。
    pub commits_in_window: u32,
    /// 窗口内**有提交的天数**（distinct day）—— 均匀度用这个，不用提交条数。
    pub active_days: u32,
    /// 距今多少天没有更新。
    pub days_since_update: u32,
    pub automation: Automation,
    /// 是否已实证核实（许可已确认 + 内容已读/编译过）。
    pub verified: bool,
    /// 规模信号（文件数 / 条目数 / 提交总数，取其一即可，口径由采集侧固定）。
    pub artifact_count: u32,
    /// 人气信号（stars / forks 之类，越高越「起眼」）。
    pub popularity: u32,
}

impl Default for SourceSignals {
    fn default() -> Self {
        Self {
            source_id: String::new(),
            window_days: 30,
            commits_in_window: 0,
            active_days: 0,
            days_since_update: 0,
            automation: Automation::Unknown,
            verified: false,
            artifact_count: 0,
            popularity: 0,
        }
    }
}

impl SourceSignals {
    /// 构造一个「最小可用」信号集（测试与手工录入用）。
    pub fn new(source_id: impl Into<String>) -> Self {
        Self {
            source_id: source_id.into(),
            ..Default::default()
        }
    }

    /// 提交速率（次/天）。窗口为 0 时返回 0，而不是 `inf`。
    pub fn commits_per_day(&self) -> f64 {
        if self.window_days == 0 {
            return 0.0;
        }
        self.commits_in_window as f64 / self.window_days as f64
    }

    /// 活跃天数占比 `[0,1]`（窗口为 0 时为 0）。
    pub fn active_day_ratio(&self) -> f64 {
        if self.window_days == 0 {
            return 0.0;
        }
        (self.active_days as f64 / self.window_days as f64).clamp(0.0, 1.0)
    }
}

/// 评分策略 —— **所有阈值与权重的单一真源**（policy-as-data）。
///
/// 与 `goal_loop/commit_gate.rs::CommitPolicy` 同惯例：阈值集中在结构体，
/// 改一处即全仓生效，门与文档引用它而不各自内联数字。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScorePolicy {
    pub frequency_weight: u32,
    /// 提交速率的饱和点（次/天）。达到即满分。
    pub per_day_saturation: f64,
    pub evenness_weight: u32,
    pub freshness_weight: u32,
    pub automation_weight: u32,
    /// **实证**的权重 —— 刻意是评分项而非前置门。
    pub verification_weight: u32,
    pub scale_weight: u32,
    /// 人气负分项的最坏扣分（正数，实际以负值参与求和）。
    pub conspicuity_max_penalty: u32,
    /// 人气低于此值给**正**分（冷门加分上限）。
    pub conspicuity_max_bonus: u32,
}

impl Default for ScorePolicy {
    fn default() -> Self {
        Self {
            frequency_weight: 30,
            per_day_saturation: 0.5, // ≈每周 2 次提交
            evenness_weight: 20,
            freshness_weight: 20,
            automation_weight: 10,
            verification_weight: 15,
            scale_weight: 5,
            conspicuity_max_penalty: 15,
            conspicuity_max_bonus: 5,
        }
    }
}

impl ScorePolicy {
    /// 正向分项之和（不含人气项）。
    pub fn positive_total(&self) -> u32 {
        self.frequency_weight
            + self.evenness_weight
            + self.freshness_weight
            + self.automation_weight
            + self.verification_weight
            + self.scale_weight
    }
}

/// 分项得分 —— 保留每一项，便于解释「为什么这个源排第一」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub frequency: u32,
    pub evenness: u32,
    pub freshness: u32,
    pub automation: u32,
    pub verification: u32,
    pub scale: u32,
    /// **可正可负**：人气越高越可能为负。
    pub conspicuity: i32,
}

impl ScoreBreakdown {
    /// 求和后夹紧到 `[0,100]`。
    ///
    /// 正向分项之和恰为 100，故未夹紧时总分落在 `[100 − max_penalty, 100 + max_bonus]`，
    /// **必须夹紧** —— 否则「每个因子都满分」的源能拿到 105，而排序里出现 >100 的分数
    /// 会让下游按「满分 100」理解的判读出错。
    pub fn total(&self) -> u32 {
        let raw = self.frequency as i64
            + self.evenness as i64
            + self.freshness as i64
            + self.automation as i64
            + self.verification as i64
            + self.scale as i64
            + self.conspicuity as i64;
        raw.clamp(0, 100) as u32
    }

    /// 拿到过负分的项数（用于诊断「是被人气拖下去的还是本来就弱」）。
    pub fn negative_components(&self) -> usize {
        usize::from(self.conspicuity < 0)
    }
}

/// 一个候选源的评分结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceScore {
    pub source_id: String,
    pub total: u32,
    pub breakdown: ScoreBreakdown,
}

impl SourceScore {
    /// 人可读一行。
    pub fn summary(&self) -> String {
        let b = &self.breakdown;
        format!(
            "{:>3}  {:<40} freq={} even={} fresh={} auto={} ver={} scale={} pop={:+}",
            self.total,
            self.source_id,
            b.frequency,
            b.evenness,
            b.freshness,
            b.automation,
            b.verification,
            b.scale,
            b.conspicuity
        )
    }
}

/// 新鲜度分档（天 → 分，线性于「对数友好」的阶梯）。
///
/// 用阶梯而非线性：天数与「还活着没有」的关系是对数式的 ——
/// 今天更新 vs 3 天前差别巨大，30 天前 vs 33 天前几乎无差别。
fn freshness_score(days: u32, weight: u32) -> u32 {
    let ratio = match days {
        0 => 1.0,
        1..=2 => 0.80,
        3..=6 => 0.60,
        7..=13 => 0.40,
        14..=29 => 0.20,
        30..=89 => 0.07,
        _ => 0.0,
    };
    (weight as f64 * ratio).round() as u32
}

/// 人气项：**低人气加分，高人气扣分**。
fn conspicuity_score(popularity: u32, policy: &ScorePolicy) -> i32 {
    let (bonus, penalty) = (
        policy.conspicuity_max_bonus,
        policy.conspicuity_max_penalty,
    );
    let value = match popularity {
        0..=49 => bonus as i32,
        50..=199 => (bonus as f64 * 0.6).round() as i32,
        200..=999 => 0,
        1_000..=4_999 => -(penalty as f64 / 3.0).round() as i32,
        _ => -(penalty as i32),
    };
    value.clamp(-(penalty as i32), bonus as i32)
}

/// 纯函数评分：信号 + 策略 → 分项 + 总分。
pub fn score(signals: &SourceSignals, policy: &ScorePolicy) -> SourceScore {
    let frequency = if policy.per_day_saturation <= 0.0 {
        0
    } else {
        let ratio = (signals.commits_per_day() / policy.per_day_saturation)
            .clamp(0.0, 1.0);
        (policy.frequency_weight as f64 * ratio).round() as u32
    };

    // 均匀度用**活跃天数占比**，不用提交条数 —— 条数可被一次批量提交刷高。
    let evenness =
        (policy.evenness_weight as f64 * signals.active_day_ratio()).round() as u32;

    let freshness = freshness_score(signals.days_since_update, policy.freshness_weight);

    // 自动化 = 可持续性：维护者离开后是否还会更新。
    let automation = match signals.automation {
        Automation::Automated => policy.automation_weight,
        Automation::Mixed => (policy.automation_weight as f64 * 0.6).round() as u32,
        Automation::Human => (policy.automation_weight as f64 * 0.3).round() as u32,
        Automation::Unknown => 0,
    };

    // 实证是**评分项**，不是前置门：未核实仍可被排序，只是分低。
    let verification = if signals.verified {
        policy.verification_weight
    } else {
        0
    };

    let scale = match signals.artifact_count {
        0 => 0,
        1..=9 => (policy.scale_weight as f64 * 0.2).round() as u32,
        10..=49 => (policy.scale_weight as f64 * 0.6).round() as u32,
        _ => policy.scale_weight,
    };

    let breakdown = ScoreBreakdown {
        frequency,
        evenness,
        freshness,
        automation,
        verification,
        scale,
        conspicuity: conspicuity_score(signals.popularity, policy),
    };

    SourceScore {
        source_id: signals.source_id.clone(),
        total: breakdown.total(),
        breakdown,
    }
}

/// 批量评分并按 **总分降序** 排名。
///
/// 同分时按 `source_id` **升序**打破平局 ⇒ 排名是确定的、可测的、
/// 且不依赖输入顺序（同分项不会因为谁先被遍历而互换名次）。
pub fn rank(signals: &[SourceSignals], policy: &ScorePolicy) -> Vec<SourceScore> {
    let mut out: Vec<SourceScore> = signals.iter().map(|s| score(s, policy)).collect();
    out.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.source_id.cmp(&b.source_id)));
    out
}

/// 人气扣分最狠、其余因子全满时的分数 —— 用于判断负分项的量级是否合理。
pub fn worst_case_with_max_popularity(policy: &ScorePolicy) -> u32 {
    let signals = SourceSignals {
        source_id: "worst-case".into(),
        window_days: 30,
        commits_in_window: 30_000,
        active_days: 30,
        days_since_update: 0,
        automation: Automation::Automated,
        verified: true,
        artifact_count: 10_000,
        popularity: 100_000,
    };
    score(&signals, policy).total
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> ScorePolicy {
        ScorePolicy::default()
    }

    /// 一个各方面都好的源（用于对照基准）。
    fn strong(id: &str) -> SourceSignals {
        SourceSignals {
            source_id: id.into(),
            window_days: 30,
            commits_in_window: 20, // ≈0.67/day ⇒ 频率满分
            active_days: 24,
            days_since_update: 0,
            automation: Automation::Automated,
            verified: true,
            artifact_count: 120,
            popularity: 30, // 冷门 ⇒ 人气加分
        }
    }

    #[test]
    fn strong_source_scores_high() {
        let s = score(&strong("a/b"), &policy());
        assert!(s.total >= 90, "{}\n{}", s.total, s.summary());
        assert_eq!(s.breakdown.frequency, 30, "rate saturates at 0.5/day");
    }

    #[test]
    fn total_is_clamped_to_100_even_when_all_factors_max() {
        // 正向分项之和恰为 100；没有夹紧就会出现 >100 的「满分」。
        let p = policy();
        assert_eq!(p.positive_total(), 100, "policy must sum to 100");
        let s = score(&strong("a/b"), &p);
        assert!(s.total <= 100, "got {}", s.total);
    }

    #[test]
    fn popularity_is_a_negative_component() {
        let mut cold = strong("cold");
        cold.popularity = 10;
        let mut hot = strong("hot");
        hot.popularity = 20_000;
        let a = score(&cold, &policy());
        let b = score(&hot, &policy());
        assert!(a.breakdown.conspicuity > 0, "cold repos earn a bonus");
        assert!(b.breakdown.conspicuity < 0, "famous repos pay");
        assert_eq!(b.breakdown.negative_components(), 1);
        assert!(a.total > b.total, "a low-profile source should outrank a famous one");
    }

    #[test]
    fn verification_is_a_scored_term_not_a_gate() {
        let mut unverified = strong("u");
        unverified.verified = false;
        let s = score(&unverified, &policy());
        assert_eq!(s.breakdown.verification, 0);
        assert!(
            s.total > 0,
            "an unverified source must still be rankable, just lower"
        );
        assert!(s.total < 100);
    }

    #[test]
    fn evenness_uses_active_days_not_commit_count() {
        // 一次批量提交：提交条数高，但只活跃 1 天 ⇒ 均匀度必须低。
        let burst = SourceSignals {
            source_id: "burst".into(),
            window_days: 30,
            commits_in_window: 20,
            active_days: 1,
            ..strong("burst")
        };
        let s = score(&burst, &policy());
        assert_eq!(s.breakdown.evenness, 1, "1/30 of the weight");
        assert!(
            s.breakdown.frequency > s.breakdown.evenness,
            "bursts buy frequency but not durability"
        );
    }

    #[test]
    fn zero_window_does_not_divide_by_zero() {
        let mut sig = strong("z");
        sig.window_days = 0;
        assert_eq!(sig.commits_per_day(), 0.0);
        assert_eq!(sig.active_day_ratio(), 0.0);
        let s = score(&sig, &policy());
        assert_eq!(s.breakdown.frequency, 0);
        assert_eq!(s.breakdown.evenness, 0);
    }

    #[test]
    fn active_days_cannot_exceed_window() {
        let mut sig = strong("over");
        sig.active_days = 999;
        assert_eq!(sig.active_day_ratio(), 1.0);
        assert_eq!(score(&sig, &policy()).breakdown.evenness, 20);
    }

    #[test]
    fn automation_ranking_is_ordered_by_sustainability() {
        let base = score(&strong("a"), &policy()).breakdown.automation;
        let mut human = strong("a");
        human.automation = Automation::Human;
        let mut mixed = strong("a");
        mixed.automation = Automation::Mixed;
        let mut unknown = strong("a");
        unknown.automation = Automation::Unknown;
        assert_eq!(score(&unknown, &policy()).breakdown.automation, 0);
        assert!(score(&human, &policy()).breakdown.automation < base);
        assert!(score(&mixed, &policy()).breakdown.automation > score(&human, &policy()).breakdown.automation);
        assert!(score(&mixed, &policy()).breakdown.automation < base);
    }

    #[test]
    fn freshness_decays_and_floors_at_zero() {
        let mut sig = strong("f");
        sig.days_since_update = 0;
        let now = score(&sig, &policy()).breakdown.freshness;
        sig.days_since_update = 7;
        let week = score(&sig, &policy()).breakdown.freshness;
        sig.days_since_update = 400;
        let ancient = score(&sig, &policy()).breakdown.freshness;
        assert_eq!(now, 20);
        assert!(week < now && week > 0);
        assert_eq!(ancient, 0);
    }

    #[test]
    fn conspicuity_is_bounded_by_policy() {
        let p = policy();
        for pop in [0u32, 10, 100, 500, 2_000, 9_999, 1_000_000] {
            let mut sig = strong("p");
            sig.popularity = pop;
            let c = score(&sig, &p).breakdown.conspicuity;
            assert!(
                c >= -(p.conspicuity_max_penalty as i32) && c <= p.conspicuity_max_bonus as i32,
                "pop {} gave {}",
                pop,
                c
            );
        }
    }

    #[test]
    fn worst_case_stays_inside_the_scale() {
        let t = worst_case_with_max_popularity(&policy());
        assert!(t <= 100, "got {}", t);
    }

    #[test]
    fn rank_is_sorted_and_deterministic_on_ties() {
        let signals = vec![
            SourceSignals { popularity: 20_000, ..strong("zzz/last") },
            strong("aaa/first"),
            strong("mmm/mid"),
        ];
        let ranked = rank(&signals, &policy());
        assert_eq!(ranked.len(), 3);
        for w in ranked.windows(2) {
            assert!(
                w[0].total >= w[1].total,
                "not sorted: {} then {}",
                w[0].total,
                w[1].total
            );
        }
        // 同分项必须按 id 升序，且**与输入顺序无关**。
        let mut shuffled = vec![signals[2].clone(), signals[1].clone(), signals[0].clone()];
        shuffled.reverse();
        let a: Vec<String> = ranked.iter().map(|s| s.source_id.clone()).collect();
        let b: Vec<String> = rank(&shuffled, &policy())
            .iter()
            .map(|s| s.source_id.clone())
            .collect();
        assert_eq!(a, b, "ranking must not depend on input order");
    }

    #[test]
    fn empty_input_ranks_to_empty() {
        assert!(rank(&[], &policy()).is_empty());
    }

    #[test]
    fn signals_roundtrip_through_json_and_tolerates_partials() {
        let s = strong("owner/repo");
        let json = serde_json::to_string(&s).expect("serialize");
        let back: SourceSignals = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, s);

        // 采集侧只填一部分字段 ⇒ 必须能解析，且缺失项取默认值而不是报错。
        let partial: SourceSignals =
            serde_json::from_str(r#"{"source_id":"x/y"}"#).expect("partial parse");
        assert_eq!(partial.source_id, "x/y");
        assert_eq!(partial.window_days, 30);
        assert_eq!(partial.automation, Automation::Unknown);
        assert!(!partial.verified);
    }

    #[test]
    fn score_and_policy_roundtrip_through_json() {
        let p = policy();
        let s = score(&strong("a/b"), &p);
        let json = serde_json::to_string(&s).expect("serialize score");
        let back: SourceScore = serde_json::from_str(&json).expect("deserialize score");
        assert_eq!(back, s);
        let pj = serde_json::to_string(&p).expect("serialize policy");
        let pb: ScorePolicy = serde_json::from_str(&pj).expect("deserialize policy");
        assert_eq!(pb, p);
    }

    #[test]
    fn summary_mentions_id_and_total() {
        let line = score(&strong("owner/repo"), &policy()).summary();
        assert!(line.contains("owner/repo"), "{}", line);
        assert!(line.contains("pop="), "{}", line);
    }
}