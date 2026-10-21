# NEOCODE-MATURITY-REFRESH-2026-10-20 —— 成熟度复核（代码面实测）+ 后续任务总表

> **性质**：对 `NEOCODE-MATURITY-AUDIT-2026-10-16.md`（10-16 深夜评分 3.7/5）的**代码面复核**，
> 并把散在 6 份任务文档里的 neocode 待办**汇成一张总表**。
> **方法**：①代码面实测（文件/行数/测试数/符号存在性，无截断枚举）②git 活动度实测
> ③对标矩阵按 10-16 审计的同一 7 维口径**重打分**（证据取当前代码，不沿用 10-16 快照）。
> **诚实声明**：本篇只做「**代码面可证**」的判定；文档声称但代码未见的一律标「未在代码面证实」，
> 不替任何窗下结论（不删原判）。**审计/计划/基准三份文档的「open」列多为 10-16/10-17 快照，
> 与 §0 落账表自相矛盾处一律以代码面为准**（逐条列在 §3.2）。

---

## 0. 一句话结论

**neocode 当前 ≈ 4.0／5（10-16 审计为 3.7；4 天内 108 笔提交推高了 D3/D4/D6，并修掉了审计里 3 条「缺口」陈述）**：
门控/路由/计量三块**持平或领先** ClaudeCode / dsh-TUI / OpenCode 的公开形状；
**真正还开着的**只剩五类：**架构未决策**（daemon/服务形态、消息分支 fork、子会话权限域）、
**编码器缺**（Sixel）、**事件表有而触发点无**（hooks 27/33 留表）、**环境受限**（真机格）、
**文档欠账**（陈旧 open 行与悬空指针）。

**与 10-16 审计的差异（先纠过期行 —— 这一节本身就是防重复修复清单）**

| 10-16 审计行 | 今日代码面事实 | 判读 |
|---|---|---|
| 「D1/D6 缺口：session-TTL **跨进程宿主**」 | **已落**：`nt_dialogue_tui.rs` 有 `ApprovalFile`＋`APPROVAL_FILE_SUFFIX`＋`sweep_approved`＋`with_approval_file`＋`record_approvals`（提交 `ab0b3ebdb`，10-17「跨进程批准档案（P0-2b 余项）」，测试含 `spans_processes`（跨进程）/`ttl_prunes_on_write`/`merge_keeps_foreign`） | **审计该缺口陈述已过期 ⇒ 勿再当 open 做** |
| 「D2 缺口：崩溃终态记录无」 | **已落**：`bdce2feed`（C-1，`NtLoopStatus::Crashed`＋transcript 含 panic）；`2f973795d` | 陈旧 ⇒ 勿重做 |
| 「D4 缺口：F8 占位（LaTeX→Unicode，评估后 defer）」 | **已落**：`nt_tui_app.rs:3269-3270` 调 `render_latex_ascii`/`render_latex_inline`；`nt_neocode_markdown.rs` 有 `FenceLang::Latex` 分支；占位已退役（`139b334c6`），F8-A 落地（`b72b45d96`） | 陈旧 ⇒ 勿重做 |
| 「D4 缺口：Sixel 无编码器（D-3 defer）」 | 只有**探测**（`nt_term_query.rs:220-226` 的 `da1_has_sixel`） | **仍 open**（维持） |
| 「D7 缺口：daemon/服务（未决策）」 | neocode 域内**零 daemon 符号** | **仍 open**（架构决策） |
| 「D7 缺口：消息分支（无）」 | `nt_neocode_trajectory.rs` 只把 fork 点当「宿主事实」建模 | **仍 open**（维持） |
| 「D3 证据门未进真输入环」/`Keymap→TUI 零消费` | 已由 10-18 关闭（`518b5b6ea` / `3ceae0614`） | 维持（审计括注已是勘误态） |
| 「P0-1 hooks 引擎 ✅ v2 关」等 8 行落账 | 代码面均可证（见 §1 D1/D6） | 维持 |

---

## 1. 代码面实测基线（2026-10-20 12:1x–14:2x）

### 1.1 规模与测试

> ⚠️ **2026-10-21（裁决 A2）：本节读数改为「门给出」，本表**不再手工维护**。**
> 手工读数**必然漂移** —— 2026-10-21 实测：本节旧值与代码的差已达
> `rules` +184 行/+5 测、`neocodex` +228 行/+9 测、`tui` +74 行/+1 测（**全部为变大**＝有人在加代码），
> 且 `neocodex` 那一格的旧值**在其自身快照提交上复算不出来**（疑为当日未提交工作树态 ⇒ 口径不可复原）。
> ⇒ 现由**读数门**持有这些数：判据体 `plugins/scripts/ops/nt_neocode_readout.py` ＋ 薄壳
> `plugins/scripts/check-neocode-readout.sh` ＋ 基线 `plugins/scripts/neocode-readout-baseline.txt`
> （逐域一行：`<域键>\t<文件数>\t<行数>\t<测试数>`；⛔ 不用计数，理由同 `unwrap-baseline.txt:5`）。
> **复跑**：`bash plugins/scripts/check-neocode-readout.sh`（⚠️ 读**工作树** ⇒ 共享工作树多窗并行时
> 读数含他窗未提交 WIP ⇒ **基线必须取干净检出**）；门红了 ⇒ 核过漂移后 `--update-baseline` ＋ 同步本节。
> 域清单唯一定义处 = 判据体的 `DOMAINS`（基线只存域键与三个数，不存路径 ⇒ 路径不两处各写一份）。

