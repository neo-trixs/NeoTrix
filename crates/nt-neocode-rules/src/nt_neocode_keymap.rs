//! # nt_neocode_keymap —— 默认键表＋改键冲突拒绝（纯规则，E8）
//!
//! ## 吸收来源
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT）`docs/interaction.en.md`
//! 「Remapping shortcuts」节 ＋ OpenCode `tui.json keybinds`（双源对标）：
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 部分快捷键可在 settings 里改 | dsh-TUI「paste, history search, external editor, `Ctrl+O/T/P/R/L`, side panel … are remappable」 | [`Action`]（可改动作集）＋[`Keymap::remap`] |
//! | 与固定编辑键或另一动作冲突的组合被拒绝 | 「Combos that clash with the fixed editing keys or another action are rejected」 | [`RemapError::FixedKey`]／[`RemapError::Duplicate`] |
//! | 改键即时生效 | 「Saves apply live」 | 本模块无持久化（调用方落盘，见下） |
//!
//! ## 与既有模块的关系
//!
//! - `nt_neocode_gate::Key`（Enter/Tab/CtrlEnter）与 `nt_neocode_esc` 的 Esc
//!   是**投递/阶梯语义键** —— 本模块把它们列为 [`FIXED_COMBOS`]，
//!   任何改键不得占用（否则门控与阶梯的判据会被釜底抽薪）。
//! - 行编辑基础键（arrows/Backspace/Delete/Home/End/Ctrl+U/K/W/A/E）同理固定。
//! - 本模块**不管持久化**（tui.json 那一层是调用方的事；先硬编码默认表＋
//!   测试，文件后行 —— 防死开关，2026-10-08 L7 教训）。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

use std::collections::HashMap;

// ============================================================================
// 动作
// ============================================================================

/// 可改键的动作（dsh-TUI 可改集＋OpenCode 命令面板的交集）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Paste,
    HistorySearch,
    ExternalEditor,
    Details,
    Trajectory,
    SidePanel,
    ZoomPanel,
    Help,
    CommandPalette,
    ModelPicker,
}

impl Action {
    /// 稳定标签（供配置面与测试断言）。
    pub fn label(self) -> &'static str {
        match self {
            Action::Paste => "paste",
            Action::HistorySearch => "history-search",
            Action::ExternalEditor => "external-editor",
            Action::Details => "details",
            Action::Trajectory => "trajectory",
            Action::SidePanel => "side-panel",
            Action::ZoomPanel => "zoom-panel",
            Action::Help => "help",
            Action::CommandPalette => "command-palette",
            Action::ModelPicker => "model-picker",
        }
    }

    /// 全部可改动作（供默认表自检：无内部冲突）。
    pub fn all() -> &'static [Action] {
        &[
            Action::Paste,
            Action::HistorySearch,
            Action::ExternalEditor,
            Action::Details,
            Action::Trajectory,
            Action::SidePanel,
            Action::ZoomPanel,
            Action::Help,
            Action::CommandPalette,
            Action::ModelPicker,
        ]
    }
}

// ============================================================================
// 固定键（不可占用）
// ============================================================================

/// 固定编辑/投递键 —— 改键**不得**占用这些组合。
///
/// 来源有二（注释写明出处，防"凭印象加键"）：
/// - 投递/阶梯语义键：`nt_neocode_gate::Key`（Enter/Tab/Ctrl+Enter）＋ Esc
///  （`nt_neocode_esc` 阶梯入口）。占掉它们＝门控判据被釜底抽薪。
/// - 行编辑基础键：arrows/Home/End/Backspace/Delete/Ctrl+U/K/W/A/E
///  （终端编辑肌肉记忆；dsh-TUI 称之为 "fixed editing keys"）。
pub static FIXED_COMBOS: &[&str] = &[
    "enter", "tab", "esc", "ctrl+c", "ctrl+enter", "shift+tab", "up", "down", "left", "right",
    "home", "end", "backspace", "delete", "ctrl+u", "ctrl+k", "ctrl+w", "ctrl+a", "ctrl+e",
    "alt+up",
];

/// 是否固定键（规范化后比较）。
pub fn is_fixed(combo: &str) -> bool {
    FIXED_COMBOS.contains(&normalize(combo).as_str())
}

// ============================================================================
// 组合规范化（纯函数）
// ============================================================================

/// 规范化组合串：去空白＋小写。`"Ctrl+X"`、`" ctrl+x "`、`"CTRL+X"` 全得 `"ctrl+x"`。
///
/// ⚠️ 只做大小写/空白规范化，**不做**修饰键重排（如 `x+ctrl` 不认）。
/// 上游两种写法（`ctrl+x` 与 `Ctrl+X`）都收敛到同一键 —— 这就是本函数的全部职责。
pub fn normalize(combo: &str) -> String {
    combo.trim().to_ascii_lowercase()
}

