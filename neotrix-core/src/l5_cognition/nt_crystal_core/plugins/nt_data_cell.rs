//! DataCell 运行时 —— 有限基 recipe 的首个真执行器（2026-10-20 P1 试点）。
//!
//! ADR：[`docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md`]
//! §6.1（CellManifest）/ §7.2（`check-cell-manifest`）。
//!
//! ## 为什么需要它
//!
//! `config/cell-manifests/` 若只有 JSON 而没有执行器，schema 门就只是
//! 「文件长得像 recipe」—— 正是本仓反复踩的「绿色≠有效」。本模块把
//! **`term = p.pure.kernel` + 封闭 `pipeline` 动词** 真的接进脊柱：
//! 清单是数据，执行是代码，两者同源可对账。
//!
//! ## 首个配方：`nt.flow_filter.pure`
//!
//! - 复用既有纯谓词 [`super::nt_flow_filter::nt_flow_matches`]（不抄第二份匹配逻辑）；
//! - 输入 `{port, proto, host}`，输出 `{match: bool}`；
//! - `p.pure.kernel` 是基里**已有的** pure primitive ⇒ `H_basis` 不增；
//! - 端口 `flow.match.v1` 是**新契约**，但它是 recipe 的产物，不是新 primitive。
//!
//! ## fail-closed
//!
//! 清单缺字段 / 未知 `pipeline.op` / 非 `p.pure.kernel` / 缺 cache /
//! 输入类型不对 ⇒ 一律 `Err`，绝不返回 `{"match": false}` 冒充「已判过」。
//!
//! ## 已知捷径
//!
//! `shortcut: 试点不做 memoization` —— `flow_match` 是 O(1) 纯谓词，缓存只会
//! 增加锁与失效面；清单里的 `cache` 目前是**声明**（schema/H_cache 对账用），
//! 等出现昂贵/非纯 recipe 时再把缓存接到执行路径。
//!
//! 注册面：脊柱 id 用 `data-cell::` 前缀（与 `plugin::` 分开，`/reload` 摘
//! `plugin::` 时不会误摘 DataCell）；插件名录用同一前缀整体替换。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{json, Value};

use nt_core_capability_tree::dispatch::BoxFuture;
use nt_core_capability_tree::spine::{
    global_spine, with_spine, CapabilityDescriptor, CapabilityExecutor, CapabilityHealth,
};

use super::nt_flow_filter::{nt_flow_matches, NtFlowPredicate};
use super::nt_plugin::{replace_crystal_plugin_records_for, PluginRecord};

/// 清单 schema（与 `nt_basis_audit.py` / ADR §6.1 同一字符串）。
pub const CELL_SCHEMA: &str = "nt.cell/v1";
/// 试点只接受这一条基 primitive；新增基 primitive 必须走 ADR，不在这里偷偷加。
pub const PURE_TERM: &str = "p.pure.kernel";
/// `flow_match` 动词产出的契约端口。
pub const FLOW_MATCH_PORT: &str = "flow.match.v1";
/// 脊柱/名录的 DataCell 命名空间（与 `plugin::` 分开，reload 不互摘）。
pub const DATA_CELL_NAMESPACE: &str = "data-cell::";
/// 默认清单目录（相对仓库根；宿主可用 `NT_CELL_MANIFESTS` 覆盖）。
pub const DEFAULT_CELL_DIR: &str = "config/cell-manifests";

#[derive(Debug, Clone, Deserialize)]
struct CellContract {
    input: String,
    output: String,
}

#[derive(Debug, Clone, Deserialize)]
struct CellCache {
    ttl_s: u64,
    evict: String,
}

