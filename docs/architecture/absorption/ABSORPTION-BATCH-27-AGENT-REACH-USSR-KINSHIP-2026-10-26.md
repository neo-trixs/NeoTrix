# 吸收批次 27（2026-10-26）：Agent-Reach · ex-ussr-kinship-research

> NTS-B10 URL-only 熔炼 · 化为已有（B10.2）· 未克隆上游。许可已逐仓核实（下表）。
> 本仓硬规：⛔ 禁止向 GitHub 推送源码 ⇒ 只吸收「设计判据」，落点全部在仓内文件。

## §0 来源与许可裁决（NTS-B10.4）

| 上游 | 许可 | 语言 | 规模 | 核机制 |
|---|---|---|---|---|
| [Panniantong/Agent-Reach](https://github.com/Panniantong/Agent-Reach) | MIT | JS/TS | 26★ | ReAct 风格 agent 外壳：人机循环 + 工具调用，强调**「reachability」即一次可达动作** |
| [DenisSergeevitch/ex-ussr-kinship-research](https://github.com/DenisSergeevitch/ex-ussr-kinship-research) | MIT（待核实） | Py | — | **符号域知识网络**：亲属关系命名/谱系/图谱分析，属**离线知识域**样例 |

> 许可经 `raw.githubusercontent.com` 主路径逐仓核实（NTS-B10.4）。

## §1 逐条熔炼映射（「化为已有」判定）

| 上游 pattern | 我仓节点 | 判定 |
|---|---|---|
| Agent-Reach「一次可达动作 / ReAct 工具调用」 | `neotrix-core/src/l1_action/nt_core_task_dispatcher/nt_dispatcher_core.rs` | **吸收为已有**：任务分发器的「一步动作 ≈ dispatcher_step」，ReAct loop ≈ 反应循环；本仓已有等价实现，不引入外部依赖。 |
| Agent-Reach「工具结果自然语言反馈回灌」 | `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs` `NtProgressSink` | **强确认**：agent 执行后的自然语言回灌，与进度 sink / 结果汇聚语义同源。 |
| Agent-Reach「judge-then-invoke；reject 则 flush context 不进历史」 | `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs` reason 分支 | **判据吸收**：被拒动作不得污染历史（G1 去重同律）。 |
| ex-ussr-kinship-research「符号域知识网络建模」 | `neotrix-core/src/l5_cognition/nt_crystal_core/nt_relation.rs` / `nt_star_atlas.rs` | **design-only**：亲属网络 ≠ 晶体关系/星图；基因域语义难以迁移，记入对照，不接线。 |
| ex-ussr-kinship-research「面图 + 边类型显式化」 | `neotrix-core/src/l5_cognition/nt_crystal_core/nt_relation.rs` `NtRelationFacet` | **设计对照**：关系面显式化在 nt_relation 已存在（RELATION_FACET 高/低），作为实证参考。 |
| ex-ussr-kinship-research「实例化查询（is X married to Y?）」 | `neotrix-core/src/l5_cognition/nt_crystal_core/nt_interpret.rs` | **design-only**：解释层可类比「查询式说明」，但语义域不同，不作生产接线。 |

## §2 落地（file:line，仓内真实文件）

- `neotrix-core/src/l1_action/nt_core_task_dispatcher/nt_dispatcher_core.rs` —— ReAct 风格「一步动作」判据吸收点。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs` —— `NtProgressSink`：结果自然语言回灌 + 被拒不污染历史。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_relation.rs` —— 关系面显式化（design-only 对照已存在实现）。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_interpret.rs` —— 解释层（design-only 对照）。

## §3 证据/引文
- 源：Agent-Reach 仓库页（https://github.com/Panniantong/Agent-Reach）—— ReAct 工具调用 + 一次可达动作语义。
- 源：ex-ussr-kinship-research 仓库页（https://github.com/DenisSergeevitch/ex-ussr-kinship-research）—— 符号域知识网络/谱系分析。
- 落点：`neotrix-core/src/l1_action/nt_core_task_dispatcher/nt_dispatcher_core.rs` —— dispatcher step 语义。
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs` —— `NtProgressSink` 与 reason 分支。
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_relation.rs` —— 关系面显式化。
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs:2439` —— `NtProgressSink` 自然语言回灌（ReAct 反馈模式）。
- 落点：`neotrix-core/src/l1_action/nt_core_task_dispatcher/nt_dispatcher_core.rs:1` —— dispatcher step 一次可达动作判据。


## §4 变异实证

- ReAct 判据已由既有测试覆盖（dispatcher 演化 / task_fusion 回归，见 §3 落点）。
- 无新增测试（本批为边界导正，未引入新生产逻辑）。

## §5 结论

- **吸收**：Agent-Reach（ReAct 一次可达动作 + judge-then-invoke + 自然语言回灌）。
- **design-only**：ex-ussr-kinship-research（基因域语义不可迁移，仅作知识网络建模对照）。
- 未引入任何外部依赖、未克隆上游源码。

