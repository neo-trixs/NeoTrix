use axum::{
    extract::{DefaultBodyLimit, Request},
    http::StatusCode,
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Router,
};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use super::{api, nt_api_leads, AgentStatus, AppState, SessionInfo};

const FRONTEND_HTML: &str = include_str!("frontend.html");

/// OpenAPI 3.0 规范 — 单一事实源在 docs/7-REFERENCE/openapi.yaml (R-P83),
/// 构建期嵌入, 服务端 /openapi.yaml 直接提供 (不再只有静态文档)。
/// SIM-73：贸易面 24 条路径如实登记（方法+一句话；`openapi_lists_all_trade_routes`
/// 钉住漂移——加路由不加文档即红）。
const OPENAPI_YAML: &str = r#"openapi: "3.0.3"
info:
  title: NeoTrix API
  version: "0.21.0"
paths:
  /v1/trade/customers:
    get:
      summary: Query customers by name/country/grade/status
    post:
      summary: Create customer profile (company+source+salesperson)
  /v1/trade/customers/{id}:
    get:
      summary: Get single customer record
  /v1/trade/customers/duplicates:
    get:
      summary: Duplicate check by company name+country
  /v1/trade/customers/{id}/contacts:
    post:
      summary: Add contact to customer
  /v1/trade/customers/{id}/interactions:
    post:
      summary: Record a customer interaction
  /v1/trade/pipeline:
    get:
      summary: Sales pipeline view
  /v1/trade/dashboard:
    get:
      summary: Comprehensive dashboard (empty state honest, no fake zeros)
  /v1/trade/quotes:
    post:
      summary: Quote negotiation execution
  /v1/trade/contracts/review:
    post:
      summary: Contract compliance review (with disposition review gate)
  /v1/trade/contracts/approve:
    post:
      summary: Contract approval execution (review first, not executed without approval)
  /v1/trade/inspections/plan:
    post:
      summary: AQL sampling plan (batch+level+AQL->sample size/Ac/Re)
  /v1/trade/logistics/ports:
    get:
      summary: Port master data lookup (UN/LOCODE)
  /v1/trade/shipments:
    get:
      summary: List shipments (status optional filter)
    post:
      summary: Create shipment (empty event = Created)
  /v1/trade/shipments/{id}:
    get:
      summary: Get shipment (with inferred status and event history)
  /v1/trade/shipments/{id}/events:
    post:
      summary: Add shipment event (terminal state rejection)
  /v1/trade/shipments/{id}/cancel:
    post:
      summary: Cancel shipment (delivered/repeated cancellation rejected)
  /v1/trade/contracts/{id}/payments:
    get:
      summary: List contract payments
    post:
      summary: Record payment (engine review, Critical rejected)
  /v1/trade/payments:
    get:
      summary: List all payments (global, optional contract_id filter)
  /v1/trade/payments/{id}/verify:
    post:
      summary: Payment verification (Received->Verified)
  /v1/trade/payments/{id}/paid:
    post:
      summary: Payment payment received (Verified->Paid)
  /v1/trade/contracts/{id}/settlement/preview:
    post:
      summary: Settlement estimate (pure calculation, no persistence, exchange rate caller provided)
  /v1/trade/full_cycle/execute:
    post:
      summary: Foreign trade full cycle execution (17 phases, returns lessons_learned / knowledge_updates)
  /v1/trade/evolution/proposals:
    get:
      summary: Generate trade evolution proposals (based on existing deals/payments/shipments)
  /v1/trade/evolution/execute:
    post:
      summary: Execute specified evolution proposal (update deal/payment status)
  /v1/trade/evolution/feedback:
    post:
      summary: Submit execution feedback, update scoring weights
  /v1/trade/purchase-requests:
    get:
      summary: List purchase requests (step9 queue, status optional filter)
    post:
      summary: Submit purchase request (step8, PI-consistent)
  /v1/trade/purchase-requests/{id}:
    get:
      summary: Get purchase request (decisions + derived approval tier)
  /v1/trade/purchase-requests/{id}/decide:
    post:
      summary: Confirm/reject purchase request (step9, Submitted only)
  /v1/trade/procurement/strategy-feedback:
    post:
      summary: 采购策略执行反馈（P1-3 进化引擎自演进）
  /v1/trade/orders:
    get:
      summary: 列订单（status 可选过滤）
    post:
      summary: 创建订单（Draft 状态）
  /v1/trade/orders/{id}:
    get:
      summary: 取订单明细
  /v1/trade/purchase-orders:
    get:
      summary: List purchase orders (optional status filter)
    post:
      summary: Create purchase order (Draft)
  /v1/trade/purchase-orders/{id}:
    get:
      summary: Get purchase order
  /v1/trade/purchase-orders/{id}/send:
    post:
      summary: Send purchase order (Draft → Sent)
  /v1/trade/purchase-orders/{id}/confirm:
    post:
      summary: Confirm purchase order (Sent → Confirmed)
  /v1/trade/purchase-orders/{id}/receive:
    post:
      summary: Receive purchase order items
  /v1/trade/purchase-orders/{id}/cancel:
    post:
      summary: Cancel purchase order
  /v1/trade/purchase-orders/{id}/associate-shipment:
    post:
      summary: Associate shipment with purchase order (P2-3)
  /v1/trade/purchase-orders/{id}/associate-payment:
    post:
      summary: Associate payment with purchase order (P2-3)
  /v1/trade/inquiries:
    get:
      summary: List purchase inquiries (optional status filter)
    post:
      summary: Create purchase inquiry (Draft, step1)
  /v1/trade/inquiries/{id}:
    get:
      summary: Get purchase inquiry
  /v1/trade/inquiries/{id}/send:
    post:
      summary: Send inquiry (Draft → Sent)
  /v1/trade/inquiries/{id}/quotes:
    post:
      summary: Record supplier quote (Sent/Quoted → Quoted)
  /v1/trade/inquiries/{id}/compare:
    post:
      summary: Compare quotes (Quoted → Compared, comparison threshold 20k)
  /v1/trade/inquiries/{id}/award:
    post:
      summary: Award inquiry (Compared → Awarded, write PR ID)
  /v1/trade/inquiries/{id}/auto-award:
    post:
      summary: Auto compare + award (P1-2), triggers supplier onboarding if new
  /v1/trade/inquiries/{id}/new-round:
    post:
      summary: Start a new bidding round (P2-1, round+1, clears quotes)
  /v1/trade/inquiries/{id}/award-to-supplier:
    post:
      summary: Award inquiry to a specific supplier (P2-1)
  /v1/trade/inventory:
    get:
      summary: List inventory ledger rows (stock & water level; read-only)
  /v1/trade/inventory/{product_id}/reorder-point:
    post:
      summary: Set manual reorder water level on an inventory row (P1-1 trigger param)
  /v1/trade/inventory/replenishment:
    get:
      summary: Smart replenishment suggestions (P1-1)
  /v1/trade/procurement/cost-report:
    get:
      summary: Procurement cost & payable estimate by supplier/currency (P2-4)
  /v1/trade/procurement/auto-pr:
    post:
      summary: Auto-generate purchase requests from replenishment suggestions (inventory->PR, idempotent, dry_run preview)
  /v1/trade/approvals/pending:
    get:
      summary: Pending approval queue (P3-1, PR/onboarding/payments aggregated with tier routing, read-only)
  /v1/trade/procurement/cost-trend:
    get:
      summary: Monthly procurement cost trend by currency (P3-4, ?months=N default 6, read-only)
  /v1/trade/approvals:
    post:
      summary: Unified approval action facade (P3-1, PR decide / onboarding approve-reject / payment verify-paid)
  /v1/trade/audit:
    get:
      summary: Trade audit log with hash chain (P3-3, filters entity_type/entity_id/actor/limit)
  /v1/trade/audit/verify:
    get:
      summary: Verify trade audit hash chain integrity (P3-3, detects tamper/deletion/insertion/reorder)
  /v1/trade/suppliers/onboarding:
    get:
      summary: List supplier onboarding requests (optional status filter, P2-3)
    post:
      summary: Submit supplier onboarding request (P2-3, step9 GM approval)
  /v1/trade/suppliers/onboarding/{id}:
    get:
      summary: Get supplier onboarding request (P2-3)
  /v1/trade/suppliers/onboarding/{id}/approve:
    post:
      summary: Approve supplier onboarding (P2-3, GM decision)
  /v1/trade/suppliers/onboarding/{id}/reject:
    post:
      summary: Reject supplier onboarding (P2-3, GM decision with reason)
