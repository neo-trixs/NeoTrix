# 吸收账：neocode→neobot 融合（评审熔断 `NtBreaker` 主执行面接线，2026-10-26）

> 入参：仓内既有吸收 `crates/nt-neocode-rules/src/nt_neocode_breaker.rs`（上游
> `qiz029/dscode` `docs/auto-review.md`，MIT，2026-10-16 熔炼：consecutive 三次
> deny 即取消本轮 agent run；每轮 20 普通评审，超限顺延）。
> 方法：把 neocode 侧已落地的纯规则 `NtBreaker` 接进 neobot 的审批面。
> 许可：MIT（上游 dscode）+ 本仓 `nt-neocode-rules` 既为内部叶子 crate。

## §0 问题（指针守恒，不存快照）

- 融合前：`neobot` 有审批 finding + 决议（`ledger` 的 `approval-finding` /
  `approval-decision` 两 purpose）、有 `nt_attention` 简报，但**没有任何一处**
  回答「这个会话的呈递是不是正在被反复否决」。
- 后果：人连拒同一会话的三条计划，系统只显示三条普通待批 —— 「等批」与
  「空转」分不开。继续每轮再呈一条只是烧 token。
- 对比例证：neocode 侧（`nt_crystal_dialogue.rs:579`）早已用 `NtBreaker`
  在轮出口做这件事 ⇒ 又是「同一判定只活在一边」。

## §1 熔炼（化为已有，NTS-B10）

| 对方机制 | 我方落点 | 判定 |
||---|---|---|
| consecutive 三次 deny 即跳闸 | `NtBreaker::observe(all_rejected)` 接进 `nt_attention::approval_breaker_items` | ✅ 接线（不重造计数器，复用既有叶子） |
| 任一批准清零 | 同处：`verdict != "allow_once"` ⇒ 喂 `true`，否则 `false` | ✅ 逐字对齐上游 |
| 计数单位 = 会话（不是 finding/全局） | `approval_finding_convo` 从 finding detail 取 `convo` 当桶键 | ✅ 本仓裁决（见 §3 取舍） |
| 有界回看窗口 | `WINDOW = TRIP_LIMIT * 4` 条最近决议 | ✅ 防「永久记过」（见 §3） |

## §2 落点（file:line 真源）

落点 1：`crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs:441` — 新增 `approval_decisions_recent(limit)`：按**到达序**（旧→新）读最近决议序列（finding_id + verdict）。
落点 2：`crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs:469` — 新增 `approval_finding_convo(finding_id)`：从 finding detail 的 JSON 取 `convo`（无/坏 ⇒ 空串）。
落点 3：`crates/neotrix-neobot/src/nt_attention.rs:196` — 新增 `approval_breaker_items(store)`：分桶 → 逐桶喂 `NtBreaker` → 达限出条目。
落点 4：`crates/neotrix-neobot/src/nt_attention.rs:146` — `brief()` 里 ② 与 ③ 之间调用它（接线自证：不是只写个没人调的函数）。
落点 5：`crates/neotrix-neobot/src/nt_attention.rs:4165` — 5 条新单测（含 2 条变异探针靶，见 §4）。

## §3 证据（evidence）

- 上游机制原文锚点：`crates/nt-neocode-rules/src/nt_neocode_breaker.rs:24` — `TRIP_LIMIT = 3`；`nt_neocode_breaker.rs:45` — `observe(all_rejected)`（拒+1 达限返真、批清零）。
- 上游既有消费者（同仓对比例证）：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs:579` — `NtBreaker::new()`；`:617` — `NtBreaker::resume(parked.breaker_streak)`。
- finding detail 的 `convo` 字段来源：`crates/neotrix-neobot/src/nt_agent.rs:1869` — Plan 收束写 `"convo": session`。
- 落点文件存在性：`crates/neotrix-neobot/src/nt_attention.rs:196` 与 `crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs:441`（均已写入）。
- 测试实证：`cargo test -p neotrix-neobot --lib` ⇒ **1553 passed, 0 failed, 1 ignored**（干净检出 `git worktree add --detach HEAD`，避开他窗 WIP）。
- 变异实证（新门先证明自己会失败）：见 §4，两条探针各见红一次。

## §4 变异实证（2026-10-12 立规：新门须证明会失败）

| 变异 | 结果 |
|---|---|
| 桶键 `convo` → `finding_id` | ❌ 红：`three_consecutive_denies_trip_breaker` + `breaker_item_reaches_the_brief` FAILED（每桶只 1 条 ⇒ 永不熔断） |
| 去掉「批准清零」（`all_rejected` 恒 `true`） | ❌ 红：`one_approval_resets_streak` FAILED |

两条都见红 ⇒ 判据是活的，不是「报 PASS 却结构上不可能失败」。

## §5 取舍（后人读）

1. **为什么按会话聚合而不是按 finding**：一个会话会反复产出计划（每轮一条）。
   人拒了计划 A 又拒了 B 又拒了 C，在**这个会话**里就是三连拒；但分属三个
   会话则是三个不同的人在批三件不同的事。用 finding 当键 ⇒ 每次都是 1
   （永不熔断，判据死掉）；用全局当键 ⇒ 把无关拒绝累加成假熔断。
2. **为什么不阻断**：与 doom-loop 同构（见
   `ABSORPTION-NEOBOT-NECODE-DOOM-LOOP-2026-10-26.md §5`）。熔断在简报里
   「举起」，不停任何正在跑的轮 —— 简报是提示面，不是执行门。上游
   dscode 的「取消本轮 run」发生在其轮出口，neobot 的对应面是 Plan 门
   finding，本就由人显式决定；这里只负责让人**看见**空转。
3. **为什么 SQL 只取序列、不做聚合**：熔断判据是状态机（任一批准即清零），
   不是计数。`COUNT(verdict='deny')` 会把「拒、批、拒」也数成 2 —— 而那
   不是连击。⇒ 取数归 SQL，裁决归纯函数（可单测、可变异）。
4. **为什么窗口是 `TRIP_LIMIT * 4`**：熔断问「**最近**几次是不是全拒」。
   取全历史会让很久以前的一次拒绝永远卡住连击计数（再也不清零）——
   那是把有界窗口退化成永久记过，与熔断本意相反。

## §6 串联依赖（后人读）

- 无阻断依赖：本接线不改任何执行路径，只往简报加一类条目。
- 若要升级成「可交互放行/真拦」，须先有审批人消费链路（同 G3 `Approval::Ask`）。
- `approval_finding_convo` 依赖 finding detail 里有 `convo` 字段；换 detail
  形状的发布方（若无该字段）⇒ 该 finding 不入桶（诚实降级，不猜会话）。
