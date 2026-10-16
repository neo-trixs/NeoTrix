# ABSORPTION-LONGHORIZON-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 零新建平行模块 · 未克隆。
> 取证：`AMAP-ML/LongHorizon-Harness`（1.7k★/189 fork/40 commits，MIT），
> README 全文＋`src/lh_harness/manager.py` 全文（2,480 行，raw 取证）。
> 许可 MIT ⇒ 设计可取；以下皆为己方表述，不逐字引用。
> 前缘：`ABSORPTION-CRYSTAL-INFERENCE-2026-10-14` 已记 intake（manager.py 接地意向），
> `ABSORPTION-TASTE-SKILL-2026-10-14` 已记 verified_reply 强化——本档为源码级深读，
> 不重复记功，只记新增差值。

## §0 信号（只记录，不否决）

| 项 | 值 |
|---|---|
| 循环 | Plan→act→verify→checkpoint/recover→repeat，上限 30 轮（`MAX_ROUNDS`） |
| 四责三分工 | Manager（态＋下一步）/Executor（GUI/CLI 双执行器，轮轮新上下文）/Auditor（独立查文件/UI/日志/测试）＋轮末 human gate |
| 完工定义 | `done` 须前序 auditor clean 报告背书，否则合成 repair 反馈打回（非信任执行器自述） |
| 账本 | 每轮独立目录＋`events.jsonl`＋`report.json`；resume 从记录轮续跑；崩溃边界**必写**终态记录（含取消/异常） |
| 隔离 | 执行器只见 plan＋被引用的 auditor 报告，不见原始轨迹；审计器输出走格式修复 |
| 预算 | 分角色 episode 超时（manager 600s/执行器 1800s/审计 600s）；超时可恢复（继续） vs 中止有别 |
| 医生 | `doctor` 只读（`--version` 实测二进制，非 PATH 存在性），坏了报 FAIL 不报 OK |
| 实证 | WeaveBench 51.8→80.7 / OSWorld2 2.8→8.3（3×）/ Terminal-Bench 69.7→77.2（Qwen3.7-Plus 同骨干对照） |

## §1 熔炼映射（Pattern | NeoTrix 节点 file:line | 判定）

| Pattern（对方） | NeoTrix 映射 | 判定 |
|---|---|---|
| Manager/Executor/Auditor 三责＋分角色预算 | `nt_agent.rs` run_loop＋`nt_contract_budget`（本窗 `41e81e563`：超预算零调用推收束、上限 2/轮） | 强确认 · 零动作（同构机制今日刚落地） |
| Auditor 独立验实物＋done 须 clean 背书 | testing skill 变异分诊（survivor 永不是 bug 报告，PoC 定罪）＋E09 对抗对子 | 强确认 · 零动作 |
| 执行器轮轮新上下文＋只见被引用报告 | `addressable_store.rs:118 compact`（ARC 追加式）＋CompactionPipeline | 确认 · intake（其隔离强于我压缩：角色级上下文供给可为 compaction 下一形态，待 compaction 面） |
| 每轮独立账＋resume＋崩溃必写终态 | `l6_meta/nt_nexus/checkpoint.rs` CheckpointChain＋SDB 四件套 | 强确认 · 零动作 |
| 轮末 human gate＋轮中消息下轮认领 | `nt_agent.rs:1293`（无审批人则记账继续）＋`CONSEQUENTIAL_VERBS`（:1721） | 确认 · 差异诚实记（其每轮必经门，我后果动词触发制；场景不同不判高下） |
| 30 轮上限＋超时分可恢复/中止 | `REPAIR_MAX_ROUNDS`＋`evolution_loop/absorber.rs:53`＋NTS-E13 饱和停止 | 强确认 · 零动作 |
| `doctor` 只读＋坏二进制报 FAIL | `entry/nt_doctor.rs:3`（只读检查） | 强确认 · 零动作 |
| 冻结评测复现套件＋同骨干对照表 | `models/training/nt_e4_longctx.py`（本窗 E4 门）＋`eval_full.py` | 反向确认 · 零动作（我方方法论与其同源，互为印证） |

## §2 接线

无（8 确认＋2 intake；最高价值两项——角色预算、独立审计——均为今日已落地）。
intake 激活条件：compaction 面比对时带“角色级上下文供给”候选；选型层 DESIGN 已有
veto 案，质量绑定走 DESIGN-selection-quality-veto，不另起。
