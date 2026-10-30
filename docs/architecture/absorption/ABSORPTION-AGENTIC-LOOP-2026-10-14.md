# 吸收 agentic-loop 技术栈（帖子＋视频逻辑，2026-10-14，URL-only 熔炼）

> 输入为用户粘贴的帖子/视频梳理长文（主张 SansUi bsky 私有 API 式的外部引用
> 无法独立核验，按 NTS-B10.4：记录真伪是唯一硬停——外部量化声明
> 如"300+ agents""提升 90%"**不采信、不复述为事实**，只吸收可开码验证的机制形态）。

## 熔炼矩阵（Source｜Pattern｜NeoTrix 映射｜判定）

| # | Pattern（机制） | NeoTrix 映射节点 | 判定 |
|---|---|---|---|
| M1 | 四 Loop 类型（turn/goal/time/proactive） | `NtTaskLoop`＋`NtInnerLoop`（已有 turn/goal 语义） | 已有，time/proactive 无消费者需求，不建 |
| M2 | 原子循环 gather→act→verify→repeat | suggest→dispatch→fuse（已有） | 已有 |
| M3 | 验证优先＋独立 evaluator | JEV Noul 融合＋brier 校准（J3/J4 已有） | 已有 |
| M4 | 停止条件＋预算（turns/tokens/cost） | turns 有（rounds/subtasks/follow-ups）；tokens/cost loop 层缺 | **强化**：`max_reasoning_calls`（双路径执行）＋`estimate_run_tokens`（呈现），默认关闭零行为变更 |
| M5 | Skills 可进化载体 | `skill_evolution.rs`（bandit 晋升/降级/退役）＋NTS-G10 | 已有，不碰 |
| M6 | Jev 廉价类型化判断与生成分离 | `nt_jev`（Choice/Noul/RiskTier，三层共用 DTO） | 已有 |
| M7 | Self-improving（base→反馈→improver→PR） | 同 M5 ＋ experience-tree | 已有机制不同，实现层已覆盖 |
| M8 | Eval 刷新＋hillclimb（生产流量匹配） | `evals/` 基线（未开码核实刷新流程） | 未验证：不断言，留专项 |

## 接线证据（R-P79）

- `NtTaskLoopConfig.max_reasoning_calls: Option<usize>`（Copy 兼容，默认 None）；
  串行计数＋并行 drain 预截断，超限记 `failed(budget-deferred)`，Deterministic 不受影响。
- `estimate_run_tokens`（prompt 侧，CJK/4 口径复用 `nt_core_llm`，输出未知故文档声明为下界）。
- `ntcode --max-reasoning-calls N`（0＝不限）＋预算呈现行（`{done}/{cap}`，∞ 形态）。
- 测试 8 项（预算双路径＋默认不限＋计量确定值＋解析三态）；既有测试零改动（全走 `..Default::default()`）。

## 验证约束实录（本窗）

- 主树 `nt_approval` 半重构态致全树 check 红（22 错，他窗）→ 干净 worktree＋双文件叠加隔离验证；
  对照基线（HEAD 原生 4 个 neobot 错）证明零新增；`--no-run` 先行纪律已入清单。
- 加变体方案被否：`NtLoopStatus` 加成员会炸他窗 4 文件 match（dialogue/TUI/smelter 均 M/热），
  故执行走既有 `failed` 通道——约束即设计。
- `config` move 后读必现编译错（精读抓获），`Option<usize>` Copy 先拷。

## 证据

- 源：`docs/architecture/absorption/ABSORPTION-AGENTIC-LOOP-2026-10-14.md:7`（NTS-B10.4 URL-only 熔炼，外部量化声明不采信）
- 落点：`neotrix-core/src/l5_cognition/nt_jev/mod.rs:1`（Choice/Noul/RiskTier 三层共用 DTO，文件存在）
- 落点：`crates/neotrix-neobot/src/nt_channel_dispatch.rs:1`（dispatch loop 语义，文件存在）
- 参考 https://github.com/NeoTrix/neotrix 仓库 `neotrix-core/src/l5_cognition`
