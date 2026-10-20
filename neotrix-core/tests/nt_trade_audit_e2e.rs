#![forbid(unsafe_code)]
//! P3-3 贸易审计日志端到端：33 个贸易写端点（HTTP 真路由）→ 审计链断言。
//!
//! 口径：与 `nt_trade_dual_e2e` 同底座（core `build_router` + 内存 `TradeStore` +
//! stub 脑，无模型无钥），但测试先持 store 引用种库存夹具（触发补货 → auto-pr），
//! 再全程走 HTTP 驱动 33 个贸易写端点（PO×7 / 询价×8 / PR×3 / auto-pr / 准入×4 /
//! 收款×3 + 批 IV 扩展：客户×3 / 订单 / 物流 create+event+cancel / 合同 approve / 进化 execute）
//! 与 `POST /v1/trade/approvals` 门面（confirm/approve/verify/paid + reject×2），
//! 最后断言：
//! ① `GET /v1/trade/audit` 中各 `(entity_type, action, actor)` 元组在场；
//! ② 过滤参数（entity_type/actor/entity_id）生效；
//! ③ `GET /v1/trade/audit/verify` 全链 ok，且 entries 与列表 total 对账；
//! ④ 列表新→旧（id 降序）。

use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use neotrix::l0_substrate::nt_core_substrate_types::{AbsorptionRecord, KnowledgeSource};
use neotrix::l0_substrate::nt_core_traits::{BrainProvider, SealResult};
use neotrix::l1_action::nt_act::nt_act_trade::nt_trade_inventory::Inventory;
use neotrix::l1_action::nt_act::nt_act_trade::nt_trade_store::TradeStore;
use neotrix::l1_action::nt_act::nt_act_trade::nt_trade_idempotency::IdempotencyStore;
use neotrix::l1_action::nt_core_bank::bank::ReasoningBank;
use neotrix::l1_action::nt_io::nt_io_digital_human::{DigitalHumanPipeline, PersonaConfig};
use neotrix::l1_action::nt_io::nt_io_web::server::build_router;
use neotrix::l1_action::nt_io::nt_io_web::{AgentStatus, AppState, RateWindow, SessionInfo};
use neotrix::l2_perception::nt_world::l1_facade::CapabilityVector;

/// 测试桩脑：贸易 HTTP 链不经过推理，三个方法全给零值。
struct StubBrain;

impl BrainProvider for StubBrain {
    fn capability_vector(&self) -> CapabilityVector {
        CapabilityVector::default()
    }
    fn absorb_knowledge(&mut self, source: KnowledgeSource) -> AbsorptionRecord {
        AbsorptionRecord {
            source,
            timestamp: 0,
            weight: 0.0,
        }
    }
    fn run_seal_iteration(&mut self) -> SealResult {
        SealResult {
            score_before: 0.0,
            score_after: 0.0,
            delta: 0.0,
            iterations: 0,
        }
    }
}

/// 最小 `AppState`；`trade_store` 由测试注入（先种夹具、后起服共用同一库）。
fn test_state(store: Arc<Mutex<TradeStore>>) -> AppState {
    AppState {
        brain: Arc::new(Mutex::new(Box::new(StubBrain) as Box<dyn BrainProvider>)),
        bank: Arc::new(Mutex::new(ReasoningBank::new(64))),
        sessions: Arc::new(Mutex::new(vec![SessionInfo {
            id: "default".into(),
            name: "Default Session".into(),
            message_count: 0,
            created: chrono::Utc::now().timestamp(),
        }])),
        permission_counter: Arc::new(AtomicU64::new(1)),
        pending_permissions: Arc::new(Mutex::new(Vec::new())),
        agent_running: Arc::new(Mutex::new(AgentStatus {
            running: false,
            current_task: None,
            uptime_secs: 0,
        })),
        agent_start_time: Arc::new(Mutex::new(None)),
        api_token: None,
        rate_limiter: Arc::new(Mutex::new(RateWindow::new(300))),
        // 贸易面独立限流器（2026-10-20 裁决 R7）：新增字段 ⇒ 测试侧同步。
        trade_rate_limiter: Arc::new(Mutex::new(RateWindow::new(120))),
        trade_idempotency: Arc::new(
            IdempotencyStore::open_memory().expect("idempotency store"),
        ),
        digital_human: Arc::new(Mutex::new(DigitalHumanPipeline::new(
            PersonaConfig::default(),
        ))),
        gateway: None,
        trade_store: Some(store),
    }
}

/// 起 core 实路由（临时端口），返回监听地址。
async fn spawn_core(store: Arc<Mutex<TradeStore>>) -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("core bind");
    let addr = listener.local_addr().expect("core addr");
    tokio::spawn(async move {
        axum::serve(listener, build_router(test_state(store)))
            .await
            .expect("core serve");
    });
    wait_ready(addr).await;
    addr
}

