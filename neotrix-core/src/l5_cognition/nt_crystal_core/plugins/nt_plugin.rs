//! 晶体热插拔能力端口 — 统一契约 + 进程级注册表。
//!
//! ## 为什么需要它
//! 此前"插件"是没有机制的词：30 个插件形模块只有"被顶层 `pub use` 导出"
//! 这一种存在形态 —— 导出 ≠ 可插拔（"导出 ≠ 调用"已错过 4 次）。
//! 本端口给出最小可插拔语义：**声明（trait）→ 登记（registry）→
//! 上报（serve `/v1/capabilities` 如实读注册表）**，三段缺一即不算接通。
//!
//! ## 与既有能力网的关系（不重复建设）
//! - `nt-core-capability-tree`（spine/market/dispatch）是**跨进程/跨 crate
//!   的能力执行网**（trade 能力走它）。
//! - 本注册表是**晶体进程内的插件存在位**：回答"本进程插了哪些晶体插件"，
//!   不承载执行（执行仍走各插件自己的 API / spine）。
//!   两者是"名录"与"电网"的关系，不是两套电网。
//!
//! ## fail-closed
//! 锁中毒时：`register` 返回 `Err`（拒绝带病登记），查询侧返回空/OFF，
//! 并记 `log::warn!`。与 serve bin 读 spine 的处理同构。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// 晶体插件统一契约。
///
/// 实现要求：只描述**本插件真实拥有**的能力（`capabilities` 的每一项
/// 必须对应一个可调用的 `pub` API），不得写"计划中"的能力 ——
/// 上报端会原样呈现，虚标即污染 `/v1/capabilities`。
pub trait CrystalPlugin: Send + Sync {
    /// 全局唯一 id（`snake_case`，如 `"nt_hf_bridge"`）。
    fn plugin_id(&self) -> &'static str;
    /// 插件版本（自由格式，建议 semver）。
    fn plugin_version(&self) -> &'static str;
    /// 目的分组（防细碎化：按类型目的熔炼的上报维）。
    ///
    /// 六组闭集（`register_all` 注释登记新增组，防随意增组又碎化）：
    /// `memory`（记忆6） / `reasoning`（推理决策9） / `training`（训练4） /
    /// `perception`（感知世界5） / `observability`（可观测3） / `integration`（集成桥3）。
    /// 缺省 = 自身 id（单例组，向后兼容：老 impl 不改也可用）。
    fn plugin_group(&self) -> &'static str {
        self.plugin_id()
    }
    /// 统治大类型（金字塔顶：任务执行时自上而下治理，反平铺）。
    ///
    /// 三 apex 闭集（从 group **派生**，不手写——杜绝 apex/group 错位类）：
    /// `perception` 感知（perception+integration 共8） / `cognition` 认知
    /// （reasoning+memory 共15） / `evolution` 进化（training+observability 共7）。
    /// 未知组回落自身 id（与 group 缺省同构）。
    fn plugin_apex(&self) -> &'static str {
        apex_of_group(self.plugin_group())
    }
/// 组合配方：本插件能力依赖的他插件 id 列表（元素周期表化合物键）。
    ///
    /// 缺省空 = **原子叶子**（实现不调用他插件能力）。
    /// 非空 = **复合专业能力**（所列 id 必须已登记，否则闭包校验判红；
    /// 环依赖判红——金字塔只允许自上而下组合）。
    /// 配方证据：跨插件 `use` 实测（2026-10-13 全枚举），非编造。
    fn composes_from(&self) -> Vec<&'static str> {
        Vec::new()
    }
    /// 结构化来源引用（P1-5 陷阱 02「传话筒效应」）：本插件产出所依据的
    /// 凭证 id（Doc ID / Chunk Ref / 文件:行）。
    ///
    /// 缺省空 = 未声明来源（`grounding_gaps()` 会报，advisory）。
    /// 非空 = 可被最终节点做逆向溯源（grounding check）。
    /// 禁纯文本转述：只接受可定位的稳定 id，URL/路径不算（会漂）。
    fn source_refs(&self) -> Vec<&'static str> {
        Vec::new()
    }
    /// 真实能力 id 列表（每项必须有对应可调用 API）。
    fn capabilities(&self) -> Vec<&'static str>;
    /// 投机安全（P2-12 低延迟 02）：本插件是否可安全投机执行。
    ///
    /// `true` = 只读/无副作用，可提前触发 + 写时复制沙盒隔离。
    /// `false`（缺省）= 有副作用（写文件/发请求/改状态），禁止投机。
    fn speculation_safe(&self) -> bool {
        false
    }
    /// 工具作用域（P2-13 低延迟 04）：本插件需要注入的 toolset 子集标签。
    ///
    /// 缺省空 = 注入全量 Toolset（易稀释关键指令）。
    /// 非空 = 按职责裁切，只注入相关工具参数 Schema。
    fn tool_scope(&self) -> Vec<&'static str> {
        Vec::new()
    }
    /// 输出契约（P2-10 陷阱 03）：本插件承诺的输出 Payload schema id。
    ///
    /// 缺省空 = 无契约（易状态膨胀 + 契约通信被绕过）。
    /// 非空 = 强制结构化输出，中间过程留本地、主干只传紧凑 Payload。
    fn payload_contract(&self) -> &'static str {
        ""
    }
    /// 扇出安全（P2-11 陷阱 04）：本插件是否可与其他插件并行执行。
    ///
    /// `true` = 无数据依赖/无共享状态，可 fan-out 并行。
    /// `false`（缺省）= 有依赖或共享状态，必须串行。
    fn fan_out_safe(&self) -> bool {
        false
    }
    /// 调用配额（T1 pentagi 监督「Tool Call Limits」）：本插件单 flow 允许的
    /// 工具调用次数上限。缺省 100（general 档）；有状态/重操作插件应覆写为
    /// 小值（如 20 = limited 档）。0 = 禁止调用（fail-closed 到极致）。
    ///
    /// 配额是**预算**不是权限：`fan_out_safe` 管"能不能并行"，本方法管
    /// "能调多少次" —— pentagi 实测小模型无配额会无限循环卡死单点。
    fn tool_quota(&self) -> u32 {
        100
    }
    /// 一行人类可读摘要（上报与日志用）。
    fn summary(&self) -> String {
        format!(
            "{} v{} [{}]",
            self.plugin_id(),
            self.plugin_version(),
            self.capabilities().join(", ")
        )
    }
}

/// 组→大类型唯一映射表（金字塔统治链单源；新增组必须在此登记 apex，否则回落单例）。
/// 返回借用输入的引用（传 `'static` 即得 `'static`，零分配）。
pub fn apex_of_group(group: &str) -> &str {
    match group {
        "perception" | "integration" => "perception",
        "reasoning" | "memory" => "cognition",
        "training" | "observability" => "evolution",
        _ => group,
    }
}

/// 注册表中的一条记录（登记时从 trait 快照，之后与实现解耦）。
#[derive(Debug, Clone)]
pub struct PluginRecord {
    /// 插件 id。
    pub id: String,
    /// 插件版本。
    pub version: String,
    /// 目的分组快照（上报聚合维）。
    pub group: String,
    /// 统治大类型快照（金字塔顶聚合维）。
    pub apex: String,
    /// 组合配方快照（原料插件 id 列表；空 = 原子叶子）。
    pub composes_from: Vec<String>,
    /// 结构化来源引用快照（P1-5 陷阱 02：中间传递用可定位凭证，非纯文本转述）。
    /// 缺省空 = 未声明来源，`grounding_gaps()` 会报（advisory）。
    pub source_refs: Vec<String>,
    /// 投机安全快照（P2-12）：true = 只读可投机；false（缺省）= 有副作用禁投机。
    pub speculation_safe: bool,
    /// 工具作用域快照（P2-13）：空 = 全量注入；非空 = 按职责裁切 Toolset。
    pub tool_scope: Vec<String>,
    /// 输出契约快照（P2-10）：空 = 无契约；非空 = 强制结构化输出。
    pub payload_contract: String,
    /// 扇出安全快照（P2-11）：true = 无依赖可并行；false（缺省）= 必须串行。
    pub fan_out_safe: bool,
    /// 调用配额快照（T1）：单 flow 工具调用上限；缺省 100（general 档）。
    pub tool_quota: u32,
    /// 登记时快照的能力列表。
    pub capabilities: Vec<String>,
    /// 登记时快照的摘要。
    pub summary: String,
}

