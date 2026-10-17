# 吸收记录：DSH 生态 12 源批量初筛 + Neobot 重构可行性 verdict（2026-10-13）

- **入参**：用户粘贴 12 URL（10 + 2），`plugins/skills/external-absorption/SKILL.md` URL-only 熔炼模式（NTS-B10）
- **零克隆**：12/12 README `raw.githubusercontent.com` 200（全 main 分支），0 clone
- **stars 第三方对账**：shields.io JSON 12/12 成功（见 §1）
- **本会话零代码**：他窗构建曾并行 + R-P79（新增必须同 session 消费者）⇒ 只落记录与 verdict，熔炼实施走路线图
- ** grounding 方式**：README 全文读（awesome 榜单 1.3MB 只取 22 分类骨架）+ LICENSE 首字节实读 + Neobot 侧 `rg -c` 无截断计数 + 定义行开码核实

---

## 1. 信号与许可真值表（B10.4 唯一硬停项）

| # | 源 | stars | LICENSE 实测 | 吸收约束 |
|---|---|---|---|---|
| 1 | dsh-tauri/deepseek-harness-desktop | 3k | **MIT + 非商用附加条款**（README §License 明写"MIT，附加非商用条款(./LICENSE.details)"，LICENSE 文件本身 MIT 文本） | ⚠️ 设计级 only（与 BATCH-18 的"1 非商用"同处置） |
| 2 | omdsh-dev/DSH-better-sidebar | 4.1k | MIT | 代码可熔炼 |
| 3 | thinkany-ai/douchat | 130 | **AGPL-3.0**（另售商业许可） | ⛔ 设计级 only，零代码 |
| 4 | dataelement/dsh-desktop | 14k | MIT | 代码可熔炼 |
| 5 | ANDRETRIPOL/OpenGhost | 264 | MIT | 代码可熔炼 |
| 6 | hikariming/dshfind | 303 | **无 LICENSE 文件**（7 变体全 404；package.json 无 license 字段声明，README 无许可节） | ⛔ 设计级 only |
| 7 | dsh-market/dsh-market | 6.3k | MIT | 代码可熔炼 |
| 8 | awesome-dsh-plugin/awesome-dsh-plugin | 19k | CC0-1.0（榜单本身；所列插件各守其许可） | 数据可用，代码不搬 |
| 9 | nightly-labs/openbot | 533 | **PolyForm Noncommercial 1.0.0** | ⛔ 思想级（上轮 NEOBOT-ECOSYSTEM 已判，本轮维持） |
| 10 | CopilotKit/openmuse | 4.8k | MIT | 代码可熔炼（上轮已判，本轮补新机制） |
| 11 | Ebony-Vinyl/dsh-our-free-model | 12k | MIT | 代码可熔炼 |
| 12 | FeiZhuLulu/DeepSeek-Bot | 1.4k | Apache-2.0（+ NOTICE 第三方清单） | 代码可熔炼 |

**去重声明**（2026-10-12"按目录形状去重"纪律）：openbot / openmuse / douchat 上轮（ABSORPTION-NEOBOT-ECOSYSTEM-2026-10-08）已筛 ⇒ 本轮对三者只补**新读到的机制**（openbot FIFO/压缩记账/take-control 同会话；openmuse 活动账本/SQL leases/clarify 卡/目标追踪），不重复吸收。

---

## 2. 先正名：Neobot 已存在（71 文件核，非空白）

`crates/neotrix-neobot`（Cargo.toml 自述：local-first personal agent app core，已吸 OpenMuse/openbot/cumora；SQLite + fail-closed gateway + EngineAdapter，无 Docker/Postgres/cloud 依赖）现有：
`nt_agent/engine/provider/routing`（`fallback_row` 按端点降级已存在）、`nt_output_distill`（`distill_output/is_degraded`）、
`nt_cost`（`UsageLedger/DayUsage/totals/record/load/save`）、`nt_capability_market`（市场=能力树查询投影，许可缺失不可上架）、
`nt_plugins/nt_op_plugin`、`nt_routine`、`nt_handoff`（⚠️ 他窗 WIP，禁碰）、`nt_mcp_bridge`、`nt_gateway`（环回绑定）、
`nt_channel_dispatch`（outbox）、channels（telegram/wecom）、`nt_computer`、`nt_prompt_guard`、`nt_quota_probe`。

