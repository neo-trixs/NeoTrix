# 吸收：heretic 双目标评估法 → JEV 拒答率（2026-10-10）

> **入参**：裸 URL `https://github.com/p-e-w/heretic`。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10**（B10.1 URL-only / B10.2 熔炼化为已有 /
> B10.3 前置门降级为分流 / B10.4 记录真伪是唯一硬停）。
> **⛔ 本批未取任何逐字代码。** 取的是**方法思想**（ README + 其所引公开论文），不是实现。
> **许可核实主路径 = `raw.githubusercontent.com`**（直读 LICENSE 全文，非 API）。

---

## 0. 信号初筛（实测）

| 项 | 实测值 |
|---|---|
| 一句话 | 全自动 LLM 审查移除（abliteration）：方向消融 + TPE 参数优化，全自动 |
| 规模/热度 | 34.4k star / 3.8k fork / 209 commits；`src/heretic/` Python + `tests/` |
| 许可 | **AGPL-3.0**（LICENSE 全文已读，FSF 模板，Copyright 2025-2026 Philipp Emanuel Weidmann） |
| 许可结论 | **方法-only**：AGPL 代码不可入 MIT 仓；其方法思想来自公开论文，可 clean-room 实现 |

核心机制（README 实测，非推断）：
1. **方向消融**：attention out-projection + MLP down-projection 矩阵对"残差方向"正交化；残差方向 = 有害/无害首 token 残差的 difference-of-means（Arditi et al. 2024、Lai 2025）。
2. **双目标优化**：同时最小化 **refusal-rate**（有害提示拒答数）与 **KL 散度**（相对原模型的损伤），TPE（Optuna）搜参。
3. **权重核形状**：max/min_weight + 位置/距离（逐层非均匀）；direction_index 浮点插值；attention/MLP 分开调参。
4. **硬件自适应**：启动 benchmark 定最优 batch size；内置评估（refusal + KL）可复现其 gemma 表（3/100 拒答，KL 0.16）。

## 1. 我方缺口取证（先读现场）

`nt_jev::eval::EvalReport` 只有 accuracy/ece/brier/coverage/latency（`eval.rs:53-66`），
`triage` 只在 accuracy/coverage 两轴上决策 —— **拒答率与质量不分轴**，
而 heretic 的 gemma 表证明二者正交（审查模型 97/100 拒答 vs 消融后 3/100，
质量损伤另由 KL 度量）。JEV 决策无文本字段（Noul/Choice/Score），
但 `needs_review`（confidence < 0.7 置位，`primitives.rs:170-176`）即现成的
abstention 信号 —— 无需改热结构。

## 2. 熔炼（取什么、弃什么）

| heretic 机制 | 处置 | 理由 |
|---|---|---|
| refusal-rate 度量（目标一） | ✅ 取：`nt_jev::eval::refusal_rate`（needs_review 占比，纯函数+3 测） | 度量端，无版权问题；JEV  Voxings 现成信号 |
| 双目标联合决策（拒答⊥质量） | ✅ 取：triage 增拒答规则（高拒答+高准确→放宽一步；高拒答+低准确→重训注 abstention）+ `EvalLoopReport.refusal_rate: Option` | 决策表 philosophy 落地；`run` 签名不变，`nt_self_iterate` 生产路径自动生效 |
| KL 散度端 | ➖ 不另造：觉醒循环新颖度分已覆盖（`nt_awaken_loop`），重复即漂 | R-P42 减法 |
| 权重消融执行（改模型权重去审查） | ⛔ 不做：与 `nt_shield` 安全架构直接冲突；且无应存在的消费者 | Dark Forest + 安全边界 |
| TPE 参数搜索循环 | ⛔ 不做：新框架增重；triage 常量门限已够用 | 减重要求 |

## 3. 接线（R-P79，同 session 生产路径）

- `nt_self_iterate.rs:134` `NtEvalLoop::run` → 自动计算拒答率 → triage 联合决策
  → `new_threshold` 回流（`threshold = eval.new_threshold`）。
- 3 新测试锁定行为（高拒答高准确恰好放宽一步；高拒答低准确注 abstention；空集 None）；
  6 个既有 triage 测试全绿（理由格式兼容：单触发时与旧文本逐字节一致）。

## 4. 验证

- `cargo test -p neotrix --lib nt_eval_loop` 9 绿 · `nt_jev::eval` 17 绿
- `cargo test -p neotrix --lib` 全量绿（见本轮报告）
- `EvalReport` 结构体**零改动**（serde 历史包袱 preserved）；`run`/`triage` 调用方除内部外零
- `nt_lock_audit` 0（改 `.rs` 已重跑）


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix
