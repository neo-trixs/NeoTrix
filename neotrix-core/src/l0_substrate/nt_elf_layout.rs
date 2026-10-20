//! 离线 ELF 布局解析 —— 无依赖、零 unsafe、只读字节。
//!
//! 解析 ELF 头 / 节头表 / 程序头表 / 符号表（`.symtab`+`.dynsym`）/
//! 重定位表（`SHT_REL`+`SHT_RELA`+`SHT_RELR`）/ 动态段（`DT_NEEDED`、`PT_INTERP`），
//! 并导出 PIE / NX / 可执行栈 / canary / RELRO 五项**静态推断**。
//! 同时支持 ELF32 / ELF64 与小端 / 大端（`EI_DATA`）。
//!
//! ## 依赖政策
//!
//! **零新依赖**：不引入 `goblin` / `object` / `elf` / `gimli`。
//! 全部结构体按 ELF 规范从字节手工解码，仅用 `std` + `serde`（仅为 `--json` 输出）。
//!
//! ## 不做什么
//!
//! 不做反汇编、不做反编译、不调用任何外部反汇编器。
//! 只读文件、不 mmap、不执行目标。
//!
//! ## 安全契约（对抗恶意输入）
//!
//! 本文件处理的字节来自**不可信外部文件**，因此：
//! * 任何偏移/长度在使用前都与输入长度做**无溢出的**区间校验
//!   （`range_ok`，形式为 `offset <= len && size <= len - offset`）；
//! * 所有表索引运算走 `checked_mul`，溢出显式报错而非回绕；
//! * 不使用 `unsafe`、不 `panic!`、不对不可信数据 `unwrap`/`expect`；
//! * 一切失败经 `Result` 传播，**不做 panic-based 控制流**；
//! * 报告中的每个数字要么来自输入原文，要么带 `*_meaninging` 说明其语义
//!   （「linked 虚拟地址 ≠ 运行时地址」这一条来自上游契约）。
//!
//! ## Provenance（来源与许可）
//!
//! 能力契约吸收自外部项目 **`morluto/rea`**（<https://github.com/morluto/rea>），
//! 定位为「Offline ELF layout」子能力（`inspect_binary_layout`）。
//!
//! * **未逐字复制任何上游代码。** 上游为 TypeScript + Python，
//!   本文件为独立 Rust 实现。
//! * **吸收的是「语义契约」而非字节解码器**：实测上游
//!   `src/native/pwntools/PwntoolsDecoder.ts` 自述
//!   *"Thin owned-process adapter; all ELF parsing and heuristics come from
//!   unchanged upstream code"*，其真正的字节解码委托给
//!   `pwntools 4.15.0 / pyelftools 0.33`（外部依赖）。
//!   ⇒ 本文件**不复制**那部分，而是按 **ELF 规范本身**重新实现字节解码，
//!   这正是「零外部依赖」得以成立的原因。
//! * 逐条移植的**语义**（含其刻意的保守取舍）见下方 `ABSORBED` 注释块。
//! * 上游 README 声明 **MIT**，但仓库**不含 LICENSE 文件**
//!   （`LICENSE` 及各变体路径均 404）。故此处按「已声明 MIT / 无许可正文」
//!   记录，未复制上游代码亦不构成分发其许可文本。
//!   详细取证见 `docs/architecture/ABSORPTION-rea-elf-2026-10-10.md`。

use serde::Serialize;
use std::fmt;

// ─────────────────────────────── ELF 常量 ───────────────────────────────

/// `e_ident` 固定长度。
/// ⛔ **未接线规格**（nt-unwired-spec）：本项零读点 ——
///    已**声明**但消费者未实现。⛔ **不要删**（删掉即销毁规格）。
pub const EI_NIDENT: usize = 16;
/// 文件魔数。
pub const ELF_MAGIC: [u8; 4] = [0x7f, b'E', b'L', b'F'];

/// `EI_CLASS`：32 位。
pub const ELFCLASS32: u8 = 1;
/// `EI_CLASS`：64 位。
pub const ELFCLASS64: u8 = 2;
/// `EI_DATA`：小端。
pub const ELFDATA2LSB: u8 = 1;
/// `EI_DATA`：大端。
pub const ELFDATA2MSB: u8 = 2;
/// `EI_VERSION`：唯一合法值。
pub const EV_CURRENT: u8 = 1;

// 节类型（仅列出本解析器会赋予语义的部分）。
/// 空节头（索引 0 恒为此类型）。
pub const SHT_NULL: u32 = 0;
/// 程序内容。
pub const SHT_PROGBITS: u32 = 1;
/// 符号表。
pub const SHT_SYMTAB: u32 = 2;
/// 字符串表。
pub const SHT_STRTAB: u32 = 3;
/// 带显式加数的重定位表。
pub const SHT_RELA: u32 = 4;
/// 不占文件字节的段。
pub const SHT_NOBITS: u32 = 8;
/// 隐含加数的重定位表。
pub const SHT_REL: u32 = 9;
/// 动态符号表。
pub const SHT_DYNSYM: u32 = 11;
/// 动态链接表。
pub const SHT_DYNAMIC: u32 = 6;
/// 打包相对重定位表。
pub const SHT_RELR: u32 = 19;

// 特殊节索引。
/// 未定义。
pub const SHN_UNDEF: u32 = 0;
/// 绝对值。
pub const SHN_ABS: u32 = 0xfff1;
/// COMMON 块。
pub const SHN_COMMON: u32 = 0xfff2;
/// 保留索引下界。
pub const SHN_LORESERVE: u32 = 0xff00;
/// 扩展节名索引转义位。
pub const SHN_XINDEX: u32 = 0xffff;

// 段类型。
/// 未定义段。
pub const PT_NULL: u32 = 0;
/// 可加载段。
pub const PT_LOAD: u32 = 1;
/// 动态链接信息。
pub const PT_DYNAMIC: u32 = 2;
/// 程序解释器路径。
pub const PT_INTERP: u32 = 3;
/// GNU 栈权限描述。
pub const PT_GNU_STACK: u32 = 0x6474e551;
/// GNU 只读重定位段。
pub const PT_GNU_RELRO: u32 = 0x6474e552;

// 动态标签。
/// 动态表结束项。
pub const DT_NULL: u64 = 0;
/// 依赖库名（偏移量，指向 `DT_STRTAB`）。
pub const DT_NEEDED: u64 = 1;
/// 动态字符串表虚拟地址。
pub const DT_STRTAB: u64 = 5;
/// 动态字符串表长度。
pub const DT_STRSZ: u64 = 10;
/// 链接时立即绑定。
pub const DT_BIND_NOW: u64 = 24;
/// `DF_BIND_NOW` 位于 `DT_FLAGS`。
pub const DT_FLAGS: u64 = 30;
/// `DF_BIND_NOW` 位。
pub const DF_BIND_NOW: u64 = 0x8;
/// `DF_1_NOW` 位于 `DT_FLAGS_1`。
pub const DT_FLAGS_1: u64 = 0x6ffffffb;
/// `DF_1_NOW` 位。
pub const DF_1_NOW: u64 = 0x1;

// 符号类型 / 绑定。
/// 文件名符号。
pub const STT_FILE: u8 = 4;
/// 线程局部存储符号。
pub const STT_TLS: u8 = 6;

// 段权限位。
/// 可读。
pub const PF_R: u32 = 4;
/// 可写。
pub const PF_W: u32 = 2;
/// 可执行。
pub const PF_X: u32 = 1;

// ─────────────────────────────── 错误类型 ───────────────────────────────

/// ELF 解析失败。**所有**失败路径都归一到此类型，不存在 panic。
#[derive(Debug, thiserror::Error)]
pub enum ElfError {
    /// 输入短于某个结构体的最小长度。
    #[error("input is {have} byte(s) but {context} requires at least {need}")]
    TooSmall {
        /// 实际输入长度。
        have: usize,
        /// 所需最小长度。
        need: usize,
        /// 出错语境（如 `"e_ident"`）。
        context: &'static str,
    },
    /// 缺少 `\x7fELF` 魔数。
    #[error("not an ELF object: expected magic 7f 45 4c 46")]
    BadMagic,
    /// `EI_CLASS` 既非 ELF32 也非 ELF64。
    #[error("unsupported EI_CLASS {0} (expected 1=ELF32 or 2=ELF64)")]
    BadClass(u8),
    /// `EI_DATA` 既非 LSB 也非 MSB。
    #[error("unsupported EI_DATA {0} (expected 1=little-endian or 2=big-endian)")]
    BadData(u8),
    /// `EI_VERSION` 非当前版本。
    #[error("unsupported EI_VERSION {0} (expected 1)")]
    BadVersion(u8),
    /// 某个字节区间越出文件长度。
    #[error("{what} at file offset {offset} (size {size}) lies outside the {file_len}-byte input")]
    OutOfRange {
        /// 越界对象描述。
        what: &'static str,
        /// 起始偏移。
        offset: u64,
        /// 字节长度。
        size: u64,
        /// 输入总长。
        file_len: u64,
    },
    /// 计算表索引时整数溢出。
    #[error("integer overflow while computing {what}")]
    Overflow {
        /// 溢出发生处的描述。
        what: &'static str,
    },
    /// 名字偏移越出其声明的字符串表。
    #[error("{what} name offset {name_offset} lies outside its declared string table of {table_size} byte(s)")]
    NameOffsetOutOfRange {
        /// 名字类别（如 `"section"` / `"symbol"`）。
        what: &'static str,
        /// 声明的名字偏移。
        name_offset: u32,
        /// 字符串表长度。
        table_size: u64,
    },
    /// 字符串在声明范围内没有 NUL 终止符。
    #[error("{what} name at file offset {offset} has no NUL terminator within its declared string table")]
    UnterminatedName {
        /// 名字类别。
        what: &'static str,
        /// 名字起始偏移。
        offset: u64,
    },
    /// 表项条目小于其结构体的最小尺寸。
    #[error("{what} declares entry size {entry_size}, smaller than the {minimum}-byte structure")]
    EntrySizeTooSmall {
        /// 表类别。
        what: &'static str,
        /// 声明的 `sh_entsize`。
        entry_size: u64,
        /// 结构体最小字节数。
        minimum: usize,
    },
    /// `sh_link` 指向的节类型不符。
    #[error("{what} section {index} links to section {link} which is not {expected}")]
    BadLink {
        /// 表类别。
        what: &'static str,
        /// 本节索引。
        index: usize,
        /// `sh_link` 值。
        link: u32,
        /// 期望的节类型。
        expected: &'static str,
    },
    /// 重定位引用了不存在的符号。
    #[error("relocation section {section} entry {entry} references symbol {symbol} which is outside the {count}-entry table {table}")]
    RelocationSymbolOutOfRange {
        /// 重定位节索引。
        section: usize,
        /// 重定位项索引。
        entry: usize,
        /// 引用的符号索引。
        symbol: u32,
        /// 符号表项数。
        count: usize,
        /// 符号表节索引。
        table: u32,
    },
    /// `PT_LOAD` 的内存尺寸小于文件尺寸。
    #[error("PT_LOAD segment {index} has memsz {memsz} smaller than filesz {filesz}")]
    LoadSegmentSizeMismatch {
        /// 段索引。
        index: usize,
        /// `p_memsz`。
        memsz: u64,
        /// `p_filesz`。
        filesz: u64,
    },
    /// 动态段在声明范围内没有 `DT_NULL`。
    #[error("PT_DYNAMIC segment {index} has no complete DT_NULL terminator within its {filesz}-byte file range")]
    DynamicWithoutTerminator {
        /// 段索引。
        index: usize,
        /// `p_filesz`。
        filesz: u64,
    },
    /// `e_shstrndx` 落在保留区。
    #[error("section-name index {index} is reserved and cannot reference a section")]
    ReservedSectionNameIndex {
        /// 保留索引值。
        index: u32,
    },
    /// 节名表既未声明也不是合法的 `SHT_STRTAB`。
    #[error("section-name table {index} is not SHT_STRTAB")]
    SectionNameTableNotStrtab {
        /// 节名表索引。
        index: usize,
    },
    /// 节名/段数索引越界。
    #[error("{what} index {index} lies outside the declared count {count}")]
    IndexOutOfRange {
        /// 索引类别。
        what: &'static str,
        /// 越界索引。
        index: u64,
        /// 声明数量。
        count: usize,
    },
    /// 扩展索引要求存在第 0 号节头。
    #[error("{what} uses an extended index but the object declares no section-zero header")]
    ExtendedIndexWithoutSectionZero {
        /// 索引类别。
        what: &'static str,
    },
    /// 动态字符串表无法唯一映射到文件字节。
    #[error("dynamic string table lacks a unique file-backed mapping ({0}); DT_NEEDED names are not reported")]
    DynamicStrtabUnmapped(String),
    /// 读取文件失败。
    #[error("failed to read {path}: {source}")]
    Io {
        /// 文件路径。
        path: String,
        /// 底层 I/O 错误。
        source: std::io::Error,
    },
    /// 输出预算触发（仅用于限制巨型符号表/重定位表的内存占用）。
    #[error("{what} table exceeds the configured limit of {limit} entries")]
    LimitExceeded {
        /// 超限的表。
        what: &'static str,
        /// 配置上限。
        limit: usize,
    },
}

