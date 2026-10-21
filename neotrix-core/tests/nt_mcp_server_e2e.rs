#![forbid(unsafe_code)]
//! `neotrix mcp-server` 真二进制 stdio 端到端（NDJSON JSON-RPC 2.0）。
//!
//! 覆盖（「桩狙击」批 + 批 XII P2 + 2026-10-19 快照接线 + 2026-10-20 观测入账）：
//! initialize / tools/list（7 工具=冻结契约，且与仓内快照
//! `config/mcp-tools-snapshot.json` 逐字段比对）/ consciousness_status（只读，
//! 真执行）/ consciousness_tick（真副作用，真执行）/ web_act reset（工具级真执行，
//! 无 Chrome）/ web_fetch 坏 scheme（isError 帧）/ web_search 空查询（isError 帧）
//! / 未知方法 -32601 / 未知工具 -32602；通知帧零回帧；EOF 收场 rc=0；
//! **web_act 成功 → KB `nt_mcp_web` 观测节点**（对话能力→自我循环全链条）。
//!
//! 隔离（诚实）：consciousness KB 根建在 `$HOME` 下（`kb_persistence`），故子
//! 进程 `HOME` 指向临时目录、并 `env_remove("NEOTRIX_HOME")` —— 不触碰真实
//! 用户状态；断言后即删。
//!
//! 判据来源：`src/entry/nt_mcp_server.rs`（协议语义帧级对齐 neobot
//! `nt_trade_mcp`）；`src/entry/consciousness.rs::consciousness_view`（响应
//! 构造同源 —— 与 `neotrix consciousness status|tick --json` 同一 JSON）。

use assert_cmd::Command;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};

/// 每次 `run_server` 独占临时 HOME 的序号（2026-10-19：本文件新增第二个测试后，
/// 并发测试共享「pid 命名」的同一 HOME 会互相删目录 ⇒ 按序唯一化消竞态）。
static E2E_HOME_SEQ: AtomicUsize = AtomicUsize::new(0);

/// 独占临时 HOME（按序唯一化；调用方负责删除）。
fn temp_home() -> std::path::PathBuf {
    let home = std::env::temp_dir().join(format!(
        "nt_mcp_e2e_home_{}_{}",
        std::process::id(),
        E2E_HOME_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&home).expect("临时 HOME 创建");
    home
}

/// 起真二进制灌帧 → 关 stdin（EOF）→ 全量收帧；断言 rc=0 收场。
fn run_server(frames: &[Value]) -> Vec<Value> {
    let home = temp_home();
    let responses = run_server_in(&home, frames);
    let _ = std::fs::remove_dir_all(&home);
    responses
}

/// 同 [`run_server`]，但 HOME 由调用方持有（要在子进程退出后查同一 KB）。
fn run_server_in(home: &std::path::Path, frames: &[Value]) -> Vec<Value> {
    let payload: String = frames.iter().map(|f| format!("{f}\n")).collect();
    let assert = Command::cargo_bin("neotrix")
        .expect("cargo_bin(neotrix)")
        .arg("mcp-server")
        .env("HOME", home)
        // profile 隔离优先于 HOME（`KnowledgeBase::open(None)`）；不剔除会让
        // 子进程写到父进程的 NEOTRIX_HOME，污染真库。
        .env_remove("NEOTRIX_HOME")
        .write_stdin(payload)
        .assert()
        .success(); // EOF 即正常收场 ⇒ rc=0。
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).expect("stdout 必须 UTF-8");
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
            "web_search",
            "game_generate",
            "game_play"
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

/// 全链条（handoff §11）：stdio 帧 → `web_act` 成功 → `serve_stdio` 观测入账
/// → 真 KB 落点。落点节点即下一 tick 的 `soil.kb_node_count` 来源 ⇒ 对话期
/// web 研究从此对自我循环可见。
///
/// 选 `web_act reset` 而非 `web_fetch`：前者无网络、无 Chrome、确定性成功，
/// 测试不引入外网抖动。
#[test]
fn web_act_success_lands_observation_in_kb() {
    let home = temp_home();
    let responses = run_server_in(
        &home,
        &[json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                 "params": {"name": "web_act", "arguments": {"action": "reset"}}})],
    );
    assert_eq!(find(&responses, 1)["result"]["isError"], false);

    let kb_path = home.join(".neotrix").join("knowledge.db");
    assert!(kb_path.exists(), "子进程未建 KB：{}", kb_path.display());
    let kb = neotrix::l4_emotion::nt_memory::nt_memory_kb::KnowledgeBase::open(Some(kb_path))
        .expect("打开子进程 KB");
    let stats = kb.stats().expect("stats");
    assert!(
        stats
            .by_domain
            .iter()
            .any(|(d, n)| d == "nt_mcp_web" && *n >= 1),
        "观测未入账（domain=nt_mcp_web）：{:?}",
        stats.by_domain
    );

    drop(kb); // 先释放 flock 再删目录
    let _ = std::fs::remove_dir_all(&home);
}

/// 发布面契约（xerj 吸收 · 2026-10-19 接线）：tools/list 归一化后必须与仓内快照
/// 逐字段一致 ——「发布的清单不能与服务中的清单漂移」。快照只由
/// `bash plugins/scripts/check-mcp-schema.sh --dump` 从 live 生成（永不手写）；
/// 本测试跑在 T2 集成档（真 stdio 握手，3 OS），同契约另有 bin 侧单测
/// （`nt_mcp_server.rs::tools_list_matches_committed_snapshot`，本地快环）。
#[test]
fn tools_list_matches_committed_snapshot() {
    let frames = vec![
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
    ];
    let responses = run_server(&frames);
    let live = normalize_tools(&find(&responses, 2)["result"]["tools"]);
    assert!(
        !live.as_array().map(Vec::is_empty).unwrap_or(true),
        "tools/list 不得为空（防快照两侧同空的自证循环）"
    );

    let snap_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("config")
        .join("mcp-tools-snapshot.json");
    let raw = std::fs::read_to_string(&snap_path).unwrap_or_else(|e| {
        panic!(
            "快照缺失 {}：{e}（用 bash plugins/scripts/check-mcp-schema.sh --dump 生成）",
            snap_path.display()
        )
    });
    let snap_raw: Value = serde_json::from_str(&raw).expect("快照必须是 JSON");
    let snap = normalize_tools(&snap_raw["tools"]);

    assert_eq!(
        live, snap,
        "tools/list 与仓内快照漂移：改工具面必须 --dump 重新生成 config/mcp-tools-snapshot.json 并随提交"
    );
}

/// 归一化 = 只留 name/description/input_schema（inputSchema 归一）+ 按 name 排序；
/// 与 `plugins/scripts/ops/nt_mcp_schema_gate.py::normalize` 同语义（快照生成器）。
fn normalize_tools(tools: &Value) -> Value {
    let arr = tools.as_array().expect("tools 必须是数组");
    let mut out: Vec<Value> = arr
        .iter()
        .map(|t| {
            let mut m = serde_json::Map::new();
            m.insert("name".into(), t["name"].clone());
            m.insert(
                "description".into(),
                t.get("description")
                    .cloned()
                    .unwrap_or_else(|| Value::String(String::new())),
            );
            if let Some(s) = t.get("input_schema").or_else(|| t.get("inputSchema")) {
                m.insert("input_schema".into(), s.clone());
            }
            Value::Object(m)
        })
        .collect();
    out.sort_by(|a, b| {
        a["name"]
            .as_str()
            .unwrap_or_default()
            .cmp(b["name"].as_str().unwrap_or_default())
    });
    Value::Array(out)
}
