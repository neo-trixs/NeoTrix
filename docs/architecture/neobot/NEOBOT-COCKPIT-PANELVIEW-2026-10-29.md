# 驾驶舱（Cockpit）与面板（PanelView）的交互关系（2026-10-29 实测）

> **一句话**：`Cockpit` 是**内核算出来的一份快照**，`PanelView` 是**壳侧组装的一块容器**。
> 驾驶舱不拥有界面、不拥有状态、也不拥有第二条算路 —— 它只是 `panel_view` 块序列里的第 ⓪ 块。
> 谁改哪一段：算分桶/门 ⇒ 改内核 `nt_cockpit.rs`；改块序/DTO ⇒ 改壳 `main.rs::panel_view_at`；
> 改渲染/交互 ⇒ 改 `parts/11-script-genui.html`。**三处只有一处算数据**。

## 1. 三层各自的职责边界（以现查 file:line 为准）

| 层 | 位置 | 做什么 | ⛔ 不做什么 |
|---|---|---|---|
| **内核算路** | `crates/neotrix-neobot/src/nt_cockpit.rs:169` `snapshot()` | 读 tasks/attention/routines/cost 四张既有表 ⇒ 分四桶（`BucketId`:55）、算交付门（`Gate`:133 / `GateState`:115）、列空转（`stall`）、附成本（`CostLine`:140） | 不落库、不改状态、不产新表（快照是算出来的，落库即漂移源） |
| **壳侧容器** | `desktop-ui/src/main.rs:3197` `panel_view_at()`；驾驶舱入块点 :3207（第 ⓪ 块，注释见 :3204） | 把内核快照包成 `{"kind":"cockpit","snapshot":…}`，排在 approvals/openui/steps/tasks/routines/computer **之前** | 不再算一遍分桶；不裁字段（DTO-only，路径类字段不进面板） |
| **前端渲染** | `desktop-ui/parts/11-script-genui.html:162` kind 分派 → `:170` `genuiCockpit()` → `:230` `genuiCockpitSteps()` | 画门徽标/桶/空转/成本；任务条目点击 ⇒ `invoke("task_steps")` **就地展开** | ⛔ 不新造导航状态；⛔ 不自己判门色（色由 `gate.state` 决定） |

**闭合枚举的约定**：前端按 `bucket.id` / `block.kind` **认 id 不认标题**（`BucketId`:55 带 `#[serde(rename_all = "snake_case")]`），
所以改中文标题不会打断渲染；反之新增 id ⇒ 前端 `:162` 那一串三元分派会**跳过未知 kind**（宽容后端加块，不画未知块）。

## 2. 一次真实刷新的调用链（2026-10-29 真浏览器实测）

```
用户动作（面板刷新按钮 / 切会话 / 命令面板「驾驶舱：总览」）
  → 12-script-boot.html:67 wire("panel-refresh") / 10-script-chat.html:39 随会话刷新
  → 11-script-genui.html:18  refreshPanelGenui()
       └ panelGenuiOpen() 判模式（07-script-utils-panel.html:136 panelMode / :145 setPanel）
  → invoke("panel_view", { convoId, taskId: null })        // 壳：main.rs:3197
       └ cockpit_at(db, convo)  ← nt_cockpit::snapshot()   // 内核：唯一算路
  → renderGenuiBlocks(root, blocks) → genuiCockpit(block)  // 前端：只渲染
  → 点任务条目 → invoke("task_steps", { taskId })          // 复用既有读口，不新造
```

实测证据（本机 `desktop-ui/prototype/index.html` 注入 `panel_view` 桩后于浏览器执行）：
`#genui-root` 出现 `.genui-h` 文本 `驾驶舱交付门 YELLOW`；条目二次点击 ⇒ `dataset.open` 1→0、
`.cockpit-steps` 计数归 0（展开/收起幂等）；`task_steps` 失败路径**显式**画「步骤读取失败：…」
而不是画「没有步骤」（`11-script-genui.html:230` 后段）。

## 3. 与 CLI 的关系：一份快照，两个出口（不各算一套）

