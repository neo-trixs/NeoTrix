//! # nt_neocli_trace_query —— 轨迹查询谓词＋热点聚合（纯规则，E9 后半）
//!
//! ## 吸收来源
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT）`docs/interaction.en.md`
//! 「Trajectory scene」节（CODE-ENFORCED）：
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | `/` 查询行：`tool:` `kind:` `turn:` `err:` 等前缀，AND 叠加，命中就地高亮 | 「Query line: `tool:` `kind:` `turn:` `err:` `run:` `>10s` `tok>1k` prefixes, ANDed together; hits highlight in place」 | [`Query::parse`]＋[`Query::matches`] |
//! | 热点视图排序循环（time / count / tokens） | 「Cycle sorting (time / count / tokens)」 | [`HotspotSort`]（见下"口径裁决"） |
//!
//! ## 口径裁决（三问，写死不再改）
//!
//! 1. **谓词只用 `TraceRow` 现有字段**：`tool:` 查 label 子串、
//!    `kind:` 判种类相等、`turn:` 判轮次相等、`err:` 判 failed 标记。
//!    上游的 `>10s`（时长）/`tok>1k`（token）**本轮不做** ——
//!    `TraceRow` 无 duration/tokens 字段，加字段会炸现有 9 个 trajectory 测试
//!    的结构体字面量。等行形态扩展时再加谓词，不提前透支。
//! 2. **未知前缀是解析错误，不是静默忽略**：`tol:foo` 若当无事发生，
//!    用户永远发现不了拼写错（沉默即纵容）。`parse` 返回 `Err(QueryError)`，
//!    调用方展示后继续（查询失败≠会话失败）。
//! 3. **空查询＝全匹配，空结果＝空 Vec**：空串无谓词可违反 ⇒ 全过；
//!    谓词全过但无行 ⇒ 空 Vec（"无命中"是合法结果，不是错误）。
//!    与 `turn_bounds` 的 `None`＝非法输入区分（非法输入走 Err）。
//!
//! ## 热点口径
//!
//! 按 `(kind, label)` 分组；每组记 `count`（行数）、`span_ms`（首末时间差）、
//! `first_idx`（首次出现下标）。排序三档：
//! - `Count`：行数降序（并列按首次出现升序，保证**全序稳定**）；
//! - `Span`：时间跨度降序（并列同上）；
//! - `Recency`：首次出现**降序**（新事在前；上游 time 档的本地解释 ——
//!   无 wall-clock 聚合口径时的诚实替代，文档写明非等价）。
//!
//! ⚠️ 上游 tokens 档**无对应**（行无 token 字段）—— 不伪造"按 token 排"。
//!
//! ## Safety
//!
//! 纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

use super::nt_neocli_trajectory::{TraceKind, TraceRow};

// ============================================================================
// 查询谓词
// ============================================================================

/// 原子谓词（v1：仅 `TraceRow` 现有字段可判定的四种）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Predicate {
    /// `tool:<substr>` —— label 含子串（大小写敏感，与上游一致；
    /// 大小写折叠是展示层的事，不进判据）。
    ToolContains(String),
    /// `kind:<name>` —— tool/llm/decision/error/other 全小写名。
    KindIs(TraceKind),
    /// `turn:<n>` —— 非数字 ⇒ 解析错误（不猜 0）。
    TurnIs(usize),
    /// `err:` —— failed 标记为真（无参数；`err:x` 非法）。
    IsError,
}

/// 查询解析错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueryError {
    /// 未知前缀（如 `tol:`）。
    UnknownPrefix { token: String },
    /// `kind:` 值不在枚举内。
    UnknownKind { value: String },
    /// `turn:` 非数字。
    BadTurn { value: String },
    /// `err:` 带了参数。
    ErrTakesNoArg { token: String },
}

/// 查询：一组 AND 叠加的谓词。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub predicates: Vec<Predicate>,
}

