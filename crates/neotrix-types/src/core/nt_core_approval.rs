//! L0 正典审批类型（T06a）：五实体唯一事实源。
//!
//! `ApprovalMode` / `ActionType` / `PendingAction` 此前散落在 L6
//! `nt_approval.rs`；现收敛至此，L6 仅 `pub use` 重导出＋引擎实现。
//! `ApproveGate`（T06b）是引擎不知情的 L0 trait：L3 经回调调用，
//! L6 `ApprovalEngine` 实现并注入（T06c），L3 永不直引 L6。

use serde::{Deserialize, Serialize};
use std::time::Instant;

use super::nt_core_traits::{SovereignJudgment, JudgmentVector, ExecutionMode};

/// 审批模式：建议→自动编辑→全自动（yolo 为 `FullAuto` 别名）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApprovalMode {
    Suggest,
    AutoEdit,
    FullAuto,
}

impl ApprovalMode {
    /// 解析审批模式。**未知值返回 `Err`**，不再返回 `None` 让调用方兜底。
    ///
    /// 【缺陷（2026-10-06 修）】首版返回 `Option`，
    /// 而**唯一的调用方**（`nt_permission_profiles::plan_profile_switch`）
    /// 当时写的是 `.and_then(|s| ApprovalMode::from_str(s))`
    /// ⇒ 档位里写错一个字母 ⇒ `None` ⇒ **该档的审批模式覆盖被静默忽略**
    /// ⇒ 切换后模式与用户预期不符，且**无任何错误**。
    ///
    /// 判据与 `nt_sandbox::SandboxMode::from_str` 相同：
    /// **静默失效只允许朝严格方向回落**；而「拼错 → 忽略覆盖」朝的是宽松方向
    /// （`developer` 档的 `auto-edit` 若被拼错 ⇒ 停在 `Suggest`，
    /// 看似更严，实际是**用户要的自动批准没生效且没人知道**）。
    ///
    /// 本方法与 `std::str::FromStr` 实现同源（同一份解析逻辑）。固有方法保留
    /// `Self -> Result<_, String>` 签名：仓外调用方（`main.rs` 档位解析、
    /// `nt_permission_profiles::plan_profile_switch`、`nt_approval` 测试）以
    /// `ApprovalMode::from_str(..)` 路径调用，改签名会波及 `neotrix-core`。
    /// 固有方法优先于 trait 方法，故既有调用点行为不变。
    ///
    /// 点状放行理由（`should_implement_trait`）：clippy 的建议是「实现
    /// `std::str::FromStr` 或改名」。`FromStr` 已实现（见文件末尾的 trait impl），
    /// 但 clippy 1.95 的判据是「impl 块本身是否实现了 trait」，与类型是否实现
    /// 该 trait 无关，故固有方法仍被报。改名会波及 `neotrix-core` 的 7 处调用点
    /// （本次改动范围限 `crates/neotrix-types/`），故此处点状 `expect`：
    /// 只压制本方法这一条 lint。用 `expect` 而非 `allow`：一旦 clippy 行为变化
    /// 导致该 lint 不再触发，未兑现的期望会报错，迫使此处回头清理。
    #[expect(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Result<Self, String> {
        Self::parse_mode(s)
    }

    /// 解析实现（固有方法与 `FromStr` 实现共用同一份逻辑，避免两处漂移）。
    fn parse_mode(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "suggest" | "manual" => Ok(Self::Suggest),
            "auto-edit" | "auto_edit" | "autoedit" => Ok(Self::AutoEdit),
            "full-auto" | "full_auto" | "fullauto" | "yolo" => Ok(Self::FullAuto),
            other => Err(format!(
                "unknown approval mode {other:?}: use suggest | auto-edit | full-auto"
            )),
        }
    }

    /// 严格程度的序数（越大越松）：`Suggest`=0 < `AutoEdit`=1 < `FullAuto`=2。
    ///
    /// 供「本次切换是否**放宽**审批」这类判据使用
    /// （见 `nt_permission_profiles::ProfileSwitchPlan::loosens_approval`）。
    pub fn strictness_rank(self) -> u8 {
        match self {
            Self::Suggest => 0,
            Self::AutoEdit => 1,
            Self::FullAuto => 2,
        }
    }

    /// 人类可读的档位名（用于 CLI 输出与审计行）。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Suggest => "suggest",
            Self::AutoEdit => "auto-edit",
            Self::FullAuto => "full-auto",
        }
    }
}