/// 组合是否合法（非空＋含按键主体）。
///
/// `"ctrl+"`（无主体）、`""`、`"  "` 均非法。合法性只看形状，
/// 不看终端是否真能产生该组合（那是调用方/TTY 层的事）。
pub fn is_valid_combo(combo: &str) -> bool {
    let n = normalize(combo);
    if n.is_empty() {
        return false;
    }
    // 主体 = 最后一个 `+` 之后的部分；必须非空
    match n.rsplit('+').next() {
        Some(body) => !body.trim().is_empty(),
        None => false,
    }
}

// ============================================================================
// 键表
// ============================================================================

/// 改键错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemapError {
    /// 撞固定键。
    FixedKey { combo: String },
    /// 与另一动作重复。
    Duplicate { combo: String, held_by: Action },
    /// 非法组合形状。
    InvalidCombo { combo: String },
}

/// 键表：combo → action。
#[derive(Clone, Debug)]
pub struct Keymap {
    bindings: HashMap<String, Action>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self::defaults()
    }
}

impl Keymap {
    /// 默认表（dsh-TUI 缺省＋OpenCode 命令面板风味）。
    ///
    /// 上游依据逐条：
    /// `Ctrl+V` paste（Alt+V 备用，dsh-TUI 明写终端拦截时用 Alt+V）·
    /// `Ctrl+R` history · `Ctrl+G` 外部编辑器 · `Ctrl+O` details ·
    /// `Ctrl+T` trajectory（dsh-TUI `Ctrl+T` 开轨迹）·
    /// `Ctrl+B` side panel（dsh-TUI 三态）· `Alt+Z` zoom ·
    /// `?` help（空输入时）· `Ctrl+P` 命令面板（OpenCode 风味）·
    /// `Alt+P` 模型选择（dsh-TUI `/model` 经 F2/Alt+P）。
    pub fn defaults() -> Self {
        let pairs: &[(&str, Action)] = &[
            ("ctrl+v", Action::Paste),
            ("ctrl+r", Action::HistorySearch),
            ("ctrl+g", Action::ExternalEditor),
            ("ctrl+o", Action::Details),
            ("ctrl+t", Action::Trajectory),
            ("ctrl+b", Action::SidePanel),
            ("alt+z", Action::ZoomPanel),
            ("?", Action::Help),
            ("ctrl+p", Action::CommandPalette),
            ("alt+p", Action::ModelPicker),
        ];
        let mut bindings = HashMap::new();
        for (combo, action) in pairs {
            bindings.insert(normalize(combo), *action);
        }
        Self { bindings }
    }

    /// 查组合对应的动作。未知组合 ⇒ `None`（调用方走默认行为）。
    pub fn lookup(&self, combo: &str) -> Option<Action> {
        self.bindings.get(&normalize(combo)).copied()
    }

    /// 改键。判据（按序）：
    /// 1. 形状非法 ⇒ `InvalidCombo`；
    /// 2. 撞固定键 ⇒ `FixedKey`；
    /// 3. 已被另一动作占用 ⇒ `Duplicate`（**含占用者**，供 UI 提示）；
    /// 4. 同一动作重绑同一键 ⇒ 幂等成功（不算 Duplicate）；
    /// 5. 否则写入并返回 `Ok(())`（即时生效，无需重启）。
    pub fn remap(&mut self, combo: &str, action: Action) -> Result<(), RemapError> {
        let n = normalize(combo);
        if !is_valid_combo(&n) {
            return Err(RemapError::InvalidCombo { combo: n });
        }
        if is_fixed(&n) {
            return Err(RemapError::FixedKey { combo: n });
        }
        if let Some(held) = self.bindings.get(&n) {
            if *held != action {
                return Err(RemapError::Duplicate {
                    combo: n,
                    held_by: *held,
                });
            }
            return Ok(());
        }
        self.bindings.insert(n, action);
        Ok(())
    }

    /// 解绑（恢复"无绑定"；默认表条目也可解）。
    pub fn unbind(&mut self, combo: &str) -> bool {
        self.bindings.remove(&normalize(combo)).is_some()
    }

    /// 条目数（供自检与测试）。
    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // ── 规范化 ─────────────────────────────────────────────────────────

    #[test]
    fn normalize_folds_case_and_space() {
        assert_eq!(normalize("Ctrl+X"), "ctrl+x");
        assert_eq!(normalize("  ctrl+x  "), "ctrl+x");
        assert_eq!(normalize("CTRL+X"), "ctrl+x");
        assert_eq!(normalize("?"), "?");
    }

    #[test]
    fn combo_shape_validation() {
        assert!(is_valid_combo("ctrl+x"));
        assert!(is_valid_combo("?"));
        assert!(is_valid_combo("alt+up"));
        assert!(!is_valid_combo(""), "empty is invalid");
        assert!(!is_valid_combo("   "), "blank is invalid");
        assert!(!is_valid_combo("ctrl+"), "missing body is invalid");
        assert!(!is_valid_combo("ctrl+  "), "blank body is invalid");
    }

