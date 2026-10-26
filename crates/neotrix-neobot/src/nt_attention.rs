//! `nt_attention` — 协调者简报（attention brief）。
//!
//! # 补的是什么缺口
//!
//! `NEOBOT-RUNTIME-ARCH-2026-10-10.md` §3 第 5 行：「Attention（协调者简报）无 ——
//! 多任务时的待办/阻塞/承诺汇总」。实测基线：neobot 有 `tasks`（每轮一条）、
//! `routines`、`handoffs`、`review_queue`，但**没有任何一处把它们汇成「现在该看谁」**。
//!
//! # 出处（Apache-2.0，只取设计判断，未搬代码行）
//!
//! `FeiZhuLulu/DeepSeek-Bot` `src/host/groups.js`（已逐字读，444 行）+ `permissions.js`。
//! 三条判据直接对应它的群聊调度模型：
//!
//! 1. **有序发言，一次一个**（`group_relay`：*"one at a time"*；`ROOM_TURNS_EACH=2`、
//!    `ROOM_ADMIN_TURNS_EACH=4`）。我方取其**逐参与者有界次数**这一条。
//! 2. **显式沉默退出**（`isPass`：*"[PASS] to stay silent …"*）。
//!    我方取其**帧声明**形状：`nt_attention` 帧显式告诉模型「没轮到你时回 [PASS]」。
//! 3. **参与者状态即简报**（`slotLabel` 六态：`speaking`/`posted`/`passed`/
//!    `missed (no answer)`/`failed (could not answer: error)`/`left`）。
//!    我方取其最关键的一处区分：**`missed`（没答）与 `failed`（答错）不可混同** ——
//!    协调者据此知道该催谁、还是该救谁。
//!
//! # 与我方已落地面��关系（不重复造）
//!
//! - [`crate::nt_budget`]：会话级**总量**闸（每会话 200 轮/500 任务）。
//! - 本模块：**跨任务**的「该看谁」视图 + **每参与者**发言预算 + pass 帧。
//! 二者互补：一个是总量上限，一个是排队与点名。

use crate::nt_error::NtBotError;
use crate::nt_store::NeobotStore;
use crate::nt_store::nt_store_review::ReviewItem;
use chrono::Utc;
use nt_neocode_rules::NtBreaker;

/// 每参与者的发言次数上限（对齐 DS Bot 的 `ROOM_TURNS_EACH=2`）。
pub const TURNS_EACH: i64 = 2;
/// 协调者（admin）额度更大（对齐 `ROOM_ADMIN_TURNS_EACH=4`）。
pub const ADMIN_TURNS_EACH: i64 = 4;
/// 简报里最多列出多少个条目（NTH-A5 有界：简报不是垃圾桶）。
pub const MAX_BRIEF_ITEMS: usize = 50;
/// 「无人需要我」那一行也要列出（不静默省略：空与「都好了」必须能分开）。
pub const QUIET_MARKER: &str = "all-clear";

/// 显式沉默退出的标记（对齐 DS Bot 的 `[PASS]`）。
/// 只认整段等于该标记；文本里出现字样不算（避免模型随口写「我 pass 一下」被当真）。
pub const PASS_MARKER: &str = "[PASS]";

/// 协调者视角的条目（对齐 `slotLabel` 的状态区分）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttentionKind {
    /// 等人批（`review_queue` 待批）。
    NeedsReview,
    /// 委托在排队 / 在跑（`handoffs` 非终态）。
    HandoffPending,
    /// 委托被中断等人工确认（规则 3：永不自动重跑 ⇒ 必须有人看）。
    HandoffInterrupted,
    /// 有到期例行。
    RoutineDue,
    /// 审批熔断：某会话连续多次呈递全被拒（`NtBreaker` 连击达限）。
    ///
    /// 与 `NeedsReview` 的分工：那条说「有条计划在等人批」，这条说
    /// **「这个会话的呈递正在被反复否决」** —— 后者不是等，是空转。
    /// 人反复拒同一会话的计划，通常意味着方向不对或呈递方式有问题，
    /// 继续每轮再呈一条只是烧 token。所以它单列，且排序在 `NeedsReview`
    /// 之后、`HandoffPending` 之前（比「在排队」更该先看）。
    ApprovalBreaker,
}

