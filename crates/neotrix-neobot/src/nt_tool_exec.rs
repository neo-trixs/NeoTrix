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
//! - 用**词法**判定挡不住的形态碰宿主（间接构造的路径 `X=/etc/passwd; cat $X`、
//!   `cd` 之后的相对路径、多层拼接）—— 命令面已补一道词法判定
//!   （`command_escapes_workspace`）：绝对路径 / 上跳 / `~` / `$HOME` /
//!   命令替换 / 解释器 `-c` `-e` 载荷 / `--flag=value` / `file://` 都已判，
//!   但它仍是词法层，不承诺挡住蓄意绕过；
//! - 起后台进程、改系统设置、访问网络；
//! - 在「判定」与「使用」之间做符号链接竞态（TOCTOU）替换路径。
//!
//! ## 回访条件（缺口何时必须补）
//!
//! 出现下面任一需求时，本层不够，必须升级到容器或 OS 级沙箱：
//! - 需要「连 bash 也不能越界」（本层做不到：命令面只有**词法**判定，间接
//!   构造的路径、`cd` 之后的相对路径、名单之外的解释器都看不见）；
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
//!
//! 命令面（bash 命令字符串）此前**一道都没有**：`cat /etc/passwd` 能直接读
//! 宿主文件。本模块的 `command_escapes_workspace` 补的就是这一段 —— 判定
//! 仍是词法的（绝对路径 / 上跳 / `~` / `$HOME` / 解释器载荷 / 选项值 /
//! `file://` / 命令替换），边界写在函数文档的「已知漏判」里。

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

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
    while let Some(parent) = cur.parent() {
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

// ---------------------------------------------------------------------------
// 命令面（bash 命令字符串里自带的路径）
// ---------------------------------------------------------------------------

/// 命令面的路径牢笼：命令字符串里自带的路径越界 ⇒ 逃逸。
///
/// 与 `jail_ok` 的分工：`jail_ok` 判「**工具给的路径参数**」（read/write/edit
/// 的 `path`）落在不落在工作区内；本函数判「**命令里自己写的路径**」——
/// 命令面此前完全不受约束（`cat /etc/passwd` 能直接读宿主文件）。
///
/// 判定口径（**误报要低**）：
/// - **绝对路径**（`/etc/passwd`、`/tmp/x`）：落在工作区外即逃逸；落在工作区
///   内的绝对路径放行（按**真实路径**比，软链接现形）；
/// - **上跳**（`../b`）：以工作区根为基准解析，越过根即逃逸；`a/../b`
///   （解析后仍在区内）放行；
/// - **`~` 开头 / `$HOME` / `${HOME}`**：家目录展开 ⇒ 一律逃逸（即使工作区
///   根恰好就是家目录，也照样判逃逸 —— 保守取向，误报比漏判便宜）；
/// - **解释器内联代码**（`bash`/`sh`/`zsh`/`dash`/`ksh` 的 `-c`，
///   `python`/`python3` 的 `-c`，`perl`/`ruby`/`node` 的 `-e`）：载荷按同一套
///   规则**递归**再判，并额外抽出载荷里「像路径」的连续片段逐个判
///   （`open("/etc/passwd")` 分词后是一个 token，只看 token 首字符会漏）；
/// - **选项值**：只看 `--flag=value` 的 value（`--file=/etc/passwd`）；
///   单横线选项与「值在下一个 token」的写法不解析（见已知漏判）；
/// - **`file://` URL**：按本地路径判（`file:///etc/passwd` ⇒ 逃逸）；
/// - **命令替换**：`$(...)` 与反引号内的文本按同一套规则再判；单引号里的
///   `$(...)` 是字面量，扫描时跳过（`echo '$(date)'` 不误报）；
/// - **搜索命令的模式位**：`grep`/`egrep`/`fgrep`/`rg`/`ag`/`ack` 的第一个
///   位置参数是模式串，不当路径（`grep "/etc/passwd" .` 放行）；
/// - 放行：工作区内的相对路径、无路径参数的命令（`ls`、`echo`）、普通 URL。
///
/// 已知漏判（诚实边界 —— 本层不是沙箱）：
/// - **TOCTOU**：判定与使用之间把路径换成软链接；
/// - `cd` 之后的相对路径（`cd /; cat etc/passwd`）；
/// - 间接构造（`X=/etc/passwd; cat "$X"`）、`eval`、`source`、别名；
/// - 单横线选项与分离式选项值（`--file /etc/passwd`、`-o /tmp/x`）；
/// - 组合短选项（`bash -lc '...'`）、包装命令（`sudo`、`env`、`xargs`）、
///   名单之外的其它解释器；
/// - `file://` 的百分号编码（`%2e%2e`）与远程 host 语义不展开；
/// - `shell_words` 不是完整 shell 解析器：不支持 heredoc / glob 展开 / 别名，
///   也挡不住把路径拆成多段再拼的蓄意绕过。
pub fn command_escapes_workspace(command: &str, workspace: &Path) -> Option<String> {
    command_escapes_inner(command, &absolute(workspace), 0)
}

/// 命令替换的最大递归层数；超过即判逃逸（正常命令不会嵌这么深）。
const MAX_SUBSTITUTION_DEPTH: usize = 8;

/// 已知解释器与其「内联代码」选项。
fn interpreter_flag(program: &str) -> Option<&'static str> {
    match program {
        "bash" | "sh" | "zsh" | "dash" | "ksh" | "python" | "python3" => Some("-c"),
        "perl" | "ruby" | "node" => Some("-e"),
        _ => None,
    }
}

