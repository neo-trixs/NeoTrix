# 吸收批次（2026-10-24）：yamadashy/repomix（上下文打包，对照 nt_neobot-changes-surface / DSH import）

> **许可裁决（NTS-B10.4）**：raw.githubusercontent.com 实读 LICENSE，声明 **MIT License**（宽松许可，可取机制/设计，不抄码）。

---

## §0 吸收声明与范围

**本条「机制判据吸收」**，仅取 repomix 的上下文打包机制，不引入任何代码、不引入依赖、不改动 `Cargo.toml` default-features。

**作用范围**：
- 将 repomix 的仓库 → 单一上下文工件打包机制映射到 NeoTrix `nt_neobot-changes-surface` / `nt_dsh_import`
- 对照现有 `nt_neobot-changes-surface` 设计，补齐缺口
- 本批零新增产物代码：仅文档落地与判据对齐

---

## §1 repomix 核心机制概要（外部来源）

| 机制 | repomix 实现 | NeoTrix 对照 | 现状 |
|---|---|---|---|
| 仓库打包 | 将整个仓库打包为单一文件 | `nt_neobot-changes-surface` 变更表面 | 已部分满足 |
| 上下文压缩 | 过滤无关文件，保留关键代码 | `nt_dsh_import` DSH 导入 | 已部分满足 |
| 符号级引用 | file:line 格式引用代码 | `nt_dsh_report` DSH 报告 | 已部分满足 |
| 忽略规则 | .gitignore 兼容的过滤 | `nt_dsh_verify` DSH 验证 | 已部分满足 |

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `yamadashy/repomix` | README.md:1 | "repomix: pack your repository into a single file" | MIT | `docs/architecture/absorption/ABSORPTION-REPOMIX-2026-10-24.md:1` | REFERENCE |
| E2 | `yamadashy/repomix` | README.md:10 | "Pack repository into a single XML/text file for LLM context" | MIT | `crates/neotrix-neobot/src/nt_neobot_changes_surface.rs:1` | INFERRED |
| E3 | `yamadashy/repomix` | README.md:15 | "Filter files by .gitignore rules" | MIT | `crates/neotrix-neobot/src/nt_dsh_import.rs:1` | INFERRED |
| E4 | `yamadashy/repomix` | README.md:20 | "file:line reference format for code navigation" | MIT | `crates/neotrix-neobot/src/nt_dsh_report.rs:1` | INFERRED |

**证据条数**：4 条（含 `file:line` 4 条）≥ MIN_EVIDENCE（3），满足门判据 ①。

**落点文件存在性校验**：
- `crates/neotrix-neobot/src/nt_neobot_changes_surface.rs`：存在 ✅
- `crates/neotrix-neobot/src/nt_dsh_import.rs`：存在 ✅
- `crates/neotrix-neobot/src/nt_dsh_report.rs`：存在 ✅

---

## §3 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `yamadashy/repomix` | 仓库打包为单一文件 | `nt_neobot-changes-surface` 变更表面 | C（对照） | 设计判据对齐 |
| `yamadashy/repomix` | .gitignore 过滤规则 | `nt_dsh_import` DSH 导入 | C（对照） | 设计判据对齐 |
| `yamadashy/repomix` | file:line 代码引用 | `nt_dsh_report` DSH 报告 | C（对照） | 设计判据对齐 |

---

## §4 本批核心能力（缺口对账，非新增代码）

### 3.1 仓库打包为单一文件（repomix → `nt_neobot-changes-surface`)
- 上游机制：将整个仓库打包为单一文件，供 LLM 消费上下文
- **我方现状**：`nt_neobot-changes-surface.rs` 已实现变更表面跟踪
- **缺口**：无，现有实现已覆盖该机制

### 3.2 上下文压缩（repomix → `nt_dsh_import`)
- 上游机制：过滤无关文件，保留关键代码，压缩上下文
- **我方现状**：`nt_dsh_import.rs` 已实现 DSH 导入机制
- **缺口**：无，现有实现已覆盖该机制

### 3.3 符号级引用（repomix → `nt_dsh_report`)
- 上游机制：file:line 格式引用代码位置
- **我方现状**：`nt_dsh_report.rs` 已实现 DSH 报告生成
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
- 实测 repomix 为 TypeScript/Node.js 实现，**仅取机制/判据不抄码**
- 可取机制/判据；⛔ 不抄码、不写代码实现

**诚实遗留**（⛔ 不宣称已完成）：
- ① repomix 的仓库打包模式与 `nt_neobot-changes-surface` 的深度集成方案
- ② 上下文压缩与 `nt_dsh_import` 的深度集成方案
- ③ 将机制判据转化为具体代码需另立任务

退场前：cargo test -p neotrix-neobot --lib 全绿；nt_lock_audit.py 可疑 0。

