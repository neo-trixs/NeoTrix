//! # office 插件能力 —— 唯一的能力面与后端链
//!
//! 本模块是 `nt_file_ability` 里 **office 文档能力的唯一门面**：一张
//! [`OFFICE_OP_TABLE`]、一个 [`OfficePluginCapability`]、N 个后端。
//!
//! # 为什么不是「一个后端一个能力」
//!
//! 早先的形态是 `GenOfficeCapability` 自带 op 表 + 自带 `UnifiedCapability`。
//! 接入第二个引擎时若照抄这个形状，会立刻得到**两套并排能力面**（两套 op 表、
//! 两个 `UnifiedCapability`、两个市场 id），而两者的 op 大面积重名
//! （`info`/`convert`/`render`）却返回**不同形状**的载荷 ⇒ 同一份调用代码换个
//! 后端就崩，且「哪套是真的」无法判定。
//!
//! ⇒ 拆成三层，各司其职：
//!
//! | 层 | 位置 | 职责 |
//! |---|---|---|
//! | 能力面 | 本模块 [`OFFICE_OP_TABLE`] | op 名单 + 每个 op 的**后端优先链**（唯一真源） |
//! | 能力实现 | 本模块 [`OfficePluginCapability`] | 唯一的 `UnifiedCapability`，走链并**标明实际命中的后端** |
//! | 后端 | [`super::nt_genoffice`] / [`super::nt_wordcraft`] | Kv → 各自 CLI 的映射（各自私有知识） |
//!
//! # 后端选择的唯一判据：**输出契约是否相同**
//!
//! 重名 op **不**因为名字相同就合并 —— 只有输出契约一致才进同一条链：
//!
//! - `render` ⇒ 合并为链 `["genoffice", "wordcraft"]`。两边都是「每页一个 PNG 落到
//!   `out` 目录」，契约逐字一致；而 genOffice 那一格在**无头环境是空的**
//!   （要拉起 GenOffice 应用进程，见 `nt_genoffice` 的 e2e 标注），wordcraft 实测
//!   纯 headless ⇒ 这条链有真实价值。
//! - `convert` ⇒ 合并为链，但 wordcraft 侧**必须核对** `to` 与 `out` 扩展名一致
//!   （它没有 `--to`）⇒ 不一致即 fail-closed，绝不静默忽略。
//! - `info` ⇒ **不**合并：genOffice 给 heading/block/sheet/slide 计数，wordcraft
//!   给 pages/words/paragraphs，载荷语义不同 ⇒ wordcraft 的 `info` 只在其内部
//!   用于取页数，不进能力表。
//!
//! # 回落策略（fail-closed，不掩盖首错）
//!
//! 链上按序尝试，跳过**未安装**的后端；全部失败时报**第一个可用后端的错误**
//! （最贴近根因），并在 `attempts` 里带上每一步的成败。后端命中回落时，
//! 输出多一个 `fallback_reason` 字段 —— ⛔ 绝不静默换引擎：调用方必须能看见
//! 「这次是 wordcraft 干的、为什么没用 genoffice」。

use std::collections::HashMap;

use serde_json::Value;

use super::nt_genoffice;
use super::nt_wordcraft;

// ─── 后端 trait ─────────────────────────────────────────────────────────

/// 一个 office 引擎后端。
///
/// 契约：入参是**插件的 Kv**（不是后端 CLI 的 flag），出参是后端自己的 JSON。
/// Kv → CLI 的映射留在后端内部 ⇒ 加后端不需要改能力表以外的任何地方。
pub trait OfficeBackend {
    /// 后端名（进输出 `backend` 字段 + op 表引用）。
    fn name(&self) -> &'static str;

    /// 是否可用（二进制在位）。不可用的后端**跳过**，不 spawn。
    fn available(&self) -> bool;

    /// 本后端**能否吃这个输入文件**（按扩展名）。
    ///
    /// ⛔ 这是**必需**而非优化：wordcraft 没有 xlsx/pptx 引擎、`render` 也不吃 pdf
    /// （实测 `unsupported format .pdf`）⇒ 不按格式过滤就等于让一个必然失败的
    /// 后端排在真能干活的后端前面。
    fn supports_input(&self, kv: &HashMap<String, String>) -> bool;

    /// 本后端能服务的 op 子集（能力表与实现之间的对账依据）。
    ///
    /// ⛔ 返回 `Vec` 而非 `&'static [&str]`：genOffice 的 op 名是从它的 op 表
    /// **投影**出来的（`genoffice_ops()`），要拿到 `&'static` 切片就得再造一份
    /// 常量数组 = 第二份名单（会漂移）。派发路径每次 op 调一次，分配成本无关紧要。
    fn ops(&self) -> Vec<&'static str>;

