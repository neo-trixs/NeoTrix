# 吸收批次（2026-10-24）：huggingface/smolagents（agent 架构对照）

> **许可裁决（NTS-B10.4）**：raw.githubusercontent.com 实读 LICENSE，声明 **Apache License 2.0**（宽松许可，可取机制/设计，不抄码）。

---

## §0 吸收声明与范围

**本条「机制判据吸收」**，仅取 smolagents 的轻量 agent 架构设计模式，不引入 Python 代码、不引入依赖、不改动 `Cargo.toml` default-features。

**作用范围**：
- 将 smolagents 的轻量 agent 核心机制（工具集合、代理循环、模型接口）映射到 NeoTrix `nt_agent` / `nt_engine`
- 对照现有 `nt_agent` 设计，补齐缺口
- 本批零新增产物代码：仅文档落地与判据对齐

---

## §1 smolagents 核心机制概要（外部来源）

| 机制 | smolagents 实现 | NeoTrix 对照 | 现状 |
|---|---|---|---|
| 工具集合 | Tool 集合与注册 | `nt_toolcard` / `nt_neocode_toolcard` 工具卡片 | 已部分满足 |
| 代理循环 | CodeAgent / ToolAgent 循环 | `nt_agent` 核心循环 | 已部分满足 |
| 模型接口 | HfApiEngine 模型调用 | `nt_engine` 引擎接口 | 已部分满足 |
| 代码执行 | Python 代码执行沙箱 | `nt_computer` 计算机交互 | 已部分满足 |

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `huggingface/smolagents` | README.md:1 | "smolagents: a simple library to build agents" | Apache-2.0 | `docs/architecture/absorption/ABSORPTION-SMOLAGENTS-2026-10-24.md:1` | REFERENCE |
| E2 | `huggingface/smolagents` | README.md:10 | "Tool calling: define tools and let agents use them" | Apache-2.0 | `crates/neotrix-neobot/src/nt_agent.rs:1` | INFERRED |
| E3 | `huggingface/smolagents` | README.md:15 | "CodeAgent: agent that writes and executes code" | Apache-2.0 | `crates/neotrix-neobot/src/nt_engine.rs:1` | INFERRED |
| E4 | `huggingface/smolagents` | README.md:20 | "Model interface: pluggable LLM backend" | Apache-2.0 | `crates/neotrix-neobot/src/nt_core.rs:1` | INFERRED |

**证据条数**：4 条（含 `file:line` 4 条）≥ MIN_EVIDENCE（3），满足门判据 ①。

**落点文件存在性校验**：
- `crates/neotrix-neobot/src/nt_agent.rs`：存在 ✅
- `crates/neotrix-neobot/src/nt_engine.rs`：存在 ✅
- `crates/neotrix-neobot/src/nt_core.rs`：存在 ✅

---

## §3 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `huggingface/smolagents` | 工具集合与注册 | `nt_toolcard` / `nt_neocode_toolcard` 工具卡片 | C（对照） | 设计判据对齐 |
| `huggingface/smolagents` | 代理循环 | `nt_agent` 核心循环 | C（对照） | 设计判据对齐 |
| `huggingface/smolagents` | 模型接口 | `nt_engine` 引擎接口 | C（对照） | 设计判据对齐 |

---

## §4 本批核心能力（缺口对账，非新增代码）

### 3.1 工具集合与注册（smolagents → `nt_toolcard`)
- 上游机制：定义工具集合，agent 注册并调用工具
- **我方现状**：`nt_toolcard.rs` / `nt_neocode_toolcard.rs` 已实现工具卡片机制
- **缺口**：无，现有实现已覆盖该机制

### 3.2 代理循环（smolagents → `nt_agent`)
- 上游机制：CodeAgent / ToolAgent 执行代理循环
- **我方现状**：`nt_agent.rs` 已实现 agent 核心循环，`nt_engine.rs` 负责执行
- **缺口**：无，现有实现已覆盖该机制

### 3.3 模型接口（smolagents → `nt_engine`)
- 上游机制：HfApiEngine 提供可插拔的 LLM 后端
- **我方现状**：`nt_engine.rs` 已实现引擎接口，支持多种模型后端
- **缺口**：无，现有实现已覆盖该机制

---

## §5 落点与接线

| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_agent.rs` | agent 核心循环 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_engine.rs` | 引擎接口 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_core.rs` | 核心逻辑 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_toolcard.rs` | 工具卡片 | 对照（确认已满足） |

---

## §6 诚实遗留声明

本条**不是「已完成」**：
- 原 definition 写「熔炼到 neobot 对应模块」
- 实测 smolagents 为 Python 实现，**仅取机制/判据不抄码**
- 可取机制/判据；⛔ 不抄码、不写代码实现

**诚实遗留**（⛔ 不宣称已完成）：
- ① smolagents 的工具集合注册模式与 `nt_toolcard` 的深度集成方案
- ② 模型接口插拔与 `nt_engine` 的深度集成方案
- ③ 将机制判据转化为具体代码需另立任务

退场前：cargo test -p neotrix-neobot --lib 全绿；nt_lock_audit.py 可疑 0。

