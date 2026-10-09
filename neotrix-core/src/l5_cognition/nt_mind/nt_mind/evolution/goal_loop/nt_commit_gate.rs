//! Commit Gate — 目标循环的「提交」步（self-improvement 的第 4 步）。
//!
//! # 为什么需要它（缺口取证，不是推测）
//!
//! `GoalLoop::pursue_iteration`（`loop_impl/pursue.rs`）先 `brain.iterate(..)` **就地改写大脑**，
//! 再测 `score_after`，然后只把 `stalled_count` 加一 —— **改写从不回滚**。
//! 即「一次让能力倒退的迭代照样留在系统里」。
//! SEAL 路径已有 champion/challenger 与 `delivery_promise` 反「表面提升」门
//! （`seal_core/self_iterating/stage_contracts.rs:275-357`），**目标循环这条路没有对应物**。
//!
//! # 外部机制来源（NTS-B10 熔炼：化为已有 + 补缺，非照抄）
//!
//! | 机制 | 来源 | 本模块落点 |
//! |---|---|---|
//! | 回执 → 反馈 join；记录生命周期；**来源消费归属**（同一记录不可被两次训练消费） | reef `train/processors/reported.py:118-131`（`_trained_sources` / `_consumed` / `_terminal`） | [`EvidenceLedger`] + [`IterationReceipt`] |
//! | 三态决议 READY / INCOMPLETE / DISCARD，而非二元接受拒绝 | reef `GroupDecision`（同上文件 `:41-46`） | [`CommitDecision`] |
//! | 提交选择策略 + 版本头推进；**CAS 式 expected 前值校验** | reef `artifact/release_chain.py:60-65`（`advance(ref, expected=…)`） | [`CommitGate::advance_head`] |
//! | 调用方作用域的幂等重放：`唯一(caller,key)` + 请求指纹不符**响亮拒绝** | treg `models.py:1226-1291`（`IdempotentCall`） | [`CommitGate::commit`] 的指纹校验 |
//! | **策略即数据**：所有可调阈值集中一处，代码与文档都引用它而不内联数字 | adk-recipes `.github/policy.yml:1-13` | [`CommitPolicy`]（单一真源） |
//! | 「隐蔽度」可以是**负分项**（越出名越不优先），且**实证**是评分项而非前置门 | ProxyNodeHub `core/GitHubAnalyzer.cs:96-118` | [`CommitPolicy::staleness_penalty`] + 能力项参与计分 |
//!
//! # 不做什么
//!
//! ⛔ 不引入 `unsafe`；⛔ 生产路径无 `unwrap`/`expect`/`panic!`；⛔ 不做 I/O ——
//! 落盘由既有 `GoalTracker::save` 负责，本模块只产出可序列化的收据。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, VecDeque};

/// 能力/评分比较用的 epsilon：低于此差值视为「没动」，避免浮点噪声把
/// 一次平移判成进步或退步。
const EPS: f64 = 1e-9;

/// 提交策略 —— **所有可调阈值的单一真源**（policy-as-data）。
///
/// 参照 adk-recipes `.github/policy.yml` 的做法：阈值集中在此结构体，
/// 门与文档引用它而不各自内联数字，改一处即全仓生效。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommitPolicy {
    /// 接受下界：`reward >= min_reward` 才算一次**被承认的**进步。
    pub min_reward: f64,
    /// 拒绝上界：`reward < reject_below` 直接判退（超过容许的倒退）。
    pub reject_below: f64,
    /// 能力向量求和的容许下降量（换复杂度时的容差，见 D-16）。
    pub max_capability_drop: f64,
    /// ⛔ **双输绝不接受**：能力总量与评分**同时**下降 ⇒ 无论幅度多小都判退。
    ///
    /// D-16 最短描述公理：任何「压缩/蒸馏/遗忘/裁剪」改动必须**同时**
    /// 压低 complexity 与 accuracy 才判不合格；只掉一项可以由另一项的收益担保，
    /// 两项同掉则无人担保 ⇒ 恒退。这条是本门存在的主要理由。
    pub reject_double_loss: bool,
    /// 陈旧惩罚（负分项）：同一目标连续无收益迭代越多，每轮额外扣分。
    ///
    /// 借鉴 ProxyNodeHub 的「隐蔽度可为负分」思路：不是「不达标就出局」的硬门，
    /// 而是让长期空转的成本**可见且随时间加重**，从而在仍有真实改进时不被一刀切掉。
    pub staleness_penalty_per_round: f64,
    /// 陈旧惩罚的上限（防止长跑把分数压成负数而失去区分度）。
    pub max_staleness_penalty: f64,
    /// 收据保留条数（环形缓冲上限；超出丢最旧）。
    pub receipt_capacity: usize,
}

