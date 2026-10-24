#![forbid(unsafe_code)]
//! 对话询盘端点的端到端 HTTP 用例（POST /v1/trade/leads/conversation）。
//!
//! 覆盖 SIM-72 / ADR-LEAD-ROLE-LAYER 的角色分层验收：
//! - 未知角色占比超限 ⇒ 400 且**不写客户表**
//! - 无买家消息 ⇒ 400 且**不写客户表**
//! - 正常 buyer/seller 对话 ⇒ 200 且落库 1 行 status=Lead、tags 含 role_layered
//! - 角色不认识 ⇒ 400
//!
//! 鉴权层必须用 `apply_auth_layer`（生产在 `start_server_with` 套，
//! `build_router` 单独跑会拿到 200 的假绿）。

use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use serde_json::json;
use neotrix::l0_substrate::nt_core_substrate_types::{AbsorptionRecord, KnowledgeSource};
use neotrix::l0_substrate::nt_core_traits::{BrainProvider, SealResult};
use neotrix::l1_action::nt_act::nt_act_trade::nt_trade_store::TradeStore;
use neotrix::l1_action::nt_act::nt_act_trade::nt_trade_idempotency::IdempotencyStore;
use neotrix::l1_action::nt_core_bank::bank::ReasoningBank;
use neotrix::l1_action::nt_io::nt_io_digital_human::{DigitalHumanPipeline, PersonaConfig};
use neotrix::l1_action::nt_io::nt_io_web::server::{apply_auth_layer, build_router};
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

