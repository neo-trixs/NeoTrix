# ABSORPTION-AI-MEMORY-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 零新建平行模块 · 未克隆。
> 取证：`akitaonrails/ai-memory`（9.5k★/671 fork/3,666 commits，MIT），
> README 全文＋`docs/ARCHITECTURE.md` 全文（1,493 行，raw 取证）。
> 许可 MIT ⇒ 设计可取；以下皆为己方表述，不逐字引用。

## §0 信号（只记录，不否决）

| 项 | 值 |
|---|---|
| 真源 | git 版 markdown wiki（`wiki/`）；SQLite 只是可重建的派生索引，无向量库维护负担 |
| 默认零 LLM | 捕获/检索/handoff 全零 API key 可跑；LLM 只做升级（consolidation 摘要、向量检索、dream） |
| 衰减 | 按层 TTL＋可调曲线；**使用减速衰减**（读/搜/链达即用，用得越多衰得越慢，1 分钟节流）；冷 episodic 可提取式压成耐久事实（路径/码/决策保留）而非删除；近似去重＋矛盾标记全零 LLM |
| 不可逆纪律 | supersede-not-delete＋`restore-page`；墓碑＋版链；purge 只带完整祖先；dream 永不删源＋recall 无回归证明（R2）锁死默认关闭 |
| 召回 | FTS5＋entity＋link-neighbor RRF＋可选向量；observation-evidence 流（会话投票）；authority 有界加权；belief-strength 默认 ranking-inert（权重 0.0，需 R2 开） |
| 交接 | typed claim-once handoff（owner＋恰一次认领＋compare-and-set）；新插入过期旧自动 baton；agent 间定向 claim-once 信箱 |
| 写入 | 单 SQLite writer actor＋只读读池；饱和回 429 不排无限队；幂等键＋at-least-once effect＋completion marker |
| 卫生 | lifecycle hook 捕获→typed 隐私边界脱敏→入库；per-repo 排除/allowlist；审计 log 全 mutation；purge 语义明示；写上限实测（~700/s）非拍脑袋 |
| 枚举封闭 | `ObservationKind` 闭集，未知坍缩为 `other` 不扩枚举；LLM 提示把仓文本当不可信数据 |

## §1 熔炼映射（Pattern | NeoTrix 节点 file:line | 判定）

| Pattern（出处） | NeoTrix 映射 | 判定 |
|---|---|---|
| 使用减速衰减（`σ·log(1+access)`＋节流＋全读路径加固） | `pruner.rs:32-40`（`log2(1+n)` 延 half-life，活消费）＋`curves.rs:9-31` 纯时间曲线 | **强确认＋收敛补强** · 本窗已加 `MAX_BOOSTED_ACCESS=255` 计数钳（mem0 生产证据；旧 10 以下用例零行为变化） |
| belief 默认 ranking-inert（0.0＋R2 门） | `SmartVectorScorer` 已调 4 信号融合（`nt_scoring.rs:295`） | 强确认 · 零动作（未校准项不进融合器——我方纪律与之同构） |
| markdown 真源＋派生索引可重建 | KB SQLite（单向；无“从 md 重建”故事）＋docs/sessions/handoff-*.md（人写交接） | ledger-intake（KB 导出/重建故事；触发＝耐久审计需要时） |
| claim-once typed 交接＋旧 baton 过期 | sessions 交接约定（文档级 `[ref#N]`＋归属纪律，无类型化认领） | ledger-intake（触发＝多 agent 回合出现生产者时；共享树归属污染是弱信号，非立案依据） |
| typed 脱敏边界＋per-repo 捕获规则 | `shield_core::redaction::redact_secrets`（`docker.rs:206` 日志边界调用） | 强确认 · 零动作 |
| R2 无回归证明锁默认＋dream 永不删源 | 新门 `--selftest` 活/死双夹具＋“报 PASS 却不可能失败先修裁判” | 强确认 · 零动作（方法论同构） |
| 单 writer＋读池＋429 背压＋幂等/completion marker | SDB 四件套（outbox＋state＋audit＋typed Reject） | 强确认 · 零动作 |
| 闭集枚举＋未知坍缩 | 方法论 homolog：`nt_rsi_trend.py:83-205` 停滞/背离 tripwire（advisory 告警规则；更正：非 “owner＋signal＋date” 类型化子系统，初版误作代码节点引用，特此纠正） | 确认 · 方法论 |
| 实测数字＋purge 语义明示＋审计全 mutation | NTS-F 系＋门记录带时间戳纪律 | 强确认 · 零动作 |

## §2 接线

- `nt_llama` 无关；本窗：`skill_registry.rs` D1 弃权门（t01 落地）＋
  `pruner.rs` 计数钳（t02 收敛）。
- 纠正记录：初版 §1 曾写“curves 无 access 项”——实为只读了 `curves.rs` 未读
  调用方 `pruner.rs`（R-GRAN-1 读函数体≠读调用点，再犯一次），特此书面纠正，
  不删原判。剩余 access 方向（全读路径加固/节流）仍为 intake，待生产者。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
