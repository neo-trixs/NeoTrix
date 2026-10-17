# 去 DSH 完整实施方案（对标论证重构版，2026-10-14）

> 主令：用户（主）全权授权——①时间门全销（7 天窗口已代之以回放电池）；
> ②对标 GitHub bot/code 产品充分论证；③重构完整实施方案，终局 = neobot
> 去 DSH、架构可用。方法论：researcher L3（检索 3 批 11 查询 + 一手源 6 份，
> 仓库级逐条 grounding，见 §1）。
> 判据惯例：✅ 采纳/维持 🟡 条件采纳/延期 ⛔ 不采纳（附理由）；“未实证”三字处即开题。

## §0 现状基线（本方案的起点，不重复论证）
- R0/R1（含 B1/B2/B3）/R4a/P0-4/GAP-1/2/3/M3-a/null/首扇 ✅ 全闭环；
  全量 1033+0 / 1063+0。R1 形式出口 = 回放电池（代窗口）。
- 阻塞：R2 根治（hub 他窗 WIP）、bin 断裂（`289a969ba` 成环，候决——
  本方案 §5 直接给出主决断）、T5/key 等待。

## §1 对标源（URL→事实账本；仓库路径均经 raw/API 逐条验活）
| # | 产品 | 一手事实（引用点） | 源 |
|---|---|---|---|
| S1 | OpenClaw（agent loop 文档） | 序列化 per-session run：intake→组装→推理→工具→流→持久化；per-attempt 超时 abort 该 attempt，fallback 领新预算，**用户取消停整个 run（含 fallback）**；`agent.wait` 只等不定停；terminal replay 防重放；逐响应 diagnostics facts；畸形 tool 调用“早前已 settle 且 host 作证未执行”则续跑一次；writer-claim（activeWriterRunId + 事务 fencing）+ SQLite 写队列；idle 看门 120s（cloud）/300s（self-host）；abort/disonnect/wait 超时三分 early-end；audit ledger 只投影元数据（不拷 prompt/参数/结果）；exec 审批门 | https://docs.openclaw.ai/concepts/agent-loop |
| S2 | Goose（Block，Rust） | `StateMachine{steps, cancel: CancellationToken, interrupted_step}`（`crates/goose-agent/src/machine.rs`）；中断合成 error tool 结果保回放（"Tool call was interrupted before completing"，rmcp）；`EffectUsage` 按 effect 取用量；tokio async 全家 | https://github.com/block/goose/blob/main/crates/goose-agent/src/machine.rs |
| S3 | Codex CLI（OpenAI，Rust） | `codex-rs/exec` 是 app-server 的薄客户端（JSONRPC：Thread Fork/Resume/Read、审批 elicitation、JSONL 事件处理器）；循环在 server 侧，CLI/TUI 不直跑模型 | https://github.com/openai/codex/blob/main/codex-rs/exec/src/lib.rs |
| S4 | LiteLLM（AI Gateway） | 网关 = Auth→Hooks→Router→SDK：virtual keys/teams、spend 管理、LB（simple-shuffle/least-busy/usage/latency）、fallback 重试、Redis/Postgres（keys/teams/spend）；SDK 负责 provider 变换 + 流 | https://github.com/BerriAI/litellm/blob/main/ARCHITECTURE.md ；https://docs.litellm.ai/docs/proxy/load_balancing |
| S5 | Langfuse（开源可观测） | traces/evals/costs 自托管（`langfuse/langfuse`）；与 LangSmith 对位，成本约为其 1/10 量级（第三方 2026-07 对比，引述值） | https://github.com/langfuse/langfuse |
| S6 | CLI 市场 | 四家（Claude/Codex/Gemini/OpenCode）2026-04 已趋同，差在 skills 与 agent harness 的深度；opencode 另有 `desktop` 包（仓库结构实证） | https://pub.towardsai.net/claude-code-vs-codex-cli-vs-gemini-cli-vs-opencode-the-real-differences-after-convergence-fe71401f3f8e ；https://github.com/sst/opencode |
| S7 | Fowler 绞杀榕 | 外立 facade，先并行后替代，增量 modernize（`StranglerFigApplication`）+ Azure 同构 | https://martinfowler.com/bliki/StranglerFigApplication.html |

## §2 方法论卡（外部范式 → 我方位置 → 裁决）
- **D1 取消**：S1（停整个 run 含 fallback + wait 不停）+ S2（中断合成 error 保回放）
  ⇒ 我方 C0–C4 + C2 取消行 + B1/B2/B3 与之**同构**（协作旗 vs CancellationToken
  只是 sync 纪律所致）。✅ 维持，无需改。
- **D2 超时分层**：S1（wait 只等 / attempt 预算 / idle 看门 120s-cloud + approval
  暂停预算）⇒ 我方：prompt_deadline（轮）+ hop 看门（跳，默认 120s 单发回落，
  与 cloud idle 同数**独立趋同**）+ ureq per-hop + bash/CLI 各杀。
  🟡 差一格：我方 ACP 审批等待**不暂停**预算（S1 暂停）→ 立票 R4b-UX（§6 T-R4b-1）。
