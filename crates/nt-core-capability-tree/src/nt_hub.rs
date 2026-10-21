//! **能力枢纽（CapabilityHub）** —— 统一热插拔的**编排层**。
//!
//! # 它在架构里的位置（三个问题三个答案）
//!
//! | 问题 | 答案 | 依据 |
//! |---|---|---|
//! | 谁是能力真源？ | [`crate::spine`] | 注册/拔除/派发/上架全部读同一份（见 spine 模块头） |
//! | 谁提供插件？ | `PluginCapabilitySource` 实现者 | 本模块**不认识**任何具体插件格式 |
//! | 谁调能力？ | 本模块 [`CapabilityHub::invoke`] | 薄薄一层门面，**不缓存**任何状态 |
//!
//! **本模块不持有状态**。它每次都问脊柱 ⇒ 于是「Hub 里说有、
//! 脊柱里没有」这种不一致**在结构上不可能出现**。
//! 历史上正是这种不一致让「已上架但调不动」成为常态（见 spine 模块头取证）。
//!
//! # 为什么不把插件格式写进本 crate
//!
//! 插件清单（单命令 `PluginManifest` / 多 op `OpPluginManifest`）住在
//! `neotrix-neobot`，而依赖方向是 `nt_core_capability_tree ← neobot ← core`。
//! 若本 crate 直接 `use` 那两个类型 ⇒ **循环依赖**，cargo 直接报错。
//!
//! ⇒ 故本 crate **只定义 trait**（[`PluginCapabilitySource`]），
//! 由 `neotrix-neobot` 侧提供实现（`nt_capability_hub::ManifestDirSource`），
//! 由 `neotrix-core` 的晶体宿主在启动时调用 [`CapabilityHub::discover`]。
//! **插件格式的演化因此不牵动本 crate**（改 JSON 字段不触发脊柱层重编）。
//!
//! # 契约（fail-closed）
//!
//! - 登记冲突 ⇒ 记入 [`HubReport::failures`]，**不**覆盖既有执行器
//!   （覆盖是 [`crate::spine::Spine::replace`] 的语义，两者故意不同）。
//! - 一个来源里某条登记失败 ⇒ **不中断**整批（一个坏插件不该让好插件一起消失），
//!   但失败**一定**出现在报告里 ⇒ 调用方能如实知道少了谁。
//! - 调未登记能力 ⇒ [`CapabilityHub::invoke`] 返回 `Ok(None)`，
//!   [`CapabilityHub::invoke_required`] 返回 `Err(NotRegistered)`。
//!   绝**不**退化成 `Ok(json!({}))` —— 那会把「没实现」伪装成「执行成功」。
//! - 热重载时「**清单写坏**」与「**清单被删**」是**两条不同的路径**（2026-10-20）：
//!   写坏 ⇒ 该 id 进保留清单 ⇒ **旧执行器继续服役**（[`ReloadOutcome::kept`]）；
//!   被删 ⇒ 解析层不给线索 ⇒ 照常摘除（[`ReloadOutcome::removed`]）。
//!   保活一个**错的** id = 复活别人 ⇒ 线索拿不准时**不给**（fail-closed）。

use std::sync::Arc;

use serde_json::Value;

use crate::dispatch::BoxFuture;
use crate::spine::{CapabilityDescriptor, CapabilityExecutor, CapabilityHealth, SpineError};

/// 插件能力 id 的统一命名空间前缀。
///
/// 晶体 `/v1/capabilities/invoke` 的准入门据此区分「市场清单里的能力」
/// 与「插件带来的能力」—— 后者**不在**编译期市场清单里，但**在**脊柱里。
pub const PLUGIN_NAMESPACE: &str = "plugin::";

/// 某条能力是否属于插件命名空间。
pub fn is_plugin_id(id: &str) -> bool {
    id.starts_with(PLUGIN_NAMESPACE)
}

// ─── 错误 ────────────────────────────────────────────────────────────────

/// 枢纽错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HubError {
    /// 能力未登记。**fail-closed 的唯一形态**（`spine::dispatch` 的 `Ok(None)`）。
    NotRegistered(String),
    /// 登记冲突：id 已被占用。`register` 语义**不覆盖**（要覆盖用 `replace`）。
    AlreadyRegistered(String),
    /// 拔除不存在的 id。
    NotFound(String),
    /// 脊柱锁投毒 / 脊柱层错误。
    Spine(SpineError),
    /// 派发面本身不可用（脊柱锁投毒；`spine::dispatch` 的错误口径）。
    DispatchUnavailable(String),
}

impl std::fmt::Display for HubError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRegistered(id) => write!(f, "能力未登记: {id}"),
            Self::AlreadyRegistered(id) => write!(f, "能力已登记（register 不覆盖）: {id}"),
            Self::NotFound(id) => write!(f, "能力不存在: {id}"),
            Self::Spine(e) => write!(f, "脊柱错误: {e}"),
            Self::DispatchUnavailable(e) => write!(f, "派发面不可用: {e}"),
        }
    }
}

impl std::error::Error for HubError {}

impl From<SpineError> for HubError {
    fn from(e: SpineError) -> Self {
        match e {
            SpineError::AlreadyExists(id) => Self::AlreadyRegistered(id),
            SpineError::NotFound(id) => Self::NotFound(id),
            other => Self::Spine(other),
        }
    }
}

// ─── 来源 ────────────────────────────────────────────────────────────────

/// 一批插件能力**事务化热替换**的结果。
///
/// # 为什么要有这个结构（2026-10-20 ADR P0 硬验收）
///
/// 此前宿主侧的热重载语义是「**先摘 `plugin::` 命名空间，再重新登记**」
/// （因为 `register` 是「不覆盖」语义，只能先摘）。
/// ⇒ 摘除与重登之间存在一个 **fail-closed 窗口**：此刻调用命中不到任何
/// 执行器，返回 `Ok(None)`；**清单写坏的那一次 reload 会把整层插件打趴下**，
/// 直到人把 JSON 改对为止。
///
/// 本结构承载「**先换后摘**」的事务语义：
///
/// 1. **换**：逐条 `replace`（单次 `BTreeMap::insert`，不可能中途失败）
///    ⇒ 清单没变的 id **始终有执行器**，不存在空窗；
/// 2. **摘**：只摘「新集合里已不存在、且**未被要求保留**」的 `plugin::` id
///    ⇒ 只有**真的被删掉**的能力才会消失；**清单写坏**的那条由
///    [`ReloadOutcome::kept`] 单独记账（见下）。
///
/// 换下来的**旧执行器**由本枢纽**压进回滚栈**（见 [`crate::nt_rollback`]）——
/// 它是回滚的原材料（[`ReloadOutcome::superseded`] 只是给调用方**看**的清单）。
///
/// # 三种结果必须能区分开（2026-10-20 新增 `kept`）
///
/// | 字段 | 含义 | 跑的是谁 |
/// |---|---|---|
/// | [`ReloadOutcome::applied`] | **本次换上** | 新执行器 |
/// | [`ReloadOutcome::kept`] | **本次保留**（清单写坏 ⇒ 旧执行器继续服役） | **旧**执行器 |
/// | [`ReloadOutcome::removed`] | **本次摘除**（清单被删了） | 无（能力消失）|
///
/// `kept` **不得**混进 `applied` / `superseded`：保留的 id 跑的还是**旧版**
/// 执行器，把它报成「换上了」就是**撒谎**（调用方会以为新行为已生效）。
///
/// # 自动回滚（ADR §6.3「回归指标越线自动 `replace(old)`」）
///
/// 本次**换上**之后要做一次体检：新执行器**自报不健康** ⇒ 立刻换回上一版，
/// 并把这件事记进 [`ReloadOutcome::auto_rolled_back`]。
/// 判据口径与四条边界见 [`crate::nt_rollback::auto_rollback_unhealthy`]。
#[derive(Default)]
pub struct ReloadOutcome {
    /// 成功换上的 id（新登记 + 原地替换，按传入顺序）。
    pub applied: Vec<String>,
    /// 被摘掉的旧 id（新集合里已不存在、且未被要求保留）。
    pub removed: Vec<String>,
    /// **本次保留**的 id（清单写坏 ⇒ 旧执行器继续服役；**不在** `applied` 里）。
    pub kept: Vec<String>,
    /// 失败明细 —— 如实上报，不吞任何一条。
    pub failures: Vec<HubFailure>,
    /// 被换下的**旧执行器**（= 可回滚的上一版）。
    ///
    /// ⚠️ 本枢纽**已经**把旧执行器压进回滚栈（[`crate::nt_rollback`]）——
    /// 这份清单是给调用方**看**的（谁被换下了），不是让它再压一遍
    /// （压两遍 ⇒ 同一版本占两格 ⇒ 回滚栈虚高）。
    pub superseded: Vec<(String, Arc<dyn CapabilityExecutor>)>,
    /// **自动回滚**记录（本次换上后自报不健康 ⇒ 已换回上一版）。
    ///
    /// 空 = 本次没有能力被判不健康（**不是**「没体检」——体检恒做）。
    pub auto_rolled_back: Vec<crate::nt_rollback::AutoRollback>,
}