⇒ 用户问题"能否重构一个 Neobot"的真实含义只能是"**补齐到完整可用产品形态**"，不是从零造核。

---

## 3. 核 vs 壳：12 源的生态位判定

12 源中 **8 个是寄生在上游 deepseek harness runtime 上的壳/插件/市场/榜单**（Tauri 桌面壳、Electron 桌面壳、sidebar 插件、market 插件、awesome 榜单、dshfind 社区站、免费模型插件、bot 插件），只有 **douchat / OpenGhost / openbot / openmuse 是自带 agent 核的完整产品**（后两者上轮已吸）。

⇒ 因果方向：**壳的经验重构不出核**（壳恰恰是因为没有核才寄生）；反过来，Neobot 的核可以用壳验证过的产品化机制补齐。这就是 verdict 的总纲。

---

## 4. 熔炼矩阵（Source | Pattern | Neobot 映射 | 判定 | 许可依据）

### 4.1 可熔炼（MIT/Apache/CC0，有消费者）

| 源 | 机制（读自 README 章节） | 映射 | 判定 |
|---|---|---|---|
| dsh-market | host-aware 发现：`engines.dsh` 声明不符才隐藏，**未声明/畸形/GitHub-only 永不猜不兼容**（fail-open 展示） | `nt_capability_market`（已有许可门，补"展示层 fail-open + 安装层 fail-closed"双层语义） | 强化 |
| dsh-market | `cordis.patch.yml` 热禁用（HMR ~1s 生效）+ 重启失败恢复（Adjust plugins + detached helper + standalone 版同页）+ systemd 主进程才藏重启按钮（`INVOCATION_ID` 继承陷阱的精确检测） | `nt_plugins` + gateway | 新增（Tier 2，有消费者；`rg cordis|boot.*recover` 全仓 0 命中） |
| dsh-market | 日志脱敏导出（home 路径 + 凭证形状掩码）+ AI-fix 提示词自检（agent 先验明自己是不是被治的 harness，是则硬禁改 live composition，只能写 apply/rollback 脚本） | shield 审计面 | 强化（Neobot `redact` 18 命中已有，补"自检禁自改"判据） |
| dsh-desktop | Safe Mode（隔离剖面：官方 core bundles only，agent/会话/模型可用；`--safe-mode` 启动开关；按证据指认肇事插件） | market + gateway | 新增（`safe_mode` 0 命中） |
| dsh-desktop | `.dshpreset` 可移植包（冲突检查 + 安装前信任警告 + 跨机迁移） | `nt_capability_market`（零第二真源纪律下做"导出/导入视图"） | 强化（`preset` 6 命中已有，补信任警告语义；开码确认非空口号前不标完成） |
| dsh-desktop | 配对桥（Harness 留随机环回端口；手机走**独立配对桥**；临时口令 5min 内存；断开即失效会话；Cloudflare/Pinggy 双隧道） | `nt_gateway` | 新增（`pairing` 1 命中，需开码确认覆盖度） |
| better-sidebar | `ctx.betterSidebar` 服务化扩展（`registerTab/registerFileViewer`，内置 6 tab + 3 viewer 走同一 API，28+ 生态插件）+ 宿主版本对照预检（peer 范围 + 启动静默禁用 + 按 DSH 版本选插件版本对照表） | `nt_op_plugin/nt_plugins` | 强化 |
| our-free-model | 降级链（命名链 `combo:` + `fallback`/`round-robin`+N 轮粘滞 + 输出正文前失败整段丢弃） | `nt_routing/nt_provider`（`fallback_row` 按端点已有，缺**命名链抽象**） | 强化 |
| our-free-model | RTK 工具输出重写（请求发出前就地改 `tool_result`，git diff 实测 -90%）+ 按响应体形状判流式（header/内容不符不判死模型） | `nt_output_distill`（同原语，补按工具类型规则） | 强化 |
| our-free-model | 76 家 provider 注册表（Key 存本机 0600 settings.json，API 只回 `hasKey`+指纹；列表探测不花生成；Base URL/清单可覆盖）+ 本地网关双语（OpenAI + Anthropic `/v1/messages`，含客户端配方生成）+ 用量看板全本地 | `nt_provider` + gateway + `nt_cost`（UsageLedger 已有，差呈现） | 强化 |
| our-free-model | 应用内升级（下载→SHA-256→备份→原子替换→回读→热重载，任步失败回滚） | self-update 面（Lorca 同构已在 GrokBot 记录；Neobot 侧 `self-update` feature 存在， semantic 对齐待查） | 路线图（消费者待定，不强接） |
| DeepSeek-Bot | Chief 主 bot（高权管理其它 bots+群）+ 群 admin 默认应答+@直调+引用他聊作上下文 + Markdown 记忆 + SQLite FTS 聊天搜索 + 检查点（用户消息贴摘要旁）+ 用量页（按时间/bot/模型） | `nt_handoff/nt_routine/memory`（⚠️ handoff/routine 他窗 WIP，只记映射不动码）+ `nt_cost` | 强化（Apache-2.0；它自述学过 OpenMausBot 群回合——与昨日 MausBot 记录互证） |
| OpenGhost | 三档许可（Ask / Auto（限项目内+险步再问）/ Full）+ 审批卡 + 密钥 OS 加密 + **聊天级真加密锁**（非锁屏）+ 单聊成本统计 + notes 列表（agent 读、到话题自提、不擅动）+ AGENTS.md 项目指令 + Alt+Space 快聊 + mini 并行聊 | approval（三档正交于昨日 watching/grace 工作，衔接）+ config + cost | 强化/新增（`chat.*encrypt` 0 命中；`permission.*mode` 2 命中待开码确认） |
| openmuse（补） | 活动账本（plans/progress/input 请求/pause/resume/cancel/retry/approvals/receipts + SQL leases 恢复中断）+ clarify 生成卡 + 目标追踪（去重告警+失败退避） | routine/activity 面 | 强化（MIT） |
| openbot（补） | FIFO 队列（暂停/恢复/取消+崩溃安全持久）+ 上下文监控与自动压缩（压缩记账防悄悄加钱）+ take-control 同会话接管 | dispatch + cost | 强化（思想级，许可不变） |

