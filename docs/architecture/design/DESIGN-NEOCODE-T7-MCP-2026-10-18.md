# DESIGN-NEOCODE-T7-MCP-2026-10-18 — MCP/ACP 挂载裁决（设计先行）

- 真源：`docs/architecture/neocode/NEOCODE-FIRST-TIER-BENCHMARK-2026-10-17.md` §4 T7（「已有基建 `nt_mcp_bridge`／`nt_acp` 均只挂 neobot 侧；neocode/ntcode 工具面未挂」；先决：依赖/信任门裁决，沿 `ADR-RUST-PYTHON-SEAM` 改判条件路径；量级 Tier3＝设计）。
- 范围：**裁决＋口径，零代码**。「不挂」是签字裁决（逐条附改判条件），不是「不做」——挂载的三个前置问题（何处挂／怎么信任／走什么依赖门）本窗全部定死，未来实现窗只需套用，无需重议挂载问题本身。
- 状态：裁决定稿（2026-10-18 实测取证）。验证记录见 §T7-9。

## §T7-1 侦察八事实（2026-10-18 实测）

1. **活工具环唯一＝neobot**：`crates/neotrix-neobot/src/nt_agent.rs::execute_tool` 经 `nt_dispatch_spine::DispatchSpine::dispatch` **单脊**派发（NTH-A2 在册：契约检查＋权威标注在脊柱内完成）；扩展点＝能力市场（挂载 `tool_schemas()` ← `nt_capability_registry::dispatchable_ids()`；派发 `capability_invoke` → `spine::dispatch`；两侧同源）。出处：`nt_qwen_mm.rs` 头注释（2026-09-29 实测）＋`entry/interactive.rs` 订正注释（2026-10-10）。
2. **neobot 启动三挂载点**：
   - `init_mcp_bridge(data_dir)`＝装载 `data_dir/mcp.json` 并注册同名 manifest（`docs/architecture/plugin/PLUGIN-ECOSYSTEM-BLUEPRINT-2026-10-08.md` P3 规格：不接线＝**违反规格**）；⛔ 刻意**不做 `tools/list` 握手**（要 spawn 进程，不进启动路径）⇒ `input_schema=None`，审计如实报 `no_input_schema`（诚实：「还没取到」，非「取不到」）。
   - 紧接 `nt_assembly_audit::readiness(data_dir)`（**顺序必须后置**：该检查查「配了却没注册」，放注册前会每次启动假报——冒烟实测抓到过）。
   - `nt_acp::serve_stdio(AcpAgent)`＝ACP stdio 服务（`session/prompt` 跑**内循环真轮**；映射表 `docs/architecture/misc/misc/ACP-MAPPING-2026-10-13.md`；四件诚实边界在册：只认 NDJSON／本地直通＝OS 信任边界／无 echo 回落／无 tool-call 更新）。
3. **反向缺口显形门（在册）**：`AssemblyAudit.configured_absent`＝「mcp.json 配了而契约注册表没有」必须显形。理由注释（2026-10-12 实测教训）：曾因 init 生产调用方为零 ⇒ 用户配了 server 也不会被注册，且**没有任何输出提到这件事**——「配了却毫无反应」是最难自查的一类坑。`audit_config_drift` 被启动审计消费；strict 模式可阻断。
4. **core 侧＝构造面、零派发（四处在册注释）**：`entry/interactive.rs` 构造 `McpRegistry`＋内置 echo＋qwen-mm 注册报告＋`ToolOrchestrator`，**但其派发从未被消费**——「`ToolOrchestrator.call` 仅测试在调、`AgentLoop.with_tools` 仅测试在用、crystal 活环零消费 `NativeTool`」（`nt_qwen_mm.rs` 头）＋「构造 ≠ 调用」（`interactive.rs` 订正注释；`tree_dispatch.rs` 同史例：知识库工具曾注册进它而 agent 调不到）。core 侧 MCP 适配器 `McpSessionTool` 的现存价值＝**同套 session framing 的回归保护**（`nt_mcp_stdio_session.rs` 头在册）。
5. **人面纪律（2026-09-29 裁决在册）**：人类 CLI `/mcp call` 已删除——「不要人类可执行链，自主执行在 neobot 侧」；v1 `headless.rs` 仅余 `/mcp list/status/register/search` 只读/登记面。
6. **信任护栏十项在册**（逐条见 §T7-3）：默认 deny／mcp.json 唯一入口／1 MiB 入参预算 fail-closed／密钥脱敏五键／超时＋会话串行锁／config＋manifest 双漂移门／反向缺口显形／`risk_level` 四级＋`required_permission`／无人类执行链／stdio 默认（SSE 零生产挂载）。
7. **neocode/ntcode 零引用（实测）**：`rg -c "mcp|Mcp"` 于 `ntcode.rs`／`nt_neocode.rs` ⇒ rc=1（零匹配）；v2 drive 无工具执行面（T4 侦察同律：纯对话/熔炼）；`neocode run/exec` **委派后端**（`resolve_run_backend`：`auto` 按 `["ntcode","neotrix"]` 序取第一个在 PATH 者；可 `--backend`/`NEOTRIX_BIN` 覆盖）⇒ 后端挂载点变化会被**间接继承**。
8. **先例：本仓自托管 stdio server**：`default_procurement_mcp_servers()`＝neobot 自身作 MCP server（`neobot trade purchase-requests --stdio`，采购流程工具）——「本仓当 server」模式已有活先例（候选 4 的参照系）。

