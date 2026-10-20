//! `nt_engine` — 本地引擎适配（同步 trait，无额外 `async-trait` 依赖）:
//! 默认 `Echo` 零模型可跑；`Cli` 透传本机 `claude/codex/opencode` 等.

use serde::{Deserialize, Serialize};

use crate::nt_cli::SideEffect;
use crate::nt_error::NtBotError;
use crate::nt_types::{TokenUsage, ToolCall, ToolName, TranscriptItem, TurnStatus};

/// CLI 子进程 stdout 上限（防模型刷屏打爆内存；超限截断并注记）。
pub const CLI_OUTPUT_CAP: usize = 64 * 1024;
/// CLI 默认超时秒（有界但宽松；`NEOBOT_CLI_TIMEOUT_SECS` 可调，
/// 0=不等即炸→用 30s 保守值）。
pub const CLI_DEFAULT_TIMEOUT_SECS: u64 = 300;

/// 引擎一轮产出.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineTurn {
    pub assistant_text: String,
    pub status: TurnStatus,
    pub tool_calls: Vec<ToolCall>,
    /// 有则由 `nt_agent` 落 `ledger`（调用账本）。
    #[serde(default)]
    pub usage: Option<TokenUsage>,
    /// CLI 子进程经 `NEOBOT_RESULT_PATH` 回传的结构化副作用
    ///（`nt_agent` 落 step 行）。
    #[serde(default)]
    pub side_effects: Vec<SideEffect>,
}

/// 本地引擎接口.
pub trait EngineAdapter {
    fn engine_id(&self) -> &str;
    /// 模型名 (ledger 用; 无模型概念返回空串).
    fn model_name(&self) -> &str {
        ""
    }
    /// 本引擎取 key 的环境变量名（落账本口径；空 = 免 key）。引擎缺省 None。
    fn key_env_name(&self) -> Option<&str> {
        None
    }
    /// 引擎能否把**多模态内容部件**（OpenAI `image_url`）真正送进模型。
    ///
    /// 默认 `false` —— 拿不准就说拿不准。`read_image` 在返回 `false` 的引擎上
    /// **诚实失败**，绝不回一句「已读到图片」：那会让模型开始描述它其实什么都
    /// 没看见的东西（编造），比明说「这个引擎看不到图」坏得多。
    ///
    /// 三个内置引擎都不实现它，因此零改动即是 `false`（`echo` 没有模型、
    /// `cli`/`opencode` 只吐纯文本 stdout，图像无处可去）。
    fn vision_capable(&self) -> bool {
        false
    }
    fn probe(&self) -> Result<String, NtBotError>;
    fn run_turn(&self, prompt: &str, inbox: &[String]) -> Result<EngineTurn, NtBotError>;
    /// 带历史 **+ 本轮用户图像** 的多跳入口（默认忽略图像 ⇒ 旧引擎零改动）。
    ///
    /// 为什么加这条：图片此前只有一条进模型的路（`read_image` 工具 ⇒ Tool 行）。
    /// 「用户直接贴图」这条最常见的路此前**不通**（`transcript_message` 的 User 行
    /// 恒为纯字符串）⇒ 视觉端点下用户贴的图模型看不见。
    /// ⇒ 图像走**本轮 user 消息**（不是 transcript 行）⇒ 不产生孤儿 tool 消息。
    fn run_turn_with_history_and_images(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        images: &[crate::nt_types::ImagePart],
    ) -> Result<EngineTurn, NtBotError> {
        let _ = images;
        self.run_turn_with_history(prompt, history)
    }

    /// 可取消版 + 本轮用户图像（默认忽略图像 ⇒ 旧引擎零改动）。
    ///
    /// ⚠️ 之所以**另立**一条而不是复用非可取消版：可取消入口带
    /// 「建连前查停止旗」的预检（见 http 引擎）—— 直接改调非可取消版会**丢掉取消语义**。
    fn run_turn_with_history_cancellable_and_images(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        images: &[crate::nt_types::ImagePart],
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        let _ = images;
        self.run_turn_with_history_cancellable(prompt, history, stop)
    }

