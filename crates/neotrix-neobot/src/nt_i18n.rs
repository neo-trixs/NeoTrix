//! `nt_i18n` —— 界面文案两张表（P0-1）。
//!
//! `SurfaceSpec.title_key` 收的是**键**不是文案（`nt_surface` 的刻意约束），
//! 文案在这里。两张表（`zh-CN` / `en-US`），编译期穷举，无运行时加载失败形态。
//!
//! ## ⛔ 纪律
//!
//! 1. 查不到返回 `None`，不回退、不拼 key、不空串 —— 调用方必须显式处理缺文案
//!    （缺文案的界面等于坏掉的界面，静默回退只会让它更难被发现）。
//! 2. 内置表面键（`builtin_title_keys`）两张表必须全覆盖，由单测锁死；
//!    插件面的键在 manifest/装配期校验，不进本表。
//! 3. 加 key = 加两个 arm + 跑单测；删 arm 即红（变异门）。

/// 界面语言（闭合二值；解析失败不猜）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    ZhCn,
    EnUs,
}

impl Lang {
    /// 解析语言标签；未知标签显式拒绝（默认中文是“替用户做决定”，不干）。
    pub fn parse(raw: &str) -> Result<Self, crate::nt_error::NtBotError> {
        match raw.trim().to_lowercase().as_str() {
            "zh-cn" | "zh" | "cn" => Ok(Lang::ZhCn),
            "en-us" | "en" | "us" => Ok(Lang::EnUs),
            _ => Err(crate::nt_error::NtBotError::Invalid(
                "unknown language tag (want zh-CN|en-US)".to_owned(),
            )),
        }
    }
}

/// 内置表面键（与 `nt_surface::builtin_specs` 的 `title_key` 同集合；改那边必改这边）。
pub fn builtin_title_keys() -> &'static [&'static str] {
    &[
        "surface.conversations",
        "surface.memory",
        "surface.chat",
        "surface.trace",
    ]
}

/// 查文案；缺席返回 `None`（纪律 1）。
pub fn translate(lang: Lang, key: &str) -> Option<&'static str> {
    match lang {
        Lang::ZhCn => match key {
            "surface.conversations" => Some("会话"),
            "surface.memory" => Some("记忆"),
            "surface.chat" => Some("对话"),
            "surface.trace" => Some("轨迹"),
            _ => None,
        },
        Lang::EnUs => match key {
            "surface.conversations" => Some("Conversations"),
            "surface.memory" => Some("Memory"),
            "surface.chat" => Some("Chat"),
            "surface.trace" => Some("Trace"),
            _ => None,
        },
    }
}

/// 内置键覆盖检查：返回缺失的 `(lang, key)`（空 = 全覆盖，供单测与启动审计共用）。
pub fn missing_builtin_keys() -> Vec<(&'static str, &'static str)> {
    let mut missing = Vec::new();
    for lang in [Lang::ZhCn, Lang::EnUs] {
        let tag = match lang {
            Lang::ZhCn => "zh-CN",
            Lang::EnUs => "en-US",
        };
        for key in builtin_title_keys() {
            if translate(lang, key).is_none() {
                missing.push((tag, *key));
            }
        }
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_keys_covered_in_both_tables() {
        assert!(missing_builtin_keys().is_empty(), "{:?}", missing_builtin_keys());
    }

    #[test]
    fn unknown_key_returns_none_not_fallback() {
        assert_eq!(translate(Lang::ZhCn, "surface.nope"), None);
        assert_eq!(translate(Lang::EnUs, ""), None);
    }

    #[test]
    fn lang_parse_rejects_garbage() {
        // NtBotError 无 PartialEq：不断言 Err 值，只断言 Ok 侧与 is_err。
        assert_eq!(Lang::parse("zh-CN").expect("zh"), Lang::ZhCn);
        assert_eq!(Lang::parse("en").expect("en"), Lang::EnUs);
        assert!(Lang::parse("fr").is_err());
        assert!(Lang::parse("").is_err());
    }
}
