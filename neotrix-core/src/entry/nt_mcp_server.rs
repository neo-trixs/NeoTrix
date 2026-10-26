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
//! 工具（7，冻结即契约；e2e 钉名字与计数）：
//! - `consciousness_status`：只读快照（phi/coherence/加权雾/MARS/治理/分支数）。
//! - `consciousness_tick`：驱动生长周期（真实副作用：生长并写回 KB；cycles
//!   默认 1、上限 10 —— 上限在 `consciousness_core::core` 内部，此处不重复）。
//! - `web_act`：CDP 真机操控（会话续存；navigate/click/type/text/shot/js/reset；
//!   多标签 newtab/switchtab/closetab（switchtab 下标放 text）；回执末尾附
//!   `[verify] console_errors/failed_requests`）。
//! - `web_fetch`：Http 匿名正文抓取（只允许 http/https，scheme 守卫在 lib 内）。
//! - `web_search`：统一网页搜索（DDG→Wikipedia；空查询工具级拒）。
//! - `game_generate`：把一句自然语言 brief 变成可玩游戏（规格 + 计划书 + 逻辑纯度报告）。
//! - `game_play`：无头推演一局（按动作序列走，返回逐步观测与终局）。
//!
//! 边界（诚实）：本层零业务逻辑——意识两工具复用 `entry/consciousness.rs` 的
//! `consciousness_view`（与 `neotrix consciousness status|tick --json` 同源）；
//! web 三工具复用 lib `l1_action::nt_io::nt_web_tools`（与 nt-crystal-serve
//! 同一实现），搜索用 `l2_perception::nt_world::nt_world_search` —— 均消除双面
//! 漂移；`tools/call` 不依赖 `initialize` 会话态（与 neobot 实现一致）。

use std::io::{BufRead, Write};

use serde_json::{json, Value};

/// MCP 协议版本：与 neobot 客户端/服务端同一常量（`2024-11-05`，单一来源）。
use neotrix_neobot::nt_qwen_mm::MCP_PROTOCOL_VERSION;

use neotrix::l1_action::nt_io::nt_web_tools::{
    web_act_blocking, web_fetch_text_blocking, WebActHost,
};

/// `neotrix mcp-server` 入口（main.rs 调度：`entry::run_mcp_server()`）。
pub fn run_mcp_server() {
    serve_stdio();
}

