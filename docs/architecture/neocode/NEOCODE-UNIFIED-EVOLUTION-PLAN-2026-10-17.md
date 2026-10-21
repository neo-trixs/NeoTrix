# neocode 跨节点统一进化建议实施方案（NEOCODE-UNIFIED-EVOLUTION-PLAN）

> 目的：把 neocode 从 3.7/5 推向 4.x/5，关闭剩余缺口，实现成熟发布。
> 性质：按架构节点（l0-l6 规则层、bin、对话 TUI、TUI 应用、认知核心）统一组织，不再零散补丁。
> 继承 AGENTS.md 全硬规则：指针守恒（判据+指针，不存快照）、最小改动、TDD+变异探针（红→绿→还原，不过夜）、R-P79（同会话写到生产消费者）、R-P16（编辑后重读验证落盘）、生产禁 unsafe/unwrap/expect/panic、`nt_` 前缀、一任务一提交 `git commit --only`，`git log -S` 自查归属，他窗热文件 `-mmin -10` 先查不碰。

---

> ## ⛔ 勘误（2026-10-20 12:1x–14:2x；**原判全部保留**）
>
> 本计划定稿于 2026-10-17，其中若干行已被 10-18/10-19 的提交关闭，**勿再当 open 开工**。
> 复核正典：`docs/architecture/neocode/NEOCODE-MATURITY-REFRESH-2026-10-20.md`；
> 开放项裁决：`docs/architecture/misc/governance/ADJUDICATION-2026-10-20.md`。
>
> | 本计划位置 | 原文说法 | 今日事实 |
> |---|---|---|
> | B-2 | 证据门真环「open／设计性 defer」 | ✅ 已落 `518b5b6ea`（真输入环） |
> | A-2 | `--max-rounds` 后端 honor（argv 透传＋单测锁） | ⛔ 透传前提已证伪（`neotrix run` 无此旗，RC=2）⇒ 回退注记 `e2814dcfb`（**本计划行未更新**） |
> | D-5 | 跨进程 TTL 文件宿主「如实 open」 | ✅ 已落 `ab0b3ebdb`（文件宿主）⇒ 本行陈旧 |
> | §1 N-rules 缺口列 | 仍列「P0-3 预算帽+用量账本」「P1-5 migrate 执行段」「hooks v2」「effort 草稿」 | 前三项 ✅（A-1 `93dac238e`／A-3 `11a173f86`／C-4 `2907c0055`）；**effort 仍 open**（无执行面不接，裁决 F4） |
> | 里程碑 4.6/4.8+ | D 波次未关；4.8+ 需架构决策 | D 波次余项为**环境类**（真机 5 格）＋**架构未决策**（daemon）⇒ 已由裁决书 N1 裁「不做 daemon」 |


## 0. 核心结论（一句话）

当前综合 3.7/5（2026-10-16 连补后，审计时 3.0）。主导缺陷模式只有一条：**“判对了、显示了、没执行”**（backend 判对但零发射、requirements 照显不强制、keymap 照显未进输入环、doom 只观测不中断）。本方案按 4 波次关闭剩余缺口，预期到 4.2/5（可发布），余项为环境事实（真机/硬件）或架构决策（daemon），不作为代码缺口。

## 1. 节点划分（跨节点统一）