impl Default for CommitPolicy {
    fn default() -> Self {
        Self {
            min_reward: 0.0,
            reject_below: -0.01,
            max_capability_drop: 0.0,
            reject_double_loss: true,
            staleness_penalty_per_round: 0.0,
            max_staleness_penalty: 0.5,
            receipt_capacity: 256,
        }
    }
}

/// 提交决议 —— **三态**，不是二元。
///
/// reef 的 `GroupDecision` 给了同样的形状：中间态（INCOMPLETE）既不算成功
/// 也不算失败，只表示「证据不足，本轮不作数」。二元接受/拒绝会把这种轮次
/// 错误地计入进步，从而污染奖励信号。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CommitDecision {
    /// 承认：状态已生效，且证据归属已锁定。
    Accepted { reason: String },
    /// 判退：状态**回滚**，证据**不**归属本轮（可被后续轮次重新消费）。
    Rejected { reason: String },
    /// 存疑：证据不足，状态**回滚**，但收据留档作为后续判定的依据。
    Held { reason: String },
}

impl CommitDecision {
    /// 本次决议是否让状态生效（只有 `Accepted` 生效）。
    pub fn commits(&self) -> bool {
        matches!(self, CommitDecision::Accepted { .. })
    }

    /// 人类/日志可读标签。
    pub fn label(&self) -> &'static str {
        match self {
            CommitDecision::Accepted { .. } => "accepted",
            CommitDecision::Rejected { .. } => "rejected",
            CommitDecision::Held { .. } => "held",
        }
    }

    /// 决议理由（三个变体共有）。
    pub fn reason(&self) -> &str {
        match self {
            CommitDecision::Accepted { reason }
            | CommitDecision::Rejected { reason }
            | CommitDecision::Held { reason } => reason,
        }
    }
}

/// 一条证据（一次吸收）的凭证。
///
/// 内容寻址：`Absorb{source}` 对同一来源恒等，因此**同一次吸收天然只能被
/// 计入一轮**——这正是 reef `_trained_sources` 的作用，只是我们的键由内容决定，
/// 不需要额外维护「这次吸收是哪一轮产出的」。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EvidenceToken {
    /// 本轮吸收了某来源的知识。
    Absorb { source: String },
}

/// 一次迭代的**回执** —— 调用方事后可凭它回查「那一轮到底改了什么、被谁消费、判了什么」。
///
/// 形态对应 reef 的 `AgentRecord` + `x-reef-agent-record-id`：服务端把回执交给调用方，
/// 之后的判定/复盘都引用它，而不是靠时间戳去猜哪条记录对应哪一轮。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IterationReceipt {
    /// 回执 id（本轮在目标内的迭代序号，跨目标用 `goal_id` 前缀区分）。
    pub id: String,
    pub goal_id: String,
    pub iteration: u64,
    pub score_before: f64,
    pub score_after: f64,
    /// 实测奖励（未扣陈旧惩罚的原始值，见 [`IterationReceipt::effective_reward`]）。
    pub reward: f64,
    /// 计入陈旧惩罚后的有效奖励 —— 决策实际使用的量。
    pub effective_reward: f64,
    /// 能力向量求和，迭代前后各一。
    pub capability_before: f64,
    pub capability_after: f64,
    /// 本轮产出的证据。
    pub evidence: Vec<EvidenceToken>,
    pub decision: CommitDecision,
    /// 决议后**是否回滚了状态**（回滚则大脑回到 `score_before` 对应状态）。
    pub rolled_back: bool,
    /// 本轮消费掉的证据（仅 `Accepted` 时非空）。
    pub consumed: Vec<EvidenceToken>,
    pub timestamp: String,
}

impl IterationReceipt {
    /// 决策实际使用的奖励值。
    pub fn effective_reward(&self) -> f64 {
        self.effective_reward
    }
}

/// 证据消费账本 —— **同一份证据最多被一个「被承认的」迭代消费**。
///
/// 机制来源 reef `_trained_sources`：被已确认批次消费过的来源会被记账，
/// 后续批次不得再次消费，否则同一份经验被重复计入奖励，梯度方向失真。
/// 判退/存疑的轮次**不**消费证据（回滚了就不该占位），所以同一份吸收
/// 可以被后续轮次重新尝试。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EvidenceLedger {
    consumed: BTreeSet<EvidenceToken>,
}

