#![forbid(unsafe_code)]
//! `neotrix mcp-server` 真二进制 stdio 端到端（NDJSON JSON-RPC 2.0）。
//!
//! 覆盖（「桩狙击」批 + 批 XII P2）：initialize / tools/list（5 工具=冻结契约）/
//! consciousness_status（只读，真执行）/ consciousness_tick（真副作用，真执行）/
//! web_act reset（工具级真执行，无 Chrome）/ web_fetch 坏 scheme（isError 帧）/
//! web_search 空查询（isError 帧）/ 未知方法 -32601 / 未知工具 -32602；
//! 通知帧零回帧；EOF 收场 rc=0。
//!
//! 隔离（诚实）：consciousness KB 根建在 `$HOME` 下（`kb_persistence`），故子
//! 进程 `HOME` 指向临时目录 —— 不触碰真实用户状态；断言后即删。
//!
//! 判据来源：`src/entry/nt_mcp_server.rs`（协议语义帧级对齐 neobot
//! `nt_trade_mcp`）；`src/entry/consciousness.rs::consciousness_view`（响应
//! 构造同源 —— 与 `neotrix consciousness status|tick --json` 同一 JSON）。

use assert_cmd::Command;
use serde_json::{json, Value};

/// 起真二进制灌帧 → 关 stdin（EOF）→ 全量收帧；断言 rc=0 收场。
fn run_server(frames: &[Value]) -> Vec<Value> {
    let home = std::env::temp_dir().join(format!("nt_mcp_e2e_home_{}", std::process::id()));
    std::fs::create_dir_all(&home).expect("临时 HOME 创建");
    let payload: String = frames.iter().map(|f| format!("{f}\n")).collect();
    let assert = Command::cargo_bin("neotrix")
        .expect("cargo_bin(neotrix)")
        .arg("mcp-server")
        .env("HOME", &home)
        .write_stdin(payload)
        .assert()
        .success(); // EOF 即正常收场 ⇒ rc=0。
    let stdout =
        String::from_utf8(assert.get_output().stdout.clone()).expect("stdout 必须 UTF-8");
    let _ = std::fs::remove_dir_all(&home);
    stdout
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str::<Value>(l).expect("stdout 仅协议帧（JSON）"))
        .collect()
}

fn find<'a>(responses: &'a [Value], id: i64) -> &'a Value {
    responses
        .iter()
        .find(|r| r["id"] == json!(id))
        .expect("回帧必须含该 id")
}

#[test]
fn mcp_server_full_handshake_and_calls() {
    let frames = vec![
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
               "params": {"name": "consciousness_status", "arguments": {}}}),
        json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call",
               "params": {"name": "consciousness_tick", "arguments": {"cycles": 1}}}),
        json!({"jsonrpc": "2.0", "id": 5, "method": "resources/list"}),
        json!({"jsonrpc": "2.0", "id": 6, "method": "tools/call",
               "params": {"name": "no_such_tool", "arguments": {}}}),
        json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call",
               "params": {"name": "web_act", "arguments": {"action": "reset"}}}),
        json!({"jsonrpc": "2.0", "id": 8, "method": "tools/call",
               "params": {"name": "web_fetch", "arguments": {"url": "ftp://example.com/x"}}}),
        json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call",
               "params": {"name": "web_search", "arguments": {"query": ""}}}),
    ];
    let responses = run_server(&frames);
    // 10 帧中通知帧（无 id）不回帧 ⇒ 恰 9 帧。
    assert_eq!(responses.len(), 9, "回帧计数：{responses:?}");

    let init = find(&responses, 1);
    assert_eq!(init["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(init["result"]["serverInfo"]["name"], "neotrix-core");
    assert_eq!(init["result"]["capabilities"]["tools"], json!({}));

    let tools = find(&responses, 2);
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .expect("tools 数组")
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "consciousness_status",
            "consciousness_tick",
            "web_act",
            "web_fetch",
            "web_search"
        ]
    );

    let status = find(&responses, 3);
    assert_eq!(status["result"]["isError"], false);
    let text = status["result"]["content"][0]["text"]
        .as_str()
        .expect("status 文本");
    let snapshot: Value = serde_json::from_str(text).expect("status 文本须为 JSON");
    assert_eq!(snapshot["op"], "status");
    assert!(snapshot["phi"].is_number(), "phi 缺失：{snapshot}");
    assert!(
        snapshot["weighted_fog_sum"].is_number(),
        "weighted_fog_sum 缺失：{snapshot}"
    );

    let tick = find(&responses, 4);
    assert_eq!(tick["result"]["isError"], false);
    let text = tick["result"]["content"][0]["text"]
        .as_str()
        .expect("tick 文本");
    let report: Value = serde_json::from_str(text).expect("tick 文本须为 JSON");
    assert_eq!(report["op"], "tick");
    assert_eq!(report["cycles_run"], 1);

    assert_eq!(find(&responses, 5)["error"]["code"], -32601);
    assert_eq!(find(&responses, 6)["error"]["code"], -32602);

    // P2 三工具：走工具级 isError 语义（真执行 reset / 两个确定性拒）
    let wa = find(&responses, 7);
    assert_eq!(wa["result"]["isError"], false);
    let text = wa["result"]["content"][0]["text"].as_str().expect("web_act 文本");
    assert!(text.contains("reset: engine+session dropped"), "text={text}");

    let wf = find(&responses, 8);
    assert_eq!(wf["result"]["isError"], true);
    let text = wf["result"]["content"][0]["text"].as_str().expect("web_fetch 文本");
    assert!(text.contains("refused (scheme)"), "text={text}");

    let ws = find(&responses, 9);
    assert_eq!(ws["result"]["isError"], true);
    let text = ws["result"]["content"][0]["text"].as_str().expect("web_search 文本");
    assert!(text.contains("needs query"), "text={text}");
}