/// 插件注册表：id → 记录（重复 id 拒绝，后登记者不覆盖先登记者）。
/// 另带配额台账 `quota_left`：id → 本 flow 剩余可调用次数（登记时 =
/// `tool_quota()` 快照，`consume_quota` 递减，`reset_quota` 恢复）。
#[derive(Debug, Default)]
pub struct PluginRegistry {
    order: Vec<String>,
    map: HashMap<String, PluginRecord>,
    quota_left: HashMap<String, u32>,
}

/// 配额压力三态（T1 ≈ pentagi Reflector 的"逼近引导"）：调用方据此决定
/// 继续 / 引导优雅收尾 / 停。未登记视为 `Exhausted`（fail-closed）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaPressure {
    /// 剩余 > 20%，正常继续。
    Normal,
    /// 剩余 ≤ 20%（>0）：调用方应引导优雅收尾，载荷为剩余次数。
    Low(u32),
    /// 已耗尽或未登记：禁止再调。
    Exhausted,
}

impl PluginRegistry {
    /// 空注册表。
    pub fn new() -> Self {
        Self {
            order: Vec::new(),
            map: HashMap::new(),
            quota_left: HashMap::new(),
        }
    }

    /// 登记一个插件。`id` 已存在 ⇒ 返回 `Err`，原记录**保留**
    /// （先到先得，静默覆盖等于让后加载的插件顶掉先加载的，热插拔下不可追溯）。
    ///
    /// 实现 = 快照成 [`PluginRecord`] 后走 [`PluginRegistry::register_meta`]
    /// ⇒ trait 只是**构造记录的一条路径**，不是登记的唯一入口。
    pub fn register(&mut self, plugin: &dyn CrystalPlugin) -> Result<(), String> {
        let quota = plugin.tool_quota();
        let record = PluginRecord {
            id: plugin.plugin_id().to_string(),
            version: plugin.plugin_version().to_string(),
            group: plugin.plugin_group().to_string(),
            apex: plugin.plugin_apex().to_string(),
            composes_from: plugin
                .composes_from()
                .iter()
                .map(|s| s.to_string())
                .collect(),
            source_refs: plugin
                .source_refs()
                .iter()
                .map(|s| s.to_string())
                .collect(),
            speculation_safe: plugin.speculation_safe(),
            tool_scope: plugin
                .tool_scope()
                .iter()
                .map(|s| s.to_string())
                .collect(),
            payload_contract: plugin.payload_contract().to_string(),
            fan_out_safe: plugin.fan_out_safe(),
            tool_quota: quota,
            capabilities: plugin
                .capabilities()
                .iter()
                .map(|s| s.to_string())
                .collect(),
            summary: plugin.summary(),
        };
        self.register_meta(record)
    }

    /// 登记一条**已快照**的记录 —— manifest / 桥接插件不必实现 [`CrystalPlugin`]。
    ///
    /// 为什么需要它（B1，2026-10-20 晶体热插拔 P0）：trait 的 `plugin_id()` /
    /// `plugin_version()` 返回 `&'static str` ⇒ manifest 里读来的 `String`
    /// 无法零泄漏地实现该 trait（要么 `Box::leak` 无界泄漏，要么改签名牵动
    /// 71 个实现）。⇒ 把「快照记录」独立成登记原语，与 trait 注册同语义：
    /// id 空 ⇒ `Err`；id 重复 ⇒ `Err` 且原记录保留（先到先得）。
    pub fn register_meta(&mut self, record: PluginRecord) -> Result<(), String> {
        if record.id.trim().is_empty() {
            return Err("crystal plugin record id is empty".to_owned());
        }
        if self.map.contains_key(&record.id) {
            return Err(format!("crystal plugin '{}' already registered", record.id));
        }
        self.order.push(record.id.clone());
        self.quota_left.insert(record.id.clone(), record.tool_quota);
        self.map.insert(record.id.clone(), record);
        Ok(())
    }

    /// 把 `prefix` 命名空间下的记录**整体替换**为 `records`（热重载用）。
    ///
    /// 摘除无条件：即使新记录全失败，旧记录也不残留 ⇒ 不存在「旧新混装」态。
    /// 返回失败表（`"<id>: <原因>"`；空 = 全成功），由调用方上报，不静默。
    pub fn replace_by_prefix(&mut self, prefix: &str, records: Vec<PluginRecord>) -> Vec<String> {
        let removed: Vec<String> = self
            .order
            .iter()
            .filter(|id| id.starts_with(prefix))
            .cloned()
            .collect();
        for id in &removed {
            self.map.remove(id);
            self.quota_left.remove(id);
        }
        self.order.retain(|id| !id.starts_with(prefix));
        let mut failures = Vec::new();
        for record in records {
            let id = record.id.clone();
            if let Err(e) = self.register_meta(record) {
                failures.push(format!("{id}: {e}"));
            }
        }
        failures
    }

    /// 按登记顺序列出全部 id。
    pub fn ids(&self) -> Vec<String> {
        self.order.clone()
    }

