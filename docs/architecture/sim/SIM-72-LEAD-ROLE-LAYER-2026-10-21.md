# SIM-72 —— 外贸回复扩展熔炼：对话询盘的角色分层与 fail-closed · DONE

> **SIM-ID**：SIM-72（顺序分配；登记表见 `SIM-PROTOCOL.md §5` 末尾一行）
> **任务**：把本地 Chrome 扩展「多平台外贸回复助手 v1.5.9」里**唯一我方缺失**的原语
> （身份/角色判定证据链 + 未知即丢弃 + 超限即拒绝）落进既有询盘捕获节点，
> 并把其余 14 条机制**逐条 grounding** 到既有节点或演化账本。
> **认领/时间盒**：本窗（主窗），任务级 ≤ 4h。
> **配套**：`docs/architecture/adrs/ADR-LEAD-ROLE-LAYER-2026-10-21.md` ·
> `docs/architecture/absorption/ABSORPTION-TRADE-REPLY-EXT-2026-10-21.md`

## 探针（只读）

- P-1 逐行读扩展源码：`background.js`(918) / `content_multi.js`(767) / `panel.js`(~1000) /
  `panel.html`(98) / `README.md` / `INSTALL_AND_LICENSE.md` / `MULTI_PLATFORM_GUIDE.md` / `manifest.json`。
- P-2 `rg -n -g '*.rs' 'whatsapp|made-in-china|linkedin' neotrix-core/src crates`（平台覆盖面）
  与 `'alibaba'` 同款查询 ⇒ 命中文件清单。
- P-3 `rg -n 'enum BrowserAction' -A 40 nt_io_browser_engine/types.rs` ⇒ 已有 click/type/fill/get_text。
- P-4 `rg -n 'ResponseHealer' -A 40 gateway/resilience/nt_policy.rs` + `:823` ⇒ **生产已接线**
  （语法级：抽 JSON → 去尾逗号 → 补括号）。
- P-5 `rg -n 'pii_regexes' -A 6 shield_core/redaction.rs` ⇒ email/phone/ipv4/ipv6 正则；
  `privacy_guard.rs:1-20` ⇒ 出网守卫按 provider 信任级 fail-closed。
- P-6 `rg -n 'pub fn |pub struct ' nt_trade_kb/nt_store.rs` ⇒ `lookup_price` 精确 SQL + `cite()` 出处 +
  `citations()`；`nt_trade_kb/mod.rs:1-20` 自述**拒绝向量/模糊检索价格**。
- P-7 `rg -n 'pub fn capture_lead' -A 60 nt_memory_lead.rs` + `rg -n 'capture_inquiry' neotrix-core/src crates`
  ⇒ **销售线索域的消费方实测为零**（`capture_inquiry` 全仓只有本模块测试调用）。
- P-8 `rg -n 'generate_profile|SalespersonProfiler::' neotrix-core/src crates` ⇒ `salesperson_profiling.rs`
  的画像函数**只有本文件测试调用** ⇒ 不能作为落点。
- P-9 `rg -n 'approval' l6_meta/nt_approval.rs` ⇒ `ApproveGate` / `ActionType` / `ApprovalMode` 既有审批门。
- P-10 `rg -n 'DecayConfig' -A 20 nt_memory_kb/nt_memory_confidence.rs` ⇒ 置信衰减既有（强于扩展的 `useCount*0.01`）。
- P-11 `python3 plugins/scripts/ops/check_adr_landing.py` ⇒ PASS（6 篇 ADR 状态与产物一致）。

## 证据

- E-1 **许可真伪**：扩展包内**无 LICENSE 文件**（`INSTALL_AND_LICENSE.md` 是安装与授权说明，不含许可授予条款）
  ⇒ 按 NTS-B10.4 **只取设计，不取逐字代码**；本次 Rust 实现为按设计意图重写。
- E-2 **来源真伪**：本地目录 `/Users/neo/Downloads/multi-platform-trade-reply-assistant-v1.5.9(10)`，
  8 文件 152KB，**非公开仓库、无 URL、无提交历史**；文件指纹 sha256 前 16 位：
  `background.js ebdcea3448fd9f76` / `content_multi.js b37246cd1f0a5cee` /
  `panel.js 0981d03cea472a32` / `manifest.json 32f34d88c737c895`。
- E-3 **缺口的真实形状**：扩展的核心机制是「身份只能由证据判定，不能由措辞猜」
  （`content_multi.js:556-600` 显式标记 > 位置几何 > class token；冲突率 > 25% 即拒绝分析；
  `background.js:570-581` 身份校验不过即停止分析）。
  我方**全仓无对应物**：`nt_memory_write_guard_fallback.rs` 的 fail-closed 在**写入面**、
  `evidence_ledger` 的 fail-closed 在**证据面**，都不是**角色面**；
  `l6_meta/coordination/` 只有 skill 的 `confidence`（`skill_evolution.rs:477`），消息发送方无可信度概念。
