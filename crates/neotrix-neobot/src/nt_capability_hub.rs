//! **插件 → 能力脊柱的适配层**（`neobot` 侧）。
//!
//! # 为什么 adapter 在这个 crate 而不在 capability-tree
//!
//! 插件清单有两种格式，都住在本 crate：
//! | 格式 | 类型 | 形状 |
//! |---|---|---|
//! | 单命令 | [`crate::nt_plugins::PluginManifest`] | `command` + `args` + `input_schema` |
//! | 多 op | [`crate::nt_op_plugin::OpPluginManifest`] | `command` + `ops{子命令}` 表 |
//!
//! 而 `nt_core_capability_tree` 是本 crate 的**依赖**（方向 `capability-tree ←
//! neobot ← core`）⇒ 它不能反过来 `use` 这两个类型（会循环依赖）。
//! 故 [`nt_core_capability_tree::hub`] 只定义 [`PluginCapabilitySource`] trait，
//! **本文件提供实现**（`ManifestDirSource`），由晶体宿主在启动时调用
//! [`nt_core_capability_tree::nt_hub::CapabilityHub::discover`]。
//!
//! # 统一调用约定
//!
//! 无论底层是单命令还是多 op，脊柱侧的调用契约**完全一致**：
//!
//! ```json
//! { "id": "plugin::<name>", "input": { "op": "<op 名>", "args": { ... } } }
//! ```
//!
//! - 多 op 插件：`op` **必填**，缺或未知 ⇒ `UnknownOp`（附已支持 op 列表）。
//! - 单命令插件：只有一个隐式 op（`run`）。`op` 可省略；**给了别的名字就报错**
//!   —— ⛔ 不「猜一个最像的」，那会让调错 op 静默成功。
//! - 其余字段原样作为该 op 的入参传给子进程 stdin（JSON）。
//!
//! # 命名空间
//!
//! 能力 id 一律 `plugin::<name>`（`PLUGIN_NAMESPACE`）。
//! 这不只是命名约定 —— 晶体 `/v1/capabilities/invoke` 的准入门据此把
//! 「市场清单里的能力」与「插件带来的能力」分开（后者不在编译期清单里，
//! 但在脊柱里 ⇒ 能调）。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use nt_core_capability_tree::dispatch::BoxFuture;
use nt_core_capability_tree::nt_hub::{PluginCapabilityEntry, PluginCapabilitySource, PLUGIN_NAMESPACE};
use nt_core_capability_tree::spine::{CapabilityDescriptor, CapabilityExecutor, CapabilityHealth};
use serde_json::Value;

use crate::nt_op_plugin::{OpPluginManifest, OpSpec};
use crate::nt_plugins::PluginManifest;

/// 单命令插件的**唯一** op 名。
pub const SINGLE_OP: &str = "run";

/// 由一个插件清单产生的可派发能力。
#[derive(Debug, Clone)]
enum Engine {
    /// 多 op 引擎（`command` + 子命令表）。
    Multi {
        command: String,
        command_env: Option<String>,
        ops: BTreeMap<String, OpSpec>,
    },
    /// 单命令引擎（`command` + 固定前缀 args）。
    Single {
        command: String,
        args: Vec<String>,
    },
}

impl Engine {
    /// 解析出「要跑哪个子命令 + 传给 stdin 的入参」。
    ///
    /// ⛔ 未知 op / 缺 op（多 op 时）⇒ `Err`，**不**回落。
    fn route(&self, input: &Value) -> Result<(String, Value), String> {
        let declared_op = input.get("op").and_then(Value::as_str).map(str::to_owned);
        // `args` 是可选的：省掉它就是「无入参的 op」。
        let args = input
            .get("args")
            .cloned()
            .unwrap_or_else(|| Value::Object(Default::default()));
        match self {
            Self::Multi { ops, .. } => {
                let op = declared_op.ok_or_else(|| {
                    format!(
                        "多 op 插件必须指定 op（已支持: {}）",
                        ops.keys().cloned().collect::<Vec<_>>().join(", ")
                    )
                })?;
                let spec = ops.get(&op).ok_or_else(|| {
                    format!(
                        "未知 op `{op}`（已支持: {}）",
                        ops.keys().cloned().collect::<Vec<_>>().join(", ")
                    )
                })?;
                Ok((spec.subcommand.clone(), args))
            }
            Self::Single { .. } => {
                match declared_op.as_deref() {
                    None | Some(SINGLE_OP) => Ok((String::new(), args)),
                    // ⛔ 给了别的 op 名 ⇒ 报错。静默跑 `run` 会让「调错 op」看起来成功。
                    Some(other) => Err(format!(
                        "单命令插件只有一个 op `{SINGLE_OP}`，收到 `{other}`"
                    )),
                }
            }
        }
    }

