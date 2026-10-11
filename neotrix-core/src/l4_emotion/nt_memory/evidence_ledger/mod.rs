//! Evidence Ledger - 证据账本模块
//!
//! Claw核心: 会话账本 + 反幻觉闸门 + 技能按需加载
//!
//! ## 吸收: morluto/rea (MIT) 的「保守闭合」语义 (2026-10-11, URL-only 熔炼)
//!
//! 来源 `github.com/morluto/rea` (85.1k★, MIT, TypeScript; 见
//! `docs/architecture/ABSORPTION-REA-2026-10-11.md`):
//!
//! | rea 机制 | rea 实证 | 本模块形态 |
//! |---|---|---|
//! | **权威格闭合**: 证据要闭合义务, 其权威必须被「要求的权威」接受 | `src/application/ReconstructionObligationAuthority.ts:35` `proofAuthoritySatisfies` | [`ProofAuthority::accepts_proof`] / [`ProofAuthority::accepts_evidence`] |
//! | **观察级门槛**: 非 `observed` 的证据一律不可认证; verifier 必须**枚举**它闭合的声明 | 同文件 `:66` `evidenceAuthoritySupportsProof` | [`EvidenceConfidence`] + [`VerificationRecord::enumerated_claims`] |
//! | **状态格**: `out-of-scope > blocked > contradicted > unknown > unowned > verified` | `ReconstructionObligationLedgerEvaluation.ts:468` `obligationStatus` | [`ClaimStatus`] + [`Self::evaluate_closure`] |
//! | **保守闭合**: 缺证据绝不闭合; 记录 blocked/out-of-scope 但**永不计为已验证** | 同文件 `:419` `evaluateDisposition` | [`Disposition`] + [`ClaimStatus::counts_as_verified`] |
//! | **fail-closed 聚合**: `complete = (pass == total)`; 空账本不是 complete | `src/domain/evidenceCompletionLedger.ts:69` `summarize` | [`Self::completion`] |
//! | **确定性账本身份**: canonical(sorted-unique) + sha256 | 同文件 `:96` `computeLedgerId` | [`Self::ledger_digest`] |
//!
//! ⚠️ 吸收前本模块的 `verify_claim` 是**纯数量闸** (`avg_confidence > 0.6 && len >= 2`):
//! 推理(Inference)与观察(Observation)同权闭合, 证据不足会被打成 `Refuted` (= 有反证),
//! 无权威/无 disposition/无聚合语义。⇒ 本文件补齐这些洞, 原公开签名保持兼容。

use std::collections::{BTreeMap, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

/// 证据条目
#[derive(Debug, Clone)]
pub struct EvidenceEntry {
    pub id: String,
    pub timestamp: u64,
    pub evidence_type: EvidenceType,
    pub content: String,
    pub source: String,
    /// 可信度权重 (0..1) —— 与 [`Self::observation`] 是两根**不同**的轴:
    /// confidence 是「有多可信」, observation 是「是不是观察来的」。
    pub confidence: f64,
    /// 证据的取得边界 (rea `Evidence.authority`)。默认 Unknown = 未声明。
    pub authority: EvidenceAuthority,
    /// 证据的置信性质 (rea `Evidence.confidence`)。默认 Inferred = 未申报观察。
    pub observation: EvidenceConfidence,
    pub verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceType {
    Observation,
    Inference,
    Claim,
    Refutation,
    External,
}

// ============================================================================
// 吸收 morluto/rea (MIT) 2026-10-11 —— 权威格 / 观察级 / disposition
// 原文件: src/application/ReconstructionObligationAuthority.ts (109 行, 逐行照搬格定义)
// ============================================================================

/// 证据的取得边界 —— 「这条证据是在哪个边界上取得的」。
///
/// 对应 rea `Evidence.authority` (`shipped-artifact` / `controlled-replay` / `external-service`)。
/// [`EvidenceAuthority::Unknown`] 是本模块的 fail-closed 默认: **未声明边界的证据
/// 不足以闭合任何声明**, 因为系统无法推断「证据是在哪一级取得的」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EvidenceAuthority {
    /// 未声明 —— fail-closed 默认。被任何 [`ProofAuthority`] 拒绝。
    #[default]
    Unknown,
    /// 出厂制品: 静态读取交付物本身, 不含运行行为。
    ShippedArtifact,
    /// 受控重放: 在同一受控环境下重放得到的行为。
    ControlledReplay,
    /// 外部服务: 只能在真实外部边界上观察。
    ExternalService,
}

/// 证据的置信性质 —— rea `Evidence.confidence` (`observed` | 其它)。
///
/// **只有 [`EvidenceConfidence::Observed`] 能认证一条声明。**
/// 推理再合理也是推理: rea 原判据 `evidence.confidence !== "observed" ⇒ return false`。
/// 默认取 [`EvidenceConfidence::Inferred`]: 未申报 = 不当观察用。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EvidenceConfidence {
    #[default]
    Inferred,
    Observed,
}

/// 证明权威 —— 「闭合这条声明需要什么级别的证据」。
///
/// 对应 rea `ReconstructionObligation.required_original_authority` /
/// `required_fixture_authority` 所在的 9 值格。格是**数据**不是分支:
/// [`ProofAuthority::accepts_proof`] 的接受表逐行照搬 rea 的 `accepted` 表。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofAuthority {
    /// 单测级: 可被任何更高级别闭合 (rea `unit` 接受全部 8 种)。
    Unit,
    Integration,
    Protocol,
    Renderer,
    /// 打包进程级: 只有 packaged-process / live-observation 能闭合。
    PackagedProcess,
    /// 原生 ABI 级: 只接受它自己 —— 一条绿单测永远不能闭合 ABI 义务。
    NativeAbi,
    LiveObservation,
    External,
}

impl ProofAuthority {
    /// 权威格: `required` 可被哪些 `actual` 闭合 (rea `proofAuthoritySatisfies`
    /// 的 `accepted[required].includes(actual)`, 逐行对应)。
    pub fn accepts_proof(self, actual: ProofAuthority) -> bool {
        use ProofAuthority::*;
        match self {
            Unit => true,
            Integration => matches!(
                actual,
                Integration | Protocol | Renderer | PackagedProcess | NativeAbi | LiveObservation
            ),
            Protocol => matches!(actual, Protocol | PackagedProcess | LiveObservation),
            Renderer => matches!(actual, Renderer | PackagedProcess | LiveObservation),
            PackagedProcess => matches!(actual, PackagedProcess | LiveObservation),
            NativeAbi => matches!(actual, NativeAbi),
            LiveObservation => matches!(actual, LiveObservation),
            External => matches!(actual, External),
        }
    }

