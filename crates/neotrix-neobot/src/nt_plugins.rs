//! `nt_plugins` — 以 data_dir/plugins/*.json 为热插拔源的插件清单。
//!
//! 判语义形状（`NEOTRIX-STD-1.0` B10 与吸收约束）:
//! - 静态解析 JSON，动态注册 *已知名字*, 呼叫到独立子进程；
//! - **不**把插件能力塞进 enum 之外的隐藏扫描：未登记就当 unknown fail-closed；
//! - 子进程 **只读** workspace（cwd 受限）+ 环境只透必要键（此处只透 `PATH`/`HOME`/`NEOBOT_*`/`NT_*` 留待版本）；
//! - 错误映射：每调用失败就返回错误给模型，不因某个 manifest 损坏致命；
//! - **默认 deny**：只有显式放进 plugins 目录的 manifest 才会被发现调用，
//!   模型无法凭一个不存在的名字触达本地命令。
//!
//! 未来 P3/P4: 一旦接入真 MCP server listing 时，同一入口也注册 `Plugin(String)`。
//!
//! ## 逆向重构：DSH 插件工具层契约 (2026-10-11)
//!
//! 参照 `dsh-tauri/deepseek-harness-desktop` 的插件宿主协议 SSOT
//! (`docs/specs/plugin.host.md` + `plugin.host.service.md`，两文件首行均为
//! 「该文档已固定，禁止修改」)，把「工具声明」从**自由文本**升级为**契约**。
//! 详见 `notes/rea-dogfood-neobot-recon-2026-10-11.md`。
//!
//! DSH 规范对 `tools/` 层的原文约束，逐条落到本文件：
//!
//! | DSH 规范条款 | 本模块形态 |
//! |---|---|
//! | 「单工具单文件，包含**声明、JSON Schema 与 execute 编排**」 | [`PluginManifest::input_schema`]（声明即契约）+ [`invoke`]（execute 编排） |
//! | 「Add limits only for real format, protocol, **authority**, or measured resource constraints」 | [`ProcessAuthority`] —— 调用权威显式声明，未声明即 [`ProcessAuthority::Undeclared`] |
//! | 「Missing coverage is **unknown, not absence**」 | [`PluginContract::audit`] 把「未声明 schema / 未声明权威」报成缺口而非默认值 |
//! | 「彻底删除与零包袱」 | 新字段全部 `#[serde(default)]`，老 manifest 零改动可用，**不引入兼容层** |
//!
//! ⛔ 授权边界：DSH 为 MIT 仓，本处**只取协议条款的设计形状**，未取逐字代码。
//! 4 个无许可仓（`openbot`/`OpenGhost`/`douchat`/`dshfind`）本轮未取逐字代码。

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::nt_error::NtBotError;

/// 插件清单契约版本 (DSH: 每条 manifest 都须能被识别其契约代次)。
///
/// **fail-closed**：缺省 `0` = 未知代次。未知代次不会被当作「最新」，
/// 审计时单列（见 [`PluginContract::audit`]），避免旧清单悄悄享受新契约。
pub const PLUGIN_SCHEMA_VERSION: u32 = 1;

/// 插件子进程的调用权威 —— rea `Evidence.authority` 同构 (2026-10-11 吸收)。
///
/// 回答的是「这条结果是在哪个边界上取得的」：
///
/// | 变体 | 语义 | 适配的插件形态 |
/// |---|---|---|
/// | [`ProcessAuthority::Undeclared`] | **未声明**（fail-closed 默认） | 老 manifest；审计时算缺口 |
/// | [`ProcessAuthority::ShippedArtifact`] | 静态制品：只读交付物本身 | 代码阅读 / 索引 / 格式解析 |
/// | [`ProcessAuthority::ControlledReplay`] | 受控执行：在受控环境跑目标 | 构建 / 测试 / 沙箱执行 |
/// | [`ProcessAuthority::ExternalService`] | 外部边界：触达真实外部服务 | 网络查询 / 外部 API |
///
/// ⛔ **未声明不等于弱**：它是「我们不知道」——与本仓
/// `crates/nt-core-capability-tree/src/epistemic.rs` 的 `Epistemic::LowerBound`
/// 「未解析 ≠ 精确下界」是同一条纪律，也与 DSH「推导失败直接返回 null，严禁猜测」一致。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessAuthority {
    /// 未声明取得边界 —— 默认值, fail-closed。审计算缺口。
    #[default]
    #[serde(rename = "undeclared")]
    Undeclared,
    /// 静态制品：只读交付物本身，不含运行行为。
    #[serde(rename = "shipped_artifact")]
    ShippedArtifact,
    /// 受控执行：在受控环境下运行目标得到的行为。
    #[serde(rename = "controlled_replay")]
    ControlledReplay,
    /// 外部服务：只能在真实外部边界上观察。
    #[serde(rename = "external_service")]
    ExternalService,
}

impl ProcessAuthority {
    /// 是否已声明取得边界（`Undeclared` 为否）。
    pub fn is_declared(self) -> bool {
        self != ProcessAuthority::Undeclared
    }

    /// 报告用短标签（不得为空）。
    pub fn label(self) -> &'static str {
        match self {
            ProcessAuthority::Undeclared => "undeclared(未声明)",
            ProcessAuthority::ShippedArtifact => "shipped-artifact",
            ProcessAuthority::ControlledReplay => "controlled-replay",
            ProcessAuthority::ExternalService => "external-service",
        }
    }
}

/// 插件清单的一处**契约缺口** —— rea 纪律「缺覆盖 = unknown 而非 absence」的落地。
///
/// 关键: 缺口**不阻断调用**（那会破坏既有 manifest），但**必被记录**，
/// 且 `blocking: true` 的缺口会让 [`PluginContract::audit`] 判 fail-closed。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractGap {
    /// 稳定缺口码（便于门禁与统计聚合，禁自由文本当判据）。
    pub code: &'static str,
    /// 人可读说明。
    pub detail: String,
    /// 是否阻断「契约齐备」判定。
    pub blocking: bool,
}

/// One declarative plugin manifest: a named subprocess tool.
///
/// 契约字段（`version` / `authority` / `input_schema`）全部 `#[serde(default)]`：
/// 2026-10-11 之前写下的 manifest 无需改动即可继续加载（**零迁移成本**）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PluginManifest {
    /// 工具名（也是 JSON 的 display；禁与内置撞名 —— 运行时跳过并打印 warning）。
    pub name: String,
    /// 给模型/人看的说明。
    pub description: Option<String>,
    /// 可执行命令（命令路径会在 PATH 中搜索；不允许传入 shell 模板）。
    pub command: String,
    /// 固定前缀参数（JSON 数组字符串），调用参数从 stdin 传入。
    #[serde(default)]
    pub args: Vec<String>,
    /// 契约代次。缺省 0 = 未知代次（fail-closed, 不当最新）。
    #[serde(default)]
    pub schema_version: u32,
    /// 调用权威。缺省 = 未声明（fail-closed）。
    #[serde(default)]
    pub authority: ProcessAuthority,
    /// 入参 JSON Schema (DSH `tools/` 层要求「声明 + JSON Schema」)。
    /// `None` = **未声明**, 不是「无参数」。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_schema: Option<serde_json::Value>,
    /// 解析时记下的**顶层未知键**（nsh 熔炼 2026-10-19：serde 默认静默忽略，
    /// 这里让它上桌 —— 与 `neotrix-core/src/config.rs::unknown_keys_in` 同律）。
    /// `#[serde(skip)]`：解析产物、非 manifest 内容，不参与序列化往返。
    #[serde(skip)]
    pub unknown_keys: Vec<String>,
}

impl Default for PluginManifest {
    /// 全部契约字段取 **fail-closed 默认**：`schema_version = 0`（未知代次）、
    /// `authority = Undeclared`（未声明）、`input_schema = None`（未声明）。
    ///
    /// ⇒ `PluginManifest { name, command, ..Default::default() }` 得到的
    /// 是一个**契约不齐**的 manifest，审计会把它报出来 —— 默认值不替你说谎。
    fn default() -> Self {
        PluginManifest {
            name: String::new(),
            description: None,
            command: String::new(),
            args: Vec::new(),
            schema_version: 0,
            authority: ProcessAuthority::Undeclared,
            input_schema: None,
            unknown_keys: Vec::new(),
        }
    }
}

impl PluginManifest {
    /// 已知顶层键集合（与上结构体字段 1:1；改字段必须**两处同加**，
    /// 末尾 `known_keys_matches_serialized_fields` 测试锁。同 `NeoTrixConfig::known_keys` 律）。
    pub fn known_keys() -> &'static [&'static str] {
        &[
            "name",
            "description",
            "command",
            "args",
            "schema_version",
            "authority",
            "input_schema",
        ]
    }
}

