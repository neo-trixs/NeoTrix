# 设计：以晶体内核为核心的能力插件热插拔机制（融合外部范式 + 底层模型逆向）

> 核实日期：**2026-10-10**（R-SCAN-3）。测量台：主工作树 + 代码直读。
> ⚠️ 行号会腐化 —— 每条证据给出**可复跑的检索式**，行号仅作当次定位。
> 方法：先摸清**已存在什么**（本仓已有一个被记录在案的设计），
> 再定三类判据，再取外部范式，最后融合。**禁止凭印象重建已存在的东西。**

---

## 0. 结论先行

**本仓不需要新造一套热插拔 —— 需要接完三条已经设计好但断在半路的线。**

| 已存在（勿重造） | 断在哪 | 一句话 |
|---|---|---|
| 晶体 = 能力宿主（`nt_crystal_serve` `/capabilities/invoke`） | 客户端零调用 | **端点建好，没人调** |
| `CrystalPlugin` trait + 进程级名录 | trait **无 `invoke`** | **名录建好，不导电** |
| spine/market/dispatch 跨进程能力网 | 只接了 4 个 trade 能力 | **电网建好，只通 4 路** |

⇒ 三条线的公共缺口是同一个：**名录（declare）与电网（invoke）之间没有适配器**。
本设计的核心交付就是这个适配器 + 显式工具面生成。

**外部范式佐证（同向）**：MCP 官方「unified tool registry」、AgentRouter「explicit
per-capability tools 比 generic `execute` 更可靠」、Kong「分离 discovery 与 execution」、
Red Hat「broker 把多个后端聚成一个 surface」—— 四家独立收敛到同一个形状。
本仓的 market/spine 正是这个形状，**差的是生成器与派发桥**。

---

## 1. 现状实测（先摸清已有什么）

### 1.1 晶体内核的职责边界

`nt_crystal_core` 住在 L5，已有**内核/插件分离**（2026-10-09 落地）：

- **内核**（顶层保留）：有生产构造/调用点，或被内核使用。
- **插件**（`plugins/`，**31 个 .rs + `modules/` 7 个**）：两者皆无 —— 只有自身测试与插件间互引。移入 = **孵化位，不是删除**；拿到生产调用点即迁回顶层。
- **方向律**（门 `plugins/scripts/check-crystal-plugins.sh` 强制）：内核禁止引用 `plugins::`；插件可引用内核；插件间互引走同级 `super::`。
- **路径兼容**：顶层 `pub use plugins::{…}` 让全部旧模块路径继续可用，零 API 破坏。

### 1.2 三条已设计但断在半路的线

**线 A —— 晶体作能力宿主（2026-10-08 记录在案）**

`nt_crystal_serve.rs` `/capabilities/invoke` 的头注原文：

> 能力执行器住在 `neotrix-core`，而 `neotrix-neobot`（CLI / 桌面 / 渠道）
> **不得反向依赖 core**（`core → neobot` 固定方向）⇒ 那些进程里派发表恒空
> ⇒ `capability_invoke` 恒返回 `CAPABILITY_BODY_NOT_EXECUTED`。
> 晶体服务端是**唯一同时持有 core + neobot 的进程**……
> ⇒ 最优解不是让 neobot 依赖 core，而是**让晶体成为能力宿主**：薄客户端把调用
> **代理**给晶体。**不需要反转依赖，也不需要新 crate。**

服务端已实现：查 market manifest → `ensure_trade_dispatchers()` → `spine::dispatch`，
且 fail-closed（未上架 404 + `known` 列表）。

**断点**：检索式 `rg -n 'capabilities/invoke' --glob '*.rs' -g '!target'`
⇒ **只有服务端自述命中，零客户端调用方**。
`neotrix_neobot::nt_core` 只有 `fetch_capabilities`（GET `/capabilities`）
与 `agents/run`，**没有 POST `/capabilities/invoke` 的客户端**。

⇒ 薄客户端里 `capability_invoke` 仍返回「未执行」，而账本读的是 `ok` 不是 `note`
（该注释已在代码里自认这是「报假成功」）。

**线 B —— `CrystalPlugin` 名录（无派发口）**

`plugins/nt_plugin.rs` trait 原文自述「导出 ≠ 可插拔（已错过 4 次）」，
给出三段契约：声明（trait）→ 登记（registry）→ 上报（serve 如实读）。

但 trait 的全部接口是：

