# 插件生态重构评估 v2 — 结论与剩余手术（2026-10-30）

> 本文件**复核并取代** `PLUGIN-ECOSYSTEM-EVAL-2026-10-29.md` 的结论（旧文件保留）。
> v1 的 S1（边界违例）已修；S2-S5 未开工。本文件只写**今日实测**与**是否值得做**。

## 0. 结论

**不需要整体重构，也不需要换语言/换目录。** 需要的是三件定向手术：脚本契约、孵化位台账、孤儿活性巡检。判据如下：

| 判据 | 今日实测 | 结论 |
|---|---|---|
| 内核/插件边界 | `check-crystal-plugins.sh --strict` rc=0（clean） | 边界有效，不重构 |
| 能力去重 | `check-capability-duplication.sh` rc=0，caps=3，violations=0 | 不重构 |
| 死配置标记 | `check-dead-config-flag.sh` rc=0，残留项均带外部消费者说明 | 不重构 |
| 门覆盖率 | `nt_gate_coverage.py` PASS（每道门接 CI 或带理由豁免） | 门禁体系成立 |
| 规模 | `plugins/` 1558 文件；晶体插件 83 个 `.rs` | 大但可管理 |
| 跨语言契约 | 无统一脚本契约（ts/py/sh/mjs 各写各的） | 需补 |
| 孵化位台账 | 无机器可读 OWNERSHIP | 需补 |
| 孤儿活性 | 无周期巡检 | 需补（advisory） |

**为什么不做整体重构**：v1 实测「抽样 15 个 `plugins/*.rs` 中 13 个零生产消费者」，但这是**孵化位设计意图**，不是缺陷。把它们删掉或强行接线会破坏热插拔；正确动作是**登记 + 巡检**，不是重写。

## 1. 定向手术清单（按优先级）

| 编号 | 手术 | 落点 | 验收判据 | 状态 |
|---|---|---|---|---|
| S1 | 晶体插件边界 2 处违例 | `nt_context_pressure.rs` / `plugins/mod.rs` | `check-crystal-plugins.sh --strict` rc=0 | 已完成（v1 提交 `778882a52`） |
| S2 | 跨语言脚本契约 | 新建 `plugins/scripts/ops/nt_script_contract.py` + 门 | 重复意图可枚举；不删任何脚本 | 未开工 |
| S3 | 孵化位台账 | 两个 `plugins/mod.rs` 的 `pub mod` 旁 | 机器可读；缺失只告警 | 未开工 |
| S4 | 孤儿活性巡检 | `nt_plugin_health.py`（季度） | 零消费者标 dormant，不删 | 未开工 |
| S5 | 重导出兼容全量复核 | `check-crystal-plugins.sh` G3 | 覆盖 `pub use m::*`；`--selftest` 死/活两态 | 未开工 |
| S6 | 新增：脚本入口自证清单 | `nt_evolution_loop.py` 的检查表 | 新脚本要么有 `--selftest`，要么登记豁免 | 本窗新增（见 §3） |

**排序理由**：S2 是「防止同一意图多实现继续漂移」的根因；S3/S4 是台账与巡检，成本低、收益长期；S5 是门的判据补漏。S6 是本次自进化闭环带来的新需求：脚本多了以后，「谁在跑、坏了谁报警」必须可枚举。

## 2. 不取项（明确排除）

- 不把 `plugins/` 统一成单一语言：Rust 内核 + Python 能力脚本 + Shell 短门是 `ADR-RUST-PYTHON-SEAM-2026-10-15` 的既有裁决，不重议。
- 不删除孤儿插件：孵化位是设计意图。
- 不做目录大搬迁：2026-09-28 的教训是「层归属显式化」而不是搬目录（`DIR-REMEDY-2026-09-28.md` §2.5）。
- 不在共享工作树里批量改 `plugins/*.rs`：他窗 WIP 未清，批量改动会夹带。

## 3. 本次新增的可观测面

`plugins/scripts/ops/nt_evolution_loop.py` 把「插件/门」当成被审计对象：

- 默认检查表含 6 项：layer-deps、unwrap、lock-audit、gate-coverage、claims-numbers、absorption-evidence。
- 输出 JSON 账本 + markdown 报告到 `docs/sessions/logs/evolution-loop/`（gitignored）。
- `--apply` 只做 allowlist 机械修复，修完立刻重跑对应门；不过则回滚。
- `--selftest` 19 条断言，含「死检查不得当绿」「修了但门仍红必须回滚」；四个变异探针全部被抓（详见实施计划）。

这解决的是「插件生态里脚本越来越多，但没有统一的自检/回归面」的问题，属于 S6 的第一块。

## 4. 证据/引文

今日实测命令与结果（可复跑）：

1. `bash plugins/scripts/check-crystal-plugins.sh --strict` → rc=0（clean）。
2. `bash plugins/scripts/check-capability-duplication.sh` → rc=0，caps=3，violations=0。
3. `bash plugins/scripts/check-dead-config-flag.sh` → rc=0，残留项带「外部消费者(serde/uniffi)」说明。
4. `python3 plugins/scripts/ops/nt_gate_coverage.py` → PASS。
5. `python3 plugins/scripts/ops/nt_evolution_loop.py --selftest` → SELFTEST PASS（19 assertions）。

仓内落点（落点文件均存在）：

- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/plugins/mod.rs:1` — 晶体插件注册面。
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_plugin_contract.rs:1` — 插件契约。
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_context_pressure.rs:1` — S1 边界修复点。
- 落点：`plugins/scripts/ops/nt_gate_coverage.py:1` — 门覆盖判据。
- 落点：`plugins/scripts/check-crystal-plugins.sh:1` — 内核/插件边界门。
- 落点：`plugins/scripts/ops/nt_evolution_loop.py:44` — 本次新增的审计闭环（CHECK 表）。
- 落点：`docs/architecture/misc/misc/OWNERSHIP.md:1` — 层归属裁决表（孵化位登记应与之对齐）。

外部对照：

- https://github.com/anomalyco/opencode (MIT) — 插件面与脚本注册的可观察形态。
- https://github.com/OpenHands/OpenHands (MIT) — 插件/工具注册与沙箱隔离的对照。

> 结论的边界：本评估只覆盖「是否重构」。S2-S5 未开工，不能把「评估通过」当成「手术完成」。
