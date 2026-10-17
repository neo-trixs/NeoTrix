# Handoff — PLAN-CROSS-NODE-EVOLUTION Phase 3 生产消费者接线 + 门进 CI（2026-10-17 夜）

## 1. 会话标识

- 窗口：opencode-deepseek（共享主树，**同窗续作**——上段见 `handoff-2026-10-17-plan-cross-node-phase0-3.md`）
- 分支：`feat/multi-agent-absorb-2026-10-08`（共享；本段提交 `ff43fe3b8` + `7a8b19cf4`）
- 交接时间：2026-10-17 20:4x
- 任务源：`docs/architecture/misc/plan/PLAN-CROSS-NODE-EVOLUTION-2026-10-17.md` §3b/§3b-2/§3c/§3d + §门设计
- 用户指令原文：「继续剩余」（承接「你直接做，自动修复前置条件，按照核心建议执行」）

## 2. 目标（一句话）

把 plan 的 Phase 3 各模块接到生产消费面（3b/3b-2/3c/3d），把门 1–5 注册进 CI；对 plan 点名而实际落空的消费者逐处取证（R-GRAN 粒度），如实降级为「孵化位接线」。

## 3. 已完成

### 3.1 3b — AgentLoop 每 turn 临时工作区（提交 `ff43fe3b8`）

| 文件 | 改动 |
|---|---|
| `…/nt_io_agent_loop/nt_loop_types.rs` | +4 字段：`workspace` / `last_workspace` / `turn_seq` / `session_mailbox` |
| `…/nt_loop_handle.rs` | `new()` 初始化 + `with_session_mailbox` / `session_mailbox_mut` / `last_workspace` 访问器 |
| `…/nt_loop_core.rs` | `turn` / `turn_stream` / `turn_stream_with_approval` 三包装（改名 `*_inner`，**函数体零变更**）+ `begin_turn` / `finish_turn_workspace` |
| `…/nt_loop_step.rs` | `record_workspace_mutation` 助手 + `execute_tools` 挂钩（另两处内联工具循环在 `nt_loop_core.rs`） |

语义：`begin_turn` = `turn_seq+=1` → 新 `LayerStack::new("main")` → `EphemeralWorkspace::new("turn-{seq}", …, "main")` → drain 邮箱并注入；`finish_turn_workspace(ok)` = ok → `commit("turn-{seq}")`，否则 `discard()`，结果存入 `last_workspace`（观测）。`record_workspace_mutation` 仅在工具**成功**（`Ok(ToolOutput{success:true,..})`）且名字命中文件类判据（write/create/edit/patch/diff，与 `action_type_for_tool` 同源）时记录；路径取 args 的 `path`/`file_path`/`file`/`filename`，取不到用工具名兜底；未接线（`workspace=None`）为 no-op。

⚠️ `ToolInvocation.success = result.is_ok()` 是进程级 `Ok`、**不精确**；挂钩刻意不复用它，逐点用 `Ok(ToolOutput{success:true,..})` 判定。

### 3.2 3b-2 — 进化执行实验工作区（提交 `ff43fe3b8`）

| 文件 | 改动 |
|---|---|
| `l6_meta/nt_core_self/evolution_loop/nt_actor.rs` | `last_experiment: Option<EphemeralWorkspace>` + `last_experiment()` + `experiment_workspace()` 助手 + `act_round` 挂钩 + 2 测 |
| `l6_meta/l1_facade.rs` | +2 条 re-export（`LayerStack` / `EphemeralWorkspace`）——走**消费方本层门面**（AGENTS §4.2 跨层引用唯一合法通道） |

语义：`act_round` 每次**真正执行**的建议建实验工作区（fork 自 `main`），`affected_files` 记为**预期变更**（scope 记录，无真实 hash——执行器尚无真实文件面时如实降级）；`verify_result` 通过 → `commit(&proposal_id)`，失败 → `discard()`；无匹配适配器而跳过的轮次**不建实验**。

### 3.3 3c — 跨会话邮箱注入（提交 `ff43fe3b8`）

| 文件 | 改动 |
|---|---|
| `…/nt_io/nt_session_bridge.rs` | `drain_for(session_id) -> Vec<SessionMessage>`（消费语义：移出邮箱+标已处理，防重复注入）+1 测 |
| `…/nt_loop_core.rs` | `begin_turn` 内注入 `[session-bridge] 来自会话 {from} 的消息: {content}`（先于本轮用户输入，仅注未处理消息） |

### 3.4 3d — Sandbox 平台隔离接缝（提交 `ff43fe3b8`）

| 文件 | 改动 |
|---|---|
| `l3_embodiment/nt_shield/nt_shield_sandbox_entry.rs` | +`exec_via_platform(platform, cmd)`（fork→exec（失败 kill）→wait→退出码；`signaled` ⇒ -1）；`execute` Local 臂接 `current_platform()`；3 个假平台测试（Stub/Fake/Deny） |

