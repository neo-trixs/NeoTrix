# 执行 TODO＋实施方案：neocode 融合全量任务（2026-10-15）

> **性质**：`TASKLIST-NEOCODE-TUI-IMAGE-FUSION-2026-10-15.md`（F/L/I/W/G＋CC/CX 共 ~51 项）与 `SMELT-CC-CODEX-OPENCODE-ESSENCE-2026-10-15.md`（D1–D11）的**可执行收口** —— 按依赖排成 5 个波次，每项带触达文件、禁区、验收命令、回滚。每波有入口门＋出口门；任务卡 Yak-shave 零容忍（卡住 30 分钟即拆小或挂起，不硬啃）。
> 基线（2026-10-15 审计校准）：`nt-neocode-rules` **36 模块**（22 旧＋14 新；`lib.rs` 五簇声明）＋全 re-export；`cargo check/test -p nt-neocode-rules` 双绿（**364 passed**；落账见 §5）；主树 699 处改动（执行窗实测，分支 `feat/multi-agent-absorb-2026-10-08`）⇒ **P0（Wave 0–2）随时可做**（独立 crate 红树可跑），**Wave 3 起以树绿为门**。

---

## §0 执行契约（每任务遵守，不单独立项）

- **TDD**：先写失败单测（红）→ 最小实现（绿）→ 重构；纯规则模块另加**变异探针**（去守卫必红，还原复绿，探针不过夜）。
- **R-P79**：同一 session 写到生产消费者（下表「消费」列）；只建模不接线＝未完成（Wave 1–2 的"消费"指 crate 内单测＋`lib.rs` re-export，接 bin/TUI 是 Wave 3 的事，如实两段记）。
- **提交**：一任务一提交，`git commit --only <己文件>`，事后 `git log -S <符号>` 自查归属；回滚＝`git revert <本任务提交>`（单任务单提交才可逆，禁多任务一提交）。
- **并发**：同文件任务**串行**（下表链式标出）；跨文件可并行，但开工先声明文件列表＋`find <file> -mmin -10` 无他窗 WIP；`stash pop`/`checkout --` 前先喊一声。
- **禁区全局**：生产 `.rs` 禁 `unsafe`/`unwrap/expect/panic!`；新模块一律 `nt_` 前缀；禁第三渲染器（像素必经 `nt_tui_app`＋`nt-term-viz`＋`nt_tui_theme`）；`check-layer-deps.sh --strict` 零新增。

---

## §1 波次总览

| 波次 | 内容 | 任务数 | 成本 | 入口门 | 出口门 |
|---|---|---|---|---|---|
| W0 文档零风险 ✅ | D1 单主表进 `lib.rs` 头注；D2 五簇重排 `pub mod`＋簇头注（零语义改） | 2 | S | 无（纯文档） | ✅ 双绿（268→268；`e7fb7bef0`＋`81749eb9e`） |
| W1 政策簇纯规则 ✅ | 链 A（permission.rs）：D3→CX-X1→D4；链 B（hooks.rs）：CC-H2→H4→H5；新文件并行：D5/D6/CC-H6/CC-H3(含H10)；config 链：CX-X3（→L18 经核查已存在）；清单行：CC-H7/H8（文档级，随 N3/N4 落码） | 12 | M | W0 出口绿 | ✅ 双绿（268→318；`e443d3cca`→`6700a1157`；每模块变异探针已还原） |
| W2 会话/图像/输入纯规则 ✅ | 新文件并行：I1/I2＋I5（同文件）、L1/L6/F5/F6/L13/L10-picker/F9/theme；L15-SGR 经核查已存在；L18 经核查已存在；D7 helper 随 D6 | 13 | M | W1 出口绿 | ✅ 双绿（318→363；`7a99ab9d0`→`6a16d2b87`）＋审计补丁 `d28e26599`（→364） |
| W3 TUI 接线（P1）▶️ 可开工 | 按文件三链：bin 链／dialogue_tui 链／tui_app 链（§3）＋N3/E2b/E5b/CX-X2 | ~20 | L | `cargo check -p neotrix --bin neocode` 绿（2026-10-15 已过，见 §5）＋TTY 真机位；动手前重查 `mmin` | bin 28 ✅＋crate 364＋新增单测全绿；真机表**落盘文件**（逐项命令输出，不接受口头打勾） |
| W4 决策远景（P2） | D8/D9＋W8 包、D10（先读码）、D11、L2/L9/L17、F7/F8/F10、I6/I8、W5、E10-13 | ~15 | L | 另行排期＋用户拍板件先签字 | 同 W3 |

依赖图（→＝必须先）：`D1→D2`；`D3→CX-X1→D4`；`CC-H2→H4→H5`；`CX-X3→L18`；`D6→D7`；`D5→D3消费`（计数器先行，D3 验收含 doom 触发源）；`W1/W2纯规则→W3同号接线`（如 L1 纯→L1 屏、I2→I3/I4）；`D10读码→D10裁决`；`拍板→D9/ auto /bash翻转类`。

