//! `nt_statusline` — 用户 shell 状态栏渲染管线（吸收 claude-code StatusLine）。
//!
//! 设计判据（claude-code `docs/features/status-line.mdx`）：
//! **语言无关 + 进程隔离 + Unix 管道**——neobot 把运行时状态打包成 JSON 经
//! stdin 喂给用户提供的 shell 命令，脚本 stdout 一行文本回显；脚本崩溃不影响
//! 主进程；超时/非 0/空输出按约定处理。
//!
//! ⭐ **三道安全网关**（claude-code `executeStatusLineCommand`）：
//! 1. 全局 hooks 关闭 ⇒ 直接返回；
//! 2. 未接受信任对话框 ⇒ 跳过（RCE 防护）；
//! 3. 非 managed settings 禁用 hooks 但 managed 未禁 ⇒ 只读 policySettings 源。
//! neobot 本地版：① 配置 `statusLine` 字段缺失 ⇒ 不跑；② `NEOBOT_TRUST_ACCEPTED`
//! 环境变量/`<data_dir>/.trust` 标记缺 ⇒ 跳过；③ 脚本超时/非 0/空输出按约定处理。
//!
//! 单飞语义：任何新触发 abort 上一次未完成的 shell（单进程），防堆积。
//! debounce 300ms 合并抖动事件（本模块只提供**渲染函数**，debounce 由调用方做）。

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// StatusLine 配置（对应 `~/.claude/settings.json` 的 `statusLine` 字段）。
#[derive(Debug, Clone, Default)]
pub struct StatusLineConfig {
    /// `"command"`（目前仅支持 command 型）。
    pub typ: String,
    /// shell 命令字符串（系统 shell 解释执行）。
    pub command: String,
    /// 定时刷新秒数；0/缺省 ⇒ 不定时。
    pub refresh_interval: u64,
    /// 左右 padding（Ink cell，neobot 文本模式下视作前缀空格数）。
    pub padding: usize,
}

/// 运行时状态（喂给脚本的 JSON 对象；字段对齐 claude-code
/// `buildStatusLineCommandInput`，但只取 neobot 实际有的）。
#[derive(Debug, Clone, Default)]
pub struct StatusLineInput {
    pub session_id: String,
    pub model_id: String,
    pub model_display_name: String,
    pub current_dir: String,
    pub project_dir: String,
    pub version: String,
    pub output_style: String,
    pub total_cost_usd: f64,
    pub total_duration_ms: u64,
    pub total_lines_added: u64,
    pub total_lines_removed: u64,
    pub total_input_tokens: u64,
    pub total_output_tokens: u64,
    pub context_window_size: u64,
}

impl StatusLineInput {
    /// 序列化为 JSON（手写，避免 serde 依赖；字段缺省给 null/0）。
    pub fn to_json(&self) -> String {
        format!(
            r#"{{"session_id":"{sid}","model":{{"id":"{mid}","display_name":"{mdn}"}},"workspace":{{"current_dir":"{cd}","project_dir":"{pd}","added_dirs":[]}},"version":"{ver}","output_style":{{"name":"{os}"}},"cost":{{"total_cost_usd":{cost},"total_duration_ms":{dur},"total_lines_added":{la},"total_lines_removed":{lr}}},"context_window":{{"total_input_tokens":{ti},"total_output_tokens":{to},"context_window_size":{cws},"current_usage":null,"used_percentage":null,"remaining_percentage":null}},"exceeds_200k_tokens":false}}"#,
            sid = json_escape(&self.session_id),
            mid = json_escape(&self.model_id),
            mdn = json_escape(&self.model_display_name),
            cd = json_escape(&self.current_dir),
            pd = json_escape(&self.project_dir),
            ver = json_escape(&self.version),
            os = json_escape(&self.output_style),
            cost = self.total_cost_usd,
            dur = self.total_duration_ms,
            la = self.total_lines_added,
            lr = self.total_lines_removed,
            ti = self.total_input_tokens,
            to = self.total_output_tokens,
            cws = self.context_window_size,
        )
    }
}