// ─────────────────────────────── 报告类型 ───────────────────────────────

/// 指向输入文件的一个已校验字节区间。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ElfRange {
    /// 起始文件偏移。
    pub offset: u64,
    /// 字节长度。
    pub bytes: u64,
}

/// 一个字符串引用：显示串 + 原始字节 + 文件区间。
///
/// 三者分离的理由（承自上游契约）：显示串可能经 UTF-8 替换字符处理，
/// 而**原始字节才是观测身份**；区间用于把名字钉回具体字节。
#[derive(Debug, Clone, Serialize)]
pub struct ElfName {
    /// 便于人读的显示串（非法 UTF-8 字节以 U+FFFD 替换）。
    pub display: String,
    /// 原始名字字节的十六进制（**不含**结尾 NUL）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_bytes_hex: Option<String>,
    /// 文件区间（**含**结尾 NUL）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<ElfRange>,
    /// 无法解析的原因（能解析时为 `None`）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unknown_reason: Option<&'static str>,
}

impl ElfName {
    /// 构造一个「已知无法解析」的名字（保留原始偏移，不臆造显示串）。
    fn unresolved(reason: &'static str) -> Self {
        Self {
            display: String::new(),
            raw_bytes_hex: None,
            location: None,
            unknown_reason: Some(reason),
        }
    }
}

/// 程序解释器（`PT_INTERP`）。
#[derive(Debug, Clone, Serialize)]
pub struct ElfInterpreter {
    /// 显示串。
    pub display: String,
    /// 路径字节的十六进制（不含 NUL）。
    pub raw_bytes_hex: String,
    /// 文件区间（含 NUL）。
    pub location: ElfRange,
}

/// 段权限位。`PT_NULL` 无权限语义，故用 `Option`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ElfPermissions {
    /// 可读。
    pub read: bool,
    /// 可写。
    pub write: bool,
    /// 可执行。
    pub execute: bool,
}

/// 一个节头。
#[derive(Debug, Clone, Serialize)]
pub struct ElfSection {
    /// 节索引（第 0 号恒为 `SHT_NULL`）。
    pub index: usize,
    /// 节名。
    pub name: ElfName,
    /// `sh_name` 原始偏移。
    pub name_offset: u32,
    /// 节类型名。
    pub section_type: &'static str,
    /// 节类型数值。
    pub section_type_value: u32,
    /// `sh_flags`。
    pub flags: u64,
    /// `sh_addr`（链接期虚拟地址，非运行时地址）。
    pub address: u64,
    /// `sh_offset`。
    pub file_offset: u64,
    /// `sh_size`。
    pub size: u64,
    /// `sh_addralign`。
    pub alignment: u64,
    /// `sh_entsize`。
    pub entry_size: u64,
    /// `sh_link`。
    pub link: u32,
    /// `sh_info`。
    pub info: u32,
    /// 该节是否占用文件字节（`SHT_NOBITS`/`SHT_NULL` 为 `"none"`）。
    pub file_backing: &'static str,
    /// 本节头自身在文件中的偏移。
    pub header_file_offset: u64,
    /// 该节解析出的符号项数（仅符号表）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol_count: Option<usize>,
}

/// 一个程序头（段）。
#[derive(Debug, Clone, Serialize)]
pub struct ElfSegment {
    /// 段索引。
    pub index: usize,
    /// 段类型名。
    pub segment_type: &'static str,
    /// 段类型数值。
    pub segment_type_value: u32,
    /// `p_flags`。
    pub flags: u32,
    /// `p_offset`。
    pub file_offset: u64,
    /// `p_vaddr`（链接期虚拟地址）。
    pub virtual_address: u64,
    /// `p_paddr`。
    pub physical_address: u64,
    /// `p_filesz`。
    pub file_size: u64,
    /// `p_memsz`。
    pub memory_size: u64,
    /// `p_align`。
    pub alignment: u64,
    /// 是否占用文件字节（`PT_NULL` 或 `p_filesz == 0` 为 `"none"`）。
    pub file_backing: &'static str,
    /// 权限（`PT_NULL` 为 `null`，其负载字段无意义）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<ElfPermissions>,
    /// 本段头自身在文件中的偏移。
    pub header_file_offset: u64,
}

/// 一个符号表项。
#[derive(Debug, Clone, Serialize)]
pub struct ElfSymbol {
    /// 所属符号表节索引。
    pub table_index: usize,
    /// 表内项索引（重名符号保持独立条目，不去重）。
    pub entry_index: usize,
    /// 符号名。
    pub name: ElfName,
    /// `st_name` 原始偏移。
    pub name_offset: u32,
    /// 本项在文件中的偏移。
    pub entry_file_offset: u64,
    /// `st_value`。
    pub value: u64,
    /// `st_value` 的语义（**不是**运行时地址）。
    pub value_meaning: &'static str,
    /// `st_size`。
    pub size: u64,
    /// 绑定类型。
    pub binding: &'static str,
    /// 符号类型。
    pub symbol_type: &'static str,
    /// 可见性。
    pub visibility: &'static str,
    /// `st_shndx` 原始值（`0xff00..=0xffff` 为特殊/扩展索引）。
    pub section_index: u16,
}

/// 重定位目标的三种可能语义。
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ElfRelocationTarget {
    /// 已链接镜像：偏移即链接期虚拟地址。
    LinkedVirtualAddress {
        /// 链接期虚拟地址。
        address: u64,
    },
    /// 可重定位目标文件：偏移是相对目标节的节内偏移。
    SectionOffset {
        /// 目标节索引（`sh_info`）。
        section_index: u32,
        /// 节内偏移。
        offset: u64,
    },
    /// 目标节无法确定（`SHN_UNDEF` 或目标节头为 `SHT_NULL`）。
    UnknownSection {
        /// 原始报告的节索引。
        reported_section_index: u32,
        /// 原始报告的偏移。
        offset: u64,
        /// 无法确定的原因。
        unknown_reason: &'static str,
    },
}

/// 一个重定位表项。
#[derive(Debug, Clone, Serialize)]
pub struct ElfRelocation {
    /// 所属重定位节索引。
    pub section_index: usize,
    /// 表内项索引。
    pub entry_index: usize,
    /// 重定位类型（架构相关，本解析器不做语义解释）。
    pub relocation_type: u32,
    /// `r_offset` 原始值。
    pub reported_offset: u64,
    /// 目标语义。
    pub target: ElfRelocationTarget,
    /// 本项在文件中的偏移。
    pub entry_file_offset: u64,
    /// `sh_link`（符号表节索引，0 表示未链接符号表）。
    pub symbol_table_index: u32,
    /// `r_info_sym`。
    pub symbol_index: u32,
    /// 符号引用语义（索引 0 **不查表**）。
    pub symbol_reference_meaning: &'static str,
    /// `SHT_RELA` 的显式加数（`SHT_REL` 为 `null`，其加数隐含）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub addend: Option<i64>,
}

/// `SHT_RELR` 打包相对重定位表的解码结果。
#[derive(Debug, Clone, Serialize)]
pub struct ElfPackedRelocation {
    /// 所属节索引。
    pub section_index: usize,
    /// 表所在文件区间（保留原始编码字节）。
    pub location: ElfRange,
    /// 编码字总数。
    pub encoded_word_count: usize,
    /// 解码出的相对重定位偏移。
    pub decoded_offsets: Vec<u64>,
    /// 证据类别：解码结果为**派生**值，非原文直读。
    pub evidence_kind: &'static str,
}

/// 动态链接信息。
#[derive(Debug, Clone, Serialize)]
pub struct ElfLinkage {
    /// `DT_NEEDED` 依赖库名（**是名字，不是解析后的运行时路径**）。
    pub needed_libraries: Vec<ElfName>,
    /// `PT_INTERP` 程序解释器。
    pub interpreters: Vec<ElfInterpreter>,
    /// 动态字符串表映射到的文件区间（未映射时为 `null`）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dynamic_string_table: Option<ElfRange>,
    /// 运行时库搜索路径（本解析器不解析 ⇒ `null`）。
    pub runtime_library_paths: Option<()>,
}