---

## §2 任务执行卡（W0–W2 全量；W3/W4 按链列队，细节执行窗展开）

### W0（顺序执行，同一文件）

| # | 做什么 | 触达文件 | 验收 |
|---|---|---|---|
| D1 | `lib.rs` 头注追加单主表 7 行（§SMELT-2）＋立项检查清单 3 行 | `crates/nt-neocode-rules/src/lib.rs`（头注区） | `grep -c "唯一主" lib.rs` ≥7；双绿 |
| D2 | `pub mod` 按输入/政策/会话/计量/图像五段重排＋簇头注 `// === 簇：输入 ===`；re-export 区同步五段注释（零符号改名） | 同上（48–69＋71–末尾） | `cargo check/test` 双绿；`git diff --stat` 仅本文件 |

### W1-链 A（`nt_neocode_permission.rs`，串行；拥有者单窗认领整链最省）

| # | 做什么 | 关键符号 | 验收（专测名举例） |
|---|---|---|---|
| D3 | 两级求值：L1 跨表 deny＞ask＞allow；L2 表内 last-match-wins；ask 三 outcome（once/always-session/reject）；deny→隐藏标记（纯布尔，不碰描述） | `evaluate`（新）＋`AskScope::{Once,Session}` 扩展 `Approval` | `deny_beats_specific_allow`、`last_pattern_wins_within_allow`、`session_always_expires_on_new_session`（语义单测即可）＋变异（反转序必红） |
| CX-X1 | `Sandbox::{ReadOnly,WorkspaceWrite,DangerFullAccess}`＋`ApprovalPolicy::{Untrusted,OnRequest,OnFailure,Never}`＋Auto 预设组合＋`-s/-a` 映射表（纯）；bash 默认问翻转**不动**（锁 W8，已有 §6 Ask 为准） | `Sandbox/ApprovalPolicy/combo_preset` | 3×4＝12 格全覆盖表测；`never+danger` 高亮断言（文档单测化：注释串） |
| D4 | `external_directory` 独立谓词（`~` 展开只改写法；工作区外须另行 allow） | `path_is_external_allowed`（新，`path_in_workspace` 旁） | jail 双保险用例沿用＋`~` 展开 2 例 |

### W1-链 B（`nt_neocode_hooks.rs`，串行）

| # | 做什么 | 关键符号 | 验收 |
|---|---|---|---|
| CC-H2 | `HookEvent` 10→28（§CC 表全量；`MessageDisplay` 标 `display_only`；`CwdChanged` 标 `no_matcher`）＋`parse` 未知→None | `HookEvent::{StopFailure,PermissionRequest,…}`＋`matcher_field()` | 未知事件 None；`CwdChanged` 带 matcher 被忽略 |
| CC-H4 | `Matcher::classify` 加 `,` 列表＋`FileChanged/StopFailure` 窄集＋`match_mcp_scoped`（`mcp__memory` 零命中；插件域形） | `Matcher::classify` 扩展 | `mcp__memory` 零命中；`Edit\|Write`≡`Edit, Write` |
| CC-H5 | `IfRule::matches` 加单规则断言（遇 `&&`/`\|\|` 直接 `None` fail-closed）＋Bash 形态（`VAR=` 剥离／`&&` 逐段／`$()` 内亦查／不可判定照跑＋注记）＋目录深律 | `IfRule::matches` 扩展 | `FOO=bar git push` 中／`echo $(date)` 配 `git push *` 照跑／`git -C . push` 不中（反例即文档） |

### W1-新文件（并行，互不触碰）

| # | 新文件 | 内容 | 消费／验收 |
|---|---|---|---|
| D5 | `nt_neocode_doom.rs` | 同工具＋完全相同输入连 3 次→触发（默认 ask；纯计数器，禁自带阻断；`reset_on_differ`） | permission 消费（D3 触发源）；2 次不触发／3 次触发／差一字节重置 |
| D6 | `nt_neocode_agent.rs` | 画像纯表（mode/permission 画像/model/steps/hidden；build-FullAccess／plan-Plan＋edit·bash ask／explore·scout 只读／隐藏系→compact·status·notify／scout 缓存→migrate·source）＋D7 helper `visible_tools()`（deny 即隐藏） | fixture roundtrip；隐藏快照 diff |
| CC-H6 | `nt_neocode_skill.rs` | 消解纯表（enterprise＞personal＞project；替 bundled 不替别名；nested 目录限定；plugin 命名空间；归一冲突；解析复用 neobot `nt_skills`，禁第二解析器） | 归一冲突专测；N2 收口行 |
| CC-H3 | `nt_neocode_hook_run.rs`（含 H10 并入） | handler 五型＋逐事件 timeout 表＋async 旗＋`onFailure`＋`once` 域（skill-only）＋信任/托管策略表＋SessionEnd 1.5s＋launch 跳过 mcp_tool | 超时表单测；执行面零代码（`grep -r "Command::new\|std::process" 本文件` 空） |
| CX-X3 | `nt_neocode_config.rs` 扩展 | `allow_managed_hooks_only` 生效域谓词（仅 requirements 侧；放错文件即 false） | 放错文件不生效专测 |
| CC-H7/H8 | 清单行（文档） | H7 四区喂 N3；H8 食谱三段式喂 N4（落点设计注记进对应模块头注，各 5 行内） | 行存在即收（`grep` 行数断言可省，review 目检） |

