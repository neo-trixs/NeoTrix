//! # nt_model_cli — 模型 CLI 问答桥（资源适配器）
//!
//! NeoTrix 自己的 CLI 终端没有独立模型配额，本模块把外部模型 CLI
//! （默认 `opencode run`，headless；任何同形 CLI 均可替换）包成晶体的
//! 同步 `NtLlmAsk`。外部项目永远只是可替换资源：类型名不带外部标签，
//! 命令/模型/后缀全是构造参数。
//!
//! ```text
//! NtCrystalTaskLoop ──▶ NtModelCliAsk::ask(prompt)
//!                          │  <cmd> run [--dir W] [-m M] [--log-level ERROR] <prompt>
//!                          ▼
//!                       stdout（trim 后）→ NtLlmReply { text, 结构置信度, model }
//! ```
//!
//! ## 设计要点
//! - 每次问答都是无状态单次 `run`（不接长会话），上下文膨胀由晶体侧
//!   的预算/剪枝管，不在外部会话里堆历史。
//! - 超时可杀：轮询 `try_wait`，超时 `kill`，不留僵尸进程。
//! - 可测性：`argv_template` 允许测试期替换命令（`/bin/echo` 验证透传，
//!   `/bin/sh` 验证超时，`/nonexistent` 验证失败路径）。
//!
//! # Safety
//! - 只用 `std::process`，无 shell 拼接（prompt 整体作单个 argv 传参），
//!   无 unsafe (R-P1)；生产代码无 `unwrap/expect/panic`。

// 2026-10-03 跨域错位收敛：原先直取 `crate::l5_cognition::nt_crystal_core::…`
// （L1 越过 L2–L4），且本行在 3 个文件里逐字节重复。现经 **L1 自己的 facade** 转出
// —— `AGENTS.md` §4.2：「改跨层引用唯一合法通道是消费方自己那层的 facade」。
use crate::l1_action::nt_action_facade::{NtLlmAsk, NtLlmReply, NtTaskFusionError};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

/// 借模型问答桥。
pub struct NtModelCliAsk {
    command: String,
    /// 显式 argv 模板（测试/特殊调用用）；`None` = 标准 opencode run 构造。
    /// 模板 + prompt（单个 argv 追加）即完整命令。
    argv_template: Option<Vec<String>>,
    model: Option<String>,
    /// 按 domain 选模型的映射表：domain → 模型名（如 "pay" → "deepseek-coder"）。
    /// 匹配时优先命中 domain，其次落回全局 `model`，再落回 CLI 默认。
    /// 这是"晶核主导，模型按需调用"的调度入口。
    domain_models: HashMap<String, String>,
    /// 模型上下文窗口大小（字符数，估算口径：CJK 1 字 1 token，ASCII 4 字符 1 token）。
    /// `Some(n)` 时 `max_prompt_chars` 自动按 `input_ratio` 计算，预留剩余给模型输出；
    /// `None` 时沿用显式设置的 `max_prompt_chars`（默认 12_000）。
    context_window: Option<usize>,
    /// 输入占上下文窗口的比例（0.0..=1.0），其余留给模型输出。默认 0.75。
    input_ratio: f64,
    workdir: Option<PathBuf>,
    timeout: Duration,
    max_prompt_chars: usize,
    base_confidence: f64,
}

impl NtModelCliAsk {
    pub fn new() -> Self {
        Self {
            command: "opencode".to_string(),
            argv_template: None,
            model: None,
            domain_models: HashMap::new(),
            context_window: None,
            input_ratio: 0.75,
            workdir: None,
            timeout: Duration::from_secs(300),
            max_prompt_chars: 12_000,
            base_confidence: 0.65,
        }
    }

    pub fn with_command(mut self, command: impl Into<String>) -> Self {
        self.command = command.into();
        self
    }

    pub fn with_argv_template(mut self, template: Vec<String>) -> Self {
        self.argv_template = Some(template);
        self
    }

    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// 注册 domain → 模型名映射（多次调用可注册多个 domain）。
    pub fn with_domain_model(mut self, domain: impl Into<String>, model: impl Into<String>) -> Self {
        self.domain_models.insert(domain.into(), model.into());
        self
    }

    /// 设置模型上下文窗口大小，并自动按 `input_ratio` 计算 `max_prompt_chars`。
    /// 预留 (1 - input_ratio) 给模型输出，避免输入撑爆窗口导致截断或溢出。
    pub fn with_context_window(mut self, window_chars: usize, input_ratio: Option<f64>) -> Self {
        self.context_window = Some(window_chars);
        if let Some(r) = input_ratio {
            self.input_ratio = r.clamp(0.1, 0.95);
        }
        self.max_prompt_chars = (window_chars as f64 * self.input_ratio) as usize;
        self
    }

