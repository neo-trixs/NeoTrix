# SIM-64：贸易 MCP 工具清单框架（PROPOSED→GO(框架)）

> SIM-ID: SIM-64。任务：贸易 MCP 工具面 P1（清单 + 契约缺口对位）。
> 认领/时间盒：NeoTrix agent，单会话。 appetite：只建清单，不碰 bridge 派发。

## 探针（只读，已跑）

- P-1：读 `nt_mcp_bridge.rs:1-80`（外部 stdio server 代理：`mcp.json` 配谁连谁；
  `manifest_for_server` 的 `input_schema = None` 是诚实 gap，进 `ContractRegistry`）。
- P-2：读 `tree_dispatch.rs` 注册表（4 派发器 + fail-closed 纪律：无权威 schema 不注册）。
- P-3：Relaticle 44 工具表（本会话吸收 Round 1 实测）：五实体 `list/get/create/update/delete` +
  `attach/detach` + schema resource 先读后写 + OAuth/PAT + workspace 隔离。

## 证据

- E-1：bridge 是**外部**面（配外部 server），贸易是**进程内**面（ spine 派发）——
  两者不在同一层，硬接 = Tier 5 架构变更（见吸收文档 Round 5 §17，已判）。
- E-2：贸易 4 能力中 2 个有顶层自由函数 schema（full_cycle/quote），2 个走工具直调
  （trade_kb/office），MCP 工具化须逐个补 `inputSchema`。
- E-3：`ContractRegistry::audit_all` 已是缺口可观测面（gap 数可数）。

## 缺口

- G-1：工具清单缺失（名/描述/schema/能力 id 无单一事实源）——本 SIM 建表关闭。
- G-2：`inputSchema` 实填（2 个自描述 + 2 个工具直通 shape）——实现阶段逐个补，
  本框架用显式 `pending` 标记（诚实缺口，非静默）。
- G-3：bridge 路由进程内派发——架构变更，另立 SIM（非本轮）。

## 外部方案

Relaticle 工具簇形状（CRUD 五件套 + attach/detach + schema 先读）为清单模板；
否决：为贸易另起 MCP server bin（ADR 门槛 ≥2 调用方，当前 0）。

## 落点

- `tree_dispatch.rs` 加 `TradeToolManifest{name,description,capability_id,input_schema}` +
  `trade_tool_manifests()`（4 条，与注册表同源；`pending` 显式标记未填 schema 者）。

## 蓝图回写

D-04 SDB 索引：MCP 行加「贸易清单 `trade_tool_manifests` 为 schema 真源」；
本 SIM 登记（独立文件）。

## 放行判定

GO（框架：纯加法，派发语义零变更）。

## 实施记录（2026-10-16）

- `tree_dispatch.rs` += `TradeToolManifest/TradeToolSchema/trade_tool_manifests()`（4 条，
  与注册器 pairs 同源；当前 4 条皆有 schema 出处，`Pending` 变体已定义、零使用——
  留给第 5 个能力）。
- 验证：`tree_dispatch` **10/10 绿**（含新`工具清单与注册表同源`：数量一致+名唯一+
  id 全可派发；新增派发器漏加行即红）。

## tripwire

- 网关 `/v1/trade/*` 落地日：清单即 MCP 工具源，`pending` 须清零方可宣称 MCP 就绪。
- 新增第 5 个贸易派发器时，清单须同 PR 加行（漏加即契约漂移）。
