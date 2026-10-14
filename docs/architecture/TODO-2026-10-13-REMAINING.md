# 后续 TODO 清单（2026-10-13 晚，`963353b72` 之后）

> 状态基线：H-A/WIRE-1/3 + H-B 已封顶（`963353b72`）；antibody 纯层已封顶（`42b94d7e5`）；
> DSH 仓干净 + 全绿（196 files / 1848 tests）。本清单只收**未闭环**项，每条带判据。

## P0 —— 本窗可直接闭环

### T1. hold 两文件提交 ✅ 2026-10-13 晚闭环（`ba1ba6327`）
- R0-1 Bearer 门 + dsh schemas，feature `gateway-http` 下 4 单测绿，变异（恒放行）见红还原，归属自查干净。
- 文件：`crates/neotrix-neobot/src/nt_gateway/mod.rs`（+331/−0）、`nt_http_engine.rs`（+60/−1）。
- HOLD 已解除：他窗配对主体已入库（`db7584343`，`PairingBooth` 在 HEAD）；diff 无 pairing/hotplug 他窗未提交 hunk（`grep -iE 'pair|hotplug'` 命中全是我方 `他窗 M4 行不动` 集成行）；gateway 零删除行。
- 判据：`cargo check + cargo test -p neotrix-neobot --lib nt_gateway/nt_http_engine` 绿（R0-1 的 4 单测 + 变异证据此前已备）→ `git commit --only` 两文件 → `git log -S` 归属自查。

### T2. O4 ledger 真值链验证 ✅ 2026-10-13 晚闭环（`e2e-o4` 沙箱真轮）
- 结论：**写链全通，非接线缺口**。`neobot acp` 沙箱真轮（relay glm-5.3-flash，
  `stopReason:end_turn`）→ SQLite ledger 真行：
  `engine:http / glm-5.3-flash / in:3650 / out:174`，`neobot ledger --json` 显示正常。
- 前次“0 行”定性为**查询侧 artifact**（错库/错表/错时机三选一），不立修线票。
- 附带缺口（不阻塞，转 T3/H-E）：`cost_usd: 0.0`——价表无 `glm-5.3-flash` 定价，
  `measured=false`。H-E 价表接线时把 relay 常见模型价补进 `PriceRegistry`。

### T3. H-C / H-E 内环接线 ✅ 2026-10-13 晚闭环（`c159a9ad4`）
- H-C 终局返工（上限1）+ H-E 运营价表优先记账；双变异见红还原；全量 977+3他窗红。
- deadline 调用点接线未做：`run_with_deadline` 需调用方定超时，配置无旋钮，硬编码魔法数更坏 → 另立票（T11）。
- 纯件：`report_missing`（H-C）、`run_with_deadline` + `PriceRegistry`（H-E），单测绿，`20fe64012` 已入库。
- 待做：`run_loop` 里挂两处（终局报告缺段提示；deadline 超时转 Waiting + 价表成本估算），各配守门单测 + 变异。
- 判据：同 H-A（双变异见红还原）。

## P1 —— 需先重建 spec（压上下文压掉了原文）

### T4. H-D run-facts ✅ 2026-10-14 闭环（A `0e6099aef` + B `bb0ad3381` + C `4b4150517`）
- A：`RunFacts` 纯件 + `run_facts` 表 + 终态落库（用量加总/工具链原文序），守门+双变异。
- B：`create_baseline`/`changed_files`（stash create 前后沿）+ 真 git 夹具双单测 + 双变异；untracked 不进快照（诚实边界落文档）。
- C：`neobot facts show/diff` 只读双命令，沙箱三路径验证（文本/json/missing 显式错）；顶层 `run` 已被跑轮占用，故用 `facts` 名。
- 未做：回放执行（票据：只读先行）。
- 接地结论（只读探索 ses_eca0a5b）：`RunRow` 仅 8 字段、无 model/tokens/时长/工具链是**刻意缺口**
  （`trace_does_not_invent_per_run_cost` 立规：ledger 无 task_id 外键）；活事实在 `LedgerEntry`
  但无法归轮；全仓唯一 `git stash create` 命中即本线索。
