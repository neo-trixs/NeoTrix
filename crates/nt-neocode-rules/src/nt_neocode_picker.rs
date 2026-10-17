//! # nt_neocode_picker —— 选择器纯状态机（L10-picker，输入簇）
//!
//! ## 吸收来源
//!
//! dsh-TUI `docs/interaction.en.md`「Model and preset」（MIT，零逐字复制）：
//! provider tabs（`Tab`/`Shift+Tab` 循环，首尾回绕）＋Recently used 置顶去重＋
//! `↑↓` 选模型＋`←→` 调 effort＋`Enter` 生效/`Esc` 弃；只改模型不动已存 effort；
//! 运行中拒绝切换；park 保持选择；无请求的空选只存全局默认。
//! OpenCode `model_cycle_recent`（F2）同律佐证。
//!
//! ## 熔炼判断
//!
//! 本模块只建模**选择器状态**（tabs/行/effort 草稿/最近）：渲染（ratatui 列表＋
//! 原生光标跟随）与定点到池（`set_pinned`）归 W3 执行面。`NtPicker`（v1 模糊单）
//! 保持不动 —— 本机是"tabs＋effort"的多维选择器，不是它的替代（单主表 D1）。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 模型条目（E10 provider 抽象的最小形态）：id 为旧 `model_ids` 串原样（扁平契约冻结）；
/// provider 显式填（**不从 id 前缀猜**——`cli-free×2` 含后缀，前缀切会错）；
/// efforts 空 ⇒ 该后端无 effort 档。
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NtModelEntry {
    pub id: String,
    pub provider: String,
    pub efforts: Vec<String>,
}

impl NtModelEntry {
    /// 无元数据回退：provider="local"，efforts=[]（老调用方行为零变）。
    pub fn from_id(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            provider: "local".to_string(),
            efforts: Vec::new(),
        }
    }
}

/// 模型选择器状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelPicker {
    /// provider tabs（空＝无 provider 维，直列模型，如 Codex/Claude）。
    pub providers: Vec<String>,
    pub provider_idx: usize,
    /// 当前 tab 下的模型行。
    pub models: Vec<String>,
    pub model_idx: usize,
    /// effort 档（如 `["low","medium","high"]`；空＝该后端无 effort）。
    pub efforts: Vec<String>,
    /// effort 草稿下标（`None`＝未动 → 确认时不动已存 effort）。
    pub effort_draft: Option<usize>,
    /// Recently used（首位最新，去重）。
    pub recent: Vec<String>,
}

impl ModelPicker {
    pub fn new(
        providers: Vec<String>,
        models: Vec<String>,
        efforts: Vec<String>,
    ) -> Self {
        Self {
            providers,
            provider_idx: 0,
            models,
            model_idx: 0,
            efforts,
            effort_draft: None,
            recent: Vec::new(),
        }
    }

    /// 下一 provider（回绕；无 tabs 即空操作）。
    pub fn next_provider(&mut self) {
        if !self.providers.is_empty() {
            self.provider_idx = (self.provider_idx + 1) % self.providers.len();
        }
    }

    /// 上一 provider（回绕；无 tabs 即空操作）。
    pub fn prev_provider(&mut self) {
        if !self.providers.is_empty() {
            self.provider_idx =
                (self.provider_idx + self.providers.len() - 1) % self.providers.len();
        }
    }

    /// 选中模型行（越界钳制，不断言）。
    pub fn select_model(&mut self, idx: usize) {
        if !self.models.is_empty() {
            self.model_idx = idx.min(self.models.len() - 1);
        }
    }

    /// effort 左/右调档（`delta` ±1；钳制两端；动即落草稿）。
    pub fn adjust_effort(&mut self, delta: i32) {
        if self.efforts.is_empty() {
            return;
        }
        let cur = self.effort_draft.unwrap_or(0) as i32;
        let next = (cur + delta).clamp(0, self.efforts.len() as i32 - 1);
        self.effort_draft = Some(next as usize);
    }

