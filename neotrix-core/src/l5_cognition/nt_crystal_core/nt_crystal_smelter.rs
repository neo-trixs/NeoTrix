//! # nt_crystal_smelter — 外部源 × 大模型对话 → 晶体熔炼连续回路
//!
//! 用户指令：不停获取外部所有数据源 + 不停和大模型对话 + 熔炼晶体核心能力。
//!
//! ```text
//! 外部源 (fetch) ──▶ 逐条 goal ──▶ NtInnerLoop::drive (LLM 问答 + 人类回灌 + 对话蒸馏)
//!                                        │
//!                                        ▼
//!                              熔炼结算：MoltScan dry-run + NewbornGate + QuantMonitor
//!                                        │
//!                                        ▼
//!                              ack 已消费 id → 下一轮 (bin 负责节拍/落盘/无限循环)
//! ```
//!
//! 分层律：
//! - 本文件是**内核**（`l5_cognition/nt_crystal_core`）：只用同层内核符号
//!   （`CrystalCore` / 任务融合 / 对话窗口 / 晶体更新四模块），⛔ 禁止引用
//!   插件子树（内核→插件是门禁红线，见顶层 mod.rs 方向律）。
//! - 外部拉取与 LLM/人类全部经 trait 注入：内核纯内存、无 IO、无锁、无 unsafe。
//! - 有限原语：`run_once` 单轮 + `drive` N 轮；**无限循环只在 bin 里**
//!   （内核永不 `loop {}`，可测、可停、fail-closed）。
//!
//! # Safety
//! - 纯内存 + trait 注入，无 IO、无锁、无 unsafe (R-P1)。
//! - 生产代码无 `unwrap/expect/panic`；浮点排序用
//!   `partial_cmp().unwrap_or(Equal)`（与 task_fusion 同口径）。

use super::CrystalCore;
use super::nt_crystal_dialogue::{NtHumanChannel, NtInnerLoop, NtLoopStatus};
use super::nt_crystal_renew::{MoltScan, NewbornGate, NewbornVerdict, QuantLevel, QuantMonitor};
use super::nt_crystal_task_fusion::{NtLlmAsk, NtTaskLoopConfig};

// ============================================================================
// 外部源抽象
// ============================================================================

/// 归一化外部条目 — 所有数据源（crawl 队列 / HF / KB / pending）在 bin 侧
/// 洗成这个形状，内核只认这个形状（与 ingestion 的归一思想同源，不复用
/// 插件类型以守住内核→插件方向律）。
#[derive(Debug, Clone)]
pub struct NtExternalItem {
    /// 去重键（bin 侧按此 ack；空 id 由 smelter 按文本哈希补）。
    pub id: String,
    /// 来源标签：`crawl_queue` / `hf-dataset` / `kb_pattern` / `pending` …
    pub source: String,
    /// 领域（直通经验层 domain）。
    pub domain: String,
    /// 正文（即本轮 goal 原料）。
    pub text: String,
}

impl NtExternalItem {
    pub fn new(
        id: impl Into<String>,
        source: impl Into<String>,
        domain: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            domain: domain.into(),
            text: text.into(),
        }
    }
}

/// 外部拉取抽象：同步 trait（与 `NtLlmAsk` 同形）。
/// `fetch` 返回至多 `budget` 条；`ack` 确认已消费（默认空实现＝不删源，
/// bin 侧用内存去重守幂等，避免删掉他窗正在写的队尾）。
pub trait NtExternalFetch: Send + Sync {
    fn fetch(&self, budget: usize) -> Vec<NtExternalItem>;
    fn ack(&self, _ids: &[String]) {}
}

// ============================================================================
// 配置与报告
// ============================================================================