    pub fn with_workdir(mut self, dir: PathBuf) -> Self {
        self.workdir = Some(dir);
        self
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn with_base_confidence(mut self, confidence: f64) -> Self {
        self.base_confidence = confidence.clamp(0.0, 1.0);
        self
    }

    pub fn model_name(&self) -> String {
        self.model
            .clone()
            .unwrap_or_else(|| "opencode-default".to_string())
    }

    /// 给定 domain 选模型：domain_models 命中 > 全局 model > 无（CLI 默认）。
    pub fn model_for_domain(&self, domain: &str) -> Option<String> {
        self.domain_models
            .get(domain)
            .cloned()
            .or_else(|| self.model.clone())
    }

    fn prompt_clipped(&self, prompt: &str) -> String {
        if prompt.chars().count() <= self.max_prompt_chars {
            return prompt.to_string();
        }
        let t: String = prompt.chars().take(self.max_prompt_chars).collect();
        format!("{t}\n…[prompt clipped to {} chars]", self.max_prompt_chars)
    }

    /// 组装完整 argv（含 prompt 作最后一个参数），使用 `self.model`。
    fn build_argv(&self, prompt: &str) -> Vec<String> {
        self.build_argv_with_model(prompt, self.model.as_deref())
    }

    /// 组装完整 argv，使用指定 model（None = 无 -m 参数，CLI 默认）。
    fn build_argv_with_model(&self, prompt: &str, model: Option<&str>) -> Vec<String> {
        let clipped = self.prompt_clipped(prompt);
        if let Some(t) = &self.argv_template {
            let mut v = t.clone();
            v.push(clipped);
            return v;
        }
        let mut v = vec!["run".to_string()];
        if let Some(dir) = &self.workdir {
            v.push("--dir".to_string());
            v.push(dir.to_string_lossy().into_owned());
        }
        if let Some(m) = model {
            v.push("-m".to_string());
            v.push(m.to_string());
        }
        v.push("--log-level".to_string());
        v.push("error".to_string());
        v.push(clipped);
        v
    }

    fn run_once(&self, prompt: &str) -> Result<String, String> {
        let argv = self.build_argv(prompt);
        capture_model_command(&self.command, &argv, self.timeout)
    }

    /// 带指定 model 的单次问答（供 ask_with_domain 使用）。
    fn run_once_with_model(&self, prompt: &str, model: Option<&str>) -> Result<String, String> {
        let argv = self.build_argv_with_model(prompt, model);
        capture_model_command(&self.command, &argv, self.timeout)
    }

    /// 流式 argv（含 prompt 作最后一个参数），使用 `self.model`。
    fn build_stream_argv(&self, prompt: &str) -> Option<Vec<String>> {
        self.build_stream_argv_with_model(prompt, self.model.as_deref())
    }

    /// 组装流式 argv，使用指定 model。
    fn build_stream_argv_with_model(&self, prompt: &str, model: Option<&str>) -> Option<Vec<String>> {
        if self.argv_template.is_some() {
            return None;
        }
        let mut v = vec!["run".to_string(), "--format".to_string(), "json".to_string()];
        if let Some(dir) = &self.workdir {
            v.push("--dir".to_string());
            v.push(dir.to_string_lossy().into_owned());
        }
        if let Some(m) = model {
            v.push("-m".to_string());
            v.push(m.to_string());
        }
        v.push("--log-level".to_string());
        v.push("error".to_string());
        v.push(self.prompt_clipped(prompt));
        Some(v)
    }
}

impl Default for NtModelCliAsk {
    fn default() -> Self {
        Self::new()
    }
}

/// opencode `--format json` 事件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NtStreamEvent {
    /// 助手文本增量（到达即拼）。
    Text(String),
    /// 步骤结束（reason 如 stop）。
    Done,
    /// 远端错误。
    RemoteError(String),
    /// 其他事件（step_start/tool/reasoning…），忽略。
    Other,
}

/// 纯函数：解析单行 json 事件（实测样本：step_start/text/step_finish）。
pub fn parse_stream_event(line: &str) -> NtStreamEvent {
    let v: serde_json::Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => return NtStreamEvent::Other,
    };
    let part = v.get("part");
    let ptype = part
        .and_then(|p| p.get("type"))
        .and_then(|t| t.as_str())
        .unwrap_or("");
    match ptype {
        "text" => match part.and_then(|p| p.get("text")).and_then(|t| t.as_str()) {
            Some(s) => NtStreamEvent::Text(s.to_string()),
            None => NtStreamEvent::Other,
        },
        "step-finish" => NtStreamEvent::Done,
        _ => {
            if v.get("type").and_then(|t| t.as_str()) == Some("error") {
                let msg = v
                    .get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("unknown remote error");
                return NtStreamEvent::RemoteError(msg.to_string());
            }
            NtStreamEvent::Other
        }
    }
}