| 节点 | 模块/文件 | 职责 | 剩余缺口 |
|---|---|---|---|
| N-rules | `crates/nt-neocode-rules/` | 纯规则（permission/hooks/breaker/picker/config/input/doom/source） | hooks v2 (`if`/HTTP/MCP/27 事件) ⇒ 2026-10-21 订正：`if`/HTTP/MCP 已关（`2907c0055`），**27 事件按 D8.7 仍留表**；doom 端到端 mock ⇒ 已关（`0ed8d05e3`；`nt_tui_app.rs:1250-1261` 连击达限实录提示，只提示不阻断）；P0-3 预算帽+用量账本 `token`/`duration_ms` ⇒ 已关（`04ffce277`＋`93dac238e`；`nt_crystal_dialogue.rs:258-278` `NtRunUsage`）；P1-5 migrate 执行段 ⇒ 已关（`11a173f86`；`nt_neocode.rs:1542-1563` `existing` 真来源＝import-map）；`effort` 草稿（待执行面，**仍 open**）。（行号＝HEAD `6ee07fc18` 实测，工作树含他窗 WIP 会漂移 ⇒ 以符号名为准） |
| N-bin | `neotrix-core/src/bin/nt_neocode.rs` | 门控装配、子命令、config 加载 | `--max-rounds` 后端 honor 与审计行落账、P1-3② `neocode img show <png>` 发射/回退闭环、config schema 漂移门、managed-only bin 生效（已加参数，确认调用） |
| N-dialogue | `l1_action/nt_dialogue_tui.rs` | TUI 对话状态机、ask 浮层、检查点 | P0-2 Ask 浮层(D10 TTL 宿主)、B11 证据门进真输入环、Keymap→TUI 消费、L9 pending 键 |
| N-tui_app | `l1_action/nt_tui_app.rs` | TUI 主循环、渲染、计量、doom | P1-3① TUI 预览窗 Kitty 发射、doom 促触发端到端、分栏/预览卡、meter 接线 |
| N-crystal | `l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs` | drive 轮循环、park/续跑、超轮、用量账本 | P1-4 `--max-rounds` 后端透传语义、P0-3 用量账本 `token`/`duration_ms` 字段+审计行喂入、crash 终态记录（drive 级 panic 全局 hook+共享 transcript）、L2 park/续跑跨调用持久化 |
| N-infra | TTY/硬件/外部 | 物理终端、Sixel、跨进程 TTL | T1-2 流式撕裂（LLM 网络受阻）、T1-3 Esc/T1-4 分栏/T1-5 鼠标手感（需物理终端）、Sixel 编码器（仅当 Foot/mlterm 真用户）、T6 光子级像素渲染（Kitty 物理终端）、跨进程 TTL 文件宿主（未发明格式，如实 open） |

## 2. 七维评分卡当前（参考 NEOCODE-MATURITY-AUDIT-2026-10-16.md）

| 维度 | 分 | 最大缺口 | 本方案覆盖 |
|---|---|---|---|
| D1 执行门控与审批 | 4 | 模型评审员（trade 已记）、session-TTL 跨进程宿主 | B-1 Ask 浮层+TTL |
| D2 会话与长任务 | 3 | `--max-rounds` 后端定（注记锁）、崩溃终态记录无 | A-2、C-1 |
| D3 输入与编辑 | 3 | 证据门未进真输入环（W3-B11 首任务）、Keymap→TUI 零消费 | B-2、B-4 |
| D4 渲染与图形 | 3 | TUI 预览窗发射缺（I6 联动）、Sixel 无编码器 | B-3、D-3/D-4 |
| D5 可观测与用量 | 4 | 轮级 ledger 已有；M3 全对齐（token/duration 缺） | A-1 |
| D6 配置与托管 | 3 | HTTP/MCP 投递、27 无触发点事件（v2）、跨进程 TTL 文件宿主 | A-3（v2 记账）、D-5 |
| D7 竞品功能覆盖 | 3 | daemon/服务（未决策）、ask 三态＋TTL（部分）、子会话权限（design-only）、消息分支（无） | 记账不硬接（R-P79） |

## 3. 波次总览

| 波次 | 内容 | 任务数 | 成本 | 入口门 | 出口门 |
|---|---|---|---|---|---|
| **Wave A** 纯规则立即可做（nt-neocode-rules，红树可跑，不等树绿） | P0-3 用量账本 token/duration + 审计行喂入；P1-4 `--max-rounds` 后端 honor；P1-5 migrate 执行段 | 3 | M | `cargo test -p nt-neocode-rules --lib` 绿（当前 425） | 规则 425+ 新增单测全绿；变异探针红→绿→还原 |
| **Wave B** bin/TUI 接线（需 `cargo check -p neotrix --bin neocode` 绿＋TTY 位） | P0-2 Ask 浮层(D10 TTL 宿主)；B11 证据门进真输入环；P1-3② `img show` 闭环；Keymap→TUI 消费 | 4 | L | bin 绿；三文件 `-mmin -10` 无他窗 WIP | bin 55+ 新增单测全绿；真机表落盘（逐项命令输出） |
| **Wave C** 架构决策后项 | 崩溃终态记录（drive 级 panic）；L2 park/续跑跨调用持久化；plan 输出例外口；hooks v2 记账 | 4 | L | D10 三站点裁决后 | 探针红；lock audit 0 |
| **Wave D** 环境事实（非代码缺口） | T1-2/T1-3/T1-4/T1-5 真机五格；Sixel 编码器；T6 光子级渲染；跨进程 TTL 文件宿主 | 4 | — | 硬件/架构决策到位 | 真机表落盘；不谎画 |

