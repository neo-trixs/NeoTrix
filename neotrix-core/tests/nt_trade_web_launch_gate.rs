#![forbid(unsafe_code)]
//! 贸易面**三个上线阻断**的端到端 HTTP 判据（2026-10-20 裁决 R7）。
//!
//! 本文件只覆盖**能在端到端层判定**的两条：
//! - **AUTH-01** 贸易面鉴权 **fail-closed**：未配置 token ⇒ 503；配了而缺失/错误 ⇒ 401；
//!   正确 token ⇒ 放行（不 401/503）。同时钉住 `/api/*` 的旧行为**不变**（未配 token 仍放行）。
//! - **SEC-05** 贸易面**独立**限流：超阈 ⇒ 429 且带 `Retry-After`。
//!
//! **DUR-01（生产库内存态）不在本文件**：库模式由 `NEOTRIX_TRADE_DB` 在**生产构造**
//! （`start_server_with`）里读，本文件自建 `AppState` ⇒ 读不到该 env ⇒ 该条由
//! `nt_io_web::server` 的纯函数单测（`trade_db_mode`）覆盖，**不假装这里能测**。
//!
//! 起真路由（`build_router` + 最小 `AppState`，stub 脑、无模型无钥），
//! 裸 HTTP/1.1 调用（无额外依赖；读到对端 close）。

use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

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

/// 最小 `AppState`（对照生产 `start_server_with`：去 LLM 网关/KB 合并，贸易链用不到）。
///
/// `api_token` / `trade_rate_limit` 由用例给 ⇒ 同一份脚手架覆盖多种上线配置。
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
        permission_counter: Arc::new(AtomicU64::new(1)),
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

