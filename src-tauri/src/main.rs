// R4-0 spike：最小 Tauri 壳（装配 DTO 进 webview + 1 个真 invoke）。
//
// verdict 三项：
// 1. `get_surfaces` 返回真装配结果（与 neobot 启动审计同款输入），前端可渲染；
// 2. `ping` 走完整 invoke 链路（webview → Rust）；
// 3. 更新签名验签（ updater_signing ）—— ⛔  parked：依赖 neotrix-core，
//    其 lib 当前红（他窗 shield 提交），绿了再接。缺这一项 spike 不算全绿。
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

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![get_surfaces, ping])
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
