//! `nt_crystal_serve` — 晶体核心服务（二进制）。
//!
//! 对外只暴露**一个**模型 `neotrix-crystal`（OpenAI 兼容 `/v1`），
//! 内部在池子里自主选择可用模型（健康感知顺位尝试：连续失败降级 +
//! 冷却后重试 + 全灭时兜底全试）。
//!
//! 为何不用 `FallbackRouter::complete` 直接调度：它向链上所有候选
//! 转发同一份 `request`（含同一个 `request.model`），跨模型 id 的
//! fallback 会把错误模型名发给上游；晶体层改为按候选逐个改写
//! `request.model` 后直调 adapter，既保留自主选择语义，又保证
//! 每次外发的模型名正确（诚实注记，勿删）。
//!
//! 上游来源（启动时组装）：
//! 1. 本机 `opencode models` 即时表（Zen 匿名直连，免 key；缺 CLI 则跳过）；
//! 2. `CRYSTAL_ZEN_MODELS` 显式覆盖（逗号分隔 `opencode/<id>`，为空则不用）；
//! 3. `CRYSTAL_UPSTREAMS` 显式端点（`base|key|model` 逗号分隔，如 OpenRouter/Groq）。
//! 全空 → 拒绝启动（无灵魂不演戏，fail-closed）。
//!
//! 路由（执行契约见 `docs/plans/2026-09-25-neobot-sole-entry-audit.md` §4）：
//! `GET /v1/models`（单模型，需认证）/ `POST /v1/chat/completions`
//! （需认证；`stream:true` 走 SSE `data:` 行逐块流式，工具调用以独立
//! `tool_calls` 事件发出，最后 `data: [DONE]`，neobot 可解析）/
//! `GET /v1/capabilities`（需认证：模型 + 工具表 + 特性开关 + 版本 + 池状态）/
//! `POST /v1/agents/run`（需认证：服务端 agent 循环，neotrix 原生手）/
//! `POST /v1/admin/reload`（需认证：重读配置重建池）/
//! `GET /healthz`（开放：存活 + 版本 + 池状态）。只绑 127.0.0.1（本地优先，不对外）。
//!
//! 认证：`crystal.toml` 顶层 `token = "..."`（空 = legacy 开放 + 启动 warn；
//! 文件为空时可用 `CRYSTAL_TOKEN` 环境变量兜底）；置了就强制校验所有
//! `/v1/*` + `/admin/*` 的 `Authorization: Bearer <token>`，`/healthz` 恒开放。

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Component, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use neotrix::l1_action::nt_io::universal_model::openai_adapter::OpenAIUniversal;
use neotrix::l1_action::nt_io::universal_model::traits::UniversalModel;
use neotrix::l1_action::nt_io::nt_web_tools::{web_act_blocking, web_fetch_text_blocking, WebActHost};
use neotrix_types::llm_types::{LlmRequest, Message, Role};

use neotrix_gateway::skill_registry::{SkillQuery, SkillRegistry};
use neotrix_multi_agent::coordinator::{DecompositionStrategy, MultiAgentCoordinator};

use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;

const CRYSTAL_MODEL: &str = "neotrix-crystal";
/// 晶体服务版本（执行契约 v1；`/healthz` + `/capabilities` 自述）。
const CRYSTAL_VERSION: &str = "0.2.0";
const ZEN_BASE: &str = "https://opencode.ai/zen/v1";
/// CLI 缺席时的保底 Zen 表（以实测可用为准）。
const ZEN_FALLBACK: &[&str] = &["opencode/space-bunny-free", "opencode/big-pickle"];

fn env_or(key: &str, default: &str) -> String {
    match std::env::var(key) {
        Ok(v) if !v.trim().is_empty() => v.trim().to_owned(),
        _ => default.to_owned(),
    }
}

/// 插件清单的数据目录（`<dir>/plugins/*.json`）。
///
/// 与 `neobot` 的 `NeobotConfig` 同源：`NEOBOT_DATA_DIR` 优先，否则 `~/.neobot`。
/// 不引 `NeobotConfig` 只为读一个路径：本 bin 不构造完整配置，且
/// `from_env` 失败时仍要 fail-open 找到目录。
fn plugin_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("NEOBOT_DATA_DIR") {
        let dir = dir.trim();
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".neobot");
    }
    PathBuf::from(".neobot")
}

/// 已登记能力 id 的**并集**：市场清单 ∪ 脊柱（含 `plugin::` 热插件）。
///
/// 锁中毒 ⇒ 只返回市场清单（可见性 fail-open；执行仍由 `spine::dispatch`
/// fail-closed）。不在此处把脊柱 id 当「可执行」—— 可执行性另由
/// `executability` 判定。
fn known_capability_ids() -> Vec<String> {
    let mut ids: Vec<String> = nt_core_capability_tree::market::manifest_ids()
        .into_iter()
        .map(str::to_owned)
        .collect();
    let spine = nt_core_capability_tree::spine::global_spine();
    if let Ok(guard) = spine.lock() {
        for id in guard.ids() {
            if !ids.iter().any(|existing| existing == &id) {
                ids.push(id);
            }
        }
    }
    ids
}

/// 把脊柱发现的一条 manifest 能力投影成进程内插件名录记录。
///
/// id 保留 `plugin::` 前缀（与脊柱 id 逐字一致；不另造一套 id）。
/// 这是 B1 的落点：manifest 插件**不实现** `CrystalPlugin`，走
/// `register_meta` 快照登记。
fn manifest_plugin_record(
    d: &nt_core_capability_tree::spine::CapabilityDescriptor,
) -> neotrix::l5_cognition::nt_crystal_core::plugins::nt_plugin::PluginRecord {
    use neotrix::l5_cognition::nt_crystal_core::plugins::nt_plugin::{
        apex_of_group, PluginRecord,
    };
    let group = "integration";
    PluginRecord {
        id: d.id.clone(),
        version: if d.version.trim().is_empty() {
            "manifest".to_owned()
        } else {
            d.version.clone()
        },
        group: group.to_owned(),
        apex: apex_of_group(group).to_owned(),
        composes_from: Vec::new(),
        // manifest 是外部子进程能力：来源字段暂不臆造（grounding_gaps advisory）。
        source_refs: Vec::new(),
        // 外部子进程可能有副作用 ⇒ 缺省禁投机（安全侧）。
        speculation_safe: false,
        tool_scope: Vec::new(),
        payload_contract: String::new(),
        fan_out_safe: false,
        tool_quota: 100,
        capabilities: vec![d.id.clone()],
        summary: d.description.clone(),
    }
}

/// 一条**解析不了**的清单（文件名 + 原因 + id 线索）。
///
/// 2026-10-20 新增 `id_hint`：宿主据此决定「这条能力**要不要保活**」。
/// `id_hint = None` = **无法确定**这个文件对应哪个能力 id
/// ⇒ **不保活**（fail-closed：保活一个猜错的 id = 复活别人的能力）。
#[derive(Debug)]
struct BadManifest {
    /// 清单文件名。
    file: String,
    /// 人读原因（解析错误原文）。
    reason: String,
    /// 该文件**可能**对应的能力 id（`plugin::<name>`）；无法确定为 `None`。
    id_hint: Option<String>,
}

/// 一次插件热重载的结果（供 HTTP 层**如实**上报）。
#[derive(Debug)]
struct PluginReload {
    /// 换上的 id 数（新登记 + 原地替换）—— 跑的是**新**执行器。
    applied: usize,
    /// 摘掉的旧 id 数（清单里已消失）—— 能力**真的没了**。
    removed: usize,
    /// **本次保留**的 id（清单写坏 ⇒ 旧执行器继续服役）—— 跑的是**旧**执行器。
    ///
    /// 与 `applied` 严格区分：保留 ≠ 换新（新的没换上，还是旧的在跑）。
    kept: Vec<String>,
    /// 被换下、已入回滚栈的旧版本数。
    superseded: usize,
    /// 本次因**自报不健康**而被**自动换回上一版**的 id（ADR §6.3 自动回滚）。
    ///
    /// 空 = 本次没有能力被判不健康（**不是**「没体检」——体检恒做）。
    auto_rolled_back: Vec<String>,
    /// 自动回滚的**明细**（判据 + 补充说明）—— 如实上报，不只进日志。
    auto_rollback_details: Vec<nt_core_capability_tree::nt_rollback::AutoRollback>,
    /// 失败明细（`id` + 原因）。
    failures: Vec<(String, String)>,
    /// 名录登记失败。
    registry_failures: Vec<String>,
    /// **解析不了**的清单文件（`文件名` + 原因 + id 线索）—— 写坏 JSON 时必须看得见。
    bad_manifests: Vec<BadManifest>,
}

/// 从 `data_dir/plugins` 重新发现清单 → 脊柱，并把同源条目投影进插件名录。
///
/// 语义（2026-10-20 改）：**先换后摘**（事务化热替换）。
/// 旧语义是「先摘 `plugin::` 命名空间再重登」（因为 `register` 不覆盖）
/// ⇒ 摘除与重登之间是 **fail-closed 窗口**：调用返回 `Ok(None)`；
/// **清单写坏的那一次 reload 会把整层插件打趴下**。
/// 现语义：逐条 `replace`（清单没变的 id **全程可派发**），
/// 只摘「新集合里已不存在」的 id ⇒ 只有**真被删掉**的能力才会消失。
///
/// ## 2026-10-20 追加：「清单写坏 ⇒ 该能力保活」
///
/// 解析层跳过**写坏**的清单 ⇒ 该 id 不在新集合里 ⇒ 若不额外处理，它会被
/// 当成「已删除」而摘掉 ⇒ **一次编辑事故就能打掉正在服役的能力**。
/// ⇒ 解析层回传「坏文件 ⇒ id 线索」⇒ 本函数把它当**保留清单**交给枢纽
/// ⇒ 旧执行器继续服役，并在响应里**如实**上报（`kept` + `bad_manifests`）。
///
/// **「文件被删掉」必须照常消失**：被删的文件不在目录里 ⇒ 解析层**不给**
/// 线索 ⇒ 它不进保留清单 ⇒ 照常被摘。⇒ 「写坏」与「删掉」是两条不同的路径。
///
/// ## 2026-10-20 追加：自动回滚（ADR §6.3「回归指标越线自动 `replace(old)`」）
///
/// 换上之后**体检**：新执行器**自报不健康** ⇒ 立刻换回上一版 ⇒ 响应里的
/// `auto_rolled_back` 如实列出被换回的 id。
///
/// **入栈与体检都在枢纽内部完成**（`reload_plugin_entries_keeping`）：
/// 顺序不变量是「**旧版本先入回滚栈，再体检**」——体检时才知道「上一版」是谁。
/// 两步若分居两处 ⇒ 顺序迟早会错（一错就变成「自动回滚换回了更老的版本」
/// 或「无版本可退」）。⇒ 本函数**不再**重复入栈。
fn reload_manifest_plugins(data_dir: &std::path::Path) -> Result<PluginReload, String> {
    use neotrix::l5_cognition::nt_crystal_core::plugins::nt_plugin::replace_crystal_plugin_records;
    use neotrix_neobot::nt_capability_hub::ManifestDirSource;
    use nt_core_capability_tree::nt_hub::{CapabilityHub, PluginCapabilitySource};

    let source = ManifestDirSource::under_data_dir(data_dir);
    // 解析一次，两个消费方（脊柱 + 名录）共用同一份快照（不扫第二遍目录）。
    let entries = source.entries();
    // 逐文件扫描结果：解析不了的清单（如实上报，不只进日志）
    // + **保留清单**（写坏 ⇒ 旧执行器继续服役）。
    let mut bad_manifests: Vec<BadManifest> = Vec::new();
    let mut keep_ids: Vec<String> = Vec::new();
    for row in source.scan_report() {
        if let Err(reason) = row.result {
            if let Some(id) = row.name_hint.clone() {
                keep_ids.push(id);
            }
            bad_manifests.push(BadManifest {
                file: row.file,
                reason,
                id_hint: row.name_hint,
            });
        }
    }

    // 事务化热替换：先换后摘 ⇒ 无 fail-closed 窗口；
    // `keep_ids` 里的 id **不进** stale 摘除名单 ⇒ 写坏的那条**保活**。
    //
    // 枢纽内部顺带完成两件事（顺序不可拆）：
    // ① 换下来的旧版本**入回滚栈**（可手动回滚，ADR P0 硬验收）；
    // ② 换上之后**体检** ⇒ 自报不健康 ⇒ **自动换回上一版**（ADR §6.3）。
    let outcome = CapabilityHub::reload_plugin_entries_keeping(entries.clone(), &keep_ids);

    // 失败明细（含「旧版本入回滚栈失败」——由枢纽记账）。
    let failures: Vec<(String, String)> = outcome
        .failures
        .iter()
        .map(|f| (f.id.clone(), f.reason.clone()))
        .collect();
    // 自动回滚：如实上报（换回了谁 + 凭什么换的 + 换回来之后怎么样）。
    let auto_rollback_details = outcome.auto_rolled_back.clone();
    let auto_rolled_back: Vec<String> = auto_rollback_details
        .iter()
        .map(|r| r.id.clone())
        .collect();

    // 名录投影（进程内插件名录）：同源条目，id 与脊柱逐字一致。
    //
    // **被保留的能力也要留在名录里**：它还在服役（脊柱里仍有执行器），
    //    名录里却查不到 ⇒ 上报与事实不符（`/capabilities` 的 `crystal_plugins`
    //    会漏掉它）。⇒ 用脊柱里的描述补一条记录（脊柱是唯一真源）。
    let mut records: Vec<_> = entries
        .iter()
        .map(|e| manifest_plugin_record(&e.descriptor))
        .collect();
    if !outcome.kept.is_empty() {
        let descs = CapabilityHub::descriptors().unwrap_or_default();
        for id in outcome.kept.iter() {
            if let Some(d) = descs.iter().find(|d| &d.id == id) {
                records.push(manifest_plugin_record(d));
            }
        }
    }
    let registry_failures = replace_crystal_plugin_records(records);

    Ok(PluginReload {
        applied: outcome.applied.len(),
        removed: outcome.removed.len(),
        kept: outcome.kept,
        superseded: outcome.superseded.len(),
        auto_rolled_back,
        auto_rollback_details,
        failures,
        registry_failures,
        bad_manifests,
    })
}

/// 本机 `opencode models` 即时表（`opencode/<id>` 行；超时/缺席回空）。
fn zen_from_cli() -> Vec<String> {
    let output = std::process::Command::new("opencode")
        .arg("models")
        .output();
    let Ok(output) = output else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter(|l| {
            l.split_once('/')
                .map(|(p, m)| !p.trim().is_empty() && !m.trim().is_empty())
                .unwrap_or(false)
        })
        .map(str::to_owned)
        .collect()
}

/// 池成员（id 即外发模型名；adapter 不可 Clone，外包 Arc）。
struct PoolModel {
    id: String,
    adapter: Arc<OpenAIUniversal>,
}

/// 晶体可变内层（`RwLock` 守护：读多写少；`reload` 写锁换池，其余读锁快照）。
struct CrystalInner {
    models: Vec<PoolModel>,
    /// 为空 = legacy 开放（启动 warn）；非空 = 强制 Bearer 校验。
    token: String,
    discover_limit: usize,
    file_upstreams: Vec<UpstreamEntry>,
}

/// 晶体状态：RwLock 内层（池 + token + 配置）+ 健康账本（连续失败计数 + 末次失败时刻）。
struct CrystalState {
    inner: RwLock<CrystalInner>,
    health: Mutex<HashMap<String, (u32, Instant)>>,
    /// 浏览器工具宿主（lib `nt_web_tools::WebActHost`：CDP 引擎+常驻会话，懒启动；
    /// 内部 std Mutex + 常驻 runtime，blocking 线程内独占使用，绝不在 worker 直接 .await）。
    cdp: WebActHost,
    /// 热插件清单的数据目录（`<dir>/plugins/*.json`；默认 `~/.neobot`）。
    /// `/v1/capabilities/reload` 从这里重新发现 → 脊柱 + 进程内名录。
    plugin_data_dir: PathBuf,
    /// 回滚巡检的**统计**（如实上报，不静默）。
    sweep: Mutex<SweepStats>,
    /// 回滚巡检间隔（秒；`0` = 禁用）。
    sweep_interval_secs: u64,
}

/// 回滚巡检的**统计**（进程内计数）。
///
/// # 为什么要有计数（而不只记日志）
///
/// 日志会滚走、也会被人忽略 ⇒「坏版本还在服役」这件事必须有一个
/// **可查询**的出口（`/healthz` + `/v1/capabilities`）。
/// 特别地：**判不健康但没换回**的计数是本轮的关键读数
/// （它 =「坏能力仍在服役」的直接证据；不报 = 静默）。
#[derive(Debug, Default, Clone)]
struct SweepStats {
    /// 已完成的巡检轮数。
    sweeps: u64,
    /// 累计巡检的候选数（= 曾被热替换过、此刻仍活跃的 id 数）。
    inspected: u64,
    /// 累计**换回上一版**的次数。
    rolled_back: u64,
    /// 累计「判不健康但**没换回**」的次数（坏版本仍在服役 ⇒ 必须看得见）。
    unhealthy_not_swapped: u64,
    /// 累计「已从脊柱摘除 ⇒ 未复活」的次数（回滚栈随之清理）。
    not_in_spine: u64,
    /// 最近一轮的明细（id / 是否换回 / 依据；最多 64 条）。
    last: Vec<SweepStatEntry>,
}

/// 一条巡检明细（对外读数用）。
#[derive(Debug, Clone)]
struct SweepStatEntry {
    id: String,
    swapped_back: bool,
    reason: String,
}

/// 回滚巡检间隔（秒）的环境变量名。`0` = 禁用巡检。
///
/// **依据（诚实标注：待实测校准）**：仓内**没有**实测数据（能力从健康到
/// 不健康的时间分布无统计）⇒ **默认阈值 = 保守值**，理由与
/// `nt_rollback::DEFAULT_SWEEP_INTERVAL_SECS` 的注记相同。
const SWEEP_INTERVAL_ENV: &str = "CRYSTAL_ROLLBACK_SWEEP_SECS";

/// 连续失败达此数即降级（冷却期内排后面）。
const DEGRADE_AFTER: u32 = 2;
/// 降级冷却秒（到期重给机会）。
const COOLDOWN_SECS: u64 = 300;

impl CrystalState {
    /// 当前 token 快照（空 = legacy 开放）。
    fn current_token(&self) -> String {
        self.inner
            .read()
            .map(|g| g.token.clone())
            .unwrap_or_default()
    }

