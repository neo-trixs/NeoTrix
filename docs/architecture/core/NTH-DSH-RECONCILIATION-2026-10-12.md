# NTH ↔ DSH 对账台账（2026-10-12）

> ⏰ **2026-10-12 已对齐**：主人裁定「阶段一沿用 DSH 前端」，据此推翻 §2.3、
> 加注 §3.1 / §4.2 / §1#7 / §5 / §6(U1,U4)。配套正典：`NTH-DSH-INVERSION-2026-10-12.md`。
> **未被推翻者**：Lorca 零依赖（本表已证）、§4.3「无冻结契约」。

> **定位**：NTH 设计的**完备性对账单**，不是新架构。回答两个被反复问的问题：
> ① DSH 有、NTH 没有什么？② 「完美重现 DSH」成立吗？
>
> **指针守恒**：本文件只存**判据 + 状态 + 出处指针**，不抄规格正文。DSH 原文在
> `.worktrees/evo/apps/neobot-desktop/frontend/docs/specs/`（⚠️ 该副本随 Tauri 退役已不在主工作树
> `apps/`，仅存于 worktree 检出与 git 历史 `d006aff7d^`；复现须 `git worktree` 或 `git show`）。
>
> **状态词表**（四值，禁含糊）：
> - **已实现** —— 本仓有对应机制，且有门或变异测试钉住。
> - **刻意不同** —— 设计立场不同，理由已写在 NTH §4/§5。
> - **显式不做** —— 本轮补记的决策：确认不做，并写明后果。
> - **未验证** —— 缺证据（rea「缺覆盖 = unknown 而非 absent」），**不得**写成「没有」。

## §1 DSH 11 规格 ↔ NTH 对位表

