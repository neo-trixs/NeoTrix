# 吸收的 arXiv 论文（2026-09-28 实测存在）

> ⚠️ **arXiv API 当日被封**（对照测试：已知真实 ID `1706.03762` 同样返回空），
> 故标题/摘要取自 `arxiv.org/abs/` 页面。**这是环境限制，不是论文不存在。**

| arXiv ID | 标题 | 与 NeoTrix 的关系 |
|---|---|---|
| `2609.30199` | **ExplorationBench: Measuring AI Systems' Exploration in Verifiable Alien Worlds** | ⭐ **最有价值**。AlienCode(31 发现目标/70 任务) + AlienLogic(24/70)。**规则可执行 ⇒ 每个答案可精确校验；且与既有知识冲突 ⇒ 纯回忆无法解题** —— 正好解决「怎么证明能力真的学会了」。10 个系统评测：最强系统能获取并应用陌生规则，但**跨轨迹方差大，持续探索会停滞甚至逆转早期增益** |
| `2609.19644` | **ScientistTwo: Pioneering the Human Knowledge Frontier with Autonomous AI** | 全自主多 agent 科学发现框架：建 SOTA 基线 → 提假设 → 编排专职 agent → **闭环模拟同行评审反驳引擎** → 自动化消融。对 `l6_meta/evolution` 的「autoresearch 式循环 + 审稿门」有直接参考 |
| `2609.22175` | **Contrastive World Models** | 基于 Dreamer，用 Deep InfoMax 类下界**取代像素重建**目标 —— 状态表征保留「对未来可预测」的信息，**不重建视觉无关细节**。带干扰物/自然视频背景时显著优于 Dreamer。⇒ 对 `l5_cognition` 世界模型降噪有方法论价值 |
| `2606.19357` | **Physical Atari**（Robotroller + Atari Devbox） | 实体 RL 平台，<$1000 3D 打印件。关键结论：**学习与部署间小分布偏移就会显著降低策略性能** ⇒ 支撑「必须做 on-device 适应」。对 `crates/neotrix-game` 的 sim2real 有参考 |
| `2609.29098` | Evaluation-efficient quantum architecture search with ZX-calculus | ⚠️ **量子架构搜索，与 NeoTrix 无直接关系** —— 用户清单里混进的无关项，仅存档 |

## 可落地的两条

1. **E-1 证伪门可直接借 ExplorationBench 的思路**：让「能力真的学会了」变成可机器校验的
   —— 不是让 agent 自我声明（prime-agent 的 `RefinementEvent.outcome` 就是自由文本），
   而是**规则可执行 + 与既有知识冲突**，使纯回忆无法蒙对。
2. **持续探索会停滞甚至逆转** ⇒ `l6_meta/evolution` 的自进化循环必须有**棘轮**：
   变差即 `git reset`（`autoresearch` 的做法），且**负面结果也要提交入库**作为信号。

---

## 2026-10-18 追加：Terminal-RSI

| arXiv ID | 标题 | 与 NeoTrix 的关系 |
|---|---|---|
| `2610.22192` | **Terminal-RSI: Recursive Self-Improving Terminal Agents via Recursive Self-Rewrite and Policy-Refine** | ⭐ 演化面同构：严格成功=完整受保护验证器（拒绝自声明）；RSR 跨 harness 验证性改写；TB-GAE 回合边界信用分配；FDR→SPR 有界部分信用；「验证覆盖缺口」（fuzz 绿而原生路径缺失）= R-GRAN-3 同族。对账见 `ABSORPTION-BATCH-20-TRENDSHIFT-RSI-2026-10-18.md` §3（全数字 PROSE-ONLY） |

---

## 2026-10-19 追加：AuthorizationPairs（护栏授权评测）

| arXiv ID | 标题 | 与 NeoTrix 的关系 |
|---|---|---|
| `2610.16838` | **Same Operation, Different Permission: Evaluating Whether Guardrails Honor Authorization** | 固定操作只变授权证据的评测范式：恒允/恒禁评审必败；三元度量（correctness/usability/effect）+ 逐请求 gained/lost；「被挡≠被拒」（结构化评审 117–124/160 无可用决策）；变更验收三查（拦禁止/可用/保合法集）。对照 `nt_permission_profiles` / `governance/enforcement` / `nt_shield/guard` 链（方法论级候选，备忘 §8-3）。对账见 `ABSORPTION-USER-BATCH-11-2026-10-19.md` §4 |

---

## 2026-10-19 追加：技能攻击面画像（batch-12）

| arXiv ID | 标题 | 与 NeoTrix 的关系 |
|---|---|---|
| `2610.19264` | **Beyond Maliciousness: Static and Runtime Attack-Surface Profiling of Agent Skills** | 技能攻击面两阶段法：能力描述性（≠intent）/ 无偏采样引爆 / 运行时=下界 / 组合门（credential+egress 397 · lethal trifecta 628）/ 声明—事实对账（59% 低估；声明率≠准确率 88% vs 31%）。可迁移四模式备忘 §8-2（batch-12）。⚠️ COI：扫描器 Metano Labs 自建自评（无外部 ground truth）⇒ 比率为自证量。对账见 `ABSORPTION-USER-BATCH-12-2026-10-19.md` §2 |