    /// 池快照（id + adapter Arc 克隆；读锁内复制，锁外再做网络 await，不阻塞 reload）。
    fn snapshot_pool(&self) -> Vec<(String, Arc<OpenAIUniversal>)> {
        self.inner
            .read()
            .map(|g| {
                g.models
                    .iter()
                    .map(|m| (m.id.clone(), Arc::clone(&m.adapter)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 配置快照（reload 在锁外重建池用）。
    fn config_view(&self) -> (usize, Vec<UpstreamEntry>) {
        self.inner
            .read()
            .map(|g| (g.discover_limit, g.file_upstreams.clone()))
            .unwrap_or((5, Vec::new()))
    }

    /// 降级名单（健康账本口径，各端点统一）。
    fn degraded_ids(&self) -> Vec<String> {
        self.health
            .lock()
            .map(|h| h.clone())
            .unwrap_or_default()
            .iter()
            .filter(|(_, (fails, _))| *fails >= DEGRADE_AFTER)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// 池 id + 降级名单（`/healthz`、`/capabilities`、`reload` 回应用）。
    fn pool_view(&self) -> (Vec<String>, Vec<String>) {
        let ids: Vec<String> = self
            .inner
            .read()
            .map(|g| g.models.iter().map(|m| m.id.clone()).collect())
            .unwrap_or_default();
        let degraded = self.degraded_ids();
        (ids, degraded)
    }

    /// 尝试顺序：健康在前，冷却中降级的沉底；全灭时原序全试（不静默失败）。
    fn order(&self) -> Vec<usize> {
        let ids: Vec<String> = self
            .inner
            .read()
            .map(|g| g.models.iter().map(|m| m.id.clone()).collect())
            .unwrap_or_default();
        let health = self.health.lock().map(|h| h.clone()).unwrap_or_default();
        let now = Instant::now();
        let mut ok = Vec::new();
        let mut cool = Vec::new();
        for (i, id) in ids.iter().enumerate() {
            match health.get(id) {
                Some((fails, at)) if *fails >= DEGRADE_AFTER
                    && now.duration_since(*at) < Duration::from_secs(COOLDOWN_SECS) =>
                {
                    cool.push(i)
                }
                _ => ok.push(i),
            }
        }
        ok.extend(cool);
        ok
    }

    fn record(&self, id: &str, success: bool) {
        if let Ok(mut health) = self.health.lock() {
            if success {
                health.remove(id);
            } else {
                let entry = health.entry(id.to_owned()).or_insert((0, Instant::now()));
                entry.0 += 1;
                entry.1 = Instant::now();
            }
        }
    }

    /// 换池（reload 写锁路径）：替换模型表 + 裁剪已摘除成员的健康记录。
    fn swap_pool(&self, pool: Vec<PoolModel>) -> (Vec<String>, Vec<String>) {
        let ids: Vec<String> = pool.iter().map(|m| m.id.clone()).collect();
        if let Ok(mut inner) = self.inner.write() {
            inner.models = pool;
        }
        if let Ok(mut health) = self.health.lock() {
            health.retain(|k, _| ids.iter().any(|id| id == k));
        }
        let degraded = self.degraded_ids();
        (ids, degraded)
    }

    /// 回滚巡检的对外读数（如实：含「坏版本仍在服役」的计数）。
    fn sweep_view(&self) -> serde_json::Value {
        let stats = self.sweep.lock().map(|s| s.clone()).unwrap_or_default();
        let last: Vec<serde_json::Value> = stats
            .last
            .iter()
            .map(|e| {
                serde_json::json!({
                    "id": e.id,
                    "swapped_back": e.swapped_back,
                    "reason": e.reason,
                })
            })
            .collect();
        serde_json::json!({
            // 巡检间隔（秒；0 = 禁用）。
            "interval_secs": self.sweep_interval_secs,
            // 确认窗口（连续几次判不健康才换回）。
            "confirm_sweeps": nt_core_capability_tree::nt_rollback::DEFAULT_CONFIRM_SWEEPS,
            "sweeps": stats.sweeps,
            "inspected": stats.inspected,
            "rolled_back": stats.rolled_back,
            // 「判不健康但没换回」= 坏能力**仍在服役**的次数（不许悄悄留着）。
            "unhealthy_not_swapped": stats.unhealthy_not_swapped,
            // 「已从脊柱摘除 ⇒ 未复活」的次数（能力都没了 ⇒ 不算「仍在服役」）。
            "not_in_spine": stats.not_in_spine,
            "last": last,
        })
    }
}

/// 跑一轮回滚巡检并**如实**记账 + 记日志。
///
/// # 为什么是独立函数（而不是塞进某个端点）
///
/// 巡检是**周期**动作：**绝不在请求路径上同步跑**
/// （一轮 = 每个候选一次 `health()`；对插件执行器 = 一次文件系统 `metadata`
/// ⇒ 阻塞 IO ⇒ 会拖慢正在服务的请求）。
///
/// # 判据
///
/// 见 `nt_rollback::sweep_unhealthy` 的文档（判据候选与**否决理由**都在那里）；
/// 本函数只负责**接线 + 如实上报**。
fn run_rollback_sweep(
    state: &CrystalState,
) -> Result<nt_core_capability_tree::nt_rollback::SweepReport, String> {
    use nt_core_capability_tree::nt_rollback::{sweep_unhealthy, SweepPolicy};
    let report = sweep_unhealthy(SweepPolicy::default())?;
    {
        let Ok(mut stats) = state.sweep.lock() else {
            return Err("巡检统计锁中毒".to_owned());
        };
        stats.sweeps += 1;
        stats.inspected += report.inspected as u64;
        stats.rolled_back += report.rolled_back.len() as u64;
        stats.unhealthy_not_swapped += report.unhealthy_not_swapped.len() as u64;
        stats.not_in_spine += report.not_in_spine.len() as u64;
        stats.last = report
            .verdicts
            .iter()
            .map(|v| SweepStatEntry {
                id: v.id.clone(),
                swapped_back: v.swapped_back,
                reason: v.reason.clone(),
            })
            .take(64)
            .collect();
    }
    // 日志：换回的、「不健康却没换回」的、「已消失因而未复活」的都要留痕（不静默）。
    for v in &report.verdicts {
        match (&v.health, v.swapped_back) {
            (_, true) => eprintln!(
                "nt_crystal_serve: 巡检自动回滚 {}（{}）: {}",
                v.id, v.reason, v.detail
            ),
            (None, false) => eprintln!(
                "nt_crystal_serve: 巡检发现 {} 已不在脊柱里 ⇒ 未复活: {}",
                v.id, v.detail
            ),
            (Some(h), false) if !h.is_healthy() => eprintln!(
                "nt_crystal_serve: 巡检判不健康但未换回 {}（{}）: {}",
                v.id, v.reason, v.detail
            ),
            _ => {}
        }
    }
    Ok(report)
}

/// 后台巡检任务：周期性地把「**换上之后**才坏」的能力换回上一版
/// （ADR §6.3「回归指标越线自动 `replace(old)`」的持续版）。
///
/// # 机制选择（为什么是 tokio 定时器 + 独立任务）
///
/// - **不在请求路径上**：巡检有自己的任务，请求处理器一行都不碰它；
/// - 每轮用 `spawn_blocking` 执行（`health()` 对插件执行器 = 一次文件系统
///   `metadata` ⇒ 阻塞 IO ⇒ 不能占住 async worker）；
/// - `MissedTickBehavior::Delay` ⇒ 机器卡顿时**不**堆积补偿轮次
///   （堆积 = 连续快速换回 = 抖动）。
///
/// `interval_secs = 0` ⇒ **禁用**（不 spawn 任务；日志明说）。
fn spawn_rollback_sweeper(state: Arc<CrystalState>, interval_secs: u64) {
    if interval_secs == 0 {
        eprintln!("nt_crystal_serve: 回滚巡检已禁用（间隔=0）");
        return;
    }
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(interval_secs));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        // `interval` 的**首次** tick 立即返回 ⇒ 吞掉它：启动期的体检由
        // `/reload` 那一步（换上那一刻）做 ⇒ 不必在启动瞬间重复一轮。
        ticker.tick().await;
        loop {
            ticker.tick().await;
            let st = Arc::clone(&state);
            match tokio::task::spawn_blocking(move || run_rollback_sweep(&st)).await {
                Ok(Ok(_)) => {}
                Ok(Err(e)) => eprintln!("nt_crystal_serve: 回滚巡检失败: {e}"),
                Err(e) => eprintln!("nt_crystal_serve: 回滚巡检任务异常: {e}"),
            }
        }
    });
}

/// Bearer 校验：token 为空即 legacy 开放（true）；否则必须
/// `Authorization: Bearer <token>` 精确匹配。
fn auth_ok(state: &Arc<CrystalState>, headers: &HeaderMap) -> bool {
    let token = state.current_token();
    if token.trim().is_empty() {
        return true;
    }
    let Some(value) = headers.get(axum::http::header::AUTHORIZATION) else {
        return false;
    };
    let Ok(text) = value.to_str() else {
        return false;
    };
    let Some(bearer) = text.strip_prefix("Bearer ") else {
        return false;
    };
    bearer == token
}

fn unauthorized() -> axum::response::Response {
    (
        StatusCode::UNAUTHORIZED,
        axum::Json(serde_json::json!({ "error": "unauthorized" })),
    )
        .into_response()
}

/// 晶体配置文件（项目主代码配置：`neotrix-core/config/crystal.toml`；
/// 路径可用 `CRYSTAL_CONFIG` 覆盖；缺失即跳过，不挡启动）。
#[derive(Debug, serde::Deserialize)]
struct CrystalFile {
    port: Option<u16>,
    discover_limit: Option<usize>,
    /// 认证 token（执行契约 v1）：空/缺省 = legacy 开放 + 启动 warn；
    /// 置了就强制校验所有 `/v1/*` + `/admin/*` 的 `Authorization: Bearer`。
    #[serde(default)]
    token: String,
    #[serde(default)]
    upstream: Vec<UpstreamEntry>,
}

#[derive(Debug, serde::Deserialize, Clone)]
struct UpstreamEntry {
    #[serde(default)]
    name: String,
    base_url: String,
    #[serde(default)]
    api_key: String,
    #[serde(default)]
    models: Vec<String>,
}

fn config_path() -> Option<std::path::PathBuf> {
    if let Ok(p) = std::env::var("CRYSTAL_CONFIG") {
        let trimmed = p.trim();
        if !trimmed.is_empty() {
            return Some(std::path::PathBuf::from(trimmed));
        }
    }
    let local = std::path::PathBuf::from("neotrix-core/config/crystal.toml");
    if local.is_file() {
        return Some(local);
    }
    None
}

/// 文件配置快照（`None` = 无文件/空文件/解析失败，调用方沿用旧快照，
/// 绝不在解析失败时静默丢 token——fail-safe）。
struct FileConfig {
    port: Option<u16>,
    discover_limit: usize,
    upstreams: Vec<UpstreamEntry>,
    token: String,
}

fn load_file() -> Option<FileConfig> {
    let path = config_path()?;
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    if text.trim().is_empty() {
        return None;
    }
    match toml::from_str::<CrystalFile>(&text) {
        Ok(cfg) => Some(FileConfig {
            port: cfg.port,
            discover_limit: cfg.discover_limit.unwrap_or(5).clamp(1, 20),
            upstreams: cfg.upstream,
            token: cfg.token.trim().to_owned(),
        }),
        Err(e) => {
            eprintln!("nt_crystal_serve: config parse failed ({}), ignoring file", e);
            None
        }
    }
}

/// 探活第三方端点（key 只进 header，不打日志）。
/// 代理与 NO_PROXY（含默认回环）同 fetch.rs 律：配代理后 127.0.0.1 仍直连。
fn proxy_from_env_local() -> Option<reqwest::Url> {
    ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"]
        .iter()
        .find_map(|k| std::env::var(k).ok())
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .and_then(|s| reqwest::Url::parse(&s).ok())
}

fn no_proxy_hit_local(host: &str) -> bool {
    let h = host.trim().trim_end_matches('.').to_lowercase();
    if h.is_empty() {
        return false;
    }
    if h == "localhost" || h == "127.0.0.1" || h == "::1" {
        return true;
    }
    ["NO_PROXY", "no_proxy"]
        .iter()
        .find_map(|k| std::env::var(k).ok())
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .any(|rule| {
            let r = rule.trim_end_matches('.').to_lowercase();
            if r == "*" {
                true
            } else if let Some(suffix) = r.strip_prefix('.') {
                h == suffix || h.ends_with(&format!(".{suffix}"))
            } else {
                h == r
            }
        })
}

fn discover_upstream(base: &str, key: &str) -> Vec<String> {
    let mut builder = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(10));
    if let Some(proxy) = proxy_from_env_local() {
        builder = builder.proxy(reqwest::Proxy::custom(move |url| {
            if no_proxy_hit_local(url.host_str().unwrap_or("")) {
                None
            } else {
                Some(proxy.clone())
            }
        }));
    }
    let Ok(client) = builder.build() else {
        return Vec::new();
    };
    let url = format!("{}/models", base.trim_end_matches('/'));
    let resp = client.get(&url).bearer_auth(key).send();
    let Ok(resp) = resp else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }
    resp.json::<serde_json::Value>()
        .ok()
        .and_then(|v| v.get("data").and_then(|d| d.as_array()).cloned())
        .map(|arr| {
            arr.iter()
                .filter_map(|m| m.get("id").and_then(|v| v.as_str()).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}
fn build_pool(file_upstreams: &[UpstreamEntry], discover_limit: usize) -> Result<Vec<PoolModel>, String> {
    let mut pool: Vec<PoolModel> = Vec::new();
    // 1) 显式 Zen 表优先；2) 本机 CLI 即时表；3) 保底表。
    let explicit: Vec<String> = env_or("CRYSTAL_ZEN_MODELS", "")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let mut zen: Vec<String> = if explicit.is_empty() {
        zen_from_cli()
    } else {
        explicit
    };
    if zen.is_empty() {
        zen = ZEN_FALLBACK.iter().map(|s| (*s).to_owned()).collect();
    }
    for id in &zen {
        // Zen HTTP 口要裸模型名（`opencode/` 前缀只在 CLI 侧有效，直发会被拒）。
        let wire = id.strip_prefix("opencode/").unwrap_or(id);
        let model = OpenAIUniversal::new(String::new(), wire)
            .with_base_url(ZEN_BASE)
            .with_zen_anonymous(true);
        pool.push(PoolModel { id: wire.to_owned(), adapter: Arc::new(model) });
    }
    // 4) 显式上游（base|key|model 逗号分隔）。
    for item in env_or("CRYSTAL_UPSTREAMS", "").split(',') {
        let parts: Vec<&str> = item.split('|').map(str::trim).collect();
        if parts.len() != 3 || parts.iter().any(|p| p.is_empty()) {
            continue;
        }
        let model = OpenAIUniversal::new(parts[1].to_owned(), parts[2])
            .with_base_url(parts[0]);
        pool.push(PoolModel { id: parts[2].to_owned(), adapter: Arc::new(model) });
    }
    // 5) 配置文件上游（第三方模型库）：逐个探活，只链活的。
    for entry in file_upstreams {
        let name = if entry.name.trim().is_empty() { entry.base_url.clone() } else { entry.name.clone() };
        let base = entry.base_url.trim().trim_end_matches('/').to_owned();
        if base.is_empty() {
            eprintln!("nt_crystal_serve: upstream '{name}' skipped (empty base_url)");
            continue;
        }
        let ids: Vec<String> = if entry.models.is_empty() {
            let found = discover_upstream(&base, &entry.api_key);
            if found.is_empty() {
                eprintln!("nt_crystal_serve: upstream '{name}' dead or key rejected, skipped");
                continue;
            }
            found.into_iter().take(discover_limit).collect()
        } else {
            entry.models.clone()
        };
        // 显式 models 不再探活（以配置为准，跑轮失败由健康账本降级）。
        for id in &ids {
            let model = OpenAIUniversal::new(entry.api_key.clone(), id).with_base_url(&base);
            pool.push(PoolModel { id: id.clone(), adapter: Arc::new(model) });
        }
        eprintln!("nt_crystal_serve: upstream '{name}' ok ({} models)", ids.len());
    }
    if pool.is_empty() {
        return Err("no upstream models (opencode CLI missing and CRYSTAL_UPSTREAMS empty)".to_owned());
    }
    Ok(pool)
}

fn role_of(role: &str) -> Role {
    match role.trim().to_lowercase().as_str() {
        "system" => Role::System,
        "assistant" => Role::Assistant,
        "tool" => Role::Tool,
        _ => Role::User,
    }
}

async fn handle_models(
    axum::extract::State(state): axum::extract::State<Arc<CrystalState>>,
    headers: HeaderMap,
) -> axum::response::Response {
    if !auth_ok(&state, &headers) {
        return unauthorized();
    }
    axum::Json(serde_json::json!({
        "object": "list",
        "data": [{ "id": CRYSTAL_MODEL, "object": "model", "owned_by": "neotrix" }],
    }))
    .into_response()
}

async fn handle_health(
    axum::extract::State(state): axum::extract::State<Arc<CrystalState>>,
) -> axum::Json<serde_json::Value> {
    // /healthz 恒开放（探活与版本自述不设门）。
    let (ids, degraded) = state.pool_view();
    axum::Json(serde_json::json!({
        "ok": true,
        "model": CRYSTAL_MODEL,
        "crystal_version": CRYSTAL_VERSION,
        "pool": ids,
        "degraded": degraded,
        // 回滚巡检读数（如实：含「坏能力仍在服役」的计数）。
        "rollback_sweep": state.sweep_view(),
    }))
}

/// `/capabilities/invoke`：**在晶体侧真实执行**一个已上架能力。
///
/// # 为什么要有这个端点（2026-10-08）
///
/// 能力执行器住在 `neotrix-core`，而 `neotrix-neobot`（CLI / 桌面 / 渠道）
/// **不得反向依赖 core**（`core → neobot` 固定方向）⇒ 那些进程里派发表恒空
/// ⇒ `capability_invoke` 恒返回 `CAPABILITY_BODY_NOT_EXECUTED`。
///
/// 晶体服务端是**唯一同时持有 core + neobot 的进程**，且 neobot 侧**已经有**
/// 与它配对的 HTTP 客户端（`nt_core.rs` 的 `/capabilities`、`/agents/run`）。
/// ⇒ 最优解不是让 neobot 依赖 core，而是**让晶体成为能力宿主**：
/// 薄客户端把调用**代理**给晶体。**不需要反转依赖，也不需要新 crate。**
///
/// 契约：`{ "id": "<tree id>", "input": <任意 JSON> }`
/// ⇒ `{ ok, id, executed, output | error }`。
/// 失败一律 `ok:false` 并给出**分类原因**；绝不以空结果冒充成功
///   （与 `run_capability_call` 的 fail-closed 一致）。
async fn handle_capability_invoke(
    axum::extract::State(state): axum::extract::State<Arc<CrystalState>>,
    headers: HeaderMap,
    body: Option<axum::Json<serde_json::Value>>,
) -> axum::response::Response {
    if !auth_ok(&state, &headers) {
        return unauthorized();
    }
    use neotrix::l1_action::nt_act::nt_act_trade::tree_dispatch::ensure_trade_dispatchers;

    let Some(axum::Json(payload)) = body else {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({ "ok": false, "error": "body 不是 JSON 对象" })),
        )
            .into_response();
    };
    let Some(id) = payload.get("id").and_then(|v| v.as_str()).map(str::to_owned) else {
        return (
            StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({ "ok": false, "error": "缺 id" })),
        )
            .into_response();
    };
    let input = payload
        .get("input")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));

    // 准入 = 市场清单 **或** 脊柱已登记（含 `plugin::` 热插件）。
    // 此前只认编译期清单 ⇒ 插件明明在脊柱里也被 404（B3）。
    ensure_trade_dispatchers();
    // memory 层的贸易能力自己登记自己（L1 不得引 L4 ⇒ 不能在贸易层登记）。
    neotrix::l4_emotion::nt_memory::nt_trade_product_spec::ensure_product_spec_dispatcher();
    // 生产物流能力同理：自注册（清单对账门看的是 tree_dispatch.rs）。
    neotrix::l1_action::nt_act::nt_act_trade::production_logistics::ensure_production_logistics_dispatcher();
    neotrix::l1_action::nt_act::nt_act_trade::finance_compliance::ensure_finance_compliance_dispatcher();
    let entry = nt_core_capability_tree::market::manifest_entry(&id);
    let in_spine = match nt_core_capability_tree::nt_hub::CapabilityHub::contains(&id) {
        Ok(v) => v,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({
                    "ok": false, "id": id, "executed": false,
                    "error": format!("脊柱不可用: {e}"),
                })),
            )
                .into_response()
        }
    };
    if entry.is_none() && !in_spine {
        return (
            StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({
                "ok": false, "id": id, "executed": false,
                "error": format!("能力未上架: {id}"),
                "known": known_capability_ids(),
            })),
        )
            .into_response();
    }

    // S2 迁移（2026-10-09）：`dispatch::dispatch` → `spine::dispatch`（口径统一，非行为变更）。
    // 迁移后若 id 只在派发表不在脊柱 ⇒ `Ok(None)`，而下方 `Ok(None)` 臂
    //    **已 fail-closed**（404 + `executed:false`），不会静默成功。
    let dispatched = nt_core_capability_tree::spine::dispatch(
        &id,
        input,
        neotrix_neobot::nt_capability_canary::DEFAULT_SESSION,
    );
    let fut = match dispatched {
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({ "ok": false, "id": id, "executed": false, "error": format!("派发表不可用: {e}") })),
            )
                .into_response()
        }
        // 本进程也没有实现 ⇒ fail-closed，并把清单声称的可执行性如实带回
        //    （运行时插件没有清单条目 ⇒ 标 `runtime-unregistered`，不冒充可执行）。
        Ok(None) => {
            let declared = entry
                .map(|e| format!("{:?}", e.executability))
                .unwrap_or_else(|| "runtime-unregistered".to_owned());
            return (
                StatusCode::NOT_FOUND,
                axum::Json(serde_json::json!({
                    "ok": false, "id": id, "executed": false,
                    "error": "本进程未注册该能力的派发实现",
                    "declared_executability": declared,
                })),
            )
                .into_response()
        }
        Ok(Some(f)) => f,
    };

    // 这里**不能**用 `block_on_dispatch`：本 handler 已在 axum 的 tokio
    //    runtime 内，`block_on` 会 panic（`Cannot start a runtime from within a
    //    runtime`），既有实现正是因此直接返回
    //    「已在 async runtime 内，不能 block_on」⇒ 端点形同虚设。
    //    ⇒ 异步宿主就该**直接 await**（`DispatchFn` 的 future 是 `Send`）。
    //    顺带加真实超时，避免一个卡死能力挂住整个 HTTP 连接。
    const CAPABILITY_INVOKE_TIMEOUT_MS: u64 = 120_000;
    let outcome = match tokio::time::timeout(
        std::time::Duration::from_millis(CAPABILITY_INVOKE_TIMEOUT_MS),
        fut,
    )
    .await
    {
        Ok(r) => r,
        Err(_) => Err(format!(
            "DISPATCH_TIMEOUT:能力超过 {CAPABILITY_INVOKE_TIMEOUT_MS}ms 未返回"
        )),
    };
    match outcome {
        Ok(output) => axum::Json(serde_json::json!({
            "ok": true, "id": id, "executed": true, "output": output
        }))
        .into_response(),
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            axum::Json(serde_json::json!({ "ok": false, "id": id, "executed": false, "error": e })),
        )
            .into_response(),
    }
}

