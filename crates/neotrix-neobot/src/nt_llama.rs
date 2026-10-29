//! `nt_llama` — 本地 llama.cpp 推理进程管理（**跨 crate 唯一实现**）.
//!
//! ## 为什么在这个 crate
//!
//! 桌面 App 需要它，CLI 需要它，两者都只依赖 `neotrix-neobot`（7 个依赖）而
//! **不**依赖 `neotrix-core`（214 个依赖，含 candle/reqwest/ort 全家桶）——
//! 把 214 个依赖塞进 local-first 桌面 App 会直接抵消它的设计前提。
//!
//! 更要紧的是历史教训：本模块此前住在 `neotrix-core`，而 `src-tauri`（已归档）
//! 为了不依赖 neotrix-core，**自己复制了一份进程启动**（`llamacpp.rs:806`），
//! 那份副本缺 `--jinja` 且 `--ctx-size` 写死 —— 即"装完开不了话"的三条根因。
//! 复制实现正是 bug 的来源，所以这里下沉到双方共同依赖的轻 crate，
//! 由 `neotrix-core` 与 `apps/neobot-desktop` 共同 re-export / 消费。
//!
//! 依赖面刻意压到最小：`std` + `tokio::sync::Mutex`，无 candle / reqwest。

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::sync::Arc;
use tokio::sync::Mutex;


// ═══════════════════════════════════════════════════════════
// 本地端点解析 — 唯一真源
// ═══════════════════════════════════════════════════════════

/// llama.cpp / 任何 OpenAI 兼容本地端点的 base_url
///
/// 硬编码 `localhost:8080` 会在三种情况下骗人: 端口被占、多实例并存
/// (8080/8081 同时跑两个模型)、以及容器/远端部署。`NEOTRIX_LLAMACPP_BASE_URL`
/// 可覆盖。
pub fn llamacpp_base_url() -> String {
    std::env::var("NEOTRIX_LLAMACPP_BASE_URL")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "http://localhost:8080/v1".to_string())
}

/// Ollama base_url (`NEOTRIX_OLLAMA_BASE_URL` 可覆盖)
pub fn ollama_base_url() -> String {
    std::env::var("NEOTRIX_OLLAMA_BASE_URL")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "http://localhost:11434/v1".to_string())
}

/// 从 base_url 里解析端口 (取不出则 None)
pub fn port_from_url(url: &str) -> Option<u16> {
    url.split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .and_then(|hostport| hostport.rsplit_once(':'))
        .and_then(|(_, port)| port.parse::<u16>().ok())
}

/// 本地端点端口 (供启动进程时绑定用)
pub fn llamacpp_port() -> u16 {
    // 优先显式端口, 否则从 base_url 的端口解析, 都没有才回落 8080
    if let Ok(p) = std::env::var("NEOTRIX_LLAMACPP_PORT") {
        if let Ok(v) = p.parse::<u16>() {
            return v;
        }
    }
    port_from_url(&llamacpp_base_url()).unwrap_or(8080)
}

/// 本地模型体积上限 (GiB，与扫描口径 `metadata.len()/1024³` 同单位）。
/// 超过则不纳入模型池 UI（装不进本机内存）。
///
/// 推导式默认值（2026-10-16，替代硬编码 5.0）：`total_ram − 9.0`，下钳 3.0。
/// 预算线：4.0 系统保留（macOS 常驻）＋ 3.0 并发构建余量（rustc 全量链接峰值）
/// ＋ 2.0 服务开销（KV 缓存＋计算缓冲，混合架构 @q4_0 实测量级）。
/// env `NEOTRIX_MAX_MODEL_GB` 仍优先（显式指定压过推导）。
///
/// 口径诚实注记：本数只回答“装得下”，不回答“质量放行”—— 9B 质量门（E4 长检，
/// 2026-10-16 实测 11/12 FAIL 未过）归选型层（`select_best_model` 系，另立
/// intake），不许塞进内存数里伪装成已放行。
pub fn default_max_model_gb() -> f64 {
    std::env::var("NEOTRIX_MAX_MODEL_GB")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or_else(|| {
            default_max_model_gb_for_ram(HardwareProfile::detect().total_ram_gb as f64)
        })
}

/// 纯函数（可确定性单测）：内存推导上限。
pub fn default_max_model_gb_for_ram(total_ram_gb: f64) -> f64 {
    (total_ram_gb - 9.0).max(3.0)
}



/// 同步问 `http://127.0.0.1:{port}/v1/models` 当前服务的是哪个模型。
fn current_model_via_http(port: u16) -> Option<String> {
    let url = format!("http://127.0.0.1:{port}/v1/models");
    let resp = ureq::get(&url)
        .timeout(std::time::Duration::from_secs(2))
        .set("accept", "application/json")
        .call()
        .ok()?;
    let body: serde_json::Value = resp.into_json().ok()?;
    let id = body.get("data")?.as_array()?.first()?.get("id")?.as_str()?;
    let name = id.rsplit('/').next().unwrap_or(id);
    Some(name.strip_suffix(".gguf").unwrap_or(name).to_string())
}

/// 同步探活 `http://127.0.0.1:{port}/v1/models`。
///
/// 200 = 端点在服务。连接失败/超时 = 不在服务，**不区分**二者 —— 探活只需要
/// 一个布尔量，区分它们对调用方没有用处，反而会把错误类型漏到 UI 层。
fn probe_models_endpoint(port: u16) -> bool {
    let url = format!("http://127.0.0.1:{port}/v1/models");
    match ureq::get(&url)
        .timeout(std::time::Duration::from_secs(2))
        .set("accept", "application/json")
        .call()
    {
        Ok(resp) => resp.status() == 200,
        Err(_) => false,
    }
}

// ═══════════════════════════════════════════════════════════
// 硬件探测
// ═══════════════════════════════════════════════════════════

#[derive(Debug, Clone)]
pub struct HardwareProfile {
    pub total_ram_gb: u32,
    pub cpu_cores: u32,
    pub chip: String,
    pub is_apple_silicon: bool,
}

impl HardwareProfile {
    pub fn detect() -> Self {
        let total_ram_gb = Self::detect_ram_gb();
        let cpu_cores = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(4);
        let (chip, is_apple_silicon) = Self::detect_chip();
        Self { total_ram_gb, cpu_cores, chip, is_apple_silicon }
    }

    fn detect_ram_gb() -> u32 {
        if let Ok(output) = Command::new("sysctl").arg("hw.memsize").output() {
            let s = String::from_utf8_lossy(&output.stdout);
            if let Some(val) = s.split_whitespace().last() {
                if let Ok(bytes) = val.parse::<u64>() {
                    return (bytes / 1024 / 1024 / 1024) as u32;
                }
            }
        }
        16
    }

    fn detect_chip() -> (String, bool) {
        if let Ok(output) = Command::new("sysctl").args(["-n", "machdep.cpu.brand_string"]).output() {
            let chip = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let is_silicon = chip.contains("Apple");
            return (chip, is_silicon);
        }
        ("Unknown".to_string(), false)
    }
}

/// Apple P核数探测 — decode 线程数之源（`--threads`）
///
/// 上游定调（performance-tuning）：有 GPU 时线程取 4-8，与总核数无关；
/// Hannecke：线程数不得大于 P 核数，多了反慢。故取 P 核并夹紧 2..=8
///（M5=4P→4，M4 Max=12P→8）。`sysctl` 不可用时（Linux CI）按总核一半估算。
fn apple_perf_cores(total_cores: u32) -> u32 {
    if let Ok(output) = Command::new("sysctl").args(["-n", "hw.perflevel0.physicalcpu"]).output() {
        if let Ok(n) = String::from_utf8_lossy(&output.stdout).trim().parse::<u32>() {
            if n >= 2 {
                return n.min(8);
            }
        }
    }
    (total_cores / 2).clamp(2, 8)
}

// ═══════════════════════════════════════════════════════════
// 多模型管理
// ═══════════════════════════════════════════════════════════

#[derive(Debug, Clone)]
pub struct GgufModel {
    pub path: PathBuf,
    pub name: String,
    pub size_gb: f64,
    pub param_count: Option<u32>,
}

impl GgufModel {
    pub fn from_path(path: PathBuf) -> Self {
        let name = path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();
        let size_gb = std::fs::metadata(&path)
            .map(|m| m.len() as f64 / 1024.0 / 1024.0 / 1024.0)
            .unwrap_or(0.0);
        let param_count = Self::infer_params(&name);
        Self { path, name, size_gb, param_count }
    }

    fn infer_params(name: &str) -> Option<u32> {
        for token in name.split(['-', '_', ' ']) {
            if let Some(num) = token.strip_suffix('B').or_else(|| token.strip_suffix('b')) {
                if let Ok(params) = num.parse::<u32>() {
                    return Some(params);
                }
            }
        }
        None
    }
}

