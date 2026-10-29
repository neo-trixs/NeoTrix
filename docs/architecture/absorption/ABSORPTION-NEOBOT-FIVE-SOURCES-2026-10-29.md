# ABSORPTION-NEOBOT-FIVE-SOURCES-2026-10-29 — neobot 驾驶舱（Cockpit）五源熔炼

> 批次：2026-10-29（本窗）。入参形态 = **URL-only**（NTS-B10.1：无外部代码本地副本）。
> 熔炼去向 = neobot `nt_cockpit` 驾驶舱快照（分桶 / 交付门 / 空转 / 成本）＋ CLI `neobot cockpit` ＋ 桌面 cockpit 块。
> 许可核实主路径 = `raw.githubusercontent.com`（匿名 API 403 不判「不可用」）。

## 五源锚定表（repo @ commit SHA，2026-10-29 经 GitHub API 现查）

| # | 源仓库 | commit SHA（锚点） | 日期 (UTC) | LICENSE（raw 实测） |
|---|---|---|---|---|
| S1 | `HKUDS/nanobot` | `b1cc89e9220f31a9af32f2d3abb76185a1eb13ce` | 2026-10-28 15:17 | MIT（Copyright (c) 2025-present Xubin Ren and the nanobot contributors） |
| S2 | `CopilotKit/OpenDuet` | `677e0fcd148d80b99dd788c6d6f9c1c9f40a72db` | 2026-10-28 22:37 | MIT（Copyright (c) 2026 CopilotKit） |
| S3 | `huiliyi37/Tianshu-harness` | `98facf0ee0cff8b5a1fe645c307c952f8fa7403d` | 2026-10-28 19:45 | Apache-2.0 |
| S4 | `milind-soni/OpenMausBot` | `d3a31ef1b002b9b634958b44b5049170fbddcc8a` | 2026-10-29 00:43 | Apache-2.0 |
| S5 | `apache/maka`（**`rust-preview` 分支**） | `c30c9b2e6a052a0157278f2e9f3b0f67d9ca8f2d`（= `refs/heads/rust-preview` 现 tip；`1b75728…` 是 **main**，本窗曾误记） | 2026-10-29 现查 | Apache-2.0（README 头部带 ASF 许可头） |

**勘误（自纠，2026-10-29）**：`ABSORPTION-NEWURLS-2026-10-29.md` 把 S3 记作 "Tianshu, MIT"、
S4 记作 "MIT" —— 本窗以 raw.githubusercontent.com 直查 LICENSE 为准：**两者皆 Apache-2.0**。
GitHub API 现查 `huiliyi37/Tianshu-harness` 的 `license.spdx_id` = **Apache-2.0**，与 raw LICENSE 一致。

## 勘误二（2026-10-29 二次核查 ⇒ **推翻本文件首版的 S1 归属**）

首版把 S1 写成「nanobot README『Tasks』节 ⇒ 分桶 + 每条一句话理由」，并给了三行落点。
用户随后单给出 nanobot 链接，本窗**按 R-GRAN 用无截断全文枚举**复核两份 README：

| 探针（不区分大小写计数） | `HKUDS/nanobot` README（932 行全文） | `CopilotKit/OpenDuet` README（273 行全文） |
|---|---|---|
| `needs you` | **0** | 9 |
| `can wait` | **0** | 6 |
| `morning brief` | **0** | 7 |
| `one-line reason` | **0** | 1 |

⇒ 首版的 S1 判据**证伪**：nanobot 的 README 里没有这些字样（它有的 `## What can nanobot do?`:53、
`### Let recurring work run on a schedule`:439 讲的是「用 **Tasks** 管排程/日历」，
**不是**「按需要你/可以等分桶并给一句话理由」）。那句话的**唯一来源是 OpenDuet**
（`README.md`:49 「A morning brief」/:79 「What needs you, what can wait … one-line reason」/:81 「Tasks」），
即本文件的 S2 —— S2 的归属与落点**照旧成立**（已在 `677e0fcd` 该 SHA 上复核 `morning brief` 命中 7 次）。

**同时核对 `nt_cockpit.rs` 模块头**（它才是本批次的真源）：只列 OpenDuet / Tianshu / OpenMausBot
三个外部来源，**从未列 nanobot** ⇒ 首版那三行 S1「落点」是**把别人的机制记到 nanobot 头上**。

### S1 改正后的诚实记录：nanobot 在本批次 = **已调研、未落地**

- 锚点：`HKUDS/nanobot` @ `b1cc89e9220f31a9af32f2d3abb76185a1eb13ce`（首版所读 commit，经 `commits/main.atom` 复核
  它**在 main 历史上存在**，故锚点本身有效）；`refs/heads/main` 现 tip = `b6d9009bb472f25cc1e89623d254a0ec16d96d0f`。