| 出口 | 位置 | 数据源 |
|---|---|---|
| CLI `neobot cockpit [--convo ID] [--json]` | `crates/neotrix-neobot/src/bin/neobot.rs:1132` 分派 ⇒ `:1948` `cmd_cockpit()` | `nt_cockpit::snapshot()` |
| 桌面块 | `desktop-ui/src/main.rs:2834` `cockpit_snapshot()` / `:2839` `cockpit_at()`（另 :3207 走 panel_view） | 同一个 `nt_cockpit::snapshot()` |

⇒ 界面看到的桶计数、门色、空转串，与终端里 `neobot cockpit --json` 的键**逐项相等**
（本机实测同库：human 与 `--json` 输出同一份 `gate=yellow all_clear=false` + 四桶 `[needs_you 1 / working 0 / waiting 0 / done 3]`）。
这是「同一时刻、同一口径」的实现方式：**没有第二个计算器**，而不是两个计算器对表。

## 4. 为什么块序把驾驶舱放在第 ⓪ 位

- 空盘也要出块（`main.rs:3204` 注释）：「没事要你」必须是**看得见的肯定**，不能靠空白表达
  （与 `nt_attention::brief` 同律；空列表会被读成「坏了」或「没跑」）。
- 它是**唯一的总览**：其余块各自回答一类问题（待批 / openui / 步骤 / 任务 / 例行 / 电脑），
  驾驶舱回答「现在该看谁」⇒ 放最后等于每次都要滚动才看到门色。

## 5. 改动的合法姿势（三条，别绕过）

1. **改判定口径**（什么算需要你、什么染红门）⇒ 只动 `nt_cockpit.rs`，
   然后 `cargo test -p neotrix-neobot --lib`（该模块自带 20+ 条快照测试，含
   `empty_store_is_all_clear_and_green_with_four_buckets` 等形状钉）。
2. **改块形状/新增块** ⇒ 动 `panel_view_at` 的 `json!` 后**必须**
   `python3 plugins/scripts/ops/nt_ui_contract.py --update && … --check --strict`
   （契约从 parts+main.rs 现算，J12 会点名出参键集漂移）。
3. **改渲染/交互** ⇒ 动 `parts/11-script-genui.html` 后跑
   `sh desktop-ui/parts/build-prototype.sh`（parts 是唯一真源，⛔ 不手改产物 `prototype/index.html`）。

## 6. 已知边界（不假装没有）

- 成本行只在给了 `--convo` / 面板有活动会话时出现（`Cockpit.cost: Option<CostLine>`，`nt_cockpit.rs:160`）；
  未计量轮次走 `unmeasured_rows` 单列展示「未知 N 轮」，⛔ 不折算成 `$0`。
- `stall` 目前只由两条已测量事实推出：审批连击（`nt_attention` 侧）与任务重试 ≥`RETRY_STALL_AT`
  （定义 `nt_cockpit.rs:50`，使用点 :340 —— 仅对 `TaskStatus::Running` 计）。没有测量的信号**不进** stall。
- 交付门的 `reasons` 只披露「读过哪些表、缺什么证据」，不是质量背书（吸收来源是词汇，不是判定；
  见 `ABSORPTION-NEOBOT-FIVE-SOURCES-2026-10-29.md` S3）。
- 面板渲染依赖 `panelMode === "computer"`（`panelGenuiOpen()`）：切到 tasks/settings 模式时
  刷新不会重算块 ⇒ 这是**省一次全库读**的刻意设计，不是漏刷。
- ⛔ **桌面壳的 cockpit 只在 `load_config()` 能开库时有块**：`cockpit_at` 失败 ⇒ `if let Ok` 跳过该块
  （面板照常出其余块）。缺库不是错误，静默是——所以 CLI 侧同一条路径会**显式报错**，两端不一致是刻意的：
  CLI 给人看错误，壳不拿错误盖掉整面。

## 7. 指针（本文件只存判据，快照值请现查）

- 内核：`crates/neotrix-neobot/src/nt_cockpit.rs`（模块头写明了它补的是什么缺口 + 外部机制来源）
- 壳：`desktop-ui/src/main.rs`（搜 `panel_view_at` / `cockpit_at`）
- 前端：`desktop-ui/parts/11-script-genui.html`（搜 `genuiCockpit`）
- 契约产物：`desktop-ui/ui-contract.json`（`outputs.cockpit_snapshot`；生成物勿手改）
- 五源机制与许可：`docs/architecture/absorption/ABSORPTION-NEOBOT-FIVE-SOURCES-2026-10-29.md`