    /// 执行。入参 `op` 必定在 [`OfficeBackend::ops`] 内。
    fn run(&self, op: &str, kv: &HashMap<String, String>) -> Result<Value, String>;
}

// ─── 后端一：genoffice（主，覆盖全部 Office 格式）─────────────────────────

/// genOffice 文档引擎后端。
pub struct GenOfficeBackend;

impl OfficeBackend for GenOfficeBackend {
    fn name(&self) -> &'static str {
        "genoffice"
    }

    fn available(&self) -> bool {
        nt_genoffice::genoffice_available()
    }

    fn supports_input(&self, _kv: &HashMap<String, String>) -> bool {
        true
    }

    fn ops(&self) -> Vec<&'static str> {
        nt_genoffice::genoffice_ops()
    }

    fn run(&self, op: &str, kv: &HashMap<String, String>) -> Result<Value, String> {
        let args = nt_genoffice::genoffice_build_args(op, kv).map_err(|e| e.to_string())?;
        let borrowed: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        nt_genoffice::run_genoffice_json(&borrowed).map_err(|e| e.to_string())
    }
}

// ─── 后端二：wordcraft（次，纯 headless 渲染回退）─────────────────────────

/// wordcraft-cli 后端。服务 `render`/`convert`/`inspect`/`text`/`commands`。
pub struct WordCraftBackend;

impl OfficeBackend for WordCraftBackend {
    fn name(&self) -> &'static str {
        "wordcraft"
    }

    fn available(&self) -> bool {
        nt_wordcraft::wordcraft_available()
    }

    /// 白名单只收**实测过或上游明确列为可导入**的文稿扩展名。
    ///
    /// 实测（2026-10-12）：docx/html/txt 渲染 rc=0；pdf `unsupported format`；
    /// xlsx/pptx 无引擎。`tex` 上游列在导入面但**渲染未实测** ⇒ 刻意不收，
    /// 让它回落到 genOffice（保守白名单：宁可少接，不可假装能接）。
    fn supports_input(&self, kv: &HashMap<String, String>) -> bool {
        let key = if kv.contains_key("path") {
            "path"
        } else {
            "input"
        };
        let Some(v) = kv.get(key).filter(|v| !v.is_empty()) else {
            return true; // 无路径键（如 convert 缺参）⇒ 交给后续 fail-closed 判定
        };
        let ext = std::path::Path::new(v)
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        matches!(
            ext.as_str(),
            "docx" | "doc" | "odt" | "rtf" | "html" | "htm" | "md" | "markdown" | "txt"
        )
    }

    fn ops(&self) -> Vec<&'static str> {
        WORDCRAFT_OPS.to_vec()
    }

    fn run(&self, op: &str, kv: &HashMap<String, String>) -> Result<Value, String> {
        let need = |key: &str| -> Result<String, String> {
            kv.get(key)
                .cloned()
                .filter(|v| !v.is_empty())
                .ok_or_else(|| format!("op `{op}` 缺少必需参数 `{key}`"))
        };
        match op {
            // 与 genOffice 的 `render <file> --out <dir>` 契约对齐：
            // 每页一个 PNG 落目录。page/scale 的形态守卫在 wordcraft 内部
            // （`render_args_from_kv` ⇒ `validate_render_arg`）。
            "render" => {
                let path = std::path::PathBuf::from(need("path")?);
                let out = std::path::PathBuf::from(need("out")?);
                let (page, scale) =
                    nt_wordcraft::render_args_from_kv(kv).map_err(|e| e.to_string())?;
                nt_wordcraft::wordcraft_render_pages(&path, &out, page, scale.as_deref())
                    .map_err(|e| e.to_string())
            }
            "convert" => {
                let input = std::path::PathBuf::from(need("input")?);
                let out = std::path::PathBuf::from(need("out")?);
                let to = kv.get("to").filter(|v| !v.is_empty()).map(|s| s.as_str());
                let msg =
                    nt_wordcraft::wordcraft_convert(&input, to, &out).map_err(|e| e.to_string())?;
                // 该命令的成功信息在 stderr、stdout 为空（实测）⇒ 原样带出，
                // 不伪造成 JSON 字段。
                Ok(serde_json::json!({ "wrote": out.to_string_lossy(), "note": msg }))
            }
            "inspect" => nt_wordcraft::wordcraft_inspect(std::path::Path::new(&need("path")?))
                .map_err(|e| e.to_string()),
            "text" => {
                let t = nt_wordcraft::wordcraft_text(std::path::Path::new(&need("path")?))
                    .map_err(|e| e.to_string())?;
                Ok(serde_json::json!({ "text": t }))
            }
            "commands" => nt_wordcraft::wordcraft_commands().map_err(|e| e.to_string()),
            other => Err(format!(
                "wordcraft 后端不服务 `{other}`（它只服务 {}）",
                WORDCRAFT_OPS.join("/")
            )),
        }
    }
}

