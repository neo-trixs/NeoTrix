# neocode 权限面覆盖审计（E5b 前置）· 2026-10-21

> 目的：把 `NEOCODE-MATURITY-REFRESH-2026-10-20.md` §3.1 C 组的 **E5b「permission bin 强制门（全域）」**
> 从一句模糊的待办，收敛成**一份逐站点的覆盖清单** ⇒ 下一窗可直接动手，且**不会重复扫**。
> ⛔ 判据纪律：每条结论带 `file:line`；否定断言用**无截断枚举 ＋ 计数 ＋ 复跑命令**（禁 `| head` 截断后下结论）。

---

## 0. 一页结论

| 站点 | 运行时权限系统（`PermissionSystem`） | 规则层门（config 规则 ＋ preset 地基） | 判定 |
|---|---|---|---|
| agent exec 工具调用（路径 A） | **已过门** `policy_gate` | — | 覆盖 |
| agent exec 工具调用（路径 B） | **已过门** `policy_gate` | — | 覆盖 |
| 流式路径（CLI） | **已过门** `interactive_check`（阻塞 stdin，CLI-only） | — | 覆盖（桌面侧不适用） |
| MCP 工具代理（`mcp_call` / `mcp_list`） | 不适用 | — | **N/A：MCP registry 已移除，dispatch 是 stub** |
| ACP `tools/list` | 无 | — | **N/A：F9 零消费登记（编辑器接入未挂载）** |
| **子会话 spawn**（`dispatch_subagents`） | **无** | **无** | **缺口（本审计唯一的真实未覆盖面）** |

⇒ **E5b 的剩余面 = 1 个站点**（子会话 spawn），其余要么已覆盖、要么是零消费/stub 面（⛔ 不给未接线规格加假接线）。

---

## 1. 运行时权限系统（`PermissionSystem`）

`neotrix-core/src/l1_action/nt_io/nt_io_neocodex/permissions.rs`
- `PermissionLevel{Allow, Deny, Ask}`（`:5`）
- `PermissionSystem::new()` 默认表（`:21`）：`read`/`search`/`write`/`edit` ⇒ `Allow`，`shell` ⇒ `Ask`，其余 ⇒ `Ask`。
- `policy_gate(tool, permission_mode)`（`:40`）：**非阻塞**、按当前 permission mode 裁决
  （`Deny` 绝对拒；`Ask` 在 `manual`/`accept_edits`/`plan` 模式下拒）。
- `interactive_check(tool, description)`（`:73`）：**阻塞 stdin** ⇒ 仅 CLI 路径可用。
- `check(tool)`（`:60`）：按前缀匹配返回档位；`set(tool, level)`（`:68`）可改。

### 1.1 覆盖枚举（无截断）

复跑命令（生产调用点全集）：

```
rg -n 'policy_gate|interactive_check' -g '*.rs' neotrix-core/src crates
```

⇒ 命中 **3 处调用** ＋ 1 处定义 ＋ 若干注释：

| 调用点 | 站点 | 覆盖 |
|---|---|---|
| `agent/nt_agent_exec.rs:471` | agent exec 工具调用（路径 A） | 是 |
| `agent/nt_agent_exec.rs:666` | agent exec 工具调用（路径 B） | 是 |
| `stream.rs:89` | 流式工具调用（CLI，阻塞问询） | 是 |

---

## 2. 规则层门（config 规则 ＋ preset 地基）—— 与运行时系统是**两层**，不是同一层

`crates/nt-neocode-rules/src/nt_neocode_permission.rs`
- `can_act(risk, preset)`：**preset 地基**（Plan 档下只许读；Allow 规则**永不抬高**地基）。
- `evaluate_file(cfg, &call)`：按 `[rules]` 判 `Decision{Allow, Deny, Ask}`。
- 四个纯门：`gate_write`（`:212`）· `gate_exec`（`:504`）· `gate_exec_auto`（`:525`，D9：ask 转自动但**必须打 note**）· `gate_run`（`:558`，tool 名 `Run`，与 `Exec` 各管各的）。
- ⛔ `gate_exec` 与 `gate_run` 的合成序**一致**（先地基后规则）⇒ **无缺口**（已逐行核对 `:504-518` 与 `:558-572`）。

---

## 3. 唯一的真实缺口：子会话 spawn 不查任何权限

- 入口：`neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_subagents.rs:11`
  `NeoCodexAgent::dispatch_subagents(&mut self, tasks: Vec<(SubagentKind, String)>)`