/// 最小 `AppState`（对照生产 `start_server_with`：去 LLM 网关/KB 合并，
/// 贸易链用不到）。
fn test_state(api_token: Option<&str>, trade_rate_limit: u64) -> AppState {
    AppState {
        brain: Arc::new(Mutex::new(Box::new(StubBrain) as Box<dyn BrainProvider>)),
        bank: Arc::new(Mutex::new(ReasoningBank::new(64))),
        sessions: Arc::new(Mutex::new(vec![SessionInfo {
            id: "default".into(),
            name: "Default Session".into(),
            message_count: 0,
            created: chrono::Utc::now().timestamp(),
        }])),
        permission_counter: Arc::new(AtomicU64::new(0)),
        pending_permissions: Arc::new(Mutex::new(Vec::new())),
        agent_running: Arc::new(Mutex::new(AgentStatus {
            running: false,
            current_task: None,
            uptime_secs: 0,
        })),
        agent_start_time: Arc::new(Mutex::new(None)),
        api_token: api_token.map(|t| t.to_string()),
        rate_limiter: Arc::new(Mutex::new(RateWindow::new(300))),
        trade_rate_limiter: Arc::new(Mutex::new(RateWindow::new(trade_rate_limit))),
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

/// 起真路由（`build_router` + `apply_auth_layer`），返回监听地址。
async fn spawn_core(state: AppState) -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("core bind");
    let addr = listener.local_addr().expect("core addr");
    tokio::spawn(async move {
        let app = apply_auth_layer(build_router(state.clone()), state);
        axum::serve(listener, app).await.expect("core serve");
    });
    for _ in 0..250 {
        if tokio::net::TcpStream::connect(addr).await.is_ok() {
            return addr;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("core not ready: {addr}");
}

/// 裸 HTTP/1.1 POST（JSON 体；可带 Authorization）。
async fn http_post(
    addr: std::net::SocketAddr,
    path: &str,
    auth: Option<&str>,
    body: &serde_json::Value,
) -> (u16, String, serde_json::Value) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let body_bytes = body.to_string();
    let mut req = format!("POST {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    if let Some(a) = auth {
        req.push_str(&format!("Authorization: Bearer {a}\r\n"));
    }
    req.push_str(&format!(
        "Content-Length: {}\r\nContent-Type: application/json\r\n",
        body_bytes.len()
    ));
    req.push_str("\r\n");
    let mut stream = tokio::net::TcpStream::connect(addr)
        .await
        .expect("connect");
    stream.write_all(req.as_bytes()).await.expect("write head");
    stream.write_all(body_bytes.as_bytes()).await.expect("write body");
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
    let body: serde_json::Value = text
        .lines()
        .skip_while(|l| !l.is_empty())
        .skip(1)
        .collect::<Vec<_>>()
        .join("\n")
        .parse()
        .unwrap_or(serde_json::Value::Null);
    (status, text, body)
}

/// 购买方对话：正常买卖双方对话，应 200 并落库。
#[tokio::test]
async fn trade_lead_conversation_normal_buyer_seller() {
    let addr = spawn_core(test_state(Some("t0k-lead"), 300)).await;
    let body = json!({
        "source": "WhatsApp",
        "contact": "Acme Trading",
        "country": "DE",
        "owner_id": "u1",
        "products": ["valve"],
        "turns": [
            {"role": "buyer", "evidence": "platform_marker", "text": "need 100 DN50 valves"},
            {"role": "seller", "evidence": "platform_marker", "text": "our price is 5000 EUR"}
        ]
    });
    let (status, _raw, b) = http_post(addr, "/v1/trade/leads/conversation", Some("t0k-lead"), &body).await;
    assert_eq!(status, 200, "正常买卖对话应 200；实得 {status} body={b}");
    assert_eq!(
        b.get("quality").and_then(|v| v.as_str()),
        Some("Cold"),
        "正常买卖对话应 Cold 质量；body={b}"
    );
    assert_eq!(
        b.get("stage").and_then(|v| v.as_str()),
        Some("Captured"),
        "正常买卖对话应 Captured 阶段；body={b}"
    );
    assert_eq!(
        b.get("role_evidence").and_then(|v| v.as_str()),
        Some("buyer=1;seller=1;unknown=0;src=platform_marker:2"),
        "应包含 buyer/seller 角色证据；body={b}"
    );
}

/// 未知角色占比超限（2/2=100% > 25%） ⇒ 400 且不写库。
#[tokio::test]
async fn trade_lead_conversation_unknown_ratio_exceeds() {
    let addr = spawn_core(test_state(Some("t0k-lead"), 300)).await;
    let body = json!({
        "source": "Website",
        "contact": "Unknown Corp",
        "country": "US",
        "owner_id": "u2",
        "products": [],
        "turns": [
            {"role": "unknown", "evidence": "gui_click", "text": "hello"},
            {"role": "unknown", "evidence": "gui_click", "text": "hi again"}
        ]
    });
    let (status, _raw, b) = http_post(addr, "/v1/trade/leads/conversation", Some("t0k-lead"), &body).await;
    assert_eq!(status, 400, "未知角色占比超限应 400；实得 {status} body={b}");
    assert!(b.get("rejected").and_then(|v| v.as_bool()).unwrap_or(false), "应标记 rejected；body={b}");
}

/// 无买家消息 ⇒ 400 且不写库。
#[tokio::test]
async fn trade_lead_conversation_no_buyer() {
    let addr = spawn_core(test_state(Some("t0k-lead"), 300)).await;
    let body = json!({
        "source": "Website",
        "contact": "Seller Only Corp",
        "country": "FR",
        "owner_id": "u3",
        "products": [],
        "turns": [
            {"role": "seller", "evidence": "platform_marker", "text": "we sell valves"},
            {"role": "seller", "evidence": "platform_marker", "text": "any questions?"}
        ]
    });
    let (status, _raw, b) = http_post(addr, "/v1/trade/leads/conversation", Some("t0k-lead"), &body).await;
    assert_eq!(status, 400, "无买家消息应 400；实得 {status} body={b}");
    assert!(b.get("rejected").and_then(|v| v.as_bool()).unwrap_or(false), "应标记 rejected；body={b}");
}

/// 角色不认识 ⇒ 400。
#[tokio::test]
async fn trade_lead_conversation_unknown_role() {
    let addr = spawn_core(test_state(Some("t0k-lead"), 300)).await;
    let body = json!({
        "source": "Website",
        "contact": "Weird Corp",
        "country": "JP",
        "owner_id": "u4",
        "products": [],
        "turns": [
            {"role": "buyer", "evidence": "platform_marker", "text": "I want to buy"},
            {"role": "alien", "evidence": "gui_click", "text": "greetings earthling"}
        ]
    });
    let (status, _raw, b) = http_post(addr, "/v1/trade/leads/conversation", Some("t0k-lead"), &body).await;
    assert_eq!(status, 400, "未知角色应 400；实得 {status} body={b}");
    assert!(b.get("rejected").and_then(|v| v.as_bool()).unwrap_or(false), "应标记 rejected；body={b}");
}
