# Handoff — 动态上下文预算 + 多模型域路由（2026-10-17）

## 用户目标

完善晶核自身智能，减少对第三方 LLM 的非必要调用。本轮做第三项：动态上下文预算 + 多模型按 domain 智能路由。

## 提交

`13299f45c`（3 文件，+266/-6）：

1. `neotrix-core/src/l1_action/nt_model_cli.rs`：
   - 新增 `context_window` / `input_ratio` 字段，`with_context_window(window, ratio)` 自动按
     `window * ratio` 计算 `max_prompt_chars`，预留输出空间，避免输入撑爆模型窗口
   - 新增 `prune_memories_to_budget(memories, budget_chars)`：按重要性分数剪枝记忆，
     总字符不超预算，保留原始相对顺序（空内容/负分直接丢弃）
   - 域路由：`ask_with_domain` / `ask_stream_with_domain` 按 `domain_models` 选模型，
     未命中落回全局 model，再落回 CLI 默认；`model_for_domain()` 供外部查询

2. `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs`：
   - `NtCrystalSubtask` 新增 `domain: String` 字段
   - `suggest()` 为 Solution/Theory/Episode 命中继承 `domain` 标签（Star/fallback 为空）
   - `dispatch` / 并行分发 调用 `ask_*_with_domain` 传入 `st.domain`

3. `.github/workflows/ci.yml`：
   - `handoff-attest` 门接进 CI（`python3 plugins/scripts/ops/nt_handoff_attest.py --selftest`）

## 验证

- `nt_model_cli`：**21/0**（新增 3 条 domain 路由 + 3 条 context budget/prune 测试）
- `nt_crystal_task_fusion`：**31/0**
- 全量 lib：**13880/0**
- 生产代码零 `unwrap`/`expect`/`panic`
- `nt_lock_audit.py`：0 可疑
- 元门 P1-P6：PASS（handoff-attest 已接 CI）

## 还剩

| 方向 | 状态 |
|---|---|
| 三项优化全部完成 | ✅ 晶核先试、记忆检索+jev路由、动态预算+域路由均已落地 |

## 收工自查

- [x] 只动声明列表内的 3 个文件
- [x] 提交前 `find -mmin -10` 确认无他窗 WIP 纠缠
- [x] 变更仅在生产代码 + 测试代码，无变异探针残留
- [x] 提交后 `git status` 零残留

## 交接章（新 AGENTS.md 第⑤条）

待 `nt_handoff_attest.py stamp` 留章。
