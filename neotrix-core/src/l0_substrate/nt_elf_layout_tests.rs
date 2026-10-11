//! `nt_elf_layout` 的构造式测试 —— 全部从**字节**手工搭建 ELF，
//! 不依赖系统上的任何二进制文件。
//!
//! ⛔ 为什么手工构造而不是读 `/bin/ls`：
//! ① 本机是 macOS，`/bin/ls` 是 **Mach-O 不是 ELF**（实测 `file` 输出确认），
//!    拿它当夹具会让测试根本跑不到 ELF 代码路径；
//! ② 即便在 Linux 上，发行版之间的 `ls` 内容每次都不同 ⇒ 断言不稳定；
//! ③ **畸形输入才是本解析器的主要风险面**，而真实二进制永远不畸形
//!    ⇒ 畸形用例**只能**手工构造。
//!
//! 真实 ELF 的端到端验证走 `neotrix elf <path>` CLI 作用于交叉编译出的
//! Linux 目标文件，见 `docs/architecture/ABSORPTION-rea-elf-2026-10-10.md`。
//!
//! 每个夹具都带 `assert_eq!` 锁定布局偏移：布局算错时**夹具自身**先失败，
//! 不会伪装成解析器的行为差异（这是本仓 R-GRAN-3「自研判据首版不可采信」的
//! 直接对策：夹具的字节布局本身要被断言保护）。

use super::*;

// ─────────────────────────── 字节写入辅助 ───────────────────────────

fn u16le(v: u16) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}
fn u32le(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}
fn u64le(v: u64) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}
fn i64le(v: i64) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}
fn u16be(v: u16) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}
fn u32be(v: u32) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}
fn u32to(v: u32, big: bool) -> Vec<u8> {
    if big { u32be(v) } else { u32le(v) }
}
fn u16to(v: u16, big: bool) -> Vec<u8> {
    if big { u16be(v) } else { u16le(v) }
}
fn pad_to(n: usize, mut data: Vec<u8>) -> Vec<u8> {
    assert!(
        data.len() <= n,
        "填充目标 0x{n:x} 小于当前长度 0x{:x}（夹具布局算错了）",
        data.len()
    );
    while data.len() < n {
        data.push(0);
    }
    data
}

// ─────────────────────────── ELF64 结构编码 ───────────────────────────

/// `Elf64_Shdr`（64 字节，字段序同规范）。
#[allow(clippy::too_many_arguments)]
fn shdr64(
    name: u32,
    kind: u32,
    flags: u64,
    addr: u64,
    offset: u64,
    size: u64,
    link: u32,
    info: u32,
    align: u64,
    entsize: u64,
) -> Vec<u8> {
    let mut v = Vec::with_capacity(64);
    v.extend(u32le(name));
    v.extend(u32le(kind));
    v.extend(u64le(flags));
    v.extend(u64le(addr));
    v.extend(u64le(offset));
    v.extend(u64le(size));
    v.extend(u32le(link));
    v.extend(u32le(info));
    v.extend(u64le(align));
    v.extend(u64le(entsize));
    assert_eq!(v.len(), 64, "Elf64_Shdr 必须是 64 字节");
    v
}

/// `Elf64_Phdr`（56 字节）。
fn phdr64(kind: u32, flags: u32, offset: u64, vaddr: u64, filesz: u64, memsz: u64, align: u64) -> Vec<u8> {
    let mut v = Vec::with_capacity(56);
    v.extend(u32le(kind));
    v.extend(u32le(flags));
    v.extend(u64le(offset));
    v.extend(u64le(vaddr));
    v.extend(u64le(vaddr)); // p_paddr：夹具里令其等于 p_vaddr
    v.extend(u64le(filesz));
    v.extend(u64le(memsz));
    v.extend(u64le(align));
    assert_eq!(v.len(), 56, "Elf64_Phdr 必须是 56 字节");
    v
}

/// `Elf64_Sym`（24 字节）。
fn sym64(name: u32, info: u8, other: u8, shndx: u16, value: u64, size: u64) -> Vec<u8> {
    let mut v = Vec::with_capacity(24);
    v.extend(u32le(name));
    v.push(info);
    v.push(other);
    v.extend(u16le(shndx));
    v.extend(u64le(value));
    v.extend(u64le(size));
    assert_eq!(v.len(), 24, "Elf64_Sym 必须是 24 字节");
    v
}

/// `Elf64_Rela`（24 字节）。
fn rela64(offset: u64, sym: u32, kind: u32, addend: i64) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend(u64le(offset));
    v.extend(u64le((u64::from(sym) << 32) | u64::from(kind)));
    v.extend(i64le(addend));
    v
}

/// `Elf64_Rel`（16 字节，无显式加数）。
fn rel64(offset: u64, sym: u32, kind: u32) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend(u64le(offset));
    v.extend(u64le((u64::from(sym) << 32) | u64::from(kind)));
    v
}

fn limits() -> ElfParseLimits {
    ElfParseLimits::default()
}

fn parse_ok(bytes: &[u8]) -> ElfLayout {
    parse_with(bytes, &limits())
}

/// 以自定义预算解析；失败即测试失败（测试里的 `panic!` 是断言手段，
/// 与生产代码「对不可信数据禁 panic」的契约不冲突）。
fn parse_with(bytes: &[u8], budget: &ElfParseLimits) -> ElfLayout {
    match parse(bytes, budget) {
        Ok(layout) => layout,
        Err(error) => panic!("期望解析成功，实际失败：{error}"),
    }
}

// ─────────────────────── 夹具 1：完整 ELF64 LE 可执行文件 ───────────────────────
//
// 布局（每处偏移都有 assert 锁定）：
// ```text
// 0x0000  ELF64 头                      64 B
// 0x0040  .text        SHT_PROGBITS     16 B
// 0x0050  .shstrtab    SHT_STRTAB       33 B
// 0x0090  .strtab      SHT_STRTAB       25 B
// 0x00b0  .symtab      SHT_SYMTAB       24 B × n
// 0x0100  程序头表                      56 B × 3
//   (随后)  节头表                      64 B × 5
// ```

const F_TEXT_OFF: u64 = 0x40;
const F_SHSTRTAB_OFF: u64 = 0x50;
const F_STRTAB_OFF: u64 = 0x90;
const F_SYMTAB_OFF: u64 = 0xb0;
const F_PHDRS_OFF: u64 = 0x100;
const F_SHDRS_OFF: u64 = F_PHDRS_OFF + 56 * 3;
const F_SHNUM: u64 = 5;
const F_SHSTRTAB_LEN: u64 = 33;
const F_STRTAB_LEN: u64 = 25;

/// 构造夹具 1。`entry` 为入口值；`with_canary` 追加一个 undefined 的 canary 符号。
fn elf64_exec(entry: u64, with_canary: bool) -> Vec<u8> {
    let shstr: &[u8] = b"\0.text\0.shstrtab\0.strtab\0.symtab\0";
    assert_eq!(shstr.len() as u64, F_SHSTRTAB_LEN, "节名表长度与常量不符");

    let strtab: &[u8] = b"\0_start\0__stack_chk_fail\0";
    assert_eq!(strtab.len() as u64, F_STRTAB_LEN, "符号名表长度与常量不符");

    let mut symbols = Vec::new();
    symbols.extend(sym64(0, 0, 0, 0, 0, 0)); // 索引 0：全零项
    symbols.extend(sym64(1, 0x12, 0, 1, 0x401000, 0x20)); // GLOBAL FUNC → .text
    if with_canary {
        // "__stack_chk_fail" 在 strtab 里的偏移是 8（"\0" + "_start\0"）。
        symbols.extend(sym64(8, 0x12, 0, 0, 0, 0)); // UNDEF GLOBAL FUNC
    }

    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(ELF_MAGIC);
    bytes.push(ELFCLASS64);
    bytes.push(ELFDATA2LSB);
    bytes.push(EV_CURRENT);
    bytes.push(0); // EI_OSABI
    bytes.push(0); // EI_ABIVERSION
    bytes.extend([0u8; 7]); // EI_PAD
    bytes.extend(u16le(2)); // e_type = ET_EXEC
    bytes.extend(u16le(62)); // e_machine = EM_X86_64
    bytes.extend(u32le(1)); // e_version
    bytes.extend(u64le(entry));
    bytes.extend(u64le(F_PHDRS_OFF)); // e_phoff
    bytes.extend(u64le(F_SHDRS_OFF)); // e_shoff
    bytes.extend(u32le(0)); // e_flags
    bytes.extend(u16le(64)); // e_ehsize
    bytes.extend(u16le(56)); // e_phentsize
    bytes.extend(u16le(3)); // e_phnum
    bytes.extend(u16le(64)); // e_shentsize
    bytes.extend(u16le(F_SHNUM as u16));
    // ⛔ e_shstrndx 必须指向 .shstrtab（本夹具里是**索引 2**，不是 1）：
    // 索引 1 是 .text(PROGBITS)。指错会让解析器正确地拒绝镜像 ——
    // 这正是 `rejects_section_name_table_that_is_not_strtab` 想要的判据。
    bytes.extend(u16le(2)); // e_shstrndx = 2（.shstrtab）
    assert_eq!(bytes.len(), 64, "ELF64 头必须是 64 字节");

    bytes = pad_to(F_TEXT_OFF as usize, bytes);
    bytes.extend([0xc3u8; 16]); // .text：ret 填充
    assert_eq!(bytes.len() as u64, F_SHSTRTAB_OFF);
    bytes.extend(shstr);
    assert_eq!(bytes.len() as u64, F_SHSTRTAB_OFF + F_SHSTRTAB_LEN);

    bytes = pad_to(F_STRTAB_OFF as usize, bytes);
    bytes.extend(strtab);
    assert_eq!(bytes.len() as u64, F_STRTAB_OFF + F_STRTAB_LEN);

    bytes = pad_to(F_SYMTAB_OFF as usize, bytes);
    // ⛔ `symbols` 是**字节**向量，不是条目向量：`symbols.len()` 已是字节数，
    // 再乘 24 会把 sh_size 放大 24 倍（曾因此让符号表尺寸失真到越界）。
    let symbols_bytes = symbols.len() as u64;
    bytes.extend(&symbols);
    assert_eq!(bytes.len() as u64, F_SYMTAB_OFF + symbols_bytes);

    bytes = pad_to(F_PHDRS_OFF as usize, bytes);
    bytes.extend(phdr64(PT_LOAD, PF_R | PF_X, 0, 0x400000, 0x200, 0x200, 0x1000));
    bytes.extend(phdr64(PT_GNU_STACK, PF_R | PF_W, 0, 0, 0, 0, 16));
    bytes.extend(phdr64(PT_GNU_RELRO, PF_R, 0, 0x400000, 0x40, 0x40, 8));
    assert_eq!(bytes.len() as u64, F_SHDRS_OFF);

    bytes.extend(shdr64(0, SHT_NULL, 0, 0, 0, 0, 0, 0, 0, 0));
    bytes.extend(shdr64(
        1, SHT_PROGBITS, 0x6, 0x401000, F_TEXT_OFF, 16, 0, 0, 16, 0,
    ));
    bytes.extend(shdr64(
        7,
        SHT_STRTAB,
        0,
        0,
        F_SHSTRTAB_OFF,
        F_SHSTRTAB_LEN,
        0,
        0,
        1,
        0,
    ));
    bytes.extend(shdr64(
        17, SHT_STRTAB, 0, 0, F_STRTAB_OFF, F_STRTAB_LEN, 0, 0, 1, 0,
    ));
    bytes.extend(shdr64(
        25,
        SHT_SYMTAB,
        0,
        0,
        F_SYMTAB_OFF,
        symbols_bytes,
        3, // sh_link → .strtab（索引 3）
        1,
        8,
        24,
    ));
    bytes = pad_to(F_SHDRS_OFF as usize + 64 * 5 + 64, bytes);
    bytes
}

/// 夹具 1 中各节头的起始偏移（第 n 个节头）。
fn shdr_n(n: usize) -> usize {
    F_SHDRS_OFF as usize + 64 * n
}

// ─────────────────────────── 正常路径 ───────────────────────────

#[test]
fn parses_valid_elf64_little_endian() {
    let layout = parse_ok(&elf64_exec(0x401000, false));

    assert_eq!(layout.format, "elf");
    assert_eq!(layout.class, "elf64");
    assert_eq!(layout.byte_order, "little");
    assert_eq!(layout.image_type, "ET_EXEC");
    assert_eq!(layout.machine, "EM_X86_64");
    assert_eq!(layout.header_version, 1);
    assert_eq!(layout.ident_version, 1);
    assert_eq!(layout.entry_point.reported_value, 0x401000);
    assert_eq!(layout.entry_point.meaning, "linked_virtual_address");
    assert_eq!(layout.sections.len() as u64, F_SHNUM);
    assert_eq!(layout.segments.len(), 3);
    // ⛔ 本解析器不做重定位 ⇒ 运行时加载基址必须是 None，绝不给 0 之类的默认值。
    assert_eq!(layout.runtime_load_base, None);
    assert_eq!(layout.relocation_inventory_completeness, "unknown");
}