    /// 流式版 + 本轮用户图像（默认忽略图像 ⇒ 旧引擎零改动）。
    fn run_turn_stream_cancellable_with_images(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        images: &[crate::nt_types::ImagePart],
        on_delta: &mut dyn FnMut(&str),
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        let _ = images;
        self.run_turn_stream_cancellable(prompt, history, on_delta, stop)
    }

    /// 带历史的多跳入口 — 默认忽略历史 (Echo/CLI 保持原语义).
    fn run_turn_with_history(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
    ) -> Result<EngineTurn, NtBotError> {
        let inbox: Vec<String> = history
            .iter()
            .map(|item| item.content.clone())
            .collect();
        self.run_turn(prompt, &inbox)
    }
    /// 流式回合 — 默认退化为整段一次回调, 真流式引擎覆盖.
    fn run_turn_stream(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        on_delta: &mut dyn FnMut(&str),
    ) -> Result<EngineTurn, NtBotError> {
        let turn = self.run_turn_with_history(prompt, history)?;
        on_delta(&turn.assistant_text);
        Ok(turn)
    }

    /// 可取消版多跳入口（GAP-2 B1）：缺省忽略 `stop`（老行为逐位不变）。
    ///
    /// 在途可打断的引擎覆盖它（`HttpEngine` 流式逐行查旗、`CliEngine`
    /// 50ms 轮询并查旗），打断时返回 `NtBotError::Cancelled`（不是 `Engine`
    /// 错 —— `run_loop` 据此走 C1 同语义记 `stopped_at`，经 C4 落库
    /// `Cancelled` + 反 `Waiting`，而不是轮级 `Failed`）。
    /// 塑形版（网关）是 B2 范围，本方法只覆盖 agent 内环的无塑形路。
    fn run_turn_with_history_cancellable(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        let _ = stop;
        self.run_turn_with_history(prompt, history)
    }

    /// 可取消版流式入口（GAP-2 B1）：缺省忽略 `stop`，见上。
    fn run_turn_stream_cancellable(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        on_delta: &mut dyn FnMut(&str),
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        let _ = stop;
        self.run_turn_stream(prompt, history, on_delta)
    }

    /// 本引擎是否真能把**调用方自带**的 `tools` 送进模型。
    ///
    /// 默认 `false` —— 与 `vision_capable` 同一条纪律：**拿不准就说拿不准**。
    /// 网关据此对带 `tools` 的请求**显式拒绝**，而不是悄悄丢掉工具
    /// （丢掉 = 下游以为有工具、实则模型一个也调不到，正是「假装支持」）。
    fn honors_caller_tools(&self) -> bool {
        false
    }

    /// 按调用方塑形跑一轮。默认**不**假装支持塑形：走无塑形路径，
    /// 由 [`EngineAdapter::honors_caller_tools`] 决定是否允许调用方带 tools。
    fn run_turn_shaped(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        _shape: &CallerShape,
    ) -> Result<EngineTurn, NtBotError> {
        self.run_turn_with_history(prompt, history)
    }

    /// 流式版，见 [`EngineAdapter::run_turn_shaped`]。
    fn run_turn_stream_shaped(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        shape: &CallerShape,
        on_delta: &mut dyn FnMut(&str),
    ) -> Result<EngineTurn, NtBotError> {
        let _ = shape;
        self.run_turn_stream(prompt, history, on_delta)
    }

    /// 可取消版塑形入口（GAP-2 B2）：缺省忽略 `stop`（老行为逐位不变）。
    /// 网关塑形路（`/v1/chat/completions` + M3-a/b）经此进 `HttpEngine`
    ///（逐行查旗 / 非流式 worker 轮询）与 `RoutingEngine`（下沉成员）。
    fn run_turn_shaped_cancellable(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        shape: &CallerShape,
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        let _ = stop;
        self.run_turn_shaped(prompt, history, shape)
    }

    /// 可取消版流式塑形入口（GAP-2 B2）：缺省忽略 `stop`，见上。
    fn run_turn_stream_shaped_cancellable(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        shape: &CallerShape,
        on_delta: &mut dyn FnMut(&str),
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        let _ = stop;
        self.run_turn_stream_shaped(prompt, history, shape, on_delta)
    }
}