    /// 按首次出现顺序列出全部目的分组。
    pub fn groups(&self) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for id in &self.order {
            if let Some(rec) = self.map.get(id) {
                if seen.insert(rec.group.clone()) {
                    out.push(rec.group.clone());
                }
            }
        }
        out
    }

    /// 某分组的 id 列表（按登记顺序；未知组 ⇒ 空列表，不是报错）。
    pub fn ids_by_group(&self, group: &str) -> Vec<String> {
        self.order
            .iter()
            .filter(|id| self.map.get(*id).is_some_and(|r| r.group == group))
            .cloned()
            .collect()
    }

    /// 按首次出现顺序列出全部统治大类型。
    pub fn apexes(&self) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for id in &self.order {
            if let Some(rec) = self.map.get(id) {
                if seen.insert(rec.apex.clone()) {
                    out.push(rec.apex.clone());
                }
            }
        }
        out
    }

    /// 某大类型的 id 列表（按登记顺序；统治查询入口，任务执行时自上而下用）。
    pub fn ids_by_apex(&self, apex: &str) -> Vec<String> {
        self.order
            .iter()
            .filter(|id| self.map.get(*id).is_some_and(|r| r.apex == apex))
            .cloned()
            .collect()
    }

    /// 某大类型下的分组列表（按首次出现序；金字塔中间层）。
    pub fn groups_of_apex(&self, apex: &str) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for id in &self.order {
            if let Some(rec) = self.map.get(id) {
                if rec.apex == apex && seen.insert(rec.group.clone()) {
                    out.push(rec.group.clone());
                }
            }
        }
        out
    }

    /// **跳数预算**（P1-4 陷阱 01「震荡死循环」）：从 `start_id` 出发沿
    /// `composes_from` 依赖链走，返回 `(总跳数, 路径)`。
    ///
    /// `budget` 为最大允许跳数（缺省 8）。超预算 ⇒ 视为震荡隐患，
    /// 调用方应熔断并降级（fail-closed）。
    /// 环依赖不静默：路径中重复出现 id 即停（`composition_problems`
    /// 已单独判环；此处防越界遍历）。
    pub fn hop_walk(&self, start_id: &str, budget: usize) -> (usize, Vec<String>) {
        let mut path = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut cur = start_id.to_string();
        let mut hops = 0usize;
        loop {
            if !seen.insert(cur.clone()) {
                break; // 环：已判环，此处仅防越界
            }
            path.push(cur.clone());
            hops += 1;
            if hops >= budget {
                break;
            }
            let next = self
                .map
                .get(&cur)
                .and_then(|r| r.composes_from.first())
                .cloned();
            match next {
                Some(n) => cur = n,
                None => break,
            }
        }
        (hops, path)
    }

    /// **溯源缺口**（P1-5 陷阱 02）：已登记但未声明 `source_refs` 的插件 id。
    /// 空 = 全部可溯源（grounding 闭环）；非空 = advisory（需逐个补来源）。
    pub fn grounding_gaps(&self) -> Vec<String> {
        self.order
            .iter()
            .filter(|id| {
                self.map
                    .get(*id)
                    .is_some_and(|r| r.source_refs.is_empty())
            })
            .cloned()
            .collect()
    }

    /// 投机安全插件 id 列表（P2-12）：可提前触发 + CoW 沙盒隔离的只读插件。
    pub fn speculation_safe_ids(&self) -> Vec<String> {
        self.order
            .iter()
            .filter(|id| self.map.get(*id).is_some_and(|r| r.speculation_safe))
            .cloned()
            .collect()
    }

    /// 工具作用域映射（P2-13）：plugin_id → 需裁切的 toolset 子集标签。
    /// 空 = 全量注入；非空 = 只注入相关工具参数 Schema。
    pub fn tool_scope_map(&self) -> Vec<(String, Vec<String>)> {
        self.order
            .iter()
            .filter(|id| self.map.get(*id).is_some_and(|r| !r.tool_scope.is_empty()))
            .map(|id| {
                let ts = self.map.get(id).map(|r| r.tool_scope.clone()).unwrap_or_default();
                (id.clone(), ts)
            })
            .collect()
    }

    /// 输出契约映射（P2-10）：plugin_id → 承诺的输出 Payload schema id。
    /// 空 = 无契约（易状态膨胀）；非空 = 强制结构化输出。
    pub fn payload_contract_map(&self) -> Vec<(String, String)> {
        self.order
            .iter()
            .filter(|id| self.map.get(*id).is_some_and(|r| !r.payload_contract.is_empty()))
            .map(|id| {
                let pc = self.map.get(id).map(|r| r.payload_contract.clone()).unwrap_or_default();
                (id.clone(), pc)
            })
            .collect()
    }

    /// 扇出安全插件 id 列表（P2-11）：可与其他插件并行执行的插件。
    pub fn fan_out_safe_ids(&self) -> Vec<String> {
        self.order
            .iter()
            .filter(|id| self.map.get(*id).is_some_and(|r| r.fan_out_safe))
            .cloned()
            .collect()
    }

    /// **工具集裁切**（P2-13 陷阱 03「状态膨胀」/ 低延迟 04「上下文剪枝」）：
    /// 按插件的 `tool_scope` 从全量工具表中裁出只与该插件职责相关的子集。
    ///
    /// `available` = 全量工具表（如 `["search", "bash", "read_file", ...]`）。
    /// `tool_scope` 为空 ⇒ 返回**空列表**，不是全量：
    ///    未声明作用域 = 未定义职责 ⇒ 注入全量正是"稀释关键指令"的成因（陷阱 03）。
    pub fn pruned_toolset(&self, id: &str, available: &[String]) -> Vec<String> {
        match self.map.get(id) {
            None => Vec::new(), // 未登记 ⇒ 无工具（fail-closed）
            Some(rec) if rec.tool_scope.is_empty() => Vec::new(),
            Some(rec) => available
                .iter()
                .filter(|t| rec.tool_scope.iter().any(|s| s == *t))
                .cloned()
                .collect(),
        }
    }

    /// **投机守卫**（P2-12 低延迟 02「投机执行与乱序调度」）：
    /// 判断某插件当前是否允许投机触发；返回 `Ok(())` = 可投机，
    /// `Err(原因)` = 禁止（含未登记 / 非只读两种）。
    ///
    /// 本函数只做**准入判定**，不执行投机本身（执行属调度层）。
    /// 零副作用回滚是投机的前置契约，由调用方通过 `speculation_safe()`
    ///    声明为只读来保证；本函数不代替声明。
    pub fn speculate_gate(&self, id: &str) -> Result<(), String> {
        match self.map.get(id) {
            None => Err(format!("plugin '{id}' not registered")),
            Some(rec) if rec.speculation_safe => Ok(()),
            Some(_) => Err(format!("plugin '{id}' not speculation_safe (has side effects)")),
        }
    }

    /// **配额压力查询**（T1 pentagi 监督「Tool Call Limits」/ Reflector）：
    /// 返回某插件本 flow 的剩余配额压力态。未登记 ⇒ `Exhausted`
    /// （fail-closed：没登记者不许调）。
    ///
    /// `Low` 阈值 = 剩余 ≤ 配额 20%（`remaining * 5 <= quota`，纯整数运算）。
    /// 调用方在 `Low` 时应引导优雅收尾（≈ Reflector 逼近上限时的行为）。
    pub fn quota_pressure(&self, id: &str) -> QuotaPressure {
        let (quota, left) = match (self.map.get(id), self.quota_left.get(id)) {
            (Some(rec), Some(l)) => (rec.tool_quota, *l),
            _ => return QuotaPressure::Exhausted,
        };
        if left == 0 {
            QuotaPressure::Exhausted
        } else if left * 5 <= quota {
            QuotaPressure::Low(left)
        } else {
            QuotaPressure::Normal
        }
    }

    /// **消费一次配额**：剩余 > 0 则减一并返回剩余数；已耗尽 ⇒ `Err`；
    /// 未登记 ⇒ `Err`（fail-closed）。调用方每次真实调用插件前调一次。
    pub fn consume_quota(&mut self, id: &str) -> Result<u32, String> {
        match self.quota_left.get_mut(id) {
            None => Err(format!("plugin '{id}' not registered")),
            Some(left) if *left == 0 => Err(format!("plugin '{id}' quota exhausted")),
            Some(left) => {
                *left -= 1;
                Ok(*left)
            }
        }
    }

    /// **重置配额**：新 flow 开始时把某插件剩余恢复为登记快照。
    /// 未登记 ⇒ `Err`（fail-closed）。
    pub fn reset_quota(&mut self, id: &str) -> Result<(), String> {
        match (self.map.get(id), self.quota_left.get_mut(id)) {
            (Some(rec), Some(left)) => {
                *left = rec.tool_quota;
                Ok(())
            }
            _ => Err(format!("plugin '{id}' not registered")),
        }
    }

    /// 配额审计表：列出全部已登记插件的 `(id, quota)`（按登记顺序）。
    pub fn quota_map(&self) -> Vec<(String, u32)> {
        self.order
            .iter()
            .filter_map(|id| self.map.get(id).map(|r| (id.clone(), r.tool_quota)))
            .collect()
    }

    /// 组合闭包校验（fail-closed）：每个已登记插件的配方原料必须都已登记，
    /// 且依赖图无环。返回问题列表（空 = 闭包健康，可自由组合）。
    pub fn composition_problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let registered: std::collections::HashSet<&str> =
            self.order.iter().map(String::as_str).collect();
        // 注：本表只校验“原料存在性 + 无环”；配方语义（原料是否够用）由各插件
        // 自身测试覆盖，不在本门断言（文本级无法判定语义充分性）。
        for id in &self.order {
            let rec = match self.map.get(id) {
                Some(r) => r,
                None => continue,
            };
            for dep in rec.composes_from.iter() {
                if !registered.contains(dep.as_str()) {
                    problems.push(format!("{id} 组合原料缺失: {dep} 未登记"));
                }
            }
        }
        // 环检测（DFS；金字塔只允许向下组合）。
        let mut visiting: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut done: std::collections::HashSet<String> = std::collections::HashSet::new();
        fn visit(
            id: &str,
            map: &std::collections::HashMap<String, PluginRecord>,
            visiting: &mut std::collections::HashSet<String>,
            done: &mut std::collections::HashSet<String>,
            stack: &mut Vec<String>,
            problems: &mut Vec<String>,
        ) {
            if done.contains(id) {
                return;
            }
            if !visiting.insert(id.to_string()) {
                problems.push(format!("组合环: {} -> {}", stack.join(" -> "), id));
                return;
            }
            stack.push(id.to_string());
            if let Some(rec) = map.get(id) {
                for dep in rec.composes_from.iter() {
                    if map.contains_key(dep) {
                        visit(dep, map, visiting, done, stack, problems);
                    }
                }
            }
            stack.pop();
            visiting.remove(id);
            done.insert(id.to_string());
        }
        for id in &self.order {
            let mut stack = Vec::new();
            visit(id, &self.map, &mut visiting, &mut done, &mut stack, &mut problems);
        }
        problems
    }

    /// 取一条记录（未登记 ⇒ `None`，不是空成功）。
    pub fn get(&self, id: &str) -> Option<&PluginRecord> {
        self.map.get(id)
    }

    /// 记录数。
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// 进程级全局注册表（`OnceLock` + `Mutex`，与 capability-tree `dispatch` 端口同构）。
pub fn global_plugin_registry() -> &'static Mutex<PluginRegistry> {
    static REGISTRY: OnceLock<Mutex<PluginRegistry>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(PluginRegistry::new()))
}

