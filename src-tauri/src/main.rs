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
        .invoke_handler(tauri::generate_handler![get_surfaces, ping, updater_keygen, updater_sign])
        .run(tauri::generate_context!())
        .expect("spike shell failed to run");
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
}
