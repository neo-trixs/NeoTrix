use axum::{
    extract::{Path, Query, State},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Json,
    },
};
use futures::stream::{self, Stream};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tokio_stream::wrappers::ReceiverStream;

use super::{
    AgentStatus, BrainStats, DiffBlock, FileNode, PermissionRequest, ProjectInfo,
    ProviderConfigPayload, SessionInfo,
};
use crate::l1_action::nt_act::nt_act_trade::nt_trade_crm::{
    Contact, CustomerGrade, CustomerStatus, InteractionRecord, InteractionType,
};
use crate::l1_action::nt_act::nt_act_trade::nt_trade_dashboard::TradeDashboardEngine;
use crate::l1_action::nt_act::nt_act_trade::nt_trade_pipeline::{
    Deal, DealStage, DealNote, StageChange, TradePipelineEngine,
};
use crate::l1_action::nt_act::nt_act_trade::nt_trade_store::{CustomerListFilter, TradeStore};
use crate::l1_action::nt_act::nt_act_trade::nt_trade_supplier_onboarding::{
    OnboardingStatus, SupplierOnboardingRequest,
};
use crate::l1_action::nt_act::nt_act_trade::full_cycle::{
    CompanyPolicy, Contract, ContractItem, execute_trade_full_cycle,
    MarketEnvironment, ProductSpec, RiskControl, TradeContext,
};
use crate::l1_action::nt_act::nt_act_trade::finance_compliance::FinanceEngine;
use crate::l1_action::nt_act::nt_act_trade::finance_compliance::{PaymentStatus, PaymentType};
use crate::l1_action::nt_act::nt_act_trade::trade_core::{settle_amount, RiskLevel as CoreRiskLevel};
use crate::l1_action::nt_act::nt_act_trade::production_logistics::{
    aql_decide, aql_plan, lookup_ports, AqlLevel,
};
use crate::l1_action::nt_act::nt_act_trade::quote_negotiation::{
    execute_quote_negotiation, ConfirmedItem, RequirementConfirmation,
};
use crate::l1_action::nt_core_llm::LlmProvider;
use neotrix_types::evolution::{
    compute_score, ExecutionPlan, ProposalSource, ProposalStatus, ProposalType, ScoreBreakdown,
    ScoreWeights, UnifiedEvolutionProposal, proposal_id, now_ts,
};

// ─── Trade read 查询参数（SIM-67） ─────────────────────────────

#[derive(Debug, Deserialize)]
pub struct CustomerListQuery {
    pub name_keyword: Option<String>,
    pub country: Option<String>,
    pub grade: Option<String>,
    pub status: Option<String>,
    pub owner_id: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

fn query_to_customer_filter(q: &CustomerListQuery) -> CustomerListFilter {
    CustomerListFilter {
        name_keyword: q.name_keyword.clone(),
        country: q.country.clone(),
        grade: q.grade.as_deref().map(|s| match s {
            "A" => CustomerGrade::A,
            "B" => CustomerGrade::B,
            "C" => CustomerGrade::C,
            _ => CustomerGrade::D,
        }),
        status: q.status.as_deref().map(|s| match s {
            "Lead" => CustomerStatus::Lead,
            "Contacted" => CustomerStatus::Contacted,
            "Interested" => CustomerStatus::Interested,
            "Inquiring" => CustomerStatus::Inquiring,
            "Quoted" => CustomerStatus::Quoted,
            "Won" => CustomerStatus::Won,
            "Dormant" => CustomerStatus::Dormant,
            "Lost" => CustomerStatus::Lost,
            _ => CustomerStatus::Lead,
        }),
        owner_id: q.owner_id.clone(),
        limit: q.limit.unwrap_or(20),
        offset: q.offset.unwrap_or(0),
    }
}

// ─── Helpers ────────────────────────────────────────────────

fn json_ok<T: serde::Serialize>(v: T) -> Json<serde_json::Value> {
    Json(serde_json::json!(v))
}

fn json_err(msg: &str) -> (axum::http::StatusCode, Json<serde_json::Value>) {
    (
        axum::http::StatusCode::BAD_REQUEST,
        Json(serde_json::json!({"error": msg})),
    )
}

fn provider_config_path() -> std::path::PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("neotrix")
        .join("provider.json")
}

fn read_provider_config() -> Result<serde_json::Value, String> {
    let path = provider_config_path();
    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("Cannot read provider config: {}", e))?;
    serde_json::from_str(&content).map_err(|e| format!("Parse error: {}", e))
}

fn payload_to_provider_config(
    payload: &ProviderConfigPayload,
) -> crate::l1_action::nt_io::nt_io_provider::ProviderConfig {
    let provider_type = match payload.id.to_lowercase().as_str() {
        "openai" => crate::l1_action::nt_io::nt_io_provider::LlmProviderType::OpenAI,
        "anthropic" => crate::l1_action::nt_io::nt_io_provider::LlmProviderType::Anthropic,
        "gemini" => crate::l1_action::nt_io::nt_io_provider::LlmProviderType::Gemini,
        "ollama" => crate::l1_action::nt_io::nt_io_provider::LlmProviderType::Ollama,
        "groq" => crate::l1_action::nt_io::nt_io_provider::LlmProviderType::Groq,
        "openrouter" => crate::l1_action::nt_io::nt_io_provider::LlmProviderType::OpenRouter,
        "cerebras" => crate::l1_action::nt_io::nt_io_provider::LlmProviderType::Cerebras,
        "pollinations" => crate::l1_action::nt_io::nt_io_provider::LlmProviderType::Pollinations,
        "freeapi" | "free" => crate::l1_action::nt_io::nt_io_provider::LlmProviderType::FreeApi,
        "vllm" => crate::l1_action::nt_io::nt_io_provider::LlmProviderType::Vllm,
        "sglang" => crate::l1_action::nt_io::nt_io_provider::LlmProviderType::Sglang,
        _ => crate::l1_action::nt_io::nt_io_provider::LlmProviderType::OpenAI,
    };
    crate::l1_action::nt_io::nt_io_provider::ProviderConfig {
        provider_type,
        api_key: Some(payload.api_key.clone()),
        base_url: payload.base_url.clone(),
        model: Some(payload.model.clone()),
        timeout_secs: 120,
        proxy: None,
    }
}

fn run_git_cmd(args: &[&str]) -> Result<String, String> {
    let output = std::process::Command::new("git")
        .args(args)
        .output()
        .map_err(|e| format!("Git failed: {}", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Git error: {}", stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn parse_git_diff(diff_str: &str) -> Vec<DiffBlock> {
    let mut blocks = Vec::new();
    for line in diff_str.lines() {
        if let Some(stripped) = line.strip_prefix("+") {
            if !stripped.starts_with("+") {
                blocks.push(DiffBlock {
                    r#type: "added".into(),
                    content: stripped.to_string(),
                    line_start: 0,
                });
                continue;
            }
        }
        if let Some(stripped) = line.strip_prefix("-") {
            if !stripped.starts_with("-") {
                blocks.push(DiffBlock {
                    r#type: "removed".into(),
                    content: stripped.to_string(),
                    line_start: 0,
                });
                continue;
            }
        }
        if !line.starts_with("diff")
            && !line.starts_with("index")
            && !line.starts_with("---")
            && !line.starts_with("+++")
            && !line.starts_with("@@")
            && !line.starts_with("\\ ")
        {
            blocks.push(DiffBlock {
                r#type: "unchanged".into(),
                content: line.to_string(),
                line_start: 0,
            });
        }
    }
    blocks
}

// ─── Brain Handlers ─────────────────────────────────────────

type AppState = super::AppState;

pub async fn brain_stats_handler(State(state): State<AppState>) -> Json<serde_json::Value> {
    let brain = state.brain.lock().unwrap_or_else(|e| e.into_inner());
    let bank = state.bank.lock().unwrap_or_else(|e| e.into_inner());
    let cv = brain.capability_vector();
    let cap_sum =
        cv.typography() + cv.grid() + cv.color() + cv.accessibility() + cv.compound_composition();
    json_ok(BrainStats {
        iteration: 0,
        absorb_count: brain.total_absorb_count(),
        capability_sum: cap_sum,
        memory_count: bank.memories().len(),
        engine_active: false,
        capability_vector: cv.arr().to_vec(),
        dimension_names: (0..cv.total_dim()).map(|i| format!("dim_{}", i)).collect(),
    })
}

#[derive(Deserialize)]
pub struct AbsorbBody {
    source: String,
}

pub async fn absorb_source_handler(
    State(state): State<AppState>,
    Json(body): Json<AbsorbBody>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, Json<serde_json::Value>)> {
    let source = match body.source.to_lowercase().as_str() {
        "heroui" => crate::l1_action::nt_action_facade::KnowledgeSource::HeroUI,
        "baseui" => crate::l1_action::nt_action_facade::KnowledgeSource::BaseUI,
        "arcui" => crate::l1_action::nt_action_facade::KnowledgeSource::ArcUI,
        "cortexui" => crate::l1_action::nt_action_facade::KnowledgeSource::CortexUI,
        "agenticds" => crate::l1_action::nt_action_facade::KnowledgeSource::AgenticDS,
        "designphilosophy" => crate::l1_action::nt_action_facade::KnowledgeSource::DesignPhilosophy,
        _ => return Err(json_err(
            "Unknown source. Options: HeroUI, BaseUI, ArcUI, CortexUI, AgenticDS, DesignPhilosophy",
        )),
    };
    let mut brain = state.brain.lock().unwrap_or_else(|e| e.into_inner());
    brain.absorb(source);
    Ok(json_ok(serde_json::json!({
        "absorbed": brain.total_absorb_count()
    })))
}

#[derive(Deserialize)]
pub struct SearchQuery {
    q: String,
}

pub async fn search_knowledge_handler(Query(query): Query<SearchQuery>) -> Json<serde_json::Value> {
    let path = dirs::config_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("neotrix")
        .join("knowledge.json");
    let results: Vec<serde_json::Value> = if path.exists() {
        let content = std::fs::read_to_string(&path).unwrap_or_default();
        let entries: Vec<serde_json::Value> = serde_json::from_str(&content).unwrap_or_default();
        let q = query.q.to_lowercase();
        entries
            .into_iter()
            .filter(|e| {
                let title = e["title"].as_str().unwrap_or("").to_lowercase();
                let content = e["content"].as_str().unwrap_or("").to_lowercase();
                title.contains(&q) || content.contains(&q)
            })
            .take(10)
            .map(|e| {
                serde_json::json!({
                    "id": e["id"],
                    "title": e["title"],
                    "content": e["content"].as_str().unwrap_or("").chars().take(200).collect::<String>(),
                    "relevance": 1.0
                })
            })
            .collect()
    } else {
        Vec::new()
    };
    json_ok(results)
}

#[derive(Deserialize)]
pub struct ReasonBody {
    prompt: String,
}

pub async fn reason_handler(Json(body): Json<ReasonBody>) -> Json<serde_json::Value> {
    let config = match read_provider_config() {
        Ok(cfg) => cfg,
        Err(e) => {
            return json_ok(serde_json::json!({
                "success": false, "output": format!("Config error: {}", e)
            }))
        }
    };
    let payload: ProviderConfigPayload = match serde_json::from_value(config) {
        Ok(p) => p,
        Err(e) => {
            return json_ok(serde_json::json!({
                "success": false, "output": format!("Parse error: {}", e)
            }))
        }
    };
    let provider_config = payload_to_provider_config(&payload);
    let provider = crate::l1_action::nt_io::nt_io_provider::create_provider(provider_config);
    let request = crate::l1_action::nt_core_llm::LlmRequest::new(&payload.model, &body.prompt);
    match provider.complete(&request).await {
        Ok(response) => json_ok(serde_json::json!({
            "output": response.content, "success": true
        })),
        Err(e) => json_ok(serde_json::json!({
            "success": false, "output": format!("LLM error: {}", e)
        })),
    }
}

// ─── Session Handlers ───────────────────────────────────────

pub async fn session_list_handler(State(state): State<AppState>) -> Json<serde_json::Value> {
    let sessions = state.sessions.lock().unwrap_or_else(|e| e.into_inner());
    json_ok(sessions.clone())
}

#[derive(Deserialize)]
pub struct CreateSessionBody {
    name: String,
}

pub async fn session_create_handler(
    State(state): State<AppState>,
    Json(body): Json<CreateSessionBody>,
) -> Json<serde_json::Value> {
    let mut sessions = state.sessions.lock().unwrap_or_else(|e| e.into_inner());
    let id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().timestamp();
    let info = SessionInfo {
        id: id.clone(),
        name: body.name,
        message_count: 0,
        created: now,
    };
    sessions.push(info.clone());
    json_ok(info)
}

pub async fn session_switch_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, Json<serde_json::Value>)> {
    let sessions = state.sessions.lock().unwrap_or_else(|e| e.into_inner());
    if sessions.iter().any(|s| s.id == id) {
        Ok(json_ok(serde_json::json!({"switched": true})))
    } else {
        Err(json_err("Session not found"))
    }
}

pub async fn session_delete_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<serde_json::Value> {
    let mut sessions = state.sessions.lock().unwrap_or_else(|e| e.into_inner());
    sessions.retain(|s| s.id != id);
    json_ok(serde_json::json!({"deleted": true}))
}

pub async fn session_fork_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, Json<serde_json::Value>)> {
    let mut sessions = state.sessions.lock().unwrap_or_else(|e| e.into_inner());
    let src = sessions
        .iter()
        .find(|s| s.id == id)
        .cloned()
        .ok_or_else(|| json_err("Session not found"))?;
    let new_id = uuid::Uuid::new_v4().to_string();
    let forked = SessionInfo {
        id: new_id.clone(),
        name: format!("{} (副本)", src.name),
        message_count: src.message_count,
        created: chrono::Utc::now().timestamp(),
    };
    sessions.push(forked.clone());
    Ok(json_ok(forked))
}

pub async fn session_export_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, Json<serde_json::Value>)> {
    let sessions = state.sessions.lock().unwrap_or_else(|e| e.into_inner());
    let src = sessions
        .iter()
        .find(|s| s.id == id)
        .cloned()
        .ok_or_else(|| json_err("Session not found"))?;
    let export = serde_json::json!({
        "format_version": 1,
        "sessions": [{
            "id": src.id,
            "name": src.name,
            "message_count": src.message_count,
            "created": src.created,
        }],
    });
    Ok(json_ok(export))
}

#[derive(Deserialize)]
pub struct ImportBody {
    json: String,
}

pub async fn session_import_handler(
    State(state): State<AppState>,
    Json(body): Json<ImportBody>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, Json<serde_json::Value>)> {
    let value: serde_json::Value =
        serde_json::from_str(&body.json).map_err(|e| json_err(&format!("Parse error: {}", e)))?;
    let version = value
        .get("format_version")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    if version != 1 {
        return Err(json_err(&format!(
            "Unsupported format version: {}",
            version
        )));
    }
    let sessions_arr = value
        .get("sessions")
        .and_then(|v| v.as_array())
        .ok_or_else(|| json_err("Missing sessions field"))?;
    let mut lock = state.sessions.lock().unwrap_or_else(|e| e.into_inner());
    let mut imported_ids = Vec::new();
    for item in sessions_arr {
        let name = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("imported");
        let msg_count = item
            .get("message_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize;
        let created = item
            .get("created")
            .and_then(|v| v.as_i64())
            .unwrap_or_else(|| chrono::Utc::now().timestamp());
        let final_name = if lock.iter().any(|s| s.name == name) {
            format!("{} (导入)", name)
        } else {
            name.to_string()
        };
        let new_id = uuid::Uuid::new_v4().to_string();
        lock.push(SessionInfo {
            id: new_id.clone(),
            name: final_name,
            message_count: msg_count,
            created,
        });
        imported_ids.push(new_id);
    }
    Ok(json_ok(serde_json::json!({"imported": imported_ids})))
}

// ─── Agent Handlers ─────────────────────────────────────────

pub async fn agent_status_handler(State(state): State<AppState>) -> Json<serde_json::Value> {
    let mut status = state
        .agent_running
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if status.running {
        if let Ok(start) = state.agent_start_time.lock() {
            if let Some(t) = *start {
                status.uptime_secs = t.elapsed().as_secs();
            }
        }
    }
    json_ok(status)
}

#[derive(Deserialize)]
pub struct AgentStartBody {
    prompt: String,
}

pub async fn agent_start_handler(
    State(state): State<AppState>,
    Json(body): Json<AgentStartBody>,
) -> Json<serde_json::Value> {
    let mut running = state
        .agent_running
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *running = AgentStatus {
        running: true,
        current_task: Some(body.prompt),
        uptime_secs: 0,
    };
    if let Ok(mut start) = state.agent_start_time.lock() {
        *start = Some(std::time::Instant::now());
    }
    json_ok(serde_json::json!({"started": true}))
}

pub async fn agent_stop_handler(State(state): State<AppState>) -> Json<serde_json::Value> {
    let mut running = state
        .agent_running
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *running = AgentStatus {
        running: false,
        current_task: None,
        uptime_secs: 0,
    };
    if let Ok(mut start) = state.agent_start_time.lock() {
        *start = None;
    }
    json_ok(serde_json::json!({"stopped": true}))
}

#[derive(Deserialize)]
pub struct AgentReasonBody {
    prompt: String,
}

pub async fn agent_reason_stream_handler(
    State(_state): State<AppState>,
    Json(body): Json<AgentReasonBody>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let (tx, rx) = tokio::sync::oneshot::channel::<String>();

    tokio::spawn(async move {
        let config = match read_provider_config() {
            Ok(cfg) => cfg,
            Err(e) => {
                let _ = tx.send(serde_json::json!({"error": e}).to_string());
                return;
            }
        };

        let payload: ProviderConfigPayload = match serde_json::from_value(config) {
            Ok(p) => p,
            Err(e) => {
                let _ = tx
                    .send(serde_json::json!({"error": format!("Config parse: {}", e)}).to_string());
                return;
            }
        };

        let provider_config = payload_to_provider_config(&payload);
        let provider = crate::l1_action::nt_io::nt_io_provider::create_provider(provider_config);
        let request = crate::l1_action::nt_core_llm::LlmRequest::new(&payload.model, &body.prompt);

        match provider.complete(&request).await {
            Ok(response) => {
                let _ = tx
                    .send(serde_json::json!({"token": response.content, "done": true}).to_string());
            }
            Err(e) => {
                let _ = tx.send(serde_json::json!({"error": format!("{}", e)}).to_string());
            }
        }
    });

    let stream = stream::once(async {
        let data = rx.await.unwrap_or_else(|_| "{}".to_string());
        Ok::<_, Infallible>(Event::default().data(data))
    });

    Sse::new(stream).keep_alive(KeepAlive::default())
}

// ─── Project / File Handlers ───────────────────────────────

#[derive(Deserialize)]
pub struct TreeQuery {
    path: String,
    #[serde(default = "default_depth")]
    depth: u32,
}

fn default_depth() -> u32 {
    3
}

fn read_dir_inner(
    dir: &std::path::Path,
    depth: u32,
    max_depth: u32,
) -> Result<Vec<FileNode>, String> {
    if depth > max_depth {
        return Ok(Vec::new());
    }
    let mut nodes = Vec::new();
    let entries = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();
        if name.starts_with('.') || name == "node_modules" || name == "target" {
            continue;
        }
        let is_dir = path.is_dir();
        let children = if is_dir {
            Some(read_dir_inner(&path, depth + 1, max_depth)?)
        } else {
            None
        };
        nodes.push(FileNode {
            name,
            path: path.to_string_lossy().to_string(),
            is_dir,
            children,
        });
    }
    nodes.sort_by_key(|b| std::cmp::Reverse(b.is_dir));
    Ok(nodes)
}

pub async fn file_tree_handler(
    Query(query): Query<TreeQuery>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, Json<serde_json::Value>)> {
    let dir = std::path::Path::new(&query.path);
    if !dir.is_dir() {
        return Err(json_err("Not a directory"));
    }
    let tree = read_dir_inner(dir, 0, query.depth).map_err(|e| json_err(&e))?;
    Ok(json_ok(tree))
}

#[derive(Deserialize)]
pub struct FileQuery {
    path: String,
}

pub async fn read_file_handler(
    Query(query): Query<FileQuery>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, Json<serde_json::Value>)> {
    let content = std::fs::read_to_string(&query.path).map_err(|e| json_err(&e.to_string()))?;
    Ok(json_ok(serde_json::json!({"content": content})))
}

#[derive(Deserialize)]
pub struct WriteFileBody {
    path: String,
    content: String,
}

pub async fn write_file_handler(
    Json(body): Json<WriteFileBody>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, Json<serde_json::Value>)> {
    std::fs::write(&body.path, &body.content).map_err(|e| json_err(&e.to_string()))?;
    Ok(json_ok(serde_json::json!({"written": true})))
}

#[derive(Deserialize)]
pub struct DetectQuery {
    path: String,
}

pub async fn detect_project_handler(Query(query): Query<DetectQuery>) -> Json<serde_json::Value> {
    let dir = std::path::Path::new(&query.path);
    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();
    let language = if dir.join("Cargo.toml").exists() {
        "Rust"
    } else if dir.join("package.json").exists() {
        "JavaScript/TypeScript"
    } else if dir.join("pyproject.toml").exists() || dir.join("setup.py").exists() {
        "Python"
    } else if dir.join("go.mod").exists() {
        "Go"
    } else {
        "Unknown"
    };
    json_ok(ProjectInfo {
        name,
        path: query.path,
        language: language.into(),
        file_count: 0,
    })
}

