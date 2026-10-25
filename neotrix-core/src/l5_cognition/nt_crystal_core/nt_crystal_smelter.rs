//! # nt_crystal_smelter — 外部源 × 大模型对话 → 晶体熔炼连续回路
//!
//! 用户指令：不停获取外部所有数据源 + 不停和大模型对话 + 熔炼晶体核心能力。
//!
//! ```text
//! 外部源 (fetch) ──逐条 goal ──NtInnerLoop::drive (LLM 问答 + 人类回灌 + 对话蒸馏)
//!                                        │
//!                                        ▼
//!                              熔炼结算：MoltScan dry-run + NewbornGate + QuantMonitor
//!                                        │
//!                   ┌────────────────────┴────────────────────┐
//!                   ▼                                         ▼
//!          ack 已消费 id                        回流：本轮 follow_ups（薄弱场景
//!          → 下一轮                              需求清单）入 NtRefluxQueue，
//!                                                下轮优先于外部源消费
//! ```
//!
//! 回流即具身闭环的第 5→6→1 步（失败分析 → 薄弱需求 → 回炉世界模型）：
//! 内需清单不再一次性 ack 丢弃，而是有界（条数/深度/去重三重有界）地回到
//! 下一批 goal 头部。外部源枯竭时回流独撑循环；内外皆空才空转收口。
//!
//! 分层律：
//! - 本文件是**内核**（`l5_cognition/nt_crystal_core`）：只用同层内核符号
//!   （`CrystalCore` / 任务融合 / 对话窗口 / 晶体更新四模块），禁止引用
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
use std::collections::{HashSet, VecDeque};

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

/// 回流条目 — 上轮 `follow_ups`（薄弱场景需求清单）的下一轮形态。
/// 与 `NtExternalItem` 同形不同源：不经 `ack`，只活在 smelter 内存队列里。
#[derive(Debug, Clone)]
pub struct NtRefluxItem {
    /// 回灌文本（即下一轮 goal 原料，已截断）。
    pub text: String,
    /// 来源标签：现仅 `follow_up`（随内需种类扩展，判据见入队处）。
    pub origin: String,
    /// 回流深度（外部直入为 0，每回灌一轮 +1，超限丢弃，防闭环发散）。
    pub depth: usize,
}

/// 单条 outcome 最多回流条数（防单轮失败扇出淹没队列）。
const NT_REFLUX_PER_OUTCOME: usize = 3;
/// 回流去重集合上限（超限清空重记；蒸馏幂等故远古复灌安全，只多费一次对话）。
const NT_REFLUX_SEEN_CAP: usize = 1024;