- **D3 循环归属**：S3（exec 薄客户端 + app-server 真循环）+ S1（Gateway RPC
  `agent`/`agent.wait`）⇒ 我方 M3-b（DSH 整轮委托 + `/v1/turn` SSE）同构，
  且选 OpenAI-SSE 而非 JSONRPC（DSH 兼容，简单）✅ 维持；S1 的 wait+terminal-replay
  语义 → 立票 R4b（`agent.wait` 式轮询端点，§6 T-R4b-2）。
- **D4 网关**：S4（Auth→Router→SDK，virtual keys/teams，Redis/Postgres，spend 写库）
  ⇒ 我方（Bearer + RoutingEngine failover + SQLite ledger + cost 门）**同构收缩版**
  （单机本地优先，无 teams/Redis）。🟡 teams/多实例判**延期到 R6 后**（现在加是
  为不存在的多租户付费）；`honors_caller_tools` 显式 400（我方独有诚实项，保留）。
- **D5 成本可观测**：S5（traces + evals + 自托管）+ S4（spend 日志）⇒ 我方
  （SQLite ledger + run_facts + engine_breakdown）记账层同构，**缺 evals 与 UI**。
  🟡 evals 列 R+ backlog（§6 T-RX-1），不进 R2–R6。
- **D6 会话/持久**：S3（Thread Fork/Resume/Read 协议）+ S1（session lane 串行 +
  writer-claim fencing + outcome 对应物）⇒ 我方（convo + tasks + outcome_unknown
  永不重跑 + R3 copy-out 迁移）语义对齐。writer-claim vs 租约：我方单写者 + store
  锁已够，S1 的 fencing 为多写者设计 → ✅ 维持租约（简单且已证），不跟进。
- **D7 能力/插件**：S2（MCP rmcp 全家）+ S3（execpolicy + elicitation 审批）⇒
  我方（market + TOOL_ROUTES + antibody + Ask/policy 门）同构；S1 的畸形调用续跑
  一次 ⛔ 不采纳（我方 fail-closed 更严：Unknown 网关拒收，安全 > 聪明，R-P79 系）。
- **D8 桌面**：S6（opencode 自带 desktop 包）⇒ 我方 R4 路线（spike→伴侣→聊天→切流）
  方向一致；DSH 壳保留到 R5 后（逃生舱）与 S7 绞杀“先并行后替代”同律 ✅ 维持。
- **D9 迁移总法**：S7（facade + 增量）⇒ R0–R6 序列本身即绞杀实现 ✅ 维持；
  本方案只调 R1 出口（回放代窗口）与 R4b 输入（must-carry），不动总序。

## §3 十维打分（5 个真决策点；分/CI/一句依据；CI 宽处即二手源）
- **Q1 R4b 状态真源**：(A) 读 nth task 表 0.86±0.07（GAP-3 实证 + S1 receipt 教义：
  投递事实不读显示镜）；(B) DSH turn/end 0.41±0.12（已证伪：取消被吞 completed）；
  (C) S1 式 terminal-replay 端点 0.74±0.14（需新建，R4b 期）。⇒ **A + C 组合**
  （A 为真源，C 为 DSH 兼容面）。
- **Q2 网关规模化**：(A) SQLite 单机维持 0.83±0.08（本地优先 + 零运维 + 现行负载足够）；
  (B) S4 式 teams/Redis 0.52±0.15（为不存在的多租户付费 + 引入外部件）。
  ⇒ **A，B 延期 R6 后**。
- **Q3 长工具取消穿透**：(A) 协作旗（现状）0.84±0.07（sync 纪律 + 全链已验）；
  (B) S2 式 CancellationToken 0.55±0.13（要 tokio，與 `#![forbid]` 架构相冲，
  且需重写全部执行点）。⇒ **A**。
- **Q4 可观测 UI/evals**：(A) ledger+facts CLI 现状 0.71±0.10；
  (B) S5 式 traces+evals 0.68±0.16（好但大：新服务 + UI，R2–R6 外）。
  ⇒ **A 现行，B 列 R+ backlog**。
- **Q5 委派协议**：(A) OpenAI-SSE `/v1/turn`（现状/M3-b）0.82±0.08
  （DSH 兼容 + 已活验）；(B) S3 式 JSONRPC app-server 0.61±0.14
  （重写 DSH 侧 + 双协议维护）。⇒ **A**。

## §4 最优合成与差集（相对现状，只列增量）
- 维持：协作取消全链、sync 纪律、SQLite 本地账、task 表真源、outcome_unknown、
  fail-closed（Unknown/MCP 续跑不跟）、绞杀总序。
- 采纳（新票，§6）：T-R4b-1（审批暂停预算）/ T-R4b-2（wait+terminal-replay 端点）/
  T-R4b-3（跳超时 UX 面，B3 的 R4b must-carry 落地）/ T-RX-1（evals backlog）。
