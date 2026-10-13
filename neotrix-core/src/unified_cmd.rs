//! 统一命令桥 (Unified Command Bridge)
//!
//! NoeCodex (Tauri) 命令系统的统一描述层:
//! - `CommandSpec` — 统一命令描述 (name/aliases/category/description/backend)
//! - `CommandBackend` — 命令归属 (仅 Tauri; Cli 变体已随 src/cli/commands 删除)
//! - `unified_catalog()` — 全量统一命令目录 (现等价于 Tauri 侧静态目录)
//!
//! src/cli/commands 删除后: 人类走 Tauri, agent 走 MCP/entry。
//! 历史注记 (D26-D30): CLI 75 命令与 NoeCodex 400+ 命令曾互不可达,
//! 本模块曾提供双向可寻址描述; CLI 侧移除后仅保留 Tauri 侧。

use serde::Serialize;

/// 命令归属后端 (CLI 侧已删除, 仅保留 Tauri)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CommandBackend {
    /// NoeCodex Tauri 后端 (generate_handler)
    Tauri,
}

/// 统一命令描述
#[derive(Debug, Clone, Serialize)]
pub struct CommandSpec {
    /// 命令名 (含斜杠, 如 /kb)
    pub name: String,
    /// 别名 (含斜杠, 如 /b)
    pub aliases: Vec<String>,
    /// 分类 (中文标签)
    pub category: String,
    /// 命令说明
    pub description: String,
    /// 归属后端
    pub backend: CommandBackend,
    /// 是否支持 --json 结构化输出
    pub json_support: bool,
    /// 是否为内部命令 (不在用户可见 catalog 中, 仅供 /chain 等编排内部调用)
    #[serde(default)]
    pub internal: bool,
}

