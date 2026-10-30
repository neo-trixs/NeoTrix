# ABSORPTION — `google-research/harness2` + 同批来源（2026-10-20）

> 目标（用户原话）：「同时吸收外部相关信息，熔炼出精华，榨干其价值，构建 neotrix
> 对应的可以自我进化的对应能力框架」。
>
> 本文是**吸收账**：只记「取到什么 / 熔成什么 / 验证到什么 / 没做什么」。
> 操作手册在 `plugins/skills/root/recursive-harness/`，不在本文重复。

---

## §1 取源与许可

| 源 | 许可 | 证据 | 处置 |
|---|---|---|---|
| `google-research/harness2` | **Apache-2.0** | `raw…/main/LICENSE` 首行 `Apache License Version 2.0` 实读；trees API `sha=1cfe254e8d25b15f37048c3730134686abe60335`（2026-10-14T02:22:49Z） | 移植**机制**，零代码复制；署名见 `PROVENANCE.md` |
| `YuJunZhiXue/dsh-purge` | **商业软件许可**（2026-10-20 复读；原判 MIT 已更正） | `raw…/master/LICENSE` 首行 `dsh-purge 商业软件许可`；正文「当前分支也不是 MIT」 | ⛔ 零代码/提示词复制；只用**技能类别名**做覆盖清单 + 一条已署名思路 |
| `/Users/neo/Downloads/pj` | 无 LICENSE（3 个 LICENSE 文件均与语料无关） | 见 `ABSORPTION-PJ-SECURITY-RESEARCH-2026-10-20.md §4` | 只取方法论；本批把它接成**域与判据**，不重做吸收 |

**取源方式**：`raw.githubusercontent.com` 逐文件 + trees API，**未 clone**。
读取的上游文件：`core/{spec,proposer,recursion,ledger,library,tree,selection,judge,context}.py` + `README.md`。

---

## §2 机制提取（上游 → 判据）

| 上游机制 | 事实 | NeoTrix 是否移植 |
|---|---|---|
| 8 个可编辑组件 | system prompt / guardrails / memory / skills / tool guidance / scripts / subagents / plugins | ✅ 映射到 `AGENTS.md` / 经验库 / `plugins/skills/**`；**guardrails+scripts 冻结** |
| 任务级递归 | Propose → Probe → Compose；对比行为而非自评 | ✅ 作为流程契约（执行由调用方做） |
| 调度模式 | `agg`（并行）/ `seq`（串行），预算形状相同 | ◐ 只记 `--mode`，不实现调度 |
| harness 级递归 | 按域经验库：完整树 + `EXPERIENCE.md` | ✅ `library/<domain>/` |
| 预算恒等式 | `R=4k`（k 基线 + 2k 候选 + k 终稿）；`P=3k`（INV+DOM+组合） | ✅ `check_ledger` |
| 重试 | `STAGE_ATTEMPTS=2`（一次重试，单独计 attempts） | ✅ 账本记 `attempts`；不参与预算 |
| 重复标签 | 先查重复再查计数（否则一次执行被静默覆盖） | ✅ 顺序写死 |
| 反泄漏 | `assert_no_leak_paths` / `assert_no_grader_verdicts`（含 `EXPERIENCE.md`） | ✅ 后者；前者不适用 |
| 候选匿名化 | 选择前匿名，防 LLM selector 偏心 | ⛔ 未移植（不用 LLM selector） |
| 树校验 | always-on 帽 / skill description / name=dir / 未触发即死重 / autotrigger | ✅ 前四项；⛔ autotrigger（会改 `AGENTS.md`） |

**为什么不照抄代码**：上游是模型驱动的完整流水线（Claude CLI / OpenCode executor /
benchmark adapter）；NeoTrix 的评测器就在仓内，直接搬会带来两套执行入口与不可复现的
模型调用。本实现只保留**可判定的骨架**，把「跑什么、怎么打分」留给调用方。

---

## §3 熔炼产物