### 4.2 设计级 only（4/12，零代码）

deepseek-harness-desktop（MIT+非商用附加：13 内置插件/运行时管理/档案迁移/shim/调度器/SSH 远端，形态可学）/
douchat（AGPL：联系人+私信移交+群 lead 分发+IM 通道+SOUL.md agent 文件，映射 handoff/routine 但禁碰他窗 WIP）/
openbot（PolyForm-NC，维持）/ dshfind（无许可：topic 聚合榜单/经验课/API 预算 reads，形态可学）。

### 4.3 不必（Tier 5 / 非机制）

- Tauri 2 / Electron 桌面壳 ×2：Neobot 无前端运行时（Rust+TUI/CLI），壳是整套新 Tier，重构 ROI 为负；只取其安全边界（环回随机端口、renderer 零 Node 权、contextIsolation、配对桥分离）——且这三条 dsh-desktop 已用散文写死，可直接当 checklist 用。
- awesome 榜单（22 分类骨架已取）：数据非机制；dsh-market 已用它作 curated allowlist（供应链门形态成立），Neobot market 若要种子另立铁路。
- OpenGhost 自绘引擎（43 种图形）：out of scope 明示。

---

## 5. Verdict：能够"重构"吗？

1. **从零复刻其中任何一家？不需要。** Neobot 的核（agent loop + provider + 网关 + 记忆 + 成本 + 市场 + 通道）已存在，12 源里 8 个恰恰没有核——用壳去"重构"核是因果倒置。
2. **补齐到完整桌面 agent 产品形态？能，清单已齐。** 12 源拼出产品化 checklist：安装/更新（含回滚）/插件市场（发现→安装→热禁用→恢复）/ Safe Mode / 可移植包 / 配对桥 / 三档许可+审批卡 / 单聊成本 / 用量看板 / 日志脱敏 / 版本预检。Neobot 侧对照：数据层（UsageLedger/fallback_row/distill/market 投影）多已有，**缺的是 4 个 New**（热禁用+重启恢复 / Safe Mode / 配对桥 / 聊天级加密）+ N 个强化。
3. **本 session 不写码。** 4 个 New 的消费者分别是 gateway/plugins/market/config——其中 handoff/routine 正被他窗改（30min 内 mtime），其余需 ART（何人消费、何时验证）先立；按 2026-10-09 教训"已建成无消费者是真瓶颈"，强接等于制造零读点。⇒ 全部标"路线图 + 映射就绪"，接手窗口按 Tier 2 逐个立项（每项 +单测先红后绿）。
4. **许可红线**：4/12（非商用附加 / AGPL / PolyForm-NC / 无许可）永不进生产代码；MIT/Apache 6 家熔炼时保留来源注释（R-P79 接线门延伸：经验记录不滞后于实现）。

