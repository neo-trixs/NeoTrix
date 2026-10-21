//! `nt_trade_mcp` —— 贸易域 MCP stdio 服务器（批 VI：默认采购配置的真实宿主）。
//!
//! 背景：`nt_mcp_bridge::default_procurement_mcp_servers`（P1-4）把三条
//! `neobot trade … --stdio` 写进回退默认配置，但 `bin/neobot.rs` 一直没有
//! `trade` 子命令 ⇒ 默认配置**结构性不可拉起**（2026-10-19 e2e 实测：
//! `error: unrecognized subcommand 'trade'`）。本模块把该命令补成真服务器。
//!
//! 协议：NDJSON JSON-RPC 2.0（与 `nt_qwen_mm::McpStdioSession` 客户端逐帧
//! 对齐的 MCP 基础协议：`initialize` → `notifications/initialized` →
//! `tools/list` | `tools/call`）。stdout 只出协议帧，诊断走 stderr。
//!
//! 边界（诚实）：
//! - 工具**只透传**：`tools/call` 构造 `ToolCall`（`ToolName::TradeCall`）后
//!   走 `nt_trade_call::execute_trade_call`（同一 `nt_trade_routes` allowlist
//!   + 超时 + 错误映射；本层不二次确认、不重试）。
//! - 后端缺失/不可达 ⇒ 工具结果 `isError: true` + 诊断文本（不装成功）；
//!   未知工具 -32602（协议级缺陷）、未知方法 -32601（两者与工具级失败分家）。
//! - 每帧同步处理：`McpStdioSession` 写帧后阻塞等 `id=2` 回包，同步
//!   一进一出不会死锁；HTTP 超时上限由 `nt_trade_call::TRADE_TIMEOUT` 兜住。

#![forbid(unsafe_code)]

use std::io::{BufRead, Write};

use serde_json::{json, Value};

use crate::nt_qwen_mm::MCP_PROTOCOL_VERSION;
use crate::nt_trade_call::execute_trade_call;
use crate::nt_types::{ToolCall, ToolName};
use crate::NeobotConfig;

/// 三个域（与 `default_procurement_mcp_servers` 的三条命令一一对应）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeMcpDomain {
    /// `neobot trade purchase-requests --stdio`
    PurchaseRequests,
    /// `neobot trade inquiries --stdio`
    Inquiries,
    /// `neobot trade inventory replenishment --stdio`
    InventoryReplenishment,
    /// 贸易**产品**域（独立仓 `nt-trade`）：统一待办队列 + 客户表。
    ///
    /// 与前三个域**不同后端**：前三个打仓内 `nt_io_web` 的 `/v1/trade/*`，
    /// 本域打**产品**自己的 API（`TRADE_API_URL` + `TRADE_API_TOKEN`）⇒
    /// 事实源在产品侧（ADR-TRADE-PRODUCT-CROSS-PROCESS-2026-10-21）。
    Product,
}

impl TradeMcpDomain {
    /// MCP `serverInfo.name`（外部 Agent 配置里按名对账）。
    pub fn server_name(self) -> &'static str {
        match self {
            TradeMcpDomain::PurchaseRequests => "neotrix-trade-purchase-requests",
            TradeMcpDomain::Inquiries => "neotrix-trade-inquiries",
            TradeMcpDomain::InventoryReplenishment => "neotrix-trade-inventory-replenishment",
            TradeMcpDomain::Product => "neotrix-trade-product",
        }
    }
}

/// 单工具定义（`tools/list` 条目来源；name/描述/schema 即工具契约）。
#[derive(Debug, Clone)]
pub struct TradeMcpToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

