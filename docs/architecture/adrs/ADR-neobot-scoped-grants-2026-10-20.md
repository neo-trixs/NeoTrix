# ADR：NeoBot 的「窄作用域授权」—— 按会话 × 工具名+命令首词前缀 · 可撤销 · 可见 · 默认关

- 状态：**已裁决**（2026-10-20；本窗落地**存储层 + DDL**，consume 点接线由主窗完成）
- 日期：2026-10-20
- 裁决人：owner 指令「P1-4：写 ADR 显式裁决 + 实现可撤销的按前缀授权存储层」
- 前置事实（本轮实测，不转述）：
  - `crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs` ⇒ `ApprovalDecision`
    文档注释里的**既往裁决**（本 ADR §2 逐句处置）
  - `crates/neotrix-neobot/src/nt_agent.rs` ⇒ `gate()` 的 **S1 审批闭环**段
    （`Ask` ⇒ 落 `approval-finding` ⇒ 人批 `allow_once` ⇒ 下一轮真放行）
  - `crates/neotrix-neobot/src/nt_agent.rs` ⇒ `approval_call_id()`（批准键的构造）
    与 `consumed_approvals()`（进程内消费标记）
  - `desktop-ui/parts/08-script-loaders.html` / `desktop-ui/parts/11-script-genui.html`
    ⇒ 桌面「审批」面板（`approvals_pending` 读口 + `approve_finding` / `deny_finding` 两个动作）
- 正典指针：`AGENTS.md`（ponytail Ladder ②「仓内已有吗」——存储层复用既有
  `nt_store` 范式，未引新依赖）· `RUST-STANDARDS.md §17.11`（取证粒度 R-GRAN：
  本 ADR 的每条事实都指到**章节/函数名**，不引行号）

## 1. 上下文（问题）

1. **S1 审批闭环已落地**（2026-10-20）：`nt_agent::gate()` 里 `Ask` ⇒ 落
   `approval-finding`（finding id = `approval_call_id()` = `sha256(convo + 工具名 + 参数)`
   前 16 位）⇒ 人批 `allow_once` ⇒ **下一轮同一调用真放行**。
   放行是**一次性**的：`consumed_approvals()` 是**进程内**消费标记 ⇒ 批一次只放行一次，
   **刻意不做成永久放行**（这是 S1 的安全属性，不是疏漏）。
2. **⇒ 批准键把「参数」编进了身份**：参数一变就是**新的一条 finding**。
   所以「这一类调用以后别问我」这个诉求，在 S1 里**无处表达** —— 不是没做，
   是**键的形状**装不下。
3. **桌面有「批」的通道，但没有「记住批过」的状态**：审批面板能读待批项、能点批准/
   拒绝（`approve_finding` / `deny_finding`，verdict 闭合 `allow_once` | `deny`），
   但点完只留下 ledger 里的一条**决议**，**没有留下「这一类以后不问」的状态**。
4. **用户诉求（per-app 授权）**：「同一个应用/命令前缀的调用，批过一次之后不再每次都问」。

⇒ **问题**：**没有 per-app 记忆 ⇒ 每次都要人批**；而**单次批准又太啰嗦**
（同一类调用每轮都要点一次）。两个都不是 bug，是**状态缺失**。

## 2. 对既往裁决的处理（结论：**限定** —— 不推翻，也不装没看见）

仓内**已有**一条既往裁决（`nt_store_ledger.rs` 的 `ApprovalDecision` 文档注释）：

> ⛔ 无 `always_allow`（对方卡片的三阶之三）：本仓无会话白名单语义，
> 造一个白名单概念去配 UI 等于为按钮发明后端，不干。

**本 ADR 的结论：限定（qualify）。** 既往裁决的**主旨保留**，被限定的只是它的
**外延边界**——它当时拒的是「**泛**白名单」，不是「任何**窄作用域**的授权记录」。