| 面（域键） | 文件 | 行数 | 测试属性 |
|---|---:|---:|---:|
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/` | 22 | 5,690 | 79 |
| `crates/nt-neocode-rules/src`（能力模块） | 43 | 16,858 | **494** |
| `neotrix-core/src/bin/nt_neocode.rs` | 1 | 4,515 | 74 |
| `neotrix-core/src/l1_action/nt_tui_app.rs`（TUI 宿主） | 1 | 6,611 | 108 |
| **合计（neocode 域）** | **67** | **33,674** | **755** |

（上表为 **2026-10-21 干净检出 @HEAD 的快照**；⚠️ **以门为准** ⇒ 本表只作阅读便利，改代码后以门输出为准。）
- ⛘ **合计行勘误（2026-10-21）**：原合计写 **38,636** 行，与本表四行之和（33,636）**不符**（差 5,000，疑为早期域集合的旧值未随表更新）⇒ 现按表内四行实算改为 **33,674**；文件数 67 ＋ 测试数 755 与表内一致。依据＝读数门口径重算（`check-neocode-readout.sh --strict` rc=0）。

- 域内 `nt-unwired-spec`（未接线规格）标记：**仅 2 处**（`nt_io_neocodex/agent/nt_agent_types.rs`）
  ⇒ 对照全仓 190 处 ⇒ **neocode 域几乎不存在「声明了但没人用」的规格**。
- git 活动度：10-14 起 7 天 **108 笔**（按天 5/35/22/26/17/25/3，峰值 10-15）⇒ 属**活跃开发线**。
- **hooks 事件表 = 33 变体**（`nt_neocode_hooks.rs` 的 `HookEvent` 枚举：SessionStart…WorktreeRemove）
  ⇒ **与 Claude Code 的 33 事件同量级**（CL-3）；但**触发点**只覆盖其中一部分
  （设计 §D8.7 明列「其余 27 事件（留表）」）⇒ **表齐 ≠ 触发齐**（见 §2 末行）。

### 1.2 七维评分卡（重打分；证据 = 当前代码）

> 口径同 10-16：1 缺位／2 展示级／3 可用（有缺口）／4 强／5 对标领先。

| # | 维度 | 10-16 | **今** | 代码面证据 | 当前最大缺口 |
|---|---|---:|---:|---|---|
| D1 | 执行门控与审批 | 4 | **4** | `nt_neocode.rs` 的 `exec_gate_check`（1164；`exec_gate_check_refuses_with_actionable_errors`＋`exec_gate_check_auto_turns_ask_into_pass_with_note`＝D9 接线证明）；neobot 侧 `nt_command_map.rs` 的 `gate_exec`/`gate_run`；`nt_neocode_permission.rs`（`PermissionLevel::Ask` 默认）；`nt_neocode_breaker.rs`（熔断）；`nt_neocode_doom.rs`（`observe` 连击，纯观测） | 逐调用**模型评审员**（trade 窗已记，不判劣）；doom **只提示不阻断**（`nt_tui_app.rs:890` 明注「纯观测，禁自带阻断」） |
| D2 | 会话与长任务 | 3 | **3** | `nt_neocode_sessions.rs`（list/show/delete）；`nt_neocode_held.rs`＝`HeldQueue`（`hold`/`send_draft`/`take_all`/`take_all_with_draft`，**恰好一次**）；`nt_tui_app.rs:512/529-530`（`/checkpoint` `/resume`）；崩溃终态 `bdce2feed`；`nt_neocode_compact.rs` | `/compact` **触发点未接**；主会话 steps 上限不接（OC-7 对位缺） |
| D3 | 输入与编辑 | 3 | **4** | `nt_neocode_keymap.rs`（typed 表）＋`nt_neocode_input.rs`（证据门 4 处，**真输入环**）＋`nt_neocode_vim.rs`；`e402616f3` `/` 搜索条 v2.1 | 需 E10 provider 的那条路径；E10 **effort 草稿未接**（无执行面） |
| D4 | 渲染与图形 | 3 | **4** | `nt_neocode_kitty.rs`＋`img_probe`/`img_stage`（163B APC 机证）；`nt_neocode_gallery.rs`（I6 画廊＋caret-peek）；**mermaid F7 + LaTeX F8 文本 tier 真渲染**（`nt_tui_app.rs:3269-3270`） | **Sixel 编码器缺**（只有探测）；`mathRendering:image` 像素排版需 I3 探针 |
| D5 | 可观测与用量 | 4 | **4** | `nt_neocode_status.rs`（ctx/TPS 计量头＋用量实喂）；`nt_cost.rs`（成本账）；A-1 `93dac238e`（token/duration 喂入） | 账本三列（**决策/token/耗时**）未并排（dscode `/review-usage` 形状） |
| D6 | 配置与托管 | 3 | **4** | `nt_neocode_config.rs`（`config_schema`＋漂移门＋`managed_hooks_only`）；`nt_neocode_hook_run.rs`（hooks v2 HTTP/MCP 投递）；`nt_neocode_notify.rs`（OSC v1.1，**dsh-TUI 增量** `07adf2ded`）；**跨进程批准档案已落**（`nt_dialogue_tui.rs`，`ab0b3ebdb`） | hooks **27/33 事件留表**（有枚举无触发点） |
| D7 | 竞品功能覆盖 | 3 | **3** | headless `cmd_exec`＋`--json`（`nt_neocode.rs:1265/1327`）；doctor 只读预检（`2fad3a38c`）；sandbox/approval 透传 | **daemon/服务形态未决策**；**消息分支无**；**子会话权限域隔离** design-only（`nt_agent_subagents.rs` 仅 19 行） |

**⇒ 综合 ≈ 4.0／5**（五维 4/5 + 两维 3/5；较 10-16 的 3.7 上移：来源是 D3/D4/D6 的实证关闭
＋ 对 D1/D2/D6 三条**过期缺口陈述**的纠正）。

---

## 2. 对标矩阵（吸收项目 × 能力）—— 竞品列沿用 10-16 审计，neocode 列按今日代码面重写

> 竞品列（dscode / dsh-TUI / OpenCode / CC·Codex / Pi）沿用 `NEOCODE-MATURITY-AUDIT-2026-10-16.md` §2 的登记值
> （那是各源**公开形状**的摘录，非本仓实测；本仓侧一律以代码面为准）。
> 「差」列 = 今日仍未闭合的具体项（带本仓证据）。

| 能力 | dscode 995★ | dsh-TUI 4.6k★（10-15 快照） | OpenCode 213k★ | CC/Codex 系 | Pi 731★ | **neocode 现状（今日代码面）** | 差（今日） |
|---|---|---|---|---|---|---|---|
| 逐调用审批 | 模型评审员 per-call allow | — | ask once/always/reject | plan 模式＋TTL | auto approval | allowlist＋`--auto`＋三档 `PermissionMode`＋Ask 三态 | **模型评审员**（trade 窗已记，不判劣） |
| 熔断 | 3 连拒取消 run | — | — | — | — | ✅ `nt_neocode_breaker.rs`（连击＋`BreakerTripped`） | **✅ 持平** |
| 用量账本 | `/review-usage` 决策/token/耗时 | — | 成本表方法论 | — | — | ✅ ctx/TPS 计量头＋rounds/prompts/token/duration 实喂 | **三列未齐**（缺并排展示） |
| 预算帽 | 20＋100／轮转人工 | token 机＋预算 | MCP 1MiB 拒派发 | — | — | ✅ 规则有预算表＋drive 轮出口 | ✅ 持平 |
| 会话锁 | 读不取写锁＋0600 sidecar | — | — | 计时器重置 issue | 任消息分支 | ✅ `HeldQueue`（保持消息队列，**恰好一次**） | ✅ 持平（形状＝held 消息语义） |
| 凭据拦截 | 像凭据转人工 | — | 后果动词表 | — | — | ✅ `redact_assigned_secrets`＋Deny | ✅ 持平 |
| 输入证据门 | — | **6 分支认领律** | — | — | — | ✅ `nt_neocode_input.rs` 真输入环（`518b5b6ea`） | ✅ 持平（dsh-TUI 强在分支数） |
| 确定性导入 | — | UUIDv5＋`\u{1f}` | — | — | — | ✅ `nt_neocode_migrate.rs`（`execute_import` 写库＋map，`11a173f86`） | ✅ 持平 |
| 计量头 | — | ctx 条＋TPS 1/8 块 | — | — | — | ✅ ctx/TPS＋合并绘制＋火花线 | ✅ 持平偏强 |
| headless | `npm run doctor` | — | `-p`/print＋CI 语义 | — | print 模式 | ✅ `cmd_exec`＋`--json`（stdout 0 字节已验） | ✅ 持平 |
| ask 非交互 | 失败转人工 | — | ask→deny 消费者形态 | — | — | ✅ 非交互按拒（CX-X2 同律，`exec_gate_check` 拒） | ✅ 持平 |
| 图形传输 | — | 预算＋回退律 | — | — | — | ✅ 选路＋回退＋Kitty 传输机证（163B APC）＋`img` 子命令 | **Sixel 编码器缺**（只有探测） |
| 终端分级 | — | — | — | — | — | ✅ ratatui-image 14 端矩阵＋T0 分级＋保守 query 律 | ✅ **对标领先** |
| 流式呈现 | — | — | 流式＋中断 | turning 中断 | — | ✅ Chunk＋合并绘制＋steer/打断＋held | ✅ 持平（真机格未跑） |
| 检查点恢复 | — | — | — | checkpoint Lunar 模式 | worktree 侧栏 | ✅ TUI `/checkpoint`＋`/resume`（`nt_tui_app.rs:512/529-530`）＋崩溃终态 `bdce2feed` | ✅ 持平 |
| 完成定义 | auditor 背书才 done | — | 意图 review | — | — | ⚠️ doom 连击**只提示不阻断** | **done 无背书门** |
| 服务形态 | 常驻 | 插件主机 | daemon＋API | — | loopback 默认 | ❌ neocode 域**零 daemon 符号** | **daemon 未决策**（架构先行） |
| 跨端动作层 | — | 禁止复制宿主服务 | 共享动作层 Tier4 | — | — | ⚠️ TUI 命令 vs agent 工具两套 | 不做（已裁） |
| **Ask 跨进程宿主** | — | — | — | 文件改批准 | — | ✅ **已落**（`nt_dialogue_tui.rs` 批准档案，`ab0b3ebdb`；测试含跨进程用例） | **✅ 持平**（审计该缺口陈述已过期） |
| **消息分支** | — | — | — | — | 任消息分支 | ❌ trajectory 只把 fork 点当宿主事实建模 | **缺** |
| **子会话权限域** | — | — | agent 画像表 OC-6 | — | — | ⚠️ 权限面**已接**（`nt_agent_types.rs`：`permission_mode` P0-2「Mirrors Claude Code」＋`permissions: PermissionSystem`），但**子会话各自独立权限域** design-only | **缺**（子域隔离） |
| **skills 消解表** | — | — | — | CL-4 消解 enterprise＞personal＞project | — | ✅ `nt_neocode_skill.rs`：`resolve_primary`＋`bundled_shadowed`＋`scope_rank_order`（测试 `enterprise_beats_personal_beats_project` 等） | ✅ 已取（CL-4 对位） |
| **hooks 事件面** | — | — | — | **CL-3：33 事件** | — | ✅ **33 变体枚举齐**（`nt_neocode_hooks.rs`） | **触发点只覆盖部分**（§D8.7「其余 27 事件留表」）⇒ **表齐 ≠ 触发齐** |
| **OSC 通知** | — | ✅（dsh-TUI 增量 10-19 `07adf2ded`） | — | — | — | ✅ `nt_neocode_notify.rs`（777/9/bel＋2048B 预算＋帧卫生） | ✅ 已取 |
| **mermaid/LaTeX 文本 tier** | — | — | — | — | — | ✅ F7＋**F8**（10-19 `b72b45d96`，占位已退役 `139b334c6`） | ✅ 已取（**审计该行已过期**） |
| **权限求值序（deny＞ask＞allow）** | — | — | OC-1 表内 glob last-match-wins | **CL-1 专度不改序** | — | ✅ **两级求值已落**（D3 `e443d3cca`）：`nt_neocode_permission.rs:725` 有 `last_match_wins_within_list` 专测；裸工具名 deny 即**移出模型上下文**已接（2026-10-21 `b7445673e`：deny 的工具连描述一起移出） | **半开**（移出上下文未接） |
| **沙箱×审批两轴正交** | — | — | — | **CX-1 矩阵即产品面** | — | ✅ **矩阵已落**（CX-X1 `29480520e`）：`nt_neocode_permission.rs:380` `ApprovalPolicy{Untrusted,OnRequest,OnFailure,Never}`（Codex 四档）＋`exec_sandbox_arg` 透传 | **半开**（组合表 12 格覆盖度未逐格机证） |
| **两级求值 / external_directory** | — | — | OC-1/OC-2 | — | — | ✅ **已落**（D3 `e443d3cca` ＋ D4 `b4d0e4d3e`）：`nt_neocode_permission.rs:434`「出工作区路径是否被显式放行（D4：OpenCode `external_directory` 独立键）」 | ✅ 已取 |
| **doom_loop＝权限事件** | — | — | **OC-3** | — | — | ✅ 计数器已落（D5 `90a76b8cd`：`DoomWatch::observe` 连击判定）但**只提示不阻断**（`nt_tui_app.rs:890`「纯观测，禁自带阻断」） | **半开**（≠ OC-3 的「权限事件」语义） |
| **agent 画像表（mode/permission/model/steps/hidden）** | — | — | **OC-6** | — | — | ✅ **纯表已落**（D6 `e321bd0de`）：`nt_neocode_agent.rs:46` `AgentProfile`（mode/permission/model/`steps`/`hidden`/color）＋`builtin_profiles()`；deny 即隐藏 ✅（2026-10-21 `b7445673e`：描述过滤已接） | **半开**（描述过滤＋主会话 steps 接线未接） |
| **`--auto` 指示器** | — | — | **OC-5**（deny 照拦＋弱指示） | — | — | ✅ 已落（D9 `890d86637`）：deny 照拦＋ask 转自动＋note 弱指示（`exec_gate_check_auto_turns_ask_into_pass_with_note`） | ✅ 已取 |

---

## 3. 后续任务总表（把 6 份文档汇成一张）

> 口径：**只有「代码面未见 + 文档标 open」才算开**；文档标 ✅ 且代码可证 ⇒ **已关**（列入 §3.2 防重复修复）。
> 量级：W0/S·W1/M·W2/M·W3/L·W4/L（源文档口径）。
> 依据：`NEOCODE-MATURITY-AUDIT-2026-10-16` §3 缺陷表 · `NEOCODE-UNIFIED-EVOLUTION-PLAN-2026-10-17` Wave A–D ·
> `NEOCODE-FIRST-TIER-BENCHMARK-2026-10-17` T1–T10 · `TASKLIST-NEOCODE-TUI-IMAGE-FUSION-2026-10-15` §CC/§CX/§W ·
> `SMELT-CC-CODEX-OPENCODE-ESSENCE-2026-10-15` D1–D11 · `NEOCLI-MASTER-TASKLIST-2026-10-13` E/N/Z/Phase/P 系。

### 3.1 真正还开着的（按可动手性排序）

| 组 | ID | 任务 | 量级 | 阻塞/注意 |
|---|---|---|---|---|
| **A 架构未决策**（先裁决，后排期） | daemon/服务形态 | 常驻服务形态 | — | 审计 D7＋计划 §7 明列「未决策」；**须先定架构**（OpenCode daemon＋API / Pi loopback 默认） |
| | 消息分支 fork | 任意消息分支 | — | 计划判「drive 重放/fork **不建**」；要建须新裁决 |
| | 子会话权限域隔离 | 每个子会话独立权限域 | — | design-only（权限面已接，域隔离未接） |
| | W5 `neobot:panel` | 面板消费 | W4 | EXEC-PLAN 记「**书面不做**（neocode 域）」⇒ 需明确书面结论 |
| | W8 审批 parity ②–⑥ | 权限 parity 六步剩余五步 | 开放 | ⑤待拍板；①已由 D9 覆盖 |
| **B 编码器/渲染缺** | D-3 Sixel | Sixel 编码器 | L | 选路已预留位；**仅当 Foot/mlterm 真用户出现才做** |
| | W1-I3 | vision_capable 路的缩略图 | L | I2 附件表／I4 预览卡已落，I3 缩略图缺 |
| | W2 | 侧栏 image viewer→TUI 图行 | — | 未做 |
| | F8-残留 | `mathRendering:image` 像素排版 | P2 | 需 I3 探针 |
| | D7 | deny 即隐藏的**描述过滤** | M | **已关（2026-10-21，`b7445673e`）**：`visible_tool_schemas` ＋ `visible_request_tools()` ⇒ deny 的工具**连描述**都不进模型（`Ask` 仍暴露，只在执行期门控） |
| | OC-7 | 主会话 steps 上限接线 | M | 画像字段已在（D6），执行面未接 |
| | E5b | permission bin 强制门（全域） | M | **已收敛到 1 个站点（2026-10-21）**：`NEOCODE-PERMISSION-COVERAGE-2026-10-21.md` 实测 ⇒ 已覆盖＝`policy_gate`×2 ＋ `interactive_check`×1；N/A＝`mcp_call`/`mcp_list`（MCP registry removed 后的 stub）＋ ACP `tools/list`（F9 零消费面）；**真实缺口＝子会话 spawn**（`dispatch_subagents` 链上 0 次权限 consult）⇒ 需先裁决 `SubagentKind`↔`Risk` 映射与用哪一层门 ⇒ **未落码** |
| | CC-H9 | 权限 parity ②–⑥ | 开放 | 见 A 组 W8 |
| | E10-effort | `effort` 草稿 | M | **无执行面不接**（接了即假承诺） |
| | N4 / CC-H8 | `/verify`＋`/run` 食谱闭环 | M | 落点待设计（PLANNED） |
| | CC-H7 | bundled `/doctor` 四区 | 文档级 | 随 N3 落码 |
| | D8.7 | hooks **27/33 事件留表**（有枚举无触发点） | M | 设计明示留表＋装载期注记；R-P79 反向（不假接） |
| | B11 残留 | keymap 改键接线余项 | S | 改键接线 `99002af67` 已落；余项见设计 |
| **D 环境受限**（非代码缺口） | T1-2 | 流式无撕裂（真机） | 环境 | 需真机/网络 |
| | T1-3 / T1-4 / T1-5 | Esc 阶梯 / Ctrl+B 分栏 / 鼠标手感 | 环境 | 需交互终端/物理鼠标 |
| | T2-3 | 非 TTY `--tui` 回退 | 环境 | 伪终端部分已验 |
| | T6 | Kitty 真实像素渲染 | 环境 | 传输正确性已机证 |
| | T3/T4/T5/T6 残留 | `esc_step` 统一路由 · 子会话流式并网 · `bundled_shadowed` · `filter_lines/retain_tail` | S–M | 各设计文档 defer 条 |
| | D-4 | 光子级像素渲染 | 环境 | — |
| **E 文档/一致性欠账**（不产生功能，但会误导下一窗） | 审计 §2 矩阵「差」列 | 仍列 P0-3/P1-1/P1-2/P1-3/P2-doom 为缺口 | S | **与同文 §0 落账表自相矛盾**（§0 标 ✅）⇒ 本篇 §2 已按代码面重写 ⇒ **2026-10-21 订正：审计 §2 七格（熔断／用量账本／预算帽／输入证据门／图形传输／检查点恢复／完成定义）已就地改为「已关（commit 号）」并逐格留痕** |
| | 审计 D1/D2/D4/D6 缺口列 | 「跨进程宿主」「崩溃终态」「F8 占位」三处陈述 | S | 三处均已落（见 §0 表）⇒ 原文需勘误 ⇒ **2026-10-21 订正：审计 §1 四格（D1／D2／D4／D6）缺口列已就地改为「已关（commit 号）」并逐格留痕**（D1/D6＝`ab0b3ebdb`；D2＝`bdce2feed`＋`2f973795d`；D4＝`b72b45d96`＋`139b334c6`） |
| | 计划行陈旧 | B-2 证据门、A-2 `--max-rounds`、D-5 TTL 宿主、§1 N-rules 缺口列 | S | 计划行未随 10-18/10-19 更新 ⇒ 以审计＋落账为准 ⇒ **2026-10-21 订正：计划四行已就地订正并留痕**（§1 N-rules 缺口列＝hooks v2 `2907c0055`／doom `0ed8d05e3`／P0-3 `04ffce277`＋`93dac238e`／P1-5 `11a173f86` 已关，`effort` 仍 open；A-2＝`e2814dcfb` 回退注记；B-2＝`518b5b6ea` 已关；D-5＝`ab0b3ebdb` 已关） |
| | neocli 总表系统性过期 | E2b/E8/E9/E10/N2（已由 T3/B-4/T6/E10/T5 关） | S | 总表未更新 ⇒ 勿按它排期 ⇒ **2026-10-21 订正：该总表（`docs/architecture/neocli/NEOCLI-MASTER-TASKLIST-2026-10-13.md`）已有 2026-10-20 勘误块，五行状态已更新**（E2b＝`26528d0aa`／E8＝`cd5c30e75`＋`3ceae0614`／E9＝`8883d75d3`／E10＝`4e1101f21`＋`8e69e904e`（effort 仍 open）／N2＝`aa0727e15`）⇒ **勿按本篇 E 组旧状态排期** |
| | 悬空指针 | neocli 总表 §1 的 H1–H4（§3 无对应行） | S | 指针断链 ⇒ **2026-10-21 订正：断链四处已定位在该总表 §1（行 50／59／68／76），来源映射＝N1→H1／N2→H2／N3→H3／N4→H4（§3 实测无 H 行）**；该总表勘误块已注「悬空指针 ⇒ 需补行或撤引用」⇒ **引用 H1–H4 时按 N 编号回指，勿当独立任务行** |
| | 编号同名不同物 | EXEC-PLAN「W3-B*」≠ TASKLIST「W1–W8」 | S | 两表 ID 不可对齐（易误并账） ⇒ **2026-10-21 订正：EXEC-PLAN 的 `W3-B1..B14`＝「波次×子链」编号（`EXEC-PLAN-NEOCODE-FUSION-2026-10-15.md` §2 行 147-161／§3 行 239-257），TASKLIST 的 `W1–W8`＝8 个独立任务（`TASKLIST-NEOCODE-TUI-IMAGE-FUSION-2026-10-15.md` 行 117-124，例：TASKLIST W3＝`TabRegistry::register` 接线，与 EXEC-PLAN W3 完全不同）⇒ 两表 ID 命名空间不同，勿跨表对齐**（两表不在本轮允许编辑范围，表旁注未加） |
| | dsh-TUI 快照数不一致 | 4.3k★/1,692 commits vs 4.6k★/1,716 commits | S | 引用时须标快照日期 ⇒ **2026-10-21 订正：统一取 10-15 快照（4.6k★／1,716 commits，`TASKLIST-NEOCODE-TUI-IMAGE-FUSION-2026-10-15.md:14`）**；审计 §2 与本篇 §2 表头已改为「4.6k★（10-15 快照）」，审计 §4 方法行已同步；10-12 快照（4.3k★／1,692 commits，`ABSORPTION-DSH-TUI-2026-10-12.md:17-18`）在本篇 §3.3 保留并标日期 |
| | 文档陈旧路径 | DSH 交付物 `l1_action/nt_neocli/*` 已于 10-18 全删（T10 `3f1c2fe32`） | S | 文档仍列 ⇒ 现役入口＝`nt-neocode` ⇒ **2026-10-21 订正：本句入口名有误——现役入口＝bin `neocode`（源 `neotrix-core/src/bin/nt_neocode.rs`，`neotrix-core/Cargo.toml` 的 `[[bin]] name = "neocode"`）＋纯规则 crate `nt-neocode-rules`（`crates/nt-neocode-rules/`）；仓内既无 `nt-neocode` crate 也无同名 bin**（`Cargo.toml` workspace 成员仅 `crates/nt-neocode-rules`）；旧路径代码面复核三处均已不存在：`neotrix-core/src/l1_action/nt_neocli`、`crates/nt-neocli-rules`、`neotrix-core/src/bin/nt_neocli.rs`（删于 T10 `3f1c2fe32`／`e909ed2b2`） |
| **F 上游余量** | dsh-TUI interaction | 上游 913 行「剩余 ~240 行」未续取 | M | 融合任务清单 §6 |
| | Z-props ×3 | 指令上限 / SSRF / scheduling | — | PROPOSED，未拍板 |
| | P2-1 | serve 注册点不一致（`rg` 空） | M | ✅ **已关**（`1264a0dd9`，2026-10-20 12:20）—— `nt_crystal_serve.rs::real_main` 已调 `register_all_crystal_plugins()`；`nt_registry_audit.py` PASS（impls=71 registered=71 declared=71 files=71）⇒ **原判「OPEN」已过期** |
| | Phase 3c | `nt_tui_app` ALLOW | M | DESIGN-ONLY（不可验证故不动码） |
| | Phase 4 | 删死代码 | M | DEFERRED（需全树绿＋all-targets） |

### 3.2 **已关但文档仍写 open**（防重复修复清单 —— 下一窗别再做）

| 项 | 真实状态 | 证据 |
|---|---|---|
| P0-1 hooks 引擎 | ✅ v2 `2907c0055` ＋ v2.1 `dc826e24a` ＋ 头插值 `8b3ebfdbb` ＋ C4 `1f47256af` ＋ CC 兼容臂 `aeaa8fa45` | `nt_neocode_hooks.rs` / `nt_neocode_hook_run.rs` |
| P0-2 Ask 交互 | ✅ TTY 当面 y/N `b28696b3d` ＋ 浮层 `cd5c30e75` | `nt_dialogue_tui.rs` |
| P0-2b Ask TTL | ✅ 进程内 `2975388c4` ＋ **跨进程文件宿主 `ab0b3ebdb`** | `nt_dialogue_tui.rs`（`ApprovalFile`/`sweep_approved`） |
| P0-3 熔断＋预算＋用量 | ✅ `04ffce277` ＋ token/duration `93dac238e` | `nt_neocode_breaker.rs` |
| P1-1 检查点 | ✅ `bf87103e7`（`/checkpoint`＋`/resume`） | `nt_tui_app.rs:512/529-530` |
| P1-2 输入簇 | ✅ 证据门 `518b5b6ea` ＋ keymap `3ceae0614` ＋ vim `fd5d12920`/`0b6f469e7`/`e402616f3` | `nt_neocode_input.rs` / `nt_neocode_keymap.rs` |
| P1-3 Kitty 发射 | ✅ `d436c74f3`（163B APC 机证） | `nt_neocode_kitty.rs` / `img_stage` |
| P1-4 `--max-rounds` | ✅ 10-19 回退注记 `e2814dcfb`（透传前提已证伪） | `nt_neocode.rs` |
| P1-5 migrate 执行段 | ✅ `11a173f86` | `nt_neocode_migrate.rs` |
| 崩溃终态 | ✅ `bdce2feed`＋`2f973795d` | `nt_dialogue_tui.rs` |
| F7 mermaid / F8 LaTeX | ✅ `db9cc5b80`＋`5a65365bc` / `b72b45d96`＋`139b334c6` | `nt_tui_app.rs:3269-3270` |
| CC-H2..H6/H10 | ✅ `139d5b2c6`/`bdcce015d`/`698e7f823`/`b411f25e5`/`d054e5fb9`（注：`139d5b2c6` 标题记「事件 10→**28**」，**当前枚举 33 变体**是其后陆续追加 ⇒ 引用时以枚举实数为准） | `nt_neocode_hooks.rs` / `nt_neocode_skill.rs` |
| CX-X1 / CX-X2 / CX-X3 | ✅ `29480520e` / 免实现 / `6700a1157` | `nt_neocode_permission.rs:380` |
| D1–D11 | ✅ 全部（`e7fb7bef0`…`5e16636b5`） | `nt_neocode_permission.rs` / `nt_neocode_agent.rs` / `nt_neocode_config.rs` |
| T1–T10 | ✅ 全部落码（`552ab6832`…`3f1c2fe32`），仅留各设计 defer 残差 | `crates/nt-neocode-rules/` |
| 能力树/技能审计 selftest | ✅ G1=G2=G3=1 | — |

### 3.2.1 域内零消费普查（F9，2026-10-20 代码面实测）

**方法**：域内 401 个**唯一名** `pub` 项（`nt-neocode-rules` 43 文件 ＋ `nt_io_neocodex` 22 文件）
逐个做**全仓引用计数**（同文件自用计 0）⇒ **396/401 有消费者**（接线率 98.8%）。

**零消费者 5 项**（其中 3 项是**对外能力面** ⇒ 已按仓内惯例标 `nt-unwired-spec` 登记）：

| 项 | 位置 | 性质 | 处置 |
|---|---|---|---|
| `AcpNotification` | `nt_io_neocodex/acp.rs:27` | 对外面（ACP 通知） | ⛔ 已标未接线规格 ⇒ **ACP 面全仓零消费**（编辑器接入未挂载，呼应 T7「六候选全不挂」） |
| `run_stdio` | `nt_io_neocodex/acp.rs:125` | 对外面（ACP stdio 入口） | ⛔ 已标未接线规格 ⇒ **ClaudeCode 同族「编辑器经 ACP 接入」通道未开** |
| `run_parallel` | `nt_io_neocodex/subagent.rs:217` | 对外面（子代理并行） | ⛔ 已标未接线规格 ⇒ 子会话面未开（裁决 N3「继承式权限」也未落到此面） |
| `is_armed` | `nt_neocode_input.rs:392` | 状态访问器 | ⛔ 已标未接线规格 ⇒ armed 状态**已实现但无人咨询**（DSH-TUI `--armed` 语义只落了状态） |
| `undo_depth` | `nt_neocode_vim.rs:148` | UI 徽访问器 | ⛔ 已标未接线规格 ⇒ 文档承诺的「撤销深度 UI 徽」未实现、测试也未引用 |

⇒ 登记方式：`nt-unwired-spec` 标记（⛔ 勿删）＋ `plugins/scripts/unwired-spec-baseline.txt`
**190 → 195 显式登记**（带日期实测 + 逐条勿删理由）⇒ 未接线面**从隐形变可见**，
且门账不静默堆积（基线改 194 ⇒ 门红 rc=1，变异自检已证）。

### 3.3 DSH-TUI 吸收：取了什么 / 明示未取

- **取（3 机制，MIT，零逐字复制、0 clone）**：①碎片输入重组＋**六分支证据门** ⇒ `nt_neocode_input`（713 行/15 测）；
  ②跨 agent 会话导入的**确定性幂等**（UUIDv5＋`\u{1f}` 分隔）⇒ `nt_neocode_migrate`（600/15）；
  ③ctx 条＋TPS 表 ⇒ `nt_neocode_status`（373/14）。
- **明示未取**：整个 React/Ink 渲染器（⛔ 第三渲染器禁令）· 上游「O(visible window)」量化声明（不可移植）·
  导入**执行段**（当时只交付规划层＋只读枚举，后由 `11a173f86` 关）· `neocli run` 未驱动 `run_tui_session` ·
  只声称 SGR 鼠标（X10→Unrecognized）· `classify_csi` 只解析首条 CSI · `--armed` 语义简化。
- **边界**：MIT 可取码但零逐字；同名陷阱（避 `nt_cli`）；**该族路径已于 10-18 全删**（T10 `3f1c2fe32`），
  现役入口＝bin `neocode`（源 `neotrix-core/src/bin/nt_neocode.rs`）＋crate `nt-neocode-rules`
  ⇒ 2026-10-21 订正：原文写的 `nt-neocode` 既非 bin 名也非 crate 名，已改；
  上游 1,692 commits（10-12 快照，`ABSORPTION-DSH-TUI-2026-10-12.md:18`）与 1,716 commits（10-15 快照）不同
  ⇒ **全篇统一引用 10-15 快照（4.6k★／1,716 commits）并带日期**。

---

## 4. 与 ClaudeCode / dsh-TUI / Codex / OpenCode 的成熟度结论

> **🖊️ 2026-10-20 自助裁决**：§3.1 的 A/C/E 组开放项已由
> `docs/architecture/misc/governance/ADJUDICATION-2026-10-20.md` 逐条裁决
> （N1–N7 架构级、F1–F10 特性级）⇒ §3.1 原判保留，**执行以裁决书为准**。

| 维度 | neocode 今日 | 竞品位置 | 结论 |
|---|---|---|---|
| hooks 事件面 | **33 变体齐 CC**，但 27 留表（无触发点） | CC 33 事件全有触发 | **表齐、触发不齐** ⇒ 差在「触发点密度」 |
| 权限求值 | 两级求值（跨表序 × 表内 last-match）＋`external_directory` 独立键＋Ask 三态＋`--auto` | OC-1/OC-2/OC-4/OC-5 全有 | **持平**（CC 的「裸名 deny 即移出上下文」未接） |
| 沙箱×审批 | `ApprovalPolicy` 四档（Untrusted/OnRequest/OnFailure/Never）＋sandbox 透传 | CX-1 12 格矩阵 | **形态有、组合覆盖未逐格机证** |
| agent 画像 | `AgentProfile`（mode/permission/model/steps/hidden/color）＋`builtin_profiles` | OC-6/OC-7 | **表有**；描述过滤＋steps 执行面未接 |
| 审批宿主 | 进程内 TTL ＋**跨进程批准档案**（`ab0b3ebdb`） | CC 文件改批准 | **持平偏强**（有跨进程实现） |
| 图形/渲染 | Kitty 真发射（163B APC）＋画廊＋mermaid/LaTeX 文本 tier；**Sixel 缺** | dsh-TUI 预算＋回退律 | **领先**（dsh-TUI 明确不吸图像管线） |
| 终端分级 | ratatui-image 14 端矩阵＋T0 分级＋保守 query 律 | — | **领先** |
| 完成定义 | doom 只观测不阻断；**done 无背书门** | dscode auditor 背书才 done | **落后**（唯一实质功能缺口） |
| 服务形态 | 无 daemon | OpenCode daemon＋API / dscode 常驻 | **落后**（架构未决策） |
| 真机验证 | 多格未跑（需物理终端/鼠标/网络） | 竞品真机为常态 | **落后**（环境受限） |

**⇒ 结论**：neocode 在**规则面/门控面/渲染面**已与 ClaudeCode·Codex·OpenCode 公开形状**持平或领先**；
差距集中在三处：**① 事件「有表无触发」**（hooks 27/33）**② 架构未决策项**（daemon / 消息分支 / 子会话权限域）
**③ 环境与背书**（真机格、done 背书门）。**这三类都不是「再加个功能」能关的** —— 前者要触发点密度、
中者要架构裁决、后者要物理环境。

---

> **2026-10-21 晚：技术裁决已出** ⇒ `NEOCODE-ADJUDICATION-2026-10-21.md`（F1–F5 架构形态 · B1–B8 接线 · A1–A4 门体系 ＋ 四支柱长期路线 ＋ 复审触发器总表）
⇒ 演进路线见 `NEOCODE-EVOLUTION-ROADMAP-2026-10-21.md`；本篇的「待裁决」字样**以裁决书为准**。

## 5. 建议波次（下一窗可直接接）

1. **波次 1（零风险·防重复优先）**：把 §3.2 的陈旧 open 行在审计/计划/基准三文档里**就地勘误**
   （跨进程 TTL、崩溃终态、F8、审计 §2 矩阵差列、neocli 总表过期行）—— 只改文档、不碰代码，
   收益是**下一窗不会重复做已关的事**（本轮已实测踩过 3 个「以为 open 其实已落」的坑）。
2. **波次 2（小改动·真接线）**：D7 描述过滤（deny 即隐藏）＋ OC-7 主会话 steps 接线 ＋ W1-I3 缩略图
   —— 都是「表已有、缺消费」的一格。
3. **波次 3（需裁决）**：daemon/服务形态、消息分支 fork、子会话权限域、W8 parity ②–⑥ —— 先出裁决文档，
   再排期（**不要先写码**）。
4. **波次 4（环境）**：T1-2/T1-3/T1-4/T1-5/T2-3/T6 真机格 —— 需物理终端，集中一次做完并贴输出。
5. **不做（已裁，勿捡起）**：W5（书面不做）· CC-H7/H8 之外的 skill 家族扩张 · React/Ink 渲染器 ·
   跨端动作层（Tier4 已裁）· plan 输出例外口（宿主定后再排期）· `effort` 草稿（无执行面不接）。
