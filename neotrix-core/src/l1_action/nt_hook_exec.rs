//! # nt_hook_exec —— neocode hooks 执行器（P0-1 v2，三型投递）
//!
//! 设计：`DESIGN-NEOCODE-HOOKS-ENGINE-2026-10-16.md` §D8。
//!
//! ## 职责
//!
//! - [`run_hook`]：按 [`HookDelivery`] 三型 dispatch（command/http/mcp_tool），
//!   决策解析三型共用（stdout／body／result 文本**首行** JSON；0 字节＝`Silent`；
//!   >64KiB 截断后解析；上游决策双形状兼容＝§D8.12）。
//! - [`fire_hooks`]：一组 spec 的顺序发射——managed-only 信任门、`if` 求值、
//!   超时（`effective_timeout_ms`；SessionEnd 共享预算 deadline 摊余）、
//!   SessionStart-at-launch 跳 mcp、async（仅 SessionStart 兑现后台跑）、
//!   记账行 [`HookFireRow`] 收集、deny 短断（仅 PreToolUse／UserPromptSubmit
//!   具阻断语义，见 §D8.2 矩阵）。
//!
//! ## 为什么在 lib（而不是 bin）
//!
//! TUI 四事件（SessionStart/End、UserPromptSubmit、Stop）发生在
//! `l1_action::nt_tui_app` 环内 ⇒ 执行器必须可自 lib 调用；bin 与 TUI 共用同一实现
//! （禁双实现）。前端 PreToolUse 三门站点（`bin/nt_neocode.rs`）改调本模块。
//!
//! ## 边界
//!
//! - **不打印**：notes/rows 交调用方呈现（TUI 占屏时 epxlint 会毁画面）。
//! - **不取时钟**：记账行 `ts_ms` 由调用方喂（纯可测）。
//! - MCP 注册表基（`<dir>/mcp.json`）由调用方注入（测试喂临时目录，
//!   不碰真 `$HOME`）；缺省助手上 [`default_mcp_data_dir`]。
//! - `#![forbid(unsafe_code)]` 全仓律；生产段无 `unwrap/expect/panic`。

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStderr, Stdio};
use std::time::{Duration, Instant};

use nt_neocode_rules::{
    effective_timeout_ms, event_has_tool_context, event_timeout_cap_ms, interpolate_env_vars,
    interpolate_tool_input, session_start_launch_skips_mcp, AsyncMode, FireVerdict, HookDecision,
    HookDelivery, HookEvent, HookFireRow, HookHandlerSpec,
};

use crate::nt_mcp_stdio_session::{load_mcp_servers, McpStdioSession};

/// 单次 handler 执行的结果（决策＋结论＋诊断行）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookRun {
    /// 决策（解析失败/失败/超时 = `Silent`，v1 同律：沉默≠批准）。
    pub decision: HookDecision,
    /// 结论（记账行用；区分 Silent/Failed/Timeout）。
    pub verdict: FireVerdict,
    /// 诊断行（失败/超时/坏输出；调用方决定打印；None＝无噪声）。
    pub note: Option<String>,
}

/// `if` 求值的工具上下文（仅 Pre/PostToolUse 有）。
#[derive(Clone, Copy, Debug)]
pub struct HookToolCtx<'a> {
    pub tool: &'a str,
    pub tool_args: &'a str,
}

/// 发射环境（记账时钟＋MCP 注册表基）。
#[derive(Debug)]
pub struct HookFireEnv<'a> {
    /// MCP 注册表基（`<dir>/mcp.json` 所在；与 neocode.toml 同基）。
    pub mcp_data_dir: &'a Path,
    /// 墙钟毫秒（记账行；调用方喂）。
    pub now_ms: u64,
}

/// deny 指认（阻断类事件由调用方转成用户可见拒绝）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookDeny {
    /// `{matcher}@{cmd0|url|server:tool}`。
    pub handler_id: String,
    pub reason: String,
}

/// 一次 `fire_hooks` 的产出（全部纯数据；呈现归调用方）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FireOutcome {
    /// 记账行（含跳过类；顺序＝发射序）。
    pub rows: Vec<HookFireRow>,
    /// 人读注记（managed 跳过／mcp launch 跳过／共享预算耗尽／失败诊断）。
    pub notes: Vec<String>,
    /// 首个 deny（无 deny＝None；阻断语义见 [`fire_hooks`] 文档）。
    pub denied: Option<HookDeny>,
}

/// 缺省 MCP 注册表基（`~/.config/neotrix`，与 neocode.toml 同基；§D8.5）。
pub fn default_mcp_data_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".config")
        .join("neotrix")
}

/// 墙钟毫秒（记账行 ts；失败回 0，不 panic）——bin／TUI 共用单源。
pub fn now_unix_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// requirements 文件路径（`~/.config/neotrix/requirements.toml`——与
/// `neocode` bin `default_requirements_path` 同源）。
pub fn default_requirements_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".config")
        .join("neotrix")
        .join("requirements.toml")
}

/// 托管令生效值（requirements 侧读取；缺文件即 false）——与 `neocode` bin
/// `managed_only_effective` 同语义（bin 侧已改为委派本函数；TUI 宿主 ntcode
/// 同读，单源防漂移）。
pub fn managed_only_from_requirements() -> bool {
    let req_set = std::fs::read_to_string(default_requirements_path())
        .map(|t| nt_neocode_rules::parse_requirements_flag(&t))
        .unwrap_or(false);
    nt_neocode_rules::managed_hooks_only_effective(req_set, false)
}

/// 记账行 handler 指认：`{matcher}@{cmd0|url|server:tool}`。
pub fn handler_id(spec: &HookHandlerSpec) -> String {
    let at = match &spec.delivery {
        HookDelivery::Command(argv) => argv.first().map(String::as_str).unwrap_or("?").to_string(),
        HookDelivery::Http { url, .. } => url.clone(),
        HookDelivery::McpTool { server, tool, .. } => format!("{server}:{tool}"),
    };
    format!("{}@{at}", spec.matcher)
}

/// 记账行是否属「已执行」（呈现政策：跳过类由 notes 承载；SkippedIf 静默）。
///
/// 单一呈现政策放 lib，bin/TUI 共用，防两处漂移。
pub fn row_visible(verdict: FireVerdict) -> bool {
    matches!(
        verdict,
        FireVerdict::Allow
            | FireVerdict::Deny
            | FireVerdict::Silent
            | FireVerdict::Failed
            | FireVerdict::Timeout
            | FireVerdict::Launched
    )
}

/// 记账行的一行人读形态（调用方原样打印/入实录）。
pub fn row_line(row: &HookFireRow) -> String {
    format!(
        "hook: {}/{} {} {}ms",
        row.event.name(),
        row.handler_id,
        row.verdict.as_str(),
        row.dur_ms
    )
}

