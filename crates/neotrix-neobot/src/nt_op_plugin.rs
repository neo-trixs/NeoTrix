//! nt 多操作外部插件 —— 统一热插拔插件接口
//!
//! # 它解决什么
//!
//! 既有 [`super::nt_plugins`] 的 `PluginManifest` 是**单命令**模型
//! （`command` + `args` + `input_schema`），只承载「一个可执行文件 = 一个工具」。
//! 但真实的外部能力引擎是**多操作**的（例：某 office 引擎有 info/convert/
//! docs_read/sheet_read/slides_render/… 十多个子命令），单命令模型表达不了：
//! 要么塞十几个 manifest（工具面爆炸），要么塞一个 manifest 但**无法按 op 路由**。
//!
//! 本模块补的就是这一层：**一个插件 = 一个外部引擎 = 多个具名操作**。
//!
//! # 与既有机制的关系（**不重造**）
//!
//! | 层 | 位置 | 职责 |
//! |---|---|---|
//! | 本模块 | `nt_op_plugin` | 多 op 的声明、发现、op 路由、调用 |
//! | 单命令插件 | [`super::nt_plugins`] | 保持原样，互不干扰（名字空间独立） |
//! | 能力脊柱 | `nt_core_capability_tree::spine` | 能力的**注册/热拔插真源**（register/unregister/replace 已在） |
//!
//! ⛔ 本模块**只做插件层**，不碰脊柱：谁想把一个多 op 引擎注册成「能力」，
//! 由调用方拿 [`spine::CapabilityExecutor`] 去注册 —— 职责单一，热插拔真源唯一。
//!
//! # 契约（fail-closed，无静默降级）
//!
//! - 声明缺 `ops` ⇒ 该插件**不予注册**（不是「注册了但没有操作」）。
//! - 调未知 `op` ⇒ [`OpPluginError::UnknownOp`]，**不**回落到第一个 op。
//! - 子进程失败 ⇒ 原样带上游 stderr 摘要，**不**吞。

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 多 op 插件清单（一个 JSON = 一个外部引擎）。
///
/// 与单命令 [`super::nt_plugins::PluginManifest`] 的区别：本清单用
/// `command` + `ops` 表描述「可执行文件 + 它支持的多个操作」。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpPluginManifest {
    /// 插件名（全局唯一；注册时冲突即拒）。
    pub name: String,
    /// 人/模型可读说明。
    #[serde(default)]
    pub description: Option<String>,
    /// 可执行文件（在 PATH 与 `env` 覆盖目录里找；**不**允许 shell 模板）。
    pub command: String,
    /// 固定前缀参数（op 路由时始终在其后）。
    #[serde(default)]
    pub ops: BTreeMap<String, OpSpec>,
    /// 可选的环境变量名 → 用于覆盖 `command` 的绝对路径（如 `FOO_BIN`）。
    #[serde(default)]
    pub command_env: Option<String>,
}

/// 单个操作的声明。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpSpec {
    /// 传给子命令的子命令名（如 `docs read` 这类含空格的整串）。
    pub subcommand: String,
    /// 人类说明。
    #[serde(default)]
    pub description: Option<String>,
}

/// 插件相关错误。
#[derive(Debug, thiserror::Error)]
pub enum OpPluginError {
    #[error("插件 `{0}` 未注册")]
    NotRegistered(String),
    #[error("插件 `{plugin}` 不支持 op `{op}`（已支持: {supported}）")]
    UnknownOp {
        plugin: String,
        op: String,
        supported: String,
    },
    #[error("插件 `{0}` 声明无效: {1}")]
    InvalidManifest(String, String),
    #[error("插件 `{name}` 已在注册表（热插拔请先 unregister）")]
    AlreadyRegistered { name: String },
    #[error("插件 `{name}` 未在注册表，无法拔除")]
    NotFound { name: String },
    #[error("插件 `{name}` 的可执行文件 `{bin}` 不可用: {reason}")]
    BinaryUnavailable {
        name: String,
        bin: String,
        reason: String,
    },
    #[error("插件 `{name}` 执行 op `{op}` 失败(exit={code:?}): {stderr}")]
    ExecFailed {
        name: String,
        op: String,
        code: Option<i32>,
        stderr: String,
    },
    #[error("插件 `{name}` 的 op `{op}` 输出非合法 JSON: {detail}")]
    NotJson {
        name: String,
        op: String,
        detail: String,
    },
    #[error("IO 错误: {0}")]
    Io(String),
}

