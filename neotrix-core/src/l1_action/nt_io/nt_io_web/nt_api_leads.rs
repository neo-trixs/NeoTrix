//! 对话询盘捕获 API —— 角色分层 + fail-closed（SIM-72 / ADR-LEAD-ROLE-LAYER）
//!
//! 端点：`POST /v1/trade/leads/conversation`
//!
//! # 为什么有这条端点
//!
//! 销售线索来自**对话**时，「这句话是谁说的」是数据可信度的前置条件：
//! 把业务员自己说过的话当成客户需求，会让询盘评分（`LeadScorer::score_lead`）
//! 整体失真，且事后不可察（错的是数据，不是日志）。
//!
//! 本端点把该规则做成**代码守卫**（不靠提示词）：
//! 1. 角色必须显式携带（`buyer` / `seller` / `unknown`），**不从措辞推断**；
//! 2. 买家侧进需求面，业务员侧进互动记录，角色未确认的轮次**丢弃**并计数；
//! 3. 未知占比 > 25% 或没有任何买家消息 ⇒ **拒绝**（400），
//!    ⛔ 不写任何客户/线索记录 —— 宁可一个线索都不建，也不建脏线索。
//!
//! # 为什么单独成文件（不是 `api.rs` 的又一段）
//!
//! `api.rs` 在本窗开工时带**他窗未提交改动**（共享工作树）；把本端点放进独立模块，
//! 可让本窗的提交**不含他窗 hunk**（`--only` 取工作树内容，无法排除同文件的他人 WIP）。
//! 本模块是**新增端点**，不是 `api.rs` 的平行实现；两者同属 `nt_io_web` 且共用
//! `AppState` / `trade_store`。
//!
//! # 已知边界（如实登记，不假装已解决）
//!
//! - **不做幂等/去重**：每次成功捕获都新建一条客户记录（`status=Lead`）。
//!   同一买家多次捕获 ⇒ 多行。既有 `GET /v1/trade/customers/duplicates` 可查，
//!   但本端点**不自动合并**（合并策略属业务裁定，未获裁定前不猜）。
//! - **不改既有端点**：`POST /v1/trade/customers/{id}/interactions` 的 `direction`
//!   缺省仍是 `outbound`（`api.rs`），本端点不碰它 ⇒ 走本端点的数据方向是干净的，
//!   走旧端点的仍可能是混的。

use axum::{
    extract::State,
    response::{IntoResponse, Json},
};
use serde_json::json;

use super::AppState;
use crate::l1_action::nt_action_facade::nt_memory_lead::{
    ConversationTurn, LeadManager, LeadQuality, LeadSource, RoleEvidence, TurnRole,
};
use crate::l1_action::nt_act::nt_act_trade::nt_trade_crm::{
    Company, CustomerGrade, CustomerProfile, CustomerSource, CustomerStatus, InteractionRecord,
    InteractionType,
};

/// 角色未确认占比上限 —— 与 `nt_memory_lead::UNKNOWN_ROLE_RATIO_MAX` 同口径。
/// 这里只用于**响应里的说明**，判定本身在 `capture_conversation_lead` 内（单一事实源）。
const UNKNOWN_ROLE_RATIO_MAX: f64 = 0.25;

/// 解析来源（字符串 → `LeadSource`）—— **不猜**：不认识就报 400。
fn parse_source(raw: &str) -> Result<LeadSource, String> {
    match raw {
        "Website" => Ok(LeadSource::Website),
        "LinkedIn" => Ok(LeadSource::LinkedIn),
        "Instagram" => Ok(LeadSource::Instagram),
        "Alibaba" => Ok(LeadSource::Alibaba),
        "MadeInChina" => Ok(LeadSource::MadeInChina),
        "TradeShow" => Ok(LeadSource::TradeShow),
        "WhatsApp" => Ok(LeadSource::WhatsApp),
        "Email" => Ok(LeadSource::Email),
        "Phone" => Ok(LeadSource::Phone),
        "Referral" => Ok(LeadSource::Referral),
        "ColdOutreach" => Ok(LeadSource::ColdOutreach),
        "GoogleAds" => Ok(LeadSource::GoogleAds),
        "FacebookAds" => Ok(LeadSource::FacebookAds),
        other => Err(format!(
            "未知 source `{other}`：不猜来源，请传已登记的来源名"
        )),
    }
}

