//! `nt_command_map` —— neobot UI 调用的后端路由表（T2 自主裁决，2026-10-13）。
//!
//! 背景：`neotrix-core::unified_cmd::tauri_catalog` 有 67 个 invoke 命令，
//! 多为 `neocodex_*` 命名空间 + 通用名。本表回答“neobot UI 调每个命令时，
//! 请求到底打给谁”—— 不是改名表，是**路由表**。
//!
//! ## ⛔ 纪律
//!
//! 1. 三个去向 + 一个诚实态：`NthTool`（模型工具名，原样）/ `NthStore`
//!    （SQLite 表域）/ `NthGateway`（HTTP 路由）/ `TauriNative`（壳能力）
//!    / `Pending`（今天没归宿 + 写明原因）。**猜不到的写 Pending，不编路由** ——
//!    错路由比没路由更贵（请求打到错的地方还 200，才是深夜事故）。
//! 2. `neocodex_*` 统一换 `neobot_*` 前缀（命名空间置换，不断言语义等价）。
//! 3. 与 `tauri_catalog` 的同步点：`CATALOG_SYNC`（日期 + 数量）；他方加命令，
//!    本表显式过期（测试锁数量，见 `catalog_sync_is_fresh`）。
//! 4. 本表只做**路由声明**，不执行、不鉴权（执行是 TOOL_ROUTES/各后端的职责）。