fn registry() -> &'static std::sync::RwLock<Vec<OpPluginManifest>> {
    static REG: std::sync::OnceLock<std::sync::RwLock<Vec<OpPluginManifest>>> =
        std::sync::OnceLock::new();
    REG.get_or_init(|| std::sync::RwLock::new(Vec::new()))
}

/// 注册一个多 op 插件。**幂等性**：同名重复注册即报 `AlreadyRegistered`。
pub fn register(manifest: OpPluginManifest) -> Result<(), OpPluginError> {
    // fail-closed：没有 op 的插件不予注册（否则等于注册了一个空插件）。
    if manifest.ops.is_empty() {
        return Err(OpPluginError::InvalidManifest(
            manifest.name.clone(),
            "ops 为空 ⇒ 没有可路由的操作".to_owned(),
        ));
    }
    let mut all = registry()
        .write()
        .map_err(|_| OpPluginError::Io("plugin registry poisoned".to_owned()))?;
    if all.iter().any(|p| p.name == manifest.name) {
        return Err(OpPluginError::AlreadyRegistered {
            name: manifest.name,
        });
    }
    all.push(manifest);
    Ok(())
}

/// 拔除一个插件（热拔插的「拔」）。返回被拔除的清单。
pub fn unregister(name: &str) -> Result<OpPluginManifest, OpPluginError> {
    let mut all = registry()
        .write()
        .map_err(|_| OpPluginError::Io("plugin registry poisoned".to_owned()))?;
    let idx = all
        .iter()
        .position(|p| p.name == name)
        .ok_or_else(|| OpPluginError::NotFound {
            name: name.to_owned(),
        })?;
    Ok(all.remove(idx))
}

/// 已注册插件的清单（只读快照）。
pub fn list() -> Vec<OpPluginManifest> {
    registry().read().map(|g| g.clone()).unwrap_or_default()
}

/// 按名查找。
pub fn lookup(name: &str) -> Option<OpPluginManifest> {
    list().into_iter().find(|p| p.name == name)
}

/// 某插件支持的 op 名（用于能力面自描述）。
pub fn ops_of(name: &str) -> Result<Vec<String>, OpPluginError> {
    let p = lookup(name).ok_or_else(|| OpPluginError::NotRegistered(name.to_owned()))?;
    Ok(p.ops.keys().cloned().collect())
}

/// 解析某插件的可执行文件：`command_env` 指定的绝对路径 → 否则在 PATH 找。
fn resolve_binary(m: &OpPluginManifest) -> Result<PathBuf, OpPluginError> {
    if let Some(var) = &m.command_env {
        if let Ok(p) = std::env::var(var) {
            let pb = PathBuf::from(p);
            if is_executable(&pb) {
                return Ok(pb);
            }
        }
    }
    if let Some(dir) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&dir) {
            let cand = d.join(&m.command);
            if is_executable(&cand) {
                return Ok(cand);
            }
        }
    }
    Err(OpPluginError::BinaryUnavailable {
        name: m.name.clone(),
        bin: m.command.clone(),
        reason: "PATH 中找不到（或 env 覆盖不可执行）".to_owned(),
    })
}

fn is_executable(p: &Path) -> bool {
    match std::fs::metadata(p) {
        Ok(meta) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                meta.permissions().mode() & 0o111 != 0
            }
            #[cfg(not(unix))]
            {
                meta.is_file()
            }
        }
        Err(_) => false,
    }
}

