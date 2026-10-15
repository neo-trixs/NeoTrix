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

/// 已知事件类型（R3 票据映射草表覆盖的集合；之外的一律未知）。
const KNOWN_TYPES: &[&str] = &[
    "session",
    "permission/preset",
    "sandbox/mode",
    "approval/policy",
    "model/selection",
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
}