/// 一键登记全部晶体插件（消灭逐站手写数组漂移）。
///
/// 背景：`nt_crystal_serve` 曾登 2 个、`nt_capabilities` 登 3 个——同一集合两处
/// 手写即漂移（已实证）。本函数是**唯一登记点**：新增插件只改这里一处，
/// 各进程入口调本函数即可（2026-10-20 P0：serve 已切换，71 个全量上报）。
/// fail-open：单个失败记入返回表，继续登其余（插件缺席 ≠ 服务不可用）；
/// 返回空 Vec = 全部登记成功。
pub fn register_all_crystal_plugins() -> Vec<String> {
    let plugs: [&dyn CrystalPlugin; 72] = [
        &super::nt_agent_orchestrator::NtAgentOrchestratorPlugin,
        &super::nt_arbitrator::NtArbitratorPlugin,
        &super::nt_archive_train::NtArchiveTrainPlugin,
        &super::nt_awaken_loop::NtAwakenLoopPlugin,
        &super::nt_cosmo_frames::NtCosmoFramesPlugin,
        &super::nt_cross_source::NtCrossSourcePlugin,
        &super::nt_ctm::NtCtmPlugin,
        &super::nt_developmental_training::NtDevelopmentalTrainingPlugin,
        &super::nt_eval_loop::NtEvalLoopPlugin,
        &super::nt_failure_diagnosis::NtFailureDiagnosisPlugin,
        &super::nt_graph_index::NtGraphIndexPlugin,
        &super::nt_hf_bridge::NtHfBridge,
        &super::nt_huangji_atlas::NtHuangjiAtlasPlugin,
        &super::nt_envelope_gate::NtEnvelopeGate,
        &super::nt_ingestion_plugin::NtIngestionPlugin,
        &super::nt_jev_agentjev::NtJevAgentJev,
        &super::nt_jev_calibration::NtJevCalibrationPlugin,
        &super::nt_knowledge_graph::NtKnowledgeGraphPlugin,
        &super::nt_link_graph_active::NtLinkGraphActivePlugin,
        &super::nt_local_model::NtLocalModel,
        &super::nt_memory_architecture::NtMemoryArchitecturePlugin,
        &super::nt_memory_orchestrator::NtMemoryOrchestratorPlugin,
        &super::nt_meta_cognitive::NtMetaCognitivePlugin,
        &super::nt_meta_metrics::NtMetaMetricsPlugin,
        &super::nt_multi_graph_memory::NtMultiGraphMemoryPlugin,
        &super::nt_observability::NtObservabilityPlugin,
        &super::nt_orchestrator::NtOrchestratorPlugin,
        &super::nt_predict_loop::NtPredictLoopPlugin,
        &super::nt_premise_selector::NtPremiseSelectorPlugin,
        &super::nt_self_iterate::NtSelfIteratePlugin,
        &super::nt_train_export::NtTrainExportPlugin,
        &super::nt_traffic_inspect::NtTrafficInspectPlugin,
        &super::nt_reading_overlay::NtReadingOverlayPlugin,
        &super::nt_checkpoint::NtCheckpointPlugin,
        &super::nt_campaign::NtCampaignPlugin,
        &super::nt_health_probes::NtHealthProbesPlugin,
        &super::nt_session_receipt::NtSessionReceiptPlugin,
        &super::nt_session_map::NtSessionMapPlugin,
        &super::nt_figure_verify::NtFigureVerifyPlugin,
        &super::nt_cad_handoff::NtCadHandoffPlugin,
        &super::nt_plugin_contract::NtPluginContractPlugin,
        &super::nt_hook_rules::NtHookRulesPlugin,
        &super::nt_bof_surface::NtBofSurfacePlugin,
        &super::nt_workspace::NtWorkspacePlugin,
        &super::nt_enforce_mode::NtEnforceModePlugin,
        &super::nt_playbook::NtPlaybookPlugin,
        &super::nt_payload_taxonomy::NtPayloadTaxonomyPlugin,
        &super::nt_discovery_index::NtDiscoveryIndexPlugin,
        &super::nt_skill_scaffold::NtSkillScaffoldPlugin,
        &super::nt_session_report::NtSessionReportPlugin,
        &super::nt_cost_estimate::NtCostEstimatePlugin,
        &super::nt_incremental_index::NtIncrementalIndexPlugin,
        &super::nt_radial_layout::NtRadialLayoutPlugin,
        &super::nt_blast_radius::NtBlastRadiusPlugin,
        &super::nt_jsonrpc::NtJsonrpcPlugin,
        &super::nt_resume_journal::NtResumeJournalPlugin,
        &super::nt_skill_loader::NtSkillLoaderPlugin,
        &super::nt_flow_filter::NtFlowFilterPlugin,
        &super::nt_reading_session::NtReadingSessionPlugin,
        &super::nt_identity_set::NtIdentitySetPlugin,
        &super::nt_suite_select::NtSuiteSelectPlugin,
        &super::nt_policy_sequence::NtPolicySequencePlugin,
        &super::nt_coverage_matrix::NtCoverageMatrixPlugin,
        &super::nt_op_state::NtOpStatePlugin,
        &super::nt_dashboard_cards::NtDashboardCardsPlugin,
        &super::nt_seed_ledger::NtSeedLedgerPlugin,
        &super::nt_tool_runner::NtToolRunnerPlugin,
        &super::nt_task_queue::NtTaskQueuePlugin,
        &super::nt_threshold_calibrate::NtThresholdCalibratePlugin,
        &super::nt_runbook::NtRunbookPlugin,
        &super::nt_geom3::NtGeom3Plugin,
        &super::nt_shared_context::NtSharedContextPlugin,
    ];
    let mut skipped = Vec::new();
    for p in plugs {
        if let Err(e) = register_crystal_plugin(p) {
            skipped.push(format!("{}: {e}", p.plugin_id()));
        }
    }
    skipped
}

/// 向全局表登记（锁中毒 ⇒ `Err`，拒绝带病登记）。
pub fn register_crystal_plugin(plugin: &dyn CrystalPlugin) -> Result<(), String> {
    match global_plugin_registry().lock() {
        Ok(mut reg) => reg.register(plugin),
        Err(e) => {
            log::warn!("[crystal-plugins] 注册表锁中毒，拒绝登记: {e}");
            Err("crystal plugin registry poisoned".to_string())
        }
    }
}

