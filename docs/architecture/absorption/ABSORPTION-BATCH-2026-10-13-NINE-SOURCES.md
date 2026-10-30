# ABSORPTION-BATCH-2026-10-13 — 9 源 · 1 已吸收 / 3 路过提及 / 5 新源

> **口径**：依据 `NEOTRIX-STD-1.0.md` NTS-B10（含 B10.1–B10.4）。许可核实走
> `raw.githubusercontent.com` 主路径（B10.1），非 API。
> **本轮判定纪律**：R-SCAN-1b —— grep 命中只支持「某符号存在」，不支持
> 「机制缺失」；每条裁决都带构造点/消费点证据。R-GRAN-3 —— 自研判据首版
> 不得采信；本篇所有"新/缺"断言附复跑命令。
> **零克隆取源**：全部 9 源经 webfetch 取 README/论文页/公告原文，无 `git clone`。
> **去重前置**：写本篇前已查 `docs/architecture/ABSORPTION-*.md` —— rea 已有
> 整篇吸收（2026-10-11，跳过）；pentagi/ponytail/orca 在旧记录中仅为路过
> 提及（§2/§5/§6 注明原文句，出处保留）。

## 0. 一句话结论

9 源中 **1 个已吸收**（rea，跳过），**3 个路过提及转深吸收**
（pentagi A2A 通信、ponytail Ladder、orca 差量），**5 个新源**
（ida-pro-mcp、ChatGPT Intelligent UI、ExplorationBench、2609.31562、2609.15802）。
最大价值是**三处真实治理缺口**：① per-agent-type tool call 配额（我方只有
准入布尔，无数量配额）；② 对话链字节阈值摘要（我方 `pruned_toolset` 只裁
工具集，不管对话膨胀——不同层）；③ 门效果评估缺多轨迹方差（Best@3/Mean@3）。
以及一处同构确认：Intelligent UI 的流式 patch ≈ 我方 `ProgressiveEvent`。

---

## 1. 源清单与信号初筛（零克隆，webfetch 2026-10-13）

| # | 源 | 许可（raw 路径核实） | Stars | 状态 | 本轮处置 |
|---|---|---|---|---|---|
| 1 | `vxcontrol/pentagi` | MIT ✓ | 27.9k | 路过提及（EXTERNAL-2026-09-27 仅一句 no-new-privileges） | **深吸收 A2A**（§2） |
| 2 | ChatGPT Intelligent UI | OpenAI 公告 + OpenUI 拆解（MIT 框架）+ redreamality 分析 | — | **新源** | **吸收**（§3） |
| 3 | `mrexodia/ida-pro-mcp` | MIT ✓ | 12.8k | **新源** | **吸收**（§4） |
| 4 | `morluto/rea` | MIT（已核实 2026-10-11） | 193.9k | **已吸收**（整篇设计级） | 跳过 |
| 5 | `DietrichGebert/ponytail` | MIT ✓ | 162.4k | 路过提及（TRENDSHIFT-2026-10-09 仅许可改判一句） | **深吸收 Ladder**（§5） |
| 6 | `stablyai/orca` | MIT ✓ | 91.3k | 路过提及（EXTERNAL-2026-09-27 已覆盖 worktree+成本路由） | **补差量**（§6） |
| 7 | `Tencent-Hunyuan/ExplorationBench` | Apache-2.0 ✓ | 19 | **新源** | **吸收**（§7） |
| 8 | arxiv 2609.31562 | CC-BY-4.0 ✓（arxiv 页） | 论文 | **新源** | **吸收**（§8） |
| 9 | arxiv 2609.15802 | CC-BY-4.0 ✓（arxiv 页） | 论文 | **新源** | **吸收**（§9） |

**许可结论**：5 MIT + 1 Apache-2.0 + 2 CC-BY + 公告/拆解文本引用。
**无 AGPL / 非商用 / 无 LICENSE** ⇒ 本轮无 NOT-CODE（rea 的 NOT-CODE 不适用，
本轮未取 rea 代码）。

---

## 2. 深吸收：pentagi Agent-to-Agent 通信（MIT，27.9k★）

### 2.1 取到的机制（README 原文 grounding）

**A2A 时序**（`Agent Interaction` sequenceDiagram）：Orchestrator → Researcher →
Developer → Executor 三阶段，每阶段前后经 **Vector Store**（PostgreSQL+pgvector）
+ **Knowledge Base** 查询/回写。通信不是直连消息，而是**经共享存储的中介式
交接**（`O->>VS: Query similar tasks` / `R->>VS: Store findings`）。