/// 搜索类命令：第一个位置参数是**模式**，不是路径。
fn search_command(program: &str) -> bool {
    matches!(program, "grep" | "egrep" | "fgrep" | "rg" | "ag" | "ack")
}

/// 取命令名（去掉路径前缀：`/bin/bash` ⇒ `bash`）。
fn program_name(token: &str) -> &str {
    token.rsplit('/').next().unwrap_or(token)
}

/// 命令面的递归主体：先扫命令替换，再按 token 判路径。
fn command_escapes_inner(command: &str, root: &Path, depth: usize) -> Option<String> {
    if depth > MAX_SUBSTITUTION_DEPTH {
        return Some(format!(
            "command substitution nesting deeper than {MAX_SUBSTITUTION_DEPTH} levels\n\
             workspace='{}'\n\
             被工作区边界挡住 —— 嵌套过深无法判定，请改用工作区内的相对路径",
            root.display()
        ));
    }
    // 命令替换必须先于分词：分词会按空白把 `$(cat /etc/passwd)` 拆散，
    // 反引号里的引号与空格也会丢边界。
    for body in substitution_bodies(command) {
        if let Some(reason) = command_escapes_inner(&body, root, depth + 1) {
            return Some(reason);
        }
        if let Some(reason) = scan_embedded_paths(&body, root) {
            return Some(reason);
        }
    }
    let tokens = shell_words(command);
    let Some(first) = tokens.first() else {
        return None;
    };
    let program = program_name(first);
    let payload_flag = interpreter_flag(program);
    let mut pattern_pending = search_command(program);
    let mut skip_next = false;
    for (idx, token) in tokens.iter().enumerate() {
        if idx > 0 {
            if skip_next {
                skip_next = false;
                continue;
            }
            // 解释器内联代码：载荷是代码，不是单个路径 ⇒ 走递归 + 片段抽取。
            if payload_flag == Some(token.as_str()) {
                if let Some(payload) = tokens.get(idx + 1) {
                    if let Some(reason) = scan_interpreter_payload(payload, root, depth) {
                        return Some(reason);
                    }
                }
                skip_next = true;
                continue;
            }
            // 搜索命令的模式位：`grep "/etc/passwd" .` 的第二个词是模式串。
            if pattern_pending && !token.starts_with('-') {
                pattern_pending = false;
                continue;
            }
        }
        if let Some(reason) = token_escapes_workspace(token, root) {
            return Some(reason);
        }
    }
    None
}

/// 解释器载荷：shell 载荷按命令再判；其它语言的代码抽路径片段再判。
fn scan_interpreter_payload(payload: &str, root: &Path, depth: usize) -> Option<String> {
    if let Some(reason) = command_escapes_inner(payload, root, depth + 1) {
        return Some(reason);
    }
    scan_embedded_paths(payload, root)
}