/// 游戏工具的描述 —— **从 `GameToolRegistry` 取**（执行侧那一份文本）。
///
/// 目录与执行两侧各写一遍描述就是两处文本 ⇒ 迟早漂移。描述既然能取，就不复制。
/// 取不到时返回显式占位（不留空串，避免「看起来有描述、其实是空」）。
fn game_tool_description(name: &str) -> String {
    use neotrix::l5_cognition::nt_mind::nt_game::GameToolRegistry;
    let registry = GameToolRegistry::new();
    registry
        .definitions()
        .into_iter()
        .find(|d| d.get("name").and_then(|v| v.as_str()) == Some(name))
        .and_then(|d| {
            d.get("description")
                .and_then(|v| v.as_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| format!("{name}（注册表里没有这个工具的描述）"))
}

/// 工具清单（意识两工具与 nt-core 代理声明对齐；web 三工具与 crystal serve 同源；
/// 冻结面变更需同步改 e2e）。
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
        json!({
            "name": "web_act",
            "description": "真机操控（headless Chrome CDP；会话续存——同进程 op 序列共享同一页面；navigate/click/type/text/shot/js/reset；多标签 newtab/switchtab/closetab（switchtab 下标放 text）；selector 为 CSS；js 脚本放 text）。回执末尾附 [verify] console_errors/failed_requests。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "目标 URL（navigate 必填；newtab 可选；其余 op 可省，留空复用当前页）"},
                    "action": {"type": "string", "description": "navigate|click|type|text|shot|js|reset|newtab|switchtab|closetab（缺省 text）"},
                    "selector": {"type": "string", "description": "CSS 选择器（click/type/text 用）"},
                    "text": {"type": "string", "description": "输入文本（type）、脚本（js）或 tab 下标（switchtab）"}
                }
            }
        }),
        json!({
            "name": "web_fetch",
            "description": "抓取网页正文（Http 后端，匿名请求，无 Chrome）。只允许 http/https。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "目标 URL（http/https）"}
                },
                "required": ["url"]
            }
        }),
        json!({
            "name": "web_search",
            "description": "网页搜索（统一后端 DDG→Wikipedia，免 key）。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "搜索词"},
                    "max_results": {"type": "number", "description": "返回条数（默认 5，上限 10）"}
                },
                "required": ["query"]
            }
        }),
        json!({
            "name": "game_generate",
            "description": game_tool_description("game_generate"),
            "inputSchema": {
                "type": "object",
                "properties": {
                    "brief": {"type": "string", "description": "游戏需求原文（如「做一个 4x4 的 2048 合并游戏」）"},
                    "seed": {"type": "number", "description": "随机种子（默认 42；同种子必得同局）"},
                    "evolve": {"type": "number", "description": "在冻结评测集上单参数进化 N 轮（缺省 0 = 不跑，上限 20；只有严格更高分才接受）"},
                    "export": {"type": "string", "description": "设为 web 时回执附带自包含可玩 HTML（runtime=web 时默认只回 bytes/sha256）"}
                },
                "required": ["brief"]
            }
        }),
        json!({
            "name": "game_play",
            "description": game_tool_description("game_play"),
            "inputSchema": {
                "type": "object",
                "properties": {
                    "brief": {"type": "string", "description": "游戏需求原文（与 spec 二选一）"},
                    "spec": {"type": "object", "description": "GameSpec（与 brief 二选一；game_generate 的产物）"},
                    "seed": {"type": "number", "description": "随机种子（默认 42）"},
                    "actions": {
                        "type": "array",
                        "description": "动作序列，每项 {kind, params}",
                        "items": {"type": "object"}
                    }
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
/// （`cycles` 非正整数 ⇒ 1）。意识两工具响应来自 `consciousness_view`（只读/
/// 生长，无工具级失败态 ⇒ isError 恒 false）；web 三工具按 neobot 口径——
/// **工具级失败 = isError:true 的正常帧**，协议级缺陷（未知工具）才 -32602。
fn tools_call_result(params: Option<&Value>) -> Result<Value, (i64, String)> {
    let params = params.cloned().unwrap_or(Value::Null);
    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    match name {
        "web_act" | "web_fetch" | "web_search" => Ok(tool_frame(tool_dispatch(name, &args))),
        "game_generate" | "game_play" => Ok(tool_frame(game_dispatch(name, &args))),
        "consciousness_status" => Ok(tool_frame(Ok(
            super::consciousness::consciousness_view("status", 1).response.to_string(),
        ))),
        "consciousness_tick" => {
            let cycles = args
                .get("cycles")
                .and_then(|v| v.as_u64())
                .unwrap_or(1)
                .max(1) as usize;
            Ok(tool_frame(Ok(
                super::consciousness::consciousness_view("tick", cycles).response.to_string(),
            )))
        }
        other => Err((-32602, format!("unknown tool: {other}"))),
    }
}

/// web 三工具的确定性派发（缺参走显式拒；web_act 宿主进程级单例 ⇒ 跨调用
/// 会话续存，与 crystal serve 的单例语义一致）。
fn tool_dispatch(name: &str, args: &Value) -> Result<String, String> {
    let get = |k: &str| {
        args.get(k)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_owned()
    };
    match name {
        "web_act" => {
            static WEB_ACT_HOST: std::sync::OnceLock<WebActHost> = std::sync::OnceLock::new();
            let host = WEB_ACT_HOST.get_or_init(WebActHost::default);
            web_act_blocking(
                host,
                &get("url"),
                &get("action"),
                &get("selector"),
                &get("text"),
            )
        }
        "web_fetch" => web_fetch_text_blocking(&get("url")),
        "web_search" => {
            let query = get("query");
            if query.is_empty() {
                return Err("web_search needs query".to_owned());
            }
            let count = args
                .get("max_results")
                .and_then(|v| v.as_u64())
                .unwrap_or(5)
                .clamp(1, 10) as usize;
            neotrix::l2_perception::nt_world::nt_world_search::WebSearchTool::new()
                .search(&query, count)
        }
        other => Err(format!("unknown tool: {other}")),
    }
}

/// 游戏两工具的确定性派发。
///
/// 走 `nt_game` 的 `GameToolRegistry`（**执行**侧单一真源：工具名、实现、参数语义
/// 只有一份）⇒ 进程内调用方与发布面执行的是同一段代码。
/// 诚实边界：`tools/list` 的**目录与 schema** 仍在本文件的 `tool_catalog()` 里手写
/// （注册表那边只出 name/description）⇒ 目录与执行两侧仍是两处文本，
/// 漂移风险靠 `config/mcp-tools-snapshot.json` 冻结面 + e2e 名单比对来兜，
/// **不是**「结构上不可能漂移」。
fn game_dispatch(name: &str, args: &Value) -> Result<String, String> {
    use neotrix::l5_cognition::nt_mind::nt_game::GameToolRegistry;
    let registry = GameToolRegistry::new();
    let value = registry.execute(name, args.clone())?;
    serde_json::to_string(&value).map_err(|e| e.to_string())
}

/// 工具结果 → MCP 帧（工具级失败仍是正常 result 帧，isError 标记；对齐 neobot
/// `nt_trade_mcp` 口径）。
fn tool_frame(result: Result<String, String>) -> Value {
    match result {
        Ok(text) => json!({
            "content": [{"type": "text", "text": text}],
            "isError": false,
        }),
        Err(e) => json!({
            "content": [{"type": "text", "text": e}],
            "isError": true,
        }),
    }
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
            if frame.get("method").and_then(|m| m.as_str()) == Some("tools/call") {
                record_web_observation(&frame, &response);
            }
            if writeln!(out, "{response}").is_err() || out.flush().is_err() {
                break;
            }
        }
    }
    if skipped > 0 {
        eprintln!("mcp-server: 跳过非 JSON 行 {skipped} 条");
    }
}

/// 对话期观测入账：成功的 `tools/call` → KB `Source` 节点（自循环土壤，见
/// `l4_emotion::nt_memory::nt_web_observations`）。失败只记 stderr，不影响回包。
///
/// 放在传输边界（`serve_stdio`）而非 `tool_dispatch`：派发保持纯函数 ⇒ 单测
/// 零 KB 副作用（`web_act_reset` 等成功路径的既有测试不再触碰真库）。
fn record_web_observation(request: &Value, response: &Value) {
    let Some((kind, subject, url, text)) = observation_of(request, response) else {
        return;
    };
    if let Err(e) = neotrix::l4_emotion::nt_memory::nt_web_observations::ingest(
        &kind,
        &subject,
        url.as_deref(),
        &text,
    ) {
        eprintln!("[mcp] web observation ingest skipped ({kind} {subject}): {e}");
    }
}

/// 解析一帧 `tools/call` 的成功回包为待入账观测（纯函数；不可入账 → `None`）。
///
/// 返回 `(kind, subject, url, text)`；`isError: true` 的工具级失败不入账
/// （失败信息不是知识），意识两工具也不入账（它们已自带 KB 持久化）。
fn observation_of(
    request: &Value,
    response: &Value,
) -> Option<(String, String, Option<String>, String)> {
    let params = request.get("params")?;
    let name = params.get("name").and_then(|v| v.as_str())?;
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let result = response.get("result")?;
    if result
        .get("isError")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return None;
    }
    let text = result
        .get("content")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|c| c.get("text"))
        .and_then(|t| t.as_str())?;
    let field = |k: &str| {
        args.get(k)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_owned()
    };
    let (kind, subject, url) = match name {
        "web_search" => ("search", field("query"), None),
        "web_fetch" => {
            let u = field("url");
            ("fetch", u.clone(), Some(u))
        }
        "web_act" => {
            let u = field("url");
            let action = field("action");
            ("act", format!("{action}:{u}"), Some(u))
        }
        _ => return None,
    };
    if subject.is_empty() {
        return None;
    }
    let url = url.filter(|u| !u.is_empty());
    Some((kind.to_owned(), subject, url, text.to_owned()))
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
    fn tools_list_has_seven_published_tools() {
        let resp = handle_frame(&frame(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#))
            .expect("tools/list must answer");
        let tools = resp["result"]["tools"].as_array().expect("tools array");
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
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
        for t in tools {
            assert_eq!(t["inputSchema"]["type"], "object");
        }
    }

    /// 发布面契约（xerj 吸收 · 2026-10-19 接线）：tools/list 归一化后必须与仓内快照一致
    /// ——「发布的清单不能与服务中的清单漂移」。快照只由
    /// `bash plugins/scripts/check-mcp-schema.sh --dump` 从 live 生成（永不手写）；
    /// 真二进制 wire 层由同门的 CI 步 + 取样器 `nt_mcp_live_frames.sh` 另测。
    #[test]
    fn tools_list_matches_committed_snapshot() {
        let resp = handle_frame(&frame(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#))
            .expect("tools/list must answer");
        let live = normalize_tools(&resp["result"]["tools"]);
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

    /// 归一化 = 保留**官方 Tool 契约字段** + 按 name 排序（与
    /// plugins/scripts/ops/nt_mcp_schema_gate.py::normalize 同语义，快照生成器）：
    /// name / description / input_schema（inputSchema 别名归一）+
    /// title / output_schema（outputSchema 别名归一）/ annotations / _meta。
    /// 2026-10-20 双侧口径对齐：原只留 3 字段，与 Python 门不一
    /// （server 发布新字段时「Python 门红而本测试绿」的风险面，§21.16-2）。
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
                // 官方 Tool 契约扩展字段（与 Python 门同集）：
                // output_schema 双别名归一 + null 跳过（对齐 Python `is not None`）；
                // title / annotations / _meta 存在即收（缺失不写，保持两侧对称）。
                if let Some(v) = t.get("output_schema").or_else(|| t.get("outputSchema")) {
                    if !v.is_null() {
                        m.insert("output_schema".into(), v.clone());
                    }
                }
                for key in ["title", "annotations", "_meta"] {
                    if let Some(v) = t.get(key) {
                        m.insert(key.into(), v.clone());
                    }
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

    /// 归一化扩口回归（2026-10-20 双侧对齐）：官方扩展字段保真 + 别名归一 + 缺省不写。
    #[test]
    fn normalize_tools_keeps_official_extended_fields() {
        let tools = json!([
            {
                "name": "b_web",
                "description": "d",
                "inputSchema": { "type": "object" },
                "title": "B 工具",
                "outputSchema": { "type": "object" },
                "annotations": { "readOnlyHint": true },
                "_meta": { "ui": { "resourceUri": "ui://b" } }
            },
            {
                "name": "a_web",
                "description": "d",
                "input_schema": { "type": "string" },
                "output_schema": { "type": "number" }
            },
            { "name": "c_web", "description": "d" }
        ]);
        let out = normalize_tools(&tools);
        let arr = out.as_array().expect("归一化输出是数组");
        let names: Vec<&str> = arr.iter().filter_map(|t| t["name"].as_str()).collect();
        assert_eq!(names, vec!["a_web", "b_web", "c_web"], "按 name 排序");
        // 别名双形态均归一（a_web 用 snake、b_web 用 camel）
        assert_eq!(arr[0]["input_schema"]["type"], "string");
        assert_eq!(arr[0]["output_schema"]["type"], "number");
        assert_eq!(arr[1]["input_schema"]["type"], "object");
        assert_eq!(arr[1]["output_schema"]["type"], "object");
        // 扩展字段保真
        assert_eq!(arr[1]["title"], "B 工具");
        assert_eq!(arr[1]["annotations"]["readOnlyHint"], true);
        assert_eq!(arr[1]["_meta"]["ui"]["resourceUri"], "ui://b");
        // 缺省不写（两侧对称）
        for key in ["title", "output_schema", "annotations", "_meta"] {
            assert!(arr[2].get(key).is_none(), "{key} 不应出现于缺省条目");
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

    #[test]
    fn web_act_reset_is_tool_level_ok() {
        let resp = handle_frame(&frame(
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"web_act","arguments":{"action":"reset"}}}"#,
        ))
        .expect("web_act reset must answer");
        assert_eq!(resp["result"]["isError"], false);
        let text = resp["result"]["content"][0]["text"].as_str().expect("文本");
        assert!(text.contains("reset: engine+session dropped"), "text={text}");
    }

    #[test]
    fn web_fetch_bad_scheme_is_tool_level_error() {
        let resp = handle_frame(&frame(
            r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"web_fetch","arguments":{"url":"ftp://example.com/x"}}}"#,
        ))
        .expect("web_fetch must answer");
        assert_eq!(resp["result"]["isError"], true);
        let text = resp["result"]["content"][0]["text"].as_str().expect("文本");
        assert!(text.contains("refused (scheme)"), "text={text}");
    }

    #[test]
    fn web_search_empty_query_is_tool_level_error() {
        let resp = handle_frame(&frame(
            r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"web_search","arguments":{"query":"  "}}}"#,
        ))
        .expect("web_search must answer");
        assert_eq!(resp["result"]["isError"], true);
        let text = resp["result"]["content"][0]["text"].as_str().expect("文本");
        assert!(text.contains("needs query"), "text={text}");
    }

    // ── 观测入账解析（纯函数；不触真库）──

    fn ok_response(id: u64, text: &str) -> Value {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {"content": [{"type": "text", "text": text}], "isError": false}
        })
    }

    #[test]
    fn observation_of_maps_web_search() {
        let req = frame(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"web_search","arguments":{"query":"rust iit"}}}"#,
        );
        let (kind, subject, url, text) =
            observation_of(&req, &ok_response(3, "hit")).expect("应入账");
        assert_eq!(kind, "search");
        assert_eq!(subject, "rust iit");
        assert_eq!(url, None);
        assert_eq!(text, "hit");
    }

    #[test]
    fn observation_of_maps_web_fetch_url() {
        let req = frame(
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"web_fetch","arguments":{"url":"https://example.com"}}}"#,
        );
        let (kind, subject, url, _) =
            observation_of(&req, &ok_response(4, "body")).expect("应入账");
        assert_eq!(kind, "fetch");
        assert_eq!(subject, "https://example.com");
        assert_eq!(url.as_deref(), Some("https://example.com"));
    }

    #[test]
    fn observation_of_skips_error_frame() {
        let req = frame(
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"web_fetch","arguments":{"url":"ftp://x"}}}"#,
        );
        let resp = json!({
            "jsonrpc": "2.0",
            "id": 5,
            "result": {"content": [{"type": "text", "text": "refused"}], "isError": true}
        });
        assert!(observation_of(&req, &resp).is_none(), "失败不是知识");
    }

    #[test]
    fn observation_of_skips_consciousness_and_empty_subject() {
        let status = frame(
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"consciousness_status","arguments":{}}}"#,
        );
        assert!(observation_of(&status, &ok_response(6, "{}")).is_none());

        let empty = frame(
            r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"web_search","arguments":{"query":"  "}}}"#,
        );
        assert!(observation_of(&empty, &ok_response(7, "hit")).is_none());
    }
}
