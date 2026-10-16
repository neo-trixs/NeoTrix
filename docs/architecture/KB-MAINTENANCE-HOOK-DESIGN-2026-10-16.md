# DESIGN — KB 维护钩子（KB maintenance hook）v1

> DESIGN-ONLY：只给定形状与判据，不动 `.rs`。实现另排 cargo 空闲窗。
> 动因：`decay_forgetting/pruner.rs` 是 shelfware（零生产消费，已提交），KB
> 仅有缺陷检测（`evolution_analysis.rs`），**无维护/修复钩子**。真缺口：KB
> 无自动清理、无 decay 接入、无崩溃安全的维护入口。

## §0 现状证据（file:line）

| 位置 | 职责 | 状态 |
|---|---|---|
| `neotrix-core/src/l6_meta/nt_core_self/evolution_analysis.rs:42` | `analyze_kb_health(conn)`：统计空节点/断边/空嵌入/重复 URL/孤儿，返回 `Vec<KbDefect>` | **只读诊断，不修复** |
| `neotrix-core/src/l4_emotion/nt_memory/decay_forgetting/pruner.rs:37` | `compute_retention(age, access, config)` + `prune_by_retention(entries, age_fn, access_fn, config)` | **shelfware，零生产调用方** |
| `neotrix-core/src/l6_meta/nt_nexus/cross_session_memory.rs` | 内存 LRU + `reinforced_last_accessed`（已加固，已提交） | 独立于 KB，不落盘到 KB |
| `neotrix-core/src/entry/daemon.rs:13` | `run_daemon()`：守护进程主循环，PID/心跳/重启 | **可作为维护触发点** |

KB 存储：SQLite（`rusqlite::Connection`），表 `nodes(id, url, node_type, content, metadata, ...)`、`edges(source_id, target_id, ...)`、`embeddings`。

## §1 目标 / 非目标

**目标**：
- KB 维护钩子：给定 `&Connection`，执行一组幂等、fail-open 的清理/ decay 操作，返回操作摘要。
- decay 接入 KB：按节点最后访问时间 + 访问频率，对 stale 节点打 retention 分数，低于阈值者归档（软删除，保留 edges 指向）。
- 集成点：daemon 循环可按周期调用；也可作为 CLI 一次性命令。
- 幂等：重复执行不改变结果；失败不损坏 KB（fail-open，事务回滚）。

**非目标**：
- 不自动运行（无后台定时器，由调用方决定时机）。
- 不跨模块改 DB Schema（只读/软标记，不改列）。
- 不做语义合并（重复 URL 仅标记，不自动合并内容）。
- 不动 `cross_session_memory`（独立内存实例，已独立加固）。

## §2 方案（推荐 A）

### A. `nt_kb_maintenance` 模块（新建，单 crate `neotrix-core`，L6）

**入口函数**：
```rust
pub struct MaintenanceReport {
    pub pruned_nodes: usize,
    pub archived_nodes: usize,
    pub fixed_edges: usize,
    pub deduped_urls: usize,
    pub errors: Vec<String>,
}

pub fn run_maintenance(conn: &Connection, config: &MaintenanceConfig) -> MaintenanceReport
```

`MaintenanceConfig`：
- `min_retention: f64` —— decay 阈值（默认 0.1，与 pruner 一致）
- `half_life_hours: f64` —— 半衰期（默认 168h，7 天）
- `dry_run: bool` —— 只统计不写入（用于预检）

**五个幂等步骤（每步独立事务，失败跳过并记入 errors，不中断后续步骤）**：

1. **标记空内容节点**（`content IS NULL OR content = ''`）：归档，不物理删除（保留 edges 引用）。
2. **修复断边**：删除 `edges` 中 source/target 不存在的行；返回删除数。
3. **URL 去重标记**：对同一 url 保留最新（按 rowid / updated_at），其余归档；**不合并内容**。
4. **decay 归档**：对每个节点，计算 `compute_retention(age_hours, access_count, &decay_config)`；低于 `min_retention` 且非 pinned（`metadata` 中 `pinned=true`）者归档。访问计数来自 `metadata` 字段（若缺失按 0 计，与 pruner `MAX_BOOSTED_ACCESS=255` 一致）。
5. **嵌入清理**：删除指向已归档/不存在节点的 `embeddings` 行。

**归档语义**：设节点 `status='archived'`（新增列，ALTER TABLE，缺失列则跳过该步骤并 WARN），不物理删除，保留可回滚。

### B. fail-open 守则（与 AGENTS.md 一致）

- 任一步骤 SQL 错误 → 捕获，记入 `errors`，继续下一步。
- `run_maintenance` 永不 panic，永不传播 `Result::Err` 到调用方（返回报告，errors 字段承载失败）。
- `dry_run=true` 时全部步骤用 `SELECT` 统计，不写入。

### C. 触发入口（零实现，仅预留）

- daemon 循环每 N 次 tick 调用 `run_maintenance`（另立任务，本 DESIGN 不动 daemon.rs）。
- CLI：`nt-kb-maintain [--dry-run]`（另立 bin，本 DESIGN 不动）。

## §3 落点（实现窗按此下刀）

1. `neotrix-core/src/l6_meta/nt_kb_maintenance/mod.rs` —— 新建模块（L6，依赖 `rusqlite`，已在 Cargo.toml）。
2. 复用 `decay_forgetting::pruner::{compute_retention, MAX_BOOSTED_ACCESS}`（同 crate 内跨模块调用，零新建依赖）。
3. 单测：内存 SQLite（`:memory:`），构造脏数据，断言 `run_maintenance` 归档/修复/去重数量正确；`dry_run` 不改数据；异常 SQL 下不 panic。

## §4 测试要求（实现窗执行，本窗不定）

- 活夹具：插入 1 空节点 + 1 断边 + 2 重复 URL + 1 过期节点（访问 0）+ 1 热点节点（访问 255）→ 断言归档数、断边修复数、去重数均符合预期。
- 死夹具：全部干净 → `pruned_nodes == 0`，`errors` 为空。
- 边界：`min_retention = 0` → 不归档任何节点；`dry_run` → 数据不变。
- 门自证：新门配 `--selftest` 合成夹具（干净/脏两态都必须判对）。

## §5 验收与排期

- 验收：`cargo test -p neotrix --lib nt_kb_maintenance` 全绿；`nt_lock_audit` 0；单文件 < 200 行（核心逻辑）。
- 排期：cargo 空闲窗；`evolution_analysis.rs` 无他窗 WIP 时动工（今日有他窗 `nt_doctor.rs`/`provider_catalog.rs`/`policy.rs` 施工，本模块新建不冲突）。

---

**附：为何不直接 decay 接线**

decay 子系统零生产消费，且 KB 访问计数/最后访问时间并未在写入路径中持续记录（`nodes` 表无 `access_count`/`last_accessed` 列）。强行接线会造假数据。本 DESIGN 先建“维护钩子”骨架，访问计数回填另立 issue（见 `nt_agents_guard.rs`：cycle 指针应在 KB，而非 AGENTS.md）。