/// 五项安全缓解措施的**静态推断**（非运行时保护证明）。
#[derive(Debug, Clone, Serialize)]
pub struct ElfMitigations {
    /// 固定为 `"inferred"` —— 这些值是静态启发式推断。
    pub evidence_kind: &'static str,
    /// 位置无关可执行。
    pub position_independent: Option<bool>,
    /// NX（不可执行栈）：`enabled` / `disabled` / `unknown`。
    pub nx_indicator: &'static str,
    /// 可执行栈：`enabled` / `disabled` / `unknown`。
    pub executable_stack_indicator: &'static str,
    /// 栈保护 canary：`symbol_present` / `not_observed`。
    pub stack_canary_indicator: &'static str,
    /// RELRO：`full` / `partial` / `none` / `unknown`。
    pub relro: &'static str,
}

/// 因输出预算而被截断的表（**显式记录，绝不静默截断**）。
#[derive(Debug, Clone, Default, Serialize)]
pub struct ElfTruncation {
    /// 节表被截断。
    pub sections: bool,
    /// 段表被截断。
    pub segments: bool,
    /// 符号表被截断。
    pub symbols: bool,
    /// 重定位表被截断。
    pub relocations: bool,
    /// `SHT_RELR` 解码出的偏移被截断。
    ///
    /// ⛔ 与上面四个字段同理：`RELR` 一个编码字可展开 64 个偏移，限字数
    /// **不等于**限产出，故此处独立记账，杜绝「静默截断」。
    pub packed_relocations: bool,
}

/// 入口点及其语义。
#[derive(Debug, Clone, Serialize)]
pub struct ElfEntryPoint {
    /// `e_entry` 原始值。
    pub reported_value: u64,
    /// 语义：`not_applicable`（`ET_REL`）/ `absent`（为 0）/ `linked_virtual_address`。
    pub meaning: &'static str,
}

/// 表在文件中的位置与计数来源。
#[derive(Debug, Clone, Serialize)]
pub struct ElfTableLocation {
    /// 表首偏移。
    pub file_offset: u64,
    /// 声明的条目字节数。
    pub entry_size: u16,
    /// 表头声明的条目数。
    pub declared_entry_count: u16,
    /// 实际使用的条目数（扩展索引时与声明值不同）。
    pub effective_entry_count: usize,
    /// 有效计数的来源：`header` / `extended_section_zero` / `absent`。
    pub count_source: &'static str,
}

/// 完整 ELF 布局报告。
#[derive(Debug, Clone, Serialize)]
pub struct ElfLayout {
    /// 恒为 `"elf"`。
    pub format: &'static str,
    /// 位宽类。
    pub class: &'static str,
    /// 字节序。
    pub byte_order: &'static str,
    /// `EI_OSABI`。
    pub os_abi: u8,
    /// `EI_ABIVERSION`。
    pub abi_version: u8,
    /// `e_ident[EI_VERSION]`。
    pub ident_version: u8,
    /// `e_type`。
    pub image_type: &'static str,
    /// `e_type` 数值。
    pub image_type_value: u16,
    /// `e_machine`。
    pub machine: &'static str,
    /// `e_machine` 数值。
    pub machine_value: u16,
    /// `e_version`。
    pub header_version: u32,
    /// 入口点。
    pub entry_point: ElfEntryPoint,
    /// 节头表位置。
    pub section_header_table: ElfTableLocation,
    /// 程序头表位置。
    pub program_header_table: ElfTableLocation,
    /// 全部节。
    pub sections: Vec<ElfSection>,
    /// 全部段。
    pub segments: Vec<ElfSegment>,
    /// 全部符号（`.symtab` + `.dynsym`）。
    pub symbols: Vec<ElfSymbol>,
    /// 全部 `REL`/`RELA` 重定位。
    pub relocations: Vec<ElfRelocation>,
    /// 打包相对重定位（`SHT_RELR`）。
    pub packed_relative_relocations: Vec<ElfPackedRelocation>,
    /// 重定位清单完整性：**未知**（缺表不等于无重定位）。
    pub relocation_inventory_completeness: &'static str,
    /// 运行时加载基址：本解析器不做重定位 ⇒ `None`。
    pub runtime_load_base: Option<u64>,
    /// 动态链接信息。
    pub linkage: ElfLinkage,
    /// 缓解措施静态推断。
    pub mitigations: ElfMitigations,
    /// 因预算被截断的表。
    pub truncation: ElfTruncation,
    /// 本报告的已知局限（**显式**，不静默）。
    pub limitations: Vec<&'static str>,
}

/// 解析预算，防止巨型二进制打爆内存。
///
/// 默认值对真实世界 ELF 极宽松（最大生产二进制符号表约 10 万量级）；
/// 上限触发时报告 `truncation` 并在 `limitations` 中说明。
#[derive(Debug, Clone, Copy)]
pub struct ElfParseLimits {
    /// 最多解析多少个节。
    pub max_sections: usize,
    /// 最多解析多少个段。
    pub max_segments: usize,
    /// 最多解析多少个符号。
    pub max_symbols: usize,
    /// 最多解析多少个重定位。
    pub max_relocations: usize,
    /// 最多解码多少个 `RELR` 偏移。
    pub max_packed_relocations: usize,
}

impl Default for ElfParseLimits {
    fn default() -> Self {
        Self {
            max_sections: 8_192,
            max_segments: 8_192,
            max_symbols: 200_000,
            max_relocations: 400_000,
            max_packed_relocations: 400_000,
        }
    }
}

// ─────────────────────────────── 字节读取器 ───────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Endian {
    Little,
    Big,
}

/// 只读、越界即报错的字节视图。
///
/// ⛔ 本类型**不提供**任何「默认越界值」读取路径：每次读取都先校验区间，
/// 越界即返回 `Err`。这是本文件安全契约的执行点。
struct Bytes<'a> {
    data: &'a [u8],
    endian: Endian,
}

/// 无溢出的区间判定：`offset <= len && size <= len - offset`。
///
/// ⛔ 刻意**不写**成 `offset + size <= len`：该式在 `offset + size` 溢出时
/// 回绕成小数而误判为「合法」。
///
/// 该**写法**（不是代码）承自上游 `bridge/pwntools/layout_impl.py` 的 `file_range`
/// helper —— 同一个无溢出区间判定式。上游那个函数叫 `file_range`，此处叫
/// `range_ok`，故此前注释里的「同名 helper」不准确，在此订正。
fn range_ok(offset: u64, size: u64, len: u64) -> bool {
    offset <= len && size <= len - offset
}

impl<'a> Bytes<'a> {
    /// 取出已校验的子区间。
    fn window(&self, offset: u64, size: u64, what: &'static str) -> Result<&'a [u8], ElfError> {
        let len = self.data.len() as u64;
        if !range_ok(offset, size, len) {
            return Err(ElfError::OutOfRange {
                what,
                offset,
                size,
                file_len: len,
            });
        }
        let start = usize::try_from(offset).map_err(|_| ElfError::OutOfRange {
            what,
            offset,
            size,
            file_len: len,
        })?;
        Ok(&self.data[start..start + size as usize])
    }

    /// 读出定长字节数组。逐字节 `get` ⇒ 任何长度不匹配都不会 panic。
    fn array<const N: usize>(&self, offset: u64, what: &'static str) -> Result<[u8; N], ElfError> {
        let slice = self.window(offset, N as u64, what)?;
        let mut out = [0u8; N];
        for (slot, byte) in out.iter_mut().zip(slice) {
            *slot = *byte;
        }
        Ok(out)
    }

    fn u8_at(&self, offset: u64, what: &'static str) -> Result<u8, ElfError> {
        Ok(self.array::<1>(offset, what)?[0])
    }

    fn u16_at(&self, offset: u64, what: &'static str) -> Result<u16, ElfError> {
        let b = self.array::<2>(offset, what)?;
        Ok(match self.endian {
            Endian::Little => u16::from_le_bytes(b),
            Endian::Big => u16::from_be_bytes(b),
        })
    }

    fn u32_at(&self, offset: u64, what: &'static str) -> Result<u32, ElfError> {
        let b = self.array::<4>(offset, what)?;
        Ok(match self.endian {
            Endian::Little => u32::from_le_bytes(b),
            Endian::Big => u32::from_be_bytes(b),
        })
    }

    fn u64_at(&self, offset: u64, what: &'static str) -> Result<u64, ElfError> {
        let b = self.array::<8>(offset, what)?;
        Ok(match self.endian {
            Endian::Little => u64::from_le_bytes(b),
            Endian::Big => u64::from_be_bytes(b),
        })
    }

    /// 读有符号 32 位（`Elf32_Sword`）。
    fn i32_at(&self, offset: u64, what: &'static str) -> Result<i32, ElfError> {
        Ok(self.u32_at(offset, what)? as i32)
    }

    /// 读有符号 64 位（`Elf64_Sxword`）。
    fn i64_at(&self, offset: u64, what: &'static str) -> Result<i64, ElfError> {
        Ok(self.u64_at(offset, what)? as i64)
    }
}

// ─────────────────────────────── 枚举名映射 ───────────────────────────────

fn image_type_name(value: u16) -> &'static str {
    match value {
        0 => "ET_NONE",
        1 => "ET_REL",
        2 => "ET_EXEC",
        3 => "ET_DYN",
        4 => "ET_CORE",
        _ => "ET_UNKNOWN",
    }
}

fn machine_name(value: u16) -> &'static str {
    match value {
        0 => "EM_NONE",
        2 => "EM_SPARC",
        3 => "EM_386",
        8 => "EM_MIPS",
        20 => "EM_PPC",
        21 => "EM_PPC64",
        40 => "EM_ARM",
        43 => "EM_SPARCV9",
        50 => "EM_IA_64",
        62 => "EM_X86_64",
        183 => "EM_AARCH64",
        243 => "EM_RISCV",
        _ => "EM_UNKNOWN",
    }
}

fn section_type_name(value: u32) -> &'static str {
    match value {
        SHT_NULL => "SHT_NULL",
        SHT_PROGBITS => "SHT_PROGBITS",
        SHT_SYMTAB => "SHT_SYMTAB",
        SHT_STRTAB => "SHT_STRTAB",
        SHT_RELA => "SHT_RELA",
        5 => "SHT_HASH",
        6 => "SHT_DYNAMIC",
        7 => "SHT_NOTE",
        SHT_NOBITS => "SHT_NOBITS",
        SHT_REL => "SHT_REL",
        SHT_DYNSYM => "SHT_DYNSYM",
        14 => "SHT_INIT_ARRAY",
        15 => "SHT_FINI_ARRAY",
        16 => "SHT_PREINIT_ARRAY",
        17 => "SHT_GROUP",
        18 => "SHT_SYMTAB_SHNDX",
        SHT_RELR => "SHT_RELR",
        _ => "SHT_UNKNOWN",
    }
}