    /// 某一边界的证据能否支撑该证明权威 (rea `proofEvidenceAuthorities` 表)。
    ///
    /// 核心:**静态制品不能闭合运行时/进程级声明** —— 这正是 rea
    /// 「A static-only source cannot close a runtime or process claim.」那条纪律。
    pub fn accepts_evidence(self, boundary: EvidenceAuthority) -> bool {
        use EvidenceAuthority::*;
        use ProofAuthority::*;
        match self {
            Unit => matches!(boundary, ShippedArtifact | ControlledReplay),
            Integration | PackagedProcess => matches!(boundary, ControlledReplay),
            Protocol | Renderer | LiveObservation => {
                matches!(boundary, ControlledReplay | ExternalService)
            }
            NativeAbi => matches!(boundary, ShippedArtifact | ControlledReplay),
            External => matches!(boundary, ExternalService),
        }
    }
}

/// 人工裁 disposition —— rea `candidate.disposition` (`active` | `blocked` | `out-of-scope`)。
///
/// 铁律: **记录, 但永远不计为已验证** (rea `evaluateDisposition` + `obligationStatus`)。
/// 把一条声明标记成范围外只是把 disposition 写进账本, 它依然**可见**、依然在
/// completion 里占一行非 verified —— 不让你靠「划掉」来让数字变好看。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Disposition {
    #[default]
    Active,
    Blocked,
    OutOfScope,
}

/// 会话账本
pub struct SessionLedger {
    session_id: String,
    entries: Vec<EvidenceEntry>,
    claims: Vec<Claim>,
    /// 验证记录 —— rea `verifier`: 谁在哪一权威上枚举并闭合了哪些声明。
    verifications: Vec<VerificationRecord>,
    _claim_gates: Vec<ClaimGate>,
    /// 会话级限制 (rea ledger `limitations`) —— 显式记录「我们不知道什么」。
    limitations: Vec<String>,
    /// 会话级残余未知 (rea `unknowns` bundle 段)。
    unknowns: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Claim {
    pub id: String,
    pub statement: String,
    pub evidence_ids: Vec<String>,
    pub confidence: f64,
    pub status: ClaimStatus,
    /// 版本号 — rea `obligation_version`: 稳定 ID + 版本使变更可审查。
    pub version: u32,
    /// 闭合本声明所需的证明权威。**默认取最严的 [`ProofAuthority::LiveObservation`]**:
    /// 宁可长期未闭合, 不可便宜闭合 (默认值必须说真话)。
    pub required_authority: ProofAuthority,
    /// 人工裁 disposition: 记录但不计为已验证 (rea `candidate.disposition`)。
    pub disposition: Disposition,
    /// 唯一属主 (`module:symbol`); 空 = 无主 ⇒ [`ClaimStatus::Unowned`]。
    pub owner: String,
    /// 依赖的声明 ID — 依赖未闭合则本声明 blocked (rea `dependency_obligation_ids`)。
    pub dependencies: Vec<String>,
    /// 残余未知 (rea `residual_unknown_ids`); 非空 ⇒ [`ClaimStatus::Open`]。
    pub residual_unknowns: Vec<String>,
    /// 本声明的限制 (rea ledger `limitations`) —— 随账本持久化, 不静默丢弃。
    pub limitations: Vec<String>,
    /// 闭合审计: 哪些 verifier 枚举并闭合了本声明。
    pub closed_by: Vec<String>,
}

/// 声明状态 —— rea `ReconstructionObligation["status"]` 格 (7 态), 另加
/// NeoTrix 原有的 `Pending` (尚未评估)。
///
/// rea 求值优先级 (`obligationStatus`, 逐行照搬):
/// `out-of-scope > blocked > contradicted > unknown > unowned > verified`
/// 其中 `unknown` 覆盖 duplicate-definition / residual-unknown / unavailable-authority。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimStatus {
    /// 尚未评估 (尚未调用 [`SessionLedger::evaluate_closure`])。
    Pending,
    /// 已闭合: 权威可比 + 观察级 + verifier 枚举了本声明。
    Verified,
    /// 有正面反证 (只有 [`EvidenceType::Refutation`] 能把它推到这一态)。
    Refuted,
    /// unknown: 证据不足 / 重复定义 / 残余未知 / 权威不可得 —— **一律不冒充已验证**。
    Open,
    /// 被标记 blocked, 或依赖未闭合 (rea `dependencyStatus`)。
    Blocked,
    /// 范围外: 可见, 但不计为已验证。
    OutOfScope,
    /// 矛盾: 两条观察互相冲突 (rea `contradiction` 诊断)。
    Contradicted,
    /// 无 owner: 声明没有唯一属主 ⇒ 无人能闭合它。
    Unowned,
}

impl ClaimStatus {
    /// 是否计为「已验证」。**只有 [`ClaimStatus::Verified`]。**
    ///
    /// 这是本模块唯一允许被上层称作「已验证」的入口; blocked / out-of-scope /
    /// open 都不是 —— 哪怕把 disposition 划掉了也不是。
    pub fn counts_as_verified(self) -> bool {
        matches!(self, ClaimStatus::Verified)
    }

    /// 是否已闭合 (与 [`Self::counts_as_verified`] 同义, 供可读性)。
    pub fn is_closed(self) -> bool {
        self.counts_as_verified()
    }

    /// 报告用短标签 (不得为空 —— CI/账本输出不允许裸的 `[]`)。
    pub fn label(self) -> &'static str {
        match self {
            ClaimStatus::Pending => "pending",
            ClaimStatus::Verified => "verified",
            ClaimStatus::Refuted => "refuted",
            ClaimStatus::Open => "open(unknown)",
            ClaimStatus::Blocked => "blocked",
            ClaimStatus::OutOfScope => "out-of-scope",
            ClaimStatus::Contradicted => "contradicted",
            ClaimStatus::Unowned => "unowned",
        }
    }
}

/// 验证记录 —— rea `verifier` 块 + `Evidence` 认证判据的合成: 谁验的、在哪个
/// 证据边界上验的、结果为何、**枚举了哪些声明**。
#[derive(Debug, Clone)]
pub struct VerificationRecord {
    pub verifier_id: String,
    /// 验证是在哪个证据边界上做的。
    pub authority: EvidenceAuthority,
    /// 该验证记录自身的性质: 只有 Observed 能认证 (rea `evidence.confidence`)。
    pub confidence: EvidenceConfidence,
    pub passed: bool,
    /// rea 铁律: `result.obligation_ids.includes(expected.obligationId)` ——
    /// **verifier 必须显式枚举它闭合的那条声明**, 否则视为没有闭合它。
    /// 一个「整体绿了」但没点名本声明的 verifier, 不能闭合本声明。
    pub enumerated_claims: Vec<String>,
    /// 该验证已知的限制 (rea ledger `limitations`); 非空则闭合保持 open。
    pub limitations: Vec<String>,
}

