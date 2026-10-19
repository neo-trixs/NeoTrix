//! 内部 Office 能力面 (L1 叶子) — 单一真源 + 原生后端。
//!
//! ## 为什么有这个文件
//! `GENOFFICE_MANIFEST` 于 2026-10-12 移除后 office 能力悬空
//! (`capability_systems.toml:62`，`market.rs` 无 OFFICE 条目，
//! `tree_dispatch` 无 office 派发 — 本窗实测)。
//! 此前 `nt_office_plugin/genoffice/wordcraft` 双后端外部二进制形态已随适配器删除，
//! 当前 `nt_file_ability` 仅剩原生 Rust 读路径，无统一 op 表、无公式求值、无审计面。
//!
//! ## 纪律
//! - **R-P1**: 零 unsafe（本文件纯 Rust，只调 `calamine/zip/quick-xml/office_oxide` 已有依赖）
//! - **R-P42**: 复用既有真源（`xlsx_parser::parse_xlsx`、`tables::{read_xlsx_sheets_all,write_xlsx_table,edit_xlsx_table}`、
//!   `format_route::DocFormat`、`types::{TableData,FileAbilityError}`），不平行重造枚举
//! - **Dark Forest**: 本模块经 `SelfTest` T1 行为断言消费，无消费者即记 dormant，不强接
//! - **指针守恒**: 所有入口以 `&Path` 句柄进，不复制文件状态
//! - **GPL 安全**: 设计参考 `apexdesk` CLI 形状（`convert/cat/get/info`），**不取逐字代码**
//!
//! ## 结构
//! `OFFICE_OP_TABLE` 是唯一真源；`NtOfficeOp::parse` 是唯一解析口；
//! `NativeOfficeBackend` 是当前唯一后端；`run_chain` 为未来外部回落预留链序
//! （现在单后端，行为即直通 + 尝试记录）。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::l1_action::nt_file_ability::format_route::DocFormat;
use crate::l1_action::nt_file_ability::types::{FileAbilityError, Result, TableData};

// ─── op 表（唯一真源） ────────────────────────────────────────────────

/// 内部 office op 名单：名 + 人读描述。**新增 op 只改此处**，解析/派发读同一份。
pub const OFFICE_OP_TABLE: &[(&str, &str)] = &[
    ("xlsx_read", "读 XLSX 全表为 TableData（calamine 多 sheet）"),
    ("xlsx_write", "写 TableData 为 XLSX（表头样式 + 列宽）"),
    ("xlsx_edit", "表格级编辑后回写（SetCell/InsertRow/RemoveRow）"),
    ("xlsx_eval", "公式子集求值（P0-1：SUM/AVERAGE/COUNT/MIN/MAX，纯文本表上算）"),
    ("docx_replace", "DOCX/PPTX 保格式占位符替换"),
    ("docx_merge", "DOCX 结构级合并（OPC part 层）"),
    ("doc_info", "文件描述：格式/大小/sheet/段落/宏标记"),
    ("doc_inspect", "审计：zip part 清单 + 可疑构件（宏/外链/嵌入）"),
    ("doc_parse", "统一解析为文本 + 表格（anydoc 后端，魔数优先）"),
    ("csv_read", "读 CSV/TSV 为 TableData（编码自适应）"),
];

/// op 枚举 — 与上表逐字对应。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NtOfficeOp {
    XlsxRead,
    XlsxWrite,
    XlsxEdit,
    XlsxEval,
    DocxReplace,
    DocxMerge,
    DocInfo,
    DocInspect,
    DocParse,
    CsvRead,
}

