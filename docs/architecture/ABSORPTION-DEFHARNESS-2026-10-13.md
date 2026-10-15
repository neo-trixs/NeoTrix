# ABSORPTION-DEFHARNESS-2026-10-13 — anthropics/defending-code-reference-harness

> **入参**：一条裸 URL（无其他信息）。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10**（含 B10.1–B10.4）· 操作面
> `plugins/skills/external-absorption/SKILL.md` §URL-only 熔炼模式。
> **本篇取设计 + 判据语义，⛔ 未取任何逐字代码** —— 对方是 Python/TS 仓，
> 落地形态是「把它的**验证纪律**做成门/工具」，不是移植实现。
> **零克隆**：README 全文经 webfetch 取，无 `git clone`。
> **去重前置**：`ABSORPTION-ROUND9.md:44` 已有一行 S-60 提及（recon→…→patch
> 一句），属路过提及；本篇为深吸收（同 pentagi/ponytail/orca 模式）。

---

## 0. 信号初筛

| 项 | 值 | 取数方式 |
|---|---|---|
| 仓 | `anthropics/defending-code-reference-harness` | 用户 URL |
| ★ | 7.5k（ROUND9 时） | 旧记录 S-60 |
| 语言 / 形态 | Python harness + Claude Code skills（`/quickstart` `/threat-model` `/vuln-scan` `/triage` `/patch` `/customize` `/dnr-hunt` `/dnr-respond`）+ C/C++ canary targets + Docker/ASAN/gVisor | README Contents |
| **许可** | **Apache-2.0**（Copyright 2026 Anthropic PBC） | **主路径** `raw.githubusercontent.com/.../main/LICENSE` 全文核实 |
| 定位 | "autonomous vulnerability discovery and remediation with Claude"（recon → find → verify → report → patch） | README 首段 |
| ⚠️ 上游状态 | **"not maintained and not accepting contributions"**（README 原文）⇒ 设计冻结，取思想无跟随成本 | README |

⇒ 信号充分。无 AGPL/非商用/无 LICENSE ⇒ 无 NOT-CODE。

---

## 1. 取到的机制（README 原文 grounding）

### H1 七阶段管线（Build/Recon/Find/Verify/Dedupe/Report/Patch）

- **Recon 定分区**：轻量 agent 先提 partition（N 个独立输入解析子系统），并行 find agents **分头探索不收敛到同一 bug**；无 `--auto-focus` 则用 `config.yaml` 的 `focus_areas`。
- **Find**：N agents 并行，各自独立容器，craft 畸形输入跑 ASAN 二进制，crash 须 **3/3 复现**才算。
- 自述定位：*"reference, not a product… will not work on every codebase out of the box"*（诚实边界，本仓仿效）。

### H2 Verify 纪律（本篇最硬的一条）

- **独立 grader**：在 find agent **没碰过的新鲜容器**里复现 crash；find→grader 之间**只过 PoC**，不碰其他任何东西（PoC-only crossover）。
- 映射到门文化：发现 ≠ 证实；证实必须在**与发现隔离**的环境里重跑。

### H3 Dedupe judge

- 三态裁决：new bug / better example of known / duplicate to skip（跨 run 比对已报）。

### H4 Threat-model-first

- `/threat-model` 先于 `/vuln-scan`：先瞄准再开枪， threat model 划定 scope，scan 只扫 scope 内 —— **降 FP 的主手段**（"Why a threat model cuts false positives" 专文）。

### H5 沙箱分级（两档，泾渭分明）

- **读写档**（`/quickstart` `/threat-model` `/vuln-scan` `/triage`、静态 `/patch`）：只读写文件，交互式 + 逐 tool 审批 ⇒ **可不进沙箱跑**。
- **执行档**（`vuln-pipeline` `dnr-pipeline`、pipeline 结果上的 `/patch`）：执行目标代码 ⇒ **gVisor 强制**，非沙箱**拒绝启动**（除非显式 override）；egress allowlist（仅 Claude API）；另有"what not to mount" 清单 + demo app 只绑 `127.0.0.1`。
- 分级标准只有一条：**跑不跑目标代码**。

### H6 Patch grader（四重确认）

- patch agent 出 fix 后，grader 确认：① 新代码可构建 ② 原 PoC 不再 crash ③ 目标测试套件全过 ④ **fresh find agent 绕不过 fix**（对抗性重探）。
- 外层循环：waves 扫描 → 跨 run triage（`--votes 5`）→ 按优先级 patch → repeat；修了的 bug 模型复现不了，被迫挖更深的；`known_bugs` 把后轮引向新 bug。

### H7 Canary + fixtures + 自评

- `targets/canary`（故意 vulnerable demo）+ triage curated fixture + D&R `grade.py` 对 ground truth 自评。静态 skill 连 canary 的 fixture 代码 bug 都会**正确排除**（test/fixture 不算）—— fixture 本身在测"排除能力"。

---

## 2. NeoTrix 映射（同构确认 ×5，新缺口 ×1，参考 ×2）

### 2.1 同构确认（独立收敛，互为佐证）