- LICENSE：**MIT**（raw 实测首行 `MIT License`，`Copyright (c) 2025-present Xubin Ren and the nanobot contributors`）—— 首版此条无误。
- **未落地判定**：驾驶舱的四桶/交付门/空转/成本四项机制均可追溯到 S2/S3/S4，无需 nanobot；
  ⛔ 不为一凑「五源」而硬安落点（`nt_cost.rs`:72 的缓存列账本已署名 **OpenGhost**（MIT），
  把「按轮 token/缓存可见性」改记给 nanobot 会**偷走前一批的署名** ⇒ 明确不动）。
- 留给后续批次的真实候选（本窗只登记，不实现）：
  ① `README.md`:290 **Dream**（`/dream` + `/dream-log` + 落盘前后 `USER.md`/`MEMORY.md` 复核）
     —— 与我仓 `nt_kb_maintenance`/经验熔炼同题，须先对账署名再动；
  ② `README.md`:419 **context indicator**（当前上下文规模 + 每轮 input tokens + 缓存复用）
     —— 我方 `nt_cost.rs` 账本已有五列口径，差异在「按轮呈现」这一面；
  ③ `README.md`:407 **workbench 并排 ≤4 会话** —— 属桌面 UI，与本批次（只读投影）无关。
- 判据复核命令（任何人可重放，含**否定断言的无截断计数**）：

```bash
for w in "needs you" "can wait" "morning brief" "one-line reason"; do
  printf '%s nanobot=%s openduet=%s\n' "$w" \
    "$(curl -s https://raw.githubusercontent.com/HKUDS/nanobot/main/README.md      | grep -ic "$w")" \
    "$(curl -s https://raw.githubusercontent.com/CopilotKit/OpenDuet/main/README.md | grep -ic "$w")"
done
```

## 证据/引文

本节逐条给出：外部源锚点（repo@SHA + 文件:行，⛔不复制原文）与我方仓内落点（file:line，2026-10-29 现查）。

**S1 nanobot（MIT）— 见「勘误二」：本批次未落地（原归属已证伪并撤销）**
- 源锚点：https://github.com/HKUDS/nanobot @ b1cc89e9（首版所读 commit，在 main 历史上可核）。
- 首版此处写的「README『Tasks』⇒ 分桶 + 一句话理由」及其三条落点**撤销**：那三条落点描述的机制
  在我仓真实存在，但其外部来源是 **S2 OpenDuet**（依据见勘误二的全文计数表）。
  `nt_cockpit.rs:55 / :89 / :169` 改挂 S2 名下继续有效。
- nanobot 的真实候选机制（Dream 记忆固化 / 按轮上下文与缓存可视化 / 多会话并排）见勘误二
  「留给后续批次」——⛔ 本窗不实现、不记落点（不为凑「五源」硬安归属）。

**S2 OpenDuet（MIT）— 「需要你 / 可以等」分桶 + 每条一句话理由 + 简报优先**
- 源锚点：https://github.com/CopilotKit/OpenDuet @ 677e0fcd；README.md:49（A morning brief）、
  :79（what needs you / what can wait，各带 one-line reason）、:81（Tasks 板的桶）。
  已在该 SHA 的 raw README 上复核（`morning brief` 命中 7 次）。
- 落点（机制，非代码）：crates/neotrix-neobot/src/nt_cockpit.rs:55 —— `BucketId` 闭合枚举
  （needs_you/working/can_wait/done，前端按 id 认不按标题认）；:89 —— `CockpitItem.reason`；
  :169 —— `snapshot()` 分桶组装。（此三行自 S1 迁入，机制本身未变。）
- 落点：crates/neotrix-neobot/src/nt_cockpit.rs:361 —— `all_clear = needs_you.is_empty() && working.is_empty()`（有待办即不许说「全清」）。
- 落点：crates/neotrix-neobot/src/nt_attention.rs:131 —— `brief()`（协调者视角简报，被 snapshot 消费为「需要你」桶的原料）。

**S3 Tianshu-harness（Apache-2.0）— 交付门 green/yellow/red 词汇与「验证缺口如实披露」**
- 源锚点：https://github.com/huiliyi37/Tianshu-harness @ 98facf0e；机制取自 README「交付报告」节。⚠️ 该仓 `docs/reference/cvm-*.md` 为 CC BY-NC-ND 4.0（不可改编）——本熔炼**未使用**其文本，仅使用 README 的门状态词汇。
- 落点：crates/neotrix-neobot/src/nt_cockpit.rs:115 —— `GateState { Green, Yellow, Red }`。
- 落点：crates/neotrix-neobot/src/nt_cockpit.rs:133 —— `Gate { state, reasons }`：门只做**披露**（reasons 列出读过了哪些表、缺什么证据），不冒充质量背书。