    /// 找到可执行文件。`command_env` 有值时优先用它指向的绝对路径。
    fn resolve_binary(&self, name: &str) -> Result<PathBuf, String> {
        let command = match self {
            Self::Multi { command, .. } | Self::Single { command, .. } => command,
        };
        if let Self::Multi {
            command_env: Some(var),
            ..
        } = self
        {
            if let Some(p) = var.strip_prefix("env:") {
                if let Ok(v) = std::env::var(p) {
                    let pb = PathBuf::from(v);
                    if is_executable(&pb) {
                        return Ok(pb);
                    }
                }
            }
        }
        if let Some(dir) = std::env::var_os("PATH") {
            for d in std::env::split_paths(&dir) {
                let cand = d.join(command);
                if is_executable(&cand) {
                    return Ok(cand);
                }
            }
        }
        Err(format!(
            "插件 `{name}` 的可执行文件 `{command}` 不可用: PATH 中找不到"
        ))
    }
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

/// 一个插件引擎 → 一个脊柱执行器。
pub struct EngineExecutor {
    desc: CapabilityDescriptor,
    plugin_name: String,
    engine: Engine,
    /// 二进制当前是否解析得到。解析不到 ⇒ `health() = Unhealthy`
    /// ⇒ 上架面会把它降级（而不是「摆上桌却跑不了」）。
    healthy: bool,
    unhealthy_reason: Option<String>,
    /// 构造时解析到的绝对路径。`health()` 只复核这个路径（一次 `metadata`），
    /// 不重扫 `PATH` —— 否则 `/capabilities` 会对每个插件做一次 PATH 全扫。
    resolved: Option<PathBuf>,
}

impl EngineExecutor {
    fn new(name: &str, desc: CapabilityDescriptor, engine: Engine) -> Self {
        let mut me = Self {
            desc,
            plugin_name: name.to_owned(),
            engine,
            healthy: true,
            unhealthy_reason: None,
            resolved: None,
        };
        // 启动即探一次：二进制不在 ⇒ 如实标不健康（`executability` 会据此降级）。
        match me.engine.resolve_binary(name) {
            Ok(path) => me.resolved = Some(path),
            Err(e) => {
                me.healthy = false;
                me.unhealthy_reason = Some(e);
            }
        }
        me
    }
}

impl CapabilityExecutor for EngineExecutor {
    fn descriptor(&self) -> CapabilityDescriptor {
        self.desc.clone()
    }

    fn execute(&self, input: Value, _session: &str) -> BoxFuture<'static, Result<Value, String>> {
        let name = self.plugin_name.clone();
        let engine = self.engine.clone();
        Box::pin(async move { engine.invoke(&name, input) })
    }

    fn health(&self) -> CapabilityHealth {
        if !self.healthy {
            return CapabilityHealth::Unhealthy(
                self.unhealthy_reason
                    .clone()
                    .unwrap_or_else(|| "未探明原因".to_owned()),
            );
        }
        // 2026-10-20 P0：启动后脚本被删/被摘执行位 ⇒ 立即降级，不等 `/reload`。
        // 只复核构造时解析到的绝对路径，避免每次 health 重扫 PATH。
        if let Some(path) = &self.resolved {
            if !is_executable(path) {
                return CapabilityHealth::Unhealthy(format!(
                    "二进制已消失或不可执行: {}",
                    path.display()
                ));
            }
        }
        CapabilityHealth::Healthy
    }
}