fn segment_type_name(value: u32) -> &'static str {
    match value {
        PT_NULL => "PT_NULL",
        PT_LOAD => "PT_LOAD",
        PT_DYNAMIC => "PT_DYNAMIC",
        PT_INTERP => "PT_INTERP",
        4 => "PT_NOTE",
        5 => "PT_SHLIB",
        6 => "PT_PHDR",
        7 => "PT_TLS",
        0x6474e550 => "PT_GNU_EH_FRAME",
        PT_GNU_STACK => "PT_GNU_STACK",
        PT_GNU_RELRO => "PT_GNU_RELRO",
        0x6474e553 => "PT_GNU_PROPERTY",
        _ => "PT_UNKNOWN",
    }
}

fn symbol_binding_name(value: u8) -> &'static str {
    match value {
        0 => "STB_LOCAL",
        1 => "STB_GLOBAL",
        2 => "STB_WEAK",
        10 => "STB_GNU_UNIQUE",
        _ => "STB_UNKNOWN",
    }
}

fn symbol_type_name(value: u8) -> &'static str {
    match value {
        0 => "STT_NOTYPE",
        1 => "STT_OBJECT",
        2 => "STT_FUNC",
        3 => "STT_SECTION",
        STT_FILE => "STT_FILE",
        5 => "STT_COMMON",
        STT_TLS => "STT_TLS",
        10 => "STT_GNU_IFUNC",
        _ => "STT_UNKNOWN",
    }
}

fn visibility_name(value: u8) -> &'static str {
    match value & 0x3 {
        0 => "STV_DEFAULT",
        1 => "STV_INTERNAL",
        2 => "STV_HIDDEN",
        3 => "STV_PROTECTED",
        _ => "STV_UNKNOWN",
    }
}