/// 本地 GGUF 搜索目录 —— **唯一真源**
///
/// `catalog::model_pool::LocalGgufSource` 也调这里, 避免"启动进程用的目录"
/// 和"列模型用的目录"各写一份而漂移 (改了一处忘了另一处 = 模型池里看不到
/// 正在跑的权重)。
///
/// 顺序即优先级。`NEOTRIX_MODEL_DIRS` 用 `:` 分隔可覆盖/追加。
/// 第一条兜底用 `CARGO_MANIFEST_DIR` 推出 `<repo>/models`, 不写死
/// `/Users/neo/...` —— 换用户名或换机器就失效。
pub fn model_search_dirs() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = Vec::new();

    if let Ok(custom) = std::env::var("NEOTRIX_MODEL_DIRS") {
        for part in custom.split(':') {
            let p = part.trim();
            if !p.is_empty() {
                dirs.push(PathBuf::from(p));
            }
        }
    }

    // <repo>/models — neotrix-core 的 manifest dir 是 <repo>/neotrix-core
    if let Ok(manifest) = std::env::var("CARGO_MANIFEST_DIR") {
        if let Some(repo) = Path::new(&manifest).parent() {
            dirs.push(repo.join("models"));
        }
    }
    dirs.push(PathBuf::from("models")); // cwd 相对, 兜底

    if !home.is_empty() {
        dirs.push(PathBuf::from(&home).join(".cache/neotrix/models"));
        dirs.push(PathBuf::from(&home).join(".ollama/models"));
        // Ollama blob storage (flat files)
        dirs.push(PathBuf::from(&home).join(".ollama/models/blobs"));
    }

    dirs
}

/// 扫描所有 GGUF 模型, 按大小降序
pub fn scan_models() -> Vec<GgufModel> {
    let search_dirs = model_search_dirs();
    let mut models = Vec::new();
    for dir in &search_dirs {
        if !dir.exists() { continue; }
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let p = entry.path();
                if p.is_dir() {
                    if let Ok(files) = std::fs::read_dir(&p) {
                        for f in files.filter_map(|e| e.ok()) {
                            if f.path().extension().map(|e| e == "gguf").unwrap_or(false) {
                                models.push(GgufModel::from_path(f.path()));
                            }
                        }
                    }
                } else if p.extension().map(|e| e == "gguf").unwrap_or(false) {
                    models.push(GgufModel::from_path(p));
                }
            }
        }
    }
    models.sort_by(|a, b| b.size_gb.partial_cmp(&a.size_gb).unwrap_or(std::cmp::Ordering::Equal));
    models
}

/// 自动选择最优模型
///
/// 优先级：显式钉住 > 启发式（体积序 + 质量否决）。
///
/// 1. 钉住 `NEOTRIX_LLAMA_MODEL`：按模型名精确匹配（大小写不敏感），或按直接
///    `.gguf` 路径加载。2026-10-28 新增 —— 此前只有体积序，配置里的
///    `default_model` 不参与本地权重选型，本机实测 7.1GB 旧模型静默压过
///    5.4GB 新下载模型，即「配置写的默认」不等于「真正被拉起的权重」。
/// 2. `NEOTRIX_ALLOW_UNVETTED=1`：绕过质量否决（打 WARN）。
/// 3. 体积降序 + 质量否决（DESIGN-selection-quality-veto v1）：登记表
///    （`models/quality_gates.json`）里最新 verdict 为 FAIL 的模型被跳过；
///    **缺席记录＝放行**（fail-open，无评测史的机器不变砖）。
///
/// 钉住命中 FAIL 模型时仍按显式意愿执行，但打 WARN 留痕（显式覆盖不是静默覆盖）。
/// 钉住未命中（名字不在扫描结果、路径不存在）时回退体积序并打 WARN。
pub fn select_best_model() -> Option<GgufModel> {
    let pin = pinned_model_from(std::env::var("NEOTRIX_LLAMA_MODEL").ok().as_deref());
    let ranked = scan_models();
    let verdicts = load_quality_verdicts();
    let vetoed: Vec<String> = {
        let failed: std::collections::HashSet<&str> = verdicts
            .iter()
            .filter(|(_, v)| v == "FAIL")
            .map(|(id, _)| id.as_str())
            .collect();
        ranked
            .iter()
            .filter(|m| failed.contains(m.name.as_str()))
            .map(|m| m.name.clone())
            .collect()
    };

    if let Some(target) = pin.as_deref() {
        match resolve_pin(&ranked, Some(target)) {
            PinResolution::Hit(m) => {
                if vetoed.iter().any(|v| v.eq_ignore_ascii_case(&m.name)) {
                    log::warn!(
                        "[llama] 钉住模型 {} 在质量否决表内 (FAIL)，显式钉住仍生效",
                        m.name
                    );
                }
                log_selection_pinned(&Some(m.clone()), &vetoed, false, Some(target));
                return Some(m);
            }
            PinResolution::Miss => log::warn!(
                "[llama] NEOTRIX_LLAMA_MODEL={} 未命中（既不是已扫描的模型名，也不是存在的 .gguf 路径），回退体积序",
                target
            ),
        }
    }

    if unvetted_allowed_from(std::env::var("NEOTRIX_ALLOW_UNVETTED").ok().as_deref()) {
        log::warn!("[llama] NEOTRIX_ALLOW_UNVETTED=1：质量否决已绕过，默认路由不受 verdict 约束");
        let best = ranked.into_iter().next();
        log_selection_pinned(&best, &[], true, pin.as_deref());
        return best;
    }
    let best = apply_quality_veto(ranked, &verdicts).into_iter().next();
    log_selection_pinned(&best, &vetoed, false, pin.as_deref());
    best
}

/// 选择决策日志（Altitude：目标背后的目标是默认路由可审计）。
///
/// 追加式 JSONL（`models/selection_log.jsonl`，models 整目录 gitignored，
/// 永不入库）；单文件超 1MiB 即轮转为 `.old`（单代）。I/O 全 fail-open：
/// 记账失败不得影响选型。条目只含决策事实（模型名/体积/被否决名单/是否绕过），
/// 无 prompt 无权重无密钥。
pub fn selection_log_path() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("NEOTRIX_SELECTION_LOG_DIR") {
        return std::path::PathBuf::from(dir).join("selection_log.jsonl");
    }
    quality_gates_path(std::path::Path::new(env!("CARGO_MANIFEST_DIR")))
        .parent()
        .map(|d| d.join("selection_log.jsonl"))
        .unwrap_or_else(|| std::path::PathBuf::from("selection_log.jsonl"))
}

pub fn log_selection(best: &Option<GgufModel>, vetoed: &[String], bypass: bool) {
    log_selection_pinned(best, vetoed, bypass, None);
}

/// 带钉住字段的选型日志。`pin` 为 `None` 时不写该字段（旧格式完全兼容）。
pub fn log_selection_pinned(
    best: &Option<GgufModel>,
    vetoed: &[String],
    bypass: bool,
    pin: Option<&str>,
) {
    let _ = log_selection_inner(
        &selection_log_path(),
        best,
        vetoed,
        bypass,
        pin,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    );
}

fn log_selection_inner(
    path: &std::path::Path,
    best: &Option<GgufModel>,
    vetoed: &[String],
    bypass: bool,
    pin: Option<&str>,
    now_secs: u64,
) -> std::io::Result<()> {
    const MAX_BYTES: u64 = 1024 * 1024;
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.len() >= MAX_BYTES {
            let old = path.with_extension("jsonl.old");
            let _ = std::fs::remove_file(&old);
            std::fs::rename(path, &old)?;
        }
    }
    let mut line = format!(
        "{{\"ts\":{now_secs},\"bypass\":{bypass}",
    );
    if let Some(p) = pin {
        let _ = std::fmt::Write::write_fmt(
            &mut line,
            format_args!(",\"pin\":\"{}\"", p.replace('"', "'")),
        );
    }
    match best {
        Some(m) => {
            let _ = std::fmt::Write::write_fmt(
                &mut line,
                format_args!(
                    ",\"best\":{{\"name\":\"{}\",\"size_gb\":{:.2}}}",
                    m.name.replace('"', "'"),
                    m.size_gb
                ),
            );
        }
        None => line.push_str(",\"best\":null"),
    }
    line.push_str(",\"vetoed\":[");
    for (i, v) in vetoed.iter().enumerate() {
        if i > 0 {
            line.push(',');
        }
        let _ = std::fmt::Write::write_fmt(&mut line, format_args!("\"{}\"", v.replace('"', "'")));
    }
    line.push_str("]}\n");
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    f.write_all(line.as_bytes())?;
    Ok(())
}

/// 逃生口纯判分（可单测，不碰进程 env）：恰为 "1" 才放行。
pub fn unvetted_allowed_from(val: Option<&str>) -> bool {
    val.map(|s| s.trim() == "1").unwrap_or(false)
}