### W2-新文件（并行）

| # | 新文件 | 内容 | 前置 |
|---|---|---|---|
| I1 | `nt_neocode_img_probe.rs` | Kitty/Sixel/回退三分＋cell 几何默认＋multiplexer·无障碍·行内一律回退（纯判定表；真探针留 bin） | 无 |
| I2＋I5 | `nt_neocode_img_stage.rs`（先 token 机后预算常量，同文件串行） | `[Image #N]` 原子 token 机（caret 步过／整枚移除／128 驱逐 stale）＋预算常量（预览 2048/2M、缩略 384、帧 16MiB、Sixel 4MiB、编码 64MiB/64MP）＋`fit()` 保比 | I1 表（读表不清真探针） |
| L1 | `nt_neocode_sessions.rs` | 目录/过滤/pin/源页签纯模型（复用 `plan_batch` 同 id；`Unknown directory` 组；手动选择刷新保持） | migrate ✅（既有） |
| L6 | `nt_neocode_sidepanel.rs` | 纯几何（≥93 列分栏／最小 chat 宽／Alt+Z 缩放／divider 拖宽 clamp） | `nt_surface::SurfaceKind::Sidebar` 对齐注记 |
| F5 | `nt_neocode_toolcard.rs` | kind→边色/标题/折叠态（`callId` 绑定，禁数组位置） | 无 |
| F6 | `nt_neocode_markdown.rs` | 事件→span 投影（fenced/headers/lists/quotes/tables/links/着色；散文透传；mermaid/latex 占位分支 F7/F8 留空） | CJK 宽表夹具 |
| L13 | `nt_neocode_complete.rs` | query 分类（fuzzy／路径形本地读）＋排序（前缀/边界/短径加权） | 无 |
| L10-picker | `nt_neocode_picker.rs` | provider tabs＋Recently used 去重＋effort 草稿（Enter 生效/Esc 弃；运行中拒绝切换语义） | keymap ✅ |
| F9 | `nt_neocode_launchpad.rs` | 焦点环＋param 尾段丢弃序（permission→mode→effort→model，permission 永不截断）＋条件槽优先级 | 无 |
| theme | `nt_neocode_theme.rs` | precedence（ENV＞json＞OSC11＞dark）＋JSON 校验 fail-soft（F1/F2 第一批；70 键映射分批，后续任务） | `nt_tui_theme` 行为零改（对照单测钉住分支） |

### W2-扩展链（串行点）

| # | 做什么 | 触达文件 | 前置 |
|---|---|---|---|
| L15-SGR | SGR 鼠标不完整报表 hold（1s/64B；放行无计时、只延迟不丢） | `nt_neocode_input.rs`（input 链；查 `find -mmin` 后动） | 既有 CSI/DA1 门（变异探针沿用） |
| L18 | 改键持久（`Keymap`↔config 读写；冲突三拒沿用） | `nt_neocode_config.rs` | CX-X3（同文件序） |
| D7-消费 | 描述移除在 agent 画像侧已备（D6）；bin/TUI 描述过滤留 W3 | —（W2 只验 helper） | D6 |

### W3 三链（入口门：bin 绿＋TTY 位；链内串行，链间可并行＋文件声明）

- **bin 链**（`neotrix-core/src/bin/nt_neocode.rs`）：L1 屏接线→L3 fork 执行→F9 首屏→F11 settle→L14 settings→N3 doctor 加维→E2b/E5b 子命令→CX-X2 `--sandbox` 透传→L4 btw 浮层。
- **dialogue_tui 链**（`l1_action/nt_dialogue_tui.rs`）：L8 编辑器视口→L11 投递门→L15 鼠标意图→L12 覆盖层栈→L10 picker 渲染→ask 三态浮层（D3 消费）。
- **tui_app 链**（`l1_action/nt_tui_app.rs`）：L6 分栏→I3 缩略图→I4 预览卡→F5/F6 渲染→L5 trajectory 场景→I7 显示接线→W1/W2/W6→D7 描述过滤→L16 窄端合同。
- W3 出口：bin 28 ✅（2026-10-15 复核绿，含 `doctor_never_fails_closed_loop`）＋crate 364＋新增单测全绿；真机表**落盘** `docs/architecture/NEOCODE-TTY-MATRIX.md`（全屏/行内/窄宽/图形·文本回退逐项贴命令输出，不接受口头打勾）；`cargo check --all-targets -p neotrix` 在**干净检出**（`git worktree add --detach HEAD`）跑一遍对数（主树 699 改动不可作数）。

