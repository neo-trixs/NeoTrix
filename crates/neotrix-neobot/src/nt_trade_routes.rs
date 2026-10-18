//! `nt_trade_routes` — 贸易网关路由表框架(SIM-63)。
//!
//! 网关 `/v1/trade/*` 的**唯一路径源**:方法 + 路径 → 市场类目。
//! 纯数据(无 axum 依赖,默认构建即编译);axum 挂载(`nest` 进 `run_server`)
//! 是实现阶段事(见 SIM-63 G-3)。类目取自市场已验证五类
//!(`trade/full-cycle|quote|logistics|finance|product-spec`,
//! 见 `capability_registry` 端到端测试),不发明新类目。

#![forbid(unsafe_code)]

/// 已验证的市场类目集合(与市场端到端测试的五类逐字一致)。
pub const TRADE_CATEGORIES: [&str; 5] = [
    "trade/full-cycle",
    "trade/quote",
    "trade/logistics",
    "trade/finance",
    "trade/product-spec",
];

/// 单条路由:方法 + 路径 + 归属类目 + 一句话说明。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeRoute {
    pub method: &'static str,
    pub path: &'static str,
    pub category: &'static str,
    pub summary: &'static str,
}

/// 冻结路由表 v10(68 条;增删改须同 SIM 更新,防契约漂移)。
/// v2 对齐 core `nt_io_web` 实现(SIM-69):删 4 条 core 不存在的占位
/// (`POST customers/contacts`、`POST customers/interactions`、
/// `POST tasks`、`GET tasks/{id}`——异步任务编排属 full_cycle 微 SIM,
/// 落地前不在网关广告),换 4 条 core 已实现的(`{id}` 明细/联系人/交互 +
/// 管道视图),加 1 条 approve 执行端点。
/// v3 加 2 条参照面(SIM-70):AQL 抽样方案 + 港口主数据(检验员/订舱消费)。
/// v4 加 5 条货运台账(SIM-71 事件溯源:建单/列表/明细/事件/取消)。
/// v5 加 5 条收款闭环(SIM-72:记录/列表/复核/到账/结算试算)。
/// v6 加 4 条采购申请单(采购部流程 step8/9:提交/列表/明细/决策)。
/// v7 加 17 条采购订单/询价单/补货/策略反馈(P0-2/P0-3/P0-1/P1-1):
///   purchase-orders ×7 (create/list/get/send/confirm/receive/cancel)
///   inquiries ×8 (create/list/get/send/quotes/compare/award/auto-award)
///   inventory/replenishment ×1 (P1-1 智能补货建议)
///   procurement/strategy-feedback ×1 (P1-3 进化引擎策略反馈)
/// v8 加 9 条多轮竞价/PO 关联/供应商准入(P2-1/P2-3):
///   inquiries ×2 (new-round/award-to-supplier, P2-1 多轮竞价)
///   purchase-orders ×2 (associate-shipment/associate-payment, P2-3 采购-货运-付款关联)
///   suppliers/onboarding ×5 (submit/list/get/approve/reject, P2-3 step9 总经理签核)
/// v9 加 5 条 + 修 2 处方法漂移(P2-4/收款面/库存→PR/审批矩阵/成本趋势):
///   procurement/cost-report ×1 (成本与应付估算)
///   procurement/auto-pr ×1 (补货建议自动生成采购申请单)
///   procurement/cost-trend ×1 (采购成本趋势,按月×币种)
///   approvals/pending ×1 (审批矩阵待办队列)
///   payments ×1 (全局收款列表,泳道/成本报表数据面)
///   修: inventory/replenishment 与 evolution/proposals 由 POST 改 GET
///   （core 两处均为 GET，此前 allowlist 方法错登记 ⇒ 网关会拦合法 GET）
/// v10 加 3 条审批动作门面与审计(P3-1/P3-3):
///   approvals ×1 (统一审批动作门面:PR 决策/准入批驳/收款推进)
///   audit ×2 (审计日志列表 + 全链校验,链式哈希防篡改)
pub fn trade_routes() -> Vec<TradeRoute> {
    vec![
        TradeRoute {
            method: "POST",
            path: "/v1/trade/customers",
            category: "trade/full-cycle",
            summary: "建客户档案(公司+来源+业务员)",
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
            path: "/v1/trade/customers/{id}/contacts",
            category: "trade/full-cycle",
            summary: "给客户加联系人",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/customers/{id}/interactions",
            category: "trade/full-cycle",
            summary: "记一次客户交互",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/pipeline",
            category: "trade/full-cycle",
            summary: "销售管道视图",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/customers/{id}",
            category: "trade/full-cycle",
            summary: "取单个客户档",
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
            summary: "合同合规评审(含处置复核门)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/contracts/approve",
            category: "trade/finance",
            summary: "合同批准执行(先复核,不通过不执行)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/inspections/plan",
            category: "trade/product-spec",
            summary: "AQL 抽样方案(批量+水平+AQL→样本量/Ac/Re)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/logistics/ports",
            category: "trade/logistics",
            summary: "港口主数据检索(UN/LOCODE)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/shipments",
            category: "trade/logistics",
            summary: "建货运单(空事件为 Created)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/shipments",
            category: "trade/logistics",
            summary: "列货运单(status 可选过滤)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/shipments/{id}",
            category: "trade/logistics",
            summary: "取货运单(含推导状态与事件史)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/shipments/{id}/events",
            category: "trade/logistics",
            summary: "追加货运事件(终态拒收)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/shipments/{id}/cancel",
            category: "trade/logistics",
            summary: "取消货运单(已交付/重复取消拒绝)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/contracts/{id}/payments",
            category: "trade/finance",
            summary: "记收款(引擎复核,Critical 拒收)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/contracts/{id}/payments",
            category: "trade/finance",
            summary: "列合同收款单",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/payments",
            category: "trade/finance",
            summary: "列全部收款单(泳道/成本报表数据面)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/payments/{id}/verify",
            category: "trade/finance",
            summary: "收款复核(Received→Verified)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/payments/{id}/paid",
            category: "trade/finance",
            summary: "收款到账(Verified→Paid)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/contracts/{id}/settlement/preview",
            category: "trade/finance",
            summary: "结算试算(纯算不落库,汇率调用方给)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/full_cycle/execute",
            category: "trade/full-cycle",
            summary: "外贸全链路执行(17 阶段,返回 lessons_learned / knowledge_updates)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/evolution/proposals",
            category: "trade/full-cycle",
            summary: "生成贸易进化建议(基于 existing deals/payments/shipments)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/evolution/execute",
            category: "trade/full-cycle",
            summary: "执行指定进化建议(更新 deal/payment 状态)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/evolution/feedback",
            category: "trade/full-cycle",
            summary: "提交执行反馈,更新评分权重",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/purchase-requests",
            category: "trade/full-cycle",
            summary: "提交采购申请单(流程 step8,PI 必填)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/purchase-requests",
            category: "trade/full-cycle",
            summary: "列采购申请单(step9 待办队列,可过滤状态)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/purchase-requests/{id}",
            category: "trade/full-cycle",
            summary: "采购申请单明细(含决策史与审批级别)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/purchase-requests/{id}/decide",
            category: "trade/full-cycle",
            summary: "采购确认/退回(step9,仅 Submitted 可决策)",
        },
        // P0-2 采购订单(PO)状态机 ×7
        TradeRoute {
            method: "POST",
            path: "/v1/trade/purchase-orders",
            category: "trade/full-cycle",
            summary: "建采购订单(Draft)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/purchase-orders",
            category: "trade/full-cycle",
            summary: "列采购订单(status 可选过滤)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/purchase-orders/{id}",
            category: "trade/full-cycle",
            summary: "取采购订单明细",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/purchase-orders/{id}/send",
            category: "trade/full-cycle",
            summary: "发出采购订单(Draft → Sent)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/purchase-orders/{id}/confirm",
            category: "trade/full-cycle",
            summary: "确认采购订单(Sent → Confirmed)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/purchase-orders/{id}/receive",
            category: "trade/full-cycle",
            summary: "采购订单收货(Confirmed/PartiallyReceived → 部分/全部)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/purchase-orders/{id}/cancel",
            category: "trade/full-cycle",
            summary: "取消采购订单(非终态 → Cancelled)",
        },
        // P2-3 采购-货运-付款关联 ×2
        TradeRoute {
            method: "POST",
            path: "/v1/trade/purchase-orders/{id}/associate-shipment",
            category: "trade/logistics",
            summary: "PO 关联出货单(P2-3)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/purchase-orders/{id}/associate-payment",
            category: "trade/finance",
            summary: "PO 关联收款单(P2-3)",
        },
        // P1-1 订单台账 ×3 (create/list/get)
        TradeRoute {
            method: "POST",
            path: "/v1/trade/orders",
            category: "trade/full-cycle",
            summary: "建订单(Draft)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/orders",
            category: "trade/full-cycle",
            summary: "列订单(status 可选过滤)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/orders/{id}",
            category: "trade/full-cycle",
            summary: "取订单明细",
        },
        // P0-1 询价单(PR) ×9 (create/list/get/send/quotes/compare/award/auto-award)
        TradeRoute {
            method: "POST",
            path: "/v1/trade/inquiries",
            category: "trade/full-cycle",
            summary: "建询价单(Draft, step1)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/inquiries",
            category: "trade/full-cycle",
            summary: "列询价单(status 可选过滤)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/inquiries/{id}",
            category: "trade/full-cycle",
            summary: "取询价单明细",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/inquiries/{id}/send",
            category: "trade/full-cycle",
            summary: "发出询价单(Draft → Sent)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/inquiries/{id}/quotes",
            category: "trade/full-cycle",
            summary: "记录供应商报价(Sent/Quoted → Quoted)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/inquiries/{id}/compare",
            category: "trade/full-cycle",
            summary: "比价(Quoted → Compared, 2 万门槛)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/inquiries/{id}/award",
            category: "trade/full-cycle",
            summary: "授单(Compared → Awarded, 写 PR ID)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/inquiries/{id}/auto-award",
            category: "trade/full-cycle",
            summary: "自动比价+授单(P1-2，新供应商触发准入审批)",
        },
        // P2-1 多轮竞价 ×2
        TradeRoute {
            method: "POST",
            path: "/v1/trade/inquiries/{id}/new-round",
            category: "trade/full-cycle",
            summary: "开启新一轮报价(P2-1，round+1 清空本轮报价)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/inquiries/{id}/award-to-supplier",
            category: "trade/full-cycle",
            summary: "指定供应商授单(P2-1，Compared + 已报价)",
        },
        // P2-3 供应商准入审批 ×5 (step9 总经理签核)
        TradeRoute {
            method: "GET",
            path: "/v1/trade/suppliers/onboarding",
            category: "trade/full-cycle",
            summary: "列供应商准入申请(status 可选过滤,P2-3)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/suppliers/onboarding",
            category: "trade/full-cycle",
            summary: "提交供应商准入申请(P2-3,step9 总经理审批)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/suppliers/onboarding/{id}",
            category: "trade/full-cycle",
            summary: "取供应商准入申请明细(P2-3)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/suppliers/onboarding/{id}/approve",
            category: "trade/full-cycle",
            summary: "批准供应商准入(P2-3,仅 Pending 可批准)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/suppliers/onboarding/{id}/reject",
            category: "trade/full-cycle",
            summary: "拒绝供应商准入(P2-3,仅 Pending 可拒绝)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/inventory/replenishment",
            category: "trade/logistics",
            summary: "智能补货建议(P1-1，基于库存+日均销量)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/procurement/cost-report",
            category: "trade/finance",
            summary: "采购成本与应付估算(P2-4，供应商×币种聚合)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/procurement/auto-pr",
            category: "trade/full-cycle",
            summary: "补货建议自动生成采购申请单(库存→PR，幂等，dry_run 预演)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/approvals/pending",
            category: "trade/full-cycle",
            summary: "审批矩阵待办队列(P3-1，PR/准入/收款跨域聚合，只读)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/procurement/cost-trend",
            category: "trade/finance",
            summary: "采购成本趋势(P3-4，按月×币种，只读)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/approvals",
            category: "trade/full-cycle",
            summary: "统一审批动作门面(P3-1，PR 决策/准入批驳/收款推进)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/audit",
            category: "trade/full-cycle",
            summary: "审计日志(P3-3，链式哈希，过滤 entity_type/entity_id/actor/limit)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/audit/verify",
            category: "trade/full-cycle",
            summary: "审计全链校验(P3-3，检出篡改/删除/插入/乱序)",
        },
        TradeRoute {
            method: "POST",
            path: "/v1/trade/procurement/strategy-feedback",
            category: "trade/full-cycle",
            summary: "采购策略执行反馈(P1-3，驱动策略自演进)",
        },
        TradeRoute {
            method: "GET",
            path: "/v1/trade/dashboard",
            category: "trade/full-cycle",
            summary: "综合看板(空态诚实,无数据不印零)",
        },
    ]
}

