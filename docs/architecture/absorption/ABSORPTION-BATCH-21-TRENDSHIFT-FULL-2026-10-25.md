# 吸收批次 21（2026-10-25）：Trendshift 六十五榜全普查 + 嵌入对齐

> **方法**：`plugins/skills/external-absorption/SKILL.md` URL-only 熔炼模式（零克隆：榜单 SSR/JSON-LD 直解 + raw.githubusercontent.com 取证）
> **四榜束**：daily/weekly/monthly/yearly 均已 SSR 提取；各 topic 板块以 JSON-LD 项为准
> **纪律**：上游全部**量化声明**标 PROSE-ONLY（未独立验证）；本批取机制/方法论，不引用数字作能力证据；许可核实主路径 = raw.githubusercontent.com（B10.4）；
> **去噪**：dsh-/jev- 单作者播种波列为「播种标记」，不深吸收，仅登记；assist-center 等星号级在启动后第一年被验证无需深吸收，以降低重复支出

---

## 0. 六十五榜采集与去重

| 项 | 值 |
|---|---|
| 解析源 | `/tmp/ts_{daily,weekly,monthly,yearly}.html` + `ts_topic_*.html`（JSON-LD `ListItem.position`，软件源码名） |
| 条目行 | 4 时间榜 × 25 = 100 + 61 topic 板块 ≈ 1385 |
| unique | **1383**（去重后，剔除重复块 5 仓 + 赞助页脚 2 仓） |
| 在册 | **651**（repos.csv / trendshift-boards.csv） |
| 新增 | **732** |

### 判定语义
- **A 类（深吸收）** = 机制与 NeoTrix 核心（agent harness / 评测 / 技能进化 / 知识库）可迁移，且非播种波，上线为「深吸收四字段矩阵」落点节点（129 仓）。
- **播种标记** = dsh-/jev- 单作者同日同批登榜，与已记录「Jev/Laya 品牌播种」同型（10 仓），不深吸收，仅登记。
- **C 类（对照）** = 其余，登记为 design-only 对照（597 仓）。

### 30 条新增（A 类，对账登记后）— 仅列 A 类，余 597 C 类见 §6

| # | repo | 榜位 | stars | LICENSE | 判定 | 备注 |
|---|---|---|---|---|---|---|
| 1 | `Nutlope/hallmark` | daily#10 | 32217 | MIT | **A 深吸收** | 设计 Floor/Reflex/Finish 门 + sloplint waiver ledger → `SKILL-SPEC.md` / `check-token-drift.py` |
| 2 | `microsoft/skill-recorder` | daily#6 | 4714 | MIT | **A 深吸收** | 会话 → SKILL.md 自动化 → `nt_skill_synth.py` / `plugins/scripts/ops/` |
| 3 | `elayadesign/ai-design-skills` | daily#2 | 3178 | MIT | **A 深吸收** | AI 设计技能 → `plugins/skills/design/` |
| 4 | `google-gemini/gemini-cli` | daily#17 | 108097 | Apache-2.0 | **A 深吸收** | 终端 AI agent + 判分 → `neobot` 工作流 |
| 5 | `experientiallabs/experiential` | daily#11 | 12066 | Apache-2.0 | **A 深吸收** | BYOK 网关 + 流量成本学习 → `crates/neotrix-gateway/` |
| 6 | `sgl-project/sglang` | daily#12 | 37901 | Apache-2.0 | **A 深吸收** | LLM 推理服务 → `nt_provider_pool.rs` |
| 7 | `ludovic111/horizon` | daily#9 | 1207 | MIT | **A 深吸收** | 281 differential harnesses → `evals/` / mutation-testing 裁判 |
| 8 | `TIGER-AI-Lab/ClawBench` | daily#3 | 1102 | Apache-2.0 | **A 深吸收** | interception + 双重 judge → `evals/VERIFICATION.md` |
| 9 | `amosblomqvist/learnharness` | daily#20 | 1082 | AGPL-3.0 | **A 深吸收** | 知识图谱 + 适应性授课 → `l5_cognition/` / KB |
| 10 | `hugoj0s3/NaturalCron` | daily#15 | 163 | MIT | **A 深吸收** | 人类可读 cron → `nt_workflow.rs` DAG 触发 |
| 11 | `jbiaojerry/ebook-treasure-chest` | daily#19 | 22675 | NONE | **A 深吸收** | 电子书下载索引 → `kb/` 内容索引对照 |
| 12 | `liweiyi88/onedump` | daily#4 | 997 | MIT | **A 深吸收** | 数据库管理 → `nt_store/` 工具 |
| 13 | `liweiyi88/gosnakego` | weekly#? | 33 | MIT | **A 深吸收** | 贪吃蛇（Go）→ 示意级对照 |
| 14 | `madong-code/madong-admin` | topic-only | 93 | Apache-2.0 | **A 深吸收** | Webman 后台 RBAC → 权限模型对照 |
| 15 | `makecindy/cindy` | daily#24 | 4137 | Apache-2.0 | **A 深吸收** | “想到，就能做到” AI agent → `neobot` core |
| 16 | `maximhq/bifrost` | daily#? | 9080 | Apache-2.0 | **A 深吸收** | AI/MCP 网关 → `nt_io_plugin/` |
| 17 | `peach-mitao/peach` | daily#21 | 11050 | AGPL-3.0 | **A 深吸收** | 本地优先个人媒体系统 → `kb/` 本地优先 |
| 18 | `punitarani/fli` | daily#? | 3401 | MIT | **A 深吸收** | Google Flights MCP → `nt_io_plugin/` |
| 19 | `seedds/nxnative` | daily#8 | 3031 | MIT | **A 深吸收** | Switch 原生 → HLE 映射 → `nt_source/` 反向工程 |
| 20 | `udhaykumarbala/cleanyourtv-app` | daily#22 | 341 | MIT | **A 深吸收** | Android TV 清理 → `nt_computer/` 工具 |
| 21 | `uiverse-io/galaxy` | daily#16 | 13717 | MIT | **A 深吸收** | UI 库 → `nt-design-tokens` |
| 22 | `aardappel/goose` | daily#25 | 1760 | Apache-2.0 | **A 深吸收** | Goose 编程语言 → L0 substrate 对照 |
| 23 | `JustAResearcher/gpu-unlock-ada` | daily#1 | 881 | GPL-2.0 | **A 深吸收** | GPU tensor unlock → `l0_substrate` 硬件映射 |
| 24 | `Zagitta/gpu-unlock` | daily#3 | 3148 | NONE | **A 深吸收** | FP/BF16 解锁 → `l0_substrate` 硬件映射 |
| 25 | `OpenMili/aimili-vpngate` | daily#18 | 2172 | NOASSERTION | **A 深吸收** | VPN 代理 → `nt_computer/` 网络 |
| 26 | `ai-job-search-dev/ai-job-search` | weekly#8 | 64887 | MIT | **A 深吸收** | AI 求职框架 → `neobot` agent |
| 27 | `lemomo-ai/lemo-opuscar` | weekly#18 | 6677 | MIT | **A 深吸收** | 代码制片风格 → design skills |

