//! # nt_neocode_theme —— 主题选择纯规则（F1/F2 第一批，政策簇）
//!
//! ## 吸收来源
//!
//! dsh-TUI `docs/themes.en.md`（MIT，零逐字复制）：2 系 6 主题＋`auto`
//! 伪主题；`DSH_TUI_THEME`＞`theme.json`＞OSC 11 背景探测＞dark 回退；
//! 自定义 JSON（base＋colors 部分覆写）；主题名含路径穿越即拒（containment）。
//!
//! ## 熔炼判断
//!
//! 本模块只做**选择＋校验**（第一批）：70 色键映射分批，后续任务；
//! 语义色实现归 L1 `nt_tui_theme`（已有测试钉住分支，禁改行为 —— 单主表 D1）。
//! `auto` 只在 Mist Blue 系内解析（light/dark），Sakura 粉系须显式点名。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 主题基底（三取一；`auto` 只落 light/dark）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeBase {
    Light,
    Dark,
    DarkAnsi,
}

impl ThemeBase {
    pub fn key(self) -> &'static str {
        match self {
            ThemeBase::Light => "light",
            ThemeBase::Dark => "dark",
            ThemeBase::DarkAnsi => "dark-ansi",
        }
    }

    /// 解析基底名。未知 ⇒ `None`（fail-closed）。
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => Some(ThemeBase::Light),
            "dark" => Some(ThemeBase::Dark),
            "dark-ansi" | "dark_ansi" => Some(ThemeBase::DarkAnsi),
            _ => None,
        }
    }
}

/// 选择来源（判据可观测：调用方打 warning 用它，不猜）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeSource {
    Env,
    Persisted,
    Osc11,
    Fallback,
}

/// 主题决议：`ENV ＞ persisted json ＞ OSC11 背景探测 ＞ dark 回退`。
///
/// - `env`：`DSH_TUI_THEME`/`NTCODE_THEME` 值（`auto` 即按 `osc11_dark` 现解）；
/// - `persisted`：`theme.json` 存值；
/// - `osc11_dark`：OSC 11 探测（`Some(true)`＝深色终端；`None`＝终端未应答）；
/// - env/persisted 未知串 ⇒ 跳过该级（warn 由调用方按返回 source 打），
///
/// 不回落默认乱指 —— 末级恒为 dark（上游 fallback 同律）。
pub fn resolve(
    env: Option<&str>,
    persisted: Option<&str>,
    osc11_dark: Option<bool>,
) -> (ThemeBase, ThemeSource) {
    if let Some(e) = env {
        let t = e.trim().to_lowercase();
        if t == "auto" {
            return (if osc11_dark == Some(false) { ThemeBase::Light } else { ThemeBase::Dark }, ThemeSource::Env);
        }
        if let Some(b) = ThemeBase::parse(&t) {
            return (b, ThemeSource::Env);
        }
    }
    if let Some(p) = persisted {
        let t = p.trim().to_lowercase();
        if t == "auto" {
            return (if osc11_dark == Some(false) { ThemeBase::Light } else { ThemeBase::Dark }, ThemeSource::Persisted);
        }
        if let Some(b) = ThemeBase::parse(&t) {
            return (b, ThemeSource::Persisted);
        }
    }
    match osc11_dark {
        Some(false) => (ThemeBase::Light, ThemeSource::Osc11),
        Some(true) => (ThemeBase::Dark, ThemeSource::Osc11),
        // 终端未应答且无显式选择 ⇒ dark 回退（source 记 Fallback，调用方可 warn）
        None => (ThemeBase::Dark, ThemeSource::Fallback),
    }
}

/// 主题名 containment 校验（自定义主题文件名/注册名）：
///
/// 非空＋无 `/`＋无 `\`＋无 `..` ⇒ true。用户输入即攻击面 ——
/// 解析出目录即拒，落在 loader 里，不是"启动后再看"。
pub fn valid_theme_name(name: &str) -> bool {
    let t = name.trim();
    !t.is_empty() && !t.contains('/') && !t.contains('\\') && !t.contains("..")
}

// ============================================================================
// 语义色键映射 batch 1（F2：结构色；success/error/warning/diff/syntax 留后批）
// ============================================================================

/// 我方语义桶（`nt_tui_theme` 函数名的纯侧镜像；渲染时再解）。
///
/// 注：`nt_tui_theme` 现无 success/error/warning 色 —— 涉及那三族的 dsh 键
/// 本批一律 `None`（后批需先给 L1 加语义）。
/// demand 各 kind 由调用方按 `NtDemandKind` 另解，本表只到桶。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Semantic {
    Active,
    Meta,
    Status,
    Dim,
    Cursor,
    Normal,
    Selected,
}