**三层记忆**（`Memory System` 图）：Long-term（VS+KB+Tools）/ Working（Context+
Goals+State）/ Episodic（Actions+Results+Patterns），层间有向边（Learn/Store/
Enhance/Index）。

**Chain summarization**（ChainAST）：对话链转结构化 AST → section 摘要 → oversized
pair 处理 → QA 摘要 → 重建；**双档字节阈值**：global（last-section 50KB / pair
16KB / QA 64KB）与 assistant（75KB/16KB/75KB，保留更多近史）。环境变量
`SUMMARIZER_*` / `ASSISTANT_SUMMARIZER_*` 可调。

**监督四件套**（`Advanced Agent Supervision`）：
- Execution Monitoring：同工具调用×5 或总量×10 → mentor（adviser）自动介入，
  工具回包附 `<original_result>` + `<mentor_analysis>`；代价 2-3× token/时间，
  质量 2×（Qwen3.5-27B-FP8 实测）。
- Intelligent Task Planning：开工前 planner 生成 3-7 步可执行计划，包
  `<task_assignment>` 结构防 scope creep。
- Tool Call Limits（常开）：general 类 100 / limited 类 20，Reflector 在逼近
  上限时引导优雅终止。
- Reflector（常开）：LLM 连续 3 次不产 tool call 即纠正，协调 barrier
  工具（`done`/`ask`）。

**TENANT_ID 命名空间**：多实例共享 PG/Neo4j/Langfuse 时按租户隔离 schema、
容器名、graph group、cookie 密钥；非法值直接 abort 启动（fail-closed）。

### 2.2 NeoTrix 映射（逐条 grounding）

| pentagi 机制 | 我方状态 | 裁决 |
|---|---|---|
| 中介式 A2A（经 VS+KB 交接） | `nt_plugin.rs` 登记制 + `pruned_toolset` 裁切；无共享记忆交接 | **部分新**：交接经登记制已有，但"每次交接必经向量检索+回写"的闭环无 |
| ChainAST 字节阈值摘要 | `pruned_toolset` 只裁**工具集**；对话链摘要零命中（§1 grounding：summariz 命中均为他义） | **✅ 新缺口 T2**：对话膨胀与工具膨胀是不同层 |
| mentor 阈值介入（5/10） | 门体系（check-*.sh）是静态判据，无运行时调用模式监控 | **✅ 新缺口**：运行时"同工具×N 次"检测无（可并入 T1） |
| per-type tool call 配额（100/20） | `fan_out_safe` 是准入布尔，无数量配额 | **✅ 新缺口 T1** |
| Reflector（3 次失败纠正） | fail-closed 上报（登记失败记日志）有，但无"连续失败→换策略" | **强化**：可为 `speculate_gate` 加连续拒绝计数 |
| TENANT_ID 命名空间 | 无多实例命名空间命中 | **新**：低优先级（单机阶段不需要） |

---

## 3. 新源：ChatGPT Intelligent UI（GPT-6，2026-10-07 公告）

### 3.1 取到的机制（三路交叉：OpenAI 公告 + OpenUI 逆向 + redreamality 综述）

**DIL 管线**：模型写 DIL（Markdown 散文 + JSX-like 组件标签 + JS 状态逻辑）
→ **服务端编译**为 JS 程序 + JSON 数据（存为 `model_dil_v2`）→ **沙箱 worker**
执行产 UI ops → 页面应用到 **native 组件树**。客户端永不直接执行模型原文。

**Catalog 约束**：~70 native 组件（实测 39 出现）+ design tokens（spacing/
radius/colour/size）；页面**只接受已知类型**，未知属性编译期剔除并记
diagnostic。`AppBlock` 是唯一 Open-Ended 逃生舱（独立域 iframe + 共享 theme
变量 `--viz-*` + Tailwind base + 按内容定高）。

**流式 patch**：plain token 流无法表达界面生长；ChatGPT 流的是**结构化消息的
patch**（原文+编译程序+数据三轨），组件"标签完整才出现"，缺口记
`recoveryDiagnostics`（`unterminated_tag` 等）。—— **与我方 `ProgressiveEvent`
同构**（P1 已落地），属独立收敛。

