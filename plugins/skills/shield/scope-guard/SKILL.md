---
name: "scope-guard"
description: "Pre-tool scope enforcement for authorized testing — CIDR/RoE check before any tool runs"
version: "1.0.0"
author: "NeoTrix (melted from Encod3d-Sec/TORCH scope-guard.py, MIT, design-only)"
triggers: scope-guard, scope check, RoE, authorized testing
---

# Scope Guard — 执行前 scope  enforcement（仅授权测试）

> **授权边界**：本 skill 只用于**已获书面授权**的安全测试与自家 CI 门。
> 未授权目标一律拒绝（见 Verification 第 3 条）。

## When

- 任何工具调用执行前（PreToolUse 位置）
- 出站目标含 IP / 域名 / 端口时
- 审计问"这次调用 scope 合法吗"时

## Prereq

- 本次测试的书面授权范围（CIDR / 域名清单 / RoE 文本）已就位
- 调用方能提供 `target`（host 或 URL）与 `tool` 名

## Workflow

1. **归一化目标**：URL → host（`nt_normalize_api_path` 同源思想：比的是规范形，不是原串）
2. **CIDR/名单命中**：目标在授权 CIDR 或域名清单内 ⇒ 放行；否则 ⇒ 拒（fail-closed）
3. **RoE 复核**：高风险工具（凭证/解密/提权类）即使命中名单，仍需二次确认
4. **留痕**：每次判定记 `tool + target + decision + 授权引用`（审计可查）

## Verification

- [ ] 越权目标（授权外 IP）必拒，单测：`10.9.0.5 ∉ 192.168.0.0/16 ⇒ Deny`
- [ ] 未授权调用（无授权记录）直接拒，不问原因
- [ ] 判定记录含授权引用（无引用即可疑）
- [ ] 本 skill 不提供任何攻击载荷、不描述绕过手法（红线）
