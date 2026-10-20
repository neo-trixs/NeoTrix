#![forbid(unsafe_code)]
//! P1-1 库存水位写路径端到端：HTTP 设置补货点 → 建议引擎非空 → auto-pr 落单（闭环）。
//!
//! 口径：与 `nt_trade_audit_e2e` 同底座（core `build_router` + 内存 `TradeStore` +
//! stub 脑），测试先种「只差水位」的库存夹具：
//! `current_stock=4 / safety_stock=10 / avg_daily_sales=2 / lead_time_days=7 / reorder_point=0`
//! —— 水位 0 时建议引擎诚实空态（4 > 0 不触发）；随后**只经 HTTP** 写入水位 8，断言：
//! ① `GET /v1/trade/inventory` 台账可见且水位初值 0；
//! ② 写前 `GET .../replenishment` total=0（诚实空态不伪造建议）；
//! ③ `POST .../reorder-point` 200，水位 8 落盘、库存量不动；
//! ④ 写后建议 total≥1 且推荐量 > 0（= 2×7 + 10 − 4，水位是最后一块拼图）；
//! ⑤ auto-pr dry_run 计划含该品（applied=false）→ 真跑 applied=true → PR 列表可见；
//! ⑥ 审计链含 (inventory, set_reorder_point, api)（R10 写路径留痕）；
//! ⑦ 边界：负水位 400 / 缺行 404 / 水位持久化复核。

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

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn 水位写路径_建议引擎_自动采购闭环() {
    let store = Arc::new(Mutex::new(TradeStore::open_memory().expect("trade store")));
    // 夹具：只差水位 —— 其余参数齐备，reorder_point=0 时 4 > 0 不触发（诚实空态）。
    {
        let mut g = store.lock().expect("store lock");
        g.upsert_inventory(&Inventory {
            product_id: "WATER-PROD".into(),
            product_name: "水位阀".into(),
            spec: Some("DN80".into()),
            unit: Some("台".into()),
            current_stock: 4.0,
            safety_stock: 10.0,
            reorder_point: 0.0,
            avg_daily_sales: 2.0,
            lead_time_days: 7,
            last_updated: 0,
        })
        .expect("seed inventory");
    }
    let core = spawn_core(Arc::clone(&store)).await;

    // ① 台账列表：可见且水位初值 0。
    let (code, list) = http_call(core, "GET", "/v1/trade/inventory", None).await;
    assert_eq!(code, 200, "库存列表应 200：{list}");
    assert_eq!(list.get("total").and_then(|v| v.as_u64()), Some(1), "应 1 行：{list}");
    let row = list["items"]
        .as_array()
        .and_then(|a| a.first())
        .expect("row");
    assert_eq!(row.get("reorder_point").and_then(|v| v.as_f64()), Some(0.0));

    // ② 写前：建议诚实空态（4 > 0 不触发，不伪造建议）。
    let (code, before) = http_call(core, "GET", "/v1/trade/inventory/replenishment", None).await;
    assert_eq!(code, 200, "建议应 200：{before}");
    assert_eq!(
        before.get("total").and_then(|v| v.as_u64()),
        Some(0),
        "水位 0 时不应伪造建议：{before}"
    );

    // ③ 写水位：8 → 200；库存量不动。
    let (code, set) = http_call(
        core,
        "POST",
        "/v1/trade/inventory/WATER-PROD/reorder-point",
        Some(&serde_json::json!({"reorder_point": 8.0})),
    )
    .await;
    assert_eq!(code, 200, "写水位应 200：{set}");
    assert_eq!(set["inventory"]["reorder_point"].as_f64(), Some(8.0), "水位响应应 8：{set}");
    assert_eq!(
        set["inventory"]["current_stock"].as_f64(),
        Some(4.0),
        "改水位不动库存量：{set}"
    );

    // ④ 写后：建议非空（推荐量 = 2×7 + 10 − 4 = 20 > 0）。
    let (code, after) = http_call(core, "GET", "/v1/trade/inventory/replenishment", None).await;
    assert_eq!(code, 200, "建议应 200：{after}");
    let total = after.get("total").and_then(|v| v.as_u64()).unwrap_or(0);
    assert!(total >= 1, "写水位后应有建议：{after}");
    let rec = after["items"]
        .as_array()
        .and_then(|a| {
            a.iter()
                .find(|r| r.get("product_id").and_then(|v| v.as_str()) == Some("WATER-PROD"))
        })
        .expect("WATER-PROD 建议在场");
    assert!(
        rec.get("recommended_qty").and_then(|v| v.as_f64()).unwrap_or(0.0) > 0.0,
        "推荐量应 > 0：{rec}"
    );

    // ⑤ auto-pr：dry_run 计划 → 真跑落单 → PR 列表可见。
    let (code, plan) = http_call(
        core,
        "POST",
        "/v1/trade/procurement/auto-pr",
        Some(&serde_json::json!({"dry_run": true})),
    )
    .await;
    assert_eq!(code, 200, "dry_run 应 200：{plan}");
    assert!(
        plan.get("suggestions_total").and_then(|v| v.as_u64()).unwrap_or(0) >= 1,
        "dry_run 应见建议：{plan}"
    );
    let planned = plan["planned"].as_array().cloned().unwrap_or_default();
    let item = planned
        .iter()
        .find(|p| p.get("product_id").and_then(|v| v.as_str()) == Some("WATER-PROD"));
    assert!(item.is_some(), "计划应含 WATER-PROD：{plan}");
    assert_eq!(
        item.and_then(|p| p.get("applied")).and_then(|v| v.as_bool()),
        Some(false),
        "dry_run 不应落单：{plan}"
    );

    let (code, applied) = http_call(
        core,
        "POST",
        "/v1/trade/procurement/auto-pr",
        Some(&serde_json::json!({"dry_run": false})),
    )
    .await;
    assert_eq!(code, 200, "真跑应 200：{applied}");
    let planned = applied["planned"].as_array().cloned().unwrap_or_default();
    let item = planned
        .iter()
        .find(|p| p.get("product_id").and_then(|v| v.as_str()) == Some("WATER-PROD"));
    assert_eq!(
        item.and_then(|p| p.get("applied")).and_then(|v| v.as_bool()),
        Some(true),
        "真跑应落单：{applied}"
    );

    let (code, prs) = http_call(core, "GET", "/v1/trade/purchase-requests", None).await;
    assert_eq!(code, 200, "PR 列表应 200：{prs}");
    assert!(
        prs.get("total").and_then(|v| v.as_u64()).unwrap_or(0) >= 1,
        "自动采购应产生 PR：{prs}"
    );

    // ⑥ 审计链留痕（R10：写路径必须过 audit_or_warn）。
    let (code, audit) = http_call(core, "GET", "/v1/trade/audit", None).await;
    assert_eq!(code, 200, "审计列表应 200：{audit}");
    let tuples = audit_tuples(&audit);
    assert!(
        tuples.contains(&(
            "inventory".to_string(),
            "set_reorder_point".to_string(),
            "api".to_string()
        )),
        "审计链应含 (inventory, set_reorder_point, api)：{tuples:?}"
    );

    // ⑦ 边界：负水位 400 / 缺行 404 / 水位持久化复核。
    let (code, neg) = http_call(
        core,
        "POST",
        "/v1/trade/inventory/WATER-PROD/reorder-point",
        Some(&serde_json::json!({"reorder_point": -1.0})),
    )
    .await;
    assert_eq!(code, 400, "负水位应 400：{neg}");
    let (code, missing) = http_call(
        core,
        "POST",
        "/v1/trade/inventory/NO-SUCH/reorder-point",
        Some(&serde_json::json!({"reorder_point": 5.0})),
    )
    .await;
    assert_eq!(code, 404, "缺行应 404：{missing}");
    let (_, final_list) = http_call(core, "GET", "/v1/trade/inventory", None).await;
    let row = final_list["items"]
        .as_array()
        .and_then(|a| a.first())
        .expect("row");
    assert_eq!(
        row.get("reorder_point").and_then(|v| v.as_f64()),
        Some(8.0),
        "水位应持久化 8：{final_list}"
    );
}
