//! `nt_trade_routes` — 贸易网关路由表框架（SIM-63）。
//!
//! 网关 `/v1/trade/*` 的**唯一路径源**：方法 + 路径 → 市场类目。
//! 纯数据（无 axum 依赖，默认构建即编译）；axum 挂载（`nest` 进 `run_server`）
//! 是实现阶段事（见 SIM-63 G-3）。类目取自市场已验证五类
//!（`trade/full-cycle|quote|logistics|finance|product-spec`，
//! 见 `capability_registry` 端到端测试），不发明新类目。

#![forbid(unsafe_code)]

/// 已验证的市场类目集合（与市场端到端测试的五类逐字一致）。
pub const TRADE_CATEGORIES: [&str; 5] = [
    "trade/full-cycle",
    "trade/quote",
    "trade/logistics",
    "trade/finance",
    "trade/product-spec",
];

/// 单条路由：方法 + 路径 + 归属类目 + 一句话说明。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeRoute {
    pub method: &'static str,
    pub path: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
}

/// 冻结路由表 v1（10 条；增删改须同 SIM 更新，防契约漂移）。
pub fn trade_routes() -> Vec<TradeRoute> {
    vec![
        TradeRoute {
            method: "POST",
            path: "/v1/trade/customers",
            category: "trade/full-cycle",
            summary: "建客户档案（公司+来源+业务员）",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/customers",
            category: "trade/full-cycle",
            summary: "按名/国家/等级/状态分页查客户",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/customers/duplicates",
            category: "trade/full-cycle",
            summary: "按公司名+国家查重",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/customers/contacts",
            category: "trade/full-cycle",
            summary: "给客户加联系人",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/customers/interactions",
            category: "trade/full-cycle",
            summary: "记一次客户交互",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/tasks",
            category: "trade/full-cycle",
            summary: "下编排任务（路由到询/报/合同/产/流/财 Worker）",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/tasks/{id}",
            category: "trade/full-cycle",
            summary: "查任务终态（wait-only语义先行）",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/quotes",
            category: "trade/quote",
            summary: "报价谈判执行",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/contracts/review",
            category: "trade/finance",
            summary: "合同合规评审（含处置复核门）",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/dashboard",
            category: "trade/full-cycle",
            summary: "综合看板（空态诚实，无数据不印零）",
        },
    ]
}

/// 按方法 + 路径查表（大小写敏感，与 axum 路由字面一致）。
pub fn find(method: &str, path: &str) -> Option<TradeRoute> {
    trade_routes()
        .into_iter()
        .find(|r| r.method == method && r.path == path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn routes_frozen_count() {
        assert_eq!(trade_routes().len(), 10, "增删路由须同 SIM 更新计数");
    }

    #[test]
    fn routes_shape_invariants() {
        let mut keys = HashSet::new();
        for r in trade_routes() {
            assert!(
                r.path.starts_with("/v1/trade"),
                "贸易路由必须挂 /v1/trade 下：{}",
                r.path
            );
            assert!(
                ["GET", "POST"].contains(&r.method),
                "方法只许 GET/POST：{}",
                r.method
            );
            assert!(
                TRADE_CATEGORIES.contains(&r.category),
                "类目必须是市场五类之一：{}",
                r.category
            );
            assert!(!r.summary.is_empty());
            assert!(
                keys.insert((r.method, r.path)),
                "方法+路径重复：{} {}",
                r.method,
                r.path
            );
        }
    }

    #[test]
    fn find_hit_and_miss() {
        let hit = find("POST", "/v1/trade/quotes").expect("报价路由应命中");
        assert_eq!(hit.category, "trade/quote");
        assert!(find("DELETE", "/v1/trade/quotes").is_none());
        assert!(find("GET", "/v1/nope").is_none());
    }
}