/// dsh-TUI 色键 → 我方语义桶（batch 1：结构色；未知/后批 ⇒ `None`）。
///
/// 映射判据（与 `nt_tui_theme` 一色一名注记一致）：
/// - 体文本 `text` → `Normal`（显式"无样式"，禁散落 `Style::default()` 同律）；
/// - 弱化系（inactive/inactiveShimmer/subtle）→ `Dim`；
/// - 品牌/活动/焦点系（accent/accentShimmer/activity/activityShimmer）→ `Active`；
/// - 选择底 → `Selected`；原生 caret → `Cursor`；
/// - 状态行/计量系（contextBar×5）→ `Status`；元信息系（toolDot×5）→ `Meta`；
/// - 边框/许可系（permission/promptBorder 各×2）→ `Active`（焦点语义）；
/// - 其余（success/error/warning/diff 系/syntax 系/tool 名/tool 卡面/徽章等）
///   一律 `None`（后批，不猜）。
pub fn bucketize(dsh_key: &str) -> Option<Semantic> {
    match dsh_key.trim() {
        "text" | "inverseText" => Some(Semantic::Normal),
        "inactive" | "inactiveShimmer" | "subtle" => Some(Semantic::Dim),
        "accent" | "accentShimmer" | "activity" | "activityShimmer" => Some(Semantic::Active),
        "selectionBg" => Some(Semantic::Selected),
        "cursor" => Some(Semantic::Cursor),
        "contextBarSystem" | "contextBarPrompt" | "contextBarAssistant" | "contextBarThinking"
        | "contextBarTools" => Some(Semantic::Status),
        "toolDotExec" | "toolDotRead" | "toolDotWrite" | "toolDotWeb" | "toolDotTask" => {
            Some(Semantic::Meta)
        }
        "permission" | "permissionShimmer" | "promptBorder" | "promptBorderShimmer" => {
            Some(Semantic::Active)
        }
        _ => None,
    }
}

// ============================================================================
// OSC 11 回复解析＋明暗判定（P-OSC11 纯部）
// ============================================================================

/// 解析 OSC 11 回复：`ESC ] 11 ; rgb:RRRR/GGGG/BBBB (ST|BEL)` → `(r,g,b)`。
///
/// termbg 同律：查不到就超时回退（超时是执行面的事，本函数只认形状）。
/// 每通道接受 1–4 位十六进制（右移归一到 8 位）；形不对 ⇒ `None`。
/// 前导 `ESC ] 11 ;` 与尾部终结符由调用方剥离 —— 本函数只解析 `rgb:…` 体
/// （调用方在不同读取路径下终结符可能是 ST 也可能是 BEL，分开测比分开错）。
pub fn parse_osc11_body(body: &str) -> Option<(u8, u8, u8)> {
    let hex = body.trim().strip_prefix("rgb:")?;
    let mut parts = hex.split('/');
    let (r, g, b) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    Some((scale_hex(r)?, scale_hex(g)?, scale_hex(b)?))
}

/// 1–4 位十六进制归一到 8 位（`f`→255，`ff`→255，`ffff`→255，`7f7f`→127）。
fn scale_hex(h: &str) -> Option<u8> {
    if h.is_empty() || h.len() > 4 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    // 归一取高 8 位（1 位展宽：0xF→0xFF；3/4 位右移对齐）
    Some(match h.len() {
        1 => (v * 17) as u8,
        2 => v as u8,
        3 => (v >> 4) as u8,
        _ => (v >> 8) as u8, // len==4（>4 上已拒）
    })
}