- 最小实现（三件解耦）：A. 纯件 `RunFacts` + sidecar record（不碰 ledger 表）；B. run 前后
  `git stash create` 快照 hash+清单对照；C. 只读 `neobot run show/diff`（复用 run_trace），不做回放执行。

### T5. H-F phone 对齐验证（静态 ✅ `4f2305d15`；真机待设备）
- 静态：approve 不回显码（网关 e2e）+ ACP 帧键锁定 + 既有 stopReason 映射；双变异见红。
- 待：真机三路径（截图/录屏/字节比对）+ render_usage golden（既有单测已钉，不重复）。
- 接地结论（只读探索 ses_eca0a5b）：手机渲染层**不在仓**；三端现形不等——网关 SSE
  `choices[delta]+turn.delta/done` vs ACP `session/update{agent_message_chunk}` vs
  `render_usage` 纯文本看板；`stopReason<->done` 映射在 ACP-MAPPING。
- 最小验证法（真机前）：① 三源 golden 冻结（pair start/approve 示例、`render_usage` 样例、ACP 样例帧）；
  ② 纯函数断言同语义字段逐字节等；③ `display_width` 视觉宽度；④ 齐了再上真机三路径。
- 仅存线索：方法为“`git stash create` 基线快照法”。推测是 run 事实记录（模型/tokens/时长/工具链）+ 基线对照，但**不猜**。
- 待做：URL-only 重吸 yoagent 相关段 → 重建 H-D 卡 → 纯件先行 → 接线票据。
- 判据：吸收账 + 纯件单测 + WIRE 票据（同 antibody 章法）。

### T5. H-F phone 对齐验证（spec 重建 → 验证）—— 见上（已合并接地结论，旧条作废）

### T6. antibody WIRE-2/4 收尾 ✅ + 残留关闭（ReviewGate 落盘 + 合并判死）
- 认领簿落盘（`antibody_claims` 表 + 整存整取）+ `select_exportable`；三变异见红还原；全量 982+2他窗红。
- 残留关闭：`review_gate` 表（三态全持久，held 丢行翻转 exportable 即门）+ 后写赢判死（软状态，注记进模块头）。
- 未做：并发写合并语义（现隐式后写赢，另立票）；ReviewGate 集合落盘（仍进程内）。

### T11. deadline 超时旋钮 ✅ 2026-10-14 闭环（`9c95ff3fb`，判调用方常量）
- 35 构造点 + serde 坑 + 两 site 不同限时 ⇒ 不塞 Config。
- 三件：① `timeout_secs_from_env` 共享（provider 路径此前写死默认，env 旋钮静默失效）；
  ② `spawn_deadline_cancel` 看门 + `prompt_deadline`（30min/env 1..7200），ACP 接线 5 行；
  ③ 网关判 blocked（单调用不收 token，trait 爆炸不值；per-hop 已有 ureq 超时 + max_steps）。
- 验证：三单测 + 三变异见红（早退无独立变异——与终态检查收敛，注记）；残留：ACP 调用点无集成守门（已披露）。
- `run_with_deadline` 需调用方定超时，`NeobotConfig` 无该字段。待设计：加字段（构造点爆炸，需数全）或调用方常量（魔法数）。
- 判据：旋钮有主 + ACP prompt worker 接线 + 超时转取消单测。
- 现状：WIRE-1（失败分类）+ WIRE-3（turn 注入）已随 H-A 合并接线落地。`ClaimBook` 纯内存（进程重启丢），`ReviewGate` import/export 无调用方。
- 待做：认领簿落盘（`nt_store` 新表或 sidecar 二选一， peer 读 fix 跨进程才成立）；导出只放有 fix 非待审（审查门消费）。
- 判据：重启后 fix 可见单测 + 导出谓词单测。

## P2 —— 有明确阻塞原因的延期项

### T7. P0-5 同调用去重 ✅ 全闭环（核心 `c02ddb3fc` + 中继验证 2026-10-14）
- 中继验证（`/tmp/e2e-t7` 沙箱，glm-5.3-flash 真轮）：模型 tool-loop 病理复读同 `pwd`，
  steps 表见**每轮 1 真执行 + 3 跳过复用**（`duplicate skipped` 行在库，不是在日志里）。
