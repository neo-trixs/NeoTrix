# NeoTrix 文档标准地图

> 版本: 1.0.0 | 生效: 2026-09-20
> **所有文档操作必须遵循本标准，禁止私自构建文件**

---

## 一、文档分类与存放位置

### 1. 项目根目录 (`/`)

| 文件 | 用途 | 维护者 |
|------|------|--------|
| `README.md` | 项目入口，500 字以内概述 | Owner |
| `CHANGELOG.md` | 版本变更记录 (Keep a Changelog) | Owner |
| `CONTRIBUTING.md` | 贡献指南 | Owner |
| `LICENSE` | 许可证 | Owner |
| `TODO.yml` | **唯一任务数据源**（机器可读）。⛔ **不是生成物**：旧声称的生成器 `neotrix todo sync` 已随 kanban 删除（2026-10-17 实测，`entry/todo.rs` 返回 Err），三处死声称已修。校验与退场：`plugins/scripts/ops/nt_molt.py`（pre-commit 接线）。完成条目**即退场**，见 §四「时态模型」 | 所有会话 |
| `Makefile` | 构建命令 | Owner |
| `RUST-STANDARDS.md` | Rust 编码标准正典 | Owner |
| `AGENTS.md` | Agent 守则（指针守恒） | 所有会话 |
| `results.tsv` | **进化实验账本** —— 由 `nt_evolution_exp.rs` 写入、`plugins/scripts/check-evolution-ledger.sh` 消费。⛔ 不是临时文件，勿删 | 进化系统 |
| `plugins/scripts/decor-noise-baseline.txt` | **注释装饰符号存量清单**（棘轮）—— 由 `plugins/scripts/ops/nt_decor_noise.py --update-baseline` 生成，`nt-no-star-noise.sh` 消费。只登记**确实还有**装饰符号的文件 ⇒ 清理完自动消失 ⇒ 单调收缩；登记过的文件**超过登记数**即判红（不是永久豁免） | Owner |
| `ARCHITECTURE-MAP-ROADMAP-V2.md` | 模块台账 —— **2026-09-29 拆分后只留 §11 起的事实对账层**（可再生实测值）。§1–§7 的 308 行死数据已移入 `docs/architecture/_superseded/ARCHITECTURE-MAP-ROADMAP-V2-deathsnap-2026-09-19.md`。更新规则 **R-P199**，口径仅限 `neotrix-core` 的 L1–L6；`neotrix-neobot` 不占 L 层故不进 | Owner |
| `docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md` | **唯一图纸入口**（D-00~D-15） | Owner |
| `docs/architecture/misc/directory/DIR-AUDIT-2026-09-27.md` | 目录架构审计（16 包依赖图 + 8 类重复类型）。**§六需加限定**：`nt_jev` 是活路径，勿当死代码 | Owner |
| `docs/architecture/misc/directory/DIR-REMEDY-2026-09-28.md` | **目录架构解法** —— 第二棵树 `neotrix/` 层归属显式化 + 唯一裁决表 | Owner |
| `docs/architecture/absorption/ABSORPTION-EXTERNAL-2026-09-27.md` | 外部吸收（trendshift 1041 仓 + 22 指定源） | Owner |
| `docs/architecture/evolution/EVOLUTION-ROADMAP-CODE-NODES-2026-09-28.md` | **正典**：进化路线的 file:line 支脉定位（109 仓 + trendshift 385 仓 + 5 arXiv；含 §执行状态 实测复核） | Owner |
| `docs/architecture/_superseded/EVOLUTION-ROADMAP-CODE-NODES-2026-09-27.md` | ⛔ 已归档，被 09-28 版取代（0.1/0.2/0.3 原始论证仍有效） | — |
| `docs/architecture/misc/misc/OWNERSHIP.md` | **唯一裁决表** —— 每条以**构造点**取证（非 `mod` 声明）；含 4 处「同名不同型」判定 | Owner |
| `docs/architecture/misc/batch/BATCH-FIX-CHECKLIST-2026-09-28.md` | **批量修复任务清单** A/B/C/D/E 五组 + 三道闸 + 回滚规程 | Owner |
| `docs/architecture/lessons/LESSONS-2026-09-28-measurement-and-dedup.md` | 经验沉淀：测量台纪律 / 机器读 ledger / worktree index / 同名非重复 | Owner |
| `docs/architecture/absorption-sources/` | **吸收源清单** —— 483 仓 CSV + 436 条榜单排名 + 许可台账 + 5 论文；复核任何结论从这里开始 | Owner |
| `docs/architecture/absorption/ABSORPTION-DSH-SIDEBAR-IM.md` | NeoBot 吸收正典记录（+12 模块 / IPC 97）；**neobot 改动的台账落点** | Owner |
| `docs/architecture/lessons/LESSONS-2026-09-27-scanner-trust.md` | 经验沉淀：扫描器告警 / 门记录腐化 / 并发写入 | Owner |
| `docs/architecture/lessons/LESSONS-20260929-checked-is-not-verified.md` | 经验沉淀：「我推演过」≠「我验证过」/ 能力断言看签名必翻车 / 提方案前先查自有 / 删入口≠删覆盖 / fixture 自造 / 授权≠免记账 | Owner |
| `docs/sessions/HANDOFF-TEMPLATE.md` | 交接模板（**已入库**，`AGENTS.md` 引用） | 所有会话 |
| ~~`FUSION-ARCHITECTURE.md`~~ | ✅ **已于 2026-09-29 删除**（未跟踪文件，其"下一步"含已被证伪的"解决预存编译错误"） | — |
| `DOCUMENTATION-MAP.md` | 本文档 | Owner |
| `llms.txt` | LLM 可读根入口（llms.txt 约定，llmstxt.org）：供外部 agent 工具按约定名读取的极简导航（导览/规范/任务的指针，正文在上列正典）。2026-10-19 T7 立——两吸收源同指缺项（xerj §3 #11 / nsh §2.6）；旧否决（JEV7 §2）对象为方法论包、非根实体，已书面调和 | Owner |