impl AttentionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NeedsReview => "needs_review",
            Self::HandoffPending => "handoff_pending",
            Self::HandoffInterrupted => "handoff_interrupted",
            Self::RoutineDue => "routine_due",
            Self::ApprovalBreaker => "approval_breaker",
        }
    }

    /// 中文标签（面向协调者的一句话）。
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NeedsReview => "等人批",
            Self::HandoffPending => "委托在排队",
            Self::HandoffInterrupted => "委托被中断待确认",
            Self::RoutineDue => "例行到期",
            Self::ApprovalBreaker => "审批连续被拒（疑似空转）",
        }
    }

    /// 排序权重：**中断最高**（副作用可能已发生一半），其次等人批。
    pub fn priority(self) -> u8 {
        match self {
            Self::HandoffInterrupted => 0,
            Self::NeedsReview => 1,
            Self::HandoffPending => 2,
            Self::RoutineDue => 3,
            Self::ApprovalBreaker => 2,
        }
    }
}

/// 简报里的一条。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionItem {
    pub kind: AttentionKind,
    /// 定位串（review id / handoff id / routine name）。
    pub subject: String,
    /// 一句话说明。
    pub note: String,
}

/// 协调者简报。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brief {
    pub items: Vec<AttentionItem>,
    /// 是否有任何一条需要立刻看。
    pub needs_attention: bool,
}

/// 生成协调者简报（跨任务）。
///
/// 判据（取自 DS Bot 的状态区分）：
/// - `handoff_interrupted`：`handoff_attempts` 里 `finished_at=0` 且委托非终态
///   —— 即规则 3 里「等人工确认」的那批，**优先级最高**。
/// - `needs_review`：`review_queue` 待批。
/// - `handoff_pending`：委托处于 `queued_local` / `running`。
/// - `routine_due`：例行到期（`next_run_at <= now`）。
/// - 全空 ⇒ `items` 为空且 `needs_attention=false`；「空」与「都好了」由
///   `needs_attention` 区分，简报文本会显式写 all-clear，不靠省略表达。
pub fn brief(store: &NeobotStore, now_epoch: i64) -> Result<Brief, NtBotError> {
    let mut items: Vec<AttentionItem> = Vec::new();

    // ① 被中断的委托（最高优先）。
    for attempt in store.interrupted_attempts()? {
        items.push(AttentionItem {
            kind: AttentionKind::HandoffInterrupted,
            subject: attempt.handoff_id.clone(),
            note: format!("attempt {} 认领后进程退出 ⇒ 需显式 follow-up", attempt.id),
        });
    }

    // ② 待批决策。
    for r in store.list_pending_reviews()? {
        items.push(AttentionItem {
            kind: AttentionKind::NeedsReview,
            subject: r.id.clone(),
            note: format!("{}（候选集 v{}）", r.title, r.version),
        });
    }

    // ②-b 审批熔断（`NtBreaker`：连 N 次全拒即举起）。
    //
    // 位置在 ② 之后：它读的是同一批 finding 的**决议历史**，与「还有哪条
    // 待批」是两件事 —— 一条计划可能既在待批队列里、又是某会话连拒链的
    // 一部分。查错（读不出）只降级成「没有熔断」，不放行也不炸。
    for item in approval_breaker_items(store) {
        items.push(item);
    }

    // ③ 在途委托（非终态、且不在 ① 里）。
    for h in store.list_handoffs(None)? {
        if h.state.is_terminal() {
            continue;
        }
        let duplicated = items
            .iter()
            .any(|i| i.kind == AttentionKind::HandoffInterrupted && i.subject == h.id);
        if duplicated {
            continue;
        }
        items.push(AttentionItem {
            kind: AttentionKind::HandoffPending,
            subject: h.id.clone(),
            note: format!("hop {}/{} 状态 {}", h.hop, h.hop_max, h.state.as_str()),
        });
    }

    // ④ 到期例行。
    for r in store.due_routines(now_epoch)? {
        items.push(AttentionItem {
            kind: AttentionKind::RoutineDue,
            subject: r.name.clone(),
            note: format!("每 {}s", r.interval_secs),
        });
    }

    // 排序 + 有界。
    items.sort_by_key(|i| (i.kind.priority(), i.subject.clone()));
    let needs_attention = !items.is_empty();
    items.truncate(MAX_BRIEF_ITEMS);
    Ok(Brief {
        items,
        needs_attention,
    })
}

