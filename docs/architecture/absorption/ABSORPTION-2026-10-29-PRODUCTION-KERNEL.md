# 吸收记录 2026-10-29：跨域生产核（Production Kernel）

> 批次：reveric / ArcReel / game-balance-audit / lightpanda / explain-skill / shannon /
> autoresearch / mcode-stack / agent-purge / multi-agent-repo-protocol / huacnlee-cargo /
> trendshift 榜单普查（1300 仓库，见姊妹文档 `ABSORPTION-2026-10-29-TRENDSHIFT-CENSUS.md`）。
>
> 规则依据：NTS-B10（只取判据，不复制实现；记录真伪是唯一硬停）＋ R-P79（同会话接到生产可用）。

## 一句话结论

小说、短剧、游戏、讲解视频在表面上是四种产物，但它们的生产失败方式**是同一组**：
目标没写清、设定前后矛盾、改一处不知道重跑哪些、结果无法复现、把采样噪声当结论、
费用只有估算没有实际。本批次把这六件事固化为一个纯判定的**生产核**
（`crates/neotrix-neobot/src/nt_production_kernel.rs`），产物格式只作为最后一步的投影。
交付物种类只影响默认计划插入哪一段，不影响验收结构。

## 为什么不是逐仓库吸收功能

用户的判据是「挖掘其本质核心的底层技术逻辑，熔炼为自身核心能力；结果只是外在表现形式」。
因此 12 个来源仓库没有一个被按功能移植：AGPL 仓库（reveric / ArcReel / lightpanda / shannon）
**只取设计判据**，其余仓库取的是已被其生产环境验证过的检查规则。落地物是一个**类型系统 +
纯判定函数**，不是任何来源仓库的代码改写。

## 生产核的六件事与对应类型

| 失败方式 | 类型/函数 | 语义要点 |
|---|---|---|
| 目标没写清 | `GoalCheck` + `CheckRule` | 目标必须是一句可检查的话（`statement` 原文进报告） |
| 采样噪声当结论 | `Measurement` + `Verdict` + `evaluate` | 精确值/采样值分开；采样未达标但差距落在 95% 区间内 ⇒ `Borderline`（证据不足，不是发现）；采样无次数/无区间 ⇒ `NotMeasured`（不等于达标） |
| 设定前后矛盾 | `Canon` + `Fact` + `contradictions` | 同一主体同一谓词、有效期重叠、值不同 ⇒ 冲突；有效期按**半开区间** `[from, to)` ⇒ 首尾相接是演变不是冲突 |
| 改一处不知道重跑什么 | `ProductionPlan` + `invalidated_by` | 有向无环图；改动一个阶段 ⇒ 只重跑它的传递依赖闭包 |
| 结果无法复现 | `RunManifest` + `replay_key` | 阶段/种子/模型/提示摘要/输入摘要/引擎版本逐字段纳入摘要（复用 `nt_determinism::Digest`） |
| 费用只有估算 | `CostPair` + `drift_ratio` | 实际值没有可信来源（`measured=false`）时不得当 0 报 |
| 发布判定 | `ProductionReport::release_ready` | 计划无效 / 设定冲突 / 硬目标未达标或未测量 ⇒ 阻断；`Borderline` 不阻断 |

默认计划 `default_plan(kind)` 固定八件事：goals → canon → plan → materialize → (adapt|simulate)
→ audit → evaluate → compose → project；`kind` 只决定插入 `revision` / `storyboard` /
`simulate` / `rung` 中的哪一个，以及投影能力（如 `video.render` 与 `game.package`）。
这就是「交付物只是投影」的可执行表述。

## 工具链落地（同会话接线）

- 库：`crates/neotrix-neobot/src/nt_production_kernel.rs`（纯判定，不调模型、不读网络、不写文件；
  16 个单测）。
- CLI：`neotrix produce --spec <file> [--json]`，入口 `neotrix-core/src/entry/nt_production.rs`，
  子命令注册 `neotrix-core/src/main.rs` 的 `Commands::Produce`。
- 语义：报告文本 + `blocked:` 行；`--json` 输出 `ReportView`（在报告之外补
  `release_ready`/`blocking_reasons` 两个计算字段，内核结构不变）。
- 退出码：`release_ready=false` ⇒ 1，可当发布门；解析/读取错误 ⇒ 1 并带回 serde 行列。
- 实测（dogfood，见下）：短剧 spec（真实冲突＋采样 borderline）文本/JSON 两模式均正确阻断；
  游戏 spec（无冲突、采样达标）退出码 0，费用漂移 +30% 如实打印。