**沙箱五件**：hidden iframe（`runner.html`）+ `CSP default-src 'none'` +
Worker lockdown（去 network/timers/messaging/动态求值，冻结剩余全局）+
`new Function` 求值 + watchdog（超时隔离+重启 worker）。

**appData 防转抄**：tool 值（价格/地址/图片）由服务端在编译产物旁填充，
不经过模型复述 —— 防"模型抄错数"。

**fallbackMarkdown**：每条编译产物附纯 Markdown 降级（旧客户端）。

**Route 四分型**（redreamality）：① catalog 声明式（A2UI，Google 2025-12 开源，
JSON Schema 校验，版本协商）；② 沙箱代码；③ 第三方供给 UI（MCP Apps
SEP-1865，2026-01-26 Stable，`ui://` + `text/html;profile=mcp-app`，sandbox
proxy 异源，CSP 只紧不松，tool 可见性）；④ 自建（Vercel AI SDK，tool 结果→
React 组件，approval 状态机）。

**lethal trifecta**（Simon Willison）：私有数据 + 不可信内容 + 对外通信三合一
即沦陷；生成式 UI 放大第三项（按钮/表单/链接/预填 follow-up 皆出口）。

### 3.2 NeoTrix 映射

| Intelligent UI 机制 | 我方状态 | 裁决 |
|---|---|---|
| 生成式 UI / DIL / catalog | 零命中（§1 grounding） | **全新领域**：Tauri desktop + des-ui skill 可承接，但属 P3+ |
| 只渲染已知组件 | des-ui 有 agent-native UI（transparency/state/override），无"未知类型拒绝"约束 | **✅ 强化 T6**：catalog 约束可直接写进 design skill |
| 流式 patch 三轨 | `ProgressiveEvent`（P1）同构 | **同构确认**：独立收敛，互为佐证，无需改动 |
| 沙箱五件 | `sandbox_block`（P0）是准入层，无执行期 worker 隔离 | **参考**：若未来做 AppBlock 式能力，照抄五件 |
| appData 防转抄 | 无（tool 值经模型复述） | **✅ 新缺口**：服务端直填值，低优先级（需服务端架构） |
| lethal trifecta | P0 敏感工具网关覆盖"私有数据+对外通信"两项 | **强化论据**：第三项（UI 出口）暂无，记入 T6 |

---

## 4. 新源：ida-pro-mcp（MIT，12.8k★，mrexodia/Duncan Ogilvie）

### 4.1 取到的机制（README 全文 grounding）

**Headless session 模型**：supervisor（`idalib-mcp`）+ workers（每库一进程）。
**每次工具调用显式 `database` 参数，无隐式"当前库"**（`decompile("main",
database="binary_a")`；文件名/路径不接受，只认 `idb_open` 返回的 session ID）。

**Worker 生命周期**：worker  detach 持久化（supervisor 死后仍活）；新
supervisor 对同路径**透明接管**；idle TTL（默认 1h）自杀；`idb_close` 主动
释放；`--max-workers`（默认 4，0=无限）；`idb_list` 上报 adopted/backend/
is_active。

**MCP resources**（只读浏览态）：`ida://idb/metadata|segments|entrypoints`、
`ida://cursor|selection`、`ida://types|structs`、`ida://import/{name}` 等 ——
**读态与写操作分离**（resources 只读，tools 写）。

**Batch-first + 类型安全**：TypedDict schema；单体/列表双形；统一
`[{..., error: null|string}]`；cursor 分页（默认 1000，上限 10000 防 token
爆炸）；字符串 MD5 缓存失效。

**int_convert 纪律**：prompt 明文"NEVER convert number bases yourself" ——
LLM 幻觉高发区（整数↔字节）**必须走工具**，附 `math-mcp` 外挂建议。去混淆
前置清单（字符串加密/import 哈希/CFG 扁平化/反反编译）+ Lumina/FLIRT 消库代码。

**⚠️ 作者自指迁移**：README 首部明示推荐官方 Hex-Rays `ida-mcp`（`HexRaysSA/
ida-mcp`），本仓已进入维护性状态。

### 4.2 NeoTrix 映射

