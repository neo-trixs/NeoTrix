# ABSORPTION-MULTIHARNESS-RL-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：HF Space 页＋FineEnvs 仓
> article.mdx 注册表＋training/why-multi-harness 两章全文（HF×Liquid AI，
> LFM2.5-2.6B，GRPO×4 harness）。研究内容 ⇒ **设计参考，不逐字**（数字为事实引用）。

## §0 信号

| 项 | 值 |
|---|---|
| harness 绑定分数 | 同权重异 harness 即异分（GLM-5.1 被 harness 搬 13pt，换模型仅 2.5–5；Opus 45.9 vs 55.4） |
| 过拟合三式 | format／context 结构／control flow；degraded（分降）vs catastrophic（格式全废） |
| 奖励 | 正确 1/0＋效率 bonus ≤0.1；全对组 17.5%/22.6% 唯 bonus 给对比；无 bonus 组调用 10→20 翻倍 |
| 对齐 | 训练 16k 上限 vs 评测 4k 截断 ⇒ 学到的习惯被腰斩（556/1000 格）；LFM 版两端对齐 4096 |
| 诚实 | 单种子＋观察性声明＋噪音线（1–2pt 为噪）；测试集选点自认 flatter；resume bug 重放旧任务（衰退起点前发生，不背锅） |
| SFT vs RL | RL 54.6 vs SFT 47.5/43.1；SFT 无效率项仍减调用；multi-SFT 伤 Mini-SWE（未解，如实挂起） |
| 捕获代理 | harness 与模型间的精确 token 记录（训练用）；Claude 改写历史致 8× 行 |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| 分数必带 harness 署名 | E4（`:8089` shipped flags 实测记录）＋bench 全表 | 强确认 · 零动作 |
| 效率须进目标（否则调用翻倍） | contract-budget 守卫（`41e81e563`）＋EVO 评估 | 强确认 · 零动作（其 bonus，我 nudge 上限＋预算；同源） |
| 训练/评测 cap 对齐 | E4 两端 ctx 131072 | 强确认 · 零动作（做对了，有凭据） |
| resume 重放旧任务 | SDB completion marker＋幂等 | 确认 · 零动作 |
| 单种子/噪音/自认 flatter | R-GRAN＋门记录时间戳 | 强确认 · 零动作 |
| 捕获代理记精确 token | eval_full PPL 原路 | 确认 · 方法论（精确记录优于日志推测） |
| 过拟合三式＋双失败形态 | 跨 harness 评测 | ledger-intake（触发＝第二 serving 栈出现时；现单栈不预建） |

## §2 接线

无（6 确认＋1 intake）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
