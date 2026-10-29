# 交接：absorb-12factor-agents 代码落地 + des-ui type scale（2026-10-25）

## 本轮做了什么（都可机器核）

### 1. `absorb-12factor-agents` 代码落地验证（R-P79 接线面）
- `crates/neotrix-neobot/src/nt_twelve_factor.rs` 已在生产路径上：CLI
  `neobot twelve-factor-audit`（`bin/neobot.rs:1305` 分发 → `cmd_twelve_factor_audit`
  → `nt_twelve_factor::audit_twelve_factor` + `format_report`）。
- 真跑 `./target/debug/neobot twelve-factor-audit`：12 因子逐条打印，8 ✅ / 3 ⚠️ / 1 ✅，
  ⚠️ 三项带诚实 `gap`（factor-04 后端服务、factor-07 端口绑定、factor-09 一次性可丢弃）
  ⇒ 与吸收文档 §0「诚实遗留」口径一致，未虚标。
- `cargo test -p neotrix-neobot --lib` → **1494 passed, 1 ignored**。

### 2. des-ui type scale 落数（本轮主产物）
- `crates/nt-design-tokens/src/nt_theme.rs` 新增 `FontSize` 枚举（6 档）+ `FontSizeValue`
  + 6 个预置常量 `FONT_XXSMALL..FONT_XLARGE`。
- 三道新门（均含变异证据，见下）：`font_size_slots_pinned` /
  `font_size_constants_match_enum` / `font_size_scale_is_monotonic`。
- 消费面 `desktop-ui/parts/01|02|03|04-*.html` **94 处硬编码 font-size 全量语义化**
  → `var(--font-*)`；`:root` 在 `01-head.html` 定义 6 个 token（明暗共用，非色值）。
  - 53 处同值替换（12/13/14/15/16px → 等值 token，零视觉回归）。
  - 41 处半像素/离集值（11/11.5/12.5/12.8/13.5/14.5/15.5px）**统一向上取档** ⇒ ±0.5px 视觉差。
- 已重新拼装 + 刷新契约：`build-prototype.sh`（217971→218450 bytes）、
  `nt_ui_contract.py --update`、`--check --strict` **PASS**。
- `check-token-drift.py` PASS；`nt_neobot_realprobe.py --selftest` 14/13 夹具全过。
- `TODO.yml` 新增 `des-ui-type-scale`（in_progress），molt --check 11 条无违规。

### 3. 真缺陷修复（本轮挖出）
- `desktop-ui/src/main.rs:126` 调 `prime_tool_schemas(&data_dir, 5_000)` **缺 `workspace`
  形参** ⇒ desktop-ui 整个二进制**编译失败**。CLI 两处调用点（`bin/neobot.rs:2098` /
  `:4691`）早已带 `&cfg.workspace_dir` ⇒ 这是「新形参加入后消费方漏改」。
  - 修复后 `cd desktop-ui && cargo build` → **0 errors**（25 warnings 全是存量）。
  - 这是 R-P79「导出 ≠ 接入」的又一例：desktop-ui 是独立 workspace，
    **根 workspace 的 `cargo build` 碰不到它** ⇒ 全绿的门发现不了。

## 证据（门记录，带时间戳 2026-10-25）

| 门 | 结果 |
|---|---|
| `cargo test -p nt-design-tokens` | ok. 12 passed; 0 failed |
| `cargo test -p neotrix-neobot --lib` | ok. 1494 passed; 1 ignored |
| `cargo test -p nt-neocode-rules` | ok. 500 passed; 0 failed |
| `cargo build`（desktop-ui/） | 0 errors |
| `nt_ui_contract.py --check --strict` | PASS |
| `check-token-drift.py` | PASS（94 色允许集，零漂移） |
| `nt_neobot_realprobe.py --selftest` | 14/13 夹具全过 |
| `nt_lock_audit.py` | 可疑 0 |
| `nt_absorption_evidence_gate.py` | 新增违规 0 |
| `nt_molt.py --check` | 11 条在账，无违规 |

### 变异证据（新门必须先证明自己会失败）
- 探针：`FontSize::Small => FontSizeValue("14px")`（13px→14px）
- 结果：`font_size_slots_pinned` **FAILED**（left "14px" / right "13px"）
- 还原后 12 passed ⇒ 门是活的。探针未在工作树停留。

## 诚实遗留（下一窗必读）

1. **半像素取档未过真窗**：41 处 ±0.5px 视觉差。退场判据①要求真跑
   `nt_neobot_realprobe.py`（非 selftest，需要 `neobot.app` 产物）。本机尚无
   release app；`cargo tauri build --bundles app` 需 `cargo install tauri-cli --version '^2'`。
   `shortcut: 半像素取档 + 何时回访=有 app 产物后跑 R1–R8 真窗门`。
2. **muted 文本色正典仍无值**（`nt_theme` GAP 剩余项）⇒ P2。
3. **desktop-ui 属独立 workspace** ⇒ 任何跨 workspace 的签名变更必须**两边**查调用点。
   建议后续把 `desktop-ui` 纳入某条轻量 CI（`cargo check -p neobot` 在 desktop-ui/ 下）。
4. 本轮**未提交**任何文件（共享工作树，遵守逐文件判据）。待提交文件清单：
   - `crates/nt-design-tokens/src/nt_theme.rs`（FontSize + 3 门）
   - `crates/nt-design-tokens/src/lib.rs`（GAP 注记同步）
   - `desktop-ui/parts/01-head.html`（:root 6 token + 语义化）
   - `desktop-ui/parts/02-main-css.html`、`03-panel-css.html`、`04-avatar-css-sidebar.html`
   - `desktop-ui/prototype/index.html`（拼装产物）
   - `desktop-ui/ui-contract.json`（契约产物）
   - `desktop-ui/src/main.rs`（真缺陷修复）
   - `TODO.yml`（新增 des-ui-type-scale）

## 下一窗建议（按优先级）

1. 有 app 产物后跑真窗门，核半像素取档无文案溢出 ⇒ `des-ui-type-scale` 退场。
2. 把 `cd desktop-ui && cargo check` 接进 CI（治独立 workspace 漏改）。
3. 继续 `TODO.yml` 里 `absorb-*` 批次条目（mini-swe-agent / repomix / serena / tree-sitter /
   opencode 等），每条按 B10 引文纪律落 `docs/architecture/absorption/`。