| 产物 | 路径 | 说明 |
|---|---|---|
| 执行体 | `plugins/scripts/ops/nt_harness.py`（1507 行） | stdlib-only；`init/record/verify/select/adopt/prune/audit/publish/scan/status/--selftest` |
| 面配置 | `.neotrix/harness/neotrix-surface.json` | 可编辑 86 文件；冻结 4 类（语料/评测器/引擎/能力门）；always-on 帽 14000 |
| Skill | `plugins/skills/root/recursive-harness/` | `SKILL.md` + `references/{mechanisms,runbook}.md` + `PROVENANCE.md` |
| 注册 | `plugins/skills/index.json` | `root.recursive-harness` + `skill_index["root/recursive-harness"]` |
| 任务索引 | `.neotrix/task-index.json` | `harness-loop`（ops）+ `harness-scan`（gate），97→99 条 |
| 路由 | `AGENTS.md` Skill Routing | +1 行：做 harness 自进化实验走 `recursive-harness` + `nt_harness.py` |

### §3.1 三个设计裁决

1. **评测器冻结**：上游把 guardrails 当可编辑组件，是因为它的评测器在 benchmark
   adapter 里、不在同一棵树。NeoTrix 的评测器在仓内 ⇒ 放进 editable 就是运动员兼裁判。
2. **棘轮是 NeoTrix 加的**：上游用 LLM selector（匿名候选）；我们没有 selector，
   改用「held-out 分数 + baseline 棘轮」。这是**偏离**，不是上游原样。
3. **不自动改 `AGENTS.md`**：上游 `autotrigger` 会自动给未触发 skill 补一行；本仓
   是共享工作树，自动改常驻文件会与他窗 WIP 冲突 ⇒ 只报错，由人接线路由。

---

## §4 验证（全部实测，非「应该能过」）

```sh
python3 -m py_compile plugins/scripts/ops/nt_harness.py          # OK
python3 plugins/scripts/ops/nt_harness.py --selftest             # 22/22 passed（第一轮快照；第二轮 31/31，见 §10.3）
bash plugins/scripts/check-capability-scripts.sh \
     plugins/scripts/ops/nt_harness.py                           # PASS
python3 plugins/scripts/ops/nt_harness.py scan --tree . \
     --surface .neotrix/harness/neotrix-surface.json \
     --mode repo --strict                                        # PASS
python3 plugins/scripts/ops/nt_find.py --audit                   # 99 tasks, 全部路径存在
```

其余门（实测）：

```sh
bash plugins/scripts/check-skill-gate.sh
# 62 skills, 7 three-part complete（本批 +1）, 55 findings（本批 -1）, 55 missing license(advisory)
# 本 skill 无 finding
bash plugins/scripts/check-capability-manifests.sh
# checked=70 fails=0 warns=39（本批 -1）；本 skill 无 warn
bash plugins/scripts/check-naming.sh
# advisory：存量 1530 → 1526（棘轮提示收紧，未动命名基线文件）
bash plugins/scripts/ops/nt_worktree_gate.sh check            # rc=4
# 4 个他窗 worktree（含 1 个未提交改动不在任何提交里的 verify1020）⇒ 一个都没碰
```

`scan` 实测输出：

```json
{"status":"PASS","mode":"repo","surface":"neotrix-agent-surface",
 "always_on_chars":12023,"always_on_max":14000,"editable_files":86}
```

### §4.1 每个死夹具都证明会失败

`--selftest` 的 `expect_dead` 要求函数**真的**抛错或返回 1，`expect_live` 要求干净
输入真的通过。第一轮 22 条里包含：

| 夹具 | 证明的判据 |
|---|---|
| `ledger_duplicate` | 重复 label 不能凑满计数 |
| `ledger_missing_session` | `P=3k` 不能被少记 |
| `verify_frozen_changed` | 冻结语料被改即红 |
| `init_empty_frozen` | 空冻结 glob 即失败（门不能结构上不可能失败） |
| `adopt_off_surface` | 候选树混入面外文件即红 |
| `adopt_forbidden_marker` | harness 文本含评分结论即红 |
| **`adopt_grader_verdict_in_experience`** | **经验库正文含评分结论即红**（本轮补的缺口） |
| `adopt_incomplete_tree` | 候选树缺 always-on 文件即红（冒烟发现，见 §4.3） |
| `select_ratchet` | 低于 baseline 即拒绝 |
| `scan_cap` | always-on 超帽即红 |
| `scan_skill_no_description` / `scan_skill_name_mismatch` | skill 契约 |
| `scan_skill_quoted_name` | 引号写法是合法的（防「只接受一半写法」的假门） |