## §T7-2 裁决一：挂载表（六候选，逐条签字）

| # | 候选挂载 | 裁决 | 依据 | 改判条件 |
|---|---|---|---|---|
| 1 | neocode v2 drive 直挂 MCP 客户端 | **不挂**（结构性无处） | 驱动无工具执行面：注入缝（工具描述→prompt）与派发环（调用→审批→执行）俱不存在（事实 4/7） | drive 获得工具执行面 ⇒ 随该面一体裁决（套 §T7-3 口径＋§T7-4 白名单，不重议挂载与否） |
| 2 | neocode `run`/`exec` 挂载 | **已间接**（不另挂） | 委派后端继承（事实 7）；再挂＝平行第二入口（违 R-P42） | 后端（ntcode/neotrix）挂载点变化 ⇒ 本条自动复核 |
| 3 | ntcode v2 TUI 挂载 | **不挂** | 同 1（它驱动的即 v2 drive） | 同 1 |
| 4 | neocode/ntcode 作 **MCP server** | **不挂** | 入站协议面零需求证据；neobot 自托管先例（事实 8）未延伸出需求 | 出现外部宿主（编辑器/网关/他 agent）直连需求 ⇒ 立项；涉新 bin ⇒ ADR §3.2 门先行 |
| 5 | neocode 作 **ACP server** | **不挂** | neobot 已有 ACP 活服务（事实 2）；第二前端零需求 | 出现编辑器集成需求且证明 neobot ACP 不满足时立项 |
| 6 | neocode 作 **ACP client** | **不挂** | T4 `@` 子会话已覆盖进程内委派；跨进程委派零需求 | 跨进程代理委派需求出现且 `@`（进程内）不满足时立项 |

总依据：**把工具协议挂到一段没有工具执行语义的架构上＝零消费点**。neocode 成熟路径（T1–T10）无工具面立项 ⇒ 本窗的诚实输出是「裁决＋口径＋条件」，而非造一个面去挂。

## §T7-3 裁决二：信任门口径（十行冻结——未来任何挂载窗逐条套用，只可紧不可松）

| # | 关口 | 在册机制 | 出处 |
|---|---|---|---|
| 1 | 可达性 | 默认 deny：未登记到清单的 server 不可触达 | `nt_mcp_bridge` 头注释 |
| 2 | 登记 | mcp.json 是唯一入口（`load_mcp_servers`→`register_mcp_servers`→同名 manifest） | `nt_mcp_bridge` |
| 3 | 入参预算 | 1 MiB fail-closed（序列化失败视为超预算，不派发子进程） | `MAX_MCP_ARG_BYTES`（`nt_mcp_stdio_session.rs`） |
| 4 | 日志 | 密钥脱敏（api_key／apikey／password／token／secret） | `redacted_mcp_log` |
| 5 | 时限/并发 | `DEFAULT_TIMEOUT_MS`＋会话串行锁（并发会互踩） | `McpStdioSession`（Qwen-MM 吸收） |
| 6 | 漂移 | config drift＋manifest fingerprint（breaking 分类） | `audit_config_drift`／`audit_manifest_drift` |
| 7 | 反向缺口 | `configured_absent` 启动显形（「配了毫无反应」不许静默） | `nt_assembly_audit::AssemblyAudit` |
| 8 | 风险/权限 | `risk_level`（Low/Medium/High/Critical）＋`required_permission`（接生效预设门——T4 同律） | `agent::tool::mcp::McpToolDef` |
| 9 | 人面纪律 | 不建人类可执行链；执行＝自主链（2026-09-29 裁决） | `nt_mcp_stdio_session.rs` 头 |
| 10 | 传输 | stdio 默认；SSE＝网络面（零生产挂载，启用前须单独立裁决） | `McpTransport` |

## §T7-4 裁决三：依赖/信任门（沿 ADR 改判条件路径）

