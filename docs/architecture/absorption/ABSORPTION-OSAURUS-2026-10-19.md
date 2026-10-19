# ABSORPTION-OSAURUS-2026-10-19

> NTS-B10 URL-only 熔炼 · **化为已有** · **未克隆**（取件走 raw.githubusercontent.com + api.github.com contents）。
> 取证：`README.md` 全文（raw，28,837B）、`LICENSE` 全文（raw）、`SHARED_CONFIGURATION_GUIDE.md`（上游仓 docs 目录）全文（raw）、
> `docs/` 目录清单（API contents）、仓库信号（API + shields 双源）。
> 落地：`crates/neotrix-neobot/src/nt_provider.rs` PRESETS 新增 `osaurus`（本窗；bin 帮助与 unknown 文案同步、配 `osaurus_preset_present` 测试钉）。提交见 git log。

## §0 信号

| 项 | 值 |
|---|---|
| 源 | `osaurus-ai/osaurus`（osaurus.ai，"Own your AI"） |
| 许可 | **MIT**（raw `LICENSE` 实测首行：`MIT License` / `Copyright (c) 2026 Osaurus, Inc.`） |
| 规模/活跃 | ★ **8055**（API `stargazers_count=8055` / shields `8.1k` 双源一致，2026-10-19 实测）；`pushed_at` 2026-10-19T02:13Z（当日活跃）；未归档 |
| 语言/平台 | Swift（README 自述 "Built purely in Swift"；Xcode 16+ 工作区）；macOS 15.5+ / Apple Silicon（Linux VM 沙箱需 macOS 26+） |
| 定位 | macOS 原生 AI **harness**："模型可换，harness 沉淀"——agents / memory / tools / identity 全在本机。与 neobot（`neotrix-neobot` 自述 "local-first personal agent app core"）同一叙事位 |
| 关键件（本轮核实） | 三协议本机服务 `127.0.0.1:1337`（OpenAI `/v1/chat/completions` · Anthropic `/anthropic/v1/messages` · Ollama `/api/chat`；严格 OpenAI 语义=client 执行 tool_calls）· 发现文件 `~/.osaurus/runtime/<instanceId>/configuration.json` · stdio MCP 桥 `osaurus mcp` · agents+sandbox（Linux VM via Apple Containerization / 退回 Seatbelt）· privacy filter（fail-closed 云前脱敏）· identity（secp256k1）/relay/E2E secure channel · subagents（**单驻留交接**）· browser use · image gen · skills／methods · schedules/watchers · voice · App Intents · telemetry（Aptabase opt-in / Sentry opt-out / 源构建静默）· 发行（brew cask + 双 DMG + HF 托管） |
| 自述边界 | Linux VM 需 macOS 26+；隐私分类器依赖本地 MLX 模型（~2.8GB）；遥测需自配 key，源构建默认 no-op |

## §1 熔炼映射

| # | Pattern（机制） | neobot 节点 | 判定 |
|---|---|---|---|
| 1 | **本机 OpenAI 兼容服务器（127.0.0.1:1337/v1）**：本机模型以标准协议暴露，任何 OpenAI 客户端即插 | `nt_provider::PRESETS` 早有本地无钥家族（`ollama` 11434 / `lmstudio` 1234 皆 `("", "")`）——同一原语 | **强化 · 落地**（新增 `("osaurus", "http://127.0.0.1:1337/v1", "", "")`；`neobot provider preset osaurus` 一键下沉 → 同一 provider store → `run --provider` 与桌面设置面消费） |
| 2 | **共享发现文件**：`~/.osaurus/runtime/*/configuration.json`（health/port/url/exposeToNetwork；多实例按 updatedAt 取最新；停止即删目录）——第三方向其集成的一等入口 | neobot 端点为纯静态 config，无「发现本机服务器」机制 | **ledger-intake**（触发＝需要多实例/动态端口时；schema 与发现策略已取证于 §3） |
| 3 | **privacy filter（fail-closed 云前脱敏）**：本地分类器 + 确定性 regex（SSN/卡/IBAN/AWS/GitHub token/自定义）→ 逐条审阅 → `[PERSON_1]` 占位 → 流式回复反向还原；post-scrub 泄漏即**阻断发送**；Insights 面板给线上字节 | neobot `privacy` 零命中（检索域 `crates/neotrix-neobot/src`，2026-10-19） | **ledger-intake（高价值）**（触发＝neobot 云端点启用隐私策略时；实现路径亦为本地模型，与其 harness 叙事一致） |
| 4 | **沙箱**：Linux VM（Apple Containerization）+ vsock 回连 host API + per-agent Linux 用户 + VirtioFS /workspace；macOS<26 退 Seatbelt | 本轮未检出同类（`sandbox` 命中仅 `nt_dsh_*`，语义未核实） | **ledger-intake**（判决前须开码复核 `nt_dsh_*`） |
| 5 | **子代理 + 单驻留交接**：跨本地模型委派先卸载 chat 模型→跑 job→重载（"two large models never fight for memory"）；budgets / permission mode / 首用审批 | neobot 无多本地模型驻留概念（引擎按 target 单发） | **ledger-intake**（触发＝neobot 支持子代理/多模型时——这是**内存纪律**，不是功能） |
| 6 | **MCP 双方向**：`osaurus mcp` stdio server（镜像本机 HTTP server）+ client 聚合远端 MCP（OAuth 2.1 + DCR，~25 家一键） | neobot 已有 `nt_mcp_bridge`（`data_dir/mcp.json` 登记；`nt_contract_registry::CapabilityKind::Mcp` 审计其契约） | **强确认 · 零动作**（方向同构；server 侧差额记 §3） |
| 7 | **遥测口径**：匿名统计（Aptabase）默认关、源构建无 key 即静默 no-op；崩溃上报（Sentry）独立开关、**opt-out**、去 PII/无 breadcrumbs；诊断默认无机器标识 | 与既有 yomado ledger 条目（诊断隐私）同口径、互印证 | **强确认 · 零动作**（合并参照） |
| 8 | **发行实践**：brew cask + 双构建（标准 ~70MB / full ~4GB 含捆绑模型）+ 大件走 HF、应用内更新只拉小件；CLI 面 `ui/serve/status/stop` | neobot 发行链（R0–R6 口径已有；bundle/签名/更新端点未落） | **路线图参照**（大件外部托管 + 更新拉小件，写进 neobot 发行口径） |

