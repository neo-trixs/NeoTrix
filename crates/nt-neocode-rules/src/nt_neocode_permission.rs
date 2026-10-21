//! # nt_neocode_permission —— 权限预设＋门控谓词（纯规则，E5 地基）
//!
//! ## 吸收来源
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT）`docs/architecture.en.md`
//! 「Permissions and security boundary」＋ `docs/interaction.en.md`
//! 「Shift+Tab」节（CODE-ENFORCED，机制描述经开码可引）：
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 三档预设经 Shift+Tab 循环（default → plan → full-access） | 「`Shift+Tab` cycle the configured session modes (default: default → plan → full-access)」 | [`Preset::cycle`] |
//! | 非 Windows 默认 workspace-write，审批策略常为 ask | 「`DSH_PERMISSION_MODE` defaults to `workspace-write` … the approval policy is normally `ask`」 | [`Preset::Standard`] |
//! | Windows 无可用沙箱 ⇒ danger-full-access ＋ never | 「Windows … uses `danger-full-access` and `never` approval to match the terminal trust model」 | [`Preset::FullAccess`] |
//! | 坏掉的服务 fail-closed 而非推断身份 | 「A mounted service that is empty, inconsistent, broken, or unsafe fails closed instead of inferring identity」 | [`Preset::parse`] 返回 `None`（调用方必须拒，不许默认） |
//! | 工具级审批面板（approval/request 瀑布） | 「It implements the tool-level approval UI (a local panel answering the `approval/request` waterfall)」 | [`needs_approval`] |
//!
//! ## 与 E5 执行面的关系
//!
//! 本模块只回答「给定预设＋风险，允不允许／要不要审批」——
//! **不读环境变量、不碰文件系统、不调模型**。执行面（读 `DSH_PERMISSION_MODE`、
//! 弹审批面板、落盘选择）是调用方的事。先有这层纯规则，执行面才有可测的判据
//! （防"设置里的开关被构建期常量短路成死开关"，2026-10-08 L7 教训）。
//!
//! ## Safety
//!
//! 纯函数＋纯数据：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。
//! 路径判定是**纯词法**的（见 [`path_in_workspace`] 的边界声明）。

// ============================================================================
// 预设
// ============================================================================

/// 权限预设（三档，与上游 Shift+Tab 循环一致）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Preset {
    /// 默认：工作区可写＋审批问询（上游非 Windows 缺省）。
    Standard,
    /// 计划模式：只读提议，**不执行**任何变更操作。
    Plan,
    /// 全访问：无限制＋永不问询（上游 Windows 无沙箱时的终端信任模型）。
    FullAccess,
}

impl Preset {
    /// 权限宽窄序（**窄 → 宽**）：`Plan` < `Standard` < `FullAccess`。
    ///
    /// 2026-10-20（裁决 N3）：子会话**只许收窄、不许提权** ⇒ 需要一个可比较的序。
    pub fn rank(self) -> u8 {
        match self {
            Preset::Plan => 0,
            Preset::Standard => 1,
            Preset::FullAccess => 2,
        }
    }

    /// 收窄到不超过 `parent` 的档（**只许收窄**）。
    ///
    /// 规则：子档已不比父宽 ⇒ 原样返回；否则降到父档（父=Plan ⇒ 子必 Plan）。
    pub fn narrowed_to(self, parent: Self) -> Self {
        if self.rank() <= parent.rank() {
            self
        } else {
            parent
        }
    }

    /// 稳定键（供配置面读写）。
    pub fn key(self) -> &'static str {
        match self {
            Preset::Standard => "standard",
            Preset::Plan => "plan",
            Preset::FullAccess => "full-access",
        }
    }

    /// 解析配置串。**未知串返回 `None`** —— 调用方必须 fail-closed（拒绝），
    /// **绝不**静默落到某个默认预设（上游："fails closed instead of inferring"）。
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "standard" | "default" => Some(Preset::Standard),
            "plan" => Some(Preset::Plan),
            "full-access" | "full_access" | "fullaccess" => Some(Preset::FullAccess),
            _ => None,
        }
    }

    /// Shift+Tab 循环：Standard → Plan → FullAccess → Standard。
    pub fn cycle(self) -> Self {
        match self {
            Preset::Standard => Preset::Plan,
            Preset::Plan => Preset::FullAccess,
            Preset::FullAccess => Preset::Standard,
        }
    }

    /// 该预设的文件系统策略。
    pub fn filesystem(self) -> Filesystem {
        match self {
            Preset::Standard => Filesystem::WorkspaceWrite,
            // Plan 的只读性由 can_act 强制（变更操作直接拒），
            // 此处文件域取最窄，避免"只读预设却配了个可写域"的口径裂缝。
            Preset::Plan => Filesystem::WorkspaceWrite,
            Preset::FullAccess => Filesystem::Unrestricted,
        }
    }

    /// 该预设的审批策略。
    pub fn approval(self) -> Approval {
        match self {
            Preset::Standard | Preset::Plan => Approval::Ask,
            Preset::FullAccess => Approval::Never,
        }
    }
}

/// 文件系统策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filesystem {
    /// 仅工作区内可写。
    WorkspaceWrite,
    /// 无限制（终端信任模型）。
    Unrestricted,
}

/// 审批策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approval {
    /// 问询（默认）。
    Ask,
    /// 永不问询。
    Never,
}

/// 操作风险等级（三档，覆盖工具光谱）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    /// 只读（读文件、列目录、查状态）。
    Read,
    /// 变更（写文件、改配置、删建）。
    Write,
    /// 执行（跑 shell、调模型、联网）。
    Execute,
}

// ============================================================================
// 门控谓词（纯函数）
// ============================================================================

/// 该操作在该预设下**允不允许发生**（与审批无关的前置门）。
///
/// 判据：
/// - `Plan` 下 `Write`/`Execute` 一律 false（计划模式不执行变更，
///   无论审批策略是什么 —— 这是预设的语义，不是审批的语义）；
/// - 其余全 true（Standard 的约束在**路径域**，见 [`path_in_workspace`]，
///   不在本谓词）。
pub fn can_act(risk: Risk, preset: Preset) -> bool {
    !matches!(
        (risk, preset),
        (Risk::Write | Risk::Execute, Preset::Plan)
    )
}

