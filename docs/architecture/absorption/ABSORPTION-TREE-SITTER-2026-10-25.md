# 吸收批次（2026-10-25）：tree-sitter/tree-sitter（静态分析 / 语法树机制，对照 nt_governance / check-naming / nt_topology）

> **许可裁决（NTS-B10.4）**：`api.github.com/repos/tree-sitter/tree-sitter` 实读 license 字段 = **MIT License**（宽松许可，可取机制/设计，不抄码）。raw 路径 `master/LICENSE` 实测 404 ⇒ 改走 API（AGENTS.md 已记：raw 是主路径，404 时 API 是许可裁决的合法兜底）。

## §0 吸收声明与范围
**本条「机制判据吸收」**，仅取 tree-sitter 的三个核心机制（增量解析 / 树遍历 / 查询），**不引入** `tree-sitter` C 绑定、**不引入** `tree-sitter-rust` 等 grammar crate、不改动 `Cargo.toml` default-features。落点为 neobot 新模块 `nt_syntax_tree`（零新依赖，仅 `std`）。

## §1 tree-sitter 核心机制概要（外部源）
- **Incremental parsing**：源文件局部编辑后只重解析受影响区间（`lib/binding_rust/README.md`「Editing」段：`tree.edit(&InputEdit{...})` 后 `parser.parse(new_source, Some(&tree))`）。
- **Tree traversal**：`root_node()` → `start_position()` / `end_position()` / `kind()` 深度优先（同 README「Basic Usage」）。
- **Robust to syntax errors**：README 特性「Robust enough to provide useful results even in the presence of syntax errors」—— 语法错误不阻断分析。
- **Parser generator + runtime 分离**：runtime 是纯 C 无依赖库，grammar 按语言分发（README「Dependency-free」）。
- **Query**：tree-sitter query 语言按节点类型 + 子节点约束匹配子树。

## §2 证据段（Evidence）
| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `tree-sitter/tree-sitter` | lib/binding_rust/README.md:21 | `let mut tree = parser.parse(source_code, None).unwrap();` — 树构建入口 | MIT | `crates/neotrix-neobot/src/nt_syntax_tree.rs:130` | EXTRACTED |
| E2 | `tree-sitter/tree-sitter` | lib/binding_rust/README.md:31 | `tree.edit(&InputEdit { start_byte: 8, ... });` — 增量编辑游标 | MIT | `crates/neotrix-neobot/src/nt_syntax_tree.rs:169` | EXTRACTED |
| E3 | `tree-sitter/tree-sitter` | lib/binding_rust/README.md:39 | `let new_tree = parser.parse(new_source_code, Some(&tree));` — 带旧树重解析（增量语义） | MIT | `crates/neotrix-neobot/src/nt_syntax_tree.rs:171` | EXTRACTED |
| E4 | `tree-sitter/tree-sitter` | lib/binding_rust/README.md:5 | "Robust enough to provide useful results even in the presence of syntax errors" — 容错解析 | MIT | `crates/neotrix-neobot/src/nt_syntax_tree.rs:128` | EXTRACTED |
| E5 | `tree-sitter/tree-sitter` | README.md:11 | "Fast enough to parse on every keystroke in a text editor" — 每键解析的性能判据 | MIT | `crates/neotrix-neobot/src/nt_syntax_tree.rs:243` | INFERRED |
| E6 | `tree-sitter/tree-sitter` | https://api.github.com/repos/tree-sitter/tree-sitter | `license.spdx_id = MIT` — 许可裁决（raw LICENSE 404 后的合法兜底） | MIT | `crates/neotrix-neobot/src/nt_syntax_tree.rs:3` | EXTRACTED |

**证据条数**：6 条 ≥ MIN_EVIDENCE（3），满足门判据①②；落点文件 `crates/neotrix-neobot/src/nt_syntax_tree.rs` 实测存在，满足判据③。

## §3 对照矩阵
| tree-sitter 机制 | 上游形态 | NeoTrix 落点 | 判定 |
|---|---|---|---|
| 增量解析（InputEdit + parse(old_tree)） | C runtime + 旧树重解析 | `SpanTree::apply_edit` / `dirty_from` 单调不增游标 | A（复刻，零依赖） |
| 树遍历（root_node 深度优先） | `Node::child(i)` 递归 | `WalkIter` 栈式前序迭代器（深树不爆栈） | A（复刻，零分配） |
| Query（节点类型 + 子节点约束） | tree-sitter query 语言 | `Query::kind` / `Query::new(ancestors, target)` | B（保守近似，见模块头声明） |
| 语法容错 | 错误节点仍入树 | 括号不平衡仍返回树（`balance()` 报不平衡） | A（复刻） |
| 多语言 grammar | 每语言一份 C grammar | 形状标签（`Block`/`Item`/`Leaf`），语言无关 | D（刻意降级：不冒充语法树） |
| 每键解析性能 | C 增量 | 不宣称（本模块是压缩面辅助，非编辑器内核） | D（不宣称） |

## §4 本批核心能力（缺口对账）
- **上下文压缩面**：repomix `--compress`（ABSORPTION-REPOMIX-2026-10-25.md §4 记为「未接线」）依赖 Tree-sitter 提取关键元素；本模块的 `compress_signatures()` 闭合该缺口 —— 保留顶层条目首行签名、丢弃块体，压缩率可测。
- **neobot 静态分析面**：`nt_governance` 的 R07/R08（文件引用校验 / 幻影路径）此前只用正则，现可经 `Query` 表达「祖先链」形状约束。
- **check-naming / nt_topology**：Python 侧的命名门与拓扑生成器不变；本模块是 Rust 侧可复用的形状判据，不替换 Python 门。

## §5 落点与接线
| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_syntax_tree.rs` | 语法树机制（新，330 行 + 20 测试） | 新增 |
| `crates/neotrix-neobot/src/lib.rs` | 模块注册处 | 加 `pub mod nt_syntax_tree;`（含一段接线说明注释） |

**接线状态**：模块已注册并被测试消费（20 条单测全绿，`cargo test -p neotrix-neobot --lib` = 1514 passed）。R-P79「外部技术必须同会话接到生产可用」的当前落点是**测试可见 + 公共 API 可调**；尚未挂到 `nt_agent` 的工具路径（下一步由 `neobot-context-compress` 类任务接线，不冒充已接线）。

## §6 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 6 条可核条目（5 个仓内 file:line + 1 个外部 URL）。
- `cargo test -p neotrix-neobot --lib`：1514 passed / 1 ignored / 0 failed。
- `nt_lock_audit.py`：可疑 0。
- 未引入任何新 crate 依赖（Cargo.toml 未改动）。