impl NtOfficeOp {
    /// 唯一解析口：未知名即 `UnsupportedFormat`，调用方 fail-closed。
    pub fn parse(name: &str) -> Result<Self> {
        match name {
            "xlsx_read" => Ok(Self::XlsxRead),
            "xlsx_write" => Ok(Self::XlsxWrite),
            "xlsx_edit" => Ok(Self::XlsxEdit),
            "xlsx_eval" => Ok(Self::XlsxEval),
            "docx_replace" => Ok(Self::DocxReplace),
            "docx_merge" => Ok(Self::DocxMerge),
            "doc_info" => Ok(Self::DocInfo),
            "doc_inspect" => Ok(Self::DocInspect),
            "doc_parse" => Ok(Self::DocParse),
            "csv_read" => Ok(Self::CsvRead),
            other => Err(FileAbilityError::UnsupportedFormat {
                ext: other.to_string(),
            }),
        }
    }

    /// op 名（与表一致）。
    pub fn name(self) -> &'static str {
        match self {
            Self::XlsxRead => "xlsx_read",
            Self::XlsxWrite => "xlsx_write",
            Self::XlsxEdit => "xlsx_edit",
            Self::XlsxEval => "xlsx_eval",
            Self::DocxReplace => "docx_replace",
            Self::DocxMerge => "docx_merge",
            Self::DocInfo => "doc_info",
            Self::DocInspect => "doc_inspect",
            Self::DocParse => "doc_parse",
            Self::CsvRead => "csv_read",
        }
    }

    /// 全量 op 名（读表，不手写第二份名单）。
    pub fn all_names() -> Vec<&'static str> {
        OFFICE_OP_TABLE.iter().map(|(n, _)| *n).collect()
    }
}

// ─── 后端 trait + 原生实现 ────────────────────────────────────────────

/// Kv 入参：`op` 外的全部键值。值统一为字符串，数值由后端按需解析
/// （与 `tree_dispatch` Kv 直通形态同型，为脊柱 `CapabilityExecutor` 预留）。
pub type NtOfficeKv = BTreeMap<String, String>;

/// 后端输出：成功载荷为 JSON，便于脊柱透传与模型面投影。
pub type NtOfficeOut = serde_json::Value;

/// 后端 trait — 可带状态（与 `spine::CapabilityExecutor` 同向，为热插拔预留）。
pub trait NtOfficeBackend: Send + Sync {
    /// 后端名（如 `native`），回落成功时写入输出 `backend` 字段，绝不静默换引擎。
    fn backend_name(&self) -> &'static str;
    /// 执行单 op。格式不支持者在 `run` 前由 `supports_path` 跳过，不得记回落原因。
    fn supports_path(&self, op: NtOfficeOp, path: &Path) -> bool;
    /// 执行。失败返回 `FileAbilityError`，由 `run_chain` 聚合。
    fn run(&self, op: NtOfficeOp, path: &Path, kv: &NtOfficeKv) -> Result<NtOfficeOut>;
}

/// 原生后端 — 复用既有 L1 真源，零新依赖。
pub struct NtNativeOfficeBackend;

impl NtNativeOfficeBackend {
    pub fn new() -> Self {
        Self
    }
}