- 落地：`subagent.rs:62` `SubagentDispatch::run_parallel_with_context(tasks, hint, &cwd)`（`:224`/`:233`）⇒ `run_with_provider`（`:171`）⇒ 组装请求（`build_request`，`:66`）⇒ 派发。
- 该链上**没有**任何 `policy_gate` / `interactive_check` / `can_act` 调用
  ⇒ 复跑命令：`rg -n 'policy_gate|interactive_check|can_act' neotrix-core/src/l1_action/nt_io/nt_io_neocodex/subagent.rs neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_subagents.rs`
  ⇒ **0 命中**（负断言：全文件枚举，未截断）。
- ⇒ **风险形状**：`SubagentKind::Coder` 会写代码 ⇒ 在 **Plan 档**下派发 Coder 子会话 ⇒ 绕过 preset 地基
  ⇒ 与 `gate_write`/`gate_exec` 的「Plan 只许读」语义**不一致**。

### 3.1 修它需要先定的两件事（⛔ 不要猜改）

1. **映射**：`SubagentKind{Coder, Explorer, Planner}`（`subagent.rs:13`）↔ 权限面。
   现有 `Risk` 枚举能否直接用（Coder ⇒ `Risk::Execute`？Explorer/Planner ⇒ `Risk::Read`？）⇒ 需读 `Risk` 定义后定。
2. **取哪一层的档位**：运行时 `PermissionSystem`（按 **tool** 名）与规则层 preset（按 **风险**）**不是同一层**；
   子会话是「派发一个 agent」⇒ 更贴近**规则层 preset**（`can_act`），但规则层门目前**只接 tool 调用**
   ⇒ 需要**新增一个 agent 级门**（而不是复用 tool 级门）⇒ 属**设计新增**，须先裁决再落码。

⇒ **本审计不落码**（避免在无裁决的情况下造规格）⇒ 交棒形态见 §5。

---

## 4. 两处「看起来像缺口、其实不是」的（N/A 面，⛔ 勿动）

| 面 | 事实 | 判定 |
|---|---|---|
| MCP 工具代理 | `agent/nt_agent_exec.rs` 的 `"mcp_call"` / `"mcp_list"` 分支返回 `"MCP registry not available"`（注释写明 **MCP registry removed — stub**）⇒ **没有可绕过的实际调用面** | N/A |
| ACP `tools/list` | `acp.rs` 的 `tools/list` 返回**静态**工具清单（确实不过 deny 过滤）⇒ 但该模块**全仓零消费**（F9 零消费登记，编辑器接入未挂载）⇒ 过滤它=给未接线规格加功能 | N/A（⛔ 按「不假接」纪律不接线） |

---

## 5. 交棒（下一窗可直接接）

| # | 事项 | 前置 | 判据 |
|---|---|---|---|
| E5b-1 | 裁决「子会话派发是否受 preset 约束」＋ **agent 级门**设计（`SubagentKind` ↔ `Risk` 映射） | 先读 `Risk` 枚举 ＋ `can_act` 语义 ⇒ 出裁决 | 裁决落 `ADJUDICATION-2026-10-20.md` |
| E5b-2 | 按裁决落码（`subagent.rs` 派发前 consult ＋ 结果回填 `SubagentResult` 的拒绝原因） | E5b-1 | 单测：Plan 档派 Coder ⇒ 被拒 ＋ 拒绝原因可见；Standard 档 ⇒ 放行 |
| E5b-3 | （可选）把「站点覆盖清单」做成**门**（`nt_permission_coverage.py`）：扫 `nt_io_neocodex/` 下每个工具调用点是否伴随一次权限 consult ⇒ 缺 ⇒ 报 | E5b-2 | `--selftest` 两态自证 ＋ 真仓变异探针 |

---

## 6. 复跑命令汇总（下一窗核对用）

```
rg -n 'policy_gate|interactive_check' -g '*.rs' neotrix-core/src crates      # 运行时门调用点全集
rg -n 'can_act|evaluate_file' -g '*.rs' crates/nt-neocode-rules/src          # 规则层门
rg -c 'policy_gate|interactive_check|can_act' \
   neotrix-core/src/l1_action/nt_io/nt_io_neocodex/subagent.rs \
   neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_subagents.rs   # 期望 0
```

⚠️ **未做**：本审计**未**跑 cargo（只读代码面）⇒ 结论的**可编译性**未验；
本窗的同族改动（slash 命令表单一事实源）在另一条验证链里。