/// 该操作要不要弹审批。
///
/// 判据（与 `can_act` 正交 —— 先过允许门，再过审批门）：
/// - `Never` ⇒ 全 false；
/// - `Ask` ⇒ `Write`/`Execute` true，`Read` false（读不打扰）。
pub fn needs_approval(risk: Risk, approval: Approval) -> bool {
    match approval {
        Approval::Never => false,
        Approval::Ask => matches!(risk, Risk::Write | Risk::Execute),
    }
}

/// 路径是否在工作区内。**纯词法判定**，不触文件系统。
///
/// # 边界（如实声明，勿当它不存在）
///
/// 1. 只比**词法前缀**（按 `/` 切段比较），**不解析符号链接** ——
///    链接逃逸是 OS/沙箱层的事，本谓词防的是"误配路径"，不是"恶意逃逸"。
/// 2. `root` 自身算在内（`path == root` ⇒ true）。
/// 3. 共享前缀的字符串兄弟**不算**（`/foo/barbaz` 不在 `/foo/bar` 内 ——
///    裸 `starts_with` 会误判，本实现按段比较，见测试）。
/// 4. 空路径/空 root ⇒ false（fail-closed）。
pub fn path_in_workspace(path: &str, root: &str) -> bool {
    if path.is_empty() || root.is_empty() {
        return false;
    }
    let p = split_segments(path);
    let r = split_segments(root);
    if p.len() < r.len() {
        return false;
    }
    p[..r.len()] == r[..]
}

/// 按 `/` 切段（去空段＋去尾斜杠）。独立函数而非闭包 ——
///
/// 闭包返回借用参数的 `Vec<&str>` 时 lifetime 写不出（E0597 类），
/// 独立 `fn` 签名可直接表达。
fn split_segments(s: &str) -> Vec<&str> {
    s.trim_end_matches('/')
        .split('/')
        .filter(|seg| !seg.is_empty())
        .collect()
}

/// 组合判定：一次写操作完整的门控链。
///
/// 返回 `(allowed, approval_needed)` —— 调用方按序执行：
/// 先看 allowed（false 即拒），再看 approval_needed（true 即弹面板）。
pub fn gate_write(path: &str, root: &str, preset: Preset) -> (bool, bool) {
    if !can_act(Risk::Write, preset) {
        return (false, false);
    }
    match preset.filesystem() {
        Filesystem::WorkspaceWrite if !path_in_workspace(path, root) => (false, false),
        _ => (true, needs_approval(Risk::Write, preset.approval())),
    }
}

// ============================================================================
// --auto 消解（D9：deny 照拦＋ask 转自动＋无规则仍问）
// ============================================================================

/// `--auto` 下一条规则裁决的去向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoOutcome {
    /// 放行（allow 明示，或 ask 转自动 —— 调用方打 note 备查）。
    Pass,
    /// 仍问（无规则命中：分类器缺席时 auto 只认 allowlist，其余仍问）。
    StillAsk,
    /// 照拦（deny）。
    Block,
}

/// 消解单条裁决（D9 纯部）。
///
/// - `None`（三表皆无命中）⇒ `StillAsk`（分类器缺席时 auto＝allowlist
///   明示放行，其余仍问 —— 不猜）；
/// - `Ask` ⇒ `Pass`（ask 转自动；调用方有义务打 note）；
/// - `Allow` ⇒ `Pass`；`Deny` ⇒ `Block`（deny 照拦，与 auto 无关）。
pub fn resolve_auto(decision: Option<Decision>) -> AutoOutcome {
    match decision {
        None => AutoOutcome::StillAsk,
        Some(Decision::Ask(_)) => AutoOutcome::Pass,
        Some(Decision::Allow) => AutoOutcome::Pass,
        Some(Decision::Deny) => AutoOutcome::Block,
    }
}

// ============================================================================
// 两级求值（D3：Claude 序 × OpenCode 表内末胜）
// ============================================================================

/// 工具调用描述（规则层唯一输入形状）。
///
/// `tool` 如 `"Bash"`，`spec` 如 `"git push origin main"`
///（Bash 形态细节——`VAR=` 剥离/`&&` 逐段——归调用方或 `IfRule`，
/// 本层只对规整后的 `(tool, spec)` 求值）。
pub struct ToolCall<'a> {
    pub tool: &'a str,
    pub spec: &'a str,
}

/// ask 有效期（OC-4：`Once`＝本次调用，`Session`＝本会话；
///
/// `always` 的会话级语义。`evaluate` 缺省给 `Once` ——
/// 会话级是 UI 侧的选择（执行面），不是规则的默认。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskScope {
    Once,
    Session,
}

/// 规则裁决。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Ask(AskScope),
    Deny,
}

impl Decision {
    pub fn denies(self) -> bool {
        matches!(self, Decision::Deny)
    }

    /// deny 即隐藏：从模型可见描述中移除
    ///（CL-1 bare-removal × OC-6 task-deny 同一律的两面；D7 `visible_tools` 消费）。
    pub fn hidden_from_model(self) -> bool {
        self.denies()
    }
}

/// 规则表（三表；表内顺序即书写序，末胜）。
///
/// 跨 crate 复用同一 glob 语义（`nt_neocode_hooks::glob_match`），判据一致。
pub struct Policy<'a> {
    pub deny: &'a [&'a str],
    pub ask: &'a [&'a str],
    pub allow: &'a [&'a str],
}

/// 单条规则匹配：`"Tool"` 精确工具名；`"Tool(glob)"` 工具＋参数 glob；
/// `"*"` 全中。形状非法（如缺右括号）⇒ 不中（fail-closed，不猜）。
fn rule_matches(rule: &str, call: &ToolCall<'_>) -> bool {
    let r = rule.trim();
    if r == "*" {
        return true;
    }
    match r.find('(') {
        None => r == call.tool,
        Some(i) => {
            let tool = r[..i].trim();
            let rest = &r[i + 1..];
            let glob = match rest.strip_suffix(')') {
                Some(g) => g.trim(),
                None => return false,
            };
            tool == call.tool && crate::nt_neocode_hooks::glob_match(glob, call.spec)
        }
    }
}

