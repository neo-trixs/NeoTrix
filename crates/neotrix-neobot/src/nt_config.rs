//! `nt_config` — neobot 本地配置（全部本地默认值、零外部依赖）.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::nt_error::NtBotError;

/// 策略模式（F2 全梯度，2026-10-16；D-UI-04 五档为终局，后端分期跟上）。
///
/// turn-loop 语义三元组（`executes` / `blocks` / `hold_reason` 是唯一真源，
/// `nt_agent` 两门只调它们，不复述条件 —— 条件散两处即漂移）：
/// - **Smart（缺省，2026-10-18 用户指令立）**：后端逐动作路由 —— 规则放行即
///   执行；规则要问（Ask）转「挂批续行」（人不在场不冻轮，等审批面处置）；
///   规则拒绝（Deny）才停轮。UI 只留三枚入口（智能 / 全放行 / 全确认），
///   余档 API / env 仍可达（`grade_list` 全表不缩，只是菜单不再全画）；
/// - Manual：全 hold 等人工（headless 无审批人 ⇒ 首调用即 Block 停轮，不烧 hop）；
/// - AcceptEdits：可逆（ReadOnly/Reversible）执行、不可逆 hold 等人工，deny 才停轮；
/// - Auto：现 Enforce 原样（放行即执行，拒/问即停轮）；
/// - Bypass：全执行、永不停轮（审计如实记原裁决 + `bypass=1`，不洗白）；
/// - DryRun：影子（记行不执行，永不停轮；R9 计数器的测量位）；
/// - Enforce：旧名（行为恒等于 Auto；配置文件/环境变量旧值零迁移）。
///
/// Plan：批了即干（门查库内 allow_once 决议 + 消费防重放）；UI 2026-10-18
/// 收口后不再单列入口（同余档，API/env 可达）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PolicyMode {
    #[default]
    Smart,
    Enforce,
    DryRun,
    Manual,
    AcceptEdits,
    Auto,
    Bypass,
    Plan,
}

