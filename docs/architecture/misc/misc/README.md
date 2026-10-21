# docs/architecture 阅读索引（SIM-27）

> 先读本页，再动手。一页只说三件事：读什么、不读什么、什么已过时。

## 必读（按顺序）

1. `NEOTRIX-MASTER-BLUEPRINT.md` — 唯一图纸入口（D-00~D-16，按图施工；**D-16 是唯一横切型判定词**）
2. `NEOTRIX-STD-1.0.md` 在 `../standards/` — 唯一规则正典（64→70 条款，MUST/SHOULD）
3. `SIM-PROTOCOL.md` — SIM 登记表（§5）＋最新 SIM（永远读最后两节）
4. `NEOTRIX-IMPLEMENTATION-ROADMAP.md` — WHEN/WHO/DONE（§5 阶段＋§7 节点卡）

## 按需查阅

- `SDB-REGISTRY.md` — SDB 登记（先看版本行诚实口径，再看表）
- `IMPACT-ANALYSIS.md` — 改动影响面（动手前查 blast radius）
- `ABSORPTION-ROUND*.md` — 外部模式出处（论证用，不是指令）
- `ABSORPTION-AI-NATIVE-SDLC-2026-10-06.md` — 工件链 `intent/plan` + `REVIEW.md` + agent 配置门的出处。**改 `docs/plans/`、`REVIEW.md`、`.opencode/agent/review.md` 或新增门之前先读**；含「本仓已更强因而**不**照抄的 5 项」与一条 pre-existing 红门
- `SESSION-ABSORPTION-2026-09-21.md`
- `NEOBOT-RUNTIME-ARCH-2026-10-10.md` — lorca 吸收的 agent 运行时规格（任务状态机/停止语义/handoff/缺失 subject 排序）。**后端重构采纳用**，不是实现。
- `NEOBOT-FEATURE-PLAN-2026-10-10.md` — 上述规格的实施计划（P0 文档 → P1 前端 → P2 后端 → P3 联调门）。**动手前先看 phase 顺序**，⛔ P2 的 Rust 活不等重构合并。 — 12 条血泪教训（新人必读半页）
- `SDB-REGISTRY.md` 的 §Verifier、`REFACTORING-GUIDE.md` — 设计细节库
- `NTH-ARCHITECTURE-2026-10-11.md` — neobot 宿主面架构正典（五公理 + 四阶段 + §3.5 实施勘误）。**改派遣/契约/装配/权威传播前先读**
- `NTH-DSH-RECONCILIATION-2026-10-12.md` — DSH 11 规格 ↔ NTH 对位台账（已实现/刻意不同/显式不做/失效/未验证五态）+ 接缝正典 + NTH↔Lorca 关系定性。**判断「DSH 有我没有」时查这里，别重新翻 11 份规格**
- `ABSORPTION-BACKEND-GAP-2026-10-12.md` — 后端五缺口落地记录（handoff/routines/review/budgets/attention）+ DS Bot 取源复评 + 许可裁决表。⛔ 含 **douchat=AGPL 禁取码 / openbot=PolyForm 非商用** 两条硬约束
- `LESSONS-2026-10-12-tooling-self-inflicted.md` — **第 13 档**：我自己造的取证错误与并发事故：截断枚举又踩（L1，且**已把错结论报给用户**）· 三个「看起来在跑其实没跑」的探针错误（`-rn` 的 `-r` 是 replace / zsh 不分词 / macOS 无 `timeout` 令 `rc=0` 被当成通过）· 门可「结构性不能失败」（L3）· 登记 ≠ 已审（L4）· 判据自指（L5）· 文本推断代替实跑（L6）· **`--only` 管不了改写历史**（L7）· 迁移 ≠ 改路径（L8）。**写门 / 做批量迁移 / 共享工作树提交前必读**
- `LESSONS-2026-10-12-mutation-pins-shared-worktree-license.md` — **本窗口的教训档**：变异钉子为什么会骗人（L1）· 混合文件不能靠 hunk 暂存（L2）· 「记录声称已做而未做」（L3）· 入口点门看不见接收者调用（L4）· 许可别信 API（L5）。**写变异钉子 / 共享工作树提交前必读**

- `ADR-HUB-UNIFIED-HOTPLUG-2026-10-13.md` — 统一热插拔五决策（spine 唯一真源/Hub 无状态/adapter 在 neobot/晶体宿主/neobot GUI）+ fail-closed 规则 + 冒烟证据。**改插件发现/派发/热重载前先读**
- `REFLEX-MECHANIZATION-2026-10-21.md` — **八条反射的机制化**：每条反射的**机器可判据**（能机器判的自动化，判不了的明写 advisory，不做假绿门）+ 门 `plugins/scripts/ops/nt_reflex_gate.py` + 首轮实测（PASS 1 / FAIL 7，缺口逐条可指认）。**写判据/做门/自查前先读**
- `INGEST-SCHEDULER-2026-10-21.md` — **持续摄入的统一调度面**：四段（心跳/RSS/摘要/精华）串成一条链、幂等靠**内容指纹**、失败退避有上限且可观测、launchd/crontab 样例。**动摄入链前先读**

## 已过时／别读（或只读备案）

- `NEOTRIX-FULL-ARCHITECTURE.md` — 非本会话产物，未纳入索引，内容可能过期
- `ARCHITECTURE.md` — L4-L5 合并写法，早于 L0-L6；围栏疑似失衡（SIM-22 finding，待主人重写）
- `TODO.md` — 2026-09-20 基线已 STALE（横幅在案），P0 开工先重跑 check
- ~~`docs/dev-rules.md`、根 `dev-rules.md`~~ — ✅ 均已于 2026-09-29 删除；legacy 内容在 `../standards/archive/`，规则以正典为准

## 铁律

图上没有的不做；没有验证命令的任务不开工；一次只填一张图的一格。