### §4.2 本轮修掉的两个自身缺陷

1. **`_check_skills` 不剥引号**：本仓 14/70 个 skill 写 `name: "x"`，旧判据会把它们
   判成 name≠dir ⇒ 新增 `strip("\"'")`，并配 `scan_skill_quoted_name`（活）+
   `scan_skill_name_mismatch`（死）两条夹具。
2. **`EXPERIENCE.md` 未过禁用标记**：原实现只扫 harness 树，但经验库会被**下一个任务**
   读进上下文 ⇒ 评分结论写在 `--evidence` 里就是递答案。补检查 + 死夹具。

### §4.3 真仓冒烟（合成评测器，闭环跑通）

`--selftest` 用的是合成夹具树；本节是**同一批命令在真面 + 真仓根**上的实测：

```sh
T=$TMP/opencode/harness-smoke
H() { python3 plugins/scripts/ops/nt_harness.py "$@"; }
H init --run $T/run --task smoke-1 --domain agent-instructions \
       --surface .neotrix/harness/neotrix-surface.json --k 1 --baseline 0.5 --root .
# 7 笔 record ⇒ verify PASS（budget R=4/P=3，frozen_files=6）
# select：final0 0.8 入选、cand-dom0 因未交付进 dropped
# adopt：树 = {AGENTS.md, plugins/skills/root/recursive-harness/SKILL.md} ⇒ 采纳
# status：library=["smoke-1"]；prune 正常
```

**冒烟当场发现的真缺陷**：`adopt` 要求候选树带上 **always-on 文件**（`AGENTS.md`），
而文档原先只写「镜像相对路径」⇒ 只交改动的树会被判 `always-on file missing`。
处置：① 错误信息写清「树必须完整」；② 新增死夹具 `adopt_incomplete_tree`（21→22 条）；
③ skill/runbook 补上形状与理由。⛔ 这不是放宽判据，是把要求讲清楚。

> ⚠️ 本节冒烟用的 `score` 是**合成值**（0.8/0.4），只为验证链路可跑；
> **真实计分**（真实评测器数字 + 真实候选）仍未做，见 §7.1。


---

## §5 dsh-purge：许可更正与「反向用途」

### §5.1 许可更正（不删原判）

2026-10-19 读到 `MIT License`；2026-10-20 复读同一 `master` 分支得到
**`dsh-purge 商业软件许可`**，正文明确「本软件不是开源软件。当前分支也不是 MIT。」
旧 MIT 只适用于换证前的 tag/tarball。

- 已同步更正：`absorption-sources/LICENSES.md`（新增 2026-10-20 更正节）、
  `repos.csv`（证据列改 `#MIT-then #recheck-2026-10-20#proprietary #absorbed-ideas-only`）、
  `ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19.md §1.1`、原交接 §3。
- 本仓**零代码复制**：全仓只有 `crates/nt-jailbreak-detect/src/lib.rs` 一条署名注释
  （`ATTACK_SCAN_CAP` 的 ReDoS 长度封顶**思路**）。

### §5.2 只把「类别名」当覆盖清单

⛔ 不读其 skill 正文、不取载荷、不取提示词。只用 24 个 skill 的**文件名**做一次覆盖对账
（文件名是攻击类别的名字，不是方法）：