impl PolicyMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Smart => "smart",
            Self::Enforce => "enforce",
            Self::DryRun => "dry_run",
            Self::Manual => "manual",
            Self::AcceptEdits => "accept_edits",
            Self::Auto => "auto",
            Self::Bypass => "bypass",
            Self::Plan => "plan",
        }
    }

    /// 与 `as_str` 互逆（环境变量/手工改配置的解析口；未知串即 None，不猜）。
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "smart" => Some(Self::Smart),
            "enforce" => Some(Self::Enforce),
            "dry_run" => Some(Self::DryRun),
            "manual" => Some(Self::Manual),
            "accept_edits" => Some(Self::AcceptEdits),
            "auto" => Some(Self::Auto),
            "bypass" => Some(Self::Bypass),
            "plan" => Some(Self::Plan),
            _ => None,
        }
    }

    /// 本调用是否真实执行（`asked` = 网关判 Ask；`reversible` = 可逆类）。
    pub fn executes(self, allowed: bool, asked: bool, reversible: bool) -> bool {
        let _ = asked;
        match self {
            // 智能（缺省）：规则已裁的动作照执行 —— 不再按可逆性二次分叉
            // （风险由规则门逐动作评过：`reversibility_of` 是超时策略的输入，
            // 不是 Smart 的第二道门）。要问的动作下游 `blocks` 决定续行。
            Self::Smart => allowed,
            Self::Bypass => true,
            // Plan：批了即干 —— 门只在“有未消费 allow_once 且逐字一致”时才给
            // Allow，其它一律 Ask；此处 `allowed` 即“已批” ⇒ 执行。
            Self::Auto | Self::Enforce | Self::Plan => allowed,
            Self::AcceptEdits => allowed && reversible,
            Self::Manual | Self::DryRun => false,
        }
    }

    /// 本调用不执行时 turn 是否停（`will_execute` 即上式的返回值，回传防复算；
    /// `asked` 区分 Plan 的两种 hold：Ask=等批（继续收草稿）vs Deny=拒（停轮）。
    /// P2 加参：调用方仅 `nt_agent` 一处 + 本文件真值表测试同步改。）。
    pub fn blocks(self, allowed: bool, asked: bool, will_execute: bool) -> bool {
        match self {
            // 智能（缺省）：拒即停；**问不停**（转挂批续行 —— 人不在场时不再
            // 让整轮冻在等批上；"awaiting approval" 文案与审计行照留）。
            // shortcut: 挂批目前只留文案+审计，尚未落 finding 进审批收件箱
            // （完整「挂批→批→消费」环与 Plan 门消费同法）。2026-10-18 立，
            // 接完整环后回访。
            Self::Smart => !allowed && !asked,
            // Manual：首个 hold 即停（等人工；继续烧 hop 毫无意义）。
            Self::Manual => !will_execute,
            Self::AcceptEdits => !allowed,
            // Auto/Enforce 沿旧行为：拒/问即停（问在 headless 无审批人 ⇒ 按拒停）。
            Self::Auto | Self::Enforce => !allowed,
            // Plan：Deny 停（旧路），Ask 不停（继续收草稿，一轮收齐整 plan）。
            Self::Plan => !allowed && !asked,
            Self::Bypass | Self::DryRun => false,
        }
    }

    /// hold 住的原因（Some 即“等人工”文案；None 即 dry-run/denied 原文案）。
    pub fn hold_reason(self) -> Option<&'static str> {
        match self {
            Self::Manual => Some("manual-confirm"),
            Self::AcceptEdits => Some("accept-edits: irreversible needs human accept"),
            Self::Plan => Some("plan-confirm"),
            _ => None,
        }
    }

    /// Bypass 越放行（policy 未放行但档位强制执行 ⇒ 审计行必须带 `bypass=1`，
    /// 否则审计与 steps 对不上：审计写 Deny，steps 却有执行输出）。
    pub fn bypassed(self, allowed: bool) -> bool {
        self == Self::Bypass && !allowed
    }

    /// 档位全表（API/快照真源：全画出来，不可用的置灰写原因，不撒谎）。
    /// 2026-10-18 起 Smart 在首位且为缺省；UI 芯片菜单按用户指令只列三枚
    /// 入口（智能 / 全放行 / 全确认）——**表不缩**，缩的是呈现面。
    pub fn grade_list() -> Vec<PolicyGrade> {
        vec![
            PolicyGrade { id: "smart", label: "智能（后端按动作判级）", available: true, reason: "" },
            PolicyGrade { id: "manual", label: "Manual（逐叫确认）", available: true, reason: "" },
            PolicyGrade { id: "accept_edits", label: "AcceptEdits（可逆直行）", available: true, reason: "" },
            PolicyGrade { id: "plan", label: "Plan（先审后干）", available: true, reason: "" },
            PolicyGrade { id: "auto", label: "Auto（放行即干）", available: true, reason: "" },
            PolicyGrade { id: "bypass", label: "Bypass（全放行，审计留痕）", available: true, reason: "" },
            PolicyGrade { id: "dry_run", label: "DryRun（影子测量）", available: true, reason: "" },
        ]
    }
}

/// 一档（`reason` 空即用；`snapshot_from` 原样投影，前端按此置灰）。
#[derive(Debug, Clone)]
pub struct PolicyGrade {
    pub id: &'static str,
    pub label: &'static str,
    pub available: bool,
    pub reason: &'static str,
}

