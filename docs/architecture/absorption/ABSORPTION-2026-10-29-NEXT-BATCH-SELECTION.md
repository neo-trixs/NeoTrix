# 吸收选源 2026-10-29：下一批（按失败方式，不按 stars）

> 上游数据：`docs/architecture/absorption/data/trendshift-2026-10-29.json`
> （1300 个唯一仓库，2026-10-29 抓取）。
> 判据沿用上一批：**这个仓库用工程手段解决过哪一种失败方式**，而不是它有多少星。
> 本文件只做**选源与判定**，不声称已吸收；任何落代码的批次必须同会话接到生产可用（R-P79）。

## 方法（本次修正）

1. 先按主题榜家族分组（ui-design / creative-video / model-infra / agent-harness /
   memory-kb / doc-parse / build-perf / eval-bench / game-sim / browser-web / security）。
2. **再按失败方式筛**：每个候选必须能回答「它防住了哪种具体故障」。
3. **最后读代码 grounding**：候选机制若本仓已有，按 NTS-B10.2「化为已有」处理，不重复吸收。
   本批用这条挡住了一次误选（见下「已在生产，不选」）。

家族计数（排除仓内已引用的 83 个名字后，按描述关键词粗分）：agent-harness 182 ·
ui-design 237 · model-infra 153 · creative-video 120 · game-sim 38 · browser-web 35 ·
doc-parse 33 · memory-kb 22 · eval-bench 22 · build-perf 17 · security 9 · 其余未归类。

### 榜单噪声（必须先说）

星数排序在本批**不可用作质量信号**：

- `ui-design` 家族按星数头名是 `iawia002/lux`（视频下载器）与 `mhogomchungu/media-downloader`（下载器 GUI），
  与界面设计无关；
- `agent-harness` 头名是 `Arekejoker/qwen21-nsfw-pose-skill`（提示词配方包），不是 harness ；
- `eval-bench` 里混入登录/验证 SaaS（`keslr/keslr_connect`）。

⇒ 家族聚类只是**检索入口**，选源必须逐条读描述与 README（本文件每个入选项都带行号引文）。

## 入选（按失败方式排序）

| 家族 | 来源 | 许可 | 它解决过的失败方式 | 本仓落点 | 优先级 |
|---|---|---|---|---|---|
| memory-kb | `fudan-generative-vision/Remory` | MIT | **压缩后丢状态**：compaction 摘要之外补一层残余记忆，在下一次 compaction 生效，并可选择 checkpoint | `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/context_budget.rs:7` | P1 |
| doc-parse | `crunz-ai/nativePDF-structurer` | Apache-2.0 | **数字原生 PDF 被 OCR 猜坏**：不用 OCR，靠文字层/字体/坐标/矢量路径，产可审计的 Markdown+表格+IR | `neotrix-core/src/l1_action/nt_file_ability/doc_parse.rs:98`（`pdf_bytes_to_filemodel`，唯一 live PDF 路径） | P1（落点已修正，见下） |
| browser-web | `YOLOW92/pagesift` | AGPL-3.0（只取设计） | **抽取结果悄悄缺内容**：`partial_content` / `replies_omitted` 显式告警；另有私网 IP/DNS rebinding 守卫 | `neotrix-core/src/l2_perception/nt_world/nt_world_scrape.rs:113`（`ScrapeResult` 只有 `error`，无残缺表示） | P1（本批首落地） |
| security | `plimsollmark/plimsoll` | Apache-2.0 | **沙箱隔离声明无法核验**：每次请求要求最低 isolation tier，核对服务对输入/结果的记账，记录可分别签名 | `neotrix-core/src/l3_embodiment/nt_sandbox.rs:28` | P2 |
| eval-bench | `Danielxu0208/rsi_eval` | Apache-2.0 | **自进化实验不可比/不可恢复**：`candidate -> evaluate() -> feedback` 统一边界，快照候选与任务身份，结果可显式恢复 | `plugins/scripts/ops/nt_harness.py:1794` | P2 |
| agent-harness | `dominikmartn/harp` | AGPL-3.0（只取设计） | **多 agent 状态不可见**：每行显示 working/waiting/done 与未读标记；额度窗口独立显示 | `plugins/scripts/ops/nt_worktree_gate.sh`（`check` 输出） | P3 |

落地边界：

- P1 三项都属于「**补判据/补字段**」，不是搬实现：Remory 的模型权重不取（我们是纯规则），
  只取「compaction 必须带 checkpoint 且可回载」；nativePDF 只取「文字层优先 + provenance + IR」；
  pagesift 只取「抽取结果必须显式声明残缺」。
- **落点修正（2026-10-29 读码后）**：nativePDF 原定落点 `doc_parse.rs:382`（`PdfParseMode`）
  实测是**死开关** —— `NoOcr` 只出现在定义与 `from_env` 解析，没有任何分支读 `.mode`；
  `PdfParseResult`/`PdfParseMetadata` 全仓零构造点；live PDF 路径
  `pdf_bytes_to_filemodel`（`doc_parse.rs:98`）走 anydoc 文本抽取，**全程不做 OCR**。
  ⇒ 该落点第一步不是叠 provenance，而是**先决定这套 mode 是删掉还是真接分支**；
  在它变成活开关之前，nativePDF 不排在本批首位。pagesift 的缺口是真的（`ScrapeResult`
  只有 `error`），改列本批首落地。
- AGPL 两项只取设计判据，不复制代码（NTS-B10）。
- `harp` 的额度环与 `magpie-quota` 技能重叠，本批只取「哪个窗口需要我」的呈现判据。

## 已在生产，不选（化为已有）

