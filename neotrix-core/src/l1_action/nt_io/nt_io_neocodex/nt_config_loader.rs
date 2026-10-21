//! neocode 规则配置的**运行期装载点**（默认路径）。
//!
//! 为什么单独一个模块：规则 crate 明确**不做**路径解析（其模块头写明
//! 「路径解析（XDG／HOME）不在这里 —— 调用方算好」）⇒ 装载归调用方。
//!
//! 与 CLI 的关系：二进制 `bin/nt_neocode.rs` 里有一份自己的装载
//! （`load_rules_config`，另加 hook 注记打印）⇒ 本模块给**agent 路径**
//! （TUI／桌面）提供同一份装载，**路径约定一致**
//! （`~/.config/neotrix/neocode.toml`，缺则回落旧名 `neocli.toml`），
//! 免得「CLI 认的配置」与「agent 认的配置」分叉。
//!
//! 失败可见：读不到文件 ⇒ `(默认配置, None)`（没配就是没配，不算错）；
//! 解析失败 ⇒ `(默认配置, Some(说明))` ⇒ **不静默当空表**
//! （「配了以为生效」是最坏的静默）。

use nt_neocode_rules::NeocodeConfigFile;

/// 规则配置的候选路径（按优先级）。
///
/// 与二进制里的装载顺序一致：`neocode.toml` 优先，`neocli.toml` 是旧名回落。
pub fn default_config_paths() -> Vec<std::path::PathBuf> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let dir = home.join(".config").join("neotrix");
    vec![dir.join("neocode.toml"), dir.join("neocli.toml")]
}

/// 装载默认路径上的规则配置。
///
/// 返回 `(配置, 说明)`：
/// - 没有可读文件 ⇒ `(默认配置, None)`
/// - 读到了但解析失败 ⇒ `(默认配置, Some(错误说明))`
/// - 读到了且解析成功 ⇒ `(配置, None)`
pub fn load_rules_config() -> (NeocodeConfigFile, Option<String>) {
    let paths = default_config_paths();
    if paths.is_empty() {
        return (NeocodeConfigFile::default(), None);
    }
    let mut first_err: Option<String> = None;
    for p in &paths {
        let text = match std::fs::read_to_string(p) {
            Ok(t) => t,
            Err(e) => {
                // 读不到：第一个候选路径的失败值得记（权限问题），「文件不存在」不记。
                if e.kind() != std::io::ErrorKind::NotFound && first_err.is_none() {
                    first_err = Some(format!("读 {} 失败：{e}", p.display()));
                }
                continue;
            }
        };
        return match nt_neocode_rules::parse_config(&text) {
            Ok(cfg) => (cfg, None),
            Err(e) => (
                NeocodeConfigFile::default(),
                Some(format!("{} 解析失败：{e}", p.display())),
            ),
        };
    }
    (NeocodeConfigFile::default(), first_err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 候选路径按优先级且同目录() {
        let paths = default_config_paths();
        if paths.is_empty() {
            // 无 home 目录的环境（容器/最小系统）⇒ 允许为空，但不得 panic。
            return;
        }
        assert_eq!(paths.len(), 2, "两个候选路径");
        assert!(
            paths[0].ends_with("neocode.toml"),
            "新名优先：{}",
            paths[0].display()
        );
        assert!(
            paths[1].ends_with("neocli.toml"),
            "旧名回落：{}",
            paths[1].display()
        );
        assert_eq!(
            paths[0].parent(),
            paths[1].parent(),
            "两个候选必须同目录"
        );
    }

    #[test]
    fn 装载失败可见不静默() {
        // 本机默认路径多半没有配置 ⇒ 不得 panic，且说明要么 None 要么是字符串。
        let (cfg, note) = load_rules_config();
        // 无配置时是默认表（三表皆空）⇒ 规则层不拦任何工具。
        assert!(cfg.rules_deny.is_empty(), "无配置 ⇒ deny 表为空");
        if let Some(n) = note {
            assert!(!n.is_empty(), "说明不得为空串");
        }
    }
}
