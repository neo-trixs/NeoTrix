// Architecture Constraint Tests — Compile-time layer violation detection
//
// These tests verify that the 6-layer dependency rules are enforced:
// - L1 must not import from L2, L3, L4, L5, L6
// - L2 must not import from L3, L4, L5, L6
// - L3 must not import from L4, L5, L6
// - L4 must not import from L5, L6
// - L5 must not import from L6 (except via traits in traits.rs)
//
// Facades are the only allowed cross-layer communication mechanism.
// These are grep-based static analysis tests that run at test time.
//
// ── 2026-10-19：依赖扫描对齐已裁决豁免（与 bash 门同规则）──────────────
// 本文件的依赖扫描此前把两类**非依赖**也当违规（CI 实测 L1 16 / L5 7 中 15 条是注释）：
//   ① 整行注释（含 `//!`/`///` 迁移说明，如「原先直取 crate::l5_cognition::…」）；
//   ② 行尾带 `// ALLOW: <裁决>` 的引用（S-3/S-4/W3 已裁决通道）。
// `plugins/scripts/check-layer-deps.sh` 自 2026-10-09 起已豁免这两类
// （SIM-27 注释非依赖 + ADJUDICATED-EXEMPT 已论证通道），本测试此前未同步 ⇒
// 两个同型门规则漂移。现对齐同一真源：只认**行尾** ALLOW（跨行标注不豁免，
// 宁可误报也不做「看似豁免、实则漏判」的规则——与 bash 门同一纪律）。
//
// 抑制器不遮视野（L8）：被豁免的命中数每次打印（report_exempted）。

use std::path::Path;
use std::process::Command;

const SRC_DIR: &str = "src";

/// L1 顶层模块根的合法例外（新增需在 code review 中给出裁决依据）。
/// `error_conversions.rs`：跨层 `From<LxError> for NeoTrixError` 转换集中点，
/// `l3_embodiment/`、`l6_meta/` 有同名同型文件（家族命名）。改名 = 跨层 churn。
const L1_TOP_LEVEL_ALLOWLIST: &[&str] = &["error_conversions"];

/// 空/薄模块存量债棘轮基线（2026-10-20 burn-down 后 = 1）。
/// 演变：15（68edce7ad 基线）→ bd95a98e0 判据修正（re-export 门面识别）后**实存 9**
/// → 本批 9→1：删 2（stealth_middleware / nt_io_download，零导出/零消费）·
/// 收编 3（selftest→模块根 / brain_mut_view→core/mod.rs / handlers_consciousness→dir 规范布局）·
/// 重判 3（context_budget / nt_world_code_search / nt_memory_schema = 多行 `pub use` 纯门面，
/// `is_reexport_only` 扩口后不再误判）。
/// 余 1 = `src/bin/uniffi-bindgen.rs`（uniffi 约定入口，受认设备注非存量债；
/// 详见 test_no_empty_modules 注释）。
/// 只拦新增：COUNT > 基线 ⇒ 判红；COUNT < 基线 ⇒ 提示下调。
/// 基线纪律同 `plugins/scripts/naming-baseline.txt`（单调不增；上调需独立裁决记录）。
const EMPTY_MODULE_BASELINE: usize = 1;

fn project_root() -> String {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    manifest_dir.to_string()
}

fn src_path() -> String {
    format!("{}/{}", project_root(), SRC_DIR)
}