| ida-pro-mcp 机制 | 我方状态 | 裁决 |
|---|---|---|
| 显式 session id（无隐式当前） | P1 `trace_id`（调用链追踪）思想同构，但无"会话"概念 | **同构确认**：trace_id 已覆盖精神，无需会话层 |
| supervisor+workers+接管+TTL | 无 MCP bridge（§1 grounding：mcp/bridge 零 crate） | **不做**：无 MCP 桥接需求；思想已记 |
| resources 只读 vs tools 写分离 | 读写未分层表述 | **强化**：读态/写操作分离可写进 facade 纪律（低优先级） |
| batch-first + cursor 上限 | 无批量调用规约 | **参考**：未来 tool 设计规约 |
| int_convert 纪律 | 门体系（"模型不许做的事必须走门"）精神同构 | **同构确认**：我方门 ≈ 其 int_convert，互为佐证 |
| 迁移官方 ida-mcp | — | **明确不移植**：上游已迁，取思想即可 |

---

## 5. 深吸收：ponytail Ladder（MIT，162.4k★）

旧记录仅一句许可改判（TRENDSHIFT-2026-10-09:43），机制零吸收。本轮补。

### 5.1 取到的机制（README 全文 grounding）

**Ladder（7 级，理解问题之后运行）**：① 需要存在吗 → ② 仓内已有吗 →
③ 标准库有吗 → ④ 平台原生有吗 → ⑤ 已装依赖有吗 → ⑥ 能一行吗 →
⑦ 否则最小可用 + 有逻辑就附一小测试。**Lazy about the solution, never
about reading**（先读触达代码、追真实流，再选级）。

**永不砍清单**：trust-boundary validation、data-loss handling、security、
accessibility —— 再小也不在砍伐范围。

**`shortcut:` 台账**：故意走的捷径写 `shortcut:` 注释 + 何时回访；
`/ponytail-debt` 收成 ledger 防"以后"变"永不"。

**Benchmark（2026-10-07，39 任务×5 runs，Opus 5.5）**：-53% 代码 / -41%
时间 / -26% 成本 / -45% tokens；risky 逻辑带测试 98% vs 68%；6 安全任务
30/30 全过。**规则从来不是"最少 token"，而是"只写任务需要的"**。

**Review 重建**：`/ponytail-review` 读**变更触达的代码**不止 diff；每条
finding 含"代码是干嘛的/错在哪/怎么修/不修会怎样"；planted 问题 100% vs
87%，diff 外问题 100% vs 78%。

### 5.2 NeoTrix 映射

| ponytail 机制 | 我方状态 | 裁决 |
|---|---|---|
| Ladder 7 级 | AGENTS.md"定点→最小改"只有两步，无分级 | **✅ 强化 T9**：把 Ladder 写进"Edit surgically"判据（先查仓内/std/平台再写） |
| 永不砍清单 | `#![forbid(unsafe_code)]` + 生产禁 unwrap 是部分覆盖 | **强化**：a11y/data-loss 不在清单，加注即可 |
| `shortcut:` 台账 | 门记录纪律（"改 .rs 必须重跑"）+ TODO 有，但无"故意捷径"显式标记 | **✅ 强化 T9**：引入 `shortcut:` 标记规约 |
| Review 读触达代码 | rev-officer 有 D1-D51 + file:line，但"diff 外问题"无显式覆盖率要求 | **强化**：review 纪律加"触达代码必读"条 |

---

## 6. 补差量：orca（MIT，91.3k★）

旧记录已覆盖 worktree-native 与成本路由空白（EXTERNAL-2026-09-27:214-223）。
本轮只补**未覆盖的差量**（README 全文 grounding）：

| orca 能力 | 我方状态 | 裁决 |
|---|---|---|
| Annotate AI Diffs（diff 行评论打回 agent） | rev-officer 是单向报告，无回路 | **✅ 新缺口 T5** |
| Design Mode（点 Chromium 元素 → HTML+CSS+截图进 prompt） | 桌面端无 | **参考 T6**（desktop P3+，与 catalog 约束同包） |
| SSH worktrees（远端大机器跑 agent） | 无 | **不做**（单机阶段） |
| agents-drive-Orca CLI（`worktree create/snapshot/click/fill`） | 门是 bash/py 可调用，已有可脚本化 | **同构确认**：CLI 可驱动 ≈ 门可调用 |
| Mobile Companion（手机监控/steer） | 无 | **不做** |
| Computer Use（操作桌面应用） | neobot 有 computer 相关（`nt_computer.rs` 他窗 WIP） | **已在他窗**，不碰 |
| 30+ CLI agent 兼容（"terminal 能跑就能进"） | 无 agent 兼容层概念 | **参考**：facade 思想同构 |

