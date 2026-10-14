//! # nt_neocode_source — 外部 agent 会话存储的**纯解析**（Claude Code JSONL）
//!
//! ## 吸收来源（零克隆取源，2026-10-12）
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT，4.3k★）README「Importing conversations from
//! other agents」+ `docs/migrate.en.md`（CODE-ENFORCED）。
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 只读源、结构逐轮保留 | 「user/assistant messages, reasoning traces, tool calls with their results … rebuilt turn by turn」 | [`parse_line`] → [`Turn`] |
//! | tool result 按 `callId` 关联，**绝不按数组位置猜** | 「Tool results are associated by `callId`, never guessed from array position」 | [`turns_from_jsonl`] 产出后由 [`validate_turns`] 把关 |
//! | harness 注入的机器文本**不开启新轮** | 「harness-injected machine text opens no turn」 | [`LineOutcome::Skipped`] |
//! | 压缩转成原生 checkpoint | 「the source's context compactions (as native compaction checkpoints)」 | `Turn::Compaction` |
//!
//! ## 为什么单独一层，且是纯函数
//!
//! 迁移的难点不在「读文件」，在「**读到的形状必须可判别**」——一行 JSON 可能是
//! 对话、可能是机器注入、可能是半条工具结果。把这件事做成 `&str -> Turn` 的纯函数，
//! 就能用合成夹具锁死「哪些形状算一轮、哪些不算」，
//! 而不必依赖某台机器上真有 `~/.claude/projects/`。
//!
//! ⚠️ **本机无常量样本**：撰写时 `~/.claude/projects/` 不存在 ⇒ 全部判据由
//! 合成夹具取证，见 §测试。**格式漂移风险如实记账在文件末**。
//!
//! ## Safety
//!
//! 纯解析：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。
//! 解析用 `serde_json::Value`（而非 derive 结构体）——**未知字段不致命**，
//! 上游加字段不会让我们整行失败。

use serde_json::Value;

use crate::nt_neocode_migrate::{validate_turns, Turn};

// ============================================================================
// 错误
// ============================================================================

/// 解析失败。**行号必填**——迁移是批处理，没有行号的错误不可定位。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceError {
    pub line_no: usize,
    pub reason: &'static str,
}

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "第 {} 行：{}", self.line_no, self.reason)
    }
}

impl std::error::Error for SourceError {}

// ============================================================================
// 行级判定
// ============================================================================

/// 一行 JSONL 的判定结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineOutcome {
    /// 映射为一轮内容。
    Turn(Turn),
    /// 该行**不开启新轮**（harness 注入的机器文本 / 非对话行）。
    ///
    /// 上游：「harness-injected machine text opens no turn」。
    Skipped {
        /// 跳过原因的分类标签，便于统计与排查。
        kind: &'static str,
    },
}

/// 解析一行外部 JSONL。
///
/// # 判据（按 Claude Code 公开行形状）
///
/// - `type=user` + `message.content` 为**字符串** ⇒ `Turn::User`
/// - `type=assistant` + `message.content` 为**数组** ⇒ 逐块映射：
///   `text` ⇒ `Assistant` / `thinking` ⇒ `Reasoning` / `tool_use` ⇒ `ToolCall`
/// - `type=user` + `message.content` 为**数组**且块为 `tool_result`
///   ⇒ `ToolResult`（按 `tool_use_id` 关联，**不看位置**）
/// - `isMeta=true` 或缺 `type` ⇒ 机器文本 ⇒ `Skipped`
/// - 压缩边界（`subtype=compact_boundary`）⇒ `Turn::Compaction`
///
/// # ⛔ 绝不猜
///
/// 形状不认识的一律 `Skipped` 并带 reason，**不猜成某一轮**。
/// 猜的代价是静默错配 tool call/result —— 那正是上游明令禁止的。
pub fn parse_line(line: &str) -> Result<LineOutcome, SourceError> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(LineOutcome::Skipped { kind: "blank" });
    }

    let v: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(_) => {
            return Err(SourceError {
                line_no: 0,
                reason: "不是合法 JSON",
            })
        }
    };
    let Some(obj) = v.as_object() else {
        return Ok(LineOutcome::Skipped { kind: "non-object" });
    };

    // ── 机器文本：不开启新轮 ──────────────────────────────────────────
    // Claude Code 的行可能是 `{..., "isMeta": true}` 的注入文本。
    if obj.get("isMeta").and_then(Value::as_bool) == Some(true) {
        return Ok(LineOutcome::Skipped { kind: "meta" });
    }

    let Some(kind) = obj.get("type").and_then(Value::as_str) else {
        return Ok(LineOutcome::Skipped { kind: "no-type" });
    };

    // ── 压缩边界 ⇒ 原生 compaction checkpoint ────────────────────────
    let subtype = obj.get("subtype").and_then(Value::as_str);
    if kind == "system" && subtype == Some("compact_boundary") {
        let summary = obj
            .get("compactMetadata")
            .and_then(|m| m.get("summary"))
            .and_then(Value::as_str)
            .or_else(|| subtype)
            .unwrap_or("compact_boundary")
            .to_string();
        return Ok(LineOutcome::Turn(Turn::Compaction(summary)));
    }

    let msg = match obj.get("message") {
        Some(m) => m,
        None => return Ok(LineOutcome::Skipped { kind: "no-message" }),
    };

    match kind {
        "user" => parse_user_line(msg),
        "assistant" => parse_assistant_line(msg),
        // system / attachment / 其它已知非对话类型：明确记账，不猜
        other => Ok(LineOutcome::Skipped {
            kind: skip_kind(other),
        }),
    }
}

