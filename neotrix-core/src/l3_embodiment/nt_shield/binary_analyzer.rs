//! Binary Analyzer — PE/ELF/Mach-O Binary Parser
//!
//! Parses binary formats to extract headers, sections, imports, and exports.
//! Supports PE (Windows), ELF (Linux), and Mach-O (macOS) formats.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

// ============================================================================
// Types
// ============================================================================

/// Binary format types
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum BinaryFormat {
    Pe,
    Elf,
    MachO,
    Unknown,
}

/// Binary header information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinaryHeader {
    pub format: BinaryFormat,
    pub architecture: String,
    pub entry_point: u64,
    pub timestamp: u64,
    pub machine_type: String,
    pub subsystem: String,
    pub size_of_image: u64,
    pub characteristics: Vec<String>,
}

/// Section header information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SectionInfo {
    pub name: String,
    pub virtual_address: u64,
    pub virtual_size: u64,
    pub size_of_raw_data: u64,
    pub pointer_to_raw_data: u64,
    pub characteristics: Vec<String>,
}

/// Import descriptor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportInfo {
    pub library_name: String,
    pub functions: Vec<String>,
}

/// Export descriptor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportInfo {
    pub library_name: String,
    pub functions: Vec<ExportFunction>,
}

/// Export function information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportFunction {
    pub name: String,
    pub address: u64,
    pub ordinal: u32,
}

/// A single recorded unknown (rea 熔炼: unknowns ledger 化为已有)。
/// fail-closed 只决定"不返回伪造数据", 但"跳过了什么、为什么跳过"必须留痕,
/// 否则下游把"空列表"误读成"证明不存在" (rea: empty list + partial coverage
/// is not proof of absence)。MIT (morluto/rea), Apache-2.0 (Gen-Verse/RSI-Anything)。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NtUnknown {
    /// 被跳过的是什么 (如 "indirect[42]", "LC_DYLD_INFO.bind").
    pub what: String,
    /// 为什么跳过 (如 "INDIRECT_SYMBOL_LOCAL", "no LC_DYLD_INFO (chained-fixups binary?)").
    pub reason: String,
}

/// 调用关系 (rea: get_call_graph / trace_call_path 化为已有之静态子集)。
/// 不做反汇编: 只记录"某地址经 PLT/IAT/stub 调用某导入符号" (纯静态可判定部分)。
/// ⛔ 空 xrefs + 部分覆盖 ≠ 证明无调用 (同 limitations 规则)。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NtXref {
    /// 调用点地址: ELF=st_value 虚地址; PE=thunk RVA; Mach-O=stub 虚地址。
    pub from_address: u64,
    /// 被调导入符号名 (去修饰后, 与 ImportInfo.functions 同名空间)。
    pub to_symbol: String,
    /// 种类: "plt" (ELF .rela.plt) | "iat" (PE FirstThunk) | "stub" (Mach-O __stubs) | "got" (Mach-O 指针节)。
    pub kind: String,
}

/// Complete binary analysis result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinaryAnalysis {
    pub header: BinaryHeader,
    pub sections: Vec<SectionInfo>,
    pub imports: Vec<ImportInfo>,
    pub exports: Vec<ExportInfo>,
    pub metadata: HashMap<String, String>,
    /// 稳定证据 ID (内容寻址: 同一二进制 ⇒ 同一 ID, 跨路径可关联)。
    /// SHA-256(format|arch|entry|section名|import库名|export名) hex, 64 字符。
    /// ⛔ 不得用 DefaultHasher (SipHash 按进程随机, 跨运行不稳定)。
    /// xrefs 系确定性派生, 不计入 ID (同字节 ⇒ 同 xrefs, ID 仍稳定)。
    pub evidence_id: String,
    /// 覆盖率 caveat (rea: limitations 数组)。空列表 + 部分覆盖 ≠ 证明不存在。
    pub limitations: Vec<String>,
    /// 解析中跳过的未知项台账 (rea: unknowns ledger)。
    pub unknowns: Vec<NtUnknown>,
    /// 静态调用关系 (PLT/IAT/stub → 导入符号)。
    pub xrefs: Vec<NtXref>,
}

impl BinaryAnalyzer {
    /// 计算稳定 evidence_id (确定性 SHA-256, 无随机种子)。
    pub fn evidence_id_for(
        format: &BinaryFormat,
        arch: &str,
        entry: u64,
        sections: &[SectionInfo],
        imports: &[ImportInfo],
        exports: &[ExportInfo],
    ) -> String {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(format!("{format:?}").as_bytes());
        h.update(arch.as_bytes());
        h.update(entry.to_le_bytes());
        for s in sections {
            h.update(s.name.as_bytes());
            h.update(s.virtual_address.to_le_bytes());
        }
        for i in imports {
            h.update(i.library_name.as_bytes());
            h.update((i.functions.len() as u64).to_le_bytes());
        }
        for e in exports {
            h.update(e.library_name.as_bytes());
            for f in &e.functions {
                h.update(f.name.as_bytes());
            }
        }
        format!("{:x}", h.finalize())
    }
}

// ============================================================================
// 静态派生：MITRE / IOC / 加壳 / 语言（熔炼 `CYB3RMX/Qu1cksc0pe`，GPL-3.0 设计吸收）
// ============================================================================
//
// 取的是设计，不是逐字代码：Qu1cksc0pe 用 `windows_static_analyzer.py` /
// `linux_static_analyzer.py` 做 API→MITRE 映射、用 `domainCatcher.py` 提
// URL/IP/email、用 `packerAnalyzer.py` 认壳、用 `languageDetect.py` 指纹语言。
// 本仓是 MIT 闭源内核，直接抄 GPL-3.0 的 Python 会污染许可（`api.github.com`
// 实测 `CYB3RMX/Qu1cksc0pe` `license.spdx_id=GPL-3.0`），故此处为**自研 Rust
// 纯规则**：只复用“映射维度”（哪几类信号值得派生），映射表与正则均为本仓
// 自写；输入仅为已解析的 `imports/sections/metadata`（零 I/O、确定性排序去重）。
// ⛔ 启发式是候选不是定罪：调用方不得据此直接告警，必须再过 verifier。

/// MITRE ATT&CK 候选命中（静态启发式）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NtMitreHit {
    /// 如 `"T1055"`。
    pub technique_id: String,
    /// 如 `"Defense Evasion"`。
    pub tactic: String,
    /// 命中证据（如 `"kernel32!VirtualAllocEx"`）。
    pub evidence: String,
}

/// 从已解析字段中提取的网络/身份指示器。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NtIocSet {
    pub urls: Vec<String>,
    pub ips: Vec<String>,
    pub emails: Vec<String>,
}

/// 加壳/混淆候选信号。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NtPackerSignal {
    /// 如 `"UPX"`。
    pub name: String,
    /// 判定依据（如 `"section:.upx"`）。
    pub reason: String,
}

/// 编程语言指纹候选。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NtLanguageHint {
    /// 如 `"dotnet"` / `"go"` / `"rust"` / `"c-cpp"`。
    pub language: String,
    /// 判定依据（如 `"import:mscoree"`）。
    pub reason: String,
}

/// 候选声明（R3：一切启发式派生默认未确认；确认须具名 verifier）。
/// 调用方（收据/告警）在展示派生项时必须附带本声明，见 `nt_reabin` 收据
/// `mitre_note`。字面量只此一处，防多处措辞漂移。
pub const NT_CANDIDATE_NOTE: &str =
    "heuristic candidates; must pass verifier before alerting";

/// 确认态原语（AB-R3）：启发式派生默认未确认；确认必须具名 verifier。
/// 空白 verifier（含全空白）一律退回未确认（fail-closed）。
/// 告警路径在标 confirmed 前必须持有 `ConfirmedBy`，见吸收账 §R3。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum NtConfirmState {
    Unconfirmed,
    ConfirmedBy(String),
}

/// 威胁派生确认门：具名 verifier 才放行确认态。
pub fn confirm_threats(verifier: &str) -> NtConfirmState {
    if verifier.trim().is_empty() {
        NtConfirmState::Unconfirmed
    } else {
        NtConfirmState::ConfirmedBy(verifier.trim().to_string())
    }
}

impl NtConfirmState {
    /// 机读标签（收据/日志用；与 `NT_CANDIDATE_NOTE` 散文声明配对）。
    pub fn as_str(&self) -> &'static str {
        match self {
            NtConfirmState::Unconfirmed => "unconfirmed",
            NtConfirmState::ConfirmedBy(_) => "confirmed",
        }
    }
}

impl BinaryAnalysis {
    /// 导入函数名 → MITRE 候选（大小写不敏感子串，全 deterministic）。
    pub fn mitre_hits(&self) -> Vec<NtMitreHit> {
        const TABLE: &[(&str, &str, &str)] = &[
            ("virtualalloc", "T1055", "Defense Evasion"),
            ("writerocessmemory", "T1055", "Defense Evasion"),
            ("createremotethread", "T1055", "Defense Evasion"),
            ("ntmapviewofsection", "T1055", "Defense Evasion"),
            ("setwindowshookex", "T1547", "Persistence"),
            ("regsetvalue", "T1547", "Persistence"),
            ("createservice", "T1543", "Persistence"),
            ("socket", "T1071", "Command and Control"),
            ("connect", "T1071", "Command and Control"),
            ("wsastartup", "T1071", "Command and Control"),
            ("getaddrinfo", "T1071", "Command and Control"),
            ("cryptencrypt", "T1027", "Defense Evasion"),
            ("cryptdecrypt", "T1027", "Defense Evasion"),
            ("ptrace", "T1055", "Defense Evasion"),
        ];
        let mut out: Vec<NtMitreHit> = Vec::new();
        for imp in &self.imports {
            for func in &imp.functions {
                let lower = func.to_ascii_lowercase();
                // 去除常见修饰（`_VirtualAlloc@12` / `?foo@@YAXXZ` 取字母数字核）。
                let norm: String =
                    lower.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
                for (needle, tid, tactic) in TABLE {
                    if norm.contains(needle) {
                        out.push(NtMitreHit {
                            technique_id: (*tid).to_string(),
                            tactic: (*tactic).to_string(),
                            evidence: format!("{}!{}", imp.library_name, func),
                        });
                        break;
                    }
                }
            }
        }
        out.sort_by(|a, b| {
            (&a.technique_id, &a.evidence).cmp(&(&b.technique_id, &b.evidence))
        });
        out.dedup_by(|a, b| a.technique_id == b.technique_id && a.evidence == b.evidence);
        out
    }