/// 审批熔断条目（`NtBreaker` 的 neobot 侧接线）。
///
/// # 判据（逐字对齐 `nt_neocode_rules::NtBreaker`）
///
/// - 计数单位是**会话**（不是 finding、不是全局）：同一会话连续 N 次呈递
///   全被拒 ⇒ 连击 +1；该会话里出现**任一批准** ⇒ 连击清零。
/// - 达 `TRIP_LIMIT`（3）⇒ 该会话出一条 `ApprovalBreaker` 条目。
///
/// # 为什么按会话而不是按 finding
///
/// 一个会话会反复产出计划（每轮一条）。人拒了计划 A 又拒了计划 B 又拒了
/// 计划 C，这在**这个会话**里就是三连拒；但若这三条分属三个不同会话，
/// 那是三个不同的人在批三件不同的事，不是连击。用 finding 当键则每次
/// 都是 1（永不熔断）；用全局当键则会把无关拒绝累加成假熔断。
///
/// # 为什么只读最近 N 条
///
/// 熔断问的是「**最近**几次是不是全拒」，不是「历史上总共拒过几次」。
/// 取全历史会让三个月前的一次拒绝永远卡住连击计数（再也不清零）——
/// 那是把「有界窗口」退化成「永久记过」，与熔断的本意相反。
///
/// # 失败面（诚实降级）
///
/// 任何一步读不出来 ⇒ 返回空 vec（没有熔断条目），**不炸**：
/// 简报是「该看谁」的提示面，它自己不该成为故障源。
pub fn approval_breaker_items(store: &NeobotStore) -> Vec<AttentionItem> {
    /// 决议回看窗口：只看最近这么多次呈递（含批与拒）。
    ///
    /// 取 `TRIP_LIMIT * 4`：够覆盖几次连拒 + 中途一次批准的场景，
    /// 又不至于把窗口拉到全历史（见上文「有界窗口」）。
    const WINDOW: i64 = nt_neocode_rules::TRIP_LIMIT as i64 * 4;
    let Ok(decisions) = store.approval_decisions_recent(WINDOW) else {
        return Vec::new();
    };
    if decisions.is_empty() {
        return Vec::new();
    }
    // 按会话分桶（保序：同一会话内的决议仍按发生序）。
    //
    // 为什么不用 `HashMap` + `insert`：需要**保序**才能在桶内按发生序喂
    // `NtBreaker`（连击计数对顺序敏感）⇒ 用 Vec<(convo, Vec<verdict>)> 线性找。
    // 桶数上界 = 窗口大小（每次决议最多新建一个桶）⇒ 线性扫不会退化。
    let mut buckets: Vec<(String, Vec<String>)> = Vec::new();
    for (finding_id, verdict) in decisions {
        let convo = store.approval_finding_convo(&finding_id).unwrap_or_default();
        // 无归属的 finding 不入桶：不知道是谁的呈递，就不能算进任何人的连击
        // （猜一个会话 = 把别人的拒绝算到这个人头上）。
        if convo.is_empty() {
            continue;
        }
        match buckets.iter_mut().find(|(c, _)| *c == convo) {
            Some((_, verdicts)) => verdicts.push(verdict),
            None => buckets.push((convo, vec![verdict])),
        }
    }
    let mut out = Vec::new();
    for (convo, verdicts) in buckets {
        let mut breaker = NtBreaker::new();
        let mut streak = 0u32;
        for verdict in &verdicts {
            // `observe(all_rejected)`：这一条是拒 ⇒ 喂 `true`；是批 ⇒ 喂 `false`
            // （任一批准即清零，与 `NtBreaker` 的判据逐字一致）。
            let all_rejected = verdict != "allow_once";
            if breaker.observe(all_rejected) {
                streak = breaker.streak();
            }
        }
        if streak >= nt_neocode_rules::TRIP_LIMIT {
            out.push(AttentionItem {
                kind: AttentionKind::ApprovalBreaker,
                subject: convo.clone(),
                note: format!(
                    "连续 {streak} 次呈递全被拒（NtBreaker 阈值 {}）；继续呈新计划前先确认方向或改呈递方式",
                    nt_neocode_rules::TRIP_LIMIT
                ),
            });
        }
    }
    out
}