- E-4 **缺口的业务后果（可论证）**：`Lead.inquiry_text` 是询盘评分输入
  （`nt_memory_lead.rs:143 score_lead` → `score_to_quality` → `Lead.quality/stage`）。
  对话来源下若把业务员话术与买家需求混在一起，**评分不可察地失真**。
- E-5 **落点既有性**：`nt_memory_lead`（L4 记忆域，`nt_memory/mod.rs:15` 转出 `Lead/LeadManager/LeadScorer`）
  + `nt_action_facade.rs:154`（L1 facade，**跨层引用的唯一合法通道**）
  + `nt_act_trade/orchestrator.rs:462 capture_inquiry`（FT02，同族入口）。
  ⇒ 零新建平行模块（R-P42）。
- E-6 **接线后事实**：`nt_memory_lead.rs` 新增 `TurnRole` / `RoleEvidence` / `ConversationTurn` /
  `UNKNOWN_ROLE_RATIO_MAX` / `lead_source_channel` / `LeadManager::capture_conversation_lead`；
  `Lead` 加 `#[serde(default)] role_evidence: Option<String>`（判定依据可追溯）；
  `nt_action_facade.rs` 转出三类型；**`orchestrator.rs` 的 FT02b 入口（`capture_conversation_inquiry`）
  已撤回**（实测零生产消费方 ⇒ 仓内 `zero-consumer-ledger` 标 dead ⇒ 不留死入口，`orchestrator.rs`
  最终相对 HEAD **零改动**）。
- E-7 **门/测试**：单测 **9 条**（`nt_memory_lead.rs` 5 条：角色分层 / 超限拒绝 / 无买家拒绝 /
  未知丢弃 / 依据落库；`nt_api_leads.rs` 4 条：角色/依据/来源「不猜」/ 未知占比契约 / JSON 形状），
  断言写成「去掉守卫必红」形态；离仓 harness **9/9 绿**（逐条镜像）⇒ 变异①见红 2 条、变异②见红 1 条、
  还原后 9/9 绿且字节一致；**仓内类型面** `cargo check -p neotrix --lib` = **rc=0**（干净检出沙箱）。
- E-8b **运行期接线（G-1 闭合）**：`nt_io_web/nt_api_leads.rs` 的 `trade_capture_conversation_lead`
  解析带角色的轮次 → 调 `capture_conversation_lead` → `store.upsert_customer` 落**既有**客户表；
  路由 `/v1/trade/leads/conversation` 注册于 `server.rs`（+1 路由 ⇒ 110 条）。
  ⛔ **刻意不碰** `nt_trade_store.rs`（实测带他窗 501 行未提交改动）⇒ 改走既有 `trade_customers` 表。
- E-8 **其余 14 条机制逐条落地**（四字段表见吸收记录 §1）：**12 条强化**（各有既有节点与证据）、
  **2 条新增**（几何证据链 I-1、离线许可 I-2）+ **2 条账本 intake**（语义级自修 I-3、语言优先级锁 I-4）。
- E-9 **反面教材 6 条**已记录（§4）：其中 A-1 `DEVELOPMENT_LICENSE_BYPASS = true`（`background.js:57`）
  是 LESSONS-2026-10-08 **L7（构建期常量短路成死开关）**的活样本；
  A-6 硬编码 `payload.product !== "whatsapp-reply-assistant"`（`background.js:816`）是 **L2（资源标识漂移）**的活样本。

## 缺口（按影响排序）

- G-1（~~HIGH~~ **已闭合 2026-10-21**）**销售线索域原本未接线**：`LeadManager` 全仓仅被
  `TradeOrchestrator` 持有，而 `capture_inquiry` **只有测试调用**（P-7 实测）。
  ⇒ 闭合动作：新增 `POST /v1/trade/leads/conversation`（`nt_io_web/nt_api_leads.rs` + 路由注册于
  `nt_io_web/server.rs`）⇒ 规则有了**真实运行期调用方**（HTTP 流量过门），
  且落库走**既有** `trade_customers` 表（`status=Lead`），未新建 lead 表、未碰他窗 WIP 的
  `nt_trade_store.rs`。失败语义：400（角色/依据/来源不认识、对话为空、未知占比超限、
  无买家消息 ⇒ **不写库**）/ 503（存储不可用）/ 500（落库失败）。
  闭合信号（实测，无截断枚举）：`rg -n 'capture_conversation_lead' neotrix-core/src` 命中
  `nt_io_web/nt_api_leads.rs`（**运行期调用点**）+ `nt_memory_lead.rs`（定义）。
  生产接线点核实：`build_router`（`server.rs:609`）由 `start_server_with`（`server.rs:1115`）调用，
  后者由 `entry/daemon_common.rs:60` 启守护进程 ⇒ 该路由**在生产链上**（非仅测试起服）。
  ⛔ 本窗曾提的 `orchestrator.rs` FT02b 同规则入口因**零生产消费方**已撤回（不重复造入口）。