impl Default for NtNativeOfficeBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl NtOfficeBackend for NtNativeOfficeBackend {
    fn backend_name(&self) -> &'static str {
        "native"
    }

    fn supports_path(&self, op: NtOfficeOp, path: &Path) -> bool {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match op {
            NtOfficeOp::XlsxRead | NtOfficeOp::XlsxWrite | NtOfficeOp::XlsxEdit | NtOfficeOp::XlsxEval => {
                matches!(ext.as_str(), "xlsx" | "xlsm" | "xlsb" | "xls" | "ods")
            }
            NtOfficeOp::CsvRead => matches!(ext.as_str(), "csv" | "tsv"),
            NtOfficeOp::DocxReplace | NtOfficeOp::DocxMerge | NtOfficeOp::DocParse => {
                !matches!(DocFormat::from_ext(&ext), DocFormat::Unknown)
            }
            // info/inspect 对任意已分类格式开放（含 Unknown 走元数据模式）
            NtOfficeOp::DocInfo | NtOfficeOp::DocInspect => true,
        }
    }

    fn run(&self, op: NtOfficeOp, path: &Path, kv: &NtOfficeKv) -> Result<NtOfficeOut> {
        match op {
            NtOfficeOp::XlsxRead => nt_office_read_table(path).map(|t| nt_office_table_json(path, &t)),
            NtOfficeOp::XlsxWrite => {
                let table = nt_office_kv_table(kv)?;
                crate::l1_action::nt_file_ability::excel::tables::write_xlsx_table(path, &table)?;
                Ok(serde_json::json!({"ok": true, "backend": self.backend_name(), "path": path.to_string_lossy()}))
            }
            NtOfficeOp::XlsxEdit => {
                let edits = nt_office_kv_edits(kv)?;
                let tables = crate::l1_action::nt_file_ability::excel::tables::edit_xlsx_table(path, &edits)?;
                Ok(serde_json::json!({"ok": true, "backend": self.backend_name(), "sheets": tables.len()}))
            }
            NtOfficeOp::XlsxEval => nt_office_eval_formulas(path, kv),
            NtOfficeOp::DocxReplace => {
                let find = kv.get("find").cloned().unwrap_or_default();
                let replace = kv.get("replace").cloned().unwrap_or_default();
                let n = nt_office_replace_placeholder(path, &find, &replace)?;
                Ok(serde_json::json!({"ok": true, "backend": self.backend_name(), "replaced": n}))
            }
            NtOfficeOp::DocxMerge => {
                let extra: Vec<PathBuf> = kv
                    .get("extra")
                    .map(|s| s.split(';').filter(|p| !p.is_empty()).map(PathBuf::from).collect())
                    .unwrap_or_default();
                let report = nt_office_merge_docs(path, &extra)?;
                Ok(serde_json::json!({"ok": true, "backend": self.backend_name(), "items": report.items, "parts": report.parts}))
            }
            NtOfficeOp::DocInfo => nt_office_info(path),
            NtOfficeOp::DocInspect => nt_office_inspect(path),
            NtOfficeOp::DocParse => {
                let m = crate::l1_action::nt_file_ability::parse_any(path)
                    .map_err(|e| FileAbilityError::Parse(e.to_string()))?;
                Ok(serde_json::json!({"format": m.format, "title": m.title, "content_chars": m.content.chars().count(), "backend": self.backend_name()}))
            }
            NtOfficeOp::CsvRead => {
                let t = crate::l1_action::nt_file_ability::excel::tables::read_csv(path)?;
                Ok(nt_office_table_json(path, &[t]))
            }
        }
    }
}

/// 链式执行：按序试后端，跳过 `supports_path == false` 者（不记回落原因）；
/// 全失败报首错（根因）+ 尝试记录；成功带 `backend`，绝不静默换引擎。
pub fn nt_office_run_chain(
    backends: &[&dyn NtOfficeBackend],
    op_name: &str,
    path: &Path,
    kv: &NtOfficeKv,
) -> Result<NtOfficeOut> {
    let op = NtOfficeOp::parse(op_name)?;
    let mut attempts: Vec<String> = Vec::new();
    let mut first_err: Option<FileAbilityError> = None;
    for b in backends {
        if !b.supports_path(op, path) {
            continue;
        }
        match b.run(op, path, kv) {
            Ok(mut v) => {
                if v.get("backend").is_none() {
                    if let Some(obj) = v.as_object_mut() {
                        obj.insert(
                            "backend".to_string(),
                            serde_json::Value::String(b.backend_name().to_string()),
                        );
                    }
                }
                if !attempts.is_empty() {
                    if let Some(obj) = v.as_object_mut() {
                        obj.insert(
                            "fallback_reason".to_string(),
                            serde_json::Value::String(attempts.join("; ")),
                        );
                    }
                }
                return Ok(v);
            }
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(FileAbilityError::Parse(e.to_string()));
                }
                attempts.push(format!("{}: {}", b.backend_name(), e));
            }
        }
    }
    match first_err {
        Some(e) => Err(FileAbilityError::Parse(format!(
            "{} (attempts: {})",
            e,
            if attempts.is_empty() {
                "no suitable backend".to_string()
            } else {
                attempts.join("; ")
            }
        ))),
        None => Err(FileAbilityError::UnsupportedFormat {
            ext: format!("{op_name}: no suitable backend"),
        }),
    }
}

