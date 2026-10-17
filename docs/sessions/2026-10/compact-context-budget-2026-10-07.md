# compact-context-budget 调研报告（2026-10-07）

前置：`docs/sessions/OPEN-DEFECTS.md` #6/#7。只读调研，未改生产代码、未 commit。

## 1. core / neobot 两侧现状核实

### 1.1 `maybe_compact_context`（#6）

- OPEN-DEFECTS 写「只有测试调用」**已部分过时**：core 生产代码
  `nt_loop_core.rs:25,75,206` 三处确实调用它；测试调用在
  `nt_loop_tests.rs:527,555`。
- 但「未接生产」的深层结论仍成立：
  - 触发门槛是 `estimate_messages_tokens >= 0.9 * context_token_budget`
    （`nt_loop_step.rs:500`，默认预算 `nt_loop_handle.rs:31` = 24_000）
    且可压缩条数 `>= COMPACTION_MIN_MESSAGES` ⇒ 绝大多数会话不触发。
  - 一旦触发，它在 `nt_loop_step.rs:550` 多发起一次 LLM 摘要调用，
    **该调用不经过任何记账点**（见 §2）⇒ 接上即「悄悄加钱」，#6 核心担忧成立。
  - 消费者面：`HiveAgentLoop`（`nt_io_hive_agent_loop.rs`）本仓仅声明未实例化；
    `E8AgentLoop` 是独立实现。即压缩路径的实际生产面近乎空。

### 1.2 `distill_output`（#7）

- **core 侧死循环属实（实证）**。`nt_loop_step.rs:153-161`：

  ```rust
  while estimate_tokens(&clipped) > max_tokens && clipped.len() > 8 {
      let cut = (clipped.len() as f64 * 0.7).max(1.0) as usize;
      clipped.truncate(keep);
      clipped.push_str("\n…[truncated]…");   // 每轮追加 ~18 字节
  }
  ```

  当 `clipped.len()` 小于约 60 字节时，砍掉的 30% 小于追加标记 ⇒
  **长度不降反升** ⇒ 存在不动点；若此时仍超 `max_tokens`（预算极小），
  `while` 永不退出，循环后的兜底分支 `nt_loop_step.rs:162-165` 不可达。
- **neobot 侧已修（`8196dd10`）**：`crates/neotrix-neobot/src/nt_output_distill.rs:198-230`
  换成 `TAIL_MARK` + `guard` 步数上限 + 字节/ token 双判据，不动点已消除；
  `nt_agent.rs:2146` 的 `truncate_output` 统一走它（errors-first 蒸馏）。
- **缺口**：core 这份是他窗未同步改的副本 ⇒ 最小修复 = 把 neobot 已验证
  的那段算法（含 guard 循环）回灌到 `nt_loop_step.rs:150-169`。

## 2. 接入 `nt_cost` 预算的可行性

### 2.1 LLM 调用在哪记账

| 侧 | 记账点 | 形态 |
|---|---|---|
| neobot | `nt_agent.rs:758-789`：每次 turn 后 `CostPolicy::from_env()` + `cost_for` → `store.record_ledger(LedgerEntry{purpose:"agent-turn", ...})` | sqlite 账本 |
| neobot | `nt_cost.rs`：`CostPolicy` / `cost_for` / `UsageLedger`，env 覆盖 > 官方价目 > 引擎成本 > 0 | 计价+账本 |
| core | `l6_meta/nt_cost_tracker.rs::COST_TRACKER`（全局，`set_max_budget_usd` 在 `main.rs:912,957` 设置） | 预算闸 |
| core | `nt_core_telemetry.rs:891` `global_provider_usage_ledger().record_provider_usage(...)` 在 `gateway/execution.rs:409` 调用 | **只记活动量，注明禁止用于计费** |
| core | `COST_TRACKER.record_agent_cost` | **定义有，生产无调用点**（仅测试） |

### 2.2 压缩一次 LLM 调用的成本如何折入

- core 侧 `maybe_compact_context` 的摘要调用响应 `LlmResponse` 带
  `usage: Usage{prompt_tokens, completion_tokens,...}`（`nt_io_llm` 经
  `nt_core_llm` re-export，`llm_types.rs:109`）⇒ 记账原材料现成。
- 折入路径（二选一，建议 A）：
  - **A. core 内自闭环**：摘要调用成功后直接
    `COST_TRACKER.lock().record_agent_cost(agent_id, cost, in, out, 1)`，
    cost 用与 neobot 同口径的 `cost_for(CostPolicy::from_env(), model, in, out)`
    （可把 `nt_cost` 的纯函数表上移到 `neotrix-types` 或 core 侧等价小函数，
    避免 neobot→core 反向依赖）。预算闸天然生效：超 `max_budget_usd` 时先
    `BudgetAction` 判定，超支则跳过压缩回退纯驱逐。
  - **B. 复用 telemetry 账本**：把摘要调用也过 `record_provider_usage`——
    但它的注释明确「禁止用于计费/开票」，**只作为观测，不作预算闸**。
- 结论：**可行，且必须用 A**；缺的是「压缩调用也记账 + 预算硬闸」这一根线，
  其余零件（Usage、CostPolicy 口径、COST_TRACKER、BudgetAction）都在。