```rust
fn plugin_id(&self) -> &'static str;
fn plugin_version(&self) -> &'static str;
fn capabilities(&self) -> Vec<&'static str>;   // ← 纯字符串列表
fn summary(&self) -> String { … }
```

**没有 `invoke`**。文件也自认：本注册表「**不承载执行**（执行仍走各插件自己的
API / spine）」，与 capability-tree 是「**名录与电网**的关系」。

⇒ 登记一个插件**不会**让它变成可调用能力。名录与电网之间的适配器不存在。

**线 C —— spine/market 能力网（只通 4 路）**

跨进程能力网（两侧同源，倒置点 crate `nt-core-capability-tree`）：
`market.rs` 清单 + `dispatch.rs` 派发端口 + `spine.rs` 状态面。
当前只注册了 4 个 dispatcher（`ensure_trade_dispatchers`，3 个既有 trade
+ 本轮新增 `nt_act_trade::trade_kb`）。

### 1.3 模型可见面 = 硬编码（与市场脱钩）

`neotrix_neobot::nt_http_engine::tool_schemas()` 手写 JSON 数组，
**不含** market 里的能力。⇒ 模型永远看不见 `NT-ACT::*` 能力，
只能看见硬编码的 `capability_invoke`（generic，带自由文本 `capability_id`）。

---

## 2. 三类判据 + 实测清单

### 2.1 聚焦冗余 —— 同一关切被多套机制各管一遍

> **判据**：给定关切 C，若存在 ≥2 套机制各自独立声明/登记/派发 C，
> 且两者之间无自动同步通道 ⇒ 记 1 条冗余。

| # | 关切 | 并存机制（可复跑检索式） | 实测 |
|---|---|---|---|
| R1 | **「有哪些能力」的声明** | ① `market` manifest（`nt-core-capability-tree`）② `tool_schemas()` 硬编码 ③ `TOOL_ROUTES` 硬编码表 ④ `nt_capability_registry` 节点表 ⑤ `CrystalPlugin` 名录 ⑥ `nt_plugins` PluginManifest ⑦ `McpRegistry` | **7 处**各管一遍，无同步 |
| R2 | **「插件」一词两套机制** | `neotrix_neobot::nt_plugins`（子进程插件）vs `nt_crystal_core/plugins`（晶体插件） | 同名不同物；`PluginManifest` 无 `input_schema` |
| R3 | **登记入口数量** | `rg -n 'pub fn register_[a-z_]*\(' --glob '*.rs'` 里与能力/工具/插件/派发相关 | **≈10 个** `register_*`，散布 6 个 crate |

**危害不是「多」，是「改一处漏一处」**：本轮给 trade_kb 上架时，
market 加了、spine 注册了、CLI 加了，但 `tool_schemas()` **没有**——
因为那里是硬编码。冗余让「漏」变得不可避免。

### 2.2 扁平缺陷 —— 扩展点缺失或退化成硬编码

> **判据**：一条能力要被模型用上，须同时过 5 关
> （**上架 → 登记 → 可见 → 派发 → 执行**）。任一关退化为硬编码或断开 ⇒ 记 1 条。

| # | 关 | 缺陷 | 证据检索式 |
|---|---|---|---|
| F1 | 派发 | `CrystalPlugin` **无 `invoke`** ⇒ 名录登记不产生可调用能力 | `rg -n 'fn capabilities|fn invoke' nt_plugin.rs` |
| F2 | 可见 | `tool_schemas()` **硬编码**，市场能力模型不可见 | `rg -n 'fn tool_schemas' nt_http_engine.rs` |
| F3 | 派发 | `/capabilities/invoke` **零客户端**（线 A 断点） | `rg -n 'capabilities/invoke' --glob '*.rs'` |
| F4 | 可见 | `PluginManifest` **缺 `input_schema`** ⇒ 子进程插件对模型隐形 | `rg -n 'struct PluginManifest' nt_plugins.rs` |
| F5 | 派发 | `neobot capability list` 列出本进程**不可派发**的项（含既有 3 项） | `listed_but_not_dispatchable()` |

**F1+F2+F3 同源**：都卡在「名录 → 电网 → 模型可见」这一段没有接线。

### 2.3 跨域错位 —— 住错层/crate/进程

> **判据**：一个符号的**声明处**与它的**真实消费者**分属不该跨的边界
> （层、crate、进程），且跨法未被门挡住 ⇒ 记 1 条。

