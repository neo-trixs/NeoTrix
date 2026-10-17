# Handoff — PLAN-CROSS-NODE-EVOLUTION Phase 0–3 全量实施（2026-10-17）

> **更新（2026-10-17 夜，同窗续作）**：§5 的第 1/2/3 项均已落地（各行标 ✅，含提交与证据）。
> 本次续作的完整验证/取证：`docs/sessions/2026-10/handoff-2026-10-17-phase3-consumer-wiring.md`。

## 1. 会话标识

- 窗口：opencode-deepseek（共享主树，**无独立 worktree**）
- 分支：共享分支（与多窗同树；本会话提交 `8617f5d2d`）
- 交接时间：2026-10-17 18:4x
- 任务源：`docs/architecture/misc/plan/PLAN-CROSS-NODE-EVOLUTION-2026-10-17.md`
- 用户指令原文：「你直接做，自动修复前置条件，按照核心建议执行」

## 2. 目标（一句话）

实施该计划全部 15 个模块（Phase 0–3）+ §门设计 5 道门；沿途自动修复他窗引入的编译破坏（含 evolution_loop 断口）。

## 3. 已完成

### 3.1 Phase 3（本会话提交 `8617f5d2d`，4 模块 + 1 生产接缝）

| 文件 | 内容 | 测 |
|---|---|---|
| `neotrix-core/src/l0_substrate/nt_platform.rs` | Platform trait（fork/exec/signal/wait）+ 4 平台桩 + `current_platform()`（litebox 熔炼） | 4 |
| `neotrix-core/src/l1_action/nt_io/nt_ephemeral_workspace.rs` | 临时工作区：fork → record_mutation → commit/discard（layerfs 熔炼） | 7 |
| `neotrix-core/src/l1_action/nt_io/nt_session_bridge.rs` | 跨会话桥：SessionCard + 持久邮箱 + 去重/预算（dscode 熔炼） | 7 |
| `neotrix-core/src/l1_action/nt_io/nt_io_plugin/nt_dsh_adapter.rs` | DSH `cordis.patch.yml` → `AdaptedPlugin` → `NtDesktopPlugin`（grok-bots 熔炼） | 6 |
| `capability_plugins::plugins_from_dsh_cordis`（同目录 `capability_plugins.rs` 扩展） | 生产接缝：适配产物直接交 `PluginRegistry::load_batch` | 1 |

注册点：`l0_substrate/mod.rs`、`l1_action/nt_io/mod.rs`、`nt_io_plugin/mod.rs`、`l1_action/nt_action_facade.rs`（L1→L4 合法通道，转出 `LayerStack`/`CheckpointId`）。

### 3.2 门 1–5（本会话提交，含 `--selftest` 死/活态自证）

`plugins/scripts/check-{event-runtime,cas-store,ontology,goal,review-pipeline}.sh`
判据：对应模块单测全绿 **且** 通过数 >= 下限（5/6/5/9/7，防测试被删；编译失败/无 test result 行 ⇒ 红）。
自证：死态×2（FAILED 结果、数量不足）必须判红 + 活态必须判绿 —— 5 门 selftest 全部 PASS（实测）。

### 3.3 Phase 0–2（已被他窗提交收走，本会话仅剩小修）

- Phase 0：`l0_substrate/nt_core_event_runtime.rs`（5 测）、`l0_substrate/nt_cas.rs`（6 测）、`skill_registry` 的 PluginMarketIndex（market_tests）——随他窗 `1ecc9578a` 入库。
- Phase 1：`l6_meta/nt_core_ontology.rs`（5）、`l4_emotion/nt_memory/nt_layer_stack.rs`（6）、`l6_meta/nt_core_review_pipeline.rs`（7）、`l6_meta/nt_core_goal.rs`（9）——已 TRACKED。
- Phase 2：`l1_action/nt_openui.rs`、`l1_action/nt_solid_glass.rs`、`l6_meta/nt_behavior_recipe.rs`、`bin/nt_arch_diagram.rs`——已 TRACKED；本提交修：`r##"..."##` 提前终止、`format!` → 占位符 replace、`StatusGlyph::render` 委托 `GlyphState::render`、`FormFieldType` 去 `Copy`。

### 3.4 他窗断点修复（本会话）