/// NoeCodex 侧静态命令目录: 后端命令名 → 功能描述
/// 历史注记：曾与 src-tauri main.rs 的 generate_handler 列表对齐维护；
/// 该目录已随桌面端归档删除，现本清单即事实源（消费方：`nt-desktop validate/gen-client`）。
/// 此处是唯一静态清单。
pub fn tauri_catalog() -> Vec<CommandSpec> {
    use CommandBackend::Tauri;
    let mut v = Vec::new();
    let mut push = |name: &str, desc: &str| {
        v.push(CommandSpec {
            name: name.to_string(),
            aliases: Vec::new(),
            category: category_of(name).to_string(),
            description: desc.to_string(),
            backend: Tauri,
            json_support: true,
            internal: false,
        });
    };

    // ---- 会话 ----
    push("neocodex_create_session", "创建会话");
    push("neocodex_list_sessions", "列出会话");
    push("neocodex_get_session_messages", "读取会话消息");
    push("neocodex_switch_session", "切换会话");
    push("neocodex_rename_session", "重命名会话");
    push("neocodex_delete_session", "删除会话");
    push("neocodex_archive_session", "归档会话");
    push("neocodex_restore_session", "恢复归档会话");
    push("neocodex_list_archived", "列出归档会话");
    push("neocodex_compact_session", "压缩会话上下文");
    push("neocodex_export_session", "导出会话 (JSONL)");
    push("neocodex_checkpoint_list", "列出检查点");
    push("neocodex_checkpoint_restore", "恢复检查点");

    // ---- 主会话流 ----
    push("neocodex_send_message_stream", "流式发送消息 (SSE)");
    push("neocodex_stop_stream", "停止流式生成");
    push("neocodex_send_side_chat", "侧向对话 (Side Chat)");
    push("neocodex_get_side_chat", "读取侧向对话");
    push("neocodex_regenerate", "重新生成上一条回复");
    push("neocodex_edit_message", "编辑消息");
    push("neocodex_delete_message", "删除消息");
    push("neocodex_set_mode", "设置工作模式");
    push("neocodex_health_report", "健康报告");

    // ---- 项目 / 文件 ----
    push("project_list", "列出项目");
    push("project_create", "创建项目");
    push("detect_project", "探测项目类型");
    push("read_dir_recursive", "递归读取目录树");
    push("read_file", "读取文件");
    push("write_file", "写入文件");
    push("neocodex_search_files", "搜索文件");
    push("neocodex_get_diff", "获取 git diff");
    push("neocodex_apply_diff", "应用 diff");
    push("neocodex_git_status", "git 状态");
    push("neocodex_git_file_status", "文件 git 状态");
    push("neocodex_open_file", "在编辑器中打开文件");

    // ---- 推理 / 知识 ----
    push("agent_reason", "LLM 流式推理");
    push("brain_stats", "Brain 统计");
    push("absorb_source", "吸收知识源");
    push("search_knowledge", "语义搜索知识");
    push("kb_search", "KB FTS5 搜索");
    push("kb_get_node", "KB 节点详情");
    push("kb_get_related", "KB 关联节点");
    push("get_knowledge_graph", "知识图谱");
    push("get_knowledge_stats", "知识统计");

    // ---- 提供者 / MCP ----
    push("provider_status", "LLM 网关状态");
    push("save_provider_config", "保存 Provider 配置");
    push("test_provider", "测试 Provider");
    push("neocodex_mcp_register", "注册 MCP 服务器");
    push("neocodex_mcp_list", "列出 MCP 服务器");
    push("neocodex_mcp_tools", "列出 MCP 工具");

    // ---- 代理 / 自动化 ----
    push("cmd_agent_start", "启动 Agent");
    push("cmd_agent_stop", "停止 Agent");
    push("cmd_agent_status", "Agent 状态");
    // 自动化域高层入口 (对应 /chain 子命令, 内部 CRUD 隐藏)
    push(
        "automation.workflow",
        "工作流编排: 生成/创建/运行/调度 (内部 19 个 CRUD 命令)",
    );
    push(
        "automation.routine",
        "例行任务编排: 生成/创建/运行/云同步 (内部 14 个 CRUD 命令)",
    );
    push(
        "automation.loop",
        "循环调度编排: 创建/启用/执行/统计 (内部 13 个 CRUD 命令)",
    );
    push(
        "automation.background",
        "后台任务编排: 创建/暂停/恢复/运行/日志 (内部 7 个 CRUD 命令)",
    );
    push(
        "automation.coordinator",
        "协调器编排: 生成/列表/更新/策略 (内部 6 个 CRUD 命令)",
    );

    // ---- 审查 / 安全 ----
    push("cmd_diff_review", "静态审查 diff");
    push("security_scan_quick_check", "安全快速检查");
    push("gate_run_check", "提交门自检");
    push("undercover_status", "git 隐身状态");
    push("proxy_status", "代理池状态");

    // ---- 桌面 ----
    push("window_close", "关闭窗口");
    push("window_minimize", "最小化窗口");
    push("window_maximize", "最大化窗口");
    push("read_clipboard", "读取剪贴板");
    push("write_clipboard", "写入剪贴板");
    push("buddy_status", "AI 伙伴状态");
    push("memory_list", "记忆列表");
    push("insights_daily", "每日洞察");
    push("unified_session_list", "统一会话总览");

    v
}

/// 为静态 Tauri 目录提供粗粒度分类
fn category_of(name: &str) -> &'static str {
    if name.starts_with("neocodex_") {
        if name.contains("session") || name.contains("checkpoint") || name.contains("archive") {
            return "会话管理";
        }
        if name.contains("diff")
            || name.contains("file")
            || name.contains("project")
            || name.contains("git")
        {
            return "项目文件";
        }
        if name.contains("mcp") || name.contains("provider") {
            return "提供者/MCP";
        }
        if name.contains("stream") || name.contains("mode") || name.contains("health") {
            return "主会话";
        }
        return "NeoCodex";
    }
    if name.starts_with("kb_") || name.starts_with("get_knowledge") || name.contains("knowledge") {
        return "知识记忆";
    }
    if name.starts_with("proxy") {
        return "网络代理";
    }
    if name.starts_with("security") || name.starts_with("gate") || name.starts_with("undercover") {
        return "安全治理";
    }
    if name.contains("window") || name.contains("clipboard") {
        return "桌面";
    }
    if name.starts_with("automation.") {
        return "自动化";
    }
    if name.contains("agent")
        || name.contains("coordinator")
        || name.contains("background")
        || name.contains("routines")
        || name.contains("loop")
        || name.contains("workflow")
    {
        return "自动化";
    }
    if name.contains("memory") || name.contains("insight") {
        return "知识记忆";
    }
    if name.contains("buddy") || name.contains("dream") {
        return "AI 伙伴";
    }
    if name.contains("review") {
        return "审查";
    }
    "系统"
}

