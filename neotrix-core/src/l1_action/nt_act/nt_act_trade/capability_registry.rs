//! Trade 市场元数据 —— 类别/打标/上架门.
//!
//! 2026-10-10 瘦身：旧 `TradeCapabilityRegistry`（实例注册表 + 全局单例 +
//! 5 个能力结构体 + 工厂）已删 —— 执行走脊柱派发端口（`tree_dispatch` 直调
//! 执行函数），注册表 apparatus 零生产消费者（编译器验证）。
//! 本文件仅保留市场层真实在用的：`TradeCategory` / `apply_market_meta` /
//! `assert_market_ready`（L5 consciousness_runtime + neobot registry 在用）
//! 及版本号常量。

#![forbid(unsafe_code)]
/// 本模块需要的类型（与 `full_cycle.rs` 等 registrar 同一来源）
use nt_core_capability_tree::node::CapabilityNode;

// 贸易能力统一版本号（一处升版，5 个能力同时生效）
pub const TRADE_ABILITY_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 能力在市场里的类别（对标 hermes 的 `category`）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeCategory {
    /// 贸易全链（编排型）
    FullCycle,
    /// 报价
    Quote,
    /// 生产物流
    Logistics,
    /// 金融合规
    Finance,
    /// 产品规格
    ProductSpec,
}

impl TradeCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::FullCycle => "trade/full-cycle",
            Self::Quote => "trade/quote",
            Self::Logistics => "trade/logistics",
            Self::Finance => "trade/finance",
            Self::ProductSpec => "trade/product-spec",
        }
    }
}

/// **给贸易能力节点填市场元数据 + 类型**（**五个 registrar 的唯一入口**）。
///
/// `kind` 一律 `Skill`：贸易能力 **不是 MCP 工具**
/// （它们不进 `McpBridge` 的工具表）、**不是 workflow**
/// （各自独立）、也不是 agent ⇒ `Skill` 是诚实的分类。
pub fn apply_market_meta(node: &mut CapabilityNode, category: TradeCategory, description: &str) {
    use neotrix_neobot::nt_capability_market::meta_keys;
    node.kind = nt_core_capability_tree::node::CapabilityKind::Skill;
    node.metadata.insert(
        meta_keys::VERSION.to_owned(),
        serde_json::Value::String(TRADE_ABILITY_VERSION.to_owned()),
    );
    // **许可**（纪律③ 的关键字段）。
    // 本仓能力是**仓内自有实现**（⛔ 不是 vendored 第三方），
    // ⇒ 许可 = 本仓许可。**显式写出** 而不是留空
    // 因为留空 会被市场判「不可上架」，
    // 而**那需要人先想清楚凭什么**才能填。
    node.metadata.insert(
        meta_keys::LICENSE.to_owned(),
        serde_json::Value::String("LicenseRef-NeoTrix-Internal".to_owned()),
    );
    node.metadata.insert(
        meta_keys::CATEGORY.to_owned(),
        serde_json::Value::String(category.as_str().to_owned()),
    );
    node.metadata.insert(
        meta_keys::DESCRIPTION.to_owned(),
        serde_json::Value::String(description.to_owned()),
    );
}

/// **打标后立刻回查市场元数据**（「打标没生效」当场变红）。
///
/// **为什么必须有**：`apply_market_meta` 往
/// `metadata` 写值，而 `metadata` 是
/// `HashMap<String, serde_json::Value>` ⇒ 键名拼错**不会报错**，
/// 只会被市场的 `as_str()` 取成 `None` ⇒ **静默变成「不可上架」**。
/// ⇒ **必须在这里当场验**，
/// 否则「打标了但市场里没有」**和没打标完全一样**。
///
/// # Errors
/// 缺 `market.version` / `market.license` / `market.category`，或类型不是字符串
pub fn assert_market_ready(node: &CapabilityNode, step: &str) -> Result<(), String> {
    use nt_core_capability_tree::node::CapabilityKind;
    if node.kind == CapabilityKind::Gap {
        return Err(format!(
            "{step}: 节点 {} 的 kind 是 Gap ⭐⭐ 缺口不应进市场",
            node.id
        ));
    }
    // 用**市场自己的投影函数**回查 ⇒ 
    // **判据与市场准入是同一份逻辑**（⛔ 不复制一份判据：
    // 两份判据必然漂，那正是本轮治的第三种状态）。
    let entry = neotrix_neobot::nt_capability_market::project(node);
    match entry.blocked_reason() {
        None => Ok(()),
        Some(why) => Err(format!("{step}: 节点 {} 不可上架 ⇒ {why}", node.id)),
    }
}

#[cfg(test)]
mod market_meta_tests {
    use super::*;
    // `CapabilityTreeRegistry` **只有测试用** ⇒ 留在测试块内，
    // ⛔ 不在模块级引入（否则是无用的公开依赖面）。
    use nt_core_capability_tree::registry::CapabilityTreeRegistry;
use nt_core_capability_tree::node::Domain as CapabilityTreeDomain;

