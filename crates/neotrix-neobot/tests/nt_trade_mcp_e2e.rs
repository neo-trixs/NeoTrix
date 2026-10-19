//! 贸易域 MCP stdio 服务器 e2e（批 VI·MCP 项，2026-10-19）。
//!
//! 缺陷背景：`nt_mcp_bridge::default_procurement_mcp_servers`（P1-4）的三条
//! 默认命令 `neobot trade … --stdio` 在 `bin/neobot.rs` 里**没有对应子命令**
//! ⇒ 默认采购配置结构性不可拉起（任何按默认配置 spawn 的 Agent 必失败）。
//!
//! 本测是修复的自动门：用 `McpStdioSession`（agent 自主链跑的同一套客户端）
//! **逐字**驱动默认配置里的 command/args，断言 initialize + tools/list 通过、
//! 且每域工具数与冻结契约一致。⛔ 不做 tools/call（那需 trade 后端；
//! 成功/失败路径在 `nt_trade_mcp` 单元测与两进程冒烟里）。

use neotrix_neobot::nt_mcp_bridge::default_procurement_mcp_servers;
use neotrix_neobot::nt_qwen_mm::McpStdioSession;

/// 本包真二进制（测试进程里 `neobot` 未必在 PATH；默认配置里的 "neobot"
/// 换成 `CARGO_BIN_EXE_neobot`，args 逐字不动）。
const BIN: &str = env!("CARGO_BIN_EXE_neobot");

#[test]
fn default_procurement_servers_spawn_and_list_tools() {
    let specs = default_procurement_mcp_servers();
    assert_eq!(specs.len(), 3, "默认采购 MCP server 应为 3 条");
    for spec in &specs {
        let command: String = if spec.command == "neobot" {
            BIN.to_string()
        } else {
            spec.command.clone()
        };
        let session = McpStdioSession::new(command, spec.args.clone());
        let tools = session.list_tools().unwrap_or_else(|e| {
            panic!(
                "默认 server '{}'（args={:?}）应可拉起并回 tools/list：{e:?}",
                spec.name, spec.args
            )
        });
        let expected_tools: usize = match spec.name.as_str() {
            "trade-purchase-requests" => 4,
            "trade-inquiries" => 7,
            "trade-inventory-replenishment" => 1,
            other => panic!("未预期的默认 server 名：{other}（默认配置变了？同步本测）"),
        };
        assert_eq!(
            tools.len(),
            expected_tools,
            "server '{}' 工具数应 {expected_tools}，实得：{:?}",
            spec.name,
            tools.iter().map(|t| t.name.as_str()).collect::<Vec<_>>()
        );
        for t in &tools {
            assert!(!t.name.is_empty(), "工具名不得为空");
            assert!(
                t.input_schema.get("type").and_then(|v| v.as_str()) == Some("object"),
                "工具 '{}' 的 inputSchema 应为 object",
                t.name
            );
        }
    }
}

#[test]
fn purchase_requests_tool_names_are_frozen() {
    let session = McpStdioSession::new(
        BIN,
        vec![
            "trade".to_string(),
            "purchase-requests".to_string(),
            "--stdio".to_string(),
        ],
    );
    let names: Vec<String> = session
        .list_tools()
        .expect("采购申请单域应可拉起（initialize + tools/list 握手成形）")
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(
        names,
        vec![
            "purchase_requests_create",
            "purchase_requests_list",
            "purchase_requests_get",
            "purchase_requests_decide",
        ]
    );
}
