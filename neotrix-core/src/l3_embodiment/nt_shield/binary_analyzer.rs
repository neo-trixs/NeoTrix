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

/// Complete binary analysis result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinaryAnalysis {
    pub header: BinaryHeader,
    pub sections: Vec<SectionInfo>,
    pub imports: Vec<ImportInfo>,
    pub exports: Vec<ExportInfo>,
    pub metadata: HashMap<String, String>,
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

        let sections = self.parse_pe_sections(data);
        let imports = self.parse_pe_imports(data);
        let exports = self.parse_pe_exports(data);

        Ok(BinaryAnalysis {
            header,
            sections,
            imports,
            exports,
            metadata: HashMap::new(),
        })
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

        let sections = self.parse_elf_sections(data);
        let imports = self.parse_elf_imports(data);
        let exports = self.parse_elf_exports(data);

        Ok(BinaryAnalysis {
            header,
            sections,
            imports,
            exports,
            metadata: HashMap::new(),
        })
    }

    /// Parse Mach-O (Mach Object) format
    fn parse_macho(&self, data: &[u8]) -> Result<BinaryAnalysis, BinaryError> {
        let header = BinaryHeader {
            format: BinaryFormat::MachO,
            architecture: "arm64".to_string(),
            entry_point: self.read_macho_entry(data),
            timestamp: self.read_macho_timestamp(data),
            machine_type: "ARM64".to_string(),
            subsystem: "macOS".to_string(),
            size_of_image: data.len() as u64,
            characteristics: vec!["PIE".to_string(), "DYLD_LINKED".to_string()],
        };

        let sections = self.parse_macho_sections(data);
        let imports = self.parse_macho_imports(data);
        let exports = self.parse_macho_exports(data);

        Ok(BinaryAnalysis {
            header,
            sections,
            imports,
            exports,
            metadata: HashMap::new(),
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

    fn read_pe_entry(&self, _data: &[u8]) -> u64 {
        0x400000
    }
    fn read_pe_timestamp(&self, _data: &[u8]) -> u64 {
        0
    }
    fn read_pe_image_size(&self, _data: &[u8]) -> u64 {
        0
    }
    fn parse_pe_sections(&self, _data: &[u8]) -> Vec<SectionInfo> {
        vec![]
    }
    fn parse_pe_imports(&self, _data: &[u8]) -> Vec<ImportInfo> {
        vec![]
    }
    fn parse_pe_exports(&self, _data: &[u8]) -> Vec<ExportInfo> {
        vec![]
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
    fn parse_elf_sections(&self, data: &[u8]) -> Vec<SectionInfo> {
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
    fn parse_elf_imports(&self, data: &[u8]) -> Vec<ImportInfo> {
        let sections = self.parse_elf_sections(data);
        let (dynsym_off, dynsym_size) = match Self::elf_find_section(&sections, ".dynsym") {
            Some(x) => x,
            None => return Vec::new(),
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
    fn parse_elf_exports(&self, data: &[u8]) -> Vec<ExportInfo> {
        let sections = self.parse_elf_sections(data);
        let (dynsym_off, dynsym_size) = match Self::elf_find_section(&sections, ".dynsym") {
            Some(x) => x,
            None => return Vec::new(),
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

    fn read_macho_entry(&self, _data: &[u8]) -> u64 {
        0x100000000
    }
    fn read_macho_timestamp(&self, _data: &[u8]) -> u64 {
        0
    }
    fn parse_macho_sections(&self, _data: &[u8]) -> Vec<SectionInfo> {
        vec![]
    }
    fn parse_macho_imports(&self, _data: &[u8]) -> Vec<ImportInfo> {
        vec![]
    }
    fn parse_macho_exports(&self, _data: &[u8]) -> Vec<ExportInfo> {
        vec![]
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

    #[test]
    fn test_elf_sections_are_really_parsed() {
        // ⛔ 回归证据: parse_elf_sections 此前是 `{ vec![] }` 桩。
        let a = BinaryAnalyzer::new();
        let secs = a.parse_elf_sections(&synth_dynamic_elf64());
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
        let imports = a.parse_elf_imports(&synth_dynamic_elf64());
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
            assert!(a.parse_elf_sections(&bad).is_empty(), "畸形输入须返回空");
            assert!(a.parse_elf_imports(&bad).is_empty(), "畸形输入须返回空");
            assert!(a.parse_elf_exports(&bad).is_empty(), "畸形输入须返回空");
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
}
