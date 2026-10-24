//! Recursive-harness 产物 → 意识核心自我循环的审计与内化。
//!
//! 背景：`plugins/skills/root/recursive-harness/` + `plugins/scripts/ops/nt_harness.py`
//! 定义了「冻结评测面 + held-out 选择 + 棘轮」的自我进化闭环，但闭环产物若只停留在
//! 文件里，意识核心（`ConsciousnessTree`）永远学不到。本模块是**生产接线**：
//!
//! 1. **审计**（`HarnessAuditProbe`）— 每次都从真实产物重算不变量，不信任历史报告：
//!    - surface 的 editable/frozen/always_on 非空（空 frozen = 结构上不可能失败的门）；
//!    - 每个 frozen glob 至少命中 1 个真实文件；
//!    - always-on 文件存在且字符数 ≤ `always_on_max`；
//!    - 每个 run 的账本满足 R=4k / P=3k，标签不重复；
//!    - 已完成 run 的 `selection.json` 必须 `ratchet_ok=true`（棘轮拒绝不得被采用）；
//!    - **最新完成的 run** 的 `frozen.json` 哈希必须与当前文件一致（冻结面被改动 = 红）；
//!    - 采纳条目必须有 `EXPERIENCE.md` 且不含禁用评分标记，且携带 `experience.json`
//!      经验载荷（自我循环的桥）。
//!
//! 2. **内化**（`ingest_into`）— 审计通过时，把已采纳的 harness 作为 NT-META 分支的
//!    `absorbed_capabilities` 同步进树。之后 `run_growth_cycle` 的果实质量/成熟度会
//!    真实消费这些能力（而非另建一套并行状态）。
//!
//! 3. **自检**（`HarnessSurfaceSelfTest`，名 `nt_meta_harness_surface`）— 注册进
//!    lightweight / architecture 两套 SelfTest 表，使审计结果进入分支健康与迷雾治理。
//!
//! 纪律：只读文件、纯确定性、无网络；无 run 时如实报 `runs=0`（不伪造绿），
//! 显式 root 缺 surface 报红，自动发现失败才 `skipped`（安装到无仓环境）。
#![forbid(unsafe_code)]

use crate::l0_substrate::nt_core_self_test::SelfTest;
use crate::l5_cognition::nt_core_consciousness_tree::ConsciousnessTree;
use glob::glob;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// 自我循环消费的分支（harness 治理的是元认知指令面）。
pub const BRANCH: &str = "NT-META";
/// 默认 surface 相对仓库根的路径。
pub const SURFACE_REL: &str = ".neotrix/harness/neotrix-surface.json";
/// 默认 run 目录（相对仓库根）。
pub const RUNS_REL: &str = ".neotrix/harness/runs";
/// SelfTest 名（`nt_meta_` 前缀 ⇒ 计入 NT-META 分支健康）。
pub const SELF_TEST_NAME: &str = "nt_meta_harness_surface";
/// 经验载荷 schema 版本（与 `nt_harness.py adopt` 写出的一致）。
pub const EXPERIENCE_SCHEMA: u64 = 1;

const NT_DOMAINS: [&str; 11] = [
    "NT-CORE", "NT-MIND", "NT-MEMORY", "NT-WORLD", "NT-ACT", "NT-IO", "NT-SHIELD",
    "NT-META", "NT-REPAIR", "NT-GOVERNANCE", "NT-NEXUS",
];
const EXPERIENCE_TYPES: [&str; 6] = [
    "pattern", "rule", "defect", "insight", "cycle", "artifact",
];
/// 与 `nt_harness.py:DEFAULT_MARKERS` 逐字一致（口径漂移会让同一 run 在两个实现下结论不同）。
const DEFAULT_FORBIDDEN_MARKERS: [&str; 7] = [
    "pass_rate",
    "test_pass_rate",
    "n_passed",
    "n_criteria",
    "deterministic_eval_summary",
    "\"expected_label\"",
    "\"gold_label\"",
];
const DEFAULT_ALWAYS_ON_MAX: usize = 12_000;

/// 一次审计的结构化结果。`failures` 空 = 通过；`warnings` 不阻塞。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HarnessAudit {
    /// surface 是否存在且通过静态校验。
    pub surface_ok: bool,
    /// 自动发现根时找不到 surface（安装到非仓环境）→ 不阻塞但也不声称已验证。
    pub skipped: bool,
    /// 发现的 run 目录数（含进行中/失败的历史 run）。
    pub runs: usize,
    /// 已完成（有 selection.json）的 run 数。
    pub completed_runs: usize,
    /// 已采纳的 harness 任务名（library 条目目录名）。
    pub adopted: Vec<String>,
    pub failures: Vec<String>,
    pub warnings: Vec<String>,
}

impl HarnessAudit {
    pub fn ok(&self) -> bool {
        self.failures.is_empty()
    }