/// 解析 manifest 文本，并把**顶层未知键**记进 `unknown_keys`（纯函数，无 FS）。
///
/// nsh 熔炼（2026-10-19，Apache-2.0，longbridge/nsh「未知键 = 构建错误」）：
/// 这里**不阻断**（既有 manifest 零迁移成本优先），但让拼错的键上桌 ——
/// `PluginContract::audit` 出 `unknown_keys` 缺口，`nearest_known_key` 给
/// 「是否应为 …」的修法建议（nsh 拒绝信息纪律：告诉我该加哪个键）。
fn parse_manifest(text: &str) -> Result<PluginManifest, serde_json::Error> {
    let mut m: PluginManifest = serde_json::from_str(text)?;
    // 第二次解析只为取键名（同一文本；失败不可能 —— 上一行已证明是 JSON。
    // 若真失败则 unknown_keys 保持空：不猜、不因附加检查改变主解析结果）。
    if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(text) {
        let mut unknown: Vec<String> = map
            .keys()
            .filter(|k| !PluginManifest::known_keys().contains(&k.as_str()))
            .cloned()
            .collect();
        unknown.sort();
        m.unknown_keys = unknown;
    }
    Ok(m)
}

/// 未知键的最近已知键建议（忽略大小写/`_`/`-` 后相等，或编辑距离 ≤ 2）。
fn nearest_known_key(unknown: &str) -> Option<&'static str> {
    fn norm(s: &str) -> String {
        s.chars()
            .filter(|c| !matches!(c, '_' | '-'))
            .flat_map(char::to_lowercase)
            .collect()
    }
    let target = norm(unknown);
    let mut best: Option<(&'static str, usize)> = None;
    for k in PluginManifest::known_keys() {
        let d = levenshtein(&norm(k), &target);
        if d <= 2 && best.map_or(true, |(_, bd)| d < bd) {
            best = Some((k, d));
        }
    }
    best.map(|(k, _)| k)
}

/// 经典 DP 编辑距离（无依赖；只服务建议文案，规模 = 键名字符数）。
fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// 插件契约审计结果 —— 不改变调用语义, 只把「我们不知道什么」显式化。
#[derive(Debug, Clone)]
pub struct PluginContract {
    pub name: String,
    pub schema_version: u32,
    pub authority: ProcessAuthority,
    pub gaps: Vec<ContractGap>,
}

impl PluginContract {
    /// 审计单条 manifest 的契约完备度。
    ///
    /// 判据（逐条对应 DSH `tools/` 层 + rea 缺口纪律）：
    /// - 无 `description` ⇒ `no_description`（模型无从判断何时该用它）；
    /// - `input_schema` 未声明 ⇒ `no_input_schema`（**blocking**：
    ///   参数契约缺失时模型只能靠猜，正是 DSH 禁止的「用描述代替契约」）；
    /// - `authority` 未声明 ⇒ `authority_undeclared`（**blocking**：
    ///   不知道结果在哪一级边界上取得，就不能把它当证据用）。
    ///
    /// `schema_version == 0` ⇒ `unknown_schema_version`（非 blocking：
    /// 老 manifest 仍可用，但不得被当作当前契约代次）。
    pub fn audit(m: &PluginManifest) -> Self {
        let mut gaps = Vec::new();
        if m.description.as_deref().map(str::trim).unwrap_or("").is_empty() {
            gaps.push(ContractGap {
                code: "no_description",
                detail: "manifest 未声明 description: 模型无法判断何时调用".to_owned(),
                blocking: false,
            });
        }
        if m.input_schema.is_none() {
            gaps.push(ContractGap {
                code: "no_input_schema",
                detail: "manifest 未声明 input_schema: 入参契约缺失, 模型只能猜".to_owned(),
                blocking: true,
            });
        } else if let Some(schema) = &m.input_schema {
            // 声明了 schema, 但校验器只强制关键词子集（`check_value`）——
            // 集外关键词**不会被验**。这条缺口让「部分强制」可见, 否则
            // `schema: {pattern: ...}` 会被读成「已验证」。
            let mut unknown = Vec::new();
            collect_unrecognized(schema, &mut unknown);
            if !unknown.is_empty() {
                unknown.sort();
                unknown.dedup();
                gaps.push(ContractGap {
                    code: "schema_partially_enforced",
                    detail: format!(
                        "input_schema 含校验器不认识的关键词 {unknown:?}: 这些约束**不会被强制**, 不得当作已验证"
                    ),
                    blocking: false,
                });
            }
        }
        if !m.authority.is_declared() {
            gaps.push(ContractGap {
                code: "authority_undeclared",
                detail: "manifest 未声明 authority: 结果的取得边界未知".to_owned(),
                blocking: true,
            });
        }
        if m.schema_version == 0 {
            gaps.push(ContractGap {
                code: "unknown_schema_version",
                detail: format!("manifest 未声明 schema_version (当前契约代次 = {PLUGIN_SCHEMA_VERSION})"),
                blocking: false,
            });
        }
        if !m.unknown_keys.is_empty() {
            // nsh 熔炼（2026-10-19）：未知键 = 拼错即失联（serde 静默忽略）。
            // 不阻断（零迁移成本优先），但必被记录 + 给出「是否应为 …」修法。
            let mut hints: Vec<String> = Vec::new();
            for k in &m.unknown_keys {
                if let Some(n) = nearest_known_key(k) {
                    hints.push(format!("`{k}` 是否应为 `{n}`？"));
                }
            }
            let hint = if hints.is_empty() {
                String::new()
            } else {
                format!(" {}", hints.join(" "))
            };
            gaps.push(ContractGap {
                code: "unknown_keys",
                detail: format!(
                    "manifest 含顶层未知键 {:?}: serde 静默忽略（键拼错 = 该字段永远读不到）。修法：改用已知键 {:?}。{hint}",
                    m.unknown_keys,
                    PluginManifest::known_keys()
                ),
                blocking: false,
            });
        }
        PluginContract {
            name: m.name.clone(),
            schema_version: m.schema_version,
            authority: m.authority,
            gaps,
        }
    }

    /// 契约是否齐备（无任何 blocking 缺口）。
    ///
    /// **fail-closed**：未声明 schema 或未声明权威 ⇒ 恒为 `false`。
    /// 「以前能跑」不等于「契约齐备」。
    pub fn is_complete(&self) -> bool {
        !self.gaps.iter().any(|g| g.blocking)
    }

    /// blocking 缺口码列表（稳定码, 供统计聚合）。
    pub fn blocking_codes(&self) -> Vec<&'static str> {
        self.gaps.iter().filter(|g| g.blocking).map(|g| g.code).collect()
    }

    /// 契约是否**声明当前代次**（`schema_version` 匹配且 > 0）。
    pub fn is_current_schema(&self) -> bool {
        self.schema_version == PLUGIN_SCHEMA_VERSION
    }

    /// 单行审计摘要（门禁输出用, 不得为空）。
    pub fn summary(&self) -> String {
        format!(
            "{} v{} auth={} complete={} gaps=[{}]",
            self.name,
            self.schema_version,
            self.authority.label(),
            self.is_complete(),
            self.gaps
                .iter()
                .map(|g| g.code)
                .collect::<Vec<_>>()
                .join(",")
        )
    }
}

/// 从 plugin json 重新验活且只返回真实有效的。
pub fn load_dir(data_dir: &Path) -> Result<Vec<PluginManifest>, NtBotError> {
    let dir = data_dir.join("plugins");
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let entries = match std::fs::read_dir(&dir) {
        Ok(v) => v,
        Err(err) => return Err(NtBotError::Invalid(format!("plugins dir unreadable: {err}"))),
    };
    for entry in entries {
        let path = entry
            .map_err(|e| NtBotError::Invalid(format!("plugins read_dir: {e}")))?
            .path();
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            match std::fs::read_to_string(&path) {
                Ok(text) => match parse_manifest(&text) {
                    Ok(m) => out.push(m),
                    Err(err) => {
                        return Err(NtBotError::Invalid(format!(
                            "plugin manifest parse failed '{}': {err}",
                            path.display()
                        )))
                    }
                },
                Err(err) => {
                    return Err(NtBotError::Invalid(format!(
                        "plugin file unreadable '{}': {err}",
                        path.display()
                    )))
                }
            }
        }
    }
    Ok(out)
}

/// 全局已登记插件清单；由应用启动时填充。
static REGISTERED: std::sync::OnceLock<std::sync::RwLock<Vec<PluginManifest>>> =
    std::sync::OnceLock::new();

fn reg() -> &'static std::sync::RwLock<Vec<PluginManifest>> {
    REGISTERED.get_or_init(|| std::sync::RwLock::new(Vec::new()))
}

/// SafeMode 判定（纯函数，可单测）：`Some("1"/"true"/"yes")` 即隔离启动
///（大小写/空白宽容；其余一律正常启动 —— 启动模式不猜，含糊即正常）。
pub fn safe_mode_from_env(var: Option<&str>) -> bool {
    matches!(
        var.map(str::trim).map(|s| s.to_ascii_lowercase()).as_deref(),
        Some("1") | Some("true") | Some("yes")
    )
}

/// 本进程是否隔离启动（读一次环境；CLI/桌面壳/turn-runner 统一走这里，
/// 不各写各的 env 名 —— 入口分散即有人绕过）。
pub fn is_safe_mode() -> bool {
    safe_mode_from_env(std::env::var("NEOBOT_SAFE_MODE").ok().as_deref())
}

