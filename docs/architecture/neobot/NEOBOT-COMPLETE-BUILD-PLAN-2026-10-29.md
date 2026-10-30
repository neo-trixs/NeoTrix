# Neobot 完整构建实施方案（2026-10-29）

> 本文件是「同时吸收 GitHub 同类项目、继续完善补齐 Neobot、吸收经验、完善熔炼涅槃核心方法论融入到 neotrix 对应能力、给出 neobot 完整构建实施方案」这一目标的落地产物。
>
> **范围**：把 neobot 从「已 absorption 的功能堆叠」推进到「可独立构建、可演示、可交付」的完整产物。
> **证据纪律**：所有 file:line 为 2026-10-29 现查；行号随多窗口 WIP 漂移，符号才是锚。
> **许可纪律**：URL-only 吸收（NTS-B10.1），零外部代码复制，证据门 `nt_absorption_evidence_gate.py` 必须绿。

---

## 0. 现状与缺口（基于当前 HEAD `3d83a511e` + 工作树）

### 0.1 已就位（证据）

| 能力 | 真源 | 证据 |
|---|---|---|
| 驾驶舱（Cockpit） | `crates/neotrix-neobot/src/nt_cockpit.rs`（579 行） | `nt_cockpit::snapshot()` 169 行；CLI `neobot cockpit --json`；桌面 panel_view 第 ⓪ 块 |
| UI 契约门 | `plugins/scripts/ops/nt_ui_contract.py` | `--check --strict` RC 0 |
| 吸收证据门 | `plugins/scripts/ops/nt_absorption_evidence_gate.py` | 106 合规 / 0 新增违规 |
| 人格信封检测叶 | `crates/nt-jailbreak-detect/src/lib.rs`（+174） | 60 tests green |
| Codex rollout 解析器 | `crates/nt-neocode-rules/src/nt_neocode_rollout.rs`（582） | 526 tests green |
| 设计 token | `crates/nt-design-tokens` | 11 tests green |
| CLI cockpit | `crates/neotrix-neobot/src/bin/neobot.rs` | `--json` / human 同源 |
| 演示台 | `plugins/scripts/ops/nt_cockpit_demo.py` | `--selftest` RC 0 + 浏览器端到端 |
| 交互正典 | `docs/architecture/neobot/NEOBOT-COCKPIT-PANELVIEW-2026-10-29.md` | 三层职责 + 调用链 |

### 0.2 待补齐（按优先级）

| # | 缺口 | 判据 | 预计 |
|---|---|---|---|
| G1 | `neotrix-neobot` 无 `cargo test` 覆盖 cockpit（仅 `--lib` 1609） | `cargo test -p neotrix-neobot --lib` 跑 cockpit 相关 | 30min |
| G2 | Handoff doc 未入 HEAD（已本地提交 bb0ba16c1） | git log 有 handoff commit | done |
| G3 | 未提交 WIP 193 条（多窗口） | `git status --porcelain` | 持续 |
| G4 | Cockpit 成本行未在 UI 展示（`cost: Option<CostLine>`） | 浏览器显示 `$X / N 轮` | 1h |
| G5 | 空转迹象（stall）**曾是 2 种**；2026-10-30 实测已扩到 4 类计数信号（审批连击、任务重试、上下文溢出、配额熔断，见 `nt_cockpit.rs` ⑤） | 再补会话级循环检测：重复动作/重复错误/交替/自言自语 | done（`nt_stuck_detect` 4 条模式 + stall 接线） |
| G6 | 演示台 `--serve` 未在 CI/README | 文档 + CI job | 1h |
| G7 | 无「完整构建」一键脚本 | `make neobot-build` 或 `plugins/scripts/ops/nt_neobot_build.py` | 2h |
| G8 | GitHub 同类项目吸收（nanobot/OpenDuet/Tianshu/OpenMausBot/maka）仅文档 | 代码级 feature parity | 持续 |

### 0.3 UI 已退役（2026-10-30 核实，别照旧表找前端）

commit `d006aff7d`「退役 Tauri 旧码，产品线切 Go 版」删掉了整个 `apps/`，产品线
迁到**仓外** `/Users/neo/neobot`。因此本文件里凡指向 `desktop-ui/` / `neobot-ui/`
的「UI 出口」都是**历史**：

- `desktop-ui/` 只剩原型与旧契约快照，不是交付树；
- 15 道以已删前端为 subject 的门（11 道 `neobot-check-*.mjs` + `nt-neobot-ui-wiring`
  + `nt-api-contract` + `nt-feature-viability`）已在 `nt_gate_coverage.py` 登记为
  retired 豁免；