| 既往裁决的哪一句 | 本 ADR 的处置 | 理由 |
|---|---|---|
| 「无 `always_allow`」⇒ 审批**决议**的 verdict 闭合两值（`allow_once` \| `deny`；`record_approval_decision` 拒其它值） | **保留**：本 ADR **不加**第三个 verdict。授权**不是决议**，是**另一张表里的另一条记录** | 决议 = 「人批了这一**条**」；授权 = 「人批了这一**类**」。两者语义与生命周期都不同，混进同一列即把状态机开成筛子 |
| 「本仓无会话白名单语义」 | **保留其主旨**：本仓仍然**没有**「可信应用白名单」。新增的是**窄作用域授权**：每行都写死 `(会话, 工具名+命令首词前缀)`，可撤销、可见、默认关 | 「白名单」是**作用域不明**的长期信任集合；本表每行都有作用域与撤销口 ⇒ 不构成白名单 |
| 「造一个白名单概念去配 UI 等于**为按钮发明后端**」 | **保留其方法论（反序执行）**：本轮**先**落地存储层与唯一 consume 点，**后**才谈按钮 | 按钮先到 = 正是既往裁决要防的病。本 ADR 的落地顺序：表 + API（已落地）⇒ consume 点（主窗）⇒ UI（以后） |
| 白名单暗含的**跨会话 / 按用户 / 按主机**泛化 | **明确不做**（见 §4） | 那些维度会把「这一类」放大成「这类东西」；会话是本仓最小且真实存在的信任边界 |

⇒ 一句话：**保留「不造泛白名单」**，本 ADR 采纳的是**窄作用域授权** ——
默认按**会话（convo）+ 工具名+命令首词前缀**、**可撤销**、**可见**、**默认关**。

## 3. 方案

### 3.1 表结构（DDL 原文）

落在 `crates/neotrix-neobot/src/nt_store/mod.rs` 的**既有 `CREATE TABLE IF NOT EXISTS` 段**
（与 `convo_budgets` 同组，幂等 ⇒ 存量库开库即建）：

```sql
CREATE TABLE IF NOT EXISTS convo_grants(
  id TEXT PRIMARY KEY, convo_id TEXT NOT NULL, tool_prefix TEXT NOT NULL,
  created_at TEXT NOT NULL, revoked INTEGER NOT NULL DEFAULT 0);
CREATE UNIQUE INDEX IF NOT EXISTS convo_grants_active
  ON convo_grants(convo_id, tool_prefix) WHERE revoked=0;
CREATE INDEX IF NOT EXISTS convo_grants_convo
  ON convo_grants(convo_id, created_at);
```

| 列 | 口径 | 为什么不加更多列 |
|---|---|---|
| `id` | 不透明句柄（uuid v4）；撤销用 | 语义键是 `(convo_id, tool_prefix)`，但**它不能当 PK**：撤销后要能再授权 ⇒ 同键可能有多行（见 `revoked`） |
| `convo_id` | 会话 id；**必须有对应会话**（写口校验，不留孤儿行） | 授权的生命周期 = 会话的生命周期 |
| `tool_prefix` | 工具名**前缀**（写入时 `trim`；≤ `GRANT_PREFIX_MAX` = 200 字节） | 只覆盖**名字**，不覆盖参数 |
| `created_at` | RFC3339（`chrono::Utc::now().to_rfc3339()`） | 与 `convo_tool_facts` 同口径 |
| `revoked` | 0/1；**撤销不删行** | 删行即销毁「当初批过」的事实 ⇒ 与 ledger append-only 同向 |

- **部分唯一索引 `convo_grants_active`**：只约束 `revoked=0` 的行 ⇒
  「同会话 + 同前缀**最多一条生效授权**」由**库**保证，而不是由应用层的
  「先查后插」保证（并发下先查后插会插出两条 ⇒ 幂等语义靠索引挡）。
  撤销后旧行出索引 ⇒ 可以再授权 ⇒ **两行并存，各留一条事实**。