"#;

pub async fn handle_frontend() -> impl IntoResponse {
    Html(FRONTEND_HTML)
}

/// 服务端提供 OpenAPI 规范 (YAML, 与 docs 单一事实源同源嵌入)。
/// 对应 release-checklist "5.3 API 参考" 缺口: 此前无 /openapi.json 或 Swagger UI。
pub async fn handle_openapi() -> impl IntoResponse {
    axum::response::Response::builder()
        .header("Content-Type", "application/yaml; charset=utf-8")
        .header("Cache-Control", "no-cache")
        .body(axum::body::Body::from(OPENAPI_YAML))
        .unwrap_or_else(|e| {
            axum::response::Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(axum::body::Body::from(format!("failed to serve spec: {e}")))
                .expect("static error response body is infallible")
        })
}

pub async fn not_found_handler() -> impl IntoResponse {
    (
        axum::http::StatusCode::NOT_FOUND,
        axum::response::Json(serde_json::json!({
            "error": "not_found",
            "message": "Endpoint not found"
        })),
    )
}

/// 贸易面路径前缀（2026-10-20 裁决 R7：上线三阻断之「贸易面未鉴权 / 无限流」）。
pub const TRADE_PATH_PREFIX: &str = "/v1/trade/";

/// 是否属**受保护**路径（需鉴权 + 计入限流）。
///
/// `/api/*` 一律受保护；贸易面 `/v1/trade/*` 一律受保护（**旧口径只认 `/api/` ⇒ 贸易面裸奔**）。
pub fn is_protected_path(path: &str) -> bool {
    path.starts_with("/api/") || path.starts_with(TRADE_PATH_PREFIX)
}

/// 贸易面鉴权裁决（纯函数 ⇒ 可单测；中间件只做 HTTP 形状转换）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeAuth {
    /// 放行。
    Allow,
    /// token 缺失或错误 ⇒ 401。
    Unauthorized,
    /// **未配置** token ⇒ 503（fail-closed：贸易面不许「忘配即裸奔」）。
    NotConfigured,
}

/// 贸易面鉴权裁决：`expected` = 已配置 token（`None` = 未配置），`provided` = 调用方带来的 token。
pub fn trade_auth_decision(expected: Option<&str>, provided: &str) -> TradeAuth {
    match expected {
        Some(exp) if provided == exp => TradeAuth::Allow,
        Some(_) => TradeAuth::Unauthorized,
        None => TradeAuth::NotConfigured,
    }
}

/// 限流作用域（纯函数）：`/v1/trade/*` ⇒ 贸易面**独立**窗；`/api/*` ⇒ 全局窗；其余 ⇒ 不限流。
pub fn rate_limit_scope(path: &str) -> Option<&'static str> {
    if path.starts_with(TRADE_PATH_PREFIX) {
        Some("trade")
    } else if path.starts_with("/api/") {
        Some("api")
    } else {
        None
    }
}

/// 贸易库模式（纯函数）：文件库（生产） vs 内存库（本地开发）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TradeDbMode {
    /// 持久库（`NEOTRIX_TRADE_DB` 指向文件）。
    File(String),
    /// 内存库（**数据不落盘**，仅限本地开发）。
    Memory,
}

/// 贸易库模式判定：`env_value` = `NEOTRIX_TRADE_DB` 的值（`None`/空白 ⇒ 内存库）。
pub fn trade_db_mode(env_value: Option<&str>) -> TradeDbMode {
    match env_value.map(str::trim) {
        Some(p) if !p.is_empty() => TradeDbMode::File(p.to_string()),
        _ => TradeDbMode::Memory,
    }
}

/// 幂等库路径解析（纯函数）：显式 `NEOTRIX_TRADE_IDEMPOTENCY_DB` 优先；
/// 否则由 `NEOTRIX_TRADE_DB` 派生**兄弟文件** `<贸易库>.idem`（⇒ 生产持久，且**不改**贸易库 schema）；
/// 两者都没配 ⇒ `None`（⇒ 内存库 + 日志明说「不持久」）。
pub fn idempotency_db_path(
    explicit: Option<&str>,
    trade_db: Option<&str>,
) -> Option<String> {
    if let Some(p) = explicit.map(str::trim).filter(|p| !p.is_empty()) {
        return Some(p.to_string());
    }
    trade_db
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| format!("{p}.idem"))
}

/// 对（合并后的）完整 router 套鉴权层。
///
/// **生产与测试必须走同一个入口** —— 2026-10-20 实测教训：本窗第一版端到端判据
/// 直接用 `build_router(state)` 起服 ⇒ **拿到 200**（鉴权层根本没挂上）⇒
/// 差点把「假绿」当成「阻断已闭」。⇒ 故把「套鉴权层」抽成公开函数，
/// 生产（`start_server_with`）与判据测试**共用**，杜绝「测试自己接线、生产没接」。
///
/// 必须在 merge（KB/EWHR 路由）**之后**套用 —— axum 的 `route_layer` 只作用于
/// 当前 router 的路由，先套再 merge 会导致 merge 进来的路由无鉴权（C-1 修复）。
pub fn apply_auth_layer(app: axum::Router, state: AppState) -> axum::Router {
    app.route_layer(middleware::from_fn_with_state(state, auth_middleware))
}

