//! `nt_dsh_session` — R3-a 会话读取器（copy-out 源端只读解析）。
//!
//! 范围：DSH `<harness>/sessions/<ws>/<uuid>/session.v4.jsonl.zstd`
//! → typed 事件（纯函数，无网络、无写库、**永不动原位**）。
//! 源清单正典见 `docs/architecture/DSH-HOME-MAP-2026-10-14.md`；
//! 执行票据见 `docs/architecture/TICKET-R3-MIGRATION-2026-10-15.md`。
//!
//! ## 格式（2026-10-15 只读实证）
//!
//! zstd 压缩的 JSONL，每行 `{"type","seq?","time?","data?|其余字段}`：
//! 首行通常是 `session{id,version,createdAt,cwd,…}` 头事件，之后是
//! `permission/preset` / `sandbox/mode` / `approval/policy` /
//! `model/selection{provider,model,…}` 等，大会话后续应有 message/tool 事件。
//!
//! ## 三条铁律
//!
//! 1. **未知 type 跳过并计数，永不炸**（版本向前兼容 —— 未知即停是错的，
//!    未知即炸更是错的；R3-b dry-run 靠 `unknown_counts` 报告它们）。
//! 2. **坏行/坏压缩显错不静默**（错误串带行号/原因；空文件是合法的 0 事件，
//!    不是“读到空就当没这回事”——调用方看 `total_lines` 区分）。
//! 3. **本模块只解析字节，不猜 DSH_HOME**（路径由调用方传入；`parse_*_file`
//!    只是“读调用方给的路径”这一层方便函数，不做任何家目录探测）。
//!
//! R3-b（dry-run 报告器）消费 [`ParsedSession`]；R3-c（导入器）只消费
//! `events` 中的已知事件 + `header`，未知事件永不进库。

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use crate::nt_error::NtBotError;

/// 已知事件类型（R3 票据映射草表 + 2026-10-15 大样本实证补齐的载荷型；
/// 之外的一律未知 —— 未知跳过计数铁律不变）。
const KNOWN_TYPES: &[&str] = &[
    "session",
    "session/end-seed",
    "permission/preset",
    "sandbox/mode",
    "approval/policy",
    "model/selection",
    // 载荷型（neobot-dev 活会话 `session-82197d1c` 实证，2026-10-15）：
    // `command/run{commandId,name,args}` ↔ `command/done{commandId,kind,text}`
    // 以 commandId 配平；`agent/inbox/spliced{inserted[]}` 携带消息正文
    // （`inserted[].role/content[]`，见 [`SplicedMessage`]）。
    "command/run",
    "command/done",
    "agent/inbox/spliced",
];

/// 单个 DSH 事件（已知 type；未知的不进此表，进 `unknown_counts`）。
#[derive(Debug, Clone)]
pub struct DshEvent {
    /// 即 JSON 行的 `type` 字段。
    pub etype: String,
    /// `seq`（头事件无此字段 ⇒ `None`）。
    pub seq: Option<i64>,
    /// `time`（头事件用 `createdAt` ⇒ `None`，看 [`DshHeader`]）。
    pub time: Option<i64>,
    /// `data`（缺省 ⇒ `Value::Null`；头事件的字段散在顶层，`data` 为 Null）。
    pub data: Value,
}

/// 会话头事件（`type == "session"` 首个）的结构化视图（未知字段不炸，
/// 只取 R3-c 建 `conversations` 行要用的；原行存 `raw` 备查）。
#[derive(Debug, Clone)]
pub struct DshHeader {
    pub id: String,
    pub version: Option<i64>,
    pub created_at: Option<i64>,
    pub cwd: Option<String>,
    pub agent_preset: Option<String>,
    /// 头事件原行（未知字段原样保留）。
    pub raw: Value,
}