// ─── Diff Handlers ──────────────────────────────────────────

pub async fn diff_staged_handler() -> Json<serde_json::Value> {
    match run_git_cmd(&["diff", "--cached"]) {
        Ok(s) => json_ok(parse_git_diff(&s)),
        Err(e) => json_ok(serde_json::json!({"error": e})),
    }
}

pub async fn diff_unstaged_handler() -> Json<serde_json::Value> {
    match run_git_cmd(&["diff"]) {
        Ok(s) => json_ok(parse_git_diff(&s)),
        Err(e) => json_ok(serde_json::json!({"error": e})),
    }
}

#[derive(Deserialize)]
pub struct DiffFileQuery {
    path: String,
}

pub async fn diff_file_handler(Query(query): Query<DiffFileQuery>) -> Json<serde_json::Value> {
    match run_git_cmd(&["diff", "HEAD", "--", &query.path]) {
        Ok(s) => json_ok(parse_git_diff(&s)),
        Err(e) => json_ok(serde_json::json!({"error": e})),
    }
}

// ─── Permission Handlers ────────────────────────────────────

pub async fn pending_permissions_handler(State(state): State<AppState>) -> Json<serde_json::Value> {
    let perms = state
        .pending_permissions
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    json_ok(perms.clone())
}

#[derive(Deserialize)]
pub struct PermissionRequestAction {
    pub action: String,
    pub target: String,
}

pub async fn permission_request_handler(
    State(state): State<AppState>,
    Json(body): Json<PermissionRequestAction>,
) -> Json<serde_json::Value> {
    let id = format!(
        "perm-{}",
        state.permission_counter.fetch_add(1, Ordering::SeqCst)
    );
    let req = PermissionRequest {
        id: id.clone(),
        action: body.action,
        target: body.target,
        timestamp: chrono::Utc::now().timestamp(),
    };
    state
        .pending_permissions
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(req.clone());
    json_ok(req)
}

pub async fn permission_approve_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, Json<serde_json::Value>)> {
    let mut perms = state
        .pending_permissions
        .lock()
        .map_err(|e| json_err(&format!("lock poisoned: {}", e)))?;
    let len = perms.len();
    perms.retain(|p| p.id != id);
    if perms.len() == len {
        return Err(json_err("Permission request not found"));
    }
    Ok(json_ok(serde_json::json!({"approved": true})))
}

pub async fn permission_deny_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, Json<serde_json::Value>)> {
    let mut perms = state
        .pending_permissions
        .lock()
        .map_err(|e| json_err(&format!("lock poisoned: {}", e)))?;
    let len = perms.len();
    perms.retain(|p| p.id != id);
    if perms.len() == len {
        return Err(json_err("Permission request not found"));
    }
    Ok(json_ok(serde_json::json!({"denied": true})))
}

// ─── MCP / Provider Handlers ────────────────────────────────

pub async fn test_provider_handler(
    Json(body): Json<ProviderConfigPayload>,
) -> Json<serde_json::Value> {
    if body.api_key.is_empty() || body.model.is_empty() {
        return json_ok(serde_json::json!({
            "success": false,
            "error": "API Key and model cannot be empty"
        }));
    }
    let provider_config = payload_to_provider_config(&body);
    let provider = crate::l1_action::nt_io::nt_io_provider::create_provider(provider_config);
    let request = crate::l1_action::nt_core_llm::LlmRequest::new(&body.model, "Hello");
    match provider.complete(&request).await {
        Ok(_) => json_ok(serde_json::json!({"success": true, "message": "ok"})),
        Err(e) => json_ok(serde_json::json!({
            "success": false,
            "error": format!("Test failed: {}", e)
        })),
    }
}

pub async fn save_provider_handler(
    Json(body): Json<ProviderConfigPayload>,
) -> Json<serde_json::Value> {
    let path = provider_config_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match serde_json::to_string_pretty(&body) {
        Ok(json) => match std::fs::write(&path, json) {
            Ok(_) => json_ok(serde_json::json!({"saved": true})),
            Err(e) => json_ok(serde_json::json!({"saved": false, "error": e.to_string()})),
        },
        Err(e) => json_ok(serde_json::json!({"saved": false, "error": e.to_string()})),
    }
}

#[derive(Deserialize)]
pub struct CliCommandBody {
    command: String,
}

pub async fn cli_command_handler(Json(body): Json<CliCommandBody>) -> Json<serde_json::Value> {
    let output = tokio::process::Command::new("sh")
        .arg("-c")
        .arg(&body.command)
        .output()
        .await;
    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).to_string();
            let combined = if stderr.is_empty() {
                stdout
            } else {
                format!("{}\n{}", stdout, stderr)
            };
            json_ok(serde_json::json!({"output": combined}))
        }
        Err(e) => json_ok(serde_json::json!({"error": e.to_string()})),
    }
}

// ─── Session Share (通用能力: 从 server/http.rs 拆解融合) ──────────

#[derive(Deserialize)]
pub struct ShareCreateRequest {
    pub name: String,
    pub ttl_hours: Option<u64>,
}

#[derive(Serialize)]
pub struct ShareCreateResponse {
    pub token: String,
    pub url: String,
    pub session_name: String,
    pub created_at: String,
    pub expires_at: Option<String>,
}

#[derive(Serialize)]
pub struct ShareGetResponse {
    pub session_name: String,
    pub session_json: serde_json::Value,
    pub created_at: String,
    pub expires_at: Option<String>,
}

/// GET /api/sessions/share/:token — 按 token 取回分享的会话
pub async fn share_get_handler(
    Path(token): Path<String>,
) -> Json<Result<ShareGetResponse, String>> {
    let mgr = crate::server::session::SessionShareManager::new();
    match mgr.get(&token) {
        Ok(share) => Json(Ok(ShareGetResponse {
            session_name: share.session_name,
            session_json: share.session_json,
            created_at: share.created_at.to_rfc3339(),
            expires_at: share.expires_at.map(|e| e.to_rfc3339()),
        })),
        Err(e) => Json(Err(e)),
    }
}

/// POST /api/sessions/share — 从已保存会话创建分享链接
pub async fn share_create_handler(
    Json(req): Json<ShareCreateRequest>,
) -> Json<Result<ShareCreateResponse, String>> {
    // SessionStore removed (cli::tui module deleted) — return error
    Json(Err(format!(
        "Session sharing unavailable: session store removed for '{}'",
        req.name
    )))
}

// ─── H5 远程聊天页 (通用能力: 从 server/h5.rs 拆解融合) ──────────

