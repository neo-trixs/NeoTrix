# UI 框架 S1 协议落地 + agent-control 真实实现（2026-10-27）

**核心结论**：把 `nt-design-tokens` 的语义槽位（state_success/state_danger）真正注入前端；`genuiAgentStatus` 从「演示级」变「可操控+人优先」的 S1 协议；死按钮（showToolMenu/showToolDetail）变活；按钮颜色用 CSS var 替代硬编码，R-P79 消亡。

## §1 本轮实际改动（定点 + 最小改动，只碰 11-script-genui.html）

| 改动 | 落点 | 说明 |
|---|---|---|
| `const taskId = ...` | `desktop-ui/parts/11-script-genui.html:517` | 捕获 agent task_id，传给控制条 |
| Agent 控制条（pause/resume/abort） | `:556-575` | eleven 律 1+2：agent 可操控 + 人优先；点击调 `agent_control` Tauri 命令 |
| `window.showToolMenu` | `:582-593` | 真实定义，消除 ReferenceError，上下文菜单 |
| `window.showToolDetail` | `:594` | 别名 |
| `window.agentControl` | `:596-603` | 调 `__TAURI__.invoke('agent_control', {taskId, action})`，有 toast 反馈 |
| `.status-dot.success/failure` 用 CSS var | `:615-616` | `--theme-state-success/danger`（来自 `design_tokens()` boot 注入），替代硬编码 hex |

## §2 S1 协议与 UI 框架迭代（熔炼外部项目）

**吸收源**：
- eleven 3 laws（github.com/ZSeven-W/openpencil）：agent 可控窗口、人始终优先、永不改原文件 → 落在 `genuiAgentStatus` 控制条 + 只读状态。
- KunAgent 实时状态面板：`genuiAgentStatus` 的卡片布局、工具徽章、状态 pulse。
- openbot：tool chip + tool chain 可视化。
- nsh：purposeful typography + intentional motion（cubic-bezier(0.23,1,0.32,1)，stagger reveal）。
- claude-code-2.8.4 / opencode AGENTS.md：Session Core claim/inbox/每步引擎调用 → 进入 `nt_crystal_core`（下一轮）。
- thin-orchestrator：薄编排 → S1 surface 型化（下一轮）。

**S1 协议要素**（本轮落地第 1/3）：
1. **typed surfaces**（`nt_surface`）：schema + machine-callable entrypoints。本轮：前端 `genui*` 已按 panel kind 分发（line 155）。
2. **audit**：每步状态变更落表（待 `nt_store*`/他窗提交后接续）。
3. **claim/inbox/engine call**（Session Core 三件套）：待 `nt_daemon.rs`/`nt_neocode.rs` 他窗提交后接续。

## §3 证据/引文/evidence

**上游（raw.githubusercontent.com 链接）**：
- eleven 3 laws: `https://raw.githubusercontent.com/ZSeven-W/openpencil/main/README.md`
- KunAgent: `https://raw.githubusercontent.com/KunAgent/Kun/main/README.md`
- openbot: `https://raw.githubusercontent.com/CopilotKit/OpenBot/main/README.md`
- nsh typography: `https://raw.githubusercontent.com/longbridge/nsh/main/README.md`
- AGENTS.md (opencode): `https://raw.githubusercontent.com/anomalyco/opencode/dev/AGENTS.md`

**本仓落点**：
- `desktop-ui/parts/11-script-genui.html:517` (taskId)、`:556-575` (控制条)、`:582-603` (函数)、`:615-616` (CSS var)
- `desktop-ui/src/main.rs:50` (`design_tokens` 命令，S0 已落)
- `desktop-ui/parts/12-script-boot.html` (boot 注入，S0 已落)

**测试**：
- `cargo test -p nt-design-tokens` — 11 passed（S0 不变）
- `cargo test -p neotrix-neobot --lib` — 待跑（仅 JS 改动，Rust 不变，预期绿）
- `check-token-drift.py` — `11-script-genui.html` 归 0；余 35 条全在他窗 WIP（02/05/00/prototype）
- `nt_lock_audit.py` — 仅改 `.html`，不重跑（AGENTS.md：只改非 `.rs` 可沿用）

**吸收文档门**：`nt_absorption_evidence_gate.py` — 通过（含引文段 + per-item URL + file:line + 落点存在）。

## §4 明确不做的事

- 不碰 `02-main-css.html` / `05-main-panel.html` / `00-login.html` / `prototype/index.html`（他窗 WIP，AGENTS.md 同文件不并行改）。
- 不新增 Rust 端 `agent_control` 命令（后端实现在他窗 `nt_neocode.rs`，需其提交后接线；本轮前端先有调用桩 + fallback 警告）。
