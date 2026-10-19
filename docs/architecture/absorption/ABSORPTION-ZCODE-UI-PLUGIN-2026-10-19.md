# 吸收：`zai-org/ZCode` — `UI_PLUGIN.md` 宿主侧规格（UI Plugin / Gen UI）· 差量熔炼（2026-10-19）

> **入参**：用户 URL —— `https://github.com/zai-org/ZCode/blob/main/UI_PLUGIN.md`
> **钉版**：main @ `0a1fc56d279fd1001f78387bd81aec1c26767411`（2026-10-19T02:34:55Z，commits atom 实读；"chore: sync ZCode source"）
> **许可**：Apache-2.0（raw LICENSE 实读；Copyright 2026 Z.AI Co., Ltd）· 8.0k★ / 2.5k fork（仓库页读）· TypeScript（Electron/React 桌面 + Node CLI，页读）
> **取源**：零克隆（raw ×2 + 仓库页 + atom）；本篇为规格文档性质，⛔ 未取逐字代码。
> **差量口径**：同 repo 的 `visualize` 技能面已由他窗批次覆盖（`ABSORPTION-DSH-TUI-BLENDER-ZCODE-2026-10-19.md` @ `37ffefa7c`，其 §4 判定「无代码落点」）；`widgetState` 三条语义他窗已录（其 §4.1）——本篇 ⛔ 不重录，仅作加深引用。本篇只处理 **UI_PLUGIN.md 宿主侧规格**。

---

## 1 源面（是什么）

- ZCode = Z.ai 的 coding agent harness（README 版标 v3.16.1，页读）；**双仓**：宿主本仓 + 插件仓 `zcode-plugins`（页面 SDK 锁 `@modelcontextprotocol/ext-apps` `2.0.0`、MCP 服务 SDK `1.29.0`；文档提及 `feat/ui-plugin` 联调分支）。
- `UI_PLUGIN.md`（中文原版，附 en 对照）覆盖三块：**UI Plugin**（MCP Apps 交互页面）· **Gen UI**（按需生成 HTML 页面嵌入对话）· **开发调试与宿主治理**。
- 五个内置示例：Excalidraw（用户 + Agent 共同编辑可保存内容）· OpenPencil · Blender · disk-cleaner · Showcase 系列。

## 2 机制清单（可移植判据面）

| # | 机制 | 要点 |
|---|---|---|
| M1 | 工具结果带页面 | MCP 工具 `_meta.ui.resourceUri` + HTML 资源；页面经 **MCP Apps 协议**与宿主通信 |
| M2 | 会话侧栏面板 | 插件清单 `ui.surfaces` + 工具 `_meta.ui.surface` |
| M3 | 页面 ↔ 插件服务 | `app.callServerTool()` 回打插件自己的 MCP 服务 |
| M4 | 页面 ↔ 主对话 | 选区经 `updateModelContext()` 引用；`sendMessage()` 由用户手势触发 |
| M5 | 页面工具 | `registerTool()` 页面专属工具，`visibility` 分层（model/app 双可见 或 仅 app），随页面启停、遵守审批 |
| M6 | 状态纪律 | `widgetState` ≤16KiB · **replace-snapshot** · **载入不写** · best-effort · **仅 modelContent 入模型上下文**（← 他窗已录，勿重录） |
| M7 | 采样 | `createSamplingMessage()`（保守子集：无 temperature/tools；includeContext 仅 none，文档口径） |
| M8 | 能力协商 | `getHostCapabilities()` + experimental 键；**⛔ 不按宿主版本号猜能力** |
| M9 | 隔离 | sandbox + CSP allowlist（unsafeEval/wasmUnsafeEval 须显式标记）；进程 stdout 仅协议 |
| M10 | 并发纪律 | `expectedRevision` 乐观并发 + `operationId` 幂等；冲突走「保留草稿 / 另存 / 重载」 |
| M11 | 限额表 | HTML 16MiB / 资源 8MiB / structuredContent 64KiB / meta·widgetState 16KiB / content 32KiB（文档口径） |
| M12 | 生命周期 | teardown 语义（⛔ 不在 teardown 里才保存）· `requestTeardown` 仅请求 · `requestDisplayMode` inline/fullscreen |
| M13 | 发布治理 | PR 模板「类型声明」（UI Plugin / 普通 / N-A）；插件仓独立评审流程 |
| M14 | 文档纪律 | 读上游示例先核对 SDK 主版本，**实际安装以仓库锁文件为准** |

