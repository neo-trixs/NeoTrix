# ADR-LEAD-ROLE-LAYER —— 对话询盘捕获：**角色分层 + fail-closed 拒绝脏线索**

- 状态：**已接受（2026-10-21）· 规则面 + 运行期消费方均已落地**（`POST /v1/trade/leads/conversation`，G-1 已闭合）
- 日期：2026-10-21
- 关联：`docs/architecture/sim/SIM-72-LEAD-ROLE-LAYER-2026-10-21.md` ·
  `docs/architecture/absorption/ABSORPTION-TRADE-REPLY-EXT-2026-10-21.md` ·
  `neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs` ·
  `neotrix-core/src/l1_action/nt_io/nt_io_web/nt_api_leads.rs`
- 一句话：**对话来源的询盘必须按「谁说的」分层捕获 —— 角色只能由证据判定，
  未确认即丢弃，未知占比超限即拒绝建线索，宁可少一个线索也不要一个脏线索。**

---

## 1. 触发

熔炼一个**非公开来源**（本地 Chrome 扩展「多平台外贸回复助手 v1.5.9」，
**无 LICENSE ⇒ 按 NTS-B10.4 只取设计不取代码**）时，发现一条我方**完全没有**的原语：

> 聊天场景里「这句话是谁说的」是**数据可信度的前置条件**，不是提示词工程问题。
> 扩展的做法（`content_multi.js:556-600`）：身份只能由**证据**判定
> （平台显式标记 > 位置几何 > class token），**绝不从措辞推断**；
> 身份冲突率 > 25% ⇒ 拒绝分析；无法确认身份的消息 ⇒ **丢弃**，不送模型。

我方对应位置的现状：`Lead.inquiry_text` 是询盘评分的**唯一文本输入**
（`nt_memory_lead.rs:143 score_lead` → `score_to_quality` → `Lead.quality/stage`），
而对话来源下**没有任何机制**把买家需求与业务员话术分开 ⇒ 评分不可察地失真。

## 2. 事实盘点（2026-10-21 实测）

| 事实 | 值 |
|---|---|
| 我方 fail-closed 存量 | 写入面 `nt_memory_write_guard_fallback.rs`；证据面 `evidence_ledger`；**角色面 = 0** |
| 多 agent 侧发送方可信度 | `coordination/skill_evolution.rs:477` 只有 skill 的 `confidence`，**消息发送方无此概念** |
| 销售线索域消费方 | `LeadManager` 仅被 `TradeOrchestrator` 持有；`capture_inquiry` **全仓只有测试调用**（实测） |
| 既有 facade | `nt_action_facade.rs:154`（L1 facade，跨层引用唯一合法通道） |
| 扩展侧参考 | `background.js:570-581`（身份校验不过即停止分析）、`content_multi.js:591-600`（冲突计数 + 阈值） |

## 3. 决策

### 3.1 规则（落 `nt_memory_lead`，零新建平行模块）

1. **角色显式携带**：`ConversationTurn { role: TurnRole, evidence: RoleEvidence, text }`
   —— 本模块**不提供「从文本猜角色」的入口**。`TurnRole::Unknown` 是合法值，
   不是「待填字段」。
2. **买家消息 = 需求面**：进 `Lead.inquiry_text`（评分输入）；业务员消息 = 己方历史 ⇒ 进
   `interactions`（`direction` 用仓内既有 `inbound`/`outbound` 口径）。
3. **未知即丢弃**：`Unknown` 轮次既不进需求面也不进互动记录，只计数。
4. **超限即拒绝**：`Unknown` 占比 > `UNKNOWN_ROLE_RATIO_MAX`（0.25）⇒ 返回 `Err`，**不建线索**；
   没有任何买家消息 ⇒ 同样拒绝。
5. **依据可追溯**：判定依据（`platform_marker` / `declared` / `unresolved` 计数 + buyer/seller/unknown 计数）
   写入 `Lead.role_evidence`，事后可纠错。

### 3.2 为什么阈值取 0.25 而不是「一律拒绝」

- 一律拒绝会让「偶发一条系统消息」导致整个线索丢失 ⇒ 阈值必须留出容忍带；
- 但容忍带不能大到让「抓取已失效」被当成正常 ⇒ 25% 与扩展侧独立复核后的口径一致，
  且**边界用例（恰 25%）有单测**，证明阈值不是一刀切。
- 双阈值带（滞回）语义在我方 `l5_cognition/mod.rs:136` 的决策选择器里**已有原语**
  ⇒ 不另造阈值机制。

### 3.3 为什么落在 L4 记忆域而不是 L1 贸易域

`Lead` / `LeadManager` / `LeadScorer` 在 `nt_memory_lead`（L4），且已由
`nt_memory/mod.rs:15` 转出、`nt_action_facade.rs:154` 经 L1 facade 供 L1 消费 ⇒
把规则放进**既有节点**符合 NTS-B10「化为已有」；在 L1 新建「询盘角色层」模块 = 平行适配器。

## 4. 后果

- **Good**：对话来源的询盘评分第一次有了「文本可信度」这一维；脏线索（把业务员话术当客户需求）
  在**写入前**被拒，而不是在事后统计里表现为「转化率高得可疑」。