/// 全量统一命令目录 (现仅 Tauri 侧; CLI 侧已随 src/cli/commands 删除)
pub fn unified_catalog() -> Vec<CommandSpec> {
    tauri_catalog()
}

/// 校验命令目录（mygo `bind` 的 panic 点 → Err 清单）。
///
/// mygo 侧：服务名非标识符 / 重名绑定 / 保留前缀，全部 panic。
/// 本侧：目录是静态清单，校验以"错误表"形式返回（空 = 通过，fail-closed：
/// 调用方必须检查非空，否则不得继续生成/注册）。
/// 标识符口径复用正典 `nt_desktop_shell::is_identifier`（⛔ 不另立同名函数，
/// 见 `RUST-STANDARDS.md §17` 同名污染教训）；点分名（如 `automation.workflow`）
/// 逐段校验。
pub fn validate_specs(specs: &[CommandSpec]) -> Vec<String> {
    use crate::l1_action::nt_io::nt_io_plugin::nt_desktop_shell::is_identifier;
    use std::collections::HashSet;
    let mut errors = Vec::new();
    let mut seen = HashSet::new();
    for s in specs {
        if s.name.is_empty() {
            errors.push("command with empty name".to_string());
            continue;
        }
        if !s.name.split('.').all(|seg| is_identifier(seg)) {
            errors.push(format!("command {:?} is not a valid identifier path", s.name));
        }
        if !seen.insert(s.name.clone()) {
            errors.push(format!("command {:?} is bound twice", s.name));
        }
        if s.category.is_empty() {
            errors.push(format!("command {:?} has empty category", s.name));
        }
        if s.description.is_empty() {
            errors.push(format!("command {:?} has empty description", s.name));
        }
    }
    errors
}

/// 校验生产目录（`tauri_catalog` 的常驻门）。
pub fn validate_catalog() -> Vec<String> {
    validate_specs(&tauri_catalog())
}

/// 由目录渲染 TS 客户端（mygo `GenerateTypeScript` 的对应物）。
///
/// - `internal=true` 的命令不进客户端（mygo 内部服务 `internal=true` 跳过生成，同语义）；
/// - 点分名（`automation.workflow`）的导出标识符把 `.` 换成 `_`，`invoke` 仍用原名
///  （映射关系写进文件头注释，不静默改名）；
/// - 调用约定：Tauri v2 `invoke`（`@tauri-apps/api/core`），参数透传。
pub fn render_ts_client(specs: &[CommandSpec]) -> String {
    let mut out = String::from("// generated by unified_cmd::render_ts_client; do not edit\n");
    out.push_str("// call convention: invoke(\"<command>\", ...args) from '@tauri-apps/api/core'\n");
    out.push_str("// dotted names (automation.workflow) export as automation_workflow; invoke keeps the original\n");
    let mut sorted: Vec<&CommandSpec> = specs.iter().filter(|s| !s.internal).collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    for s in sorted {
        let ident = s.name.replace('.', "_");
        out.push_str(&format!(
            "// [{}] {}\nexport const {ident} = (...args: unknown[]) => invoke({:?}, ...args);\n",
            s.category, s.description, s.name
        ));
    }
    out
}

/// 按后端过滤目录
pub fn catalog_by_backend(backend: CommandBackend) -> Vec<CommandSpec> {
    unified_catalog()
        .into_iter()
        .filter(|s| s.backend == backend)
        .collect()
}

