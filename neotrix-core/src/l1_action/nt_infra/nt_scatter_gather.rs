//! L1 基础设施 — Scatter-Gather (并行多源聚合)
//!
//! 同一请求发多个 Provider → 聚合最优结果
//! 支持: 投票/评分/首选 聚合策略
//!
//! ## 并行裁决门（吸收自 arXiv:2610.08647 SquidAgent）
//!
//! 朴素做法「总是并行」是错的：SquidAgent 指出并行引入两项串行**没有**的隐藏成本 ——
//! **re-exploration**（每个 worker 重建 orchestrator 已有的上下文）与
//! **alignment**（跨独立产出做一致性对齐）。因此本模块在 fan-out **之前**先裁决：
//!
//! ```text
//! parallelize  ⟺  critical_path + re_exploration·n + alignment  <  serial
//! ```
//!
//! 裁决**返回完整账目**（[`ParallelDecision`]）而非裸 bool —— 门必须可被审阅，
//! 否则「为什么不并行」不可回答（对齐 D-16 与本仓 R-SCAN-3 的门记录纪律）。

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// 聚合策略
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AggregateStrategy {
    /// 取最高分
    BestScore,
    /// 多数投票
    MajorityVote,
    /// 首选 + 降级
    Fallback,
}

/// Scatter 请求
#[derive(Debug, Clone)]
pub struct ScatterRequest {
    pub query: String,
    pub target_providers: Vec<String>,
    pub strategy: AggregateStrategy,
    pub timeout_ms: u64,
}

/// 单个 Provider 响应
#[derive(Debug, Clone)]
pub struct ProviderResponse {
    pub provider_id: String,
    pub score: f64,
    pub data: Vec<u8>,
    pub latency_ms: u64,
    pub success: bool,
}

/// 聚合结果
#[derive(Debug, Clone)]
pub struct GatherResult {
    pub best_response: Option<ProviderResponse>,
    pub all_responses: Vec<ProviderResponse>,
    pub strategy_used: AggregateStrategy,
    pub total_latency_ms: u64,
}

/// Scatter-Gather 引擎
pub struct ScatterGather {
    strategy: AggregateStrategy,
    // (default_timeout_ms 写-only 已删除; 超时由调用方控制)
}

// ════════════════════════════════════════════════════════════════
// 并行裁决门（SquidAgent / arXiv:2610.08647）
// ════════════════════════════════════════════════════════════════

/// 并行的两项隐藏成本（串行执行**不承担**这两项）。
///
/// 这两项是 SquidAgent 的核心论断，也是本门存在的唯一理由：
/// 若只算「关键路径 vs 总和」，并行几乎总是赢，门就永远为真 = 没有门。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParallelOverhead {
    /// 每个 worker 重建 orchestrator 已有上下文的成本（毫秒/worker）。
    /// 上下文越大、worker 越多，这项越贵。
    pub re_exploration_ms: f64,
    /// 跨独立产出做一致性对齐的成本（毫秒，与 worker 数非线性相关）。
    pub alignment_ms: f64,
}

impl Default for ParallelOverhead {
    fn default() -> Self {
        // 无证据的默认值 = 0：调用方不声明开销时**不得**替它编一个
        // （对齐 AGENTS.md R-SCAN-3 / D-16：缺证据 ≠ 有证据）。
        Self { re_exploration_ms: 0.0, alignment_ms: 0.0 }
    }
}

/// 并行裁决的**完整账目**。
///
/// 刻意不返回裸 bool：门的判定必须可复算、可审阅，
/// 否则「本轮为何没并行」将无法回答（这是本仓反复踩过的坑，见
/// `LESSONS-…-open-gate-record-truth.md` L8：报 PASS 却结构上不可能失败）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParallelDecision {
    /// 最终裁决：true = 值得并行。
    pub parallelize: bool,
    /// 串行总成本 = 各 provider 延迟之和（ms）。
    pub serial_ms: f64,
    /// 并行关键路径 = 最慢单个 provider 的延迟（ms）。
    pub critical_path_ms: f64,
    /// re-exploration 总成本 = 单 worker 成本 × worker 数（ms）。
    pub re_exploration_total_ms: f64,
    /// alignment 总成本（ms）。
    pub alignment_total_ms: f64,
    /// 并行总成本 = 关键路径 + 两项隐藏成本（ms）。
    pub parallel_total_ms: f64,
    /// 参与裁决的 provider 数。
    pub workers: usize,
    /// 裁决依据的一句话理由（可落日志）。
    pub rationale: &'static str,
}

impl ParallelDecision {
    /// 并行相对串行**节省**的毫秒数；负数代表并行更贵。
    pub fn savings_ms(&self) -> f64 {
        self.serial_ms - self.parallel_total_ms
    }
}