/// 熔炼配置。
#[derive(Debug, Clone)]
pub struct NtSmelterConfig {
    /// 任务闭环配置（原样透传给每条 goal 的 `NtInnerLoop`）。
    pub task: NtTaskLoopConfig,
    /// 每条 goal 的人机最大轮次。
    pub max_rounds: usize,
    /// 每轮最多消费条数（0/过大一律钳到 1..=32）。
    pub batch_limit: usize,
    /// 蜕皮 floor（quality/confidence < floor 即弱记忆，dry-run 只报不删）。
    pub molt_floor: f64,
    /// 新生 floor（新颖度 ≥ floor 才开槽）。
    pub newborn_floor: f64,
    /// 新生 cap（存活槽上限，满则拒收）。
    pub newborn_cap: usize,
}

impl Default for NtSmelterConfig {
    fn default() -> Self {
        Self {
            task: NtTaskLoopConfig::default(),
            max_rounds: 3,
            batch_limit: 4,
            molt_floor: 0.3,
            newborn_floor: 0.5,
            newborn_cap: 8,
        }
    }
}

impl NtSmelterConfig {
    fn batch(&self) -> usize {
        self.batch_limit.clamp(1, 32)
    }
    fn rounds(&self) -> usize {
        self.max_rounds.clamp(1, 10)
    }
}

/// 单轮熔炼报告（纯数据，可序列化打点）。
#[derive(Debug, Clone)]
pub struct NtSmelterReport {
    /// 本 smelter 的轮次（从 1 起）。
    pub cycle: u64,
    /// 拉取条数（含空文本）。
    pub fetched: usize,
    /// 实际进 LLM 对话条数（空文本跳过）。
    pub processed: usize,
    pub converged: usize,
    pub stalled: usize,
    pub max_rounds_hit: usize,
    /// 本轮知识层增量（drive 内蒸馏已落内存，此处按差值诚实计量）。
    pub added_patterns: usize,
    pub added_contradictions: usize,
    /// 蜕皮 dry-run 候选数（未删任何东西）。
    pub molt_candidates: usize,
    /// 最弱候选 id（空＝无候选）。
    pub molt_top: String,
    /// 新生开槽数（advisory，只报不建）。
    pub newborn_admits: usize,
    /// 本轮漂移等级（`1 - 平均融合置信` 经迟滞 monitor）。
    pub quant_level: QuantLevel,
    pub drift_flipped: bool,
    /// 本轮是否空转（无新条目）。
    pub idle: bool,
}

// ============================================================================
// 熔炼器
// ============================================================================

/// 连续熔炼器：持有 `QuantMonitor` 跨轮防抖 + 轮次计数。
pub struct NtSmelter {
    config: NtSmelterConfig,
    monitor: QuantMonitor,
    cycle: u64,
}

impl NtSmelter {
    pub fn new(config: NtSmelterConfig) -> Self {
        Self {
            config,
            monitor: QuantMonitor::new(0.05),
            cycle: 0,
        }
    }

    pub fn config(&self) -> &NtSmelterConfig {
        &self.config
    }

    pub fn cycle(&self) -> u64 {
        self.cycle
    }

    pub fn quant_level(&self) -> QuantLevel {
        self.monitor.level()
    }