- 成本诚实注：省的是执行（时间/副作用），token 不省（复用输出仍进上下文）；轮次未收尾
  （小模型复读停不下来，被 timeout 杀，任务留 running —— 机制无责，模型纪律问题）。
- 花费：约 17k in / 2k out，可忽略。
- 内环轮级去重（审计照写/跳过复用 ok 输出/Status 豁免/失败不复用）+ 守门（FS 计数 + steps 精确断言）+ 双变异。
- 接地结论（只读探索）：gate 无状态看不见同轮历史、工具层已付成本 —— 内环是唯一正确层。
- 未做：中继真轮去重行 + 成本对比（判据，需预算）。
-  blocked：需中继验证预算；`nt_agent.rs` 我方刚提交，需凉。
- 判据：中继真轮去重行可见 + 成本对比。

### T8. U3/U4 ✅ 全闭环（`657f67509` 验证交 + 改名 `d538588fe` 已含迁移）
- lib 绿后 bin 27 绿 + 双变异 + 沙箱三路径；改名时 U3/U4 代码随文件同迁，
  另修一次 label 诚实化（变异覆盖）。本项关闭。
- U3：resolve 翻转（json 主）+ set_preset 改 json 合并（坏文件拒绝覆盖，他人文件不重建）+ 旧 repair 测试反转 + merge 保持测试 + display 加 effective 行。
- U4：Doctor 主名改 `env`（`doctor` 留可见别名过渡）+ 输出头同步。
- 阻塞：`neotrix` lib 他窗 credit WIP 四处 E0063（`nt_dispatcher_core.rs:756` + `nt_reason_entry.rs:51/105/121`），bin 测编不过。只报不碰；绿后跑 `cargo test -p neotrix --bin neocli` + 沙箱三路径再交。
- 未提交文件：仅 `neotrix-core/src/bin/nt_neocli.rs`（他窗 6 文件不动）。
- 现状：U0 只落了预设回退链 + `env` 别名；`config.json` 主源写路径未做。
- 判据：`neocli config` 写主源 + 旧 `doctor` 名让路单测。

### T9. spike verdict ✅ 全闭环（`8ea78b597`）
- **T9-sign 接线完成**（2026-10-14）：core lib 绿后接线。
  - `main.rs`：`updater_keygen` + `updater_sign` commands 注册到 invoke_handler。
  - `tauri.conf.json`：`plugins.updater` 段（公钥 + endpoints + installMode）。
  - `Cargo.toml`：`tauri-plugin-updater = "2"` 依赖 + `neotrix` core（features: desktop）。
  - `mod.rs`：`KeyInput`/`ArtifactInput` 导出补全。
  - 7 测试全绿 + 编译通过。私钥存 `config/updater_private.pem`（gitignored）。
- GUI verdict：`NEEDS-DISPLAY`（有屏机跑 `ping` + `get_surfaces`）。
- serve 接线 ✅（`0ee51a144`）：网关 `--auth-file` → R0-1 门，沙箱四路径通。
- 全量测试：neotrix lib 13442 ✅ + neobot 1000+0 ✅（3 红已消 `0bb245146`）+ neocode 268 ✅。

### T10. 文件型 `UsageLedger` 去留裁决 ✅ verdict 已出（执行另立票）
- 查显示层结论：`neobot ledger` 走 SQLite `ledger_sums`（`bin/neobot.rs:1600`），
  `render_usage`（文件账本唯一消费者）**零调用方**；`record/load` 亦只有单测。
  ⇒ 文件型 UsageLedger 无生产者亦无消费者，死模块。
- 建议：标 deprecated 留一版（防外部引用），下版删。执行.pending（P2）。
- 删除触发器：workspace 版本 bump 到 0.24.0 时（现 0.23.0）。删除范围：`nt_cost.rs`
  `UsageLedger` 结构体 + `record/load/render_usage` + 其单测（`rg UsageLedger` 全仓零残留验收）。