/// OpenAI 兼容消费者（DSH 的 pi-ai 等）带来的**请求塑形**。
///
/// **为什么需要它**：nth 的 `EngineAdapter` 默认**自己**塞 system prompt 与 tools
/// （`nt_http_engine::chat_body`）—— nth 内部跑的是 agent，不是裸补全 API。
/// 但对外要做**真的** OpenAI 兼容面，调用方的 system 与 tools 就必须真进模型。
///
/// 两条语义刻意不同，且都写死在这里（不是实现细节，是对外契约）：
///
/// - `system` 是**追加**，⛔ 不是替换。nth 的 system prompt 里有
///   `harden_system_prompt` 心智病毒防线与工具说明；替换等于把防线交给调用方，
///   那正是本仓反复禁止的「为了接一个消费者而拆掉已生效的安全层」。
/// - `tools` 是**替换**，⛔ 不是合并。并集会让模型挑到 nth 的工具，而调用方
///   （DSH）不认识那些名字，回程 `tool_calls` 会被下游当成无法执行 —— 反而更糟。
#[derive(Debug, Clone, Default)]
pub struct CallerShape {
    /// 调用方自带的 system prompt，**追加**在 nth 加固后的 system 之后。
    pub system: Option<String>,
    /// 调用方自带的 OpenAI `tools`；`Some` ⇒ **替换** nth 自带 tools。
    pub tools: Option<Vec<serde_json::Value>>,
}

/// 零模型回显引擎：不调任何外部模型，把用户文本回显为 `reply`，首轮即 `done`.
#[derive(Debug, Default)]
pub struct LocalEchoEngine;

impl EngineAdapter for LocalEchoEngine {
    fn engine_id(&self) -> &str {
        "echo"
    }

    /// ⭐ 审计裁定 2026-10-07（`check-fake-signal` R2 命中）：
    /// **⛔ 这不是伪探测 —— 门是误报。**
    ///
    /// **依据**：`LocalEchoEngine` 是**回显引擎**，其身份**就是** echo：
    ///   · `engine_id()` → `"echo"`
    ///   · `run_turn()` → `format!("neobot(echo): {prompt}")`
    ///   ⇒ 它**确实**总处于 ready 状态（⛔ 不需要模型、不发网络请求）
    ///   ⇒ `probe()` 返回 `"echo ready (no model required)"` 是
    ///     **诚实的自我描述**，⛔ 而非「假装探测到某个外部状态」。
    ///
    /// ⚠️ **我早前的判断被本条推翻**：我当时称它「返回恒定串 ⇒ 真伪探测」。
    /// ⛔ 那个推理**漏了主体性质** —— 判据应是
    ///   「声称探测**外部**环境却从不探测」，
    ///   ⛔ 而本引擎**没有外部可探测**（它就是 echo）。
    ///
    /// ⭐ 与 `apple_silicon::detect()` 的区别（同名规则、不同裁定）：
    ///   · `detect()` 声称探测**硬件**却恒返回 M5/16GB ⇒ **伪**；
    ///   · `probe()` 声称探测**自身**且返回自身真实状态 ⇒ **真**。
    ///
    /// ⚠️ **我试过为此给门加「主体性质豁免」，已回滚**（2026-10-07）：
    ///   豁免「同一 impl 内无外部调用证据 ⇒ 恒定返回是语义正确」后，
    ///   ⛔ findings 反而 **18 → 19**（新增 1 条假阳性），
    ///   ⛔ 且**探针 R2 直接失败**（探针注入的伪探测被一并豁免）。
    /// ⇒ 权衡结论：**为 1 条误报放宽规则，代价是引入新的误报面 + 削弱探针**
    ///   ⇒ ⛔ **不值得**。保留误报 + 本条注释作为人工裁定的记录。
    /// ⭐ 这是本轮反复验证的取舍：**门宁可误报，不可漏报**
    ///   （漏报会让「伪信号」重新进入生产）。
    fn probe(&self) -> Result<String, NtBotError> {
        Ok("echo ready (no model required)".to_owned())
    }

    fn run_turn(&self, prompt: &str, _inbox: &[String]) -> Result<EngineTurn, NtBotError> {
        let text = format!("neobot(echo): {prompt}");
        Ok(EngineTurn {
            assistant_text: text,
            status: TurnStatus::Done,
            tool_calls: Vec::new(),
            usage: None,
            side_effects: Vec::new(),
        })
    }
}