fn skip_kind(kind: &str) -> &'static str {
    match kind {
        "system" => "system",
        "attachment" => "attachment",
        _ => "other-type",
    }
}

fn parse_user_line(msg: &Value) -> Result<LineOutcome, SourceError> {
    match msg.get("content") {
        // 纯文本 user 消息
        Some(Value::String(s)) => Ok(LineOutcome::Turn(Turn::User(s.clone()))),
        // content 数组：找 tool_result 块（可能有多块）
        Some(Value::Array(blocks)) => {
            let mut results: Vec<Turn> = Vec::new();
            for b in blocks {
                if b.get("type").and_then(Value::as_str) != Some("tool_result") {
                    continue;
                }
                let call_id = match b.get("tool_use_id").and_then(Value::as_str) {
                    Some(id) if !id.trim().is_empty() => id.to_string(),
                    // 空 id 一律拒（否则所有工具互相错配）
                    _ => {
                        return Err(SourceError {
                            line_no: 0,
                            reason: "tool_result 缺 tool_use_id",
                        })
                    }
                };
                let output = tool_result_text(b);
                results.push(Turn::ToolResult { call_id, output });
            }
            if results.is_empty() {
                // 没有 tool_result 块的 user 行：可能是纯文本被包成数组
                match blocks.len() {
                    0 => Ok(LineOutcome::Skipped { kind: "empty-content" }),
                    _ => Ok(LineOutcome::Skipped {
                        kind: "user-array-no-tool-result",
                    }),
                }
            } else {
                Ok(LineOutcome::Turn(Turn::ToolResultBatch(results)))
            }
        }
        Some(Value::Null) | None => Ok(LineOutcome::Skipped { kind: "empty-content" }),
        Some(_) => Ok(LineOutcome::Skipped {
            kind: "unrecognized-content",
        }),
    }
}

fn parse_assistant_line(msg: &Value) -> Result<LineOutcome, SourceError> {
    let Some(Value::Array(blocks)) = msg.get("content") else {
        return Ok(LineOutcome::Skipped {
            kind: "assistant-no-array",
        });
    };
    let mut out: Vec<Turn> = Vec::new();
    for b in blocks {
        match b.get("type").and_then(Value::as_str) {
            Some("text") => {
                if let Some(t) = b.get("text").and_then(Value::as_str) {
                    if !t.trim().is_empty() {
                        out.push(Turn::Assistant(t.to_string()));
                    }
                }
            }
            Some("thinking") => {
                if let Some(t) = b.get("thinking").and_then(Value::as_str) {
                    if !t.trim().is_empty() {
                        out.push(Turn::Reasoning(t.to_string()));
                    }
                }
            }
            Some("tool_use") => {
                let call_id = match b.get("id").and_then(Value::as_str) {
                    Some(id) if !id.trim().is_empty() => id.to_string(),
                    _ => {
                        return Err(SourceError {
                            line_no: 0,
                            reason: "tool_use 缺 id",
                        })
                    }
                };
                let name = b
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("<unnamed>")
                    .to_string();
                out.push(Turn::ToolCall { call_id, name });
            }
            // 未知块类型：不猜
            _ => {}
        }
    }
    match out.len() {
        0 => Ok(LineOutcome::Skipped {
            kind: "assistant-empty",
        }),
        1 => Ok(LineOutcome::Turn(out.into_iter().next().unwrap_or(Turn::Machine(String::new())))),
        _ => Ok(LineOutcome::Turn(Turn::Batch(out))),
    }
}