**禁止**: 根目录放置临时文件、会话笔记、分析报告

> ✅ **2026-09-29**：`apps/`（43 文件）与 `src-tauri/`（15 文件）两个残留
> 目录已移出到 `Neo/neotrix-archive/desktop-residual-20260929/`（`mv` 非 `rm`，
> 58/58 SHA-256 校验一致）。⛔ 其中 `src-tauri/` 那 15 个文件 **git 历史从无**，
> 含 2,496 行已被 `d5413335` 删除的冒烟测试 —— 恢复说明见该目录 `README.md`。
>
> ⛔ **本节不是散文了** —— `plugins/scripts/check-layout.sh` 把「根目录白名单 +
> `neotrix-core/docs/` 只许 `YYYY-MM-DD_` 前缀 + 与本文件的清单交叉校验」
> 变成可执行门，已接 pre-commit（拦新增，既有债记账）。
> **要在根目录放新东西前先跑它**：`bash plugins/scripts/check-layout.sh`。
> 有理由就扩脚本里的 `ALLOW_FILES` 并写明消费者 —— 别用完就留。

### 2. `docs/` — 文档主目录

```text
docs/
（dev-rules.md 已删 → 正典 docs/standards/NEOTRIX-STD-1.0.md）
├── api/                      # API 文档 (mdbook)
│   ├── SUMMARY.md
│   ├── README.md
│   └── {module}.md
├── architecture/             # 架构文档（按主题子目录）
│   ├── absorption/           # 外部吸收记录 (ABSORPTION-*.md)
│   ├── adrs/                 # 架构决策记录 (ADR-*.md)
│   ├── audit/                # 审计报告 (AUDIT-*/GARBAGE-AUDIT/DEADCODE-* 等)
│   ├── batch/                # 批量修复清单 (BATCH-*)
│   ├── core/                 # 架构核心文档 (ARCHITECTURE.md/CODEBASE-WIKI/CORE-* 等)
│   ├── decision/             # 决策记录 (DECISION-*/R4c-* 等)
│   ├── design/               # 设计文档 (DESIGN-*)
│   ├── directory/            # 目录结构审计 (DIR-*/ORPHAN-*)
│   ├── emergence/            # EMERGENCE-*
│   ├── evolution/            # EVOLUTION-*
│   ├── execution/            # 执行计划 (EXEC-*)
│   ├── five-entity/          # 五元体系 (FIVE-*)
│   ├── followup/             # FOLLOWUP-*
│   ├── game/                 # GAME-*
│   ├── governance/           # 治理 (GOV-*/CONSCIOUSNESS-* 等)
│   ├── iteration/            # ITERATION-*
│   ├── layer/                # 层级依赖 (LAYER-*)
│   ├── lessons/              # 教训总结 (LESSONS-*)
│   ├── misc/                 # 无法进一步分类的杂项（单文件主题）
│   ├── neobot/               # NEOBOT-*
│   ├── neocode/              # NEOCODE-*
│   ├── neocli/               # NEOCLI-*
│   ├── plan/                 # 计划/待办 (PLAN-*/TODO-*)
│   ├── plugin/               # PLUGIN-*
│   ├── retired/              # 已废止文档 (DEPRECATED-*)
│   ├── roadmap/              # 路线图 (ROADMAP-*/BLUEPRINT-*)
│   └── sim/                  # SIM-*
├── plans/                    # 设计方案 (日期前缀)
│   ├── YYYY-MM-DD-{topic}.md
│   └── 2026-09-22-wsd-wiki-index.md  # 外部挂载：WSD 企业 Wiki 索引（实体 /Users/neo/Downloads/wsd/wiki/docs/，19 篇，不复制内容进仓）
└── 2-PLANS/                  # 路线图
    ├── ROADMAP-*.md          # 规约；⛔ 现实偏差：现存命名带日期后缀（ROADMAP-{scope}-YYYY-MM-DD.md）
    └── README.md             # ⛔ 2026-09-29 起为空目录占位：原 2 份 09-20 路线图已归档至
                              #    docs/architecture/_superseded/2-PLANS/（git mv，零删除）。
                              #    排期正典是 docs/architecture/misc/roadmap/FINAL-ROADMAP-2026-09-29.md
```text