/// 起真路由（临时端口），返回监听地址。
async fn spawn_core(state: AppState) -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("core bind");
    let addr = listener.local_addr().expect("core addr");
    tokio::spawn(async move {
        // 必须走**生产的同一接线点**（`apply_auth_layer`）：本文件第一版直接用
        // `build_router(state)` ⇒ 鉴权层根本没挂 ⇒ 实测拿到 200（假绿）。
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

/// 裸 HTTP/1.1 GET（无额外依赖；读到对端 close）。
///
/// 返回 `(状态码, 响应头原文, JSON 体)`：`Authorization` 头可传（`Some("Bearer x")`）。
async fn http_get(
    addr: std::net::SocketAddr,
    path: &str,
    auth: Option<&str>,
) -> (u16, String, serde_json::Value) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    if let Some(a) = auth {
        req.push_str(&format!("Authorization: {a}\r\n"));
    }
    req.push_str("\r\n");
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
    let start = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
        .unwrap_or(buf.len());
    let json: serde_json::Value =
        serde_json::from_slice(&buf[start..]).unwrap_or(serde_json::Value::Null);
    (status, text, json)
}

/// 裸 HTTP/1.1 POST（JSON 体；可带 `Authorization` 与 `Idempotency-Key`）。
///
/// 返回 `(状态码, 响应头原文, JSON 体)`。
async fn http_post(
    addr: std::net::SocketAddr,
    path: &str,
    auth: Option<&str>,
    idem_key: Option<&str>,
    body: &serde_json::Value,
) -> (u16, String, serde_json::Value) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let body_bytes = body.to_string();
    let mut req = format!("POST {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    if let Some(a) = auth {
        req.push_str(&format!("Authorization: {a}\r\n"));
    }
    if let Some(k) = idem_key {
        req.push_str(&format!("Idempotency-Key: {k}\r\n"));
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
    stream
        .write_all(body_bytes.as_bytes())
        .await
        .expect("write body");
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
    let start = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
        .unwrap_or(buf.len());
    let json: serde_json::Value =
        serde_json::from_slice(&buf[start..]).unwrap_or(serde_json::Value::Null);
    (status, text, json)
}

/// 响应头里是否含 `name: value`（大小写不敏感）。
fn header_has(raw: &str, name: &str, value: &str) -> bool {
    raw.to_ascii_lowercase()
        .contains(&format!("{}: {}", name.to_ascii_lowercase(), value.to_ascii_lowercase()))
}

/// AUTH-01a：贸易面**未配置 token ⇒ fail-closed（503）**。
///
/// 旧口径只认 `/api/` ⇒ `/v1/trade/*` 曾完全裸奔 ⇒ 这条是本轮修复的**核心判据**。
#[tokio::test]
async fn trade_surface_fails_closed_when_no_token_configured() {
    let addr = spawn_core(test_state(None, 300)).await;
    let (status, _raw, body) = http_get(addr, "/v1/trade/dashboard", None).await;
    assert_eq!(
        status, 503,
        "未配置 token ⇒ 贸易面必须拒（503），不得放行；body={body}"
    );
    assert_eq!(
        body.get("error").and_then(|v| v.as_str()),
        Some("trade_api_not_configured"),
        "503 须带可判别的 error 码；body={body}"
    );
}

/// AUTH-01b：配了 token ⇒ 缺失/错误 ⇒ 401；正确 ⇒ 放行（不 401/503）。
#[tokio::test]
async fn trade_surface_requires_matching_token() {
    let addr = spawn_core(test_state(Some("t0k"), 300)).await;
    let (status, _raw, body) = http_get(addr, "/v1/trade/dashboard", None).await;
    assert_eq!(status, 401, "缺 token ⇒ 401；body={body}");
    assert_eq!(
        body.get("error").and_then(|v| v.as_str()),
        Some("unauthorized")
    );

    let (status, _raw, body) = http_get(addr, "/v1/trade/dashboard", Some("Bearer wrong")).await;
    assert_eq!(status, 401, "错 token ⇒ 401；body={body}");

    let (status, _raw, _body) = http_get(addr, "/v1/trade/dashboard", Some("Bearer t0k")).await;
    assert!(
        status != 401 && status != 503,
        "正确 token ⇒ 放行（不得 401/503）；实得 {status}"
    );
}

/// AUTH-03：`/api/*` 的**旧行为不变**（未配置 token ⇒ 放行；本地开发默认开放）。
///
/// 贸易面 fail-closed **不得**顺手把 `/api/*` 也改成 fail-closed ⇒ 这条钉住边界。
#[tokio::test]
async fn api_surface_keeps_dev_open_mode() {
    let addr = spawn_core(test_state(None, 300)).await;
    let (status, _raw, _body) = http_get(addr, "/api/brain/stats", None).await;
    assert_ne!(
        status, 503,
        "`/api/*` 未配 token 时仍是放行（本地开发默认开放）——不得被贸易面策略误伤"
    );
}

/// SEC-05：贸易面**独立**限流 —— 超阈 ⇒ 429 且带 `Retry-After`。
///
/// 旧口径只对 `/api/` 计数 ⇒ 贸易面**无限流** ⇒ 这条是本轮修复的核心判据。
#[tokio::test]
async fn trade_surface_rate_limit_returns_429_with_retry_after() {
    let addr = spawn_core(test_state(Some("t0k"), 2)).await;
    // 前两次：放行（不得 429）
    for i in 0..2 {
        let (status, _raw, _body) =
            http_get(addr, "/v1/trade/dashboard", Some("Bearer t0k")).await;
        assert_ne!(status, 429, "第 {i} 次请求应在限阈内（不得 429）");
    }
    // 第三次：超阈 ⇒ 429 + Retry-After
    let (status, raw, body) = http_get(addr, "/v1/trade/dashboard", Some("Bearer t0k")).await;
    assert_eq!(status, 429, "超阈须 429；body={body}");
    assert!(
        raw.to_ascii_lowercase().contains("retry-after"),
        "429 须带 Retry-After 头；raw={raw}"
    );
    assert_eq!(
        body.get("scope").and_then(|v| v.as_str()),
        Some("trade"),
        "429 须标出限流作用域（trade vs api）⇒ 便于排障；body={body}"
    );
}

/// D4-1：同 key + **同**请求 ⇒ 第二次**重放**首次响应（不产生第二次业务写）。
///
/// 判据强度：两次响应体**完全相同**（客户 id 是 uuid ⇒ 若真写了两次，两次 id 必不同）。
#[tokio::test]
async fn trade_write_is_idempotent_for_same_key_and_body() {
    let addr = spawn_core(test_state(Some("t0k"), 300)).await;
    let body = serde_json::json!({"company_name": "ACME-IDEM", "country": "CN"});

    let (s1, raw1, b1) = http_post(
        addr,
        "/v1/trade/customers",
        Some("Bearer t0k"),
        Some("idem-key-1"),
        &body,
    )
    .await;
    assert!(s1 == 200 || s1 == 201, "首次应成功；实得 {s1} body={b1}");
    assert!(
        header_has(&raw1, "Idempotent-Replay", "false"),
        "首次不是重放（应带 Idempotent-Replay: false）；raw={raw1}"
    );

    let (s2, raw2, b2) = http_post(
        addr,
        "/v1/trade/customers",
        Some("Bearer t0k"),
        Some("idem-key-1"),
        &body,
    )
    .await;
    assert_eq!(s2, s1, "重放应与首次同状态；实得 {s2}");
    assert_eq!(b1, b2, "重放必须返回**首次**的响应体（不得产生第二个 uuid）");
    assert!(
        header_has(&raw2, "Idempotent-Replay", "true"),
        "第二次应标记为重放；raw={raw2}"
    );
}

/// D4-2：同 key + **异**请求 ⇒ 409（key 复用但载荷不同 ⇒ 拒绝，不静默覆盖）。
#[tokio::test]
async fn trade_write_conflicts_on_same_key_different_body() {
    let addr = spawn_core(test_state(Some("t0k"), 300)).await;
    let (s1, _raw, b1) = http_post(
        addr,
        "/v1/trade/customers",
        Some("Bearer t0k"),
        Some("idem-key-2"),
        &serde_json::json!({"company_name": "A", "country": "CN"}),
    )
    .await;
    assert!(s1 == 200 || s1 == 201, "首次应成功；实得 {s1} body={b1}");

    let (s2, _raw, b2) = http_post(
        addr,
        "/v1/trade/customers",
        Some("Bearer t0k"),
        Some("idem-key-2"),
        &serde_json::json!({"company_name": "B", "country": "CN"}),
    )
    .await;
    assert_eq!(s2, 409, "同 key 异载荷 ⇒ 409；实得 {s2} body={b2}");
    assert_eq!(
        b2.get("error").and_then(|v| v.as_str()),
        Some("idempotency_key_conflict"),
        "409 须带可判别 error 码；body={b2}"
    );
}

/// D4-3：**无** `Idempotency-Key` ⇒ 行为**完全不变**（不阻断、不加重放标记）。
#[tokio::test]
async fn trade_write_without_idempotency_key_is_unchanged() {
    let addr = spawn_core(test_state(Some("t0k"), 300)).await;
    let body = serde_json::json!({"company_name": "NO-IDEM", "country": "CN"});
    let (s1, raw1, _b1) = http_post(
        addr,
        "/v1/trade/customers",
        Some("Bearer t0k"),
        None,
        &body,
    )
    .await;
    assert!(s1 == 200 || s1 == 201, "无 key 请求应照常成功；实得 {s1}");
    assert!(
        !raw1.to_ascii_lowercase().contains("idempotent-replay"),
        "无 key ⇒ 不加重放标记（行为不变）；raw={raw1}"
    );
}

/// D4-4：**并发同键 ⇒ 只能建一单**（其余为重放或 `idempotency_in_flight` 的 409）。
///
/// 这是 D4 审计判据里的「20 并发同 key ⇒ 只 1 行」：**只读裁决 + 事后写回挡不住并发**
/// （两个同键请求可同时看到「无记录」⇒ 各建一单）⇒ 必须**原子占位**。
#[tokio::test]
async fn trade_write_concurrent_same_key_creates_only_one() {
    let addr = spawn_core(test_state(Some("t0k"), 300)).await;
    let body = serde_json::json!({"company_name": "RACE-IDEM", "country": "CN"});
    let mut tasks = Vec::new();
    for _ in 0..20 {
        let addr = addr;
        let body = body.clone();
        tasks.push(tokio::spawn(async move {
            http_post(
                addr,
                "/v1/trade/customers",
                Some("Bearer t0k"),
                Some("idem-race-key"),
                &body,
            )
            .await
        }));
    }
    let mut wrote = 0usize; // 真正发生业务写的次数（`Idempotent-Replay: false`）
    let mut replayed = 0usize; // 重放（`Idempotent-Replay: true`）
    let mut inflight = 0usize; // 并发中被拒（409 idempotency_in_flight）
    for t in tasks {
        let (status, raw, _body) = t.await.expect("join");
        if header_has(&raw, "Idempotent-Replay", "false") {
            wrote += 1;
        } else if header_has(&raw, "Idempotent-Replay", "true") {
            replayed += 1;
        } else if status == 409 && raw.contains("idempotency_in_flight") {
            inflight += 1;
        } else {
            panic!("意外响应：status={status} raw={raw}");
        }
    }
    assert_eq!(
        wrote, 1,
        "并发同键**必须只发生一次业务写**（wrote={wrote} replayed={replayed} inflight={inflight}）"
    );
    assert_eq!(
        wrote + replayed + inflight,
        20,
        "20 个请求都要有明确归宿（写/重放/并发拒绝），不得有静默放过"
    );
}
