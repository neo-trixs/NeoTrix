# 裁决分析：`nt_crystal_core` 的层归属（L1→L5 跨层引用 18 处）

> 起因：`l1_facade_meta` / `nt_action_facade` 均显式标注 ⛔「L1 驱动认知引擎是**架构立场**，
> **须单独裁决**（是否该把 `nt_crystal_core` 重新分层？）」—— 本文档是该裁决的输入材料。
>
> **结论先行**：真实跨层引用面**只有 18 处**（不是 layer-map 记的 22，也不是机械统计的 234）。
> 争议核心 `crystal_loop_report` 实测**零调用点**。⇒ **这不是「L1 依赖 L5」的架构问题，
> 而是「一个未被调用的方法把依赖钉死了」+「两处真实调用各自成因不同」**。
>
> 测量台：`git worktree add --detach HEAD` 干净检出（R-GRAN-2：不量脏树）。
> 核实时间：**2026-10-09**（R-SCAN-3：门记录必须带核实时间戳）。

---

## 1. 先纠一个数：`live_consumers` 6 个里有 3 个已失效

`layer-map.json` 的 `live_consumers` 列了 6 个 L1 消费者。逐一回读代码（R-GRAN-1
读函数体≠读调用点）：

| 声称的消费者 | 实测 | 性质 |
|---|---|---|
| `nt_dialogue_tui.rs` | **0 处** `nt_crystal_core` | ❌ 与该模块无关 |
| `nt_stdin_human.rs` | 1 处，在 **`:32` 注释里** | ❌ 注释假阳性（SIM-27） |
| `nt_crystal_llm_bridge.rs` | 1 处，在 **`:32` 注释里**（记「原先直取…」的收敛史） | ❌ 注释假阳性 |
| `nt_free_pool.rs` | 1 处，在 **`:23` 注释里**（同上） | ❌ 注释假阳性 |
| `nt_tui_app.rs` | **13 处 / 5 个符号** | ✅ 真实 |
| `nt_core_task_dispatcher/nt_dispatcher_core.rs` | **3 处** | ✅ 真实（但见 §3） |

⇒ **真实跨层引用 = `nt_tui_app.rs` 13 处 + `nt_dispatcher_core.rs` 3 处 = 16 处**
（另 `bin/nt_train_export.rs` 5 处、`entry/` 3 处，但 **bin/entry 不占 L 层**，
按 AGENTS.md §6「`neobot` 独立 crate 不占 L 层故不进」同理，不计入层违规）。

⚠️ **3 处「注释假阳性」正是 AGENTS.md §4.2 已警告过的那类**：
`l0_substrate/nt_sampler.rs` 那条是注释假阳性、⛔ 勿「修」——**这里是同一现象的第二处**。

---

## 2. 争议核心：`crystal_loop_report` **零调用点**

`nt_dispatcher_core.rs:170` 定义：

```rust
pub fn crystal_loop_report(
    &self, goal: &str,
    core: &crate::l5_cognition::nt_crystal_core::CrystalCore,  // ← L1 直接持有 L5 具体类型
    model: &str,
) -> Result<...NtTaskLoopReport, TaskDispatchError>
```

全仓 `grep -rn 'crystal_loop_report' --include='*.rs'` **只有 2 处命中**：
1. 上面这处**定义**
2. `nt_crystal_llm_bridge.rs:7` 的**文档注释示例**（`//! dispatcher.crystal_loop_report(goal, &core, "gpt-4o")`）

⇒ **零个真实调用点**。依 AGENTS.md「**导出 ≠ 调用**，已错过 3 次」——
**`layer-map.json` 的 note 里「L1 调度器直接持有 L5 引擎 CrystalCore 作参数
（`nt_dispatcher_core.rs:173`），非接口可反转」这条论断，其论据是一个死方法。**

---

## 3. 两处真实调用，**成因不同，不能一起裁决**

### 3.1 `nt_dispatcher_core.rs` — 依赖由**一个死方法**钉死

3 处引用全在 `crystal_loop_report` 体内。删该方法 ⇒ 这 3 处跨层引用同时消失。

**风险评估**：它是 `pub`，但零调用 ⇒ 删除**不改变任何运行时行为**。
唯一影响是那行文档注释示例需一并删。
⛔ 但它可能是**给外部/未来调用方预留的 API** ⇒ 删前需确认无外部 crate 依赖
（`neotrix` 是 workspace 内的 lib crate，外部引用需查 `Cargo.toml` 的 `lib` 发布面）。

### 3.2 `nt_tui_app.rs` — **5 个符号全是契约类型，架构上可反转**

13 处引用只涉及 5 个符号：

```
NtLlmAsk  NtLlmReply  NtTaskFusionError  NtProgressSink  NtDemandKind
```

