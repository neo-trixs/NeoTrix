# Handoff — 记忆检索升级 + jev 路由优化（2026-10-17）

## 用户目标

完善晶核自身智能，减少对第三方 LLM 的非必要调用。本轮做第二项：记忆检索升级 + jev 路由优化。

## 提交

`cc0f4406e`（1 文件，+16/-4）：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs`

## 改动要点（三层减少非必要模型调用）

1. **suggest() 检索剪枝**：`successes`/`theories`/`episodes` 三条记忆检索分支加 `is_disjoint` 预过滤——记忆关键词集与 goal 关键词集无交集的条目直接跳过，不再对全量记忆算 Jaccard。避免全量遍历，检索开销随命中稀疏度下降而降低。

2. **jev 路由优先**：`route_choice()` 接入 `local_draft`/`draft_confidence`（上一轮已加字段）。本地草案置信 >= `local_draft_threshold`（默认 0.6）时，JEV Choice 概率直接指向 `deterministic`（0.90），子任务走 Deterministic 直给，不抽签送给第三方 LLM。

3. **执行层直给**（上一轮已做，本轮配套）：`dispatch()`/`dispatch_parallel()` 在 Reasoning 分支再次检查草案置信，达标则直给，零 LLM 调用；未达标才走 `NtLlmAsk`。

三层叠加：检索只算相关记忆 → 路由优先本地高置信 → 执行再确认直给。

## 验证

- `nt_crystal_task_fusion`：31/0（含 3 条 `test_local_draft_*`，阈值变异已验：阈值 1.0 仍调 LLM）
- 全量 lib：**13861/0**（基线 13858，+3 新测试，无回归）
- 生产代码零 `unwrap`/`expect`/`panic`
- `nt_lock_audit.py`：0 可疑

## 还剩

| 方向 | 状态 |
|---|---|
| 多模型按 domain 智能路由 | 未做——需 model/route 配置表 |
| 动态上下文预算 | 未做——`max_prompt_chars: 12_000` 硬编码 |

## 收工自查

- [x] 只动 `nt_crystal_task_fusion.rs` 单一文件（声明列表内）
- [x] 提交前 `find -mmin -10` 确认无他窗 WIP 纠缠（本轮未触碰他窗文件；`production_logistics.rs` 编译错误系他窗 WIP，未碰）
- [x] 变更仅在生产代码 + 测试代码，无变异探针残留
- [x] 提交后 `git status` 零残留

## 交接章（新 AGENTS.md 第⑤条）

待 `nt_handoff_attest.py stamp` 留章。