/// 流式执行：逐行读 json 事件，文本增量即回调；回调 false 即 kill（Esc 取消）。
/// 读取泵跑独立线程，主线程 `recv_timeout` 节拍检查超时——即使远端全程静默
/// 也能按时 kill，不存在阻塞读 hung 死（第一单 PTY 实测曾踩中此坑）。
fn run_streaming(
    command: &str,
    argv: &[String],
    timeout: Duration,
    on_chunk: &dyn Fn(&str) -> bool,
) -> Result<String, String> {
    use std::io::BufRead;
    let mut child = Command::new(command)
        .args(argv)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn failed: {e}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "stdout pipe missing".to_string())?;
    // stderr 同步泵（与 stdout 对称）：一防管道填满死锁，二保诊断。
    // 背景（2026-10-15 R1 五连挂）：`--log-level ERROR` 大小写被拒时，
    // 原因全在 stderr，而旧代码失败只报 "empty stream" 把原因丢了 ⇒
    // 查了三轮才定位。本泵让失败串自带原因。
    let stderr = child.stderr.take();
    let child = std::sync::Arc::new(std::sync::Mutex::new(child));
    let killer = std::sync::Arc::clone(&child);
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let (etx, erx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(stdout).lines() {
            match line {
                Ok(l) => {
                    if tx.send(l).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    if let Some(errpipe) = stderr {
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(errpipe).lines().map_while(Result::ok) {
                if etx.send(line).is_err() {
                    break;
                }
            }
        });
    }
    // 排空 stderr（调用点在进程已结束/将结束处）。
    // 用阻塞 recv 直到发送端 drop（pump 读到 EOF 即退出）—— try_recv 有竞态：
    // drain 时 pump 线程可能还没读到第一行 ⇒ 漏诊断（本测试曾因此红）。
    // 2s 上限兜底（进程已死，EOF 必至；压测下极少超过毫秒级）。
    // 截断 2000 字：防超大输出撑爆上下文；诊断前几行通常已够定位。
    let drain_stderr = || {
        let mut out = String::new();
        while let Ok(l) =
            erx.recv_timeout(std::time::Duration::from_secs(2))
        {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&l);
        }
        let t: String = out.chars().take(2000).collect();
        t.trim().to_string()
    };
    let kill_and_wait = |why: String| -> Result<String, String> {
        if let Ok(mut c) = killer.lock() {
            let _ = c.kill();
            let _ = c.wait();
        }
        Err(why)
    };
    let mut full = String::new();
    let mut raw = String::new();
    let start = std::time::Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(line) => {
                raw.push_str(&line);
                raw.push('\n');
                match parse_stream_event(&line) {
                NtStreamEvent::Text(delta) => {
                    full.push_str(&delta);
                    if !on_chunk(&delta) {
                        return kill_and_wait("cancelled by user".to_string());
                    }
                }
                NtStreamEvent::RemoteError(msg) => {
                    return kill_and_wait(format!("remote error: {msg}"));
                }
                NtStreamEvent::Done | NtStreamEvent::Other => {}
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if start.elapsed() >= timeout {
                    // 超时也带 stderr 尾（慢模型 dying words 常在其中）。
                    let tail = drain_stderr();
                    let mut msg =
                        format!("stream timed out after {}s", timeout.as_secs());
                    if !tail.is_empty() {
                        msg.push_str("; stderr: ");
                        msg.push_str(&tail);
                    }
                    return kill_and_wait(msg);
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    let ok = child
        .lock()
        .ok()
        .and_then(|mut c| c.wait().ok())
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok && full.trim().is_empty() {
        // 失败主因大概率在 stderr（如 CLI 参数被拒）—— 旧文案把它丢了，
        // 五连挂查三轮才定位。本分支是"非零退出＋空输出"的标准死因位。
        let tail = drain_stderr();
        if tail.is_empty() {
            return Err("model command failed with empty stream".to_string());
        }
        return Err(format!(
            "model command failed with empty stream; stderr: {tail}"
        ));
    }
    let text = strip_ansi(&full).trim().to_string();
    if !text.is_empty() {
        return Ok(text);
    }
    // 宽容路径：远端说纯文本而非 json 事件（如测试替身 echo），且退出码正常
    // → 取原文一次性回调后返回。
    if ok {
        let raw_text = strip_ansi(&raw).trim().to_string();
        if !raw_text.is_empty() {
            let _ = on_chunk(&raw_text);
            return Ok(raw_text);
        }
    }
    let tail = drain_stderr();
    if tail.is_empty() {
        return Err("empty stream from model command".to_string());
    }
    Err(format!("empty stream from model command; stderr: {tail}"))
}

/// crate 内复用：跑任意命令并取 stdout（发现源等调用方共用超时可杀语义）。
pub(crate) fn run_capture(
    program: &str,
    args: &[String],
    timeout: Duration,
) -> Result<String, String> {
    capture_model_command(program, args, timeout)
}

/// **本文件唯一的进程执行出口**（2026-10-03 重整）
///
/// 它刻意**只做三件事**，且都是模型询问语义**特有**的：
/// 1. **去 ANSI**（窗口展示与 `-free` 后缀判定都依赖干净文本）
/// 2. **空 stdout 视为失败**（模型命令静默退出不算成功）
/// 3. 超时 / 非零退出 → **可区分**的两类错误串
///
/// 而 **并发读管道**这件事**不在这里** —— 它由
/// `l2_perception/…/social_access/probe.rs::run_with_timeout` 提供
/// （那边有回归测试 `test_large_output_does_not_deadlock` 守着
/// 「大输出 = 假超时」那个坑）。
///
/// ## 为什么必须是**一个**出口（而不是两个调用方各写一份）
/// ⛔ 2026-10-03 教训：我删掉旧的转发层时**没查全部调用方**
/// ⇒ `run_once`（模型询问主路径）被一起打断。
/// ⇒ 所以本函数是**唯一**实现，`run_once` 与 `run_capture` **共用**它。
///
/// # Errors
/// · `"spawn failed: …"` —— 起不来
/// · `"model command timed out after {s}s"` —— **超时被 kill**（可与失败区分）
/// · `"model command failed: {stderr}"` —— 非零退出
/// · `"empty stdout from model command"` —— 成功但无输出
fn capture_model_command(
    program: &str,
    args: &[String],
    timeout: Duration,
) -> Result<String, String> {
    // ⚠️ 2026-10-05 路径收敛（L2 批次）：原为直引
    // `crate::l2_perception::nt_world::social_access::probe::run_with_timeout`，
    // 而 `check-layer-deps.sh` 的规则是「层不得引用更高层」⇒ L1 引 L2 记违规。
    // 现经**本层** facade 转出（走目标层 facade 无效：路径仍含层名）。
    // ⛔ 只改引用路径，**不改语义**：超时/失败判定逻辑一字未动
    //   （下方 `timed_out` 必须先判那条注释仍成立）。
    let outcome = crate::l1_action::nt_action_facade::run_with_timeout(
        program, args, timeout,
    )
    .map_err(|e| format!("spawn failed: {e}"))?;
    // **必须先判 `timed_out`**：超时被 kill 的子进程**必然** `success == false`
    // ⇒ ⛔ 不先判就会把「超时」误报成「命令失败」（我第一版正是这样，
    //    被既有测试 `test_ask_timeout_kills` 当场抓住）。
    if outcome.timed_out {
        return Err(format!(
            "model command timed out after {}s",
            timeout.as_secs()
        ));
    }
    if !outcome.success {
        let err = strip_ansi(&outcome.stderr).trim().to_string();
        return Err(format!("model command failed: {err}"));
    }
    let text = strip_ansi(&outcome.stdout).trim().to_string();
    if text.is_empty() {
        return Err("empty stdout from model command".to_string());
    }
    Ok(text)
}

/// 去 ANSI 转义（`\x1b[...<字母>` CSI 序列 + 残留 ESC）：窗口展示与 `-free` 后缀
/// 判定都依赖干净文本；无匹配时原样返回。
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            // CSI: ESC [ params... final-byte(@..~)
            if chars.peek() == Some(&'[') {
                chars.next();
                for nc in chars.by_ref() {
                    if ('@'..='~').contains(&nc) {
                        break;
                    }
                }
                continue;
            }
            // 孤立 ESC：丢弃
            continue;
        }
        out.push(c);
    }
    out
}
/// 回复结构置信度（本地规则：拒答短语命中则扣分；原与已删除的 llm_bridge 同规则，现以本实现为准）。
fn confidence_for_text(text: &str, base: f64) -> f64 {
    let t = text.trim();
    if t.is_empty() {
        return 0.0;
    }
    let lower = t.to_lowercase();
    let refusal = [
        "不知道",
        "无法回答",
        "抱歉",
        "不能",
        "无法提供",
        "as an ai",
        "i don't know",
        "i cannot",
        "unable to",
    ];
    let mut c = base.clamp(0.0, 1.0);
    if refusal.iter().any(|m| lower.contains(m)) {
        c = (c - 0.3).max(0.0);
    }
    if t.chars().count() < 8 {
        c = (c - 0.2).max(0.0);
    }
    c.clamp(0.0, 1.0)
}

