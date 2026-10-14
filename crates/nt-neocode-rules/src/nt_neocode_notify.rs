//! # nt_neocode_notify —— 通知路由纯规则（C1 最小件第一部分）
//!
//! 对标 cmux 通知系统（28k★ GPL，**只取机制不取代码**）：
//! * 通知有三条来路 —— **终端 OSC 序列**（9/99/777）、**CLI**（`cmux notify`）、
//!   **agent hooks**（Claude Code / OpenCode 等）。本文件管「形状 + 路由」，
//!   OSC 探测/CLI/壳接线在后两件（bin + docs）。
//! * 通知即数据：标题 + 正文 + 来源 + 目标（哪个会话/pane）。
//!   字段全可选是有意的（越简单越好发），但**至少得有标题**（空通知无意义）。
//! * 路由三档：`silent`（记档不进人眼，测试/CI 默认）→ `log`
//!   （只写 stderr 一行，单测可断言）→ `desktop`（交 OS 通知中心，CI 永不生效）。
//!   ⛔ **任何时候都不许“看起来发了但没发”** —— 路由档位由 emit 的调用方
//!   显式声明，缺档即 `silent`（记录可查，不假装通知过）。

/// 通知路由档位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyRoute {
    /// 静默只落档（测试/CI/无环境）。
    Silent,
    /// stderr 单行（本地可观测，不进通知中心）。
    Log,
    /// OS 桌面通知（真人前台环境）。
    Desktop,
}

impl NotifyRoute {
    /// 从环境变量解析路由档。**未设=Silent**（不许默认打扰用户）。
    /// `NEOCODE_NOTIFY_ROUTE`，合法值：`silent` / `log` / `desktop`；
    /// 未知名 ⇒ Silent + `false`（调用方应记 warning，不得静默容错）。
    pub fn from_env(raw: Option<&str>) -> (Self, bool) {
        match raw.map(str::trim) {
            None => (Self::Silent, true),
            Some("silent") | Some("") => (Self::Silent, true),
            Some("log") => (Self::Log, true),
            Some("desktop") => (Self::Desktop, true),
            Some(_) => (Self::Silent, false),
        }
    }
}

/// 一条通知（字段全可选，标题必填 —— 空标题即非法）。
///
/// `target` 对标 cmux 的 pane/workspace 定位：本仓首期填会话 id 或
/// agent 名（“谁需要你看什么”）；`source` 填发起工具/hook 名。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub body: String,
    pub source: String,
    pub target: String,
}

/// 形状校验：标题 trim 后非空。其余字段可空（空 body = 只报个事由）。
pub fn valid_notice(notice: &Notice) -> bool {
    !notice.title.trim().is_empty()
}

/// 渲染成单行人读文本（`log`/`desktop` 两档共用；行内含 target 与 source，
/// 不做花式排版 —— 通知的价值是“点亮一眼”不是“读完全文”）。
/// 空字段跳过（不渲染空壳 like `[]`）。
///
/// grok-build 吸收（xai-grok-hooks 尺寸上限）：逐字段封顶（title 256 / body
/// 4000 / source·target 各 128 字符，超了截断加 `…`）—— 无界行会淹 stderr
/// 单行落档与 osascript 实参（flood 路径）。截断走字符边界（中文不断半）。
pub fn render_line(notice: &Notice) -> String {
    let mut line = cut_field(notice.title.trim(), 256);
    let body = cut_field(notice.body.trim(), 4000);
    if !body.is_empty() {
        line.push_str(&format!("：{body}"));
    }
    let mut meta = String::new();
    let target = cut_field(notice.target.trim(), 128);
    if !target.is_empty() {
        meta.push_str(&format!("target={target} "));
    }
    let source = cut_field(notice.source.trim(), 128);
    if !source.is_empty() {
        meta.push_str(&format!("source={source}"));
    }
    if !meta.is_empty() {
        line.push_str(&format!(" [{meta}]"));
    }
    line
}