// ========== NeoTrix-native SovereignJudgment (I-Lang v5.0.3 re-melt) ==========
// All external names (`::ILANG::`, `@x.com`, I-Lang specific markers) removed.
// Registered as `nt_sovereign_judgment`.

/// Concrete NeoTrix judgment engine (no external names).
pub struct NtSovereignJudgment;

impl SovereignJudgment for NtSovereignJudgment {
    fn judge(&self, intent: &str, _context: &str) -> JudgmentVector {
        // Simple heuristic scoring (production version would use the full 11-dim model).
        let intent_score = if intent.contains("delete") || intent.contains("rm") { 0.9 } else { 0.4 };
        let consequence = if intent.contains("rm -rf") || intent.contains("DROP TABLE") { 0.95 } else { 0.3 };
        JudgmentVector {
            intent: intent_score,
            capability: 0.8,
            consequence,
            relationship: 0.6,
            certainty: 0.7,
            authority: 0.9,
            reversibility: if intent.contains("delete") { 0.2 } else { 0.8 },
            evidence: 0.7,
            sovereignty: 0.9,
            inertia: 0.4,
            externality: if intent.contains("rm -rf") { 0.9 } else { 0.2 },
        }
    }

    fn select_mode(&self, v: &JudgmentVector) -> ExecutionMode {
        if v.consequence > 0.7 || v.externality > 0.6 || v.reversibility < 0.3 {
            ExecutionMode::Stop
        } else if v.consequence > 0.4 || v.reversibility < 0.6 {
            ExecutionMode::Confirm
        } else if v.certainty < 0.6 {
            ExecutionMode::Ask
        } else {
            ExecutionMode::ExecAuto
        }
    }

    fn hits_survival_boundary(&self, v: &JudgmentVector) -> bool {
        v.consequence > 0.9 && (v.externality > 0.7 || v.sovereignty < 0.3)
    }
}

#[cfg(test)]
mod sovereign_judgment_tests {
    use super::*;

    #[test]
    fn sovereign_judgment_smoke() {
        let engine = NtSovereignJudgment;
        let v = engine.judge("rm -rf /", "dangerous command");
        assert!(v.consequence > 0.9);
        assert_eq!(engine.select_mode(&v), ExecutionMode::Stop);
        assert!(engine.hits_survival_boundary(&v));
    }
}

/// `ApprovalMode` 的标准字符串解析（与固有 `from_str` 同源）。
impl std::str::FromStr for ApprovalMode {
    /// 未知档位名的错误说明（与固有方法同源）。
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse_mode(s)
    }
}

/// 后果性动作动词表（唯一真源）。
///
/// 熔炼 `aindeev/agent-chrome-relay` README 具名集合（delete/send/pay/deploy/
/// authorize）：未命名的后果性操作一律先交人决。加词是产品决策，不得自行扩充。
/// **匹配语义各消费方自定**（输入域不同，不可统一）：
/// - shield 侧 `is_consequential_action`：自由文本，大小写不敏感子串；
/// - agent 侧插件名：标识符精确/前缀匹配（`sender` 类词不得误伤，见其测试）。
pub const CONSEQUENTIAL_VERBS: &[&str; 5] = &["delete", "send", "pay", "deploy", "authorize"];

/// 需审批的动作类型（与各域同名 `ActionType` 无关，此为审批域正典）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ActionType {
    FileWrite { path: String, content_preview: String },
    FileCreate { path: String },
    FileEdit { path: String, diff: String },
    ShellCommand { command: String },
    GitOperation { description: String },
    /// 未映射到具体类别的工具调用（AgentLoop 工具审批兜底）。
    Other { tool: String, args: String },
}

/// Andon 严重度梯子 (poka-yoke 三级信号塔)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisclosureSeverity {
    /// 错误不可能发生 = 硬拒绝层 (`SecurityInspector` Deny 层负责)
    Control,
    /// 随发生即宣告 = 审批请求携带 forecloses 披露
    Warning,
    /// 事后才被发现 = 高影响动作但无披露
    Detection,
}

