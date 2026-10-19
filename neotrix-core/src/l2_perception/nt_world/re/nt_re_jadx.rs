//! jadx 适配器 —— 把 jadx 反编译**输出目录**变成结构化事实（L2 感知）
//!
//! ## 为什么是「解析输出目录」而不是「调 jadx 命令」
//!
//! jadx 的真实行为是：`jadx -d <outdir> <apk>` ⇒ 写出一棵
//! `sources/<包路径>/*.java` + `resources/` 的目录树。
//! 本适配器的职责只有一步：**读这棵树，数出结构事实**
//! （几个类、几个包、多少行）。不解释语义、不做跨文件推断。
//!
//! ## 两层分离（与 `nt_re_capability` / `nt_re_probe` 同构）
//!
//! - `summarize_output_dir`：纯函数，只读目录 ⇒ 可单测、CI 恒绿
//! - `run_jadx`：真实进程派生，复用同层 `run_with_timeout`
//!   （防「假 timeout」与「管道死锁」，见其文档）
//!
//! ## fail-closed
//!
//! - 输出目录不存在 / 不可读 ⇒ `Err`（不返回"0 个类"的假成功——
//!   那会让上层以为"这个 APK 是空的"）
//! - jadx 非零退出 / 超时 ⇒ `Err`，stderr 尾部随附（定位用，不截断丢弃）
//! - 本机没装 jadx ⇒ 调用方应先经 `analyzable(AndroidApk)` 判，
//!   本函数收到不可执行 binary 时报 `Spawn` 而不是静默跳过
//!
//! ## 不做什么
//!
//! ❌ 不解析方法体 / 控制流（那是反编译语义层的事）；
//! ❌ 不缓存、不落盘（调用方决定）；
//! ❌ 不猜包名：包 = 输出目录下的相对父目录（`sources/` 前缀若存在则剥掉，
//!    这是 jadx 默认布局；非默认布局就按实际相对路径算，不硬编码别处）。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::l2_perception::nt_world::social_access::probe::run_with_timeout;

/// jadx 输出目录的结构摘要（全部是**可数事实**，无推断）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JadxSummary {
    /// `.java` 文件数（= 类数，jadx 每个文件一个顶层类）。
    pub class_files: usize,
    /// 去重后的包数（相对父目录拼的包名）。
    pub packages: usize,
    /// 全部 `.java` 的行数之和（饱和加，防溢出）。
    pub total_lines: usize,
    /// 包名表（按名字序，确定性；调用方展示用）。
    pub package_list: Vec<String>,
}

/// jadx 适配失败（fail-closed 的各种形状）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JadxError {
    /// 输出目录不存在 / 不是目录 / 不可读。
    BadOutputDir { path: String, reason: String },
    /// 进程派生失败（binary 不存在 / 无执行权限）。
    Spawn { binary: String, reason: String },
    /// jadx 非零退出或超时（`detail` 是 stderr 尾部，不丢弃）。
    Failed { timed_out: bool, detail: String },
}

impl std::fmt::Display for JadxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadOutputDir { path, reason } => {
                write!(f, "jadx 输出目录不可用 {path}：{reason}")
            }
            Self::Spawn { binary, reason } => {
                write!(f, "jadx 启动失败 {binary}：{reason}")
            }
            Self::Failed { timed_out, detail } => {
                if *timed_out {
                    write!(f, "jadx 超时被 kill：{detail}")
                } else {
                    write!(f, "jadx 非零退出：{detail}")
                }
            }
        }
    }
}