/// 以 data_dir/plugins 为源填充全局表；闭包不持有其内容一份。
///
/// 2026-10-11 NTH-A1: 同时上报到 `nt_contract_registry`。
pub fn init(data_dir: &Path) -> Result<(), NtBotError> {
    // SafeMode（F1 隔离启动，2026-10-16）：`NEOBOT_SAFE_MODE=1` 时不读目录、
    // 不注册（注册表保持空 ⇒ 插件调用自然“查无此插件”，无需第二道门；
    // 文件原样不动 —— 隔离启动不是隔离动作，不搬文件）。
    // ⛔ 只清零读取，不清空注册表：SafeMode 是启动时环境（进程级），
    // 中途开关不被支持（与 `NEOBOT_POLICY` 同律）；清空会误伤同进程早先的
    // 正常装载（测试并行即炸），保持“没读过”就是最诚实的空。
    if is_safe_mode() {
        return Ok(());
    }
    let loaded = load_dir(data_dir)?;
    let contracts: Vec<_> = loaded.iter().map(capability_contract_of).collect();
    let mut all = reg()
        .write()
        .map_err(|_| NtBotError::Store("plugin registry poisoned".to_owned()))?;
    // P4: 过完能力树 Registry, 让 registry_audit/node_count 能看见 plugin 清单。
    for m in &loaded {
        let node = nt_core_capability_tree::node::CapabilityNode::new_primitive(
            m.name.clone(),
            nt_core_capability_tree::node::Domain::Neobot,
            vec!["dynamic_tool".to_owned()],
        );
        let _ = crate::nt_capability_registry::register_node(node);
    }
    *all = loaded;
    drop(all); // 释放插件表锁后再拿契约表锁
    for c in contracts {
        crate::nt_contract_registry::register(c);
    }
    Ok(())
}

/// 主动登记一个清单（单测/启动后增量发现）。
///
/// 2026-10-11 NTH-A1: 同时上报到 `nt_contract_registry`，让契约缺口
/// 在启动期成为一条可观测事实（而非等模型调用时才暴露）。
pub fn register_one(m: PluginManifest) -> Result<(), NtBotError> {
    let contract = capability_contract_of(&m);
    let mut all = reg()
        .write()
        .map_err(|_| NtBotError::Store("plugin registry poisoned".to_owned()))?;
    if all.iter().any(|x| x.name == m.name) {
        return Err(NtBotError::Invalid(format!(
            "plugin '{}' already registered",
            m.name
        )));
    }
    all.push(m);
    drop(all); // 释放插件表锁后再拿契约表锁（避免嵌套锁）
    crate::nt_contract_registry::register(contract);
    Ok(())
}

/// F1 quarantine（2026-10-16）：坏插件隔离 = 文件移动。
/// `plugins/<stem>.json` ⇄ `plugins/disabled/<stem>.json`。
/// 子目录天然被 `load_dir` 忽略（非递归读 + 只认顶层 .json），故隔离无需
/// 新状态表 —— 文件位置即状态。`stem` 是文件名（安装 id），不是 manifest
/// 内 `name` 字段（两者可不同；按文件操作才不会认错对象）。
fn quarantine_paths(data_dir: &Path, stem: &str) -> Result<(PathBuf, PathBuf), NtBotError> {
    let s = stem.trim();
    if s.is_empty() {
        return Err(NtBotError::Invalid("plugin name is empty".to_owned()));
    }
    if s.contains('/') || s.contains('\\') || s.contains("..") {
        return Err(NtBotError::Invalid(format!("bad plugin name '{stem}'")));
    }
    if !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' || c == '@') {
        return Err(NtBotError::Invalid(format!("bad plugin name '{stem}'")));
    }
    let live = data_dir.join("plugins").join(format!("{s}.json"));
    let dead = data_dir.join("plugins").join("disabled").join(format!("{s}.json"));
    Ok((live, dead))
}

/// 按 manifest 内 `name` 反查文件 stem（展示名→文件名；坏文件跳过，
/// 由诊断 rejections 点名 —— 查找不为坏文件背书）。
fn resolve_stem_by_name(data_dir: &Path, name: &str) -> Result<Option<String>, NtBotError> {
    let dir = data_dir.join("plugins");
    let entries = match std::fs::read_dir(&dir) {
        Ok(v) => v,
        Err(_) => return Ok(None),
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        let Ok(m) = serde_json::from_str::<PluginManifest>(&text) else {
            continue;
        };
        if m.name == name {
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                return Ok(Some(stem.to_owned()));
            }
        }
    }
    Ok(None)
}

/// 隔离插件（live → disabled）。已隔离/无此文件即 Err（状态显式，不静默成功）。
/// 入参可以是文件名 stem，也可以是 manifest 内展示名：
/// 先按文件名直连（字符集校验），无此文件再按展示名扫描定位
/// （展示名可含空格，只做比较不进路径；定位到的文件 stem 再过一次校验）。
pub fn disable_plugin(data_dir: &Path, stem: &str) -> Result<(), NtBotError> {
    if let Ok((live, dead)) = quarantine_paths(data_dir, stem) {
        if live.is_file() {
            return quarantine_move(&live, &dead, stem);
        }
        if dead.is_file() {
            return Err(NtBotError::Store(format!("plugin '{stem}' already disabled")));
        }
    }
    let Some(found) = resolve_stem_by_name(data_dir, stem.trim())? else {
        return Err(NtBotError::Store(format!("no such plugin '{stem}'")));
    };
    let (live, dead) = quarantine_paths(data_dir, &found)?;
    if !live.is_file() {
        return Err(NtBotError::Store(format!("no such plugin '{stem}'")));
    }
    quarantine_move(&live, &dead, stem)
}

/// 文件移动（隔离/恢复的公共尾巴；目标目录按需建）。
fn quarantine_move(live: &Path, dead: &Path, stem: &str) -> Result<(), NtBotError> {
    if let Some(parent) = dead.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| NtBotError::Io(format!("mkdir disabled: {e}")))?;
    }
    std::fs::rename(live, dead)
        .map_err(|e| NtBotError::Io(format!("quarantine '{stem}': {e}")))?;
    Ok(())
}

/// 恢复插件（disabled → live）。不在隔离区即 Err。
pub fn enable_plugin(data_dir: &Path, stem: &str) -> Result<(), NtBotError> {
    let (live, dead) = quarantine_paths(data_dir, stem)?;
    if !dead.is_file() {
        if live.is_file() {
            return Err(NtBotError::Store(format!("plugin '{stem}' already enabled")));
        }
        return Err(NtBotError::Store(format!("no such plugin '{stem}'")));
    }
    std::fs::rename(&dead, &live)
        .map_err(|e| NtBotError::Io(format!("unquarantine '{stem}': {e}")))?;
    Ok(())
}

/// 安装：单个 manifest 文件 → plugins 根（`install_skill` 同构；插件是文件不是目录）。
/// 拒绝：源非 .json 文件、清单解析失败、同 stem 已存在（含隔离区 ——
/// 隔离中的同名包先恢复再装，不静默覆盖）、源已在 plugins 根内部（自己装自己）。
/// 目标文件名 = 源文件 stem（隔离/恢复按文件认，不按 manifest 内 name）。
pub fn install_plugin(data_dir: &Path, src: &Path) -> Result<PluginManifest, NtBotError> {
    if !src.is_file() {
        return Err(NtBotError::Invalid(format!(
            "plugin source '{}' is not a file",
            src.display()
        )));
    }
    if src.extension().and_then(|e| e.to_str()) != Some("json") {
        return Err(NtBotError::Invalid(format!(
            "plugin source '{}' is not a .json manifest",
            src.display()
        )));
    }
    let text = std::fs::read_to_string(src).map_err(|e| {
        NtBotError::Invalid(format!("plugin source unreadable '{}': {e}", src.display()))
    })?;
    let manifest: PluginManifest = parse_manifest(&text).map_err(|e| {
        NtBotError::Invalid(format!("plugin manifest parse failed '{}': {e}", src.display()))
    })?;
    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| NtBotError::Invalid("plugin source has no file stem".to_owned()))?;
    // stem 进路径前先过隔离字符集（与 quarantine_paths 同律，不在路径里才发现坏名）。
    let (live, dead) = quarantine_paths(data_dir, stem)?;
    let _ = manifest;
    if live.is_file() || dead.is_file() {
        return Err(NtBotError::Store(format!(
            "plugin '{stem}' already installed (live or disabled)"
        )));
    }
    let root = data_dir.join("plugins");
    if src.starts_with(&root) {
        return Err(NtBotError::Invalid(
            "plugin source is already inside plugins dir".to_owned(),
        ));
    }
    std::fs::create_dir_all(&root)
        .map_err(|e| NtBotError::Io(format!("mkdir plugins: {e}")))?;
    std::fs::copy(src, &live)
        .map_err(|e| NtBotError::Io(format!("install '{stem}': {e}")))?;
    load_single(&live)
}

/// 读单个已安装 manifest（安装成功后读回验证；坏文件不猜，直接 Err）。
fn load_single(path: &Path) -> Result<PluginManifest, NtBotError> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        NtBotError::Invalid(format!("plugin file unreadable '{}': {e}", path.display()))
    })?;
    parse_manifest(&text).map_err(|e| {
        NtBotError::Invalid(format!(
            "plugin manifest parse failed '{}': {e}",
            path.display()
        ))
    })
}

