---
name: "bola-check"
description: "Defensive BOLA/IDOR verification checklist for authorized testing — verify object-level authorization, never exploit it"
version: "1.0.0"
author: "NeoTrix (melted from BurpAPISecuritySuite BOLA concept + OWASP API1:2023, defensive only)"
triggers: bola check, IDOR verify, object authorization, 越权检查
---

# BOLA Check — 对象级授权验证（仅授权测试）

> **授权边界**：只用于**已获书面授权**的测试。只做**验证与记录**（该拦的拦住没有），
> 不提供利用载荷、不描述绕过手法。框架钉死：OWASP API1:2023（`nt_payload_taxonomy`）。

## When

- API 返回对象（含 id 参数的 GET/PUT/DELETE）上线前
- 审计问"用户 A 能否看到用户 B 的对象"时
- 新增带参端点时

## Prereq

- 书面授权范围（测试账号两套：`victim`、`attacker`，同属授权资产）
- 端点清单（含 id 参数位置）

## Workflow

1. **归一化端点**：`/users/123` → `/users/{id}`（`nt_normalize_api_path` 同源）
2. **交叉验证**：用 `attacker` 凭证请求 `victim` 的对象 id，期望 **403/404**（二者皆为"不可见"，禁止用 403-vs-404 差异反推存在性——本条即 IDOR  oracle 防护意识）
3. **覆盖矩阵**：端点 ×（owner 读 / 他人读 / 未认证读）逐格记录（`nt_coverage_matrix` 同源）
4. **证据台账**：每格记 `endpoint + accounts + result + timestamp`（只记结论，不存敏感体）

## Verification

- [ ] 框架号：每条发现标注 OWASP API1:2023（`nt_category_lookup("API1")`）
- [ ] 无利用载荷：本 skill 不含任何可直接重放的攻击串（逐行自查）
- [ ] 授权引用：判定记录含授权单号（无单号即可疑）
- [ ] 403/404 不做存在性 oracle（方法论红线，见 Workflow 第 2 条）