/// 明暗判定（termbg 同律：转 YCbCr 取 Y，Y＞0.5 为亮 ⇒ 不暗）。
///
/// `true`＝暗（用 dark 系），`false`＝亮。边界 Y＝0.5 归亮侧（`>` 非 `>=`）。
pub fn rgb_is_dark(r: u8, g: u8, b: u8) -> bool {
    let y = (0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64) / 255.0;
    // `y` 由 u8 分量算出 ⇒ **永不为 NaN** ⇒ `!(y > 0.5)` 与 `y <= 0.5` 等价（边界 0.5 归亮侧不变）
    y <= 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_env_beats_all() {
        // ENV 常胜（变异探针：调序即红）
        assert_eq!(
            resolve(Some("light"), Some("dark"), Some(true)),
            (ThemeBase::Light, ThemeSource::Env)
        );
        assert_eq!(
            resolve(Some("nope"), Some("dark"), Some(true)),
            (ThemeBase::Dark, ThemeSource::Persisted),
            "未知 env 串跳过该级，不毒化下级"
        );
    }

    #[test]
    fn auto_resolves_within_mist_blue() {
        assert_eq!(
            resolve(Some("auto"), None, Some(false)),
            (ThemeBase::Light, ThemeSource::Env)
        );
        assert_eq!(
            resolve(Some("auto"), None, Some(true)),
            (ThemeBase::Dark, ThemeSource::Env)
        );
        assert_eq!(
            resolve(Some("auto"), None, None),
            (ThemeBase::Dark, ThemeSource::Env),
            "探测无应答 ⇒ dark 回退"
        );
        assert_eq!(
            resolve(None, Some("auto"), Some(false)),
            (ThemeBase::Light, ThemeSource::Persisted)
        );
    }

    #[test]
    fn osc11_then_dark_fallback() {
        assert_eq!(resolve(None, None, Some(false)), (ThemeBase::Light, ThemeSource::Osc11));
        assert_eq!(resolve(None, None, Some(true)), (ThemeBase::Dark, ThemeSource::Osc11));
        assert_eq!(
            resolve(None, None, None),
            (ThemeBase::Dark, ThemeSource::Fallback),
            "末级恒 dark（source 记 Fallback，调用方可 warn）"
        );
        assert_eq!(
            resolve(None, Some("nope"), None),
            (ThemeBase::Dark, ThemeSource::Fallback),
            "坏 persisted 不回落乱指"
        );
    }

    #[test]
    fn theme_name_containment() {
        assert!(valid_theme_name("sakura"));
        assert!(valid_theme_name("my-plugin:night"));
        assert!(!valid_theme_name(""));
        assert!(!valid_theme_name("   "));
        assert!(!valid_theme_name("../evil"));
        assert!(!valid_theme_name("a/b"));
        assert!(!valid_theme_name("a\\b"));
        assert!(!valid_theme_name(".."));
    }

    // ── 语义桶 batch 1（F2） ─────────────────────────────────────────────

    #[test]
    fn bucketize_structural_keys() {
        use Semantic as S;
        // 体文本／弱化／品牌／选择／caret
        assert_eq!(bucketize("text"), Some(S::Normal));
        assert_eq!(bucketize("inactive"), Some(S::Dim));
        assert_eq!(bucketize("subtle"), Some(S::Dim));
        assert_eq!(bucketize("accent"), Some(S::Active));
        assert_eq!(bucketize("activityShimmer"), Some(S::Active));
        assert_eq!(bucketize("selectionBg"), Some(S::Selected));
        assert_eq!(bucketize("cursor"), Some(S::Cursor));
        // 计量系／元信息系／边框系
        assert_eq!(bucketize("contextBarTools"), Some(S::Status));
        assert_eq!(bucketize("toolDotWeb"), Some(S::Meta));
        assert_eq!(bucketize("promptBorder"), Some(S::Active));
        // 空白容忍
        assert_eq!(bucketize("  accent  "), Some(S::Active));
    }

    #[test]
    fn bucketize_defers_rest() {
        // 后批键一律 None（变异探针：偷映射任一即红；成功/失败/警告语义 L1 缺席，不猜）
        for k in [
            "success",
            "error",
            "warning",
            "diffAdded",
            "syntaxKeyword",
            "toolNameExec",
            "toolCardBackground",
            "mascotBody",
            "no-such-key",
            "",
        ] {
            assert_eq!(bucketize(k), None, "{k}");
        }
    }

    // ── OSC 11（P-OSC11） ───────────────────────────────────────────────

    #[test]
    fn osc11_body_parses_all_widths() {
        assert_eq!(parse_osc11_body("rgb:ffff/ffff/ffff"), Some((255, 255, 255)));
        assert_eq!(parse_osc11_body("rgb:0/0/0"), Some((0, 0, 0)));
        assert_eq!(parse_osc11_body("rgb:f/f/f"), Some((255, 255, 255)));
        assert_eq!(parse_osc11_body("rgb:ff/ff/ff"), Some((255, 255, 255)));
        assert_eq!(parse_osc11_body("rgb:7f7f/7f7f/7f7f"), Some((127, 127, 127)));
        assert_eq!(parse_osc11_body("  rgb:10/20/30  "), Some((0x10, 0x20, 0x30)));
        // 形不对 ⇒ None（调用方回退，不猜）
        assert_eq!(parse_osc11_body("rgb:ff/ff"), None);
        assert_eq!(parse_osc11_body("rgb:ff/ff/ff/00"), None);
        assert_eq!(parse_osc11_body("rgb:gg/gg/gg"), None);
        assert_eq!(parse_osc11_body("rgb:fffff/0/0"), None, "5 位拒收");
        assert_eq!(parse_osc11_body("red"), None);
        assert_eq!(parse_osc11_body(""), None);
    }

    #[test]
    fn luminance_threshold_matches_termbg() {
        // Y＞0.5 为亮（变异探针：阈值漂移即红；注：u8 输入下 Y 恒不恰等 0.5，
        // 故不等式方向本身不可探 —— 探的是阈值，不是方向）
        assert!(rgb_is_dark(0, 0, 0));
        assert!(!rgb_is_dark(255, 255, 255));
        assert!(rgb_is_dark(127, 127, 127), "Y=0.498 暗侧");
        assert!(!rgb_is_dark(128, 128, 128), "Y=0.502 亮侧");
        assert!(rgb_is_dark(0, 0, 139), "深蓝暗"); // Y≈0.06
        assert!(!rgb_is_dark(255, 255, 0), "亮黄亮"); // Y≈0.93
    }

    #[test]
    fn osc11_roundtrip_into_resolve() {
        // 解析→判定→主题选择 全链（纯部闭环）
        let (r, g, b) = parse_osc11_body("rgb:1010/2020/3030").expect("parse");
        let dark = rgb_is_dark(r, g, b);
        assert!(dark, "深色终端");
        assert_eq!(
            resolve(Some("auto"), None, Some(dark)),
            (ThemeBase::Dark, ThemeSource::Env)
        );
    }
}