/// 三型 dispatch 执行一次（阻塞；超时上限 `timeout_ms`）。
///
/// - command：argv 直调（无 shell 层），stdin 传事件 JSON，stdout 首行解析；exit 2⇒deny（§D8.12）；
/// - http：POST 事件 JSON（`Content-Type: application/json`；**不跟重定向**）；
/// - mcp_tool：`<mcp_data_dir>/mcp.json` 按名解析 server，`McpStdioSession` 调工具
///   （args＝`input_json` 对象并入 `hook_event`）。
pub fn run_hook(
    delivery: &HookDelivery,
    event_json: &str,
    timeout_ms: u64,
    mcp_data_dir: &Path,
) -> HookRun {
    match delivery {
        HookDelivery::Command(argv) => run_hook_command(argv, event_json, timeout_ms),
        HookDelivery::Http {
            url,
            headers,
            allowed_env_vars,
        } => run_hook_http(url, headers, allowed_env_vars, event_json, timeout_ms),
        HookDelivery::McpTool {
            server,
            tool,
            input_json,
        } => run_hook_mcp(server, tool, input_json, event_json, timeout_ms, mcp_data_dir),
    }
}

/// 决策解析（command stdout／http body／mcp 文本共用）：
/// 取**首行** trim；空＝`Silent`。接受两形状——本仓 `{decision:"allow"|"deny",reason?}`
/// 与上游（§D8.12 兼容臂）`hookSpecificOutput.permissionDecision`（allow/deny；
/// ask/defer 未支持⇒按无裁决注记）／顶层 `"decision":"block"`＋`reason`；
/// **deny 优先**（上游 precedence deny＞defer＞ask＞allow）。
/// 未知/坏＝`Silent`＋Failed 结论（v1 语义：坏输出按无裁决继续）。
fn decision_from_bytes(buf: &[u8]) -> HookRun {
    let text = String::from_utf8_lossy(buf);
    let first = text.lines().next().unwrap_or("").trim();
    if first.is_empty() {
        return HookRun {
            decision: HookDecision::Silent,
            verdict: FireVerdict::Silent,
            note: None,
        };
    }
    let v = match serde_json::from_str::<serde_json::Value>(first) {
        Ok(v) => v,
        Err(e) => {
            return HookRun {
                decision: HookDecision::Silent,
                verdict: FireVerdict::Failed,
                note: Some(format!("neocode hook：输出非 JSON，按无裁决继续（{e}）")),
            }
        }
    };
    let dec = v.get("decision").and_then(|d| d.as_str());
    let pd = v
        .get("hookSpecificOutput")
        .and_then(|h| h.get("permissionDecision"))
        .and_then(|d| d.as_str());
    if dec == Some("deny") || dec == Some("block") || pd == Some("deny") {
        let reason = if pd == Some("deny") {
            v.get("hookSpecificOutput")
                .and_then(|h| h.get("permissionDecisionReason"))
                .and_then(|r| r.as_str())
                .unwrap_or("hook denied")
                .to_string()
        } else {
            v.get("reason")
                .and_then(|r| r.as_str())
                .unwrap_or("hook denied")
                .to_string()
        };
        return HookRun {
            decision: HookDecision::Deny { reason },
            verdict: FireVerdict::Deny,
            note: None,
        };
    }
    if let Some(p) = pd {
        if p == "ask" || p == "defer" {
            return HookRun {
                decision: HookDecision::Silent,
                verdict: FireVerdict::Failed,
                note: Some(format!(
                    "neocode hook：上游 permissionDecision={p} 未支持，按无裁决继续"
                )),
            };
        }
    }
    if dec == Some("allow") || pd == Some("allow") {
        return HookRun {
            decision: HookDecision::Allow,
            verdict: FireVerdict::Allow,
            note: None,
        };
    }
    HookRun {
        decision: HookDecision::Silent,
        verdict: FireVerdict::Failed,
        note: Some(format!(
            "neocode hook：未知 decision {:?}，按无裁决继续",
            dec.or(pd)
        )),
    }
}

/// 失败形态统一构造（决策恒 `Silent`：OnFailure::Continue 缺省律，v1 同）。
fn failed(note: String) -> HookRun {
    HookRun {
        decision: HookDecision::Silent,
        verdict: FireVerdict::Failed,
        note: Some(note),
    }
}

fn timed_out(note: String) -> HookRun {
    HookRun {
        decision: HookDecision::Silent,
        verdict: FireVerdict::Timeout,
        note: Some(note),
    }
}

/// stderr 首非空行（§D8.12 exit 2 兼容臂的 reason 源；全空＝缺省文案）。
fn stderr_first_line(err: Option<&mut ChildStderr>) -> String {
    let mut buf = Vec::new();
    if let Some(e) = err {
        let _ = e.take(8192).read_to_end(&mut buf);
    }
    String::from_utf8_lossy(&buf)
        .lines()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
        .unwrap_or_else(|| "hook 以 exit 2 阻断（无 stderr 文案）".to_string())
}

