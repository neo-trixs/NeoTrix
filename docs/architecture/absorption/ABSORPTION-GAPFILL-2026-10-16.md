# ABSORPTION-GAPFILL-2026-10-16

> 缺口对照轮：挂起项 × 外界应用法 × 自身缺陷判定 × 补法。只动有活落点的，
> 无落点的记 verdict 不碰代码（R-P79）。

## 缺口对照表

| # | 挂起项 | 外界怎么用 | 我方现状 | 缺陷判定 | 补法＋落点 |
|---|---|---|---|---|---|
| 1 | 交接宣誓 | pwf 宣誓拒注＋plan-doctor；agent-handoff 三脚本（建/验/stale）；claim-once CAS | sessions 人写约定，无机器宣誓 | **是缺口** | ✅ `nt_handoff_attest.py`（stamp/verify/--selftest 三向）＋task-index 第 93 条 |
| 2 | E4 pass@k | GRAM 固定采样格落盘 | n=1 筛查 only | **是缺口** | ✅ `--samples`＋`aggregate_samples`（PASS 须每样本全中）＋自证；未跑 live（机器忙＋成本，注记） |
| 3 | tripwire 引用 | rsi 脚本 advisory 规则 | 台账误作类型化子系统引用（4 档） | **台账缺陷** | ✅ 4 档纠正为方法论 homolog（RUSTRAK/AI-MEMORY/BINARY/POLYLANE） |
| 4 | decay access | mem0 生产式／throttle／breadth | pruner 早有项但整子系统零生产消费 | **半缺口**：机制有而未接线；记 designed intake（接线点待绿树） |
| 5 | observability 总线 | tokn broadcast／tailscale 时间线 | 注释提及，无活 bus | 非缺口（无消费者；预建即死码） |
| 6 | 角色级上下文 | LongHorizon 角色 prompt | compaction 单消费者无角色；neobot 无 executor 分层 | 非缺口（架构不同；硬加即推测泛化） |
| 7 | KB 重建 | markdown 真源→派生索引 | 无活 KB db 文件；sessions 与 KB 平行 | 非缺口（无物可导；待耐久审计） |
| 8 | 接缝毕业 | —（内部条件） | 树 623 脏反增 | 条件未到 |
| 9 | E4 v2 | —（需 9B 默认动议） | FAIL 定账有效 | 待 owner |

## §2 接线

- 新增：`nt_handoff_attest.py`（seam 门，task-index 可达）；
  `nt_e4_longctx.py --samples`（E4 harness 内）。
- 纠正：4 档 tripwire 误引＋ai-memory decay 误判（书面纠正，不删原判）。
- 未动：bus/角色/KB（verdict 已记，无消费者不动）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