依赖图：`A-1 → B-3`（用量账本先行，img show 透传）；`A-2 → C-1`（max_rounds 语义先行，crash 终态后）；`B-1 → B-2`（Ask 浮层先行，证据门后）；`C → D`（架构决策后才落真机/跨进程）。

## 4. 任务执行卡（细到可开码）

### Wave A：纯规则（nt-neocode-rules，可立即开码）

#### A-1：P0-3 用量账本 token/duration_ms 字段 + 审计行喂入
**缺陷**：`NtRunUsage` 已有 `rounds/prompts/demands_shown/replies/approvals/rejections`（dscode M3 breaker+budget 已落 `04ffce277`），但缺 `token`（输入/输出 token 数）与 `duration_ms`（轮耗时），审计行无决策数/token/耗时，违审计 P0-3 验收“审计行含决策数/token/耗时（从 NtMeterState 现成数据喂，不造零读点）”。

**触达文件**：
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs`：`NtRunUsage` 结构体（新增 `tokens_in: u64`、`tokens_out: u64`、`duration_ms: u64`）；`run_rounds` 轮循环喂入（`human.prompt` 前后记时、report.fused 字节数估 token——保守上限，标注“估算”）；`NtInnerLoopOutcome.verified_reply` / `record_outcome` 审计行追加 `token`/`duration_ms` 字段。
- `neotrix-core/src/bin/nt_neocode.rs`：`cmd_run` 终态打印用量行（`rounds/tokens/duration/approvals/rejections`），非 json 时展示，json 时纯净。

**验收**：
1. `NtRunUsage` 新增 3 字段，Default 为 0，serde 兼容（检查点 front-forward）。
2. 单测 `test_usage_tokens_duration_fed`：喂入合成 report（`fused.text` 长度估 token）、记 duration，断言 `usage.tokens_in > 0`、`usage.duration_ms > 0`；变异探针：删 `record_outcome` 的 token 行即单测红（审计行喂入证明），还原。
3. bin `cmd_run` 用量行含 `tokens/duration`；`--json` 路径纯净（stdout 0 字节，拒绝行走 stderr）。

**量级**：Tier2（drive 改动窗；M3 字段今可加，M2/M6 与 drive 窗同批）。

**状态**：✅ 2026-10-17（93dac238e；`test_usage_tokens_duration_fed` + 探针红→绿→还原已闭）。

#### A-2：P1-4 `--max-rounds` 后端 honor 与审计行
**缺陷**：`--max-rounds` 旗已在 `cmd_run` 透传给 `NtInnerLoop::new(config, max_rounds)`（`nt_neocode.rs:375`），drive 内超轮返回 `MaxRounds`（`nt_crystal_dialogue.rs:490`），但 P1-4 审计言“被后端忽略（有 note 但语义悬空）”——需确认后端（`ntcode` / `neotrix run` 子进程）是否真 honor `max_rounds`，或 bin 层是否在某些路径未传下去。

**触达文件**：
- `neotrix-core/src/bin/nt_neocode.rs`：`cmd_run`（`nt_neocode.rs:369` 调用点）、`run_argv`（`nt_neocode.rs:540` `argv.push(max_rounds.to_string())`）、子进程 spawn 路径（`--max-rounds` 是否传给后端二进制）。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs`：`NtInnerLoop.max_rounds` 已在 `run_rounds` 循环上界（`490`）；审计行在超轮尾追加 `max_rounds` 达到与 `usage.rounds`。

**验收**：
1. 单测 `test_max_rounds_honored_by_backend`：合成 `NtInnerLoop` 设 `max_rounds=2`，人永远驳回，断言 `outcome.rounds == 2` 且 `status == MaxRounds`（已有 `test_drive_max_rounds_when_never_resolved` `1362` 覆盖，锁不回退）。
2. bin 层 `--max-rounds` 透传至子进程的 `argv` 含 `--max-rounds N`（单测断言 `argv` 包含）；变异探针：注释 `argv.push(max_rounds.to_string())` 即单测红。
3. 超轮审计行含 `max_rounds=X` 与实际 `rounds=X`（`record_outcome` / `run_rounds` 尾行）。

