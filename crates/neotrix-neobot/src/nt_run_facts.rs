//! `nt_run_facts` —— 轮级事实侧录（H-D 前件 A）。
//!
//! `run_trace` 刻意不带 cost/token/latency（`trace_does_not_invent_per_run_cost`
//! 立规：ledger 无 task_id 外键，硬拼就是编数）。本模块补那块缺口，但**不碰
//! ledger 表**：事实以 task_id 为键另存 `run_facts` 表（整行 upsert），
//! 与 ledger 的会话口径账互为对照（对不上即信号，不是 bug）。
//!
//! 字段只取内环手边事实（引擎名/模型名/用量加总/跳时延加总/工具链原文序），
//! 不估算、不定价（定价是 `nt_prices` + ledger 的事）。

/// 一轮的事实行（`task_id` 主键；同轮重记整行覆盖）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunFacts {
    pub task_id: String,
    pub engine: String,
    pub model: String,
    pub in_tokens: i64,
    pub out_tokens: i64,
    pub latency_ms: i64,
    /// 工具调用原文序（含重复；对照两轮"走了哪条路"用，判重是调用方的事）。
    pub tool_chain: Vec<String>,
    /// 终态字面（`TurnStatus::as_str` 原样）。
    pub status: String,
}

impl RunFacts {
    /// 工具链 JSON 形态（落库列；空链即 `[]`）。
    pub fn tool_chain_json(&self) -> String {
        serde_json::to_string(&self.tool_chain).unwrap_or_else(|_| "[]".to_owned())
    }

    /// 反向解析（非法 JSON 即 `None` —— 调用方按"链缺失"处理，不猜）。
    pub fn parse_tool_chain(raw: &str) -> Option<Vec<String>> {
        let value: serde_json::Value = serde_json::from_str(raw).ok()?;
        let array = value.as_array()?;
        let mut chain = Vec::with_capacity(array.len());
        for item in array {
            chain.push(item.as_str()?.to_owned());
        }
        Some(chain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_chain_json_roundtrip() {
        let facts = RunFacts {
            task_id: "t".to_owned(),
            engine: "e".to_owned(),
            model: "m".to_owned(),
            in_tokens: 1,
            out_tokens: 2,
            latency_ms: 3,
            tool_chain: vec!["bash".to_owned(), "set_turn_status".to_owned()],
            status: "done".to_owned(),
        };
        let raw = facts.tool_chain_json();
        assert_eq!(RunFacts::parse_tool_chain(&raw), Some(facts.tool_chain.clone()));
        assert_eq!(RunFacts::parse_tool_chain("[]"), Some(Vec::new()));
        assert_eq!(RunFacts::parse_tool_chain("not json"), None);
        // 工具名里的引号必须转义（不断 JSON）。
        let tricky = RunFacts { tool_chain: vec!["a\"b\\c".to_owned()], ..facts.clone() };
        let raw = tricky.tool_chain_json();
        assert_eq!(RunFacts::parse_tool_chain(&raw), Some(tricky.tool_chain));
    }
}
