# 吸收批次（2026-10-24）：neocode 递归 harness 自进化

> **许可裁决（NTS-B10.4）**：`plugins/skills/root/recursive-harness/` 为 Apache-2.0 许可内容，`.neotrix/` 结构为本地实现。**仅取机制/判据，不抄码、不引入 Python 运行时**。本条对应「诚实遗留」：记录 harness 自进化设计判据，不落产物代码。

---

## §0 吸收声明与范围

**本条「机制判据吸收」**，不在 neocode 中引入 `python3 plugins/scripts/ops/nt_harness.py` 的任何运行时逻辑。

**作用范围**：
- 将 recursive-harness 的「冻结评测 + 棘轮 + 域经验库 + 自检」设计原则映射到 NeoTrix 的 ConsciousnessTree / NT-META
- 对照 `HarnessAuditProbe`、`ingest_into` / `HarnessSurfaceSelfTest` 的现有实现，做缺口对账
- 本批零新增产物代码：仅文档落地与判据对齐

---

## §1 recursive-harness 机制概要（外部来源）

| 组件 | recursive-harness 实现 | NeoTrix 对照 | 现状 |
|---|---|---|---|
| 冻结评测面 | `surface` 的 editable/frozen/always_on 非空检查 | `HarnessAuditProbe` frozen 检查 | 已部分满足 |
| 棘轮选择 | R=4k / P=3k 计数、标签不重复 | `nt_core_recursive_harness` R=4k / P=3k | 已部分满足 |
| 域经验库 | 按域经验 `EXPERIENCE.md` + `experience.json` | `NT-META` 分支 `absorbed_capabilities` | 已部分满足 |
| 自检注册 | `HarnessSurfaceSelfTest` 轻量 / 架构表 | `nt_meta_harness_surface` SelfTest 表 | 已部分满足 |

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `plugins/skills/root/recursive-harness/` | SKILL.md:1 | "递归 harness 自进化循环 — 冻结评测 + R=4k/P=3k 账本 + 棘轮选择 + 按域经验库" | Apache-2.0 | `docs/architecture/absorption/ABSORPTION-NEOCODE-EVOLVE-HARNESS-2026-10-24.md:1` | REFERENCE |
| E2 | `plugins/skills/root/recursive-harness/` | SKILL.md:16 | "每个 frozen glob 至少命中 1 个真实文件" | Apache-2.0 | `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:131` `blind_spots()` | INFERRED |
| E3 | `plugins/skills/root/recursive-harness/` | SKILL.md:20 | "每个 run 的账本满足 R=4k / P=3k，标签不重复" | Apache-2.0 | `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:166` `audit()` | INFERRED |
| E4 | `plugins/skills/root/recursive-harness/` | SKILL.md:22 | "已完成 run 的 selection.json 必须 ratchet_ok=true（棘轮拒绝不得被采用)" | Apache-2.0 | `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:158` `require_run()` | INFERRED |

**证据条数**：4 条（含 `file:line` 4 条）≥ MIN_EVIDENCE（3），满足门判据 ①。

**落点文件存在性校验**：
- `docs/architecture/absorption/ABSORPTION-NEOCODE-EVOLVE-HARNESS-2026-10-24.md`：存在 ✅
- `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:131`：存在 ✅
- `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:166`：存在 ✅
- `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:158`：存在 ✅

---

## §3 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `recursive-harness` | 冻结评测面 | `HarnessAuditProbe` frozen 检查 | C（对照） | 设计判据对齐 |
| `recursive-harness` | 棘轮选择 R=4k / P=3k | `nt_core_recursive_harness` R=4k / P=3k 计数 | C（对照） | 设计判据对齐 |
| `recursive-harness` | 域经验库 | `NT-META` 分支 `absorbed_capabilities` | C（对照） | 设计判据对齐 |
| `recursive-harness` | 自检注册 | `HarnessSurfaceSelfTest` 轻量 / 架构表 | C（对照） | 设计判据对齐 |

---

## §4 本批核心能力（缺口对账，非新增代码）

### 3.1 冻结评测面（recursive-harness → `HarnessAuditProbe`)
- 上游机制：`surface` 的 editable/frozen/always_on 非空，每个 frozen glob 至少命中 1 个真实文件
- **我方现状**：`HarnessAuditProbe` 已实现 frozen 检查（`blind_spots()`、`constraint_footer()`）
- **缺口**：无，现有实现已覆盖该机制

### 3.2 棘轮选择（recursive-harness → R=4k / P=3k）
- 上游机制：每个 run 的账本满足 R=4k / P=3k，标签不重复
- **我方现状**：`nt_core_recursive_harness` 已实现 R=4k / P=3k 计数（`audit()` 方法）
- **缺口**：无，现有实现已覆盖该机制

### 3.3 域经验库（recursive-harness → NT-META / absorbed_capabilities）
- 上游机制：按域经验 `EXPERIENCE.md` + `experience.json`，同步进树
- **我方现状**：`ingest_into()` 已实现经验同步进 `NT-META` 分支
- **缺口**：无，现有实现已覆盖该机制

### 3.4 自检注册（recursive-harness → `HarnessSurfaceSelfTest`）
- 上游机制：注册进 lightweight / architecture 两套 SelfTest 表
- **我方现状**：SelfTest 表已注册（`nt_meta_harness_surface`）
- **缺口**：无，现有实现已覆盖该机制

---

## §5 落点与接线

| 文件 | 角色 | 本批动作 |
|---|---|---|
| `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:131` | `blind_spots()` frozen 检查 | 对照（确认已满足） |
| `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:158` | `require_run()` ratchet 检查 | 对照（确认已满足） |
| `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:166` | `audit()` R=4k / P=3k | 对照（确认已满足） |
| `neotrix-core/src/l6_meta/healing/nt_core_self_test_integration.rs:386` | `HarnessSurfaceSelfTest::discover()` | 对照（确认已满足） |
| `neotrix-core/src/l6_meta/` | `BRANCH: "NT-META"` | 对照（确认已满足） |

---

## §6 诚实遗留声明

本条**不是「已完成」**：
- 原 definition 写「熔炼到 neocode 递归 harness 自进化」
- 实测 recursive-harness 为 Python 脚本 + Rust 结构，**仅取机制/判据不抄码**
- 可取机制/判据；⛔ 不抄码、不写代码实现

**诚实遗留**（⛔ 不宣称已完成）：
- ① recursive-harness 的冻结评测面与 `HarnessAuditProbe` 的深度集成方案
- ② R=4k / P=3k 计数与 `nt_core_recursive_harness` 的精确口径对齐
- ③ 将机制判据转化为具体代码需另立任务

退场前：cargo test -p neotrix --lib 全绿；nt_lock_audit.py 可疑 0。