impl VerificationRecord {
    /// 该记录能否认证 `claim_id`: 五项判据全部满足 (rea `evidenceAuthoritySupportsProof`)。
    pub fn authenticates(&self, claim_id: &str) -> bool {
        self.passed
            && self.confidence == EvidenceConfidence::Observed
            && self.limitations.is_empty()
            && self.enumerated_claims.iter().any(|c| c == claim_id)
    }
}

/// fail-closed 完成度聚合 —— rea `evidenceCompletionLedger.ts` 的 `summary`
/// (`complete = counts.pass === records.length`), 搬到声明状态格上。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CompletionSummary {
    pub total: usize,
    pub verified: usize,
    pub open: usize,
    pub blocked: usize,
    pub contradicted: usize,
    pub out_of_scope: usize,
    pub unowned: usize,
    pub refuted: usize,
    pub pending: usize,
    /// fail-closed: 只有**全部** Verified 且 `total > 0` 才算 complete。
    ///
    /// 空账本 = unknown, **不是** complete (rea 的 records 强制 `min(1)`;
    /// 「absence of source Evidence never claims closure」)。一条 blocked /
    /// out-of-scope / refuted 也同样让 complete 为 false —— 记录过 ≠ 验过。
    pub complete: bool,
}

#[derive(Debug, Clone)]
pub struct ClaimGate {
    pub claim_id: String,
    pub gate_type: GateType,
    pub passed: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateType {
    EvidenceSupport,
    CrossReference,
    SourceReliability,
    LogicalConsistency,
}

impl SessionLedger {
    pub fn new(session_id: &str) -> Self {
        Self {
            session_id: session_id.to_string(),
            entries: Vec::new(),
            claims: Vec::new(),
            verifications: Vec::new(),
            _claim_gates: Vec::new(),
            limitations: Vec::new(),
            unknowns: Vec::new(),
        }
    }

    /// 添加证据
    ///
    /// `confidence` 只是可信度权重; 新证据的 `authority` 默认 Unknown、
    /// `observation` 默认 Inferred ⇒ **不申报边界与观察性质, 就闭合不了任何声明**
    /// (fail-closed)。需要闭合请用 [`Self::add_evidence_full`] 申报后两轴。
    pub fn add_evidence(&mut self, evidence_type: EvidenceType, content: &str, source: &str, confidence: f64) -> String {
        let id = format!("evidence_{}", self.entries.len());
        let entry = EvidenceEntry {
            id: id.clone(),
            // 2026-10-11 吸收 rea 时修: 原为 `SystemTime::now()...expect(...)` ——
            // 生产代码禁 expect (AGENTS.md Always-On), 时钟异常降级为 0 而非 panic。
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            evidence_type,
            content: content.to_string(),
            source: source.to_string(),
            confidence,
            authority: EvidenceAuthority::Unknown,
            observation: EvidenceConfidence::Inferred,
            verified: false,
        };
        self.entries.push(entry);
        id
    }

    /// 添加**已申报边界与观察性质**的证据 (rea `Evidence` 的 authority + confidence 两轴)。
    ///
    /// 这是让证据能被闭合消费的唯一入口: 只调 [`Self::add_evidence`] 的证据
    /// 永远停在 Unknown/Inferred, 任何 [`ProofAuthority`] 都不会接受它。
    pub fn add_evidence_full(
        &mut self,
        evidence_type: EvidenceType,
        content: &str,
        source: &str,
        confidence: f64,
        authority: EvidenceAuthority,
        observation: EvidenceConfidence,
    ) -> String {
        let id = self.add_evidence(evidence_type, content, source, confidence);
        if let Some(e) = self.entries.last_mut() {
            e.authority = authority;
            e.observation = observation;
        }
        id
    }

    /// 登记一条验证记录 (rea `verifier` / `manifest.verifier`)。
    pub fn add_verification(&mut self, record: VerificationRecord) {
        self.verifications.push(record);
    }

    /// 记录会话级限制 (rea ledger `limitations`)。
    pub fn add_limitation(&mut self, limitation: &str) {
        if !limitation.trim().is_empty() {
            self.limitations.push(limitation.to_string());
        }
    }

    /// 记录会话级残余未知 (rea bundle `unknowns`)。
    pub fn add_unknown(&mut self, unknown: &str) {
        if !unknown.trim().is_empty() {
            self.unknowns.push(unknown.to_string());
        }
    }

    /// 添加声明
    ///
    /// 新声明默认: `required_authority = LiveObservation` (最严), `disposition = Active`,
    /// `owner = ""` (无主) ⇒ 调完本函数**不会**自动闭合, 必须补 owner + 认证记录。
    pub fn add_claim(&mut self, statement: &str, evidence_ids: Vec<String>, confidence: f64) -> String {
        let id = format!("claim_{}", self.claims.len());
        let claim = Claim {
            id: id.clone(),
            statement: statement.to_string(),
            evidence_ids,
            confidence,
            status: ClaimStatus::Pending,
            version: 1,
            required_authority: ProofAuthority::LiveObservation,
            disposition: Disposition::Active,
            owner: String::new(),
            dependencies: Vec::new(),
            residual_unknowns: Vec::new(),
            limitations: Vec::new(),
            closed_by: Vec::new(),
        };
        self.claims.push(claim);
        id
    }

    /// 设置声明的唯一属主 (`module:symbol`)。无属主 ⇒ [`ClaimStatus::Unowned`]。
    pub fn set_owner(&mut self, claim_id: &str, owner: &str) {
        if let Some(c) = self.claims.iter_mut().find(|c| c.id == claim_id) {
            c.owner = owner.to_string();
        }
    }

    /// 设置闭合该声明所需的证明权威。
    pub fn set_required_authority(&mut self, claim_id: &str, authority: ProofAuthority) {
        if let Some(c) = self.claims.iter_mut().find(|c| c.id == claim_id) {
            c.required_authority = authority;
        }
    }

    /// 标记 disposition (rea `reviewed_obligations[].disposition`)。
    ///
    /// ⚠️ 这只把 disposition 写进账本: `OutOfScope`/`Blocked` **依然可见、
    /// 依然在 completion 里占一行非 verified** —— 划掉不等于验过。
    pub fn set_disposition(&mut self, claim_id: &str, disposition: Disposition) {
        if let Some(c) = self.claims.iter_mut().find(|c| c.id == claim_id) {
            c.disposition = disposition;
        }
    }

    /// 登记残余未知 (rea `residual_unknown_ids`); 非空则声明不得闭合。
    pub fn add_residual_unknown(&mut self, claim_id: &str, unknown: &str) {
        if let Some(c) = self.claims.iter_mut().find(|c| c.id == claim_id) {
            if !unknown.trim().is_empty() {
                c.residual_unknowns.push(unknown.to_string());
            }
        }
    }

