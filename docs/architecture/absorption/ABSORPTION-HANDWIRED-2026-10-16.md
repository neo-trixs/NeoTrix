# ABSORPTION-HANDWIRED-2026-10-16

> NTS-B10 URL-only 熔炼 · 化为已有 · 未克隆。取证：repo 页全文（1.2k★/87 fork，
> MIT，chenglou）。以下为己方表述。

## §0 信号

| 项 | 值 |
|---|---|
| 做法 | JS 控制流（if-else/循环/状态）手写成 matmul＋ReGLU 精确等价程序；权重手写不训练；全程可微 |
|  payoff | 双分支同算＋选择子挑一；极小原语集吃满 GPU 融合/稀疏优化；JSON 检索 demo 毫秒级过 10 万文档 |

## §1 熔炼映射

| Pattern | NeoTrix 节点 | 判定 |
|---|---|---|
| 双分支同算＋选择子挑一（精确合成） | self-iteration 对比求精（双候选→同条件探查→选择性合成，SKILL 已接线） | 确认 · 方法论（其精确版，我概率版；合成纪律同源） |
| 极小原语集＋手写权重（无训练） | ponytail Ladder（最小改动）＋门自证夹具 | 确认 · 方法论 |
| 确定性精确 vs 概率近似 | EVO/校准纪律（Brier/ECE 先行） | 确认 · 零动作（无执行运行时在我方，不引） |

## §2 接线

无（3 方法论确认；无活落点，不硬接）。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
