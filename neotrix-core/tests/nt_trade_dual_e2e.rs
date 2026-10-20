#![forbid(unsafe_code)]
//! SIM-69 真双服穿透：core `nt_io_web` 实路由 + 实 `TradeStore`（内存）
//! 与 neobot 网关贸易代理的端到端 HTTP 链。
//!
//! 起两真服：core（`build_router` + 最小 `AppState`，stub 脑/小 bank，
//! 无模型无钥）与网关（`trade_api_base` 指 core）。断言全程走网关入口、
//! 落 core 实现：建档→查档→加联系人→查重→review→approve（执行落 Won 商机，
//! 重放幂等）→拒批 422→管道/看板。
//!
//! core→neobot 是允许的单向（neotrix-core 依赖 neotrix-neobot），
//! 反向（neobot 测 core）才是环——故此测试只能住 core 侧。
//! dashboard 引擎当前 store-blind（只断 200 + 键存在，不断商机反射）；
//! 管道视图按条计数（不保阶段），只断 `total_deals`。

use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use neotrix::l0_substrate::nt_core_substrate_types::{AbsorptionRecord, KnowledgeSource};
use neotrix::l0_substrate::nt_core_traits::{BrainProvider, SealResult};
use neotrix::l1_action::nt_core_bank::bank::ReasoningBank;
use neotrix::l1_action::nt_io::nt_io_digital_human::{DigitalHumanPipeline, PersonaConfig};
use neotrix::l1_action::nt_io::nt_io_web::{
    AgentStatus, AppState, RateWindow, SessionInfo,
};
use neotrix::l1_action::nt_io::nt_io_web::server::build_router;
use neotrix::l1_action::nt_act::nt_act_trade::nt_trade_store::TradeStore;
use neotrix::l1_action::nt_act::nt_act_trade::nt_trade_idempotency::IdempotencyStore;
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

/// 最小 `AppState`（对照 `start_server_with`：去 LLM 网关/KB 合并，
/// 贸易链用不到；其余字段同生产构造）。
fn test_state() -> AppState {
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
        trade_store: Some(Arc::new(Mutex::new(
            TradeStore::open_memory().expect("trade store"),
        ))),
    }
}

/// 起 core 实路由（临时端口），返回监听地址。
async fn spawn_core() -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("core bind");
    let addr = listener.local_addr().expect("core addr");
    tokio::spawn(async move {
        axum::serve(listener, build_router(test_state()))
            .await
            .expect("core serve");
    });
    assert!(wait_ready(addr).await, "core not ready: {addr}");
    addr
}

