# PROVENANCE — agent-threat-matrix

> 熔炼日期：2026-10-20 · 源：`/Users/neo/Downloads/pj/secknowledge-skill/references/claw-agent-threat-matrix.md`

## 1. 来源链

| 层 | 内容 |
|---|---|
| 原始 | AISS 绿盟大模型安全智链社区「类 Claw 智能体威胁矩阵」，快照 2026-06-17 |
| 中间 | `secknowledge-skill` 语料转述（无 LICENSE 文件） |
| 本文件 | 只保留**分类学事实**：6 阶段、36 威胁编号与 severity、39 防御项的分阶段计数；映射与控制点对账为 NeoTrix 原创 |

## 2. 吸收边界

- ✅ 吸收：杀伤链分段、威胁编号与严重度、防御反推方法、「杀伤链 vs 风险分类法」正交关系。
- ⛔ 未吸收：防御矩阵原文表述、任何攻击载荷或利用步骤、WooYun/GAARM 的具体案例数据。
- ⚠️ 编号说明：`AML.xxx` 是 AISS 自有编号，**不是** MITRE ATLAS 技术号（官方为 `AML.T00xx`）；
  引用时必须写明「AISS 类 Claw 编号」。

## 3. 原创部分

- 36 项 → 仓内控制点的映射（全部路径取自本仓实际文件，逐条核对存在性）。
- 状态分级（✅/◐/○）与「接线核查」判据：把「有文件」与「已防护」分开。
- 缺口清单与 `ThreatCategory` 扩展建议。
- 未复制中间层正文；本文件不含其表格原文。

## 4. 复验

```sh
# 控制点存在性（应全部命中）
for f in nt_shield/guard/input_gatekeeper.rs \
         nt_shield/defense/ring_outer/guardrail_sentinel.rs \
         nt_shield/defense/ring_inner/retrieval_gate.rs \
         nt_shield/shield_core/nt_shield_mcp_security/mod.rs \
         nt_shield/nt_shield_sandbox/mod.rs; do
  test -f "neotrix-core/src/l3_embodiment/$f" && echo "OK $f" || echo "MISSING $f"
done

# 类别枚举现状（8 类，用于缺口判定）
sed -n '1,12p' neotrix-core/src/l3_embodiment/nt_shield/nt_shield_audit/threat_modeler.rs
```