fn hex_of(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

// ─────────────────────────────── 名字解析 ───────────────────────────────

/// 在已声明边界的字符串表内解析一个名字。
///
/// ⛔ 移植自上游 `name_in_table` 的两条**保守**约束，逐条保留：
/// ① `name_offset` 必须 `< table_size`（不是 `<=`，也不是只看
///    `offset + table_size <= len`）—— 否则尾随一个字节的越界读取即可
///    把字符串表**之外**的无关字节变成「名字」；
/// ② NUL 终止符必须落在**声明的表范围内**—— 缺失即报错，
///    而不是继续扫到文件末尾（那会把相邻节的内容读成名字）。
fn resolve_name(
    data: &[u8],
    what: &'static str,
    table_offset: u64,
    table_size: u64,
    name_offset: u32,
) -> Result<ElfName, ElfError> {
    // 先校验整张字符串表确实落在文件内。
    if !range_ok(table_offset, table_size, data.len() as u64) {
        return Err(ElfError::OutOfRange {
            what: "ELF string table",
            offset: table_offset,
            size: table_size,
            file_len: data.len() as u64,
        });
    }
    if u64::from(name_offset) >= table_size {
        return Err(ElfError::NameOffsetOutOfRange {
            what,
            name_offset,
            table_size,
        });
    }
    let start = table_offset + u64::from(name_offset);
    let limit = table_offset + table_size;
    let body = &data[start as usize..limit as usize];
    let terminator = body.iter().position(|b| *b == 0).ok_or(ElfError::UnterminatedName {
        what,
        offset: start,
    })?;
    let raw = &body[..terminator];
    Ok(ElfName {
        display: String::from_utf8_lossy(raw).into_owned(),
        raw_bytes_hex: Some(hex_of(raw)),
        // 区间**含**终止 NUL（长度 +1），而 raw_bytes_hex **不含**。
        location: Some(ElfRange {
            offset: start,
            bytes: raw.len() as u64 + 1,
        }),
        unknown_reason: None,
    })
}

// ─────────────────────────────── 解码后中间态 ───────────────────────────────

#[derive(Debug, Clone, Copy)]
struct RawSectionHeader {
    name_offset: u32,
    section_type: u32,
    flags: u64,
    address: u64,
    file_offset: u64,
    size: u64,
    link: u32,
    info: u32,
    alignment: u64,
    entry_size: u64,
}

#[derive(Debug, Clone, Copy)]
struct RawSegmentHeader {
    segment_type: u32,
    flags: u32,
    file_offset: u64,
    virtual_address: u64,
    physical_address: u64,
    file_size: u64,
    memory_size: u64,
    alignment: u64,
}

#[derive(Debug, Clone, Copy)]
struct RawSymbol {
    name_offset: u32,
    info: u8,
    other: u8,
    section_index: u16,
    value: u64,
    size: u64,
}

impl RawSymbol {
    fn symbol_type(&self) -> u8 {
        self.info & 0x0f
    }
    fn binding(&self) -> u8 {
        self.info >> 4
    }
}

#[derive(Debug, Clone, Copy)]
struct RawDynamicTag {
    tag: u64,
    value: u64,
}

// ─────────────────────────────── 解析器 ───────────────────────────────

/// 解析一份 ELF 镜像。
///
/// # Errors
///
/// 返回 [`ElfError`]：魔数/类别/字节序非法、结构体被截断、
/// 任一表或区间越出输入长度、名字偏移越出其字符串表、
/// 或 `sh_entsize` 小于对应结构体。本函数**不 panic**。
pub fn parse(data: &[u8], limits: &ElfParseLimits) -> Result<ElfLayout, ElfError> {
    // ── 1. e_ident ────────────────────────────────────────────────────
    if data.len() < 4 {
        return Err(ElfError::TooSmall {
            have: data.len(),
            need: 4,
            context: "ELF magic",
        });
    }
    if data[0..4] != ELF_MAGIC {
        return Err(ElfError::BadMagic);
    }
    if data.len() < EI_NIDENT {
        return Err(ElfError::TooSmall {
            have: data.len(),
            need: EI_NIDENT,
            context: "ELF e_ident",
        });
    }
    let class = data[4];
    let byte_order_byte = data[5];
    let ident_version = data[6];
    let os_abi = data[7];
    let abi_version = data[8];
    let is_64 = match class {
        ELFCLASS64 => true,
        ELFCLASS32 => false,
        other => return Err(ElfError::BadClass(other)),
    };
    let endian = match byte_order_byte {
        ELFDATA2LSB => Endian::Little,
        ELFDATA2MSB => Endian::Big,
        other => return Err(ElfError::BadData(other)),
    };
    if ident_version != EV_CURRENT {
        return Err(ElfError::BadVersion(ident_version));
    }
    let bytes = Bytes { data, endian };

    // 结构体最小尺寸（同时用于头部校验与 sh_entsize 下限校验）。
    let (ehdr_size, shdr_size, phdr_size, sym_size, rel_size, rela_size, dyn_size) = if is_64 {
        (64u64, 64u64, 56u64, 24u64, 16u64, 24u64, 16u64)
    } else {
        (52u64, 40u64, 32u64, 16u64, 8u64, 12u64, 8u64)
    };

    if (data.len() as u64) < ehdr_size {
        return Err(ElfError::TooSmall {
            have: data.len(),
            need: ehdr_size as usize,
            context: "ELF header",
        });
    }

    // ── 2. ELF 头字段 ────────────────────────────────────────────────
    let e_type = bytes.u16_at(16, "e_type")?;
    let e_machine = bytes.u16_at(18, "e_machine")?;
    let e_version = bytes.u32_at(20, "e_version")?;
    let e_entry = if is_64 {
        bytes.u64_at(24, "e_entry")?
    } else {
        u64::from(bytes.u32_at(24, "e_entry")?)
    };
    let (e_phoff, e_shoff, e_phentsize, e_phnum, e_shentsize, e_shnum_raw, e_shstrndx_raw) = if is_64 {
        (
            bytes.u64_at(32, "e_phoff")?,
            bytes.u64_at(40, "e_shoff")?,
            bytes.u16_at(54, "e_phentsize")?,
            bytes.u16_at(56, "e_phnum")?,
            bytes.u16_at(58, "e_shentsize")?,
            bytes.u16_at(60, "e_shnum")?,
            bytes.u16_at(62, "e_shstrndx")?,
        )
    } else {
        (
            u64::from(bytes.u32_at(28, "e_phoff")?),
            u64::from(bytes.u32_at(32, "e_shoff")?),
            bytes.u16_at(42, "e_phentsize")?,
            bytes.u16_at(44, "e_phnum")?,
            bytes.u16_at(46, "e_shentsize")?,
            bytes.u16_at(48, "e_shnum")?,
            bytes.u16_at(50, "e_shstrndx")?,
        )
    };

    // ── 3. 节头表（含扩展索引）───────────────────────────────────────
    let sh_table_present = e_shoff != 0;
    if sh_table_present {
        // 需要至少能读到第 0 号节头（扩展计数就存放在其中）。
        if !range_ok(e_shoff, shdr_size, data.len() as u64) {
            return Err(ElfError::OutOfRange {
                what: "section header table entry 0",
                offset: e_shoff,
                size: shdr_size,
                file_len: data.len() as u64,
            });
        }
        if u64::from(e_shentsize) < shdr_size {
            return Err(ElfError::EntrySizeTooSmall {
                what: "section header table",
                entry_size: u64::from(e_shentsize),
                minimum: shdr_size as usize,
            });
        }
    }

    let mut shnum = usize::from(e_shnum_raw);
    let mut shnum_source = "header";
    let mut phnum = usize::from(e_phnum);
    let mut phnum_source = "header";
    // 第 0 号节头是扩展计数的唯一载体，需提前解码一次。
    let section_zero = if sh_table_present {
        Some(read_section_header(&bytes, e_shoff, is_64)?)
    } else {
        None
    };

    if shnum == 0 {
        if let Some(zero) = section_zero {
            shnum = zero.size as usize;
            shnum_source = "extended_section_zero";
        } else {
            shnum_source = "absent";
        }
    }
    // e_phnum == 0xffff（PN_XNUM）时真实计数在第 0 号节的 sh_info。
    if e_phnum == 0xffff {
        if section_zero.is_none() {
            return Err(ElfError::ExtendedIndexWithoutSectionZero {
                what: "program header count",
            });
        }
        let zero = section_zero.unwrap_or(RawSectionHeader {
            name_offset: 0,
            section_type: 0,
            flags: 0,
            address: 0,
            file_offset: 0,
            size: 0,
            link: 0,
            info: 0,
            alignment: 0,
            entry_size: 0,
        });
        phnum = zero.info as usize;
        phnum_source = "extended_section_zero";
    }

    // 整表边界校验（乘法走 checked_*）。
    let sh_table_bytes = (shnum as u64)
        .checked_mul(u64::from(e_shentsize))
        .ok_or(ElfError::Overflow {
            what: "section header table size",
        })?;
    if sh_table_present && !range_ok(e_shoff, sh_table_bytes, data.len() as u64) {
        return Err(ElfError::OutOfRange {
            what: "section header table",
            offset: e_shoff,
            size: sh_table_bytes,
            file_len: data.len() as u64,
        });
    }
    let ph_table_bytes = (phnum as u64)
        .checked_mul(u64::from(e_phentsize))
        .ok_or(ElfError::Overflow {
            what: "program header table size",
        })?;
    // ⛔ e_phentsize 必须能装下一个 Elf{32,64}_Phdr。否则 read_segment_header
    // 会把相邻表项的字节读成本段头 —— 报告出的段全是错的，且没有任何报错。
    if e_phoff != 0 && u64::from(e_phentsize) < phdr_size {
        return Err(ElfError::EntrySizeTooSmall {
            what: "program header table",
            entry_size: u64::from(e_phentsize),
            minimum: phdr_size as usize,
        });
    }
    if e_phoff != 0 && !range_ok(e_phoff, ph_table_bytes, data.len() as u64) {
        return Err(ElfError::OutOfRange {
            what: "program header table",
            offset: e_phoff,
            size: ph_table_bytes,
            file_len: data.len() as u64,
        });
    }

    // ── 4. 节名索引（含 SHN_XINDEX 与保留区）────────────────────────
    // 保留区 0xff00..=0xfffe 不能直接引用节 ⇒ 上游在此显式报错，
    // 因为「悄悄当成普通索引」会把错误的节名挂到错误的节上。
    if e_shstrndx_raw != 0 && (SHN_LORESERVE..SHN_XINDEX).contains(&u32::from(e_shstrndx_raw)) {
        return Err(ElfError::ReservedSectionNameIndex {
            index: u32::from(e_shstrndx_raw),
        });
    }
    let shstrndx = if e_shstrndx_raw == SHN_XINDEX as u16 {
        // ⛔ 三个扩展计数的**载体字段互不相同**，混用会静默读出错值：
        //   e_phnum   == PN_XNUM  (0xffff) → 第 0 号节的 **sh_info**
        //   e_shnum  == 0                 → 第 0 号节的 **sh_size**
        //   e_shstrndx == SHN_XINDEX     → 第 0 号节的 **sh_link**
        // （gABI ch.4 e_shstrndx / elf(5) / illumos elf_getshstrndx(3) 三处一致。）
        // 此前本行误读 sh_size —— 那正是扩展 e_shnum 的载体，两者不可借用。
        if section_zero.is_none() {
            return Err(ElfError::ExtendedIndexWithoutSectionZero {
                what: "section-name index",
            });
        }
        section_zero.map_or(0, |z| z.link) as usize
    } else {
        usize::from(e_shstrndx_raw)
    };

    // ── 5. 逐节解码 ──────────────────────────────────────────────────
    let mut raw_sections: Vec<RawSectionHeader> = Vec::new();
    if sh_table_present {
        raw_sections.reserve(shnum.min(limits.max_sections));
        for index in 0..shnum {
            let entry_offset = e_shoff
                + (index as u64)
                    .checked_mul(u64::from(e_shentsize))
                    .ok_or(ElfError::Overflow {
                        what: "section header offset",
                    })?;
            raw_sections.push(read_section_header(&bytes, entry_offset, is_64)?);
        }
    }

    // 节名表：必须落在声明范围内且为 SHT_STRTAB（否则名字无法可信解析）。
    let section_name_table = if shstrndx == 0 || !sh_table_present || raw_sections.is_empty() {
        None
    } else {
        if shstrndx >= raw_sections.len() {
            return Err(ElfError::IndexOutOfRange {
                what: "section-name table",
                index: shstrndx as u64,
                count: raw_sections.len(),
            });
        }
        let name_header = raw_sections[shstrndx];
        if name_header.section_type != SHT_STRTAB {
            return Err(ElfError::SectionNameTableNotStrtab { index: shstrndx });
        }
        if !range_ok(
            name_header.file_offset,
            name_header.size,
            data.len() as u64,
        ) {
            return Err(ElfError::OutOfRange {
                what: "section-name string table",
                offset: name_header.file_offset,
                size: name_header.size,
                file_len: data.len() as u64,
            });
        }
        Some((name_header.file_offset, name_header.size))
    };

    // ⛔ 承接自上游的一个**真实缺陷修复**：当 `e_shstrndx == 0`（SHN_UNDEF）时，
    // 上游解析器仍会拿第 0 号节（恒为 SHT_NULL）的 sh_offset 去读字符串，
    // 从而把一堆无关字节变成节名。这里显式声明「无节名」而非降级猜测。
    let section_count = raw_sections.len();
    let mut sections: Vec<ElfSection> = Vec::new();
    let mut truncation = ElfTruncation::default();
    for (index, header) in raw_sections.iter().enumerate() {
        if index >= limits.max_sections {
            truncation.sections = true;
            break;
        }
        let backing = header.section_type != SHT_NOBITS && header.section_type != SHT_NULL;
        if backing
            && !range_ok(header.file_offset, header.size, data.len() as u64) {
                return Err(ElfError::OutOfRange {
                    what: "section contents",
                    offset: header.file_offset,
                    size: header.size,
                    file_len: data.len() as u64,
                });
            }
        let name = match section_name_table {
            Some((table_offset, table_size)) => resolve_name(
                data,
                "section",
                table_offset,
                table_size,
                header.name_offset,
            )?,
            None => ElfName::unresolved("object declares no section-name table (SHN_UNDEF index 0)"),
        };
        sections.push(ElfSection {
            index,
            name,
            name_offset: header.name_offset,
            section_type: section_type_name(header.section_type),
            section_type_value: header.section_type,
            flags: header.flags,
            address: header.address,
            file_offset: header.file_offset,
            size: header.size,
            alignment: header.alignment,
            entry_size: header.entry_size,
            link: header.link,
            info: header.info,
            file_backing: if backing { "file" } else { "none" },
            header_file_offset: e_shoff
                + (index as u64)
                    .checked_mul(u64::from(e_shentsize))
                    .ok_or(ElfError::Overflow {
                        what: "section header offset",
                    })?,
            symbol_count: None,
        });
    }

    // ── 6. 逐段解码 ──────────────────────────────────────────────────
    let is_rel = e_type == 1;
    let mut segments: Vec<ElfSegment> = Vec::new();
    for index in 0..phnum {
        if index >= limits.max_segments {
            truncation.segments = true;
            break;
        }
        let entry_offset = e_phoff
            + (index as u64)
                .checked_mul(u64::from(e_phentsize))
                .ok_or(ElfError::Overflow {
                    what: "program header offset",
                })?;
        let header = read_segment_header(&bytes, entry_offset, is_64)?;
        // PT_NULL 的负载字段无意义，零文件尺寸段也没有文件字节。
        let backing = header.segment_type != PT_NULL && header.file_size != 0;
        if backing
            && !range_ok(header.file_offset, header.file_size, data.len() as u64) {
                return Err(ElfError::OutOfRange {
                    what: "segment contents",
                    offset: header.file_offset,
                    size: header.file_size,
                    file_len: data.len() as u64,
                });
            }
        if header.segment_type == PT_LOAD && header.memory_size < header.file_size {
            return Err(ElfError::LoadSegmentSizeMismatch {
                index,
                memsz: header.memory_size,
                filesz: header.file_size,
            });
        }
        segments.push(ElfSegment {
            index,
            segment_type: segment_type_name(header.segment_type),
            segment_type_value: header.segment_type,
            flags: header.flags,
            file_offset: header.file_offset,
            virtual_address: header.virtual_address,
            physical_address: header.physical_address,
            file_size: header.file_size,
            memory_size: header.memory_size,
            alignment: header.alignment,
            file_backing: if backing { "file" } else { "none" },
            // PT_NULL 的 flags 字段未定义 ⇒ 不给权限结论。
            permissions: (header.segment_type != PT_NULL).then_some(ElfPermissions {
                read: header.flags & PF_R != 0,
                write: header.flags & PF_W != 0,
                execute: header.flags & PF_X != 0,
            }),
            header_file_offset: entry_offset,
        });
    }

    // ── 7. 动态段（先于符号/重定位：DT_STRTAB 是依赖名的唯一来源）───
    let dynamic_tags =
        read_dynamic_tags(&bytes, &segments, &raw_sections, is_64, dyn_size)?;
    let linkage = build_linkage(data, &dynamic_tags, &segments)?;

    // ── 8. 符号表 ────────────────────────────────────────────────────
    let mut symbols: Vec<ElfSymbol> = Vec::new();
    for (index, header) in raw_sections.iter().enumerate() {
        if header.section_type != SHT_SYMTAB && header.section_type != SHT_DYNSYM {
            continue;
        }
        if header.entry_size < sym_size {
            return Err(ElfError::EntrySizeTooSmall {
                what: "symbol table",
                entry_size: header.entry_size,
                minimum: sym_size as usize,
            });
        }
        if header.link as usize >= raw_sections.len()
            || raw_sections[header.link as usize].section_type != SHT_STRTAB
        {
            return Err(ElfError::BadLink {
                what: "symbol",
                index,
                link: header.link,
                expected: "SHT_STRTAB",
            });
        }
        if !range_ok(header.file_offset, header.size, data.len() as u64) {
            return Err(ElfError::OutOfRange {
                what: "symbol table contents",
                offset: header.file_offset,
                size: header.size,
                file_len: data.len() as u64,
            });
        }
        let strings = raw_sections[header.link as usize];
        let count = (header.size / header.entry_size) as usize;
        if let Some(section) = sections.get_mut(index) {
            section.symbol_count = Some(count);
        }
        for entry_index in 0..count {
            if symbols.len() >= limits.max_symbols {
                truncation.symbols = true;
                break;
            }
            let entry_offset = header.file_offset
                + (entry_index as u64)
                    .checked_mul(header.entry_size)
                    .ok_or(ElfError::Overflow {
                        what: "symbol entry offset",
                    })?;
            let raw = read_symbol(&bytes, entry_offset, is_64)?;
            let name = resolve_name(
                data,
                "symbol",
                strings.file_offset,
                strings.size,
                raw.name_offset,
            )?;
            symbols.push(ElfSymbol {
                table_index: index,
                entry_index,
                name,
                name_offset: raw.name_offset,
                entry_file_offset: entry_offset,
                value: raw.value,
                value_meaning: symbol_value_meaning(
                    &raw,
                    is_rel,
                    section_count,
                    &raw_sections,
                ),
                size: raw.size,
                binding: symbol_binding_name(raw.binding()),
                symbol_type: symbol_type_name(raw.symbol_type()),
                visibility: visibility_name(raw.other),
                section_index: raw.section_index,
            });
        }
        if truncation.symbols {
            break;
        }
    }

    // ── 9. 重定位（REL / RELA）───────────────────────────────────────
    let mut relocations: Vec<ElfRelocation> = Vec::new();
    let mut packed_relative_relocations: Vec<ElfPackedRelocation> = Vec::new();
    for (index, header) in raw_sections.iter().enumerate() {
        let is_rel_sec = header.section_type == SHT_REL || header.section_type == SHT_RELA;
        if !is_rel_sec && header.section_type != SHT_RELR {
            continue;
        }
        if header.entry_size == 0 {
            continue;
        }
        let min = if header.section_type == SHT_REL {
            rel_size
        } else if header.section_type == SHT_RELA {
            rela_size
        } else if is_64 {
            8
        } else {
            4
        };
        if header.entry_size < min {
            return Err(ElfError::EntrySizeTooSmall {
                what: section_type_name(header.section_type),
                entry_size: header.entry_size,
                minimum: min as usize,
            });
        }
        if !range_ok(header.file_offset, header.size, data.len() as u64) {
            return Err(ElfError::OutOfRange {
                what: "relocation table contents",
                offset: header.file_offset,
                size: header.size,
                file_len: data.len() as u64,
            });
        }
        // ET_REL 的 sh_info 是目标节索引，必须落在声明范围内。
        if is_rel && header.info as usize >= raw_sections.len() {
            return Err(ElfError::IndexOutOfRange {
                what: "relocation target section",
                index: u64::from(header.info),
                count: raw_sections.len(),
            });
        }
        let count = (header.size / header.entry_size) as usize;

        if header.section_type == SHT_RELR {
            let words = (header.size / header.entry_size) as usize;
            let mut words_to_decode = words;
            if words > limits.max_packed_relocations {
                words_to_decode = limits.max_packed_relocations;
            }
            let mut encoded = Vec::with_capacity(words_to_decode);
            for word in 0..words_to_decode {
                let at = header.file_offset
                    + (word as u64)
                        .checked_mul(header.entry_size)
                        .ok_or(ElfError::Overflow {
                            what: "RELR word offset",
                        })?;
                encoded.push(if is_64 {
                    bytes.u64_at(at, "RELR entry")?
                } else {
                    u64::from(bytes.u32_at(at, "RELR entry")?)
                });
            }
            let decoded =
                decode_relr(&encoded, if is_64 { 64 } else { 32 }, limits.max_packed_relocations);
            if decoded.truncated {
                truncation.packed_relocations = true;
            }
            // ⛔ 被丢弃的**编码字**也必须记账，否则「静默截断」。
            // 产出上限与字上限是**两道独立的闸**：一串全零字展开出 0 个偏移，
            // 于是 `decoded.truncated` 恒为 false，而字其实已被丢掉了 N 个 ——
            // 此时报告里的偏移清单看起来是完整的。两者取或，且各自都留证据。
            let words_dropped = words.saturating_sub(words_to_decode);
            if words_dropped > 0 {
                truncation.packed_relocations = true;
            }
            packed_relative_relocations.push(ElfPackedRelocation {
                section_index: index,
                location: ElfRange {
                    offset: header.file_offset,
                    bytes: header.size,
                },
                encoded_word_count: words,
                decoded_offsets: decoded.offsets,
                evidence_kind: "derived",
            });
            continue;
        }

        // sh_link 指向符号表；0 表示「未链接」，此时任何非零符号索引都是错的。
        let mut linked_symbol_count = 0usize;
        if header.link != 0 {
            if header.link as usize >= raw_sections.len() {
                return Err(ElfError::BadLink {
                    what: "relocation",
                    index,
                    link: header.link,
                    expected: "SHT_SYMTAB or SHT_DYNSYM",
                });
            }
            let linked = raw_sections[header.link as usize];
            if linked.section_type != SHT_SYMTAB && linked.section_type != SHT_DYNSYM {
                return Err(ElfError::BadLink {
                    what: "relocation",
                    index,
                    link: header.link,
                    expected: "SHT_SYMTAB or SHT_DYNSYM",
                });
            }
            // 除零语义与原 if/else 同（entry_size==0 ⇒ 0），改 checked_div 形式
            // （clippy::manual_checked_ops）；语义等价，零 panic。
            linked_symbol_count = linked.size.checked_div(linked.entry_size).unwrap_or(0) as usize;
        }
        let has_addend = header.section_type == SHT_RELA;
        for entry_index in 0..count {
            if relocations.len() >= limits.max_relocations {
                truncation.relocations = true;
                break;
            }
            let entry_offset = header.file_offset
                + (entry_index as u64)
                    .checked_mul(header.entry_size)
                    .ok_or(ElfError::Overflow {
                        what: "relocation entry offset",
                    })?;
            let (reported_offset, info, addend) =
                read_relocation(&bytes, entry_offset, is_64, has_addend)?;
            let (symbol_index, relocation_type) = split_reloc_info(info, is_64);
            // 索引 0 = 零符号值且**不查表**（上游明确区分这两者）。
            if symbol_index != 0 && symbol_index as usize >= linked_symbol_count {
                return Err(ElfError::RelocationSymbolOutOfRange {
                    section: index,
                    entry: entry_index,
                    symbol: symbol_index,
                    count: linked_symbol_count,
                    table: header.link,
                });
            }
            let target = relocation_target(
                is_rel,
                header.info,
                reported_offset,
                &raw_sections,
            );
            relocations.push(ElfRelocation {
                section_index: index,
                entry_index,
                relocation_type,
                reported_offset,
                target,
                entry_file_offset: entry_offset,
                symbol_table_index: header.link,
                symbol_index,
                symbol_reference_meaning: if symbol_index == 0 {
                    "zero_symbol_value"
                } else {
                    "symbol_table_entry"
                },
                addend,
            });
        }
        if truncation.relocations {
            break;
        }
    }

    // ── 10. 缓解措施（静态推断）──────────────────────────────────────
    let mitigations = infer_mitigations(
        e_type,
        e_machine,
        &segments,
        &dynamic_tags,
        &symbols,
    );

    // ── 11. 组装报告 ─────────────────────────────────────────────────
    let mut limitations: Vec<&'static str> = vec![
        "Reported addresses are LINK-TIME virtual addresses, not runtime addresses; runtime load base is unknown and this parser performs no relocation.",
        "PT_NULL payload fields are unused: their numbers are reported verbatim but carry no file-byte or permission meaning. Zero-file-size segments provide no file bytes.",
        "Symbol st_shndx values in the reserved range (>= 0xff00), including SHN_XINDEX, are reported verbatim and are NOT resolved through an extended index table.",
        "Symbol value meanings are reported per entry (undefined / alignment / absolute / no-address / section-offset / tls-offset / unknown-section-index / linked-virtual-address) instead of collapsing them into one address field.",
        "Relocation symbol index zero means a zero symbol value WITHOUT a symbol-table lookup; positive indices reference validated symbol-table entries.",
        "SHT_REL carries no explicit addend (implicit addends are unknown); SHT_RELA addends are reported verbatim, including negative values.",
        "SHT_RELR decoded offsets are DERIVED evidence produced by this decoder; per-offset packed-word locations are not recoverable and implicit addends are unknown.",
        "Relocation inventory completeness is unknown: missing or absent section tables do not prove the absence of dynamic relocations.",
        "Mitigations are static heuristics, NOT runtime protections. ET_DYN does not by itself prove an executable; an absent canary symbol does not prove every function is unprotected.",
        "DT_NEEDED and PT_INTERP values are NAMES, not resolved runtime paths; runtime library search paths are not resolved.",
        "This parser performs no disassembly and no decompilation, and depends on no external reverse-engineering tool.",
    ];
    if section_name_table.is_none() && sh_table_present {
        limitations.push(
            "Object declares no section-name table (SHN_UNDEF): section names are reported empty with unknown raw bytes rather than guessed from the inactive section-zero header.",
        );
    }
    if linkage.dynamic_string_table.is_none() && !linkage.needed_libraries.is_empty() {
        limitations.push("Dynamic string table could not be mapped uniquely to file bytes; DT_NEEDED names are reported without raw byte identity.");
    }
    if truncation.sections
        || truncation.segments
        || truncation.symbols
        || truncation.relocations
        || truncation.packed_relocations
    {
        limitations.push("One or more tables hit the configured parse budget; the affected inventories are INCOMPLETE (never silently truncated).");
    }

    Ok(ElfLayout {
        format: "elf",
        class: if is_64 { "elf64" } else { "elf32" },
        byte_order: match endian {
            Endian::Little => "little",
            Endian::Big => "big",
        },
        os_abi,
        abi_version,
        ident_version,
        image_type: image_type_name(e_type),
        image_type_value: e_type,
        machine: machine_name(e_machine),
        machine_value: e_machine,
        header_version: e_version,
        entry_point: ElfEntryPoint {
            reported_value: e_entry,
            meaning: if is_rel {
                "not_applicable"
            } else if e_entry == 0 {
                "absent"
            } else {
                "linked_virtual_address"
            },
        },
        section_header_table: ElfTableLocation {
            file_offset: e_shoff,
            entry_size: e_shentsize,
            declared_entry_count: e_shnum_raw,
            effective_entry_count: raw_sections.len(),
            count_source: shnum_source,
        },
        program_header_table: ElfTableLocation {
            file_offset: e_phoff,
            entry_size: e_phentsize,
            declared_entry_count: e_phnum,
            effective_entry_count: phnum,
            count_source: phnum_source,
        },
        sections,
        segments,
        symbols,
        relocations,
        packed_relative_relocations,
        relocation_inventory_completeness: "unknown",
        runtime_load_base: None,
        linkage,
        mitigations,
        truncation,
        limitations,
    })
}