| Harness | 我方 | 证据 |
|---|---|---|
| H4 threat-model-first（先瞄准） | 定点→最小改（`nt_locate`/grep 定点，无定点不改） | AGENTS.md Skill Routing |
| H7 canary/fixtures（合成违规+排除能力） | 门 `--selftest` 合成夹具（死/活两态判对） | 全部 6 门 |
| H2 crash 3/3 | T3 `--trials N` 全红才 PASS（方差即 FLAKY） | check-fanout trials |
| H1 auto-focus partition（分头不收敛） | `tool_scope` 按职责裁切 + `fan_out_safe` 并行 | P2-11/P2-13 |
| H6 patch 四重确认 | 门验证链（check + test + gate + 变异往返） | T1/T2 提交记录 |

### 2.2 新缺口 T14（本篇同步落地，见 §3）

**变异探针隔离**：我方变异验证（`cp→python 改→跑门→cp 还原`）跑在**工作树**里，
本会话已出两次事：① 探针注释一度取代装载调用险被提交（08-12 实测他窗提交风险）；
② `payload_contract` 方法体被还原破坏（本窗）。Harness H2 的回答是：
**证实环境与发现环境隔离，且只过最小载荷**。映射到门文化：
变异探针必须 **snapshot + hash 验还原**（还原破坏自动判红），即 T14
`nt_mutate_probe.sh`。

### 2.3 参考（排期，不落地）

- **T15**：dedupe-judge 跨 trial 去重（H3）—— T3 trials 现只报 passes/N，同 bug
  在多轮重复计数；P2（先有跨 run 场景再做，不预支）。
- **T16**：门读写分级标签（H5）—— 每个门标注 read-only / write（写哪些路径），
  写门必须走 T14 探针纪律；P2（文档先行，附在本篇 §4）。

**明确不做**：gVisor 管线移植 / C++ ASAN / D&R log hunting（无需求）；
Python 实现直搬（本仓门是 bash，跨语言只取纪律）。

---

## 3. T14 开工：nt_mutate_probe.sh（本篇同步落地）

> R-P79：外部技术同会话接到生产可用。H2 熔炼的可执行部分为 T14。

设计（H2 PoC-only crossover 熔炼 + 本仓两次变异事故）：
- 签名：`nt_mutate_probe.sh --file <路径> --mutate <python脚本> -- <探针命令...>`。
- 流程：sha256 快照 → `cp` 备份 /tmp → python 施变异（工作树）→ 跑探针记 rc →
  `cp` 还原 → **hash 比对（ mismatch 即 FAIL"还原破坏"，自动判红 —— 正是
  payload_contract 事故的机械拦截）** → 裁决：`(rc≠0)==--expect-red ? KILLED : SURVIVED`。
- 缺省 `--expect-red`（门探针）；`--expect-green` 用于"改了不该红"的回归探针。
- ⛔ 还原只用 `cp` 快照，**禁用 `git checkout --`**（会连带丢他窗同文件 WIP）。
- Selftest：hermetic（/tmp 迷你门 + toy 变异）：killed 路 / survived 路 / 还原破坏路三条全断言；断言主树无残留。
- 落点：`plugins/scripts/ops/nt_mutate_probe.sh`。

[Verify: `bash plugins/scripts/ops/nt_mutate_probe.sh --selftest` 三路全过]
[Verify: `grep -c "Anthropic" docs/architecture/ABSORPTION-DEFHARNESS-2026-10-13.md` ≥ 2]

---

## 4. 附：门读写分级初标（T16 文档先行）

| 门 | 级别 | 写路径 |
|---|---|---|
| check-fanout / check-state-hygiene / check-privilege / check-crystal-plugins / check-plugin-manifest / skill-gate（`--strict`/`--selftest`） | read-only | 无（selftest 写 $TMP，国家豁免区） |
| 变异探针（python 改工作树文件） | **write** | 被测 `.rs` 单文件 ⇒ 必须走 T14（snapshot + hash 验还原） |
| `--trials N` | read-only | 无（复用 selftest） |

---

## 5. 修订记录

| 版本 | 日期 | 变更 |
|---|---|---|
| 1.0 | 2026-10-13 | 初版：H1–H7 + 同构×5 + T14 落地（T15/T16 排期） |
| 1.1 | 2026-10-13 | T15 设计回填 + T16 落地（GATE-IO-TIERS 文档） |

## 6. 附录：T15 跨 trial 去重设计（2026-10-13 并行产出，未实施）

- 身份键：`{fixture}:{gate}:{expect}`（如 `A:G2:FAIL`）；round 号禁进键
  （否则无法聚合）；flaky 与真回归靠 passes/N 分布区分。
- 去重点：N 轮跑完统一判（只改 variance 汇总段，不动单轮输出与 passes/N 行）。
  理由：new/better/duplicate 需全局样本，轮内无全局视野。
- 三态与 FLAKY 并存不取代：FLAKY 行为轮级原始证据；新增
  `DEDUP: {key}={NEW|BETTER|DUPLICATE}` 聚合行（N/N 红=DUPLICATE、首轮红=NEW、
  部分红=BETTER）；现有解析兼容。
- 非目标：跨门去重不做；生产 findings 不做；不引入跨 run 持久状态。

[Verify-T15: `grep -c "DEDUP:" docs/architecture/ABSORPTION-DEFHARNESS-2026-10-13.md` ≥ 1]