/// 本地引擎选择（可换引擎注册表本地版）.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EngineKind {
    /// 零模型回显引擎（默认；不调任何外部模型，纯本地）.
    #[default]
    Echo,
    /// Crystal 引擎（`nt_crystal_serve` 对外单模型 `neotrix-crystal`）.
    ///
    /// 与 [`EngineKind::Http`] 的区别是**语义**不是形态：crystal 内部自己拆解/
    /// 规划/编排并调用第三方模型池，故 neobot 侧把它当普通 OpenAI 兼容端点用
    /// （零新增依赖，见 `desktop-ui` 的 `resolve_chat_engine`）。存 `base_url`
    /// 与 `model` 是为落盘可读（key 仍走 `CRYSTAL_TOKEN`/`NEOBOT_API_KEY`，不落盘）。
    Crystal { base_url: String, model: String },
    /// 本机 CLI 引擎 (`claude`/`codex` 等, 经 PATH 启动).
    Cli { command: String },
    /// opencode CLI 引擎（Zen 免费档直驱；本机已登录，免 key；model 如 `opencode/space-bunny-free`）.
    Opencode { model: String },
    /// OpenAI 兼容 HTTP 引擎 (Ollama/LM Studio/vLLM/自建网关).
    /// key 永不落盘, 运行时读 `NEOBOT_API_KEY`.
    Http { base_url: String, model: String },
}

/// neobot 配置 (文件 `~/.neobot/config.json` + 环境变量覆盖).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeobotConfig {
    pub data_dir: PathBuf,
    pub workspace_dir: PathBuf,
    pub policy_mode: PolicyMode,
    /// 为 `true` 时 Bot 动作一律拒绝（人接管语义）.
    pub human_has_control: bool,
    /// agent loop 上限（本地默认 8）.
    pub max_steps: u8,
    pub engine: EngineKind,
    /// computer 动作 allowlist (空 = 全拒, fail-closed; 如 ["navigate", "screenshot"]).
    #[serde(default)]
    pub computer_allow: Vec<String>,
    /// navigate 目标 host allowlist (空 = 全拒; 如 ["example.com"]).
    #[serde(default)]
    pub computer_hosts: Vec<String>,
    /// operator 自写 deny 规则（本地小 matcher，见
    /// `nt_policy::evaluate_extra_deny`；空 = 无。坏规则照拒不误）。
    #[serde(default)]
    pub extra_deny: Vec<String>,
    /// 写预算（嵌套预算：单次 ≤ 单轮 ≤ 单任务）。
    #[serde(default = "default_write_budget")]
    pub write_budget: WriteBudget,
    /// DSH 能力端点 base URL（M4）。空 = DSH 能力不可用（fail-closed）。
    #[serde(default)]
    pub dsh_api_url: String,
    /// 贸易后端 base URL（core `nt_io_web`，如 `http://127.0.0.1:3000`）。
    /// 空 = 贸易工具不可用（fail-closed，执行期诚实失败，不在 schema 期隐藏）。
    #[serde(default)]
    pub trade_api_url: String,
    /// UI 接线模式（R4d 查三：开关双向实测）。
    /// `nth` = 本地 nth 界面执行（不依赖 DSH/Chrome，零 Harness 请求）；
    /// `dsh` = DSH 代理界面（走 DSH 侧；DSH 不可用时诚实失败）。
    /// 缺省 `nth`，与 R4d 查三“三次全通才签字”同律。
    #[serde(default)]
    pub ui_mode: UIMode,
}

/// UI 接线模式（R4d 翻转令查三）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum UIMode {
    /// 本地 nth 界面：本地执行，不走 DSH/Chrome，零 Harness 请求（R4d 查一预期）。
    #[default]
    Nth,
    /// DSH 代理界面：走 DSH 侧；DSH 不可用时诚实失败（R4d 查三“关不断流”需 DSH 就绪）。
    Dsh,
}

impl UIMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nth => "nth",
            Self::Dsh => "dsh",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "nth" => Some(Self::Nth),
            "dsh" => Some(Self::Dsh),
            _ => None,
        }
    }
}

/// 写预算（三界嵌套：单次写 ≤ 单轮累计 ≤ 单任务累计）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteBudget {
    pub max_single_write_bytes: usize,
    pub max_turn_write_bytes: usize,
    pub max_task_write_bytes: usize,
}