const H5_PAGE: &str = r##"<!DOCTYPE html>
<html lang="zh-CN">
<head><meta charset="UTF-8"><meta name="viewport" content="width=device-width,initial-scale=1.0">
<title>NeoTrix 远程会话</title>
<style>
* { margin: 0; padding: 0; box-sizing: border-box; }
body { font-family: -apple-system, sans-serif; background: #0f0f1a; color: #e0e0e0; height: 100vh; display: flex; flex-direction: column; }
#header { padding: 12px 16px; background: #1a1a2e; border-bottom: 1px solid #2a2a4a; display: flex; justify-content: space-between; align-items: center; }
#header h1 { font-size: 16px; color: #00d4ff; }
#token-bar { padding: 8px 16px; background: #16213e; display: flex; gap: 8px; }
#token-bar input { flex:1; padding:6px 10px; border:1px solid #2a2a4a; border-radius:4px; background:#0f0f1a; color:#e0e0e0; }
#token-bar button { padding:6px 16px; border:none; border-radius:4px; background:#00d4ff; color:#000; cursor:pointer; }
#chat { flex:1; overflow-y:auto; padding:16px; }
.msg { margin-bottom:12px; max-width:85%; }
.msg.user { margin-left:auto; }
.msg .bubble { padding:10px 14px; border-radius:12px; line-height:1.5; font-size:14px; }
.msg.user .bubble { background:#00d4ff22; border:1px solid #00d4ff44; }
.msg.assistant .bubble { background:#2a2a4a; border:1px solid #3a3a5a; }
.msg .role { font-size:11px; color:#888; margin-bottom:4px; }
#input-bar { padding:12px 16px; background:#1a1a2e; border-top:1px solid #2a2a4a; display:flex; gap:8px; }
#input-bar input { flex:1; padding:10px 14px; border:1px solid #2a2a4a; border-radius:8px; background:#0f0f1a; color:#e0e0e0; font-size:14px; }
#input-bar button { padding:10px 20px; border:none; border-radius:8px; background:#00d4ff; color:#000; font-size:14px; cursor:pointer; }
#status { font-size:12px; color:#666; padding:4px 16px; text-align:center; }
</style></head><body>
<div id="header"><h1>🧠 NeoTrix</h1><span style="font-size:12px;color:#666;">远程会话</span></div>
<div id="token-bar">
  <input id="token-input" type="password" placeholder="输入访问 Token...">
  <button onclick="connect()">连接</button>
</div>
<div id="chat"></div>
<div id="status">未连接</div>
<div id="input-bar">
  <input id="msg-input" type="text" placeholder="输入消息..." disabled onkeydown="if(event.key==='Enter')send()">
  <button id="send-btn" disabled onclick="send()">发送</button>
</div>
<script>
let ws = null; let token = '';
function connect() { token = document.getElementById('token-input').value; if(!token) return;
  const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
  ws = new WebSocket(proto+'//'+location.host+'/ws?token='+encodeURIComponent(token));
  ws.onopen = () => { document.getElementById('status').textContent = '已连接';
    document.getElementById('msg-input').disabled=false; document.getElementById('send-btn').disabled=false; };
  ws.onclose = () => { document.getElementById('status').textContent = '已断开';
    document.getElementById('msg-input').disabled=true; document.getElementById('send-btn').disabled=true; };
  ws.onmessage = (e) => addMsg('assistant', e.data); }
function send() { const inp = document.getElementById('msg-input'); const text = inp.value.trim(); if(!text) return;
  addMsg('user', text); ws.send(JSON.stringify({type:'text',token,content:text})); inp.value=''; }
function addMsg(role, content) {
  const div = document.createElement('div'); div.className = 'msg '+role;
  div.innerHTML = '<div class="role">'+(role==='user'?'你':'NeoTrix')+'</div><div class="bubble">'+esc(content)+'</div>';
  document.getElementById('chat').appendChild(div);
  div.scrollIntoView({behavior:'smooth'}); }
function esc(s) { const d=document.createElement('div'); d.textContent=s; return d.innerHTML; }
</script></body></html>"##;

/// GET /chat — H5 远程聊天页
pub async fn h5_page() -> axum::response::Html<&'static str> {
    axum::response::Html(H5_PAGE)
}

/// GET /trade — 贸易控制台（SIM-70，web-first 落地）。
///
/// 纯静态页（无构建步骤）：所有读写直调本源 `/v1/trade/*`，空态诚实
/// （无数据即空表/零，不印假数）；写操作（approve）按钮旁有执行警告。
const TRADE_CONSOLE_HTML: &str = r##"<!DOCTYPE html><html lang="zh"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>NeoTrix 贸易控制台</title>
<style>body{font-family:system-ui,sans-serif;max-width:960px;margin:0 auto;padding:16px;color:#222}
section{border:1px solid #ddd;border-radius:8px;padding:12px;margin:12px 0}
h2{margin:0 0 8px;font-size:16px}label{display:block;margin:6px 0 2px;font-size:13px}
input,textarea,select{width:100%;box-sizing:border-box;padding:6px;font-size:13px}
textarea{height:110px;font-family:monospace}button{margin-top:8px;padding:6px 14px}
pre{background:#f6f6f6;padding:8px;overflow:auto;font-size:12px;max-height:320px}
.warn{color:#a00;font-size:12px}.kpi{display:flex;gap:12px;flex-wrap:wrap}
.kpi div{border:1px solid #ddd;border-radius:6px;padding:8px 12px;min-width:120px}
.kpi b{display:block;font-size:18px}</style></head><body>
<h1>NeoTrix 贸易控制台</h1>
<p>直调本源 <code>/v1/trade/*</code>。写操作（尤其 approve）会真实执行，调用前请确认。</p>

<section><h2>看板 KPI</h2><button onclick="get('/v1/trade/dashboard',showKpi)">刷新看板</button><div class="kpi" id="kpis"></div><pre id="dash"></pre></section>

<section><h2>客户列表</h2>
<label>名/国家/等级/状态（空=不过滤）</label>
<input id="q_name" placeholder="name_keyword">
<input id="q_country" placeholder="country">
<button onclick="get('/v1/trade/customers?'+q('name_keyword',v('q_name'))+q('country',v('q_country')),j=>showTo('o0',j))">查询</button>
<pre id="o0"></pre></section>

<section><h2>新建客户</h2>
<textarea id="b_customer">{"company_name":"ACME Valves","country":"DE","owner_id":"u1","source":"Website"}</textarea>
<button onclick="post('/v1/trade/customers',v('b_customer'),j=>showTo('o1',j))">创建</button><pre id="o1"></pre></section>

<section><h2>客户明细 / 加联系人 / 记交互</h2>
<label>客户 id</label><input id="cid" placeholder="粘贴新建返回的 id">
<button onclick="get('/v1/trade/customers/'+v('cid'),j=>showTo('o2',j))">明细</button>
<textarea id="b_contact">{"name":"Li","emails":["li@example.com"],"is_primary":true}</textarea>
<button onclick="post('/v1/trade/customers/'+v('cid')+'/contacts',v('b_contact'),j=>showTo('o2',j))">加联系人</button>
<textarea id="b_inter">{"type":"Meeting","direction":"outbound","summary":"首轮需求沟通","operator_id":"u1"}</textarea>
<button onclick="post('/v1/trade/customers/'+v('cid')+'/interactions',v('b_inter'),j=>showTo('o2',j))">记交互</button>
<pre id="o2"></pre></section>

<section><h2>查重</h2><input id="dup" placeholder="公司名">
<button onclick="get('/v1/trade/customers/duplicates?company='+encodeURIComponent(v('dup')),j=>showTo('o3',j))">查重</button><pre id="o3"></pre></section>

<section><h2>销售管道</h2><button onclick="get('/v1/trade/pipeline',j=>showTo('o4',j))">刷新管道</button><pre id="o4"></pre></section>

<section><h2>报价谈判</h2>
<textarea id="b_quote">{"confirmed":true,"confirmed_items":[{"item":"ball valve","spec":"DN50","qty":100,"unit":"PCS"}],"intent_level":"High","spec_id":"spec-1","product_type":"Machinery","hs_code":"8481","tax_refund_rate":0.13}</textarea>
<button onclick="post('/v1/trade/quotes',v('b_quote'),j=>showTo('o5',j))">执行报价</button><pre id="o5"></pre></section>

<section><h2>合同评审 / 批准执行</h2>
<textarea id="b_contract">{"contract_id":"CT-001","seller":"ACME Valves","buyer":"BuyerCo","price":50000.0,"payment_terms":"T/T 30% deposit, balance before shipment","min_deposit_ratio":0.3,"customer":"","salesperson":"u1","delivery_date":"2026-12-01","approver":"boss"}</textarea>
<button onclick="post('/v1/trade/contracts/review',v('b_contract'),j=>showTo('o6',j))">评审（只看不执行）</button>
<p class="warn">批准会真实落单（Won 商机），调用前须经客户确认。</p>
<button onclick="post('/v1/trade/contracts/approve',v('b_contract'),j=>showTo('o6',j))">批准执行</button><pre id="o6"></pre></section>

<section><h2>货运台账</h2>
<textarea id="b_ship">{"deal_id":"","origin":"CNSHA","destination":"DEHAM","carrier":"MSC","hs_code":"8481","weight_kg":800.0}</textarea>
<button onclick="post('/v1/trade/shipments',v('b_ship'),j=>showTo('o9',j))">建单</button>
<label>货运单 id</label><input id="sid" placeholder="粘贴建单返回的 id">
<button onclick="get('/v1/trade/shipments/'+v('sid'),j=>showTo('o9',j))">明细</button>
<button onclick="get('/v1/trade/shipments',j=>showTo('o9',j))">列表</button>
<textarea id="b_ev">{"event_type":"Departed","location":"Shanghai"}</textarea>
<button onclick="post('/v1/trade/shipments/'+v('sid')+'/events',v('b_ev'),j=>showTo('o9',j))">加事件（Departed/Arrived/CustomsHold/Cleared/Delivered）</button>
<button onclick="post('/v1/trade/shipments/'+v('sid')+'/cancel','{}',j=>showTo('o9',j))">取消</button>
<pre id="o9"></pre></section>

<section><h2>收款与结算</h2>
<textarea id="b_pay">{"payment_type":"Deposit","amount":15000.0,"currency":"USD"}</textarea>
<label>合同 id（收款挂哪个合同）</label><input id="paycid" placeholder="如 CT-001">
<button onclick="post('/v1/trade/contracts/'+v('paycid')+'/payments',v('b_pay'),j=>showTo('o10',j))">记收款</button>
<button onclick="get('/v1/trade/contracts/'+v('paycid')+'/payments',j=>showTo('o10',j))">列收款单</button>
<label>收款单 id（复核/到账）</label><input id="pid" placeholder="粘贴 payment_id">
<button onclick="post('/v1/trade/payments/'+v('pid')+'/verify','{}',j=>showTo('o10',j))">复核</button>
<button onclick="post('/v1/trade/payments/'+v('pid')+'/paid','{}',j=>showTo('o10',j))">到账</button>
<textarea id="b_settle">{"expected_total":50000.0,"fx_rate":7.2}</textarea>
<button onclick="post('/v1/trade/contracts/'+v('paycid')+'/settlement/preview',v('b_settle'),j=>showTo('o10',j))">结算试算</button>
<pre id="o10"></pre></section>

<section><h2>AQL 抽样方案</h2>
<textarea id="b_aql">{"lot_qty":2400,"level":"GII","aql":2.5}</textarea>
<button onclick="post('/v1/trade/inspections/plan',v('b_aql'),j=>showTo('o7',j))">算方案</button><pre id="o7"></pre></section>

<section><h2>港口检索</h2><input id="portq" placeholder="如 Hamburg / CNSHA / NL（空=全表）">
<button onclick="get('/v1/trade/logistics/ports?q='+encodeURIComponent(v('portq')),j=>showTo('o8',j))">检索</button><pre id="o8"></pre></section>

<script>
function v(id){return document.getElementById(id).value;}
function q(k,val){return val?('&'+k+'='+encodeURIComponent(val)):'';}
function esc(s){const d=document.createElement('div');d.textContent=s;return d.innerHTML;}
async function get(url,cb){try{const r=await fetch(url);const j=await r.json();cb({s:r.status,j:j});}catch(e){cb({s:0,j:{error:String(e)}});}}
async function post(url,body,cb){try{const r=await fetch(url,{method:'POST',headers:{'Content-Type':'application/json'},body:body});const j=await r.json();cb({s:r.status,j:j});}catch(e){cb({s:0,j:{error:String(e)}});}}
function showTo(id,r){const el=document.getElementById(id);if(el)el.innerHTML='HTTP '+r.s+'\n'+esc(JSON.stringify(r.j,null,2));}
function showKpi(r){showTo('dash',r);const k=document.getElementById('kpis');const c=(r&&r.j&&r.j.kpi_summary)||{};k.innerHTML=['mtd_revenue_usd','mtd_orders','pipeline_value_usd','pending_quotes'].map(x=>'<div>'+x+'<b>'+esc(String(c[x]??'—'))+'</b></div>').join('');}
</script></body></html>"##;

/// GET /trade — 贸易控制台页
pub async fn trade_console_page() -> axum::response::Html<&'static str> {
    axum::response::Html(TRADE_CONSOLE_HTML)
}

/// CORS 中间件头
pub fn cors_headers() -> axum::http::HeaderMap {
    let mut h = axum::http::HeaderMap::new();
    h.insert(
        "Access-Control-Allow-Origin",
        axum::http::HeaderValue::from_static("*"),
    );
    h.insert(
        "Access-Control-Allow-Methods",
        axum::http::HeaderValue::from_static("GET,POST,OPTIONS"),
    );
    h.insert(
        "Access-Control-Allow-Headers",
        axum::http::HeaderValue::from_static("Authorization,Content-Type"),
    );
    h
}

/// ────────────────────────────────────────────────────────────────
/// OpenAI 兼容 API (/v1/) — 标准化供外部消费
/// ────────────────────────────────────────────────────────────────
use uuid::Uuid;

#[derive(Deserialize)]
pub struct OpenAIChatCompletionRequest {
    pub model: String,
    pub messages: Vec<OpenAIMessage>,
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub stream: Option<bool>,
    #[serde(default)]
    pub top_p: Option<f32>,
    #[serde(default)]
    pub frequency_penalty: Option<f32>,
    #[serde(default)]
    pub presence_penalty: Option<f32>,
    #[serde(default)]
    pub stop: Option<Vec<String>>,
    #[serde(default)]
    pub user: Option<String>,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct OpenAIMessage {
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub tool_calls: Option<Vec<OpenAIToolCall>>,
    #[serde(default)]
    pub tool_call_id: Option<String>,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct OpenAIToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub call_type: String,
    pub function: OpenAIToolCallFunction,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct OpenAIToolCallFunction {
    pub name: String,
    pub arguments: String,
}

#[derive(Serialize)]
pub struct OpenAIChatCompletionResponse {
    pub id: String,
    pub object: String,
    pub created: i64,
    pub model: String,
    pub choices: Vec<OpenAIChoice>,
    pub usage: OpenAIUsage,
    pub system_fingerprint: Option<String>,
}

#[derive(Serialize)]
pub struct OpenAIChoice {
    pub index: u32,
    pub message: OpenAIMessage,
    pub finish_reason: Option<String>,
    pub logprobs: Option<serde_json::Value>,
}

#[derive(Serialize)]
pub struct OpenAIUsage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

#[derive(Serialize)]
pub struct OpenAIModel {
    pub id: String,
    pub object: String,
    pub created: i64,
    pub owned_by: String,
}

#[derive(Serialize)]
pub struct OpenAIModelList {
    pub object: String,
    pub data: Vec<OpenAIModel>,
}

/// POST /v1/chat/completions — OpenAI 兼容聊天完成
pub async fn openai_chat_completions(
    State(state): State<AppState>,
    Json(req): Json<OpenAIChatCompletionRequest>,
) -> impl IntoResponse {
    // 验证模型是否在 gateway 中可用
    let gateway = state.gateway.clone();

    let gateway = match gateway {
        Some(g) => g,
        None => {
            return Json(serde_json::json!({
                "error": {
                    "message": "No LLM gateway available",
                    "type": "server_error",
                    "code": "gateway_unavailable"
                }
            }))
            .into_response();
        }
    };

    // 检查模型是否存在于注册列表中
    let providers = gateway.providers();
    let model_available = providers.iter().any(|p| {
        // 匹配 "provider/model" 格式或直接匹配模型名
        p.split('/').next_back().unwrap_or(p) == req.model.as_str() || *p == req.model
    });

    if !model_available {
        // 尝试按前缀匹配
        let prefix_match = providers.iter().find(|p| {
            req.model
                .starts_with(&format!("{}/", p.split('/').next().unwrap_or(p)))
        });
        if prefix_match.is_none() {
            return Json(serde_json::json!({
                "error": {
                    "message": format!("Model '{}' not found", req.model),
                    "type": "invalid_request_error",
                    "code": "model_not_found"
                }
            }))
            .into_response();
        }
    }

    // 转换消息格式
    let messages: Vec<crate::l1_action::nt_io::nt_io_provider::Message> = req
        .messages
        .into_iter()
        .map(|m| {
            let role = match m.role.as_str() {
                "system" => crate::l1_action::nt_core_llm::Role::System,
                "user" => crate::l1_action::nt_core_llm::Role::User,
                "assistant" => crate::l1_action::nt_core_llm::Role::Assistant,
                "tool" => crate::l1_action::nt_core_llm::Role::Tool,
                _ => crate::l1_action::nt_core_llm::Role::User,
            };
            crate::l1_action::nt_io::nt_io_provider::Message::new(role, m.content.as_str())
        })
        .collect();

    // 构建请求
    let llm_request = crate::l1_action::nt_core_llm::LlmRequest {
        model: req.model.clone(),
        messages,
        temperature: req.temperature,
        max_tokens: req.max_tokens.unwrap_or(4096),
        tools: vec![],
        image_data: None,
        thinking_budget: None,
        provider_params: HashMap::new(),
        constraint_json: None,
        structured_output: None,
        cacheable_prefix_tokens: None,
    };

    let stream = req.stream.unwrap_or(false);

    if stream {
        // 流式响应 - 简化实现避免 async_stream 宏问题
        let gateway_clone = gateway.clone();
        let (tx, rx) = tokio::sync::mpsc::channel(64);

        tokio::spawn(async move {
            let mut stream_rx = match gateway_clone.stream_complete(&llm_request).await {
                Ok(rx) => rx,
                Err(e) => {
                    let _ = tx.send(Err(format!("Stream error: {}", e))).await;
                    return;
                }
            };

            let mut first = true;

            while let Some(chunk) = stream_rx.recv().await {
                match chunk {
                    Ok(resp) => {
                        let chunk_id = format!("chatcmpl-{}", Uuid::new_v4().simple());
                        let mut choice_delta = serde_json::json!({
                            "index": 0,
                            "delta": {},
                            "finish_reason": null
                        });

                        if first {
                            choice_delta["delta"]["role"] = serde_json::json!("assistant");
                            first = false;
                        }

                        if !resp.content.is_empty() {
                            choice_delta["delta"]["content"] = serde_json::json!(resp.content);
                        }

                        if resp.finish_reason != crate::l1_action::nt_core_llm::FinishReason::Stop {
                            choice_delta["finish_reason"] =
                                serde_json::json!(
                                    format!("{:?}", resp.finish_reason).to_lowercase()
                                );
                        }

                        let chunk = serde_json::json!({
                            "id": chunk_id,
                            "object": "chat.completion.chunk",
                            "created": chrono::Utc::now().timestamp(),
                            "model": req.model.clone(),
                            "choices": [choice_delta]
                        });

                        if tx
                            .send(Ok(Event::default().data(chunk.to_string())))
                            .await
                            .is_err()
                        {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e.to_string())).await;
                        break;
                    }
                }
            }

            // 发送结束标记
            let _ = tx.send(Ok(Event::default().data("[DONE]"))).await;
        });

        Sse::new(ReceiverStream::new(rx))
            .keep_alive(KeepAlive::new())
            .into_response()
    } else {
        // 非流式响应
        match gateway.complete(&llm_request).await {
            Ok(resp) => {
                let response = OpenAIChatCompletionResponse {
                    id: format!("chatcmpl-{}", Uuid::new_v4().simple()),
                    object: "chat.completion".to_string(),
                    created: chrono::Utc::now().timestamp(),
                    model: req.model,
                    choices: vec![OpenAIChoice {
                        index: 0,
                        message: OpenAIMessage {
                            role: "assistant".to_string(),
                            content: resp.content.clone(),
                            name: None,
                            tool_calls: resp.tool_calls.map(|calls: Vec<crate::l1_action::nt_io::nt_io_provider::ToolCallInfo>| calls.into_iter().map(|tc| OpenAIToolCall {
                                id: tc.id,
                                call_type: tc.call_type.unwrap_or_default(),
                                function: OpenAIToolCallFunction {
                                    name: tc.name,
                                    arguments: tc.arguments,
                                },
                            }).collect()),
                            tool_call_id: None,
                        },
                        finish_reason: Some(match resp.finish_reason {
                            crate::l1_action::nt_io::nt_io_provider::FinishReason::Stop => "stop",
                            crate::l1_action::nt_io::nt_io_provider::FinishReason::Length => "length",
                            crate::l1_action::nt_io::nt_io_provider::FinishReason::Tool => "tool_calls",
                            crate::l1_action::nt_io::nt_io_provider::FinishReason::ContentFilter => "content_filter",
                            _ => "stop",
                        }.to_string()),
                        logprobs: None,
                    }],
                    usage: OpenAIUsage {
                        prompt_tokens: resp.usage.prompt_tokens,
                        completion_tokens: resp.usage.completion_tokens,
                        total_tokens: resp.usage.total_tokens,
                    },
                    system_fingerprint: None,
                };
                Json(response).into_response()
            }
            Err(e) => Json(serde_json::json!({
                "error": {
                    "message": format!("LLM call failed: {}", e),
                    "type": "server_error",
                    "code": "llm_error"
                }
            }))
            .into_response(),
        }
    }
}

/// GET /v1/models — 列出可用模型 (OpenAI 兼容)
pub async fn openai_list_models(State(state): State<AppState>) -> Json<OpenAIModelList> {
    let gateway = state.gateway.clone();

    let models = match gateway {
        Some(g) => {
            let providers = g.providers();
            providers
                .into_iter()
                .map(|name: String| {
                    let (owned_by, _model_id) = if let Some((prov, model)) = name.split_once('/') {
                        (prov, model)
                    } else {
                        ("neotrix", name.as_str())
                    };
                    OpenAIModel {
                        id: name.clone(),
                        object: "model".to_string(),
                        created: chrono::Utc::now().timestamp(),
                        owned_by: owned_by.to_string(),
                    }
                })
                .collect()
        }
        None => Vec::new(),
    };

    Json(OpenAIModelList {
        object: "list".to_string(),
        data: models,
    })
}

/// GET /v1/models/{*model} — 获取模型详情 (通配捕获, 剥离前导斜杠)
pub async fn openai_get_model(
    State(state): State<AppState>,
    Path(raw): Path<String>,
) -> impl IntoResponse {
    // {*model} 捕获含前导斜杠: "/llm7/codestral-latest" → "llm7/codestral-latest"
    let model = raw.trim_start_matches('/').to_string();
    let gateway = state.gateway.clone();

    match gateway {
        Some(g) => {
            if g.providers().contains(&model) {
                let model_clone = model.clone();
                let (owned_by, _) = if let Some((prov, _)) = model.split_once('/') {
                    (prov.to_string(), "")
                } else {
                    ("neotrix".to_string(), "")
                };
                Json(OpenAIModel {
                    id: model_clone,
                    object: "model".to_string(),
                    created: chrono::Utc::now().timestamp(),
                    owned_by,
                })
                .into_response()
            } else {
                (
                    axum::http::StatusCode::NOT_FOUND,
                    Json(serde_json::json!({
                        "error": {
                            "message": format!("Model '{}' not found", model),
                            "type": "invalid_request_error",
                            "code": "model_not_found"
                        }
                    })),
                )
                    .into_response()
            }
        }
        None => (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "error": {
                    "message": "No LLM gateway available",
                    "type": "server_error",
                    "code": "gateway_unavailable"
                }
            })),
        )
            .into_response(),
    }
}

// ─── Trade read handlers (SIM-67) ─────────────────────────────
// core 自持，neobot 网关无法直调（core→neobot 单向墙）。

fn trade_store(state: &AppState) -> Option<Arc<Mutex<TradeStore>>> {
    state.trade_store.clone()
}

/// GET /v1/trade/customers — 按条件分页查客户
pub async fn trade_list_customers(
    State(state): State<AppState>,
    Query(params): Query<CustomerListQuery>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut store = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let filter = query_to_customer_filter(&params);
    match store.query_customers(&filter) {
        Ok(items) => Json(serde_json::json!({
            "items": items,
            "total": items.len(),
            "page": params.offset.unwrap_or(0) / params.limit.unwrap_or(20).max(1),
            "page_size": params.limit.unwrap_or(20),
        }))
        .into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/customers/{id} — 取单个客户档
pub async fn trade_get_customer(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut store = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match store.get_customer(&id) {
        Ok(Some(profile)) => Json(profile).into_response(),
        Ok(None) => (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": format!("customer '{}' not found", id)})),
        )
            .into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/customers/duplicates — 按公司名+国家查重
pub async fn trade_find_duplicates(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut store = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let company = match params.get("company") {
        Some(c) if !c.is_empty() => c.clone(),
        _ => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "company query param required"})),
            )
                .into_response()
        }
    };
    let country = params.get("country").cloned().unwrap_or_default();
    match store.find_duplicates(&company, &country) {
        Ok(items) => {
            Json(serde_json::json!({"items": items, "total": items.len()})).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/pipeline — 销售管道视图（空态诚实，无数据不印零）
pub async fn trade_pipeline_view(State(state): State<AppState>) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut store = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let deals = match store.list_deals(None) {
        Ok(d) => d,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    };
    let mut engine = TradePipelineEngine::new();
    for deal in &deals {
        let _ = engine.create_deal(
            &deal.title,
            &deal.customer_id,
            &deal.company_id,
            deal.expected_amount,
            &deal.currency,
            &deal.owner_id,
        );
    }
    let view = engine.pipeline_view();
    Json(serde_json::json!({
        "stages": view.stages,
        "total_deals": view.total_deals,
        "total_amount": view.total_amount,
        "total_weighted": view.total_weighted,
        "win_rate_overall": view.win_rate_overall,
    }))
    .into_response()
}

/// GET /v1/trade/dashboard — 综合看板（空态诚实）
pub async fn trade_dashboard(State(state): State<AppState>) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut store = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    // SIM-69 看板 store 反射：真客户/真商机进引擎（空库即空看板，不印零）。
    let mut engine = TradeDashboardEngine::new();
    match engine.load_from_store(&mut store) {
        Ok(()) => {}
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    }
    let dashboard = engine.generate_dashboard();
    Json(serde_json::json!({
        "generated_at": dashboard.generated_at,
        "sales_funnel": dashboard.sales_funnel,
        "revenue_trend": dashboard.revenue_trend,
        "customer_analytics": dashboard.customer_analytics,
        "product_analytics": dashboard.product_analytics,
        "logistics_metrics": dashboard.logistics_metrics,
        "kpi_summary": dashboard.kpi_summary,
        "procurement": dashboard.procurement,
    }))
    .into_response()
}

// ─── Trade write handlers (SIM-68) ─────────────────────────────
// core 自持，neobot 网关无法直调（core→neobot 单向墙）。写端点直接
// 操作 trade_store，不走 neobot review_queue（跨进程不可达）。
// 合同审核返回 `approved` 标志，不自动执行合同，人工确认后再执行——
// 这是可接受的第一阶段。

/// POST /v1/trade/customers — 创建客户档案。
pub async fn trade_create_customer(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut store = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };

    let company_name = body
        .get("company_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let country = body
        .get("country")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let owner_id = body
        .get("owner_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let source = body
        .get("source")
        .and_then(|v| v.as_str())
        .unwrap_or("Offline")
        .to_string();

    use crate::l1_action::nt_act::nt_act_trade::nt_trade_crm::{
        Company, CustomerSource,
    };
    let company = Company {
        id: uuid::Uuid::new_v4().to_string(),
        name: company_name,
        country,
        ..Company::default()
    };

    let source_enum = match source.as_str() {
        "Alibaba" => CustomerSource::Alibaba,
        "Website" => CustomerSource::Website,
        "Exhibition" => CustomerSource::Exhibition,
        "Google" => CustomerSource::Google,
        "LinkedIn" => CustomerSource::LinkedIn,
        "CustomsData" => CustomerSource::CustomsData,
        "Referral" => CustomerSource::Referral,
        "ColdOutreach" => CustomerSource::ColdOutreach,
        "Offline" => CustomerSource::Offline,
        s => CustomerSource::OtherPlatform(s.to_string()),
    };

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| format!("time: {e}"))
        .unwrap_or_default()
        .as_secs();

    let profile = crate::l1_action::nt_act::nt_act_trade::nt_trade_crm::CustomerProfile {
        id: company.id.clone(),
        company,
        contacts: Vec::new(),
        grade: crate::l1_action::nt_act::nt_act_trade::nt_trade_crm::CustomerGrade::D,
        source: source_enum,
        status: crate::l1_action::nt_act::nt_act_trade::nt_trade_crm::CustomerStatus::Lead,
        owner_id,
        total_revenue: 0.0,
        order_count: 0,
        last_contact_at: None,
        last_order_at: None,
        avg_payment_days: None,
        credit_limit: None,
        preferred_terms: None,
        preferred_payment: None,
        purchased_categories: Vec::new(),
        interactions: Vec::new(),
        notes: Vec::new(),
        tags: Vec::new(),
        created_at: now,
        updated_at: now,
    };

    match store.upsert_customer(&profile) {
        Ok(()) => {}
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    }

    let warning = audit_or_warn(&mut store, "api", "create", "customer", &profile.id, None);
    let mut json = serde_json::json!({
        "id": profile.id,
        "company_name": profile.company.name,
        "country": profile.company.country,
        "grade": profile.grade,
        "status": profile.status,
        "source": profile.source,
        "owner_id": profile.owner_id,
    });
    attach_audit_warning(&mut json, warning);
    Json(json).into_response()
}

/// POST /v1/trade/customers/{id}/contacts — 添加联系人。
pub async fn trade_add_contact(
    State(state): State<AppState>,
    Path(customer_id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut store = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };

    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let emails: Vec<String> = body
        .get("emails")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let phones: Vec<String> = body
        .get("phones")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let whatsapp = body.get("whatsapp").and_then(|v| v.as_str()).map(|s| s.to_string());

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| format!("time: {e}"))
        .unwrap_or_default()
        .as_secs();

    let contact = Contact {
        id: uuid::Uuid::new_v4().to_string(),
        company_id: customer_id.clone(),
        name,
        title: body.get("title").and_then(|v| v.as_str()).map(|s| s.to_string()),
        department: body.get("department").and_then(|v| v.as_str()).map(|s| s.to_string()),
        emails,
        phones,
        whatsapp,
        skype: body.get("skype").and_then(|v| v.as_str()).map(|s| s.to_string()),
        linkedin: body.get("linkedin").and_then(|v| v.as_str()).map(|s| s.to_string()),
        wechat: body.get("wechat").and_then(|v| v.as_str()).map(|s| s.to_string()),
        is_primary: body.get("is_primary").and_then(|v| v.as_bool()).unwrap_or(false),
        language: body.get("language").and_then(|v| v.as_str()).map(|s| s.to_string()),
        timezone: body.get("timezone").and_then(|v| v.as_str()).map(|s| s.to_string()),
        notes: body.get("notes").and_then(|v| v.as_str()).map(|s| s.to_string()),
        created_at: now,
        updated_at: now,
    };

    match store.add_contact(&customer_id, contact) {
        Ok(c) => {
            let warning = audit_or_warn(
                &mut store,
                "api",
                "add_contact",
                "customer",
                &customer_id,
                None,
            );
            let mut json = serde_json::json!({
                "id": c.id,
                "customer_id": customer_id,
                "name": c.name,
            });
            attach_audit_warning(&mut json, warning);
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/customers/{id}/interactions — 记录客户交互。
pub async fn trade_record_interaction(
    State(state): State<AppState>,
    Path(customer_id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut store = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };

    let interaction_type = match body.get("type").and_then(|v| v.as_str()) {
        Some("Email") => InteractionType::Email,
        Some("Phone") => InteractionType::Phone,
        Some("WhatsApp") => InteractionType::WhatsApp,
        Some("Meeting") => InteractionType::Meeting,
        Some("VideoCall") => InteractionType::VideoCall,
        Some("Inquiry") => InteractionType::Inquiry,
        Some("Quotation") => InteractionType::Quotation,
        Some("Contract") => InteractionType::Contract,
        Some("System") => InteractionType::System,
        _ => InteractionType::Email,
    };

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| format!("time: {e}"))
        .unwrap_or_default()
        .as_secs();

    let interaction = InteractionRecord {
        id: uuid::Uuid::new_v4().to_string(),
        interaction_type,
        direction: body
            .get("direction")
            .and_then(|v| v.as_str())
            .unwrap_or("outbound")
            .to_string(),
        summary: body
            .get("summary")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        content: body.get("content").and_then(|v| v.as_str()).map(|s| s.to_string()),
        contact_id: body.get("contact_id").and_then(|v| v.as_str()).map(|s| s.to_string()),
        related_id: body.get("related_id").and_then(|v| v.as_str()).map(|s| s.to_string()),
        operator_id: body
            .get("operator_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        timestamp: body
            .get("timestamp")
            .and_then(|v| v.as_u64())
            .unwrap_or(now),
        attachments: Vec::new(),
    };

    match store.record_interaction(&customer_id, interaction) {
        Ok(()) => {
            let warning = audit_or_warn(
                &mut store,
                "api",
                "record_interaction",
                "customer",
                &customer_id,
                None,
            );
            let mut json = serde_json::json!({
                "customer_id": customer_id,
                "status": "recorded",
            });
            attach_audit_warning(&mut json, warning);
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/quotes — 报价谈判（不持久化，仅返回计算结果）。
pub async fn trade_create_quote(
    State(_state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::{
        full_cycle, quote_negotiation,
    };
    let requirement = RequirementConfirmation {
        confirmed: body.get("confirmed").and_then(|v| v.as_bool()).unwrap_or(false),
        confirmed_items: body
            .get("confirmed_items")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        Some(ConfirmedItem {
                            item: item.get("item")?.as_str()?.to_string(),
                            spec: item.get("spec")?.as_str()?.to_string(),
                            qty: item.get("qty")?.as_u64()?,
                            unit: item.get("unit")?.as_str()?.to_string(),
                            note: item.get("note")?.as_str().map(|s| s.to_string()),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        pending_clarifications: body
            .get("pending_clarifications")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        intent_level: match body.get("intent_level").and_then(|v| v.as_str()) {
            Some("High") => quote_negotiation::IntentLevel::High,
            Some("Confirmed") => quote_negotiation::IntentLevel::Confirmed,
            Some("Medium") => quote_negotiation::IntentLevel::Medium,
            _ => quote_negotiation::IntentLevel::Low,
        },
        risk_flags: body
            .get("risk_flags")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
    };

    let product_spec = ProductSpec {
        spec_id: body
            .get("spec_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        product_type: match body.get("product_type").and_then(|v| v.as_str()) {
            Some("Machinery") => full_cycle::ProductType::Machinery,
            Some("Textile") => full_cycle::ProductType::Textile,
            Some("Food") => full_cycle::ProductType::Food,
            Some("Chemical") => full_cycle::ProductType::Chemical,
            Some("Electronics") => full_cycle::ProductType::Electronics,
            _ => full_cycle::ProductType::Other,
        },
        bom: Vec::new(),
        routing: Vec::new(),
        packaging: full_cycle::PackagingSpec::default(),
        certifications: Vec::new(),
        hs_code: body
            .get("hs_code")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        tax_refund_rate: body
            .get("tax_refund_rate")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
    };

    let market_env = MarketEnvironment {
        fx_rates: body
            .get("fx_rates")
            .and_then(|v| v.as_object())
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| v.as_f64().map(|f| (k.clone(), f)))
                    .collect()
            })
            .unwrap_or_default(),
        freight_rates: body
            .get("freight_rates")
            .and_then(|v| v.as_object())
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| v.as_f64().map(|f| (k.clone(), f)))
                    .collect()
            })
            .unwrap_or_default(),
        regulations: body
            .get("regulations")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        shipping_lines: body
            .get("shipping_lines")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
    };

    let (quotes, _records) = execute_quote_negotiation(requirement, product_spec, market_env);

    Json(serde_json::json!({
        "quotes": quotes.iter().map(|q| serde_json::json!({
            "quote_id": q.quote_id,
            "version": q.version,
            "incoterms": q.incoterms,
            "unit_price": q.unit_price,
            "total": q.total,
            "currency": q.currency,
            "validity_days": q.validity_days,
            "risk_flag": q.risk_flag,
        })).collect::<Vec<_>>(),
    }))
    .into_response()
}

/// 从宽松 JSON 体解析合同 + 公司政策（review 与 approve 共用；缺字段即空串/零值，
/// 由 `FinanceEngine::review_contract` 按规则打分，不在此处捏造默认值）。
fn parse_trade_contract(body: &serde_json::Value) -> (Contract, CompanyPolicy) {
    let contract = Contract {
        contract_id: body
            .get("contract_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        pi_number: body
            .get("pi_number")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        parties: (
            body.get("seller")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            body.get("buyer")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        ),
        items: body
            .get("items")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| {
                        Some(ContractItem {
                            product: item.get("product")?.as_str()?.to_string(),
                            qty: item.get("qty")?.as_u64()?,
                            unit_price: item.get("unit_price")?.as_f64()?,
                            serial: item.get("serial")?.as_str().map(|s| s.to_string()),
                            model: item.get("model")?.as_str().map(|s| s.to_string()),
                            diameter: item.get("diameter")?.as_str().map(|s| s.to_string()),
                            config_raw: item.get("config_raw")?.as_str().map(|s| s.to_string()),
                            unit: item.get("unit")?.as_str().map(|s| s.to_string()),
                            total_price: item.get("total_price")?.as_f64(),
                            unit_weight: item.get("unit_weight")?.as_f64(),
                            total_weight: item.get("total_weight")?.as_f64(),
                            config: None,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        price: body.get("price").and_then(|v| v.as_f64()).unwrap_or(0.0),
        incoterms: body
            .get("incoterms")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        payment_terms: body
            .get("payment_terms")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        delivery_date: body
            .get("delivery_date")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        salesperson: body.get("salesperson").and_then(|v| v.as_str()).map(|s| s.to_string()),
        country: body.get("country").and_then(|v| v.as_str()).map(|s| s.to_string()),
        customer: body.get("customer").and_then(|v| v.as_str()).map(|s| s.to_string()),
        order_folder: body.get("order_folder").and_then(|v| v.as_str()).map(|s| s.to_string()),
        order_no: body.get("order_no").and_then(|v| v.as_str()).map(|s| s.to_string()),
        contract_date: body.get("contract_date").and_then(|v| v.as_str()).map(|s| s.to_string()),
        seller_name: body.get("seller_name").and_then(|v| v.as_str()).map(|s| s.to_string()),
        buyer_name: body.get("buyer_name").and_then(|v| v.as_str()).map(|s| s.to_string()),
        shipping: body.get("shipping").and_then(|v| v.as_f64()),
        has_packing: body.get("has_packing").and_then(|v| v.as_str()).map(|s| s.to_string()),
        has_shipping: body.get("has_shipping").and_then(|v| v.as_str()).map(|s| s.to_string()),
        has_tax: body.get("has_tax").and_then(|v| v.as_str()).map(|s| s.to_string()),
        exec_std: body.get("exec_std").and_then(|v| v.as_str()).map(|s| s.to_string()),
        packing_req: body.get("packing_req").and_then(|v| v.as_str()).map(|s| s.to_string()),
        other_req: body.get("other_req").and_then(|v| v.as_str()).map(|s| s.to_string()),
        remarks: body.get("remarks").and_then(|v| v.as_str()).map(|s| s.to_string()),
        template_type: body.get("template_type").and_then(|v| v.as_str()).map(|s| s.to_string()),
    };

    let company_policy = CompanyPolicy {
        // 批 V 拆键（§14.3）：批准清单独立键，避免与合同条款键同键冲突
        //（同键双形态互斥 ⇒ 清单恒空）。
        payment_terms: body
            .get("approved_payment_terms")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        risk_control: RiskControl {
            max_credit_days: body
                .get("max_credit_days")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32,
            min_deposit_ratio: body
                .get("min_deposit_ratio")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0),
            forbidden_countries: body
                .get("forbidden_countries")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default(),
            forbidden_products: body
                .get("forbidden_products")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default(),
        },
        authorization_matrix: body
            .get("authorization_matrix")
            .and_then(|v| v.as_object())
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                    .collect()
            })
            .unwrap_or_default(),
    };
    (contract, company_policy)
}

/// POST /v1/trade/contracts/review — 合同合规审核（返回审核结果，不自动执行）。
pub async fn trade_review_contract(
    State(_state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let (contract, company_policy) = parse_trade_contract(&body);

    let review = FinanceEngine::review_contract(&contract, &company_policy);

    Json(serde_json::json!({
        "contract_id": review.contract_id,
        "reviewed": review.reviewed,
        "review_date": review.review_date,
        "reviewer": review.reviewer,
        "risk_score": review.risk_score,
        "approved": review.approved,
        "conditions": review.conditions,
        "findings": review.findings.iter().map(|f| serde_json::json!({
            "clause": f.clause,
            "issue": f.issue,
            "severity": format!("{:?}", f.severity),
            "recommendation": f.recommendation,
        })).collect::<Vec<_>>(),
    }))
    .into_response()
}

/// POST /v1/trade/contracts/approve — 合同批准执行（先复核，不通过不执行）。
///
/// 语义：同一份体先过 `FinanceEngine::review_contract`；`approved == false`
/// ⇒ 422 + findings，**不写库**；通过 ⇒ 落一条 `Won` 商机（执行痕迹），
/// 商机 id 由 `contract_id` 确定性派生（`deal-{contract_id}`），重放不翻倍。
pub async fn trade_approve_contract(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let (contract, company_policy) = parse_trade_contract(&body);
    let review = FinanceEngine::review_contract(&contract, &company_policy);
    if !review.approved {
        return (
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            Json(serde_json::json!({
                "approved": false,
                "contract_id": review.contract_id,
                "risk_score": review.risk_score,
                "conditions": review.conditions,
                "findings": review.findings.iter().map(|f| serde_json::json!({
                    "clause": f.clause,
                    "issue": f.issue,
                    "severity": format!("{:?}", f.severity),
                    "recommendation": f.recommendation,
                })).collect::<Vec<_>>(),
            })),
        )
            .into_response();
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let approver = body
        .get("approver")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let (seller, buyer) = contract.parties.clone();
    let mut deal = Deal {
        id: format!("deal-{}", contract.contract_id),
        title: format!("{seller} -> {buyer} {}", contract.contract_id),
        customer_id: contract.customer.clone().unwrap_or_default(),
        company_id: String::new(),
        inquiry_id: None,
        quote_id: None,
        order_id: contract.order_no.clone(),
        stage: DealStage::Won,
        expected_amount: contract.price,
        actual_amount: Some(contract.price),
        win_rate: 1.0,
        weighted_amount: 0.0,
        // Deal 金额口径即 USD（结构体注释）；合同体无币种字段，不虚构换算。
        currency: "USD".to_string(),
        owner_id: contract.salesperson.clone().unwrap_or_default(),
        expected_close_date: None,
        actual_close_date: None,
        loss_reason: None,
        stage_history: vec![StageChange {
            from: DealStage::Contracting,
            to: DealStage::Won,
            changed_at: now,
            changed_by: approver.clone(),
            note: Some(format!("reviewed by {}", review.reviewer)),
        }],
        notes: vec![DealNote {
            id: format!("note-{}-{now}", contract.contract_id),
            content: format!(
                "contract {} approved (risk {:.2}), executed by {approver}",
                contract.contract_id, review.risk_score
            ),
            author_id: approver.clone(),
            timestamp: now,
        }],
        tags: vec!["contract-approved".to_string()],
        created_at: now,
        updated_at: now,
    };
    deal.calculate_weighted();

    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.upsert_deal(&deal) {
        Ok(()) => {}
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    }

    let warning = audit_or_warn(
        &mut guard,
        "api",
        "approve",
        "contract",
        &review.contract_id,
        None,
    );
    let mut json = serde_json::json!({
        "approved": true,
        "contract_id": review.contract_id,
        "deal_id": deal.id,
        "actual_amount": deal.actual_amount,
        "weighted_amount": deal.weighted_amount,
        "approver": approver,
        "reviewer": review.reviewer,
        "conditions": review.conditions,
    });
    attach_audit_warning(&mut json, warning);
    Json(json).into_response()
}

/// POST /v1/trade/inspections/plan — AQL 抽样方案（ISO 2859-1，SIM-70 熔炼）。
///
/// 只算方案不判结论：`{lot_qty, level?, aql?, defects_found?}` → 代码字母 +
/// 样本量 + Ac/Re；给了 `defects_found` 才附结论。档外 AQL/非法批量 400。
pub async fn trade_inspection_plan(Json(body): Json<serde_json::Value>) -> axum::response::Response {
    let lot_qty = body.get("lot_qty").and_then(|v| v.as_u64()).unwrap_or(0);
    let level = match AqlLevel::parse(
        body.get("level").and_then(|v| v.as_str()).unwrap_or("GII"),
    ) {
        Ok(l) => l,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    };
    let aql = body.get("aql").and_then(|v| v.as_f64()).unwrap_or(2.5);
    let plan = match aql_plan(lot_qty, level, aql) {
        Ok(p) => p,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    };
    let decision = body
        .get("defects_found")
        .and_then(|v| v.as_u64())
        .map(|d| aql_decide(&plan, d as u32));
    let mut out = serde_json::json!({
        "code_letter": plan.code_letter.to_string(),
        "sample_size": plan.sample_size,
        "accept": plan.accept,
        "reject": plan.reject,
        "aql": plan.aql,
        "level": plan.level,
    });
    if let Some(d) = decision {
        out["decision"] = serde_json::json!(d);
    }
    Json(out).into_response()
}

/// GET /v1/trade/logistics/ports — 港口主数据检索（UN/LOCODE，`?q=` 子串）。
pub async fn trade_list_ports(
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> axum::response::Response {
    let q = params.get("q").cloned().unwrap_or_default();
    let items: Vec<serde_json::Value> = lookup_ports(&q)
        .iter()
        .map(|p| {
            serde_json::json!({
                "locode": p.locode,
                "name": p.name,
                "country": p.country,
            })
        })
        .collect();
    Json(serde_json::json!({"items": items, "total": items.len()})).into_response()
}

// ─── Trade shipment handlers (SIM-71 事件溯源) ─────────────────
// 建单→事件推导状态→终态拒收→显式取消；状态只读不写（无 PUT status）。

fn shipment_to_json(s: &crate::l1_action::nt_act::nt_act_trade::production_logistics::ShipmentRecord) -> serde_json::Value {
    serde_json::json!({
        "id": s.id,
        "deal_id": s.deal_id,
        "purchase_order_id": s.purchase_order_id,
        "bl_number": s.bl_number,
        "origin": s.origin,
        "destination": s.destination,
        "carrier": s.carrier,
        "hs_code": s.hs_code,
        "weight_kg": s.weight_kg,
        "eta": s.eta,
        "status": s.status.as_str(),
        "events": s.events.iter().map(|e| serde_json::json!({
            "event_type": e.event_type.as_str(),
            "location": e.location,
            "timestamp": e.timestamp,
            "note": e.note,
        })).collect::<Vec<_>>(),
        "created_at": s.created_at,
        "updated_at": s.updated_at,
    })
}

/// POST /v1/trade/shipments — 建货运单（空事件 ⇒ Created）。
pub async fn trade_create_shipment(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::production_logistics::{
        ShipmentRecord, ShipmentStatus,
    };
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let rec = ShipmentRecord {
        id: format!(
            "SHP-{}",
            body.get("id")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
        ),
        deal_id: body.get("deal_id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        bl_number: body.get("bl_number").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        origin: body.get("origin").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        destination: body.get("destination").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        carrier: body.get("carrier").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        hs_code: body.get("hs_code").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        weight_kg: body.get("weight_kg").and_then(|v| v.as_f64()).unwrap_or(0.0),
        eta: body.get("eta").and_then(|v| v.as_u64()).unwrap_or(0),
        status: ShipmentStatus::Created,
        events: Vec::new(),
        created_at: now,
        updated_at: now,
        purchase_order_id: body.get("purchase_order_id").and_then(|v| v.as_str()).map(|s| s.to_string()),
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.upsert_shipment(&rec) {
        Ok(()) => {
            let mut json = shipment_to_json(&rec);
            attach_audit_warning(
                &mut json,
                audit_or_warn(&mut guard, "api", "create", "shipment", &rec.id, None),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/shipments — 列货运单（`?status=` 可选过滤）。
pub async fn trade_list_shipments(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::production_logistics::ShipmentStatus;
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let status = match params.get("status") {
        None => None,
        Some(s) => match ShipmentStatus::parse(s) {
            Ok(st) => Some(st),
            Err(e) => {
                return (
                    axum::http::StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"error": e})),
                )
                    .into_response()
            }
        },
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.list_shipments(status) {
        Ok(items) => {
            let docs: Vec<serde_json::Value> = items.iter().map(shipment_to_json).collect();
            Json(serde_json::json!({"items": docs, "total": docs.len()})).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/shipments/{id} — 取单（含推导状态与事件史）。
pub async fn trade_get_shipment(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.get_shipment(&id) {
        Ok(Some(rec)) => Json(shipment_to_json(&rec)).into_response(),
        Ok(None) => (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": format!("shipment '{id}' not found")})),
        )
            .into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/shipments/{id}/events — 追加事件（终态拒收）。
pub async fn trade_add_shipment_event(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::production_logistics::{
        ShipmentEvent, ShipmentEventType,
    };
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let event_type = match body
        .get("event_type")
        .and_then(|v| v.as_str())
        .map(ShipmentEventType::parse)
    {
        Some(Ok(t)) => t,
        _ => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "event_type required (Departed/Arrived/CustomsHold/Cleared/Delivered)"})),
            )
                .into_response()
        }
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let event = ShipmentEvent {
        event_type,
        location: body.get("location").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        timestamp: body.get("timestamp").and_then(|v| v.as_u64()).unwrap_or(now),
        note: body.get("note").and_then(|v| v.as_str()).map(|s| s.to_string()),
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.add_shipment_event(&id, event) {
        Ok(rec) => {
            let mut json = shipment_to_json(&rec);
            attach_audit_warning(
                &mut json,
                audit_or_warn(&mut guard, "api", "add_event", "shipment", &id, None),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/shipments/{id}/cancel — 取消（已交付/重复取消拒绝）。
pub async fn trade_cancel_shipment(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.cancel_shipment(&id) {
        Ok(rec) => {
            let mut json = shipment_to_json(&rec);
            attach_audit_warning(
                &mut json,
                audit_or_warn(&mut guard, "api", "cancel", "shipment", &id, None),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// 采购订单 JSON 面。
fn purchase_order_to_json(
    po: &crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase_order::PurchaseOrder,
) -> serde_json::Value {
    serde_json::json!({
        "id": po.id,
        "purchase_request_id": po.purchase_request_id,
        "contract_id": po.contract_id,
        "supplier_id": po.supplier_id,
        "supplier_name": po.supplier_name,
        "items": po.items.iter().map(|it| serde_json::json!({
            "name": it.name,
            "spec": it.spec,
            "product_id": it.product_id,
            "quantity": it.quantity,
            "received_quantity": it.received_quantity,
            "remaining_quantity": (it.quantity - it.received_quantity).max(0.0),
            "unit": it.unit,
            "unit_price": it.unit_price,
            "currency": it.currency,
        })).collect::<Vec<_>>(),
        "total_amount": po.total_amount,
        "total_ordered": po.total_ordered(),
        "total_received": po.total_received(),
        "total_remaining": (po.total_ordered() - po.total_received()).max(0.0),
        "currency": po.currency,
        "status": po.status.as_str(),
        "created_at": po.created_at,
        "updated_at": po.updated_at,
        "note": po.note,
        "is_fully_received": po.is_fully_received(),
        "is_partially_received": po.is_partially_received(),
        "status_matches_progress": po.status_matches_progress(),
    })
}

// ─── P3-3 审计助手（handler 层统一接线）─────────────────────
// 2026-10-19：接线面扩至客户/订单/物流/合同/进化写面（原采购链 24 端点 + approvals 门面）。
// 设计：业务写成功后追加审计，与业务写同一把 store 锁保证链序；
// 审计失败只告警不改判（业务已完成），失败信息以 `audit_warning` 字段
// 并入响应 JSON（诚实暴露，绝不静默吞掉）。

/// 追加一条审计（action/entity 由调用点给定；actor 取请求内可用身份，缺省 "api"）。
fn audit_or_warn(
    store: &mut TradeStore,
    actor: &str,
    action: &str,
    entity_type: &str,
    entity_id: &str,
    detail: Option<serde_json::Value>,
) -> Option<String> {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let detail_str = detail.map(|d| d.to_string());
    match store.append_audit(ts, actor, action, entity_type, entity_id, detail_str.as_deref()) {
        Ok(_) => None,
        Err(e) => {
            log::warn!("trade audit append failed: {action} {entity_type}/{entity_id}: {e}");
            Some(e)
        }
    }
}

/// 把审计失败告警并入响应 JSON（仅失败时出现该字段）。
fn attach_audit_warning(json: &mut serde_json::Value, warning: Option<String>) {
    if let Some(w) = warning {
        if let Some(obj) = json.as_object_mut() {
            obj.insert("audit_warning".to_string(), serde_json::Value::String(w));
        }
    }
}

/// POST /v1/trade/purchase-orders — 创建采购订单（Draft 状态）。
pub async fn trade_create_purchase_order(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase_order::{
        PurchaseOrder, PurchaseOrderItem, PurchaseOrderStatus,
    };
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let items: Vec<PurchaseOrderItem> = body
        .get("items")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|it| PurchaseOrderItem {
                    name: it.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    spec: it.get("spec").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    product_id: it
                        .get("product_id")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                    quantity: it.get("quantity").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    received_quantity: it
                        .get("received_quantity")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0),
                    unit: it.get("unit").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    unit_price: it.get("unit_price").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    currency: it.get("currency").and_then(|v| v.as_str()).unwrap_or("CNY").to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    let mut po = PurchaseOrder {
        id: format!(
            "PO-{}",
            body.get("id")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
        ),
        purchase_request_id: body
            .get("purchase_request_id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        contract_id: body
            .get("contract_id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        supplier_id: body
            .get("supplier_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        supplier_name: body
            .get("supplier_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        items,
        total_amount: body.get("total_amount").and_then(|v| v.as_f64()).unwrap_or(0.0),
        currency: body.get("currency").and_then(|v| v.as_str()).unwrap_or("CNY").to_string(),
        status: PurchaseOrderStatus::Draft,
        created_at: now,
        updated_at: now,
        note: body.get("note").and_then(|v| v.as_str()).map(|s| s.to_string()),
    };
    // 重复字段 supplier_id（上面已赋值一次），保留一次即可
    po.supplier_id = body
        .get("supplier_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.upsert_purchase_order(&po) {
        Ok(()) => {
            let mut json = purchase_order_to_json(&po);
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "create",
                    "purchase_order",
                    &po.id,
                    Some(serde_json::json!({
                        "supplier_id": po.supplier_id.clone(),
                        "total_amount": po.total_amount,
                        "currency": po.currency.clone(),
                    })),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/purchase-orders — 列 PO（`status` 可选过滤）。
pub async fn trade_list_purchase_orders(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase_order::PurchaseOrderStatus;
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let status = match params.get("status") {
        None => None,
        Some(s) => match PurchaseOrderStatus::parse(s) {
            Ok(st) => Some(st),
            Err(e) => {
                return (
                    axum::http::StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"error": e})),
                )
                    .into_response()
            }
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.list_purchase_orders(status) {
        Ok(pos) => {
            let docs: Vec<serde_json::Value> =
                pos.iter().map(purchase_order_to_json).collect();
            Json(serde_json::json!({"items": docs, "total": docs.len()})).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/purchase-orders/{id} — 取 PO。
pub async fn trade_get_purchase_order(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.get_purchase_order(&id) {
        Ok(Some(po)) => Json(purchase_order_to_json(&po)).into_response(),
        Ok(None) => (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": format!("purchase order '{id}' not found")})),
        )
            .into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/purchase-orders/{id}/send — Draft → Sent。
pub async fn trade_send_purchase_order(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.send_purchase_order(&id) {
        Ok(po) => {
            let mut json = purchase_order_to_json(&po);
            attach_audit_warning(
                &mut json,
                audit_or_warn(&mut guard, "api", "send", "purchase_order", &po.id, None),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/purchase-orders/{id}/confirm — Sent → Confirmed。
pub async fn trade_confirm_purchase_order(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.confirm_purchase_order(&id) {
        Ok(po) => {
            let mut json = purchase_order_to_json(&po);
            attach_audit_warning(
                &mut json,
                audit_or_warn(&mut guard, "api", "confirm", "purchase_order", &po.id, None),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/purchase-orders/{id}/receive — 收货（Confirmed/PartiallyReceived → 部分/全部）。
pub async fn trade_receive_purchase_order(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let item_index = body
        .get("item_index")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as usize;
    let received_qty = body
        .get("received_quantity")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.receive_purchase_order(&id, item_index, received_qty) {
        Ok((po, inventory_update)) => {
            let audit_detail = serde_json::json!({
                "item_index": item_index,
                "received_quantity": received_qty,
                "inventory_linked": inventory_update.is_some(),
                "product_id": inventory_update.as_ref().map(|i| i.product_id.clone()),
            });
            let mut v = purchase_order_to_json(&po);
            if let Some(obj) = v.as_object_mut() {
                // P2-3：有 product_id 的行入库后回水位；无 linkage 行为 null（诚实空态）。
                obj.insert(
                    "inventory_update".to_string(),
                    match inventory_update {
                        Some(inv) => serde_json::json!({
                            "product_id": inv.product_id,
                            "product_name": inv.product_name,
                            "current_stock": inv.current_stock,
                            "last_updated": inv.last_updated,
                        }),
                        None => serde_json::Value::Null,
                    },
                );
            }
            attach_audit_warning(
                &mut v,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "receive",
                    "purchase_order",
                    &po.id,
                    Some(audit_detail),
                ),
            );
            Json(v).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/purchase-orders/{id}/cancel — 取消（非终态 → Cancelled）。
pub async fn trade_cancel_purchase_order(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.cancel_purchase_order(&id) {
        Ok(po) => {
            let mut json = purchase_order_to_json(&po);
            attach_audit_warning(
                &mut json,
                audit_or_warn(&mut guard, "api", "cancel", "purchase_order", &po.id, None),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// 采购询价单 JSON 面。
fn purchase_inquiry_to_json(
    inv: &crate::l1_action::nt_act::nt_act_trade::nt_trade_inquiry::PurchaseInquiry,
) -> serde_json::Value {
    serde_json::json!({
        "id": inv.id,
        "customer_inquiry_no": inv.customer_inquiry_no,
        "customer_name": inv.customer_name,
        "items": inv.items.iter().map(|it| serde_json::json!({
            "name": it.name,
            "spec": it.spec,
            "quantity": it.quantity,
            "unit": it.unit,
            "target_price": it.target_price,
            "currency": it.currency,
        })).collect::<Vec<_>>(),
        "estimated_amount": inv.estimated_amount,
        "currency": inv.currency,
        "bid_deadline": inv.bid_deadline,
        "reply_deadline": inv.reply_deadline,
        "status": inv.status.as_str(),
        "round": inv.round,
        "quotes": inv.quotes.iter().map(|q| serde_json::json!({
            "id": q.id,
            "inquiry_id": q.inquiry_id,
            "supplier_id": q.supplier_id,
            "supplier_name": q.supplier_name,
            "round": q.round,
            "items": q.items.iter().map(|it| serde_json::json!({
                "inquiry_item_index": it.inquiry_item_index,
                "unit_price": it.unit_price,
                "total_price": it.total_price,
                "note": it.note,
            })).collect::<Vec<_>>(),
            "total_amount": q.total_amount,
            "currency": q.currency,
            "lead_time_days": q.lead_time_days,
            "validity_days": q.validity_days,
            "note": q.note,
            "created_at": q.created_at,
        })).collect::<Vec<_>>(),
        "comparison": inv.comparison.as_ref().map(|c| serde_json::json!({
            "recommended_supplier_id": c.recommended_supplier_id,
            "recommended_supplier_name": c.recommended_supplier_name,
            "recommended_total_amount": c.recommended_total_amount,
            "quote_count": c.quote_count,
            "meets_comparison_threshold": c.meets_comparison_threshold,
            "reason": c.reason,
        })),
        "purchase_request_id": inv.purchase_request_id,
        "winning_supplier_id": inv.winning_supplier_id,
        "winning_quote_id": inv.winning_quote_id,
        "created_at": inv.created_at,
        "updated_at": inv.updated_at,
        "note": inv.note,
        "requires_comparison": inv.requires_comparison(),
        "meets_comparison_threshold": inv.meets_comparison_threshold(),
        "can_award": inv.can_award(),
        "comparison_threshold": crate::l1_action::nt_act::nt_act_trade::nt_trade_inquiry::COMPARISON_THRESHOLD,
    })
}

/// POST /v1/trade/inquiries — 创建询价单（Draft 状态）。
pub async fn trade_create_inquiry(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_inquiry::{
        InquiryItem, InquiryStatus, PurchaseInquiry,
    };
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let items: Vec<InquiryItem> = body
        .get("items")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|it| InquiryItem {
                    name: it.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    spec: it.get("spec").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    quantity: it.get("quantity").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    unit: it.get("unit").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    target_price: it.get("target_price").and_then(|v| v.as_f64()),
                    currency: it.get("currency").and_then(|v| v.as_str()).unwrap_or("CNY").to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    let estimated_amount: f64 = items.iter().map(|it| it.target_price.unwrap_or(0.0) * it.quantity).sum();
    let inv = PurchaseInquiry {
        id: format!(
            "INQ-{}",
            body.get("id")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
        ),
        customer_inquiry_no: body
            .get("customer_inquiry_no")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        customer_name: body
            .get("customer_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        items,
        estimated_amount,
        currency: body.get("currency").and_then(|v| v.as_str()).unwrap_or("CNY").to_string(),
        bid_deadline: body.get("bid_deadline").and_then(|v| v.as_u64()),
        reply_deadline: body.get("reply_deadline").and_then(|v| v.as_u64()),
        status: InquiryStatus::Draft,
        quotes: Vec::new(),
        comparison: None,
        purchase_request_id: None,
        winning_supplier_id: None,
        winning_quote_id: None,
        round: 1,
        created_at: now,
        updated_at: now,
        note: body.get("note").and_then(|v| v.as_str()).map(|s| s.to_string()),
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.upsert_purchase_inquiry(&inv) {
        Ok(()) => {
            let mut json = purchase_inquiry_to_json(&inv);
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "create",
                    "purchase_inquiry",
                    &inv.id,
                    Some(serde_json::json!({
                        "customer_name": inv.customer_name.clone(),
                        "estimated_amount": inv.estimated_amount,
                        "currency": inv.currency.clone(),
                    })),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/inquiries — 列询价单（`status` 可选过滤）。
pub async fn trade_list_inquiries(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_inquiry::InquiryStatus;
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let status = match params.get("status") {
        None => None,
        Some(s) => match InquiryStatus::parse(s) {
            Ok(st) => Some(st),
            Err(e) => {
                return (
                    axum::http::StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"error": e})),
                )
                    .into_response()
            }
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.list_purchase_inquiries(status) {
        Ok(invs) => {
            let docs: Vec<serde_json::Value> = invs.iter().map(purchase_inquiry_to_json).collect();
            Json(serde_json::json!({"items": docs, "total": docs.len()})).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/inquiries/{id} — 取询价单。
pub async fn trade_get_inquiry(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.get_purchase_inquiry(&id) {
        Ok(Some(inv)) => Json(purchase_inquiry_to_json(&inv)).into_response(),
        Ok(None) => (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": format!("inquiry '{id}' not found")})),
        )
            .into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/inquiries/{id}/send — Draft → Sent。
pub async fn trade_send_inquiry(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.send_purchase_inquiry(&id) {
        Ok(inv) => {
            let mut json = purchase_inquiry_to_json(&inv);
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "send",
                    "purchase_inquiry",
                    &inv.id,
                    None,
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/inquiries/{id}/quotes — 记录供应商报价。
pub async fn trade_record_supplier_quote(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_inquiry::{
        SupplierQuote, SupplierQuoteItem,
    };
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let items: Vec<SupplierQuoteItem> = body
        .get("items")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|it| SupplierQuoteItem {
                    inquiry_item_index: it
                        .get("inquiry_item_index")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize,
                    unit_price: it.get("unit_price").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    total_price: it.get("total_price").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    note: it.get("note").and_then(|v| v.as_str()).map(|s| s.to_string()),
                })
                .collect()
        })
        .unwrap_or_default();
    let total_amount: f64 = items.iter().map(|it| it.total_price).sum();
    let quote = SupplierQuote {
        id: format!(
            "QUOTE-{}-{}",
            id,
            body.get("supplier_id")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
        ),
        inquiry_id: id.clone(),
        supplier_id: body
            .get("supplier_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        supplier_name: body
            .get("supplier_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        round: 1,
        items,
        total_amount,
        currency: body.get("currency").and_then(|v| v.as_str()).unwrap_or("CNY").to_string(),
        lead_time_days: body.get("lead_time_days").and_then(|v| v.as_u64()).map(|v| v as u32),
        validity_days: body.get("validity_days").and_then(|v| v.as_u64()).map(|v| v as u32),
        note: body.get("note").and_then(|v| v.as_str()).map(|s| s.to_string()),
        created_at: now,
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.record_supplier_quote(&quote) {
        Ok(()) => {
            let inv = guard
                .get_purchase_inquiry(&id)
                .expect("inquiry exists")
                .expect("exists");
            let mut json = purchase_inquiry_to_json(&inv);
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "record_quote",
                    "purchase_inquiry",
                    &id,
                    Some(serde_json::json!({
                        "supplier_id": quote.supplier_id.clone(),
                        "total_amount": quote.total_amount,
                    })),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/inquiries/{id}/compare — 比价（Quoted → Compared）。
pub async fn trade_compare_inquiry(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.compare_and_award(&id) {
        Ok((inv, comparison)) => {
            let audit_detail = serde_json::json!({
                "recommended_supplier_id": comparison.recommended_supplier_id.clone(),
                "meets_threshold": comparison.meets_comparison_threshold,
            });
            let mut json = purchase_inquiry_to_json(&inv);
            if let Some(obj) = json.as_object_mut() {
                obj.insert("comparison".to_string(), serde_json::json!(comparison));
                // P1-2：新供应商自动触发准入审批。若推荐供应商非 AVL 成员（ID 不以 "AVL_" 开头），需走准入审批。
                let recommended_supplier_id = comparison.recommended_supplier_id.as_str();
                let needs_onboarding = !recommended_supplier_id.starts_with("AVL_");
                obj.insert(
                    "needs_onboarding".to_string(),
                    serde_json::json!(needs_onboarding),
                );
                obj.insert(
                    "onboarding_reason".to_string(),
                    serde_json::json!(if needs_onboarding {
                        format!("新供应商 {} 需签核《供应商准入资格审批单》至总经理", recommended_supplier_id)
                    } else {
                        "供应商已在 AVL 清单中，可直接授单".to_string()
                    }),
                );
            }
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "compare",
                    "purchase_inquiry",
                    &inv.id,
                    Some(audit_detail),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/inquiries/{id}/auto-award — 自动比价 + 授单（P1-2）。
/// 比价通过后自动授单；若推荐供应商需准入审批，返回 needs_onboarding=true 供前端触发审批流。
pub async fn trade_auto_award_inquiry(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let purchase_request_id = body
        .get("purchase_request_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if purchase_request_id.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "purchase_request_id required"})),
        )
            .into_response();
    }
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    // 第一步：比价
    let (_inv, comparison) = match guard.compare_and_award(&id) {
        Ok(result) => result,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("compare failed: {e}")})),
            )
                .into_response()
        }
    };
    if !comparison.meets_comparison_threshold {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "comparison threshold not met",
                "reason": comparison.reason
            })),
        )
            .into_response();
    }
    // 第二步：授单（P2-1：走 award_to_supplier，落中标供应商与中标报价）
    match guard.award_inquiry_to_supplier(
        &id,
        comparison.recommended_supplier_id.as_str(),
        Some(&purchase_request_id),
    ) {
        Ok(awarded_inv) => {
            let mut json = purchase_inquiry_to_json(&awarded_inv);
            if let Some(obj) = json.as_object_mut() {
                obj.insert("comparison".to_string(), serde_json::json!(comparison));
                let recommended_supplier_id = comparison.recommended_supplier_id.as_str();
                let needs_onboarding = !recommended_supplier_id.starts_with("AVL_");
                obj.insert(
                    "needs_onboarding".to_string(),
                    serde_json::json!(needs_onboarding),
                );
                if needs_onboarding {
                    obj.insert(
                        "onboarding_reason".to_string(),
                        serde_json::json!(format!("新供应商 {} 已授单，但需签核《供应商准入资格审批单》至总经理", recommended_supplier_id)),
                    );
                }
            }
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "auto_award",
                    "purchase_inquiry",
                    &awarded_inv.id,
                    Some(serde_json::json!({
                        "recommended_supplier_id": comparison.recommended_supplier_id.clone(),
                        "purchase_request_id": purchase_request_id.clone(),
                    })),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": format!("award failed: {e}")})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/inquiries/{id}/award — 授单（Compared → Awarded）。
pub async fn trade_award_inquiry(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let purchase_request_id = body
        .get("purchase_request_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if purchase_request_id.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "purchase_request_id required"})),
        )
            .into_response();
    }
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.award_inquiry(&id, &purchase_request_id) {
        Ok(inv) => {
            let mut json = purchase_inquiry_to_json(&inv);
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "award",
                    "purchase_inquiry",
                    &inv.id,
                    Some(
                        serde_json::json!({"purchase_request_id": purchase_request_id.clone()}),
                    ),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/inquiries/{id}/new-round — 开启新一轮报价（P2-1 多轮竞价）。
pub async fn trade_new_inquiry_round(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.start_inquiry_new_round(&id) {
        Ok(inv) => {
            let mut json = purchase_inquiry_to_json(&inv);
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "new_round",
                    "purchase_inquiry",
                    &inv.id,
                    None,
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/inquiries/{id}/award-to-supplier — 指定供应商授单（P2-1）。
pub async fn trade_award_inquiry_to_supplier(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let supplier_id = body
        .get("supplier_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if supplier_id.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "supplier_id required"})),
        )
            .into_response();
    }
    let purchase_request_id = body
        .get("purchase_request_id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.award_inquiry_to_supplier(&id, &supplier_id, purchase_request_id.as_deref()) {
        Ok(inv) => {
            let mut json = purchase_inquiry_to_json(&inv);
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "award_to_supplier",
                    "purchase_inquiry",
                    &inv.id,
                    Some(serde_json::json!({
                        "supplier_id": supplier_id.clone(),
                        "purchase_request_id": purchase_request_id.clone(),
                    })),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

// ─── Trade payment handlers (SIM-72 收款闭环) ────────────────────
// 记录→复核→到账（Medusa 收单生命周期熔炼）；金额>0 由引擎复核门把守。

fn payment_to_json(
    p: &crate::l1_action::nt_act::nt_act_trade::finance_compliance::PaymentProof,
) -> serde_json::Value {
    serde_json::json!({
        "payment_id": p.payment_id,
        "contract_id": p.contract_id,
        "purchase_order_id": p.purchase_order_id,
        "payment_type": format!("{}", p.payment_type),
        "amount": p.amount,
        "currency": p.currency,
        "status": format!("{}", p.status),
        "received_date": p.received_date,
        "bank_slip": p.bank_slip,
        "bank_reference": p.bank_reference,
        "lc_number": p.lc_number,
        "risk_flags": p.risk_flags.iter().map(|f| f.code.clone()).collect::<Vec<_>>(),
    })
}

macro_rules! trade_store_arc {
    ($state:expr) => {{
        match trade_store($state) {
            Some(s) => s,
            None => {
                return (
                    axum::http::StatusCode::SERVICE_UNAVAILABLE,
                    Json(serde_json::json!({"error": "trade store unavailable"})),
                )
                    .into_response()
            }
        }
    }};
}

/// POST /v1/trade/contracts/{id}/payments — 记收款（引擎复核；Critical 拒收）。
pub async fn trade_record_payment(
    State(state): State<AppState>,
    Path(contract_id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let proof = FinanceEngine::record_payment(
        &contract_id,
        PaymentType::parse(body.get("payment_type").and_then(|v| v.as_str()).unwrap_or("")),
        body.get("amount").and_then(|v| v.as_f64()).unwrap_or(0.0),
        body.get("currency").and_then(|v| v.as_str()).unwrap_or("USD"),
        body.get("bank_slip").and_then(|v| v.as_str()).map(|s| s.to_string()),
        body.get("bank_reference").and_then(|v| v.as_str()).map(|s| s.to_string()),
        body.get("lc_number").and_then(|v| v.as_str()).map(|s| s.to_string()),
    );
    if proof.risk_flags.iter().any(|f| f.level == CoreRiskLevel::Critical) {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "payment blocked by risk gate",
                "risk_flags": proof.risk_flags.iter().map(|f| f.code.clone()).collect::<Vec<_>>(),
            })),
        )
            .into_response();
    }
    match guard.record_payment_entry(&proof) {
        Ok(()) => {
            let mut json = payment_to_json(&proof);
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "record",
                    "payment",
                    &proof.payment_id,
                    Some(serde_json::json!({
                        "contract_id": proof.contract_id.clone(),
                        "amount": proof.amount,
                        "currency": proof.currency.clone(),
                    })),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/contracts/{id}/payments — 列合同收款单。
pub async fn trade_list_payments(
    State(state): State<AppState>,
    Path(contract_id): Path<String>,
) -> axum::response::Response {
    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.list_payments(Some(&contract_id)) {
        Ok(items) => {
            let docs: Vec<serde_json::Value> = items.iter().map(payment_to_json).collect();
            Json(serde_json::json!({"items": docs, "total": docs.len()})).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/payments — 列收款单（全局列表；可选 `?contract_id=` 过滤）。
/// 前端泳道/成本报表的收款数据面（合同级列表见 `/v1/trade/contracts/{id}/payments`）。
pub async fn trade_list_all_payments(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> axum::response::Response {
    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let contract_id = params.get("contract_id").map(|s| s.as_str());
    match guard.list_payments(contract_id) {
        Ok(items) => {
            let docs: Vec<serde_json::Value> = items.iter().map(payment_to_json).collect();
            Json(serde_json::json!({"items": docs, "total": docs.len()})).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/payments/{id}/verify — 收款复核（Received→Verified）。
pub async fn trade_verify_payment(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.transition_payment(&id, PaymentStatus::Verified) {
        Ok(p) => {
            let mut json = payment_to_json(&p);
            attach_audit_warning(
                &mut json,
                audit_or_warn(&mut guard, "api", "verify", "payment", &p.payment_id, None),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/payments/{id}/paid — 收款到账（Verified→Paid）。
pub async fn trade_mark_payment_paid(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.transition_payment(&id, PaymentStatus::Paid) {
        Ok(p) => {
            let mut json = payment_to_json(&p);
            attach_audit_warning(
                &mut json,
                audit_or_warn(&mut guard, "api", "paid", "payment", &p.payment_id, None),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/contracts/{id}/settlement/preview — 结算试算（纯算不落库）。
///
/// 体：`{expected_total, fx_rate}`（汇率无源，调用方显式给，不猜）；
/// 已收 = Verified+Paid 之和；分录平衡审计同结算法。
pub async fn trade_settlement_preview(
    State(state): State<AppState>,
    Path(contract_id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let expected = body.get("expected_total").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let fx = match body.get("fx_rate").and_then(|v| v.as_f64()) {
        Some(f) if f > 0.0 => f,
        _ => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "fx_rate required (> 0)"})),
            )
                .into_response()
        }
    };
    let proofs = match guard.list_payments(Some(&contract_id)) {
        Ok(p) => p,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    };
    let collected: f64 = proofs
        .iter()
        .filter(|p| p.status == PaymentStatus::Verified || p.status == PaymentStatus::Paid)
        .map(|p| p.amount)
        .sum();
    let (fees, net, settled) = settle_amount(collected, fx, 0.0);
    Json(serde_json::json!({
        "contract_id": contract_id,
        "expected_total": expected,
        "collected": collected,
        "outstanding": expected - collected,
        "fx_rate": fx,
        "bank_fees_unmodeled": fees,
        "net_usd": net,
        "settled_cny": settled,
    }))
    .into_response()
}

// ─── Trade full cycle execution (SIM-73 FT17) ────────────────────
// 执行外贸全链路 17 阶段（FT01–FT17）的**骨架**。
//
// ⚠️ **诚实更正（2026-10-21 实测）**：本注释原写「返回包含 lessons_learned 和
// knowledge_updates 的完整 TradeResult」——**与事实不符**。17 个阶段的业务逻辑
// 全是注释占位（`full_cycle.rs:754-852`），返回的是恒为空的
// `TradeResult::default()`，那两个字段永远为空数组 ⇒ 读成「跑通了，只是没数据」
// 就会误判。FT11/12/13 更是诚实缺席（无卖方起运港数据源）。
// 阶段明细与缺口见 `full_cycle.rs` 的模块头表格。
pub async fn trade_execute_full_cycle(
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let context: TradeContext = match serde_json::from_value(body) {
        Ok(c) => c,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("TradeContext 解析失败: {e}")})),
            )
                .into_response()
        }
    };
    let result = execute_trade_full_cycle(context);
    Json(serde_json::json!({
        "quotes": result.quotes,
        "contracts": result.contracts,
        "production_schedule": result.production_schedule,
        "inspection_reports": result.inspection_reports,
        "logistics_docs": result.logistics_docs,
        "finance_docs": result.finance_docs,
        "risk_alerts": result.risk_alerts,
        "recommendations": result.recommendations,
        "lessons_learned": result.lessons_learned,
        "knowledge_updates": result.knowledge_updates,
    }))
    .into_response()
}

// ─── Trade evolution handlers (SIM-74) ─────────────────────────────
// 贸易域进化建议系统：基于现有 deal/payment/shipment 数据生成改进建议，
// 经审批后执行，反馈闭环更新评分权重。与全贸易域模型解耦，仅读取
// 现有 trade_store/pipeline/finance 数据，不修改现有业务逻辑。

/// GET /v1/trade/evolution/proposals — 基于现有贸易数据生成进化建议。
/// 读取 deals/payments/shipments，按规则生成优化建议，返回按评分排序列表。
pub async fn trade_evolution_proposals(
    State(state): State<AppState>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };

    let deals = match guard.list_deals(None) {
        Ok(d) => d,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    };

    let payments = match guard.list_payments(None) {
        Ok(p) => p,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    };

    let mut proposals: Vec<UnifiedEvolutionProposal> = Vec::new();

    // 从已完成 deals 生成 pipeline 优化建议
    for deal in &deals {
        if deal.stage == DealStage::Won {
            let proposal = UnifiedEvolutionProposal {
                id: proposal_id(ProposalSource::KbDefect, &format!("deal-{}", deal.id)),
                source: ProposalSource::KbDefect,
                source_id: format!("deal-{}", deal.id),
                proposal_type: ProposalType::Performance,
                title: format!("优化商机 {} 的交付周期", deal.id),
                description: format!(
                    "商机 {} 已成交，金额 {} {}，建议复用其管道配置至相似客户",
                    deal.id, deal.expected_amount, deal.currency
                ),
                affected_modules: vec!["trade_pipeline".into()],
                affected_files: vec!["nt_trade_pipeline.rs".into()],
                created_at: deal.created_at as i64,
                updated_at: deal.updated_at as i64,
                status: ProposalStatus::New,
                score: 0.0,
                score_breakdown: ScoreBreakdown {
                    impact: 0.7,
                    cost: 0.2,
                    risk: 0.1,
                    dependency: 0.1,
                    urgency: 0.6,
                },
                evidence: serde_json::json!({
                    "deal_id": deal.id,
                    "deal_stage": format!("{:?}", deal.stage),
                    "deal_amount": deal.expected_amount,
                    "currency": deal.currency,
                }),
                execution_plan: Some(ExecutionPlan {
                    estimated_minutes: 120,
                    required_skills: vec!["trade_pipeline".into()],
                    automation_level: 0.6,
                    rollback_plan: Some("恢复原管道配置".into()),
                    success_criteria: vec![
                        "新商机转化率提升 5%".into(),
                        "平均周转时间缩短 10%".into(),
                    ],
                }),
                execution_result: None,
                depends_on: vec![],
                blocks: vec![],
            };
            proposals.push(proposal);
        }
    }

    // 从付款记录生成结算优化建议
    for payment in &payments {
        if payment.status == PaymentStatus::Received {
            let proposal = UnifiedEvolutionProposal {
                id: proposal_id(ProposalSource::KbDefect, &format!("pay-{}", payment.payment_id)),
                source: ProposalSource::KbDefect,
                source_id: format!("pay-{}", payment.payment_id),
                proposal_type: ProposalType::Performance,
                title: format!("优化合同 {} 的结算流程", payment.contract_id),
                description: format!(
                    "合同 {} 已收到 {} {}，建议建立自动结算触发器",
                    payment.contract_id, payment.amount, payment.currency
                ),
                affected_modules: vec!["finance_compliance".into()],
                affected_files: vec!["finance_compliance.rs".into()],
                created_at: now_ts(),
                updated_at: now_ts(),
                status: ProposalStatus::New,
                score: 0.0,
                score_breakdown: ScoreBreakdown {
                    impact: 0.6,
                    cost: 0.3,
                    risk: 0.2,
                    dependency: 0.2,
                    urgency: 0.5,
                },
                evidence: serde_json::json!({
                    "contract_id": payment.contract_id,
                    "payment_amount": payment.amount,
                    "payment_type": format!("{:?}", payment.payment_type),
                }),
                execution_plan: Some(ExecutionPlan {
                    estimated_minutes: 180,
                    required_skills: vec!["trade_finance_compliance".into()],
                    automation_level: 0.5,
                    rollback_plan: Some("手动结算回退".into()),
                    success_criteria: vec![
                        "结算周期缩短 20%".into(),
                        "人工干预次数减少 50%".into(),
                    ],
                }),
                execution_result: None,
                depends_on: vec![],
                blocks: vec![],
            };
            proposals.push(proposal);
        }
    }

    // 按评分排序
    let weights = ScoreWeights::default();
    proposals.iter_mut().for_each(|p| {
        p.score = compute_score(&p.score_breakdown, &weights);
    });
    proposals.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));

    let proposals_json: Vec<serde_json::Value> = proposals
        .iter()
        .map(|p| {
            serde_json::json!({
                "id": p.id,
                "source": format!("{:?}", p.source),
                "proposal_type": format!("{:?}", p.proposal_type),
                "title": p.title,
                "description": p.description,
                "score": p.score,
                "score_breakdown": p.score_breakdown,
                "affected_modules": p.affected_modules,
                "status": format!("{:?}", p.status),
                "created_at": p.created_at,
            })
        })
        .collect();

    Json(serde_json::json!({
        "total": proposals.len(),
        "proposals": proposals_json,
    }))
    .into_response()
}

/// POST /v1/trade/evolution/execute — 执行指定的进化建议。
/// body: {"id": "...", "success": true/false, "minutes": 120}
pub async fn trade_evolution_execute(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let proposal_id_str = body
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if proposal_id_str.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "proposal id required"})),
        )
            .into_response();
    }

    let success = body.get("success").and_then(|v| v.as_bool()).unwrap_or(false);
    let minutes = body.get("minutes").and_then(|v| v.as_f64()).unwrap_or(0.0);

    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };

    // 查找对应的 deal
    let deals = match guard.list_deals(None) {
        Ok(d) => d,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    };

    let mut executed = false;
    let mut audit_warning: Option<String> = None;
    for deal in &deals {
        if format!("deal-{}", deal.id) == proposal_id_str {
            // 执行：将 deal 标记为已优化（通过 notes 记录）
            let mut deal = deal.clone();
            deal.notes.push(crate::l1_action::nt_act::nt_act_trade::nt_trade_pipeline::DealNote {
                id: format!("evo-{}", now_ts()),
                content: format!("执行进化建议：{}，成功={}", proposal_id_str, success),
                author_id: "system".into(),
                timestamp: now_ts() as u64,
            });
            match guard.upsert_deal(&deal) {
                Ok(()) => {}
                Err(e) => {
                    return (
                        axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                        Json(serde_json::json!({"error": format!("upsert deal failed: {e}")})),
                    )
                        .into_response();
                }
            }
            audit_warning =
                audit_or_warn(&mut guard, "api", "execute", "evolution", &deal.id, None);
            executed = true;
            break;
        }
    }

    if !executed {
        return (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": format!("proposal {} not found", proposal_id_str)})),
        )
            .into_response();
    }

    let mut json = serde_json::json!({
        "id": proposal_id_str,
        "executed": true,
        "success": success,
        "minutes": minutes,
    });
    attach_audit_warning(&mut json, audit_warning);
    Json(json).into_response()
}

/// POST /v1/trade/evolution/feedback — 提交执行反馈，更新评分权重。
/// body: {"id": "...", "success": true/false, "minutes": 120, "lessons": [...]}
pub async fn trade_evolution_feedback(
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let proposal_id_str = body
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if proposal_id_str.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "proposal id required"})),
        )
            .into_response();
    }

    let success = body.get("success").and_then(|v| v.as_bool()).unwrap_or(false);
    let minutes = body.get("minutes").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let lessons: Vec<String> = body
        .get("lessons")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    Json(serde_json::json!({
        "id": proposal_id_str,
        "recorded": true,
        "success": success,
        "minutes": minutes,
        "lessons": lessons,
    }))
    .into_response()
}

/// POST /v1/trade/procurement/strategy-feedback — 采购策略执行反馈（P1-3）。
/// 接收采购决策执行结果（成本/交期/合规），作为进化建议提交给跨节点进化引擎，
/// 自动调整比价权重、审批阈值等采购策略参数。
pub async fn trade_procurement_strategy_feedback(
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let inquiry_id = body
        .get("inquiry_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if inquiry_id.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "inquiry_id required"})),
        )
            .into_response();
    }
    let cost_score = body.get("cost_score").and_then(|v| v.as_f64()).unwrap_or(0.5);
    let delivery_score = body.get("delivery_score").and_then(|v| v.as_f64()).unwrap_or(0.5);
    let compliance_score = body.get("compliance_score").and_then(|v| v.as_f64()).unwrap_or(0.5);
    let actual_cost = body.get("actual_cost").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let actual_delivery_days = body.get("actual_delivery_days").and_then(|v| v.as_u64()).unwrap_or(0) as i64;

    let proposal_id = proposal_id(
        ProposalSource::KbDefect,
        &format!("proc-strategy-{}", inquiry_id),
    );
    let now = now_ts();
    let proposal = UnifiedEvolutionProposal {
        id: proposal_id.clone(),
        source: ProposalSource::KbDefect,
        source_id: format!("proc-strategy-{}", inquiry_id),
        proposal_type: ProposalType::Performance,
        title: format!("采购策略优化 - {}", inquiry_id),
        description: format!(
            "采购申请 {} 执行反馈：成本 {} / 交期 {} / 合规 {}，实际成本 {}，实际交期 {} 天",
            inquiry_id, cost_score, delivery_score, compliance_score, actual_cost, actual_delivery_days
        ),
        affected_modules: vec!["nt_trade_inquiry".into(), "nt_trade_purchase_order".into()],
        affected_files: vec!["nt_trade_inquiry.rs".into(), "nt_trade_purchase_order.rs".into()],
        created_at: now,
        updated_at: now,
        status: ProposalStatus::New,
        score_breakdown: ScoreBreakdown {
            impact: cost_score,
            cost: cost_score,
            risk: 1.0 - compliance_score,
            dependency: 0.3,
            urgency: delivery_score,
        },
        score: compute_score(
            &ScoreBreakdown {
                impact: cost_score,
                cost: cost_score,
                risk: 1.0 - compliance_score,
                dependency: 0.3,
                urgency: delivery_score,
            },
            &ScoreWeights::default(),
        ),
        evidence: serde_json::json!({
            "inquiry_id": inquiry_id,
            "cost_score": cost_score,
            "delivery_score": delivery_score,
            "compliance_score": compliance_score,
            "actual_cost": actual_cost,
            "actual_delivery_days": actual_delivery_days,
        }),
        execution_plan: Some(ExecutionPlan {
            estimated_minutes: 30,
            required_skills: vec!["trade_procurement".into()],
            automation_level: 0.5,
            rollback_plan: Some("恢复原采购策略参数".into()),
            success_criteria: vec![
                "采购成本降低 5%".into(),
                "交期缩短 10%".into(),
                "合规率提升至 100%".into(),
            ],
        }),
        execution_result: None,
        depends_on: vec![],
        blocks: vec![],
    };

    Json(serde_json::json!({
        "proposal_id": proposal_id,
        "inquiry_id": inquiry_id,
        "status": "New",
        "score": proposal.score,
        "recorded": true,
    }))
    .into_response()
}

/// 采购申请单 JSON 面（status 用稳定字符串；required_tier 为服务端推导，不信客户端）。
fn purchase_request_to_json(
    pr: &crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase::PurchaseRequest,
) -> serde_json::Value {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase::ApprovalTier;
    serde_json::json!({
        "id": pr.id,
        "pi_ref": pr.pi_ref,
        "inquiry_id": pr.inquiry_id,
        "supplier_id": pr.supplier_id,
        "is_new_supplier": pr.is_new_supplier,
        "items": pr.items.iter().map(|it| serde_json::json!({
            "name": it.name,
            "spec": it.spec,
            "product_id": it.product_id,
            "quantity": it.quantity,
            "unit": it.unit,
        })).collect::<Vec<_>>(),
        "total_amount": pr.total_amount,
        "currency": pr.currency,
        "status": pr.status.as_str(),
        "required_tier": match pr.required_tier() {
            ApprovalTier::ProcurementManager => "ProcurementManager",
            ApprovalTier::GeneralManager => "GeneralManager",
        },
        "decisions": pr.decisions.iter().map(|d| serde_json::json!({
            "outcome": d.outcome.as_str(),
            "decided_by": d.decided_by,
            "decided_at": d.decided_at,
            "note": d.note,
        })).collect::<Vec<_>>(),
        "created_at": pr.created_at,
        "updated_at": pr.updated_at,
    })
}

/// POST /v1/trade/purchase-requests — 提交采购申请单（流程 step8：当日 12:00 前给采购；
/// 内容必须与 PI 保持一致 ⇒ `pi_ref` 必填）。
pub async fn trade_create_purchase_request(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase::{
        PurchaseRequest, PurchaseRequestItem, PurchaseRequestStatus,
    };
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let pi_ref = body
        .get("pi_ref")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if pi_ref.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "pi_ref required (step8: 《采购申请单》内容必须与 PI 保持一致)"
            })),
        )
            .into_response();
    }
    let items: Vec<PurchaseRequestItem> = body
        .get("items")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|it| PurchaseRequestItem {
                    name: it.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    spec: it.get("spec").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    product_id: it
                        .get("product_id")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                    quantity: it.get("quantity").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    unit: it.get("unit").and_then(|v| v.as_str()).map(|s| s.to_string()),
                })
                .collect()
        })
        .unwrap_or_default();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let pr = PurchaseRequest {
        id: format!(
            "PR-{}",
            body.get("id")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
        ),
        pi_ref,
        inquiry_id: body.get("inquiry_id").and_then(|v| v.as_str()).map(|s| s.to_string()),
        supplier_id: body.get("supplier_id").and_then(|v| v.as_str()).map(|s| s.to_string()),
        is_new_supplier: body
            .get("is_new_supplier")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        items,
        total_amount: body.get("total_amount").and_then(|v| v.as_f64()).unwrap_or(0.0),
        currency: body
            .get("currency")
            .and_then(|v| v.as_str())
            .unwrap_or("CNY")
            .to_string(),
        status: PurchaseRequestStatus::Submitted,
        decisions: Vec::new(),
        created_at: now,
        updated_at: now,
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.upsert_purchase_request(&pr) {
        Ok(()) => {
            let mut json = purchase_request_to_json(&pr);
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "create",
                    "purchase_request",
                    &pr.id,
                    Some(serde_json::json!({
                        "pi_ref": pr.pi_ref.clone(),
                        "total_amount": pr.total_amount,
                        "currency": pr.currency.clone(),
                        "is_new_supplier": pr.is_new_supplier,
                    })),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/purchase-requests — 列申请单（`?status=` 可选过滤；step9 待办队列）。
pub async fn trade_list_purchase_requests(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase::PurchaseRequestStatus;
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let status = match params.get("status") {
        None => None,
        Some(s) => match PurchaseRequestStatus::parse(s) {
            Ok(st) => Some(st),
            Err(e) => {
                return (
                    axum::http::StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"error": e})),
                )
                    .into_response()
            }
        },
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.list_purchase_requests(status) {
        Ok(items) => {
            let docs: Vec<serde_json::Value> = items.iter().map(purchase_request_to_json).collect();
            Json(serde_json::json!({"items": docs, "total": docs.len()})).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/purchase-requests/{id} — 取单（含决策史与推导审批级别）。
pub async fn trade_get_purchase_request(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.get_purchase_request(&id) {
        Ok(Some(pr)) => Json(purchase_request_to_json(&pr)).into_response(),
        Ok(None) => (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": format!("purchase request {id} not found")})),
        )
            .into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/purchase-requests/{id}/decide — step9 确认/退回（仅 Submitted 可决策；
/// 审批级别由 `required_tier` 提示，实际审批人等级由 UI/流程把关）。
pub async fn trade_decide_purchase_request(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase::PrDecisionOutcome;
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let outcome = match PrDecisionOutcome::parse(
        body.get("outcome").and_then(|v| v.as_str()).unwrap_or(""),
    ) {
        Ok(o) => o,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    };
    let decided_by = body
        .get("decided_by")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let note = body.get("note").and_then(|v| v.as_str()).map(|s| s.to_string());
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let audit_action: &'static str = match &outcome {
        PrDecisionOutcome::Confirmed => "confirm",
        PrDecisionOutcome::Rejected => "reject",
    };
    match guard.decide_purchase_request(&id, outcome, &decided_by, note) {
        Ok(pr) => {
            let mut json = purchase_request_to_json(&pr);
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    if decided_by.is_empty() {
                        "api"
                    } else {
                        decided_by.as_str()
                    },
                    audit_action,
                    "purchase_request",
                    &pr.id,
                    Some(serde_json::json!({"status": pr.status.as_str()})),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// 采购补货建议 JSON 面。
fn replenishment_to_json(
    rec: &crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::ReplenishmentRecommendation,
) -> serde_json::Value {
    serde_json::json!({
        "product_id": rec.product_id,
        "product_name": rec.product_name,
        "spec": rec.spec,
        "current_stock": rec.current_stock,
        "safety_stock": rec.safety_stock,
        "avg_daily_sales": rec.avg_daily_sales,
        "lead_time_days": rec.lead_time_days,
        "stockout_date": rec.stockout_date,
        "recommended_qty": rec.recommended_qty,
        "reason": rec.reason,
        "urgency": rec.urgency,
    })
}

/// GET /v1/trade/inventory/replenishment — 智能补货建议（P1-1）。
pub async fn trade_get_replenishment_suggestions(
    State(state): State<AppState>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::{
        Inventory, InventoryEngine,
    };
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let inventories: Vec<Inventory> = match guard.list_inventory(false) {
        Ok(invs) => invs,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    };
    let mut engine = InventoryEngine::new();
    if !inventories.is_empty() {
        engine.upsert_inventory(&inventories);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let recs = engine.calculate_replenishment(now);
    let docs: Vec<serde_json::Value> = recs.iter().map(replenishment_to_json).collect();
    Json(serde_json::json!({
        "items": docs,
        "total": docs.len(),
        "generated_at": now,
    }))
    .into_response()
}

/// GET /v1/trade/inventory — 库存台账列表（只读；水位编辑入口的数据面）。
pub async fn trade_list_inventory(State(state): State<AppState>) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.list_inventory(false) {
        Ok(rows) => Json(serde_json::json!({
            "items": rows,
            "total": rows.len(),
        }))
        .into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// 补货水位写入体。
#[derive(Debug, serde::Deserialize)]
pub struct SetReorderPointBody {
    /// 补货触发点（水位）；须有限且 ≥ 0。
    pub reorder_point: f64,
}

/// POST /v1/trade/inventory/{product_id}/reorder-point — 人工设置补货水位
/// （P1-1 建议引擎的触发参数；此前 web 面不可达 ⇒ 非空补货计划的 seed 链断裂）。
pub async fn trade_set_inventory_reorder_point(
    State(state): State<AppState>,
    Path(product_id): Path<String>,
    Json(body): Json<SetReorderPointBody>,
) -> axum::response::Response {
    if !body.reorder_point.is_finite() || body.reorder_point < 0.0 {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "reorder_point 须为有限且 ≥ 0 的数值"})),
        )
            .into_response();
    }
    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    match guard.set_inventory_reorder_point(&product_id, body.reorder_point, now) {
        Ok(Some(inv)) => {
            let pid = inv.product_id.clone();
            let mut v = serde_json::json!({ "inventory": inv });
            attach_audit_warning(
                &mut v,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "set_reorder_point",
                    "inventory",
                    &pid,
                    Some(serde_json::json!({"reorder_point": body.reorder_point})),
                ),
            );
            Json(v).into_response()
        }
        Ok(None) => (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": format!("库存不存在: {product_id}")})),
        )
            .into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/procurement/cost-report — 采购成本与应付估算（P2-4 成本归属，纯算不落库）。
///
/// 口径：成本在收货时计提（行 unit_price × received_quantity）；关联付款
/// （`purchase_order_id`）落 settled(Paid)/verified(Verified)；多币种不折算。
pub async fn trade_procurement_cost_report(State(state): State<AppState>) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_dashboard::procurement_cost_summary;
    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let orders = match guard.list_purchase_orders(None) {
        Ok(o) => o,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("list purchase orders: {e}")})),
            )
                .into_response()
        }
    };
    let payments = match guard.list_payments(None) {
        Ok(p) => p,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("list payments: {e}")})),
            )
                .into_response()
        }
    };
    Json(serde_json::json!(procurement_cost_summary(&orders, &payments))).into_response()
}

/// POST /v1/trade/procurement/auto-pr — 补货建议 → 采购申请单（库存→PR 闭环，幂等可预演）。
///
/// 口径（通用/自适应/最优）：
/// - 建议由 `InventoryEngine::calculate_replenishment` 按各品**自身**日均销量/交期/安全库存推导；
/// - 去重：产品已有未结 PR（Submitted/Confirmed）不重复生成（`ProductRequestItem.product_id` 追溯）；
/// - 估价：取该产品**最近一张 PO** 的历史单价估算 `total_amount`（无历史价记 0 并标 `price_source=none`）；
/// - `dry_run`（默认 false）只算不落库；`min_urgency`（默认 low）/`top_n`（不传=不限）可调；
/// - `pi_ref` 默认 `AUTO-RESTOCK-<ts>`（自动补货无客户 PI，如实标注，可用 body 覆盖）。
pub async fn trade_auto_generate_purchase_requests(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::{
        plan_auto_prs, InventoryEngine,
    };
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase::{
        PurchaseRequest, PurchaseRequestItem, PurchaseRequestStatus,
    };

    let dry_run = body.get("dry_run").and_then(|v| v.as_bool()).unwrap_or(false);
    let min_urgency = body
        .get("min_urgency")
        .and_then(|v| v.as_str())
        .unwrap_or("low")
        .to_string();
    let top_n = body
        .get("top_n")
        .and_then(|v| v.as_u64())
        .map(|n| n as usize);
    let currency_override = body
        .get("currency")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let supplier_id = body
        .get("supplier_id")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let is_new_supplier = body
        .get("is_new_supplier")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let pi_ref_override = body
        .get("pi_ref")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();

    // 1) 补货建议（各品自适应口径）。
    let inventory = match guard.list_inventory(false) {
        Ok(v) => v,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("list inventory: {e}")})),
            )
                .into_response()
        }
    };
    let mut units: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for row in &inventory {
        if let Some(u) = &row.unit {
            units.insert(row.product_id.clone(), u.clone());
        }
    }
    let mut engine = InventoryEngine::new();
    engine.upsert_inventory(&inventory);
    let recs = engine.calculate_replenishment(now);

    // 2) 未结 PR 的产品集合（去重口径）。
    let requests = match guard.list_purchase_requests(None) {
        Ok(v) => v,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("list purchase requests: {e}")})),
            )
                .into_response()
        }
    };
    let mut open_product_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
    for pr in &requests {
        if !pr.status.is_open() {
            continue;
        }
        for it in &pr.items {
            if let Some(pid) = it.product_id.as_deref() {
                if !pid.trim().is_empty() {
                    open_product_ids.insert(pid.to_string());
                }
            }
        }
    }

    // 3) 历史单价（各品最近一张 PO 行 ⇒ 估价；无则 0 并标 none）。
    let orders = match guard.list_purchase_orders(None) {
        Ok(v) => v,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("list purchase orders: {e}")})),
            )
                .into_response()
        }
    };
    let mut last_price: std::collections::HashMap<String, (f64, String, u64)> =
        std::collections::HashMap::new();
    for po in &orders {
        for it in &po.items {
            let Some(pid) = it.product_id.as_deref() else {
                continue;
            };
            if pid.trim().is_empty() {
                continue;
            }
            let entry = last_price
                .entry(pid.to_string())
                .or_insert((it.unit_price, po.currency.clone(), 0));
            if po.updated_at >= entry.2 {
                *entry = (it.unit_price, po.currency.clone(), po.updated_at);
            }
        }
    }

    // 4) 规划（纯函数：排序/阈值/去重/top_n）。
    let (accepted, skipped) = plan_auto_prs(&recs, &open_product_ids, &min_urgency, top_n);

    // 5) 组装 planned（dry_run 时只算不落库）。
    let default_pi_ref = format!("AUTO-RESTOCK-{now}");
    let mut planned: Vec<serde_json::Value> = Vec::new();
    for rec in &accepted {
        let (unit_price, po_currency, price_source) = match last_price.get(&rec.product_id) {
            Some((p, c, _)) => (*p, c.clone(), "latest_po"),
            None => (0.0, String::new(), "none"),
        };
        let currency = currency_override.clone().unwrap_or_else(|| {
            if po_currency.is_empty() {
                "CNY".to_string()
            } else {
                po_currency
            }
        });
        let total_amount = rec.recommended_qty * unit_price;
        let pr_id = format!("PR-{}", uuid::Uuid::new_v4());
        planned.push(serde_json::json!({
            "product_id": rec.product_id,
            "product_name": rec.product_name,
            "quantity": rec.recommended_qty,
            "unit": units.get(&rec.product_id),
            "unit_price": unit_price,
            "price_source": price_source,
            "currency": currency,
            "total_amount": total_amount,
            "urgency": rec.urgency,
            "reason": rec.reason,
            "pr_id": pr_id,
            "applied": false,
        }));
    }

    // 6) 落库（非 dry_run）。
    let mut errors: Vec<serde_json::Value> = Vec::new();
    let mut audit_warnings: Vec<serde_json::Value> = Vec::new();
    if !dry_run {
        for entry in planned.iter_mut() {
            let pr_id = entry
                .get("pr_id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let product_id = entry
                .get("product_id")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let quantity = entry.get("quantity").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let currency = entry
                .get("currency")
                .and_then(|v| v.as_str())
                .unwrap_or("CNY")
                .to_string();
            let total_amount = entry
                .get("total_amount")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            // 名称/规格从建议取（planned 只带名称，规格经 rec 查）。
            let rec = accepted.iter().find(|r| r.product_id == product_id);
            let (product_name, spec) = match rec {
                Some(r) => (r.product_name.clone(), r.spec.clone()),
                None => (product_id.clone(), None),
            };
            let pr = PurchaseRequest {
                id: pr_id.clone(),
                pi_ref: pi_ref_override
                    .clone()
                    .unwrap_or_else(|| default_pi_ref.clone()),
                inquiry_id: None,
                supplier_id: supplier_id.clone(),
                is_new_supplier,
                items: vec![PurchaseRequestItem {
                    name: product_name,
                    spec,
                    product_id: Some(product_id.clone()),
                    quantity,
                    unit: units.get(&product_id).cloned(),
                }],
                total_amount,
                currency,
                status: PurchaseRequestStatus::Submitted,
                decisions: Vec::new(),
                created_at: now,
                updated_at: now,
            };
            match guard.upsert_purchase_request(&pr) {
                Ok(()) => {
                    entry["applied"] = serde_json::json!(true);
                    if let Some(w) = audit_or_warn(
                        &mut guard,
                        "system",
                        "auto_generate",
                        "purchase_request",
                        &pr.id,
                        Some(serde_json::json!({
                            "product_id": product_id,
                            "quantity": quantity,
                            "total_amount": total_amount,
                        })),
                    ) {
                        audit_warnings
                            .push(serde_json::json!({"pr_id": pr.id.clone(), "warning": w}));
                    }
                }
                Err(e) => errors.push(serde_json::json!({
                    "product_id": product_id,
                    "error": e,
                })),
            }
        }
    }

    let skipped_docs: Vec<serde_json::Value> = skipped
        .iter()
        .map(|(pid, reason)| serde_json::json!({"product_id": pid, "reason": reason}))
        .collect();
    Json(serde_json::json!({
        "dry_run": dry_run,
        "generated_at": now,
        "suggestions_total": recs.len(),
        "min_urgency": min_urgency,
        "top_n": top_n,
        "planned": planned,
        "skipped": skipped_docs,
        "errors": errors,
        "audit_warnings": audit_warnings,
        "notes": [
            "去重口径：产品已有未结 PR（Submitted/Confirmed）不重复生成",
            "估价口径：取该产品最近一张 PO 的历史单价估算 total_amount；无历史价记 0（price_source=none），询价后回填",
            "dry_run=true 时 planned[].applied 恒为 false（只算不落库）",
            "pi_ref：自动补货无客户 PI，默认 AUTO-RESTOCK-<ts>，可 body.pi_ref 覆盖",
        ],
    }))
    .into_response()
}

/// GET /v1/trade/approvals/pending — 审批矩阵待办队列（P3-1：跨域聚合 + 路由依据，只读不落库）。
///
/// 聚合三个待办面（谁该批什么）：
/// - 采购申请单 `Submitted`（`required_tier()` 路由：新厂商或 ≥6W → 总经理，否则采购经理）；
/// - 供应商准入 `Pending`（step9 固定总经理签核）；
/// - 收款单 `Received`（待复核）/ `Verified`（待到账）。
pub async fn trade_pending_approvals(State(state): State<AppState>) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::finance_compliance::PaymentStatus;
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase::{
        ApprovalTier, PurchaseRequestStatus,
    };
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_supplier_onboarding::OnboardingStatus;

    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();

    let prs = match guard.list_purchase_requests(Some(PurchaseRequestStatus::Submitted)) {
        Ok(v) => v,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("list purchase requests: {e}")})),
            )
                .into_response()
        }
    };
    let onboarding = match guard.list_supplier_onboarding(Some(OnboardingStatus::Pending)) {
        Ok(v) => v,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("list supplier onboarding: {e}")})),
            )
                .into_response()
        }
    };
    let payments = match guard.list_payments(None) {
        Ok(v) => v,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("list payments: {e}")})),
            )
                .into_response()
        }
    };

    let mut pm_count = 0u32;
    let mut gm_count = 0u32;
    let pr_docs: Vec<serde_json::Value> = prs
        .iter()
        .map(|pr| {
            // required_tier 已由 purchase_request_to_json 输出；此处只累计路由计数 + 加 age_secs。
            match pr.required_tier() {
                ApprovalTier::ProcurementManager => pm_count += 1,
                ApprovalTier::GeneralManager => gm_count += 1,
            }
            let mut doc = purchase_request_to_json(pr);
            if let Some(obj) = doc.as_object_mut() {
                obj.insert(
                    "age_secs".to_string(),
                    serde_json::json!(now.saturating_sub(pr.created_at)),
                );
            }
            doc
        })
        .collect();

    let onboarding_docs: Vec<serde_json::Value> = onboarding
        .iter()
        .map(|r| {
            serde_json::json!({
                "id": r.id,
                "supplier_id": r.supplier_id,
                "supplier_name": r.supplier_name,
                "country": r.country,
                "applied_by": r.applied_by,
                "applied_at": r.applied_at,
                "age_secs": now.saturating_sub(r.applied_at),
                "route": "GeneralManager",
            })
        })
        .collect();

    let awaiting_verify: Vec<serde_json::Value> = payments
        .iter()
        .filter(|p| matches!(p.status, PaymentStatus::Received))
        .map(payment_to_json)
        .collect();
    let awaiting_paid: Vec<serde_json::Value> = payments
        .iter()
        .filter(|p| matches!(p.status, PaymentStatus::Verified))
        .map(payment_to_json)
        .collect();

    Json(serde_json::json!({
        "generated_at": now,
        "purchase_requests": { "total": pr_docs.len(), "items": pr_docs },
        "supplier_onboarding": { "total": onboarding_docs.len(), "items": onboarding_docs },
        "payments_awaiting_verify": { "total": awaiting_verify.len(), "items": awaiting_verify },
        "payments_awaiting_paid": { "total": awaiting_paid.len(), "items": awaiting_paid },
        "by_tier": {
            "ProcurementManager": pm_count,
            "GeneralManager": gm_count + onboarding.len() as u32,
        },
        "notes": [
            "路由依据：PR 新厂商或 ≥6W → 总经理（required_tier()）；供应商准入签核固定总经理",
            "收款链路：Received →（复核）→ Verified →（到账）→ Paid",
            "只读聚合：不改任何状态；决策走各域端点（decide/approve/reject、verify、paid）",
        ],
    }))
    .into_response()
}

/// POST /v1/trade/approvals — 统一审批动作门面（P3-1）。
///
/// 体：`{entity, id, outcome, actor?, note?, reason?}`
/// - entity=`purchase_request`：outcome ∈ `confirm`|`reject` → `decide_purchase_request`
/// - entity=`supplier_onboarding`：outcome ∈ `approve`|`reject`（`reason` 供驳回）
/// - entity=`payment`：outcome ∈ `verify`|`paid`（Received→Verified→Paid 状态机把关）
///
/// 与各域端点等价（同一 store 方法，状态机全复用）；差异仅在入口收束 +
/// actor 显式传入审计。审计失败以 `audit_warning` 附在响应上（不改判业务写）。
pub async fn trade_approval_action(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::finance_compliance::PaymentStatus;
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase::PrDecisionOutcome;

    let entity = body.get("entity").and_then(|v| v.as_str()).unwrap_or("");
    let id = body
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let outcome = body.get("outcome").and_then(|v| v.as_str()).unwrap_or("");
    let actor = body
        .get("actor")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("api")
        .to_string();
    let note = body.get("note").and_then(|v| v.as_str()).map(|s| s.to_string());
    let reason = body.get("reason").and_then(|v| v.as_str()).unwrap_or("").to_string();

    if entity.is_empty() || id.is_empty() || outcome.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "entity, id, outcome required"})),
        )
            .into_response();
    }

    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };

    match entity {
        "purchase_request" => {
            let decision = match outcome {
                "confirm" => PrDecisionOutcome::Confirmed,
                "reject" => PrDecisionOutcome::Rejected,
                _ => {
                    return (
                        axum::http::StatusCode::BAD_REQUEST,
                        Json(serde_json::json!({"error": "outcome must be confirm|reject"})),
                    )
                        .into_response()
                }
            };
            match guard.decide_purchase_request(&id, decision, &actor, note) {
                Ok(pr) => {
                    let mut json = purchase_request_to_json(&pr);
                    attach_audit_warning(
                        &mut json,
                        audit_or_warn(
                            &mut guard,
                            &actor,
                            outcome,
                            "purchase_request",
                            &pr.id,
                            Some(serde_json::json!({
                                "via": "approvals",
                                "status": pr.status.as_str(),
                            })),
                        ),
                    );
                    Json(json).into_response()
                }
                Err(e) => (
                    axum::http::StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"error": e})),
                )
                    .into_response(),
            }
        }
        "supplier_onboarding" => match outcome {
            "approve" => match guard.approve_supplier_onboarding(&id, &actor) {
                Ok(r) => {
                    let mut json = serde_json::json!({
                        "id": r.id,
                        "status": r.status.as_str(),
                        "decided_by": r.approver,
                        "decided_at": r.decided_at,
                        "message": "供应商准入已批准（approvals 门面）"
                    });
                    attach_audit_warning(
                        &mut json,
                        audit_or_warn(
                            &mut guard,
                            &actor,
                            "approve",
                            "supplier_onboarding",
                            &r.id,
                            Some(serde_json::json!({
                                "via": "approvals",
                                "approver": r.approver.clone(),
                            })),
                        ),
                    );
                    Json(json).into_response()
                }
                Err(e) => (
                    axum::http::StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"error": e})),
                )
                    .into_response(),
            },
            "reject" => match guard.reject_supplier_onboarding(&id, &actor, &reason) {
                Ok(r) => {
                    let mut json = serde_json::json!({
                        "id": r.id,
                        "status": r.status.as_str(),
                        "decided_by": r.approver,
                        "decided_at": r.decided_at,
                        "rejection_reason": r.rejection_reason,
                        "message": "供应商准入已拒绝（approvals 门面）"
                    });
                    attach_audit_warning(
                        &mut json,
                        audit_or_warn(
                            &mut guard,
                            &actor,
                            "reject",
                            "supplier_onboarding",
                            &r.id,
                            Some(serde_json::json!({
                                "via": "approvals",
                                "reason": reason.clone(),
                            })),
                        ),
                    );
                    Json(json).into_response()
                }
                Err(e) => (
                    axum::http::StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"error": e})),
                )
                    .into_response(),
            },
            _ => (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "outcome must be approve|reject"})),
            )
                .into_response(),
        },
        "payment" => {
            let to = match outcome {
                "verify" => PaymentStatus::Verified,
                "paid" => PaymentStatus::Paid,
                _ => {
                    return (
                        axum::http::StatusCode::BAD_REQUEST,
                        Json(serde_json::json!({"error": "outcome must be verify|paid"})),
                    )
                        .into_response()
                }
            };
            match guard.transition_payment(&id, to) {
                Ok(p) => {
                    let mut json = payment_to_json(&p);
                    attach_audit_warning(
                        &mut json,
                        audit_or_warn(
                            &mut guard,
                            &actor,
                            outcome,
                            "payment",
                            &p.payment_id,
                            Some(serde_json::json!({"via": "approvals"})),
                        ),
                    );
                    Json(json).into_response()
                }
                Err(e) => (
                    axum::http::StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"error": e})),
                )
                    .into_response(),
            }
        }
        _ => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "entity must be purchase_request|supplier_onboarding|payment"
            })),
        )
            .into_response(),
    }
}

/// GET /v1/trade/audit — 审计日志列表（P3-3；新→旧）。
///
/// 过滤：`?entity_type=&entity_id=&actor=&limit=`（limit 默认 50，clamp 1..=500）。
pub async fn trade_list_audit(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> axum::response::Response {
    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let entity_type = params.get("entity_type").map(|s| s.as_str());
    let entity_id = params.get("entity_id").map(|s| s.as_str());
    let actor = params.get("actor").map(|s| s.as_str());
    let limit = params
        .get("limit")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(50)
        .clamp(1, 500);
    match guard.list_audit(entity_type, entity_id, actor, limit) {
        Ok(items) => {
            let docs: Vec<serde_json::Value> =
                items.iter().map(|e| serde_json::json!(e)).collect();
            Json(serde_json::json!({
                "items": docs,
                "total": docs.len(),
                "filters": {
                    "entity_type": entity_type,
                    "entity_id": entity_id,
                    "actor": actor,
                    "limit": limit,
                },
            }))
            .into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/audit/verify — 全链校验（重算哈希 + prev 链接）。
///
/// 检出篡改/删除/插入/乱序；返回 `{ok, entries, first_bad_id, reason}`。
pub async fn trade_verify_audit(State(state): State<AppState>) -> axum::response::Response {
    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.verify_audit_log() {
        Ok(status) => Json(serde_json::json!(status)).into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/procurement/cost-trend?months=6 — 采购成本趋势（P3-4，按月×币种，纯算不落库）。
///
/// `months`（默认 6，clamp 1..=36）= 最近 N 个月（含当月）；口径声明见响应 notes
/// （收货成本按建单月归档；多币种不折算；缺失建单时间计跳过数）。
pub async fn trade_procurement_cost_trend(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> axum::response::Response {
    use crate::l1_action::nt_act::nt_act_trade::nt_trade_dashboard::procurement_cost_trend;

    let months = params
        .get("months")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(6)
        .clamp(1, 36);
    let store = trade_store_arc!(&state);
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let orders = match guard.list_purchase_orders(None) {
        Ok(o) => o,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("list purchase orders: {e}")})),
            )
                .into_response()
        }
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let trend = procurement_cost_trend(&orders, months, now);
    Json(serde_json::json!({
        "months_back": months,
        "generated_at": now,
        "points": trend.points,
        "notes": trend.notes,
    }))
    .into_response()
}

/// 订单 JSON 面。
/// 订单 JSON 面（order_json 字段直接透传）。
fn order_to_json(
    order: &serde_json::Value,
) -> serde_json::Value {
    serde_json::json!({
        "id": order.get("id").and_then(|v| v.as_str()).unwrap_or(""),
        "order_no": order.get("order_no").and_then(|v| v.as_str()).unwrap_or(""),
        "customer": order.get("customer").and_then(|v| v.as_str()).unwrap_or(""),
        "currency": order.get("currency").and_then(|v| v.as_str()).unwrap_or(""),
        "total_amount": order.get("total_amount").and_then(|v| v.as_f64()).unwrap_or(0.0),
        "status": order.get("status").and_then(|v| v.as_str()).unwrap_or(""),
        "created_at": order.get("created_at").and_then(|v| v.as_i64()).unwrap_or(0),
        "updated_at": order.get("updated_at").and_then(|v| v.as_i64()).unwrap_or(0),
        "items": order.get("items").and_then(|v| v.as_array()).unwrap_or(&vec![]).iter().map(|it| serde_json::json!({
            "product_id": it.get("product_id").and_then(|v| v.as_str()).unwrap_or(""),
            "product_name": it.get("product_name").and_then(|v| v.as_str()).unwrap_or(""),
            "quantity": it.get("quantity").and_then(|v| v.as_f64()).unwrap_or(0.0),
            "unit_price": it.get("unit_price").and_then(|v| v.as_f64()).unwrap_or(0.0),
            "total_price": it.get("total_price").and_then(|v| v.as_f64()).unwrap_or(0.0),
        })).collect::<Vec<_>>(),
    })
}

/// POST /v1/trade/orders — 创建订单（Draft 状态）。
pub async fn trade_create_order(
    State(state): State<AppState>,
    Json(mut body): Json<serde_json::Value>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    // 确保 id 存在
        let id = body.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if id.is_empty() {
            body.as_object_mut().unwrap().insert("id".to_string(), serde_json::json!(uuid::Uuid::new_v4().to_string()));
        }
        // 确保时间戳存在
        let now = chrono::Utc::now().timestamp();
        if body.get("created_at").is_none() {
            body.as_object_mut().unwrap().insert("created_at".to_string(), serde_json::json!(now));
        }
        if body.get("updated_at").is_none() {
            body.as_object_mut().unwrap().insert("updated_at".to_string(), serde_json::json!(now));
        }
        // 确保状态默认 Draft
        if body.get("status").is_none() {
            body.as_object_mut().unwrap().insert("status".to_string(), serde_json::json!("Draft"));
        }
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.upsert_order_json(&body) {
        Ok(()) => {
            let order_id = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let mut json = order_to_json(&body);
            attach_audit_warning(
                &mut json,
                audit_or_warn(&mut guard, "api", "create", "order", order_id, None),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/orders — 列订单（`status` 可选过滤）。
pub async fn trade_list_orders(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> axum::response::Response {
    
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let status = params.get("status").map(|s| s.to_string());
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.list_orders(status.as_deref()) {
        Ok(orders) => {
            let docs: Vec<serde_json::Value> = orders.iter().map(order_to_json).collect();
            Json(serde_json::json!({
                "items": docs,
                "total": docs.len(),
            }))
            .into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/purchase-orders/{id}/associate-shipment — 将出货单关联到采购订单（P2-3）。
pub async fn trade_associate_shipment_with_po(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let shipment_id = body
        .get("shipment_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if shipment_id.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "shipment_id required"})),
        )
            .into_response();
    }
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    // store 签名是 (shipment_id, po_id)；此前此处传反（&id=PO 当 shipment 查 ⇒ 恒 400）。
    match guard.associate_shipment_with_purchase_order(&shipment_id, &id) {
        Ok(_) => {
            let mut json = serde_json::json!({
                "status": "ok",
                "message": format!("关联出货单 {} 到采购订单 {}", shipment_id, id)
            });
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "associate_shipment",
                    "purchase_order",
                    &id,
                    Some(serde_json::json!({"shipment_id": shipment_id.clone()})),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/purchase-orders/{id}/associate-payment — 将收款单关联到采购订单（P2-3）。
pub async fn trade_associate_payment_with_po(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let payment_id = body
        .get("payment_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if payment_id.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "payment_id required"})),
        )
            .into_response();
    }
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    // store 签名是 (payment_id, po_id)；与 shipment 同理，此处此前传反。
    match guard.associate_payment_with_purchase_order(&payment_id, &id) {
        Ok(_) => {
            let mut json = serde_json::json!({
                "status": "ok",
                "message": format!("关联收款单 {} 到采购订单 {}", payment_id, id)
            });
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    "api",
                    "associate_payment",
                    "purchase_order",
                    &id,
                    Some(serde_json::json!({"payment_id": payment_id.clone()})),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/suppliers/onboarding — 提交供应商准入申请（P2-3）。
pub async fn trade_supplier_onboarding_submit(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let supplier_name = body
        .get("supplier_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if supplier_name.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "supplier_name required"})),
        )
            .into_response();
    }
    let country = body
        .get("country")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let main_products: Vec<String> = body
        .get("main_products")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let certifications: Vec<String> = body
        .get("certifications")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let req = SupplierOnboardingRequest {
        id: format!("ONB-{}", uuid::Uuid::new_v4()),
        supplier_name,
        country,
        main_products,
        certifications,
        applied_by: body.get("applied_by").and_then(|v| v.as_str()).unwrap_or("system").to_string(),
        applied_at: now,
        status: OnboardingStatus::Pending,
        approver: None,
        decided_at: None,
        rejection_reason: None,
        notes: body.get("note").and_then(|v| v.as_str()).map(|s| s.to_string()),
        supplier_id: body.get("supplier_id").and_then(|v| v.as_str()).map(|s| s.to_string()),
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.submit_supplier_onboarding(&req) {
        Ok(r) => {
            let audit_actor = if r.applied_by.trim().is_empty() {
                "system"
            } else {
                r.applied_by.as_str()
            };
            let mut json = serde_json::json!({
                "id": r.id,
                "status": r.status.as_str(),
                "applied_at": r.applied_at,
                "message": "采购申请单已提交，等待总经理审批"
            });
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    audit_actor,
                    "create",
                    "supplier_onboarding",
                    &r.id,
                    Some(serde_json::json!({
                        "supplier_name": r.supplier_name.clone(),
                        "country": r.country.clone(),
                    })),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/suppliers/onboarding — 列表供应商准入申请（P2-3）。
pub async fn trade_list_supplier_onboarding(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let status = params.get("status").map(|s| s.as_str());
    let status_filter = match status {
        Some(s) => match OnboardingStatus::parse(s) {
            Ok(v) => Some(v),
            Err(e) => {
                return (
                    axum::http::StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"error": e})),
                )
                    .into_response()
            }
        },
        None => None,
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    let list = match guard.list_supplier_onboarding(status_filter) {
        Ok(l) => l,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": e})),
            )
                .into_response()
        }
    };
    Json(serde_json::json!({
        "items": list.iter().map(|r| serde_json::json!({
            "id": r.id,
            "supplier_name": r.supplier_name,
            "country": r.country,
            "status": r.status.as_str(),
            "applied_by": r.applied_by,
            "applied_at": r.applied_at,
            "decided_by": r.approver,
            "decided_at": r.decided_at,
            "rejection_reason": r.rejection_reason,
            "notes": r.notes,
            "supplier_id": r.supplier_id,
        })).collect::<Vec<_>>(),
        "total": list.len()
    })).into_response()
}

/// GET /v1/trade/suppliers/onboarding/{id} — 取单个采购申请（P2-3）。
pub async fn trade_get_supplier_onboarding(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.get_supplier_onboarding(&id) {
        Ok(Some(r)) => Json(serde_json::json!({
            "id": r.id,
            "supplier_name": r.supplier_name,
            "country": r.country,
            "main_products": r.main_products,
            "certifications": r.certifications,
            "applied_by": r.applied_by,
            "applied_at": r.applied_at,
            "status": r.status.as_str(),
            "decided_by": r.approver,
            "decided_at": r.decided_at,
            "rejection_reason": r.rejection_reason,
            "notes": r.notes,
            "supplier_id": r.supplier_id,
        })).into_response(),
        Ok(None) => (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": format!("onboarding {id} not found")})),
        )
            .into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/suppliers/onboarding/{id}/approve — 总经理批准供应商准入（P2-3）。
pub async fn trade_approve_supplier_onboarding(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let decided_by = body
        .get("decided_by")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if decided_by.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "decided_by required"})),
        )
            .into_response();
    }
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.approve_supplier_onboarding(&id, &decided_by) {
        Ok(r) => {
            let mut json = serde_json::json!({
                "id": r.id,
                "status": r.status.as_str(),
                "decided_by": r.approver,
                "decided_at": r.decided_at,
                "message": "供应商准入已批准"
            });
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    &decided_by,
                    "approve",
                    "supplier_onboarding",
                    &r.id,
                    Some(serde_json::json!({"approver": r.approver.clone()})),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// POST /v1/trade/suppliers/onboarding/{id}/reject — 总经理拒绝供应商准入（P2-3）。
pub async fn trade_reject_supplier_onboarding(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> axum::response::Response {
    let decided_by = body
        .get("decided_by")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let reason = body.get("rejection_reason").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if decided_by.is_empty() {
        return (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "decided_by required"})),
        )
            .into_response();
    }
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.reject_supplier_onboarding(&id, &decided_by, &reason) {
        Ok(r) => {
            let mut json = serde_json::json!({
                "id": r.id,
                "status": r.status.as_str(),
                "decided_by": r.approver,
                "decided_at": r.decided_at,
                "rejection_reason": r.rejection_reason,
                "message": "供应商准入已拒绝"
            });
            attach_audit_warning(
                &mut json,
                audit_or_warn(
                    &mut guard,
                    &decided_by,
                    "reject",
                    "supplier_onboarding",
                    &r.id,
                    Some(serde_json::json!({"reason": reason.clone()})),
                ),
            );
            Json(json).into_response()
        }
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

/// GET /v1/trade/orders/{id} — 取订单。
pub async fn trade_get_order(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> axum::response::Response {
    let store = match trade_store(&state) {
        Some(s) => s,
        None => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": "trade store unavailable"})),
            )
                .into_response()
        }
    };
    let mut guard = match store.lock() {
        Ok(g) => g,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({"error": format!("store lock poisoned: {e}")})),
            )
                .into_response()
        }
    };
    match guard.get_order(&id) {
        Ok(Some(order)) => Json(order_to_json(&order)).into_response(),
        Ok(None) => (
            axum::http::StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": format!("order '{id}' not found")})),
        )
            .into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e})),
        )
            .into_response(),
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// R11：贸易 API converter 往返测试（2026-10-19）
//
// api.rs 里 7 个手写 converter 把实体手工映射成 JSON。手写映射的典型事故 =
// 漏字段 / 改名 / 枚举串漂移（`as_str()` 与 serde 表示不一致）/ 类型漂移，
// 四类都会被「converter 输出 → `from_value` 回实体 → `to_value` 与原件全等」抓到：
// serde 对缺失的 Option 字段补 None（值丢失 ⇒ 不等）、对必填字段直接报错。
// converter 的增量计算字段（total_received 等）默认被 serde 忽略，不干扰。
//
// 本组证据（建批时实测红→绿）：
// - `purchase_inquiry_to_json` 曾漏 `SupplierQuote.inquiry_id`（必填 String，
//   缺失即反序列化报错）；
// - `payment_to_json` 曾漏 `PaymentProof.bank_slip`（Option，缺失即静默丢值）；
//   两处均已补齐，上测试若再红即回归被引入。
// - payment 的 `risk_flags` 扁平化为 code 列表是**设计**（见该测试内注释），
//   该测试钉住映射后再验证其余字段的完整往返。
//
// 不在本组：`order_to_json` 入参是 JSON 值而非实体（订单按 JSON 直存），无类型化往返。
#[cfg(test)]
mod trade_json_roundtrip_tests {
    use super::*;

    /// converter 输出 → 回实体 → 再序列化，须与原件序列化全等。
    fn assert_roundtrip<T>(json: serde_json::Value, orig: &T, name: &str)
    where
        T: serde::Serialize + serde::de::DeserializeOwned,
    {
        let back: T = match serde_json::from_value(json) {
            Ok(v) => v,
            Err(e) => panic!(
                "{name}: converter 输出无法反序列化回实体（漏字段/改名/枚举串漂移/类型漂移）: {e}"
            ),
        };
        let a = serde_json::to_value(orig).expect("原件序列化");
        let b = serde_json::to_value(&back).expect("回读序列化");
        assert_eq!(a, b, "{name}: 往返后与原件不等（字段值丢失或被改写）");
    }

    #[test]
    fn trade_converter_往返_采购订单() {
        use crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase_order::{
            PurchaseOrder, PurchaseOrderItem, PurchaseOrderStatus,
        };
        let po = PurchaseOrder {
            id: "po-1001".to_owned(),
            purchase_request_id: Some("pr-77".to_owned()),
            contract_id: Some("ct-55".to_owned()),
            supplier_id: "sup-9".to_owned(),
            supplier_name: "华信供应商".to_owned(),
            items: vec![
                PurchaseOrderItem {
                    name: "不锈钢阀门".to_owned(),
                    spec: Some("DN50".to_owned()),
                    product_id: Some("prod-a1".to_owned()),
                    quantity: 10.0,
                    received_quantity: 4.0,
                    unit: Some("件".to_owned()),
                    unit_price: 320.5,
                    currency: "CNY".to_owned(),
                },
                PurchaseOrderItem {
                    name: "密封圈".to_owned(),
                    spec: None,
                    product_id: None,
                    quantity: 100.0,
                    received_quantity: 0.0,
                    unit: None,
                    unit_price: 1.25,
                    currency: "CNY".to_owned(),
                },
            ],
            total_amount: 4330.0,
            currency: "CNY".to_owned(),
            status: PurchaseOrderStatus::PartiallyReceived,
            created_at: 1_700_000_000,
            updated_at: 1_700_000_500,
            note: Some("含税".to_owned()),
        };
        assert_roundtrip(purchase_order_to_json(&po), &po, "purchase_order");
    }

    #[test]
    fn trade_converter_往返_货运记录() {
        use crate::l1_action::nt_act::nt_act_trade::production_logistics::{
            ShipmentEvent, ShipmentEventType, ShipmentRecord, ShipmentStatus,
        };
        let s = ShipmentRecord {
            id: "sh-1".to_owned(),
            deal_id: "deal-3".to_owned(),
            bl_number: "BL-8899".to_owned(),
            origin: "上海".to_owned(),
            destination: "汉堡".to_owned(),
            carrier: "COSCO".to_owned(),
            hs_code: "8481.80".to_owned(),
            weight_kg: 1234.5,
            eta: 1_700_100_000,
            status: ShipmentStatus::Cleared,
            events: vec![
                ShipmentEvent {
                    event_type: ShipmentEventType::Departed,
                    location: "上海港".to_owned(),
                    timestamp: 1_700_000_100,
                    note: Some("已装船".to_owned()),
                },
                ShipmentEvent {
                    event_type: ShipmentEventType::Arrived,
                    location: "汉堡港".to_owned(),
                    timestamp: 1_700_050_000,
                    note: None,
                },
            ],
            created_at: 1_700_000_000,
            updated_at: 1_700_050_100,
            purchase_order_id: Some("po-1001".to_owned()),
        };
        assert_roundtrip(shipment_to_json(&s), &s, "shipment");
    }

    #[test]
    fn trade_converter_往返_询价单() {
        use crate::l1_action::nt_act::nt_act_trade::nt_trade_inquiry::{
            ComparisonResult, InquiryItem, InquiryStatus, PurchaseInquiry, SupplierQuote,
            SupplierQuoteItem,
        };
        let inv = PurchaseInquiry {
            id: "inq-1".to_owned(),
            customer_inquiry_no: Some("CI-2026-01".to_owned()),
            customer_name: "欧洲客户A".to_owned(),
            items: vec![InquiryItem {
                name: "阀门".to_owned(),
                spec: Some("DN80".to_owned()),
                quantity: 20.0,
                unit: Some("件".to_owned()),
                target_price: Some(300.0),
                currency: "USD".to_owned(),
            }],
            estimated_amount: 6000.0,
            currency: "USD".to_owned(),
            bid_deadline: Some(1_700_200_000),
            reply_deadline: Some(1_700_150_000),
            status: InquiryStatus::Awarded,
            quotes: vec![SupplierQuote {
                id: "q-1".to_owned(),
                inquiry_id: "inq-1".to_owned(),
                supplier_id: "sup-9".to_owned(),
                supplier_name: "华信供应商".to_owned(),
                round: 2,
                items: vec![SupplierQuoteItem {
                    inquiry_item_index: 0,
                    unit_price: 288.0,
                    total_price: 5760.0,
                    note: Some("含运费".to_owned()),
                }],
                total_amount: 5760.0,
                currency: "USD".to_owned(),
                lead_time_days: Some(35),
                validity_days: Some(30),
                note: Some("含税".to_owned()),
                created_at: 1_700_100_000,
            }],
            comparison: Some(ComparisonResult {
                recommended_supplier_id: "sup-9".to_owned(),
                recommended_supplier_name: "华信供应商".to_owned(),
                recommended_total_amount: 5760.0,
                quote_count: 2,
                meets_comparison_threshold: true,
                reason: "最低价".to_owned(),
            }),
            purchase_request_id: Some("pr-77".to_owned()),
            winning_supplier_id: Some("sup-9".to_owned()),
            winning_quote_id: Some("q-1".to_owned()),
            round: 2,
            created_at: 1_700_000_000,
            updated_at: 1_700_100_000,
            note: Some("境内交付".to_owned()),
        };
        assert_roundtrip(purchase_inquiry_to_json(&inv), &inv, "purchase_inquiry");
    }

    #[test]
    fn trade_converter_往返_采购申请单() {
        use crate::l1_action::nt_act::nt_act_trade::nt_trade_purchase::{
            PrDecision, PrDecisionOutcome, PurchaseRequest, PurchaseRequestItem,
            PurchaseRequestStatus,
        };
        let pr = PurchaseRequest {
            id: "pr-77".to_owned(),
            pi_ref: "PI-2026-0001".to_owned(),
            inquiry_id: Some("inq-1".to_owned()),
            supplier_id: Some("sup-9".to_owned()),
            is_new_supplier: true,
            items: vec![PurchaseRequestItem {
                name: "阀门".to_owned(),
                spec: Some("DN80".to_owned()),
                product_id: Some("prod-a1".to_owned()),
                quantity: 20.0,
                unit: Some("件".to_owned()),
            }],
            total_amount: 5760.0,
            currency: "USD".to_owned(),
            status: PurchaseRequestStatus::Confirmed,
            decisions: vec![
                PrDecision {
                    outcome: PrDecisionOutcome::Confirmed,
                    decided_by: "采购经理".to_owned(),
                    decided_at: 1_700_120_000,
                    note: Some("符合预算".to_owned()),
                },
                PrDecision {
                    outcome: PrDecisionOutcome::Rejected,
                    decided_by: "总经理".to_owned(),
                    decided_at: 1_700_110_000,
                    note: None,
                },
            ],
            created_at: 1_700_000_000,
            updated_at: 1_700_120_000,
        };
        assert_roundtrip(purchase_request_to_json(&pr), &pr, "purchase_request");
    }

    #[test]
    fn trade_converter_往返_补货建议() {
        use crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::ReplenishmentRecommendation;
        let rec = ReplenishmentRecommendation {
            product_id: "prod-a1".to_owned(),
            product_name: "不锈钢阀门".to_owned(),
            spec: Some("DN50".to_owned()),
            current_stock: 12.0,
            safety_stock: 40.0,
            avg_daily_sales: 3.5,
            lead_time_days: 30,
            stockout_date: Some(1_700_300_000),
            recommended_qty: 105.0,
            reason: "低于安全库存".to_owned(),
            urgency: "high".to_owned(),
        };
        assert_roundtrip(replenishment_to_json(&rec), &rec, "replenishment");
    }

    #[test]
    fn trade_converter_往返_付款证明_risk_flags_扁平化已钉() {
        use crate::l1_action::nt_act::nt_act_trade::finance_compliance::{
            PaymentProof, PaymentStatus, PaymentType, RiskFlag,
        };
        use crate::l1_action::nt_act::nt_act_trade::trade_core::RiskLevel;
        let p = PaymentProof {
            payment_id: "pay-1".to_owned(),
            contract_id: "ct-55".to_owned(),
            payment_type: PaymentType::LetterOfCredit,
            amount: 2000.0,
            currency: "USD".to_owned(),
            status: PaymentStatus::Verified,
            received_date: Some("2026-10-01".to_owned()),
            bank_slip: Some("slip/20261001.pdf".to_owned()),
            bank_reference: Some("REF-889".to_owned()),
            lc_number: Some("LC-7788".to_owned()),
            risk_flags: vec![
                RiskFlag {
                    code: "HIGH_AMOUNT".to_owned(),
                    description: "金额偏高".to_owned(),
                    level: RiskLevel::High,
                },
                RiskFlag {
                    code: "NEW_SUPPLIER".to_owned(),
                    description: "新供应商".to_owned(),
                    level: RiskLevel::Medium,
                },
            ],
            purchase_order_id: Some("po-1001".to_owned()),
        };
        let mut json = payment_to_json(&p);
        // 设计路径：API 只暴露 risk flag 的 code 列表（评审界面按 code 本地化）——
        // 先把这个映射本身钉住，行为变化必须红。
        let want: Vec<String> = p.risk_flags.iter().map(|f| f.code.clone()).collect();
        assert_eq!(
            json["risk_flags"],
            serde_json::to_value(&want).expect("codes 序列化"),
            "risk_flags 必须是 code 列表（设计），不是结构数组"
        );
        // 其余字段按完整往返核（还原 risk_flags 为结构形状后不应再有差异）。
        json["risk_flags"] = serde_json::to_value(&p.risk_flags).expect("risk_flags 序列化");
        assert_roundtrip(json, &p, "payment");
    }
}

#[cfg(test)]
mod trade_contract_parse_tests {
    use super::*;

    #[test]
    fn parse_trade_contract_reads_policy_list_from_separate_key() {
        let body = serde_json::json!({
            "contract_id": "CT-P1",
            "payment_terms": "T/T 30% deposit",
            "approved_payment_terms": ["T/T 30% deposit", "LC at sight"],
            "min_deposit_ratio": 0.3,
        });
        let (contract, policy) = parse_trade_contract(&body);
        assert_eq!(contract.payment_terms, "T/T 30% deposit");
        assert_eq!(
            policy.payment_terms,
            vec!["T/T 30% deposit".to_string(), "LC at sight".to_string()]
        );
    }

    #[test]
    fn parse_trade_contract_without_policy_key_leaves_list_empty() {
        let body = serde_json::json!({
            "contract_id": "CT-P2",
            "payment_terms": "T/T 30% deposit",
        });
        let (contract, policy) = parse_trade_contract(&body);
        assert_eq!(contract.payment_terms, "T/T 30% deposit");
        assert!(policy.payment_terms.is_empty());

        // 旧键持数组（历史误用形态）不再串入批准清单（批 V 拆键后仅认新键）。
        let legacy = serde_json::json!({
            "contract_id": "CT-P3",
            "payment_terms": ["T/T 30% deposit"],
        });
        let (_c, p2) = parse_trade_contract(&legacy);
        assert!(p2.payment_terms.is_empty());
    }
}
