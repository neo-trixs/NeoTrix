# ABSORPTION — cloudflare/security-audit-skill（2026-10-19）

> URL-only 熔炼（NTS-B10）。零克隆取源：raw.githubusercontent.com（README/SKILL/契约/校验器/测试/companion 全正文）
> + 仓库 HTML 信号 + API commit。许可结论以 raw LICENSE 正文为准。
> 判定：**新增**（仓内无安全审计能力，非平行模块）+ 同会话接线（skill_loader 注册 + 原生 gate + 自证）。

## §0 信号初筛

`cloudflare/security-audit-skill`｜~31.4k★｜language: Markdown/JS（零依赖 node 校验器）｜topics: coding-agent-skill/security/multi-phase-audit｜
结构：`skills/security-audit/` = SKILL.md（22KB）+ 4 阶段契约（RECONNAISSANCE/HUNTING/ATTACK-CLASSES/VALIDATION-AND-REPORTING）
+ 10 域 companion + report-schema.json + 2 校验器（28KB/33KB，自带 65 测试）。2026 年内活跃（commit `c1c8a8c1` 2026-10-19 取源）。

## §1 许可裁决（B10.4）

**MIT**（raw `LICENSE` 首行 `MIT License` / `Copyright (c) 2025-2026 Cloudflare, Inc.`；全文已随包落 `plugins/skills/security-audit/LICENSE`）。
⇒ 设计 + 码均可引，衍生须保留归属（PROVENANCE.md 记录 commit + 逐文件 sha256）。⛔ 无「文件存在但正文专有」情况（对照 batch16 教训）。

## §2 四字段矩阵（机制 → NeoTrix 落点，source = 上游文件全文）

| Pattern（上游机制） | NeoTrix 落点（本会话已建） | 判定 |
|---|---|---|
| 六阶段审计（侦察→覆盖驱动狩猎→候选验证→结构化产物→独立复核→报告） | `plugins/skills/security-audit/SKILL.md` §3（蒸馏）+ 四份阶段契约 verbatim 随包 | 新增（仓内无对应物） |
| 三态 findings 契约（confirmed/needs_validation/rejected，字段互斥 + overall ≤ impact） | `report-schema.json` + `validate-findings.cjs`（verbatim）+ SKILL.md §4 表格化 | 新增；与 `officer` D1–D63「无实证不报」同纪律，但本项是**机器强制** |
| 覆盖账本（canonical unit = surface×boundary×subsystem×attack_class，8 态状态机，prior 对账） | `validate-coverage-ledger.cjs`（verbatim）+ SKILL.md §5；补「扫过≠扫完」判据 | 新增；接 `R-GRAN`/「证据粒度决定结论粒度」纪律 |
| 「边界 + 结果」六元组判据（无跨边界结果 = 不是 finding） | SKILL.md §2；作为 anti-pattern §9.1–9.6 的可操作对照组 | 强化纪律（与我方 R-SCAN「告警≠缺陷」同源） |
| 执行安全边界（无全控制不执行目标码；needs_validation 携带缺失能力） | SKILL.md §6；与 `shield` 的 scope-guard/RoE 门互补 | 强化（复用既有防御纪律） |
| 产物写隔离（目标仓之外；agent scratch/artifacts 分离；promotion 逐文件校验） | SKILL.md §6 收窄为「仓外 + VCS ignore」；细目保留在 VALIDATION-AND-REPORTING.md | 强化（对照本仓共享工作树教训） |
| 校验器必须自带假阳性/反例测试（65 例） | 随包有 `*.test.cjs`；另加本仓自证 `audit_gate.py --selftest`（4 判据各自可红） | 强化（R「新门先证明自己会失败」正例） |
| 域 companion（内存安全/AI-LLM/Web/客户端/供应链/云/RPC/资源耗尽/数据隔离/桌面移动） | 10 份 verbatim 随包（on-demand 加载） | 新增（仓内无安全域深读件） |

## §3 接线裁决（R-P79 同会话闭环）

**新增 skill + 生产接线三件套，全部本会话完成：**

1. **注册**：`plugins/skills/index.json` 新 category `security-audit` + `skill_index.security-audit`
   ⇒ `skill_loader.rs`（`WORKSPACE_SKILLS_DIR = plugins/skills`）可发现，模型可按 triggers 触发。
2. **原生门**：`scripts/audit_gate.py`（上游双校验 + NT-1 证据路径接地 + NT-2 完成度 + `--selftest`）。
3. **自证**：`--selftest` 5/5（good 绿；severity 规则/ledger 状态机/NT-1/NT-2 四条判据各自实测见红）；
   上游测试在落仓位置复跑 34/34 + 31/31。

**未接线（诚实记录）**：`pytest/CI` 未接 `audit_gate`（本仓 Python 测试面尚未统一）；`run-metadata.json` 的
`run_status` 语义未进门（NT-2 用账本状态近似）；companion 的「一行索引」未写入 `task-index.json`（97 条的任务索引
属 ops 面，新增入口须先有 ≥2 生产调用方 —— 现仅 skill 自身）。⇒ 记 R17 后续迭代。

## §4 验证证据（2026-10-19）

| 判据 | 命令（落仓位置） | 结果 |
|---|---|---|
| 上游 findings 测试 | `node plugins/skills/security-audit/validate-findings.test.cjs` | 34/34 pass |
| 上游 ledger 测试 | `node plugins/skills/security-audit/validate-coverage-ledger.test.cjs` | 31/31 pass |
| 门自证 | `python3 plugins/skills/security-audit/scripts/audit_gate.py --selftest` | SELFTEST PASS 5/5 |
| skill 门（index/文件侧/死链） | `bash plugins/scripts/check-skill-gate.sh` | 本 skill 条目零 FAIL（存量欠账不计） |
| 哈希一致性 | `shasum -a 256` 复核 PROVENANCE 表 | 9/9 一致 |

*落账 2026-10-19 UTC。本批只新增 `plugins/skills/security-audit/**` + 改 `plugins/skills/index.json` + 本档。*


## 证据

- 落点：plugins/skills/security-audit/SKILL.md:1
- 落点：plugins/skills/index.json:1
- 落点：plugins/skills/security-audit/validate-findings.test.cjs:1
- 落点：plugins/skills/security-audit/validate-coverage-ledger.test.cjs:1
- 落点：plugins/skills/security-audit/scripts/audit_gate.py:1
- 落点：plugins/scripts/check-skill-gate.sh:1
- 参考 https://github.com/neo-trixs/NeoTrix