    /// 供 MCP status / 日志使用的一行摘要。
    pub fn summary(&self) -> String {
        format!(
            "surface_ok={} runs={} completed={} adopted={} failures={}",
            self.surface_ok,
            self.runs,
            self.completed_runs,
            self.adopted.len(),
            self.failures.len()
        )
    }

    /// 本次审计**没有覆盖**的面（熔炼自 `Cranot/super-hermes` 的约束透明报告）。
    ///
    /// 纪律：只从**实测字段**派生，不写固定话术。每个条目都对应一个真实的
    /// 「本次没验」事实，因此不会出现「什么都没查却说全覆盖」。
    pub fn blind_spots(&self) -> Vec<&'static str> {
        let mut gaps = Vec::new();
        if self.skipped {
            // 没找到根 ⇒ 什么都没验，必须最先说。
            gaps.push("surface/run 全部未检查（未发现仓库根）");
            return gaps;
        }
        if !self.surface_ok {
            gaps.push("surface 静态校验未通过，后续 run 审计结论不可信");
        }
        if self.runs == 0 {
            gaps.push("无任何 harness run（未验证实际优化效果）");
        } else if self.completed_runs == 0 {
            gaps.push("有 run 但无已完成 run（未产生可复现的选择结果）");
        }
        if self.adopted.is_empty() && self.completed_runs > 0 {
            gaps.push("有已完成 run 但无采纳条目（经验未沉淀）");
        }
        // 审计只读文件与哈希，不执行模型 ⇒ 质量面永远不在本次覆盖内。
        gaps.push("未评估 harness 的**实际输出质量**（只验结构与不变量）");
        gaps.push("未评估跨域迁移效果（经验库按目录即域，跨域未被验证）");
        gaps
    }

    /// 约束/盲点页脚（super-hermes `/prism-reflect` 的 CONSTRAINT REPORT 形态）。
    ///
    /// 与 `summary()` 的分工：`summary` 说「查到了什么」，本函数说「**没查什么**」。
    /// 两者必须一起看 —— 只报 PASS 不报盲点，正是本项目反复记录的「报 PASS 比报东西更危险」。
    pub fn constraint_footer(&self) -> String {
        let mut out = String::from("CONSTRAINT REPORT\n");
        out.push_str(&format!("查到了: {}\n", self.summary()));
        let gaps = self.blind_spots();
        if gaps.is_empty() {
            out.push_str("未覆盖: （无 —— 但请注意审计仍只验结构与不变量）\n");
        } else {
            out.push_str("未覆盖:\n");
            for gap in gaps {
                out.push_str("- ");
                out.push_str(gap);
                out.push('\n');
            }
        }
        out
    }
}

/// 审计探针。`new(root)` 指定仓库根（缺失 surface 即红）；`discover()` 自动找根
/// （找不到则 `skipped`，避免把安装环境误判成缺陷）。
#[derive(Debug, Clone)]
pub struct HarnessAuditProbe {
    root: Option<PathBuf>,
    require_run: bool,
}