/// API Token 认证中间件 (F1)。
/// 只保护 `/api/*` 路径 — `/` (前端 UI)、`/openapi.yaml`、`/chat`、`/ws` 保持公开。
/// 未配置 NEOTRIX_API_TOKEN 时直接放行 (本地开发默认开放, 不破坏现有 API 消费者)。
///
/// 2026-10-20（裁决 R7）：**贸易面 `/v1/trade/*` 不再走「未配置即放行」** ——
/// 它是业务数据面（客户/报价/订单/付款），fail-closed：未配 token ⇒ 503，配错 ⇒ 401。
async fn auth_middleware(
    axum::extract::State(state): axum::extract::State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path();
    let provided_token = req
        .headers()
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .strip_prefix("Bearer ")
        .unwrap_or("");
    if path.starts_with("/api/") {
        if let Some(expected) = &state.api_token {
            if provided_token != expected {
                return (StatusCode::UNAUTHORIZED, axum::response::Json(serde_json::json!({
                    "error": "unauthorized",
                    "message": "Invalid or missing API token. Provide via Authorization: Bearer <token>"
                }))).into_response();
            }
        }
    } else if path.starts_with(TRADE_PATH_PREFIX) {
        // 2026-10-20（裁决 R7：上线三阻断之「贸易面未鉴权」）：
        // 贸易面此前**完全绕过鉴权**（旧判定只认 `/api/`）⇒ 未鉴权即可读写客户/报价/订单。
        // 本分支 **fail-closed**：未配置 token ⇒ 503（拒），配了 token 而没带/带错 ⇒ 401。
        // 不与 `/api/` 的「未配置 token 即放行」同律 —— 贸易面是**业务数据面**，
        // 「忘配 token ⇒ 裸奔」不能算本地开发模式。
        match trade_auth_decision(state.api_token.as_deref(), provided_token) {
            TradeAuth::Allow => {}
            TradeAuth::Unauthorized => {
                return (StatusCode::UNAUTHORIZED, axum::response::Json(serde_json::json!({
                    "error": "unauthorized",
                    "message": "Trade API requires Authorization: Bearer <token>"
                }))).into_response();
            }
            TradeAuth::NotConfigured => {
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    axum::response::Json(serde_json::json!({
                        "error": "trade_api_not_configured",
                        "message": "Trade API is disabled: configure NEOTRIX_API_TOKEN to enable /v1/trade/*"
                    })),
                )
                    .into_response();
            }
        }
    }
    next.run(req).await
}

/// 全局固定窗口限流中间件 (F2, release-checklist 8.6)。
/// 只对 `/api/*` 计数, 超出 `NEOTRIX_RATE_LIMIT_PER_MIN` (默认 60) 返回 429。
async fn rate_limit_middleware(
    axum::extract::State(state): axum::extract::State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path();
    // 贸易面独立窗（2026-10-20 裁决 R7：上线三阻断之「无限流」）：
    // 旧口径只对 `/api/` 计数 ⇒ 贸易面**无限流**。
    let scope = rate_limit_scope(path);
    let (limiter, label) = match scope {
        Some("trade") => (&state.trade_rate_limiter, "trade"),
        Some(_) => (&state.rate_limiter, "api"),
        None => (&state.rate_limiter, ""), // 非受保护路径：不限流（保持旧行为）
    };
    if !label.is_empty() {
        let allowed = limiter.lock().unwrap_or_else(|e| e.into_inner()).allow();
        if !allowed {
            // 429 带 `Retry-After`（固定窗 60s ⇒ 告诉对端何时再试）
            let mut resp = axum::response::Json(serde_json::json!({
                "error": "rate_limited",
                "message": "Too many requests, please retry later",
                "scope": label,
            }))
            .into_response();
            resp.headers_mut()
                .insert("retry-after", axum::http::HeaderValue::from_static("60"));
            return (StatusCode::TOO_MANY_REQUESTS, resp).into_response();
        }
    }
    next.run(req).await
}

/// 幂等键头名（HTTP 惯例；`Idempotency-Key`）。
pub const IDEMPOTENCY_KEY_HEADER: &str = "Idempotency-Key";
/// 幂等重放标记头（响应里出现 ⇒ 本次是**重放**，未产生新的业务写）。
pub const IDEMPOTENT_REPLAY_HEADER: &str = "Idempotent-Replay";
/// 幂等中间件允许缓冲的请求体上限（1 MiB）—— 缓冲只为算请求哈希 + 转发。
const IDEMPOTENCY_MAX_BODY: usize = 1024 * 1024;