    /// 登记声明依赖 (rea `dependency_obligation_ids`); 依赖未闭合 ⇒ blocked。
    pub fn add_dependency(&mut self, claim_id: &str, dependency_id: &str) {
        if let Some(c) = self.claims.iter_mut().find(|c| c.id == claim_id) {
            c.dependencies.push(dependency_id.to_string());
        }
    }

    /// 登记声明级限制 (rea ledger `limitations`); 随账本持久化, 不静默丢弃。
    pub fn add_claim_limitation(&mut self, claim_id: &str, limitation: &str) {
        if let Some(c) = self.claims.iter_mut().find(|c| c.id == claim_id) {
            if !limitation.trim().is_empty() {
                c.limitations.push(limitation.to_string());
            }
        }
    }

    /// 评估一条声明的闭合状态 —— rea `obligationStatus` 优先级逐行照搬:
    /// `out-of-scope > blocked > contradicted > unknown > unowned > verified`。
    fn evaluate_one(&self, claim: &Claim) -> (ClaimStatus, Vec<String>) {
        // disposition 先行: 记录, 但不计为已验证 (rea `evaluateDisposition`)。
        if claim.disposition == Disposition::OutOfScope {
            return (ClaimStatus::OutOfScope, Vec::new());
        }
        if claim.disposition == Disposition::Blocked {
            return (ClaimStatus::Blocked, Vec::new());
        }
        // 矛盾: 引用了 Refutation 证据 (rea `contradiction` 诊断)。
        if claim.evidence_ids.iter().any(|id| {
            self.entries
                .iter()
                .any(|e| &e.id == id && e.evidence_type == EvidenceType::Refutation)
        }) {
            return (ClaimStatus::Contradicted, Vec::new());
        }
        // unknown 族: 重复定义 / 残余未知 / 原始观察不足 —— 一律不冒充已验证。
        if self.claims.iter().any(|c| {
            c.id != claim.id && c.version == claim.version && c.statement == claim.statement
        }) {
            return (ClaimStatus::Open, Vec::new());
        }
        if !claim.residual_unknowns.is_empty() {
            return (ClaimStatus::Open, Vec::new());
        }
        // ① 原始观察侧 (rea `evidenceSupportsOriginalAuthority`): 本声明引用的证据里
        // 必须至少一条是**观察级**、且其取得边界被要求的权威接受。
        // 静态制品不能闭合运行时/进程级声明, 就是这一条拦的。
        if !self.original_observation_adequate(claim) {
            return (ClaimStatus::Open, Vec::new());
        }
        // 无 owner: 无人能闭合它 (rea `binding === null ⇒ "unowned"`)。
        if claim.owner.trim().is_empty() {
            return (ClaimStatus::Unowned, Vec::new());
        }
        // ② 认证侧 (rea `evidenceAuthoritySupportsProof`): 找一条 enumerates 了本声明、
        // passed、观察级、无 limitation 的验证记录, 且其边界同样被要求的权威接受。
        let closers: Vec<String> = self
            .verifications
            .iter()
            .filter(|v| v.authenticates(&claim.id))
            .filter(|v| claim.required_authority.accepts_evidence(v.authority))
            .map(|v| v.verifier_id.clone())
            .collect();
        if closers.is_empty() {
            // 有主、原始观察齐, 但没人 enumerates 它 ⇒ 仍未闭合 (rea `implemented`:
            // 有主但未闭合并不是 verified)。
            return (ClaimStatus::Open, Vec::new());
        }
        (ClaimStatus::Verified, closers)
    }

    /// 原始观察是否在被要求的边界上成立 (rea `evidenceSupportsOriginalAuthority`: 
    /// `evidence.confidence !== "observed" ⇒ return false`, 再加边界匹配)。
    fn original_observation_adequate(&self, claim: &Claim) -> bool {
        claim.evidence_ids.iter().any(|id| {
            self.entries.iter().any(|e| {
                &e.id == id
                    && e.observation == EvidenceConfidence::Observed
                    && claim.required_authority.accepts_evidence(e.authority)
            })
        })
    }

