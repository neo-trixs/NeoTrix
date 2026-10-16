# ABSORPTION-SCALEMAS-2026-10-15

> NTS-B10 URL-only 熔炼 · 化为已有 · 零新建平行模块。
> 取证：arXiv abs＋HTML 全文（§1–§5＋表1–3＋图4–11文字）。
> 许可：CC-BY-4.0 ⇒ **只取设计，不取逐字**（以下皆为己方表述）。
> 论文：ScaleMAS（Meta FAIR＋Harvard 10 人），4 任务×2 backbone，128 agents 可扩展，N−1 容错。

## §0 信号（只记录，不否决）

| 项 | 值 |
|---|---|
| 三问题 | 读负担随组增长；未知质量共享稀释；单点失败即崩 |
| 机制 | substrate 三操作（publish 带引用／search ≤k／visit 按址）＋引用权重＋衰减 |
| 关键数据 | 去引用权重 −19pp；128 agents 仍涨；单失败者≈健康组；跨域库迁移 +0.6～2.9 |

## §1 熔炼映射（Pattern | NeoTrix 节点 | 判定）

| Pattern（出处） | NeoTrix 映射 | 判定 |
|---|---|---|
| 有界读（top-k，读量与组规模解耦） | 上下文预算＋token caps（NTS-F03） | 强确认 · 零动作 |
| 引用权重＋衰减的质量信号（§2.3，`s+α(1−s)`，逐轮 `γ`） | `SmartVectorScorer` 关系信号（边数＋PageRank trust 0.85）＋`decay_forgetting` 保留 | 强确认 · 零动作（见 §2 专项核验） |
| append-only DAG＋不可变消息＋谱系可查 | 不可变审计台账（NTS-E03）＋provenance | 强确认 · 零动作 |
| 无角色＋异步＋成员可变（失败者只丢未完成部分） | 子代理自主＋durable checkpoint/resume | 强确认 · 零动作 |
| 证据链（传递引用）＋答案溯源 | provenance 链 | 强确认 · 零动作 |
| 作者/权重对读者隐藏（按内容不按来源判） | NTS-F09（盲测＋换位平均） | 强确认 · 零动作 |
| 对比审计基准（注入矛盾＋4 评委全票＋难度分级） | NTS-E09 对抗对子 | 强化方向 · 未接线（全票门需红队夹具面） |
| 跨域库迁移增益 | 吸收跨仓＋ROUTE_TABLE 11 域 | 强确认 · 零动作 |
| k 单调＋饱和行为 | NTS-E13 饱和停止 | 强确认 · 零动作 |

## §2 专项核验：use-count 是否真缺口（结论：否）

> 核查 `nt_scoring.rs:295 score_results`：4 信号融合＝语义＋时间＋置信＋关系
> （边数＋`trust_for_nodes(0.85, 50)` PageRank）。`access_count` 字段存在，
> 但仅用于 SQL 回退排序（`nt_pure_fns.rs:253`），未进融合器。
> 判定：**不加第 5 信号**。理由：关系信号已是引用权重的同构实现
> （链接质量非字面使用量）；加未校准项会稀释已调权重（T1-3 教训）。
> 使用量项记 intake，激活条件＝校准实验先行，而非代码先行。

## §3 接线

无（9 确认＋2 intake；最高价值候选经核验为已覆盖）。