/// 解析单轮角色 —— **不猜**：不认识就报 400（拼错的 role 不能悄悄降级成 unknown）。
fn parse_role(raw: &str) -> Result<TurnRole, String> {
    match raw {
        "buyer" | "customer" | "left" => Ok(TurnRole::Buyer),
        "seller" | "us" | "right" => Ok(TurnRole::Seller),
        "unknown" | "unresolved" => Ok(TurnRole::Unknown),
        other => Err(format!(
            "未知角色 `{other}`：只接受 buyer / seller / unknown（不猜角色）"
        )),
    }
}

/// 解析角色判定依据 —— **不猜**：不认识就报 400。
fn parse_evidence(raw: &str) -> Result<RoleEvidence, String> {
    match raw {
        "platform_marker" => Ok(RoleEvidence::PlatformMarker),
        "declared" => Ok(RoleEvidence::Declared),
        "unresolved" => Ok(RoleEvidence::Unresolved),
        other => Err(format!(
            "未知判定依据 `{other}`：只接受 platform_marker / declared / unresolved"
        )),
    }
}

/// 询盘质量 → 客户等级（已有 CRM 口径：Qualified ⇒ A）。
fn grade_of(quality: LeadQuality) -> CustomerGrade {
    match quality {
        LeadQuality::Qualified => CustomerGrade::A,
        LeadQuality::Hot => CustomerGrade::B,
        LeadQuality::Warm => CustomerGrade::C,
        LeadQuality::Cold => CustomerGrade::D,
    }
}

/// 来源 → CRM 客户来源（已有 CRM 口径）。
fn crm_source_of(source: LeadSource) -> CustomerSource {
    match source {
        LeadSource::Alibaba => CustomerSource::Alibaba,
        LeadSource::Website => CustomerSource::Website,
        LeadSource::TradeShow => CustomerSource::Exhibition,
        LeadSource::GoogleAds => CustomerSource::Google,
        LeadSource::LinkedIn => CustomerSource::LinkedIn,
        LeadSource::Referral => CustomerSource::Referral,
        LeadSource::ColdOutreach => CustomerSource::ColdOutreach,
        LeadSource::MadeInChina => CustomerSource::CustomsData,
        _ => CustomerSource::OtherPlatform(format!("{source:?}")),
    }
}

