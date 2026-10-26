# ABSORPTION-PENGUIN-RSI-2026-10-26 — 生成能力的进化闭环 + 网页产物出口

> 源 1：`Prism-Shadow/penguin-harness`（Apache-2.0，2026-10-26 取源）——只取 RSI 的**判据**，不抄 TS 代码
> 源 2：`WhiteTowerAI/ohmygame`（Apache-2.0，2026-10-26 取源）——只取「呈现与状态分家」的结构
> 拒收：`togg53192-cmd/jailbreaks`（无 LICENSE，用途不符）——见 §六
> 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/`（L5 既有节点内，零新建平行模块）
> 依据：`NEOTRIX-STD-1.0.md` NTS-B10 · 操作面 `plugins/skills/external-absorption/SKILL.md`

## 一、这一批要解决的真问题

上一批（`ABSORPTION-GAMEDEV-SKILLS-2026-10-21.md`）把「造游戏」补齐了：一句 brief 能
route 出 `GameSpec`，能合成可玩环境，能跑纯度门，能出计划书。缺的是两件事，都不是
新功能，而是**闭环缺口**：

1. **规格生成完就定死了。** 没有任何「这一版比上一版好」的判据 ⇒ 参数（棋盘大小、
   连成长度、回合数）只能靠默认值，`evolve` 无处可谈。
2. **`TargetRuntime::Web` 只是个标签。** 规格说「浏览器可玩」，但没有任何网页产物
   （已登记 TODO `game-generator-web-artifact`）。「导出成功」与「导出的东西真能玩」
   之间没有任何门。

penguin-harness 的第 1 点给了**唯一的硬判据**：冻结评测集 + 严格更高才接受 + 拒绝项
不进记分板。第 2 点用它自己的话是「a frozen Benchmark with a complete valid Formal
Baseline」——同样是「先冻结、再比较」，只是比较对象换成了两个运行时的状态。

## 二、逐条吸收（上游机制 → 我方判据 → 代码落点）

| # | 上游机制（原文见 §七） | 我方判据 | 落点 |
|---|---|---|---|
| 1 | 冻结 Benchmark，`status = "published"` 才可用 | `FROZEN_CASES` 是 `const`，运行期不可增删；评测口径写死在代码里 | `nt_lab.rs` 的 `FROZEN_CASES` |
| 2 | Reference = 当前最佳 + 完整评测 | `Lab::reference: CandidateRecord`（含 spec 与完整 `Evaluation`） | `nt_lab.rs` 的 `Lab` |
| 3 | 每轮只做一个**有界**候选 | `neighbors()` 一次只改一个参数（seed_salt / 棋盘一边 / players / 胜条件参数），且必须过 `validate()` | `nt_lab.rs` 的 `neighbors` |
| 4 | 版本只增，被拒的号不回收 | `next_version` 单调递增；`rejected` 保留记录但**不进** `scoreboard` | `nt_lab.rs` 的 `Lab::run` |
| 5 | 严格更高才接受，否则回滚到原 Reference | 比较用 `>`（不是 `>=`）；不通过时 `self.reference` 原封不动 | `nt_lab.rs` 的 `Lab::run` |
| 6 | 达到目标分提前停 | `if self.reference.evaluation.score >= self.target { break; }` | `nt_lab.rs` 的 `Lab::run` |
| 7 | 记分板只收被接受的候选 | `LabReport { scoreboard, rejected }` 两个独立字段 | `nt_lab.rs` 的 `LabReport` |

**刻意不吸的部分**（写清楚，避免下一轮照着上游补错方向）：

- **LLM 优化器**：上游让 agent 提假设、改 `AGENTS.md`。我们的评测对象是**纯规则**，
  候选空间是参数的邻居，不需要语言模型参与——用 LLM 只会把「不可复现」引进来。
- **私有评分材料 / 跨进程评测**：上游要防「优化器看见 Rubric」。我们的评测器是可读
  代码，没有可泄的私有材料；`evaluate` 不读墙钟、不读网络、不读环境变量。
- **`runs` 多次重复**：上游用它区分稳定行为与抖动。我们的转移函数是确定性的，
  同一 case 重放两次指纹必须相同（这本身就是评分项），重复跑没有新信息。

## 三、评测口径（每局 0..100，五项可被真实行为证伪）

| 分项 | 分值 | 判据 | 怎么被证伪 |
|---|---|---|---|
| 纯度门通过 | 20 | `LogicPurityReport::passed()` | 改坏规则（例如非法动作改状态）⇒ 掉分 |
| 两次重放一致 | 20 | 两个独立实例跑同一策略，指纹逐字节相同 | 引入墙钟/哈希序 ⇒ 掉分 |
| 预算内到达终局 | 20 | `game.is_terminal()` | 终局条件写坏 ⇒ 走满 96 手仍不终局 ⇒ 掉分 |
| 决策深度 | 30 | `steps / min(turn_budget, 64)`，封顶 1 | 一手就卡死 ⇒ 接近 0 |
| 非退化开局 | 10 | 至少 3 手 | 开局无合法动作 ⇒ 0 |

评的是**冻结集上的平均分**（9 个 case = 3 策略 × 3 种子：`first` / `rotate` / `last`）。
三个策略不是花活：`first` 与 `last` 在「占据」内核上分别逼近最左与最右的落子序，
`rotate` 才能走到中间格；只跑一个策略会让「棋盘形状」这类改动漏评。

## 四、网页产物：把标签变成制品

`nt_web.rs` 导出**自包含单文件 HTML**（无 CDN、无外部请求、无构建步骤）：

- **纯函数**：`export_web(&spec, seed) -> WebArtifact { html, bytes, sha256 }`，不碰
  文件系统；落盘留给入口层（L5 不产生 I/O 副作用）。
- **单一真源**：HTML 内嵌 `GameSpec` JSON，引擎只从这份 JSON 构造状态，不复制参数。
- **规则镜像**：`nt_web_engine.js` 是 `nt_synth.rs` 的手工镜像（SplitMix64 用 BigInt
  做 64 位环绕，避免 JS Number 丢精度）。
- **单遍占位符替换**：连续 `str::replace` 会扫描前一次插入的用户文本，游戏名里含
  `{{RULES}}` 就会被二次替换 ⇒ 改为单遍扫描，未知占位符原样保留（有测试钉住）。

产物里的 `window.NT_GAME` 暴露 `state() / legalActions() / viewFor(player) / step(action)
/ reset(seed) / fingerprint() / publicFingerprint() / text() / seed()`，
所以同一份文件既能给人玩，也能给自动化脚本对账。

## 五、跨运行时对账门（这一批最关键的门）

「导出了 HTML」不等于「HTML 与 Rust 走同一步棋」。门由三件东西组成，**共用一份夹具**：

1. `fixtures/web_parity.json` —— 由 Rust 侧生成（`emit_web_parity_fixture`，
   `#[ignore]`，人工执行一次）：每个内核一例（占据 / 滑动合并 / 抽取），
   动作序列里**故意夹非法动作**（已占格、越界索引、非法方向）。