/// 本机 CLI 引擎: 经 PATH 启动指定命令 (`--version` 探活,
/// prompt 经 stdin 传入, stdout 即回复, 首轮即 `done`).
/// 安全默认：不透传任何 token/URL（文件 IPC 零密钥）。
/// 有界执行：超时杀（整棵进程等价物：kill 主进程；子进程树由操作系统回收，
/// 单机可接受）+ stdout 上限 + `NEOBOT_RESULT_PATH` 副作用回传。
#[derive(Debug)]
pub struct CliEngine {
    command: String,
    timeout: std::time::Duration,
}

impl CliEngine {
    pub fn new(command: &str) -> Result<Self, NtBotError> {
        let trimmed = command.trim();
        if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') {
            return Err(NtBotError::Invalid(
                "cli engine must be a bare command name on PATH".to_owned(),
            ));
        }
        Ok(Self {
            command: trimmed.to_owned(),
            timeout: cli_timeout_from_env(),
        })
    }

    /// 覆盖超时（测试/特殊长任务用）。
    pub fn with_timeout(mut self, timeout: std::time::Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// CLI 执行内环（GAP-2 B1 可取消）：`stop=None` 即老行为逐位不变。
    fn cli_run_inner(
        &self,
        prompt: &str,
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        use std::io::Write as _;
        // 入口预查：已置旗即不建子进程（省一次 spawn + 可单测不断言进程行为）。
        if stop.map(|token| token.is_cancelled()).unwrap_or(false) {
            return Err(NtBotError::Cancelled("cli turn cancelled before spawn".to_owned()));
        }
        let result_path = result_path_for_child();
        let result_env = result_path.to_string_lossy().into_owned();
        let mut child = std::process::Command::new(&self.command)
            .arg("-p")
            .env(crate::nt_cli::RESULT_PATH_ENV, &result_env)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|err| NtBotError::Engine {
                engine: self.command.clone(),
                reason: format!("spawn failed: {err}"),
            })?;
        if let Some(stdin) = child.stdin.take() {
            let mut stdin = stdin;
            // stdin 写失败（子进程早退）不炸：后面等退出码说话。
            let _stdin_written: Result<(), std::io::Error> =
                stdin.write_all(prompt.as_bytes());
        }
        // 并发读 stdout（防管道撑满死锁）+ 超时轮询杀。
        let mut stdout = child.stdout.take();
        let reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(out) = stdout.as_mut() {
                use std::io::Read as _;
                let mut chunk = [0u8; 8192];
                loop {
                    match out.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            let room = CLI_OUTPUT_CAP.saturating_sub(buf.len());
                            if room == 0 {
                                // 已满：继续消费防死锁，多余丢弃。
                                continue;
                            }
                            let take = n.min(room);
                            if let Some(slice) = chunk.get(..take) {
                                buf.extend_from_slice(slice);
                            }
                        }
                        Err(_) => break,
                    }
                }
            }
            buf
        });
        let start = std::time::Instant::now();
        let status = loop {
            match child.try_wait()? {
                Some(status) => break status,
                None => {
                    // GAP-2 B1 C3'：与 bash 同粒度的 50ms 轮询并查旗。
                    // 先查旗（取消优先于超时，如实记 cancelled 而不是 timeout），
                    // 再查超时。杀法与超时同款（kill + wait + join + 清文件）。
                    if stop.map(|token| token.is_cancelled()).unwrap_or(false) {
                        let _killed = child.kill();
                        let _waited = child.wait();
                        let _joined = reader.join();
                        let _cleaned = std::fs::remove_file(&result_path);
                        return Err(NtBotError::Cancelled("cli turn cancelled".to_owned()));
                    }
                    if start.elapsed() >= self.timeout {
                        let _killed = child.kill();
                        let _waited = child.wait();
                        let _joined = reader.join();
                        let _cleaned = std::fs::remove_file(&result_path);
                        return Err(NtBotError::Engine {
                            engine: self.command.clone(),
                            reason: format!(
                                "timeout after {}s (NEOBOT_CLI_TIMEOUT_SECS)",
                                self.timeout.as_secs()
                            ),
                        });
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
        };
        let raw = reader.join().map_err(|err| NtBotError::Engine {
            engine: self.command.clone(),
            reason: format!("stdout reader failed: {err:?}"),
        })?;
        // 副作用回传文件（子进程是 `neobot` CLI 时写；无文件即无副作用）。
        let side_effects = std::fs::read_to_string(&result_path)
            .map(|raw| crate::nt_cli::parse_side_effects_jsonl(&raw).0)
            .unwrap_or_default();
        let _cleaned = std::fs::remove_file(&result_path);
        // stderr 随子进程退出后读（短输出场景；长输出截断保错）。
        let stderr = child
            .wait_with_output()
            .map(|output| String::from_utf8_lossy(&output.stderr).trim().to_owned())
            .unwrap_or_default();
        if !status.success() {
            return Err(NtBotError::Engine {
                engine: self.command.clone(),
                reason: if stderr.is_empty() {
                    format!("cli exited with {status}")
                } else {
                    stderr
                },
            });
        }
        let mut text = String::from_utf8_lossy(&raw).trim().to_owned();
        if raw.len() >= CLI_OUTPUT_CAP {
            text.push_str("…[stdout-truncated]");
        }
        // CLI 引擎不直接给 tool_calls (工具统一走本地网关, 防模型直调).
        let call = ToolCall {
            id: "cli-status-1".to_owned(),
            name: ToolName::SetTurnStatus,
            args: serde_json::json!({"status": "done"}),
        };
        Ok(EngineTurn {
            assistant_text: if text.is_empty() {
                "(empty reply)".to_owned()
            } else {
                text
            },
            status: TurnStatus::Done,
            tool_calls: vec![call],
            usage: None,
            side_effects,
        })
    }
}

fn cli_timeout_from_env() -> std::time::Duration {
    let secs = std::env::var("NEOBOT_CLI_TIMEOUT_SECS")
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .filter(|secs| *secs > 0 && *secs <= 3600)
        .unwrap_or(CLI_DEFAULT_TIMEOUT_SECS);
    std::time::Duration::from_secs(secs)
}

fn result_path_for_child() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("neobot-result-{}-{n}.jsonl", std::process::id()))
}