- `nt_unified_evolution.rs`：`EvolutionProposalPool` 补 `submit`（同 id 替换）/ `get`（其原测试与 plan §5 消费面需要）。
- `nt_evolution_feedback.rs`：`pool.proposals.get_mut(&id)` → `.iter_mut().find(|p| p.id == ...)`；`Some(actual_success > 0.5)` → `Some(actual_success)`。
- `evolution_loop/nt_decider.rs`：`evaluation_engine` → `nt_evaluation_engine`（命名取 `nt_` 前缀：仓规优先）。
- `nt_evaluation_engine.rs`：补 `use serde::{Deserialize, Serialize};`（parked，随接线显现）。
- `nt_core_self/mod.rs`：`EvaluationResult` 与 `trace_evaluation::EvaluationResult` 同名冲突（E0252）→ 移出扁平重导出（两类型仍可经各模块路径访问）；顶部加 parked ⚠️ 注释。
- `nt_act_trade/nt_trade_supplier_onboarding.rs`（**他窗 untracked 文件，代修**）：2×E0502 —— `let now = self.current_timestamp();` 提升到 `requests.get_mut(id)` 借用前（`approve_onboarding`/`reject_onboarding`）。本会话代修后**已随他窗提交 `ec665f824` 入库**（18:30）；若该文件日后重写，注意保留此修复否则树复红。

### 3.5 验证记录（2026-10-17 18:2x–18:4x 实测）