### W4（排期＋拍板，不展开卡）

D8（leader 默认不绑定）· D9＋W8 包（auto/ask 三态尾巴/bash 件）· D10（**读码笔记先行**：三处调用点＋测试，无笔记不动码）· D11 schema 导出 · L2 后台会话 · L9 vim（`apply_key` 冲突评估先行）· L17 光标（探针报告先行）· F7/F8 图表公式 · F10 向导 · I6 画廊 · I8 Qwen-MM（读码先行）· W5 取舍落字 · E10-13 · app-server 深挖。

---

## §3 首动作清单（贴窗执行）

- **W0 ✅ 已执行**（落账 §5）：D1 单提交 → 新模块齐后 D2 一次重排（等价，少一次 churn）。
- **W1 ✅ 已执行**（落账 §5）：链认领＋新文件并行，每任务红→绿→变异→还原→提交。
- **W3 开工**（✅ bin 门已过 2026-10-15：`cargo test -p neotrix --bin neocode` 28 passed；`nt_neocode.rs` 内容与 HEAD 一致无他窗 WIP，另两文件 30min 未动 —— 动手前重查 `mmin`，热即停）：`cargo check -p neotrix --bin neocode`（红→读归属，他窗即停）→ 干净检出建全量基线 → 按链取顶 → 真机表**落盘**（`docs/architecture/NEOCODE-TTY-MATRIX.md` 新建，逐项贴命令输出）。
- **任何提交前**：`git status --porcelain`＋`--only` 路径无他人 WIP＋`git log -S` 自查。

## §4 完成定义（DoD，全局）

单任务 Done ＝ 代码＋单测绿＋变异已还原＋`lib.rs` re-export（纯规则）＋R-P79 消费证据＋文档行打勾（本篇 W 表格内划掉改 ✅，禁另开表）＋提交零夹带。Wave Done ＝表内全 ✅＋出口门输出贴数（`tail -3` 原样）。

## §5 执行落账（2026-10-15 W0–W2；审计 2026-10-15 校准）

> 状态以本节为准（§2 卡片是计划快照）。单测数均为 `cargo test -p nt-neocode-rules --lib` 全量。