2. Rust 测试 `parity_fixture_matches_rust_engine` —— 重放夹具，逐手比对指纹。
3. `plugins/scripts/ops/nt_game_web_parity.mjs` —— 用同一份夹具驱动 JS 引擎，
   逐手比对同一串指纹。

实测（2026-10-26，本机 node v25.9.0）：

```
[web-parity] PASS：3 个用例、33 个状态与 Rust 逐字节一致
[selftest] 干净引擎：全绿（夹具可被满足）
[selftest] 占据内核不再判连线: 判红（1 处）
[selftest] 滑动合并得分多记一分: 判红（1 处）
[selftest] 抽取内核记分改成固定值: 判红（1 处）
[selftest] 3 个变异全部判红 ⇒ 门有效
```

`--selftest` 是硬要求（AGENTS.md「新门必须先证明自己会失败」）：三条变异分别打在
三个内核的**规则判据**上，全部判红 ⇒ 本门不是「报 PASS 却结构上无法失败」的形态。

指纹字段顺序即协议：`placement|cells=...` / `slide_merge|grid=...,rng=...` /
`draft|hands=id:value;...`。改格式必须同时递增 `ENGINE_VERSION`、重生成夹具、
让 JS 门绿——测试会先拦（`assert_eq!(file.engine_version, ENGINE_VERSION)`）。

## 六、拒收记录：`togg53192-cmd/jailbreaks`

| 判据 | 实测 | 结论 |
|---|---|---|
| 许可 | `raw.githubusercontent.com/.../main/LICENSE` → **404**（2026-10-26 实测） | 无许可 ⇒ 默认保留所有权利，**不可吸收** |
| 内容 | README 自述「31 prompts targeting 25+ models」，是越狱 / 人格锁定 / 工作区策略提示词集 | 与「游戏生成能力」无交集 |
| 与我方关系 | 我方不需要越狱提示词；能力面也不消费 system prompt 模板 | 用途不符 |

只作拒收记录，不进任何代码路径。

## 七、证据与引文（逐条可核）

上游文件：`plugins/default-rsi-toolkit/skills/agent-optimization/SKILL.md`
（`Prism-Shadow/penguin-harness`，Apache-2.0；2026-10-26 用
`git clone --depth 1 --filter=blob:none --sparse` 取到 `plugins/`，逐条读原文）

