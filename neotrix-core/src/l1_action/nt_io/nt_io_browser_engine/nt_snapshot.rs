//! nt_snapshot — EVO-04 步骤1：原子 DOM 快照表（jev-ultrafast 思想）。
//!
//! 把 [`PageSnapshot`] 压成 `[id] type name/value` 文本表：链接与表单字段
//! 统一编号（`L<n>` 链接，`F<fi>#<li>` 字段），行数上限 [`MAX_ROWS`]，
//! 只发可见文本（标题＋表），无截图默认环。`resolve` 按 id 查表：命中回 id，
//! 未命中报错（未知 id、越界下标、形态非法的 id 一律不回显）。
//! 注意：`resolve` **不**把 id 映回 selector 语义（那一步未做），元素定位
//! 由浏览器端按表内下标自行解引用；口径见
//! `docs/architecture/BROWSER-ACTION-SPACE-INVENTORY-2026-10-21.md`。
//! 同步纯逻辑，无 IO。

use super::types::{FormSpec, LinkRef, PageSnapshot};

/// 快照表行数上限。
pub const MAX_ROWS: usize = 200;

/// 目标 id 解析错误：表外 id 一律报错，不回显。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ResolveError {
    /// id 形态非法：既不是 `L<n>` 也不是 `F<fi>#<li>`。
    #[error("malformed target id: {0} (expected L<n> or F<form>#<field>)")]
    MalformedId(String),
    /// id 形态合法但不在快照表内（未知 id 或越界下标）。
    #[error("target id not in snapshot table: {0} (unknown id or index out of range)")]
    UnknownId(String),
}

/// id 形态判定：只判形状（`L<n>` / `F<fi>#<li>`），不判是否存在。
fn is_table_id(id: &str) -> bool {
    fn all_digits(s: &str) -> bool {
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
    }
    if let Some(rest) = id.strip_prefix('L') {
        return all_digits(rest);
    }
    if let Some(rest) = id.strip_prefix('F') {
        if let Some((form, field)) = rest.split_once('#') {
            return all_digits(form) && all_digits(field);
        }
    }
    false
}

/// 快照表（文本＋id 索引）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotTable {
    /// 渲染文本（`[id] type name/value` 每行一条）。
    pub text: String,
    /// id 顺序表（行号即 id 序号）。
    pub ids: Vec<String>,
}

impl SnapshotTable {
    pub fn row_count(&self) -> usize {
        self.ids.len()
    }

    /// 按 id 取回元素定位（链接 href / 字段 `form#field`）。
    ///
    /// 表外 id 一律 Err：未知 id、越界下标、形态非法的 id 都不回显，
    /// 免得模型给的自由文本被当成已确认的目标。命中时的返回值与旧版一致
    /// （仍是 id 本身），被接受与被拒的 id 集合也与旧版完全相同。
    pub fn resolve(&self, id: &str) -> Result<String, ResolveError> {
        if self.ids.iter().any(|i| i == id) {
            Ok(id.to_owned())
        } else if is_table_id(id) {
            Err(ResolveError::UnknownId(id.to_owned()))
        } else {
            Err(ResolveError::MalformedId(id.to_owned()))
        }
    }
}

fn push_row(text: &mut String, ids: &mut Vec<String>, id: String, kind: &str, name: &str) {
    ids.push(id.clone());
    text.push('[');
    text.push_str(&id);
    text.push_str("] ");
    text.push_str(kind);
    text.push(' ');
    text.push_str(name);
    text.push('\n');
}

/// 链接行名：text 为空时回落 href（截 60 字）。
fn link_name(link: &LinkRef) -> String {
    let t = link.text.trim();
    if t.is_empty() {
        link.href.chars().take(60).collect()
    } else {
        t.chars().take(60).collect()
    }
}

/// 字段行名：`form[action] name=value`（各截 40 字）。
fn field_name(form: &FormSpec, fi: usize, name: &str, value: &str) -> String {
    let act: String = form.action.chars().take(40).collect();
    let name: String = name.chars().take(40).collect();
    let value: String = value.chars().take(40).collect();
    format!("F{fi}[{act}] {name}={value}")
}

/// 从快照构建元素表（链接优先，字段随后；超限截断）。
pub fn build_table(snap: &PageSnapshot) -> SnapshotTable {
    let mut text = String::new();
    let mut ids = Vec::new();
    for (i, link) in snap.links.iter().enumerate() {
        if ids.len() >= MAX_ROWS {
            break;
        }
        push_row(&mut text, &mut ids, format!("L{i}"), "link", &link_name(link));
    }
    for (fi, form) in snap.forms.iter().enumerate() {
        for (li, field) in form.fields.iter().enumerate() {
            if ids.len() >= MAX_ROWS {
                break;
            }
            push_row(
                &mut text,
                &mut ids,
                format!("F{fi}#{li}"),
                "field",
                &field_name(form, fi, &field.name, &field.value),
            );
        }
    }
    SnapshotTable { text, ids }
}