/// 读取文件并解析。
///
/// # Errors
///
/// I/O 失败或 [`parse`] 的全部失败模式。
pub fn parse_file(path: &str, limits: &ElfParseLimits) -> Result<ElfLayout, ElfError> {
    let data = std::fs::read(path).map_err(|source| ElfError::Io {
        path: path.to_string(),
        source,
    })?;
    parse(&data, limits)
}

// ─────────────────────── 结构体解码（全部带边界校验）───────────────────────

fn read_section_header(bytes: &Bytes<'_>, offset: u64, is_64: bool) -> Result<RawSectionHeader, ElfError> {
    if is_64 {
        Ok(RawSectionHeader {
            name_offset: bytes.u32_at(offset, "sh_name")?,
            section_type: bytes.u32_at(offset + 4, "sh_type")?,
            flags: bytes.u64_at(offset + 8, "sh_flags")?,
            address: bytes.u64_at(offset + 16, "sh_addr")?,
            file_offset: bytes.u64_at(offset + 24, "sh_offset")?,
            size: bytes.u64_at(offset + 32, "sh_size")?,
            link: bytes.u32_at(offset + 40, "sh_link")?,
            info: bytes.u32_at(offset + 44, "sh_info")?,
            alignment: bytes.u64_at(offset + 48, "sh_addralign")?,
            entry_size: bytes.u64_at(offset + 56, "sh_entsize")?,
        })
    } else {
        Ok(RawSectionHeader {
            name_offset: bytes.u32_at(offset, "sh_name")?,
            section_type: bytes.u32_at(offset + 4, "sh_type")?,
            flags: u64::from(bytes.u32_at(offset + 8, "sh_flags")?),
            address: u64::from(bytes.u32_at(offset + 12, "sh_addr")?),
            file_offset: u64::from(bytes.u32_at(offset + 16, "sh_offset")?),
            size: u64::from(bytes.u32_at(offset + 20, "sh_size")?),
            link: bytes.u32_at(offset + 24, "sh_link")?,
            info: bytes.u32_at(offset + 28, "sh_info")?,
            alignment: u64::from(bytes.u32_at(offset + 32, "sh_addralign")?),
            entry_size: u64::from(bytes.u32_at(offset + 36, "sh_entsize")?),
        })
    }
}