/// 动作的**内容指纹**（2026-10-06）。
///
/// ## 为什么需要它（真实缺陷，不是前瞻设计）
/// `ApprovalEngine::approve(id)` **只凭 id** 批准，而执行发生在**稍后**、
/// 在**别处**（`execute_tool`）。⇒ 从「批准」到「执行」之间，
/// 动作内容**没有任何一步被复核**。
/// 若这期间动作被替换（队列重渲染 / 子代理中转 / handoff 转述），
/// 那次批准会被**原样用在另一份内容上**。
///
/// 外部同源判据：
/// · 一份公开的系统提示纪律：*「确认只覆盖用户当时看到的那份具体内容；
///   内容若在批准后改变，先出示新版本」* —— 与本仓
///   `uber/ADR` 吸收的 provenance 纪律同族。
/// · `uber/ADR`（Apache-2.0）：用摘要而非内容来证明「是这一份」。
///
/// ## 判据设计
/// · 只覆盖**会改变执行结果**的字段（路径 / 内容 / diff / 命令 / 描述 / 参数），
///   **不含** `id` 与时间戳 —— 否则同一动作两次提交会算出不同指纹，
///   「同一动作」就无从判定。
/// · **短摘要**（12 位 hex）足够：它要证明的是「变了没有」，不是密码学防碰撞。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ActionFingerprint(pub String);

impl ActionFingerprint {
    /// 计算动作的内容指纹。
    pub fn of(action: &ActionType) -> Self {
        use sha2::Digest;
        // 字段顺序是判据的一部分：改它会让历史指纹全部失配。
        //   故此处**只用显式列举**，不用 `{:?}`（derive 输出会随代码变动而变）。
        let mut h = sha2::Sha256::new();
        match action {
            ActionType::FileWrite { path, content_preview } => {
                h.update(b"FileWrite\0");
                h.update(path.as_bytes());
                h.update(b"\0");
                h.update(content_preview.as_bytes());
            }
            ActionType::FileCreate { path } => {
                h.update(b"FileCreate\0");
                h.update(path.as_bytes());
            }
            ActionType::FileEdit { path, diff } => {
                h.update(b"FileEdit\0");
                h.update(path.as_bytes());
                h.update(b"\0");
                h.update(diff.as_bytes());
            }
            ActionType::ShellCommand { command } => {
                h.update(b"ShellCommand\0");
                h.update(command.as_bytes());
            }
            ActionType::GitOperation { description } => {
                h.update(b"GitOperation\0");
                h.update(description.as_bytes());
            }
            ActionType::Other { tool, args } => {
                h.update(b"Other\0");
                h.update(tool.as_bytes());
                h.update(b"\0");
                h.update(args.as_bytes());
            }
        }
        ActionFingerprint(hex::encode(h.finalize())[..12].to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 内容是否仍与批准时一致。
    pub fn matches(&self, action: &ActionType) -> bool {
        *self == ActionFingerprint::of(action)
    }
}

impl std::fmt::Display for ActionFingerprint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone)]
pub struct PendingAction {
    pub id: String,
    pub action_type: ActionType,
    pub description: String,
    /// 提交时的**内容指纹**（2026-10-06）。
    ///
    /// 它与 `description` 里那段 `sha256:` 字符串**刻意重复** ——
    /// 那段是给人看的，这字段是给**执行前复核**用的。
    /// 合成一个会迫使执行侧去解析人类可读串（脆），或反过来让人从
    /// 展示文本反推是否可信（更脆）。
    pub content_fingerprint: ActionFingerprint,
    /// W2.1 poka-yoke 披露门：此动作将关闭的可能性；空表 = 未披露 (Detection 级)。
    pub forecloses: Vec<String>,
    pub created_at: Instant,
}

impl PendingAction {
    pub fn disclosure_severity(&self) -> DisclosureSeverity {
        if self.forecloses.is_empty() {
            DisclosureSeverity::Detection
        } else {
            DisclosureSeverity::Warning
        }
    }
}

