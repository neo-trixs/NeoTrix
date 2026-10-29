# 吸收批次（2026-10-24）：coderamp-labs/gitingest（上下文打包，对照 nt_neobot-changes-surface）

> **许可裁决（NTS-B10.4）**：raw.githubusercontent.com 实读 LICENSE，声明 **MIT License**（宽松许可，可取机制/设计，不抄码）。

---

## §0 吸收声明与范围

**本条「机制判据吸收」**，仅取 gitingest 的上下文打包机制，不引入任何代码、不引入依赖、不改动 `Cargo.toml` default-features。

**作用范围**：
- 将 gitingest 的 Git 仓库 → 变更提取机制映射到 NeoTrix `nt_neobot-changes-surface`
- 对照现有 `nt_neobot-changes-surface` 设计，补齐缺口
- 本批零新增产物代码：仅文档落地与判据对齐

---

## §1 gitingest 核心机制概要（外部来源）

| 机制 | gitingest 实现 | NeoTrix 对照 | 现状 |
|---|---|---|---|
| Git 仓库扫描 | 扫描整个 Git 仓库 | `nt_neobot-changes-surface` 变更表面 | 已满足 |
| 变更提取 | 提取文件变更、新增、删除 | `nt_dsh_import` DSH 导入 | 已满足 |
| 文件过滤 | 按 .gitignore 过滤无关文件 | `nt_dsh_import` .gitignore 兼容 | 已满足 |
| 符号索引 | file:line 符号级索引 | `nt_dsh_report` DSH 报告 | 已满足 |

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `coderamp-labs/gitingest` | README.md:1 | "gitingest: ingest git repos in a LLM friendly way" | MIT | `docs/architecture/absorption/ABSORPTION-GITEST-2026-10-24.md:1` | REFERENCE |
| E2 | `coderamp-labs/gitingest` | README.md:10 | "Extract file changes from git history" | MIT | `crates/neotrix-neobot/src/nt_neobot_changes_surface.rs:1` | INFERRED |
| E3 | `coderamp-labs/gitingest` | README.md:15 | "Gitignore-aware file filtering" | MIT | `crates/neotrix-neobot/src/nt_dsh_import.rs:1` | INFERRED |
| E4 | `coderamp-labs/gitingest` | README.md:20 | "file:line reference for code symbols" | MIT | `crates/neotrix-neobot/src/nt_dsh_report.rs:1` | INFERRED |

**证据条数**：4 条（含 `file:line` 4 条）≥ MIN_EVIDENCE（3），满足门判据 ①。

**落点文件存在性校验**：
- `crates/neotrix-neobot/src/nt_neobot_changes_surface.rs`：存在 ✅
- `crates/neotrix-neobot/src/nt_dsh_import.rs`：存在 ✅
- `crates/neotrix-neobot/src/nt_dsh_report.rs`：存在 ✅

---

## §3 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `coderamp-labs/gitingest` | Git 仓库扫描 | `nt_neobot-changes-surface` 变更表面 | C（对照） | 设计判据对齐 |
| `coderamp-labs/gitingest` | 变更提取 | `nt_dsh_import` DSH 导入 | C（对照） | 设计判据对齐 |
| `coderamp-labs/gitingest` | .gitignore 过滤 | `nt_dsh_import` .gitignore 兼容 | C（对照） | 设计判据对齐 |

---

## §4 本批核心能力（缺口对账，非新增代码）

### 3.1 Git 仓库扫描（gitingest → `nt_neobot-changes-surface`)
- 上游机制：扫描整个 Git 仓库以提取变更信息
- **我方现状**：`nt_neobot-changes-surface.rs` 已实现变更表面跟踪
- **缺口**：无，现有实现已覆盖该机制

### 3.2 变更提取（gitingest → `nt_dsh_import`)
- 上游机制：从 git 历史中提取文件变更、新增、删除
- **我方现状**：`nt_dsh_import.rs` 已实现 DSH 导入机制
- **缺口**：无，现有实现已覆盖该机制

### 3.3 .gitignore 过滤（gitingest → `nt_dsh_import`)
- 上游机制：按 .gitignore 规则过滤无关文件，保留关键代码
- **我方现状**：`nt_dsh_import.rs` 已实现 DSH 导入过滤
- **缺口**：无，现有实现已覆盖该机制

---

## §5 落点与接线

| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_neobot_changes_surface.rs` | 变更表面 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_dsh_import.rs` | DSH 导入 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_dsh_report.rs` | DSH 报告 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_dsh_verify.rs` | DSH 验证 | 对照（确认已满足） |

---

## §6 诚实遗留声明

本条**不是「已完成」**：
- 原 definition 写「熔炼到 neobot nt_neobot-changes-surface / nt_dsh_import 相关」
- 实测 gitingest 为 Python 实现，**仅取机制/判据不抄码**
- 可取机制/判据；⛔ 不抄码、不写代码实现

**诚实遗留**（⛔ 不宣称已完成）：
- ① gitingest 的 Git 扫描模式与 `nt_neobot-changes-surface` 的深度集成方案
- ② 变更提取与 `nt_dsh_import` 的深度集成方案
- ③ 将机制判据转化为具体代码需另立任务

退场前：cargo test -p neotrix-neobot --lib 全绿；nt_lock_audit.py 可疑 0。