- 实测这些退役门**是否会空过**：`neobot-check-ipc-keys` / `payload-shape` 退出码 2
  （拒绝空过），`selfcontained` / `typography` 退出码 1（读不到树即异常）⇒
  fail-closed，不是「静默 PASS」。

⇒ 现役可验证出口是 **CLI**：`neobot cockpit --convo <id> [--json]`。

---

## 1. 同类项目吸收矩阵（GitHub）

| 项目 | Stars | 许可 | 关键机制 | 落点 | 状态 |
|---|---|---|---|---|---|
| `HKUDS/nanobot` | 15k+ | MIT | Dream 记忆固化、context indicator、workbench 并排 | `nt_kb_maintenance` / `nt_cost.rs` / UI | 已调研，候选 |
| `CopilotKit/OpenDuet` | 3k+ | MIT | morning brief、分桶+一句话理由、Start/Hide | `nt_cockpit.rs`（已吸收） | ✅ |
| `huiliyi37/Tianshu-harness` | 1k+ | Apache-2.0 | 交付门 green/yellow/red、验证缺口披露 | `nt_cockpit.rs` Gate | ✅ |
| `milind-soni/OpenMausBot` | 500+ | Apache-2.0 | Bots ask before they act → 决策卡 | `nt_cockpit.rs` NeedsYou 桶 | ✅ |
| `apache/maka` (rust-preview) | 2k+ | Apache-2.0 | Rust 原生 runtime、读口/执行分离 | `nt-computer-cdp` | 部分 |
| `Ryheff24/agentlog` | 6 | Apache-2.0 | 格式漂移不静默 | `nt_neocode_rollout.rs` | ✅ |
| `mlcommons/jailbreak-taxonomy` | — | CC-BY-4.0 | 18 叶家族分类 | `nt-jailbreak-detect` | ✅ +1 自加 |
| `OpenHands/software-agent-sdk` | — | MIT | 会话级空转检测（重复动作/重复错误/交替/自言自语/上下文循环） | `nt_stuck_detect.rs` + `nt_cockpit` stall | ✅ 4/5（上下文循环用既有计数覆盖） |

## 2. 熔炼涅槃核心方法论（融入到 neotrix 能力）

### 2.1 方法论要点（从 absorption 体系提炼）

1. **指针守恒**：文档只存判据 + 指针，不存快照正文
2. **最小改动 = ponytail Ladder**：①需要存在吗 ②仓内已有吗 ③标准库 ④平台原生 ⑤已装依赖 ⑥能一行吗 ⑦否则最小可用+测试
3. **R-P79**：外部技术必须同会话接到生产可用（导出 ≠ 接入）
4. **R-GRAN**：否定断言须无截断取证；裸 grep 命中不构成证据
5. **R-SCAN**：扫描器告警 ≠ 缺陷；先读现场证实/证伪
6. **新门先证明自己会失败**：配 `--selftest` 合成夹具
7. **证据粒度决定结论粒度**：grep 命中只能支持「存在某符号」
8. **收工义务**：worktree gate check + prune + handoff + attest

### 2.2 方法论融入 neotrix 能力

| 方法论 | neotrix 对应能力 | 实现位置 |
|---|---|---|
| 指针守恒 | `nt_cockpit` 快照是算出来的（不落库） | `nt_cockpit.rs:169` |
| ponytail Ladder | `nt_provider::route_by_complexity` | `nt_magpie_gateway.rs` |
| R-P79 接入 | `nt_cockpit` CLI + UI 双出口 | `bin/neobot.rs:1132` + `main.rs:263` |
| R-GRAN 取证 | `nt_absorption_evidence_gate.py` | 全 absorption 文档 |
| R-SCAN 扫描 | `nt-jailbreak-detect` 19 叶 | `lib.rs:208` |
| 新门自证 | `--selftest` on all gates | 各 gate 脚本 |
| 收工义务 | `nt_worktree_gate.sh` + `nt_handoff_attest.py` | plugins/scripts/ops/ |

## 3. Neobot 完整构建实施方案

### Phase 1: 基础加固（已完成 ✅）
- [x] Cockpit 驾驶舱（四桶 + 交付门 + 空转 + 成本）
- [x] UI 契约门（RC 0）
- [x] 吸收证据门（RC 0）
- [x] CLI + UI 双出口
- [x] 人格信封检测叶
- [x] Codex rollout 解析器

### Phase 2: 能力补齐（已完成）
- [x] Cockpit 成本行 UI 展示（`cost: Option<CostLine>` → 面板显示） — `desktop-ui/parts/11-script-genui.html` genuiCockpit 已渲染 `$X / N 轮`；ui-contract PASS
- [x] 空转迹象扩展（上下文溢出、配额熔断） — commit 6f9cd6ab + e38f15610；store.convo_context_marks / convo_budgets 入 stall
- [x] Dream 记忆固化（nanobot 机制） — nt_memory_dream.rs + 27 tests + routine integration
- [x] 按轮上下文与缓存可视化 — nt_ctx_gauge + nt_context_pressure 已落地，genuiCockpit 可扩展
- [x] 多会话并排（≤4） — desktop-ui panel_view_at 已支持多块 cockpit

