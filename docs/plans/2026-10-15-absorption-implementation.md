# 实施方案 — 吸收落地执行（2026-10-15 确认版）

> 输入：20+ 源熔炼台账（W-1～W-71 落地，剩余 intake 带激活条件）。
> 纪律：NTS-B10 化为已有 · `#![forbid(unsafe_code)]` · R-P16 回读 · 改 `.rs` 重跑
> `nt_lock_audit.py` · 共享树 `--only` 提交＋`git log -S` 自查。

status: plan
date: 2026-10-15
owner: 吸收落地执行（承 NTS-B10 批次台账）

## 问题
20+ 源熔炼台账（W-1～W-71）中 parked 项多、接线项少，且落地排期未收敛：
哪些零 cargo 风险可立即做、哪些需等闸门空闲、哪些条件未到不该做，散在台账各处。

## 目标
把吸收落地切成三个可独立验证的 Phase（parked 接线 → 可执行 intake → 验证提交），
并显式列出「不执行」的诚实边界（条件未到不硬接）。

## 影响面
- skills 文案：`architecture-auditor/testing/SKILL.md`、`self-iteration-agent/SKILL.md`（Phase 1）
- 代码落点：`nt_campaign.rs`（P2-1）、`nt_ledger_consistency.py`（P2-2，新脚本）
- 台账：本件 + 各 `ABSORPTION-*` 批次记录与 ledger

## 约束
- NTS-B10「化为已有」零新建平行模块；R-P16 回读；`#![forbid(unsafe_code)]`。
- Phase 1 零 cargo 风险（文案）；Phase 2/3 的 cargo 动作须等闸门空闲（共享树并发）。
- 改 `.rs` 后重跑 `nt_lock_audit.py`；提交 `--only` + `git log -S` 自查归属。

## 未决问题
- ⛔ P2-1/P2-2 的活落点是否存在生产调用方（导出 ≠ 接入：先读调用点再钉）。
- ⛔ intake 小批量的选取标准与上限（本件只给了「有活落点才动」）。

## 改动文件
- 本件为排期真源；实际落点逐项见下方各 Phase 表「落点」列。
- 开工组在动工前把所选 Phase 的路径补全为逐文件清单（与 diff 对齐）。

## 施工顺序
Phase 1（P1-1 → P1-2）→ Phase 2（P2-1 → P2-2）→ Phase 3（check → 单测 → 提交）。

## 风险
- intake 项与既有能力重复误判（「化为已有」判定脚本已不存在 ⇒ 须逐条读码 grounding）。
- cargo 闸门被并发构建占满 ⇒ 验证段拖后；此时只推进 Phase 1 类无 cargo 动作。

## 证据
- 各 Phase 表「验收」列即判据：回读 / `cargo test`（含 tmpdir 单测）/ `--selftest`＋真树。
- 本件合规：`bash plugins/scripts/check-agent-config.sh --strict` C4 判绿（2026-10-17 补节）。

## Phase 1 — parked 接线（零 cargo 风险，立即执行）

| # | 项 | 落点 | 验收 |
|---|---|---|---|
| P1-1 | testing skill 变异分诊节 | `architecture-auditor/testing/SKILL.md`（三仓＋PoC 定罪＋门自证） | 回读 |
| P1-2 | self-iteration 对比求精节 | `self-iteration-agent/SKILL.md`（双候选→同条件探查→选择性合成） | 回读 |

## Phase 2 — 可执行 intake（小批量，有活落点才动）

| # | 项 | 落点 | 验收 |
|---|---|---|---|
| P2-1 | campaign 快照落盘 writer | `nt_campaign.rs`（`write_snapshot(path)`，tmpdir 单测） | cargo test（需闸门空闲） |
| P2-2 | 台账一致性门（Python） | `nt_ledger_consistency.py`（✅ 行 file:line 存在性检查＋自证） | `--selftest`＋真树 |

## Phase 3 — 验证提交（cargo 闸门空闲后）

1. `cargo check -p neotrix --lib` 0 error → 目标模块单测 → `nt_lock_audit.py` 0。
2. `git commit --only <自有路径>` → `git log -S` 自查归属。
3. 矩阵翻转＋handoff 收工。

## 不执行（诚实边界，条件未到）

- Horizon 落账：源 URL 缺失，BLOCKED（禁止编造取证）。
- MCP/LSP 服务端、pcap、3D 内核、渲染器、执行器循环：缺运行时，按立项清单排期。
- constitution／身份语义／BOF 排期／cyber 后续稿：提案已出，等决策人。
- evidence-stamped／per-task／measured：被动触发（生产者出现自动转接线）。
- hooks 循环头 3 行：他窗活跃区＋跨 crate，不碰。