- **白名单（挂载只许落这些既在册 Rust 节点；禁平行适配器，R-P42）**：`nt_mcp_bridge`（登记/漂移/显形）·`McpStdioSession`／`McpSessionTool`（会话客户端＋回归保护）·`agent::tool`（注册表）·`nt_assembly_audit`（审计）。
- **ADR 判定**：本裁决**零依赖增量**（无新 Cargo 依赖、无新 bin、无新语言）⇒ **不触发** `ADR-RUST-PYTHON-SEAM` 改判（该 ADR 治语言/工具链/bin 面；其 §4 表「条件到即重议」对本窗不适用）；未来若提议新 bin（如「neocode 作 server」的 shim）⇒ ADR §3.2「新增 bin 须 ≥2 生产调用方」门**先行**；涉外部语言 ⇒ §4 表条件逐条过。
- **NTS-B10**：本条链路的吸收已完成（Qu1cksc0pe 的预算/脱敏纪律、Qwen-MM 的 stdio 启动约定，2026-09-28/29 在册）；本窗是**生态位复用**（挂到已有节点），非新吸收 ⇒ 不产生新 SIM/ADR 义务；未来再引外部 MCP 生态件按 B10 常规（URL-only 入参＋熔炼至白名单节点）。

## §T7-5 不变量（挂载红线——未来实现窗必须保持）

1. mcp.json 是唯一登记入口；未登记 server 永不触达。
2. 三护栏（1 MiB 预算／脱敏／超时）只可紧不可松。
3. 无「人类可执行链」复活（执行恒在自主链侧）。
4. 启动审计缺口（`configured_absent`／`unwired`／`no_input_schema`）不许静默。
5. 挂载不得引入第二 MCP 客户端实现（复用 `McpStdioSession`；core 侧只可是 re-export/回归保护）。

## §T7-6 被否候选（考虑过并拒——防未来重造）

1. **neocode `mcp` 诊断子命令**（列 server/漂移/注册态）：信息零新增（neobot 启动审计已显形 `configured_absent`；复制一份＝平行第二面）；违反「不造零读点」。若未来 neocode 自带挂载面，随面立项。
2. **SSE 直挂**：网络传输面在册但零挂载；直挂＝新信任面（网络可达性/认证）无需求证据 ⇒ 单独立裁决前置（§T7-3 第 10 行）。
3. **人类 `/mcp call` 复活**：逆向 2026-09-29 用户裁决 ⇒ 禁。

## §T7-7 defer 汇总与改判条件（触发事件挂靠）

| 触发事件 | 届时动作 |
|---|---|
| drive 获得工具执行面（产品层对标升级） | 候选 1/3 翻案：随工具面 DESIGN 一体裁决，套 §T7-3＋§T7-4 |
| 外部宿主直连 neocode 需求 | 候选 4 立项（新 bin ⇒ ADR §3.2 门先行） |
| 编辑器集成需求且 neobot ACP 不满足 | 候选 5 立项 |
| 跨进程代理委派需求出现且 `@` 不满足 | 候选 6 立项 |
| 后端（ntcode/neotrix）挂载点变化 | 候选 2 自动复核 |

## §T7-8 探针（设计类：本窗无代码 ⇒ 无探针义务；未来实现窗建议）

本窗零 `.rs` 改动 ⇒ 无变异探针义务。未来实现窗首个接线须配红，建议形态（届时以实现窗 DESIGN 为准）：

- 摘「默认 deny 判据」⇒ 未登记 server 可达测试红；
- 摘「1 MiB 预算判据」⇒ 超预算拒派发测试红；
- 摘「`configured_absent` 显形」⇒ 配了没注册静默测试红。

## §T7-9 验证记录（设计类）

- **证据可复跑**（本窗实测；行号/数值为 2026-10-18 快照，引用按符号名）：
  - `rg -c "mcp|Mcp" neotrix-core/src/bin/ntcode.rs` 与 `…/nt_neocode.rs` ⇒ rc=1（零匹配）；
  - `rg -n "init_mcp_bridge"`（neotrix-core/src＋crates/）⇒ 调用方＝`entry/dialog.rs`（P3 注册）＋`bin/neobot.rs`（启动）；审计消费＝`nt_assembly_audit.rs`（`audit_config_drift`）；
  - `rg -n "ToolOrchestrator"`（除定义文件）⇒ 全部为构造点＋在册「零生产调用点」注释（`interactive.rs`／`nt_qwen_mm.rs`／`nt_mcp_stdio_session.rs`／`tree_dispatch.rs`）;
  - `rg -n "serve_stdio" crates/neotrix-neobot/src/bin/neobot.rs` ⇒ ACP 挂载点；
  - `MAX_MCP_ARG_BYTES = 1_048_576`（`nt_mcp_stdio_session.rs`）。
- **纪律**：全部「事实」取自 2026-10-18 主工作树已提交内容；本窗零 `.rs` 改动 ⇒ 无锁审计义务；设计类交付 ⇒ 无隔离树/探针义务。本裁决落 benchmark T7 ✅ 落地记（设计类）。
