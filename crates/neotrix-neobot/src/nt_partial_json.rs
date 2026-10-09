//! `nt_partial_json` — 流式工具参数的**截断回收**。
//!
//! # 吸收源与许可
//!
//! 吸收自 [thesysdev/openui](https://github.com/thesysdev/openui)（MIT）
//! `packages/lang-core/src/parser/statements.ts::autoClose` 与
//! `lexer.ts` 的字符串扫描。
//!
//! **本仓有意偏离上游一处**（见下「⛔ 为什么不补字符串」）：上游把未闭合的
//! 字符串**补齐**（`out += inStr`），因为它的消费场景是**渲染**——半个标题
//! 画出来比不画好。本模块的消费场景是**执行工具**——半个 `edit_file.old`
//! 拿去匹配是灾难。⇒ **未闭合字符串一律丢弃，绝不补齐。**
//!
//! # 为什么需要它（缺陷取证，不是设想）
//!
//! `nt_http_engine.rs::decode_tool_call` 此前是：
//! `serde_json::from_str(arguments).unwrap_or(Value::Null)`。
//!
//! `arguments` 是**流式拼接**的字符串（`accumulate_tool_calls` 逐片
//! `push_str`），所以 `finish_reason == "length"`（`max_tokens` 截断）时
//! 它**必然**是残缺 JSON ⇒ 整份参数塌成 `Null` ⇒ 执行器报
//! `file tool requires {path}`——**哪怕 `path` 已经完整抵达了**。
//! 报错点名了错的字段，模型据此重试时会去补 `path`，而真正缺的是
//! 被截断的 `content`。⇒ 一次截断浪费一整轮，且误导方向相反。
//!
//! OpenUI 对同一问题的做法是「流式优先」：`autoClose` 补齐括号后照常解析，
//! 未解析引用先变占位符（`Ph`），随流补齐。本模块取其**保守版**：
//! 只回收**已经完整抵达**的成员，不造半个值。
//!
//! # 不变量（全部有单测锁）
//!
//! ① **合法 JSON 原样返回**，`truncated == false`（不做任何改写）。
//! ② **绝不产出未闭合字符串的值** ⇒ 半个 `content` 当作「没有 `content`」，
//!    而不是「有一个截断的 `content`」。
//! ③ **绝不编造字段名**：只保留原文里出现过且其值已完整抵达的成员。
//! ④ **回收不出就返回 `None`** ⇒ 调用方保留原行为（`Null`），不猜。

use serde_json::Value;

/// 一次截断回收的结果。
#[derive(Debug, Clone, PartialEq)]
pub struct Salvaged {
    /// 回收出的参数值（`truncated == false` 时即原文解析结果）。
    pub value: Value,
    /// 原文是否**不是**完整 JSON（被 `max_tokens` 等截断）。
    pub truncated: bool,
    /// 是否因为「值不完整」而**丢弃了尾部成员**。
    ///
    /// 与 `truncated` 的区别：`truncated` 只说「原文残缺」，
    /// 本字段说「我们因此少给了模型一个字段」⇒ 审计要分清
    /// 「原样送达」与「我们替模型截了尾」。
    pub dropped_tail: bool,
}

/// 未闭合字符串的位置标记（用于「⛔ 不补字符串」的判定）。
const _: () = {
    // 占位常量：文档里的不变量由下方 `scan` 的实现 + 单测共同保证。
};

/// 扫描到的一个「可安全切分点」：此刻 `raw[..offset]` 是一个**完整**的
/// JSON 前缀（不在字符串内），补上 `stack` 里的闭括号即可解析。
#[derive(Debug, Clone)]
struct CutPoint {
    /// 切分位置（字节偏移，切点本身**不含**）。
    offset: usize,
    /// 该位置尚未闭合的括号栈（从外到内），用于按逆序补 `}` / `]`。
    stack: Vec<u8>,
}

/// JSON 空白（RFC 8259）。
fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}

/// 给定切分点，补齐闭括号后尝试解析。
fn try_cut(raw: &str, cut: &CutPoint) -> Option<Value> {
    let mut buf = String::with_capacity(raw.len() + 8);
    buf.push_str(&raw[..cut.offset]);
    for open in cut.stack.iter().rev() {
        buf.push(match open {
            b'{' => '}',
            b'[' => ']',
            // `collect_cuts` 只压入 `{` / `[`，此处不可达。
            _ => return None,
        });
    }
    serde_json::from_str::<Value>(&buf).ok()
}