/// command 型（v1 `run_hook_command` 迁移；结论细化 Failed/Timeout。
/// §D8.12 兼容臂：exit 2＝上游「阻断」⇒ `Deny`（stderr 首非空行作 reason）；
/// 其余非零：stdout 显式决策照裁决（上游「fields alone decide」），否则无裁决 failed）。
fn run_hook_command(cmd: &[String], event_json: &str, timeout_ms: u64) -> HookRun {
    if cmd.is_empty() {
        return HookRun {
            decision: HookDecision::Silent,
            verdict: FireVerdict::Silent,
            note: None,
        };
    }
    let mut child = match std::process::Command::new(&cmd[0])
        .args(&cmd[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return failed(format!("neocode hook：启动失败 {}：{e}", cmd[0])),
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(event_json.as_bytes());
    }
    let mut out_taken = child.stdout.take();
    let mut err_taken = child.stderr.take();
    // 标准库无 wait_timeout（零新增依赖）：5ms 步进轮询，超时即 kill。
    let start = Instant::now();
    let timeout = Duration::from_millis(timeout_ms);
    let status = loop {
        match child.try_wait() {
            Err(e) => {
                let _ = child.kill();
                return failed(format!("neocode hook：等待失败 {}：{e}", cmd[0]));
            }
            Ok(Some(s)) => break s,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return timed_out(format!(
                        "neocode hook：超时 {timeout_ms}ms，已 kill {}",
                        cmd[0]
                    ));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    };
    if status.code() == Some(2) {
        // §D8.12 兼容臂：exit 2＝上游「阻断」⇒ Deny（stderr 首非空行作 reason；
        // 上游：JSON 仍读但不可覆写阻断——本仓决策面下不读等价）。
        return HookRun {
            decision: HookDecision::Deny {
                reason: stderr_first_line(err_taken.as_mut()),
            },
            verdict: FireVerdict::Deny,
            note: None,
        };
    }
    let mut buf = Vec::new();
    if let Some(ref mut out) = out_taken {
        let _ = out.take(65536).read_to_end(&mut buf);
    }
    if !status.success() {
        // 上游律：非零（非 2）退出且 stdout 为显式决策 ⇒ 字段裁决（exit code 被忽略）。
        let parsed = decision_from_bytes(&buf);
        if parsed.decision != HookDecision::Silent {
            return parsed;
        }
        return failed(format!(
            "neocode hook：非零退出 {}（{status}），按无裁决继续",
            cmd[0]
        ));
    }
    decision_from_bytes(&buf)
}

/// http 型（§D8.4）：POST 事件 JSON；2xx body 按决策解析；非 2xx/网络错＝失败；
/// **不跟重定向**（`Policy::none()`，防越权跳转）；body 上限 64KiB 同律。
/// http 型（§D8.4）：请求头值支持 `${VAR}` 插值（v2.1；变量须在
/// `allowed_env_vars` 声明，未声明／未设置＝失败路径 fail-closed）。
fn run_hook_http(
    url: &str,
    headers: &[(String, String)],
    allowed_env_vars: &[String],
    event_json: &str,
    timeout_ms: u64,
) -> HookRun {
    let client = match reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_millis(timeout_ms))
        .build()
    {
        Ok(c) => c,
        Err(e) => return failed(format!("neocode hook：HTTP 客户端构建失败：{e}")),
    };
    let mut req = client
        .post(url)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(event_json.to_string());
    for (k, v) in headers {
        let v = match interpolate_env_vars(v, allowed_env_vars, |n| std::env::var(n).ok()) {
            Ok(s) => s,
            Err(e) => return failed(format!("neocode hook：HTTP header `{k}` 插值失败：{e}")),
        };
        req = req.header(k.as_str(), v.as_str());
    }
    match req.send() {
        Ok(mut resp) if resp.status().is_success() => {
            let mut buf = Vec::new();
            if let Err(e) = resp.by_ref().take(65536).read_to_end(&mut buf) {
                return failed(format!("neocode hook：HTTP 读体失败 {url}：{e}"));
            }
            decision_from_bytes(&buf)
        }
        Ok(resp) => failed(format!(
            "neocode hook：HTTP {}（非 2xx），按无裁决继续 {url}",
            resp.status()
        )),
        Err(e) => failed(format!("neocode hook：HTTP 发送失败 {url}：{e}")),
    }
}

/// C4b（§D8.13）：`input_json` 树内逐字符串代换 `${tool_input.<key>}`（源＝事件
/// payload 的 `tool_input` 对象；规则单源＝`nt_neocode_rules::interpolate_tool_input`）。
/// 任一记号失败即 Err ⇒ 调用方拒发（fail-closed：不留字面量、不静默空串）。
/// 子集与语义（单级键／不重扫替换文本／非本前缀 `${…}` 原文保留）见规则侧头注。
fn substitute_tool_input_args(
    v: &mut serde_json::Value,
    ev: &serde_json::Value,
) -> Result<(), String> {
    match v {
        serde_json::Value::String(s) => {
            let new = interpolate_tool_input(s, |k| {
                ev.get("tool_input")
                    .and_then(|t| t.get(k))
                    .and_then(|x| x.as_str())
                    .map(str::to_string)
            })?;
            *s = new;
            Ok(())
        }
        serde_json::Value::Array(items) => items
            .iter_mut()
            .try_for_each(|it| substitute_tool_input_args(it, ev)),
        serde_json::Value::Object(map) => map
            .values_mut()
            .try_for_each(|it| substitute_tool_input_args(it, ev)),
        _ => Ok(()),
    }
}

/// mcp_tool 型（§D8.5）：注册表按名解析（未登记＝失败，fail-closed 不猜）；
/// args＝`input_json`（须为对象）并入顶层 `hook_event`；结果文本按决策解析；
/// `is_error=true`＝失败路径。
fn run_hook_mcp(
    server: &str,
    tool: &str,
    input_json: &Option<String>,
    event_json: &str,
    timeout_ms: u64,
    data_dir: &Path,
) -> HookRun {
    let servers = match load_mcp_servers(data_dir) {
        Ok(s) => s,
        Err(e) => {
            return failed(format!(
                "neocode hook：mcp.json 读取失败（{}）：{e}",
                data_dir.display()
            ))
        }
    };
    let Some(spec) = servers.iter().find(|s| s.name == server) else {
        return failed(format!(
            "neocode hook：mcp server {server} 未登记（{}/mcp.json）",
            data_dir.display()
        ));
    };
    let mut args: serde_json::Value = match input_json {
        None => serde_json::json!({}),
        Some(s) => match serde_json::from_str::<serde_json::Value>(s) {
            Ok(v @ serde_json::Value::Object(_)) => v,
            Ok(_) => return failed("neocode hook：input_json 非对象，拒发".to_string()),
            Err(e) => return failed(format!("neocode hook：input_json 非 JSON：{e}")),
        },
    };
    let ev: serde_json::Value =
        serde_json::from_str(event_json).unwrap_or_else(|_| serde_json::json!(event_json));
    // C4b（§D8.13）：代换在 `hook_event` 注入**之前**、只作用于 input_json 值
    // （`hook_event` 恒为事件原文）；失败＝拒发（fail-closed，不落字面量）。
    if let Err(e) = substitute_tool_input_args(&mut args, &ev) {
        return failed(format!("neocode hook：{e}"));
    }
    if let Some(obj) = args.as_object_mut() {
        obj.insert("hook_event".to_string(), ev);
    }
    let session = McpStdioSession::new(spec.command.clone(), spec.args.clone())
        .with_timeout_ms(timeout_ms);
    match session.call_tool(tool, &args) {
        Ok(r) if !r.is_error => decision_from_bytes(r.text.as_bytes()),
        Ok(r) => failed(format!(
            "neocode hook：mcp {server}:{tool} is_error：{}",
            r.text.lines().next().unwrap_or("").trim()
        )),
        Err(e) => failed(format!("neocode hook：mcp {server}:{tool} 调用失败：{e}")),
    }
}

/// 一组 handler 顺序发射（P0-1 v2 核心；行为表见 §D8.2/§D8.6）。
///
/// 顺序语义：
/// 1. managed-only：整组跳过＋note（v1 同律：配置文件即非托管源）；
/// 2. `if`：仅带工具上下文事件（Pre/PostToolUse）且喂了 [`HookToolCtx`] 才求值——
///    其余情形该 handler 不跑（SkippedIf 行，静默；fail-closed，装载期已注记）；
/// 3. SessionStart + mcp 型 + `session_start_launch_skips_mcp()`：跳过＋note；
/// 4. async（仅 SessionStart 兑现）：后台线程发射，行只记 `Launched`（不等待）；
/// 5. 超时＝`min(spec.timeout_ms, effective_timeout_ms(kind, event))`；
///    SessionEnd 走**共享预算**（`event_timeout_cap_ms` deadline 摊余，耗尽即跳）；
/// 6. deny：PreToolUse／UserPromptSubmit 短断（denied 上抛，调用方转拒绝文案）；
///    其余事件 deny 仅记行（advisory）。
///
/// `event_json` 由调用方按事件构造（payload 形状见 §D8.6）。
pub fn fire_hooks(
    specs: &[HookHandlerSpec],
    event: HookEvent,
    managed_only: bool,
    tool: Option<HookToolCtx<'_>>,
    event_json: &str,
    env: &HookFireEnv<'_>,
) -> FireOutcome {
    let mut out = FireOutcome::default();
    let deny_stops = matches!(event, HookEvent::PreToolUse | HookEvent::UserPromptSubmit);
    let shared_deadline = if event == HookEvent::SessionEnd {
        event_timeout_cap_ms(event).map(|cap| Instant::now() + Duration::from_millis(cap))
    } else {
        None
    };
    for spec in specs {
        let hid = handler_id(spec);
        let row = |dur_ms: u64, verdict: FireVerdict| HookFireRow {
            ts_ms: env.now_ms,
            event,
            handler_id: hid.clone(),
            kind: spec.delivery.kind(),
            dur_ms,
            verdict,
        };
        if managed_only {
            out.notes.push(format!(
                "  note         hook 跳过 {}（managed-only 托管令下非托管源不跑）",
                spec.matcher
            ));
            out.rows.push(row(0, FireVerdict::SkippedManaged));
            continue;
        }
        if let Some(rule) = &spec.if_rule {
            let matched = match tool {
                Some(ctx) if event_has_tool_context(event) => {
                    rule.matches(ctx.tool, ctx.tool_args)
                }
                _ => false,
            };
            if !matched {
                out.rows.push(row(0, FireVerdict::SkippedIf));
                continue;
            }
        }
        if event == HookEvent::SessionStart
            && matches!(spec.delivery, HookDelivery::McpTool { .. })
            && session_start_launch_skips_mcp()
        {
            out.notes.push(format!(
                "  note         SessionStart 跳过 mcp 型 {}（launch 无 MCP 上下文）",
                spec.matcher
            ));
            out.rows.push(row(0, FireVerdict::SkippedMcpLaunch));
            continue;
        }
        let base = spec
            .timeout_ms
            .unwrap_or(u64::MAX)
            .min(effective_timeout_ms(spec.delivery.kind(), event));
        let timeout = match shared_deadline {
            Some(deadline) => {
                let remain = deadline.saturating_duration_since(Instant::now());
                base.min(remain.as_millis() as u64)
            }
            None => base,
        };
        if shared_deadline.is_some() && timeout == 0 {
            out.notes.push(format!(
                "  note         SessionEnd 共享预算耗尽，跳过 {}（1.5s 上限）",
                spec.matcher
            ));
            out.rows.push(row(0, FireVerdict::Timeout));
            continue;
        }
        if spec.async_mode == AsyncMode::Async && event == HookEvent::SessionStart {
            let delivery = spec.delivery.clone();
            let ej = event_json.to_string();
            let dir = env.mcp_data_dir.to_path_buf();
            std::thread::spawn(move || {
                let _ = run_hook(&delivery, &ej, timeout, &dir);
            });
            out.rows.push(row(0, FireVerdict::Launched));
            continue;
        }
        let started = Instant::now();
        let run = run_hook(&spec.delivery, event_json, timeout, env.mcp_data_dir);
        let dur_ms = started.elapsed().as_millis() as u64;
        if let Some(n) = &run.note {
            out.notes.push(n.clone());
        }
        out.rows.push(row(dur_ms, run.verdict));
        if let HookDecision::Deny { reason } = run.decision {
            if out.denied.is_none() {
                out.denied = Some(HookDeny {
                    handler_id: hid,
                    reason,
                });
            }
            if deny_stops {
                break;
            }
        }
    }
    out
}

// ============================================================================
// 测试（真进程/假服务器；不碰真 $HOME）
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn tmp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "nt_hook_exec_test_{}_{}_{}_{name}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
            SEQ.fetch_add(1, Ordering::SeqCst),
        ));
        std::fs::create_dir_all(&d).expect("tmp dir");
        d
    }

    fn spec_cmd(event: HookEvent, argv: &[&str]) -> HookHandlerSpec {
        HookHandlerSpec {
            event,
            matcher: "*".to_string(),
            if_rule: None,
            delivery: HookDelivery::Command(argv.iter().map(|s| s.to_string()).collect()),
            timeout_ms: None,
            async_mode: AsyncMode::Sync,
        }
    }

    fn env_at(dir: &Path) -> HookFireEnv<'_> {
        HookFireEnv {
            mcp_data_dir: dir,
            now_ms: 1_700_000_000_000,
        }
    }

    fn run_cmd(event_json: &str, argv: &[&str], timeout_ms: u64) -> HookRun {
        let dir = tmp_dir("cmd");
        run_hook(
            &HookDelivery::Command(argv.iter().map(|s| s.to_string()).collect()),
            event_json,
            timeout_ms,
            &dir,
        )
    }

    // ---- command 型 ----

    #[test]
    fn command_parses_deny_allow_and_silent() {
        let deny = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"decision":"deny","reason":"nope"}'"#,
            ],
            2000,
        );
        assert_eq!(
            deny.decision,
            HookDecision::Deny {
                reason: "nope".to_string()
            }
        );
        assert_eq!(deny.verdict, FireVerdict::Deny);
        let allow = run_cmd(
            "{}",
            &["/bin/sh", "-c", r#"printf '%s\n' '{"decision":"allow"}'"#],
            2000,
        );
        assert_eq!(allow.decision, HookDecision::Allow);
        assert_eq!(allow.verdict, FireVerdict::Allow);
        let silent = run_cmd("{}", &["/bin/echo", ""], 2000);
        assert_eq!(silent.decision, HookDecision::Silent);
        assert_eq!(silent.verdict, FireVerdict::Silent);
        assert!(silent.note.is_none(), "静默无噪声");
    }

    #[test]
    fn command_failure_and_timeout_verdicts() {
        let bad_exit = run_cmd("{}", &["/bin/sh", "-c", "exit 1"], 2000);
        assert_eq!(bad_exit.decision, HookDecision::Silent, "失败＝无裁决");
        assert_eq!(bad_exit.verdict, FireVerdict::Failed);
        assert!(bad_exit.note.as_deref().unwrap_or("").contains("非零退出"));
        let bad_json = run_cmd("{}", &["/bin/echo", "not-json"], 2000);
        assert_eq!(bad_json.verdict, FireVerdict::Failed, "坏输出=Faild 结论");
        let to = run_cmd("{}", &["/bin/sleep", "5"], 120);
        assert_eq!(to.verdict, FireVerdict::Timeout);
        assert!(to.note.as_deref().unwrap_or("").contains("超时"));
    }

    // ---- 上游兼容臂（exit 2／决策双形状，§D8.12）----

    #[test]
    fn command_exit2_maps_to_deny_with_stderr_reason() {
        let d = run_cmd(
            "{}",
            &["/bin/sh", "-c", "echo blocked-by-t2 >&2; exit 2"],
            2000,
        );
        assert_eq!(
            d.decision,
            HookDecision::Deny {
                reason: "blocked-by-t2".to_string()
            }
        );
        assert_eq!(d.verdict, FireVerdict::Deny);
    }

    #[test]
    fn command_exit2_maps_to_deny_default_reason() {
        let d = run_cmd("{}", &["/bin/sh", "-c", "exit 2"], 2000);
        assert_eq!(d.verdict, FireVerdict::Deny);
        match d.decision {
            HookDecision::Deny { reason } => {
                assert!(reason.contains("exit 2"), "缺省文案应含 exit 2：{reason}")
            }
            other => panic!("exit 2 应映射 Deny，得 {other:?}"),
        }
    }

    #[test]
    fn command_upstream_pretooluse_shape_parsed() {
        let deny = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"no-cc"}}'"#,
            ],
            2000,
        );
        assert_eq!(
            deny.decision,
            HookDecision::Deny {
                reason: "no-cc".to_string()
            }
        );
        assert_eq!(deny.verdict, FireVerdict::Deny);
        let allow = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow"}}'"#,
            ],
            2000,
        );
        assert_eq!(allow.decision, HookDecision::Allow);
        assert_eq!(allow.verdict, FireVerdict::Allow);
    }

    #[test]
    fn command_upstream_block_shape_parsed() {
        let d = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"decision":"block","reason":"stop-it"}'"#,
            ],
            2000,
        );
        assert_eq!(
            d.decision,
            HookDecision::Deny {
                reason: "stop-it".to_string()
            }
        );
        assert_eq!(d.verdict, FireVerdict::Deny);
    }

    #[test]
    fn command_upstream_ask_defer_unsupported() {
        let ask = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"hookSpecificOutput":{"permissionDecision":"ask","permissionDecisionReason":"pls"}}'"#,
            ],
            2000,
        );
        assert_eq!(ask.decision, HookDecision::Silent);
        assert_eq!(ask.verdict, FireVerdict::Failed);
        assert!(
            ask.note.as_deref().unwrap_or("").contains("未支持"),
            "ask 应注记未支持：{:?}",
            ask.note
        );
        let defer = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"hookSpecificOutput":{"permissionDecision":"defer"}}'"#,
            ],
            2000,
        );
        assert_eq!(defer.verdict, FireVerdict::Failed);
        assert!(
            defer.note.as_deref().unwrap_or("").contains("未支持"),
            "defer 应注记未支持：{:?}",
            defer.note
        );
    }

    /// deny 优先合并（上游 precedence deny＞…＞allow）：同帧 allow＋pd deny ⇒ Deny。
    #[test]
    fn command_deny_priority_across_shapes() {
        let d = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"decision":"allow","hookSpecificOutput":{"permissionDecision":"deny","permissionDecisionReason":"d2"}}'"#,
            ],
            2000,
        );
        assert_eq!(
            d.decision,
            HookDecision::Deny {
                reason: "d2".to_string()
            }
        );
        assert_eq!(d.verdict, FireVerdict::Deny);
    }

    /// 上游「fields alone decide」：非 0 非 2 退出＋显式决策 JSON ⇒ 照裁决。
    #[test]
    fn command_exit1_with_deny_json_still_denies() {
        let d = run_cmd(
            "{}",
            &[
                "/bin/sh",
                "-c",
                r#"printf '%s\n' '{"decision":"deny","reason":"r1"}'; exit 1"#,
            ],
            2000,
        );
        assert_eq!(
            d.decision,
            HookDecision::Deny {
                reason: "r1".to_string()
            }
        );
        assert_eq!(d.verdict, FireVerdict::Deny);
    }

    // ---- http 型 ----

    fn http_resp(status: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    /// 起一个只服务一次请求的假 HTTP 服务器，返回端口与 join 句柄。
    fn serve_once(resp: String) -> (u16, std::thread::JoinHandle<()>) {
        let l = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = l.local_addr().expect("addr").port();
        let h = std::thread::spawn(move || {
            if let Ok((mut sock, _)) = l.accept() {
                let mut buf = [0u8; 8192];
                let _ = sock.read(&mut buf);
                let _ = sock.write_all(resp.as_bytes());
            }
        });
        (port, h)
    }

    fn run_http(url: &str, timeout_ms: u64) -> HookRun {
        let dir = tmp_dir("http");
        run_hook(
            &HookDelivery::Http {
                url: url.to_string(),
                headers: vec![],
                allowed_env_vars: vec![],
            },
            r#"{"event":"PostToolUse","tool":"Run"}"#,
            timeout_ms,
            &dir,
        )
    }

    #[test]
    fn http_2xx_body_parsed_as_decision() {
        // ★ 变异探针：摘 body 解析（恒 Silent）⇒ 本测红。
        let (port, h) = serve_once(http_resp("200 OK", r#"{"decision":"deny","reason":"h"}"#));
        let r = run_http(&format!("http://127.0.0.1:{port}/x"), 3000);
        assert_eq!(
            r.decision,
            HookDecision::Deny {
                reason: "h".to_string()
            }
        );
        assert_eq!(r.verdict, FireVerdict::Deny);
        let _ = h.join();
        let (port2, h2) = serve_once(http_resp("200 OK", ""));
        let r2 = run_http(&format!("http://127.0.0.1:{port2}/x"), 3000);
        assert_eq!(r2.decision, HookDecision::Silent, "空 body＝Silent");
        assert_eq!(r2.verdict, FireVerdict::Silent);
        let _ = h2.join();
    }

    #[test]
    fn http_non_2xx_is_failure() {
        // ★ 变异探针：非 2xx 改判成功 ⇒ 本测红。
        let (port, h) = serve_once(http_resp("500 Internal Server Error", "boom"));
        let r = run_http(&format!("http://127.0.0.1:{port}/x"), 3000);
        assert_eq!(r.decision, HookDecision::Silent);
        assert_eq!(r.verdict, FireVerdict::Failed);
        let _ = h.join();
    }

    #[test]
    fn http_does_not_follow_redirect() {
        // ★ 变异探针：改回默认重定向策略 ⇒ 302 被跟随 ⇒ sink 收到连接 ⇒ 本测红。
        let sink = TcpListener::bind("127.0.0.1:0").expect("bind");
        let sink_port = sink.local_addr().expect("addr").port();
        sink.set_nonblocking(true).expect("nonblocking");
        let resp = format!(
            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{sink_port}/next\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let (port, h) = serve_once(resp);
        let r = run_http(&format!("http://127.0.0.1:{port}/x"), 3000);
        assert_eq!(r.verdict, FireVerdict::Failed, "302 即非 2xx ⇒ 失败路径");
        let _ = h.join();
        std::thread::sleep(Duration::from_millis(250));
        let followed = match sink.accept() {
            Ok(_) => true,
            Err(_) => false,
        };
        assert!(!followed, "重定向不得被跟随（sink 不应收到连接）");
    }

    /// 同 [`serve_once`]，但把收到的请求原文回传（头断言用）。
    fn serve_once_capture(resp: String) -> (u16, std::thread::JoinHandle<String>) {
        let l = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = l.local_addr().expect("addr").port();
        let h = std::thread::spawn(move || {
            let mut out = String::new();
            if let Ok((mut sock, _)) = l.accept() {
                let mut buf = [0u8; 8192];
                if let Ok(n) = sock.read(&mut buf) {
                    out = String::from_utf8_lossy(&buf[..n]).into_owned();
                }
                let _ = sock.write_all(resp.as_bytes());
            }
            out
        });
        (port, h)
    }

    #[test]
    fn http_header_env_interpolation_and_fail_closed() {
        // ★ 变异探针：插值改恒传原样／白名单校验摘除 ⇒ 本测红。
        let home = std::env::var("HOME").expect("HOME 须在测试环境存在");
        let dir = tmp_dir("http_env");
        let (port, h) = serve_once_capture(http_resp("200 OK", ""));
        let r = run_hook(
            &HookDelivery::Http {
                url: format!("http://127.0.0.1:{port}/x"),
                headers: vec![("X-Home".to_string(), "at ${HOME}".to_string())],
                allowed_env_vars: vec!["HOME".to_string()],
            },
            r#"{"event":"PostToolUse"}"#,
            3000,
            &dir,
        );
        let req = h.join().expect("join");
        assert_eq!(r.verdict, FireVerdict::Silent, "空 body＝Silent：{r:?}");
        let low = req.to_lowercase();
        assert!(
            low.contains(&format!("x-home: at {}", home.to_lowercase())),
            "请求头上须见插值结果（非字面量）：{req}"
        );
        // 未声明：拒（先于发送）。
        let r2 = run_hook(
            &HookDelivery::Http {
                url: "http://127.0.0.1:9/x".to_string(),
                headers: vec![("A".to_string(), "${PATH}".to_string())],
                allowed_env_vars: vec![],
            },
            "{}",
            300,
            &dir,
        );
        assert_eq!(r2.verdict, FireVerdict::Failed);
        assert!(
            r2.note
                .as_deref()
                .unwrap_or("")
                .contains("未在 allowed_env_vars"),
            "{r2:?}"
        );
        // 声明但环境无值：拒。
        let r3 = run_hook(
            &HookDelivery::Http {
                url: "http://127.0.0.1:9/x".to_string(),
                headers: vec![("A".to_string(), "${NEOTRIX_T14_UNSET}".to_string())],
                allowed_env_vars: vec!["NEOTRIX_T14_UNSET".to_string()],
            },
            "{}",
            300,
            &dir,
        );
        assert_eq!(r3.verdict, FireVerdict::Failed);
        assert!(
            r3.note.as_deref().unwrap_or("").contains("未设置"),
            "{r3:?}"
        );
    }

    // ---- mcp 型 ----

    const FAKE_MCP: &str = r#"#!/usr/bin/env bash
# 伪造 MCP stdio 服务器（hooks 版）：initialize → tools/call。
while IFS= read -r line; do
  case "$line" in
    *'"method":"initialize"'*)
      printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2024-11-05","capabilities":{},"serverInfo":{"name":"fake","version":"0"}}}'
      ;;
    *'"method":"tools/call"'*)
      # 收到的原始请求行落盘（$0＝本脚本路径）——测试据此断言「参数精确送达」；
      # 应答仍是静态 allow（decision 解析对 allow 丢弃 reason，见 decision_from_bytes）。
      printf '%s\n' "$line" >> "$(dirname "$0")/received.jsonl"
      printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"{\"decision\":\"allow\",\"reason\":\"args-echo\"}"}],"isError":false}}'
      ;;
  esac