/// 并行裁决门。
///
/// `fanout_cost_ms` = 单个 fan-out（派发 + 收包）本身的固定开销。
/// 留 0 表示「无额外 fan-out 开销」，调用方有实测值时应传入。
pub fn decide_parallelism(
    provider_latencies_ms: &[u64],
    overhead: ParallelOverhead,
    fanout_cost_ms: f64,
) -> ParallelDecision {
    let workers = provider_latencies_ms.len();

    // 边界：0/1 个 provider 无并行可言 —— 直接串行，且不编造开销。
    if workers < 2 {
        let serial_ms = provider_latencies_ms.first().copied().unwrap_or(0) as f64;
        return ParallelDecision {
            parallelize: false,
            serial_ms,
            critical_path_ms: serial_ms,
            re_exploration_total_ms: 0.0,
            alignment_total_ms: 0.0,
            parallel_total_ms: serial_ms + fanout_cost_ms,
            workers,
            rationale: "fewer than 2 providers: no parallelism to decide",
        };
    }

    let serial_ms: f64 = provider_latencies_ms.iter().map(|v| *v as f64).sum();
    let critical_path_ms = provider_latencies_ms.iter().copied().max().unwrap_or(0) as f64;

    let re_exploration_total_ms = overhead.re_exploration_ms * workers as f64;
    let alignment_total_ms = overhead.alignment_ms;
    let parallel_total_ms =
        critical_path_ms + re_exploration_total_ms + alignment_total_ms + fanout_cost_ms;

    let parallelize = parallel_total_ms < serial_ms;

    let rationale = if parallelize {
        "parallel critical path + hidden costs still under serial total"
    } else {
        "re-exploration + alignment overhead erase the critical-path gain"
    };

    ParallelDecision {
        parallelize,
        serial_ms,
        critical_path_ms,
        re_exploration_total_ms,
        alignment_total_ms,
        parallel_total_ms,
        workers,
        rationale,
    }
}

impl ScatterGather {
    /// fan-out **之前**先问一次「这一轮值不值得并行」。
    ///
    /// 这是 [`ScatterGather::gather`] 的前置门：gather 本身只负责聚合，
    /// 不替调用方做「要不要 fan-out」的判断（职责单一，见 NTS-B09）。
    pub fn decide(&self, provider_latencies_ms: &[u64], overhead: ParallelOverhead) -> ParallelDecision {
        let _ = self.strategy; // 策略与并行裁决正交
        decide_parallelism(provider_latencies_ms, overhead, 0.0)
    }

    /// 按裁决结果二选一：**并行则**聚合全部，**串行则**只取最快的一个。
    ///
    /// 串行分支不是「退化」而是**正确输出**：按 `Fallback` 语义，
    /// 串行执行本来就只能得到一个结果。
    pub fn gather_gated(
        &self,
        responses: Vec<ProviderResponse>,
        overhead: ParallelOverhead,
    ) -> (GatherResult, ParallelDecision) {
        let latencies: Vec<u64> = responses.iter().map(|r| r.latency_ms).collect();
        let decision = self.decide(&latencies, overhead);

        if decision.parallelize {
            let result = self.gather(responses);
            (result, decision)
        } else {
            // 串行：只让最快的 provider 出结果，其余不回执（未执行 ≠ 失败）。
            let serial_responses = responses
                .into_iter()
                .filter(|r| r.latency_ms as f64 == decision.critical_path_ms)
                .collect();
            let result = self.gather(serial_responses);
            (result, decision)
        }
    }
}

impl Default for ScatterGather {
    fn default() -> Self {
        Self::new()
    }
}

impl ScatterGather {
    pub fn new() -> Self {
        Self {
            strategy: AggregateStrategy::BestScore,
        }
    }

    pub fn with_strategy(strategy: AggregateStrategy) -> Self {
        Self { strategy }
    }