/// 服务端 agent 循环实际可用的 neotrix 原生手（`/capabilities` 广播表与
/// `run_agent_loop` 的执行能力必须一致，增工具先增实现再增表）。
fn agent_tool_table() -> serde_json::Value {
    serde_json::json!([
        { "name": "skills_search", "description": "neotrix 原生 skill_registry 检索（scan + search），只读" },
        { "name": "memory_recall", "description": "neotrix 侧记忆体读贯通；未接线时如实降级，用客户端 memory" },
        { "name": "coordinator_plan", "description": "multi-agent coordinator 只读规划（create_plan，不执行）" },
        { "name": "workspace_read", "description": "workspace 内文件读取（禁..与 workspace 外绝对路径）" },
        { "name": "workspace_write", "description": "workspace 内文件写入（禁..与 workspace 外绝对路径）" },
        { "name": "workspace_bash", "description": "workspace 内 shell 执行（cwd 锁定，禁..，workspace 外绝对路径拒绝）" },
        { "name": "web_search", "description": "联网搜索（DDG/Wikipedia 回退，证据标注；count 缺省 5 上限 10）" },
        { "name": "web_fetch", "description": "抓取网页正文（Http 后端；只允许 http/https，4000 字截断）" },
        { "name": "web_act", "description": "真机操控（headless Chrome CDP；会话续存——op 序列共享同一页面（serve 级单实例）；navigate/click/type/text/shot/js/reset/newtab/switchtab/closetab 真多标签；switchtab 下标放 text；selector 为 CSS；js 脚本放 text）" },
    ])
}

/// neotrix 侧记忆体是否可读（经验库目录存在且有审计/KB 文件即有）。
fn neotrix_memory_available() -> bool {
    memory_sources().0
}

/// 查询分词：ASCII 词（≥2）+ CJK bigram（中英混排整词子串命中率太低）。
/// 2026-10-10: 分词唯一实现收至 `neotrix_types::nt_text_util::recall_tokens`
/// （与晶体任务环共用）；大小写敏感的有序 Vec 形状保留（serve 查询语义）。
/// 重建注：本委托曾被他窗回退，经裁决重建（见 nt_text_util 模块头注记）。
fn recall_keywords(query: &str) -> Vec<String> {
    neotrix_types::nt_text_util::recall_tokens(query, false)
}
fn try_neotrix_memory_recall(query: &str) -> Option<String> {
    let (ok, files, kb) = memory_sources_full();
    if !ok {
        return None;
    }
    // 经验 recall：在 neotrix 自身经验库里按分词命中行，回最新 5 条
    // （每条截 200 字，总上限 1500 字）。无命中回 None（调用方用客户端 memory）。
    // 注意：命中内容会进上游 prompt（与 workspace 内容同信任边界：用户自己的数据）。
    let keywords: Vec<String> = recall_keywords(query);
    if keywords.is_empty() {
        return None;
    }
    let mut hits: Vec<String> = Vec::new();
    let mut push_line = |line: &str, tag: &str| {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.len() < 8 {
            return;
        }
        let score: usize = keywords.iter().filter(|k| trimmed.contains(k.as_str())).count();
        if score == 0 {
            return;
        }
        let snippet: String = trimmed.chars().take(200).collect();
        hits.push(format!("[{tag}:{score}] {snippet}"));
    };
    if let Some(kb_text) = kb {
        for line in kb_text.lines() {
            push_line(line, "kb");
        }
    }
    for path in files.into_iter().take(5) {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        let start = lines.len().saturating_sub(200);
        let tag = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("audit")
            .to_owned();
        for line in &lines[start..] {
            push_line(line, &tag);
        }
    }
    if hits.is_empty() {
        return None;
    }
    // 新的在后就是更新的（审计尾部 + 文件按 mtime 倒序），取末尾 5 条。
    let tail: Vec<String> = hits.into_iter().rev().take(5).collect();
    let mut out = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
    if out.chars().count() > 1500 {
        out = out.chars().take(1500).collect();
    }
    Some(out)
}

/// 经验库源（目录 + 最新审计文件倒序 + KB 文本）。
fn memory_sources_full() -> (bool, Vec<std::path::PathBuf>, Option<String>) {
    let (ok, files) = memory_sources();
    if !ok {
        return (false, Vec::new(), None);
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let kb = std::fs::read_to_string(format!("{home}/.neotrix/KB_BRAIN_TASKS.md")).ok();
    (true, files, kb)
}

fn memory_sources() -> (bool, Vec<std::path::PathBuf>) {
    let home = std::env::var("HOME").unwrap_or_default();
    if home.is_empty() {
        return (false, Vec::new());
    }
    let dir = std::path::PathBuf::from(format!("{home}/.neotrix"));
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return (false, Vec::new());
    };
    let mut files: Vec<(std::time::SystemTime, std::path::PathBuf)> = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !name.starts_with("audit_") || !name.ends_with(".jsonl") {
            continue;
        }
        let mtime = entry.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
        files.push((mtime, path));
    }
    if files.is_empty() {
        return (false, Vec::new());
    }
    files.sort_by(|a, b| b.0.cmp(&a.0));
    (true, files.into_iter().map(|(_, p)| p).collect())
}

async fn handle_capabilities(
    axum::extract::State(state): axum::extract::State<Arc<CrystalState>>,
    headers: HeaderMap,
) -> axum::response::Response {
    if !auth_ok(&state, &headers) {
        return unauthorized();
    }
    let (ids, degraded) = state.pool_view();
    let memory_read = neotrix_memory_available();
    // `hot_reload` 的真实含义（2026-10-08 修正）：它**只**重载 LLM provider 池
    //    （`handle_reload` 走 `load_file` + `build_pool`），**不**重载能力/插件。
    //    此前此处笼统写 `true`，会被读成「能力插件也能热插拔」——那是假的。
    //    ⇒ 拆成两个字段，各自说清边界。
    //
    // 必须**先**幂等注册派发器再统计：否则本进程刚起时 `dispatchable_now`
    //    恒为空（注册只在 invoke 路径里发生）⇒ 上报与事实不符，正是本轮在治的病。
    neotrix::l1_action::nt_act::nt_act_trade::tree_dispatch::ensure_trade_dispatchers();
    // memory 层的贸易能力自己登记自己（L1 不得引 L4 ⇒ 不能在贸易层登记）。
    neotrix::l4_emotion::nt_memory::nt_trade_product_spec::ensure_product_spec_dispatcher();
    // 生产物流能力同理：自注册（清单对账门看的是 tree_dispatch.rs）。
    neotrix::l1_action::nt_act::nt_act_trade::production_logistics::ensure_production_logistics_dispatcher();
    neotrix::l1_action::nt_act::nt_act_trade::finance_compliance::ensure_finance_compliance_dispatcher();
    // 能力 id = 市场清单 ∪ 脊柱（`plugin::` 热插件也必须在 ids 里，
    // 否则「装了却看不见」；dispatchable 再按可执行性过滤）。
    let mut capability_ids: Vec<String> = nt_core_capability_tree::market::manifest_ids()
        .into_iter()
        .map(str::to_owned)
        .collect();
    // 晶体插件登记态快照（锁中毒 ⇒ 空列表，调用方看到"暂时查不到"）。
    let crystal_plugins =
        neotrix::l5_cognition::nt_crystal_core::plugins::nt_plugin::crystal_plugin_ids();
    // S2 迁移：与 neobot 侧 `dispatchable_ids()` 统一到 `spine.executability`
    // （派生的可执行性：未登记/不健康/清单 Scaffold 均降级），不再问 Table
    // 「有没有 fn 指针」——后者不问健康，会把**已挂掉**的能力报成可调。
    let spine = nt_core_capability_tree::spine::global_spine();
    let dispatchable: Vec<String> = match spine.lock() {
        // 不用 `expect`：本函数是 HTTP 处理器，锁中毒时 `panic` 会**打挂整个 serve 进程**，
        //    而这条端点的全部价值只是「列一遍可派发能力」。取不到就报空列表 + 记日志，
        //    让调用方看到「暂时查不到」，而不是让整个服务消失。
        Err(_) => {
            eprintln!("[crystal] 脊柱锁已中毒，本次 /capabilities 上报为空列表");
            Vec::new()
        }
        Ok(spine_guard) => {
            for id in spine_guard.ids() {
                if !capability_ids.iter().any(|existing| existing == &id) {
                    capability_ids.push(id);
                }
            }
            capability_ids
                .iter()
                .filter(|id| {
                    spine_guard.executability(id)
                        == nt_core_capability_tree::market::Executability::Executable
                })
                .cloned()
                .collect()
        }
    };
    axum::Json(serde_json::json!({
        "model": CRYSTAL_MODEL,
        "crystal_version": CRYSTAL_VERSION,
        "tools": agent_tool_table(),
        "features": {
            "agent_run": true,
            "memory_read": memory_read,
            // 只重载 LLM provider 池
            "hot_reload_providers": true,
            // 能力调用端点（本进程持有派发器 ⇒ 可真实执行）
            "capability_invoke": true,
            // 晶体插件热插拔（2026-10-09 接通）：有登记即 true，
            // 登记清单见同级 `crystal_plugins`。零登记时如实 false。
            "hot_reload_capabilities": !crystal_plugins.is_empty(),
            // 本进程已登记的晶体插件 id（`register_crystal_plugin` 快照）。
            "crystal_plugins": crystal_plugins,
        },
        "capabilities": {
            "invoke_path": "/v1/capabilities/invoke",
            "reload_path": "/v1/capabilities/reload",
            "rollback_path": "/v1/capabilities/rollback",
            // 有几项能力存着上一版（可回滚）。
            "rollback_ready": nt_core_capability_tree::nt_rollback::rollbackable_ids().len(),
            // 回滚巡检读数（如实：换回了几个 / 几个不健康却没换回）。
            "rollback_sweep": state.sweep_view(),
            "ids": capability_ids,
            "dispatchable_now": dispatchable,
        },
        "pool": { "count": ids.len(), "degraded": degraded },
    }))
    .into_response()
}

/// `/v1/capabilities/reload` 的响应体（抽成函数 ⇒ 口径**可测**）。
///
/// # 口径（不许含糊）
///
/// - `ok` 只回答「**这次 reload 本身**成不成功」：清单解析失败 / 登记失败 /
///   名录失败 / 市场清单失败 ⇒ `ok=false`。**自动回滚不参与 `ok`**——
///   reload 成功 ≠ 能力健康（ADR §6.3：换上去之后体检，不健康就换回来）；
///   把自动回滚算进 `ok` 会让「回滚救了场」被上报成「reload 失败」。
/// - `auto_rolled_back` 如实列出**本次因自报不健康而被自动换回**的 id；
///   `auto_rollback_details` 给出每条的判据与说明（事后才判得清对错）。
fn plugin_reload_json(
    reload: &PluginReload,
    market: &Result<usize, String>,
) -> serde_json::Value {
    let failures_json: Vec<serde_json::Value> = reload
        .failures
        .iter()
        .map(|(id, reason)| serde_json::json!({ "id": id, "reason": reason }))
        .collect();
    let bad_json: Vec<serde_json::Value> = reload
        .bad_manifests
        .iter()
        .map(|b| serde_json::json!({
            "file": b.file,
            "reason": b.reason,
            // 该文件**可能**对应哪个 id；`null` = 无法确定 ⇒ **未保活**。
            "id_hint": b.id_hint,
        }))
        .collect();
    let auto_json: Vec<serde_json::Value> = reload
        .auto_rollback_details
        .iter()
        .map(|r| serde_json::json!({
            "id": r.id,
            "reason": r.reason,
            "detail": r.detail,
            "rolled_back": r.rolled_back,
        }))
        .collect();
    let (market_entries, market_error) = match market {
        Ok(n) => (*n, serde_json::Value::Null),
        Err(e) => (
            nt_core_capability_tree::market::manifest_ids().len(),
            serde_json::Value::String(e.clone()),
        ),
    };
    serde_json::json!({
        "ok": reload.failures.is_empty()
            && reload.registry_failures.is_empty()
            && reload.bad_manifests.is_empty()
            && market.is_ok(),
        // 本次**换上**的 id 数（跑的是新执行器）。
        "applied": reload.applied,
        // 本次**摘除**的 id 数（清单被删了 ⇒ 能力真的没了）。
        "removed": reload.removed,
        // 本次**保留**的 id（清单写坏 ⇒ 旧执行器继续服役；跑的是旧版）。
        // 与 `applied` 严格区分：保留 ≠ 换新。
        "kept": reload.kept,
        "superseded": reload.superseded,
        // 本次**自动回滚**的 id（换上后自报不健康 ⇒ 已换回上一版，ADR §6.3）。
        "auto_rolled_back": reload.auto_rolled_back,
        // 自动回滚的明细（判据 + 说明）—— 如实上报，不只进日志。
        "auto_rollback_details": auto_json,
        "rollback_ready": nt_core_capability_tree::nt_rollback::rollbackable_ids().len(),
        "failures": failures_json,
        "registry_failures": reload.registry_failures,
        "bad_manifests": bad_json,
        // `entries == 0` = 没有运行时清单文件（继续用编译期清单，不是错误）。
        "market": {
            "reloaded": market.is_ok() && market_entries > 0,
            "entries": market_entries,
            "error": market_error,
        },
    })
}

/// `/v1/capabilities/reload`：重新发现 `data_dir/plugins/*.json` → 脊柱 + 名录，
/// **并**热重载市场清单（`config/market-manifest.json`）。
///
/// 语义（2026-10-20 改）：**先换后摘**的事务化热替换 ⇒ 清单没变的 id
/// 全程可派发（无 fail-closed 窗口）；只有清单里**不再出现**的能力才消失。
/// 「不再出现」分两种，**处置不同**（2026-10-20 追加）：
/// - **清单写坏**（解析层跳过坏文件）⇒ 该 id **保活**（旧执行器继续服役）
///   ⇒ 响应 `kept` 如实列出被保住的 id，`bad_manifests` 给出文件与原因；
/// - **清单被删了**（文件不在目录里 ⇒ 没有线索）⇒ 该 id **照常消失**
///   ⇒ 响应 `removed` 如实列出。
/// 被换下的旧版本入**回滚栈** ⇒ 可用 `/v1/capabilities/rollback` 换回；
/// 能力被彻底移除时**清掉**其回滚栈历史（否则已删能力会被回滚复活）。
///
/// **换上之后体检 ⇒ 自报不健康 ⇒ 自动换回上一版**（ADR §6.3）：
/// 响应 `auto_rolled_back` 如实列出被换回的 id（**不**影响 `ok`）。
///
/// **市场清单热更失败 ⇒ 旧清单原封不动**（fail-closed：不得把「已上架能力」
/// 悄悄变成「没上架」）；失败原因在响应的 `market.error` 里。
async fn handle_capabilities_reload(
    axum::extract::State(state): axum::extract::State<Arc<CrystalState>>,
    headers: HeaderMap,
) -> axum::response::Response {
    if !auth_ok(&state, &headers) {
        return unauthorized();
    }
    let dir = state.plugin_data_dir.clone();
    // 插件清单 + 市场清单**同一个端点**热更 ⇒ 两个平面语义一致
    // （此前插件侧已热更、市场侧仍要重启进程）。
    let outcome = tokio::task::spawn_blocking(move || {
        let plugins = reload_manifest_plugins(&dir)?;
        let market = nt_core_capability_tree::market::reload_runtime_manifest();
        Ok::<_, String>((plugins, market))
    })
    .await;
    match outcome {
        Ok(Ok((reload, market))) => axum::Json(plugin_reload_json(&reload, &market)).into_response(),
        Ok(Err(e)) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "ok": false, "error": e })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({
                "ok": false,
                "error": format!("reload 任务失败: {e}"),
            })),
        )
            .into_response(),
    }
}