impl HarnessAuditProbe {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: Some(root.into()),
            require_run: false,
        }
    }

    /// 自动发现：从 `CARGO_MANIFEST_DIR` 的父目录向上找 surface；再试 CWD。
    pub fn discover() -> Self {
        let manifest_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let root = find_surface_root(&manifest_root)
            .or_else(|| std::env::current_dir().ok().and_then(|d| find_surface_root(&d)));
        Self {
            root,
            require_run: false,
        }
    }

    /// 严格要求至少一个已完成 run（全链条审计用；生产自检不用，避免空仓常红）。
    pub fn require_run(mut self) -> Self {
        self.require_run = true;
        self
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// 执行审计。永不 panic；所有问题进 `failures` / `warnings`。
    pub fn audit(&self) -> HarnessAudit {
        let Some(root) = self.root.as_deref() else {
            return HarnessAudit {
                skipped: true,
                ..HarnessAudit::default()
            };
        };
        let mut out = HarnessAudit::default();
        let surface_path = root.join(SURFACE_REL);
        let surface = match read_json(&surface_path) {
            Ok(Value::Object(m)) => m,
            Ok(_) => {
                out.failures.push(format!("{SURFACE_REL}: not a JSON object"));
                return out;
            }
            Err(e) => {
                out.failures.push(format!("{SURFACE_REL}: {e}"));
                return out;
            }
        };

        let editable = string_list(&surface, "editable");
        let frozen = string_list(&surface, "frozen");
        let always_on = string_list(&surface, "always_on");
        // 与 `nt_harness.py:load_surface` 同口径：surface 未写 `forbidden_markers`
        // 时回落到同一份默认表（否则「没写」= 这道检查被静默关掉）。
        let markers: Vec<String> = string_list_opt(&surface, "forbidden_markers")
            .unwrap_or_else(|| DEFAULT_FORBIDDEN_MARKERS.iter().map(|s| s.to_string()).collect());
        if editable.is_empty() {
            out.failures.push("surface.editable must be a non-empty list".into());
        }
        if frozen.is_empty() {
            out.failures.push("surface.frozen must be a non-empty list".into());
        }
        if always_on.is_empty() {
            out.failures.push("surface.always_on must be a non-empty list".into());
        }
        // 空 frozen glob = 逐一空集 = 这道门结构上不可能失败 ⇒ 必须红。
        for pat in &frozen {
            match resolve_glob(root, pat) {
                Ok(hits) if hits.is_empty() => out
                    .failures
                    .push(format!("frozen glob matched no file: {pat:?}")),
                Ok(_) => {}
                Err(e) => out.failures.push(e),
            }
        }
        let cap = surface
            .get("always_on_max")
            .and_then(Value::as_u64)
            .map(|v| v as usize)
            .unwrap_or(DEFAULT_ALWAYS_ON_MAX);
        for rel in &always_on {
            let p = root.join(rel);
            match std::fs::read_to_string(&p) {
                Ok(text) => {
                    let chars = text.chars().count();
                    if chars > cap {
                        out.failures.push(format!(
                            "always_on {rel} is {chars} chars > cap {cap}"
                        ));
                    }
                }
                Err(e) => out.failures.push(format!("always_on {rel} unreadable: {e}")),
            }
        }
        out.surface_ok = out.failures.is_empty();

        let runs_rel = surface
            .get("runs_dir")
            .and_then(Value::as_str)
            .unwrap_or(RUNS_REL);
        let runs_dir = root.join(runs_rel);
        let mut run_dirs = list_dirs(&runs_dir);
        run_dirs.sort();
        out.runs = run_dirs.len();

        // 先收集每个 run 的审计摘要，再判定「最新已完成」做冻结哈希复核。
        let mut completed: Vec<(String, String)> = Vec::new(); // (selected_at, dir)
        for dir in &run_dirs {
            let completed_now = audit_run(root, dir, &mut out, &markers);
            if completed_now {
                let selected_at = read_json(&dir.join("selection.json"))
                    .ok()
                    .and_then(|v| v.get("selected_at").and_then(Value::as_str).map(String::from))
                    .unwrap_or_default();
                completed.push((selected_at, dir.to_string_lossy().into_owned()));
                out.completed_runs += 1;
            }
        }

        // 冻结哈希只对最新完成的 run 复核：历史 run 的 frozen 失配是「surface 已演化」，
        // 不是篡改；最新 run 失配 = 当前被采用的结果已不可复现 ⇒ 红。
        if let Some((_, latest)) = completed.iter().max() {
            audit_frozen_hashes(root, Path::new(latest), &mut out);
        } else if self.require_run {
            out.failures
                .push("no completed harness run (selection.json absent) while require_run=true".into());
        }
        out.adopted.sort();
        out.adopted.dedup();
        out
    }
}

fn find_surface_root(start: &Path) -> Option<PathBuf> {
    let mut cur = Some(start);
    for _ in 0..8 {
        let dir = cur?;
        if dir.join(SURFACE_REL).is_file() {
            return Some(dir.to_path_buf());
        }
        cur = dir.parent();
    }
    None
}

fn read_json(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: invalid JSON: {e}", path.display()))
}

fn string_list(map: &serde_json::Map<String, Value>, key: &str) -> Vec<String> {
    string_list_opt(map, key).unwrap_or_default()
}

fn string_list_opt(map: &serde_json::Map<String, Value>, key: &str) -> Option<Vec<String>> {
    map.get(key).and_then(Value::as_array).map(|arr| {
        arr.iter()
            .filter_map(Value::as_str)
            .map(|s| s.to_string())
            .collect()
    })
}

fn resolve_glob(root: &Path, pattern: &str) -> Result<Vec<PathBuf>, String> {
    let joined = root.join(pattern);
    let pat = joined.to_string_lossy().into_owned();
    let entries = glob(&pat).map_err(|e| format!("bad glob {pattern:?}: {e}"))?;
    let mut out = Vec::new();
    for entry in entries {
        match entry {
            Ok(p) if p.is_file() => out.push(p),
            Ok(_) => {}
            Err(e) => return Err(format!("glob {pattern:?} walk error: {e}")),
        }
    }
    Ok(out)
}

fn list_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    rd.filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect()
}

