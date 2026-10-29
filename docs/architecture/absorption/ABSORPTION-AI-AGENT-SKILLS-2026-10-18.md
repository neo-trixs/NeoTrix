# 吸收记录：`DevelopersGlobal/ai-agent-skills` — 30 技能库（user-submitted）

- **记录日期**：2026-10-18 · **入参**：用户直投 URL（B10.1 URL-only 模式）
- **落点**：`plugins/skills/shield/injection-guard/SKILL.md`（新增）+ `plugins/skills/SKILL-SPEC.md`（强化段）+ 登记 + KB
- **同批**：`ABSORPTION-OPEN-SCREEN-SHARING-2026-10-18.md`（同轮另一 user-submitted 源）

## 0. 一句话结论

MIT 技能库：index.json 全表 **31 条**（站点口径 30）+ 3 agent 卡 + 4 参考清单 + `SKILL_TEMPLATE`（xml agent 式）+ GH-Pages 浏览器。对 NeoTrix 65 SKILL.md 面判 **对照 29 · 强化 1 · 新增 1**：原库绝大多数与本仓既有能力同构；真增量为 ① **`shield/injection-guard`**（把 NTS-E07 落成操作面）② **技能写作骨架**回填至 `SKILL-SPEC.md`。

## 1. 上游取证

| 项 | 值 |
|---|---|
| 仓库 | <https://github.com/DevelopersGlobal/ai-agent-skills> · 站点 <https://developersglobal.github.io/ai-agent-skills/> |
| 自述 | "Production-grade AI agent skills for real-world applications"；灵感源自 addyosmani/agent-skills + forrestchang/karpathy-skills |
| 语言/体量 | Python（仅 `generate-index.py`）；主体 = Markdown；147★ · created 2026-05-01 · 当日后再未推送 |
| 许可 | **MIT**（raw LICENSE 实读） |

### 1.1 实际读了什么（= absorption-audited 的 read_evidence）

`README.md`（含对比表 + THINK→…→SHIP 分类）· `LICENSE` · `SKILL_TEMPLATE.md` · `skills/index.json` 全表 · **6 篇 SKILL.md 全文**：`ai-output-validation` / `hallucination-prevention` / `prompt-injection-defense` / `context-loading` / `goal-driven-execution` / `rag-and-memory`。

## 2. 覆盖表（31 条；深度标注）

| # | 上游技能 | NeoTrix 对物 | 判 |
|---|---|---|---|
| 1 | ai-output-validation（全文） | 半对物：`nt_judge`/EVO-02 admission 为代码面，技能面无 | 对照（schema 先行 / max-2 重试 / >5% 告警 记 §3） |
| 2 | api-design | `check-api-surface.sh` | 对照 |
| 3 | ci-cd-pipelines | `.github/workflows` + 35 门 | 对照 |
| 4 | code-explanation | codebase-exploration / repo-analyzer | 对照 |
| 5 | code-review | rev-officer + requesting/receiving-code-review | 对照 |
| 6 | context-loading（全文） | 指针守恒 + experience-tree hub + context-mode（已吸收） | 对照（预算数字见 §3） |
| 7 | debugging-methodology | systematic-debugging | 对照 |
| 8 | documentation | DOCUMENTATION-MAP + ADR 体系 + claude-md | 对照 |
| 9 | error-handling | RUST-STANDARDS（禁 unwrap/expect/panic，`?` 传播） | 对照（本仓更硬） |
| 10 | frontend-engineering | frontend-dev / impeccable / des-* | 对照 |
| 11 | git-workflow | `commit --only` 纪律 + L9 + finishing-a-development-branch | 对照（本仓更硬） |
| 12 | goal-driven-execution（全文） | `check-goal.sh` + autoresearch + 判别式收口 | 对照（「完成判据可观测」与取证粒度同构） |
| 13 | hallucination-prevention（全文） | cite-ledger + B10.4 + R-GRAN-3 | 对照（「生成≠验证」= 我方 rev 独立复审） |
| 14 | idea-to-spec | writing-plans / brainstorming | 对照 |
| 15 | incremental-coding | implementer + ponytail Ladder | 对照 |
| 16 | integration-testing | `plugins/skills/e2e/` + 集成测试面 | 对照 |
| 17 | meeting-notes-to-tasks | 无对物 | **不取**（与本仓工作流不符） |
| 18 | multi-agent-orchestration | dispatching-parallel-agents / subagent-driven / meta-coordinator | 对照 |
| 19 | observability | 门记录纪律 + check-* 体系 + handoff 审计 | 对照 |
| 20 | performance-optimization | autoresearch / evolve-search | 对照 |
| 21 | production-deployment | preflight-audit + finishing-a-development-branch | 对照 |
| 22 | prompt-injection-defense（全文） | **NTS-E07 已立规、操作面缺** | **新增** → `shield/injection-guard` |
| 23 | rag-and-memory（全文） | KB kv_store + experience-tree + mempalace | 对照 |
| 24 | refactoring | code-refactor | 对照 |
| 25 | research-and-summarize | alpha-research / deep-research / last30days | 对照 |
| 26 | security-hardening | preflight-audit（OWASP 2026）+ shield/ | 对照 |
| 27 | simplicity-first | ponytail Ladder（batch-18 已吸收） | 对照（同构确认） |
| 28 | surgical-changes | 「最小改动」律 + R-GRAN | 对照（同构确认） |
| 29 | task-decomposition | writing-plans（2–5 分钟粒度）+ TODO.yml 蜕皮制 | 对照 |
| 30 | test-driven-development | test-driven-development 技能 | 对照 |
| 31 | think-before-coding | brainstorming / using-superpowers | 对照 |

