//! `nt_turn_assist` —— turn 内环四件套的纯部件（H-C/H-A/H-E 接线前件）。
//!
//! 本文件只放**不碰内环签名**就能验证的纯逻辑；内环接线（steer 轮询、
//! deadline  enforcement、report 返工、facts 落点）是单独一项
//! 「turn-loop 接线」，等冷文件窗口做 ——
//! ⛔ 纯部件先行不是死代码：每个都有单测真消费者 + 接线票据见各节 `WIRE:`。
//!
//! ## 三件
//!
//! 1. [`report_missing`]（H-C）：终局文本缺哪些要求段。
//!    WIRE: 内环终态处 → 缺段非空且 hops 有余 →  instruction 追一跳（上限 1 次）。
//! 2. [`SteerInbox`]（H-A）：外部转向消息盒（拥有者写入，内环每跳取空）。
//!    WIRE: 内环每跳起点 `take_all` → 以 user 段追入 history。
//! 3. [`run_with_deadline`]（H-E）：同步闭包限时执行包装。
//!    WIRE: 网关 turn/ACP prompt 等长调用点（调用方定超时，超时转取消+显式错）。

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::nt_antibody::ClaimBook;
use crate::nt_prices::PriceRegistry;

/// 终局报告缺段检查（H-C 纯部件）。
///
/// 大小写不敏感包含判据（段标题 `## Done` 与正文 `done:` 都算命中 ——
/// 判据卡太死会把换个写法的合格报告打回，那比漏检更坏）。
/// 空 sections = 不要求（默认关闭，旧行为零变化）。
pub fn report_missing<S: AsRef<str>>(text: &str, sections: &[S]) -> Vec<String> {
    if sections.is_empty() {
        return Vec::new();
    }
    let lowered = text.to_lowercase();
    sections
        .iter()
        .filter(|section| {
            let key = section
                .as_ref()
                .trim()
                .trim_start_matches('#')
                .trim()
                .to_lowercase();
            !key.is_empty() && !lowered.contains(&key)
        })
        .map(|section| section.as_ref().to_owned())
        .collect()
}

/// 转向消息盒（H-A 纯部件）：外部 `push`，内环 `take_all`。
/// 有界（默认 8，超了丢最旧并计数 —— 无界盒等于给调用方埋 OOM 雷）。
#[derive(Debug)]
pub struct SteerInbox {
    inner: Mutex<VecDeque<String>>,
    dropped: Mutex<usize>,
    cap: usize,
}

impl SteerInbox {
    pub fn new() -> Self {
        Self::with_cap(8)
    }

    pub fn with_cap(cap: usize) -> Self {
        Self {
            inner: Mutex::new(VecDeque::new()),
            dropped: Mutex::new(0),
            cap: cap.max(1),
        }
    }

    /// 共享句柄（拥有者线程持有，内环持有另一份）。
    pub fn shared(self: &Arc<Self>) -> Arc<Self> {
        Arc::clone(self)
    }

    /// 推入一条转向（空串忽略，不占位）。
    pub fn push(&self, message: String) {
        if message.trim().is_empty() {
            return;
        }
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        while inner.len() >= self.cap {
            inner.pop_front();
            *self.dropped.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        }
        inner.push_back(message);
    }

    /// 取空（内环每跳起点调用；返回按推入序）。
    pub fn take_all(&self) -> Vec<String> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *inner).into_iter().collect()
    }

    /// 因满丢弃的累计条数（可观测，不静默）。
    pub fn dropped(&self) -> usize {
        *self.dropped.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Default for SteerInbox {
    fn default() -> Self {
        Self::new()
    }
}

/// 超时错误（H-E）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadlineExceeded {
    /// 限时毫秒（回显配置值，不回显内部耗时细节）。
    pub limit_ms: u64,
}

/// 同步闭包限时执行（H-E 纯部件）：超时返回 `Err`，闭包跑完返回 `Ok`。
/// ⛔ 超时**不杀**闭包线程（Rust 杀不了安全线程）—— 调用方必须把
/// 超时转成取消（StopToken），否则“超时了但活还在干”是双花。
/// 实现：worker 线程 + 主线程 `recv_timeout`；worker 结果经 channel 回传。
pub fn run_with_deadline<T, F>(limit: Duration, task: F) -> Result<T, DeadlineExceeded>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(task());
    });
    match rx.recv_timeout(limit) {
        Ok(value) => Ok(value),
        Err(_) => Err(DeadlineExceeded {
            limit_ms: limit.as_millis() as u64,
        }),
    }
}

/// turn 辅助捆绑（H-A/WIRE-1/3 接线）：steer 盒 + 共享认领簿。
/// `None` 字段 = 该能力不启用（旧行为逐位不变：无注入、无捕获）。
#[derive(Clone, Default)]
pub struct TurnAssist {
    /// 外部转向入口（APP/ACP/手机 steer 由持有方 push）。
    pub steer: Option<Arc<SteerInbox>>,
    /// 跨轮/跨 agent 共享认领簿（同一进程的 gateway 持有一份）。
    pub claims: Option<Arc<Mutex<ClaimBook>>>,
    /// 本轮的认领人名（actor_name；同僚提示里显示）。
    pub agent: String,
    /// H-C 终局要求段（空 = 不要求，默认关闭）。
    /// WIRE: 内环终态处 → 缺段非空且 hops 有余 → instruction 追一跳（上限 1 次）。
    pub report_sections: Vec<String>,
    /// H-E 运营价表（`None` = 未登记，走原有 CostPolicy/price_for 链）。
    /// WIRE: turn 记账处按模型查表，无价即落空（`measured=false`，禁止当免费）。
    pub prices: Option<PriceRegistry>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_check_rules() {
        // 空配置 = 关闭。
        assert!(report_missing("anything", &[] as &[&str]).is_empty());
        // 四段全有即过（大小写/## 宽容）。
        let text = "## Done\nok\n## waiting on YOU\n- q\n## Decisions\n- d\n## next\n- n";
        assert!(report_missing(text, &["Done", "Waiting on you", "Decisions", "Next"]).is_empty());
        // 缺段点名。
        let missing = report_missing("## Done\nok", &["Done", "Next"]);
        assert_eq!(missing, vec!["Next".to_owned()]);
        // 空 key 不算要求（配错了也不误杀）。
        assert!(report_missing("x", &["  "]).is_empty());
    }

    #[test]
    fn steer_inbox_order_and_bound() {
        let inbox = Arc::new(SteerInbox::with_cap(2));
        inbox.push("  ".to_owned());
        inbox.push("a".to_owned());
        inbox.push("b".to_owned());
        inbox.push("c".to_owned());
        assert_eq!(inbox.dropped(), 1);
        assert_eq!(inbox.take_all(), vec!["b".to_owned(), "c".to_owned()]);
        assert!(inbox.take_all().is_empty());
        assert_eq!(inbox.dropped(), 1);
    }

    #[test]
    fn deadline_pass_and_fire() {
        assert_eq!(
            run_with_deadline(Duration::from_secs(5), || 42),
            Ok(42)
        );
        let err = run_with_deadline(Duration::from_millis(50), || {
            std::thread::sleep(Duration::from_secs(5));
            1
        })
        .expect_err("超时必须 Err");
        assert_eq!(err.limit_ms, 50);
    }
}