/// 读 jadx 输出目录 ⇒ 结构摘要（纯函数，零进程派生）。
///
/// jadx 默认布局 `outdir/sources/<包路径>/*.java` + `outdir/resources/`：
/// `sources/` 前缀若存在则剥掉（只剥一层），其余按实际相对路径算包名。
/// `resources/` 下的非 java 文件不计入（它们不是类）。
pub fn summarize_output_dir(dir: &Path) -> Result<JadxSummary, JadxError> {
    let meta = std::fs::metadata(dir).map_err(|e| JadxError::BadOutputDir {
        path: dir.display().to_string(),
        reason: e.to_string(),
    })?;
    if !meta.is_dir() {
        return Err(JadxError::BadOutputDir {
            path: dir.display().to_string(),
            reason: "不是目录".to_string(),
        });
    }

    let mut class_files = 0usize;
    let mut total_lines = 0usize;
    let mut packages = BTreeSet::new();

    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let entries = std::fs::read_dir(&cur).map_err(|e| JadxError::BadOutputDir {
            path: cur.display().to_string(),
            reason: e.to_string(),
        })?;
        for entry in entries {
            let entry = entry.map_err(|e| JadxError::BadOutputDir {
                path: cur.display().to_string(),
                reason: e.to_string(),
            })?;
            let path = entry.path();
            let ftype = entry.file_type().map_err(|e| JadxError::BadOutputDir {
                path: path.display().to_string(),
                reason: e.to_string(),
            })?;
            if ftype.is_dir() {
                stack.push(path);
            } else if ftype.is_file() && path.extension().is_some_and(|ext| ext == "java") {
                class_files = class_files.saturating_add(1);
                total_lines = total_lines.saturating_add(count_lines(&path));
                if let Some(pkg) = package_of(dir, &path) {
                    packages.insert(pkg);
                }
            }
            // 非 .java 文件（resources/ 下的 xml/png 等）直接跳过：
            // 它们不是类，计数会污染"类数"这个事实。
        }
    }

    Ok(JadxSummary {
        class_files,
        packages: packages.len(),
        total_lines,
        package_list: packages.into_iter().collect(),
    })
}

/// 由输出根算某 `.java` 的包名（相对父目录，`.` 拼；`sources/` 剥一层）。
fn package_of(root: &Path, file: &Path) -> Option<String> {
    let rel = file.strip_prefix(root).ok()?;
    let parent = rel.parent()?;
    let mut parts: Vec<String> = parent
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    // jadx 默认把源码放在 `sources/` 下：只剥**一层**，且仅当首段恰为它。
    // ⛔ 不递归剥：若某包真叫 `sources.sources.x`，多剥即造假包名。
    if parts.first().is_some_and(|s| s == "sources") {
        parts.remove(0);
    }
    if parts.is_empty() {
        // 根下的裸 .java（jadx 极少产出，但布局允许）⇒ 默认包，记空串。
        // ⛔ 不丢弃：丢弃会让 class_files 与包表对不上（数对不上的摘要不可信）。
        return Some(String::new());
    }
    Some(parts.join("."))
}

/// 数文件行数（读失败 ⇒ 0，但**不**让整个摘要失败）。
///
/// 理由：单个文件读失败（权限/中途被删）不应推翻整棵树的其他事实；
/// 行数是辅助量，类数/包数才是主事实。失败文件数多了调用方自会察觉
/// （`class_files` 与行数明显不成比例时）。
fn count_lines(path: &Path) -> usize {
    let text = match std::fs::read(path) {
        Ok(b) => b,
        Err(_) => return 0,
    };
    // 按 `\n` 数；末行无换行也算一行（空文件 ⇒ 0）。
    if text.is_empty() {
        return 0;
    }
    let mut n = text.iter().filter(|&&b| b == b'\n').count();
    if !text.ends_with(b"\n") {
        n = n.saturating_add(1);
    }
    n
}

/// jadx 单次运行的报告（给调用方的最小事实集）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JadxRunReport {
    /// jadx 实际写的输出目录（调用方传的 outdir 原样回传，供后续 `summarize`）。
    pub outdir: PathBuf,
    /// 实测耗时（毫秒，调用方做预算归因用）。
    pub elapsed_ms: u64,
}

/// 跑一次 jadx：`jadx -d <outdir> <apk>`（真实进程派生）。
///
/// 超时执行复用同层 `run_with_timeout`（2s 级探测超时不够——反编译 APK
/// 是分钟级工作；默认 10 分钟，调用方可覆盖）。
/// 成功判据 = 进程 0 退出 **且** 输出目录里有 `.java`（jadx 0 退出但
/// 0 产出 = 输入不是有效 APK，上层若当成功会得到"空 APK"的假结论）。
pub fn run_jadx(
    jadx_bin: &str,
    apk: &Path,
    outdir: &Path,
    timeout: Duration,
) -> Result<JadxRunReport, JadxError> {
    let args = vec![
        "-d".to_string(),
        outdir.display().to_string(),
        apk.display().to_string(),
    ];
    let outcome = run_with_timeout(jadx_bin, &args, timeout).map_err(|e| JadxError::Spawn {
        binary: jadx_bin.to_string(),
        reason: e.to_string(),
    })?;
    if !outcome.success || outcome.timed_out {
        return Err(JadxError::Failed {
            timed_out: outcome.timed_out,
            detail: stderr_tail(&outcome.stderr),
        });
    }
    // 0 退出但 0 产出 ⇒ 输入不是有效 APK（fail-closed，不报成功）。
    match summarize_output_dir(outdir) {
        Ok(sum) if sum.class_files > 0 => Ok(JadxRunReport {
            outdir: outdir.to_path_buf(),
            elapsed_ms: outcome.latency.as_millis().try_into().unwrap_or(u64::MAX),
        }),
        Ok(_) => Err(JadxError::Failed {
            timed_out: false,
            detail: "jadx 0 退出但输出目录里没有 .java（输入多半不是有效 APK）".to_string(),
        }),
        Err(e) => Err(e),
    }
}

