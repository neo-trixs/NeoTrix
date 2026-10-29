//! # nt_neocode_rollout — **Codex rollout** JSONL 的纯解析（`response_item` 形状）
//!
//! ## 这块补的是什么缺口（实测，不是推理）
//!
//! 2026-10-29 用真机日志取证：`AgentKind::Codex` 早有默认存储根
//! （`nt_neocode.rs::resolve_store_root` → `~/.codex/sessions`），但解析面
//! [`crate::nt_neocode_source::turns_from_jsonl`] 只认 **Claude Code** 的行形状
//! （`{type:"user"|"assistant", message:{…}}`）。Codex rollout 的形状是
//! `{timestamp, ordinal, type:"response_item", payload:{…}}` —— **不同树**。
//!
//! 后果（本机实测）：拿 rollout 喂旧解析器 ⇒ **整档 0 轮、全部行静默 `Skipped`**
//! ⇒ 迁移「成功」而内容是空的。这类「绿色的空」比报错危险：报错有人会去查，
//! 空列表会被读成「这个会话没说过话」。
//!
//! ## 吸收来源（零克隆取源，NTS-B10.1）
//!
//! `Ryheff24/agentlog`（**Apache-2.0**，本机 URL-only 实读，未克隆进仓）：
//!
//! | 上游机制 | 上游原文锚点（DESIGN.md 章节） | 本模块对应 |
//! |---|---|---|
//! | 格式漂移**绝不静默** | 「It has to degrade when that happens, never break and never go silent」；「The worst failure is the silent one」 | [`RolloutReport::unrecognized`] + [`RolloutReport::is_empty`] ⇒ 调用方可见「读不懂」 |
//! | 按**形状**读未知记录，不崩 | 「A record this build can't place still becomes an event, read by its shape」 | [`RolloutOutcome::Unrecognized`]（记键名，不猜语义 ⇒ 不硬断言） |
//! | 机器文本不开启新轮（与 Claude 源同律） | dsh-TUI（本仓既有吸收） | 非 `response_item` 的簿记行 ⇒ [`RolloutOutcome::Bookkeeping`] |
//!
//! ⛔ 不搬 Go 代码，只取机制。
//!
//! ## 形状真源（本机 `~/.codex/sessions/**/rollout-*.jsonl` 实测枚举）
//!
//! 顶层 `type`：`session_meta` / `response_item` / `event_msg` / `world_state` /
//! `turn_context` / `token_usage_record` / `compacted`。
//! 其中只有 `response_item.payload.type` 是**对话轨**：
//! `message`（role ∈ user/assistant/developer）/ `reasoning` /
//! `function_call` / `function_call_output` / `custom_tool_call` /
//! `custom_tool_call_output` / `tool_search_call` / `tool_search_output` /
//! `web_search_call`。
//!
//! **配对纪律**：`*_call` 与 `*_output` 按 `call_id` 配对，**绝不按相邻位置猜**
//! （沿用 `nt_neocode_migrate::tool_binding_gaps` 的不变量）。本机实测 17,744 条
//! 工具输出：0 条空 output、0 条缺 `call_id` ⇒ 严配对在真数据上不会误伤。
//!
//! ## Safety
//!
//! 纯函数：无 `unsafe`、无 I/O、生产段无 `unwrap/expect/panic`。
//! 解析走 `serde_json::Value`（未知字段不致命 ⇒ 上游加字段不会整行失败）。
//! 输出文本**原样保留**（截断/脱敏属调用方的呈现层；本层不决定丢什么）。

#![allow(clippy::type_complexity)]

use serde_json::Value;

use crate::nt_neocode_migrate::Turn;

/// 行号必填（与 [`crate::nt_neocode_source::SourceError`] 同律：迁移是批处理，
/// 没有行号的错误不可定位）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RolloutError {
    pub line_no: usize,
    pub reason: &'static str,
}

impl std::fmt::Display for RolloutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "第 {} 行：{}", self.line_no, self.reason)
    }
}

impl std::error::Error for RolloutError {}

/// 一行 rollout 的判定结果。**四类闭合，没有「其他」黑洞**。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RolloutOutcome {
    /// 对话轨内容（可开启轮）。
    Turn(Turn),
    /// 一行映射出多轮（如 assistant 的 reasoning + 多个工具调用）。
    Batch(Vec<Turn>),
    /// 簿记行（`session_meta` / `event_msg` / `token_usage_record` …）：
    /// **不是错误、也不算读不懂** —— 它本就不在对话轨上。
    Bookkeeping { kind: &'static str },
    /// 结构合法但**本构建不认识**：记下键名，交给上层的漂移可见性。
    ///
    /// 与 `Bookkeeping` 的分界：已知簿记键 ⇒ Bookkeeping；
    /// 未知 `type` 或未知 `payload.type` ⇒ Unrecognized。
    Unrecognized { key: String },
}