/// 按方法 + 路径查表(大小写敏感,与 axum 路由字面一致)。
pub fn find(method: &str, path: &str) -> Option<TradeRoute> {
    trade_routes()
        .into_iter()
        .find(|r| r.method == method && r.path == path)
}

/// 按模板匹配真实路径(SIM-69 agent 工具用):`{id}` 段通配任意单段,
/// query 预先剥离;方法必须一致(`/v1/trade/customers` GET/POST 并存)。
/// 未命中 ⇒ 调用方 fail-closed(未知路径直接拒绝,不透传)。
pub fn match_route(method: &str, path: &str) -> Option<TradeRoute> {
    let clean = path.split('?').next().unwrap_or(path);
    trade_routes().into_iter().find(|r| {
        r.method == method && {
            let t: Vec<&str> = r.path.split('/').collect();
            let p: Vec<&str> = clean.split('/').collect();
            t.len() == p.len()
                && t
                    .iter()
                    .zip(p.iter())
                    .all(|(a, b)| (a.starts_with('{') && a.ends_with('}')) || a == b)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn routes_frozen_count() {
        assert_eq!(trade_routes().len(), 68, "增删路由须同 SIM 更新计数");
    }

    #[test]
    fn routes_shape_invariants() {
        let mut keys = HashSet::new();
        for r in trade_routes() {
            assert!(
                r.path.starts_with("/v1/trade"),
                "贸易路由必须挂 /v1/trade 下:{}",
                r.path
            );
            assert!(
                ["GET", "POST"].contains(&r.method),
                "方法只许 GET/POST:{}",
                r.method
            );
            assert!(
                TRADE_CATEGORIES.contains(&r.category),
                "类目必须是市场五类之一:{}",
                r.category
            );
            assert!(!r.summary.is_empty());
            assert!(
                keys.insert((r.method, r.path)),
                "方法+路径重复:{} {}",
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

    /// SIM-69:模板匹配——`{id}` 通配、query 剥离、方法必须一致。
    #[test]
    fn match_route_templated() {
        // 同路径双方法按方法分流。
        assert_eq!(
            match_route("GET", "/v1/trade/customers").expect("GET").summary,
            "按名/国家/等级/状态分页查客户"
        );
        assert_eq!(
            match_route("POST", "/v1/trade/customers").expect("POST").summary,
            "建客户档案(公司+来源+业务员)"
        );
        // `{id}` 实参通配。
        let hit = match_route("POST", "/v1/trade/customers/abc-123/contacts")
            .expect("参数路径应命中模板");
        assert_eq!(hit.path, "/v1/trade/customers/{id}/contacts");
        // query 不影响匹配。
        assert!(match_route("GET", "/v1/trade/logistics/ports?q=ham").is_some());
        // 采购申请单(v6):列表/模板决策路径命中,方法错配(resource POST)拒绝。
        assert!(match_route("GET", "/v1/trade/purchase-requests").is_some());
        assert!(match_route("POST", "/v1/trade/purchase-requests/PR-1/decide").is_some());
        assert!(match_route("POST", "/v1/trade/purchase-requests/PR-1").is_none());
        // P0-2 采购订单(PO)模板匹配
        assert!(match_route("POST", "/v1/trade/purchase-orders").is_some());
        assert!(match_route("GET", "/v1/trade/purchase-orders").is_some());
        assert!(match_route("GET", "/v1/trade/purchase-orders/PO-1").is_some());
        assert!(match_route("POST", "/v1/trade/purchase-orders/PO-1/send").is_some());
        assert!(match_route("POST", "/v1/trade/purchase-orders/PO-1/confirm").is_some());
        assert!(match_route("POST", "/v1/trade/purchase-orders/PO-1/receive").is_some());
        assert!(match_route("POST", "/v1/trade/purchase-orders/PO-1/cancel").is_some());
        // P0-1 询价单(INQ)模板匹配
        assert!(match_route("POST", "/v1/trade/inquiries").is_some());
        assert!(match_route("GET", "/v1/trade/inquiries").is_some());
        assert!(match_route("GET", "/v1/trade/inquiries/INQ-1").is_some());
        assert!(match_route("POST", "/v1/trade/inquiries/INQ-1/send").is_some());
        assert!(match_route("POST", "/v1/trade/inquiries/INQ-1/quotes").is_some());
        assert!(match_route("POST", "/v1/trade/inquiries/INQ-1/compare").is_some());
        assert!(match_route("POST", "/v1/trade/inquiries/INQ-1/award").is_some());
        assert!(match_route("POST", "/v1/trade/inquiries/INQ-1/auto-award").is_some());
        // P1-1 补货建议模板匹配（core 为 GET；v9 修复此前 POST 登记漂移）
        assert!(match_route("GET", "/v1/trade/inventory/replenishment").is_some());
        assert!(match_route("POST", "/v1/trade/inventory/replenishment").is_none());
        // P2-4 成本报表模板匹配
        assert!(match_route("GET", "/v1/trade/procurement/cost-report").is_some());
        // 库存→PR 闭环模板匹配
        assert!(match_route("POST", "/v1/trade/procurement/auto-pr").is_some());
        // P3-1 审批矩阵模板匹配
        assert!(match_route("GET", "/v1/trade/approvals/pending").is_some());
        // P3-4 成本趋势模板匹配
        assert!(match_route("GET", "/v1/trade/procurement/cost-trend").is_some());
        // P3-1 审批动作门面 + P3-3 审计模板匹配
        assert!(match_route("POST", "/v1/trade/approvals").is_some());
        assert!(match_route("GET", "/v1/trade/approvals").is_none());
        assert!(match_route("GET", "/v1/trade/audit").is_some());
        assert!(match_route("GET", "/v1/trade/audit/verify").is_some());
        assert!(match_route("GET", "/v1/trade/audit?limit=10").is_some());
        assert!(match_route("POST", "/v1/trade/audit").is_none());
        // 全局收款列表模板匹配
        assert!(match_route("GET", "/v1/trade/payments").is_some());
        // P0-3 订单台账模板匹配
        assert!(match_route("POST", "/v1/trade/orders").is_some());
        assert!(match_route("GET", "/v1/trade/orders").is_some());
        assert!(match_route("GET", "/v1/trade/orders/ORD-1").is_some());
        // P1-3 策略反馈模板匹配
        assert!(match_route("POST", "/v1/trade/procurement/strategy-feedback").is_some());
        // P2-1 多轮竞价模板匹配
        assert!(match_route("POST", "/v1/trade/inquiries/INQ-1/new-round").is_some());
        assert!(match_route("POST", "/v1/trade/inquiries/INQ-1/award-to-supplier").is_some());
        // P2-3 PO 关联模板匹配
        assert!(match_route("POST", "/v1/trade/purchase-orders/PO-1/associate-shipment").is_some());
        assert!(match_route("POST", "/v1/trade/purchase-orders/PO-1/associate-payment").is_some());
        // P2-3 供应商准入模板匹配
        assert!(match_route("GET", "/v1/trade/suppliers/onboarding").is_some());
        assert!(match_route("POST", "/v1/trade/suppliers/onboarding").is_some());
        assert!(match_route("GET", "/v1/trade/suppliers/onboarding/ONB-1").is_some());
        assert!(match_route("POST", "/v1/trade/suppliers/onboarding/ONB-1/approve").is_some());
        assert!(match_route("POST", "/v1/trade/suppliers/onboarding/ONB-1/reject").is_some());
        // 方法错配:onboarding 资源面只许 GET(提交走集合 POST)。
        assert!(match_route("POST", "/v1/trade/suppliers/onboarding/ONB-1").is_none());
        // 方法错配/未知路径拒绝
        assert!(match_route("POST", "/v1/trade/purchase-orders/PO-1").is_none());
        assert!(match_route("GET", "/v1/trade/inquiries/INQ-1/decide").is_none());
        assert!(match_route("POST", "/v1/trade/dashboard").is_none());
        assert!(match_route("GET", "/v1/trade/nope").is_none());
        // 方法错配/未知路径拒绝。
        assert!(match_route("POST", "/v1/trade/dashboard").is_none());
        assert!(match_route("GET", "/v1/trade/nope").is_none());
        assert!(match_route("DELETE", "/v1/trade/quotes").is_none());
    }
}
