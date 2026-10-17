# Handoff — 晶核先试，减少第三方 LLM 非必要调用（2026-10-17）

## 用户目标

完善自身晶体智能，减少对第三方 LLM 的非必要调用。核心思路：晶核先基于本地记忆生成草案并打置信分；置信达标则直给，不发 LLM 请求；未达标或无草案才照常走 NtLlmAsk。

## 提交

`840119598`（1 文件，+175/-1）：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs`

## 改动要点

1. `NtCrystalSubtask` 新增 `local_draft: Option<String>`、`local_confidence: f64` —— 晶核本地草案及置信度。
2. `NtTaskLoopConfig` 新增 `local_draft_threshold: f64`（默认 0.6，与 NoulAnswer 可信阈值同量级；0.0=全部本地优先，1.0=全部调 LLM）。
3. `suggest()` 为 Solution/Theory/Episode/Star 命中生成本地草案，按 provenance 质量分（Jaccard×置信/质量）打分；兜底盲切草案 None、置信 0。
4. `dispatch()`（串行）和 `dispatch_parallel()`（并行）的 Reasoning 分支：草案置信 >= 阈值 → 直给，model=`crystal-memory`，零 LLM 调用；否则走 `llm.ask_stream`，行为与从前一致。
5. 可证伪性：测试 `test_local_draft_threshold_configurable`（阈值 1.0 仍调 LLM）即变异探针。

## 验证

- `nt_crystal_task_fusion`：31/0（新增 3 条 `test_local_draft_*`）
- 全量 lib：**13858/0**
- 生产代码零 `unwrap`/`expect`/`panic`（diff 中命中项全在测试 `.lock().unwrap()`）
- `nt_lock_audit.py`：0 可疑

## 还剩（有意不做 / 需输入）

| 事项 | 状态 |
|---|---|
| 多模型按 domain 智能路由 | 未做——需 model/route 配置表 |
| 记忆检索从关键词升级语义/倒排 | 未做——当前 Jaccard 遍历，规模上待优化 |
| 动态上下文预算（随模型窗口调整） | 未做——`max_prompt_chars: 12_000` 硬编码 |
| 并行版本的 `local_draft` 已覆盖 | 已做（`dispatch_parallel` 同逻辑） |

## 收工自查

- [x] 只动 `nt_crystal_task_fusion.rs` 单一文件（声明列表内）
- [x] 提交前 `find -mmin -10` 确认无他窗 WIP 纠缠
- [x] 变异探针仅在测试代码，已随提交落盘，不在工作树停留
- [x] 提交后 `git status` 零残留；`git log -S` 归属干净

## 交接章（新 AGENTS.md 第⑤条）

待 `nt_handoff_attest.py stamp` 留章。
