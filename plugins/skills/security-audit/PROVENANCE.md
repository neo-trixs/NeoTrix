# PROVENANCE — security-audit skill

> **来源**：https://github.com/cloudflare/security-audit-skill（skills/security-audit/）
> **commit**：`c1c8a8c1471069fb0e188eeaff69b8e8db6564a8`（main，2026-10-19 取源）
> **许可**：MIT（Copyright (c) 2025-2026 Cloudflare, Inc.）；全文见本目录 [LICENSE](LICENSE)
> **吸收模式**：NTS-B10 URL-only 熔炼（零克隆取源：raw.githubusercontent.com；许可结论以 raw 正文为准）
> **落账**：[ABSORPTION-CF-SECURITY-AUDIT-2026-10-19.md](../../../docs/architecture/absorption/ABSORPTION-CF-SECURITY-AUDIT-2026-10-19.md)

## 1. 文件资产

### 1.1 verbatim 取源（未改动，除非此处另行注明）

| 文件 | 作用 | sha256（取源时） |
|---|---|---|
| `report-schema.json` | findings 三态 JSON Schema | `6575c9de4a62255699ea052ebf9a49ebfb373a32891bcd89af6f55cc84b35519` |
| `validate-findings.cjs` | findings 校验器（schema+语义，无依赖） | `e85f232e36bfac0f866f244da50376692d6b45c690beadcb00608b0e6c8b5283` |
| `validate-coverage-ledger.cjs` | 覆盖账本校验器（状态机） | `2eb280bd2e33c002916f86db9b29f9edfedb6454e5db973c766290465b868ac8` |
| `validate-findings.test.cjs` | 上游测试 34 例 | `b92001117a92c4161d43777a0ba2fa182a8a4d97f2304cc8c0cee5331497b73b` |
| `validate-coverage-ledger.test.cjs` | 上游测试 31 例 | `cfb9df26b03469a4279a70e7664a2a5434dd6f8c2c204e91f9b0aeb9dd71e648` |
| `RECONNAISSANCE.md` | 阶段 1 契约 | `02ca887aca84de8ae137f1891bd2f0a54f28d3fa6da92a27f54734382b3381a2` |
| `HUNTING.md` | 阶段 2 契约 | `71c121decea1322c47c718f6e110f1a892980bb4266bd7ac55ef043a213ade09` |
| `ATTACK-CLASSES.md` | 攻击类目索引 | `3ee4f00c6e8c9dcf6dd02dd5ac2a4ceb322e2085f3e9fbe79cf0c6330bc7ef83` |
| `VALIDATION-AND-REPORTING.md` | 阶段 3–6 契约 | `b892470cb89bb31f33403e050d4bdfbe2cdaef940ade1496fa65e32b2e129449` |
| `MEMORY-SAFETY-AND-BINARY.md` | 域 companion | `7c8b0dccfb35315cca2455509674d49632b2fe37e1f3aac16c1a496a7e9924a7` |
| `AI-AND-LLM.md` | 域 companion | `7335a95c43554eadefcf03ece639291bb0e038c398a179299e3887ffe06bd2ef` |
| `WEB-PROTOCOL-AND-AUTH.md` | 域 companion | `4f3066dffa23c5635859187be9b96c32f2aff29a688186b91ff0c63e47d62b5c` |
| `CLIENT-SIDE.md` | 域 companion | `613f6b98f86083e045525c5b60154ffdab122bac35f1e05eb17488e6e453370c` |
| `SUPPLY-CHAIN-AND-RELEASE.md` | 域 companion | `f372e919940e335468ba1ae09f99026c3986a345f7fe26f8068f132e199f52a5` |
| `CLOUD-AND-DEPLOYMENT.md` | 域 companion | `3c80f3088be22345e07b057c056d6ed99fe2b0304f794398964f7ccd5a496ca3` |
| `PROTOCOLS-RPC-AND-MESSAGING.md` | 域 companion | `8b73816fa5b3697c9c40977f0c836b40f01d6e81929ff2720fe83ce089e9a619` |
| `RESOURCE-EXHAUSTION-AND-AVAILABILITY.md` | 域 companion | `4326fab5c92a0b4c420a70196254040105cd794026562130b59bf1a6db3e4baa` |
| `DATA-ISOLATION-AND-LIFECYCLE.md` | 域 companion | `307dcb3e24d292715c4a041190e7bb135646a37eb6187619ae01d000a634a4ad` |
| `DESKTOP-MOBILE-AND-LOCAL-IPC.md` | 域 companion | `58eae8ee0ca6a46611c501ec5a3ab47fdff88dd7db0d8d74789bbf8bb19d8cb2` |

### 1.2 NeoTrix 新增（本仓作者）

| 文件 | 作用 |
|---|---|
| `SKILL.md` | 操作面蒸馏（模式判定/六元组判据/三态契约/账本/执行边界/仓内接线） |
| `PROVENANCE.md` | 本文件（来源/许可/哈希/改动清单） |
| `scripts/audit_gate.py` | NeoTrix gate：上游双校验 + NT-1 证据路径接地 + NT-2 完成度 + `--selftest` |
| `tests/fixtures/*.json` + `tests/fixtures/target/src/lib.rs` | 门自证夹具（good 绿 / 四条判据各自可红） |

## 2. 改动说明

- verbatim 文件**零改动**（如需核对：`shasum -a 256` 与本表比对）。
- 新增文件不含上游代码的逐字拷贝（`audit_gate.py` 为本仓原创；SKILL.md 为蒸馏）。

## 3. 验证证据（2026-10-19）

| 判据 | 命令 | 结果 |
|---|---|---|
| 上游测试 | `node validate-findings.test.cjs` | 34/34 pass |
| 上游测试 | `node validate-coverage-ledger.test.cjs` | 31/31 pass |
| 门自证 | `python3 scripts/audit_gate.py --selftest` | SELFTEST PASS 5/5（good 绿；severity/ledger/NT-1/NT-2 四条判据各自见红） |

## 4. 维护纪律

- 升级上游：重新取源 → 更新本表哈希与 commit → 跑上游测试 + `--selftest` → 更新 `SKILL.md` 的 `source` 字段。
- 改 `audit_gate.py` 判据后**必须**重跑 `--selftest`；⛔ 报 PASS 而结构上不可能失败 = 比没有门更危险。