/// R3-a 输出：头 + 已知事件 + 未知计数（R3-b/c 的唯一入口）。
#[derive(Debug, Clone)]
pub struct ParsedSession {
    /// 首个 `session` 事件（缺 ⇒ `None`；R3-c 建会话行时缺头即拒）。
    pub header: Option<DshHeader>,
    /// 已知事件（按文件序，含头事件行本身）。
    pub events: Vec<DshEvent>,
    /// 物理行数（含空行；`events + 未知 + 空行 == total_lines` 不恒成立 ——
    /// 空行两边都不进，只占行号）。
    pub total_lines: usize,
    /// 未知 type → 出现次数（**只增不炸**）。
    pub unknown_counts: HashMap<String, usize>,
}

impl ParsedSession {
    /// 已知事件数。
    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    /// 未知事件总数。
    pub fn unknown_total(&self) -> usize {
        self.unknown_counts.values().sum()
    }
}

fn as_i64(v: Option<&Value>) -> Option<i64> {
    v.and_then(Value::as_i64)
}

fn as_str(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str).map(str::to_owned)
}

/// zstd 字节 → UTF-8 文本（坏压缩/坏编码显错，错误串不含原文内容）。
pub fn decompress_zstd(bytes: &[u8]) -> Result<String, NtBotError> {
    if bytes.is_empty() {
        return Err(NtBotError::Codec(
            "dsh-session: 空输入不是合法的 zstd 流（0 字节）".to_owned(),
        ));
    }
    let raw: Vec<u8> =
        zstd::decode_all(bytes).map_err(|e| NtBotError::Codec(format!("dsh-session: zstd 解压失败: {e}")))?;
    String::from_utf8(raw)
        .map_err(|e| NtBotError::Codec(format!("dsh-session: 解压后不是 UTF-8: {e}")))
}

/// JSONL 文本 → [`ParsedSession`]（纯函数；坏行带行号显错）。
pub fn parse_jsonl(text: &str) -> Result<ParsedSession, NtBotError> {
    let mut events = Vec::new();
    let mut unknown_counts: HashMap<String, usize> = HashMap::new();
    let mut header: Option<DshHeader> = None;
    let mut total_lines = 0usize;

    for (idx, line) in text.lines().enumerate() {
        total_lines += 1;
        let lineno = idx + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(trimmed).map_err(|e| {
            NtBotError::Codec(format!("dsh-session: 第 {lineno} 行不是合法 JSON: {e}"))
        })?;
        let etype = v.get("type").and_then(Value::as_str).ok_or_else(|| {
            NtBotError::Codec(format!("dsh-session: 第 {lineno} 行缺 string 字段 `type`"))
        })?;
        if !KNOWN_TYPES.contains(&etype) {
            *unknown_counts.entry(etype.to_owned()).or_insert(0) += 1;
            continue;
        }
        let ev = DshEvent {
            etype: etype.to_owned(),
            seq: as_i64(v.get("seq")),
            time: as_i64(v.get("time")),
            data: v.get("data").cloned().unwrap_or(Value::Null),
        };
        if etype == "session" && header.is_none() {
            header = Some(DshHeader {
                id: v
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                version: as_i64(v.get("version")),
                created_at: as_i64(v.get("createdAt")),
                cwd: as_str(v.get("cwd")),
                agent_preset: as_str(v.get("agentPreset")),
                raw: v.clone(),
            });
        }
        events.push(ev);
    }

    Ok(ParsedSession {
        header,
        events,
        total_lines,
        unknown_counts,
    })
}

/// zstd 字节 → [`ParsedSession`]（R3-a 主入口：解压 + 逐行解析）。
pub fn parse_session_bytes(bytes: &[u8]) -> Result<ParsedSession, NtBotError> {
    let text = decompress_zstd(bytes)?;
    parse_jsonl(&text)
}

/// 调用方给定路径的文件 → [`ParsedSession`]（只读调用方路径，不探测家目录）。
pub fn parse_session_file(path: &Path) -> Result<ParsedSession, NtBotError> {
    let bytes = std::fs::read(path)
        .map_err(|e| NtBotError::Io(format!("dsh-session: 读文件失败: {e}")))?;
    parse_session_bytes(&bytes)
}

