# 9 源用户提交熔炼 — 2026-10-19

> **输入**：9 个裸 URL（user-submitted）。**方法**：URL-only 熔炼（NTS-B10）——零克隆、
> raw 取证（许可主路径 `raw.githubusercontent.com`，非 API）、化为已有优先。
> **同日另两源**：`xerj-org/xerj` → `ABSORPTION-XERJ-2026-10-19.md`；
> `caveman-ai/trim-1` → `ABSORPTION-TRIM1-2026-10-19.md`。
> **证据级声明**：除「raw 直读」与「tree 列表」外，本批全部为 **README 级（PROSE-ONLY，
> 未克隆、未跑其代码）**；每条机制的核实级在矩阵「证据」列标注。元数据抓取时点 2026-10-19。

---

## §1 源清单与许可（raw 直读为准）

| # | 源 | ★ | 语言 | 许可（raw 实测） | 判定 |
|---|---|---|---|---|---|
| 1 | `topoteretes/cognee-rs` | 67 | Rust | MIT OR Apache-2.0（树双证 License-APACHE/MIT；raw `LICENSE-APACHE` 直读 Apache-2.0） | **A** |
| 2 | `CopilotKit/CopilotKit` | 38096 | TypeScript | MIT（raw+API 双证） | B |
| 3 | `zilliztech/deep-searcher` | 8345 | Python | Apache-2.0（raw+API 双证） | C |
| 4 | `NationalSecurityAgency/ghidra` | 90940 | Java | Apache-2.0（raw+API 双证；JDK 25） | B |
| 5 | `zerx-lab/FluxDown` | 4730 | Rust | **AGPL-3.0**（raw 直读）⇒ ⛔ 禁抄码 | C（设计级） |
| 6 | `longbridge/nsh` | 198 | Rust | Apache-2.0（raw `LICENSE-APACHE` 直读；API 报 `NOASSERTION` 系文件名——B10 主路径 raw 胜） | C |
| 7 | `reason-machines/reason-network` | 425 | Rust | MIT OR Apache-2.0（树双证 `LICENSE-MIT`/`LICENSE-APACHE`） | C |
| 8 | `showheyohtaki/motion-prompt` | 414 | JavaScript | MIT（raw+API 双证） | C |
| 9 | `msitarzewski/agency-agents` | 161217 | Shell | MIT（raw+API 双证） | C |

判定语义：**A** 深吸收（同域、有接线价值）；**B** 提名（值得回访/设计参考）；
**C** 普查登记（本批不深挖）。星数仅记录时点值，**不作为吸收优先级信号**（见 §4）。

---

## §2 深熔炼矩阵（四字段：Source pattern | 我方映射节点 | 判定 | 消费者/证据）

### 2.1 topoteretes/cognee-rs — 装置记忆引擎（Rust 版 cognee）

**身份**：on-device AI memory；`remember`/`recall`/`improve`/`forget` 四动词 API；嵌入栈
SQLite + Ladybug(图) + LanceDB(向量)；`recall` 自动路由检索类型；session 作用域记忆
（`--session-id` 瞬态缓存 vs 永久图）；`improve --feedback-alpha` 从反馈强化图；
OTel 全管线 traced；stdout 机器可读时日志走 stderr；单进程写模型（跨进程锁**刻意**出局）。

| Source pattern | 我方映射节点 (file:line) | 判定 | 消费者/证据 |
|---|---|---|---|
| `remember/recall/improve/forget` 四动词 | `neotrix-core/src/bin/experience.rs:125-222`（Absorb/Feedback/AbsorbNode/Query/Prune… 命令枚举）+ 315-339 dispatch | **强化**（动词面同构；我方另有 absorb-node/route/neuron/backfill/stale 更宽） | 体验 KB CLI 演进 |
| OTel 管线可观测性 | `neotrix-core/src/l0_substrate/nt_core_telemetry.rs:90+` + `neotrix-core/Cargo.toml:218-220`（otel 三件 optional） | **强化**（已存在，非空缺） | 遥测面 |
| session 作用域记忆 | `experience absorb` 的 session JSON 直写（`--help` 实测 2026-10-19：stdin 直写 KB、跳过本地中转） | **部分映射/对照**（瞬态面存在但语义不同：无 `--session-id` 查询隔离） | 路线图候选 |
| 单进程写模型（跨进程锁出局，README 明说） | `exp_absorb.rs:750` 注释（二次 `KnowledgeBase::open` 会 flock 造成死锁/阻塞）+ AGENTS.md「并行」节（单 watcher 纪律） | **强化**（两处独立确认同一纪律） | KB 写入路径 |
| stdout 机器可读时日志转 stderr | 既有 MCP stdout 纯净纪律（此前 stealth-browser-mcp 吸收，`nt_mcp_stdio_session`） | **对照** | — |