三态语义（死/活两态都有测试）：`NotSupported`（现全平台皆桩）⇒ `None` ⇒ 回退 `exec_local`（**行为与接线前逐字节一致**，既有 `test_sandbox_local_exec` 即回退证明）；`Some(Ok(r))` ⇒ 隔离路径（真实实现落地后自动启用，**不改消费方**）；`Some(Err(e))` ⇒ 明确拒绝**不回退**（隔离失效比执行失败更糟——`denial_does_not_fall_back` 证）。已知限制：`Platform` trait 面无管道 ⇒ 隔离路径 stdout/stderr 为空、仅退出码如实传递（真实实现落地时一并扩展）。

### 3.5 门 1–5 进 CI（提交 `7a8b19cf4`）

- `.github/workflows/ci.yml` 的 test job 两步：`--selftest` 合成夹具（无 cargo，先跑）+ 实跑（模块不变量），`set -euo pipefail` 循环 5 门。
- `plugins/scripts/gate-registry.tsv` 登记 5 行（`injectable`，Q1b 探针=`bash <gate> --selftest`，want_rc=0；MIN_TESTS=5/6/5/9/7 防测试被删）。
- 本窗实测：5×selftest rc=0；登记行 tab 结构核验通过；`check-ci-refs.sh` 对我的 ci.yml 改动**零 offender**。
- ⚠️ 元门（`check-gate-satisfiable.sh`）**全量跑被脏树拒绝**（它自身写 tracked 文件再还原，要求干净树；主树有他窗 WIP）⇒ 本地以「探针等价」替代（逐门 rc=0 + 行结构核验），CI 干净检出上由元门 Q1b 复核。

### 3.6 命名消费者落空取证（plan §3b/§3c/§3d 指针 vs 实际）

| plan 指称消费者 | 实测（2026-10-17 20:0x–20:2x 全仓枚举） | 处置 |
|---|---|---|
| 3b「agent_loop 每 turn」 | `AgentLoop::new` 全仓仅 `nt_loop_tests.rs` 命中（其余 grep 命中为 `E8AgentLoop` 子串，非本类型）；`crates/neotrix-neobot/src/nt_governance.rs` 文件内记录「零生产实例化」。真实循环在他 crate `crates/neotrix-neobot/src/nt_agent.rs::run_loop`（core→neobot 依赖 ⇒ core 的 `AgentLoop` 类型无法被其消费） | 接线保持（plan 点名，且它是 3b 的唯一合法消费者面），**如实降级为孵化位接线** |
| 3c「agent_loop/observer」 | `nt_core_observer.rs` 是推理流水线的 PRM 观测器（与跨会话桥无关） | 只接 `AgentLoop`；observer 指针判为**错指**，不接 |
| 3d「`shield_core/guard.rs` 隔离执行」 | `guard.rs` 是权限闸（allow/deny + deny list + audit log），**无进程执行面**；`nt_shield` 内真正执行面是 `nt_shield_sandbox_entry::execute/exec_local`；该文件自身亦零调用点（孵化位） | 接在 `execute` 的 Local 臂（本文件唯一执行面），guard 指针判为**错指** |

结论：四处接缝均为「孵化位接线」（模块已 pub + 有测 + 接缝可注入可回退）。生产触发需 ①neobot 真实循环改用 core 类型，或 ②其 crate 反向迁移，或 ③盾牌调度落地——**这不是未完成，是触发面现状**；升级时把注释换成真实触发链说明。

### 3.7 验证记录（2026-10-17 20:2x–20:5x 实测）

| 检查项 | 命令 | 结果 |
|---|---|---|
| 全量库测试 | `cargo test -p neotrix --lib` | ✅ **14027 passed / 0 failed / 41 ignored** |
| 3b/3c 目标跑 | `… -- nt_io_agent_loop nt_session_bridge` | ✅ 33 passed（4 个新测试点名绿） |
| 3b-2/3d 目标跑 | `… -- nt_shield_sandbox_entry nt_actor nt_ephemeral_workspace` | ✅ 23 passed（5 个新测试点名绿） |
| 分层棘轮 | `check-layer-deps.sh --strict` | ✅ PASS 0 违规 |
| 锁审计 | `nt_lock_audit.py` | ✅ 可疑 0 处 |
| 门 1–5 自证 | 5×`--selftest` | ✅ 全 rc=0（死态×2 判红 + 活态判绿） |
| worktree 门 | `nt_worktree_gate.sh check` | ✅ exit 0（worktree 0 个） |
| 归属自查 | `git log -S`（4 个标记符号） | ✅ 全部只命中本窗 `ff43fe3b8` |
| CI refs 门 | `check-ci-refs.sh --strict` | ⚠️ 红 2 条**均非本窗**：`.github/workflows/lint.yml` 的两条 third-party action 未登记 `external-inputs.json`（该文件 git 干净，属他窗已入库改动） |
| agent-config 门 | `check-agent-config.sh --strict` | ⚠️ 红 7 条**均非本窗**：门内硬编码 `scripts/ops/nt_find.py`（实际已迁 `plugins/scripts/ops/`），C1/C2/C3 的「缺失或为空」与实际文件存在矛盾——疑似门内路径口径整体未随迁移更新 |

