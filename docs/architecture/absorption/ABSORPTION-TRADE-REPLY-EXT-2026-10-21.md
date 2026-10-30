# ABSORPTION-TRADE-REPLY-EXT-2026-10-21

> NTS-B10 熔炼 · **化为已有** · **非 URL 入参**（本地目录，故不走 B10.1 零克隆路径）
> · **无 LICENSE ⇒ 按 B10.4 只取设计，不取逐字代码**。
> 本文件为己方表述。取证方式：逐行读 `background.js`(918 行) / `content_multi.js`(767 行) /
> `panel.js`(~1000 行) / `panel.html`(98 行) / 3 份 md，未凭关键词猜测映射。

## §0 信号

| 项 | 值 |
|---|---|
| 本体 | Chrome Manifest V3 扩展「多平台外贸回复助手」v1.5.9（解压版，8 文件 152KB） |
| 来源 | 本地目录 `/Users/neo/Downloads/multi-platform-trade-reply-assistant-v1.5.9(10)`（**非公开仓库，无 URL、无提交历史、无上游**） |
| 文件指纹 | `background.js ebdcea3448fd9f76` · `content_multi.js b37246cd1f0a5cee` · `panel.js 0981d03cea472a32` · `manifest.json 32f34d88c737c895`（sha256 前 16 位） |
| 许可 | **无 LICENSE 文件**（`INSTALL_AND_LICENSE.md` 是安装与授权**说明**，不含许可授予条款与权利人）⇒ B10.4 生效：**只取设计，不取逐字代码** |
| 商业授权 | 包内只有 P-256 ECDSA **公钥**（`background.js:28-35`）；私钥与签发工具 `seller-license-tools/` 不在包内 |
| 构建状态 | `background.js:57 DEVELOPMENT_LICENSE_BYPASS = true` ⇒ **该构建授权校验整体短路**（§4 A-1） |
| 出网面 | 仅 `api.deepseek.com` / `api.openai.com` / `api.groq.com` + 用户自填 `custom_url`（`manifest.json:19-21`） |
| 安全面 | 无 `eval` / `new Function` / `document.cookie` / `chrome.cookies` / `webRequest` / `externally_connectable` / `nativeMessaging`（实测 grep 零命中）；无硬编码 API Key（唯一内置密钥 = 授权公钥） |
| 本体定位 | **外贸销售侧的「客户聊天 → 回复草稿」助手**（读聊天 / 分析意图 / 生成草稿 / 填入不发送） |

## §1 熔炼映射（机制 → 落点 → 判定 → 消费者）

判定口径：**强化** = 注入既有节点；**新增** = 既有能力树里没有该原语。

