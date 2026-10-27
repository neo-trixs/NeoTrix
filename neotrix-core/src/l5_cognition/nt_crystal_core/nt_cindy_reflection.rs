//! Cindy-style Self-Reflection Cards
//! 
//! 每 6 步自动生成极简反思卡，用于自进化闭环
//! 吸收自 https://github.com/makecindy/cindy (2026-10-27)

use serde::{Deserialize, Serialize};

/// Cindy reflection card (极简 3 行)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CindyReflectionCard {
    /// 完成了什么（任务 ID + 描述，2 行以内）
    pub done: String,
    
    /// 为什么这样选（决策理由，1-2 行）
    pub why: String,
    
    /// 接下来做什么（下一步计划，1-2 行）
    pub next: String,
    
    /// 信心度（high / medium / low）
    pub confidence: String,
    
    /// 步数计数器（每 6 步触发一次）
    pub step_count: u32,
    
    /// 时间戳
    pub timestamp_ms: u64,
}

impl CindyReflectionCard {
    pub fn new(
        done: String,
        why: String,
        next: String,
        confidence: String,
        step_count: u32,
    ) -> Self {
        CindyReflectionCard {
            done,
            why,
            next,
            confidence,
            step_count,
            timestamp_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
        }
    }

    /// Render as HTML for genuiRenderHtml
    pub fn to_html(&self) -> String {
        format!(
            r#"<div class="cindy-reflection">
  <div class="cindy-line">✅ <strong>已完成</strong></div>
  <div class="cindy-text">{}</div>
  <div class="cindy-line" style="margin-top:8px;">💭 <strong>决策理由</strong></div>
  <div class="cindy-text">{}</div>
  <div class="cindy-line" style="margin-top:8px;">🎯 <strong>下一步</strong></div>
  <div class="cindy-text">{}</div>
  <div class="cindy-footer">Step #{} · 信心 {} · <code>{}</code></div>
</div>"#,
            self.done, self.why, self.next, self.step_count, self.confidence, self.timestamp_ms
        )
    }

    /// Render as genui spec for floating card
    pub fn to_genui_spec(&self) -> serde_json::Value {
        serde_json::json!({
            "kind": "reflection",
            "spec": {
                "answerType": "html",
                "title": format!("Reflection · Step {}", self.step_count),
                "html": self.to_html(),
                "confidence": self.confidence,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reflection_card_html() {
        let card = CindyReflectionCard::new(
            "完成了 task_1 (5 steps) 和 task_2 (3 steps)".into(),
            "task_1 优先级最高，task_2 无依赖可并行".into(),
            "接下来激活 task_3 和 task_4（无依赖，可加速 +20%）".into(),
            "high".into(),
            6,
        );
        let html = card.to_html();
        assert!(html.contains("✅"));
        assert!(html.contains("Step #6"));
    }

    #[test]
    fn test_reflection_genui_spec() {
        let card = CindyReflectionCard::new(
            "task completed".into(),
            "reason here".into(),
            "next steps".into(),
            "medium".into(),
            12,
        );
        let spec = card.to_genui_spec();
        assert_eq!(spec["kind"], "reflection");
        assert!(spec["spec"]["html"].is_string());
    }
}