// ============================================================================
// EVO-04 步骤2：单 RTT 操作包（数据契约；引擎映射在浏览器窗 e2e 时接入）
// ============================================================================

/// 单请求操作包：一次往返只带一个 op（禁多 op 打包）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SingleOp {
    /// 快照序号（执行前与引擎侧序号比对，不一致即 stale）。
    pub snapshot_seq: u64,
    /// 操作动词（click/type/select/press…，与 BrowserAction 动作名同义）。
    pub operation: String,
    /// 目标元素 id（`L<n>` / `F<fi>#<li>`）。
    pub target_id: String,
}

impl SingleOp {
    /// 构造（空动词/空目标拒绝，防无头请求）。
    pub fn new(snapshot_seq: u64, operation: impl Into<String>, target_id: impl Into<String>) -> Option<Self> {
        let operation = operation.into();
        let target_id = target_id.into();
        if operation.is_empty() || target_id.is_empty() {
            return None;
        }
        Some(Self { snapshot_seq, operation, target_id })
    }

    /// 绑定快照表校验（目标必须在表中，否则疑似过期 DOM）。
    pub fn bind(&self, table: &SnapshotTable, engine_seq: u64) -> Result<(), SnapshotError> {
        if self.snapshot_seq != engine_seq {
            return Err(SnapshotError::Stale);
        }
        if table.resolve(&self.target_id).is_err() {
            return Err(SnapshotError::Occluded);
        }
        Ok(())
    }
}

/// 快照错误（步骤3 校验双检）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotError {
    /// 序号漂移（页面已变）。
    Stale,
    /// 目标不在表（遮挡/移除）。
    Occluded,
}

// ============================================================================
// EVO-04 步骤3：按需等待（无截图默认环；等待只在 combobox/异步处加）
// ============================================================================

/// combobox 展开等待（ms）。
pub const COMBOBOX_WAIT_MS: u64 = 200;
/// 其余操作等待上限（ms）。
pub const DEFAULT_WAIT_MS: u64 = 50;

/// 按需等待量（combobox 200ms，其余 50ms 上限；纯函数）。
pub fn wait_for(operation: &str) -> u64 {
    if operation.eq_ignore_ascii_case("select") || operation.eq_ignore_ascii_case("combobox") {
        COMBOBOX_WAIT_MS
    } else {
        DEFAULT_WAIT_MS
    }
}

#[cfg(test)]
mod tests {
    use super::super::types::{FormField, FormSpec, LinkRef, PageSnapshot};
    use super::*;

    fn snap() -> PageSnapshot {
        PageSnapshot {
            url: "https://x.test/".to_owned(),
            title: Some("t".to_owned()),
            text: "hi".to_owned(),
            raw_html: String::new(),
            http_status: Some(200),
            links: vec![
                LinkRef { index: 0, text: "go".to_owned(), href: "https://x.test/a".to_owned() },
                LinkRef { index: 1, text: String::new(), href: "https://x.test/b".to_owned() },
            ],
            forms: vec![FormSpec {
                index: 0,
                action: "/s".to_owned(),
                method: "get".to_owned(),
                fields: vec![FormField {
                    name: "q".to_owned(),
                    kind: "text".to_owned(),
                    value: String::new(),
                }],
            }],
        }
    }

    #[test]
    fn table_rows_and_ids_stable() {
        let t = build_table(&snap());
        assert_eq!(t.row_count(), 3);
        assert!(t.text.contains("[L0] link go"));
        assert!(t.text.contains("[L1] link https://x.test/b"));
        assert!(t.text.contains("[F0#0] field"));
        assert_eq!(t.resolve("L0"), Ok("L0".to_owned()));
        assert_eq!(t.resolve("F0#0"), Ok("F0#0".to_owned()));
        assert!(t.resolve("Z9").is_err());
    }

    // 已知 id 仍按原语义取回（值不变）；表外 id 一律明确 Err，不回显。
    #[test]
    fn resolve_known_id_keeps_old_semantics() {
        let t = build_table(&snap());
        assert_eq!(t.resolve("L0"), Ok("L0".to_owned()));
        assert_eq!(t.resolve("L1"), Ok("L1".to_owned()));
        assert_eq!(t.resolve("F0#0"), Ok("F0#0".to_owned()));
    }