/// wordcraft 后端服务的 op（`&'static` 数组，避免每次构造 `Vec`）。
const WORDCRAFT_OPS: &[&str] = &["render", "convert", "inspect", "text", "commands"];

// ─── 能力面：唯一 op 表 ─────────────────────────────────────────────────

/// op 名 → 后端优先链。**这是 office 能力的唯一真源**。
///
/// 每个 op 的链里**至少有一个后端**在 [`OfficeBackend::ops`] 里声明了它
/// （由 `op表与后端声明必须对账` 测试对账）。
pub const OFFICE_OP_TABLE: &[(&str, &[&str])] = &[
    // ── genOffice 主后端：Office 六格式的读写转校验 ──
    ("info", &["genoffice"]),
    ("create", &["genoffice"]),
    ("docs_read", &["genoffice"]),
    ("docs_apply", &["genoffice"]),
    ("docs_check", &["genoffice"]),
    ("sheet_read", &["genoffice"]),
    ("sheet_apply", &["genoffice"]),
    ("sheet_check", &["genoffice"]),
    ("slides_read", &["genoffice"]),
    ("slides_check", &["genoffice"]),
    ("slides_audit", &["genoffice"]),
    ("slides_replace", &["genoffice"]),
    ("slides_render", &["genoffice"]),
    ("pdf_read", &["genoffice"]),
    ("merge", &["genoffice"]),
    ("guide", &["genoffice"]),
    // ── 重名但契约一致 ⇒ 走链。后端顺序**按实测保真度定，不按偏好定**：
    //
    // render：**wordcraft 优先**。实测 genOffice 渲染器忽略强制分页
    //   （`<w:br w:type="page"/>`）：2/5/10 个分页符的文档它都只出 **1 张 PNG**
    //   且返回 `status: ok` ⇒ 属「报绿但结构上不可能对」；同一文档 wordcraft 判
    //   2/5/10 页全对，13 页长文档 0.69s vs genOffice 2.57s，且不需 .app/xvfb。
    //   xlsx/pptx/pdf 由 `supports_input` 把 wordcraft 滤掉 ⇒ 自动落到 genOffice。
    //
    // convert：**genoffice 优先**（覆盖面更广、已被本仓 18-op e2e 长期覆盖），
    //   wordcraft 只作回落，且其无 `--to` ⇒ 已强制核对 `to` 与 out 扩展名。
    ("convert", &["genoffice", "wordcraft"]),
    ("render", &["wordcraft", "genoffice"]),
    // ── wordcraft 独有：块结构 / 纯文本 / 命令目录 ──
    ("inspect", &["wordcraft"]),
    ("text", &["wordcraft"]),
    ("commands", &["wordcraft"]),
];

/// 全部可派发 op 名（市场面/文档面消费）。
pub fn office_ops() -> Vec<&'static str> {
    OFFICE_OP_TABLE.iter().map(|(n, _)| *n).collect()
}

/// op → 后端优先链；未知 op 返 `None`（调用方 fail-closed）。
pub fn office_backend_chain(op: &str) -> Option<&'static [&'static str]> {
    OFFICE_OP_TABLE
        .iter()
        .find(|(n, _)| *n == op)
        .map(|(_, c)| *c)
}

// ─── 链执行 ─────────────────────────────────────────────────────────────

/// 走一条 op 的后端链。
///
/// 返回 `(命中的后端名, 后端输出, 回落原因)`：
/// - 首个可用后端直接成功 ⇒ `回落原因 = None`；
/// - 首个失败、后续成功 ⇒ `回落原因 = Some(首错)`（调用方必须能看见）；
/// - 全链失败 ⇒ 返回**首错**（最贴近根因）+ 每步成败，⛔ 绝不「最后一个错误」
///   覆盖掉真正的根因。
fn run_chain(
    op: &str,
    kv: &HashMap<String, String>,
    backends: &[&dyn OfficeBackend],
) -> Result<(String, Value, Option<String>), String> {
    let chain = office_backend_chain(op)
        .ok_or_else(|| format!("未知 office op `{op}`（已知 {} 个）", OFFICE_OP_TABLE.len()))?;

    let mut first_err: Option<String> = None;
    let mut tried: Vec<Value> = Vec::new();
    let mut pending = false;

    for name in chain {
        let Some(b) = backends.iter().find(|b| b.name() == *name) else {
            // 能力表引用了不存在的后端 ⇒ 表与实现脱节，必须看得见
            tried.push(serde_json::json!({ "backend": name, "result": "表引用了未注册的后端" }));
            continue;
        };
        if !b.available() {
            tried.push(serde_json::json!({ "backend": name, "result": "unavailable" }));
            continue;
        }
        if !b.ops().contains(&op) {
            tried.push(serde_json::json!({ "backend": name, "result": "未声明该 op" }));
            continue;
        }
        if !b.supports_input(kv) {
            tried.push(serde_json::json!({ "backend": name, "result": "不支持该输入格式" }));
            continue;
        }
        match b.run(op, kv) {
            Ok(v) => {
                if pending {
                    tried.push(serde_json::json!({ "backend": name, "result": "ok" }));
                    return Ok((name.to_string(), v, first_err));
                }
                return Ok((name.to_string(), v, None));
            }
            Err(e) => {
                tried.push(serde_json::json!({ "backend": name, "result": "failed", "error": e }));
                if first_err.is_none() {
                    first_err = Some(e);
                    pending = true;
                }
            }
        }
    }

    Err(match first_err {
        Some(e) => format!(
            "office op `{op}` 全后端失败；首个可用后端的错误（根因）：{e}；尝试记录：{tried:?}"
        ),
        None => format!(
            "office op `{op}` 没有任何可用后端（链 {:?}）；尝试记录：{tried:?}",
            chain
        ),
    })
}