impl EngineAdapter for CliEngine {
    fn engine_id(&self) -> &str {
        &self.command
    }

    fn probe(&self) -> Result<String, NtBotError> {
        let output = std::process::Command::new(&self.command)
            .arg("--version")
            .output()
            .map_err(|err| NtBotError::Engine {
                engine: self.command.clone(),
                reason: format!("not found on PATH: {err}"),
            })?;
        let mut version = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if version.is_empty() {
            version = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        }
        if version.is_empty() {
            version = "unknown version".to_owned();
        }
        Ok(version)
    }

    fn run_turn(&self, prompt: &str, _inbox: &[String]) -> Result<EngineTurn, NtBotError> {
        self.cli_run_inner(prompt, None)
    }

    /// GAP-2 B1：历史对 CLI 语义恒为空（`run_turn` 本来就忽略 inbox），
    /// 故可取消版同样只用 prompt + stop，不重演 inbox 转换。
    fn run_turn_with_history_cancellable(
        &self,
        prompt: &str,
        _history: &[TranscriptItem],
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        self.cli_run_inner(prompt, stop)
    }

    /// GAP-2 B1：CLI 无真流式，按 trait 缺省语义整段一次回调。
    fn run_turn_stream_cancellable(
        &self,
        prompt: &str,
        _history: &[TranscriptItem],
        on_delta: &mut dyn FnMut(&str),
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        let turn = self.cli_run_inner(prompt, stop)?;
        on_delta(&turn.assistant_text);
        Ok(turn)
    }


}

/// 默认 Zen 免费模型（实测可用；`opencode models` 有更多 `-free` 可换）。
pub const DEFAULT_ZEN_MODEL: &str = "opencode/space-bunny-free";

/// opencode CLI 引擎（Zen 免费档直驱：本机已 `opencode auth login`，免 key）。
/// prompt 走 argv（`opencode run -m <model> <prompt>`，stdin 协议不兼容故不用）；
/// stdout 去 ANSI + 去 `>` 状态行，尾部即回复。无工具调用，终态 done。
#[derive(Debug)]
pub struct OpencodeEngine {
    model: String,
    timeout: std::time::Duration,
}