/// 从任意文本里抽出「像路径」的连续片段并逐个判（解释器载荷 / 命令替换用）。
///
/// 为什么需要：`open("/etc/passwd")` 分词后是一个 token，首字符是 `o`，
/// 按普通 token 判会被当成工作区内的相对名 ⇒ 必须按字符类切出 `/etc/passwd`。
fn scan_embedded_paths(text: &str, root: &Path) -> Option<String> {
    let mut run = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if is_path_char(c) {
            run.push(c);
        } else if !run.is_empty() {
            if let Some(reason) = embedded_run_escapes(&run, root) {
                return Some(reason);
            }
            run.clear();
        }
    }
    None
}

/// 路径片段可能出现的字符（含 `:` 以便识别 `http://` 这类 URL）。
fn is_path_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '~' | '$' | '{' | '}' | ':')
}

/// 单个路径片段的判定：URL 不是本地路径，`file://` 仍是本地文件。
fn embedded_run_escapes(run: &str, root: &Path) -> Option<String> {
    if run.is_empty() {
        return None;
    }
    if !run.starts_with("file://") && (run.contains("://") || run.starts_with("//")) {
        return None;
    }
    token_escapes_workspace(run, root)
}

/// 单个词（token）的路径判定：越界则给出**可读的理由**。
///
/// 顺序有意：先放掉「明确不是路径」的形态（选项、普通 URL），再看路径形态 ——
/// 这样 `grep -r "http://x" .` 这类命令不会被误判。
fn token_escapes_workspace(token: &str, root: &Path) -> Option<String> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return None;
    }
    // `file://` 是本地文件 URL：它是路径，不是普通 URL。
    if let Some(reason) = file_url_escapes(trimmed, root) {
        return Some(reason);
    }
    // 选项：只有 `--flag=value` 的**值**可能是路径（`--file=/etc/passwd`）。
    if trimmed.starts_with('-') {
        if let Some(value) = long_option_value(trimmed) {
            return token_escapes_workspace(value, root);
        }
        return None;
    }
    // 其余 URL（含 `://` 或协议相对 `//host/x`）：不是文件系统路径。
    if trimmed.contains("://") || trimmed.starts_with("//") {
        return None;
    }
    // 家目录展开：`~user` / `$HOME` / `${HOME}` 都指向工作区外。
    if let Some(kind) = home_expansion(trimmed) {
        return Some(format!(
            "command path '{trimmed}' uses home-directory expansion ({kind}), which resolves \
             outside the workspace root\nworkspace='{}'\n\
             被工作区边界挡住 —— 请改用工作区内的相对路径",
            root.display()
        ));
    }
    // 绝对路径：词法归一后按**真实路径**比（软链接现形）。
    if trimmed.starts_with('/') {
        let resolved = resolve_absolute(trimmed);
        if jail_ok(root, &resolved) {
            return None;
        }
        return Some(escape_reason(trimmed, &resolved, root));
    }
    // 相对路径：挂到工作区根上解析；`..` 越过根 ⇒ 逃逸。
    let Some(resolved) = resolve_relative(root, trimmed) else {
        return Some(format!(
            "command path '{trimmed}' climbs out of the workspace root\nworkspace='{}'\n\
             被工作区边界挡住 —— 请改用工作区内的相对路径",
            root.display()
        ));
    };
    if jail_ok(root, &resolved) {
        return None;
    }
    Some(escape_reason(trimmed, &resolved, root))
}

/// `--flag=value` 的 value；不是这种形状 ⇒ `None`。
fn long_option_value(token: &str) -> Option<&str> {
    let rest = token.strip_prefix("--")?;
    let (_, value) = rest.split_once('=')?;
    Some(value)
}

/// 家目录展开的形态（返回命中的写法，用于理由文案）。
fn home_expansion(token: &str) -> Option<&'static str> {
    if token.starts_with('~') {
        return Some("~");
    }
    if token.contains("${HOME}") {
        return Some("${HOME}");
    }
    if token.contains("$HOME") {
        return Some("$HOME");
    }
    None
}