## 证据/引文

> 引文均摘自各仓库 README（2026-10-29 抓取），不逐字复制实现。AGPL 仓库只取设计判据（NTS-B10）。

- 目标写成可检查项、精确与模拟二分、每个模拟值带 95% 区间：
  https://github.com/chugligames/game-balance-audit （MIT，README:6、18-24）
  落点 `crates/neotrix-neobot/src/nt_production_kernel.rs:103`（GoalCheck/CheckRule）、`:144`（Measurement）
- 「固定种子，一次运行是种子的纯函数；落在采样噪声内的目标偏差记为 borderline，不作为发现」：
  https://github.com/chugligames/game-balance-audit （MIT，README:96-103）
  落点 `crates/neotrix-neobot/src/nt_production_kernel.rs:179`（Verdict）、`:207`（evaluate）
- 设定库＋连续性核验＋人物与关系演变（「提取关键事实、核验前后连续性，避免设定吃书」）：
  https://github.com/looplj/reveric （AGPL-3.0，只取设计，README:81、95、113）
  落点 `crates/neotrix-neobot/src/nt_production_kernel.rs:234`（Fact）、`:301`（Canon）、`:329`（contradictions）
- 「可检视、可恢复的生产流水线」＋「估算费用与实际用量对照」：
  https://github.com/ArcReel/ArcReel （AGPL-3.0，只取设计，README:118、122）
  落点 `crates/neotrix-neobot/src/nt_production_kernel.rs:566`（invalidated_by）、`:714`（CostPair）
- 「探索一次，产出确定性脚本零 token 重放」（deterministic and token-free）：
  https://github.com/lightpanda-io/browser （AGPL-3.0，只取设计，README:198-204）
  落点 `crates/neotrix-neobot/src/nt_production_kernel.rs:685`（replay_key）
- 「简化会悄悄丢事实；每个模式都保事实并对照源文」：
  https://github.com/undefined-ui/explain-skill （MIT，README:89-90）
  落点 `crates/neotrix-neobot/src/nt_production_kernel.rs:854`（audit：目标 statement 原文进报告）、
  `neotrix-core/src/entry/nt_production.rs:30`（ReportView 原样携带）
- 「没有可复现的概念验证就不进报告 / 严重度门只数 exploited 的发现」：
  https://github.com/KeygraphHQ/shannon （AGPL-3.0，只取设计，README:77、169、196）
  落点 `crates/neotrix-neobot/src/nt_production_kernel.rs:775`（release_ready：未测量即阻断）
- 「只改一个文件＋固定时间预算，使实验直接可比；结果改善则保留，否则丢弃」：
  https://github.com/karpathy/autoresearch （README:92 声称 MIT，但仓库无 LICENSE 文件，按无许可只取设计，README:63-64）
  落点 `crates/neotrix-neobot/src/nt_production_kernel.rs:600`（default_plan：阶段隔离使重跑范围可比）
- 「一次一个变更的小 eval、重复跑、看翻转的任务」：
  https://github.com/MiniMax-AI/mcode-stack （MIT，README:139）
  落点 `crates/neotrix-neobot/src/nt_production_kernel.rs:566`（invalidated_by：只重跑依赖闭包）
- 「同一份 persona 单源写入，总开关关闭时全部撤回、不留残渣」：
  https://github.com/ZiChuanLan/agent-purge （MIT，README:25、55）
  落点 `crates/neotrix-neobot/src/nt_production_kernel.rs:301`（Canon 单一真源＋有效期回退）
- 「文件是唯一通道；每条可机器检查的规则都上机器检查」：
  https://github.com/Soda-null/multi-agent-repo-protocol （MIT，README:19、30-32）
  落点 `neotrix-core/src/main.rs:202`（Produce 子命令）、`:1176`（阻断 ⇒ 退出码 1）
- 构建目录自清理（闲置 7 天先清、再按 LRU 收敛到 10GiB/两倍上次构建上限）：
  https://github.com/huacnlee/cargo （MIT 或 Apache-2.0，README:93-98，双许可）
  落点：本批次**未落代码**（理由见下节「未落地与后续」），判据已记录。

## 验证记录（2026-10-29）

- 库测试：`cargo test -p neotrix-neobot --lib nt_production_kernel` ⇒ **16 passed**（worktree 与主工作树各跑一次）。
- 接线测试（bin 目标，entry 不在 lib 内）：`cargo test -p neotrix --bin neotrix entry::nt_production`
  ⇒ **6 passed**；这是一条实测教训：先用 `--lib` 跑 `production` 看到 60 passed 是**假信号**
  （匹配到无关测试名），entry 模块树只在 bin 目标编译，见 `neotrix-core/src/entry/mod.rs` 顶部注释。