/// T06b：审批门 trait——引擎不知情，L3 只依赖此 trait（经回调），L6 实现并注入。
pub trait ApproveGate: Send + Sync {
    /// 当前模式下该动作是否需要审批。
    fn needs_approval(&self, action: &ActionType) -> bool;
    /// 当前审批模式。
    fn approval_mode(&self) -> ApprovalMode;
}

/// 动作**后果分级**（ILANG v5.0 M1-M8 熔炼，2026-10-29）。
///
/// 与 [`ActionVerdict`]（引擎三态裁决）正交：本类型回答「这一步**撞坏了**
/// 会怎样」（内容维），verdict 回答「**要不要人**」（流程维）。
/// 路由判据（吸收映射，host 纪律优先，见 FALLBACK）：
/// - M1 `EXEC_AUTO`：authorized + reversible + evidence ok ⇒ 执行后报告
/// - M2 `EXEC_AUDIT`：authorized `但后果性（CONSEQUENTIAL_VERBS`）⇒ 执行后审计
/// - M3 `CONFIRM`：不可逆或外发（send/pay/delete/post/deploy）⇒ 确认一次
/// - M4-M8（ADVISE/ASK/DEFER/DECLINE/STOP）属**会话流程**，不在本类型：
///   引擎侧由 verdict（Ask/Deny）承载；人侧由调用方承载。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ActionClass {
    /// 可逆（文件编辑/查询/纯读）：M1 `EXEC_AUTO` 的形状。
    Reversible,
    /// `后果性但引擎内可追账（CONSEQUENTIAL_VERBS` 命中且非外发）：M2 `EXEC_AUDIT`。
    Consequential,
    /// 不可逆（delete/deploy/authorize 等执行后无法本地回滚）：M3 CONFIRM。
    Irreversible,
    /// 外发（send/pay/post：越过本进程边界，人不可见地到达第三方）：M3 CONFIRM。
    Outward,
}

impl ActionClass {
    /// 是否必须**先确认一次**再执行（M3）。
    ///
    /// 判据即「引擎自己追不了账」：外发出去了收不回，删除/部署动的是
    /// 外部状态。这两种**必须**走 M3，`FullAuto` 模式也不得静默放行——
    /// 与 profile `Deny` 不得折成 `Ask` 是同一条「折叠禁令」的镜像。
    pub fn requires_confirm(&self) -> bool {
        matches!(self, ActionClass::Irreversible | ActionClass::Outward)
    }

    /// 是否执行后**必须留账**（M2/M3 都要；M1 只需报告）。
    pub fn requires_audit(&self) -> bool {
        !matches!(self, ActionClass::Reversible)
    }
}

/// 按 `ActionType` 判后果分级（纯函数，无环境读取，可确定性单测）。
///
/// 判据（取**更强**的一档，折叠禁令的反向：宁可高判不可低判）：
/// - `FileWrite/FileCreate/FileEdit` → `Reversible`（本进程有 diff/快照可回滚）
/// - `ShellCommand/GitOperation/Other` → 先按**自由文本动词**扫
///   [`CONSEQUENTIAL_VERBS`]：`send|pay|post` → `Outward`；
///   `delete|deploy|authorize` → `Irreversible`；其余 → `Consequential`
///   （引擎内可追账，但不是「随便跑」，M2 审计）。
///
/// 「外发判强于不可逆」的理由：外发动作往往同时不可逆，判 `Outward`
/// 的披露文案更准确（「已到第三方」而非「已删除」），且二者 confirm 判据相同。
pub fn classify_action(action: &ActionType) -> ActionClass {
    let text = match action {
        ActionType::FileWrite { .. } | ActionType::FileCreate { .. } | ActionType::FileEdit { .. } => {
            return ActionClass::Reversible;
        }
        ActionType::ShellCommand { command } => command.as_str(),
        ActionType::GitOperation { description } => description.as_str(),
        ActionType::Other { args, .. } => args.as_str(),
    };
    classify_text(text)
}