## §2 接线（本窗落地）

- `crates/neotrix-neobot/src/nt_provider.rs`：`PRESETS` 新增 `osaurus` 四元组（注释含吸收指针）。
- `crates/neotrix-neobot/src/bin/neobot.rs`：preset 帮助文案 + `unknown preset` 文案同步（两处列表）。
- `crates/neotrix-neobot/src/nt_provider.rs` 测试：`osaurus_preset_present`（预设消失或端口漂移即红）。
- 零新增模块；预设经既有 provider store（`provider_save` / `list_providers`）被桌面设置面与 `run --provider` 消费（R-P79 消费者=既有链路）。

## §3 演化账本（无消费者，不预建）

| 账本项 | 触发条件 | 已取证的实现语义 |
|---|---|---|
| 共享发现文件读取 | 设置面加「发现本机服务器」 | `~/.osaurus/runtime/<id>/configuration.json`：`{instanceId, updatedAt(ISO8601), health: starting\|running, port, address, url, exposeToNetwork}`；stop 即删目录；发现策略=过滤 running + 取最新 updatedAt（兜底目录 mtime）；非沙箱 app 直读，沙箱 app 走安全书签 |
| privacy filter | neobot 云端点隐私策略 | 分类器 `openai/privacy-filter`（Apache-2.0，1.5B MoE / 50M active）+ MLX 版 `mlx-community/openai-privacy-filter-bf16`（~2.8GB）；确定性 regex 家族（SSN/信用卡/IBAN/AWS/GitHub token/自定义）；稳定占位 `[PERSON_1]`；流式反向还原；**post-scrub 泄漏=阻断发送（fail-closed）**；Insights 面板自证线上字节 |
| 沙箱 | agent 真跑码 | Linux VM（Alpine，Apple Containerization）+ vsock 回连（inference/memory/secrets）+ per-agent Linux 用户 + VirtioFS /workspace；macOS<26 退 Seatbelt（sandbox-exec，写入限 workspace、pip/npm 可装、网络全有全无）；JSON 插件配方免签名 |
| 单驻留交接 | neobot 多本地模型 | 不同本地模型子代理=卸载→跑→重载；同模型复用驻留；RAM 安全共存需显式开启+准入 |
| MCP server 侧 | neobot 对外暴露工具 | stdio 桥镜像本机 HTTP server；loopback 信任；LAN 暴露时 `OSAURUS_MCP_ACCESS_KEY`（osk-v1） |

## §4 注记（口径与勘误）

- **零克隆**：取件全部走 raw（README / LICENSE / 共享配置指南）+ api.github.com contents（目录清单）。未 clone、未跑其脚本。
- **许可真伪**：仅 raw `LICENSE` 实测（MIT / Osaurus, Inc. 2026）；本记录不复制其代码，只吸收设计与公开文档事实（端口 1337 为 README 三处公开互证）。
- **星标双源**：API `stargazers_count=8055` 与 shields `8.1k`（2026-10-19）一致；fork 数未取（不编造）。
- **否定断言口径**（R-GRAN）：§1 #3「privacy 零命中」检索域=`crates/neotrix-neobot/src`（`rg -il privacy`，2026-10-19）；#4 沙箱为「本轮未检出」，~~判决前须开码复核 `nt_dsh_*`~~（2026-10-19 复核：`nt_dsh_*` = dsh 会话导入/报告/抽检，零写库，**非沙箱** ⇒ 原「语义未核实」解除；仍不据此扩为总体断言）；不据此作「机制必然缺失」的总体断言。
- **未核实项**：neobot `skills` 面细节（与 osaurus skills／methods 对照留待后续）；osaurus fork 数与 release 版本号（未取，不编造）。