- 命名门实测：首版入口文件命名为 `entry/production.rs`，被 pre-commit 的「新增文件必须 `nt_` 前缀」
  判红（既有债放行，只拦新增）⇒ 改为 `entry/nt_production.rs` 后 worktree 重跑 6 测试仍绿。
  这条门**在我身上生效过**，不是纸面规约。
- 编译：worktree（HEAD＋本批文件）`cargo check -p neotrix --bin neotrix` ⇒ 0 error（仅 3 条既有 warning）。
- 主工作树：`cargo test -p neotrix-neobot --lib nt_production_kernel` ⇒ 16 passed；
  `cargo check -p neotrix --bin neotrix` 失败，**错误全部在另一窗口的未跟踪 WIP**
  `neotrix-core/src/l5_cognition/nt_crystal_core/nt_browser_stealth.rs:56`（4 条语法错误），
  本批 5 个文件 0 error（与 worktree 已验证副本 md5 相同）。待该窗口落定后主树 bin 应直接绿。
- dogfood（worktree 构建的二进制）：
  - 短剧 spec（集数精确 12、RTP 采样 0.965±0.01、身份 `[1,10)→[10,12)` 演变、配枪编号真实重叠）：
    文本模式打印 `goal episodes: pass` / `goal rtp: borderline` / 1 条设定冲突 / `release_ready: false`，
    退出码 1；`--json` 严格可解析（stdout 纯 JSON），`release_ready=false`、`blocking_reasons` 1 条。
  - 游戏 spec（RTP 0.953±0.003、符号 9、无冲突、费用 0.4→0.52）：
    `goal rtp: pass` / `goal symbols: pass` / `drift +30.0%` / `release_ready: true`，退出码 0。
  - 说明：身份首尾相接判为演变、配枪编号重叠判为冲突——两条断言同时出现在同一份 spec 里，
    证明半开区间语义在真实输入上生效，而不是只在单测里。

## 未落地与后续

- **huacnlee/cargo 的 target 目录 LRU 自清理**：2026-10-29 已落地 —— 判据并入
  `plugins/scripts/ops/nt_worktree_gate.sh` 的 `clean`（`plan_clean`：闲置≥7天先清 → LRU 压到
  10240M → 近 60 分钟动过不碰），未新写脚本；`selftest` 新增 6 条断言，变异探针（LRU 阈值提到
  999999）实测见红。文档见 `plugins/scripts/ops/WORKTREE-GATE.md`「target 回收策略」。
- **mcode-stack / marp 的其余规则**（tool-budget-audit、commit 归属 trailer 等）：与本仓已有机制
  重合度高（`.neotrix/task-index.json`、提交归属门），已按 NTS-B10.2「化为已有」处理，不新增模块。
- **autoresearch 的许可**：README:92 写 MIT，但 `raw.githubusercontent.com/karpathy/autoresearch/master/LICENSE`
  为 404、仓库文件列表无 LICENSE ⇒ 按「无许可」处理，只取设计判据。若上游补上 LICENSE，可重评。
- **生产核的下一批消费方**：2026-10-29 已落地 —— `nt_core_plan` 的 `E8Plan` 持有
  `ProductionPlan`（结构真源）并经 `rerun_closure` 消费 `invalidated_by`，`PlanMetrics` 的费用
  改用 `CostPair`（见 `neotrix-core/src/l5_cognition/nt_core_plan/mod.rs:21`、`:305`）；
  `nt_core_simulate_engine` 的每个场景记录 `Measurement` 并提供 `verdict()`（见
  `neotrix-core/src/l1_action/nt_core_simulate_engine.rs:108`、`:114`），
  后台 loop Phase 7 的仿真前提已改为消费 `Verdict` 并进入 Phase 8 收敛门
  （`neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/handlers_consciousness/nt_consciousness_tick.rs:750`）。
  **口径**：`E8Plan`/`PlanGenerator` 在本仓**没有外部消费者**（可靠计数 9 处命中
  全部在模块内，含 7 处测试）⇒ 这条接线是**能力储备**，不是已产生运行收益；
  不要据此认为计划侧已在跑。`SimulateEngine` 则有生产消费者（后台 loop / audit /
  credit stages），其判定会真的进入收敛门。