/// POST /v1/trade/leads/conversation —— 对话询盘捕获（角色分层，fail-closed）。
///
/// 请求体：
/// ```json
/// {
///   "source": "WhatsApp",
///   "contact": "Acme Trading",
///   "country": "DE",
///   "owner_id": "u1",
///   "products": ["valve"],
///   "turns": [
///     {"role": "buyer",  "evidence": "platform_marker", "text": "need 100 DN50 valves"},
///     {"role": "seller", "evidence": "platform_marker", "text": "our price is ..."}
///   ]
/// }
/// ```
///
/// 失败语义（**明确报错，绝不伪装成「空数据」**）：
/// - 400：角色/依据/来源不认识、对话为空、未知占比超限、没有任何买家消息 ⇒ **不写库**；
/// - 503：贸易存储不可用；
/// - 500：落库失败。
pub async fn trade_capture_conversation_lead(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let store = match state.trade_store.clone() {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };

    // ── 1. 解析入参：角色/依据/来源一律「不猜」 ──────────────────────────
    let source_raw = body.get("source").and_then(|v| v.as_str()).unwrap_or("");
    let source = match parse_source(source_raw) {
        Ok(s) => s,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(json!({"error": e, "rejected": true})),
            )
                .into_response()
        }
    };
    let contact = body
        .get("contact")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let country = body
        .get("country")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let owner_id = body
        .get("owner_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let products: Vec<String> = body
        .get("products")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let raw_turns = match body.get("turns").and_then(|v| v.as_array()) {
        Some(a) => a.clone(),
        None => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(json!({"error": "缺少 turns：对话轮次数组", "rejected": true})),
            )
                .into_response()
        }
    };
    let mut turns: Vec<ConversationTurn> = Vec::with_capacity(raw_turns.len());
    for (idx, raw) in raw_turns.iter().enumerate() {
        let role_raw = raw.get("role").and_then(|v| v.as_str()).unwrap_or("");
        let role = match parse_role(role_raw) {
            Ok(r) => r,
            Err(e) => {
                return (
                    axum::http::StatusCode::BAD_REQUEST,
                    Json(json!({"error": format!("turns[{idx}]: {e}"), "rejected": true})),
                )
                    .into_response()
            }
        };
        let evidence_raw = raw.get("evidence").and_then(|v| v.as_str()).unwrap_or("");
        let evidence = match parse_evidence(evidence_raw) {
            Ok(e) => e,
            Err(e) => {
                return (
                    axum::http::StatusCode::BAD_REQUEST,
                    Json(json!({"error": format!("turns[{idx}]: {e}"), "rejected": true})),
                )
                    .into_response()
            }
        };
        let text = raw
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        turns.push(ConversationTurn { role, evidence, text });
    }

    // ── 2. 角色分层捕获（规则在 `nt_memory_lead`，此处是它的**运行期调用点**）──
    let mut leads = LeadManager::new();
    let lead_id = match leads.capture_conversation_lead(source, &contact, &turns, products) {
        Ok(id) => id,
        Err(reason) => {
            // fail-closed：拒绝 ⇒ **不写库**，且错误信息说明为什么被拒。
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": reason,
                    "rejected": true,
                    "unknown_ratio_limit": UNKNOWN_ROLE_RATIO_MAX,
                    "turns_total": turns.len(),
                })),
            )
                .into_response()
        }
    };
    let lead = match leads.get_lead(&lead_id) {
        Some(l) => l.clone(),
        None => {
            return (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": "capture returned unknown lead id"})),
            )
                .into_response()
        }
    };

    // ── 3. 落库：写入**既有** `trade_customers` 表（status=Lead），带角色证据 ──
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|e| e.as_secs())
        .unwrap_or_default();
    let company_id = uuid::Uuid::new_v4().to_string();
    let company = Company {
        id: company_id.clone(),
        name: if contact.is_empty() {
            "未命名联系人".to_string()
        } else {
            contact.clone()
        },
        country: country.clone(),
        ..Company::default()
    };
    let interactions: Vec<InteractionRecord> = lead
        .interactions
        .iter()
        .map(|i| InteractionRecord {
            id: i.id.clone(),
            interaction_type: InteractionType::Inquiry,
            direction: i.direction.clone(),
            summary: i.content.chars().take(60).collect::<String>(),
            content: Some(i.content.clone()),
            contact_id: None,
            related_id: Some(lead.id.clone()),
            operator_id: owner_id.clone(),
            timestamp: i.timestamp,
            attachments: Vec::new(),
        })
        .collect();
    let role_evidence = lead.role_evidence.clone().unwrap_or_default();
    let profile = CustomerProfile {
        id: company_id.clone(),
        company,
        contacts: Vec::new(),
        grade: grade_of(lead.quality),
        source: crm_source_of(source),
        status: CustomerStatus::Lead,
        owner_id: owner_id.clone(),
        total_revenue: 0.0,
        order_count: 0,
        last_contact_at: Some(now),
        last_order_at: None,
        avg_payment_days: None,
        credit_limit: None,
        preferred_terms: None,
        preferred_payment: None,
        purchased_categories: lead.product_interest.clone(),
        interactions,
        notes: vec![lead.inquiry_text.clone()],
        tags: vec![
            "lead".to_string(),
            "role_layered".to_string(),
            format!("source:{source:?}"),
            role_evidence.clone(),
        ],
        created_at: now,
        updated_at: now,
    };

    let mut store = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    if let Err(e) = store.upsert_customer(&profile) {
        return (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": format!("upsert customer failed: {e}")})),
        )
            .into_response();
    }
    // 审计失败只告警（沿用 `api.rs::audit_or_warn` 的口径：审计链断 ≠ 业务失败）。
    let mut out = json!({
        "lead_id": lead.id,
        "customer_id": profile.id,
        "quality": lead.quality,
        "stage": lead.stage,
        "score": lead.score,
        "role_evidence": role_evidence,
        "inquiry_text": lead.inquiry_text,
        "interactions": lead.interactions.len(),
        "skipped_unknown": turns.iter().filter(|t| t.role == TurnRole::Unknown).count(),
    });
    let audit_detail = json!({
        "customer_id": profile.id,
        "source": format!("{source:?}"),
    })
    .to_string();
    if let Err(e) = store.append_audit(
        now,
        "api",
        "capture",
        "lead",
        &lead.id,
        Some(audit_detail.as_str()),
    ) {
        log::warn!("trade audit append failed: capture lead/{}: {e}", lead.id);
        if let Some(obj) = out.as_object_mut() {
            obj.insert("audit_warning".to_string(), json!(e.to_string()));
        }
    }
    Json(out).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(role: &str, evidence: &str, text: &str) -> serde_json::Value {
        json!({"role": role, "evidence": evidence, "text": text})
    }

    /// 角色不认识 ⇒ 报错，**不降级**成 unknown（降级会让拼错的 role 悄悄丢掉内容）。
    #[test]
    fn test_parse_role_rejects_unknown_token() {
        assert!(parse_role("buyer").is_ok());
        assert!(parse_role("seller").is_ok());
        assert!(parse_role("unknown").is_ok());
        let err = parse_role("buye").expect_err("拼错的 role 必须报错");
        assert!(err.contains("不猜角色"), "错误信息须说明不猜角色: {err}");
    }

    #[test]
    fn test_parse_evidence_and_source_reject_unknown() {
        assert!(parse_evidence("platform_marker").is_ok());
        assert!(parse_evidence("whatever").is_err());
        assert!(parse_source("WhatsApp").is_ok());
        assert!(parse_source("whatsapp").is_err(), "来源大小写敏感，不猜");
    }

    /// 守卫不在本模块，但本模块的入参契约必须与它一致：
    /// 3 轮里 2 轮 unknown ⇒ 占比 66% > 25% ⇒ 捕获被拒（由 `nt_memory_lead` 判定）。
    #[test]
    fn test_unknown_ratio_contract_is_rejected_by_capture() {
        let mut leads = LeadManager::new();
        let turns = vec![
            ConversationTurn {
                role: TurnRole::Buyer,
                evidence: RoleEvidence::PlatformMarker,
                text: "hi".to_string(),
            },
            ConversationTurn {
                role: TurnRole::Unknown,
                evidence: RoleEvidence::Unresolved,
                text: "?".to_string(),
            },
            ConversationTurn {
                role: TurnRole::Unknown,
                evidence: RoleEvidence::Unresolved,
                text: "?".to_string(),
            },
        ];
        let err = leads
            .capture_conversation_lead(LeadSource::WhatsApp, "c", &turns, vec![])
            .expect_err("未知占比 66% 必须被拒");
        assert!(err.contains("角色未确认"), "须指明角色未确认: {err}");
    }

    /// 入参 JSON 的形状（`turns` 元素字段名）与解析器一致。
    #[test]
    fn test_turn_json_shape_matches_parser() {
        let v = turn("buyer", "platform_marker", "hello");
        assert_eq!(
            parse_role(v.get("role").and_then(|x| x.as_str()).unwrap_or("")).unwrap(),
            TurnRole::Buyer
        );
        assert_eq!(
            parse_evidence(v.get("evidence").and_then(|x| x.as_str()).unwrap_or("")).unwrap(),
            RoleEvidence::PlatformMarker
        );
        assert_eq!(v.get("text").and_then(|x| x.as_str()).unwrap_or(""), "hello");
    }
}