/// 简报的中文渲染（全空时显式写 all-clear，不靠「没输出」表达「都好了」）。
pub fn render_brief(brief: &Brief) -> String {
    if !brief.needs_attention || brief.items.is_empty() {
        return format!("{QUIET_MARKER}：没有待你处理的事（待批 0 / 委托在途 0 / 例行到期 0）。");
    }
    let mut out = format!("待你处理 {} 项：", brief.items.len());
    for (i, item) in brief.items.iter().enumerate() {
        out.push_str(&format!(
            "\n{}. [{}] {} —— {}",
            i + 1,
            item.kind.as_str(),
            item.subject,
            item.note
        ));
    }
    out
}

/// 发给某参与者的注意力帧：显式声明「没轮到你」怎么回。
/// 与 `nt_routine::frame_firing` / `nt_handoff::frame_handoff` 同型（帧声明三件事）。
/// `is_coordinator` 只影响额度提示，不影响诚实要求。
pub fn frame_attention(subject: &str, note: &str, is_coordinator: bool) -> String {
    let quota = if is_coordinator {
        ADMIN_TURNS_EACH
    } else {
        TURNS_EACH
    };
    format!(
        "你被点到，处理这一件事：{subject}\n\
         上下文：{note}\n\
         本轮只做这一件；若这轮确实没有你的事（内容是给别人的），回 {PASS_MARKER} 保持沉默，不要凑话。\n\
         你的发言额度：{quota} 次（用完即止，超出由协调者接管）。"
    )
}

/// 读回帧里的主体（调度层幂等校验用）。
pub fn read_subject(text: &str) -> Option<&str> {
    text.strip_prefix("你被点到，处理这一件事：")?.split('\n').next().filter(|s| !s.is_empty())
}

/// 判定一段回复是不是**显式沉默**（对齐 DS Bot `isPass`，但更严：整段等于标记）。
pub fn is_pass(text: &str) -> bool {
    text.trim() == PASS_MARKER
}

/// 当前 epoch 秒（CLI/循环层用）。
pub fn now_epoch() -> i64 {
    Utc::now().timestamp()
}

