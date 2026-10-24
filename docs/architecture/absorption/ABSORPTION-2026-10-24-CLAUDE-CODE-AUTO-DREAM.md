# ABSORPTION — claude-code auto-dream 门控（2026-10-24）

> URL-only 熔炼（NTS-B10）。本地快照 `/Users/neo/Downloads/data/claude-code-2.8.4`
> 判据摘读；只取机制与判据，不复制上游源码。

## §0 分界判定（补缺口 vs 造第二套）—— 先判后做

上游 `src/services/autoDream/` 四件套：

| 上游件 | 我方既有件（逐条对码） | 判定 |
|---|---|---|
| PID 锁（lock 文件 mtime = `lastConsolidatedAt`；死 PID 可抢占） | `nt_routine::DaemonGuard`（pidfile + `process_alive` 死 pid 抢占） | **化为已有** |
| 原子租约 / 抢占 | `nt_routine::{read_lease_file, write_lease_file}`（临时文件 + rename） | **化为已有** |
| forked agent 执行整理 | `nt_agent_fork::{run_fork, history_from_task_ledger}` | **化为已有** |
| 记忆整理目标 | `nt_memory`（MEMORY.md）+ `nt_memory_layers`（三层分类） | **化为已有** |

⇒ **判定：补缺口**。缺口只在「三重门控的编排接线」这一层，故新增模块只做门控，
⛔ 不自带锁/租约/fork/记忆写入实现。判定全文写入 `TODO.yml` 的 `neobot-auto-dream` 条目
（2026-10-24 本窗）。

## §1 许可裁决（B10.4）

同 `ABSORPTION-2026-10-24-CLAUDE-CODE-FORK-COORDINATOR-SIMPLIFY.md §1`：快照根**无**
`LICENSE`；可读许可正文在 `packages/workflow-engine/LICENSE`（MIT）。处置：
**只取机制与判据，不复制任何源码**。

## §2 机制 → neobot 落点

| 上游机制 | 我方落点 | 判定 |
|---|---|---|
| 三重门控（开关 / 24h / 5 会话） | `dream_gate(cfg, input, force)` 纯函数 | **新增**（缺口层） |
| `force` 只放行频率门 | `dream_gate` 中 `force` 在开关/锁判定**之后** | **新增**（同上游口径） |
| 远端 GrowthBook 开关 | **不收窄**：只保留本地 `autoDreamEnabled` | **诚实边界**（本仓无远端下发） |
| lock mtime = 上次整理时间 | `hours_since_last_consolidation` 读 dream 锁 mtime | **新增**（读数，不写） |
| 锁被占 ⇒ 不触发 | 调用方只读探活（`pid_is_live`）后传 `lock_held` | **新增** |
| 死 PID 可抢占 | 复用 `nt_routine::DaemonGuard`（未重写抢占逻辑） | **化为已有** |
| consolidationPrompt | `consolidation_directive()` 指令头 | **收窄**（只出提案） |
| 后台静默整理记忆 | **⛔ 不做**：只打印提案提示，不写 `MEMORY.md` | **收窄**（可追溯性） |

### `force` 的边界（上游同口径）

上游 `if (!force && hoursSince < cfg.minHours) return` —— `force` 只跳过**频率门**。
本仓同律：`dream_gate` 里 `force` 的判断放在 `!cfg.enabled` 与 `input.lock_held`
**之后**，故用户明确关掉 / 别人正在整理时，`--force` **仍然不触发**。
单测 `lock_held_blocks_even_when_forced` / `global_switch_off_blocks_even_when_forced` 锁死该口径。

## §3 证据 / 引文（逐条可核）

上游判据（本地快照，file:line）：