impl std::fmt::Debug for ReloadOutcome {
    /// 手写 `Debug`：`Arc<dyn CapabilityExecutor>` 没有 `Debug` 实现，
    /// 而这份结果要进日志与测试断言 —— 只打 id，**不打执行器**。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReloadOutcome")
            .field("applied", &self.applied)
            .field("removed", &self.removed)
            .field("kept", &self.kept)
            .field("failures", &self.failures)
            .field(
                "superseded",
                &self.superseded.iter().map(|(id, _)| id).collect::<Vec<_>>(),
            )
            .field("auto_rolled_back", &self.auto_rolled_back)
            .finish()
    }
}

/// 一条待登记能力：描述 + 执行器（执行器可带状态，这是插件的硬需求）。
#[derive(Clone)]
pub struct PluginCapabilityEntry {
    pub descriptor: CapabilityDescriptor,
    pub executor: Arc<dyn CapabilityExecutor>,
}

impl PluginCapabilityEntry {
    pub fn new(descriptor: CapabilityDescriptor, executor: Arc<dyn CapabilityExecutor>) -> Self {
        Self {
            descriptor,
            executor,
        }
    }
}

/// 插件来源 —— 本 crate **只**认这个 trait，不认任何具体清单格式。
///
/// 实现者负责把「外部世界的插件」翻译成 [`PluginCapabilityEntry`]；
/// 翻译失败（JSON 坏了 / 二进制缺失）由实现者自行决定跳过还是产出坏条目，
/// 但**必须**如实反映在产出的条目里（例如用 `health() = Unhealthy` 标记）。
pub trait PluginCapabilitySource {
    /// 列出本来源提供的全部能力。
    ///
    /// 注意：本方法**不应**因为单个插件坏掉就整体失败 —— 返回值里能表达
    /// 「部分可用」比「全部丢失」有用。但若连目录都读不了，返回空即可，
    /// 调用方据 [`HubReport::failures`] 为空且 `registered` 为空自行判断。
    fn entries(&self) -> Vec<PluginCapabilityEntry>;

    /// 来源的名字（用于错误定位，如 `dir:/data/plugins`）。
    fn source_id(&self) -> String {
        "anonymous".to_owned()
    }
}

// ─── 报告 ────────────────────────────────────────────────────────────────

/// 一条登记失败。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubFailure {
    /// 失败的能力 id（或文件名）。
    pub id: String,
    /// 人读原因（脊柱错误原文 / 清单错误原文）。
    pub reason: String,
}

/// 登记报告 —— **如实**记录成功与失败，不吞任何一条。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HubReport {
    pub registered: Vec<String>,
    pub failures: Vec<HubFailure>,
}

impl HubReport {
    pub fn is_clean(&self) -> bool {
        self.failures.is_empty()
    }
    pub fn registered_count(&self) -> usize {
        self.registered.len()
    }
    pub fn failure_count(&self) -> usize {
        self.failures.len()
    }
    /// 合并两份报告（多来源合并时用）。
    pub fn merge(&mut self, other: HubReport) {
        self.registered.extend(other.registered);
        self.failures.extend(other.failures);
    }
}

// ─── 枢纽 ────────────────────────────────────────────────────────────────

/// 统一热插拔枢纽 —— 编排层，无状态。
#[derive(Debug, Default, Clone, Copy)]
pub struct CapabilityHub;

impl CapabilityHub {
    pub const fn new() -> Self {
        Self
    }

    /// 从一个来源发现并登记全部能力。**逐条隔离**：单条失败不影响其余。
    ///
    /// 返回值里 `registered` 与 `failures` 并存才是正常情况 —— 调用方若
    /// 只看 `registered.len()` 就等于把失败藏起来了。
    pub fn discover(source: &dyn PluginCapabilitySource) -> HubReport {
        Self::discover_with_entries(source).0
    }

    /// 与 [`CapabilityHub::discover`] 同语义，但**同时返回发现的条目快照**。
    ///
    /// 为什么需要（2026-10-20 晶体热插拔 P0）：宿主除了把条目登记进脊柱，
    /// 还要把同一条目登记进**进程内插件名录**（`PluginRegistry::register_meta`）
    /// ⇒ 若名录侧再 `source.entries()` 扫一遍，就是同一目录两次解析，两次结果
    /// 在文件被并发改写时可能不一致。⇒ 一次解析，两个消费方。
    ///
    /// 返回的条目**含登记失败者**：它们在脊柱里不可执行，但在名录里仍应可见
    /// （「装了什么」与「能不能跑」是两码事；失败原因在 `report.failures`）。
    pub fn discover_with_entries(
        source: &dyn PluginCapabilitySource,
    ) -> (HubReport, Vec<PluginCapabilityEntry>) {
        let entries = source.entries();
        let mut report = HubReport::default();
        for entry in entries.iter().cloned() {
            let id = entry.descriptor.id.clone();
            match Self::register(entry) {
                Ok(()) => report.registered.push(id),
                Err(e) => report.failures.push(HubFailure {
                    id,
                    reason: format!("[{}] {e}", source.source_id()),
                }),
            }
        }
        (report, entries)
    }

    /// 从多个来源发现（顺序即优先级；同 id 后者会撞上 `AlreadyRegistered`）。
    pub fn discover_all(sources: &[&dyn PluginCapabilitySource]) -> HubReport {
        let mut report = HubReport::default();
        for s in sources {
            report.merge(Self::discover(*s));
        }
        report
    }