/// 幂等键是否值得处理（空/空白 ⇒ 不处理，**行为不变**）。
pub fn idempotency_key_of(req: &Request) -> Option<String> {
    req.headers()
        .get(IDEMPOTENCY_KEY_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// 贸易面**写请求**的幂等中间件（2026-10-20 建议 8 / D4）。
///
/// **语义（与 `audit_or_warn` 是前后两层，不是同一层）**：
/// - 幂等裁决发生在**业务写之前**（拦截层）：重放 ⇒ **不产生第二次业务写**，
///   也不产生第二条审计（审计是业务写成功后的追加层）；
/// - 无 `Idempotency-Key` 头 ⇒ **完全放行**（行为不变，不阻断既有消费者）；
/// - 同 key + **同**请求（method+path+body 哈希相同）⇒ **重放**首次响应；
/// - 同 key + **异**请求 ⇒ **409**（key 复用但请求不同 ⇒ 拒绝，不静默覆盖）。
///
/// 幂等存储故障 ⇒ **fail-closed 503**（放行等于允许重复写 ⇒ 与幂等语义相反）。
/// 只对**贸易面 POST** 生效（GET 天然幂等；其它面不改行为）。
async fn trade_idempotency_middleware(
    axum::extract::State(state): axum::extract::State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    let method = req.method().as_str().to_string();
    if !path.starts_with(TRADE_PATH_PREFIX) || method != "POST" {
        return next.run(req).await;
    }
    let Some(key) = idempotency_key_of(&req) else {
        return next.run(req).await;
    };

    // 缓冲请求体（只为算哈希 + 转发；转发时用同一份字节，不丢 body）。
    let (parts, body) = req.into_parts();
    let bytes = match axum::body::to_bytes(body, IDEMPOTENCY_MAX_BODY).await {
        Ok(b) => b,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                axum::response::Json(serde_json::json!({
                    "error": "idempotency_body_unreadable",
                    "message": format!("cannot buffer request body for idempotency: {e}")
                })),
            )
                .into_response();
        }
    };
    let hash = crate::l1_action::nt_act::nt_act_trade::nt_trade_idempotency::request_hash(
        &method, &path, &bytes,
    );

    // 裁决（业务写之前）—— `reserve` 是**原子占位**，不是只读查：
    // 只读查 + 事后写回挡不住并发（两个同键请求可同时看到「无记录」⇒ 各建一单）。
    match state.trade_idempotency.reserve(&key, &hash) {
        Ok(crate::l1_action::nt_act::nt_act_trade::nt_trade_idempotency::IdempotencyDecision::Proceed) => {}
        Ok(crate::l1_action::nt_act::nt_act_trade::nt_trade_idempotency::IdempotencyDecision::Replay { status, content_type, body }) => {
            // 重放：返回首次响应，并打上重放标记（调用方据此知道「没有新写」）。
            // `Content-Type` 必须**原样带回**（否则 JSON 会被当纯文本发回）。
            let status = StatusCode::from_u16(status).unwrap_or(StatusCode::OK);
            let mut resp = Response::builder()
                .status(status)
                .header(axum::http::header::CONTENT_TYPE, content_type.clone())
                .body(axum::body::Body::from(body))
                .unwrap_or_else(|e| {
                    // 构造失败（理论上不可达：status/content-type 均来自库内受控值）
                    // ⇒ **不 panic**：降级为 500。
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        axum::response::Json(serde_json::json!({
                            "error": "idempotency_replay_build_failed",
                            "message": e.to_string()
                        })),
                    )
                        .into_response()
                });
            resp.headers_mut().insert(
                IDEMPOTENT_REPLAY_HEADER,
                axum::http::HeaderValue::from_static("true"),
            );
            return resp;
        }
        Ok(crate::l1_action::nt_act::nt_act_trade::nt_trade_idempotency::IdempotencyDecision::InFlight) => {
            // 同键同参但**另一个请求正在处理** ⇒ 不得再建一单（回 409；客户端可稍后重试）。
            return (
                StatusCode::CONFLICT,
                axum::response::Json(serde_json::json!({
                    "error": "idempotency_in_flight",
                    "message": "A request with the same Idempotency-Key is still in progress"
                })),
            )
                .into_response();
        }
        Ok(crate::l1_action::nt_act::nt_act_trade::nt_trade_idempotency::IdempotencyDecision::Conflict) => {
            return (
                StatusCode::CONFLICT,
                axum::response::Json(serde_json::json!({
                    "error": "idempotency_key_conflict",
                    "message": "Idempotency-Key was already used with a different request payload"
                })),
            )
                .into_response();
        }
        Err(e) => {
            // fail-closed：存储故障时放行等于允许重复写。
            log::error!("[web] trade idempotency store unavailable: {e}");
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                axum::response::Json(serde_json::json!({
                    "error": "idempotency_unavailable",
                    "message": "idempotency store unavailable; request refused to avoid duplicate writes"
                })),
            )
                .into_response();
        }
    }

    // 放行：把缓冲的 body 装回请求。
    let req = Request::from_parts(parts, axum::body::Body::from(bytes));
    let resp = next.run(req).await;

    // 只记录**成功**响应（2xx）—— 失败不缓存 ⇒ 重试仍有机会成功。
    let status = resp.status();
    if status.is_success() {
        let (resp_parts, resp_body) = resp.into_parts();
        // 记下 `Content-Type`（重放时原样带回 ⇒ JSON 不会被降级成纯文本）。
        let content_type = resp_parts
            .headers
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("application/json")
            .to_string();
        match axum::body::to_bytes(resp_body, IDEMPOTENCY_MAX_BODY).await {
            Ok(b) => {
                let text = String::from_utf8_lossy(&b).into_owned();
                if let Err(e) = state
                    .trade_idempotency
                    .complete(&key, &hash, status.as_u16(), &content_type, &text)
                {
                    // 落账失败**不改判**本次响应（业务写已成功）⇒ 只记日志。
                    // 后果：占位仍是 `PENDING` ⇒ 同键重放会得 409（而非重复写）⇒
                    // **偏保守**（宁可拒一次，不重复建单）。
                    log::error!("[web] trade idempotency complete failed (key={key}): {e}");
                }
                let mut resp = Response::from_parts(resp_parts, axum::body::Body::from(b));
                resp.headers_mut().insert(
                    IDEMPOTENT_REPLAY_HEADER,
                    axum::http::HeaderValue::from_static("false"),
                );
                resp
            }
            Err(e) => {
                log::error!("[web] trade idempotency response buffer failed: {e}");
                Response::from_parts(resp_parts, axum::body::Body::empty())
            }
        }
    } else {
        // 业务写**失败** ⇒ 释放占位 ⇒ 同键重试仍有机会成功（失败不缓存）。
        if let Err(e) = state.trade_idempotency.release(&key) {
            log::error!("[web] trade idempotency release failed (key={key}): {e}");
        }
        resp
    }
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        // Brain
        .route("/api/brain/stats", get(api::brain_stats_handler))
        .route("/api/brain/absorb", post(api::absorb_source_handler))
        .route(
            "/api/brain/knowledge/search",
            get(api::search_knowledge_handler),
        )
        .route("/api/brain/reason", post(api::reason_handler))
        // Sessions
        .route(
            "/api/sessions",
            get(api::session_list_handler).post(api::session_create_handler),
        )
        .route(
            "/api/sessions/{id}/switch",
            post(api::session_switch_handler),
        )
        .route("/api/sessions/{id}", delete(api::session_delete_handler))
        .route("/api/sessions/{id}/fork", post(api::session_fork_handler))
        .route(
            "/api/sessions/{id}/export",
            get(api::session_export_handler),
        )
        .route("/api/sessions/import", post(api::session_import_handler))
        // Agent
        .route("/api/agent/status", get(api::agent_status_handler))
        .route("/api/agent/start", post(api::agent_start_handler))
        .route("/api/agent/stop", post(api::agent_stop_handler))
        .route(
            "/api/agent/reason-stream",
            get(api::agent_reason_stream_handler),
        )
        // Project
        .route("/api/project/tree", get(api::file_tree_handler))
        .route(
            "/api/project/file",
            get(api::read_file_handler).post(api::write_file_handler),
        )
        .route("/api/project/detect", get(api::detect_project_handler))
        // Diff
        .route("/api/diff/staged", get(api::diff_staged_handler))
        .route("/api/diff/unstaged", get(api::diff_unstaged_handler))
        .route("/api/diff/file", get(api::diff_file_handler))
        // Permissions
        .route(
            "/api/permissions/pending",
            get(api::pending_permissions_handler),
        )
        .route(
            "/api/permissions/request",
            post(api::permission_request_handler),
        )
        .route(
            "/api/permissions/{id}/approve",
            post(api::permission_approve_handler),
        )
        .route(
            "/api/permissions/{id}/deny",
            post(api::permission_deny_handler),
        )
        // MCP / provider
        .route("/api/mcp/test-provider", post(api::test_provider_handler))
        .route("/api/mcp/save-provider", post(api::save_provider_handler))
        .route("/api/mcp/command", post(api::cli_command_handler))
        // Session share (从 server/http.rs 融合)
        .route("/api/sessions/share", post(api::share_create_handler))
        .route("/api/sessions/share/{token}", get(api::share_get_handler))
        // H5 远程聊天 (从 server/h5.rs 融合)
        .route("/chat", get(api::h5_page))
        // WebSocket echo (从 server/http.rs ws_handler 融合)
        .route("/ws", get(ws_echo_handler))
        // B3 瓦片服务: NT-Pack 冷层 bbox 查询 (R-P42 强化 NT-IO 节点)
        .route("/api/geo/tiles", get(super::tiles::geo_tiles_handler))
        // OpenAI 兼容 API (/v1/) — 标准化供外部消费
        .route("/v1/chat/completions", post(api::openai_chat_completions))
        .route("/v1/models", get(api::openai_list_models))
        .route("/v1/models/{*model}", get(api::openai_get_model))
        // SIM-67 贸易读子集（SIM-68 接线点）：core 自持，neobot 网关无法直调
        .route("/v1/trade/customers", get(api::trade_list_customers))
        .route("/v1/trade/customers/{id}", get(api::trade_get_customer))
        .route(
            "/v1/trade/customers/duplicates",
            get(api::trade_find_duplicates),
        )
        .route("/v1/trade/pipeline", get(api::trade_pipeline_view))
        .route("/v1/trade/dashboard", get(api::trade_dashboard))
        // SIM-68 贸易写子集：POST 端点直接操作 trade_store（core 自持，neobot 网关无法直调）
        .route("/v1/trade/customers", post(api::trade_create_customer))
        // SIM-72 对话询盘捕获（角色分层 + fail-closed）：未知占比超限 ⇒ 400 且**不写库**。
        .route(
            "/v1/trade/leads/conversation",
            post(nt_api_leads::trade_capture_conversation_lead),
        )
        .route(
            "/v1/trade/customers/{id}/contacts",
            post(api::trade_add_contact),
        )
        .route(
            "/v1/trade/customers/{id}/interactions",
            post(api::trade_record_interaction),
        )
        .route("/v1/trade/quotes", post(api::trade_create_quote))
        .route(
            "/v1/trade/contracts/review",
            post(api::trade_review_contract),
        )
        .route(
            "/v1/trade/contracts/approve",
            post(api::trade_approve_contract),
        )
        // SIM-70 参照面：AQL 抽样方案 + 港口主数据（检验员/订舱直接消费）。
        .route("/v1/trade/inspections/plan", post(api::trade_inspection_plan))
        .route("/v1/trade/logistics/ports", get(api::trade_list_ports))
        // SIM-71 货运台账：建单/列表/明细/事件/取消（状态只推导不直写）。
        .route("/v1/trade/shipments", get(api::trade_list_shipments))
        .route("/v1/trade/shipments", post(api::trade_create_shipment))
        .route("/v1/trade/shipments/{id}", get(api::trade_get_shipment))
        .route(
            "/v1/trade/shipments/{id}/events",
            post(api::trade_add_shipment_event),
        )
        .route(
            "/v1/trade/shipments/{id}/cancel",
            post(api::trade_cancel_shipment),
        )
        // SIM-73 采购订单：创建/列表/明细/发出/确认/收货/取消。
        .route("/v1/trade/purchase-orders", get(api::trade_list_purchase_orders))
        .route("/v1/trade/purchase-orders", post(api::trade_create_purchase_order))
        .route("/v1/trade/purchase-orders/{id}", get(api::trade_get_purchase_order))
        .route(
            "/v1/trade/purchase-orders/{id}/send",
            post(api::trade_send_purchase_order),
        )
        .route(
            "/v1/trade/purchase-orders/{id}/confirm",
            post(api::trade_confirm_purchase_order),
        )
        .route(
            "/v1/trade/purchase-orders/{id}/receive",
            post(api::trade_receive_purchase_order),
        )
        .route(
            "/v1/trade/purchase-orders/{id}/cancel",
            post(api::trade_cancel_purchase_order),
        )
        // P2-3 采购-货运-付款关联：PO ↔ 出货单 / 收款单。
        .route(
            "/v1/trade/purchase-orders/{id}/associate-shipment",
            post(api::trade_associate_shipment_with_po),
        )
        .route(
            "/v1/trade/purchase-orders/{id}/associate-payment",
            post(api::trade_associate_payment_with_po),
        )
        // P1-1 智能补货建议：基于库存 + 日均销量计算补货量。
        .route(
            "/v1/trade/inventory/replenishment",
            get(api::trade_get_replenishment_suggestions),
        )
        // P1-1 库存水位编辑：台账列表 + 人工补货点写路径（建议引擎触发参数）。
        .route("/v1/trade/inventory", get(api::trade_list_inventory))
        .route(
            "/v1/trade/inventory/{product_id}/reorder-point",
            post(api::trade_set_inventory_reorder_point),
        )
        // P2-4 采购成本与应付估算：供应商×币种聚合（收货计提 + 关联付款归属）。
        .route(
            "/v1/trade/procurement/cost-report",
            get(api::trade_procurement_cost_report),
        )
        // 库存→PR 闭环：补货建议自动生成采购申请单（幂等去重，支持 dry_run 预演）。
        .route(
            "/v1/trade/procurement/auto-pr",
            post(api::trade_auto_generate_purchase_requests),
        )
        // P3-1 审批矩阵：跨域待办队列（PR/准入/收款，路由依据 + 账龄，只读）。
        .route("/v1/trade/approvals/pending", get(api::trade_pending_approvals))
        // P3-1 审批矩阵：统一审批动作门面（PR 决策 / 准入批准驳回 / 收款推进，各域端点等价入口）。
        .route("/v1/trade/approvals", post(api::trade_approval_action))
        // P3-4 成本治理：按月×币种成本趋势（只读纯算；?months=N 默认 6）。
        .route(
            "/v1/trade/procurement/cost-trend",
            get(api::trade_procurement_cost_trend),
        )
        // P3-3 审计：链式哈希审计日志（谁/何时/对哪个实体做了什么；过滤 + 全链校验）。
        .route("/v1/trade/audit", get(api::trade_list_audit))
        .route("/v1/trade/audit/verify", get(api::trade_verify_audit))
        // SIM-74 采购询价单：创建/列表/明细/发出/报价/比价/授单（step1→step6，比价门槛 2 万）。
        .route("/v1/trade/inquiries", get(api::trade_list_inquiries))
        .route("/v1/trade/inquiries", post(api::trade_create_inquiry))
        .route("/v1/trade/inquiries/{id}", get(api::trade_get_inquiry))
        .route("/v1/trade/inquiries/{id}/send", post(api::trade_send_inquiry))
        .route(
            "/v1/trade/inquiries/{id}/quotes",
            post(api::trade_record_supplier_quote),
        )
        .route(
            "/v1/trade/inquiries/{id}/compare",
            post(api::trade_compare_inquiry),
        )
        .route(
            "/v1/trade/inquiries/{id}/award",
            post(api::trade_award_inquiry),
        )
        // P1-2 供应商比价自动化：自动比价 + 授单 + 新供应商自动触发准入审批。
        .route(
            "/v1/trade/inquiries/{id}/auto-award",
            post(api::trade_auto_award_inquiry),
        )
        // P2-1 多轮竞价：开启新一轮 + 指定供应商授单。
        .route(
            "/v1/trade/inquiries/{id}/new-round",
            post(api::trade_new_inquiry_round),
        )
        .route(
            "/v1/trade/inquiries/{id}/award-to-supplier",
            post(api::trade_award_inquiry_to_supplier),
        )
        // P1-3 进化引擎驱动采购策略自演进：采购策略执行反馈。
        .route(
            "/v1/trade/procurement/strategy-feedback",
            post(api::trade_procurement_strategy_feedback),
        )
        // P1-1 订单台账：创建/列表/明细（为补货建议提供销售数据源）。
        .route("/v1/trade/orders", get(api::trade_list_orders))
        .route("/v1/trade/orders", post(api::trade_create_order))
        .route("/v1/trade/orders/{id}", get(api::trade_get_order))
        // P2-3 供应商准入审批：提交/列表/明细/批准/拒绝（step9 总经理签核）。
        .route(
            "/v1/trade/suppliers/onboarding",
            get(api::trade_list_supplier_onboarding),
        )
        .route(
            "/v1/trade/suppliers/onboarding",
            post(api::trade_supplier_onboarding_submit),
        )
        .route(
            "/v1/trade/suppliers/onboarding/{id}",
            get(api::trade_get_supplier_onboarding),
        )
        .route(
            "/v1/trade/suppliers/onboarding/{id}/approve",
            post(api::trade_approve_supplier_onboarding),
        )
        .route(
            "/v1/trade/suppliers/onboarding/{id}/reject",
            post(api::trade_reject_supplier_onboarding),
        )
        // SIM-72 收款闭环：记录/列表/复核/到账/结算试算。
        .route(
            "/v1/trade/contracts/{id}/payments",
            get(api::trade_list_payments),
        )
        .route(
            "/v1/trade/contracts/{id}/payments",
            post(api::trade_record_payment),
        )
        // 全局收款列表（前端泳道/成本报表数据面；可选 ?contract_id= 过滤）。
        .route("/v1/trade/payments", get(api::trade_list_all_payments))
        .route(
            "/v1/trade/payments/{id}/verify",
            post(api::trade_verify_payment),
        )
        .route(
            "/v1/trade/payments/{id}/paid",
            post(api::trade_mark_payment_paid),
        )
        .route(
            "/v1/trade/contracts/{id}/settlement/preview",
            post(api::trade_settlement_preview),
        )
        // SIM-73 FT17：外贸全链路执行（17 阶段，返回 lessons_learned / knowledge_updates）
        .route(
            "/v1/trade/full_cycle/execute",
            post(api::trade_execute_full_cycle),
        )
        // SIM-74：贸易进化建议系统（跨节点统一进化建议接口）
        .route(
            "/v1/trade/evolution/proposals",
            get(api::trade_evolution_proposals),
        )
        .route(
            "/v1/trade/evolution/execute",
            post(api::trade_evolution_execute),
        )
        .route(
            "/v1/trade/evolution/feedback",
            post(api::trade_evolution_feedback),
        )
        // 采购部流程：申请单（step8 提交 → step9 确认/退回；V4 台账）
        .route(
            "/v1/trade/purchase-requests",
            get(api::trade_list_purchase_requests),
        )
        .route(
            "/v1/trade/purchase-requests",
            post(api::trade_create_purchase_request),
        )
        .route(
            "/v1/trade/purchase-requests/{id}",
            get(api::trade_get_purchase_request),
        )
        .route(
            "/v1/trade/purchase-requests/{id}/decide",
            post(api::trade_decide_purchase_request),
        )
        // Frontend + fallback
        .route("/", get(handle_frontend))
        .route("/trade", get(api::trade_console_page))
        .route("/openapi.yaml", get(handle_openapi))
        .route("/openapi.json", get(handle_openapi))
        .fallback(not_found_handler)
        // NOTE: auth middleware 不在 build_router 内套用——merge 进来的
        // KB/EWHR 路由不会继承 base router 的 route_layer（axum 语义）。
        // 统一在 start_server_with 对合并后的完整 router 套 auth（见下）。
        .layer(DefaultBodyLimit::max(10 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            rate_limit_middleware,
        ))
        // 贸易面写请求幂等（2026-10-20 建议 8 / D4）：层序在限流**之后** ⇒
        // 先限流（挡住洪水），再判幂等（业务写之前）。
        .layer(middleware::from_fn_with_state(
            state.clone(),
            trade_idempotency_middleware,
        ))
        .with_state(state)
}

