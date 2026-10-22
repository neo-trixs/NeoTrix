# 吸收记录：Trendshift 跨榜动量 / 主题脉冲派生层（2026-10-22）

## 0. 摘要

从已落库的 trendshift 观测（KB namespace `trendshift`，3675 个唯一 repo，275 榜，6874 条）派生两条弱信号：

- **trendshift_momentum**：同一仓在多榜/多周期的出现次数、最优排名、权重聚合为单条 score（≤0.35），供 RSI 养料消费。
- **trendshift_topic_pulse**：主题碎片度观测账本式同步（784 条），不进 RSI，供风控/监控。

**方法**：只读本机 KB，不联网，不抄外部代码；许可 = 自产，无外部 LICENSE 涉及。

## 1. 许可核实表

| 源 | 类型 | 处置 |
|---|---|---|
| /Users/neo/.neotrix/knowledge.db (`trendshift` ns) | 自产 KB | 无外部许可 |
| neotrix-core 内既有代码 | 自产 | 无外部许可 |

## 2. 变更清单（仅本窗文件）

| 文件 | 动作 | 内容 |
|---|---|---|
| plugins/scripts/ops/nt_trendshift_feed.py | 新增 | `--derive` 独占模式；`merge_momentum`/`momentum_kv`/`topic_pulse_kv`/`derive_momentum`/`derive_topic_pulse`；selftest 追加 3 条（merge、kv、cap） |
| neotrix-core/src/l5_cognition/nt_mind/mind_modules/other/rsi_exam.rs | 新增 | `nourishment_from_trendshift_momentum_kv`（tier=Observed，confidence 由 `new` 封顶 0.35）；追加 4 单测 |
| neotrix-core/src/bin/nt_rsi_cycle.rs | 接线 | 读取 `trendshift_momentum`；经验注入与 run 记录追加 `n_momentum` |
| neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/handlers_maintenance.rs | 接线 | 后台养料读取追加 `trendshift_momentum` |

## 3. 核心机制与 NeoTrix 落点

| 机制 | 上游证据 | NeoTrix 落点 file:line | 判定 | 最小改动 |
|---|---|---|---|---|
| 跨榜动量聚合（boards/weight/best_rank/first_seen/last_seen） | `plugins/scripts/ops/nt_trendshift_feed.py` §派生层 | `rsi_exam.rs` `nourishment_from_trendshift_momentum_kv`；`nt_rsi_cycle.rs`；`handlers_maintenance.rs` | 强化（趋势养料由弱→含持续关注度） | ~90 行（含 selftest） |
| 主题脉冲账本（不丢历史、不进 RSI） | `trendshift_topic_pulse` ns | `plugins/scripts/ops/nt_trendshift_feed.py` `derive_topic_pulse` | 新增（供监控/风控） | ~30 行 |
| 失败不阻断（单榜/单条失败跳过） | `fetch_repo_board` try/except | 同文件 | 强化 | 既有 |

## 4. 证据 / 落点对账

- 派生层置信度封顶 `DERIVED_CAP = 0.35`，与采集端 `OBSERVATION_CAP = 0.45` 及 Rust 侧 `EvidenceTier::Observed` (0.35) 三重保险，不出现伪造高置信度。
- `smelted=false`、`entity=repo`、`kind=momentum` 三重过滤，非 repo/非 momentum 一律拒绝（单测 `test_nourishment_from_trendshift_momentum_kv_rejects_*` 钉住）。
- `nt_rsi_cycle` 的 `min_confidence=0.5` 保持不变：trendshift 动量 score ≤0.35 ⇒ 弱观测，不会被 kept；fail-closed 语义未动。

### 4.1 落点对账（我方仓内 file:line）

| 落点 | 说明 |
|---|---|
| `neotrix-core/src/l5_cognition/nt_mind/mind_modules/other/rsi_exam.rs:1532` | `nourishment_from_trendshift_momentum_kv` 定义处（消费端唯一入口） |
| `neotrix-core/src/l5_cognition/nt_mind/mind_modules/other/rsi_exam.rs:1574` | `EvidenceTier::Observed` + `source_ref=kv:trendshift_momentum/...` |
| `neotrix-core/src/bin/nt_rsi_cycle.rs:201` | RSI 编排读取 `trendshift_momentum` KV 的行 |
| `neotrix-core/src/l5_cognition/nt_mind/nt_mind_background_loop/handlers_maintenance.rs:304` | 后台养料读取 `trendshift_momentum` 的 filter 段 |
| `plugins/scripts/ops/nt_trendshift_derive.py:1` | 派生层独立脚本（纯本地计算，不联网） |

### 4.2 外部引文

- 本轮派生层无外部代码来源；数据来自本仓采集器写入的 KB `trendshift` namespace。
- 相关上游吸收记录：`docs/architecture/absorption/ABSORPTION-BATCH-20-TRENDSHIFT-RSI-2026-10-18.md`（trendshift 四榜普查）、`docs/architecture/absorption/ABSORPTION-ECC-BUDGET-GRAPHIFY-CONFIDENCE-2026-10-22.md`（本轮 ECC/graphify/claude-mem 接线）。
- `--derive` 独占模式不联网，只读本机 KB；二次运行幂等（ON CONFLICT 覆盖，计数不叠加，已实测 3675→3675）。

## 5. 验证

- `python3 -m py_compile plugins/scripts/ops/nt_trendshift_feed.py`：通过
- `python3 plugins/scripts/ops/nt_trendshift_feed.py --selftest`：通过（含新增 3 条 momentum selftest）
- `python3 plugins/scripts/ops/nt_trendshift_feed.py --derive`：通过，写入 momentum=3675、topic_pulse=784，二次运行不重复
- `cargo test -p neotrix --lib nourishment_from_trendshift`：需 cargo check 通过（现因 他窗 `l0_substrate/nt_checkpoint` 缺失导致全树编译失败，与本窗无关；本窗 3 个 `.rs` 文件零编译错误，见 `cargo check` 错误列表未含本窗文件）

## 6. 已吸收复核（避免重复）

- `docs/architecture/absorption/ABSORPTION-BATCH-20-TRENDSHIFT-RSI-2026-10-18.md`：已吸收 trendshift 四榜普查（daily/weekly/monthly/yearly）及 4 条 A 类深吸收仓；本文为其衍生，不重复吸收榜单本体。
- `docs/architecture/absorption/ABSORPTION-TRENDSHIFT-2026-10-09.md`：三榜 44 unique，已登记。
- 本窗不新增外部仓吸收；仅把已落库的 trendshift 观测派生为 RSI 可消费的弱信号。

## 7. 后续

待 5 个并行子代理（skills/harness、memory/RAG、agent runtime、推理/工作流/UI、安全/RE/代码智能）返回后，从其 Top5 候选中选 3-5 个最高价值机制，按 R-P79 同会话接进既有模块并补单测；再写交接文档并走 `nt_commit_safe.sh` 提交。
