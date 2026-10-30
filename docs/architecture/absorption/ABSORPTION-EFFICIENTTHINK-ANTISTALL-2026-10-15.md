# 吸收批次：EfficientThink 防空转（推理预算）— 2026-10-15

> 五段式：信号初筛 → 零克隆取源 → 熔炼成束 → **化为已有** → 落账。
> 本批结论：**方法思想可吸收、权重不下载；3 条子项全部 📋 intake/路线图，
> 零代码复制、零新增外部依赖。JEPA 能量作推理进度信号是用户点名方向，
> 但卡在与 OPF 同一个"训练路径"前置上，先记路线图、不立停机门。**

## 1. 来源核实（B10.4：记录真伪是唯一硬停）

| 项 | 核实 |
|---|---|
| 权重仓 | `nerkyor/Qwen3.8-27B-Coder390-…-GGUF-NInfer`（Q8_0 29,069,202,688 B ≈ 27.1 GiB；另有 Q2/Q3/Q4 LynnStyle、Q6_K；NInfer 引擎包） |
| 许可 | 卡面 `apache-2.0`（如下载，`raw` 核 LICENSE 为硬门，本次未下载故未触发） |
| teacher 名 | `Opus5.5 / GPT6Astra / Grok4.7 / DSV4Pro / K3` —— 卡面自述为"写金答/教轨迹/办训"，**无 raw 主路径可核实** ⇒ 记"未证实营销表述"，不作为采用依据 |
| 可采用部分 | 方法思想（早停问题定义、RLOO 奖励数、数据过滤规则）——思想不受表达版权辖制；**本批零代码复制** |
| 基座 | `Qwen/Qwen3.8-27B` 的 SFT+SimPO → K3 续 SFT → RLOO×2（与本仓 HauhauCS 系同代不同源） |

## 2. 熔炼成束（三机制，与权重无关）

- **M1 问题定义（空转）**：已有局部答案，仍以 `Wait / Actually` 重推同一推导，
  直到 94K 上下文写满且终答为空。同协议下 94K 截断 GPQA 4→1、LCB 13→3。
- **M2 奖励整形（RLOO，172 组 / 1376 轨迹 / 859 对 517 错 / 68 空答）**：
  短对(<24K) `+1.05` > 长对 `+1.0` > 短错 `-0.2` > 错 24–48K `-0.5` >
  错 ≥48K `-0.7` > 94K 有错答 `-0.9` > 空答 `-1.0`。
  **罚只落在错轨迹** —— 长对仍是正奖励，不压制必要长推理。
- **M3 数据过滤**：只留对错兼备组（全对组丢弃）；0/1 对组用 reviewed 短
  teacher 轨迹替换最短错轨迹。

## 3. ⭐ 化为已有（逐条比对本仓真实实现，非凭印象）

### I1 推理侧早停：本仓无等价物 → 📋 intake（无需训练，可做）

| 本仓现状（实测） | 缺口 |
|---|---|
| `nt_llama.rs::LlamaServerConfig.reasoning` 只有 `on/off` 总开关 | 无"答案已现 + 重推循环"检测 |
| `nt_http_engine.rs::stream_with_body` 逐 SSE 行只查取消旗（GAP-2 B1） | 不查语义空转签名 |
| 发射端无 `n_predict` 上限（2026-10-15 全链条审计） | 空转=无限输出的下限无守卫 |

**处置方向**：流式输出的纯规则检测 —— "终答已现 + `Wait/Actually` 重推签名" →
强制收束（停机或 nudge 一次）。M2 原则是红线：**只停"已答又重推"，
不停"未答长推"**（对应"罚只落错轨迹"）。
**验收**：签名检测正/反例单测 + 长推理误杀对照（正常长答不得触发）。
**2026-10-15 spike 实测否决，不建**（一次性探针，零 repo 改动，实验服务已回收）：
- Q1 生产模式（reasoning off，归纳证明，`max_tokens` 512）：883 字直接终答，
  `finish=length` 命中的是我设的 512 上限，Wait/Actually 标记 0，50 字复读窗 0
  ⇒ NLP 重推检测器在本模式下零触发机会，建了就是死代码。
