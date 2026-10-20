//! KB 快照持久化 — 读写 + 趋势追加 + 金标刷新

use super::core::CoreSnapshot;

/// KB namespace 与 key
pub(crate) const NAMESPACE: &str = "consciousness";
pub(crate) const KEY: &str = "core";
/// **后台树**快照键（2026-10-20 A4）—— 与 `KEY`（CORE 树）**分开**：
/// 两者是**两棵不同的树**（CORE 树由 `consciousness_core` 驱动；后台树由
/// `nt_mind_background_loop` 的 600s tick 驱动）⇒ 共用一个键会互相覆盖。
pub(crate) const BACKGROUND_KEY: &str = "background_tree";

/// D1 口径标记常量 — NT-CORE 树快照口径
pub const PHI_SOURCE_TAG_TREE: &str = "tree_snapshot_iit";
/// D3 金标键
pub(crate) const GOLD_STANDARD_KEY: &str = "gold_standard";
/// D3 来源标注
pub(crate) const GOLD_STANDARD_SOURCE_CORE: &str = "core_snapshot";
/// D2 趋势序列上限
pub(crate) const TREND_CAP: usize = 128;
/// 金标双阈值本地镜像
pub(crate) const GOLD_STANDARD_PHI_THRESHOLD: f64 = 0.33;
pub(crate) const GOLD_STANDARD_COHERENCE_THRESHOLD: f64 = 0.7;

/// 打开 KB 连接
fn open_kb() -> Result<rusqlite::Connection, String> {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let path = std::path::PathBuf::from(home)
        .join(".neotrix")
        .join("knowledge.db");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("KB dir: {}", e))?;
    }
    let conn = rusqlite::Connection::open(&path).map_err(|e| format!("KB open: {}", e))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| format!("KB busy_timeout: {}", e))?;
    let _ = conn.execute_batch("PRAGMA journal_mode=WAL;");
    crate::l0_substrate::nt_core_kb_primitives::schema_initialize(&conn)
        .map_err(|e| format!("KB init: {}", e))?;
    Ok(conn)
}

/// 意识域「写了但值无人读」的键清单（2026-10-20 A8）。
///
/// 背景：awareness/audit handler 每 tick 往 `"consciousness"` 命名空间写这些键，
/// 但**全仓无值消费者** —— 唯一按命名空间整扫的 `galaxy_hygiene` 只挑「hub 形状」
/// 的值（`v.get("hub") / v.get("identity")`）⇒ 这些键的**值**一直没人读。
/// 本常量 + [`load_awareness_reports`] 给它们**真实读者**（MCP `consciousness_status`
/// 的 `awareness` 块）⇒ 写不再是无消费者的空转。
pub(crate) const AWARENESS_KEYS: [&str; 7] = [
    "phi_report",
    "gold_standard",
    "trends",
    "blind_spots",
    "intra_reflection",
    "conversation",
    "write_guard_audit",
];

/// 读意识域报告（值 → 已解析 JSON；不存在/坏 JSON 的键直接略过）。
pub(crate) fn load_awareness_reports() -> Vec<(String, serde_json::Value)> {
    let Ok(conn) = open_kb() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for key in AWARENESS_KEYS {
        let Ok(Some(raw)) = crate::l0_substrate::nt_core_kb_primitives::kv_get(
            &conn, NAMESPACE, key,
        ) else {
            continue;
        };
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            out.push((key.to_string(), v));
        }
    }
    out
}

/// 读**后台树**快照（A4：后台树跨进程存活）。
pub(crate) fn load_background_snapshot() -> Option<CoreSnapshot> {
    let conn = open_kb().ok()?;
    let raw = crate::l0_substrate::nt_core_kb_primitives::kv_get(&conn, NAMESPACE, BACKGROUND_KEY)
        .ok()??;
    serde_json::from_str(&raw).ok()
}

/// 落**后台树**快照（A4）—— 写独立键，不与 CORE 树抢 `KEY`。
pub(crate) fn persist_background_snapshot(snap: &CoreSnapshot) -> Result<(), String> {
    let conn = open_kb()?;
    let json = serde_json::to_string(snap).map_err(|e| format!("background snapshot serialize: {e}"))?;
    crate::l0_substrate::nt_core_kb_primitives::kv_set(&conn, NAMESPACE, BACKGROUND_KEY, &json)
}

/// 落**后台树**快照（直接给树，省调用方自己投影）。
pub(crate) fn persist_background_tree(
    tree: &crate::l5_cognition::nt_core_consciousness_tree::ConsciousnessTree,
) -> Result<(), String> {
    let snap = crate::l5_cognition::consciousness_core::core::core_snapshot_from_tree(tree);
    persist_background_snapshot(&snap)
}

