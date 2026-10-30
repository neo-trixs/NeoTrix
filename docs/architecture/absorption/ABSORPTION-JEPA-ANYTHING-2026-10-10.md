# 吸收：JEPA-Anything OPF → 因子化预测基线（2026-10-10）

> **入参**：裸 URL `https://github.com/Gen-Verse/JEPA-Anything`。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10**（B10.1 URL-only / B10.2 熔炼化为已有 /
> B10.3 前置门降级为分流 / B10.4 记录真伪是唯一硬停）。
> **⛔ 本批未取任何逐字代码。** 取的是 README + 论文级方法思想（OPF 结构），不是实现。
> **许可核实**：Apache-2.0（仓库页 footer 标注；即使允许复用仍坚持零克隆 clean-room）。

---

## 0. 信号初筛（实测）

| 项 | 实测值 |
|---|---|
| 一句话 | 跨域预测世界模型：JEPA + Orthogonal Predictive Factorization |
| 规模 | 294 star；`jepa-anything-core/` + skill + recipes + 论文 arXiv:2609.20800 |
| 核心机制 | latent 世界状态 → **正交互补因子** → 各自预测通路 → 重组供下游 readout/rollout；域适配器共享预测核；任务设计先验证后生成；artifact manifest |

## 1. 我方缺口取证（先读现场，三个 JEPA 居所）

| 居所 | 现状（读码） | 判定 |
|---|---|---|
| `nt_world_jepa.rs` `JepaWorldModel` | 全方法 `Err("not wired")` 桩 | 诚实但生产路径（daemon `WorldModelV2` 4 处构造）恒走降级零值 |
| `nt_world_jepa.rs` `JepaPredictor` | echo 基线（ deterministic，可跑） | 可用但单体无因子结构 |
| `sense/` 全套（MLP predictor / V2 / RGM / TD / ViT / masking / loss） | 真实现但 JEPA 子集零外部引用 | **孵化中，不删**（daemon 桩的集成目标）；本轮只记录 |
| `WorldModelV2::new(8, 64)` | `_input_dim` 被忽略，jepa 恒未配置 | 接线点（唯一构造位改一处即全 daemon 生效） |

关键诚实账：降级零值**伪装完美均衡**（energy 恒 0），比标注基线更误导 —— 这是接线的正当性。

## 2. 熔炼（取什么、弃什么）

| JEPA-Anything 机制 | 处置 | 理由 |
|---|---|---|
| OPF 因子结构（正交因子+独立通路+重组） | ✅ 取：`FactoredPredictor`（不交坐标划分实例化正交；每因子仿射+tanh；拼接重组；因子级激活能量）+ 5 单测 | 纯数学结构，无训练依赖；确定性（下标纯函数权重，无随机源）；panic-free（全 get 兜底） |
| 域适配器共享核 | ➖ 理念对齐已有 facade/插件架构，不另写代码 | R-P42 |
| 先验证后生成契约 | ➖ 已有 fail-closed 门体系覆盖，不另造 | R-P42 |
| artifact manifest | ➖ crystal 快照已有代际轮转+演练；manifest 待真实需求 | 不预建 |
| 训练循环/学习权重/MoE 多模态细节 | ⛔ 不做：需 GPU 训练 infra；基线处处标注可替换位 | 减重要求 |

## 3. 接线（R-P79，同 session 生产路径）

- `JepaWorldModel::with_factored(d, k)` 新增；`new()` 保持 dim-0 `Err`（历史行为 preserved）。
- `WorldModelV2::new` 改用 `with_factored(input_dim, 4)`（此前忽略入参）——
  daemon 4 处构造位**零改动**自动生效；`predict_all`/`run_prediction_cycle`
  由降级零值转为基线计算值；既有测试（非负/有限/不 panic）全过。
- `encode` 坍缩诚实声明（无训练编码器时 ≡ 因子投影）；anomaly/train/confidence 保持 `Err`（下一步，非本轮）。

## 4. 验证

- 新 5 单测绿（划分覆盖/确定性/能量语义/未配置 Err/有配置计算值）
- `nt_world_model_v2` 4 旧测绿 · 全量 lib 绿 · lock 0
- sense/ JEPA 孵化栈一律未碰（记入 `_unrooted` 台账"孵化中勿删"）


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