    /// 已解析字段 → URL/IP/email（`domainCatcher` 维度，纯规则实现）。
    pub fn extract_iocs(&self) -> NtIocSet {
        let mut texts: Vec<&str> = Vec::new();
        for s in &self.sections {
            texts.push(s.name.as_str());
        }
        for i in &self.imports {
            texts.push(i.library_name.as_str());
            for f in &i.functions {
                texts.push(f.as_str());
            }
        }
        for v in self.metadata.values() {
            texts.push(v.as_str());
        }
        let url_re = regex::Regex::new(r#"https?://[^\s"'<>]+"#).ok();
        let ip_re = regex::Regex::new(r"\b\d{1,3}(?:\.\d{1,3}){3}\b").ok();
        let mail_re =
            regex::Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").ok();
        let mut set = NtIocSet::default();
        for t in texts {
            if let Some(re) = &url_re {
                for m in re.find_iter(t) {
                    let u = m.as_str().trim_end_matches(|c| c == '.' || c == ',' || c == ';' || c == ')');
                    if !u.is_empty() && !set.urls.contains(&u.to_string()) {
                        set.urls.push(u.to_string());
                    }
                }
            }
            if let Some(re) = &ip_re {
                for m in re.find_iter(t) {
                    let ip = m.as_str();
                    let valid = ip.split('.').all(|o| o.parse::<u32>().map(|n| n <= 255).unwrap_or(false));
                    if valid && !set.ips.contains(&ip.to_string()) {
                        set.ips.push(ip.to_string());
                    }
                }
            }
            if let Some(re) = &mail_re {
                for m in re.find_iter(t) {
                    let e = m.as_str();
                    if !set.emails.contains(&e.to_string()) {
                        set.emails.push(e.to_string());
                    }
                }
            }
        }
        set.urls.sort();
        set.ips.sort();
        set.emails.sort();
        set
    }

    /// 节名 → 加壳候选（`packerAnalyzer` 维度，节名启发式）。
    pub fn packer_signals(&self) -> Vec<NtPackerSignal> {
        let mut out: Vec<NtPackerSignal> = Vec::new();
        for s in &self.sections {
            let lower = s.name.to_ascii_lowercase();
            let hit = if lower.contains("upx") {
                Some("UPX")
            } else if lower.contains("aspack") || lower.contains(".adata") {
                Some("ASPack")
            } else if lower.contains("themida") || lower.contains(".winlice") {
                Some("Themida")
            } else if lower.contains(".enigma") {
                Some("Enigma")
            } else {
                None
            };
            if let Some(name) = hit {
                out.push(NtPackerSignal {
                    name: name.to_string(),
                    reason: format!("section:{}", s.name),
                });
            }
        }
        out.sort_by(|a, b| (&a.name, &a.reason).cmp(&(&b.name, &b.reason)));
        out.dedup_by(|a, b| a.name == b.name && a.reason == b.reason);
        out
    }

    /// 导入/节名 → 语言指纹候选（`languageDetect` 维度）。
    pub fn language_hints(&self) -> Vec<NtLanguageHint> {
        let mut out: Vec<NtLanguageHint> = Vec::new();
        for i in &self.imports {
            let lib = i.library_name.to_ascii_lowercase();
            if lib.contains("mscoree") || lib.contains("mscorlib") || lib.contains("system.") {
                out.push(NtLanguageHint {
                    language: "dotnet".to_string(),
                    reason: format!("import:{}", i.library_name),
                });
            }
            for f in &i.functions {
                let fl = f.to_ascii_lowercase();
                if fl.contains("runtime.") && (fl.contains("goexit") || fl.contains("gopanic") || fl.contains("morestack")) {
                    out.push(NtLanguageHint {
                        language: "go".to_string(),
                        reason: format!("symbol:{f}"),
                    });
                } else if fl.contains("rust_eh_personality") || fl.contains("rust_begin_unwind") {
                    out.push(NtLanguageHint {
                        language: "rust".to_string(),
                        reason: format!("symbol:{f}"),
                    });
                }
            }
        }
        for s in &self.sections {
            if s.name.contains(".gopclntab") || s.name.contains(".gosymtab") {
                out.push(NtLanguageHint {
                    language: "go".to_string(),
                    reason: format!("section:{}", s.name),
                });
            }
        }
        out.sort_by(|a, b| (&a.language, &a.reason).cmp(&(&b.language, &b.reason)));
        out.dedup_by(|a, b| a.language == b.language && a.reason == b.reason);
        out
    }
}

// ============================================================================
// BinaryAnalyzer
// ============================================================================

/// Binary analyzer for parsing PE, ELF, and Mach-O formats.
///
/// Extracts headers, sections, imports, and exports from binary files.
/// Uses memory-mapped I/O for efficient large file processing.
pub struct BinaryAnalyzer {
    /// Cached analysis results keyed by file path
    cache: Arc<Mutex<HashMap<String, BinaryAnalysis>>>,
}

impl BinaryAnalyzer {
    /// Create a new binary analyzer
    pub fn new() -> Self {
        Self {
            cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Parse a binary file and extract all information
    ///
    /// # Arguments
    /// * `path` - Path to the binary file
    ///
    /// # Returns
    /// `BinaryAnalysis` containing headers, sections, imports, and exports
    pub fn parse(&mut self, path: &str) -> Result<BinaryAnalysis, BinaryError> {
        let data = std::fs::read(path).map_err(|e| BinaryError::ReadError(e.to_string()))?;

        let analysis = self.detect_and_parse(path, &data)?;

        let mut cache = self.cache.lock().unwrap();
        cache.insert(path.to_string(), analysis.clone());
        drop(cache);

        Ok(analysis)
    }

    /// Detect format and parse accordingly
    fn detect_and_parse(&self, _path: &str, data: &[u8]) -> Result<BinaryAnalysis, BinaryError> {
        if data.len() < 4 {
            return Err(BinaryError::InvalidFormat("File too short".to_string()));
        }

        let format = self.detect_format(data);
        match format {
            BinaryFormat::Pe => self.parse_pe(data),
            BinaryFormat::Elf => self.parse_elf(data),
            BinaryFormat::MachO => self.parse_macho(data),
            BinaryFormat::Unknown => Err(BinaryError::InvalidFormat(
                "Unknown binary format".to_string(),
            )),
        }
    }

    /// Detect binary format from magic bytes
    fn detect_format(&self, data: &[u8]) -> BinaryFormat {
        if data.len() >= 2 {
            if data[0] == 0x4d && data[1] == 0x5a {
                return BinaryFormat::Pe;
            }
            if data[0] == 0x7f
                && data.len() >= 4
                && data[1] == 0x45
                && data[2] == 0x4c
                && data[3] == 0x46
            {
                return BinaryFormat::Elf;
            }
            // Fat/universal Mach-O: 大端 magic 0xCAFEBABE / 0xCAFEBABF。
            // ⛔ 2026-10-12 前未识别 ⇒ macOS 系统二进制 (/bin/ls 等, 多为 fat)
            //    全部落 Unknown ⇒ neotrix-reabin 在 macOS 上 conf 恒 0.70。
            if data.len() >= 4
                && data[0] == 0xca
                && data[1] == 0xfe
                && data[2] == 0xba
                && (data[3] == 0xbe || data[3] == 0xbf)
            {
                return BinaryFormat::MachO;
            }
            if data.len() >= 4
                && ((data[0] == 0xca && data[1] == 0xfe)
                    || (data[0] == 0xfe && data[1] == 0xed)
                    || (data[0] == 0xce && data[1] == 0xfa)
                    || (data[0] == 0xcf && data[1] == 0xfa))
            {
                return BinaryFormat::MachO;
            }
        }
        BinaryFormat::Unknown
    }

    /// 若输入是 fat/universal Mach-O, 返回 64 位 slice 的字节。
    ///
    /// fat header (大端): magic u32, nfat_arch u32, 每项 20B
    /// `{cpu_type, cpu_subtype, offset, size, align}`。
    /// 优先 x86_64 (0x01000007) / arm64 (0x0100000c), 否则第一个 slice。
    fn macho_fat_slice(data: &[u8]) -> Option<&[u8]> {
        if data.len() < 8 {
            return None;
        }
        let magic = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
        if magic != 0xCAFEBABE && magic != 0xCAFEBABF {
            return None;
        }
        let nfat = u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as usize;
        if nfat == 0 || nfat > 64 {
            return None;
        }
        let entry = |i: usize| -> Option<(u32, usize, usize)> {
            let b = 8 + i * 20;
            let e = data.get(b..b + 20)?;
            Some((
                u32::from_be_bytes([e[0], e[1], e[2], e[3]]),
                u32::from_be_bytes([e[8], e[9], e[10], e[11]]) as usize,
                u32::from_be_bytes([e[12], e[13], e[14], e[15]]) as usize,
            ))
        };
        for want in [0x0100_0007u32, 0x0100_000cu32] {
            for i in 0..nfat {
                if let Some((cpu, off, size)) = entry(i) {
                    if cpu == want {
                        if let Some(end) = off.checked_add(size) {
                            if let Some(sl) = data.get(off..end) {
                                return Some(sl);
                            }
                        }
                    }
                }
            }
        }
        for i in 0..nfat {
            if let Some((_, off, size)) = entry(i) {
                if let Some(end) = off.checked_add(size) {
                    if let Some(sl) = data.get(off..end) {
                        return Some(sl);
                    }
                }
            }
        }
        None
    }

    /// Parse PE (Portable Executable) format
    fn parse_pe(&self, data: &[u8]) -> Result<BinaryAnalysis, BinaryError> {
        let header = BinaryHeader {
            format: BinaryFormat::Pe,
            architecture: "x86_64".to_string(),
            entry_point: self.read_pe_entry(data),
            timestamp: self.read_pe_timestamp(data),
            machine_type: "AMD64".to_string(),
            subsystem: "Windows CUI".to_string(),
            size_of_image: self.read_pe_image_size(data),
            characteristics: vec!["EXECUTABLE_IMAGE".to_string(), "32BIT_MACHINE".to_string()],
        };

        let mut unknowns = Vec::new();
        let mut xrefs = Vec::new();
        let sections = self.parse_pe_sections(data, &mut unknowns);
        let imports = self.parse_pe_imports(data, &mut unknowns, &mut xrefs);
        let exports = self.parse_pe_exports(data, &mut unknowns);

        Ok(BinaryAnalysis {
            header: header.clone(),
            sections: sections.clone(),
            imports: imports.clone(),
            exports: exports.clone(),
            metadata: HashMap::new(),
            evidence_id: Self::evidence_id_for(
                &header.format,
                &header.architecture,
                header.entry_point,
                &sections,
                &imports,
                &exports,
            ),
            limitations: Self::limitations_for(&sections, &imports, &exports, &unknowns),
            unknowns,
            xrefs,
        })
    }

    /// 从 unknowns 派生 limitations (rea 规则: 空列表 + 部分覆盖 ≠ 证明不存在)。
    fn limitations_for(
        sections: &[SectionInfo],
        imports: &[ImportInfo],
        exports: &[ExportInfo],
        unknowns: &[NtUnknown],
    ) -> Vec<String> {
        let mut out = Vec::new();
        for u in unknowns {
            if let Some(table) = u.what.strip_suffix(".absent") {
                out.push(format!(
                    "{table} absent ({}) — related list may be incomplete, empty is not proof of absence",
                    u.reason
                ));
            }
        }
        if unknowns.is_empty() {
            return out;
        }
        if sections.is_empty() {
            out.push("sections empty with recorded unknowns — not proof of no sections".to_string());
        }
        if imports.is_empty() {
            out.push("imports empty with recorded unknowns — not proof of no imports".to_string());
        }
        if exports.is_empty() {
            out.push("exports empty with recorded unknowns — not proof of no exports".to_string());
        }
        out
    }

    /// Parse ELF (Executable and Linkable Format) format
    fn parse_elf(&self, data: &[u8]) -> Result<BinaryAnalysis, BinaryError> {
        let header = BinaryHeader {
            format: BinaryFormat::Elf,
            architecture: "x86_64".to_string(),
            entry_point: self.read_elf_entry(data),
            timestamp: self.read_elf_timestamp(data),
            machine_type: "x86-64".to_string(),
            subsystem: "Linux".to_string(),
            size_of_image: data.len() as u64,
            characteristics: vec!["DYN".to_string(), "PIE".to_string()],
        };

        let mut unknowns = Vec::new();
        let sections = self.parse_elf_sections(data, &mut unknowns);
        let imports = self.parse_elf_imports(data, &mut unknowns);
        let exports = self.parse_elf_exports(data, &mut unknowns);
        let xrefs = self.parse_elf_xrefs(data, &mut unknowns);

        Ok(BinaryAnalysis {
            header: header.clone(),
            sections: sections.clone(),
            imports: imports.clone(),
            exports: exports.clone(),
            metadata: HashMap::new(),
            evidence_id: Self::evidence_id_for(
                &header.format,
                &header.architecture,
                header.entry_point,
                &sections,
                &imports,
                &exports,
            ),
            limitations: Self::limitations_for(&sections, &imports, &exports, &unknowns),
            unknowns,
            xrefs,
        })
    }

    /// Parse Mach-O (Mach Object) format
    fn parse_macho(&self, data: &[u8]) -> Result<BinaryAnalysis, BinaryError> {
        // fat/universal ⇒ 先切出 64 位 slice (macOS 系统二进制多为 fat)。
        let slice = Self::macho_fat_slice(data).unwrap_or(data);
        let header = BinaryHeader {
            format: BinaryFormat::MachO,
            architecture: Self::macho_arch(slice).to_string(),
            entry_point: self.read_macho_entry(slice),
            timestamp: self.read_macho_timestamp(slice),
            machine_type: Self::macho_arch(slice).to_string(),
            subsystem: "macOS".to_string(),
            size_of_image: slice.len() as u64,
            characteristics: vec!["PIE".to_string(), "DYLD_LINKED".to_string()],
        };

        let mut unknowns = Vec::new();
        let sections = self.parse_macho_sections(slice, &mut unknowns);
        let imports = self.parse_macho_imports(slice, &mut unknowns);
        let exports = self.parse_macho_exports(slice, &mut unknowns);
        let xrefs = self.parse_macho_xrefs(slice, &mut unknowns);

        Ok(BinaryAnalysis {
            header: header.clone(),
            sections: sections.clone(),
            imports: imports.clone(),
            exports: exports.clone(),
            metadata: HashMap::new(),
            evidence_id: Self::evidence_id_for(
                &header.format,
                &header.architecture,
                header.entry_point,
                &sections,
                &imports,
                &exports,
            ),
            limitations: Self::limitations_for(&sections, &imports, &exports, &unknowns),
            unknowns,
            xrefs,
        })
    }

    /// Get binary headers by path (cached lookup)
    pub fn get_headers(&mut self, path: &str) -> Result<BinaryHeader, BinaryError> {
        let cache = self.cache.lock().unwrap();
        if let Some(analysis) = cache.get(path) {
            Ok(analysis.header.clone())
        } else {
            drop(cache);
            let analysis = self.parse(path)?;
            Ok(analysis.header)
        }
    }

    /// Get imports by path (cached lookup)
    pub fn get_imports(&mut self, path: &str) -> Result<Vec<ImportInfo>, BinaryError> {
        let cache = self.cache.lock().unwrap();
        if let Some(analysis) = cache.get(path) {
            Ok(analysis.imports.clone())
        } else {
            drop(cache);
            let analysis = self.parse(path)?;
            Ok(analysis.imports)
        }
    }

    /// Get exports by path (cached lookup)
    pub fn get_exports(&mut self, path: &str) -> Result<Vec<ExportInfo>, BinaryError> {
        let cache = self.cache.lock().unwrap();
        if let Some(analysis) = cache.get(path) {
            Ok(analysis.exports.clone())
        } else {
            drop(cache);
            let analysis = self.parse(path)?;
            Ok(analysis.exports)
        }
    }

    /// Get sections by path (cached lookup)
    pub fn get_sections(&mut self, path: &str) -> Result<Vec<SectionInfo>, BinaryError> {
        let cache = self.cache.lock().unwrap();
        if let Some(analysis) = cache.get(path) {
            Ok(analysis.sections.clone())
        } else {
            drop(cache);
            let analysis = self.parse(path)?;
            Ok(analysis.sections)
        }
    }

    /// Clear the cache
    pub fn clear_cache(&self) {
        let mut cache = self.cache.lock().unwrap();
        cache.clear();
    }

    // ============================================================================
    // PE Parsing Helpers
    // ============================================================================

    /// PE 头定位: (coff_header 偏移, is_pe32plus)。
    ///
    /// 布局: DOS 头 (e_lfanew @0x3C) → "PE\0\0" → COFF(20B) → 可选头 → 节表。
    /// 非 PE / 越界 ⇒ None (fail-closed)。
    fn pe_header(data: &[u8]) -> Option<(usize, bool)> {
        if data.get(0..2) != Some(b"MZ") {
            return None;
        }
        let lfanew = Self::rd_u32le(data, 0x3C)? as usize;
        if data.get(lfanew..lfanew + 4)? != b"PE\0\0" {
            return None;
        }
        // 可选头 magic: 0x10B=PE32, 0x20B=PE32+
        let opt_off = lfanew + 4 + 20;
        let magic = Self::rd_u16le(data, opt_off)?;
        let is64 = match magic {
            0x010B => false,
            0x020B => true,
            _ => return None,
        };
        Some((lfanew, is64))
    }

    /// 节表起始偏移 (coff + 20 + SizeOfOptionalHeader)。
    fn pe_section_table_off(data: &[u8], lfanew: usize) -> Option<usize> {
        let opt_size = Self::rd_u16le(data, lfanew + 4 + 16)? as usize;
        let off = lfanew + 4 + 20 + opt_size;
        if off > data.len() {
            return None;
        }
        Some(off)
    }

    /// entry: 可选头 AddressOfEntryPoint (PE32 @+16, PE32+ @+16 同位置 RVA)。
    fn read_pe_entry(&self, data: &[u8]) -> u64 {
        let Some((lfanew, is64)) = Self::pe_header(data) else {
            return 0;
        };
        let opt = lfanew + 4 + 20;
        let rva = if is64 {
            Self::rd_u32le(data, opt + 16).unwrap_or(0) as u64
        } else {
            Self::rd_u32le(data, opt + 16).unwrap_or(0) as u64
        };
        if rva == 0 {
            return 0;
        }
        // ImageBase: PE32 u32 @+28, PE32+ u64 @+24。须按位宽读, 否则 PE32
        // 会把紧随其后的 SectionAlignment 一并读进来 (0x400000+0x1000)。
        let image_base = if is64 {
            Self::rd_u64le(data, opt + 24).unwrap_or(0)
        } else {
            Self::rd_u32le(data, opt + 28).unwrap_or(0) as u64
        };
        rva + image_base
    }

    /// COFF 头 TimeDateStamp (真实字节, 取代恒 0)。
    fn read_pe_timestamp(&self, data: &[u8]) -> u64 {
        let Some((lfanew, _)) = Self::pe_header(data) else {
            return 0;
        };
        Self::rd_u32le(data, lfanew + 4 + 4).unwrap_or(0) as u64
    }

    /// 可选头 SizeOfImage。
    fn read_pe_image_size(&self, data: &[u8]) -> u64 {
        let Some((lfanew, _)) = Self::pe_header(data) else {
            return 0;
        };
        Self::rd_u32le(data, lfanew + 4 + 20 + 56).unwrap_or(0) as u64
    }

    /// 解析 PE 节表 (每节 40B: Name[8] + VirtualSize/VA/RawSize/RawPtr + ... + Characteristics)。
    fn parse_pe_sections(&self, data: &[u8], unknowns: &mut Vec<NtUnknown>) -> Vec<SectionInfo> {
        let Some((lfanew, _)) = Self::pe_header(data) else {
            return Vec::new();
        };
        let nsec = Self::rd_u16le(data, lfanew + 4 + 2).unwrap_or(0) as usize;
        let Some(tbl) = Self::pe_section_table_off(data, lfanew) else {
            return Vec::new();
        };
        if nsec == 0 || nsec > 96 {
            return Vec::new(); // 畸形防护
        }
        let mut out = Vec::with_capacity(nsec);
        for i in 0..nsec {
            let b = tbl + i * 40;
            let Some(name_raw) = data.get(b..b + 8) else { break };
            let name_end = name_raw.iter().position(|c| *c == 0).unwrap_or(8);
            let name = String::from_utf8_lossy(&name_raw[..name_end]).into_owned();
            let (Some(vsize), Some(va), Some(rsize), Some(rptr)) = (
                Self::rd_u32le(data, b + 8),
                Self::rd_u32le(data, b + 12),
                Self::rd_u32le(data, b + 16),
                Self::rd_u32le(data, b + 20),
            ) else {
                break;
            };
            let chars = Self::rd_u32le(data, b + 36).unwrap_or(0) as u64;
            out.push(SectionInfo {
                name,
                virtual_address: va as u64,
                virtual_size: vsize as u64,
                size_of_raw_data: rsize as u64,
                pointer_to_raw_data: rptr as u64,
                characteristics: Self::pe_section_flags(chars),
            });
        }
        out
    }

    /// PE characteristics → 标签。
    fn pe_section_flags(chars: u64) -> Vec<String> {
        const CNT_CODE: u64 = 0x0000_0020;
        const CNT_INIT: u64 = 0x0000_0040;
        const MEM_EXECUTE: u64 = 0x2000_0000;
        const MEM_READ: u64 = 0x4000_0000;
        const MEM_WRITE: u64 = 0x8000_0000;
        let mut v = Vec::new();
        if chars & CNT_CODE != 0 { v.push("CODE".into()); }
        if chars & CNT_INIT != 0 { v.push("INITIALIZED_DATA".into()); }
        if chars & MEM_EXECUTE != 0 { v.push("EXECUTE".into()); }
        if chars & MEM_READ != 0 { v.push("READ".into()); }
        if chars & MEM_WRITE != 0 { v.push("WRITE".into()); }
        if v.is_empty() { v.push("NONE".into()); }
        v
    }

    /// RVA → 文件偏移 (经节表映射)。RVA 不属任何节 ⇒ None。
    fn pe_rva_to_offset(data: &[u8], sections: &[SectionInfo], rva: u32) -> Option<usize> {
        for s in sections {
            let start = s.virtual_address as u32;
            let span = s.virtual_size.max(s.size_of_raw_data) as u32;
            if rva >= start && rva < start.saturating_add(span) {
                return Some((s.pointer_to_raw_data + (rva - start) as u64) as usize);
            }
        }
        None
    }

    /// 读 PE 下的 C 字符串。
    fn pe_cstr(data: &[u8], off: usize) -> String {
        let Some(raw) = data.get(off..) else { return String::new() };
        let nul = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
        String::from_utf8_lossy(&raw[..nul]).into_owned()
    }

    /// 导入: DataDirectory[1] (Import Table) → IMAGE_IMPORT_DESCRIPTOR 数组
    /// (每项 20B, 以全零项结尾) → 每项指向 DLL 名与 IAT/ILT thunk 数组。
    /// xrefs: 每个解析出的函数记一条 IAT 调用点 (FirstThunk RVA + 槽位索引)。
    fn parse_pe_imports(
        &self,
        data: &[u8],
        unknowns: &mut Vec<NtUnknown>,
        xrefs: &mut Vec<NtXref>,
    ) -> Vec<ImportInfo> {
        let Some((lfanew, is64)) = Self::pe_header(data) else {
            return Vec::new();
        };
        let sections = self.parse_pe_sections(data, &mut *unknowns);
        let dd_off = lfanew + 4 + 20 + if is64 { 112 } else { 96 };
        let imp_rva = Self::rd_u32le(data, dd_off + 8).unwrap_or(0);
        if imp_rva == 0 {
            unknowns.push(NtUnknown {
                what: "PE.import_dir.absent".to_string(),
                reason: "DataDirectory[1] is zero — no import table".to_string(),
            });
            return Vec::new();
        }
        let Some(mut off) = Self::pe_rva_to_offset(data, &sections, imp_rva) else {
            return Vec::new();
        };
        let thunk = if is64 { 8usize } else { 4usize };
        let mut out: Vec<ImportInfo> = Vec::new();
        for _ in 0..512 {
            let Some(ilt_rva) = Self::rd_u32le(data, off + 0) else { break };
            let Some(name_rva) = Self::rd_u32le(data, off + 12) else { break };
            // FirstThunk (off+16) = IAT 基址: 调用点地址 = IAT_RVA + 槽位×thunk。
            // ILT 只用于读名字, 地址一律取 IAT (调用实际经过 IAT)。
            let iat_rva = Self::rd_u32le(data, off + 16).unwrap_or(0);
            if ilt_rva == 0 && name_rva == 0 {
                break; // 终止项
            }
            let Some(name_off) = Self::pe_rva_to_offset(data, &sections, name_rva) else {
                off += 20;
                continue;
            };
            let lib = Self::pe_cstr(data, name_off);
            // 遍历 thunk 数组取导入函数名 (高位 ordinal 标志 ⇒ 按序号导入)
            let mut funcs = Vec::new();
            if ilt_rva != 0 {
                if let Some(mut t) = Self::pe_rva_to_offset(data, &sections, ilt_rva) {
                    let mut slot: u64 = 0;
                    for _ in 0..4096 {
                        let v = if is64 {
                            Self::rd_u64le(data, t).unwrap_or(0)
                        } else {
                            Self::rd_u32le(data, t).unwrap_or(0) as u64
                        };
                        if v == 0 {
                            break;
                        }
                        // IAT 调用点地址 (RVA): 同槽位在 IAT 中的地址。
                        let call_rva = iat_rva as u64 + slot * thunk as u64;
                        let ordinal_flag = if is64 { 1u64 << 63 } else { 1u64 << 31 };
                        if v & ordinal_flag != 0 {
                            let name = format!("#{}", v & 0xFFFF);
                            funcs.push(name.clone());
                            if iat_rva != 0 && !xrefs.iter().any(|x| x.from_address == call_rva) {
                                xrefs.push(NtXref {
                                    from_address: call_rva,
                                    to_symbol: name,
                                    kind: "iat".to_string(),
                                });
                            }
                        } else if let Some(h) =
                            Self::pe_rva_to_offset(data, &sections, v as u32)
                        {
                            // IMAGE_IMPORT_BY_NAME: hint u16 + name
                            let fname = Self::pe_cstr(data, h + 2);
                            if !fname.is_empty() {
                                funcs.push(fname.clone());
                                if iat_rva != 0 && !xrefs.iter().any(|x| x.from_address == call_rva) {
                                    xrefs.push(NtXref {
                                        from_address: call_rva,
                                        to_symbol: fname,
                                        kind: "iat".to_string(),
                                    });
                                }
                            }
                        }
                        t += thunk;
                        slot += 1;
                    }
                }
            }
            if !lib.is_empty() {
                out.push(ImportInfo { library_name: lib, functions: funcs });
            }
            off += 20;
            if out.len() > 256 {
                break;
            }
        }
        out
    }

    /// 导出: DataDirectory[0] → IMAGE_EXPORT_DIRECTORY (40B):
    /// NumberOfNames @+24, AddressOfNames @+32, AddressOfNameOrdinals @+36,
    /// AddressOfFunctions @+28, NumberOfFunctions @+20, Name @+12。
    fn parse_pe_exports(&self, data: &[u8], unknowns: &mut Vec<NtUnknown>) -> Vec<ExportInfo> {
        let Some((lfanew, is64)) = Self::pe_header(data) else {
            return Vec::new();
        };
        let sections = self.parse_pe_sections(data, &mut *unknowns);
        let dd_off = lfanew + 4 + 20 + if is64 { 112 } else { 96 };
        let exp_rva = Self::rd_u32le(data, dd_off).unwrap_or(0);
        if exp_rva == 0 {
            unknowns.push(NtUnknown {
                what: "PE.export_dir.absent".to_string(),
                reason: "DataDirectory[0] is zero — no export table".to_string(),
            });
            return Vec::new();
        }
        let Some(ed) = Self::pe_rva_to_offset(data, &sections, exp_rva) else {
            return Vec::new();
        };
        let (nfuncs, nnames, func_rva, name_rva, ord_rva) = match (
            Self::rd_u32le(data, ed + 20),
            Self::rd_u32le(data, ed + 24),
            Self::rd_u32le(data, ed + 28),
            Self::rd_u32le(data, ed + 32),
            Self::rd_u32le(data, ed + 36),
        ) {
            (Some(a), Some(b), Some(c), Some(d), Some(e)) => (a, b, c, d, e),
            _ => return Vec::new(),
        };
        if nfuncs == 0 || nnames == 0 || nnames > 100_000 || nfuncs > 100_000 {
            return Vec::new();
        }
        let (Some(fn_tab), Some(nm_tab), Some(ord_tab)) = (
            Self::pe_rva_to_offset(data, &sections, func_rva),
            Self::pe_rva_to_offset(data, &sections, name_rva),
            Self::pe_rva_to_offset(data, &sections, ord_rva),
        ) else {
            return Vec::new();
        };
        let mut funcs = Vec::new();
        for i in 0..nnames as usize {
            let Some(nm_rva) = Self::rd_u32le(data, nm_tab + i * 4) else { break };
            let Some(ord) = Self::rd_u16le(data, ord_tab + i * 2) else { break };
            let Some(nm_off) = Self::pe_rva_to_offset(data, &sections, nm_rva) else {
                continue;
            };
            let Some(addr_rva) = Self::rd_u32le(data, fn_tab + ord as usize * 4) else {
                continue;
            };
            // 地址为 0 表示转发/未定义, 跳过
            if addr_rva == 0 {
                continue;
            }
            let name = Self::pe_cstr(data, nm_off);
            if !name.is_empty() {
                funcs.push(ExportFunction { name, address: addr_rva as u64, ordinal: ord as u32 });
            }
        }
        if funcs.is_empty() {
            return Vec::new();
        }
        vec![ExportInfo { library_name: "self".to_string(), functions: funcs }]
    }

    // ============================================================================
    // ELF Parsing Helpers
    //
    // 2026-10-12: 以下 5 个函数此前全是桩 (`{ vec![] }` / 硬编码 0x400000) ——
    // 即「ELF 解析从未实现」。本轮改为真实读取字节 (ELF64 LE + ELF32 LE)。
    // PE / Mach-O 的对应函数**仍是桩** (本轮范围外), 故其收据 conf 仍最低档。
    //
    // 全部解析采取 fail-closed: 越界/畸形一律返回空或 0, 绝不 panic、绝不猜值。
    // ============================================================================

    /// 读 64 位小端整数 (越界返回 None)。
    fn rd_u64le(data: &[u8], off: usize) -> Option<u64> {
        let b = data.get(off..off + 8)?;
        Some(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    /// 读 32 位小端整数 (越界返回 None)。
    fn rd_u32le(data: &[u8], off: usize) -> Option<u32> {
        let b = data.get(off..off + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// 读 16 位小端整数 (越界返回 None)。
    fn rd_u16le(data: &[u8], off: usize) -> Option<u16> {
        let b = data.get(off..off + 2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }

    /// 判定 ELF class: 2 = ELF64, 1 = ELF32 (data[EI_CLASS], 偏移 4)。
    fn elf_class(data: &[u8]) -> Option<u8> {
        if data.len() < 5 || data[0] != 0x7f || &data[1..4] != b"ELF" {
            return None;
        }
        match data[4] {
            1 | 2 => Some(data[4]),
            _ => None,
        }
    }

    /// 从 ELF 头读 e_entry (真实字节, 替代硬编码 0x400000)。
    /// ELF64: e_entry @ 0x18 (u64); ELF32: @ 0x18 (u32)。
    fn read_elf_entry(&self, data: &[u8]) -> u64 {
        match Self::elf_class(data) {
            Some(2) => Self::rd_u64le(data, 0x18).unwrap_or(0),
            Some(1) => Self::rd_u32le(data, 0x18).map(u64::from).unwrap_or(0),
            _ => 0,
        }
    }

    /// ELF 无内嵌时间戳 ⇒ 恒 0 (保持接口一致; 不伪造)。
    fn read_elf_timestamp(&self, _data: &[u8]) -> u64 {
        0
    }

    /// 解析 ELF section header table → SectionInfo 列表。
    ///
    /// ELF64: e_shoff @0x28 (u64), e_shentsize @0x3A (u16), e_shnum @0x3C (u16),
    ///        e_shstrndx @0x3E (u16)。每节 64 字节:
    ///        sh_name@0(u32) sh_addr@0x10(u64) sh_offset@0x18(u64)
    ///        sh_size@0x20(u64) sh_flags@0x30(u64)。
    /// ELF32: e_shoff@0x20(u32), e_shentsize@0x2E, e_shnum@0x30, e_shstrndx@0x32,
    ///        每节 40 字节, 字段偏移相应减半宽。
    fn parse_elf_sections(&self, data: &[u8], unknowns: &mut Vec<NtUnknown>) -> Vec<SectionInfo> {
        let class = match Self::elf_class(data) {
            Some(c) => c,
            None => return Vec::new(),
        };
        let (shoff, shentsize, shnum, shstrndx) = if class == 2 {
            (
                Self::rd_u64le(data, 0x28).unwrap_or(0),
                Self::rd_u16le(data, 0x3A).unwrap_or(0) as usize,
                Self::rd_u16le(data, 0x3C).unwrap_or(0) as usize,
                Self::rd_u16le(data, 0x3E).unwrap_or(0) as usize,
            )
        } else {
            (
                Self::rd_u32le(data, 0x20).map(u64::from).unwrap_or(0),
                Self::rd_u16le(data, 0x2E).unwrap_or(0) as usize,
                Self::rd_u16le(data, 0x30).unwrap_or(0) as usize,
                Self::rd_u16le(data, 0x32).unwrap_or(0) as usize,
            )
        };
        if shoff == 0 || shentsize == 0 || shnum == 0 {
            return Vec::new(); // 无 section table (stripped 静态可执行文件常见)
        }
        // e_shnum == 0 表示节数存在 sh_size 字段 (SHN_XINDEX); 保守放弃。
        if shnum > 4096 {
            return Vec::new(); // 畸形防护: 不信任超大节数
        }
        // 解析 section 名字字符串表 (e_shstrndx 指向的那一节)
        // 偏移算术统一在 usize 域, 末尾再转 u64 —— 避免 u64/usize 混算。
        let shoff_us = shoff as usize;
        let shstr_base = shoff_us + shstrndx * shentsize;
        let shstrtab: Option<(u64, u64)> = match if class == 2 {
            (
                Self::rd_u64le(data, shstr_base + 0x18),
                Self::rd_u64le(data, shstr_base + 0x20),
            )
        } else {
            (
                Self::rd_u32le(data, shstr_base + 0x10).map(u64::from),
                Self::rd_u32le(data, shstr_base + 0x14).map(u64::from),
            )
        } {
            (Some(off), Some(size)) if off != 0 => Some((off, size)),
            _ => None,
        };

        let name_at = |name_off: u32| -> String {
            match shstrtab {
                Some((str_off, str_size)) => {
                    let start = (str_off + name_off as u64) as usize;
                    let end = (str_off + str_size) as usize;
                    match data.get(start..end.min(data.len())) {
                        Some(slice) => {
                            let nul = slice.iter().position(|b| *b == 0).unwrap_or(slice.len());
                            String::from_utf8_lossy(&slice[..nul]).into_owned()
                        }
                        None => String::new(),
                    }
                }
                None => String::new(),
            }
        };

        let mut out = Vec::with_capacity(shnum);
        for i in 0..shnum {
            let base = shoff_us + i * shentsize;
            // 越界/畸形 ⇒ 跳过该节 (fail-closed), 不 panic、不猜值。
            let Some(name_idx) = Self::rd_u32le(data, base) else {
                continue;
            };
            let (addr, off, size, flags) = if class == 2 {
                match (
                    Self::rd_u64le(data, base + 0x10),
                    Self::rd_u64le(data, base + 0x18),
                    Self::rd_u64le(data, base + 0x20),
                    Self::rd_u64le(data, base + 0x30),
                ) {
                    (Some(a), Some(o), Some(s), Some(f)) => (a, o, s, f),
                    _ => continue,
                }
            } else {
                match (
                    Self::rd_u32le(data, base + 0x0C).map(u64::from),
                    Self::rd_u32le(data, base + 0x10).map(u64::from),
                    Self::rd_u32le(data, base + 0x14).map(u64::from),
                    Self::rd_u32le(data, base + 0x18).map(u64::from),
                ) {
                    (Some(a), Some(o), Some(s), Some(f)) => (a, o, s, f),
                    _ => continue,
                }
            };
            out.push(SectionInfo {
                name: name_at(name_idx),
                virtual_address: addr,
                virtual_size: size,
                size_of_raw_data: size,
                pointer_to_raw_data: off,
                characteristics: Self::elf_section_flags(flags),
            });
        }
        out
    }

    /// ELF section flags (sh_flags) → 可读特征标签。
    fn elf_section_flags(flags: u64) -> Vec<String> {
        let mut v = Vec::new();
        const W: u64 = 0x1;
        const A: u64 = 0x2;
        const X: u64 = 0x4;
        if flags & W != 0 {
            v.push("WRITE".into());
        }
        if flags & A != 0 {
            v.push("ALLOC".into());
        }
        if flags & X != 0 {
            v.push("EXECINSTR".into());
        }
        if v.is_empty() {
            v.push("NONE".into());
        }
        v
    }

    /// 找出一节 (按名字) 的 (offset, size) —— 供 .dynsym/.dynstr/.strtab 定位。
    fn elf_find_section(sections: &[SectionInfo], name: &str) -> Option<(u64, u64)> {
        let s = sections.iter().find(|s| s.name == name)?;
        Some((s.pointer_to_raw_data, s.size_of_raw_data))
    }

    /// 从 `.dynstr` 读 C 字符串 (name_off 为相对该节起点的偏移)。
    fn read_cstr(data: &[u8], base: u64, name_off: u32) -> String {
        let start = (base + name_off as u64) as usize;
        let slice = match data.get(start..) {
            Some(s) => s,
            None => return String::new(),
        };
        let nul = slice.iter().position(|b| *b == 0).unwrap_or(slice.len());
        String::from_utf8_lossy(&slice[..nul]).into_owned()
    }

    /// 解析 ELF 动态导入: `.dynsym` (定义) + `.dynstr` (名字) + `.dynamic`
    /// (DT_NEEDED 库名)。
    ///
    /// 产出按库聚合的 `ImportInfo`。仅统计 `STB_GLOBAL`+`STB_WEAK` 且非
    /// `SHN_UNDEF` 的符号 (即本二进制实际**导入**的外部符号)。
    fn parse_elf_imports(&self, data: &[u8], unknowns: &mut Vec<NtUnknown>) -> Vec<ImportInfo> {
        let sections = self.parse_elf_sections(data, &mut *unknowns);
        let (dynsym_off, dynsym_size) = match Self::elf_find_section(&sections, ".dynsym") {
            Some(x) => x,
            None => {
                unknowns.push(NtUnknown {
                    what: "ELF.dynsym.absent".to_string(),
                    reason: "no .dynsym section (stripped/static?) — imports/exports unresolvable".to_string(),
                });
                return Vec::new();
            }
        };
        let (dynstr_off, _) = Self::elf_find_section(&sections, ".dynstr").unwrap_or((0, 0));
        if dynstr_off == 0 {
            return Vec::new();
        }
        // 符号项大小: ELF64 = 24 (st_name@0, st_info@4, st_shndx@6),
        //              ELF32 = 16 (st_name@0, st_value@4, st_size@8, st_info@12)
        let class = Self::elf_class(data).unwrap_or(2);
        let ent = if class == 2 { 24 } else { 16 };
        if ent == 0 || dynsym_size == 0 {
            return Vec::new();
        }
        let n_syms = (dynsym_size as usize) / ent;
        let mut funcs: Vec<String> = Vec::new();
        for i in 0..n_syms {
            let base = dynsym_off as usize + i * ent;
            let (name_idx, shndx) = if class == 2 {
                match (Self::rd_u32le(data, base), Self::rd_u16le(data, base + 6)) {
                    (Some(n), Some(s)) => (n, s),
                    _ => continue,
                }
            } else {
                match Self::rd_u32le(data, base) {
                    Some(n) => (n, 0), // ELF32: 用 st_shndx 需 +0x0C, 简化: 定义/未定义由 info 判
                    None => continue,  // 越界 ⇒ fail-closed
                }
            };
            if name_idx == 0 {
                continue; // 空符号
            }
            // SHN_UNDEF(0) = 未定义 = 从外部导入
            let is_undef = if class == 2 { shndx == 0 } else { true };
            let name = Self::read_cstr(data, dynstr_off, name_idx);
            if is_undef && !name.is_empty() {
                funcs.push(name);
            }
        }
        if funcs.is_empty() {
            return Vec::new();
        }
        // 库名: 取 DT_NEEDED (动态段) —— 无动态段时归为 "unknown_lib"。
        let lib = self
            .elf_dt_needed(data, &sections)
            .unwrap_or_else(|| "unknown_lib".to_string());
        vec![ImportInfo {
            library_name: lib,
            functions: funcs,
        }]
    }

    /// ELF 调用点: `.rela.plt` (ELF64, 每项 24B) / `.rel.plt` (ELF32, 每项 8B)
    /// 每项 (r_offset=调用槽虚地址, r_info→dynsym 下标) ⇒ 导入符号名。
    /// 只收 r_info.sym != 0 的项 (空槽无意义); 名字解析失败的槽记 unknowns 不记 xref
    /// (rea: 无名调用点是 unknown, 不是"调用了空字符串")。
    fn parse_elf_xrefs(&self, data: &[u8], unknowns: &mut Vec<NtUnknown>) -> Vec<NtXref> {
        let sections = self.parse_elf_sections(data, &mut *unknowns);
        let class = Self::elf_class(data).unwrap_or(2);
        let (rela_off, rela_size) = Self::elf_find_section(&sections, ".rela.plt")
            .or_else(|| Self::elf_find_section(&sections, ".rel.plt"))
            .unwrap_or((0, 0));
        if rela_off == 0 || rela_size == 0 {
            unknowns.push(NtUnknown {
                what: "ELF.rela_plt.absent".to_string(),
                reason: "no .rela.plt/.rel.plt — PLT call sites unresolvable (static? stripped?)".to_string(),
            });
            return Vec::new();
        }
        let (dynsym_off, dynsym_size) = match Self::elf_find_section(&sections, ".dynsym") {
            Some(x) => x,
            None => return Vec::new(), // 缺席已由 imports 记账, 此处不重复
        };
        let (dynstr_off, _) = Self::elf_find_section(&sections, ".dynstr").unwrap_or((0, 0));
        if dynstr_off == 0 {
            return Vec::new();
        }
        // rela 项: r_offset@0(8B) r_info@8(8B) r_addend@16(8B); rel 项无 addend。
        // ELF32: r_offset@0(4B) r_info@4(4B), sym = r_info>>8; ELF64: sym = r_info>>32。
        let (ent, sym_shift) = if class == 2 { (24usize, 32u32) } else { (8usize, 8u32) };
        let n = (rela_size as usize) / ent;
        let mut out = Vec::new();
        let mut bad = 0usize;
        for i in 0..n.min(100_000) {
            let base = rela_off as usize + i * ent;
            let (r_offset, r_info) = if class == 2 {
                match (Self::rd_u64le(data, base), Self::rd_u64le(data, base + 8)) {
                    (Some(o), Some(f)) => (o, f),
                    _ => {
                        bad += 1;
                        continue;
                    }
                }
            } else {
                match (Self::rd_u32le(data, base), Self::rd_u32le(data, base + 4)) {
                    (Some(o), Some(f)) => (u64::from(o), u64::from(f)),
                    _ => {
                        bad += 1;
                        continue;
                    }
                }
            };
            let sym_idx = (r_info >> sym_shift) as usize;
            if sym_idx == 0 {
                continue; // 空槽
            }
            // dynsym 下标 → st_name → dynstr 名 (与 imports 同解析)。
            let sent = if class == 2 { 24usize } else { 16usize };
            let sbase = dynsym_off as usize + sym_idx * sent;
            if sbase + sent > dynsym_off as usize + dynsym_size as usize {
                bad += 1;
                continue;
            }
            let Some(name_idx) = Self::rd_u32le(data, sbase) else {
                bad += 1;
                continue;
            };
            if name_idx == 0 {
                continue;
            }
            let name = Self::read_cstr(data, dynstr_off, name_idx);
            if name.is_empty() {
                bad += 1;
                continue;
            }
            if !out.iter().any(|x: &NtXref| x.from_address == r_offset) {
                out.push(NtXref {
                    from_address: r_offset,
                    to_symbol: name,
                    kind: "plt".to_string(),
                });
            }
        }
        if bad > 0 {
            unknowns.push(NtUnknown {
                what: "ELF.rela_plt.entries".to_string(),
                reason: format!("{bad} entries unreadable/unresolvable (truncated?)"),
            });
        }
        out
    }

    /// 解析 ELF 动态段 DT_NEEDED ⇒ 依赖库名 (字符串表相对 .dynstr)。
    fn elf_dt_needed(&self, data: &[u8], sections: &[SectionInfo]) -> Option<String> {
        let (dyn_off, dyn_size) = Self::elf_find_section(sections, ".dynamic")?;
        let (dynstr_off, _) = Self::elf_find_section(sections, ".dynstr")?;
        let class = Self::elf_class(data)?;
        // ELF64 d_tag@0, d_val@8, 项16B; ELF32 d_tag@0, d_val@4, 项8B
        let (ent, val_off) = if class == 2 {
            (16usize, 8usize)
        } else {
            (8, 4)
        };
        let n = (dyn_size as usize) / ent;
        for i in 0..n {
            let base = dyn_off as usize + i * ent;
            let (tag, val) = if class == 2 {
                (Self::rd_u64le(data, base)?, Self::rd_u64le(data, base + 8)?)
            } else {
                (
                    Self::rd_u32le(data, base).map(u64::from)?,
                    Self::rd_u32le(data, base + 4).map(u64::from)?,
                )
            };
            const DT_NEEDED: u64 = 1;
            if tag == DT_NEEDED {
                return Some(Self::read_cstr(data, dynstr_off, val as u32));
            }
        }
        None
    }

    /// 解析 ELF 动态导出: `.dynsym` 中**已定义**(shndx != SHN_UNDEF) 的全局符号。
    fn parse_elf_exports(&self, data: &[u8], unknowns: &mut Vec<NtUnknown>) -> Vec<ExportInfo> {
        let sections = self.parse_elf_sections(data, &mut *unknowns);
        let (dynsym_off, dynsym_size) = match Self::elf_find_section(&sections, ".dynsym") {
            Some(x) => x,
            None => {
                unknowns.push(NtUnknown {
                    what: "ELF.dynsym.absent".to_string(),
                    reason: "no .dynsym section (stripped/static?) — imports/exports unresolvable".to_string(),
                });
                return Vec::new();
            }
        };
        let (dynstr_off, _) = Self::elf_find_section(&sections, ".dynstr").unwrap_or((0, 0));
        let class = Self::elf_class(data).unwrap_or(2);
        let ent = if class == 2 { 24 } else { 16 };
        if dynstr_off == 0 || dynsym_size == 0 {
            return Vec::new();
        }
        let n_syms = (dynsym_size as usize) / ent;
        let mut funcs = Vec::new();
        for i in 0..n_syms {
            let base = dynsym_off as usize + i * ent;
            let name_idx = match Self::rd_u32le(data, base) {
                Some(n) => n,
                None => continue,
            };
            if name_idx == 0 {
                continue;
            }
            let (value, shndx): (u64, u16) = if class == 2 {
                (
                    Self::rd_u64le(data, base + 8).unwrap_or(0),
                    Self::rd_u16le(data, base + 6).unwrap_or(0),
                )
            } else {
                (
                    Self::rd_u32le(data, base + 4).map(u64::from).unwrap_or(0),
                    1u16,
                )
            };
            // 已定义 (shndx != 0) = 本二进制导出/实现的符号
            let defined = if class == 2 { shndx != 0 } else { value != 0 };
            let name = Self::read_cstr(data, dynstr_off, name_idx);
            if defined && !name.is_empty() {
                funcs.push(ExportFunction {
                    name,
                    address: value,
                    ordinal: 0,
                });
            }
        }
        if funcs.is_empty() {
            return Vec::new();
        }
        vec![ExportInfo {
            library_name: "self".to_string(),
            functions: funcs,
        }]
    }

    // ============================================================================
    // Mach-O Parsing Helpers
    // ============================================================================

    /// Mach-O header: (ncmds, load_commands 起始偏移)。非 thin Mach-O ⇒ None。
    ///
    /// ⚠️ 易错点: 文件里 MH_MAGIC_64 (0xFEEDFACF) 的**字节序**是
    /// [0xCF,0xFA,0xED,0xFE], 故 `from_le_bytes` 读出正是 0xFEEDFACF 本身,
    /// 不是字节翻转值。首版误写 0xCFFAEDFE ⇒ 对所有真实 Mach-O 返回 None。
    fn macho_header(data: &[u8]) -> Option<(usize, usize)> {
        let head: [u8; 4] = data.get(0..4)?.try_into().ok()?;
        let hdr = match u32::from_le_bytes(head) {
            0xFEED_FACF => 32usize,
            0xFEED_FACE => 28usize,
            _ => return None,
        };
        let ncmds = Self::rd_u32le(data, 16)? as usize;
        Some((ncmds, hdr))
    }

    /// 读一个 load command: (cmd, cmdsize)。cmdsize==0 ⇒ None (防死循环)。
    fn macho_cmd(data: &[u8], off: usize) -> Option<(u32, usize)> {
        let cmd = Self::rd_u32le(data, off)?;
        let cmdsize = Self::rd_u32le(data, off + 4)? as usize;
        if cmdsize == 0 {
            return None;
        }
        Some((cmd, cmdsize))
    }

    /// 架构名 (cputype)。越界 ⇒ "unknown"。
    fn macho_arch(data: &[u8]) -> &'static str {
        match Self::rd_u32le(data, 4) {
            Some(0x0100_0007) => "x86_64",
            Some(0x0100_000c) => "arm64",
            Some(0x0000_0007) => "i386",
            _ => "unknown",
        }
    }

    /// 读定长 C 字符串字段 (如 16 字节 sectname/segname)。
    fn macho_fixed_str(data: &[u8], off: usize, len: usize) -> String {
        let raw = match data.get(off..off + len) {
            Some(r) => r,
            None => return String::new(),
        };
        let end = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
        String::from_utf8_lossy(&raw[..end]).into_owned()
    }

    /// section flags → 标签。
    fn macho_section_flags(flags: u64) -> Vec<String> {
        let mut v = Vec::new();
        if flags & 0x8000_0000 != 0 {
            v.push("PURE_INSTRUCTIONS".into());
        }
        if flags & 0x0000_0400 != 0 {
            v.push("SOME_INSTRUCTIONS".into());
        }
        if v.is_empty() {
            v.push("DATA".into());
        }
        v
    }

    /// entry: LC_MAIN (0x80000028) 的 entryoff; 无则 LC_UNIXTHREAD。
    /// 找不到 ⇒ 0 (不返硬编码假值)。
    fn read_macho_entry(&self, data: &[u8]) -> u64 {
        let Some((ncmds, hdr)) = Self::macho_header(data) else {
            return 0;
        };
        const LC_MAIN: u32 = 0x8000_0028;
        const LC_UNIXTHREAD: u32 = 0x5;
        let mut off = hdr;
        for _ in 0..ncmds.min(4096) {
            let Some((cmd, cmdsize)) = Self::macho_cmd(data, off) else {
                break;
            };
            if cmd == LC_MAIN {
                return Self::rd_u64le(data, off + 8).unwrap_or(0);
            }
            if cmd == LC_UNIXTHREAD {
                return Self::rd_u64le(data, off + 16 + 128).unwrap_or(0);
            }
            off += cmdsize;
        }
        0
    }

    /// Mach-O 无内嵌时间戳。
    fn read_macho_timestamp(&self, _data: &[u8]) -> u64 {
        0
    }

    /// 解析 segments (LC_SEGMENT_64=0x19 / LC_SEGMENT=0x1) 下的 sections。
    /// LC_SEGMENT_64 头 72B + 每 section 80B; LC_SEGMENT 头 56B + 68B。
    fn parse_macho_sections(&self, data: &[u8], unknowns: &mut Vec<NtUnknown>) -> Vec<SectionInfo> {
        let Some((ncmds, hdr)) = Self::macho_header(data) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut off = hdr;
        for _ in 0..ncmds.min(4096) {
            let Some((cmd, cmdsize)) = Self::macho_cmd(data, off) else {
                break;
            };
            if cmd == 0x19 || cmd == 0x1 {
                let is64 = cmd == 0x19;
                let seg_name = Self::macho_fixed_str(data, off + 8, 16);
                let nsects =
                    Self::rd_u32le(data, off + if is64 { 64 } else { 48 }).unwrap_or(0) as usize;
                if nsects > 4096 {
                    off += cmdsize;
                    continue; // 畸形防护
                }
                let (sec_size, sec_base) = if is64 {
                    (80usize, off + 72)
                } else {
                    (68usize, off + 56)
                };
                for i in 0..nsects {
                    let sec = sec_base + i * sec_size;
                    let sect_name = Self::macho_fixed_str(data, sec, 16);
                    let (addr, size, file_off, flags) = if is64 {
                        (
                            Self::rd_u64le(data, sec + 32).unwrap_or(0),
                            Self::rd_u64le(data, sec + 40).unwrap_or(0),
                            Self::rd_u32le(data, sec + 48).unwrap_or(0) as u64,
                            Self::rd_u32le(data, sec + 64).unwrap_or(0) as u64,
                        )
                    } else {
                        (
                            Self::rd_u32le(data, sec + 32).map(u64::from).unwrap_or(0),
                            Self::rd_u32le(data, sec + 36).map(u64::from).unwrap_or(0),
                            Self::rd_u32le(data, sec + 40).unwrap_or(0) as u64,
                            Self::rd_u32le(data, sec + 56).unwrap_or(0) as u64,
                        )
                    };
                    out.push(SectionInfo {
                        name: format!("{seg_name},{sect_name}"),
                        virtual_address: addr,
                        virtual_size: size,
                        size_of_raw_data: size,
                        pointer_to_raw_data: file_off,
                        characteristics: Self::macho_section_flags(flags),
                    });
                }
            }
            off += cmdsize;
        }
        out
    }

    /// 导入库: LC_LOAD_DYLIB (0xc) / LC_LOAD_WEAK_DYLIB (0x80000018)。
    /// 函数列表留空 (符号需 export trie) —— 诚实记录「只知库名」。
    fn parse_macho_imports(&self, data: &[u8], unknowns: &mut Vec<NtUnknown>) -> Vec<ImportInfo> {
        let Some((ncmds, hdr)) = Self::macho_header(data) else {
            return Vec::new();
        };
        // ① 库名: LC_LOAD_DYLIB / LC_LOAD_WEAK_DYLIB
        let mut libs: Vec<String> = Vec::new();
        // ② 符号表参数: LC_SYMTAB + LC_DYSYMTAB
        let (mut symoff, mut stroff) = (0u32, 0u32);
        let (mut bindoff, mut bindsize) = (0u32, 0u32);
        let (mut iundefsym, mut nundefsym, mut indirectoff, mut nindirect) =
            (0u32, 0u32, 0u32, 0u32);
        let mut off = hdr;
        for _ in 0..ncmds.min(4096) {
            let Some((cmd, cmdsize)) = Self::macho_cmd(data, off) else {
                break;
            };
            match cmd {
                0xc | 0x8000_0018 => {
                    let name_off = Self::rd_u32le(data, off + 8).unwrap_or(0) as usize;
                    let end = (off + cmdsize).min(data.len());
                    let raw = data.get(off + name_off..end).unwrap_or(&[]);
                    let nul = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
                    let name = String::from_utf8_lossy(&raw[..nul]).into_owned();
                    if !name.is_empty() {
                        libs.push(name);
                    }
                }
                0x2 => { // LC_SYMTAB
                    symoff = Self::rd_u32le(data, off + 8).unwrap_or(0);
                    stroff = Self::rd_u32le(data, off + 16).unwrap_or(0);
                }
                // LC_DYLD_INFO(0x22) / LC_DYLD_INFO_ONLY(0x80000022):
                // bind 流里每个符号都带 dylib ordinal ⇒ 导入可精确归属到库。
                // dyld_info_command: rebase_off@0 base_off@8 bind_off@16 weak_bind_off@24
                //                   lazy_bind_off@32 export_off@40 ...
                0x22 | 0x8000_0022 => {
                    bindoff = Self::rd_u32le(data, off + 16).unwrap_or(0);
                    bindsize = Self::rd_u32le(data, off + 20).unwrap_or(0);
                }
                0xb => { // LC_DYSYMTAB
                    iundefsym = Self::rd_u32le(data, off + 8 + 4 * 4).unwrap_or(0);
                    nundefsym = Self::rd_u32le(data, off + 8 + 4 * 5).unwrap_or(0);
                    indirectoff = Self::rd_u32le(data, off + 8 + 4 * 12).unwrap_or(0);
                    nindirect = Self::rd_u32le(data, off + 8 + 4 * 13).unwrap_or(0);
                }
                _ => {}
            }
            off += cmdsize;
        }
        // ③ 导入函数名: indirect symbol table 每项 u32 索引 nlist;
        //    落在 [iundefsym, iundefsym+nundefsym) 区间的即未定义(导入)符号。
        //    跳过项记 unknowns 台账 (聚合计数, 不逐条 —— 台账须有界)。
        let mut funcs: Vec<String> = Vec::new();
        let (mut skip_flag, mut skip_range, mut skip_bad) = (0usize, 0usize, 0usize);
        if stroff == 0 || nindirect == 0 {
            unknowns.push(NtUnknown {
                what: "LC_DYSYMTAB.indirect.absent".to_string(),
                reason: "no indirect symbol table — imports unresolvable from this path".to_string(),
            });
        }
        if stroff != 0 && nindirect > 0 && nindirect <= 500_000 {
            let undef_end = iundefsym.saturating_add(nundefsym);
            for i in 0..nindirect as usize {
                let Some(sym_idx) = Self::rd_u32le(data, indirectoff as usize + i * 4) else {
                    skip_bad += 1;
                    break;
                };
                // INDIRECT_SYMBOL_LOCAL / ABS 标志位须剔除
                const INDIRECT_SYMBOL_LOCAL: u32 = 0x8000_0000;
                const INDIRECT_SYMBOL_ABS: u32 = 0x4000_0000;
                if sym_idx & (INDIRECT_SYMBOL_LOCAL | INDIRECT_SYMBOL_ABS) != 0 {
                    skip_flag += 1;
                    continue;
                }
                if sym_idx < iundefsym || sym_idx >= undef_end {
                    skip_range += 1;
                    continue; // 非未定义符号(本二进制自己实现)
                }
                let n = symoff as usize + sym_idx as usize * 16; // nlist_64
                let Some(strx) = Self::rd_u32le(data, n) else {
                    skip_bad += 1;
                    continue;
                };
                // n_type: N_EXT(0x01) 且 STAB 位为 0 ⇒ 真正的导入符号
                let Some(ntype) = data.get(n + 4).copied() else {
                    skip_bad += 1;
                    continue;
                };
                if ntype & 0xe0 != 0 || ntype & 0x01 == 0 {
                    skip_bad += 1;
                    continue;
                }
                let Some(raw) = data.get(stroff as usize + strx as usize..) else {
                    skip_bad += 1;
                    continue;
                };
                let nul = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
                let name = String::from_utf8_lossy(&raw[..nul]).into_owned();
                // 前导 '_' 是 Mach-O 的 C 符号修饰, 去掉更可读
                let name = name.strip_prefix('_').unwrap_or(&name).to_string();
                if !name.is_empty() && !funcs.contains(&name) {
                    funcs.push(name);
                }
            }
        }
        if skip_flag > 0 {
            unknowns.push(NtUnknown {
                what: "indirect.symbols".to_string(),
                reason: format!("{skip_flag} entries skipped: INDIRECT_SYMBOL_LOCAL/ABS (self-defined, not imports)"),
            });
        }
        if skip_range > 0 {
            unknowns.push(NtUnknown {
                what: "indirect.symbols".to_string(),
                reason: format!("{skip_range} entries outside undef range (defined in this binary)"),
            });
        }
        if skip_bad > 0 {
            unknowns.push(NtUnknown {
                what: "indirect.symbols".to_string(),
                reason: format!("{skip_bad} entries unreadable (truncated nlist/strtab?)"),
            });
        }
        if libs.is_empty() && funcs.is_empty() {
            return Vec::new();
        }
        if libs.is_empty() {
            libs.push("unknown_lib".to_string());
        }
        // 优先用 bind 流按 dylib ordinal 精确归属 (dyld_info bind opcodes:
        // SET_DYLIB_ORDINAL_IMM/ULEB + SET_SYMBOL_TRAILING_FLAGS_IMM 交替出现,
        // DO_BIND 时把当前符号绑到当前 ordinal ⇒ ordinal 即 LC_LOAD_DYLIB 序号+1)。
        // ⛔ UNION 语义 (2026-10-13 修正): bind 流可能是部分的 (新版二进制 bind 仅
        // 数项、其余走 chained fixups —— /bin/ls 实测 bind 120B 仅 6 项 vs indirect
        // 175 槽)。bind 归属了的进逐库组; indirect 有但 bind 没有的进聚合组, 不得丢弃。
        // (首版"bind 成功即全量返回"把 91 个 indirect 导入丢到只剩 6 个 —— 欠报。)
        let mut out: Vec<ImportInfo> = Vec::new();
        let mut attributed: Vec<String> = Vec::new();
        if let Some(per_lib) = Self::macho_bind_per_lib(data, bindoff, bindsize, &libs) {
            for g in per_lib.into_iter().filter(|i| !i.functions.is_empty()) {
                attributed.extend(g.functions.iter().cloned());
                out.push(g);
            }
        }
        let remainder: Vec<String> = funcs
            .into_iter()
            .filter(|f| !attributed.contains(f))
            .collect();
        if !remainder.is_empty() {
            // 有 bind 但覆盖不全 (部分 bind + chained fixups 并存) ⇒ 聚合组收尾。
            if !attributed.is_empty() {
                unknowns.push(NtUnknown {
                    what: "LC_DYLD_INFO.bind.partial".to_string(),
                    reason: format!(
                        "bind attributed {} fns, {} indirect imports unattributed (chained fixups?) — aggregate group appended",
                        attributed.len(),
                        remainder.len()
                    ),
                });
            } else {
                // 无 bind 流时无法区分归属, 只挂一个聚合库 (⛔ 不再把同一份 funcs
                // clone 给每个库 —— 那会让 /bin/ls 报 "3 库 × 全部 91 函数" 的伪归属)。
                unknowns.push(NtUnknown {
                    what: "LC_DYLD_INFO.bind.absent".to_string(),
                    reason: "no usable bind stream (chained-fixups binary?) — per-library attribution unavailable, aggregate only".to_string(),
                });
            }
            out.push(ImportInfo { library_name: libs.join(" "), functions: remainder });
        }
        if out.is_empty() {
            if libs.is_empty() {
                return Vec::new();
            }
            // 有库无符号 (如无 symtab 的单薄二进制): 保留库存在信息, 函数为空。
            // (test_macho_dylib_imports_parsed 钉住此行为: 库名本身是真实信息。)
            return vec![ImportInfo { library_name: libs.join(" "), functions: Vec::new() }];
        }
        out
    }

    /// Mach-O 调用点: stub/pointer section 槽位 → indirect 表 → 符号名。
    /// S_SYMBOL_STUBS(0x8): 槽 j 地址 = sect.addr + j*reserved2(stub 大小),
    ///   indirect 下标 = reserved1 + j ⇒ kind "stub"。
    /// S_NON_LAZY/LAZY/LAZY_DYLIB_SYMBOL_POINTERS(0x6/0x7/0x10): 槽 8B,
    ///   地址 = sect.addr + j*8 ⇒ kind "got"。
    /// 仅 64 位 (与 imports 的 nlist_64 步长一致); 32 位段记 unknown 不硬解。
    fn parse_macho_xrefs(&self, data: &[u8], unknowns: &mut Vec<NtUnknown>) -> Vec<NtXref> {
        let Some((ncmds, hdr)) = Self::macho_header(data) else {
            return Vec::new();
        };
        let (mut symoff, mut stroff) = (0u32, 0u32);
        let (mut indirectoff, mut nindirect) = (0u32, 0u32);
        // (addr, size, sect_type, reserved1, reserved2)
        let mut slots: Vec<(u64, u64, u32, u32, u32)> = Vec::new();
        let mut off = hdr;
        for _ in 0..ncmds.min(4096) {
            let Some((cmd, cmdsize)) = Self::macho_cmd(data, off) else {
                break;
            };
            match cmd {
                0x2 => {
                    symoff = Self::rd_u32le(data, off + 8).unwrap_or(0);
                    stroff = Self::rd_u32le(data, off + 16).unwrap_or(0);
                }
                0xb => {
                    indirectoff = Self::rd_u32le(data, off + 8 + 4 * 12).unwrap_or(0);
                    nindirect = Self::rd_u32le(data, off + 8 + 4 * 13).unwrap_or(0);
                }
                0x19 => {
                    // LC_SEGMENT_64: 头 72B, nsects@+64, sections 起于 +72, 每节 80B。
                    let Some(nsects) = Self::rd_u32le(data, off + 64) else {
                        off += cmdsize;
                        continue;
                    };
                    for s in 0..nsects.min(256) as usize {
                        let base = off + 72 + s * 80;
                        let (Some(addr), Some(size), Some(flags)) = (
                            Self::rd_u64le(data, base + 32),
                            Self::rd_u64le(data, base + 40),
                            Self::rd_u32le(data, base + 64),
                        ) else {
                            continue;
                        };
                        let stype = flags & 0xff;
                        if !matches!(stype, 0x6 | 0x7 | 0x8 | 0x10) {
                            continue;
                        }
                        let (Some(r1), Some(r2)) = (
                            Self::rd_u32le(data, base + 68),
                            Self::rd_u32le(data, base + 72),
                        ) else {
                            continue;
                        };
                        slots.push((addr, size, stype, r1, r2));
                    }
                }
                0x1 => {
                    unknowns.push(NtUnknown {
                        what: "MachO.segment32".to_string(),
                        reason: "32-bit segment: stub/pointer mapping needs nlist_32, unsupported".to_string(),
                    });
                }
                _ => {}
            }
            off += cmdsize;
        }
        if symoff == 0 || stroff == 0 || indirectoff == 0 || nindirect == 0 {
            unknowns.push(NtUnknown {
                what: "MachO.indirect.absent".to_string(),
                reason: "no symtab/indirect table — stub call sites unresolvable".to_string(),
            });
            return Vec::new();
        }
        if slots.is_empty() {
            unknowns.push(NtUnknown {
                what: "MachO.stub_sections.absent".to_string(),
                reason: "no stub/pointer sections found — no static call sites".to_string(),
            });
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut bad = 0usize;
        for (addr, size, stype, r1, r2) in slots {
            let (slot_size, kind) = if stype == 0x8 {
                if r2 == 0 || r2 > 64 {
                    bad += 1;
                    continue;
                }
                (r2 as u64, "stub")
            } else {
                (8u64, "got")
            };
            let count = (size / slot_size).min(100_000);
            for j in 0..count {
                let idx_addr = indirectoff as usize + (r1 as usize + j as usize) * 4;
                if idx_addr + 4 > indirectoff as usize + nindirect as usize * 4 {
                    bad += 1;
                    break;
                }
                let Some(sym_idx) = Self::rd_u32le(data, idx_addr) else {
                    bad += 1;
                    continue;
                };
                let Some(name) = Self::macho_indirect_name(data, symoff, stroff, sym_idx) else {
                    continue; // LOCAL/ABS/自实现/坏项 ⇒ 非导入调用, 静默跳过 (imports 侧已台账)
                };
                let slot_addr = addr + j * slot_size;
                if !out.iter().any(|x: &NtXref| x.from_address == slot_addr) {
                    out.push(NtXref {
                        from_address: slot_addr,
                        to_symbol: name,
                        kind: kind.to_string(),
                    });
                }
            }
        }
        if bad > 0 {
            unknowns.push(NtUnknown {
                what: "MachO.stub.slots".to_string(),
                reason: format!("{bad} slots unreadable/out of range (truncated?)"),
            });
        }
        out
    }

    /// indirect 下标 → 去修饰导入名 (与 imports 同判定: 去 LOCAL/ABS, 限 undef 语义由调用方保证)。
    /// None = 非导入符号或坏项 (调用方按"非导入"静默跳过)。
    fn macho_indirect_name(data: &[u8], symoff: u32, stroff: u32, sym_idx: u32) -> Option<String> {
        const INDIRECT_SYMBOL_LOCAL: u32 = 0x8000_0000;
        const INDIRECT_SYMBOL_ABS: u32 = 0x4000_0000;
        if sym_idx & (INDIRECT_SYMBOL_LOCAL | INDIRECT_SYMBOL_ABS) != 0 {
            return None;
        }
        let n = symoff as usize + sym_idx as usize * 16; // nlist_64
        let strx = Self::rd_u32le(data, n)?;
        let ntype = data.get(n + 4).copied()?;
        if ntype & 0xe0 != 0 || ntype & 0x01 == 0 {
            return None;
        }
        let raw = data.get(stroff as usize + strx as usize..)?;
        let nul = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
        let name = String::from_utf8_lossy(&raw[..nul]).into_owned();
        let name = name.strip_prefix('_').unwrap_or(&name).to_string();
        if name.is_empty() {
            return None;
        }
        Some(name)
    }
    /// 解析 LC_DYLD_INFO 的 bind 流, 把导入符号按 dylib ordinal 分组。
    /// `libs` 须是 LC_LOAD_DYLIB 出现顺序 (ordinal n ⇒ libs[n-1])。
    /// 返回 None 表示该二进制无可用 bind 流 (调用方回退聚合)。
    fn macho_bind_per_lib(
        data: &[u8],
        bindoff: u32,
        bindsize: u32,
        libs: &[String],
    ) -> Option<Vec<ImportInfo>> {
        if bindoff == 0 || bindsize == 0 || bindsize > 8_000_000 || libs.is_empty() {
            return None;
        }
        let start = bindoff as usize;
        let end = start.checked_add(bindsize as usize)?;
        if end > data.len() {
            return None;
        }
        let mut p = start;
        let mut ordinal: usize = 0; // 0 = 未指定 (⇒ 特殊/主可执行, 不归属具体 dylib)
        let mut sym: Option<String> = None;
        let mut per_lib: Vec<ImportInfo> =
            libs.iter().map(|l| ImportInfo { library_name: l.clone(), functions: Vec::new() }).collect();
        let mut seen_any = false;
        // uleb128 解码
        let mut read_uleb = |p: &mut usize| -> Option<u64> {
            let mut val: u64 = 0;
            let mut shift = 0u32;
            for _ in 0..10 {
                let b = *data.get(*p)?;
                *p += 1;
                val |= ((b & 0x7f) as u64) << shift;
                if b & 0x80 == 0 {
                    return Some(val);
                }
                shift += 7;
            }
            None
        };
        while p < end {
            let byte = data[p];
            p += 1;
            let imm = byte & 0x0f;
            // ⚠️ opcode 值逐条核对 dyld bind_opcodes.h:
            //   0x00 DONE / 0x10 ORDINAL_IMM / 0x20 ORDINAL_ULEB / 0x30 SPECIAL_IMM
            //   0x40 SET_SYMBOL_TRAILING_FLAGS_IMM / 0x50 SET_TYPE_IMM
            //   0x60 SET_ADDEND_SLEB / 0x70 SET_SEGMENT_AND_OFFSET_ULEB
            //   0x80 ADD_ADDR_ULEB / 0x90 DO_BIND / 0xA0 DO_BIND_ADD_ADDR_ULEB
            //   0xB0 DO_BIND_ADD_ADDR_IMM_SCALED / 0xC0 DO_BIND_ULEB_TIMES_SKIPPING_ULEB
            //   0xD0 THREADED / 0xE0 SUB_THREADED_BIND
            match byte & 0xf0 {
                0x00 => return if seen_any { Some(per_lib) } else { None }, // DONE
                0x10 => ordinal = imm as usize,
                0x20 => ordinal = read_uleb(&mut p)? as usize,
                0x30 => ordinal = 0, // SPECIAL_IMM (主可执行/flat/weak) ⇒ 不归属具体 dylib
                0x40 => {
                    let Some(s) = Self::start_off_cstr(data, p, end) else { return None };
                    let sstart = p;
                    p += s + 1; // 含 NUL
                    sym = Some(String::from_utf8_lossy(&data[sstart..sstart + s]).into_owned());
                    seen_any = true;
                }
                0x50 => {}                       // SET_TYPE_IMM (无操作数)
                0x60 => { read_uleb(&mut p)?; }   // SET_ADDEND_SLEB (跳过)
                0x70 => { read_uleb(&mut p)?; read_uleb(&mut p)?; } // SEGMENT + OFFSET
                0x80 => { read_uleb(&mut p)?; }   // ADD_ADDR_ULEB
                0x90 => {
                    if let Some(name) = sym.as_ref() {
                        if ordinal >= 1 && ordinal <= per_lib.len() {
                            let slot = &mut per_lib[ordinal - 1].functions;
                            let clean = name.strip_prefix('_').unwrap_or(name).to_string();
                            if !clean.is_empty() && !slot.contains(&clean) {
                                slot.push(clean);
                            }
                        }
                    }
                }
                0xa0 => { read_uleb(&mut p)?; }   // DO_BIND_ADD_ADDR_ULEB
                0xb0 => {}                       // DO_BIND_ADD_ADDR_IMM_SCALED (imm 在低 4 位)
                0xc0 => { read_uleb(&mut p)?; read_uleb(&mut p)?; } // TIMES + SKIPPING
                0xd0 => {}                       // THREADED
                0xe0 => {}                       // SUB_THREADED_BIND
                _ => return None,
            }
        }
        if seen_any {
            Some(per_lib)
        } else {
            None
        }
    }

    /// 从 `p` 起读 C 字符串到 `end` 为止, 返回长度 (不含 NUL)。越界返回 None。
    fn start_off_cstr(data: &[u8], p: usize, end: usize) -> Option<usize> {
        let tail = data.get(p..end)?;
        tail.iter().position(|b| *b == 0)
    }

    /// 导出符号: LC_SYMTAB (0x2) 的 nlist_64 (16B)。
    /// 非 STAB (n_type&0xe0==0) 且 N_EXT (n_type&0x01) 且 n_value!=0。
    fn parse_macho_exports(&self, data: &[u8], unknowns: &mut Vec<NtUnknown>) -> Vec<ExportInfo> {
        let Some((ncmds, hdr)) = Self::macho_header(data) else {
            return Vec::new();
        };
        let (mut symoff, mut nsyms, mut stroff) = (0u32, 0u32, 0u32);
        let mut off = hdr;
        for _ in 0..ncmds.min(4096) {
            let Some((cmd, cmdsize)) = Self::macho_cmd(data, off) else {
                break;
            };
            if cmd == 0x2 {
                symoff = Self::rd_u32le(data, off + 8).unwrap_or(0);
                nsyms = Self::rd_u32le(data, off + 12).unwrap_or(0);
                stroff = Self::rd_u32le(data, off + 16).unwrap_or(0);
            }
            off += cmdsize;
        }
        if nsyms == 0 || stroff == 0 || nsyms > 200_000 {
            unknowns.push(NtUnknown {
                what: "LC_SYMTAB.absent".to_string(),
                reason: "no usable symtab (stripped?) — exports unresolvable from this path".to_string(),
            });
            return Vec::new();
        }
        let mut funcs = Vec::new();
        for i in 0..nsyms as usize {
            let n = symoff as usize + i * 16;
            let (Some(strx), Some(ntype), Some(value)) =
                (Self::rd_u32le(data, n), data.get(n + 4).copied(), Self::rd_u64le(data, n + 8))
            else {
                continue;
            };
            if ntype & 0xe0 != 0 || ntype & 0x01 == 0 || value == 0 {
                continue;
            }
            let Some(raw) = data.get(stroff as usize + strx as usize..) else {
                continue;
            };
            let nul = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
            let name = String::from_utf8_lossy(&raw[..nul]).into_owned();
            if !name.is_empty() {
                funcs.push(ExportFunction { name, address: value, ordinal: 0 });
            }
        }
        if funcs.is_empty() {
            return Vec::new();
        }
        vec![ExportInfo { library_name: "self".to_string(), functions: funcs }]
    }
}

impl Default for BinaryAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Error Types
// ============================================================================

/// Binary analysis error
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BinaryError {
    ReadError(String),
    InvalidFormat(String),
    ParseError(String),
    UnsupportedFormat(String),
}

impl std::fmt::Display for BinaryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReadError(msg) => write!(f, "Read error: {}", msg),
            Self::InvalidFormat(msg) => write!(f, "Invalid format: {}", msg),
            Self::ParseError(msg) => write!(f, "Parse error: {}", msg),
            Self::UnsupportedFormat(msg) => write!(f, "Unsupported format: {}", msg),
        }
    }
}

impl std::error::Error for BinaryError {}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_pe() {
        let analyzer = BinaryAnalyzer::new();
        let pe_data = [0x4d, 0x5a, 0x90, 0x00];
        assert_eq!(analyzer.detect_format(&pe_data), BinaryFormat::Pe);
    }

    #[test]
    fn test_detect_elf() {
        let analyzer = BinaryAnalyzer::new();
        let elf_data = [0x7f, 0x45, 0x4c, 0x46, 0x02];
        assert_eq!(analyzer.detect_format(&elf_data), BinaryFormat::Elf);
    }

    #[test]
    fn test_detect_unknown() {
        let analyzer = BinaryAnalyzer::new();
        let unknown_data = [0x00, 0x00, 0x00, 0x00];
        assert_eq!(analyzer.detect_format(&unknown_data), BinaryFormat::Unknown);
    }

    #[test]
    fn test_new_analyzer() {
        let analyzer = BinaryAnalyzer::new();
        assert_eq!(analyzer.cache.lock().unwrap().len(), 0);
    }

    #[test]
    fn test_parse_nonexistent_file() {
        let mut analyzer = BinaryAnalyzer::new();
        let result = analyzer.parse("/nonexistent/path/binary.exe");
        assert!(result.is_err());
    }

    fn fixture_analysis() -> BinaryAnalysis {
        BinaryAnalysis {
            header: BinaryHeader {
                format: BinaryFormat::Pe,
                architecture: "x64".to_string(),
                entry_point: 0x1000,
                timestamp: 0,
                machine_type: "AMD64".to_string(),
                subsystem: "console".to_string(),
                size_of_image: 0x2000,
                characteristics: Vec::new(),
            },
            sections: vec![
                SectionInfo {
                    name: ".upx".to_string(),
                    virtual_address: 0x1000,
                    virtual_size: 0x100,
                    size_of_raw_data: 0x100,
                    pointer_to_raw_data: 0x200,
                    characteristics: Vec::new(),
                },
                SectionInfo {
                    name: ".text".to_string(),
                    virtual_address: 0x2000,
                    virtual_size: 0x200,
                    size_of_raw_data: 0x200,
                    pointer_to_raw_data: 0x400,
                    characteristics: Vec::new(),
                },
            ],
            imports: vec![ImportInfo {
                library_name: "kernel32.dll".to_string(),
                functions: vec![
                    "VirtualAllocEx".to_string(),
                    "GetAddrInfoW".to_string(),
                    "rust_eh_personality".to_string(),
                ],
            }],
            exports: Vec::new(),
            metadata: {
                let mut m = HashMap::new();
                m.insert(
                    "contact".to_string(),
                    "see https://example.com/a and admin@example.org ip 10.0.0.1".to_string(),
                );
                m
            },
            evidence_id: "fixture".to_string(),
            limitations: Vec::new(),
            unknowns: Vec::new(),
            xrefs: Vec::new(),
        }
    }

    #[test]
    fn test_mitre_maps_alloc_and_c2() {
        let a = fixture_analysis();
        let hits = a.mitre_hits();
        assert!(hits.iter().any(|h| h.technique_id == "T1055"));
        assert!(hits.iter().any(|h| h.technique_id == "T1071"));
    }

    #[test]
    fn test_mitre_empty_without_suspicious_imports() {
        let mut a = fixture_analysis();
        a.imports = vec![ImportInfo {
            library_name: "kernel32.dll".to_string(),
            functions: vec!["GetTickCount".to_string()],
        }];
        assert!(a.mitre_hits().is_empty());
    }

    #[test]
    fn test_ioc_extracts_url_ip_email() {
        let a = fixture_analysis();
        let iocs = a.extract_iocs();
        assert!(iocs.urls.iter().any(|u| u.contains("example.com")));
        assert!(iocs.ips.contains(&"10.0.0.1".to_string()));
        assert!(iocs.emails.contains(&"admin@example.org".to_string()));
    }

    #[test]
    fn test_packer_detects_upx_section() {
        let a = fixture_analysis();
        let sigs = a.packer_signals();
        assert!(sigs.iter().any(|s| s.name == "UPX"));
    }

    #[test]
    fn test_language_hints_rust_symbol() {
        let a = fixture_analysis();
        let hints = a.language_hints();
        assert!(hints.iter().any(|h| h.language == "rust"));
    }

    #[test]
    fn test_confirm_threats_requires_named_verifier() {
        // AB-R3：空白 verifier 一律退回未确认（fail-closed）；具名才放行。
        assert_eq!(confirm_threats(""), NtConfirmState::Unconfirmed);
        assert_eq!(confirm_threats("   "), NtConfirmState::Unconfirmed);
        assert_eq!(
            confirm_threats("analyst-li"),
            NtConfirmState::ConfirmedBy("analyst-li".to_string())
        );
        assert_eq!(
            confirm_threats("  analyst-li  "),
            NtConfirmState::ConfirmedBy("analyst-li".to_string())
        );
        assert_eq!(NtConfirmState::Unconfirmed.as_str(), "unconfirmed");
        assert_eq!(
            NtConfirmState::ConfirmedBy("x".to_string()).as_str(),
            "confirmed"
        );
    }

    // ── ELF 真实解析回归 (2026-10-12 实现, 此前全是 vec![] 桩) ──────────

    /// 构造一个含 .dynsym/.dynstr/.dynamic(DT_NEEDED) 的最小 ELF64 LE 夹具。
    ///
    /// 夹具自洽性已验证: 解析结果必须是 `libc.so.6` + `malloc`。
    fn synth_dynamic_elf64() -> Vec<u8> {
        let shstr = b"\x00.text\x00.dynsym\x00.dynstr\x00.dynamic\x00.shstrtab\x00";
        let noff = |n: &str| -> u32 {
            (shstr
                .windows(n.len() + 2)
                .position(|w| {
                    w[0] == 0 && &w[1..w.len() - 1] == n.as_bytes() && w[w.len() - 1] == 0
                })
                .expect("name in shstrtab")
                + 1) as u32
        };
        let dynstr = b"\x00malloc\x00__libc_start_main\x00libc.so.6\x00";
        let off_of = |needle: &[u8]| -> u32 {
            (dynstr
                .windows(needle.len() + 1)
                .position(|w| w[0] == 0 && &w[1..] == needle)
                .expect("name in dynstr")
                + 1) as u32
        };
        let n_malloc = off_of(b"malloc");
        let n_libc = off_of(b"libc.so.6");

        let (ehsize, textlen) = (64u64, 16usize);
        let dynstr_off = ehsize + textlen as u64;
        // ELF64 symbol: st_name u32, st_info u8, st_other u8, st_shndx u16, st_value u64, st_size u64
        let sym = |nm: u32, shndx: u16| -> [u8; 24] {
            let mut b = [0u8; 24];
            b[0..4].copy_from_slice(&nm.to_le_bytes());
            b[4] = (1 << 4) | 0; // STB_GLOBAL | STT_NOTYPE
            b[6..8].copy_from_slice(&shndx.to_le_bytes());
            b
        };
        let mut dynsym = Vec::new();
        dynsym.extend_from_slice(&sym(0, 0));
        dynsym.extend_from_slice(&sym(n_malloc, 0)); // SHN_UNDEF ⇒ 导入
        let dynsym_off = dynstr_off + dynstr.len() as u64;
        // dynamic: DT_NEEDED(1) → n_libc ; DT_NULL(0)
        let mut dynamic = Vec::new();
        dynamic.extend_from_slice(&1u64.to_le_bytes());
        dynamic.extend_from_slice(&(n_libc as u64).to_le_bytes());
        dynamic.extend_from_slice(&0u64.to_le_bytes());
        dynamic.extend_from_slice(&0u64.to_le_bytes());
        let dynamic_off = dynsym_off + dynsym.len() as u64;
        let shstr_off = dynamic_off + dynamic.len() as u64;
        let shoff = 0x400usize;

        let mut body = vec![0u8; shoff + 0x400];
        body[0..4].copy_from_slice(b"\x7fELF");
        body[4] = 2; // ELFCLASS64
        body[5] = 1; // ELFDATA2LSB
        body[0x18..0x20].copy_from_slice(&0x500000u64.to_le_bytes()); // e_entry
        body[0x28..0x30].copy_from_slice(&(shoff as u64).to_le_bytes()); // e_shoff
        body[0x3A..0x3C].copy_from_slice(&64u16.to_le_bytes()); // e_shentsize
        body[0x3C..0x3E].copy_from_slice(&6u16.to_le_bytes()); // e_shnum
        body[0x3E..0x40].copy_from_slice(&5u16.to_le_bytes()); // e_shstrndx
        body[ehsize as usize..ehsize as usize + textlen].fill(0x90);
        let put = |body: &mut Vec<u8>, off: u64, src: &[u8]| {
            let o = off as usize;
            body[o..o + src.len()].copy_from_slice(src);
        };
        put(&mut body, dynstr_off, dynstr);
        put(&mut body, dynsym_off, &dynsym);
        put(&mut body, dynamic_off, &dynamic);
        put(&mut body, shstr_off, shstr);

        let secs: [(&str, u32, u64, u64, u64); 6] = [
            ("", 0, 0, 0, 0),
            (".text", 1, ehsize, textlen as u64, 6),
            (".dynsym", 11, dynsym_off, dynsym.len() as u64, 2),
            (".dynstr", 3, dynstr_off, dynstr.len() as u64, 2),
            (".dynamic", 6, dynamic_off, dynamic.len() as u64, 3),
            (".shstrtab", 0, shstr_off, shstr.len() as u64, 0),
        ];
        for (i, (nm, typ, off, size, flags)) in secs.iter().enumerate() {
            let b = shoff + i * 64;
            let nidx = if nm.is_empty() { 0 } else { noff(nm) };
            let hdr: [u8; 64] = {
                let mut h = [0u8; 64];
                h[0..4].copy_from_slice(&nidx.to_le_bytes());
                h[4..8].copy_from_slice(&typ.to_le_bytes());
                h[0x18..0x20].copy_from_slice(&off.to_le_bytes());
                h[0x20..0x28].copy_from_slice(&size.to_le_bytes());
                h[0x38..0x40].copy_from_slice(&flags.to_le_bytes());
                h
            };
            body[b..b + 64].copy_from_slice(&hdr);
        }
        body
    }

    /// 含 `.rela.plt` (2 项 → malloc / __libc_start_main) 的 ELF64 夹具。
    /// PLT 槽虚地址 0x401000 / 0x401018, R_X86_64_JUMP_SLOT(7)。
    fn synth_elf64_with_plt() -> Vec<u8> {
        let shstr = b"\x00.text\x00.dynsym\x00.dynstr\x00.dynamic\x00.shstrtab\x00.rela.plt\x00";
        let noff = |n: &str| -> u32 {
            (shstr
                .windows(n.len() + 2)
                .position(|w| {
                    w[0] == 0 && &w[1..w.len() - 1] == n.as_bytes() && w[w.len() - 1] == 0
                })
                .expect("name in shstrtab")
                + 1) as u32
        };
        let dynstr = b"\x00malloc\x00__libc_start_main\x00libc.so.6\x00";
        let off_of = |needle: &[u8]| -> u32 {
            (dynstr
                .windows(needle.len() + 1)
                .position(|w| w[0] == 0 && &w[1..] == needle)
                .expect("name in dynstr")
                + 1) as u32
        };
        let n_malloc = off_of(b"malloc");
        let n_start = off_of(b"__libc_start_main");
        let n_libc = off_of(b"libc.so.6");

        let (ehsize, textlen) = (64u64, 16usize);
        let dynstr_off = ehsize + textlen as u64;
        let sym = |nm: u32, shndx: u16| -> [u8; 24] {
            let mut b = [0u8; 24];
            b[0..4].copy_from_slice(&nm.to_le_bytes());
            b[4] = (1 << 4) | 0; // STB_GLOBAL | STT_NOTYPE
            b[6..8].copy_from_slice(&shndx.to_le_bytes());
            b
        };
        let mut dynsym = Vec::new();
        dynsym.extend_from_slice(&sym(0, 0));
        dynsym.extend_from_slice(&sym(n_malloc, 0)); // idx 1, SHN_UNDEF
        dynsym.extend_from_slice(&sym(n_start, 0)); // idx 2, SHN_UNDEF
        let dynsym_off = dynstr_off + dynstr.len() as u64;
        // rela.plt: (r_offset, r_info = sym<<32 | R_X86_64_JUMP_SLOT(7), r_addend)
        let rela = |off: u64, sym: u64| -> [u8; 24] {
            let mut b = [0u8; 24];
            b[0..8].copy_from_slice(&off.to_le_bytes());
            b[8..16].copy_from_slice(&((sym << 32) | 7u64).to_le_bytes());
            b
        };
        let mut relaplt = Vec::new();
        relaplt.extend_from_slice(&rela(0x401000, 1));
        relaplt.extend_from_slice(&rela(0x401018, 2));
        let relaplt_off = dynsym_off + dynsym.len() as u64;
        let mut dynamic = Vec::new();
        dynamic.extend_from_slice(&1u64.to_le_bytes());
        dynamic.extend_from_slice(&(n_libc as u64).to_le_bytes());
        dynamic.extend_from_slice(&0u64.to_le_bytes());
        dynamic.extend_from_slice(&0u64.to_le_bytes());
        let dynamic_off = relaplt_off + relaplt.len() as u64;
        let shstr_off = dynamic_off + dynamic.len() as u64;
        let shoff = 0x400usize;

        let mut body = vec![0u8; shoff + 0x400];
        body[0..4].copy_from_slice(b"\x7fELF");
        body[4] = 2;
        body[5] = 1;
        body[0x18..0x20].copy_from_slice(&0x500000u64.to_le_bytes());
        body[0x28..0x30].copy_from_slice(&(shoff as u64).to_le_bytes());
        body[0x3A..0x3C].copy_from_slice(&64u16.to_le_bytes());
        body[0x3C..0x3E].copy_from_slice(&7u16.to_le_bytes()); // e_shnum
        body[0x3E..0x40].copy_from_slice(&6u16.to_le_bytes()); // e_shstrndx (.shstrtab=index 6)
        body[ehsize as usize..ehsize as usize + textlen].fill(0x90);
        let put = |body: &mut Vec<u8>, off: u64, src: &[u8]| {
            let o = off as usize;
            body[o..o + src.len()].copy_from_slice(src);
        };
        put(&mut body, dynstr_off, dynstr);
        put(&mut body, dynsym_off, &dynsym);
        put(&mut body, relaplt_off, &relaplt);
        put(&mut body, dynamic_off, &dynamic);
        put(&mut body, shstr_off, shstr);

        let secs: [(&str, u32, u64, u64, u64); 7] = [
            ("", 0, 0, 0, 0),
            (".text", 1, ehsize, textlen as u64, 6),
            (".dynsym", 11, dynsym_off, dynsym.len() as u64, 2),
            (".dynstr", 3, dynstr_off, dynstr.len() as u64, 2),
            (".rela.plt", 4, relaplt_off, relaplt.len() as u64, 2),
            (".dynamic", 6, dynamic_off, dynamic.len() as u64, 3),
            (".shstrtab", 0, shstr_off, shstr.len() as u64, 0),
        ];
        for (i, (nm, typ, off, size, flags)) in secs.iter().enumerate() {
            let b = shoff + i * 64;
            let nidx = if nm.is_empty() { 0 } else { noff(nm) };
            let hdr: [u8; 64] = {
                let mut h = [0u8; 64];
                h[0..4].copy_from_slice(&nidx.to_le_bytes());
                h[4..8].copy_from_slice(&typ.to_le_bytes());
                h[0x18..0x20].copy_from_slice(&off.to_le_bytes());
                h[0x20..0x28].copy_from_slice(&size.to_le_bytes());
                h[0x38..0x40].copy_from_slice(&flags.to_le_bytes());
                h
            };
            body[b..b + 64].copy_from_slice(&hdr);
        }
        body
    }

    #[test]
    fn test_elf_sections_are_really_parsed() {
        // ⛔ 回归证据: parse_elf_sections 此前是 `{ vec![] }` 桩。
        let a = BinaryAnalyzer::new();
        let secs = a.parse_elf_sections(&synth_dynamic_elf64(), &mut Vec::new());
        assert!(
            !secs.is_empty(),
            "ELF64 section table 必须能解出 (此前恒空)"
        );
        let names: Vec<&str> = secs.iter().map(|s| s.name.as_str()).collect();
        for want in [".text", ".dynsym", ".dynstr", ".dynamic", ".shstrtab"] {
            assert!(names.contains(&want), "缺少节 {want}, 实得 {names:?}");
        }
    }

    #[test]
    fn test_elf_entry_reads_real_bytes_not_hardcoded() {
        // entry 必须来自 e_entry 字段, 而非硬编码 0x400000。
        let a = BinaryAnalyzer::new();
        let data = synth_dynamic_elf64();
        assert_eq!(a.read_elf_entry(&data), 0x500000, "entry 须读真实 e_entry");
        assert_ne!(a.read_elf_entry(&data), 0x400000, "不得是旧硬编码值");
    }

    #[test]
    fn test_elf_imports_read_dynsym_and_dtneeded() {
        // 导入 = .dynsym 里 SHN_UNDEF 的符号 + .dynamic 的 DT_NEEDED 库名
        let a = BinaryAnalyzer::new();
        let imports = a.parse_elf_imports(&synth_dynamic_elf64(), &mut Vec::new());
        assert_eq!(imports.len(), 1, "应聚合出 1 个库");
        assert_eq!(imports[0].library_name, "libc.so.6");
        assert!(
            imports[0].functions.contains(&"malloc".to_string()),
            "应解出 malloc, 实得 {:?}",
            imports[0].functions
        );
    }

    #[test]
    fn test_elf_parser_is_fail_closed_on_garbage() {
        // 畸形/越界输入必须返回空, 绝不 panic (fail-closed)
        let a = BinaryAnalyzer::new();
        for bad in [
            vec![],
            vec![0x7f, 0x45, 0x4c, 0x46],       // 只有魔数
            vec![0x7f, 0x45, 0x4c, 0x46, 2, 1], // 头被截断
            vec![0x00u8; 512],                  // 非 ELF
        ] {
            assert!(a.parse_elf_sections(&bad, &mut Vec::new()).is_empty(), "畸形输入须返回空");
            assert!(a.parse_elf_imports(&bad, &mut Vec::new()).is_empty(), "畸形输入须返回空");
            assert!(a.parse_elf_exports(&bad, &mut Vec::new()).is_empty(), "畸形输入须返回空");
        }
    }

    #[test]
    fn test_elf_section_flags_decoded() {
        let a = BinaryAnalyzer::new();
        assert_eq!(BinaryAnalyzer::elf_section_flags(0x2), vec!["ALLOC"]);
        assert_eq!(
            BinaryAnalyzer::elf_section_flags(0x6),
            vec!["ALLOC", "EXECINSTR"]
        );
        assert_eq!(BinaryAnalyzer::elf_section_flags(0x1), vec!["WRITE"]);
        assert_eq!(BinaryAnalyzer::elf_section_flags(0x0), vec!["NONE"]);
    }

    /// 合成最小 64 位 Mach-O (thin): header(32) + LC_SEGMENT_64(72+80=152)
    /// + LC_LOAD_DYLIB(24+name+NUL)。字段宽度逐一核对 Mach-O 规范。
    fn synth_macho64() -> Vec<u8> {
        fn le32(v: u32) -> [u8; 4] { v.to_le_bytes() }
        fn le64(v: u64) -> [u8; 8] { v.to_le_bytes() }
        let mut d: Vec<u8> = Vec::new();
        d.extend_from_slice(&le32(0xFEED_FACF));
        d.extend_from_slice(&le32(0x0100_000C));
        d.extend_from_slice(&le32(3));
        d.extend_from_slice(&le32(1));
        d.extend_from_slice(&le32(2)); // ncmds
        d.extend_from_slice(&le32(0));
        d.extend_from_slice(&le32(0x0020_0085));
        d.extend_from_slice(&le32(0));
        debug_assert_eq!(d.len(), 32);
        d.extend_from_slice(&le32(0x19));
        d.extend_from_slice(&le32(72 + 80));
        d.extend_from_slice(b"__TEXT");
        d.extend_from_slice(&[0u8; 10]);
        d.extend_from_slice(&le64(0x1_0000));
        d.extend_from_slice(&le64(0x1000));
        d.extend_from_slice(&le64(0));
        d.extend_from_slice(&le64(0x1000));
        d.extend_from_slice(&le32(7));
        d.extend_from_slice(&le32(5));
        d.extend_from_slice(&le32(1)); // nsects
        d.extend_from_slice(&le32(0));
        debug_assert_eq!(d.len(), 32 + 72);
        d.extend_from_slice(b"__text");
        d.extend_from_slice(&[0u8; 10]);
        d.extend_from_slice(b"__TEXT");
        d.extend_from_slice(&[0u8; 10]);
        d.extend_from_slice(&le64(0x1_0000));
        d.extend_from_slice(&le64(0x400));
        d.extend_from_slice(&le32(0x4000));
        d.extend_from_slice(&le32(4));
        d.extend_from_slice(&le32(0));
        d.extend_from_slice(&le32(0));
        d.extend_from_slice(&le32(0x8000_0000));
        d.extend_from_slice(&le32(0));
        d.extend_from_slice(&le32(0));
        d.extend_from_slice(&le32(0));
        debug_assert_eq!(d.len(), 32 + 152);
        let name = "/usr/lib/libc.dylib";
        d.extend_from_slice(&le32(0xC));
        d.extend_from_slice(&le32((24 + name.len() + 1) as u32));
        d.extend_from_slice(&le32(24));
        d.extend_from_slice(&le32(0));
        d.extend_from_slice(&le32(0x10000));
        d.extend_from_slice(&le32(0x10000));
        d.extend_from_slice(name.as_bytes());
        d.push(0);
        d
    }

    #[test]
    fn test_macho_header_recognized() {
        // ⛔ 回归: 首版把 MH_MAGIC_64 误写成字节翻转值 0xCFFAEDFE,
        // 导致 macho_header 对真实 Mach-O 返回 None (sections 恒 0)。
        let (ncmds, hdr) =
            BinaryAnalyzer::macho_header(&synth_macho64()).expect("64 位 Mach-O 必须被识别");
        assert_eq!(ncmds, 2);
        assert_eq!(hdr, 32);
    }

    #[test]
    fn test_macho_sections_really_parsed() {
        // ⛔ 回归: parse_macho_sections 此前是 vec![] 桩。
        let secs = BinaryAnalyzer::new().parse_macho_sections(&synth_macho64(), &mut Vec::new());
        assert_eq!(secs.len(), 1, "应解出 1 个 section");
        assert_eq!(secs[0].name, "__TEXT,__text");
        assert_eq!(secs[0].virtual_address, 0x1_0000);
        assert_eq!(secs[0].virtual_size, 0x400);
        assert!(secs[0].characteristics.contains(&"PURE_INSTRUCTIONS".to_string()));
    }

    #[test]
    fn test_macho_dylib_imports_parsed() {
        let imports = BinaryAnalyzer::new().parse_macho_imports(&synth_macho64(), &mut Vec::new());
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].library_name, "/usr/lib/libc.dylib");
    }

    #[test]
    fn test_macho_entry_not_hardcoded() {
        // ⛔ 回归: read_macho_entry 此前恒返硬编码 0x100000000。
        assert_eq!(BinaryAnalyzer::new().read_macho_entry(&synth_macho64()), 0);
    }

    #[test]
    fn test_macho_arch_from_cputype() {
        let mut d = synth_macho64();
        assert_eq!(BinaryAnalyzer::macho_arch(&d), "arm64");
        d[4..8].copy_from_slice(&0x0100_0007u32.to_le_bytes());
        assert_eq!(BinaryAnalyzer::macho_arch(&d), "x86_64");
    }

    #[test]
    fn test_fat_macho_detected_and_sliced() {
        // ⛔ 回归: fat/universal (0xCAFEBABE) 此前不被识别 ⇒ macOS 系统
        // 二进制 (/bin/ls) 全落 Unknown。
        let a = BinaryAnalyzer::new();
        assert_eq!(a.detect_format(&[0xca,0xfe,0xba,0xbe,0,0,0,2]), BinaryFormat::MachO);
        assert_eq!(a.detect_format(&[0xca,0xfe,0xba,0xbf,0,0,0,2]), BinaryFormat::MachO);
        let thin = synth_macho64();
        let mut fat: Vec<u8> = Vec::new();
        fat.extend_from_slice(&0xCAFEBABEu32.to_be_bytes());
        fat.extend_from_slice(&1u32.to_be_bytes());
        fat.extend_from_slice(&0x0100_000Cu32.to_be_bytes());
        fat.extend_from_slice(&3u32.to_be_bytes());
        fat.extend_from_slice(&28u32.to_be_bytes()); // offset = 8+20, 已 8 对齐
        fat.extend_from_slice(&(thin.len() as u32).to_be_bytes());
        fat.extend_from_slice(&3u32.to_be_bytes());
        assert_eq!(fat.len(), 28, "fat 头应恰好 28 字节");
        fat.extend_from_slice(&thin);
        let slice = BinaryAnalyzer::macho_fat_slice(&fat).expect("fat 应切出 slice");
        assert_eq!(slice.len(), thin.len());
        assert!(BinaryAnalyzer::macho_header(slice).is_some());
    }

    #[test]
    fn test_macho_parser_fail_closed_on_garbage() {
        let a = BinaryAnalyzer::new();
        for bad in [
            vec![],
            vec![0xcf, 0xfa],
            vec![0xcf, 0xfa, 0xed, 0xfe],
            vec![0x00u8; 256],
        ] {
            assert!(a.parse_macho_sections(&bad, &mut Vec::new()).is_empty(), "畸形须返空");
            assert!(a.parse_macho_imports(&bad, &mut Vec::new()).is_empty(), "畸形须返空");
            assert!(a.parse_macho_exports(&bad, &mut Vec::new()).is_empty(), "畸形须返空");
            assert_eq!(a.read_macho_entry(&bad), 0, "畸形不得返硬编码 entry");
        }
    }


    /// 合成最小合法 PE32 (i386): DOS 头(e_lfanew=0x40) + PE 签名 +
    /// COFF(20B) + Optional(224B) + 1 个节 .text。字段宽度逐一核对 PE 规范。
    fn synth_pe32() -> Vec<u8> {
        fn u16(v: u16) -> [u8; 2] { v.to_le_bytes() }
        fn u32(v: u32) -> [u8; 4] { v.to_le_bytes() }
        let mut d: Vec<u8> = Vec::new();
        // DOS header (0x40) + e_lfanew
        d.extend_from_slice(&[0u8; 0x40]);
        d[0..2].copy_from_slice(b"MZ");
        d[0x3C..0x40].copy_from_slice(&u32(0x40));
        // PE signature
        d.extend_from_slice(b"PE\0\0");
        debug_assert_eq!(d.len(), 0x40 + 4);
        // COFF header (20B)
        d.extend_from_slice(&u16(0x014C)); // Machine = i386
        d.extend_from_slice(&u16(1)); // NumberOfSections
        d.extend_from_slice(&u32(0x5F000000)); // TimeDateStamp (真实值, 供测试)
        d.extend_from_slice(&u32(0)); // PointerToSymbolTable
        d.extend_from_slice(&u32(0)); // NumberOfSymbols
        d.extend_from_slice(&u16(224)); // SizeOfOptionalHeader
        d.extend_from_slice(&u16(0x2102)); // Characteristics
        debug_assert_eq!(d.len(), 0x40 + 4 + 20);
        // Optional header PE32 (224B)
        d.extend_from_slice(&u16(0x010B)); // Magic = PE32
        d.extend_from_slice(&[8, 0]); // LinkerVersion
        d.extend_from_slice(&u32(0x1000)); // SizeOfCode
        d.extend_from_slice(&u32(0)); // SizeOfInitializedData
        d.extend_from_slice(&u32(0)); // SizeOfUninitializedData
        d.extend_from_slice(&u32(0x1000)); // AddressOfEntryPoint
        d.extend_from_slice(&u32(0x1000)); // BaseOfCode
        d.extend_from_slice(&u32(0x2000)); // BaseOfData
        d.extend_from_slice(&u32(0x400000)); // ImageBase
        d.extend_from_slice(&u32(0x1000)); // SectionAlignment
        d.extend_from_slice(&u32(0x200)); // FileAlignment
        d.extend_from_slice(&u16(6)); // MajorOSVersion
        d.extend_from_slice(&u16(0)); // MinorOSVersion
        d.extend_from_slice(&u16(0)); // MajorImageVersion
        d.extend_from_slice(&u16(0)); // MinorImageVersion
        d.extend_from_slice(&u16(6)); // MajorSubsystemVersion
        d.extend_from_slice(&u16(0)); // MinorSubsystemVersion
        d.extend_from_slice(&u32(0)); // Win32VersionValue
        d.extend_from_slice(&u32(0x2000)); // SizeOfImage
        d.extend_from_slice(&u32(0x200)); // SizeOfHeaders
        d.extend_from_slice(&u32(0)); // CheckSum
        d.extend_from_slice(&u16(3)); // Subsystem = CUI
        d.extend_from_slice(&u16(0)); // DllCharacteristics
        d.extend_from_slice(&u32(0x100000)); // SizeOfStackReserve
        d.extend_from_slice(&u32(0x1000)); // SizeOfStackCommit
        d.extend_from_slice(&u32(0x100000)); // SizeOfHeapReserve
        d.extend_from_slice(&u32(0x1000)); // SizeOfHeapCommit
        d.extend_from_slice(&u32(0)); // LoaderFlags
        d.extend_from_slice(&u32(16)); // NumberOfRvaAndSizes (PE 规范是 u32, 非 u16)
        d.extend_from_slice(&[0u8; 16 * 8]); // DataDirectory
        debug_assert_eq!(d.len(), 0x40 + 4 + 20 + 224, "optional header 须 224 字节");
        // Section table (40B)
        d.extend_from_slice(b".text\0\0\0");
        d.extend_from_slice(&u32(0x1000)); // VirtualSize
        d.extend_from_slice(&u32(0x1000)); // VirtualAddress
        d.extend_from_slice(&u32(0x200)); // SizeOfRawData
        d.extend_from_slice(&u32(0x200)); // PointerToRawData
        d.extend_from_slice(&u32(0)); // PointerToRelocations
        d.extend_from_slice(&u32(0)); // PointerToLinenumbers
        d.extend_from_slice(&u16(0)); // NumberOfRelocations
        d.extend_from_slice(&u16(0)); // NumberOfLinenumbers
        d.extend_from_slice(&u32(0x6000_0020)); // CODE|EXECUTE|READ
        debug_assert_eq!(d.len(), 0x40 + 4 + 20 + 224 + 40);
        // 补到 SizeOfHeaders
        d.resize(0x200, 0);
        d.extend_from_slice(&[0x90u8; 0x200]);
        d
    }

    /// 含 Import Table (KERNEL32.dll: ExitProcess/GetStdHandle) 的 PE32 夹具。
    /// ILT @0x2028, IAT @0x2034, 预期 xrefs: (0x2034→ExitProcess), (0x2038→GetStdHandle)。
    fn synth_pe32_with_imports() -> Vec<u8> {
        fn u16(v: u16) -> [u8; 2] { v.to_le_bytes() }
        fn u32(v: u32) -> [u8; 4] { v.to_le_bytes() }
        let mut d: Vec<u8> = Vec::new();
        d.extend_from_slice(&[0u8; 0x40]);
        d[0..2].copy_from_slice(b"MZ");
        d[0x3C..0x40].copy_from_slice(&u32(0x40));
        d.extend_from_slice(b"PE\0\0");
        d.extend_from_slice(&u16(0x014C));
        d.extend_from_slice(&u16(2)); // NumberOfSections
        d.extend_from_slice(&u32(0x5F000000));
        d.extend_from_slice(&u32(0));
        d.extend_from_slice(&u32(0));
        d.extend_from_slice(&u16(224));
        d.extend_from_slice(&u16(0x2102));
        // Optional header: 与 synth_pe32 同, 唯 DataDirectory[1]=(0x2000,40)。
        d.extend_from_slice(&u16(0x010B));
        d.extend_from_slice(&[8, 0]);
        d.extend_from_slice(&u32(0x1000));
        d.extend_from_slice(&u32(0));
        d.extend_from_slice(&u32(0));
        d.extend_from_slice(&u32(0x1000));
        d.extend_from_slice(&u32(0x1000));
        d.extend_from_slice(&u32(0x2000));
        d.extend_from_slice(&u32(0x400000));
        d.extend_from_slice(&u32(0x1000));
        d.extend_from_slice(&u32(0x200));
        d.extend_from_slice(&u16(6));
        d.extend_from_slice(&u16(0));
        d.extend_from_slice(&u16(0));
        d.extend_from_slice(&u16(0));
        d.extend_from_slice(&u16(6));
        d.extend_from_slice(&u16(0));
        d.extend_from_slice(&u32(0));
        d.extend_from_slice(&u32(0x3000)); // SizeOfImage
        d.extend_from_slice(&u32(0x200)); // SizeOfHeaders
        d.extend_from_slice(&u32(0));
        d.extend_from_slice(&u16(3));
        d.extend_from_slice(&u16(0));
        d.extend_from_slice(&u32(0x100000));
        d.extend_from_slice(&u32(0x1000));
        d.extend_from_slice(&u32(0x100000));
        d.extend_from_slice(&u32(0x1000));
        d.extend_from_slice(&u32(0));
        d.extend_from_slice(&u32(16));
        d.extend_from_slice(&[0u8; 8]); // DataDirectory[0] (export, 空)
        d.extend_from_slice(&u32(0x2000)); // DataDirectory[1].VirtualAddress
        d.extend_from_slice(&u32(40)); // DataDirectory[1].Size (2 描述符)
        d.extend_from_slice(&[0u8; 14 * 8]); // 其余
        debug_assert_eq!(d.len(), 0x40 + 4 + 20 + 224);
        // Section 0: .text
        d.extend_from_slice(b".text\0\0\0");
        d.extend_from_slice(&u32(0x1000));
        d.extend_from_slice(&u32(0x1000));
        d.extend_from_slice(&u32(0x200));
        d.extend_from_slice(&u32(0x200));
        d.extend_from_slice(&u32(0));
        d.extend_from_slice(&u32(0));
        d.extend_from_slice(&u16(0));
        d.extend_from_slice(&u16(0));
        d.extend_from_slice(&u32(0x6000_0020));
        // Section 1: .idata (VA 0x2000, raw 0x400)
        d.extend_from_slice(b".idata\0\0");
        d.extend_from_slice(&u32(0x200)); // VirtualSize
        d.extend_from_slice(&u32(0x2000)); // VirtualAddress
        d.extend_from_slice(&u32(0x200)); // SizeOfRawData
        d.extend_from_slice(&u32(0x400)); // PointerToRawData
        d.extend_from_slice(&u32(0));
        d.extend_from_slice(&u32(0));
        d.extend_from_slice(&u16(0));
        d.extend_from_slice(&u16(0));
        d.extend_from_slice(&u32(0x4000_0040)); // INITDATA|READ
        d.resize(0x200, 0);
        d.extend_from_slice(&[0x90u8; 0x200]); // .text 内容
        // .idata 内容 (RVA 基 0x2000 = 文件 0x400)
        let mut idata = vec![0u8; 0x200];
        let w32 = |buf: &mut Vec<u8>, off: usize, v: u32| {
            buf[off..off + 4].copy_from_slice(&v.to_le_bytes())
        };
        // 描述符[0]: ILT=0x2028, Name=0x2060, IAT=0x2034; 描述符[1]: 全零终止
        w32(&mut idata, 0x00, 0x2028);
        w32(&mut idata, 0x0C, 0x2060);
        w32(&mut idata, 0x10, 0x2034);
        // ILT @0x2028 (相对 0x28): [0x2040, 0x2050, 0]
        w32(&mut idata, 0x28, 0x2040);
        w32(&mut idata, 0x2C, 0x2050);
        // IAT @0x2034 (相对 0x34): 内容无关 (只取地址), 置零
        // DLL 名 @0x2060 (相对 0x60)
        idata[0x60..0x60 + 13].copy_from_slice(b"KERNEL32.dll\0");
        // Hint/Name1 @0x2040 (相对 0x40): hint + "ExitProcess"
        idata[0x42..0x42 + 12].copy_from_slice(b"ExitProcess\0");
        // Hint/Name2 @0x2050 (相对 0x50): hint + "GetStdHandle"
        idata[0x52..0x52 + 13].copy_from_slice(b"GetStdHandle\0");
        d.extend_from_slice(&idata);
        d
    }

    #[test]
    fn test_pe_header_recognized() {
        // ⛔ 回归: parse_pe_* 此前全是 vec![] 桩, read_pe_entry 恒返 0x400000。
        let (lfanew, is64) = BinaryAnalyzer::pe_header(&synth_pe32()).expect("PE32 须被识别");
        assert_eq!(lfanew, 0x40);
        assert!(!is64, "PE32 magic 0x10B ⇒ is64=false");
    }

    #[test]
    fn test_pe_sections_really_parsed() {
        let secs = BinaryAnalyzer::new().parse_pe_sections(&synth_pe32(), &mut Vec::new());
        assert_eq!(secs.len(), 1, "应解出 1 个 section");
        assert_eq!(secs[0].name, ".text");
        assert_eq!(secs[0].virtual_address, 0x1000);
        assert_eq!(secs[0].virtual_size, 0x1000);
        assert_eq!(secs[0].size_of_raw_data, 0x200);
        assert_eq!(secs[0].pointer_to_raw_data, 0x200);
        assert!(secs[0].characteristics.contains(&"CODE".to_string()));
        assert!(secs[0].characteristics.contains(&"EXECUTE".to_string()));
    }

    #[test]
    fn test_pe_entry_reads_real_bytes() {
        // ⛔ 回归: read_pe_entry 此前恒返硬编码 0x400000。
        // entry = ImageBase(0x400000) + AddressOfEntryPoint(0x1000) = 0x401000。
        // ⚠️ ImageBase 在 PE32 是 u32 @+28; 用 u64 读会把紧邻的
        // SectionAlignment 一并读入 ⇒ 0x100000401000 (首版实测)。
        assert_eq!(BinaryAnalyzer::new().read_pe_entry(&synth_pe32()), 0x401000);
    }

    #[test]
    fn test_pe_timestamp_and_image_size() {
        let a = BinaryAnalyzer::new();
        let d = synth_pe32();
        assert_eq!(a.read_pe_timestamp(&d), 0x5F00_0000, "TimeDateStamp 须读真实字节");
        assert_eq!(a.read_pe_image_size(&d), 0x2000);
    }

    #[test]
    fn test_pe_detects_both_magics() {
        let a = BinaryAnalyzer::new();
        assert_eq!(a.detect_format(&synth_pe32()), BinaryFormat::Pe);
        // PE32+ magic 0x20B 应识别为 is64
        let mut d = synth_pe32();
        d[0x40 + 4 + 20] = 0x0B;
        d[0x40 + 4 + 20 + 1] = 0x02;
        let (_, is64) = BinaryAnalyzer::pe_header(&d).expect("PE32+ 须被识别");
        assert!(is64, "magic 0x20B ⇒ is64=true");
    }

    #[test]
    fn test_pe_parser_fail_closed_on_garbage() {
        let a = BinaryAnalyzer::new();
        for bad in [
            vec![],
            vec![b'M', b'Z'],
            vec![b'M', b'Z', 0, 0, 0, 0, 0, 0], // MZ 但无 PE 签名
            {
                // MZ + e_lfanew 指向越界
                let mut v = vec![0u8; 64];
                v[0..2].copy_from_slice(b"MZ");
                v[0x3C..0x40].copy_from_slice(&9999u32.to_le_bytes());
                v
            },
            vec![0u8; 256], // 非 PE
        ] {
            assert!(a.parse_pe_sections(&bad, &mut Vec::new()).is_empty(), "畸形须返空");
            assert!(a.parse_pe_imports(&bad, &mut Vec::new(), &mut Vec::new()).is_empty(), "畸形须返空");
            assert!(a.parse_pe_exports(&bad, &mut Vec::new()).is_empty(), "畸形须返空");
            assert_eq!(a.read_pe_entry(&bad), 0, "畸形不得返硬编码 entry");
        }
    }


    /// 合成含 indirect symbol table 的 Mach-O: 解出真实导入函数名。
    ///
    /// 结构: header(ncmds=3) + LC_SYMTAB + LC_DYSYMTAB + LC_LOAD_DYLIB。
    /// 符号表含 1 个已定义 + 2 个未定义(N_EXT); indirect table 指向二者。
    fn synth_macho_with_imports() -> Vec<u8> {
        fn le32(v: u32) -> [u8; 4] { v.to_le_bytes() }
        fn le64(v: u64) -> [u8; 8] { v.to_le_bytes() }
        // 字符串表: \0 exported \0 _malloc \0 _free \0 libsys\0
        let strtab: Vec<u8> = b"\0exported\0_malloc\0_free\0libsys.dylib\0".to_vec();
        // nlist_64 ×3: [0]=local(无EXT), [1..3]=N_EXT
        let nlist = |strx: u32, ntype: u8, value: u64| -> Vec<u8> {
            let mut v: Vec<u8> = Vec::new();
            v.extend_from_slice(&le32(strx));
            v.push(ntype);
            v.push(1); // n_sect
            v.extend_from_slice(&0u16.to_le_bytes()); // n_desc
            v.extend_from_slice(&le64(value));
            v
        };
        let symtab: Vec<u8> = {
            let mut v = Vec::new();
            v.extend_from_slice(&nlist(0, 0x00, 0x1000));      // local, 已定义
            v.extend_from_slice(&nlist(10, 0x01, 0));           // _malloc, N_EXT 未定义
            v.extend_from_slice(&nlist(18, 0x01, 0));           // _free,   N_EXT 未定义
            v
        };
        // indirect table: 3 项 u32 → 符号索引 [1, 2, 0]
        let indirect: Vec<u8> = [1u32, 2u32, 0u32]
            .iter()
            .flat_map(|v| le32(*v))
            .collect();

        // 布局: header(32) | LC_SYMTAB(24) | LC_DYSYMTAB(80) | LC_LOAD_DYLIB(24+11)
        let mut body: Vec<u8> = Vec::new();
        // LC_SYMTAB (cmd 0x2): cmd,cmdsize,symoff,nsyms,stroff,strsize
        let dylib_name = "libsys.dylib";
        let symtab_off = (32 + 24 + 80 + (24 + dylib_name.len() + 1)) as u32;
        let strtab_off = symtab_off + symtab.len() as u32;
        let indirect_off = strtab_off + strtab.len() as u32;
        body.extend_from_slice(&le32(0x2));
        body.extend_from_slice(&le32(24));
        body.extend_from_slice(&le32(symtab_off));
        body.extend_from_slice(&le32(3)); // nsyms
        body.extend_from_slice(&le32(strtab_off));
        body.extend_from_slice(&le32(strtab.len() as u32));
        // LC_DYSYMTAB (cmd 0xb): cmd(4)+cmdsize(4) + 18×u32 = 80B
        body.extend_from_slice(&le32(0xb));
        body.extend_from_slice(&le32(80));
        body.extend_from_slice(&le32(0)); // ilocalsym
        body.extend_from_slice(&le32(1)); // nlocalsym
        body.extend_from_slice(&le32(0)); // iextdefsym
        body.extend_from_slice(&le32(0)); // nextdefsym
        body.extend_from_slice(&le32(1)); // iundefsym
        body.extend_from_slice(&le32(2)); // nundefsym
        body.extend_from_slice(&0u32.to_le_bytes()); // tocoff
        body.extend_from_slice(&0u32.to_le_bytes()); // ntoc
        body.extend_from_slice(&0u32.to_le_bytes()); // modtaboff
        body.extend_from_slice(&0u32.to_le_bytes()); // nmodtab
        body.extend_from_slice(&0u32.to_le_bytes()); // extrefsymoff
        body.extend_from_slice(&0u32.to_le_bytes()); // nextrefsyms
        body.extend_from_slice(&le32(indirect_off)); // indirectsymoff
        body.extend_from_slice(&le32(3)); // nindirectsyms
        body.extend_from_slice(&0u32.to_le_bytes()); // extreloff
        body.extend_from_slice(&0u32.to_le_bytes()); // nextrel
        body.extend_from_slice(&0u32.to_le_bytes()); // locreloff
        body.extend_from_slice(&0u32.to_le_bytes()); // nlocrel
        // LC_LOAD_DYLIB: name offset 24
        let dylib_total = 24 + dylib_name.len() + 1;
        body.extend_from_slice(&le32(0xC));
        body.extend_from_slice(&le32(dylib_total as u32));
        body.extend_from_slice(&le32(24));
        body.extend_from_slice(&0u32.to_le_bytes()); // timestamp
        body.extend_from_slice(&0u32.to_le_bytes()); // current_version
        body.extend_from_slice(&0u32.to_le_bytes()); // compat_version
        body.extend_from_slice(dylib_name.as_bytes());
        body.push(0);
        debug_assert_eq!(body.len(), 24 + 80 + dylib_total,
            "LC_SYMTAB(24)+DYSYMTAB(80)+DYLIB({dylib_total}); name.len()={}", dylib_name.len());

        let mut d: Vec<u8> = Vec::new();
        d.extend_from_slice(&le32(0xFEED_FACF));
        d.extend_from_slice(&le32(0x0100_000C));
        d.extend_from_slice(&le32(3));
        d.extend_from_slice(&le32(1));
        d.extend_from_slice(&le32(3)); // ncmds
        d.extend_from_slice(&le32(body.len() as u32)); // sizeofcmds
        d.extend_from_slice(&le32(0x0020_0085));
        d.extend_from_slice(&le32(0));
        debug_assert_eq!(d.len(), 32);
        d.extend_from_slice(&body);
        // 补齐到 symtab_off, 再放 symtab / strtab / indirect
        d.resize(symtab_off as usize, 0);
        d.extend_from_slice(&symtab);
        d.extend_from_slice(&strtab);
        d.extend_from_slice(&indirect);
        d
    }

    #[test]
    fn test_macho_imports_resolve_symbol_names() {
        // ⛔ 回归: parse_macho_imports 此前 functions 恒空 (只知库名)。
        let imps = BinaryAnalyzer::new().parse_macho_imports(&synth_macho_with_imports(), &mut Vec::new());
        assert_eq!(imps.len(), 1);
        assert_eq!(imps[0].library_name, "libsys.dylib");
        let fns = &imps[0].functions;
        assert!(fns.contains(&"malloc".to_string()),
            "应解出 malloc (前导 _ 已剥离), 实得 {fns:?}");
        assert!(fns.contains(&"free".to_string()),
            "应解出 free, 实得 {fns:?}");
        // 已定义符号 (index 0) 不应被当作导入
        assert!(!fns.contains(&"exported".to_string()),
            "已定义符号不应出现在导入列表: {fns:?}");
    }

    #[test]
    fn test_macho_imports_still_work_without_symtab() {
        // 无 LC_SYMTAB 时仍应解出库名 (只知库名, 不伪造符号)。
        let d = synth_macho64(); // 只有 LC_SEGMENT_64 + LC_LOAD_DYLIB
        let imps = BinaryAnalyzer::new().parse_macho_imports(&d, &mut Vec::new());
        assert_eq!(imps.len(), 1);
        assert_eq!(imps[0].library_name, "/usr/lib/libc.dylib");
        assert!(imps[0].functions.is_empty(), "无符号表时不得伪造函数名");
    }

    /// 含 `__la_symbol_ptr` (1 槽 → indirect[0] → `_puts`) 的 Mach-O 夹具。
    /// 槽虚地址 0x100002000, S_LAZY_SYMBOL_POINTERS(0x7), reserved1=0。
    /// 预期 xref: from=0x100002000, to="puts", kind="got"。
    fn synth_macho_with_stubs() -> Vec<u8> {
        fn le32(v: u32) -> [u8; 4] { v.to_le_bytes() }
        fn le64(v: u64) -> [u8; 8] { v.to_le_bytes() }
        let strtab: Vec<u8> = b"\0_puts\0libsys.dylib\0".to_vec();
        let nlist = |strx: u32, ntype: u8, value: u64| -> Vec<u8> {
            let mut v: Vec<u8> = Vec::new();
            v.extend_from_slice(&le32(strx));
            v.push(ntype);
            v.push(1);
            v.extend_from_slice(&0u16.to_le_bytes());
            v.extend_from_slice(&le64(value));
            v
        };
        let mut symtab: Vec<u8> = Vec::new();
        symtab.extend_from_slice(&nlist(0, 0x00, 0x1000)); // null
        symtab.extend_from_slice(&nlist(1, 0x01, 0)); // _puts, N_EXT 未定义
        let indirect: Vec<u8> = le32(1).to_vec(); // 1 项 → 符号 1

        // LC_SEGMENT_64 (0x19): 72 + 2×80 = 232B, nsects=2
        let mut seg: Vec<u8> = Vec::new();
        seg.extend_from_slice(&le32(0x19));
        seg.extend_from_slice(&le32(232));
        seg.extend_from_slice(b"__TEXT");
        seg.extend_from_slice(&[0u8; 10]);
        seg.extend_from_slice(&le64(0x100001000)); // vmaddr
        seg.extend_from_slice(&le64(0x2000)); // vmsize
        seg.extend_from_slice(&le64(0)); // fileoff
        seg.extend_from_slice(&le64(0x2000)); // filesize
        seg.extend_from_slice(&le32(7)); // maxprot
        seg.extend_from_slice(&le32(5)); // initprot
        seg.extend_from_slice(&le32(2)); // nsects
        seg.extend_from_slice(&le32(0)); // flags
        // section 0: __text (regular)
        let mut s0 = vec![0u8; 80];
        s0[0..6].copy_from_slice(b"__text");
        s0[16..22].copy_from_slice(b"__TEXT");
        s0[32..40].copy_from_slice(&le64(0x100001000));
        s0[40..48].copy_from_slice(&le64(0x100));
        s0[64..68].copy_from_slice(&le32(0x8000_0400)); // PURE+SOME, type 0
        seg.extend_from_slice(&s0);
        // section 1: __la_symbol_ptr (S_LAZY_SYMBOL_POINTERS=0x7)
        let mut s1 = vec![0u8; 80];
        s1[0..15].copy_from_slice(b"__la_symbol_ptr");
        s1[16..22].copy_from_slice(b"__DATA");
        s1[32..40].copy_from_slice(&le64(0x1000_02000));
        s1[40..48].copy_from_slice(&le64(8));
        s1[64..68].copy_from_slice(&le32(0x7));
        s1[68..72].copy_from_slice(&le32(0)); // reserved1 = indirect 起点
        s1[72..76].copy_from_slice(&le32(1)); // reserved2 = 槽数
        seg.extend_from_slice(&s1);
        debug_assert_eq!(seg.len(), 232);

        let dylib_name = "libsys.dylib";
        let dylib_total = 24 + dylib_name.len() + 1;
        let symtab_off = (32 + 232 + 24 + 80 + dylib_total) as u32;
        let strtab_off = symtab_off + symtab.len() as u32;
        let indirect_off = strtab_off + strtab.len() as u32;

        let mut body: Vec<u8> = Vec::new();
        body.extend_from_slice(&seg);
        body.extend_from_slice(&le32(0x2)); // LC_SYMTAB
        body.extend_from_slice(&le32(24));
        body.extend_from_slice(&le32(symtab_off));
        body.extend_from_slice(&le32(2)); // nsyms
        body.extend_from_slice(&le32(strtab_off));
        body.extend_from_slice(&le32(strtab.len() as u32));
        body.extend_from_slice(&le32(0xb)); // LC_DYSYMTAB
        body.extend_from_slice(&le32(80));
        for _ in 0..4 { body.extend_from_slice(&le32(0)); } // ilocal/iextdef
        body.extend_from_slice(&le32(1)); // iundefsym
        body.extend_from_slice(&le32(1)); // nundefsym
        for _ in 0..6 { body.extend_from_slice(&le32(0)); } // toc/modtab/extref
        body.extend_from_slice(&le32(indirect_off));
        body.extend_from_slice(&le32(1)); // nindirect
        body.extend_from_slice(&le32(0)); // extreloff
        body.extend_from_slice(&le32(0)); // nextrel
        body.extend_from_slice(&le32(0)); // locreloff
        body.extend_from_slice(&le32(0)); // nlocrel
        debug_assert_eq!(body.len(), 232 + 24 + 80, "seg+symtab+dysymtab");
        body.extend_from_slice(&le32(0xC)); // LC_LOAD_DYLIB
        body.extend_from_slice(&le32(dylib_total as u32));
        body.extend_from_slice(&le32(24));
        body.extend_from_slice(&le32(0));
        body.extend_from_slice(&le32(0x10000));
        body.extend_from_slice(&le32(0x10000));
        body.extend_from_slice(dylib_name.as_bytes());
        body.push(0);

        let mut d: Vec<u8> = Vec::new();
        d.extend_from_slice(&le32(0xFEED_FACF));
        d.extend_from_slice(&le32(0x0100_000C));
        d.extend_from_slice(&le32(3));
        d.extend_from_slice(&le32(1));
        d.extend_from_slice(&le32(4)); // ncmds
        d.extend_from_slice(&le32(body.len() as u32));
        d.extend_from_slice(&le32(0x0020_0085));
        d.extend_from_slice(&le32(0));
        debug_assert_eq!(d.len(), 32);
        d.extend_from_slice(&body);
        d.resize(symtab_off as usize, 0);
        d.extend_from_slice(&symtab);
        d.extend_from_slice(&strtab);
        d.extend_from_slice(&indirect);
        d
    }

    /// 部分 bind 夹具: bind 只覆盖 symA(→libone); indirect 另有 symB (bind 缺席)。
    /// 预期: libone:[symA] + 聚合组:[symB] + bind.partial 台账 (UNION 语义回归)。
    /// 背景: /bin/ls 实测 bind 120B 仅 6 项 vs indirect 175 槽 —— bind 成功≠全量。
    fn synth_macho_partial_bind() -> Vec<u8> {
        fn le32(v: u32) -> [u8; 4] { v.to_le_bytes() }
        let names: [&str; 2] = ["/usr/lib/libone.dylib", "/usr/lib/libtwo.dylib"];
        // bind 流: ordinal1 + symA + DO_BIND + DONE (仅 1 项)
        let mut bind: Vec<u8> = Vec::new();
        bind.push(0x10 | 1);
        bind.push(0x40);
        bind.extend_from_slice(b"_symA\0");
        bind.push(0x90);
        bind.push(0x00);
        // symtab: [null, _symA undef, _symB undef]
        let strtab: Vec<u8> = b"\0_symA\0_symB\0".to_vec();
        let nlist = |strx: u32| -> Vec<u8> {
            let mut v = Vec::new();
            v.extend_from_slice(&le32(strx));
            v.push(0x01); // N_EXT
            v.push(0); // n_sect
            v.extend_from_slice(&0u16.to_le_bytes());
            v.extend_from_slice(&0u64.to_le_bytes()); // value 0 = 未定义
            v
        };
        let mut symtab: Vec<u8> = Vec::new();
        symtab.extend_from_slice(&nlist(0));
        symtab.extend_from_slice(&nlist(1));
        symtab.extend_from_slice(&nlist(7));
        // indirect: [1, 2] (symA, symB)
        let mut indirect: Vec<u8> = Vec::new();
        indirect.extend_from_slice(&le32(1));
        indirect.extend_from_slice(&le32(2));

        let mut d: Vec<u8> = Vec::new();
        d.extend_from_slice(&le32(0xFEED_FACF));
        d.extend_from_slice(&le32(0x0100_000C));
        d.extend_from_slice(&le32(3));
        d.extend_from_slice(&le32(1));
        d.extend_from_slice(&le32(0)); // ncmds 占位
        d.extend_from_slice(&le32(0)); // sizeofcmds 占位
        d.extend_from_slice(&le32(0x0020_0085));
        d.extend_from_slice(&le32(0));
        let dylib_total: usize = names.iter().map(|n| 24 + n.len() + 1).sum();
        let blobs_off = (32 + 24 + 80 + 48 + dylib_total) as u32;
        let symtab_off = blobs_off;
        let strtab_off = symtab_off + symtab.len() as u32;
        let indirect_off = strtab_off + strtab.len() as u32;
        let bind_off = indirect_off + indirect.len() as u32;
        let mut body: Vec<u8> = Vec::new();
        body.extend_from_slice(&le32(0x2));
        body.extend_from_slice(&le32(24));
        body.extend_from_slice(&le32(symtab_off));
        body.extend_from_slice(&le32(3));
        body.extend_from_slice(&le32(strtab_off));
        body.extend_from_slice(&le32(strtab.len() as u32));
        body.extend_from_slice(&le32(0xb));
        body.extend_from_slice(&le32(80));
        body.extend_from_slice(&le32(0)); // ilocalsym
        body.extend_from_slice(&le32(0)); // nlocalsym
        body.extend_from_slice(&le32(0)); // iextdef
        body.extend_from_slice(&le32(0)); // nextdef
        body.extend_from_slice(&le32(1)); // iundefsym
        body.extend_from_slice(&le32(2)); // nundefsym
        for _ in 0..6 { body.extend_from_slice(&le32(0)); }
        body.extend_from_slice(&le32(indirect_off));
        body.extend_from_slice(&le32(2)); // nindirect
        for _ in 0..4 { body.extend_from_slice(&le32(0)); }
        body.extend_from_slice(&le32(0x22));
        body.extend_from_slice(&le32(48));
        body.extend_from_slice(&le32(0)); // rebase_off
        body.extend_from_slice(&le32(0)); // rebase_size
        body.extend_from_slice(&le32(bind_off));
        body.extend_from_slice(&le32(bind.len() as u32));
        for _ in 0..6 { body.extend_from_slice(&le32(0)); }
        for n in names {
            body.extend_from_slice(&le32(0xC));
            body.extend_from_slice(&le32((24 + n.len() + 1) as u32));
            body.extend_from_slice(&le32(24));
            body.extend_from_slice(&le32(0));
            body.extend_from_slice(&le32(0x10000));
            body.extend_from_slice(&le32(0x10000));
            body.extend_from_slice(n.as_bytes());
            body.push(0);
        }
        d[16..20].copy_from_slice(&le32(5)); // ncmds
        d[20..24].copy_from_slice(&le32(body.len() as u32));
        d.extend_from_slice(&body);
        debug_assert_eq!(d.len(), blobs_off as usize);
        d.extend_from_slice(&symtab);
        d.extend_from_slice(&strtab);
        d.extend_from_slice(&indirect);
        d.extend_from_slice(&bind);
        d
    }

    /// 2 个 dylib (ordinal 1/2); bind 流把 symA/symB 绑到 libone, symC 绑到 libtwo。
    fn synth_macho_bind() -> Vec<u8> {
        fn le32(v: u32) -> [u8; 4] {
            v.to_le_bytes()
        }
        let names: [&str; 2] = ["/usr/lib/libone.dylib", "/usr/lib/libtwo.dylib"];
        // ── bind 流 (dyld opcode, 低 4 位为 imm) ──
        let mut bind: Vec<u8> = Vec::new();
        bind.push(0x10 | 1); // SET_DYLIB_ORDINAL_IMM 1
        bind.push(0x40); // SET_SYMBOL_TRAILING_FLAGS_IMM
        bind.extend_from_slice(b"_symA\0");
        bind.push(0x90); // DO_BIND
        bind.push(0x40);
        bind.extend_from_slice(b"_symB\0");
        bind.push(0x90);
        bind.push(0x10 | 2); // ordinal 2
        bind.push(0x40);
        bind.extend_from_slice(b"_symC\0");
        bind.push(0x90);
        bind.push(0x00); // DONE

        let mut d: Vec<u8> = Vec::new();
        d.extend_from_slice(&le32(0xFEED_FACF));
        d.extend_from_slice(&le32(0x0100_000C));
        d.extend_from_slice(&le32(3)); // cputype
        d.extend_from_slice(&le32(1)); // cpusubtype
        d.extend_from_slice(&le32(3)); // ncmds: 2×dylib + 1×dyld_info
        d.extend_from_slice(&le32(0));
        d.extend_from_slice(&le32(0x0020_0085));
        d.extend_from_slice(&le32(0));
        debug_assert_eq!(d.len(), 32);
        for n in names {
            d.extend_from_slice(&le32(0xC)); // LC_LOAD_DYLIB
            d.extend_from_slice(&le32((24 + n.len() + 1) as u32));
            d.extend_from_slice(&le32(24)); // name offset
            d.extend_from_slice(&le32(0));
            d.extend_from_slice(&le32(0x10000));
            d.extend_from_slice(&le32(0x10000));
            d.extend_from_slice(n.as_bytes());
            d.push(0);
        }
        // LC_DYLD_INFO (0x22): 10 个 u32 字段, bind_off@16 bind_size@20
        let cmdsize: u32 = 8 + 4 * 10; // dyld_info_command = 12×u32 = 48B
        let bind_off = 32 + 2 * (24 + names[0].len() + 1) + cmdsize as usize;
        d.extend_from_slice(&le32(0x22));
        d.extend_from_slice(&le32(cmdsize));
        for _ in 0..2 { // rebase_off, rebase_size
            d.extend_from_slice(&le32(0));
        }
        d.extend_from_slice(&le32(bind_off as u32));
        d.extend_from_slice(&le32(bind.len() as u32));
        for _ in 0..6 {
            d.extend_from_slice(&le32(0));
        }
        debug_assert_eq!(d.len(), bind_off as usize);
        d.extend_from_slice(&bind);
        d
    }

    #[test]
    fn test_macho_bind_stream_attributes_per_library() {
        // ⛔ 回归: 此前把同一份 funcs clone 给每个库 ⇒ /bin/ls 报 "3 库 × 全部
        // 91 函数" 的伪归属, 无法做依赖面审计。
        let imps = BinaryAnalyzer::new().parse_macho_imports(&synth_macho_bind(), &mut Vec::new());
        let total: usize = imps.iter().map(|i| i.functions.len()).sum();
        assert_eq!(imps.len(), 2, "应按 dylib 拆成 2 组");
        assert_eq!(imps[0].library_name, "/usr/lib/libone.dylib");
        assert_eq!(imps[1].library_name, "/usr/lib/libtwo.dylib");
        assert_eq!(imps[0].functions, vec!["symA".to_string(), "symB".to_string()]);
        assert_eq!(imps[1].functions, vec!["symC".to_string()]);
        // 关键: 三个符号各归其库, 没有被复制到另一组
        assert_eq!(total, 3, "clone-all 会得到 5 (2×2 + 1) ⇒ 本断言可证伪旧行为");
        assert!(!imps[1].functions.contains(&"symA".to_string()), "symC 组不得含 symA");
    }

    #[test]
    fn test_evidence_id_stable_and_content_addressed() {
        // ⛔ rea 熔炼: evidence_id 须稳定 (同输入同 ID) 且 64 hex (SHA-256)。
        // DefaultHasher 按进程随机 —— 若误用, 本测试跨进程即红。
        let a = BinaryAnalyzer::new();
        let id1 = BinaryAnalyzer::evidence_id_for(
            &BinaryFormat::MachO, "arm64", 0x1000, &[], &[], &[],
        );
        let id2 = BinaryAnalyzer::evidence_id_for(
            &BinaryFormat::MachO, "arm64", 0x1000, &[], &[], &[],
        );
        assert_eq!(id1, id2, "同输入必须同 ID");
        assert_eq!(id1.len(), 64, "SHA-256 hex 应为 64 字符, 实得 {}", id1.len());
        assert!(id1.chars().all(|c| c.is_ascii_hexdigit()), "须为 hex: {id1}");
        let id3 = BinaryAnalyzer::evidence_id_for(
            &BinaryFormat::MachO, "arm64", 0x2000, &[], &[], &[],
        );
        assert_ne!(id1, id3, "不同 entry 必须不同 ID");
        let _ = a;
    }

    #[test]
    fn test_unknowns_recorded_when_bind_stream_absent() {
        // ⛔ rea 熔炼: 无 bind 流的回退必须留痕, 否则下游把聚合归属当逐库归属。
        // synth_macho64 有 dylib 无 symtab/bind ⇒ 只记 indirect 缺席
        // (无函数可归属时 bind 缺席是空话, 不记 —— 噪声纪律)。
        let mut unknowns = Vec::new();
        let _ = BinaryAnalyzer::new().parse_macho_imports(&synth_macho64(), &mut unknowns);
        let whats: Vec<&str> = unknowns.iter().map(|u| u.what.as_str()).collect();
        assert!(
            whats.contains(&"LC_DYSYMTAB.indirect.absent"),
            "须记 indirect 缺席, 实得 {whats:?}"
        );
        assert!(
            !whats.contains(&"LC_DYLD_INFO.bind.absent"),
            "无函数时 bind 缺席不得记 (空话), 实得 {whats:?}"
        );
        // 有函数无 bind (symtab 有, bind 无) ⇒ 记 bind.absent + 聚合组。
        let mut u2 = Vec::new();
        let imps = BinaryAnalyzer::new().parse_macho_imports(&synth_macho_with_imports(), &mut u2);
        let w2: Vec<&str> = u2.iter().map(|u| u.what.as_str()).collect();
        assert!(w2.contains(&"LC_DYLD_INFO.bind.absent"), "须记 bind 缺席, 实得 {w2:?}");
        assert_eq!(imps.len(), 1, "聚合组, 实得 {imps:?}");
        assert_eq!(imps[0].functions.len(), 2, "malloc+free 全保留");
    }

    #[test]
    fn test_limitations_derive_from_unknowns_not_from_emptiness() {
        // ⛔ rea 规则: 空列表本身不产生 limitation; 空 + 部分覆盖才产生。
        // (否则每个静态二进制都报"无导入存疑" —— 噪声淹没信号。)
        let empty: Vec<NtUnknown> = Vec::new();
        let lim0 = BinaryAnalyzer::limitations_for(&[], &[], &[], &empty);
        assert!(lim0.is_empty(), "无 unknowns 时空列表不得报 limitation: {lim0:?}");
        let unknowns = vec![NtUnknown {
            what: "LC_SYMTAB.absent".to_string(),
            reason: "stripped".to_string(),
        }];
        let lim1 = BinaryAnalyzer::limitations_for(&[], &[], &[], &unknowns);
        assert_eq!(lim1.len(), 4, "symtab缺席+三空 ⇒ 1专向+3通用, 实得 {lim1:?}");
        assert!(lim1.iter().any(|s| s.contains("not proof of")), "须含非证明措辞");
    }

    #[test]
    fn test_elf_xrefs_resolve_plt_slots() {
        // ⛔ rea 熔炼: .rela.plt 槽位必须解出 (地址→符号名), 否则"谁调谁"无从谈起。
        let a = BinaryAnalyzer::new();
        let mut unknowns = Vec::new();
        let xrefs = a.parse_elf_xrefs(&synth_elf64_with_plt(), &mut unknowns);
        assert_eq!(xrefs.len(), 2, "2 个 PLT 槽, 实得 {xrefs:?}");
        assert_eq!(xrefs[0].from_address, 0x401000);
        assert_eq!(xrefs[0].to_symbol, "malloc");
        assert_eq!(xrefs[0].kind, "plt");
        assert_eq!(xrefs[1].from_address, 0x401018);
        assert_eq!(xrefs[1].to_symbol, "__libc_start_main");
        assert!(unknowns.is_empty(), "干净夹具不应有 unknowns: {unknowns:?}");
    }

    #[test]
    fn test_macho_xrefs_resolve_stub_slots() {
        // ⛔ stub 槽地址 + indirect 下标 → 符号名, 与 otool -Iv 同口径。
        let a = BinaryAnalyzer::new();
        let mut unknowns = Vec::new();
        let xrefs = a.parse_macho_xrefs(&synth_macho_with_stubs(), &mut unknowns);
        assert_eq!(xrefs.len(), 1, "1 个 la_symbol_ptr 槽, 实得 {xrefs:?}");
        assert_eq!(xrefs[0].from_address, 0x1000_02000);
        assert_eq!(xrefs[0].to_symbol, "puts");
        assert_eq!(xrefs[0].kind, "got");
        assert!(unknowns.is_empty(), "干净夹具不应有 unknowns: {unknowns:?}");
    }

    #[test]
    fn test_pe_xrefs_resolve_iat_slots() {
        // ⛔ IAT 槽 RVA + ILT 名 ⇒ 调用点, 与 dumpbin /LTCG 同口径。
        let a = BinaryAnalyzer::new();
        let mut unknowns = Vec::new();
        let mut xrefs = Vec::new();
        let imports = a.parse_pe_imports(&synth_pe32_with_imports(), &mut unknowns, &mut xrefs);
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].library_name, "KERNEL32.dll");
        assert_eq!(xrefs.len(), 2, "2 个 IAT 槽, 实得 {xrefs:?}");
        assert_eq!(xrefs[0].from_address, 0x2034);
        assert_eq!(xrefs[0].to_symbol, "ExitProcess");
        assert_eq!(xrefs[0].kind, "iat");
        assert_eq!(xrefs[1].from_address, 0x2038);
        assert_eq!(xrefs[1].to_symbol, "GetStdHandle");
        assert!(unknowns.is_empty(), "干净夹具不应有 unknowns: {unknowns:?}");
    }

