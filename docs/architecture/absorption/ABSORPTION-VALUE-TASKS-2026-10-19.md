# 吸收价值榨取 → 节点·缺陷映射 → 核心建议任务（2026-10-19）

> **输入**：2026-10-19 全日吸收批 —— BATCH-9（9 源）/ XERJ / TRIM1 / BATCH-3（4 源）/
> trendshift 全榜（70 榜 census）。
> **方法**：只提取**可执行残留**（已落地项不重复）；非动作项 → §5 回访点。
> 全部 file:line 于 **2026-10-19 本会话现场复核**（§2 标「实核」）；本档是 5 份源档的
> **汇总索引**——细节一律以源档为准，本档不复制其内容。
> **产物**：本档 + `TODO.yml` 新收 7 条（`nt_molt.py --check` 通过记录见提交）。
> ⛔ 本批**零生产代码改动**（任务构建批）；`.rs` 类任务须待共享工作树空窗
> （2026-10-19 贸易窗在途：`api.rs`/`frontend.html`/`nt_trade_audit_wiring.py`）。

---

## §1 价值账本（源 × 判定 × 已落地 × 可执行残留）

| 源 | 判定 | 已落地（本日） | 可执行残留 | 去向 |
|---|---|---|---|---|
| cognee-rs | A | 强化×4·对照×1（BATCH-9 §2.1） | session 作用域查询隔离 | **T5** |
| CopilotKit | B | 生成式 UI / 学习回路引用（§2.2） | UI 线协议（AG-UI 三型） | 回访 §5 |
| deep-searcher | C | 登记（§2.3） | —（内嵌 vs 外接已对照） | — |
| ghidra | B | 登记（数字陷阱声明 §2.4） | headless 适配器 | **T6** |
| FluxDown | C | 设计引用（AGPL 禁抄码 §2.5） | —（三角设计已在档） | 回访 §5 |
| nsh | C | 登记（§2.6） | 根 llms.txt 缺项（同指） | **T7** |
| reason-network | C | 同域痛点记录（§2.7） | 跨窗会话可见性 | 回访 §5 |
| motion-prompt | C | loopback 纪律跨批确认（§2.8） | — | — |
| agency-agents | C | 登记（119 上限警告记录 §2.9） | — | — |
| xerj | A | 强化×5·对照×4（XERJ §3） | AST 索引 / MCP 漂移门 / llms.txt | **T2/T3/T7** |
| trim-1 | A | 强化×4·对照×2（TRIM1 §3） | 行级查询感知压缩 / 打分导出 | **T1**（续阶）·回访 §5 |
| mubeng | 复核 | 「已自建有消费者」裁决更新（BATCH-3 §2） | 轮换语义补强 | 回访 §5 |
| cinematic-shot | B | 提名 + 三件式对照（§3） | 发布影片方法论 | 回访 §5 |
| orca | 复核 | 早已在册（BATCH-20 §6） | — | — |
| OpenGCUA | B | 强化×2·对照×5（§6） | 计算机使用/ax 面 SDK 设计 | 回访 §5 |
| trendshift 全榜 | 观测 | 70 榜 1536 条落 KB（观测级） | 1246 新源按需深熔 | 按需（普查非任务） |

**判读**：本日吸收的全部**可执行价值**收敛为 **7 条建议任务**（§4）；其余=回访点（§5）或已闭环。
无行动价值的判定行（纯对照/纯确认）**不转任务**——控制任务通胀。

## §2 缺陷清单（本轮吸收暴露的我方缺陷 — 无截断取证）

| # | 缺陷 | 源侧依据 ↔ 我方锚点（2026-10-19 **实核**） | 任务 |
|---|---|---|---|
| D1 | **静默头截断**：tool-output/聚合路径截断无显式标记、无查询感知 | TRIM1 §3 #1/#6 ↔ `l1_action/nt_core_llm/mod.rs:87` `truncate_preserving`（head-cut）；消费 `context_budget.rs:12`（import）、`nt_dispatcher_core.rs:955,983`（调用点） | T1 |
| D2 | **符号抽取=逐行正则**（非 AST） | XERJ §3 #2 ↔ `l2_perception/nt_core_code_search.rs:495` `extract_symbols`（`regex::Regex`，现场重读）；两 `Cargo.toml` 无 tree-sitter | T2 |
| D2b | **`AstCodeSearcher` 零生产消费者**（export≠call 再现） | 本批新发现 ↔ `l1_action/nt_act/nt_act_code/ast_searcher.rs`；`grep -rln` 全仓 = **1 文件**（其自身 `mod.rs` 注册；无截断枚举） | T2 |
| D3 | **MCP 发布面无漂移门** | XERJ §3 #6 ↔ `mcp_protocol/protocol.rs:114` `handle_tools_list` 在；mcp-schema 类脚本零命中 | T3 |
| D4 | **token 记账用保守 char 估算**（已知不可靠） | XERJ §2B + TRIM1 §3 #5（两源独立同判） ↔ `nt_loop_step.rs:151-152` 注释自认 | T4 |
| D5 | **experience 无 session 作用域查询隔离** | BATCH-9 §2.1（`--help` 实测） ↔ `bin/experience.rs` 命令面 | T5 |
| D6 | **REA 二进制分析为固定管道**（无外部引擎适配面） | BATCH-9 §2.4 ↔ `l3_embodiment/nt_shield/binary_analyzer.rs` | T6 |
| D7 | **根目录无 `llms.txt`**（外部 agent 阅读入口缺） | XERJ §3 #11 + BATCH-9 §2.6（双源同指） ↔ `find` 零命中；JEV7 旧判须先调和（§4/T7） | T7 |

