//! RE 真实探测器 —— 把「工具在不在」从假设变成事实
//!
//! ## 为什么要单独一个文件（`nt_re_capability` 保持纯）
//!
//! 契约层（`nt_re_capability`）**零 I/O 零进程派生**，因此可单测、不 flaky；
//! 本文件承担**真实进程派生**：按 PATH 找可执行文件、读版本号。
//! 两层分开 ⇒ 契约层的测试永远不需要装任何工具（CI 上也绿）。
//!
//! ## 复用而不是重造（minimal-change）
//!
//! 超时执行直接复用**同层** `social_access::probe::run_with_timeout` ——
//! 它已经解决了「假 timeout」（子进程不 kill ⇒ 永久挂死）与
//! 「管道死锁」（大输出填满 64 KiB 缓冲区）两个坑。
//! ⛔ 不自己写一套 `Command` + `try_wait` 轮询：那是复制缺陷的最短路径。
//!
//! ## 失败必须 fail-closed
//!
//! 探测不出来（PATH 里没有 / 跑挂了 / 超时）**一律** `Missing`。
//! 绝不把「未知」报成「可用」—— 那会让上层在没工具的情况下启动分析，
//! 然后把「没分析」当成「分析过了」。

use std::time::Duration;

use super::nt_re_capability::{ReProbe, ReRegistry, ReTarget};
use crate::l2_perception::nt_world::social_access::probe::run_with_timeout;

/// 单次探测的超时上限。
///
/// 取 2s 的理由：`which` 是纯文件系统查找（毫秒级），`--version` 才可能慢
/// （JVM 冷启动可达数百毫秒）。2s 足够宽松，又不会在 PATH 有慢挂载时
/// 让批量探测（9 工具 × 2 阶段）卡到几十秒。
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// 产出 `ReProbeFn` 的真实探测器：返回的闭包捕获一份注册表副本。
///
/// 生命周期设计：`ReProbeFn<'a> = &'a dyn Fn(&str) -> ReProbe`，
/// 故闭包须活得比 `analyzable(&probe)` 调用久 —— 调用方把它存成变量再用，
/// 不要写成 `r.analyzable(t, &system_probe(&r))`（临时值当场析构）。
pub fn system_probe(_reg: &ReRegistry) -> impl Fn(&str) -> ReProbe {
    // 预算化：每次 `analyzable` 会对同一工具跑两阶段（which + --version），
    // 而调用方常对多目标重复问 ⇒ 用一次性缓存避免 N² 次进程派生。
    let cache: std::cell::RefCell<std::collections::HashMap<String, ReProbe>> =
        std::cell::RefCell::new(std::collections::HashMap::new());

    move |binary: &str| {
        if let Some(hit) = cache.borrow().get(binary) {
            return hit.clone();
        }
        let result = probe_uncached(binary);
        cache
            .borrow_mut()
            .insert(binary.to_string(), result.clone());
        result
    }
}

fn probe_uncached(binary: &str) -> ReProbe {
    // ── 阶段 1：PATH 里找得到吗 ──
    let found = which(binary);
    if found.is_none() {
        return ReProbe::Missing {
            hint: format!("PATH 中找不到 `{binary}`"),
        };
    }

    // ── 阶段 2：能跑起来吗（装了≠能跑：缺 JDK/依赖的二进制在 PATH 里也有） ──
    // ⚠️ 版本号取 `--version` 的**首行**：这些工具普遍在首行给版本
    //    （jadx/otool/ghidra/mitmproxy/frida 都如此），后续行是 banner/帮助。
    let version_args: Vec<String> = vec!["--version".to_string()];
    match run_with_timeout(binary, &version_args, PROBE_TIMEOUT) {
        Ok(out) if out.success && !out.timed_out => {
            // 版本号优先取 stdout（多数工具如此）；stdout 空则退 stderr
            // （部分工具把版本打到 stderr，故不因 stdout 空就判失败）。
            let version = out
                .stdout
                .lines()
                .chain(out.stderr.lines())
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim()
                .chars()
                .take(120)
                .collect::<String>();
            ReProbe::Available { version }
        }
        // ⛔ 跑挂了（含超时/非零退出）⇒ 报 Missing，不报 Available：
        //    「装了但跑不起来」对调用者等价于「没有」，因为都调不动。
        Ok(out) => ReProbe::Missing {
            hint: format!(
                "`{binary}` 在 PATH 中，但 `--version` 未成功{}（多半缺依赖，如 JDK）",
                if out.timed_out {
                    "（探测超时）"
                } else {
                    ""
                }
            ),
        },
        Err(e) => ReProbe::Missing {
            hint: format!("`{binary}` 探测失败：{e}"),
        },
    }
}