## 4. 正在改的文件

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| §3.1–3.4 全部 .rs（9 文件，+490/−3） | 已提交 `ff43fe3b8`，全量测绿 | ✅ 已提交 |
| `plugins/scripts/gate-registry.tsv` + `.github/workflows/ci.yml` | 已提交 `7a8b19cf4` | ✅ 已提交 |
| 本文件 + `handoff-2026-10-17-plan-cross-node-phase0-3.md`（§5 三项 ✅ + 横幅）+ `handoff-evolution-loop-wiring-2026-10-17.md`（已解决横幅 + §5 后续接线）+ plan 状态行 | 随本交接提交 | ✅ |

## 5. 下一步（按优先级排序）

1. **CI 干净检出复核**：触发一次 CI / 干净 worktree，验证 ①新登记 5 行的元门 Q1b 探针 ②`check-ci-refs.sh --strict` 的红是否仍只来自 lint.yml。
2. **`check-agent-config.sh` 门内路径修复**（非本窗域）：`scripts/ops/nt_find.py` → `plugins/scripts/ops/nt_find.py`，并复核 C1/C2/C3「缺失或为空」的判据口径（与实际文件存在矛盾）。
3. `plugin-manifest.toml` 剩余 2 条 C5 漂移（非本窗）：`crystal_kernel_plugins` 68→实测 73、`skills` 63→实测 64。
4. `nt_evolution_sources.rs` 仍未声明（零引用）。
5. （可选）孵化位升级：`AgentLoop` / `nt_shield_sandbox_entry` / `nt_session_bridge` 任一获得生产调用方时，把「孵化位」注释换成真实触发链说明。

## 6. 阻塞点

- 无。（元门全量本地跑受他窗 WIP 脏树所阻——已以探针等价替代，CI 复核。）

## 7. 给接手会话的话

- 恢复命令：读本文件 → `git log --oneline -5`（应见 `7a8b19cf4` `ff43fe3b8`）→ `git status --short` 核对他窗在途（10+ 处）。
- 禁止：`git add -A` / 无路径 `git commit`；一律 `git commit --only <显式路径>` + 事后 `git log -S` 自查归属（本段实测有效）。
- 他窗活跃域（勿碰）：`nt_act_trade/`、`bin/ntcode.rs`、`bin/nt_neocode.rs`、`desktop-ui/`、`docs/plans/`、`TODO.md→TODO.yml` 迁移、`.neotrix/layer-map.json`。
- 注意：`docs/sessions/handoff-*.md` 默认豁免 doc-claims 门（时点记录）；但 `docs/architecture/**` 下的文档不豁免，写「零消费者」类断言必须带 7+ 位 commit hash 或撤销标记，否则会被 `check-doc-claims.sh` 判红。

## 8. 收工自查（必填）

### 8.1 worktree 去向

`nt_worktree_gate.sh check` 输出（exit 0）：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
------------------------------------------------------------
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
--------------------------------------------------------------------------
[worktree-gate] ℹ️  **主树**：11 处未提交 | target 6590M（**只报告，不影响退出码**）
[worktree-gate]    ⛔ 主树未提交改动**不在任何提交里**（AGENTS.md §1 收工义务）
[worktree-gate]    提交：git add <显式路径> && git commit --only <同一批>（⛔ 共享 index 下禁 -A）
------------------------------------------------------------
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
[worktree-gate] 💾 兜底 patch 存量：18 个 / 26M（超7天未认领 12 个，认领后自行删除）
```

本会话**新建** worktree：无。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| §3.1–3.4 的 9 个 .rs | Phase 3 消费者接线 + 9 新测试 | ✅ `ff43fe3b8`（已入库） |
| `gate-registry.tsv` / `ci.yml` | 门 1–5 登记 + CI 两步 | ✅ `7a8b19cf4`（已入库） |
| 本文件 + phase0-3 交接 + wiring 交接 + plan 状态行 | 落账/指针更新 | ✅ 随本交接同批提交 |
| 其余 10 处（`nt_act_trade/*`、`desktop-ui/*`、`.neotrix/layer-map.json`、`check-layout.sh` 等） | 非本会话 | ☐ 他窗在途，未触碰 |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**0**
- 提交前跑过：`cargo test -p neotrix --lib` 全量 ✅（14027/0/41）+ 目标跑 33/23 ✅
- 门红：两条**均非本窗**——`check-ci-refs.sh --strict`（lint.yml 两 action 未登记）、`check-agent-config.sh --strict`（门内硬编码旧路径，他窗迁移遗留）。本窗引入部分：`check-layer-deps --strict` PASS 0 违规、`nt_lock_audit` 0、5×门 selftest rc=0。