- Q2b 对照（reasoning on，同题，`max_tokens` 2048）：thinking 5456 字标记仍 0，
  尾部向前推进（"proceed with the standard proof…Step 1"），final 空是因为
  thinking 吃光预算 —— 空终答形状虽像 EfficientThink 病，病因不同（预算尺寸，
  非重推循环），且生产模式根本不开 thinking。
- 结论：I1 原型（NLP 签名检测）❌拒。真风险在契约层（长文本无
  `set_turn_status` 工具调用），如需另开 intake，不属本批。

### I2 JEPA 能量作推理进度信号：映射成立，但卡训练前置 → 📋 路线图

| EfficientThink | NeoTrix 现有 |
|---|---|
| 重推空转 ≡ 无进展 | `nt_world_jepa.rs::FactoredPredictor::predict` 返回 `(预测, 能量)`，`confidence = 1/(1+energy)`（**未校准基线**）；`predictive_cortex.rs:13` 已消费该通路 |
| 长对仍正奖励（不压必要推理） | `train_step` 返回 `JEPA_NOT_WIRED`（`nt_world_jepa.rs:234`）——训练口未通 |

**裁决**：能量停滞（多步不降）≡ 无进展，这个映射在结构上成立；但在训练口径
决策前，能量阈值只能是启发式 —— **不可作停机门**（R-GRAN-3：自研判据首版
不得采信；"报 PASS 却结构上不可能失败"的反面就是"报停机却无校准"）。
此项与 `ABSORPTION-opf-local-model-2026-10-11.md §3①` 同一前置（主人已裁决
不引重型训练依赖），训练口径一到，能量门与 I1 规则门做"或"收束。
**验收**：待定（训练口径）。

### I3 长度感知评分进 eval：B1 依赖面 → 📋 intake（小脚本）

- 现状：`models/training/eval_full.py` 存在（`--model/--data/--n`）；B1 eval 台
  （`ABSORPTION-TASKLIST-2026-10-08.md §B1`）缺"长度×正确×空答"三维分。
- 处置：M2 奖励表化为**离线评分函数**（Python stdlib，无新依赖，符合
  `ADR-RUST-PYTHON-SEAM-2026-10-15` 语言分工）：短对加权、空答重罚，
  先只评分、不做训练。对 `ab_next_report` 的 8 样本先跑出分。
- 验收：`eval_full.py --length-aware` 对同一份输出产出稳定分列。
  2026-10-15 实测：`--selftest` 9 cells+4 boundaries PASS（/tmp 变异探针
  `-0.5→-0.4` 见红，门有效）；`--from-ab-report ab_next_report.md` 16 行全解析，
  full/next 均值同为 -0.467（各 6 已判分），ungraded 4/16（P1/P3 对，报告规则内
  判不出、如实未判）——与报告"对齐无退化"一致，只评分不改 verdict。

## 4. 落账产物

| 文件 | 动作 |
|---|---|
| 本文件 | **增** —— 批次记录（思想吸收，零权重、零代码复制） |
| `ABSORPTION-TASKLIST-2026-10-08.md §B4` | **增** —— intake 台账（三子项裁决与验收） |

**本批零新增外部依赖**（无下载、无新 crate、无 npm、无 PyTorch、无 MCP 注册）。
Q8_0 权重（27.1 GiB）已裁决出局（见 2026-10-15 评测：M5 物理装不下 +
GPQA 171 为全系最低），**不得以本批为由下载**。

## 5. 复核

```bash
rg -n 'JEPA_NOT_WIRED' neotrix-core/src/l2_perception/nt_world/nt_world_jepa.rs | head -5  # 训练口状态
rg -n 'reasoning|stream_with_body' crates/neotrix-neobot/src/nt_llama.rs crates/neotrix-neobot/src/nt_http_engine.rs | head -8  # I1 缺口两侧
ls -la models/training/eval_full.py  # I3 宿主存在
```

⚠️ 行号与计数仅本次取证用；长期引用请按符号名
（`FactoredPredictor::predict` / `stream_with_body` / `eval_full.py`）。


## 证据

- 落点：models/training/eval_full.py:1
- 落点：neotrix-core/src/l2_perception/nt_world/nt_world_jepa.rs:1
- 落点：crates/neotrix-neobot/src/nt_llama.rs:1
- 落点：crates/neotrix-neobot/src/nt_http_engine.rs:1
- 参考 https://github.com/neo-trixs/NeoTrix
