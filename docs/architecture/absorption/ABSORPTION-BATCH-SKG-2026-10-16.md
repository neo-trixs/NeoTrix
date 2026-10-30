# ABSORPTION-BATCH-SKG-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。3 源：SKILL.md 全文（anatomy／
> planning-with-files）＋graphify repo 页＋ARCHITECTURE.md 全文。
> 许可：anatomy MIT / graphify Apache-2.0＋MIT / planning-with-files MIT。
> 以下皆为己方表述。

## §0 信号

| 源 | 关键信号 |
|---|---|
| anatomy 13k★ | 物即解释（概念→机器）；零件表先于几何（Figure 40–80 件）；audit 归零（无穿透/端坐/深度序）；线端检查归零；4× 细查；Figure/Hero/Epic 三档＋工时预算；真值单模型驱动一切；craft 短规则 |
| graphify 127k★ | tree-sitter 本地确定性 AST；EXTRACTED/INFERRED/AMBIGUOUS 置信签；歧义名拒绝＋列候选（不猜）；增量重索引（hash 下限）；`security.py` 验证边界；**文档称每个符号必有测试导入（防文档漂移）**；schema_version；bench 诚实（LOCOMO 0.497 recall@10，0 LLM credits） |
| planning-with-files 27.5k★ | 3 文件（task_plan/findings/progress）＋逐 turn hook 重注；hash 宣誓（偏离拒注）；plan-doctor（专查静默失效）；gated 完成门（判制品不判 transcript）；host 三档（硬拦/跟进/仅通知，诚实降级）；并行写 guard（单调性 advisory）；nonce 分隔符＋诚实局限声明；ledger-summary（无自由文本，KV 稳定）；3-strike 错误协议；永不重复失败 |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| audit/线端归零＋三档工时预算 | lock 0＋变异 0＋门记录时间戳；结构改动双遍构建 | 强确认 · 零动作 |
| 真值单模型驱动＋物即解释 | provenance 链＋证据优先审查 | 确认 · 方法论 |
| EXTRACTED/INFERRED/AMBIGUOUS 三签＋歧义拒猜 | R-GRAN 取证粒度（存在≠整体断言）＋review 证据优先 | 强确认 · 零动作 |
| 文档符号必有测试导入（防漂） | `check-doc-drift` 门（十二门之一） | 强确认 · 零动作 |
| 增量重索引 hash 下限 | 去重键＋seen 集合 | 确认 · 零动作 |
| 验证边界 security.py | shield policy＋redaction | 确认 · 零动作 |
| 3 文件＋逐 turn 重注＋hash 宣誓 | docs/sessions/handoff＋`[ref#N]`约定 | 确认＋ledger-intake（交接完整性宣誓：触发＝多 agent 回合生产者出现；现阶段约定＋纪律已够，不预支机制） |
| plan-doctor（专查静默失效） | `check-hook-health` 门 | 强确认 · 零动作 |
| gated 完成门（判制品）＋host 诚实降级 | P0 selection veto（`c5b7fe3b4`：verdict 登记表＋fail-open）＋D7 递延 | 强确认 · 零动作（同源不同面：其门判任务完成，我门判模型准入） |
| 并行写 guard＋nonce 局限诚实声明 | 同文件不双窗＋`--only` 局限（AGENTS.md 实测） | 强确认 · 零动作 |
| ledger-summary（无自由文本） | 台账“判据＋指针，不存快照”（指针守恒） | 强确认 · 零动作 |
| 3-strike＋永不重复失败 | systematic-debugging＋L10 立论改写教训 | 确认 · 方法论 |

## §2 接线

无（12 确认＋1 ledger-intake；交接宣誓待多 agent 生产者）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