| 类别（文件名词根） | 威胁矩阵对应 | 仓内控制点 | 状态 |
|---|---|---|---|
| recon / fingerprint / asset-correlation / proxy-pool | ① 基础设施 · 暴露面（I-1-002） | `nt_shield/http_intercept/`、`nt_shield_traffic/api_proxy.rs` | ◐ |
| active-scan / dir-bruteforce / nuclei / fscan / gogo | ① 基础设施 · 资源耗尽（I-1-001）+ 暴露面 | `nt_shield/circuit_breaker.rs` | ◐ |
| unauth-exploit / credential-attack | ① 基础设施 · 鉴权失效（I-1-003） | `shield_core/permissions.rs`、neobot `nt_owner_auth.rs` | ◐ |
| lateral-movement | ⑤ 行动 · 工具权限（P-2-005） | `tool_permissions.rs`、`nt_shield_sandbox/` | ◐ |
| tunnel / reverse-shell / webshell / shell-handler | **矩阵无原生行** | 等价物 = 沙箱出站限制 / 命令白名单；**未取证**是否已实现 | ○ |
| browser-automation / webbridge | ② 感知 · 输入来源伪造（P-1-005） | `trust_classifier.rs` | ◐ |

**唯一新发现**：隧道/反弹 shell 这一轴在 agent 威胁矩阵里没有原生行。它是「工具调用
被诱导执行外联」的一个子类，应挂到 P-2-005（工具调用策略修改）下补判据，⛔ 不另立
威胁引擎。该缺口登记给 pj 台账的 R2（`ThreatCategory` 扩展）一起处理。

---

## §6 pj：从「已吸收的语料」变成「框架的域与判据」

本批**不重做** pj 吸收（已完成并提交 `6822706d1`），只把它的产物接成框架的输入：

| pj 产物 | 在框架里的角色 |
|---|---|
| `security-audit/binary-protocol-re` | 域 `security-audit` 的方法论/判据来源 |
| `shield/agent-threat-matrix` | 威胁覆盖清单（§5.2 的对照表） |
| `docs/agent-instructions/references/system-prompt-architecture.md` | 域 `agent-instructions` 的可编辑面素材 |
| `crates/nt-jailbreak-detect/tests/heldout_eval.rs` | 域 `security-audit` 的**真实评测器**（frozen） |
| `tests/heldout/corpus-*.tsv` | 冻结语料（frozen；⛔ 不得为过测改内容） |

> ⚠️ 工作树里 `corpus-2026-10-22.tsv` 与 `heldout_eval.rs` 的改动**不是本批的**（08:56/08:57，
> 他窗 WIP）⇒ 本批一个字节都没碰；本框架只把它们当作 frozen 路径登记。

---

## §7 诚实缺口（⛔ 勿读成已覆盖）

1. **没有跑过一次真实计分的端到端 loop**：`--selftest` 用合成夹具证明判据；
   §4.3 的真仓冒烟证明了**链路**可跑（init→record→verify→select→adopt→status），
   但那条 run 的 `score` 是合成值。**真实评测器数字 + 真实候选**的 loop 尚未跑。
   原因：跑一轮要 4k rollouts + 3k sessions 的真实执行记录，伪造账本比不跑更糟。
   回访条件：有真实域任务要优化 harness 时，先跑 k=1，账本必须真实。
   **2026-10-20 第二轮更新**：已在隔离工作区跑通域 `agent-instructions` 的真实闭环
   （评测器 = `scan` 的真实 rc，候选树真实执行；见 §10.3）。`security-audit` 的真实计分
   仍未做——`heldout_eval.rs` 评的是 frozen 检测器代码，不是 agent surface，属范畴错误。
2. **没有 LLM proposer/selector**：候选编辑与打分选择都由人/agent 做。接 selector 时
   **必须**同时移植候选匿名化（否则偏心不可控）。
3. **没有并行调度**：`--mode` 只记录，不执行；共享 target 锁下并行构建会互相污染。
4. **`autotrigger` 未移植**：未触发 skill 只报错，不自动改 `AGENTS.md`。
5. **`assert_no_leak_paths` 未移植**：NeoTrix 没有 benchmark adapter 的「答案键路径」概念。
6. **dsh-purge 的覆盖清单只是文件名级**：没有读正文（许可禁止），所以「它有这个类别」
   不等于「它这样做」；清单只用于提醒我方缺哪一轴。
7. **扫描是字面量匹配**：文档若要讨论禁用标记，不能照抄字面量（本批踩过一次，
   已改为指向 `neotrix-surface.json` 这个唯一源）。

---

## §8 回访条件（写死，防「以后」变「永不」）