- 现状：零生产调用方，有单测。SQLite ledger 才是活账本。
- 选项：① 接到 neocli `usage` 显示（需先确认显示层读哪）；② 标 deprecated 删。**先查显示层再判，不直接删。**
- 判据：二选一 + 门（`check_tool_entrypoints` 式防复活或防误用）。

## 吸收（本轮）：grok-build ✅ + opencode ✅ `eb87d334e`（账 `ABSORPTION-OPENCODE-2026-10-14.md`）
- 信号：27.4k★ / Apache-2.0 双源一致 / 2026-09-29 push / Rust TUI agent（pager/shell/tools/workspace+MCP+sandbox+checkpoints）。
- 落地：`session/set_model`（G1）+ 方法表面钉死（G2）；Ask 体系 design-only（G3/G4，无消费者）；terminal 维持拒（G5）。
- 未取候选：sandbox / workspace / hooks / sqlite-journal / compaction-transcript（下轮先查重）。

## ⛔ 外部阻塞（等用户/对方，不排工）

| 项 | 等什么 |
|---|---|
| 社区 triage 口径 | 用户拍板（简报①） |
| P0-4 对方回音 | 外部（简报②） |
| spike verdict 标准 | 用户拍板（简报③） |
| 模型整轮稳定验收 | 一手 key 或自建端点（简报④；中继抖 EOL/503/超时见过） |
| T5/T6 skill 确认 | 用户指位置（简报⑤；此前叫跳过） |

### 决策简报（把"等什么"压成选择题，勾一个即开工）

1. **社区 triage 口径**：用户批 A——沿用 skill vetting 门做准入线（静态扫描确定性可审计）。落字即执行，后续社区提交按此门。
2. **P0-4 对方回音**：用户批 A——48h 时钟自本提交起（2026-10-14 ~10:40 UTC+8），到期未回按我方包单飞。
3. **spike verdict 标准**：用户认三段门（①二进制健康已证 ②显示点亮待屏 ③更新签名待 core 绿+keypair+配置）。判据冻结。
4. **一手 key / 自建端点**：用户批 A 先行——等 key 到（crystal.toml 同管道纪律）；B 自建端点暂不立项。
5. **T5/T6 skill 确认**：仓内无痕（plugins/skills 无相关、external-absorption 本检出不存在）。要的：指位置或贴内容。
6. **改名**：neocli→neocode ✅ `d538588fe`（二进制+crate+标识符+兼容三件套）。
7. **bash 默认问 + Ask 三态**：用户已批 ✅ `c55cd15f2`（Ask 先存在+默认已翻一次做对；串联依赖关闭）。

## 他窗 WIP（不动，只盯）

- `nt_budget.rs` `nt_capability_hub.rs` `nt_channel_serve.rs` `nt_core.rs` `nt_handoff.rs` `nt_routine.rs`（未提交，他窗）。
- 既有 3 红已消（`0bb245146`，2026-10-14）：前判归因有误，特此纠正——
  非他窗 WIP，是已合入代码的 latent 缺陷：①`ToolName::as_str` 发 `invoke_capability`
  而 `TOOL_ROUTES` 只注册 `capability_invoke`，`execute_tool` 查表 miss 即 `unknown tool`
  （两用例）；②`parse` 只收旧名，线名回灌即 `Unknown`（无测试守门，已补
  `capability_invoke_names_wire_every_layer`）；③S2 差分把 hub 瞬态 `plugin::t_hub_e2e`
  计入迁移域（单跑绿/全量红），现差分限市场域。双变异见红还原；全量 1000+0。

## 熔炼落地（2026-10-14，`804cae084`）
- R12 ✅ 闭环：`tauri-plugin-updater 2.13.3` 一手取证——`active` 键插件全仓零读取
  （死配置，已摘；`bundle.active` 是真字段，保留）+ 空 endpoints 启动零校验、
  `EmptyEndpoints` 仅 `check()` 触发、本仓零调用方 ⇒ 静默无操作实证。
  端点到位之日填 endpoints（R3 铁序），无 `active` 可翻。
