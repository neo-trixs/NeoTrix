//! R3 抽样门：真会话夹符验证（集成测试，不编译 src/ #[cfg(test)] 模块，
//! 避免他窗 WIP 的 trade_api_url 字段不一致导致编译失败）。
//!
//! 验证 `tests/fixtures/parity-session-door.jsonl`（5 个真会话，脱敏 cwd 后）
//! 可被 `parse_session_bytes` 全解析，命令配对与 spliced 消息与期望报告一致。

use neotrix_neobot::nt_dsh_session::{pair_commands, parse_session_bytes, spliced_messages};

const EXPECTED_TOTAL_LINES: usize = 38; // 5+4+4+21+4
const EXPECTED_MESSAGES: usize = 2; // 只有 session-82197d1c 有 2 条 spliced 消息
const EXPECTED_PAIRED: usize = 3; // cmd-1/2/3 均成对
const EXPECTED_POLICIES: usize = 7; // 1+1+1+3+1

#[test]
#[allow(non_snake_case)]
fn 真会话夹符_R3抽样_脱敏后可解析() {
    let jsonl = include_str!("fixtures/parity-session-door.jsonl");
    let compressed =
        zstd::encode_all(jsonl.as_bytes(), 0).expect("测试内压缩应成功");
    let parsed = parse_session_bytes(&compressed).expect("真会话夹符应全解析");

    assert_eq!(
        parsed.total_lines, EXPECTED_TOTAL_LINES,
        "总行数应等于 5 个会话行数之和"
    );
    assert_eq!(
        parsed.unknown_total(), 0,
        "全部已知 type，无未知"
    );

    // Header 取首个 session 事件，cwd 应被脱敏
    let header = parsed.header.expect("首行 session 头必须被提取");
    assert_eq!(header.version, Some(4));
    assert_eq!(
        header.cwd.as_deref(),
        Some("/PLACEHOLDER/deepseek-harness/default-workspace"),
        "cwd 应被脱敏为占位"
    );

    // spliced 消息：2 条 user 消息
    let spliced: Vec<_> = parsed.events.iter().flat_map(spliced_messages).collect();
    assert_eq!(
        spliced.len(), EXPECTED_MESSAGES,
        "两条 spliced 消息"
    );
    assert_eq!(spliced[0].role, "user");
    assert!(spliced[0].text.contains("approval policy changed"));

    // 命令配对：3 对，无孤儿
    let pairing = pair_commands(&parsed.events);
    assert_eq!(
        pairing.pairs.len(), EXPECTED_PAIRED,
        "3 个命令成对"
    );
    assert_eq!(pairing.orphan_runs.len(), 0, "无孤儿调用");
    assert_eq!(pairing.orphan_dones.len(), 0, "无孤儿结果");

    // policies：7
    let policies = parsed
        .events
        .iter()
        .filter(|e| e.etype == "approval/policy")
        .count();
    assert_eq!(policies, EXPECTED_POLICIES, "approval/policy 计数应为 7");
}
