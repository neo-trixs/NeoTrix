//! MCP stdio 会话客户端 —— core 侧门面（2026-09-29 起实现在 neobot 侧）。
//!
//! 实现在 `crates/neotrix-neobot/src/nt_qwen_mm.rs`：那里是**唯一真在执行
//! 工具的环**（`nt_agent::execute_tool`）。2026-09-29 实测：
//! `neotrix-core` 的 `ToolOrchestrator.call` 仅测试在调、`AgentLoop.with_tools`
//! 仅测试在用、crystal 活环零消费 `NativeTool`；而 neobot 的 turn loop
//! 真的逐个执行模型点名的工具。**模型自主执行链因此必须落在 neobot 侧** ——
//! 客户端也随执行环住。
//!
//! 本文件做两件事：
//! 1. re-export 客户端类型（零成本，`neotrix::nt_mcp_stdio_session::*` 旧路径
//!    与 `nt_qwen_mm_manifests.rs` 的 core 侧注册继续编译）；
//! 2. 保留 `McpSessionTool` —— `NativeTool` 是 **core 侧**的 trait
//!    （`l0_substrate::nt_core_traits`），所以这个适配器归 core，不进 neobot。
//!    它服务 core 的 MCP 注册表 `as_native_tools` 会话分支。
//!    2026-09-29：人类 CLI 入口 `/mcp call` 已按用户要求删除（"不要人类可执行链"，
//!    自主执行在 neobot 侧），本适配器现存的价值是**给同一个 `McpStdioSession`
//!    提供 core 侧回归保护** —— 它测的 framing 与 neobot 自主链跑的是同一套。

use std::path::PathBuf;

pub use neotrix_neobot::nt_qwen_mm::{
    DEFAULT_TIMEOUT_MS, MCP_CLIENT_NAME, MCP_PROTOCOL_VERSION, McpCallResult, McpListedTool,
    McpSessionError, McpStdioSession,
};

/// MCP 注册表（`<data_dir>/mcp.json`）——P0-1 v2 hooks 执行器
/// （`l1_action::nt_hook_exec`）按名解析 server 用（DESIGN §D8.5；
/// 与 neobot 注册点同源格式，`init_mcp_bridge` 同读）。
pub use neotrix_neobot::nt_mcp_bridge::{load_mcp_servers, McpServerSpec};

/// MCP 调度护栏（熔炼 `CYB3RMX/Qu1cksc0pe` `Modules/mcp_server.py`，GPL-3.0 设计吸收）.
///
/// 取的是设计，不是逐字代码：Qu1cksc0pe 的 MCP server 在派发前做三件事 ——
/// ① 输入文件 ≥50MB 直接拒绝（CLI 会交互式追问，MCP 答不了）；② `_CLI_LOCK`
/// 串行派发（报告落相对路径，并发会互踩）；③ 日志打到 stderr+文件且密钥脱敏。
/// 本仓是 MIT 内核，逐字抄 GPL-3.0 会污染许可，故此处为**自研 Rust**：
/// 只复用“派发前先设预算+日志脱敏”两条纪律。`McpSessionTool` 是 agent 侧的
/// 客户端（`agent.rs` `use_session==true` 即走它），不是 Qu1cksc0pe 那样的
/// server 壳，故预算对象是**入参 JSON 体积**（防 base64 图/长文炸上下文与
/// 超时），不是文件字节数；串行锁由 `McpStdioSession` 内部持有，不在此重复。///
/// MCP 入参 JSON 预算（1 MiB）：超了直接拒，不派发子进程。
pub const MAX_MCP_ARG_BYTES: usize = 1_048_576;

/// 入参是否在预算内（序列化失败视为超预算，fail-closed）。
pub fn mcp_args_within_budget(args: &serde_json::Value) -> bool {
    match serde_json::to_string(args) {
        Ok(s) => s.len() <= MAX_MCP_ARG_BYTES,
        Err(_) => false,
    }
}

/// 入参 JSON 体积（诊断用；序列化失败记 0）。
pub fn mcp_args_bytes(args: &serde_json::Value) -> usize {
    match serde_json::to_string(args) {
        Ok(s) => s.len(),
        Err(_) => 0,
    }
}