    /// 单轮：拉取一批 → 逐条对话熔炼 → 结算（蜕皮/新生/漂移）→ ack。
    /// 只写内存；落盘由调用方 `NtInnerLoop::persist` 显式触发。
    pub fn run_once(
        &mut self,
        core: &mut CrystalCore,
        fetch: &dyn NtExternalFetch,
        llm: &dyn NtLlmAsk,
        human: &dyn NtHumanChannel,
    ) -> NtSmelterReport {
        self.cycle += 1;
        let cycle = self.cycle;
        let items = fetch.fetch(self.config.batch());
        let fetched = items.len();
        if items.is_empty() {
            return NtSmelterReport {
                cycle,
                fetched: 0,
                processed: 0,
                converged: 0,
                stalled: 0,
                max_rounds_hit: 0,
                added_patterns: 0,
                added_contradictions: 0,
                molt_candidates: 0,
                molt_top: String::new(),
                newborn_admits: 0,
                quant_level: self.monitor.level(),
                drift_flipped: false,
                idle: true,
            };
        }

        let pat_before = core.knowledge.patterns.len();
        let contra_before = core.knowledge.contradictions.len();

        let mut processed = 0usize;
        let mut converged = 0usize;
        let mut stalled = 0usize;
        let mut max_rounds_hit = 0usize;
        let mut conf_sum = 0.0f64;
        let mut conf_n = 0usize;
        let mut ids: Vec<String> = Vec::new();
        let mut goals: Vec<String> = Vec::new();

        for (i, item) in items.iter().enumerate() {
            let body = item.text.trim();
            if body.is_empty() || body.chars().count() < 4 {
                continue;
            }
            let id = if item.id.trim().is_empty() {
                format!("smelt-c{cycle}-{i}")
            } else {
                item.id.clone()
            };
            ids.push(id);
            let goal = trunc(body, 500);
            goals.push(goal.clone());
            let outcome =
                NtInnerLoop::new(self.config.task, self.config.rounds()).drive(&goal, core, llm, human);
            processed += 1;
            match outcome.status {
                NtLoopStatus::Converged => converged += 1,
                NtLoopStatus::Stalled => stalled += 1,
                NtLoopStatus::MaxRounds => max_rounds_hit += 1,
            }
            conf_sum += outcome.report.fused.confidence.clamp(0.0, 1.0);
            conf_n += 1;
        }

        fetch.ack(&ids);

        let added_patterns = core
            .knowledge
            .patterns
            .len()
            .saturating_sub(pat_before);
        let added_contradictions = core
            .knowledge
            .contradictions
            .len()
            .saturating_sub(contra_before);

        // 蜕皮 dry-run：只报不删（调用方裁决）。
        let molts = MoltScan::scan(
            &core.experience.episodes,
            &core.knowledge.theories,
            self.config.molt_floor,
        );
        let molt_top = molts
            .first()
            .map(|c| c.id.clone())
            .unwrap_or_default();

        // 新生 advisory：与 ntcode 同口径（高质量情境为既有集，其计数为存活槽）。
        let live_ctx: Vec<String> = core
            .experience
            .episodes
            .iter()
            .filter(|e| e.quality >= 0.6)
            .map(|e| e.context.clone())
            .collect();
        let gate = NewbornGate {
            floor: self.config.newborn_floor.clamp(0.0, 1.0),
            cap: self.config.newborn_cap.max(1),
        };
        let mut newborn_admits = 0usize;
        for g in &goals {
            match gate.admit(g, &live_ctx, live_ctx.len()) {
                NewbornVerdict::Admit { .. } => newborn_admits += 1,
                NewbornVerdict::Similar { .. } | NewbornVerdict::Capped { .. } => {}
            }
        }

        // 漂移：`1 - 平均融合置信`（全失败/空结论 → 漂移 1.0 → Q4，如实告警）。
        let drift = if conf_n == 0 {
            0.0
        } else {
            (1.0 - conf_sum / conf_n as f64).clamp(0.0, 1.0)
        };
        let (quant_level, drift_flipped) = self.monitor.update(drift);

        NtSmelterReport {
            cycle,
            fetched,
            processed,
            converged,
            stalled,
            max_rounds_hit,
            added_patterns,
            added_contradictions,
            molt_candidates: molts.len(),
            molt_top,
            newborn_admits,
            quant_level,
            drift_flipped,
            idle: processed == 0,
        }
    }

    /// N 轮驱动（有限；无限循环只在 bin 里配节拍做）。
    pub fn drive(
        &mut self,
        core: &mut CrystalCore,
        fetch: &dyn NtExternalFetch,
        llm: &dyn NtLlmAsk,
        human: &dyn NtHumanChannel,
        max_cycles: usize,
    ) -> Vec<NtSmelterReport> {
        let n = max_cycles.clamp(1, 10_000);
        let mut out = Vec::new();
        for _ in 0..n {
            let r = self.run_once(core, fetch, llm, human);
            let idle = r.idle;
            out.push(r);
            if idle {
                break;
            }
        }
        out
    }
}