| # | 提交 | 单测 | 探针 |
|---|---|---|---|
| D1 | `e7fb7bef0` 头注单主表 | 268→268（零语义） | —（文档） |
| D3 | `e443d3cca` 两级求值 | →275 | 判序反转红＋首胜红（首版测试判力不足已加固，见审计注记） |
| CX-X1 | `29480520e` 12 格矩阵 | →279 | danger+ask 误映射红 |
| D4 | `b4d0e4d3e` 出域谓词 | →280 | any/all 反转红 |
| CC-H2 | `139d5b2c6` 事件 10→**33**（计划写 28 系笔误，本节校准） | →283 | 节律错位红 |
| CC-H4 | `698e7f823` 窄集/MCP | →287 | 窄集收 `,` 红（首版用例不敏感已加固） |
| CC-H5 | `b411f25e5` if/Bash/深律 | →294 | 组合符放行红；另修正`*`跨`/`断言错（实现对、断言错） |
| D5 | `90a76b8cd` doom | →300 | `>` 误判红 |
| D6 | `e321bd0de` 画像＋D7 helper | →304 | 多藏一像红 |
| CC-H6 | `d054e5fb9` 消解表 | →311 | rank 换位红 |
| CC-H3 | `bdcce015d` 运行表（含 H10） | →317 | 超时改值红 |
| CX-X3 | `6700a1157` 托管谓词 | →318 | config 侧计入红 |
| I1 | `7a99ab9d0` 探针表 | →322 | 优先级调换红 |
| I2+I5 | `b76357a56` token/预算 | →327 | 驱逐线改值红 |
| L1 | `58b68c31f` 目录模型 | →332 | pinned 提权红 |
| L6 | `00baa8443` 侧栏几何 | →336 | 阈值 92 红；另删不可达分支 |
| F5 | `a84becb69` 工具卡 | →339 | 默认全展开红 |
| F6 | `dfb345b52` Markdown 投影 | →346 | 关围栏不复位红 |
| L13 | `4db7c0d62` 补全排序 | →350 | 前缀加权删除不红→已加同长用例加固 |
| picker | `b68977a0a` 选择器 | →355 | 不回绕红 |
| F9 | `72f443388` 落地页布局 | →359 | 最小占位归零红；另重写"先丢后截"为"先截后丢"（与上游律对齐） |
| theme | `6a16d2b87` 主题选择 | →363 | source 误标红 |
| D2 | `81749eb9e` 五簇重排 | 363→363（零语义） | —（文档性重排） |
| clippy | `9bd0f3e30` 修两处 | 363 | — |
| 审计 | `d28e26599` 事件数 28→33＋全数断言 | →364 | 计数即探针 |
| N3 | `2fad3a38c` 四维拆算印＋4 维度单测（输出逐字节不变） | bin 43 绿 | 删后端项红 |
| W3-B2a | `40cac1955` config `[rules]` 三表＋求值核泛化（`evaluate_slices`，`evaluate` 瘦身为委托；泄漏版已毙） | crate 378 绿 | 空节恒写红 |
| F2-batch1 | `fedfa390f` 语义色键映射结构色（`bucketize`＋`Semantic` 七桶；success/error/warning/diff/syntax 留后批） | crate 380 绿 | 偷映射后批键红 |
| W3-B2b | `046681c39` exec 门装配（`gate_exec`＋`resolve_exec_preset`＋`exec_gate_check`；cmd_exec 注入 cfg/preset；端到端单测：deny 拦在 spawn 前／放行才报启动错） | bin 46 绿 | 拆门调用红（探针已还原） |
| W3-B3 | `54cc1813c` exec 门＋glob 尾部星号律＋TUI doom 接线（`DoomWatch`＋`tool_key`；事件循环观测；端到端单测：同键 3 次触发／换标题重置） | bin 46 绿 | 去地基红＋空节恒写红（双探针已还原） |
| W3-B5 | `4db494526` sessions 列表接线（`SessionRow`＋`sort_newest_first`；RFC3339→u64 `parse_ts`，失败置 0） | bin 46 绿 | 字段错配红（workspace/model/last_active 型错，修映射后绿） |
| W3-B9 | `4db494526` 会话级 always 审批浮层（`NtTuiHuman.approved` 跨轮记忆＋`filter_approved` 纯函数；Task 描述组装标"未来面"不硬造） | dialogue_tui 31 绿（含 `filter_approved` 单测） | —（纯加法，无删线探针；删过滤即单测红由断言保证） |
| W3-B12 | 计量渲染已在位（`meter` 全链＋`meter_lines` 三档＋`observe_chunk` 接线；本轮零代码，只验不断言外事） | tui_app 计量系单测在位 | —（免实现） |
| W3-B13 | `7df590d47`＋`7e57f0a45` Kitty 协议编码（`image_meta/text_fallback_card`；2026-10-16 外部复核勘误重写：旧 `kitty_header/chunk` 误用 DCS＋自造 `data=` 键，已替换为 spec 正确 `nt_kitty_transmit_png`，APC／分块限／11 长度 round-trip＋变异 3 红；发射端消费者待预览渲染器，不硬接） | rules 413＋doctest 绿 | doctest 缺 import 红→补后绿；APC→DCS 变异 3 红→还原绿 |
| D10 | `f0c81ee9b` SMELT 裁决行（读码笔记即交付，零代码） | — | 三门非冗余＋合成序＋TTL 宿主待查注记 |
| W3-B8 | 双旗已在位（`--sandbox/-s`＋`--ask-for-approval/-a`：值校验＋规范串透传＋preamble；CX-X2 单测在位），零代码 | bin 47 绿（既有 CX-X2 系单测） | —（免实现） |
| E5b | 核查结论：`SetPreset`=写（neobot config.json `permissions.preset`，fail-closed）≠展示；`preset_label_for`=展示（坏文件静默回落） | 既有 `preset_label_for_paths` 单测 | —（免实现） |
| W3-B14 | `3f05898c9` run 门执行强制（`gate_run`＋`run_gate_check`；与 exec 同合成序；tool 名隔离，Exec 行不管 run） | rules 392＋3／bin 47 绿 | 删函数 5 处同红＋调序双拒红（双探针已还原） |
| W3-B4 | 仍 BLOCKED：`resolve_primary` 纯部已绿，N2-loader 侧（`SkillLoader::ResolvedSkill`）与 `SkillCandidate` 两套类型，宿主未定 | — | 不先定宿主不动码 |
| W3-B7 | 仍 deferred：`managed_hooks_only_effective` 纯谓词已绿，零调用方，requirements 文件形态未定 | — | 不发明文件格式 |
| W3-B11 | 待专用设计窗：help 覆盖层＋picker 已在位；缺 `Keymap`→TUI 接线（`apply_keymap` 纯部已绿，dialogue_tui 零消费） | — | 输入环改动面大，不在 5 分钟节点做 |
| D8 | `002b1db9b` leader 前缀＋`none` 禁用＋2000ms 超时＋`ctrl+x` 入固定键；4 会话导航动作进表无键 | rules 20 绿 | 摘 `ctrl+x` 红（已还原） |
| D9 | `890d86637` `--auto` 旗（`resolve_auto`＋`gate_exec_auto`：deny 照拦＋ask 转自动＋note；无规则按基线） | rules＋bin 48 绿 | auto 分支短路红（已还原；首版注释探针无效已重打） |
| F7/F8 | `55b93d6c7` mermaid/latex 占位行（检出即占位，不谎画） | rules 4 绿 | 谎画字样红（已还原） |
| F10 | `65295a802` 首次向导状态机（4 步＋跳过不记录＋`/setup` 重跑） | rules 3 绿 | 跳过记录红（已还原） |
| D11 | `5e16636b5` `config_schema` 导出＋漂移测试（三节＋全 Action 标签覆盖） | rules 17 绿 | 缺节红（已还原；首版探针打偏例行已重打） |
| L9 | 冲突评估即交付（零代码）：vim NORMAL 与 `apply_key` 8 处冲突＋1 结构需求，`UndoStack` 可复用（见下） | — | 评估先行已交；状态机扩展待专用窗 |