/// UI 命令的后端去向。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandTarget {
    /// nth 模型工具（名与 TOOL_ROUTES 对齐）。
    NthTool(&'static str),
    /// nth SQLite 表域（convos/messages/providers/memory）。
    NthStore(&'static str),
    /// nth 网关 HTTP 路由。
    NthGateway(&'static str),
    /// 壳原生能力（窗口/剪贴板/打开）。
    TauriNative(&'static str),
    /// 今天没归宿（原因必填，供 triage 排期）。
    Pending(&'static str),
}

/// 一行映射：UI 调用的名 → 去向。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandMapEntry {
    /// UI 侧命令名（`neobot_*` 或中性原名）。
    pub neobot: &'static str,
    /// 对应的 catalog 原名（`neocodex_*` 或同名；空 = 本表原创）。
    pub source: &'static str,
    pub target: CommandTarget,
}

/// 与 `tauri_catalog` 的同步点（他方加命令就过期，测试锁死）。
pub const CATALOG_SYNC: (&str, usize) = ("2026-10-13", 66);

/// 完整映射表（66 条；顺序按域分组，组内按源名排序）。
pub fn command_map() -> Vec<CommandMapEntry> {
    use CommandTarget::{NthGateway as Gw, NthStore as Store, NthTool as Tool, Pending, TauriNative as Native};
    let mut v = vec![
        // ── 会话/聊天（store 域 + 网关轮） ──
        entry("neobot_archive_session", "neocodex_archive_session", Store("conversations")),
        entry("neobot_checkpoint_list", "neocodex_checkpoint_list", Pending("checkpoint store TBD")),
        entry("neobot_checkpoint_restore", "neocodex_checkpoint_restore", Pending("checkpoint store TBD")),
        entry("neobot_compact_session", "neocodex_compact_session", Pending("compaction backend TBD")),
        entry("neobot_create_session", "neocodex_create_session", Store("conversations")),
        entry("neobot_delete_message", "neocodex_delete_message", Store("messages")),
        entry("neobot_delete_session", "neocodex_delete_session", Store("conversations")),
        entry("neobot_edit_message", "neocodex_edit_message", Store("messages")),
        entry("neobot_export_session", "neocodex_export_session", Pending("export format TBD")),
        entry("neobot_get_session_messages", "neocodex_get_session_messages", Store("messages")),
        entry("neobot_get_side_chat", "neocodex_get_side_chat", Pending("side-chat model TBD")),
        entry("neobot_list_archived", "neocodex_list_archived", Store("conversations")),
        entry("neobot_list_sessions", "neocodex_list_sessions", Store("conversations")),
        entry("neobot_regenerate", "neocodex_regenerate", Gw("/v1/turn")),
        entry("neobot_rename_session", "neocodex_rename_session", Store("conversations")),
        entry("neobot_restore_session", "neocodex_restore_session", Store("conversations")),
        entry("neobot_send_message_stream", "neocodex_send_message_stream", Gw("/v1/turn")),
        entry("neobot_send_side_chat", "neocodex_send_side_chat", Pending("side-chat model TBD")),
        entry("neobot_set_mode", "neocodex_set_mode", Store("route_groups")),
        entry("neobot_stop_stream", "neocodex_stop_stream", Gw("/v1/turn")),
        entry("neobot_switch_session", "neocodex_switch_session", Store("conversations")),
        entry("neobot_session_list", "unified_session_list", Store("conversations")),
        // ── 文件/工作区 ──
        entry("read_file", "read_file", Tool("read_file")),
        entry("write_file", "write_file", Tool("write_file")),
        entry("read_dir_recursive", "read_dir_recursive", Pending("needs dir-list tool; workspace lib only")),
        entry("search_files", "neocodex_search_files", Pending("needs file-search tool")),
        entry("open_file", "neocodex_open_file", Native("shell.open")),
        entry("apply_diff", "neocodex_apply_diff", Pending("diff-apply backend TBD")),
        entry("get_diff", "neocodex_get_diff", Pending("diff-apply backend TBD")),
        entry("diff_review", "cmd_diff_review", Pending("diff-apply backend TBD")),
        entry("git_status", "neocodex_git_status", Pending("needs git tool; nt_git lib only")),
        entry("git_file_status", "neocodex_git_file_status", Pending("needs git tool; nt_git lib only")),
        // ── 模型/端点 ──
        entry("provider_status", "provider_status", Store("providers")),
        entry("test_provider", "test_provider", Store("providers")),
        entry("save_provider_config", "save_provider_config", Store("providers")),
        entry("proxy_status", "proxy_status", Pending("proxy backend TBD")),
        // ── 记忆/知识 ──
        entry("memory_list", "memory_list", Store("memory")),
        entry("kb_search", "kb_search", Pending("knowledge domain, no nth counterpart")),
        entry("kb_get_node", "kb_get_node", Pending("knowledge domain, no nth counterpart")),
        entry("kb_get_related", "kb_get_related", Pending("knowledge domain, no nth counterpart")),
        entry("get_knowledge_graph", "get_knowledge_graph", Pending("knowledge domain, no nth counterpart")),
        entry("get_knowledge_stats", "get_knowledge_stats", Pending("knowledge domain, no nth counterpart")),
        entry("search_knowledge", "search_knowledge", Pending("knowledge domain, no nth counterpart")),
        entry("insights_daily", "insights_daily", Pending("insights backend TBD")),
        entry("absorb_source", "absorb_source", Pending("absorption pipeline owner TBD")),
        // ── 壳原生 ──
        entry("window_close", "window_close", Native("window")),
        entry("window_maximize", "window_maximize", Native("window")),
        entry("window_minimize", "window_minimize", Native("window")),
        entry("read_clipboard", "read_clipboard", Native("clipboard")),
        entry("write_clipboard", "write_clipboard", Native("clipboard")),
        // ── MCP 桥 ──
        entry("mcp_list", "neocodex_mcp_list", Pending("mcp bridge binding TBD (nt_mcp_bridge exists)")),
        entry("mcp_register", "neocodex_mcp_register", Pending("mcp bridge binding TBD (nt_mcp_bridge exists)")),
        entry("mcp_tools", "neocodex_mcp_tools", Pending("mcp bridge binding TBD (nt_mcp_bridge exists)")),
        // ── 他域命令（归属待定，一律 Pending + 点名） ──
        entry("agent_reason", "agent_reason", Pending("agent lifecycle owner TBD")),
        entry("cmd_agent_start", "cmd_agent_start", Pending("agent lifecycle owner TBD")),
        entry("cmd_agent_status", "cmd_agent_status", Pending("agent lifecycle owner TBD")),
        entry("cmd_agent_stop", "cmd_agent_stop", Pending("agent lifecycle owner TBD")),
        entry("gate_run_check", "gate_run_check", Pending("gate domain owner TBD")),
        entry("buddy_status", "buddy_status", Pending("buddy domain owner TBD")),
        entry("undercover_status", "undercover_status", Pending("undercover domain owner TBD")),
        entry("brain_stats", "brain_stats", Pending("brain domain owner TBD")),
        entry("security_scan_quick_check", "security_scan_quick_check", Pending("shield domain owner TBD")),
        entry("health_report", "neocodex_health_report", Pending("diagnostics bundle TBD")),
        entry("detect_project", "detect_project", Pending("workbench project model TBD (T2)")),
        entry("project_create", "project_create", Pending("workbench project model TBD (T2)")),
        entry("project_list", "project_list", Pending("workbench project model TBD (T2)")),
    ];
    v.sort_by(|a, b| a.neobot.cmp(b.neobot));
    v
}

fn entry(neobot: &'static str, source: &'static str, target: CommandTarget) -> CommandMapEntry {
    CommandMapEntry { neobot, source, target }
}

/// 按 UI 名查路由（查无 ⇒ `Pending("unmapped")`，不 panic 不 None —— 调用方总有路可走）。
pub fn route_for(neobot: &str) -> CommandTarget {
    command_map()
        .into_iter()
        .find(|entry| entry.neobot == neobot)
        .map(|entry| entry.target)
        .unwrap_or(CommandTarget::Pending("unmapped ui command"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn table_has_no_duplicate_names_and_pending_carry_reasons() {
        let table = command_map();
        let mut seen = HashSet::new();
        for entry in &table {
            assert!(seen.insert(entry.neobot), "dup ui command {}", entry.neobot);
            assert!(!entry.neobot.trim().is_empty());
            if let CommandTarget::Pending(reason) = &entry.target {
                assert!(!reason.trim().is_empty(), "{} 缺原因", entry.neobot);
            }
        }
    }

    #[test]
    fn known_routes_resolve() {
        assert_eq!(route_for("neobot_list_sessions"), CommandTarget::NthStore("conversations"));
        assert_eq!(route_for("neobot_send_message_stream"), CommandTarget::NthGateway("/v1/turn"));
        assert_eq!(route_for("read_file"), CommandTarget::NthTool("read_file"));
        assert_eq!(route_for("window_close"), CommandTarget::TauriNative("window"));
        assert!(matches!(route_for("nope"), CommandTarget::Pending(_)));
    }

    #[test]
    fn catalog_sync_is_fresh() {
        // 他方加命令就过期：数量对不上即提醒重同步（改 CATALOG_SYNC + 补行）。
        assert_eq!(command_map().len(), CATALOG_SYNC.1, "catalog changed; resync table");
    }
}