| # | 机制（扩展内证据） | NeoTrix 落点（已核实） | 判定 | 消费者 |
|---|---|---|---|---|
| M1 | 平台适配注册表：`hosts` + 有序选择器链 + 身份判定函数，声明式 fallback（`content_multi.js:1-74`） | `nt_act_trade/platform_registry.rs:34-96`（`PlatformAdapter` trait + `PlatformRegistry`，**现只管身份/特性，不管 DOM 选择器**）；`nt_io/universal_browser.rs:675`（另一套 `PlatformRegistry`，管登录配置） | 强化：选择器与身份判据挂既有 registry/trait，不新建第三套 | `nt_act_trade` + `nt_io` browser engine |
| M2 | **身份判定证据链**：显式平台标记 > 位置几何 > class token；冲突计数；未知即丢弃；冲突率 > 25% 即拒绝分析（`content_multi.js:556-600`、`background.js:570-581`） | 全仓**无对应物**：`nt_memory_write_guard_fallback.rs` 的 fail-closed 在**写入面**、`evidence_ledger` 的 fail-closed 在**证据面**，都不是**角色面**；多 agent 侧 `coordination/` 只有 skill 的 `confidence`（`skill_evolution.rs:477`），**消息发送方无可信度概念** | **新增**（无活调用点 ⇒ §5 账本 intake） | 候选：`nt_act_trade` 询盘捕获 |
| M3 | 几何双阈值带：`ratio ≥ 0.52` 判售 / `≤ 0.48` 判客 / 中间区间判**未知**（`content_multi.js:629-640`）；定位真实气泡时取「文本最匹配的内层元素」＋「祖先容器宽度 ≤ 视口 98%」（`content_multi.js:642-685`） | `l5_cognition/mod.rs:136` 通用效用决策选择器（gate → **hysteresis** → argmax → fail-open）；`nt_crystal_core/tests.rs:1443` 已有滞回用例 | 强化：滞回原语已在决策核，只需复用其**双阈值带**语义 | `l5_cognition` 决策选择器 |
| M4 | 退化输入状态显式枚举：仅客户 / 仅卖家 / 双向 ⇒ 三种回复策略；卖家-only 时明令「不得臆造客户需求」（`background.js:417-427` + 提示词 `328-331`） | `nt_trade_product_spec.rs:1350`「参数不认识 ⇒ 显式 Err，不猜」；`nt_memory_lead.rs:37-41` `LeadStage` 状态机 | 强化：把「按输入完备度分策略」成形为 trade 侧的输入完备度分支 | `nt_act_trade` |
| M5 | **输出语言优先级**：用户设置 > 买家语言 > 短确认消息（OK/谢谢）继承上一条有效语言；最终 lock 覆盖一切；写完再检测语言不符即自修（`background.js:147-181, 272-284, 435, 531-555`） | `nt_feel/salesperson_profiling.rs:283 detect_language_preference` + `:706 detect_message_language`（**只 4 语字符占比，且只看销售自己的消息**）；`nt_agent/presets.rs:171` 已有 `draft_reply`（bilingual EN/CN） | 强化：语言识别升格为「买家侧 + 优先级 + 继承 + 写后校验」 | `nt_agent` trade 能力卡（**注意**：`salesperson_profiling.rs` 的 `generate_profile` 实测**零生产消费者**，不得以其为落点） |
| M6 | **输出自修三级**：非法 JSON ⇒ temp=0 重问；空结果 ⇒ 加约束重问；语言不符 ⇒ 带上一轮回答重写（`background.js:474-555`） | `gateway/resilience/nt_policy.rs:363 ResponseHealer`（**只做语法级**：抽 JSON → 去尾逗号 → 补括号），`:823` **已在生产链路**接线；`gateway/mod.rs:99` 挂在响应治理上 | 强化：**语法级已有，语义级（带上一轮重问）缺** ⇒ 在既有 healer 旁补语义自修通道 | `nt_io_provider` gateway |
| M7 | 动作注册表：`action → JSON schema → 模型档（fast/quality）→ temperature/max_tokens`（`background.js:358-381, 402-403, 439-445`） | `nt_agent/presets.rs` trade 能力链（`extract_rfq` / `match_price` / `build_quotation` / `draft_reply`）+ gateway `model_router` | 强化：把「动作 → schema → 档位 → token 预算」固化为 trade agent 动作表 | `nt_agent` / gateway |
| M8 | 产品库：双语字段别名归一化 + 子串打分 + 置信度阈值 0.42 + 备选（`background.js:183-261`） | `nt_act_trade/capabilities/product_matcher.rs`（**已有**，`fuzzy_threshold` 0.6 + 分类加权）；`nt_trade_kb/nt_store.rs:290 lookup_price`（**精确 SQL**）+ `:110 cite()` + `:765 citations()` | 强化（且**扩展那套更弱**，见 §4 A-2）：价格/规格一律走 `nt_trade_kb` 的确定性查询 + 出处 | `nt_act_trade` |
| M9 | **自演化知识卡**：候选卡（必带 `evidence_message_numbers` 引用）→ 人工勾选确认 → 只检索 `approvedByUser` 项 → `useCount` 微权重（`background.js:594-607`、`panel.js:770-896`） | `nt_memory_kb/nt_memory_write_guard_fallback.rs`（写前确定性检查 + fail-closed）；`nt_memory/evidence_ledger/mod.rs`（证据 + 权威 + fail-closed 完成度）；`nt_trade_kb/nt_store.rs:765 citations()`；`nt_memory_confidence.rs:168 DecayConfig`（衰减/置信，**比 `useCount*0.01` 强**） | 强化：**零件齐全但未串成链** —— 缺「人工确认」这一段与「只检索已确认」这一段 | `nt_memory_kb`（`kb_core` 有 8+ 活消费者：graphify / babeldoc / yopedia / historian / entry.approval …） |
| M10 | 本地匿名化（邮箱 / 电话 / 银行 / 客户名 → 语义占位符）后经人工确认才出网（`panel.js:776-791, 795-805`） | `nt_shield_core/redaction.rs:59-60`（email / phone / ipv4 / ipv6 PII 正则 + 20 余条 secret 正则）；`nt_io_provider/common/privacy_guard.rs:1-20` 出网隐私守卫（按 provider 信任级别 fail-closed 阻断） | 强化：**我方更严**（按信任级阻断）；可补的是「语义占位符 + 人工确认预览」这一层 | `nt_shield` / `nt_io_provider` |
| M11 | 只填不发 + **消息级 `userInitiated` 闸门**；填入后**回读前 20 字校验**（`content_multi.js:94-101, 404-432, 505-519`） | `l6_meta/nt_approval.rs:7-12`（`ApproveGate` / `ActionType` / `ApprovalMode` 审批门）；`nt_trade_email.rs:248 create_draft` + `:281 can_send` | 强化：审批门加「聊天草稿填入」动作类型；**回读校验可作为门的效果自证**（对应「新门必须先证明自己会失败」） | `nt_approval` / `nt_act_trade` |
| M12 | 对话记忆键 `platform|host|chat` + 版本化 schema + 120 条上限（`background.js:713-759`） | `nt_memory_lead.rs:45 Lead`（实体存储）+ `nt_trade_store.rs`（持久化层）+ 既有 schema 版本机制 | 强化：键构造与版本迁移复用既有机制 | `nt_act_trade` |
| M13 | 批量切分（60 条 / 12000 字符 / 重叠 4）+ 候选归并去重（归一键取最高重要度）（`panel.js:836-872`） | `l2_perception/nt_core_code_search.rs` `context_bundle()`（同原语）；`nt_trade_kb` ingest 分批 | 强化 | `nt_core_code_search` / `nt_trade_kb` |
| M14 | 离线授权：P-256 ECDSA 验签 + 设备绑定 + 过期 + 产品匹配（`background.js:782-851`） | NeoTrix 有审批门与策略治理，**无离线许可签发/验签**；`nt_shield` 有密钥管理但非许可体系 | **新增**（商业化场景才有价值，当前无需求 ⇒ §5 账本 intake） | 无 |
| M15 | 阶段/意向靠正则关键词判定（price→询价、discount→压价…）（`background.js:97-145`） | `nt_memory_lead.rs:37-41` `LeadStage` + `LeadQuality`（结构化阶段机，**比正则强**）；`nt_trade_kb/nt_stages.rs` | 强化：正则只作兜底 | `nt_act_trade` |

