//! # nt-desktop — 桌面应用 authoring 入口（mygo `mygo` CLI + tinyjs `tinyjs` CLI 对位）
//!
//! ```text
//! nt-desktop init <dir> [--template web|service|tauri] [--name N] [--icon <png>]  # 脚手架（含技能文件）
//! nt-desktop validate [--manifest <path>]                    # 目录+manifest+交叉校验
//! nt-desktop gen-client [--manifest <p>] [--out <p>] [--all] # 生成 TS 客户端
//! nt-desktop build [--manifest <p>] [--out <dir>]            # 校验+生成+装配 stage
//! nt-desktop dev [--manifest <p>]                            # 校验+生成+跑 dev_command
//! nt-desktop doctor                                          # 工具链 presence 报告
//! nt-desktop keygen [--out-dir <dir>] [--comment C]          # 更新签名密钥对（需 --features desktop）
//! nt-desktop check-update [--manifest <p>] [--platform P]    # 版本裁决（构件验签在安装时）
//! ```
//!
//! 对位：mygo `init/dev/build/generate/doctor` + tinyjs `new/dev/build/publish`。
//! fail-closed：校验红即停；缺工具只记 note 跳过（mygo distribution 自述行为），
//! 永不伪造产物。退出码：0 成功 / 1 参数、校验、执行或写盘失败（`doctor` 只报告，恒 0）。
//!
//! 落账见 `docs/architecture/ABSORPTION-MYGO-2026-10-13.md` §7。

use neotrix::l1_action::nt_io::nt_io_plugin::nt_desktop_shell::{
    load_manifest, resolve_manifest, validate_manifest, validate_manifest_files, NtClientGen,
    NtDesktopAppManifest,
};
use neotrix::unified_cmd::{render_ts_client, tauri_catalog, validate_catalog, CommandSpec};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn usage() -> &'static str {
    "用法: nt-desktop <init|validate|gen-client|build|dev|doctor|keygen> [选项]\n  init <dir> [--template web|service|tauri] [--name N] [--identifier ID] [--icon <png>]\n  validate [--manifest <path>]\n  gen-client [--manifest <path>] [--out <path>] [--all]\n  build [--manifest <path>] [--out <dir>]\n  dev [--manifest <path>]\n  doctor\n  keygen [--out-dir <dir>] [--comment <text>] (needs --features desktop)\n  check-update [--manifest <path>] [--platform <p>]"
}

fn flag_value(argv: &[String], flag: &str) -> Option<String> {
    argv.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn has_flag(argv: &[String], flag: &str) -> bool {
    argv.iter().any(|a| a == flag)
}

fn default_manifest_path() -> PathBuf {
    PathBuf::from("desktop.toml")
}

/// 读 manifest：`--manifest` 显式优先，否则 `./desktop.toml`。
/// 返回（项目根目录，manifest）。
fn load_project(argv: &[String]) -> Result<(PathBuf, NtDesktopAppManifest), String> {
    let path = flag_value(argv, "--manifest")
        .map(PathBuf::from)
        .unwrap_or_else(default_manifest_path);
    let m = load_manifest(&path)?;
    let root = path
        .parent()
        .map(|p| {
            if p.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                p.to_path_buf()
            }
        })
        .unwrap_or_else(|| PathBuf::from("."));
    Ok((root, m))
}

/// 交叉校验：manifest.commands ⊆ 目录名。未知即漂移（mygo `notBound` 的 authoring 时形态）。
fn cross_check(m: &NtDesktopAppManifest, catalog: &[CommandSpec]) -> Vec<String> {
    let known: HashSet<&str> = catalog.iter().map(|s| s.name.as_str()).collect();
    m.commands
        .iter()
        .filter(|c| !known.contains(c.as_str()))
        .map(|c| format!("manifest command {c:?} is not in the command catalog (drift)"))
        .collect()
}

/// 目录 + manifest + 交叉的全量校验；返回 manifest（供后续步骤复用）。
fn full_validate(root: &Path, m: &NtDesktopAppManifest) -> Result<(), String> {
    let mut errors = validate_catalog();
    errors.extend(validate_manifest(m).errors);
    errors.extend(cross_check(m, &tauri_catalog()));
    if !errors.is_empty() {
        return Err(format!(
            "validate 失败 ({}):\n- {}",
            errors.len(),
            errors.join("\n- ")
        ));
    }
    for n in validate_manifest(m).notes {
        println!("[note] {n}");
    }
    for n in validate_manifest_files(m, root) {
        println!("[note] {n}");
    }
    Ok(())
}

/// gen-client 写盘目标：`--out` 显式 > manifest frontend.bindings > 报错。
fn bindings_target(
    argv: &[String],
    root: &Path,
    m: &NtDesktopAppManifest,
) -> Result<PathBuf, String> {
    if let Some(o) = flag_value(argv, "--out") {
        return Ok(PathBuf::from(o));
    }
    if let Some(f) = &m.frontend {
        if let Some(b) = &f.bindings {
            return Ok(root.join(b));
        }
    }
    Err("gen-client 需要 --out <path>（manifest 里也没有 frontend.bindings）".to_string())
}