/// 向全局表登记一条**已快照**的记录（manifest / 桥接插件入口，B1）。
pub fn register_crystal_plugin_record(record: PluginRecord) -> Result<(), String> {
    match global_plugin_registry().lock() {
        Ok(mut reg) => reg.register_meta(record),
        Err(e) => {
            log::warn!("[crystal-plugins] 注册表锁中毒，拒绝登记记录: {e}");
            Err("crystal plugin registry poisoned".to_string())
        }
    }
}

/// 热重载某命名空间下的插件记录（按前缀整体替换）。
///
/// 供 manifest（`plugin::`）与 DataCell（`data-cell::`）两个独立命名空间共用；
/// 不把前缀写死成 `"plugin::"`，否则第二处字面量就是下一处漂移。
/// 返回失败表（空 = 全成功）；锁中毒 ⇒ 单条失败（fail-closed，不假装已替换）。
pub fn replace_crystal_plugin_records_for(prefix: &str, records: Vec<PluginRecord>) -> Vec<String> {
    match global_plugin_registry().lock() {
        Ok(mut reg) => reg.replace_by_prefix(prefix, records),
        Err(e) => {
            log::warn!("[crystal-plugins] 注册表锁中毒，拒绝替换 {prefix} 记录: {e}");
            vec![format!("crystal plugin registry poisoned: {e}")]
        }
    }
}

/// 热重载 manifest 插件记录：替换 `plugin::` 命名空间下的全部记录。
///
/// 前缀取 [`nt_core_capability_tree::nt_hub::PLUGIN_NAMESPACE`] ——
/// 不复制 `"plugin::"` 字面量：两处字面量就是下一处漂移。
/// 返回失败表（空 = 全成功）；锁中毒 ⇒ 单条失败（fail-closed，不假装已替换）。
pub fn replace_crystal_plugin_records(records: Vec<PluginRecord>) -> Vec<String> {
    replace_crystal_plugin_records_for(
        nt_core_capability_tree::nt_hub::PLUGIN_NAMESPACE,
        records,
    )
}

/// 全局表 id 快照（锁中毒 ⇒ 空列表 + warn，调用方看到"暂时查不到"）。
pub fn crystal_plugin_ids() -> Vec<String> {
    match global_plugin_registry().lock() {
        Ok(reg) => reg.ids(),
        Err(e) => {
            log::warn!("[crystal-plugins] 注册表锁中毒，本次上报为空: {e}");
            Vec::new()
        }
    }
}

/// 全局表是否有登记（锁中毒 ⇒ `false`，fail-closed）。
pub fn crystal_plugins_loaded() -> bool {
    match global_plugin_registry().lock() {
        Ok(reg) => !reg.is_empty(),
        Err(e) => {
            log::warn!("[crystal-plugins] 注册表锁中毒，按未加载处理: {e}");
            false
        }
    }
}

#[cfg(test)]
mod plugin_registry_tests {
    use super::*;

    struct FakePlugin {
        id: &'static str,
    }

