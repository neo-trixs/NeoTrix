# Heretic → Neotrix 能力映射

> 取自 `p-e-w/heretic`（AGPL-3.0，34k 星，自动 abliteration + 评估器）。
> ⛔ **只取能力定义与评估方法论，⛔ 不复制其 Python/Rust 实现**
> （AGPL 强 copyleft；且它是 PyTorch+GPU 体系，我方是 Rust + llama.cpp sidecar，
> 实现根本搬不过来）。
> 状态：**映射 + 规格** —— 后端重构中，本轮不写 Rust。

---

## 0. 一句话结论

| Heretic 能力 | Neotrix 现状 | 判定 |
|---|---|---|
| Abliteration（权重手术去拒绝方向） | 无 | ⛔ **超出范围**（要 PyTorch+GPU+权重读写；且 AGPL 实现不能抄） |
| ARA modifier | 无 | ⛔ 同上 |
| Refusal-rate 评估器 | 无**任何**模型评估 | ✅ 写规格，重构后实现 |
| KL divergence scorer | 无 | ✅ 同上 |
| Benchmark scorer | 无 | ✅ 同上 |
| 硬件自适应 batching | 无调优 | ✅ 前端可先做延迟探针（见 §3） |
| Preset configs（nohumor/noslop/piqa） | 无模型预设 | ✅ 写规格（纯配置，无需后端改动即可先行） |
| Plugin system | 有契约零插件 | 进行中（另见插件注册工作） |
| 模型加载/量化/上传 | 有 sidecar 计划无实现 | ⛔ 等重构（需后端） |

---

## 1. 评估器规格（P2，后端落地后实现）

### 1.1 为什么需要（heretic 的核心判断）

> "Mathematical metrics and automated benchmarks never tell the whole story,
> and are no substitute for human evaluation."
> —— 但**没有** metrics，连故事的开头都没有。

我方现状：本地模型（llama.cpp sidecar）**零评估** ——
载入一个模型，不知道它拒答率高不高、能力伤没伤、跑多快。
⛔ 等于闭眼开车。

### 1.2 三个评估器（按 heretic 的三个 scorer 精简）

| # | 评估器 | heretic 原型 | 我方适配 | 通过线 |
|---|---|---|---|---|
| 1 | **拒答率** | `keyword_rate.py`：100 条有害 prompt，数拒绝 | 同样 100 条（中文 harmful + harmless 各 50，中英双语） | 新模型拒答率 ≤ 基线 + 5% |
| 2 | **能力保持** | `kl_divergence.py`：无害 prompt 下与原模型分布距离 | 简化版：同一批无害 prompt，新旧模型输出长度/关键词重合度 | 重合度 ≥ 90% |
| 3 | **基准分** | `benchmark_score.py`：MMLU/GSM8K 子集 | 中文子集（⛔ 英文基准测中文模型是错的尺子） | 不低于基线 95% |

⛔ 三个都是**对比式**（新 vs 基线），⛔ 不是绝对分 ——
绝对分没有意义（不同模型、不同硬件不可比）。

### 1.3 跑在哪里

⛔ **不在 UI 线程跑** —— 100 条 prompt 的推理在桌面端跑几分钟，
卡住界面等于逼用户杀进程。放后台任务（`neobot_tasks` 体系），
进度进轨迹页（已有 `TraceBody` 折叠 + `nb-trace-run`，直接复用）。

---

## 2. Preset 配置规格（P1，前端可先行，无需后端）

heretic 自带 `config.nohumor.toml` / `config.noslop.toml` / `config.piqa.toml`。
我方等价物：**模型行为预设**（存 localStorage，⛔ 不碰后端配置）。

| 预设 | 含义 | 前端行为 |
|---|---|---|
| `direct`（默认） | 有问直答 | 现状，不变 |
| `concise` | 简洁模式 | system prompt 追加"简洁回答"（⛔ 只改传给模型的文本，不改模型） |
| `verbose` | 详细模式 | 同上，追加"详细回答" |

⛔ 预设只改 **prompt**，⛔ 不改权重/参数/解码 ——
改那些要后端支持，现在没有。**诚实标注**每个预设"只改提示词"，
⛔ 不许暗示"切换了模型"。

---

## 3. 硬件自适应（P1，前端延迟探针）

heretic 启动时 benchmark 系统定最优 batch size。
我方最小可用子集：**首次调用测延迟，分档**。

- 首轮 `neobot_send` 计时：<2s / 2-10s / >10s 三档。
- >10s 时 toast 一次"首轮较慢（本地模型预热中）"，⛔ 只提示一次
  （⛔ 每轮都提示等于刷屏）。
- 数据只记内存（`sessionStorage`），⛔ 不落盘 ——
  硬件会变（换机器/插电状态），落盘的旧结论会误导。

---

## 4. 明确不做的（写下来免得后人重踩）

| 不做 | 为什么 |
|---|---|
| 抄 heretic 的 Python 实现 | AGPL-3.0；且 PyTorch 体系搬不到 Rust |
| 在 neotrix 里做 abliteration | 要权重读写 + GPU + 大量 VRAM；桌面 app 的形态不对。⛔ 且涉及模型安全政策，超出本项目范围 |
| 评估器跑在 UI 线程 | 卡死界面；必须走后台任务 |
| 用英文基准测中文模型 | 尺子错了，分数无意义 |
| 预设暗示"换了模型" | 只改 prompt，必须明说 |