#[derive(Debug, Clone, Deserialize)]
struct CellCost {
    latency_ms: f64,
    tokens: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct PipelineOp {
    op: String,
    #[serde(default)]
    ports: Vec<u16>,
    #[serde(default)]
    protos: Vec<String>,
    #[serde(default)]
    host_prefixes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct CellManifest {
    schema: String,
    id: String,
    version: String,
    row: String,
    col: String,
    tier: String,
    kind: String,
    trust: String,
    provides: Vec<String>,
    requires: Vec<String>,
    contract: CellContract,
    selftest: String,
    #[serde(default)]
    term: Option<String>,
    #[serde(default)]
    basis_refs: Vec<String>,
    #[serde(default)]
    pipeline: Vec<PipelineOp>,
    fallback: String,
    cache: Option<CellCache>,
    cost: CellCost,
    source_refs: Vec<String>,
    license: String,
}

/// 一个可执行的纯 recipe：清单 + 预编译 descriptor + 谓词。
#[derive(Debug, Clone)]
pub struct DataCell {
    manifest: CellManifest,
    descriptor: CapabilityDescriptor,
    predicate: NtFlowPredicate,
}

impl DataCell {
    /// 从已反序列化的清单构造；所有策略检查在此集中（执行路径不再猜）。
    fn from_manifest(manifest: CellManifest) -> Result<Self, String> {
        if manifest.schema != CELL_SCHEMA {
            return Err(format!(
                "CellManifest.schema 必须是 {CELL_SCHEMA}，实得 {:?}",
                manifest.schema
            ));
        }
        if manifest.id.trim().is_empty() {
            return Err("CellManifest.id 不得为空".to_owned());
        }
        if manifest.version.trim().is_empty() {
            return Err(format!("CellManifest {} version 不得为空", manifest.id));
        }
        if manifest.kind != "recipe" {
            return Err(format!(
                "DataCell 只执行 kind=recipe，实得 {:?}",
                manifest.kind
            ));
        }
        if manifest.term.as_deref() != Some(PURE_TERM) {
            return Err(format!(
                "DataCell 试点只接受 term={PURE_TERM}，实得 {:?}",
                manifest.term
            ));
        }
        if manifest.basis_refs != [PURE_TERM.to_owned()] {
            return Err(format!(
                "DataCell {} 的 basis_refs 必须恰为 [{PURE_TERM}]，实得 {:?}",
                manifest.id, manifest.basis_refs
            ));
        }
        if manifest.provides != [FLOW_MATCH_PORT.to_owned()] {
            return Err(format!(
                "flow_match recipe 的 provides 必须恰为 [{FLOW_MATCH_PORT}]，实得 {:?}",
                manifest.provides
            ));
        }
        if !manifest.requires.is_empty() {
            return Err(format!(
                "纯 recipe {} 不得声明 requires（试点的 flow_match 无外部依赖）",
                manifest.id
            ));
        }
        if manifest.row != "P" || manifest.col != "G" {
            return Err(format!(
                "flow_match recipe 只登记在 P-G（输入安全），实得 {}-{}",
                manifest.row, manifest.col
            ));
        }
        if manifest.tier != "declarative" {
            return Err(format!(
                "试点 recipe 的 tier 必须是 declarative，实得 {:?}",
                manifest.tier
            ));
        }
        if manifest.trust != "first-party" {
            return Err(format!(
                "试点 recipe 的 trust 必须是 first-party，实得 {:?}",
                manifest.trust
            ));
        }
        if manifest.fallback != "deny" {
            return Err(format!(
                "试点 recipe 的 fallback 必须是 deny，实得 {:?}",
                manifest.fallback
            ));
        }
        if manifest.contract.input.trim().is_empty() || manifest.contract.output.trim().is_empty() {
            return Err(format!("CellManifest {} contract 输入/输出不得为空", manifest.id));
        }
        if manifest.selftest.trim().is_empty() {
            return Err(format!("CellManifest {} selftest 不得为空", manifest.id));
        }
        if manifest.source_refs.is_empty() || manifest.license.trim().is_empty() {
            return Err(format!(
                "CellManifest {} 必须声明 source_refs 与 license",
                manifest.id
            ));
        }
        if manifest.cost.latency_ms < 0.0 || manifest.cost.tokens < 0.0 {
            return Err(format!("CellManifest {} cost 不得为负", manifest.id));
        }
        let cache = manifest
            .cache
            .as_ref()
            .ok_or_else(|| format!("CellManifest {} kind=recipe 必须声明 cache", manifest.id))?;
        if cache.ttl_s == 0 || cache.evict != "lru" {
            return Err(format!(
                "CellManifest {} cache 必须是 ttl_s>0 + evict=lru，实得 ttl_s={} evict={:?}",
                manifest.id, cache.ttl_s, cache.evict
            ));
        }
        if manifest.pipeline.len() != 1 {
            return Err(format!(
                "DataCell {} 试点只支持恰好 1 个 pipeline op，实得 {}",
                manifest.id,
                manifest.pipeline.len()
            ));
        }
        let op = &manifest.pipeline[0];
        if op.op != "flow_match" {
            return Err(format!(
                "DataCell {} 未知 pipeline.op={:?}（试点闭集只有 flow_match）",
                manifest.id, op.op
            ));
        }
        let predicate = NtFlowPredicate {
            ports: op.ports.clone(),
            protos: op.protos.clone(),
            host_prefixes: op.host_prefixes.clone(),
        };
        let mut descriptor = CapabilityDescriptor::new(
            format!("{DATA_CELL_NAMESPACE}{}", manifest.id),
            format!(
                "DataCell recipe {} ({}-{}, pure pipeline: flow_match)",
                manifest.id, manifest.row, manifest.col
            ),
        )
        .with_category("capability-cell")
        .with_version(manifest.version.clone())
        .with_license(manifest.license.clone())
        .with_tags(&["cell", "recipe", "pure", "flow_match"])
        .with_input_schema(json!({
            "type": "object",
            "required": ["port", "proto", "host"],
            "properties": {
                "port": {"type": "integer", "minimum": 0, "maximum": 65535},
                "proto": {"type": "string"},
                "host": {"type": "string"}
            },
            "additionalProperties": false
        }));
        descriptor.output_schema = Some(json!({
            "type": "object",
            "required": ["match"],
            "properties": {
                "match": {"type": "boolean"}
            },
            "additionalProperties": false
        }));
        Ok(Self {
            manifest,
            descriptor,
            predicate,
        })
    }

    /// 从 JSON 文本构造（清单文件 / 测试夹具共用）。
    pub fn from_json_str(text: &str) -> Result<Self, String> {
        let manifest: CellManifest = serde_json::from_str(text)
            .map_err(|e| format!("CellManifest 反序列化失败: {e}"))?;
        Self::from_manifest(manifest)
    }

    /// 清单 id（不含 `data-cell::` 前缀）。
    pub fn manifest_id(&self) -> &str {
        &self.manifest.id
    }

    /// 脊柱 id（含 `data-cell::` 前缀）。
    pub fn id(&self) -> &str {
        &self.descriptor.id
    }

    /// 同步求值；`execute` 只是把它包成 `BoxFuture`。
    ///
    /// 入参必须严格是 `{port: u64, proto: str, host: str}`；缺项/类型错
    /// ⇒ `Err`（fail-closed，不把「没判」冒充成 `match:false`）。
    pub fn evaluate(&self, input: &Value) -> Result<Value, String> {
        let object = input
            .as_object()
            .ok_or_else(|| "input 必须是对象".to_owned())?;
        if object
            .keys()
            .any(|key| !matches!(key.as_str(), "port" | "proto" | "host"))
        {
            return Err("input 含未知字段（只允许 port/proto/host）".to_owned());
        }
        let port = object
            .get("port")
            .and_then(Value::as_u64)
            .ok_or_else(|| "input.port 必须是 0..65535 的整数".to_owned())?;
        let port = u16::try_from(port)
            .map_err(|_| "input.port 超出 u16 范围（0..65535）".to_owned())?;
        let proto = object
            .get("proto")
            .and_then(Value::as_str)
            .ok_or_else(|| "input.proto 必须是字符串".to_owned())?;
        let host = object
            .get("host")
            .and_then(Value::as_str)
            .ok_or_else(|| "input.host 必须是字符串".to_owned())?;
        let matched = nt_flow_matches(port, proto, host, &self.predicate);
        Ok(json!({ "match": matched }))
    }

    fn to_plugin_record(&self) -> PluginRecord {
        PluginRecord {
            id: self.descriptor.id.clone(),
            version: self.manifest.version.clone(),
            group: "perception".to_owned(),
            apex: "perception".to_owned(),
            composes_from: Vec::new(),
            source_refs: self.manifest.source_refs.clone(),
            speculation_safe: true,
            tool_scope: Vec::new(),
            payload_contract: "flow.verdict.v1".to_owned(),
            fan_out_safe: true,
            tool_quota: 20,
            capabilities: self.manifest.provides.clone(),
            summary: format!(
                "DataCell {}: {} -> {}",
                self.manifest.id, self.manifest.contract.input, self.manifest.contract.output
            ),
        }
    }
}

impl CapabilityExecutor for DataCell {
    fn descriptor(&self) -> CapabilityDescriptor {
        self.descriptor.clone()
    }

    fn execute(&self, input: Value, _session: &str) -> BoxFuture<'static, Result<Value, String>> {
        let result = self.evaluate(&input);
        Box::pin(async move { result })
    }

    fn health(&self) -> CapabilityHealth {
        CapabilityHealth::Healthy
    }
}

/// 读取并校验单个清单文件。
pub fn load_cell_manifest(path: &Path) -> Result<DataCell, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("读取 CellManifest {} 失败: {e}", path.display()))?;
    DataCell::from_json_str(&text)
        .map_err(|e| format!("CellManifest {} 无效: {e}", path.display()))
}