/// 表内末胜：返回最后一条命中的下标（无命中 ⇒ `None`）。
///
/// 末胜而非首胜（OC-1）："*" 通配先行、精确后置的书写习惯才成立；
/// 首胜会把通配写前的一切精确规则杀死。变异探针见测试。
/// 泛型 over 条目（`&str` 字面与 owned `String` 同核，零重复）。
fn last_hit<R: AsRef<str>>(rules: &[R], call: &ToolCall<'_>) -> Option<usize> {
    rules.iter().rposition(|r| rule_matches(r.as_ref(), call))
}

/// 两级求值核（切片版）：L1 跨表 deny＞ask＞allow；L2 表内末胜。
///
/// [`evaluate`]（`Policy` 借用视图）与 config 文件表（owned `Vec<String>`）
/// 共用此核 —— 顺序逻辑只有这一处真身。
pub fn evaluate_slices<D: AsRef<str>, A: AsRef<str>, L: AsRef<str>>(
    deny: &[D],
    ask: &[A],
    allow: &[L],
    call: &ToolCall<'_>,
) -> Option<Decision> {
    if last_hit(deny, call).is_some() {
        return Some(Decision::Deny);
    }
    if last_hit(ask, call).is_some() {
        return Some(Decision::Ask(AskScope::Once));
    }
    if last_hit(allow, call).is_some() {
        return Some(Decision::Allow);
    }
    None
}

/// **执行面**判定：这条调用是否被 deny 表拒绝。
///
/// 与 [`evaluate_slices`] 的 deny 分支**同一个真身**（`last_hit` ＋ `rule_matches`）
/// ⇒ 暴露面与执行面不会漂移。
pub fn rule_denies_call<R: AsRef<str>>(deny: &[R], call: &ToolCall<'_>) -> bool {
    last_hit(deny, call).is_some()
}

/// **暴露面**判定：这个工具名是否被 deny 表**完全**拒绝（该工具的每一次调用都会被拒）。
///
/// 为什么要有它：执行期判定吃的是 `ToolCall { tool, spec }`（带参数），
/// 而暴露面（请求里的 tools 表）只有工具**名** ⇒ ⇒ 若暴露面另写一套匹配，
/// 两面就会漂移：模型看得见、点得着，却在执行期被拦（或者反过来，藏了还能用）。
///
/// 语义与执行期**同源**（同一个 `rule_matches` 谓词 ＋ 同一个 deny＞ask＞allow 顺序）：
/// - deny 表里有该工具的**纯名字规则**（精确名或 `*`）⇒ 该规则对**每个** spec 都命中
///   ⇒ 执行期会拒绝该工具的**每一次**调用 ⇒ 暴露面必须把它连描述一起隐藏。
/// - deny 表里该工具**只有 spec 限定的规则**（如 `shell(git*)`）⇒ 执行期只拒绝
///   部分调用 ⇒ 工具仍须暴露（否则把「部分拒绝」放大成「整个工具消失」）。
///
/// 表内末胜（OC-1）在 deny 表内**不影响结论**：deny 表里任何命中都产出 Deny
/// ⇒ 故这里只问「有没有一条纯名字规则命中该工具」。
pub fn rule_denies_tool<R: AsRef<str>>(deny: &[R], tool: &str) -> bool {
    deny.iter().any(|r| {
        let r = r.as_ref().trim();
        if r == "*" {
            return true;
        }
        match r.find('(') {
            None => r == tool,
            // 带 spec 的规则只覆盖部分调用 ⇒ 不能据此判定「完全拒绝」。
            Some(_) => false,
        }
    })
}

/// 两级求值：L1 跨表 deny＞ask＞allow（CL-1：专度不改序）；
/// L2 表内末胜（OC-1）。
///
/// 三表皆无命中 ⇒ `None` —— 调用方回落 `can_act`/`needs_approval`。
/// 规则层是**覆盖层**，不是替代层（risk×preset 地基不动）。
pub fn evaluate(call: &ToolCall<'_>, policy: &Policy<'_>) -> Option<Decision> {
    evaluate_slices(policy.deny, policy.ask, policy.allow, call)
}

/// 沙箱模式（CX-X1：Codex `sandbox_mode`，技术边界——代码**能**做什么）。
///
/// 与审批相互正交：沙箱管"能不能"，审批管"问不问"（trust 定审批**不定**沙箱）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sandbox {
    /// 只读：实现/改动一律走审批外——规划、评审陌生代码。
    ReadOnly,
    /// 工作区可写（`[sandbox_workspace_write] network_access` 另钮；
    /// writable roots 另配）。Landlock 级强制是真边界，词法检查不是。
    WorkspaceWrite,
    /// 全开：终端信任模型。仅隔离实验＋`Never` 配对使用。
    DangerFullAccess,
}

impl Sandbox {
    /// `-s/--sandbox` 映射。未知 ⇒ `None`（fail-closed，不猜）。
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "read-only" | "readonly" | "read_only" => Some(Sandbox::ReadOnly),
            "workspace-write" | "workspace_write" => Some(Sandbox::WorkspaceWrite),
            "danger-full-access" | "danger_full_access" => Some(Sandbox::DangerFullAccess),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Sandbox::ReadOnly => "read-only",
            Sandbox::WorkspaceWrite => "workspace-write",
            Sandbox::DangerFullAccess => "danger-full-access",
        }
    }
}

/// 审批策略（CX-X1：Codex `approval_policy`，问询边界——何时停下问人）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalPolicy {
    /// 不可信即问（规划/评审默认）。
    Untrusted,
    /// 按需问（Auto 预设；本仓 Standard 同律：越界/联网才问）。
    OnRequest,
    /// 失败才问（CI 常用）。
    OnFailure,
    /// 永不问（headless 下 ask→deny，见 CX-X2；无静默放行）。
    Never,
}