/// JSON 字符串转义（最小：反斜杠、双引号、换行）。
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// 信任标记文件路径（`<data_dir>/.trust`）。
pub fn trust_marker_path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join(".trust")
}

/// 是否接受信任（环境变量 `NEOBOT_TRUST_ACCEPTED=1` 或标记文件存在）。
pub fn trust_accepted(data_dir: &Path) -> bool {
    if std::env::var("NEOBOT_TRUST_ACCEPTED").ok().as_deref() == Some("1") {
        return true;
    }
    trust_marker_path(data_dir).exists()
}

/// 全局 hooks 是否关闭（`NEOBOT_DISABLE_HOOKS=1` 或 `NEOBOT_DISABLE_ALL_HOOKS=1`）。
pub fn hooks_disabled() -> bool {
    std::env::var("NEOBOT_DISABLE_HOOKS").ok().as_deref() == Some("1")
        || std::env::var("NEOBOT_DISABLE_ALL_HOOKS").ok().as_deref() == Some("1")
}

/// 渲染结果。
#[derive(Debug, Clone)]
pub enum StatusLineOutcome {
    /// 显示文本（已 trim + 多行拼接）。
    Display(String),
    /// 脚本退出 0 但 stdout 为空 ⇒ 清空。
    Clear,
    /// 非 0 / 超时 / 被取消 / 安全网关拦截 ⇒ 忽略，保留上次内容。
    Ignore(String),
}

