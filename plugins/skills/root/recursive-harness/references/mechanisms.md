# 机制解剖 — harness2 到底做了什么

> 上游：`google-research/harness2`（Apache-2.0，commit `1cfe254e8d25b15f37048c3730134686abe60335`）。
> 本文件只记**机制**与「我们移植了什么 / 没移植什么」。不复制上游代码。

## 1. 问题设定

模型的**权重不变**。同一条任务，换一版系统提示 / 技能 / 记忆结构 / 工具说明，
结果会差很多。harness2 把「换一版」变成**有预算的实验**：

- 不动模型，只动 8 个可编辑组件；
- 用**真实执行**探测每个候选，而不是让模型自评；
- 用**行为对比**组合终稿，而不是投票；
- 把「为什么选它」写进**按域经验库**，给下一个任务读。

## 2. 八个可编辑组件

| # | 组件 | 作用 | NeoTrix 对应 |
|---|---|---|---|
| c1 | system prompt | 常驻指令 | `AGENTS.md` |
| c2 | guardrails | 输入/输出闸门 | ⛔ 冻结（`nt-jailbreak-detect` 等） |
| c3 | memory | 跨会话经验 | `library/<domain>/`（本框架） |
| c4 | skills | 按需加载的流程 | `plugins/skills/**/SKILL.md` |
| c5 | tool guidance | 工具使用说明 | `plugins/skills/**/references/**` |
| c6 | scripts | 确定性执行体 | ⛔ 冻结（`nt_harness.py` 自身） |
| c7 | subagents | 委派单元 | `plugins/skills/**`（NeoTrix 暂无独立 subagent 目录） |
| c8 | plugins | 中间件 | `plugins/skills/index.json` |

> ⚠️ **c2/c6 在 NeoTrix 里必须冻结**。上游把它当可编辑组件是因为它的评测器在
> benchmark adapter 里、不在这棵树内；NeoTrix 的评测器就在仓里，放进可编辑面
> 等于让运动员兼裁判。

## 3. 两个递归

### 3.1 任务级：Propose → Probe → Compose

1. **Propose**：读当前 harness + 同域经验库 + 任务描述，提出编辑。
2. **Probe**：在**同一任务**上真实执行候选，拿到 rollout 与交付物。
3. **Compose**：对比「基线 vs 候选」的行为差异，组合出终稿，再执行一次。

上游有两个调度模式：

| 模式 | 并行（`agg`） | 串行（`seq`） |
|---|---|---|
| 候选维度 | 每轮同时改 INV（不变量）与 DOM（领域）两个维度 | 逐轮交替 |
| 组合阶段 | 并发 `agg1..aggk` 聚合 | 串行 `c1..ck` 精炼 |
| 账本 | 都是 `R=4k` / `P=3k` | 同左 |

NeoTrix 只记录 `--mode agg|seq`，**不实现调度**——调度是调用方的事，账本只校验预算形状。

### 3.2 harness 级：经验库

```
library/<domain>/
├── INDEX.md                         # 只列本域条目 + cue
└── harnesses/<task>/
    ├── harness/                     # 完整组件树（不是摘要）
    └── EXPERIENCE.md                # why chosen + cue/lesson/evidence
```

三个设计点：

1. **目录即域**：`domain_dir()` 只把分隔符换成 `__`，不做模糊匹配 ⇒ 跨域经验不会被误读。
2. **带完整树**：只存一句「这次用了 X」没有用；下一个任务要能拿到可复用的完整组件。
3. **三字段强制**：缺 `cue` / `lesson` / `evidence` 任一 ⇒ 拒绝生成条目。

## 4. 预算恒等式

```
R = 4k = k  共享基线
       + 2k 候选（每轮 INV + DOM）
       + k  终稿（组合后再测一次）
P = 3k = k  INV + k  DOM + k  组合阶段
```