/// 钉住目标纯判定（可单测）：去首尾空白；`None`/空串/纯空白 ⇒ `None`（等于未钉住）。
pub fn pinned_model_from(val: Option<&str>) -> Option<String> {
    val.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// 钉住命中（纯函数，可单测）：按 `GgufModel.name` 精确匹配，ASCII 大小写不敏感。
/// 未命中返回 `None`，回退策略由调用方决定（本模块按体积序回退并打 WARN）。
pub fn pick_pinned(models: &[GgufModel], pin: Option<&str>) -> Option<GgufModel> {
    let pin = pinned_model_from(pin)?;
    models.iter().find(|m| m.name.eq_ignore_ascii_case(&pin)).cloned()
}

/// 钉住解析结果。区分「命中」与「未命中」，让调用方能记审计日志、单测能断言回退。
#[derive(Debug, Clone)]
pub enum PinResolution {
    Hit(GgufModel),
    Miss,
}

/// 钉住解析（除文件存在性检查外无副作用）：先按名字匹配扫描结果；不中则把钉住值
/// 当 `.gguf` 路径直接加载（支持仓外或搜索目录外的显式权重）。不回退 —— 回退
/// 策略留在调用方，避免"看起来钉住了、其实是随便选的"。
pub fn resolve_pin(models: &[GgufModel], pin: Option<&str>) -> PinResolution {
    let target = match pinned_model_from(pin) {
        Some(t) => t,
        None => return PinResolution::Miss,
    };
    if let Some(m) = pick_pinned(models, Some(&target)) {
        return PinResolution::Hit(m);
    }
    let as_path = std::path::Path::new(&target);
    let is_gguf = as_path
        .extension()
        .map(|e| e.eq_ignore_ascii_case("gguf"))
        .unwrap_or(false);
    if is_gguf && as_path.is_file() {
        return PinResolution::Hit(GgufModel::from_path(as_path.to_path_buf()));
    }
    PinResolution::Miss
}

/// 显式登记表路径纯判定：非空即采用（存在性由调用方复核）。
pub fn explicit_gates_path(val: Option<&str>) -> Option<std::path::PathBuf> {
    val.filter(|s| !s.trim().is_empty())
        .map(std::path::PathBuf::from)
}

/// 登记表路径纯推导（可单测）：从 manifest dir 上溯至多 3 层找 `models/`。
pub fn quality_gates_path(manifest_dir: &std::path::Path) -> std::path::PathBuf {
    let mut cur = Some(manifest_dir);
    for _ in 0..4 {
        if let Some(d) = cur {
            let cand = d.join("models/quality_gates.json");
            if cand.exists() {
                return cand;
            }
            cur = d.parent();
        }
    }
    manifest_dir.join("models/quality_gates.json")
}

/// 加载 verdict 登记表 → `[(model_id, verdict)]`。缺失/损坏⇒空表＋WARN（fail-open）。
///
/// 路径优先级：`NEOTRIX_QUALITY_GATES` 显式路径 ＞ 编译期 manifest 上溯
/// （`env!` 烘焙，运行期 `cargo run` 的 `CARGO_MANIFEST_DIR` 指向的是顶层被运行包，
/// 不可用——2026-10-16 真机验证抓到）。
pub fn load_quality_verdicts() -> Vec<(String, String)> {
    let path = explicit_gates_path(std::env::var("NEOTRIX_QUALITY_GATES").ok().as_deref())
        .filter(|p| p.exists())
        .unwrap_or_else(|| quality_gates_path(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))));
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(_) => return Vec::new(),
    };
    let v: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            log::warn!("[llama] quality_gates.json 解析失败，已放行全部模型: {e}");
            return Vec::new();
        }
    };
    v.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|r| {
                    let id = r.get("model_id")?.as_str()?;
                    let vd = r.get("verdict")?.as_str()?;
                    Some((id.to_string(), vd.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// 质量否决纯函数：剔除 verdict 为 FAIL 的模型（按 `GgufModel.name` 精确匹配），
/// 保序（体积降序由调用方保证）。缺席记录的模型保留。
pub fn apply_quality_veto(
    models: Vec<GgufModel>,
    verdicts: &[(String, String)],
) -> Vec<GgufModel> {
    let failed: std::collections::HashSet<&str> = verdicts
        .iter()
        .filter(|(_, v)| v == "FAIL")
        .map(|(id, _)| id.as_str())
        .collect();
    models
        .into_iter()
        .filter(|m| !failed.contains(m.name.as_str()))
        .collect()
}

// ═══════════════════════════════════════════════════════════
// 配置
// ═══════════════════════════════════════════════════════════

/// Thinking / reasoning 模式 → `--reasoning on|off`
///
/// 关闭 thinking **只能**用 `--reasoning off`。两个方向相反的陷阱:
///
/// - `--chat-template-kwargs '{"enable_thinking":false}'` 在近期 build 上
///   **被静默忽略** (llama.cpp#20833)。设了以为关掉了, 日志里仍是
///   `chat template, thinking = 1`。
/// - `--reasoning-budget 0` 更糟: 它会在**每个响应开头造出一个 `</think>`**,
///   见 llama.cpp#20516 / #20548。上游明确说 "`--reasoning off` 能用就把
///   `--reasoning-budget 0` 删掉"。
///
/// 判定是否真的关掉了: 启动日志必须出现
/// `init: chat template, thinking = 0`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasoningMode {
    /// 不传 `--reasoning`, 用模型/模板的默认行为
    Auto,
    On,
    Off,
}

impl ReasoningMode {
    fn as_flag(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::On => Some("--reasoning"),
            Self::Off => Some("--reasoning"),
        }
    }

    fn as_value(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::On => Some("on"),
            Self::Off => Some("off"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LlamaServerConfig {
    pub executable: PathBuf,
    pub model_path: PathBuf,
    pub host: String,
    pub port: u16,
    pub ctx_size: u32,
    pub n_gpu_layers: i32,
    pub parallel: u32,
    pub extra_args: Vec<String>,
    /// FlashAttention (-fa 1) — 实测 +7% throughput
    pub flash_attn: bool,
    /// KV cache quantization type (-ctk / -ctv)
    pub kv_cache_type: String,
    /// mmap/mlock mode (--load-mode mlock in llama.cpp 0.3.0)
    pub load_mode: String,
    /// Batch size for prompt processing (-b)
    pub batch_size: u32,
    /// Physical micro-batch for Metal compute (-ub) — prefill 并行度
    ///
    /// 本机实测（M5 / Qwen3.5-4B-Q6_K / b10621，pp4096）：ub512=683，ub2048=607，
    /// 大 ub 反慢 ~11%。机理：DeltaNet 混合架构 24/32 层本就是 per-token 循环
    ///（quant.cpp 同样记录），大 micro-batch 只加 Metal 调度开销、不加并行收益。
    /// 故全档 512 并用回归锁锁死；Hannecke 的 `-ub 2048` 系纯注意力模型的结论，
    /// 在本架构上不成立（引用≠证据，见 R-GRAN）。
    pub ubatch_size: u32,
    /// Threads for CPU inference (-t)
    pub threads: u32,
    /// Threads for batch/prompt processing (-tb) — prefill 吞吐
    ///
    /// 上游例 `--threads 4 --threads-batch 8`；decode 用 P 核数，prefill 用 2x。
    pub threads_batch: u32,
    /// `--jinja` — 用 GGUF 内嵌的 chat template
    ///
    /// **默认必须是 true。** 缺这个 flag 时 llama-server 退回启发式解析器,
    /// 不认 Qwen3.5/3.6 的 `<tool_call><function=…>` XML 和 `<think>` 分隔符,
    /// 于是工具调用以纯文本漏出、思考块变成乱码 —— 这就是"装完开不了话"的第一条
    /// 根因。上游排查文档原话: 在 Qwen3 / DeepSeek-R1 上缺 `--jinja`,
    /// "that's almost certainly the problem"。
    pub jinja: bool,
    /// thinking 模式 (见 [`ReasoningMode`])
    pub reasoning: ReasoningMode,
    /// `--no-prefill-assistant` — 禁用 assistant prefill
    ///
    /// Qwen3.5 系把 assistant prefill 判为与 `enable_thinking` 冲突, 直接返回
    /// `400 "Assistant response prefill is incompatible with enable_thinking."`
    /// (llama.cpp#20861)。凡是会在多轮里回传不完整 assistant 消息的 agent
    /// 前端 (OpenCode / Copilot 等) 都会踩到, 且间歇复现。NeoTrix 自身是 agent
    /// 框架, 默认开启这个绕过。
    pub no_prefill_assistant: bool,
    /// SSD 流式 MoE 档位 (Edge0 吸收, Apache-2.0)：开启后 llama-server 走
    /// `--no-mmap`（权重从磁盘流式读取而非文件映射），降低常驻内存。
    /// 默认 false；只有确认目标模型大于可用 RAM 时打开。
    pub ssd_offload: bool,
    /// prerouter 路由预测 (Edge0 `Recover-LoRA`+prerouter 吸收)：
    /// **未接线规格**：Edge0 该能力依赖其自有 fork 的补丁，上游 llama.cpp
    /// 无对应 flag。字段保留做规格记账，**不发任何 flag**（零读点开关）。
    pub router_predict: bool,
}

impl Default for LlamaServerConfig {
    fn default() -> Self {
        Self {
            executable: PathBuf::from("llama-server"),
            model_path: PathBuf::new(),
            host: "127.0.0.1".to_string(),
            port: llamacpp_port(),
            ctx_size: 4096,
            n_gpu_layers: 99,
            parallel: 1,
            extra_args: vec![],
            flash_attn: true,     // 实测 +7%
            kv_cache_type: "q4_0".to_string(),  // 实测最优
            load_mode: "mlock".to_string(),     // llama.cpp 0.3.0
            batch_size: 512,      // 本机 pp4096 实测 b512 更快（729 vs 683），见 compute 注释
            ubatch_size: 512,     // 实测 ub2048 反慢 ~11%，全档 512 并锁死
            threads: 4,           // 有 GPU 时 4-8 与核数无关，多于 P 核反慢（旧 8）
            threads_batch: 8,     // 上游例 --threads 4 --threads-batch 8
            jinja: true,          // 缺了 = 工具调用/思考块全漏
            reasoning: ReasoningMode::Auto,
            no_prefill_assistant: true,  // agent 循环必需
            ssd_offload: false,   // 默认关：需目标模型 > RAM 才开
            router_predict: false, // 未接线规格（见字段文档）
        }
    }
}

impl LlamaServerConfig {
    pub fn to_args(&self) -> Vec<String> {
        let mut args = vec![
            "-m".to_string(), self.model_path.to_string_lossy().to_string(),
            "--host".to_string(), self.host.clone(),
            "--port".to_string(), self.port.to_string(),
            // 必须显式给: 省略时 llama.cpp 按 GGUF metadata 尝试分配满
            //    原生窗口 (Qwen3.5 = 262144), 在 16GB 机器上直接 OOM。
            "--ctx-size".to_string(), self.ctx_size.to_string(),
            "--n-gpu-layers".to_string(), self.n_gpu_layers.to_string(),
            "--parallel".to_string(), self.parallel.to_string(),
            "--batch-size".to_string(), self.batch_size.to_string(),
            "--ubatch-size".to_string(), self.ubatch_size.to_string(),
            "--threads".to_string(), self.threads.to_string(),
            "--threads-batch".to_string(), self.threads_batch.to_string(),
        ];

        // ── `--jinja`: 用 GGUF 内嵌 chat template ──
        // 缺了会退回启发式解析器, 不认 Qwen3.5/3.6 的 tool_call XML 与
        // <think> 分隔符 → 工具调用/思考块以纯文本漏出 (llama.cpp#20861
        // 上游排查结论)。这是"装完开不了话"的第一根因。
        if self.jinja {
            args.push("--jinja".to_string());
        }

        // ── `--reasoning on|off`: 唯一的正确 thinking 开关 ──
        // 刻意**不**实现 `--reasoning-budget`: 那个 flag 会在响应开头造出
        // </think> (llama.cpp#20516/#20548), 而 --chat-template-kwargs
        // 已被静默忽略 (#20833)。见 ReasoningMode 文档。
        if let (Some(flag), Some(val)) = (self.reasoning.as_flag(), self.reasoning.as_value()) {
            args.push(flag.to_string());
            args.push(val.to_string());
        }

        // ── `--no-prefill-assistant`: 绕开 agent 循环的 400 ──
        // "Assistant response prefill is incompatible with enable_thinking."
        // (llama.cpp#20861)
        if self.no_prefill_assistant {
            args.push("--no-prefill-assistant".to_string());
        }

        // FlashAttention — 实测 9.06 vs 8.37 tok/s
        if self.flash_attn {
            args.push("-fa".to_string());
            args.push("1".to_string());
        }

        // KV cache quantization — 实测 q4_0 最优
        if !self.kv_cache_type.is_empty() && self.kv_cache_type != "f16" {
            args.push("-ctk".to_string());
            args.push(self.kv_cache_type.clone());
            args.push("-ctv".to_string());
            args.push(self.kv_cache_type.clone());
        }

        // load-mode mlock (llama.cpp 0.3.0+)
        if !self.load_mode.is_empty() && self.load_mode != "none" {
            args.push("--load-mode".to_string());
            args.push(self.load_mode.clone());
        }

        // SSD 流式档位 (Edge0)：--no-mmap 强制从磁盘流式读，绕开 mmap 驻留。
        if self.ssd_offload {
            args.push("--no-mmap".to_string());
        }

        args.extend(self.extra_args.clone());
        args
    }

    pub fn base_url(&self) -> String {
        format!("http://{}:{}/v1", self.host, self.port)
    }
}

/// 判定是否为 Qwen3.5/3.6/3.8 系混合架构 (Gated DeltaNet + Gated Attention)
///
/// 依据是文件名 —— `compute_optimal_config` 只拿到路径, 不解析 GGUF metadata。
/// 宁可漏判 (退回保守档) 也不误判。
fn is_qwen_hybrid(model_path: &Path) -> bool {
    let name = model_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    // qwen3.5 / qwen35 / qwen3_5 / qwen3.6 / qwen3.8 …
    let has_qwen = name.contains("qwen");
    let has_hybrid_gen = ["qwen3.5", "qwen35", "qwen3_5", "qwen3.6", "qwen36", "qwen3_6", "qwen3.8", "qwen38", "qwen3_8"]
        .iter()
        .any(|g| name.contains(g));
    has_qwen && has_hybrid_gen
}

/// 基于硬件 + 模型计算最优参数
///
/// M5 16GB 实测基准 (Qwen3.5-9B Q5_K_M, 2026-09-01):
/// `batch=512, flash_attn=1, kv=q4_0, threads=8` → 9.06 tok/s gen, 23.39 tok/s prefill。
/// **ctx 不再取那个测速值**, 见下方说明。
pub fn compute_optimal_config(model_path: &Path, hw: &HardwareProfile) -> LlamaServerConfig {
    let model_size_gb = std::fs::metadata(model_path)
        .map(|m| m.len() as f64 / 1024.0 / 1024.0 / 1024.0)
        .unwrap_or(7.0);
    let n_gpu_layers = if hw.is_apple_silicon { 99 } else { 35 };
    let system_reserved_gb = 4.0;
    let _available_gb = (hw.total_ram_gb as f64 - model_size_gb - system_reserved_gb).max(2.0);
    // threads：有 GPU 时取 P 核数（夹 2..=8），多于 P 核反慢
    // （上游 token_generation_performance_tips：-t 4 比 -t 7 快 9.1 vs 8.7；
    // Hannecke：N 不得大于 P 核数；M5=4P 取 4，M4 Max=12P 取 8）。
    let threads = if hw.is_apple_silicon { apple_perf_cores(hw.cpu_cores) } else { hw.cpu_cores.saturating_sub(2).max(2) };
    let threads_batch = if hw.is_apple_silicon { (threads * 2).min(hw.cpu_cores).max(threads) } else { threads };

    // ═══════════════════════════════════════════════════════════
    // ctx 预算 (2026-09-28 修正)
    // ═══════════════════════════════════════════════════════════
    //
    // 旧逻辑按模型文件大小分档给 2048/4096/8192, 那是为了在 4096 上测 tok/s
    // 而定的值。它有两个致命问题:
    //
    // 1. **Qwen 官方要求 thinking 模式至少 128K 上下文** —— "we advise
    //    maintaining a context length of at least 128K tokens to preserve
    //    thinking capabilities" (Qwen3.6-27B 卡)。ctx=4096 下 thinking 已经
    //    废了, 这是"装完开不了话"的第二条根因。吞吐慢几个点换来能思考是划算的。
    //
    // 2. Qwen3.5/3.6/3.8 是 Gated DeltaNet + Gated Attention 混合架构,
    //    `full_attention_interval = 4` → 32 层里只有 8 层是真注意力, 其余 24 层
    //    是**不随上下文增长**的固定状态。按 Qwen3.5-4B 实测超参
    //    (embedding 2560 / kv_heads 4 / head_dim 160) 算:
    //
    //      KV/token = 8层 × 2(K+V) × 4 kv_heads × 160 × dtype
    //        f16   = 20.0 KB → 262144 tok = 5.37 GB
    //        q4_0  =  5.6 KB → 262144 tok = 1.47 GB
    //
    //    对照同尺寸**纯 Transformer** 4B @f16: 64 KB/token → 262144 = 16.8 GB,
    //    单机装不下。所以混合架构让 262K 在 16GB 机器上真正可行。
    //
    // 前提是**显式**给 `--ctx-size` —— 省略时 llama.cpp 会按 metadata 尝试
    //    分配满原生窗口, 在 16GB 上直接 OOM。这正是 `to_args()` 无条件写
    //    `--ctx-size` 的原因。
    //
    // 非混合架构走原来的保守分档 (纯 Transformer 的 KV 随层数线性增长)。
    let hybrid = is_qwen_hybrid(model_path);
    let ctx_size: u32 = if hybrid {
        if model_size_gb > 12.0 {
            65536    // 27B+: 权重大, 但混合架构 KV 仍便宜
        } else if model_size_gb > 5.0 {
            131072   // 9B 级: 满足 thinking 的 128K 底线
        } else {
            262144   // ≤5GB (2B/4B): 原生窗口满配, KV 仅 ~1.5GB @q4_0
        }
    } else if model_size_gb > 12.0 {
        2048   // 70B+ models: minimize context
    } else if model_size_gb > 5.0 {
        4096   // 7-14B models: 实测最优
    } else {
        8192   // Small models: can afford more context
    };

    // batch/ubatch：全档 b512/ub512（2026-10-15 本机实测，不再分档）。
    //
    // 实测（M5 / Qwen3.5-4B-Q6_K / llama.cpp b10621 / ngl99 / fa1，同机同天）：
    //   pp4096: b512/ub512/t4 =729，b2048/ub512/t4 =683，b2048/ub2048/t4 =607，
    //           b2048/ub2048/t8 =593，旧档 b512/ub512/t8/q4 =714
    //   9B-Q4_K_M（2026-10-15 同机同协议，b512/ub512/t4/q4）：pp512=507，
    //           tg128=14.64，pp4096=266 —— 16G 可跑无 OOM；decode 为 4B 的 ~69%，
    //           长 prefill ~37%（旧档 9.06 系老构建，已作废）。E2E：E1 工具调用
    //          （finish=tool_calls+args合法）、E2 三轮无400、E3 无think泄漏
    //           （活服务 :8089 实测）；E4 长检因服务中断未跑，挂起 —— 质量档有条件
    //           转正（仅质量敏感任务），默认不动，E4 补跑前不接生产流量。
    //   pp512 : 四档 843~864 打平（短 prompt 下 batch 无关）
    //   tg128 : t4 档 21.1~21.3，t8 档 20.1~21.2（t4 稳定 ≥ t8，+1~6%）
    // 结论：ub512 最优（大 ub 纯亏 ~11%）；b512 最优（大 b 亏 ~7%）；
    // KV q8/q4 在 pp/tg 双双打平 → 按质量+显存预算选（见下）。
    // 机理见字段文档（DeltaNet per-token 循环）。`batch >= ub` 恒成立。
    let (batch_size, ubatch_size) = (512, 512);

    // KV：≤5GB 用 q8_0（3.2G 权重 + ~2.9G KV@262k 仍充足，质量/速度优于 q4_0，
    // 上游多份指南的甜点值）；>5GB 回 q4_0 省 30-50% 显存保长 ctx。
    let kv_cache_type = if model_size_gb <= 5.0 { "q8_0" } else { "q4_0" };

    log::info!(
        "[llama] auto-config: {} | {}GB RAM | {} cores | model {:.1}GB | ctx {} ({}) | gpu {} | threads {}/{} | b {}/ub {} | fa=1 | kv={} | jinja=1",
        hw.chip, hw.total_ram_gb, hw.cpu_cores, model_size_gb, ctx_size,
        if hybrid { "hybrid" } else { "dense" },
        n_gpu_layers, threads, threads_batch, batch_size, ubatch_size, kv_cache_type
    );

    LlamaServerConfig {
        executable: find_executable().unwrap_or_else(|| PathBuf::from("llama-server")),
        model_path: model_path.to_path_buf(),
        host: "127.0.0.1".to_string(),
        port: llamacpp_port(),
        ctx_size,
        n_gpu_layers,
        parallel: 1,
        extra_args: vec![],
        flash_attn: true,          // 实测 +7%
        kv_cache_type: kv_cache_type.to_string(),
        load_mode: "mlock".to_string(),     // llama.cpp 0.3.0
        batch_size,
        ubatch_size,
        threads,
        threads_batch,
        jinja: true,               // 缺了 = 工具调用/思考块全漏
        // 混合架构默认关 thinking: 4B 在 agent 负载下有 H5H5H5 式重复倾向
        // (llama.cpp PR #23802 讨论实测), 且 --reasoning off 是唯一可靠开关。
        // 需要深度思考时把这里改成 ReasoningMode::On。
        reasoning: ReasoningMode::Off,
        no_prefill_assistant: true,  // agent 循环必需
        ssd_offload: false,
        router_predict: false,
    }
}

// ═══════════════════════════════════════════════════════════
// 进程管理器
// ═══════════════════════════════════════════════════════════

static GLOBAL_MANAGER: OnceLock<Arc<LlamaProcessManager>> = OnceLock::new();

pub fn global_manager() -> &'static Arc<LlamaProcessManager> {
    GLOBAL_MANAGER.get_or_init(|| {
        Arc::new(LlamaProcessManager::new(LlamaServerConfig::default()))
    })
}

pub struct LlamaProcessManager {
    config: Mutex<LlamaServerConfig>,
    child: Arc<Mutex<Option<Child>>>,
}

impl LlamaProcessManager {
    pub fn new(config: LlamaServerConfig) -> Self {
        Self { config: Mutex::new(config), child: Arc::new(Mutex::new(None)) }
    }

    /// 全流程自适应启动: 硬件探测 → 选模型 → 计算参数 → 启动 → OOM回退 → 看门狗
    pub async fn auto_start(&self) -> Result<(), String> {
        let hw = HardwareProfile::detect();
        let model = select_best_model()
            .ok_or_else(|| "No GGUF model found in ~/.cache/neotrix/models/".to_string())?;

        let base_config = compute_optimal_config(&model.path, &hw);
        *self.config.lock().await = base_config.clone();

        if Self::is_port_in_use(base_config.port).await {
            log::info!("[llama] already running on port {}", base_config.port);
            return Ok(());
        }

        // OOM 回退: 从大到小**完整阶梯**尝试 ctx_size。
        //
        // 2026-09-28: base ctx 上限已从 4096 提到 262144 (混合架构下 KV 只要
        // ~1.5GB @q4_0)。旧写法 `[base, base/2, base/4, 16384, 8192, 4096]`
        // 在 base=262144 时会跳过 32768 档, 降级粒度太粗。
        //
        // 每次尝试 2s 间隔; 真实 OOM 时进程会提前退出被 try_wait 抓到, 快速
        // 返回, 不会吃满 60s 超时。
        let mut ctx_fallbacks: Vec<u32> = Vec::new();
        let mut probe = base_config.ctx_size;
        while probe >= 4096 {
            ctx_fallbacks.push(probe);
            probe /= 2;
        }
        let mut last_err = String::new();
        for &ctx in &ctx_fallbacks {
            let mut cfg = base_config.clone();
            cfg.ctx_size = ctx;
            *self.config.lock().await = cfg.clone();

            log::info!("[llama] attempting ctx_size={}", ctx);
            match self.spawn_and_wait(&cfg).await {
                Ok(()) => {
                    self.spawn_watchdog().await;
                    return Ok(());
                }
                Err(e) => {
                    log::warn!("[llama] failed ctx={}: {}", ctx, e);
                    last_err = e;
                    self.kill_child().await;
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                }
            }
        }
        Err(format!("All ctx attempts failed. Last: {}", last_err))
    }

    async fn spawn_and_wait(&self, config: &LlamaServerConfig) -> Result<(), String> {
        let args = config.to_args();
        log::info!("[llama] {:?} {}", config.executable, args.join(" "));

        let child = Command::new(&config.executable)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("spawn failed: {}", e))?;

        *self.child.lock().await = Some(child);

        for i in 0..60 {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            if Self::is_port_in_use(config.port).await {
                log::info!("[llama] ready on port {} ({}s, ctx={})", config.port, i + 1, config.ctx_size);
                return Ok(());
            }
            // 检查进程是否提前退出 (try_wait 需要 &mut, MutexGuard 里是 &Child)
            let exited = {
                let mut guard = self.child.lock().await;
                if let Some(ref mut child) = *guard {
                    child.try_wait().ok().flatten().is_some()
                } else {
                    false
                }
            };
            if exited {
                return Err("llama-server exited prematurely".to_string());
            }
        }
        Err(format!("timeout after 60s on port {}", config.port))
    }

    async fn spawn_watchdog(&self) {
        let child_arc = self.child.clone();
        let config_arc = Arc::new(self.config.lock().await.clone());
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                let port = config_arc.port;
                if !Self::is_port_in_use(port).await {
                    log::warn!("[llama watchdog] server down, restarting...");
                    {
                        let mut guard = child_arc.lock().await;
                        if let Some(ref mut c) = *guard { let _ = c.kill(); }
                        *guard = None;
                    }
                    let args = config_arc.to_args();
                    if let Ok(new_child) = Command::new(&config_arc.executable)
                        .args(&args)
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .spawn()
                    {
                        *child_arc.lock().await = Some(new_child);
                        for _ in 0..30 {
                            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                            if Self::is_port_in_use(port).await {
                                log::info!("[llama watchdog] restarted OK");
                                break;
                            }
                        }
                    }
                }
            }
        });
    }

    async fn kill_child(&self) {
        let mut guard = self.child.lock().await;
        if let Some(ref mut child) = *guard {
            let _ = child.kill();
            let _ = child.wait();
        }
        *guard = None;
    }

    /// 探活本地推理端点。
    ///
    /// 保持 `async` 签名（调用方在用 `.await`），但内部走 `ureq` 阻塞客户端
    /// 并放进 `spawn_blocking` —— 不把 `reqwest` 拖进本 crate。`reqwest` 带
    /// 整套 TLS/asynch 依赖，与本 crate "local-first + 依赖最少" 的前提冲突；
    /// `ureq` 已在依赖表里且零 TLS，正是探活这种一次性调用需要的。
    pub async fn is_port_in_use(port: u16) -> bool {
        tokio::task::spawn_blocking(move || probe_models_endpoint(port))
            .await
            .unwrap_or(false)
    }

    pub async fn stop(&self) {
        self.kill_child().await;
        log::info!("[llama] stopped");
    }

    /// 问端点当前服务的是哪个模型（`/v1/models` 的第一个 `id`）。
    ///
    /// 返回的是**文件 stem**（剥掉路径与 `.gguf`），好和 `GgufModel::name`
    /// 直接比对 —— 端点返回的是路径，不剥的话调用方的 `selected` 永远为 false。
    ///
    /// 端点不在服务时返回 `None`，不报错：探活失败对调用方只是"没有在跑"。
    pub async fn current_model(&self) -> Option<String> {
        let port = self.config.lock().await.port;
        tokio::task::spawn_blocking(move || current_model_via_http(port))
            .await
            .ok()
            .flatten()
    }

    pub async fn health_check(&self) -> bool {
        let port = self.config.lock().await.port;
        Self::is_port_in_use(port).await
    }

    /// 替换启动配置（换模型时用）。
    ///
    /// 只换参数不重启 —— 调用方负责决定何时 `stop()` + `auto_start()`。
    /// 之所以不把"换配置并重启"合成一步：那次重启必须是**先停后起**，
    /// 同名端口上两个 llama-server 会抢 KV cache，第二个起来时 prefill 会
    /// 随机失败。分两步让这个顺序在调用方一眼可见。
    pub async fn set_config(&self, config: LlamaServerConfig) {
        *self.config.lock().await = config;
    }

    pub async fn current_config(&self) -> LlamaServerConfig {
        self.config.lock().await.clone()
    }
}