/// 解析一个**完整**的 JSON 值，返回它与结束位置。
///
/// 与 `serde_json` 的区别：⛔ **不**做错误恢复 —— 任何残缺都返回 `None`。
/// 「能不能救」由 [`collect_cuts`] 决定；本函数只回答「这段本身合法吗」。
///
/// `value` 为 `None` 表示「这里没有值」（调用方据此判定不可救）。
fn parse_value(b: &[u8], mut i: usize, stack: &mut Vec<u8>) -> Option<(Option<serde_json::Value>, usize)> {
    while i < b.len() && is_ws(b[i]) {
        i += 1;
    }
    if i >= b.len() {
        return Some((None, i));
    }
    match b[i] {
        b'{' => {
            stack.push(b'{');
            i += 1;
            let mut map = serde_json::Map::new();
            loop {
                while i < b.len() && is_ws(b[i]) {
                    i += 1;
                }
                if i >= b.len() {
                    return Some((None, i)); // 缺 `}`
                }
                if b[i] == b'}' {
                    stack.pop();
                    i += 1;
                    return Some((Some(serde_json::Value::Object(map)), i));
                }
                // 键
                if b[i] != b'"' {
                    return None; // 非法：对象键必须是字符串
                }
                let (key, next) = parse_string(b, i)?;
                let Some(key) = key else { return Some((None, i)) };
                i = next;
                while i < b.len() && is_ws(b[i]) {
                    i += 1;
                }
                if i >= b.len() || b[i] != b':' {
                    return Some((None, i)); // 缺 `:` ⇒ 该成员不完整
                }
                i += 1;
                // 值
                let (val, next) = parse_value(b, i, stack)?;
                let Some(val) = val else {
                    return Some((Some(serde_json::Value::Object(map)), i));
                };
                map.insert(key, val);
                i = next;
                while i < b.len() && is_ws(b[i]) {
                    i += 1;
                }
                if i >= b.len() {
                    return Some((None, i)); // 缺 `,` 或 `}`
                }
                match b[i] {
                    b',' => i += 1,
                    b'}' => {
                        stack.pop();
                        i += 1;
                        return Some((Some(serde_json::Value::Object(map)), i));
                    }
                    _ => return None, // 非法
                }
            }
        }
        b'[' => {
            stack.push(b'[');
            i += 1;
            let mut arr = Vec::new();
            loop {
                while i < b.len() && is_ws(b[i]) {
                    i += 1;
                }
                if i >= b.len() {
                    return Some((None, i));
                }
                if b[i] == b']' {
                    stack.pop();
                    i += 1;
                    return Some((Some(serde_json::Value::Array(arr)), i));
                }
                let (val, next) = parse_value(b, i, stack)?;
                let Some(val) = val else {
                    return Some((Some(serde_json::Value::Array(arr)), i));
                };
                arr.push(val);
                i = next;
                while i < b.len() && is_ws(b[i]) {
                    i += 1;
                }
                if i >= b.len() {
                    return Some((None, i));
                }
                match b[i] {
                    b',' => i += 1,
                    b']' => {
                        stack.pop();
                        i += 1;
                        return Some((Some(serde_json::Value::Array(arr)), i));
                    }
                    _ => return None,
                }
            }
        }
        b'"' => {
            let (s, next) = parse_string(b, i)?;
            match s {
                Some(s) => Some((Some(serde_json::Value::String(s)), next)),
                None => Some((None, i)), // ⛔ 未闭合字符串：不补齐（见模块头）
            }
        }
        b't' | b'f' | b'n' => {
            let lit: &[u8] = if b[i] == b't' { b"true" } else if b[i] == b'f' { b"false" } else { b"null" };
            if b.len() - i >= lit.len() && &b[i..i + lit.len()] == lit {
                let v = match lit[0] {
                    b't' => serde_json::Value::Bool(true),
                    b'f' => serde_json::Value::Bool(false),
                    _ => serde_json::Value::Null,
                };
                Some((Some(v), i + lit.len()))
            } else if b.len() > i && b[i..].starts_with(&lit[..lit.len().min(b.len() - i)]) {
                // 关键字本身被截断（`tr` / `fal`）
                Some((None, i))
            } else {
                None
            }
        }
        b'-' | b'0'..=b'9' => {
            let start = i;
            if b[i] == b'-' {
                i += 1;
            }
            while i < b.len() && (b[i].is_ascii_digit() || matches!(b[i], b'.' | b'e' | b'E' | b'+' | b'-')) {
                i += 1;
            }
            if i == start {
                return None;
            }
            match std::str::from_utf8(&b[start..i]).ok().and_then(|t| t.parse::<f64>().ok()) {
                Some(n) => Some((Some(serde_json::Number::from_f64(n).map(serde_json::Value::Number).unwrap_or(serde_json::Value::Null)), i)),
                // 数字被截断成 `1.` / `1e`
                None => Some((None, i)),
            }
        }
        _ => None,
    }
}