fn sha256_hex(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Sha256::new();
    h.update(&bytes);
    // 不用 `format!("{:x}", h.finalize())`：`GenericArray` 的 `LowerHex` 取决于
    // generic-array 的 feature 集（本仓默认构建下不成立，2026-10-20 rustc 探针实测）。
    // `{:02x}` 逐字节是本仓既有写法（`nt_trade_audit.rs` / `shield_core/receipt.rs`）。
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// 审计单个 run。返回 `true` 表示该 run 已完成（存在 selection.json）。
fn audit_run(
    _root: &Path,
    run_dir: &Path,
    out: &mut HarnessAudit,
    markers: &[String],
) -> bool {
    let name = run_dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| run_dir.display().to_string());

    let run = match read_json(&run_dir.join("run.json")) {
        Ok(v) => v,
        Err(e) => {
            out.failures.push(format!("run {name}: {e}"));
            return false;
        }
    };
    let k = run.get("k").and_then(Value::as_u64).unwrap_or(0);
    if k == 0 {
        out.failures.push(format!("run {name}: k must be >= 1"));
        return false;
    }
    if let Err(e) = audit_ledger(&name, run_dir, k, out) {
        out.failures.push(e);
    }

    let selection_path = run_dir.join("selection.json");
    let completed = selection_path.is_file();
    if completed {
        match read_json(&selection_path) {
            Ok(sel) => {
                if sel.get("ratchet_ok").and_then(Value::as_bool) != Some(true) {
                    out.failures.push(format!(
                        "run {name}: selection.ratchet_ok != true — a rejected candidate must not be adopted"
                    ));
                }
                if sel.get("score").and_then(Value::as_f64).is_none() {
                    out.failures.push(format!("run {name}: selection.score missing/not numeric"));
                }
            }
            Err(e) => out.failures.push(format!("run {name}: {e}")),
        }
    } else {
        out.warnings
            .push(format!("run {name}: no selection.json yet (in progress)"));
    }

    audit_library(&name, run_dir, out, markers);
    completed
}

fn audit_ledger(
    name: &str,
    run_dir: &Path,
    k: u64,
    out: &mut HarnessAudit,
) -> Result<(), String> {
    let path = run_dir.join("ledger.jsonl");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut rollouts: Vec<String> = Vec::new();
    let mut sessions: Vec<String> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(line)
            .map_err(|e| format!("{}:{}: invalid JSON: {e}", path.display(), i + 1))?;
        let kind = v.get("kind").and_then(Value::as_str).unwrap_or("");
        let label = v.get("label").and_then(Value::as_str).unwrap_or("").to_string();
        match kind {
            "rollout" => rollouts.push(label),
            "session" => sessions.push(label),
            other => {
                out.failures
                    .push(format!("run {name}: ledger has unknown kind {other:?}"));
            }
        }
    }
    for (kind, labels) in [("rollout", &rollouts), ("session", &sessions)] {
        let mut seen = std::collections::BTreeSet::new();
        for l in labels {
            if !seen.insert(l.clone()) {
                out.failures.push(format!(
                    "run {name}: duplicate {kind} label {l:?} — one run silently overwrote another"
                ));
            }
        }
    }
    let want_r = 4 * k as usize;
    let want_p = 3 * k as usize;
    if rollouts.len() != want_r || sessions.len() != want_p {
        out.failures.push(format!(
            "run {name}: budget identity violated: R={} (want {want_r}), P={} (want {want_p})",
            rollouts.len(),
            sessions.len()
        ));
    }
    Ok(())
}

fn audit_library(
    name: &str,
    run_dir: &Path,
    out: &mut HarnessAudit,
    markers: &[String],
) {
    let library = run_dir.join("library");
    for domain_dir in list_dirs(&library) {
        let harnesses = domain_dir.join("harnesses");
        for entry in list_dirs(&harnesses) {
            let slug = entry
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let exp = entry.join("EXPERIENCE.md");
            match std::fs::read_to_string(&exp) {
                Ok(body) => {
                    for m in markers {
                        if body.contains(m.as_str()) {
                            out.failures.push(format!(
                                "run {name}: adopted {slug} EXPERIENCE.md contains forbidden marker {m:?} — the library is read by the next task"
                            ));
                        }
                    }
                }
                Err(e) => out.failures.push(format!(
                    "run {name}: adopted {slug} EXPERIENCE.md unreadable: {e}"
                )),
            }
            match read_json(&entry.join("experience.json")) {
                Ok(v) => audit_experience_payload(name, &slug, &v, out),
                Err(e) => out.failures.push(format!(
                    "run {name}: adopted {slug} lacks the self-loop experience.json ({e})"
                )),
            }
            out.adopted.push(slug);
        }
    }
}

