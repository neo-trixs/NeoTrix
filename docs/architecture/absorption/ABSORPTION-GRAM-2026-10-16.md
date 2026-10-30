# ABSORPTION-GRAM-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：官仓 repo 页全文（4★/2 fork，
> MIT，单 commit）＋论文 abs 全文（2605.19376，v4 修订 2026-10-15，NeurIPS 2026，
> Baek/Jo/Kim/Ren/Bengio/Ahn；abs-only，前例 MIRA/RSI 同口径）。
> 许可：代码 MIT；论文 arXiv nonexclusive ⇒ **设计参考，不逐字**。以下为己方表述。

## §0 信号

| 项 | 值 |
|---|---|
| 框架 | 生成式递归推理：随机隐轨迹（多假设＋并行采样），深度＋轨迹双维 inference 缩放；条件 `p(y\|x)`＋无条件 `p(x)`；摊销变分训练 |
| 评测 | `eval_pass_k.sh`（采样数固定格 1/2/5/10/20/100/250/500/1000，结果落盘 checkpoint 目录） |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| 迭代隐态精化＋多轨迹并行 | `nt_self_iterate`＋对比求精（双候选合成） | 确认 · 方法论（其随机多轨，我确定性双候；合成纪律同源） |
| pass@k 固定采样格＋落盘 | E4 单样本筛查（`nt_e4_longctx.py`，n=1 明示） | 确认＋intake（pass@k 为 E4 升级形态：触发＝9B 默认动议时；现阶段 n=1 筛查已够，不预支） |
| 数据构建脚本化 | eval fixtures＋`--selftest` 合成夹具 | 确认 · 方法论 |

## §2 接线

无（3 确认；GPU 训练域无活落点）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