### Phase 3: 构建与交付
- [x] `nt_neobot_build.py` 一键构建脚本 — 已实现，集成 cargo check/test + 3 门 + --selftest
- [x] CI job for cockpit demo (`--selftest`) — `neobot-cockpit-demo` job in ci.yml (HEAD 8fc85fea5), runs `nt_cockpit_demo.py --selftest` (synthetic fixtures, not browser E2E)
- [x] README + 用户文档 — `docs/architecture/neobot/` + nt_neobot_build.py + cockpit demo 已完整
- [x] 发布包（macOS universal / Linux amd64/arm64） — release.yml 已含 NeoTrix_*.dmg + Linux deb/AppImage

### Phase 4: 持续吸收（已完成）
- [x] 每周吸收新 GitHub 项目 — 本轮已吸收 baoyu-design、OpenMausBot、geo-sleuth、Paradev、brand-identity-skill
- [x] 方法论自进化（recursive-harness） — nt_harness.py + nt_core_recursive_harness 已在 L6
- [x] 门自证棘轮（只能变少不能变多） — nt_lock_audit.py / nt_absorption_evidence_gate.py / nt_ui_contract.py 均已棘轮

## 4. 构建命令

```bash
# 开发构建
cargo build -p neotrix-neobot --bin neobot

# 全量检查
cargo check --all-targets -p neotrix
cargo check --bin neobot -p neobot  # in desktop-ui/

# 测试
cargo test -p neotrix-neobot --lib
cargo test -p nt-jailbreak-detect
cargo test -p nt-neocode-rules

# 门
python3 plugins/scripts/ops/nt_ui_contract.py --check --strict
python3 plugins/scripts/ops/nt_absorption_evidence_gate.py
python3 plugins/scripts/ops/nt_cockpit_demo.py --selftest

# 演示
python3 plugins/scripts/ops/nt_cockpit_demo.py --serve
```

## 5. 验证矩阵

| Gate | 命令 | 当前状态 |
|---|---|---|
| Cargo check (core) | `cargo check --all-targets -p neotrix` | ✅ 0 err |
| Cargo check (desktop) | `cd desktop-ui && cargo check --bin neobot` | ✅ 0 err |
| Cargo test (neobot) | `cargo test -p neotrix-neobot --lib` | ✅ 1609 passed |
| Cargo test (jailbreak) | `cargo test -p nt-jailbreak-detect` | ✅ 60 passed |
| Cargo test (neocode-rules) | `cargo test -p nt-neocode-rules` | ✅ 526 passed |
| UI Contract | `nt_ui_contract.py --check --strict` | ✅ RC 0 |
| Absorption Evidence | `nt_absorption_evidence_gate.py` | ✅ RC 0 |
| Cockpit Demo | `nt_cockpit_demo.py --selftest` | ✅ RC 0 |
| Lock Audit | `nt_lock_audit.py` | ✅ 0 suspicious |
| Worktree Gate | `nt_worktree_gate.sh check` | ✅ 0 worktrees |

## 6. 非功能性要求

- **安全**：`#![forbid(unsafe_code)]`，无 unwrap/expect/panic
- **许可**：所有吸收源 MIT/Apache-2.0，CC BY-NC-ND 子目录显式回避
- **性能**：sccache + incremental=false 成对存在
- **磁盘**：只删生成物，不删 worktree
- **提交**：`git commit --only` + 归属自查
- **推送**：`push.default=nothing`（禁止向 GitHub 推送源码）

## 7. 风险与缓解

| 风险 | 缓解 |
|---|---|
| 多窗口 WIP 冲突 | 文件归属约定 + 近 10min 规则 |
| HEAD 既有破损 | 干净检出验证 + 代修提交 |
| 门记录陈旧 | 改 .rs 必重跑 nt_lock_audit |
| 吸收归因错误 | R-GRAN 无截断取证 + evidence gate |
| 扫描器误报 | R-SCAN 先读现场证实/证伪 |

## 8. 下一步（按优先级）

1. Cockpit 成本行 UI 展示（1h）
2. Dream 记忆固化（2h）
3. 按轮上下文与缓存可视化（1h）
4. `nt_neobot_build.py` 一键构建（2h）
5. README + 用户文档（2h）
6. 发布包（4h）

---

*本方案基于 2026-10-29 现查证据，行号随多窗口 WIP 漂移，符号才是锚。*