    #[test]
    fn resolve_unknown_id_errors_instead_of_echoing() {
        let t = build_table(&snap());
        // 形态合法但不在表内（未知 id / 越界下标）。
        assert_eq!(
            t.resolve("L9"),
            Err(ResolveError::UnknownId("L9".to_owned()))
        );
        assert_eq!(
            t.resolve("F0#9"),
            Err(ResolveError::UnknownId("F0#9".to_owned()))
        );
        // 形态非法（空串、缺下标、错前缀）。
        assert_eq!(
            t.resolve(""),
            Err(ResolveError::MalformedId(String::new()))
        );
        assert_eq!(
            t.resolve("Z9"),
            Err(ResolveError::MalformedId("Z9".to_owned()))
        );
        assert_eq!(
            t.resolve("L"),
            Err(ResolveError::MalformedId("L".to_owned()))
        );
        assert_eq!(
            t.resolve("F0#"),
            Err(ResolveError::MalformedId("F0#".to_owned()))
        );
        assert_eq!(
            t.resolve("F#0"),
            Err(ResolveError::MalformedId("F#0".to_owned()))
        );
    }

    #[test]
    fn resolve_error_message_names_the_offending_id() {
        let t = build_table(&snap());
        let msg = t.resolve("L9").unwrap_err().to_string();
        assert!(msg.contains("L9"), "msg={msg}");
        assert!(msg.contains("not in snapshot table"), "msg={msg}");
        let msg2 = t.resolve("Z9").unwrap_err().to_string();
        assert!(msg2.contains("Z9"), "msg2={msg2}");
        assert!(msg2.contains("malformed"), "msg2={msg2}");
    }

    // 空表：任何 id 都不该被当成有效目标。
    #[test]
    fn resolve_on_empty_table_always_errors() {
        let t = build_table(&PageSnapshot {
            url: String::new(),
            title: None,
            text: String::new(),
            links: Vec::new(),
            forms: Vec::new(),
            raw_html: String::new(),
            http_status: None,
        });
        assert_eq!(t.row_count(), 0);
        assert!(t.resolve("L0").is_err());
        assert!(t.resolve("F0#0").is_err());
    }

    #[test]
    fn empty_snapshot_empty_table() {
        let s = PageSnapshot {
            url: String::new(),
            title: None,
            text: String::new(),
            links: Vec::new(),
            forms: Vec::new(),
            raw_html: String::new(),
            http_status: None,
        };
        let t = build_table(&s);
        assert_eq!(t.row_count(), 0);
        assert!(t.text.is_empty());
    }

    #[test]
    fn rows_truncate_at_max() {
        let mut s = snap();
        s.links = (0..300)
            .map(|i| LinkRef { index: i, text: format!("l{i}"), href: format!("https://x.test/{i}") })
            .collect();
        let t = build_table(&s);
        assert_eq!(t.row_count(), MAX_ROWS);
    }

    #[test]
    fn long_names_truncated() {
        let s = PageSnapshot {
            url: String::new(),
            title: None,
            text: String::new(),
            links: vec![LinkRef { index: 0, text: "a".repeat(100), href: "h".to_owned() }],
            forms: Vec::new(),
            raw_html: String::new(),
            http_status: None,
        };
        let t = build_table(&s);
        let line = t.text.lines().next().unwrap_or("");
        assert!(line.len() < "[L0] link ".len() + 61);
    }

    #[test]
    fn single_op_rejects_empty() {
        assert!(SingleOp::new(1, "", "L0").is_none());
        assert!(SingleOp::new(1, "click", "").is_none());
        assert!(SingleOp::new(1, "click", "L0").is_some());
    }

    #[test]
    fn bind_checks_seq_then_target() {
        let t = build_table(&snap());
        let op = SingleOp::new(7, "click", "L0").unwrap_or(SingleOp {
            snapshot_seq: 0,
            operation: String::new(),
            target_id: String::new(),
        });
        assert_eq!(op.bind(&t, 8), Err(SnapshotError::Stale));
        let ghost = SingleOp::new(7, "click", "L9").unwrap_or(SingleOp {
            snapshot_seq: 0,
            operation: String::new(),
            target_id: String::new(),
        });
        assert_eq!(ghost.bind(&t, 7), Err(SnapshotError::Occluded));
        assert!(op.bind(&t, 7).is_ok());
    }

    #[test]
    fn wait_policy_on_demand() {
        assert_eq!(wait_for("select"), COMBOBOX_WAIT_MS);
        assert_eq!(wait_for("ComboBox"), COMBOBOX_WAIT_MS);
        assert_eq!(wait_for("click"), DEFAULT_WAIT_MS);
    }
}