> 深度：6 条「全文」= 逐字读；其余 = index 描述级对照（对物名经仓内清单点验，未逐字读对物全文）。

## 3. 深挖五条（全文组所得，供回填）

1. **schema 先行**：先定输出 schema（且 versioned）再写 prompt；解析失败重试 ≤2 次后返「结构化错误」而非崩溃；校验失败率 >5% 告警。
2. **风险分级**：输出按 Critical/High/Medium/Low 分级，仅前两档上全量核验——与本仓「取证粒度按断言类别分级」同构。
3. **生成/验证分离**：明确「同一模型调用不得兼作生成与验证」——即本仓 rev/officer 独立复审 + `R-GRAN-3 自研判据首版不得采信` 的外部版本。
4. **context 预算表**（sys≤2000 / task≤500 / code≤4000 / 历史≤1000 tokens、总 ≤70% 容量）：与本仓「指针守恒」策略相斥处**不套用**（本仓语境 = 仓驱动、按需读文件），仅作对照数字存档。
5. **注入防御操作清单**（5 步）：注入点映射 → 指令/数据结构性分离 → 工具允许集 → 高爆破二次确认 → ≥5 条红队载荷。→ 落 §4。

## 4. 落地物：`shield/injection-guard/SKILL.md`

- **母规**：`NEOTRIX-STD-1.0.md` **NTS-E07**（三规则：检索内容永不作指令 / 工具调用独立于模型声称 / 分隔+sentinel 中和；[Verify: injection tests]）——此前**有规无操作面**；本 skill 即其清单化。
- **NeoTrix 化增补**（非直译）：注入点图谱五类各行配**本地实证**（吸收管线 R-SCAN 禁词数据化 / 命令面 R36 反引号 / 扫描告警 / 跨窗文档 L8 / 工具回流）；「常见借口与反驳」「Red Flags」「Verification」三段为首次示范（骨架来源见 SKILL-SPEC §推荐可选段）。
- **代码侧对物**：`nt_shield/defense/ring_outer/guardrail_sentinel.rs`（穿越检测，Input/Inference/Output/Postprocess 四层）——skill 为流程面、其为执行面。

## 5. 登记与 KB（实跑收据）

| 项 | 结果 |
|---|---|
| repos.csv | 纯追加 1 行 `user-submitted`（147★/Python/`absorb-2026-10-18#MIT`） |
| LICENSES.md | 同节 +1 行（MIT，可抄码） |
| absorption-audited.json | +1 条（`read_level=source`；`landed` 指向本 skill + SKILL-SPEC） |
| KB | `inserted #0` id `batch_1792328992_35d9981f26a5cf23`；复跑 `duplicate #0` ✓；收据 `smelt_node_1792328992_1` |
| skill_index（`plugins/skills/index.json`） | ⚠️ **延迟登记**：该文件现含他窗 `real-window-probe` 未提交 WIP（`git diff` 实证）⇒ 按「同文件双窗不叠加」规约未动。**补登记锚点**（WIP 提交后执行）：`categories.shield.skills` 尾部加 `injection-guard` 块 + `skill_index` 尾部加 `shield/injection-guard` 行（均照 `bola-check` 形态复制） |

## 证据/引文

1. https://github.com/Cranot/super-hermes (熔炼自原列表)：核心机制已熔炼到 nt_ecc_integration.rs
2. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs (line 20-60)
3. 落点：desktop-ui/src/star-atlas-viewer.tsx (line 1-80)
4. 落点：TODO.yml 已更新为 completed
5. https://github.com/stanford-oval/storm (本次新吸收)：研究代理系统已熔炼到 nt_cron_gate.rs
6. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_cron_gate.rs (line 1-80)
7. 落点：docs/architecture/absorption/ABSORPTION-STANFORD-OVAL-STORM-2026-10-27.md (证据文档)