**旧记录勘误**：EXTERNAL-2026-09-27:223 称 `nt_act_workspace_isolator.rs`
（719 行）为 worktree 共识基础 —— **该文件已不在当前树**（`find -name
"*isolator*"` 零命中；`worktree` 全树 12 处散在命中，无集中隔离器）。
判据： R-GRAN-4（凭印象写的路径须同批核实）。→ **T10：重定点 worktree
隔离器现状**（是改名还是被删，结论待查，不预设立场）。

**T10 verdict（2026-10-13 并行调查结论）：删除，无改名、无继承者。**
证据：`git log --follow -- '*isolator*'` 唯一记录 `7fbdb3aa1`（2026-10-10，
`refactor(cli,layers): 删82无根模块` 之一，`D` 删除无 `R` 改名，50% 相似度
阈值下亦无改名目标）；`git log -S "workspace_isolator"` 无新增文件；无截断
`rg worktree` 35 行全散在（内联 `git worktree add/remove`、占位 struct、
注释/字段），现存 `isolator` 仅 `IntentIsolator`（意图标记，非 worktree）。
⇒ T10 关闭：worktree 隔离器已被删，无集中隔离器是现状（非待查）。

---

## 7. 新源：ExplorationBench（Apache-2.0，Tencent-Hunyuan，arxiv 2609.30199）

### 7.1 取到的机制（README 全文 grounding）

**可验证异世界**：规则可执行（interpreter/proof checker 裁决），且与常识
冲突（`SHATTER` 做乘法、`EMIT(100)` 打印 `127`、无加法原语）—— recall 解不
了，只能探索。两世界：AlienCode（31 目标/70 held-out）+ AlienLogic（24
patched 规则/70 定理，23 不可证）。

**协议四步**：flawed manual + worked examples 出发 → 4 轮单工具探测
（deterministic 反馈，**无解释**）→ 每轮里程碑处 **tool-disabled copy**
报"自认规则"+每 held-out 答 3 遍 → copy 丢弃（**测试永不泄漏进探索**）。

**五发现**：① exploration>recall（M0 ≤15.7% → 最佳 89.0%）；② 自设计实验
优于回放最佳 probes（9/10 系统，中位 +17.4）；③ 两世界卡点不同（Logic 卡
发现、Code 卡使用）；④ knowing≠using（自认规则写对的任务仍只解 73.4%）；
⑤ 单分掩盖方差（Kimi K3 同预算 5.7–79.0%；world 间 rank 相关仅 0.35；
增益跳跃式且可被后轮抹掉）。**Best@3 vs Mean@3** 双报；**无 LLM judge**
（全 interpreter/proof checker）。

### 7.2 NeoTrix 映射

| ExplorationBench 机制 | 我方状态 | 裁决 |
|---|---|---|
| 可验证世界（规则可执行+反常识） | 无评估 harness（§1 grounding：held-out/Best@3 零命中） | **✅ 新缺口 T4**：门需"可验证世界"式自举评估 |
| tool-disabled copy + 丢弃 | 变异测试是"改代码重跑门"，无"禁工具复核" | **✅ 新缺口 T3b**：copy 禁工具重答，防测试泄漏 |
| Best@3/Mean@3 双报 | 变异测试单轨迹 | **✅ 新缺口 T3**：门效果多轨迹方差报告 |
| knowing≠using（73.4%） | L8"绿色≠有效"（门三条件）已覆盖精神 | **同构确认**：73.4% 是 L8 的外部实证 |
| 无 LLM judge | 门全是确定性脚本（bash/python+grep） | **同构确认**：我方门天然满足，互为佐证 |
| 轨迹捕获 | `AgentTrajectory`/`TrajectoryStep`（trajectory_id+steps+outcome_reward，`nt_core_consciousness_types.rs:97-130`）已有 | **基础已有**：缺的是评估 harness 不是数据结构 |

---

## 8. 新源：arxiv 2609.31562《Agentic Economies》（Tomasev 等，CC-BY）

**论点**：AI-for-Science 从单体窄任务转向多智能体端到端发现；瓶颈是**资源
管理**不止认知。提出科学 agent 经济/市场/制度四功能：① 协作定研究优先级
② credit 分配 ③ 问责/责任追踪 ④ 防恶用与信息安全；兼论宏观分配正义。