/// 可打日志的入参摘要：`api_key/password/token/secret` 脱敏并截断。
pub fn redacted_mcp_log(args: &serde_json::Value) -> String {
    const SENSITIVE: &[&str] = &["api_key", "apikey", "password", "token", "secret"];
    let mut v = args.clone();
    if let Some(obj) = v.as_object_mut() {
        for (k, val) in obj.iter_mut() {
            if SENSITIVE.iter().any(|s| k.eq_ignore_ascii_case(s)) {
                *val = serde_json::Value::String("<redacted>".to_string());
            }
        }
    }
    let s = match serde_json::to_string(&v) {
        Ok(s) => s,
        Err(_) => String::from("<unserializable args>"),
    };
    if s.len() <= 2000 {
        s
    } else {
        match s.get(..2000) {
            Some(head) => format!("{head}...[truncated]"),
            None => String::from("<unserializable args>"),
        }
    }
}

/// 会话式 MCP 工具的 `NativeTool` 适配（core 侧）。
///
/// `agent.rs` 的 `McpServer.use_session == true` 时由此执行；旧
/// `StdioNativeTool` 保持不动（短命令式工具仍走它）。
#[derive(Debug, Clone)]
pub struct McpSessionTool {
    /// 工具名（`tools/call` 的 `name`）。
    pub def_name: String,
    /// 工具描述（透传清单）。
    pub def_description: String,
    /// 工具输入 schema（透传清单）。
    pub def_schema: serde_json::Value,
    /// 服务器启动命令。
    pub command: String,
    /// 服务器启动参数。
    pub args: Vec<String>,
    /// 单次调用超时（毫秒）。
    pub timeout_ms: u64,
    /// `image` 块落盘目录（`None` = 默认临时目录）。
    pub artifacts_dir: Option<PathBuf>,
}

impl crate::l0_substrate::nt_core_traits::NativeTool for McpSessionTool {
    fn id(&self) -> &str {
        &self.def_name
    }

    fn description(&self) -> &str {
        &self.def_description
    }

    fn input_schema(&self) -> serde_json::Value {
        self.def_schema.clone()
    }

    fn capability_tags(&self) -> Vec<&'static str> {
        Vec::new()
    }

    fn execute(
        &self,
        args: &serde_json::Value,
    ) -> Result<crate::l0_substrate::nt_core_traits::ToolOutput, String> {
        if !mcp_args_within_budget(args) {
            return Err(format!(
                "mcp args exceed budget ({} bytes > {} budget); refusing dispatch for tool '{}'",
                mcp_args_bytes(args),
                MAX_MCP_ARG_BYTES,
                self.def_name,
            ));
        }
        // 派发审计（熔炼 Anthropic Scion「audit trail」+ chrome-relay 审计纪律，
        // 文章/博文为公开方法论，无代码复制）：谁调了什么（脱敏）、耗时几何、
        // 成败如何，一律进日志；参数值永不进日志（见 `redacted_mcp_log`）。
        let started = std::time::Instant::now();
        log::info!(
            "mcp dispatch: tool='{}' args={} timeout_ms={}",
            self.def_name,
            redacted_mcp_log(args),
            self.timeout_ms,
        );
        let mut session =
            McpStdioSession::new(self.command.clone(), self.args.clone())
                .with_timeout_ms(self.timeout_ms);
        if let Some(dir) = &self.artifacts_dir {
            session = session.with_artifacts_dir(dir.clone());
        }
        match session.call_tool(&self.def_name, args, None) {
            Ok(r) => {
                log::info!(
                    "mcp dispatch ok: tool='{}' elapsed_ms={} error={}",
                    self.def_name,
                    started.elapsed().as_millis(),
                    r.is_error,
                );
                let mut content = r.text;
                if !r.saved_images.is_empty() {
                    content.push_str("\n[saved images]");
                    for p in &r.saved_images {
                        content.push_str(&format!("\n- {}", p.display()));
                    }
                }
                Ok(crate::l0_substrate::nt_core_traits::ToolOutput {
                    success: !r.is_error,
                    content,
                })
            }
            Err(e) => {
                log::warn!(
                    "mcp dispatch failed: tool='{}' elapsed_ms={} error={}",
                    self.def_name,
                    started.elapsed().as_millis(),
                    e,
                );
                Err(e.to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    const FAKE_SERVER: &str = r#"#!/usr/bin/env bash
while IFS= read -r line; do
  case "$line" in
    *'"method":"initialize"'*)
      printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2024-11-05","capabilities":{},"serverInfo":{"name":"fake","version":"0"}}}'
      ;;
    *'"method":"tools/call"'*)
      printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"echo-ok"}],"isError":false}}'
      ;;
  esac