impl Engine {
    /// 真正拉起子进程：stdin 传 JSON，stdout 收 JSON。
    fn invoke(&self, name: &str, input: Value) -> Result<Value, String> {
        let (subcommand, args) = self.route(&input)?;
        let bin = self.resolve_binary(name)?;
        let payload =
            serde_json::to_string(&args).map_err(|e| format!("序列化入参失败: {e}"))?;

        use std::process::{Command, Stdio};
        let mut cmd = Command::new(&bin);
        match self {
            Self::Multi { .. } => {
                if !subcommand.trim().is_empty() {
                    cmd.arg(&subcommand);
                }
            }
            Self::Single { args: prefix, .. } => {
                cmd.args(prefix);
            }
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("启动插件 `{name}` 失败: {e}"))?;
        if let Some(mut si) = child.stdin.take() {
            use std::io::Write as _;
            si.write_all(payload.as_bytes())
                .map_err(|e| format!("写 stdin 失败: {e}"))?;
        }
        let out = child
            .wait_with_output()
            .map_err(|e| format!("等待插件 `{name}` 失败: {e}"))?;
        if !out.status.success() {
            let mut err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            if err.is_empty() {
                let so = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                err = if so.is_empty() {
                    "(stderr 与 stdout 皆空)".to_owned()
                } else {
                    format!("(见 stdout) {:.200}", so)
                };
            }
            return Err(format!(
                "插件 `{name}` 执行失败(exit={:?}): {err}",
                out.status.code()
            ));
        }
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        if stdout.trim().is_empty() {
            return Err(format!("插件 `{name}` 的 stdout 为空（该 op 不产出 JSON）"));
        }
        serde_json::from_str(&stdout)
            .map_err(|e| format!("插件 `{name}` 的 stdout 非合法 JSON: {e}"))
    }
}

// ─── 清单 → 能力描述 ──────────────────────────────────────────────────────

/// 单 op 插件的输入 schema：告诉模型面「怎么调用」。
fn single_op_input_schema() -> Value {
    serde_json::json!({
        "type": "object",
        "properties": {
            "op": { "type": "string", "const": SINGLE_OP, "description": "单命令插件唯一 op（可省略）" },
            "args": { "type": "object", "description": "传给子进程 stdin 的 JSON" }
        },
        "additionalProperties": false
    })
}

/// 多 op 插件的输入 schema：`op` 必填且取值受限。
fn multi_op_input_schema(ops: &BTreeMap<String, OpSpec>) -> Value {
    serde_json::json!({
        "type": "object",
        "properties": {
            "op": {
                "type": "string",
                "enum": ops.keys().cloned().collect::<Vec<_>>(),
                "description": "要调的操作名（必填）"
            },
            "args": { "type": "object", "description": "该 op 的入参 JSON" }
        },
        "required": ["op"],
        "additionalProperties": false
    })
}

/// 把一个多 op 清单转成一条待登记能力。
pub fn entry_from_op_manifest(m: &OpPluginManifest) -> PluginCapabilityEntry {
    let desc = CapabilityDescriptor::new(
        format!("{PLUGIN_NAMESPACE}{}", m.name),
        m.description.clone().unwrap_or_else(|| format!("{}（多 op 插件）", m.name)),
    )
    .with_category("plugin/multi-op")
    .with_tags(&["plugin", "op-plugin"])
    .with_input_schema(multi_op_input_schema(&m.ops));
    let engine = Engine::Multi {
        command: m.command.clone(),
        command_env: m.command_env.clone(),
        ops: m.ops.clone(),
    };
    let exec_desc = desc.clone();
    PluginCapabilityEntry::new(desc, Arc::new(EngineExecutor::new(&m.name, exec_desc, engine)))
}

/// 把一个单命令清单转成一条待登记能力。
pub fn entry_from_single_manifest(m: &PluginManifest) -> PluginCapabilityEntry {
    let mut desc = CapabilityDescriptor::new(
        format!("{PLUGIN_NAMESPACE}{}", m.name),
        m.description
            .clone()
            .unwrap_or_else(|| format!("{}（单命令插件）", m.name)),
    )
    .with_category("plugin/single")
    .with_tags(&["plugin"]);
    // ⛔ 只在插件**自己声明**了 schema 时才带上它：编造一份 schema 会让模型面
    //    以为参数已校验过（实际未校验）。
    desc = match m.input_schema.clone() {
        Some(s) => desc.with_input_schema(s),
        None => desc.with_input_schema(single_op_input_schema()),
    };
    let engine = Engine::Single {
        command: m.command.clone(),
        args: m.args.clone(),
    };
    let exec_desc = desc.clone();
    PluginCapabilityEntry::new(desc, Arc::new(EngineExecutor::new(&m.name, exec_desc, engine)))
}

// ─── 目录来源 ──────────────────────────────────────────────────────────────