fn read_segment_header(bytes: &Bytes<'_>, offset: u64, is_64: bool) -> Result<RawSegmentHeader, ElfError> {
    if is_64 {
        Ok(RawSegmentHeader {
            segment_type: bytes.u32_at(offset, "p_type")?,
            flags: bytes.u32_at(offset + 4, "p_flags")?,
            file_offset: bytes.u64_at(offset + 8, "p_offset")?,
            virtual_address: bytes.u64_at(offset + 16, "p_vaddr")?,
            physical_address: bytes.u64_at(offset + 24, "p_paddr")?,
            file_size: bytes.u64_at(offset + 32, "p_filesz")?,
            memory_size: bytes.u64_at(offset + 40, "p_memsz")?,
            alignment: bytes.u64_at(offset + 48, "p_align")?,
        })
    } else {
        Ok(RawSegmentHeader {
            segment_type: bytes.u32_at(offset, "p_type")?,
            file_offset: u64::from(bytes.u32_at(offset + 4, "p_offset")?),
            virtual_address: u64::from(bytes.u32_at(offset + 8, "p_vaddr")?),
            physical_address: u64::from(bytes.u32_at(offset + 12, "p_paddr")?),
            file_size: u64::from(bytes.u32_at(offset + 16, "p_filesz")?),
            memory_size: u64::from(bytes.u32_at(offset + 20, "p_memsz")?),
            flags: bytes.u32_at(offset + 24, "p_flags")?,
            alignment: u64::from(bytes.u32_at(offset + 28, "p_align")?),
        })
    }
}

fn read_symbol(bytes: &Bytes<'_>, offset: u64, is_64: bool) -> Result<RawSymbol, ElfError> {
    if is_64 {
        Ok(RawSymbol {
            name_offset: bytes.u32_at(offset, "st_name")?,
            info: bytes.u8_at(offset + 4, "st_info")?,
            other: bytes.u8_at(offset + 5, "st_other")?,
            section_index: bytes.u16_at(offset + 6, "st_shndx")?,
            value: bytes.u64_at(offset + 8, "st_value")?,
            size: bytes.u64_at(offset + 16, "st_size")?,
        })
    } else {
        Ok(RawSymbol {
            name_offset: bytes.u32_at(offset, "st_name")?,
            value: u64::from(bytes.u32_at(offset + 4, "st_value")?),
            size: u64::from(bytes.u32_at(offset + 8, "st_size")?),
            info: bytes.u8_at(offset + 12, "st_info")?,
            other: bytes.u8_at(offset + 13, "st_other")?,
            section_index: bytes.u16_at(offset + 14, "st_shndx")?,
        })
    }
}

fn read_relocation(
    bytes: &Bytes<'_>,
    offset: u64,
    is_64: bool,
    has_addend: bool,
) -> Result<(u64, u64, Option<i64>), ElfError> {
    if is_64 {
        let reported_offset = bytes.u64_at(offset, "r_offset")?;
        let info = bytes.u64_at(offset + 8, "r_info")?;
        let addend = if has_addend {
            Some(bytes.i64_at(offset + 16, "r_addend")?)
        } else {
            None
        };
        Ok((reported_offset, info, addend))
    } else {
        let reported_offset = u64::from(bytes.u32_at(offset, "r_offset")?);
        let info = u64::from(bytes.u32_at(offset + 4, "r_info")?);
        let addend = if has_addend {
            Some(i64::from(bytes.i32_at(offset + 8, "r_addend")?))
        } else {
            None
        };
        Ok((reported_offset, info, addend))
    }
}

/// 拆分 `r_info`：高 32/8 位是符号索引，低位是架构相关类型。
fn split_reloc_info(info: u64, is_64: bool) -> (u32, u32) {
    if is_64 {
        ((info >> 32) as u32, info as u32)
    } else {
        ((info >> 8) as u32, info as u32 & 0xff)
    }
}

fn read_dynamic_tags(
    bytes: &Bytes<'_>,
    segments: &[ElfSegment],
    raw_sections: &[RawSectionHeader],
    is_64: bool,
    dyn_size: u64,
) -> Result<Vec<RawDynamicTag>, ElfError> {
    // 优先 PT_DYNAMIC；没有段时退回 .dynamic 节（无节表的镜像仍可解析）。
    let (base, size, entsize) = segments
        .iter()
        .find(|s| s.segment_type_value == PT_DYNAMIC)
        .map(|s| (s.file_offset, s.file_size, dyn_size))
        .or_else(|| {
            raw_sections
                .iter()
                .find(|s| s.section_type == SHT_DYNAMIC)
                .map(|s| (s.file_offset, s.size, dyn_size))
        })
        .unwrap_or((0, 0, dyn_size));

    if size == 0 || entsize == 0 {
        return Ok(Vec::new());
    }
    if !range_ok(base, size, bytes.data.len() as u64) {
        return Err(ElfError::OutOfRange {
            what: "dynamic table",
            offset: base,
            size,
            file_len: bytes.data.len() as u64,
        });
    }
    let entries = size / entsize;
    let mut tags = Vec::new();
    for index in 0..entries {
        let at = base + index * entsize;
        let tag = if is_64 {
            bytes.u64_at(at, "d_tag")?
        } else {
            u64::from(bytes.u32_at(at, "d_tag")?)
        };
        let value = if is_64 {
            bytes.u64_at(at + 8, "d_val")?
        } else {
            u64::from(bytes.u32_at(at + 4, "d_val")?)
        };
        tags.push(RawDynamicTag { tag, value });
        if tag == DT_NULL {
            return Ok(tags);
        }
    }
    // ⛔ 移植自上游的硬失败：动态表必须在**声明范围内**以 DT_NULL 收尾。
    // 少读一个 DT_NULL 就意味着后续标签数不可信（也可能是恶意截断）。
    let index = segments
        .iter()
        .position(|s| s.segment_type_value == PT_DYNAMIC)
        .unwrap_or(0);
    Err(ElfError::DynamicWithoutTerminator { index, filesz: size })
}