/// 默认预算：单次 512KiB / 单轮 1MiB / 单任务 2MiB（旧 WRITE_CAP 上限保留为任务级）。
pub fn default_write_budget() -> WriteBudget {
    WriteBudget {
        max_single_write_bytes: 512 * 1024,
        max_turn_write_bytes: 1024 * 1024,
        max_task_write_bytes: 2 * 1024 * 1024,
    }
}

impl Default for NeobotConfig {
    fn default() -> Self {
        Self {
            data_dir: PathBuf::new(),
            workspace_dir: PathBuf::new(),
            policy_mode: PolicyMode::default(),
            human_has_control: false,
            max_steps: 8,
            engine: EngineKind::default(),
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: default_write_budget(),
            dsh_api_url: String::new(),
            trade_api_url: String::new(),
            ui_mode: UIMode::default(),
        }
    }
}

impl NeobotConfig {
    /// 默认配置: 数据 `~/.neobot`, 工作区 `~/.neobot/workspace`.
    /// 档位缺省 = `PolicyMode::default()`（2026-10-19 真窗实测修正：本函数是
    /// CLI/桌面壳的**实际装载基座**（`load_config = from_env → default_local`），
    /// 此前硬编码 `Enforce` ⇒ 真 app 里「缺省即智能」从未生效（真窗「当前」
    /// 行显示旧档即此条未改的证据；单测只看 `PolicyMode::default()` 测不出来）。
    pub fn default_local() -> Result<Self, NtBotError> {
        let home = dirs_home().ok_or_else(|| NtBotError::Invalid("cannot locate home dir".to_owned()))?;
        let data_dir = home.join(".neobot");
        Ok(Self {
            workspace_dir: data_dir.join("workspace"),
            data_dir,
            policy_mode: PolicyMode::default(),
            human_has_control: false,
            max_steps: 8,
            engine: EngineKind::Echo,
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: default_write_budget(),
            dsh_api_url: String::new(),
            trade_api_url: String::new(),
            ui_mode: UIMode::default(),
        })
    }

    /// 环境变量覆盖: `NEOBOT_DATA_DIR` / `NEOBOT_POLICY` / `NEOBOT_ENGINE`.
    pub fn from_env() -> Result<Self, NtBotError> {
        Self::from_env_inner(true)
    }

    /// 同 `from_env`，但**不解析引擎键**（`NEOBOT_ENGINE` / `NEOBOT_BASE_URL` / `NEOBOT_MODEL`）。
    /// 消费方：桌面壳 `resolve_chat_engine` —— UI 显式选择了模型目标时「env 只是
    /// 没选过时的缺省」：env 引擎键（含坏值，如非法 base_url）不得推翻显式选择，
    /// 也不该让整轮发送死。其余键（DATA_DIR / POLICY / UI / TRADE）照常解析。
    pub fn from_env_without_engine() -> Result<Self, NtBotError> {
        Self::from_env_inner(false)
    }