/// 记忆剪枝：按重要性分数选取最高分条目，使总字符数不超过预算。
///
/// 用于在构造 LLM Prompt 时把多条记忆压入有限上下文窗口：
/// - 按 score 降序贪心选取，每条内容的字符数累计不超过 `budget_chars`
/// - 保留入围条目的相对出现顺序（稳定）
/// - 空内容或负分条目直接丢弃
pub fn prune_memories_to_budget(
    memories: &[(String, f64)],
    budget_chars: usize,
) -> Vec<String> {
    let mut indexed: Vec<(usize, &str, f64)> = memories
        .iter()
        .enumerate()
        .filter(|(_, (content, _))| !content.trim().is_empty())
        .filter(|(_, (_, score))| *score > 0.0)
        .map(|(i, (content, score))| (i, content.as_str(), *score))
        .collect();
    indexed.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));

    let mut selected: Vec<(usize, String)> = Vec::new();
    let mut used = 0usize;
    for (idx, content, _score) in indexed {
        let len = content.chars().count();
        if used + len <= budget_chars {
            selected.push((idx, content.to_string()));
            used += len;
        }
    }
    // 恢复原始相对顺序
    selected.sort_by_key(|(idx, _)| *idx);
    selected.into_iter().map(|(_, content)| content).collect()
}