作者已在 `nt_action_facade.rs` 论证过前 3 个（+`NtDemand`/`NtDemandKind`/
`NtHumanChannel`/`NtHumanReply` 共 4 个）是**契约**而非实现，已合法转出。
**未转出的只有 2 个**：`NtProgressSink`、`NtTaskLoopConfig`（后者在 §3.1 那条死路径上）。

⇒ 而 `NtProgressSink` 是 **`nt_tui_app.rs` 自己实现的 trait**
（`:1121` `impl crate::l5_cognition::nt_crystal_core::NtProgressSink for RecSink`）
—— 即 **L1 在实现 L5 定义的 trait**。这是**真正的架构依赖**，不是机械去重。

---

## 4. 三个方案

| | 方案 | 动作 | 消除引用 | 风险 | 工作量 |
|---|---|---|---|---|---|
| **S1** | **删死方法** | 删 `crystal_loop_report` + 那行文档示例 | **3 处** | 低（零调用） | ~10 行 |
| **S2** | **trait 上移到 L1** | `NtProgressSink` 的定义搬到 L1，L5 反过来 `use` 它 | 13 处中的大部分 | 中：需确认 L5 内无反向依赖该 trait 的实现 | 需裁决 trait 归属 |
| **S3** | **不动，加豁免** | 现状已在 baseline（13 known）+ 本轮已加 `ALLOW` 豁免 | 0 | 无 | 0 |

**S3 已经是当前状态**（我上一轮 `9cb092c3` 加的 `ALLOW` 豁免正是为此）。

---

## 5. 建议：**先 S1，不做 S2**

**S1（删死方法）—— 建议执行**，理由：
1. 它消除的是**真实的架构违规**（L1 持 L5 具体类型作参数），而非债务搬家。
2. 零调用 ⇒ 行为不变，**可用 `cargo xl` 12,209 测试直接证伪/证实**。
3. 它同时让 §3.2 的问题**变得更清晰**：剥掉这 3 处后，`nt_tui_app.rs` 是**唯一**的
   跨层点，届时「`NtProgressSink` 该归谁」是一个**单一议题**，而不是混着两个。

**S2（trait 上移）—— ⛔ 暂不做**，理由：
- `NtProgressSink` 是**trait**，上移到 L1 意味着 **L5 反向依赖 L1**，
  **那会制造新的向上引用** —— 用解环手段制造新的环，方向性错误。
- 正确方向应是：trait 定义留在 L5，但 **L1 不实现它**（改为 L5 提供 sink 实现，
  L1 只传递闭包/callback）。这是**行为改动**，需设计讨论，不是本轮可决。

---

## 6. ⛔ 本文档**未执行**任何改动

理由（三条都成立）：
1. **S1 虽低风险，但是删 `pub` API** —— 属接口变更，须确认无外部消费者。
2. `neotrix-core` 有**他窗在途 WIP**（本轮实测 13 处脏文件，含
   `nt_dispatcher_core.rs` 同目录的 `capability_registry.rs`）。
3. 层归属裁决真源是 `layer-map.json`，本文档只是**输入**，裁决本身需人工签署。

⇒ **下一步建议**：确认 `crystal_loop_report` 无外部消费者后，我在独立 worktree
执行 S1 + 跑 `cargo xl`，再把结果回写 `layer-map.json` 的 `note`。

---

## 7. ⛔ 三条**未测/未核**声明（勿替本文下结论）

1. **未跑 `cargo xl`**：S1 的「零调用」来自 grep，**未用编译/测试证实**。
   grep 只支持「存在某符号」，不支持「无外部消费者」（R-GRAN-1）。
2. **未核实 `NtProgressSink` 的外部实现**：全仓只找到 1 处 impl（`nt_tui_app.rs:1121`），
   但**未查 `tests/` 之外的 feature 门控路径**（`--features ios-bridge` 等 8 个门）。
3. ~~`bin/nt_train_export.rs` 是否占 L 层~~ —— **已当场补验，见下节**（结论：不占）。

> 三条都属「文档断言 vs 实测」的缝。**接手者请先补第 1、2 条**，再据本文档动手。

### 第 3 条已当场补验（2026-10-09）

`layer-map.json` 的 `trees` 实测**只有 8 个 key**，全部是 `l*_*/子目录` 形态：

```
l5_cognition/nt_jev · l0_substrate/ffi · l6_meta/memory · l1_action/nt_capability_bridge
l0_substrate/proxy_daemon_wrapper · l1_action/nt_file_ability · l5_cognition/nt_crystal_core
l0_substrate/nt_core_event_bus
```

**无任何 `bin/` / `entry/` / `nt_train_export`** ⇒ 「bin/entry 不占 L 层」判断**成立**，
那 7 处不计入层违规。⇒ **第 3 条作废，剩 2 条待补。**

⛔ 仍需补的两条都是**编译/运行期事实**，grep 给不出：
- `crystal_loop_report` 的外部消费者（须 `cargo xl` + 查外部 crate 依赖面）
- 8 个 feature 门控路径下是否有 `NtProgressSink` 的其他实现