/// `/v1/capabilities/rollback`：把能力换回**上一版**。
///
/// 入参（body 可空）：
/// - `{"id": "plugin::foo"}` —— 回滚指定插件能力；
/// - `{"all": true}` 或空 body —— 回滚**全部**可回滚插件能力；
/// - `{"scope": "market"}` —— 回滚**市场清单**（`config/market-manifest.json`）一版。
///
/// 语义：回滚栈里存的是**热替换时换下来的旧执行器**；换回走
/// `Spine::replace`（事务化）⇒ 换回期间该能力**始终有执行器**。
/// 被换下的当前版本压回栈顶 ⇒ **回滚可逆**（再调一次即前滚）。
/// **已从脊柱摘掉的能力不得被复活**（守卫在 `nt_rollback::rollback` 里）。
async fn handle_capabilities_rollback(
    axum::extract::State(state): axum::extract::State<Arc<CrystalState>>,
    headers: HeaderMap,
    body: String,
) -> axum::response::Response {
    if !auth_ok(&state, &headers) {
        return unauthorized();
    }
    // 入参解析：空 body ⇒ 全部回滚；否则要 `id` / `all` / `scope`。
    let trimmed = body.trim();
    let parsed: Option<serde_json::Value> = if trimmed.is_empty() {
        None
    } else {
        match serde_json::from_str::<serde_json::Value>(trimmed) {
            Ok(v) => Some(v),
            Err(e) => {
                return (
                    StatusCode::BAD_REQUEST,
                    axum::Json(serde_json::json!({
                        "ok": false,
                        "error": format!("body 不是合法 JSON: {e}"),
                    })),
                )
                    .into_response()
            }
        }
    };
    let want_all = match &parsed {
        None => true,
        Some(v) => v.get("all").and_then(|x| x.as_bool()).unwrap_or(false),
    };
    let target_id = parsed
        .as_ref()
        .and_then(|v| v.get("id"))
        .and_then(|x| x.as_str())
        .map(str::to_owned);
    // `scope=market` ⇒ 回滚市场清单（与插件侧是**两套独立的版本栈**）。
    let scope = parsed
        .as_ref()
        .and_then(|v| v.get("scope"))
        .and_then(|x| x.as_str())
        .unwrap_or("plugin")
        .to_owned();

    let outcome = tokio::task::spawn_blocking(move || {
        if scope == "market" {
            let market = match nt_core_capability_tree::market::rollback_runtime_manifest() {
                Ok(n) => (Some(n), None),
                Err(e) => (None, Some(e)),
            };
            return ((Vec::new(), Vec::new()), market);
        }
        let plugins = match (&target_id, want_all) {
            (Some(id), _) => match nt_core_capability_tree::nt_rollback::rollback(id) {
                Ok(true) => (vec![id.clone()], Vec::new()),
                Ok(false) => (Vec::new(), vec![format!("{id}: 无可回滚版本")]),
                Err(e) => (Vec::new(), vec![format!("{id}: {e}")]),
            },
            (None, true) => {
                let (done, errors) = nt_core_capability_tree::nt_rollback::rollback_all();
                (done, errors)
            }
            (None, false) => (
                Vec::new(),
                vec!["入参需含 `id`、`all:true` 或 `scope:market`".to_owned()],
            ),
        };
        (plugins, (None, None))
    })
    .await;

    match outcome {
        Ok(((done, errors), market)) => {
            let (market_rolled_back, market_entries, market_error) = match market {
                (Some(n), None) => (true, n, serde_json::Value::Null),
                (None, Some(e)) => (
                    false,
                    nt_core_capability_tree::market::manifest_ids().len(),
                    serde_json::Value::String(e),
                ),
                _ => (
                    false,
                    nt_core_capability_tree::market::manifest_ids().len(),
                    serde_json::Value::Null,
                ),
            };
            axum::Json(serde_json::json!({
                "ok": errors.is_empty() && market_error.is_null(),
                "rolled_back": done,
                "errors": errors,
                "market": {
                    "rolled_back": market_rolled_back,
                    "entries": market_entries,
                    "error": market_error,
                    "rollback_ready": nt_core_capability_tree::market::market_rollback_ready(),
                },
                "rollback_ready": nt_core_capability_tree::nt_rollback::rollbackable_ids().len(),
            }))
            .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({
                "ok": false,
                "error": format!("回滚任务失败: {e}"),
            })),
        )
            .into_response(),
    }
}

async fn handle_reload(
    axum::extract::State(state): axum::extract::State<Arc<CrystalState>>,
    headers: HeaderMap,
) -> axum::response::Response {
    if !auth_ok(&state, &headers) {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(serde_json::json!({ "ok": false, "error": "unauthorized" })),
        )
            .into_response();
    }
    // 锁外重建（探活是阻塞 IO，丢进 spawn_blocking，不卡住 async 运行时）。
    // reload 先重读配置文件（热刷新语义）；文件缺失/解析失败则沿用启动期快照，
    // 绝不静默丢 token（fail-safe）。
    let (discover_limit, file_upstreams) = state.config_view();
    let (limit, upstreams) = match load_file() {
        Some(fresh) => {
            if let Ok(mut inner) = state.inner.write() {
                inner.token = fresh.token.clone();
                inner.discover_limit = fresh.discover_limit;
            }
            (fresh.discover_limit, fresh.upstreams)
        }
        None => (discover_limit, file_upstreams),
    };
    let built = tokio::task::spawn_blocking(move || build_pool(&upstreams, limit)).await;
    let pool = match built {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => {
            return (
                StatusCode::BAD_GATEWAY,
                axum::Json(serde_json::json!({ "ok": false, "error": e })),
            )
                .into_response();
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({ "ok": false, "error": format!("reload task: {e:?}") })),
            )
                .into_response();
        }
    };
    let (ids, degraded) = state.swap_pool(pool);
    axum::Json(serde_json::json!({ "ok": true, "pool": ids, "degraded": degraded })).into_response()
}

// ── agent 循环（POST /v1/agents/run）─────────────────────────────

/// trace 条目（`{kind, detail}`；失败也只进 trace，不炸）。
fn trace_push(trace: &mut Vec<serde_json::Value>, kind: &str, detail: String) {
    trace.push(serde_json::json!({ "kind": kind, "detail": detail }));
}

/// 按字符截断（防超长输出撑爆响应；中文安全）。
/// 2026-10-10: 唯一实现收至 `neotrix_types::nt_text_util::truncate_chars`。
/// 重建注：本委托曾被他窗回退，经裁决重建。
fn snip(s: &str, n: usize) -> String {
    neotrix_types::nt_text_util::truncate_chars(s, n)
}

/// 查询复杂度档（magpie 洞见熔炼：按任务复杂度选择模型层级）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QueryTier {
    /// 简单问答/闲聊：轻量模型优先（快且省）。
    Fast,
    /// 日常编码/推理：均衡模型优先。
    Balanced,
    /// 复杂任务：强模型优先（质量压成本）。
    Powerful,
}

/// 取最后一条 user 消息正文（无 user 消息 ⇒ 空串）。
fn last_user_text(messages: &[Message]) -> String {
    messages
        .iter()
        .rev()
        .find(|m| m.role == Role::User)
        .map(|m| m.content.clone())
        .unwrap_or_default()
}

/// 复杂度分类（纯规则、无 I/O，可单测）：
/// - 超长输入 / 复杂关键词 ⇒ Powerful；
/// - 极短且无复杂度信号 ⇒ Fast；
/// - 其余 ⇒ Balanced。
fn classify_query_tier(text: &str) -> QueryTier {
    let t = text.trim();
    let chars = t.chars().count();
    let low = t.to_lowercase();
    // ① 硬关键词始终优先（长度不计）—— 满足任意一条硬词即升档。
    const HARD: &[&str] = &[
        "架构", "重构", "设计", "分析", "推理", "优化", "调试", "证明",
        "architect", "refactor", "design", "analy", "reason", "optimi", "debug", "prove",
    ];
    if HARD.iter().any(|k| low.contains(k)) {
        return QueryTier::Powerful;
    }
    // ② 尺寸标记按 token 精确解析（31b 不被 1b 吞）。
    for tok in low.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.')) {
        if let Some(n) = tok.strip_suffix('b').and_then(|s| s.parse::<f32>().ok()) {
            return if n <= 10.0 {
                QueryTier::Fast
            } else if n >= 60.0 {
                QueryTier::Powerful
            } else {
                QueryTier::Balanced
            };
        }
    }
    // ③ 超长输入（无硬词）⇒ Powerful（避免把长输出降到轻量模型）。
    if chars >= 2000 {
        return QueryTier::Powerful;
    }
    // ④ 极短且无信号 ⇒ Fast。
    if chars <= 30 {
        return QueryTier::Fast;
    }
    QueryTier::Balanced
}

/// 模型名 → 层级弱判据（只看公开命名约定；判不出 ⇒ Balanced）。
///
/// 两条纪律：① 尺寸标记按 **token 精确解析**（`31b` 不许被 `1b` 子串吞成
/// Fast）；② 具体标记压家族名（`gpt-5-mini` 是 Fast，不是 Powerful）。
fn model_tier_hint(id: &str) -> QueryTier {
    let low = id.to_lowercase();
    // ① 尺寸标记：`<数>b`（如 8b / 31b / 235b / 1.5b）按 token 解析。
    for tok in low.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.')) {
        if let Some(n) = tok.strip_suffix('b').and_then(|s| s.parse::<f32>().ok()) {
            return if n <= 10.0 {
                QueryTier::Fast
            } else if n >= 60.0 {
                QueryTier::Powerful
            } else {
                QueryTier::Balanced
            };
        }
    }
    // ② 命名标记（更具体者先判）。
    const FAST: &[&str] = &["mini", "nano", "flash", "haiku", "small", "tiny", "lite", "luna"];
    const POWER: &[&str] = &["opus", "sonnet", "large", "max", "pro", "sol"];
    if FAST.iter().any(|k| low.contains(k)) {
        return QueryTier::Fast;
    }
    if POWER.iter().any(|k| low.contains(k)) {
        return QueryTier::Powerful;
    }
    QueryTier::Balanced
}

/// 按查询档重排候选：档位匹配的模型前置（组内保持健康序），其余按原序后置。
/// 纯函数（可单测）；`order` = 健康序索引，`pool` = id+adapter 快照。
fn order_by_tier(
    order: Vec<usize>,
    pool: &[(String, Arc<OpenAIUniversal>)],
    tier: QueryTier,
) -> Vec<usize> {
    let mut matched: Vec<usize> = Vec::new();
    let mut rest: Vec<usize> = Vec::new();
    for idx in order {
        match pool.get(idx) {
            Some((id, _)) if model_tier_hint(id) == tier => matched.push(idx),
            _ => rest.push(idx),
        }
    }
    matched.extend(rest);
    matched
}

#[derive(Debug, Clone)]
enum AgentOp {
    Read(String),
    Write(String, String),
    Bash(String),
    List(String),
    WebSearch(String, usize),
    WebFetch(String),
    WebAct {
        url: String,
        action: String,
        selector: String,
        text: String,
    },
}

/// `context` 里的显式工具指令（尽力解析；非 JSON / 无 ops 即空）。
/// 接受 `{ "ops": [{ "op": "read|write|bash|web_search|web_fetch", ... }] }`
/// 或顶层数组同构。`exec`/`run` 视为 bash 别名；`search`/`fetch`/`browse` 视为 web 别名。
fn parse_context_ops(context: &str) -> Vec<AgentOp> {
    let value: serde_json::Value =
        serde_json::from_str(context).unwrap_or(serde_json::Value::Null);
    let items: Vec<&serde_json::Value> = match &value {
        serde_json::Value::Array(arr) => arr.iter().collect(),
        serde_json::Value::Object(map) => map
            .get("ops")
            .and_then(|o| o.as_array())
            .map(|a| a.iter().collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let mut ops = Vec::new();
    for item in items {
        let op = item
            .get("op")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_lowercase();
        match op.as_str() {
            "read" => {
                if let Some(p) = item.get("path").and_then(|v| v.as_str()) {
                    if !p.trim().is_empty() {
                        ops.push(AgentOp::Read(p.to_owned()));
                    }
                }
            }
            "write" => {
                let path = item.get("path").and_then(|v| v.as_str()).unwrap_or("");
                let content = item
                    .get("content")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if !path.trim().is_empty() {
                    ops.push(AgentOp::Write(path.to_owned(), content.to_owned()));
                }
            }
            "bash" | "exec" | "run" => {
                let cmd = item
                    .get("cmd")
                    .and_then(|v| v.as_str())
                    .or_else(|| item.get("command").and_then(|v| v.as_str()))
                    .unwrap_or("");
                if !cmd.trim().is_empty() {
                    ops.push(AgentOp::Bash(cmd.to_owned()));
                }
            }
            "ls" | "list" => {
                let path = item.get("path").and_then(|v| v.as_str()).unwrap_or("");
                ops.push(AgentOp::List(path.to_owned()));
            }
            "web_search" | "search" => {
                let query = item
                    .get("query")
                    .and_then(|v| v.as_str())
                    .or_else(|| item.get("q").and_then(|v| v.as_str()))
                    .or_else(|| item.get("text").and_then(|v| v.as_str()))
                    .unwrap_or("");
                let count = item
                    .get("count")
                    .and_then(|v| v.as_u64())
                    .map(|n| n.clamp(1, 10) as usize)
                    .unwrap_or(5);
                if !query.trim().is_empty() {
                    ops.push(AgentOp::WebSearch(query.to_owned(), count));
                }
            }
            "web_fetch" | "fetch" | "browse" => {
                let url = item.get("url").and_then(|v| v.as_str()).unwrap_or("");
                if !url.trim().is_empty() {
                    ops.push(AgentOp::WebFetch(url.to_owned()));
                }
            }
            "web_act" | "act" | "click" | "type" => {
                let explicit = item.get("op").and_then(|v| v.as_str()).unwrap_or("");
                let action = if explicit.eq_ignore_ascii_case("click") {
                    "click".to_owned()
                } else if explicit.eq_ignore_ascii_case("type") {
                    "type".to_owned()
                } else {
                    item.get("action")
                        .and_then(|v| v.as_str())
                        .unwrap_or("text")
                        .trim()
                        .to_lowercase()
                };
                ops.push(AgentOp::WebAct {
                    url: item.get("url").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
                    action,
                    selector: item.get("selector").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
                    text: item
                        .get("text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_owned(),
                });
            }
            _ => {}
        }
    }
    ops
}

/// workspace 落点：空 = 服务端 cwd；否则禁 `..`，相对路径挂到 cwd 下；
/// 存在则规范化，不存在则创建（调用方声明的工作区，允许创建；后续操作仍受 jail 约束）。
fn resolve_workspace(req: &str) -> Result<PathBuf, String> {
    let trimmed = req.trim();
    if trimmed.is_empty() {
        return std::env::current_dir()
            .map_err(|e| format!("workspace: current_dir: {e}"))?
            .canonicalize()
            .map_err(|e| format!("workspace: canonicalize cwd: {e}"));
    }
    let raw = PathBuf::from(trimmed);
    if raw
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err("workspace refused: '..' not allowed".to_owned());
    }
    let abs = if raw.is_absolute() {
        raw
    } else {
        std::env::current_dir()
            .map_err(|e| format!("workspace: current_dir: {e}"))?
            .join(raw)
    };
    if abs.is_dir() {
        return abs
            .canonicalize()
            .map_err(|e| format!("workspace: canonicalize: {e}"));
    }
    std::fs::create_dir_all(&abs).map_err(|e| format!("workspace: create: {e}"))?;
    abs.canonicalize()
        .map_err(|e| format!("workspace: canonicalize: {e}"))
}

/// 越狱拒绝uls：用户路径拼进 workspace 前先过狱。
/// 拒绝 `..` 与 workspace 外绝对路径；通过即回拼接后路径。
fn jail_join(base: &PathBuf, user: &str) -> Result<PathBuf, String> {
    let trimmed = user.trim();
    if trimmed.is_empty() {
        return Err("empty path".to_owned());
    }
    let raw = PathBuf::from(trimmed);
    if raw
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(format!("refused: '..' not allowed ({trimmed})"));
    }
    if raw.is_absolute() {
        // 存在则按规范路径判归属，不存在按词法判归属（都不出狱才放行）。
        let canon_base = base
            .canonicalize()
            .unwrap_or_else(|_| base.clone());
        let canon_raw = raw.canonicalize().unwrap_or_else(|_| raw.clone());
        if !canon_raw.starts_with(&canon_base) {
            return Err(format!(
                "refused: absolute path outside workspace ({trimmed})"
            ));
        }
        return Ok(raw);
    }
    Ok(base.join(raw))
}

/// workspace 内文件读（>1MB 拒绝进 trace；内容按字符转码）。
fn read_jailed(base: &PathBuf, user: &str) -> Result<String, String> {
    const READ_MAX_BYTES: u64 = 1_048_576;
    let full = jail_join(base, user)?;
    let meta = std::fs::metadata(&full).map_err(|e| format!("read metadata: {e}"))?;
    if meta.len() > READ_MAX_BYTES {
        return Err(format!("read refused: file too large ({} bytes)", meta.len()));
    }
    let bytes = std::fs::read(&full).map_err(|e| format!("read: {e}"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// workspace 内文件写（父目录自动创建，仍在狱内）。
fn write_jailed(base: &PathBuf, user: &str, content: &str) -> Result<usize, String> {
    let full = jail_join(base, user)?;
    if let Some(parent) = full.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("write mkdir: {e}"))?;
        }
    }
    std::fs::write(&full, content).map_err(|e| format!("write: {e}"))?;
    Ok(content.len())
}

/// workspace 内目录列单（最多 100 条，只读）。
fn list_jailed(base: &PathBuf, user: &str) -> Result<Vec<String>, String> {
    let dir = if user.trim().is_empty() {
        base.clone()
    } else {
        jail_join(base, user)?
    };
    let entries =
        std::fs::read_dir(&dir).map_err(|e| format!("ls: {e}"))?;
    let mut names = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        names.push(entry.file_name().to_string_lossy().into_owned());
        if names.len() >= 100 {
            break;
        }
    }
    names.sort();
    Ok(names)
}