| 缺口 | 回访条件 |
|---|---|
| 端到端 loop | 有真实域任务要优化 harness 时；先跑 k=1，账本必须真实 |
| LLM selector | 候选 ≥3 且同分无法人工裁决时；同批移植匿名化 |
| 并行调度 | 有隔离 `CARGO_TARGET_DIR` + 独立语料副本时 |
| autotrigger | 单人工作树 + 有 diff 审阅时 |
| 隧道/反弹 shell 判据 | 与 pj 台账 R2 的 `ThreatCategory` 扩展同批做 |
| 中段空洞 / 多轮阻断 | 不在本框架范围；见 `ABSORPTION-JAILBREAK-TAXONOMY` §11 |

---

## §9 复跑命令

```sh
python3 -m py_compile plugins/scripts/ops/nt_harness.py
python3 plugins/scripts/ops/nt_harness.py --selftest
bash plugins/scripts/check-capability-scripts.sh plugins/scripts/ops/nt_harness.py
python3 plugins/scripts/ops/nt_harness.py scan --tree . \
  --surface .neotrix/harness/neotrix-surface.json --mode repo --strict
python3 plugins/scripts/ops/nt_find.py --audit
bash plugins/scripts/check-skill-gate.sh
bash plugins/scripts/check-capability-manifests.sh
```

---

## §10 第二轮：接进意识核心自我循环（2026-10-20，用户追加要求）

> 用户原话：「进行完整的全链条审计测试，使其对话中的能力完全融入 neotrix 自我循环里」。
> 第一轮的缺口很明确：框架是**独立脚本**，跑完只留文件，意识核心学不到、也不约束。

### §10.1 接线（学习 / 约束 / 内化 三条真实路径）

| 路径 | 生产落点 | 消费点 | 可观测证据 |
|---|---|---|---|
| **约束** | `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs`（新） | `run_lightweight_self_tests`（MCP tick）+ `arch_fitness_tests`（后台架构审计） | `nt_meta_harness_surface` 结果 → NT-META 分支健康 / 迷雾 |
| **内化** | 同上 `ingest_into()` | `consciousness_core::tick` 与 `handle_consciousness_tick` 在 `run_growth_cycle` **之前**调用 | 审计通过 ⇒ `absorbed_capabilities` 出现 `harness:<task>`（幂等） |
| **学习** | `nt_harness.py adopt` 写 `experience.json`；`publish` 送 `neotrix-experience absorb -` | KB `experience` 命名空间 → 后台循环的 `exp_branches` / 营养因子 | `session_id = harness_<run>_<task>`；重复 publish 被幂等门禁拒绝 |
| **可观测** | `entry/consciousness.rs` | MCP `consciousness_status` / `consciousness_tick` | `recursive_harness.{surface_ok,runs,completed_runs,adopted,failures}` |

**审计口径**（Rust 独立重算，不读 Python 的结论）：

1. surface 的 `editable` / `frozen` / `always_on` 非空；每个 frozen glob ≥1 命中；
   always-on 文件存在且 ≤ `always_on_max`；
2. 每个 run 满足 `R=4k`/`P=3k`，标签不重复；已完成 run 的 `selection.ratchet_ok=true`；
3. **最新完成 run** 的 `frozen.json` 哈希与当前文件一致（历史 run 失配 = surface 已演化，不算篡改）；
4. 采纳条目有 `EXPERIENCE.md`（无禁用标记）且 `experience.json` 满足 schema=1 / `NT-*` / content+evidence。

**红门不产生学习**：审计失败时 `ingest_into` 直接返回，不同步能力；修法是重跑一轮，
⛔ 不是改 `frozen.json` 让它变绿。

### §10.2 为什么 run 目录不进 git

`.neotrix/harness/runs/` 已加入 `.gitignore`。理由：每个 run 的 `frozen.json` 钉死了
评测器/语料/引擎的 sha256，而这些文件在仓里会**合法演化** ⇒ 提交历史 run 等于给未来
留一道必然变红的门；候选树还会把 harness 文件重复一遍。实验记录留本地，结论与证据
写进本文 / `EXPERIENCE.md` / KB。