// ─── 原生函数（复用既有真源） ─────────────────────────────────────────

/// 读表：统一入口 `parse_xlsx`（Auto 路由：>10MB fast，否则 full）。
pub fn nt_office_read_table(path: &Path) -> Result<Vec<TableData>> {
    crate::l1_action::nt_file_ability::parse_xlsx(path)
}

fn nt_office_table_json(path: &Path, tables: &[TableData]) -> NtOfficeOut {
    serde_json::json!({
        "backend": "native",
        "path": path.to_string_lossy(),
        "sheets": tables.iter().map(|t| serde_json::json!({
            "name": t.name, "headers": t.headers,
            "rows": t.rows.len(), "cols": t.headers.len(),
        })).collect::<Vec<_>>(),
    })
}

fn nt_office_kv_table(kv: &NtOfficeKv) -> Result<TableData> {
    let headers = kv
        .get("headers")
        .map(|s| s.split(',').map(|c| c.trim().to_string()).collect())
        .unwrap_or_else(|| vec!["col1".to_string()]);
    let rows: Vec<Vec<String>> = kv
        .get("rows_json")
        .and_then(|s| serde_json::from_str::<Vec<Vec<String>>>(s).ok())
        .unwrap_or_default();
    Ok(TableData {
        name: kv.get("name").cloned().unwrap_or_else(|| "Sheet1".to_string()),
        headers,
        rows,
    })
}

fn nt_office_kv_edits(
    kv: &NtOfficeKv,
) -> Result<Vec<crate::l1_action::nt_file_ability::excel::tables::TableEdit>> {
    use crate::l1_action::nt_file_ability::excel::tables::TableEdit;
    let raw = kv.get("edits_json").cloned().unwrap_or_else(|| "[]".to_string());
    let items: Vec<serde_json::Value> =
        serde_json::from_str(&raw).map_err(|e| FileAbilityError::Parse(e.to_string()))?;
    let mut out = Vec::new();
    for it in items {
        let kind = it.get("kind").and_then(|v| v.as_str()).unwrap_or("");
        match kind {
            "set" => {
                let sheet = it.get("sheet").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let row = it.get("row").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let col = it.get("col").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let value = it
                    .get("value")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                out.push(TableEdit::SetCell {
                    sheet,
                    row,
                    col,
                    value,
                });
            }
            "insert_row" => {
                let sheet = it.get("sheet").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let row = it.get("row").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                out.push(TableEdit::InsertRow { sheet, row });
            }
            "remove_row" => {
                let sheet = it.get("sheet").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let row = it.get("row").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                out.push(TableEdit::RemoveRow { sheet, row });
            }
            other => {
                return Err(FileAbilityError::Parse(format!("未知 edit kind: {other}")));
            }
        }
    }
    Ok(out)
}

/// 公式子集求值（P0-1）：对已读文本表按列求值，不重算文件。
/// 支持 `SUM/AVERAGE/COUNT/MIN/MAX`，`range` 形如 `Sheet0!A1:A10` 或 `A1:A10`
///（列字母 + 1-based 行号，含表头行偏移由调用方保证：此处按数据行 0-based 计）。
pub fn nt_office_eval_formulas(path: &Path, kv: &NtOfficeKv) -> Result<NtOfficeOut> {
    let formula = kv
        .get("formula")
        .cloned()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    if formula.is_empty() {
        return Err(FileAbilityError::Parse("formula 为空".to_string()));
    }
    let tables = nt_office_read_table(path)?;
    let (func, range) = nt_office_split_func(&formula)?;
    let values = nt_office_collect_range(&tables, range)?;
    let result = nt_office_apply_func(func, &values)?;
    Ok(serde_json::json!({
        "backend": "native",
        "formula": formula,
        "count": values.len(),
        "result": result,
    }))
}