async fn wait_ready(addr: std::net::SocketAddr) {
    for _ in 0..250 {
        if tokio::net::TcpStream::connect(addr).await.is_ok() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("server not ready: {addr}");
}

/// 裸 HTTP/1.1 JSON 调用（无额外依赖；读到对端 close）。
async fn http_call(
    addr: std::net::SocketAddr,
    method: &str,
    path: &str,
    body: Option<&serde_json::Value>,
) -> (u16, serde_json::Value) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let body_bytes = body.map(|b| b.to_string()).unwrap_or_default();
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    if !body_bytes.is_empty() {
        req.push_str(&format!(
            "Content-Length: {}\r\nContent-Type: application/json\r\n",
            body_bytes.len()
        ));
    }
    req.push_str("\r\n");
    let mut stream = tokio::net::TcpStream::connect(addr)
        .await
        .expect("connect");
    stream.write_all(req.as_bytes()).await.expect("write head");
    if !body_bytes.is_empty() {
        stream
            .write_all(body_bytes.as_bytes())
            .await
            .expect("write body");
    }
    let mut buf = Vec::new();
    tokio::time::timeout(std::time::Duration::from_secs(10), stream.read_to_end(&mut buf))
        .await
        .expect("read timeout")
        .expect("read");
    let text = String::from_utf8_lossy(&buf);
    let status: u16 = text
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .nth(1)
        .unwrap_or("0")
        .parse()
        .unwrap_or(0);
    let start = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
        .unwrap_or(buf.len());
    let json: serde_json::Value =
        serde_json::from_slice(&buf[start..]).unwrap_or(serde_json::Value::Null);
    (status, json)
}