    fn from_env_inner(use_engine_env: bool) -> Result<Self, NtBotError> {
        let mut cfg = Self::default_local()?;
        if let Ok(url) = std::env::var("NEOTRIX_TRADE_API_BASE") {
            if !url.trim().is_empty() {
                cfg.trade_api_url = url.trim().to_owned();
            }
        }
        if let Ok(dir) = std::env::var("NEOBOT_DATA_DIR") {
            if !dir.trim().is_empty() {
                cfg.data_dir = PathBuf::from(dir.trim());
                cfg.workspace_dir = cfg.data_dir.join("workspace");
            }
        }
        if let Ok(mode) = std::env::var("NEOBOT_POLICY") {
            cfg.policy_mode = PolicyMode::parse(&mode).ok_or_else(|| {
                NtBotError::Invalid(format!("unknown NEOBOT_POLICY '{}'", mode.trim()))
            })?;
        }
        if let Ok(ui) = std::env::var("NEOBOT_UI") {
            cfg.ui_mode = UIMode::parse(&ui).ok_or_else(|| {
                NtBotError::Invalid(format!("unknown NEOBOT_UI '{}' (期望 nth/dsh)", ui.trim()))
            })?;
        }
        if use_engine_env {
            if let Ok(engine) = std::env::var("NEOBOT_ENGINE") {
                let trimmed = engine.trim();
                if trimmed == "crystal" {
                    // crystal：对外单模型 `neotrix-crystal` 的 OpenAI 兼容端点。
                    // ⛔ 不吃 `NEOBOT_BASE_URL` 的缺省值（那是 Ollama :11434）——
                    // 显式选了 crystal 却被静默打到 Ollama 是自相矛盾的引擎键。
                    // 优先序：`CRYSTAL_BASE_URL` > `CRYSTAL_PORT` > crystal 缺省；
                    // 显式的 `NEOBOT_BASE_URL` 仅当它确实是 crystal 端点时才采纳。
                    let explicit_base = std::env::var("NEOBOT_BASE_URL")
                        .ok()
                        .map(|v| v.trim().to_owned())
                        .filter(|v| !v.is_empty());
                    let base_url = if let Some(raw) = std::env::var("CRYSTAL_BASE_URL")
                        .ok()
                        .map(|v| v.trim().to_owned())
                        .filter(|v| !v.is_empty())
                    {
                        raw.trim_end_matches('/').to_owned()
                    } else if let Some(port) = std::env::var("CRYSTAL_PORT")
                        .ok()
                        .map(|v| v.trim().to_owned())
                        .filter(|v| !v.is_empty())
                    {
                        format!("http://127.0.0.1:{port}/v1")
                    } else if let Some(b) = explicit_base
                        .as_deref()
                        .filter(|b| crate::nt_provider::crystal_shaped(b))
                    {
                        b.trim_end_matches('/').to_owned()
                    } else if let Some(b) = explicit_base {
                        return Err(NtBotError::Invalid(format!(
                            "NEOBOT_ENGINE=crystal conflicts with explicit NEOBOT_BASE_URL \
                             '{b}' (not a crystal endpoint); set CRYSTAL_BASE_URL for crystal, \
                             or use NEOBOT_ENGINE=http to speak that endpoint directly"
                        )));
                    } else {
                        crate::nt_provider::DEFAULT_CRYSTAL_BASE_URL.to_owned()
                    };
                    let model = std::env::var("NEOBOT_MODEL").unwrap_or_default().trim().to_owned();
                    cfg.engine = EngineKind::Crystal {
                        base_url,
                        model: if model.is_empty() {
                            crate::nt_provider::NEOTRIX_CORE_MODEL.to_owned()
                        } else {
                            model
                        },
                    };
                } else if trimmed == "http" {
                    let (http, _) = crate::nt_http_engine::HttpEngineConfig::from_env()?;
                    cfg.engine = EngineKind::Http {
                        base_url: http.base_url,
                        model: http.model,
                    };
                } else if trimmed == "opencode" {
                    let model = std::env::var("NEOBOT_MODEL")
                        .unwrap_or_default()
                        .trim()
                        .to_owned();
                    cfg.engine = EngineKind::Opencode {
                        model: if model.is_empty() {
                            crate::nt_engine::DEFAULT_ZEN_MODEL.to_owned()
                        } else {
                            model
                        },
                    };
                } else if !trimmed.is_empty() && trimmed != "echo" {
                    cfg.engine = EngineKind::Cli {
                        command: trimmed.to_owned(),
                    };
                }
            }
        }
        cfg.validate()?;
        Ok(cfg)
    }

    /// 校验 + 建目录 (幂等).
    pub fn validate(&self) -> Result<(), NtBotError> {
        if self.max_steps == 0 || self.max_steps > 32 {
            return Err(NtBotError::Invalid(format!(
                "max_steps {} out of range 1..=32",
                self.max_steps
            )));
        }
        // 预算必须嵌套（rish 律：单次超轮、轮超任务即非法配置）。
        let budget = self.write_budget;
        if !(budget.max_single_write_bytes > 0
            && budget.max_single_write_bytes <= budget.max_turn_write_bytes
            && budget.max_turn_write_bytes <= budget.max_task_write_bytes)
        {
            return Err(NtBotError::Invalid(format!(
                "write_budget must nest single({}) <= turn({}) <= task({})",
                budget.max_single_write_bytes,
                budget.max_turn_write_bytes,
                budget.max_task_write_bytes
            )));
        }
        std::fs::create_dir_all(&self.data_dir)?;
        std::fs::create_dir_all(&self.workspace_dir)?;
        Ok(())
    }