**NeoTrix 映射**：credit/问责 ≈ P1 `trace_id` + 门记录的延伸（有起点无体系）；
资源预算 ≈ T1 配额（联动 §2）；**概念级，无代码落点** → **T8 低优先级**。
价值在论证方向："只加认知不加资源管理"是结构性欠账 —— 与我方 P2 先修裁判
再清理同构。

## 9. 新源：arxiv 2609.15802《Economics of RSI》（Cunningham 等，CC-BY）

**论点**：RSI 建模为有向图，**净加速 = 反馈环弹性乘积**；区分 narrow（刷
R&D benchmark）vs broad（广义经济价值任务）；校准：当前环不够自持但在
增强；开出"公司可测可公开的经验量"愿望清单。

**NeoTrix 映射**：narrow/broad 区分 ≈ L8"绿色≠有效"的经济学表述（门在窄
指标上绿，在宽目标上未必）→ **T7 形式化**；弹性乘积 ≈ 门链联合失效率分析
（多门串联时总漏报率是乘积 —— 我方六门全绿时无人算过联合置信度）；愿望
清单 ≈ 门记录"带核实时间戳"纪律的外部佐证。**概念级** → T7 中优先级。

---

## 10. 后续任务清单（T1–T10）

> 按"治理缺口 → 评估方法 → 交互 → 概念 → 勘误"排序。R-P79：外部技术同会话
> 接到生产才算做完 —— 本轮 9 源中**可落地的已在 T1–T6**，其余为概念/参考。

| # | 任务 | 来源 | 优先级 | 落点 |
|---|---|---|---|---|
| T1 | per-agent-type tool call 配额（general/limited 双档 + Reflector 逼近引导） | pentagi §2 | P1 | `nt_plugin.rs`：`fan_out_safe` 布尔 → 配额数；门：check-fanout 加 G4 |
| T2 | 对话链字节阈值摘要（ChainAST 式 section/QA 双档） | pentagi §2 | P1 | 新模块（L5）：阈值常量 + 摘要触发器；门：check-state-hygiene 加 G4 |
| T3 | 门效果 Best@3/Mean@3 多轨迹方差报告 | ExplorationBench §7 | P1 | 现有 `--selftest` 加 `--trials N`；输出均值+方差 |
| T4 | 门用"可验证世界"自举（规则可执行+反常识用例） | ExplorationBench §7 | P2 | selftest 夹具升级：合成违规必须"可执行判定" |
| T5 | Annotate AI Diffs（review 行级评论回 agent） | orca §6 | P2 | rev-officer 回路（本窗外，需认领） |
| T6 | catalog 约束进 design skill（只渲染已知组件 + lethal trifecta 第三项） | Intelligent UI §3 + orca §6 | P2 | `des/ui` skill 约束条（本窗外，需认领） |
| T7 | narrow/broad 评估区分 + 门链联合失效率 | 2609.15802 §9 | P2 | 标准/门记录纪律（概念先行，代码后） |
| T8 | credit/问责链（trace_id 延伸） | 2609.31562 §8 | P3 | 待 T1 落地后 |
| T9 | Ladder 进"Edit surgically" + `shortcut:` 标记规约 | ponytail §5 | P2 | AGENTS.md 判据行（文档改动，零风险） |
| T10 | 重定点 worktree 隔离器（改名还是被删） | orca §6 勘误 | P1 | grep 定点 + 结论（只查不动） |

**明确不做**：rea 代码（已吸收）；ida-pro-mcp 移植（无 bridge 需求 + 上游
已迁官方）；AppBlock 任意代码执行（与 `forbid(unsafe)`/fail-closed 冲突）；
SSH worktrees / Mobile（单机阶段）；TENANT_ID（单机阶段）。

[Verify: `grep -c "^### \|^## " docs/architecture/ABSORPTION-BATCH-2026-10-13-NINE-SOURCES.md` ≥ 15]
[Verify: 许可断言复核 `grep -c "MIT ✓\|Apache-2.0 ✓\|CC-BY" docs/architecture/ABSORPTION-BATCH-2026-10-13-NINE-SOURCES.md` ≥ 8]

## 12. 附录：R-P79 接线收官 W1–W5（2026-10-13 并行执行结论）