- **Good**：`role_evidence` 让「这个线索是谁说的」可事后追溯与纠错。
- **Bad（遗留，非本 ADR 范围）**：**非分层版** `capture_inquiry`（单串入参）仍无生产消费方 ——
  它与分层版并存，调用方需**显式选择**；若调用方仍用旧入口，角色混层风险照旧。
  ⇒ 遗留登记 G-2/G-3（见 SIM-72），本 ADR 不强制改旧入口签名（破坏性变更须用户裁定）。
- **Bad（G-1 已闭合但代价）**：运行期端点落在 `nt_io_web/nt_api_leads.rs`（**新文件**）而非 `api.rs` ——
  原因：`api.rs` 当时带他窗未提交改动，共享工作树下 `--only` 无法排除同文件的他人 hunk。
  代价：贸易 HTTP 端点分散在两个文件；后续若 `api.rs` 稳定，可并回（纯搬迁，无语义变化）。
- **Neutral**：既有 `capture_inquiry`（单串入参）**不改语义**，保持向后兼容；
  新路径是**增量**入口 `capture_conversation_lead`（唯一新增规则入口，**只有一个**）。
- **Bad（本 ADR 自纠）**：本窗原打算在 `TradeOrchestrator` 上加同规则入口
  （`capture_conversation_inquiry`，FT02b），落地后实测**零生产消费方**
  （`rg 'capture_conversation_inquiry'` 无生产调用点；仓内 `zero-consumer-ledger` 标 dead）
  ⇒ **撤回**该入口（`orchestrator.rs` 相对 HEAD 零改动），只留 HTTP 端点一条生产路径。
  教训：「导出 ≠ 调用」——加了入口不等于接线，接线=**有运行期调用方**。

## 5. 验证

- [x] 单测：`neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs` 内 5 条
      （角色分层 / 超限拒绝 / 无买家拒绝 / 未知丢弃 / 依据落库），
      断言写成「去掉守卫必红」形态；`nt_io_web/nt_api_leads.rs` 内 4 条
      （角色/依据/来源「不猜」+ 未知占比契约 + JSON 形状）⇒ **共 9 条**。
- [x] 变异证据：临时移除守卫 ⇒ 对应用例见红（记录于 §6）。
- [x] 离仓 harness **9/9 绿**（9 条新单测逐条镜像抽取）⇒ 变异①见红 2 条、变异②见红 1 条，
      还原后 9/9 绿且文件字节一致（守卫**能被触发**，非「结构上不可能失败」）。
- [x] **仓内类型面**：`cargo check -p neotrix --lib` = **rc=0**
      （干净检出 `git worktree add --detach HEAD` + 本窗文件 + 他窗 2 处「编译必需但未提交」的
      修补，**仅沙箱**；2026-10-21 17:30:04）。
- [x] 门：`bash plugins/scripts/check-layer-deps.sh --strict` = PASS（0 违规）·
      `bash plugins/scripts/check-naming.sh` 无回归（1530 == baseline）·
      `python3 plugins/scripts/ops/nt_lock_audit.py` = 0 处可疑 ·
      `python3 plugins/scripts/ops/check_adr_landing.py` = PASS ·
      `bash plugins/scripts/check-test-registration.sh` = rc=0（9 条新单测确已注册）·
      `bash plugins/scripts/check-commit-attribution.sh` = rc=0（提交归属）。
- [x] 运行期消费点：`POST /v1/trade/leads/conversation`
      （`neotrix-core/src/l1_action/nt_io/nt_io_web/nt_api_leads.rs` + 路由注册于 `server.rs`）
      —— 400 拒绝且**不写库**；落库走既有 `trade_customers` 表（`status=Lead`）。
      生产链核实：`build_router`（`server.rs:609`）← `start_server_with`（`server.rs:1115`）←
      `entry/daemon_common.rs:60`（守护进程）⇒ **在生产链上**，非仅测试起服。
- [x] 指标：`rg -n 'capture_conversation_lead' neotrix-core/src` 命中
      `nt_io_web/nt_api_leads.rs`（运行期调用点）⇒ G-1 已闭合（2026-10-21 实测命中）。
- [ ] **端到端 HTTP 用例**（起真服打一次真实请求）：本轮未做 —— 端点已有单测与类型面证据，
      但「真跑一次 HTTP」是更强的证据形态（仓内 `neotrix-core/tests/nt_trade_*_e2e.rs`
      是现成模板：`build_router` + `apply_auth_layer` + 内存 `TradeStore`）。
      ⇒ 登记为下一步，⛔ 不得把「端点已注册」当成「端到端已验证」。

## 6. 变更记录

- 2026-10-21：初版（已接受）。接线落地后补记变异证据结果与门结果。

## 附：为什么这条不能靠「提示词里写清楚」解决

扩展把同样的话也写进了提示词（`background.js:328-331`：
「Never infer identity from wording, pronouns, questions, or tone」）——
但它同时有**代码层**的兜底（未知丢弃 + 超限拒绝）。二者缺一不可：
提示词是概率性的，代码守卫才是确定性的。我方本次只落**代码守卫**那一半
（提示词侧属 G-3/I-4 的范畴，待 trade agent 的 `draft_reply` 真正接上模型调用时再补）。