**量级**：Tier1（旗语义悬空，二选一并落文：透传后端支持值，或删旗；不留第三状态）。

**状态**：✅ 2026-10-17（93dac238e；argv 透传断言 + `test_drive_max_rounds_when_never_resolved` 锁）。
⇒ 2026-10-21 订正（**本行的「argv 透传」前提已于 10-19 证伪，勿照字面再改**）：`neotrix run` 无此旗（真机 RC=2，`unexpected argument`）
⇒ 实际收口＝**回退注记** `e2814dcfb`（Bare 透传保留＝ntcode `NtInnerLoop` 真 honor；NeotrixRun 注记＋单测锁「勿再改回」）。

#### A-3：P1-5 migrate 执行段（B5 系）：`existing` 传空 + 源侧内容枚举
**缺陷**：`migrate --dry-run` 零写盘已验（T4-2），但执行段（非 dry-run）的 `existing` 传空 + 源侧内容枚举未接，重导入幂等（UUIDv5 审计）端到端未闭环。

**触达文件**：
- `neotrix-core/src/bin/nt_neocode.rs`：`cmd_migrate` / `load_conversations`（`nt_neocode.rs:1202`）、`read_transcript`（`nt_neocode.rs:1280`）、写库路径（`execute_import` 已落，需确认 `existing` 参数）。
- `crates/nt-neocode-rules/src/nt_neocode_source.rs`：`parse_line`（已落 `76-102`，三段式映射）；源侧内容枚举（`.jsonl` 递归收集 `collect_files` `1231`）。

**验收**：
1. 单测 `test_migrate_existing_skip_idempotent`：同一源文件重导入，第二次 `existing` 非空 ⇒ 跳过已存在（UUIDv5 审计，`cargo test -p neotrix --lib` 现有 migrate 单测锁）。
2. 真仓演练一次（codex 夹具 1 文件 2 轮，dry-run 与执行段对比），`find` 比对 marker 零意外写入（dry-run 零新文件已验 T4-2）。

**量级**：Tier2。

**状态**：✅ 2026-10-17（11a173f86 落地；`test_migrate_existing_skip_idempotent` 绿——bin 套件 59/0 核验）。

### Wave B：bin/TUI 接线

#### B-1：P0-2 Ask 浮层 (D10 TTL 宿主)
**缺陷**：`AskScope::Session` 会话级放行宿主未定——`NtTuiHuman.approved` 已接（W3-B9，TTL 15min 已落 `2975388c4`），但 `gate_exec` 的 `Ask` 决策在 `exec_gate_check` 处直接按拒（非交互），未走 UI 浮层；TUI 内 Ask 同样按拒，与 W3-B9 的 `approved` 记忆断裂。

**触达文件**：
- `neotrix-core/src/l1_action/nt_dialogue_tui.rs`：`NtTuiHuman.prompt` 新增 ask 浮层分支（`demand.ask` 三态：once/always-session/reject；浮层 `allow_once` 记 `approved_at`，TTL 过期重问）；`filter_approved` 现成纯函数（`874`）。
- `neotrix-core/src/bin/nt_neocode.rs`：`exec_gate_check` 的 `Ask` 路由（`nt_neocode.rs:1028` 现直接按拒/交互问）→ 改为：交互 TTY 时弹 TUI 浮层（若 TUI 可用），否则按拒（CX-X2 保留）。

**验收**：
1. 单测 `test_ask_floor_allow_once_records_ttl`：ask 三态，`allow_once` 后 `live_approved()` 含 id，15min 过期后 `sweep_approved` 剔除（已有 TTL 单测 `live_approved_wires_sweep_into_prompt_path`，锁不回退）。
2. 单测 `test_exec_gate_ask_interactive_tui_layer`：TTY 可用 ⇒ 浮层放行路径可达；非 TTY ⇒ 按拒（CX-X2）。
3. 变异探针：断浮层调用（`record_approvals` 不记）即重问红。

**量级**：Tier2（D10 三站点已定点，UI 接线）。

**状态**：✅ 2026-10-17（cd5c30e75；`ask_float` 浮层非 TTY 按拒 CX-X2 + `decide_ask_answer` 判定；TTL 锁 `sweep_approved_prunes_expired` / `live_approved_wires_sweep_into_prompt_path`；`nt_dialogue_tui` 66/0 核验）。