- R9 ✅：`evaluate_policy` inner/wrapper 收敛 + Allow/Deny/Ask 三原子计数 +
  `policy_decision_counts()`（只断差值）+ 差值测试（变异：ask 记入 deny 即红）。
- R4 ✅：`BankSnapshot` 镜像差分门（types 侧文本门，doc 互指剔除；
  变异：core 侧加字段即红，已还原）。
- R10 ✅：AGENTS.md 收工义务加第④项（归因纠正）。
- R2 根治 ⏸ 仍阻塞：`nt_capability_hub.rs` 他窗 WIP 未消，不碰（差分限域止血有效）。
- R11：`doctor` 别名过渡期未满，不动。
- neobot-dsh DMG ✅ 挂载冒烟：arm64 Mach-O + `app.neobot.desktop` 0.1.1，
  已干净卸载；未启动 GUI（无签名应用需显示会话+Gatekeeper 放行，超沙箱边界）。
- 全量：neobot 1003+0 / types 437+0 / src-tauri check 绿。

## 等料四项裁决（2026-10-14，用户授权按代码实证+长期路线裁决）
- ②P0-4 ⏳ 时钟未到：48h 自 2026-10-14 ~10:40 CST 起，到期 Oct 16 ~10:40。
  未到期 ⇒ 不可单飞（用户 A 决策原文）。无可执行项，纯等待。
- T5 真机 ⏸ 真阻塞：静态前件已验在代码里——`update_notification_frame_keys_pinned`
 （`nt_acp.rs:673` 帧键逐位锁定）+ `stop_reason` 映射断言 + `render_usage`
 （`nt_cost.rs:276`；T10 后文件账本 deprecated 但函数在）+ ACP 方法表钉死。
  headless 可做已做完；剩余（截图/录屏/真机字节比对）确需物理设备，不硬造进度。
- ⑤skill ✅ 关闭（不需要）：两仓深搜——`plugins/skills/` 存在但零 T5/T6 相关
  （仅 design 资产 HTML + knowledge_data.json 命中 antibody/acp/phone/approve 关键词）；
  neobot-dsh 侧仅 dsh-skill 运行时包。T5 静态绿 + T6 已关，**全程无 skill 参与** ⇒
  该 skill 从不是真依赖。若日后出现手机验证 skill，按新吸收立项，不当 blocker 复活。
- ④key ⏳ 纯运营等待：`huan666` 全仓代码零引用（只活在 gitignored 的 crystal.toml）；
  无 key 路径 = 空 key 发出 → 对端 401 fast fail（`HttpEngine` 默认空 key 直传），
  `Debug` 脱敏（`api_key: [redacted]`）。代码零等待；key 到后直接填 toml，无接线活。
- R4a ✅ 已开工（`e6cc6bff4`）：只读伴侣 `tasks_recent` + `task_steps`
  （缺库即空+note 不建库、坏库即 Err；StepRow 手写投影）+ viewer（textContent only，
  结构性不可发言）。spike 壳内、DSH 未动、可回退（不开窗口即回退）。
  全路线：阶段一 M1–M4 封顶 → R0 Bearer/serve 已交 → R4a 窄切（R4b 聊天需 R1–R3，
  不越序）。

## R0 出口关闭 + R1 首刀（2026-10-14，`33b1c52f8`）
- R0 三件套齐：①Bearer 401（既有 R0-1 + serve 接线）②等价门框架
 （`nt_parity` + 首扇真门 `nt_parity_file`，真 DSH 录制）③DSH_HOME 只读 map
 （`DSH-HOME-MAP-2026-10-14.md`：harness 根 + 2 文件 + 6 目录 + 注册表，
  行号已核）。⇒ R1 入口开。
- R1 切片 A（度量仪先行）：`engine_breakdown()`（分组计数 + 确定序 + 空组暴露）
  + 单测（变异口径已钉）+ `neobot facts engines`（人读/JSON 双输出）；
  沙箱 Echo 真轮验证：turns=1 unattributed=0（`echo: 1`）。
  R1 剩余：引擎 parity 缺口（长流续跑/取消对齐）+ 7 天窗口数据（时间门，
  度量仪已就位等数据）。