impl Query {
    /// 解析查询串（空白切 token）。空串 ⇒ 空谓词（全匹配）。
    ///
    /// 有 `:` 的 token 按 `prefix:value` 切（首个冒号处）；
    /// 无冒号的 token ⇒ `UnknownPrefix` 错误（裸词不猜含义）。
    pub fn parse(s: &str) -> Result<Self, QueryError> {
        let mut predicates = Vec::new();
        for tok in s.split_whitespace() {
            if tok.is_empty() {
                continue;
            }
            let (prefix, value) = match tok.find(':') {
                Some(i) => (&tok[..i], &tok[i + 1..]),
                None => {
                    return Err(QueryError::UnknownPrefix {
                        token: tok.to_string(),
                    })
                }
            };
            match prefix {
                "tool" => predicates.push(Predicate::ToolContains(value.to_string())),
                "kind" => {
                    let k = match value {
                        "tool" => TraceKind::Tool,
                        "llm" => TraceKind::Llm,
                        "decision" => TraceKind::Decision,
                        "error" => TraceKind::Error,
                        "other" => TraceKind::Other,
                        _ => {
                            return Err(QueryError::UnknownKind {
                                value: value.to_string(),
                            })
                        }
                    };
                    predicates.push(Predicate::KindIs(k));
                }
                "turn" => match value.parse::<usize>() {
                    Ok(n) => predicates.push(Predicate::TurnIs(n)),
                    Err(_) => {
                        return Err(QueryError::BadTurn {
                            value: value.to_string(),
                        })
                    }
                },
                "err" => {
                    if value.is_empty() {
                        predicates.push(Predicate::IsError);
                    } else {
                        return Err(QueryError::ErrTakesNoArg {
                            token: tok.to_string(),
                        });
                    }
                }
                _ => {
                    return Err(QueryError::UnknownPrefix {
                        token: tok.to_string(),
                    })
                }
            }
        }
        Ok(Query { predicates })
    }

    /// 单行是否命中（全部谓词 AND）。
    pub fn matches(&self, row: &TraceRow) -> bool {
        self.predicates.iter().all(|p| match p {
            Predicate::ToolContains(s) => row.label.contains(s.as_str()),
            Predicate::KindIs(k) => row.kind == *k,
            Predicate::TurnIs(n) => row.turn == *n,
            Predicate::IsError => row.failed,
        })
    }

    /// 过滤：返回命中下标（升序）。
    pub fn filter(&self, rows: &[TraceRow]) -> Vec<usize> {
        rows.iter()
            .enumerate()
            .filter(|(_, r)| self.matches(r))
            .map(|(i, _)| i)
            .collect()
    }

    /// 是否空查询（全匹配）。
    pub fn is_empty(&self) -> bool {
        self.predicates.is_empty()
    }
}

// ============================================================================
// 热点聚合
// ============================================================================

/// 热点（一组同 `(kind, label)` 行）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hotspot {
    pub kind: TraceKind,
    pub label: String,
    pub count: usize,
    pub span_ms: u64,
    pub first_idx: usize,
}

/// 热点排序。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotspotSort {
    /// 行数降序（并列按首次出现升序 —— 全序，无非确定性）。
    Count,
    /// 时间跨度降序（并列同上）。
    Span,
    /// 首次出现降序（新事在前）。
    Recency,
}

/// 聚合热点（保首次出现序，排序由调用方选）。
pub fn hotspots(rows: &[TraceRow]) -> Vec<Hotspot> {
    let mut order: Vec<(TraceKind, String)> = Vec::new();
    let mut map: std::collections::HashMap<(TraceKind, String), (usize, u64, u64, usize)> =
        std::collections::HashMap::new();
    for (i, r) in rows.iter().enumerate() {
        let key = (r.kind, r.label.clone());
        map.entry(key.clone())
            .and_modify(|e| {
                e.0 += 1;
                e.2 = r.t_ms;
            })
            .or_insert_with(|| {
                order.push(key);
                (1, r.t_ms, r.t_ms, i)
            });
    }
    let mut out: Vec<Hotspot> = Vec::new();
    for key in order {
        if let Some((count, first_ms, last_ms, first_idx)) = map.remove(&key) {
            out.push(Hotspot {
                kind: key.0,
                label: key.1,
                count,
                span_ms: last_ms.saturating_sub(first_ms),
                first_idx,
            });
        }
    }
    out
}

