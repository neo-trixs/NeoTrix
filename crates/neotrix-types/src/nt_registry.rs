//! 适配器+配置双表注册核心（`nt_` 命名门合规）。
//!
//! # 为什么收在这里
//! `nt_act_trade::platform_registry::PlatformRegistry`（平台适配器）与
//! `nt_act::plugins::provider_abstraction::ProviderRegistry`（LLM 提供方，
//! 真身 `l1_action/nt_act/plugins/provider_abstraction/registry.rs`）
//! 形状逐字相同：
//! `items: HashMap<String, A>` + `configs: HashMap<String, C>`，
//! `register/get/get_config/list` 四件套。分叉只会让"注册-查询"语义漂移
//! （如一处覆盖一处报错）。故双表机制收至两 crate 共同依赖的上游
//! （`neotrix-types`），两边只保留**领域方法**（`supports_feature` /
//! `cheapest_for_task` / 领域命名 `list_platforms` —— 查询语义，不合）。
//!
//! # 不收的（有理由）
//! - `data_pipeline::PlatformRegistry`：同名不同构（管 extractor，不管
//!   adapter+config），见其定义处注释 —— 同名陷阱，不可合。

use std::collections::HashMap;

/// 适配器（`A`）+ 配置（`C`）双表注册核心。
///
/// `register` 语义：同名覆盖（两处旧实现皆覆盖，无报错分支）。
#[derive(Debug, Default, Clone)]
pub struct PairRegistry<A, C> {
    items: HashMap<String, A>,
    configs: HashMap<String, C>,
}

impl<A, C> PairRegistry<A, C> {
    /// 空注册表。
    pub fn new() -> Self {
        Self { items: HashMap::new(), configs: HashMap::new() }
    }

    /// 注册（同名覆盖）。
    pub fn register(&mut self, name: String, item: A, config: C) {
        self.items.insert(name.clone(), item);
        self.configs.insert(name, config);
    }

    /// 取适配器。
    pub fn get(&self, name: &str) -> Option<&A> {
        self.items.get(name)
    }

    /// 取配置。
    pub fn get_config(&self, name: &str) -> Option<&C> {
        self.configs.get(name)
    }

    /// 是否已注册。
    pub fn contains(&self, name: &str) -> bool {
        self.items.contains_key(name)
    }

    /// 注册名列表（未排序；需确定性顺序的调用方自行 sort）。
    pub fn names(&self) -> Vec<String> {
        self.items.keys().cloned().collect()
    }

    /// 配置表迭代（领域聚合如 `cheapest_for_task` 用）。
    pub fn configs(&self) -> impl Iterator<Item = (&String, &C)> {
        self.configs.iter()
    }

    /// 条目数。
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_overwrites_and_gets() {
        let mut r: PairRegistry<&str, i32> = PairRegistry::new();
        assert!(r.is_empty());
        r.register("a".into(), "v1", 1);
        r.register("a".into(), "v2", 2);
        assert_eq!(r.len(), 1);
        assert_eq!(r.get("a"), Some(&"v2"));
        assert_eq!(r.get_config("a"), Some(&2));
        assert!(r.get("b").is_none());
        assert!(r.contains("a"));
        assert_eq!(r.names(), vec!["a".to_string()]);
    }
}
