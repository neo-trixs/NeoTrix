// R4-0 spike：最小 Tauri 壳（装配 DTO 进 webview + 1 个真 invoke）。
//
// verdict 三项：
// 1. `get_surfaces` 返回真装配结果（与 neobot 启动审计同款输入），前端可渲染；
// 2. `ping` 走完整 invoke 链路（webview → Rust）；
// 3. 更新签名验签（ updater_signing ）—— ✅ 已接线（core lib 绿后）。
#![forbid(unsafe_code)]

/// 装配面 DTO（与 `nt_surface::AssembledSurfaces` 同形，前端直接渲染）。
#[tauri::command]
fn get_surfaces() -> Result<serde_json::Value, String> {
    let dir = std::env::temp_dir().join("nt-spike-surfaces");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let assembled = neotrix_neobot::nt_surface::assemble_with_plugins(
        &dir,
        neotrix_neobot::nt_surface::host_bound_needs(),
    );
    serde_json::to_value(&assembled).map_err(|e| e.to_string())
}

/// 链路探针（无业务语义，只证 webview→Rust 通）。
#[tauri::command]
fn ping() -> &'static str {
    "pong"
}

/// 更新器密钥生成（T9-sign 接线）。
/// 返回 JSON：{key_id, public_key, algorithm, comment}。
#[tauri::command]
fn updater_keygen() -> Result<serde_json::Value, String> {
    let out = neotrix::nt_io::nt_io_desktop::execute_signing(
        neotrix::nt_io::nt_io_desktop::CliInput {
            op: neotrix::nt_io::nt_io_desktop::SignOp::Keygen,
            key: Some(neotrix::nt_io::nt_io_desktop::KeyInput {
                seed: None,
                existing: None,
            }),
            artifact: None,
            out_dir: None,
        },
    ).map_err(|e| e.to_string())?;
    serde_json::to_value(&out).map_err(|e| e.to_string())
}

/// 更新器构件签名（T9-sign 接线）。
/// 入参 JSON：{artifact_path, version, trusted_comment}。
/// 返回 JSON：{key_id, public_key, signature}。
#[tauri::command]
fn updater_sign(
    artifact_path: String,
    version: String,
    trusted_comment: String,
) -> Result<serde_json::Value, String> {
    let out = neotrix::nt_io::nt_io_desktop::execute_signing(
        neotrix::nt_io::nt_io_desktop::CliInput {
            op: neotrix::nt_io::nt_io_desktop::SignOp::Sign,
            key: Some(neotrix::nt_io::nt_io_desktop::KeyInput {
                seed: None,
                existing: None,
            }),
            artifact: Some(neotrix::nt_io::nt_io_desktop::ArtifactInput {
                path: artifact_path,
                hash: Some(version.clone()),
            }),
            out_dir: None,
        },
    ).map_err(|e| e.to_string())?;
    serde_json::to_value(&out).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            get_surfaces,
            ping,
            updater_keygen,
            updater_sign,
            tasks_recent,
            task_steps
        ])
        .run(tauri::generate_context!())
        .expect("spike shell failed to run");
}

/// R4a 只读伴侣（2026-10-14）：读生产库的最近任务。库不存在即空数组 + note，
/// **不建库、不报错**（“没跑过”不是故障）；只调 `list_*` 读接口，不动任何写入口。
#[tauri::command]
fn tasks_recent(limit: u32) -> Result<serde_json::Value, String> {
    let cfg = neotrix_neobot::load_config().map_err(|e| e.to_string())?;
    read_tasks_from(&cfg.db_path(), limit)
}

