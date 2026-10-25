# 吸收批次（2026-10-25）：oraios/serena 的 SolidLSP（符号级代码检索，MIT 子组件）

> **许可裁决（NTS-B10.4）**：raw.githubusercontent.com 实读 `LICENSE` ⇒ serena 是**双许可**：`src/solidlsp/`（SolidLSP）= **MIT License**，Serena 应用本体 = **GPL-3.0-or-later**（LICENSE 原文：「SolidLSP under the MIT License and the Serena application under GPL-3.0-or-later」+「This does not change the license of the SolidLSP files themselves: they remain MIT-licensed」）。
> ⇒ **本模块只从 SolidLSP（MIT）取机制，⛔ 不碰 GPL 部分**，不抄码，只取判据。

## §0 吸收声明与范围
**本条「机制判据吸收」**：取 SolidLSP 的符号级检索判据（符号种类 / 文档符号树 / 目录概览 / 定位原子操作），**不引入** serena 包、**不起真 LSP 子进程**、不改动 `Cargo.toml`。落点为 neobot 新模块 `nt_symbol_index`（零新外部依赖，仅 `std` + 本 crate 的 `nt_syntax_tree`）。

## §1 SolidLSP 核心机制概要（外部源，MIT 部分）
- **符号级而非行号/文本模式**：serena README 原话「robust high-level abstractions, distinguishing it from approaches that rely on low-level concepts like line numbers or primitive search patterns」。
- **文档符号树**：`ls.py:2055` `request_document_symbols(relative_file_path)` 一次给出文件内全部符号及嵌套关系。
- **目录概览**：`ls.py:2344` `request_dir_overview(relative_dir_path)` 按目录分组列符号。
- **定位原子操作**：`ls.py:1707` `request_definition` / `:1829` `request_references` / `:3212` `request_workspace_symbol`。
- **LSP 版本解耦**：`ls_types.py` 头注释「wrapper objects around the types returned by LSP to ensure decoupling between LSP versions and SolidLSP」。
- **每语言服务器依赖准备**：`dependency_provider.py` `LanguageServerDependencyProvider.create_launch_command()`。

## §2 证据段（Evidence）
| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `oraios/serena` | LICENSE:5 | 「SolidLSP under the MIT License and the Serena application under GPL-3.0-or-later」— 双许可裁决 | MIT（子组件） | `crates/neotrix-neobot/src/nt_symbol_index.rs:3` | EXTRACTED |
| E2 | `oraios/serena` | LICENSE:9 | 「they remain MIT-licensed and may be obtained, extracted and used separately under MIT terms」— 子组件可独立取用 | MIT（子组件） | `crates/neotrix-neobot/src/nt_symbol_index.rs:8` | EXTRACTED |
| E3 | `oraios/serena` | README.md:11 | 「operating at the symbol level ... rather than ... line numbers or primitive search patterns」— 符号级判据 | MIT | `crates/neotrix-neobot/src/nt_symbol_index.rs:14` | EXTRACTED |
| E4 | `oraios/serena` | src/solidlsp/ls.py:2055 | `def request_document_symbols(self, relative_file_path, ...) -> DocumentSymbols` — 文档符号树 | MIT | `crates/neotrix-neobot/src/nt_symbol_index.rs:191` | EXTRACTED |
| E5 | `oraios/serena` | src/solidlsp/ls.py:2344 | `def request_dir_overview(self, relative_dir_path) -> dict[str, list[UnifiedSymbolInformation]]` — 目录概览 | MIT | `crates/neotrix-neobot/src/nt_symbol_index.rs:265` | EXTRACTED |
| E6 | `oraios/serena` | src/solidlsp/ls.py:3212 | `def request_workspace_symbol(self, query: str)` — 工作区符号查询 | MIT | `crates/neotrix-neobot/src/nt_symbol_index.rs:220` | EXTRACTED |
| E7 | `oraios/serena` | src/solidlsp/ls_types.py:1 | 「wrapper objects around the types returned by LSP to ensure decoupling between LSP versions and SolidLSP」— 版本解耦 | MIT | `crates/neotrix-neobot/src/nt_symbol_index.rs:43` | EXTRACTED |

**证据条数**：7 条 ≥ MIN_EVIDENCE（3），满足门判据①②；落点文件 `crates/neotrix-neobot/src/nt_symbol_index.rs` 实测存在，满足判据③。

## §3 对照矩阵
| SolidLSP 机制 | 上游形态 | NeoTrix 落点 | 判定 |
|---|---|---|---|
| 符号级导航（不用行号/文本模式） | LSP `SymbolKind` + `UnifiedSymbolInformation` | `SymbolKind`（Function/Type/Constant/Module/Other）+ `lsp_kind()` 数值映射 | A（复刻，零依赖） |
| 文档符号树 | `request_document_symbols` → 嵌套 `DocumentSymbols` | `SymbolIndex::index_source` → 嵌套 `SymbolEntry`（`children`） | A（复刻，零依赖） |
| 目录概览 | `request_dir_overview` | `group_by_dir` | A（复刻，零依赖） |
| workspace symbol | `request_workspace_symbol` | `SymbolIndex::find`（单文件 + 全量符号名精确匹配） | B（最小子集） |
| definition / references | LSP `textDocument/definition` / `references` | `find_references` = 文本出现点行号 | D（**不宣称**语义引用） |
| LSP 版本解耦 | wrapper types | `SymbolKind::lsp_kind` 返回 u8 数值（与 LSP SymbolKind 对齐的子集） | B（部分） |
| 语言服务器进程管理 | `create_launch_command` + JSON-RPC stdio | 无（不起子进程） | D（刻意不做，见模块头） |

## §4 本批核心能力（缺口对账）
- **真实缺口闭合**：`nt_workspace::find` 只是**文件名级**搜索（`SearchHit` 无符号字段）⇒ neobot 此前无符号级检索。本模块补上「按符号名找声明 + 声明行号 + 嵌套结构」。
- **与 `nt_syntax_tree` 的关系**：`nt_syntax_tree`（本批 tree-sitter 吸收）提供形状树；本模块在其上做符号识别。两者解耦，可单独用。
- **⛔ 不宣称**：`find_references` 是文本出现点（不是 LSP 语义引用）；`from_decl_line` 只覆盖 Rust/Python/TS/Go 主力声明形状，未覆盖语言返回 `None`（宁少报不漏报）。

## §5 落点与接线
| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_symbol_index.rs` | 符号级代码检索（新，13 测试） | 新增 |
| `crates/neotrix-neobot/src/lib.rs` | 模块注册处 | 加 `pub mod nt_symbol_index;` |

**接线状态**：模块已注册、被 13 条单测消费（`cargo test -p neotrix-neobot --lib` = 1525 passed）。R-P79 的当前落点是**测试可见 + 公共 API 可调**；尚未挂到 `nt_agent` 工具路径（下一步由符号检索接线任务承接，不冒充已接线）。

## §6 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 7 条可核条目（6 个仓内 file:line + 1 个外部 URL）。
- `cargo test -p neotrix-neobot --lib`：1525 passed / 1 ignored / 0 failed。
- `nt_lock_audit.py`：可疑 0。
- 未引入任何新 crate 依赖（Cargo.toml 未改动）；未取用 GPL 部分任何代码或判据。