#[test]
fn zero_entry_point_is_reported_absent_not_a_zero_address() {
    let layout = parse_ok(&elf64_exec(0, false));
    assert_eq!(
        layout.entry_point.meaning, "absent",
        "入口为 0 应报告 absent，而不是谎称存在一个 0 地址入口"
    );
    assert_eq!(layout.entry_point.reported_value, 0);
}

#[test]
fn section_names_addresses_and_backing_are_decoded() {
    let layout = parse_ok(&elf64_exec(0x401000, false));
    assert_eq!(layout.sections[1].name.display, ".text");
    assert_eq!(layout.sections[1].section_type, "SHT_PROGBITS");
    assert_eq!(layout.sections[1].address, 0x401000);
    assert_eq!(layout.sections[1].file_offset, F_TEXT_OFF);
    assert_eq!(layout.sections[1].file_backing, "file");
    assert_eq!(layout.sections[2].name.display, ".shstrtab");
    assert_eq!(layout.sections[4].name.display, ".symtab");
    // SHT_NULL 不提供文件字节。
    assert_eq!(layout.sections[0].file_backing, "none");
    assert_eq!(layout.sections[0].section_type, "SHT_NULL");
    // 名字区间**含**终止 NUL（".text" 5 + NUL = 6），原始字节**不含** NUL。
    assert_eq!(layout.sections[1].name.location.map(|r| r.bytes), Some(6));
    assert_eq!(
        layout.sections[1].name.raw_bytes_hex.as_deref(),
        Some("2e74657874"),
        "raw bytes 必须保留观测身份，且不含结尾 NUL"
    );
    assert_eq!(layout.sections[1].name.location.map(|r| r.offset), Some(F_SHSTRTAB_OFF + 1));
}

#[test]
fn symbols_and_value_meanings_are_classified() {
    let layout = parse_ok(&elf64_exec(0x401000, false));
    assert_eq!(layout.symbols.len(), 2);
    assert_eq!(layout.symbols[0].name.display, "");
    assert_eq!(layout.symbols[0].value_meaning, "undefined");
    assert_eq!(layout.symbols[1].name.display, "_start");
    assert_eq!(layout.symbols[1].value_meaning, "linked_virtual_address");
    assert_eq!(layout.symbols[1].binding, "STB_GLOBAL");
    assert_eq!(layout.symbols[1].symbol_type, "STT_FUNC");
    assert_eq!(layout.symbols[1].visibility, "STV_DEFAULT");
    assert_eq!(layout.symbols[1].section_index, 1);
    assert_eq!(layout.symbols[1].value, 0x401000);
    // 节上应回报符号计数，且项内偏移单调。
    assert_eq!(layout.sections[4].symbol_count, Some(2));
    assert!(layout.symbols[1].entry_file_offset > layout.symbols[0].entry_file_offset);
}

#[test]
fn duplicate_symbol_names_stay_separate_entries() {
    // ⛔ 重名符号必须保持独立条目（不能按名字去重），
    // 否则「同名符号索引」这一取证维度会丢失。
    let mut bytes = elf64_exec(0x401000, false);
    // 让索引 0 的符号也指向 "_start"（st_name = 1）。
    let name_field = F_SYMTAB_OFF as usize;
    bytes[name_field..name_field + 4].copy_from_slice(&1u32.to_le_bytes());
    let layout = parse_ok(&bytes);
    assert_eq!(layout.symbols.len(), 2, "同名符号不得被合并");
    assert_eq!(layout.symbols[0].name.display, "_start");
    assert_eq!(layout.symbols[1].name.display, "_start");
    // 但表内索引仍各自独立。
    assert_eq!(layout.symbols[0].entry_index, 0);
    assert_eq!(layout.symbols[1].entry_index, 1);
    // 语义仍按各自 st_shndx 分别判定。
    assert_eq!(layout.symbols[0].value_meaning, "undefined");
    assert_eq!(layout.symbols[1].value_meaning, "linked_virtual_address");
}

#[test]
fn mitigations_are_inferred_from_segments_and_symbols() {
    // PT_GNU_STACK 无 PF_X ⇒ NX 开启、可执行栈关闭。
    let layout = parse_ok(&elf64_exec(0x401000, false));
    assert_eq!(layout.mitigations.nx_indicator, "enabled");
    assert_eq!(layout.mitigations.executable_stack_indicator, "disabled");
    assert_eq!(layout.mitigations.position_independent, Some(false));
    assert_eq!(
        layout.mitigations.relro, "partial",
        "有 PT_GNU_RELRO 但无 bind-now ⇒ partial"
    );
    assert_eq!(layout.mitigations.stack_canary_indicator, "not_observed");
    assert_eq!(layout.mitigations.evidence_kind, "inferred");

    let with_canary = parse_ok(&elf64_exec(0x401000, true));
    assert_eq!(with_canary.mitigations.stack_canary_indicator, "symbol_present");
    assert_eq!(with_canary.symbols.len(), 3);
}

#[test]
fn pt_null_segment_reports_no_permissions_but_keeps_payload_numbers() {
    // ⛔ PT_NULL 的 p_flags 未定义 ⇒ 必须报告无权限结论，但负载字段原值仍保留。
    let mut bytes = elf64_exec(0x401000, false);
    let replacement = phdr64(PT_NULL, PF_X, 0, 0xdead0000, 0, 0, 0);
    let at = F_PHDRS_OFF as usize + 56; // 第 2 个段头
    bytes[at..at + 56].copy_from_slice(&replacement);
    let layout = parse_ok(&bytes);
    let null_segment = layout
        .segments
        .iter()
        .find(|s| s.segment_type_value == PT_NULL)
        .expect("PT_NULL 段应当被解析出来");
    assert_eq!(null_segment.permissions, None, "PT_NULL 不得给出权限结论");
    assert_eq!(null_segment.file_backing, "none");
    assert_eq!(
        null_segment.virtual_address, 0xdead0000,
        "PT_NULL 的负载字段原值仍应保留（只是无含义）"
    );
}

#[test]
fn load_segment_permissions_are_decoded_from_p_flags() {
    let layout = parse_ok(&elf64_exec(0x401000, false));
    let load = layout
        .segments
        .iter()
        .find(|s| s.segment_type_value == PT_LOAD)
        .expect("应有 PT_LOAD 段");
    let permissions = load.permissions.expect("PT_LOAD 应有权限结论");
    assert!(permissions.read);
    assert!(permissions.execute);
    assert!(!permissions.write);
}

// ─────────────────────────── 畸形输入（重点）───────────────────────────

#[test]
fn rejects_bad_magic() {
    let mut bytes = elf64_exec(0x401000, false);
    bytes[1] = b'X';
    match parse(&bytes, &limits()) {
        Err(ElfError::BadMagic) => {}
        other => panic!("应当拒绝坏魔数，实际：{other:?}"),
    }
}

#[test]
fn rejects_truncated_input_at_every_prefix_length() {
    // ⛔ 逐字节截断：任何**切进已声明结构**的输入都必须报错，且不得 panic。
    //
    // ⚠️ 判据边界（曾在此写错）：节头表末尾之后是可选的尾部填充，
    // 截断到 744 字节（= 节头表末尾）时镜像**仍然完整合法**。
    // 「每个前缀都必须失败」是过强断言；正确的强断言是
    // 「切进最后一个已声明结构的每个前缀都必须失败」。
    let full = elf64_exec(0x401000, false);
    let last_structure_end = (F_SHDRS_OFF + 64 * 5) as usize;
    assert!(
        full.len() > last_structure_end,
        "夹具应带尾部填充，以覆盖『截断到结构末尾仍合法』这一边界"
    );
    for len in 0..last_structure_end {
        if let Ok(layout) = parse(&full[..len], &limits()) {
            panic!(
                "长度 {len} 的截断输入竟然解析成功（{} 节 / {} 符号）",
                layout.sections.len(),
                layout.symbols.len()
            );
        }
    }
    // 边界与对照组：结构末尾截断应合法，完整输入必须成功 ——
    // 否则上面的循环可能只是「恒失败的空断言」。
    assert!(
        parse(&full[..last_structure_end], &limits()).is_ok(),
        "恰好截断到节头表末尾时镜像仍然完整，应当解析成功"
    );
    assert!(parse(&full, &limits()).is_ok(), "完整输入必须成功");
}

#[test]
fn rejects_empty_and_tiny_inputs() {
    assert!(matches!(parse(&[], &limits()), Err(ElfError::TooSmall { .. })));
    assert!(matches!(
        parse(&[0x7f, b'E'], &limits()),
        Err(ElfError::TooSmall { .. })
    ));
    // 有魔数但不足 e_ident。
    assert!(matches!(
        parse(&ELF_MAGIC, &limits()),
        Err(ElfError::TooSmall { .. })
    ));
}

#[test]
/// 确定性字节变异：全部夹具 + 随机翻字节，**不允许 panic**。
///
/// ⛔ 这是本文件存在意义最强的测试：本解析器处理的是**不可信外部字节**，
/// 而「不可信」的真实含义不是「几种手挑的畸形」，而是「任意字节组合」。
/// 逐个手写畸形用例只能证明「想到的那几种不炸」；只有变异测试才能覆盖
/// 「没想到的那几种」。
///
/// ⛔ 判据是「**不 panic**」而非「必须报错」：合法字节组合当然应当解析成功。
/// 测试里一旦 panic 就会红 —— 这正是我们要的信号。
#[test]
fn arbitrary_byte_mutation_never_panics() {
    // 自带 LCG：不用外部 crate，且**逐次可复现**（失败时能原样重放）。
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = move || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        state >> 33
    };
    let fixtures: Vec<Vec<u8>> = vec![
        elf64_exec(0x401000, true),
        elf32_fixture(false),
        elf32_fixture(true),
        dynamic_fixture(false),
        interp_fixture(),
        reloc_fixture(RelocKind::Rela, 4, 1, -8),
        relr_fixture(),
        sectionless_fixture(),
    ];
    for (index, fixture) in fixtures.iter().enumerate() {
        for round in 0..2_000u32 {
            let mut bytes = fixture.clone();
            let flips = 1 + (next() % 8) as usize;
            for _ in 0..flips {
                let at = (next() as usize) % bytes.len().max(1);
                if at < bytes.len() {
                    bytes[at] ^= (next() % 255 + 1) as u8;
                }
            }
            // 有时也截断，覆盖「头还在、表被砍掉」的形态。
            if next() % 3 == 0 && bytes.len() > 8 {
                bytes.truncate((next() as usize) % bytes.len());
            }
            // 只要求「返回 Ok 或 Err」，panic 即失败。
            let outcome = parse(&bytes, &limits());
            assert!(
                outcome.is_ok() || outcome.is_err(),
                "夹具 {index} 第 {round} 轮变异产生了第三种结局"
            );
        }
    }
}

#[test]
fn rejects_bad_class_data_and_version() {
    let mut class = elf64_exec(0x401000, false);
    class[4] = 7;
    assert!(matches!(parse(&class, &limits()), Err(ElfError::BadClass(7))));

    let mut data = elf64_exec(0x401000, false);
    data[5] = 9;
    assert!(matches!(parse(&data, &limits()), Err(ElfError::BadData(9))));

    let mut version = elf64_exec(0x401000, false);
    version[6] = 2;
    assert!(matches!(
        parse(&version, &limits()),
        Err(ElfError::BadVersion(2))
    ));
}

