# ABSORPTION-POLYLANE-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：博文全文
> （polylane.com，2026-09-14，18-agent 管道→单 agent 生产实证）。
> 厂商博客 ⇒ **设计参考，不逐字**（含代码片段一律不抄，以下皆为己方表述）。

## §0 信号

| 项 | 值 |
|---|---|
| 迁移 | triage→coordinator→15 假设 agents→coding agent（18 节点）→单 agent 全包（取证→假设→PR） |
| 生产数 | 中位 2.2h→35min；p90 9d→<2h；PR 率 0.6%→4.2%（→9.1%）；$/PR $111→$18（→$2.88，附“部分属常规迭代漂移”声明） |
| 机理 | 交接丢证据（摘要链）；单 stage 评估全过而系统败（败在交接处）；单 trace 可调；handoff 即潜在失败点（PR 率差 7× 即每交接的存活乘积） |
| 投票 | 置信加权＋双多数（计数＋权重）＋取多数派最低置信（保守）；无共识即 inconclusive |
| 终态 | dismiss/fold/reopen 为一等终态（大多数 run 止于此，非 PR） |
| 基线 | 多 horizon 基线（季节性）；identifier→证据映射；缺失遥测单列假设 |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| 交接丢证据（摘要链） | session 交接纪律＋claim-once intake＋文档级 ref# | 强确认 · 第三独立源（hermes-jev 实测＋本生产数），零动作 |
| 评 run 不评 agents | 全量单测＋E2E＋“绿色≠有效” | 强确认 · 零动作 |
| 单 trace | session 日志单线＋门记录 | 确认 · 方法论 |
| 保守聚合（双多数＋最低置信） | nt_jev 校准＋PageRank trust damping | 确认 · 方法论（聚合保守化已有同源） |
| dismiss/fold/reopen 一等终态 | campaign deadends＋ReviewFinding 五态 | 强确认 · 零动作 |
| identifier→证据映射 | 方法论 homolog：`nt_rsi_trend.py` tripwire 规则＋`nt_locate` 选择器（更正：非类型化子系统引用） | 确认 · 零动作 |
| 缺失遥测单列假设 | 变异 silent bins 重审（非默空） | 确认 · 零动作 |

## §2 接线

无（7 确认；生产数支撑既有判定，不新增）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