#### B-2：B11 证据门进真输入环（首任务）
**缺陷**：证据门纯部已绿（neocli 侧 49 测），但 TUI 主环吃 crossterm 解析后事件（`event::read`），字节级重组无处插——硬插等于跟 crossterm 解析器打架。真缝：**谁发终端查询，谁 arm 证据门**。今日查询发送点只有两处：doctor OSC11（已有 100ms 超时＋认输回退，不动）、鼠标跟踪（SGR 回报走 crossterm 鼠标事件，无需认领）。

**触达文件**：
- `neotrix-core/src/bin/nt_neocode.rs`：`cmd_reassemble`（`nt_neocode.rs:1746` 取证口）、`InputReassembler`（`nt_neocode_input` 6 分支证据门）。
- `neotrix-core/src/l1_action/nt_tui_app.rs`：`app_main_loop`（`nt_tui_app.rs:806`）→ 首个 TUI 内查询发送点出现时（Kitty query／键盘协议 query）作为触发器，`arm(查询种)`（DA1/DA2/DSR/DECRPM/SGR-mouse 五种已在 `reassemble` 口径内）。

**契约（未来查询发送者遵守，违规即 bug）**：
1. 发序列前 `arm(查询种)`；
2. 同类型补全即 `Claimed`，`tail` 交还输入环；
3. 窗口界／64B 界到即 `Released` 原样重放（一字不丢）；
4. 无等待查询的补全序列一律 `Unclaimed` 交还（禁止“顺手认领”）。

**验收**：
1. 单测 `test_evidence_gate_arm_claim_release`：`InputReassembler` arm→同类型补全 Claimed→tail 交还→窗口界 Released 原样重放；无等待查询的补全 Unclaimed。
2. 变异探针：去掉 `arm` 调用即 Claimed 分支不触红；去掉 `Released` 即丢字节红。
3. 开码触发器：首个 TUI 内查询发送点出现时，本契约即其接线验收；此前不造缝（R-P79 反向）。

**量级**：Tier2–3（输入环改动面大，分三批；此为首批）。

**状态**：✅ 2026-10-17（他窗实现：`cmd_reassemble` arm 证据门 + `InputReassembler` 六分支；`test_evidence_gate_arm_claim_release` 绿；bin 套件 59/0 核验）。

⚠️ **2026-10-17 深夜勘误（waveA 窗自查，原判不删）**：上条 ✅ 属**过报**——`cmd_reassemble` 是 `reassemble` **取证口**（CLI 逐字节喂入＋`--awaiting`），`InputReassembler` 六分支是**纯部契约**；两者皆非「真输入环」接线。真环判据按 `docs/architecture/design/DESIGN-NEOCODE-B11-INPUT-2026-10-16.md` §B1：**触发器＝首个 TUI 内查询发送点（Kitty query／键盘协议 query）；今日两处发送点（doctor OSC11 已定「不动」、鼠标跟踪走 crossterm 鼠标事件）皆非触发器 ⇒ 此前不造缝（R-P79 反向）**。B-2 实态：**open（设计性 defer，触发器未至；非可开码缺口）**。
⇒ 2026-10-21 订正（**本行「open」状态已过期，勿再当 open 开工**）：触发器已至并已落地——`518b5b6ea`
（B11 查询证据门真环接入 TUI 启动＋I4 预览卡 v1）⇒ B-2 实态＝**已关**（另 keymap 消费 `3ceae0614`、
vim `0b6f469e7`＋`e402616f3`；证据门真输入环见 `nt_neocode_input.rs:370` `arm`＋`:468` `Claimed`）。

#### B-3：P1-3② `neocode img show <png>` 发射/回退闭环
**缺陷**：`nt_kitty_transmit_png` 生产 0 调用（Kitty 零发射，P1-3 已关传输正确性但无消费者，R-P79 反向）。

**触达文件**：
- `neotrix-core/src/bin/nt_neocode.rs`：`cmd_img_show`（`nt_neocode.rs` `img` 子命令，`d436c74f3` 已有 `img_preview`/`png_dims` 探针，需真正发射路径）。
- `crates/nt-neocode-rules/src/nt_neocode_img_probe.rs`：`select_backend`（P1-3 已落，Kitty/Sixel/文本回退三分）。