/// bash 越狱预检：禁 `..`；`/` 开头 token 必须落在 workspace 内
/// （系统 bin 目录 `/bin /sbin /usr/bin /usr/sbin /usr/libexec` 放行执行）。
fn bash_jail_ok(workspace: &str, cmd: &str) -> Result<(), String> {
    const SYSTEM_BIN_DIRS: &[&str] = &[
        "/bin/",
        "/sbin/",
        "/usr/bin/",
        "/usr/sbin/",
        "/usr/libexec/",
    ];
    if cmd.contains("..") {
        return Err("refused: '..' not allowed in bash".to_owned());
    }
    let prefix = if workspace.ends_with('/') {
        workspace.to_owned()
    } else {
        format!("{workspace}/")
    };
    let system_bin = |tok: &str| {
        SYSTEM_BIN_DIRS.iter().any(|d| {
            tok == d.trim_end_matches('/') || tok.starts_with(d)
        })
    };
    for raw in cmd.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '\'' | '"' | '(' | ')' | ';' | '|' | '&' | '`' | '<' | '>' | '$'
            )
    }) {
        let tok = raw
            .trim()
            .trim_matches(|c| c == '\'' || c == '"')
            .trim_end_matches(|c| c == ',' || c == ':');
        if tok.is_empty() || !tok.starts_with('/') {
            continue;
        }
        if tok == "/" {
            return Err("refused: '/' not allowed in bash".to_owned());
        }
        if tok == workspace || tok.starts_with(&prefix) || system_bin(tok) {
            continue;
        }
        return Err(format!(
            "refused: absolute path outside workspace ({tok})"
        ));
    }
    Ok(())
}

/// workspace 内 shell（cwd 锁定；30s 超时；非零退出也只进 Ok 文本，不炸）。
async fn run_bash(workspace: &PathBuf, cmd: &str) -> Result<String, String> {
    const BASH_TIMEOUT_SECS: u64 = 30;
    let child = tokio::process::Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .current_dir(workspace)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("bash spawn: {e}"))?;
    let output = tokio::time::timeout(
        Duration::from_secs(BASH_TIMEOUT_SECS),
        child.wait_with_output(),
    )
    .await
    .map_err(|_| format!("bash timeout ({BASH_TIMEOUT_SECS}s)"))?
    .map_err(|e| format!("bash wait: {e}"))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if !stderr.trim().is_empty() {
        text.push_str("\n[stderr]\n");
        text.push_str(stderr.trim());
    }
    if output.status.success() {
        Ok(text)
    } else {
        Ok(format!(
            "[exit {}]\n{text}",
            output.status.code().unwrap_or(-1)
        ))
    }
}

/// 记忆写回：终态摘要追加进 neotrix 审计流（`audit_neobot_crystal.jsonl`），
/// 回灌 recall（recall 按 `audit_*.jsonl` glob 扫描尾部）。best-effort，永不挡返回。
fn write_back_experience(goal: &str, output: &str, model_used: &str, steps: usize) {
    fn snip_local(s: &str, n: usize) -> String {
        let t: String = s.chars().take(n).collect();
        if s.chars().count() > n {
            format!("{t}…")
        } else {
            t
        }
    }
    let home = std::env::var("HOME").unwrap_or_default();
    if home.is_empty() {
        return;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = serde_json::json!({
        "ts": now,
        "source": "neobot-crystal",
        "goal": snip_local(goal.trim(), 300),
        "output": snip_local(output.trim(), 800),
        "model": model_used,
        "steps": steps,
    });
    let path = std::path::PathBuf::from(format!("{home}/.neotrix/audit_neobot_crystal.jsonl"));
    // 此处原有**三处**静默失败叠加（本轮 `.ok()` 分诊 + opener 放宽后发现）：
    //   ① `if let Ok(..)` 打开失败 ⇒ 审计记录**静默跳过**
    //   ② `let _written` 把写入错误**丢弃**
    //   ③ `unwrap_or_default()` 序列化失败 ⇒ 写出**空串**，
    //      即一条**看起来有效但内容为空的损坏审计记录**
    // ⇒ 审计链正是「出事时靠它」的组件，三者都必须**可见**。
    use std::io::Write as _;
    let payload = match serde_json::to_string(&line) {
        Ok(s) => s,
        Err(e) => {
            log::warn!("[crystal_serve] 审计行序列化失败（该记录已丢失）: {e}");
            return;
        }
    };
    match std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        Ok(mut file) => {
            if let Err(e) = writeln!(file, "{payload}") {
                log::warn!("[crystal_serve] 审计写入失败 {}: {e}", path.display());
            }
        }
        Err(e) => log::warn!("[crystal_serve] 审计文件打开失败 {}: {e}", path.display()),
    }
}

/// 服务端 agent 循环（确定性 neotrix 原生手序列，不调 LLM）：
/// skills（skill_registry search）→ memory（客户端 memory + neotrix recall 尝试）
/// → coordinator 只读规划 → web_search/web_fetch → workspace 读写/bash
/// （越狱拒绝进 trace）。单步失败只进 trace 不中断；`max_steps` 耗尽即停。
///
/// 本循环**故意不**复用 `NtCrystalTaskLoop`（2026-10-10 定）：
/// 三条任务循环分属三个信任级，不可合并（合并即制造越权执行）：
///
/// - `ntcode` / TUI → `NtCrystalTaskLoop`：用户在键盘前，FullAuto 可行，
///   JEV 融合执行＋人机回灌是其本职。
/// - 本 serve（HTTP，对端只持 token）→ 本手序列：只读规划 + 显式 ops，
///   自主执行面默认关闭（远程调用方不可替本机决定跑什么）。
/// - `dialog say` → neobot 本地轮次：会话归属 owner，工具循环走配对晶体。
/// 三者共享同一执行底座（spine 派发＋trade 注册器＋金丝雀），分歧只在
/// **谁有权决定执行**。改任一条的自主级别前，先重读本注释。
async fn run_agent_loop(
    goal: &str,
    context: &str,
    client_memory: &str,
    max_steps: usize,
    workspace: &PathBuf,
    cdp: &WebActHost,
) -> (Vec<serde_json::Value>, String, usize) {
    let mut trace: Vec<serde_json::Value> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut used: usize = 0;

    // 1) skills：neotrix 原生 skill_registry（scan + search，只读）。
    if used < max_steps {
        used += 1;
        let registry = SkillRegistry::with_defaults();
        match registry.scan().await {
            Ok(scanned) => {
                let hits = registry
                    .search(&SkillQuery {
                        text: Some(goal.to_owned()),
                        scope: None,
                        tags: Vec::new(),
                        trigger: None,
                        limit: Some(5),
                    })
                    .await;
                let names: Vec<String> =
                    hits.iter().take(5).map(|s| s.name.clone()).collect();
                let detail = format!(
                    "skill_registry: scanned={scanned} hits={}",
                    if names.is_empty() {
                        "(none)".to_owned()
                    } else {
                        names.join(", ")
                    }
                );
                trace_push(&mut trace, "skill", detail.clone());
                notes.push(detail);
            }
            Err(e) => {
                let detail = format!("skill_registry unavailable: {e:?}");
                trace_push(&mut trace, "warn", detail.clone());
                notes.push(detail);
            }
        }
    }

    // 2) memory：客户端 memory 照单拼入；neotrix 侧 recall 尽力尝试，
    //    接不上就 features.memory_read=false 口径如实广播，绝不硬演。
    if !client_memory.trim().is_empty() {
        trace_push(
            &mut trace,
            "memory",
            format!(
                "client memory ({} chars): {}",
                client_memory.chars().count(),
                snip(client_memory.trim(), 500)
            ),
        );
    }
    match try_neotrix_memory_recall(goal) {
        Some(text) => {
            trace_push(
                &mut trace,
                "memory",
                format!("neotrix recall: {}", snip(&text, 800)),
            );
            notes.push(format!("neotrix recall: {}", snip(&text, 300)));
        }
        None => {
            let detail =
                "neotrix-side memory unavailable (features.memory_read=false); using client memory"
                    .to_owned();
            trace_push(&mut trace, "memory", detail.clone());
            notes.push(detail);
        }
    }

    // 3) coordinator 只读规划（create_plan，不 execute_plan）。
    if used < max_steps {
        used += 1;
        let coordinator = MultiAgentCoordinator::new(2);
        match coordinator
            .create_plan(goal, DecompositionStrategy::ByFeature)
            .await
        {
            Ok(plan) => {
                let descs: Vec<String> = plan
                    .subtasks
                    .iter()
                    .map(|s| s.description.clone())
                    .collect();
                let detail = format!(
                    "plan {}: {}",
                    plan.id,
                    if descs.is_empty() {
                        "(no subtasks)".to_owned()
                    } else {
                        descs.join(" | ")
                    }
                );
                trace_push(&mut trace, "plan", detail.clone());
                notes.push(detail);
            }
            Err(e) => {
                let detail = format!("coordinator unavailable: {e:?}");
                trace_push(&mut trace, "warn", detail.clone());
                notes.push(detail);
            }
        }
    }

    // 4) workspace 操作：context.ops 显式指令优先；无指令时 goal 兜底
    //    仅支持 `read <path>` / `ls [path]`（自然语言绝不自动跑 shell）。
    let mut ops = parse_context_ops(context);
    if ops.is_empty() {
        let g = goal.trim();
        if let Some(rest) = g
            .strip_prefix("read ")
            .or_else(|| g.strip_prefix("READ "))
        {
            if !rest.trim().is_empty() {
                ops.push(AgentOp::Read(rest.trim().to_owned()));
            }
        } else if g == "ls" || g.starts_with("ls ") {
            let p = g.strip_prefix("ls ").map(str::trim).unwrap_or("");
            ops.push(AgentOp::List(p.to_owned()));
        }
    }

    for op in ops {
        if used >= max_steps {
            trace_push(
                &mut trace,
                "warn",
                "max_steps reached, remaining ops skipped".to_owned(),
            );
            notes.push("max_steps reached, remaining ops skipped".to_owned());
            break;
        }
        used += 1;
        match op {
            AgentOp::Read(path) => match read_jailed(workspace, &path) {
                Ok(text) => {
                    let detail = format!(
                        "read {path} ({} chars): {}",
                        text.chars().count(),
                        snip(text.trim(), 2000)
                    );
                    trace_push(&mut trace, "read", detail.clone());
                    notes.push(detail);
                }
                Err(e) => {
                    trace_push(&mut trace, "error", format!("read {path}: {e}"));
                }
            },
            AgentOp::Write(path, content) => match write_jailed(workspace, &path, &content) {
                Ok(n) => {
                    let detail = format!("write {path} ({n} bytes ok)");
                    trace_push(&mut trace, "write", detail.clone());
                    notes.push(detail);
                }
                Err(e) => {
                    trace_push(&mut trace, "error", format!("write {path}: {e}"));
                }
            },
            AgentOp::Bash(cmd) => {
                let ws_text = workspace.to_string_lossy().into_owned();
                match bash_jail_ok(&ws_text, &cmd) {
                    Err(e) => {
                        trace_push(&mut trace, "error", format!("bash refused: {e}"));
                    }
                    Ok(()) => match run_bash(workspace, &cmd).await {
                        Ok(out) => {
                            let detail =
                                format!("bash [{cmd}]: {}", snip(out.trim(), 2000));
                            trace_push(&mut trace, "bash", detail.clone());
                            notes.push(detail);
                        }
                        Err(e) => {
                            trace_push(&mut trace, "error", format!("bash [{cmd}]: {e}"));
                        }
                    },
                }
            }
            AgentOp::List(path) => match list_jailed(workspace, &path) {
                Ok(names) => {
                    let label = if path.trim().is_empty() { "." } else { path.trim() };
                    let detail = format!("ls {label}: {}", snip(&names.join(", "), 2000));
                    trace_push(&mut trace, "read", detail.clone());
                    notes.push(detail);
                }
                Err(e) => {
                    trace_push(&mut trace, "error", format!("ls: {e}"));
                }
            },
            AgentOp::WebSearch(query, count) => {
                // 同步阻塞调用，spawn_blocking 出让 worker（COPY handle_reload 模式）。
                let q = query.clone();
                let n = count;
                match tokio::task::spawn_blocking(move || {
                    neotrix::l2_perception::nt_world::nt_world_search::WebSearchTool::new()
                        .search(&q, n)
                })
                .await
                {
                    Ok(Ok(text)) => {
                        let detail = format!("web_search [{query}]: {}", snip(text.trim(), 2000));
                        trace_push(&mut trace, "web", detail.clone());
                        notes.push(detail);
                    }
                    Ok(Err(e)) => {
                        trace_push(&mut trace, "error", format!("web_search [{query}]: {e}"));
                    }
                    Err(e) => {
                        trace_push(&mut trace, "error", format!("web_search join: {e}"));
                    }
                }
            }
            AgentOp::WebFetch(url) => {
                let target = url.trim().to_owned();
                // fail-closed：只允许 http/https。
                if !(target.starts_with("http://") || target.starts_with("https://")) {
                    trace_push(&mut trace, "error", format!("web_fetch refused (scheme): {target}"));
                } else {
                    // BrowserEngine 非 Sync（内部 Cell）：blocking 线程 + 独立
                    // current_thread runtime 内执行，不污染 worker（仿 run_browse 模式）。
                    match tokio::task::spawn_blocking(move || web_fetch_text_blocking(&target)).await
                    {
                        Ok(Ok(text)) => {
                            let detail =
                                format!("web_fetch [{url}]: {}", snip(text.trim(), 4000));
                            trace_push(&mut trace, "web", detail.clone());
                            notes.push(detail);
                        }
                        Ok(Err(e)) => {
                            trace_push(&mut trace, "error", format!("web_fetch [{url}]: {e}"));
                        }
                        Err(e) => {
                            trace_push(&mut trace, "error", format!("web_fetch join: {e}"));
                        }
                    }
                }
            }
            AgentOp::WebAct { url, action, selector, text } => {
                let u = url.clone();
                let a = action.clone();
                let s = selector.clone();
                let t = text.clone();
                let cdp_handle = cdp.clone();
                let u2 = u.clone();
                let a2 = a.clone();
                match tokio::task::spawn_blocking(move || {
                    web_act_blocking(&cdp_handle, &u, &a, &s, &t)
                })
                .await
                {
                    Ok(Ok(out)) => {
                        let detail = format!(
                            "web_act [{a2} {}]: {}",
                            if u2.trim().is_empty() { "-" } else { u2.trim() },
                            snip(out.trim(), 2000)
                        );
                        trace_push(&mut trace, "web", detail.clone());
                        notes.push(detail);
                    }
                    Ok(Err(e)) => {
                        trace_push(&mut trace, "error", format!("web_act [{a2}]: {e}"));
                    }
                    Err(e) => {
                        trace_push(&mut trace, "error", format!("web_act join: {e}"));
                    }
                }
            }
        }
    }

    let output = format!(
        "goal: {goal}\nworkspace: {}\nsteps: {used}/{max_steps}\n{}",
        workspace.display(),
        if notes.is_empty() {
            "(no actions)".to_owned()
        } else {
            notes.join("\n")
        }
    );
    (trace, output, used)
}

fn agent_error(
    code: u16,
    msg: &str,
) -> axum::response::Response {
    let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST);
    (
        status,
        axum::Json(serde_json::json!({
            "status": "error",
            "output": msg,
            "trace": [{ "kind": "error", "detail": msg }],
            "model_used": CRYSTAL_MODEL,
        })),
    )
        .into_response()
}

async fn handle_agent_run(
    axum::extract::State(state): axum::extract::State<Arc<CrystalState>>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<serde_json::Value>,
) -> axum::response::Response {
    if !auth_ok(&state, &headers) {
        return agent_error(401, "unauthorized");
    }
    let goal = body
        .get("goal")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    if goal.is_empty() {
        return agent_error(400, "empty goal");
    }
    let max_steps = body
        .get("max_steps")
        .and_then(|v| v.as_u64())
        .map(|n| n.clamp(1, 32) as usize)
        .unwrap_or(8);
    let context = body.get("context").and_then(|v| v.as_str()).unwrap_or("");
    let client_memory = body
        .get("memory")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let ws_param = body
        .get("workspace")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let workspace = match resolve_workspace(ws_param) {
        Ok(p) => p,
        Err(e) => return agent_error(403, &e),
    };
    let (trace, output, used) = run_agent_loop(
        &goal,
        context,
        client_memory,
        max_steps,
        &workspace,
        &state.cdp,
    )
    .await;
    // 记忆写回（终态落审计流，回灌下轮 recall；best-effort）。
    write_back_experience(&goal, &output, CRYSTAL_MODEL, used);
    axum::Json(serde_json::json!({
        "status": "done",
        "output": output,
        "trace": trace,
        "model_used": CRYSTAL_MODEL,
    }))
    .into_response()
}