impl ApprovalPolicy {
    /// `-a/--ask-for-approval` 映射。未知 ⇒ `None`（fail-closed）。
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "untrusted" => Some(ApprovalPolicy::Untrusted),
            "on-request" | "on_request" => Some(ApprovalPolicy::OnRequest),
            "on-failure" | "on_failure" => Some(ApprovalPolicy::OnFailure),
            "never" => Some(ApprovalPolicy::Never),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ApprovalPolicy::Untrusted => "untrusted",
            ApprovalPolicy::OnRequest => "on-request",
            ApprovalPolicy::OnFailure => "on-failure",
            ApprovalPolicy::Never => "never",
        }
    }
}

/// Auto 预设（Codex 三预设之首）：工作区内自动，越界/联网才问。
pub fn auto_preset() -> (Sandbox, ApprovalPolicy) {
    (Sandbox::WorkspaceWrite, ApprovalPolicy::OnRequest)
}

/// 矩阵→既有三档预设（CX-X4 安全组合表同源）。
///
/// - `ReadOnly` ＋任意 ⇒ `Plan`（只读提议）；
/// - `WorkspaceWrite` ＋任意 ⇒ `Standard`；
/// - `DangerFullAccess`＋`Never` ⇒ `FullAccess`；
/// - `DangerFullAccess` 配其他 ⇒ `None`（fail-closed：全开而犹问是自相矛盾的配置，
///   必须显式改到 `Never`，不许静默按 `FullAccess` 跑）。
pub fn preset_for(sandbox: Sandbox, policy: ApprovalPolicy) -> Option<Preset> {
    match (sandbox, policy) {
        (Sandbox::ReadOnly, _) => Some(Preset::Plan),
        (Sandbox::WorkspaceWrite, _) => Some(Preset::Standard),
        (Sandbox::DangerFullAccess, ApprovalPolicy::Never) => Some(Preset::FullAccess),
        (Sandbox::DangerFullAccess, _) => None,
    }
}

/// 出工作区路径是否被显式放行（D4：OpenCode `external_directory` 独立键）。
///
/// 与工具规则解耦：`path_in_workspace` 管"是不是自家院子"，
/// 本谓词管"出门要不要另行批条"。`roots` 为空 ⇒ false
///（工作区外默认禁，调用方须显式给名单）。
///
/// `~` 展开只改写法不改归属 —— 调用方展开后再调本函数，
/// 本函数看到的永远是展开后的绝对词法路径。
pub fn path_in_allowed_roots(path: &str, roots: &[&str]) -> bool {
    if path.is_empty() {
        return false;
    }
    let p = split_segments(path);
    roots.iter().any(|root| {
        if root.is_empty() {
            return false;
        }
        let r = split_segments(root);
        p.len() >= r.len() && p[..r.len()] == r[..]
    })
}

// ============================================================================
// exec 门（W3-B2b：预设地基 → 规则覆盖；非交互 Ask 按拒）
// ============================================================================

/// exec 拒绝原因（三态，调用方翻译成可操作文案）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecRefusal {
    /// 规则 deny 表命中。
    DeniedByRule,
    /// 规则 ask 表命中 —— 非交互按拒绝处理（CX-X2 同律）。
    ///
    /// 注意与基线 approval-Ask 的不对称：基线 Ask（无显式规则）在 headless
    /// 按现状放行（不断历史行为）；只有**显式规则**的 Ask 才拦。
    /// 不对称即契约，见测试。
    NeedsApproval,
    /// 预设地基拒（Plan 下一切 Execute 不行，与审批无关）。
    BlockedByPreset,
}

/// exec 门判定（纯函数；I/O 与 spawn 归调用方）。
///
/// 顺序锁死：先预设地基（`can_act`），后规则覆盖 ——
///
/// 规则 Allow 永不抬高地基（Plan＋allow 仍拒）；
///
/// 地基与规则都放行才 `Ok`。
pub fn gate_exec(
    cfg: &crate::nt_neocode_config::NeocodeConfigFile,
    preset: Preset,
    backend: &str,
) -> Result<(), ExecRefusal> {
    if !can_act(Risk::Execute, preset) {
        return Err(ExecRefusal::BlockedByPreset);
    }
    let call = ToolCall { tool: "Exec", spec: backend };
    match crate::nt_neocode_config::evaluate_file(cfg, &call) {
        Some(Decision::Deny) => Err(ExecRefusal::DeniedByRule),
        Some(Decision::Ask(_)) => Err(ExecRefusal::NeedsApproval),
        _ => Ok(()),
    }
}

/// `--auto` 下的 exec 门（D9：deny 照拦＋ask 转自动＋无规则按基线放行）。
///
/// 返回 `Ok(auto_applied)`：`true`＝显式 ask 被转自动（调用方必须打 note；
/// 不打 note 的 auto 等于静默提权）。`false`＝allow/无规则放行（与非 auto 同）。
/// 地基拒与规则 deny 与 auto 无关，照拦。
pub fn gate_exec_auto(
    cfg: &crate::nt_neocode_config::NeocodeConfigFile,
    preset: Preset,
    backend: &str,
) -> Result<bool, ExecRefusal> {
    if !can_act(Risk::Execute, preset) {
        return Err(ExecRefusal::BlockedByPreset);
    }
    let call = ToolCall { tool: "Exec", spec: backend };
    match crate::nt_neocode_config::evaluate_file(cfg, &call) {
        Some(Decision::Deny) => Err(ExecRefusal::DeniedByRule),
        Some(Decision::Ask(_)) => Ok(true),
        _ => Ok(false),
    }
}

/// 交互式 ask 应答判定（P0-2：可交互 TTY 下 `NeedsApproval` 的当面裁决）。
///
/// 纯字符判定：`y`／`yes`（大小写不敏感，前后空白容忍）→ 放行一次；
/// 其余一切（含空行）→ 拒绝。默认拒绝即 fail-closed；
/// EOF 缺席由调用方按拒绝处理（`Option` 层，不进本函数）。
pub fn decide_ask_answer(line: &str) -> bool {
    matches!(
        line.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    )
}