// ─── 唯一的 UnifiedCapability ───────────────────────────────────────────

use crate::l0_substrate::nt_core_capability_types as core_cap;

/// office 插件能力（**唯一**的 office `UnifiedCapability`）。
///
/// 输入 `CapabilityInput::Kv`，键：
/// - `op`：见 [`office_ops`]（覆盖两个引擎的文档能力）；
/// - 其余键沿用各后端自己的 CLI 键名（`path`/`input`/`to`/`out`/`type`/`ops`/
///   `spec`/`outline`/`sheet`/`range`/`page`/`scale`/`dry_run`/`cells`/
///   `formats`/`units`/`slide`/`template`/`data`/`strict`/`domain`/`group`）。
///
/// 输出 `CapabilityOutput::Kv`：`{"stdout": <后端 JSON 字符串>, "backend": <命中后端>,
/// ["fallback_reason": <首错>], ["attempts": ...]}`。
pub struct OfficePluginCapability;

impl OfficePluginCapability {
    pub fn new() -> Self {
        Self
    }

    /// 生产后端组合。
    fn production_backends() -> Vec<Box<dyn OfficeBackend>> {
        vec![Box::new(GenOfficeBackend), Box::new(WordCraftBackend)]
    }
}

impl Default for OfficePluginCapability {
    fn default() -> Self {
        Self::new()
    }
}

impl core_cap::UnifiedCapability for OfficePluginCapability {
    fn meta(&self) -> core_cap::CapabilityMeta {
        core_cap::CapabilityMeta {
            id: "nt-file-office".to_string(),
            name: "Office Document Plugin (genoffice + wordcraft)".to_string(),
            layer: core_cap::Layer::L1Action,
            domain: core_cap::Domain::NtFileAbility,
            version: "2.0.0".to_string(),
            description: "office 文档能力：genOffice 主后端（docx/xlsx/pptx/pdf/markdown/html）+ wordcraft 纯 headless 渲染回退；AI 已移除、由 NeoTrix 核心编排"
                .to_string(),
            tags: vec![
                "office".to_string(),
                "docx".to_string(),
                "xlsx".to_string(),
                "pptx".to_string(),
                "pdf".to_string(),
                "markdown".to_string(),
                "html".to_string(),
            ],
            // ⛔ 状态必须说真话：两个二进制都没装 ⇒ 报 Healthy 就是「报 PASS 却不可能通过」
            status: if GenOfficeBackend.available() || WordCraftBackend.available() {
                core_cap::CapabilityStatus::Healthy
            } else {
                core_cap::CapabilityStatus::Degraded
            },
            metrics: core_cap::CapabilityMetrics::default(),
            cost_weight: 0.0,
            priority: 1.0,
        }
    }

    fn health(&self) -> core_cap::CapabilityHealth {
        let g = GenOfficeBackend.available();
        let w = WordCraftBackend.available();
        core_cap::CapabilityHealth {
            state: if g {
                core_cap::CapabilityState::Healthy
            } else if w {
                // 只有渲染回退在位 ⇒ 能干活但**不是全能力**（xlsx/pptx 无人兜）
                // ⇒ 报 Ready 而非 Healthy。`CapabilityState` 没有 Degraded 变体，
                // 不借用字符串版 Error 来表达「部分可用」。
                core_cap::CapabilityState::Ready
            } else {
                core_cap::CapabilityState::Disabled
            },
            success_rate: 1.0,
            avg_latency_ms: 0.0,
            last_called: None,
            call_count: 0,
        }
    }

