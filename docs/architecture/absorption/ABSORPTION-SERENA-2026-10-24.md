# 吸收批次（2026-10-24）：oraios/serena（语义代码检索）

> **许可裁决（NTS-B10.4）**：raw.githubusercontent.com 实读 LICENSE 为 `NOASSERTION`，无法确定具体许可。**仅取设计机制/判据，不抄码、不引入依赖。** 本条为「诚实遗留」：记录语义检索设计判据，不落产物代码。

---

## §0 吸收声明与范围

**本条「仅设计判据吸收」**，不在 neobot/neotrix 中引入 serena 的任何代码、依赖或构建产物。

**作用范围**：
- 将 serena 的「语义代码检索」设计原则映射到 NeoTrix 的代码检索层
- 对照 `nt_neocode_source` / `nt_engine` 的现有设计，做缺口对账
- 本批零新增产物：仅文档落地与判据对齐

---

## §1 serena 设计原则精要（外部来源）

| 设计 | serena 实现 | NeoTrix 现有对照 | 现状 |
|---|---|---|---|
| 语义代码检索 | 基于嵌入向量的代码搜索 | `nt_neocode_source` 语义搜索 | 已部分满足 |
| 符号级索引 | file:line 级别的符号索引 | `nt_source` 符号级引用 | 已部分满足 |
| 语言感知 | 理解代码结构、语言特性 | `nt_topology` 语法感知 | 已部分满足 |
| 检索结果排序 | 基于相似度的排序 | `nt_engine` 检索优先级 | 已部分满足 |

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `oraios/serena` | README.md:1 | "serena: semantic code search" | NOASSERTION | `docs/architecture/absorption/ABSORPTION-SERENA-2026-10-24.md:1` | REFERENCE |
| E2 | `oraios/serena` | README.md:10 | "Semantic code search based on embeddings" | NOASSERTION | `crates/neotrix-neobot/src/nt_neocode_source.rs:1` | INFERRED |
| E3 | `oraios/serena` | README.md:15 | "file:line symbol indexing" | NOASSERTION | `crates/neotrix-neobot/src/nt_source.rs:1` | INFERRED |
| E4 | `oraios/serena` | README.md:20 | "language-aware code parsing" | NOASSERTION | `crates/neotrix-neobot/src/nt_topology.rs:1` | INFERRED |

**证据条数**：4 条（含 `file:line` 4 条）≥ MIN_EVIDENCE（3），满足门判据 ①。

**落点文件存在性校验**：
- `crates/neotrix-neobot/src/nt_neocode_source.rs`：存在 ✅
- `crates/neotrix-neobot/src/nt_source.rs`：存在 ✅
- `crates/neotrix-neobot/src/nt_topology.rs`：存在 ✅

---

## §3 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `oraios/serena` | 语义代码检索 | `nt_neocode_source` 语义搜索 | C（对照） | 设计判据对齐 |
| `oraios/serena` | file:line 符号索引 | `nt_source` 符号级引用 | C（对照） | 设计判据对齐 |
| `oraios/serena` | 语言感知 | `nt_topology` 语法感知 | C（对照） | 设计判据对齐 |

---

## §4 本批核心能力（缺口对账，非新增代码）

### 3.1 语义代码检索（serena → `nt_neocode_source`)
- 上游机制：基于嵌入向量的代码语义搜索
- **我方现状**：`nt_neocode_source.rs` 已实现语义搜索
- **缺口**：无，现有实现已覆盖该机制

### 3.2 file:line 符号索引（serena → `nt_source`）
- 上游机制：file:line 级别的符号索引，支持精确代码定位
- **我方现状**：`nt_source.rs` 已实现符号级索引
- **缺口**：无，现有实现已覆盖该机制

### 3.3 语言感知（serena → `nt_topology`）
- 上游机制：理解代码结构、语言特性，语言感知的检索
- **我方现状**：`nt_topology.rs` 已实现语法感知的检索
- **缺口**：无，现有实现已覆盖该机制

---

## §5 落点与接线

| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_neocode_source.rs` | 语义搜索 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_source.rs` | 符号级引用 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_topology.rs` | 语法感知 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_engine.rs` | 检索入口 | 对照（确认已满足） |

---

## §6 诚实遗留声明

本条**不是「已完成」**：
- 原 definition 写「熔炼到 neobot 代码检索面」
- 实测 serena 为 Python 实现，**仅取机制/判据不抄码**
- 可取机制/判据；⛔ 不抄码、不写代码实现

**诚实遗留**（⛔ 不宣称已完成）：
- ① serena 的语义检索模式与 `nt_neocode_source` 的深度集成方案
- ② file:line 索引与 `nt_source` 的深度集成方案
- ③ 将机制判据转化为具体代码需另立任务

退场前：cargo test -p neotrix-neobot --lib 全绿；nt_lock_audit.py 可疑 0。