fn nt_office_split_func(formula: &str) -> Result<(&str, &str)> {
    let f = formula.strip_prefix('=').unwrap_or(formula);
    let open = f.find('(').ok_or_else(|| FileAbilityError::Parse(format!("公式缺括号: {formula}")))?;
    let close = f.rfind(')').ok_or_else(|| FileAbilityError::Parse(format!("公式缺右括号: {formula}")))?;
    if close <= open {
        return Err(FileAbilityError::Parse(format!("公式括号非法: {formula}")));
    }
    let func = f[..open].trim();
    let range = f[open + 1..close].trim();
    match func {
        "SUM" | "AVERAGE" | "COUNT" | "MIN" | "MAX" => Ok((func, range)),
        other => Err(FileAbilityError::Parse(format!("不支持的函数: {other}（仅 SUM/AVERAGE/COUNT/MIN/MAX）"))),
    }
}

fn nt_office_collect_range(tables: &[TableData], range: &str) -> Result<Vec<f64>> {
    // 形如 Sheet0!A1:A10 或 A1:A10；sheet 名匹配表名，缺省取首表
    let (sheet_sel, cells) = match range.rsplit_once('!') {
        Some((s, c)) => (Some(s.trim()), c.trim()),
        None => (None, range.trim()),
    };
    let table = match sheet_sel {
        Some(s) => tables
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(s) || s == "Sheet0" && tables.first().map(|f| f.name.as_str()) == Some(t.name.as_str()))
            .or_else(|| tables.first())
            .ok_or_else(|| FileAbilityError::Parse("空表".to_string()))?,
        None => tables.first().ok_or_else(|| FileAbilityError::Parse("空表".to_string()))?,
    };
    let (start, end) = cells.split_once(':').map(|(a, b)| (a.trim(), b.trim())).unwrap_or((cells, cells));
    let (sc, sr) = nt_office_parse_a1(start)?;
    let (ec, er) = nt_office_parse_a1(end)?;
    let (c0, c1) = (sc.min(ec), sc.max(ec));
    let (r0, r1) = (sr.min(er), sr.max(er));
    let mut out = Vec::new();
    for r in r0..=r1 {
        // r 为 1-based 数据区行号：r==1 对应 headers，r>=2 对应 rows[r-2]
        for c in c0..=c1 {
            let text = if r == 0 {
                table.headers.get(c).cloned().unwrap_or_default()
            } else {
                table
                    .rows
                    .get(r.saturating_sub(1))
                    .and_then(|row| row.get(c))
                    .cloned()
                    .unwrap_or_default()
            };
            let t = text.trim().replace([',', '￥'], "");
            if let Ok(n) = t.parse::<f64>() {
                out.push(n);
            }
        }
    }
    Ok(out)
}

fn nt_office_parse_a1(a1: &str) -> Result<(usize, usize)> {
    let a1 = a1.trim().replace('$', "").to_ascii_uppercase();
    let split = a1.find(|c: char| c.is_ascii_digit()).ok_or_else(|| FileAbilityError::Parse(format!("非法引用: {a1}")))?;
    let (cols, rows) = a1.split_at(split);
    if cols.is_empty() || rows.is_empty() {
        return Err(FileAbilityError::Parse(format!("非法引用: {a1}")));
    }
    let mut col: usize = 0;
    for ch in cols.chars() {
        if !ch.is_ascii_uppercase() {
            return Err(FileAbilityError::Parse(format!("非法列: {a1}")));
        }
        col = col.saturating_mul(26).saturating_add((ch as u8 - b'A') as usize + 1);
    }
    let row: usize = rows.parse::<usize>().map_err(|_| FileAbilityError::Parse(format!("非法行: {a1}")))?;
    if row == 0 {
        return Err(FileAbilityError::Parse(format!("行号从 1 起: {a1}")));
    }
    Ok((col.saturating_sub(1), row.saturating_sub(1)))
}