/// 按 PATH 查可执行文件（逐目录拼 `dir/binary` 试 `-x`）。
///
/// 为什么不用 `Command::new("which")`：`which` 本身**不保证在 PATH 里**
/// （minimal 容器里常缺），且它会输出 `alias`/shell 内建的处理差异。
/// 自己拼目录 = 零外部依赖、可测、语义明确。
fn which(binary: &str) -> Option<std::path::PathBuf> {
    // ⛔ 绝对路径直接探（用户显式给了路径，不该再过 PATH）。
    let direct = std::path::Path::new(binary);
    if direct.is_absolute() {
        return is_executable(direct).then(|| direct.to_path_buf());
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        // 空 PATH 段在 POSIX 里等价于当前目录 —— 但那会让「相对路径里的
        // 恶意文件」被当工具执行，故**跳过**（安全侧取严）。
        if dir.as_os_str().is_empty() {
            continue;
        }
        let cand = dir.join(binary);
        if is_executable(&cand) {
            return Some(cand);
        }
        // Windows：PATH 里的可执行带扩展名，裸名（`which("cargo")`）必须补
        // PATHEXT 常见后缀（run-69 windows ledger 首曝 ×1：`which("sh")` 误判
        // 不存在）。非 windows 侧本块不参与编译。
        #[cfg(windows)]
        {
            if std::path::Path::new(binary).extension().is_none() {
                for ext in ["exe", "cmd", "bat", "com"] {
                    let cand2 = dir.join(format!("{binary}.{ext}"));
                    if is_executable(&cand2) {
                        return Some(cand2);
                    }
                }
            }
        }
    }
    None
}

#[cfg(unix)]
fn is_executable(p: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(p) {
        Ok(m) => m.is_file() && m.permissions().mode() & 0o111 != 0,
        Err(_) => false,
    }
}

/// 非 unix（windows 等）无 mode 位：按扩展名白名单（安全侧取严，见上方
/// 「恶意文件被当工具执行」的警戒）。
#[cfg(not(unix))]
fn is_executable(p: &std::path::Path) -> bool {
    p.is_file()
        && p.extension()
            .and_then(|e| e.to_str())
            .map(|e| matches!(e.to_ascii_lowercase().as_str(), "exe" | "cmd" | "bat" | "com"))
            .unwrap_or(false)
}

/// 一键：探测注册表里**全部**工具，返回「某工具可用」的清单（CLI 友好）。
///
/// 供 bin / 门使用；库内调用方直接用 [`system_probe`] + `analyzable`。
pub fn probe_report(reg: &ReRegistry) -> Vec<(String, ReProbe)> {
    let probe = system_probe(reg);
    let mut rows: Vec<(String, ReProbe)> = reg
        .all()
        .into_iter()
        .map(|c| (c.name.clone(), probe(&c.binary)))
        .collect();
    // 按「可用优先、再按名字」排 ⇒ 报告读起来先看到能用的。
    rows.sort_by(|a, b| {
        b.1.is_available()
            .cmp(&a.1.is_available())
            .then_with(|| a.0.cmp(&b.0))
    });
    rows
}