fn audit_experience_payload(name: &str, slug: &str, v: &Value, out: &mut HarnessAudit) {
    let schema = v.get("schema").and_then(Value::as_u64).unwrap_or(0);
    if schema != EXPERIENCE_SCHEMA {
        out.failures.push(format!(
            "run {name}: adopted {slug} experience.json schema={schema} (want {EXPERIENCE_SCHEMA})"
        ));
    }
    let sid = v.get("session_id").and_then(Value::as_str).unwrap_or("");
    if sid.trim().is_empty() {
        out.failures.push(format!(
            "run {name}: adopted {slug} experience.json missing session_id"
        ));
    }
    if let Some(dom) = v.get("domain").and_then(Value::as_str) {
        if !NT_DOMAINS.contains(&dom) {
            out.failures.push(format!(
                "run {name}: adopted {slug} experience.json domain {dom:?} is not NT-*"
            ));
        }
    } else {
        out.failures.push(format!(
            "run {name}: adopted {slug} experience.json missing domain (must be NT-*)"
        ));
    }
    let entries = v.get("entries").and_then(Value::as_array);
    match entries {
        Some(arr) if !arr.is_empty() => {
            for (i, e) in arr.iter().enumerate() {
                if e.get("content").and_then(Value::as_str).unwrap_or("").trim().is_empty() {
                    out.failures.push(format!(
                        "run {name}: adopted {slug} experience entry #{i} has empty content"
                    ));
                }
                if e.get("evidence").and_then(Value::as_str).unwrap_or("").trim().is_empty() {
                    out.failures.push(format!(
                        "run {name}: adopted {slug} experience entry #{i} has no evidence (a rumour)"
                    ));
                }
                if let Some(t) = e.get("type").and_then(Value::as_str) {
                    if !EXPERIENCE_TYPES.contains(&t) {
                        out.failures.push(format!(
                            "run {name}: adopted {slug} experience entry #{i} type {t:?} not allowed"
                        ));
                    }
                }
                if let Some(d) = e.get("domain").and_then(Value::as_str) {
                    if !NT_DOMAINS.contains(&d) {
                        out.failures.push(format!(
                            "run {name}: adopted {slug} experience entry #{i} domain {d:?} is not NT-*"
                        ));
                    }
                }
            }
        }
        Some(_) => out
            .failures
            .push(format!("run {name}: adopted {slug} experience.json has no entries")),
        None => out.failures.push(format!(
            "run {name}: adopted {slug} experience.json missing entries[]"
        )),
    }
}

fn audit_frozen_hashes(root: &Path, run_dir: &Path, out: &mut HarnessAudit) {
    let path = run_dir.join("frozen.json");
    let v = match read_json(&path) {
        Ok(v) => v,
        Err(e) => {
            out.failures.push(format!("latest run: {e}"));
            return;
        }
    };
    let Some(map) = v.as_object() else {
        out.failures
            .push("latest run: frozen.json is not an object".into());
        return;
    };
    if map.is_empty() {
        out.failures.push(
            "latest run: frozen.json is empty — verification would be structurally unfailable"
                .into(),
        );
        return;
    }
    for (rel, want) in map {
        let want = want.as_str().unwrap_or("");
        match sha256_hex(&root.join(rel)) {
            Ok(got) if got == want => {}
            Ok(got) => out.failures.push(format!(
                "latest run: frozen file changed since run: {rel} (want {want}, got {got})"
            )),
            Err(e) => out
                .failures
                .push(format!("latest run: frozen file unreadable: {e}")),
        }
    }
}

/// 把已采纳的 harness 同步进树（NT-META 分支的 `absorbed_capabilities`）。
/// 审计失败时**不内化**（红门不产生学习），只返回审计结果供调用方记日志。
pub fn ingest_into(tree: &mut ConsciousnessTree, probe: &HarnessAuditProbe) -> HarnessAudit {
    let audit = probe.audit();
    if audit.skipped || !audit.ok() {
        return audit;
    }
    let caps: Vec<String> = audit
        .adopted
        .iter()
        .map(|slug| format!("harness:{slug}"))
        .collect();
    let pairs: Vec<(&str, &str)> = caps.iter().map(|c| (BRANCH, c.as_str())).collect();
    tree.sync_absorbed_capabilities_from_kb(&pairs);
    audit
}

/// 生产自检：每次意识 tick / 架构审计都会执行（文件读取，无网络/无 cargo）。
pub struct HarnessSurfaceSelfTest {
    probe: HarnessAuditProbe,
    strict_root: bool,
}

impl HarnessSurfaceSelfTest {
    pub fn discover() -> Self {
        Self {
            probe: HarnessAuditProbe::discover(),
            strict_root: false,
        }
    }

    /// 测试/全链条审计用：显式 root，缺 surface 即红。
    pub fn at_root(root: impl Into<PathBuf>) -> Self {
        Self {
            probe: HarnessAuditProbe::new(root),
            strict_root: true,
        }
    }
}

impl SelfTest for HarnessSurfaceSelfTest {
    fn name(&self) -> &str {
        SELF_TEST_NAME
    }