## 3. 接入后测试矩阵

| 预算档 | 触发条件 | 期望行为 |
|---|---|---|
| 超出 | `COST_TRACKER` 已用 ≥ `max_budget_usd`，或压缩调用预估成本使总额超支 | **跳过压缩**，静默回退 `trim_history` 纯驱逐；记一条 `budget-skip` 审计（不新增 LLM 调用）；本轮正常产出 |
| 刚好 | 压缩后预估恰好达到预算边界（`cost_used + est_cost ≈ max`） | 执行压缩并记账；下一轮 turn 开始前预算闸拒绝新 LLM 调用（或要求人工确认）；压缩摘要正常写入（单条 Assistant 消息替换旧块） |
| 富余 | 预算剩余 ≥ 压缩调用预估成本 × 安全系数（建议 ≥2×） | 执行压缩+记账；摘要消息替换旧块；`distilled == summary` 非空才替换，失败回退驱逐；断言记账行 `purpose="compaction"` 存在且 token 数与响应一致 |

配套用例：
- 预算=0 关闭（`context_token_budget==0` 或 `max_budget_usd=None`）⇒ 不压缩不记账（向后兼容）。
- 摘要调用 `Err` ⇒ 静默回退驱逐，**不记账、不 panic**。
- `distill_output` 回灌 neobot 修复后：`max_tokens` 极小（如 8）时
  1 秒内返回省略标记而非死循环（回归测试，neobot 侧已有等价用例可搬）。

## 4. 最小接入 PR 草案

### 4.1 改动文件清单

| 文件 | 改动 |
|---|---|
| `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_step.rs` | ① 把 `distill_output` 兜底循环替换为 neobot `8196dd10` 同款（guard 上限 + 双判据）；② `maybe_compact_context` 摘要调用成功后 `COST_TRACKER.record_agent_cost(...)`，调用前按 `CostPolicy` 预估成本做预算闸，超支则跳过 |
| `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/nt_loop_types.rs` | `AgentLoop` 增 `cost_agent_id: String`（缺省 "agent-loop"）字段供记账 |
| `neotrix-core/src/l6_meta/nt_cost_tracker.rs` | 如现有 `record_agent_cost` 需「unknown agent 注册即记」语义，则补自动注册；否则零改 |
| `crates/neotrix-neobot/src/nt_cost.rs` →（视依赖方向）`crates/neotrix-types/src/` | 仅在 core 无法直接依赖 neobot 时，把 `CostPolicy/cost_for/price_for` 纯函数上移到 `neotrix-types` 并双侧 re-export；否则 core 侧新增等价小函数，禁止 neobot 反向依赖 core |
| `neotrix-core/.../nt_loop_tests.rs` | 新增 §3 三档预算用例 + `distill_output` 死循环回归用例 |
| `docs/sessions/OPEN-DEFECTS.md` | #6 描述更新为「已部分接生产（nt_loop_core）但缺记账/预算闸」；#7 标记已修 |

### 4.2 验收标准

1. `cargo xl`（`cargo test -p neotrix --lib`）全绿，含新增矩阵用例。
2. `cargo check --all-targets -p neotrix` 无新增 warning。
3. `distill_output(content, 8)` 有界返回（加测试计时/步数 guard），不再可能死循环。
4. 压缩触发时账本出现 `purpose="compaction"`（或 `COST_TRACKER` 对应 agent 累加）且
   token/cost 与 provider 响应一致；预算超出时**零**新增 LLM 调用。
5. `nt_lock_audit.py neotrix-core/src` 仍 0 条；`check-feature-gates.sh --quick` rc=0。
6. 未改生产行为兜底：`context_token_budget==0` 且 `max_budget_usd=None` 时，
   与改动前逐行为一致（除死循环修复）。

---

需主人拍板的点：① 预算档的「安全系数」与「超支是否硬拒」取 2×+拒绝 还是更保守；② `CostPolicy` 上移到 `neotrix-types` 还是 core 本地复刻（涉及依赖方向裁决）；③ #6 是否顺手把 `HiveAgentLoop` 的接线一并补上，还是保持最小 PR 只修记账+死循环。

## 拍板（2026-10-08，按长期演化最优解裁决）

- **预算闸：超支降级**（退化为截断/本地摘要），不硬拒——agent 可用性优先，同时 `degraded` 记 ledger。
- **`CostPolicy` 上移 `neotrix-types`**（core 与 neobot 单一真源）。
- **`HiveAgentLoop` 接线并入本 PR**（长期一致，否则死代码两张皮）。

## HiveAgentLoop 所有权拍板（2026-10-08 续）

- **裁决**：`HiveRouter` 的所有权归**调用方**（CLI/desktop 入口显式注入），neobot/core 默认不装 HiveAgentLoop；从而核心仍然是 local-first 零网络/零强依赖，需要 Hive 协同时由 manifest 显式 `HiveAgentLoop::new(inner, agent_id, router)` 包装。
- 结果：`maybe_compact_context` 接线、摘要记账已经落地；`HiveAgentLoop` 改为「可选显式装 deerl」。N3 勾掉。