impl OpencodeEngine {
    pub fn new(model: &str) -> Result<Self, NtBotError> {
        let trimmed = model.trim();
        if trimmed.is_empty() {
            return Err(NtBotError::Invalid("opencode model is empty".to_owned()));
        }
        Ok(Self {
            model: trimmed.to_owned(),
            timeout: cli_timeout_from_env(),
        })
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    /// 本机 zen 免费表（`opencode models` 输出解析 `opencode/<id>` 行；未安装/未登录回空）。
    pub fn zen_models() -> Vec<(String, String)> {
        let output = std::process::Command::new("opencode")
            .arg("models")
            .output();
        let Ok(output) = output else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }
        parse_opencode_models(&String::from_utf8_lossy(&output.stdout))
    }

    /// 覆盖超时（测试/特殊长任务用）。
    pub fn with_timeout(mut self, timeout: std::time::Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// 执行内环（GAP-2 B1 可取消）：`stop=None` 即老行为逐位不变。
    fn opencode_run_inner(
        &self,
        prompt: &str,
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        // 入口预查：已置旗即不建子进程。
        if stop.map(|token| token.is_cancelled()).unwrap_or(false) {
            return Err(NtBotError::Cancelled("opencode turn cancelled before spawn".to_owned()));
        }
        let mut child = std::process::Command::new("opencode")
            .args(["run", "-m", &self.model])
            .arg(prompt)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|err| NtBotError::Engine {
                engine: "opencode".to_owned(),
                reason: format!("spawn failed: {err}"),
            })?;
        let mut stdout = child.stdout.take();
        let reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(out) = stdout.as_mut() {
                use std::io::Read as _;
                let mut chunk = [0u8; 8192];
                loop {
                    match out.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            let room = CLI_OUTPUT_CAP.saturating_sub(buf.len());
                            if room == 0 {
                                continue;
                            }
                            let take = n.min(room);
                            if let Some(slice) = chunk.get(..take) {
                                buf.extend_from_slice(slice);
                            }
                        }
                        Err(_) => break,
                    }
                }
            }
            buf
        });
        let start = std::time::Instant::now();
        let status = loop {
            match child.try_wait().map_err(|err| NtBotError::Engine {
                engine: "opencode".to_owned(),
                reason: format!("wait failed: {err}"),
            })? {
                Some(status) => break status,
                None => {
                    // GAP-2 B1：先查旗（取消优先于超时），再查超时。
                    if stop.map(|token| token.is_cancelled()).unwrap_or(false) {
                        let _killed = child.kill();
                        let _waited = child.wait();
                        let _joined = reader.join();
                        return Err(NtBotError::Cancelled("opencode turn cancelled".to_owned()));
                    }
                    if start.elapsed() >= self.timeout {
                        let _killed = child.kill();
                        let _waited = child.wait();
                        let _joined = reader.join();
                        return Err(NtBotError::Engine {
                            engine: "opencode".to_owned(),
                            reason: format!("timeout after {}s", self.timeout.as_secs()),
                        });
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
        };
        let raw = reader.join().map_err(|e| NtBotError::Engine {
            engine: "opencode".to_owned(),
            reason: format!("reader thread failed: {e:?}"),
        })?;
        if !status.success() {
            let stderr = String::from_utf8_lossy(
                &child.stderr.take().map(|mut s| {
                    use std::io::Read as _;
                    let mut b = Vec::new();
                    let _read: Result<usize, std::io::Error> = s.read_to_end(&mut b);
                    b
                }).unwrap_or_default(),
            )
            .trim()
            .to_owned();
            return Err(NtBotError::Engine {
                engine: "opencode".to_owned(),
                reason: format!("exited {status}: {}", strip_ansi(&stderr).chars().take(300).collect::<String>()),
            });
        }
        let text = strip_ansi(&String::from_utf8_lossy(&raw))
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('>'))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_owned();
        if text.is_empty() {
            return Err(NtBotError::Engine {
                engine: "opencode".to_owned(),
                reason: "empty reply".to_owned(),
            });
        }
        Ok(EngineTurn {
            assistant_text: text,
            status: TurnStatus::Done,
            tool_calls: Vec::new(),
            usage: None,
            side_effects: Vec::new(),
        })
    }
}