#[test]
fn rejects_out_of_bounds_section_offset() {
    let mut bytes = elf64_exec(0x401000, false);
    // .text（节 1）的 sh_offset 在节头表内 +24 处（64 位字段）。
    let at = shdr_n(1) + 24;
    let beyond = (bytes.len() as u64 + 4096).to_le_bytes();
    bytes[at..at + 8].copy_from_slice(&beyond);
    match parse(&bytes, &limits()) {
        Err(ElfError::OutOfRange {
            what: "section contents",
            ..
        }) => {}
        other => panic!("越界节内容必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_section_size_that_overflows_the_file() {
    // ⛔ sh_size = u64::MAX：朴素的 `offset + size <= len` 会在 u64 溢出时
    // 回绕成小数而误判为合法 ⇒ 必须用无溢出的 `range_ok`。
    let mut bytes = elf64_exec(0x401000, false);
    let at = shdr_n(1) + 32;
    bytes[at..at + 8].copy_from_slice(&u64::MAX.to_le_bytes());
    match parse(&bytes, &limits()) {
        Err(ElfError::OutOfRange { .. }) => {}
        other => panic!("整数溢出/越界必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_section_table_beyond_end_of_file() {
    let mut bytes = elf64_exec(0x401000, false);
    let beyond = (bytes.len() as u64 + 1).to_le_bytes();
    bytes[40..48].copy_from_slice(&beyond); // e_shoff
    match parse(&bytes, &limits()) {
        Err(ElfError::OutOfRange { .. }) => {}
        other => panic!("越界节头表必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_program_header_table_beyond_end_of_file() {
    let mut bytes = elf64_exec(0x401000, false);
    let beyond = (bytes.len() as u64 + 1).to_le_bytes();
    bytes[32..40].copy_from_slice(&beyond); // e_phoff
    match parse(&bytes, &limits()) {
        Err(ElfError::OutOfRange { .. }) => {}
        other => panic!("越界程序头表必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_undersized_program_header_entry_size() {
    // ⛔ e_phentsize 装不下一个 Elf64_Phdr ⇒ 否则会把相邻表项读成段头，
    // 报告出一堆「看起来合法」但全错的段。
    let mut bytes = elf64_exec(0x401000, false);
    bytes[54..56].copy_from_slice(&8u16.to_le_bytes());
    match parse(&bytes, &limits()) {
        Err(ElfError::EntrySizeTooSmall {
            what: "program header table",
            ..
        }) => {}
        other => panic!("过小的段头条目必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_undersized_symbol_entry_size() {
    let mut bytes = elf64_exec(0x401000, false);
    let at = shdr_n(4) + 56; // sh_entsize
    bytes[at..at + 8].copy_from_slice(&16u64.to_le_bytes()); // < 24
    match parse(&bytes, &limits()) {
        Err(ElfError::EntrySizeTooSmall {
            what: "symbol table",
            ..
        }) => {}
        other => panic!("过小的符号条目必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_symbol_table_linking_to_non_strtab() {
    let mut bytes = elf64_exec(0x401000, false);
    // .symtab 的 sh_link 改指 .text（PROGBITS）。
    let at = shdr_n(4) + 40;
    bytes[at..at + 4].copy_from_slice(&1u32.to_le_bytes());
    match parse(&bytes, &limits()) {
        Err(ElfError::BadLink {
            what: "symbol",
            expected: "SHT_STRTAB",
            ..
        }) => {}
        other => panic!("符号表链接到非字符串表必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_name_offset_outside_declared_string_table() {
    // ⛔ 核心用例：名字偏移越出**声明的字符串表**。
    // 若只校验 `offset + table_size <= file_len`，紧随其后的无关字节
    // 会被读成「名字」——这正是攻击者伪造节名/符号名的入口。
    let mut bytes = elf64_exec(0x401000, false);
    // 把 .symtab 中第 2 个符号的 st_name 改成超出 .strtab 的偏移。
    let at = F_SYMTAB_OFF as usize + 24;
    bytes[at..at + 4].copy_from_slice(&(F_STRTAB_LEN as u32).to_le_bytes());
    match parse(&bytes, &limits()) {
        Err(ElfError::NameOffsetOutOfRange {
            what: "symbol",
            ..
        }) => {}
        other => panic!("越出声明字符串表的名字偏移必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_unterminated_name_in_string_table() {
    // 把 .shstrtab 最后一个字节从 NUL 换成非 NUL ⇒ 表内无终止符。
    let mut bytes = elf64_exec(0x401000, false);
    let last = F_SHSTRTAB_OFF as usize + F_SHSTRTAB_LEN as usize - 1;
    bytes[last] = b'Z';
    match parse(&bytes, &limits()) {
        Err(ElfError::UnterminatedName { what: "section", .. }) => {}
        other => panic!("无终止符的名字必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_section_name_table_that_is_not_strtab() {
    // e_shstrndx = 1，而节 1 是 .text（PROGBITS）⇒ 节名表不是字符串表。
    let mut bytes = elf64_exec(0x401000, false);
    bytes[62..64].copy_from_slice(&1u16.to_le_bytes());
    match parse(&bytes, &limits()) {
        Err(ElfError::SectionNameTableNotStrtab { index: 1 }) => {}
        other => panic!("节名表非 STRTAB 必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_section_name_index_out_of_range() {
    let mut bytes = elf64_exec(0x401000, false);
    bytes[62..64].copy_from_slice(&99u16.to_le_bytes());
    match parse(&bytes, &limits()) {
        Err(ElfError::IndexOutOfRange {
            what: "section-name table",
            ..
        }) => {}
        other => panic!("越界节名表索引必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_reserved_section_name_index() {
    // ⛔ 0xff00..=0xfffe 是保留区，不能直接当节索引用。
    let mut bytes = elf64_exec(0x401000, false);
    bytes[62..64].copy_from_slice(&0xff00u16.to_le_bytes());
    match parse(&bytes, &limits()) {
        Err(ElfError::ReservedSectionNameIndex { .. }) => {}
        other => panic!("保留区节名索引必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_load_segment_with_memsz_below_filesz() {
    // ⚠️ p_filesz 必须**仍在文件内**，否则先触发的���越界检查会盖住本判据
    //（这正是本仓 LESSONS「先证伪再下结论」的翻版：要看的是目标错误，不是任意错误）。
    let mut bytes = elf64_exec(0x401000, false);
    let at = F_PHDRS_OFF as usize;
    bytes[at + 32..at + 40].copy_from_slice(&0x200u64.to_le_bytes()); // p_filesz（合法）
    bytes[at + 40..at + 48].copy_from_slice(&0x100u64.to_le_bytes()); // p_memsz（更小）
    match parse(&bytes, &limits()) {
        Err(ElfError::LoadSegmentSizeMismatch {
            memsz: 0x100,
            filesz: 0x200,
            ..
        }) => {}
        other => panic!("memsz < filesz 必须被拒绝，实际：{other:?}"),
    }
}

// ─────────────────────── 动态段 / 解释器 / 重定位 ───────────────────────

#[test]
fn dynamic_segment_without_dt_null_is_rejected_and_with_it_succeeds() {
    // ⛔ 动态表必须在**声明范围内**以 DT_NULL 收尾；否则标签数不可信
    // （也可能是攻击者截断后诱导我们继续读）。
    let bytes = dynamic_fixture(true);
    match parse(&bytes, &limits()) {
        Err(ElfError::DynamicWithoutTerminator { .. }) => {}
        other => panic!("无 DT_NULL 的动态段必须被拒绝，实际：{other:?}"),
    }

    // 对照组：补上 DT_NULL 后必须成功，且解析出依赖名与原始字节。
    let layout = parse_ok(&dynamic_fixture(false));
    assert_eq!(layout.linkage.needed_libraries.len(), 1);
    assert_eq!(layout.linkage.needed_libraries[0].display, "libc.so.6");
    assert_eq!(
        layout.linkage.needed_libraries[0].raw_bytes_hex.as_deref(),
        Some("6c6962632e736f2e36"),
        "DT_NEEDED 的原始字节必须保留观测身份"
    );
    assert!(layout.linkage.dynamic_string_table.is_some());
}

#[test]
fn interpreter_path_stops_at_first_nul() {
    let layout = parse_ok(&interp_fixture());
    assert_eq!(layout.linkage.interpreters.len(), 1);
    assert_eq!(
        layout.linkage.interpreters[0].display, "/lib64/ld-linux-x86-64.so.2",
        "PT_INTERP 必须到首个 NUL 为止；其后的段内填充不得并入路径"
    );
    assert_eq!(
        layout.linkage.interpreters[0].location.bytes,
        "/lib64/ld-linux-x86-64.so.2".len() as u64 + 1
    );
}

#[test]
fn rejects_unterminated_interpreter_path() {
    let mut bytes = interp_fixture();
    // 段内 32 字节全部填成非 NUL ⇒ 路径无终止符。
    let start = interp_offset() as usize;
    for slot in bytes[start..start + 32].iter_mut() {
        *slot = b'A';
    }
    match parse(&bytes, &limits()) {
        Err(ElfError::UnterminatedName { what: "PT_INTERP", .. }) => {}
        other => panic!("无终止符的 PT_INTERP 必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn rejects_relocation_referencing_absent_symbol() {
    // 符号表只有 2 项，重定位却引用第 3 项。
    let bytes = reloc_fixture(RelocKind::Rela, 2, 3, -8);
    match parse(&bytes, &limits()) {
        Err(ElfError::RelocationSymbolOutOfRange {
            symbol: 3,
            count: 2,
            ..
        }) => {}
        other => panic!("越界符号引用的重定位必须被拒绝，实际：{other:?}"),
    }
}

#[test]
fn relocation_symbol_index_zero_means_zero_symbol_value_without_table_lookup() {
    // sh_link = 0（未链接符号表）时，符号索引 0 仍合法。
    let bytes = reloc_fixture(RelocKind::Rel, 0, 0, 0);
    let layout = parse_ok(&bytes);
    assert_eq!(layout.relocations.len(), 1);
    assert_eq!(layout.relocations[0].symbol_index, 0);
    assert_eq!(layout.relocations[0].symbol_table_index, 0);
    assert_eq!(
        layout.relocations[0].symbol_reference_meaning, "zero_symbol_value",
        "索引 0 表示零符号值且不查表，语义不同于「引用表项 0」"
    );
    assert_eq!(layout.relocations[0].addend, None, "SHT_REL 无显式加数");
}

#[test]
fn rela_addend_is_reported_including_negative_values() {
    let layout = parse_ok(&reloc_fixture(RelocKind::Rela, 2, 1, -4096));
    assert_eq!(layout.relocations.len(), 1);
    assert_eq!(
        layout.relocations[0].addend,
        Some(-4096),
        "SHT_RELA 的加数必须原样报告，含负值"
    );
}

#[test]
fn et_rel_relocation_targets_are_never_linked_virtual_addresses() {
    // ⛔ ET_REL 里 r_offset 是**节内偏移**；若报成链接期虚拟地址即语义错误。
    let layout = parse_ok(&reloc_fixture(RelocKind::Rela, 2, 1, -8));
    assert_eq!(layout.image_type, "ET_REL");
    assert_eq!(layout.entry_point.meaning, "not_applicable");
    match &layout.relocations[0].target {
        ElfRelocationTarget::SectionOffset { section_index, .. } => {
            assert_eq!(*section_index, 2, "sh_info 指向 .text（索引 2）");
        }
        other => panic!("ET_REL 的重定位目标必须是节内偏移：{other:?}"),
    }
}

#[test]
fn et_exec_relocation_targets_are_linked_virtual_addresses() {
    // 同样的 r_offset 数值，在 ET_EXEC 下含义不同 ⇒ 分支确实被区分。
    let layout = parse_ok(&elf64_exec(0x401000, false));
    assert_eq!(layout.entry_point.meaning, "linked_virtual_address");
    assert!(
        layout.relocations.is_empty(),
        "夹具 1 不含重定位节，此处只断言 ET_EXEC 的入口语义分支"
    );
}

// ─────────────────────────── RELR 打包相对重定位 ───────────────────────────

#[test]
fn relr_packed_offsets_are_decoded_per_glibc_algorithm() {
    // 逐位对照 glibc `elf_machine_rela_relative` 的累加语义：
    // `where` 是**跨条目累加**的，不是每条目从 0 起算 —— 后者是最易写错的地方。
    assert_eq!(decode_relr(&[1], 64, 4096).offsets, vec![64]);
    assert_eq!(decode_relr(&[1, 0, 2], 64, 4096).offsets, vec![64, 192, 256]);
    assert_eq!(decode_relr(&[3], 64, 4096).offsets, vec![192, 256]);
    assert!(decode_relr(&[0, 0], 64, 4096).offsets.is_empty());
    assert!(decode_relr(&[], 64, 4096).offsets.is_empty());
    // 32 位宽度同样成立。
    assert_eq!(decode_relr(&[1], 32, 4096).offsets, vec![32]);
}

#[test]
fn relr_decode_does_not_wrap_on_max_word() {
    // ⛔ u64::MAX * 64 用普通算术会回绕成小数/0 ⇒ 必须 saturating。
    let decoded = decode_relr(&[u64::MAX], 64, 4096);
    assert_eq!(decoded.offsets.len(), 64, "每个置位都应产出一个偏移");
    assert_eq!(decoded.offsets[0], u64::MAX, "首个偏移必须饱和到 u64::MAX 而不是回绕");
    assert!(
        decoded.offsets.windows(2).all(|w| w[1] >= w[0]),
        "偏移必须单调不减（回绕会让它变小）"
    );
    assert!(!decoded.truncated, "64 个偏移远未触及 4096 的上限");
}

#[test]
fn relr_decode_is_bounded_during_decoding_not_after() {
    // ⛔ 回归防线：一个编码字展开 64 个偏移，故「限字数」不等于「限产出」。
    // 若实现退化成「先全量展开再 truncate」，峰值内存在截断**之前**就分配完了
    // （4 万字 × 64 = 256 万偏移 ≈ 20 MB，而输入只有 320 KB ⇒ 64 倍放大）。
    //
    // ⛔ 判据取**循环内采样的高水位** `peak_retained`，而非最终 `offsets.len()`：
    // 截断之后两者**都是** 1000，只有高水位能区分「边解边限」与「先展开后截断」。
    // 只断言 `len()` 的版本在本实现退化后仍然全绿 —— 那是空洞判据。
    let words = vec![u64::MAX; 40_000];
    let decoded = decode_relr(&words, 64, 1_000);
    assert_eq!(decoded.offsets.len(), 1_000, "保留的偏移必须被 max_out 硬性限制");
    assert!(
        decoded.peak_retained <= 1_000,
        "保留缓冲的高水位必须恒 ≤ max_out（实测 {} ⇒ 先展开后截断，40 万字 × 64 = 256 万）",
        decoded.peak_retained
    );
    assert!(decoded.truncated, "触及上限必须显式上报，不得静默截断");
}

#[test]
fn relr_table_is_reported_as_derived_evidence() {
    let layout = parse_ok(&relr_fixture());
    assert_eq!(layout.packed_relative_relocations.len(), 1);
    let packed = &layout.packed_relative_relocations[0];
    assert_eq!(packed.evidence_kind, "derived");
    assert_eq!(packed.decoded_offsets, vec![64, 192, 256]);
    assert_eq!(packed.encoded_word_count, 3);
    assert!(layout
        .limitations
        .iter()
        .any(|l| l.contains("DERIVED")));
}

#[test]
fn relr_budget_exhaustion_is_recorded_in_truncation_never_silently_dropped() {
    // ⛔ 回归防线：单字 `u64::MAX` 展开成 64 个偏移（1 个编码字 → 64 个产出）。
    // 预算设成 10 ⇒ 只保留 10 个，且**必须**在报告里记账。
    //
    // ⛔ 只断言 `decoded_offsets.len() == 10` 是**空洞**判据 ——「先展开后截断」也给出 10。
    // 真正的判据是 `truncation.packed_relocations`：它把「清单不完整」写进报告，
    // 否则一个只列了 10 条的清单看起来就像「该表本来就只有 10 条重定位」。
    let bytes = relr_fixture_words(&[u64::MAX]);
    let layout = parse_with(
        &bytes,
        &ElfParseLimits {
            max_packed_relocations: 10,
            ..limits()
        },
    );
    assert_eq!(layout.packed_relative_relocations.len(), 1);
    assert_eq!(layout.packed_relative_relocations[0].decoded_offsets.len(), 10);
    assert!(
        layout.truncation.packed_relocations,
        "RELR 产出触及预算时必须在 truncation 中显式记账"
    );
    assert!(
        layout.limitations.iter().any(|l| l.contains("INCOMPLETE")),
        "预算触顶必须进入 limitations（清单不完整），不得静默"
    );
}

// ─────────────────────────── ELF32 与大端 ───────────────────────────

#[test]
fn parses_valid_elf32_little_endian() {
    let layout = parse_ok(&elf32_fixture(false));
    assert_eq!(layout.class, "elf32");
    assert_eq!(layout.byte_order, "little");
    assert_eq!(layout.image_type, "ET_DYN");
    assert_eq!(layout.machine, "EM_386");
    assert_eq!(layout.entry_point.reported_value, 0x8048000);
    assert_eq!(layout.sections.len(), 5);
    assert_eq!(layout.segments.len(), 1);
    assert_eq!(layout.symbols.len(), 1);
    assert_eq!(layout.symbols[0].name.display, "_start");
    assert_eq!(layout.symbols[0].binding, "STB_GLOBAL");
    assert_eq!(layout.symbols[0].value, 0x8048123);
    // ELF32 的 p_memsz/p_filesz 只有 4 字节，读数必须正确。
    assert_eq!(layout.segments[0].file_size, 0x80);
    assert_eq!(layout.segments[0].memory_size, 0x100);
    assert_eq!(layout.segments[0].virtual_address, 0x8048000);
}

#[test]
fn parses_big_endian_elf32() {
    // ⛔ EI_DATA == ELFDATA2MSB 必须真正走大端解码路径，
    // 否则小端解析器会把 0x00008048 读成 0x48800000 却「看起来成功」。
    let layout = parse_ok(&elf32_fixture(true));
    assert_eq!(layout.byte_order, "big");
    assert_eq!(layout.image_type, "ET_DYN");
    assert_eq!(layout.machine, "EM_386");
    assert_eq!(layout.entry_point.reported_value, 0x8048000);
    assert_eq!(layout.sections.len(), 5);
    assert_eq!(layout.symbols[0].name.display, "_start");
    assert_eq!(layout.symbols[0].value, 0x8048123);
    assert_eq!(layout.segments[0].virtual_address, 0x8048000);
}

#[test]
fn big_endian_is_not_decoded_as_little_endian() {
    // 同一组字节分别按两种字节序构造 ⇒ 读数必须一致；
    // 再把 LE 夹具的 EI_DATA 翻成 MSB ⇒ 解析必须失败或读数不同，
    // 绝不能两边给出同一个（错误的）结果。
    let le = parse_ok(&elf32_fixture(false));
    let be = parse_ok(&elf32_fixture(true));
    assert_eq!(le.entry_point.reported_value, be.entry_point.reported_value);

    let mut corrupted = elf32_fixture(false);
    corrupted[5] = ELFDATA2MSB;
    match parse(&corrupted, &limits()) {
        Err(_) => {}
        Ok(weird) => {
            assert_ne!(
                le.entry_point.reported_value,
                weird.entry_point.reported_value,
                "仅翻转 EI_DATA 不得产生相同的入口值（大端路径疑似未生效）"
            );
        }
    }
}

#[test]
fn elf32_truncation_is_also_rejected() {
    let full = elf32_fixture(false);
    for len in [0usize, 16, 51, 52, 90, 120] {
        assert!(
            parse(&full[..len.min(full.len())], &limits()).is_err(),
            "ELF32 长度 {len} 的截断输入必须被拒绝"
        );
    }
    assert!(parse(&full, &limits()).is_ok());
}

// ─────────────────────────── 预算与未知项 ───────────────────────────

#[test]
fn budget_truncation_is_reported_never_silent() {
    let full = elf64_exec(0x401000, false);
    let tight = ElfParseLimits {
        max_sections: 2,
        ..ElfParseLimits::default()
    };
    let layout = parse(&full, &tight).unwrap_or_else(|e| panic!("截断不应报错：{e}"));
    assert!(layout.truncation.sections, "节表截断必须被显式记录");
    assert_eq!(layout.sections.len(), 2);
    assert!(
        layout.limitations.iter().any(|l| l.contains("parse budget")),
        "截断必须在 limitations 中显式声明"
    );
}

#[test]
fn symbol_budget_truncation_is_reported() {
    let full = elf64_exec(0x401000, true); // 3 个符号
    let tight = ElfParseLimits {
        max_symbols: 1,
        ..ElfParseLimits::default()
    };
    let layout = parse(&full, &tight).unwrap_or_else(|e| panic!("截断不应报错：{e}"));
    assert!(layout.truncation.symbols);
    assert_eq!(layout.symbols.len(), 1);
}

#[test]
fn sectionless_object_reports_names_as_unknown_not_guessed() {
    // ⛔ 承接自上游的一个真实缺陷修复：e_shstrndx == 0（SHN_UNDEF）时，
    // 不得拿第 0 号节（恒为 SHT_NULL）的 sh_offset 去读字符串，
    // 否则紧随其后的无关字节会被变成「节名」。
    let layout = parse_ok(&sectionless_fixture());
    assert_eq!(layout.sections.len(), 2);
    for section in &layout.sections {
        assert_eq!(section.name.display, "", "无节名表时不得臆造节名");
        assert!(section.name.unknown_reason.is_some());
        assert_eq!(section.name.raw_bytes_hex, None);
        assert_eq!(section.name.location, None);
    }
    assert!(layout
        .limitations
        .iter()
        .any(|l| l.contains("SHN_UNDEF")));
}

#[test]
fn missing_gnu_stack_leaves_nx_unknown_not_disabled() {
    // ⛔ NX 与可执行栈是两个独立指标；没有 PT_GNU_STACK 时**两者都是未知**，
    // 不能由「没看到可执行栈」推出「NX 开启」。
    let mut bytes = elf64_exec(0x401000, false);
    let at = F_PHDRS_OFF as usize + 56;
    bytes[at..at + 4].copy_from_slice(&PT_LOAD.to_le_bytes());
    let layout = parse_ok(&bytes);
    assert_eq!(layout.mitigations.nx_indicator, "unknown");
    assert_eq!(layout.mitigations.executable_stack_indicator, "unknown");
}

#[test]
fn et_rel_reports_position_independent_as_not_applicable() {
    // ET_REL 既不是 ET_EXEC 也不是 ET_DYN ⇒ PIE 结论「不适用」而非 false。
    let layout = parse_ok(&reloc_fixture(RelocKind::Rela, 2, 1, -8));
    assert_eq!(layout.image_type, "ET_REL");
    assert_eq!(layout.mitigations.position_independent, None);
}

#[test]
fn et_dyn_reports_position_independent() {
    let layout = parse_ok(&elf32_fixture(false));
    assert_eq!(layout.image_type, "ET_DYN");
    assert_eq!(
        layout.mitigations.position_independent,
        Some(true),
        "ET_DYN 即位置无关（但这不证明它一定可执行）"
    );
}

#[test]
fn parse_is_deterministic_and_json_serialisable() {
    // 报告里没有 HashMap 之类依赖迭代顺序的结构 ⇒ 同输入两次必须完全一致。
    let bytes = elf64_exec(0x401000, true);
    let a = parse_ok(&bytes);
    let b = parse_ok(&bytes);
    assert_eq!(
        serde_json::to_string(&a).ok(),
        serde_json::to_string(&b).ok(),
        "同一输入的 JSON 序列化必须逐字节相同"
    );
    assert!(serde_json::to_string(&a).is_ok(), "报告必须可序列化");
}

#[test]
fn display_impl_does_not_panic() {
    let layout = parse_ok(&elf64_exec(0x401000, true));
    let text = layout.to_string();
    assert!(text.contains("elf64"));
    assert!(text.contains("load base"));
    // ⛔ 回归防线：首行曾把 `image_type` 填进标着 "{} entries" 的槽位，
    // 输出成 "… ET_DYN · EM_X86_64 · ET_DYN entries" —— 既谎报字段语义又重复打印。
    // 原测试只查 `contains("elf64")`，完全看不见这个 bug。
    let header_line = text.lines().next().unwrap_or_default().to_string();
    assert!(
        header_line.contains(&format!("{} sections", layout.sections.len())),
        "首行必须报出节数，实际为：{header_line}"
    );
    assert!(
        header_line.matches("ET_EXEC").count() == 1,
        "image_type 在首行只应出现一次，实际为：{header_line}"
    );
}

// ─────────────────────── 夹具 2：ELF32（LE/BE 共用）───────────────────────
//
// 布局：
// ```text
// 0x0000  ELF32 头                      52 B
// 0x0054  .shstrtab    SHT_STRTAB       19 B
// 0x0068  .strtab      SHT_STRTAB        8 B
// 0x0070  .symtab      SHT_SYMTAB       16 B
// 0x0080  程序头表                      32 B × 1
// 0x00a0  节头表                        40 B × 4
// ```
const E32_SHSTRTAB: u32 = 0x40;
const E32_STRTAB: u32 = 0x60;
const E32_SYMTAB: u32 = 0x70;
const E32_PHDRS: u32 = 0x80;
const E32_SHDRS: u32 = E32_PHDRS + 32;
const E32_SHNUM: u32 = 5;

fn elf32_fixture(big_endian: bool) -> Vec<u8> {
    let shstr: &[u8] = b"\0.text\0.strtab\0.symtab\0";
    assert_eq!(shstr.len(), 23, "ELF32 节名表长度应为 23（名字偏移 0/1/7/15）");
    let strtab: &[u8] = b"\0_start\0";
    assert_eq!(strtab.len(), 8, "ELF32 符号名表长度应为 8");

    // Elf32_Sym: name u32, value u32, size u32, info u8, other u8, shndx u16
    let mut sym: Vec<u8> = Vec::new();
    sym.extend(u32to(1, big_endian));
    sym.extend(u32to(0x8048123, big_endian));
    sym.extend(u32to(16, big_endian));
    sym.push(0x12); // GLOBAL FUNC
    sym.push(0); // DEFAULT
    sym.extend(u16to(2, big_endian)); // st_shndx = 2（.text）
    assert_eq!(sym.len(), 16, "Elf32_Sym 必须是 16 字节");

    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(ELF_MAGIC);
    bytes.push(ELFCLASS32);
    bytes.push(if big_endian { ELFDATA2MSB } else { ELFDATA2LSB });
    bytes.push(EV_CURRENT);
    bytes.push(0);
    bytes.push(0);
    bytes.extend([0u8; 7]);
    bytes.extend(u16to(3, big_endian)); // e_type = ET_DYN
    bytes.extend(u16to(3, big_endian)); // e_machine = EM_386
    bytes.extend(u32to(1, big_endian)); // e_version
    bytes.extend(u32to(0x8048000, big_endian)); // e_entry
    bytes.extend(u32to(E32_PHDRS, big_endian)); // e_phoff
    bytes.extend(u32to(E32_SHDRS, big_endian)); // e_shoff
    bytes.extend(u32to(0, big_endian)); // e_flags
    bytes.extend(u16to(52, big_endian)); // e_ehsize
    bytes.extend(u16to(32, big_endian)); // e_phentsize
    bytes.extend(u16to(1, big_endian)); // e_phnum
    bytes.extend(u16to(40, big_endian)); // e_shentsize
    bytes.extend(u16to(E32_SHNUM as u16, big_endian));
    bytes.extend(u16to(1, big_endian)); // e_shstrndx = 1（.shstrtab）
    assert_eq!(bytes.len(), 52, "ELF32 头必须是 52 字节");

    bytes = pad_to(E32_SHSTRTAB as usize, bytes);
    bytes.extend(shstr);
    assert_eq!(bytes.len(), E32_SHSTRTAB as usize + 23);
    bytes = pad_to(E32_STRTAB as usize, bytes);
    bytes.extend(strtab);
    assert_eq!(bytes.len(), E32_STRTAB as usize + 8);
    bytes = pad_to(E32_SYMTAB as usize, bytes);
    bytes.extend(&sym);
    assert_eq!(bytes.len(), E32_SYMTAB as usize + 16);
    bytes = pad_to(E32_PHDRS as usize, bytes);

    // Elf32_Phdr（32 字节）
    bytes.extend(u32to(PT_LOAD, big_endian));
    bytes.extend(u32to(0, big_endian)); // p_offset
    bytes.extend(u32to(0x8048000, big_endian)); // p_vaddr
    bytes.extend(u32to(0x8048000, big_endian)); // p_paddr
    bytes.extend(u32to(0x80, big_endian)); // p_filesz
    bytes.extend(u32to(0x100, big_endian)); // p_memsz
    bytes.extend(u32to(5, big_endian)); // p_flags = R|X
    bytes.extend(u32to(0x1000, big_endian)); // p_align
    assert_eq!(bytes.len() as u32, E32_SHDRS);

    // 节 0：SHT_NULL
    for _ in 0..10 {
        bytes.extend(u32to(0, big_endian));
    }
    // 节 1：.shstrtab（节名表自身的节头；名字偏移固定为 0）
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(SHT_STRTAB, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(E32_SHSTRTAB, big_endian));
    bytes.extend(u32to(23, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(1, big_endian));
    bytes.extend(u32to(0, big_endian));
    // 节 2：.text（PROGBITS）
    bytes.extend(u32to(1, big_endian));
    bytes.extend(u32to(SHT_PROGBITS, big_endian));
    bytes.extend(u32to(0x6, big_endian));
    bytes.extend(u32to(0x8048000, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(0x80, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(4, big_endian));
    bytes.extend(u32to(0, big_endian));
    // 节 3：.strtab（STRTAB）
    bytes.extend(u32to(7, big_endian));
    bytes.extend(u32to(SHT_STRTAB, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(E32_STRTAB, big_endian));
    bytes.extend(u32to(8, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(1, big_endian));
    bytes.extend(u32to(0, big_endian));
    // 节 4：.symtab（sh_link → 3 = .strtab）
    bytes.extend(u32to(15, big_endian));
    bytes.extend(u32to(SHT_SYMTAB, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(0, big_endian));
    bytes.extend(u32to(E32_SYMTAB, big_endian));
    bytes.extend(u32to(16, big_endian));
    bytes.extend(u32to(3, big_endian)); // sh_link
    bytes.extend(u32to(1, big_endian)); // sh_info
    bytes.extend(u32to(4, big_endian));
    bytes.extend(u32to(16, big_endian)); // sh_entsize
    bytes = pad_to(E32_SHDRS as usize + 40 * 5 + 64, bytes);
    bytes
}

// ─────────────────────── 夹具 3：动态段 ───────────────────────

const DYN_DYNAMIC_OFF: u64 = 0x200;
const DYN_STRTAB_OFF: u64 = 0x240;
const DYN_STRTAB_VADDR: u64 = 0x400240;
const DYN_PHDRS_OFF: u64 = 0x100;
const DYN_SHDRS_OFF: u64 = 0x170;
const DYN_TOTAL: usize = 0x400;

/// 带 PT_DYNAMIC 的 ELF64 夹具。`omit_dt_null` 控制是否写 DT_NULL 终止项。
fn dynamic_fixture(omit_dt_null: bool) -> Vec<u8> {
    let strtab: &[u8] = b"\0libc.so.6\0";

    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(ELF_MAGIC);
    bytes.push(ELFCLASS64);
    bytes.push(ELFDATA2LSB);
    bytes.push(EV_CURRENT);
    bytes.push(0);
    bytes.push(0);
    bytes.extend([0u8; 7]);
    bytes.extend(u16le(3)); // ET_DYN
    bytes.extend(u16le(62));
    bytes.extend(u32le(1));
    bytes.extend(u64le(0x400000));
    bytes.extend(u64le(DYN_PHDRS_OFF));
    bytes.extend(u64le(DYN_SHDRS_OFF));
    bytes.extend(u32le(0));
    bytes.extend(u16le(64));
    bytes.extend(u16le(56));
    bytes.extend(u16le(2)); // e_phnum
    bytes.extend(u16le(64));
    bytes.extend(u16le(2)); // e_shnum
    bytes.extend(u16le(0)); // e_shstrndx = SHN_UNDEF

    bytes = pad_to(DYN_PHDRS_OFF as usize, bytes);
    // PT_LOAD 覆盖整个文件 ⇒ DT_STRTAB 虚拟地址可唯一映射回文件偏移。
    bytes.extend(phdr64(PT_LOAD, PF_R, 0, 0x400000, DYN_TOTAL as u64, DYN_TOTAL as u64, 0x1000));
    // ⚠️ p_filesz 必须**只覆盖实际写入的项数**：若把 omit_dt_null 的用例也声明成
    // 4 项，第 4 项的零字节本身就是 DT_NULL ⇒ 「缺终止符」这条判据会被自身的
    // 填充抵消（判据自毁）。
    let dyn_bytes: u64 = if omit_dt_null { 3 * 16 } else { 4 * 16 };
    bytes.extend(phdr64(
        PT_DYNAMIC,
        PF_R,
        DYN_DYNAMIC_OFF,
        DYN_DYNAMIC_OFF + 0x400000,
        dyn_bytes,
        dyn_bytes,
        8,
    ));
    assert_eq!(bytes.len() as u64, DYN_SHDRS_OFF);
    bytes.extend(shdr64(0, SHT_NULL, 0, 0, 0, 0, 0, 0, 0, 0));
    bytes.extend(shdr64(0, SHT_PROGBITS, 0, 0, 0, 0, 0, 0, 1, 0));

    bytes = pad_to(DYN_DYNAMIC_OFF as usize, bytes);
    bytes.extend(u64le(DT_NEEDED));
    bytes.extend(u64le(1)); // d_val → .dynstr 内偏移 1
    bytes.extend(u64le(DT_STRTAB));
    bytes.extend(u64le(DYN_STRTAB_VADDR));
    bytes.extend(u64le(DT_STRSZ));
    bytes.extend(u64le(strtab.len() as u64));
    if !omit_dt_null {
        bytes.extend(u64le(DT_NULL));
        bytes.extend(u64le(0));
    }
    assert_eq!(
        bytes.len() as u64,
        DYN_DYNAMIC_OFF + dyn_bytes,
        "动态表写入长度必须与 p_filesz 声明一致（否则判据自毁）"
    );
    bytes = pad_to(DYN_STRTAB_OFF as usize, bytes);
    bytes.extend(strtab);
    bytes = pad_to(DYN_TOTAL, bytes);
    bytes
}

// ─────────────────────── 夹具 4：PT_INTERP ───────────────────────

const INTERP_OFF: u64 = 0x200;
const INTERP_LEN: u64 = 40; // 27 字节路径 + NUL + 12 字节填充

fn interp_offset() -> u64 {
    INTERP_OFF
}

fn interp_fixture() -> Vec<u8> {
    let phoff = 0x100u64;
    let shoff = 0x170u64; // phoff + 2*56

    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(ELF_MAGIC);
    bytes.push(ELFCLASS64);
    bytes.push(ELFDATA2LSB);
    bytes.push(EV_CURRENT);
    bytes.push(0);
    bytes.push(0);
    bytes.extend([0u8; 7]);
    bytes.extend(u16le(3));
    bytes.extend(u16le(62));
    bytes.extend(u32le(1));
    bytes.extend(u64le(0x400000));
    bytes.extend(u64le(phoff));
    bytes.extend(u64le(shoff));
    bytes.extend(u32le(0));
    bytes.extend(u16le(64));
    bytes.extend(u16le(56));
    bytes.extend(u16le(2));
    bytes.extend(u16le(64));
    bytes.extend(u16le(2));
    bytes.extend(u16le(0));

    bytes = pad_to(phoff as usize, bytes);
    bytes.extend(phdr64(PT_LOAD, PF_R, 0, 0x400000, 0x400, 0x400, 0x1000));
    bytes.extend(phdr64(PT_INTERP, PF_R, INTERP_OFF, 0, INTERP_LEN, INTERP_LEN, 1));
    assert_eq!(bytes.len() as u64, shoff);
    bytes.extend(shdr64(0, SHT_NULL, 0, 0, 0, 0, 0, 0, 0, 0));
    bytes.extend(shdr64(0, SHT_PROGBITS, 0, 0, 0, 0, 0, 0, 1, 0));

    bytes = pad_to(INTERP_OFF as usize, bytes);
    bytes.extend(b"/lib64/ld-linux-x86-64.so.2\0");
    bytes.extend([0xffu8; 12]); // 段内填充：不得并入路径
    assert_eq!(
        bytes.len() as u64 - INTERP_OFF,
        INTERP_LEN,
        "PT_INTERP 负载长度必须与 p_filesz 一致"
    );
    bytes = pad_to(0x400, bytes);
    bytes
}

// ─────────────────────── 夹具 5：ET_REL + 重定位 ───────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RelocKind {
    Rel,
    Rela,
}

const REL_SHSTRTAB_OFF: u64 = 0x40;
const REL_STRTAB_OFF: u64 = 0x70;
const REL_SYMTAB_OFF: u64 = 0x80;
const REL_SHDRS_OFF: u64 = 0x140;

/// ET_REL 夹具：节 0 NULL / 1 .shstrtab / 2 .text / 3 .symtab / 4 .strtab / 5 .rela.text。
/// `sym_count` 为符号表项数，`sym_index` 为重定位引用的符号索引。
fn reloc_fixture(kind: RelocKind, sym_count: usize, sym_index: u32, addend: i64) -> Vec<u8> {
    let shstr: &[u8] = b"\0.text\0.symtab\0.strtab\0.rela.text\0";
    assert_eq!(shstr.len(), 34, "重定位夹具节名表长度应为 34（名字偏移 0/1/7/15/23）");
    let strtab: &[u8] = b"\0_target\0";

    let mut symbols = Vec::new();
    for index in 0..sym_count {
        // 索引 0 保留为全零项；其余共用一个可解析名字。
        // st_shndx = 2 指向 .text（⛔ 不是 1 —— 节 1 是 .shstrtab）。
        symbols.extend(sym64(u32::from(index != 0), 0x11, 0, 2, 0x10 * index as u64, 4));
    }
    let entsize = match kind {
        RelocKind::Rel => 16u64,
        RelocKind::Rela => 24u64,
    };
    let relocation: Vec<u8> = match kind {
        RelocKind::Rel => rel64(0, sym_index, 1),
        RelocKind::Rela => rela64(0, sym_index, 1, addend),
    };

    // ⛔ `symbols` 是**字节**向量：偏移按字节数推进，不乘条目宽度。
    let reltab_off = REL_SYMTAB_OFF + symbols.len() as u64;
    let reltab_off = (reltab_off + 7) & !7; // 8 字节对齐

    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(ELF_MAGIC);
    bytes.push(ELFCLASS64);
    bytes.push(ELFDATA2LSB);
    bytes.push(EV_CURRENT);
    bytes.push(0);
    bytes.push(0);
    bytes.extend([0u8; 7]);
    bytes.extend(u16le(1)); // ET_REL
    bytes.extend(u16le(62));
    bytes.extend(u32le(1));
    bytes.extend(u64le(0)); // ET_REL 无入口
    bytes.extend(u64le(0)); // 无程序头
    bytes.extend(u64le(REL_SHDRS_OFF));
    bytes.extend(u32le(0));
    bytes.extend(u16le(64));
    bytes.extend(u16le(56));
    bytes.extend(u16le(0)); // e_phnum = 0（ET_REL 无程序头）
    bytes.extend(u16le(64));
    bytes.extend(u16le(6)); // e_shnum
    bytes.extend(u16le(1)); // e_shstrndx = 1（.shstrtab）

    bytes = pad_to(REL_SHSTRTAB_OFF as usize, bytes);
    bytes.extend(shstr);
    assert_eq!(bytes.len() as u64, REL_SHSTRTAB_OFF + 34);
    bytes = pad_to(REL_STRTAB_OFF as usize, bytes);
    bytes.extend(strtab);
    assert_eq!(bytes.len() as u64, REL_STRTAB_OFF + 9);
    bytes = pad_to(REL_SYMTAB_OFF as usize, bytes);
    bytes.extend(&symbols);
    assert_eq!(bytes.len() as u64, reltab_off);
    bytes.extend(&relocation);
    assert_eq!(bytes.len() as u64, reltab_off + entsize);
    bytes = pad_to(REL_SHDRS_OFF as usize, bytes);

    bytes.extend(shdr64(0, SHT_NULL, 0, 0, 0, 0, 0, 0, 0, 0));
    // 节 1：.shstrtab（节名表本身必须有节头，且类型必须是 SHT_STRTAB）
    bytes.extend(shdr64(
        0,
        SHT_STRTAB,
        0,
        0,
        REL_SHSTRTAB_OFF,
        34,
        0,
        0,
        1,
        0,
    ));
    // 节 2：.text
    bytes.extend(shdr64(1, SHT_PROGBITS, 0x6, 0, 0, 0x20, 0, 0, 4, 0));
    // 节 3：.symtab（sh_link → 4 = .strtab）
    bytes.extend(shdr64(
        7,
        SHT_SYMTAB,
        0,
        0,
        REL_SYMTAB_OFF,
        sym_count as u64 * 24,
        4,
        1,
        8,
        24,
    ));
    // 节 4：.strtab
    bytes.extend(shdr64(15, SHT_STRTAB, 0, 0, REL_STRTAB_OFF, 9, 0, 0, 1, 0));
    // 节 5：.rela.text（sh_link → 3 = .symtab，sh_info → 2 = .text）
    // ⛔ 符号表项数为 0 时必须 sh_link = 0（"未链接符号表"）——
    // 这正是「符号索引 0 不查表」这条语义能被独立验证的前提。
    bytes.extend(shdr64(
        23,
        match kind {
            RelocKind::Rel => SHT_REL,
            RelocKind::Rela => SHT_RELA,
        },
        0,
        0,
        reltab_off,
        entsize,
        u32::from(sym_count != 0) * 3,
        2,
        8,
        entsize,
    ));
    bytes = pad_to(REL_SHDRS_OFF as usize + 64 * 6 + 64, bytes);
    bytes
}

// ─────────────────────── 夹具 6：SHT_RELR ───────────────────────

fn relr_fixture() -> Vec<u8> {
    relr_fixture_words(&[1, 0, 2])
}

/// RELR 夹具的通用构造：`words` 为编码字原始值。
///
/// 通用化是为了让「密集展开」场景（一个字展开 64 个偏移）也能构造成夹具；否则预算
/// 触顶路径只能靠直接调 `decode_relr` 覆盖，**报告层**是否记账就验不到。
fn relr_fixture_words(words: &[u64]) -> Vec<u8> {
    let shstr: &[u8] = b"\0.text\0.relr.text\0";
    assert_eq!(shstr.len(), 18, "RELR 夹具节名表长度应为 18（名字偏移 0/1/7）");
    let relr_off = 0x60u64;
    let shdrs_off = 0x100u64;
    let relr_bytes = (words.len() * 8) as u64;
    let mut word_bytes = Vec::new();
    for word in words {
        word_bytes.extend(u64le(*word));
    }

    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(ELF_MAGIC);
    bytes.push(ELFCLASS64);
    bytes.push(ELFDATA2LSB);
    bytes.push(EV_CURRENT);
    bytes.push(0);
    bytes.push(0);
    bytes.extend([0u8; 7]);
    bytes.extend(u16le(1)); // ET_REL
    bytes.extend(u16le(62));
    bytes.extend(u32le(1));
    bytes.extend(u64le(0));
    bytes.extend(u64le(0));
    bytes.extend(u64le(shdrs_off));
    bytes.extend(u32le(0));
    bytes.extend(u16le(64));
    bytes.extend(u16le(56));
    bytes.extend(u16le(0)); // e_phnum
    bytes.extend(u16le(64));
    bytes.extend(u16le(4)); // e_shnum
    bytes.extend(u16le(1)); // e_shstrndx = 1（.shstrtab）

    bytes = pad_to(0x40, bytes);
    bytes.extend(shstr); // 18 字节 → 0x40..0x52
    assert_eq!(bytes.len() as u64, 0x40 + 18);
    bytes = pad_to(relr_off as usize, bytes);
    bytes.extend(&word_bytes);
    assert_eq!(bytes.len() as u64, relr_off + relr_bytes);
    bytes = pad_to(shdrs_off as usize, bytes);

    bytes.extend(shdr64(0, SHT_NULL, 0, 0, 0, 0, 0, 0, 0, 0));
    // 节 1：.shstrtab（名字偏移 0）
    bytes.extend(shdr64(0, SHT_STRTAB, 0, 0, 0x40, 18, 0, 0, 1, 0));
    // 节 2：.text
    bytes.extend(shdr64(1, SHT_PROGBITS, 0x6, 0, 0, 0x20, 0, 0, 4, 0));
    // 节 3：.rela.text（sh_info → 2 = .text）
    bytes.extend(shdr64(7, SHT_RELR, 0, 0, relr_off, relr_bytes, 0, 2, 8, 8));
    bytes = pad_to(shdrs_off as usize + 64 * 4 + 64, bytes);
    bytes
}

// ─────────────────────── 夹具 7：Sectionless ───────────────────────

/// 无节名表（`e_shstrndx == 0`）的镜像。
/// 第 2 号节故意带一个「看起来像字符串表」的 sh_offset，验证我们不会去读它。
fn sectionless_fixture() -> Vec<u8> {
    let shoff = 0x100u64;
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(ELF_MAGIC);
    bytes.push(ELFCLASS64);
    bytes.push(ELFDATA2LSB);
    bytes.push(EV_CURRENT);
    bytes.push(0);
    bytes.push(0);
    bytes.extend([0u8; 7]);
    bytes.extend(u16le(3));
    bytes.extend(u16le(62));
    bytes.extend(u32le(1));
    bytes.extend(u64le(0x400500));
    bytes.extend(u64le(0));
    bytes.extend(u64le(shoff));
    bytes.extend(u32le(0));
    bytes.extend(u16le(64));
    bytes.extend(u16le(56));
    bytes.extend(u16le(0));
    bytes.extend(u16le(64));
    bytes.extend(u16le(2));
    bytes.extend(u16le(0)); // ⛔ e_shstrndx = SHN_UNDEF
    // ⛔ 先写「诱饵」字符串，再写节头表：第 2 号节的 sh_offset 指向它。
    // 若解析器错误地用第 0 号节（SHT_NULL，sh_offset=0）的偏移去取节名，
    // 就会把这串字节当成节名报出来。
    bytes = pad_to(0x60, bytes);
    bytes.extend(b".decoy_not_a_name\0");
bytes = pad_to(shoff as usize, bytes);
    bytes.extend(shdr64(0, SHT_NULL, 0, 0, 0, 0, 0, 0, 0, 0));
    bytes.extend(shdr64(7, SHT_PROGBITS, 0, 0x400000, 0x60, 0x10, 0, 0, 1, 0));
    bytes = pad_to(shoff as usize + 64 * 2 + 64, bytes);
    bytes
}

// ═══════════════════════ 夹具 8：大端 32 位 + 动态段 ═══════════════════════
//
// 缺口 1（ELF32 **大端**且带 PT_INTERP/PT_DYNAMIC）此前只被 SPARC `ET_REL`
// 文件覆盖过，而那个文件没有动态段 ⇒ DT_NEEDED / PT_INTERP 的大端读法从未
// 被任何镜像触发。
//
// ⛔ 本夹具的结构照抄自**真实产物** Ubuntu powerpc e2fsprogs 1.42.9 的
// `sbin/mke2fs`（ELF 32-bit MSB EXEC，PT_INTERP=/lib/ld.so.1，6 个 DT_NEEDED，
// 另有 memsz>filesz 的 rw 段），已与 `llvm-readelf -hd` 逐项比对一致。
// 真实产物只作**离线参照**，不入库；入库的是这段可读、可重放的生成器。

fn u64to(v: u64, big: bool) -> Vec<u8> {
    if big { v.to_be_bytes().to_vec() } else { v.to_le_bytes().to_vec() }
}

/// `Elf32_Shdr`（40 字节）。32 位下所有偏移/大小都是 4 字节。
#[allow(clippy::too_many_arguments)]
fn shdr32(
    big: bool,
    name: u32,
    kind: u32,
    flags: u32,
    addr: u32,
    offset: u32,
    size: u32,
    link: u32,
    info: u32,
    align: u32,
    entsize: u32,
) -> Vec<u8> {
    let mut v = Vec::with_capacity(40);
    v.extend(u32to(name, big));
    v.extend(u32to(kind, big));
    v.extend(u32to(flags, big));
    v.extend(u32to(addr, big));
    v.extend(u32to(offset, big));
    v.extend(u32to(size, big));
    v.extend(u32to(link, big));
    v.extend(u32to(info, big));
    v.extend(u32to(align, big));
    v.extend(u32to(entsize, big));
    assert_eq!(v.len(), 40, "Elf32_Shdr 必须是 40 字节");
    v
}

/// `Elf32_Phdr`（32 字节）。
fn phdr32(big: bool, kind: u32, offset: u32, vaddr: u32, filesz: u32, memsz: u32, flags: u32) -> Vec<u8> {
    let mut v = Vec::with_capacity(32);
    v.extend(u32to(kind, big));
    v.extend(u32to(offset, big));
    v.extend(u32to(vaddr, big));
    v.extend(u32to(vaddr, big)); // p_paddr ≡ p_vaddr
    v.extend(u32to(filesz, big));
    v.extend(u32to(memsz, big));
    v.extend(u32to(flags, big));
    v.extend(u32to(4, big)); // p_align
    assert_eq!(v.len(), 32, "Elf32_Phdr 必须是 32 字节");
    v
}

/// `Elf32_Dyn`（8 字节：d_tag u32 + d_val u32）。
fn dyn32(big: bool, tag: u64, value: u32) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend(u32to(u32::try_from(tag).expect("ELF32 d_tag 必须装得进 4 字节"), big));
    v.extend(u32to(value, big));
    assert_eq!(v.len(), 8, "Elf32_Dyn 必须是 8 字节");
    v
}

const BE32_SHSTRTAB: &[u8] = b"\0.interp\0.dynstr\0.dynamic\0.shstrtab\0";

/// 由节名表**算出** `sh_name`，而不是在节头里手写常量。
fn be32_shname(name: &[u8]) -> u32 {
    let tail = &BE32_SHSTRTAB[1..];
    let at = tail
        .windows(name.len())
        .position(|w| w == name)
        .expect("节名必须存在于 BE32_SHSTRTAB 中");
    u32::try_from(1 + at).expect("节名偏移装得进 u32")
}

/// ELF32 BE + PT_LOAD/PT_INTERP/PT_DYNAMIC 的镜像。
///
/// ```text
/// 0x0000 ELF32 BE 头            52 B
/// 0x0034 程序头表               32 B × 3  → 0x0094
/// 0x0094 .interp                13 B      → 0x00a1（补齐 → 0x00a4）
/// 0x00a4 .dynstr                21 B      → 0x00b9（补齐 → 0x00bc）
/// 0x00bc .dynamic                40 B      → 0x00e4
/// 0x00e4 节头表                 40 B × 6  → 0x01d4
/// 0x01d4 .shstrtab              36 B      → 0x01f8
/// ```
const BE32_INTERP_OFF: u32 = 0x94;
const BE32_DYNSTR_OFF: u32 = 0xa4;
const BE32_DYNSTR_SZ: u32 = 21;
const BE32_DYNAMIC_OFF: u32 = 0xbc;
const BE32_DYNAMIC_SZ: u32 = 40;
const BE32_LOAD_VADDR: u32 = 0x1000_0094;

fn be32_dynamic_fixture() -> Vec<u8> {
    let big = true;
    let interp: &[u8] = b"/lib/ld.so.1\0";
    let dynstr: &[u8] = b"\0libc.so.6\0libm.so.6\0";
    assert_eq!(dynstr.len(), 21, "ELF32 .dynstr 长度应为 21（libc@1 / libm@11）");
    let shstr = BE32_SHSTRTAB;

    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(ELF_MAGIC);
    bytes.push(ELFCLASS32);
    bytes.push(ELFDATA2MSB);
    bytes.push(EV_CURRENT);
    bytes.push(0);
    bytes.push(0);
    bytes.extend([0u8; 7]);
    bytes.extend(u16to(2, big)); // e_type = ET_EXEC（对齐真实 mke2fs）
    bytes.extend(u16to(20, big)); // e_machine = EM_PPC
    bytes.extend(u32to(1, big)); // e_version
    bytes.extend(u32to(0x1000_1000, big)); // e_entry
    bytes.extend(u32to(0x34, big)); // e_phoff
    bytes.extend(u32to(0xe4, big)); // e_shoff
    bytes.extend(u32to(0, big)); // e_flags
    bytes.extend(u16to(52, big));
    bytes.extend(u16to(32, big)); // e_phentsize
    bytes.extend(u16to(3, big)); // e_phnum
    bytes.extend(u16to(40, big)); // e_shentsize
    bytes.extend(u16to(6, big)); // e_shnum
    bytes.extend(u16to(5, big)); // e_shstrndx = 5（.shstrtab）
    assert_eq!(bytes.len(), 52, "ELF32 头必须是 52 字节");

    bytes = pad_to(0x34, bytes);
    bytes.extend(phdr32(
        big,
        PT_LOAD,
        BE32_INTERP_OFF,
        BE32_LOAD_VADDR,
        0x50,
        0x50,
        PF_R | PF_X,
    ));
    bytes.extend(phdr32(big, PT_INTERP, BE32_INTERP_OFF, 0, 13, 13, PF_R));
    bytes.extend(phdr32(
        big,
        PT_DYNAMIC,
        BE32_DYNAMIC_OFF,
        0,
        BE32_DYNAMIC_SZ,
        BE32_DYNAMIC_SZ,
        PF_R | PF_W,
    ));
    assert_eq!(bytes.len(), 0x94, "3 个 Phdr 必须正好占满 0x34..0x94");

    bytes = pad_to(BE32_INTERP_OFF as usize, bytes);
    bytes.extend(interp);
    bytes = pad_to(BE32_DYNSTR_OFF as usize, bytes);
    bytes.extend(dynstr);
    bytes = pad_to(BE32_DYNAMIC_OFF as usize, bytes);
    bytes.extend(dyn32(big, DT_NEEDED, 1));
    bytes.extend(dyn32(big, DT_NEEDED, 11));
    bytes.extend(dyn32(big, DT_STRTAB, BE32_LOAD_VADDR + (BE32_DYNSTR_OFF - BE32_INTERP_OFF)));
    bytes.extend(dyn32(big, DT_STRSZ, BE32_DYNSTR_SZ));
    bytes.extend(dyn32(big, DT_NULL, 0));
    assert_eq!(bytes.len(), 0xe4, "5 个 Dyn 必须正好占满 0xbc..0xe4");

    bytes.extend(shdr32(big, 0, SHT_NULL, 0, 0, 0, 0, 0, 0, 0, 0));
    bytes.extend(shdr32(big, be32_shname(b".interp"), SHT_PROGBITS, 0, BE32_LOAD_VADDR, BE32_INTERP_OFF, 13, 0, 0, 1, 0));
    bytes.extend(shdr32(big, be32_shname(b".dynstr"), SHT_STRTAB, 0, 0, BE32_DYNSTR_OFF, BE32_DYNSTR_SZ, 0, 0, 1, 0));
    bytes.extend(shdr32(big, be32_shname(b".dynamic"), SHT_DYNAMIC, PF_R | PF_W, 0, BE32_DYNAMIC_OFF, BE32_DYNAMIC_SZ, 0, 0, 4, 8));
    bytes.extend(shdr32(big, 0, SHT_PROGBITS, PF_R | PF_X, BE32_LOAD_VADDR + 0x20, BE32_INTERP_OFF, 0x20, 0, 0, 4, 0));
    bytes.extend(shdr32(big, be32_shname(b".shstrtab"), SHT_STRTAB, 0, 0, 0x1d4, 36, 0, 0, 1, 0));
    assert_eq!(bytes.len(), 0x1d4, "6 个 Shdr 必须正好占满 0xe4..0x1d4");

    bytes.extend(shstr);
    assert_eq!(bytes.len(), 0x1f8, "镜像总长应为 0x1f8");
    bytes
}

#[test]
fn big_endian_elf32_decodes_interp_and_needed_libraries() {
    // ⛔ 回归防线：把 EI_DATA 翻成小端后**必须**报错或读数不同 ——
    // 否则这组断言可能只是「在小端路径上碰巧成立」。
    let layout = parse_ok(&be32_dynamic_fixture());
    assert_eq!(layout.class, "elf32");
    assert_eq!(layout.byte_order, "big");
    assert_eq!(layout.image_type, "ET_EXEC");
    assert_eq!(layout.machine, "EM_PPC");

    // PT_INTERP：大端 32 位下路径字节必须原样解出。
    assert_eq!(layout.linkage.interpreters.len(), 1, "应有且仅有一个 PT_INTERP");
    assert_eq!(layout.linkage.interpreters[0].display, "/lib/ld.so.1");
    assert_eq!(layout.linkage.interpreters[0].location.offset, u64::from(BE32_INTERP_OFF));
    assert_eq!(layout.linkage.interpreters[0].location.bytes, 13, "12 字节路径 + 1 个 NUL");

    // DT_NEEDED：DT_STRTAB 是**虚拟地址**，必须经 PT_LOAD 映射回文件偏移。
    let names: Vec<&str> = layout
        .linkage
        .needed_libraries
        .iter()
        .map(|l| l.display.as_str())
        .collect();
    assert_eq!(names, vec!["libc.so.6", "libm.so.6"], "DT_NEEDED 顺序即动态表出现顺序");
    assert_eq!(
        layout.linkage.dynamic_string_table.map(|r| r.offset),
        Some(u64::from(BE32_DYNSTR_OFF)),
        "DT_STRTAB 虚拟地址必须映射回 .dynstr 的文件偏移"
    );

    let mut flipped = be32_dynamic_fixture();
    flipped[5] = ELFDATA2LSB;
    assert!(
        !matches!(parse(&flipped, &limits()), Ok(ref l) if l.linkage
            .needed_libraries
            .iter()
            .any(|n| n.display == "libc.so.6")),
        "按小端重解这个大端镜像不得还原出同样的 DT_NEEDED（否则断言是空洞的）"
    );
}

#[test]
fn big_endian_elf32_dynamic_table_is_bounded_by_its_own_filesz() {
    // PT_DYNAMIC 的 p_filesz 截断在中途：DT_STRTAB/DT_STRSZ 会被切掉，
    // 且末尾没有 DT_NULL ⇒ 必须报 DynamicWithoutTerminator 而非读到表外。
    let mut bytes = be32_dynamic_fixture();
    let ph = 0x34 + 2 * 32; // 第三个 Phdr（PT_DYNAMIC）的 p_filesz
    bytes[ph + 16..ph + 20].copy_from_slice(&24u32.to_be_bytes()); // 只留 3 个 Dyn
    match parse(&bytes, &limits()) {
        Err(ElfError::DynamicWithoutTerminator { .. }) => {}
        other => panic!("截断的动态表必须报 DynamicWithoutTerminator，实际：{other:?}"),
    }
}

// ═══════════════════════════ 夹具 9：大端 RELR ═══════════════════════════
//
// 缺口 2：`SHT_RELR` 此前只有小端 64 位覆盖，而本机与可达的发行版归档里
// **不存在**任何 RELR 产物（RELR 需要链接器显式 `-z pack-relative-relocs`，
// Debian/Ubuntu 默认不开；本机也没有任何支持 ELF 的链接器可生成它）。
//
// ⛔ 端序判据：`[1, 0, 2]` 按 BE 存为 00…01 / 00…00 / 00…02；若实现误按小端
// 读，首字变成 0x0100_0000_0000_0000，偏移直接饱和 ⇒ 断言必然失败。

/// ELF64 **大端** + `SHT_RELR`（`sh_entsize = 8`）。
fn msb_relr_fixture(words: &[u64]) -> Vec<u8> {
    let big = true;
    let shstr: &[u8] = b"\0.shstrtab\0.relr.dyn\0";
    assert_eq!(shstr.len(), 21, "节名表长度应为 21（.shstrtab@1 / .relr.dyn@11）");
    let mut word_bytes: Vec<u8> = Vec::new();
    for w in words {
        word_bytes.extend(u64to(*w, big));
    }
    let relr_off = 0x190u64;
    let relr_bytes = word_bytes.len() as u64;

    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(ELF_MAGIC);
    bytes.push(ELFCLASS64);
    bytes.push(ELFDATA2MSB);
    bytes.push(EV_CURRENT);
    bytes.push(0);
    bytes.push(0);
    bytes.extend([0u8; 7]);
    bytes.extend(u16to(3, big)); // ET_DYN
    bytes.extend(u16to(21, big)); // EM_PPC64
    bytes.extend(u32to(1, big));
    bytes.extend(u64to(0x1000_0000, big));
    bytes.extend(u64to(0x40, big)); // e_phoff
    bytes.extend(u64to(0x78, big)); // e_shoff
    bytes.extend(u32to(0, big));
    bytes.extend(u16to(64, big));
    bytes.extend(u16to(56, big)); // e_phentsize
    bytes.extend(u16to(1, big));
    bytes.extend(u16to(64, big)); // e_shentsize
    bytes.extend(u16to(4, big));
    bytes.extend(u16to(1, big)); // e_shstrndx
    assert_eq!(bytes.len(), 64, "ELF64 头必须是 64 字节");

    bytes = pad_to(0x40, bytes);
    bytes.extend(phdr64to(big, PT_LOAD, PF_R | PF_X, 0, 0x1000_0000, 0x190, 0x190, 0x1000));
    bytes = pad_to(0x78, bytes);

    bytes.extend(shdr64to(big, 0, SHT_NULL, 0, 0, 0, 0, 0, 0, 0, 0));
    bytes.extend(shdr64to(big, 1, SHT_STRTAB, 0, 0, 0x178, 21, 0, 0, 1, 0));
    bytes.extend(shdr64to(big, 0, SHT_PROGBITS, 0x6, 0x1000_0000, 0, 0x20, 0, 0, 4, 0));
    bytes.extend(shdr64to(big, 11, SHT_RELR, 0, 0, relr_off, relr_bytes, 0, 2, 8, 8));
    bytes = pad_to(0x178, bytes);
    bytes.extend(shstr);
    bytes = pad_to(relr_off as usize, bytes);
    bytes.extend(&word_bytes);
    bytes = pad_to(relr_off as usize + relr_bytes as usize + 8, bytes);
    bytes
}

/// `Elf64_Phdr`（56 字节）的端序可选版本。
fn phdr64to(big: bool, kind: u32, flags: u32, offset: u64, vaddr: u64, filesz: u64, memsz: u64, align: u64) -> Vec<u8> {
    let mut v = Vec::with_capacity(56);
    v.extend(u32to(kind, big));
    v.extend(u32to(flags, big));
    v.extend(u64to(offset, big));
    v.extend(u64to(vaddr, big));
    v.extend(u64to(vaddr, big)); // p_paddr ≡ p_vaddr
    v.extend(u64to(filesz, big));
    v.extend(u64to(memsz, big));
    v.extend(u64to(align, big));
    assert_eq!(v.len(), 56, "Elf64_Phdr 必须是 56 字节");
    v
}

/// `Elf64_Shdr`（64 字节）的端序可选版本。
///
/// ⛔ 既有 `shdr64` 辅助把字节序写死成小端且被 20 处夹具调用；给它们逐个加
/// `big` 参数只会制造无谓的 diff 噪声，故大端夹具另走这个函数。
#[allow(clippy::too_many_arguments)]
fn shdr64to(
    big: bool,
    name: u32,
    kind: u32,
    flags: u64,
    addr: u64,
    offset: u64,
    size: u64,
    link: u32,
    info: u32,
    align: u64,
    entsize: u64,
) -> Vec<u8> {
    let mut v = Vec::with_capacity(64);
    v.extend(u32to(name, big));
    v.extend(u32to(kind, big));
    v.extend(u64to(flags, big));
    v.extend(u64to(addr, big));
    v.extend(u64to(offset, big));
    v.extend(u64to(size, big));
    v.extend(u32to(link, big));
    v.extend(u32to(info, big));
    v.extend(u64to(align, big));
    v.extend(u64to(entsize, big));
    assert_eq!(v.len(), 64, "Elf64_Shdr 必须是 64 字节");
    v
}

#[test]
fn msb_relr_words_are_read_big_endian_and_decoded_per_glibc() {
    let layout = parse_ok(&msb_relr_fixture(&[1, 0, 2]));
    assert_eq!(layout.byte_order, "big");
    assert_eq!(layout.packed_relative_relocations.len(), 1);
    let packed = &layout.packed_relative_relocations[0];
    assert_eq!(packed.section_index, 3);
    assert_eq!(packed.encoded_word_count, 3);
    assert_eq!(
        packed.decoded_offsets,
        vec![64, 192, 256],
        "BE 编码字 [1,0,2] × 64 位宽必须解出这三个偏移（误按小端读会得到饱和值）"
    );
    assert!(!layout.truncation.packed_relocations);
}

#[test]
fn msb_relr_zero_word_still_advances_nothing() {
    let layout = parse_ok(&msb_relr_fixture(&[0, 0, 1]));
    assert_eq!(
        layout.packed_relative_relocations[0].decoded_offsets,
        vec![64],
        "零字必须跳过且不推进游标（glibc elf_machine_rela_relative 语义）"
    );
}

/// ELF32 **大端** + `SHT_RELR`（`sh_entsize = 4`，32 位下 RISC-V 风格用得更多）。
fn be32_relr_fixture(words: &[u32]) -> Vec<u8> {
    let big = true;
    let shstr: &[u8] = b"\0.shstrtab\0.relr.dyn\0";
    let mut word_bytes: Vec<u8> = Vec::new();
    for w in words {
        word_bytes.extend(u32to(*w, big));
    }
    let relr_off = 0x10cu32;
    let relr_bytes = word_bytes.len() as u32;

    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(ELF_MAGIC);
    bytes.push(ELFCLASS32);
    bytes.push(ELFDATA2MSB);
    bytes.push(EV_CURRENT);
    bytes.push(0);
    bytes.push(0);
    bytes.extend([0u8; 7]);
    bytes.extend(u16to(3, big));
    bytes.extend(u16to(20, big)); // EM_PPC
    bytes.extend(u32to(1, big));
    bytes.extend(u32to(0x1000_0000, big));
    bytes.extend(u32to(0x34, big));
    bytes.extend(u32to(0x54, big)); // e_shoff
    bytes.extend(u32to(0, big));
    bytes.extend(u16to(52, big));
    bytes.extend(u16to(32, big));
    bytes.extend(u16to(1, big));
    bytes.extend(u16to(40, big));
    bytes.extend(u16to(4, big));
    bytes.extend(u16to(1, big));
    assert_eq!(bytes.len(), 52, "ELF32 头必须是 52 字节");

    bytes = pad_to(0x34, bytes);
    bytes.extend(phdr32(big, PT_LOAD, 0, 0x1000_0000, relr_off, relr_off, PF_R | PF_X));
    bytes = pad_to(0x54, bytes);

    bytes.extend(shdr32(big, 0, SHT_NULL, 0, 0, 0, 0, 0, 0, 0, 0));
    bytes.extend(shdr32(big, 1, SHT_STRTAB, 0, 0, 0xf4, 21, 0, 0, 1, 0));
    bytes.extend(shdr32(big, 0, SHT_PROGBITS, 0x6, 0x1000_0000, 0, 0x20, 0, 0, 4, 0));
    bytes.extend(shdr32(big, 11, SHT_RELR, 0, 0, relr_off, relr_bytes, 0, 2, 4, 4));
    bytes = pad_to(0xf4, bytes);
    bytes.extend(shstr);
    bytes = pad_to(relr_off as usize, bytes);
    bytes.extend(&word_bytes);
    bytes = pad_to(relr_off as usize + relr_bytes as usize + 4, bytes);
    bytes
}

#[test]
fn big_endian_elf32_relr_uses_four_byte_entries_and_32_bit_width() {
    let layout = parse_ok(&be32_relr_fixture(&[1, 0, 2]));
    assert_eq!(layout.class, "elf32");
    assert_eq!(layout.byte_order, "big");
    assert_eq!(layout.packed_relative_relocations.len(), 1);
    let packed = &layout.packed_relative_relocations[0];
    assert_eq!(packed.encoded_word_count, 3);
    assert_eq!(
        packed.decoded_offsets,
        vec![32, 96, 128],
        "32 位下步长是 32 而不是 64（误用 64 会整体差一倍）"
    );
}

#[test]
fn big_endian_elf32_relr_rejects_undersized_entry_size() {
    // sh_entsize = 2 < 4 ⇒ 32 位 RELR 字读不满，必须硬失败。
    let mut bytes = be32_relr_fixture(&[1, 0, 2]);
    let sh = 0x54 + 3 * 40 + 36; // 第 4 号节的 sh_entsize
    bytes[sh..sh + 4].copy_from_slice(&2u32.to_be_bytes());
    match parse(&bytes, &limits()) {
        Err(ElfError::EntrySizeTooSmall { what, .. }) => {
            assert_eq!(what, "SHT_RELR");
        }
        other => panic!("RELR 项宽不足必须报 EntrySizeTooSmall，实际：{other:?}"),
    }
}

#[test]
fn relr_words_dropped_by_the_word_cap_are_still_accounted_for() {
    // ⛔ 回归防线：**两道闸**。产出上限（max_packed_relocations）由 decode_relr
    // 内部置位 `truncated`；而字上限（words_to_decode）此前**不置位**。
    // 构造「前 5 个字里只有 1 个非零、后面全是零」：被丢掉的 16 个零字
    // 展开出 0 个偏移 ⇒ decoded.truncated 恒 false ⇒ 旧实现下
    // truncation.packed_relocations 仍为 false，报告看起来是**完整的**。
    let mut words: Vec<u64> = vec![1];
    words.extend(std::iter::repeat(0u64).take(20));
    let bytes = msb_relr_fixture(&words);
    let layout = parse_with(
        &bytes,
        &ElfParseLimits {
            max_packed_relocations: 5,
            ..limits()
        },
    );
    assert_eq!(layout.packed_relative_relocations.len(), 1);
    let packed = &layout.packed_relative_relocations[0];
    assert_eq!(packed.encoded_word_count, 21, "声明的字数仍须原样上报");
    assert_eq!(packed.decoded_offsets, vec![64], "5 个被解码的字里只有 1 个非零");
    assert!(
        layout.truncation.packed_relocations,
        "被丢弃的 16 个编码字必须同样计入 truncation，不得静默"
    );
    assert!(
        layout.limitations.iter().any(|l| l.contains("INCOMPLETE")),
        "清单不完整必须进入 limitations"
    );
}

// ═════════════════════════ 夹具 10：SHN_XINDEX ═════════════════════════
//
// 缺口 3：扩展节编号此前完全没有覆盖。
//
// ⛔ 三个扩展计数的**载体字段各不相同**（gABI ch.4 / elf(5) / illumos
// elf_getshstrndx(3) 三处一致）：
//
// | 字段        | 扩展哨兵            | 真实值所在（节 0 的） |
// |-------------|---------------------|-----------------------|
// | `e_phnum`   | `PN_XNUM` (0xffff)   | `sh_info`             |
// | `e_shnum`   | `0`                  | `sh_size`             |
// | `e_shstrndx`| `SHN_XINDEX` (0xffff)| `sh_link`             |
//
// 真实产物在本机**不存在**：需要 ≥0xff00 = 65280 个节（扫描到的最大真实 ELF
// 只有 300 节）。所以走构造夹具，但把「载体字段不可借用」做成可证的判据：
// 夹具里另外两个载体字段一律填**垃圾值**，填错载体必然立刻炸。
//
// ```text
/// 0x0000 ELF64 LE 头          64 B
/// 0x0040 程序头表             56 B × 2  → 0x00b0
/// 0x00b0 节头表               64 B × 5  → 0x01f0
/// 0x01f0 .shstrtab            28 B      → 0x020c
/// ```

/// 节 0 的三个扩展载体：分别填入**可区分的垃圾值**，用错字段立刻被抓住。
struct XIndexCarry {
    shnum_sentinel: u16,
    shstrndx_sentinel: u16,
    shnum_in_sh_size: u32,
    shstrndx_in_sh_link: u32,
    phnum_in_sh_info: u32,
}

fn xindex_fixture(carry: XIndexCarry) -> Vec<u8> {
    let shstr: &[u8] = b"\0.shstrtab\0.text\0.data\0.bss\0";
    assert_eq!(shstr.len(), 28, "节名表长度应为 28（@1 / @11 / @17 / @23）");

    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend(ELF_MAGIC);
    bytes.push(ELFCLASS64);
    bytes.push(ELFDATA2LSB);
    bytes.push(EV_CURRENT);
    bytes.push(0);
    bytes.push(0);
    bytes.extend([0u8; 7]);
    bytes.extend(u16le(3)); // ET_DYN
    bytes.extend(u16le(62));
    bytes.extend(u32le(1));
    bytes.extend(u64le(0x400500));
    bytes.extend(u64le(0x40)); // e_phoff
    bytes.extend(u64le(0xb0)); // e_shoff
    bytes.extend(u32le(0));
    bytes.extend(u16le(64));
    bytes.extend(u16le(56)); // e_phentsize
    bytes.extend(u16le(0xffff)); // e_phnum = PN_XNUM
    bytes.extend(u16le(64)); // e_shentsize
    bytes.extend(u16le(carry.shnum_sentinel));
    bytes.extend(u16le(carry.shstrndx_sentinel));
    assert_eq!(bytes.len(), 64, "ELF64 头必须是 64 字节");

    bytes = pad_to(0x40, bytes);
    bytes.extend(phdr64(PT_NULL, 0, 0, 0, 0, 0, 0));
    bytes.extend(phdr64(PT_NULL, 0, 0, 0, 0, 0, 0));
    bytes = pad_to(0xb0, bytes);

    // ⛔ 节 0 携带三个真实值，其余节照常。
    bytes.extend(shdr64(
        0,
        SHT_NULL,
        0,
        0,
        0,
        u64::from(carry.shnum_in_sh_size),
        carry.shstrndx_in_sh_link,
        carry.phnum_in_sh_info,
        0,
        0,
    ));
    bytes.extend(shdr64(1, SHT_STRTAB, 0, 0, 0x1f0, 28, 0, 0, 1, 0));
    bytes.extend(shdr64(11, SHT_PROGBITS, 0x6, 0x401000, 0, 0x20, 0, 0, 4, 0));
    bytes.extend(shdr64(17, SHT_PROGBITS, 0x3, 0x402000, 0x210, 0x10, 0, 0, 4, 0));
    bytes.extend(shdr64(23, SHT_NOBITS, 0x3, 0x402010, 0x210, 0x10, 0, 0, 4, 0));
    assert_eq!(bytes.len(), 0x1f0, "5 个 Shdr 必须正好占满 0xb0..0x1f0");

    bytes.extend(shstr);
    assert_eq!(bytes.len(), 0x20c, "节名表必须正好占满 0x1f0..0x20c");
    bytes = pad_to(0x210, bytes);
    bytes.extend([0x90u8; 0x10]); // .data 载荷（NOBITS 的 .bss 无文件字节）
    assert_eq!(bytes.len(), 0x220, "镜像总长应为 0x220");
    bytes
}

#[test]
fn extended_section_count_comes_from_section_zero_sh_size() {
    let layout = parse_ok(&xindex_fixture(XIndexCarry {
        shnum_sentinel: 0, // e_shnum == 0 ⇒ 真实节数在节 0 的 sh_size
        shstrndx_sentinel: 1,
        shnum_in_sh_size: 5,
        shstrndx_in_sh_link: 0,
        phnum_in_sh_info: 2,
    }));
    assert_eq!(layout.sections.len(), 5, "e_shnum == 0 时真实节数取自节 0 的 sh_size");
    assert_eq!(layout.segments.len(), 2, "e_phnum == PN_XNUM 时真实段数取自节 0 的 sh_info");
    assert_eq!(layout.sections[1].name.display, ".shstrtab");
    assert_eq!(layout.sections[4].name.display, ".bss");
}

#[test]
fn extended_shstrndx_comes_from_section_zero_sh_link_not_sh_size() {
    // ⛔ 本用例是 `sh_link` vs `sh_size` 的**判别式**：
    // 节 0 的 sh_size 被填成 0xdead（远超真实节数），sh_link 才是真值 1。
    // 误读 sh_size 的实现会拿 0xdead 当节名表下标 ⇒ IndexOutOfRange ⇒ 失败。
    let layout = parse_ok(&xindex_fixture(XIndexCarry {
        shnum_sentinel: 5,
        shstrndx_sentinel: SHN_XINDEX as u16,
        shnum_in_sh_size: 0xdead,
        shstrndx_in_sh_link: 1,
        phnum_in_sh_info: 2,
    }));
    assert_eq!(layout.sections.len(), 5);
    assert_eq!(layout.sections[1].name.display, ".shstrtab", "节名必须来自 sh_link 指定的节");
    assert_eq!(layout.sections[2].name.display, ".text");
    assert_eq!(layout.sections[3].name.display, ".data");
    assert_eq!(layout.sections[4].name.display, ".bss");
}

#[test]
fn both_extended_section_count_and_shstrndx_resolve_together() {
    let layout = parse_ok(&xindex_fixture(XIndexCarry {
        shnum_sentinel: 0,
        shstrndx_sentinel: SHN_XINDEX as u16,
        shnum_in_sh_size: 5,
        shstrndx_in_sh_link: 1,
        phnum_in_sh_info: 2,
    }));
    assert_eq!(layout.sections.len(), 5);
    assert_eq!(layout.segments.len(), 2);
    assert_eq!(layout.sections[2].name.display, ".text");
}

#[test]
fn extended_shstrndx_pointing_out_of_range_is_rejected_not_guessed() {
    // sh_link 指向不存在的节 ⇒ 必须报错，不许「悄悄当成 0」。
    match parse(
        &xindex_fixture(XIndexCarry {
            shnum_sentinel: 5,
            shstrndx_sentinel: SHN_XINDEX as u16,
            shnum_in_sh_size: 0,
            shstrndx_in_sh_link: 99,
            phnum_in_sh_info: 2,
        }),
        &limits(),
    ) {
        Err(ElfError::IndexOutOfRange { .. }) => {}
        other => panic!("越界的扩展节名索引必须报 IndexOutOfRange，实际：{other:?}"),
    }
}

#[test]
fn extended_indices_require_a_section_zero() {
    // e_shoff == 0（无节表）时声称扩展索引 ⇒ 必须硬失败。
    let mut bytes = xindex_fixture(XIndexCarry {
        shnum_sentinel: 0,
        shstrndx_sentinel: SHN_XINDEX as u16,
        shnum_in_sh_size: 5,
        shstrndx_in_sh_link: 1,
        phnum_in_sh_info: 2,
    });
    bytes[40..48].copy_from_slice(&0u64.to_le_bytes()); // e_shoff = 0
    // e_phnum 偏移是 56（54 是 e_phentsize）—— 置 0 以便走的是节名/节数分支。
    bytes[56..58].copy_from_slice(&0u16.to_le_bytes());
    match parse(&bytes, &limits()) {
        Err(ElfError::ExtendedIndexWithoutSectionZero { .. }) => {}
        other => panic!("无节表却声称扩展索引必须报 ExtendedIndexWithoutSectionZero，实际：{other:?}"),
    }
}