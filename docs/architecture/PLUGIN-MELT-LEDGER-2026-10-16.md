# PLUGIN-MELT-LEDGER-2026-10-16 — 全插件外部对标熔炼台账（首版基线）

> 目标：260 插件文件（23 skills＋58 check＋182 ops）逐项外部对标，一轮一版本。
> 结论先行：**本轮实熔 3 件＋验证当前 3 件＋intake 3 件＋排队 N 件**；
> 其余长尾不定 absolute 动作（硬凑即注水），给 triage 规则不给假版本。
> 方法：NTS-B10 URL-only（raw 主路径，API 仅寻路），化为已有，零新建平行模块。

## §0 本轮实熔（已验证入库）

| # | 自家插件 | 外部对应 | 熔点 | 验证 |
|---|---|---|---|---|
| 1 | `check-shfmt.sh`＋基线 | `mvdan/sh` 3.14.x CHANGELOG（raw） | 工具版本钉：基线头注＋错配 WARN（gitleaks-version 同构；3.14 heredoc 重排是活的风险） | 自证 6/6；变异干净红 RC=1；基线 85→84＋头注；主流程 PASS |
| 2 | `check-skill-gate.sh` | `anthropics/knowledge-work-plugins` task-management SKILL.md（raw 全文）＋平台文档 | `--when`：文件侧 description 缺 when 从句 note 检查（上游 what＋when 范式） | 自证 16/16；默认＋SARIF 双字节稳定；方向变异红 2/绿 1；实树 47 缺口可测 |
| 3 | `nt_worktree_gate.sh`（上轮） | `tobi/disktree` removal.rs＋T3MP3ST | 三守卫＋dry-run＋selftest＋TTL 报告 | 上轮已结（`19adabae6`） |

## §1 验证当前（零动作，如实记）

| 插件 | 外部 | 实测 |
|---|---|---|
| gitleaks pin 8.30.1（workflow＋基线＋本机三处一致） | 上游最新即 8.30.1（2026-03，feature-complete） | 已是最新，不升 |
| shfmt 本机 3.14.1 | 上游最新 3.14.1（2026-09） | 已是最新；行为变更（`-l` 退出码）经读码确认不命中我门（我门读 stdout） |
| markdownlint 本机 0.49.1 | 上游最新 0.49.1（2026-07） | 已是最新；v0.49 规则变更（去 inline directive）记，不触基线 |

## §2 intake（有书面重议条件，不硬接）

| # | 事项 | 重议条件 |
|---|---|---|
| I1 | Betterleaks 接替评估（gitleaks 作者新作，MIT，Expr 规则＋BPE token-rarity＋HTTP 活体校验） | 出现以下任一：gitleaks 安全补丁断供／误报致 CI 红／新 seccomp 规则需 Expr 能力 |
| I2 | skills `commands/` 显式调用层＋`user-invocable` 字段（knowledge-work-plugins 架构） | 首个"我家 skill 需显式调用"真实用例出现（R-P79：无消费者不强接） |
| I3 | `--json` 机读输出（worktree 门） | CI/agent 真消费才做（上轮已记，复述） |

## §3 排队（原因＋解法，触发即做）

| 插件 |  blocked 原因 | 解法 |
|---|---|---|
| `check-markdownlint.sh` 版本钉（与 §0-1 同 pattern） | 他窗 stale WIP（13h 前，7+/5-，未 staged）——同文件并行改必夹带 | 他窗提交后直接套用 §0-1 同款 edits |
| `productivity/*`、`research-absorption/*` 等 untracked skill 内容升级（when 从句补写） | 他窗投放待入库（61 untracked 之部），非己创建不动 | 入库＋归属明确后，用 `--when` 清单逐条补 |
| 长尾 50+ 门＋180 ops（逐个外部对标） | 单会话逐个深取证不现实；硬写即注水 | triage 规则：① 带工具 pin 的门（版本类）随工具 release 按 §1 方式复验；② 行为变更类（CHANGELOG breaking）才立项；③ 其余不动 |

## §4 熔炼纪律（本轮新增两条）

1. **变异须辨断言方向**："去掉守卫必红"只对"应发"断言成立；
   "应发"断言的正确变异是 force-match（永不发），blinding 反而全发——
   本轮实锤一次探针反转（先证伪探针，再取证实现）。
2. **shell `$var` 紧跟非 ASCII 一律 `${var}`**（macOS bash 3.2 实锤，上轮已修；
   本轮 `grep -P` 全仓复扫仅本文件两处，已清）。
3. **管道 `$?` 取门退出码必须用文件落地或 PIPESTATUS**（本轮再踩一次 L11，
   已纠正：`>file 2>&1; echo $?`）。

## §5 进化归属三判（Letta 熔炼，2026-10-16，零代码即用）

> 来源（设计，非代码）：Letta constitution——自进化分三路：
> memory（未来判断） vs skills（按需程序） vs harness（运行时强制）。
> 改错路的代价：判断写进 harness 变成僵化；强制写进 memory 变成空话；
> 程序写进 memory 变成检索噪音。本节把存量 intake 逐条归属，
> 出路不同，负责人不同，重议条件不变（§2）。

| intake | 归属 | 理由＋出路 |
|---|---|---|
| I1 Betterleaks | **harness**（工具替换） | 强制层：换的是 CI 执行的扫描器。出路＝对照评估＋pin 切换，他人不可单窗定 |
| I2 commands 层 | **skills**（程序知识） | 按需加载的行为，不进判断不进强制。出路＝首用例出现后补 SKILL＋`--adopt` |
| I3 `--json` | **harness**（机读契约） | 消费者是机器不是判断。出路＝真消费者＋schema 冻结 |
| D3 dead-flag 待判定 5（跨档引用） | **memory**（KB/账本判断） | 归属即账本行：各窗认领进 `dead-flag-baseline.txt`，判断留痕可查 |
| RiskLevel trade 双生（跨档引用） | **memory**（schema 判断） | 合并改的是类型含义＋序列化，出路＝消费者审计＋owner 拍板，禁单窗重构 |
| KB cadence 翻开关（跨档引用） | **harness**（运行时行为） | 改的是 daemon 做什么，出路＝dry_run 先验＋owner 产品决策 |
| 本工具（蒸馏器） | **skills** 侧程序 | 抽取是程序，可被任何窗调用；裁决留给人（memory 侧），不越界 |

与 Graphiti 的分歧（有意，非缺口）：其 LLM-at-ingest 抽取（每 episode 4-6 调）
换召回、丢可审查性；我方蒸馏器是确定性正则＋人裁决——慢但每一步可复核。
在"经验"这件事上，可审查优先于召回（与门"宁误报不漏报/宁多跳过不多删"同源）。
KB decay 的 `status='archived'` 已是 invalidation-not-deletion（Graphiti 同构，
互证零动作）；`invalid_at` 列是 schema 变更，等 KB cadence 同批议，不单动。