/// 扫描目录内 `*.json` 清单；失败项逐条返回，不因一个坏文件丢掉其余。
///
/// 跳过 `*.selftest.json`（测试夹具不是清单）；本仓把夹具放在
/// `config/cell-selftests/`，此过滤是第二道保险。
pub fn discover_cell_manifests(dir: &Path) -> (Vec<DataCell>, Vec<String>) {
    let mut cells = Vec::new();
    let mut failures = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            failures.push(format!("读取 CellManifest 目录 {} 失败: {e}", dir.display()));
            return (cells, failures);
        }
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| match entry {
            Ok(entry) => Some(entry.path()),
            Err(e) => {
                failures.push(format!("读取目录项失败: {e}"));
                None
            }
        })
        .filter(|path| path.is_file())
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("json"))
        .filter(|path| {
            !path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|name| name.ends_with(".selftest.json"))
        })
        .collect();
    paths.sort();
    for path in paths {
        match load_cell_manifest(&path) {
            Ok(cell) => cells.push(cell),
            Err(e) => failures.push(e),
        }
    }
    (cells, failures)
}

/// 把目录内全部 DataCell 接进脊柱 + 插件名录。
///
/// 返回 `(spine 登记数, 失败表)`。先摘 `data-cell::` 旧项再登记 ⇒
/// 删除清单后不会留下幽灵能力；摘除与重登之间是 fail-closed 窗口。
pub fn register_data_cells(dir: &Path) -> (usize, Vec<String>) {
    let (cells, mut failures) = discover_cell_manifests(dir);
    if let Ok(mut spine) = global_spine().lock() {
        let stale: Vec<String> = spine
            .ids()
            .into_iter()
            .filter(|id| id.starts_with(DATA_CELL_NAMESPACE))
            .collect();
        for id in stale {
            if let Err(e) = spine.unregister(&id, 0) {
                failures.push(format!("摘除旧 DataCell {id} 失败: {e}"));
            }
        }
    } else {
        failures.push("脊柱锁中毒，无法摘除旧 DataCell".to_owned());
    }

    let mut records = Vec::new();
    let mut loaded = 0usize;
    for cell in &cells {
        let id = cell.id().to_owned();
        let exec: Arc<dyn CapabilityExecutor> = Arc::new(cell.clone());
        match with_spine(|spine| spine.replace(exec)) {
            // ⛔ 只有真正进了脊柱才写名录：否则名录会声称一个执行面没有的能力，
            //    正是 ADR 里 `unregistered`/`drift` 要消灭的反向形态。
            Ok(Ok(_old)) => {
                loaded += 1;
                records.push(cell.to_plugin_record());
            }
            Ok(Err(e)) => failures.push(format!("DataCell {id} 脊柱登记失败: {e}")),
            Err(e) => failures.push(format!("DataCell {id} 脊柱不可用: {e}")),
        }
    }
    failures.extend(replace_crystal_plugin_records_for(
        DATA_CELL_NAMESPACE,
        records,
    ));
    (loaded, failures)
}