fn cmd_validate(argv: &[String]) -> Result<String, String> {
    // 无 --manifest 且默认 desktop.toml 不存在：只校验全局目录（纯 authoring 门）。
    if flag_value(argv, "--manifest").is_none() && !default_manifest_path().exists() {
        let errors = validate_catalog();
        return if errors.is_empty() {
            Ok(format!(
                "validate 通过（无 manifest，只校验全局目录）: {} 条命令",
                tauri_catalog().len()
            ))
        } else {
            Err(format!(
                "validate 失败 ({}):\n- {}",
                errors.len(),
                errors.join("\n- ")
            ))
        };
    }
    let (root, m) = load_project(argv)?;
    full_validate(&root, &m)?;
    Ok(format!(
        "validate 通过: {} 条命令, {} 窗口",
        tauri_catalog().len(),
        m.window.len()
    ))
}

fn cmd_gen_client(argv: &[String]) -> Result<String, String> {
    let catalog = tauri_catalog();
    let (specs, target): (Vec<CommandSpec>, PathBuf) = match load_project(argv) {
        Ok((root, m)) => {
            let cross = cross_check(&m, &catalog);
            if !cross.is_empty() {
                return Err(format!(
                    "gen-client 拒绝（manifest 漂移）:\n- {}",
                    cross.join("\n- ")
                ));
            }
            let specs = if has_flag(argv, "--all") {
                catalog.clone()
            } else {
                let want: HashSet<&str> = m.commands.iter().map(|s| s.as_str()).collect();
                catalog
                    .into_iter()
                    .filter(|s| want.contains(s.name.as_str()))
                    .collect()
            };
            (specs, bindings_target(argv, &root, &m)?)
        }
        Err(_) => {
            let out = flag_value(argv, "--out").ok_or("gen-client 需要 --out <path>")?;
            (catalog, PathBuf::from(out))
        }
    };
    let client = render_ts_client(&specs);
    let changed = NtClientGen::write_if_changed(&target, &client)?;
    if changed {
        Ok(format!(
            "已写入: {} ({} 条命令, {} 字节)",
            target.display(),
            specs.len(),
            client.len()
        ))
    } else {
        Ok(format!("无变化，未写盘: {}", target.display()))
    }
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    let exts: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    for dir in std::env::var_os("PATH")
        .map(|v| std::env::split_paths(&v).collect::<Vec<_>>())
        .unwrap_or_default()
    {
        for ext in exts {
            let p = dir.join(format!("{name}{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn run_shell(cmd: &str, dir: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let mut child_cmd = {
        let mut c = std::process::Command::new("cmd");
        c.arg("/C").arg(cmd);
        c
    };
    #[cfg(not(windows))]
    let mut child_cmd = {
        let mut c = std::process::Command::new("sh");
        c.arg("-c").arg(cmd);
        c
    };
    let status = child_cmd
        .current_dir(dir)
        .status()
        .map_err(|e| format!("执行失败 {cmd:?}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("命令退出码非 0 {cmd:?}: {status}"))
    }
}

fn check_png_magic(path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读 icon {}: {e}", path.display()))?;
    const PNG_MAGIC: &[u8] = &[137, 80, 78, 71, 13, 10, 26, 10];
    if bytes.len() >= 8 && bytes[..8] == *PNG_MAGIC {
        Ok(())
    } else {
        Err(format!("icon {} 不是有效 PNG", path.display()))
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<usize, String> {
    let mut n = 0;
    std::fs::create_dir_all(dst).map_err(|e| format!("mkdir {}: {e}", dst.display()))?;
    let entries = std::fs::read_dir(src).map_err(|e| format!("read_dir {}: {e}", src.display()))?;
    for e in entries {
        let e = e.map_err(|e| format!("entry: {e}"))?;
        let from = e.path();
        let to = dst.join(e.file_name());
        if from.is_dir() {
            n += copy_dir_recursive(&from, &to)?;
        } else {
            std::fs::copy(&from, &to).map_err(|e| format!("copy {}: {e}", from.display()))?;
            n += 1;
        }
    }
    Ok(n)
}

// ─── init 脚手架 ───

const MANIFEST_TEMPLATE: &str = r#"# 注意 TOML 语义：根键（commands/plugins）必须写在任何 [表头] 之前，
# 否则会被吞进上一个表（deny_unknown_fields 会直接报错，见回归测试）。
commands = ["window_close", "read_clipboard", "write_clipboard"]

plugins = ["desktop-shell"]

[app]
name = "{{NAME}}"
identifier = "{{IDENTIFIER}}"
version = "0.1.0"

[frontend]
dir = "frontend"
bindings = "frontend/src/nt_client.ts"

[[window]]
name = "main"
url = "/"
width = 1200
height = 800
"#;

const MANIFEST_TEMPLATE_SERVICE: &str = r#"# 根键在任何 [表头] 之前（TOML 表连续性，见 web 模板注释）。
commands = []

plugins = ["desktop-shell"]

[app]
name = "{{NAME}}"
identifier = "{{IDENTIFIER}}"
version = "0.1.0"
"#;

/// Tauri 工程骨架（`--template tauri` 发射；D1 落定 2026-10-13）。
/// 最小可编译集合：tauri.conf.json + Cargo.toml + build.rs + src/main.rs +
/// capabilities/default.json。main.rs 里 3 条命令与 manifest `commands`
/// 逐一对应（`window_close` 真调窗口 API；剪贴板两条诚实返回未接线错误）。
const TAURI_CONF_JSON: &str = r#"{
  "productName": "{{NAME}}",
  "version": "0.1.0",
  "identifier": "{{IDENTIFIER}}",
  "build": {
    "frontendDist": "../frontend",
    "devUrl": "http://localhost:1420",
    "beforeDevCommand": "",
    "beforeBuildCommand": ""
  },
  "app": {
    "windows": [
      {
        "label": "main",
        "url": "/",
        "width": 1200,
        "height": 800
      }
    ],
    "security": {
      "csp": null
    }
  },
  "bundle": {
    "active": true,
    "targets": "all",
    "icon": []
  }
}
"#;

const TAURI_CARGO_TOML: &str = r#"[package]
name = "app"
version = "0.1.0"
edition = "2021"

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = [] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"

[features]
default = [ "custom-protocol" ]
custom-protocol = [ "tauri/custom-protocol" ]
"#;

const TAURI_BUILD_RS: &str = r#"fn main() {
    tauri_build::build()
}
"#;

const TAURI_MAIN_RS: &str = r#"// 由 `nt-desktop init --template tauri` 生成。命令面以
// `unified_cmd::tauri_catalog` 为准；此处 3 条与 manifest `commands` 逐一对应。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[tauri::command]
fn window_close(window: tauri::Window) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
fn read_clipboard() -> Result<String, String> {
    Err("not wired: 接 tauri-plugin-clipboard-manager".to_owned())
}

#[tauri::command]
fn write_clipboard(_text: String) -> Result<(), String> {
    Err("not wired: 接 tauri-plugin-clipboard-manager".to_owned())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            window_close,
            read_clipboard,
            write_clipboard
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
"#;

const TAURI_CAPABILITY_JSON: &str = r#"{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "default",
  "description": "最小能力集：主窗口 + 默认核心能力",
  "windows": ["main"],
  "permissions": ["core:default"]
}
"#;

/// 占位图标 1x1 透明 PNG（68 字节，CRC 机算有效）。
/// `generate_context!` 编译期硬要 `icons/icon.png` —— 没有它连 check 都过不了。
/// ⛔ 这只是让脚手架可编译的占位：**打包前必须替换为真实图标**，
/// 否则发出去的应用顶着透明图标（validate 暂不拦，已记 P1 待办）。
const TAURI_ICON_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0,
    0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 11, 73, 68, 65, 84, 120, 156,
    99, 96, 0, 2, 0, 0, 5, 0, 1, 122, 94, 171, 63, 0, 0, 0, 0, 73, 69, 78, 68, 174,
    66, 96, 130,
];

const FRONTEND_INDEX: &str = r#"<!doctype html>
<html lang="zh">
<head>
<meta charset="utf-8" />
<title>{{NAME}}</title>
<link rel="stylesheet" href="./src/style.css" />
</head>
<body>
<main>
<h1>{{NAME}}</h1>
<button id="hello">Hello</button>
<pre id="out"></pre>
</main>
<script type="module" src="./src/main.ts"></script>
</body>
</html>
"#;

const FRONTEND_MAIN: &str = r##"import { window_close, read_clipboard, write_clipboard } from "./nt_client";

// nt_client.ts 由 `nt-desktop gen-client` 生成，不要手改。
// 运行环境由宿主提供 window.nt（invoke 桥）；普通浏览器里打开本页时调用会失败——
// 这是预期的：先有宿主，再有页面（fail-closed 落到调用方）。
declare const window: any;

async function call(name: string, ...args: unknown[]): Promise<unknown> {
  if (typeof window.nt?.invoke !== "function") {
    throw new Error(`no host bridge (window.nt.invoke); open this page in the app window`);
  }
  return window.nt.invoke(name, ...args);
}

document.querySelector("#hello")?.addEventListener("click", async () => {
  const out = document.querySelector("#out");
  try {
    await write_clipboard("hello from {{NAME}}");
    const text = await read_clipboard();
    if (out) out.textContent = String(text);
  } catch (e) {
    if (out) out.textContent = `bridge unavailable: ${e}`;
  }
});

document.querySelector("#bye")?.addEventListener("click", async () => {
  await call("window_close");
});

export { window_close, read_clipboard, write_clipboard };
"##;

const FRONTEND_STYLE: &str = r#":root { color-scheme: light dark; }
body { font-family: system-ui, sans-serif; margin: 2rem; }
"#;

const SKILL_TEMPLATE: &str = r#"---
name: nt-desktop
description: Build and modify nt-desktop apps — manifest-driven desktop authoring (init/validate/gen-client/build/dev/doctor/keygen/check-update). Use when working in a project with a desktop.toml, or when the user mentions nt-desktop, desktop.toml, or app UI scaffolding.
---

# Building nt-desktop apps

`desktop.toml` is the single source of truth: app identity, windows, the explicit
command list, plugins, updates, and per-OS overrides (`[os.macos/windows/linux]`,
merged root → OS block → env; env displacing a file value is reported, never silent).

## Commands (only these exist — do not invent others)

| doing | run |
|---|---|
| check everything | `nt-desktop validate` |
| regenerate the TS client | `nt-desktop gen-client` (subset of manifest `commands`; `--all` for full catalog) |
| scaffold a new app | `nt-desktop init <dir> [--template web\|service\|tauri] [--icon <png>]` |
| stage a build | `nt-desktop build` |
| dev loop | `nt-desktop dev` (validate + regenerate + run `dev_command` if set) |
| toolchain report | `nt-desktop doctor` |
| update signing keys | `nt-desktop keygen` (needs `--features desktop`; private key never committed) |
| check for updates | `nt-desktop check-update` (version decision only; artifact crypto verified at install) |

## Project layout

```
desktop.toml          manifest (minimal closed set; full fields are validated, not required)
frontend/             page folder (web template only): index.html + src/main.ts + src/nt_client.ts (generated)
.agents/skills/nt-desktop/SKILL.md   this file
out/                  build staging (generated, gitignored)
```

## Rules

- Red `validate` blocks everything: fix the manifest/catalog first, never `--all` around drift.
- `commands` are explicit names, never globs (`*` is rejected) — pages can only call what is listed.
- Missing tools are reported as skipped notes, never faked into success.
- The generated client (`nt_client.ts`) is never hand-edited; regenerate it.
"#;

const README_TEMPLATE: &str = r#"# {{NAME}}

nt-desktop 脚手架应用（`nt-desktop init` 生成）。

```sh
nt-desktop validate     # 校验 manifest + 命令目录
nt-desktop gen-client   # 重新生成 frontend/src/nt_client.ts
nt-desktop dev          # 校验 + 生成 + 跑 dev_command（若配了）
nt-desktop build        # 装配 out/ stage（缺的平台工具只记 note 跳过）
```

`desktop.toml` 是唯一事实源；`.agents/skills/nt-desktop/SKILL.md` 是 agent 维护纪律。
"#;

const GITIGNORE_TEMPLATE: &str = "out/\n*.log\n.DS_Store\n";

fn sanitize_ident(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

fn cmd_init(argv: &[String]) -> Result<String, String> {
    let dir = argv
        .get(1)
        .ok_or("init 需要 <dir>\n用法: nt-desktop init <dir> [--template web|service|tauri] [--name N] [--icon <png>]")?
        .clone();
    let template = flag_value(argv, "--template").unwrap_or_else(|| "web".to_string());
    if template != "web" && template != "service" && template != "tauri" {
        return Err(format!("未知模板 {template:?}（web|service|tauri）"));
    }
    if flag_value(argv, "--icon").is_some() && template != "tauri" {
        return Err("--icon 仅 tauri 模板可用".to_owned());
    }
    let root = PathBuf::from(&dir);
    if root.exists() {
        let is_empty = root
            .read_dir()
            .map(|mut d| d.next().is_none())
            .unwrap_or(false);
        if !is_empty {
            return Err(format!("目录 {} 已存在且非空", root.display()));
        }
    }
    let default_name = Path::new(&dir)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "myapp".to_string());
    let name = flag_value(argv, "--name").unwrap_or(default_name);
    let identifier = flag_value(argv, "--identifier")
        .unwrap_or_else(|| format!("com.neotrix.{}", sanitize_ident(&name)));
    let fill = |s: &str| {
        s.replace("{{NAME}}", &name)
            .replace("{{IDENTIFIER}}", &identifier)
    };

    std::fs::create_dir_all(&root).map_err(|e| format!("mkdir {}: {e}", root.display()))?;
    let write = |rel: &str, content: &str| -> Result<(), String> {
        let p = root.join(rel);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("mkdir {}: {e}", d.display()))?;
        }
        std::fs::write(&p, content).map_err(|e| format!("write {}: {e}", p.display()))
    };
    let write_bytes = |rel: &str, content: &[u8]| -> Result<(), String> {
        let p = root.join(rel);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("mkdir {}: {e}", d.display()))?;
        }
        std::fs::write(&p, content).map_err(|e| format!("write {}: {e}", p.display()))
    };
    write(
        "desktop.toml",
        &fill(if template == "service" {
            MANIFEST_TEMPLATE_SERVICE
        } else {
            // web 与 tauri 共用含 [[window]] + 3 命令的 manifest；
            // tauri 的差异只在多出的 src-tauri/ 工程文件，不在 manifest  schema。
            MANIFEST_TEMPLATE
        }),
    )?;
    write(".agents/skills/nt-desktop/SKILL.md", SKILL_TEMPLATE)?;
    write("README.md", &fill(README_TEMPLATE))?;
    write(".gitignore", GITIGNORE_TEMPLATE)?;
    if template != "service" {
        write("frontend/index.html", &fill(FRONTEND_INDEX))?;
        write("frontend/src/main.ts", &fill(FRONTEND_MAIN))?;
        write("frontend/src/style.css", FRONTEND_STYLE)?;
    }
    if template == "tauri" {
        // D1 落定（Tauri，2026-10-13）：脚手架发射可编译的最小 Tauri 工程。
        // 命令面以 `unified_cmd::tauri_catalog` 为准；此处 3 条与 manifest 的
        // commands 逐一对应（window_close 真调窗口 API；剪贴板两条诚实返回
        // 未接线错误，等 tauri-plugin-clipboard-manager，不伪造成功）。
        write("src-tauri/tauri.conf.json", &fill(TAURI_CONF_JSON))?;
        write("src-tauri/Cargo.toml", &fill(TAURI_CARGO_TOML))?;
        write("src-tauri/build.rs", TAURI_BUILD_RS)?;
        write("src-tauri/src/main.rs", TAURI_MAIN_RS)?;
        write("src-tauri/capabilities/default.json", TAURI_CAPABILITY_JSON)?;
        write_bytes("src-tauri/icons/icon.png", TAURI_ICON_PNG)?;
        // --icon <png>：用户品牌图标盖掉占位。只认 PNG 签名（8 字节魔数），
        // 非 PNG/不存在即拒绝 —— 打包出去的图标错了就是品牌事故，不静默。
        // 建议 ≥1024px（`sips -g pixelWidth` 自查）；Windows .ico 另立项。
        if let Some(icon_src) = flag_value(argv, "--icon") {
            let raw = std::fs::read(&icon_src)
                .map_err(|e| format!("读图标失败 {icon_src}: {e}"))?;
            const PNG_SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
            if raw.len() < 8 || raw[..8] != PNG_SIG {
                return Err(format!("图标不是 PNG（须 8 字节 PNG 签名）: {icon_src}"));
            }
            write_bytes("src-tauri/icons/icon.png", &raw)?;
        }
        write(".gitignore", &format!("{GITIGNORE_TEMPLATE}src-tauri/target/\n"))?;
    }
    // init 即闭环：脚手架必须当场 validate + 生成客户端（tinyjs "最小闭合集"）。
    let m = load_manifest(&root.join("desktop.toml"))?;
    full_validate(&root, &m)?;
    let specs = {
        let catalog = tauri_catalog();
        let want: HashSet<&str> = m.commands.iter().map(|s| s.as_str()).collect();
        catalog
            .into_iter()
            .filter(|s| want.contains(s.name.as_str()))
            .collect::<Vec<_>>()
    };
    if m.frontend
        .as_ref()
        .and_then(|f| f.bindings.clone())
        .is_some()
    {
        let target = root.join(
            m.frontend
                .as_ref()
                .and_then(|f| f.bindings.clone())
                .unwrap(),
        );
        let client = render_ts_client(&specs);
        NtClientGen::write_if_changed(&target, &client)?;
    }
    Ok(format!(
        "init 完成: {}（模板 {template}，{} 条命令已生成客户端）",
        root.display(),
        specs.len()
    ))
}