    /// 登记单条能力（不覆盖既有 id）。
    pub fn register(entry: PluginCapabilityEntry) -> Result<(), HubError> {
        crate::spine::with_spine(|s| s.register(entry.executor))
            .map_err(HubError::from)?
            .map_err(HubError::from)
    }

    /// 事务化替换（返回旧执行器）。
    pub fn replace(
        entry: PluginCapabilityEntry,
    ) -> Result<Option<Arc<dyn CapabilityExecutor>>, HubError> {
        crate::spine::with_spine(|s| s.replace(entry.executor))
            .map_err(HubError::from)?
            .map_err(HubError::from)
    }

    /// **只换执行器**、不动描述的原地替换（回滚路径用）。
    ///
    /// 与 [`CapabilityHub::replace`] 的区别：后者要求调用方重新构造
    /// `PluginCapabilityEntry`（描述 + 执行器），而回滚手里只有**上一版的
    /// 执行器** ⇒ 描述必须沿用旧执行器自带的 `descriptor()`
    /// （`Spine::replace` 以执行器自述的 id 为准 ⇒ 天然一致）。
    pub fn replace_executor(
        exec: Arc<dyn CapabilityExecutor>,
    ) -> Result<Option<Arc<dyn CapabilityExecutor>>, HubError> {
        crate::spine::with_spine(|s| s.replace(exec))
            .map_err(HubError::from)?
            .map_err(HubError::from)
    }

    /// **事务化热替换**一批插件能力：**先换后摘**（无 fail-closed 窗口）。
    ///
    /// 语义见 [`ReloadOutcome`] 的模块注释。要点：
    ///
    /// - **换**：`replace` 逐条进行 ⇒ 清单没变的 id **全程可派发**；
    /// - **摘**：只摘「新集合里已不存在」的 `plugin::` id
    ///   ⇒ **同层其他能力不受牵连**（一条坏清单不会连累整层）；
    ///   **坏清单那条本身**（解析层跳过 ⇒ 不在新集合里）**会被摘掉** ——
    ///   要「坏清单保活」请用 [`CapabilityHub::reload_plugin_entries_keeping`]
    ///   把「坏文件 ⇒ id 线索」传进来（线索的推断规则与局限见
    ///   `neotrix-neobot::nt_capability_hub`）；
    /// - **失败不中断整批**（一个坏插件不该让好插件一起消失），但失败必进
    ///   [`ReloadOutcome::failures`]；
    /// - 换下来的旧执行器**由本函数压进回滚栈**（[`crate::nt_rollback`]），
    ///   [`ReloadOutcome::superseded`] 只是给调用方**看**的清单。
    ///
    /// 本函数**不保留**任何 id（等价于 `reload_plugin_entries_keeping(entries, &[])`），
    /// 保留语义是**显式**传入的 —— 避免「默认保活」把「清单被删」也变成保活。
    pub fn reload_plugin_entries(entries: Vec<PluginCapabilityEntry>) -> ReloadOutcome {
        Self::reload_plugin_entries_keeping(entries, &[])
    }

    /// 同 [`CapabilityHub::reload_plugin_entries`]，但额外接受一份**保留清单**。
    ///
    /// # 保留语义（2026-10-20：「清单写坏 ≠ 能力被删」）
    ///
    /// `keep_ids` 里的 id **不进** stale 摘除名单 ⇒ 即使本次清单里没有它们，
    /// **旧执行器继续服役**（该能力不消失）。
    ///
    /// 为什么需要：解析层会跳过**写坏**的清单（如 JSON 少个逗号，正在编辑中）
    /// ⇒ 该 id 不在新集合里 ⇒ 旧语义下被当成「已删除」而摘掉
    /// ⇒ **一次编辑事故就能把正在服役的能力打掉**。
    /// ⇒ 宿主把「坏文件 ⇒ id 线索」传进来 ⇒ 旧执行器继续服役，
    /// 同时响应里如实上报（哪个文件坏了、为什么、哪条被保住了）。
    ///
    /// **「文件被删掉」必须照常消失**：被删的文件根本不在目录里 ⇒
    /// 解析层不会为它产生线索 ⇒ 它**不在** `keep_ids` ⇒ 照常进 stale 名单。
    /// ⇒ 「写坏」与「删掉」因此是**两条不同的路径**。
    ///
    /// # 保留清单必须可信
    ///
    /// 保活一个**错的** id = 复活一个不该在的能力（= 复活别人）。
    /// ⇒ 线索的推断规则与**局限**定义在 `neotrix-neobot::nt_capability_hub`
    /// （文件名 stem 推断 + 目录内「文件名↔id 一一对应」约定的自校验）；
    /// 拿不准时**不给线索** ⇒ 该 id 照常按「消失」处理（fail-closed）。
    ///
    /// # 报告口径
    ///
    /// - 本次**换上**的 id ⇒ [`ReloadOutcome::applied`]（跑的是新执行器）；
    /// - 本次**保留**的 id ⇒ [`ReloadOutcome::kept`]（跑的是**旧**执行器，
    ///   不进 `applied` / `superseded`）；
    /// - 本次**摘除**的 id ⇒ [`ReloadOutcome::removed`]。
    ///
    /// # 自动回滚（ADR §6.3）—— 本函数**自带**这一步
    ///
    /// 换上去之后**体检**：新执行器**自报不健康** ⇒ 立刻换回上一版
    /// ⇒ 记进 [`ReloadOutcome::auto_rolled_back`]。
    ///
    /// 为什么**入栈与体检都做在本函数里**（而不是留给调用方）：
    /// 顺序不变量是「**旧版本先入回滚栈，再体检**」——体检时才知道
    /// 「上一版」是谁。若入栈由调用方做，两步分居两处 ⇒ 顺序迟早会错
    /// （一错就变成「自动回滚换回了更老的版本」或「无版本可退」）。
    /// ⇒ 顺序由本函数一处保证，调用方拿到的 [`ReloadOutcome::superseded`]
    /// 只是**看**（谁被换下了），不是让它再压一遍。
    pub fn reload_plugin_entries_keeping(
        entries: Vec<PluginCapabilityEntry>,
        keep_ids: &[String],
    ) -> ReloadOutcome {
        let mut outcome = ReloadOutcome::default();
        let mut applied_ids: Vec<String> = Vec::with_capacity(entries.len());
        // ① 换 —— 新登记或原地替换；单条失败不中断整批。
        for entry in entries {
            let id = entry.descriptor.id.clone();
            match Self::replace(entry) {
                Ok(old) => {
                    applied_ids.push(id.clone());
                    outcome.applied.push(id.clone());
                    if let Some(old_exec) = old {
                        // 旧版本**先入回滚栈**（顺序不变量：入栈必须早于体检）。
                        if let Err(e) = crate::nt_rollback::push_version(&id, old_exec.clone()) {
                            outcome.failures.push(HubFailure {
                                id: id.clone(),
                                reason: format!("旧版本入回滚栈失败: {e}"),
                            });
                        }
                        outcome.superseded.push((id, old_exec));
                    }
                }
                Err(e) => outcome.failures.push(HubFailure {
                    id,
                    reason: format!("热替换失败: {e}"),
                }),
            }
        }
        // ② 保留清单 —— 只认 `plugin::` 命名空间（非插件 id 不受本函数影响）。
        //    去重但**保持调用方顺序**（报告要可 diff）。
        let mut keep_order: Vec<String> = Vec::new();
        let mut keep_set: std::collections::HashSet<String> = std::collections::HashSet::new();
        for id in keep_ids {
            if !is_plugin_id(id) {
                continue;
            }
            if keep_set.insert(id.clone()) {
                keep_order.push(id.clone());
            }
        }
        // ③ 脊柱当前 id 快照（取一次）：stale 判定与保留报告共用。
        let live: Vec<String> = match crate::spine::with_spine(|s| s.ids()) {
            Ok(ids) => ids,
            Err(e) => {
                outcome.failures.push(HubFailure {
                    id: "<spine>".to_owned(),
                    reason: format!("读取脊柱 id 失败: {e}"),
                });
                Vec::new()
            }
        };
        // ④ 摘 —— 只有这一步才让能力消失（新集合里已不存在、且未被要求保留的 plugin::）。
        let stale: Vec<String> = live
            .iter()
            .filter(|id| {
                is_plugin_id(id)
                    && !applied_ids.iter().any(|a| a == *id)
                    && !keep_set.contains(*id)
            })
            .cloned()
            .collect();
        for id in stale {
            match Self::unregister(&id, 0) {
                Ok(()) => {
                    // 能力被**彻底移除** ⇒ 清掉它的回滚栈历史（否则已删能力
                    // 会被回滚复活，且 id 表无上界 ⇒ 内存无界）。
                    crate::nt_rollback::forget(&id);
                    outcome.removed.push(id);
                }
                Err(e) => outcome.failures.push(HubFailure {
                    id,
                    reason: format!("摘除失败: {e}"),
                }),
            }
        }
        // ⑤ 保留报告 —— 只报「本次没换上、且此刻仍在脊柱里」的保留 id。
        //    保留 ≠ 换新：跑的还是旧执行器，故不进 `applied` / `superseded`。
        for id in keep_order {
            if applied_ids.iter().any(|a| a == &id) {
                // 本次已经换上新版本 ⇒ 它不是「保留」的那条。
                continue;
            }
            if live.iter().any(|l| l == &id) {
                outcome.kept.push(id);
            }
        }
        // ⑥ 换上去之后体检 ⇒ 不健康就换回上一版（ADR §6.3「回归指标越线自动 replace(old)」）。
        //    只针对**本次换上**的 id（`kept` 跑的还是旧版 ⇒ 不在本次回归里）。
        match crate::nt_rollback::auto_rollback_unhealthy(&applied_ids) {
            Ok(records) => outcome.auto_rolled_back = records,
            Err(e) => outcome.failures.push(HubFailure {
                id: "<spine>".to_owned(),
                reason: format!("自动回滚体检失败: {e}"),
            }),
        }
        outcome
    }