    fn execute(
        &self,
        input: core_cap::CapabilityInput,
    ) -> Result<core_cap::CapabilityOutput, core_cap::CapabilityError> {
        let map = match input {
            core_cap::CapabilityInput::Kv(m) => m,
            other => {
                return Err(core_cap::CapabilityError::UnsupportedInput(format!(
                    "expected Kv input, got {other:?}"
                )))
            }
        };
        let op = map.get("op").cloned().unwrap_or_default();
        let owned = Self::production_backends();
        let refs: Vec<&dyn OfficeBackend> = owned.iter().map(|b| b.as_ref()).collect();
        execute_on(&refs, &op, &map).map_err(core_cap::CapabilityError::ExecutionFailed)
    }

    fn supports(&self, input: &core_cap::CapabilityInput) -> bool {
        matches!(input, core_cap::CapabilityInput::Kv(m) if m.contains_key("op"))
    }
}

/// 把链执行结果包成 `CapabilityOutput::Kv`（生产与测试**共用**这一条路径）。
fn execute_on(
    backends: &[&dyn OfficeBackend],
    op: &str,
    kv: &HashMap<String, String>,
) -> Result<core_cap::CapabilityOutput, String> {
    let (backend, value, fallback) = run_chain(op, kv, backends)?;

    let mut m: HashMap<String, String> = HashMap::new();
    m.insert("stdout".to_string(), value.to_string());
    m.insert("backend".to_string(), backend);
    if let Some(reason) = fallback {
        // ⛔ 静默换引擎是最坏结果：必须让调用方看见「为什么没用主后端」
        m.insert("fallback_reason".to_string(), reason);
    }
    Ok(core_cap::CapabilityOutput::Kv(m))
}