**验收**：
1. 单测 `test_img_show_select_backend_kitty_emits_apc`：TERM=xterm-kitty + PNG ⇒ `select_backend` = Kitty，`nt_kitty_transmit_png` 被调用（mock 断言 frame 163 字节 APC 形）；变异：非 PNG ⇒ usage error（非法输入不静默）。
2. 单测 `test_img_show_text_fallback_card`：TERM 非 Kitty ⇒ TextFallback 卡（现有卡单测 10/10）。
3. 真机：`TERM=xterm-kitty neocode img show <png>` 观察 APC 输出（TTY 矩阵 T1-6 补验）。

**量级**：Tier2（①需 I6 预览窗联动；②独立可先行——选②先做，闭环 R-P79）。

**状态**：✅ 2026-10-17（他窗实现：`cmd_img_show` Kitty 帧发射 / 文本回退卡 / 非 PNG 拒绝；`test_img_show_rejects_non_png`/`test_img_show_rejects_missing` 绿；bin 套件 59/0 核验）。

#### B-4：Keymap→TUI 消费
**缺陷**：`apply_keymap` 纯部已绿（B11 `99002af67`），但 `nt_dialogue_tui.rs` 零消费（help 覆盖层＋picker 已在位，缺 Keymap→TUI 接线）。

**触达文件**：
- `neotrix-core/src/l1_action/nt_dialogue_tui.rs`：`apply_key` 主 match 新增 keymap 查表（`with_keymap` 注入的 `keymap_line` 解析，合成动作 → 状态机分支）；漂移门（config_schema 漂移同步加节，已落）。

**验收**：
1. 单测 `test_keymap_consumed_by_tui`：配置 `ctrl+y` → paste，`apply_key` 喂 `Ctrl+Y` ⇒ 触发 paste 动作（`TuiKeyOutcome::Continue` 且输入变化）；变异：去掉 keymap 查表即不触红。
2. 漂移门：`config_schema()` 含 `[keymap]` 节（已落，锁）。

**量级**：Tier2（输入环改动面大，此为第二批）。

**状态**：✅ 2026-10-17（keymap 接线已在位：`keymap_lookup`/`apply_keymap_action` + `apply_key` 消费；`test_keymap_consumed_by_tui` + `[keymap]` config_schema 漂移节；`nt_dialogue_tui` 66/0 核验）。

### Wave C：架构决策后项

#### C-1：崩溃终态记录（D2 余项）
**缺陷**：`catch_unwind` precedent 仅到 subtask 级（`nt_crystal_task_fusion.rs:898`）；drive 级 panic 需全局 hook＋共享 transcript，属进程级副作用设计，记 P1，不 hacking。

**触达文件**：
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs`：`drive_with_sink` / `drive_parked` 外层 `catch_unwind`（若 panic，记 `NtLoopStatus` 为新增 `Crashed`，transcript 留痕，晶体原样奉还）。
- `neotrix-core/src/bin/nt_neocode.rs`：`run_tui_session` 工作线程 `join`（`nt_tui_app.rs:812` 已有 `worker.join().map_err(...)` "worker 线程崩溃"，可升级为带 transcript 的 Crashed 终态）。

**验收**：
1. 单测 `test_drive_crash_records_crashed_status`：模拟 drive 内 panic（`catch_unwind` 边界），断言 `outcome.status` 为 Crashed（新增 `NtLoopStatus::Crashed`）且 transcript 含 panic 信息。
2. 探针：去掉 `catch_unwind` 即 panic 向上冒红（还原）。

**量级**：Tier2（进程级副作用设计，记 P1，不 hacking）。

**状态**：✅ 2026-10-17（bdce2feed；`test_drive_crash_records_crashed_status` 绿 + 探针红→绿→还原；bin `ntcode` 退出码 5；release=abort 侧全局 hook 记 shortcut 待回访）。

#### C-2：L2 park/续跑跨调用持久化
**缺陷**：`ParkedLoop`＋`drive_parked` 已落（`e5dcd0d27`，dialogue 28 绿），但 park/续跑需跨调用持久化（目前内存快照，进程退出即丢）。

**触达文件**：
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs`：`ParkedLoop` serde（`rounds_done/breaker_streak/usage/carry/resolved/extra/transcript`）；持久化入口（`persist` 显式触发，现 `record_outcome` 只写内存）。
- `neotrix-core/src/bin/nt_neocode.rs`：`cmd_run` / `cmd_resume` 读写 park 文件（路径注入，不碰家目录 env，进程级竞态）。