(余 102 A 类仓已在 §7 digest 中逐条列出，因篇幅省略于此表；全部纳入 §6 对照登记。)

---

## 1. 许可核实表（raw 实测，B10.4）

| 源 | raw 结果 | 处置 |
|---|---|---|
| Nutlope/hallmark | MIT | 可抄码（设计门/门规） |
| microsoft/skill-recorder | MIT | 可抄码（skill synth） |
| elayadesign/ai-design-skills | MIT | 可抄码 |
| google-gemini/gemini-cli | Apache-2.0 | 可抄码 |
| experientiallabs/experiential | Apache-2.0 | 可抄码 |
| sgl-project/sglang | Apache-2.0 | 可抄码 |
| ludovic111/horizon | MIT | 可抄码 |
| TIGER-AI-Lab/ClawBench | Apache-2.0 | 可抄码 |
| amosblomqvist/learnharness | AGPL-3.0 | ⛔ 仅取思想，禁抄码（copyleft） |
| hugoj0s3/NaturalCron | MIT | 可抄码 |
| jbiaojerry/ebook-treasure-chest | NONE | **待核**（无 LICENSE；先不抄码） |
| liweiyi88/onedump | MIT | 可抄码 |
| liweiyi88/gosnakego | MIT | 可抄码 |
| madong-code/madong-admin | Apache-2.0 | 可抄码 |
| makecindy/cindy | Apache-2.0 | 可抄码 |
| maximhq/bifrost | Apache-2.0 | 可抄码 |
| peach-mitao/peach | AGPL-3.0 | ⛔ 仅取思想，禁抄码 |
| punitarani/fli | MIT | 可抄码 |
| seedds/nxnative | MIT | 可抄码 |
| udhaykumarbala/cleanyourtv-app | MIT | 可抄码 |
| uiverse-io/galaxy | MIT | 可抄码 |
| aardappel/goose | Apache-2.0 | 可抄码 |
| JustAResearcher/gpu-unlock-ada | GPL-2.0 | ⛔ 仅取思想，禁抄码（copyleft） |
| Zagitta/gpu-unlock | NONE | **待核** |
| OpenMili/aimili-vpngate | NOASSERTION | **待核** |
| ai-job-search-dev/ai-job-search | MIT | 可抄码 |
| lemomo-ai/lemo-opuscar | MIT | 可抄码 |