### L9 冲突评估（2026-10-16 实读 `apply_key` 全臂）

| vim 需求 | 现状占用 | 结论 |
|---|---|---|
| Esc 回 NORMAL | Esc 阶梯（help→打断→清稿→结束） | 冲突：须按 vim 模式分叉 |
| `hjkl` 移动 | `Char(c)` 进输入 | 冲突：NORMAL 下须模式门拦截 |
| `0^$wb` 跳词 | 同上（字符进输入） | 冲突：同上 |
| `xX` 删除 | 同上 | 冲突：同上 |
| `d+motion`/`dd` | 无序列缓冲（`apply_key` 逐键无状态，picker 除外） | 结构需求：`NtTuiState` 加 pending 键＋vim 模式旗 |
| `u` 撤销 | 同 Char 冲突 | 冲突；复用点确认：`UndoStack`＋`UNDO_CAP` 已在 rules（`lib.rs:130`） |
| `iIaA/oO` 进插入 | 同 Char 冲突 | 冲突：模式切换点 |
| `/` 搜索 | 同 Char 冲突 | 冲突 |
| `Ctrl+C` 清稿 | `Finish`（L11） | 冲突：Finish vs 清稿 |
| `?` | help（空输入） | 可保留，无冲突 |

**结论**：9 冲突＋1 结构（模式旗＋pending 键），动 `apply_key` 主 match＋30 单测 ⇒ 专用设计窗，不在 5 分钟节点做。

| W4 项 | 状态（2026-10-16） | 验证 | 探针/备注 |
|---|---|---|---|
| L17 | `64c591421` 光标策略纯部（`cursor_shown` 500ms 阈＋`clamp_cursor_row` 视口钳制；探针报告见 `nt_neocode_cursor.rs` 头注：crossterm 0.29 命令式有／声明式无） | rules＋2 单测 | `<=` 反转红（已还原）；真机形状归 TTY 矩阵 |
| I8 | 读码完成：`nt_qwen_mm.rs` image 落盘律在位（14 单测）；neocode 侧无 MCP 执行面 | — | 免实现（neocode bin 只做委派，不直调 MCP） |
| I6 | 并入 I4 预览层（caret-peek modal／stale 取消皆需 TUI 预览窗） | — | 不单独排期（上游原话）；待 TUI 预览窗 |
| L2 | 结构评估即交付：`drive`／`drive_with_sink` 逐调用建 `resolved`／`extra`／`transcript`（`nt_crystal_dialogue.rs:357` 起局部量），park/续跑需跨调用持久化 | — | drive 改造（大），待专用窗；不停留半截状态机 |
| W5 | 书面不做（neocode 域）：`neobot:panel` 在 neocode bin＋TUI 双零消费（全仓唯一命中是另一 bin 的 `JudgePanel` 打印行）；终端前端不建 web 面板消费 | 无截断 grep | R-P79 反向：无消费者不建；后人重挖看本行 |
| B4 | `36119a4de` 技能名归一走 rules 单主（`resolve_skill_name` 名匹配委派 `normalize_skill_name`；质量序留本地） | lib 单测绿 | 精确相等回退红（已还原） |
| B7 | `36119a4de` requirements 形态（Codex 接地：顶层 `allow_managed_hooks_only`）＋`parse_requirements_flag`＋`config` 托管展示行 | rules＋bin 48 绿 | 节内也算红（已还原） |
| B11 | `99002af67` 改键显示接线（`keymap_help_line`＋`with_keymap`＋help 贴行＋ntcode 配置注入） | rules 21／dialogue 34 绿 | 占位符改红＋默认表回退红（双探针已还原） |
| L9 | `fd5d12920`＋`30f179421` vim 纯机＋TUI 门（`/vim` 开关＋vim 门＋回写＋徽＋Esc 回退一格） | rules 4／dialogue 34 绿 | 去 checkpoint 红＋门短路红（双探针已还原） |
| L2 | `e5dcd0d27` park 续跑（`ParkedLoop`＋`drive_parked`＋循环抽取，行为零变更） | dialogue 28 绿 | 丢快照红（已还原） |
| E10 | provider 抽象（L10 内核 picker 先行条件），P2 | — | 今不动（L10 联动） |
| E11/E12 | 总表无定义（两文档零命中） | grep 实证 | 不造项；出现定义再排期 |
| E13 | 远景（L9 引用） | — | 同 L9 专用窗 |
| app-server | 总表已裁（P2 清单原话） | — | 零动作 |