/// WebSocket echo + 数字人情感化文本 (从 server/http.rs 拆解融合; affective R-P36 生产消费)。
/// 客户端发送 `{type:'text', content: ...}` → 经 DigitalHumanPipeline::process_audio_input
/// 产出情感化回复 + 微表情 + 韵律, 返回 `{type:'text', content, emotion, animation}`;
/// 其他消息保持原 echo 语义。
pub async fn ws_echo_handler(
    ws: axum::extract::ws::WebSocketUpgrade,
    axum::extract::State(state): axum::extract::State<AppState>,
) -> impl axum::response::IntoResponse {
    ws.on_upgrade(move |socket| ws_echo_loop(socket, state))
}

async fn ws_echo_loop(socket: axum::extract::ws::WebSocket, state: AppState) {
    use axum::extract::ws::Message;
    use futures::{SinkExt, StreamExt};
    let (mut sender, mut receiver) = socket.split();
    while let Some(msg) = receiver.next().await {
        if let Ok(Message::Text(text)) = msg {
            let reply = handle_ws_text(&state.digital_human, &text);
            if sender.send(Message::Text(reply.into())).await.is_err() {
                break;
            }
        }
    }
}

/// 文本消息 → 数字人情感化回复; 非 `{type:'text'}` JSON 回落 echo。
fn handle_ws_text(
    digital_human: &std::sync::Mutex<
        crate::l1_action::nt_io::nt_io_digital_human::DigitalHumanPipeline,
    >,
    text: &str,
) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
        if v.get("type").and_then(|t| t.as_str()) == Some("text") {
            if let Some(content) = v.get("content").and_then(|c| c.as_str()) {
                let mut pipe = digital_human.lock().unwrap_or_else(|e| e.into_inner());
                let resp = pipe.process_audio_input(content);
                let trust = pipe.affective.relationship.trust;
                return serde_json::json!({
                    "type": "text",
                    "content": resp.reply,
                    "emotion": format!("{:?}", resp.emotion),
                    "animation": resp.animation,
                    "trust": trust,
                })
                .to_string();
            }
        }
    }
    format!("echo: {}", text)
}

