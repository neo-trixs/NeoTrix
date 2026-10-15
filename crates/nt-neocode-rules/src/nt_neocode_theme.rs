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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_env_beats_all() {
        // ★ ENV 常胜（变异探针：调序即红）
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
}