| # | 错位 | 现状 | 已有裁决 |
|---|---|---|---|
| M1 | **能力执行体在 core L1，消费进程在 neobot** | `core → neobot` 固定方向 ⇒ 三宿主里只有一个能注册派发器 | 已裁决：**不反转依赖**，晶体作宿主 + 薄客户端代理（**线 A，半建成**） |
| M2 | **死方法钉死依赖方向** | `crystal_loop_report` 零调用点却把 L1↔L5 具体类型签名钉死 | 已由 ADR 取证：真实跨层引用 18 处，非 22/234 |
| M3 | **台账虚报消费者** | layer-map 声称 6 个消费者，实测 3 个是注释假阳性 | ADR 已订正 |

⇒ **M1/M2/M3 都已单独裁决过**，本设计不推翻它们，只补完 M1 的实现。

---

## 3. 外部范式（URL-only，只取要点）

| 源 | 范式要点 | 采纳 |
|---|---|---|
| MCP 官方架构 `modelcontextprotocol.io/docs/2026-07-28/learn/architecture` | 应用**从所有已连服务器取工具，合成一个 unified tool registry** 给模型 | ✅ 市场 manifest 作唯一合成源 |
| AgentRouter `docs.agentrouter.to/integrations/mcp` | 「one capability operation = one tool」；**显式能力工具比 generic `execute` 更可靠**（模型填得更准）；762 个显式工具 + generic 兜底并存 | ✅ **生成显式工具面**，generic 兜底保留 |
| Kong `konghq.com/blog/engineering/mcp-registry-dynamic-tool-discovery` | **分离 discovery 与 execution**；registry 是「agent 能力的唯一真源」；agent 只配一个 URL | ✅ 市场 = 唯一真源 |
| Red Hat MCP Gateway | **broker 把多个后端 MCP server 聚成一个统一 surface**；discovery controller 监听注册变化并更新 | ⚠️ 采纳「聚合」形状，不上 Envoy |
| ACM DCOF `dl.acm.org/doi/10.1145/3793449.3793498` | 把工具从紧耦合代码块变成**自治可发现能力**；Registry + 按元数据选择 + 执行 | ✅ |
| mcp-hotswap-agent（星数 0，仅作反例） | 休眠插件 AST 静态扫描、按需加载、用完即卸 | ❌ **不采纳**：本仓插件是 Rust 静态编译，无法 AST 热装；且星数 0 无生产验证 |

### 3.1 从底层模型逆向：模型到底需要什么

模型选工具 = 在一个 **JSON schema 数组**里做匹配与填参。由第一性可推出：

1. **必须有 `input_schema`** —— 否则模型只能瞎猜参数（F4/F5 的根因）。
2. **一个操作一个工具** —— 通用的 `capability_invoke(capability_id: string, …)`
   给模型一个**自由文本 id 字段**：既无引导也无校验，模型会编造 id。
   AgentRouter 的实测结论同向（「agents fill them more reliably」）。
3. **id 必须稳定且可枚举** —— 模型不能凭空想出 `NT-ACT::nt_act_trade::trade_kb`；
   它必须**出现在 schema 列表里**才能被引用。
4. **失败要分类可读** —— 模型需要能自我纠正（未上架 / 未派发 / 执行错三态分开）。

⇒ **推论**：模型可见面应当由 market manifest **机械生成**，
而不是手写。手写面（`tool_schemas`）与真源（market）脱钩，
就是 F2，也是「改一处漏一处」的根。

---

## 4. 融合方案

### 4.1 一句话

**让 market manifest 成为唯一真源，机械生成模型可见面（显式工具 + generic 兜底），
并用一个「名录→电网」适配器把 `CrystalPlugin` 登记直接转成 spine dispatcher；
薄客户端按已裁决的线 A 代理到晶体。**

### 4.2 五个子机制

#### M-1 唯一真源：market manifest（已存在，升级 schema）

`TRADE_MANIFEST` / `GENOFFICE_MANIFEST` 增加 **`input_schema`** 字段
（本轮给 `trade_kb` 上架时 schema 是靠 `input_schema()` 取证补上的，
但 manifest 结构化字段没有）。

- 采纳 AgentRouter「显式 per-capability」⇒ 每个能力带完整 JSON Schema。
- 保留 generic `capability_invoke` 作**兜底**（与 AgentRouter 并存形态一致），
  但它的 `capability_id` 校验改为**只接受 manifest 里的 id**（现在是自由文本）。