    // ── 固定键 ─────────────────────────────────────────────────────────

    #[test]
    fn gate_and_ladder_keys_are_fixed() {
        // 投递/阶梯语义键不得被占用 —— 占掉＝判据被釜底抽薪
        for k in ["enter", "tab", "esc", "ctrl+enter", "ctrl+c"] {
            assert!(is_fixed(k), "{k} must be fixed");
            assert!(is_fixed(&k.to_ascii_uppercase()), "case-insensitive");
        }
    }

    #[test]
    fn line_editing_keys_are_fixed() {
        for k in ["up", "down", "left", "right", "home", "end", "backspace", "ctrl+u", "ctrl+k"] {
            assert!(is_fixed(k), "{k} must be fixed");
        }
    }

    #[test]
    fn remappable_defaults_are_not_fixed() {
        for k in ["ctrl+v", "ctrl+r", "ctrl+g", "ctrl+o", "ctrl+t", "ctrl+b", "?", "ctrl+p"] {
            assert!(!is_fixed(k), "{k} must be remappable");
        }
    }

    // ── 默认表 ─────────────────────────────────────────────────────────

    #[test]
    fn defaults_have_no_internal_conflict() {
        // 默认表自身不得有重复占用（否则出厂即坏）
        let map = Keymap::defaults();
        assert_eq!(map.len(), Action::all().len());
        for a in Action::all() {
            assert!(
                map.bindings.values().any(|v| v == a),
                "{} missing from defaults",
                a.label()
            );
        }
    }

    #[test]
    fn defaults_lookup() {
        let map = Keymap::defaults();
        assert_eq!(map.lookup("ctrl+v"), Some(Action::Paste));
        assert_eq!(map.lookup("Ctrl+V"), Some(Action::Paste), "case-insensitive");
        assert_eq!(map.lookup("?"), Some(Action::Help));
        assert_eq!(map.lookup("ctrl+z"), None, "unknown combo");
    }

    // ── 改键 ───────────────────────────────────────────────────────────

    #[test]
    fn remap_rejects_fixed_key() {
        let mut map = Keymap::defaults();
        match map.remap("enter", Action::Paste) {
            Err(RemapError::FixedKey { combo }) => assert_eq!(combo, "enter"),
            other => panic!("expected FixedKey, got {other:?}"),
        }
        // 拒绝后原绑定不动
        assert_eq!(map.lookup("ctrl+v"), Some(Action::Paste));
    }

    #[test]
    fn remap_rejects_duplicate_with_holder() {
        let mut map = Keymap::defaults();
        // ctrl+v 已被 Paste 占用
        match map.remap("ctrl+v", Action::Help) {
            Err(RemapError::Duplicate { combo, held_by }) => {
                assert_eq!(combo, "ctrl+v");
                assert_eq!(held_by, Action::Paste);
            }
            other => panic!("expected Duplicate, got {other:?}"),
        }
    }

    #[test]
    fn remap_rejects_invalid_shape() {
        let mut map = Keymap::defaults();
        assert!(matches!(
            map.remap("", Action::Help),
            Err(RemapError::InvalidCombo { .. })
        ));
        assert!(matches!(
            map.remap("ctrl+", Action::Help),
            Err(RemapError::InvalidCombo { .. })
        ));
    }

    #[test]
    fn remap_same_action_same_combo_is_idempotent() {
        let mut map = Keymap::defaults();
        assert!(map.remap("ctrl+v", Action::Paste).is_ok());
        assert_eq!(map.len(), Action::all().len(), "no duplicate entry");
    }

    #[test]
    fn remap_valid_new_binding_applies_live() {
        let mut map = Keymap::defaults();
        assert!(map.remap("ctrl+y", Action::Paste).is_ok());
        // Paste 现有两个入口（ctrl+v 默认＋ctrl+y 新增）
        assert_eq!(map.lookup("ctrl+y"), Some(Action::Paste));
        assert_eq!(map.lookup("ctrl+v"), Some(Action::Paste));
    }

    #[test]
    fn unbind_removes_entry() {
        let mut map = Keymap::defaults();
        assert!(map.unbind("ctrl+v"));
        assert_eq!(map.lookup("ctrl+v"), None);
        assert!(!map.unbind("ctrl+v"), "second unbind is no-op false");
        assert!(!map.unbind("ctrl+z"), "never-bound is false");
    }

    #[test]
    fn action_labels_are_stable() {
        assert_eq!(Action::Paste.label(), "paste");
        assert_eq!(Action::SidePanel.label(), "side-panel");
        // 动作数锁定：加动作必须同步改 defaults＋此断言（防静默遗漏）
        assert_eq!(Action::all().len(), 10);
    }
}