/// 从**后台树**快照复原树（A4 的读侧：重启后树接着长，不从零开始）。
pub(crate) fn load_background_tree(
) -> Option<crate::l5_cognition::nt_core_consciousness_tree::ConsciousnessTree> {
    let snap = load_background_snapshot()?;
    Some(crate::l5_cognition::consciousness_core::core::tree_from_snapshot(&snap))
}

pub(crate) fn load_snapshot() -> Option<CoreSnapshot> {
    let conn = open_kb().ok()?;
    load_snapshot_from_conn(&conn)
}

/// 连接注入版快照读取
fn load_snapshot_from_conn(conn: &rusqlite::Connection) -> Option<CoreSnapshot> {
    let raw =
        crate::l0_substrate::nt_core_kb_primitives::kv_get(conn, NAMESPACE, KEY).ok()??;
    serde_json::from_str(&raw).ok()
}

/// 持久化核心快照, 返回实际落盘的合并视图
pub(crate) fn persist_snapshot(snap: &CoreSnapshot) -> Result<CoreSnapshot, String> {
    let conn = open_kb()?;
    persist_snapshot_to_conn(&conn, snap)
}

/// 连接注入版持久化
pub(crate) fn persist_snapshot_to_conn(
    conn: &rusqlite::Connection,
    snap: &CoreSnapshot,
) -> Result<CoreSnapshot, String> {
    let mut out = snap.clone();
    let (prev_phi_hist, prev_coh_hist, prev_cycle) = match load_snapshot_from_conn(conn)
    {
        Some(prev) => (prev.phi_trend, prev.coherence_trend, Some(prev.cycle)),
        None => (Vec::new(), Vec::new(), None),
    };
    out.phi_trend = merge_trend_sample(prev_phi_hist, prev_cycle, snap.cycle, snap.phi);
    out.coherence_trend =
        merge_trend_sample(prev_coh_hist, prev_cycle, snap.cycle, snap.coherence);
    let json = serde_json::to_string(&out).map_err(|e| format!("snapshot serialize: {}", e))?;
    crate::l0_substrate::nt_core_kb_primitives::kv_set(conn, NAMESPACE, KEY, &json)?;
    refresh_gold_standard(conn, &out);
    Ok(out)
}

/// D2 趋势采样合并
fn merge_trend_sample(
    mut hist: Vec<f64>,
    prev_cycle: Option<u64>,
    cur_cycle: u64,
    value: f64,
) -> Vec<f64> {
    match (hist.last_mut(), prev_cycle) {
        (Some(last), Some(c)) if c == cur_cycle => *last = value,
        _ => hist.push(value),
    }
    if hist.len() > TREND_CAP {
        let excess = hist.len() - TREND_CAP;
        hist.drain(..excess);
    }
    hist
}

/// D3 接线: core 快照落盘时同步刷新 `consciousness/gold_standard`
fn refresh_gold_standard(conn: &rusqlite::Connection, snap: &CoreSnapshot) {
    let is_phi_conscious = snap.phi > GOLD_STANDARD_PHI_THRESHOLD;
    let is_coherent = snap.coherence > GOLD_STANDARD_COHERENCE_THRESHOLD;
    let gs = serde_json::json!({
        "phi": snap.phi,
        "coherence": snap.coherence,
        "is_phi_conscious": is_phi_conscious,
        "is_coherent": is_coherent,
        "is_conscious_like": is_phi_conscious && is_coherent,
        "phi_confidence": snap.phi.clamp(0.0, 1.0),
        "coherence_confidence": snap.coherence.clamp(0.0, 1.0),
        "phi_threshold": GOLD_STANDARD_PHI_THRESHOLD,
        "coherence_threshold": GOLD_STANDARD_COHERENCE_THRESHOLD,
        "calibrated": true,
        "source": GOLD_STANDARD_SOURCE_CORE,
        "cycle": snap.cycle,
        "timestamp": chrono::Utc::now().to_rfc3339(),
    });
    let _ = crate::l0_substrate::nt_core_kb_primitives::kv_set(
        conn,
        NAMESPACE,
        GOLD_STANDARD_KEY,
        &gs.to_string(),
    );
}

/// 从 KB 读取快照并重建树
pub(crate) fn load_or_new() -> crate::l5_cognition::nt_core_consciousness_tree::ConsciousnessTree {
    use super::core::tree_from_snapshot;
    let tree = crate::l5_cognition::nt_core_consciousness_tree::ConsciousnessTree::new();
    match load_snapshot() {
        Some(snap) => tree_from_snapshot(&snap),
        None => tree,
    }
}