fn cmd_build(argv: &[String]) -> Result<String, String> {
    let (root, m) = load_project(argv)?;
    full_validate(&root, &m)?;
    let resolved = resolve_manifest(&m, std::env::consts::OS);
    for d in &resolved.displaced {
        println!("[env] {d}");
    }
    let name = &resolved.merged.name;
    let version = &resolved.merged.version;
    // 客户端进项目（前端构建的前置，如 mygo build 先 generate）。
    if let Some(f) = &m.frontend {
        if let Some(b) = &f.bindings {
            let catalog = tauri_catalog();
            let want: HashSet<&str> = m.commands.iter().map(|s| s.as_str()).collect();
            let specs: Vec<CommandSpec> = catalog
                .into_iter()
                .filter(|s| want.contains(s.name.as_str()))
                .collect();
            let target = root.join(b);
            let client = render_ts_client(&specs);
            NtClientGen::write_if_changed(&target, &client)?;
        }
        if let Some(build_cmd) = &f.build_command {
            println!("[build] 运行前端构建: {build_cmd}");
            run_shell(
                build_cmd,
                &root.join(f.dir.as_deref().unwrap_or("frontend")),
            )?;
        }
    }
    // stage 装配。
    let out_base = flag_value(argv, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("out"));
    let stage = out_base.join(format!("{name}-{version}"));
    std::fs::create_dir_all(&stage).map_err(|e| format!("mkdir {}: {e}", stage.display()))?;
    let mut staged = 0;
    std::fs::copy(root.join("desktop.toml"), stage.join("desktop.toml"))
        .map_err(|e| format!("stage manifest: {e}"))?;
    staged += 1;
    let resolved_json = serde_json::to_string_pretty(&serde_json::json!({
        "name": resolved.merged.name,
        "identifier": resolved.merged.identifier,
        "version": resolved.merged.version,
        "icon": resolved.merged.icon,
        "windows": resolved.merged.windows.len(),
        "commands": resolved.merged.commands,
        "displaced": resolved.displaced,
    }))
    .map_err(|e| format!("resolved json: {e}"))?;
    std::fs::write(stage.join("manifest.resolved.json"), &resolved_json)
        .map_err(|e| format!("stage resolved: {e}"))?;
    staged += 1;
    if root.join("resources").exists() {
        staged += copy_dir_recursive(&root.join("resources"), &stage.join("resources"))?;
    }
    if let Some(f) = &m.frontend {
        if let Some(dist) = &f.dist {
            let dist_dir = root.join(dist);
            if dist_dir.exists() {
                staged += copy_dir_recursive(&dist_dir, &stage.join("frontend"))?;
            } else {
                println!("[note] frontend.dist {dist:?} 不存在，未装配（先跑前端构建）");
            }
        }
    }
    // icon 真检查（显式声明即承诺：坏文件即错，不记 note）。
    if let Some(icon) = &resolved.merged.icon {
        check_png_magic(&root.join(icon))?;
        staged += 1;
    }
    // 平台打包：只做工具链探测 + 诚实 note（mygo 的 "skipped with a note"）。
    for (platform, tool) in [
        ("macOS dmg", "hdiutil"),
        ("Windows installer", "makensis"),
        ("Debian package", "dpkg-deb"),
        ("Tauri bundle", "tauri"),
    ] {
        if find_on_path(tool).is_some() {
            println!("[note] {platform}: 工具 {tool} 在位，原生打包尚未接线——仅 stage（见吸收文档 §7 路线图）");
        } else {
            println!("[note] {platform}: 跳过（缺工具 {tool}）");
        }
    }
    Ok(format!(
        "build stage 完成: {}（{} 个文件/目录）",
        stage.display(),
        staged
    ))
}