impl Drop for LlamaProcessManager {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.child.try_lock() {
            if let Some(ref mut child) = *guard { let _ = child.kill(); }
        }
    }
}

// ═══════════════════════════════════════════════════════════
// 查找可执行文件
// ═══════════════════════════════════════════════════════════

pub fn find_executable() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("/opt/homebrew/bin/llama-server"),
        PathBuf::from("/usr/local/bin/llama-server"),
        PathBuf::from("~/.local/bin/llama-server"),
        PathBuf::from("llama-server"),
    ];
    for c in &candidates {
        if c.exists() { return Some(c.clone()); }
    }
    let cellar = Path::new("/opt/homebrew/Cellar/llama.cpp");
    if cellar.exists() {
        if let Ok(rs) = std::fs::read_dir(cellar) {
            let mut versions: Vec<_> = rs
                .filter_map(|e| e.ok())
                .filter(|e| e.path().is_dir())
                .collect();
            versions.sort_by_key(|v| std::cmp::Reverse(v.file_name()));
            if let Some(v) = versions.first() {
                let bin = v.path().join("bin").join("llama-server");
                if bin.exists() { return Some(bin); }
            }
        }
    }
    if let Ok(output) = Command::new("which").arg("llama-server").output() {
        let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !path.is_empty() { return Some(PathBuf::from(path)); }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssd_offload_emits_no_mmap_flag() {
        let mut cfg = LlamaServerConfig::default();
        assert!(!cfg.ssd_offload);
        assert!(
            !cfg.to_args().iter().any(|a| a == "--no-mmap"),
            "default must not emit --no-mmap"
        );
        cfg.ssd_offload = true;
        assert!(
            cfg.to_args().iter().any(|a| a == "--no-mmap"),
            "ssd_offload=true must emit --no-mmap"
        );
    }

    #[test]
    fn router_predict_is_spec_only_no_flag() {
        let cfg = LlamaServerConfig {
            router_predict: true,
            ..Default::default()
        };
        // 未接线规格：打开字段也不得凭空发 flag（零读点开关红线）。
        assert!(
            !cfg.to_args().iter().any(|a| a.contains("router") || a.contains("prerouter")),
            "router_predict must not emit any flag until upstream flag exists"
        );
    }

    #[test]
    fn test_hardware_detect() {
        // HONESTY: This test asserts hardware properties that are machine-dependent.
        // On CI or non-M-series machines, total_ram_gb and cpu_cores will differ.
        // These assertions verify detection works, not specific hardware values.
        let hw = HardwareProfile::detect();
        assert!(hw.total_ram_gb > 0, "RAM detection should return positive value");
        assert!(hw.cpu_cores > 0, "CPU core detection should return positive value");
    }

    #[test]
    fn test_scan_models() {
        // HONESTY: Requires GGUF models in the expected directory.
        // On machines without models, this test will fail.
        // Mock filesystem or use a test fixture directory.
        let models = scan_models();
        if models.is_empty() {
            // No GGUF models found — expected on machines without local models.
            // Wire remote model catalog and assert non-empty from at least one source.
        } else {
            assert!(models.iter().all(|m| m.size_gb > 0.0),
                "all scanned models must have positive size");
        }
    }

    #[test]
    fn test_select_best() {
        // HONESTY: Depends on scan_models() finding local GGUF models.
        // Use a mock or fixture for deterministic testing.
        let m = select_best_model();
        if let Some(model) = m {
            assert!(model.size_gb > 0.0, "selected model must have positive size");
        }
        // None is acceptable if no local models exist.
    }

    #[test]
    fn default_max_model_gb_derivation() {
        // 纯函数：三档边界全确定（16 进制浮点精确值，无容差）。
        assert_eq!(default_max_model_gb_for_ram(16.0), 7.0);
        assert_eq!(default_max_model_gb_for_ram(32.0), 23.0);
        assert_eq!(default_max_model_gb_for_ram(8.0), 3.0, "小内存下钳保池非空");
        // 本机真值不断言具体数（换机器即变），只断言下界。
        let live =
            default_max_model_gb_for_ram(HardwareProfile::detect().total_ram_gb as f64);
        assert!(live >= 3.0, "推导值不得击穿下钳: {live}");
    }

    fn mk_model(name: &str, size_gb: f64) -> GgufModel {
        GgufModel { path: std::path::PathBuf::from(name), name: name.to_string(), size_gb, param_count: None }
    }

    #[test]
    fn veto_skips_recorded_fail() {
        // 活夹具：9B-FAIL 记录在表 → 被跳过（去掉否决即变红）。
        let models = vec![mk_model("qwen-9b-q4km", 5.24), mk_model("qwen-4b", 3.6)];
        let verdicts = vec![("qwen-9b-q4km".to_string(), "FAIL".to_string())];
        let kept = apply_quality_veto(models, &verdicts);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].name, "qwen-4b");
    }

    #[test]
    fn veto_pass_and_empty_keep_all() {
        // 死夹具：PASS 表／空表 → 与今日行为一致，保序。
        let models = vec![mk_model("qwen-9b-q4km", 5.24), mk_model("qwen-4b", 3.6)];
        let kept = apply_quality_veto(models.clone(), &[]);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].name, "qwen-9b-q4km");
        let pass = vec![("qwen-9b-q4km".to_string(), "PASS".to_string())];
        assert_eq!(apply_quality_veto(models, &pass).len(), 2);
    }

    #[test]
    fn veto_missing_verdict_and_escape() {
        // 缺席 verdict 放行（fail-open 锁死）＋逃生口纯判分（不碰进程 env）。
        let models = vec![mk_model("unknown-model", 1.0)];
        let verdicts = vec![("other".to_string(), "FAIL".to_string())];
        assert_eq!(apply_quality_veto(models, &verdicts).len(), 1);
        assert!(unvetted_allowed_from(Some("1")));
        assert!(unvetted_allowed_from(Some(" 1 ")), "首尾空白容忍");
        assert!(!unvetted_allowed_from(Some("0")));
        assert!(!unvetted_allowed_from(Some("yes")));
        assert!(!unvetted_allowed_from(None));
        assert_eq!(
            explicit_gates_path(Some("/x/gates.json")),
            Some(std::path::PathBuf::from("/x/gates.json"))
        );
        assert_eq!(explicit_gates_path(Some("  ")), None);
        assert_eq!(explicit_gates_path(None), None);
    }

    #[test]
    fn pin_wins_over_size_order() {
        // 活夹具：体积序把 7.1GB 旧模型排第一，钉住 5.0GB 新模型必须返回新模型。
        // 去掉 pick_pinned 的调用（或把钉住挪到体积序之后）即变红。
        let ranked = vec![mk_model("qwen-9b-old", 7.1), mk_model("lfm-2.6b-new", 5.0)];
        assert_eq!(ranked[0].name, "qwen-9b-old", "前提：体积序确实把旧模型排在前");
        let picked = pick_pinned(&ranked, Some("lfm-2.6b-new")).expect("钉住应命中");
        assert_eq!(picked.name, "lfm-2.6b-new");
    }

    #[test]
    fn pin_normalizes_and_misses_are_none() {
        // 空值归一：空白等同未钉住（否则配置里的空串会让选型静默失效）。
        assert_eq!(pinned_model_from(Some("  m  ")), Some("m".to_string()));
        assert_eq!(pinned_model_from(Some("   ")), None);
        assert_eq!(pinned_model_from(Some("")), None);
        assert_eq!(pinned_model_from(None), None);
        let models = vec![mk_model("LFM2.5-2.6B-Q3.8-TBrilliance-BF16", 5.03)];
        // 大小写不敏感：手写错大小写不应让钉住静默失效。
        assert!(pick_pinned(&models, Some("lfm2.5-2.6b-q3.8-tbrilliance-bf16")).is_some());
        // 未命中必须是 None（调用方据此回退并打 WARN），不得返回"随便一个"。
        assert!(pick_pinned(&models, Some("absent-model")).is_none());
        assert!(pick_pinned(&models, None).is_none());
    }

    #[test]
    fn pin_resolves_path_form_and_misses() {
        // 路径形式：名字不在扫描结果里，但文件存在 ⇒ 必须按路径加载（显式权重逃生口）。
        let dir = std::env::temp_dir().join(format!("nt_pin_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("tmpdir");
        let p = dir.join("weird.v2.gguf");
        std::fs::write(&p, b"GGUF").expect("seed");
        match resolve_pin(&[], Some(p.to_str().expect("utf8"))) {
            PinResolution::Hit(m) => assert_eq!(m.name, "weird.v2"),
            PinResolution::Miss => panic!("路径钉住必须命中"),
        }
        // 名字优先于路径：同名模型存在时按名字命中扫描结果。
        let ranked = vec![mk_model("by-name", 1.0)];
        match resolve_pin(&ranked, Some("BY-NAME")) {
            PinResolution::Hit(m) => assert_eq!(m.name, "by-name"),
            PinResolution::Miss => panic!("名字钉住必须命中"),
        }
        // 未命中：不存在的路径 / 非 gguf 路径 / 空白 / 未设置 ⇒ Miss（调用方回退）。
        assert!(matches!(resolve_pin(&[], Some("/nonexistent/x.gguf")), PinResolution::Miss));
        assert!(matches!(resolve_pin(&[], Some("/tmp")), PinResolution::Miss));
        assert!(matches!(resolve_pin(&[], Some("   ")), PinResolution::Miss));
        assert!(matches!(resolve_pin(&[], None), PinResolution::Miss));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn selection_log_roundtrip_and_rotation() {
        // 决策日志：两行可解析＋字段齐＋超 1MiB 轮转（单代 .old）。
        let dir = std::env::temp_dir().join(format!("nt_sellog_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("tmpdir");
        let p = dir.join("selection_log.jsonl");
        let m = GgufModel {
            path: std::path::PathBuf::from("qwen-9b"),
            name: "qwen-9b".to_string(),
            size_gb: 5.24,
            param_count: None,
        };
        log_selection_inner(&p, &Some(m), &["bad-9b".to_string()], false, Some("qwen-9b"), 1700000000)
            .expect("写行");
        log_selection_inner(&p, &None, &[], true, None, 1700000001).expect("写行");
        let text = std::fs::read_to_string(&p).expect("回读");
        eprintln!("SELLOG-TEXT[{text}]");
        assert_eq!(text.lines().count(), 2);
        for line in text.lines() {
            let v: serde_json::Value = serde_json::from_str(line).expect("行必须是合法 JSON");
            assert!(v.get("ts").is_some() && v.get("bypass").is_some() && v.get("vetoed").is_some());
        }
        let first: serde_json::Value = serde_json::from_str(text.lines().next().unwrap()).expect("首行合法 JSON");
        assert_eq!(first.get("best").and_then(|b| b.get("name")).and_then(|n| n.as_str()), Some("qwen-9b"));
        assert_eq!(
            first.get("pin").and_then(|p| p.as_str()),
            Some("qwen-9b"),
            "钉住必须进审计日志"
        );
        let size_gb: f64 = first
            .get("best")
            .and_then(|b| b.get("size_gb"))
            .and_then(|s| s.as_f64())
            .unwrap_or(0.0);
        assert!((size_gb - 5.24).abs() < 1e-9);
        let second: serde_json::Value = serde_json::from_str(text.lines().nth(1).unwrap()).expect("二行合法 JSON");
        assert!(second.get("best").is_none() || second["best"].is_null());
        assert!(second.get("bypass").and_then(|b| b.as_bool()).unwrap_or(false));
        // 轮转：预填超限 → 下一次写轮转旧文件并重开。
        std::fs::write(&p, vec![b'x'; 1024 * 1024 + 8]).expect("seed");
        log_selection_inner(&p, &None, &[], false, None, 1).expect("轮转写");
        assert!(p.with_extension("jsonl.old").exists(), "超限必须轮转");
        assert!(std::fs::read_to_string(&p).expect("读新").lines().count() == 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn selection_log_path_default_name() {
        // 默认路径文件名恒定（目录随 manifest 上溯；不断言目录本身，换机构建即变）。
        assert_eq!(
            selection_log_path().file_name().and_then(|s| s.to_str()),
            Some("selection_log.jsonl")
        );
    }

    #[test]
    fn quality_gates_path_upwalk() {
        // 上溯找到 models/quality_gates.json；找不到回退默认拼接。
        let root = std::env::temp_dir().join(format!("nt_veto_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let manifest = root.join("a/b");
        std::fs::create_dir_all(root.join("models")).expect("tmpdir");
        std::fs::write(root.join("models/quality_gates.json"), "[]").expect("seed");
        assert_eq!(quality_gates_path(&manifest), root.join("models/quality_gates.json"));
        // 缺表用完全独立的根（上溯 4 层内无 models/quality_gates.json）→ 回退默认拼接。
        let root2 = std::env::temp_dir().join(format!("nt_veto_bare_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root2);
        let bare = root2.join("nomodels/deep/x");
        assert_eq!(
            quality_gates_path(&bare),
            bare.join("models/quality_gates.json"),
            "无表时回退默认拼接"
        );
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&root2);
    }

    #[test]
    fn test_compute_optimal() {
        // HONESTY: Requires a real model file and hardware profile.
        // Use mock hardware profile and model path for deterministic testing.
        let hw = HardwareProfile::detect();
        if let Some(model) = select_best_model() {
            let cfg = compute_optimal_config(&model.path, &hw);
            assert!(cfg.ctx_size >= 2048, "context size should be at least 2048");
            assert!(cfg.parallel >= 1, "parallel should be at least 1");
            assert!(cfg.n_gpu_layers >= 0, "GPU layers should be non-negative");
        }
        // Skip assertions if no model available — test documents behavior.
    }

    /// 回归锁: `--jinja` 必须在参数里。
    ///
    /// 缺它 llama-server 退回启发式解析器, 不认 Qwen3.5 的 tool_call XML 与
    /// `<think>` 分隔符 → "装完开不了话"。曾因漏加导致整条本地链不可用。
    #[test]
    fn test_jinja_flag_always_present() {
        let cfg = LlamaServerConfig::default();
        let args = cfg.to_args();
        assert!(
            args.iter().any(|a| a == "--jinja"),
            "--jinja 必须无条件出现在 llama-server 参数里, 实际: {:?}",
            args
        );
    }

    /// 回归锁: 关 thinking 只能用 `--reasoning off`。
    ///
    /// 两个方向相反的陷阱 (llama.cpp#20833 / #20516 / #20548):
    /// `--chat-template-kwargs '{"enable_thinking":false}'` 被**静默忽略**;
    /// `--reasoning-budget 0` 反而在响应开头造出 `</think>`。
    /// 两者都不许出现在参数里。
    #[test]
    fn test_no_reasoning_budget_and_no_template_kwargs() {
        for mode in [ReasoningMode::Auto, ReasoningMode::On, ReasoningMode::Off] {
            let cfg = LlamaServerConfig { reasoning: mode, ..LlamaServerConfig::default() };
            let args = cfg.to_args();
            assert!(
                !args.iter().any(|a| a == "--reasoning-budget"),
                "不得下发 --reasoning-budget (mode={:?})", mode
            );
            assert!(
                !args.iter().any(|a| a == "--chat-template-kwargs"),
                "不得下发 --chat-template-kwargs (mode={:?})", mode
            );
            match mode {
                ReasoningMode::Auto => {
                    assert!(!args.iter().any(|a| a == "--reasoning"),
                        "Auto 模式不应下发 --reasoning");
                }
                _ => {
                    let i = args.iter().position(|a| a == "--reasoning")
                        .expect("--reasoning 应存在");
                    let want = if mode == ReasoningMode::On { "on" } else { "off" };
                    assert_eq!(args.get(i + 1).map(String::as_str), Some(want),
                        "--reasoning 后的值应为 {:?}", want);
                }
            }
        }
    }

    /// 回归锁: agent 循环需要 `--no-prefill-assistant`。
    ///
    /// 否则 Qwen3.5 系返回 400 "Assistant response prefill is incompatible with
    /// enable_thinking." (llama.cpp#20861), OpenCode / Copilot 类前端必踩。
    #[test]
    fn test_no_prefill_assistant_default_on() {
        let args = LlamaServerConfig::default().to_args();
        assert!(
            args.iter().any(|a| a == "--no-prefill-assistant"),
            "默认必须带 --no-prefill-assistant, 实际: {:?}", args
        );
    }

    /// 混合架构 (Qwen3.5/3.6/3.8) 的 ctx 必须给到 thinking 底线以上。
    ///
    /// Qwen 官方: "advise maintaining a context length of at least 128K tokens to
    /// preserve thinking capabilities"。旧逻辑一律给 4096 → thinking 已废。
    #[test]
    fn test_hybrid_arch_gets_large_ctx() {
        let hw = HardwareProfile { total_ram_gb: 16, cpu_cores: 10, chip: "Apple M5".into(), is_apple_silicon: true };
        // 用不存在的路径: size 回落 7.0GB, 落在 5~12GB 档 (9B 级)
        let fake9b = PathBuf::from("/nonexistent/Qwen3.5-9B-fable-Q4_K_M.gguf");
        let cfg = compute_optimal_config(&fake9b, &hw);
        assert!(cfg.ctx_size >= 131072, "9B 混合架构 ctx 应 ≥131072, 实际 {}", cfg.ctx_size);

        let fake4b = PathBuf::from("/nonexistent/Qwen3.5-4B-Uncensored-Q4_K_M.gguf");
        let cfg4 = compute_optimal_config(&fake4b, &hw);
        // 4B 权重 <5GB 走不到 (路径不存在 → 回落 7GB), 所以只断言不退回 4096
        assert!(cfg4.ctx_size >= 131072, "4B 混合架构 ctx 应 ≥131072, 实际 {}", cfg4.ctx_size);
    }

    /// 非混合架构 (纯 Transformer) 保持保守分档, 不受混合架构放宽影响。
    #[test]
    fn test_dense_arch_keeps_conservative_ctx() {
        let hw = HardwareProfile { total_ram_gb: 16, cpu_cores: 10, chip: "Apple M5".into(), is_apple_silicon: true };
        let dense = PathBuf::from("/nonexistent/Meta-Llama-3.1-8B-Instruct-Q4_K_M.gguf");
        let cfg = compute_optimal_config(&dense, &hw);
        assert_eq!(cfg.ctx_size, 4096, "纯 Transformer 8B 应仍是 4096, 实际 {}", cfg.ctx_size);
    }

    /// 混合架构识别: 只认 Qwen3.5+ 世代, 不得把 Qwen3 / Llama 误判进来。
    #[test]
    fn test_is_qwen_hybrid_detection() {
        assert!(is_qwen_hybrid(Path::new("/m/Qwen3.5-4B-uncensored.gguf")));
        assert!(is_qwen_hybrid(Path::new("/m/qwen35-9b.gguf")));
        assert!(is_qwen_hybrid(Path::new("/m/Qwen3_6-27B.gguf")));
        assert!(is_qwen_hybrid(Path::new("/m/Qwen3.8-27B-Uncensored.gguf")));
        // 旧世代 / 其他家族 → false (退回保守档)
        assert!(!is_qwen_hybrid(Path::new("/m/Qwen3-4B-Instruct-2507.gguf")));
        assert!(!is_qwen_hybrid(Path::new("/m/Meta-Llama-3.1-8B.gguf")));
        assert!(!is_qwen_hybrid(Path::new("/m/MiniCPM5-2B.gguf")));
        assert!(!is_qwen_hybrid(Path::new("/m/gemma-4-e4b-it.gguf")));
    }

    /// 回归锁: 提速档 `--ubatch-size` / `--threads-batch` 必须下发且取实测最优值。
    ///
    /// 旧逻辑只发 `-b/--threads`（Apple b512 且从不设 ub）。本机实测钉死
    /// b512/ub512（pp4096：729 vs b2048/ub2048 的 607），缺任一或悄悄改大即回退。
    #[test]
    fn test_ubatch_and_threads_batch_flags_emitted() {
        let args = LlamaServerConfig::default().to_args();
        let pos = |f: &str| args.iter().position(|a| a == f)
            .unwrap_or_else(|| panic!("缺 flag {f}，实际: {args:?}"));
        let b: u32 = args[pos("--batch-size") + 1].parse().expect("batch 应为数字");
        let ub: u32 = args[pos("--ubatch-size") + 1].parse().expect("ubatch 应为数字");
        assert!(b >= ub, "必须 batch({b}) >= ubatch({ub})");
        assert!(args.iter().any(|a| a == "--threads-batch"), "缺 --threads-batch");
        // 实测最优，不许悄悄改大（大 b/ub 在本架构上反慢）
        assert_eq!(b, 512, "默认 batch 应 512（实测），实际 {b}");
        assert_eq!(ub, 512, "默认 ubatch 应 512（实测），实际 {ub}");
    }

    /// Apple 线程数来自 P 核探测（2..=8），threads-batch 为其 2x（不超总核）。
    ///
    /// 上游 token_generation_performance_tips：-t 4（9.1 tok/s）快于 -t 7（8.7）；
    /// Hannecke：线程数不得大于 P 核数。HONESTY：精确值与机器有关（本机 M5=4P→4/8），
    /// 故只锁区间与接线关系，不锁常量（Linux CI 走 fallback 照样绿）。
    #[test]
    fn test_apple_threads_from_perf_cores() {
        let hw = HardwareProfile { total_ram_gb: 16, cpu_cores: 10, chip: "Apple M5".into(), is_apple_silicon: true };
        let fake = PathBuf::from("/nonexistent/Qwen3.5-9B-fable-Q4_K_M.gguf");
        let cfg = compute_optimal_config(&fake, &hw);
        assert!((2..=8).contains(&cfg.threads), "Apple threads 应在 2..=8，实际 {}", cfg.threads);
        assert_eq!(cfg.threads, apple_perf_cores(10), "threads 必须消费 P 核探测值");
        assert_eq!(cfg.threads_batch, (cfg.threads * 2).min(10).max(cfg.threads), "threads-batch 应为 2x（不超总核）");
    }

    /// 9B 档（5~12GB）：batch/ubatch 取实测最优，KV 保守 q4_0 保长 ctx。
    #[test]
    fn test_mid_tier_batch_ubatch_kv() {
        let hw = HardwareProfile { total_ram_gb: 16, cpu_cores: 10, chip: "Apple M5".into(), is_apple_silicon: true };
        // 不存在路径 → size 回落 7.0GB，正好落 5~12GB 档
        let fake9b = PathBuf::from("/nonexistent/Qwen3.5-9B-fable-Q4_K_M.gguf");
        let cfg = compute_optimal_config(&fake9b, &hw);
        assert_eq!(cfg.batch_size, 512, "9B batch 应 512（实测），实际 {}", cfg.batch_size);
        assert_eq!(cfg.ubatch_size, 512, "9B ubatch 应 512（实测），实际 {}", cfg.ubatch_size);
        assert_eq!(cfg.kv_cache_type, "q4_0", "9B KV 应 q4_0，实际 {}", cfg.kv_cache_type);
    }

    /// 小模型档（≤5GB）：b512/ub512 + KV q8_0（KV 在 pp/tg 双双打平，按质量选）。
    ///
    /// 用 1GB 临时文件模拟（不依赖真实权重，CI 可跑）。
    #[test]
    fn test_small_model_gets_max_prefill_and_q8() {
        let dir = std::env::temp_dir();
        let p = dir.join("Qwen3.5-4B-nt_llama_speed_smoke_1gb.gguf");
        let f = std::fs::File::create(&p).expect("建临时文件");
        f.set_len(1024 * 1024 * 1024).expect("截断到 1GB");
        let hw = HardwareProfile { total_ram_gb: 16, cpu_cores: 10, chip: "Apple M5".into(), is_apple_silicon: true };
        let cfg = compute_optimal_config(&p, &hw);
        let _ = std::fs::remove_file(&p);
        assert_eq!(cfg.batch_size, 512, "小模型 batch 应 512（实测），实际 {}", cfg.batch_size);
        assert_eq!(cfg.ubatch_size, 512, "小模型 ubatch 应 512（实测），实际 {}", cfg.ubatch_size);
        assert!(cfg.batch_size >= cfg.ubatch_size, "batch 必须 >= ubatch");
        assert_eq!(cfg.kv_cache_type, "q8_0", "小模型 KV 应 q8_0，实际 {}", cfg.kv_cache_type);
        assert_eq!(cfg.ctx_size, 262144, "小模型 ctx 应满血 262144，实际 {}", cfg.ctx_size);
    }

    /// 回归锁：单槽位（parallel=1）是前缀缓存的前提。
    ///
    /// 2026-10-15 本机实测（llama-server + 新 flags）：同前缀第二轮
    /// prompt_n 812→51，KV 复用自动发生。parallel>1 会把同会话打散到多槽，
    /// 缓存命中率塌掉，多轮 agent 的 prefill 成本翻倍。单用户场景不许动。
    #[test]
    fn test_single_slot_for_prefix_cache() {
        let hw = HardwareProfile { total_ram_gb: 16, cpu_cores: 10, chip: "Apple M5".into(), is_apple_silicon: true };
        let fake = PathBuf::from("/nonexistent/Qwen3.5-4B-fable-Q6_K.gguf");
        let cfg = compute_optimal_config(&fake, &hw);
        assert_eq!(cfg.parallel, 1, "parallel 必须=1（前缀缓存前提），实际 {}", cfg.parallel);
        let args = cfg.to_args();
        let i = args.iter().position(|a| a == "--parallel").expect("缺 --parallel");
        assert_eq!(args.get(i + 1).map(String::as_str), Some("1"), "--parallel 后应为 1");
    }
}