- ⛔ **刻意不加 `revoked_at`**：撤销的**时间**属**事件** ⇒ 归 `audit` / `ledger`
  （append-only）。本表只回答「**此刻是否生效**」；两处各记一半就会出现两个真相。

### 3.2 作用域维度（就两个，都是硬的）

| 维度 | 取值 | 为什么这么窄 |
|---|---|---|
| **会话** | `convo_id` | 上一轮批过的**参数**在新会话未必等价 ⇒ 跨会话即跨上下文 |
| **工具名 + 命令首词** | `tool_prefix`（前缀，见 §3.3 的键形态） | 覆盖**哪一类调用**，不覆盖**这一次调用的具体参数** |

⇒ 授权**不跨会话**、**不按用户**、**不按主机**、**不按工作区**（§4 逐条否掉）。

### 3.3 匹配口径（前缀匹配，方向不可反）

**已存前缀 P 命中查询名 Q ⟺ Q 以 P 开头**（含 `Q == P`）。

- **键形态（实现口径）**：查询名 = `工具名[ 命令首词]`（例：`bash git`；无命令的工具就是工具名本身）
  ⇒ 存「bash git」只命中 `bash git …` 这一类，⛔ **不**命中 `bash rm …`。
  （比裸工具名更窄：授权 `bash` 会放行该会话内**所有** bash 调用。）
- 存 `bash` ⇒ 命中 `bash`、`bash_exec`；**不**命中 `web_search`（方向不可反）。
- **空前缀永假**：查询名（trim 后）为空 ⇒ 恒 `false`；写口也拒空前缀
  （空前缀若能命中，就等于「这一会话全部放行」）。
- 库里若出现空前缀行（防御性，正常写口不可能产生）⇒ 跳过它，不让它命中一切。
- ⛔ **前缀过宽的已知局限**：授权 `bash` ⇒ 该会话内**所有** bash 调用（含参数
  后果性强的那些）都命中。**缓解 = 键形态**（§3.3：默认键是「工具名 + 命令首词」，
  比裸工具名更窄；UI 侧只允许授予该形态）＋ 撤销面（§3.4）。
  **本 ADR 不做参数级匹配**（§4 改判条件）。

### 3.4 撤销面（可见性是硬属性）

| 操作 | 语义 |
|---|---|
| `revoke_grant(id)` | 置 `revoked=1`，**不删行**；返回 `true` = 本次把「生效」改成了「已撤销」；`false` = 不存在**或**本就已撤销（重复撤销幂等、不报错） |
| `list_grants(convo_id)` | 返回该会话**全部**授权行（含已撤销），每行带 `revoked` 状态 ⇒ 「批过什么、撤销没撤销」**看得见** |
| 撤销后 | `is_granted` **不再命中**；旧行仍在列表里（可审计） |

⇒ 授权**默认关**（不授予就永远不命中）；**可撤销**（一次调用即收回）；
**可见**（列出来就是事实，不靠 UI 的善意）。

### 3.5 与 S1 单次批准的**共存关系**（并存，不互相覆盖）

| | **S1 单次批准** | **本 ADR 的窄作用域授权** |
|---|---|---|
| 载体 | ledger 行（`purpose='approval-decision'`，`status`=verdict） | `convo_grants` 行 |
| 键 | `finding_id` = `sha256(convo + 工具名 + 参数)` 前 16 位 | `(convo_id, tool_prefix)` |
| 放行范围 | **一条**调用（参数逐字相同） | **一类**调用（名字前缀命中） |
| 次数 | **一次**（进程内消费标记，重启即清） | **多次**（直到撤销） |
| 产生方 | 人批 `approve_finding`（verdict 仍闭合两值） | 人**显式授予**（⛔ **不是**批出来的 ⇒ 不改 verdict、不进决议列） |
| 撤销 | 无（一次性） | `revoke_grant(id)` |

**共存规则**：

