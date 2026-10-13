# NTH × DSH 依赖反转 — 设计（2026-10-12）

> **本文只做设计与第一刀的可执行契约，不含实现。** 目的是在跨两仓改接线之前把三件
> 最贵的事定死：**谁拥有对话循环**、**DSH 降级后的能力边界**、**可回退的开关位置**。
>
> ⛔ 本文所有「现状」结论都带 `文件:行号`，且区分**活路径**（有调用点）与**仅导出/声明**。
> 未标注来源的一律是推测，落地前必须复核。

---

## 0. 结论先行：这不是「新建 nth」，是「把已有的 nth 接到桌面上」

调研核实后，最重要的一条事实修正了整件事的性质：

**`nth` = `crates/neotrix-neobot` 已经存在，且已经是 NeoTrix 自己的自主 agent 架构**，
全仓 `nt_` 前缀命名，已具备：

| nth 已有能力 | 位置（活路径） |
|---|---|
| **完整对话循环** `run_local_turn / _as / _stream / _stream_as / _cancellable` | `crates/neotrix-neobot/src/nt_agent.rs:398/423/449/473/527` |
| 引擎适配 trait `EngineAdapter`（同步），已注册 `LocalEcho`/`Cli`/`Opencode`/`Http` | `nt_engine.rs:32`；impl 见 `nt_engine.rs:84/180/403`、`nt_http_engine.rs:873` |
| fail-closed 执行闸（先写 audit 再执行、deny 优先、缺省拒绝） | `nt_gateway/mod.rs` |
| HTTP 服务面（axum，**可选 feature `gateway-http`**）：`/health`、`/v1/models`、`/v1/chat/completions`(SSE)、`/v1/messages`(Anthropic)、`/v1/responses`、`/v1/embeddings` | `nt_gateway/mod.rs:54-103`（路由表 `:75-94`；SSE `:282`） |
| 能力注册 / 契约 | `nt_capability_registry.rs`、`nt_contract_registry.rs` |
| append-only 审计 / SQLite store / 租约 / outbox / routines / 渠道 | `nt_audit.rs`、`nt_store`、`nt_routine.rs`、`nt_channel*.rs` |
| 可驱动入口 `neobot` CLI | `crates/neotrix-neobot/src/bin/neobot.rs`（2658 行） |

⇒ **目标不是造一个新架构，而是把依赖方向反过来**：今天桌面上是 DSH 当大脑、nth 没上桌；
目标改成 nth 当大脑、DSH 降为「可插拔能力插件 / UI 表面」。

**零新增依赖**：`gateway-http` feature 已含 axum + neotrix-gateway + tokio-stream，
且 SSE 端点所需的 `Stream` 实现已在 `Cargo.toml:51-55` 注释里预留并锁定
（`tokio-stream 0.1.19` 已在 Cargo.lock）。本次反转**不需要引入任何新 crate**。

---

## 1. 桌面端现状（neobot-dsh，证据）

| 事实 | 位置 | 性质 |
|---|---|---|
| Electron 启动后构造 `HarnessRuntime`（DSH 子进程） | `src/main/index.ts:3394-3434` | 活路径（`:949` `launchHarness()`） |
| DSH 就绪后 `openHarness(snapshot.url)`，**整个 DSH Web Frontend 装进窗口** | `src/main/index.ts:3428-3429` | 活路径 |
| 对话循环整个在 DSH 内（`dsh-agent-loop` 经 `dsh-api-session-controller`） | `node_modules/@deepseek-ai/dsh-agent-loop`、`dsh-api-session-controller` | 活路径（DSH 内部） |
| DSH 回调 Electron 做桌面操控（action 端点 + `NEOBOT_CONTROL_TOKEN`） | `src/main/desktop-control/server.ts`、`src/main/runtime/harness-runtime.ts:28-34`（`controlUrl/Token/Ledger`） | 活路径 |
| profile 结构（DSH 专属）落 `userData/harness/profiles/...` | `src/main/index.ts:1398`（`dshHome`） | 活路径 |
| 我们对 DSH 的改造面 = cordis composition + patch-package（已多次验证） | `build/dsh-desktop*.patch.yml`、`patches/` | 活路径 |

⇒ **今天 Electron 没有自己的聊天界面**；对话的「表面」和「大脑」都在 DSH 里。

---

## 2. 目标架构（nth 接管循环，DSH 降为能力插件，UI 暂留 DSH）

用户选定方向：**保留 DSH 前端，只把背后的大脑换成 nth**。