/// `file://` URL 的本地路径部分按路径判；普通 URL 不归本函数。
///
/// `file:///etc/passwd` ⇒ `/etc/passwd`；`file://localhost/etc/passwd` ⇒
/// `/etc/passwd`；没有路径段的 `file://host` 放行（不碰文件系统）。
fn file_url_escapes(token: &str, root: &Path) -> Option<String> {
    let rest = token.strip_prefix("file://")?;
    let idx = rest.find('/')?;
    token_escapes_workspace(&rest[idx..], root)
}

/// 越界理由（诚实文案）：点名**哪条路径**越界、**工作区根**在哪。
///
/// 排版有意：`workspace=` **单独成行** —— 审计写入面按**行**洗白（命中敏感词
/// 的整行会被替换成 `[redacted]`），根路径单独成行 ⇒ 根路径里带了敏感词时
/// 只丢那一行，**理由行仍然留得住**（理由行里只有路径，没有密钥）。
fn escape_reason(token: &str, resolved: &Path, root: &Path) -> String {
    format!(
        "command path '{token}' resolves to '{}', which is outside the workspace root\n\
         workspace='{}'\n\
         被工作区边界挡住（不是「文件不存在」）—— 请改用工作区内的相对路径",
        resolved.display(),
        root.display()
    )
}

/// 极简 shell 分词（**不是**完整 shell 解析器）。
///
/// 规则：
/// - 空白分隔；单/双引号与反斜杠转义被**脱壳**（引号内的内容照旧参与判定 ——
///   `cat "/etc/passwd"` 必须能判出）；
/// - `>` `<` `&` 是 shell 的**控制符**，当分隔符处理（`echo x>/tmp/f` ⇒ 拆成
///   `echo`、`x`、`/tmp/f` 三个词 ⇒ 重定向目标照样能被看到）。
fn shell_words(command: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        match quote {
            Some('\'') => {
                if c == '\'' {
                    quote = None;
                } else {
                    cur.push(c);
                }
            }
            Some('"') => match c {
                '"' => quote = None,
                '\\' => {
                    if let Some(next) = chars.next() {
                        if next == '"' || next == '\\' {
                            cur.push(next);
                        } else {
                            cur.push('\\');
                            cur.push(next);
                        }
                    }
                }
                _ => cur.push(c),
            },
            // quote 只可能被赋成单引号或双引号（见下面 None 分支），
            // 其余取值按字面字符处理：这一臂让 match 穷尽，编译得过。
            Some(_) => cur.push(c),
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    started = true;
                }
                '\\' => {
                    started = true;
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    }
                }
                '>' | '<' | '&' => {
                    if started {
                        out.push(std::mem::take(&mut cur));
                        started = false;
                    }
                }
                c if c.is_whitespace() => {
                    if started {
                        out.push(std::mem::take(&mut cur));
                        started = false;
                    }
                }
                _ => {
                    started = true;
                    cur.push(c);
                }
            },
        }
    }
    if started {
        out.push(cur);
    }
    out
}

/// 抽出命令替换的内文：`$(...)`（支持嵌套括号）与反引号。
///
/// 单引号里的 `$(...)` / 反引号是**字面量**，shell 不展开 ⇒ 跳过；
/// 双引号里两者都展开 ⇒ 照收。反斜杠转义按 shell 口径跳过下一个字符。
fn substitution_bodies(command: &str) -> Vec<String> {
    let chars: Vec<char> = command.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    let mut quote: Option<char> = None;
    while i < chars.len() {
        let c = chars[i];
        match quote {
            Some('\'') => {
                if c == '\'' {
                    quote = None;
                }
                i += 1;
            }
            Some('"') => match c {
                '\\' => i += 2,
                '"' => {
                    quote = None;
                    i += 1;
                }
                '`' => {
                    let (body, next) = take_backtick(&chars, i + 1);
                    out.push(body);
                    i = next;
                }
                '$' if chars.get(i + 1) == Some(&'(') => {
                    let (body, next) = take_paren(&chars, i + 2);
                    out.push(body);
                    i = next;
                }
                _ => i += 1,
            },
            _ => match c {
                '\\' => i += 2,
                '\'' => {
                    quote = Some('\'');
                    i += 1;
                }
                '"' => {
                    quote = Some('"');
                    i += 1;
                }
                '`' => {
                    let (body, next) = take_backtick(&chars, i + 1);
                    out.push(body);
                    i = next;
                }
                '$' if chars.get(i + 1) == Some(&'(') => {
                    let (body, next) = take_paren(&chars, i + 2);
                    out.push(body);
                    i = next;
                }
                _ => i += 1,
            },
        }
    }
    out
}