/// run 门判定（W3-B14：与 `gate_exec` 同合成序，tool 名换 `Run`）。
///
/// run 委派整轮 agent 会话（含写操作）⇒ 地基同为 `Risk::Execute`。
/// 规则表按 tool 名匹配：`[rules]` 里写给 `Exec` 的行**不**管 `run`
///（两工具名不同，各管各的 —— 调用方写规则时按名写，不串味）。
pub fn gate_run(
    cfg: &crate::nt_neocode_config::NeocodeConfigFile,
    preset: Preset,
    backend: &str,
) -> Result<(), ExecRefusal> {
    if !can_act(Risk::Execute, preset) {
        return Err(ExecRefusal::BlockedByPreset);
    }
    let call = ToolCall { tool: "Run", spec: backend };
    match crate::nt_neocode_config::evaluate_file(cfg, &call) {
        Some(Decision::Deny) => Err(ExecRefusal::DeniedByRule),
        Some(Decision::Ask(_)) => Err(ExecRefusal::NeedsApproval),
        _ => Ok(()),
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    #[test]
    fn preset_rank_orders_narrow_to_wide() {
        use super::Preset;
        assert!(Preset::Plan.rank() < Preset::Standard.rank());
        assert!(Preset::Standard.rank() < Preset::FullAccess.rank());
    }

    #[test]
    fn preset_narrowed_to_only_narrows_never_widens() {
        use super::Preset;
        // 子不比父宽 ⇒ 原样
        assert_eq!(Preset::Plan.narrowed_to(Preset::Standard), Preset::Plan);
        assert_eq!(
            Preset::Standard.narrowed_to(Preset::FullAccess),
            Preset::Standard
        );
        // 子比父宽 ⇒ 降到父档（**提权被拒**）
        assert_eq!(
            Preset::FullAccess.narrowed_to(Preset::Standard),
            Preset::Standard
        );
        assert_eq!(Preset::FullAccess.narrowed_to(Preset::Plan), Preset::Plan);
    }

    use super::*;

    // ── 预设 ───────────────────────────────────────────────────────────

    #[test]
    fn cycle_order_matches_upstream() {
        // 上游 Shift+Tab：default → plan → full-access → 回绕
        assert_eq!(Preset::Standard.cycle(), Preset::Plan);
        assert_eq!(Preset::Plan.cycle(), Preset::FullAccess);
        assert_eq!(Preset::FullAccess.cycle(), Preset::Standard);
    }

    #[test]
    fn full_cycle_returns_to_start() {
        let mut p = Preset::Standard;
        for _ in 0..3 {
            p = p.cycle();
        }
        assert_eq!(p, Preset::Standard);
    }

    #[test]
    fn parse_known_presets() {
        assert_eq!(Preset::parse("standard"), Some(Preset::Standard));
        assert_eq!(Preset::parse("default"), Some(Preset::Standard));
        assert_eq!(Preset::parse("PLAN"), Some(Preset::Plan));
        assert_eq!(Preset::parse("  full-access  "), Some(Preset::FullAccess));
        assert_eq!(Preset::parse("full_access"), Some(Preset::FullAccess));
    }

    #[test]
    fn parse_unknown_fails_closed() {
        // 上游最硬的一条：未知串不得静默落默认
        assert_eq!(Preset::parse(""), None);
        assert_eq!(Preset::parse("ultra"), None);
        assert_eq!(Preset::parse("standard "), Some(Preset::Standard), "空白容忍");
        assert_eq!(Preset::parse("std"), None, "不猜缩写");
    }

    #[test]
    fn preset_policies_match_upstream() {
        assert_eq!(Preset::Standard.approval(), Approval::Ask);
        assert_eq!(Preset::Plan.approval(), Approval::Ask);
        assert_eq!(Preset::FullAccess.approval(), Approval::Never);
        assert_eq!(Preset::Standard.filesystem(), Filesystem::WorkspaceWrite);
        assert_eq!(Preset::FullAccess.filesystem(), Filesystem::Unrestricted);
    }

    #[test]
    fn keys_are_stable() {
        assert_eq!(Preset::Standard.key(), "standard");
        assert_eq!(Preset::Plan.key(), "plan");
        assert_eq!(Preset::FullAccess.key(), "full-access");
    }

    // ── 门控 ───────────────────────────────────────────────────────────

    #[test]
    fn plan_blocks_mutation_regardless_of_approval() {
        // 计划模式不执行变更 —— 这是预设语义，不是审批语义
        assert!(!can_act(Risk::Write, Preset::Plan));
        assert!(!can_act(Risk::Execute, Preset::Plan));
        assert!(can_act(Risk::Read, Preset::Plan), "读不受限");
    }

    #[test]
    fn standard_and_full_allow_all_subject_to_scope() {
        for r in [Risk::Read, Risk::Write, Risk::Execute] {
            assert!(can_act(r, Preset::Standard));
            assert!(can_act(r, Preset::FullAccess));
        }
    }

    #[test]
    fn approval_matrix() {
        assert!(!needs_approval(Risk::Read, Approval::Ask), "读不打扰");
        assert!(needs_approval(Risk::Write, Approval::Ask));
        assert!(needs_approval(Risk::Execute, Approval::Ask));
        for r in [Risk::Read, Risk::Write, Risk::Execute] {
            assert!(!needs_approval(r, Approval::Never));
        }
    }

    // ── 路径域 ─────────────────────────────────────────────────────────

    #[test]
    fn path_containment_basics() {
        assert!(path_in_workspace("/foo/bar/baz.txt", "/foo/bar"));
        assert!(path_in_workspace("/foo/bar", "/foo/bar"), "root 自身算在内");
        assert!(!path_in_workspace("/foo/other", "/foo/bar"));
        assert!(!path_in_workspace("/foo", "/foo/bar"), "更短不是包含");
    }

    #[test]
    fn sibling_prefix_trap() {
        // 裸 starts_with 会误判的经典陷阱：/foo/barbaz 不是 /foo/bar 的子路径
        assert!(
            !path_in_workspace("/foo/barbaz/x", "/foo/bar"),
            "string-prefix match must not count as containment"
        );
        assert!(
            !path_in_workspace("/foo/bar-more", "/foo/bar"),
            "hyphen sibling must not count"
        );
    }

    #[test]
    fn empty_fails_closed() {
        assert!(!path_in_workspace("", "/foo"));
        assert!(!path_in_workspace("/foo", ""));
        assert!(!path_in_workspace("", ""));
    }

    #[test]
    fn trailing_slashes_ignored() {
        assert!(path_in_workspace("/foo/bar/", "/foo/bar"));
        assert!(path_in_workspace("/foo/bar/x", "/foo/bar/"));
    }

    // ── 组合门 ─────────────────────────────────────────────────────────

    #[test]
    fn gate_write_chain() {
        // Standard + 域内 ⇒ 允许＋需审批
        assert_eq!(
            gate_write("/w/a.txt", "/w", Preset::Standard),
            (true, true)
        );
        // Standard + 域外 ⇒ 拒绝（连审批都不弹）
        assert_eq!(
            gate_write("/other/a.txt", "/w", Preset::Standard),
            (false, false)
        );
        // Plan ⇒ 一律拒绝（与路径无关）
        assert_eq!(
            gate_write("/w/a.txt", "/w", Preset::Plan),
            (false, false)
        );
        // FullAccess + 域外 ⇒ 允许＋不审批
        assert_eq!(
            gate_write("/other/a.txt", "/w", Preset::FullAccess),
            (true, false)
        );
    }

    // ── 两级求值（D3） ───────────────────────────────────────────────

    fn bash(spec: &str) -> ToolCall<'_> {
        ToolCall { tool: "Bash", spec }
    }

    #[test]
    fn deny_beats_specific_allow() {
        // L1：deny 表命中即拒，哪怕 ask/allow 表有更精确的条
        // ask 表故意放一条同样命中的规则：顺序反转（ask 先判）即见红
        let policy = Policy {
            deny: &["Bash(git push *)"],
            ask: &["Bash(git *)"],
            allow: &["Bash"],
        };
        assert_eq!(
            evaluate(&bash("git push origin main"), &policy),
            Some(Decision::Deny)
        );
    }

    #[test]
    fn last_match_wins_within_list() {
        // L2：表内末胜（通配先行、精确后置才成立）
        let rules = ["Bash", "Bash(git *)"];
        assert_eq!(last_hit(&rules, &bash("git status")), Some(1));
        // 首胜实现会给出 Some(0) —— 变异探针即改 rposition→position
        let rules2 = ["*", "Bash"];
        assert_eq!(last_hit(&rules2, &bash("ls")), Some(1));
    }

    #[test]
    fn star_allow_with_deny_exception() {
        let policy = Policy {
            deny: &["Bash(rm *)"],
            ask: &[],
            allow: &["*"],
        };
        assert_eq!(
            evaluate(&bash("rm -rf /tmp/x"), &policy),
            Some(Decision::Deny)
        );
        assert_eq!(evaluate(&bash("ls"), &policy), Some(Decision::Allow));
    }

    #[test]
    fn ask_defaults_to_once_scope() {
        let policy = Policy {
            deny: &[],
            ask: &["Bash"],
            allow: &[],
        };
        assert_eq!(
            evaluate(&bash("anything"), &policy),
            Some(Decision::Ask(AskScope::Once)),
            "会话级 always 是 UI 侧选择，不是规则默认"
        );
    }

    #[test]
    fn no_rule_means_fallback_not_deny() {
        // 三表皆空 ⇒ None（回落 can_act），不是静默拒
        let policy = Policy {
            deny: &[],
            ask: &[],
            allow: &[],
        };
        assert_eq!(evaluate(&bash("ls"), &policy), None);
    }

    #[test]
    fn malformed_rule_never_matches() {
        let policy = Policy {
            deny: &["Bash("],
            ask: &[],
            allow: &[],
        };
        assert_eq!(evaluate(&bash("x"), &policy), None);
        // 工具名必须精确（@ 别名/标签不认）
        let policy2 = Policy {
            deny: &[],
            ask: &[],
            allow: &["Stop Task"],
        };
        assert_eq!(evaluate(&bash("x"), &policy2), None);
    }

    #[test]
    fn deny_means_hidden_from_model() {
        assert!(Decision::Deny.hidden_from_model());
        assert!(!Decision::Allow.hidden_from_model());
        assert!(!Decision::Ask(AskScope::Once).hidden_from_model());
        assert!(!Decision::Ask(AskScope::Session).hidden_from_model());
    }

    // ── 沙箱×审批矩阵（CX-X1） ────────────────────────────────────────

    #[test]
    fn sandbox_parse_keys_roundtrip() {
        assert_eq!(Sandbox::parse("workspace-write"), Some(Sandbox::WorkspaceWrite));
        assert_eq!(Sandbox::parse("READ-ONLY"), Some(Sandbox::ReadOnly));
        assert_eq!(
            Sandbox::parse("danger_full_access"),
            Some(Sandbox::DangerFullAccess)
        );
        assert_eq!(Sandbox::parse("ultra"), None);
        assert_eq!(Sandbox::WorkspaceWrite.key(), "workspace-write");
    }

    #[test]
    fn approval_policy_parse_keys_roundtrip() {
        assert_eq!(
            ApprovalPolicy::parse("on-request"),
            Some(ApprovalPolicy::OnRequest)
        );
        assert_eq!(
            ApprovalPolicy::parse("on_failure"),
            Some(ApprovalPolicy::OnFailure)
        );
        assert_eq!(ApprovalPolicy::parse("never"), Some(ApprovalPolicy::Never));
        assert_eq!(ApprovalPolicy::parse("sometimes"), None);
    }

    #[test]
    fn auto_preset_is_workspace_write_on_request() {
        // Auto 预设：工作区内自动，越界/联网才问
        assert_eq!(
            auto_preset(),
            (Sandbox::WorkspaceWrite, ApprovalPolicy::OnRequest)
        );
        assert_eq!(
            preset_for(Sandbox::WorkspaceWrite, ApprovalPolicy::OnRequest),
            Some(Preset::Standard)
        );
    }

    #[test]
    fn matrix_maps_all_twelve_cells() {
        use ApprovalPolicy as A;
        use Sandbox as S;
        // read-only 行：一律 Plan
        for a in [A::Untrusted, A::OnRequest, A::OnFailure, A::Never] {
            assert_eq!(preset_for(S::ReadOnly, a), Some(Preset::Plan));
        }
        // workspace-write 行：一律 Standard
        for a in [A::Untrusted, A::OnRequest, A::OnFailure, A::Never] {
            assert_eq!(preset_for(S::WorkspaceWrite, a), Some(Preset::Standard));
        }
        // danger 行：只有 +Never 落 FullAccess，其余 ⇒ None（自相矛盾不猜）
        assert_eq!(
            preset_for(S::DangerFullAccess, A::Never),
            Some(Preset::FullAccess)
        );
        for a in [A::Untrusted, A::OnRequest, A::OnFailure] {
            assert_eq!(preset_for(S::DangerFullAccess, a), None);
        }
    }

    // ── 出工作区独立放行（D4） ─────────────────────────────────────────

    #[test]
    fn external_roots_need_explicit_allow() {
        // 空名单 ⇒ 工作区外一律禁（默认禁，不是默认放）
        let empty: &[&str] = &[];
        assert!(!path_in_allowed_roots("/home/u/projects/x", empty));
        // 显式名单命中 ⇒ 放行（含 root 自身）
        let roots = &["/home/u/projects/personal"];
        assert!(path_in_allowed_roots("/home/u/projects/personal/a.txt", roots));
        assert!(path_in_allowed_roots("/home/u/projects/personal", roots));
        // 名单外 ⇒ 禁（含字符串兄弟陷阱）
        assert!(!path_in_allowed_roots("/home/u/projects/other", roots));
        assert!(!path_in_allowed_roots("/home/u/projects/personal2/x", roots));
        // 空路径 ⇒ 禁；空 root 条目跳过
        assert!(!path_in_allowed_roots("", roots));
        assert!(!path_in_allowed_roots("/a", &[""]));
    }

    // ── exec 门（W3-B2b） ──────────────────────────────────────────────

    fn cfg_with(deny: &[&str], ask: &[&str], allow: &[&str]) -> super::super::NeocodeConfigFile {
        use super::super::NeocodeConfigFile;
        NeocodeConfigFile {
            keymap: Default::default(),
            preset: None,
            rules_deny: deny.iter().map(|s| s.to_string()).collect(),
            rules_ask: ask.iter().map(|s| s.to_string()).collect(),
            rules_allow: allow.iter().map(|s| s.to_string()).collect(),
            hooks: Vec::new(),
        }
    }

    #[test]
    fn gate_exec_preset_floor_first() {
        // 地基先行：Plan＋allow 仍拒（规则 Allow 永不抬高地基；变异探针：调序即红）
        let cfg = cfg_with(&[], &[], &["Exec(*)"]);
        assert_eq!(
            gate_exec(&cfg, Preset::Plan, "ntcode"),
            Err(ExecRefusal::BlockedByPreset)
        );
        // 地基＋规则双拒 ⇒ 地基（顺序锁）
        let cfg = cfg_with(&["Exec(*)"], &[], &["Exec(*)"]);
        assert_eq!(
            gate_exec(&cfg, Preset::Plan, "ntcode"),
            Err(ExecRefusal::BlockedByPreset)
        );
    }

    #[test]
    fn gate_exec_rules_cover() {
        let cfg = cfg_with(&["Exec(ntcode *)"], &[], &["Exec(*)"]);
        assert_eq!(
            gate_exec(&cfg, Preset::Standard, "ntcode"),
            Err(ExecRefusal::DeniedByRule)
        );
        let cfg = cfg_with(&[], &["Exec(*)"], &[]);
        assert_eq!(
            gate_exec(&cfg, Preset::Standard, "ntcode"),
            Err(ExecRefusal::NeedsApproval),
            "显式规则 Ask 在 exec 按拒（CX-X2）；基线 approval-Ask 不走这里"
        );
        let cfg = cfg_with(&[], &[], &["Exec(*)"]);
        assert_eq!(gate_exec(&cfg, Preset::FullAccess, "ntcode"), Ok(()));
        let cfg = cfg_with(&[], &[], &[]);
        assert_eq!(gate_exec(&cfg, Preset::FullAccess, "ntcode"), Ok(()));
    }

    #[test]
    fn gate_run_preset_floor_first() {
        // 地基先行：Plan＋allow 仍拒（与 gate_exec 同律；变异探针：调序即红）
        let cfg = cfg_with(&[], &[], &["Run(*)"]);
        assert_eq!(
            gate_run(&cfg, Preset::Plan, "auto"),
            Err(ExecRefusal::BlockedByPreset)
        );
        // 地基＋规则双拒 ⇒ 地基（顺序锁；调序则报 DeniedByRule，即红）
        let cfg = cfg_with(&["Run(*)"], &[], &["Run(*)"]);
        assert_eq!(
            gate_run(&cfg, Preset::Plan, "auto"),
            Err(ExecRefusal::BlockedByPreset)
        );
    }

    // ── --auto 消解（D9） ─────────────────────────────────────────────

    #[test]
    fn gate_exec_auto_ask_passes_with_flag() {
        // ask 转自动：Ok(true)＝调用方必须打 note
        let cfg = cfg_with(&[], &["Exec(*)"], &[]);
        assert_eq!(gate_exec_auto(&cfg, Preset::Standard, "ntcode"), Ok(true));
        // allow/无规则：Ok(false)（与非 auto 同）
        let cfg = cfg_with(&[], &[], &["Exec(*)"]);
        assert_eq!(gate_exec_auto(&cfg, Preset::Standard, "ntcode"), Ok(false));
        // deny 照拦（与 auto 无关）
        let cfg = cfg_with(&["Exec(*)"], &[], &[]);
        assert_eq!(
            gate_exec_auto(&cfg, Preset::Standard, "ntcode"),
            Err(ExecRefusal::DeniedByRule)
        );
        // 地基照拦
        let cfg = cfg_with(&[], &["Exec(*)"], &[]);
        assert_eq!(
            gate_exec_auto(&cfg, Preset::Plan, "ntcode"),
            Err(ExecRefusal::BlockedByPreset)
        );
    }

    #[test]
    fn resolve_auto_four_ways() {        // 无规则 ⇒ 仍问（分类器缺席不猜；变异探针：改 StillAsk 即红）
        assert_eq!(resolve_auto(None), AutoOutcome::StillAsk);
        // 显式 ask ⇒ 转自动放行
        assert_eq!(
            resolve_auto(Some(Decision::Ask(AskScope::Once))),
            AutoOutcome::Pass
        );
        assert_eq!(
            resolve_auto(Some(Decision::Ask(AskScope::Session))),
            AutoOutcome::Pass
        );
        // allow ⇒ 放行；deny ⇒ 照拦
        assert_eq!(resolve_auto(Some(Decision::Allow)), AutoOutcome::Pass);
        assert_eq!(resolve_auto(Some(Decision::Deny)), AutoOutcome::Block);
    }

    #[test]
    fn gate_run_rules_cover() {        // Exec 行不管 run（tool 名不同，各管各的，不串味）
        let cfg = cfg_with(&["Exec(*)"], &[], &[]);
        assert_eq!(gate_run(&cfg, Preset::Standard, "auto"), Ok(()));
        let cfg = cfg_with(&["Run(*)"], &[], &[]);
        assert_eq!(
            gate_run(&cfg, Preset::Standard, "auto"),
            Err(ExecRefusal::DeniedByRule)
        );
        let cfg = cfg_with(&[], &["Run(*)"], &[]);
        assert_eq!(
            gate_run(&cfg, Preset::Standard, "auto"),
            Err(ExecRefusal::NeedsApproval)
        );
        let cfg = cfg_with(&[], &[], &[]);
        assert_eq!(gate_run(&cfg, Preset::Standard, "auto"), Ok(()));
    }

    #[test]
    fn decide_ask_answer_yes_means_once() {
        // P0-2：仅 y/yes 放行一次（改默认放行即红；加词即红）。
        for yes in ["y", "Y", "yes", "YES", "  y  ", "Yes"] {
            assert!(decide_ask_answer(yes), "{yes:?}");
        }
        for no in ["", "n", "no", "N", "yess", "yy", "1", "批准", "是"] {
            assert!(!decide_ask_answer(no), "{no:?}");
        }
        // 近 miss 全拒（变异探针：allow 集加词即红——本表即探针网）。
        for near in ["yeah", "yep", "yes!", "y/n", "aye", "ok"] {
            assert!(!decide_ask_answer(near), "{near:?}");
        }
    }

    // ── 暴露面 / 执行面两谓词（同源判定） ──────────────────────────

    #[test]
    fn 暴露面纯名字deny判完全拒绝() {
        let deny = vec!["shell".to_string(), "mcp_call".to_string()];
        assert!(rule_denies_tool(&deny, "shell"), "纯名字 deny ⇒ 完全拒绝");
        assert!(rule_denies_tool(&deny, "mcp_call"), "纯名字 deny ⇒ 完全拒绝");
        assert!(!rule_denies_tool(&deny, "read"), "未列出的工具不受影响");
        assert!(!rule_denies_tool(&[] as &[String], "shell"), "空表 ⇒ 无人被拒");
    }

    #[test]
    fn 暴露面带spec的deny不隐藏整个工具() {
        // `shell(git*)` 只拒绝部分调用 ⇒ 工具仍须暴露（否则把「部分拒绝」放大成「消失」）。
        let deny = vec!["shell(git*)".to_string()];
        assert!(!rule_denies_tool(&deny, "shell"), "spec 限定 ⇒ 不是完全拒绝");
        // 同表里另有纯名字 deny ⇒ 该工具每次调用都被拒 ⇒ 完全拒绝（隐藏）。
        let deny2 = vec!["shell(git*)".to_string(), "shell".to_string()];
        assert!(rule_denies_tool(&deny2, "shell"), "另有纯名字 deny ⇒ 完全拒绝");
        // 反序（纯名字在前、spec 限定在后）⇒ 结论不变：纯名字规则对每个 spec 都命中
        // ⇒ 仍然完全拒绝（表内末胜在 deny 表内不改变结论：任何命中都产出 Deny）。
        let deny3 = vec!["shell".to_string(), "shell(git*)".to_string()];
        assert!(rule_denies_tool(&deny3, "shell"), "纯名字 deny 在前 ⇒ 仍然完全拒绝");
    }

    #[test]
    fn 暴露面通配命中一切() {
        let deny = vec!["*".to_string()];
        assert!(rule_denies_tool(&deny, "shell"), "* ⇒ 完全拒绝");
        assert!(rule_denies_tool(&deny, "anything"), "* ⇒ 完全拒绝");
    }

    #[test]
    fn 执行面与暴露面对同一规则同判() {
        // 同一张 deny 表：纯名字规则在两面都判拒。
        let deny = vec!["shell".to_string()];
        let call = ToolCall {
            tool: "shell",
            spec: "rm -rf /",
        };
        assert!(rule_denies_call(&deny, &call), "执行面：纯名字 deny ⇒ 拒");
        assert!(rule_denies_tool(&deny, call.tool), "暴露面：纯名字 deny ⇒ 完全拒绝");
        // spec 限定的规则：执行面按 spec 判，暴露面不隐藏整个工具。
        let deny2 = vec!["shell(git*)".to_string()];
        let git = ToolCall {
            tool: "shell",
            spec: "git status",
        };
        let ls = ToolCall {
            tool: "shell",
            spec: "ls -la",
        };
        assert!(rule_denies_call(&deny2, &git), "执行面：spec 命中 ⇒ 拒");
        assert!(!rule_denies_call(&deny2, &ls), "执行面：spec 不命中 ⇒ 不由本规则拒");
        assert!(!rule_denies_tool(&deny2, "shell"), "暴露面：spec 限定 ⇒ 不隐藏");
    }

    #[test]
    fn 执行面谓词与求值核同判() {
        // 变异探针：把 `rule_denies_call` 的判据换成「表非空」⇒ 本用例会红
        //（因为空表时求值核不拒，而「表非空」会拒）。
        let deny = vec!["shell".to_string()];
        let call = ToolCall {
            tool: "shell",
            spec: "",
        };
        assert_eq!(
            rule_denies_call(&deny, &call),
            matches!(evaluate_slices(&deny, &[] as &[String], &[] as &[String], &call), Some(Decision::Deny)),
            "两处判据必须一致"
        );
        assert!(!rule_denies_call(&[] as &[String], &call), "空表 ⇒ 不拒");
    }
}