**为什么必须精确相等**：如果只记「跑了 7 次」而不记形状，就无法区分
「7 次基线」和「1 基线 + 2 候选 + 4 次重试」。形状错了，对比就不成立。

**重试**：上游 `STAGE_ATTEMPTS = 2`（一次重试）。重试是**额外 invocation**，
不进预算恒等式；`attempts` 字段单独记。

**先查重复再查计数**：重复 label 会让一次真实执行被静默覆盖，而计数仍满。
只查计数 ⇒ 门看起来是绿的。这是上游 `Ledger` 的核心防御，我们在 `check_ledger`
里保持同样的顺序。

## 5. 反泄漏（三道）

| 道 | 上游 | 本实现 |
|---|---|---|
| 路径 | `assert_no_leak_paths`：答案键路径不得进上下文 | ⛔ 未移植（NeoTrix 无 benchmark adapter 概念） |
| 内容 | `assert_no_grader_verdicts`：上下文树里不得出现评分器输出 | ✅ `forbidden_markers` 扫 harness 树 + **生成的 EXPERIENCE.md** |
| 候选匿名 | 选择前把候选 id 映射成匿名标签，防 LLM selector 偏心 | ⛔ 未移植（我们不用 LLM selector） |

> 关键细节：上游的 `assert_no_grader_verdicts` **也覆盖 `EXPERIENCE.md`**——
> 因为经验库会被下一个任务读进上下文。我们最初只扫 harness 树，2026-10-20 补上
> 经验正文的检查，并配死夹具 `adopt_grader_verdict_in_experience`。

## 6. 树校验

上游 `tree.py` 在采纳前检查：

| 检查 | 防的缺陷 | 本实现 |
|---|---|---|
| always-on 字符帽 | 常驻上下文无限膨胀 | ✅ `always_on_max` |
| skill 必须有 `description` | 加载器会**静默丢弃**没有描述的 skill | ✅ `_check_skills` |
| skill `name` 必须等于目录名 | 调用名与目录名漂移 | ✅（含引号归一） |
| skill 必须被 always-on 点名 | 未触发的 skill 是死重 | ✅ |
| `autotrigger`：自动补触发行 | 手工漏接 | ⛔ 未移植（会改 `AGENTS.md`，共享工作树里不安全） |
| subagent frontmatter / hooks schema | 特定 surface 的契约 | ⛔ 不适用 |

## 7. 我们刻意没做的

| 没做 | 原因 | 回访条件 |
|---|---|---|
| 调用模型 | 本脚本是**骨架**；模型侧由调用方（agent/CLI）做 | 需要端到端自动化时 |
| LLM selector | 会引入「模型偏好」这一不可复现变量 | 有了多候选同分且人工无法裁决时 |
| 并发执行 | 账本与评测在共享工作树里跑，并发会互相污染 target 锁 | 有隔离 target + 独立语料副本时 |
| 候选匿名化 | 无 LLM selector 时无偏心来源 | 接 selector 时**必须**同时移植 |
| `autotrigger` | 自动改 `AGENTS.md` 会与他窗 WIP 冲突 | 单人工作树 + 有 diff 审阅时 |

## 8. 与 NeoTrix 现有门的接缝

| 现有门 | 与新框架的关系 |
|---|---|
| `cargo test -p nt-jailbreak-detect --test heldout_eval` | 域 `security-audit` 的真实评测器；语料即冻结输入 |
| `check-capability-scripts.sh` | 保证 `nt_harness.py` 是 stdlib-only 且带 `--selftest` |
| `check-layer-deps.sh` / `check-naming.sh` | 与 harness 无关（本框架是纯脚本 + 文档） |
| `nt_lock_audit.py` | 本框架不改 Rust ⇒ 不触发 |

⛔ **不要把 held-out 分数写进候选 harness 的文本**。分数属于 `candidates.json`
与 `selection.json`；写进 `AGENTS.md`/`SKILL.md` 会被 `scan` 的禁用标记拦下。