/// 反引号内文；`start` 指向开引号之后。返回（内文，闭引号之后的下标）。
fn take_backtick(chars: &[char], start: usize) -> (String, usize) {
    let mut body = String::new();
    let mut j = start;
    while j < chars.len() {
        match chars[j] {
            '\\' if j + 1 < chars.len() => {
                body.push(chars[j + 1]);
                j += 2;
            }
            '`' => return (body, j + 1),
            c => {
                body.push(c);
                j += 1;
            }
        }
    }
    (body, j)
}

/// `$(` 内文；`start` 指向 `(` 之后。括号按层数配对，引号内的括号不算。
fn take_paren(chars: &[char], start: usize) -> (String, usize) {
    let mut body = String::new();
    let mut depth = 1usize;
    let mut quote: Option<char> = None;
    let mut j = start;
    while j < chars.len() {
        let c = chars[j];
        match quote {
            Some('\'') => {
                if c == '\'' {
                    quote = None;
                }
                body.push(c);
                j += 1;
            }
            Some('"') => {
                if c == '\\' && j + 1 < chars.len() {
                    body.push(c);
                    body.push(chars[j + 1]);
                    j += 2;
                } else {
                    if c == '"' {
                        quote = None;
                    }
                    body.push(c);
                    j += 1;
                }
            }
            _ => match c {
                '\\' if j + 1 < chars.len() => {
                    body.push(c);
                    body.push(chars[j + 1]);
                    j += 2;
                }
                '\'' | '"' => {
                    quote = Some(c);
                    body.push(c);
                    j += 1;
                }
                '(' => {
                    depth += 1;
                    body.push(c);
                    j += 1;
                }
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return (body, j + 1);
                    }
                    body.push(c);
                    j += 1;
                }
                _ => {
                    body.push(c);
                    j += 1;
                }
            },
        }
    }
    (body, j)
}

/// 绝对路径的**词法**归一：消掉 `.` 与 `..`（`..` 越过根时停在根）。
fn resolve_absolute(raw: &str) -> PathBuf {
    let mut comps: Vec<OsString> = Vec::new();
    for part in raw.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                comps.pop();
            }
            other => comps.push(OsString::from(other)),
        }
    }
    let mut out = PathBuf::from("/");
    for comp in comps {
        out.push(comp);
    }
    out
}

