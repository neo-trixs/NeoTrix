//! # nt_neocode_wizard —— 首次向导状态机（F10，纯规则）
//!
//! ## 吸收来源
//!
//! dsh-TUI 首次向导 4 步（key/语言主题/模型工作区/快捷键，`/setup` 可重跑，
//! Esc 跳过不记录），MIT，零逐字复制。
//!
//! ## 熔炼判断
//!
//! 本模块只管**步骤流转**（纯状态机）：哪步→下步、跳过不记录、完成条件。
//! 每步的具体 UI（按键选择器、主题预览等）是 TUI 执行面的事 ——
//! 状态机不知道"主题长什么样"，只知道"第 2 步做完没"。
//! 跳过语义：跳过的步**不进完成记录**（重跑 `/setup` 时仍出现 ——
//! "跳过≠做过"，否则用户永远补不上跳过的配置）。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）.

/// 向导步骤（固定 4 步，顺序即数组序）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WizardStep {
    /// 按键（key）：改键/默认确认。
    Keys,
    /// 语言主题（language＋theme）。
    LanguageTheme,
    /// 模型工作区（model＋workspace）。
    ModelWorkspace,
    /// 快捷键一览（shortcuts 确认）。
    Shortcuts,
}

impl WizardStep {
    /// 全步骤（顺序）。
    pub fn all() -> &'static [WizardStep] {
        &[
            WizardStep::Keys,
            WizardStep::LanguageTheme,
            WizardStep::ModelWorkspace,
            WizardStep::Shortcuts,
        ]
    }

    /// 稳定标签（供记录与测试）。
    pub fn label(self) -> &'static str {
        match self {
            WizardStep::Keys => "keys",
            WizardStep::LanguageTheme => "language-theme",
            WizardStep::ModelWorkspace => "model-workspace",
            WizardStep::Shortcuts => "shortcuts",
        }
    }
}

/// 向导状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wizard {
    /// 当前步骤下标（`>= all().len()`＝已完成）。
    pos: usize,
    /// 已完成的步骤标签（跳过的不进）。
    done: Vec<String>,
}

impl Wizard {
    pub fn new() -> Self {
        Self::default()
    }

    /// 当前步骤（`None`＝已完成）。
    pub fn current(&self) -> Option<WizardStep> {
        WizardStep::all().get(self.pos).copied()
    }

    /// 是否全部完成。
    pub fn finished(&self) -> bool {
        self.pos >= WizardStep::all().len()
    }

    /// 完成当前步（记录＋推进）。
    pub fn complete(&mut self) {
        if let Some(step) = self.current() {
            self.done.push(step.label().to_string());
            self.pos += 1;
        }
    }

    /// 跳过当前步（推进，**不记录** —— 重跑时仍出现）。
    pub fn skip(&mut self) {
        if self.current().is_some() {
            self.pos += 1;
        }
    }

    /// 完成记录（只含做过的步；跳过的不在）。
    pub fn record(&self) -> &[String] {
        &self.done
    }

    /// 重跑（`/setup`：清空记录，从头开始）。
    pub fn restart(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wizard_walks_four_steps_in_order() {
        let mut w = Wizard::new();
        assert_eq!(w.current(), Some(WizardStep::Keys));
        w.complete();
        assert_eq!(w.current(), Some(WizardStep::LanguageTheme));
        w.complete();
        w.complete();
        w.complete();
        assert!(w.finished());
        assert_eq!(w.current(), None);
        assert_eq!(w.record().len(), 4);
    }

    #[test]
    fn wizard_skip_is_not_recorded() {
        // ★ 跳过≠做过：跳过的步不进记录（变异探针：记录即红）
        let mut w = Wizard::new();
        w.skip(); // 跳过 keys
        w.complete(); // language-theme
        w.skip(); // 跳过 model-workspace
        w.skip(); // 跳过 shortcuts
        assert!(w.finished());
        assert_eq!(w.record(), &["language-theme".to_string()]);
    }

    #[test]
    fn wizard_restart_reruns_all() {
        let mut w = Wizard::new();
        w.complete();
        w.restart();
        assert_eq!(w.current(), Some(WizardStep::Keys));
        assert!(w.record().is_empty());
        // 完成后 complete/skip 皆无操作（不越界不重复记）
        let mut done = Wizard::new();
        for _ in 0..4 {
            done.complete();
        }
        done.complete();
        done.skip();
        assert_eq!(done.record().len(), 4);
    }
}
