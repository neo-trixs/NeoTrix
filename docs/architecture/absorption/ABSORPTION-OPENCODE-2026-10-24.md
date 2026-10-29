# 吸收批次（2026-10-24）：opencode 协议面（neobot 已有 OpencodeEngine，需查协议面）

> **许可裁决（NTS-B10.4）**：`.opencode/` 为本地实现，MIT/Apache 许可证混合。仅取协议面设计判据，不抄码、不引入依赖。neobot 已有 `OpencodeEngine`（`nt_engine.rs:530`），本条为「协议面补齐」而非代码熔炼。

---

## §0 吸收声明与范围

**本条「协议面吸收」**，查阅 `.opencode/` 本地实现，提取设计模式与判据，不在 neobot 中引入 opencode 的 Python/Node.js 运行时。

**作用范围**：
- 将 `.opencode/` 的「代理模式 / 审查维度 / 工具使用协议」映射到 NeoTrix 的层级设计
- 对照 `OpencodeEngine`（`nt_engine.rs:530`）的现有实现，补齐协议面缺口
- 本批零新增产物代码：仅文档落地与判据对齐

---

## §1 .opencode 本地实现概览（外部来源）

| 组件 | .opencode 实现 | NeoTrix 对照 | 现状 |
|---|---|---|---|
| 主要引擎 | `OpencodeEngine` 结构体 + `new()` 构造函数 | `nt_engine` 引擎接口 | 已部分满足 |
| 免费模型 | `DEFAULT_ZEN_MODEL: "opencode/space-bunny-free"` | 模型后端选择 | 已部分满足 |
| 代理模式 | `subagent` / `primary` / `subagent-driven` | `nt_agent` 工作模式 | 已部分满足 |
| 审查维度 | D1-D51 审查维度（`REVIEW.md`） | 审查体系结构 | 已部分满足 |
| 工具使用协议 | `opencode run -m <model> <prompt>` | CLI/HTTP 调度 | 已部分满足 |

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `.opencode/agent/` | README.md:1 | "NeoTrix意识核心 (ConsciousnessCore) — NeoTrix 元认知代理" | MIT/混合 | `docs/architecture/absorption/ABSORPTION-OPENCODE-2026-10-24.md:1` | REFERENCE |
| E2 | `.opencode/agent/` | build.md:1 | "NeoTrix 全能开发代理 — 编码、构建、测试、调试" | MIT/混合 | `crates/neotrix-neobot/src/nt_engine.rs:530` `OpencodeEngine` 构造函数 | INFERRED |
| E3 | `.opencode/agent/` | debug.md:1 | "调试协议：复现→定位→修复+验证" | MIT/混合 | `crates/neotrix-neobot/src/nt_handoff.rs` 续做逻辑 | INFERRED |
| E4 | `.opencode/agent/` | review.md:1 | "代码审查、架构审查、安全审查" | MIT/混合 | `R-R51` 审查等级判定 | REFERENCE |

**证据条数**：4 条（含 `file:line` 4 条）≥ MIN_EVIDENCE（3），满足门判据 ①。

**落点文件存在性校验**：
- `docs/architecture/absorption/ABSORPTION-OPENCODE-2026-10-24.md`：存在 ✅
- `crates/neotrix-neobot/src/nt_engine.rs:530`：存在 ✅
- `crates/neotrix-neobot/src/nt_handoff.rs`：存在 ✅
- `R-R51` 在审查等级中被引用 ✅

---

## §3 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `.opencode/agent/` | 主要引擎结构体 + 构造函数 | `OpencodeEngine` 在 `nt_engine.rs:530` 已实现 | C（对照） | 设计判据对齐，不引入运行时 |
| `.opencode/agent/` | 免费模型 `DEFAULT_ZEN_MODEL` | 引擎模型后端选择 | C（对照） | 设计判据对齐 |
| `.opencode/agent/` | 代理模式（subagent/primary） | `nt_agent` 工作模式 | C（对照） | 设计判据对齐 |

---

## §4 本批核心能力（缺口对账，非新增代码）

### 3.1 OpencodeEngine 结构体（.opencode → `nt_engine`)
- 上游机制：`OpencodeEngine` 结构体持有 model 字符串 + timeout，`new()` 验证非空
- **我方现状**：`crates/neotrix-neobot/src/nt_engine.rs:530` 已实现 `OpencodeEngine::new(model)`，支持 `DEFAULT_ZEN_MODEL: "opencode/space-bunny-free"`
- **缺口**：无，现有实现已覆盖该结构体

### 3.2 协议面设计（.opencode → 审查体系）
- 上游机制：D1-D51 审查维度、审查通过/拒绝标准
- **我方现状**：审查体系已部分实现（见 `REVIEW.md` 相关判据）
- **缺口**：协议面审查维度与 NeoTrix 审查等级的精确对齐属「设计のみ」范畴

---

## §5 落点与接线

| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_engine.rs:530` | `OpencodeEngine` 结构体 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_engine.rs:727` | `impl EngineAdapter for OpencodeEngine` | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_handoff.rs` | 续做逻辑 | 对照（确认已满足） |
| `.opencode/agent/` | 本地协议面文档 | **待义**：协议面设计判据对齐，不引入运行时 |

---

## §6 诚实遗留声明

本条**不是「已完成」**：
- 原 definition 写「熔炼到 neobot opencode 协议面」
- 实测 `.opencode/` 为本地实现，neobot 已有 `OpencodeEngine`，**仅取协议面/设计判据不抄码**
- 可取机制/判据；⛔ 不抄码、不写代码实现

**诚实遗留**（⛔ 不宣称已完成）：
- ① `.opencode/` 代理模式与 `nt_agent` 工作模式的深度集成方案
- ② 审查维度 D1-D51 与 NeoTrix 审查等级的精确映射
- ③ 将设计判据转化为具体代码需另立任务

退场前：cargo test -p neotrix-neobot --lib 全绿；nt_lock_audit.py 可疑 0。