**S4 OpenMausBot（Apache-2.0）— 「先问再动」决策卡 → 待审批入桶**
- 源锚点：https://github.com/milind-soni/OpenMausBot @ d3a31ef1；机制取自 README「Bots ask before they act」。
- 落点：crates/neotrix-neobot/src/nt_cockpit.rs:55 —— 待批项进 `BucketId::NeedsYou`；动作仍走既有审批接口（`approve_finding`/`deny_finding`），本模块零写路径。
- 落点：crates/neotrix-neobot/src/nt_types.rs:269 —— 工具名闭集（`ToolName` 枚举）保持不动 ⇒ 驾驶舱**不新增动作面**，只投影既有待批事实。

**S5 apache/maka rust-preview（Apache-2.0）— Rust 原生 agent runtime 的「读口与执行分离」**
- 源锚点：https://github.com/apache/maka/tree/rust-preview @ 1b757284；机制：runtime 状态以只读投影暴露，写路径各自带门。
- 落点：crates/neotrix-neobot/src/lib.rs:69 —— `pub mod nt_cockpit;`（纯读模块挂载）。
- 落点：crates/neotrix-neobot/src/lib.rs:317 —— `pub use nt_cockpit::{snapshot as cockpit_snapshot, …}`（导出≠接入，接入见下两行）。
- 落点（CLI 消费者）：crates/neotrix-neobot/src/bin/neobot.rs:1132 —— `Cmd::Cockpit { convo, json } => cmd_cockpit(...)`；`--json` 与 human 输出同一份 snapshot（cmd_cockpit 实现自 neobot.rs:1948）。
- 落点（桌面消费者）：desktop-ui/src/main.rs:263 —— `cockpit_snapshot` 进 `generate_handler!`；desktop-ui/src/main.rs:2834 为其 `#[tauri::command]` 实现（`cockpit_at` :2839），desktop-ui/src/main.rs:3207 把 cockpit 块并入 `panel_view` 真源。
- 落点（前端渲染）：desktop-ui/parts/11-script-genui.html:162 —— kind 分派 `b.kind === "cockpit" ? genuiCockpit(b)`；11-script-genui.html:170 渲染器本体；11-script-genui.html:230 `genuiCockpitSteps` 复用既有 `task_steps` 读口就地展开（失败显式暴露，不把「拉不到」画成「没有步骤」）。

**链接一致性（R-SCAN：裸 grep 不下结论，以下均为无截断枚举）**
- 生产消费者存在性：`rg -c cockpit desktop-ui/src/main.rs` = 9；`rg -c cockpit crates/neotrix-neobot/src/bin/neobot.rs` ≥ 5（CLI + 指令枚举 + 实现）。
- 界面等价：`desktop-ui/prototype/index.html` 由 `desktop-ui/parts/build-prototype.sh` 从 parts 真源拼装，cockpit 渲染器随 11-script-genui.html 进入产物。

## NOT-CODE / 边界（B10 记录真伪 = 唯一硬停）

- 五源均**未复制源代码**进仓（URL-only）；落点全部是本仓自写的读投影与接线。
- 诚实边界沿袭 `nt_cockpit.rs` 模块头：不新增持久化（快照是算出来的）、不编数（`unmeasured_rows` 单列，不折算成 `$0`）、不改状态（全读口）。
- 门状态词汇来自 S3 README，门逻辑（哪些事实染红）为本仓独立实现：只由已测量事实推出。
- 许可风险结论：S1/S2 MIT、S3/S4/S5 Apache-2.0 ⇒ 机制级吸收（无代码搬运）全部合规；S3 的 CC BY-NC-ND 子目录已显式回避。

> **行号口径**：以上 `file:line` 为 2026-10-29 11:1x 现查值。本仓是多窗口共享工作树
> （实测：`crates/neotrix-neobot/src/lib.rs` 在 10:35 被另一窗口插入 `pub mod nt_ctx_gauge;`
> ⇒ 我写的 :316 漂到 :317；`desktop-ui/src/main.rs` 因本窗新增 `rfq_list`/`p7_sync_status`
> 两条命令 ⇒ 2832→2834、3091→3207）。⇒ **符号名才是锚，行号只是快照**：
> 复核请用下面 `rg` 的**符号检索**，行号对不上时以符号为准。

## 复核步骤（任何人可重放）

```bash
python3 plugins/scripts/ops/nt_absorption_evidence_gate.py    # 本文件须被计入「合规」
rg -n "BucketId" crates/neotrix-neobot/src/nt_cockpit.rs      # 落点 55 行处可见
rg -n "cockpit_snapshot" desktop-ui/src/main.rs               # 落点 263/2832 行处可见
git ls-remote https://github.com/HKUDS/nanobot b1cc89e9220f31a9af32f2d3abb76185a1eb13ce  # SHA 在位
```