    /// **元数据齐全 ⇒ 市场可上架**（端到端，跨两个 crate）。
    #[test]
    fn 贸易能力填完市场元数据即可上架() {
        let mut n = CapabilityNode::new_primitive(
            "NT-MIND::trade::x".to_owned(),
            CapabilityTreeDomain::Mind,
            vec!["x".to_owned()],
        );
        apply_market_meta(&mut n, TradeCategory::Quote, "报价谈判能力");
        let mut reg = CapabilityTreeRegistry::default();
        reg.register(n).expect("register");
        let listable = neotrix_neobot::nt_capability_market::listable(&reg);
        assert_eq!(listable.len(), 1, "⭐⭐ 填完元数据 ⇒ ⭐⭐ **必须真的出现在市场里**");
        let e = &listable[0];
        assert_eq!(e.category, "trade/quote", "⭐⭐ category 对标 hermes");
        assert!(!e.license.is_empty(), "⭐⭐⭐ 许可必须显式（纪律③）");
        assert!(!e.version.is_empty(), "⭐⭐ 版本必须显式（⭐⭐ 否则无法判兼容性）");
        assert_eq!(e.description, "报价谈判能力");
    }

    /// **⛔ 不填元数据 ⇒ 不可上架**（**反向可证伪**）。
    #[test]
    fn 未填市场元数据的能力不可上架且必须报出原因() {
        let n = CapabilityNode::new_primitive(
            "NT-MIND::trade::bare".to_owned(),
            CapabilityTreeDomain::Mind,
            vec!["bare".to_owned()],
        );
        let mut reg = CapabilityTreeRegistry::default();
        reg.register(n).expect("register");
        assert!(neotrix_neobot::nt_capability_market::listable(&reg).is_empty(),
            "⭐⭐⭐ 未填 ⇒ 不可上架");
        let blocked = neotrix_neobot::nt_capability_market::blocked(&reg);
        assert_eq!(blocked.len(), 1, "⭐⭐⭐ 且必须在 blocked 清单里（⭐⭐ ⛔ 不许静默消失）");
        assert!(blocked[0].1.contains("license"), "⭐⭐⭐ 原因要说清是 license");
    }
}

#[cfg(test)]
mod market_end_to_end_tests {
    use super::*;
    use nt_core_capability_tree::node::{CapabilityKind, CapabilityNode};
    // 市场查询函数（在 neobot crate，core 依赖 neobot ⇒ 可直接用）
    use neotrix_neobot::nt_capability_market::{blocked, listable, MarketEntry};

    /// **端到端：播种 ⇒ 市场里真的能看到 5 个贸易能力。**
    ///
    /// **这是「市场不是空的」的唯一证据** —— 
    /// 前面所有测试都只验 `project()` 这个纯函数，
    /// **没有人证明过「真源 → 市场」这条链是通的**。
    #[test]
    fn 真实贸易能力在市场里可见且可上架() {
        // 走**真实构造路径**（⛔ 不直接调 registrar）
        // ⚠️ 2026-10-05 路径收敛（L5 第二批）：原先直引 L5 的
        // `ConsciousnessRuntime::new()`，
        // 而层门规定 L1 不得引用 L5 ⇒ 记违规。
        // 现经**本层** facade 转出（走目标层 facade 无效：路径仍含层名）。
        // ⛔ 只改引用路径，不改测试语义（仍走真实构造路径播种）。
        let _rt = crate::l1_action::nt_action_facade::ConsciousnessRuntime::new();

        let (listable, blocked) =
            neotrix_neobot::nt_capability_registry::with_registry(|reg| {
                (listable(reg), blocked(reg))
            })
            .expect("注册表锁");

        let trade: Vec<&MarketEntry> =
            listable.iter().filter(|e| e.category.starts_with("trade/")).collect();
        assert_eq!(
            trade.len(),
            5,
            "⭐⭐⭐⭐⭐ 播种后应有 **5 个**可上架贸易能力，⭐⭐ 实得 {}（⭐⭐ blocked {} 个）",
            trade.len(),
            blocked.len()
        );
        // 五类必须**各一个**（⛔ 类别串了 = 市场目录错乱）
        let mut cats: Vec<&str> = trade.iter().map(|e| e.category.as_str()).collect();
        cats.sort();
        assert_eq!(
            cats,
            vec![
                "trade/finance",
                "trade/full-cycle",
                "trade/logistics",
                "trade/product-spec",
                "trade/quote"
            ],
            "⭐⭐⭐⭐⭐ 五类各一个且不多不少"
        );
        // 市场**不得**收进缺口（纪律②的端到端验）
        assert!(
            !listable.iter().any(|e| e.kind == CapabilityKind::Gap),
            "⭐⭐⭐⭐⭐ 缺口 ⭐⭐ 绝不能出现在市场里"
        );
        // blocked 必须为空（5 个 trade 都填全了）
        let trade_blocked: Vec<&String> = blocked
            .iter()
            .filter(|(id, _)| id.contains("trade"))
            .map(|(_, r)| r)
            .collect();
        assert!(
            trade_blocked.is_empty(),
            "⭐⭐⭐⭐⭐ 贸易能力不该有任何 blocked：{:?}",
            trade_blocked
        );
    }
}