/// 解析一个 JSON 字符串字面量（`i` 指向起始 `"`）。
///
/// 返回 `(None, ..)` 表示**未闭合** —— ⛔ 绝不返回半个字符串。
fn parse_string(b: &[u8], mut i: usize) -> Option<(Option<String>, usize)> {
    debug_assert_eq!(b.get(i), Some(&b'"'));
    i += 1;
    let mut out = String::new();
    while i < b.len() {
        match b[i] {
            b'"' => return Some((Some(out), i + 1)),
            b'\\' => {
                i += 1;
                if i >= b.len() {
                    return Some((None, i)); // 转义被截断
                }
                let c = b[i];
                i += 1;
                match c {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b't' => out.push('\t'),
                    b'r' => out.push('\r'),
                    b'b' => out.push('\u{8}'),
                    b'f' => out.push('\u{c}'),
                    b'u' => {
                        if i + 4 > b.len() {
                            return Some((None, i));
                        }
                        let hex = std::str::from_utf8(&b[i..i + 4]).ok()?;
                        let code = u32::from_str_radix(hex, 16).ok()?;
                        out.push(char::from_u32(code)?);
                        i += 4;
                    }
                    _ => return None, // 非法转义
                }
            }
            _ => {
                let start = i;
                while i < b.len() && b[i] != b'"' && b[i] != b'\\' {
                    i += 1;
                }
                out.push_str(std::str::from_utf8(&b[start..i]).ok()?);
            }
        }
    }
    Some((None, i)) // ⛔ 未闭合
}

/// 收集所有「此处已有**至少一个完整成员**」的切分点。
///
/// # ⛔ 只下探**一层**（根容器的直接成员/元素），绝不下探进成员的值
///
/// 这是本模块最重要的一条纪律，且是**刻意**的不对称设计：
///
/// 成员的值只要**不完整**，整支丢弃（不抢救它的内部）。
/// 理由是**副作用语义**：`{"items":[{...},{...},{半截}` 抢救出 2 个元素，
/// 模型却以为 3 个都下达了 ⇒ 工具执行 2 个副作用而第 3 个静默消失。
/// 「少一个字段」（报 `requires items`，模型重试）与
/// 「少一个元素」（看起来成功、实际漏做）**不是同一种错**，
/// 后者危险得多 ⇒ 统一取「宁可少字段，不半截列表」。
///
/// 根容器本身例外：顶层是数组时（`[1,2,3`）它**就是** arguments 本身，
/// 已完整的元素可以保留。
fn collect_cuts(raw: &str) -> Vec<CutPoint> {
    let b = raw.as_bytes();
    let mut i = 0usize;
    while i < b.len() && is_ws(b[i]) {
        i += 1;
    }
    if i >= b.len() {
        return Vec::new();
    }
    let mut stack: Vec<u8> = Vec::new();
    let mut cuts: Vec<CutPoint> = Vec::new();
    match b[i] {
        b'{' => {
            stack.push(b'{');
            i += 1;
            let mut done = 0usize;
            loop {
                while i < b.len() && is_ws(b[i]) {
                    i += 1;
                }
                if i >= b.len() || b[i] == b'}' {
                    return cuts; // 正常收尾或未闭合
                }
                if b[i] != b'"' {
                    return cuts;
                }
                let (key, next) = match parse_string(b, i) {
                    Some((Some(k), n)) => (k, n),
                    _ => return cuts, // 键不完整 ⇒ 停
                };
                i = next;
                while i < b.len() && is_ws(b[i]) {
                    i += 1;
                }
                if i >= b.len() || b[i] != b':' {
                    return cuts;
                }
                i += 1;
                let (val, after) = match parse_value(b, i, &mut Vec::new()) {
                    Some(v) => v,
                    None => return cuts,
                };
                if val.is_none() {
                    // 该成员的值不完整 ⇒ 停在此处（⛔ 不抢救它的内部）。
                    if done > 0 {
                        cuts.push(CutPoint { offset: i, stack: stack.clone() });
                    }
                    return cuts;
                }
                let _ = key;
                done += 1;
                cuts.push(CutPoint { offset: after, stack: stack.clone() });
                i = after;
                while i < b.len() && is_ws(b[i]) {
                    i += 1;
                }
                if i >= b.len() {
                    return cuts;
                }
                if b[i] == b',' {
                    i += 1;
                    continue;
                }
                return cuts; // `}` 或非法
            }
        }
        b'[' => {
            stack.push(b'[');
            i += 1;
            let mut done = 0usize;
            loop {
                while i < b.len() && is_ws(b[i]) {
                    i += 1;
                }
                if i >= b.len() || b[i] == b']' {
                    return cuts;
                }
                let (val, after) = match parse_value(b, i, &mut Vec::new()) {
                    Some(v) => v,
                    None => return cuts,
                };
                if val.is_none() {
                    if done > 0 {
                        cuts.push(CutPoint { offset: i, stack: stack.clone() });
                    }
                    return cuts;
                }
                done += 1;
                cuts.push(CutPoint { offset: after, stack: stack.clone() });
                i = after;
                while i < b.len() && is_ws(b[i]) {
                    i += 1;
                }
                if i >= b.len() {
                    return cuts;
                }
                if b[i] == b',' {
                    i += 1;
                    continue;
                }
                return cuts;
            }
        }
        _ => Vec::new(),
    }
}