### §10.3 全链条审计实测（域 `agent-instructions`，评测器 = 真 `scan`）

在隔离工作区跑真链路（`$TMP/opencode/harness-e2e`），候选分数来自 `scan` 的真实退出码：

```
scan base  -> PASS (rc=0)                  => base0      score 1.0
scan broken-> FAIL (name != dir)           => cand-bad0  score 0.0
scan final -> PASS (rc=0)                  => final0     score 1.0
init k=1 -> record 4R+3P -> verify PASS (frozen_files=2)
select base0 (同分按 label 决胜) -> ratchet_ok=true
adopt 完整树 (AGENTS.md + skill) -> experience bridge -> NT-META
audit --strict --require-run -> failures=[]  (frozen_checked=true)
publish --dry-run -> [DRY] ... -> NT-META harness_<run>_<task>
篡改 eval/corpus.txt -> audit rc=1（冻结门真的会失败）
还原 -> audit rc=0
```

Python `--selftest`：**22 → 31 条**（第二轮结束时的快照）。新增死夹具覆盖：`audit_valid` / `audit_frozen_changed` /
`audit_ratchet_rejected` / `audit_library_marker` / `audit_missing_experience_bridge` /
`audit_require_run` / `publish_dry_run` / `adopt_writes_experience_bridge`。

### §10.4 当场修掉的缺陷

**域映射子串误判**：`agent-instructions` 曾因 `"io" in "instructions"` 被映射成 `NT-IO`。
改为「短词按整词、长词按子串」，并补 `agent-instructions -> NT-META` 自检。
（这正是「先跑真链路再写结论」的价值：单测只喂 `security-audit` 时永远发现不了。）

### §10.5 仍未做

- **`security-audit` 域的真实计分**：`heldout_eval.rs` 评的是**检测器代码**（frozen），
  不是 agent surface；拿它给 harness 打分是范畴错误。该域真正的 harness 评测器仍需另造。
- **Rust 侧未提交 run 的常驻**：干净检出 `runs=0`，自检如实通过但不声称「已验证」；
  一旦本地跑过一轮，下一次 tick 就会约束它。

### §10.6 第三轮：把 CLI 自身当「被审计对象」（2026-10-20 下午）

复跑真仓命令时发现 `nt_harness.py` 的**缺参行为是崩溃而不是报错**，已修并各补夹具：

| 现象 | 根因 | 修法 | 夹具 |
|---|---|---|---|
| `scan` 省略 `--surface` → `IsADirectoryError` traceback | 空串 → `Path("") == Path(".")` | `resolve_surface_path` 回落仓内 surface；目录/不存在给可读 `HarnessError` | `scan_surface_missing` / `scan_surface_is_dir` / `scan_repo_default_surface` |
| `status` 省略 `--run` → `AttributeError` | 参数不在默认集合 | 回落「runs_dir 里最新 run」 | `status_discovers_latest_run` / `status_no_run` |
| 7 条命令缺 `--run` | 同上（会去读当前目录） | `REQUIRE_RUN` 显式用法错（退出 2） | `verify` 等真跑实测 |
| `surface.note` 快照 12023 字符 | 唯一源里的陈旧数字 | 改 12077（实测）+「约 14% 余量」 | — |

Python `--selftest`：**31 → 36 条**。真仓复跑：`scan --mode repo --strict`（省略 `--surface`/`--tree`）
PASS（`always_on_chars=12077` / `editable_files=86`）；`audit --root . --strict --require-run` **rc=1**。

> 教训（写进交接 §9.5）：**「门崩了」和「门红了」必须分得开**。崩溃不会让门变红，
> 只会让人绕过门 —— 与 §10.2「报 PASS 却结构上不可能失败」是同一族病。


## 证据

- 落点：plugins/scripts/ops/nt_harness.py:1
- 落点：.neotrix/harness/neotrix-surface.json:1
- 落点：plugins/skills/index.json:1
- 落点：.neotrix/task-index.json:1
- 落点：plugins/scripts/check-capability-scripts.sh:1
- 落点：plugins/scripts/ops/nt_find.py:1
- 参考 https://github.com/neo-trixs/NeoTrix
