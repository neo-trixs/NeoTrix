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

/// 可改键的动作（dsh-TUI 可改集＋OpenCode 命令面板的交集＋D8 会话导航）。
///
/// `serde`：检查点（`NtTuiState`）持久化改键表用（2026-10-18；旧检查点缺
/// 此键 ⇒ `serde(default)` 回默认表）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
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
    /// D8：`<leader>+Down` 穿父子会话（进表，无默认键）。
    SessionDown,
    /// D8：`<leader>+Up` 穿父子会话（进表，无默认键）。
    SessionUp,
    /// D8：`<leader>+Left` 穿父子会话（进表，无默认键）。
    SessionLeft,
    /// D8：`<leader>+Right` 穿父子会话（进表，无默认键）。
    SessionRight,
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
            Action::SessionDown => "session-down",
            Action::SessionUp => "session-up",
            Action::SessionLeft => "session-left",
            Action::SessionRight => "session-right",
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
            Action::SessionDown,
            Action::SessionUp,
            Action::SessionLeft,
            Action::SessionRight,
        ]
    }

    /// 标签反查（label → Action；`None`＝未知标签）。
    ///
    /// 与 [`Action::label`] 互逆；config 面（`apply_keymap`）与 CLI 面
    /// （`config keymap-set`）共用同一反查 —— 防两处各写一张标签表漂移
    /// （Wave A 首版 `keymap_lookup` 内联七分支表即此病，2026-10-18 已删）。
    pub fn from_label(label: &str) -> Option<Action> {
        Self::all().iter().copied().find(|a| a.label() == label)
    }

    /// leader 序列动作（D8：`<leader>+方向` 穿父子会话；默认无键）。
    pub fn leader_nav() -> &'static [Action] {
        &[
            Action::SessionDown,
            Action::SessionUp,
            Action::SessionLeft,
            Action::SessionRight,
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
///   （`nt_neocode_esc` 阶梯入口）。占掉它们＝门控判据被釜底抽薪。
/// - 行编辑基础键：arrows/Home/End/Backspace/Delete/Ctrl+U/K/W/A/E
///   （终端编辑肌肉记忆；dsh-TUI 称之为 "fixed editing keys"）。
pub static FIXED_COMBOS: &[&str] = &[
    "enter", "tab", "esc", "ctrl+c", "ctrl+enter", "shift+tab", "up", "down", "left", "right",
    "home", "end", "backspace", "delete", "ctrl+u", "ctrl+k", "ctrl+w", "ctrl+a", "ctrl+e",
    "alt+up",
    // D8：`Ctrl+X` 是 dsh 传承的"停后台"键（已发，优先）—— leader 前缀与
    // 任何改键都不得占用它，避撞车。
    "ctrl+x",
];

/// leader 前缀超时（D8 上游 `2000ms`）。
pub const LEADER_TIMEOUT_MS: u64 = 2000;

/// 是否固定键（规范化后比较）。
pub fn is_fixed(combo: &str) -> bool {
    FIXED_COMBOS.contains(&normalize(combo).as_str())
}

// ============================================================================
// 组合规范化（纯函数）
// ============================================================================

/// 规范化组合串：去空白＋小写。`"Ctrl+X"`、`" ctrl+x "`、`"CTRL+X"` 全得 `"ctrl+x"`。
///
/// 只做大小写/空白规范化，**不做**修饰键重排（如 `x+ctrl` 不认）。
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
///
/// D8 leader 前缀：`leader` 为 `None` 即默认态（不绑定，不与已发 `Ctrl+X`
/// 撞车）；`"none"` 显式禁用同样回到 `None`。前缀只存形状，超时/which-key
/// 是 TUI 执行面的事（见 [`LEADER_TIMEOUT_MS`]）。
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Keymap {
    bindings: HashMap<String, Action>,
    leader: Option<String>,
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
        Self { bindings, leader: None }
    }

    /// leader 前缀（`None`＝默认不绑定）。
    pub fn leader(&self) -> Option<&str> {
        self.leader.as_deref()
    }

    /// 设 leader 前缀。判据：
    /// - `None`／`"none"`（大小写空白不敏感）⇒ 清除，`Ok`；
    /// - 形状非法 ⇒ `InvalidCombo`；撞固定键（含 `ctrl+x`）⇒ `FixedKey`；
    /// - 合法 ⇒ 存入并返回 `Ok(())`。
    pub fn set_leader(&mut self, combo: Option<&str>) -> Result<(), RemapError> {
        let raw = match combo {
            None => return {
                let _: () = self.leader = None;
                Ok(())
            },
            Some(s) => s,
        };
        let n = normalize(raw);
        if n == "none" {
            self.leader = None;
            return Ok(());
        }
        if !is_valid_combo(&n) {
            return Err(RemapError::InvalidCombo { combo: n });
        }
        if is_fixed(&n) {
            return Err(RemapError::FixedKey { combo: n });
        }
        self.leader = Some(n);
        Ok(())
    }

    /// 动作当前绑定的组合（`None`＝进表无键，供 UI 显示）。
    ///
    /// 一动作多绑定时取字典序最小者（显示稳定；HashMap 迭代序随机，
    /// 直接取首个会让 help 行闪烁 —— 显示层不许有非确定性）。
    pub fn binding_of(&self, action: Action) -> Option<String> {
        self.bindings
            .iter()
            .filter(|(_, a)| **a == action)
            .map(|(combo, _)| combo.clone())
            .min()
    }

    /// 按动作标签查绑定（供配置面：label→combo；`None`＝未绑定/未知标签）。
    pub fn binding_of_label(&self, label: &str) -> Option<String> {
        Action::all()
            .iter()
            .find(|a| a.label() == label)
            .and_then(|a| self.binding_of(*a))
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

/// 改键一览行（B11 显示接线：help 覆盖层消费本行，改键即时可见）。
///
/// 格式 `label=combo` 空格分隔，按 [`Action::all`] 序；无键动作用 `—` 占位
/// （进表无键，看得见才不会被当成"没这个动作"）。
/// 调用方（help 渲染）原样贴一行即可；行为接线（按键生效）是另一条腿，
/// 不在本函数撒谎。
pub fn keymap_help_line(map: &Keymap) -> String {
    Action::all()
        .iter()
        .map(|a| {
            let combo = map
                .binding_of(*a)
                .unwrap_or_else(|| "—".to_string());
            format!("{}={}", a.label(), combo)
        })
        .collect::<Vec<_>>()
        .join(" ")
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
    fn action_label_round_trip() {
        // 标签↔动作双射（防加动作漏映射；config 面与 CLI 面共用 from_label）。
        for a in Action::all() {
            assert_eq!(Action::from_label(a.label()), Some(*a), "{:?}", a.label());
        }
        assert_eq!(Action::from_label("no-such"), None);
        assert_eq!(Action::from_label("unbind"), None, "unbind 是配置面保留词，非动作");
    }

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

    // ── D8 leader 前缀 ───────────────────────────────────────────────

    #[test]
    fn leader_defaults_unbound() {
        // 默认不绑定（避与已发 Ctrl+X 撞车）
        let map = Keymap::defaults();
        assert_eq!(map.leader(), None);
    }

    #[test]
    fn leader_set_clear_and_none_disables() {
        let mut map = Keymap::defaults();
        assert!(map.set_leader(Some("ctrl+q")).is_ok());
        assert_eq!(map.leader(), Some("ctrl+q"));
        // "none" 显式禁用（大小写空白不敏感）
        assert!(map.set_leader(Some("  NONE ")).is_ok());
        assert_eq!(map.leader(), None);
        // None 同样清除
        assert!(map.set_leader(Some("ctrl+q")).is_ok());
        assert!(map.set_leader(None).is_ok());
        assert_eq!(map.leader(), None);
    }

    #[test]
    fn leader_refuses_fixed_ctrl_x() {
        // dsh 已发 Ctrl+X（停后台）优先：leader 不得占用（变异探针：去固定即红）
        let mut map = Keymap::defaults();
        match map.set_leader(Some("ctrl+x")) {
            Err(RemapError::FixedKey { combo }) => assert_eq!(combo, "ctrl+x"),
            other => panic!("expected FixedKey, got {other:?}"),
        }
        assert_eq!(map.leader(), None, "拒绝后 leader 不动");
        // 普通改键同样不得占用
        match map.remap("Ctrl+X", Action::Paste) {
            Err(RemapError::FixedKey { .. }) => {}
            other => panic!("expected FixedKey, got {other:?}"),
        }
    }

    #[test]
    fn leader_rejects_invalid_shape() {
        let mut map = Keymap::defaults();
        assert!(matches!(
            map.set_leader(Some("ctrl+")),
            Err(RemapError::InvalidCombo { .. })
        ));
        assert_eq!(map.leader(), None);
    }

    #[test]
    fn leader_timeout_is_upstream_2000ms() {
        assert_eq!(LEADER_TIMEOUT_MS, 2000);
    }

    #[test]
    fn binding_of_reports_bound_and_unbound() {
        let map = Keymap::defaults();
        assert_eq!(map.binding_of(Action::Paste).as_deref(), Some("ctrl+v"));
        assert_eq!(map.binding_of_label("paste").as_deref(), Some("ctrl+v"));
        assert_eq!(map.binding_of_label("no-such-action"), None);
        for a in Action::leader_nav() {
            assert_eq!(map.binding_of(*a), None, "{} 进表无键", a.label());
        }
    }

    #[test]
    fn keymap_help_line_tracks_remap() {
        // B11 显示接线证明：改键即时反映在 help 行（删消费即红，见 TUI 侧）
        let map = Keymap::defaults();
        let line = keymap_help_line(&map);
        assert!(line.contains("paste=ctrl+v"), "got: {line}");
        assert!(line.contains("session-down=—"), "无键动作占位，got: {line}");
        let mut remapped = Keymap::defaults();
        remapped.remap("ctrl+y", Action::Paste).expect("remap");
        let line2 = keymap_help_line(&remapped);
        assert!(line2.contains("paste=ctrl+v"), "首绑定稳定，got: {line2}");
    }

    // ── 默认表 ─────────────────────────────────────────────────────────

    #[test]
    fn defaults_have_no_internal_conflict() {
        // 默认表自身不得有重复占用（否则出厂即坏）。
        // D8 后：默认绑定 10 个非导航动作；4 个会话导航动作进表无键。
        let map = Keymap::defaults();
        assert_eq!(map.len(), Action::all().len() - Action::leader_nav().len());
        for a in Action::all() {
            if Action::leader_nav().contains(a) {
                assert!(
                    map.binding_of(*a).is_none(),
                    "{} must enter table unbound",
                    a.label()
                );
            } else {
                assert!(
                    map.bindings.values().any(|v| v == a),
                    "{} missing from defaults",
                    a.label()
                );
            }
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
        // 幂等：条目数不变（10 默认绑定；4 导航动作进表无键，不占条目）
        assert_eq!(map.len(), Action::all().len() - Action::leader_nav().len(), "no duplicate entry");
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
        assert_eq!(Action::SessionDown.label(), "session-down");
        // 动作数锁定：加动作必须同步改 defaults＋此断言（防静默遗漏）
        // D8 后 14（10 默认绑定＋4 会话导航进表无键）
        assert_eq!(Action::all().len(), 14);
    }
}