/// 相对路径以工作区根为基准的**词法**解析；`..` 越过根 ⇒ `None`（逃逸）。
fn resolve_relative(root: &Path, raw: &str) -> Option<PathBuf> {
    let mut comps: Vec<OsString> = Vec::new();
    for comp in root.components() {
        if let Component::Normal(name) = comp {
            comps.push(name.to_os_string());
        }
    }
    let base_len = comps.len();
    for part in raw.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if comps.len() <= base_len {
                    return None;
                }
                comps.pop();
            }
            other => comps.push(OsString::from(other)),
        }
    }
    let mut out = PathBuf::from("/");
    for comp in comps {
        out.push(comp);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{command_escapes_workspace, jail_ok, jail_violation_reason, scrubbed_env};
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
        assert!(!jail_ok(&dir, Path::new("/")), "根目录必须拒");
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

    /// 命令面：命令里自带的路径越界 ⇒ 判逃逸。
    ///
    /// 变异点（**实测过** —— 2026-10-21 在独立副本上逐个摘分支跑）：
    /// - 摘掉「绝对路径分支」（绝对路径一律放行）⇒ 本测试红
    ///   （`cat /etc/passwd` 那条断言）。
    /// - 摘掉「家目录分支」（`~` 一律放行）⇒ 本测试红（`ls ~/x` 那条断言）。
    /// - 摘掉「`..` 越过工作区根 ⇒ 逃逸」⇒ 本测试红，但**只在下面那条
    ///   「工作区根还没建」的断言上**红：`cp a ../b` 那条断言**不红** ——
    ///   根已存在时真实路径判定（canonicalize）已经把 `../b` 判成区外，
    ///   那条断言由它兜住（**实测**：摘掉上跳分支后本测试仍绿）。
    #[test]
    fn command_with_escaping_paths_is_refused() {
        let dir = workspace("cmd-escape");
        // 绝对路径（区外）：读宿主文件的老路。
        assert!(
            command_escapes_workspace("cat /etc/passwd", &dir).is_some(),
            "命令里的区外绝对路径必须判逃逸"
        );
        // 重定向到区外：写宿主文件的老路。
        assert!(
            command_escapes_workspace("echo x > /tmp/f", &dir).is_some(),
            "重定向到区外绝对路径必须判逃逸"
        );
        // 上跳出工作区。
        assert!(
            command_escapes_workspace("cp a ../b", &dir).is_some(),
            "上跳路径必须判逃逸"
        );
        // 工作区根**还没建**时的上跳：这条是「`..` 越过根 ⇒ 逃逸」分支的承重
        // 场景 —— 根不存在时真实路径判定兜不住（resolve_real 会退化成不归一
        // 的绝对路径），只有这条分支能判出越界（生产里首次运行就是这个状态：
        // 判定发生在 create_dir_all 之前）。
        let missing = dir.join("not-created-yet");
        assert!(
            command_escapes_workspace("cp a ../b", &missing).is_some(),
            "工作区根还没建时，上跳也必须判逃逸"
        );
        // 家目录（`~` 展开到工作区外）。
        assert!(
            command_escapes_workspace("ls ~/x", &dir).is_some(),
            "家目录必须判逃逸"
        );
        // 用户家目录里的具体文件。
        assert!(
            command_escapes_workspace("cat /Users/neo/outside.txt", &dir).is_some(),
            "区外的家目录文件必须判逃逸"
        );
        // 引号脱壳后仍要看得出是绝对路径（不能因为加了引号就放过）。
        assert!(
            command_escapes_workspace("cat \"/etc/passwd\"", &dir).is_some(),
            "加引号的区外绝对路径必须判逃逸"
        );
        // 理由要**点名**越界的路径与工作区根（模型据此改用区内相对路径）。
        let reason = command_escapes_workspace("cat /etc/passwd", &dir)
            .unwrap_or_else(|| "缺少理由".to_owned());
        assert!(reason.contains("/etc/passwd"), "{reason}");
        assert!(reason.contains(&dir.display().to_string()), "{reason}");
        assert!(reason.contains("工作区边界"), "{reason}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 命令面：区内路径与无路径命令 ⇒ 不判逃逸（误报要低）。
    ///
    /// 变异点（已实测：摘掉后本测试变红）：把「相对路径分支」里
    /// `resolve_relative` 的越界判定摘掉（相对路径一律判逃逸）⇒ 本测试红
    /// （`cat notes.md` 那条断言）。
    ///
    /// 说明：「选项放行」分支（`-la` 之类）本身**判别力为零** —— 选项形状的
    /// token 既不是绝对路径、也爬不出工作区，摘掉它判定结果不变（实测摘掉
    /// 后本测试仍绿）。它是防御性写法，不是本测试的承重结构。
    #[test]
    fn command_with_paths_inside_workspace_is_allowed() {
        let dir = workspace("cmd-ok");
        let file = dir.join("README.md");
        std::fs::write(&file, b"# hi").expect("write");
        // 工作区内的相对路径。
        assert!(
            command_escapes_workspace("cat notes.md", &dir).is_none(),
            "区内相对路径不该被判逃逸"
        );
        // 工作区内的绝对路径。
        let cmd = format!("cat {}", file.display());
        assert!(
            command_escapes_workspace(&cmd, &dir).is_none(),
            "区内绝对路径不该被判逃逸：{cmd}"
        );
        // 仓库自身的路径（本机存在时才断言，避免把机器路径写死成硬依赖）。
        let repo = Path::new("/Users/neo/Downloads/neotrix");
        if repo.is_dir() {
            let cmd = format!("cat {}/README.md", repo.display());
            assert!(
                command_escapes_workspace(&cmd, repo).is_none(),
                "仓库目录内的绝对路径不该被判逃逸：{cmd}"
            );
        }
        // 解析后仍在区内的上跳（`a/../b`）放行。
        assert!(
            command_escapes_workspace("cat a/../b.txt", &dir).is_none(),
            "解析后仍在区内的上跳不该被判逃逸"
        );
        // 无路径参数的命令。
        for cmd in ["ls", "ls -la", "echo hello world", "echo $USER"] {
            assert!(
                command_escapes_workspace(cmd, &dir).is_none(),
                "无路径参数的命令不该被判逃逸：{cmd}"
            );
        }
        // 注：`echo $HOME` 自 2026-10-22 起判逃逸（家目录展开必然指向区外），
        // 断言在 `home_expansion_is_refused` 里，不在本测试。`$USER` 不是路径。
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 命令面：常见「像路径但不是路径」的形态 ⇒ 不判逃逸。
    ///
    /// 变异点（**实测过** —— 2026-10-21 在独立副本上摘分支跑）：
    /// - 摘掉「URL 放行」分支（含 `://` 或 `//host/x` 就不是本地路径）⇒ 本测试红
    ///   （协议相对 URL `//example.com/x` 会被当成区外绝对路径判成逃逸）；
    /// - 把「相对路径分支」里 `resolve_relative` 的越界判定摘掉（相对路径一律
    ///   判逃逸）⇒ 本测试红（`grep -r "http://x" .` 那条断言）。
    ///
    /// 说明：「选项放行」分支（`-la` 之类）本身**判别力为零** —— 选项形状的
    /// token 既不是绝对路径、也爬不出工作区，摘掉它判定结果不变（实测摘掉
    /// 后本测试仍绿）。它是防御性写法，不是本测试的承重结构。
    #[test]
    fn command_shapes_that_look_like_paths_are_not_flagged() {
        let dir = workspace("cmd-fp");
        // grep 的参数是模式串，不是路径。
        assert!(
            command_escapes_workspace("grep -r \"http://x\" .", &dir).is_none(),
            "URL 不该被判逃逸"
        );
        // 搜索命令的第一个位置参数是模式串（引号脱壳后仍是模式位）。
        assert!(
            command_escapes_workspace("grep \"/etc/passwd\" .", &dir).is_none(),
            "grep 的模式串不该被判逃逸"
        );
        // echo 打印的散文不是路径（整词不以 `/` 开头）。
        assert!(
            command_escapes_workspace("echo \"see /etc/passwd\"", &dir).is_none(),
            "echo 的散文参数不该被判逃逸"
        );
        // 协议相对 URL：开头的 `//` 不是绝对路径（否则会误判成区外绝对路径）。
        assert!(
            command_escapes_workspace("curl //example.com/x", &dir).is_none(),
            "协议相对 URL 不该被判逃逸"
        );
        // sed 的行号参数不是路径。
        assert!(
            command_escapes_workspace("sed -n '1,2p' a.txt", &dir).is_none(),
            "sed 的行号参数不该被判逃逸"
        );
        // 选项（含 `=`）不是路径。
        assert!(
            command_escapes_workspace("git commit -m \"msg\" --author=me", &dir).is_none(),
            "选项不该被判逃逸"
        );
        // 管道与列表连接符不是路径。
        assert!(
            command_escapes_workspace("cat a.txt | grep b && echo done", &dir).is_none(),
            "管道与连接符不该被判逃逸"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 解释器 `-c`/`-e` 的载荷必须递归再判（此前 `bash -c 'cat /etc/passwd'`
    /// 整段被当成一个「引号里的 token」放行）。
    #[test]
    fn interpreter_payloads_are_rechecked() {
        let dir = workspace("cmd-interp");
        for cmd in [
            "bash -c 'cat /etc/passwd'",
            "sh -c 'cat /etc/passwd'",
            "zsh -c 'cat /etc/passwd'",
            "dash -c 'cat /etc/passwd'",
            "ksh -c 'cat /etc/passwd'",
            "python -c 'open(\"/etc/passwd\")'",
            "python3 -c 'open(\"/etc/passwd\")'",
            "perl -e 'open(F, \"/etc/passwd\")'",
            "ruby -e 'File.read(\"/etc/passwd\")'",
            "node -e 'require(\"fs\").readFileSync(\"/etc/passwd\")'",
        ] {
            assert!(
                command_escapes_workspace(cmd, &dir).is_some(),
                "解释器载荷里的区外路径必须判逃逸：{cmd}"
            );
        }
        // 载荷里没有路径时不误报。
        for cmd in [
            "bash -c 'echo hi'",
            "sh -c 'date'",
            "python3 -c 'print(1+1)'",
            "perl -e 'print 1'",
            "ruby -e 'puts 1'",
            "node -e 'console.log(1)'",
        ] {
            assert!(
                command_escapes_workspace(cmd, &dir).is_none(),
                "无路径的解释器载荷不该误报：{cmd}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `--flag=value` 的值可能是路径：只判值，不判整个 token。
    #[test]
    fn option_values_are_checked_like_paths() {
        let dir = workspace("cmd-opt");
        for cmd in [
            "cat --file=/etc/passwd",
            "tee --output=/tmp/evil",
            "cat --file=../outside.txt",
            "cat --path=~/notes.txt",
            "cat --file=file:///etc/passwd",
            "cat --file=$HOME/notes.txt",
        ] {
            assert!(
                command_escapes_workspace(cmd, &dir).is_some(),
                "选项值里的区外路径必须判逃逸：{cmd}"
            );
        }
        for cmd in [
            "git commit -m \"msg\" --author=me",
            "cat --output=out.txt",
            "cat --file=./a.txt",
            "grep -r \"http://x\" .",
        ] {
            assert!(
                command_escapes_workspace(cmd, &dir).is_none(),
                "区内选项值不该误报：{cmd}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `file://` 是本地文件 URL：路径部分必须落在工作区内。
    #[test]
    fn file_urls_are_checked_as_local_paths() {
        let dir = workspace("cmd-fileurl");
        assert!(
            command_escapes_workspace("cat file:///etc/passwd", &dir).is_some(),
            "file:// 指向区外必须判逃逸"
        );
        let inside = format!("cat file://{}", dir.join("notes.txt").display());
        assert!(
            command_escapes_workspace(&inside, &dir).is_none(),
            "file:// 指向区内不该误报：{inside}"
        );
        for cmd in [
            "curl https://example.com/etc/passwd",
            "curl //example.com/etc/passwd",
        ] {
            assert!(
                command_escapes_workspace(cmd, &dir).is_none(),
                "普通 URL 不是本地路径：{cmd}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 命令替换 `$(...)` 与反引号先于分词扫描；单引号里的字面量不误报。
    #[test]
    fn command_substitution_is_scanned() {
        let dir = workspace("cmd-subst");
        for cmd in [
            "echo \"$(cat /etc/passwd)\"",
            "echo $(cat /etc/passwd)",
            "echo `cat /etc/passwd`",
            "echo \"$(ls $HOME)\"",
            "echo \"$(cat file:///etc/passwd)\"",
        ] {
            assert!(
                command_escapes_workspace(cmd, &dir).is_some(),
                "命令替换里的区外路径必须判逃逸：{cmd}"
            );
        }
        for cmd in [
            "echo '$(date)'",
            "echo \"$(date)\"",
            "echo `date`",
            "echo \"$(pwd)\"",
            "echo \"$(git log --oneline -3)\"",
        ] {
            assert!(
                command_escapes_workspace(cmd, &dir).is_none(),
                "无路径的命令替换不该误报：{cmd}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 家目录展开（`~` / `$HOME` / `${HOME}`）一律判逃逸。
    #[test]
    fn home_expansion_is_refused() {
        let dir = workspace("cmd-home");
        for cmd in [
            "cat $HOME/notes.txt",
            "cat ${HOME}/notes.txt",
            "echo $HOME",
            "echo ${HOME}",
            "ls ~/x",
            "ls ~neo/x",
            "cat --file=$HOME/notes.txt",
            "bash -c 'cat $HOME/notes.txt'",
            "echo \"$(cat ${HOME}/notes.txt)\"",
        ] {
            assert!(
                command_escapes_workspace(cmd, &dir).is_some(),
                "家目录展开必须判逃逸：{cmd}"
            );
        }
        // 其它变量不在本规则内（bash 的环境洗白另管，见 scrubbed_env）。
        assert!(
            command_escapes_workspace("echo $USER", &dir).is_none(),
            "非 HOME 变量不该误报"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
