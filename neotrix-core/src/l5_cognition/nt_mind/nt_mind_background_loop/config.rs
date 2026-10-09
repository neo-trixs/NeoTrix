//! 背景循环配置和遥测计数器
//!
//! 从 background_loop.rs 拆分 (Session 30: 降低主文件 <= 800 行)

use std::sync::atomic::{AtomicU64, Ordering};

/// 背景循环配置
#[derive(Debug, Clone)]
pub struct BackgroundConfig {
    //   它们声明了想要的行为（探索 / 代理 / 自动结晶 / 各循环间隔…），
    //   但**读者从未实现**。
    //   ⛔ **不要因为「门报死配置」就删它们** —— 删掉等于把「要实现什么」抹掉。
    //   ⇒ 见 `docs/architecture/DEBT-LEDGER-2026-10-07.md` D2-b。
    // ✅ **已接线**（2026-10-07）：`run.rs` 的 exploration handler 现在读它
    //    （此前探索**一直在跑**而开关零读点 ⇒ 用户无法关闭）。
    pub save_interval_secs: u64,
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    实现对应功能时**必须**读取本字段。
    pub consolidate_interval_secs: u64,
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    实现对应功能时**必须**读取本字段。
    pub evolve_interval_secs: u64,
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    实现对应功能时**必须**读取本字段。
    pub cleanup_interval_secs: u64,
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    实现对应功能时**必须**读取本字段。
    pub mine_interval_secs: u64,
    pub goal_interval_secs: u64,
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    实现对应功能时**必须**读取本字段。
    pub metacog_interval_secs: u64,
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    实现对应功能时**必须**读取本字段。
    pub thinking_interval_secs: u64,
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    实现对应功能时**必须**读取本字段。
    pub geo_update_interval_hours: u64,
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    实现对应功能时**必须**读取本字段。
    pub telemetry_interval_secs: u64,
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    实现对应功能时**必须**读取本字段。
    /// ⭐ 总开关：`BackgroundLoop::start()` 首行读取（run.rs:387）。
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    pub enabled: bool,
    /// ⭐ **已接线**（2026-10-07）：派发点 run.rs:837 `proxy_heartbeat` 现按此开关守门。
    /// ⇒ 2026-10-07 撤销原标注：门报告与真实读点不符（本字段其实已被读取/已接线）。
    pub proxy_enabled: bool,
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    实现对应功能时**必须**读取本字段。
    pub nt_world_crawl_interval_secs: u64,
    pub world_prediction_interval_secs: u64,
    /// ⛔ **被遮蔽字段（2026-10-09 核实）**：预测 handler 真实读的是
    ///    `world_prediction_interval_secs`（`run.rs:974`
    ///    `spawn_handler!(cfg, world_prediction_interval_secs, |h| h.handle_prediction().await)`），
    ///    而**不是**本字段 ⇒ 改本字段对预测周期**没有任何影响**。
    ///    ⛔ 保留（不删）：它是 `world_prediction_interval_secs` 之外**唯一**能看出
    ///    「作者原本想要一个通用 `prediction_interval_secs`」的痕迹；
    ///    且 `BackgroundConfig` 是 `pub` 结构，删字段是破坏性变更。
    ///    ⇒ 正确处置是**接线时二选一并合并**，或明确保留为已废弃别名。
    pub prediction_interval_secs: u64,
    pub evolution_interval_secs: u64,
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    ///    实现对应功能时**必须**读取本字段。
    pub panorama_interval_secs: u64,
    pub exploration_interval_secs: u64,
    /// ⭐ **已接线**（2026-10-07）：派发点 run.rs:809 `exploration` 现按此开关守门。
    /// ⇒ 2026-10-07 撤销原标注：门报告与真实读点不符（本字段其实已被读取/已接线）。
    pub enable_exploration: bool,
    pub curiosity_interval_secs: u64,
    pub knowledge_chain_interval_secs: u64,
    pub knowledge_aging_interval_secs: u64,
    pub crystallization_interval_secs: u64,
    /// ⭐ **活字段**：`handle_crystallization` 首行即读 `self.config.enable_auto_crystallize`（handlers_maintenance.rs:78）⇒ 原标注（断言该字段无消费方）**错误** —— 它其实已被读取。已撤。
    /// ⇒ 2026-10-07 撤销原标注：门报告与真实读点不符（本字段其实已被读取/已接线）。
    pub enable_auto_crystallize: bool,
    /// ⛔ **死残留（2026-10-09 核实）**：全仓仅本文件有这两项（声明 + Default），
    ///    **零读点**、无 handler、源码亦无「未接线规格」注释。
    ///    背景：`BackgroundLoop`/`BackgroundLoopHandle` 上确实有
    ///    `#[cfg(feature = "stealth-net")] tor_crawler` 字段（`nt_shield_stealth_net::tor_crawler`），
    ///    但**没有任何 tick 驱动它** ⇒ 「有爬虫对象、没爬虫循环」。
    ///    ⛔ 本轮**不删**：批量删字段会把「TOR 爬虫该接在哪个 tick」这条意图一起抹掉，
    ///    而那正是 `config.rs:12` 顶部警告过的事。处置 = 先登记 SPEC，再接线或删。
    pub tor_crawler_interval_secs: u64,
    ///    ⛔ 同上（`tor_crawler_interval_secs`）：死残留，零读点，无规格注释。
    pub tor_crawler_search_queries: Vec<String>,
    pub proxy_heartbeat_interval_secs: u64,
    pub nt_world_sense_interval_secs: u64,
    pub nt_act_voice_interval_secs: u64,
    pub always_on_interval_secs: u64,
    pub plugin_interval_secs: u64,
    pub scheduler_interval_secs: u64,
    /// KB 守卫周期 (WAL 安全备份 + 自动恢复检测), 默认 600s (10min)
    pub kb_guard_interval_secs: u64,
    /// 工作区守卫周期 (git status 快照对比), 默认 600s
    pub workspace_guard_interval_secs: u64,
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    /// KB 完整备份周期, 默认 21600s (6h)
    pub kb_backup_interval_secs: u64,
    /// 意识核心进化周期 (ConsciousnessTree run_growth_cycle), 默认 600s (10min)。
    /// 缺陷1修复 (自我运转实际情况): 此前硬编码 3600s (1h) 且不可配置, 而 SEAL
    /// 消费果实频率为 goal_interval_secs (默认 180s) — 时序错配导致 SEAL 在
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    /// 大部分时间消费空果实。改为配置驱动, 与 SEAL 消费节奏对齐。
    pub consciousness_interval_secs: u64,
    /// EFE 前瞻探索强度 (Active Inference, arXiv:2401.12917)。
    /// 0.0 = 关闭 (纯利用, 向后兼容); >1.0 = 主动探索未知知识域。
    /// 意识核心在 consciousness tick 用真实 KB 知识域分布做 EFE 动作选择,
    /// 从"响应输入"变为"主动提问/主动探索" (R-P79 生产接线)。
    pub efe_epistemic_scale: f64,
    /// Continual Harness Refinement 周期 — 审查轨迹，应用有证据支持的状态更新
    pub refinement_interval_secs: u64,
    /// WHALE 循环间隔 (秒), 默认 120s
    /// 每间隔运行一次 WHALE phase detection → optimize → evaluate → decide next phase
    /// ⛔ **规格声明，未接线（2026-10-09 核实）**：全仓零读点、无 `handle_whale`、
    ///    且 `rg 'whale|WHALE'` 在本 background_loop 目录下**只命中本字段自身**
    ///    ⇒ WHALE 循环目前**只存在于这两行注释里**。
    ///    ⇒ 处置：要么接 `handle_whale`（phase detection → optimize → evaluate → decide），
    ///    要么把这两行注释降级为「已放弃的设想」。⛔ 不要在不写注释的情况下删掉。
    pub whale_interval_secs: u64,
}