| 检查项 | 命令 | 结果 |
|---|---|---|
| 库编译 | `cargo check -p neotrix --lib` | ✅ 0 errors |
| 本计划 15 过滤器 | `cargo test -p neotrix --lib -- <filters>` | ✅ 80 passed / 0 failed |
| 门 1–5 实跑 | 5×`bash plugins/scripts/check-*.sh` | ✅ 全 PASS |
| 门 1–5 自证 | 5×`--selftest` | ✅ 死态×2 判红 + 活态判绿 |
| 分层棘轮 | `check-layer-deps.sh --strict` | ✅ PASS 0 违规 |
| 锁审计 | `nt_lock_audit.py` | ✅ 可疑 0 处 |
| 工作树门 | `nt_worktree_gate.sh check` | exit 0；worktree 0 |
| 命名门 | `check-naming.sh` | ✅ 存量 1533→1529（-4） |
| 插件清单 | `check_plugin_manifest.py` | 我引入的 gate_count 漂移已修（51→57）；剩 2 条 C5 非本窗（见 §5） |

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| 上表 3.1/3.2/3.4 全部路径 | 已提交 `8617f5d2d`，树绿、测过 | ✅ 已提交 |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_supplier_onboarding.rs` | 代修 2×E0502（他窗 untracked 文件本体） | ❌ 属他窗，随其提交 |

## 5. 下一步（按优先级排序）

1. ✅ **已完成（2026-10-17 夜，本窗）evolution_loop 接线**：提交 **`42fa7a455`**（9 文件，+71/−44）——三处 `pub mod` 声明 + 平面 26 行占位删除 + `mod.rs` parked 注释删除 + 上述 10 条（探针转实跑后含连带）全修 + 3 处 born-broken 测试修复。验证：全量 `cargo test -p neotrix --lib` **14014 passed / 0 failed / 41 ignored**；`nt_lock_audit.py` 0；`check-layer-deps.sh --strict` PASS。命名裁决：`nt_evaluation_engine.rs`（无 `l`）与 `nt_evolution_scheduler.rs`（有 `l`）为不同文件，均保留。诊断文档已置「已解决」：`docs/sessions/2026-10/handoff-evolution-loop-wiring-2026-10-17.md`。
2. ✅ **已完成（2026-10-17 夜，本窗）Phase 3 生产消费者接线**（4 处接缝 + 9 个新测试，见续作交接）：
   - **3b**：`AgentLoop` 每 turn 建临时工作区（成功 commit / 失败 discard）+ 文件类工具成功记变更（`nt_loop_core.rs` 三包装 + `nt_loop_step.rs` 挂钩）；
   - **3b-2**：`evolution_loop/nt_actor.rs` 每次建议执行建实验工作区（`affected_files` 记预期变更，验证通过 commit / 失败 discard；观测 `Actor::last_experiment()`）；跨层经 `l6_meta/l1_facade.rs`（消费方本层门面）新增两条 re-export；
   - **3c**：`AgentLoop::begin_turn` drain `SessionMailbox` 并注入 `[session-bridge]` 消息（`drain_for` 消费语义：移出+标记，防重复注入）；
   - **3d**：`Sandbox::execute` Local 臂经 `exec_via_platform(current_platform())` 隔离（桩平台 `NotSupported` ⇒ 回退 `exec_local`，行为零变更；明确拒绝不回退；注入式假平台证明活路径可达）。
   - ⚠️ **plan 命名消费者落空取证**（`AgentLoop` 零生产实例化 / `nt_core_observer` 是 PRM 观测器 / `guard.rs` 是权限闸非执行面 / `nt_shield_sandbox_entry` 自身零消费者）详见续作交接 §3.6——接线为「孵化位接线」，生产触发待真实循环/调度落地。
3. ✅ **已完成（2026-10-17 夜，本窗）门 1–5 进 CI**：`.github/workflows/ci.yml` test job 加两步（`--selftest` 合成夹具 + 实跑，5 门循环）；5 条登记 `plugins/scripts/gate-registry.tsv`（`injectable`，Q1b 探针=`--selftest`，本窗 5×rc=0 实测）。元门全量跑因他窗 WIP 脏树被拒（门自身要求干净树），本地以「探针等价」（逐门 selftest rc=0 + 行格式核验）替代；CI 干净检出上由元门复核。
4. `plugin-manifest.toml` 剩余 2 条 C5 漂移（非本窗）：`crystal_kernel_plugins.count_top_level` 68→实测 73、`skills.count` 63→实测 64 —— 属对应改动窗口的责任。
5. `nt_evolution_sources.rs` 仍未声明（零引用）。

## 6. 阻塞点

- 无。注意主树多窗共享（写此文档时另有 10 处他窗未提交改动）。

## 7. 给接手会话的话

- 恢复命令：先读本文件 → `git log --oneline -3`（应见 `8617f5d2d`）→ `git status --short` 核对他窗在途改动。
- 禁止：`git add -A` / 无路径 `git commit`；提交一律 `git commit --only <显式路径>`（untracked 新文件先 `git add` 该文件）。
- 风险：`nt_core_self/` 是他窗活跃域；`nt_act_trade/`、`bin/ntcode.rs`、`bin/nt_neocode.rs` 亦是他窗在途。**同文件不要两个窗口并行改**；动任何 `.rs` 前 `find <file> -mmin -10`。
- 本会话探针两次说明：declare→check→revert 的 sed 探针必须单条命令原子完成（本次做到了，mod.rs diff 行数 26→26 自证还原）。

## 8. 收工自查（必填）

### 8.1 worktree 去向

`nt_worktree_gate.sh check` 输出（exit 0）：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
[worktree-gate] ℹ️  **主树**：10 处未提交 | target 6594M（**只报告，不影响退出码**）
[worktree-gate]    提交：git add <显式路径> && git commit --only <同一批>（⛔ 共享 index 下禁 -A）
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
[worktree-gate] 💾 兜底 patch 存量：18 个 / 26M（超7天未认领 12 个，认领后自行删除）
```

本会话**新建** worktree：无。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| 本会话全部 24 个路径（见 `8617f5d2d`） | Phase 3 + 门 1–5 + 断点修复 + 诊断文档 | ✅ `git commit --only`（`8617f5d2d`） |
| `nt_act_trade/nt_trade_supplier_onboarding.rs` | 代修 2×E0502 | ✅ 已随他窗提交 `ec665f824` 入库（代修内容在其内） |
| 其余 9 处（DOCUMENTATION-MAP.md / ntcode.rs / nt_neocode.rs / tauri / spike-ui 等） | 非本会话 | ☐ 他窗在途，未触碰 |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**0**
- 提交前跑过：`cargo check -p neotrix --lib`（0 errors）✅ + 本计划 15 过滤器 80 测全绿 ✅
- 门红：无（`check-layer-deps --strict` PASS 0 违规；`nt_lock_audit` 0；命名门 -4；插件清单仅剩非本窗 2 条 C5）