/// 截断（字符级，超长加省略号；与 dialogue 同口径）。
fn trunc(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let t: String = s.chars().take(n).collect();
    format!("{t}…")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_crystal_core::NtTaskFusionError;
    use crate::l5_cognition::nt_crystal_core::NtLlmReply;
    use std::collections::HashSet;
    use std::sync::Mutex;

    struct StubFetch {
        items: Vec<NtExternalItem>,
        acked: Mutex<Vec<String>>,
    }

    impl StubFetch {
        fn new(items: Vec<NtExternalItem>) -> Self {
            Self {
                items,
                acked: Mutex::new(Vec::new()),
            }
        }
    }

    impl NtExternalFetch for StubFetch {
        fn fetch(&self, budget: usize) -> Vec<NtExternalItem> {
            self.items.iter().take(budget.max(1)).cloned().collect()
        }
        fn ack(&self, ids: &[String]) {
            if let Ok(mut g) = self.acked.lock() {
                g.extend(ids.iter().cloned());
            }
        }
    }

    struct StubLlm {
        text: String,
        conf: f64,
        fail: bool,
    }

    impl NtLlmAsk for StubLlm {
        fn ask(&self, _prompt: &str) -> Result<NtLlmReply, NtTaskFusionError> {
            if self.fail {
                return Err(NtTaskFusionError::Llm("boom".to_string()));
            }
            Ok(NtLlmReply {
                text: self.text.clone(),
                confidence: self.conf,
                model: "stub-smelt".to_string(),
            })
        }
    }

    struct ApproveHuman;

    impl NtHumanChannel for ApproveHuman {
        fn prompt(
            &self,
            _window: &str,
            demands: &[super::super::nt_crystal_dialogue::NtDemand],
        ) -> Vec<super::super::nt_crystal_dialogue::NtHumanReply> {
            demands
                .iter()
                .map(|d| super::super::nt_crystal_dialogue::NtHumanReply {
                    demand_id: Some(d.id.clone()),
                    text: String::new(),
                    approved: true,
                })
                .collect()
        }
    }

    struct SilentHuman;

    impl NtHumanChannel for SilentHuman {
        fn prompt(
            &self,
            _window: &str,
            _demands: &[super::super::nt_crystal_dialogue::NtDemand],
        ) -> Vec<super::super::nt_crystal_dialogue::NtHumanReply> {
            Vec::new()
        }
    }

    fn item(id: &str, text: &str) -> NtExternalItem {
        NtExternalItem::new(id, "test-src", "test", text)
    }

    #[test]
    fn test_empty_fetch_is_idle_and_touches_nothing() {
        let mut core = CrystalCore::new("smelt-empty");
        let ep_before = core.experience.episodes.len();
        let fetch = StubFetch::new(Vec::new());
        let llm = StubLlm {
            text: "充分长的存量回答内容甲乙丙丁".to_string(),
            conf: 0.8,
            fail: false,
        };
        let mut smelter = NtSmelter::new(NtSmelterConfig::default());
        let r = smelter.run_once(&mut core, &fetch, &llm, &ApproveHuman);
        assert!(r.idle);
        assert_eq!(r.fetched, 0);
        assert_eq!(r.processed, 0);
        assert_eq!(core.experience.episodes.len(), ep_before);
        assert_eq!(smelter.cycle(), 1);
    }

    #[test]
    fn test_batch_smelts_and_acks_ids() {
        let mut core = CrystalCore::new("smelt-batch");
        let fetch = StubFetch::new(vec![
            item("ext-1", "第一条外部知识内容足够长可以进对话甲乙"),
            item("ext-2", "第二条外部知识内容足够长可以进对话丙丁"),
        ]);
        let llm = StubLlm {
            text: "大模型充分长的回答内容足够过长度门槛甲乙丙丁".to_string(),
            conf: 0.8,
            fail: false,
        };
        let mut smelter = NtSmelter::new(NtSmelterConfig::default());
        let r = smelter.run_once(&mut core, &fetch, &llm, &ApproveHuman);
        assert!(!r.idle);
        assert_eq!(r.fetched, 2);
        assert_eq!(r.processed, 2);
        assert_eq!(r.converged + r.stalled + r.max_rounds_hit, 2);
        // 每条 drive 都记 Episode（任何终态都记）。
        assert!(core.experience.episodes.len() >= 2);
        // ack 收到两条真实 id。
        let acked = fetch.acked.lock().unwrap().clone();
        assert_eq!(acked.len(), 2);
        let set: HashSet<String> = acked.into_iter().collect();
        assert!(set.contains("ext-1") && set.contains("ext-2"));
    }

    #[test]
    fn test_empty_text_skipped_not_processed() {
        let mut core = CrystalCore::new("smelt-skip");
        let fetch = StubFetch::new(vec![
            item("ext-1", "   "),
            item("ext-2", "短"),
            item("ext-3", "第三条有效外部内容足够长可以进对话戊己"),
        ]);
        let llm = StubLlm {
            text: "大模型充分长的回答内容足够过长度门槛甲乙丙丁".to_string(),
            conf: 0.8,
            fail: false,
        };
        let mut smelter = NtSmelter::new(NtSmelterConfig::default());
        let r = smelter.run_once(&mut core, &fetch, &llm, &ApproveHuman);
        assert_eq!(r.fetched, 3);
        assert_eq!(r.processed, 1);
        assert!(!r.idle);
    }

    #[test]
    fn test_batch_limit_truncates_fetch() {
        let mut core = CrystalCore::new("smelt-limit");
        let fetch = StubFetch::new(vec![
            item("a", "第一条有效外部内容足够长甲乙丙丁戊己"),
            item("b", "第二条有效外部内容足够长甲乙丙丁戊己"),
            item("c", "第三条有效外部内容足够长甲乙丙丁戊己"),
        ]);
        let llm = StubLlm {
            text: "大模型充分长的回答内容足够过长度门槛甲乙丙丁".to_string(),
            conf: 0.8,
            fail: false,
        };
        let mut smelter = NtSmelter::new(NtSmelterConfig {
            batch_limit: 2,
            ..NtSmelterConfig::default()
        });
        let r = smelter.run_once(&mut core, &fetch, &llm, &ApproveHuman);
        assert_eq!(r.fetched, 2);
        assert_eq!(r.processed, 2);
    }

    #[test]
    fn test_all_fail_still_records_and_drifts_to_q4() {
        // 全失败 → 融合置信 0 → 漂移 1.0 → Q4（防抖 monitor 如实翻转告警）。
        let mut core = CrystalCore::new("smelt-fail");
        let fetch = StubFetch::new(vec![item("x", "一定会炸的外部目标内容足够长甲乙")]);
        let llm = StubLlm {
            text: String::new(),
            conf: 0.0,
            fail: true,
        };
        let mut smelter = NtSmelter::new(NtSmelterConfig::default());
        let r = smelter.run_once(&mut core, &fetch, &llm, &SilentHuman);
        assert_eq!(r.processed, 1);
        assert_eq!(r.quant_level, QuantLevel::Q4);
        assert!(r.drift_flipped);
        // 失败轮也记 Episode（Stalled 只记 Episode）。
        assert!(!core.experience.episodes.is_empty());
    }

    #[test]
    fn test_drive_stops_on_idle() {
        let mut core = CrystalCore::new("smelt-drive");
        let fetch = StubFetch::new(Vec::new());
        let llm = StubLlm {
            text: "内容".to_string(),
            conf: 0.8,
            fail: false,
        };
        let mut smelter = NtSmelter::new(NtSmelterConfig::default());
        let rs = smelter.drive(&mut core, &fetch, &llm, &ApproveHuman, 5);
        assert_eq!(rs.len(), 1);
        assert!(rs[0].idle);
    }

    #[test]
    fn test_golden_defaults_frozen() {
        let c = NtSmelterConfig::default();
        assert_eq!(c.batch_limit, 4);
        assert_eq!(c.max_rounds, 3);
        assert!((c.molt_floor - 0.3).abs() < f64::EPSILON);
        assert!((c.newborn_floor - 0.5).abs() < f64::EPSILON);
        assert_eq!(c.newborn_cap, 8);
    }
}
