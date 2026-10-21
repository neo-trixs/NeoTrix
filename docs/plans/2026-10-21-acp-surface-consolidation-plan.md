# ACP 面收敛施工单（对外只说标准 ACP）· 2026-10-21

> 目标：把「两套 ACP 协议面」收敛为**一套对外协议**（neobot 的标准 ACP），
> 并修掉审计指出的**工具清单不一致**（`plan` 可列出不可执行 · `mcp_*` 可执行不在表内）。
> 依据：裁决 `docs/architecture/neocode/NEOCODE-ADJUDICATION-2026-10-21.md` **F5**（ACP 面要么接生产消费者、
> 要么降级）＋ 架构判断书 `UNIFIED-INTERACTION-ARCHITECTURE-2026-10-21.md` 第 1 步① ＋
> 用户 2026-10-21「按推荐执行」（方向已定：对外只说标准 ACP）。

---

## 0. 现状事实（**代码面实测**，实施前请复核）

| 面 | 位置 | 方法集 | 状态 |
|---|---|---|---|
| **标准 ACP** | `crates/neotrix-neobot/src/nt_acp.rs`（**883 行**） | `initialize` / `auth/login` / `session/new·load·prompt·cancel·set_model·set_mode` / `terminal/*` / `elicitation/*`（后两者**显式拒**） | 已对齐 `docs/architecture/misc/misc/ACP-MAPPING-2026-10-13.md`；但**无真客户端**（未接线面） |
| **mini ACP** | `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/acp.rs`（**177 行**） | `ping` / `agent/process` / `agent/status` / `agent/mode` / `tools/list` / `shutdown` | **F9 零消费**（`acp.rs:27`/`:128` 自标「零读点」）；`run_stdio` 亦零调用 |

⇒ ⛘ **两个方法集零重叠** ⇒ core 的 mini 面**不是**标准 ACP 的子集，而是**另一套协议**（`agent/xxx` 命名空间）。

⇒ ⛘ 而映射文档自己就定了规则：
> 「未知方法/未知字段 ⇒ JSON-RPC 标准错误（`session/load` 等 v1 名一律按未知处理，**不做别名兼容——别名是第二套协议**）」（`ACP-MAPPING-2026-10-13.md:38`）

⇒ ⇒ **仓内自己的规则**已经判定了：不能有两个对外协议面 ⇒ ⇒ core 的 mini 面**只能降级为内部测试面**（不能当对外协议继续长）。

⇒ ⛘ 工具清单不一致（审计 + 能力重复门共同指出）：
- mini ACP 的 `tools/list` **静态**列 6 项：`read`/`search`/`shell`/`edit`/`write`/`plan`；
- 生产 `execute_tool`（`nt_agent_exec.rs:1013` 附近）是 **7 臂**：`read`/`search`/`write`/`edit`/`shell`/`mcp_call`/`mcp_list`；
- ⇒ `plan` **可列出但生产不可执行**（`rg -n '"plan"' nt_agent_exec.rs` ⇒ **0 命中**）；
- ⇒ `mcp_call`/`mcp_list` **可执行但不在表内**，且它们是 **stub**（返回「MCP registry not available」，`:1192-1197`）。

---

## 1. 改动清单（三处，**都很小**）

### 1.1 生产臂表暴露只读视图（`nt_io_neocodex/agent/nt_agent_exec.rs`）

- 现状：工具臂表已在 `builtin_tool_table()`（2026-10-20 的 D7 收敛把它抽成了单一真源）⇒ **已经是唯一的工具真源**。
- 改动：暴露一个**只读**视图给同 crate 的 ACP 层，例如
  ```rust
  /// 工具清单的只读视图（供 ACP `tools/list` 派生 ⇒ 不再各写一份）。
  pub(crate) fn builtin_tool_table_view() -> Vec<(&'static str, &'static str)> { /* (name, description) */ }
  ```
  ⇒ ⛔ **只读**（不新建第二份表）⇒ 未来加工具 ⇒ 两个面自动同步。

### 1.2 mini ACP 的 `tools/list` 改为**派生**（`nt_io_neocodex/acp.rs`）

- 把静态 `json!({ "tools": [ ...6 条... ] })` 换成**遍历** `builtin_tool_table_view()` 生成。
- ⛔ **保持**方法集不变（`ping`/`agent/process`/…）⇒ 因为它是**内部测试面**，不是对外协议（见 §1.3）。
- 效果：`plan` 不再出现（生产无此臂）· `mcp_call`/`mcp_list` 出现但**如实标注为 stub**
  ⇒ ⚠️ 或直接把 stub 臂**排除**出清单（更保守：列出不可用的工具＝骗客户端）⇒ **推荐排除 stub 臂**。

