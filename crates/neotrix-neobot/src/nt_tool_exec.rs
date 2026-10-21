//! `nt_tool_exec` — 工具执行的**路径牢笼 + 环境洗白**层。
//!
//! ## 背景
//!
//! neobot 的工具（bash / 文件读写）此前在**桌面主进程内**执行：策略层只判
//! 「该不该做」，没有任何「做在哪、看得见什么」的约束。装一个会乱删宿主文件的
//! 工具就能伤到用户机器。本模块补的是执行期的**位置约束**这一层。
//!
//! ## 这层是什么、不是什么
//!
//! 是：
//! - **路径牢笼**：目标必须落在工作区内，按**真实路径**判定（软链接现形，
//!   不存在的目标按最近的已存在祖先判定）；
//! - **环境洗白**：子进程只拿到白名单变量，`HOME`/`TMPDIR` 指向工作区，
//!   其余一律不继承（宿主密钥不进子进程）。
//!
//! 不是：容器、不是 OS 级沙箱、不是 namespace/seccomp 隔离。装在用户机器上的
//! 工具仍然可以：
//! - 用 bash 里的**绝对路径**访问工作区外的任何文件（命令面不在路径牢笼内，
//!   牢笼只管工具的路径参数）；
//! - 起后台进程、改系统设置、访问网络；
//! - 在「判定」与「使用」之间做符号链接竞态（TOCTOU）替换路径。
//!
//! ## 回访条件（缺口何时必须补）
//!
//! 出现下面任一需求时，本层不够，必须升级到容器或 OS 级沙箱：
//! - 需要「连 bash 也不能越界」（本层做不到：命令面不受路径牢笼约束）；
//! - 需要「装第三方 MCP server，但不许它碰宿主文件系统」（MCP server 是
//!   独立进程，不走本模块的环境洗白）；
//! - 需要可审计的「这次执行碰过哪些 inode」（本层只判路径，不追踪访问）。
//!
//! 本机自用口径下，本层是**够用且诚实**的边界：它挡住的是「模型把路径写错、
//! 写野」这一类最常见的误伤，不承诺挡住「工具蓄意破坏」。
//!
//! ## 与既有 jail 的关系
//!
//! 仓里已有两道 jail，各管一段，本模块是第三道：
//! - `nt_policy::is_jailbreak_path`：**词法**判定（`/etc/passwd`、`..`、`~`），
//!   在策略层判「该不该做」；
//! - `nt_agent::join_workspace`：**词法**判定，执行层再拼一次（双保险）；
//! - 本模块：**真实路径**判定（解析软链接后是否仍在工作区内）。
//!
//! 前两道挡不住「工作区里的软链接指向工作区外」——本模块挡的正是这一种。

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// 目标是否落在工作区内（按**真实路径**判定）。
///
/// 判定口径：
/// - 工作区根与目标都先 `canonicalize`（解析软链接）；
/// - 目标不存在时（新建文件走这条路），核验到**最近的已存在祖先**：
///   祖先在内即认为安全，因为真正落盘的位置就在那个祖先之下；
/// - 目标存在但是软链接时，链接目标在区外即拒（链接现形）。
///
/// 返回 `false` 只说明「不在工作区内」，**不代表**「文件不存在」——两件事
/// 的修复动作不同，调用方的文案必须分开说。
pub fn jail_ok(workspace: &Path, target: &Path) -> bool {
    let root = resolve_real(workspace);
    let real = resolve_real(target);
    real.starts_with(&root)
}

/// 越界时的**诚实文案**：说清「被工作区边界挡住」，而不是「文件不存在」。
///
/// 两个说法的后果完全不同：说「不存在」，模型会去换路径、再试一次；
/// 说「被边界挡住」，模型该做的是**改用工作区内的相对路径**。
pub fn jail_violation_reason(workspace: &Path, target: &Path, rel: &str) -> String {
    format!(
        "path '{rel}' resolves to '{}', which is outside the workspace root '{}': \
         被工作区边界挡住（不是「文件不存在」）—— 请改用工作区内的相对路径",
        target.display(),
        workspace.display()
    )
}

/// 给子进程用的**洗白环境**（白名单 + `HOME`/`TMPDIR` 指向工作区）。
///
/// 白名单（其余一律不继承）：
/// - 原样继承：`PATH` `LANG` `LC_ALL` `LC_CTYPE` `TERM` `TZ` `USER` `LOGNAME`；
/// - 改写指向：`HOME` ⇒ 工作区根，`TMPDIR`/`TEMP` ⇒ 工作区下的 `.tmp`。
///
/// 为什么不继承 `HOME` 原值：子进程写「家目录」（`~/.cache`、`~/notes`）是
/// 最常见的落盘路径，不改写就等于把工作区的边界又漏开一个口子。
/// 代价是用户级的 dotfile 配置（`~/.gitconfig` 等）对子进程不可见 —— 这是
/// 刻意的隔离取舍，不是缺陷。
///
/// 注意：返回的是**键值对**而不是 `HashMap`，因为「同一个键出现两次」在这里
/// 没有意义，而顺序稳定便于测试与复现。
pub fn scrubbed_env(workspace: &Path) -> Vec<(String, String)> {
    /// 原样继承的键。
    const INHERIT: &[&str] = &[
        "PATH", "LANG", "LC_ALL", "LC_CTYPE", "TERM", "TZ", "USER", "LOGNAME",
    ];
    let mut out: Vec<(String, String)> = Vec::with_capacity(INHERIT.len() + 3);
    for key in INHERIT {
        if let Ok(value) = std::env::var(key) {
            if !value.is_empty() {
                out.push(((*key).to_owned(), value));
            }
        }
    }
    // 家目录与临时目录都指回工作区：子进程的落盘留在边界之内。
    let home = workspace.to_path_buf();
    let tmp = workspace.join(".tmp");
    out.push(("HOME".to_owned(), home.to_string_lossy().into_owned()));
    out.push(("TMPDIR".to_owned(), tmp.to_string_lossy().into_owned()));
    out.push(("TEMP".to_owned(), tmp.to_string_lossy().into_owned()));
    out
}

