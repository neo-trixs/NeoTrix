# ADR：统一实施方法 —— 从底层算法逻辑判定合/分（2026-10-10）

> 地位：本轮 20+ 组"重复"候选的裁决方法论。以第一性原理从代码逻辑出发，
> 回答唯一问题：**这两处相同/相似的东西，是同一个东西吗？**
> 答错的代价是双向的：该合的没合（结构税）与不该合的合了（行为漂移/漏洞），
> 后者更贵 —— 故本方法**偏向不合**，合需举证。

## 第一定律：名同 ≠ 同构（先证伪，再谈合并）

同名/同形只是**候选信号**，判据是三处实读（定义点、构造点、消费点，
file:line）。本轮实证：`MemoryTier`×4 变体各异、`DistillationResult`×4
分属 wire/测试/实现、`CrtTimeScale` 仅一处被构造 —— **20+ 候选中真重复
只有 3 组**（types skill 簇、gateway context_mgmt、CrtTimeScale 副本）。
其余全是异体，合并即制造 bug。

## 第二定律：信托分离不可合（安全是结构属性）

三条任务循环（ntcode 晶体闭环 / serve 手序列 / dialog 本地轮）不是
"三个实现"，是**三个信任级**（键盘前用户 / 持 token 远端 / 会话 owner）。
合并执行器 = 让低信任调用方拿到高信任能力 = 越权漏洞。
可统一的只有**数据契约**（已做到：`TraceRow`/`AgentRunResult` 线序锁定
+ roundtrip 测试），不是执行器。

## 第三定律：数值契约不同不合（精度是语义）

echo（f32 回放）/ factored（f64 能量）/ MLP（dropout 方差）三预测器，
调用点各取所需方法（latent/uncertainty/confidence）。强行同构必改
活路数值，而现有测试覆盖不到数值正确性。
统一做到**接口对齐**为止（factored 已补齐三法，与 echo 同形），
活路迁移逐处另行评审（需人看 prompt/置信迹线影响）。

## 第四定律：无消费者不建（R-P79 是统一的刹车）

`TaskTrace` 自研后发现 neobot 已有等价契约＋测试 —— **删自研，用既有**。
任何"为统一而建"的新类型，必须指名首个生产消费者，否则就是平行冗余。

## 第五定律：测试 fixture 引用是保留理由

`s/registry` 系（l5 Capability*）仅被活测试作 fixture 消费 ——
删则丢覆盖。删除判据是"零生产引用**且**零活测试 fixture 引用"，
两者缺一即保留（记台账，不删）。

## 执行序（contract → interface → implementation）

1. 先统一线序/DTO（零行为变更，测试锁定）。
2. 再对齐接口形状（方法集相同，实现各异）。
3. 最后才动实现迁移（逐处，需人审行为影响）。
4. 每步：编译器 + 全量测试 + 新针测试；门（lock/layer/自家）全绿。
5. 立字：合了为什么合，没合为什么没合（本文件＋代码头注＋台账）。

## 本轮裁决总表（证据备查）

| 对 | 裁决 | 依据 |
|---|---|---|
| agent 契约 TraceRow | 复用 neobot（删自研） | roundtrip 测试已存在 |
| 三执行器文本层（分词/截断） | **已合**：`nt_text_util`（recall_tokens/truncate_chars），serve+fusion 委托 | serve 31+49/bin 测试、fusion 15 测试绿；exp_concept（GHRR 向量键）/shanhai（无省略号）有理由不合 |
| skill 双注册表解析器 | **已合**：`nt_skill_frontmatter`（types），gateway 重导出、core 委托 | 三端测试绿（types 3 / gateway 31 / skill_loader 31）；查询语义（触发匹配 vs 扫描激活）与目录划分保留 |
| 预测器活路迁移 | **已合**：cortex 经 `with_factored` 切 factored + `JepaWorldModel::predict_with_confidence` 按 dim 接通 | jepa 10 / cortex 20 全绿；2 表征测试 pin before/after；sense MLP 路（`sense/predictor.rs`，可训练 `update`）确认为真实现，永久移出候选（P1 销项 2026-10-10） |
| 双表注册表（platform/provider） | **已合**：`nt_registry::PairRegistry`，两处迁入、领域方法保留 | provider 16 / platform 22 测试绿；data_pipeline 同名异体加陷阱注、不合 |
| 20+ 其余窄表 | 不动 | 逐个领域验证/聚合语义，无跨消费 |
| MemoryTier×4 | 不合，四处代码加防误合注（已落地） | 两梯顶层矛盾（L1 Procedural顶/promote链 vs L5 Semantic顶/priority3+ttl0永生）；两侧皆活路（entry brain/daemon vs SelfIteratingBrain）、阶梯各有测试pin住；持久边界tier列只写不筛、全仓零转换点；L4两梯模块内自闭。强合=改活路记忆保留语义，需产品裁决，非重构可定 |
| TradeCapabilityRegistry 系 | 瘦身留市场三件套 | L5/neobot 在用其余 |
| 虚标 c5 secure_discovery | deprecated | 符号从未存在 |

## 2026-10-10 追记：五项"不合"的最终处置

用户复议后逐项重取证，能合的三项已合（上表**已合**行）。
剩下两项（其余窄表、MemoryTier×4）不是拖延，是取证后的**不合裁决**，
收据在表内。方法论不变：合需举证，举证=调用点+消费者+测试三处实读。