impl NtLlmAsk for NtModelCliAsk {
    fn ask(&self, prompt: &str) -> Result<NtLlmReply, NtTaskFusionError> {
        let text = self
            .run_once(prompt)
            .map_err(NtTaskFusionError::Llm)?;
        let confidence = confidence_for_text(&text, self.base_confidence);
        Ok(NtLlmReply {
            text,
            confidence,
            model: self.model_name(),
        })
    }

    fn ask_stream(
        &self,
        prompt: &str,
        on_chunk: &dyn Fn(&str) -> bool,
    ) -> Result<NtLlmReply, NtTaskFusionError> {
        // 模板模式 = 自定义命令 + prompt 追加：同样走流式解析，
        // 纯文本输出由宽容路径一次性回调（测试替身 echo 即此）。
        let argv = match self.build_stream_argv(prompt) {
            Some(v) => v,
            None => {
                let mut v = self
                    .argv_template
                    .clone()
                    .unwrap_or_default();
                v.push(self.prompt_clipped(prompt));
                v
            }
        };
        let text = run_streaming(&self.command, &argv, self.timeout, on_chunk)
            .map_err(NtTaskFusionError::Llm)?;
        let confidence = confidence_for_text(&text, self.base_confidence);
        Ok(NtLlmReply {
            text,
            confidence,
            model: self.model_name(),
        })
    }

    /// 带 domain 的问答：按 domain_models 选模型，落回全局 model，再落回 CLI 默认。
    fn ask_with_domain(
        &self,
        prompt: &str,
        domain: &str,
    ) -> Result<NtLlmReply, NtTaskFusionError> {
        let model = self.model_for_domain(domain);
        let model_name = model.clone().unwrap_or_else(|| "opencode-default".to_string());
        let text = self
            .run_once_with_model(prompt, model.as_deref())
            .map_err(NtTaskFusionError::Llm)?;
        let confidence = confidence_for_text(&text, self.base_confidence);
        Ok(NtLlmReply {
            text,
            confidence,
            model: model_name,
        })
    }