/// 工作区内供子进程用的临时目录名（`scrubbed_env` 的 `TMPDIR` 落点）。
pub const SCRUB_TMP_DIR: &str = ".tmp";

/// 解析真实路径：能 `canonicalize` 就用它；否则核验到最近的**已存在祖先**，
/// 再把余下的路径段接回去。
///
/// 「最近已存在祖先」这条路是新建文件的常规路径：目标本身还不存在，
/// 但它的父目录在不在工作区内是可以判定的。
fn resolve_real(path: &Path) -> PathBuf {
    if let Ok(real) = path.canonicalize() {
        return real;
    }
    let mut tail: Vec<OsString> = Vec::new();
    let mut cur = path;
    loop {
        let Some(parent) = cur.parent() else {
            break;
        };
        if parent == cur {
            break;
        }
        if let Some(name) = cur.file_name() {
            tail.push(name.to_os_string());
        }
        cur = parent;
        if let Ok(real) = cur.canonicalize() {
            let mut out = real;
            for part in tail.iter().rev() {
                out.push(part);
            }
            return out;
        }
    }
    // 连最近的已存在祖先都 canonicalize 不了（路径全不存在）：退化成绝对化，
    // 至少能比出「在不在同一个根下」。
    absolute(path)
}

/// 相对路径补成绝对路径（不解析软链接；只是兜底比较用）。
fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    match std::env::current_dir() {
        Ok(cwd) => cwd.join(path),
        Err(_) => path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::{jail_ok, jail_violation_reason, scrubbed_env};
    use std::path::Path;

    fn workspace(tag: &str) -> std::path::PathBuf {
        let dir = crate::nt_testutil::temp_dir(&format!("nt-tool-exec-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    #[test]
    fn inside_workspace_is_allowed_and_outside_is_refused() {
        let dir = workspace("basic");
        let inside = dir.join("notes.txt");
        std::fs::write(&inside, b"x").expect("write");
        assert!(jail_ok(&dir, &inside), "工作区内的文件必须放行");
        // 不存在但**在区内**的目标（新建文件的常规路径）也放行。
        assert!(
            jail_ok(&dir, &dir.join("sub/new.txt")),
            "区内的新文件（父目录存在）必须放行"
        );
        // 区外一律拒。
        assert!(!jail_ok(&dir, Path::new("/etc/passwd")), "绝对路径必须拒");
        assert!(!jail_ok(&dir, &dir.join("../escape.txt")), "上一级必须拒");
        assert!(!jail_ok(&dir, &Path::new("/")), "根目录必须拒");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn symlink_out_of_workspace_is_refused() {
        // 软链接逃逸是词法 jail 挡不住的那一种：本门必须让它现形。
        let dir = workspace("symlink");
        let outside = workspace("symlink-target");
        let secret = outside.join("secret.txt");
        std::fs::write(&secret, b"secret").expect("write");
        let link = dir.join("link.txt");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&secret, &link).expect("symlink");
        #[cfg(not(unix))]
        std::fs::write(&link, b"not-a-symlink").expect("write");
        #[cfg(unix)]
        assert!(
            !jail_ok(&dir, &link),
            "指向区外的软链接必须拒（词法 jail 挡不住这一种）"
        );
        // 指向区内的软链接放行（不是「见软链接就拒」）。
        let inner = dir.join("inner.txt");
        std::fs::write(&inner, b"ok").expect("write");
        let inner_link = dir.join("inner-link.txt");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&inner, &inner_link).expect("symlink");
        #[cfg(unix)]
        assert!(jail_ok(&dir, &inner_link), "指向区内的软链接必须放行");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn violation_reason_says_boundary_not_missing_file() {
        let dir = workspace("reason");
        let reason = jail_violation_reason(&dir, Path::new("/etc/passwd"), "../etc/passwd");
        assert!(reason.contains("工作区边界"), "{reason}");
        assert!(reason.contains("不是「文件不存在」"), "{reason}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scrubbed_env_keeps_whitelist_and_redirects_home() {
        let dir = workspace("env");
        std::env::set_var("NEOBOT_TEST_ONLY_SECRET", "s3cr3t-marker");
        let env = scrubbed_env(&dir);
        std::env::remove_var("NEOBOT_TEST_ONLY_SECRET");
        let keys: Vec<&str> = env.iter().map(|(k, _)| k.as_str()).collect();
        assert!(keys.contains(&"PATH"), "PATH 必须留（否则子进程找不到命令）：{keys:?}");
        assert!(keys.contains(&"HOME"), "HOME 必须显式给（指向工作区）：{keys:?}");
        assert!(keys.contains(&"TMPDIR"), "TMPDIR 必须显式给：{keys:?}");
        assert!(
            !keys.contains(&"NEOBOT_TEST_ONLY_SECRET"),
            "白名单之外的变量一律不继承：{keys:?}"
        );
        let home = env.iter().find(|(k, _)| k == "HOME").map(|(_, v)| v.clone());
        assert_eq!(home.as_deref(), Some(dir.to_string_lossy().as_ref()));
        let tmp = env.iter().find(|(k, _)| k == "TMPDIR").map(|(_, v)| v.clone());
        assert_eq!(
            tmp.as_deref(),
            Some(dir.join(".tmp").to_string_lossy().as_ref()),
            "TMPDIR 必须落在工作区内"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