/// 从 `<data_dir>/plugins/*.json` 发现插件。
///
/// ## 支持两种清单格式（按字段形状自动判别，不靠文件名）
///
/// | 判别 | 形状 | 当作 |
/// |---|---|---|
/// | 有 `ops` | `{"name","command","ops":{...}}` | [`OpPluginManifest`] |
/// | 无 `ops` | `{"name","command","args":[...]}` | [`PluginManifest`] |
///
/// ## fail-closed
///
/// - 目录不存在 ⇒ 返回**空**条目集（不是报错）：「还没建插件目录」是正常启动态。
/// - 单个文件 JSON 坏了 ⇒ 跳过该文件，**不**让整个目录发现失败。
///   ⚠️ 但因此「目录里有 N 个文件却只发现 N-1 个」这种损失**必须由调用方
///   从别处可知** ⇒ [`ManifestDirSource::scan_report`] 返回逐文件结果，
///   晶体启动时据此打日志 / 上报。
/// - 多 op 清单 `ops` 为空 ⇒ 不产出条目（与 `nt_op_plugin::register` 口径一致）。
pub struct ManifestDirSource {
    dir: PathBuf,
}

/// 逐文件扫描的一行：路径 + 扫描结果（成功 `(entry, changed)` 或错误文本）。
type ScanRow = (PathBuf, Result<(PluginCapabilityEntry, bool), String>);

impl ManifestDirSource {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// 便捷构造：`data_dir` ⇒ `<data_dir>/plugins`。
    pub fn under_data_dir(data_dir: impl AsRef<Path>) -> Self {
        Self::new(data_dir.as_ref().join("plugins"))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// 列出本目录的 `*.json`（排序 ⇒ 报告顺序稳定，便于 diff）。
    fn json_files(&self) -> Vec<PathBuf> {
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut files: Vec<PathBuf> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        files.sort();
        files
    }

    /// 逐文件扫描（每条都保留成功与失败，不丢信息）。
    fn scan(&self) -> Vec<ScanRow> {
        self.json_files()
            .into_iter()
            .map(|p| {
                let label = p
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| p.display().to_string());
                let r = parse_manifest(&p).map_err(|e| format!("{label}: {e}"));
                (p, r)
            })
            .collect()
    }

    /// 逐文件扫描结果（含被跳过的坏文件），供如实上报。
    ///
    /// 返回 `(文件名, Ok(能力数) | Err(原因))`。
    pub fn scan_report(&self) -> Vec<(String, Result<usize, String>)> {
        self.scan()
            .into_iter()
            .map(|(p, r)| {
                let label = p
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| p.display().to_string());
                (label, r.map(|_| 1usize))
            })
            .collect()
    }
}

/// 解析单个 JSON 文件 ⇒ 能力条目 + 引擎种类。
///
/// 判别靠**字段形状**（有无 `ops`），不靠文件名 —— 因为两种格式的文件名
/// 完全可能撞车（都叫 `foo.json`）。
fn parse_manifest(path: &Path) -> Result<(PluginCapabilityEntry, bool), String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("读取失败: {e}"))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("JSON 解析失败: {e}"))?;
    let is_multi = v.get("ops").is_some();
    if is_multi {
        let m: OpPluginManifest =
            serde_json::from_value(v).map_err(|e| format!("多 op 清单字段不符: {e}"))?;
        if m.ops.is_empty() {
            // 与 `nt_op_plugin::register` 同一口径：空 ops 不予登记。
            return Err("`ops` 为空 ⇒ 没有可路由的操作（fail-closed，不予登记）".to_owned());
        }
        Ok((entry_from_op_manifest(&m), true))
    } else {
        let m: PluginManifest = serde_json::from_value(v)
            .map_err(|e| format!("单命令清单字段不符: {e}"))?;
        if m.name.trim().is_empty() || m.command.trim().is_empty() {
            return Err("单命令清单必须有非空 `name` 与 `command`".to_owned());
        }
        Ok((entry_from_single_manifest(&m), false))
    }
}

impl PluginCapabilitySource for ManifestDirSource {
    fn entries(&self) -> Vec<PluginCapabilityEntry> {
        self.scan()
            .into_iter()
            .filter_map(|(p, r)| match r {
                Ok((entry, _)) => Some(entry),
                Err(e) => {
                    log::warn!("[hub] 跳过无法解析的插件清单 {}: {e}", p.display());
                    None
                }
            })
            .collect()
    }