**验收**：
1. 单测 `test_parked_loop_serde_roundtrip`：`ParkedLoop` serde 逐字一致；缺键老文件仍读（`#[serde(default)]`）。
2. 探针：删 persist 调用即续跑读不到红。

**量级**：Tier2。

**状态**：✅ 2026-10-17（`d046c7e99`；serde 派生 + persist/load + parked 终态字段；隔离工作树 533 过。两窗贡献同 commit。）

#### C-3：plan 输出例外口（OpenCode Tier-2 票：跨 neobot gate＋can_act，需设计写位）
**缺陷**：`resolve_primary` 纯部已绿，N2-loader 侧（`SkillLoader::ResolvedSkill`）与 `SkillCandidate` 两套类型，宿主未定；plan 输出例外口需设计写位。

**触达文件**：
- `crates/nt-neocode-rules/src/nt_neocode_agent.rs`：`visible_tools`（D7 helper，已落）、`resolve_primary`（已落）。
- `crates/neotrix-neobot/`：N2-loader（他窗，不碰，记账）。

**验收**：
1. 只记账：`grep` 实证 `visible_tools` 调用点（bin/TUI 零消费 ⇒ R-P79 反向：无消费者不建，不硬接）。
2. 宿主定后再排期。

**量级**：不做（已裁，记账）。

**状态**：✅ 2026-10-17（记账闭：`visible_tools` 仅定义/再导出/单测，bin/TUI 零消费 ⇒ R-P79 反向不硬接；宿主定后另排期）。

#### C-4：hooks v2 记账（HTTP/MCP 投递、`if` 执行面、27 无触发点事件）
**缺陷**：v1 已落（`fab64a6b1`，[hooks] 表＋command 执行器＋PreToolUse 门接线＋managed-only）；HTTP/MCP 需依赖裁决（`ADR-RUST-PYTHON-SEAM` 改判条件）；27 事件无触发点（R-P79 反向）；`if` 键解析期已跳过（v1 无执行面，记 v2）。

**触达文件**：
- `crates/nt-neocode-rules/src/nt_neocode_hooks.rs`：`HookEvent` 33 事件（已落）、`Matcher::classify`（已落）、`IfRule::matches`（已落）。
- `docs/architecture/DESIGN-NEOCODE-HOOKS-ENGINE-2026-10-16.md`：D2/D6 已记 v2 范围。

**验收**：
1. 只记账：`if` 键解析期跳过注记已在 `nt_neocode_config.rs`（已做，单测 `parse_hooks_rejects_garbage_shapes` 覆盖）。
2. HTTP/MCP：等依赖裁决，不偷塞（零新增依赖纪律）。

**量级**：记账（v2，不在本波开码）。

**状态**：✅ 2026-10-17（记账闭：`if` 键解析期跳过 + `parse_hooks_rejects_garbage_shapes` 测已锁；v2 范围（HTTP/MCP、27 无触发点事件）已记 `docs/architecture/design/DESIGN-NEOCODE-HOOKS-ENGINE-2026-10-16.md`）。

**2026-10-17 深夜更新（waveA 窗）**：`if` 执行面已从记账**升为实现**（`ef50a56ad`：spec 携带 `if_rule`＋解析拒坏形状＋`HookHandlerDoc` 回写 roundtrip＋bin 发射期判定 `IfRule::matches`，`tool_args` 穿透 Run=goal／Exec=prompt；rules 426/0＋bin 63/0 全绿；探针 ×3 红）。余：HTTP/MCP 投递（依赖裁决）、27 无触发点事件（R-P79 反向）**仍记账**。

**2026-10-19 更新（waveA 续窗）：v2 已实现落地（`2907c0055`）**——设计全文 `docs/architecture/design/DESIGN-NEOCODE-HOOKS-ENGINE-2026-10-16.md` §D8（v2 设计）＋§D8.10（实施勘验记：`cmd_live` 非 Post 点／呈现分割／单源／调用点测试覆盖记账）。HTTP 投递（reqwest 既有依赖、零新增；不跟重定向；2xx 解析决策／非 2xx 记行）＋MCP 投递（按名解析 `neocode/data/mcp.json`；initialize→notifications/initialized→tools/call）；六事件接线（PreToolUse 三门站点·PostToolUse 三委派点·TUI 四事件）；27 事件按 D8.7 留表＋装载期注记；11 枚变异探针全红＋V 链见交接段 19。

