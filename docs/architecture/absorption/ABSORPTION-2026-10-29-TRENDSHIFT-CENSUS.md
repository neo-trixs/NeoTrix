# 吸收记录 2026-10-29：trendshift.io 榜单普查（1300 仓库）

> 用户输入：`https://trendshift.io/` 所有榜单项目。
> 本文件记录**采集方法与已固化数据**；机制层吸收见
> `ABSORPTION-2026-10-29-PRODUCTION-KERNEL.md`（本批 12 个精选来源的熔炼结果）。

## 采集范围与方法（可复跑）

- 时间榜四页：`/`（live）、`/weekly`、`/monthly`、`/yearly`，各 25 条 ⇒ 100 行。
- 主题榜：`/topics` 索引页列出 **64 个主题**，逐页抓取，每页 17–21 条。
- 解析方法：页面为 Next.js App Router RSC 流，仓库对象在
  `self.__next_f.push` 的转义 JSON 里，键为
  `repository_id / full_name / description / language / watchers / forks / created_at`；
  主题页在 `initialRepositories` 数组。时间榜与主题榜合并去重。
- 实测总量：**1300 个唯一仓库**；其中 59 个同时出现在 ≥2 个榜单。
  固化数据（含 stars/forks/language/描述/来源榜单）：
  `docs/architecture/absorption/data/trendshift-2026-10-29.json`（456 KB，1300 条）。
- 与本仓已有工作的交叠：1300 个中 **34 个**已在 `docs/`、`plugins/`、`neotrix-core/` 等被引用过
  （例如 `anomalyco/opencode`、`anthropics/claude-code`、`NousResearch/hermes-agent`、
  `MiniMax-AI/mcode-stack`、`pbakaus/impeccable`）⇒ 榜单普查的主要价值不是「发现新仓库」，
  而是确认本仓既有吸收方向与社区热度一致，并为下一批挑源提供覆盖面。

## 家族聚类（按名称+描述的粗略关键词，非精确分类）

| 家族 | 数量 | 代表（按 stars） |
|---|---|---|
| ui-design | 103 | `Leonxlnx/taste-skill` 类设计技能仓 |
| creative-video | 99 | `storytold/photocraft`、`moeru-ai/airi` |
| model-infra | 99 | `imputnet/cobalt`、各家 inference/gateway |
| agent-harness | 87 | `mmparko/dsh-purge`(2622★)、`t3dotgg/tstack`(2287★)、`perplexityai/SPACE`(1994★) |
| memory-kb | 86 | `hsuanshao/AgentMemory`（L0→L3 分层记忆 + BM25+向量召回） |
| doc-parse | 58 | OCR / office / pdf 系 |
| build-perf | 55 | 构建缓存、包管理器、性能工具 |
| eval-bench | 54 | eval / 测试 / 质量门 |
| game-sim | 50 | 游戏与平衡、模拟 |
| browser-web | 41 | 浏览器自动化、抓取 |
| security | 22 | 渗透、审计、沙箱 |
| 未归类 | 546 | 垂直应用（交易、求职、家居等） |

## 选源判据（本批为什么只取 12 个）

用户判据是「挖掘本质核心的生产逻辑，熔炼为自身核心能力」，不是「按榜单逐个移植」。
因此在 1300 个仓库里按**生产逻辑缺口的证据强度**挑源：候选必须能回答
「哪一种**失败方式**它已经用工程手段解决过」。12 个入选来源分别对应生产核的六件事
（目标契约 / 设定连续性 / 选择性重跑 / 可重放 / 费用对照 / 发布判定），
映射与逐条引文见 `ABSORPTION-2026-10-29-PRODUCTION-KERNEL.md` 的「证据/引文」段。
未被选中的仓库不是被否决；数据已固化，下一批可按家族直接查询。

## 证据/引文

- 榜单入口与四张时间榜：https://trendshift.io/ 、https://trendshift.io/weekly 、
  https://trendshift.io/monthly 、https://trendshift.io/yearly
  （2026-10-29 抓取，每榜 25 条；页面结构为 `self.__next_f.push` RSC 流）
- 主题索引与样例主题页：https://trendshift.io/topics 、https://trendshift.io/topics/ai-memory 、
  https://trendshift.io/topics/ai-agent （索引页列出 64 个主题，样例页给出 `initialRepositories` 结构）
- 固化数据（1300 条，本仓内）：`docs/architecture/absorption/data/trendshift-2026-10-29.json`
  字段：`full_name / description / language / stars / forks / created_at / boards`
- 消耗方（本批接线点）：`crates/neotrix-neobot/src/nt_production_kernel.rs:600`（default_plan，
  按交付物种类投影）、`neotrix-core/src/main.rs:202`（`produce` 子命令）

## 边界

- 榜单是**热度信号**，不是质量证明；stars 数在页面上是 `watchers` 字段，本文件按页面原值记录。
- 家族聚类由关键词匹配得到，`other` 占 546 条属正常；不得用聚类数字支持「某方向已饱和」这类断言。
- 本文件不承诺追新；下一次普查应重跑同一脚本路径（方法段即复现说明）。