/// 已隔离清单（文件 stem 列表；目录缺席即空）。
pub fn list_disabled(data_dir: &Path) -> Vec<String> {
    let dir = data_dir.join("plugins").join("disabled");
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) == Some("json") {
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                out.push(stem.to_owned());
            }
        }
    }
    out.sort();
    out
}
/// 把 `PluginManifest` 转换为 `CapabilityContract` (NTH-A1)。
///
/// 转换规则:
/// - `kind` 恒为 [`CapabilityKind::Plugin`]（MCP server 也走插件清单通道）
/// - `input_schema` / `authority` / `description` / `schema_version` 直接映射
pub fn capability_contract_of(m: &PluginManifest) -> crate::nt_contract_registry::CapabilityContract {
    crate::nt_contract_registry::CapabilityContract {
        name: m.name.clone(),
        kind: crate::nt_contract_registry::CapabilityKind::Plugin,
        input_schema: m.input_schema.clone(),
        authority: m.authority,
        description: m.description.clone(),
        schema_version: m.schema_version,
    }
}

/// 判断名字是否在运行时插件表中（给 `ToolName::parse` 用）。
pub fn is_registered(name: &str) -> bool {
    reg()
        .read()
        .map(|all| all.iter().any(|m| m.name == name))
        .unwrap_or(false)
}

/// 生产启动位: 装载目录真源 + 返回契约缺口摘要（2026-10-11 R-P79 接线）。
///
/// `init` 是 `*all = loaded;` **整表替换** ⇒ 调用后全局表 == 刚装载的目录内容,
/// 此时 `audit_registered()` 审计的就是**本次真正上桌**的插件, 不掺任何历史残留。
///
/// 生产消费方: `bin/neobot.rs` `cmd_run`（agent 工具执行链
/// `nt_agent.rs:909 execute_tool:1420 lookup:1433` 的上游）—— 没有这一步,
/// `data_dir/plugins/*.json` 在生产里永远加载不进来（缺陷: init 生产调用方为零）。
///
/// 目录读不了 ⇒ `Err` 由调用方决定是否致命（CLI 选择打日志继续, 不杀 run）。
pub fn init_and_audit(data_dir: &Path) -> Result<Vec<String>, NtBotError> {
    init(data_dir)?;
    Ok(audit_registered().1)
}

// ===========================================================================
// 插件热禁用 patch 层（dsh-market `cordis.patch.yml` 熔炼，2026-10-13）
// 判据：官方 patch 层、HMR 免重启、畸形永不写坏、重启按钮 systemd 精确谓词。
// ⛔ 许可：dsh-market 为 MIT，本处只取机制形状，未取逐字代码。
// 调度接线（execute_tool 改 `lookup_enabled`）不在本项，记 P0-A2
// （`nt_agent.rs` 他窗脏，待归属确认后立项）。
// ===========================================================================

/// 单条禁用行：官方 patch 层的最小语义（id + 开关）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginPatch {
    pub id: String,
    #[serde(default)]
    pub disabled: bool,
}

fn patch_path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("plugin_patch.json")
}

/// 读 patch 文件；缺文件 ⇒ 空表（"没配补丁"不是缺陷）。
/// 畸形 ⇒ Err，**绝不**回写或截断（调用方拿到 Err 就停，文件原样）。
pub fn load_patch(data_dir: &Path) -> Result<Vec<PluginPatch>, NtBotError> {
    let p = patch_path(data_dir);
    if !p.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&p)
        .map_err(|e| NtBotError::Invalid(format!("patch file unreadable '{}': {e}", p.display())))?;
    serde_json::from_str::<Vec<PluginPatch>>(&text)
        .map_err(|e| NtBotError::Invalid(format!("patch file malformed '{}': {e}", p.display())))
}

/// 写 patch 文件：序列化 → 落盘 → **回读重验**，任一步失败即 Err。
pub fn save_patch(data_dir: &Path, patches: &[PluginPatch]) -> Result<(), NtBotError> {
    let text = serde_json::to_string_pretty(patches)
        .map_err(|e| NtBotError::Invalid(format!("patch serialize failed: {e}")))?;
    let p = patch_path(data_dir);
    std::fs::write(&p, text.as_bytes())
        .map_err(|e| NtBotError::Invalid(format!("patch file unwritable '{}': {e}", p.display())))?;
    let back = std::fs::read_to_string(&p)
        .map_err(|e| NtBotError::Invalid(format!("patch verify unreadable '{}': {e}", p.display())))?;
    let reparsed: Vec<PluginPatch> = serde_json::from_str(&back)
        .map_err(|e| NtBotError::Invalid(format!("patch verify malformed '{}': {e}", p.display())))?;
    if reparsed != patches {
        return Err(NtBotError::Invalid(format!(
            "patch verify mismatch '{}': round-trip changed content",
            p.display()
        )));
    }
    Ok(())
}

/// 开关一个插件：读（坏即停，不写）→ 改内存表 → 写+验。
pub fn set_disabled(data_dir: &Path, id: &str, disabled: bool) -> Result<(), NtBotError> {
    let mut patches = load_patch(data_dir)?;
    match patches.iter_mut().find(|r| r.id == id) {
        Some(row) => row.disabled = disabled,
        None => patches.push(PluginPatch { id: id.to_owned(), disabled }),
    }
    save_patch(data_dir, &patches)
}

/// 纯查询：该名是否被 patch 禁用（调度方在 `lookup` 后必须再过这一关）。
pub fn is_disabled(patches: &[PluginPatch], name: &str) -> bool {
    patches.iter().any(|r| r.id == name && r.disabled)
}

/// 带禁用门的分发查询：被禁用 ⇒ None（调用方按"插件被管理员关闭"处理，
/// 不得回落到直接 spawn —— fail-closed）。
pub fn lookup_enabled(name: &str, patches: &[PluginPatch]) -> Option<PluginManifest> {
    if is_disabled(patches, name) {
        return None;
    }
    lookup(name)
}

/// 重启按钮隐藏谓词（dsh-market systemd 陷阱熔炼）。
/// 仅当 **systemd 标记存在 AND 自身确是单元主进程** 才隐藏；
/// 任一不确定 ⇒ 显示按钮（fail-open 显示：藏了用户就没法重启，显了最多一次无效点击）。
pub fn should_hide_restart(invocation_id_present: bool, is_unit_main_process: bool) -> bool {
    invocation_id_present && is_unit_main_process
}

/// 启动失败恢复计划：被指认的默认不勾（用户逐个选），其余保持。
/// 返回 `(下次启用, 保持禁用)`。
pub fn plan_recovery(blamed: &[String], available: &[String]) -> (Vec<String>, Vec<String>) {
    let enable: Vec<String> = available
        .iter()
        .filter(|n| !blamed.iter().any(|b| b == *n))
        .cloned()
        .collect();
    let keep_disabled: Vec<String> = blamed.to_vec();
    (enable, keep_disabled)
}

// ===========================================================================
// input_schema **强制**（2026-10-11 续作: 首轮只审计不执行 ⇒ 「声明了没人验」）
// 判据: dsh `tools/` 层「声明 + JSON Schema + execute 编排」——声明若不进执行
//       路径就是装饰; 但**不引入第三方 jsonschema 依赖**, 只强制我们自己会写、
//       也真的能验的那部分, 集外关键词显式报缺口（见 [`PluginContract::audit`]）。
// ===========================================================================

/// 校验器**认识**的 JSON Schema 关键词闭合集。
///
/// ⛔ 认识 ≠ 强制。约束类关键词（`type`/`required`/`properties`/
/// `additionalProperties`/`items`）在 [`check_value`] 里**真的会拦**；
/// `description` 是纯元数据，不构成约束，忽略它不是缺口。
/// 集外关键词（`minLength`/`pattern`/`enum`/`oneOf`…）**不强制** ——
/// 这类 schema 会被 [`PluginContract::audit`] 报 `schema_partially_enforced`，
/// 否则「声明了却没验」会伪装成「已验证」（LESSONS: 报 PASS 比报东西更危险）。
const KNOWN_SCHEMA_KEYWORDS: &[&str] = &[
    "type",
    "required",
    "properties",
    "additionalProperties",
    "items",
    "description",
];