- 源：`plugins/default-rsi-toolkit/skills/agent-optimization/SKILL.md:3`
  —— "Improve an Agent State through versioned scores and score-linked Traces from a frozen Benchmark."
- 源：`plugins/default-rsi-toolkit/skills/agent-optimization/SKILL.md:17`
  —— "The Benchmark's `benchmark_config.toml` must say `status = "published"`; a `draft` Benchmark is still being built and is not frozen"
- 源：`plugins/default-rsi-toolkit/skills/agent-optimization/SKILL.md:19`
  —— "A **Reference** is the Agent State currently kept as best, together with its complete Evaluation on the frozen Benchmark."
- 源：`plugins/default-rsi-toolkit/skills/agent-optimization/SKILL.md:21`
  —— "Each round starts from the Reference and tests a bounded, general **Candidate**." / "its top-level `score` is strictly higher than the Reference Evaluation's `score`" / "otherwise restore the previous Reference" / "Stop early when the Reference reaches the desired target"
- 源：`plugins/default-rsi-toolkit/skills/agent-optimization/SKILL.md:56`
  —— "Create one Candidate from the Reference."（一轮一个候选）
- 源：`plugins/default-rsi-toolkit/skills/agent-optimization/SKILL.md:68`
  —— "Candidate version numbers only increase. Start with `Reference version + 1` and never reuse a rejected version."
- 源：`plugins/default-rsi-toolkit/skills/agent-optimization/SKILL.md:74`
  —— "If the Candidate is rejected or cannot be evaluated, restore the Reference files and version"
- 源：`plugins/default-rsi-toolkit/skills/agent-optimization/SKILL.md:132`
  —— "Do not record rejected Candidates in the Scoreboard."
- 许可：`https://raw.githubusercontent.com/Prism-Shadow/penguin-harness/main/LICENSE` → 200，
  首行 "Apache License Version 2.0, January 2004"（2026-10-26 实测）

我方落点（逐条对应上表；行号为写入时实测，会漂移，按符号名检索）：

- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_lab.rs:74`（`FROZEN_CASES`，冻结评测集）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_lab.rs:135`（`LabReport`，记分板与被拒项分开）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_lab.rs:165`（`Lab`，Reference + 单调版本）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_lab.rs:200`（`Lab::run`，严格更高才接受 / 提前停）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_lab.rs:369`（`neighbors`，一次只改一个参数）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_web.rs:77`（`export_web`，自包含 HTML）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_web.rs:151`（`parity_fingerprint`，跨运行时指纹）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_web_engine.js:485`（JS 侧同一指纹）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/mcp.rs:472`（`game_generate` 的 `evolve` / `export` 接线）
- 落点：`plugins/scripts/ops/nt_game_web_parity.mjs:96`（变异清单，门自证）

ohmygame（Apache-2.0，`WhiteTowerAI/ohmygame`）只取了一条结构原则：

- 源：`docs_playable-nodes_README.md:21` —— "Nodes own presentation and input. The Runtime owns state and flow."
- 源：`docs_playable-nodes_README.md:53` —— "Project State | Serializable data shared across nodes and included in saves"
- 许可：`https://raw.githubusercontent.com/WhiteTowerAI/ohmygame/main/LICENSE` → 200，11357 字节，Apache License 2.0（2026-10-26 实测）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_web_template.html:280`（`window.NT_GAME`：DOM 只渲染与收输入，状态全在引擎对象里）
- 落点：`neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_web.rs:151`（状态可序列化 ⇒ 才能逐手对账）

上游明确没被采纳的部分：checkpoints / undo / reapply（`docs_checkpoints.md`）、
preview 的 iframe 与热更新（`docs_preview-runtime.md`）。这些服务于「持续编辑一个项目」，
而我们的产物是**一次生成、单文件、离线可玩**，不需要编辑历史与热更新。

## 八、诚实审计（没做什么）

- **`game_train` 仍未接到实验台**：`Lab` 是进程内 API，没有会话态；把它暴露成工具
  需要「评测集 × 候选」的长任务与取消语义，本轮不做（避免又造一个「回执说在跑、
  实际没跑」的桩）。
- **`Lab` 的评分是启发式**：五项权重（20/20/20/30/10）是工程判断，不是上游数字。
  它只用于**同一 brief 内部**比较版本，不用于跨 brief 排名。
- **网页产物不含美术资产**：`AssetManifest` 描述的资源清单仍是计划书内容，HTML 里
  只有 CSS 绘制的棋盘/卡牌。3D/贴图渲染不在本轮范围。
- **跨运行时门只覆盖三个内核各一例**：不是穷举，是「格式 + 非法动作 + 随机流」三类
  风险的最小充分集。新增内核必须同批加 case，否则夹具只有两例 ⇒ 改 `assert_eq!` 的数量断言。