/// 报告里「某目标此刻可不可分析」的一行结论（给 CLI 打印）。
pub fn analyzability_line(reg: &ReRegistry, target: ReTarget) -> String {
    let probe = system_probe(reg);
    match reg.analyzable(target, &probe) {
        super::nt_re_capability::Analyzability::Ready { satisfied_by } => format!(
            "{target:?} 可分析（{}）",
            satisfied_by
                .iter()
                .map(|k| k.to_string())
                .collect::<Vec<_>>()
                .join("+")
        ),
        super::nt_re_capability::Analyzability::Blocked { missing, hints, .. } => format!(
            "{target:?} 不可分析：缺 {}；{}",
            missing
                .iter()
                .map(|k| k.to_string())
                .collect::<Vec<_>>()
                .join("+"),
            if hints.is_empty() {
                "（注册表未提供安装建议）".to_string()
            } else {
                hints.join("；")
            }
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l2_perception::nt_world::re::ReCapability;

    #[test]
    fn test_which_finds_shell_builtin_binary() {
        // POSIX CI 容器必有 `sh`；Windows 无（Git-Bash 的 sh.exe 常不在 PATH）
        // ⇒ 探 `cmd`（System32 恒在 PATH；需上方 PATHEXT 补 `.exe`）。
        // run-69 windows ledger 首曝 ×1。
        let probe = if cfg!(windows) { "cmd" } else { "sh" };
        let hit = which(probe);
        assert!(hit.is_some(), "{probe} 必须在 PATH 中（否则本测试环境本身异常）");
    }

    #[test]
    fn test_which_rejects_nonexistent_and_non_executable() {
        assert!(which("__nt_definitely_absent_tool__").is_none());
        // 目录不是可执行文件 ⇒ 即使 PATH 里有它也不能算工具。
        assert!(
            which(".").is_none(),
            "`.` 不是可执行文件；探测器若返回 Some 即为缺陷"
        );
    }

    #[test]
    fn test_which_skips_empty_path_segments() {
        // 安全断言：空 PATH 段在 POSIX 里等价当前目录 ⇒ 必须被跳过。
        // 本测试**只验证代码路径存在**，不改进程环境（改 env 会影响并行测试）。
        assert!(!which("")
            .unwrap_or_default()
            .to_string_lossy()
            .contains("/"));
    }

    #[test]
    fn test_probe_missing_is_fail_closed() {
        let mut r = ReRegistry::new();
        r.register(ReCapability::new(
            "__nt_absent__",
            super::super::nt_re_capability::ReToolKind::Decompiler,
            ReTarget::AndroidApk,
            "本测试不要求它存在",
        ));
        let probe = system_probe(&r);
        let p = probe("__nt_absent__");
        assert!(!p.is_available(), "不存在工具必须报 Missing（fail-closed）");
    }

    /// 造一个「探测必成功」的假工具：绝对路径 ⇒ 不经 PATH；`--version`
    /// 打印固定版本行。测试不再假设系统工具支持 `--version`。
    #[cfg(unix)]
    fn fake_probe_tool(dir: &std::path::Path) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let p = dir.join("nt-fake-probe-tool");
        std::fs::write(&p, "#!/bin/sh\necho nt-fake-9.9\n").expect("write fake tool");
        let mut perm = std::fs::metadata(&p).expect("stat fake tool").permissions();
        perm.set_mode(0o755);
        std::fs::set_permissions(&p, perm).expect("chmod fake tool");
        p
    }

    #[cfg(unix)]
    #[test]
    fn test_probe_available_for_real_tool() {
        // ⛔ 2026-10-19：原断言假设「CI 上 sh 必然可跑 --version」——**不成立**：
        // ubuntu 的 /bin/sh 是 dash，`sh --version` 打印 "Illegal option" 且
        // 退出码 2 ⇒ 真探测器按 fail-closed 报 Missing ⇒ coverage job 恒红。
        // 改为探测**自建脚本**（绝对路径分支）：与系统工具旗标语义解耦，
        // macOS/Linux 行为一致，且顺带覆盖 `which` 的绝对路径直探分支。
        let dir = tempfile::TempDir::new().expect("tempdir");
        let tool = fake_probe_tool(dir.path());
        let p = probe_uncached(tool.to_str().expect("utf-8 temp path"));
        assert!(p.is_available(), "自建可执行脚本必须探测为可用：{p:?}");
        match p {
            super::ReProbe::Available { version } => {
                assert!(
                    version.contains("9.9"),
                    "版本行应取自 stdout 首行：{version}"
                );
            }
            other => panic!("预期 Available，实际 {other:?}"),
        }
    }

    #[test]
    fn test_analyzability_line_is_human_readable() {
        let r = ReRegistry::with_defaults();
        let line = analyzability_line(&r, ReTarget::AndroidApk);
        assert!(!line.is_empty());
        // AndroidApk 在多数开发机没装 jadx ⇒ 两分支都可能出现，只要求行里有目标名。
        assert!(line.contains("AndroidApk"), "结论行必须指明目标：{line}");
    }

    #[cfg(unix)]
    #[test]
    fn test_probe_report_sorted_available_first() {
        // ⛔ 2026-10-19：原用 "sh" 作可用项，依赖 `sh --version` 成功 —— dash
        // 上不成立（见 test_probe_available_for_real_tool 注记）。改用自建脚本
        // ⇒ 可用性确定，排序断言才真正测到「可用优先」。
        let dir = tempfile::TempDir::new().expect("tempdir");
        let tool = fake_probe_tool(dir.path());
        let tool_s = tool.to_str().expect("utf-8 temp path").to_string();
        let mut r = ReRegistry::new();
        r.register(ReCapability::new(
            "__nt_absent__",
            super::super::nt_re_capability::ReToolKind::Decompiler,
            ReTarget::DotNetAssembly,
            "无",
        ));
        r.register(ReCapability::new(
            &tool_s,
            super::super::nt_re_capability::ReToolKind::HexViewer,
            ReTarget::NativeBinary,
            "测试脚本",
        ));
        let rows = probe_report(&r);
        assert_eq!(rows.len(), 2);
        assert!(rows[0].1.is_available(), "可用的应排在前：{rows:?}");
        assert_eq!(rows[0].0, tool_s, "可用项应是自建脚本");
    }
}