/// Inner server start — accepts pre-constructed brain and bank
/// to avoid L1→L8 direct dependency. Callers from L8/binaries
/// construct the brain and pass it in.
pub async fn start_server_with(
    port: u16,
    brain: Box<dyn crate::l0_substrate::nt_core_traits::BrainProvider>,
    bank: crate::l1_action::nt_core_bank::bank::ReasoningBank,
) {
    // Read api_token from config.toml
    let api_token = std::env::var("NEOTRIX_API_TOKEN").ok().or_else(|| {
        let config_path = dirs::home_dir()
            .unwrap_or_default()
            .join(".config")
            .join("neotrix")
            .join("config.toml");
        std::fs::read_to_string(&config_path)
            .ok()
            .and_then(|content| {
                content.lines().find_map(|line| {
                    if line.trim().starts_with("api_token") {
                        let parts: Vec<&str> = line.splitn(2, '=').collect();
                        if parts.len() == 2 {
                            Some(parts[1].trim().trim_matches('"').to_string())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
            })
    });

    // 零信任绑定策略：无 API token 时只绑定回环地址（127.0.0.1），
    // 防止局域网内未鉴权访问推理/知识库 API。配置 token 后才暴露 0.0.0.0。
    let has_token = api_token.is_some();
    let bind_host = if has_token { "0.0.0.0" } else { "127.0.0.1" };

    let mut state = AppState {
        brain: Arc::new(Mutex::new(brain)),
        bank: Arc::new(Mutex::new(bank)),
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
        api_token,
        rate_limiter: Arc::new(Mutex::new(super::RateWindow::new(300))),
        // 贸易面独立限流（2026-10-20 裁决 R7）；默认 120/分钟，可用
        // `NEOTRIX_TRADE_RATE_LIMIT_PER_MIN` 覆盖（0 = 关闭该面限流）。
        trade_rate_limiter: Arc::new(Mutex::new(super::RateWindow::new(
            std::env::var("NEOTRIX_TRADE_RATE_LIMIT_PER_MIN")
                .ok()
                .and_then(|v| v.trim().parse::<u64>().ok())
                .unwrap_or(120),
        ))),
        // 贸易面写请求幂等存储（2026-10-20 建议 8 / D4）：
        //   路径优先级：`NEOTRIX_TRADE_IDEMPOTENCY_DB` > `<NEOTRIX_TRADE_DB>.idem` > 内存库。
        //   未配 ⇒ **内存库**：跨重启失效 ⇒ 日志**明说**（不静默）。
        trade_idempotency: Arc::new({
            let explicit = std::env::var("NEOTRIX_TRADE_IDEMPOTENCY_DB").ok();
            let trade_db = std::env::var("NEOTRIX_TRADE_DB").ok();
            match idempotency_db_path(explicit.as_deref(), trade_db.as_deref()) {
                Some(p) => {
                    log::info!("[web] trade idempotency store: file-backed at {p}");
                    crate::l1_action::nt_act::nt_act_trade::nt_trade_idempotency::IdempotencyStore::open(
                        &std::path::PathBuf::from(p),
                    )
                    .expect("trade idempotency store open (file)")
                }
                None => {
                    log::warn!(
                        "[web] trade idempotency store: IN-MEMORY (NEOTRIX_TRADE_IDEMPOTENCY_DB / NEOTRIX_TRADE_DB 未配) — 重启后幂等键失效"
                    );
                    crate::l1_action::nt_act::nt_act_trade::nt_trade_idempotency::IdempotencyStore::open_memory()
                        .expect("trade idempotency store open (memory)")
                }
            }
        }),
        digital_human: Arc::new(Mutex::new(
            crate::l1_action::nt_io::nt_io_digital_human::DigitalHumanPipeline::new(
                crate::l1_action::nt_io::nt_io_digital_human::PersonaConfig::default(),
            ),
        )),
        gateway: None,
        // 贸易库模式（2026-10-20 裁决 R7：上线三阻断之「生产库内存态」）：
        //   `NEOTRIX_TRADE_DB` 指向文件 ⇒ **持久库**（生产默认必须显式配置）；
        //   未配置 ⇒ 内存库（本地开发），**并在日志里说清当前是哪种**（不静默）。
        // WAL / busy_timeout 属 store 侧（该文件他窗 WIP 中）⇒ 本轮只改「用哪个库」，
        //    pragma 部分留待 store 侧提交后由下一窗补（清单 C3 备注）。
        trade_store: Some(Arc::new(Mutex::new({
            match trade_db_mode(std::env::var("NEOTRIX_TRADE_DB").ok().as_deref()) {
                TradeDbMode::File(p) => {
                    log::info!("[web] trade store: file-backed DB at {p}");
                    crate::l1_action::nt_act::nt_act_trade::nt_trade_store::TradeStore::open(
                        &std::path::PathBuf::from(p),
                    )
                    .expect("trade store open (file)")
                }
                TradeDbMode::Memory => {
                    log::warn!(
                        "[web] trade store: IN-MEMORY (NEOTRIX_TRADE_DB unset) — 数据不落盘，仅限本地开发"
                    );
                    crate::l1_action::nt_act::nt_act_trade::nt_trade_store::TradeStore::open_memory()
                        .expect("trade store open (memory)")
                }
            }
        }))),
    };

    // Initialize LLM gateway and store in state
    let gateway = crate::l1_action::nt_io::nt_io_provider::factory::create_gateway_async().await;
    state.gateway = Some(Arc::new(gateway));

    let mut app = build_router(state.clone());

    // Merge KB API routes if KnowledgeBase can be opened
    if let Some(kb_state) = crate::l1_action::nt_action_facade::KbApiState::try_open_default() {
        let kb_router = crate::l1_action::nt_action_facade::build_kb_router(kb_state);
        app = app.merge(kb_router);
    }

    // Merge EWHR API routes if KB can be opened
    if let Some(ewhr_state) =
        crate::l1_action::nt_action_facade::EvidenceApiState::try_open_default()
    {
        let ewhr_router = crate::l1_action::nt_action_facade::build_ewhr_router(ewhr_state);
        app = app.merge(ewhr_router);
    }

    // Auth middleware on ALL API routes (含 merge 进来的 KB/EWHR 路由)。
    // 必须在 merge 之后套用——axum 的 route_layer 只作用于当前 router 的路由，
    // 先套再 merge 会导致 KB/EWHR 路由无鉴权（C-1 修复）。
    app = apply_auth_layer(app, state.clone());

    let addr = format!("{}:{}", bind_host, port);
    let listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Failed to bind address {}: {}", addr, e);
            return;
        }
    };

    println!("╔══════════════════════════════════════════════╗");
    println!("║     NeoTrix Web UI                          ║");
    println!("║     Listening on http://{}               ║", addr);
    if !has_token {
        println!("║     ⚠ 无 API token — 仅绑定回环地址            ║");
    }
    println!("╚══════════════════════════════════════════════╝");

    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("Server failed: {}", e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_pipe(
    ) -> std::sync::Mutex<crate::l1_action::nt_io::nt_io_digital_human::DigitalHumanPipeline> {
        std::sync::Mutex::new(
            crate::l1_action::nt_io::nt_io_digital_human::DigitalHumanPipeline::new(
                crate::l1_action::nt_io::nt_io_digital_human::PersonaConfig::default(),
            ),
        )
    }

    // --- 2026-10-20 裁决 R7：贸易面三个上线阻断的**决策层**单测 ---

    /// AUTH-01：贸易面**未配 token ⇒ fail-closed**（503），不是「忘配即裸奔」。
    #[test]
    fn trade_auth_fail_closed_without_token() {
        assert_eq!(
            trade_auth_decision(None, ""),
            TradeAuth::NotConfigured,
            "未配置 token ⇒ 贸易面必须拒（503），不得放行"
        );
        assert_eq!(
            trade_auth_decision(None, "any-token"),
            TradeAuth::NotConfigured,
            "未配置 token 时即便带了 token 也拒（无对照目标 ⇒ 不猜）"
        );
    }

    /// AUTH-02：配了 token ⇒ 对则放行、错则 401。
    #[test]
    fn trade_auth_rejects_wrong_token() {
        assert_eq!(trade_auth_decision(Some("t0k"), "t0k"), TradeAuth::Allow);
        assert_eq!(trade_auth_decision(Some("t0k"), "wrong"), TradeAuth::Unauthorized);
        assert_eq!(trade_auth_decision(Some("t0k"), ""), TradeAuth::Unauthorized);
    }

    /// 路径判定：`/api/` 与 `/v1/trade/` 都受保护；前端/`/ws` 不受保护。
    #[test]
    fn protected_paths_cover_trade_surface() {
        assert!(is_protected_path("/api/brain/stats"));
        assert!(is_protected_path("/v1/trade/dashboard"));
        assert!(is_protected_path("/v1/trade/purchase-orders"));
        assert!(!is_protected_path("/"));
        assert!(!is_protected_path("/ws"));
        assert!(!is_protected_path("/openapi.yaml"));
    }

    /// SEC-05：贸易面**独立**限流作用域（不与 `/api/` 互相挤占）。
    #[test]
    fn rate_limit_scope_separates_trade_from_api() {
        assert_eq!(rate_limit_scope("/v1/trade/dashboard"), Some("trade"));
        assert_eq!(rate_limit_scope("/api/brain/stats"), Some("api"));
        assert_eq!(rate_limit_scope("/"), None);
        assert_eq!(rate_limit_scope("/ws"), None);
    }

    /// DUR-01：贸易库模式（文件库 ⇒ 持久；未配/空白 ⇒ 内存且**日志明说**）。
    #[test]
    fn trade_db_mode_defaults_to_memory_only_when_unset() {
        assert_eq!(
            trade_db_mode(Some("/tmp/trade.db")),
            TradeDbMode::File("/tmp/trade.db".to_string())
        );
        assert_eq!(trade_db_mode(None), TradeDbMode::Memory);
        assert_eq!(trade_db_mode(Some("   ")), TradeDbMode::Memory);
        assert_eq!(
            trade_db_mode(Some("  /tmp/x.db  ")),
            TradeDbMode::File("/tmp/x.db".to_string()),
            "两端空白应被裁掉"
        );
    }

    /// D4-0：幂等库路径解析（纯函数）：显式 > 派生兄弟文件 > 内存（None）。
    #[test]
    fn idempotency_db_path_priority() {
        assert_eq!(
            idempotency_db_path(Some("/a/idem.db"), Some("/a/trade.db")),
            Some("/a/idem.db".to_string()),
            "显式路径优先"
        );
        assert_eq!(
            idempotency_db_path(None, Some("/a/trade.db")),
            Some("/a/trade.db.idem".to_string()),
            "未显式配置 ⇒ 派生兄弟文件（不改贸易库 schema）"
        );
        assert_eq!(
            idempotency_db_path(Some("  "), Some("/a/trade.db")),
            Some("/a/trade.db.idem".to_string()),
            "空白显式值当未配"
        );
        assert_eq!(
            idempotency_db_path(None, None),
            None,
            "都没配 ⇒ 内存库（None）"
        );
    }

    /// D4-0b：幂等键取值（空/空白 ⇒ None ⇒ **行为不变**，不阻断）。
    #[test]
    fn idempotency_key_of_rejects_blank() {
        let req = Request::builder()
            .uri("/v1/trade/customers")
            .body(axum::body::Body::empty())
            .expect("build request");
        assert_eq!(idempotency_key_of(&req), None, "无头 ⇒ None");
        let req = Request::builder()
            .uri("/v1/trade/customers")
            .header(IDEMPOTENCY_KEY_HEADER, "   ")
            .body(axum::body::Body::empty())
            .expect("build request");
        assert_eq!(idempotency_key_of(&req), None, "空白键 ⇒ None（不阻断）");
        let req = Request::builder()
            .uri("/v1/trade/customers")
            .header(IDEMPOTENCY_KEY_HEADER, " k1 ")
            .body(axum::body::Body::empty())
            .expect("build request");
        assert_eq!(
            idempotency_key_of(&req),
            Some("k1".to_string()),
            "键应裁掉两端空白"
        );
    }

    /// C2: 生产消费者 handle_ws_text — 情感化回复 + 关系推进 + 跨消息连续。
    #[test]
    fn test_ws_text_routes_to_digital_human() {
        let pipe = test_pipe();
        let reply = handle_ws_text(&pipe, r#"{"type":"text","content":"我很难过，真的很难受"}"#);
        let v: serde_json::Value = serde_json::from_str(&reply).expect("valid json reply");
        assert_eq!(v["type"], "text");
        assert!(v["content"].as_str().unwrap().contains("我"));
        assert!(v["emotion"].as_str().unwrap().len() > 0);
        assert!(v["animation"].as_str().unwrap().len() > 0);
        assert!(v["trust"].as_f64().unwrap() > 0.0);
        // 关系推进: 悲伤披露 → 信任上升。
        let trust2 = handle_ws_text(&pipe, r#"{"type":"text","content":"我很难过，真的很难受"}"#);
        let v2: serde_json::Value = serde_json::from_str(&trust2).expect("valid json reply");
        assert!(v2["trust"].as_f64().unwrap() > v["trust"].as_f64().unwrap());
    }

    /// 非 text 消息保持原 echo 语义 (向后兼容)。
    #[test]
    fn test_ws_echo_fallback() {
        let pipe = test_pipe();
        assert_eq!(
            handle_ws_text(&pipe, "plain message"),
            "echo: plain message"
        );
        assert_eq!(
            handle_ws_text(&pipe, r#"{"type":"other","content":"x"}"#),
            r#"echo: {"type":"other","content":"x"}"#
        );
    }

    /// SIM-72：OpenAPI 贸易路径漂移门——23 条路由路径必须全部登记在册。
    /// 加路由不加文档即红（文档撒谎比缺文档更坏）。
    #[test]
    fn openapi_lists_all_trade_routes() {
        for path in [
            "/v1/trade/customers",
            "/v1/trade/customers/{id}",
            "/v1/trade/customers/duplicates",
            "/v1/trade/customers/{id}/contacts",
            "/v1/trade/customers/{id}/interactions",
            "/v1/trade/pipeline",
            "/v1/trade/dashboard",
            "/v1/trade/quotes",
            "/v1/trade/contracts/review",
            "/v1/trade/contracts/approve",
            "/v1/trade/inspections/plan",
            "/v1/trade/logistics/ports",
            "/v1/trade/shipments",
            "/v1/trade/shipments/{id}",
            "/v1/trade/shipments/{id}/events",
            "/v1/trade/shipments/{id}/cancel",
            "/v1/trade/purchase-orders",
            "/v1/trade/purchase-orders/{id}",
            "/v1/trade/purchase-orders/{id}/send",
            "/v1/trade/purchase-orders/{id}/confirm",
            "/v1/trade/purchase-orders/{id}/receive",
            "/v1/trade/purchase-orders/{id}/cancel",
            "/v1/trade/purchase-orders/{id}/associate-shipment",
            "/v1/trade/purchase-orders/{id}/associate-payment",
            "/v1/trade/orders",
            "/v1/trade/orders/{id}",
            "/v1/trade/inquiries",
            "/v1/trade/inquiries/{id}",
            "/v1/trade/inquiries/{id}/send",
            "/v1/trade/inquiries/{id}/quotes",
            "/v1/trade/inquiries/{id}/compare",
            "/v1/trade/inquiries/{id}/award",
            "/v1/trade/inquiries/{id}/auto-award",
            "/v1/trade/inquiries/{id}/new-round",
            "/v1/trade/inquiries/{id}/award-to-supplier",
            "/v1/trade/inventory",
            "/v1/trade/inventory/{product_id}/reorder-point",
            "/v1/trade/inventory/replenishment",
            "/v1/trade/procurement/cost-report",
            "/v1/trade/procurement/auto-pr",
            "/v1/trade/approvals/pending",
            "/v1/trade/approvals",
            "/v1/trade/procurement/cost-trend",
            "/v1/trade/audit",
            "/v1/trade/audit/verify",
            "/v1/trade/suppliers/onboarding",
            "/v1/trade/suppliers/onboarding/{id}",
            "/v1/trade/suppliers/onboarding/{id}/approve",
            "/v1/trade/suppliers/onboarding/{id}/reject",
            "/v1/trade/contracts/{id}/payments",
            "/v1/trade/payments",
            "/v1/trade/payments/{id}/verify",
            "/v1/trade/payments/{id}/paid",
            "/v1/trade/contracts/{id}/settlement/preview",
            "/v1/trade/full_cycle/execute",
            "/v1/trade/evolution/proposals",
            "/v1/trade/evolution/execute",
            "/v1/trade/evolution/feedback",
            "/v1/trade/purchase-requests",
            "/v1/trade/purchase-requests/{id}",
            "/v1/trade/purchase-requests/{id}/decide",
            "/v1/trade/procurement/strategy-feedback",
        ] {
            assert!(
                OPENAPI_YAML.contains(path),
                "OpenAPI 缺贸易路径：{path}"
            );
        }
    }
}