    /// 当前聚焦模型（空表 ⇒ `None`）。
    pub fn focused_model(&self) -> Option<&str> {
        self.models.get(self.model_idx).map(String::as_str)
    }

    /// 确认：返回（模型，显式 effort 草稿）。只改模型不动已存 effort ——
    /// 草稿 `None` 即"effort 缺席"，调用方须保留后端已存值（不得写默认）。
    pub fn confirm(&self) -> Option<(String, Option<String>)> {
        let model = self.focused_model()?.to_string();
        let effort = self
            .effort_draft
            .and_then(|i| self.efforts.get(i))
            .cloned();
        Some((model, effort))
    }

    /// 记录一次使用：recent 首位，去重（供下次打开置顶）。
    pub fn record_use(&mut self, model: &str) {
        self.recent.retain(|m| m != model);
        self.recent.insert(0, model.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_from_id_defaults_local_no_guess() {
        // ★ E10 纪律：from_id 只给 local 兜底，绝不从前缀猜 provider
        //（"cli-free×2" 含 ×2 后缀，前缀切会错——正例即钉死）。
        let e = NtModelEntry::from_id("cli-free×2");
        assert_eq!(e.provider, "local");
        assert!(e.efforts.is_empty());
        assert_eq!(e.id, "cli-free×2");
        // serde roundtrip（检查点消费前证明）。
        let json = serde_json::to_string(&e).expect("ser");
        let back: NtModelEntry = serde_json::from_str(&json).expect("de");
        assert_eq!(back, e);
    }

    fn picker() -> ModelPicker {
        ModelPicker::new(
            vec!["deepseek".to_string(), "anthropic".to_string()],
            vec!["v3".to_string(), "r1".to_string()],
            vec!["low".to_string(), "medium".to_string(), "high".to_string()],
        )
    }

    #[test]
    fn provider_tabs_wrap() {
        // ★ 首尾回绕（变异探针：不回绕即红）
        let mut p = picker();
        p.next_provider();
        assert_eq!(p.provider_idx, 1);
        p.next_provider();
        assert_eq!(p.provider_idx, 0);
        p.prev_provider();
        assert_eq!(p.provider_idx, 1);
    }

    #[test]
    fn no_tabs_is_noop() {
        let mut p = ModelPicker::new(vec![], vec!["m".to_string()], vec![]);
        p.next_provider();
        p.prev_provider();
        assert_eq!(p.provider_idx, 0);
    }

    #[test]
    fn effort_draft_only_when_touched() {
        // ★ 只改模型不动已存 effort：草稿 None 即缺席
        let p = picker();
        assert_eq!(
            p.confirm(),
            Some(("v3".to_string(), None)),
            "未动 effort ⇒ 确认不带 effort"
        );
        let mut p = picker();
        p.adjust_effort(1);
        assert_eq!(
            p.confirm(),
            Some(("v3".to_string(), Some("medium".to_string())))
        );
        // 钳制两端
        p.adjust_effort(10);
        assert_eq!(p.confirm().and_then(|(_, e)| e), Some("high".to_string()));
        p.adjust_effort(-10);
        assert_eq!(p.confirm().and_then(|(_, e)| e), Some("low".to_string()));
    }

    #[test]
    fn recent_dedups_to_front() {
        let mut p = picker();
        p.record_use("v3");
        p.record_use("r1");
        p.record_use("v3");
        assert_eq!(p.recent, vec!["v3".to_string(), "r1".to_string()]);
    }

    #[test]
    fn empty_models_confirm_none() {
        let p = ModelPicker::new(vec![], vec![], vec![]);
        assert_eq!(p.confirm(), None);
        let mut p = picker();
        // 越界钳制
        p.select_model(99);
        assert_eq!(p.focused_model(), Some("r1"));
    }
}