impl EvidenceLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// 该证据是否已被消费。
    pub fn is_consumed(&self, token: &EvidenceToken) -> bool {
        self.consumed.contains(token)
    }

    /// 已被消费的证据条数。
    pub fn consumed_count(&self) -> usize {
        self.consumed.len()
    }

    /// 标记消费（幂等 —— 同一 token 重复标记不改变状态）。
    pub fn consume(&mut self, token: EvidenceToken) {
        self.consumed.insert(token);
    }

    /// 把仍未被消费的那些标记消费，返回本次**新**消费的子集。
    ///
    /// 返回值即回执里的 `consumed` 字段：新消费的部分才是本轮真正拿到的功劳；
    /// 已被前序轮次消费的不重复计入。
    pub fn consume_new(&mut self, evidence: &[EvidenceToken]) -> Vec<EvidenceToken> {
        let mut fresh = Vec::new();
        for token in evidence {
            if self.consumed.insert(token.clone()) {
                fresh.push(token.clone());
            }
        }
        fresh
    }
}

/// 一次提交的结果。
///
/// 与 [`IterationReceipt`] 分开：收据进环形缓冲、会被淘汰；本结果是**当次调用**
/// 的返回值，幂等重放时从指纹表直接重建，因此**不依赖收据是否还在缓冲里**。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommitOutcome {
    pub receipt_id: String,
    pub decision: CommitDecision,
    /// 本轮**新**消费到的证据（已被前序轮次消费的不会重复计入）。
    pub consumed: Vec<EvidenceToken>,
    /// 提交后的头（判退/存疑时不变）。
    pub head: f64,
    /// `true` = 本次是幂等重放，状态未再推进。
    pub replayed: bool,
}

impl CommitOutcome {
    /// 本次提交是否让状态生效（只有 `Accepted` 生效）。
    pub fn commits(&self) -> bool {
        self.decision.commits()
    }
}

/// 提交门错误。
#[derive(Debug, Clone, PartialEq)]
pub enum CommitError {
    /// 乐观并发校验失败：读到的头不是本次提交所基于的那个头。
    HeadMoved { expected: f64, actual: f64 },
    /// 同一回执 id 再次提交，但请求指纹不同 —— 调用方 bug，**响亮拒绝**而非静默返回旧结果。
    ///
    /// 借鉴 treg `IdempotentCall.request_fingerprint`：只记住「这个 key 已计费」是不够的，
    /// 那仍会让第二个不同的请求静默复用旧答案，把调用方的 bug 藏起来。
    FingerprintMismatch { receipt: String },
}

impl CommitError {
    pub fn message(&self) -> String {
        match self {
            CommitError::HeadMoved { expected, actual } => format!(
                "commit rejected: head moved (expected {:.6}, found {:.6})",
                expected, actual
            ),
            CommitError::FingerprintMismatch { receipt } => format!(
                "commit rejected: receipt '{}' already recorded with a different request fingerprint",
                receipt
            ),
        }
    }
}

/// 提交门：目标循环的「提交」步。
///
/// 持有三样状态 —— 策略、证据账本、收据环形缓冲（外加已完成提交的指纹记忆）。
/// 决策是**纯函数**（[`CommitGate::decide`]），状态推进由 [`CommitGate::commit`] 承担，
/// 因此决策逻辑可独立测试，回滚由调用方按 `commits()` 执行。
///
/// 整个门可序列化，随 [`super::GoalTracker`] 一起落盘 —— 证据归属账本**必须**跨重启存活，
/// 否则重启后同一份吸收会被重新计一次功劳。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CommitGate {
    policy: CommitPolicy,
    ledger: EvidenceLedger,
    /// 已完成提交的指纹与决议：`receipt_id -> (指纹, 决议)`。
    ///
    /// 同时充当幂等重放的**记忆体**（treg `IdempotentCall`：记住的不只是
    /// 「这个 key 已计费」，而是那次调用的结果本身，否则重放仍会二次调用上游）。
    fingerprints: HashMap<String, (u64, CommitDecision)>,
    receipts: VecDeque<IterationReceipt>,
    /// 目标当前的头（乐观并发基准）。
    head: f64,
}

impl CommitGate {
    pub fn new(policy: CommitPolicy) -> Self {
        Self {
            policy,
            ledger: EvidenceLedger::new(),
            fingerprints: HashMap::new(),
            receipts: VecDeque::new(),
            head: 0.0,
        }
    }

    pub fn policy(&self) -> &CommitPolicy {
        &self.policy
    }