fn nt_office_apply_func(func: &str, values: &[f64]) -> Result<f64> {
    match func {
        "SUM" => Ok(values.iter().sum()),
        "COUNT" => Ok(values.len() as f64),
        "AVERAGE" => {
            if values.is_empty() {
                return Err(FileAbilityError::Parse("AVERAGE 空集".to_string()));
            }
            Ok(values.iter().sum::<f64>() / values.len() as f64)
        }
        "MIN" => values.iter().cloned().reduce(f64::min).ok_or_else(|| FileAbilityError::Parse("MIN 空集".to_string())),
        "MAX" => values.iter().cloned().reduce(f64::max).ok_or_else(|| FileAbilityError::Parse("MAX 空集".to_string())),
        other => Err(FileAbilityError::Parse(format!("不支持的函数: {other}"))),
    }
}

/// 占位符替换（复用 `FileAbility::replace_placeholder` 语义，薄转发避免分叉）。
fn nt_office_replace_placeholder(path: &Path, find: &str, replace: &str) -> Result<usize> {
    if find.is_empty() || replace.is_empty() {
        return Err(FileAbilityError::Empty {
            path: path.to_path_buf(),
        });
    }
    // 复用 core 已有保格式路径：构造 FileAbility 句柄后调用，不另起 zip 实现
    let ability = crate::l1_action::nt_file_ability::FileAbility::open(path)?;
    ability.replace_placeholder(find, replace)
}

/// 合并：首文档为基，后续经 `merge_docx::merge_docx` OPC 层追加。
fn nt_office_merge_docs(
    base: &Path,
    extra: &[PathBuf],
) -> Result<crate::l1_action::nt_file_ability::merge::OfficeMergeReport> {
    if extra.is_empty() {
        return Err(FileAbilityError::Parse("extra 为空：至少给出一个待合并文档".to_string()));
    }
    let mut inputs: Vec<PathBuf> = Vec::with_capacity(extra.len() + 1);
    inputs.push(base.to_path_buf());
    inputs.extend(extra.iter().cloned());
    // 输出到临时同名 merged 文件，避免覆盖输入（输入即输出是静默破坏类）
    let out = base.with_extension("merged.docx");
    if inputs.iter().any(|p| p == &out) {
        return Err(FileAbilityError::Parse("输出会覆盖输入".to_string()));
    }
    crate::l1_action::nt_file_ability::merge::merge_docx(&inputs, &out)
}

/// 描述：格式/大小/sheet/宏标记（只读事实，不做内容解析）。
pub fn nt_office_info(path: &Path) -> Result<NtOfficeOut> {
    let meta = std::fs::metadata(path).map_err(FileAbilityError::Io)?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let fmt = DocFormat::from_ext(&ext);
    let raw = std::fs::read(path).map_err(FileAbilityError::Io)?;
    let has_macros = nt_office_zip_contains(&raw, "vbaProject.bin");
    // sheet 名走 calamine 快探，失败即空（info 永不因单项失败而整体失败）
    let sheets: Vec<String> = if matches!(ext.as_str(), "xlsx" | "xlsm" | "xlsb" | "xls" | "ods") {
        nt_office_sheet_names(path).unwrap_or_default()
    } else {
        Vec::new()
    };
    Ok(serde_json::json!({
        "backend": "native",
        "path": path.to_string_lossy(),
        "format": fmt.as_str(),
        "mime": fmt.mime_type(),
        "size": meta.len(),
        "sheets": sheets,
        "has_macros": has_macros,
    }))
}

/// 审计：zip part 清单 + 可疑构件（宏/外链/嵌入 oleObject），只报告事实。
pub fn nt_office_inspect(path: &Path) -> Result<NtOfficeOut> {
    let raw = std::fs::read(path).map_err(FileAbilityError::Io)?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_zip = raw.starts_with(b"PK\x03\x04");
    if !is_zip {
        return Ok(serde_json::json!({
            "backend": "native",
            "path": path.to_string_lossy(),
            "container": "non-zip",
            "note": "非 zip 容器（txt/csv 等），无 part 可审计",
        }));
    }
    let parts = nt_office_zip_parts(&raw).unwrap_or_default();
    let suspicious: Vec<String> = parts
        .iter()
        .filter(|p| {
            p.contains("vbaProject.bin")
                || p.contains("oleObject")
                || p.contains("externalLinks")
                || p.contains("embeddings")
        })
        .cloned()
        .collect();
    let _ = ext;
    Ok(serde_json::json!({
        "backend": "native",
        "path": path.to_string_lossy(),
        "container": "zip",
        "parts": parts.len(),
        "suspicious": suspicious,
    }))
}

