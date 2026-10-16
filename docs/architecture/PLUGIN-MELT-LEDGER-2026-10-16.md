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

1. **变异须辨断言方向**： Sahara 式"去掉守卫必红"只对"应发"断言成立；
   "应发"断言的正确变异是 force-match（永不发），blinding 反而全发——
   本轮实锤一次探针反转（先证伪探针，再取证实现）。
2. **shell `$var` 紧跟非 ASCII 一律 `${var}`**（macOS bash 3.2 实锤，上轮已修；
   本轮 `grep -P` 全仓复扫仅本文件两处，已清）。
3. **管道 `$?` 取门退出码必须用文件落地或 PIPESTATUS**（本轮再踩一次 L11，
   已纠正：`>file 2>&1; echo $?`）。