    fn self_test(&self) -> Result<(), Vec<String>> {
        let audit = self.probe.audit();
        if audit.skipped && !self.strict_root {
            return Ok(());
        }
        if audit.ok() {
            Ok(())
        } else {
            // 失败时把盲点页脚一并带上：只报失败不报「本次没查什么」，
            // 会让人以为这些失败就是全部问题（super-hermes 约束透明报告的落点）。
            let mut errors = audit.failures.clone();
            errors.push(audit.constraint_footer());
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_core_consciousness_tree::BranchKind;
    use serde_json::json;
    use std::fs;

    struct Fixture {
        _tmp: tempfile::TempDir,
        root: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let tmp = tempfile::tempdir().expect("tempdir");
            let root = tmp.path().to_path_buf();
            fs::create_dir_all(root.join(".neotrix/harness/runs")).expect("runs dir");
            fs::write(root.join("AGENTS.md"), "# fixture\n").expect("agents");
            fs::write(root.join("eval.rs"), "fn main() {}\n").expect("frozen file");
            let surface = json!({
                "name": "fixture-surface",
                "editable": ["AGENTS.md"],
                "frozen": ["eval.rs"],
                "always_on": ["AGENTS.md"],
                "always_on_max": 100,
                "forbidden_markers": ["pass_rate", "n_passed"],
                "runs_dir": ".neotrix/harness/runs",
            });
            fs::write(
                root.join(SURFACE_REL),
                serde_json::to_string_pretty(&surface).expect("surface json"),
            )
            .expect("surface");
            Self { _tmp: tmp, root }
        }

        fn add_run(&self, name: &str, opts: RunOpts) -> PathBuf {
            let dir = self.root.join(".neotrix/harness/runs").join(name);
            fs::create_dir_all(&dir).expect("run dir");
            fs::write(
                dir.join("run.json"),
                json!({"task": "task-a", "domain": "NT-META", "k": opts.k, "mode": "sequential"})
                    .to_string(),
            )
            .expect("run json");
            let mut ledger = String::new();
            let ledger_k = opts.ledger_k.unwrap_or(opts.k);
            for i in 0..4 * ledger_k {
                ledger.push_str(&json!({"kind": "rollout", "label": format!("r{i}")}).to_string());
                ledger.push('\n');
            }
            for i in 0..3 * ledger_k {
                ledger.push_str(&json!({"kind": "session", "label": format!("s{i}")}).to_string());
                ledger.push('\n');
            }
            if opts.dup_label {
                ledger.push_str(&json!({"kind": "rollout", "label": "r0"}).to_string());
                ledger.push('\n');
            }
            fs::write(dir.join("ledger.jsonl"), ledger).expect("ledger");

            let frozen_hash = sha256_hex(&self.root.join("eval.rs")).expect("hash");
            fs::write(
                dir.join("frozen.json"),
                json!({"eval.rs": frozen_hash}).to_string(),
            )
            .expect("frozen");

            if opts.completed {
                fs::write(
                    dir.join("selection.json"),
                    json!({
                        "chosen": "cand-a",
                        "score": 0.91,
                        "baseline": 0.80,
                        "ratchet_ok": opts.ratchet_ok,
                        "selected_at": "2026-10-20T00:00:00Z",
                    })
                    .to_string(),
                )
                .expect("selection");
            }

            if opts.adopt {
                let entry = dir
                    .join("library/NT-META/harnesses/task-a");
                fs::create_dir_all(&entry).expect("library entry");
                let mut body = "# task-a\n\n- cue: fixture\n".to_string();
                if opts.forbidden_marker {
                    body.push_str("- pass_rate: 1.0\n");
                }
                fs::write(entry.join("EXPERIENCE.md"), body).expect("experience md");
                if let Some(domain) = opts.experience_domain {
                    fs::write(
                        entry.join("experience.json"),
                        json!({
                            "schema": EXPERIENCE_SCHEMA,
                            "session_id": "harness_task-a",
                            "cycle": "101",
                            "domain": domain,
                            "entries": [{
                                "type": "insight",
                                "domain": domain,
                                "content": "frozen evaluation + held-out selection",
                                "evidence": "run.json",
                                "source": "experiment"
                            }]
                        })
                        .to_string(),
                    )
                    .expect("experience json");
                }
            }
            dir
        }
    }

    #[derive(Clone)]
    struct RunOpts {
        k: u64,
        /// 账本条数按这个 k 生成（`None` = 与 `k` 一致）。用于造「run.json 与账本不符」的死夹具。
        ledger_k: Option<u64>,
        completed: bool,
        ratchet_ok: bool,
        adopt: bool,
        experience_domain: Option<&'static str>,
        forbidden_marker: bool,
        dup_label: bool,
    }

    impl Default for RunOpts {
        fn default() -> Self {
            Self {
                k: 1,
                ledger_k: None,
                completed: true,
                ratchet_ok: true,
                adopt: true,
                experience_domain: Some("NT-META"),
                forbidden_marker: false,
                dup_label: false,
            }
        }
    }

    #[test]
    fn audit_accepts_consistent_run_and_counts_adopted() {
        let f = Fixture::new();
        f.add_run("20261020-a", RunOpts::default());
        let audit = HarnessAuditProbe::new(&f.root).audit();
        assert!(audit.ok(), "unexpected failures: {:?}", audit.failures);
        assert!(audit.surface_ok);
        assert_eq!(audit.runs, 1);
        assert_eq!(audit.completed_runs, 1);
        assert_eq!(audit.adopted, vec!["task-a".to_string()]);
    }

    #[test]
    fn audit_rejects_tampered_frozen_file() {
        let f = Fixture::new();
        f.add_run("20261020-a", RunOpts::default());
        fs::write(f.root.join("eval.rs"), "fn main() { /* changed */ }\n").expect("tamper");
        let audit = HarnessAuditProbe::new(&f.root).audit();
        assert!(!audit.ok());
        assert!(
            audit
                .failures
                .iter()
                .any(|m| m.contains("frozen file changed since run")),
            "failures: {:?}",
            audit.failures
        );
    }

    #[test]
    fn audit_rejects_budget_identity_violation() {
        let f = Fixture::new();
        // 2026-10-20 修正：原夹具按 k=2 生成账本（8R+6P = 正好满足 4k/3k），
        // 于是「账本不符」这道门在这条夹具下**结构上不可能失败**（探针首跑即抓到）。
        // 现在 run.json 说 k=2，账本仍按 k=1 记（4R+3P）⇒ 计数不符才是被测对象。
        f.add_run(
            "20261020-a",
            RunOpts {
                k: 2,
                ledger_k: Some(1),
                ..RunOpts::default()
            },
        );
        let audit = HarnessAuditProbe::new(&f.root).audit();
        assert!(!audit.ok());
        assert!(
            audit
                .failures
                .iter()
                .any(|m| m.contains("budget identity violated")),
            "failures: {:?}",
            audit.failures
        );
    }

    #[test]
    fn audit_rejects_duplicate_ledger_labels() {
        let f = Fixture::new();
        f.add_run(
            "20261020-a",
            RunOpts {
                dup_label: true,
                ..RunOpts::default()
            },
        );
        let audit = HarnessAuditProbe::new(&f.root).audit();
        assert!(!audit.ok());
        assert!(
            audit
                .failures
                .iter()
                .any(|m| m.contains("duplicate rollout label")),
            "failures: {:?}",
            audit.failures
        );
    }

    #[test]
    fn audit_rejects_failed_ratchet() {
        let f = Fixture::new();
        f.add_run(
            "20261020-a",
            RunOpts {
                ratchet_ok: false,
                ..RunOpts::default()
            },
        );
        let audit = HarnessAuditProbe::new(&f.root).audit();
        assert!(!audit.ok());
        assert!(
            audit
                .failures
                .iter()
                .any(|m| m.contains("ratchet_ok != true")),
            "failures: {:?}",
            audit.failures
        );
    }

    #[test]
    fn audit_rejects_forbidden_marker_in_library() {
        let f = Fixture::new();
        f.add_run(
            "20261020-a",
            RunOpts {
                forbidden_marker: true,
                ..RunOpts::default()
            },
        );
        let audit = HarnessAuditProbe::new(&f.root).audit();
        assert!(!audit.ok());
        assert!(
            audit
                .failures
                .iter()
                .any(|m| m.contains("forbidden marker")),
            "failures: {:?}",
            audit.failures
        );
    }

    #[test]
    fn audit_rejects_missing_experience_bridge() {
        let f = Fixture::new();
        f.add_run(
            "20261020-a",
            RunOpts {
                experience_domain: None,
                ..RunOpts::default()
            },
        );
        let audit = HarnessAuditProbe::new(&f.root).audit();
        assert!(!audit.ok());
        assert!(
            audit
                .failures
                .iter()
                .any(|m| m.contains("lacks the self-loop experience.json")),
            "failures: {:?}",
            audit.failures
        );
    }

    #[test]
    fn audit_rejects_non_nt_experience_domain() {
        let f = Fixture::new();
        f.add_run(
            "20261020-a",
            RunOpts {
                experience_domain: Some("security-audit"),
                ..RunOpts::default()
            },
        );
        let audit = HarnessAuditProbe::new(&f.root).audit();
        assert!(!audit.ok());
        assert!(
            audit
                .failures
                .iter()
                .any(|m| m.contains("is not NT-*")),
            "failures: {:?}",
            audit.failures
        );
    }

    #[test]
    fn audit_requires_run_when_strict() {
        let f = Fixture::new();
        let audit = HarnessAuditProbe::new(&f.root).require_run().audit();
        assert!(!audit.ok());
        assert!(
            audit.failures.iter().any(|m| m.contains("require_run=true")),
            "failures: {:?}",
            audit.failures
        );
    }

    #[test]
    fn explicit_root_without_surface_is_red_but_discover_is_skipped() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let explicit = HarnessAuditProbe::new(tmp.path()).audit();
        assert!(!explicit.ok());
        assert!(!explicit.skipped);
        let missing = HarnessAuditProbe {
            root: None,
            require_run: false,
        };
        let auto = missing.audit();
        assert!(auto.skipped);
        assert!(auto.ok());
    }