/// stderr 尾部（定位用；截 800 字符防刷屏，但**截断处标明**）。
fn stderr_tail(stderr: &str) -> String {
    const KEEP: usize = 800;
    let trimmed = stderr.trim();
    if trimmed.is_empty() {
        return "（无 stderr）".to_string();
    }
    if trimmed.len() <= KEEP {
        return trimmed.to_string();
    }
    format!("…（截断）{}", &trimmed[trimmed.len() - KEEP..])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 造一棵假 jadx 输出树（零外部依赖，CI 恒绿）。
    ///
    /// ⛔ 目录名必须每调用唯一：多测试并行跑时共享同一目录会互相
    /// `remove_dir_all`（2026-10-15 实测：llvm-cov 下时序变化致
    /// `test_summarize_counts` 只扫到 1 个文件而非 3 个）。
    /// 用进程 id + 原子计数器拼后缀（不用线程 id：同一线程可串行跑多测）。
    fn fake_tree() -> (tempdir_like::Guard, PathBuf) {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let base =
            std::env::temp_dir().join(format!("nt_re_jadx_test_{}_{}", std::process::id(), n));
        let _ = std::fs::remove_dir_all(&base);
        let files: &[(&str, &str)] = &[
            (
                "sources/com/example/Foo.java",
                "package com.example;\npublic class Foo {}\n",
            ),
            (
                "sources/com/example/Bar.java",
                "package com.example;\npublic class Bar {\n void m() {}\n}\n",
            ),
            (
                "sources/org/other/Baz.java",
                "package org.other;\npublic class Baz {}\n",
            ),
            ("resources/AndroidManifest.xml", "<manifest/>\n"),
            ("README", "jadx fake\n"),
        ];
        for (rel, content) in files {
            let p = base.join(rel);
            std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
            std::fs::write(&p, content).expect("write");
        }
        let guard = tempdir_like::Guard(base.clone());
        (guard, base)
    }

    /// 最小 RAII 清理（不引入 tempfile 依赖，符合本仓 minimal-change 惯例）。
    mod tempdir_like {
        use std::path::PathBuf;
        pub struct Guard(pub PathBuf);
        impl Drop for Guard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }

    #[test]
    fn test_summarize_counts_classes_packages_lines() {
        let (_g, base) = fake_tree();
        let sum = summarize_output_dir(&base).expect("fake 树应可解析");
        assert_eq!(sum.class_files, 3, "3 个 .java");
        assert_eq!(sum.packages, 2, "com.example + org.other");
        assert_eq!(
            sum.package_list,
            vec!["com.example".to_string(), "org.other".to_string()],
            "包表按名字序（BTreeSet 确定性）"
        );
        // Foo 2 行 + Bar 4 行 + Baz 2 行 = 8。
        assert_eq!(sum.total_lines, 8);
    }

    #[test]
    fn test_summarize_skips_resources_and_readme() {
        let (_g, base) = fake_tree();
        let sum = summarize_output_dir(&base).expect("fake 树应可解析");
        // resources/ 下的 xml 与根 README 不计入类数。
        assert_eq!(sum.class_files, 3);
    }

    #[test]
    fn test_summarize_missing_dir_is_err_not_empty() {
        let missing =
            std::env::temp_dir().join(format!("nt_re_jadx_absent_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&missing);
        let err = summarize_output_dir(&missing).expect_err("缺失目录必须 Err");
        assert!(
            matches!(err, JadxError::BadOutputDir { .. }),
            "缺失目录报 BadOutputDir 而不是\"0 个类\"的假成功：{err:?}"
        );
    }

    #[test]
    fn test_summarize_file_not_dir_is_err() {
        let f = std::env::temp_dir().join(format!("nt_re_jadx_file_{}", std::process::id()));
        std::fs::write(&f, "x").expect("write");
        let err = summarize_output_dir(&f).expect_err("文件不是目录，必须 Err");
        assert!(matches!(err, JadxError::BadOutputDir { .. }));
        let _ = std::fs::remove_file(&f);
    }

    #[test]
    fn test_summarize_empty_dir_is_ok_with_zero() {
        let d = std::env::temp_dir().join(format!("nt_re_jadx_empty_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("mkdir");
        let sum = summarize_output_dir(&d).expect("空目录是合法输入（0 类）");
        assert_eq!(sum.class_files, 0);
        assert_eq!(sum.packages, 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 反向钉住「只剥一层 sources」：包真叫 `sources.sources.x` 时不许多剥。
    #[test]
    fn test_package_strips_only_one_sources_level() {
        let base = std::env::temp_dir().join(format!("nt_re_jadx_src_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let p = base.join("sources/sources/x/A.java");
        std::fs::create_dir_all(p.parent().unwrap()).expect("mkdir");
        std::fs::write(&p, "class A {}\n").expect("write");
        let sum = summarize_output_dir(&base).expect("应可解析");
        assert_eq!(sum.package_list, vec!["sources.x".to_string()]);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 根下裸 .java 记空串包（不丢弃，数对得上）。
    #[test]
    fn test_bare_java_at_root_counts_with_empty_package() {
        let base = std::env::temp_dir().join(format!("nt_re_jadx_bare_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("mkdir");
        std::fs::write(base.join("Top.java"), "class Top {}\n").expect("write");
        let sum = summarize_output_dir(&base).expect("应可解析");
        assert_eq!(sum.class_files, 1);
        assert_eq!(sum.package_list, vec![String::new()]);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 未安装 jadx 时 `run_jadx` 报 Spawn（fail-closed），且**不 panic**。
    #[test]
    fn test_run_jadx_missing_binary_is_spawn_err() {
        let out = std::env::temp_dir().join(format!("nt_re_jadx_o_{}", std::process::id()));
        let err = run_jadx(
            "__nt_definitely_absent_jadx__",
            Path::new("/nonexistent.apk"),
            &out,
            Duration::from_secs(5),
        )
        .expect_err("不存在的 binary 必须 Err");
        assert!(
            matches!(err, JadxError::Spawn { .. }),
            "报 Spawn 而不是静默跳过：{err:?}"
        );
    }

    /// 写一个假 jadx（shell stub）：按参数 `[-d outdir apk]` 行事。
    /// 真 jadx 不在 CI 机器上，用 stub 测 `run_jadx` 的**分支逻辑**
    /// （成功/空产出/非零退出/超时四条路）。
    /// ⛔ 仅 unix（run-69 windows ledger 首曝 ×4）：夹具是 `#!/bin/sh` 脚本，
    ///   Windows CreateProcess 无法执行 shebang 文本 ⇒ 四个用例在 Windows 结构性
    ///   不可跑；分支逻辑在 unix 全覆盖。Windows 侧补覆盖须另起 `.cmd` 桩批。
    #[cfg(unix)]
    fn fake_jadx_stub(body: &str) -> (tempdir_like::Guard, PathBuf) {
        static SEQ2: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = SEQ2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("nt_re_jadx_stub_{}", n));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let bin = dir.join("jadx");
        std::fs::write(&bin, body).expect("write stub");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perm = std::fs::metadata(&bin).expect("meta").permissions();
            perm.set_mode(0o755);
            std::fs::set_permissions(&bin, perm).expect("chmod");
        }
        (tempdir_like::Guard(dir.clone()), bin)
    }

    /// cargo-mutants 实测漏网（2026-10-15，7 个全在 run_jadx）：
    /// `!success || timed_out` 与 `class_files > 0` 的各路变异全部存活 ⇒
    /// 成功/空产出/失败/超时四条分支零覆盖。以下四条一次补齐。
    #[cfg(unix)]
    #[test]
    fn test_run_jadx_success_path() {
        let (_g, bin) = fake_jadx_stub(
            "#!/bin/sh\nout=\"$2\"\nmkdir -p \"$out/sources/com/x\"\nprintf 'class A {}\\n' > \"$out/sources/com/x/A.java\"\n",
        );
        let apk = std::env::temp_dir().join("nt_re_jadx_fake.apk");
        let out = std::env::temp_dir().join(format!("nt_re_jadx_o_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        let rep = run_jadx(
            &bin.display().to_string(),
            &apk,
            &out,
            Duration::from_secs(30),
        )
        .expect("stub 成功应 Ok");
        assert_eq!(rep.outdir, out);
        let sum = summarize_output_dir(&out).expect("应有产出");
        assert_eq!(sum.class_files, 1);
        let _ = std::fs::remove_dir_all(&out);
    }

    #[cfg(unix)]
    #[test]
    fn test_run_jadx_empty_output_is_err() {
        let (_g, bin) = fake_jadx_stub("#!/bin/sh\nmkdir -p \"$2\"\nexit 0\n");
        let apk = std::env::temp_dir().join("nt_re_jadx_fake.apk");
        let out = std::env::temp_dir().join(format!(
            "nt_re_jadx_e_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let err = run_jadx(
            &bin.display().to_string(),
            &apk,
            &out,
            Duration::from_secs(30),
        )
        .expect_err("0 退出但 0 产出必须 Err（fail-closed）");
        assert!(
            matches!(
                err,
                JadxError::Failed {
                    timed_out: false,
                    ..
                }
            ),
            "空产出是失败而非超时：{err:?}"
        );
        let _ = std::fs::remove_dir_all(&out);
    }

    #[cfg(unix)]
    #[test]
    fn test_run_jadx_nonzero_exit_is_err() {
        let (_g, bin) = fake_jadx_stub("#!/bin/sh\necho boom >&2\nexit 3\n");
        let apk = std::env::temp_dir().join("nt_re_jadx_fake.apk");
        let out = std::env::temp_dir().join(format!(
            "nt_re_jadx_f_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let err = run_jadx(
            &bin.display().to_string(),
            &apk,
            &out,
            Duration::from_secs(30),
        )
        .expect_err("非零退出必须 Err");
        match err {
            JadxError::Failed { timed_out, detail } => {
                assert!(!timed_out);
                assert!(detail.contains("boom"), "stderr 尾部须随附：{detail}");
            }
            other => panic!("应为 Failed，实得 {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&out);
    }

    #[cfg(unix)]
    #[test]
    fn test_run_jadx_timeout_is_err() {
        let (_g, bin) = fake_jadx_stub("#!/bin/sh\nsleep 60\n");
        let apk = std::env::temp_dir().join("nt_re_jadx_fake.apk");
        let out = std::env::temp_dir().join(format!(
            "nt_re_jadx_t_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let err = run_jadx(
            &bin.display().to_string(),
            &apk,
            &out,
            Duration::from_secs(2),
        )
        .expect_err("超时必须 Err");
        assert!(
            matches!(
                err,
                JadxError::Failed {
                    timed_out: true,
                    ..
                }
            ),
            "超时须标 timed_out：{err:?}"
        );
        let _ = std::fs::remove_dir_all(&out);
    }

    #[test]
    fn test_stderr_tail_marks_truncation() {
        assert_eq!(stderr_tail(""), "（无 stderr）");
        assert_eq!(stderr_tail("  boom  "), "boom");
        let long = "x".repeat(900);
        let t = stderr_tail(&long);
        assert!(t.starts_with("…（截断）"), "截断必须标明：{t}");
    }

    /// cargo-mutants 实测漏网（2026-10-15）：`Display::fmt → Ok(default)` 变异
    /// 存活 ⇒ 错误文案零断言。文案是用户排障的唯一线索，值得一条测试。
    #[test]
    fn test_error_display_mentions_kind_and_detail() {
        let e = JadxError::BadOutputDir {
            path: "/nope".to_string(),
            reason: "gone".to_string(),
        };
        let s = format!("{e}");
        assert!(
            s.contains("/nope") && s.contains("gone"),
            "BadOutputDir 须带路径+原因：{s}"
        );

        let e = JadxError::Spawn {
            binary: "jadx".to_string(),
            reason: "not found".to_string(),
        };
        assert!(format!("{e}").contains("jadx"));

        let e = JadxError::Failed {
            timed_out: true,
            detail: "killed".to_string(),
        };
        let s = format!("{e}");
        assert!(
            s.contains("超时") && s.contains("killed"),
            "超时与非超时文案必须可区分：{s}"
        );

        let e = JadxError::Failed {
            timed_out: false,
            detail: "rc=1".to_string(),
        };
        let s = format!("{e}");
        assert!(!s.contains("超时") && s.contains("rc=1"));
    }
}