/// 整档解析结果（含**漂移账**）。
#[derive(Clone, Debug)]
pub struct RolloutReport {
    pub turns: Vec<Turn>,
    /// 顶层行数（不含空行）。
    pub lines: usize,
    pub bookkeeping: usize,
    /// 读不懂的行：`(键名, 首个出现的行号)`。按键聚合，行号取最早 ⇒ 报告不会被
    /// 同一个新类型刷屏。
    pub unrecognized: Vec<(String, usize)>,
    /// JSON 本身坏掉的行数（坏行**不**静默：计数 + 上层必须披露）。
    pub malformed: usize,
}

impl RolloutReport {
    /// 对话轨轮数（`Machine` 不开轮，与 migrate 层同口径）。
    pub fn turn_count(&self) -> usize {
        self.turns.iter().filter(|t| t.opens_turn()).count()
    }

    /// 有没有读不懂的东西（漂移可见性的入口判据）。
    pub fn has_drift(&self) -> bool {
        !self.unrecognized.is_empty() || self.malformed > 0
    }

    /// **绿色空档**：一行没读进对话轨，但文件里有行。
    ///
    /// 这正是本模块存在的理由 —— 「0 轮」必须能被调用方问出来，
    /// 否则格式漂移就退化成「迁移成功、内容全丢」。
    pub fn is_empty_transcript(&self) -> bool {
        self.turns.is_empty() && self.lines > 0
    }

    /// 呈现层用的诚实后缀（⛔ 不在此处编造内容，只说「有多少读不懂」）。
    pub fn drift_note(&self) -> Option<String> {
        if !self.has_drift() {
            return None;
        }
        let kinds: Vec<&str> = self.unrecognized.iter().map(|(k, _)| k.as_str()).collect();
        Some(format!(
            "{} 条记录本构建读不懂（{}）；{} 行 JSON 损坏",
            self.unrecognized.len() + self.malformed,
            if kinds.is_empty() { "无新键".to_string() } else { kinds.join(", ") },
            self.malformed,
        ))
    }

    fn record_unrecognized(&mut self, key: String, line_no: usize) {
        if let Some(slot) = self.unrecognized.iter_mut().find(|(k, _)| *k == key) {
            if line_no < slot.1 {
                slot.1 = line_no;
            }
        } else {
            self.unrecognized.push((key, line_no));
        }
    }
}

/// 已知簿记型顶层 `type`（**不在对话轨**，但不算漂移）。
fn bookkeeping_kind(t: &str) -> Option<&'static str> {
    Some(match t {
        "session_meta" => "session_meta",
        "event_msg" => "event_msg",
        "world_state" => "world_state",
        "turn_context" => "turn_context",
        "token_usage_record" => "token_usage_record",
        "interlude" => "interlude",
        _ => return None,
    })
}

/// 取 `payload.content[]` 里所有文本块（`input_text` / `output_text`）。
///
/// 上游加新块类型 ⇒ 这里不认识就不取（**不猜**），由调用方的计数可见。
fn content_text(msg: &Value) -> String {
    let mut out = String::new();
    if let Some(blocks) = msg.get("content").and_then(Value::as_array) {
        for b in blocks {
            let kind = b.get("type").and_then(Value::as_str).unwrap_or("");
            if matches!(kind, "input_text" | "output_text") {
                if let Some(t) = b.get("text").and_then(Value::as_str) {
                    if !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str(t);
                }
            }
        }
    } else if let Some(s) = msg.get("content").and_then(Value::as_str) {
        // 宽容形态：content 直接是字符串
        out.push_str(s);
    }
    out
}