fn cmd_dev(argv: &[String]) -> Result<String, String> {
    let (root, m) = load_project(argv)?;
    full_validate(&root, &m)?;
    // 先生成客户端（mygo dev 每次都 regenerate）。
    let target = bindings_target(argv, &root, &m)?;
    let catalog = tauri_catalog();
    let want: HashSet<&str> = m.commands.iter().map(|s| s.as_str()).collect();
    let specs: Vec<CommandSpec> = catalog
        .into_iter()
        .filter(|s| want.contains(s.name.as_str()))
        .collect();
    NtClientGen::write_if_changed(&target, &render_ts_client(&specs))?;
    match m.frontend.as_ref().and_then(|f| f.dev_command.clone()) {
        Some(cmd) => {
            println!("[dev] 运行: {cmd}");
            run_shell(&cmd, &root)?;
            Ok("dev 命令结束".to_string())
        }
        None => Ok(format!(
            "dev 就绪（无 dev_command，客户端已生成: {}）",
            target.display()
        )),
    }
}

fn cmd_doctor() -> Result<String, String> {
    let mut lines = Vec::new();
    for tool in [
        "cargo", "node", "bun", "npx", "gh", "hdiutil", "makensis", "dpkg-deb", "tauri",
    ] {
        match find_on_path(tool) {
            Some(p) => lines.push(format!("ok      {tool} ({})", p.display())),
            None => lines.push(format!("missing   {tool}")),
        }
    }
    Ok(lines.join("\n"))
}

