//! NT-JSONRPC — JSON-RPC 2.0 传输校验（MCP + LSP 传输层熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做传输层校验（两协议语义不同，共享传输格式）：请求/响应/通知形态判定 +
//! 响应-请求 id 配对。协议语义（方法表）是上层的事。无 unwrap / expect / panic.

/// 信封种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtRpcKind {
    Request,
    Notification,
    Response,
    Invalid,
}

/// 判定信封种类（最小字段集；`jsonrpc == "2.0"` 必需）。
/// `method` 有 + `id` 有 ⇒ Request；`method` 有无 `id` ⇒ Notification；
/// `result`/`error` 其一有 ⇒ Response；余者 Invalid。
pub fn nt_rpc_kind(
    has_jsonrpc2: bool,
    has_method: bool,
    has_id: bool,
    has_result_or_error: bool,
) -> NtRpcKind {
    if !has_jsonrpc2 {
        return NtRpcKind::Invalid;
    }
    if has_result_or_error && !has_method {
        return NtRpcKind::Response;
    }
    if has_method && has_id {
        return NtRpcKind::Request;
    }
    if has_method {
        return NtRpcKind::Notification;
    }
    NtRpcKind::Invalid
}

/// id 配对：响应 id 必须等于待匹配请求 id 之一（空等待表 ⇒ `false`）。
pub fn nt_rpc_id_match(pending: &[String], resp_id: &str) -> bool {
    !pending.is_empty() && pending.iter().any(|p| p == resp_id)
}

/// 热插拔标记：JSON-RPC 传输。
pub struct NtJsonrpcPlugin;

impl super::nt_plugin::CrystalPlugin for NtJsonrpcPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_jsonrpc"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "integration"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["rpc_classify", "rpc_id_match"]
    }
    fn speculation_safe(&self) -> bool {
        true
    }
    fn fan_out_safe(&self) -> bool {
        true
    }
    fn tool_quota(&self) -> u32 {
        20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kind_matrix() {
        assert_eq!(nt_rpc_kind(true, true, true, false), NtRpcKind::Request);
        assert_eq!(
            nt_rpc_kind(true, true, false, false),
            NtRpcKind::Notification
        );
        assert_eq!(nt_rpc_kind(true, false, true, true), NtRpcKind::Response);
        assert_eq!(nt_rpc_kind(false, true, true, false), NtRpcKind::Invalid);
        assert_eq!(nt_rpc_kind(true, false, false, false), NtRpcKind::Invalid);
        assert_eq!(
            nt_rpc_kind(true, true, true, true),
            NtRpcKind::Request,
            "请求回显字段不改变种类归属"
        );
    }

    #[test]
    fn test_id_match() {
        let pending = vec!["a".to_string(), "b".to_string()];
        assert!(nt_rpc_id_match(&pending, "b"));
        assert!(!nt_rpc_id_match(&pending, "z"));
        assert!(!nt_rpc_id_match(&[], "a"), "空等待表永假");
    }
}