/// 从审计列表响应抽 `(entity_type, action, actor)` 元组集合。
fn audit_tuples(list: &serde_json::Value) -> std::collections::HashSet<(String, String, String)> {
    list.get("items")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|e| {
                    Some((
                        e.get("entity_type")?.as_str()?.to_string(),
                        e.get("action")?.as_str()?.to_string(),
                        e.get("actor")?.as_str()?.to_string(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// 询价单体：`unit_price × 10` = 预估金额（≥2 万触发比价门槛）。
fn inquiry_body(id: &str, unit_price: f64) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "customer_name": "BuyerCo",
        "items": [{"name": "法兰阀", "quantity": 10.0, "unit": "台", "target_price": unit_price}],
        "currency": "CNY",
    })
}

/// 报价体（单行报价）。
fn quote_body(supplier_id: &str, supplier_name: &str, total: f64, unit: f64) -> serde_json::Value {
    serde_json::json!({
        "supplier_id": supplier_id,
        "supplier_name": supplier_name,
        "items": [{"inquiry_item_index": 0, "unit_price": unit, "total_price": total}],
        "lead_time_days": 30,
        "currency": "CNY",
    })
}

/// 准入申请体。
fn onboarding_body(name: &str, applied_by: &str) -> serde_json::Value {
    serde_json::json!({
        "supplier_name": name,
        "country": "DE",
        "main_products": ["valve"],
        "certifications": ["ISO9001"],
        "applied_by": applied_by,
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn audit_33贸易写端点全链留痕与校验() {
    let store = Arc::new(Mutex::new(TradeStore::open_memory().expect("trade store")));
    // 夹具：库存 0 ≤ 补货触发点 5 ⇒ critical 补货建议（auto-pr 数据源）。
    {
        let mut g = store.lock().expect("store lock");
        g.upsert_inventory(&Inventory {
            product_id: "AUTO-PROD".into(),
            product_name: "自动补货阀".into(),
            spec: Some("DN50".into()),
            unit: Some("台".into()),
            current_stock: 0.0,
            safety_stock: 10.0,
            reorder_point: 5.0,
            avg_daily_sales: 2.0,
            lead_time_days: 7,
            last_updated: 0,
        })
        .expect("seed inventory");
    }
    let core = spawn_core(Arc::clone(&store)).await;

    // ── 采购申请单 ×2（域端点决策 + 门面决策） ─────────────────────
    let (code, pr1) = http_call(
        core,
        "POST",
        "/v1/trade/purchase-requests",
        Some(&serde_json::json!({
            "id": "T1",
            "pi_ref": "PI-T1",
            "items": [{"name": "阀体", "quantity": 10.0, "unit": "台", "product_id": "PR-PROD"}],
            "total_amount": 5000.0,
            "currency": "CNY",
        })),
    )
    .await;
    assert_eq!(code, 200, "建 PR 应 200：{pr1}");
    assert_eq!(pr1.get("id").and_then(|v| v.as_str()), Some("PR-T1"));
    let (code, dec1) = http_call(
        core,
        "POST",
        "/v1/trade/purchase-requests/PR-T1/decide",
        Some(&serde_json::json!({"outcome": "Confirmed", "decided_by": "boss"})),
    )
    .await;
    assert_eq!(code, 200, "PR 决策应 200：{dec1}");

    let (code, pr2) = http_call(
        core,
        "POST",
        "/v1/trade/purchase-requests",
        Some(&serde_json::json!({
            "id": "T2",
            "pi_ref": "PI-T2",
            "items": [{"name": "阀盖", "quantity": 5.0, "unit": "台", "product_id": "PR-PROD"}],
            "total_amount": 2000.0,
            "currency": "CNY",
        })),
    )
    .await;
    assert_eq!(code, 200, "建 PR-T2 应 200：{pr2}");
    // 门面（P3-1）：同一 store 方法、actor 显式。
    let (code, dec2) = http_call(
        core,
        "POST",
        "/v1/trade/approvals",
        Some(&serde_json::json!({
            "entity": "purchase_request", "id": "PR-T2", "outcome": "confirm", "actor": "boss2",
        })),
    )
    .await;
    assert_eq!(code, 200, "门面确认应 200：{dec2}");
    assert_eq!(dec2.get("status").and_then(|v| v.as_str()), Some("Confirmed"));

    // PR-T3：门面驳回路径（此前仅覆盖 confirm/approve；UI「驳回」按钮接线锚点）。
    let (code, pr3) = http_call(
        core,
        "POST",
        "/v1/trade/purchase-requests",
        Some(&serde_json::json!({
            "id": "T3",
            "pi_ref": "PI-T3",
            "items": [{"name": "阀杆", "quantity": 3.0, "unit": "台", "product_id": "PR-PROD"}],
            "total_amount": 1500.0,
            "currency": "CNY",
        })),
    )
    .await;
    assert_eq!(code, 200, "建 PR-T3 应 200：{pr3}");
    let (code, rej3) = http_call(
        core,
        "POST",
        "/v1/trade/approvals",
        Some(&serde_json::json!({
            "entity": "purchase_request", "id": "PR-T3", "outcome": "reject", "actor": "boss3",
            "note": "预算超标（门面驳回）",
        })),
    )
    .await;
    assert_eq!(code, 200, "门面 PR 驳回应 200：{rej3}");
    assert_eq!(
        rej3.get("status").and_then(|v| v.as_str()),
        Some("Rejected"),
        "PR 应驳回到 Rejected：{rej3}"
    );

    // ── 询价 INQ-A：create→send→quote×2→compare→award ──────────────
    let (code, a) = http_call(
        core,
        "POST",
        "/v1/trade/inquiries",
        Some(&inquiry_body("A", 3000.0)),
    )
    .await;
    assert_eq!(code, 200, "建 INQ-A 应 200：{a}");
    let (code, _) = http_call(core, "POST", "/v1/trade/inquiries/INQ-A/send", Some(&serde_json::json!({}))).await;
    assert_eq!(code, 200, "发 INQ-A 应 200");
    for (sid, sname, total, unit) in [("S1", "Alpha", 29000.0, 2900.0), ("S2", "Beta", 31000.0, 3100.0)] {
        let (code, q) = http_call(
            core,
            "POST",
            "/v1/trade/inquiries/INQ-A/quotes",
            Some(&quote_body(sid, sname, total, unit)),
        )
        .await;
        assert_eq!(code, 200, "报价应 200：{q}");
    }
    let (code, cmp) = http_call(core, "POST", "/v1/trade/inquiries/INQ-A/compare", Some(&serde_json::json!({}))).await;
    assert_eq!(code, 200, "比价应 200：{cmp}");
    assert_eq!(cmp.get("status").and_then(|v| v.as_str()), Some("Compared"));
    let (code, aw) = http_call(
        core,
        "POST",
        "/v1/trade/inquiries/INQ-A/award",
        Some(&serde_json::json!({"purchase_request_id": "PR-T1"})),
    )
    .await;
    assert_eq!(code, 200, "授单应 200：{aw}");
    assert_eq!(aw.get("status").and_then(|v| v.as_str()), Some("Awarded"));

    // ── 询价 INQ-B：create→quote×2→auto-award ─────────────────────
    let (code, b) = http_call(
        core,
        "POST",
        "/v1/trade/inquiries",
        Some(&inquiry_body("B", 3000.0)),
    )
    .await;
    assert_eq!(code, 200, "建 INQ-B 应 200：{b}");
    for (sid, sname, total, unit) in [("S1", "Alpha", 28000.0, 2800.0), ("S2", "Beta", 27000.0, 2700.0)] {
        let (code, q) = http_call(
            core,
            "POST",
            "/v1/trade/inquiries/INQ-B/quotes",
            Some(&quote_body(sid, sname, total, unit)),
        )
        .await;
        assert_eq!(code, 200, "报价应 200：{q}");
    }
    let (code, auto_aw) = http_call(
        core,
        "POST",
        "/v1/trade/inquiries/INQ-B/auto-award",
        Some(&serde_json::json!({"purchase_request_id": "PR-T2"})),
    )
    .await;
    assert_eq!(code, 200, "自动授单应 200：{auto_aw}");
    assert_eq!(auto_aw.get("status").and_then(|v| v.as_str()), Some("Awarded"));
    assert_eq!(
        auto_aw.get("winning_supplier_id").and_then(|v| v.as_str()),
        Some("S2"),
        "应授给最低价 S2：{auto_aw}"
    );

    // ── 询价 INQ-C：create→send→quote→new-round ───────────────────
    let (code, c) = http_call(
        core,
        "POST",
        "/v1/trade/inquiries",
        Some(&inquiry_body("C", 2000.0)),
    )
    .await;
    assert_eq!(code, 200, "建 INQ-C 应 200：{c}");
    let (code, _) = http_call(core, "POST", "/v1/trade/inquiries/INQ-C/send", Some(&serde_json::json!({}))).await;
    assert_eq!(code, 200, "发 INQ-C 应 200");
    let (code, _) = http_call(
        core,
        "POST",
        "/v1/trade/inquiries/INQ-C/quotes",
        Some(&quote_body("S1", "Alpha", 20000.0, 2000.0)),
    )
    .await;
    assert_eq!(code, 200, "报价应 200");
    let (code, round2) = http_call(core, "POST", "/v1/trade/inquiries/INQ-C/new-round", Some(&serde_json::json!({}))).await;
    assert_eq!(code, 200, "新轮次应 200：{round2}");
    assert_eq!(round2.get("round").and_then(|v| v.as_u64()), Some(2));

    // ── 询价 INQ-D：create→quote→compare（小额免比价）→award-to-supplier ──
    let (code, d) = http_call(
        core,
        "POST",
        "/v1/trade/inquiries",
        Some(&inquiry_body("D", 100.0)),
    )
    .await;
    assert_eq!(code, 200, "建 INQ-D 应 200：{d}");
    let (code, _) = http_call(
        core,
        "POST",
        "/v1/trade/inquiries/INQ-D/quotes",
        Some(&quote_body("S1", "Alpha", 1000.0, 100.0)),
    )
    .await;
    assert_eq!(code, 200, "报价应 200");
    let (code, cmp_d) = http_call(core, "POST", "/v1/trade/inquiries/INQ-D/compare", Some(&serde_json::json!({}))).await;
    assert_eq!(code, 200, "小额比价应 200：{cmp_d}");
    let (code, aw_d) = http_call(
        core,
        "POST",
        "/v1/trade/inquiries/INQ-D/award-to-supplier",
        Some(&serde_json::json!({"supplier_id": "S1"})),
    )
    .await;
    assert_eq!(code, 200, "指定授单应 200：{aw_d}");
    assert_eq!(aw_d.get("status").and_then(|v| v.as_str()), Some("Awarded"));

    // ── 货运单 + 收款单（PO 关联前置） ──────────────────────────────
    let (code, ship) = http_call(
        core,
        "POST",
        "/v1/trade/shipments",
        Some(&serde_json::json!({
            "deal_id": "deal-CT-A", "origin": "CNSHA", "destination": "DEHAM", "carrier": "MSC",
        })),
    )
    .await;
    assert_eq!(code, 200, "建货运单应 200：{ship}");
    let sid = ship
        .get("id")
        .and_then(|v| v.as_str())
        .expect("shipment id")
        .to_string();

    let (code, pay1) = http_call(
        core,
        "POST",
        "/v1/trade/contracts/CT-A/payments",
        Some(&serde_json::json!({"payment_type": "Deposit", "amount": 1000.0})),
    )
    .await;
    assert_eq!(code, 200, "记收款应 200：{pay1}");
    let pay1_id = pay1
        .get("payment_id")
        .and_then(|v| v.as_str())
        .expect("payment_id")
        .to_string();

    // ── PO-T1：create→send→confirm→receive（全收）→关联货/款 ────────
    let (code, po1) = http_call(
        core,
        "POST",
        "/v1/trade/purchase-orders",
        Some(&serde_json::json!({
            "id": "T1",
            "supplier_id": "S1",
            "supplier_name": "Alpha",
            "items": [{"name": "法兰阀", "quantity": 10.0, "unit": "台", "unit_price": 300.0, "product_id": "PO-PROD"}],
            "total_amount": 3000.0,
            "currency": "CNY",
        })),
    )
    .await;
    assert_eq!(code, 200, "建 PO 应 200：{po1}");
    assert_eq!(po1.get("id").and_then(|v| v.as_str()), Some("PO-T1"));
    let (code, _) = http_call(core, "POST", "/v1/trade/purchase-orders/PO-T1/send", Some(&serde_json::json!({}))).await;
    assert_eq!(code, 200, "发 PO 应 200");
    let (code, _) = http_call(core, "POST", "/v1/trade/purchase-orders/PO-T1/confirm", Some(&serde_json::json!({}))).await;
    assert_eq!(code, 200, "确认 PO 应 200");
    let (code, recv) = http_call(
        core,
        "POST",
        "/v1/trade/purchase-orders/PO-T1/receive",
        Some(&serde_json::json!({"item_index": 0, "received_quantity": 10.0})),
    )
    .await;
    assert_eq!(code, 200, "收货应 200：{recv}");
    assert_eq!(recv.get("status").and_then(|v| v.as_str()), Some("Received"));
    let (code, as_ship) = http_call(
        core,
        "POST",
        "/v1/trade/purchase-orders/PO-T1/associate-shipment",
        Some(&serde_json::json!({"shipment_id": sid})),
    )
    .await;
    assert_eq!(code, 200, "关联货运应 200：{as_ship}");
    // 读回硬验证：关联落库（此前 handler 参数反序 ⇒ 恒 400；修后读回 purchase_order_id）。
    let (code, ship_after) = http_call(core, "GET", &format!("/v1/trade/shipments/{sid}"), None).await;
    assert_eq!(code, 200, "读货运单应 200：{ship_after}");
    assert_eq!(
        ship_after.get("purchase_order_id").and_then(|v| v.as_str()),
        Some("PO-T1"),
        "货运单应读回关联 PO-T1：{ship_after}"
    );
    let (code, as_pay) = http_call(
        core,
        "POST",
        "/v1/trade/purchase-orders/PO-T1/associate-payment",
        Some(&serde_json::json!({"payment_id": pay1_id})),
    )
    .await;
    assert_eq!(code, 200, "关联收款应 200：{as_pay}");
    // 读回硬验证：合同收款列表可见 purchase_order_id=PO-T1。
    let (code, pays) = http_call(core, "GET", "/v1/trade/contracts/CT-A/payments", None).await;
    assert_eq!(code, 200, "读收款列表应 200：{pays}");
    let linked = pays
        .get("items")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .find(|p| p.get("payment_id").and_then(|v| v.as_str()) == Some(pay1_id.as_str()))
        })
        .and_then(|p| {
            p.get("purchase_order_id")
                .and_then(|v| v.as_str())
                .map(str::to_string)
        });
    assert_eq!(linked.as_deref(), Some("PO-T1"), "收款单应读回关联 PO-T1：{pays}");

    // ── 负路径：不存在的 PO 不得悬挂关联 / 不得留痕 ─────────────────
    let (code, neg_ship) = http_call(
        core,
        "POST",
        "/v1/trade/purchase-orders/PO-NOPE/associate-shipment",
        Some(&serde_json::json!({"shipment_id": sid})),
    )
    .await;
    assert_eq!(code, 400, "不存在 PO 的货运关联应 400：{neg_ship}");
    assert!(
        neg_ship
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .contains("not found"),
        "应报 PO 不存在：{neg_ship}"
    );
    let (code, ship_neg) = http_call(core, "GET", &format!("/v1/trade/shipments/{sid}"), None).await;
    assert_eq!(code, 200, "读货运单应 200：{ship_neg}");
    assert_eq!(
        ship_neg.get("purchase_order_id").and_then(|v| v.as_str()),
        Some("PO-T1"),
        "失败关联不得改写既有链接：{ship_neg}"
    );
    let (code, neg_pay) = http_call(
        core,
        "POST",
        "/v1/trade/purchase-orders/PO-NOPE/associate-payment",
        Some(&serde_json::json!({"payment_id": pay1_id})),
    )
    .await;
    assert_eq!(code, 400, "不存在 PO 的收款关联应 400：{neg_pay}");
    let (code, nope_audit) = http_call(core, "GET", "/v1/trade/audit?entity_id=PO-NOPE", None).await;
    assert_eq!(code, 200, "过滤应 200：{nope_audit}");
    assert_eq!(
        nope_audit
            .get("items")
            .and_then(|v| v.as_array())
            .map(|a| a.len()),
        Some(0),
        "失败关联不得留痕：{nope_audit}"
    );

    // ── PO-T2：create→cancel ───────────────────────────────────────
    let (code, po2) = http_call(
        core,
        "POST",
        "/v1/trade/purchase-orders",
        Some(&serde_json::json!({
            "id": "T2",
            "supplier_id": "S2",
            "items": [{"name": "阀座", "quantity": 3.0, "unit_price": 100.0}],
            "total_amount": 300.0,
        })),
    )
    .await;
    assert_eq!(code, 200, "建 PO-T2 应 200：{po2}");
    let (code, cancel) = http_call(core, "POST", "/v1/trade/purchase-orders/PO-T2/cancel", Some(&serde_json::json!({}))).await;
    assert_eq!(code, 200, "取消应 200：{cancel}");
    assert_eq!(cancel.get("status").and_then(|v| v.as_str()), Some("Cancelled"));

    // ── 收款闭环：record→verify→paid（域端点）＋ 门面推进第二条 ─────
    let (code, v1) = http_call(core, "POST", &format!("/v1/trade/payments/{pay1_id}/verify"), Some(&serde_json::json!({}))).await;
    assert_eq!(code, 200, "复核应 200：{v1}");
    let (code, p1) = http_call(core, "POST", &format!("/v1/trade/payments/{pay1_id}/paid"), Some(&serde_json::json!({}))).await;
    assert_eq!(code, 200, "到账应 200：{p1}");

    let (code, pay3) = http_call(
        core,
        "POST",
        "/v1/trade/contracts/CT-C/payments",
        Some(&serde_json::json!({"payment_type": "Deposit", "amount": 700.0})),
    )
    .await;
    assert_eq!(code, 200, "记收款应 200：{pay3}");
    let pay3_id = pay3
        .get("payment_id")
        .and_then(|v| v.as_str())
        .expect("payment_id")
        .to_string();
    for outcome in ["verify", "paid"] {
        let (code, body) = http_call(
            core,
            "POST",
            "/v1/trade/approvals",
            Some(&serde_json::json!({
                "entity": "payment", "id": pay3_id, "outcome": outcome, "actor": "cfo",
            })),
        )
        .await;
        assert_eq!(code, 200, "门面收款 {outcome} 应 200：{body}");
    }

    // ── 供应商准入 ×3（端点批准/端点驳回/门面批准） ─────────────────
    let (code, onb1) = http_call(
        core,
        "POST",
        "/v1/trade/suppliers/onboarding",
        Some(&onboarding_body("Alpha GmbH", "buyer1")),
    )
    .await;
    assert_eq!(code, 200, "准入提交应 200：{onb1}");
    let onb1_id = onb1
        .get("id")
        .and_then(|v| v.as_str())
        .expect("onboarding id")
        .to_string();
    let (code, _) = http_call(
        core,
        "POST",
        &format!("/v1/trade/suppliers/onboarding/{onb1_id}/approve"),
        Some(&serde_json::json!({"decided_by": "gm"})),
    )
    .await;
    assert_eq!(code, 200, "准入批准应 200");

    let (code, onb2) = http_call(
        core,
        "POST",
        "/v1/trade/suppliers/onboarding",
        Some(&onboarding_body("Beta Werke", "buyer1")),
    )
    .await;
    assert_eq!(code, 200, "准入提交应 200：{onb2}");
    let onb2_id = onb2
        .get("id")
        .and_then(|v| v.as_str())
        .expect("onboarding id")
        .to_string();
    let (code, _) = http_call(
        core,
        "POST",
        &format!("/v1/trade/suppliers/onboarding/{onb2_id}/reject"),
        Some(&serde_json::json!({"decided_by": "gm", "rejection_reason": "资质不全"})),
    )
    .await;
    assert_eq!(code, 200, "准入驳回应 200");

    let (code, onb3) = http_call(
        core,
        "POST",
        "/v1/trade/suppliers/onboarding",
        Some(&onboarding_body("Gamma Metals", "buyer2")),
    )
    .await;
    assert_eq!(code, 200, "准入提交应 200：{onb3}");
    let onb3_id = onb3
        .get("id")
        .and_then(|v| v.as_str())
        .expect("onboarding id")
        .to_string();
    let (code, onb3_ok) = http_call(
        core,
        "POST",
        "/v1/trade/approvals",
        Some(&serde_json::json!({
            "entity": "supplier_onboarding", "id": onb3_id, "outcome": "approve", "actor": "gm2",
        })),
    )
    .await;
    assert_eq!(code, 200, "门面准入批准应 200：{onb3_ok}");

    // 准入 ×4：门面驳回路径（reason 留痕；此前仅覆盖 approve）。
    let (code, onb4) = http_call(
        core,
        "POST",
        "/v1/trade/suppliers/onboarding",
        Some(&onboarding_body("Delta Alloys", "buyer3")),
    )
    .await;
    assert_eq!(code, 200, "准入提交应 200：{onb4}");
    let onb4_id = onb4
        .get("id")
        .and_then(|v| v.as_str())
        .expect("onboarding id")
        .to_string();
    let (code, onb4_rej) = http_call(
        core,
        "POST",
        "/v1/trade/approvals",
        Some(&serde_json::json!({
            "entity": "supplier_onboarding", "id": onb4_id, "outcome": "reject", "actor": "gm3",
            "reason": "资质不全（门面驳回）",
        })),
    )
    .await;
    assert_eq!(code, 200, "门面准入驳回应 200：{onb4_rej}");
    assert_eq!(
        onb4_rej.get("status").and_then(|v| v.as_str()),
        Some("Rejected"),
        "准入应驳回到 Rejected：{onb4_rej}"
    );
    assert_eq!(
        onb4_rej.get("rejection_reason").and_then(|v| v.as_str()),
        Some("资质不全（门面驳回）"),
        "驳回原因应留痕：{onb4_rej}"
    );

    // ── auto-pr：补货建议 → 自动 PR（审计 actor=system） ────────────
    let (code, auto_pr) = http_call(
        core,
        "POST",
        "/v1/trade/procurement/auto-pr",
        Some(&serde_json::json!({})),
    )
    .await;
    assert_eq!(code, 200, "auto-pr 应 200：{auto_pr}");
    assert!(
        auto_pr
            .get("suggestions_total")
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
            >= 1,
        "应至少 1 条补货建议：{auto_pr}"
    );
    let planned = auto_pr
        .get("planned")
        .and_then(|v| v.as_array())
        .expect("planned");
    assert!(
        planned
            .iter()
            .any(|p| p.get("applied").and_then(|v| v.as_bool()) == Some(true)),
        "应至少 1 单自动 PR 落库：{auto_pr}"
    );

    // ── 批 IV 扩展写域：客户/订单/物流/合同/进化 审计留痕 ────────────────
    let (code, cust) = http_call(
        core,
        "POST",
        "/v1/trade/customers",
        Some(&serde_json::json!({
            "company_name": "E2E 客户甲",
            "country": "DE",
            "owner_id": "e2e-owner",
        })),
    )
    .await;
    assert_eq!(code, 200, "建客户应 200：{cust}");
    let customer_id = cust
        .get("id")
        .and_then(|v| v.as_str())
        .expect("客户 id")
        .to_string();

    let (code, contact) = http_call(
        core,
        "POST",
        &format!("/v1/trade/customers/{customer_id}/contacts"),
        Some(&serde_json::json!({"name": "张三", "title": "采购经理"})),
    )
    .await;
    assert_eq!(code, 200, "加联系人应 200：{contact}");

    let (code, inter) = http_call(
        core,
        "POST",
        &format!("/v1/trade/customers/{customer_id}/interactions"),
        Some(&serde_json::json!({"type": "Email", "summary": "批 IV 留痕"})),
    )
    .await;
    assert_eq!(code, 200, "记互动应 200：{inter}");

    let (code, ord) = http_call(
        core,
        "POST",
        "/v1/trade/orders",
        Some(&serde_json::json!({"id": "ORD-E2E-1"})),
    )
    .await;
    assert_eq!(code, 200, "建订单应 200：{ord}");

    let (code, shp) = http_call(
        core,
        "POST",
        "/v1/trade/shipments",
        Some(&serde_json::json!({"id": "E2E-1", "origin": "CNSHA", "destination": "DEHAM"})),
    )
    .await;
    assert_eq!(code, 200, "建货运单应 200：{shp}");
    let e2e_ship_id = shp
        .get("id")
        .and_then(|v| v.as_str())
        .expect("货运单 id")
        .to_string();
    assert_eq!(e2e_ship_id, "SHP-E2E-1", "货运单 id 应为 SHP-E2E-1：{shp}");

    let (code, ev) = http_call(
        core,
        "POST",
        &format!("/v1/trade/shipments/{e2e_ship_id}/events"),
        Some(&serde_json::json!({"event_type": "Departed", "location": "CNSHA"})),
    )
    .await;
    assert_eq!(code, 200, "追加物流事件应 200：{ev}");

    let (code, cancel_resp) = http_call(
        core,
        "POST",
        &format!("/v1/trade/shipments/{e2e_ship_id}/cancel"),
        None,
    )
    .await;
    assert_eq!(code, 200, "取消货运单应 200：{cancel_resp}");

    // 合同审批：批 V 拆键修复后空清单不判定 ⇒ risk=0、置信 1.0 ⇒ AutoApproved（仍批）。
    let (code, ap) = http_call(
        core,
        "POST",
        "/v1/trade/contracts/approve",
        Some(&serde_json::json!({
            "contract_id": "CT-E2E-1",
            "seller": "SellerCo",
            "buyer": "BuyerCo",
            "price": 60000.0,
            "payment_terms": "T/T 30% deposit, 70% before shipment",
            "approver": "e2e-approver",
        })),
    )
    .await;
    assert_eq!(code, 200, "合同审批应 200：{ap}");
    let deal_id = ap
        .get("deal_id")
        .and_then(|v| v.as_str())
        .expect("deal id")
        .to_string();

    // 进化执行：execute 判据 = format!("deal-{deal.id}")（deal.id 由 contract_id 确定性派生）。
    let proposal_id = format!("deal-{deal_id}");
    let (code, exe) = http_call(
        core,
        "POST",
        "/v1/trade/evolution/execute",
        Some(&serde_json::json!({
            "id": proposal_id,
            "success": true,
            "minutes": 30,
        })),
    )
    .await;
    assert_eq!(code, 200, "进化执行应 200：{exe}");

    // ── 审计断言 ───────────────────────────────────────────────────
    let (code, audit) = http_call(core, "GET", "/v1/trade/audit?limit=500", None).await;
    assert_eq!(code, 200, "审计列表应 200：{audit}");
    let total = audit
        .get("total")
        .and_then(|v| v.as_u64())
        .expect("total");
    assert!(total >= 40, "审计应覆盖全链（≥40 条）：{total}");
    let tuples = audit_tuples(&audit);
    let want: [(&str, &str, &str); 39] = [
        ("purchase_request", "create", "api"),
        ("purchase_request", "confirm", "boss"),
        ("purchase_request", "confirm", "boss2"), // 门面
        ("purchase_request", "reject", "boss3"), // 门面驳回
        ("purchase_inquiry", "create", "api"),
        ("purchase_inquiry", "send", "api"),
        ("purchase_inquiry", "record_quote", "api"),
        ("purchase_inquiry", "compare", "api"),
        ("purchase_inquiry", "award", "api"),
        ("purchase_inquiry", "auto_award", "api"),
        ("purchase_inquiry", "new_round", "api"),
        ("purchase_inquiry", "award_to_supplier", "api"),
        ("purchase_order", "create", "api"),
        ("purchase_order", "send", "api"),
        ("purchase_order", "confirm", "api"),
        ("purchase_order", "receive", "api"),
        ("purchase_order", "cancel", "api"),
        ("purchase_order", "associate_shipment", "api"),
        ("purchase_order", "associate_payment", "api"),
        ("purchase_request", "auto_generate", "system"),
        ("supplier_onboarding", "create", "buyer1"),
        ("supplier_onboarding", "approve", "gm"),
        ("supplier_onboarding", "reject", "gm"),
        ("supplier_onboarding", "approve", "gm2"), // 门面
        ("supplier_onboarding", "reject", "gm3"), // 门面驳回
        ("supplier_onboarding", "create", "buyer2"), // 门面测试用的第三条准入
        ("payment", "record", "api"),
        ("payment", "verify", "api"),
        ("payment", "paid", "api"),
        ("payment", "verify", "cfo"), // 门面
        ("customer", "create", "api"),
        ("customer", "add_contact", "api"),
        ("customer", "record_interaction", "api"),
        ("order", "create", "api"),
        ("shipment", "create", "api"),
        ("shipment", "add_event", "api"),
        ("shipment", "cancel", "api"),
        ("contract", "approve", "api"),
        ("evolution", "execute", "api"),
    ];
    for w in want {
        assert!(
            tuples.contains(&(w.0.to_string(), w.1.to_string(), w.2.to_string())),
            "审计缺元组 {w:?}（共 {total} 条）"
        );
    }

    // 过滤：entity_type + actor 联用。
    let (code, filtered) = http_call(
        core,
        "GET",
        "/v1/trade/audit?entity_type=payment&actor=cfo",
        None,
    )
    .await;
    assert_eq!(code, 200, "过滤应 200：{filtered}");
    let items = filtered
        .get("items")
        .and_then(|v| v.as_array())
        .expect("items");
    assert_eq!(items.len(), 2, "cfo 仅门面两次推进：{filtered}");
    for it in items {
        assert_eq!(it.get("entity_type").and_then(|v| v.as_str()), Some("payment"));
        assert_eq!(it.get("actor").and_then(|v| v.as_str()), Some("cfo"));
    }

    // 过滤：entity_id=PR-T1 恰为该 PR 的 create+confirm 两条。
    let (code, by_id) = http_call(core, "GET", "/v1/trade/audit?entity_id=PR-T1", None).await;
    assert_eq!(code, 200, "过滤应 200：{by_id}");
    let items = by_id
        .get("items")
        .and_then(|v| v.as_array())
        .expect("items");
    assert_eq!(items.len(), 2, "PR-T1 恰两条审计：{by_id}");
    let actions: Vec<&str> = items
        .iter()
        .filter_map(|e| e.get("action").and_then(|v| v.as_str()))
        .collect();
    assert!(actions.contains(&"create") && actions.contains(&"confirm"));

    // 过滤：entity_id=<批 IV 客户 id> 恰为 客户 create+add_contact+record_interaction 三条。
    let (code, by_cust) = http_call(
        core,
        "GET",
        &format!("/v1/trade/audit?entity_id={customer_id}"),
        None,
    )
    .await;
    assert_eq!(code, 200, "过滤应 200：{by_cust}");
    let items = by_cust
        .get("items")
        .and_then(|v| v.as_array())
        .expect("items");
    assert_eq!(items.len(), 3, "客户面恰三条审计：{by_cust}");
    let cust_actions: Vec<&str> = items
        .iter()
        .filter_map(|e| e.get("action").and_then(|v| v.as_str()))
        .collect();
    assert!(
        cust_actions.contains(&"create")
            && cust_actions.contains(&"add_contact")
            && cust_actions.contains(&"record_interaction")
    );

    // 列表新→旧：id 严格降序。
    let all = audit
        .get("items")
        .and_then(|v| v.as_array())
        .expect("items");
    let ids: Vec<i64> = all
        .iter()
        .filter_map(|e| e.get("id").and_then(|v| v.as_i64()))
        .collect();
    assert!(ids.windows(2).all(|w| w[0] > w[1]), "列表须新→旧");

    // 全链校验：ok + entries 与列表 total 对账。
    let (code, verify) = http_call(core, "GET", "/v1/trade/audit/verify", None).await;
    assert_eq!(code, 200, "校验应 200：{verify}");
    assert_eq!(
        verify.get("ok").and_then(|v| v.as_bool()),
        Some(true),
        "链应一致：{verify}"
    );
    assert_eq!(
        verify.get("entries").and_then(|v| v.as_u64()),
        Some(total),
        "entries 应与列表 total 对账：{verify}"
    );
}