/// 回收被截断的工具参数 JSON。
///
/// - 原文是**完整合法 JSON** ⇒ 原样返回，`truncated = false`、`dropped_tail = false`；
/// - 原文**被截断**且至少有一个成员完整抵达 ⇒ 返回救回的部分，`truncated = true`；
/// - 原文**残缺到没有任何完整成员**，或**非法** ⇒ `None`（调用方保留原行为，不猜）。
///
/// # Examples
///
/// ```
/// use neotrix_neobot::nt_partial_json::salvage_tool_args;
///
/// // 完整 JSON：原样。
/// let s = salvage_tool_args(r#"{"path":"a.txt","content":"hi"}"#).unwrap();
/// assert!(!s.truncated);
/// assert_eq!(s.value["path"], "a.txt");
///
/// // 被截断：`path` 完整、`content` 只写了一半。
/// let s = salvage_tool_args(r#"{"path":"a.txt","content":"half writ"#).unwrap();
/// assert!(s.truncated && s.dropped_tail);
/// assert_eq!(s.value["path"], "a.txt");      // 救回来了
/// assert!(s.value.get("content").is_none()); // 半个字符串不编造
///
/// // 一个完整成员都没有 ⇒ 不返回空壳。
/// assert!(salvage_tool_args(r#"{"content":"half"#).is_none());
/// ```
pub fn salvage_tool_args(raw: &str) -> Option<Salvaged> {
    if let Ok(value) = serde_json::from_str::<Value>(raw) {
        return Some(Salvaged { value, truncated: false, dropped_tail: false });
    }
    let trimmed_len = raw.trim_end().len();
    let cuts = collect_cuts(raw);
    for cut in cuts.iter().rev() {
        if cut.offset == 0 {
            continue;
        }
        if let Some(value) = try_cut(raw, cut) {
            return Some(Salvaged {
                value,
                truncated: true,
                dropped_tail: cut.offset < trimmed_len,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── 不变量 ①：合法 JSON 原样返回 ──────────────────────────────────
    #[test]
    fn 合法json原样返回且不改写() {
        let raw = r#"{"path":"a.txt","content":"hi","nested":{"k":[1,2,3]}}"#;
        let s = salvage_tool_args(raw).expect("应解析成功");
        assert!(!s.truncated, "完整 JSON 不得报截断");
        assert!(!s.dropped_tail);
        assert_eq!(s.value, serde_json::json!({"path":"a.txt","content":"hi","nested":{"k":[1,2,3]}}));
    }

    #[test]
    fn 合法json的键序不被改动() {
        // 上游 OpenUI 用 stableStringify 做缓存键；本仓不重排键序
        // （执行端按名取值，键序无语义）—— 但**不得**顺手排序，那会
        // 让 transcript 回放与原文不一致。
        let raw = r#"{"z":1,"a":2,"m":3}"#;
        let s = salvage_tool_args(raw).expect("ok");
        let keys: Vec<&str> = s.value.as_object().expect("object").keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["z", "a", "m"], "键序必须与原文一致");
    }

    // ── 不变量 ②：绝不补未闭合字符串 ─────────────────────────────────
    #[test]
    fn 未闭合字符串不补齐而是丢弃() {
        let s = salvage_tool_args(r#"{"path":"a.txt","content":"half writ"#).expect("应救回 path");
        assert!(s.truncated, "必须报截断");
        assert!(s.dropped_tail, "丢了尾部成员 ⇒ 必须报 dropped_tail");
        assert_eq!(s.value["path"], "a.txt", "完整抵达的字段必须救回");
        assert!(
            s.value.get("content").is_none(),
            "⛔ 半个字符串绝不可作为值交付（edit_file 会拿它去匹配）"
        );
    }

    #[test]
    fn 只有未闭合字符串时整个对象不可救() {
        // 唯一成员就是那个半截字符串 ⇒ 没有任何完整字段 ⇒ 交回 None。
        assert!(
            salvage_tool_args(r#"{"content":"half"#).is_none(),
            "没有任何完整成员时不得返回空壳对象冒充成功"
        );
    }

    #[test]
    fn 截断在转义序列中间也不补() {
        // `"a\"` —— 反斜杠已消耗，字符串仍未闭合 ⇒ 同上处理。
        let s = salvage_tool_args(r#"{"path":"a","content":"x\"#);
        assert!(s.is_none() || s.expect("x").value.get("content").is_none());
    }

    // ── 不变量 ③：不编造字段名 ───────────────────────────────────────
    #[test]
    fn 键名写了一半不编造该键() {
        let s = salvage_tool_args(r#"{"path":"a.txt","cont"#).expect("path 完整");
        assert_eq!(s.value["path"], "a.txt");
        assert!(
            !s.value.as_object().expect("object").contains_key("cont"),
            "⛔ 半截键名不得作为字段交付"
        );
        assert!(s.value.as_object().expect("object").contains_key("path"));
    }

    #[test]
    fn 尾随逗号被正确处理() {
        let s = salvage_tool_args(r#"{"path":"a.txt","content":"hi","#)
            .expect("前两个字段完整");
        assert_eq!(s.value["path"], "a.txt");
        assert_eq!(s.value["content"], "hi");
    }

    // ── 不变量 ④：救不回就 None ─────────────────────────────────────
    #[test]
    fn 完全非法输入返回none() {
        assert!(salvage_tool_args("not json at all").is_none());
        assert!(salvage_tool_args("").is_none());
        assert!(salvage_tool_args("   ").is_none());
    }

    #[test]
    fn 畸形括号不被猜补() {
        // `}` 出现在任何开括号之前：原文非法，不是截断。
        assert!(salvage_tool_args("}{\"a\":1").is_none());
    }

    // ── 嵌套深度 ────────────────────────────────────────────────────
    #[test]
    fn 深层嵌套截断仍能救回外层完整字段() {
        let s = salvage_tool_args(r#"{"path":"a.txt","opts":{"deep":{"x":[1,2"#)
            .expect("外层 path 完整");
        assert_eq!(s.value["path"], "a.txt");
        assert!(s.truncated);
        // `opts` 的值不完整 ⇒ 不得交付半个 opts
        assert!(s.value.get("opts").is_none(), "嵌套不完整时整支丢弃");
    }

    /// **数组不抢救**：宁可整支丢弃，不可交出「少一个元素」的列表。
    ///
    /// ## 为什么这条与「对象抢救外层」看起来矛盾，其实同源
    ///
    /// 少一个**字段** ⇒ 执行器报 `requires X`，模型看得见、可重试。
    /// 少一个**元素** ⇒ 工具执行 2 个副作用而第 3 个静默消失，
    /// **看起来成功**。后者危险得多 ⇒ `items` 整支丢弃。
    #[test]
    fn 数组元素截断时整支丢弃而非交出短列表() {
        let s = salvage_tool_args(r#"{"items":[{"id":1},{"id":2},{"id"#);
        assert!(
            s.is_none(),
            "⭐⭐⭐ 不得交出「少一个元素」的列表（静默漏做副作用比缺字段危险）"
        );
    }

    // ── 顶层非对象 ──────────────────────────────────────────────────
    #[test]
    fn 顶层标量与数组也可用() {
        let s = salvage_tool_args("[1,2,3").expect("数组可补 ]");
        assert!(s.truncated);
        assert_eq!(s.value, serde_json::json!([1, 2, 3]));

        assert!(
            salvage_tool_args("\"abc").is_none(),
            "⛔ 顶层半个字符串不可交付"
        );
    }

    // ── 确定性 ──────────────────────────────────────────────────────
    #[test]
    fn 同输入同输出() {
        let raw = r#"{"path":"a.txt","content":"half writ"#;
        let a = salvage_tool_args(raw).expect("ok");
        let b = salvage_tool_args(raw).expect("ok");
        assert_eq!(a, b, "回收必须确定（可回放）");
    }
}