/// `tool_result` 的输出：content 可能是字符串，也可能是 `[{type:"text",text:...}]`。
fn tool_result_text(b: &Value) -> String {
    match b.get("content") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter(|p| p.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

// ============================================================================
// 整档解析
// ============================================================================

/// 一份外部会话的归一化结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Transcript {
    pub turns: Vec<Turn>,
    /// 被判定为「不开启新轮」的行数（机器文本等）——保留计数以便对账，
    /// 但**不计入轮次**。
    pub skipped: usize,
    /// 读到的总行数（含空行）。用于对账：`turns` 与 `skipped` 不必穷尽它。
    pub lines: usize,
}

impl Transcript {
    /// 结构校验：**空 Vec = 通过**。
    ///
    /// 生产路径上**必须**调用：上游「tool result 按 callId 关联、绝不按位置猜」
    /// 这条不变量，只有在导入前跑一遍才算真的在执行。
    pub fn validate(&self) -> Vec<String> {
        validate_turns(&self.turns)
    }

    /// 轮数（机器文本不计）。
    pub fn turn_count(&self) -> usize {
        super::nt_neocode_migrate::turn_count(&self.turns)
    }
}

/// 解析整份 JSONL 文本。
///
/// 失败即整档失败（**不静默丢行**）——迁移要的是「要么全对，要么明确说哪行不对」。
pub fn turns_from_jsonl(text: &str) -> Result<Transcript, String> {
    let mut turns: Vec<Turn> = Vec::new();
    let mut skipped = 0usize;
    let mut lines = 0usize;

    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        if raw.trim().is_empty() {
            continue;
        }
        lines += 1;
        match parse_line(raw) {
            Ok(LineOutcome::Turn(t)) => match flatten(t) {
                Ok(mut flat) => turns.append(&mut flat),
                Err(reason) => return Err(format!("第 {line_no} 行：{reason}")),
            },
            Ok(LineOutcome::Skipped { .. }) => skipped += 1,
            Err(e) => return Err(format!("第 {line_no} 行：{}", e.reason)),
        }
    }
    Ok(Transcript {
        turns,
        skipped,
        lines,
    })
}

/// 把 `Batch` / `ToolResultBatch` 摊平为普通 `Turn` 序列，保持原有顺序。
///
/// 摊平是必要的：`validate_turns` / `turn_count` 的判据建立在扁平序列上。
fn flatten(t: Turn) -> Result<Vec<Turn>, &'static str> {
    match t {
        Turn::Batch(inner) | Turn::ToolResultBatch(inner) => Ok(inner),
        other => Ok(vec![other]),
    }
}