| # | DSH 规格（本地副本） | 核心判据 | 对位物 | 状态 |
|---|---|---|---|---|
| 1 | `devlopment.md`（通用协议） | SSOT / 零中间层 / 激进重构 / 声明式副作用 / **IPC 白名单 + Origin 入口一次性校验** / **前置拦截** / 双端校验 / 谁执行谁提示 | 「前置拦截」= 插件 `input_schema` 在 **spawn 前**拦截（提交 `ac97fdc8e`）；「双端校验」本仓做得更严：`nt_panel.rs` 明写前端校验只护界面、**授权判定必须在库里**；声明式副作用 ≈ NTH E4 **刻意不做**（loop 是命令式单点） | 部分已实现 · 其余**刻意不同** |
| 2 | `plugin.host.md`（宿主架构） | 四原则 / 装配总线 `apply.ts` / `config/runtime.ts` 宿主绑定 SSOT / storage 纯驱动 / service 唯一可读写 / RESTful 路由形态 | 装配总线 → `nt_dispatch_spine` + `nt_contract_registry` ✓；storage 纯驱动 → `nt_store` ✓；**目录分层 = 刻意不同**（单 crate）；**`config/runtime.ts` 宿主绑定单例 → 无对应物**（我方插件是子进程，不是进程内模块，无「宿主实例」可绑） | 已实现 + 刻意不同 |
| 3 | `plugin.host.service.md`（服务层） | 三铁律：单一导出 / **动词白名单** / 签名无 `ctx`+`host`；四角色：持久化 / 长任务 / 领域编排 / 只读推演 | 动词白名单 = **不可判定**（Rust trait 无静态成员枚举，recon §6.6 已判不适用）；**「不暴露无消费者的方法」→ `registered_never_invoked` + `CapabilityAudit` 已实现 ✓**；**四角色分类 → 无对应物且此前未声明** | 刻意不做（动词）· 已实现（零消费者纪律）· **四角色未验证** |
| 4 | `plugin.baisc.md`（常量归属 + 退级阶梯） | 常量四级归属（1 消费方内联 / 同侧多消费方进 constants / 跨侧进 shared / 0 消费方删除）；退级四级阶梯（官方 API → 壳补丁 → DOM 补丁 → **功能禁用且日志告警**） | 常量归属：本仓无成文规则（`check-naming.sh` 是 advisory 且 **PASS ≠ 合规**）⇒ 空缺；退级阶梯：本仓有 capability gate 概念与「装载失败不杀 run」，但**未声明对位四级阶梯** ⇒ 空缺 | **两条都未对位** |
| 5 | `plugin.client.md`（前端插件架构） | 5 原则 + 12 目录决策树 + 封闭原型表（Store/Query-Action/Feature） | 旧 Tauri 前端曾对位，**随 `d006aff7d` 退役**；现行 Lorca 前端（Go/AppKit/MyGo）与本仓零对位；本仓不做「插件自带前端代码」这件事 | **显式不做**（本轮补记） |
| 6 | `plugin.client.panel.md`（`definePanel`） | 面板唯一入口 / 承载映射（`sidebar.panellist` + `main` 槽）/ 禁轮询握手 / 图标必须消费 `{size,active}` | **无对应物，且此前既无实现也无「不做」声明**。⚠️ **同名陷阱**：本仓 `nt_panel.rs` 是「决策面板 = 应答契约」，与 DSH 的「UI 面板」**不是同一物**，禁止互引 | **显式不做**（本轮补记） |
| 7 | `plugin.test.md`（插件测试） | L1/L2/C/L3 四层 / 宿主鉴权（token→Cookie，303）/ **连续 5 次零 Flake** / 错误语义红线（禁静默跳过、禁弱化断言）/ 隔离红线（禁写真实 `~/.dsh`、禁杀用户进程） | 变异测试（= D7 核心判据）已实现 ✓；隔离走 `NEOBOT_DATA_DIR` 指向 tmp ✓；pre-commit 命名门 ✓；**「5 次零 Flake」准入门本仓无**；~~鉴权通道不适用（我方无 HTTP 面）~~ ⛔ **本行前提已过时**：`gateway-http`(axum) 路由面已就绪（`nt_gateway/mod.rs`；`/v1/turn` 见提交 `84bbeb1b7`）⇒ 鉴权通道是否需要改判为**未验证**（待 §4.3 的「NTH 对外面契约 v1」落地后重判） | 部分已实现 · **5×Flake 门空缺** · 鉴权通道**前提失效·待重判** |
| 8 | `testing.md`（评审协议） | D1 断言验真实契约 / D2 用例真会执行 / D3 假绿 / D4 异步 Mock / D5 隔离确定性 / D6 边界错误 / **D7 变异验证** / D8 命名分层；Blocker/Major/Minor/Nit 分级 | D1/D2/D3/D5/D7 有等价物且更强（`RUST-STANDARDS.md §17.11` 取证粒度 + 12 档 `LESSONS-*` + `review` agent D1–D51）；D4 不适用（无前端异步）；D8 ≈ `check-naming.sh`（advisory，已知无约束力） | **已对位（更强）**，此前无对位表 |
| 9 | `desktop.baisc.md`（桌面壳规范） | Tauri2+React19 / 端口与数据隔离（debug 独立端口与数据目录）/ 宿主依赖边界（禁静态引用官方包）/ 前端编码规范 / `Result<_, String>` 错误码大写前缀 / Windows 进程树处置 | 「禁静态引用外部运行时包」与本仓「零外部工具链 / 熔炼为已有」同向 ✓；错误码前缀 ≈ `nt_error` 体系（**未逐条核**）；**端口与数据隔离 → 未验证**；前端编码规范随 Tauri 退役失效 | 部分已实现 · 部分**未验证** · 前端部分失效 |
| 10 | `desktop.test.md`（L3 桌面车道） | L3 只许验 Tauri 原生产物（OS 窗口句柄 / 窗口几何 / Tauri IPC）；Windows CI 必过门 | **随 Tauri 退役整体失效**。Lorca 侧有新的等价物（`go test ./desktop/` + 真机走一遍，记于其 `NEOBOT-EVOLUTION.md` P0-1），但**不在本仓** | **失效（显式记录）** |
| 11 | `upstram.sync.md`（上游同步） | 范围（纳入/排除）/ 判定（需汇报 vs 直接归档）/ 5 步流程 / 汇报模板 / **基线与状态登记表** | 本仓 `NTS-B10`（B10.1 URL-only 入参 / B10.2 熔炼化为已有 / B10.3 前置门降级为分流 / **B10.4 记录真伪是唯一硬停**）+ 各批次吸收记录 ⇒ 框架级规则**实质强于**插件级跟随流程 | **已对位（更强）**，此前无对位表 |

**统计**：已实现/已对位 6 · 刻意不同 3 · 显式不做 2 · 失效 1 · 未验证/空缺 4（空缺项见 §6）。

## §2 本轮补记的「显式不做」声明（A4 沉默缺口转显式）

按 NTH-A4「缺覆盖 = unknown ≠ absence」，以下三条此前是**沉默的 gap**（既没实现也没说不做），本轮定性：