    /// 带 domain 的流式问答：按 domain_models 选模型。
    fn ask_stream_with_domain(
        &self,
        prompt: &str,
        domain: &str,
        on_chunk: &dyn Fn(&str) -> bool,
    ) -> Result<NtLlmReply, NtTaskFusionError> {
        let model = self.model_for_domain(domain);
        let model_name = model.clone().unwrap_or_else(|| "opencode-default".to_string());
        let argv = match self.build_stream_argv_with_model(prompt, model.as_deref()) {
            Some(v) => v,
            None => {
                let mut v = self
                    .argv_template
                    .clone()
                    .unwrap_or_default();
                v.push(self.prompt_clipped(prompt));
                v
            }
        };
        let text = run_streaming(&self.command, &argv, self.timeout, on_chunk)
            .map_err(NtTaskFusionError::Llm)?;
        let confidence = confidence_for_text(&text, self.base_confidence);
        Ok(NtLlmReply {
            text,
            confidence,
            model: model_name,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_argv_default_shape() {
        let ask = NtModelCliAsk::new();
        let argv = ask.build_argv("你好");
        assert_eq!(argv[0], "run");
        assert!(argv.contains(&"--log-level".to_string()));
        assert!(argv.contains(&"error".to_string()));
        assert_eq!(argv.last().map(String::as_str), Some("你好"));
        assert!(!argv.iter().any(|a| a == "-m"));
    }

    #[test]
    fn test_build_argv_with_model_and_dir() {
        let ask = NtModelCliAsk::new()
            .with_model("test/model")
            .with_workdir(PathBuf::from("/tmp"));
        let argv = ask.build_argv("p");
        let mpos = argv.iter().position(|a| a == "-m").unwrap();
        assert_eq!(argv[mpos + 1], "test/model");
        let dpos = argv.iter().position(|a| a == "--dir").unwrap();
        assert_eq!(argv[dpos + 1], "/tmp");
    }

    #[test]
    fn test_prompt_clipped() {
        let ask = NtModelCliAsk::new();
        let long = "x".repeat(12_001);
        let clipped = ask.prompt_clipped(&long);
        assert!(clipped.contains("clipped"));
        assert!(clipped.chars().count() < long.chars().count() + 100);
    }

    #[cfg(unix)]
    #[test]
    fn test_ask_echo_plumbs_prompt() {
        let ask = NtModelCliAsk::new()
            .with_command("/bin/echo")
            .with_argv_template(vec![])
            .with_model("echo-test");
        let reply = ask.ask("透传验证内容足够长").unwrap();
        assert!(reply.text.contains("透传验证内容足够长"));
        assert_eq!(reply.model, "echo-test");
    }

    #[test]
    fn test_ask_missing_command_errors() {
        let ask = NtModelCliAsk::new().with_command("/nonexistent-nt-xyz");
        let err = ask.ask("hi").unwrap_err();
        assert!(err.to_string().contains("spawn failed"));
    }

    #[cfg(unix)]
    #[test]
    fn test_ask_timeout_kills() {
        // sh -c "sleep 2"：多余的 prompt 参数仅占 $0 位，不影响睡眠
        let ask = NtModelCliAsk::new()
            .with_command("/bin/sh")
            .with_argv_template(vec!["-c".to_string(), "sleep 2".to_string()])
            .with_timeout(Duration::from_millis(400));
        let err = ask.ask("hi").unwrap_err();
        assert!(err.to_string().contains("timed out"), "实际文案: {}", err);
    }

    #[test]
    fn test_parse_stream_event_real_samples() {
        // 实测 `opencode run --format json` 三行样本
        let start = r#"{"type":"step_start","part":{"type":"step-start"}}"#;
        assert_eq!(parse_stream_event(start), NtStreamEvent::Other);
        let text = r#"{"type":"text","part":{"type":"text","text":"好"}}"#;
        assert_eq!(
            parse_stream_event(text),
            NtStreamEvent::Text("好".to_string())
        );
        let finish = r#"{"type":"step_finish","part":{"type":"step-finish","reason":"stop"}}"#;
        assert_eq!(parse_stream_event(finish), NtStreamEvent::Done);
        assert_eq!(parse_stream_event("not json"), NtStreamEvent::Other);
        let err = r#"{"type":"error","message":"boom"}"#;
        assert_eq!(
            parse_stream_event(err),
            NtStreamEvent::RemoteError("boom".to_string())
        );
    }

    // ⛔ 仅 unix（run-69 windows ledger 首曝 ×1）：夹具是 `/bin/echo`，Windows
    //   无此路径；兄弟用例 `test_ask_stream_parses_json_chunks` 同为 unix 门。
    #[cfg(unix)]
    #[test]
    fn test_ask_stream_template_falls_back_to_whole() {
        // echo 输出纯文本：宽容路径一次性回调
        let ask = NtModelCliAsk::new()
            .with_command("/bin/echo")
            .with_argv_template(vec![])
            .with_model("echo-test");
        let seen = std::sync::Mutex::new(Vec::new());
        let reply = ask
            .ask_stream("透传内容足够长", &|c| {
                seen.lock().unwrap().push(c.to_string());
                true
            })
            .unwrap();
        assert!(reply.text.contains("透传内容足够长"));
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn test_ask_stream_parses_json_chunks() {
        // sh 吐三行 json 事件：逐块回调并拼接
        let script = concat!(
            "printf '%s\\n' ",
            "'{\"type\":\"step_start\",\"part\":{\"type\":\"step-start\"}}' ",
            "'{\"type\":\"text\",\"part\":{\"type\":\"text\",\"text\":\"甲\"}}' ",
            "'{\"type\":\"text\",\"part\":{\"type\":\"text\",\"text\":\"乙\"}}' ",
            "'{\"type\":\"step_finish\",\"part\":{\"type\":\"step-finish\"}}'",
        );
        let ask = NtModelCliAsk::new()
            .with_command("/bin/sh")
            .with_argv_template(vec!["-c".to_string(), script.to_string()]);
        let seen = std::sync::Mutex::new(Vec::new());
        let reply = ask
            .ask_stream("prompt", &|c| {
                seen.lock().unwrap().push(c.to_string());
                true
            })
            .unwrap();
        assert_eq!(reply.text, "甲乙");
        assert_eq!(*seen.lock().unwrap(), vec!["甲".to_string(), "乙".to_string()]);
    }

    /// 失败带因：子进程非零退出＋空输出时，stderr 尾必须进 Err 串。
    ///
    /// 背景（2026-10-15 R1 五连挂）：`--log-level ERROR` 大小写被拒时原因全在
    /// stderr，旧文案只报 "empty stream" 把原因丢了 ⇒ 查三轮才定位。
    /// 可证伪性：删掉 stderr 透传（回退旧文案），本条必红。
    #[cfg(unix)]
    #[test]
    fn test_ask_stream_failure_carries_stderr_cause() {
        // marker 走 stderr（`>&2` 在引号外）；stdout 保持空 ⇒ 命中
        // "!ok ＋ 空输出"分支；exit 1 保证 !ok。
        // 路径说明：模板模式 `ask_stream` 同样走 `run_streaming`（见分发注释）。
        let script = "printf 'DIAGMARKER_CLI_REJECTED' >&2; exit 1";
        let ask = NtModelCliAsk::new()
            .with_command("/bin/sh")
            .with_argv_template(vec!["-c".to_string(), script.to_string()])
            .with_timeout(Duration::from_secs(10));
        let err = ask.ask_stream("prompt", &|_| true).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("DIAGMARKER_CLI_REJECTED"),
            "stderr 诊断必须进失败串，实际：{msg}"
        );
        assert!(
            msg.contains("empty stream"),
            "旧文案前缀保留（grep 兼容性），实际：{msg}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn test_ask_stream_cancel_kills() {
        // 首块即拒收：立刻 kill，返回取消错
        let script = concat!(
            "printf '%s\\n' ",
            "'{\"type\":\"text\",\"part\":{\"type\":\"text\",\"text\":\"甲\"}}' ",
            "'{\"type\":\"text\",\"part\":{\"type\":\"text\",\"text\":\"乙\"}}'",
        );
        let ask = NtModelCliAsk::new()
            .with_command("/bin/sh")
            .with_argv_template(vec!["-c".to_string(), script.to_string()])
            .with_timeout(Duration::from_secs(10));
        let err = ask
            .ask_stream("prompt", &|_| false)
            .unwrap_err();
        assert!(err.to_string().contains("cancelled"));
    }

    #[test]
    fn test_build_stream_argv_shape() {
        let ask = NtModelCliAsk::new().with_model("m/mock");
        let argv = ask.build_stream_argv("p").unwrap();
        assert_eq!(&argv[0..3], &["run", "--format", "json"]);
        assert!(argv.contains(&"-m".to_string()));
        assert_eq!(argv.last().map(String::as_str), Some("p"));
        // 模板模式返回 None（回退整包）
        let t = NtModelCliAsk::new().with_argv_template(vec!["x".to_string()]);
        assert!(t.build_stream_argv("p").is_none());
    }

    /// 多模型按 domain 路由：domain_models 命中优先，其次全局 model，再落回默认。
    #[test]
    fn test_model_for_domain_routing() {
        let ask = NtModelCliAsk::new()
            .with_model("global-model")
            .with_domain_model("pay", "pay-model")
            .with_domain_model("math", "math-model");
        assert_eq!(ask.model_for_domain("pay"), Some("pay-model".to_string()));
        assert_eq!(ask.model_for_domain("math"), Some("math-model".to_string()));
        // 未注册 domain 落回全局 model
        assert_eq!(ask.model_for_domain("unknown"), Some("global-model".to_string()));
        // 无 domain_models 和无全局 model → None（CLI 默认）
        assert_eq!(NtModelCliAsk::new().model_for_domain("any"), None);
    }

    /// ask_with_domain 选 model，结果在 reply.model 里可见。
    #[cfg(unix)]
    #[test]
    fn test_ask_with_domain_uses_domain_model() {
        let ask = NtModelCliAsk::new()
            .with_command("/bin/echo")
            .with_argv_template(vec![])
            .with_domain_model("pay", "echo-pay");
        let reply = ask
            .ask_with_domain("透传验证内容足够长", "pay")
            .unwrap();
        assert!(reply.text.contains("透传验证内容足够长"));
        assert_eq!(reply.model, "echo-pay");
    }

    /// ask_with_domain 未注册 domain 落回全局 model。
    #[cfg(unix)]
    #[test]
    fn test_ask_with_domain_falls_back_to_global() {
        let ask = NtModelCliAsk::new()
            .with_command("/bin/echo")
            .with_argv_template(vec![])
            .with_model("global-echo");
        let reply = ask
            .ask_with_domain("透传验证内容足够长", "unknown-domain")
            .unwrap();
        assert_eq!(reply.model, "global-echo");
    }

    /// ask_stream_with_domain 选 model，结果在 reply.model 里可见。
    #[cfg(unix)]
    #[test]
    fn test_ask_stream_with_domain_uses_domain_model() {
        let ask = NtModelCliAsk::new()
            .with_command("/bin/echo")
            .with_argv_template(vec![])
            .with_domain_model("math", "echo-math");
        let seen = std::sync::Mutex::new(Vec::new());
        let reply = ask
            .ask_stream_with_domain(
                "透传内容足够长",
                "math",
                &|c| {
                    seen.lock().unwrap().push(c.to_string());
                    true
                },
            )
            .unwrap();
        assert!(reply.text.contains("透传内容足够长"));
        assert_eq!(reply.model, "echo-math");
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    /// 动态上下文预算：设置 context_window 后，max_prompt_chars 自动按 input_ratio 计算。
    #[test]
    fn test_context_window_auto_sets_max_prompt_chars() {
        // 32k 窗口，0.75 比例 → 24000 字符预算
        let ask = NtModelCliAsk::new().with_context_window(32_000, Some(0.75));
        assert_eq!(ask.context_window, Some(32_000));
        assert_eq!(ask.max_prompt_chars, 24_000);

        // 自定义比例 0.5 → 一半给输入
        let ask2 = NtModelCliAsk::new().with_context_window(16_000, Some(0.5));
        assert_eq!(ask2.max_prompt_chars, 8_000);

        // 无 context_window 时保留默认 12_000
        let ask3 = NtModelCliAsk::new();
        assert_eq!(ask3.context_window, None);
        assert_eq!(ask3.max_prompt_chars, 12_000);
    }

    /// 记忆剪枝：按分数选取，总字符不超预算，保留相对顺序。
    #[test]
    fn test_prune_memories_to_budget() {
        let memories = vec![
            ("低分冗长内容".repeat(50).to_string(), 0.1),   // ~250 chars, low score
            ("高分短内容".to_string(), 0.9),                   // 6 chars, high score
            ("中分中等内容".repeat(20).to_string(), 0.5),     // ~120 chars, mid score
            ("".to_string(), 0.9),                              // 空，应被丢弃
            ("负分内容".to_string(), -0.5),                     // 负分，应被丢弃
        ];
        let budget = 100;
        let result = prune_memories_to_budget(&memories, budget);

        // 高分（6 chars）+ 中分（~120 chars）= 126 > 100，只能选高分
        // 实际上：高分 6 chars → used=6; 中分 120 chars → 6+120=126 > 100 跳过; 低分 250 chars → 跳过
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], "高分短内容");

        // 预算充裕：全选（按原始顺序：低分冗长、高分短、中分中等）
        let result2 = prune_memories_to_budget(&memories, 10_000);
        assert_eq!(result2.len(), 3); // 3 条非空正分
        assert_eq!(result2[0], "低分冗长内容".repeat(50));    // 原始顺序第 1
        assert_eq!(result2[1], "高分短内容");                 // 原始顺序第 2
        assert_eq!(result2[2], "中分中等内容".repeat(20));   // 原始顺序第 3
    }

    /// 剪枝边界：预算正好等于一条内容的长度。
    #[test]
    fn test_prune_memories_exact_budget() {
        let memories = vec![("abc".to_string(), 0.5), ("defgh".to_string(), 0.8)];
        let result = prune_memories_to_budget(&memories, 3);
        // defgh(5) > 3 跳过; abc(3) <= 3 选中
        assert_eq!(result, vec!["abc"]);
    }
}

// 2026-10-19（run-67 windows 编译实证）：本模块两条测试都是 unix 专属
//   （/bin/sh、管道缓冲语义）⇒ 非 unix 上模块空转、`use super::*` 变 unused。
#[cfg(unix)]
#[cfg(test)]
mod run_capture_regression_tests {
    use super::*;

    /// **本改动的核心判据**：`run_capture` 在**大输出**下不得假超时。
    ///
    /// **与 `probe.rs:363` 的 `test_large_output_does_not_deadlock` 同源**，
    /// 但守的是**另一条路径**（`run_capture` → 免费模型发现）。
    ///
    /// ⛔ 旧实现（轮询 `try_wait`、从不并发读管道）在 >64 KiB 输出下
    /// **必然假超时**（macOS/Linux 管道缓冲通常 64 KiB，子进程阻塞在 write
    /// ⇒ `try_wait()` 永远 `Ok(None)` ⇒ 被判超时）。
    #[cfg(unix)]
    #[test]
    fn 大输出不被误判超时() {
        // 生成 > 256 KiB（管道缓冲的 4 倍）⇒ 旧实现必挂。
        // ⛔ 2026-10-19：不再把 256 KiB 当 argv 传（原 `printf '%s' '<256KiB>'`）——
        // Linux 单参数上限 MAX_ARG_STRLEN=128 KiB ⇒ CI 上 `sh -c` 直接
        // E2BIG（"Argument list too long (os error 7)"），测试根本没跑到管道逻辑。
        // 改为 shell 内生成同样字节数：yes/head/tr 在 macOS 与 CI ubuntu 均可用，
        // 输出恰为 262144 个 'y'（tr 把换行替换掉，保持无换行与原断言同形）。
        let expected = 256 * 1024;
        let script = "yes y | head -c 262144 | tr '\\n' y".to_string();
        let ask = NtModelCliAsk::new()
            .with_command("/bin/sh")
            .with_argv_template(vec!["-c".to_string(), script])
            .with_timeout(Duration::from_secs(20));
        let got = ask.ask("hi").expect("大输出不应被判超时");
        assert_eq!(got.text.len(), expected, "输出应完整取回（未被截断/误判）");
    }

    /// 反向护栏：**超时**仍须报「timed out」（⇦ 我第一版替换漏判 `timed_out`
    /// 时，这条正是它暴露的 `test_ask_timeout_kills`）。
    #[cfg(unix)]
    #[test]
    fn 超时仍报timed_out而非命令失败() {
        let ask = NtModelCliAsk::new()
            .with_command("/bin/sh")
            .with_argv_template(vec!["-c".to_string(), "sleep 2".to_string()])
            .with_timeout(Duration::from_millis(400));
        let err = ask.ask("hi").unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("timed out"),
            "⭐ 超时必须与「命令失败」可区分（实测文案：{msg}）"
        );
    }
}
