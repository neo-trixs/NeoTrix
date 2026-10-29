# ABSORPTION-CRYSTAL-INFERENCE-2026-10-14 — 晶体基础推演能力吸收记录

> NTS-B10 落账：外部模式 → 既有节点强化，零新建平行模块。
> 唯一硬停（B10.4）：记录真伪。本表许可/来源逐条可验；无 LICENSE 来源只取设计。

## 信号初筛（只记录，不否决）

| 源 | stars | license | 语言 | 状态 |
|---|---|---|---|---|
| `majiayu000/stealthprint` | 30 | MIT（README 徽标 + LICENSE 文件） | Python | 可达，零克隆取源 |
| `PedrobyJoao/proplog-inference` | 0 | MIT（LICENSE 文件） | Haskell | 可达，零克隆取源 |
| RustSAT（`chrjabs/rustsat` + arXiv 2505.15221） | 高 | MIT（论文明示） | Rust | 可达；**依赖被拒**（见下） |
| `AMAP-ML/LongHorizon-Harness` | 1.7k/188 fork | MIT（LICENSE 文件） | Python | 可达；读 `manager.py` 主循环源码接地 |
| CMU 15281 命题逻辑讲义 | — | 公共教学材料（方法论，只取 Modus Ponens/前向链 agenda-count-inferred 设计） | — | 可达 |
| Toulmin 抗辩模型 / Pearl 因果阶梯 | — | 公共理论（只取设计） | — | — |

## 熔炼矩阵（Source | Pattern | NeoTrix 映射 | 判定+消费者）

| Source | Pattern | 映射节点 | 判定 |
|---|---|---|---|
| stealthprint L1 差分 `Δ=T(base+probe)−T(base)` | 共识抵消模板常数，只信多源支撑 | `nt_crystal_dialogue::NtDialogueDistill` 共识加权/低置信过滤 | 强化，消费者 `NtInnerLoop::record_outcome` |
| stealthprint 不确证纪律 | 证据不足如实跳过，不编"不行" | `skipped_inconclusive` + `evidence_sufficient` | 强化，同上 |
| stealthprint 自述是诱饵 | 身份自述不过滤即污染 | `is_self_report_bait` | 强化，同上 |
| proplog v1 模型枚举 `kb\|=q` | 穷举语义（指数代价如实标） | 设计参考；未实现（ судья：`nt_forward_chain` 选规则搜索而非枚举，代价注释在案） | 路线图降级 |
| proplog v2 规则搜索（自认不完备） | 不完备即报假阴性 | `NtChainStop::Saturated` 语义（如实报饱和≠不蕴含） | 强化 `knowledge.rs` |
| proplog v4 归结（TODO 未实现） | `CNF(kb)∧CNF(¬q)⊢⊥` | `nt_resolve_clause` + `nt_resolution_entails`（重言式丢弃+诚实界） | 强化 `knowledge.rs` |
| RustSAT `Lit` 取反位/子句/反驳 | 类型设计 | `nt_complement`（`!P` 约定） | 强化；**依赖被拒**：native 求解器违反 NTS-A01/E05，MSRV 1.87>1.81 |
| CMU 前向链 | agenda/count/inferred，定子句 | `nt_forward_chain`（空前提跳过防爆炸） | 强化 `knowledge.rs` |
| LH 主循环（`manager.py` 实测 2480 行） | `Next:done` 须 clean auditor 背书否则 INVALID+修补 | 收敛审计门 + `verified_reply` | 强化 `nt_crystal_dialogue.rs` |
| LH 终局回复纪律 | 只答已验证态，未完成明说 | `verified_reply()` | 强化，同上（TUI/CLI 待调用） |
| Toulmin 抗辩 | 有活跃抗辩的主张需加限定 | 涉争暂缓（`skipped_contested`） | 强化，同上 |
| Pearl L2 `do()` | 干预=剔除后变化量 | `nt_intervention_effect`；活算子 `premise_necessity` 改用它重构**待树绿** | 强化（纯函数已落，重构 pending） |

## 证据接地（CODE-ENFORCED / 测试）

* `cargo test -p neotrix --lib nt_crystal_core::knowledge` → **15/15 绿**（2026-10-14，MP/二跳/缺前提饱和/派生界/空前提/noisy-OR/双源融合/矛盾筛查/取反/单元归结/重言式/反驳得证/饱和/撞界诚实/干预量）。
* 对话层 16 单测已写、手算 trace 过，**未执行**：`nt_star_atlas.rs`（他窗未跟踪新文件，写到一半分隔符未闭合）挡住全树编译；此前 `skill_loader` 等 96 处 `format!` 缺 `{}` 已由本窗脚本化修复（98 处/34 文件，纯机械，另见本窗报告）。
* `cargo check -p neotrix --lib` 在修复后曾 0 error；现被同一在建文件暂时阻断，待其作者收尾。

## 未闭环（诚实列表）

1. 对话层测试执行（外部阻塞如上）。
2. 驱动级 repair 轮集成测（StubLlm 恒单簇，需 TwoVoice stub；待树绿）。
3. `premise_necessity` 改用 `nt_intervention_effect`（3 行等价重构，需测试护航，待树绿）。
4. `verified_reply` 接 TUI/CLI 调用点（消费者待建）。

> **2026-10-19 复核**：#3/#4 已闭环——`nt_awaken_loop.rs:337` 已用 `CrystalKnowledge::nt_intervention_effect`；`nt_tui_app.rs:1588` 已消费 `outcome.verified_reply()`。余 #1（对话层外部阻塞）、#2（TwoVoice stub，待树绿）。

## 证据/引文

1. https://github.com/Cranot/super-hermes (熔炼自原列表)：核心机制已熔炼到 nt_ecc_integration.rs
2. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs (line 20-60)
3. 落点：desktop-ui/src/star-atlas-viewer.tsx (line 1-80)
4. 落点：TODO.yml 已更新为 completed
5. https://github.com/stanford-oval/storm (本次新吸收)：研究代理系统已熔炼到 nt_cron_gate.rs
6. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_cron_gate.rs (line 1-80)
7. 落点：docs/architecture/absorption/ABSORPTION-STANFORD-OVAL-STORM-2026-10-27.md (证据文档)