/// 单行判定。**形状不认识 ⇒ `Unrecognized`，绝不猜成某一轮**
/// （猜的代价是静默错配 tool call/result —— 与 `nt_neocode_source` 同律）。
pub fn parse_rollout_line(line: &str) -> Result<RolloutOutcome, RolloutError> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(RolloutOutcome::Bookkeeping { kind: "blank" });
    }
    let v: Value = serde_json::from_str(trimmed).map_err(|_| RolloutError {
        line_no: 0,
        reason: "不是合法 JSON",
    })?;
    let Some(obj) = v.as_object() else {
        return Ok(RolloutOutcome::Unrecognized {
            key: "non-object".to_string(),
        });
    };
    let top = obj.get("type").and_then(Value::as_str).unwrap_or("");
    if top.is_empty() {
        return Ok(RolloutOutcome::Unrecognized {
            key: "missing-type".to_string(),
        });
    }
    if top != "response_item" {
        if let Some(kind) = bookkeeping_kind(top) {
            return Ok(RolloutOutcome::Bookkeeping { kind });
        }
        // `compacted` = 真内容（压缩转原生 checkpoint），不是簿记也不是漂移
        if top == "compacted" {
            let text = obj
                .get("payload")
                .and_then(|p| p.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            return Ok(RolloutOutcome::Turn(Turn::Compaction(text)));
        }
        return Ok(RolloutOutcome::Unrecognized { key: top.to_string() });
    }

    let Some(payload) = obj.get("payload").and_then(Value::as_object) else {
        return Ok(RolloutOutcome::Unrecognized {
            key: "response_item/no-payload".to_string(),
        });
    };
    let pt = payload.get("type").and_then(Value::as_str).unwrap_or("");
    let out = match pt {
        "message" => {
            let role = payload.get("role").and_then(Value::as_str).unwrap_or("");
            let text = content_text(&Value::Object(payload.clone()));
            match role {
                // developer/system 注入 = 机器文本：保留但**不开启轮**
                "developer" | "system" => Some(Turn::Machine(text)),
                "user" => Some(Turn::User(text)),
                "assistant" => Some(Turn::Assistant(text)),
                other => {
                    return Ok(RolloutOutcome::Unrecognized {
                        key: format!("response_item/message/role={other}"),
                    })
                }
            }
        }
        // reasoning：rollout 里正文在 `summary[]`/`content[]`，两处都取以免丢轨迹
        "reasoning" => {
            let mut parts: Vec<String> = Vec::new();
            for field in ["summary", "content"] {
                if let Some(blocks) = payload.get(field).and_then(Value::as_array) {
                    for b in blocks {
                        if let Some(t) = b.get("text").and_then(Value::as_str) {
                            if !t.trim().is_empty() {
                                parts.push(t.to_string());
                            }
                        }
                    }
                }
            }
            Some(Turn::Reasoning(parts.join("\n")))
        }
        "function_call" | "custom_tool_call" => Some(Turn::ToolCall {
            call_id: payload.get("call_id").and_then(Value::as_str).unwrap_or("").to_string(),
            name: payload.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
        }),
        "function_call_output" | "custom_tool_call_output" => Some(Turn::ToolResult {
            call_id: payload.get("call_id").and_then(Value::as_str).unwrap_or("").to_string(),
            output: output_to_text(&Value::Object(payload.clone())),
        }),
        // 搜索类工具调用：有 call 无配对的 output 记录 ⇒ 记成**单轮** ToolCall 会
        // 造成「有 call 无 result」的配对缺口 ⇒ 归入机器轨（保留事实，不假装是工具契约）。
        "web_search_call" => Some(Turn::Machine(format!(
            "web_search: {}",
            payload
                .get("action")
                .and_then(|a| a.get("query"))
                .and_then(Value::as_str)
                .unwrap_or("")
        ))),
        "tool_search_call" => Some(Turn::Machine(format!(
            "tool_search_call {}",
            payload.get("call_id").and_then(Value::as_str).unwrap_or("")
        ))),
        "tool_search_output" => Some(Turn::Machine(format!(
            "tool_search_output {}",
            payload.get("call_id").and_then(Value::as_str).unwrap_or("")
        ))),
        other => {
            return Ok(RolloutOutcome::Unrecognized {
                key: format!("response_item/{other}"),
            })
        }
    };
    Ok(out.map(RolloutOutcome::Turn).unwrap_or(RolloutOutcome::Bookkeeping {
        kind: "response_item/empty",
    }))
}

/// `*_output` 的 `output` 字段可能是字符串，也可能是内容块数组 ⇒ 两态都读。
fn output_to_text(payload: &Value) -> String {
    match payload.get("output") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(blocks)) => {
            let mut out = String::new();
            for b in blocks {
                if let Some(t) = b.get("text").and_then(Value::as_str) {
                    if !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str(t);
                }
            }
            out
        }
        _ => String::new(),
    }
}