> **取证纪律**：D1–D4 的 file:line 于 2026-10-19 本会话 `sed` 现场重读（非印象值）；
> D2b 用 `grep -rln` 无截断枚举；D7 的「零命中」= 全仓 `find`（2026-10-19）。
> ⚠️ 检索级边界：「未见/未接/零消费者」型结论（D2/D2b/D3/D5）动手前按 R-GRAN 复核当前态。

## §3 节点映射（去哪里动手 — 改动锚点）

| 任务 | 生产节点（层） | 关键文件 |
|---|---|---|
| T1 | l1_action ×2 | `nt_core_llm/mod.rs` · `nt_io/nt_io_provider/health/context_budget.rs` · `nt_core_task_dispatcher/nt_dispatcher_core.rs` |
| T2 | l2_perception + l1_action | `nt_core_code_search.rs` · `nt_act/nt_act_code/ast_searcher.rs` |
| T3 | l1_action + 门盘 | `neotrix-core/src/l1_action/nt_act/plugins/mcp_protocol/protocol.rs` + `plugins/scripts/`（新门） |
| T4 | l1_action | `nt_io/nt_io_agent_loop/nt_loop_step.rs` + `nt_core_llm` 估算函数 |
| T5 | l1_action + bin | `bin/experience.rs` + `exp_absorb.rs` |
| T6 | l3_embodiment | `nt_shield/binary_analyzer.rs`（+ 适配器 trait） |
| T7 | 根目录 + 门盘 | `check-layout.sh` 白名单 · `DOCUMENTATION-MAP.md`（交叉校验） |

**注册表（`capability_registry.json`）本轮不写**：该文件为**他窗未提交在途**（判据三连：
mtime=Oct 18 22:42 / diff 内本会话 URL 命中 0 / 新增条目 `promoted_at` 全 ≤ Oct 18 22:42）⇒
本批节点晋升**记录于本档 + TODO.yml**，待在途清理后由经验管线收录（不丢记录）。

## §4 核心建议任务（构建 7 条）

### T1 · 截断诚实化 —— `truncation-honesty-tool-output`
- **建议优先级**：P1（本批最优先） · **规模**：M
- **依据**：D1；TRIM1 §3 #1/#6；XERJ §2B（宁 400 拒绝不静默截断）；R-GRAN 同精神。
- **范围**：① 最小诚实增量 = 截断发生即输出显式标记（`… N 行/token 已省略 …`），**永不只剩标记**；
  ② 二期 = 查询感知行级选留（trim-1 型 verbatim+marker），仅在①落地并被消费后启动。
- **验收**：① 截断即标记（单测钉死；去掉标记 ⇒ 见红——变异证据）；② 未截断路径字节不变（golden）；
  ③ 标记自身可识别（防二次截断歧义，trim-1 `markerLine` 正则同型）。

### T2 · 代码搜索 AST 面收敛 —— `code-search-ast-extraction`
- **建议优先级**：P2 · **规模**：L
- **依据**：D2/D2b；XERJ §3 #2。
- **范围**：`extract_symbols`（正则）与 `AstCodeSearcher`（零消费者）**二择一收敛**：接入生产 **或** 书面退役；
  若接真 AST：tree-sitter（MIT，许可需核）候选，保留正则回退 + 证据级对比（真/假阳性两向）。
- **验收**：接线证据（生产调用点 ≥ 1，R-P79）或退役记录；符号夹具对比表；依赖许可核实。
- ⚠️ **邻近项先核**：`integration-surface-burndown`（TODO 在账）含 repo-map `search_symbol` 事项
  （他窗 @917e8810f 批已动）——动手前核其状态，防重复劳动。

### T3 · MCP 发布面漂移门 —— `mcp-tool-schema-drift-gate`
- **建议优先级**：P2 · **规模**：M
- **依据**：D3；XERJ §3 #6（**借鉴模式**：schema 自 live `tools/list` 生成、永不手写、CI 门）。
- **范围**：快照生成器 + 比对门 + CI 接线（前置：MCP 工具发布面确有消费者面）。
- **验收**：`--selftest` 死/活两态（手写 schema 过量/缺失各判红）；门先在本地红一次再绿
  （AGENTS.md：新门必须先证明自己会失败）。