## 6. 复核判据

| 判据 | 结果 |
|---|---|
| 零克隆取源 | 12/12 raw 200（main），stars shields 12/12；dshfind 7 许可变体 404（实测，非"没找"） |
| 许可真值 | 12/12 有出处（首字节实读；douchat AGPL / openbot PolyForm-NC / Tauri 附加非商用 / dshfind 无文件） |
| 否定断言 | `rg -c` 无截断计数（safe_mode 0 / cordis 0 / boot-recover 0 / chat-encrypt 0）；正计数项（preset 6 / redact 18 等）**未开码确认覆盖度** ⇒ 在 §4 标"待确认"，不算完成 |
| 他窗纪律 | 全程零 cargo；`human_approval.rs` 等干净文件未碰；新文件仅本记录 + docs/notes/（gitignored，不会被 clean 吃） |
| 不提交 | 共享 index + 他窗 30+ WIP ⇒ 只留工作树 |

## 8. 补筛 X2（2026-10-13 本窗，12→14 源）

| 源 | stars | 许可 | 机制（读自 README） | 判定 |
|---|---|---|---|---|
| SouravBeraAkaSpeed/xiryn | 65 | MIT | 开源个人 agent：每 agent 独立 Docker Linux 桌面；单 SQLite 落盘；vault AES-256-GCM + OS 持钥、agent 只见掩码（"Visa ···· 4242"）、凭据站点绑定防钓鱼、OTP 经 Telegram 直进 vault；Telegram 轮询（无隧道）；squad 指派；一次性机器 vs 记忆分离；take-over/hand-back；登录·支付·验证码处停手交屏 | **已覆盖确认 + 设计强化**：轮询早已有（`nt_channel_telegram.rs:293 getUpdates/POLL_TIMEOUT 25s`，开码核实）；vault 掩码/站点绑定/OTP 路由补 `key_env` 纪律的 UX 侧（Rust 侧记 design-only，不搬 Node 代码）；Docker-per-agent = Tier 5 不做 |
| BerriAI/agentchat | 23 | MIT | Python 多通道 SDK：通道无关 core + per-channel adapter（Slack socket/Teams/iMessage/WhatsApp/Discord）+ `conversation.id → session` 映射 | **已覆盖**：Neobot `nt_channel{,_telegram,_wecom,_serve,_dispatch,_cmd}` 同构；Python 码不可入 Rust crate，只认形状一致，不新增 |

X2 结论：0 New。价值在"独立第三方确认 Neobot 形状与 field 一致"（轮询/squad/adapter 三处开码对上），不是新能力。

## 9. 补筛 X2b + RTK 对照升级（2026-10-13 本窗）

| 源 | stars | 许可 | 判定 |
|---|---|---|---|
| rtk-ai/rtk（master 分支；main 404） | 83k | Apache-2.0 | **对照升级已落码**（见下） |
| QingYunA/answer-me-with-html | 3.2k | MIT | 设计参考，不落码（skill 契约形态待 grounding；op-plugin 多 op + skill frontmatter 已有同构） |

### rtk-ai/rtk 取到的机制（README 实读 599 行，正文非转述）

- 四策略：Smart Filtering / Grouping / Truncation / Deduplication；100+ 命令逐命令表。
- 关键行：`git status` 分组计数、`git log` hash/author/subject、`git diff` 减 context 去头、
  add/commit/push → 确认行（`ok abc1234`）、测试 runner 全系 failures-only、
  `docker ps`  essential 字段。
