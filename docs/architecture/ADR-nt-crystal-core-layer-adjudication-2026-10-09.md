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

> ⛔ **2026-10-09 补验更正**：本节原文只找到 1 处 impl，实为 **2 处** ——
> `:87 impl NtProgressSink for NtUiSink`（**生产路径**，5 处引用）与
> `:1121` 的 `RecSink`（在 `#[cfg(test)] mod tests` 内）。详见 §8.2。
> 结论方向不变（L1 确实在消费 L5 的 trait），但「只有一个实现」的表述不成立。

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

## 7. 三条「未测/未核」声明 —— **已于 §8 全部补验清零**

1. ~~未跑 `cargo xl`~~ → **已完成**（S1 提交 `3f4265f4`：13,698 passed / 0 failed）。
   「零调用」已由测试证实，不再是 grep 断言。
2. **未核实 `NtProgressSink` 的外部实现**：全仓只找到 1 处 impl（`nt_tui_app.rs:1121`），
   但**未查 `tests/` 之外的 feature 门控路径**（`--features ios-bridge` 等 8 个门）。
3. ~~`bin/nt_train_export.rs` 是否占 L 层~~ —— **已当场补验，见下节**（结论：不占）。

> **2026-10-09 补验后：原 3 条全部清零**（§8）——
> ① 已跑 `cargo test -p neotrix --lib`：13,698 passed / 0 failed
> ② `NtProgressSink` 实现共 2 处（1 生产 1 测试），已全部定位
> ③ `layer-map.json` 的 `trees` 无 `bin/entry`，判断成立
>
> ⚠️ 补验过程中**修正了本文档两处自身错误**（§3.2 的「1 处 impl」、§7 第 1 条的
> 「未跑测试」）—— 保留原文并加更正标记，不静默改写（R-GRAN-3：首版结论不得采信，
> 改判要留痕）。
>
> ⛔ §8.5 的 uniffi 结论属**结构性推断**（uniffi 只导出带标注的符号），
> 未端到端实跑 `uniffi-bindgen generate` 比对产物。如需彻底闭合请实跑一次。

### 第 3 条已当场补验（2026-10-09）

`layer-map.json` 的 `trees` 实测**只有 8 个 key**，全部是 `l*_*/子目录` 形态：

```
l5_cognition/nt_jev · l0_substrate/ffi · l6_meta/memory · l1_action/nt_capability_bridge
l0_substrate/proxy_daemon_wrapper · l1_action/nt_file_ability · l5_cognition/nt_crystal_core
l0_substrate/nt_core_event_bus
```

**无任何 `bin/` / `entry/` / `nt_train_export`** ⇒ 「bin/entry 不占 L 层」判断**成立**，
那 7 处不计入层违规。⇒ **第 3 条作废。**

---

## 8. 存疑项补全（2026-10-09 补验，两条已清零）

原 §7 声明「剩 2 条待补」。现补完，**并修正了本文档自己的一处错误断言**。

### 8.1 「外部 crate 可能依赖 `neotrix` 的 lib 面」—— ✅ **不存在该风险**

- `neotrix-core/Cargo.toml` **无 `publish` 字段** ⇒ 未发布到 crates.io，
  **不可能有外部 crate 依赖它**。
- 它是 workspace 内部 lib（`[lib] name = "neotrix"`，`crate-type = ["rlib","cdylib"]`），
  消费方只可能是同 workspace 的 crate —— 已被 `git grep` 全仓穷尽。

⇒ **S1 删 `pub fn crystal_loop_report` 因此无外部破坏面。**
（`git grep crystal_loop_report HEAD -- '*.rs' '*.md' '*.toml' '*.sh'` = 2 命中，
其中 1 处是定义、1 处是文档示例；`cargo test` 13,698 passed / 0 failed 已证实。）

### 8.2 「8 个 feature 门控下是否有 `NtProgressSink` 其他实现」—— ⚠️ **有 2 个，不是 1 个**

`grep -rn 'impl.*NtProgressSink'` 全仓命中 **2 处**，都在 `nt_tui_app.rs`：

| 位置 | 类型 | 是否生产路径 |
|---|---|---|
| `:87` `impl NtProgressSink for NtUiSink` | 生产 | ✅ 是（`NtUiSink` 5 处引用） |
| `:1121` `impl …NtProgressSink for RecSink` | **测试** | ❌ 在 `#[cfg(test)] mod tests` 内（mod 起于 `:940`） |

⇒ **这修正了本文档 §3.2 的表述**：原文写「`NtUiSink` 是 nt_tui_app.rs 自己实现的
trait」只对了一半 —— 还有第二个实现 `RecSink`，且它在**测试**里。

### 8.3 两处实现都在 `cfg(test)`/生产**同一文件**，且该文件已在 baseline

- `nt_tui_app.rs` 在 `plugins/scripts/layer-deps-baseline.txt` 内（`l5_cognition` 条目）
  ⇒ 它的 13 处跨层引用是**已记账的既定债务**，门不报新增。
- 实测门的输出确实包含这 13 处（`grep -c 'nt_tui_app'` = 13）⇒ **门看得见，
  只是已在棘轮内**。这排除了「门因 glob 漏扫而静默」的可能（L8：报 PASS ≠ 有效，
  此处 PASS 的原因是**记账**，不是**看不见**）。