| 来源 | 为什么曾被选中 | 代码证据 | 结论 |
|---|---|---|---|
| `firecrawl/anydoc`（MIT，23209★） | 家族头名：Word/PPT/Excel/PDF → GFM | `neotrix-core/Cargo.toml:206`（`anydoc = { version = "0.2" }`，默认 feature）· `neotrix-core/src/l1_action/nt_file_ability/doc_parse.rs:5`（`use anydoc::model::…`） | 已在生产；本批**不重复吸收**。可做的只有版本升级与 PDF 路径补齐，属维护不是吸收 |

这条是本批最重要的方法学结果：**按家族+星数初筛会把「已经跑在生产里的库」再次选进来**，
所以 NTS-B10.2 的 grounding 步骤不能省。

## 同族但本批不选（附改判条件）

| 来源 | 同族 | 不选理由 | 什么情况下改判 |
|---|---|---|---|
| `ZipengWu365/TOMC`（MIT） | memory-kb | 与 Remory 同一失败方式（上下文压缩），README 自述 0.2.1 preview，证据强度弱于 Remory | Remory 落点验证失败，或 TOMC 发布稳定版并有回归数据 |
| `storytold/filmcraft` / `photocraft`（Rust） | creative-video | 解决的是非线性编辑器内部状态，不是生产核的六类失败 | 我们开始做编辑器 UI 时 |
| `datalab-to/indra` | model-infra | OCR 模型，与 doc-parse 已有 anydoc/PDF 路径重叠 | 扫描件识别成为瓶颈时 |
| `firelex/jeff` | model-infra | 0.8B「选项之间做决定」模型；我们的路由是规则+网关，不引本地小模型 | 需要低成本二选一判定且规则不够时 |
| `rolldown/rolldown` | build-perf | JS 生态打包器，与 Rust workspace 构建无关；target 回收本会话已并入 worktree 门 | 前端构建进仓时 |
| `ahwootech/BRUTAL` / `Jantt` | game-sim | 游戏框架/甘特图引擎，没有可搬的验收判据 | 游戏运行时需求明确后 |
| `outcrawlai/scout` | browser-web | 浏览器 agent，与我们已有抓取/自动化重叠 | pagesift 的残缺告警落地后仍缺 agent 调度时 |

## 证据/引文

> 引文均取自各仓库 README（2026-10-29 抓取，`raw.githubusercontent.com`）。AGPL 仓库只取设计判据。

- 压缩后丢状态：https://github.com/fudan-generative-vision/Remory/blob/main/README.md
  （MIT，README:11-13「supplements an agent's compaction summary with learned soft memory … helping
  the frozen model continue its work across compactions」；README:24-29 `/remory load` 选择 checkpoint、
  在下一次成功 compaction 生效）
  落点 `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/context_budget.rs:7`（`ContextBudget`）
- 数字原生 PDF 不靠 OCR：https://github.com/crunz-ai/nativePDF-structurer/blob/main/README.md
  （Apache-2.0，README:9「零 OCR、零模型依赖」；README:41-43 用文字层/字体/坐标/矢量路径建立可审计结构；
  README:46 可作为 RAG 的结构化输入层）
  落点 `neotrix-core/src/l1_action/nt_file_ability/doc_parse.rs:382`（`PdfParseMode`，已含 `NoOcr`）
- 抽取残缺必须显式声明：https://github.com/YOLOW92/pagesift/blob/main/README.md
  （AGPL-3.0，只取设计，README:188「results that admit what they missed」；README:204-206
  `partial_content`/`replies_omitted` 告警；README:344 私网 IP 过滤与 DNS rebinding 守卫）
  落点 `neotrix-core/src/l2_perception/nt_world/nt_world_scrape.rs:113`（`ScrapeResult` 目前只有 `error`，无残缺字段）
- 沙箱声明可核验：https://github.com/plimsollmark/plimsoll/blob/main/README.md
  （Apache-2.0，README:16-19 每次请求要求最低 isolation tier、核对服务对输入/结果的记账、记录可分别签名）
  落点 `neotrix-core/src/l3_embodiment/nt_sandbox.rs:28`（`SandboxMode`）
- 自进化实验可恢复：https://github.com/Danielxu0208/rsi_eval/blob/main/README.md
  （Apache-2.0，README:9 `candidate -> evaluate() -> task feedback`；README:29-31 快照候选、记录任务与来源身份、结果可恢复）
  落点 `plugins/scripts/ops/nt_harness.py:1794`（`main`，现有冻结评测/棘轮入口）
- 多 agent 状态可见：https://github.com/dominikmartn/harp/blob/main/README.md
  （AGPL-3.0，只取设计，README:9 一行说清哪个 agent 需要你；README:37 working/waiting/done 与未读标记；
  README:55 额度窗口与重置时间）
  落点 `plugins/scripts/ops/nt_worktree_gate.sh` 的 `check` 输出（现有「脏/近3h活动」列）
- 已在生产的反例：https://github.com/firecrawl/anydoc （MIT，README:9 转换 Word/PPT/Excel/PDF 为 GFM）
  落点 `neotrix-core/Cargo.toml:206`、`neotrix-core/src/l1_action/nt_file_ability/doc_parse.rs:5`
  ⇒ 已吸收，本批不重选

## 本批边界

- 只选源，**未落代码**；不触发 R-P79（该规则约束的是「声称吸收」的批次）。
- 家族聚类与星数是**检索信号**，不是质量证明；引文行号以 2026-10-29 抓取的 README 为准，上游改动须重取。
- 下一批建议顺序：P1 三项先做**判据级**落地（字段/告警/checkpoint），再评估 P2；
  每项落地时必须带单测与真实输入 dogfood，沿用 `ABSORPTION-2026-10-29-PRODUCTION-KERNEL.md` 的验证口径。