### 1.3 mini ACP 的文件头标注「内部面」（`nt_io_neocodex/acp.rs`）

- 文件头加一段：**本模块是内部测试用的 mini JSON-RPC 面，不是对外协议**；
  **对外协议＝neobot 标准 ACP**（`crates/neotrix-neobot/src/nt_acp.rs`，映射见 `ACP-MAPPING-2026-10-13.md`）；
  本面**不**承诺协议兼容，**不得**被外部客户端依赖。
- ⛔ **不删**该模块（F9 规则：删除＝销毁规格）⇒ 只改定位与内容。
- ⛔ `run_stdio` 的「零读点」标注**保留**（它是规格声明，不是缺陷声明）。

### 1.4（可选，但对齐 F5 的另一半）给标准 ACP 找一个**真客户端**

- 标准 ACP 目前也**没有真客户端** ⇒ 只做 1.1–1.3 的话，两面都还是「没有消费者」⇒ ⇒ F5 的「接生产消费者」这半还没做。
- **推荐路径（成本最低）**：让 **core 的 mini 面成为标准 ACP 的一个内部消费者** ⇒
  即：mini 面的 `agent/process` 等内部调用**转接**到 neobot 标准 ACP 的会话语义（`session/new`+`session/prompt`）
  ⇒ ⇒ 一次改动同时做到：① mini 面不再是「第二套协议」而是**标准 ACP 的薄适配**（正是 D3 的原意）
  ② 标准 ACP 有了**仓内消费者**（不再是零消费面）③ 能力重复门的 `acp-server` 条目由红转绿。
- ⛔ 代价：需要看清 neobot ACP 的会话 API（`session/new`/`session/prompt` 的类型与异步形态）⇒ **实施前先读**
  `crates/neotrix-neobot/src/nt_acp.rs` 的公开面 ⇒ 并**先写「薄适配」的接口草案**再落码。

---

## 2. 判据（三条，各带变异证据）

| # | 判据 | 变异证据 |
|---|---|---|
| 1 | **能力重复门** `check-capability-duplication.sh` 的 `acp-server` 条目**由红转绿** | 若保留两处「实现」⇒ 仍红 ⇒ 门可证 |
| 2 | `tools/list` 与**生产臂表逐项一致**（单测：遍历生产臂表 ⇒ 断言 ACP 清单条目数与名称集合相等 ＋ `plan` **不在**其中 ＋ stub 臂按决策**不在**其中） | 把 ACP 改回静态 6 项 ⇒ 该单测见红 |
| 3 | `cargo test -p neotrix --lib nt_io_neocodex` 绿 ＋ `cargo clippy --no-deps -p neotrix --lib`（`-D warnings`）rc=0 | — |

⇒ ⇒ 另：映射文档 `ACP-MAPPING-2026-10-13.md` 建议补一行「**core mini 面＝内部测试面，非对外协议**」，
避免下一窗又把它当对外协议面。

---

## 3. 实施顺序与风险

1. **先做 1.1 + 1.2 + 1.3**（三处小改，风险最低）⇒ 判据 2/3 绿 ⇒ 门条目可能仍红（若 1.4 未做）。
2. **再做 1.4**（薄适配）⇒ 需先读 neobot ACP 公开面 ＋ 写接口草案 ⇒ 判据 1 绿。
3. 风险：① neobot ACP 的会话 API 与 core 的 agent 生命周期**不同构**（core 有 `NeoCodexAgent` 的
   context/wire，neobot ACP 是自己的 session）⇒ 薄适配可能**只能覆盖一部分方法** ⇒
   ⇒ ⛔ **不要**为了「全绿」而造适配层 ⇒ 覆盖不到的方法**显式回标准错误**（与映射文档「未知方法按未知处理」同律）。
4. 风险：② `tools/list` 若纳入 stub 臂 ⇒ 客户端会以为能调 ⇒ 推荐排除 ⇒ 但排除逻辑本身要单测钉住。

---

## 4. 与其它在办项的关系

- **能力重复检测门**（已交付）⇒ 本单做完，它的两条证据（`acp-server` 红 → 绿）就齐了。
- **neocode deny 源合一（B3-1/2/3）** 与本单**同属「交互内核收敛」** ⇒ 建议**同一窗做**相邻但不重叠**的两批
  （B3 动权限判定；本单动协议面 ＋ 工具清单）⇒ 文件不重叠 ⇒ 可并行。
- **真机格（建议 6）** 与本单无关（那是终端行为面）。