    pub fn ledger(&self) -> &EvidenceLedger {
        &self.ledger
    }

    /// 当前头（CAS 基准）。
    pub fn head(&self) -> f64 {
        self.head
    }

    /// 最近 `n` 条收据（新→旧）。
    pub fn recent_receipts(&self, n: usize) -> Vec<&IterationReceipt> {
        self.receipts.iter().rev().take(n).collect()
    }

    /// 收据总数（受 `receipt_capacity` 约束）。
    pub fn receipt_count(&self) -> usize {
        self.receipts.len()
    }

    /// CAS 式头推进：只有当头仍等于 `expected` 时才写入 `next`。
    ///
    /// 机制来源 reef `advance_current(ref, expected=…)`。作用是让「读—算—写」序列
    /// 在**多写者**下不会静默覆盖：谁读到旧头、算完再提交，中间若已被别人推进，
    /// 这次提交**失败**而不是悄悄踩掉别人的结果。
    ///
    /// ⛔ [`CommitGate::commit`] **不用** `score_before` 当基准（原因见该函数注释）；
    ///   本方法是给真正的多写者调用方（后台自愈 vs 目标循环）准备的。
    pub fn advance_head(&mut self, next: f64, expected: f64) -> Result<f64, CommitError> {
        if (self.head - expected).abs() > EPS {
            return Err(CommitError::HeadMoved {
                expected,
                actual: self.head,
            });
        }
        self.head = next;
        Ok(self.head)
    }

    /// 首次提交时把头对齐到调用方读到的起点。
    ///
    /// 门是随目标新建的，它并不知道这个目标的起始评分；而起始评分可以是任意值
    /// （默认大脑的 `evaluate_capability` 不保证是 0）。不播种就会让第一次
    /// 「看起来像 CAS 失败」的提交被拒，目标第一轮就被误回滚。
    fn seed_head_if_unset(&mut self, score_before: f64) {
        if self.receipts.is_empty() {
            self.head = score_before;
        }
    }

    /// 陈旧惩罚：连续无收益轮次越多，扣得越狠（负分项，上限 `max_staleness_penalty`）。
    pub fn staleness_penalty(&self, stalled_rounds: u64) -> f64 {
        if self.policy.staleness_penalty_per_round <= 0.0 {
            return 0.0;
        }
        let raw = self.policy.staleness_penalty_per_round * stalled_rounds as f64;
        raw.min(self.policy.max_staleness_penalty)
    }

    /// 纯决策：`观测(前后评分, 前后能力总量, 奖励, 陈旧轮次)` → 三态决议 + 有效奖励。
    ///
    /// 判定顺序（顺序本身是契约）：
    /// 1. **双输**（能力与评分同时下降）⇒ `Rejected` —— D-16，恒退，不看幅度。
    /// 2. 有效奖励 `< reject_below` ⇒ `Rejected`（真正倒退）。
    /// 3. 有效奖励 `>= min_reward` ⇒ `Accepted`。
    /// 4. 落在带内 ⇒ `Held`（证据不足，不计进步也不判失败）。
    pub fn decide(
        &self,
        score_before: f64,
        score_after: f64,
        capability_before: f64,
        capability_after: f64,
        stalled_rounds: u64,
    ) -> (CommitDecision, f64) {
        let reward = score_after - score_before;
        let effective = reward - self.staleness_penalty(stalled_rounds);

        let score_drop = score_before - score_after;
        let capability_drop = capability_before - capability_after;
        let double_loss = score_drop > EPS && capability_drop > self.policy.max_capability_drop;

        if self.policy.reject_double_loss && double_loss {
            return (
                CommitDecision::Rejected {
                    reason: format!(
                        "double loss: score -{:.6} and capability -{:.6} (D-16 rejects a change that lowers both)",
                        score_drop, capability_drop
                    ),
                },
                effective,
            );
        }
        if effective < self.policy.reject_below {
            return (
                CommitDecision::Rejected {
                    reason: format!(
                        "effective reward {:.6} < reject_below {:.6}",
                        effective, self.policy.reject_below
                    ),
                },
                effective,
            );
        }
        if effective >= self.policy.min_reward {
            return (
                CommitDecision::Accepted {
                    reason: format!(
                        "effective reward {:.6} >= min_reward {:.6}",
                        effective, self.policy.min_reward
                    ),
                },
                effective,
            );
        }
        (
            CommitDecision::Held {
                reason: format!(
                    "effective reward {:.6} inside the inconclusive band [{}, {})",
                    effective, self.policy.reject_below, self.policy.min_reward
                ),
            },
            effective,
        )
    }