- 三重门控缺省值 24h：`src/services/autoDream/autoDream.ts:65`
- 三重门控缺省值 5 会话：`src/services/autoDream/autoDream.ts:66`
- `force` 只跳过时间门：`src/services/autoDream/autoDream.ts:142`
- 锁即上次整理时间（mtime 语义）：`src/services/autoDream/consolidationLock.ts:1`
- 锁持有者 1h 后视为陈旧可抢占：`src/services/autoDream/consolidationLock.ts:19`
- 持有者是活 PID ⇒ 不抢：`src/services/autoDream/consolidationLock.ts:60`
- 整理提示「不要穷读转录」：`src/services/autoDream/consolidationPrompt.ts:42`
- 本地开关覆盖远端默认：`src/services/autoDream/config.ts:19`
- 可读许可正文：`packages/workflow-engine/LICENSE:1`（MIT）

我方落点（仓内，逐条 file:line 可核）：

- 落点：`crates/neotrix-neobot/src/nt_memory_dream.rs:1`（模块头：分界判定 + 四件复用表）
- 落点：`crates/neotrix-neobot/src/nt_memory_dream.rs:36`（`DEFAULT_MIN_HOURS` / `DEFAULT_MIN_SESSIONS`）
- 落点：`crates/neotrix-neobot/src/nt_memory_dream.rs:42`（`DreamConfig` 三可配字段）
- 落点：`crates/neotrix-neobot/src/nt_memory_dream.rs:105`（`dream_gate` 纯函数 + force 边界）
- 落点：`crates/neotrix-neobot/src/nt_memory_dream.rs:78`（`DreamGate` 显式枚举）
- 落点：`crates/neotrix-neobot/src/nt_memory_dream.rs:149`（`consolidation_directive` 只读提案指令）
- 落点：`crates/neotrix-neobot/src/nt_memory_dream.rs:159`（`dream_lock_path` 与 daemon pidfile 分文件）
- 落点：`crates/neotrix-neobot/src/nt_memory_dream.rs:168`（`load_dream_config` 缺配置回落缺省）
- 落点：`crates/neotrix-neobot/src/nt_memory_dream.rs:197`（`hours_since_last_consolidation` 未来 mtime 不当成刚整理）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:3983`（`cmd_dream` CLI 接线）

## §4 接线裁决（R-P79：导出 ≠ 接入）

已接到生产入口：`neobot dream [--force]`。
CLI 实跑验证（非单测为证）：开关关 ⇒ `skipped (disabled)`，且 `--force` **仍被拦**
（证明 force 不放行开关门）；恢复缺省 ⇒ `gate passed`。

## §5 验证与遗留

已验证：

- `cargo test -p neotrix-neobot --lib nt_memory_dream` ⇒ **18 passed**（三重门各自独立、
  force 边界、 inclusive 边界、配置三态（缺/坏/非正）、未来 mtime、自 PID 活态）
- `cargo test -p neotrix-neobot --lib` ⇒ **1463 passed / 1 ignored**（较接入前 1445，+18）
- `cargo check -p neotrix-neobot --bin neobot` ⇒ 通过（0 warning）
- `nt_lock_audit.py crates/neotrix-neobot/src` ⇒ 可疑 **0**
- CLI 实跑：开关关 + `--force` 仍拦；缺省放行；提案提示明示「MEMORY.md is NOT modified」

诚实遗留（⛔ 不宣称已做到）：

- **未接真实整理执行**：`cmd_dream` 过门后只打印指令头，**没有**自动调
  `nt_agent_fork::run_fork` 跑整理轮。接入点已留（指令头即 directive），但
  「后台无人值守整理」需要 daemon 侧接线，另立任务。
- **未自动 acquire 锁**：门控阶段只读探活；真实整理时才该 `DaemonGuard::acquire`。
  提前 acquire 会让「只看一眼门控」也写盘（副作用）。
- **锁陈旧阈值未配**：上游 `HOLDER_STALE_MS = 1h` 决定「持有者多久不管就算陈旧」；
  本仓复用 `DaemonGuard` 的 `process_alive` 判活（不看 mtime 时长），
  ⛔ 未实现「活着但 1h 不动也算陈旧」—— 需要时在上游同点加，不在此处重写。
- **`min_sessions` 用总会话数**：未按「近期活跃」过滤（上游口径是活跃会话）；
  当前 `list_conversations().len()` 是粗口径，偏松。