/// 域 → 工具清单（冻结即契约：e2e 钉了 4/7/1 计数与采购域名单）。
pub fn tool_catalog(domain: TradeMcpDomain) -> Vec<TradeMcpToolDef> {
    match domain {
        TradeMcpDomain::PurchaseRequests => vec![
            TradeMcpToolDef {
                name: "purchase_requests_create",
                description: "提交采购申请单（流程 step8，PI 一致；落 Submitted 待决策）。arguments 即请求体，core 侧校验。",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "申请单号（可缺省）"},
                        "pi_ref": {"type": "string", "description": "关联 PI 引用（必填）"},
                        "items": {
                            "type": "array",
                            "description": "明细行（name/quantity/unit/product_id …）",
                            "items": {"type": "object"}
                        },
                        "total_amount": {"type": "number", "description": "总金额"},
                        "currency": {"type": "string", "description": "币种（如 CNY）"}
                    },
                    "required": ["pi_ref", "items", "total_amount"]
                }),
            },
            TradeMcpToolDef {
                name: "purchase_requests_list",
                description: "列采购申请单（step9 待办队列；status 可选过滤）。",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "status": {"type": "string", "description": "状态过滤（Submitted/Confirmed/Rejected）"}
                    }
                }),
            },
            TradeMcpToolDef {
                name: "purchase_requests_get",
                description: "取采购申请单明细（含决策史与审批级别）。",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "申请单号"}
                    },
                    "required": ["id"]
                }),
            },
            TradeMcpToolDef {
                name: "purchase_requests_decide",
                description: "采购确认/退回（step9，仅 Submitted 可决策）。",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "申请单号"},
                        "outcome": {"type": "string", "description": "Confirmed 或 Rejected"},
                        "decided_by": {"type": "string", "description": "决策人（可选）"}
                    },
                    "required": ["id", "outcome"]
                }),
            },
        ],
        TradeMcpDomain::Inquiries => vec![
            TradeMcpToolDef {
                name: "inquiries_create",
                description: "建询价单（Draft, step1）。arguments 即请求体，core 侧校验。",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "询价单号（可缺省）"},
                        "customer_name": {"type": "string", "description": "客户名"},
                        "items": {
                            "type": "array",
                            "description": "询价明细（name/quantity/unit/target_price …）",
                            "items": {"type": "object"}
                        },
                        "currency": {"type": "string", "description": "币种（如 CNY）"}
                    },
                    "required": ["customer_name", "items"]
                }),
            },
            TradeMcpToolDef {
                name: "inquiries_list",
                description: "列询价单（status 可选过滤）。",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "status": {"type": "string", "description": "状态过滤（Draft/Sent/Quoted/Compared/Awarded）"}
                    }
                }),
            },
            TradeMcpToolDef {
                name: "inquiries_get",
                description: "取询价单明细。",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "询价单号"}
                    },
                    "required": ["id"]
                }),
            },
            TradeMcpToolDef {
                name: "inquiries_send",
                description: "发出询价单（Draft → Sent）。",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "询价单号"}
                    },
                    "required": ["id"]
                }),
            },
            TradeMcpToolDef {
                name: "inquiries_quote",
                description: "记录供应商报价（Sent/Quoted → Quoted）。",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "询价单号"},
                        "supplier_id": {"type": "string", "description": "供应商 ID"},
                        "supplier_name": {"type": "string", "description": "供应商名"},
                        "items": {
                            "type": "array",
                            "description": "报价明细（inquiry_item_index/unit_price/total_price）",
                            "items": {"type": "object"}
                        },
                        "lead_time_days": {"type": "number", "description": "交期（天）"},
                        "currency": {"type": "string", "description": "币种"}
                    },
                    "required": ["id", "supplier_id", "items"]
                }),
            },
            TradeMcpToolDef {
                name: "inquiries_compare",
                description: "比价（Quoted → Compared，2 万门槛分支）。",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "询价单号"}
                    },
                    "required": ["id"]
                }),
            },
            TradeMcpToolDef {
                name: "inquiries_award",
                description: "授单（Compared → Awarded，写 PR ID；可带 purchase_request_id）。",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "id": {"type": "string", "description": "询价单号"},
                        "purchase_request_id": {"type": "string", "description": "关联采购申请单号（可选）"},
                        "supplier_id": {"type": "string", "description": "指定供应商 ID（可选）"}
                    },
                    "required": ["id"]
                }),
            },
        ],
        TradeMcpDomain::InventoryReplenishment => vec![TradeMcpToolDef {
            name: "inventory_replenishment_suggest",
            description: "智能补货建议（基于库存 + 日均销量计算补货量）。",
            input_schema: json!({
                "type": "object",
                "properties": {}
            }),
        }],
        TradeMcpDomain::Product => vec![
            TradeMcpToolDef {
                name: "product_queue",
                description: "贸易产品（独立部署）的统一待办队列：信用证/出运/合同/询盘各下一步，按紧急度排序。",
                input_schema: json!({
                    "type": "object",
                    "properties": {}
                }),
            },
            TradeMcpToolDef {
                name: "product_customers",
                description: "贸易产品（独立部署）的客户表。",
                input_schema: json!({
                    "type": "object",
                    "properties": {}
                }),
            },
        ],
    }
}

