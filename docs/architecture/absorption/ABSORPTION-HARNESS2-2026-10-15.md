# ABSORPTION-HARNESS2-261014224-2026-10-15

> NTS-B10 URL-only 熔炼 · 化为已有 · 零新建平行模块。
> 取证：arXiv abs＋HTML 全文（§1–§6＋表1–3＋图5–9文字）。
> 许可：CC-BY-4.0 ⇒ **只取设计，不取逐字**（以下皆为己方表述）。
> 论文：Harness^2（Google Cloud AI Research 9 人），WorkBuddy-Bench／JobBench／LAB，
> 单步最高 +11.5／+4.5／+11.8pp，k=5 并行再 +3～6。

## §0 信号（只记录，不否决）

| 项 | 值 |
|---|---|
| 方法 | 双层递归：任务层 Propose-Probe-Compose（无 ground truth）＋改进层经验库 |
| 关键数据 | 消融：去 library −3.1／去 scoping −2.9／去 composition −1.6（WB）；无证据直接改 Code 73.4→63.2（变差） |
| 可迁移性 | JobBench 库迁 WorkBuddy +0.6～2.9；同模型自改（GLM-5 在 LAB +13.7） |

## §1 熔炼映射（Pattern | NeoTrix 节点 | 判定）

| Pattern（出处） | NeoTrix 映射 | 判定 |
|---|---|---|
| 8 文件挂载可编辑组件（§2.1） | CrystalPlugin 注册表（声明→登记→上报） | 强确认 · 零动作 |
| 对比求精三步＋step record ξ（§2.2.1） | NtEvalLoop triage＋NtSelfIterate 自适应 | 强化 → **本 session 接线**（对比求精节，见 §2 W-1） |
| invariant＋domain 双候选并探（§2.2.1） | heretic 双目标＋hook 事件域隔离 | 强化方向 · 未接线（维度不同构：其是候选分工，我是正交轴） |
| 并行 k 会话各持全池独立 compose（§2.2.2） | 子代理派发契约（C4 四字段＋落盘） | 强化方向 · 未接线（机制已有） |
| 无证据直接改必变差（§4） | NTS-A08＋spec-kit 不猜门 | 强确认 · 零动作 |
| 教训须有执行对比支撑，否则不入库（§2.3） | 落账诚实＋grounding 门 | 强确认 · 零动作 |
| EXPERIENCE.md＋按需索引（§2.3） | experience-tree（hub 索引＋分支按需加载） | 强确认 · 零动作 |
| 每任务从公共 H0 起步，不自动继承裁剪版（§2.3） | T1-3（异设计不归并）＋NtSelfIterate 单轮 fresh | 强确认 · 零动作 |
| 匿名交付物选择器，只返回现货不合成（§2.2.2） | NTS-F09（盲测＋换位平均） | 强确认 · 零动作 |
| 同模型自改有效，但评分仍要独立（§4＋表2） | NtSelfIterate（自改）vs `EvalJudge`（自评不可引用） | 强确认 · 零动作（两者分工恰为论文两类结论的对应） |
| #Steps 随分同报＋Pareto 成本线（§3–4） | NTS-F06＋NTS-E13（饱和停止三界） | 强确认 · 零动作 |
| 案例：不变式护栏（盘点输入＋溯源＋验证脚本重开文件） | hook-guard＋verify-geometry＋repair-loop | 强化方向 · 未接线（件已备齐，组合是执行态） |

## §2 本 session 接线（R-P79）

- **W-1（skill）对比求精 → `self-iteration-agent/SKILL.md`**：
  双候选（不变式＋领域）→ 同条件探查 → 选择性合成＋证据链记录；无对比不入库。
  消费者：skill 引擎每次迭代调用（已索引）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