    #[test]
    fn test_macho_partial_bind_unions_remainder() {
        // ⛔ UNION 语义回归: bind 部分成功时, indirect 有但 bind 没有的符号
        // 必须进聚合组, 不得丢弃 (首版 bind 成功即返回 ⇒ /bin/ls 91 丢到剩 6)。
        let a = BinaryAnalyzer::new();
        let mut unknowns = Vec::new();
        let imps = a.parse_macho_imports(&synth_macho_partial_bind(), &mut unknowns);
        assert_eq!(imps.len(), 2, "逐库组 + 聚合组, 实得 {imps:?}");
        assert_eq!(imps[0].library_name, "/usr/lib/libone.dylib");
        assert_eq!(imps[0].functions, vec!["symA".to_string()]);
        assert_eq!(imps[1].functions, vec!["symB".to_string()], "bind 缺席的 symB 必须保留");
        let whats: Vec<&str> = unknowns.iter().map(|u| u.what.as_str()).collect();
        assert!(
            whats.contains(&"LC_DYLD_INFO.bind.partial"),
            "须记 partial 台账, 实得 {whats:?}"
        );
        let total: usize = imps.iter().map(|i| i.functions.len()).sum();
        assert_eq!(total, 2, "旧行为会只剩 1 (symB 被丢)");
    }
}