**规则**:
- `plans/` 文件必须用日期前缀: `2026-09-20-{topic}.md`
- `architecture/` 只放稳定架构文档，不放临时分析
- `api/` 文档从代码自动生成，不手写

### 3. `neotrix-core/` — 核心 crate

```text
neotrix-core/
├── README.md                 # crate 概述
├── Cargo.toml
├── tests/                    # 集成测试
│   ├── nt_memory_integration.rs
│   ├── nt_shield_integration.rs
│   └── ...
└── benches/                  # 基准测试
    ├── memory_bench.rs
    └── ...
```text

**禁止**: `neotrix-core/docs/` 存放研究笔记、分析报告

> ✅ 2026-09-29 已清理：该目录原有 3 份架构文档（744 行）经逐份取证后
> **全部移入 `docs/architecture/_superseded/`**（裁决依据见该目录 `README.md`）。
> 现存仅 `plans/2026-09-14_*.md` 两份设计稿，符合日期前缀规约。
> 本条由 `plugins/scripts/check-layout.sh` 执行（只许 `YYYY-MM-DD_` 前缀）。

### 4. `skills/` — Agent 技能系统

```text
skills/
├── SKILL.md                  # 技能系统总览
├── SKILL-SPEC.md             # 技能规范
├── index.json                # 技能注册表
├── {domain}/                 # 按领域组织
│   ├── SKILL.md              # 领域技能定义
│   └── {sub-skill}/
│       └── SKILL.md
```text

**规则**:
- 每个技能目录必须有 `SKILL.md`
- 技能文件不超过 200 行
- 不在 skills/ 放非技能文件

### 5. `.neotrix/` — 内部运行时数据

```text
.neotrix/
├── knowledge.db              # 知识库 (SQLite)
├── pending-absorb.json       # 待吸收队列
├── capability_*.json         # 能力注册表
├── experience/               # 会话经验 (自动)
│   └── session-*.md
└── agents/                   # Agent 运行时
```text

**禁止**: 手动编辑 `.neotrix/` 下的 JSON/DB 文件

### 6. `.opencode/agent/` — Agent 提示词

```text
.opencode/agent/
├── build.md
├── debug.md
├── nt-core.md
└── review.md
```text

**规则**: 每个 agent 一个 md 文件，不超过 100 行

---

## 二、文件命名规范

| 类型 | 格式 | 示例 |
|------|------|------|
| 设计方案 | `YYYY-MM-DD-{topic}.md` | `2026-09-20-memory-distillation.md` |
| 路线图 | `ROADMAP-{scope}.md` | `ROADMAP-ARCHITECTURE-FUSION.md` |
| 分析报告 | `{topic}-analysis.md` | `gap-analysis.md` |
| 任务清单 | `TODO.yml`（**唯一权威**，蜕皮制：只存未完成项，完成即退场；校验 `plugins/scripts/ops/nt_molt.py`） | 根目录唯一 |
| 交接文档 | `docs/sessions/handoff-*.md`（**已入库**，`.gitignore` 白名单） | 每轮一份 |
| API 文档 | `{module}.md` | `memory.md`, `security.md` |
| 技能定义 | `SKILL.md` | 每个技能目录 |
| 变更日志 | `CHANGELOG.md` | 根目录 + 子 crate |

---

## 三、禁止行为

| # | 禁止 | 原因 |
|---|------|------|
| 1 | 根目录创建临时 md 文件 | 污染项目结构 |
| 2 | `neotrix-core/docs/` 放研究笔记 | 应放 `docs/plans/` 或删除 |
| 3 | 每个会话创建独立 TODO 文件 | 必须使用根目录 `TODO.yml` |
| 4 | `skills/` 放非技能文件 | 破坏技能系统结构 |
| 5 | `.neotrix/` 手动创建文件 | 运行时自动管理 |
| 6 | 创建无日期前缀的方案文件 | 无法追踪时间线 |
| 7 | 创建超过 500 行的单个 md | 应拆分为多个文件 |
| 8 | 将来时载体保留已完成条目（`done` 状态、`[x]` 积压） | 追加式积压 = 混乱与冗余；完成即退场，证据在 commit 与交接件（见 §四） |
| 9 | 代码注释里用装饰性符号（⭐ ⛔ ✅ ⚠ 等）作强调 | 不携带语义，只增 diff 噪音；判据与门见 `RUST-STANDARDS.md §17.12`（R-DECOR-1） |

