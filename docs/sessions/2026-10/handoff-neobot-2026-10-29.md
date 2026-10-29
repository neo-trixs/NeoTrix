# Neobot — 2026‑10‑29 演示交接

## 1. 目标与背景
- 迁移 5 个原始 GitHub 项目的核心功能到 Neobot（Cockpit 驾驶舱）
- 在 UI 和 CLI 上实现 **Cockpit** 视图（四桶 + 交付门 + 空转 + 成本）
- 修复 UI‑Contract Gate 中的 4 条 blocking finding

## 2. 已完成内容

| 任务 | 文件 | 状态 | 备注 |
|-------|------|------|------|
| Absorption 文档 | `docs/architecture/absorption/ABSORPTION-NEOBOT-FIVE-SOURCES-2026-10-29.md` | ✅ | 五源 SHA/License/file:line + 勘误自纠 |
| Cockpit UI 组装 | `desktop-ui/parts/11-script-genui.html`, `desktop-ui/prototype/index.html` | ✅ | `cockpit` 块渲染，任务展开按钮可用 |
| CLI `cmd_cockpit` | `crates/neotrix-neobot/src/bin/neobot.rs` | ✅ | `--json` 支持，输出结构化 JSON |
| Gate ① `nt_ui_contract` | 无 | ✅ | `--check --strict` → RC 0 |
| Gate ② `nt_absorption_evidence` | 无 | ✅ | `--strict` 无新增违规 |
| Cargo check | 无 | ✅ | `cargo check --all-targets -p neotrix` 0 err |
| Cargo test | 无 | ✅ | `cargo test -p neotrix-neobot --lib` 1609 passed |
| Cockpit/PanelView 说明 | `docs/architecture/neobot/NEOBOT-COCKPIT-PANELVIEW-2026-10-29.md` | ✅ | 三层职责 + 调用链 |
| 演示台 | `plugins/scripts/ops/nt_cockpit_demo.py` | ✅ | `--selftest` RC 0，浏览器端到端验证 |

## 3. 依然阻塞的 4 条 pre-existing findings 已处理

<|channel|> Finding | 文件 | 说明 | 解决方案 |
|---------|------|------|-----------|
| `invoke_cmd_not_registered` ×3 | `13-script-erp.html:113,143,815` | JS invoke 未注册 | 在 `desktop-ui/src/main.rs` 注册 `rfq_list` + `p7_sync_status` |
| `part_not_assembled` | `desktop-ui/parts/17-p7-enhancements.html` | 未拼装 | 移入 `desktop-ui/_superseded/`（内容重复且劣于 05-main-panel.html:181） |

## 4. 验证步骤
1. `cargo check --all-targets -p neotrix` → 0 err
2. `cargo test -p neotrix-neobot --lib` → 1609 passed
3. `python3 plugins/scripts/ops/nt_ui_contract.py --check --strict` → RC 0
4. `python3 plugins/scripts/ops/nt_absorption_evidence_gate.py` → RC 0
5. `python3 plugins/scripts/ops/nt_cockpit_demo.py --selftest` → RC 0
6. 打开 `desktop-ui/prototype/index.html`，确认 cockpit 块渲染

## 5. 备注
- 未提交 WIP 代码行：17-p7-enhancements.html 已移入 _superseded/
- 不推送源码到 GitHub（push.default=nothing）