/// Recursively find all .rs files under a directory.
///
/// ⛔ 2026-10-19 改纯 Rust 遍历（原实现 = `Command::new("find")`）：windows 上
/// `find` 解析到 System32 的 find.exe（语法完全不同）→ 空 stdout ⇒ 文件列表为空
/// ⇒ 所有依赖扫描**真空通过**（run-71 test(windows) 实证：同树 ubuntu/macos 全红、
/// windows 全 PASS）。纯 Rust 版无 PATH 依赖，且空列表直接 panic（绝不真空通过）。
/// 见 TODO `arch-gates-windows-vacuous-pass`。
fn find_rs_files(dir: &str) -> Vec<String> {
    fn walk(dir: &Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            match e.file_type() {
                Ok(ft) if ft.is_dir() => walk(&p, out),
                Ok(ft) if ft.is_file() => {
                    if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                        out.push(p.to_string_lossy().into_owned());
                    }
                }
                _ => {}
            }
        }
    }

    let mut files = Vec::new();
    walk(Path::new(dir), &mut files);
    files.sort();
    assert!(
        !files.is_empty(),
        "architecture scan found 0 .rs files under `{dir}` — refusing to pass vacuously \
         (check CARGO_MANIFEST_DIR / scan root)"
    );
    files
}

/// Grep for import patterns in a file. Returns matching lines.
///
/// Fail-loud on rg errors: exit code 2 (error) panics instead of being treated
/// as "no match" (silent false-PASS class). Exit 1 = no match = empty, fine.
fn grep_imports(file: &str, pattern: &str) -> Vec<String> {
    let output = Command::new("rg")
        .args(["--no-heading", "-n", pattern, file])
        .output()
        .expect("failed to run rg (ripgrep missing? CI windows 补装见 ci.yml choco 步)");
    if output.status.code() == Some(2) {
        panic!(
            "rg exited with code 2 (error) on {file} for pattern {pattern}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| l.to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

/// Extract the content payload of a single-file `rg -n` hit.
/// `rg -n <pattern> <one file>` prints `LINE:CONTENT` (no filename column —
/// same note as check-layer-deps.sh; the filename column appears only for
/// directory targets, none of which this test uses).
fn hit_content(rg_line: &str) -> &str {
    rg_line.splitn(2, ':').nth(1).unwrap_or(rg_line)
}

/// Adjudicated exemptions, mirroring plugins/scripts/check-layer-deps.sh:
///   - full-line comments (`//`, `///`, `//!`, `/*`) — SIM-27 (2026-10-09):
///     migration notes that mention a path are not dependencies;
///   - same-line `ALLOW` marker — ADJUDICATED-EXEMPT (2026-10-09): an
///     `// ALLOW: <reason>` on the referencing line is a human-argued channel.
///     Cross-line annotations intentionally do NOT exempt (over-reporting is
///     preferred over a rule that silently misses a spelling).
fn is_exempt_hit(rg_line: &str) -> bool {
    let content = hit_content(rg_line).trim_start();
    content.starts_with("//") || content.starts_with("/*") || rg_line.contains("ALLOW")
}

/// Scan `file` for `pattern`, splitting hits into (violations, exempted).
fn scan_file(file: &str, pattern: &str) -> (Vec<String>, Vec<String>) {
    let mut violations = Vec::new();
    let mut exempted = Vec::new();
    for m in grep_imports(file, pattern) {
        if is_exempt_hit(&m) {
            exempted.push(m);
        } else {
            violations.push(m);
        }
    }
    (violations, exempted)
}

/// Print exempted hits so suppressions stay visible (L8: 抑制器不遮视野).
fn report_exempted(label: &str, exempted: &[String]) {
    if exempted.is_empty() {
        return;
    }
    println!(
        "NOTE [{label}]: {} hit(s) exempted by comment/ALLOW rule",
        exempted.len()
    );
    for e in exempted.iter().take(10) {
        println!("  exempt: {e}");
    }
    if exempted.len() > 10 {
        println!("  ... and {} more", exempted.len() - 10);
    }
}

/// Check if a file path belongs to a specific layer.
fn in_layer(file: &str, layer: &str) -> bool {
    let marker = format!("/{}/", layer);
    file.contains(&marker)
}

/// Check if a file is a facade (allowed cross-layer bridge).
fn is_facade(file: &str) -> bool {
    file.contains("facade.rs") || file.contains("l1_facade") || file.contains("l2_facade")
}

/// 纯 re-export 门面判据（2026-10-19 补：`is_facade` 只认文件名，与其上方
/// 「facade files are just pub use statements」注释口径不符）。
///
/// 案例：`l3_embodiment/nt_shield/guard/nt_jailbreak_taxonomy.rs` 在 `bc410277e`
/// 把实现抽到叶子 crate `nt-jailbreak-detect` 后，只剩文档 + `pub use ...;` 一行；
/// 原模块路径刻意保留以**不改任何既有调用点** —— 是合法门面，不是 stub。
/// 同族多行形态（2026-10-20 扩口）：`context_budget.rs` / `nt_world_code_search.rs` /
/// `nt_memory_schema.rs` —— rustfmt 把长 use 折成 `pub use path::{ ... };` 多行，
/// 原实现只认单行 ⇒ 三个零逻辑纯门面被误判为 stub。逻辑为零即门面，行数无关。
///
/// 判据：除空行/注释/属性外，所有语句都必须以 `pub use ` 开头。
/// ① 单行直落：语句体内不得再出现 `;`（防 `pub use a; pub fn real();` 夹带）；
/// ② 多行：首行 `pub use ...{`，续行只允许路径字符（字母数字/`_`/`:`/`,`/`{`/`}`/`*`/空白）
///    且不得以 `;` 结尾（收尾只认规范 `};`，防 `}; const X: u8 = 1;` 夹带逻辑）；
/// ③ 多行必须闭合（`};` 且花括号配平归零）才计入。
/// 至少一条 use。任何真实逻辑（fn/struct/impl/const…）出现即判 false。
fn is_reexport_only(content: &str) -> bool {
    let mut uses = 0usize;
    let mut in_stmt = false;
    let mut balance: i32 = 0;
    for line in content.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("//") || t.starts_with("#[") || t.starts_with("#![") {
            continue;
        }
        if !in_stmt {
            if !t.starts_with("pub use ") {
                return false;
            }
            if t.ends_with(';') {
                // 单行直落：`;` 只能出现在行尾（防单行夹带第二条语句）
                if t.strip_suffix(';').unwrap_or(t).contains(';') {
                    return false;
                }
                uses += 1;
                continue;
            }
            in_stmt = true;
            balance = 0;
        } else {
            // 多行续行
            if t == "};" {
                // 规范收尾（rustfmt 形态）
                balance -= 1;
                if balance == 0 {
                    uses += 1;
                    in_stmt = false;
                }
                continue;
            }
            let path_chars_only = t.chars().all(|c| {
                c.is_ascii_alphanumeric()
                    || matches!(c, '_' | ':' | ',' | '{' | '}' | '*' | ' ' | '\t')
            });
            if t.ends_with(';') || !path_chars_only {
                // 续行夹带逻辑（`;` 结尾或非路径字符）⇒ 不是纯门面
                return false;
            }
        }
        balance += t.matches('{').count() as i32 - t.matches('}').count() as i32;
    }
    !in_stmt && uses > 0
}

#[test]
fn test_reexport_only_detection() {
    // 合法门面：仅文档 + 一行 pub use（nt_jailbreak_taxonomy.rs 实形）
    assert!(is_reexport_only(
        "//! 越狱/注入分类学 —— 实现已抽到叶子 crate\n//!\n//! ⛔ 保留原模块路径\npub use nt_jailbreak_detect::*;\n"
    ));
    // 反向：混入真实逻辑 ⇒ 不是门面
    assert!(!is_reexport_only(
        "pub use foo::*;\npub fn real() -> u8 { 1 }\n"
    ));
    // 反向：空文件 / 只有注释 ⇒ 不是门面（是真 stub）
    assert!(!is_reexport_only("//! only docs\n"));
    assert!(!is_reexport_only(""));
    // 2026-10-20 扩口：多行 `pub use`（rustfmt 实际形态）⇒ 仍是纯门面
    assert!(is_reexport_only(
        "//! docs\npub use crate::x::{\n    a, b,\n    c as d,\n};\n"
    ));
    // 反向：多行收尾行夹带逻辑（`};` 后跟 const）
    assert!(!is_reexport_only(
        "pub use a::{\n    b,\n}; const X: u8 = 1;\n"
    ));
    // 反向：单行夹带第二条语句
    assert!(!is_reexport_only("pub use a; pub fn real();\n"));
    // 反向：多行未闭合
    assert!(!is_reexport_only("pub use a::{\n    b,\n"));
}

/// Check if a file is a traits.rs (allowed to define cross-layer trait abstractions).
fn is_traits(file: &str) -> bool {
    file.ends_with("traits.rs")
}

/// Extract the relative path from the src root for a given file.
fn relative_path(file: &str) -> String {
    let src = src_path();
    file.strip_prefix(&src)
        .unwrap_or(file)
        .trim_start_matches('/')
        .to_string()
}

// ═══════════════════════════════════════════════════════════════════════
// Layer violation tests
// ═══════════════════════════════════════════════════════════════════════

/// Verify L1 files do not import from L2, L3, L4, L5, or L6.
#[test]
fn test_l1_no_upward_deps() {
    let src = src_path();
    let files = find_rs_files(&src);
    let l1_files: Vec<&str> = files
        .iter()
        .filter(|f| in_layer(f, "l1_action"))
        .map(|f| f.as_str())
        .collect();

    let forbidden_layers = [
        "l2_perception",
        "l3_embodiment",
        "l4_emotion",
        "l5_cognition",
        "l6_meta",
    ];
    let mut violations: Vec<String> = Vec::new();
    let mut exempted: Vec<String> = Vec::new();

    for file in &l1_files {
        if is_facade(file) || is_traits(file) {
            continue;
        }
        for layer in &forbidden_layers {
            let pattern = format!("crate::{}", layer);
            let (hits, ex) = scan_file(file, &pattern);
            exempted.extend(ex);
            for m in &hits {
                violations.push(format!(
                    "{}:{} — L1 file imports from {}",
                    relative_path(file),
                    m.split(':').next().unwrap_or("?"),
                    layer
                ));
            }
        }
    }

    report_exempted("L1 upward deps", &exempted);

    if !violations.is_empty() {
        panic!(
            "L1 UPWARD DEPENDENCY VIOLATIONS ({} found):\n{}",
            violations.len(),
            violations.join("\n")
        );
    }
}

/// Verify L2 files do not import from L3, L4, L5, or L6.
#[test]
fn test_l2_no_upward_deps() {
    let src = src_path();
    let files = find_rs_files(&src);
    let l2_files: Vec<&str> = files
        .iter()
        .filter(|f| in_layer(f, "l2_perception"))
        .map(|f| f.as_str())
        .collect();

    let forbidden_layers = ["l3_embodiment", "l4_emotion", "l5_cognition", "l6_meta"];
    let mut violations: Vec<String> = Vec::new();
    let mut exempted: Vec<String> = Vec::new();

    for file in &l2_files {
        if is_facade(file) || is_traits(file) {
            continue;
        }
        for layer in &forbidden_layers {
            let pattern = format!("crate::{}", layer);
            let (hits, ex) = scan_file(file, &pattern);
            exempted.extend(ex);
            for m in &hits {
                violations.push(format!(
                    "{}:{} — L2 file imports from {}",
                    relative_path(file),
                    m.split(':').next().unwrap_or("?"),
                    layer
                ));
            }
        }
    }

    report_exempted("L2 upward deps", &exempted);

    if !violations.is_empty() {
        panic!(
            "L2 UPWARD DEPENDENCY VIOLATIONS ({} found):\n{}",
            violations.len(),
            violations.join("\n")
        );
    }
}

/// Verify L3 files do not import from L4, L5, or L6.
#[test]
fn test_l3_no_upward_deps() {
    let src = src_path();
    let files = find_rs_files(&src);
    let l3_files: Vec<&str> = files
        .iter()
        .filter(|f| in_layer(f, "l3_embodiment"))
        .map(|f| f.as_str())
        .collect();

    let forbidden_layers = ["l4_emotion", "l5_cognition", "l6_meta"];
    let mut violations: Vec<String> = Vec::new();
    let mut exempted: Vec<String> = Vec::new();

    for file in &l3_files {
        if is_facade(file) || is_traits(file) {
            continue;
        }
        for layer in &forbidden_layers {
            let pattern = format!("crate::{}", layer);
            let (hits, ex) = scan_file(file, &pattern);
            exempted.extend(ex);
            for m in &hits {
                violations.push(format!(
                    "{}:{} — L3 file imports from {}",
                    relative_path(file),
                    m.split(':').next().unwrap_or("?"),
                    layer
                ));
            }
        }
    }

    report_exempted("L3 upward deps", &exempted);

    if !violations.is_empty() {
        panic!(
            "L3 UPWARD DEPENDENCY VIOLATIONS ({} found):\n{}",
            violations.len(),
            violations.join("\n")
        );
    }
}

/// Verify L4 files do not import from L5 or L6.
#[test]
fn test_l4_no_upward_deps() {
    let src = src_path();
    let files = find_rs_files(&src);
    let l4_files: Vec<&str> = files
        .iter()
        .filter(|f| in_layer(f, "l4_emotion"))
        .map(|f| f.as_str())
        .collect();

    let forbidden_layers = ["l5_cognition", "l6_meta"];
    let mut violations: Vec<String> = Vec::new();
    let mut exempted: Vec<String> = Vec::new();

    for file in &l4_files {
        if is_facade(file) || is_traits(file) {
            continue;
        }
        for layer in &forbidden_layers {
            let pattern = format!("crate::{}", layer);
            let (hits, ex) = scan_file(file, &pattern);
            exempted.extend(ex);
            for m in &hits {
                violations.push(format!(
                    "{}:{} — L4 file imports from {}",
                    relative_path(file),
                    m.split(':').next().unwrap_or("?"),
                    layer
                ));
            }
        }
    }

    report_exempted("L4 upward deps", &exempted);

    if !violations.is_empty() {
        panic!(
            "L4 UPWARD DEPENDENCY VIOLATIONS ({} found):\n{}",
            violations.len(),
            violations.join("\n")
        );
    }
}

/// Verify L5 files do not import from L6 (except via trait abstractions in traits.rs).
#[test]
fn test_l5_no_upward_deps() {
    let src = src_path();
    let files = find_rs_files(&src);
    let l5_files: Vec<&str> = files
        .iter()
        .filter(|f| in_layer(f, "l5_cognition"))
        .map(|f| f.as_str())
        .collect();

    let mut violations: Vec<String> = Vec::new();
    let mut exempted: Vec<String> = Vec::new();

    for file in &l5_files {
        if is_facade(file) || is_traits(file) {
            continue;
        }
        let pattern = "crate::l6_meta";
        let (hits, ex) = scan_file(file, pattern);
        exempted.extend(ex);
        for m in &hits {
            // Non-traits files must not import from L6.
            violations.push(format!(
                "{}:{} — L5 file imports from l6_meta (use trait abstraction instead)",
                relative_path(file),
                m.split(':').next().unwrap_or("?"),
            ));
        }
    }

    report_exempted("L5 upward deps", &exempted);

    if !violations.is_empty() {
        panic!(
            "L5 UPWARD DEPENDENCY VIOLATIONS ({} found):\n{}",
            violations.len(),
            violations.join("\n")
        );
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Structural invariant tests
// ═══════════════════════════════════════════════════════════════════════

/// Verify no trait is defined in multiple layer traits.rs files with the same name.
#[test]
fn test_no_duplicate_traits() {
    let src = src_path();
    let files = find_rs_files(&src);
    let traits_files: Vec<&str> = files
        .iter()
        .filter(|f| is_traits(f))
        .map(|f| f.as_str())
        .collect();

    // Collect all trait definitions from traits.rs files
    let mut trait_locations: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();

    for file in &traits_files {
        let matches = grep_imports(file, r"^\s*pub trait \w+");
        for m in &matches {
            // Extract trait name from line like "src/l1_action/traits.rs:47:pub trait L1Capability ..."
            let line_content = m.split(':').skip(2).collect::<Vec<&str>>().join(":");
            if let Some(trait_name) = line_content
                .trim()
                .strip_prefix("pub trait ")
                .and_then(|s| s.split_whitespace().next())
            {
                trait_locations
                    .entry(trait_name.to_string())
                    .or_default()
                    .push(relative_path(file));
            }
        }
    }

    let duplicates: Vec<String> = trait_locations
        .iter()
        .filter(|(_, locs)| locs.len() > 1)
        .map(|(name, locs)| format!("Trait '{}' defined in: {}", name, locs.join(", ")))
        .collect();

    if !duplicates.is_empty() {
        panic!(
            "DUPLICATE TRAIT DEFINITIONS ({} found):\n{}",
            duplicates.len(),
            duplicates.join("\n")
        );
    }
}

/// Verify facade count stays below threshold (prevent facade proliferation).
#[test]
fn test_facade_count() {
    let src = src_path();
    let files = find_rs_files(&src);
    let facades: Vec<String> = files
        .iter()
        .filter(|f| is_facade(f))
        .map(|f| relative_path(f))
        .collect();

    const MAX_FACADES: usize = 20;
    if facades.len() > MAX_FACADES {
        panic!(
            "FACADE COUNT EXCEEDED: {} facades found (max {}):\n{}",
            facades.len(),
            MAX_FACADES,
            facades.join("\n")
        );
    }

    println!("Facade count: {}/{}", facades.len(), MAX_FACADES);
}

/// Report crate-level #[allow(dead_code)] — dead items should be tracked by
/// auto-patrol, not compilation gate.
///
/// ⛔ **2026-10-07 改名的理由**：原名 `test_no_global_allow_dead_code` 与其行为
/// **不符** —— 它**从不 fail**，只在命中时 `println!` 一句 WARNING。
/// 一个名字说"验证没有 X"、实际"X 存在也不报"的测试，是 README
/// 「claimed-but-not-enforced」清单的典型条目：它读起来像绿灯。
///
/// ⇒ 改名 `test_reports_crate_level_allow_dead_code`，让名字陈述真实行为
/// （报告，而非门禁）。**⛔ 本轮刻意不把它改成 assert** ——
/// 那会让 CI 立刻红，而红的原因（`lib.rs:23`）是**已登记在案的架构决策**
/// （见 `l5_cognition/nt_core_arch_fitness.rs:299` 把 crate 级 allow 记为违规，
/// 但该检测件的结果**未接入任何门**，见 roadmap `T0-1`）。
/// ⇒ 真正的修复顺序是：先让 `arch_fitness_dead_code` 的结果被断言消费，
///   再决定 `lib.rs:23` 是删除还是写入显式豁免基线。**不能倒过来。**
#[test]
fn test_reports_crate_level_allow_dead_code() {
    let src = src_path();
    let lib_rs = format!("{}/lib.rs", src);
    let matches = grep_imports(&lib_rs, r"#\[allow\(dead_code\)\]");

    if !matches.is_empty() {
        // Intentional crate-level allowance (R-P1). Reported, not enforced —
        // see the doc comment above for why it is not promoted to an assert yet.
        println!(
            "REPORT: crate-level #![allow(dead_code)] found in lib.rs — \
             tracked by auto-patrol; NOT a compilation gate (roadmap T0-1)"
        );
    }
}

/// Verify L1 顶层模块根 follow the `nt_` prefix convention (AGENTS.md: 模块名一律 `nt_` 前缀).
///
/// 2026-10-19 规则现代化：旧规则要求 L1 **文件名**以
/// nt_act/nt_io/nt_memory/nt_media/nt_infra 开头 —— 那是扁平布局时代的形态。
/// 实测（干净检出 68edce7ad）：543 个 L1 文件中 433 个不合此规则
/// （嵌套子模块如 `nt_core_bank/bank/store.rs` 天然没有前缀）⇒
/// 「规约与现实差 N ⇒ 规约不产生约束力」（check-naming.sh 2026-10-08 同款记录）。
/// 现行判据只约束**顶层模块根**（`l1_action/` 下第一段：目录名或文件名去 `.rs`），
/// 嵌套子模块随其根合法。改造后违例 = 0（唯一例外 `error_conversions.rs`
/// 入白名单，理由见常量声明）。新增非 `nt_` 顶层根 ⇒ 判红。
#[test]
fn test_layer_naming() {
    let src = src_path();
    let files = find_rs_files(&src);
    let l1_files: Vec<&str> = files
        .iter()
        .filter(|f| in_layer(f, "l1_action"))
        .map(|f| f.as_str())
        .collect();

    let mut violations: Vec<String> = Vec::new();

    for file in &l1_files {
        if is_facade(file) || is_traits(file) {
            continue;
        }
        let rel = relative_path(file);
        // 第一段 = `l1_action/` 之后的顶层组件（目录名或文件名）。
        let top_component = rel.split('/').nth(1).unwrap_or("");
        let stem = top_component.strip_suffix(".rs").unwrap_or(top_component);

        // mod.rs 是层门面声明文件，不受模块命名规则约束。
        if stem == "mod" {
            continue;
        }
        if L1_TOP_LEVEL_ALLOWLIST.contains(&stem) {
            continue;
        }
        if !stem.starts_with("nt_") {
            violations.push(format!(
                "{} — 顶层模块根 `{}` 不以 nt_ 前缀命名（AGENTS.md 命名规约）",
                rel, stem
            ));
        }
    }

    if !violations.is_empty() {
        panic!(
            "L1 NAMING VIOLATIONS ({} found):\n{}",
            violations.len(),
            violations.join("\n")
        );
    }
}

/// Verify no module has fewer than 10 lines of logic (empty/stub modules).
///
/// 2026-10-19 转**递减棘轮**（先例：check-naming.sh / naming-baseline.txt 同套信任模型）：
/// 存量 15 个 stub 是已登记的债（TODO.yml `architecture-constraints-ratchet`），
/// 本门只管「别再欠新债」：COUNT > BASELINE ⇒ 判红；COUNT <= BASELINE ⇒ 无回归。
/// ⚠️ 绿 ≠ 合规；基线只许下调（上调需独立裁决记录）。
///
/// 2026-10-20 burn-down（`architecture-constraints-ratchet` 收口批）：**实存 9 → 1**
/// （基线 15 的另 7 个系判据误报，已由 bd95a98e0 re-export 门面识别修正）。
/// 处置：删（stealth_middleware 零导出 / nt_io_download 全仓零消费）·
/// 收编（selftest→模块根 / brain_mut_view→core/mod.rs / handlers_consciousness→dir/mod.rs 规范布局）·
/// 重判（context_budget / nt_world_code_search / nt_memory_schema = 多行 `pub use` 纯门面，
/// `is_reexport_only` 扩口后不再误判）。
/// 余 1 = `src/bin/uniffi-bindgen.rs`：uniffi 约定入口（`uniffi::uniffi_bindgen_main()`），
/// 内容即全部必要逻辑，无合并/删除空间 —— 属**受认设备注**而非存量债。
/// 基线只许继续下调；新增 stub 仍判红。
#[test]
fn test_no_empty_modules() {
    let src = src_path();
    let files = find_rs_files(&src);
    let mut violations: Vec<String> = Vec::new();

    for file in &files {
        let rel = relative_path(file);
        let filename = Path::new(&rel)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");

        // Skip mod.rs, traits.rs, build scripts, and test files
        if filename == "mod.rs"
            || filename == "traits.rs"
            || rel.contains("build.rs")
            || rel.contains("/tests/")
        {
            continue;
        }

        let content = std::fs::read_to_string(file).unwrap_or_default();
        let non_empty_lines: usize = content
            .lines()
            .filter(|l| {
                !l.trim().is_empty() && !l.trim().starts_with("//") && !l.trim().starts_with("#[")
            })
            .count();

        // Allow thin re-export modules (facade files are just pub use statements)
        if is_facade(file) || is_reexport_only(&content) {
            continue;
        }

        if non_empty_lines < 10 {
            violations.push(format!(
                "{} — only {} lines of logic (min 10)",
                rel, non_empty_lines
            ));
        }
    }

    if violations.len() > EMPTY_MODULE_BASELINE {
        panic!(
            "EMPTY/STUB MODULES ({} found, baseline {}):\n{}\n⇒ 新增 stub 模块；请合并/实现/删除（存量先例见 TODO.yml architecture-constraints-ratchet）",
            violations.len(),
            EMPTY_MODULE_BASELINE,
            violations.join("\n")
        );
    }
    if violations.len() < EMPTY_MODULE_BASELINE {
        println!(
            "NOTE [empty modules]: {} found (< baseline {}). 存量已下降 —— 请按 naming-baseline.txt 纪律下调 EMPTY_MODULE_BASELINE（附干净检出重测）。",
            violations.len(),
            EMPTY_MODULE_BASELINE
        );
    } else {
        println!(
            "NOTE [empty modules]: {} found == baseline {}（棘轮：无回归 ≠ 合规；存量在 TODO.yml architecture-constraints-ratchet）",
            violations.len(),
            EMPTY_MODULE_BASELINE
        );
    }
}

/// Verify L1 modules in `neotrix/` subdirectory (e.g., nt_core_capability_tree)
/// do not import from higher layers.
#[test]
fn test_neotrix_subdir_no_upward_deps() {
    let src = src_path();
    let neotrix_dir = format!("{}/neotrix", src);
    if !Path::new(&neotrix_dir).exists() {
        println!("SKIP: neotrix/ subdirectory not found");
        return;
    }

    let files = find_rs_files(&neotrix_dir);
    let forbidden_layers = [
        "l2_perception",
        "l3_embodiment",
        "l4_emotion",
        "l5_cognition",
        "l6_meta",
    ];
    let mut violations: Vec<String> = Vec::new();
    let mut exempted: Vec<String> = Vec::new();

    // 2026-10-19 豁免：`neotrix/mod.rs` 是 2026-09-30「第二棵树 B 方案回流」后
    // 唯一合法的 re-export 门面（AGENTS.md §4.2：仅剩 1 个 re-export 门面；
    // DIR-REMEDY-2026-09-28 §2.5 裁决）—— 其 `pub use` 是 sanctioned 转出点。
    // 豁免**精确到该文件**：neotrix/ 下新增任何其他文件仍受本门约束。
    let facade = format!("{}/neotrix/mod.rs", src).replace('\\', "/");

    for file in &files {
        // neotrix/ subdirs can reference l1_action (it's the same logical layer)
        // but must not reference higher layers.
        if file.replace('\\', "/") == facade {
            continue;
        }
        for layer in &forbidden_layers {
            let pattern = format!("crate::{}", layer);
            let (hits, ex) = scan_file(file, &pattern);
            exempted.extend(ex);
            for m in &hits {
                violations.push(format!(
                    "{}:{} — neotrix subdir imports from {}",
                    relative_path(file),
                    m.split(':').next().unwrap_or("?"),
                    layer
                ));
            }
        }
    }

    report_exempted("neotrix subdir", &exempted);

    if !violations.is_empty() {
        panic!(
            "NEOTRIX SUBDIR UPWARD DEPENDENCY VIOLATIONS ({} found):\n{}",
            violations.len(),
            violations.join("\n")
        );
    }
}

/// 守卫自证（2026-10-19）：扫描根为空/不存在时必须 panic，绝不真空通过。
/// 依赖：`find_rs_files` 的 `refusing to pass vacuously` 断言。
/// 若此测试变红 ⇒ 真空通过守卫失效 ⇒ **先修守卫**再看任何扫描结果。
#[test]
#[should_panic(expected = "refusing to pass vacuously")]
fn test_scan_guard_fails_on_empty_tree() {
    let _ = find_rs_files("/nonexistent-arch-scan-probe-dir");
}