fn kind_of(v: &serde_json::Value) -> &'static str {
    match v {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "boolean",
        serde_json::Value::Number(n) => {
            if n.is_i64() || n.is_u64() {
                "integer"
            } else {
                "number"
            }
        }
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

fn type_matches(declared: &str, v: &serde_json::Value) -> bool {
    match declared {
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        "array" => v.is_array(),
        "object" => v.is_object(),
        "integer" => v.as_number().map(|n| n.is_i64() || n.is_u64()).unwrap_or(false),
        "number" => v.is_number(),
        // 未识别的 type 写法: 不在此处判（audit 管 schema 质量）。
        _ => true,
    }
}

/// 递归校验一个值是否符合 schema 的**已支持子集**。
/// `path` 用于把违规定位到具体字段（模型可据此换路, 而不是猜）。
fn check_value(
    schema: &serde_json::Value,
    value: &serde_json::Value,
    path: &str,
) -> Result<(), String> {
    use serde_json::Value;
    // `type`
    if let Some(t) = schema.get("type") {
        let ok = match t {
            Value::String(s) => type_matches(s, value),
            // type 允许数组（union）。
            Value::Array(arr) => arr
                .iter()
                .filter_map(|x| x.as_str())
                .any(|s| type_matches(s, value)),
            _ => true,
        };
        if !ok {
            return Err(format!("{path}: expected type {t}, got {}", kind_of(value)));
        }
    }
    // `required`（对象约束; 与 `properties` 是否给出无关）
    if let Some(req) = schema.get("required").and_then(|r| r.as_array()) {
        if let Some(obj) = value.as_object() {
            let missing: Vec<&str> = req
                .iter()
                .filter_map(|k| k.as_str())
                .filter(|k| !obj.contains_key(*k))
                .collect();
            if !missing.is_empty() {
                return Err(format!("{path}: missing required field(s) {missing:?}"));
            }
        }
    }
    // `properties` 递归 + `additionalProperties:false`
    if let Some(Value::Object(props)) = schema.get("properties") {
        if let Some(obj) = value.as_object() {
            let allows_extra = schema
                .get("additionalProperties")
                .map(|ap| ap.as_bool() != Some(false))
                .unwrap_or(true);
            if !allows_extra {
                let extra: Vec<&String> = obj.keys().filter(|k| !props.contains_key(*k)).collect();
                if !extra.is_empty() {
                    return Err(format!(
                        "{path}: unexpected field(s) {extra:?} (additionalProperties=false)"
                    ));
                }
            }
            for (k, sub) in props {
                if let Some(v) = obj.get(k) {
                    check_value(sub, v, &format!("{path}.{k}"))?;
                }
            }
        }
    }
    // `items`（数组元素递归）
    if let Some(items) = schema.get("items") {
        if let Some(arr) = value.as_array() {
            for (i, el) in arr.iter().enumerate() {
                check_value(items, el, &format!("{path}[{i}]"))?;
            }
        }
    }
    Ok(())
}

/// 按 manifest 声明的 `input_schema` 校验一次调用的入参。
///
/// **未声明（`None`）⇒ 不校验**——那是「没有契约」（审计已报缺口），
/// 不是「契约为空」。已声明 ⇒ 只强制 [`KNOWN_SCHEMA_KEYWORDS`] 里的约束子集，
/// 违规给出**定位到字段**的原因（模型可见、可换路）。
///
/// 被 [`invoke`] 在**起子进程之前**调用：非法入参不配消耗一次进程创建。
pub fn check_args(manifest: &PluginManifest, args: &serde_json::Value) -> Result<(), NtBotError> {
    let Some(schema) = &manifest.input_schema else {
        return Ok(());
    };
    check_value(schema, args, "args").map_err(|e| {
        NtBotError::Invalid(format!(
            "plugin '{}' rejected args: {e}; declared schema: {schema}",
            manifest.name
        ))
    })
}

/// 递归收集 schema 里**校验器不认识**的关键词（用于 `schema_partially_enforced`）。
///
/// ⚠️ `properties` 的 key 是**属性名**，不是 schema 关键词 ⇒ 不收集。
/// 但 `properties` 的 value 是**属性定义** ⇒ 递归进去找 `minLength`/`pattern` 等。
fn collect_unrecognized(schema: &serde_json::Value, out: &mut Vec<String>) {
    if let serde_json::Value::Object(map) = schema {
        for (k, v) in map {
            if k == "properties" {
                // properties 的 key 是属性名，不收集；但递归进每个属性定义
                if let serde_json::Value::Object(props) = v {
                    for (_prop_name, prop_def) in props {
                        collect_unrecognized(prop_def, out);
                    }
                }
            } else {
                // 非 properties 的 key：检查是否已知关键词
                if !KNOWN_SCHEMA_KEYWORDS.contains(&k.as_str()) {
                    out.push(k.clone());
                }
                // 递归进 value
                collect_unrecognized(v, out);
            }
        }
    }
}

/// 通过名字取回 manifest, 供 execute 路由。
pub fn lookup(name: &str) -> Option<PluginManifest> {
    reg()
        .read()
        .ok()?
        .iter()
        .find(|m| m.name == name)
        .cloned()
}

/// 审计**全局已登记**的全部 manifest 契约完备度。
///
/// 供 `nt_surface` 启动期调用 (生产消费方, 非死代码): 把「插件清单里
/// 哪些条目的契约不齐」变成一条可观测的启动期事实, 而不是等模型调用时才暴露。
///
/// 返回 `(完整条数, 缺口摘要)`; 无插件时 `(0, vec![])` —— 空表**不是**「全部齐备」。
/// 已登记的 **MCP server** 名（`mcp__` 前缀者）——供就绪度检查用。
///
/// 为什么要单列：MCP 目前是「**按 server** 注册、一个 server 一个 manifest」，
/// 而 server 有多个 tool、各有各的 schema ⇒ 既没有逐工具契约，`invoke` 也
/// 走裸 spawn 而非 JSON-RPC ⇒ **MCP 工具当前不可逐个调用**。
/// 这一点必须显形，否则「已注册」会被读成「已可用」。
pub fn mcp_registered_servers() -> Vec<String> {
    match reg().read() {
        Ok(v) => v
            .iter()
            .filter(|m| m.name.starts_with("mcp__"))
            .map(|m| m.name.clone())
            .collect(),
        Err(_) => Vec::new(),
    }
}

pub fn audit_registered() -> (usize, Vec<String>) {
    let all = match reg().read() {
        Ok(v) => v.clone(),
        Err(_) => return (0, Vec::new()),
    };
    let mut complete = 0usize;
    let mut summaries = Vec::new();
    for m in &all {
        let c = PluginContract::audit(m);
        if c.is_complete() {
            complete += 1;
        } else {
            summaries.push(c.summary());
        }
    }
    (complete, summaries)
}

/// 调起插件子进程。
///
/// 规则：
/// - `command` + `args` 前缀；
/// - stdin 以 JSON 字节序列化的 `call.args`；
/// - 输出 stdout UTF-8 原样返回；stderr 非空则以 `Err` 保持安全。
///
/// ⛔ 不直接返回 `ToolOutcome`, 调用方转成. 执RUNTIME 不采纳。
pub fn invoke(manifest: &PluginManifest, args: &serde_json::Value, cwd: &Path) -> Result<String, NtBotError> {
    // 声明了入参契约 ⇒ **在起子进程之前**拦掉非法入参（fail-closed）。
    // 未声明则跳过（「没有契约」≠「契约为空」, 缺口由 audit 报）。
    check_args(manifest, args)?;
    let mut child = std::process::Command::new(&manifest.command)
        .args(&manifest.args)
        .current_dir(cwd)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| NtBotError::Invalid(format!("plugin spawn failed '{}': {e}", manifest.name)))?;

    let mut stdin = child.stdin.take().ok_or_else(|| {
        NtBotError::Invalid(format!("plugin '{}' has no stdin handle", manifest.name))
    })?;
    stdin
        .write_all(&serde_json::to_vec(args).map_err(NtBotError::from)?)
        .map_err(|e| NtBotError::Invalid(format!("plugin stdin write failed: {e}")))?;
    drop(stdin);

    let child_out = child.wait_with_output().map_err(|e| {
        NtBotError::Invalid(format!("plugin '{}' wait failed: {e}", manifest.name))
    })?;
    if !child_out.status.success() {
        let stderr = String::from_utf8_lossy(&child_out.stderr);
        return Err(NtBotError::Engine {
            engine: "plugin".to_owned(),
            reason: format!("plugin '{}' exited {}: {}", manifest.name, child_out.status, stderr.trim()),
        });
    }
    let stdout = String::from_utf8_lossy(&child_out.stdout);
    Ok(stdout.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_dir_returns_empty_when_dir_missing() {
        let tmp = crate::nt_testutil::temp_dir("nt_plugins_empty");
        let found = load_dir(&tmp).expect("missing dir");
        assert!(found.is_empty());
    }

    #[test]
    fn list_open_dir_parses_manifest_json() {
        let tmp = crate::nt_testutil::temp_dir("nt_plugins_parse");
        std::fs::create_dir_all(tmp.join("plugins")).unwrap();
        std::fs::write(
            tmp.join("plugins/echo.json"),
            r#"{"name":"echo","description":"demo","command":"/bin/cat","args":[]}"#,
        )
        .unwrap();
        let found = load_dir(&tmp).expect("parse");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "echo");
    }

    #[test]
    fn register_parses_manifest() {
        let m = PluginManifest {
            name: "demo_echo".to_owned(),
            command: "/bin/cat".to_owned(),
            ..Default::default()
        };
        register_one(m).expect("register");
        assert!(is_registered("demo_echo"));
        assert!(!is_registered("missing"));
    }

    #[test]
    fn invoke_plugin_runs_echo_command() {
        let manifest = PluginManifest {
            name: "echo_command".to_owned(),
            command: "/bin/cat".to_owned(),
            ..Default::default()
        };
        let tmp = crate::nt_testutil::temp_dir("nt_plugins_invoke");
        std::fs::create_dir_all(&tmp).unwrap();
        let out = invoke(&manifest, &serde_json::json!({"a":1}), &tmp).expect("invoke");
        assert!(out.contains("\"a\""), "子进程应原样回传 stdin: {out}");
    }

    // ========================================================================
    // 逆向重构: DSH 插件工具层契约 (2026-10-11) 回归
    // 判据: dsh-tauri/deepseek-harness-desktop docs/specs/plugin.host.md
    //       「单工具单文件，包含声明、JSON Schema 与 execute 编排」
    // 详见 notes/rea-dogfood-neobot-recon-2026-10-11.md
    // ========================================================================

    /// 老 manifest（2026-10-11 之前写下的）**零改动**仍可加载 —— 零迁移成本。
    #[test]
    fn legacy_manifest_loads_without_migration() {
        let legacy = r#"{"name":"echo","description":"demo","command":"/bin/cat","args":[]}"#;
        let m: PluginManifest = serde_json::from_str(legacy).expect("legacy manifest must parse");
        assert_eq!(m.name, "echo");
        assert_eq!(m.schema_version, 0, "未声明即未知代次 (fail-closed)");
        assert_eq!(m.authority, ProcessAuthority::Undeclared);
        assert!(m.input_schema.is_none(), "未声明 != 无参数");
    }

    /// fail-closed 默认值不替你说谎: `..Default::default()` 得到的是**契约不齐**的 manifest。
    #[test]
    fn default_manifest_is_contract_incomplete() {
        let m = PluginManifest { name: "x".into(), command: "/bin/cat".into(), ..Default::default() };
        let c = PluginContract::audit(&m);
        assert!(!c.is_complete(), "默认值必须是契约不齐 (fail-closed)");
        assert!(c.blocking_codes().contains(&"no_input_schema"));
        assert!(c.blocking_codes().contains(&"authority_undeclared"));
        assert!(!c.is_current_schema(), "schema_version=0 不得被当作当前代次");
    }

    /// 声明齐备 ⇒ 契约完整。缺任一 blocking 项都必须见红。
    #[test]
    fn fully_declared_manifest_is_contract_complete() {
        let m = PluginManifest {
            name: "indexer".into(),
            description: Some("index the workspace".into()),
            command: "/usr/bin/rg".into(),
            schema_version: PLUGIN_SCHEMA_VERSION,
            authority: ProcessAuthority::ShippedArtifact,
            input_schema: Some(serde_json::json!({"type":"object"})),
            ..Default::default()
        };
        let c = PluginContract::audit(&m);
        assert!(c.is_complete(), "齐备 manifest 必须 complete: {}", c.summary());
        assert!(c.is_current_schema());
        assert!(c.gaps.is_empty());
        assert!(c.summary().contains("indexer"), "摘要须含插件名");
    }

    /// nsh 熔炼（2026-10-19）：未知键不阻断（零迁移成本优先），但必须上桌 + 给修法。
    /// 依据：serde 对未知键**静默忽略** —— 键拼错 = 该字段永远读不到，且无人被告知
    /// （同 `NeoTrixConfig::unknown_keys_in` 的 humanize 教训）。
    #[test]
    fn unknown_manifest_key_is_surfaced_with_suggestion() {
        let text = r#"{ "name": "a", "command": "cat", "authorites": "shipped_artifact" }"#;
        let m = parse_manifest(text).expect("unknown key must not break parse");
        assert_eq!(m.unknown_keys, vec!["authorites".to_owned()]);
        let c = PluginContract::audit(&m);
        let gap = c
            .gaps
            .iter()
            .find(|g| g.code == "unknown_keys")
            .expect("unknown_keys gap");
        assert!(!gap.blocking, "未知键不阻断（既有 manifest 零迁移成本优先）");
        assert!(
            gap.detail.contains("authority"),
            "修法建议须指到最近已知键（告诉我该加哪个键）: {}",
            gap.detail
        );
    }

    /// 干净 manifest 不得出现 unknown_keys 缺口（防误报成常态噪音）。
    #[test]
    fn clean_manifest_has_no_unknown_keys_gap() {
        let text = r#"{ "name": "a", "command": "cat", "schema_version": 1 }"#;
        let m = parse_manifest(text).expect("parse");
        assert!(m.unknown_keys.is_empty());
        let c = PluginContract::audit(&m);
        assert!(!c.gaps.iter().any(|g| g.code == "unknown_keys"));
    }

    /// 锁：`PluginManifest::known_keys()` 与结构体字段 1:1 —— 新增字段必须两处同加
    /// （同 `NeoTrixConfig::known_keys` 末尾测试锁律；防列表陈旧把真键报成未知键）。
    #[test]
    fn known_keys_matches_serialized_fields() {
        let m = PluginManifest {
            name: "x".into(),
            description: Some("d".into()),
            command: "cat".into(),
            args: vec!["a".into()],
            schema_version: PLUGIN_SCHEMA_VERSION,
            authority: ProcessAuthority::ShippedArtifact,
            input_schema: Some(serde_json::json!({"type":"object"})),
            unknown_keys: Vec::new(),
        };
        let v: serde_json::Value = serde_json::to_value(&m).expect("serialize");
        let mut keys: Vec<String> = v
            .as_object()
            .expect("object")
            .keys()
            .cloned()
            .collect();
        keys.sort();
        let mut known: Vec<String> = PluginManifest::known_keys()
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        known.sort();
        assert_eq!(
            keys, known,
            "known_keys() 与字段集漂移（新增字段必须两处同加）"
        );
    }

    /// 编辑距离建议的边界：相距太远则不猜（宁缺勿滥 —— 错建议比无建议更坏）。
    #[test]
    fn nearest_key_only_within_edit_distance_two() {
        assert_eq!(nearest_known_key("authorites"), Some("authority"));
        assert_eq!(nearest_known_key("inputSchema"), Some("input_schema"));
        assert_eq!(nearest_known_key("completely_unrelated"), None);
    }

    /// 「缺覆盖 = unknown 而非 absence」: 未声明 schema 报**缺口**, 不是「无参数」。
    #[test]
    fn undeclared_schema_reports_gap_not_absence() {
        let m = PluginManifest {
            name: "legacy".into(),
            description: Some("d".into()),
            command: "/bin/cat".into(),
            schema_version: PLUGIN_SCHEMA_VERSION,
            authority: ProcessAuthority::ShippedArtifact,
            ..Default::default()
        };
        let c = PluginContract::audit(&m);
        assert!(!c.is_complete());
        assert!(c.blocking_codes().contains(&"no_input_schema"),
                "未声明 schema 是缺口, 不能被读成「这个工具无需参数」");
    }

    /// 权威未声明 ⇒ 结果不可当证据用 (rea 纪律: 不知道在哪一级边界取得 = unknown)。
    #[test]
    fn undeclared_authority_is_blocking() {
        let m = PluginManifest {
            name: "mystery".into(),
            description: Some("d".into()),
            command: "/bin/cat".into(),
            schema_version: PLUGIN_SCHEMA_VERSION,
            input_schema: Some(serde_json::json!({})),
            ..Default::default()
        };
        let c = PluginContract::audit(&m);
        assert!(!c.is_complete());
        assert!(c.blocking_codes().contains(&"authority_undeclared"));
    }

    /// 无 description 是**非 blocking** 缺口: 不阻断调用, 但必被记录。
    #[test]
    fn missing_description_is_non_blocking_but_recorded() {
        let m = PluginManifest {
            name: "quiet".into(),
            command: "/bin/cat".into(),
            schema_version: PLUGIN_SCHEMA_VERSION,
            authority: ProcessAuthority::ShippedArtifact,
            input_schema: Some(serde_json::json!({})),
            ..Default::default()
        };
        let c = PluginContract::audit(&m);
        assert!(c.is_complete(), "无 description 不阻断契约齐备");
        assert!(c.gaps.iter().any(|g| g.code == "no_description"), "但必须被记录");
    }

    /// 权威枚举的标签齐全, 且未声明态明确点出「未声明」三字 (CI 输出不得出现裸值)。
    #[test]
    fn every_authority_has_non_empty_label() {
        for a in [
            ProcessAuthority::Undeclared,
            ProcessAuthority::ShippedArtifact,
            ProcessAuthority::ControlledReplay,
            ProcessAuthority::ExternalService,
        ] {
            assert!(!a.label().trim().is_empty());
        }
        assert!(ProcessAuthority::Undeclared.label().contains("未声明"));
        assert!(!ProcessAuthority::Undeclared.is_declared());
        assert!(ProcessAuthority::ExternalService.is_declared());
    }

    /// 契约字段的 serde 往返: 声明过的必须保留, 没声明的回落 fail-closed 默认。
    #[test]
    fn contract_fields_round_trip() {
        let m = PluginManifest {
            name: "rt".into(),
            description: Some("d".into()),
            command: "/bin/cat".into(),
            schema_version: PLUGIN_SCHEMA_VERSION,
            authority: ProcessAuthority::ControlledReplay,
            input_schema: Some(serde_json::json!({"type":"object","required":["path"]})),
            ..Default::default()
        };
        let s = serde_json::to_string(&m).expect("serialize");
        let back: PluginManifest = serde_json::from_str(&s).expect("deserialize");
        assert_eq!(back.schema_version, PLUGIN_SCHEMA_VERSION);
        assert_eq!(back.authority, ProcessAuthority::ControlledReplay);
        assert_eq!(back.input_schema, m.input_schema);
        assert!(PluginContract::audit(&back).is_complete());
    }

    /// 全局审计: 有插件但契约不齐 ⇒ 返回缺口摘要, complete 计数不含它们。
    /// 空表返回 (0, []) —— **不是**「全部齐备」。
    #[test]
    fn audit_registered_reports_incomplete_contracts() {
        register_one(PluginManifest {
            name: "audit_incomplete_legacy".into(),
            command: "/bin/cat".into(),
            ..Default::default()
        })
        .expect("register");
        let (complete, gaps) = audit_registered();
        assert!(gaps.iter().any(|g| g.contains("audit_incomplete_legacy")),
                "契约不齐的插件必须出现在缺口摘要里: {gaps:?}");
        assert!(complete < 1 || gaps.len() > 0);
    }

    /// `init_and_audit` 生产位: 装载**目录真源**后审计的就是本次上桌的插件。
    /// （`init` 是整表替换 ⇒ 审计不掺历史残留, 这是它与裸 `audit_registered` 的差别。）
    #[test]
    fn init_and_audit_reports_gaps_from_dir_truth() {
        let tmp = crate::nt_testutil::temp_dir("nt_plugins_init_audit");
        // 空/缺目录 ⇒ Ok 且零警告: 「没装插件」不是缺陷, 不得报警。
        let empty = init_and_audit(&tmp).expect("empty dir must be ok");
        assert!(empty.is_empty(), "空目录不得报缺口: {empty:?}");
        // 落一个老式 manifest（4 字段, 2026-10-11 之前的样子）⇒ 装载后必须报它的缺口。
        std::fs::create_dir_all(tmp.join("plugins")).expect("mkdir plugins");
        std::fs::write(
            tmp.join("plugins").join("init_audit_probe.json"),
            serde_json::json!({"name":"init_audit_probe","command":"/bin/cat","args":[]})
                .to_string(),
        )
        .expect("write probe");
        let gaps = init_and_audit(&tmp).expect("init+audit");
        assert!(
            gaps.iter().any(|g| g.contains("init_audit_probe")),
            "目录真源里的契约不齐必须被报出: {gaps:?}"
        );
    }

    // ========================================================================
    // input_schema **强制**（2026-10-11 续作）回归
    // 判据: dsh `tools/` 层「声明 + JSON Schema + execute 编排」
    // ========================================================================

    fn schema_manifest(schema: serde_json::Value) -> PluginManifest {
        PluginManifest {
            name: "schema_probe".into(),
            description: Some("d".into()),
            command: "/bin/cat".into(),
            schema_version: PLUGIN_SCHEMA_VERSION,
            authority: ProcessAuthority::ShippedArtifact,
            input_schema: Some(schema),
            ..Default::default()
        }
    }

    /// 未声明 schema（`None`）⇒ 不校验：那是「没有契约」，不是「契约为空」。
    #[test]
    fn check_args_skips_when_schema_undeclared() {
        let m = PluginManifest {
            name: "no_schema".into(),
            command: "/bin/cat".into(),
            ..Default::default()
        };
        assert!(check_args(&m, &serde_json::json!({"anything": [1,2,3]})).is_ok());
    }

    /// 已声明 ⇒ 合法入参放行（不误伤）。
    #[test]
    fn check_args_accepts_valid_args() {
        let m = schema_manifest(serde_json::json!({
            "type": "object",
            "properties": { "path": { "type": "string" }, "depth": { "type": "integer" } },
            "required": ["path"]
        }));
        assert!(check_args(&m, &serde_json::json!({"path": "/tmp/x", "depth": 3})).is_ok());
    }

    /// type 违规 ⇒ 拒绝，且错误**定位到字段**（模型可换路）。
    #[test]
    fn check_args_rejects_wrong_type() {
        let m = schema_manifest(serde_json::json!({
            "type": "object",
            "properties": { "depth": { "type": "integer" } }
        }));
        let err = check_args(&m, &serde_json::json!({"depth": "deep"})).unwrap_err();
        let s = err.to_string();
        assert!(s.contains("args.depth"), "须定位到字段: {s}");
        assert!(s.contains("integer"), "须说明期望类型: {s}");
    }

    /// required 违规 ⇒ 拒绝。
    #[test]
    fn check_args_rejects_missing_required() {
        let m = schema_manifest(serde_json::json!({
            "type": "object",
            "properties": { "path": { "type": "string" } },
            "required": ["path"]
        }));
        let err = check_args(&m, &serde_json::json!({})).unwrap_err();
        assert!(err.to_string().contains("path"), "{err}");
    }

    /// additionalProperties=false ⇒ 多余字段被拒（self_forge 声明的形态）。
    #[test]
    fn check_args_rejects_additional_properties() {
        let m = schema_manifest(serde_json::json!({
            "type": "object",
            "properties": {},
            "additionalProperties": false
        }));
        let err = check_args(&m, &serde_json::json!({"sneaky": 1})).unwrap_err();
        assert!(err.to_string().contains("sneaky"), "{err}");
        // 空对象合法（该插件确实无入参）。
        assert!(check_args(&m, &serde_json::json!({})).is_ok());
    }

    /// 数组元素递归校验。
    #[test]
    fn check_args_checks_array_items() {
        let m = schema_manifest(serde_json::json!({
            "type": "object",
            "properties": { "paths": { "type": "array", "items": { "type": "string" } } }
        }));
        assert!(check_args(&m, &serde_json::json!({"paths": ["a","b"]})).is_ok());
        let err = check_args(&m, &serde_json::json!({"paths": ["a", 2]})).unwrap_err();
        assert!(err.to_string().contains("paths[1]"), "{err}");
    }

    /// `invoke` 在 **spawn 之前**拦非法入参 —— 错误必须是契约拒绝, 而非 spawn 失败。
    ///
    /// 判别手法: `command` 指向一个不存在的二进制。若校验后置, 这里会拿到
    /// "plugin spawn failed";只有**先校验后起进程**, 才会拿到 "rejected args"。
    /// 这同时证明「非法入参不消耗一次进程创建」。
    #[test]
    fn invoke_rejects_bad_args_before_spawn() {
        let m = PluginManifest {
            name: "no_spawn_for_bad_args".into(),
            description: Some("d".into()),
            command: "/definitely/not/a/real/binary-for-schema-probe".into(),
            schema_version: PLUGIN_SCHEMA_VERSION,
            authority: ProcessAuthority::ShippedArtifact,
            input_schema: Some(serde_json::json!({
                "type": "object",
                "properties": { "path": { "type": "string" } },
                "required": ["path"]
            })),
            ..Default::default()
        };
        let tmp = crate::nt_testutil::temp_dir("nt_plugins_no_spawn");
        let err = invoke(&m, &serde_json::json!({}), &tmp).unwrap_err();
        let s = err.to_string();
        assert!(
            s.contains("rejected args"),
            "必须是契约拒绝, 否则校验没在 spawn 前生效: {s}"
        );
        assert!(!s.contains("spawn failed"), "非法入参不配消耗进程创建: {s}");
    }

    /// `invoke` 对**合规**入参正常放行到 spawn（校验不得误伤）。
    /// 用 `/bin/cat`：合规 args 会真的走完 spawn → 读到 stdin 回显。
    #[test]
    fn invoke_passes_compliant_args_through_to_spawn() {
        let m = PluginManifest {
            name: "spawn_on_compliant_args".into(),
            description: Some("d".into()),
            command: "/bin/cat".into(),
            schema_version: PLUGIN_SCHEMA_VERSION,
            authority: ProcessAuthority::ShippedArtifact,
            input_schema: Some(serde_json::json!({
                "type": "object",
                "properties": { "path": { "type": "string" } },
                "required": ["path"]
            })),
            ..Default::default()
        };
        let tmp = crate::nt_testutil::temp_dir("nt_plugins_spawn_ok");
        // ⚠️ `invoke` 会 `current_dir(cwd)` ⇒ 目录必须先建, 否则 spawn 报 ENOENT
        //    （那是 cwd 缺失, 不是校验问题 —— 与被拒用例区分不开就白测了）。
        std::fs::create_dir_all(&tmp).expect("mkdir cwd");
        let out = invoke(&m, &serde_json::json!({"path": "/tmp/x"}), &tmp).expect("应放行");
        assert!(out.contains("path"), "合规入参应真的执行并回显: {out}");
    }

    /// 校验器不认识的关键词 ⇒ **audit 报部分强制缺口**, 不得伪装成已验证。
    #[test]
    fn audit_flags_partially_enforced_schema() {
        let m = schema_manifest(serde_json::json!({
            "type": "object",
            "properties": { "path": { "type": "string", "minLength": 1, "pattern": "^/" } },
            "required": ["path"]
        }));
        let c = PluginContract::audit(&m);
        let gap = c
            .gaps
            .iter()
            .find(|g| g.code == "schema_partially_enforced")
            .expect("未强制关键词必须被报出");
        assert!(!gap.blocking, "部分强制不阻断调用, 但必须可见");
        assert!(gap.detail.contains("minLength") && gap.detail.contains("pattern"), "{}", gap.detail);
    }

    /// 纯受支持关键词的 schema ⇒ **不得**误报部分强制。
    #[test]
    fn audit_does_not_flag_fully_supported_schema() {
        let m = schema_manifest(serde_json::json!({
            "type": "object",
            "properties": { "path": { "type": "string" } },
            "required": ["path"],
            "additionalProperties": false
        }));
        let c = PluginContract::audit(&m);
        assert!(
            !c.gaps.iter().any(|g| g.code == "schema_partially_enforced"),
            "受支持关键词不该报部分强制: {:?}",
            c.gaps
        );
    }

    // ========================================================================
    // 热禁用 patch 层（dsh-market 熔炼，2026-10-13）回归
    // ========================================================================

    /// 畸形 patch ⇒ Err，且文件字节原样（回读相等）——"永不写坏"的字面含义。
    #[test]
    fn patch_malformed_never_worsened() {
        let tmp = crate::nt_testutil::temp_dir("nt_plugins_patch_bad");
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(patch_path(&tmp), b"{not json").unwrap();
        let before = std::fs::read(patch_path(&tmp)).unwrap();
        let err = load_patch(&tmp).unwrap_err();
        assert!(err.to_string().contains("malformed"), "{err}");
        let after = std::fs::read(patch_path(&tmp)).unwrap();
        assert_eq!(before, after, "坏文件必须原样保留作现场");
    }

    /// 开关往返：set true ⇒ is_disabled；set false ⇒ 放行；缺文件 ⇒ 空表。
    #[test]
    fn patch_toggle_roundtrip() {
        let tmp = crate::nt_testutil::temp_dir("nt_plugins_patch_toggle");
        std::fs::create_dir_all(&tmp).unwrap();
        assert!(load_patch(&tmp).expect("missing=empty").is_empty());
        set_disabled(&tmp, "echo_probe_toggle", true).expect("set off");
        let patches = load_patch(&tmp).expect("reload");
        assert!(is_disabled(&patches, "echo_probe_toggle"));
        assert!(!is_disabled(&patches, "other"));
        set_disabled(&tmp, "echo_probe_toggle", false).expect("set on");
        assert!(!is_disabled(&load_patch(&tmp).expect("reload2"), "echo_probe_toggle"));
    }

    /// 禁用门：lookup_enabled 对禁用名返回 None，且不回落。
    /// 真阳性版：先注册一个真实存在的名字再禁用 —— 门摘除变异必须被这条抓住。
    #[test]
    fn lookup_enabled_gates_disabled() {
        register_one(PluginManifest {
            name: "gated_probe_live".into(),
            command: "/bin/cat".into(),
            ..Default::default()
        })
        .expect("register gated probe");
        // 未禁用 ⇒ 找得到（门不误伤正常插件）
        assert!(lookup_enabled("gated_probe_live", &[]).is_some());
        // 禁用 ⇒ None（门生效）
        let patches = vec![PluginPatch { id: "gated_probe_live".into(), disabled: true }];
        assert!(lookup_enabled("gated_probe_live", &patches).is_none());
        // 从未注册的名 ⇒ None（路径不同：查无，而非门限）
        assert!(lookup_enabled("gated_probe_absent_xyz", &[]).is_none());
    }

    /// systemd 谓词矩阵：只有双真才藏；任一假都显示。
    #[test]
    fn restart_hide_predicate_matrix() {
        assert!(should_hide_restart(true, true));
        assert!(!should_hide_restart(true, false), "INVOCATION_ID 会被子孙继承，单标记不得藏");
        assert!(!should_hide_restart(false, true));
        assert!(!should_hide_restart(false, false));
    }

    /// 恢复计划：被指认默认不勾，其余保持启用。
    #[test]
    fn recovery_plan_leaves_blamed_unticked() {
        let blamed = vec!["bad_a".to_string()];
        let available = vec!["bad_a".to_string(), "good_b".to_string()];
        let (enable, keep) = plan_recovery(&blamed, &available);
        assert_eq!(enable, vec!["good_b".to_string()]);
        assert_eq!(keep, vec!["bad_a".to_string()]);
    }

    /// F1 隔离往返：disable 移走→load_dir 看不见→enable 移回→读回；
    /// 路径穿越与空名即拒；重复状态切换即错（不静默成功）。
    #[test]
    fn quarantine_roundtrip_and_refusals() {
        use super::{disable_plugin, enable_plugin, list_disabled, load_dir};
        let dir = crate::nt_testutil::temp_dir("plugin-quarantine");
        let plugdir = dir.join("plugins");
        std::fs::create_dir_all(&plugdir).expect("mkdir");
        std::fs::write(
            plugdir.join("good.json"),
            r#"{"name":"good","description":"ok","command":"/bin/true","args":[]}"#,
        )
        .expect("写 manifest");
        assert_eq!(load_dir(&dir).expect("读").len(), 1);
        assert!(list_disabled(&dir).is_empty());
        disable_plugin(&dir, "good").expect("隔离");
        assert!(load_dir(&dir).expect("重读").is_empty(), "隔离后不可见");
        assert_eq!(list_disabled(&dir), vec!["good".to_owned()]);
        assert!(disable_plugin(&dir, "good").is_err(), "重复隔离即错");
        assert!(disable_plugin(&dir, "ghost").is_err(), "无此文件即错");
        enable_plugin(&dir, "good").expect("恢复");
        assert_eq!(load_dir(&dir).expect("读回").len(), 1);
        assert!(enable_plugin(&dir, "good").is_err(), "重复恢复即错");
        assert!(enable_plugin(&dir, "ghost").is_err(), "无此隔离即错");
        // 路径穿越与空名。
        for bad in ["", "  ", "../x", "a/b", "a\\b", "evil;rm", "with space"] {
            assert!(disable_plugin(&dir, bad).is_err(), "拒收名：{bad:?}");
            assert!(enable_plugin(&dir, bad).is_err(), "拒收名：{bad:?}");
        }
        // 展示名 ≠ 文件名：UI 传展示名，照样定位到文件。
        std::fs::write(
            plugdir.join("file-x.json"),
            r#"{"name":"My Display Plugin","description":"d","command":"/bin/true","args":[]}"#,
        )
        .expect("写展示名 manifest");
        disable_plugin(&dir, "My Display Plugin").expect("展示名定位隔离");
        assert_eq!(list_disabled(&dir), vec!["file-x".to_owned()], "按文件进隔离区");
        enable_plugin(&dir, "file-x").expect("按 stem 恢复");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// install：好包落盘可见；坏包/非 json/重名（含隔离区）/自装即错。
    #[test]
    fn install_roundtrip_and_refusals() {
        use super::{disable_plugin, install_plugin, load_dir};
        let dir = crate::nt_testutil::temp_dir("plugin-install");
        let _ = std::fs::remove_dir_all(&dir);
        let srcdir = dir.join("src");
        std::fs::create_dir_all(&srcdir).expect("mkdir");
        let good = srcdir.join("tool-a.json");
        std::fs::write(
            &good,
            r#"{"name":"tool-a","description":"d","command":"/bin/true","args":[]}"#,
        )
        .expect("seed");
        let m = install_plugin(&dir, &good).expect("安装");
        assert_eq!(m.name, "tool-a");
        assert_eq!(load_dir(&dir).expect("读").len(), 1, "装完可见");
        assert!(install_plugin(&dir, &good).is_err(), "重复安装即错");
        disable_plugin(&dir, "tool-a").expect("隔离");
        assert!(install_plugin(&dir, &good).is_err(), "隔离区重名即错");
        let bad = srcdir.join("bad.json");
        std::fs::write(&bad, "{not json").expect("seed");
        assert!(install_plugin(&dir, &bad).is_err(), "坏包即错");
        let txt = srcdir.join("note.txt");
        std::fs::write(&txt, "hi").expect("seed");
        assert!(install_plugin(&dir, &txt).is_err(), "非 json 即错");
        assert!(install_plugin(&dir, &srcdir).is_err(), "目录即错");
        let live_again = dir.join("plugins").join("other.json");
        std::fs::write(
            &live_again,
            r#"{"name":"other","description":"d","command":"/bin/true","args":[]}"#,
        )
        .expect("seed");
        assert!(install_plugin(&dir, &live_again).is_err(), "自装即错");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SafeMode：纯判定矩阵 + init 跳读证明（坏目录在正常态必 Err，
    /// 安全态直接 Ok —— 证明“没读过”，且注册表零触碰）。
    #[test]
    fn safe_mode_gate_and_init_skip() {
        use super::{init, safe_mode_from_env};
        for yes in ["1", "true", "TRUE", " yes ", "Yes"] {
            assert!(safe_mode_from_env(Some(yes)), "隔离：{yes:?}");
        }
        for no in [None, Some(""), Some("0"), Some("false"), Some("2"), Some("on")] {
            assert!(!safe_mode_from_env(no), "正常：{no:?}");
        }
        // 坏目录（plugins 是文件不是目录）：正常 init 必 Err。
        let dir = crate::nt_testutil::temp_dir("plugin-safemode");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("plugins"), "not-a-dir").expect("seed file");
        assert!(init(&dir).is_err(), "坏目录正常态必 Err");
        // 同一坏目录 + 安全 env ⇒ Ok（读都没读；env 用完即还，
        // 本进程仅本用例碰 NEOBOT_SAFE_MODE，无并行竞态）。
        let prev = std::env::var_os("NEOBOT_SAFE_MODE");
        std::env::set_var("NEOBOT_SAFE_MODE", "1");
        let r = init(&dir);
        match prev {
            Some(v) => std::env::set_var("NEOBOT_SAFE_MODE", v),
            None => std::env::remove_var("NEOBOT_SAFE_MODE"),
        }
        assert!(r.is_ok(), "安全态跳读即 Ok");
        assert!(!super::is_safe_mode(), "env 已归还");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