#### M-2 生成器：显式工具面（新增，替代硬编码 `tool_schemas`）

```text
market::manifest_ids() + manifest_entry(id).input_schema
        │  机械生成（零手写）
        ▼
tool_schemas()  ←  拼接：硬编码内建工具 + 生成的 NT-ACT::* 显式工具
```

- 关键约束：生成**只在 crystal 进程内**做（它同时持有 core+neobot）。
- 薄客户端（neobot 独立进程）**不生成**，改为从晶体拉（`fetch_capabilities`
  已有，扩展为带 schema）。

> ⚠️ **不得**把生成器塞进 `neotrix-neobot`：那里拿不到 market 的输入 schema
> （依赖方向）。这正是 M1 跨域错位的正确绕法 —— **不在错的地方补，去对的地方补**。

#### M-3 适配器：名录 → 电网（本设计的核心新增）

给 `CrystalPlugin` trait **加一个带默认实现的派发口**（默认 = 不可派发，
保持零破坏）：

```rust
fn dispatch(&self, cap: &str, input: serde_json::Value)
    -> Option<BoxFuture<'static, Result<serde_json::Value, String>>> { None }
```

- 登记时（`register_crystal_plugin`）若某能力返回 `Some`，
  **同时**调 `dispatch::register_dispatcher(id, f)` 把它挂进电网。
- ⇒ 「名录」与「电网」自动同步，F1 消除；且**不推翻**两者分工
  （不可派发的插件继续只登记，符合文件原设计）。
- 同一个适配器也反向可用：市场里已上架的能力若在本进程有实现，
  `ensure_trade_dispatchers` 可由清单驱动而非手写 4 项。

#### M-4 代理：薄客户端 → 晶体（补完线 A）

`neotrix_neobot::nt_core` 增加 `invoke_capability(base_url, token_env, id, input)`
→ POST `/capabilities/invoke`。

`execute_capability_invoke` 在**进程内派发表为空**时：
不返回「未执行」，而是尝试代理到配对晶体；晶体不可达时才 fail-closed。

- 采纳 Red Hat「broker 聚合」形状：晶体是唯一能力宿主，多客户端共用一个 surface。
- **不新增 crate，不反转依赖** —— 与线 A 的既定裁决完全一致。

#### M-5 治理：把「五关」做成门（防止复发）

新增门（纯 bash，先审后跑，R-SCAN-4）：

| 门 | 判据 | 挡哪条 |
|---|---|---|
| `check-capability-five-gates.sh` | 对每个 manifest id，逐关检查：上架✅ / 登记✅ / schema 存在✅ / 派发器已挂✅ / 模型可见✅ | F1–F5 全部 |
| 沿用 | `check-crystal-plugins.sh` G1/G2/G3（内核/插件方向律） | 已挡住 M 类 |

**核心思想**（外部 L8 教训）：**绿色 ≠ 有效** —— 一条保证须同时满足
「能被触发 + 被消费为门 + 抑制器不遮视野」。五关门结构上**不可能**在某关断开时报 PASS。

### 4.3 三类判据的消除路径

| 判据 | 消除方式 | 靠哪个机制 |
|---|---|---|
| 聚焦冗余 R1（7 处声明） | 收敛到 market 单源 + 机械生成 | M-1 + M-2 |
| 聚焦冗余 R2（两套插件） | 保留分工（名录 vs 子进程），但**同步到电网**用同一适配器 | M-3 |
| 聚焦冗余 R3（≈10 个 register） | 不合并（各自职责真实不同），改用五关门**保证不漏** | M-5 |
| 扁平 F1–F5 | 逐条对应 | M-3 / M-2 / M-4 / M-1 / M-4 |
| 跨域 M1 | 不反转依赖，晶体作宿主 | M-4（补完线 A） |
| 跨域 M2/M3 | 已裁决，不动 | — |

---

## 5. 分阶段落地（每步可独立验证）

| 阶段 | 动作 | 验证判据（可复跑） |
|---|---|---|
| **P1** | M-4 补完线 A：`nt_core::invoke_capability` + `execute_capability_invoke` 代理分支 | `rg -n 'capabilities/invoke' --glob '*.rs'` **出现客户端**；薄进程里 trade_kb 返回 `executed:true` |
| **P2** | M-1 manifest 加 `input_schema`（`trade_kb` 先行） | manifest 结构化 schema 可读，非靠运行时取证 |
| **P3** | M-2 生成器：`tool_schemas` 含 `NT-ACT::*` 显式工具 | 模型可见清单里能列出 `nt_act_trade::trade_kb` |
| **P4** | M-3 适配器：`CrystalPlugin::dispatch` + 登记时同步挂电网 | 登记一个带派发的插件 ⇒ `spine::dispatch` 返回 `Some` |
| **P5** | M-5 五关门 | 干跑全绿；**故意断一关 ⇒ 必须红**（反证，L8） |