    /// 拔除单条能力（热插拔的「拔」）。`drain_ms = 0` 表示不等在途调用。
    ///
    /// 内层 `SpineError::NotFound` **必须**回传：写成
    ///    `with_spine(..)?; Ok(())` 会只处理外层锁投毒、把「id 不存在」
    ///    静默吞成成功 ⇒ 拔除调用方再也分不清「拔掉了」和「本来就没有」。
    ///    （本模块的 `拔除后立即不可派发` 用例就是为此而设。）
    pub fn unregister(id: &str, drain_ms: u64) -> Result<(), HubError> {
        crate::spine::with_spine(|s| s.unregister(id, drain_ms))
            .map_err(HubError::from)?
            .map(|_| ())
            .map_err(HubError::from)
    }

    /// 拔除**整个插件命名空间**（拔一个外部引擎的所有 op 能力）。
    ///
    /// 返回被拔掉的 id 列表。未登记任何插件时返回空列表而非报错 ——
    /// 「本来就没有」不是错误。
    pub fn unregister_namespace(drain_ms: u64) -> Result<Vec<String>, HubError> {
        let ids: Vec<String> = crate::spine::with_spine(|s| {
            s.ids().into_iter().filter(|id| is_plugin_id(id)).collect()
        })?;
        let mut removed = Vec::with_capacity(ids.len());
        for id in ids {
            // 单条拔除失败（如并发已被别人拔掉）不应让整批中断。
            if Self::unregister(&id, drain_ms).is_ok() {
                removed.push(id);
            }
        }
        Ok(removed)
    }

    /// 统一派发。`Ok(None)` = 本进程没有该能力的实现（**调用方须 fail-closed**）。
    pub fn invoke(
        id: &str,
        input: Value,
        session: &str,
    ) -> Result<Option<BoxFuture<'static, Result<Value, String>>>, HubError> {
        crate::spine::dispatch(id, input, session)
            .map_err(HubError::DispatchUnavailable)
    }

    /// 同 [`CapabilityHub::invoke`]，但把「未登记」升级为 `Err`。
    ///
    /// 供**必须**执行的调用方用：省掉每个调用点各写一遍 `ok_or`。
    pub fn invoke_required(
        id: &str,
        input: Value,
        session: &str,
    ) -> Result<BoxFuture<'static, Result<Value, String>>, HubError> {
        Self::invoke(id, input, session)?
            .ok_or_else(|| HubError::NotRegistered(id.to_owned()))
    }

    /// 脊柱上的全部能力描述（唯一真源口径）。
    pub fn descriptors() -> Result<Vec<CapabilityDescriptor>, HubError> {
        crate::spine::with_spine(|s| s.descriptors()).map_err(HubError::from)
    }

    /// 脊柱上真正调得动 + 可上架的 id（`executability` 派生口径）。
    pub fn dispatchable_ids() -> Result<Vec<String>, HubError> {
        crate::spine::with_spine(|s| s.dispatchable_ids()).map_err(HubError::from)
    }

    /// 脊柱上的能力总数。
    pub fn count() -> Result<usize, HubError> {
        crate::spine::with_spine(|s| s.len()).map_err(HubError::from)
    }

    pub fn contains(id: &str) -> Result<bool, HubError> {
        crate::spine::with_spine(|s| s.contains(id)).map_err(HubError::from)
    }

    /// 某 id **当前活着**的执行器的自述健康（**脊柱侧读数**）。
    ///
    /// # 谁在用
    ///
    /// 回滚巡检（[`crate::nt_rollback::sweep_unhealthy`]）用它取「活着的版本」
    /// 的判据；[`crate::nt_rollback::auto_rollback_unhealthy`] 取的是**刚换上**
    /// 那一版的同一读数（换上前后的差别只在**何时**取，不在**取什么**）。
    ///
    /// `Ok(None)` = 该 id 此刻**不在脊柱里**（已摘除 ⇒ 巡检不得复活它）。
    ///
    /// # 为什么放在枢纽而不是让调用方直接问脊柱
    ///
    /// 脊柱是唯一真源，但**读法**（拿执行器 → 问 `health()`）应当只有一处，
    /// 否则各处会各自解释「不在脊柱里」⇒ 一处说「跳过」、另一处说「复活」。
    pub fn health_of(id: &str) -> Result<Option<CapabilityHealth>, HubError> {
        crate::spine::with_spine(|s| s.health(id)).map_err(HubError::from)
    }
}