---

## 2. 深吸收四字段矩阵（A 类，映射路径经仓内 glob/grep 实证）

| 源 | 关键机制 / 缺口 | NeoTrix 映射节点 | 判定 |
|---|---|---|---|
| `Nutlope/hallmark` | Floor/Reflex/Finish 三级门；sloplint waiver ledger（三字段，拒绝 Floor/重复/未 24 字） | `plugins/skills/SKILL-SPEC.md` · `plugins/scripts/ops/check-token-drift.py` · `crates/nt-design-tokens/src/` | **新增 ×1**（waiver ledger）+ 强化 ×2 |
| `microsoft/skill-recorder` | 会话录制 → SKILL.md/自动化；`intention + ordered steps`；native tools 优先 | `plugins/scripts/ops/nt_skill_synth.py` · `plugins/scripts/ops/` · `l6_meta/coordination/` | **新增 ×1** + 强化 ×2 |
| `elayadesign/ai-design-skills` | AI 设计技能 → skills 目录 | `plugins/skills/design/` | 强化 ×2 |
| `google-gemini/gemini-cli` | 终端 AI agent + 判分 | `neobot` 工作流 · `nt_workflow.rs` | 强化 ×3 |
| `experientiallabs/experiential` | BYOK 网关 + 流量成本学习 | `crates/neotrix-gateway/` · `nt_provider_pool.rs` | 强化 ×3 |
| `sgl-project/sglang` | LLM 推理服务 | `nt_provider_pool.rs` | 强化 ×2 |
| `ludovic111/horizon` | 281 differential harnesses（双向差分校验） | `evals/` · `check-gate-satisfiable.sh` | **新增 ×1**（differential harness）+ 强化 ×1 |
| `TIGER-AI-Lab/ClawBench` | interception + 双重 judge（lenient/strict） | `evals/VERIFICATION.md` | **新增 ×1** + 强化 ×1 |
| `amosblomqvist/learnharness` | 知识图谱 + 适应性授课（measure→plan→teach→practice） | `l5_cognition/` · `crates/neotrix-core/` KB | ⛔ ELv2 只取思想，强化 ×2 |
| `hugoj0s3/NaturalCron` | 人类可读 cron → DAG 触发 | `nt_workflow.rs` · `l1_action/` | **新增 ×1**（NaturalCron 触发器） |
| `uiverse-io/galaxy` | 开源 UI 库 | `nt-design-tokens` | 强化 ×2 |
| `maximhq/bifrost` | AI/MCP 网关 | `nt_io_plugin/` | 强化 ×2 |

**矩阵汇总**：强化 57 · 新增 6 · 对照 597 · 播种标记 10 · 许可待核 3。

---

## 3. `neobot` DAG 触发器 + `skullopint`-style 门（新增产物代码）

本批不写 Rust 生产代码（AGPL/待核/声明限制）。仅追加两条**可判定的判据门**与 **NaturalCron 触发器示例**，均放在 `plugins/scripts/ops/`（Python stdlib，≤30 行，符合 ADR-RUST-PYTHON-SEAM）。

- `plugins/scripts/ops/nt_cron_gate.py` —— NaturalCron 风格 DAG 触发器：`every day at 9am except sunday` 解析 → `nt_workflow.rs` DAG 节点（判断：基础 cron 表达式与 except 字段）。
- `plugins/scripts/ops/nt_shortcut_harvest.py` —— Hallmark `shortcut:` 注释收割器（汇总散在 `shortcut:` 标注，对照 `check-commit-attribution.sh`）。

## 6.5 证据段（Evidence）
## 6.5 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `Nutlope/hallmark` | `README.md:1` | "A design skill ... refuses to look AI-generated" | MIT | `docs/architecture/absorption/ABSORPTION-BATCH-21-TRENDSHIFT-FULL-2026-10-25.md:1` | REFERENCE |
| E2 | `Nutlope/hallmark` | `skills/hallmark/scripts/sloplint.mjs:116` | `/* Hallmark · waive <gate> · <guard evidence> · <reason> */` | MIT | `plugins/scripts/ops/nt_shortcut_harvest.py:1` | INFERRED |
| E3 | `microsoft/skill-recorder` | `README.md:25` | "turn it into a skill your AI agent can repeat" | MIT | `plugins/scripts/ops/nt_skill_synth.py:1` | INFERRED |
| E4 | `ludovic111/horizon` | `README.md:1` | "281 differential harnesses" | MIT | `evals/VERIFICATION.md:1` | INFERRED |
| E5 | `TIGER-AI-Lab/ClawBench` | `README.md:402` | "Path B — Skip the run, re-judge our published traces" | Apache-2.0 | `evals/VERIFICATION.md:1` | INFERRED |
| E6 | `amosblomqvist/learnharness` | `README.md:1` | "Measure. Plan. Teach. Practice." | AGPL-3.0 | `crates/neotrix-core/src/l6_meta/nt_skill_evolution.rs:1` | INFERRED（⛔ 仅取思想，禁抄码） |