/// 起网关实服务（`trade_api_base` 指 core），返回监听地址。
async fn spawn_gateway(core_addr: std::net::SocketAddr) -> std::net::SocketAddr {
    let dir = std::env::temp_dir().join(format!("nt_dual_e2e_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tmpdir");
    let cfg = neotrix_neobot::NeobotConfig {
        data_dir: dir.clone(),
        workspace_dir: dir,
        ..Default::default()
    };
    // R12：探端口→drop→run_server 自绑 存在 TOCTOU 窗口（与 nt_shield 端口类偶发同族）；
    // 端口被抢占只表现为「未就绪」⇒ 换端口重试 ≤3 次兜底。
    for attempt in 1..=3 {
        let store = neotrix_neobot::open_store(&cfg).expect("neobot store");
        let probe = std::net::TcpListener::bind("127.0.0.1:0").expect("probe");
        let addr = probe.local_addr().expect("gw addr");
        drop(probe);
        tokio::spawn(neotrix_neobot::nt_gateway::run_server(
            neotrix_neobot::nt_gateway::GatewayConfig {
                addr: addr.to_string(),
                cfg: cfg.clone(),
                store,
                cost_gate: None,
                bearer_token: None,
                trade_api_base: Some(format!("http://{core_addr}")),
            },
        ));
        if wait_ready(addr).await {
            return addr;
        }
        eprintln!("gateway attempt {attempt}/3 not ready on {addr}; retrying");
    }
    panic!("gateway not ready after 3 attempts");
}

/// 就绪探测：返回是否就绪（R12：调用方持有重试语义，不再内部 panic）。
async fn wait_ready(addr: std::net::SocketAddr) -> bool {
    for _ in 0..250 {
        if tokio::net::TcpStream::connect(addr).await.is_ok() {
            return true;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    false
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

/// 裸文本抓取（HTML 页等非 JSON 响应；状态 + 原文）。
async fn http_text(addr: std::net::SocketAddr, path: &str) -> (u16, String) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    let mut stream = tokio::net::TcpStream::connect(addr)
        .await
        .expect("connect");
    stream.write_all(req.as_bytes()).await.expect("write");
    let mut buf = Vec::new();
    tokio::time::timeout(std::time::Duration::from_secs(10), stream.read_to_end(&mut buf))
        .await
        .expect("read timeout")
        .expect("read");
    let text = String::from_utf8_lossy(&buf).into_owned();
    let status: u16 = text
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .nth(1)
        .unwrap_or("0")
        .parse()
        .unwrap_or(0);
    let start = text
        .find("\r\n\r\n")
        .map(|i| i + 4)
        .unwrap_or(text.len());
    (status, text[start..].to_owned())
}

fn contract_body(contract_id: &str, payment_terms: &str, customer: &str) -> serde_json::Value {
    serde_json::json!({
        "contract_id": contract_id,
        "seller": "ACME Valves",
        "buyer": "BuyerCo",
        "price": 50000.0,
        "payment_terms": payment_terms,
        "min_deposit_ratio": 0.3,
        "customer": customer,
        "salesperson": "u1",
        "delivery_date": "2026-12-01",
        "approver": "boss",
    })
}

/// 全链路：网关进、core 出。任一跳断（代理错转/模板泄漏/执行未落库）即红。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn dual_全链路建档到批准执行() {
    let core_addr = spawn_core().await;
    let gw = spawn_gateway(core_addr).await;

    // 1. 建档。
    let (code, created) = http_call(
        gw,
        "POST",
        "/v1/trade/customers",
        Some(&serde_json::json!({
            "company_name": "ACME Valves",
            "country": "DE",
            "owner_id": "u1",
        })),
    )
    .await;
    assert_eq!(code, 200, "建档应 200：{created}");
    let cid = created
        .get("id")
        .and_then(|v| v.as_str())
        .expect("建档回 id");
    assert!(!cid.is_empty());

    // 2. 查档（列表 + `{id}` 明细双通道；后者验证参数路由实转发）。
    let (code, list) = http_call(
        gw,
        "GET",
        "/v1/trade/customers?name_keyword=ACME",
        None,
    )
    .await;
    assert_eq!(code, 200, "列表应 200：{list}");
    assert_eq!(list.get("total").and_then(|v| v.as_u64()), Some(1));
    let (code, one) = http_call(gw, "GET", &format!("/v1/trade/customers/{cid}"), None).await;
    assert_eq!(code, 200, "明细应 200：{one}");
    assert_eq!(
        one.get("company")
            .and_then(|c| c.get("name"))
            .and_then(|v| v.as_str()),
        Some("ACME Valves")
    );

    // 3. 加联系人（`{id}` POST 通道）。
    let (code, contact) = http_call(
        gw,
        "POST",
        &format!("/v1/trade/customers/{cid}/contacts"),
        Some(&serde_json::json!({"name": "Li", "emails": ["li@example.com"]})),
    )
    .await;
    assert_eq!(code, 200, "加联系人应 200：{contact}");
    assert_eq!(
        contact.get("customer_id").and_then(|v| v.as_str()),
        Some(cid)
    );

    // 4. 查重。
    let (code, dups) = http_call(
        gw,
        "GET",
        "/v1/trade/customers/duplicates?company=ACME%20Valves&country=DE",
        None,
    )
    .await;
    assert_eq!(code, 200, "查重应 200：{dups}");
    assert!(dups.get("total").and_then(|v| v.as_u64()).unwrap_or(0) >= 1);

    // 5. review 通过（30% 定金 ≥ 30% 下限；批 V 拆键后空清单不判定 ⇒ risk=0）。
    let good = contract_body("CT-001", "T/T 30% deposit, balance before shipment", cid);
    let (code, review) = http_call(gw, "POST", "/v1/trade/contracts/review", Some(&good)).await;
    assert_eq!(code, 200, "review 应 200：{review}");
    assert_eq!(review.get("approved").and_then(|v| v.as_bool()), Some(true));

    // 5b. 批准清单拆键（批 V）：非匹配清单 ⇒ +20 Major（risk=20）；匹配 ⇒ 无 payment_terms 发现。
    let mut bad = good.clone();
    bad["approved_payment_terms"] = serde_json::json!(["LC at sight"]);
    let (code, r_bad) = http_call(gw, "POST", "/v1/trade/contracts/review", Some(&bad)).await;
    assert_eq!(code, 200, "review(非匹配清单) 应 200：{r_bad}");
    assert_eq!(r_bad["risk_score"], serde_json::json!(20.0));
    assert!(
        r_bad
            .get("findings")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().any(|f| {
                f.get("clause").and_then(|c| c.as_str()) == Some("payment_terms")
            }))
            .unwrap_or(false),
        "非匹配清单应含 payment_terms 发现：{r_bad}"
    );
    let mut ok = good.clone();
    ok["approved_payment_terms"] = serde_json::json!(["T/T 30% deposit"]);
    let (code, r_ok) = http_call(gw, "POST", "/v1/trade/contracts/review", Some(&ok)).await;
    assert_eq!(code, 200, "review(匹配清单) 应 200：{r_ok}");
    assert_eq!(r_ok["risk_score"], serde_json::json!(0.0));
    assert!(
        !r_ok
            .get("findings")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().any(|f| {
                f.get("clause").and_then(|c| c.as_str()) == Some("payment_terms")
            }))
            .unwrap_or(true),
        "匹配清单不应含 payment_terms 发现：{r_ok}"
    );

    // 6. approve 执行落 Won 商机；重放同 deal_id（幂等）。
    let (code, exec1) = http_call(gw, "POST", "/v1/trade/contracts/approve", Some(&good)).await;
    assert_eq!(code, 200, "approve 应 200：{exec1}");
    assert_eq!(exec1.get("approved").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(
        exec1.get("deal_id").and_then(|v| v.as_str()),
        Some("deal-CT-001")
    );
    let (code, exec2) = http_call(gw, "POST", "/v1/trade/contracts/approve", Some(&good)).await;
    assert_eq!(code, 200, "重放应 200：{exec2}");
    assert_eq!(
        exec2.get("deal_id").and_then(|v| v.as_str()),
        Some("deal-CT-001")
    );

    // 7. 管道按条计数看到执行落子。
    let (code, pipe) = http_call(gw, "GET", "/v1/trade/pipeline", None).await;
    assert_eq!(code, 200, "管道应 200：{pipe}");
    assert_eq!(
        pipe.get("total_deals").and_then(|v| v.as_u64()),
        Some(1)
    );

    // 8. 看板 200（引擎 store-blind，只断形状）。
    let (code, dash) = http_call(gw, "GET", "/v1/trade/dashboard", None).await;
    assert_eq!(code, 200, "看板应 200：{dash}");
    assert!(dash.get("kpi_summary").is_some(), "看板须带 kpi_summary");

    // 9. AQL 方案（SIM-70 熔炼表值：GII × 2400 → K/125/7/8）。
    let (code, plan) = http_call(
        gw,
        "POST",
        "/v1/trade/inspections/plan",
        Some(&serde_json::json!({"lot_qty": 2400})),
    )
    .await;
    assert_eq!(code, 200, "抽样方案应 200：{plan}");
    assert_eq!(plan.get("code_letter").and_then(|v| v.as_str()), Some("K"));
    assert_eq!(plan.get("sample_size").and_then(|v| v.as_u64()), Some(125));
    assert_eq!(plan.get("accept").and_then(|v| v.as_u64()), Some(7));
    // 档外 AQL 拒绝（不猜档）。
    let (code, bad) = http_call(
        gw,
        "POST",
        "/v1/trade/inspections/plan",
        Some(&serde_json::json!({"lot_qty": 2400, "aql": 3.0})),
    )
    .await;
    assert_eq!(code, 400, "档外 AQL 应 400：{bad}");

    // 10. 港口检索（UN/LOCODE 事实）。
    let (code, ports) = http_call(gw, "GET", "/v1/trade/logistics/ports?q=hamburg", None).await;
    assert_eq!(code, 200, "港口应 200：{ports}");
    let items = ports.get("items").and_then(|v| v.as_array()).expect("items");
    assert!(items.iter().any(|p| p.get("locode").and_then(|v| v.as_str()) == Some("DEHAM")));

    // 11. 贸易控制台页直出（core 直服；网关只代理 API，不代理页面）。
    let (code, page) = http_text(core_addr, "/trade").await;
    assert_eq!(code, 200, "控制台页应 200");
    assert!(page.contains("贸易控制台"), "页须带标题");
    assert!(page.contains("/v1/trade/contracts/approve"), "页须接线批准端点");
    assert!(page.contains("/v1/trade/contracts/"), "页须接线收款端点");

    // 12. 货运生命周期（SIM-71 事件溯源）：建单→离港→交付→终态拒收→取消语义。
    let (code, ship) = http_call(
        gw,
        "POST",
        "/v1/trade/shipments",
        Some(&serde_json::json!({
            "deal_id": "deal-CT-001",
            "origin": "CNSHA",
            "destination": "DEHAM",
            "carrier": "MSC",
        })),
    )
    .await;
    assert_eq!(code, 200, "建单应 200：{ship}");
    let sid = ship.get("id").and_then(|v| v.as_str()).expect("单 id");
    assert_eq!(ship.get("status").and_then(|v| v.as_str()), Some("Created"));
    for (ev, want) in [("Departed", "InTransit"), ("Delivered", "Delivered")] {
        let (code,st) = http_call(
            gw, "POST", &format!("/v1/trade/shipments/{sid}/events"),
            Some(&serde_json::json!({"event_type": ev, "location": "port"})),
        ).await;
        assert_eq!(code, 200, "事件应 200：{st}");
        assert_eq!(st.get("status").and_then(|v| v.as_str()), Some(want));
    }
    // 终态后追加拒绝。
    let (code, denied) = http_call(
        gw, "POST", &format!("/v1/trade/shipments/{sid}/events"),
        Some(&serde_json::json!({"event_type": "Arrived", "location": "X"})),
    ).await;
    assert_eq!(code, 400, "终态追加应 400：{denied}");
    // 已交付不可取消；看板物流数反射。
    let (code, cancel_denied) = http_call(gw, "POST", &format!("/v1/trade/shipments/{sid}/cancel"), Some(&serde_json::json!({}))).await;
    assert_eq!(code, 400, "已交付取消应 400：{cancel_denied}");
    let (code, dash2) = http_call(gw, "GET", "/v1/trade/dashboard", None).await;
    assert_eq!(code, 200);
    assert_eq!(
        dash2.get("logistics_metrics").and_then(|v| v.get("total_shipments")).and_then(|v| v.as_u64()),
        Some(1),
        "看板物流总数应反射：{dash2}"
    );

    // 13. 收款闭环（SIM-72）：记录→复核→到账→试算；直跳拒绝。
    let (code, pay) = http_call(
        gw, "POST", "/v1/trade/contracts/CT-001/payments",
        Some(&serde_json::json!({"payment_type": "Deposit", "amount": 15000.0})),
    ).await;
    assert_eq!(code, 200, "记收款应 200：{pay}");
    let pid = pay.get("payment_id").and_then(|v| v.as_str()).expect("payment_id");
    assert_eq!(pay.get("status").and_then(|v| v.as_str()), Some("Received"));
    // Received→Paid 直跳拒绝。
    let (code, jump) = http_call(gw, "POST", &format!("/v1/trade/payments/{pid}/paid"), Some(&serde_json::json!({}))).await;
    assert_eq!(code, 400, "直跳应 400：{jump}");
    let (code, v) = http_call(gw, "POST", &format!("/v1/trade/payments/{pid}/verify"), Some(&serde_json::json!({}))).await;
    assert_eq!(code, 200, "复核应 200：{v}");
    let (code, p) = http_call(gw, "POST", &format!("/v1/trade/payments/{pid}/paid"), Some(&serde_json::json!({}))).await;
    assert_eq!(code, 200, "到账应 200：{p}");
    assert_eq!(p.get("status").and_then(|v| v.as_str()), Some("Paid"));
    // 零金额拒收（引擎复核门）。
    let (code, zero) = http_call(
        gw, "POST", "/v1/trade/contracts/CT-001/payments",
        Some(&serde_json::json!({"payment_type": "Balance", "amount": 0.0})),
    ).await;
    assert_eq!(code, 400, "零金额应 400：{zero}");
    // 结算试算：已收 15000，欠 35000，结汇 108000 CNY。
    let (code, settle) = http_call(
        gw, "POST", "/v1/trade/contracts/CT-001/settlement/preview",
        Some(&serde_json::json!({"expected_total": 50000.0, "fx_rate": 7.2})),
    ).await;
    assert_eq!(code, 200, "试算应 200：{settle}");
    assert_eq!(settle.get("collected").and_then(|v| v.as_f64()), Some(15000.0));
    assert_eq!(settle.get("outstanding").and_then(|v| v.as_f64()), Some(35000.0));
    assert_eq!(settle.get("settled_cny").and_then(|v| v.as_f64()), Some(108000.0));
}

/// 拒批路径：10% 定金 < 30% 下限 ⇒ Critical ⇒ 422 且不写库。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn dual_拒批422且不执行() {
    let core_addr = spawn_core().await;
    let gw = spawn_gateway(core_addr).await;

    let bad = contract_body("CT-BAD", "T/T 10% deposit, balance before shipment", "");
    let (code, denied) = http_call(gw, "POST", "/v1/trade/contracts/approve", Some(&bad)).await;
    assert_eq!(code, 422, "拒批应 422：{denied}");
    assert_eq!(
        denied.get("approved").and_then(|v| v.as_bool()),
        Some(false)
    );

    // 库里没有 deal-CT-BAD：管道仍空。
    let (code, pipe) = http_call(gw, "GET", "/v1/trade/pipeline", None).await;
    assert_eq!(code, 200, "管道应 200：{pipe}");
    assert_eq!(
        pipe.get("total_deals").and_then(|v| v.as_u64()),
        Some(0)
    );
}