- G-2（MEDIUM）**HTTP 互动记录方向默认可能误标**：`nt_io_web/api.rs:1998-2002`
  把缺省的 `direction` 默认为 `"outbound"`；若调用方登记客户询盘却未带 direction，
  客户需求会被记成己方动作（与 E-4 同族）。**本轮未改**（改默认值是活 API 行为变更，
  须用户裁定）。信号：登记询盘后 CRM 里 direction 全是 outbound。Owner: trade 域。日期: 2026-11-21。
- G-3（MEDIUM）**语言优先级锁落点悬空**：`nt_feel/salesperson_profiling.rs` 的画像函数零生产消费者（P-8），
  `nt_agent/presets.rs` 的 `draft_reply` 只有能力卡、无执行体 ⇒ 扩展的「设置 > 买家 > 继承 > 写后校验」
  暂无真落点，记 intake I-4。Owner: agent 域。日期: 2026-12-21。
- G-4（LOW）**语义级自修缺位**：`ResponseHealer` 只有语法级修复，扩展的三级定向重问
  （非法 JSON / 空结果 / 语言不符）无对应通道，记 intake I-3。
  Owner: `nt_io_provider`。日期: 2026-12-21。
- G-5（LOW）**离线许可体系不存在**：扩展的 P-256 设备绑定授权我方无对应物，
  当前无商业化需求 ⇒ 不建，记 intake I-2。Owner: 待定。日期: 触发即办。

## 外部方案

- 先搜再造：本件**本身就是外部方案**（本地 Chrome 扩展，非 GitHub 仓）⇒ 零 clone，直接读源码。
- 否决的备选：
  1. **移植 JS 选择器适配层**（扩展的 `PLATFORM_CONFIGS`）——否决：我方已有 `nt_io_browser_engine`（CDP）
     与 `real-window-probe` skill，再造选择器层 = 平行适配器，违反 R-P42。
  2. **移植 JS 授权/许可代码**——否决：无 LICENSE（B10.4）+ 无商业化需求（G-5）。
  3. **把扩展当插件接进 NeoTrix**——否决：它是浏览器扩展形态，NeoTrix 已有 CDP 真操控面，
     两者不是同一层能力；接进来只会得到第二套 DOM 适配。
- 落点选择依据：**化为已有**（NTS-B10）⇒ 规则落 `nt_memory_lead`（既有询盘节点），
  类型经 `nt_action_facade`（L1 facade）转出，入口挂 `TradeOrchestrator`（同族 FT02b）。

## 落点

- `neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs`（新增三类型 + 常量 + 映射函数 +
  `capture_conversation_lead` + `Lead.role_evidence` + 单测 5 条）
- `neotrix-core/src/l1_action/nt_action_facade.rs`（L1 facade 转出三类型）
- `neotrix-core/src/l1_action/nt_io/nt_io_web/nt_api_leads.rs`（**运行期消费点**：`POST /v1/trade/leads/conversation`，
  独立成文件以避开 `api.rs` 里的他窗未提交改动）+ `nt_io_web/mod.rs`（`pub mod nt_api_leads;`）
  + `nt_io_web/server.rs`（路由注册）
- `docs/architecture/absorption/ABSORPTION-TRADE-REPLY-EXT-2026-10-21.md`（四字段表 + 反面教材 + intake）
- `docs/architecture/adrs/ADR-LEAD-ROLE-LAYER-2026-10-21.md`
- `docs/architecture/sim/SIM-PROTOCOL.md §5`（登记表末尾追加一行）

## 蓝图回写

- **D-13 能力补齐矩阵**（`docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md §16` 索引表）新增一行：
  缺口「对话询盘分不清谁说的」⇒ 外部方案「本地扩展 v1.5.9（无 LICENSE，只取设计）」⇒
  落点「`nt_memory_lead` 角色分层 + fail-closed（ADR-LEAD-ROLE-LAYER + SIM-72）」⇒
  变硬条件「单测 9 条（含去掉守卫必红）+ **运行期消费方已到位**（`POST /v1/trade/leads/conversation`，
  400 拒绝且不写库）」。

## 放行判定

**GO**（2026-10-21 二次裁定：G-1 已闭合 ⇒ 运行期消费方到位 ⇒ R-P79 条件满足）。
条件仍成立的部分：G-2/G-3/G-4/G-5 保持未闭合登记（见下），**不得**把「接线完成」写成
「销售线索域全部就绪」——`capture_inquiry`（非分层版）仍无生产消费方。

## tripwire

| 缺口 | 信号 | Owner | 日期 |
|---|---|---|---|
| G-1 | **已闭合**：`rg -n 'capture_conversation_lead' neotrix-core/src` 命中 `nt_io_web/nt_api_leads.rs` 调用点 | trade 域 | 已办（2026-10-21） |
| G-2 | CRM 里客户询盘 direction 全是 `outbound` | trade 域 | 2026-11-21 |
| G-3 | `draft_reply` 能力卡仍无执行体 | agent 域 | 2026-12-21 |
| G-4 | 非法 JSON 只被语法修复、不触发定向重问 | nt_io_provider | 2026-12-21 |
| G-5 | 出现商业化分发需求 | 待定 | 触发即办 |