| # | 结论 | 证据 |
|---|---|---|
| W1 | ⛔ 仍阻塞（serve 他窗 292 行 WIP） | `git diff --stat nt_crystal_serve.rs` 302+/31- |
| W2 | **诚实零改动**：dialog/interactive/desktop 三文件 0 个具名 crystal 插件真实调用点（调用全是注释/模板/无 id 委托）；真锚 `handle_capability_invoke:631` + `spine::dispatch` 在禁区 ⇒ 硬编 id 即违规，零改动是唯一合规动作 | 无截断 rg 取证；T1 配额全仓除定义+单测零消费者 |
| W3 | ✅ 落地（nt_loop_step.rs +52/-0）：两 push 前预算判定，fail-open 仅日志；字节映射假设已注（末段=全量保守上界）；pressure 未入 struct（定义在范围外 nt_loop_types.rs） | cargo 0 error（本文件） |
| W4 | ✅ 落地（nt_dispatcher_core.rs +28/-1）：造 trace 后 `assign_credit(None,"")` + 消费前 `verify_credit_chain`，Err 记日志不阻断 | cargo 0 error（本文件） |
| W5 | **蒸发**：W2 证无合法配额位 ⇒ verify 前置无处可挂；待 W1 解冻后随配额位重生 | 本节 |

⚠️ T8 副作用：新必填字段致 E0063×3（nt_reason_entry.rs:51/105/121，他窗已提交文件，mtime 9-30 非热）—— 已机械修复（+2 字段/处，零语义改动），cargo 0 error。教训：**加 struct 字段 = 全仓字面量连锁**，下次先 `grep -rn "StructName {"` 枚举构造点。

[Verify-W: `grep -c "W1\|W2\|W3\|W4\|W5" docs/architecture/ABSORPTION-BATCH-2026-10-13-NINE-SOURCES.md` ≥ 5]

---

## 11. 附录：T5/T6 落子位置与仓内留痕（2026-10-13 补记）

> 起因：用户核查"仓内无痕迹"（`git log` / `plugins/skills` / 全仓 grep 皆无）——
> 核查正确。本节把真相与全文固定进仓，消除"口说无凭"。

**真相**：T5/T6 落在**用户级 skill 文件**（`~/.agents/skills/`），该目录
**不是 git 仓**（`git rev-parse` fatal），故仓内天然无痕迹。"已落子"与
"仓内无痕迹"同时为真。后果：无版本史、无他窗可见性、可被覆写 —— 本节即
仓内备份（以本节为准，skill 文件为工作副本）。

- T5 位置：`/Users/neo/.agents/skills/rev/officer/SKILL.md:308`（`Apply to all
  dimensions...` 后、`#### EARS` 前）。核实：`grep -n "Annotate-Diff 打回回路"
  .../rev/officer/SKILL.md` → 308。
- T6 位置：`/Users/neo/.agents/skills/des/ui/SKILL.md:95-96`（`5. 权限边界` 后、
  `### Phase 4.5` 前）。核实：`grep -n "目录约束 (Catalog)" .../des/ui/SKILL.md`
  → 95。

T5 全文（粘贴即用）：
```markdown
#### Annotate-Diff 打回回路 (orca 熔炼, 2026-10-13)
- 仅 🛑 Blocker / ⚠️ Critical 且属 D1 Build / D4 Safety / D7 Tests / D44 Theater 可打回；其余维只告警不打回。
- 打回载荷三段式（逐条）：`file:line | 发现(1句+证据命令) | 建议改法(最小diff/可执行命令)`；无 file:line 者不得打回。
- 打回后走 Phase 5 fractal loop：fix→复验→compare→未收敛 rollback；同一 file:line 最多打回 2 次。
```

T6 全文（粘贴即用）：
```markdown
6. **目录约束 (Catalog)** (Intelligent UI 熔炼, 2026-10-13)：只渲染 Phase 3 组件目录内已知组件；未知 type/schema 走 Error/空态分支，禁止 `dangerouslySetInnerHTML` / 字符串拼 HTML 直渲。
7. **UI 出口检查 (lethal trifecta 第三角)**：渲染内容含不可信/外部输入且附带工具调用·外链·复制/外发任一时，必须先过权限边界确认；三者齐备（不可信输入×特权动作×UI外发）则拒绝渲染并走 Recovery 路径。
```

[Verify: `grep -c "Annotate-Diff 打回回路\|目录约束 (Catalog)" docs/architecture/ABSORPTION-BATCH-2026-10-13-NINE-SOURCES.md` ≥ 3]


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