⛔ **P1 优先于 P2–P5**：线 A 是唯一「端点已建、只差客户端」的断链，
改动面最小、收益最大（4+ 个已上架能力立刻在薄进程可用）。

---

## 5bis. 执行记录（2026-10-10，含 ⭐ 三次设计校正）

> ⭐⭐ **本节是本次最值钱的产出。设计稿有 3 处是「重造已存在的东西」或
> 「把有意边界误判为缺陷」——动手前的现状核实把它们拦下来了。**
> 方法论：**动手前先 grep 现场，别信自己的设计记忆**（R-SCAN-1 同型）。

### 5bis.1 三次校正

| # | 设计稿怎么写的 | 现场真相 | 处置 |
|---|---|---|---|
| ① | M-1「manifest 增加 `input_schema` 字段」 | `ManifestEntry` **已有** `input_schema_json` + `input_schema()`，`trade_kb` 那条已填到字段级 | **取消 P2**（零改动） |
| ② | F2「`tool_schemas` 硬编码 ⇒ 市场能力模型不可见」 | `capability_market_ids()`（`nt_http_engine.rs`）**已在查市场**（`dispatchable_ids()`），只是过滤口径是「本进程派发器」 | **F2 改判**：硬编码的只是内建工具（bash/read_file 等，本就该硬编码）；真缺口见 ③ |
| ③ | F1「`CrystalPlugin` 无 `invoke` = 缺陷」 | trait 契约原文是「每项**必须对应一个可调用的 `pub` API**」，而 `health`/`fetch_rows` **确实是 pub API** —— 不经 `capability_invoke` 路由是**有意边界**（名录 ≠ 电网，文件自述） | **取消 P4**（加派发口只会扩面模型可调用面 + 把阻塞网络调用塞进 async future，风险 > 收益） |

### 5bis.2 真正做掉的两件（P1 + P3），及其连带发现

**P1 —— 线 A 客户端（完成）**

- `nt_core.rs`：`invoke_capability` + `parse_capability_invoke`（fail-closed）
  + `post_with_auth_json_body_on_error`（**非 2xx 也读 body**，保住 `known` 自救线索）
  + `invoke_url`。
- `nt_agent.rs`：`proxy_to_crystal` + `CrystalProxyOutcome`；
  `execute_capability_invoke` 的 `Ok(None)` 分支改为先试代理，
  成功与本地派发**同判词**（`ok:true` + 成功后 `record_dispatch`）；
  `note`/`next_work` 改为按 `executed` 动态（修掉「无条件声称未执行」的自相矛盾）。
- 验证：`cargo test -p neotrix-neobot --lib nt_core` **12/12**，
  含 **`invoke_capability_over_real_socket_roundtrip`**（起真 socket，断言
  POST 路径 / `Authorization: Bearer` / `{id,input}` body / 非 2xx 保留 `known`）——
  这就是 R-P79 要的生产路径证据，不是「函数存在」。

**P3 —— 可见面跟上代理（完成，⚠️ 且这是 P1 引出的连带缺口）**

> ⭐ **P1 做完立刻暴露的真问题**：`capability_market_ids()` 只取
> **本进程** `dispatchable_ids()` ⇒ 薄进程里派发表恒空 ⇒
> `capability_invoke` 根本不摆上桌 ⇒ **刚打通的代理模型永远用不到**。
> 与「导出 ≠ 接入」同型，只是发生在**可见面**这一层。

- `nt_core.rs`：`CapabilitiesInfo` 增 `dispatchable_now`（服务端 `/capabilities` 已上报，
  但客户端此前不解析）；`parse_capabilities` 解析（缺失/非数组/混入非串 ⇒ 降级，不臆造）。
- `nt_http_engine.rs`：新增 `paired_crystal_dispatchable()`（**只在已配对时**探网络，
  `OnceLock` 缓存且**只缓存成功** ⇒ 晶体恢复可自愈）；`capability_market_ids()`
  改为「本进程派发器 ∪ 配对晶体派发面」。
