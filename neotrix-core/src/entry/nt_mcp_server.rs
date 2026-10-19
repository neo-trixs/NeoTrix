//! `nt_mcp_server` —— `neotrix mcp-server` 的 stdio MCP 真宿主（「桩狙击」批）。
//!
//! 背景：`main.rs` 的 `mcp-server` 子命令自挂起即纯桩（`entry/consciousness.rs`
//! 曾只有 `eprintln!("MCP server not yet implemented")`）；而 nt-core 代理
//! （`~/.config/opencode/agent/nt-core.md`）声明的 MCP 工具 `consciousness_status`
//! / `consciousness_tick` 因此悬空（无任何宿主提供）。本模块把该命令补成真服务器。
//!
//! 协议：NDJSON JSON-RPC 2.0 —— 语义逐帧对齐 `neotrix-neobot::nt_trade_mcp`
//! （批 VI 已 12 工具三态 e2e：`initialize` → `notifications/initialized` →
//! `tools/list` | `tools/call`；未知方法 -32601、未知工具 -32602、工具级失败
//! `isError: true`）。stdout 只出协议帧，诊断走 stderr；EOF 即正常收场。
//!
//! 工具（2，冻结即契约；e2e 钉名字与计数）：
//! - `consciousness_status`：只读快照（phi/coherence/加权雾/MARS/治理/分支数）。
//! - `consciousness_tick`：驱动生长周期（真实副作用：生长并写回 KB；cycles
//!   默认 1、上限 10 —— 上限在 `consciousness_core::core` 内部，此处不重复）。
//!
//! 边界（诚实）：本层零业务逻辑——两工具直接复用 `entry/consciousness.rs` 的
//! `consciousness_view`（与 `neotrix consciousness status|tick --json` 同源，
//! 消除双面漂移）；`tools/call` 不依赖 `initialize` 会话态（与 neobot 实现一致）。

use std::io::{BufRead, Write};

use serde_json::{json, Value};

/// MCP 协议版本：与 neobot 客户端/服务端同一常量（`2024-11-05`，单一来源）。
use neotrix_neobot::nt_qwen_mm::MCP_PROTOCOL_VERSION;

/// `neotrix mcp-server` 入口（main.rs 调度：`entry::run_mcp_server()`）。
pub fn run_mcp_server() {
    serve_stdio();
}

/// 工具清单（与 nt-core 代理声明的两工具一一对应；冻结面变更需同步改 e2e）。
fn tool_catalog() -> Vec<Value> {
    vec![
        json!({
            "name": "consciousness_status",
            "description": "读取 NeoTrix 意识核心快照（phi/coherence/加权雾/MARS 双系统/治理合规/分支健康计数）。只读无副作用；返回 JSON 文本。",
            "inputSchema": {"type": "object", "properties": {}}
        }),
        json!({
            "name": "consciousness_tick",
            "description": "驱动意识核心生长周期（真实副作用：生长并写回 KB 快照；建议每次 ≤3 周期）。返回生长报告 JSON 文本。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "cycles": {"type": "number", "description": "生长周期数（默认 1；内核上限 10）"}
                }
            }
        }),
    ]
}

/// 处理一帧；返回要写回的响应帧（通知/无 id 帧返回 `None`）。
fn handle_frame(frame: &Value) -> Option<Value> {
    let id = match frame.get("id") {
        Some(v) if !v.is_null() => v.clone(),
        _ => return None, // 通知帧（如 notifications/initialized）：不回帧。
    };
    let method = frame.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let outcome: Result<Value, (i64, String)> = match method {
        "initialize" => Ok(json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "neotrix-core", "version": env!("CARGO_PKG_VERSION")},
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tool_catalog()})),
        "tools/call" => tools_call_result(frame.get("params")),
        other => Err((-32601, format!("method not found: {other}"))),
    };
    Some(match outcome {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err((code, message)) => {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
        }
    })
}

/// `tools/call`：未知工具 -32602（协议级缺陷）；参数类型不符走宽松默认
/// （`cycles` 非正整数 ⇒ 1）。两工具响应直接来自 `consciousness_view`
/// （只读 / 生长），当前无工具级失败态 ⇒ `isError` 恒 false（诚实标注；
/// 若未来引入失败态，按 neobot 口径给 `isError: true` 内容）。
fn tools_call_result(params: Option<&Value>) -> Result<Value, (i64, String)> {
    let params = params.cloned().unwrap_or(Value::Null);
    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    let view = match name {
        "consciousness_status" => super::consciousness::consciousness_view("status", 1),
        "consciousness_tick" => {
            let cycles = args
                .get("cycles")
                .and_then(|v| v.as_u64())
                .unwrap_or(1)
                .max(1) as usize;
            super::consciousness::consciousness_view("tick", cycles)
        }
        other => return Err((-32602, format!("unknown tool: {other}"))),
    };
    Ok(json!({
        "content": [{"type": "text", "text": view.response.to_string()}],
        "isError": false,
    }))
}

/// 主循环：stdin 逐行读 NDJSON，一帧进一帧出；EOF 即正常收场
/// （客户端收完回包后关 stdin，即本进程退出信号）。
fn serve_stdio() {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut skipped = 0u64;
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        let frame: Value = match serde_json::from_str(&line) {
            Ok(frame) => frame,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        if let Some(response) = handle_frame(&frame) {
            if writeln!(out, "{response}").is_err() || out.flush().is_err() {
                break;
            }
        }
    }
    if skipped > 0 {
        eprintln!("mcp-server: 跳过非 JSON 行 {skipped} 条");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(json_line: &str) -> Value {
        serde_json::from_str(json_line).expect("frame must be valid JSON")
    }

    /// 协议面纯帧测试（不触发 consciousness 执行 ⇒ 零 KB 副作用；
    /// status/tick 的真执行在 tests/nt_mcp_server_e2e.rs，以 HOME 隔离跑真二进制）。

    #[test]
    fn initialize_returns_protocol_and_tools_capability() {
        let resp = handle_frame(&frame(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        ))
        .expect("initialize must answer");
        assert_eq!(resp["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
        assert_eq!(resp["result"]["capabilities"]["tools"], json!({}));
        assert_eq!(resp["result"]["serverInfo"]["name"], "neotrix-core");
    }

    #[test]
    fn tools_list_has_two_frozen_tools() {
        let resp = handle_frame(&frame(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#))
            .expect("tools/list must answer");
        let tools = resp["result"]["tools"].as_array().expect("tools array");
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        assert_eq!(names, vec!["consciousness_status", "consciousness_tick"]);
        for t in tools {
            assert_eq!(t["inputSchema"]["type"], "object");
        }
    }

    #[test]
    fn notification_gets_no_response() {
        assert!(handle_frame(&frame(
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
        ))
        .is_none());
    }

    #[test]
    fn ping_answers_empty_object() {
        let resp = handle_frame(&frame(r#"{"jsonrpc":"2.0","id":5,"method":"ping"}"#))
            .expect("ping must answer");
        assert_eq!(resp["result"], json!({}));
    }

    #[test]
    fn unknown_method_is_32601() {
        let resp = handle_frame(&frame(
            r#"{"jsonrpc":"2.0","id":3,"method":"resources/list"}"#,
        ))
        .expect("unknown method must still answer");
        assert_eq!(resp["error"]["code"], -32601);
    }

    #[test]
    fn unknown_tool_is_32602() {
        let resp = handle_frame(&frame(
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nope","arguments":{}}}"#,
        ))
        .expect("unknown tool must still answer");
        assert_eq!(resp["error"]["code"], -32602);
    }
}