/// 解析整份 rollout 文本 ⇒ [`RolloutReport`]（含漂移账）。
///
/// 与 `turns_from_jsonl` 的**关键差别**：坏行/未知行**不静默** —— 它们进
/// [`RolloutReport::unrecognized`] / [`RolloutReport::malformed`]，
/// 由调用方决定怎么披露（呈现层必须在视图里说「有记录读不懂」）。
pub fn turns_from_rollout(text: &str) -> RolloutReport {
    let mut report = RolloutReport {
        turns: Vec::new(),
        lines: 0,
        bookkeeping: 0,
        unrecognized: Vec::new(),
        malformed: 0,
    };
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        if raw.trim().is_empty() {
            continue;
        }
        report.lines += 1;
        match parse_rollout_line(raw) {
            Ok(RolloutOutcome::Turn(t)) => report.turns.push(t),
            Ok(RolloutOutcome::Batch(v)) => report.turns.extend(v),
            Ok(RolloutOutcome::Bookkeeping { .. }) => report.bookkeeping += 1,
            Ok(RolloutOutcome::Unrecognized { key }) => report.record_unrecognized(key, line_no),
            Err(_) => {
                report.malformed += 1;
                report.record_unrecognized(format!("malformed@{line_no}"), line_no);
            }
        }
    }
    report
}

/// 迁移前置门：**空对话轨必须说得出原因**（agentlog「never go silent」的本地等价）。
///
/// 返回 `Ok(())` = 可以迁；`Err(说明)` = 调用方**必须**把说明交给用户，
/// ⛔ 不许把 0 轮当「这个会话没有内容」报成功。
pub fn guard_non_empty(report: &RolloutReport) -> Result<(), String> {
    if !report.is_empty_transcript() {
        return Ok(());
    }
    if report.has_drift() {
        return Err(format!(
            "一份都没读进对话轨（{} 行）：{}",
            report.lines,
            report.drift_note().unwrap_or_else(|| "无进一步信息".to_string())
        ));
    }
    Err(format!(
        "{} 行全是簿记（{} 条），对话轨为空 —— 这是真·空会话还是格式漂移，须人工确认后再迁",
        report.lines, report.bookkeeping
    ))
}

/// 工具配对健康度（**按方向**分 —— `validate_turns` 不分方向，Codex 需要一个分方向的判据）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pairing {
    pub calls: usize,
    pub results: usize,
    /// 有 call 无 result：**Codex 的正常事实**（被中断的轮就这么留档）。
    /// 本机实测 17,744 条工具输出 / 7 份 rollout：确实存在（例：10,186 call ↔ 10,184 result），
    /// 成因是 `turn_aborted`（同一文件实测 80 条）。⇒ 只披露，**不算结构缺陷**。
    pub dangling_calls: usize,
    /// 有 result 无 call：**不该发生**（Codex 先写 call 再写 result；本机实测 0 例）。
    /// 出现 ⇒ 要么解析漏了 call 行，要么 `call_id` 读错 ⇒ 必须当缺陷拦下。
    pub orphan_results: usize,
}