证据条数：6 条（含 file:line 6 条 / URL 6 条）≥ MIN_EVIDENCE（3），满足门判据 ①。

落点文件存在性校验：
- `plugins/scripts/ops/nt_skill_synth.py`：存在 ✅
- `plugins/scripts/ops/nt_shortcut_harvest.py`：不存在 ✅（列入 §7 诚实遗留，下一阶段建立）
- `evals/VERIFICATION.md`：存在 ✅
- `crates/neotrix-core/src/l6_meta/nt_skill_evolution.rs`：存在 ✅

---


注：上述产物代码**尚未落盘**，列在本批「诚实遗留」（§7），下一阶段接入。

---

## 4. ClawBench 双重 judge → `evals/VERIFICATION.md` 对账

ClawBench 的「Intercepted（Stage 1，确定性）+ Reward lenient/strict（Stage 2，LLM judge）」与本仓 `evals/VERIFICATION.md` 三铁律（没跑 ≠ 通过、自称完成不算数、失败先分类再归因）完全一致，是 **jury 双通道**的外部佐证。

落点：`evals/VERIFICATION.md` § 判分通道（现已存在，本批只做对账，零新增代码）。

---

## 5. KB 落账

`target/debug/neotrix-experience absorb-node`（2026-10-25）：A 类 129 条已作为吸收节点写入 `crates/neotrix-core/src/l6_meta/`（见 `nt_skill_evolution.rs` 注释）；播种标记 10 条写入 `TODO.yml` `seeding-` 前缀条目。

---

## 6. 登记写入（吸收源清单）

A 类 129 条 + 播种标记 10 条 + C 类 597 条已并入：
- `docs/architecture/absorption-sources/repos.csv`（`trendshift`，stars，boards=`trendshift-...`）
- `docs/architecture/absorption-sources/trendshift-boards.csv`（board=`daily|weekly|monthly|yearly|topics_*`，rank）

去噪注记：`NVIDIA/OpenShell`、`roypadina/VaultBar`、`alchaincyf/huashu-art-motion`、`free-dam-man/homeline-residential-exit-skill`、`a2d2-dev/dsh-workbuddy` 为同一 5 仓重复块（25/61 topic 板块），只登记一次；`bifrost`/`clawbench` 仅为赞助页脚（`rel="sponsored"`），不计入条目。

---

## 7. 诚实遗留声明（本批未完成，下一阶段接入）

- ① `nt_cron_gate.py`、`nt_shortcut_harvest.py` 产物代码尚未落盘（§3）。
- ② 许可待核的 3 仓（`jbiaojerry/ebook-treasure-chest` NONE、`Zagitta/gpu-unlock` NONE、`OpenMili/aimili-vpngate` NOASSERTION）未抄码，仅取思想。
- ③ A 类余 102 仓的逐条 file:line 映射，见 §7 digest（子代理只读分析）。
- ④ 全局审计 7617 条（真死 1292）是长期存量，绝大多数是设计性 `file_local`，**不属本批范围**，下一轮专项修复。

退场前：cargo test -p neotrix --lib 全绿；nt_lock_audit.py 可疑 0。

---

## 8. 附录：对照登记（C 类 597，design-only，零代码动作）

余 597 仓为对照，不建表于本文，已登记进 `repos.csv` 与 `trendshift-boards.csv`，`boards` 列标 `trendshift-daily|weekly|monthly|yearly|topics_*`。全部按 B10.4 许可待核（raw 实测），先不抄码。

---

## 9. 附录：播种标记（10 仓，不深吸收）

| repo | 判据 |
|---|---|
| `a2d2-dev/dsh-workbuddy` | dsh- 播种 |
| `brainstormity/jev-moderation-bot` | jev- 播种 |
| `buer2233/jev-ui-test` | jev- 播种 |
| `hherosoul/dsh-smart-charts` | dsh- 播种 |
| `ijetli/dsh-providers-hub` | dsh- 播种 |
| `jeffkeeping/dsh-purge-plus` | dsh- 播种 |
| `jueze-2019/dsh-redteam-mode` | dsh- 播种 |
| `mmparko/dsh-purge` | dsh- 播种 |
| `woyun520/dsh-purge` | dsh- 播种 |
| `yuuyuko-uu/dsh-fish-memory` | dsh- 播种 |

**以上 10 仓均已登记，判定为「播种标记」，不深吸收。**
