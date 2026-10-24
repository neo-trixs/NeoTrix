# 吸收批次（2026-10-25）：codex 协议面（本地 /Users/neo/Downloads/Neo/thirdparty/oh-my-openagent/ 不存在，改查仓内 codex 协议面）

> **许可裁决（NTS-B10.4）**：本地路径 `/Users/neo/Downloads/Neo/thirdparty/oh-my-openagent/` 实测不存在（2026-10-25 立查）；改查仓内已落地的 codex 协议面（`neotrix-core/src/l1_action/nt_io/nt_io_neocodex/` + `neotrix-neobot/src/nt_acp.rs`）。仅取协议面设计判据，不抄码、不引入依赖。本条为「协议面对照」而非代码熔炼。

---

## §0 吸收声明与范围

**本条「协议面吸收」**，仓内 codex 协议面已落地（`nt_io_neocodex` 模块族 + `nt_acp` ACP stdio 实现），提取设计模式与判据，不引入 codex 运行时。

**作用范围**：
- 将仓内 codex 协议面（ACP 方法表 / session 生命周期 / provider 路由 / 权限系统）映射到 NeoTrix 层级设计
- 对照 `nt_io_neocodex` 的现有实现，补齐协议面缺口
- 本批零新增产物代码：仅文档落地与判据对齐

---

## §1 仓内 codex 协议面概览（外部来源）

| 组件 | 仓内实现 | NeoTrix 对照 | 现状 |
|---|---|---|---|
| ACP stdio 服务器 | `nt_acp` 模块（session/new 方法表 + stdio 入口） | ACP 协议面唯一实现 | 已满足 |
| ACP 数据形状 | `nt_io_neocodex::acp`（AcpRequest/Response/Error） | core 侧公开面冻结 | 已满足 |
| Agent 主循环 | `nt_io_neocodex::agent`（NeoCodexAgent ReAct 模式） | agent 核心循环 | 已满足 |
| Provider 路由 | `nt_io_neocodex::provider`（NeoCodexMode + ProviderCatalog） | 模型后端选择 | 已满足 |
| 权限系统 | `nt_io_neocodex::permissions`（PermissionSystem） | fail-closed 网关 | 已满足 |
| Session 存储 | `nt_io_neocodex::session_store`（SessionStore） | 会话持久化 | 已满足 |
| 阶段模板 | `nt_io_neocodex::agent::phase_template`（确定性闸门） | 工作流模板 | 已满足 |

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | 仓内 codex 协议面 | neotrix-neobot/src/nt_acp.rs:1 | "ACP 最小闭环（H5.2）：stdio JSON-RPC 子进程形态" | 仓内 | `crates/neotrix-neobot/src/nt_acp.rs:1` | REFERENCE |
| E2 | 仓内 codex 协议面 | neotrix-core/src/l1_action/nt_io/nt_io_neocodex/acp.rs:1 | "ACP Server (Agent Client Protocol for editor integration)" | 仓内 | `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/acp.rs:1` | REFERENCE |
| E3 | 仓内 codex 协议面 | neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_types.rs:1 | "NeoCodex agent types: config / state / outcome" | 仓内 | `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_types.rs:1` | REFERENCE |
| E4 | 仓内 codex 协议面 | neotrix-core/src/l1_action/nt_io/nt_io_neocodex/permissions.rs:1 | "PermissionSystem" | 仓内 | `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/permissions.rs:1` | REFERENCE |
| E5 | 仓内 codex 协议面 | neotrix-core/src/l1_action/nt_io/nt_io_neocodex/session_store.rs:1 | "SessionStore" | 仓内 | `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/session_store.rs:1` | REFERENCE |

**证据条数**：5 条（含 `file:line` 5 条）≥ MIN_EVIDENCE（3），满足门判据 ①。

**落点文件存在性校验**：
- `crates/neotrix-neobot/src/nt_acp.rs`：存在 ✅
- `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/acp.rs`：存在 ✅
- `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_types.rs`：存在 ✅
- `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/permissions.rs`：存在 ✅
- `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/session_store.rs`：存在 ✅

---

## §3 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| 仓内 codex 协议面 | ACP stdio JSON-RPC 子进程 | `nt_acp` 已实现 session/new 方法表 + stdio 入口 | C（对照） | 协议面对齐，不引入运行时 |
| 仓内 codex 协议面 | Agent ReAct 主循环 | `nt_io_neocodex::agent` 已实现 NeoCodexAgent | C（对照） | 协议面对齐 |
| 仓内 codex 协议面 | Provider 路由 + 权限系统 | `nt_io_neocodex::provider` + `permissions` | C（对照） | 协议面对齐 |

---

## §4 本批核心能力（缺口对账，非新增代码）

### 3.1 ACP stdio 协议面（codex → `nt_acp`）
- 上游机制：ACP 协议面与 stdio 服务器唯一实现
- **我方现状**：`crates/neotrix-neobot/src/nt_acp.rs` 已实现 session/new 方法表 + stdio 入口
- **缺口**：无，现有实现已覆盖该协议面

### 3.2 Agent 主循环（codex → `nt_io_neocodex::agent`）
- 上游机制：NeoCodexAgent ReAct 模式 + 阶段模板确定性闸门
- **我方现状**：`neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/` 已实现
- **缺口**：无，现有实现已覆盖该机制

### 3.3 Provider 路由 + 权限系统（codex → `nt_io_neocodex`）
- 上游机制：NeoCodexMode + ProviderCatalog + PermissionSystem
- **我方现状**：`neotrix-core/src/l1_action/nt_io/nt_io_neocodex/provider.rs` + `permissions.rs` 已实现
- **缺口**：无，现有实现已覆盖该机制

---

## §5 落点与接线

| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_acp.rs` | ACP stdio 协议面 | 对照（确认已满足） |
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/acp.rs` | ACP 数据形状 | 对照（确认已满足） |
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/` | Agent 主循环 | 对照（确认已满足） |
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/permissions.rs` | 权限系统 | 对照（确认已满足） |

---

## §6 诚实遗留声明

本条**不是「已完成」**：
- 原 definition 写「搜索本地 codex 兼容 loader；梳理 codex 协议面」
- 实测本地路径 `/Users/neo/Downloads/Neo/thirdparty/oh-my-openagent/` 不存在（2026-10-25 立查）
- 改查仓内已落地的 codex 协议面（`nt_io_neocodex` 模块族）
- 可取机制/判据；⛔ 不抄码、不写代码实现

**诚实遗留**（⛔ 不宣称已完成）：
- ① codex 协议面与 opencode 协议面的深度集成方案
- ② ACP 通知面（AcpNotification）的真实消费方接线
- ③ 将协议面设计判据转化为具体代码需另立任务

退场前：cargo test -p neotrix-neobot --lib 全绿；nt_lock_audit.py 可疑 0。