async fn handle_chat(
    axum::extract::State(state): axum::extract::State<Arc<CrystalState>>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<serde_json::Value>,
) -> axum::response::Response {
    if !auth_ok(&state, &headers) {
        return unauthorized();
    }
    // 工具透传（完整能力调用的一半）：neobot 发来的 function schemas 原样进池，
    // 上游回的 tool_calls 原样返回，neobot 在本地网关下执行后再回环。
    // 历史 tool_calls/tool_call_id 同样回环（neotrix serialize 只认嵌套 function，
    // 此处双写扁平 + 嵌套，防名字丢失）。
    let tools: Vec<neotrix_types::llm_types::Tool> = body
        .get("tools")
        .and_then(|t| t.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|t| {
                    let f = t.get("function")?;
                    Some(neotrix_types::llm_types::Tool {
                        name: f.get("name")?.as_str()?.to_owned(),
                        description: f
                            .get("description")
                            .and_then(|d| d.as_str())
                            .unwrap_or("")
                            .to_owned(),
                        input_schema: f
                            .get("parameters")
                            .cloned()
                            .unwrap_or(serde_json::json!({})),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let messages: Vec<Message> = body
        .get("messages")
        .and_then(|m| m.as_array())
        .map(|arr| {
            arr.iter()
                .map(|m| {
                    let role = m.get("role").and_then(|r| r.as_str()).unwrap_or("user");
                    let content = m
                        .get("content")
                        .and_then(|c| c.as_str())
                        .unwrap_or("")
                        .to_owned();
                    let mut msg = Message::new(role_of(role), content);
                    if let Some(calls) = m.get("tool_calls").and_then(|c| c.as_array()) {
                        msg.tool_calls = Some(
                            calls
                                .iter()
                                .map(|tc| {
                                    let id = tc
                                        .get("id")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_owned();
                                    let func = tc.get("function");
                                    let name = func
                                        .and_then(|f| f.get("name"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_owned();
                                    let arguments = func
                                        .and_then(|f| f.get("arguments"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("{}")
                                        .to_owned();
                                    neotrix_types::llm_types::ToolCallInfo {
                                        id,
                                        name: name.clone(),
                                        arguments: arguments.clone(),
                                        function: Some(
                                            neotrix_types::llm_types::ToolCallFunction {
                                                name,
                                                arguments,
                                            },
                                        ),
                                        call_type: Some("function".to_owned()),
                                    }
                                })
                                .collect(),
                        );
                    }
                    if let Some(tcid) = m.get("tool_call_id").and_then(|v| v.as_str()) {
                        msg.tool_call_id = Some(tcid.to_owned());
                    }
                    msg
                })
                .collect()
        })
        .unwrap_or_default();
    if messages.iter().all(|m| m.content.trim().is_empty()) {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({ "error": "empty messages" })),
        )
            .into_response();
    }

    // 复杂度感知排序（magpie 洞见熔炼）：池内**按任务复杂度**重排候选，
    // 不改 `model: id.clone()`（每个 adapter 只会说自己的模型名）⇒ 失败
    // 转移语义与健康账本完全不变，只是「谁先试」变了。
    let tier = classify_query_tier(last_user_text(&messages).as_str());
    let pool = state.snapshot_pool();
    let order = order_by_tier(state.order(), &pool, tier);
    let mut last_error = String::from("pool empty");
    let mut answered = None;
    // 自主选择：按健康顺序逐个改写 request.model 后直调（保证外发模型名正确）。
    // 读锁内只做快照，锁外 await，不阻塞 reload 写锁。
    for idx in order {
        let Some((id, adapter)) = pool.get(idx) else {
            continue;
        };
        let request = LlmRequest {
            model: id.clone(),
            messages: messages.clone(),
            temperature: None,
            max_tokens: 4096,
            tools: tools.clone(),
            image_data: None,
            thinking_budget: None,
            provider_params: std::collections::HashMap::new(),
            constraint_json: None,
            structured_output: None,
            cacheable_prefix_tokens: None,
        };
        match adapter.complete(&request).await {
            Ok(r) => {
                state.record(id, true);
                answered = Some(r);
                break;
            }
            Err(e) => {
                last_error = e.to_string();
                state.record(id, false);
            }
        }
    }
    let response = match answered {
        Some(r) => r,
        None => {
            return (
                axum::http::StatusCode::BAD_GATEWAY,
                axum::Json(serde_json::json!({ "error": format!("crystal pool exhausted: {last_error}") })),
            )
                .into_response();
        }
    };
    // tool_calls 回传（扁平 name/arguments 优先，嵌套缺失回填，保证 neobot 可执行）。
    let out_calls: Vec<serde_json::Value> = response
        .tool_calls
        .as_ref()
        .map(|calls| {
            calls
                .iter()
                .map(|tc| {
                    let (name, arguments) = match &tc.function {
                        Some(f) if !f.name.is_empty() => (f.name.clone(), f.arguments.clone()),
                        _ => (tc.name.clone(), tc.arguments.clone()),
                    };
                    serde_json::json!({
                        "id": tc.id,
                        "type": "function",
                        "function": { "name": name, "arguments": arguments },
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let finish_reason = if out_calls.is_empty() { "stop" } else { "tool_calls" };
    let stream = body
        .get("stream")
        .and_then(|s| s.as_bool())
        .unwrap_or(false);
    let usage = serde_json::json!({
        "prompt_tokens": response.usage.prompt_tokens,
        "completion_tokens": response.usage.completion_tokens,
        "total_tokens": response.usage.total_tokens,
    });
    if !stream {
        return axum::Json(serde_json::json!({
            "id": format!("crystal-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)),
            "object": "chat.completion",
            "created": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
            "model": CRYSTAL_MODEL,
            "choices": [{
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": response.content,
                    "tool_calls": out_calls,
                },
                "finish_reason": finish_reason,
            }],
            "usage": usage,
        }))
        .into_response();
    }
    // SSE 真流式：逐块事件经 Body 流式发出（chunked），工具调用以独立
    // `tool_calls` delta 事件发出，最后 `data: [DONE]`。neobot 按 data: 行解析。
    let mut events: Vec<Result<String, std::convert::Infallible>> = Vec::new();
    let chars: Vec<char> = response.content.chars().collect();
    for chunk in chars.chunks(120) {
        let text: String = chunk.iter().collect();
        events.push(Ok(format!(
            "data: {}\n\n",
            serde_json::json!({
                "choices": [{ "delta": { "content": text }, "index": 0 }],
                "object": "chat.completion.chunk",
                "model": CRYSTAL_MODEL,
            })
        )));
    }
    if !out_calls.is_empty() {
        let indexed: Vec<serde_json::Value> = out_calls
            .into_iter()
            .enumerate()
            .map(|(i, mut tc)| {
                tc["index"] = serde_json::json!(i);
                tc
            })
            .collect();
        events.push(Ok(format!(
            "data: {}\n\n",
            serde_json::json!({
                "choices": [{ "delta": { "tool_calls": indexed }, "index": 0 }],
                "object": "chat.completion.chunk",
                "model": CRYSTAL_MODEL,
            })
        )));
        let _ = finish_reason;
    }
    events.push(Ok("data: [DONE]\n\n".to_owned()));
    (
        [
            (
                axum::http::header::CONTENT_TYPE,
                "text/event-stream",
            ),
            (axum::http::header::CACHE_CONTROL, "no-cache"),
        ],
        axum::body::Body::from_stream(futures::stream::iter(events)),
    )
        .into_response()
}

/// 处理 `capability-call <id> [json]`。
///
/// 返回 `None` 表示**不是**该子命令 ⇒ 交回服务器正常启动。
fn cli_capability_call(args: Vec<String>) -> Option<Result<(), String>> {
    if args.first().map(String::as_str) != Some("capability-call") {
        return None;
    }
    let Some(id) = args.get(1).cloned() else {
        return Some(Err("用法: capability-call <id> [json]".to_owned()));
    };
    let payload = args.get(2).cloned().unwrap_or_else(|| "{}".to_owned());
    Some(run_capability_call(&id, &payload))
}

/// 真实调用一个已上架能力，并把**失败按类打印**（绝不以空结果冒充成功）。
fn run_capability_call(id: &str, payload: &str) -> Result<(), String> {
    // S4（2026-10-09）：派发实现改道脊柱单存储，`dispatch::dispatch` 已迁入
    // `spine::dispatch`（签名不变：id/input/session → Result<Option<future>>）。
    use nt_core_capability_tree::spine::dispatch;
    use neotrix::l1_action::nt_act::nt_act_trade::tree_dispatch::ensure_trade_dispatchers;

    let input: serde_json::Value = serde_json::from_str(payload)
        .map_err(|e| format!("参数不是合法 JSON: {e}"))?;

    // 准入 = 市场清单 **或** 脊柱已登记（含 `plugin::` 热插件）。
    // 与 HTTP `/v1/capabilities/invoke` 同口径：只认清单会让 CLI 对
    //    脊柱里明明存在的插件报「未上架」（B3）。
    ensure_trade_dispatchers();
    // memory 层的贸易能力自己登记自己（L1 不得引 L4 ⇒ 不能在贸易层登记）。
    neotrix::l4_emotion::nt_memory::nt_trade_product_spec::ensure_product_spec_dispatcher();
    // 生产物流能力同理：自注册（清单对账门看的是 tree_dispatch.rs）。
    neotrix::l1_action::nt_act::nt_act_trade::production_logistics::ensure_production_logistics_dispatcher();
    neotrix::l1_action::nt_act::nt_act_trade::finance_compliance::ensure_finance_compliance_dispatcher();
    // DataCell 不在市场清单、走 `data-cell::` 命名空间；CLI 路径同样要装载，
    // 否则会出现「HTTP 能调、CLI 说未上架」的第二套口径。
    {
        use neotrix::l5_cognition::nt_crystal_core::plugins::nt_data_cell::{
            cell_manifest_dir, register_data_cells_report,
        };
        if let Some(dir) = cell_manifest_dir() {
            // 三态如实上报（2026-10-20 并行轮）：`loaded` / `rejected`（校验失败或
            // `H_cache` 配额整批拒绝）/ `failed`（脊柱登记失败）—— 旧二元组口径
            // 把「被拒」与「登记失败」混在一起，看不出配额是否在拦人。
            let report = register_data_cells_report(&dir);
            eprintln!(
                "nt_crystal_serve: DataCell 清单 {} → 装载 {}，被拒 {}，登记失败 {}",
                dir.display(),
                report.loaded,
                report.rejected,
                report.failed
            );
            for failure in &report.failures {
                eprintln!("nt_crystal_serve: DataCell 登记失败 {failure}");
            }
        }
    }
    let entry = nt_core_capability_tree::market::manifest_entry(id);
    let in_spine = nt_core_capability_tree::nt_hub::CapabilityHub::contains(id)
        .map_err(|e| format!("脊柱不可用: {e}"))?;
    if entry.is_none() && !in_spine {
        return Err(format!(
            "能力未上架: {id}（已知 {:?}）",
            known_capability_ids()
        ));
    }
    match entry {
        Some(entry) => println!("id={}  可执行性={:?}", entry.id, entry.executability),
        None => println!("id={id}  运行时能力（脊柱已登记）"),
    }

    let fut = dispatch(id, input, neotrix_neobot::nt_capability_canary::DEFAULT_SESSION)
        .map_err(|e| format!("派发表不可用: {e}"))?;
    let Some(fut) = fut else {
        let declared = entry
            .map(|e| format!("{:?}", e.executability))
            .unwrap_or_else(|| "runtime-unregistered".to_owned());
        return Err(format!(
            "未注册派发实现（executability={declared}）⇒ fail-closed，无结果可返回"
        ));
    };
    let out = block_on_dispatch(fut)?;
    // 派发器自己的失败**必须变成进程失败**：只把错误序列化进 JSON 是不够的
    // —— 那样退出码仍是 0，只看退出码的调用方（CI 步骤、发布门、agent 工具面）
    // 会把「派发没成」读成「跑过了」。
    // 退出码给机器，文本给人：JSON 照旧打印（供人读与解析），失败另走 Err 分支。
    println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    dispatch_outcome(out)
}

/// The dispatch result decides the process outcome.
///
/// A dispatcher that failed must not look like a success. The exit code is
/// for the machine; the reason text is for the person reading the output.
fn dispatch_outcome(out: Result<serde_json::Value, String>) -> Result<(), String> {
    match out {
        Ok(_) => Ok(()),
        Err(reason) => Err(format!("派发失败: {reason}")),
    }
}

/// 在**同步**上下文里 drive 派发 future。
///
/// 已在 tokio runtime 内则**拒绝**：此时 `block_on` 会 panic
/// （`Cannot start a runtime from within a runtime`）。
fn block_on_dispatch<T>(
    fut: std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send + 'static>>,
) -> Result<T, String> {
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(
            "已在 async runtime 内，⛔ 不能 block_on；该路径需改走 async 入口".to_owned(),
        );
    }
    // **定时器与 IO 必须开**：派发器里只要有一个带超时的异步调用
    // （例如跨进程读产品的 HTTP 端口），没有 timer driver 的 runtime 会
    // 直接 panic（"A Tokio 1.x context was found, but timers are disabled"）。
    // ⇒ 这不是那类派发器的缺陷，是这里的 runtime 少开了两样东西。
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .enable_io()
        .build()
        .map_err(|e| format!("runtime 初始化失败: {e}"))
        .map(|rt| rt.block_on(fut))
}

fn real_main() -> Result<(), String> {
    // 进程外**真实调用**能力（P0.6 的正确落点）。
    //
    //为什么落在这里而不是 `neobot` CLI：`neotrix-neobot` 的依赖里**没有 core**
    //（方向是 `core -> neotrix-neobot`）⇒ 那个二进制内**不存在**任何派发实现。
    // 而本二进制链接 core ⇒ 实现与注册都在场。
    //
    // 用法：`nt-crystal-serve capability-call <id> [json]`
    if let Some(rest) = cli_capability_call(std::env::args().skip(1).collect()) {
        return rest;
    }
    // 晶体插件登记（2026-10-09 内核/插件分离；2026-10-20 P0/B2 全量）：
    // `register_all_crystal_plugins` 是**唯一登记点**（71 个），不在本文件
    // 手写 2 个 —— 手写数组就是漂移源（serve 2 / nt_capabilities 3 已实证）。
    // 登记失败只记日志不中断启动 —— 插件缺席 ≠ 服务不可用（fail-open 启动，
    // fail-closed 上报：没登记者不在 `crystal_plugins` 里出现）。
    {
        use neotrix::l5_cognition::nt_crystal_core::plugins::nt_plugin::register_all_crystal_plugins;
        for failure in register_all_crystal_plugins() {
            eprintln!("nt_crystal_serve: crystal plugin 登记跳过: {failure}");
        }
    }
    // 热插件清单 → 脊柱 + 进程内名录（P0/B4）。目录不存在 = 空清单，不是错误。
    let plugin_data_dir = plugin_data_dir();
    match reload_manifest_plugins(&plugin_data_dir) {
        Ok(reload) => {
            eprintln!(
                "nt_crystal_serve: 插件清单 {} → 换上 {}，保留 {}，摘除 {}，旧版入栈 {}，自动回滚 {}，失败 {}，名录失败 {}",
                plugin_data_dir.join("plugins").display(),
                reload.applied,
                reload.kept.len(),
                reload.removed,
                reload.superseded,
                reload.auto_rolled_back.len(),
                reload.failures.len(),
                reload.registry_failures.len()
            );
            for (id, reason) in &reload.failures {
                eprintln!("nt_crystal_serve: 清单登记失败 {id}: {reason}");
            }
            for r in &reload.auto_rollback_details {
                // 自动回滚必须**留痕**：换了谁、凭什么换的、换回来之后怎么样。
                eprintln!(
                    "nt_crystal_serve: 自动回滚 {}（{}）: {}",
                    r.id, r.reason, r.detail
                );
            }
            for b in &reload.bad_manifests {
                // 「保留」= 清单写坏 ⇒ 旧执行器继续服役；`id_hint = None` ⇒
                // 无法确定该保哪条 ⇒ **不保活**（fail-closed）。
                match &b.id_hint {
                    Some(id) => eprintln!(
                        "nt_crystal_serve: 清单解析失败 {}（线索 {id}）: {}",
                        b.file, b.reason
                    ),
                    None => eprintln!(
                        "nt_crystal_serve: 清单解析失败 {}（无法确定 id ⇒ 未保活）: {}",
                        b.file, b.reason
                    ),
                }
            }
            for id in &reload.kept {
                eprintln!("nt_crystal_serve: 清单写坏 ⇒ 保留旧执行器 {id}");
            }
            for f in &reload.registry_failures {
                eprintln!("nt_crystal_serve: 名录登记失败 {f}");
            }
        }
        Err(e) => {
            // 启动 fail-open：清单坏 ≠ 服务不可用；`/capabilities` 会如实报空插件。
            eprintln!("nt_crystal_serve: 插件清单装载失败（服务继续）: {e}");
        }
    }
    // DataCell recipe → 脊柱 + 名录（P1 试点，2026-10-20）。
    // 清单是数据、执行器是同模块 Rust；两者同源，避免“schema 绿了但没人执行”。
    {
        use neotrix::l5_cognition::nt_crystal_core::plugins::nt_data_cell::{
            cell_manifest_dir, register_data_cells_report,
        };
        match cell_manifest_dir() {
            Some(dir) => {
                let report = register_data_cells_report(&dir);
                eprintln!(
                    "nt_crystal_serve: DataCell 清单 {} → 装载 {}，被拒 {}，登记失败 {}",
                    dir.display(),
                    report.loaded,
                    report.rejected,
                    report.failed
                );
                for failure in &report.failures {
                    eprintln!("nt_crystal_serve: DataCell 登记失败 {failure}");
                }
            }
            None => eprintln!(
                "nt_crystal_serve: 未找到 config/cell-manifests（DataCell recipe 未装载；服务继续）"
            ),
        }
    }
    let file_cfg = load_file();
    let (file_port, discover_limit, file_upstreams, file_token) = match &file_cfg {
        Some(c) => (c.port, c.discover_limit, c.upstreams.clone(), c.token.clone()),
        None => (None, 5, Vec::new(), String::new()),
    };
    // token：配置文件优先，空时 `CRYSTAL_TOKEN` 环境变量兜底；仍空 = legacy 开放。
    let token = if file_token.trim().is_empty() {
        env_or("CRYSTAL_TOKEN", "")
    } else {
        file_token
    };
    if token.trim().is_empty() {
        eprintln!(
            "nt_crystal_serve: WARNING no token configured (legacy open mode); \
             set `token` in crystal.toml to require Authorization: Bearer"
        );
    }
    let pool = build_pool(&file_upstreams, discover_limit)?;
    // 端口：环境优先，配置文件次之，缺省 3000。
    let port: u16 = match std::env::var("CRYSTAL_PORT") {
        Ok(v) if !v.trim().is_empty() => v
            .trim()
            .parse()
            .map_err(|_| "CRYSTAL_PORT must be a number".to_owned())?,
        _ => file_port.unwrap_or(3000),
    };
    // 回滚巡检间隔（秒）：环境优先，缺省 = 保守默认（`0` = 禁用）。
    let sweep_interval_secs = match std::env::var(SWEEP_INTERVAL_ENV) {
        Ok(v) if !v.trim().is_empty() => v.trim().parse::<u64>().unwrap_or(
            nt_core_capability_tree::nt_rollback::DEFAULT_SWEEP_INTERVAL_SECS,
        ),
        _ => nt_core_capability_tree::nt_rollback::DEFAULT_SWEEP_INTERVAL_SECS,
    };
    eprintln!(
        "nt_crystal_serve: 回滚巡检间隔 {sweep_interval_secs}s（0=禁用；确认窗口 {} 次连续不健康）",
        nt_core_capability_tree::nt_rollback::DEFAULT_CONFIRM_SWEEPS
    );
    let state = Arc::new(CrystalState {
        inner: RwLock::new(CrystalInner {
            models: pool,
            token,
            discover_limit,
            file_upstreams,
        }),
        health: Mutex::new(HashMap::new()),
        cdp: WebActHost::default(),
        plugin_data_dir,
        sweep: Mutex::new(SweepStats::default()),
        sweep_interval_secs,
    });
    let app = axum::Router::new()
        .route("/v1/models", axum::routing::get(handle_models))
        .route("/v1/chat/completions", axum::routing::post(handle_chat))
        .route("/v1/capabilities", axum::routing::get(handle_capabilities))
        .route(
            "/v1/capabilities/invoke",
            axum::routing::post(handle_capability_invoke),
        )
        .route(
            "/v1/capabilities/reload",
            axum::routing::post(handle_capabilities_reload),
        )
        .route(
            "/v1/capabilities/rollback",
            axum::routing::post(handle_capabilities_rollback),
        )
        .route("/v1/agents/run", axum::routing::post(handle_agent_run))
        .route("/v1/admin/reload", axum::routing::post(handle_reload))
        .route("/healthz", axum::routing::get(handle_health))
        .with_state(Arc::clone(&state));
    eprintln!("nt_crystal_serve: single model `{CRYSTAL_MODEL}` v{CRYSTAL_VERSION} on 127.0.0.1:{port}");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("runtime: {e}"))?;
    runtime.block_on(async move {
        // 后台回滚巡检（ADR §6.3）：**不在请求路径上**。
        spawn_rollback_sweeper(Arc::clone(&state), sweep_interval_secs);
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .map_err(|e| format!("bind {addr}: {e}"))?;
        axum::serve(listener, app)
            .await
            .map_err(|e| format!("serve: {e}"))
    })
}

fn main() -> ExitCode {
    match real_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nt_crystal_serve: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        dispatch_outcome, known_capability_ids, parse_context_ops, plugin_reload_json,
        recall_keywords, reload_manifest_plugins, resolve_workspace, snip, AgentOp, CrystalInner,
        CrystalState, SweepStats,
    };
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex, RwLock};

    /// 派发失败**必须**变成进程失败（退出码非 0）。
    ///
    /// 2026-10-21 二进制级实测抓到：派发器返回 `Err` 时错误被序列化进 JSON，
    /// 而函数照旧 `Ok(())` ⇒ 退出码 0 ⇒ 只看退出码的调用方会把失败读成通过
    /// （实测三类失败都返 0：产品未配置、产品不可达、未接线 op）。
    #[test]
    fn a_failed_dispatch_fails_the_process() {
        assert!(
            dispatch_outcome(Ok(serde_json::json!({"a": 1}))).is_ok(),
            "a successful dispatch must stay a success"
        );
        let failure = dispatch_outcome(Err("产品未配置：设 TRADE_API_URL 与 TRADE_API_TOKEN".to_owned()));
        assert!(
            failure.is_err(),
            "a failed dispatch must not report success: the exit code is what the machine reads"
        );
        let reason = failure.expect_err("it failed");
        assert!(
            reason.contains("产品未配置"),
            "the reason must reach the person reading the output: {reason}"
        );
    }

    /// **可翻面的执行器** —— 巡检的判据是「**持续**采样」⇒ 测试必须能让
    /// 执行器在**换上之后**才变坏（固定健康的执行器测不出这个缺口）。
    struct FlipExec {
        desc: nt_core_capability_tree::spine::CapabilityDescriptor,
        health: Arc<Mutex<nt_core_capability_tree::spine::CapabilityHealth>>,
    }

    impl nt_core_capability_tree::spine::CapabilityExecutor for FlipExec {
        fn descriptor(&self) -> nt_core_capability_tree::spine::CapabilityDescriptor {
            self.desc.clone()
        }
        fn execute(
            &self,
            input: serde_json::Value,
            _session: &str,
        ) -> nt_core_capability_tree::dispatch::BoxFuture<'static, Result<serde_json::Value, String>>
        {
            Box::pin(async move { Ok(input) })
        }
        fn health(&self) -> nt_core_capability_tree::spine::CapabilityHealth {
            self.health
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|e| e.into_inner().clone())
        }
    }

    /// 造一个**最小**的晶体状态（测试用；不碰网络、不起端口）。
    fn test_state() -> Arc<CrystalState> {
        Arc::new(CrystalState {
            inner: RwLock::new(CrystalInner {
                models: Vec::new(),
                token: String::new(),
                discover_limit: 5,
                file_upstreams: Vec::new(),
            }),
            health: Mutex::new(HashMap::new()),
            cdp: super::WebActHost::default(),
            plugin_data_dir: PathBuf::from("/nonexistent-nt-sweep-test"),
            sweep: Mutex::new(SweepStats::default()),
            sweep_interval_secs: 60,
        })
    }

    /// 测试间**串行化**插件命名空间的串行化守卫。
    ///
    /// 为什么需要（实测 2026-10-20）：`reload_manifest_plugins` 会摘掉
    /// 「不在本次清单里」的 `plugin::` id —— 而脊柱是**进程级全局**。
    /// ⇒ 同进程里两个 reload 用例并行时，A 的清单会把 B 刚登记的能力摘掉
    /// （表现为「superseded = 0」「removed = 1」这类看着像实现 bug 的现象）。
    ///
    /// 仓内同款守卫在 `nt_core_capability_tree::dispatch::test_guard`
    /// （`#[cfg(test)]`，跨 crate 不可见）⇒ 此处自备一把。
    fn plugin_guard() -> std::sync::MutexGuard<'static, ()> {
        static G: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
        G.get_or_init(|| std::sync::Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn snip_truncates_by_chars() {
        assert_eq!(snip("abcdef", 10), "abcdef");
        assert_eq!(snip("abcdef", 4), "abcd…");
        assert_eq!(snip("甲乙丙丁", 2), "甲乙…");
    }

    #[test]
    fn recall_keywords_splits_mixed() {
        let got = recall_keywords("GraphRAG记忆修复");
        assert!(got.contains(&"GraphRAG".to_owned()), "{got:?}");
        assert!(got.contains(&"记忆".to_owned()), "{got:?}");
        assert!(got.contains(&"修复".to_owned()), "{got:?}");
        assert!(recall_keywords("，。？！").is_empty());
        assert!(recall_keywords("a").is_empty());
    }

    #[test]
    fn context_ops_parse_all_shapes() {
        let ops = parse_context_ops(
            r#"{"ops": [{"op":"read","path":"a.txt"},{"op":"exec","cmd":"ls"},{"op":"web_search","query":"rust","count":3},{"op":"web_act","url":"https://example.com","action":"click","selector":"a"},{"op":"drop table"}]}"#,
        );
        assert_eq!(ops.len(), 4);
        assert!(matches!(ops[0], AgentOp::Read(_)));
        assert!(matches!(ops[1], AgentOp::Bash(_)));
        assert!(matches!(ops[2], AgentOp::WebSearch(_, 3)));
        assert!(matches!(ops[3], AgentOp::WebAct { .. }));
        assert!(parse_context_ops("not json").is_empty());
    }

    #[test]
    fn workspace_jail_blocks_escape() {
        assert!(resolve_workspace("../../etc").is_err());
        assert!(resolve_workspace("").is_ok());
    }

    /// P0/B1+B4 组合证据：清单 → 脊柱 → 进程内名录 → `/capabilities` id 可见。
    ///
    /// 只测单段（如 `discover_into_spine`）会漏掉「名录侧没接」或「ids 不并集」
    /// 这两类已发生过的断点，故此处跑完整组合。
    ///
    /// 语义已改（2026-10-20）：reload 从「先摘后登」改成「**先换后摘**」
    /// ⇒ 二次 reload **不再**把上一条 `plugin::` 摘掉（`removed == 0`），
    /// 而是原地替换（`superseded == 1`，旧版入回滚栈）。
    #[test]
    fn reload_manifest_plugins_wires_spine_and_registry() {
        use neotrix::l5_cognition::nt_crystal_core::plugins::nt_plugin::replace_crystal_plugin_records;

        let _g = plugin_guard();
        let dir = std::env::temp_dir().join(format!(
            "nt_crystal_serve_reload_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let plugins = dir.join("plugins");
        std::fs::create_dir_all(&plugins).expect("mkdir plugins");
        std::fs::write(
            plugins.join("echo.json"),
            serde_json::json!({
                "name": "t_reload_echo",
                "description": "回显 v1",
                "command": "cat",
                "args": []
            })
            .to_string(),
        )
        .expect("write manifest");

        let first = reload_manifest_plugins(&dir).expect("首次装载");
        assert_eq!(first.applied, 1, "首次装载应换上 1 条");
        assert_eq!(first.removed, 0, "首次装载没有旧 plugin:: 可摘");
        assert!(first.failures.is_empty(), "{:?}", first.failures);
        assert!(first.registry_failures.is_empty(), "{:?}", first.registry_failures);
        assert!(first.bad_manifests.is_empty(), "{:?}", first.bad_manifests);
        let id = "plugin::t_reload_echo";
        assert!(
            nt_core_capability_tree::nt_hub::CapabilityHub::contains(id).unwrap_or(false),
            "清单必须进脊柱"
        );
        assert!(
            neotrix::l5_cognition::nt_crystal_core::plugins::nt_plugin::crystal_plugin_ids()
                .iter()
                .any(|x| x == id),
            "清单必须进进程内名录（B1 快照登记）"
        );
        assert!(
            known_capability_ids().iter().any(|x| x == id),
            "/capabilities 的 ids 必须包含热插件（B4 可见性）"
        );

        // 第二次 reload（清单未变）：**原地替换**，不摘除 ⇒ 无 fail-closed 窗口。
        let second = reload_manifest_plugins(&dir).expect("二次装载");
        assert_eq!(second.applied, 1, "清单未变也应换上 1 条（原地替换）");
        assert_eq!(
            second.removed, 0,
            "⛔ 清单没变的 plugin:: 绝不能被摘（旧语义会先摘后登 ⇒ 空窗）"
        );
        assert_eq!(second.superseded, 1, "旧版本应入回滚栈");
        assert!(second.failures.is_empty(), "{:?}", second.failures);
        assert!(second.registry_failures.is_empty(), "{:?}", second.registry_failures);

        // 删掉 manifest → reload → 脊柱与名录都必须降级（不残留旧能力）。
        std::fs::remove_file(plugins.join("echo.json")).expect("remove manifest");
        let third = reload_manifest_plugins(&dir).expect("删除后 reload");
        assert_eq!(third.removed, 1, "删除后应摘掉旧 plugin::");
        assert_eq!(third.applied, 0, "没有清单 ⇒ 没有可换的");
        assert!(third.failures.is_empty(), "{:?}", third.failures);
        assert!(third.registry_failures.is_empty(), "{:?}", third.registry_failures);
        assert!(
            !nt_core_capability_tree::nt_hub::CapabilityHub::contains(id).unwrap_or(false),
            "删除 manifest 后脊柱必须查不到"
        );
        assert!(
            !neotrix::l5_cognition::nt_crystal_core::plugins::nt_plugin::crystal_plugin_ids()
                .iter()
                .any(|x| x == id),
            "删除 manifest 后名录必须摘除"
        );

        // 清场：摘掉测试插件，避免污染同进程其他测试。
        let _ = nt_core_capability_tree::nt_hub::CapabilityHub::unregister_namespace(0);
        nt_core_capability_tree::nt_rollback::forget(id);
        let _ = replace_crystal_plugin_records(Vec::new());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ADR P0 硬验收：「替换脚本：`/reload` 后新行为生效，**旧版本可回滚**」。
    ///
    /// 观测口径：脊柱描述里的 `description` 来自清单 ⇒ 改清单 = 换版本；
    /// 回滚后描述应**回到旧版本**（且回滚**可逆**：再回滚一次即前滚）。
    #[test]
    fn reload_then_rollback_restores_previous_version() {
        let _g = plugin_guard();
        let dir = std::env::temp_dir().join(format!(
            "nt_crystal_serve_rollback_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let plugins = dir.join("plugins");
        std::fs::create_dir_all(&plugins).expect("mkdir plugins");
        let manifest = plugins.join("echo.json");
        let write_manifest = |desc: &str| {
            std::fs::write(
                &manifest,
                serde_json::json!({
                    "name": "t_rb_echo",
                    "description": desc,
                    "command": "cat",
                    "args": []
                })
                .to_string(),
            )
            .expect("write manifest");
        };
        let live_desc = || {
            nt_core_capability_tree::spine::global_spine()
                .lock()
                .ok()
                .and_then(|g| g.descriptor("plugin::t_rb_echo"))
                .map(|d| d.description)
        };

        write_manifest("版本一");
        let first = reload_manifest_plugins(&dir).expect("首次装载");
        assert_eq!(first.applied, 1, "{:?}", first.failures);
        assert_eq!(live_desc().as_deref(), Some("版本一"));

        // 换清单 → reload ⇒ 新版本生效，旧版本入回滚栈。
        write_manifest("版本二");
        let second = reload_manifest_plugins(&dir).expect("二次装载");
        assert_eq!(second.applied, 1, "{:?}", second.failures);
        assert_eq!(second.superseded, 1, "旧版本必须入回滚栈");
        assert_eq!(live_desc().as_deref(), Some("版本二"), "新版本应生效");
        assert!(
            nt_core_capability_tree::nt_rollback::rollbackable_ids()
                .iter()
                .any(|x| x == "plugin::t_rb_echo"),
            "回滚栈里必须有这条能力"
        );

        // 回滚 ⇒ 换回版本一。
        assert!(
            nt_core_capability_tree::nt_rollback::rollback("plugin::t_rb_echo").expect("回滚"),
            "回滚应成功"
        );
        assert_eq!(live_desc().as_deref(), Some("版本一"), "回滚后应换回旧版本");

        // 回滚可逆：再来一次 ⇒ 前滚回版本二。
        assert!(
            nt_core_capability_tree::nt_rollback::rollback("plugin::t_rb_echo").expect("前滚"),
            "前滚应成功"
        );
        assert_eq!(live_desc().as_deref(), Some("版本二"), "回滚应可逆");

        // 清场。
        let _ = nt_core_capability_tree::nt_hub::CapabilityHub::unregister_namespace(0);
        nt_core_capability_tree::nt_rollback::forget("plugin::t_rb_echo");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 写坏的清单必须**看得见**（进 `bad_manifests`），且不许连累同层能力。
    #[test]
    fn reload_reports_broken_manifest_without_killing_others() {
        let _g = plugin_guard();
        let dir = std::env::temp_dir().join(format!(
            "nt_crystal_serve_broken_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let plugins = dir.join("plugins");
        std::fs::create_dir_all(&plugins).expect("mkdir plugins");
        std::fs::write(
            plugins.join("good.json"),
            serde_json::json!({
                "name": "t_broken_good",
                "description": "好的",
                "command": "cat",
                "args": []
            })
            .to_string(),
        )
        .expect("write manifest");
        std::fs::write(plugins.join("bad.json"), "{ 不是合法 JSON").expect("write bad manifest");

        let reload = reload_manifest_plugins(&dir).expect("装载");
        assert_eq!(reload.applied, 1, "好的一条应换上: {:?}", reload.failures);
        assert!(
            reload.bad_manifests.len() == 1,
            "坏清单必须被如实上报: {:?}",
            reload.bad_manifests
        );
        assert!(
            nt_core_capability_tree::nt_hub::CapabilityHub::contains("plugin::t_broken_good")
                .unwrap_or(false),
            "⛔ 一条坏清单不许连累同层其他能力"
        );

        let _ = nt_core_capability_tree::nt_hub::CapabilityHub::unregister_namespace(0);
        nt_core_capability_tree::nt_rollback::forget("plugin::t_broken_good");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 单次 poll 的极简 executor（`EngineExecutor::execute` 内部是**阻塞**调用
    /// —— 同步等子进程 ⇒ 一次 poll 即跑完）。
    ///
    /// 用 `Waker::noop()`（Rust 1.85 稳定）而非手写 `RawWaker` ——
    /// 后者需 `unsafe`，会被 `#![forbid(unsafe_code)]` 正确拦下
    /// （与 `neotrix-neobot` 侧同款）。
    fn block_on<T>(fut: nt_core_capability_tree::dispatch::BoxFuture<'static, T>) -> T {
        let mut fut = fut;
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        match fut.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(v) => v,
            std::task::Poll::Pending => {
                panic!("测试 executor 只 poll 一次；被测 future 竟然 Pending")
            }
        }
    }

    /// **对照判据**：清单**写坏** ⇒ 该能力**保活**（旧执行器继续服役），
    /// 且响应里**如实**列出被保住的 id。
    ///
    /// 为什么文件名必须与清单里的 `name` 一致（`t_keep_echo.json` /
    /// `name = t_keep_echo`）：解析层对「JSON 语法坏」的文件**只能**靠
    /// 文件名推断 id ⇒ 它用「目录内『文件名 stem == 清单 name』这条约定
    /// 是否被证伪」来判定可信度。文件名与 `name` 不一致 ⇒ 约定被证伪 ⇒
    /// **不给线索 ⇒ 不保活**（fail-closed，见 `neotrix-neobot` 同名用例）。
    #[test]
    fn 清单写坏时能力保活且如实上报() {
        let _g = plugin_guard();
        let dir = std::env::temp_dir().join(format!(
            "nt_crystal_serve_keep_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let plugins = dir.join("plugins");
        std::fs::create_dir_all(&plugins).expect("mkdir plugins");
        let manifest = plugins.join("t_keep_echo.json");
        std::fs::write(
            &manifest,
            serde_json::json!({
                "name": "t_keep_echo",
                "description": "保活 v1",
                "command": "cat",
                "args": []
            })
            .to_string(),
        )
        .expect("write manifest");

        let id = "plugin::t_keep_echo";
        let first = reload_manifest_plugins(&dir).expect("首次装载");
        assert_eq!(first.applied, 1, "{:?}", first.failures);
        assert!(first.kept.is_empty(), "首次装载没有保活项: {:?}", first.kept);
        assert!(
            nt_core_capability_tree::nt_hub::CapabilityHub::contains(id).unwrap_or(false),
            "清单必须进脊柱"
        );

        // 写坏清单（模拟「正在编辑，JSON 少个逗号」）⇒ reload。
        std::fs::write(&manifest, "{ 不是合法 JSON").expect("break manifest");
        let second = reload_manifest_plugins(&dir).expect("坏清单后 reload");
        assert_eq!(second.bad_manifests.len(), 1, "坏清单必须被如实上报: {:?}", second.bad_manifests);
        assert_eq!(
            second.bad_manifests[0].file, "t_keep_echo.json",
            "坏清单要报出是哪个文件: {:?}",
            second.bad_manifests
        );
        assert_eq!(
            second.kept,
            vec![id.to_owned()],
            "⛔ 清单写坏 ⇒ 该能力必须**保活**（旧执行器继续服役）: {:?}",
            second.kept
        );
        assert_eq!(second.removed, 0, "写坏不是删除 ⇒ 不该有任何摘除: {:?}", second);
        assert!(
            second.applied == 0,
            "⛔ 保留 ≠ 换新：写坏的清单没换上任何东西: {:?}",
            second
        );
        assert!(
            nt_core_capability_tree::nt_hub::CapabilityHub::contains(id).unwrap_or(false),
            "⛔ 写坏的清单不许把正在服役的能力摘掉"
        );
        // 仍**可调用**（跑的是旧执行器，不是「标记还在」）。
        let fut = nt_core_capability_tree::nt_hub::CapabilityHub::invoke_required(
            id,
            serde_json::json!({"op": "run", "args": {"k": "v"}}),
            "test:reload-keep",
        )
        .expect("保活的能力必须仍能派发");
        let out = block_on(fut).expect("cat 应回显");
        assert_eq!(out["k"], "v", "保活的能力必须仍能真的跑起来");
        // 名录里也必须还在（上报与事实相符）。
        assert!(
            neotrix::l5_cognition::nt_crystal_core::plugins::nt_plugin::crystal_plugin_ids()
                .iter()
                .any(|x| x == id),
            "⛔ 保活的能力必须仍在进程内名录里（否则上报与事实不符）"
        );

        // 清场。
        let _ = nt_core_capability_tree::nt_hub::CapabilityHub::unregister_namespace(0);
        nt_core_capability_tree::nt_rollback::forget(id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **对照判据（另一半）**：清单**被删掉** ⇒ 该能力**照常消失**。
    ///
    /// 与上一个用例构成一对：写坏 ⇒ 保活；删掉 ⇒ 消失。
    /// ⇒ 「写坏」与「删掉」必须走**两条不同的路径**。
    #[test]
    fn 清单删掉时能力消失() {
        let _g = plugin_guard();
        let dir = std::env::temp_dir().join(format!(
            "nt_crystal_serve_gone_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let plugins = dir.join("plugins");
        std::fs::create_dir_all(&plugins).expect("mkdir plugins");
        let manifest = plugins.join("t_gone_echo.json");
        std::fs::write(
            &manifest,
            serde_json::json!({
                "name": "t_gone_echo",
                "description": "会消失的能力",
                "command": "cat",
                "args": []
            })
            .to_string(),
        )
        .expect("write manifest");

        let id = "plugin::t_gone_echo";
        let first = reload_manifest_plugins(&dir).expect("首次装载");
        assert_eq!(first.applied, 1, "{:?}", first.failures);
        assert!(
            nt_core_capability_tree::nt_hub::CapabilityHub::contains(id).unwrap_or(false),
            "能力应在脊柱里"
        );

        // 删掉清单（**不是**写坏）⇒ reload。
        std::fs::remove_file(&manifest).expect("remove manifest");
        let second = reload_manifest_plugins(&dir).expect("删除后 reload");
        assert_eq!(second.removed, 1, "清单被删 ⇒ 该能力必须被摘: {:?}", second);
        assert!(
            second.kept.is_empty(),
            "⛔ 文件被删 ⇒ 没有线索 ⇒ 不许保活（否则删了还赖着）: {:?}",
            second.kept
        );
        assert!(
            !nt_core_capability_tree::nt_hub::CapabilityHub::contains(id).unwrap_or(false),
            "⛔ 清单被删 ⇒ 能力必须消失"
        );
        assert!(
            !neotrix::l5_cognition::nt_crystal_core::plugins::nt_plugin::crystal_plugin_ids()
                .iter()
                .any(|x| x == id),
            "清单被删 ⇒ 名录里也必须摘除"
        );

        // 清场。
        let _ = nt_core_capability_tree::nt_hub::CapabilityHub::unregister_namespace(0);
        nt_core_capability_tree::nt_rollback::forget(id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **已删除的能力不得被回滚「复活」**（非作者读 2026-10-20 实证的缺陷，已修）。
    ///
    /// 缺陷链：能力被摘（清单删了）⇒ 它的旧版本还留在回滚栈 ⇒
    /// 运维一次 `/v1/capabilities/rollback`（`all`）⇒ `Spine::replace` 的
    /// **无条件 insert** 把它**重新登记** ⇒ 复活 ⇒ `/invoke` 准入是
    /// 「脊柱已登记即允许」⇒ **复活即可被调用**。
    #[test]
    fn 删除能力后回滚不得复活() {
        let _g = plugin_guard();
        let dir = std::env::temp_dir().join(format!(
            "nt_crystal_serve_revive_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let plugins = dir.join("plugins");
        std::fs::create_dir_all(&plugins).expect("mkdir plugins");
        let manifest = plugins.join("echo.json");
        std::fs::write(
            &manifest,
            serde_json::json!({
                "name": "t_revive_echo",
                "description": "会消失的能力",
                "command": "cat",
                "args": []
            })
            .to_string(),
        )
        .expect("write manifest");

        let id = "plugin::t_revive_echo";
        let first = reload_manifest_plugins(&dir).expect("首次装载");
        assert_eq!(first.applied, 1, "{:?}", first.failures);
        assert!(
            nt_core_capability_tree::nt_hub::CapabilityHub::contains(id).unwrap_or(false),
            "能力应在脊柱里"
        );

        // 删 manifest → reload ⇒ 能力消失，且回滚栈必须被清。
        std::fs::remove_file(&manifest).expect("remove manifest");
        let second = reload_manifest_plugins(&dir).expect("删除后 reload");
        assert_eq!(second.removed, 1, "删除后应摘掉该能力");
        assert!(
            !nt_core_capability_tree::nt_hub::CapabilityHub::contains(id).unwrap_or(false),
            "能力应已消失"
        );
        assert!(
            !nt_core_capability_tree::nt_rollback::rollbackable_ids()
                .iter()
                .any(|x| x == id),
            "⛔ 已删能力不许留在回滚栈（上报数失真 + 内存无界 + 可复活）"
        );

        // 全量回滚 ⇒ 不得复活。
        let (done, errors) = nt_core_capability_tree::nt_rollback::rollback_all();
        assert!(errors.is_empty(), "{errors:?}");
        assert!(
            !done.iter().any(|x| x == id),
            "⛔ 已删能力不该出现在回滚结果里"
        );
        assert!(
            !nt_core_capability_tree::nt_hub::CapabilityHub::contains(id).unwrap_or(false),
            "⛔ 已删能力绝不能被回滚复活（复活即可被 /invoke 调用）"
        );

        let _ = nt_core_capability_tree::nt_hub::CapabilityHub::unregister_namespace(0);
        nt_core_capability_tree::nt_rollback::forget(id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **自动回滚如实上报**（ADR §6.3「回归指标越线自动 `replace(old)`」）。
    ///
    /// 端到端判据链：清单里的 `command` 指向**不存在的二进制** ⇒ 引擎探不到
    /// ⇒ 执行器**自报不健康** ⇒ 换上之后的体检把它**换回上一版**
    /// ⇒ 响应里 `auto_rolled_back` 如实列出被换回的 id。
    ///
    /// 变异证据：把枢纽里的体检那一步去掉 ⇒ 本用例**必须变红**
    /// （`auto_rolled_back` 为空，且活着的会是坏版本 "v2"）。
    #[test]
    fn reload_manifest_plugins_reports_auto_rollback() {
        let _g = plugin_guard();
        let dir = std::env::temp_dir().join(format!(
            "nt_crystal_serve_autorb_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let plugins = dir.join("plugins");
        std::fs::create_dir_all(&plugins).expect("mkdir plugins");
        let manifest = plugins.join("t_auto_echo.json");
        let id = "plugin::t_auto_echo";

        // ① 健康版本（`cat` 在 PATH 里 ⇒ 引擎探得到 ⇒ 自报健康）。
        std::fs::write(
            &manifest,
            serde_json::json!({
                "name": "t_auto_echo",
                "description": "回显 v1",
                "command": "cat",
                "args": []
            })
            .to_string(),
        )
        .expect("write manifest");
        let first = reload_manifest_plugins(&dir).expect("首次装载");
        assert_eq!(first.applied, 1, "{:?}", first.failures);
        assert!(
            first.auto_rolled_back.is_empty(),
            "首次装载没有上一版可退 ⇒ 不该有自动回滚: {:?}",
            first.auto_rollback_details
        );

        // ② 换成**不健康**版本（二进制不存在 ⇒ 引擎自报 Unhealthy）。
        std::fs::write(
            &manifest,
            serde_json::json!({
                "name": "t_auto_echo",
                "description": "回显 v2",
                "command": "definitely_no_such_binary_xyz",
                "args": []
            })
            .to_string(),
        )
        .expect("write manifest");
        let second = reload_manifest_plugins(&dir).expect("二次装载");
        assert_eq!(second.applied, 1, "清单未变也应换上 1 条（原地替换）");
        assert_eq!(second.superseded, 1, "旧版本应入回滚栈");
        assert_eq!(
            second.auto_rolled_back,
            vec![id.to_owned()],
            "⛔ 自报不健康的新版本必须被自动回滚并如实上报: {:?}",
            second.auto_rollback_details
        );
        assert!(
            second.auto_rollback_details[0].rolled_back,
            "{:?}",
            second.auto_rollback_details
        );
        assert!(
            second.auto_rollback_details[0]
                .reason
                .contains("definitely_no_such_binary_xyz"),
            "判据必须带上自述原文: {:?}",
            second.auto_rollback_details
        );

        // ③ 活着的仍是**上一版**（描述还是 v1 ⇒ 换回的是旧执行器）。
        let descs = nt_core_capability_tree::nt_hub::CapabilityHub::descriptors().unwrap_or_default();
        let live = descs
            .iter()
            .find(|d| d.id == id)
            .expect("能力应仍在脊柱里");
        assert_eq!(
            live.description, "回显 v1",
            "⛔ 自动回滚后活着的必须是上一版"
        );

        // ④ 响应体：`auto_rolled_back` 如实列出，**且不**影响 `ok`。
        let json = plugin_reload_json(&second, &Ok(0));
        assert_eq!(json["auto_rolled_back"][0], id, "响应必须如实列出: {json}");
        assert_eq!(
            json["auto_rolled_back"].as_array().map(|a| a.len()),
            Some(1),
            "{json}"
        );
        assert_eq!(
            json["ok"], true,
            "⛔ 自动回滚**不是** reload 失败（`ok` 的口径不变）: {json}"
        );

        // 清场（别把测试残留留给别的用例）。
        let _ = nt_core_capability_tree::nt_hub::CapabilityHub::unregister(id, 0);
        nt_core_capability_tree::nt_rollback::forget(id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 响应里 `auto_rolled_back` **空数组也算如实**（没判不健康 ⇒ 就没有）。
    ///
    /// 为什么单独钉一条：字段缺失与「空数组」在 JSON 里长得不一样 ——
    /// 字段缺失 = 上报口径不明（读的人不知道是没体检还是漏报）。
    #[test]
    fn reload_响应里自动回滚字段恒在() {
        let _g = plugin_guard();
        let dir = std::env::temp_dir().join(format!(
            "nt_crystal_serve_autorb_empty_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let plugins = dir.join("plugins");
        std::fs::create_dir_all(&plugins).expect("mkdir plugins");
        std::fs::write(
            plugins.join("t_auto_ok.json"),
            serde_json::json!({
                "name": "t_auto_ok",
                "description": "健康的插件",
                "command": "cat",
                "args": []
            })
            .to_string(),
        )
        .expect("write manifest");

        let reload = reload_manifest_plugins(&dir).expect("装载");
        assert!(reload.auto_rolled_back.is_empty(), "{:?}", reload.auto_rollback_details);
        let json = plugin_reload_json(&reload, &Ok(0));
        assert!(
            json["auto_rolled_back"].is_array(),
            "⛔ `auto_rolled_back` 必须恒在（空也要是数组）: {json}"
        );
        assert_eq!(json["auto_rolled_back"].as_array().map(|a| a.len()), Some(0));

        let _ = nt_core_capability_tree::nt_hub::CapabilityHub::unregister(
            "plugin::t_auto_ok",
            0,
        );
        nt_core_capability_tree::nt_rollback::forget("plugin::t_auto_ok");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── 回滚巡检（ADR §6.3：换上**之后**才坏 ⇒ 换回上一版）──────────────

    /// **巡检接线（端到端）**：换上时健康、**之后**才坏的能力 ⇒ 巡检把它
    /// 换回上一版，并**如实计数**（换回了几个 / 几个不健康却没换回）。
    ///
    /// 变异证据：把 [`super::run_rollback_sweep`] 里的巡检那一步去掉
    /// ⇒ 本用例**必须变红**（活着的会停在 "v2"，且 `rolled_back` 计数为 0）。
    #[test]
    fn 巡检_换上之后变坏则换回旧版且如实计数() {
        use nt_core_capability_tree::nt_hub::CapabilityHub;
        use nt_core_capability_tree::nt_rollback;
        use nt_core_capability_tree::spine::{CapabilityDescriptor, CapabilityHealth};

        let _g = plugin_guard();
        let id = "plugin::t_sweep_echo";
        nt_rollback::forget(id);
        let _ = CapabilityHub::unregister(id, 0);

        // v1 登记（健康）。
        let _ = CapabilityHub::replace_executor(Arc::new(FlipExec {
            desc: CapabilityDescriptor::new(id.to_owned(), "v1"),
            health: Arc::new(Mutex::new(CapabilityHealth::Healthy)),
        }))
        .expect("登记 v1");
        // 换上 v2（**此刻健康**）⇒ 旧版入栈（= 有上一版可退）。
        let v2_cell = Arc::new(Mutex::new(CapabilityHealth::Healthy));
        let old = CapabilityHub::replace_executor(Arc::new(FlipExec {
            desc: CapabilityDescriptor::new(id.to_owned(), "v2"),
            health: Arc::clone(&v2_cell),
        }))
        .expect("换 v2")
        .expect("应换下 v1");
        nt_rollback::push_version(id, old).expect("压栈");

        // v2 **之后**坏掉（二进制被删 ⇒ 引擎自报不健康）。
        {
            let mut guard = v2_cell.lock().expect("健康开关锁");
            *guard = CapabilityHealth::Unhealthy("二进制已消失".to_owned());
        }

        let state = test_state();
        // 第 1 轮：未达确认窗口 ⇒ 不换。
        let first = super::run_rollback_sweep(&state).expect("巡检");
        assert!(!first.rolled_back.contains(&id.to_owned()), "{first:?}");
        // 第 2 轮：连续两次 ⇒ 换回上一版。
        let second = super::run_rollback_sweep(&state).expect("巡检");
        assert!(
            second.rolled_back.contains(&id.to_owned()),
            "⛔ 换上之后才坏的能力必须被巡检换回: {second:?}"
        );
        let live = nt_core_capability_tree::spine::global_spine()
            .lock()
            .ok()
            .and_then(|g| g.descriptor(id))
            .map(|d| d.description);
        assert_eq!(live.as_deref(), Some("v1"), "⛔ 换回后活着的必须是旧版");

        // 如实计数（不静默）：轮数 / 换回数 / 最近一轮明细。
        let view = state.sweep_view();
        assert_eq!(view["sweeps"].as_u64(), Some(2), "{view}");
        assert_eq!(view["rolled_back"].as_u64(), Some(1), "{view}");
        assert!(
            view["last"]
                .as_array()
                .map(|a| a
                    .iter()
                    .any(|e| e["id"] == id && e["swapped_back"] == true))
                .unwrap_or(false),
            "最近一轮的明细要能看到这条换回: {view}"
        );

        // 清场。
        let _ = CapabilityHub::unregister(id, 0);
        nt_rollback::forget(id);
    }

    /// **后台巡检任务真的会跑**（周期巡检必须是活的接线，不是死代码）。
    ///
    /// 用 1s 间隔起一个巡检任务 ⇒ 等它跑完第一轮 ⇒ 计数必须增长。
    /// 守护：最多等 15s；超时即红（= 证明「巡检压根没跑」）。
    #[test]
    fn 后台巡检任务会周期执行() {
        let _g = plugin_guard();
        let state = test_state();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("建 runtime");
        runtime.block_on(async {
            super::spawn_rollback_sweeper(Arc::clone(&state), 1);
            for _ in 0..150 {
                if state.sweep_view()["sweeps"].as_u64().unwrap_or(0) >= 1 {
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        });
        assert!(
            state.sweep_view()["sweeps"].as_u64().unwrap_or(0) >= 1,
            "⛔ 后台巡检任务压根没跑（周期巡检必须是活的接线，不是死代码）"
        );
    }

    // ── 复杂度感知排序（2026-10-28 magpie 熔炼）────────────────────────────
    //
    // 判据四条（每条给「死/活」两态，禁止只测绿的那态）：
    // ① 短闲聊 ⇒ Fast；
    // ② 超长/硬关键词 ⇒ Powerful；
    // ③ 尺寸标记 token 精确（`31b` 不被 `1b` 吞；`gpt-5-mini` 判 Fast）；
    // ④ 组内保持健康序 + 无匹配 ⇒ 原序不动（不许静默丢掉任何候选）。
    #[test]
    fn classify_query_tier_boundaries() {
        use super::{classify_query_tier, QueryTier};
        // 活态：短且无信号 ⇒ Fast。
        assert_eq!(classify_query_tier("你好"), QueryTier::Fast, "短闲聊应判 Fast");
        // 活态：硬关键词 ⇒ Powerful（即使不算长）。
        assert_eq!(classify_query_tier("帮我重构这个架构"), QueryTier::Powerful, "硬关键词须升档");
        // 活态：长度单因命中（200 字符以上但无硬词）⇒ Powerful。
        let long = "a".repeat(2100);
        assert_eq!(classify_query_tier(&long), QueryTier::Powerful, "超长输入判 Powerful");
        // 活态：中长且无硬词 ⇒ Balanced（既不省也不浪费）。
        assert_eq!(classify_query_tier(&"a".repeat(600)), QueryTier::Balanced, "中长普通输入判 Balanced");
        // 死态：空串不许误判 Powerful（长度优先的 bug）。
        assert_eq!(classify_query_tier(""), QueryTier::Fast, "空输入判 Fast（平凡）");
    }

    #[test]
    fn model_tier_hint_no_substring_trap() {
        use super::{model_tier_hint, QueryTier};
        // 活态：token 精确解析 —— `31b` 含子串 `1b`，却不许被吞成 Fast。
        assert_eq!(model_tier_hint("qwen-31b"), QueryTier::Balanced, "31b = 中型");
        assert_eq!(model_tier_hint("llama-8b"), QueryTier::Fast, "8b = 轻量");
        assert_eq!(model_tier_hint("llama-235b"), QueryTier::Powerful, "235b = 强");
        // 死态（子串陷阱）：`gpt-5-pro` 若先判「具体标记」会错判 Powerful。
        assert_eq!(model_tier_hint("gpt-5-mini"), QueryTier::Fast, "具体标记压家族名");
        assert_eq!(model_tier_hint("gpt-5-pro"), QueryTier::Powerful, "pro 压 family");
        // 死态：无标记不许崩也不许误判。
        assert_eq!(model_tier_hint("opencode/zen"), QueryTier::Balanced, "无标记 = Balanced");
        assert_eq!(model_tier_hint(""), QueryTier::Balanced, "空串 Balanced");
    }

    #[test]
    fn order_by_tier_promotes_matched_keeps_rest() {
        use super::{order_by_tier, model_tier_hint, QueryTier};
        use neotrix::l1_action::nt_io::universal_model::openai_adapter::OpenAIUniversal;
        let mk = |id: &str| (id.to_owned(), Arc::new(OpenAIUniversal::new(String::new(), id)));
        // 组内保持健康序；组间 tier 匹配者前置，其余后置。
        let pool = vec![
            mk("llama-8b"),          // 0 Fast
            mk("llama-70b"),         // 1 Powerful
            mk("zen"),               // 2 Balanced
            mk("gpt-5-mini"),        // 3 Fast
        ];
        let health_order = vec![0usize, 1, 2, 3];
        // Powerful 请求 ⇒ 1 前置，其余保持原序。
        let out = order_by_tier(health_order.clone(), &pool, QueryTier::Powerful);
        assert_eq!(out, vec![1, 0, 2, 3], "Powerful 请求须把 70b 前置且不动其余顺序");
        // Fast 请求 ⇒ 0 与 3 按原序前置（组内保持健康序，不是反转）。
        let out = order_by_tier(health_order.clone(), &pool, QueryTier::Fast);
        assert_eq!(out, vec![0, 3, 1, 2], "Fast 请求：两个轻量模型按原序前置");
        // 无匹配 ⇒ 原序完全不动（静默丢候选 = 丢可用上游）。
        let only = vec![mk("weird-model-v1"), mk("weird-model-v2")];
        let out = order_by_tier(vec![0, 1], &only, QueryTier::Powerful);
        assert_eq!(out, vec![0, 1], "无匹配时不许重排（不许静默丢候选）");
        // 巡 invariant：排序输出是输入的多重集（不许丢/复制/伪造索引）。
        let mut a = out.clone();
        a.sort_unstable();
        assert_eq!(a, vec![0, 1], "排序须是输入集合的重排");
        // 对照探针：hint 自己判得出（否则本测试的命题是空的）。
        assert_ne!(model_tier_hint("llama-8b"), model_tier_hint("llama-70b"), "探针：两个模型须不同档");
    }
}