1. **插件宿主扩展面 `events/` + `prompts/` + `routes/` 不做**。
   后果：插件只能是「声明式 manifest + 子进程调用」，**不能**挂宿主生命周期事件、**不能**注入系统提示词段、**不能**开 HTTP 路由面。宿主侧的前置拦截只有 builtin policy gate 一处。
2. **插件前端面（`definePanel` / 面板槽 / `plugin.client` 目录体系）不做**。
   后果：本仓插件**不带 UI**；任何面板类需求只能在宿主内部实现（`nt_panel` 的决策面板 ≠ UI 面板）。
3. ~~**DSH 前端栈（Tauri/React/valtio/TV 体系）不做**。前端归独立产品线（§3）。~~
   ⛔ **本条已于 2026-10-12 被主人裁定推翻并改判**（此前为「显式不做」）：
   **阶段一沿用 DSH 前端**（`neobot-dsh` 仓的 Electron + DSH Web Frontend），把 nth 的脑装进去并跑通；
   **阶段二**再把壳换成 nth 自己的（依赖倒着摘：推理→能力→前端→session）。
   - 出处：`NTH-DSH-INVERSION-2026-10-12.md` §2/§6（两阶段策略，主人裁定「先照 DSH 的路径实现，成功后再逐步完全自主化」）；桌面端接线证据见该文 §1（`src/main/index.ts:3428` 整装 DSH 前端）。
   - 旧裁定「前端归独立产品线（Lorca）」本身**未被推翻**，改的是**「本仓阶段一是否沿用 DSH 前端」**；§3 的关系定性随之加注（见 §3.1）。

> 这三条是**决策**，不是遗漏。若将来需求变化，须先改本文件再改代码 —— 顺序反了就会出现「代码有了、正典没写」的死记录（R-SCAN-3）。
> ⏰ 2026-10-12 已按此纪律执行一次：§2.3 先改判，代码（M1/M2）随后落地。

## §3 NTH ↔ Lorca 关系定性（新增正典）

| 事实 | 取证 |
|---|---|
| 本仓 Tauri 前端与 `neobot/` 设计根已退役，产品线指向独立仓 | `d006aff7d`（2026-10-10）「退役 Tauri 旧码，产品线切 Go 版（/Users/neo/neobot）」；主工作树 `apps/` 现为空目录 |
| 那个仓叫 **Lorca**，自带 Rust CLI + 自有 agent loop + relay + AppKit/MyGo UI + 移动端 | `/Users/neo/neobot/ARCHITECTURE.md` §1/§Three processes |
| **Lorca 不消费 NTH** | `ARCHITECTURE.md`/`NEOBOT-CODEMAP.md`/`README.md`/`AGENTS.md` 四文档对 `neotrix` **零命中**；其 `Cargo.toml` 与 `crates/agent/Cargo.toml` 无本仓 path 依赖；`crates/agent/src/agent_loop.rs` 是自建 agent loop |
| **但方法论同源** | 其 `NEOBOT-EVOLUTION.md` 开篇：「两条对齐线：**neotrix 进化之路**（实证吸收/熔炼为已有/能力节点/反假绿）」 |

**定性**：NTH 与 Lorca 是 **「方法论同源、代码零依赖」的两条并行线**，不是同一产品的前后端，也不是迁移关系。

### §3.1 加注：第三条线的存在（2026-10-12，主人裁定后）

上表的取证（`/Users/neo/neobot` 零命中本仓）**仍然成立且未被推翻**——Lorca 确实不消费本仓能力。
改判的是**本仓自己这一侧**：主人裁定「阶段一沿用 DSH 前端」，于是桌面上出现**第三条线**：

| 线 | 位置 | 定位 |
|---|---|---|
| NTH | 本仓 `crates/neotrix-neobot` | 自主 agent 架构（脑）|
| Lorca | `/Users/neo/neobot`（Go/AppKit/MyGo）| 独立桌面产品线，自建 agent loop，**不消费 NTH** |
| **DSH 线** | `~/Downloads/neobot-dsh`（Electron + DSH Web Frontend）| **阶段一**：借 DSH 的壳装 NTH 的脑；**阶段二**：壳换成 NTH 自己的 |

⇒ 三者关系：**方法论同源；代码上 NTH↔Lorca 零依赖（本表已证）；NTH↔DSH 线由
`gateway-http` 的 wire 面单向相连**（DSH → NTH，阶段一）。DSH 线与 Lorca 线
**无依赖、也无承诺**——是两条各自演化的桌面路径，不是同一产品的前后端。
出处：`NTH-DSH-INVERSION-2026-10-12.md`（M1 `/v1/turn` 已就绪；M2 桌面开关默认关）。

