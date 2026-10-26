# 交接 — 全局审计存量首批真死删除（2026-10-26）

## 任务背景
用户要求「继续负责修复」并明确：审计告警（dead 1287 / file_local 6313 长期棘轮）发现即解决，
不再区分长期/短期。继承窗提到主树 60 处他窗 WIP 未触碰、session_core 执行面接线为既有登记项。

## 关键纪律（先读现场，不盲目动手）
- 审计脚本 `nt_zero_consumer_audit.py` 自己声明「本清单是**候选**而非判决，须人工开码确认」。
- AGENTS.md：扫描器告警 ≠ 缺陷；证据粒度决定结论粒度；⛔ 不再批量标注，必须逐条开码。
- 任务书给的 7617/1287/6313 是**陈旧快照**。本次干净检出真值：
  `7639 条候选（真死 1294 / 文件内自用 6345，涉及 1499 文件）` —— 数字已漂移。

## 已做的处置（最小可行、逐条开码、留可复算证据）

### 真死删除（3 条，全部来自 ZERO-CONSUMER-BATCH1 已裁决 `n` 档）
这 3 条在台账里曾被误标 `design-only / 保留并登记不删`，但现场开码证实全仓零引用、
无 facade 再导出、无测试、无 TS/JS 外部消费（`neotrix-core publish=false`）。正是本仓反复强调的
「台账判断可被后续开码推翻」。

| 符号 | 文件:行(原) | 现场证据 | 处置 |
|---|---|---|---|
| `get_cluster_stats` | `nt_memory_store.rs:903` | 与活接口 `list_clusters`+`update_cluster_stats` 重复同一事实；全仓零引用 | 删除 19 行 |
| `WeightedResult` | `nt_memory_community.rs:699` | 活实现 `weighted_fusion` 从不构造；全仓零引用 | 删除 5 行（含误标注释） |
| `AdaptiveSearchResult` + 孤儿 `GradedDocument` | `nt_memory_types.rs:214/225` | 被 `AdaptiveRagResult` 取代；`GradedDocument(String 拷贝)` 是活 `adaptive_rag.rs:16` 那份的孤儿副本，全仓零引用 | 删除 19 行 |

- 验证：`cargo check -p neotrix --lib` → **0 errors**（7 warnings 均为既有未用 import，非本次引入）。
- 复算：`rg -n` 排除注释行后 3 符号均只剩 0 命中（定义已删）。
- 台账：`zero-consumer-ledger-2026-10-21.tsv` 这 3 行 disposition 由 `delete-candidate` 改为 `deleted`，补落点 commit 与理由。
- 锁审计：`nt_lock_audit.py` → 可疑 0 处（本次未动锁相关代码）。

## 未做（受纪律/阻塞限制，非遗漏）

### `nt_neocode_session_core` 执行面接线（发现 3 后续，§5 三项）
- `fold_session` / `try_admit_prompt` / `deliver_inbox_for` / `next_step_for` / `group_by_session`
  全仓（含 neobot）真实调用 = **0**（`rg_reliable` trusted=True）。
- 接线点落在 neobot `nt_daemon.rs` / `nt_store*` / `bin/nt_neocode.rs`，
  这些文件属他窗正在大规模吸收的 neobot-neocode 区域（主树 `crates/neotrix-neobot/src/*` 上百 .rs WIP）。
- 按 AGENTS.md「同文件不并行改」「共享 index 双向污染」纪律，**此刻强行接线会与他窗 WIP 冲突**，
  故保持 `TODO.yml:absorb-opencode` + `ABSORPTION-OPENCODE-SESSION-CORE-2026-10-25.md §5` 登记，
  待 neobot 那批提交后由接续窗口做。本次不为「消除零消费者」而冒险制造合并冲突。

### 剩余 7626 条候选（dead 1291 / file_local 6345）
- 全部是 `pending-review` / `design-only` / `wiring-candidate` 档，须逐条开码，⛔ 批量删。
- 其中 `design-only` 多为「已建成未接线」的规格/兼容面（删=销毁规格），`wiring-candidate` 需补读点/接线，
  二者都不等于「可删」。已写入 `UNIFIED-FIX-ITERATION-EVOLUTION-PLAN-2026-10-22.md` 的迭代计划。
- 本次只动了 3 条已裁决 `n` 档，避免扩大风险面。

## 收工自查
- [x] 3 处真死删除，`cargo check -p neotrix --lib` 0 errors
- [x] 台账同步（`deleted` + 落点 commit）
- [x] `nt_lock_audit.py` 0 可疑
- [x] 未触碰他窗 WIP（neobot 区域及主树 60 处未提交改动均不在本次）
- [x] 未发现新引入的 unused import / 编译错误

## 下一步建议（接续窗口）
1. 等 neobot 提交后做 session_core 三项执行面接线（§5）。
2. 从台账 `pending-review` 208 条里挑「活模块内零引用、且非规格/兼容面」的条目逐条开码。
3. 每处置一条即更新台账 + 留可复算证据，避免再次批量标注。