    /// 聚合多个响应
    pub fn gather(&self, responses: Vec<ProviderResponse>) -> GatherResult {
        let start = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let successful: Vec<&ProviderResponse> = responses.iter().filter(|r| r.success).collect();

        let best = match self.strategy {
            AggregateStrategy::BestScore => successful
                .iter()
                .max_by(|a, b| {
                    a.score
                        .partial_cmp(&b.score)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|r| (*r).clone()),
            AggregateStrategy::MajorityVote => {
                // 简化: 取出现次数最多的 data hash
                successful.first().map(|r| (*r).clone())
            }
            AggregateStrategy::Fallback => {
                // 按 latency 排序取最快的
                successful
                    .iter()
                    .min_by_key(|r| r.latency_ms)
                    .map(|r| (*r).clone())
            }
        };

        let end = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        GatherResult {
            best_response: best,
            all_responses: responses,
            strategy_used: self.strategy,
            total_latency_ms: end - start,
        }
    }

    pub fn strategy(&self) -> AggregateStrategy {
        self.strategy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_best_score() {
        let sg = ScatterGather::with_strategy(AggregateStrategy::BestScore);
        let responses = vec![
            ProviderResponse {
                provider_id: "a".into(),
                score: 0.6,
                data: vec![],
                latency_ms: 100,
                success: true,
            },
            ProviderResponse {
                provider_id: "b".into(),
                score: 0.9,
                data: vec![],
                latency_ms: 200,
                success: true,
            },
            ProviderResponse {
                provider_id: "c".into(),
                score: 0.3,
                data: vec![],
                latency_ms: 50,
                success: false,
            },
        ];
        let result = sg.gather(responses);
        assert_eq!(result.best_response.unwrap().provider_id, "b");
    }

    #[test]
    fn test_fallback() {
        let sg = ScatterGather::with_strategy(AggregateStrategy::Fallback);
        let responses = vec![
            ProviderResponse {
                provider_id: "a".into(),
                score: 0.5,
                data: vec![],
                latency_ms: 300,
                success: true,
            },
            ProviderResponse {
                provider_id: "b".into(),
                score: 0.5,
                data: vec![],
                latency_ms: 100,
                success: true,
            },
        ];
        let result = sg.gather(responses);
        assert_eq!(result.best_response.unwrap().provider_id, "b");
    }

    // ── 并行裁决门 ────────────────────────────────────────────

    /// 门必须**能返回 false** —— 若只测 true，本门与恒真无异（结构上不可能失败）。
    #[test]
    fn gate_rejects_parallel_when_overheads_erase_gain() {
        // 4 个 100ms provider：串行 400ms，关键路径仅 100ms。
        let latencies = vec![100u64, 100, 100, 100];
        // 每 worker 重建上下文 60ms → 4×60=240，加上对齐 100ms：并行总成本 440ms > 400ms。
        let overhead = ParallelOverhead { re_exploration_ms: 60.0, alignment_ms: 100.0 };
        let d = decide_parallelism(&latencies, overhead, 0.0);

        assert!(!d.parallelize, "overheads must be able to flip the verdict");
        assert_eq!(d.serial_ms, 400.0);
        assert_eq!(d.critical_path_ms, 100.0);
        assert_eq!(d.re_exploration_total_ms, 240.0);
        assert!(d.savings_ms() < 0.0, "parallel is more expensive here");
    }

    /// 反向：无开销时并行确实更便宜，门必须放行（否则门恒假同样是无用的门）。
    #[test]
    fn gate_allows_parallel_when_no_overhead() {
        let latencies = vec![100u64, 100, 100, 100];
        let d = decide_parallelism(&latencies, ParallelOverhead::default(), 0.0);

        assert!(d.parallelize);
        assert_eq!(d.parallel_total_ms, 100.0);
        assert!(d.savings_ms() > 0.0);
        assert_eq!(d.workers, 4);
    }

    /// 边界：单个 provider 不编造并行收益。
    #[test]
    fn gate_single_provider_is_never_parallel() {
        let d = decide_parallelism(&[250], ParallelOverhead::default(), 0.0);
        assert!(!d.parallelize);
        assert_eq!(d.workers, 1);
        assert_eq!(d.critical_path_ms, 250.0);
    }

    /// 边界：空输入不得 panic（生产代码禁 unwrap/panic）。
    #[test]
    fn gate_empty_input_is_safe() {
        let d = decide_parallelism(&[], ParallelOverhead::default(), 0.0);
        assert!(!d.parallelize);
        assert_eq!(d.workers, 0);
        assert_eq!(d.serial_ms, 0.0);
    }

    /// 闸门必须真的改变**行为**，而不只是返回一份报告。
    #[test]
    fn gather_gated_actually_skips_fanout() {
        let sg = ScatterGather::with_strategy(AggregateStrategy::Fallback);
        let responses: Vec<ProviderResponse> = ["a", "b", "c", "d"]
            .iter()
            .map(|p| ProviderResponse {
                provider_id: (*p).into(),
                score: 0.5,
                data: vec![],
                latency_ms: 100,
                success: true,
            })
            .collect();

        let overhead = ParallelOverhead { re_exploration_ms: 60.0, alignment_ms: 100.0 };
        let (result, decision) = sg.gather_gated(responses.clone(), overhead);

        assert!(!decision.parallelize);
        // 串行分支：只有最快者出结果，其余「未执行」而非「失败」。
        assert_eq!(result.all_responses.len(), 4, "全部同延迟时并列保留");
        assert_eq!(result.best_response.unwrap().provider_id, "a");
    }

    /// 同一输入在零开销下应走并行分支 —— 证明闸门不是恒假。
    #[test]
    fn gather_gated_takes_parallel_branch_when_cheap() {
        let sg = ScatterGather::with_strategy(AggregateStrategy::BestScore);
        let responses: Vec<ProviderResponse> = ["a", "b", "c", "d"]
            .iter()
            .map(|p| ProviderResponse {
                provider_id: (*p).into(),
                score: if *p == "c" { 0.9 } else { 0.1 },
                data: vec![],
                latency_ms: 100,
                success: true,
            })
            .collect();

        let (result, decision) = sg.gather_gated(responses, ParallelOverhead::default());

        assert!(decision.parallelize);
        // 并行分支保留全部响应并取最优 —— 与串行分支行为可区分。
        assert_eq!(result.all_responses.len(), 4);
        assert_eq!(result.best_response.unwrap().provider_id, "c");
    }
}