- NTH 正典的**责任边界** = 本仓 `neotrix-core` + `crates/neotrix-neobot`（Rust 宿主面）。
- Lorca 的运行时/UI 正典归 Go 仓自己的 `ARCHITECTURE.md` 管；本仓对它的唯一义务是**方法论纪律**（实证吸收、熔炼为已有、反假绿、capability gate）。
- ⛔ **连带发现（死前提，待属主修正）**：`NEOBOT-RUNTIME-ARCH-2026-10-10.md` §5 给出的不抄 lorca 实现之理由是「它的三进程模型与我方**单体 Tauri 结构**不同」—— Tauri 同日已退役 ⇒ 该前提**已失效**，正确理由应为「与我方 Rust 宿主 + 独立产品线的结构不同」。按 R-SCAN-3 登记，**本轮不改他人文档**。

## §4 接缝正典（谁的层谁写）

1. **本仓对外唯一能力出口** = `crates/neotrix-neobot` 的 crate API（`lib.rs` 导出面）+ `bin/neobot` CLI。任何 UI（Tauri 旧树 / AppKit / Go / Web）消费本仓能力，必须经此二者之一；⛔ 不得直连 SQLite、不得直读 `data_dir` 文件。
2. **当前接缝 = 无，且是显式的无**。没有 wire 契约：⛔ 无 IPC schema、⛔ 无 WS 协议、⛔ 无版本协商。旧 Tauri 树的 `ipc.ts` 单出口对应物已随 `d006aff7d` 退役；Lorca 用的是**它自己 CLI** 的 localhost WS，与本仓无关联。
   ⏰ **2026-10-12 加注（阶段一，非推翻本条）**：`gateway-http`(axum) 已提供本仓对外的
   HTTP/SSE 面（`/health`、`/v1/chat/completions`、`/v1/turn` 等，见 `nt_gateway/mod.rs`），
   供 DSH 线**单向消费**。但它**不构成**本条所说的「对外稳定契约」——版本协商、schema
   冻结与迁移策略均未写 ⇒ 仍按 §4.3 处理：**§4.3 的「NTH 对外面契约 v1」仍未写**。
   （`U4` 随之部分消解：已有可用 wire 面，缺的是「冻结为契约」这一步。）
3. **NTH-L4 HOST 的承诺边界** = 只对「本仓内的表面注册与宿主绑定」负责；**不承诺**为任何外部前端提供稳定 UI 契约。若将来要把 NTH 暴露给外部前端，须先在本文件补一节「**NTH 对外面契约 v1**」（schema + 版本号 + 迁移策略），未补之前一律按「无接缝」处理。 ⏰ 2026-10-12：`gateway-http` 的 wire 面已可供消费，但**仍按「无稳定契约」处理**——「可用的面」≠「冻结的契约」，缺版本号/schema/迁移策略（见 §4.2 加注、§6 U4）。
4. **词汇冲突消解**：`nt_assembly_audit` 审计的是**能力 / 契约 / 渠道**四维，**不是** UI 组件装配。旧 `NEOBOT-HOST-FRAMEWORK-2026-10-09.md` 的「三层装配」属前端域且随 Tauri 退役 —— 两者**不得混称**，本仓现存「装配」一词只指 `AssemblyAudit`。

## §5 取源与证据等级（rea 自评）