impl Default for BackgroundConfig {
    fn default() -> Self {
        Self {
            save_interval_secs: 30,
            consolidate_interval_secs: 60,
            evolve_interval_secs: 120,
            cleanup_interval_secs: 300,
            mine_interval_secs: 600,
            goal_interval_secs: 180,
            metacog_interval_secs: 600,
            thinking_interval_secs: 120,
            geo_update_interval_hours: 6,
            telemetry_interval_secs: 300,
            enabled: true,
            proxy_enabled: true,
            nt_world_crawl_interval_secs: 43200,
            world_prediction_interval_secs: 60,
            prediction_interval_secs: 60,
            evolution_interval_secs: 300,
            panorama_interval_secs: 600,
            exploration_interval_secs: 1800,
            enable_exploration: true,
            curiosity_interval_secs: 300,
            knowledge_chain_interval_secs: 3600,
            knowledge_aging_interval_secs: 86400,
            crystallization_interval_secs: 600,
            enable_auto_crystallize: true,
            tor_crawler_interval_secs: 3600,
            tor_crawler_search_queries: vec!["rust".into(), "coding".into(), "AI".into()],
            proxy_heartbeat_interval_secs: 30,
            nt_world_sense_interval_secs: 60,
            nt_act_voice_interval_secs: 5,
            always_on_interval_secs: 60,
            plugin_interval_secs: 30,
            scheduler_interval_secs: 60,
            kb_guard_interval_secs: 600,
            workspace_guard_interval_secs: 600,
            kb_backup_interval_secs: 21_600,
            consciousness_interval_secs: 600,
            efe_epistemic_scale: 0.0,
            refinement_interval_secs: 3600,
            whale_interval_secs: 120,
        }
    }
}

/// 轻量级遥测计数器
pub struct TelemetryCollector {
    pub seal_loop_count: AtomicU64,
    pub knowledge_mine_count: AtomicU64,
    pub absorb_count: AtomicU64,
    pub error_count: AtomicU64,
    pub started_at: tokio::time::Instant,
}

impl Default for TelemetryCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryCollector {
    pub(crate) fn new() -> Self {
        Self {
            seal_loop_count: AtomicU64::new(0),
            knowledge_mine_count: AtomicU64::new(0),
            absorb_count: AtomicU64::new(0),
            error_count: AtomicU64::new(0),
            started_at: tokio::time::Instant::now(),
        }
    }

    pub(crate) fn snapshot(&self) -> TelemetrySnapshot {
        TelemetrySnapshot {
            uptime_secs: self.started_at.elapsed().as_secs(),
            seal_loops: self.seal_loop_count.load(Ordering::Relaxed),
            knowledge_mines: self.knowledge_mine_count.load(Ordering::Relaxed),
            absorbs: self.absorb_count.load(Ordering::Relaxed),
            errors: self.error_count.load(Ordering::Relaxed),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TelemetrySnapshot {
    pub uptime_secs: u64,
    pub seal_loops: u64,
    pub knowledge_mines: u64,
    pub absorbs: u64,
    pub errors: u64,
}