```
┌─ Electron 外壳（neobot-dsh，不动：窗口/品牌/移动配对/desktop-control 端点）
│
├─ 对话表面：DSH Web Frontend（保留，不重写）
│        │  「发一轮 / 流式增量」不再走 DSH 内部循环
│        ▼
├─ nth（本仓 crates/neotrix-neobot = 大脑）
│        · run_local_turn_stream —— 拥有对话循环、租约、审计、账本、outbox
│        · EngineAdapter —— 模型仍可插拔（echo/cli/opencode/http/新增 dsh）
│        · gateway-http —— 对外 HTTP/SSE 面（已有）
│        ▼
└─ DSH（降级：能力插件 / 工作区宿主）
         · 文件、工作区、会话持久化、插件生态、市场 —— 以「能力」暴露给 nth
         · 桌面操控仍经 desktop-control（不动）
```

**关键过渡点**：DSH 前端「发一轮」这条路径需要从「DSH 内部循环」改道到「nth 的运行时端点」。
这是**唯一的高风险接缝**，也是里程碑 M1 的靶心（见 §5）。

---

## 3. 边界契约：DSH 降级后暴露什么给 nth

nth 需要的是「能力」，不是「另一个循环」。三类能力，各有归属：

| 能力 | 现在在哪 | 反转后 nth 怎么拿 |
|---|---|---|
| **模型推理** | DSH 内部 `dsh-agent-loop` 调模型 | nth 自己的 `EngineAdapter`（`HttpEngine`/`Cli`/…）。DSH 不再是推理来源 |
| **文件/工作区/会话持久化** | DSH（workspace controller / SQLite） | DSH 暴露为一组**能力端点**（`file.read/write`、`workspace.*`、`session.*`），nth 按 `nt_contract_registry` 的契约调用 |
| **插件生态 / 市场** | DSH（cordis + dshmarket） | DSH 保留自持生态；nth 只把它当「一个可被调起的能力包」，不接管其内部 |
| **桌面操控** | Electron `desktop-control` | 不变，仍是 Electron 端点；nth 的工具可经控制端点触发 |

**契约纪律（沿用本仓 R-P79 + 网关设计的「诚实边界」律）**：
1. DSH 能力端点必须有**契约**（入参/出参/错误），进 `nt_contract_registry`；
2. **缺能力就显式失败**，绝不含糊降级（对齐 `/v1/embeddings` 不冒充真模型那条纪律）；
3. 反转是**逐里程碑、可回退**的，默认仍走 DSH（见 §4）。

---

## 4. 可回退的开关（本设计的硬约束）

- 桌面端加一个**默认关闭**的「nth 驱动」开关（env + 配置），关闭时行为与今天**逐位一致**。
- nth 侧 `gateway-http` 保持**默认不编译**（feature gate 不动），只有开开关才拉起服务面。
- 任何里程碑没验过，都不把默认值翻过来。

⇒ 这条让「跨仓改接线」从一次性大爆炸变成可逐步推进、随时能退的工程。

---

## 5. 里程碑（每步都可独立验收 + 回退）

- **M0（本文）**：设计 + 现状取证。验收＝本文可评审。
- **M1：nth 暴露「跑一轮」运行时端点**。在 `gateway-http` 的 axum 路由上加
  `POST /v1/turn`（body: text/title/actor/model），走 `run_local_turn_stream`，
  SSE 回 `delta` + 终帧（复用现有 `chat_completions` 的 SSE 结构 `nt_gateway/mod.rs:282`）。
  验收＝`cargo test -p neotrix-neobot --features gateway-http` 里有一条端到端 SSE 用例
  （对齐既有 `sse_端到端...` 那条 `:778`）。
  **当前状态（2026-10-12）**：代码已写（`nt_gateway/mod.rs`，+272 行），非 test 编译
  `cargo check -p neotrix-neobot --features gateway-http` **通过且无 nt_gateway 相关告警**；
  ⛔ **端到端测试尚未执行** —— 同一工作树另一窗口的未提交 `nt_handoff.rs` 有 4 个编译错
  （E0433/E0405/E0599，全部落在该文件，与本改动无关），导致 `cargo test` 的 lib test
  编译失败。**按决定：先停，等该窗口修好编译再验证，此刻不提交 M1 代码。**
  （⇒ 不得把 M1 记作「已完成」；它现在是「已实现、未验证」。）
- **M2：桌面端开关（仍默认 DSH）**。neobot-dsh 加 `nth 驱动` 开关 + 一个最小
  `POST` 调用 nth `/v1/turn` 的通路（先不接真实 UI 流）。验收＝开关 off 时零行为变化。