/// 调用某插件的某 op：拼接 `command + subcommand`，stdin 传 JSON，返回 stdout。
///
/// ⛔ 未知 op 直接 `UnknownOp`（**不**猜、不回落）。
pub fn invoke(
    name: &str,
    op: &str,
    input: &serde_json::Value,
) -> Result<serde_json::Value, OpPluginError> {
    let m = lookup(name).ok_or_else(|| OpPluginError::NotRegistered(name.to_owned()))?;
    let spec = m.ops.get(op).ok_or_else(|| OpPluginError::UnknownOp {
        plugin: name.to_owned(),
        op: op.to_owned(),
        supported: m.ops.keys().cloned().collect::<Vec<_>>().join(", "),
    })?;
    let bin = resolve_binary(&m)?;

    let payload = serde_json::to_string(input)
        .map_err(|e| OpPluginError::Io(format!("serialize input: {e}")))?;

    use std::process::{Command, Stdio};
    // 空 subcommand ⇒ 不追加该参数（`cat ""` 会让 cat 去找名为空的文件）
    let mut cmd = Command::new(&bin);
    if !spec.subcommand.trim().is_empty() {
        cmd.arg(&spec.subcommand);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| OpPluginError::BinaryUnavailable {
            name: name.to_owned(),
            bin: m.command.clone(),
            reason: e.to_string(),
        })?;

    if let Some(mut si) = child.stdin.take() {
        use std::io::Write as _;
        si.write_all(payload.as_bytes())
            .map_err(|e| OpPluginError::Io(format!("write stdin: {e}")))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| OpPluginError::Io(format!("wait: {e}")))?;

    if !out.status.success() {
        let mut err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        if err.is_empty() {
            // 上游可能把错误打在 stdout（沿用 genoffice 家族惯例）。
            let so = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            err = if so.is_empty() {
                "(stderr 与 stdout 皆空)".to_owned()
            } else {
                format!("(见 stdout) {:.200}", so)
            };
        }
        return Err(OpPluginError::ExecFailed {
            name: name.to_owned(),
            op: op.to_owned(),
            code: out.status.code(),
            stderr: err,
        });
    }

    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    // 空 stdout 视为「该 op 不产出 JSON」，如实报错而不伪造 {}。
    if stdout.trim().is_empty() {
        return Err(OpPluginError::NotJson {
            name: name.to_owned(),
            op: op.to_owned(),
            detail: "stdout 为空".to_owned(),
        });
    }
    serde_json::from_str(&stdout).map_err(|e| OpPluginError::NotJson {
        name: name.to_owned(),
        op: op.to_owned(),
        detail: e.to_string(),
    })
}

/// 批量调用（同插件多 op），**顺序执行**，任一失败即整体返回 Err。
pub fn invoke_many(
    name: &str,
    ops: &[(&str, &serde_json::Value)],
) -> Result<Vec<serde_json::Value>, OpPluginError> {
    let mut out = Vec::with_capacity(ops.len());
    for (op, input) in ops {
        out.push(invoke(name, op, input)?);
    }
    Ok(out)
}