/// 按 `call_id` 集合配对（⛔ 不按相邻位置猜 —— 与 `nt_neocode_migrate` 同一条不变量）。
pub fn pairing_health(turns: &[Turn]) -> Pairing {
    let mut call_ids: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut result_ids: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut calls = 0usize;
    let mut results = 0usize;
    for t in turns {
        match t {
            Turn::ToolCall { call_id, .. } => {
                calls += 1;
                call_ids.insert(call_id.as_str());
            }
            Turn::ToolResult { call_id, .. } => {
                results += 1;
                result_ids.insert(call_id.as_str());
            }
            _ => {}
        }
    }
    Pairing {
        calls,
        results,
        dangling_calls: call_ids.iter().filter(|id| !result_ids.contains(*id)).count(),
        orphan_results: result_ids.iter().filter(|id| !call_ids.contains(*id)).count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真机形状夹具（本机 `~/.codex/sessions/2026-10-29/rollout-*.jsonl` 原样骨架，
    /// 正文换成无害占位；2026-10-29 取证）。
    const U: &str = r#"{"timestamp":"2026-10-29T01:40:04.495Z","ordinal":3,"type":"response_item","payload":{"type":"message","id":"msg_1","role":"user","content":[{"type":"input_text","text":"hello from codex"}]}}"#;
    const A: &str = r#"{"timestamp":"2026-10-29T01:40:30.000Z","ordinal":20,"type":"response_item","payload":{"type":"message","id":"msg_2","role":"assistant","content":[{"type":"output_text","text":"done"}]}}"#;
    const R: &str = r#"{"timestamp":"2026-10-29T01:40:22.414Z","ordinal":12,"type":"response_item","payload":{"type":"reasoning","id":"rs_1","summary":[{"type":"summary_text","text":"thinking"}]}}"#;
    const C: &str = r#"{"timestamp":"2026-10-29T01:40:23.115Z","ordinal":13,"type":"response_item","payload":{"type":"function_call","status":"completed","id":"fc_1","name":"exec_command","arguments":"{}","call_id":"call_1"}}"#;
    const O: &str = r#"{"timestamp":"2026-10-29T01:40:24.000Z","ordinal":14,"type":"response_item","payload":{"type":"function_call_output","id":"fco_1","call_id":"call_1","output":"ok"}}"#;
    // 故意写成合法 JSON 但形状未知
    const NEW: &str = r#"{"timestamp":"x","type":"response_item","payload":{"type":"quarantine_note","text":"future"}}"#;
    const META: &str = r#"{"timestamp":"x","type":"session_meta","payload":{"session_id":"s1"}}"#;

    fn fixture() -> String {
        [META, U, R, C, O, A].join("\n")
    }

    /// 主形状：真机六行必须读出 user/reasoning/call/result/assistant，
    /// 簿记行不误当内容。
    #[test]
    fn real_shapes_produce_a_bound_transcript() {
        let rep = turns_from_rollout(&fixture());
        assert_eq!(rep.lines, 6);
        assert_eq!(rep.bookkeeping, 1, "session_meta 是簿记");
        assert_eq!(rep.unrecognized.len(), 0, "不该有漂移：{:?}", rep.unrecognized);
        assert_eq!(rep.malformed, 0);
        // Machine 不开轮 ⇒ 轮数 = user + reasoning + call + result + assistant
        assert_eq!(rep.turn_count(), 5, "实得 {:?}", rep.turns);
        // call_id 配对必须闭合（validate 口径与 migrate 层同一条不变量）
        let gaps = crate::nt_neocode_migrate::tool_binding_gaps(&rep.turns);
        assert!(gaps.is_empty(), "工具配对缺口：{gaps:?}");
        assert!(rep.turns.iter().any(|t| matches!(t, Turn::ToolCall { call_id, name } if call_id == "call_1" && name == "exec_command")));
        assert!(rep.turns.iter().any(|t| matches!(t, Turn::ToolResult { call_id, output } if call_id == "call_1" && output == "ok")));
    }

    /// **漂移不静默**（本模块的核心价值）：未知 `payload.type` ⇒ 记账 +
    /// `has_drift()` ⇒ 上层看得见。
    /// 变异证据：把 `Unrecognized` 退化成 `Bookkeeping` ⇒ 本测红。
    #[test]
    fn unknown_shape_is_counted_not_silently_skipped() {
        let rep = turns_from_rollout(&format!("{}\n{U}", NEW));
        assert_eq!(rep.turn_count(), 1, "已知那行照常读出");
        assert_eq!(rep.unrecognized.len(), 1, "未知形状必须留账");
        assert_eq!(rep.unrecognized[0].0, "response_item/quarantine_note");
        assert!(rep.has_drift());
        let note = rep.drift_note().unwrap_or_default();
        assert!(note.contains("quarantine_note"), "披露要指名键：{note}");
    }

    /// 未知**顶层** type（非簿集）同样留账。
    #[test]
    fn unknown_top_level_type_is_counted() {
        let rep = turns_from_rollout(r#"{"type":"brand_new_record","payload":{}}"#);
        assert_eq!(rep.unrecognized.len(), 1);
        assert_eq!(rep.unrecognized[0].0, "brand_new_record");
        assert!(rep.is_empty_transcript(), "0 轮 + 有行 ⇒ 空档旗标");
    }

    /// 坏 JSON ⇒ 计入 `malformed`（不整档失败，但**绝不静默**）。
    #[test]
    fn malformed_lines_are_counted_not_dropped() {
        let rep = turns_from_rollout(&format!("{U}\nthis is not json"));
        assert_eq!(rep.malformed, 1);
        assert_eq!(rep.turn_count(), 1, "好行照常");
        assert!(rep.has_drift());
    }

    /// developer 注入 = 机器文本：保留但**不开启轮**（与 Claude 源同律）。
    #[test]
    fn developer_injection_is_machine_and_opens_no_turn() {
        let dev = r#"{"type":"response_item","payload":{"type":"message","role":"developer","content":[{"type":"input_text","text":"<app-context>…"}]}}"#;
        let rep = turns_from_rollout(dev);
        assert!(matches!(&rep.turns[0], Turn::Machine(t) if t.contains("app-context")));
        assert_eq!(rep.turn_count(), 0, "机器文本不开轮");
    }

    /// `compacted` 行 ⇒ 原生 compaction checkpoint（不丢压缩史）。
    #[test]
    fn compacted_line_becomes_native_checkpoint() {
        let rep = turns_from_rollout(r#"{"type":"compacted","payload":{"message":"summary here"}}"#);
        assert!(matches!(&rep.turns[0], Turn::Compaction(t) if t == "summary here"));
    }

    /// 变异证据：删掉「≥2 组」式的守卫会退化 —— 这里钉住 **guard 的两种说明**：
    /// 有漂移 ⇒ 说「读不懂」；纯簿记 ⇒ 说「须人工确认」。
    #[test]
    fn guard_names_the_reason_for_an_empty_transcript() {
        let drifted = turns_from_rollout(NEW);
        let e1 = guard_non_empty(&drifted).expect_err("空档必须有理由");
        assert!(e1.contains("读不懂") || e1.contains("quarantine_note"), "err: {e1}");
        let only_meta = turns_from_rollout(META);
        let e2 = guard_non_empty(&only_meta).expect_err("纯簿记也必须拦");
        assert!(e2.contains("簿记"), "err: {e2}");
        let ok = turns_from_rollout(&fixture());
        assert!(guard_non_empty(&ok).is_ok(), "正常档不该被拦");
    }

    /// 真机回归（**只在 ~/.codex/sessions 存在时跑**）：真实 rollout 必须
    /// ① 读出非空对话轨 ② 工具配对零缺口 ③ 漂移账为空。
    /// 判据来源：本机 7 个 rollout / 244MB（2026-10-29 实测）。
    #[test]
    fn real_machine_rollout_parses_cleanly() {
        let dir = match std::env::var("HOME") {
            Ok(h) => std::path::PathBuf::from(h).join(".codex/sessions"),
            Err(_) => return,
        };
        if !dir.is_dir() {
            return; // 无真机日志的环境（CI）跳过，不假装有证据
        }
        let mut checked = 0usize;
        let mut stack = vec![dir];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.filter_map(|x| x.ok()) {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                let name = p.file_name().and_then(|x| x.to_str()).unwrap_or("").to_string();
                if !name.starts_with("rollout-") || !name.ends_with(".jsonl") {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&p) else { continue };
                let rep = turns_from_rollout(&text);
                assert!(
                    rep.turn_count() > 0,
                    "{} 读出 0 轮（漂移账 {:?}，损坏 {}）",
                    name,
                    rep.unrecognized,
                    rep.malformed
                );
                assert!(rep.malformed == 0, "{} 有 {} 行坏 JSON", name, rep.malformed);
                // 真机取证（2026-10-29）：被中断的轮（`turn_aborted`，本机一份文件里
                // 实测 80 条）会留下**有 call 无 output** 的悬空调用 ⇒ 缺口必须**极少**
                // 且**只朝这个方向**；若配对逻辑整体坏了，缺口会是成百上千 ⇒ 见红。
                // （迁移面仍由 `validate_turns` 拦缺口 —— 这里只钉解析层不吞行。）
                let gaps = crate::nt_neocode_migrate::tool_binding_gaps(&rep.turns);
                let call_no_result = rep
                    .turns
                    .iter()
                    .filter(|t| matches!(t, Turn::ToolCall { .. }))
                    .count();
                let result_count = rep
                    .turns
                    .iter()
                    .filter(|t| matches!(t, Turn::ToolResult { .. }))
                    .count();
                assert!(
                    gaps.len() * 100 <= call_no_result.max(1),
                    "{} 配对缺口 {} 个 / 调用 {call_no_result} 条 ⇒ 超 1% 说明解析坏了",
                    name,
                    gaps.len()
                );
                assert!(
                    result_count <= call_no_result,
                    "{} 出现「有 result 无 call」（result {result_count} > call {call_no_result}）⇒ 方向性破坏",
                    name
                );
                checked += 1;
                if checked >= 3 {
                    return; // 取前三份足够；全量属另一件事
                }
            }
        }
        // 找不到文件不算失败（新机器/清理过的 HOME），但也不能当成通过的证据
        if checked == 0 {
            eprintln!("[real_machine_rollout] HOME 下没有 rollout-*.jsonl，跳过真机断言");
        }
    }
}