// ── 载荷型事件的类型化视图（R3-c 导入器消费；形状以活会话实证为准） ──

/// `agent/inbox/spliced` 里一条插入消息（`inserted[]` 之一）。
#[derive(Debug, Clone)]
pub struct SplicedMessage {
    /// DSH 侧角色（原样；R3-c 只收 `user`/`assistant`，其余跳过计数）。
    pub role: String,
    /// `content[]` 中 `type=="text"` 块的文本按序拼接（`\n` 连接）。
    pub text: String,
    /// DSH 侧消息 id（`inserted[].id`；缺 ⇒ 空串，不编）。
    pub msg_id: String,
    /// 是否含非文本块（附件/图片等 —— R3 只记引用不搬二进制，见票据非目标）。
    pub has_non_text: bool,
}

/// 提取某事件携带的插入消息（非 spliced 事件 ⇒ 空）。
pub fn spliced_messages(ev: &DshEvent) -> Vec<SplicedMessage> {
    if ev.etype != "agent/inbox/spliced" {
        return Vec::new();
    }
    let Some(inserted) = ev.data.get("inserted").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in inserted {
        let role = item
            .get("role")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let msg_id = item
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let mut texts = Vec::new();
        let mut has_non_text = false;
        if let Some(blocks) = item.get("content").and_then(Value::as_array) {
            for b in blocks {
                if b.get("type").and_then(Value::as_str) == Some("text") {
                    if let Some(t) = b.get("text").and_then(Value::as_str) {
                        texts.push(t.to_owned());
                    }
                } else {
                    has_non_text = true;
                }
            }
        }
        out.push(SplicedMessage {
            role,
            text: texts.join("\n"),
            msg_id,
            has_non_text,
        });
    }
    out
}

/// `command/run`（调用侧；配平键 `command_id`，空白键拒收 —— 空白键与
/// 任何空白键“配上”，配平即造假，与 `record_tool_calls` 同律）。
#[derive(Debug, Clone)]
pub struct CommandRun {
    pub command_id: String,
    pub name: String,
    pub args: String,
}

/// `command/done`（结果侧；`kind` 如 `success`，`text` 为结果文本）。
#[derive(Debug, Clone)]
pub struct CommandDone {
    pub command_id: String,
    pub kind: String,
    pub text: String,
}