## §2 接线（生产代码，本会话完成）

**接线对象 = M2（角色判定证据链 + fail-closed）在询盘捕获面的落地**——这是扩展里唯一
「NeoTrix 完全缺失、且在自有业务域立刻会咬人」的原语：把业务员自己说过的话当成客户需求，
会让询盘质量评分（`score_lead`）整体失真，且事后不可察。

### 2.1 落点（全部在既有节点内，零新建平行模块）

| 文件 | 改动 |
|---|---|
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs` | 新增 `TurnRole` / `RoleEvidence` / `ConversationTurn` 三类型 + `UNKNOWN_ROLE_RATIO_MAX` 常量 + `lead_source_channel` 映射 + `LeadManager::capture_conversation_lead`；`Lead` 加 `#[serde(default)] role_evidence: Option<String>`（判定依据可追溯） |
| `neotrix-core/src/l1_action/nt_action_facade.rs` | L1 facade 转出新类型（**跨层引用的唯一合法通道**） |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/nt_api_leads.rs` | **运行期消费入口**：`POST /v1/trade/leads/conversation`（解析带角色轮次 → `capture_conversation_lead` → 落既有 `trade_customers` 表）；⛔ 原提的 `orchestrator.rs` FT02b 入口因**零生产消费方**已撤回 |

### 2.2 三条硬规则（与扩展同精神，Rust 重写，非逐字移植）

1. **买家消息 = 需求面** ⇒ 进 `Lead.inquiry_text`；业务员消息 = 己方历史 ⇒ 进 `interactions`（`direction` 用仓内既有 `inbound`/`outbound` 口径）。
2. **角色未确认即丢弃**（`TurnRole::Unknown`）：既不进需求面也不进互动记录，只计数 —— **本模块不提供「从文本猜角色」的入口**。
3. **未知占比 > 25% ⇒ 拒绝建线索**（返回 `Err`）；没有任何买家消息 ⇒ 同样拒绝。宁可一个线索都不建，也不建脏线索。

判定依据（`platform_marker` / `declared` / `unresolved` 计数 + buyer/seller/unknown 计数）写入 `Lead.role_evidence`，事后可追溯。

### 2.3 验证与运行期接线（G-1 已闭合）

- 单测 5 条（含边界：未知恰为 25% 放行），断言写成「去掉守卫必红」形态。
- 变异证据（两次，各一次）：① 去掉「未知占比超限即拒绝」⇒ 对应用例**见红**；
  ② 去掉「无买家消息即拒绝」⇒ 对应用例**见红**；两次还原后均 **5/5 绿** ⇒ 守卫**能被触发**。
- **运行期消费点（G-1 闭合）**：`POST /v1/trade/leads/conversation`
  （新文件 `neotrix-core/src/l1_action/nt_io/nt_io_web/nt_api_leads.rs`，路由注册于
  `nt_io_web/server.rs`）—— 请求体带**角色标注**的对话轮次 → 调 `capture_conversation_lead`
  → 落库到既有 `trade_customers` 表（`status=Lead`，`tags` 带 `role_layered` 与角色证据，
  `interactions` 按 inbound/outbound 分层，`notes` 只存买家需求面）。
  **失败语义**：角色/依据/来源不认识、对话为空、未知占比超限、无买家消息 ⇒ **400 且不写库**
  （fail-closed）；贸易存储不可用 ⇒ 503；落库失败 ⇒ 500。**绝不伪装成「空数据」。**
  ⇒ 规则从此有**真实运行期调用方**（HTTP 流量过门），不再是「只有导出的函数」。
- ⚠️ **G-2 未动**：`nt_io_web/api.rs:1998-2002` 的互动记录 `direction` 缺省值是 outbound ——
  客户询盘若未带 direction 会被记成己方动作（与 §2.2 同族缺陷）。
  **本轮刻意不改**：改活 API 默认值是行为变更，须用户裁定。

## §3 接线不做（明确边界）

- **不做浏览器扩展 / 不接 DOM 抓取**（M1）：NeoTrix 已有 `nt_io_browser_engine`（CDP，`BrowserAction` 覆盖 click/type/fill/get_text）与 `real-window-probe` skill；再造一套选择器适配层 = 平行适配器，违反 R-P42。
- **不做 LLM 供应商直连**（M7 的 provider 部分）：已有 `nt_io_provider` gateway（信任分级 + 隐私守卫 + 熔断 + healer）。
- **不做离线许可签发**（M14）：无商业化需求 ⇒ 账本 intake，不建。
- **不在 `salesperson_profiling.rs` 落语言锁**（M5）：该文件 `generate_profile` 实测**零生产消费者**（全仓仅本文件测试调用）⇒ 在零消费者节点上做增强 = 造第二个没人用的功能。此项**只记设计**。
- **不移植 JS 代码**：无 LICENSE ⇒ B10.4 禁止逐字取用；本节 Rust 实现为**按设计意图重写**。

## §4 反面教材（记录真伪用，不可照抄）

| # | 现象 | 证据 | 为什么不能照抄 |
|---|---|---|---|
| A-1 | **构建期常量短路成死开关** | `background.js:57 DEVELOPMENT_LICENSE_BYPASS = true` ⇒ `getLicenseStatus` / `saveLicenseKey` / `clearLicenseKey` 三个函数全部短路（`782-803`），而文档仍写「未授权不能生成回复」 | 正是 LESSONS-2026-10-08 **L7（设置里的开关可能被构建期常量短路成死开关）**；开关要么不引入，要么引入即有**能证明它会失败**的用例 |
| A-2 | **价格靠子串打分 + 阈值** | `background.js:239-261 scoreProduct`（子串命中即加分，阈值 0.42） | 与 `nt_trade_kb/mod.rs:1-20` 的自述直接冲突：「价格表是结构化目录，对它做向量/模糊检索必然出错 —— 模型会把 DN50 的价报成 DN65 的」。⇒ **价格/规格一律走确定性查询 + 出处** |
| A-3 | **产品合并静默覆盖** | `background.js:208-217 mergeProducts` 用 `{...old, ...new}` 覆盖同名字段 | 后写静默盖掉前写，无冲突检测、无出处 |
| A-4 | **检索无 ground truth** | `background.js:594-607 findRelevantKnowledge` = `haystack.includes(term)` 子串命中 ×2 + `useCount*0.01` | 子串匹配 + 无标注 ⇒ 无法评估；我方 `DecayConfig` / `citations()` 已是更强口径 |
| A-5 | **提示词膨胀** | `background.js:286-382 buildSystemPrompt` 的 common 段约 50 行硬规则 + 每动作再叠 schema | 与 NTS-F05（提示词治理）相悖；规则应随动作进 schema，而非堆在系统提示 |
| A-6 | **硬编码产品标识漂移** | `background.js:816` 校验 `payload.product !== "whatsapp-reply-assistant"`，而 `manifest.json:3` 名字已是「多平台外贸回复助手」 | 正是 LESSONS-2026-10-08 **L2（硬编码资源标识会漂移）**；产品标识应单一事实源 |

## §5 演化账本 intake（无活调用点的候选，不丢弃）

按 B10.2：无活调用点的模式**不丢弃**，降级记入账本，等需求出现再取。

| 候选 | 内容 | 触发条件 |
|---|---|---|
| I-1 | 角色判定的**几何证据链**（位置比值双阈值带 + 文本匹配内层元素 + 祖先容器不超视口） | 当 NeoTrix 需要从**渲染后的 UI**（而非结构化 API）判定角色时 |
| I-2 | 离线许可签发/验签（P-256 设备绑定） | 出现商业化分发形态时 |
| I-3 | 输出**语义级**自修（带上一轮回答重问：非法 JSON / 空结果 / 语言不符） | `ResponseHealer` 旁需要语义通道时（当前只有语法级） |
| I-4 | 语言优先级锁（设置 > 买家 > 短确认继承 > 写后校验） | trade agent `draft_reply` 真正接上模型调用时（`presets.rs` 目前只有能力卡，无执行体） |

## 附：与既有吸收记录的关系

- 与 `ABSORPTION-AUTOREPLY-2026-10-16.md` 同域（销售侧回复助手），但**不重叠**：auto-reply 是桌面视觉自动回复，本件是**聊天文本侧的角色分层与 fail-closed**。
- `nt_act_trade` 的采购侧（询价单 / 采购申请单 / 比价）与本件的销售侧（客户聊天 → 回复草稿）是**两个方向**，本件只补销售侧的角色可信度缺口。

## §6 变更记录

| 时间 | 事项 | 证据 |
|---|---|---|
| 2026-10-21 | 接线落地（`nt_memory_lead` + `nt_action_facade` + `nt_io_web/nt_api_leads.rs` 运行期端点） | 单测 5 条；`nt_lock_audit.py` 扫描 `neotrix-core/src` = 0 处可疑 |
| 2026-10-21 | 变异证据（两次，各一次）：① 去掉「未知占比超限即拒绝」⇒ `test_capture_conversation_lead_rejects_when_unknown_ratio_exceeds_limit` **见红**；② 去掉「无买家消息即拒绝」⇒ `test_capture_conversation_lead_rejects_when_no_buyer_message` **见红**；两次还原后均 **5/5 绿** ⇒ 守卫**能被触发**（非「结构上不可能失败」的门） | 离仓 harness（`/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_lead_harness`，按行号原文抽取 `nt_memory_lead.rs` 的新代码） |
| 2026-10-21 | 离仓 harness 扩到 **9/9**（仓内 9 条新单测逐条镜像：5 条规则 + 4 条 API 解析/契约）⇒ 绿；变异①「去未知占比超限即拒绝」⇒ **2 条 FAILED**，变异②「去无买家消息即拒绝」⇒ **1 条 FAILED**，还原后 9/9 绿且 `lib.rs` 字节一致 | 离仓 harness（`/private/var/.../opencode/nt_lead_harness`）|
| 2026-10-21 | **仓内类型面**：`cargo check -p neotrix --lib` = **rc=0**（干净检出 + 本窗文件 + 他窗 2 处编译必需修补，仅沙箱）⇒ 仓内可编译 | `git worktree add --detach … HEAD` 沙箱，2026-10-21 17:30:04 |
| 2026-10-21 | 落账：SIM-72 登记表行（末尾追加）+ 蓝图 D-13 索引表新增一行 | `docs/architecture/sim/SIM-PROTOCOL.md §5` · `docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md §16` |

## §7 证据与引文（逐条 file:line，2026-10-21 立引文纪律后补记）

> 纪律来源：AGENTS.md「吸收引文纪律」（2026-10-21）—— 深吸收**当场**把逐条引文写进
> `docs/architecture/absorption/` 的**仓内**文档，⛔ 不留在 `docs/notes/`（实测：ts 批次 221 行
> 引文底稿在清理 `notes/` 时被误删且不可复原 ⇒ 映射复核只能验到「文件层」）。
> 门：`python3 plugins/scripts/ops/nt_absorption_evidence_gate.py --dir docs/architecture/absorption`。
>
> **来源性质**：本地目录 `/Users/neo/Downloads/multi-platform-trade-reply-assistant-v1.5.9(10)`，
> **无 URL、无上游仓库、无 LICENSE**（`INSTALL_AND_LICENSE.md` 是安装与授权说明，不含许可授予条款）
> ⇒ 按 **NTS-B10.4 只取设计、不取逐字代码**；下表「外部」列的行号是**该包内文件**的行号，
> 「落点」列是**我方仓内**文件行号（落点文件真实存在，门会逐条校验）。

| # | 机制 | 外部证据（包内 file:line） | 许可 | 我方落点（仓内 file:line） |
|---|---|---|---|---|
| E1 | 角色**只由证据**判定（平台标记 > 位置几何 > class token），**绝不从措辞推断** | `content_multi.js:556`（身份判定入口）· `background.js:570`（校验不过即停止分析） | 无 LICENSE ⇒ 只取设计 | 落点 `neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs:93`（`TurnRole`）· `:105`（`RoleEvidence`） |
| E2 | 身份冲突率 > 25% ⇒ **拒绝分析** | `content_multi.js:591`（冲突计数 + 阈值） | 无 LICENSE ⇒ 只取设计 | 落点 `neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs:125`（`UNKNOWN_ROLE_RATIO_MAX = 0.25`）· `:311`（超限即拒绝） |
| E3 | 无法确认身份的消息 ⇒ **丢弃**，不送模型 | `content_multi.js:600`（丢弃分支） | 无 LICENSE ⇒ 只取设计 | 落点 `neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs:309`（未知计数）· `:373`（未知轮次不进需求面也不进互动记录） |
| E4 | 买家/己方**分层**落库（需求面 vs 己方历史） | `content_multi.js:556`（左右气泡分流） | 无 LICENSE ⇒ 只取设计 | 落点 `neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs:318`（买家文本 ⇒ `inquiry_text`）· `:376`（方向 inbound/outbound） |
| E5 | 判定**依据**留痕（可事后追溯与纠错） | `content_multi.js:597`（依据来源枚举） | 无 LICENSE ⇒ 只取设计 | 落点 `neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs:69`（`Lead.role_evidence`）· `:347`（依据摘要） |
| E6 | 规则做成**代码守卫**而非提示词 | `background.js:328`（提示词侧同款约束）＋ `background.js:570`（代码侧兜底） | 无 LICENSE ⇒ 只取设计 | 落点 `neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs:299`（`capture_conversation_lead`）· `neotrix-core/src/l1_action/nt_io/nt_io_web/nt_api_leads.rs:144`（HTTP 端点） |
| E7 | 对话捕获的**运行期接线**（规则不只停在定义） | `background.js:570`（分析前的身份校验门） | 无 LICENSE ⇒ 只取设计 | 落点 `neotrix-core/src/l1_action/nt_io/nt_io_web/nt_api_leads.rs:245`（运行期调用点）· `neotrix-core/src/l1_action/nt_io/nt_io_web/server.rs:702`（路由注册） |
| E8 | 跨层引用的**唯一合法通道**（我方既有纪律，非外部） | — | — | 落点 `neotrix-core/src/l1_action/nt_action_facade.rs:154`（L1 facade 转出三类型）· `neotrix-core/src/l1_action/nt_io/nt_io_web/mod.rs:2`（模块声明） |

**反面教材的外部行号索引**（详见 §4 表）：`background.js:57`（`DEVELOPMENT_LICENSE_BYPASS = true`
⇒ 授权校验整体短路，A-1）· `background.js:239`（子串打分 + 阈值，A-2）· `background.js:208`
（产品合并静默覆盖，A-3）· `background.js:594`（无 ground truth 的检索，A-4）· `background.js:286`
（提示词膨胀，A-5）· `background.js:816`（硬编码产品标识，A-6）。

**文件指纹**（sha256 前 16 位，2026-10-21 实测，源目录只读校验）：见 §0。


## 证据

- 落点：neotrix-core/src/l4_emotion/nt_memory/nt_memory_lead.rs:1
- 落点：neotrix-core/src/l1_action/nt_action_facade.rs:1
- 落点：neotrix-core/src/l1_action/nt_io/nt_io_web/nt_api_leads.rs:1
- 落点：docs/architecture/sim/SIM-PROTOCOL.md:1
- 落点：docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md:1
- 落点：plugins/scripts/ops/nt_absorption_evidence_gate.py:1
- 参考 https://github.com/neo-trixs/NeoTrix