fn nt_office_sheet_names(path: &Path) -> Result<Vec<String>> {
    use calamine::{open_workbook, Reader, Xlsx};
    use std::io::BufReader;
    let wb: Xlsx<BufReader<std::fs::File>> =
        open_workbook(path).map_err(|e: calamine::XlsxError| FileAbilityError::Parse(e.to_string()))?;
    Ok(wb.sheet_names().to_vec())
}

fn nt_office_zip_contains(raw: &[u8], needle: &str) -> bool {
    // zip 本地文件头签名 + 名：字节级包含即命中（info 面粗判，精确判走 inspect）
    let n = needle.as_bytes();
    raw.windows(n.len()).any(|w| w == n)
}

fn nt_office_zip_parts(raw: &[u8]) -> Result<Vec<String>> {
    use std::io::Cursor;
    let cursor = Cursor::new(raw);
    let zip = zip::ZipArchive::new(cursor).map_err(|e| FileAbilityError::Parse(e.to_string()))?;
    // zip 9：file_names() 产出 Result<Cow<str>, ZipError>（旧为 &str）。
    let mut names: Vec<String> = zip.file_names().filter_map(|n| n.ok()).map(|n| n.into_owned()).collect();
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn op表与解析往返一致() {
        assert!(!OFFICE_OP_TABLE.is_empty());
        for (name, desc) in OFFICE_OP_TABLE {
            assert!(!name.trim().is_empty());
            assert!(!desc.trim().is_empty());
            let op = NtOfficeOp::parse(name).expect("op 表条目必须可解析");
            assert_eq!(op.name(), *name);
        }
        assert_eq!(NtOfficeOp::all_names().len(), OFFICE_OP_TABLE.len());
    }

    #[test]
    fn 未知op_fail_closed() {
        let err = NtOfficeOp::parse("no_such_op").unwrap_err();
        assert!(err.to_string().contains("不支持"));
    }

    #[test]
    fn 链式无可用后端报不支持而非空成功() {
        struct Never;
        impl NtOfficeBackend for Never {
            fn backend_name(&self) -> &'static str {
                "never"
            }
            fn supports_path(&self, _op: NtOfficeOp, _path: &Path) -> bool {
                false
            }
            fn run(&self, _op: NtOfficeOp, _path: &Path, _kv: &NtOfficeKv) -> Result<NtOfficeOut> {
                unreachable!()
            }
        }
        let b: &dyn NtOfficeBackend = &Never;
        let kv = NtOfficeKv::new();
        let err = nt_office_run_chain(&[b], "doc_info", Path::new("/tmp/x.xlsx"), &kv).unwrap_err();
        assert!(err.to_string().contains("no suitable backend"));
    }

    #[test]
    fn 不存在文件读表失败() {
        let err = nt_office_read_table(Path::new("/tmp/nt_office_nonexistent_12345.xlsx")).unwrap_err();
        assert!(!err.to_string().is_empty());
    }

    #[test]
    fn 公式空集与非法函数拒绝() {
        let err = nt_office_apply_func("AVERAGE", &[]).unwrap_err();
        assert!(err.to_string().contains("空集"));
        let err = nt_office_split_func("FOO(A1:A2)").unwrap_err();
        assert!(err.to_string().contains("不支持"));
    }

    #[test]
    fn a1解析拒绝非法() {
        assert!(nt_office_parse_a1("").is_err());
        assert!(nt_office_parse_a1("A0").is_err());
        assert!(nt_office_parse_a1("123").is_err());
    }
}