    /// SQLite 文件路径.
    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("neobot.db")
    }
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

#[cfg(test)]
mod tests {
    use super::NeobotConfig;

    #[test]
    fn rejects_bad_max_steps() {
        let mut cfg = NeobotConfig {
            data_dir: crate::nt_testutil::temp_dir("test-bad"),
            workspace_dir: crate::nt_testutil::temp_dir("test-bad-ws"),
            policy_mode: super::PolicyMode::Enforce,
            human_has_control: false,
            max_steps: 0,
            engine: super::EngineKind::Echo,
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: super::default_write_budget(),
            dsh_api_url: String::new(),
            trade_api_url: String::new(),
            ui_mode: super::UIMode::default(),
        };
        assert!(cfg.validate().is_err());
        cfg.max_steps = 33;
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn rejects_unnested_budget() {
        let mut cfg = NeobotConfig::default_local().expect("default");
        cfg.write_budget.max_single_write_bytes = cfg.write_budget.max_turn_write_bytes + 1;
        assert!(cfg.validate().is_err());
        cfg.write_budget = super::default_write_budget();
        assert!(cfg.validate().is_ok());
    }

    /// 真路缺省（2026-10-19 真窗实测修正）：`default_local` 是 CLI/桌面壳的
    /// **实际装载基座**（`load_config = from_env → default_local`）—— 只测
    /// `PolicyMode::default()` 盯不住它（本条曾漏，真窗「当前」行显示旧档）。
    #[test]
    fn default_local_policy_is_smart() {
        let cfg = NeobotConfig::default_local().expect("default");
        assert_eq!(cfg.policy_mode, super::PolicyMode::Smart, "真路缺省即智能");
        assert_eq!(cfg.policy_mode, super::PolicyMode::default());
    }

    /// F2 梯度真值表（全组合；改语义先改这里，门只消费不复述）。
    #[test]
    fn grade_truth_table() {
        use super::PolicyMode as M;
        // executes(allowed, asked, reversible).
        for m in [M::Auto, M::Enforce] {
            assert!(m.executes(true, false, true), "{m:?} 放行即执行");
            assert!(m.executes(true, false, false), "{m:?} 不看可逆");
            assert!(!m.executes(false, true, true), "{m:?} 问即不执行");
            assert!(!m.executes(false, false, true), "{m:?} 拒即不执行");
        }
        // Smart（缺省，2026-10-18 指令）：规则放行即执行；问不冻轮（挂批续行）；
        // 拒停轮。与 Auto 的唯一行为差 = blocks 的 Ask 分支（Smart 不停轮）。
        assert!(M::Smart.executes(true, false, true), "智能：放行即执行");
        assert!(M::Smart.executes(true, false, false), "智能：不按可逆性二次分叉");
        assert!(!M::Smart.executes(false, true, true), "智能：问即不执行（转挂批）");
        assert!(!M::Smart.executes(false, false, true), "智能：拒即不执行");
        assert!(!M::Smart.blocks(false, true, false), "智能：问转挂批不停轮");
        assert!(M::Smart.blocks(false, false, false), "智能：拒即停轮");
        assert!(!M::Smart.blocks(true, false, true), "智能：照常执行不停轮");
        assert_eq!(M::default(), M::Smart, "缺省即智能（2026-10-18 用户指令）");
        assert_eq!(M::Smart.as_str(), "smart");
        assert_eq!(M::parse("smart"), Some(M::Smart));
        assert!(!M::Manual.executes(true, false, true), "Manual 全 hold");
        assert!(!M::DryRun.executes(true, false, true), "DryRun 影子");
        assert!(M::AcceptEdits.executes(true, false, true), "可逆直行");
        assert!(!M::AcceptEdits.executes(true, false, false), "不可逆 hold");
        assert!(!M::AcceptEdits.executes(false, false, true), "拒仍拒");
        assert!(M::Bypass.executes(false, false, false), "Bypass 全执行");
        assert!(M::Bypass.executes(false, true, false), "Bypass 连问也执行");
        // Plan：批了即干（门只在已批时给 Allow），hold_reason 为 plan-confirm。
        assert!(M::Plan.executes(true, false, true), "Plan 已批即执行");
        assert!(!M::Plan.executes(false, true, true), "Plan 问即不执行");
        assert!(!M::Plan.executes(false, false, true), "Plan 拒即不执行");
        assert!(M::Plan.blocks(false, false, false), "Plan 拒即停");
        assert_eq!(M::Plan.hold_reason(), Some("plan-confirm"));
        // bypassed：只有 Bypass + 未放行才打标。
        assert!(M::Bypass.bypassed(false));
        assert!(!M::Bypass.bypassed(true));
        assert!(!M::Auto.bypassed(false));
        assert!(!M::Plan.bypassed(false));
        // blocks(allowed, asked, will_execute).
        assert!(M::Manual.blocks(true, false, false), "Manual 首 hold 即停");
        assert!(M::Auto.blocks(false, false, false), "Auto 拒停");
        assert!(M::Auto.blocks(false, false, true), "不可能态也停（防复算漂移)");
        assert!(!M::Auto.blocks(true, false, true), "Auto 放行不停");
        assert!(M::AcceptEdits.blocks(false, false, false), "AcceptEdits 拒停");
        assert!(!M::AcceptEdits.blocks(true, false, false), "AcceptEdits hold 不停");
        assert!(!M::Bypass.blocks(false, true, true), "Bypass 永不停");
        assert!(!M::DryRun.blocks(false, false, false), "DryRun 沿旧行为不停");
        assert!(M::Plan.blocks(false, false, false), "Plan 拒即停");
        assert!(!M::Plan.blocks(false, true, false), "Plan 问不停（收草稿）");
        assert!(!M::Plan.blocks(true, false, true), "Plan 放行不停");
        // hold_reason：等人工的三档有。
        assert_eq!(M::Manual.hold_reason(), Some("manual-confirm"));
        assert!(M::AcceptEdits.hold_reason().is_some());
        assert_eq!(M::Plan.hold_reason(), Some("plan-confirm"));
        assert_eq!(M::Auto.hold_reason(), None);
        assert_eq!(M::Bypass.hold_reason(), None);
        assert_eq!(M::DryRun.hold_reason(), None);
        // parse/as_str 互逆；Plan 已有变体。
        for m in [M::Smart, M::Enforce, M::DryRun, M::Manual, M::AcceptEdits, M::Auto, M::Bypass, M::Plan] {
            assert_eq!(M::parse(m.as_str()), Some(m), "{m:?} 往返");
        }
        assert_eq!(M::parse("plan"), Some(M::Plan), "Plan 已有变体，可解析");
        assert_eq!(M::parse("ENFORCE"), None, "大小写不猜");
        // 七档表（2026-10-18 smart 加入后 = 7）：全部可用，Smart 在首位（缺省档）。
        let grades = M::grade_list();
        assert_eq!(grades.len(), 7);
        assert_eq!(grades[0].id, "smart", "Smart 在首位（缺省档）");
        assert!(grades[0].available);
        let gray: Vec<_> = grades.iter().filter(|g| !g.available).collect();
        assert_eq!(gray.len(), 0, "七档全部可用，无置灰");
        let plan: Vec<_> = grades.iter().filter(|g| g.id == "plan").collect();
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].label, "Plan（先审后干）");
        assert!(plan[0].available);
        assert!(plan[0].reason.is_empty(), "Plan 已开放，无需置灰原因");
    }
}