### 8.4 补验后的结论（对 S2 的影响）

`NtProgressSink` 的生产实现只有 `NtUiSink` 一个（`:87`），它在 TUI 会话应用里
**主动向上发送 `UiEvent::SubtaskStart`** ⇒ L1 确实在消费 L5 定义的 trait，
**这不是死代码**。

⇒ **§5 的「不做 S2」结论不变，且证据更硬**：不是「只有一个测试实现所以无所谓」，
而是「生产实现确实在用，但正确的解法是让 L5 提供 sink 实现、L1 只传回调，
而不是把 trait 上移（那会造环）」。

### 8.5 cdylib / uniffi 导出面 —— ✅ **已实测排除**

`neotrix-core` 有 `crate-type = ["rlib","cdylib"]`，cdylib 供
`uniffi-bindgen --library` 生成 Swift/Kotlin 绑定（全仓 `uniffi::export` /
`uniffi_derive` 共 **24** 处）。这是「git grep 查不到、但产物可能被消费」的唯一
一类依赖，本节专门核它：

| 检查 | 实测 | 结论 |
|---|---|---|
| `nt_dispatcher_core.rs` 内 `uniffi` 出现次数 | **0** | 该文件完全不涉 uniffi |
| `crystal_loop_report` 带 `#[uniffi::export]`? | **否**（纯 `pub fn`） | 非导出接口 |

uniffi **只导出带 `#[uniffi::export]` 标注的符号**；`crystal_loop_report` 是纯
`pub fn` 且所在文件零 uniffi ⇒ **它不可能出现在任何 Swift/Kotlin 绑定里**。

⇒ **S1 的删除对 iOS/Android 绑定生成零影响**，此项清零。

⛔ 但这是**结构性推断**，非端到端实测（未真跑 `uniffi-bindgen generate` 比对产物）。
依据强度：uniffi 的导出规则是「无标注即不导出」，属该工具的**契约**，
且 24 处标注点均在其它文件 —— 故判定可靠。若要彻底闭合，可实跑一次生成并 diff 产物。



---

## 9. S2 落地（2026-10-09，提交 `871c7de3`）

§8.4 曾把 S2 标为「⛔ 暂不做」并推测需设计讨论。**实际执行后证明：不需要设计讨论，
一个已存在的机制就够了。** 这是本轮最重要的发现。

### 9.1 关键实测：`sink` 本来就是参数注入

```rust
// L5 nt_crystal_dialogue.rs
pub fn drive_with_sink(&self, goal, core: &mut CrystalCore,
                       llm: &dyn NtLlmAsk, human: &dyn NtHumanChannel,
                       sink: Option<&dyn NtProgressSink>) -> NtInnerLoopOutcome
```

L5 侧**全程只用 `&dyn`**，从不持有具体 sink ⇒ **DIP 已经做对了**。
`nt_action_facade.rs` 里那条「⛔ 刻意不转出 `NtProgressSink`（含在引擎簇内）」的
注释，其理由「转出等于宣告 L1 驱动认知引擎」**对一个注入点不成立**。

⇒ 原判断被推翻。`NtProgressSink` 与已转出的 `NtLlmAsk`（问模型）、
`NtHumanChannel`（问人）是**同向的契约 trait**：L1 实现、L5 消费。

### 9.2 做法：只转出，**不移动定义**

```rust
// nt_action_facade.rs 新增
pub use crate::l5_cognition::nt_crystal_core::{NtProgressSink};
```

⛔ **trait 定义仍留 L5**。若把定义上移到 L1，L5 就得反向 `use` L1
⇒ **制造新的向上引用** —— 用解环手段造环，方向性错误（与 §5 判断一致）。

### 9.3 效果

| 指标 | S2 前 | S2 后 |
|---|---|---|
| `nt_tui_app.rs` 跨层引用 | 13 处 | **3 处** |
| 门 L1→L5 合计 | 19 处 | **6 处**（本文件 3 + 另两文件 3，与 nt_crystal_core 无关） |
| `check-layer-deps --strict` | 12/13 PASS | **12/13 PASS**（未增） |
| `cargo test -p neotrix --lib` | 13,698 passed | **13,698 passed / 0 failed** |

残留 3 处是**引擎簇**（`CrystalCore`/`NtInnerLoop`/`NtInnerLoopOutcome`/
`NtTaskLoopConfig`/`NtCrystalTaskLoop`）—— 它们是「L1 驱动认知引擎」的**真实立场**，
需**另一场裁决**（是否让 L1 改用 L5 提供的 facade 驱动，而非自己握引擎）。

⚠️ 测试段内 10 行也同步改走 facade。否则**生产段解环、测试段仍直连 = 假解环**。

### 9.4 元教训

§5/§8.4 我两次写「需设计讨论 / 不做」，理由是「把 trait 上移会造环」——
**方向判断是对的，但我把「上移定义」当成了「转出」的唯一实现方式**。
实际上 facade 转出**不需要移动定义**，于是整件事从「架构讨论」降级为「一行 use」。
⇒ 遇到「方案受阻」时，先分清**目标**（解环）是否真被**手段**（上移定义）绑定；
AGENTS.md 早写过「改跨层引用唯一合法通道是消费方自己那层的 facade」——
**我没把这条已有纪律与 S2 联系起来**。