/// 解析 `opencode models` 输出（纯函数）：`opencode/<id>` 行 → (provider, model)。
pub fn parse_opencode_models(output: &str) -> Vec<(String, String)> {
    output
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            let (provider, model) = l.split_once('/')?;
            if provider.trim().is_empty() || model.trim().is_empty() {
                return None;
            }
            if provider.contains(' ') || model.contains(' ') {
                return None;
            }
            Some((provider.to_owned(), model.to_owned()))
        })
        .collect()
}

/// 去 ANSI 转义（`\x1b[...m` 裸机实现，无 regex 依赖）。
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.next() == Some('[') {
                for c2 in chars.by_ref() {
                    if c2.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

impl EngineAdapter for OpencodeEngine {
    fn engine_id(&self) -> &str {
        "opencode"
    }

    fn probe(&self) -> Result<String, NtBotError> {
        let output = std::process::Command::new("opencode")
            .arg("--version")
            .output()
            .map_err(|err| NtBotError::Engine {
                engine: "opencode".to_owned(),
                reason: format!("not found on PATH: {err}"),
            })?;
        let mut version = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if version.is_empty() {
            version = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        }
        Ok(version)
    }

    fn run_turn(&self, prompt: &str, _inbox: &[String]) -> Result<EngineTurn, NtBotError> {
        self.opencode_run_inner(prompt, None)
    }

    /// GAP-2 B1：与 `CliEngine` 同款（历史恒忽略，只用 prompt + stop）。
    fn run_turn_with_history_cancellable(
        &self,
        prompt: &str,
        _history: &[TranscriptItem],
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        self.opencode_run_inner(prompt, stop)
    }

    /// GAP-2 B1：无真流式，整段一次回调（同 `CliEngine`）。
    fn run_turn_stream_cancellable(
        &self,
        prompt: &str,
        _history: &[TranscriptItem],
        on_delta: &mut dyn FnMut(&str),
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        let turn = self.opencode_run_inner(prompt, stop)?;
        on_delta(&turn.assistant_text);
        Ok(turn)
    }
}

#[cfg(test)]
mod tests {
    use super::{CliEngine, EngineAdapter, LocalEchoEngine, OpencodeEngine, parse_opencode_models};

    #[test]
    fn echo_turn_is_done() {
        let turn = LocalEchoEngine.run_turn("hi", &[]).expect("turn");
        assert_eq!(turn.status, super::TurnStatus::Done);
    }

    #[test]
    fn cli_rejects_paths() {
        assert!(CliEngine::new("../evil").is_err());
        assert!(CliEngine::new("").is_err());
    }

    #[test]
    fn opencode_models_parse_filters_noise() {
        let got = parse_opencode_models(
            "opencode/big-pickle\nopencode/mimo-v2.5-free\n\nbroken line here\n/opencode\n",
        );
        assert_eq!(
            got,
            vec![
                ("opencode".to_owned(), "big-pickle".to_owned()),
                ("opencode".to_owned(), "mimo-v2.5-free".to_owned()),
            ]
        );
        assert!(OpencodeEngine::new("").is_err());
        assert!(OpencodeEngine::new("opencode/space-bunny-free").is_ok());
    }

    #[test]
    fn strip_ansi_drops_escapes() {
        assert_eq!(super::strip_ansi("\x1b[91m\x1b[1mError:\x1b[0m hi"), "Error: hi");
    }

    #[test]
    fn builtins_have_no_vision_honest_default() {
        // 零实现即「看不见」：这是诚实失败的前提，不是遗漏。
        assert!(!LocalEchoEngine.vision_capable());
        assert!(!CliEngine::new("true").expect("engine").vision_capable());
        assert!(!OpencodeEngine::new("opencode/space-bunny-free")
            .expect("engine")
            .vision_capable());
        // 引擎没有模型名时，账本侧的 `model_name` 同样退化为空串。
        assert_eq!(LocalEchoEngine.model_name(), "");
    }

    #[test]
    fn cli_timeout_kills_hung_child() {
        // `yes` 无视 `-p` 参数永久输出：300ms 超时必须杀掉并报 timeout。
        let engine = CliEngine::new("yes")
            .expect("engine")
            .with_timeout(std::time::Duration::from_millis(300));
        let err = engine.run_turn("hi", &[]).expect_err("yes must be killed");
        assert!(err.to_string().contains("timeout"), "{err}");
        // 缺失命令 → spawn 失败（Engine 错误，非 panic）。
        let err = CliEngine::new("definitely-not-a-real-binary-xyz")
            .expect("engine")
            .run_turn("hi", &[])
            .expect_err("missing binary must fail");
        assert!(err.to_string().contains("spawn failed"), "{err}");
        // 非零退出 → 退出码可见。
        let err = CliEngine::new("false")
            .expect("engine")
            .run_turn("hi", &[])
            .expect_err("false must fail");
        assert!(err.to_string().contains("exited"), "{err}");
    }

    #[test]
    fn cli_picks_up_result_file_side_effects() {
        // 本机 `sh` 不在 bare-name 白名单外（无斜杠即可）：用 `true` 跑通，
        // 副作用走 result 文件需要子进程配合——此处验证无文件即空副作用。
        let engine = CliEngine::new("true").expect("engine");
        let turn = engine.run_turn("hi", &[]).expect("turn");
        assert!(turn.side_effects.is_empty());
        assert_eq!(turn.status, super::TurnStatus::Done);
    }

    /// GAP-2 B1 守门①：预置旗即不建子进程（两入口都要查）。
    ///
    /// 用**不存在的二进制**钉：预查活着 ⇒ 预置旗在 spawn 前拦 ⇒ Cancelled；
    /// 预查被摘 ⇒ spawn 失败报 Engine（“spawn failed”）⇒ `matches!` 红。
    /// 若用 `true` 则钉不住 —— 轮询查旗在首次 `try_wait=None` 即兜底出
    /// Cancelled，预查删了也绿（2026-10-14 变异实证抓到的弱门，已修正）。
    /// 变异：摘任一入口的预查 ⇒ 对应断言见 Engine 错而红。
    #[test]
    fn cli_precancelled_token_never_spawns() {
        let engine = CliEngine::new("definitely-not-a-real-binary-xyz").expect("engine");
        let token = crate::nt_cancel::StopToken::new();
        token.cancel();
        for label in ["history", "stream"] {
            let err = if label == "history" {
                engine.run_turn_with_history_cancellable("hi", &[], Some(&token))
            } else {
                engine.run_turn_stream_cancellable("hi", &[], &mut |_| {}, Some(&token))
            }
            .expect_err("预置旗必须不建进程");
            assert!(
                matches!(err, crate::NtBotError::Cancelled(_)),
                "{label}: 要 Cancelled，不要 {err}"
            );
            assert!(err.to_string().starts_with("cancelled:"), "{label}: {err}");
        }
    }

    /// 注：opencode 双查旗（预查 + 轮询内）**无独立门** —— 预查门需 spawn
    /// 失败才现形，而 `opencode` 二进制在本机存在（`which` 实证），预查被摘
    /// 照样经轮询查旗出 Cancelled，门恒绿（2026-10-14 M6 实证）。故不写恒绿
    /// 门（T11 早退注记同例）；正确性由与 CLI 同形行 + CLI 双门作证。
    ///
    /// GAP-2 B1 守门②：跑飞中途置旗 ⇒ 杀子进程报 Cancelled（不是 timeout）。
    ///
    /// 变异：摘轮询内的查旗 ⇒ `yes` 跑满 300ms 报 timeout，`matches!` 红。
    /// 裕度：超时 5s vs 100ms 后置旗（50 倍），负载抖动不翻。
    #[test]
    fn cli_midrun_cancel_kills_child() {
        let engine = CliEngine::new("yes")
            .expect("engine")
            .with_timeout(std::time::Duration::from_secs(5));
        let token = crate::nt_cancel::StopToken::new();
        let killer = token.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            killer.cancel();
        });
        let err = engine
            .run_turn_with_history_cancellable("hi", &[], Some(&token))
            .expect_err("中途取消必须杀掉");
        assert!(
            matches!(err, crate::NtBotError::Cancelled(_)),
            "要 Cancelled（取消优先于超时），不要 {err}"
        );
    }
}
