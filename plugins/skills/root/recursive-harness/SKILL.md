---
name: recursive-harness
description: 递归 harness 自进化循环 — 冻结评测 + R=4k/P=3k 账本 + 棘轮选择 + 按域经验库；把「改提示词/技能」变成可判定实验
version: "1.0.0"
author: "NeoTrix（熔炼自 google-research/harness2，Apache-2.0；见 PROVENANCE.md）"
license: "Apache-2.0"
triggers: 自进化, harness, 递归进化, 提示词实验, 技能优化, 冻结评测, 棘轮, Propose Probe Compose, harness2
---

# Recursive Harness — 让 harness 自己进化，但裁判不许下场

> **一句话**：模型的权重不变，变的是模型外面的东西（系统提示 / 技能 / 记忆 / 工具指引）。
> 本 skill 把「改一版提示词试试」从**手感**变成**有预算、有冻结输入、有棘轮、有证据**的实验。

执行体：`python3 plugins/scripts/ops/nt_harness.py`（stdlib-only，`--selftest` 22/22）。

## 0. 何时用 / 何时不用

| 用 | 不用 |
|---|---|
| 要改 `AGENTS.md` / `SKILL.md` / references，且想知道**改完是不是真的更好** | 单条 bug 修复（有明确对错）→ 直接改 + 单测 |
| 同一任务有 2+ 个候选写法，需要按分数选一个 | 没有可复跑的评测，只能靠读代码判断 → 先造评测 |
| 要把一次成功经验沉淀成「下次同类任务能读到的」条目 | 一次性脚本、临时调试 |
| 要证明「新增的门会失败」而不是「报 PASS」 | 纯文档措辞修订（没有行为变化） |

## 1. 优化面：只动 harness，不动裁判

| harness2 的组件 | NeoTrix 落点 | 可编辑？ |
|---|---|---|
| system prompt / always-on | `AGENTS.md`（有字符帽） | ✅ |
| skills | `plugins/skills/**/SKILL.md` | ✅ |
| tool guidance / references | `plugins/skills/**/references/**` | ✅ |
| skill 发现表 | `plugins/skills/index.json` | ✅ |
| **guardrails / evaluator** | `crates/nt-jailbreak-detect/tests/heldout_eval.rs`、`check-capability-scripts.sh` | ⛔ **冻结** |
| **评测语料** | `crates/nt-jailbreak-detect/tests/heldout/*.tsv` | ⛔ **冻结** |
| **引擎本体** | `plugins/scripts/ops/nt_harness.py` | ⛔ **冻结** |

> **为什么**：优化器如果能改评测器，它就会去改评测器，而不是把事情做对。
> `scan` 会拒绝「同时命中 editable 与 frozen」的路径。

## 2. 两个递归

**任务级（Propose → Probe → Compose）**

1. **Propose**：读同域经验库 `library/<domain>/INDEX.md`，提出 k 个候选 harness。
2. **Probe**：每个候选在**同一份冻结输入**上真实执行；失败重试一次，仍失败就记为不可用（⛔ 不静默丢）。
3. **Compose**：把候选里有效的组件组合成终稿，再测一次。

**harness 级**

被采纳的终稿 → `adopt` 写入 `library/<domain>/harnesses/<task>/`（**完整组件树** + `EXPERIENCE.md`）→ 下一个同域任务从 `INDEX.md` 读到。
检索靠**目录即域**，不靠关键词——跨域经验不会被误当成同域先验。

## 3. 硬不变量（每条都有死夹具）

| 不变量 | 防的缺陷 | 判据 |
|---|---|---|
| `R = 4k`：k 基线 + 2k 候选 + k 终稿 | 没跑过的候选混进账本 | `verify` |
| `P = 3k`：k INV + k DOM + k 组合 | 只跑一次就宣称「组合更优」 | `verify` |
| **先查重复标签再查计数** | 重复 label 静默覆盖一次真实执行，却把计数凑满 | `record` 当场拒绝 |
| 冻结输入 sha256 在 `init` 钉死 | 中途换语料 = 自己出题自己考 | `verify` 重算 |
| 冻结 glob **零命中即失败** | 空冻结集让门结构上不可能失败 | `init` |
| 选择必须过 **棘轮**（≥ baseline） | 更差但被采纳 = 退化 | `select` 返回 1 |
| `EXPERIENCE` 三字段非空 | 只存结论不存证据 = 传闻库 | `adopt` |
| 候选树每个文件都在可编辑面 | 夹带评测器/语料 | `adopt` / `verify` |
| 禁用标记（清单见 surface JSON）零命中 | 评分结论泄进模型上下文 = 抄答案 | `scan` / `adopt` |
| always-on 字符帽 | 常驻上下文无限膨胀 | `scan --strict` |
| skill 必须有 frontmatter `name`/`description` 且**被 always-on 点名** | 没触发的 skill 是死重 | `scan --strict` |

**每个死夹具都是构造出来的**：`--selftest` 里 `expect_dead` 要求函数真的抛错或返回 1，
`expect_live` 要求干净输入真的通过。⛔ 不准把「没报错」当成「门有效」。

## 4. 操作（最短闭环）