| 断言 | 权威 | 强度说明 |
|---|---|---|
| DSH 11 规格的判据与约束 | `shipped-artifact`（本地 vendored 副本原文） | 8 份取全文（`devlopment`/`plugin.host`/`plugin.host.service`/`plugin.client`/`plugin.client.panel`/`plugin.baisc`/`desktop.baisc`/`testing`）；3 份取关键段（`plugin.test` §1–3/5–8、`desktop.test` §1–7、`upstram.sync` §1–2/§5.1） |
| NTH 五公理与四阶段已落地 | `shipped-artifact`（本仓代码 + 提交） | 提交 `bdc44c817` / `06a91ef63` / `e32815815`；干净检出 `@06a91ef63` 全绿（neobot 771/0、core 13259/0） |
| NTH 与 Lorca 代码零依赖 | `shipped-artifact`，**但为文档与清单层面的零命中** | 未穷尽 Lorca 全仓调用图、未读其实现 ⇒ 按 R-GRAN 记为 **unknown-bounded**，不是「已证明不存在任何交互」 |
| 「不能完美重现 DSH」 | 设计立场（文档原文）+ 覆盖面事实（§1 逐条） | **verified** |
| NTH 文档未入 `docs/architecture/README.md` 索引 | 本轮实测 `rg -c NTH-ARCHITECTURE README.md` = 0 | 指针守恒缺口，**10:52 已补**（本次自查时发现当时只写了未做，已改正） |
| 阶段一沿用 DSH 前端（推翻 §2.3 旧裁定） | **主人裁定**（2026-10-12）| 决策事实，非技术断言；配套设计见 `NTH-DSH-INVERSION-2026-10-12.md` |
| `gateway-http` 路由面已就绪 | `shipped-artifact`（代码 + 提交）| `nt_gateway/mod.rs`；`/v1/turn` 见 `84bbeb1b7`，端到端测试 + 变异取证 |
| 桌面端 DSH 前端整装接线 | `shipped-artifact`（代码定位）| `~/Downloads/neobot-dsh` `src/main/index.ts:3428` `openHarness(snapshot.url)` |
| DSH「客户端拦截 `session.prompt`」不可行 | `shipped-artifact`（实测定位）| `remote` 是 `dsh-client-connection` 的走线 RPC 代理，`prompt` 非本地可包装方法 ⇒ **已证伪**，勿重复尝试 |

## §6 剩余 unknown 与后续动作

| id | 缺口 | 状态 | 归属 |
|---|---|---|---|
| U1 | Lorca 是否**将来**要消费本仓能力（接缝需求是否存在） | 主人已裁决**当前阶段走 DSH 前端线**（2026-10-12）⇒ 本阶段**无** Lorca 接缝需求；「将来」仍开放 | 主人 / Go 仓窗口 |
| U2 | 「连续 5 次零 Flake」准入（DSH `plugin.test` §3.3 + `testing.md` §4 门禁 1） | 本仓无此门 | 待排期 |
| U3 | 常量归属四级 + 退级阶梯（`plugin.baisc` 对位空缺） | 本仓无成文规则 | 待排期 |
| U4 | 「NTH 对外面契约 v1」何时写、谁写 | **部分消解**：`gateway-http` 已提供可用 wire 面（`/health` `/v1/chat/completions` `/v1/turn`），缺「冻结为契约」这一步 | 需求出现时（阻塞条件见 §4.3）|
| U5 | `desktop.baisc` 的端口/数据隔离纪律本仓是否已有等价物 | 未验证 | 取证后可补本表 |

## §7 相关指针

- NTH 正典：`NTH-ARCHITECTURE-2026-10-11.md`（五公理 / 四阶段 / §3.5 实施勘误）
- 逆向原始笔记：`../../docs/notes/rea-dogfood-neobot-recon-2026-10-11.md`（gitignored，仅磁盘；§5 自述只深读 2 份规格）
- lorca 运行时吸收：`NEOBOT-RUNTIME-ARCH-2026-10-10.md`（⚠️ §5 死前提见 §3）
- 阶段二路线：`NTH-DSH-REPLACEMENT-ROADMAP-2026-10-13.md`（R0–R6；M1–M4 已封顶）

## §8 加注：2026-10-13 主人裁决（阶段二壳方向；属主复核前本节为准）

1. **M1–M4 封顶确认**：`NTH-DSH-INVERSION` §6 表已结算（`84bbeb1b7/6b70be7/26e6ed704/
   227eea4/a6712f5/c44c968/e0e567287/524b59e/65aa9d9b2`）；§5.5 的“待裁决”中
   M 部分关闭，剩本节两条。
2. **§2.2（插件不带 UI）被 supersede**：主人裁定重写进自有市场，插件经
   `NtDesktopAppManifest.plugin_surfaces`（D-b 已实现、待验证）声明渲染面；
   终态一套 manifest / 一套安装器 / 一个市场 / 零 cordis。
   原文保留，效力止于 2026-10-13。
3. **§2.1（events 不做）待属主复核**：`nt_desktop_shell::NtEventRegistry` 已在代码侧
   存在（含单测与生产接线），与本条字面冲突；**本轮不断言谁对**，记为待复核，
   复核前新代码不得再依赖 events 注册新行为。
4. **壳方向**：统一 UI 架构 = `nt-desktop` manifest/surface 体系（已定）；
   运行时推荐 Tauri（D1，待正式拍板）；Lorca 线关系不变（§3 仍有效，零依赖）；
   DSH 线走 R0–R6 替换路线，legacy 只做 P3 过渡短桥。
- 退役提交：`d006aff7d`（Tauri 前端与设计根删除，产品线指向 `/Users/neo/neobot`）
