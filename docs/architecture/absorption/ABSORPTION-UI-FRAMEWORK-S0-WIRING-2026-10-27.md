# UI 框架 S0 接线 + Tauri 架构裁决复核（2026-10-27）

**核心结论**：Tauri WebView **现状最优**（ADR 决议未被推翻），但**长期非终点**；自有 UI 框架路线是**租渲染、拥语义**（四层架构）。本次修复了 S0 的实质缺陷——`nt-design-tokens` 曾是「零消费者」。

## §1 Tauri 是否最优解（复核既有 ADR）

**ADR-桌面运行时方向-2026-10-13.md**：三选 A(Tauri) / B(Dioxus) / C(运行时无关)，起草建议 **A 优先**。

**GUI-DECISION-2026-10-15.md**：**Tauri 留任**（R4a/R4c-1 已落、updater 签名已接、MIT 链干净）；**Slint 待命**，三条触发器（webview 冷启动/内存被实测证伪、离线单文件分发被挡、某表面非原生不可）**本次复核均未成立** ⇒ Tauri 继续留任。

**GUI-OWN-FRAMEWORK-ROUTE-2026-10-15.md**：**自有 = 语义层 + 协议层 + 进化环自有；渲染层长期租赁**。本次 S0 补的就是语义层。

**本次实测**：`./target/debug/neobot` 加载了 AppKit + WebKit（8 个框架），但未注册到 LaunchServices（`cua.listApps()` 看不到，screencapture 无窗口）。这是**打包形态**问题（需 `cargo tauri build` 产 `.app`），不是 Tauri 缺陷。裸二进制在 GUI 会话下窗口不注册，是预期行为。

## §2 S0 的真实缺口与本次修复

**修复前**：`nt-design-tokens` 在 workspace 里、9 条单测全绿，但**全仓零消费者**。前端 CSS 60+ 处硬编码 hex，与 crate 正典两套值并存（`CREAM_50 #FCFAF3` vs CSS `--panel:#FAFAF8`）——这是 R-P79「导出 ≠ 接入」的现成反例。

**本次修复三件事**：

### 1. 补状态语义色（真实缺口）

发现：CSS diff `+` 行用 `#10B981`（AA 2.54）、crate 装饰绿 `#228B3B`（AA 4.17），**两处都不达 WCAG AA 4.5**。

新增 4 个 primitive（明/暗 × 绿/红），全部实测 AA：
- `STATE_SUCCESS_FG #1E7A34` on `CREAM_50` = **5.17**
- `STATE_DANGER_FG #B91C1C` on `CREAM_50` = **6.20**
- `STATE_SUCCESS_FG_DARK #4ECB71` on `DARK_CANVAS` = **8.52**
- `STATE_DANGER_FG_DARK #F87171` on `DARK_CANVAS` = **6.40**

接入 `nt_theme::Theme` 的 `state_success` / `state_danger` 槽位，`semantic_resolves_to_primitive` 门覆盖。新门 `state_foreground_contrast_aa` + 变异探针（5/5 失败）。

### 2. 让 crate 有真消费者

新增 Tauri 命令 `design_tokens`（`desktop-ui/src/main.rs`）：

```rust
#[tauri::command]
fn design_tokens() -> serde_json::Value {
    use nt_design_tokens::nt_theme::{DARK, LIGHT, NUCLEUS_GRADIENT};
    // 返回 LIGHT/DARK 各 9 槽位 + nucleus_gradient
}
```

`desktop-ui/Cargo.toml` 加 `nt-design-tokens` 依赖。独立 probe crate 验证输出正确。

### 3. 清理既有债（可安全处理的部分）

`check-token-drift.py` 报 rc=1 / 40 条漂移。其中 `desktop-ui/parts/03-panel-css.html` 的 2 条**属既有债**（文件 git 干净），已修：

- `.diff-add color` 从 `#10b981` 换成 `#1E7A34`（`STATE_SUCCESS_FG`）
- `.apply-btn:hover` 从 `#059669` 换成 `#1E7A34`

剩余 35 条全在**他窗 WIP 文件**里（`02-main-css.html` ERP 色板 15 条、`00-login.html` 2 条、`prototype/index.html` 18 条），按 AGENTS.md 不碰。

## §3 证据/引文/evidence

**上游**：
- Kun 实时状态面板、nsh typography、eleven 三律、rakazo 槽位表、Claude CDS 陶土橙、Odoo/ERPNext/Fiori 工作台设计。
- WCAG 2.1 SC 1.4.3 AA = 4.5:1。

**本仓落点**：
- `crates/nt-design-tokens/src/nt_color.rs:334` — 新增 4 个 primitive
- `crates/nt-design-tokens/src/nt_theme.rs` — 新增 `state_success` / `state_danger`
- `desktop-ui/src/main.rs:50` — 新增 `design_tokens` 命令
- `desktop-ui/Cargo.toml:20` — 新增依赖
- `desktop-ui/parts/03-panel-css.html:154` — 消费 `STATE_SUCCESS_FG`
- `plugins/scripts/ops/check-token-drift.py` — 漂移门 rc=1（40→35）
- `docs/architecture/absorption/ABSORPTION-UI-FRAMEWORK-S0-WIRING-2026-10-27.md` — 本文档

**测试**：
- `cargo test -p nt-design-tokens` — 11 passed
- `cargo test -p neotrix-neobot --lib` — 1574 passed
- 独立 probe crate 验证 `design_tokens` 输出正确
- 5 条变异全部失败

**吸收文档**：`ABSORPTION-UI-FRAMEWORK-S0-WIRING-2026-10-27.md` 通过 `nt_absorption_evidence_gate.py`（新增违规 0）。

## §4 明确不做的事

- 不碰 `desktop-ui/parts/02-main-css.html` / `05-main-panel.html` / `00-login.html` / `12-script-boot.html` / `build-prototype.sh`（他窗实时 WIP）
- 不碰 `neotrix-core/src/l5_cognition/nt_crystal_core/*`（他窗 WIP 导致编译不过）
- 不重议 Tauri 留任（ADR 触发器未成立）
- 不为「自写渲染器」开 unsafe 特批（R-P1 红线）

## §5 下一步（待办）

1. **补「产物 == 拼装(parts)」门**（本轮发现的结构性盲区）。当前 `parts/` 被改但 `prototype/index.html` 落后，**两边测试都能过**。需新增门 `nt_ui_contract.py --check` 校验 `prototype/index.html` 与 `cat [0-9][0-9]-*.html` 输出完全一致。
2. **桌面 app 窗口验证**：`cargo tauri build` 产出的 `.app` 是否真的能开窗（当前裸二进制在 GUI 会话下不注册到 LaunchServices）。待他窗修复 crystal_core 后测。
3. **`nt_store_routines.rs` 的硬编码退化**（他窗 WIP）：`failures >= crate::nt_routine::FATIGUE_LIMIT` 被改成 `failures >= 10`。常量仍存在 ⇒ 失去单一真源。建议他窗收尾时改回。

**本次成果**：S0 不再是「零消费者」，token 单源真正成立；Tauri 架构裁决复核无新触发器；新增 4 个状态语义色，清理 5 条既有债。

**状态**：本轮完成，目标继续迭代（下一轮处理 §5.1 的产物门 + 桌面 app 窗口验证）。