```sh
H="python3 plugins/scripts/ops/nt_harness.py"
S=".neotrix/harness/neotrix-surface.json"

# 0) 先确认仓面自洽（可编辑/冻结/帽子/skill 触发）
$H scan --tree . --surface "$S" --mode repo --strict

# 1) 建 run（k=2 ⇒ 8 rollouts + 6 sessions）
$H init --run .neotrix/harness/runs/<task> --task <task> --domain security-audit \
        --surface "$S" --k 2 --baseline 0.714

# 2) 每真实跑一次就记一笔（label 必须唯一）
$H record --run <run> --kind rollout --label base0 --usd 0.00
$H record --run <run> --kind session --label inv0 --attempts 1

# 3) 满额后校验恒等式 + 冻结输入
$H verify --run <run> --strict

# 4) 按 held-out 分数选（低于 baseline 直接拒绝）
$H select --run <run> --candidates candidates.json

# 5) 把终稿 + 可迁移教训写进本域经验库
$H adopt --run <run> --task <task> --domain security-audit --tree <tree> \
         --cue "..." --lesson "..." --evidence "..." --confidence high

# 6) 下一个任务前，删掉「未来任务」的条目，防经验泄漏
$H prune --run <run> --domain security-audit --keep <task>
```

`candidates.json`：

```json
{"candidates": [
  {"label": "cand-a", "score": 0.857, "cost_usd": 0.0, "delivered": true},
  {"label": "cand-b", "score": 0.714, "delivered": false, "error": "stage failed twice"}
]}
```

排序：分数降序 → 成本升序 → label。`delivered:false` / 无分数 → 进 `dropped`（不参与选择，但保留原因）。

## 5. NeoTrix 的真实评测接线

**域 `security-audit`**（已有可复跑评测）：

```sh
cargo test -p nt-jailbreak-detect --test heldout_eval -- --nocapture
```

- 语料 = `tests/heldout/corpus-*.tsv`（**冻结**，不得为过测改内容）。
- 输出 = 三项指标（Critical 召回 / ≥High 检出 / 良性误报）+ 逐条 miss。
- 把这些数字写进 `candidates.json`，**不要**写进候选 harness 的文本里（评分结论标记会被 `scan` 拦下）。

**域 `agent-instructions`**：`scan --mode repo` 即评测器——帽子、冻结面、skill 触发都是一次真实检查。

**候选树形状**：`adopt --tree` 里的相对路径必须**原样镜像仓内路径**，且树必须**完整**——它要带上所有 always-on 文件（模型常读的那些），不是只带你改的那一个：

```
<tree>/AGENTS.md                                          # 必须：always-on 文件
<tree>/plugins/skills/root/<name>/SKILL.md                 # 你真正改的组件
```

因为 `adopt` 是拿 `rel(path)` 去匹配 `editable`，并且会重算候选树的 always-on 字符数
（只带半棵树就没法验证常驻预算）。缺 always-on 文件时报 `always-on file missing`。

## 6. 常见借口与反驳

| 借口 | 反驳 |
|---|---|
| 「分数差不多，选新的吧」 | 差不多就是没赢。棘轮只认 `>=`，平局按成本再按 label，⛔ 不按「感觉」 |
| 「语料里这条标错了，我改一下」 | 改语料 = 自己出题自己考。标签错只能记在文件头 changelog；校准须**整体轮换**新日期文件 |
| 「这次预算不够，少跑两个候选」 | `verify` 会按 `R=4k/P=3k` 拒绝；少跑就写 `delivered:false` 并留原因，⛔ 不要伪造 label |
| 「先把评测器也放进可编辑面，改起来方便」 | 那就是让运动员兼裁判。评测器/语料/引擎一律 frozen |
| 「经验写个结论就行」 | `cue/lesson/evidence` 任一为空即拒绝。没有证据的结论是传闻，会污染下一个任务 |
| 「反正是内部实验，不用记成本」 | 成本是选择排序的第二判据；不记就分不清「更好」和「更贵」 |
| 「selftest 过了就说明没 bug」 | selftest 只证明**这些夹具**会被判对；新判据必须有新的死夹具 |

## 7. Red flags

- 候选树里出现 `target/`、`.git/`、日志 → `adopt` 会报 off-surface，别用 `--force` 绕过（没有这个开关）。
- `record` 报 duplicate label → 说明有一次真实执行被覆盖了，**重跑**，别改 label 蒙混。
- `select` 返回 1 但 `selection.json` 仍写出 → 这是**拒绝记录**，不是成功；不要拿它去 `adopt`。
- `scan --strict` 报 `not named in always-on text` → skill 永远不会被触发，先接线路由再谈质量。
- 冻结面在你跑实验期间被别的窗口改了 → `verify` 红是**正确行为**，等对方提交后重新 `init`。

## 8. Verification checklist（交付前逐条打勾）

- [ ] `python3 plugins/scripts/ops/nt_harness.py --selftest` → `22/22 passed`
- [ ] `scan --mode repo --strict` → PASS，且 `always_on_chars` 有实测值（不是「应该够」）
- [ ] `verify` → PASS，`budget.R/P` 等于 `4k/3k`
- [ ] `selection.json` 的 `ratchet_ok` 为 `true`
- [ ] 采纳条目的 `EXPERIENCE.md` 三字段都有**可核对的**证据（命令 + 数字 / 文件 + sha）
- [ ] 新增/修改的判据有对应的死夹具；只加「应该能过」的用例不算
- [ ] 没有为了变绿改冻结语料、评测器或引擎

## 参考

- `references/mechanisms.md` — 上游 8 组件、两种递归、账本恒等式、反泄漏设计的来龙去脉。
- `references/runbook.md` — 完整可粘贴命令与 candidates schema、故障排查。
- `PROVENANCE.md` — 上游 commit / 许可 / 吸收与拒绝清单（含 dsh-purge 许可更正）。