1. `Ask` ⇒ **先查授权**：命中 ⇒ 直接放行（**不再落 finding、不再问人**）。
2. 未命中 ⇒ 走 **S1 原路径**（落 `approval-finding` ⇒ 人批 `allow_once` ⇒ 下轮放行一次）。
3. ⛔ 授权**不放宽 S1 的任何东西**：`deny` 仍转 `Deny`；`allow_once` 仍**只放行一次**；
   授权**不覆盖** `Deny`（授权只把 `Ask` 变成 `Allow`）。
4. ⛔ 授权**不进入 Plan 档**（Plan 有自己的 plan_id 消费口径：整 plan 一次批）；
   两套都处理会搅乱「批 plan」的语义。
5. ⛔ 授权**不改策略门**本身：参数判定、后果性插件提级（`is_consequential_plugin`）
   仍在 `evaluate_policy` 内照常发生 ⇒ 授权只影响「要不要问人」，不影响「这条调用
   本身合不合规」。

### 3.6 consume 点建议（**本窗不改 `nt_agent.rs`**，接线由主窗做）

**推荐位置**：`nt_agent::gate()` 的 **S1 审批闭环段**内，`Ask` 分支的**最前面**
（在 `approval_decision_for()` 查批准**之前**）—— 因为该段只在
`matches!(decision, PolicyDecision::Ask { .. })` 时进入 ⇒ 授权**天然**只把
`Ask` 变 `Allow`，碰不到 `Deny`，也碰不到已经是 `Allow` 的路径。

**口径**（建议写法，fail-closed 且不引 `unwrap`）：

```rust
// 授权命中 ⇒ 这一类以后不问（不落 finding、不消费一次性批准）
let granted = matches!(
    store.is_granted(convo_id, call.name.as_str()),
    Ok(true)
);
```

- `Err` ⇒ **未授权**（fail-closed）⇒ ⛔ 不得把「查库失败」说成「已授权」。
- 前缀取 `call.name.as_str()`（`ToolName::as_str` 是仓内**既有的**口径：已知工具
  取稳定小写名，`Plugin(name)` 取插件名，`Unknown` 坍缩成 `unknown_tool`）。
  ⚠️ `Unknown` 坍缩值得留意：授权 `unknown_tool` 会覆盖**所有**未知工具 ⇒
  UI 侧应禁止把它作为可授予前缀（见 §6）。

## 4. 不做什么（明确否掉的）

| 不做 | 理由 | 改判条件 |
|---|---|---|
| **跨会话的全局永真授权** | 会话是本仓最小且真实存在的信任边界；跨会话 = 既往裁决说的「白名单」 | 出现「同一工作区的连续多轮被反复打断」的实况数据 |
| **按用户 / 按主机 / 按工作区泛化** | 主机维度在本地优先架构里几乎必然退化成「这台机器 = 全部信任」 | — |
| **改 `allow_once` 的语义** | S1 的「批一次只放行一次」是**安全属性**，不是啰嗦的根源 | — |
| **给 verdict 加第三个值（`always_allow`）** | 既往裁决；决议列开成筛子 | — |
| **参数级授权**（按 argv / 参数模板） | 本轮只解决「一类调用反复问」；参数级要另立匹配口径与失败案例，先不造 | 出现「授权 `bash` 后危险参数仍被放行」的实况 ⇒ 届时另立 ADR |
| **授权自动过期（TTL）** | 本轮无过期语义；过期只是「撤销」的时间形态 | 出现「授权长期挂着没人管」的实况 |
| **先做 UI 按钮** | 既往裁决的方法论：先有后端与 consume 点，再有按钮（反序即「为按钮发明后端」） | 存储层 + consume 点接线并验证后 |
| **把授权当「可信应用」展示** | 授权是**会话内**的一类前缀许可，不是对应用的整体信任 | — |

## 5. 回滚

1. **删表**：`DROP TABLE convo_grants;`（两个索引随表走）⇒ **无迁移负担**
   （本表是纯新增，不携带任何既有数据的迁移 ⇒ 删表即完全回到 S1）。