- **M3：DSH 前端「发一轮」改道 nth**。patch DSH 前端提交路径转调 nth `/v1/turn`。
  ⚠️ **这是最脆的一刀**（patch 压缩产物）。验收＝真机发一轮、流式回到 DSH UI。

  **M3 接缝实测（2026-10-12，neobot-dsh 仓）**：
  - **客户端发起点**：`node_modules/@deepseek-ai/dsh-api-session-controller/lib/client.js:1725`
    调 `this.remote.session.prompt({...}, signal)`（子代理分支 `:1738` 走
    `remote.subagents.prompt`）。
  - **服务端循环编排**：`node_modules/@deepseek-ai/dsh-agent-loop/lib/index.js`（`runGroup`/barrier 调度）。

  ⛔ **已证伪的接缝（勿重复尝试）**：~~客户端插件拦截 `session.prompt`~~。实测
  `remote` 是 `@deepseek-ai/dsh-client-connection` 提供的**走线 RPC 代理**，
  `prompt` 是发往服务端的 RPC，不是本地可包装的方法 ⇒ 客户端插件无法前置拦截。

  ⇒ **可行接缝 = 服务端**。两条子路径，成本递增：
  - **M3-a（推荐先做）**：把 nth 做成 DSH 的**模型后端**——DSH 循环照跑，但它的
    模型调用指向 nth 网关。nth 由此成为**推理与治理的归属方**（审计/预算/模型路由都在
    nth），DSH 仍管会话/工具循环。
    - ⛔ **本条曾被写错，已两次实测改判（2026-10-12）**：
      - ~~「要在 DSH 里实现一个 `LlmAdapter`，工作量大」~~ ⇒ **证伪**。DSH **自带**
        通用 OpenAI 兼容适配器 `@deepseek-ai/dsh-llm-pi-ai`（fiber `id: llm-pi-ai`，
        内部用 pi-ai 的 `openAICompletionsApi`）。自声明路由只需配置
        `api` / `baseURL` / `models`，落在 settings 段 `llm-pi-ai.providers.<route>`
        （`directoryEntries()` 实测；`dsh-base/cordis.patch.yml:127` 证实该 fiber 存在，
        且注释明写「mounted dormant…直到 `llm-pi-ai:` 段提供 provider profile」）。
        ⇒ **DSH 侧零 bundle 改动，纯配置接入。**
      - ⚠️ **真正的阻塞在 nth 侧**：`/v1/chat/completions` 只取 `last_user_content()`
        （`nt_gateway/mod.rs:1159`）⇒ **system prompt / 对话历史 / `tools` 全被丢弃**。
        接上去会让 DSH 的系统提示词与全部工具静默消失，正是本仓禁止的「假装支持」。
      - ⇒ M3-a 的真实工作量 = **把 nth 的 OpenAI 面做成真的**（透传 system + 全量历史 +
        `tools`/`tool_calls`），而非在 DSH 里写适配器。
  - **M3-b（真把循环给 nth）**：改 `dsh-agent-loop` 服务端 bundle，让整轮交给
    `/v1/turn`（已就绪）。这才是「nth 拥有对话循环」的完全形态，但要 patch 压缩
    bundle ⇒ 按 §6 风险 1，必须独立里程碑 + 升 DSH 回归门。
  - M3-a 与 M3-b **不冲突**：M3-a 先把「nth 当推理/治理脑」跑通并拿到审计数据，
    M3-b 再把「循环所有权」整体搬过去。阶段二摘前端时，M3-b 的接缝会从「改 bundle」
    变成「删 bundle」，风险自然消失。
- **M4：DSH 能力面**。把 workspace/file 能力按 §3 契约暴露给 nth，M3 的回路才能真正
  做到「nth 决策 + DSH 干活」。

---

## 5.5 ⛔ 与《NTH↔DSH 对账台账》的冲突（2026-10-12 用户裁定，先记录再推进）

并发窗口在本目录另有 `NTH-DSH-RECONCILIATION-2026-10-12.md`，其中两条结论与本文
**直接互斥**：

| 对账台账 | 本文 |
|---|---|
| §2.3「**DSH 前端栈（Tauri/React/valtio/TV 体系）不做**。前端归独立产品线」 | M3 要 patch **DSH 前端**接 nth |
| §3「桌面产品线指向 **Lorca**（`/Users/neo/neobot`，Go/AppKit/MyGo，自建 agent loop）」「NTH 与 Lorca 是**方法论同源、代码零依赖**的两条并行线」 | M2/M3 让 **Electron+DSH 前端**由 nth 驱动 |

**裁定（用户，2026-10-12）**：**走 DSH 前端路线**（本文 M1–M4 继续推进）。
⇒ 因此：
1. 本文与对账台账目前**记录相斥**，台账的 §2.3 / §3 需要后续裁决并改写，否则正典自相矛盾；
2. M3 一旦落地，**必须**回头修台账（顺序反了就会出现「代码有了、正典没写」的死记录，R-SCAN-3）；
3. 本仓已有的 `gateway-http` 路由面与对账台账「我方无 HTTP 面」的旧结论也已不符，
   需一并复核。