---

## 四、文档生命周期 —— 时态模型与「蜕皮」（2026-10-17 立）

> 每份被追踪的文件都处于一个**时态**；「时态最优」= 每种时态只承载它的专属职责。
> 长期只追加不清理，会让一份文件同时混装三个时态 ⇒ 混乱与冗余。
> 缘起（2026-10-17 实测）：`TODO.yml` 停留在一个月前的快照、混着测试夹具与死声称
> （声称的生成器 `neotrix todo sync` 早已删除），而没有任何门发现。

| 时态 | 职责 | 载体（例） | 最优形态 | 强制机制 |
|------|------|-----------|----------|----------|
| **过去** | 证据 / 史实 | git 历史 · `docs/sessions/` · `_superseded/` · `CHANGELOG.md` · `LESSONS-*` | 冻结、完整、不参与主动扫描 | 交接卫生门；`_superseded/` 已从扫描面排除 |
| **现在** | 事实 / 规则 / 指针 | `AGENTS.md` · `README.md` · 本文档 · `docs/standards/` | 零陈腐、指针可验证、无重复行 | check-doc-drift / check-doc-claims / AGENTS 守卫 |
| **将来** | 待办 / 计划 | `TODO.yml` · `roadmap/` · `followup/` | **只含未完成项**；完成即退场 | **蜕皮门 `nt_molt.py`**（活 pre-commit 接线；见下） |

**蜕皮（molt）规则**：

1. 完成 / 取消 / 被取代的条目**不得**留在将来时载体里。证据在完成它的
   commit 与交接件里 —— git 历史即归档，文件里不留"尸体"。
2. **实时执行点**：提交 `TODO.yml` 时由 `nt_molt.py --check` 校验（活 pre-commit
   = `plugins/scripts/pre-commit-naming-check.sh` 已接蜕皮段）。违规时**不自动改写**：
   拒绝提交并给出 `--apply` 修法（hook 不替人做提交决策）。
3. 文件**不得谎称自己不存在的机制**（"由 X 生成"「被 Y 消费」）—— 机制死掉
   当天就修声称，或降级为死的证据。本条的 2026-10-17 实例：`neotrix todo sync`
   已删，三处仍以它为据，全部修正。
4. **第二批扩展点**：`roadmap/` `followup/` 类的"将来的动作文件"策略同属于本模型，
   但须**逐文件立判据**后再进 `nt_molt.py` 策略表 —— 判据一宽就成误报机器。
   报告/地图类文件（状态是内容本身，如 `FEATURE-MAP-TASKS`）除外，
   它们的陈腐由 check-doc-drift 管路径、check-doc-claims 管断言。

---

## 五、执行检查清单

新会话开始时检查:

- [ ] 读取 `TODO.yml` 了解当前任务
- [ ] 读取 `docs/standards/NEOTRIX-STD-1.0.md` 了解开发规则（正典；旧 `dev-rules.md` 已于 2026-09-29 删除）
- [ ] 读取 `DOCUMENTATION-MAP.md` 了解文档标准
- [ ] 不在禁止位置创建文件
- [ ] 文件命名符合第二节规范
- [ ] 完成任务后让其从 `TODO.yml` **退场**（蜕皮：删除条目或 `nt_molt.py --apply`；⛔ 不写 done 状态、不留在文件里）

---

## Diátaxis 象限划分 (SIM-25, NTS-D07 配套)

> 指南针：动作×认知 / 习得×应用。只分类现有文件，不建空目录（Diátaxis 工作流警告）。

| 象限 | 回答 | 本仓归属举例 |
|------|------|-------------|
| Tutorial（习得＋动作） | 能带我走一遍吗？ | 按图施工手册开头的四步法（BLUEPRINT） |
| How-to（应用＋动作） | 怎么做 X？ | plugins/scripts/ 用法、Makefile targets、门禁接线表 |
| Reference（应用＋认知） | X 是什么？ | NT-STD 条款、模块 API 文档、ADR 索引、遥测字段表 |
| Explanation（习得＋认知） | 为什么这样？ | ABSORPTION 系列、SIM 记录、FUSION/DESIGN 分析文档 |

新文档落笔前先判象限，一篇只属一象限；跨象限内容拆分，不混合。