/// 更新签名密钥对（mygo `keygen` + `tauri signer generate` 对位）。
/// 私钥永不进仓库：只写文件 + 打印公钥（贴进 manifest `[updates].public_key`）+ 警告。
#[cfg(feature = "desktop")]
fn cmd_keygen(argv: &[String]) -> Result<String, String> {
    use neotrix::l1_action::nt_io::nt_io_desktop::updater_signing::{PublicKeyInfo, UpdaterSigner};
    let out_dir = flag_value(argv, "--out-dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("nt-update-keys"));
    let comment = flag_value(argv, "--comment").unwrap_or_else(|| "nt-desktop-updater".to_string());
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("mkdir {}: {e}", out_dir.display()))?;
    let kp = UpdaterSigner::keygen(&comment).map_err(|e| e.to_string())?;
    let key_path = out_dir.join("nt-update.key");
    let pub_path = out_dir.join("nt-update.pub");
    std::fs::write(
        &key_path,
        serde_json::to_string_pretty(&kp).map_err(|e| format!("serialize key: {e}"))?,
    )
    .map_err(|e| format!("write {}: {e}", key_path.display()))?;
    // 私钥文件 0600（纪律不能只停在文案里；非 unix 平台无此概念，跳过即如实缺席）。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("chmod {}: {e}", key_path.display()))?;
    }
    let info = PublicKeyInfo {
        public_key: kp.public_key.clone(),
        key_id: kp.key_id.clone(),
        algorithm: "Ed25519".into(),
        comment: kp.comment.clone(),
    };
    std::fs::write(
        &pub_path,
        serde_json::to_string_pretty(&info).map_err(|e| format!("serialize pub: {e}"))?,
    )
    .map_err(|e| format!("write {}: {e}", pub_path.display()))?;
    Ok(format!(
        "keygen 完成:\n- 私钥: {}（⛔ 永不提交，见 .gitignore 建议）\n- 公钥: {}\n- public_key（贴进 [updates]）: {}\n- key_id: {}",
        key_path.display(),
        pub_path.display(),
        kp.public_key,
        kp.key_id
    ))
}

