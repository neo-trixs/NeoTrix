---
name: security-audit
description: 源码优先的安全审计工作流 — 信任边界-结果判据、confirmed/needs_validation/rejected 三态 findings、覆盖账本、双机器校验器。当用户要求安全审计/安全审查/漏洞复核/渗透测试/全面安全评审，或需要 findings.json + coverage-ledger.json 报告产物时使用（源码只读；目标代码仅在完整沙箱下执行）。
version: "1.0.0"
license: MIT
author: NeoTrix（熔炼自 Cloudflare security-audit-skill，MIT）
source: https://github.com/cloudflare/security-audit-skill @ c1c8a8c1471069fb0e188eeaff69b8e8db6564a8
triggers: 安全审计, 安全审查, 漏洞, 漏洞复核, 漏洞挖掘, 渗透测试, security audit, vulnerability, pen test, 威胁建模
---

# Security Audit（NeoTrix 熔炼版）

> 来源：`cloudflare/security-audit-skill`（MIT，commit `c1c8a8c1`，2026-10-19 按 NTS-B10 URL-only 熔炼吸收）。
> 本文件是**操作面蒸馏**；完整侦察/狩猎/验证契约与攻击类目随包保留（见 §10）。
> 落账：[ABSORPTION-CF-SECURITY-AUDIT-2026-10-19.md](../../../docs/architecture/absorption/ABSORPTION-CF-SECURITY-AUDIT-2026-10-19.md) · 资产表：[PROVENANCE.md](PROVENANCE.md)

## 0. 两种模式（先判模式，再动手）

本文是**指导面**：加载它本身**不授权**跑全流程或写产物。

- **guidance（默认）**：安全提问、局部复核、方法学、分诊、单条 finding 调查。只读相关章节，**不**建输出目录、**不**自动跑六阶段。
- **full audit**：仅当用户**明确**要求「审计/渗透测试/全面/端到端/要报告产物」时启用 ⇒ 六阶段全跑 + 双校验器 PASS。
- 两种都可能时：**只问一个聚焦问题**，在写文件或开跑前问。

## 1. 与仓内既有能力的边界（熔炼映射）

| 本 skill | 仓内已有 | 关系 |
|---|---|---|
| 安全审计（信任边界违规） | `plugins/skills/architecture-auditor`（架构缺陷） | 互补：架构审计不判安全边界 |
| 检查表来源 | `preflight-audit`（OWASP 2026 / LLM / MCP / WCAG 上线前） | 复用清单；本 skill 补「边界+结果」判据与机器校验 |
| 证据纪律 | `officer` D1–D63 / FPAM · R-GRAN / R-SCAN | 复用；本 skill 把「confirmed 才给 severity」写成**校验器** |
| 因果链语法 | `trace` skill（entrypoint→propagation→sink） | 同一语法，findings.trace[] 直接沿用 |
| 吸收纪律 | `external-absorption` NTS-B10 | 本 skill 即按 B10 落账；许可以 raw 正文为准 |

## 2. 不可让步的核心判据（边界 + 结果）

每条 candidate 必须能写全**六元组**，缺任一 ⇒ **不是 finding**（只是 checklist 偏离 / 纵深防御建议）：

1. 低信任 **principal**（谁能触达）
2. 接受的**输入/动作**
3. 本应生效的**控制**
4. 被跨越的**边界**
5. 受影响的 **principal/资源**
6. 具体可观察的**结果**

## 3. 六阶段（仅 full audit）

1. **侦察** [RECONNAISSANCE.md](RECONNAISSANCE.md) — 源码地图、信任边界、本地构建路径、prior 证据、初始覆盖账本
2. **覆盖驱动狩猎** [HUNTING.md](HUNTING.md) + [ATTACK-CLASSES.md](ATTACK-CLASSES.md)（+ 域 companion，§10）
3. **候选独立验证** [VALIDATION-AND-REPORTING.md](VALIDATION-AND-REPORTING.md) — 每条 candidate 交 fresh verifier
4. **结构化产物** — 按 fingerprint 排序写 `findings.json`，双校验器（§8）
5. **独立复核** — fresh verifier 逐条复核 final records（confirmed 与 needs_validation 都要）
6. **target-neutral 报告** — `REPORT.md` / `FINDINGS-DETAIL.md` / `NEEDS-VALIDATION.md`，⛔ 不含可执行的线上探测指令

## 4. 三态 verdict 契约（机器强制，[report-schema.json](report-schema.json)）

| verdict | 必填 | 禁用字段 | severity |
|---|---|---|---|
| `confirmed` | `root_cause` `intended_behavior` `trace` `evidence` `conditions` `execution` `remediation` `severity` `confidence` | `claimed_root_cause` `blockers` `validation_plan` `reason` | 必填，且 `overall_severity ≤ impact.score` |
| `needs_validation` | `claimed_root_cause` `trace` `evidence` `blockers` `validation_plan`（`local` 或 `deployment` 至少一项非空） | `severity` `execution` `remediation` `reason` | **无**（有边界假设被阻断 ≠ 低置信 confirmed） |
| `rejected` | `claimed_root_cause` `trace` `evidence` `reason` | `severity` `execution` `remediation` `blockers` `validation_plan` | **无** |

通用：fingerprint 全局唯一且**字典序排序**；trace 多步时首 `entrypoint` 末 `sink` 中间 `propagation`；单步只能是 `entrypoint` 或 `sink`；所有路径为**仓内相对路径**。

## 5. 覆盖账本（防「扫过 = 扫完」）