2. **停用 consume 点**：去掉 `nt_agent::gate()` 里的 `is_granted` 查询
   ⇒ 行为**退回 S1 现状**：每次 `Ask` 都落 finding，人批一次放行一次。
3. **回滚判据**（两条都要，不能只看一）：`cargo test -p neotrix-neobot --lib` 全绿
   ＋ `is_granted` 的**生产调用点计数归零**（`rg -n` 无截断枚举）。
4. ⛔ 回滚**不需要**动 `nt_store_ledger.rs` 的 verdict 闭集 ⇒ 既往裁决不受影响。

## 6. 风险

| 风险 | 后果 | 缓解（已落地 / 建议） |
|---|---|---|
| **授权后模型可重复执行该前缀**（次数不限） | 一次误批放大成 N 次 | 已落地：作用域窄（**会话内**）+ 可撤销 + 可见 + 审计（撤销行留痕）。建议接线时在放行处留审计事件（`audit` / `ledger`） |
| **前缀过宽**（如授权 `bash`）⇒ 参数后果性强的调用也命中 | 后果性命令被反复执行 | **键形态收紧**（默认键 = 工具名 + 命令首词，见 §3.3）＋ UI **原样显示**前缀；§4 已把「参数级匹配」列为改判条件 |
| **`Unknown` 工具名坍缩成 `unknown_tool`** | 授权它 ⇒ 覆盖所有未知工具 | consume 点建议**拒** `unknown_tool` 作为可授予前缀（接线时加一行守卫；本存储层不代劳，因为它只认字符串） |
| **授权行跨会话累积** ⇒ 新会话仍带着旧信任 | 未来行为不可预期 | 已规避：**授权不跨会话** ⇒ 换会话即失效（这是本设计的核心缓解，不是缺陷） |
| **查库失败被当「已授权」** | 门被绕过 | consume 点口径：`Err` ⇒ 未授权（fail-closed）；接线后必须补「查库失败 ⇒ 不放行」的测试 |
| **撤销只置位不删行 ⇒ 行数缓慢增长** | 表膨胀 | 量级 = 会话数 × 授权数（可忽略）；真要清理是独立议题（不在本 ADR） |
| **并发授予同键** | 插出两条生效授权 | 部分唯一索引 `convo_grants_active` 挡在库层；写口 `ON CONFLICT DO NOTHING` + 回查胜出者 id ⇒ 幂等不靠运气 |

## 7. 验证计划

1. `cargo test -p neotrix-neobot --lib nt_store_grants` ⇒ **7 条**（本窗已落地）：
   授予后精确 + 前缀命中 / 撤销后不命中但行仍可见 / 重复授予幂等不产生第二条 /
   撤销后可再次授予且旧行留痕 / 空前缀一律拒绝 / 会话不存在拒且不留孤儿行 /
   授权不跨会话。
2. `cargo test -p neotrix-neobot --lib` ⇒ **全量不得回归**（本窗已跑）。
3. ⛔ **consume 点接线后必须补变异证据**：把 `is_granted` 查询去掉 ⇒ 该用例会**见红**
   （否则「授权表是空的」也会绿 —— 本仓已记录过的「报 PASS 却结构上不可能失败」）。
4. 接线后另须覆盖：`Err` ⇒ 未授权（fail-closed）；`Deny` 不被授权覆盖；
   Plan 档不被授权影响。

## 8. 参考

- `crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs`（既往裁决：`ApprovalDecision` 文档注释）
- `crates/neotrix-neobot/src/nt_agent.rs`（S1 审批闭环 `gate()`；`approval_call_id()`；`consumed_approvals()`）
- `crates/neotrix-neobot/src/nt_store/nt_store_grants.rs`（本 ADR 的存储层落地）
- `crates/neotrix-neobot/src/nt_store/nt_store_tool_facts.rs`（会话级存储的同款范式：孤儿行拒 + 中文测试名）
- `desktop-ui/parts/08-script-loaders.html`、`desktop-ui/parts/11-script-genui.html`（桌面审批面板）