/// 从事件提调用侧（字段缺/键空 ⇒ `None`，由配平计入孤儿，不炸）。
pub fn command_run_of(ev: &DshEvent) -> Option<CommandRun> {
    if ev.etype != "command/run" {
        return None;
    }
    let id = ev
        .data
        .get("commandId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned();
    if id.is_empty() {
        return None;
    }
    Some(CommandRun {
        command_id: id,
        name: as_str(ev.data.get("name")).unwrap_or_default(),
        args: as_str(ev.data.get("args")).unwrap_or_default(),
    })
}

/// 从事件提结果侧（同上，键空 ⇒ `None`）。
pub fn command_done_of(ev: &DshEvent) -> Option<CommandDone> {
    if ev.etype != "command/done" {
        return None;
    }
    let id = ev
        .data
        .get("commandId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned();
    if id.is_empty() {
        return None;
    }
    Some(CommandDone {
        command_id: id,
        kind: as_str(ev.data.get("kind")).unwrap_or_default(),
        text: as_str(ev.data.get("text")).unwrap_or_default(),
    })
}

/// 配平结果（GAP-1 同语义：调用与结果以 id 双向对齐；孤儿结果
/// 记 `outcome_unknown`，**不编造调用**；孤儿调用同样只记不补结果）。
#[derive(Debug, Default)]
pub struct CommandPairing {
    /// 配上的调用对（run, done）——按 run 出现序。
    pub pairs: Vec<(CommandRun, CommandDone)>,
    /// 有调用无结果的（等结果未落，或会话中途结束）。
    pub orphan_runs: Vec<CommandRun>,
    /// 有结果无调用的（调用事件缺失 —— 结果是真的，调用不编）。
    pub orphan_dones: Vec<CommandDone>,
}

/// 配平给定事件序列中的命令（纯函数；同 id 多 run 取首个，多 done 取首个，
/// 多余的各记孤儿 —— 压缩重复键会销毁证据）。
pub fn pair_commands(events: &[DshEvent]) -> CommandPairing {
    let mut runs: Vec<CommandRun> = Vec::new();
    let mut dones: Vec<CommandDone> = Vec::new();
    for ev in events {
        if let Some(r) = command_run_of(ev) {
            runs.push(r);
        } else if let Some(d) = command_done_of(ev) {
            dones.push(d);
        }
    }
    let mut out = CommandPairing::default();
    let mut used_done = vec![false; dones.len()];
    for r in runs {
        let mut hit = None;
        for (i, d) in dones.iter().enumerate() {
            if !used_done[i] && d.command_id == r.command_id {
                hit = Some(i);
                break;
            }
        }
        match hit {
            Some(i) => {
                used_done[i] = true;
                out.pairs.push((r, dones[i].clone()));
            }
            None => out.orphan_runs.push(r),
        }
    }
    for (i, d) in dones.into_iter().enumerate() {
        if !used_done[i] {
            out.orphan_dones.push(d);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{parse_jsonl, parse_session_bytes};

    /// 真样本形状（2026-10-15 `/tmp` 拷贝只读实测的头 5 事件，原样内嵌为夹具；
    /// cwd 脱敏为占位，结构/字段名与实测一字不差）。
    const SAMPLE_5: &str = concat!(
        "{\"type\":\"session\",\"version\":4,\"id\":\"session-355bfa44-40a9-400d-bad5-3e7f444e7866\",\"createdAt\":1791637776980,\"cwd\":\"/PLACEHOLDER/default-workspace\",\"isSeeded\":false,\"delegationDepth\":0,\"agentPreset\":\"standard\"}\n",
        "{\"type\":\"permission/preset\",\"seq\":0,\"time\":1791637776981,\"data\":{\"preset\":\"workspace-write\"}}\n",
        "{\"type\":\"sandbox/mode\",\"seq\":1,\"time\":1791637776982,\"data\":{\"mode\":\"workspace-write\"}}\n",
        "{\"type\":\"approval/policy\",\"seq\":2,\"time\":1791637776982,\"data\":{\"policy\":\"ask\"}}\n",
        "{\"type\":\"model/selection\",\"seq\":3,\"time\":1791637833466,\"data\":{\"provider\":\"deepseek-official\",\"model\":\"deepseek-flash\",\"reasoningEffort\":\"max\"}}\n",
    );

    #[test]
    fn 真样本_五头事件全解析() {
        let parsed = parse_jsonl(SAMPLE_5).expect("真样本应全解析");
        assert_eq!(parsed.total_lines, 5, "行数");
        assert_eq!(parsed.event_count(), 5, "5 事件全是已知的");
        assert_eq!(parsed.unknown_total(), 0, "真样本无未知 type");
        let header = parsed.header.expect("首行 session 头必须被提取");
        assert_eq!(
            header.id, "session-355bfa44-40a9-400d-bad5-3e7f444e7866",
            "会话 id 原样"
        );
        assert_eq!(header.version, Some(4));
        assert_eq!(header.agent_preset.as_deref(), Some("standard"));
        // zstd 往返：同一文本压缩后再解，事件一致（压缩在测试内现做，
        // 不存二进制夹具 —— 二进制夹具过期无声，文本夹具可读）。
        let compressed =
            zstd::encode_all(SAMPLE_5.as_bytes(), 0).expect("测试内压缩应成功");
        let reparsed = parse_session_bytes(&compressed).expect("压缩往返应解析");
        assert_eq!(reparsed.event_count(), 5);
        assert_eq!(
            reparsed.header.expect("往返头").id, header.id,
            "往返头 id 一致"
        );
    }

    #[test]
    fn 未知type跳过并计数_永不炸() {
        let text = concat!(
            "{\"type\":\"session\",\"version\":4,\"id\":\"s1\",\"createdAt\":1}\n",
            "{\"type\":\"message/user\",\"seq\":4,\"time\":2,\"data\":{\"text\":\"hi\"}}\n",
            "{\"type\":\"tool/call\",\"seq\":5,\"time\":3,\"data\":{}}\n",
            "{\"type\":\"message/user\",\"seq\":6,\"time\":4,\"data\":{\"text\":\"again\"}}\n",
            "{\"type\":\"approval/policy\",\"seq\":7,\"time\":5,\"data\":{\"policy\":\"ask\"}}\n",
        );
        let parsed = parse_jsonl(text).expect("未知 type 永不炸");
        assert_eq!(parsed.event_count(), 2, "只收已知 2 事件");
        assert_eq!(parsed.unknown_total(), 3, "未知 3 行全计数");
        assert_eq!(parsed.unknown_counts.get("message/user"), Some(&2));
        assert_eq!(parsed.unknown_counts.get("tool/call"), Some(&1));
    }

    #[test]
    fn 坏行显错不静默_带行号() {
        let text = concat!(
            "{\"type\":\"session\",\"version\":4,\"id\":\"s1\"}\n",
            "THIS IS NOT JSON\n",
            "{\"type\":\"approval/policy\",\"seq\":1,\"data\":{}}\n",
        );
        let err = parse_jsonl(text).expect_err("坏行必须显错，不能静默跳过");
        let msg = err.to_string();
        assert!(
            msg.contains('2'),
            "错误串必须带行号（第 2 行坏）：{msg}"
        );
    }

    #[test]
    fn 缺type字段显错() {
        let err = parse_jsonl("{\"seq\":0}\n").expect_err("缺 type 必须显错");
        assert!(
            err.to_string().contains("type"),
            "错误串必须点名缺的字段：{err}"
        );
    }

    #[test]
    fn 坏压缩显错不panic() {
        let err = parse_session_bytes(b"definitely-not-zstd-bytes........")
            .expect_err("坏压缩必须显错");
        assert!(
            err.to_string().contains("zstd"),
            "错误串必须点名 zstd：{err}"
        );
        let empty = parse_session_bytes(b"").expect_err("空输入必须显错");
        assert!(
            empty.to_string().contains('0'),
            "空输入错误串应说明 0 字节：{empty}"
        );
    }

    #[test]
    fn 空文本是合法的零事件() {
        let parsed = parse_jsonl("").expect("空文本合法");
        assert_eq!(parsed.event_count(), 0);
        assert!(parsed.header.is_none());
    }

    /// 大样本实证形（`session-82197d1c` 真事件脱敏内嵌：command 配平对 +
    /// spliced 用户文本 + end-seed 生命周期标记）。
    const BIG_SAMPLE: &str = concat!(
        "{\"type\":\"session\",\"version\":4,\"id\":\"sess-big\",\"createdAt\":100,\"cwd\":\"/w\",\"agentPreset\":\"standard\"}\n",
        "{\"type\":\"permission/preset\",\"seq\":0,\"time\":101,\"data\":{\"preset\":\"workspace-write\"}}\n",
        "{\"type\":\"session/end-seed\",\"seq\":3,\"time\":102,\"data\":{}}\n",
        "{\"type\":\"command/run\",\"seq\":4,\"time\":103,\"data\":{\"commandId\":\"cmd-1\",\"name\":\"permission\",\"args\":\" danger-full-access\",\"source\":{\"kind\":\"user\"}}}\n",
        "{\"type\":\"agent/inbox/spliced\",\"seq\":8,\"time\":104,\"data\":{\"target\":\"next-step\",\"start\":0,\"inserted\":[{\"content\":[{\"type\":\"text\",\"text\":\"The approval policy changed.\"}],\"source\":{\"kind\":\"user-approval\"},\"role\":\"user\",\"id\":\"msg-1\"}]}}\n",
        "{\"type\":\"command/done\",\"seq\":9,\"time\":105,\"data\":{\"commandId\":\"cmd-1\",\"kind\":\"success\",\"text\":\"preset danger-full-access\"}}\n",
        "{\"type\":\"command/run\",\"seq\":10,\"time\":106,\"data\":{\"commandId\":\"cmd-2\",\"name\":\"permission\",\"args\":\" read-only\",\"source\":{\"kind\":\"user\"}}}\n",
        "{\"type\":\"command/done\",\"seq\":11,\"time\":107,\"data\":{\"commandId\":\"cmd-ghost\",\"kind\":\"success\",\"text\":\"无调用的结果\"}}\n",
    );

    #[test]
    fn 载荷型事件进已知集_真形解析() {
        use super::{command_done_of, command_run_of, pair_commands, spliced_messages};
        let parsed = parse_jsonl(BIG_SAMPLE).expect("大样本形应全解析");
        assert_eq!(parsed.event_count(), 8, "8 行全已知");
        assert_eq!(parsed.unknown_total(), 0, "载荷型不再算未知");
        // spliced 文本原样。
        let spliced: Vec<_> = parsed
            .events
            .iter()
            .flat_map(spliced_messages)
            .collect();
        assert_eq!(spliced.len(), 1, "一条插入消息");
        assert_eq!(spliced[0].role, "user");
        assert_eq!(spliced[0].text, "The approval policy changed.");
        assert_eq!(spliced[0].msg_id, "msg-1");
        // 非 spliced 事件提消息为空。
        assert!(spliced_messages(&parsed.events[0]).is_empty());
        // run/done 提首字段。
        let run = command_run_of(&parsed.events[3]).expect("run 应提取");
        assert_eq!(run.command_id, "cmd-1");
        assert_eq!(run.name, "permission");
        let done = command_done_of(&parsed.events[5]).expect("done 应提取");
        assert_eq!(done.kind, "success");
        // 配平：cmd-1 成对，cmd-2 孤儿调用，cmd-ghost 孤儿结果。
        let pairing = pair_commands(&parsed.events);
        assert_eq!(pairing.pairs.len(), 1, "cmd-1 成对");
        assert_eq!(pairing.pairs[0].0.command_id, "cmd-1");
        assert_eq!(pairing.pairs[0].1.text, "preset danger-full-access");
        assert_eq!(pairing.orphan_runs.len(), 1, "cmd-2 无结果");
        assert_eq!(pairing.orphan_runs[0].command_id, "cmd-2");
        assert_eq!(pairing.orphan_dones.len(), 1, "cmd-ghost 无调用");
        assert_eq!(pairing.orphan_dones[0].command_id, "cmd-ghost");
    }

    #[test]
    #[allow(non_snake_case)]
    fn 空commandId两边都不认_防假配平() {
        use super::{command_done_of, command_run_of, parse_jsonl};
        let text = concat!(
            "{\"type\":\"command/run\",\"seq\":0,\"data\":{\"commandId\":\"  \",\"name\":\"x\"}}\n",
            "{\"type\":\"command/done\",\"seq\":1,\"data\":{\"commandId\":\"\",\"kind\":\"success\"}}\n",
        );
        let parsed = parse_jsonl(text).expect("空键行仍是已知事件");
        assert_eq!(parsed.event_count(), 2, "行数在，但提不出来");
        assert!(command_run_of(&parsed.events[0]).is_none(), "空白键拒收");
        assert!(command_done_of(&parsed.events[1]).is_none(), "空键拒收");
    }

    #[test]
    fn 非文本块标记不丢数() {
        use super::spliced_messages;
        let text = "{\"type\":\"agent/inbox/spliced\",\"seq\":0,\"data\":{\"inserted\":[{\"role\":\"user\",\"id\":\"m\",\"content\":[{\"type\":\"image\",\"url\":\"f.png\"}]}]}}\n";
        let parsed = parse_jsonl(text).expect("图片块行应解析");
        let msgs = spliced_messages(&parsed.events[0]);
        assert_eq!(msgs.len(), 1);
        assert!(msgs[0].text.is_empty(), "无文本块则文本空");
        assert!(msgs[0].has_non_text, "非文本块必须标记");
    }

    /// R3 抽样门：真会话夹符（脱敏 cwd 后）可被 parse_session_bytes 全解析，
    /// 未知 type 为零，命令配对与 spliced 消息与期望报告一致。
    /// 夹具：`tests/fixtures/parity-session-door.jsonl`（5 个会话，38 行）
    /// + `tests/fixtures/parity-session-door.expect.json`（期望报告）。
    #[test]
    #[allow(non_snake_case)]
    fn 真会话夹符_R3抽样_脱敏后可解析() {
        use super::{pair_commands, parse_session_bytes, spliced_messages};

        let jsonl = include_str!("../tests/fixtures/parity-session-door.jsonl");
        let compressed =
            zstd::encode_all(jsonl.as_bytes(), 0).expect("测试内压缩应成功");
        let parsed = parse_session_bytes(&compressed).expect("真会话夹符应全解析");

        // 总行数：5+4+4+21+4 = 38
        assert_eq!(
            parsed.total_lines, 38,
            "总行数应等于 5 个会话行数之和：{:?}",
            parsed.total_lines
        );
        assert_eq!(
            parsed.unknown_total(), 0,
            "全部已知 type，无未知：{:?}",
            parsed.unknown_counts
        );

        // Header 取首个 session 事件，cwd 应被脱敏
        let header = parsed.header.expect("首行 session 头必须被提取");
        assert_eq!(header.version, Some(4));
        assert_eq!(
            header.cwd.as_deref(),
            Some("/PLACEHOLDER/deepseek-harness/default-workspace"),
            "cwd 应被脱敏为占位：{:?}",
            header.cwd
        );

        // spliced 消息：只有 session-82197d1c 有 2 条 user 消息
        let spliced: Vec<_> = parsed
            .events
            .iter()
            .flat_map(spliced_messages)
            .collect();
        assert_eq!(
            spliced.len(), 2,
            "两条 spliced 消息：{:?}",
            spliced.iter().map(|m| m.text.as_str()).collect::<Vec<_>>()
        );
        assert_eq!(spliced[0].role, "user");
        assert!(!spliced[0].msg_id.is_empty(), "msg_id 应非空：{:?}", spliced[0].msg_id);
        assert!(spliced[0].text.contains("approval policy changed"));

        // 命令配对：3 对（cmd-1/2/3 均成对），无孤儿
        let pairing = pair_commands(&parsed.events);
        assert_eq!(
            pairing.pairs.len(), 3,
            "3 个命令成对：{:?}",
            pairing.pairs.iter().map(|(r, d)| (r.command_id.as_str(), d.command_id.as_str())).collect::<Vec<_>>()
        );
        assert_eq!(
            pairing.orphan_runs.len(), 0,
            "无孤儿调用：{:?}",
            pairing.orphan_runs
        );
        assert_eq!(
            pairing.orphan_dones.len(), 0,
            "无孤儿结果：{:?}",
            pairing.orphan_dones
        );

        // policies：1+1+1+3+1 = 7
        let policies = parsed
            .events
            .iter()
            .filter(|e| e.etype == "approval/policy")
            .count();
        assert_eq!(policies, 7, "approval/policy 计数应为 7：{}", policies);
    }
}