/// 解析清单目录：`NT_CELL_MANIFESTS` → cwd → 可执行文件旁 → 源码树。
///
/// 返回第一个**存在**的目录；都不存在 ⇒ `None`（调用方报 warning，不假装装载）。
pub fn cell_manifest_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("NT_CELL_MANIFESTS") {
        let path = PathBuf::from(dir);
        if path.is_dir() {
            return Some(path);
        }
    }
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join(DEFAULT_CELL_DIR));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join(DEFAULT_CELL_DIR));
            candidates.push(parent.join("../").join(DEFAULT_CELL_DIR));
            candidates.push(parent.join("../../").join(DEFAULT_CELL_DIR));
        }
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../").join(DEFAULT_CELL_DIR));
    candidates.into_iter().find(|path| path.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nt_core_capability_tree::spine::Spine;

    const MANIFEST: &str =
        include_str!("../../../../../config/cell-manifests/nt.flow_filter.pure.json");
    const SELFTEST: &str =
        include_str!("../../../../../config/cell-selftests/nt.flow_filter.pure.json");

    fn cell() -> DataCell {
        match DataCell::from_json_str(MANIFEST) {
            Ok(cell) => cell,
            Err(e) => panic!("仓库内 CellManifest 应可构造: {e}"),
        }
    }

    #[test]
    fn manifest_parses_and_uses_data_cell_namespace() {
        let cell = cell();
        assert_eq!(cell.manifest_id(), "nt.flow_filter.pure");
        assert_eq!(cell.id(), "data-cell::nt.flow_filter.pure");
        assert_eq!(cell.descriptor().category, "capability-cell");
        assert_eq!(cell.health(), CapabilityHealth::Healthy);
    }

    #[test]
    fn selftest_fixture_cases_match_runtime() {
        let cell = cell();
        let fixture: Value = match serde_json::from_str(SELFTEST) {
            Ok(value) => value,
            Err(e) => panic!("selftest 夹具必须是合法 JSON: {e}"),
        };
        let cases = match fixture.get("cases").and_then(Value::as_array) {
            Some(cases) => cases,
            None => panic!("selftest 夹具缺少 cases 数组"),
        };
        assert!(!cases.is_empty(), "selftest 不能为空");
        for case in cases {
            let name = case
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("<unnamed>");
            let input = case.get("input").cloned().unwrap_or(Value::Null);
            let result = cell.evaluate(&input);
            if case.get("expect_error").and_then(Value::as_bool) == Some(true) {
                assert!(result.is_err(), "case {name} 应 fail-closed");
                continue;
            }
            let expected = case.get("expect").cloned().unwrap_or(Value::Null);
            match result {
                Ok(actual) => assert_eq!(actual, expected, "case {name} 输出不符"),
                Err(e) => panic!("case {name} 不应失败: {e}"),
            }
        }
    }

    #[test]
    fn spine_register_and_execute() {
        let mut spine = Spine::new();
        if let Err(e) = spine.register(Arc::new(cell())) {
            panic!("DataCell 应可登记: {e}");
        }
        assert!(spine.contains("data-cell::nt.flow_filter.pure"));
        let exec = match spine.get("data-cell::nt.flow_filter.pure") {
            Some(exec) => exec,
            None => panic!("登记后应能取回执行器"),
        };
        let input = json!({"port": 443, "proto": "https", "host": "a.example.com"});
        let result = futures::executor::block_on(exec.execute(input, "selftest"));
        assert_eq!(result, Ok(json!({"match": true})));
    }

    #[test]
    fn unknown_pipeline_op_is_rejected() {
        let bad = MANIFEST.replace("\"flow_match\"", "\"shell_exec\"");
        assert!(DataCell::from_json_str(&bad).is_err());
    }

    #[test]
    fn non_pure_term_is_rejected() {
        let bad = MANIFEST.replace("p.pure.kernel", "p.read.kernel");
        assert!(DataCell::from_json_str(&bad).is_err());
    }

    #[test]
    fn invalid_inputs_fail_closed() {
        let cell = cell();
        assert!(cell.evaluate(&json!({"proto": "tcp", "host": "example.com"})).is_err());
        assert!(cell
            .evaluate(&json!({"port": 70000, "proto": "tcp", "host": "example.com"}))
            .is_err());
        assert!(cell
            .evaluate(&json!({"port": -1, "proto": "tcp", "host": "example.com"}))
            .is_err());
        assert!(cell
            .evaluate(&json!({"port": 80, "proto": 80, "host": "example.com"}))
            .is_err());
        assert!(cell
            .evaluate(&json!({"port": 80, "proto": "tcp", "host": "example.com", "extra": true}))
            .is_err());
        assert!(cell.evaluate(&json!(["not", "an", "object"])).is_err());
    }
}
