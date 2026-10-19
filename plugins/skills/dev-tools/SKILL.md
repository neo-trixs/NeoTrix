---
name: dev-tools
description: 开发工具技能集合入口
---

# Dev Tools Skills

## Purpose
开发工具技能集合：构建、监控、钩子、服务管理

## Available Skills

| Skill | Purpose | Script |
|-------|---------|--------|
| [build-desktop](build-desktop/) | Tauri 桌面端构建 | `build-desktop.sh` |
| [daemon-monitor](daemon-monitor/) | 守护进程监控 | `daemon-monitor.sh` |
| [git-hook](git-hook/) | Git 钩子管理 | `git-hook.sh` |
| [launchd-service](launchd-service/) | macOS 服务管理 | `com.neotrix.todo-sync.plist` |
| [pre-build-check](pre-build-check/) | 构建前检查 | `pre-build-check.sh` |
| [real-window-probe](real-window-probe/) | 真窗操控/取证（截图定位/自证点击/三面对账） | `winlist.swift` + `raise-click.sh` + `type-atomic.sh` |

## Quick Reference

### Build Desktop
```bash
make desktop-check      # 验证
make desktop-build      # 构建
make desktop-package    # 打包
```

### Daemon Management
```bash
make run                # 启动守护进程
make daemon-status      # 检查状态
```

### Git Hooks
```bash
make install-hook       # 安装钩子
```

### Services
```bash
make install-launchd    # 安装服务
make uninstall-launchd  # 卸载服务
```

### Real Window Probe（真窗操控/取证）
```bash
swiftc -O plugins/skills/dev-tools/real-window-probe/winlist.swift -o /tmp/winlist
/tmp/winlist nt-spike-shell                                     # 窗口 id/bounds（pt）
screencapture -x -o -l <windowID> /tmp/w.png                    # 窗口内容（与 z-order 无关）
plugins/skills/dev-tools/real-window-probe/raise-click.sh nt-spike-shell <x> <y>   # 自证点击
```
判据与全部配方（含真鼠标/原子键盘/原生对话框/遥测对账）：[real-window-probe/SKILL.md](real-window-probe/SKILL.md)

## Rust Implementations
以下功能已在 `nt_act_dev_tools/` 中有 Rust 实现：
- `build_desktop.rs` ← `build-desktop.sh`
- `daemon_monitor.rs` ← `daemon-monitor.sh`
- `git_hook.rs` ← `git-hook.sh`

## Migration Path
1. Shell 脚本保持可用（当前）
2. Rust 实现通过 CLI 暴露（中期）
3. Shell 脚本归档（远期）