// ─── 测试 ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dispatch::test_guard;
    use crate::spine::{CapabilityDescriptor, SpineExecutor};

    /// 本模块所有用例都碰**全局脊柱** ⇒ 必须持这把守卫串行化。
    ///
    /// 教训（实测）：`unregister_namespace` 会拔掉脊柱上**全部** `plugin::`
    /// 条目。并行跑时它会把兄弟用例刚登记的能力连带清掉 ⇒ 表现为
    /// 「报告说登记成功，但 contains=false / invoke NotRegistered」，
    /// 看起来像 `discover` 有 bug，实际是测试间互相干扰。
    /// 仓内已有同款守卫（`dispatch::test_guard`），与 spine.rs 测试共用一把。
    fn guard() -> std::sync::MutexGuard<'static, ()> {
        test_guard()
    }

    /// 测试用 executor。**仅测试**：本 crate 运行时依赖保持为零（见
    /// `Cargo.toml` 的 dev-dependencies 注记 —— 手写 `block_on` 需要
    /// `RawWaker`，被 `#![forbid(unsafe_code)]` 正确拦下，故沿用 tokio）。
    fn block_on<T>(fut: BoxFuture<'static, T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("建测试 runtime")
            .block_on(fut)
    }

    /// 一个回显执行器：`cat` 式，把入参原样返回。
    struct EchoExec {
        desc: CapabilityDescriptor,
    }

    impl CapabilityExecutor for EchoExec {
        fn descriptor(&self) -> CapabilityDescriptor {
            self.desc.clone()
        }
        fn execute(&self, input: Value, _session: &str) -> BoxFuture<'static, Result<Value, String>> {
            Box::pin(async move { Ok(input) })
        }
    }

    fn echo_entry(id: &str) -> PluginCapabilityEntry {
        PluginCapabilityEntry::new(
            CapabilityDescriptor::new(format!("{PLUGIN_NAMESPACE}{id}"), format!("{id} 的测试插件")),
            Arc::new(EchoExec {
                desc: CapabilityDescriptor::new(format!("{PLUGIN_NAMESPACE}{id}"), format!("{id} 的测试插件")),
            }),
        )
    }

    /// 静态来源：给一批已构造好的条目。
    struct StaticSource {
        id: String,
        items: Vec<PluginCapabilityEntry>,
    }

    impl PluginCapabilitySource for StaticSource {
        fn entries(&self) -> Vec<PluginCapabilityEntry> {
            self.items.clone()
        }
        fn source_id(&self) -> String {
            self.id.clone()
        }
    }

    fn entry_for(name: &str) -> PluginCapabilityEntry {
        echo_entry(name)
    }

    fn unreg(id: &str) {
        let _ = CapabilityHub::unregister(id, 0);
    }

    fn pid(name: &str) -> String {
        format!("{PLUGIN_NAMESPACE}{name}")
    }

    // ── 基础回路 ────────────────────────────────────────────────────────

    #[test]
    fn 发现即登记() {
        let _g = guard();
        let src = StaticSource {
            id: "static:basic".to_owned(),
            items: vec![entry_for("t_hub_basic"), entry_for("t_hub_basic2")],
        };
        let r = CapabilityHub::discover(&src);
        assert_eq!(r.registered_count(), 2, "两条都应登记: {r:?}");
        assert!(r.is_clean(), "{r:?}");
        assert!(CapabilityHub::contains(&pid("t_hub_basic")).unwrap_or(false));
        unreg(&pid("t_hub_basic"));
        unreg(&pid("t_hub_basic2"));
    }

    #[test]
    fn 登记后可派发且返回执行结果() {
        let _g = guard();
        let id = pid("t_hub_dispatch");
        unreg(&id);
        let _ = CapabilityHub::register(echo_entry("t_hub_dispatch"));
        let fut = CapabilityHub::invoke_required(&id, serde_json::json!({"k": 7}), "s")
            .expect("已登记 ⇒ 应能取到 future");
        // 用一个极小的 block_on 跑同步 future（测试环境无 runtime）。
        let out = block_on(fut).expect("echo 应成功");
        assert_eq!(out["k"], 7, "入参应原样回来");
        unreg(&id);
    }

    // ── 变异证据 1：逐条隔离 ──────────────────────────────────────────

    /// 变异证据：把 `discover` 改成「首条失败即整体中断」⇒ 本用例**必须变红**。
    ///
    /// 判据：`failures` 里那一条**之后**的 good 能力必须仍然被登记。
    #[test]
    fn 单条失败不中断整批() {
        let _g = guard();
        // 预占 id ⇒ 制造一次 `AlreadyExists`。
        let dup = pid("t_hub_dup");
        unreg(&dup);
        let _ = CapabilityHub::register(echo_entry("t_hub_dup"));
        let good = pid("t_hub_after_dup");
        unreg(&good);

        let src = StaticSource {
            id: "static:isolation".to_owned(),
            items: vec![entry_for("t_hub_dup"), entry_for("t_hub_after_dup")],
        };
        let r = CapabilityHub::discover(&src);
        assert_eq!(r.failure_count(), 1, "重复 id 必须是 1 条失败: {r:?}");
        assert_eq!(r.registered_count(), 1, "失败后的那条仍须登记: {r:?}");
        assert_eq!(r.registered[0], good, "被登记的应是 good 那条: {r:?}");
        assert!(
            r.failures[0].reason.contains("static:isolation"),
            "失败须带来源名，便于定位: {:?}",
            r.failures[0]
        );
        unreg(&dup);
        unreg(&good);
    }

    // ── 变异证据 2：未登记 fail-closed ────────────────────────────────

    /// 变异证据：把 `invoke` 的 `Ok(None)` 退化成 `Ok(Some(空 JSON 成功))`
    /// ⇒ 本用例**必须变红**（`invoke` 断言 None + `invoke_required` 断言 Err）。
    #[test]
    fn 未登记能力不伪装成成功() {
        let _g = guard();
        let id = pid("t_hub_ghost");
        unreg(&id);
        // `invoke` 契约：未登记 ⇒ `Ok(None)`（**不是**空 JSON 成功）。
        assert!(
            matches!(CapabilityHub::invoke(&id, serde_json::json!({}), "s"), Ok(None)),
            "⛔ 未登记必须 Ok(None)；退化成空 JSON 会把『没实现』伪装成『执行成功』"
        );
        // `invoke_required` 契约：升级为 Err。
        assert!(
            matches!(
                CapabilityHub::invoke_required(&id, serde_json::json!({}), "s"),
                Err(HubError::NotRegistered(_))
            ),
            "invoke_required 必须把 None 升级为 NotRegistered"
        );
    }

    // ── 变异证据 3：拔除即失效 ────────────────────────────────────────

    /// 变异证据：让 `unregister` 变成空操作 ⇒ 本用例**必须变红**。
    #[test]
    fn 拔除后立即不可派发() {
        let _g = guard();
        let id = pid("t_hub_unreg");
        unreg(&id);
        let _ = CapabilityHub::register(echo_entry("t_hub_unreg"));
        assert!(matches!(CapabilityHub::invoke(&id, serde_json::json!({}), "s"), Ok(Some(_))));
        CapabilityHub::unregister(&id, 0).expect("拔除应成功");
        assert!(
            matches!(CapabilityHub::invoke(&id, serde_json::json!({}), "s"), Ok(None)),
            "⛔ 拔除后必须 Ok(None)"
        );
        assert!(matches!(
            CapabilityHub::unregister(&id, 0),
            Err(HubError::NotFound(_))
        ));
    }

    // ── 变异证据 4：命名空间拔除只碰插件 ──────────────────────────────

    /// 变异证据：让 `unregister_namespace` 连非插件能力一起拔
    /// ⇒ 本用例**必须变红**（原生能力必须在事后仍存在）。
    #[test]
    fn 命名空间拔除不误伤原生能力() {
        let _g = guard();
        let native = "t_hub_native_keepme";
        unreg(native);
        let native_entry = PluginCapabilityEntry::new(
            CapabilityDescriptor::new(native, "原生能力"),
            Arc::new(SpineExecutor::new(
                CapabilityDescriptor::new(native, "原生能力"),
                |_id, input, _s| Box::pin(async move { Ok(input) }),
            )),
        );
        let _ = CapabilityHub::register(native_entry);

        let p1 = pid("t_hub_ns1");
        let p2 = pid("t_hub_ns2");
        unreg(&p1);
        unreg(&p2);
        let _ = CapabilityHub::register(echo_entry("t_hub_ns1"));
        let _ = CapabilityHub::register(echo_entry("t_hub_ns2"));

        let removed = CapabilityHub::unregister_namespace(0).expect("应成功");
        assert!(removed.contains(&p1) && removed.contains(&p2), "{removed:?}");
        assert!(
            !removed.iter().any(|id| id == native),
            "⛔ 命名空间拔除绝不能碰非 plugin:: 能力"
        );
        assert!(
            CapabilityHub::contains(native).unwrap_or(false),
            "⛔ 原生能力必须幸存"
        );
        unreg(native);
    }

    // ── 真源一致性 ──────────────────────────────────────────────────────

    #[test]
    fn 描述清单来自脊柱而非hub自存() {
        let _g = guard();
        let id = pid("t_hub_desc");
        unreg(&id);
        let _ = CapabilityHub::register(echo_entry("t_hub_desc"));
        let before = CapabilityHub::count().unwrap_or(0);
        // 直接往脊柱塞一条（绕过 Hub）⇒ Hub 的读数必须跟着变。
        let other = "t_hub_desc_direct";
        unreg(other);
        crate::spine::with_spine(|s| s.register(Arc::new(EchoExec {
            desc: CapabilityDescriptor::new(other, "直插脊柱"),
        })))
        .expect("锁")
        .expect("直插脊柱应成功");
        assert_eq!(
            CapabilityHub::count().unwrap_or(0),
            before + 1,
            "⛔ Hub 不自存状态：脊柱一变，读数必须跟着变"
        );
        assert!(CapabilityHub::descriptors()
            .unwrap_or_default()
            .iter()
            .any(|d| d.id == other));
        unreg(&id);
        unreg(other);
    }

    // ── 事务化热替换（先换后摘）────────────────────────────────────────

    /// 带版本标记的回显条目（描述里带版本 ⇒ 可观测「当前活着的是哪一版」）。
    fn echo_entry_v(id: &str, version: &str) -> PluginCapabilityEntry {
        let desc = CapabilityDescriptor::new(format!("{PLUGIN_NAMESPACE}{id}"), format!("{id}@{version}"));
        PluginCapabilityEntry::new(
            desc.clone(),
            Arc::new(EchoExec { desc }),
        )
    }

    /// **可自述健康**的执行器 —— 自动回滚的判据是「自述健康」⇒ 测试必须能自述。
    struct HealthExec {
        desc: CapabilityDescriptor,
        health: crate::spine::CapabilityHealth,
    }

    impl CapabilityExecutor for HealthExec {
        fn descriptor(&self) -> CapabilityDescriptor {
            self.desc.clone()
        }
        fn execute(&self, input: Value, _session: &str) -> BoxFuture<'static, Result<Value, String>> {
            Box::pin(async move { Ok(input) })
        }
        fn health(&self) -> crate::spine::CapabilityHealth {
            self.health.clone()
        }
    }

    /// 带版本标记 + 可自述健康的条目。
    fn entry_v_health(
        id: &str,
        version: &str,
        health: crate::spine::CapabilityHealth,
    ) -> PluginCapabilityEntry {
        let desc = CapabilityDescriptor::new(format!("{PLUGIN_NAMESPACE}{id}"), format!("{id}@{version}"));
        PluginCapabilityEntry::new(
            desc.clone(),
            Arc::new(HealthExec { desc, health }),
        )
    }

    /// 当前活着的版本标记（读脊柱描述 —— 真源口径）。
    fn live_version(id: &str) -> Option<String> {
        crate::spine::global_spine()
            .lock()
            .ok()
            .and_then(|g| g.descriptor(id))
            .map(|d| d.description)
    }

    /// **可翻面的执行器** —— 巡检的判据是「**持续**采样」⇒ 测试必须能让
    /// 执行器在**换上之后**才变坏（固定健康的执行器根本测不出这个缺口）。
    struct FlipExec {
        desc: CapabilityDescriptor,
        health: std::sync::Arc<std::sync::Mutex<crate::spine::CapabilityHealth>>,
    }

    impl CapabilityExecutor for FlipExec {
        fn descriptor(&self) -> CapabilityDescriptor {
            self.desc.clone()
        }
        fn execute(&self, input: Value, _session: &str) -> BoxFuture<'static, Result<Value, String>> {
            Box::pin(async move { Ok(input) })
        }
        fn health(&self) -> crate::spine::CapabilityHealth {
            self.health
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|e| e.into_inner().clone())
        }
    }

    /// 可翻面的条目（返回：条目 + 健康开关）。
    fn entry_flip(
        id: &str,
        version: &str,
        health: crate::spine::CapabilityHealth,
    ) -> (
        PluginCapabilityEntry,
        std::sync::Arc<std::sync::Mutex<crate::spine::CapabilityHealth>>,
    ) {
        let desc = CapabilityDescriptor::new(format!("{PLUGIN_NAMESPACE}{id}"), format!("{id}@{version}"));
        let cell = std::sync::Arc::new(std::sync::Mutex::new(health));
        let entry = PluginCapabilityEntry::new(
            desc.clone(),
            Arc::new(FlipExec {
                desc,
                health: std::sync::Arc::clone(&cell),
            }),
        );
        (entry, cell)
    }

    #[test]
    fn 热替换_未变能力全程有执行器_不产生空窗() {
        let _g = guard();
        let a = pid("t_hub_tx_a");
        let b = pid("t_hub_tx_b");
        unreg(&a);
        unreg(&b);
        let _ = CapabilityHub::replace(echo_entry_v("t_hub_tx_a", "v1"));
        let _ = CapabilityHub::replace(echo_entry_v("t_hub_tx_b", "v1"));
        assert_eq!(live_version(&a).as_deref(), Some("t_hub_tx_a@v1"));

        // 热替换：新集合里 a 升到 v2，b 不见了。
        let outcome = CapabilityHub::reload_plugin_entries(vec![echo_entry_v("t_hub_tx_a", "v2")]);
        assert!(outcome.failures.is_empty(), "{outcome:?}");
        assert_eq!(outcome.applied, vec![a.clone()], "a 应被换上");
        assert_eq!(
            outcome.removed,
            vec![b.clone()],
            "只有消失的 b 才该被摘"
        );
        assert!(
            !outcome.removed.contains(&a),
            "⛔ 清单没变的 a 绝不能进 removed（旧语义会先摘后登 ⇒ 空窗）"
        );
        assert_eq!(
            live_version(&a).as_deref(),
            Some("t_hub_tx_a@v2"),
            "换完应是新版本"
        );
        assert_eq!(
            outcome.superseded.len(),
            1,
            "被换下的旧执行器要交出去（回滚的原材料）: {outcome:?}"
        );
        assert_eq!(outcome.superseded.first().map(|(id, _)| id.as_str()), Some(a.as_str()));
        assert!(
            !CapabilityHub::contains(&b).unwrap_or(false),
            "⛔ 消失的能力必须真的消失"
        );
        unreg(&a);
    }

    #[test]
    fn 热替换_不误伤非插件能力() {
        let _g = guard();
        let native = "t_hub_tx_native";
        unreg(native);
        let _ = CapabilityHub::register(PluginCapabilityEntry::new(
            CapabilityDescriptor::new(native, "原生能力"),
            Arc::new(EchoExec {
                desc: CapabilityDescriptor::new(native, "原生能力"),
            }),
        ));
        let p = pid("t_hub_tx_plugin");
        unreg(&p);
        let _ = CapabilityHub::replace(echo_entry_v("t_hub_tx_plugin", "v1"));

        let outcome = CapabilityHub::reload_plugin_entries(vec![echo_entry_v("t_hub_tx_plugin", "v2")]);
        assert!(outcome.removed.is_empty(), "{outcome:?}");
        assert!(
            CapabilityHub::contains(native).unwrap_or(false),
            "⛔ 热替换绝不能摘非 plugin:: 能力"
        );
        unreg(native);
        unreg(&p);
    }

    /// 无保留清单时：解析层跳过坏清单 ⇒ 新集合里没有它 ⇒ 它被当成「消失」而摘掉。
    /// 但**同层其他**能力必须毫发无损。
    ///
    /// 本用例固定的是「**没有**保留清单」时的行为（默认 fail-closed：
    /// 没人明确说「保活」⇒ 不保活）。「写坏 ⇒ 保活」由
    /// [`热替换_保留清单里的id不被摘除且仍可派发`] 固定。
    #[test]
    fn 热替换_清单写坏不会打趴整层() {
        let _g = guard();
        let p = pid("t_hub_tx_broken");
        unreg(&p);
        let _ = CapabilityHub::replace(echo_entry_v("t_hub_tx_broken", "v1"));
        // 解析层跳过坏清单 ⇒ 新集合里没有它 ⇒ 它被当成「消失」而摘掉。
        // 但**同层其他**能力必须毫发无损。
        let q = pid("t_hub_tx_ok");
        unreg(&q);
        let _ = CapabilityHub::replace(echo_entry_v("t_hub_tx_ok", "v1"));
        let outcome = CapabilityHub::reload_plugin_entries(vec![echo_entry_v("t_hub_tx_ok", "v2")]);
        assert!(outcome.removed.contains(&p), "坏掉的那条应被摘: {outcome:?}");
        assert_eq!(
            live_version(&q).as_deref(),
            Some("t_hub_tx_ok@v2"),
            "⛔ 一条坏清单不许连累同层其他能力"
        );
        unreg(&p);
        unreg(&q);
    }

    /// **保留清单**里的 id：不被摘除、**仍可派发**，且跑的还是**旧**版本。
    ///
    /// 这是「清单写坏 ≠ 能力被删」的落点：解析层跳过坏文件 ⇒ 该 id 不在
    /// 新集合里 ⇒ 若不显式保留，它会被当成「已删除」而摘掉。
    #[test]
    fn 热替换_保留清单里的id不被摘除且仍可派发() {
        let _g = guard();
        let p = pid("t_hub_keep_a");
        unreg(&p);
        let _ = CapabilityHub::replace(echo_entry_v("t_hub_keep_a", "v1"));
        assert_eq!(live_version(&p).as_deref(), Some("t_hub_keep_a@v1"));

        // 本次清单里没有它（解析层跳过了写坏的文件）⇒ 只有「保留清单」能救它。
        let outcome = CapabilityHub::reload_plugin_entries_keeping(vec![], &[p.clone()]);
        assert!(outcome.failures.is_empty(), "{outcome:?}");
        assert!(
            outcome.removed.is_empty(),
            "⛔ 保留清单里的 id 绝不能被摘: {outcome:?}"
        );
        assert_eq!(
            outcome.kept,
            vec![p.clone()],
            "⛔ 必须如实报告「本次保留」: {outcome:?}"
        );
        assert!(
            !outcome.applied.contains(&p),
            "⛔ 保留 ≠ 换新：它不在 applied 里: {outcome:?}"
        );
        assert!(
            !outcome.superseded.iter().any(|(id, _)| id == &p),
            "⛔ 保留的 id 没有新版本 ⇒ 不该有 superseded: {outcome:?}"
        );
        assert!(
            CapabilityHub::contains(&p).unwrap_or(false),
            "⛔ 保留的能力必须仍在脊柱里"
        );
        assert_eq!(
            live_version(&p).as_deref(),
            Some("t_hub_keep_a@v1"),
            "⛔ 保留 ⇒ 跑的还是**旧**版本（不是新版本）"
        );
        // 仍可派发（不是「标记还在」）。
        let fut = CapabilityHub::invoke_required(&p, serde_json::json!({"k": 1}), "s")
            .expect("保留的能力必须仍能派发");
        let out = block_on(fut).expect("echo 应成功");
        assert_eq!(out["k"], 1);
        unreg(&p);
    }

    /// **不在**保留清单的 id 照常被摘（保留不是「全都留下」）。
    #[test]
    fn 热替换_不在保留清单的id照常被摘() {
        let _g = guard();
        let keep = pid("t_hub_keep_b");
        let gone = pid("t_hub_keep_c");
        unreg(&keep);
        unreg(&gone);
        let _ = CapabilityHub::replace(echo_entry_v("t_hub_keep_b", "v1"));
        let _ = CapabilityHub::replace(echo_entry_v("t_hub_keep_c", "v1"));

        let outcome = CapabilityHub::reload_plugin_entries_keeping(vec![], &[keep.clone()]);
        assert_eq!(outcome.kept, vec![keep.clone()], "{outcome:?}");
        assert_eq!(
            outcome.removed,
            vec![gone.clone()],
            "⛔ 没被点名保留的 id 必须照常被摘: {outcome:?}"
        );
        assert!(
            CapabilityHub::contains(&keep).unwrap_or(false),
            "⛔ 被保留的必须还在"
        );
        assert!(
            !CapabilityHub::contains(&gone).unwrap_or(false),
            "⛔ 没被保留的必须消失"
        );
        unreg(&keep);
    }

    /// 保留清单里的 id **本次换上了**（同名文件被修好）⇒ 它算「换上」，
    /// **不算**「保留」（保活的是旧版，而这里跑的是新版 ⇒ 报错就是撒谎）。
    #[test]
    fn 热替换_本次换上来的id不算保留() {
        let _g = guard();
        let p = pid("t_hub_keep_d");
        unreg(&p);
        let _ = CapabilityHub::replace(echo_entry_v("t_hub_keep_d", "v1"));
        let outcome =
            CapabilityHub::reload_plugin_entries_keeping(vec![echo_entry_v("t_hub_keep_d", "v2")], &[p.clone()]);
        assert_eq!(outcome.applied, vec![p.clone()], "{outcome:?}");
        assert!(
            outcome.kept.is_empty(),
            "⛔ 换上的不得再被报成「保留」（那是谎报版本）: {outcome:?}"
        );
        assert_eq!(live_version(&p).as_deref(), Some("t_hub_keep_d@v2"));
        unreg(&p);
    }

    #[test]
    fn 命名空间判定() {
        let _g = guard();
        assert!(is_plugin_id(&pid("x")));
        assert!(!is_plugin_id("foreign_trade_full_cycle"));
        assert!(!is_plugin_id("pluginx::y"));
    }

    // ── 自动回滚（ADR §6.3「回归指标越线自动 replace(old)」）─────────────

    /// **热替换自带体检**：新执行器自报不健康 ⇒ 换回上一版（活着的必须是旧版）。
    ///
    /// 变异证据：把 `reload_plugin_entries_keeping` 里的体检那一步删掉
    /// ⇒ 本用例**必须变红**（活着的会停在 "@v2"，且 `auto_rolled_back` 为空）。
    #[test]
    fn 热替换_换上后自报不健康则自动换回旧版() {
        let _g = guard();
        let p = pid("t_hub_auto_rb");
        unreg(&p);
        let _ = CapabilityHub::replace(echo_entry_v("t_hub_auto_rb", "v1"));
        assert_eq!(live_version(&p).as_deref(), Some("t_hub_auto_rb@v1"));

        let outcome = CapabilityHub::reload_plugin_entries(vec![entry_v_health(
            "t_hub_auto_rb",
            "v2",
            crate::spine::CapabilityHealth::Unhealthy("探不到二进制".to_owned()),
        )]);
        assert!(outcome.failures.is_empty(), "{outcome:?}");
        assert_eq!(outcome.applied, vec![p.clone()], "{outcome:?}");
        assert_eq!(
            outcome.auto_rolled_back.len(),
            1,
            "⛔ 不健康的新版本必须被自动回滚: {outcome:?}"
        );
        assert_eq!(outcome.auto_rolled_back[0].id, p, "{outcome:?}");
        assert!(
            outcome.auto_rolled_back[0].rolled_back,
            "{outcome:?}"
        );
        assert_eq!(
            live_version(&p).as_deref(),
            Some("t_hub_auto_rb@v1"),
            "⛔ 自动回滚后活着的必须是**旧版**"
        );
        unreg(&p);
        crate::nt_rollback::forget(&p);
    }

    /// **健康 ⇒ 不自动回滚**（活着的仍是新版），且旧版仍留在栈顶 ⇒ 仍可手动回滚。
    #[test]
    fn 热替换_健康的能力不被自动回滚且旧版仍可手动回滚() {
        let _g = guard();
        let p = pid("t_hub_auto_ok");
        unreg(&p);
        let _ = CapabilityHub::replace(echo_entry_v("t_hub_auto_ok", "v1"));

        let outcome = CapabilityHub::reload_plugin_entries(vec![entry_v_health(
            "t_hub_auto_ok",
            "v2",
            crate::spine::CapabilityHealth::Healthy,
        )]);
        assert!(
            outcome.auto_rolled_back.is_empty(),
            "⛔ 健康的新版本绝不能被自动回滚: {outcome:?}"
        );
        assert_eq!(
            live_version(&p).as_deref(),
            Some("t_hub_auto_ok@v2"),
            "健康 ⇒ 不动（仍是新版本）"
        );
        // 旧版仍在回滚栈顶 ⇒ 手动回滚仍可用（自动与手动不冲突）。
        assert!(
            crate::nt_rollback::rollback(&p).expect("手动回滚"),
            "旧版应仍可手动回滚"
        );
        assert_eq!(
            live_version(&p).as_deref(),
            Some("t_hub_auto_ok@v1"),
            "手动回滚 ⇒ 回到旧版"
        );
        unreg(&p);
        crate::nt_rollback::forget(&p);
    }

    /// **热替换 + 巡检**：换上时健康、**之后**才坏的版本 ⇒ 巡检换回上一版。
    ///
    /// 这条把「枢纽的热替换」与「回滚巡检」**接起来**：
    /// 热替换把旧版压栈（⇒ 有上一版可退），换上那一刻体检通过（健康），
    /// 之后执行器变坏 ⇒ 巡检把它换回。
    ///
    /// 变异证据：把 [`crate::nt_rollback::sweep_unhealthy`] 里的换回那一步去掉
    /// ⇒ 本用例**必须变红**（活着的会停在 "@v2"）。
    #[test]
    fn 热替换_换上之后才坏的版本被巡检换回() {
        let _g = guard();
        let p = pid("t_hub_sweep");
        unreg(&p);
        crate::nt_rollback::forget(&p);

        // v1 登记。
        let (v1, _c1) = entry_flip(
            "t_hub_sweep",
            "v1",
            crate::spine::CapabilityHealth::Healthy,
        );
        let _ = CapabilityHub::replace(v1);

        // 热替换到 v2（**此刻健康** ⇒ 换上那一刻的体检不会回滚）。
        let (v2, v2_cell) = entry_flip(
            "t_hub_sweep",
            "v2",
            crate::spine::CapabilityHealth::Healthy,
        );
        let outcome = CapabilityHub::reload_plugin_entries(vec![v2]);
        assert!(outcome.failures.is_empty(), "{outcome:?}");
        assert_eq!(outcome.applied, vec![p.clone()], "{outcome:?}");
        assert!(
            outcome.auto_rolled_back.is_empty(),
            "换上时健康 ⇒ 体检不该回滚: {outcome:?}"
        );
        assert_eq!(live_version(&p).as_deref(), Some("t_hub_sweep@v2"));
        assert_eq!(outcome.superseded.len(), 1, "旧版应入回滚栈: {outcome:?}");

        // v2 **之后**坏掉（模拟二进制被删/被摘执行位）。
        {
            let mut guard = v2_cell.lock().expect("健康开关锁");
            *guard = crate::spine::CapabilityHealth::Unhealthy("二进制已消失".to_owned());
        }

        // 巡检：确认窗口 = 2 ⇒ 第 1 轮不换、第 2 轮换回。
        let first = crate::nt_rollback::sweep_unhealthy(crate::nt_rollback::SweepPolicy::default())
            .expect("巡检");
        assert!(!first.rolled_back.contains(&p), "{first:?}");
        assert_eq!(live_version(&p).as_deref(), Some("t_hub_sweep@v2"));
        let second = crate::nt_rollback::sweep_unhealthy(crate::nt_rollback::SweepPolicy::default())
            .expect("巡检");
        assert!(
            second.rolled_back.contains(&p),
            "⛔ 换上之后才坏的版本必须被巡检换回: {second:?}"
        );
        assert_eq!(
            live_version(&p).as_deref(),
            Some("t_hub_sweep@v1"),
            "⛔ 换回后活着的必须是旧版"
        );

        unreg(&p);
        crate::nt_rollback::forget(&p);
    }

    #[test]
    fn 空来源报告干净() {
        let _g = guard();
        let src = StaticSource {
            id: "static:empty".to_owned(),
            items: Vec::new(),
        };
        let r = CapabilityHub::discover(&src);
        assert!(r.is_clean());
        assert_eq!(r.registered_count(), 0);
    }
}