**判定 A**：记忆域同构确认；唯一增量候选 = session 作用域查询隔离（记为路线图，不在本批动码）。

### 2.2 CopilotKit/CopilotKit — agent-native UI SDK

**身份**：全栈 agentic 应用 SDK（React/Angular/Vue/RN + Slack/Teams）；**生成式 UI** 三型
（Static=AG-UI 协议 / Declarative=A2UI / Open-ended=MCP Apps）；shared state（agent 与 UI
同层读写）；HITL（暂停等待确认）；Rich Threads；“**Automatic Learning**：完成的 thread →
evidence-backed Insights → 经审阅的 Skills，无微调管线”；AG-UI 协议（Google/LangChain/AWS
等采用，`ag-ui-protocol/ag-ui` 独立仓）。

| Source pattern | 我方映射节点 | 判定 | 消费者/证据 |
|---|---|---|---|
| 生成式 UI / shared state / HITL | des-ui 技能主题（会话技能目录：agent-native UI 三性 transparency/state/override/recovery） | **强化**（设计参考；本轮不取码——TS 前端不在取码范围） | des-ui 设计面 |
| thread → reviewed Skills 学习回路 | experience-tree 吸收协议（会话→蒸馏→KB 分支，`experience-tree` 会话技能）+ `experience absorb` | **强化**（外部独立实现对照确认同一回路形态） | 吸收引擎 |
| AG-UI 协议（UI↔agent 线协议） | **无对应物**（我方 ACP/stdio 走 agent 侧；UI 线协议未做） | **对照** | 路线图参考 |

**判定 B**（提名）：设计参考已记录；若将来做 agent 面板/桌面 UI 线协议，回访 AG-UI 三型分层。

### 2.3 zilliztech/deep-searcher — 私有数据 Agentic RAG

**身份**：LLM + 向量库（Milvus/Zilliz）检索→推理→报告；provider 注册表
（`set_provider_config("llm"|"embedding"|"vector_db"|"file_loader", …)`，20+ LLM 后端）；
`offline_loading` / `online_query` 两段分离。

| Source pattern | 我方映射节点 (file:line) | 判定 | 消费者/证据 |
|---|---|---|---|
| provider 注册表（配置注入式后端切换） | `neotrix-core/src/l2_perception/nt_routing/mod.rs:33`（provider 字段的引擎路由） | **对照**（我方走引擎路由，非字符串注册表） | — |
| 向量检索 | `neotrix-core/src/l2_perception/nt_core_vector_store/`（内嵌 e8/VSA）vs Milvus 外部服务 | **对照**（内嵌 vs 外接） | — |
| 文件装载面 | `nt_file_ability`（doc-parse 技能枢纽） | **对照** | — |

**判定 C**：登记 + 观测；无接线动作。

### 2.4 NationalSecurityAgency/ghidra — SRE 框架

**身份**：NSA 出品的软件逆向工程框架；反汇编/汇编/反编译/绘图/脚本；多指令集多格式；
交互 + **headless 自动化**双模式；Java/Python 扩展与脚本；GhidraDev 插件。JDK 25。

| Source pattern | 我方映射节点 (file:line) | 判定 | 消费者/证据 |
|---|---|---|---|
| 反汇编/反编译后端 | `neotrix-core/src/l3_embodiment/nt_shield/binary_analyzer.rs`（节表+导入级静态分析，消费方 `nt_reabin.rs`/`nt_neocode.rs`）——出处 `rsi_exam.rs:1557` 注释（2026-10-12/14 审计更正） | **对照 + 路线图**（headless Ghidra 可作 REA 外部引擎候选；**未接**，无适配器） | REA 面 |
| 扩展/脚本生态（插件化分析能力） | **无对应物**（我方 binary_analyzer 为固定管道） | **对照** | — |

**判定 B**：见 §4 数字陷阱——9 万星毋作优先级信号。

### 2.5 zerx-lab/FluxDown — 多协议下载管理器（AGPL，设计级）

**身份**：Rust+Tokio 下载引擎；HTTP/FTP/BitTorrent/eD2K/HLS/DASH；多客户端（GPUI 桌面、
Kotlin/SwiftUI 移动、React Web、CLI、NAS）；浏览器扩展；**内嵌 MCP**（12 工具，stateless
Streamable HTTP，同端口 `/mcp`，bearer 与 REST 管理 API 共权）；aria2 兼容 JSON-RPC 层；
RSS/webhook 自动化；`main`=开发 / `stable`=发布。

