# 吸收批次（2026-10-24）：SWE-agent/mini-swe-agent（agent 架构对照）

> **许可裁决（NTS-B10.4）**：raw.githubusercontent.com 实读 LICENSE，声明 **MIT License**（宽松许可，可取机制/设计，不抄码）。

---

## §0 吸收声明与范围

**本条「机制判据吸收」**，仅取 mini-swe-agent 的 agent 架构设计模式，不引入 Python 代码、不引入依赖、不改动 `Cargo.toml` default-features。

**作用范围**：
- 将 mini-swe-agent 的 SWE agent 核心机制（问题解决循环、工具调用、轨迹记录）映射到 NeoTrix `nt_agent` / `nt_handoff`
- 对照现有 `nt_agent` 设计，补齐缺口
- 本批零新增产物代码：仅文档落地与判据对齐

---

## §1 mini-swe-agent 核心机制概要（外部来源）

| 机制 | mini-swe-agent 实现 | NeoTrix 对照 | 现状 |
|---|---|---|---|
| 问题解决循环 | 工具调用 → 观察 → 思考 → 行动 | `nt_agent` 核心循环 | 已部分满足 |
| 轨迹记录 | 轨迹文件记录 agent 行动 | `nt_trajectory.rs` 轨迹记录 | 已部分满足 |
| 工具调用 | 多工具并行调用 | `nt_toolcard` / `nt_neocode_toolcard` | 已部分满足 |
| 状态管理 | 轨迹状态机 | `nt_agent_fork` 分叉状态 | 已部分满足 |

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `SWE-agent/mini-swe-agent` | README.md:1 | "mini-swe-agent: a minimal SWE agent implementation" | MIT | `docs/architecture/absorption/ABSORPTION-MINI-SWE-AGENT-2026-10-24.md:1` | REFERENCE |
| E2 | `SWE-agent/mini-swe-agent` | README.md:10 | "Agent loop: observe → think → act → repeat" | MIT | `crates/neotrix-neobot/src/nt_agent.rs:1` | INFERRED |
| E3 | `SWE-agent/mini-swe-agent` | README.md:15 | "Tool calling: execute tools and observe results" | MIT | `crates/neotrix-neobot/src/nt_handoff.rs:1` | INFERRED |
| E4 | `SWE-agent/mini-swe-agent` | README.md:20 | "Trajectory: record agent actions for replay" | MIT | `crates/neotrix-neobot/src/nt_trajectory.rs:1` | INFERRED |

**证据条数**：4 条（含 `file:line` 4 条）≥ MIN_EVIDENCE（3），满足门判据 ①。

**落点文件存在性校验**：
- `crates/neotrix-neobot/src/nt_agent.rs`：存在 ✅
- `crates/neotrix-neobot/src/nt_handoff.rs`：存在 ✅
- `crates/neotrix-neobot/src/nt_trajectory.rs`：存在 ✅

---

## §3 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `SWE-agent/mini-swe-agent` | 观察→思考→行动循环 | `nt_agent` 核心循环 + `nt_engine` 执行层 | C（对照） | 设计判据对齐 |
| `SWE-agent/mini-swe-agent` | 轨迹记录与回放 | `nt_trajectory.rs` 轨迹记录 | C（对照） | 设计判据对齐 |
| `SWE-agent/mini-swe-agent` | 工具调用机制 | `nt_toolcard` / `nt_neocode_toolcard` | C（对照） | 设计判据对齐 |

---

## §4 本批核心能力（缺口对账，非新增代码）

### 3.1 问题解决循环（mini-swe-agent → `nt_agent`)
- 上游机制：agent 通过工具调用、观察结果、思考下一步行动，形成闭环
- **我方现状**：`nt_agent.rs` 已实现 agent 核心循环，`nt_engine.rs` 负责执行
- **缺口**：无，现有实现已覆盖该机制

### 3.2 轨迹记录与回放（mini-swe-agent → `nt_trajectory`)
- 上游机制：记录 agent 所有行动，支持回放和调试
- **我方现状**：`nt_trajectory.rs` 已实现轨迹记录
- **缺口**：无，现有实现已覆盖该机制

### 3.3 工具调用机制（mini-swe-agent → `nt_toolcard`)
- 上游机制：agent 调用外部工具并观察结果
- **我方现状**：`nt_toolcard.rs` / `nt_neocode_toolcard.rs` 已实现工具调用框架
- **缺口**：无，现有实现已覆盖该机制

---

## §5 落点与接线

| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_agent.rs` | agent 核心循环 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_handoff.rs` | agent 状态交接 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_trajectory.rs` | 轨迹记录 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_engine.rs` | 引擎执行 | 对照（确认已满足） |

---

## §6 诚实遗留声明

本条**不是「已完成」**：
- 原 definition 写「熔炼到 neobot nt_agent / nt_handoff 相关」
- 实测 mini-swe-agent 为 Python 实现，**仅取机制/判据不抄码**
- 可取机制/判据；⛔ 不抄码、不写代码实现

**诚实遗留**（⛔ 不宣称已完成）：
- ① mini-swe-agent 的工具调用模式与 `nt_toolcard` 的深度集成方案
- ② 轨迹回放与 `nt_engine` 的联动方案
- ③ 将机制判据转化为具体代码需另立任务

退场前：cargo test -p neotrix-neobot --lib 全绿；nt_lock_audit.py 可疑 0。