### D10 裁决行（读码笔记，2026-10-16 实取）

**三处调用点**（`grep -n 'can_act\(|gate_exec\(|exec_gate_check\('` 无截断枚举）：

| # | 位置 | 角色 | 判据 |
|---|---|---|---|
| 1 | `nt_neocode.rs:1964-1966` `cmd_permission` | **展示**（`can_act` 矩阵打印） | 只展示不拦；"展示≠接线" |
| 2 | `nt_neocode.rs:822-830` `exec_gate_check` | **执行面**（`gate_exec` 纯函数调用） | 规则裁决唯一入口；`resolve_exec_preset` 先解析预设地基 |
| 3 | `nt_neocode.rs:875` `cmd_exec` | **调用点**（`exec_gate_check` 注入 cfg/preset/backend） | spawn 前拦截；deny ⇒ 非零退出＋原因行 |

**三门非冗余**：① `can_act`（预设地基，只读展示）；② `gate_exec`（规则覆盖，纯函数）；③ `cmd_exec` 调用点（装配+强制）。三者层位不同：地基→规则→装配，删任一即破链。

**合成序**：`resolve_exec_preset`（地基）→ `gate_exec`（规则覆盖）→ `exec_gate_check`（装配）。Plan+allow 仍拒（规则永不抬地基）；非交互 Ask 按拒（CX-X2）。

**TTL 宿主待查**：`AskScope::Session` 的会话级放行宿主未定——`NtTuiHuman.approved` 已接（W3-B9），但 `gate_exec` 的 `Ask` 决策在 `exec_gate_check` 处直接按拒（非交互），未走 UI 浮层。TTL（Time-To-Live）过期后重问的宿主逻辑待 UI 接线时补。

**测试**：`exec_gate_check_refuses_with_actionable_errors`（bin，3 断言：无预设 deny／Plan deny／allow 放行）；`gate_exec` 纯函数测试（rules crate，含 can_act 矩阵＋规则覆盖序）。
| B/L11 | `4340522ed` 投递语义接线（steer/排队/打断＋held 驻留＋空回恰好一次，15 新单测） | dialogue_tui 30 绿 | drain-clone 红＋turn 取反红（初判失准一次：中断测试走自有路径，改判 ladder 测试后红） |

核查结论（免实现）：
- L15-SGR：`nt_neocode_input.rs:13,63-84,178-201`（SGR hold＋武装门）✅ 已存在；
- L18：`nt_neocode_config.rs` 解析/保存/应用＋roundtrip ✅ 已存在；
- D7：`visible_tools` 随 D6 ✅（bin/TUI 描述过滤留 W3）；
- CC-H7/H8：文档级（随 N3/N4 落码，不硬塞）；
- L15 意图路由需 crossterm 类型，放纯 crate 即跨域错位 → 归 W3（tui_app 链）。
- 他窗真源文档漂移（已修，见下条）：`NEOCLI-MASTER-TASKLIST-2026-10-13.md` 的 `nt-neocli-rules/nt_neocli_*` 路径随改名失效（`d538588fe`）——2026-10-15 已批量校准＋附 §6（N3/N2 状态同步更新）。
- bin 门 2026-10-15 复核绿：`cargo test -p neotrix --bin neocode` **28 passed / 0 failed**（旧"19"系他窗新增测试致差；含 `doctor_never_fails_closed_loop`，佐证 N3 四维在位）。W3 门开（bin 绿＋三文件内容干净），TTY 真机位仍待架。
- A 流（CX-X2/P-OSC11/P-PICKER，11 新单测）2026-10-15 主会话接管收尾：bin **39 passed**（28＋11）＋双探针（未知值默认放行红／COLORFGBG 反转红，已还原）✅；提交 `6b179a36d`（1 文件 405+/7−，零外来）；landed 认证 39 绿 ✅。另记事故：中途一次 `amend` 卷入他窗 41 已暂存文件（`a5e4e64a1`，内容逐字节系其自有快照，工作树未动；未回滚——动分支/index 代价更大）；新判据：无 pathspec 的 amend 取整个共享 index，共享树下禁 amend。

## §6 W3 接线 backlog（2026-10-15 代码审计派生；消费矩阵全仓实测）

> 审计基线：全仓唯一消费者＝`neotrix-core/src/bin/nt_neocode.rs`（14 子命令：Run/MigrateList/Migrate/Status/Live/Reassemble/Rea/Exec/Compact/Config/Session/Show/Delete/SetPreset）；`nt_tui_app`/`nt_dialogue_tui` **零消费** rules crate；`can_act` 仅 doctor 展示矩阵（`nt_neocode.rs:1746-1748`），无执行强制。
> 排序律：bin 链按"小→大"（CX-X2/E5b 核查 → B2/B8 旗与 enforcement），TUI 链按"输入→渲染"（证据门进真输入环优先，其次计量头，再分栏/预览）。

