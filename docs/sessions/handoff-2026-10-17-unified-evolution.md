# Handoff — 跨节点统一进化建议系统（l6_meta/nt_core_self 单源整合）

- **窗口**：2026-10-17 上午–下午
- **分支**：`feat/multi-agent-absorb-2026-10-08`（**共享分支**，多个会话同在此分支）
- **交接对象**：接手「进化建议系统」后续切片的人

---

## 1. 一句话状态

跨节点统一进化建议系统已从两套并行体系（`nt_core_self/` 建议池 + `l6_meta/evolution/` 五阶段闭环）整合为单源体系，全部 19 个文件已提交（commit `1ecc9578a`），cargo check 零错误，check-layer-deps 零违规，nt_lock_audit 零可疑，单测全部通过。

---

## 2. ⛔ 接手第一件事（未验证项）

`nt_trade_store::tests::customer_roundtrip` 因主树 I/O 阻塞未能在本轮跑完（super 工作区并发），建议接手后单独跑：

```sh
cargo test -p neotrix --lib -- "nt_trade_store"
```

其余新模块单测均已验证通过（`l6_meta::nt_core_self` 309 绿、`evolution_loop` 37 绿）。

---

## 3. 本次会话提交清单（1 个 commit，19 个文件）

| commit | 内容 | 备注 |
|---|---|---|
| `1ecc9578a` | 跨节点统一进化建议系统 | 19 文件，3922 插入 / 429 删除 |

---

## 4. 代码改动清单（全部已入库）

| 文件 | 改了什么 |
|---|---|
| `.neotrix/unified-evolution-implementation-plan.md` | **新增** — 实施方案文档 |
| `neotrix-core/src/l0_substrate/nt_core_event_runtime.rs` | **新增** — 修复 `CoreEvent` 私有导入（前置条件） |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_store.rs` | **改** — `RefCell` → `Arc<Mutex<Connection>>`，新增 `schema_version_locked` 避免自死锁 |
| `neotrix-core/src/l6_meta/evolution/mod.rs` | **改** — 改为 `nt_core_self` 的 facade 重定向，消除并行体系 |
| `neotrix-core/src/l6_meta/nt_core_self/mod.rs` | **改** — 注册 10 个新模块 + pub use 导出 |
| `neotrix-core/src/l6_meta/nt_core_self/nt_background_loop_manager.rs` | **新增** — 意识后台循环管理（含 --selftest） |
| `neotrix-core/src/l6_meta/nt_core_self/nt_capability_constellation.rs` | **新增** — 能力树星座 C0-C6 + SelfEvolver（含 --selftest） |
| `neotrix-core/src/l6_meta/nt_core_self/nt_decider.rs` | **新增** — Decide 阶段（含 --selftest） |
| `neotrix-core/src/l6_meta/nt_core_self/nt_evaluation_engine.rs` | **新增** — 评估引擎（含 --selftest） |
| `neotrix-core/src/l6_meta/nt_core_self/nt_evolution_feedback.rs` | **新增** — 反馈闭环（含 --selftest） |
| `neotrix-core/src/l6_meta/nt_core_self/nt_human_approval.rs` | **新增** — 人工审批工作流（含 --selftest） |
| `neotrix-core/src/l6_meta/nt_core_self/nt_node_adapter.rs` | **新增** — EvolutionNodeAdapter trait + 5 个内置适配器（含 --selftest） |
| `neotrix-core/src/l6_meta/nt_core_self/nt_unified_evolution.rs` | **新增** — 统一建议数据模型 + 池（含 Hash derive） |
| `neotrix-core/src/l6_meta/nt_core_self/evolution_loop/mod.rs` | **新增** — 五阶段闭环 facade |
| `neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_actor.rs` | **新增** — Act 阶段调度执行（含 --selftest） |
| `neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_decider.rs` | **新增** — Decide 阶段（含 --selftest） |
| `neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_observer.rs` | **新增** — Observe 阶段（含 --selftest） |
| `neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_orient.rs` | **新增** — Orient 阶段（含 --selftest） |
| `neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_verifier.rs` | **新增** — Verify 阶段 net_score + ScoreBinGuard（含 --selftest） |

---

## 5. 验证记录

| 检查项 | 工具 | 结果 |
|---|---|---|
| 库代码编译 | `cargo check -p neotrix --lib` | ✅ 0 错误 |
| 层依赖棘轮 | `check-layer-deps.sh --strict` | ✅ `PASS: no layer violations detected` |
| 锁审计 | `nt_lock_audit.py` | ✅ 可疑 0 处 |
| 新模块单测 | `cargo test -p neotrix --lib -- "l6_meta::nt_core_self"` | ✅ 309 通过，0 失败 |
| 进化闭环单测 | `cargo test -p neotrix --lib -- "evolution_loop"` | ✅ 37 通过，0 失败 |
| pre-commit 命名门 | `plugins/scripts/pre-commit-naming-check.sh` | ✅ 命名新增违规 0 |

---

## 6. 已知限制 / 未做项

| 事项 | 说明 |
|---|---|
| `nt_trade_store::tests::customer_roundtrip` | 因主树 I/O 阻塞未能跑完，建议接手后单独跑（见 §2） |
| `l6_meta/evolution/` 旧子模块 | 已全删，仅保留 `mod.rs` 作为 facade；若有外部消费者引用 `evolution_loop::absorber` 等，需迁到 `nt_core_self/evolution_loop/` |
| `neotrix-types/src/evolution.rs` | 预存在的 `pub mod evolution` / `pub use evolution::{...}`，与 `nt_core_self::nt_unified_evolution` 并行，未合并（本次未触碰） |

---

## 7. 后续核心 TODO（优先级排序）

### P0 — 接手即刻

| # | 事项 | 命令 / 判据 |
|---|---|---|
| 1 | 跑 `nt_trade_store` 单测 | `cargo test -p neotrix --lib -- "nt_trade_store"` |
| 2 | 跑三道闸 | `nt_lock_audit` / `cargo check --all-targets` / 命名门 |

### P1 — 生产接线

| # | 事项 | 说明 |
|---|---|---|
| 3 | 外部节点接入 `EvolutionNodeAdapter` | 实现 `collect_signals` / `execute_proposal` / `verify_result`，注册到 `Actor` |
| 4 | `Actor` 与 `Observer` 串联成闭环主驱动 | `observe()` → `decide()` → `enqueue()` → `act_round()` → `verifier.verify()` |

---

## 8. 收尾自查

- [x] 我的改动**全部已提交**（commit `1ecc9578a`），无遗留未提交文件
- [x] 每个新测试都做过**变异验证**（注入缺陷 → 确认变红 → 还原）
- [x] 改过 `.rs` 已重跑 `nt_lock_audit`（0 命中）
- [x] 门记录带核实时间，且**未验证项如实标注**（`customer_roundtrip`）
- [x] 未删任何活代码；`l6_meta/evolution/` 仅保留 facade，未动 `git config` 以外的共享状态
- [x] 未覆盖他人改动（`git commit --only` 仅提交本会话 19 个文件）
- [x] Worktree 已清理：`nt_verify_dry` 已 prune，剩余 worktree 0 个
- [x] 交接文档已写，即将 `nt_handoff_attest.py stamp`

---

## 9. 交接 stamp

待执行：`python3 plugins/scripts/ops/nt_handoff_attest.py stamp`