/// 定长截断（字符计数；超限尾加 `…`；短的不动 —— 空串与短串零行为变化）。
fn cut_field(raw: &str, max_chars: usize) -> String {
    if raw.chars().count() <= max_chars {
        return raw.to_owned();
    }
    let mut cut = raw
        .char_indices()
        .nth(max_chars)
        .map(|(i, _)| i)
        .unwrap_or(raw.len());
    while cut > 0 && !raw.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}…", &raw[..cut])
}

/// stderr 单行落档（`log` 档；测试断言它 = 断言“真的通知了”）。
/// 返回写出的行内容（测试用；生产忽略）。
pub fn emit_log_line(notice: &Notice) -> Option<String> {
    valid_notice(notice).then(|| format!("[nt_notify] {}", render_line(notice)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_env_defaults_silent_and_rejects_unknown() {
        assert_eq!(NotifyRoute::from_env(None), (NotifyRoute::Silent, true));
        assert_eq!(NotifyRoute::from_env(Some("")), (NotifyRoute::Silent, true));
        assert_eq!(NotifyRoute::from_env(Some("log")), (NotifyRoute::Log, true));
        assert_eq!(
            NotifyRoute::from_env(Some("desktop")),
            (NotifyRoute::Desktop, true)
        );
        // 未知名：静默 + false（调用方必须 warning）。
        assert_eq!(
            NotifyRoute::from_env(Some("loud")),
            (NotifyRoute::Silent, false)
        );
    }

    #[test]
    fn empty_title_is_invalid() {
        assert!(!valid_notice(&Notice {
            title: "   ".into(),
            body: "x".into(),
            source: "s".into(),
            target: "t".into(),
        }));
        assert!(valid_notice(&Notice {
            title: "x".into(),
            body: String::new(),
            source: String::new(),
            target: String::new(),
        }));
    }

    #[test]
    fn render_skips_empty_fields_and_keeps_order() {
        let notice = Notice {
            title: "needs you".into(),
            body: "waiting on approval".into(),
            source: "run".into(),
            target: "convo-1".into(),
        };
        assert_eq!(
            render_line(&notice),
            "needs you：waiting on approval [target=convo-1 source=run]"
        );
        let bare = Notice {
            title: "t".into(),
            body: String::new(),
            source: String::new(),
            target: String::new(),
        };
        assert_eq!(render_line(&bare), "t");
    }

    /// grok-build 吸收守门：超长字段封顶（中文不断半）+ 短串零行为。
    /// 变异：摘截断 ⇒ 超长红；截断按字节 ⇒ 中文断半红（测试含 CJK）。
    #[test]
    fn render_line_caps_long_fields() {
        let big_body = "测".repeat(5000);
        let line = render_line(&Notice {
            title: "t".into(),
            body: big_body,
            source: String::new(),
            target: String::new(),
        });
        assert_eq!(line.chars().count(), 1 + 1 + 4000 + 1, "t+：+4000字+…：{}", line.chars().count());
        assert!(line.starts_with("t：测"), "头不断：{line}");
        assert!(line.ends_with('…'), "截断须打标记：{line}");
        // 短串零行为：与既有样例逐位一致（ caps 不得改短串）。
        assert_eq!(
            render_line(&Notice {
                title: "t".into(),
                body: "b".into(),
                source: String::new(),
                target: String::new(),
            }),
            "t：b"
        );
        // title 256 封顶。
        let line = render_line(&Notice {
            title: "x".repeat(300),
            body: String::new(),
            source: String::new(),
            target: String::new(),
        });
        assert_eq!(line.chars().count(), 256 + 1, "256 字 + …：{line}");
    }

    #[test]
    fn emit_log_only_when_valid() {
        assert!(emit_log_line(&Notice {
            title: "  ".into(),
            body: String::new(),
            source: String::new(),
            target: String::new(),
        })
        .is_none());
        assert_eq!(
            emit_log_line(&Notice {
                title: "ok".into(),
                body: String::new(),
                source: "s".into(),
                target: "t".into(),
            }),
            Some("[nt_notify] ok [target=t source=s]".to_owned())
        );
    }
}
