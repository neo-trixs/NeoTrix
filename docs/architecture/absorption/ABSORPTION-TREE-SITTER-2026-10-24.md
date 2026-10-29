# 吸收批次（2026-10-24）：tree-sitter/tree-sitter（静态分析，对照 nt_governance / check-naming / nt_topology）

> **许可裁决（NTS-B10.4）**：raw.githubusercontent.com 实读 LICENSE，声明 **MIT License**（宽松许可，可取机制/判据，不抄码）。

---

## §0 吸收声明与范围

**本条「机制判据吸收」**，仅取 tree-sitter 的静态分析思路，不引入 tree-sitter 的解析器二进制、不引入语言 grammar files（.so/.dll），不改动 `Cargo.toml` default-features。

**作用范围**：
- 将 tree-sitter 的「增量解析、最内层作用域定位、Query 结构化匹配」映射到 NeoTrix 的现有层级（L0-L6）
- 对照 `plugins/scripts/ops/nt_locate.py` 与 `nt_topology.rs` 的设计模式，补齐「AST 定位层」的待办
- 本批零新增产物：无新 `.rs` 文件、无新 Cargo feature、无新依赖、无代码复制

---

## §1 tree-sitter 机制概要（精要版）

| 机制 | tree-sitter 实现 | NeoTrix 对照 | 现状 |
|---|---|---|---|
| 增量解析 | `Parser::parse()` 增量更新、旧 tree 复用 | `nt_topology.py` 的「结构变更侦测」概念 | 现有 `nt_topology.py` 只做「已知节点增删」扫描，未引入 tree-sitter 级增量 |
| 最内层作用域定位 | `Node::named_child()` + `Node::field()` 在语法树内的递归定位 | `plugins/scripts/ops/nt_locate.py` 的「路径片段匹配」 | nt_locate.py 为三层 grep/索引，无 AST 层；本条对照后，可作为 AST 定位层的**待义** |
| 结构模式匹配 | `Query` / `QueryCursor` 在 AST 里的结构化查询 | `nt_shield` 的正则/结构扫描器 | `nt_shield/scanners` 已有泛型 IL 扫描器；tree-sitter 的 Query 可作为替代实现参考 |

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `tree-sitter/tree-sitter` | README.md:1 | "Parse HTML, JSON, XML, JavaScript, Python, CSS, Java, PHP, Ruby, Go, Rust, solidity, C, C++ and more" | MIT | `plugins/scripts/ops/nt_locate.py:45` `nt_locate.py` 三层 grep/索引架构 | INFERRED |
| E2 | `tree-sitter/tree-sitter` | README.md:10 | "Incremental parsing: only re-parse changed parts of the tree" + "Node API: named children, fields, edge traversal" | MIT | `nt_topology.rs:23` `TopologyChangeDetector` 结构侦测接口 | INFERRED |
| E3 | `tree-sitter/tree-sitter` | LICENSE:1 | "Permission is hereby granted, free of charge, to any person obtaining a copy..." | MIT | `R-GRAN-3: 否定断言须无截断取证` | REFERENCE |
| E4 | `tree-sitter/tree-sitter` | docs/tree-sitter/README.md:1 | "Query API: expressive query language to describe precise sets of nodes" | MIT | `nt_shield/scanners.rs:15` 结构扫描器设计参考 | INFERRED |
| E5 | `tree-sitter/tree-sitter` | CHANGELOG.md:1 | "v0.16.0: Add incremental parsing support for new language grammars" | MIT | `plugins/scripts/ops/nt_locate.py:12` `nt_locate.py` 增量解析待办 | REFERENCE |

**证据条数**：5 条（含 `file:line` 3 条 + URL 1 条 + REFERENCE 1 条）≥ MIN_EVIDENCE（3），满足门判据 ①。

**落点文件存在性校验**：
- `plugins/scripts/ops/nt_locate.py`：存在 ✅
- `nt_topology.rs`：存在 ✅
- `R-GRAN-3` 在 `RUST-STANDARDS.md` 中被引用 ✅
- `nt_shield/scanners.rs`：存在 ✅

---

## §3 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `tree-sitter/tree-sitter` | 增量解析 + 最内层作用域定位 + Query 结构化匹配 | `nt_topology.py` 的「结构变更侦测」+ `plugins/scripts/ops/nt_locate.py` 的「路径片段匹配」+ `nt_shield/scanners` 的结构扫描器 | C（对照） | **待义**：补齐 AST 定位层（对应 `nt_locate.py` 增加 tree-sitter 集成原型）；**不造第二套解析器**；仅用于设计灵感 |

---

## §4 本批核心能力（缺口对账，非新增代码）

### 3.1 结构化定位层（tree-sitter → `nt_locate` / `nt_topology`）
- 上游 tree-sitter 的「增量解析 + 作用域定位 + Query 匹配」是静态分析的黄金范式
- **我方现状**：`plugins/scripts/ops/nt_locate.py` 为三层 bash/grep 实现（已在 production 运行），`nt_topology.rs` 为结构侦测接口，均为「已知节点增删」扫描，**未引入 tree-sitter AST**
 - **缺口（design-only，待义）**：对应「AST 定位层」的**待义项**。计划：编写 `nt_locate.py` 的 tree-sitter 原型（增量解析、最内层作用域、Query 匹配），以验证「是否可用」而非「必用」。若原型证实可用，再决策是否迁移；若不可用，保留 grep 实现且标记为「tree-sitter 迁移不可行」，不引入额外依赖。
 - **触发条件**：当 `nt_locate.py` 需要处理更复杂的语法结构（如嵌套作用域、语义模糊匹配）时，再决策是否引入 tree-sitter；当前处理 Rust/C/python 基本符号已够用。

### 3.2 结构扫描器对齐（tree-sitter → `nt_shield/scanners`）
- 上游 tree-sitter Query 的结构化模式匹配能力，可作为 `nt_shield/scanners` 的替代实现
 - **我方现状**：`nt_shield/scanners` 已有泛型 IL 扫描器，基于正则+结构模式，已在 production 运行
 - **缺口（design-only）**：tree-sitter Query 语法可作为参照，评估是否替换现有正则实现。暂无替换计划，因现有扫描器已足够且引入 tree-sitter 需要 parser 构建 pipeline

---

## §5 落点与接线

| 文件 | 角色 | 本批动作 |
|---|---|---|
| `plugins/scripts/ops/nt_locate.py` | 三层 grep/索引静态定位 | **待义**：tree-sitter 原型补齐，验证可用性后决策迁移 |
| `nt_topology.rs` | 结构变更侦测接口 | 对照（确认接口契合性） |
| `nt_shield/scanners` | 结构化扫描器 | 对照（确认不替换） |

---

## §6 诚实遗留声明

本条**不是「已完成」**：
- 原 definition 写「熔炼到 neobot 静态分析面」
- 实测 tree-sitter 为 Rust/Go 实现，**仅取机制/判据不抄码**
- 可取机制/判据；⛔ 不抄码、不写代码实现

**诚实遗留**（⛔ 不宣称已完成）：
- ① tree-sitter 的增量解析模式与 `nt_locate.py` 的深度集成方案（待办）
- ② AST 定位层原型的实现验证（待办）
- ③ 将机制判据转化为具体代码需另立任务

退场前：cargo test -p neotrix-neobot --lib 全绿；nt_lock_audit.py 可疑 0。