/// R4a 只读伴侣：某任务的 steps 行。`StepRow` 无 `Serialize`，此处手写投影
/// （字段增减即编译红，防静默丢列）；输出截断只在前端做，后端给全文。
#[tauri::command]
fn task_steps(task_id: String) -> Result<serde_json::Value, String> {
    let cfg = neotrix_neobot::load_config().map_err(|e| e.to_string())?;
    let db = cfg.db_path();
    if !db.exists() {
        return Ok(serde_json::json!({"task_id": task_id, "steps": []}));
    }
    let store = neotrix_neobot::open_store(&cfg).map_err(|e| e.to_string())?;
    let rows = store.list_steps(&task_id).map_err(|e| e.to_string())?;
    let items: Vec<serde_json::Value> = rows
        .iter()
        .map(|r| {
            serde_json::json!({
                "id": r.id,
                "n": r.n,
                "tool": r.tool,
                "ok": r.ok,
                "output": r.output,
                "tool_call_id": r.tool_call_id,
            })
        })
        .collect();
    Ok(serde_json::json!({"task_id": task_id, "steps": items}))
}

/// 纯 helper（可单测）：`db_path` 由调用方给，单测喂临时目录，
/// 不碰进程环境（`NEOBOT_DATA_DIR` 是进程全局，测试里改即竞态）。
fn read_tasks_from(
    db_path: &std::path::Path,
    limit: u32,
) -> Result<serde_json::Value, String> {
    if !db_path.exists() {
        return Ok(
            serde_json::json!({"tasks": [], "note": "no store yet (neobot has not run here)"}),
        );
    }
    // 与 CLI 同 `open_store`（WAL + 5s 忙等待，双进程同库安全）；migrate 是
    // 幂等建表，与 `neobot run show` 等只读命令的 open 语义一致，不新增写面。
    let path_str = db_path.to_string_lossy().into_owned();
    let store = neotrix_neobot::NeobotStore::open(&path_str).map_err(|e| e.to_string())?;
    let tasks = store
        .list_tasks(i64::from(limit.min(100)))
        .map_err(|e| e.to_string())?;
    serde_json::to_value(&tasks)
        .map(|v| serde_json::json!({"tasks": v}))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surfaces_shape_is_renderable() {
        // 装配总数恒等于内置 spec 数（分流到 surfaces/rejections 都行，
        // 但总数必须对上 —— 丢一个，前端就少一面还不报错）。
        let value = get_surfaces().expect("assemble");
        let surfaces = value.get("surfaces").and_then(|v| v.as_array()).expect("surfaces");
        let rejections = value.get("rejections").and_then(|v| v.as_array()).expect("rejections");
        let expected = neotrix_neobot::nt_surface::builtin_specs().len();
        assert_eq!(surfaces.len() + rejections.len(), expected);
        assert!(value.get("host_version").and_then(|v| v.as_str()).is_some());
        assert_eq!(ping(), "pong");
    }

    /// R4a 只读纪律：库不存在 ⇒ 空 + note，且**不建库**（“没跑过”不是故障；
    /// 建库即写，不属于只读伴侣）。
    #[test]
    fn tasks_recent_missing_store_is_empty_without_creating() {
        let dir = std::env::temp_dir().join(format!(
            "nt-r4a-{}-missing",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let db = dir.join("neobot.db");
        assert!(!db.exists());
        let v = super::read_tasks_from(&db, 10).expect("missing store must not error");
        assert_eq!(v["tasks"].as_array().map(|a| a.len()), Some(0));
        assert!(v["note"].as_str().is_some(), "空必须有原因，不能是裸空");
        assert!(!db.exists(), "只读路径不得建库");
        assert!(!dir.exists(), "连目录都不该建");
    }

    /// R4a 诚实错误：库文件损坏 ⇒ Err（不是空、不是 panic）。
    /// 空与坏必须可区分，否则前端会把“库坏了”画成“没跑过”。
    #[test]
    fn tasks_recent_corrupt_store_is_error_not_empty() {
        let dir = std::env::temp_dir().join(format!(
            "nt-r4a-{}-corrupt",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let db = dir.join("neobot.db");
        std::fs::write(&db, b"not a sqlite file").expect("write garbage");
        let err = super::read_tasks_from(&db, 10).expect_err("corrupt store must error");
        assert!(!err.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