| Source pattern（只读设计，⛔ 禁抄 AGPL 码） | 我方映射节点 (file:line) | 判定 | 消费者/证据 |
|---|---|---|---|
| 单进程内嵌多协议面（REST/aria2/MCP 同宿主同端口） | `neotrix-core/src/bin/nt_crystal_serve.rs`（OpenAI 兼容面）+ `neotrix-core/src/l1_action/nt_act/plugins/mcp_protocol/protocol.rs:113`（内嵌 MCP） | **强化**（同构确认：均为进程内多协议宿主，无独立 MCP 进程） | MCP 面 |
| 单引擎写者纪律（一个数据目录仅一个引擎写） | AGENTS.md「并行」节 + `exp_absorb.rs:750`（flock） | **强化** | 写路径纪律 |
| 兼容层策略（aria2 生态兼容） | `nt_crystal_serve` 的 OpenAI 兼容层 | **对照**（同策略不同生态） | — |
| engine/agent/daemon 三角（daemon 拥数据 / agent 拥集成） | **无对应物**（我方为单二进制 + CLI/TUI 形态） | **对照** | — |

**判定 C（设计级）**：AGPL ⇒ 禁抄码；设计引用已记录于本表。

### 2.6 longbridge/nsh — 原生 UI 引擎（Rust+TSX）

**身份**：跨平台原生渲染引擎（UIKit/Android View/AppKit/Win32/GTK4/GPUI/HTML 各自原生）；
TSX 运行时可加载**签名包**插件（宿主控制沙箱能力）；AI 生成界面（TSX+Tailwind+生成式
.d.ts + **model-readable docs`llms.txt`**）；热更新、headless tracing。

| Source pattern | 我方映射节点 | 判定 | 消费者/证据 |
|---|---|---|---|
| `llms.txt` 模型可读文档 | **无对应物**（根目录 `find` 零命中，2026-10-19 核实） | **路线图**（与 xerj 同缺——两独立源同指，值得排期） | 仓库可读性 |
| 签名插件包 + 宿主沙箱 | **无对应物** | **对照** | — |
| 一引擎多平台原生渲染 | des-ui 平台面（Tauri/Web 为主，无移动原生面） | **对照** | — |

**判定 C**。

### 2.7 reason-machines/reason-network — 团队 agent 会话网络（P2P）

**身份**：每机一个守护进程；**跨团队成员可见彼此 coding agent 会话**（谁/仓/分支/忙闲）；
MCP 工具 `list_team`/`send_message`/`ask_user`/`check_inbox`；消息 mid-session 直达
（Claude Code/Codex/opencode 等 hooks），离线排队；iroh p2p + relay（只走密文）；
**`ask_user` 认证式签核**——「回答以**你本人**身份回来，不是一个任何人可发的消息」。
（前身 tincan。）

| Source pattern | 我方映射节点 | 判定 | 消费者/证据 |
|---|---|---|---|
| ask_user 认证式签核（人授权动作的不可伪造回执） | NT-GOVERNANCE 治理域（steward 技能：行为护栏）+ 收工义务纪律 | **对照**（理念同域：授权动作须留痕；无协议化实现） | 治理面 |
| 跨窗/跨机会话可见性（谁在改什么） | AGENTS.md「文件归属约定」+「同文件不要两个窗口并行改」+ 收工义务（问题面相同：**共享工作树下的归属可见性**） | **对照**（无对应物；本项目痛点同域——若多窗协议化，回访） | 协作纪律 |
| MCP 四工具注入十个 agent 运行时 | `neotrix-core/src/l1_action/nt_act/plugins/mcp_protocol`（我方 MCP 面） | **对照** | — |

**判定 C**（同域痛点记录，无本批动作）。

### 2.8 showheyohtaki/motion-prompt — 命名库 + agent 技能

**身份**：120 个「动作/镜头/UI/着陆页/照片」**具名要素**（每名配动态样例+一行释义+提问
示例）；静态数据 API（`catalog.json`/tsv/单元素 txt/kit js）；多源回落链
（github.io → raw.githubusercontent）；本地缓存 TTL 6h + env 覆盖（`MOTION_PROMPT_BASE` 等）；
`pick` 仅开 **127.0.0.1** 监听接收画廊选择；要素=纯时间函数（无时钟/随机 ⇒ 可重放可逐帧）；
「**知道名字，才指挥得动 AI**」；`npx skills add` 多 agent 安装。

| Source pattern | 我方映射节点 (file:line) | 判定 | 消费者/证据 |
|---|---|---|---|
| 多源回落 + TTL 缓存 + env 覆盖的静态数据源 | experience 按需加载模式（KB `route` 检索 + 技能按需读） | **对照** | — |
| loopback-only 监听面 | `nt_crystal_serve.rs:2197`（`127.0.0.1` 硬编码） | **强化**（两处独立确认同一纪律） | 安全面 |
| 纯函数要素（可重放/确定性） | 确定性纪律（R-P16 重读、复跑取证等） | **对照** | — |
| 命名即能力（共享词汇库） | des/PPT 设计技能的术语面（如 design-language 技能） | **对照** | 设计面 |