- 单元 = `surface × boundary × subsystem × attack_class`（可选 `lifecycle`）；`coverage_id` = 四/五段 URL 编码后 `::` 连接，**必须**等于 canonical 编码结果。
- 状态机：`planned / in_progress / covered / candidate / blocked / deferred / not_applicable / out_of_scope`；每状态有必填/禁填数组（见 [validate-coverage-ledger.cjs](validate-coverage-ledger.cjs)），**planned 单元必须未指派**。
- prior run 逐条对账：源码未变才能携带记录；**源码变了就是当前工作**（不得用旧 run 抑制当前覆盖）。
- ⛔ 一次运行**永不**宣称穷尽目标；scoped/quick 必须自报「部分覆盖」。无 prior 账本须明说。

## 6. 执行安全边界（不可协商）

- 源码检查**只读**。
- 只有**全部**控制齐备才跑目标代码：① 无外网（仅隔离 loopback）② 空环境 allowlist + scratch-local HOME ③ 目标只读、仅 scratch 可写 ④ 显式 CPU/内存/进程/文件/时限。
- 缺任一控制 ⇒ **不执行**，记 `needs_validation` + 安全验证计划（含缺失的沙箱能力本身）。
- ⛔ 不探测线上/共享服务/生产身份/他人数据；测试只用 dummy principal / fixture / 假 secret。
- 产物目录在目标仓**之外**（默认 `~/security-audit-skill/<repo>/run-<N>`），或用户显式选择且**被 VCS 完整 ignore**。

## 7. 严重度锚点（只给 confirmed）

- `critical` — 未认证者获得代码执行 / 全库访问 / 任意账号接管
- `high` — **完整击败**一个显式安全控制且有真实后果（认证绕过 / 跨租户读写 / 存储型脚本 / 未认证远程停服）
- `medium` — 真实边界违规但爆炸半径有限 / 前提罕见 / 后果限于窄资源集
- `low` — 非敏感内部信息泄露，或收益极小的持续投入
- `informational` — 已证实但影响极小，主要作为更大 finding 的前置

判别式：**能否说出具体损害**？说不出 ⇒ 严重度低于感觉。likelihood/impact 必须反映**已证实的条件与结果**。

## 8. 命令（本仓接线）

```sh
# ① 上游双校验（严格契约）
node plugins/skills/security-audit/validate-findings.cjs <run>/findings.json
node plugins/skills/security-audit/validate-coverage-ledger.cjs <run>/coverage-ledger.json

# ② NeoTrix gate（推荐）：双校验 + 证据路径接地 + 完成度
python3 plugins/skills/security-audit/scripts/audit_gate.py \
  --findings <run>/findings.json --ledger <run>/coverage-ledger.json \
  --root <target> --require-complete

# ③ 门自证（改门后必跑；必须见过红）
python3 plugins/skills/security-audit/scripts/audit_gate.py --selftest
```

⚠️ 管道会吞退出码（`| tail` 恒 0）⇒ 门判定**不得接入管道**。校验器 PASS 只证明**格式与账本一致**，不证明审计已完整。

## 9. Anti-patterns（发现即回退）

1. 把检查表偏离包装成漏洞
2. 无可达边界违规的纵深防御建议
3. 有界本地证据已够却去测线上/共享环境
4. 猜测源码之外的 provider/proxy/身份/部署行为
5. 把同 principal 权限或自损当跨边界结果
6. 报告比观测更强的 parser/运行时效应
7. 纯散文的战斗结果（无法去重、无法复核）
8. 重报同源 prior confirmed 记录，或拿它当锚定样例
9. 给 `needs_validation` 记 severity
10. 先写报告后独立复核，或散文与 JSON 互相矛盾

## 10. 随包契约文件（on-demand 加载）

- 六阶段契约：[RECONNAISSANCE.md](RECONNAISSANCE.md) · [HUNTING.md](HUNTING.md) · [ATTACK-CLASSES.md](ATTACK-CLASSES.md) · [VALIDATION-AND-REPORTING.md](VALIDATION-AND-REPORTING.md)
- 域 companion：[MEMORY-SAFETY-AND-BINARY.md](MEMORY-SAFETY-AND-BINARY.md) · [AI-AND-LLM.md](AI-AND-LLM.md) · [WEB-PROTOCOL-AND-AUTH.md](WEB-PROTOCOL-AND-AUTH.md) · [CLIENT-SIDE.md](CLIENT-SIDE.md) · [SUPPLY-CHAIN-AND-RELEASE.md](SUPPLY-CHAIN-AND-RELEASE.md) · [CLOUD-AND-DEPLOYMENT.md](CLOUD-AND-DEPLOYMENT.md) · [PROTOCOLS-RPC-AND-MESSAGING.md](PROTOCOLS-RPC-AND-MESSAGING.md) · [RESOURCE-EXHAUSTION-AND-AVAILABILITY.md](RESOURCE-EXHAUSTION-AND-AVAILABILITY.md) · [DATA-ISOLATION-AND-LIFECYCLE.md](DATA-ISOLATION-AND-LIFECYCLE.md) · [DESKTOP-MOBILE-AND-LOCAL-IPC.md](DESKTOP-MOBILE-AND-LOCAL-IPC.md)
- 校验器与测试：`validate-findings.cjs` · `validate-coverage-ledger.cjs` · `*.test.cjs`（65 测试）· [report-schema.json](report-schema.json)
- 资产与许可：[PROVENANCE.md](PROVENANCE.md) · [LICENSE](LICENSE)

## 11. 唯一两种终态

a) Phase 6 产物写全 + 双校验器 PASS；或
b) `run_status: "incomplete"` + 精确 `incomplete_reason`，并在报告首节披露缺口。
⛔ **不得中途停下**；预算不足时在**开跑前**拒绝（保留侦察/评审/验证 reserve），不静默稀释证据。