**不因本文而擅改台账**：那是另一窗口的产出，改它需先对齐，避免并发写同一文件。

---

## 6. 分期策略（用户裁定，2026-10-12）：**先照 DSH 的路径做，成功后再逐步完全自主化**

> 用户原话：「为了实现完整的 ui+前后端完整重构，先按照 dsh 的路径实现，成功后再逐步完全自主化」。

这是对 §5 里程碑的**上位排序原则**，适用于后续每一次改动：

### 阶段一：照 DSH 的路径（跑通优先，UI 不重写）

| 步 | 内容 | 验收 |
|---|---|---|
| M1 ✅ | nth 暴露 `/v1/turn`（整轮对话原语） | 已完成：端到端测试 + 变异取证（`84bbeb1b7`）|
| M2 ✅ | 桌面端加 `nth 驱动` 开关，**默认 DSH、行为逐位不变** | 已完成（`6b70be7`；关时零行为变化已验）|
| M3 ✅ | DSH 前端「发一轮」改道 nth（M3-a 推理桥 + M3-b 整轮委托） | M3-a nth 侧（`26e6ed704`）+ DSH 侧（`227eea4`、`963b473`）；M3-b（`a6712f5` + `c44c968`，14 单测全绿）|
| M4 ✅ | DSH 能力面（workspace/file）按 §3 契约暴露 | nth 侧（`e0e567287`）+ DSH 侧（`524b59e`）+ live（`65aa9d9b2`：双半 E2E + Rust 客户端 live 字节证据）|

> ⏰ **2026-10-13 状态结算**：上表四步全部封顶（此前三行写“待做”已过期）。
> 阶段二路线见 `NTH-DSH-REPLACEMENT-ROADMAP-2026-10-13.md`（R0–R6）；
> 本 §5.5 记的“台账 §2.3/§3 待裁决”中，§2.3 属主已于 10-12 自行改判，
> 剩余见对账台账 2026-10-13 加注（§3.2）。

**阶段一的纪律**：
1. **不重写 UI**。对话表面继续用 DSH 前端（本仓已在用 patch-package 改 DSH，手段成熟）。
2. **每步可回退**，开关默认关；任何一步没验过就不翻默认值。
3. **先跑通再优化**，不为「架构更干净」牺牲「能跑」。

### 阶段二：逐步完全自主化（脱离 DSH 依赖）

阶段一跑通后，按「**依赖倒着摘**」的顺序脱 DSH（每步仍保持可跑）：

1. **摘推理依赖** —— 模型已由 nth `EngineAdapter` 承担，DSH 不再是推理来源（阶段一已达成大半）。
2. **摘能力依赖** —— DSH 的文件/工作区能力被 nth 自有实现接管；DSH 退成可选适配器。
3. **摘前端依赖** —— 对话表面从 DSH 前端迁出（此时 UI 才真正自由，也是「完整 UI 重构」的落点）。
4. **摘 session/持久化** —— 会话与状态由 nth 的 store 单一持有。
5. **收尾** —— DSH 降为**可选插件**（保留其插件生态/市场作为能力包），可插拔、可拔除。

**阶段二的纪律**：
1. **每摘一层，先有 nth 自有实现 + 测试，再切默认**；不允许「先关后补」。
2. 摘掉的每层都要留**等价能力门**，否则「摘掉了」只是「功能没了」。

### 两阶段关系（一句话）

阶段一 = **借 DSH 的壳把 nth 的脑装进去并跑通**；阶段二 = **把壳一层层换成 nth 自己的**。
M1–M4 是壳与脑之间的接线，不是壳本身的替代。

---

## 6. 风险与已知难点（诚实边界）

1. **M3 patch 脆性**：DSH 前端是构建产物，patch-package 是本仓已在用的手段（多次验证），
   但跨版本升级会冲掉补丁。⇒ 每次升 DSH 都要回归 M3，纳入门。
2. **循环语义差异**：DSH 会话循环与 nth `run_local_turn` 的状态/租约/取消语义不同，
   改道时必须对齐「一轮」的定义，否则会出现幽灵轮/双写。
3. **不重造**：协议翻译、引擎、流式都已存在（`nt_http_engine`、`gateway-http`）。
   本设计**只加一个 `/v1/turn` 原语**，不新建第二套 HTTP/循环栈。

---

## 附：与既有文档的关系

- 本文**扩展** `neobot-gateway-design.md` / `N6-3-GATEWAY-BOUNDARY-2026-10-08.md`：
  那两份定义的是「协议翻译网关」；本文定义的是「**谁拥有对话循环**」以及桌面端接缝。
  `/v1/turn` 是那个网关之上的一层，不是重写。