**判定 C**。

### 2.9 msitarzewski/agency-agents — agent 人格库 + 多工具安装器

**身份**：全职能 agent persona 库（engineering/design/marketing/security/healthcare/…
divisions）；`convert.sh`+`install.sh`（上游仓 scripts 目录）一源转换到 **14 种** agent 工具格式
（claude-code/cursor/codex/gemini-cli/opencode/…）；runbooks/rosters 团队编成
（`strategy/runbooks.json` 按 slug 组队）；⚠️ 明示 **OpenCode 运行时只注册 ~119 agents、其余
静默丢弃（上游 bug）**，安装器超限警告；配套原生 App 分发。

| Source pattern | 我方映射节点 | 判定 | 消费者/证据 |
|---|---|---|---|
| 一源多工具转换（persona→14 工具格式） | `plugins/skills/`（本仓技能：external-absorption、design、dev-tools…）+ 会话技能目录（全局 `.claude/skills`） | **对照**（我方技能为库内单源，未做多工具转换器） | 技能分发面 |
| roster/runbook 团队编成 | 会话子代理清单（debug/explore/general/nt-core/review，运行时挂载） | **对照** | — |
| 上限容量告警（超 119 静默丢弃 → 安装器显式警告） | **无对应物**（我方技能数未近上限） | **对照** | — |

**判定 C**。⚠️ 16.1 万星（2025-10 创建）异常于内容体量——**数字陷阱**，勿照抄为技术信号。

---

## §3 判定统计

| 判定 | 数量 | 源 |
|---|---|---|
| **A** 深吸收 | 1 | cognee-rs（同域确认 + 1 路线图候选） |
| **B** 提名 | 2 | CopilotKit、ghidra |
| **C** 普查登记 | 6 | deep-searcher、FluxDown（AGPL 设计级）、nsh、reason-network、motion-prompt、agency-agents |

矩阵动作合计：强化 ×8、对照 ×16、路线图 ×3（session 记忆隔离 / llms.txt / headless Ghidra 适配）。
**本批零取码**（xerj/trim-1 专文除外）；无 `Cargo.toml`/源码改动。

## §4 边界声明（记录真伪）

1. **证据级**：全部机制描述为 README 级（PROSE-ONLY）。CODE 级证据仅：raw LICENSE 直读、
   API 元数据、tree 顶层列表（2026-10-19 抓取）。**未克隆、未运行、未验证自报数字**
   （如 FluxDown「快」、deep-searcher「accurate」——不可复现则不可采信）。
2. **采样**：README 采用 raw 默认分支；多 README 语言版只读英文主版。
3. **许可双路径**：raw 直读为裁决主路径；`nsh` API 报 `NOASSERTION` 而 raw 为 Apache-2.0
   ——**再次实证 API 识别会被文件名骗过**（对齐 B10：许可核实主路径 = raw）。
4. **数字陷阱**：agency-agents 161k★ / ghidra 90.9k★ 均为**历史与机构信号**，与本仓技术
   含量/吸收优先级无因果关系；引用时须带此声明。
5. **AGPL 例外**：FluxDown 全仓禁抄码（含其 `native/api/src/mcp.rs` 等「设计再实现」判定易
   混淆处——**描设计可以，抄结构亦须重写**）。

## §5 落账

- **repos.csv（2026-10-19 更正）**：本批 6 源此前**均未登记**（无截断计数为 0；亦不在 trendshift 榜，
  故全榜 census 不会带入——原「随 census 追加」表述**有误**，此处书面更正、不删旧判）；
  **已于 2026-10-19 二次补录 7 行**（6 源 + `trim-1`，`user-submitted` 行、二进制追加）。3 条此前已有
  （`ghidra` L644 / `agency-agents` L356 / `reason-network` census 段）。
- **LICENSES.md**：追加 9 行 + `trim-1`（见文末同批追加段）。
- **KB（nodes）**：9 条 `repository` 节点已并入 2026-10-19 合并批写入
  （payload `/tmp/nodes_all_2026-10-19.json`；批收据 `smelt_node_1792376899_12`，written=12）。
- **本文档**：`docs/architecture/absorption/ABSORPTION-USER-BATCH-9-2026-10-19.md`。

---

## §6 后续进展（2026-10-19 21:25 复核 · 状态更新，非原判更正）

> 本档写于 10:37（`222880afd`）；下列进展在其后，原判保留。

- **`llms.txt`（§矩阵 L116 行）→ ✅ 已完成**：`464da8c69`（11:11）T7 立根 `llms.txt`（写档后 34 分钟）。
- ⇒ 本批「路线图 ×3」复核后 **3→2**：session 记忆隔离（`--session-id` 查询隔离候选，未排期）/ headless Ghidra 适配（REA 外部引擎候选，未接）。