done
"#;

    fn bash_cmd() -> String {
        if Path::new("/bin/bash").is_file() {
            "/bin/bash".to_string()
        } else {
            // Windows：`bash` 不保证在子进程 PATH 上（run-69 windows ledger
            // 首曝 ×1）⇒ 先探 Git for Windows 标准安装位（GH runner 的 step
            // shell 实录位于 `C:\Program Files\Git\bin\bash.EXE`），再回落裸名。
            #[cfg(windows)]
            for cand in [
                r"C:\Program Files\Git\bin\bash.exe",
                r"C:\Program Files\Git\usr\bin\bash.exe",
            ] {
                if Path::new(cand).is_file() {
                    return cand.to_string();
                }
            }
            "bash".to_string()
        }
    }

    /// 会话式 framing 的回归保护：core 适配器与 neobot 自主链共用
    /// `McpStdioSession`，这里断的是**协议握手＋tools/call**，不是任何 CLI 入口
    /// （人类 `/mcp call` 已删，见文件头）。
    #[test]
    fn test_native_adapter_drives_session() {
        use crate::l0_substrate::nt_core_traits::NativeTool;
        let dir = std::env::temp_dir().join(format!(
            "nt_core_adapter_{}_{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("test temp dir");
        let script = dir.join("fake.sh");
        std::fs::write(&script, FAKE_SERVER).expect("write fake server");
        let tool = McpSessionTool {
            def_name: "echo_text".to_string(),
            def_description: "echo".to_string(),
            def_schema: serde_json::json!({"type": "object"}),
            command: bash_cmd(),
            args: vec![script.to_string_lossy().to_string()],
            timeout_ms: 10_000,
            artifacts_dir: None,
        };
        assert_eq!(tool.id(), "echo_text");
        let out = tool.execute(&serde_json::json!({})).expect("execute");
        assert!(out.success);
        assert!(out.content.contains("echo-ok"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_mcp_args_budget_small_ok() {
        assert!(mcp_args_within_budget(&serde_json::json!({"a": 1})));
    }

    #[test]
    fn test_mcp_args_budget_rejects_oversize() {
        let big = "x".repeat(MAX_MCP_ARG_BYTES + 1);
        let args = serde_json::json!({"blob": big});
        assert!(!mcp_args_within_budget(&args));
    }

    #[test]
    fn test_redacted_log_hides_api_key() {
        let args = serde_json::json!({"api_key": "SECRET-123", "q": "hi"});
        let line = redacted_mcp_log(&args);
        assert!(!line.contains("SECRET-123"));
        assert!(line.contains("<redacted>"));
        assert!(line.contains("hi"));
    }

    #[test]
    fn test_execute_refuses_oversize_without_spawn() {
        use crate::l0_substrate::nt_core_traits::NativeTool;
        let tool = McpSessionTool {
            def_name: "t".to_string(),
            def_description: "t".to_string(),
            def_schema: serde_json::json!({"type": "object"}),
            command: "definitely-not-a-real-binary-xyz".to_string(),
            args: Vec::new(),
            timeout_ms: 1_000,
            artifacts_dir: None,
        };
        let big = "y".repeat(MAX_MCP_ARG_BYTES + 1);
        let err = tool
            .execute(&serde_json::json!({"blob": big}))
            .unwrap_err();
        assert!(err.contains("exceed budget"));
    }
}