| # | 模块 | 消费者 | 触达文件 | 验收 |
|---|---|---|---|---|
| W3-B1 | E2b 收尾 | —（规划态已在位，执行器 U5 他处） | — | MASTER 已翻 ✅，无动作 |
| W3-B2 | `evaluate`/`Policy`＋`AskScope` | `exec`/`run` 门控＋config 规则表（新 `[rules]` 节，deny/ask/allow 三表） | `nt_neocode.rs`（门控点）＋`nt_neocode_config.rs`（表解析） | 被拒命令非零退出＋原因行；既有放行流全绿 |
| W3-B3 | `DoomWatch` | TUI drive 环（有状态处；一次性 bin 不计数 —— 跨调用无记忆，硬接即错位） | `nt_tui_app.rs` drive | 同工具×3 中断提示专测（集成级，mock engine） |
| W3-B4 | `resolve_primary` | N2-loader 侧＋未来 `/skills` picker（L10） | 待定（先定 N2-loader 结论，D10 联动） | 不先定宿主不动码 |
| W3-B5 | `filter_docs/sessions/sort/enterable` | `Session/Show/Delete` 子命令（现实现先读码再定是否迁移） | `nt_neocode.rs` Session 系 | 先读码笔记，无笔记不动码 |
| W3-B6 | `resolve/valid_theme_name` | 未来 `theme` 子命令或 TUI settings（现无消费者，排队） | 待定 | 不为无消费者建子命令（R-P79 反向：无消费不建） |
| W3-B7 | `managed_hooks_only_effective` | config 加载路（requirements 侧概念先设计） | `nt_neocode_config.rs`＋调用方 | 设计先行（requirements 文件形态未定） |
| W3-B8 | `Sandbox/ApprovalPolicy`＋`preset_for` | `run/exec --sandbox/-s --ask-for-approval/-a`（CX-X2 同束）＋`preset_label_for` 扩展 | `nt_neocode.rs`（flags＋preamble） | `--sandbox workspace-write` 透传串断言（E3 同律） |
| W3-B9 | `AskScope::Session`＋`visible_tools` | 审批浮层（会话级 always）＋Task 描述组装 | `nt_dialogue_tui.rs`＋未来 Task 面 | 描述快照 diff（D7 helper 已备） |
| W3-B10 | hooks 全表＋hook_run 超时表 | hooks 引擎（不存在 —— 派生/HTTP/MCP 执行面需运行时，W4/设计） | — | 表就绪；引擎不等本窗（仍 deferred） |
| W3-B11 | 输入簇（input/held/gate/esc/undo/focus/keymap/complete/mouse 意图） | 真 TTY 输入环＋覆盖层栈＋选择器（L8/L10–L13/L18） | `nt_dialogue_tui.rs` 链＋`nt_tui_app.rs` 输入环 | 证据门进真输入环（首任务）；`?` 帮助覆盖层；改键持久接线 |
| W3-B12 | 计量簇（status/notify/toolcard/markdown） | TUI 实录区＋底栏（ctx/TPS/tool 卡/Markdown 投影） | `nt_tui_app.rs` 实录/底栏 | 长会话 O(可见窗)抽查；纯散文透传断言 |
| W3-B13 | 图像簇＋docs/sessions/sidepanel/launchpad/picker renderer | 预览卡/缩略图/会话屏/分栏/落地页/选择器渲染（I3/I4/L1 屏/L6 分栏/F9 渲染） | `nt_tui_app.rs` 链 | Kitty/Sixel 真机＋文本回退双验（TTY 矩阵落盘） |

并行执行注记（2026-10-15 三流齐发后实测）：
- C 流（计量头）已撤：他窗 WIP（`nt_tui_app.rs` 未提交 354+/9-）**复用** rules（`context_bar/tps_line/ContextReadout/TpsLevel/TpsRange/tps_sparkline` 均有调用点，`grep` 实证）—— 单主成立，无重复。我方不另写，只待其落盘后跑验证。
- A 流（bin 链）注意：`nt_neocode.rs` 现有 150+ 未提交改动且 20min 内有 mtime，他窗疑似同文件活跃 —— A 回执时重点核对 `--only` 归属（`git log -S`），夹带即回滚重提。
- B 流（dialogue_tui 链）：`nt_dialogue_tui.rs` 543+ 未提交，B 自查称全系其 hunk；回执时同上核对。
| W3-B14 | `can_act` 执行强制（安全相关） | 写路径门控（现仅展示矩阵） | 待 D10 裁决三站点后定点 | D10 先行；本项不等（强制点未定前不硬拦，避免误杀良性命令） |

E5b 核查 note：`Config SetPreset`＋`preset_label_for`（run/exec preamble 展示）疑似部分在位 —— 翻状态前先读 `SetPreset` 执行体＋`preset_label_for` 调用点，确认"展示"还是"强制"（展示≠接线）。