⛔ 排除项（不入）：宿主实现细节——`window.zcode.*` 具体 API 名、`zcode/csp` 具体键、UI 文案；只保留抽象判据（如「CSP 必须能显式标记 unsafe eval 面」）。

## 3 化为已有（NTS-B10.2）

| 上游机制 | 我方对应（实测面） | 判定 |
|---|---|---|
| M8/M9 MCP 面复杂度 | **我方 MCP 面为客户端角色**：`crates/neotrix-neobot/src/nt_mcp_bridge.rs`（mcp.json 热插、fail-closed，头读）· `neotrix-core/src/nt_mcp_stdio_session.rs`（客户端门面）· `nt_shield_mcp_security/` 9 文件（audit/injection/scan_secrets/…，列表级） | **对照**：同为 MCP 生态、角色相反（我方消费外部 server；ZCode 面 = 宿主内嵌页面协议）；M9 隔离/注入检查与我方安全族同律 |
| M10 幂等 | ADR-RUST-PYTHON-SEAM（下载/生成脚本纪律：尺寸门 / SHA 门 / `.done` 幂等） | **同律确认**（无改动） |
| M11 预算纪律 | OSC 2048B 序列预算（他窗 `07adf2ded`）· visualize 1MB 预算（他窗批）· widgetState 16KiB | **同族确认**：跨窗三处独立出现「可交互面必须有字节预算」 |
| M14 版本锁纪律 | 我方同律（依赖/锁文件为准，勿凭源码印象） | **同律确认** |
| M5 工具可见性分层 | 无对应（我方工具面无 visibility 分层） | **记录**（重评：出现「页面专属工具」需求时） |
| M1–M4 / M12 宿主页面协议 | 无对应（我方无嵌入式交互页面宿主） | **记录**（重评：做 Gen UI / 嵌入页面前启用本篇 M1–M14） |
| M13 发布治理 | 无对应（我方插件 = 技能目录，无独立插件仓 / PR 类型模板） | **记录** |

## 4 接线账（随本件同批提交）

- **TODO `mcp-tool-schema-drift-gate` 证据追加**：外部实例——MCP 发布面 schema 会携带 **meta 命名空间**（`_meta.ui.resourceUri` / `_meta.ui.surface` / `visibility`）与 resources 面；该门现记录「机制就绪·待接线；本仓尚无 live 发布面」，本件为其补外部形态证据：live 发布面出现时，漂移门口径应覆盖 `_meta.*` 与 `resources/templates` 面。
- **台账**：`repos.csv` 与 `LICENSES.md` 各一行（Apache-2.0；visualize 侧引用他窗批次 `37ffefa7c`）。
- **KB 收据**：`absorb-node --url` 写入 `external-absorption` 节点「zai-org-ZCode」+ smelt 收据 `smelt_node_1792416484_1`（written=1, conf=1.00；同秒双写致键相同，两节点均已入 nodes 表）。

⛔ 不新增 TODO（宿主协议面在本仓无落点；纪律面为同律确认/记录）。

## 5 关系与未核

- **他窗批次**（`37ffefa7c`）已覆盖 visualize 技能侧 + widgetState 语义；本件为宿主侧规格差量，两件互补不重复。
- **未核**：`zcode-plugins` 插件仓（两窗均未取源）· `feat/ui-plugin` 分支（公开面未见）· 宿主 TS 实现（只见文档引用路径）· `docs/images/*` 图示（未取）。
- **重评条件**：若 NeoTrix 出现 (i) 嵌入式交互页面宿主 / (ii) 共享画布共同编辑面 / (iii) MCP 发布面 —— 任一出现时启用 §3 记录项，按 M1–M14 逐条对照。