    impl CrystalPlugin for FakePlugin {
        fn plugin_id(&self) -> &'static str {
            self.id
        }
        fn plugin_version(&self) -> &'static str {
            "0.0.0-test"
        }
        fn capabilities(&self) -> Vec<&'static str> {
            vec!["ping"]
        }
    }

    /// 登记 → 列出 → 取回，全程一致。
    #[test]
    fn register_list_get_roundtrip() {
        let mut reg = PluginRegistry::new();
        assert!(reg.is_empty());
        reg.register(&FakePlugin { id: "fake-a" }).unwrap();
        reg.register(&FakePlugin { id: "fake-b" }).unwrap();
        assert_eq!(reg.ids(), vec!["fake-a".to_string(), "fake-b".to_string()]);
        let rec = reg.get("fake-a").unwrap();
        assert_eq!(rec.version, "0.0.0-test");
        assert_eq!(rec.capabilities, vec!["ping".to_string()]);
        assert_eq!(reg.len(), 2);
    }

    /// 重复 id 拒绝，且原记录保留（不静默覆盖）。
    #[test]
    fn duplicate_id_rejected_and_original_kept() {
        let mut reg = PluginRegistry::new();
        reg.register(&FakePlugin { id: "dup" }).unwrap();
        let err = reg.register(&FakePlugin { id: "dup" }).unwrap_err();
        assert!(err.contains("dup"), "错误信息应点名是哪个 id：{err}");
        assert_eq!(reg.len(), 1);
        assert_eq!(reg.ids(), vec!["dup".to_string()]);
    }

    /// 未登记 id 取回 `None`（不是空成功）。
    #[test]
    fn unknown_id_returns_none() {
        let reg = PluginRegistry::new();
        assert!(reg.get("no-such-plugin").is_none());
    }

    /// 默认摘要包含 id / 版本 / 能力（上报端直接可用）。
    #[test]
    fn default_summary_mentions_id_version_caps() {
        let s = FakePlugin { id: "fake-s" }.summary();
        assert!(s.contains("fake-s"), "{s}");
        assert!(s.contains("0.0.0-test"), "{s}");
        assert!(s.contains("ping"), "{s}");
    }

    struct GroupedPlugin {
        id: &'static str,
        group: &'static str,
    }

    impl CrystalPlugin for GroupedPlugin {
        fn plugin_id(&self) -> &'static str {
            self.id
        }
        fn plugin_version(&self) -> &'static str {
            "0.1.0"
        }
        fn plugin_group(&self) -> &'static str {
            self.group
        }
        fn capabilities(&self) -> Vec<&'static str> {
            vec!["ping"]
        }
    }

    /// 缺省分组 = 自身 id（向后兼容：老 impl 不写 group 也可用）。
    #[test]
    fn default_group_is_own_id() {
        let p = FakePlugin { id: "solo" };
        assert_eq!(p.plugin_group(), "solo");
        let mut reg = PluginRegistry::new();
        reg.register(&p).unwrap();
        assert_eq!(reg.get("solo").unwrap().group, "solo".to_string());
        assert_eq!(reg.groups(), vec!["solo".to_string()]);
    }

    /// 跨组登记 → groups 按首次出现序，ids_by_group 按登记序过滤。
    #[test]
    fn groups_aggregate_in_registration_order() {
        let mut reg = PluginRegistry::new();
        reg.register(&GroupedPlugin { id: "m1", group: "memory" }).unwrap();
        reg.register(&GroupedPlugin { id: "r1", group: "reasoning" }).unwrap();
        reg.register(&GroupedPlugin { id: "m2", group: "memory" }).unwrap();
        assert_eq!(reg.groups(), vec!["memory".to_string(), "reasoning".to_string()]);
        assert_eq!(reg.ids_by_group("memory"), vec!["m1".to_string(), "m2".to_string()]);
        assert_eq!(reg.ids_by_group("reasoning"), vec!["r1".to_string()]);
        assert!(reg.ids_by_group("no-such-group").is_empty());
    }

    /// apex 从 group 派生（金字塔统治链）：6 组 → 3 顶，未知组回落自身。
    #[test]
    fn apex_derives_from_group() {
        assert_eq!(apex_of_group("perception"), "perception");
        assert_eq!(apex_of_group("integration"), "perception");
        assert_eq!(apex_of_group("reasoning"), "cognition");
        assert_eq!(apex_of_group("memory"), "cognition");
        assert_eq!(apex_of_group("training"), "evolution");
        assert_eq!(apex_of_group("observability"), "evolution");
        assert_eq!(apex_of_group("whatever"), "whatever");
    }

    /// 金字塔三层查询一致：apex → groups → ids 逐层下钻总数守恒。
    #[test]
    fn pyramid_drilldown_is_conservative() {
        let mut reg = PluginRegistry::new();
        reg.register(&GroupedPlugin { id: "p1", group: "perception" }).unwrap();
        reg.register(&GroupedPlugin { id: "i1", group: "integration" }).unwrap();
        reg.register(&GroupedPlugin { id: "r1", group: "reasoning" }).unwrap();
        reg.register(&GroupedPlugin { id: "t1", group: "training" }).unwrap();
        assert_eq!(
            reg.apexes(),
            vec!["perception".to_string(), "cognition".to_string(), "evolution".to_string()]
        );
        assert_eq!(reg.groups_of_apex("perception"), vec!["perception".to_string(), "integration".to_string()]);
        let n: usize = reg.apexes().iter().map(|a| reg.ids_by_apex(a).len()).sum();
        assert_eq!(n, reg.len());
        assert!(reg.ids_by_apex("no-such-apex").is_empty());
    }

    struct ComposedPlugin {
        id: &'static str,
        deps: Vec<&'static str>,
    }

    impl CrystalPlugin for ComposedPlugin {
        fn plugin_id(&self) -> &'static str {
            self.id
        }
        fn plugin_version(&self) -> &'static str {
            "0.1.0"
        }
        fn capabilities(&self) -> Vec<&'static str> {
            vec!["ping"]
        }
        fn composes_from(&self) -> Vec<&'static str> {
            self.deps.clone()
        }
    }

    /// 原子叶子缺省空配方；闭包健康。
    #[test]
    fn atomic_leaf_has_empty_recipe() {
        let p = FakePlugin { id: "leaf" };
        assert!(p.composes_from().is_empty());
        let mut reg = PluginRegistry::new();
        reg.register(&p).unwrap();
        assert!(reg.composition_problems().is_empty());
        assert!(reg.get("leaf").unwrap().composes_from.is_empty());
    }

    /// 原料未登记判红（fail-closed：缺原料的复合不可用）。
    #[test]
    fn missing_ingredient_is_reported() {
        let mut reg = PluginRegistry::new();
        reg.register(&ComposedPlugin { id: "comp", deps: vec!["ghost"] }).unwrap();
        let ps = reg.composition_problems();
        assert_eq!(ps.len(), 1);
        assert!(ps[0].contains("ghost"), "{ps:?}");
    }

    /// 环依赖判红（金字塔只允许向下组合）。
    #[test]
    fn composition_cycle_is_reported() {
        let mut reg = PluginRegistry::new();
        reg.register(&ComposedPlugin { id: "a", deps: vec!["b"] }).unwrap();
        reg.register(&ComposedPlugin { id: "b", deps: vec!["a"] }).unwrap();
        let ps = reg.composition_problems();
        assert!(ps.iter().any(|p| p.contains("组合环")), "{ps:?}");
    }

    /// 合法组合闭包健康（原料齐 + 无环）。
    #[test]
    fn healthy_composition_has_no_problems() {
        let mut reg = PluginRegistry::new();
        reg.register(&ComposedPlugin { id: "base", deps: vec![] }).unwrap();
        reg.register(&ComposedPlugin { id: "mid", deps: vec!["base"] }).unwrap();
        reg.register(&ComposedPlugin { id: "top", deps: vec!["mid", "base"] }).unwrap();
        assert!(reg.composition_problems().is_empty());
    }

    // ── P1-4 跳数预算 / P1-5 溯源缺口 ──────────────────────────────

    struct RefdPlugin {
        id: &'static str,
        deps: Vec<&'static str>,
        refs: Vec<&'static str>,
    }

    impl CrystalPlugin for RefdPlugin {
        fn plugin_id(&self) -> &'static str {
            self.id
        }
        fn plugin_version(&self) -> &'static str {
            "0.1.0"
        }
        fn capabilities(&self) -> Vec<&'static str> {
            vec!["ping"]
        }
        fn composes_from(&self) -> Vec<&'static str> {
            self.deps.clone()
        }
        fn source_refs(&self) -> Vec<&'static str> {
            self.refs.clone()
        }
    }

    /// 跳数预算：超预算即停（熔断信号），不无限走。
    #[test]
    fn hop_budget_stops_at_limit() {
        let mut reg = PluginRegistry::new();
        for id in ["h1", "h2", "h3", "h4", "h5"] {
            let dep: Vec<&'static str> = if id == "h1" {
                vec![]
            } else {
                vec![match id {
                    "h2" => "h1",
                    "h3" => "h2",
                    "h4" => "h3",
                    _ => "h4",
                }]
            };
            reg.register(&RefdPlugin { id, deps: dep, refs: vec!["doc:1"] }).unwrap();
        }
        let (hops, path) = reg.hop_walk("h5", 8);
        assert_eq!(hops, 5, "实际链长 5：{path:?}");
        assert_eq!(path, vec!["h5", "h4", "h3", "h2", "h1"]);
        // 预算 3 ⇒ 必须熔断在 3（这是震荡保护的核心行为）
        let (hops_capped, path_capped) = reg.hop_walk("h5", 3);
        assert_eq!(hops_capped, 3);
        assert_eq!(path_capped.len(), 3, "超预算须停在预算处：{path_capped:?}");
    }

    /// 溯源缺口：未声明 source_refs 的插件被列出；声明者不报。
    #[test]
    fn grounding_gaps_lists_unreferenced_plugins() {
        let mut reg = PluginRegistry::new();
        reg.register(&RefdPlugin { id: "anchored", deps: vec![], refs: vec!["doc:x", "chunk:3"] })
            .unwrap();
        reg.register(&RefdPlugin { id: "floating", deps: vec![], refs: vec![] })
            .unwrap();
        assert_eq!(reg.grounding_gaps(), vec!["floating".to_string()]);
        assert_eq!(reg.get("anchored").unwrap().source_refs.len(), 2);
    }

    // ── P2-10 输出契约 / P2-12 投机安全 / P2-13 工具作用域 ──────────

    struct FullContractPlugin {
        id: &'static str,
        speculation: bool,
        scopes: Vec<&'static str>,
        contract: &'static str,
        fanout: bool,
    }

    impl CrystalPlugin for FullContractPlugin {
        fn plugin_id(&self) -> &'static str {
            self.id
        }
        fn plugin_version(&self) -> &'static str {
            "0.1.0"
        }
        fn capabilities(&self) -> Vec<&'static str> {
            vec!["ping"]
        }
        fn speculation_safe(&self) -> bool {
            self.speculation
        }
        fn tool_scope(&self) -> Vec<&'static str> {
            self.scopes.clone()
        }
        fn payload_contract(&self) -> &'static str {
            self.contract
        }
        fn fan_out_safe(&self) -> bool {
            self.fanout
        }
    }

    #[test]
    fn payload_contract_map_lists_only_declared() {
        let mut reg = PluginRegistry::new();
        reg.register(&FullContractPlugin { id: "a", speculation: false, scopes: vec![], contract: "schema:delta", fanout: true })
            .unwrap();
        reg.register(&FullContractPlugin { id: "b", speculation: false, scopes: vec![], contract: "", fanout: false })
            .unwrap();
        assert_eq!(reg.payload_contract_map(), vec![("a".to_string(), "schema:delta".to_string())]);
    }

    #[test]
    fn speculation_safe_ids_excludes_side_effecting() {
        let mut reg = PluginRegistry::new();
        reg.register(&FullContractPlugin { id: "read", speculation: true, scopes: vec![], contract: "", fanout: true })
            .unwrap();
        reg.register(&FullContractPlugin { id: "write", speculation: false, scopes: vec![], contract: "", fanout: false })
            .unwrap();
        assert_eq!(reg.speculation_safe_ids(), vec!["read".to_string()]);
    }

    #[test]
    fn tool_scope_map_prunes_unscoped_plugins() {
        let mut reg = PluginRegistry::new();
        reg.register(&FullContractPlugin { id: "s", speculation: false, scopes: vec!["search", "tool"], contract: "", fanout: true })
            .unwrap();
        reg.register(&FullContractPlugin { id: "n", speculation: false, scopes: vec![], contract: "", fanout: false })
            .unwrap();
        assert_eq!(reg.tool_scope_map(), vec![("s".to_string(), vec!["search".to_string(), "tool".to_string()])]);
    }

    #[test]
    fn fan_out_safe_ids_excludes_dependent_plugins() {
        let mut reg = PluginRegistry::new();
        reg.register(&FullContractPlugin { id: "indep", speculation: false, scopes: vec![], contract: "", fanout: true })
            .unwrap();
        reg.register(&FullContractPlugin { id: "dep", speculation: false, scopes: vec![], contract: "", fanout: false })
            .unwrap();
        assert_eq!(reg.fan_out_safe_ids(), vec!["indep".to_string()]);
    }

    // ── P2-12 投机守卫 / P2-13 工具集裁切 ─────────────────────────

    fn mktool(id: &'static str, spec: bool, scopes: Vec<&'static str>) -> FullContractPlugin {
        FullContractPlugin { id, speculation: spec, scopes, contract: "", fanout: true }
    }

    #[test]
    fn speculate_gate_rejects_side_effecting_and_unknown() {
        let mut reg = PluginRegistry::new();
        reg.register(&mktool("ro", true, vec![])).unwrap();
        reg.register(&mktool("rw", false, vec![])).unwrap();
        assert!(reg.speculate_gate("ro").is_ok());
        let err = reg.speculate_gate("rw").unwrap_err();
        assert!(err.contains("not speculation_safe"), "{err}");
        let missing = reg.speculate_gate("ghost").unwrap_err();
        assert!(missing.contains("not registered"), "{missing}");
    }

    #[test]
    fn pruned_toolset_filters_by_scope_and_rejects_unscoped() {
        let mut reg = PluginRegistry::new();
        reg.register(&mktool("scoped", false, vec!["search", "read"])).unwrap();
        reg.register(&mktool("unscoped", false, vec![])).unwrap();
        let all: Vec<String> = ["search", "bash", "read", "write"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(reg.pruned_toolset("scoped", &all), vec!["search".to_string(), "read".to_string()]);
        // 未声明 scope ⇒ 空而非全量（全量注入正是稀释成因）
        assert!(reg.pruned_toolset("unscoped", &all).is_empty());
        // 未登记 ⇒ 空（fail-closed）
        assert!(reg.pruned_toolset("ghost", &all).is_empty());
    }

    // ── T1 调用配额（pentagi Tool Call Limits） ──────────────────────

    struct QuotaPlugin {
        id: &'static str,
        quota: u32,
    }

    impl CrystalPlugin for QuotaPlugin {
        fn plugin_id(&self) -> &'static str {
            self.id
        }
        fn plugin_version(&self) -> &'static str {
            "0.1.0"
        }
        fn capabilities(&self) -> Vec<&'static str> {
            vec!["ping"]
        }
        fn tool_quota(&self) -> u32 {
            self.quota
        }
    }

    #[test]
    fn tool_quota_defaults_to_general_tier() {
        // 缺省 100（general 档）；覆写生效；登记快照两者。
        let mut reg = PluginRegistry::new();
        reg.register(&FullContractPlugin { id: "g", speculation: false, scopes: vec![], contract: "", fanout: false })
            .unwrap();
        reg.register(&QuotaPlugin { id: "l", quota: 20 }).unwrap();
        assert_eq!(
            reg.quota_map(),
            vec![("g".to_string(), 100), ("l".to_string(), 20)]
        );
    }

    // ── B1：快照记录登记原语（manifest 插件不实现 CrystalPlugin） ──────

    fn manifest_record(id: &str, quota: u32) -> PluginRecord {
        PluginRecord {
            id: id.to_owned(),
            version: "manifest-0".to_owned(),
            group: "integration".to_owned(),
            apex: "perception".to_owned(),
            composes_from: Vec::new(),
            source_refs: Vec::new(),
            speculation_safe: false,
            tool_scope: Vec::new(),
            payload_contract: String::new(),
            fan_out_safe: false,
            tool_quota: quota,
            capabilities: vec![id.to_owned()],
            summary: "manifest".to_owned(),
        }
    }

    #[test]
    fn register_meta_accepts_snapshot_record_and_rejects_empty_or_dup() {
        let mut reg = PluginRegistry::new();
        reg.register_meta(manifest_record("plugin::demo", 7)).unwrap();
        assert_eq!(reg.ids(), vec!["plugin::demo".to_string()]);
        // 配额台账与 trait 注册同构
        assert_eq!(reg.consume_quota("plugin::demo"), Ok(6));
        // 空 id 拒绝
        assert!(reg.register_meta(manifest_record("  ", 1)).is_err());
        // 重复 id 拒绝且原记录保留（先到先得）
        assert!(reg.register_meta(manifest_record("plugin::demo", 99)).is_err());
        assert_eq!(reg.get("plugin::demo").map(|r| r.tool_quota), Some(7));
    }

    #[test]
    fn replace_by_prefix_swaps_namespace_without_touching_internal() {
        let mut reg = PluginRegistry::new();
        reg.register_meta(manifest_record("internal_a", 100)).unwrap();
        reg.register_meta(manifest_record("plugin::old", 1)).unwrap();
        let failures = reg.replace_by_prefix("plugin::", vec![manifest_record("plugin::new", 2)]);
        assert!(failures.is_empty(), "{failures:?}");
        assert_eq!(
            reg.ids(),
            vec!["internal_a".to_string(), "plugin::new".to_string()]
        );
        // 旧 plugin:: 记录已摘除（配额台账一并摘除，不留 0 残留）
        assert!(reg.get("plugin::old").is_none());
        assert!(reg.consume_quota("plugin::old").is_err());
    }

    #[test]
    fn consume_quota_decrements_and_exhausts() {
        let mut reg = PluginRegistry::new();
        reg.register(&QuotaPlugin { id: "q", quota: 3 }).unwrap();
        assert_eq!(reg.consume_quota("q"), Ok(2));
        assert_eq!(reg.consume_quota("q"), Ok(1));
        assert_eq!(reg.consume_quota("q"), Ok(0));
        let err = reg.consume_quota("q").unwrap_err();
        assert!(err.contains("exhausted"), "{err}");
        let missing = reg.consume_quota("ghost").unwrap_err();
        assert!(missing.contains("not registered"), "{missing}");
    }

    #[test]
    fn quota_pressure_transitions_normal_low_exhausted() {
        let mut reg = PluginRegistry::new();
        reg.register(&QuotaPlugin { id: "q", quota: 10 }).unwrap();
        assert_eq!(reg.quota_pressure("q"), QuotaPressure::Normal);
        // 消费 8 次 → 剩余 2 ≤ 20% → Low(2)
        for _ in 0..8 {
            reg.consume_quota("q").unwrap();
        }
        assert_eq!(reg.quota_pressure("q"), QuotaPressure::Low(2));
        // 耗尽 → Exhausted；未登记 → Exhausted（fail-closed）
        reg.consume_quota("q").unwrap();
        reg.consume_quota("q").unwrap();
        assert_eq!(reg.quota_pressure("q"), QuotaPressure::Exhausted);
        assert_eq!(reg.quota_pressure("ghost"), QuotaPressure::Exhausted);
    }

    #[test]
    fn reset_quota_restores_snapshot() {
        let mut reg = PluginRegistry::new();
        reg.register(&QuotaPlugin { id: "q", quota: 5 }).unwrap();
        reg.consume_quota("q").unwrap();
        reg.consume_quota("q").unwrap();
        assert_eq!(reg.quota_pressure("q"), QuotaPressure::Normal);
        reg.reset_quota("q").unwrap();
        assert_eq!(reg.consume_quota("q"), Ok(4));
        let missing = reg.reset_quota("ghost").unwrap_err();
        assert!(missing.contains("not registered"), "{missing}");
    }

    #[test]
    fn zero_quota_means_no_calls() {
        let mut reg = PluginRegistry::new();
        reg.register(&QuotaPlugin { id: "z", quota: 0 }).unwrap();
        assert_eq!(reg.quota_pressure("z"), QuotaPressure::Exhausted);
        let err = reg.consume_quota("z").unwrap_err();
        assert!(err.contains("exhausted"), "{err}");
    }

    /// 全量登记接线证明（R-P79）：43 插件零跳过、无重 id、组合闭包健康。
    #[test]
    fn register_all_wires_every_plugin() {
        let mut reg = PluginRegistry::new();
        let plugs: [&dyn CrystalPlugin; 72] = [
            &super::super::nt_agent_orchestrator::NtAgentOrchestratorPlugin,
            &super::super::nt_arbitrator::NtArbitratorPlugin,
            &super::super::nt_archive_train::NtArchiveTrainPlugin,
            &super::super::nt_awaken_loop::NtAwakenLoopPlugin,
            &super::super::nt_cosmo_frames::NtCosmoFramesPlugin,
            &super::super::nt_cross_source::NtCrossSourcePlugin,
            &super::super::nt_ctm::NtCtmPlugin,
            &super::super::nt_developmental_training::NtDevelopmentalTrainingPlugin,
            &super::super::nt_eval_loop::NtEvalLoopPlugin,
            &super::super::nt_failure_diagnosis::NtFailureDiagnosisPlugin,
            &super::super::nt_graph_index::NtGraphIndexPlugin,
            &super::super::nt_hf_bridge::NtHfBridge,
            &super::super::nt_huangji_atlas::NtHuangjiAtlasPlugin,
            &super::super::nt_envelope_gate::NtEnvelopeGate,
            &super::super::nt_ingestion_plugin::NtIngestionPlugin,
            &super::super::nt_jev_agentjev::NtJevAgentJev,
            &super::super::nt_jev_calibration::NtJevCalibrationPlugin,
            &super::super::nt_knowledge_graph::NtKnowledgeGraphPlugin,
            &super::super::nt_link_graph_active::NtLinkGraphActivePlugin,
            &super::super::nt_local_model::NtLocalModel,
            &super::super::nt_memory_architecture::NtMemoryArchitecturePlugin,
            &super::super::nt_memory_orchestrator::NtMemoryOrchestratorPlugin,
            &super::super::nt_meta_cognitive::NtMetaCognitivePlugin,
            &super::super::nt_meta_metrics::NtMetaMetricsPlugin,
            &super::super::nt_multi_graph_memory::NtMultiGraphMemoryPlugin,
            &super::super::nt_observability::NtObservabilityPlugin,
            &super::super::nt_orchestrator::NtOrchestratorPlugin,
            &super::super::nt_predict_loop::NtPredictLoopPlugin,
            &super::super::nt_premise_selector::NtPremiseSelectorPlugin,
            &super::super::nt_self_iterate::NtSelfIteratePlugin,
            &super::super::nt_train_export::NtTrainExportPlugin,
            &super::super::nt_traffic_inspect::NtTrafficInspectPlugin,
            &super::super::nt_reading_overlay::NtReadingOverlayPlugin,
            &super::super::nt_checkpoint::NtCheckpointPlugin,
            &super::super::nt_campaign::NtCampaignPlugin,
            &super::super::nt_health_probes::NtHealthProbesPlugin,
            &super::super::nt_session_receipt::NtSessionReceiptPlugin,
            &super::super::nt_session_map::NtSessionMapPlugin,
            &super::super::nt_figure_verify::NtFigureVerifyPlugin,
            &super::super::nt_cad_handoff::NtCadHandoffPlugin,
            &super::super::nt_plugin_contract::NtPluginContractPlugin,
            &super::super::nt_hook_rules::NtHookRulesPlugin,
            &super::super::nt_bof_surface::NtBofSurfacePlugin,
            &super::super::nt_workspace::NtWorkspacePlugin,
            &super::super::nt_enforce_mode::NtEnforceModePlugin,
            &super::super::nt_playbook::NtPlaybookPlugin,
            &super::super::nt_payload_taxonomy::NtPayloadTaxonomyPlugin,
            &super::super::nt_discovery_index::NtDiscoveryIndexPlugin,
            &super::super::nt_skill_scaffold::NtSkillScaffoldPlugin,
            &super::super::nt_session_report::NtSessionReportPlugin,
            &super::super::nt_cost_estimate::NtCostEstimatePlugin,
            &super::super::nt_incremental_index::NtIncrementalIndexPlugin,
            &super::super::nt_radial_layout::NtRadialLayoutPlugin,
            &super::super::nt_blast_radius::NtBlastRadiusPlugin,
            &super::super::nt_jsonrpc::NtJsonrpcPlugin,
            &super::super::nt_resume_journal::NtResumeJournalPlugin,
            &super::super::nt_skill_loader::NtSkillLoaderPlugin,
            &super::super::nt_flow_filter::NtFlowFilterPlugin,
            &super::super::nt_reading_session::NtReadingSessionPlugin,
            &super::super::nt_identity_set::NtIdentitySetPlugin,
            &super::super::nt_suite_select::NtSuiteSelectPlugin,
            &super::super::nt_policy_sequence::NtPolicySequencePlugin,
            &super::super::nt_coverage_matrix::NtCoverageMatrixPlugin,
            &super::super::nt_op_state::NtOpStatePlugin,
            &super::super::nt_dashboard_cards::NtDashboardCardsPlugin,
            &super::super::nt_seed_ledger::NtSeedLedgerPlugin,
            &super::super::nt_tool_runner::NtToolRunnerPlugin,
            &super::super::nt_task_queue::NtTaskQueuePlugin,
            &super::super::nt_threshold_calibrate::NtThresholdCalibratePlugin,
            &super::super::nt_runbook::NtRunbookPlugin,
            &super::super::nt_geom3::NtGeom3Plugin,
            &super::super::nt_shared_context::NtSharedContextPlugin,
        ];
        for p in plugs {
            reg.register(p)
                .unwrap_or_else(|e| panic!("接线失败 {}: {e}", p.plugin_id()));
        }
        assert_eq!(reg.len(), 72);
        assert!(reg.composition_problems().is_empty(), "{:?}", reg.composition_problems());
        for id in [
            "nt_traffic_inspect",
            "nt_reading_overlay",
            "nt_checkpoint",
            "nt_campaign",
            "nt_health_probes",
            "nt_session_receipt",
            "nt_session_map",
            "nt_figure_verify",
            "nt_cad_handoff",
            "nt_plugin_contract",
            "nt_hook_rules",
            "nt_bof_surface",
            "nt_workspace",
            "nt_enforce_mode",
            "nt_playbook",
            "nt_payload_taxonomy",
            "nt_discovery_index",
            "nt_skill_scaffold",
            "nt_session_report",
            "nt_cost_estimate",
            "nt_incremental_index",
            "nt_radial_layout",
            "nt_blast_radius",
            "nt_jsonrpc",
            "nt_resume_journal",
            "nt_skill_loader",
            "nt_flow_filter",
            "nt_reading_session",
            "nt_identity_set",
            "nt_suite_select",
            "nt_policy_sequence",
            "nt_coverage_matrix",
            "nt_op_state",
            "nt_dashboard_cards",
            "nt_seed_ledger",
            "nt_tool_runner",
            "nt_task_queue",
            "nt_threshold_calibrate",
            "nt_runbook",
            "nt_geom3",
            "nt_shared_context",
        ] {
            assert!(reg.get(id).is_some(), "{id} 必须在注册表");
        }
    }
}