/// 工具 + 参数 → `ToolCall`。路径只按本表构造（全部落在
/// `nt_trade_routes` 冻结表内；`execute_trade_call` 的 allowlist 是第二道闸）。
fn build_trade_call(tool: &str, args: &Value) -> Result<ToolCall, String> {
    let (method, path, body): (&str, String, Value) = match tool {
        "purchase_requests_create" => (
            "POST",
            "/v1/trade/purchase-requests".to_string(),
            body_all(args),
        ),
        "purchase_requests_list" => (
            "GET",
            with_optional_query("/v1/trade/purchase-requests", args, &["status"]),
            json!({}),
        ),
        "purchase_requests_get" => (
            "GET",
            format!("/v1/trade/purchase-requests/{}", path_seg(args, "id")?),
            json!({}),
        ),
        "purchase_requests_decide" => (
            "POST",
            format!("/v1/trade/purchase-requests/{}/decide", path_seg(args, "id")?),
            body_without(args, &["id"]),
        ),
        "inquiries_create" => ("POST", "/v1/trade/inquiries".to_string(), body_all(args)),
        "inquiries_list" => (
            "GET",
            with_optional_query("/v1/trade/inquiries", args, &["status"]),
            json!({}),
        ),
        "inquiries_get" => (
            "GET",
            format!("/v1/trade/inquiries/{}", path_seg(args, "id")?),
            json!({}),
        ),
        "inquiries_send" => (
            "POST",
            format!("/v1/trade/inquiries/{}/send", path_seg(args, "id")?),
            body_without(args, &["id"]),
        ),
        "inquiries_quote" => (
            "POST",
            format!("/v1/trade/inquiries/{}/quotes", path_seg(args, "id")?),
            body_without(args, &["id"]),
        ),
        "inquiries_compare" => (
            "POST",
            format!("/v1/trade/inquiries/{}/compare", path_seg(args, "id")?),
            body_without(args, &["id"]),
        ),
        "inquiries_award" => (
            "POST",
            format!("/v1/trade/inquiries/{}/award", path_seg(args, "id")?),
            body_without(args, &["id"]),
        ),
        "inventory_replenishment_suggest" => (
            "GET",
            "/v1/trade/inventory/replenishment".to_string(),
            json!({}),
        ),
        other => return Err(format!("unknown trade tool: {other}")),
    };
    Ok(ToolCall {
        id: "mcp-trade".to_string(),
        name: ToolName::TradeCall,
        args: json!({"method": method, "path": path, "body": body}),
    })
}

/// 必填路径参数（限制为 URL 路径段安全字符，防拼接越界）。
fn path_seg(args: &Value, key: &str) -> Result<String, String> {
    let raw = args
        .get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing required argument '{key}'"))?;
    if !raw
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(format!("argument '{key}' 含非法字符（只允许字母/数字/-/_/.）：{raw}"));
    }
    Ok(raw.to_string())
}

/// 透传体：arguments 是对象则原样（core 侧校验），非对象 ⇒ 空体。
fn body_all(args: &Value) -> Value {
    if args.is_object() {
        args.clone()
    } else {
        json!({})
    }
}

/// 去掉路径参数后的透传体（如 decide 的 `id` 只进路径不进体）。
fn body_without(args: &Value, keys: &[&str]) -> Value {
    let mut body = body_all(args);
    if let Some(map) = body.as_object_mut() {
        for k in keys {
            map.remove(*k);
        }
    }
    body
}