fn build_linkage(
    data: &[u8],
    tags: &[RawDynamicTag],
    segments: &[ElfSegment],
) -> Result<ElfLinkage, ElfError> {
    // ── PT_INTERP ────────────────────────────────────────────────
    let mut interpreters = Vec::new();
    for segment in segments.iter().filter(|s| s.segment_type_value == PT_INTERP) {
        if segment.file_size == 0 {
            continue;
        }
        let start = segment.file_offset as usize;
        let end = start + segment.file_size as usize;
        let raw = data.get(start..end).ok_or(ElfError::OutOfRange {
            what: "PT_INTERP contents",
            offset: segment.file_offset,
            size: segment.file_size,
            file_len: data.len() as u64,
        })?;
        // 名字到**首个** NUL 为止；其后的填充仍属该段。
        let terminator = raw.iter().position(|b| *b == 0).ok_or(
            ElfError::UnterminatedName {
                what: "PT_INTERP",
                offset: segment.file_offset,
            },
        )?;
        let path = &raw[..terminator];
        interpreters.push(ElfInterpreter {
            display: String::from_utf8_lossy(path).into_owned(),
            raw_bytes_hex: hex_of(path),
            location: ElfRange {
                offset: segment.file_offset,
                bytes: path.len() as u64 + 1,
            },
        });
    }

    // ── DT_NEEDED ────────────────────────────────────────────────
    let mut needed_libraries = Vec::new();
    let mut dynamic_string_table = None;
    let needed_tags: Vec<&RawDynamicTag> =
        tags.iter().filter(|t| t.tag == DT_NEEDED).collect();
    if !needed_tags.is_empty() {
        // DT_STRTAB / DT_STRSZ 必须唯一：重复即语义不明，不能任选其一。
        let starts: Vec<u64> = tags.iter().filter(|t| t.tag == DT_STRTAB).map(|t| t.value).collect();
        let sizes: Vec<u64> = tags.iter().filter(|t| t.tag == DT_STRSZ).map(|t| t.value).collect();
        if starts.len() != 1 || sizes.len() != 1 {
            return Err(ElfError::DynamicStrtabUnmapped(format!(
                "DT_STRTAB/DT_STRSZ are ambiguous ({} start tag(s), {} size tag(s))",
                starts.len(),
                sizes.len()
            )));
        }
        let strtab_vaddr = starts[0];
        let strtab_size = sizes[0];
        // DT_STRTAB 是**虚拟地址**，必须经 PT_LOAD 映射回文件偏移。
        let mut candidates: Vec<u64> = Vec::new();
        for segment in segments.iter().filter(|s| s.segment_type_value == PT_LOAD) {
            let start = segment.virtual_address;
            let end = segment
                .virtual_address
                .checked_add(segment.file_size)
                .ok_or(ElfError::Overflow {
                    what: "PT_LOAD virtual range",
                })?;
            if strtab_vaddr >= start && strtab_vaddr.checked_add(strtab_size).is_some_and(|hi| hi <= end)
            {
                candidates.push(
                    segment.file_offset + (strtab_vaddr - segment.virtual_address),
                );
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        if candidates.len() != 1 {
            return Err(ElfError::DynamicStrtabUnmapped(format!(
                "DT_STRTAB 0x{strtab_vaddr:x} maps to {} candidate file offset(s)",
                candidates.len()
            )));
        }
        let table_offset = candidates[0];
        if !range_ok(table_offset, strtab_size, data.len() as u64) {
            return Err(ElfError::OutOfRange {
                what: "dynamic string table",
                offset: table_offset,
                size: strtab_size,
                file_len: data.len() as u64,
            });
        }
        dynamic_string_table = Some(ElfRange {
            offset: table_offset,
            bytes: strtab_size,
        });
        for tag in needed_tags {
            let offset = u32::try_from(tag.value).map_err(|_| ElfError::OutOfRange {
                what: "DT_NEEDED offset",
                offset: tag.value,
                size: 8,
                file_len: data.len() as u64,
            })?;
            needed_libraries.push(resolve_name(
                data,
                "DT_NEEDED",
                table_offset,
                strtab_size,
                offset,
            )?);
        }
    }

    Ok(ElfLinkage {
        needed_libraries,
        interpreters,
        dynamic_string_table,
        runtime_library_paths: None,
    })
}

// ─────────────────────────────── 语义判定 ───────────────────────────────

/// `st_value` 的语义。
///
/// ⛔ 顺序与上游一致，逐条保留（改顺序会改变分类结果）：
/// `STT_FILE` 优先于一切，其次是 `SHN_UNDEF/COMMON/ABS`，
/// 然后才是「索引是否可解」，最后才轮到镜像类型与 `STT_TLS`。
fn symbol_value_meaning(
    raw: &RawSymbol,
    is_rel: bool,
    section_count: usize,
    sections: &[RawSectionHeader],
) -> &'static str {
    if raw.symbol_type() == STT_FILE {
        return "no_address";
    }
    let index = u32::from(raw.section_index);
    if index == SHN_UNDEF {
        return "undefined";
    }
    if index == SHN_COMMON {
        return "alignment";
    }
    if index == SHN_ABS {
        return "absolute_value";
    }
    // 保留区（含 SHN_XINDEX）**不解析**为真实节索引 —— 上游明确保留此项未知。
    let usable = index != SHN_UNDEF && index < SHN_LORESERVE && (index as usize) < section_count;
    if !usable {
        return "unknown_section_index";
    }
    if sections[index as usize].section_type == SHT_NULL {
        return "unknown_section_index";
    }
    if is_rel {
        return "section_offset";
    }
    if raw.symbol_type() == STT_TLS {
        return "tls_offset";
    }
    "linked_virtual_address"
}

/// 重定位目标语义。
fn relocation_target(
    is_rel: bool,
    section_index: u32,
    offset: u64,
    sections: &[RawSectionHeader],
) -> ElfRelocationTarget {
    if !is_rel {
        return ElfRelocationTarget::LinkedVirtualAddress { address: offset };
    }
    let section_is_null = sections
        .get(section_index as usize)
        .is_none_or(|s| s.section_type == SHT_NULL);
    if section_index == 0 || section_is_null {
        return ElfRelocationTarget::UnknownSection {
            reported_section_index: section_index,
            offset,
            unknown_reason: if section_index == 0 {
                "undefined-section-reference"
            } else {
                "inactive-section-header"
            },
        };
    }
    ElfRelocationTarget::SectionOffset {
        section_index,
        offset,
    }
}

/// `SHT_RELR` 解码结果。
///
/// ⛔ `peak_retained` 是本类型存在的**全部理由**：一个 64 位编码字最多展开成 64 个偏移，
/// 故「限编码字数」根本不等于「限产出」—— 40 万字可展开成 2560 万个 `u64`
/// （约 205 MB），是输入体积的 64 倍。若先全量展开再 `truncate`，峰值内存在
/// 截断前就已分配完毕，预算形同虚设。
///
/// 记录 `peak_retained`（解码过程中保留缓冲的**高水位**）让这条内存契约成为
/// 外部可观测量 ⇒ 若实现退化成「先全量展开再截断」，高水位是 256 万而非 1000。
///
/// ⛔ 判据**不能**取最终 `offsets.len()`：截断之后两种实现都是 1000，
/// 只有高水位能区分 —— 只断言 `len()` 的测试在最危险的回归面前仍会全绿。
#[derive(Debug, Clone)]
struct RelrDecode {
    /// 保留的偏移（长度恒 `≤ max_out`）。
    offsets: Vec<u64>,
    /// 是否因触顶而丢弃过偏移（驱动 `ElfTruncation::packed_relocations`）。
    truncated: bool,
    /// 保留缓冲的峰值长度 —— 必须恒 `≤ max_out`。
    peak_retained: usize,
}

/// 解码 `SHT_RELR` 打包相对重定位。
///
/// 算法同 glibc `elf_machine_rela_relative`：`RELR` 是位图压缩，
/// 每个非零字先跳 `word * width`，再逐个吐出被置位的相邻地址。
fn decode_relr(encoded: &[u64], width: u64, max_out: usize) -> RelrDecode {
    let mut offsets: Vec<u64> = Vec::new();
    let mut truncated = false;
    let mut peak_retained = 0usize;
    let mut where_ = 0u64;
    // 高水位必须**在循环内**采样：循环外读 `offsets.len()` 拿到的只是截断后的
    // 最终长度，对「先展开后截断」的实现同样是 1000 —— 那就又变成空洞判据了。
    let mut keep = |offsets: &mut Vec<u64>, where_: u64, peak: &mut usize| {
        if offsets.len() < max_out {
            offsets.push(where_);
        } else {
            truncated = true;
        }
        if offsets.len() > *peak {
            *peak = offsets.len();
        }
    };
    for raw in encoded {
        if *raw == 0 {
            continue;
        }
        let mut entry = *raw;
        where_ = where_.saturating_add(entry.saturating_mul(width));
        keep(&mut offsets, where_, &mut peak_retained);
        entry >>= 1;
        while entry != 0 {
            where_ = where_.saturating_add(width);
            keep(&mut offsets, where_, &mut peak_retained);
            entry >>= 1;
        }
    }
    RelrDecode {
        offsets,
        truncated,
        peak_retained,
    }
}

fn infer_mitigations(
    e_type: u16,
    e_machine: u16,
    segments: &[ElfSegment],
    tags: &[RawDynamicTag],
    symbols: &[ElfSymbol],
) -> ElfMitigations {
    // PIE：ET_DYN 即位置无关。ET_REL 是可重定位目标，ET_EXEC 不是。
    let position_independent = match e_type {
        3 => Some(true),
        2 => Some(false),
        _ => None,
    };

    // NX 与可执行栈是**两个独立**指标：没有 PT_GNU_STACK 时两者都是未知，
    // 不能由「没看到可执行栈」推出「NX 开启」。
    let gnu_stack = segments
        .iter()
        .find(|s| s.segment_type_value == PT_GNU_STACK);
    let (nx, execstack) = match gnu_stack {
        Some(s) => {
            let executable = s.flags & PF_X != 0;
            (
                if executable { "disabled" } else { "enabled" },
                if executable { "enabled" } else { "disabled" },
            )
        }
        None => ("unknown", "unknown"),
    };

    // canary：查找 `__stack_chk_fail`。**找不到不等于没有保护**。
    let canary = if symbols
        .iter()
        .any(|s| s.name.display == "__stack_chk_fail")
    {
        "symbol_present"
    } else {
        "not_observed"
    };

    // RELRO：PT_GNU_RELRO 存在是前提；配合 bind-now 标志才是 full。
    let relro = if !segments
        .iter()
        .any(|s| s.segment_type_value == PT_GNU_RELRO)
    {
        "none"
    } else {
        let bind_now = tags.iter().any(|t| {
            t.tag == DT_BIND_NOW
                || (t.tag == DT_FLAGS && t.value & DF_BIND_NOW != 0)
                || (t.tag == DT_FLAGS_1 && t.value & DF_1_NOW != 0)
        });
        if bind_now { "full" } else { "partial" }
    };

    let _ = e_machine;
    ElfMitigations {
        evidence_kind: "inferred",
        position_independent,
        nx_indicator: nx,
        executable_stack_indicator: execstack,
        stack_canary_indicator: canary,
        relro,
    }
}

/// 便捷入口：使用默认解析预算。
pub fn parse_default(data: &[u8]) -> Result<ElfLayout, ElfError> {
    parse(data, &ElfParseLimits::default())
}

#[cfg(test)]
#[path = "nt_elf_layout_tests.rs"]
mod tests;

impl fmt::Display for ElfLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "ELF {} · {}-endian · {} · {} · {} sections",
            self.class,
            self.byte_order,
            self.image_type,
            self.machine,
            self.sections.len()
        )?;
        writeln!(
            f,
            "  entry        0x{:x} ({})",
            self.entry_point.reported_value, self.entry_point.meaning
        )?;
        writeln!(
            f,
            "  sections     {} (table at 0x{:x}, entry_size {})",
            self.sections.len(),
            self.section_header_table.file_offset,
            self.section_header_table.entry_size
        )?;
        writeln!(
            f,
            "  segments     {} (table at 0x{:x}, entry_size {})",
            self.segments.len(),
            self.program_header_table.file_offset,
            self.program_header_table.entry_size
        )?;
        writeln!(
            f,
            "  symbols      {} · relocations {} · RELR tables {}",
            self.symbols.len(),
            self.relocations.len(),
            self.packed_relative_relocations.len()
        )?;
        writeln!(
            f,
            "  mitigations  pie={:?} nx={} execstack={} canary={} relro={}",
            self.mitigations.position_independent,
            self.mitigations.nx_indicator,
            self.mitigations.executable_stack_indicator,
            self.mitigations.stack_canary_indicator,
            self.mitigations.relro
        )?;
        // ⛔ 本解析器不做重定位 ⇒ 运行时加载基址恒为未知，不给「基址 = 0」这类默认值。
        writeln!(
            f,
            "  load base    {}",
            match self.runtime_load_base {
                Some(base) => format!("0x{base:x}"),
                None => "unknown (link-time addresses only)".to_string(),
            }
        )?;
        Ok(())
    }
}