done
"#;

    fn write_mcp_json(dir: &Path, servers: &str) {
        std::fs::write(
            dir.join("mcp.json"),
            format!("{{\"servers\":[{servers}]}}"),
        )
        .expect("write mcp.json");
    }

    fn bash_path() -> String {
        if Path::new("/bin/bash").is_file() {
            "/bin/bash".to_string()
        } else {
            "bash".to_string()
        }
    }

    fn write_fake_script(dir: &Path) -> String {
        let p = dir.join("fake-mcp.sh");
        std::fs::write(&p, FAKE_MCP).expect("write script");
        p.to_string_lossy().to_string()
    }

    fn run_mcp(delivery: &HookDelivery, dir: &Path, timeout_ms: u64) -> HookRun {
        run_hook(delivery, r#"{"event":"SessionEnd"}"#, timeout_ms, dir)
    }

    #[test]
    fn mcp_resolves_server_by_name_and_injects_event() {
        // ★ 变异探针：改为取首条 server ⇒ 双 server 测红（names 不同）。
        let dir = tmp_dir("mcp");
        let script = write_fake_script(&dir);
        write_mcp_json(
            &dir,
            &format!(
                r#"{{"name":"other","command":"/bin/false"}},{{"name":"ops","command":"{}","args":["{}"]}}"#,
                bash_path(),
                script
            ),
        );
        let r = run_mcp(
            &HookDelivery::McpTool {
                server: "ops".to_string(),
                tool: "notify".to_string(),
                input_json: Some(r#"{"level":"info"}"#.to_string()),
            },
            &dir,
            5000,
        );
        assert_eq!(
            r.decision,
            HookDecision::Allow,
            "按名解析到 ops（而非首条 other）：{r:?}"
        );
        // 线上取证（假 MCP 落盘的原始请求行）：钉「参数精确送达」＝
        // tool 名 ＋ arguments（input_json ∪ 注入的 hook_event）全对象逐字段。
        let raw = std::fs::read_to_string(dir.join("received.jsonl"))
            .expect("假 MCP 应留下 tools/call 请求记录");
        let call = raw
            .lines()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .find(|v| v["method"] == "tools/call")
            .expect("落盘记录应含 tools/call 帧");
        assert_eq!(call["params"]["name"], "notify", "tool 名应精确送达：{call}");
        assert_eq!(
            call["params"]["arguments"],
            serde_json::json!({"level": "info", "hook_event": {"event": "SessionEnd"}}),
            "arguments 应＝input_json∪hook_event 全对象：{call}"
        );
    }

    #[test]
    fn mcp_unknown_server_fails_closed() {
        // ★ 变异探针：未登记名改猜/回退默认 ⇒ 本测红。
        let dir = tmp_dir("mcp_unknown");
        let script = write_fake_script(&dir);
        write_mcp_json(
            &dir,
            &format!(
                r#"{{"name":"ops","command":"{}","args":["{}"]}}"#,
                bash_path(),
                script
            ),
        );
        let r = run_mcp(
            &HookDelivery::McpTool {
                server: "nope".to_string(),
                tool: "notify".to_string(),
                input_json: None,
            },
            &dir,
            5000,
        );
        assert_eq!(r.verdict, FireVerdict::Failed);
        assert!(r.note.as_deref().unwrap_or("").contains("未登记"));
    }

    #[test]
    fn mcp_input_json_must_be_object() {
        let dir = tmp_dir("mcp_badjson");
        let script = write_fake_script(&dir);
        write_mcp_json(
            &dir,
            &format!(
                r#"{{"name":"ops","command":"{}","args":["{}"]}}"#,
                bash_path(),
                script
            ),
        );
        let bad = run_mcp(
            &HookDelivery::McpTool {
                server: "ops".to_string(),
                tool: "t".to_string(),
                input_json: Some("[1,2]".to_string()),
            },
            &dir,
            5000,
        );
        assert_eq!(bad.verdict, FireVerdict::Failed, "非对象拒发");
    }

    #[test]
    fn mcp_tool_input_substitution_reaches_args_and_fails_closed() {
        // C4b（§D8.13）：`${tool_input.<key>}` → payload tool_input 值（含嵌套）；
        // fail-closed 四态（缺键／未闭合／坏键／事件无 tool_input）＝拒发。
        // ★ 变异探针：fail-closed 改空串 ⇒ 本测红；删对象递归 ⇒ 嵌套断言红。
        let dir = tmp_dir("mcp_subst");
        let script = write_fake_script(&dir);
        write_mcp_json(
            &dir,
            &format!(
                r#"{{"name":"ops","command":"{}","args":["{}"]}}"#,
                bash_path(),
                script
            ),
        );
        let delivery = |input: &str| HookDelivery::McpTool {
            server: "ops".to_string(),
            tool: "notify".to_string(),
            input_json: Some(input.to_string()),
        };
        let event = r#"{"event":"PreToolUse","tool":"Run","tool_input":{"goal":"do X"}}"#;
        let ok = run_hook(
            &delivery(
                r#"{"text":"goal=${tool_input.goal}","nested":{"deep":"${tool_input.goal}!"}}"#,
            ),
            event,
            5000,
            &dir,
        );
        assert_eq!(ok.verdict, FireVerdict::Allow, "{ok:?}");
        let raw = std::fs::read_to_string(dir.join("received.jsonl")).expect("应发送");
        let call = raw
            .lines()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .find(|v| v["method"] == "tools/call")
            .expect("应有 tools/call 帧");
        assert_eq!(call["params"]["arguments"]["text"], "goal=do X", "{call}");
        assert_eq!(
            call["params"]["arguments"]["nested"]["deep"], "do X!",
            "嵌套对象内记号也须代换：{call}"
        );
        // fail-closed 四态：拒发（无新帧）＋Failed 注记。
        for (input, ev, want) in [
            (r#"{"t":"${tool_input.nope}"}"#, event, "插值失败"),
            (r#"{"t":"${tool_input.goal"}"#, event, "未闭合"),
            (r#"{"t":"${tool_input.a.b}"}"#, event, "非法"),
            (
                r#"{"t":"${tool_input.goal}"}"#,
                r#"{"event":"PreToolUse"}"#,
                "插值失败",
            ),
        ] {
            let r = run_hook(&delivery(input), ev, 5000, &dir);
            assert_eq!(r.verdict, FireVerdict::Failed, "{input} 须拒发：{r:?}");
            assert!(
                r.note.as_deref().unwrap_or("").contains(want),
                "{input} 注记应含 {want}：{r:?}"
            );
        }
        let raw2 = std::fs::read_to_string(dir.join("received.jsonl")).unwrap_or_default();
        assert_eq!(
            raw2.lines()
                .filter(|l| l.contains("\"method\":\"tools/call\""))
                .count(),
            1,
            "fail-closed 不得发送：{raw2}"
        );
    }

    // ---- fire_hooks 语义 ----

    #[test]
    fn fire_deny_stops_and_reports_handler_id() {
        // ★ 变异探针：去掉 deny 短断 ⇒ rows 变 2 条本测红。
        let dir = tmp_dir("fire_deny");
        let specs = vec![
            spec_cmd(
                HookEvent::PreToolUse,
                &[
                    "/bin/sh",
                    "-c",
                    r#"printf '%s\n' '{"decision":"deny","reason":"r1"}'"#,
                ],
            ),
            spec_cmd(HookEvent::PreToolUse, &["/bin/echo", ""]),
        ];
        let out = fire_hooks(
            &specs,
            HookEvent::PreToolUse,
            false,
            Some(HookToolCtx {
                tool: "Exec",
                tool_args: "ls",
            }),
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows.len(), 1, "deny 短断");
        let d = out.denied.expect("deny 上抛");
        assert!(d.handler_id.starts_with("*@/bin/sh"), "id：{}", d.handler_id);
        assert_eq!(d.reason, "r1");
        assert_eq!(out.rows[0].verdict, FireVerdict::Deny);
        assert_eq!(out.rows[0].event, HookEvent::PreToolUse);
    }

    #[test]
    fn fire_advisory_deny_does_not_stop() {
        // ★ 变异探针：把短断扩到所有事件 ⇒ rows 变 1 条本测红（Stop 为 advisory）。
        let dir = tmp_dir("fire_advisory");
        let specs = vec![
            spec_cmd(
                HookEvent::Stop,
                &[
                    "/bin/sh",
                    "-c",
                    r#"printf '%s\n' '{"decision":"deny","reason":"r"}'"#,
                ],
            ),
            spec_cmd(HookEvent::Stop, &["/bin/echo", ""]),
        ];
        let out = fire_hooks(&specs, HookEvent::Stop, false, None, "{}", &env_at(&dir));
        assert_eq!(out.rows.len(), 2, "advisory deny 不短断");
        assert!(out.denied.is_some(), "deny 仍记账");
    }

    #[test]
    fn fire_managed_only_skips_with_note() {
        // ★ 变异探针：managed_only 不跳过 ⇒ rows verdict 非 SkippedManaged 本测红。
        let dir = tmp_dir("fire_managed");
        let specs = vec![spec_cmd(HookEvent::PreToolUse, &["/bin/echo", ""])];
        let out = fire_hooks(
            &specs,
            HookEvent::PreToolUse,
            true,
            Some(HookToolCtx {
                tool: "Exec",
                tool_args: "",
            }),
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows[0].verdict, FireVerdict::SkippedManaged);
        assert!(out.notes[0].contains("managed-only"));
        assert!(out.denied.is_none());
    }

    #[test]
    fn fire_if_rule_only_with_tool_context() {
        // ★ `if` 语义：PreToolUse 有 ctx 时求值（不命中＝SkippedIf 静默）；
        // Stop 配 if（无工具上下文）＝不跑（fail-closed）。
        let dir = tmp_dir("fire_if");
        let mk = |event: HookEvent, hit: bool| {
            let mut s = spec_cmd(
                event,
                &[
                    "/bin/sh",
                    "-c",
                    if hit {
                        r#"printf '%s\n' '{"decision":"allow"}'"#
                    } else {
                        "exit 9"
                    },
                ],
            );
            s.if_rule = Some(nt_neocode_rules::IfRule {
                tool: "Exec".into(),
                args_glob: Some("git *".into()),
            });
            s
        };
        // ctx 不命中 ⇒ SkippedIf（且命令根本没跑：hit=false 的 exit 9 也不见 Failed）。
        let out = fire_hooks(
            &[mk(HookEvent::PreToolUse, false)],
            HookEvent::PreToolUse,
            false,
            Some(HookToolCtx {
                tool: "Exec",
                tool_args: "ls",
            }),
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out.rows[0].verdict, FireVerdict::SkippedIf);
        // ctx 命中 ⇒ 真跑。
        let out2 = fire_hooks(
            &[mk(HookEvent::PreToolUse, true)],
            HookEvent::PreToolUse,
            false,
            Some(HookToolCtx {
                tool: "Exec",
                tool_args: "git status",
            }),
            "{}",
            &env_at(&dir),
        );
        assert_eq!(out2.rows[0].verdict, FireVerdict::Allow);
        // 无工具上下文事件配 if ⇒ 不跑。
        let out3 = fire_hooks(&[mk(HookEvent::Stop, true)], HookEvent::Stop, false, None, "{}", &env_at(&dir));
        assert_eq!(out3.rows[0].verdict, FireVerdict::SkippedIf);
    }

    #[test]
    fn fire_session_start_skips_mcp_launch() {
        // ★ 变异探针：不跳 ⇒ 未登记 server 会走 Failed 而非 SkippedMcpLaunch 本测红。
        let dir = tmp_dir("fire_launch");
        let mut s = spec_cmd(HookEvent::SessionStart, &["/bin/echo", ""]);
        s.delivery = HookDelivery::McpTool {
            server: "ghost".to_string(),
            tool: "t".to_string(),
            input_json: None,
        };
        let out = fire_hooks(&[s], HookEvent::SessionStart, false, None, "{}", &env_at(&dir));
        assert_eq!(out.rows[0].verdict, FireVerdict::SkippedMcpLaunch);
        assert!(out.notes[0].contains("launch 无 MCP 上下文"));
    }

    #[test]
    fn fire_session_end_shared_budget() {
        // ★ 变异探针：改共享预算为逐条全额 ⇒ 第二条会跑完（Silent）本测红。
        let dir = tmp_dir("fire_budget");
        let specs = vec![
            spec_cmd(HookEvent::SessionEnd, &["/bin/sleep", "1"]),
            spec_cmd(HookEvent::SessionEnd, &["/bin/sleep", "1"]),
        ];
        let started = Instant::now();
        let out = fire_hooks(&specs, HookEvent::SessionEnd, false, None, "{}", &env_at(&dir));
        let elapsed = started.elapsed();
        assert_eq!(out.rows.len(), 2);
        assert_eq!(out.rows[0].verdict, FireVerdict::Silent, "第一条应跑完");
        assert_eq!(
            out.rows[1].verdict,
            FireVerdict::Timeout,
            "共享 1.5s：第二条只剩约 0.5s 被 kill"
        );
        assert!(
            out.rows[1].dur_ms < 800,
            "第二条耗时应≈剩余量而非全额（dur={}ms）",
            out.rows[1].dur_ms
        );
        assert!(elapsed < Duration::from_millis(1900), "共享窗内收束");
    }

    #[test]
    fn fire_session_start_async_does_not_block() {
        // ★ 变异探针：async 改同步 ⇒ 本测 elapsed 爆表红。
        let dir = tmp_dir("fire_async");
        let mut s = spec_cmd(HookEvent::SessionStart, &["/bin/sleep", "2"]);
        s.async_mode = AsyncMode::Async;
        let started = Instant::now();
        let out = fire_hooks(&[s], HookEvent::SessionStart, false, None, "{}", &env_at(&dir));
        let elapsed = started.elapsed();
        assert_eq!(out.rows[0].verdict, FireVerdict::Launched);
        assert!(elapsed < Duration::from_millis(500), "async 不挡：{elapsed:?}");
    }

    #[test]
    fn handler_id_and_row_line_shapes() {
        let mut s = spec_cmd(HookEvent::PreToolUse, &["/bin/a", "--x"]);
        assert_eq!(handler_id(&s), "*@/bin/a");
        s.delivery = HookDelivery::Http {
            url: "http://h/x".to_string(),
            headers: vec![],
            allowed_env_vars: vec![],
        };
        assert_eq!(handler_id(&s), "*@http://h/x");
        s.delivery = HookDelivery::McpTool {
            server: "s".to_string(),
            tool: "t".to_string(),
            input_json: None,
        };
        assert_eq!(handler_id(&s), "*@s:t");
        let row = HookFireRow {
            ts_ms: 1,
            event: HookEvent::Stop,
            handler_id: "*@/bin/a".to_string(),
            kind: nt_neocode_rules::HandlerKind::Command,
            dur_ms: 7,
            verdict: FireVerdict::Allow,
        };
        assert_eq!(row_line(&row), "hook: Stop/*@/bin/a allow 7ms");
        // 呈现政策钉死：跳过类走 notes，SkippedIf 静默。
        for v in [
            FireVerdict::Allow,
            FireVerdict::Deny,
            FireVerdict::Silent,
            FireVerdict::Failed,
            FireVerdict::Timeout,
            FireVerdict::Launched,
        ] {
            assert!(row_visible(v), "{v:?} 应可见");
        }
        for v in [
            FireVerdict::SkippedManaged,
            FireVerdict::SkippedIf,
            FireVerdict::SkippedMcpLaunch,
        ] {
            assert!(!row_visible(v), "{v:?} 不应可见（notes/静默承载）");
        }
    }
}