/// 可选查询参数（仅字符串值；值做最小百分号编码）。
fn with_optional_query(base: &str, args: &Value, keys: &[&str]) -> String {
    let mut out = base.to_string();
    let mut first = true;
    for key in keys {
        let Some(raw) = args.get(*key).and_then(|v| v.as_str()) else {
            continue;
        };
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        out.push(if first { '?' } else { '&' });
        first = false;
        out.push_str(key);
        out.push('=');
        out.push_str(&encode_query_value(raw));
    }
    out
}

/// 最小百分号编码（RFC 3986 unreserved 之外全部转义）。
fn encode_query_value(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// 处理一帧；返回要写回的响应帧（通知/无 id 帧返回 `None`）。
pub fn handle_frame(frame: &Value, domain: TradeMcpDomain, cfg: &NeobotConfig) -> Option<Value> {
    let id = match frame.get("id") {
        Some(v) if !v.is_null() => v.clone(),
        _ => return None, // 通知帧（如 notifications/initialized）：不回帧。
    };
    let method = frame.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let outcome: Result<Value, (i64, String)> = match method {
        "initialize" => Ok(json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {"tools": {}},
            "serverInfo": {"name": domain.server_name(), "version": env!("CARGO_PKG_VERSION")},
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(tools_list_result(domain)),
        "tools/call" => tools_call_result(domain, cfg, frame.get("params")),
        other => Err((-32601, format!("method not found: {other}"))),
    };
    Some(match outcome {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err((code, message)) => {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
        }
    })
}

fn tools_list_result(domain: TradeMcpDomain) -> Value {
    let tools: Vec<Value> = tool_catalog(domain)
        .iter()
        .map(|t| {
            json!({
                "name": t.name,
                "description": t.description,
                "inputSchema": t.input_schema,
            })
        })
        .collect();
    json!({"tools": tools})
}

/// `tools/call`：未知工具 -32602（协议级缺陷）；参数缺失/后端失败 = 工具级
/// 失败（`isError: true` 内容，模型可纠正后重试）。
fn tools_call_result(
    domain: TradeMcpDomain,
    cfg: &NeobotConfig,
    params: Option<&Value>,
) -> Result<Value, (i64, String)> {
    let params = params.cloned().unwrap_or(Value::Null);
    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
    if !tool_catalog(domain).iter().any(|t| t.name == name) {
        return Err((-32602, format!("unknown tool: {name}")));
    }
    let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    // 产品域走**产品后端**（另一个地址/令牌/allowlist）⇒ 不进仓内那套 trade_call。
    if domain == TradeMcpDomain::Product {
        let call = match crate::nt_trade_product_call::product_call_for(name) {
            Some(call) => call,
            None => return Err((-32602, format!("unknown tool: {name}"))),
        };
        return match crate::nt_trade_product_call::execute_product_call(&call) {
            Ok(result) => Ok(json!({
                "content": [{"type": "text", "text": result.output}],
                "isError": !result.ok,
            })),
            Err(e) => Ok(error_content(&format!("product backend error: {e}"))),
        };
    }
    let call = match build_trade_call(name, &arguments) {
        Ok(call) => call,
        Err(msg) => return Ok(error_content(&msg)),
    };
    match execute_trade_call(cfg, &call) {
        Ok(result) => Ok(json!({
            "content": [{"type": "text", "text": result.output}],
            "isError": !result.ok,
        })),
        Err(e) => Ok(error_content(&format!("trade backend error: {e}"))),
    }
}

fn error_content(message: &str) -> Value {
    json!({
        "content": [{"type": "text", "text": message}],
        "isError": true,
    })
}

/// 主循环：stdin 逐行读 NDJSON，一帧进一帧出；EOF 即正常收场
/// （客户端收完 `id=2` 回包后关 stdin，即本进程退出信号）。
///
/// 名字必须与 `nt_acp::serve_stdio` 区分（2026-10-19）：工具入口门
/// （`check_tool_entrypoints.py`）对同 crate **同名函数不建反向边**（宁漏不误），
/// 撞名让 `cmd_acp → serve_stdio → run_prompt_blocking` 反向链解析歧义、
/// 装载点判不到（run-69 check 双腿 Q2=1 红因）。
pub fn serve_trade_stdio(domain: TradeMcpDomain, cfg: &NeobotConfig) {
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
        if let Some(response) = handle_frame(&frame, domain, cfg) {
            if writeln!(out, "{response}").is_err() || out.flush().is_err() {
                break;
            }
        }
    }
    if skipped > 0 {
        eprintln!(
            "trade-mcp[{}]: 跳过非 JSON 行 {skipped} 条",
            domain.server_name()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{SocketAddr, TcpListener};

    fn cfg_for(addr: SocketAddr) -> NeobotConfig {
        NeobotConfig {
            trade_api_url: format!("http://{addr}"),
            ..Default::default()
        }
    }

    /// 桩 core：读满请求头 + Content-Length 体，回一行 JSON（首行 + 体回声）。
    fn stub_core() -> (SocketAddr, std::thread::JoinHandle<()>) {
        use std::io::Read as _;
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind stub core");
        let addr = listener.local_addr().expect("stub addr");
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = Vec::new();
            let mut chunk = [0u8; 1024];
            let mut need = usize::MAX;
            loop {
                match stream.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        buf.extend_from_slice(&chunk[..n]);
                        if need == usize::MAX {
                            if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                let head = String::from_utf8_lossy(&buf[..p]);
                                let content_len = head
                                    .lines()
                                    .find_map(|l| {
                                        let l = l.to_ascii_lowercase();
                                        l.strip_prefix("content-length:")
                                            .and_then(|v| v.trim().parse::<usize>().ok())
                                    })
                                    .unwrap_or(0);
                                need = p + 4 + content_len;
                            }
                        }
                        if buf.len() >= need {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            let req = String::from_utf8_lossy(&buf).into_owned();
            let first = req.lines().next().unwrap_or("").to_owned();
            let body = req
                .split("\r\n\r\n")
                .nth(1)
                .unwrap_or("")
                .to_owned();
            let payload =
                serde_json::json!({"echo": first, "body": body}).to_string();
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
                payload.len()
            );
            let _ = stream.write_all(resp.as_bytes());
        });
        (addr, handle)
    }

    fn frame_text(frame: &Value) -> String {
        frame["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .to_string()
    }

    #[test]
    fn catalog_frozen_counts_and_shapes() {
        let pr = tool_catalog(TradeMcpDomain::PurchaseRequests);
        let inq = tool_catalog(TradeMcpDomain::Inquiries);
        let inv = tool_catalog(TradeMcpDomain::InventoryReplenishment);
        assert_eq!(pr.len(), 4);
        assert_eq!(inq.len(), 7);
        assert_eq!(inv.len(), 1);
        let mut names = std::collections::HashSet::new();
        for t in pr.iter().chain(inq.iter()).chain(inv.iter()) {
            assert!(names.insert(t.name), "工具名重复：{}", t.name);
            assert!(!t.description.is_empty(), "工具 {} 描述为空", t.name);
            assert_eq!(
                t.input_schema.get("type").and_then(|v| v.as_str()),
                Some("object"),
                "工具 {} inputSchema 应为 object",
                t.name
            );
        }
    }

    #[test]
    fn initialize_frame_shape() {
        let cfg = NeobotConfig::default();
        let frame = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"});
        let resp =
            handle_frame(&frame, TradeMcpDomain::PurchaseRequests, &cfg).expect("initialize 应回帧");
        assert_eq!(resp["id"].as_i64(), Some(1));
        assert_eq!(resp["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
        assert_eq!(
            resp["result"]["serverInfo"]["name"],
            "neotrix-trade-purchase-requests"
        );
        assert!(resp["result"]["capabilities"]["tools"].is_object());
    }

    #[test]
    fn notifications_get_no_reply() {
        let cfg = NeobotConfig::default();
        let notif = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        assert!(handle_frame(&notif, TradeMcpDomain::Inquiries, &cfg).is_none());
        let idless = json!({"jsonrpc": "2.0", "method": "tools/list"});
        assert!(handle_frame(&idless, TradeMcpDomain::Inquiries, &cfg).is_none());
    }

    #[test]
    fn unknown_method_is_minus_32601() {
        let cfg = NeobotConfig::default();
        let frame = json!({"jsonrpc": "2.0", "id": 2, "method": "resources/list"});
        let resp = handle_frame(&frame, TradeMcpDomain::Inquiries, &cfg).expect("应回错误帧");
        assert_eq!(resp["error"]["code"].as_i64(), Some(-32601));
    }

    #[test]
    fn unknown_tool_is_minus_32602() {
        let cfg = NeobotConfig::default();
        let frame = json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": "not_a_tool", "arguments": {}}
        });
        let resp = handle_frame(&frame, TradeMcpDomain::Inquiries, &cfg).expect("应回错误帧");
        assert_eq!(resp["error"]["code"].as_i64(), Some(-32602));
    }

    #[test]
    fn tools_list_matches_catalog() {
        let cfg = NeobotConfig::default();
        for domain in [
            TradeMcpDomain::PurchaseRequests,
            TradeMcpDomain::Inquiries,
            TradeMcpDomain::InventoryReplenishment,
        ] {
            let frame = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"});
            let resp = handle_frame(&frame, domain, &cfg).expect("tools/list 应回帧");
            let listed: Vec<&str> = resp["result"]["tools"]
                .as_array()
                .expect("tools 应为数组")
                .iter()
                .map(|t| t["name"].as_str().unwrap_or(""))
                .collect();
            let want: Vec<&str> = tool_catalog(domain).iter().map(|t| t.name).collect();
            assert_eq!(listed, want, "{domain:?} 清单漂移");
            assert_eq!(resp["id"].as_i64(), Some(2));
        }
    }

    #[test]
    fn missing_id_argument_is_tool_error() {
        let cfg = NeobotConfig::default();
        let frame = json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": "purchase_requests_get", "arguments": {}}
        });
        let resp = handle_frame(&frame, TradeMcpDomain::PurchaseRequests, &cfg).expect("应回帧");
        assert_eq!(resp["result"]["isError"], true);
        assert!(frame_text(&resp).contains("missing required argument 'id'"));
    }

    #[test]
    fn path_seg_rejects_unsafe_chars() {
        let err = build_trade_call("purchase_requests_get", &json!({"id": "a/b"})).unwrap_err();
        assert!(err.contains("非法字符"), "应拒绝越界字符：{err}");
        let err = build_trade_call("inquiries_send", &json!({"id": "  "})).unwrap_err();
        assert!(err.contains("missing required argument"), "{err}");
    }

    #[test]
    fn route_mapping_covers_all_tools_and_passes_allowlist() {
        // 最小合法参数表：工具名 → (期望方法, 期望路径前缀或全路径)。
        let cases: &[(&str, &str, &str, Value)] = &[
            ("purchase_requests_create", "POST", "/v1/trade/purchase-requests", json!({"pi_ref": "PI-1", "items": [], "total_amount": 1.0})),
            ("purchase_requests_list", "GET", "/v1/trade/purchase-requests?status=Submitted", json!({"status": "Submitted"})),
            ("purchase_requests_get", "GET", "/v1/trade/purchase-requests/PR-1", json!({"id": "PR-1"})),
            ("purchase_requests_decide", "POST", "/v1/trade/purchase-requests/PR-1/decide", json!({"id": "PR-1", "outcome": "Confirmed"})),
            ("inquiries_create", "POST", "/v1/trade/inquiries", json!({"customer_name": "C", "items": []})),
            ("inquiries_list", "GET", "/v1/trade/inquiries", json!({})),
            ("inquiries_get", "GET", "/v1/trade/inquiries/INQ-1", json!({"id": "INQ-1"})),
            ("inquiries_send", "POST", "/v1/trade/inquiries/INQ-1/send", json!({"id": "INQ-1"})),
            ("inquiries_quote", "POST", "/v1/trade/inquiries/INQ-1/quotes", json!({"id": "INQ-1", "supplier_id": "S1", "items": []})),
            ("inquiries_compare", "POST", "/v1/trade/inquiries/INQ-1/compare", json!({"id": "INQ-1"})),
            ("inquiries_award", "POST", "/v1/trade/inquiries/INQ-1/award", json!({"id": "INQ-1"})),
            ("inventory_replenishment_suggest", "GET", "/v1/trade/inventory/replenishment", json!({})),
        ];
        // 目录全覆盖：每域每个工具都要出现在上面。
        let catalog_total: usize = [
            TradeMcpDomain::PurchaseRequests,
            TradeMcpDomain::Inquiries,
            TradeMcpDomain::InventoryReplenishment,
        ]
        .iter()
        .map(|d| tool_catalog(*d).len())
        .sum();
        assert_eq!(catalog_total, cases.len(), "路由表与工具目录数量不一致");
        for (tool, method, want_path, args) in cases {
            let call = build_trade_call(tool, args).unwrap_or_else(|e| panic!("{tool}: {e}"));
            assert_eq!(call.args["method"], *method, "{tool} 方法");
            assert_eq!(call.args["path"], *want_path, "{tool} 路径");
            assert_eq!(call.name, ToolName::TradeCall);
            let m = call.args["method"].as_str().unwrap_or("");
            let p = call.args["path"].as_str().unwrap_or("");
            assert!(
                crate::nt_trade_routes::match_route(m, p).is_some(),
                "{tool} 的 {m} {p} 不在 nt_trade_routes 冻结表内"
            );
        }
        // decide 的 id 只进路径，不进体。
        let call = build_trade_call(
            "purchase_requests_decide",
            &json!({"id": "PR-1", "outcome": "Rejected", "decided_by": "boss"}),
        )
        .expect("decide 构造");
        assert!(call.args["body"].get("id").is_none());
        assert_eq!(call.args["body"]["outcome"], "Rejected");
    }

    #[test]
    fn query_encoding_escapes_reserved() {
        assert_eq!(
            with_optional_query("/x", &json!({"status": "a b&c"}), &["status"]),
            "/x?status=a%20b%26c"
        );
        assert_eq!(
            with_optional_query("/x", &json!({"status": "  "}), &["status"]),
            "/x"
        );
        assert_eq!(with_optional_query("/x", &json!({}), &["status"]), "/x");
    }

    #[test]
    fn stub_core_roundtrip_get_is_transparent() {
        let (addr, _srv) = stub_core();
        let cfg = cfg_for(addr);
        let frame = json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": "purchase_requests_list", "arguments": {}}
        });
        let resp = handle_frame(&frame, TradeMcpDomain::PurchaseRequests, &cfg).expect("应回帧");
        assert_eq!(resp["result"]["isError"], false);
        let text = frame_text(&resp);
        assert!(
            text.contains("GET /v1/trade/purchase-requests"),
            "桩应见到 GET 路径：{text}"
        );
    }

    #[test]
    fn stub_core_roundtrip_post_carries_body() {
        let (addr, _srv) = stub_core();
        let cfg = cfg_for(addr);
        let frame = json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": "purchase_requests_create",
                       "arguments": {"pi_ref": "PI-X", "items": [], "total_amount": 5.0}}
        });
        let resp = handle_frame(&frame, TradeMcpDomain::PurchaseRequests, &cfg).expect("应回帧");
        assert_eq!(resp["result"]["isError"], false);
        let text = frame_text(&resp);
        assert!(
            text.contains("POST /v1/trade/purchase-requests"),
            "桩应见到 POST 路径：{text}"
        );
        assert!(text.contains("PI-X"), "请求体应透传 pi_ref：{text}");
    }

    #[test]
    fn backend_refused_is_tool_error_not_panic() {
        let cfg = NeobotConfig {
            trade_api_url: "http://127.0.0.1:1".to_string(),
            ..Default::default()
        };
        let frame = json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": "inventory_replenishment_suggest", "arguments": {}}
        });
        let resp = handle_frame(
            &frame,
            TradeMcpDomain::InventoryReplenishment,
            &cfg,
        )
        .expect("应回帧");
        assert_eq!(resp["result"]["isError"], true);
        assert!(
            frame_text(&resp).contains("trade backend error"),
            "应带诊断：{:?}",
            frame_text(&resp)
        );
    }
}