    #[test]
    fn selftest_maps_audit_failures_to_err() {
        let f = Fixture::new();
        f.add_run("20261020-a", RunOpts::default());
        assert!(HarnessSurfaceSelfTest::at_root(&f.root).self_test().is_ok());
        fs::write(f.root.join("eval.rs"), "fn main() { /* changed */ }\n").expect("tamper");
        let err = HarnessSurfaceSelfTest::at_root(&f.root)
            .self_test()
            .expect_err("tampered frozen file must fail the self-test");
        assert!(err.iter().any(|m| m.contains("frozen file changed")), "{err:?}");
    }

    #[test]
    fn ingest_into_syncs_adopted_capability_to_meta_branch() {
        let f = Fixture::new();
        f.add_run("20261020-a", RunOpts::default());
        let mut tree = ConsciousnessTree::new();
        let audit = ingest_into(&mut tree, &HarnessAuditProbe::new(&f.root));
        assert!(audit.ok(), "failures: {:?}", audit.failures);
        let caps = &tree.branches[&BranchKind::Meta].absorbed_capabilities;
        assert!(
            caps.iter().any(|c| c == "harness:task-a"),
            "NT-META caps missing harness entry: {caps:?}"
        );
        // 幂等：再内化一次不产生重复。
        ingest_into(&mut tree, &HarnessAuditProbe::new(&f.root));
        let count = tree.branches[&BranchKind::Meta]
            .absorbed_capabilities
            .iter()
            .filter(|c| *c == "harness:task-a")
            .count();
        assert_eq!(count, 1);
    }