/// 未开 `desktop` feature 时的诚实分支：不断言、不伪造，直接报错。
#[cfg(not(feature = "desktop"))]
fn cmd_keygen(_argv: &[String]) -> Result<String, String> {
    Err("keygen 需要 --features desktop（签名器在 desktop 门后）；其他命令不受影响".to_string())
}

fn fetch_manifest_text(url: &str) -> Result<String, String> {
    if let Some(path) = url.strip_prefix("file://") {
        return std::fs::read_to_string(path).map_err(|e| format!("read {path}: {e}"));
    }
    if url.starts_with("https://") {
        let resp = reqwest::blocking::get(url).map_err(|e| format!("fetch {url}: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("fetch {url}: status {}", resp.status()));
        }
        return resp.text().map_err(|e| format!("read body: {e}"));
    }
    Err(format!("拒绝非 https/file 清单地址 {url:?}（防中间人降级）"))
}

/// 更新检查（只做版本裁决 + 定位构件；构件密码学验证在安装时由 `verify_update`
/// 执行——此处不断言验过签，输出里明示）。
fn cmd_check_update(argv: &[String]) -> Result<String, String> {
    let (_root, m) = load_project(argv)?;
    let u = m.updates.as_ref().ok_or("manifest 没有 [updates]，无处检查")?;
    let url = u
        .url
        .as_ref()
        .ok_or("只支持 updates.url（完整平台清单地址）；github 缩写尚未映射")?;
    let text = fetch_manifest_text(url)?;
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("清单 JSON 解析失败: {e}"))?;
    let candidate = v
        .get("version")
        .and_then(|x| x.as_str())
        .ok_or("清单缺 version 字段")?;
    let cur = semver::Version::parse(&m.app.version)
        .map_err(|e| format!("本地版本 {:?} 非 semver: {e}", m.app.version))?;
    let cand = semver::Version::parse(candidate)
        .map_err(|e| format!("远端版本 {candidate:?} 非 semver: {e}"))?;
    let platform = flag_value(argv, "--platform");
    let platforms = v.get("platforms");
    if let Some(p) = &platform {
        match platforms.and_then(|ps| ps.get(p)) {
            Some(_) => {}
            None => return Err(format!("清单无平台 {p:?}（有: {}）", platforms.map(|ps| ps.to_string()).unwrap_or_default())),
        }
    }
    let artifact = platform
        .as_ref()
        .and_then(|p| platforms.and_then(|ps| ps.get(p)))
        .and_then(|e| e.get("url"))
        .and_then(|x| x.as_str())
        .unwrap_or("(未指定平台，用 --platform 看构件地址)");
    if cand > cur {
        Ok(format!(
            "有更新: {cur} → {candidate}\n构件: {artifact}\n[note] 此处只做版本裁决；构件签名在安装时由 verify_update 验证"
        ))
    } else {
        Ok(format!("已是最新: 本地 {}，远端 {candidate}", m.app.version))
    }
}

