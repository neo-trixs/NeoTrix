//! elf — 离线 ELF 布局解析的用户入口。
//!
//! 解析器本体在 **L0**（`neotrix::l0_substrate::nt_elf_layout`，纯字节原语）；
//! 本文件只做 **entry 层该做的事**：把路径变成字节、选输出形态、把失败翻译成
//! 进程退出码。**不在 L0 放 CLI** —— L0 是所有层共用的地基，让它依赖 clap /
//! 进程语义会把地基绑死在最上层。
//!
//! ⛔ 契约：只读文件、不 mmap、不执行目标、不调用任何外部反汇编器。
//! 报告里的地址一律是**链接期虚拟地址**，不是运行时地址（本解析器不做重定位）。
//!
//! 来源与许可见 `docs/architecture/ABSORPTION-rea-elf-2026-10-10.md`。

use super::{dim, info, warn};
use neotrix::l0_substrate::nt_elf_layout::{self, ElfError, ElfLayout, ElfParseLimits};

/// 文本模式下每个表最多打印多少行。
///
/// ⛔ 触顶时**必须显式声明**还剩多少行（与解析器自身的「绝不静默截断」同一条纪律）：
/// 静默截断会让一份只列了 200 节的清单看起来像「该二进制只有 200 节」。
const TEXT_ROW_CAP: usize = 200;

/// `neotrix elf <path> [--json]`
///
/// # Errors
///
/// 文件不可读、或输入不是可解析的 ELF（错误文本来自 [`ElfError`]）。
pub fn run_elf(path: &str, json: bool) -> Result<(), String> {
    let limits = ElfParseLimits::default();
    let layout = nt_elf_layout::parse_file(path, &limits).map_err(|e| describe(&e))?;

    if json {
        let text = serde_json::to_string_pretty(&layout)
            .map_err(|e| format!("序列化 ELF 报告失败: {e}"))?;
        println!("{text}");
        return Ok(());
    }

    print_human(&layout, path);
    Ok(())
}

/// 把解析失败翻译成人话。**不吞掉原始错误**，只是在前面补一句可行动的建议。
fn describe(error: &ElfError) -> String {
    let hint = match error {
        ElfError::Io { .. } => "（路径不存在或不可读）",
        ElfError::BadMagic => "（本机是 macOS，Mach-O 二进制不是 ELF；请改用 Linux 目标文件）",
        _ => "",
    };
    format!("ELF 解析失败{hint}: {error}")
}

fn print_human(layout: &ElfLayout, path: &str) {
    println!("{} {} {}", info("🔍"), dim("ELF layout:"), path);
    // 首行走 `Display`：节/段/符号/重定位计数 + 五项缓解措施静态推断。
    print!("{layout}");

    print_segments(layout);
    print_sections(layout);
    print_linkage(layout);
    print_limitations(layout);
}

fn print_segments(layout: &ElfLayout) {
    if layout.segments.is_empty() {
        println!("\n{} segments: (none)", dim("──"));
        return;
    }
    println!("\n{} segments (file offsets, permissions):", dim("──"));
    println!(
        "  {:>3}  {:<16} {:>10} {:>12} {:>10} {:>10}  {}",
        "#", "type", "offset", "vaddr", "filesz", "memsz", "perms"
    );
    for (row, segment) in layout.segments.iter().enumerate() {
        if row >= TEXT_ROW_CAP {
            print_more_rows(layout.segments.len());
            break;
        }
        let perms = segment.permissions.map_or_else(
            || "-".to_string(),
            |p| {
                let mut s = String::new();
                s.push(if p.read { 'r' } else { '-' });
                s.push(if p.write { 'w' } else { '-' });
                s.push(if p.execute { 'x' } else { '-' });
                s
            },
        );
        println!(
            "  {:>3}  {:<16} {:>10} {:>12} {:>10} {:>10}  {}",
            segment.index,
            segment.segment_type,
            segment.file_offset,
            format_args!("0x{:x}", segment.virtual_address),
            segment.file_size,
            segment.memory_size,
            perms,
        );
    }
}

fn print_sections(layout: &ElfLayout) {
    if layout.sections.is_empty() {
        println!("\n{} sections: (none)", dim("──"));
        return;
    }
    println!("\n{} sections:", dim("──"));
    println!(
        "  {:>3}  {:<24} {:<18} {:>12} {:>10} {:>10}",
        "#", "name", "type", "addr", "offset", "size"
    );
    for section in layout.sections.iter().take(TEXT_ROW_CAP) {
        println!(
            "  {:>3}  {:<24} {:<18} {:>12} {:>10} {:>10}",
            section.index,
            truncate_cell(&section.name.display, 24),
            section.section_type,
            format_args!("0x{:x}", section.address),
            section.file_offset,
            section.size,
        );
    }
    if layout.sections.len() > TEXT_ROW_CAP {
        print_more_rows(layout.sections.len());
    }
}

fn print_linkage(layout: &ElfLayout) {
    let linkage = &layout.linkage;
    if linkage.interpreters.is_empty() && linkage.needed_libraries.is_empty() {
        return;
    }
    println!("\n{} dynamic linkage:", dim("──"));
    for interp in &linkage.interpreters {
        println!("  interpreter : {}", interp.display);
    }
    if !linkage.needed_libraries.is_empty() {
        let names: Vec<&str> = linkage
            .needed_libraries
            .iter()
            .map(|n| n.display.as_str())
            .collect();
        println!("  DT_NEEDED   : {}", names.join(", "));
    }
    println!(
        "  {}",
        dim("(names, not resolved runtime paths — this parser does no relocation)")
    );
}

fn print_limitations(layout: &ElfLayout) {
    println!(
        "\n{} limitations ({}), stated explicitly rather than left implicit:",
        dim("──"),
        layout.limitations.len()
    );
    for limitation in layout.limitations.iter().take(TEXT_ROW_CAP) {
        println!("  - {limitation}");
    }
    if layout.limitations.len() > TEXT_ROW_CAP {
        print_more_rows(layout.limitations.len());
    }
}

/// 显式声明「还有多少行没打印」，不让被截断的清单冒充完整清单。
fn print_more_rows(total: usize) {
    println!(
        "  {} … 另有 {} 行未打印（用 --json 取完整报告）",
        warn("!"),
        total - TEXT_ROW_CAP
    );
}

/// 按**字符**截断（不是字节）——本仓正文含中文，按字节切会 panic 在字符中间。
fn truncate_cell(text: &str, max_chars: usize) -> String {
    if text.chars().count() > max_chars {
        let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::truncate_cell;

    #[test]
    fn truncate_cell_cuts_on_char_boundaries_not_bytes() {
        // ⛔ 按字节切会 panic 在多字节字符中间；本函数按字符切。
        assert_eq!(truncate_cell("你好世界", 3), "你好…");
        assert_eq!(truncate_cell("short", 10), "short");
        assert_eq!(truncate_cell("abcdef", 6), "abcdef");
    }
}