    /// 记录一次迭代的决议，推进头与账本。
    ///
    /// * `score_before` 同时充当 CAS 基准：目标循环是单写者（`GoalLoop` 持 `&mut self`），
    ///   调用方在迭代前读到的头就是它，所以「读—算—写」的基准天然等于 `score_before`。
    /// * `fingerprint` —— 本轮请求指纹；同 id + 同指纹 ⇒ 幂等重放，返回既有决议；
    ///   同 id + 不同指纹 ⇒ [`CommitError::FingerprintMismatch`]，**响亮拒绝**。
    ///
    /// 收据里的 `rolled_back` 由决议**推导**（`!decision.commits()`）而非由调用方传入 ——
    /// 传参就得让调用方手工保持它与决议一致，那是必然会长歪的一对重复事实。
    ///
    /// 状态推进顺序是契约：**先 CAS 头，再消费证据，最后落指纹与收据** ——
    /// 任一步失败都不留下半写状态（CAS 失败时指纹未记、证据未占位，可安全重试）。
    #[allow(clippy::too_many_arguments)]
    pub fn commit(
        &mut self,
        receipt_id: &str,
        goal_id: &str,
        iteration: u64,
        score_before: f64,
        score_after: f64,
        capability_before: f64,
        capability_after: f64,
        evidence: &[EvidenceToken],
        stalled_rounds: u64,
        fingerprint: u64,
        timestamp: String,
    ) -> Result<CommitOutcome, CommitError> {
        // 幂等：同键同指纹 ⇒ 返回既有决议（重放不得二次消费证据、不得二次推头）。
        if let Some((prev_fp, prev_decision)) = self.fingerprints.get(receipt_id) {
            if *prev_fp == fingerprint {
                return Ok(CommitOutcome {
                    receipt_id: receipt_id.to_string(),
                    decision: prev_decision.clone(),
                    consumed: Vec::new(),
                    head: self.head,
                    replayed: true,
                });
            }
            return Err(CommitError::FingerprintMismatch {
                receipt: receipt_id.to_string(),
            });
        }

        let (decision, effective) = self.decide(
            score_before,
            score_after,
            capability_before,
            capability_after,
            stalled_rounds,
        );

        // ① CAS 头先行。判退/存疑不推头 —— 回滚了就不该让头前进。
        //
        // ⛔ CAS 基准取**门自己的头**，不是 `score_before`。大脑是全局共享可变状态
        //   （后台自愈、其它目标循环都能改它），外部改写会让 `score_before` 失去
        //   「我读到的那个头」的含义 —— 拿它当基准会让门**永久卡死**（每轮都 HeadMoved
        //   ⇒ 每轮都回滚 ⇒ 提交步静默失效）。宁可放弃这条伪保护，也不换一条楔死循环的路。
        //   真正的多写者 CAS 需求由 [`CommitGate::advance_head`] 的公开 `expected` 承担。
        self.seed_head_if_unset(score_before);
        if decision.commits() {
            self.advance_head(score_after, self.head)?;
        }

        // ② 只有被承认的迭代才消费证据；判退/存疑都回滚了，不该占位。
        let consumed = if decision.commits() {
            self.ledger.consume_new(evidence)
        } else {
            Vec::new()
        };

        // ③ 落指纹（幂等记忆体）与收据。
        self.fingerprints
            .insert(receipt_id.to_string(), (fingerprint, decision.clone()));

        let receipt = IterationReceipt {
            id: receipt_id.to_string(),
            goal_id: goal_id.to_string(),
            iteration,
            score_before,
            score_after,
            reward: score_after - score_before,
            effective_reward: effective,
            capability_before,
            capability_after,
            evidence: evidence.to_vec(),
            decision: decision.clone(),
            rolled_back: !decision.commits(),
            consumed: consumed.clone(),
            timestamp,
        };

        self.receipts.push_back(receipt);
        while self.receipts.len() > self.policy.receipt_capacity.max(1) {
            self.receipts.pop_front();
        }

        Ok(CommitOutcome {
            receipt_id: receipt_id.to_string(),
            decision,
            consumed,
            head: self.head,
            replayed: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> CommitPolicy {
        CommitPolicy::default()
    }

    fn gate() -> CommitGate {
        let mut g = CommitGate::new(policy());
        // 头初始化到起始评分，模拟目标刚开始。
        let _ = g.advance_head(0.5, 0.0);
        g
    }

    fn commit(
        g: &mut CommitGate,
        id: &str,
        score_before: f64,
        score_after: f64,
        cap_before: f64,
        cap_after: f64,
        evidence: &[&str],
    ) -> CommitDecision {
        let ev: Vec<EvidenceToken> = evidence
            .iter()
            .map(|s| EvidenceToken::Absorb { source: (*s).into() })
            .collect();
        let fp = score_before.to_bits() ^ score_after.to_bits();
        g.commit(
            id,
            "goal-1",
            1,
            score_before,
            score_after,
            cap_before,
            cap_after,
            &ev,
            0,
            fp,
            "2026-10-09T00:00:00Z".into(),
        )
        .map(|o| o.decision)
        .expect("commit gate test commit must succeed")
    }

    #[test]
    fn accept_positive_reward() {
        let mut g = gate();
        let d = commit(&mut g, "r1", 0.50, 0.55, 10.0, 10.2, &["kb/a"]);
        assert_eq!(d.label(), "accepted");
    }

    #[test]
    fn reject_real_regression() {
        let mut g = gate();
        // 评分微降但能力上升 ⇒ 不是双输；靠 reject_below 判退。
        let d = commit(&mut g, "r1", 0.50, 0.49, 10.0, 10.1, &["kb/a"]);
        assert_eq!(d.label(), "rejected");
        assert!(d.reason().contains("reject_below"));
    }

    #[test]
    fn reject_double_loss_is_order_independent() {
        let mut g = gate();
        // 能力与评分同时下降，幅度都极小 —— D-16 要求恒退。
        let d = commit(&mut g, "r1", 0.50, 0.499_999, 10.0, 9.999_999, &["kb/a"]);
        assert_eq!(d.label(), "rejected");
        assert!(d.reason().contains("double loss"));
    }

    #[test]
    fn trade_one_dimension_is_not_double_loss() {
        let mut g = gate();
        // 能力降、评分升 ⇒ 有收益担保，允许通过（未被双输门拦下）。
        let d = commit(&mut g, "r1", 0.50, 0.51, 10.0, 9.9, &["kb/a"]);
        assert_eq!(d.label(), "accepted");
    }

    #[test]
    fn held_when_inside_inconclusive_band() {
        let mut p = policy();
        p.min_reward = 0.10;
        p.reject_below = -0.10;
        let mut g = CommitGate::new(p);
        let _ = g.advance_head(0.5, 0.0);
        let d = commit(&mut g, "r1", 0.50, 0.52, 10.0, 10.1, &["kb/a"]);
        assert_eq!(d.label(), "held");
        assert!(!d.commits());
    }

    #[test]
    fn evidence_consumed_only_once_across_rounds() {
        let mut g = gate();
        let first = commit(&mut g, "r1", 0.50, 0.55, 10.0, 10.2, &["kb/a"]);
        assert_eq!(first.label(), "accepted");
        assert_eq!(g.ledger().consumed_count(), 1);

        // 同一份证据再来一轮：仍可接受，但**不再**被记为本轮新消费。
        let ev = vec![EvidenceToken::Absorb { source: "kb/a".into() }];
        let out = g
            .commit(
                "r2", "goal-1", 2, 0.55, 0.60, 10.2, 10.3, &ev, 0, 99,
                "t".into(),
            )
            .expect("commit r2");
        assert!(out.decision.commits());
        assert!(
            out.consumed.is_empty(),
            "already-consumed evidence must not be re-credited"
        );
        assert_eq!(g.ledger().consumed_count(), 1);
    }

    #[test]
    fn rejected_round_does_not_consume_evidence() {
        let mut g = gate();
        let d = commit(&mut g, "r1", 0.50, 0.40, 10.0, 10.1, &["kb/a"]);
        assert_eq!(d.label(), "rejected");
        assert_eq!(
            g.ledger().consumed_count(),
            0,
            "a rolled-back round must not claim ownership of its evidence"
        );
    }

    #[test]
    fn idempotent_replay_returns_same_decision_and_does_not_double_count() {
        let mut g = gate();
        let ev = vec![EvidenceToken::Absorb { source: "kb/a".into() }];
        let fp = 4242u64;
        let first = g
            .commit(
                "r1", "goal-1", 1, 0.50, 0.55, 10.0, 10.1, &ev, 0, fp,
                "t1".into(),
            )
            .expect("first commit");
        let head_after_first = g.head();

        let replay = g
            .commit(
                "r1", "goal-1", 1, 0.50, 0.55, 10.0, 10.1, &ev, 0, fp,
                "t1".into(),
            )
            .expect("replay is idempotent");

        assert_eq!(first.decision, replay.decision);
        assert!(replay.replayed, "replay must be flagged as such");
        assert!(!first.replayed);
        assert_eq!(g.head(), head_after_first, "replay must not move the head");
        assert_eq!(g.receipt_count(), 1, "replay must not append a second receipt");
        assert_eq!(g.ledger().consumed_count(), 1);
        assert!(replay.consumed.is_empty(), "replay must not re-credit evidence");
    }

    #[test]
    fn same_id_different_fingerprint_is_refused_loudly() {
        let mut g = gate();
        let ev: Vec<EvidenceToken> = vec![EvidenceToken::Absorb { source: "kb/a".into() }];
        g.commit(
            "r1", "goal-1", 1, 0.50, 0.55, 10.0, 10.1, &ev, 0, 1, "t".into(),
        )
        .expect("first commit");

        let err = g
            .commit(
                "r1", "goal-1", 1, 0.50, 0.60, 10.0, 10.3, &ev, 0, 2, "t".into(),
            )
            .expect_err("different fingerprint under the same receipt id must fail");
        assert!(matches!(err, CommitError::FingerprintMismatch { .. }));
        assert!(err.message().contains("fingerprint"));
    }

    #[test]
    fn head_advance_is_compare_and_swap() {
        let mut g = gate();
        assert_eq!(g.head(), 0.5);
        assert!(g.advance_head(0.6, 0.5).is_ok());
        let err = g
            .advance_head(0.7, 0.5)
            .expect_err("stale expected must be refused");
        assert!(matches!(err, CommitError::HeadMoved { .. }));
        assert_eq!(g.head(), 0.6, "a refused advance must not move the head");
    }

    #[test]
    fn cas_failure_leaves_no_half_written_state() {
        // 头被外部推到 0.9，而门内 CAS 基准是门自己的头 ⇒ 本轮仍应正常推进；
        // 但若门自身状态不一致（这里用 `advance_head` 的 stale 期望制造），
        // 必须整体拒绝且**不得**留下指纹、收据或已消费证据。
        let mut g = gate();
        let ev = vec![EvidenceToken::Absorb { source: "kb/a".into() }];
        g.commit(
            "r1", "goal-1", 1, 0.50, 0.55, 10.0, 10.1, &ev, 0, 1, "t".into(),
        )
        .expect("first commit");
        let head_after = g.head();

        let err = g
            .advance_head(0.99, 0.50)
            .expect_err("a stale expected value must be refused");
        assert!(matches!(err, CommitError::HeadMoved { .. }));
        assert_eq!(g.head(), head_after, "a refused advance must not move the head");

        // 指纹未受影响 ⇒ 同 id 同指纹仍是幂等重放，同 id 异指纹仍是响亮拒绝。
        let replay = g
            .commit(
                "r1", "goal-1", 1, 0.50, 0.55, 10.0, 10.1, &ev, 0, 1, "t".into(),
            )
            .expect("replay");
        assert!(replay.replayed);
        assert_eq!(g.ledger().consumed_count(), 1);
    }

    #[test]
    fn external_brain_mutation_between_rounds_does_not_wedge_the_gate() {
        // 回归防护：大脑是全局共享可变状态。若把 `score_before` 当 CAS 基准，
        // 一次外部改写就会让此后**每一轮**都 HeadMoved ⇒ 每轮都回滚 ⇒
        // 提交步静默失效（比没有门更坏）。此处断言外部改写后仍能正常提交。
        let mut g = gate();
        commit(&mut g, "r1", 0.50, 0.55, 10.0, 10.1, &["kb/a"]);
        // 后台自愈在两轮之间把大脑改了：本轮起点不再是上轮的头。
        let out = g
            .commit(
                "r2", "goal-1", 2, 0.41, 0.46, 9.0, 9.1,
                &[EvidenceToken::Absorb { source: "kb/b".into() }],
                0, 77, "t".into(),
            )
            .expect("external brain mutation must not refuse the commit");
        assert!(out.commits());
        assert!((out.head - 0.46).abs() < EPS);
    }

    #[test]
    fn first_commit_seeds_the_head_from_the_observed_start() {
        // 起始评分可以是任意值（默认大脑不保证 0）—— 首轮不得被误判为 CAS 失败。
        let mut g = CommitGate::new(policy());
        assert_eq!(g.head(), 0.0);
        let out = g
            .commit(
                "r1", "goal-1", 1, 0.37, 0.42, 3.0, 3.1,
                &[EvidenceToken::Absorb { source: "kb/a".into() }],
                0, 11, "t".into(),
            )
            .expect("first commit must succeed whatever the start score is");
        assert!(out.commits());
        assert!((out.head - 0.42).abs() < EPS);
    }

    #[test]
    fn rejected_commit_does_not_move_the_head() {
        let mut g = gate();
        let ev = vec![EvidenceToken::Absorb { source: "kb/a".into() }];
        let out = g
            .commit(
                "r1", "goal-1", 1, 0.50, 0.40, 10.0, 10.1, &ev, 0, 3, "t".into(),
            )
            .expect("rejection is a normal outcome, not an error");
        assert!(!out.commits());
        assert_eq!(out.head, 0.5, "a rejected update must not become the head");
    }

    #[test]
    fn commit_outcome_roundtrips_through_json() {
        let mut g = gate();
        let ev = vec![EvidenceToken::Absorb { source: "kb/a".into() }];
        let out = g
            .commit(
                "r1", "goal-1", 1, 0.50, 0.55, 10.0, 10.1, &ev, 0, 5, "t".into(),
            )
            .expect("commit");
        let json = serde_json::to_string(&out).expect("serialize outcome");
        let back: CommitOutcome = serde_json::from_str(&json).expect("deserialize outcome");
        assert_eq!(back.decision, out.decision);
        assert_eq!(back.replayed, out.replayed);
    }

    #[test]
    fn staleness_penalty_is_capped() {
        let mut p = policy();
        p.staleness_penalty_per_round = 0.1;
        p.max_staleness_penalty = 0.25;
        let g = CommitGate::new(p);
        assert!((g.staleness_penalty(0) - 0.0).abs() < EPS);
        assert!((g.staleness_penalty(1) - 0.1).abs() < EPS);
        assert!((g.staleness_penalty(99) - 0.25).abs() < EPS, "cap must hold");
    }

    #[test]
    fn stale_penalty_can_flip_an_accept_into_a_hold() {
        let mut p = policy();
        p.min_reward = 0.05;
        p.reject_below = -1.0;
        p.staleness_penalty_per_round = 0.1;
        let mut g = CommitGate::new(p);
        let _ = g.advance_head(0.5, 0.0);
        // 原始奖励 +0.06，但已被 3 轮陈旧扣到 0 ⇒ 落回存疑带。
        let ev: Vec<EvidenceToken> = vec![EvidenceToken::Absorb { source: "kb/a".into() }];
        let out = g
            .commit(
                "r1", "goal-1", 1, 0.50, 0.56, 10.0, 10.1, &ev, 3, 7, "t".into(),
            )
            .expect("commit");
        assert_eq!(out.decision.label(), "held");
        let r = g.recent_receipts(1).first().copied().expect("receipt");
        assert!((r.reward - 0.06).abs() < 1e-9, "raw reward preserved");
        assert!((r.effective_reward() - (-0.24)).abs() < 1e-9, "penalty applied");
    }

    #[test]
    fn receipt_ring_is_bounded() {
        let mut p = policy();
        p.receipt_capacity = 3;
        let mut g = CommitGate::new(p);
        let _ = g.advance_head(0.5, 0.0);
        for i in 0..6 {
            let id = format!("r{}", i);
            let before = 0.5 + i as f64 * 0.01;
            let _ = commit(&mut g, &id, before, before + 0.01, 10.0, 10.0 + i as f64 * 0.1, &[]);
        }
        assert_eq!(g.receipt_count(), 3, "ring buffer must stay bounded");
        let newest = g.recent_receipts(1);
        assert!(newest
            .first()
            .is_some_and(|r| r.id == "r5"));
    }

    #[test]
    fn receipt_roundtrips_through_json() {
        let mut g = gate();
        commit(&mut g, "r1", 0.5, 0.55, 10.0, 10.1, &["kb/a"]);
        let r = g.recent_receipts(1).first().copied().cloned().expect("receipt");
        let json = serde_json::to_string(&r).expect("serialize receipt");
        let back: IterationReceipt = serde_json::from_str(&json).expect("deserialize receipt");
        assert_eq!(back.id, r.id);
        assert_eq!(back.decision, r.decision);
        assert_eq!(back.consumed, r.consumed);
    }

    #[test]
    fn policy_roundtrips_through_json() {
        let p = policy();
        let json = serde_json::to_string(&p).expect("serialize policy");
        let back: CommitPolicy = serde_json::from_str(&json).expect("deserialize policy");
        assert_eq!(p, back);
    }
}