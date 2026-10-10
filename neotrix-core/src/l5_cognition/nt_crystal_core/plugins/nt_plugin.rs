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
    /// 真实能力 id 列表（每项必须有对应可调用 API）。
    fn capabilities(&self) -> Vec<&'static str>;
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

/// 注册表中的一条记录（登记时从 trait 快照，之后与实现解耦）。
#[derive(Debug, Clone)]
pub struct PluginRecord {
    /// 插件 id。
    pub id: String,
    /// 插件版本。
    pub version: String,
    /// 登记时快照的能力列表。
    pub capabilities: Vec<String>,
    /// 登记时快照的摘要。
    pub summary: String,
}

/// 插件注册表：id → 记录（重复 id 拒绝，后登记者不覆盖先登记者）。
#[derive(Debug, Default)]
pub struct PluginRegistry {
    order: Vec<String>,
    map: HashMap<String, PluginRecord>,
}

impl PluginRegistry {
    /// 空注册表。
    pub fn new() -> Self {
        Self {
            order: Vec::new(),
            map: HashMap::new(),
        }
    }

    /// 登记一个插件。`id` 已存在 ⇒ 返回 `Err`，原记录**保留**
    /// （先到先得，静默覆盖等于让后加载的插件顶掉先加载的，热插拔下不可追溯）。
    pub fn register(&mut self, plugin: &dyn CrystalPlugin) -> Result<(), String> {
        let id = plugin.plugin_id().to_string();
        if self.map.contains_key(&id) {
            return Err(format!("crystal plugin '{id}' already registered"));
        }
        self.order.push(id.clone());
        self.map.insert(
            id.clone(),
            PluginRecord {
                id,
                version: plugin.plugin_version().to_string(),
                capabilities: plugin
                    .capabilities()
                    .iter()
                    .map(|s| s.to_string())
                    .collect(),
                summary: plugin.summary(),
            },
        );
        Ok(())
    }

    /// 按登记顺序列出全部 id。
    pub fn ids(&self) -> Vec<String> {
        self.order.clone()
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
}