/// 回流文本去重键（与需求单 ID 同口径 `DefaultHasher`，不自造第二个哈希）。
fn reflux_key(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

// ============================================================================
// 自主漫游（四源枯竭时的无限制补料）
// ============================================================================
//
// 用户指令：四源全空不再收口，晶体按自身缺口自主漫游、无限制获取数据源。
// 落点：纯函数 `NtRoamGuide::suggest`（只读 core，无 IO），由 `run_once`
// 在回流/外部皆不足时调用，占用本轮剩余批位（不突破 `batch_limit`）。
//
// 漫游源（只取证据型缺口，缺一不可的理由见各条）：
// 1. 未裁决矛盾 → `裁决矛盾：` goal（ riding `classify_demand` 的 Adjudicate 前缀）；
// 2. 弱记忆（与 `molt_floor` 同口径）→ `复核低置信结论：` goal（同理 RecheckLowConf）。
// 不取能力分缺口：空晶体六项全低于 0.5，取了则永不空转、`drive` 失停机性。
// 去重与有界：复用回流 `seen_reflux` + 队列上限 + 深度 0（其 follow_ups 照常进回流）。
/// 自主漫游指南：无状态函数集（与 `MoltScan` 同形）。
pub struct NtRoamGuide;

impl NtRoamGuide {
    /// 按晶体缺口提议漫游 goal（纯函数，不写 core；调用方经 `offer` 入队）。
    /// 顺序确定（矛盾库序 → 蜕皮最弱优先），至多 `budget` 条。
    /// `include_weak` = 上轮是否健康（有收敛）：失败轮次后只跟进矛盾，
    /// 不清算弱记忆 —— 全失败体制下每轮处理必产出 quality-0 Episode，
    /// 弱漫游会以残渣为料自激振荡（单测 `test_roam_fills…terminates` 锁死此条）。
    pub fn suggest(
        core: &CrystalCore,
        budget: usize,
        molt_floor: f64,
        include_weak: bool,
    ) -> Vec<NtRefluxItem> {
        let mut out = Vec::new();
        if budget == 0 {
            return out;
        }
        for c in &core.knowledge.contradictions {
            if out.len() >= budget {
                break;
            }
            let body = c.thesis.trim().to_string() + " ↔ " + c.antithesis.trim();
            if body.trim().is_empty() || body.trim().chars().count() < 4 {
                continue;
            }
            out.push(NtRefluxItem {
                text: format!("裁决矛盾：{}", trunc(body.trim(), 240)),
                origin: "roam".to_string(),
                depth: 0,
            });
        }
        if include_weak && out.len() < budget {
            for c in MoltScan::scan(
                &core.experience.episodes,
                &core.knowledge.theories,
                molt_floor,
            )
            .into_iter()
            .take(budget - out.len())
            {
                out.push(NtRefluxItem {
                    text: format!(
                        "复核低置信结论：弱记忆 {}（{}），请给出判定或补充证据",
                        c.id, c.reason
                    ),
                    origin: "roam".to_string(),
                    depth: 0,
                });
            }
        }
        out
    }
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
    /// 每轮回流队列上限（0 = 关闭回流；钳到 0..=12）。
    pub max_reflux_items: usize,
    /// 回流最大深度（≥1 才有意义；钳到 1..=5，防闭环无限自激）。
    pub max_reflux_depth: usize,
    /// 每轮 DPO 偏好对挖掘上限（E4；0=关闭，钳到 0..=32）。
    pub dpo_pairs_per_cycle: usize,
    /// 四源枯竭时自主漫游补料（默认开；关了回到空转收口旧语义）。
    /// 注：漫游复用回流队列做去重门，`max_reflux_items=0` 时漫游同步失效。
    pub roam: bool,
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
            max_reflux_items: 6,
            max_reflux_depth: 2,
            dpo_pairs_per_cycle: 4,
            roam: true,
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
    fn reflux_cap(&self) -> usize {
        self.max_reflux_items.clamp(0, 12)
    }
    fn reflux_depth(&self) -> usize {
        self.max_reflux_depth.clamp(1, 5)
    }
    fn dpo_cap(&self) -> usize {
        self.dpo_pairs_per_cycle.clamp(0, 32)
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
    /// 熔断跳闸数（P0-3：连拒 run 取消不计入挂起，单列）。
    pub breaker_tripped: usize,
    /// 崩溃终态数（C-1：drive 内 panic 被边界记 `Crashed`，单列 —— 稳定性证据）。
    pub crashed: usize,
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
    /// 本轮是否空转（回流/漫游/外部皆空，无新条目）。
    pub idle: bool,
    /// 本轮消费的回流条数（批内优先于外部源）。
    pub refluxed: usize,
    /// 本轮新入回流队列条数。
    pub reflux_queued: usize,
    /// 本轮因超深/重复/队满丢弃的回流/漫游候选数（共用三重有界口径）。
    pub reflux_dropped: usize,
    /// 本轮结束时回流队列余量。
    pub reflux_pending: usize,
    /// 本轮漫游补料条数（四源枯竭时按晶体缺口自主找料）。
    pub roamed: usize,
    /// 本轮挖到的 DPO 偏好对数（E4；同域成功方案 vs 失败教训）。
    pub dpo_pairs: usize,
    /// 本轮新增 DPO 对明细（E4-D；跨轮去重后的增量，只含本轮首次出现的对；
    /// `dpo_pairs` 是总数口径，本字段是增量口径 —— 打点看总数，落盘用增量，
    /// 否则每轮全量 append 会写重复行）。
    /// 四元组末位 prompt：训练输入形状（HF TRL DPO 三键 prompt/chosen/rejected）。
    pub dpo_samples: Vec<(String, String, String, String)>,
    /// 运行模式（autopilot Phase 1）：本轮是否在操作员显式 `--autopilot` 下跑。
    /// 只做 provenance（打点＋审计），不改变任何语义计数。
    pub autopilot: bool,
    /// 空心收敛数（诚实缺口观测）：状态 Converged 但融合结论为空的条数。
    pub hollow_converged: usize,
    /// DPO 同任务对数（P1 质量计数）：本轮对子里同任务优先命中的条数。
    /// 口径与 `dpo_pairs` 一致（总数，含跨轮重复；`dpo_samples` 才是增量）。
    pub dpo_same_goal: usize,
    /// DPO 回退对数（= dpo_pairs − dpo_same_goal）：回退占比飙升 ⇒ 词表漂了。
    pub dpo_fallback: usize,
    /// 本轮实际处理的 goal 文本（2026-10-25 外网漫游缺口补齐）。
    ///
    /// 为什么加这个字段：外网漫游拉取器（bin 侧 `NtWebRoamFetch`）要从
    /// **本轮 goal 文本**里提 URL，而 `NtExternalFetch::fetch(&self, budget)`
    /// 的 trait 形状不传上下文 ⇒ 没有这个字段，bin 侧拿不到本轮 goal。
    /// `#[serde(default)]` 不需要（report 不落盘，纯内存传递），但旧构造点
    /// 仍须显式给值（Rust 无字段缺省）⇒ 同批改全部构造点。
    pub goals: Vec<String>,
}

// ============================================================================
// 熔炼器
// ============================================================================

/// 连续熔炼器：持有 `QuantMonitor` 跨轮防抖 + 轮次计数 + 回流队列 + 健康门。
pub struct NtSmelter {
    config: NtSmelterConfig,
    monitor: QuantMonitor,
    cycle: u64,
    /// 回流队列（薄弱场景需求清单，批内优先于外部源消费）。
    reflux: VecDeque<NtRefluxItem>,
    /// 回流去重集（文本哈希；有界，见 `NT_REFLUX_SEEN_CAP`）。
    seen_reflux: HashSet<u64>,
    /// 上轮是否健康（有收敛）：门控弱记忆漫游，防全失败自激（见 `suggest`）。
    healthy: bool,
    /// DPO 跨轮去重集（pair 三元组哈希；有界，满则清零，与 `seen_reflux`
    /// 同策略 —— 跨轮不清零则每轮全量 append 写重复行，清零策略见 `offer`）。
    seen_dpo: HashSet<u64>,
    /// 代码校验器（E3-P3）：`None` = 不校验（默认，行为零变更）。
    verifier: Option<
        std::sync::Arc<
            dyn crate::l5_cognition::nt_crystal_core::nt_crystal_task_fusion::NtCodeVerify,
        >,
    >,
    /// 内置推理内核（2026-10-25 R-P79 接线修复）：`None` = 不启用（默认零变更）；
    /// `Some` 时透传给每轮 `NtInnerLoop` ⇒ Reasoning 子任务先试本地推理再出网。
    reasoning_kernel:
        Option<crate::l5_cognition::nt_crystal_core::nt_crystal_reasoning::NtCrystalReasoningKernel>,
    /// 运行模式（autopilot Phase 1）：透传给每轮 `NtInnerLoop` 做标记。
    /// 默认 `false` 行为零变更。
    autopilot: bool,
}

impl NtSmelter {
    pub fn new(config: NtSmelterConfig) -> Self {
        Self {
            config,
            monitor: QuantMonitor::new(0.05),
            cycle: 0,
            reflux: VecDeque::new(),
            seen_reflux: HashSet::new(),
            healthy: true,
            seen_dpo: HashSet::new(),
            verifier: None,
            reasoning_kernel: None,
            autopilot: false,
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

    /// 注入代码校验器（E3-P3 生产接线）。默认 `None` 行为零变更。
    pub fn with_verifier(
        mut self,
        verifier: std::sync::Arc<
            dyn crate::l5_cognition::nt_crystal_core::nt_crystal_task_fusion::NtCodeVerify,
        >,
    ) -> Self {
        self.verifier = Some(verifier);
        self
    }

    /// 注入内置推理内核（2026-10-25 R-P79 接线修复）。默认 `None` 行为零变更。
    pub fn with_reasoning_kernel(
        mut self,
        kernel: Option<crate::l5_cognition::nt_crystal_core::nt_crystal_reasoning::NtCrystalReasoningKernel>,
    ) -> Self {
        self.reasoning_kernel = kernel;
        self
    }

    /// 声明运行模式（autopilot Phase 1）。默认 `false` 行为零变更；
    /// `true` 时本 smelter 驱动的所有终态 Episode 打标记＋报告透传。
    pub fn with_autopilot(mut self, on: bool) -> Self {
        self.autopilot = on;
        self
    }

    /// 候选入队（回流/漫游共用）：空文跳过，超深/重复/队满三重有界丢弃。
    /// 入队文本统一截断，去重键取截断后文本（与落盘 goal 同形）。
    /// 返回 true = 已入队（调用方计 queued），false = 已丢弃（调用方计 dropped）。
    fn offer(&mut self, text: &str, origin: &str, depth: usize) -> bool {
        let t = trunc(text.trim(), 500);
        if t.is_empty() {
            return false;
        }
        if depth > self.config.reflux_depth() {
            return false;
        }
        let k = reflux_key(&t);
        if self.seen_reflux.contains(&k) {
            return false;
        }
        if self.reflux.len() >= self.config.reflux_cap() {
            return false;
        }
        if self.seen_reflux.len() >= NT_REFLUX_SEEN_CAP {
            self.seen_reflux.clear();
        }
        self.seen_reflux.insert(k);
        self.reflux.push_back(NtRefluxItem {
            text: t,
            origin: origin.to_string(),
            depth,
        });
        true
    }

    /// 单轮：回流优先组批 → 外部补齐 → 逐条对话熔炼 → follow_ups 回流 → 结算 → ack。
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
        let batch = self.config.batch();
        // 1. 组批：内部回流优先（主动采样：薄弱场景先行），外部补齐。
        //    元组 = (goal, 外部 id［回流为 None，不经 ack］, 回流深度［外部为 0］)。
        let mut batch_goals: Vec<(String, Option<String>, usize)> = Vec::new();
        while batch_goals.len() < batch {
            match self.reflux.pop_front() {
                Some(r) => batch_goals.push((r.text, None, r.depth)),
                None => break,
            }
        }
        let refluxed = batch_goals.len();
        let mut ext_ids: Vec<String> = Vec::new();
        let mut fetched = 0usize;
        if batch_goals.len() < batch {
            let got = fetch.fetch(batch - batch_goals.len());
            fetched = got.len();
            for (i, item) in got.iter().enumerate() {
                let body = item.text.trim();
                if body.is_empty() || body.chars().count() < 4 {
                    continue;
                }
                let id = if item.id.trim().is_empty() {
                    format!("smelt-c{cycle}-{i}")
                } else {
                    item.id.clone()
                };
                ext_ids.push(id.clone());
                batch_goals.push((trunc(body, 500), Some(id), 0));
            }
        }
        // 2. 漫游：回流与外部皆不足时，按晶体自身缺口自主补料（无限制源）。
        //    只占本轮剩余批位（不突破 batch 上限）；入队即进本轮，不等下轮。
        //    丢弃数并入 reflux_dropped（漫游/回流共用三重有界口径）。
        let mut roamed = 0usize;
        let mut reflux_queued = 0usize;
        let mut reflux_dropped = 0usize;
        let reflux_on = self.config.reflux_cap() > 0;
        if batch_goals.len() < batch && self.config.roam {
            let weak_ok = self.healthy;
            for r in NtRoamGuide::suggest(core, batch - batch_goals.len(), self.config.molt_floor, weak_ok) {
                if batch_goals.len() >= batch {
                    break;
                }
                let before = self.reflux.len();
                if self.offer(&r.text, "roam", 0) {
                    if self.reflux.len() > before {
                        if let Some(it) = self.reflux.pop_back() {
                            batch_goals.push((it.text, None, it.depth));
                            roamed += 1;
                        }
                    }
                } else {
                    reflux_dropped += 1;
                }
            }
        }
        if batch_goals.is_empty() {
            return NtSmelterReport {
                cycle,
                fetched: 0,
                processed: 0,
                converged: 0,
                stalled: 0,
                max_rounds_hit: 0,
                breaker_tripped: 0,
                crashed: 0,
                added_patterns: 0,
                added_contradictions: 0,
                molt_candidates: 0,
                molt_top: String::new(),
                newborn_admits: 0,
                quant_level: self.monitor.level(),
                drift_flipped: false,
                idle: true,
                refluxed: 0,
                reflux_queued,
                reflux_dropped,
                reflux_pending: self.reflux.len(),
                roamed: 0,
                dpo_pairs: 0,
                dpo_samples: Vec::new(),
                autopilot: self.autopilot,
                hollow_converged: 0,
                dpo_same_goal: 0,
                dpo_fallback: 0,
                goals: Vec::new(),
            };
        }

        let pat_before = core.knowledge.patterns.len();
        let contra_before = core.knowledge.contradictions.len();

        let mut processed = 0usize;
        let mut converged = 0usize;
        let mut hollow_converged = 0usize;
        let mut stalled = 0usize;
        let mut max_rounds_hit = 0usize;
        let mut breaker_tripped = 0usize;
        let mut crashed = 0usize;
        let mut conf_sum = 0.0f64;
        let mut conf_n = 0usize;
        let mut goals: Vec<String> = Vec::new();

        for (goal, _ext_id, depth) in &batch_goals {
            let outcome = NtInnerLoop::new(self.config.task, self.config.rounds())
                .with_verifier(self.verifier.clone())
                .with_reasoning_kernel(self.reasoning_kernel.clone())
                .with_autopilot(self.autopilot)
                .drive(goal, core, llm, human);
            processed += 1;
            match outcome.status {
                NtLoopStatus::Converged => converged += 1,
                NtLoopStatus::Stalled => stalled += 1,
                NtLoopStatus::MaxRounds => max_rounds_hit += 1,
                NtLoopStatus::BreakerTripped => breaker_tripped += 1,
                NtLoopStatus::Crashed => crashed += 1,
            }
            // 空心收敛计数（诚实缺口观测，不改 drive 语义）：状态 Converged
            // 但融合结论为空 —— 典型是模型全炸＋空文自动批准的组合（2026-10-15
            // R1 实测：0.00 置信也记 Converged）。计数单列，调用方一眼看出
            // "收敛数里有多少是空的"；修 drive 语义本身需 owner 定，另单。
            if matches!(outcome.status, NtLoopStatus::Converged)
                && outcome.report.fused.text.trim().is_empty()
            {
                hollow_converged += 1;
            }
            conf_sum += outcome.report.fused.confidence.clamp(0.0, 1.0);
            conf_n += 1;
            goals.push(goal.clone());
            // 3. 回流：本轮 follow_ups（薄弱场景需求清单）入队，深度 +1，三重有界。
            if reflux_on {
                for fu in outcome.report.follow_ups.iter().take(NT_REFLUX_PER_OUTCOME) {
                    if self.offer(fu, "follow_up", depth + 1) {
                        reflux_queued += 1;
                    } else if !fu.trim().is_empty() {
                        reflux_dropped += 1;
                    }
                }
            }
        }

        fetch.ack(&ext_ids);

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

        // DPO 偏好对（E4）：同域成功方案 vs 失败教训，结算期随熔炼一并挖。
        //
        // 2026-10-15 D 环：此前这里只取 `.len()` 计数，pairs 当场丢弃 ⇒
        // 挖得出、存不下、用不上。现 report 背增量明细（跨轮去重），bin 落盘。
        // `dpo_pairs` 保持总数口径（打点行为零变更），`dpo_samples` 为增量口径。
        let ranked = crate::l5_cognition::nt_crystal_core::nt_crystal_dialogue::NtDialogueDistill::distill_dpo_pairs_ranked(
            core,
            self.config.dpo_cap(),
        );
        let dpo_pairs = ranked.len();
        // 质量计数（P1 缺口关闭）：同任务对 vs 回退对。回退占比飙升 ⇒
        // 词表漂了（成功与失败不再同任务出现），调用方据此告警。
        let dpo_same_goal = ranked.iter().filter(|(g, _)| *g).count();
        let mut dpo_samples = Vec::new();
        for (_, (domain, chosen, rejected, prompt)) in &ranked {
            let k = reflux_key(&format!("{domain}\n{chosen}\n{rejected}\n{prompt}"));
            if self.seen_dpo.contains(&k) {
                continue;
            }
            if self.seen_dpo.len() >= NT_REFLUX_SEEN_CAP {
                self.seen_dpo.clear();
            }
            self.seen_dpo.insert(k);
            dpo_samples.push((
                domain.clone(),
                chosen.clone(),
                rejected.clone(),
                prompt.clone(),
            ));
        }

        // 漂移：`1 - 平均融合置信`（全失败/空结论 → 漂移 1.0 → Q4，如实告警）。
        let drift = if conf_n == 0 {
            0.0
        } else {
            (1.0 - conf_sum / conf_n as f64).clamp(0.0, 1.0)
        };
        let (quant_level, drift_flipped) = self.monitor.update(drift);
        self.healthy = converged > 0;

        NtSmelterReport {
            cycle,
            fetched,
            processed,
            converged,
            stalled,
            max_rounds_hit,
            breaker_tripped,
            crashed,
            added_patterns,
            added_contradictions,
            molt_candidates: molts.len(),
            molt_top,
            newborn_admits,
            quant_level,
            drift_flipped,
            idle: processed == 0,
            refluxed,
            reflux_queued,
            reflux_dropped,
            reflux_pending: self.reflux.len(),
            roamed,
            dpo_pairs,
            dpo_samples,
            autopilot: self.autopilot,
            hollow_converged,
            dpo_same_goal,
            dpo_fallback: dpo_pairs - dpo_same_goal,
            goals,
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
    fn test_smelter_with_reasoning_kernel_suppresses_external_llm() {
        // 行为级接线（R-P79）：若 `NtSmelter` 丢 kernel，外部 LLM 会被调用；
        // 透传成功且内核命中时，外部 LLM 必须零调用。
        use crate::l5_cognition::nt_crystal_core::knowledge::CausalPattern;
        use crate::l5_cognition::nt_crystal_core::nt_crystal_reasoning::NtCrystalReasoningKernel;
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct CountingLlm(AtomicUsize);
        impl NtLlmAsk for CountingLlm {
            fn ask(&self, _prompt: &str) -> Result<NtLlmReply, NtTaskFusionError> {
                self.0.fetch_add(1, Ordering::SeqCst);
                Ok(NtLlmReply {
                    text: "外部 LLM 回答内容足够长可以过长度门槛".to_string(),
                    confidence: 0.9,
                    model: "external".to_string(),
                })
            }
        }

        let mut core = CrystalCore::new("smelt-wire");
        core.knowledge.patterns.push(CausalPattern {
            id: "kp1".into(),
            if_conditions: vec!["磁盘写满".into()],
            then_consequences: vec!["清理旧日志".into()],
            so_implications: vec!["磁盘写满问题解决".into()],
            theory_origin: "kt".into(),
            confidence: 0.9,
        });
        let fetch = StubFetch::new(vec![item("x", "磁盘写满问题解决")]);
        let llm = CountingLlm(AtomicUsize::new(0));
        let r = NtSmelter::new(NtSmelterConfig {
            task: NtTaskLoopConfig {
                local_draft_threshold: 0.3,
                ..NtTaskLoopConfig::default()
            },
            ..NtSmelterConfig::default()
        })
        .with_reasoning_kernel(Some(NtCrystalReasoningKernel::new()))
        .run_once(&mut core, &fetch, &llm, &ApproveHuman);
        assert_eq!(llm.0.load(Ordering::SeqCst), 0, "内核命中仍出网");
        assert_eq!(r.processed, 1);
    }

    #[test]
    fn test_hollow_converged_counted_separately() {
        // 空心收敛计数证明：全炸＋空文全批准 ⇒ 状态 Converged 但结论为空。
        // 这是 2026-10-15 R1 真机形状（0.00 置信也记 Converged）。
        // 本测试锁的是"看得见"（计数单列），不是"改语义"（仍记 Converged）。
        // 若未来 drive 语义改成不收敛，本条会变红 —— 那时按新语义重写本条。
        let mut core = CrystalCore::new("smelt-hollow");
        let fetch = StubFetch::new(vec![item("x", "一定会炸的外部目标内容足够长甲乙")]);
        let r = NtSmelter::new(NtSmelterConfig::default())
            .run_once(&mut core, &fetch, &failing_llm(), &ApproveHuman);
        assert_eq!(r.converged, 1);
        assert_eq!(
            r.hollow_converged, 1,
            "空结论的收敛必须单计数，否则收敛数虚胖"
        );
    }

    #[test]
    fn test_smelter_report_carries_autopilot_flag() {
        // 报告透传：smelter 的声明必须原样出现在每轮报告里（含 idle 轮），
        // 打点与审计读同一字段。若透传断了，打点显示与 Episode 标记互相矛盾。
        let mut core = CrystalCore::new("smelt-auto");
        let fetch = StubFetch::new(vec![item("x", "充分长的外部目标内容甲乙丙丁")]);
        let llm = StubLlm {
            text: "充分长的存量回答内容甲乙丙丁".to_string(),
            conf: 0.8,
            fail: false,
        };
        let r_off =
            NtSmelter::new(NtSmelterConfig::default()).run_once(&mut core, &fetch, &llm, &ApproveHuman);
        assert!(!r_off.autopilot);
        let r_on = NtSmelter::new(NtSmelterConfig::default())
            .with_autopilot(true)
            .run_once(&mut core, &fetch, &llm, &ApproveHuman);
        assert!(r_on.autopilot);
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
        assert_eq!(
            r.converged + r.stalled + r.max_rounds_hit + r.breaker_tripped + r.crashed,
            2
        );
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
        assert_eq!(c.max_reflux_items, 6);
        assert_eq!(c.max_reflux_depth, 2);
        assert_eq!(c.dpo_pairs_per_cycle, 4);
        assert!(c.roam);
    }

    #[test]
    fn test_dpo_pairs_reported_per_cycle() {
        // E4：结算期挖 DPO 对并计入报告（同域成功×失败 ⇒ 1 对）。
        let mut core = CrystalCore::new("smelt-dpo");
        core.experience.record_success(
            "支付接入",
            "调用网关幂等下单",
            "成功",
            true,
            "网关幂等",
            "pay",
        );
        core.experience.record_failure(
            "重复扣款导致资损事故",
            "缺少幂等键",
            "补幂等键",
            "必须幂等",
            "pay",
            0.8,
        );
        let fetch = StubFetch::new(vec![item("x", "一定会炸的外部目标内容足够长甲乙")]);
        let mut smelter = NtSmelter::new(NtSmelterConfig::default());
        let r = smelter.run_once(&mut core, &fetch, &failing_llm(), &SilentHuman);
        assert_eq!(r.dpo_pairs, 1);
        // D 环：report 背增量明细（内容与计数一致，可直接落盘）。
        assert_eq!(r.dpo_samples.len(), 1);
        assert_eq!(
            r.dpo_samples[0],
            (
                "pay".to_string(),
                "调用网关幂等下单".to_string(),
                "重复扣款导致资损事故".to_string(),
                "支付接入".to_string()
            )
        );
        // 增量语义锁：同一 smelter 同一 core 再跑一轮 ⇒ 总数仍 1（口径不变），
        // 但增量为 0（跨轮去重；否则 bin 每轮 append 写重复行）。
        let r_again = smelter.run_once(&mut core, &fetch, &failing_llm(), &SilentHuman);
        assert_eq!(r_again.dpo_pairs, 1);
        assert!(
            r_again.dpo_samples.is_empty(),
            "第二轮同对不得重复进增量（落盘会写重）"
        );
        // P1 质量计数：手写 pay/pay 无 goal 键 ⇒ 0 同任＋1 回退（总数口径）。
        assert_eq!(r.dpo_same_goal, 0);
        assert_eq!(r.dpo_fallback, 1);
        // 关闭后为 0（配置真的控得住）
        let mut off = NtSmelter::new(NtSmelterConfig {
            dpo_pairs_per_cycle: 0,
            ..NtSmelterConfig::default()
        });
        let r2 = off.run_once(&mut core, &fetch, &failing_llm(), &SilentHuman);
        assert_eq!(r2.dpo_pairs, 0);
    }

    #[test]
    fn test_dpo_quality_counters_prefer_same_goal() {
        // 同任务对进同任计数，回退对进回退计数 —— 回退占比 = 词表健康度。
        let mut core = CrystalCore::new("smelt-quality");
        core.experience.record_success(
            "支付接入目标甲乙",
            "调用网关幂等下单",
            "成功",
            true,
            "网关幂等",
            "pay",
        );
        let fid = core.experience.record_failure(
            "本任务的重复扣款事故描述",
            "缺幂等",
            "补键",
            "要幂等",
            "pay",
            0.8,
        );
        if let Some(l) = core
            .experience
            .failures
            .iter_mut()
            .find(|l| l.id == fid)
        {
            l.goal = "支付接入目标甲乙".to_string();
        }
        let fetch = StubFetch::new(vec![item("x", "一定会炸的外部目标内容足够长甲乙")]);
        let mut smelter = NtSmelter::new(NtSmelterConfig::default());
        let r = smelter.run_once(&mut core, &fetch, &failing_llm(), &SilentHuman);
        assert_eq!(r.dpo_pairs, 1);
        assert_eq!(r.dpo_same_goal, 1);
        assert_eq!(r.dpo_fallback, 0);
    }

    fn failing_llm() -> StubLlm {
        StubLlm {
            text: String::new(),
            conf: 0.0,
            fail: true,
        }
    }

    #[test]
    fn test_follow_ups_reflux_into_next_round() {
        // 失败轮的 follow_ups（重试/复核）入回流队列；外部枯竭后下轮独撑循环。
        let mut core = CrystalCore::new("smelt-reflux");
        let fetch = StubFetch::new(vec![item("x", "一定会炸的外部目标内容足够长甲乙")]);
        let mut smelter = NtSmelter::new(NtSmelterConfig::default());
        let r1 = smelter.run_once(&mut core, &fetch, &failing_llm(), &SilentHuman);
        assert_eq!(r1.processed, 1);
        assert_eq!(r1.refluxed, 0);
        assert!(r1.reflux_queued >= 1, "失败应有内需回流，实际 {r1:?}");
        // 外部置空 → 下轮只消费回流（fetched 0 但非 idle；失败轮产出重试+复核两条内需）。
        let empty = StubFetch::new(Vec::new());
        let r2 = smelter.run_once(&mut core, &empty, &failing_llm(), &SilentHuman);
        assert_eq!(r2.fetched, 0);
        assert_eq!(r2.refluxed, r1.reflux_queued);
        // 健康门：r1 零收敛 → r2 弱漫游被压住（roamed 0），回流照常独撑循环。
        // 弱漫游只在健康轮次后开，见 test_roam_weak_memory_and_disabled。
        assert_eq!(r2.roamed, 0);
        assert_eq!(r2.processed, r2.refluxed);
        assert!(!r2.idle);
        // 同文复灌被去重丢弃（重试项与上轮同文；复核项因 goal 不同而是新文）。
        assert!(r2.reflux_dropped >= 1, "同文复灌应去重，实际 {r2:?}");
    }

    #[test]
    fn test_reflux_depth_cap_drops_deep_chains() {
        // 深度 1：首轮回流 depth=1 可入队；次轮产物 depth=2 超限丢弃。
        // molt_floor=0.0：失败副产的弱记忆不进漫游，深度语义不受漫游掺入污染。
        let mut core = CrystalCore::new("smelt-depth");
        let fetch = StubFetch::new(vec![item("x", "一定会炸的外部目标内容足够长甲乙")]);
        let mut smelter = NtSmelter::new(NtSmelterConfig {
            max_reflux_depth: 1,
            molt_floor: 0.0,
            ..NtSmelterConfig::default()
        });
        let r1 = smelter.run_once(&mut core, &fetch, &failing_llm(), &SilentHuman);
        assert!(r1.reflux_queued >= 1);
        let empty = StubFetch::new(Vec::new());
        let r2 = smelter.run_once(&mut core, &empty, &failing_llm(), &SilentHuman);
        assert_eq!(r2.refluxed, r1.reflux_queued);
        assert_eq!(r2.reflux_queued, 0);
        assert!(r2.reflux_dropped >= 1, "超深链应丢弃，实际 {r2:?}");
    }

    #[test]
    fn test_reflux_bound_and_disabled() {
        // 上限 1：首个候选入队，其余全丢（无论重复还是队满）。
        let mut core = CrystalCore::new("smelt-bound");
        let fetch = StubFetch::new(vec![
            item("a", "第一条会炸的外部目标内容足够长甲乙"),
            item("b", "第二条会炸的外部目标内容足够长丙丁"),
            item("c", "第三条会炸的外部目标内容足够长戊己"),
        ]);
        let mut smelter = NtSmelter::new(NtSmelterConfig {
            batch_limit: 3,
            max_reflux_items: 1,
            ..NtSmelterConfig::default()
        });
        let r = smelter.run_once(&mut core, &fetch, &failing_llm(), &SilentHuman);
        assert_eq!(r.processed, 3);
        assert_eq!(r.reflux_queued, 1);
        assert!(r.reflux_dropped >= 1);
        assert_eq!(r.reflux_pending, 1);
        // 关闭回流：零入队零余量。
        let mut core2 = CrystalCore::new("smelt-off");
        let mut off = NtSmelter::new(NtSmelterConfig {
            max_reflux_items: 0,
            ..NtSmelterConfig::default()
        });
        let r2 = off.run_once(&mut core2, &fetch, &failing_llm(), &SilentHuman);
        assert_eq!(r2.reflux_queued, 0);
        assert_eq!(r2.reflux_pending, 0);
    }

    fn contra(id: &str, thesis: &str, anti: &str) -> super::super::knowledge::Contradiction {
        super::super::knowledge::Contradiction {
            id: id.to_string(),
            thesis: thesis.to_string(),
            antithesis: anti.to_string(),
            resolution: String::new(),
            category: "practical".to_string(),
        }
    }

    #[test]
    fn test_roam_fills_empty_fetch_and_terminates() {
        // 四源全空 → 按矛盾缺口自主漫游补料；去重集保证最终空转收口（有界终止）。
        let mut core = CrystalCore::new("smelt-roam");
        core.knowledge
            .add_contradiction(contra("CT-1", "甲方案快但贵", "乙方案慢但便宜"));
        let empty = StubFetch::new(Vec::new());
        let mut smelter = NtSmelter::new(NtSmelterConfig::default());
        let r1 = smelter.run_once(&mut core, &empty, &failing_llm(), &SilentHuman);
        assert_eq!(r1.fetched, 0);
        assert_eq!(r1.roamed, 1);
        assert_eq!(r1.processed, 1);
        assert!(!r1.idle);
        // 漫游 goal 骑 Adjudicate 前缀（对话窗口可分类）。
        assert!(r1.reflux_queued + r1.reflux_dropped >= 1);
        // 有限轮内必空转（回流深度 2 封顶 + 同文去重，去重集饱和即停）。
        let mut idle_at = 0usize;
        for i in 2..=8 {
            let r = smelter.run_once(&mut core, &empty, &failing_llm(), &SilentHuman);
            if r.idle {
                idle_at = i;
                break;
            }
        }
        assert!(idle_at > 0, "漫游必须有界终止");
    }

    #[test]
    fn test_roam_weak_memory_and_disabled() {
        // 弱记忆（quality 0.1 < floor 0.3）→ 复核漫游。
        let mut core = CrystalCore::new("smelt-roam-weak");
        core.experience.record_episode("弱情境甲", "act", "res", "ref", "d", 0.1);
        let empty = StubFetch::new(Vec::new());
        let mut smelter = NtSmelter::new(NtSmelterConfig::default());
        let r = smelter.run_once(&mut core, &empty, &failing_llm(), &SilentHuman);
        assert_eq!(r.roamed, 1);
        assert_eq!(r.processed, 1);
        // 关闭漫游 → 回到空转收口旧语义。
        let mut core2 = CrystalCore::new("smelt-roam-off");
        core2
            .knowledge
            .add_contradiction(contra("CT-9", "甲", "乙丙丁戊己庚"));
        let mut off = NtSmelter::new(NtSmelterConfig {
            roam: false,
            ..NtSmelterConfig::default()
        });
        let r2 = off.run_once(&mut core2, &empty, &failing_llm(), &SilentHuman);
        assert!(r2.idle);
        assert_eq!(r2.roamed, 0);
        assert_eq!(r2.processed, 0);
    }

    #[test]
    fn test_weak_roam_opens_after_healthy_round() {
        // 健康轮（收敛）之后 → 弱漫游开闸：r1 收敛保持健康，轮间注入弱记忆，
        // r2 外部全空时被打捞（与失败轮后压住相对，门的两态各有一锁）。
        let mut core = CrystalCore::new("smelt-roam-open");
        let fetch = StubFetch::new(vec![item("e1", "外部有效目标内容足够长甲乙丙丁")]);
        let good = StubLlm {
            text: "大模型充分长的回答内容足够过长度门槛甲乙丙丁".to_string(),
            conf: 0.85,
            fail: false,
        };
        let mut smelter = NtSmelter::new(NtSmelterConfig::default());
        let r1 = smelter.run_once(&mut core, &fetch, &good, &ApproveHuman);
        assert_eq!(r1.processed, 1);
        assert_eq!(r1.converged, 1);
        assert_eq!(r1.roamed, 0);
        core.experience.record_episode("弱情境乙", "act", "res", "ref", "d", 0.1);
        let empty = StubFetch::new(Vec::new());
        let r2 = smelter.run_once(&mut core, &empty, &good, &ApproveHuman);
        assert_eq!(r2.fetched, 0);
        assert_eq!(r2.roamed, 1);
        assert_eq!(r2.processed, 1);
        assert!(!r2.idle);
    }

    #[test]
    fn test_roam_merges_with_external() {        // 回流空 + 外部 1 条 + 矛盾 1 条 → 外部先行，漫游补剩余批位。
        let mut core = CrystalCore::new("smelt-roam-merge");
        core.knowledge
            .add_contradiction(contra("CT-2", "甲方案快但贵啊", "乙方案慢但便宜啊"));
        let fetch = StubFetch::new(vec![item("e1", "外部有效目标内容足够长甲乙丙丁")]);
        let mut smelter = NtSmelter::new(NtSmelterConfig::default());
        let r = smelter.run_once(&mut core, &fetch, &failing_llm(), &SilentHuman);
        assert_eq!(r.fetched, 1);
        assert_eq!(r.roamed, 1);
        assert_eq!(r.processed, 2);
        assert!(!r.idle);
    }

    #[test]
    fn test_roam_suggest_is_pure_and_bounded() {
        // suggest 纯函数：不写 core、确定序、有界。
        let mut core = CrystalCore::new("smelt-roam-pure");
        let pat_before = core.knowledge.patterns.len();
        core.knowledge
            .add_contradiction(contra("CT-a", "甲甲甲甲", "乙乙乙乙"));
        core.knowledge
            .add_contradiction(contra("CT-b", "丙丙丙丙", "丁丁丁丁"));
        let a = NtRoamGuide::suggest(&core, 1, 0.3, true);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].origin, "roam");
        assert!(a[0].text.starts_with("裁决矛盾："));
        let b = NtRoamGuide::suggest(&core, 10, 0.3, true);
        assert_eq!(b.len(), 2);
        assert_eq!(core.knowledge.patterns.len(), pat_before);
        assert!(NtRoamGuide::suggest(&core, 0, 0.3, true).is_empty());
        // 弱分支开关：加一条弱记忆后，开→3（含复核料），关→仍 2。
        core.experience.record_episode("弱情境丙", "act", "res", "ref", "d", 0.1);
        let d = NtRoamGuide::suggest(&core, 10, 0.3, true);
        assert_eq!(d.len(), 3);
        assert!(d[2].text.starts_with("复核低置信结论："));
        let e = NtRoamGuide::suggest(&core, 10, 0.3, false);
        assert_eq!(e.len(), 2);
    }

    // ---------------------------------------------------------------------
    // E3-P3 R-P79 透传证明：NtSmelter（顶层）必须把校验器送进 NtInnerLoop。
    //
    // 与 dialogue.rs 的中间级测试配对：三级链（smelter → NtInnerLoop →
    // NtCrystalTaskLoop）里叶子级 4 条、中间级 1 条、顶层此前 **0 条**。
    // 打错顶层任一 `.clone()` ⇒ 整套测试绿而 `--verify` 静默失效。
    //
    // 判据分三层，逐层加严：
    //   ① count > 0            —— 真被调到（打层透传断了就红）
    //   ② 收到的 (lang,code)    —— 等于围栏内容（打"调到了但内容不对"）
    //   ③ 失败版 ⇒ 任务进 failed —— 校验失败必须走既有回流，不是被吞掉
    // 另设阴性对照：LLM 不吐围栏 ⇒ count == 0（排除恒真断言）。
    // ---------------------------------------------------------------------
    const CODE_FENCE_ANSWER: &str = "这是解法，先看代码：\n```rust\nfn main() {\n    println!(\"x\");\n}\n```\n再补一句说明文字让它过长度门槛。";
    const NO_FENCE_ANSWER: &str = "充分长的存量回答内容甲乙丙丁戊己庚辛";

    fn code_llm() -> StubLlm {
        StubLlm {
            text: CODE_FENCE_ANSWER.to_string(),
            conf: 0.8,
            fail: false,
        }
    }

    #[test]
    fn test_smelter_passes_verifier_down_to_inner_loop() {
        use crate::l5_cognition::nt_crystal_core::nt_crystal_task_fusion::CountingVerifier;

        // ① 顶层注入 ⇒ 校验器真被调到，且内容与围栏一致。
        let verify = CountingVerifier::passing();
        let mut core = CrystalCore::new("smelt-verify");
        let fetch = StubFetch::new(vec![item("x", CODE_FENCE_ANSWER)]);
        let r = NtSmelter::new(NtSmelterConfig::default())
            .with_verifier(verify.clone())
            .run_once(&mut core, &fetch, &code_llm(), &ApproveHuman);
        assert!(
            verify.count() > 0,
            "smelter 注入校验器却一次都没被调到 ⇒ 顶层透传断了（R-P79：导出≠接入）；report={r:?}"
        );
        let calls = verify.calls.lock().unwrap();
        assert!(
            calls.iter().any(|(l, c)| l == "rust" && c.contains("fn main")),
            "收到的 (lang, code) 应等于围栏内容，实际：{:?}",
            calls
        );
        drop(calls);
        assert_eq!(r.processed, 1, "熔炼本轮应处理 1 条");

        // ② 阴性对照：同配置但 LLM 不吐围栏 ⇒ 一次都不调。
        let no_fence = CountingVerifier::passing();
        let mut core2 = CrystalCore::new("smelt-verify-nf");
        let fetch2 = StubFetch::new(vec![item("y", NO_FENCE_ANSWER)]);
        let _ = NtSmelter::new(NtSmelterConfig::default())
            .with_verifier(no_fence.clone())
            .run_once(
                &mut core2,
                &fetch2,
                &StubLlm {
                    text: NO_FENCE_ANSWER.to_string(),
                    conf: 0.8,
                    fail: false,
                },
                &ApproveHuman,
            );
        assert_eq!(
            no_fence.count(),
            0,
            "无代码围栏时不应调校验器（`extract_code_block` 返回 None ⇒ 跳过）"
        );
    }

    #[test]
    fn test_smelter_verifier_failure_blocks_success_record() {
        use crate::l5_cognition::nt_crystal_core::nt_crystal_task_fusion::CountingVerifier;

        // ③ 校验失败必须被**消费**，不是被吞掉。配对比较是唯一可证伪的写法：
        // 同一份输入 + 同一个 LLM + 同一个人类通道，只换校验器成败。
        //
        // 判据踩坑记录（2026-10-15 实测）：我最初断言「校验失败 ⇒ converged==0」，
        // 实测 **fail 轮 converged 也是 1** —— 因为 `ApproveHuman` 把
        // RetryFailed 需求单**全批准**，`resolved` 非空 ⇒ `audited=true`
        // ⇒ 内需清空即收敛（`nt_crystal_dialogue.rs` drive 的 ② 条款）。
        // **收敛 ≠ 完成**：`record_outcome` 对 fail 轮不记 Solution。
        //
        // 真正的消费信号是两个（实测 pass → fail）：
        //   successes      1 → 0   （失败不留成功经验）
        //   reflux_queued  0 → 3   （失败需求单进回流队列等重试）
        // 二者任一被吞掉（删掉 `failed.push` / 丢掉 follow_ups）本测试即红。
        let passing = CountingVerifier::passing();
        let mut core_ok = CrystalCore::new("smelt-verify-ok");
        let fetch_ok = StubFetch::new(vec![item("z", CODE_FENCE_ANSWER)]);
        let r_ok = NtSmelter::new(NtSmelterConfig::default())
            .with_verifier(passing.clone())
            .run_once(&mut core_ok, &fetch_ok, &code_llm(), &ApproveHuman);
        assert!(passing.count() > 0, "通过版也必须真被调到（否则配对无意义）");

        let failing = CountingVerifier::failing("E0425: cannot find value `x`");
        let mut core_bad = CrystalCore::new("smelt-verify-fail");
        let fetch_bad = StubFetch::new(vec![item("z", CODE_FENCE_ANSWER)]);
        let r_bad = NtSmelter::new(NtSmelterConfig::default())
            .with_verifier(failing.clone())
            .run_once(&mut core_bad, &fetch_bad, &code_llm(), &ApproveHuman);

        // 配对前提：两轮看到的输入规模必须一致，否则比较无意义。
        assert_eq!(r_bad.processed, r_ok.processed, "配对前提：处理条数相同");
        assert!(
            failing.count() > passing.count(),
            "失败版应比通过版多调（每轮重试都再校验一次）：pass={} fail={}",
            passing.count(),
            failing.count()
        );
        assert!(
            core_ok.experience.successes.len() > core_bad.experience.successes.len(),
            "校验失败却照样记了成功经验 ⇒ 失败被吞掉（ok={} bad={}）",
            core_ok.experience.successes.len(),
            core_bad.experience.successes.len()
        );
        assert!(
            r_bad.reflux_queued > r_ok.reflux_queued,
            "校验失败的需求单没进回流队列 ⇒ 重试链路断了（ok={} bad={}）",
            r_ok.reflux_queued,
            r_bad.reflux_queued
        );
    }
}