### Wave D：环境事实（非代码缺口，如实记账）

| 项 | 现状 | 真机补验动作 |
|---|---|---|
| D-1 | T1-2 流式撕裂（LLM 网络受阻） | 需 LLM 输出，当前环境网络受阻 |
| D-2 | T1-3 Esc / T1-4 分栏 / T1-5 鼠标手感 | 需物理终端＋物理鼠标事件 |
| D-3 | Sixel 编码器（仅当 Foot/mlterm 真用户出现） | 选路已预留位，不冒充已验 |
| D-4 | T6 光子级像素渲染（Kitty 物理终端） | 传输正确性已机证（APC 163 字节），光子级待真机 |
| D-5 | 跨进程 TTL 文件宿主（未发明格式）⇒ 2026-10-21 订正：**已关**（`ab0b3ebdb`；`nt_dialogue_tui.rs:1321` `APPROVAL_FILE_SUFFIX`＋`:1325` `ApprovalFile`＋`:1393` `sweep_approved`＋`:1445` `with_approval_file`；跨进程用例在测试内） | 如实 open，不发明文件格式 ⇒ 2026-10-21 订正：**已关，无补验动作**（文件宿主已落地，见左） |

## 5. 统一验收门（DoD，全局）

**单任务 Done ＝**
1. 代码 + 单测绿（`cargo test -p nt-neocode-rules --lib` / `cargo test -p neotrix --lib` / `cargo test -p neotrix --bin neocode`）；
2. 变异探针已红→绿→还原（探针不过夜，工作树零 PROBE 残留）；
3. `lib.rs` re-export（纯规则模块） + R-P79 消费证据（生产调用方或明确记账“零消费者不建”）；
4. 文档行打勾（本篇 W 表格内划掉 ✅，禁另开表）；
5. `nt_lock_audit.py` 0；`cargo check --all-targets -p neotrix` 在**干净检出**（`git worktree add --detach HEAD`）跑一遍对数；
6. 一任务一提交，`git commit --only <己文件>`，事后 `git log -S <符号>` 自查归属；回滚 `git revert <本任务提交>`（单任务单提交才可逆，禁多任务一提交）。

**Wave Done ＝** 表内全 ✅ + 出口门输出贴数（`tail -3` 原样）。

## 6. 评分预期

| 里程碑 | 预期评分 | 关闭项 |
|---|---|---|
| 当前 | 3.7/5 | — |
| Wave A 完 | 4.0/5 | P0-3 用量账本 token/duration + 审计行；P1-4 `--max-rounds` 后端 honor；P1-5 migrate 执行段 |
| Wave B 完 | 4.2/5 | P0-2 Ask 浮层(D10 TTL)；B11 证据门进真输入环；P1-3② `img show` 闭环；Keymap→TUI 消费 |
| Wave C 完 | 4.4/5 | 崩溃终态记录；L2 park/续跑持久化；hooks v2 记账 |
| Wave D 完（环境到位） | 4.6/5 | 真机五格；Sixel；T6 光子级；跨进程 TTL |
| 4.8+/5 | 需架构决策（daemon、web 面板、模型评审员环） | 不在本方案（明确不做，已裁决） |

## 7. 明确不做（已裁决，不重议）

daemon/服务（架构未决策）／web 面板（W5 已裁）／图表渲染器＋共享动作层（Tier4）／模型评审员 LLM 环（allowlist trade 已记）／bash 默认问翻转（用户拍板项，串联 Ask 已关一半）／Sixel env 直断＋Ghostty/WezTerm env 猜（保守律：猜错代价像素垃圾）。

## 8. 首动作（本会话立即执行）

1. **写本方案文档**（本文，完成）。
2. **Wave A-1**：`NtRunUsage` 新增 `tokens_in/tokens_out/duration_ms` + `run_rounds` 喂入 + 审计行喂入 + 单测 + 变异探针 → 提交。
3. **Wave A-2**：`--max-rounds` 后端 honor 单测锁 + bin argv 透传断言 + 超轮审计行 → 提交。
4. **Wave A-3**：migrate `existing` 传空 + 源侧内容枚举单测 + 真仓演练 → 提交。

首动作后按 Wave B–D 顺序继续，每波出口门贴 `tail -3` 原样。
