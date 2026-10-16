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
use crate::l1_action::nt_act::nt_act_trade::nt_trade_crm::{CustomerGrade, CustomerStatus};
use crate::l1_action::nt_act::nt_act_trade::nt_trade_dashboard::TradeDashboardEngine;
use crate::l1_action::nt_act::nt_act_trade::nt_trade_pipeline::TradePipelineEngine;
use crate::l1_action::nt_act::nt_act_trade::nt_trade_store::{CustomerListFilter, TradeStore};
use crate::l1_action::nt_core_llm::LlmProvider;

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
    nodes.sort_by(|a, b| b.is_dir.cmp(&a.is_dir));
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
    let store = store
        .lock()
        .map_err(|e| format!("store lock poisoned: {e}"))
        .unwrap();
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
    let store = store
        .lock()
        .map_err(|e| format!("store lock poisoned: {e}"))
        .unwrap();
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
    let store = store
        .lock()
        .map_err(|e| format!("store lock poisoned: {e}"))
        .unwrap();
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
    let store = store
        .lock()
        .map_err(|e| format!("store lock poisoned: {e}"))
        .unwrap();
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
    let store = store
        .lock()
        .map_err(|e| format!("store lock poisoned: {e}"))
        .unwrap();
    // 空态：无数据时不印零
    let engine = TradeDashboardEngine::new();
    let dashboard = engine.generate_dashboard();
    Json(serde_json::json!({
        "generated_at": dashboard.generated_at,
        "sales_funnel": dashboard.sales_funnel,
        "revenue_trend": dashboard.revenue_trend,
        "customer_analytics": dashboard.customer_analytics,
        "product_analytics": dashboard.product_analytics,
        "logistics_metrics": dashboard.logistics_metrics,
        "kpi_summary": dashboard.kpi_summary,
    }))
    .into_response()
}