    #[test]
    fn failed_audit_does_not_ingest() {
        let f = Fixture::new();
        f.add_run(
            "20261020-a",
            RunOpts {
                ratchet_ok: false,
                ..RunOpts::default()
            },
        );
        let mut tree = ConsciousnessTree::new();
        let audit = ingest_into(&mut tree, &HarnessAuditProbe::new(&f.root));
        assert!(!audit.ok());
        assert!(
            !tree.branches[&BranchKind::Meta]
                .absorbed_capabilities
                .iter()
                .any(|c| c == "harness:task-a"),
            "a red audit must not teach the tree"
        );
    }

    #[test]
    fn blind_spots_never_claim_full_coverage() {
        // 铁律：审计只验结构与不变量 ⇒ 质量面永远是盲点，不得声称全覆盖。
        let audit = HarnessAudit {
            surface_ok: true,
            runs: 3,
            completed_runs: 3,
            adopted: vec!["task-a".into()],
            ..HarnessAudit::default()
        };
        let gaps = audit.blind_spots();
        assert!(
            gaps.iter().any(|g| g.contains("实际输出质量")),
            "质量面必须始终列为盲点"
        );
        assert!(gaps.iter().any(|g| g.contains("跨域迁移")));
    }

    #[test]
    fn blind_spots_reflect_skipped_and_empty_runs() {
        let skipped = HarnessAudit {
            skipped: true,
            ..HarnessAudit::default()
        };
        let gaps = skipped.blind_spots();
        assert_eq!(gaps.len(), 1, "skipped 时只报「什么都没查」，不叠加无关项");
        assert!(gaps[0].contains("未发现仓库根"));

        let no_runs = HarnessAudit {
            surface_ok: true,
            runs: 0,
            ..HarnessAudit::default()
        };
        assert!(no_runs.blind_spots().iter().any(|g| g.contains("无任何 harness run")));

        let no_completed = HarnessAudit {
            surface_ok: true,
            runs: 2,
            completed_runs: 0,
            ..HarnessAudit::default()
        };
        assert!(no_completed
            .blind_spots()
            .iter()
            .any(|g| g.contains("无已完成 run")));
    }

    #[test]
    fn blind_spots_flag_red_surface_as_untrustworthy() {
        let red = HarnessAudit {
            surface_ok: false,
            failures: vec!["boom".into()],
            ..HarnessAudit::default()
        };
        assert!(red
            .blind_spots()
            .iter()
            .any(|g| g.contains("结论不可信")));
    }

    #[test]
    fn constraint_footer_reports_both_found_and_missed() {
        let audit = HarnessAudit {
            surface_ok: true,
            runs: 1,
            completed_runs: 1,
            adopted: vec!["task-a".into()],
            ..HarnessAudit::default()
        };
        let footer = audit.constraint_footer();
        assert!(footer.starts_with("CONSTRAINT REPORT"));
        // 必须同时有「查到了」与「未覆盖」两段 —— 只报 PASS 是本项目反复踩的坑。
        assert!(footer.contains("查到了:"));
        assert!(footer.contains("未覆盖:"));
        assert!(footer.contains("surface_ok=true"));
    }

    #[test]
    fn self_test_failure_carries_constraint_footer() {
        // 失败时必须同时报「失败项」与「盲点」，否则读者会以为失败项就是全部。
        let f = Fixture::new();
        f.add_run(
            "20261020-a",
            RunOpts {
                ratchet_ok: false,
                ..RunOpts::default()
            },
        );
        let err = HarnessSurfaceSelfTest::at_root(&f.root)
            .self_test()
            .expect_err("棘轮拒绝必须红");
        assert!(
            err.iter().any(|e| e.starts_with("CONSTRAINT REPORT")),
            "失败信息必须附带盲点页脚，实际: {err:?}"
        );
    }
}