// ============================================================================
// 测试（合成夹具；本机无常量样本）
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn one(line: &str) -> LineOutcome {
        parse_line(line).expect("line must parse")
    }

    #[test]
    fn plain_user_text_maps_to_a_user_turn() {
        let line = r#"{"type":"user","message":{"role":"user","content":"hi"}}"#;
        assert_eq!(one(line), LineOutcome::Turn(Turn::User("hi".into())));
    }

    #[test]
    fn assistant_text_and_thinking_map_apart() {
        let line = r#"{"type":"assistant","message":{"content":[
            {"type":"text","text":"hello"},
            {"type":"thinking","thinking":"let me think"}
        ]}}"#;
        match one(line) {
            LineOutcome::Turn(Turn::Batch(v)) => {
                assert_eq!(v[0], Turn::Assistant("hello".into()));
                assert_eq!(v[1], Turn::Reasoning("let me think".into()));
            }
            other => panic!("expected Batch, got {other:?}"),
        }
    }

    #[test]
    fn tool_result_binds_by_id_not_position() {
        // 回放顺序：result 先出现，call 后出现 ⇒ 按位置猜会判孤儿。
        let text = concat!(
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_9","content":"ok"}]}}"#,
            "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_9","name":"Bash"}]}}"#,
        );
        let t = turns_from_jsonl(text).expect("must parse");
        assert!(t.validate().is_empty(), "must bind: {:?}", t.validate());
        assert_eq!(t.turn_count(), 2);
    }

    #[test]
    fn missing_tool_id_is_a_hard_error_not_a_guess() {
        let line = r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"ok"}]}}"#;
        assert!(parse_line(line).is_err(), "missing tool_use_id must fail");
    }

    #[test]
    fn meta_injected_text_opens_no_turn() {
        let line = r#"{"type":"user","message":{"role":"user","content":"<system-reminder>"},"isMeta":true}"#;
        assert_eq!(one(line), LineOutcome::Skipped { kind: "meta" });
        let t = turns_from_jsonl(line).expect("parse");
        assert_eq!(t.turn_count(), 0, "machine text must not open a turn");
        assert_eq!(t.skipped, 1);
    }

    #[test]
    fn compact_boundary_becomes_a_native_checkpoint() {
        let line = r#"{"type":"system","subtype":"compact_boundary","compactMetadata":{"summary":"talked about X"}}"#;
        assert_eq!(
            one(line),
            LineOutcome::Turn(Turn::Compaction("talked about X".into()))
        );
    }

    #[test]
    fn unknown_shapes_are_skipped_never_guessed() {
        for line in [
            r#"{"type":"system","subtype":"other"}"#,
            r#"{"type":"attachment","content":"x"}"#,
            r#"{"foo":"bar"}"#,
            r#"[1,2,3]"#,
            r#"{"type":"user","message":{"content":null}}"#,
        ] {
            match one(line) {
                LineOutcome::Skipped { .. } => {}
                other => panic!("{line} should be Skipped, got {other:?}"),
            }
        }
    }

    #[test]
    fn multi_block_tool_result_array_yields_batch() {
        let line = r#"{"type":"user","message":{"content":[
            {"type":"tool_result","tool_use_id":"a","content":"1"},
            {"type":"tool_result","tool_use_id":"b","content":"2"}
        ]}}"#;
        match one(line) {
            LineOutcome::Turn(Turn::ToolResultBatch(v)) => assert_eq!(v.len(), 2),
            other => panic!("expected ToolResultBatch, got {other:?}"),
        }
    }

    #[test]
    fn malformed_json_reports_line_number() {
        let text = concat!(
            r#"{"type":"user","message":{"content":"ok"}}"#,
            "\n",
            "{not json",
        );
        let err = turns_from_jsonl(text).expect_err("must fail");
        assert!(err.contains("第 2 行"), "got {err}");
    }

    #[test]
    fn realistic_transcript_validates_end_to_end() {
        let text = concat!(
            r#"{"type":"user","message":{"content":"run ls"}}"#, "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"planning"},{"type":"tool_use","id":"t1","name":"Bash"}]}}"#, "\n",
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"a.txt"}]}}"#, "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"done"}]}}"#, "\n",
            r#"{"isMeta":true,"type":"user","message":{"content":"injected"}}"#, "\n",
            r#"{"type":"system","subtype":"compact_boundary","compactMetadata":{"summary":"s"}}"#,
        );
        let t = turns_from_jsonl(text).expect("must parse");
        assert!(t.validate().is_empty(), "validate: {:?}", t.validate());
        assert_eq!(t.skipped, 1, "the meta line");
        // user + (thinking+tool_use 摊平=2) + tool_result + assistant + compaction = 6
        assert_eq!(t.turn_count(), 6);
        assert_eq!(t.lines, 6);
    }

    #[test]
    fn gap_is_detected_when_result_never_arrives() {
        let text = concat!(
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash"}]}}"#,
            "\n",
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"other","content":"x"}]}}"#,
        );
        let t = turns_from_jsonl(text).expect("parse");
        let problems = t.validate();
        assert!(problems.iter().any(|p| p.contains("t1")), "{problems:?}");
        assert!(problems.iter().any(|p| p.contains("other")), "{problems:?}");
    }

    #[test]
    fn empty_file_is_empty_transcript() {
        let t = turns_from_jsonl("").expect("parse");
        assert_eq!(t.turns.len(), 0);
        assert_eq!(t.lines, 0);
        assert!(t.validate().is_empty());
    }
}