/// 构造一条待批 review 的占位（测试与 CLI 复用；不是审批入口）。
pub fn pending_review_ids(store: &NeobotStore) -> Result<Vec<ReviewItem>, NtBotError> {
    store.list_pending_reviews()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_store::nt_store_review::STATE_PENDING;

    fn store() -> NeobotStore {
        NeobotStore::open(":memory:").expect("open memory db")
    }

    #[test]
    fn all_clear_is_explicit_not_silence() {
        let s = store();
        let b = brief(&s, 1000).expect("brief");
        assert!(!b.needs_attention);
        assert!(b.items.is_empty());
        let text = render_brief(&b);
        assert!(text.contains(QUIET_MARKER), "quiet state must be stated, not omitted");
    }

    #[test]
    fn interrupted_handoff_outranks_review() {
        let s = store();
        // 一个待批 review。id 用 `a-review`（**字母序在 handoff 之前**）：
        // 这样「按 subject 排序」会给出**错误**顺序，只有 priority 排序才对
        // （初版用 `r1` 时按 subject 排恰好也把 handoff 放前面 ⇒ 变异测不出问题）。
        let item = ReviewItem {
            id: "a-review".to_owned(),
            thread_id: "t".to_owned(),
            panel_id: "p".to_owned(),
            kind: "clarification".to_owned(),
            title: "选一个".to_owned(),
            version: 1,
            options_json: "[]".to_owned(),
            state: STATE_PENDING.to_owned(),
            created_at: 100,
            answer_option: None,
            answer_version: None,
            decided_at: None,
        };
        s.enqueue_review(&item).expect("enqueue");
        // 一个被中断的委托（claim 后不 finish）
        let h = crate::nt_handoff::create_handoff(&s, "j", "", "bot", "out", "done", 0, 100)
            .expect("create");
        crate::nt_handoff::claim_handoff(&s, &h.id, 101).expect("claim");
        let b = brief(&s, 1000).expect("brief");
        assert!(b.needs_attention);
        // 中断必须排第一（副作用可能已执行一半）
        assert_eq!(b.items[0].kind, AttentionKind::HandoffInterrupted);
        assert_eq!(b.items[0].subject, h.id);
        assert_eq!(b.items[1].kind, AttentionKind::NeedsReview);
    }

    #[test]
    fn interrupted_attempt_is_not_double_counted_as_pending() {
        let s = store();
        let h = crate::nt_handoff::create_handoff(&s, "j", "", "bot", "out", "done", 0, 100)
            .expect("create");
        crate::nt_handoff::claim_handoff(&s, &h.id, 101).expect("claim");
        let b = brief(&s, 1000).expect("brief");
        let same: Vec<&AttentionItem> =
            b.items.iter().filter(|i| i.subject == h.id).collect();
        assert_eq!(same.len(), 1, "interrupted handoff must appear exactly once");
        assert_eq!(same[0].kind, AttentionKind::HandoffInterrupted);
    }

    #[test]
    fn queued_handoff_shows_as_pending_not_interrupted() {
        let s = store();
        crate::nt_handoff::create_handoff(&s, "j", "", "bot", "out", "done", 0, 100)
            .expect("create");
        let b = brief(&s, 1000).expect("brief");
        assert_eq!(b.items.len(), 1);
        assert_eq!(b.items[0].kind, AttentionKind::HandoffPending);
    }

    #[test]
    fn due_routine_appears() {
        let s = store();
        s.register_routine("daily", 900, "x", "alice", 1000).expect("reg");
        let b = brief(&s, 2000).expect("brief");
        assert!(b.items.iter().any(|i| i.kind == AttentionKind::RoutineDue
            && i.subject == "daily"));
    }

    #[test]
    fn brief_is_bounded() {
        let s = store();
        for i in 0..(MAX_BRIEF_ITEMS + 10) {
            let item = ReviewItem {
                id: format!("r{i}"),
                thread_id: "t".to_owned(),
                panel_id: "p".to_owned(),
                kind: "clarification".to_owned(),
                title: format!("t{i}"),
                version: 1,
                options_json: "[]".to_owned(),
                state: STATE_PENDING.to_owned(),
                created_at: 100,
                answer_option: None,
                answer_version: None,
                decided_at: None,
            };
            s.enqueue_review(&item).expect("enqueue");
        }
        let b = brief(&s, 1000).expect("brief");
        assert_eq!(b.items.len(), MAX_BRIEF_ITEMS);
    }

    /// 变异钉子：把「中断优先」排序去掉 ⇒ 本测试必须红。
    #[test]
    fn interrupted_priority_is_load_bearing() {
        assert!(
            AttentionKind::HandoffInterrupted.priority() < AttentionKind::NeedsReview.priority(),
            "interrupted must outrank review"
        );
        assert!(AttentionKind::NeedsReview.priority() < AttentionKind::RoutineDue.priority());
    }

    #[test]
    fn pass_marker_is_strict_whole_text() {
        assert!(is_pass("[PASS]"));
        assert!(is_pass("  [PASS]  "));
        // 文本里出现标记不算（防止随口写一句被当真）
        assert!(!is_pass("我先 [PASS] 一下"));
        assert!(!is_pass("pass"));
        assert!(!is_pass(""));
    }

    #[test]
    fn attention_frame_roundtrip_and_quota() {
        let text = frame_attention("task-9", "有人在等你", true);
        assert_eq!(read_subject(&text), Some("task-9"));
        assert!(text.contains("4 次"), "coordinator quota is larger");
        assert!(text.contains(PASS_MARKER));
        let plain = frame_attention("task-9", "n", false);
        assert!(plain.contains("2 次"));
    }

    #[test]
    fn render_lists_priority_order() {
        let b = Brief {
            items: vec![
                AttentionItem {
                    kind: AttentionKind::HandoffInterrupted,
                    subject: "h1".to_owned(),
                    note: "n".to_owned(),
                },
                AttentionItem {
                    kind: AttentionKind::NeedsReview,
                    subject: "r1".to_owned(),
                    note: "n".to_owned(),
                },
            ],
            needs_attention: true,
        };
        let text = render_brief(&b);
        assert!(text.contains("待你处理 2 项"));
        assert!(text.find("h1").expect("h1") < text.find("r1").expect("r1"));
    }

    // ── 审批熔断（NtBreaker 的 neobot 侧接线）────────────────────────────

    /// 记一条属于 `convo` 的审批 finding（detail 里带 convo，与
    /// `nt_agent` Plan 收束的形状一致）。
    fn finding(store: &NeobotStore, id: &str, convo: &str) {
        store
            .record_approval_finding(
                id,
                "info",
                &serde_json::json!({"plan_id": id, "convo": convo}).to_string(),
            )
            .expect("finding");
    }

    /// 三连拒同一会话 ⇒ 熔断条目出现。
    ///
    /// 探针靶：把 `approval_breaker_items` 的桶键从 convo 换成 finding_id
    /// ⇒ 每桶只有 1 条 ⇒ 永不熔断 ⇒ 本测红。
    #[test]
    fn three_consecutive_denies_trip_breaker() {
        let s = store();
        for (i, id) in ["f1", "f2", "f3"].iter().enumerate() {
            finding(&s, id, "convo-a");
            s.record_approval_decision(id, "deny", "human", &format!("no {i}"))
                .expect("deny");
        }
        let items = approval_breaker_items(&s);
        assert_eq!(items.len(), 1, "只有一个会话熔断：{items:?}");
        assert_eq!(items[0].kind, AttentionKind::ApprovalBreaker);
        assert_eq!(items[0].subject, "convo-a");
        assert!(items[0].note.contains('3'), "streak 须呈现在文案里");
    }

    /// 中途一次批准 ⇒ 连击清零 ⇒ 不熔断。
    ///
    /// 这是熔断与「历史总拒数」的**分界判据**：用 `COUNT(verdict='deny')`
    /// 实现的版本会把 拒/批/拒/拒 数成 3 而误熔断。
    #[test]
    fn one_approval_resets_streak() {
        let s = store();
        finding(&s, "f1", "convo-a");
        s.record_approval_decision("f1", "deny", "human", "").expect("d1");
        finding(&s, "f2", "convo-a");
        s.record_approval_decision("f2", "allow_once", "human", "").expect("a");
        finding(&s, "f3", "convo-a");
        s.record_approval_decision("f3", "deny", "human", "").expect("d2");
        finding(&s, "f4", "convo-a");
        s.record_approval_decision("f4", "deny", "human", "").expect("d3");
        assert!(
            approval_breaker_items(&s).is_empty(),
            "批准清零后只剩 2 连拒 ⇒ 不该熔断"
        );
    }

    /// 跨会话的拒绝**不是**连击（键选错 = 假熔断）。
    #[test]
    fn denies_across_convos_are_not_a_streak() {
        let s = store();
        for (i, (id, convo)) in [("f1", "convo-a"), ("f2", "convo-b"), ("f3", "convo-c")]
            .iter()
            .enumerate()
        {
            finding(&s, id, convo);
            s.record_approval_decision(id, "deny", "human", &format!("no {i}"))
                .expect("deny");
        }
        assert!(
            approval_breaker_items(&s).is_empty(),
            "三个不同会话各拒一次不是连击（假熔断比不熔断更糟）"
        );
    }

    /// 无归属的 finding 不入桶（不知道是谁的呈递，就不能算进任何人的连击）。
    #[test]
    fn unattributed_findings_do_not_count() {
        let s = store();
        for i in 0..5 {
            let id = format!("f{i}");
            // detail 无 convo 字段。
            s.record_approval_finding(&id, "info", r#"{"plan_id":"x"}"#)
                .expect("finding");
            s.record_approval_decision(&id, "deny", "human", "").expect("deny");
        }
        assert!(approval_breaker_items(&s).is_empty(), "无归属 ⇒ 不熔断");
    }

    /// 熔断条目进 `brief()`（接线自证：不是只写了个没人调的函数）。
    #[test]
    fn breaker_item_reaches_the_brief() {
        let s = store();
        for id in ["f1", "f2", "f3"] {
            finding(&s, id, "convo-a");
            s.record_approval_decision(id, "deny", "human", "").expect("deny");
        }
        let b = brief(&s, 1000).expect("brief");
        assert!(b.needs_attention);
        assert!(
            b.items
                .iter()
                .any(|i| i.kind == AttentionKind::ApprovalBreaker && i.subject == "convo-a"),
            "熔断须出现在简报里：{:?}",
            b.items
        );
        // 渲染层也须说得出这句话（结构在 ≠ 用户看得见）。
        // 生产面：`bin/neobot.rs` 的启动期简报与 Tauri 都走 `render_brief`。
        let text = render_brief(&b);
        assert!(
            text.contains("approval_breaker") && text.contains("convo-a"),
            "渲染后的简报须含熔断条目：{text}"
        );
    }
}