/// 排序（稳定＋全序：并列一律按 `first_idx` 升序，无随机）。
pub fn sort_hotspots(mut v: Vec<Hotspot>, sort: HotspotSort) -> Vec<Hotspot> {
    v.sort_by(|a, b| match sort {
        HotspotSort::Count => b
            .count
            .cmp(&a.count)
            .then_with(|| a.first_idx.cmp(&b.first_idx)),
        HotspotSort::Span => b
            .span_ms
            .cmp(&a.span_ms)
            .then_with(|| a.first_idx.cmp(&b.first_idx)),
        HotspotSort::Recency => b.first_idx.cmp(&a.first_idx),
    });
    v
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn row(t: u64, turn: usize, kind: TraceKind, label: &str, failed: bool) -> TraceRow {
        TraceRow {
            t_ms: t,
            turn,
            kind,
            label: label.to_string(),
            failed,
        }
    }

    fn sample() -> Vec<TraceRow> {
        vec![
            row(0, 0, TraceKind::Tool, "shell-ls", false),
            row(100, 0, TraceKind::Llm, "opus", false),
            row(200, 1, TraceKind::Tool, "shell-cargo", true),
            row(300, 1, TraceKind::Error, "compile", true),
            row(400, 2, TraceKind::Decision, "retry", false),
        ]
    }

    // ── 解析 ───────────────────────────────────────────────────────────

    #[test]
    fn parse_four_prefixes() {
        let q = Query::parse("tool:shell kind:tool turn:1 err:").expect("parse");
        assert_eq!(q.predicates.len(), 4);
    }

    #[test]
    fn parse_empty_is_match_all() {
        let q = Query::parse("").expect("parse");
        assert!(q.is_empty());
        let q2 = Query::parse("   ").expect("parse");
        assert!(q2.is_empty());
    }

    #[test]
    fn parse_unknown_prefix_is_error_not_silent() {
        // ★ 拼错前缀不得静默忽略（沉默即纵容）
        assert!(matches!(
            Query::parse("tol:shell"),
            Err(QueryError::UnknownPrefix { .. })
        ));
        assert!(matches!(
            Query::parse("shell"),
            Err(QueryError::UnknownPrefix { .. })
        ));
    }

    #[test]
    fn parse_bad_values_are_errors() {
        assert!(matches!(
            Query::parse("kind:nope"),
            Err(QueryError::UnknownKind { .. })
        ));
        assert!(matches!(
            Query::parse("turn:abc"),
            Err(QueryError::BadTurn { .. })
        ));
        assert!(matches!(
            Query::parse("err:x"),
            Err(QueryError::ErrTakesNoArg { .. })
        ));
    }

    // ── 匹配 ───────────────────────────────────────────────────────────

    #[test]
    fn predicates_and_together() {
        let rows = sample();
        let q = Query::parse("tool:shell turn:1").expect("parse");
        assert_eq!(q.filter(&rows), vec![2]);
    }

    #[test]
    fn err_flag_matches_failed_mark() {
        let rows = sample();
        let q = Query::parse("err:").expect("parse");
        assert_eq!(q.filter(&rows), vec![2, 3]);
    }

    #[test]
    fn empty_query_matches_all() {
        let rows = sample();
        let q = Query::parse("").expect("parse");
        assert_eq!(q.filter(&rows), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn no_hit_is_empty_vec_not_error() {
        // ★ "无命中"是合法结果，不是错误
        let rows = sample();
        let q = Query::parse("tool:zzz").expect("parse");
        assert_eq!(q.filter(&rows), Vec::<usize>::new());
    }

    #[test]
    fn kind_match_is_exact() {
        let rows = sample();
        let q = Query::parse("kind:tool").expect("parse");
        assert_eq!(q.filter(&rows), vec![0, 2]);
    }

    // ── 热点 ───────────────────────────────────────────────────────────

    #[test]
    fn hotspots_group_and_count() {
        let rows = vec![
            row(0, 0, TraceKind::Tool, "shell", false),
            row(50, 0, TraceKind::Tool, "shell", false),
            row(100, 1, TraceKind::Llm, "opus", false),
        ];
        let hs = hotspots(&rows);
        assert_eq!(hs.len(), 2);
        assert_eq!(hs[0].count, 2);
        assert_eq!(hs[0].span_ms, 50);
        assert_eq!(hs[0].first_idx, 0);
        assert_eq!(hs[1].count, 1);
    }

    #[test]
    fn sort_count_desc_tiebreak_stable() {
        let rows = vec![
            row(0, 0, TraceKind::Tool, "b", false),
            row(10, 0, TraceKind::Tool, "a", false),
            row(20, 0, TraceKind::Tool, "b", false),
        ];
        let sorted = sort_hotspots(hotspots(&rows), HotspotSort::Count);
        assert_eq!(sorted[0].label, "b");
        assert_eq!(sorted[1].label, "a");
    }

    #[test]
    fn sort_recency_newest_first() {
        let rows = vec![
            row(0, 0, TraceKind::Tool, "old", false),
            row(100, 1, TraceKind::Tool, "new", false),
        ];
        let sorted = sort_hotspots(hotspots(&rows), HotspotSort::Recency);
        assert_eq!(sorted[0].label, "new");
    }

    #[test]
    fn hotspots_empty_in_empty_out() {
        assert!(hotspots(&[]).is_empty());
        assert!(sort_hotspots(vec![], HotspotSort::Count).is_empty());
    }
}
