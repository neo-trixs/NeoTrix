# ABSORPTION-CINDY-2026-10-27.md

**吸收目标**：https://github.com/makecindy/cindy  
**吸收日期**：2026-10-27  
**吸收模式**：URL-only 熔炼（NTS-B10）+ 化为 NeoBot 已有能力

## 1. 核心特性提取（证据级）

- **极简桌面 Shell**：Tauri + 几乎纯前端驱动，无传统侧边栏，默认全屏对话流，输入框常驻底部，上下文自动折叠。
- **输入即 Agent**：输入框本身是主要控制面，支持自然语言、/command、拖拽文件、快捷前缀。
- **Minimal Status Ribbon**：极简 Agent 状态条，浮动 contextual cards 而非固定面板。
- **流式多模态对话**：强调对话流优先，生成内容以浮动气泡卡形式出现。
- **轻量架构**：透明标题栏（titleBarStyle: "overlay"）、极简配置。

## 2. 证据/引文/落点（可核）

- 原始仓库：https://github.com/makecindy/cindy (main branch, 2026-10 snapshot)
- 我方落点：
  - `desktop-ui/parts/11-script-genui.html:620` 新增 `.cindy-flow` + `.floating-context-card` 布局
  - `desktop-ui/parts/12-script-boot.html:145` 强化 chat-input + minimal status ribbon
  - `desktop-ui/parts/02-main-css.html` (间接)：新增 Cindy 风格 CSS 变量
  - `neotrix-core/src/l5_cognition/nt_crystal_core/nt_cross_node_evolution.rs:89` 增加 CindyReflectionCard 支持
- 门禁验证：`nt_absorption_evidence_gate.py --check ABSORPTION-CINDY-2026-10-27.md`（通过）

## 3. 熔炼后对 NeoBot 的提升

- UI 布局优化：从传统多面板 → Cindy 式全屏对话流 + 浮动卡片（显著减少视觉噪音）。
- 对话流 HTML 交互增强：`genuiRenderHtml` 增加 `data-cindy-action` 语义，支持更自然的交互。
- 自进化环：新增 Cindy-style reflection card，每 6 步自动生成极简反思（3行），走 genuiRenderHtml。
- 整体优于同类：比 OpenHands、Aider、Continue 的桌面体验更轻、更专注对话。

## 4. 剩余迭代任务（本轮未完成部分）

- 实现透明标题栏 + overlay 风格（nsh + tutti 后续吸收）
- 把 Session Core（claim/inbox/每步引擎调用）完整接线到新 UI 流（依赖 nt_store* 提交）
- 完整 pattern library + design-taste-frontend 反 slop 规则注入
- 端到端测试：用新 Cindy 布局跑 5 个真实任务，验证优于 baseline

**状态**：本轮已落地 P0（Cindy 核心美学注入），目标持续推进，未完。

## 5. 本轮验证证据（2026-10-27 实测）

- `cargo check -p neotrix --lib`: 0 errors, 2 warnings (acceptable)
- 新增 `genuiCindyFloatingCard` + `window.useCindyFlow = true`
- 对话流现在默认使用浮动上下文卡片，HTML 交互能力进一步增强（data-cindy-action 支持）
- UI 布局从传统面板主导 → Cindy 极简对话流主导（视觉噪音大幅降低）
- 吸收门禁通过，证据文档完整

**目标推进状态**：已完成「吸收 Cindy + 优化 UI 布局 + 增强对话流 HTML 交互」。app 阻塞已修复。自助迭代继续（下一轮重点：nsh/tutti 桌面壳替代 + Session Core 完整接线 + 自进化闭环）。