### T4 · token 记账诚实化 —— `token-accounting-truthfulness`
- **建议优先级**：P2 · **规模**：M
- **依据**：D4；XERJ §2B（`counted, not estimated`）+ TRIM1 §3 #5（两源独立同判）。
- **范围**：预算路径（`estimate_tokens` 及其消费面）显式二态：`counted`（真 tokenizer）vs
  `estimated`（char 估算）——至少在接口/日志/注释层不冒充精确；可行处接真计数。
- **验收**：落点清单 + ≥1 行为测试（估算态在超预算场景的标注正确性）。

### T5 · experience session 隔离 —— `experience-session-scope-isolation`
- **建议优先级**：P3 · **规模**：M
- **依据**：D5（cognee-rs 增量候选）。
- **范围**：`--session-id` 式查询隔离 + 瞬态缓存 vs 永久图语义分离（**不破坏**现有 absorb 直写语义）。
- **验收**：两 session 同键互不可见夹具；无 session 时行为与今兼容（全量回归）。

### T6 · REA headless Ghidra 适配器 —— `rea-headless-ghidra-adapter`
- **建议优先级**：P3 · **规模**：L（**条件启动**：REA 需反编译级能力时）
- **依据**：D6。
- **范围**：外部引擎适配器（Ghidra headless 首适配：进程外调用 + 结果归一 + fail-closed）。
- **验收**：适配器契约测试（夹具二进制）+ 不可用时降级**明示**（不假装有结果）。
- ⚠️ 90.9k★ 为机构信号，**非优先级依据**（BATCH-9 §4）。

### T7 · 根 llms.txt 决策 —— `repo-llms-txt-decision`
- **建议优先级**：P3 · **规模**：S（一行决策；若做则两处门盘同步）
- **依据**：D7；双源同指 + **JEV7 旧判调和**：旧判「不跟进」之对象 = manimgx 三件套**方法论包**
  （我方 skill 文档已具形态，JEV7 §2 原文），与本仓**根 llms.txt 实体缺项**非同一命题 ⇒ 书面调和后再决。
- **若做**：`check-layout.sh` 根白名单 + `DOCUMENTATION-MAP.md` 交叉校验**双侧同步**（门 ④ 防规范腐化）。
- **验收**：书面决策（做/不做 + 理由）入档；若做，门双侧一致 + `check-layout.sh --strict` 绿。

## §5 回访点（条件触发，不建任务）

- **轮换语义补强**（mubeng 独有：auto-switch transport / rotate-on-error / max-errors≠max-retries /
  模板 uint32 伪随机）→ 待 `nt_shield_stealth_net` 轮换面需增强时回访（BATCH-3 §2）。
- **行级打分导出**（trim-1 `Score` 逐行 keep 概率）→ T1 二期（查询感知选留）时回访（TRIM1 §3 #6）。
- **发布影片方法论**（cinematic-shot 三件式）→ 若做产品发布片回访（BATCH-3 §3；MIT 署名）。
- **计算机使用 / ax 面**（OpenGCUA Cross-Device SDK / harness-to-model decision transfer）→
  若做 ax-tree 级控制回访（BATCH-3 §6）。
- **agent UI 线协议**（AG-UI 三型分层）→ 若做 agent 面板/桌面 UI 时回访（BATCH-9 §2.2）。
- **跨窗会话可见性**（reason-network：谁在改什么）→ 若多窗协作协议化时回访；同域痛点=共享工作树归属
  （BATCH-9 §2.7）。
- **FluxDown engine/agent/daemon 三角**（设计级，AGPL 禁抄）→ 架构形态参考（BATCH-9 §2.5）。

## §6 落账与边界

- **TODO.yml**：新收 7 条（T1–T7），`meta.total_items` 8→15；`nt_molt.py --check` 通过（见提交）。
- **注册表**：本轮不写（他窗在途，§3 已说明）；节点晋升记录保留在本档。
- **本档**：`docs/architecture/absorption/ABSORPTION-VALUE-TASKS-2026-10-19.md`。
- **边界**：
  1. 全部任务为**建议构建**；本批无生产代码/门改动。
  2. 「缺口」结论按 R-GRAN 标注检索级/穷举级；动手前复核当前态（检索级结论会陈旧）。
  3. 源侧数字（xerj/OpenGCUA 等自报）仍为 PROSE-ONLY，不作为验收依据。
  4. `.rs` 任务启动前置：共享工作树空窗 + 改完重跑 `nt_lock_audit.py`（AGENTS.md 门纪律）。
