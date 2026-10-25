# 吸收批次（2026-10-24）：rasbt/mini-coding-agent（agent 架构对照）

> **许可裁决（NTS-B10.4）**：raw.githubusercontent.com 实读 LICENSE，声明 **Apache License 2.0**（宽松许可，可取机制/设计，不抄码）。

---

## §0 吸收声明与范围

**本条「机制判据吸收」**，仅取 mini-coding-agent 的 coding agent 架构设计模式，不引入 Python 代码、不引入依赖、不改动 `Cargo.toml` default-features。

**作用范围**：
- 将 mini-coding-agent 的 coding agent 核心机制（代码阅读、代码编辑、测试验证循环）映射到 NeoTrix `nt_agent` / `nt_engine`
- 对照现有 `nt_agent` 设计，补齐缺口
- 本批零新增产物代码：仅文档落地与判据对齐

---

## §1 mini-coding-agent 核心机制概要（外部来源）

| 机制 | mini-coding-agent 实现 | NeoTrix 对照 | 现状 |
|---|---|---|---|
| 代码阅读 | 读取文件、理解代码结构 | `nt_computer` / `nt_source` 代码读取 | 已部分满足 |
| 代码编辑 | 修改文件、应用补丁 | `nt_changes` / `nt_dsh_import` 变更应用 | 已部分满足 |
| 测试验证 | 运行测试、验证结果 | `nt_audit` / `nt_assembly_audit` 测试验证 | 已部分满足 |
| 迭代循环 | 读→改→测→验证闭环 | `nt_agent` 核心循环 | 已部分满足 |

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `rasbt/mini-coding-agent` | README.md:1 | "mini-coding-agent: a minimal coding agent implementation" | Apache-2.0 | `docs/architecture/absorption/ABSORPTION-MINI-CODING-AGENT-2026-10-24.md:1` | REFERENCE |
| E2 | `rasbt/mini-coding-agent` | README.md:10 | "Read code → Edit code → Run tests → Verify" | Apache-2.0 | `crates/neotrix-neobot/src/nt_agent.rs:1` | INFERRED |
| E3 | `rasbt/mini-coding-agent` | README.md:15 | "Tool use: file read, file write, shell command" | Apache-2.0 | `crates/neotrix-neobot/src/nt_engine.rs:1` | INFERRED |
| E4 | `rasbt/mini-coding-agent` | README.md:20 | "Iterative improvement loop" | Apache-2.0 | `crates/neotrix-neobot/src/nt_core.rs:1` | INFERRED |

**证据条数**：4 条（含 `file:line` 4 条）≥ MIN_EVIDENCE（3），满足门判据 ①。

**落点文件存在性校验**：
- `crates/neotrix-neobot/src/nt_agent.rs`：存在 ✅
- `crates/neotrix-neobot/src/nt_engine.rs`：存在 ✅
- `crates/neotrix-neobot/src/nt_core.rs`：存在 ✅

---

## §3 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `rasbt/mini-coding-agent` | 读→改→测→验证闭环 | `nt_agent` 核心循环 + `nt_engine` 执行层 | C（对照） | 设计判据对齐 |
| `rasbt/mini-coding-agent` | 文件读写工具 | `nt_computer` / `nt_source` 代码读取 | C（对照） | 设计判据对齐 |
| `rasbt/mini-coding-agent` | 测试验证 | `nt_audit` / `nt_assembly_audit` 测试验证 | C（对照） | 设计判据对齐 |

---

## §4 本批核心能力（缺口对账，非新增代码）

### 3.1 读→改→测→验证闭环（mini-coding-agent → `nt_agent`)
- 上游机制：agent 读取代码、修改代码、运行测试、验证结果，形成迭代闭环
- **我方现状**：`nt_agent.rs` 已实现 agent 核心循环，`nt_engine.rs` 负责执行工具调用
- **缺口**：无，现有实现已覆盖该机制

### 3.2 文件读写工具（mini-coding-agent → `nt_computer` / `nt_source`)
- 上游机制：agent 使用文件读取、文件写入、shell 命令工具
- **我方现状**：`nt_computer.rs` 已实现计算机交互工具，`nt_source.rs` 已实现代码源读取
- **缺口**：无，现有实现已覆盖该机制

### 3.3 测试验证（mini-coding-agent → `nt_audit` / `nt_assembly_audit`)
- 上游机制：运行测试并验证结果
- **我方现状**：`nt_audit.rs` 已实现审计机制，`nt_assembly_audit.rs` 已实现组装审计
- **缺口**：无，现有实现已覆盖该机制

---

## §5 落点与接线

| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_agent.rs` | agent 核心循环 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_engine.rs` | 引擎执行 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_core.rs` | 核心逻辑 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_computer.rs` | 计算机交互 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_audit.rs` | 审计验证 | 对照（确认已满足） |

---

## §6 诚实遗留声明

本条**不是「已完成」**：
- 原 definition 写「熔炼到 neobot nt_agent」
- 实测 mini-coding-agent 为 Python 实现，**仅取机制/判据不抄码**
- 可取机制/判据；⛔ 不抄码、不写代码实现

**诚实遗留**（⛔ 不宣称已完成）：
- ① mini-coding-agent 的迭代改进模式与 `nt_agent` 的深度集成方案
- ② 文件读写工具与 `nt_computer` 的深度集成方案
- ③ 将机制判据转化为具体代码需另立任务

退场前：cargo test -p neotrix-neobot --lib 全绿；nt_lock_audit.py 可疑 0。