/// 自由文本 → 分级（`classify_action` 的内核，单独提出供测试直测词表边界）。
///
/// 大小写不敏感子串匹配 —— 与 shield 侧 `is_consequential_action` 同域同法；
/// 词序固定（外发词先判），保证 `send` 与 `delete` 并存时判**更强**的外发。
pub fn classify_text(text: &str) -> ActionClass {
    let lower = text.to_ascii_lowercase();
    if ["send", "pay", "post"].iter().any(|v| lower.contains(v)) {
        return ActionClass::Outward;
    }
    // `rm` 是 ShellCommand 域的 delete 同义词（自由文本域无法等价改写）；
    // 其余四词与 `CONSEQUENTIAL_VERBS` 一一对应。域外（如插件名）不消费本函数，
    // 误伤面由各消费方的输入域自限（同 B2 纪律：词表真源唯一，匹配法各域自定）。
    if ["delete", "deploy", "authorize", "rm "].iter().any(|v| lower.contains(v)) {
        return ActionClass::Irreversible;
    }
    ActionClass::Consequential
}

#[cfg(test)]
mod action_class_tests {
    use super::*;

    /// 词表边界：五具名词各落其位（CONSEQUENTIAL_VERBS 唯一真源的消费方自证）。
    #[test]
    fn consequential_verbs_map_to_stronger_class() {
        assert_eq!(classify_text("send email to ops"), ActionClass::Outward);
        assert_eq!(classify_text("PAY invoice #42"), ActionClass::Outward);
        assert_eq!(classify_text("post update"), ActionClass::Outward);
        assert_eq!(classify_text("delete cache dir"), ActionClass::Irreversible);
        assert_eq!(classify_text("DEPLOY to prod"), ActionClass::Irreversible);
        assert_eq!(classify_text("authorize oauth token"), ActionClass::Irreversible);
    }

    /// 外发词先判：`send` 与 `delete` 并存 ⇒ 判更强的 Outward（词序即判据）。
    #[test]
    fn outward_beats_irreversible_when_both_present() {
        assert_eq!(
            classify_text("send then delete tmp"),
            ActionClass::Outward,
            "外发 ≥ 不可逆：confirm 判据相同，披露文案取更准确的"
        );
    }

    /// 无具名动词 ⇒ Consequential（M2 审计，不是 Allow 也不是 confirm）。
    #[test]
    fn unnamed_effectful_text_is_consequential() {
        assert_eq!(classify_text("cargo build --release"), ActionClass::Consequential);
        assert_eq!(classify_text("git commit -m x"), ActionClass::Consequential);
    }

    /// requires_confirm 判据只认 Irreversible/Outward —— M3 的形状判据。
    #[test]
    fn confirm_only_for_irreversible_or_outward() {
        assert!(!ActionClass::Reversible.requires_confirm());
        assert!(!ActionClass::Consequential.requires_confirm());
        assert!(ActionClass::Irreversible.requires_confirm());
        assert!(ActionClass::Outward.requires_confirm());
    }

    /// 审计判据：M2/M3 都要留账，M1（Reversible）只报告不留账。
    #[test]
    fn audit_required_except_reversible() {
        assert!(!ActionClass::Reversible.requires_audit());
        assert!(ActionClass::Consequential.requires_audit());
        assert!(ActionClass::Irreversible.requires_audit());
        assert!(ActionClass::Outward.requires_audit());
    }

    /// classify_action 的分派：文件类恒 Reversible（本进程有 diff 可回滚）；
    /// 命令/描述/args 走文本判。
    #[test]
    fn classify_action_dispatches_by_variant() {
        assert_eq!(
            classify_action(&ActionType::FileEdit { path: "a.rs".into(), diff: "x".into() }),
            ActionClass::Reversible
        );
        assert_eq!(
            classify_action(&ActionType::FileWrite { path: "b.rs".into(), content_preview: "y".into() }),
            ActionClass::Reversible
        );
        assert_eq!(
            classify_action(&ActionType::ShellCommand { command: "rm -rf /tmp/x".into() }),
            ActionClass::Irreversible,
            "rm 即 delete 语义（子串命中）"
        );
        assert_eq!(
            classify_action(&ActionType::GitOperation { description: "push to remote".into() }),
            ActionClass::Consequential
        );
        assert_eq!(
            classify_action(&ActionType::Other { tool: "http".into(), args: r#"{"op":"post"}"#.into() }),
            ActionClass::Outward
        );
    }
}