// ─── 测试 ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// 一个最小可执行「插件」：把 stdin 原样回显成 JSON。用于真跑 invoke。
    fn echo_plugin(name: &str) -> OpPluginManifest {
        OpPluginManifest {
            name: name.to_owned(),
            description: None,
            command: "cat".to_owned(), // cat 把 stdin 原样吐出 → 天然回显
            ops: BTreeMap::from([(
                "echo".to_owned(),
                OpSpec {
                    subcommand: String::new(),
                    description: None,
                },
            )]),
            command_env: None,
        }
    }

    #[test]
    fn 注册后可在表里查到() {
        let n = "t_reg_basic";
        let _ = unregister(n);
        register(echo_plugin(n)).expect("应注册成功");
        assert!(lookup(n).is_some(), "注册后必须可查");
        let _ = unregister(n);
    }

    /// ⛔ 变异证据：去掉 register 里的 `ops.is_empty()` 拒绝 ⇒ 本用例**必须变红**。
    #[test]
    fn 空ops的插件不予注册() {
        let n = "t_empty_ops";
        let _ = unregister(n);
        let mut m = echo_plugin(n);
        m.ops.clear();
        let e = register(m).expect_err("空 ops 必须被拒");
        assert!(matches!(e, OpPluginError::InvalidManifest(..)));
        assert!(lookup(n).is_none(), "被拒的插件不得进注册表");
    }

    /// ⛔ 变异证据：去掉「同名已注册」拒绝 ⇒ 本用例**必须变红**。
    #[test]
    fn 同名重复注册被拒() {
        let n = "t_dup";
        let _ = unregister(n);
        register(echo_plugin(n)).unwrap();
        let e = register(echo_plugin(n)).expect_err("同名重复注册必须被拒");
        assert!(matches!(e, OpPluginError::AlreadyRegistered { .. }));
        let _ = unregister(n);
    }

    /// ⛔ 变异证据：去掉 unregister ⇒ 本用例**必须变红**（热拔插的「拔」失效）。
    #[test]
    fn 拔除后不再可查() {
        let n = "t_unreg";
        let _ = unregister(n);
        register(echo_plugin(n)).unwrap();
        let removed = unregister(n).expect("应能拔除");
        assert_eq!(removed.name, n);
        assert!(lookup(n).is_none(), "拔除后必须查不到");
    }

    #[test]
    fn 拔除不存在的插件报错() {
        let e = unregister("t_never_registered").expect_err("拔除不存在的必须 Err");
        assert!(matches!(e, OpPluginError::NotFound { .. }));
    }

    /// ⛔ 变异证据：未知 op 回落第一个 op（而不是报错）⇒ 本用例**必须变红**。
    #[test]
    fn 未知op明确报错不回落() {
        let n = "t_unknown_op";
        let _ = unregister(n);
        register(echo_plugin(n)).unwrap();
        let e = invoke(n, "no_such_op", &serde_json::json!({})).expect_err("未知 op 必须 Err");
        match e {
            OpPluginError::UnknownOp { op, supported, .. } => {
                assert_eq!(op, "no_such_op");
                assert!(supported.contains("echo"), "错误信息要列出已支持的 op");
            }
            other => panic!("应 UnknownOp，实得 {other:?}"),
        }
        let _ = unregister(n);
    }

    #[test]
    fn 调用不存在的插件报错() {
        let e = invoke("t_ghost", "x", &serde_json::json!({})).expect_err("未注册插件必须 Err");
        assert!(matches!(e, OpPluginError::NotRegistered(..)));
    }

    /// 真跑子进程：`cat` 回显 stdin ⇒ 能验证「stdin 传 JSON、解析回 JSON」全链路。
    #[test]
    fn 真跑子进程回显json() {
        let n = "t_exec_echo";
        let _ = unregister(n);
        register(echo_plugin(n)).unwrap();
        let got =
            invoke(n, "echo", &serde_json::json!({"k":"v"})).expect("cat 应回显并解析成 JSON");
        assert_eq!(got["k"], "v", "stdin 传的原样回来");
        let _ = unregister(n);
    }

    /// 二进制不可用 ⇒ 明确 `BinaryUnavailable`，**不**静默成功。
    #[test]
    fn 二进制缺失明确报错() {
        let n = "t_missing_bin";
        let _ = unregister(n);
        let mut m = echo_plugin(n);
        m.command = "definitely_no_such_binary_xyz".to_owned();
        register(m).unwrap();
        let e = invoke(n, "echo", &serde_json::json!({})).expect_err("缺二进制必须 Err");
        assert!(matches!(e, OpPluginError::BinaryUnavailable { .. }));
        let _ = unregister(n);
    }

    #[test]
    fn ops_of返回已声明的op() {
        let n = "t_ops_of";
        let _ = unregister(n);
        register(echo_plugin(n)).unwrap();
        let ops = ops_of(n).expect("应能列出 op");
        assert_eq!(ops, vec!["echo".to_owned()]);
        let _ = unregister(n);
    }

    /// 批量调用：顺序执行、任一失败整体 Err。
    #[test]
    fn 批量调用顺序执行且失败即整体err() {
        let n = "t_many";
        let _ = unregister(n);
        register(echo_plugin(n)).unwrap();
        let ok = invoke_many(n, &[("echo", &json_of(1)), ("echo", &json_of(2))]).expect("应成功");
        assert_eq!(ok.len(), 2);
        assert!(invoke_many(n, &[("echo", &json_of(1)), ("bad_op", &json_of(2))]).is_err());
        let _ = unregister(n);
    }

    fn json_of(v: u32) -> serde_json::Value {
        serde_json::json!({ "v": v })
    }
}