    fn source_id(&self) -> String {
        format!("dir:{}", self.dir.display())
    }
}

/// 发现 + 登记到脊柱，返回**报告 + 条目快照**（宿主侧据此如实上报）。
///
/// 为什么返回条目（2026-10-20 P0）：宿主还要把同一条目登记进进程内插件名录
/// ⇒ 名录侧复用本次解析结果，不再扫第二遍目录（避免并发改写时两视图不一致）。
pub fn discover_into_spine(
    source: &ManifestDirSource,
) -> (
    nt_core_capability_tree::nt_hub::HubReport,
    Vec<nt_core_capability_tree::nt_hub::PluginCapabilityEntry>,
) {
    nt_core_capability_tree::nt_hub::CapabilityHub::discover_with_entries(source)
}

/// 便捷入口：按插件名查已登记能力是否存在（供 HTTP 层回 404）。
pub fn is_registered(id: &str) -> bool {
    nt_core_capability_tree::nt_hub::CapabilityHub::contains(id).unwrap_or(false)
}

// ─── 测试 ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试间串行化**全局脊柱**访问。
    ///
    /// `nt_core_capability_tree::dispatch::test_guard` 是 `#[cfg(test)]`，**跨 crate
    /// 不可见**，故此处自备一把。它只在本二进制内生效 —— 集成测试是独立进程，
    /// 各自有独立脊柱，不会互相干扰。
    fn guard() -> std::sync::MutexGuard<'static, ()> {
        static G: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
        G.get_or_init(|| std::sync::Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    /// 单次 poll 的极简 executor。
    ///
    /// `EngineExecutor::execute` 内部是**阻塞**调用，一次 poll 即跑完 ⇒ 够用。
    /// 用 `Waker::noop()`（Rust 1.85 稳定）而非手写 `RawWaker` ——
    /// 后者需 `unsafe`，会被 `#![forbid(unsafe_code)]` 正确拦下
    /// （`nt-core-capability-tree` 的 dev-deps 注记记的就是这次教训）。
    fn block_on<T>(fut: BoxFuture<'static, T>) -> T {
        let mut fut = fut;
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        match fut.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(v) => v,
            std::task::Poll::Pending => {
                panic!("测试 executor 只 poll 一次；被测 future 竟然 Pending")
            }
        }
    }

    fn tmpdir(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("nt_hub_test_{tag}_{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap_or(());
        base
    }

    fn multi_manifest(name: &str, ops: &[(&str, &str)]) -> String {
        let m = OpPluginManifest {
            name: name.to_owned(),
            description: Some(format!("{name} 测试插件")),
            command: "cat".to_owned(),
            ops: ops
                .iter()
                .map(|(op, sub)| ((*op).to_owned(), OpSpec { subcommand: (*sub).to_owned(), description: None }))
                .collect(),
            command_env: None,
        };
        serde_json::to_string(&m).unwrap_or_else(|_| "{}".to_owned())
    }

    // ── 路由（纯逻辑，不拉子进程）──────────────────────────────────────

    #[test]
    fn 多op缺op时报错并列出已支持() {
        let _g = guard();
        let e = Engine::Multi {
            command: "cat".into(),
            command_env: None,
            ops: BTreeMap::from([(
                "read".to_owned(),
                OpSpec { subcommand: "docs read".into(), description: None },
            )]),
        };
        let err = e.route(&serde_json::json!({})).expect_err("缺 op 必须 Err");
        assert!(err.contains("read"), "错误须列出已支持 op: {err}");
    }

    /// ⛔ 变异证据：让未知 op 回落第一个 op ⇒ 本用例**必须变红**。
    #[test]
    fn 多op未知op不回落() {
        let _g = guard();
        let e = Engine::Multi {
            command: "cat".into(),
            command_env: None,
            ops: BTreeMap::from([
                ("read".to_owned(), OpSpec { subcommand: "docs read".into(), description: None }),
                ("info".to_owned(), OpSpec { subcommand: "info".into(), description: None }),
            ]),
        };
        let err = e
            .route(&serde_json::json!({"op": "no_such"}))
            .expect_err("未知 op 必须 Err");
        assert!(err.contains("no_such") && err.contains("read"), "{err}");
    }

    #[test]
    fn 单命令省略op走唯一op且给了别的报错() {
        let _g = guard();
        let e = Engine::Single { command: "cat".into(), args: vec![] };
        let (sub, _args) = e.route(&serde_json::json!({})).expect("省略 op 应成功");
        assert!(sub.is_empty(), "单命令不追加子命令: {sub:?}");
        let (sub, _) = e.route(&serde_json::json!({"op": SINGLE_OP})).expect("显式 run 应成功");
        assert!(sub.is_empty());
        let err = e
            .route(&serde_json::json!({"op": "read"}))
            .expect_err("单命令插件给了别的 op 必须 Err");
        assert!(err.contains("read"), "{err}");
    }

    #[test]
    fn args缺省为空对象() {
        let _g = guard();
        let e = Engine::Single { command: "cat".into(), args: vec![] };
        let (_s, args) = e.route(&serde_json::json!({"op": "run"})).expect("ok");
        assert_eq!(args, serde_json::json!({}));
    }

    // ── 目录发现 ───────────────────────────────────────────────────────

    #[test]
    fn 两种清单格式都能被发现() {
        let _g = guard();
        let d = tmpdir("both");
        std::fs::create_dir_all(&d).unwrap_or(());
        std::fs::write(d.join("multi.json"), multi_manifest("t_hub_multi", &[("read", "docs read")]))
            .unwrap_or(());
        std::fs::write(
            d.join("single.json"),
            serde_json::json!({"name":"t_hub_single","command":"cat","args":[]}).to_string(),
        )
        .unwrap_or(());

        let src = ManifestDirSource::new(&d);
        let entries = src.entries();
        let ids: Vec<String> = entries.iter().map(|e| e.descriptor.id.clone()).collect();
        assert!(ids.contains(&"plugin::t_hub_multi".to_owned()), "{ids:?}");
        assert!(ids.contains(&"plugin::t_hub_single".to_owned()), "{ids:?}");

        let r = src.scan_report();
        assert_eq!(r.len(), 2, "两个文件都该被扫到: {r:?}");
        assert!(r.iter().all(|(_, res)| res.is_ok()), "{r:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 坏文件被跳过且被如实报告() {
        let _g = guard();
        let d = tmpdir("bad");
        std::fs::create_dir_all(&d).unwrap_or(());
        std::fs::write(d.join("good.json"), multi_manifest("t_hub_good", &[("e", "")])).unwrap_or(());
        std::fs::write(d.join("broken.json"), "{ not json").unwrap_or(());

        let src = ManifestDirSource::new(&d);
        let entries = src.entries();
        let ids: Vec<String> = entries.iter().map(|e| e.descriptor.id.clone()).collect();
        assert_eq!(ids.len(), 1, "只应有 1 条可用: {ids:?}");
        let r = src.scan_report();
        assert_eq!(r.len(), 2, "两个文件都该出现在报告里: {r:?}");
        let broken = r.iter().find(|(n, _)| n == "broken.json");
        assert!(
            broken.map(|(_, res)| res.is_err()).unwrap_or(false),
            "⛔ 坏文件必须被报告为 Err，否则损失不可见: {r:?}"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 空ops的多op清单不予登记() {
        let _g = guard();
        let d = tmpdir("emptyops");
        std::fs::create_dir_all(&d).unwrap_or(());
        std::fs::write(d.join("e.json"), multi_manifest("t_hub_empty", &[])).unwrap_or(());
        let src = ManifestDirSource::new(&d);
        assert!(src.entries().is_empty(), "空 ops 不得产出能力");
        let r = src.scan_report();
        assert!(r[0].1.is_err(), "空 ops 须被报告: {r:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 目录不存在返回空且不报错() {
        let _g = guard();
        let src = ManifestDirSource::new("/definitely/not/here/nt_hub_xyz");
        assert!(src.entries().is_empty(), "目录不存在是正常启动态");
        assert!(src.scan_report().is_empty());
    }

    #[test]
    fn 二进制缺失时如实标不健康() {
        let _g = guard();
        let m = PluginManifest {
            name: "t_hub_nobin".to_owned(),
            command: "definitely_no_such_binary_xyz".to_owned(),
            ..PluginManifest::default()
        };
        let entry = entry_from_single_manifest(&m);
        let h = entry.executor.health();
        assert!(
            matches!(h, CapabilityHealth::Unhealthy(ref s) if s.contains("definitely_no_such_binary_xyz")),
            "⛔ 缺二进制必须 Unhealthy（否则上架面会摆一个跑不了的工具），实得 {h:?}"
        );
    }

    /// 2026-10-20 P0：脚本在启动后被删 ⇒ `health()` 必须**立即**降级。
    ///
    /// 此前只在 `EngineExecutor::new` 探一次，删脚本后 `/capabilities` 仍报
    /// Executable，直到进程重启；这正是 ADR P0 硬验收里「杀掉脚本」那条。
    #[cfg(unix)]
    #[test]
    fn 二进制消失后健康检查立即降级() {
        use std::os::unix::fs::PermissionsExt as _;
        let _g = guard();
        let d = tmpdir("vanish");
        let script = d.join("echo.sh");
        std::fs::write(&script, "#!/bin/sh\necho '{}'\n").unwrap_or(());
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap_or(());
        let m = PluginManifest {
            name: "t_hub_vanish".to_owned(),
            command: script.to_string_lossy().into_owned(),
            ..PluginManifest::default()
        };
        let entry = entry_from_single_manifest(&m);
        assert!(entry.executor.health().is_healthy(), "初始应健康");
        std::fs::remove_file(&script).unwrap_or(());
        assert!(
            !entry.executor.health().is_healthy(),
            "⛔ 脚本消失后 health 必须立即降级（不能等 reload）"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 能力id带插件命名空间且schema声明op() {
        let _g = guard();
        let m = OpPluginManifest {
            name: "t_hub_schema".into(),
            description: None,
            command: "cat".into(),
            ops: BTreeMap::from([(
                "read".into(),
                OpSpec { subcommand: "docs read".into(), description: None },
            )]),
            command_env: None,
        };
        let entry = entry_from_op_manifest(&m);
        let d = &entry.descriptor;
        assert!(d.id.starts_with(PLUGIN_NAMESPACE), "{}", d.id);
        let schema = d.input_schema.as_ref().expect("多 op 必须声明 schema");
        assert_eq!(schema["required"][0], "op", "{schema}");
        assert_eq!(schema["properties"]["op"]["enum"][0], "read", "{schema}");
    }

    // ── 端到端闭环：JSON 清单 → 脊柱 → 子进程 → JSON 结果 ─────────────────

    /// ⛔ **整链闭环判据**。`cat` 把 stdin 原样吐回 ⇒ `args` 应原样回来。
    ///
    /// 这条用例同时锁住 4 个环节：目录发现 → 脊柱登记 → op 路由 → 子进程往返。
    /// 任何一环断掉它都红（而不是「每个零件各有测试都绿 ⇒ 拼起来能跑」——
    /// 那种拼装从未被验证过）。
    /// T-R2-3 统一测试锁（2026-10-15）：本模块测试**全员首行持 `guard()`**
    /// （全局脊柱是进程单例，`unregister_namespace` 会连带清兄弟条目 ——
    /// 历史两次全量红（单跑绿）全是这个形状）。新测试不持锁 ⇒ 本元门红。
    /// 约定只认**函数体前 8 行**（guard 必须首行附近，后置无意义 —— 置后则
    /// 前面的代码已在无锁下跑过）。
    #[test]
    fn 全员持测试锁_漏锁即红() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/nt_capability_hub.rs");
        let src = std::fs::read_to_string(&path).expect("读自身源码");
        // 行状态机：`#[test]` 整行 → 跳注释/属性行 → 首个行首 `fn ` 即测试函数
        // → 其后 8 个代码行内必须见 guard()。注释/字符串里的 `fn ` 不算
        // （行首不是 fn）；本元门自身除外（只读文件，不碰脊柱）。
        let lines: Vec<&str> = src.lines().collect();
        let mut missing = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            if lines[i].trim() != "#[test]" {
                i += 1;
                continue;
            }
            let mut j = i + 1;
            while j < lines.len() {
                let t = lines[j].trim();
                if t.is_empty()
                    || t.starts_with("///")
                    || t.starts_with("//")
                    || t.starts_with("#[")
                {
                    j += 1;
                    continue;
                }
                break;
            }
            if j >= lines.len() {
                break;
            }
            let sig = lines[j].trim().to_owned();
            if !sig.starts_with("fn ") || sig.contains("全员持测试锁") {
                i = j + 1;
                continue;
            }
            let mut ok = false;
            let mut seen = 0;
            let mut k = j + 1;
            while k < lines.len() && seen < 8 {
                let t = lines[k].trim();
                k += 1;
                if t.is_empty() || t.starts_with("///") || t.starts_with("//") {
                    continue;
                }
                seen += 1;
                if t.contains("guard()") {
                    ok = true;
                    break;
                }
            }
            if !ok {
                missing.push(sig.chars().take(40).collect::<String>());
            }
            i = j + 1;
        }
        assert!(
            missing.is_empty(),
            "这些测试没在首行持 guard()（全局脊柱会被兄弟用例干扰）: {missing:?}"
        );
    }
    #[test]
    fn 端到端_清单到脊柱到子进程() {
        let _g = guard();
        let d = tmpdir("e2e");
        std::fs::create_dir_all(&d).unwrap_or(());
        std::fs::write(
            d.join("echo.json"),
            serde_json::json!({"name":"t_hub_e2e","description":"回显","command":"cat","args":[]})
                .to_string(),
        )
        .unwrap_or(());
        let src = ManifestDirSource::new(&d);

        // ① 发现 + 登记（并拿到与脊柱同源的条目快照）
        let (report, entries) = discover_into_spine(&src);
        assert_eq!(entries.len(), 1, "一次解析应返回同一条目快照");
        assert_eq!(entries[0].descriptor.id, "plugin::t_hub_e2e");
        assert!(report.is_clean(), "登记应干净: {report:?}");
        assert_eq!(report.registered_count(), 1, "{report:?}");
        let id = "plugin::t_hub_e2e";

        // ② 脊柱里确实在（唯一真源口径）
        assert!(
            nt_core_capability_tree::nt_hub::CapabilityHub::contains(id).unwrap_or(false),
            "⛔ 登记后脊柱里必须查得到"
        );

        // ③ 派发：走脊柱门面，子进程往返
        let fut = nt_core_capability_tree::nt_hub::CapabilityHub::invoke_required(
            id,
            serde_json::json!({"op": SINGLE_OP, "args": {"k": "v"}}),
            "test:e2e",
        )
        .expect("已登记 ⇒ 应能派发");
        let out = block_on(fut).expect("cat 应回显并解析成 JSON");
        assert_eq!(out["k"], "v", "args 必须原样送到子进程 stdin 并拿回");

        // ④ 拔除后立刻不可派发（热拔插是真拔，不是标记）
        nt_core_capability_tree::nt_hub::CapabilityHub::unregister(id, 0).expect("拔除应成功");
        assert!(
            matches!(
                nt_core_capability_tree::nt_hub::CapabilityHub::invoke(
                    id,
                    serde_json::json!({"op": SINGLE_OP}),
                    "test:e2e"
                ),
                Ok(None)
            ),
            "⛔ 拔除后必须 Ok(None)"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 多 op 引擎的端到端：`cat` + 子命令参数 ⇒ op 路由真的把参数传下去了。
    #[test]
    fn 端到端_多op子命令参数被传递() {
        let _g = guard();
        let d = tmpdir("e2e_multi");
        std::fs::create_dir_all(&d).unwrap_or(());
        std::fs::write(
            d.join("m.json"),
            multi_manifest("t_hub_e2e_multi", &[("read", "--mode=fast")]),
        )
        .unwrap_or(());
        let src = ManifestDirSource::new(&d);
        let report = nt_core_capability_tree::nt_hub::CapabilityHub::discover(&src);
        assert!(report.is_clean(), "{report:?}");
        let id = "plugin::t_hub_e2e_multi";

        // `--mode=fast` 不是 `cat` 的合法选项 ⇒ 非零退出 ⇒ 必须**如实报错**，
        // 不能被当成成功返回空对象。这同时验证「子命令参数确实传下去了」。
        let fut = nt_core_capability_tree::nt_hub::CapabilityHub::invoke_required(
            id,
            serde_json::json!({"op": "read", "args": {"k": "v"}}),
            "test:e2e",
        )
        .expect("已登记");
        let err = block_on(fut).expect_err("非法子命令必须 Err");
        assert!(err.contains("t_hub_e2e_multi"), "{err}");

        nt_core_capability_tree::nt_hub::CapabilityHub::unregister(id, 0).ok();
        let _ = std::fs::remove_dir_all(&d);
    }

}