fn run(argv: &[String]) -> Result<String, String> {
    match argv.first().map(String::as_str) {
        Some("init") => cmd_init(argv),
        Some("validate") => cmd_validate(argv),
        Some("gen-client") => cmd_gen_client(argv),
        Some("build") => cmd_build(argv),
        Some("dev") => cmd_dev(argv),
        Some("doctor") => cmd_doctor(),
        Some("keygen") => cmd_keygen(argv),
        Some("check-update") => cmd_check_update(argv),
        _ => Err(usage().to_string()),
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    match run(&argv) {
        Ok(msg) => println!("{msg}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let mut d = std::env::temp_dir();
        d.push(format!("nt-desktop-tauri-test-{}-{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// tauri 模板发射最小可编译工程：5 个 src-tauri 文件 + 前端 + 客户端。
    #[test]
    fn init_tauri_template_emits_src_tauri() {
        let dir = tmpdir("t1");
        let s = dir.to_string_lossy().to_string();
        let msg = cmd_init(&[
            "init".to_string(),
            s,
            "--template".to_string(),
            "tauri".to_string(),
            "--name".to_string(),
            "demo".to_string(),
            "--identifier".to_string(),
            "com.example.demo".to_string(),
        ])
        .expect("init tauri");
        assert!(msg.contains("tauri"), "{msg}");
        for rel in [
            "desktop.toml",
            "src-tauri/tauri.conf.json",
            "src-tauri/Cargo.toml",
            "src-tauri/build.rs",
            "src-tauri/src/main.rs",
            "src-tauri/capabilities/default.json",
            "src-tauri/icons/icon.png",
            "frontend/index.html",
            "frontend/src/nt_client.ts",
        ] {
            assert!(dir.join(rel).exists(), "缺文件 {rel}");
        }
        // tauri.conf 是合法 JSON 且 identifier 透传
        let conf = std::fs::read_to_string(dir.join("src-tauri/tauri.conf.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&conf).expect("tauri.conf 合法 JSON");
        assert_eq!(v["identifier"], serde_json::json!("com.example.demo"));
        assert_eq!(v["productName"], serde_json::json!("demo"));
        // main.rs 含 3 命令 + handler 注册（与 manifest commands 逐一对应）
        let main_rs = std::fs::read_to_string(dir.join("src-tauri/src/main.rs")).unwrap();
        for cmd in [
            "window_close",
            "read_clipboard",
            "write_clipboard",
            "invoke_handler",
            "generate_handler",
        ] {
            assert!(main_rs.contains(cmd), "main.rs 缺 {cmd}");
        }
        // 剪贴板两条诚实返回未接线（不伪造成功）
        assert!(main_rs.contains("not wired"), "桩必须诚实标注未接线");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 未知模板拒绝，且错误提示列出 tauri。
    #[test]
    fn init_unknown_template_rejected() {
        let dir = tmpdir("t2");
        let s = dir.to_string_lossy().to_string();
        let err = cmd_init(&["init".to_string(), s, "--template".to_string(), "nope".to_string()])
            .unwrap_err();
        assert!(err.contains("tauri"), "错误提示须列出 tauri: {err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// --icon：合法 PNG 原样拷入覆盖占位。
    #[test]
    fn init_tauri_icon_copies_png_bytes() {
        let dir = tmpdir("t3");
        let _s = dir.to_string_lossy().to_string();
        // 用模板自带占位字节当合法 PNG 输入（68 字节有效 PNG）。
        let src = dir.join("src.png");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&src, TAURI_ICON_PNG).unwrap();
        let srcs = src.to_string_lossy().to_string();
        // 注意：init 要求目录为空 —— 先把 src.png 放隔壁。
        let out = tmpdir("t3out");
        let outs = out.to_string_lossy().to_string();
        cmd_init(&[
            "init".to_string(),
            outs,
            "--template".to_string(),
            "tauri".to_string(),
            "--icon".to_string(),
            srcs,
        ])
        .expect("init --icon");
        let got = std::fs::read(out.join("src-tauri/icons/icon.png")).unwrap();
        assert_eq!(got, TAURI_ICON_PNG, "必须原样拷入，不转码不压缩");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&out);
    }

    /// --icon 三拒：不存在 / 非 PNG / 非 tauri 模板。
    #[test]
    fn init_icon_rejects_bad_inputs() {
        let dir = tmpdir("t4");
        let s = dir.to_string_lossy().to_string();
        // 不存在
        let err = cmd_init(&[
            "init".to_string(),
            s.clone(),
            "--template".to_string(),
            "tauri".to_string(),
            "--icon".to_string(),
            "/nonexistent/x.png".to_string(),
        ])
        .unwrap_err();
        assert!(err.contains("读图标失败"), "{err}");
        // 非 PNG
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"hello").unwrap();
        let txt = dir.join("a.txt").to_string_lossy().to_string();
        let out = tmpdir("t4out");
        let outs = out.to_string_lossy().to_string();
        let err = cmd_init(&[
            "init".to_string(),
            outs.clone(),
            "--template".to_string(),
            "tauri".to_string(),
            "--icon".to_string(),
            txt,
        ])
        .unwrap_err();
        assert!(err.contains("不是 PNG"), "{err}");
        // 非 tauri 模板 + --icon
        let out2 = tmpdir("t4out2");
        let outs2 = out2.to_string_lossy().to_string();
        let err = cmd_init(&[
            "init".to_string(),
            outs2,
            "--template".to_string(),
            "web".to_string(),
            "--icon".to_string(),
            "/tmp/x.png".to_string(),
        ])
        .unwrap_err();
        assert!(err.contains("仅 tauri"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&out);
        let _ = std::fs::remove_dir_all(&out2);
    }
}
