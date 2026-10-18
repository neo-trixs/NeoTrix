//! `nt_parity_file` —— 首扇真门：文件操作 parity（R0-2 首落子，R2 模式）。
//!
//! 录制（真 DSH Harness，`tests/fixtures/parity-file-door.json`，2026-10-13）→
//! 回放（nth 自有 `nt_workspace::{read_text, write_text}`，同相对路径、全新
//! temp 根）→ `nt_parity::Door` 比字节 + 错误形。
//!
//! ## ⛔ 形状纪律（两边各走各的 jail，根不同，比“形”不比“径”）
//!
//! - `ok`：写成功（`b""`）/ 读成功（内容字节全等）。
//! - `refused`：越界拒绝（DSH 串含 `escap`；nth 侧 `Denied{..}`）。
//! - `error`：其余一切失败（含缺文件；两边文案不同，只认“有错”）。
//! - 映射函数各自单测（合成输入），录制体只读不改 —— 改录制体等于改尺子。
//!
//! ## 已知边界（本门不判）
//!
//! - 超限：DSH 512KiB 与 nth 预算同数但不同配，配出来再比（配错会误红）。
//! - DSH 缺文件错误串带 jail 绝对路径（信息泄露嫌疑，已记 follow-up，不在本门改）。

use crate::nt_error::NtBotError;
#[cfg(test)]
use crate::nt_parity::{Door, RecordedCase};

/// DSH 录制体 →（输出字节，错误形）。
pub fn dsh_shape(body: &serde_json::Value) -> (Vec<u8>, Option<String>) {
    let ok = body.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
    if ok {
        let bytes = body
            .get("content")
            .and_then(|v| v.as_str())
            .map(|s| s.as_bytes().to_vec())
            .unwrap_or_default();
        return (bytes, None);
    }
    let err = body.get("error").and_then(|v| v.as_str()).unwrap_or("");
    if err.contains("escap") {
        (Vec::new(), Some("refused".to_owned()))
    } else if err.is_empty() {
        (Vec::new(), Some("malformed".to_owned()))
    } else {
        (Vec::new(), Some("error".to_owned()))
    }
}

/// nth 自有结果 →（输出字节，错误形）。`ok_bytes` 把成功值投影成可比字节。
pub fn native_shape<T>(
    result: Result<T, NtBotError>,
    ok_bytes: impl FnOnce(T) -> Vec<u8>,
) -> (Vec<u8>, Option<String>) {
    match result {
        Ok(value) => (ok_bytes(value), None),
        Err(NtBotError::Denied { .. }) => (Vec::new(), Some("refused".to_owned())),
        Err(_) => (Vec::new(), Some("error".to_owned())),
    }
}

/// 录制夹具（`tests/fixtures/parity-file-door.json`，`CARGO_MANIFEST_DIR` 定位）。
#[cfg(test)]
fn fixture_cases() -> Vec<(String, String, serde_json::Value, String)> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/parity-file-door.json");
    let text = std::fs::read_to_string(&path).expect("parity fixture missing");
    let doc: serde_json::Value = serde_json::from_str(&text).expect("fixture json");
    let seed = doc
        .get("seed_content")
        .and_then(|v| v.as_str())
        .expect("seed")
        .to_owned();
    doc.get("cases")
        .and_then(|v| v.as_array())
        .expect("cases")
        .iter()
        .map(|case| {
            (
                case.get("name").and_then(|v| v.as_str()).expect("name").to_owned(),
                case.get("path").and_then(|v| v.as_str()).expect("path").to_owned(),
                case.get("recorded_body").expect("recorded_body").clone(),
                seed.clone(),
            )
        })
        .collect()
}

/// 回放：同相对路径打 nth 自有实现（全新 temp 根；写用例先以种子布场）。
#[cfg(test)]
fn replay_native(
    workspace: &std::path::Path,
    op: &str,
    path: &str,
    seed: &str,
) -> (Vec<u8>, Option<String>) {
    let budget = crate::nt_config::default_write_budget();
    match op {
        "write" if path == "parity/door-write.txt" => {
            let result = crate::nt_workspace::write_text(workspace, path, seed, budget);
            native_shape(result, |_| Vec::new())
        }
        "write" => {
            let result = crate::nt_workspace::write_text(workspace, path, "x", budget);
            native_shape(result, |_| Vec::new())
        }
        _ => {
            let result = crate::nt_workspace::read_text(workspace, path);
            native_shape(result, |file| file.content.into_bytes())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_map_honestly() {
        assert_eq!(dsh_shape(&serde_json::json!({"ok": true})), (vec![], None));
        assert_eq!(
            dsh_shape(&serde_json::json!({"ok": true, "content": "ab"})),
            (b"ab".to_vec(), None)
        );
        assert_eq!(
            dsh_shape(&serde_json::json!({"ok": false, "error": "path escapes X"})),
            (vec![], Some("refused".to_owned()))
        );
        assert_eq!(
            dsh_shape(&serde_json::json!({"ok": false, "error": "ENOENT nope"})),
            (vec![], Some("error".to_owned()))
        );
        assert_eq!(
            dsh_shape(&serde_json::json!({})),
            (vec![], Some("malformed".to_owned()))
        );
        assert_eq!(native_shape(Ok(()), |_| vec![1]), (vec![1], None));
        assert_eq!(
            native_shape::<()>(
                Err(NtBotError::Denied { rule: "r".into(), reason: "x".into() }),
                |_| vec![]
            ),
            (vec![], Some("refused".to_owned()))
        );
        assert_eq!(
            native_shape::<()>(Err(NtBotError::Io("gone".into())), |_| vec![]),
            (vec![], Some("error".to_owned()))
        );
    }

    #[test]
    fn file_door_is_green() {
        let dir = crate::nt_testutil::temp_dir("parity-file-door");
        std::fs::create_dir_all(&dir).expect("tmpdir");
        // op 由录制名确定（四例固定，写死不断言之外的映射表）。
        fn op_of(name: &str) -> &'static str {
            match name {
                "write_ok" | "write_escape" => "write",
                "read_ok" | "read_missing" => "read",
                _ => panic!("unknown recorded case {name}"),
            }
        }
        let raws = fixture_cases();
        let seeds: std::collections::HashMap<String, String> = raws
            .iter()
            .map(|(name, _, _, seed)| (name.clone(), seed.clone()))
            .collect();
        let cases: Vec<RecordedCase> = raws
            .into_iter()
            .map(|(name, path, recorded_body, _)| {
                let (output, error) = dsh_shape(&recorded_body);
                let input = format!("{}:{path}", op_of(&name)).into_bytes();
                let leaked: &'static str = Box::leak(name.into_boxed_str());
                RecordedCase { name: leaked, input, output, error_shape: error }
            })
            .collect();
        let door = Door { name: "file-ops-parity-v1", cases };
        let report = door.run(|input| {
            let input = String::from_utf8_lossy(input);
            let (op, path) = input.split_once(':').expect("op:path");
            // 种子只用于写布场；读 missing/escape 不需要种子（各用例取自 seeds 表兜底）。
            let seed = seeds.values().next().expect("seed").clone();
            replay_native(&dir, op, path, &seed)
        });
        assert!(Door::is_green(&report), "{report:?}");
    }
}