- 验证：`cargo test -p neotrix-neobot --lib` **692/692**；`cargo check -p neotrix --all-targets` rc=0。

**P5 —— 代理契约门（完成，替代原「五关门」）**

原五关门里 2/5 是运行时判据、静态验不了，且 F1/F2/F4 已改判 ⇒ 收敛为
**`plugins/scripts/check-capability-proxy-gate.sh`**：守「服务端 ⇄ 客户端 ⇄ 可见面」
五项接线契约（A1 端点 / A2 客户端入口 / **A3 `Ok(None)` 分支真调代理** /
 A4 双侧 `dispatchable_now` / A5 非 2xx 读 body）。

⭐ **L8 反证已做**（「绿色 ≠ 有效」）：在临时树里把 A3 的调用改名 ⇒
门**正确转红**并点名「代理成了死代码」；恢复后 5/5 PASS。⛔ 未在工作树上破坏验证。

### 5bis.3 门记录（R-SCAN-3 带核实时间）

| 闸 | 实测值 | 时间 |
|---|---|---|
| `cargo test -p neotrix-neobot --lib` | 692 passed / 0 failed | 2026-10-10 |
| `cargo check -p neotrix --all-targets` | rc=0 | 2026-10-10 |
| `python3 plugins/scripts/ops/nt_lock_audit.py neotrix-core/src` | rc=0，可疑 0 | 2026-10-10 |
| `bash plugins/scripts/check-feature-gates.sh --quick` | rc=0 PASS | 2026-10-10 |
| `bash plugins/scripts/check-capability-proxy-gate.sh` | rc=0 PASS(5/5)，**破坏 A3 转红已证** | 2026-10-10 |

---

## 6. 明确不做（避免重造）

- ❌ **不新造热插拔机制** —— `CrystalPlugin` + registry + 门已存在，只补派发口。
- ❌ **不反转 `core → neobot` 依赖方向** —— 已裁决，晶体作宿主。
- ❌ **不上子进程插件承载核心能力** —— 上一轮我给的方案正是这里被否的方向；
  子进程插件（`nt_plugins`）继续只做其现有职责。
- ❌ **不采 mcp-hotswap-agent 的 AST 热装** —— Rust 静态编译不适用，且无生产验证。
- ❌ **不合并 `nt_plugins` 与 `nt_crystal_core/plugins`** —— 名录/子进程分工真实不同，
  只把派发同步用同一适配器。

---

## 7. 待用户裁决的两处

1. **M-2 生成器放哪**：本设计放晶体侧（唯一能同时拿到 market schema 与
   neobot 工具面的位置）。备选「组合根 crate」已被否（`apps/neobot-desktop`
   轻依赖顾虑 + 版本耦合）。**建议采纳晶体侧**，但需确认桌面端如何拿 schema。
2. **generic `capability_invoke` 是否收窄**：M-1 建议它的 `capability_id`
   只接受 manifest 里的 id。这是**行为收紧**（现在接受任意字符串），
   可能影响尚未上架但已在用自由 id 的调用方 —— 需要先跑
   `registered_never_invoked()` 确认无在用自由 id 再收紧。

---

## 8. 证据索引（含可复跑检索式）

| 断言 | 检索式 |
|---|---|
| 线 A 服务端已建 | `rg -n 'capabilities/invoke' neotrix-core/src/bin/nt_crystal_serve.rs` |
| 线 A 客户端零调用 | `rg -n 'capabilities/invoke' --glob '*.rs' -g '!target'` |
| `CrystalPlugin` 无 invoke | `rg -n 'fn capabilities\|fn invoke' neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_plugin.rs` |
| 名录/电网分工自述 | 同上，读文件头 9–18 行注释 |
| 晶体插件数 31+7 | `ls neotrix-core/src/l5_cognition/nt_crystal_core/plugins/*.rs \| wc -l` |
| `tool_schemas` 硬编码 | `rg -n 'fn tool_schemas' crates/neotrix-neobot/src/nt_http_engine.rs` |
| 内核/插件方向律门 | `cat plugins/scripts/check-crystal-plugins.sh` |
| M2/M3 已裁决 | `head -60 docs/architecture/ADR-nt-crystal-core-layer-adjudication-2026-10-09.md` |
| 晶体是唯一双持有进程 | `nt_crystal_serve.rs` `/capabilities/invoke` 头注（§1.2 引文） |