/// 执行用户 statusLine 脚本（单飞语义由调用方保证；本函数只跑一次）。
///
/// 超时默认 5000ms（对齐 claude-code `executeStatusLineCommand` 默认）。
pub fn render_status_line(cfg: &StatusLineConfig, input: &StatusLineInput, data_dir: &Path) -> StatusLineOutcome {
    // 安全网关 1：配置缺失 / 非 command 型 ⇒ 不跑。
    if cfg.typ != "command" || cfg.command.trim().is_empty() {
        return StatusLineOutcome::Ignore("no statusLine command configured".to_owned());
    }
    // 安全网关 2：全局 hooks 关闭。
    if hooks_disabled() {
        return StatusLineOutcome::Ignore("hooks disabled".to_owned());
    }
    // 安全网关 3：未接受信任 ⇒ 跳过（RCE 防护）。
    if !trust_accepted(data_dir) {
        return StatusLineOutcome::Ignore("trust not accepted".to_owned());
    }

    // 拉起 shell，stdin 喂 JSON，stdout 读一行/多行。
    let mut child = match Command::new("sh")
        .arg("-c")
        .arg(&cfg.command)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return StatusLineOutcome::Ignore(format!("spawn failed: {e}")),
    };

    // 写 JSON stdin（失败不炸，尽力）。
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.to_json().as_bytes());
        let _ = stdin.flush();
    }

    // 等待（超时 5000ms）。单飞由调用方保证，这里只做同步 wait_timeout。
    let timeout = Duration::from_millis(5000);
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                // 读 stdout。
                let mut stdout = String::new();
                if let Some(mut out) = child.stdout.take() {
                    use std::io::Read;
                    let _ = out.read_to_string(&mut stdout);
                }
                if !status.success() {
                    return StatusLineOutcome::Ignore(format!("exit {}", status.code().unwrap_or(-1)));
                }
                // 按约定：trim + 按 \n 拆行 + 空行丢弃 + 重新拼接。
                let lines: Vec<&str> = stdout.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
                if lines.is_empty() {
                    return StatusLineOutcome::Clear;
                }
                let text = lines.join("\n");
                // padding：前缀空格。
                let padded = if cfg.padding > 0 {
                    format!("{}{}", " ".repeat(cfg.padding), text)
                } else {
                    text
                };
                return StatusLineOutcome::Display(padded);
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    return StatusLineOutcome::Ignore("timeout".to_owned());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return StatusLineOutcome::Ignore(format!("wait failed: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_escape_handles_special_chars() {
        assert_eq!(json_escape("a\\b\"c\nd"), "a\\\\b\\\"c\\nd");
    }

    #[test]
    fn status_line_input_to_json_roundtrips_basic() {
        let input = StatusLineInput {
            session_id: "s1".to_owned(),
            model_id: "claude-sonnet".to_owned(),
            model_display_name: "Sonnet".to_owned(),
            current_dir: "/tmp".to_owned(),
            project_dir: "/proj".to_owned(),
            version: "1.0".to_owned(),
            output_style: "default".to_owned(),
            total_cost_usd: 1.5,
            total_duration_ms: 1000,
            total_lines_added: 10,
            total_lines_removed: 2,
            total_input_tokens: 100,
            total_output_tokens: 50,
            context_window_size: 200000,
        };
        let json = input.to_json();
        assert!(json.contains("\"session_id\":\"s1\""));
        assert!(json.contains("\"model\":{\"id\":\"claude-sonnet\""));
        assert!(json.contains("\"total_cost_usd\":1.5"));
        // JSON 合法：能被 serde_json 解析（若可用）——这里只做基础断言。
    }

    #[test]
    fn no_command_returns_ignore() {
        let cfg = StatusLineConfig::default();
        let outcome = render_status_line(&cfg, &StatusLineInput::default(), std::path::Path::new("/tmp"));
        assert!(matches!(outcome, StatusLineOutcome::Ignore(_)));
    }

    #[test]
    fn hooks_disabled_returns_ignore() {
        std::env::set_var("NEOBOT_DISABLE_HOOKS", "1");
        let cfg = StatusLineConfig { typ: "command".to_owned(), command: "echo hi".to_owned(), ..Default::default() };
        let outcome = render_status_line(&cfg, &StatusLineInput::default(), std::path::Path::new("/tmp"));
        assert!(matches!(outcome, StatusLineOutcome::Ignore(_)));
        std::env::remove_var("NEOBOT_DISABLE_HOOKS");
    }

    #[test]
    fn trust_not_accepted_returns_ignore() {
        let dir = crate::nt_testutil::temp_dir("sl-trust");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::env::remove_var("NEOBOT_TRUST_ACCEPTED");
        let cfg = StatusLineConfig { typ: "command".to_owned(), command: "echo hi".to_owned(), ..Default::default() };
        let outcome = render_status_line(&cfg, &StatusLineInput::default(), &dir);
        assert!(matches!(outcome, StatusLineOutcome::Ignore(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn trusted_command_displays_stdout() {
        let dir = crate::nt_testutil::temp_dir("sl-ok");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join(".trust"), "").expect("trust");
        let cfg = StatusLineConfig { typ: "command".to_owned(), command: "printf 'hello world'".to_owned(), ..Default::default() };
        let outcome = render_status_line(&cfg, &StatusLineInput::default(), &dir);
        match outcome {
            StatusLineOutcome::Display(t) => assert_eq!(t, "hello world"),
            other => panic!("expected Display, got {:?}", other),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_stdout_clears() {
        let dir = crate::nt_testutil::temp_dir("sl-clear");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join(".trust"), "").expect("trust");
        let cfg = StatusLineConfig { typ: "command".to_owned(), command: "true".to_owned(), ..Default::default() };
        let outcome = render_status_line(&cfg, &StatusLineInput::default(), &dir);
        assert!(matches!(outcome, StatusLineOutcome::Clear));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nonzero_exit_ignored() {
        let dir = crate::nt_testutil::temp_dir("sl-fail");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join(".trust"), "").expect("trust");
        let cfg = StatusLineConfig { typ: "command".to_owned(), command: "exit 42".to_owned(), ..Default::default() };
        let outcome = render_status_line(&cfg, &StatusLineInput::default(), &dir);
        assert!(matches!(outcome, StatusLineOutcome::Ignore(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn multiline_output_joined() {
        let dir = crate::nt_testutil::temp_dir("sl-multi");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join(".trust"), "").expect("trust");
        let cfg = StatusLineConfig { typ: "command".to_owned(), command: "printf 'a\\nb\\n\\nc'".to_owned(), ..Default::default() };
        let outcome = render_status_line(&cfg, &StatusLineInput::default(), &dir);
        match outcome {
            StatusLineOutcome::Display(t) => assert_eq!(t, "a\nb\nc"),
            other => panic!("expected Display, got {:?}", other),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