- 本窗即修：bin 断裂 парковка（§5 主决断，`#[cfg(any())]` 明示停用 + 指路，
  不删属主代码）。

## §5 主决断（用户=主已授权，本窗执行）
**bin 断裂（`289a969ba`）**：成环故无合法接线解；属主设计三选一未决。
决断 = `#[cfg(any())]` parked 该调用（默认 + gateway 档双绿，CI 格回绿；
属主 (a)/(b) 定后删 parked 行即复活，零残留）。非删除、非重写，
属主可单行 revert 本 parked（`git log -S parked-otel-b5`）。

## §6 执行票据（按序；门=单测+变异，既有纪律不变）
1. ✅ 本窗：bin parked + 验证（`--all-targets` 双档绿）。
2. T-R2-2：web_search/fetch 契约门（纯 nth 侧，R2 次扇）。
3. T-R4b-1：审批等待暂停 prompt/hop 预算（S1 D2 对齐；门：审批中不计时）。
4. T-R4b-2：`agent.wait` 式端点（runId 轮询 + terminal replay；门：重放一致）。
5. T-R4b-3：跳超时 UX（`NEOBOT_HOP_TIMEOUT_SECS` 透出/per-turn 覆盖；门：长轮可配）。
6. T-RX-1（R+ backlog）：evals 最小集（数据集 + 评分函数 + ledger 关联；不开工）。
7. R2 根治（待 hub 落盘）→ R3 → R4b（含 must-carry + T-R4b-1/2/3）→ R4c/d → R5 → R6。
8. T5/key/bin 属主项跟进（bin 属主定 (a)/(b) 后本 parked 自动退役）。

## §7 不确定性/开题（诚实区）
- S5 成本对比值引自第三方博客（次级源，CI 宽）；S6 趋同结论引自媒体比较
  （次级源）。核心架构断言全部一手（raw/API/官方文档）。
- opencode 会话 abort 实现未读码（API 列举止步于包级）；Q3/Q5 未依赖它，
  不影响结论。
- DSH 侧 `turn/end` 修正归属（neobot-dsh 仓）未在本方案内立票 —— 对端仓，
  待联席。

## §8 方法论执行记录（researcher L3 相位补齐，2026-10-14）
- **收敛判定（Phase 2.5）**：2/3 信号 —— 新颖衰减（第 3 批起重复“取消/网关/循环”
  已知位）+ 源类型耗尽（文档/仓库/博客/方法论齐）⇒ 停 Phase 2；
  查询 11 次，结果 ~40，独特方法论 8（D1–D8 + 绞杀）。
- **偏见自查（Phase 3.5）**：确认偏见（偏爱印证我方架构的源 —— 以 Q2/Q4 中
  明确给外部选项打高分的反例对冲）；幸存者偏见（全是大星项目，失败 postmortem
  未扫 —— 记为 gap，不影响已出结论）；源同质（美系大厂 + 英文，中文社区无此议题
  增量，记）；时间偏见（2025–2026 为主 —— 领域月级变化，恰当）；流行偏见
  （S6 只取存在性，不取其评分）。
- **矛盾 log（Phase 3.2）**：C1 上下文型已解（畸形调用续跑 vs fail-closed →
  本地真副作用场景下严胜巧，§2 D7）；C2 事实型已解（LiteLLM “Rust core”
  营销语 vs ARCHITECTURE.md Python 现实 → 只采信后者）；C3 测量型挂起
  （CLI 评分样本 n=1 —— 仅取存在性，未入打分）。
- **集成权重（Phase 4.5）**：Q1 的 A+C 经算为分层接口而非共混（A 真源 0.86
  主用，C 兼容面 0.74 按需 —— 共混公式给出 0.824 < 单 A，不硬凑 ensemble，
  如实记为“主 + 适配器”）。
- **KB 映射（Phase 5.5）**：确证 —— 路线图 R0–R6 绞杀总序、TICKET GAP-3、
  TODO 队列口径；扩展 —— R4b must-carry、跳旋钮文档；挑战并改写 ——
  7 天窗口（回放替代）、bin 接线（parked）；新增 —— 本档 + `hop_timeout_secs`。
- **不确定性（正式）**：UNC-DATA（S5/S6 次级源， severity 低，不影响架构结论；
  降级动作：evals 立项前重取一手）；UNC-NOVEL（opencode/H2 未深读，低，
  Q3/Q5 未依赖）；UNC-CONTRADICT 无（C1–C3 已处置）。
- **经验度量**：检索 11 / 一手源 6 / 仓库验活 9 路径 / 决策点 5 / 落票 8
  （1 本窗执行 + 6 后续 + 1 backlog）；根因签：RC-SOURCE×1（websearch 通道零回，
  切 anysearch）、RC-EXTERNAL×1（上游默认分支 `dev` 非 main）。