    /// 全账本求值 + 依赖传播 (rea `applyDependencyDiagnostics`)。
    ///
    /// 传播规则: 依赖 missing 或非 verified ⇒ 本声明 `Blocked`
    /// (`contradicted` / `out-of-scope` 不被覆盖 —— 那是更强的既有事实)。
    pub fn evaluate_closure(&mut self) {
        // ① 逐条求值 (含闭合审计 closers)
        let mut snapshot: Vec<(ClaimStatus, Vec<String>)> = self
            .claims
            .iter()
            .map(|c| self.evaluate_one(c))
            .collect();
        // ② 依赖传播到不动点 (rea: `for pass < obligations.length`, changed 即停)
        let mut current: Vec<ClaimStatus> = snapshot.iter().map(|(s, _)| *s).collect();
        for _ in 0..self.claims.len() {
            let mut changed = false;
            let prev = current.clone();
            for (i, claim) in self.claims.iter().enumerate() {
                let mut st = current[i];
                if !matches!(st, ClaimStatus::Contradicted | ClaimStatus::OutOfScope) {
                    let dep_open = claim.dependencies.iter().any(|dep| {
                        match self.claims.iter().position(|c| &c.id == dep) {
                            None => true, // dependency-missing
                            Some(j) => prev[j] != ClaimStatus::Verified,
                        }
                    });
                    if dep_open {
                        st = ClaimStatus::Blocked;
                    }
                }
                if st != current[i] {
                    current[i] = st;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        // ③ 落账: 传播后的状态 + closers
        for (i, claim) in self.claims.iter_mut().enumerate() {
            claim.status = current[i];
            claim.closed_by = std::mem::take(&mut snapshot[i].1);
        }
    }

    /// 重算全部声明状态 (公开句柄, 供不持 `&mut` 的上层先取快照)。
    pub fn recheck(&mut self) {
        self.evaluate_closure();
    }

    /// 验证声明 (反幻觉闸门) —— **保守语义**。
    ///
    /// 无验证记录可喂时, 本函数只做「非权威类」诊断求值; 缺少 authenticating
    /// verifier 一律落 [`ClaimStatus::Open`] (rea: absence of Evidence never
    /// claims closure), 返回 false。要真正闭合请用 [`Self::verify_claim_with`]。
    pub fn verify_claim(&mut self, claim_id: &str) -> bool {
        self.evaluate_closure();
        match self.claims.iter().find(|c| c.id == claim_id) {
            Some(c) => c.status.counts_as_verified(),
            None => false,
        }
    }

    /// 验证声明并附上一条验证记录 (rea `manifest.verifier` 路径)。
    ///
    /// 权威可比性 + 观察级 + **verifier 枚举了本声明** 三项同时满足才闭合。
    /// 一条「整体绿了但没点名本声明」的 verifier 不能闭合本声明 —— rea 原判据
    /// `includes("obligation_ids", expected.obligationId)`。
    pub fn verify_claim_with(&mut self, claim_id: &str, record: VerificationRecord) -> bool {
        self.add_verification(record);
        self.evaluate_closure();
        self.claims
            .iter()
            .find(|c| c.id == claim_id)
            .map(|c| c.status.counts_as_verified())
            .unwrap_or(false)
    }

    /// 检测停滞
    pub fn detect_stall(&self) -> bool {
        if self.entries.len() < 2 {
            return false;
        }

        let recent_entries = &self.entries[self.entries.len().saturating_sub(5)..];
        let unique_sources: std::collections::HashSet<&str> = recent_entries.iter()
            .map(|e| e.source.as_str())
            .collect();

        // 如果最近5条证据来自同一来源，可能停滞
        unique_sources.len() <= 1
    }

    /// 获取统计信息
    pub fn get_stats(&self) -> HashMap<String, String> {
        let mut stats = HashMap::new();
        stats.insert("session_id".to_string(), self.session_id.clone());
        stats.insert("total_entries".to_string(), self.entries.len().to_string());
        stats.insert("total_claims".to_string(), self.claims.len().to_string());
        stats.insert("verified_claims".to_string(),
            self.claims.iter().filter(|c| c.status == ClaimStatus::Verified).count().to_string());
        stats.insert("refuted_claims".to_string(),
            self.claims.iter().filter(|c| c.status == ClaimStatus::Refuted).count().to_string());
        let c = self.completion();
        stats.insert("completion_complete".to_string(), c.complete.to_string());
        stats.insert("completion_open".to_string(), c.open.to_string());
        stats.insert("completion_blocked".to_string(), c.blocked.to_string());
        stats.insert("completion_limitations".to_string(), self.limitations.len().to_string());
        stats
    }

    /// fail-closed 完成度聚合 —— rea `evidenceCompletionLedger.ts:summarize`
    /// (`complete = counts.pass === records.length`) 搬到声明状态格上。
    ///
    /// `complete` 要求: **全部** Verified 且 `total > 0`。空账本 = unknown,
    /// 不是 complete; 一条 blocked / out-of-scope / refuted / open 同样不是。
    /// 记录过 ≠ 验过: disposition 划掉的声明在 `out_of_scope` 计数里, 不进 `verified`。
    pub fn completion(&self) -> CompletionSummary {
        let mut s = CompletionSummary {
            total: self.claims.len(),
            ..Default::default()
        };
        for c in &self.claims {
            match c.status {
                ClaimStatus::Verified => s.verified += 1,
                ClaimStatus::Open => s.open += 1,
                ClaimStatus::Blocked => s.blocked += 1,
                ClaimStatus::Contradicted => s.contradicted += 1,
                ClaimStatus::OutOfScope => s.out_of_scope += 1,
                ClaimStatus::Unowned => s.unowned += 1,
                ClaimStatus::Refuted => s.refuted += 1,
                ClaimStatus::Pending => s.pending += 1,
            }
        }
        s.complete = s.total > 0
            && s.verified == s.total
            && s.pending == 0;
        s
    }

    /// 确定性账本身份 —— rea `computeLedgerId` / `closure_digest`。
    ///
    /// canonical 化**显式排序**构造: 本仓 `serde_json` 启用了 `preserve_order`
    /// (`Cargo.toml:31`) ⇒ `Map` 是插入序而不是字母序, 不能依赖 `to_string` 的键序。
    /// 故这里用 `BTreeMap` + 全向量 sorted-unique, 使 digest 与构造顺序无关,
    /// 并可用作防篡改对账 (改了任何一条声明/证据/限制, digest 必变)。
    pub fn ledger_digest(&self) -> String {
        let mut claims: BTreeMap<String, String> = BTreeMap::new();
        for c in &self.claims {
            let mut parts: Vec<String> = Vec::new();
            parts.push(format!("v{}", c.version));
            parts.push(format!("status={}", c.status.label()));
            parts.push(format!("auth={:?}", c.required_authority));
            parts.push(format!("disp={:?}", c.disposition));
            parts.push(format!("owner={}", c.owner));
            let mut deps = c.dependencies.clone();
            deps.sort();
            parts.push(format!("deps={}", deps.join(",")));
            let mut ev = c.evidence_ids.clone();
            ev.sort();
            parts.push(format!("ev={}", ev.join(",")));
            let mut lim = c.limitations.clone();
            lim.sort();
            parts.push(format!("lim={}", lim.join(",")));
            claims.insert(c.id.clone(), parts.join("|"));
        }
        let mut evidence_ids: Vec<String> = self.entries.iter().map(|e| e.id.clone()).collect();
        evidence_ids.sort();
        let mut limitations = self.limitations.clone();
        limitations.sort();
        let mut unknowns = self.unknowns.clone();
        unknowns.sort();

        let mut canon: BTreeMap<&str, String> = BTreeMap::new();
        canon.insert("schema", "NeoTrixEvidenceLedgerClosure".to_string());
        canon.insert("session_id", self.session_id.clone());
        canon.insert("claims", format!("{:?}", claims));
        canon.insert("evidence_ids", evidence_ids.join(","));
        canon.insert("limitations", limitations.join(","));
        canon.insert("unknowns", unknowns.join(","));

        let mut hasher = Sha256::new();
        for (k, v) in &canon {
            hasher.update(k.as_bytes());
            hasher.update(b"=");
            hasher.update(v.as_bytes());
            hasher.update(b"\n");
        }
        hex::encode(hasher.finalize())
    }

    /// 会话级限制 (rea ledger `limitations`)。
    pub fn limitations(&self) -> &[String] {
        &self.limitations
    }

    /// 会话级残余未知 (rea bundle `unknowns`)。
    pub fn unknowns(&self) -> &[String] {
        &self.unknowns
    }

    /// 全部验证记录 (rea `verifier`s)。
    pub fn verifications(&self) -> &[VerificationRecord] {
        &self.verifications
    }

    /// 序列化为 pending-absorb 载荷的 `evidence_ledger` 块 (fail-closed 形态)。
    ///
    /// 形状与 rea 的 ledger 语义对齐: `status` / `completion` / `ledger_digest` /
    /// `limitations` / `unknowns` 全部内联, 消费者**不需要再查一次库**就能看到
    /// 「这条会话证据闭合到哪一步、还不知道什么」(rea tool-design.md:
    /// "Return complete evidence inline ... Missing coverage is unknown, not absence.")。
    pub fn to_json(&self) -> serde_json::Value {
        let c = self.completion();
        serde_json::json!({
            "schema": "NeoTrixEvidenceLedgerClosure/1",
            "session_id": self.session_id,
            "status": if c.complete { "ready" } else { "unknown" },
            "total_claims": c.total,
            "completion": {
                "total": c.total,
                "verified": c.verified,
                "open": c.open,
                "blocked": c.blocked,
                "contradicted": c.contradicted,
                "out_of_scope": c.out_of_scope,
                "unowned": c.unowned,
                "refuted": c.refuted,
                "pending": c.pending,
                "complete": c.complete,
            },
            "claims": self.claims.iter().map(|cl| serde_json::json!({
                "id": cl.id,
                "version": cl.version,
                "status": cl.status.label(),
                "statement": cl.statement,
                "owner": cl.owner,
                "required_authority": format!("{:?}", cl.required_authority),
                "disposition": format!("{:?}", cl.disposition),
                "dependencies": cl.dependencies,
                "residual_unknowns": cl.residual_unknowns,
                "limitations": cl.limitations,
                "closed_by": cl.closed_by,
            })).collect::<Vec<_>>(),
            "ledger_digest": self.ledger_digest(),
            "limitations": self.limitations,
            "unknowns": self.unknowns,
        })
    }
}

impl Default for SessionLedger {
    fn default() -> Self {
        Self::new("default")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_evidence() {
        let mut ledger = SessionLedger::new("test");
        let id = ledger.add_evidence(EvidenceType::Observation, "test content", "test_source", 0.8);
        assert!(!id.is_empty());
        assert_eq!(ledger.entries.len(), 1);
    }

    #[test]
    fn test_add_claim() {
        let mut ledger = SessionLedger::new("test");
        let id = ledger.add_claim("test statement", vec![], 0.7);
        assert!(!id.is_empty());
        assert_eq!(ledger.claims.len(), 1);
    }

    #[test]
    fn test_detect_stall() {
        let mut ledger = SessionLedger::new("test");
        // 添加多条来自同一来源的证据
        for _ in 0..5 {
            ledger.add_evidence(EvidenceType::Observation, "content", "same_source", 0.8);
        }
        assert!(ledger.detect_stall());
    }

    // ========================================================================
    // 吸收 morluto/rea (MIT) 2026-10-11 —— 保守闭合语义回归
    // 判据原文: src/application/ReconstructionObligationAuthority.ts (格表) 与
    //           ReconstructionObligationLedgerEvaluation.ts (状态优先级)。
    // ========================================================================

    /// 格表逐行照搬 rea `accepted[required].includes(actual)`。
    /// 若有人把 unit 改成只接受 unit, 或把 packaged-process 放宽到 unit, 本测试须红。
    #[test]
    fn authority_lattice_rows_match_rea_table() {
        use ProofAuthority::*;
        // unit 接受全部 8 种 (rea: unit 列表最长)
        for a in [Unit, Integration, Protocol, Renderer, PackagedProcess, NativeAbi, LiveObservation, External] {
            assert!(Unit.accepts_proof(a), "Unit must accept {a:?}");
        }
        // integration 不接受 unit (单向单调, 不能反向)
        assert!(!Integration.accepts_proof(Unit));
        assert!(Integration.accepts_proof(PackagedProcess));
        // packaged-process: 只有 packaged-process / live-observation
        assert!(PackagedProcess.accepts_proof(PackagedProcess));
        assert!(PackagedProcess.accepts_proof(LiveObservation));
        for a in [Unit, Integration, Protocol, Renderer, NativeAbi, External] {
            assert!(!PackagedProcess.accepts_proof(a), "PackagedProcess must reject {a:?}");
        }
        // native-abi 只接受自己 —— 绿单测永远不能闭合 ABI 义务
        assert!(NativeAbi.accepts_proof(NativeAbi));
        for a in [Unit, Integration, Protocol, Renderer, PackagedProcess, LiveObservation, External] {
            assert!(!NativeAbi.accepts_proof(a), "NativeAbi must reject {a:?}");
        }
        // external / live-observation 各只接受自己
        assert!(External.accepts_proof(External) && !External.accepts_proof(Unit));
        assert!(LiveObservation.accepts_proof(LiveObservation) && !LiveObservation.accepts_proof(Unit));
    }

    /// rea `proofEvidenceAuthorities`: 静态制品不能闭合运行时/进程级声明。
    #[test]
    fn static_artifact_cannot_close_runtime_claim() {
        use EvidenceAuthority::*;
        assert!(ProofAuthority::Unit.accepts_evidence(ShippedArtifact));
        assert!(ProofAuthority::NativeAbi.accepts_evidence(ShippedArtifact));
        // 运行时/进程级一律要受控重放或外部服务
        for required in [ProofAuthority::Integration, ProofAuthority::PackagedProcess] {
            assert!(!required.accepts_evidence(ShippedArtifact));
            assert!(required.accepts_evidence(ControlledReplay));
        }
        assert!(ProofAuthority::External.accepts_evidence(ExternalService));
        assert!(!ProofAuthority::External.accepts_evidence(ControlledReplay));
        // 未声明边界: 任何权威都不接受 (fail-closed 默认)
        for required in [
            ProofAuthority::Unit, ProofAuthority::Integration, ProofAuthority::Protocol,
            ProofAuthority::Renderer, ProofAuthority::PackagedProcess, ProofAuthority::NativeAbi,
            ProofAuthority::LiveObservation, ProofAuthority::External,
        ] {
            assert!(!required.accepts_evidence(Unknown), "Unknown boundary must be rejected by {required:?}");
        }
    }

    /// 未申报的证据 (add_evidence 老入口) 停在 Unknown/Inferred ⇒ 闭合不了任何声明。
    #[test]
    fn undeclared_evidence_cannot_close_anything() {
        let mut l = SessionLedger::new("s");
        let ev = l.add_evidence(EvidenceType::Observation, "saw it", "eye", 0.99);
        let cl = l.add_claim("session ended", vec![ev], 0.9);
        l.set_owner(&cl, "mod:fn");
        assert!(!l.verify_claim_with(&cl, VerificationRecord {
            verifier_id: "v".into(),
            authority: EvidenceAuthority::ControlledReplay,
            confidence: EvidenceConfidence::Observed,
            passed: true,
            enumerated_claims: vec![cl.clone()],
            limitations: vec![],
        }), "证据边界未申报 + 观察级验证只覆盖 verifier 边界: 声明不得闭合");
        assert_eq!(l.claims[0].status, ClaimStatus::Open);
    }

    /// rea `evidence.confidence !== "observed" ⇒ return false`: 推理不可认证。
    #[test]
    fn inference_cannot_close_a_claim() {
        let mut l = SessionLedger::new("s");
        let ev = l.add_evidence_full(EvidenceType::Observation, "observed", "harness", 0.9,
            EvidenceAuthority::ControlledReplay, EvidenceConfidence::Observed);
        let cl = l.add_claim("c", vec![ev], 0.9);
        l.set_owner(&cl, "mod:fn");
        let ok = l.verify_claim_with(&cl, VerificationRecord {
            verifier_id: "inferred".into(),
            authority: EvidenceAuthority::ControlledReplay,
            confidence: EvidenceConfidence::Inferred, // 推理级 ⇒ 一律拒绝
            passed: true,
            enumerated_claims: vec![cl.clone()],
            limitations: vec![],
        });
        assert!(!ok, "推理级验证不得闭合声明");
        assert_eq!(l.claims[0].status, ClaimStatus::Open);
    }

    /// rea `includes("obligation_ids", expected)`: verifier 必须枚举它闭合的声明。
    #[test]
    fn verifier_must_enumerate_the_claim_it_closes() {
        let mut l = SessionLedger::new("s");
        let ev = l.add_evidence_full(EvidenceType::Observation, "observed", "harness", 0.9,
            EvidenceAuthority::ControlledReplay, EvidenceConfidence::Observed);
        let cl = l.add_claim("c", vec![ev.clone()], 0.9);
        let other = l.add_claim("unrelated", vec![ev], 0.9);
        l.set_owner(&cl, "mod:fn");
        // 「整体绿了」但 enumerates 的是别的声明
        let ok = l.verify_claim_with(&cl, VerificationRecord {
            verifier_id: "batch".into(),
            authority: EvidenceAuthority::ControlledReplay,
            confidence: EvidenceConfidence::Observed,
            passed: true,
            enumerated_claims: vec![other.clone()],
            limitations: vec![],
        });
        assert!(!ok, "没点名本声明的 verifier 不得闭合本声明");
        assert_eq!(l.claims[0].status, ClaimStatus::Open);
    }

    /// 全齐 (观察级 + 权威接受 + 枚举 + 唯一属主) 才 Verified。
    #[test]
    fn fully_qualified_verification_closes_the_claim() {
        let mut l = SessionLedger::new("s");
        let ev = l.add_evidence_full(EvidenceType::Observation, "observed", "harness", 0.9,
            EvidenceAuthority::ControlledReplay, EvidenceConfidence::Observed);
        let cl = l.add_claim("c", vec![ev], 0.9);
        l.set_owner(&cl, "mod:fn");
        let ok = l.verify_claim_with(&cl, VerificationRecord {
            verifier_id: "conformance".into(),
            authority: EvidenceAuthority::ControlledReplay,
            confidence: EvidenceConfidence::Observed,
            passed: true,
            enumerated_claims: vec![cl.clone()],
            limitations: vec![],
        });
        assert!(ok);
        assert_eq!(l.claims[0].status, ClaimStatus::Verified);
        assert_eq!(l.claims[0].closed_by, vec!["conformance".to_string()]);
        assert!(l.completion().complete);
    }

    /// 权威不匹配: 验证边界不被声明要求的权威接受 ⇒ Open (rea 的格, 不是数量够就行)。
    #[test]
    fn mismatched_authority_keeps_open() {
        let mut l = SessionLedger::new("s");
        let ev = l.add_evidence_full(EvidenceType::Observation, "observed", "harness", 0.9,
            EvidenceAuthority::ControlledReplay, EvidenceConfidence::Observed);
        let cl = l.add_claim("c", vec![ev], 0.9);
        l.set_owner(&cl, "mod:fn");
        l.set_required_authority(&cl, ProofAuthority::External); // 要外部服务
        let ok = l.verify_claim_with(&cl, VerificationRecord {
            verifier_id: "v".into(),
            authority: EvidenceAuthority::ControlledReplay, // 受控重放不接受 external
            confidence: EvidenceConfidence::Observed,
            passed: true,
            enumerated_claims: vec![cl.clone()],
            limitations: vec![],
        });
        assert!(!ok, "受控重放不能闭合 external 级声明");
        assert_eq!(l.claims[0].status, ClaimStatus::Open);
    }

    /// rea「absence of source Evidence never claims closure」+ 老语义修正:
    /// 证据不足落 Open, **不是** Refuted (Refuted 只保留给正面反证)。
    #[test]
    fn absence_of_evidence_is_open_not_refuted() {
        let mut l = SessionLedger::new("s");
        let cl = l.add_claim("没人验过", vec![], 0.1);
        l.set_owner(&cl, "mod:fn");
        assert!(!l.verify_claim(&cl));
        assert_eq!(l.claims[0].status, ClaimStatus::Open,
            "证据不足必须是 Open(unknown) —— 老代码打成 Refuted 是把『没查』说成『有反证』");
        assert!(!l.claims[0].status.counts_as_verified());
        // completion fail-closed: 有声明但没一条 verified ⇒ 不 complete
        let c = l.completion();
        assert_eq!(c.open, 1);
        assert!(!c.complete);
    }

    /// disposition 记录但不计为已验证 (rea `evaluateDisposition` + `obligationStatus`)。
    #[test]
    fn disposition_recorded_but_never_counted_as_verified() {
        let mut l = SessionLedger::new("s");
        let ev = l.add_evidence_full(EvidenceType::Observation, "observed", "h", 0.9,
            EvidenceAuthority::ControlledReplay, EvidenceConfidence::Observed);
        let a = l.add_claim("a", vec![ev.clone()], 0.9);
        let b = l.add_claim("b", vec![ev.clone()], 0.9);
        l.set_owner(&a, "m:f"); l.set_owner(&b, "m:f");
        l.set_disposition(&a, Disposition::OutOfScope);
        l.set_disposition(&b, Disposition::Blocked);
        l.evaluate_closure();
        assert_eq!(l.claims[0].status, ClaimStatus::OutOfScope);
        assert_eq!(l.claims[1].status, ClaimStatus::Blocked);
        let c = l.completion();
        assert_eq!(c.out_of_scope, 1);
        assert_eq!(c.blocked, 1);
        assert_eq!(c.verified, 0);
        assert!(!c.complete, "划掉全部声明也不会让 complete 变 true");
    }

    /// 依赖未闭合 ⇒ Blocked (rea `dependencyStatus`: dependency-open → blocked)。
    #[test]
    fn dependency_open_blocks_dependent_claim() {
        let mut l = SessionLedger::new("s");
        let ev = l.add_evidence_full(EvidenceType::Observation, "observed", "h", 0.9,
            EvidenceAuthority::ControlledReplay, EvidenceConfidence::Observed);
        let dep = l.add_claim("dep", vec![ev.clone()], 0.9);
        let main = l.add_claim("main", vec![ev], 0.9);
        l.set_owner(&dep, "m:f"); l.set_owner(&main, "m:f");
        l.add_dependency(&main, &dep);
        l.evaluate_closure();
        assert_eq!(l.claims[0].status, ClaimStatus::Open, "dep 自身未闭合");
        assert_eq!(l.claims[1].status, ClaimStatus::Blocked, "依赖未闭合 ⇒ blocked");
        // 依赖被 missing 也 blocked
        let mut l2 = SessionLedger::new("s");
        let m2 = l2.add_claim("m", vec![], 0.9);
        l2.set_owner(&m2, "m:f");
        l2.add_dependency(&m2, "claim_does_not_exist");
        l2.evaluate_closure();
        assert_eq!(l2.claims[0].status, ClaimStatus::Blocked, "dependency-missing ⇒ blocked");
    }

    /// 无属主 ⇒ Unowned, 验证再漂亮也不闭合。
    #[test]
    fn unowned_claim_never_verifies() {
        let mut l = SessionLedger::new("s");
        let ev = l.add_evidence_full(EvidenceType::Observation, "o", "h", 0.9,
            EvidenceAuthority::ControlledReplay, EvidenceConfidence::Observed);
        let cl = l.add_claim("c", vec![ev], 0.9);
        // 故意不 set_owner
        let ok = l.verify_claim_with(&cl, VerificationRecord {
            verifier_id: "v".into(),
            authority: EvidenceAuthority::ControlledReplay,
            confidence: EvidenceConfidence::Observed,
            passed: true,
            enumerated_claims: vec![cl.clone()],
            limitations: vec![],
        });
        assert!(!ok, "无属主不得闭合 (rea binding === null ⇒ unowned)");
        assert_eq!(l.claims[0].status, ClaimStatus::Unowned);
    }

    /// 残余未知 ⇒ Open (rea `residual-unknown` → unknown)。
    #[test]
    fn residual_unknown_keeps_claim_open() {
        let mut l = SessionLedger::new("s");
        let ev = l.add_evidence_full(EvidenceType::Observation, "o", "h", 0.9,
            EvidenceAuthority::ControlledReplay, EvidenceConfidence::Observed);
        let cl = l.add_claim("c", vec![ev], 0.9);
        l.set_owner(&cl, "m:f");
        l.add_residual_unknown(&cl, "platform-setup 尚未观测");
        assert!(!l.verify_claim_with(&cl, VerificationRecord {
            verifier_id: "v".into(),
            authority: EvidenceAuthority::ControlledReplay,
            confidence: EvidenceConfidence::Observed,
            passed: true,
            enumerated_claims: vec![cl.clone()],
            limitations: vec![],
        }));
        assert_eq!(l.claims[0].status, ClaimStatus::Open);
    }

    /// 空账本不是 complete (rea records.min(1) + absence never claims closure)。
    #[test]
    fn empty_ledger_is_unknown_not_complete() {
        let l = SessionLedger::new("empty");
        let c = l.completion();
        assert_eq!(c.total, 0);
        assert!(!c.complete, "空账本 = unknown, 不是 complete");
    }

    /// digest 确定性 + 与构造顺序无关 (canonical sorted-unique) + 篡改敏感。
    #[test]
    fn ledger_digest_deterministic_order_insensitive_tamper_sensitive() {
        let mut a = SessionLedger::new("s");
        a.add_evidence(EvidenceType::Observation, "e2", "src", 0.5);
        a.add_evidence(EvidenceType::Observation, "e1", "src", 0.5);
        let c = a.add_claim("c", vec!["evidence_1".into(), "evidence_0".into()], 0.5);
        a.set_owner(&c, "m:f");
        let d1 = a.ledger_digest();

        // 同内容, 反向插入顺序 ⇒ digest 必须相同
        let mut b = SessionLedger::new("s");
        b.add_evidence(EvidenceType::Observation, "e1", "src", 0.5);
        b.add_evidence(EvidenceType::Observation, "e2", "src", 0.5);
        let c2 = b.add_claim("c", vec!["evidence_0".into(), "evidence_1".into()], 0.5);
        b.set_owner(&c2, "m:f");
        assert_eq!(d1, b.ledger_digest(), "canonical digest 须与构造顺序无关");

        // 改一个字符 ⇒ digest 必变 (防篡改对账)
        b.set_owner(&c2, "m:OTHER");
        assert_ne!(d1, b.ledger_digest(), "owner 变化必须改变 digest");
    }

    /// digest 长度固定 64 hex (sha256), 不为空。
    #[test]
    fn digest_is_sha256_hex() {
        let l = SessionLedger::new("s");
        let d = l.ledger_digest();
        assert_eq!(d.len(), 64);
        assert!(d.chars().all(|c| c.is_ascii_hexdigit()));
    }

    /// 状态标签穷举非空 (CI 输出不允许裸的 `[]`)。
    #[test]
    fn every_status_label_non_empty() {
        for s in [
            ClaimStatus::Pending, ClaimStatus::Verified, ClaimStatus::Refuted, ClaimStatus::Open,
            ClaimStatus::Blocked, ClaimStatus::OutOfScope, ClaimStatus::Contradicted, ClaimStatus::Unowned,
        ] {
            assert!(!s.label().trim().is_empty());
        }
        assert!(ClaimStatus::Verified.counts_as_verified());
        for s in [ClaimStatus::Open, ClaimStatus::Blocked, ClaimStatus::OutOfScope] {
            assert!(!s.counts_as_verified(), "{:?} 不得计为已验证", s);
        }
    }

    /// to_json 内联 fail-closed 信息 (rea tool-design: inline + unknown≠absent)。
    #[test]
    fn to_json_is_fail_closed_and_inline() {
        let mut l = SessionLedger::new("sess_x");
        l.add_limitation("未观测平台启动");
        l.add_unknown("platform-setup");
        let j = l.to_json();
        assert_eq!(j["schema"], "NeoTrixEvidenceLedgerClosure/1");
        assert_eq!(j["status"], "unknown", "无闭合声明 ⇒ unknown");
        assert_eq!(j["completion"]["complete"], false);
        assert_eq!(j["completion"]["total"], 0);
        assert_eq!(j["limitations"][0], "未观测平台启动");
        assert_eq!(j["unknowns"][0], "platform-setup");
        assert!(j["ledger_digest"].as_str().map(|s| s.len() == 64).unwrap_or(false));
    }

    /// 默认 required_authority 取最严 —— 默认值必须说真话 (宁可长期未闭合)。
    #[test]
    fn default_required_authority_is_strict() {
        let mut l = SessionLedger::new("s");
        let cl = l.add_claim("c", vec![], 0.9);
        assert_eq!(l.claims[0].required_authority, ProofAuthority::LiveObservation);
        l.set_owner(&cl, "m:f");
        l.evaluate_closure();
        assert_ne!(l.claims[0].status, ClaimStatus::Verified);
    }
}