- 诚实口径（方法论级）：百分比可信、绝对 token 数为估算（bytes/4，无分词器）；
  账单稀释链（输出字节只是输入一部分，输入只是账单一部分）；hook 改写一次、prompt cache 照常。
- 形态：单 Rust 二进制、hook 预执行改写、`rtk gain` 看板。

### 对照后对本窗 RTK 的修正（`nt_output_distill.rs` +153 行，14/14 绿，双变异见红复绿）

1. 原 R1–R3 定性为**通用卫生**（压空/哈希/折叠），不是真正的上游语义 —— 记录在案，不删（仍有用），但不准再自称"RTK 完整实现"。
2. 新增 R4 `compact_git_status`（分组计数，fail-open 显示）+ R5 `test_failures_only`
   （有失败证据才丢 ok 行；汇总永远保留；runner 用显式表防 "latest" 误伤）。
3. `saved_ratio` 补稀释链注（输出字节比 ≠ 账单比）。
4. **刻意不取**：确认行伪造（`ok abc1234` 需执行上下文，离线文本变换伪造即撒谎）、
   100+ 命令矩阵（Tier 4，按需逐个加，不一次吞）。

## 10. P2 实施记录 + 一次**刻意回退**（2026-10-13 本窗）

### 已落地
- **P2-1 用量看板读视图**（`nt_cost.rs` +141，10/10 绿，双变异见红复绿）：
  `model_rows(窗口)` 跨天同模型聚合 + `render_usage` 文本看板（token 汇总 + 缓存
  命中率 + 按模型明细）。两条纪律：空账本**明说空**（不打印一排 0，否则被读成
  "花钱了但归零"）；看板**只呈现 token**，不含费用（计价口径走 Budget，两套口径
  混页会让数字显得互证）。

### 已回退：P2-2 SafeMode（config 字段方案）
- 方案：`NeobotConfig` 加 `safe_mode` + `lookup_enabled_mode` + 三态报错区分
  （safe_mode / disabled / unknown）。
- **实测破坏面：9 文件 27 处 E0063**，其中 **6 个文件是他窗 WIP**
  （nt_budget/nt_channel_dispatch/nt_channel_serve/nt_handoff/nt_routine/nt_http_engine）。
  `#[serde(default)]` 只护反序列化，**不护 struct literal** ⇒ 32 个构造点全量破坏。
- 处置：**整体回退**（nt_config/nt_plugins/nt_agent 三文件逐 byte 回 HEAD，
  `git status` 仅剩 nt_cost；safe_mode 零残留）。按 AGENTS.md「不碰近 10min 内
  他窗改动的 .rs」+ 2026-10-09 教训「无定点不强接，强接只会制造新的破坏面」。
- **正确做法（留给树干净后）**：不进 config 结构体。走 CLI 参数 → run 循环已有
  入参（`neobot run --safe-mode` → 已在手边的 execution context），或
  patch 文件加 `origin: safe_mode` + 退出清理（需先定崩溃恢复语义）。两种都需
  先确认占用者（nt_agent/nt_config 的构造点所有者）同意字段演进。
- 教训入账：**给共享 crate 的核心 struct 加字段前，先 `rg "StructName \{" 数
  构造点并交叉 `git status` 归属**——本窗直接编译才发现，若在脏树上强修 27 处
  就是一次大规模夹带。

## 7. 接手路线（按优先级）

1. P0：dsh-market 热禁用+重启恢复 → `nt_plugins`（Tier 2，有独立消费者：Safe Mode 复用同一 patch 语义）。
2. P0：三档许可（Ask/Auto/Full）→ 与昨日 ApprovalManager watching/grace 会师（同一文件，串行做）。
3. P1：配对桥 → `nt_gateway`（消费者：desktop 通道未定案前记 design-only）。
4. P1：降级链命名抽象 → `nt_routing`；RTK 规则 → `nt_output_distill`（纯强化，有单测位）。
5. P2：Safe Mode / 可移植包信任警告 / 聊天级加密 / 用量看板呈现。