// ─── 测试 ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        name: &'static str,
        ops: &'static [&'static str],
        avail: bool,
        accepts: bool,
        result: Result<Value, String>,
    }

    impl OfficeBackend for Fake {
        fn name(&self) -> &'static str {
            self.name
        }
        fn available(&self) -> bool {
            self.avail
        }
        fn supports_input(&self, _kv: &HashMap<String, String>) -> bool {
            self.accepts
        }
        fn ops(&self) -> Vec<&'static str> {
            self.ops.to_vec()
        }
        fn run(&self, _op: &str, _kv: &HashMap<String, String>) -> Result<Value, String> {
            self.result.clone()
        }
    }

    fn fake(
        name: &'static str,
        ops: &'static [&'static str],
        avail: bool,
        result: Result<Value, String>,
    ) -> Box<Fake> {
        Box::new(Fake {
            name,
            ops,
            avail,
            accepts: true,
            result,
        })
    }

    /// 不接受该输入格式的后端（用来验格式过滤）。
    fn fake_rejecting(name: &'static str, result: Result<Value, String>) -> Box<Fake> {
        Box::new(Fake {
            name,
            ops: ALL,
            avail: true,
            accepts: false,
            result,
        })
    }

    const ALL: &[&str] = &["render", "convert", "inspect", "text", "commands"];

    fn kv(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        let mut m = HashMap::new();
        for (k, v) in pairs {
            m.insert((*k).to_string(), (*v).to_string());
        }
        m
    }

    // ─── 能力表完整性 ───

    #[test]
    fn op表无重复且全部可枚举() {
        let ops = office_ops();
        let mut d = ops.clone();
        d.sort_unstable();
        d.dedup();
        assert_eq!(d.len(), ops.len(), "op 名重复会让派发歧义");
        // 18（genoffice 全量）+ 3（wordcraft 独有：inspect/text/commands）= 21
        assert!(ops.len() >= 21, "能力面变小 ⇒ 回归，实得 {}", ops.len());
    }

    /// 棘轮：genOffice 的 18 个 op 必须**全部**仍在本能力表里且链上带 genoffice。
    /// ⛔ 变异证据：删掉任一 genOffice op ⇒ 本用例**必须变红**。
    #[test]
    fn genoffice全部op仍在能力表内() {
        for op in nt_genoffice::genoffice_ops() {
            let chain = office_backend_chain(op)
                .unwrap_or_else(|| panic!("能力表丢了 genoffice 的 op `{op}`"));
            assert!(
                chain.contains(&"genoffice"),
                "op `{op}` 的链里必须有 genoffice（它是 Office 格式矩阵的唯一覆盖），实得 {chain:?}"
            );
        }
    }

    /// 能力表引用的每个后端名，必须真有后端对象且**声明了**该 op。
    /// ⛔ 变异证据：给 `OFFICE_OP_TABLE` 加一条指向不存在后端的 op ⇒ 必须变红。
    #[test]
    fn op表与后端声明必须对账() {
        let owned = OfficePluginCapability::production_backends();
        let refs: Vec<&dyn OfficeBackend> = owned.iter().map(|b| b.as_ref()).collect();
        assert_eq!(refs.len(), 2, "后端数变了请同步改能力表");
        for (op, chain) in OFFICE_OP_TABLE {
            assert!(!chain.is_empty(), "op `{op}` 的后端链为空");
            for name in *chain {
                let b = refs
                    .iter()
                    .find(|b| b.name() == *name)
                    .unwrap_or_else(|| panic!("op `{op}` 引用了不存在的后端 `{name}`"));
                assert!(
                    b.ops().contains(op),
                    "后端 `{name}` 不声明 op `{op}`（它只服务 {:?}）",
                    b.ops()
                );
            }
        }
    }

    /// ⛔ 变异证据：把 `render` 的链换回 genoffice 优先 ⇒ **必须变红**。
    ///
    /// 顺序**不是偏好**：实测 genOffice 渲染器忽略强制分页（2/5/10 个分页符的
    /// 文档都只出 1 张 PNG 且 `status: ok`），wordcraft 全判对 ⇒ 主后端必须是
    /// wordcraft，genOffice 只作回落。
    #[test]
    fn render主后端必须是wordcraft() {
        let chain = office_backend_chain("render").expect("render 必须在表内");
        assert_eq!(
            chain,
            &["wordcraft", "genoffice"],
            "render 的后端顺序被改动 —— 主后端必须是有分页正确性实证的那个"
        );
    }

    /// convert 反向：genOffice 覆盖面更广且被本仓 e2e 长期覆盖 ⇒ 它优先。
    #[test]
    fn convert主后端必须是genoffice() {
        assert_eq!(
            office_backend_chain("convert"),
            Some(&["genoffice", "wordcraft"][..])
        );
    }

    /// 格式过滤：wordcraft 没有 xlsx/pptx 引擎 ⇒ **不得**被派去渲表格/幻灯。
    /// ⛔ 变异证据：去掉 `supports_input` 的过滤 ⇒ 本用例**必须变红**。
    #[test]
    fn wordcraft主后端遇到xlsx必须让位() {
        let w = fake_rejecting("wordcraft", Err("SENTINEL-XLSX-RAN".into()));
        let g = fake("genoffice", ALL, true, Ok(serde_json::json!({"pages": 3})));
        let refs: Vec<&dyn OfficeBackend> = vec![w.as_ref(), g.as_ref()];
        let out = execute_on(&refs, "render", &kv(&[("path", "book.xlsx"), ("out", "d")]))
            .expect("xlsx 应落到 genoffice");
        let core_cap::CapabilityOutput::Kv(m) = out else {
            panic!("应为 Kv 输出")
        };
        assert_eq!(
            m.get("backend").map(String::as_str),
            Some("genoffice"),
            "wordcraft 没有 xlsx 引擎，xlsx 必须由 genoffice 渲染"
        );
        // ⛔ 不能只断言最终后端：去掉格式过滤后，wordcraft 会**先跑再失败**，
        // 最终仍落到 genoffice ⇒ 只断言 backend 是不咬人的测试（变异④曾暴露）。
        // 正确判据：**被格式过滤 ≠ 失败** ⇒ 过滤生效时不得记回落原因。
        assert!(
            !m.contains_key("fallback_reason"),
            "格式过滤不是失败：过滤生效时不该有回落原因（去掉过滤则会先跑再失败），实得 {m:?}"
        );
    }

    /// 反向：docx 落在 wordcraft（它支持，且分页已实证正确）。
    #[test]
    fn wordcraft主后端接docx() {
        let w = fake("wordcraft", ALL, true, Ok(serde_json::json!({"pages": 2})));
        let g = fake("genoffice", ALL, true, Err("SENTINEL-GENOFFICE-RAN".into()));
        let refs: Vec<&dyn OfficeBackend> = vec![w.as_ref(), g.as_ref()];
        let out = execute_on(&refs, "render", &kv(&[("path", "a.docx"), ("out", "d")]))
            .expect("docx 应由 wordcraft 渲染");
        let core_cap::CapabilityOutput::Kv(m) = out else {
            panic!("应为 Kv 输出")
        };
        assert_eq!(m.get("backend").map(String::as_str), Some("wordcraft"));
        assert!(!m.contains_key("fallback_reason"), "主后端成功不该记回落");
    }

    /// 真实后端的格式白名单（不走 fake，直接验生产实现）。
    #[test]
    fn wordcraft格式白名单符合实测() {
        use std::path::Path;
        let b = WordCraftBackend;
        // 实测 rc=0
        for ok in [
            "a.docx",
            "a.html",
            "a.txt",
            "a.md",
            "a.odt",
            "a.rtf",
            "a.markdown",
        ] {
            assert!(b.supports_input(&kv(&[("path", ok)])), "{ok} 应在白名单内");
        }
        // 实测 unsupported format / 无引擎
        for no in ["a.pdf", "a.xlsx", "a.pptx", "a.tex"] {
            assert!(!b.supports_input(&kv(&[("path", no)])), "{no} 不得进白名单");
        }
        // convert 的输入键是 input，不是 path
        assert!(b.supports_input(&kv(&[("input", "a.docx")])));
        assert!(!b.supports_input(&kv(&[("input", "a.xlsx")])));
        // genoffice 全格式
        assert!(GenOfficeBackend.supports_input(&kv(&[("path", "a.xlsx")])));
        let _ = Path::new("");
    }

    /// `info` **不得**进链 —— 两边载荷语义不同，合并会制造同名不同形。
    #[test]
    fn info不得进双后端链() {
        assert_eq!(
            office_backend_chain("info"),
            Some(&["genoffice"][..]),
            "wordcraft 的 info 是 pages/words，与 genoffice 的结构计数不同形"
        );
    }

    /// 平行实现的禁令：wordcraft 的 `run --cmd`（460 条编辑命令）**不得**进能力表。
    /// ⛔ 变异证据：加一条 `("run", &["wordcraft"])` ⇒ 必须变红。
    #[test]
    fn 平行实现面不得进能力表() {
        for forbidden in ["run", "run_commands", "mcp", "parity", "zotero"] {
            assert_eq!(
                office_backend_chain(forbidden),
                None,
                "`{forbidden}` 不属于 office 能力面（编辑命令目录/控制通道 = 平行实现）"
            );
        }
    }

    // ─── 链执行语义 ───

    #[test]
    fn 首后端成功即不回落() {
        let w = fake("wordcraft", ALL, true, Ok(serde_json::json!({"ok": 1})));
        let g = fake("genoffice", ALL, true, Ok(serde_json::json!({"ok": 2})));
        let refs: Vec<&dyn OfficeBackend> = vec![w.as_ref(), g.as_ref()];
        let out =
            execute_on(&refs, "render", &kv(&[("path", "a.docx"), ("out", "d")])).expect("应成功");
        let core_cap::CapabilityOutput::Kv(m) = out else {
            panic!("应为 Kv 输出")
        };
        assert_eq!(
            m.get("backend").map(String::as_str),
            Some("wordcraft"),
            "render 的主后端是 wordcraft（分页正确性有实证）"
        );
        assert!(!m.contains_key("fallback_reason"), "未回落就不该有回落原因");
    }

    /// ⛔ 变异证据：删掉 `pending`/续跑逻辑（首个失败即 return Err）⇒ 必须变红。
    #[test]
    fn 首后端失败则回落第二后端() {
        let w = fake("wordcraft", ALL, true, Err("wordcraft: 二进制缺失".into()));
        let g = fake("genoffice", ALL, true, Ok(serde_json::json!({"pages": 3})));
        let refs: Vec<&dyn OfficeBackend> = vec![w.as_ref(), g.as_ref()];
        let out = execute_on(&refs, "render", &kv(&[("path", "a.docx"), ("out", "d")]))
            .expect("应回落后成功");
        let core_cap::CapabilityOutput::Kv(m) = out else {
            panic!("应为 Kv 输出")
        };
        assert_eq!(m.get("backend").map(String::as_str), Some("genoffice"));
        let reason = m.get("fallback_reason").expect("回落必须留痕");
        assert!(
            reason.contains("wordcraft"),
            "回落原因要指向主后端的真实失败，实得 {reason}"
        );
    }

    #[test]
    fn 不可用后端被跳过且不spawn() {
        // ⚠️ 不能用 `panic!(..)` 当探针：实参**立即求值** ⇒ 会先炸，等于没测到「跳过」。
        // 这里给一个哨兵值，若真被 run 则结果里会出现它，断言即可见。
        let a = fake(
            "wordcraft",
            ALL,
            false,
            Err("SENTINEL-UNAVAILABLE-RAN".into()),
        );
        let b = fake("genoffice", ALL, true, Ok(serde_json::json!({"pages": 1})));
        let refs: Vec<&dyn OfficeBackend> = vec![a.as_ref(), b.as_ref()];
        let out =
            execute_on(&refs, "render", &kv(&[("path", "a.docx"), ("out", "d")])).expect("应成功");
        let core_cap::CapabilityOutput::Kv(m) = out else {
            panic!("应为 Kv 输出")
        };
        assert_eq!(m.get("backend").map(String::as_str), Some("genoffice"));
        assert!(
            !m.contains_key("fallback_reason"),
            "「未安装」不是失败，不该被记成回落原因"
        );
        assert!(
            !m.values().any(|v| v.contains("SENTINEL")),
            "不可用后端绝不该被 run（哨兵不该出现在输出里），实得 {m:?}"
        );
    }

    /// 全链失败 ⇒ 报**首错**（根因），不得被最后一个错误覆盖。
    /// ⛔ 变异证据：改成返回最后一个错误 ⇒ 必须变红。
    #[test]
    fn 全链失败报首个可用后端的错误() {
        let a = fake("wordcraft", ALL, true, Err("ROOT-CAUSE-wordcraft".into()));
        let b = fake("genoffice", ALL, true, Err("secondary-genoffice".into()));
        let refs: Vec<&dyn OfficeBackend> = vec![a.as_ref(), b.as_ref()];
        let e = execute_on(&refs, "render", &kv(&[("path", "a.docx")]))
            .expect_err("两后端都失败必须 Err");
        let msg = e.to_string();
        assert!(
            msg.contains("ROOT-CAUSE-wordcraft"),
            "必须报首错，实得 {msg}"
        );
        assert!(
            !msg.contains("secondary-genoffice") || msg.contains("尝试记录"),
            "次错只能出现在尝试记录里，不许顶替根因"
        );
    }

    #[test]
    fn 无可用后端时报明确原因() {
        let a = fake("genoffice", ALL, false, Err("SENTINEL-A".into()));
        let b = fake("wordcraft", ALL, false, Err("SENTINEL-B".into()));
        let refs: Vec<&dyn OfficeBackend> = vec![a.as_ref(), b.as_ref()];
        let e = execute_on(&refs, "render", &kv(&[("path", "a.docx")]))
            .expect_err("全都不可用必须 Err");
        assert!(e.to_string().contains("没有任何可用后端"), "实得 {e}");
        assert!(
            !e.to_string().contains("SENTINEL"),
            "不可用后端绝不该被 run（哨兵不该出现在尝试记录里），实得 {e}"
        );
    }

    #[test]
    fn 未知op即fail_closed() {
        let refs: Vec<&dyn OfficeBackend> = vec![];
        let e = execute_on(&refs, "does_not_exist", &HashMap::new()).expect_err("未知 op 必须 Err");
        assert!(e.to_string().contains("未知 office op"), "实得 {e}");
    }

    #[test]
    fn 后端未声明的op不会被调用() {
        // 构造一个**不含 render** 的 wordcraft 后端：`render` 的链里虽有它，
        // 但它没声明该 op ⇒ 必须在调用 run() 之前就被挡住。
        const NO_RENDER: &[&str] = &["inspect", "text", "commands"];
        let w = fake(
            "wordcraft",
            NO_RENDER,
            true,
            Err("SENTINEL-UNDECLARED-RAN".into()),
        );
        let refs: Vec<&dyn OfficeBackend> = vec![w.as_ref()];
        let e = execute_on(&refs, "render", &kv(&[("path", "a.docx"), ("out", "d")]))
            .expect_err("没有后端声明该 op ⇒ 必须 Err");
        assert!(e.to_string().contains("未声明该 op"), "实得 {e}");
        assert!(
            !e.to_string().contains("SENTINEL"),
            "未声明该 op 时后端绝不该被 run，实得 {e}"
        );
    }

    // ─── 能力元数据说真话 ───

    #[test]
    fn 能力元数据自洽() {
        use crate::l0_substrate::nt_core_capability_types::UnifiedCapability as _;
        let cap = OfficePluginCapability::new();
        let m = cap.meta();
        assert_eq!(m.id, "nt-file-office");
        assert_eq!(m.domain, core_cap::Domain::NtFileAbility);
        assert!(m.tags.iter().any(|t| t == "office"));
        // ⛔ 状态必须与实际可用性一致，不能恒为 Healthy
        // （`CapabilityStatus` 未派生 PartialEq ⇒ 用 matches! 判，不改 L0 共享枚举）
        let any = GenOfficeBackend.available() || WordCraftBackend.available();
        let healthy = matches!(m.status, core_cap::CapabilityStatus::Healthy);
        assert_eq!(healthy, any, "meta.status 必须在说真话");
    }

    #[test]
    fn supports_requires_op_key() {
        use crate::l0_substrate::nt_core_capability_types::UnifiedCapability as _;
        let cap = OfficePluginCapability::new();
        assert!(cap.supports(&core_cap::CapabilityInput::Kv(kv(&[("op", "render")]))));
        assert!(!cap.supports(&core_cap::CapabilityInput::Kv(HashMap::new())));
        assert!(!cap.supports(&core_cap::CapabilityInput::Text("x".into())));
    }

    #[test]
    fn execute拒绝非Kv输入() {
        use crate::l0_substrate::nt_core_capability_types::UnifiedCapability as _;
        let cap = OfficePluginCapability::new();
        assert!(cap
            .execute(core_cap::CapabilityInput::Text("hi".into()))
            .is_err());
    }

    #[test]
    fn execute未知op被拒() {
        use crate::l0_substrate::nt_core_capability_types::UnifiedCapability as _;
        let cap = OfficePluginCapability::new();
        let r = cap.execute(core_cap::CapabilityInput::Kv(kv(&[("op", "nope")])));
        assert!(r.is_err(), "未知 op 必须 fail-closed");
    }
}