/// 仅用户可见命令 (过滤 internal=true)
pub fn public_catalog() -> Vec<CommandSpec> {
    unified_catalog()
        .into_iter()
        .filter(|s| !s.internal)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_side_removed_by_design() {
        // src/cli/commands 已删除: 统一目录恒等于 Tauri 侧, 无 CLI 条目。
        let all = unified_catalog();
        assert!(!all.is_empty(), "tauri catalog 不应为空");
        assert!(
            all.iter().all(|s| s.backend == CommandBackend::Tauri),
            "CLI 删除后目录应仅含 Tauri 条目"
        );
        assert_eq!(all.len(), tauri_catalog().len());
    }

    #[test]
    fn test_tauri_catalog_nonempty() {
        let specs = tauri_catalog();
        // 5 automation entry points + other commands
        assert!(
            specs.len() >= 40,
            "tauri catalog too small: {}",
            specs.len()
        );
        assert!(specs.iter().any(|s| s.name == "neocodex_create_session"));
        // Verify automation entry points exist
        assert!(specs.iter().any(|s| s.name == "automation.workflow"));
        assert!(specs.iter().any(|s| s.name == "automation.routine"));
        assert!(specs.iter().any(|s| s.name == "automation.loop"));
        assert!(specs.iter().any(|s| s.name == "automation.background"));
        assert!(specs.iter().any(|s| s.name == "automation.coordinator"));
    }

    #[test]
    fn test_unified_catalog_is_tauri_only() {
        let all = unified_catalog();
        assert!(all.iter().any(|s| s.backend == CommandBackend::Tauri));
    }

    #[test]
    fn test_catalog_by_backend_filters() {
        let tauri_only = catalog_by_backend(CommandBackend::Tauri);
        assert!(!tauri_only.is_empty());
        assert!(tauri_only
            .iter()
            .all(|s| s.backend == CommandBackend::Tauri));
    }

    /// 生产目录常驻门：当前 `tauri_catalog` 必须零校验错误。
    /// 未来加命令时重名/空描述/非法名会直接红（mygo `bind` panic 点的 Err 形态）。
    #[test]
    fn test_validate_catalog_is_clean() {
        let errors = validate_catalog();
        assert!(errors.is_empty(), "catalog 校验失败: {errors:?}");
    }

    /// 门本身必须能红：四类坏规约逐条覆盖（不依赖变异探针）。
    #[test]
    fn test_validate_specs_rejects_bad_entries() {
        let mk = |name: &str| CommandSpec {
            name: name.to_string(),
            aliases: Vec::new(),
            category: "测试".to_string(),
            description: "d".to_string(),
            backend: CommandBackend::Tauri,
            json_support: true,
            internal: false,
        };
        // 重名
        let errs = validate_specs(&[mk("a"), mk("a")]);
        assert!(errs.iter().any(|e| e.contains("twice")), "{errs:?}");
        // 非法标识符段
        let errs = validate_specs(&[mk("9bad")]);
        assert!(errs.iter().any(|e| e.contains("valid identifier")), "{errs:?}");
        // 空分类/空描述
        let mut bad = mk("ok_name");
        bad.category.clear();
        bad.description.clear();
        let errs = validate_specs(&[bad]);
        assert_eq!(errs.len(), 2, "{errs:?}");
        // 点分名逐段校验：段合法即过
        assert!(validate_specs(&[mk("automation.workflow")]).is_empty());
    }

    /// UI 书写面回归哨兵（mygo `modules.go` 对位）：窗口/剪贴板命令不得静默丢失。
    /// 其余 mygo 模块（tray/通知/全局快捷键/对话框/电源/深链/单实例/更新器）暂无对位，
    /// ⛔ 记为未知，不硬编（缺口见 `ABSORPTION-MYGO-2026-10-13.md` §7）。
    #[test]
    fn test_desktop_window_commands_present() {
        let names: std::collections::HashSet<String> =
            tauri_catalog().into_iter().map(|s| s.name).collect();
        for cmd in [
            "window_close",
            "window_minimize",
            "window_maximize",
            "read_clipboard",
            "write_clipboard",
        ] {
            assert!(names.contains(cmd), "桌面命令缺失: {cmd}");
        }
    }

    /// 渲染门：invoke 用原名、点分名导出映射、internal 被过滤。
    #[test]
    fn test_render_ts_client_convention() {
        let client = render_ts_client(&tauri_catalog());
        assert!(client.contains("invoke(\"window_close\""));
        assert!(client.contains("automation_workflow"));
        assert!(client.contains("invoke(\"automation.workflow\""));
        let mut hidden = tauri_catalog().into_iter().next().unwrap();
        hidden.internal = true;
        let hidden_name = hidden.name.clone();
        let client2 = render_ts_client(&[hidden]);
        assert!(
            !client2.contains(&format!("invoke({hidden_name:?}")),
            "internal 命令不得进客户端"
        );
    }
}
