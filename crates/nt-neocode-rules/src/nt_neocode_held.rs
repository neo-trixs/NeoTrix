//! # nt_neocode_held —— 保持消息队列语义（纯规则）
//!
//! ## 吸收来源（零克隆取源，2026-10-12）
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT，4.3k★）`docs/interaction.en.md`
//! 「Message delivery semantics」节（CODE-ENFORCED）：
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 空输入 `⏎` 按序发送**全部**保持消息，**恰好一次** | 「`⏎` on an empty input sends all held messages in order, exactly once」 | [`HeldQueue::take_all`] |
//! | 有草稿时 `⏎` **只发草稿**，保持消息留下（**永不打包**） | 「with a draft in the input `⏎` sends only the draft and the held messages stay, so they are never bundled with it」 | [`HeldQueue::send_draft`] |
//! | `Ctrl+Enter`（有草稿）打断 turn 并把保持消息连同草稿**一起**发出 | 「`Ctrl+Enter` (with a draft) interrupts the turn and sends the held messages together with the draft right away」 | [`HeldQueue::take_all_with_draft`] |
//! | `Ctrl+C` 保留队列 | 「`Ctrl+C` keeps the queue」 | 无操作（`take_*` 之外不碰队列） |
//! | 只有后端确认撤回的消息才被保持 | 「Only messages the backend confirmed as withdrawn are held」 | 调用方前置条件（本模块只管队列语义） |
//!
//! ## 与 `nt_neocode_gate` 的关系
//!
//! `gate::Delivery::QueueFollowUp` 只回答「这次输入该排队」。
//! 本模块回答「排队之后，**取的时候**怎么保证恰好一次、永不打包」——
//! 是同一条链的后半段。两者都不碰后端确认逻辑（那是调用方的事）。
//!
//! ## Safety
//!
//! 纯数据结构：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 保持消息队列（FIFO）。
///
/// 不变量（逐条可测）：
/// 1. `take_all` 排空队列 —— 第二次调用返回空（**恰好一次**）；
/// 2. `send_draft` 不碰队列 —— 保持消息**永不**与草稿打包；
/// 3. `take_all_with_draft` 先保持消息（按序）后草稿 —— 与上游
///    「held messages together with the draft」一致。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldQueue {
    messages: Vec<String>,
}

impl HeldQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// 保持一批消息（Esc 打断 turn 时调用）。
    ///
    /// ⚠️ 调用方前置条件：只有后端确认撤回的才允许 `hold`
    /// （上游：「Only messages the backend confirmed as withdrawn are held」）。
    /// 本模块不验证该条件 —— 它是 I/O 侧的事实，纯函数无法判定。
    pub fn hold(&mut self, msgs: Vec<String>) {
        self.messages.extend(msgs);
    }

    /// 保持消息数。
    pub fn len(&self) -> usize {
        self.messages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    /// 空输入 `⏎`：按序取走**全部**，队列排空。
    ///
    /// 第二次调用返回空 —— 这就是「恰好一次」的机械含义。
    pub fn take_all(&mut self) -> Vec<String> {
        std::mem::take(&mut self.messages)
    }

    /// 有草稿时 `⏎`：**只发草稿**，保持消息原样留下。
    ///
    /// 返回 `(draft, held_count)` —— 调用方发 draft，held_count 供状态行
    /// 显示「还有 N 条保持消息」。
    pub fn send_draft(&self, draft: &str) -> (String, usize) {
        (draft.to_string(), self.messages.len())
    }

    /// `Ctrl+Enter`（有草稿）：保持消息（按序）+ 草稿**一起**发出，队列排空。
    pub fn take_all_with_draft(&mut self, draft: &str) -> Vec<String> {
        let mut out = std::mem::take(&mut self.messages);
        out.push(draft.to_string());
        out
    }

    /// 清空（如会话切换时调用方决定丢弃）。
    pub fn clear(&mut self) {
        self.messages.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queued() -> HeldQueue {
        let mut q = HeldQueue::new();
        q.hold(vec!["m1".to_string(), "m2".to_string()]);
        q
    }

    #[test]
    fn take_all_sends_in_order_exactly_once() {
        // ★ 上游最硬的一条：按序、全部、恰好一次
        let mut q = queued();
        assert_eq!(q.take_all(), vec!["m1".to_string(), "m2".to_string()]);
        assert!(q.is_empty(), "queue must be drained");
        assert_eq!(
            q.take_all(),
            Vec::<String>::new(),
            "second take must be empty (exactly once)"
        );
    }

    #[test]
    fn draft_never_bundles_held() {
        // ★ 上游第二硬：有草稿时只发草稿，保持消息留下
        let q = queued();
        let (sent, held) = q.send_draft("my draft");
        assert_eq!(sent, "my draft");
        assert_eq!(held, 2, "held messages must stay");
        // 原队列不受影响（send_draft 是 &self）
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn ctrl_enter_sends_held_plus_draft() {
        let mut q = queued();
        assert_eq!(
            q.take_all_with_draft("draft"),
            vec!["m1".to_string(), "m2".to_string(), "draft".to_string()]
        );
        assert!(q.is_empty(), "queue must be drained");
    }

    #[test]
    fn empty_queue_take_all_is_empty() {
        let mut q = HeldQueue::new();
        assert_eq!(q.take_all(), Vec::<String>::new());
    }

    #[test]
    fn hold_appends_in_order() {
        let mut q = HeldQueue::new();
        q.hold(vec!["a".to_string()]);
        q.hold(vec!["b".to_string(), "c".to_string()]);
        assert_eq!(q.len(), 3);
        assert_eq!(
            q.take_all(),
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
    }

    #[test]
    fn ctrl_c_keeps_the_queue() {
        // 上游：Ctrl+C 保留队列 ⇒ 本模块对 Ctrl+C 无操作，队列不动
        let q = queued();
        // （无方法调用 = 无操作）
        assert_eq!(q.len(), 2, "queue must survive Ctrl+C");
    }

    #[test]
    fn clear_drops_everything() {
        let mut q = queued();
        q.clear();
        assert!(q.is_empty());
        assert_eq!(q.take_all(), Vec::<String>::new());
    }

    #[test]
    fn draft_only_when_queue_empty() {
        let q = HeldQueue::new();
        let (sent, held) = q.send_draft("solo");
        assert_eq!(sent, "solo");
        assert_eq!(held, 0);
    }
}
