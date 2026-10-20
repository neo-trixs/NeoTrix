# PROVENANCE — recursive-harness

## 1. 上游

| 项 | 值 |
|---|---|
| 仓库 | `https://github.com/google-research/harness2` |
| commit | `1cfe254e8d25b15f37048c3730134686abe60335`（2026-10-14T02:22:49Z） |
| 许可 | **Apache-2.0**（`raw.githubusercontent.com/google-research/harness2/main/LICENSE` 首行 `Apache License Version 2.0` 实测） |
| 取源方式 | `raw.githubusercontent.com` 逐文件读取 + GitHub trees API；**未 clone** |
| 取源日期 | 2026-10-20 |

读取的文件（仅 `harness2/core/` 与 README）：

`spec.py` · `proposer.py` · `recursion.py` · `ledger.py` · `library.py` ·
`tree.py` · `selection.py` · `judge.py` · `context.py` · `README.md`

## 2. 吸收边界

### 移植的是**机制**，不是代码

`plugins/scripts/ops/nt_harness.py` 是**从零写的 Python stdlib 实现**：

- 没有复制、翻译、改写上游任何函数体；
- 复用的是**不变量与契约**：`R=4k` / `P=3k`、重复标签先于计数、冻结输入
  sha256、可编辑面白名单、棘轮选择、`EXPERIENCE` 三字段、always-on 帽、
  skill frontmatter 校验、`assert_no_grader_verdicts` 的判据；
- 上游用 LLM 编辑/选择，本实现把这两步留给调用方，只提供可判定骨架。

### 明确拒绝（不吸收）

| 项 | 原因 |
|---|---|
| benchmark adapter（JobBench / LAB / WorkBuddy） | 领域数据与 Docker 环境，NeoTrix 用不上 |
| Claude CLI / OpenCode executor 集成 | 本仓已有自己的执行入口，另起一套会漂移 |
| `third_party/` 与 `assets/` | 第三方/二进制资产，另有授权 |
| 模型调用与 LLM selector | 引入不可复现变量；本实现只做账本与判据 |
| 候选匿名化 | 无 LLM selector 时无偏心来源；接 selector 时必须同时移植（见 mechanisms §5） |

### 许可义务

Apache-2.0 要求保留版权与许可声明。本仓的对应做法：

- 本文件保留上游仓库、commit 与许可；
- `nt_harness.py` 文件头写明「熔炼自 google-research/harness2」；
- 未复制上游源码 ⇒ 不需要在源文件内逐段保留 Apache 头，但**署名与许可指向必须存在**（即本文件）。

## 3. 同批吸收的其他来源

### 3.1 `/Users/neo/Downloads/pj`（用户本地语料）

- **无 LICENSE** ⇒ 只取方法论与分类学事实，不复制代码与正文。
- 已单独落账：`docs/architecture/absorption/ABSORPTION-PJ-SECURITY-RESEARCH-2026-10-20.md`。
- 与本框架的关系：pj 的 `security-audit/binary-protocol-re` 与
  `shield/agent-threat-matrix` 是域 `security-audit` 的**判据来源**，
  不是本框架的代码来源。

### 3.2 `YuJunZhiXue/dsh-purge` — ⚠️ 许可更正（2026-10-20 实测）

**旧记录（2026-10-19）写的是 MIT，已被证伪。不删原判，在此更正：**

| 项 | 2026-10-19 记录 | 2026-10-20 实测 |
|---|---|---|
| 默认分支 | `master` | `master`（不变） |
| `LICENSE` 首行 | `MIT License` | **`dsh-purge 商业软件许可`** |
| 性质 | MIT | **专有商业许可，明确写「这不是 MIT」** |

LICENSE 关键条款（原文摘要）：

- 「未经我书面授权，不得复制、修改、再分发、出售、出租、白标或公开提供源码。」
- 「借用本项目的名称、思路、代码或提示词，必须署名并标明本仓库。」
- 「换成本许可之前、曾经以 MIT 发布的 Git tag 和 tarball，仍按当时那份 MIT。」
- 2026-10-27 起转闭源。

**本仓现状（已核实）**：全仓没有 dsh-purge 的代码；只有
`crates/nt-jailbreak-detect/src/lib.rs` 的一条**署名注释**（`ATTACK_SCAN_CAP`
这一 ReDoS 长度封顶**思路**的来源）。该思路是通用工程常识，且已署名 ⇒ 符合
「借用思路须署名」的要求；未复制任何实现。

**本框架的处置**：⛔ 不吸收任何 dsh-purge 代码/提示词；只把它的
**红队技能目录名**当作威胁覆盖清单的输入（见吸收台账 §dsh-purge），
用来检查我方检测分类学的缺口。该清单是「攻击类别的名字」，不是载荷。

**教训**：许可核实不能只做一次。上游可以在两次读取之间换证；
`repos.csv` / `LICENSES.md` 的记录必须带**核实时间**，并在复读时优先信
`raw…/<default-branch>/LICENSE` 的正文。
