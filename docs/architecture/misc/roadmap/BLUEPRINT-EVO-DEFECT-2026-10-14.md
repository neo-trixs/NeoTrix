# 进化与缺陷蓝图补遗：neotrix / neobot / neocode（2026-10-14）

> **关系声明**：本文件与同日他窗 `SMELT-NEOTRIX-NEOBOT-NEOCODE-2026-10-14.md`
> （N1–N4/B1–B3/C1–C3/G1–G2，EVOLUTION-ARCH 蒸馏）**互补无矛盾**。
> 为避编号碰撞，本文件条目一律 `AB-` 前缀；引用对方用原编号。
> 本批 ground：吸收账 `ABSORPTION-OPENCODE-2026-10-14.md` §6–§22
>（E1–E10、R3/C2/B1、T0、verified-absent×5）。
>
> **§0 阅读指南**：各节按写入顺序追加，编号有重复（§13/§15/§16 各出现两次，
> 皆为同日不同批次的追加 artifact）。**不重排**（已有他窗引用风险为零经查，
> 但重排 churn 收益为负）：阅读按文件顺序，判据以节内日期行为准；
> 新节从 §21 起顺排。AGENTS.md 路径迁移（`plugins/scripts/`→`plugins/scripts/`）
> 已同步，本文件命令一律新路径。

## §1 进化蓝图 · neotrix（内核）

| ID | 方向 | 与他窗关系 | 状态 |
|---|---|---|---|
| AB-R1 | 审批脊柱：`NtChannelHuman` 先过 shield 规则再渲染（对方 B1 是**事后** findings 落盘，我方是**事前**门禁，同一环两端） | 延伸 B1 | 待 facade 裁决（P0） |
| AB-R2 | hive 去重（gateway/multi-agent 二份同名同函数，定真身）后再加稳定 ID/深度/TTL | 正交（对方未覆盖） | 待执行 |
| AB-R3 | 派生管线 verifier 署名强制化（E6 `mitre_note` 从字符串升为门） | 延伸 N2（新门三问的实例） | 待设计 enforcement 点 |

## §2 进化蓝图 · neobot（执行环）

| ID | 方向 | 与他窗关系 | 状态 |
|---|---|---|---|
| AB-B1 | MCP 清单漂移监控：指纹已入账，缺基线持久化（readiness 刻意无 store，见该文件注释） | 正交（对方 B2 是 telemetry 导出） | 库已落，后续待 store 决策 |
| AB-B2 | 后果性工具调用经 ApprovalWorkflow（含 TTL） | AB-R1 的另一端，R1 先行 | 待 R1 |

## §3 进化蓝图 · neocode（CLI/TUI）

| ID | 方向 | 与他窗关系 | 状态 |
|---|---|---|---|
| AB-C1 | 长任务 checkpoint/resume（`NtTuiApp` 状态落盘 + `/resume`） | 正交（对方 C1–C3 是 parity/进化/成本） | P1 路线 |
| AB-C2 | help 文案契约棘轮 | **已关**（对方 G1 门纪律的实例） | 完成 |

## §4 缺陷蓝图（T0 五类的架构 enforcement 形态）

| 类 | 结构不变式 | enforcement 点 | 现状 |
|---|---|---|---|
| 静默吞没 | 省略必留痕；空列表≠证明 | unknowns/limitations 台账；回滚验真；未知命令提示 | 已有关闭项（safe_applier/E10） |
| 无预算派发 | 先设预算再派发；越界拒/停/告警 | MCP 1MiB；NTS-E13 saturation stop | 部分（线程/内存预算待查） |
| 无限批准 | 批准必 TTL + 清扫；后果黑名单优先 | `sweep_expired`；E5 动词表 | E5/E9 已关；双轨合一待 AB-R1 |
| 未验真宣称 | 启发式=候选；confirmed 须 verifier 署名 | `NT_CANDIDATE_NOTE`；收据字段 | 声明已关，强制未关（AB-R3） |
| 输入信任 | 外部输入过分类器或 fail-closed | 方差-Drop 分类器；无 shell 执行层；MCP null-safe | 3 项验真 1 项已关 |

## §5 迭代顺序（不可反的三段）

- **Phase A（已关）**：E1–E10、R3/C2/B1 库、T0 成文——证据链完整。
- **Phase B（小项穿插）**：AB-R3 enforcement 点设计、C2 类棘轮复制到他处文案。
- **Phase C（ gated）**：AB-R1（facade 裁决）→ AB-B2 → AB-C1；AB-R2 可与 C 并行。
- **Excluded**：图表渲染器、共享动作层统一注册表、web 渲染全套（Tier4+，无消费者）。

## §6 对账（后人读）

- 对方 N2（新门三问+出生证明）是本批 E4/C2/E10 门纪律的上位版本——新门先对 N2。
- 对方 G1（导出≠接入）即本批 T1（先接线后增强）——同一条，两种表述。
- 对方 G2（提交纪律）即本批 T2 协调税部分——同源（AGENTS.md 2026-10-12）。
- 编号 `AB-*` 永不与 `N/B/C/G` 混用；交叉引用一律带文件名前缀。

## §7 同类缺陷猎取 + 路线更新（2026-10-14）

> 用户指令：分析中途遇到的问题，找同类，进化路线。

| 猎取 | 方法 | 结论 |
|---|---|---|
| 门面导出完整性（E0422 同类） | `binary_analyzer.rs` pub 项 ×17 vs 门面导出比对 | 缺 `BinaryError`（`parse()` 签名正文，门面自述规则要求导出）→ **已补**；`confirm_threats` 无消费者，不导出（T1） |
| raw-string 转义类（E0762 同类） | 无截断 `rg 'r#?"[^"\n]*\\"'` | 仅 `nt_laws.rs` 3 处且全用 `r#"..."#` 正确写法 → **干净，无活** |
| 命令文案漂移类（C2 同类） | 8 个含命令文本文件逐一开码 | **命中真缺陷**：v1 `render_help` 宣称 `/pool /model /quit`，而 v1 回路无斜杠层（`parse_lines` 只懂行协议）→ 按 C2 范式修（纯函数化+契约测试），`ntcode` bin 受益；`channel_cmd` 已是单源范本，无需动 |
| 截断 grep 断言类 | 本会话两处复核（ApprovalWorkflow 13 命中全量；hive 三轮枚举） | 方法已固化为 ④纠正 trail，见吸收账 §15 |

### 路线更新（相对 §5）

- Phase A 追加：v1 help 契约、C2 双代覆盖（v1+v2 各一门）、门面 `BinaryError`。
- Phase B 新增：文案契约模式向其余 6 个命令文本文件推广（逐个开码判定，不批量）。
- Phase C 不变；新增 P1 问题：**v1/v2 双代并存**（`ntcode` 走 v1，`neocode` 走 v2）——
  长期裁决是退役 v1 渲染路还是 charter 双轨，本轮只记录不动。
- 留置不变：R1/C1（等 dialogue 他窗 WIP 落子）；门脚本/榜单仍外部阻塞。

## §8 下一步执行状态（2026-10-14 晚）

> Phase B 文案契约推广完成三处（v2 help、C2；v1 help；headless help），
> 门面 `BinaryError` 已关。以下为执行中冻结的诚实快照。

| 项 | 状态 | 证据/备注 |
|---|---|---|
| v1 help 修（去假广告）+ 契约测试 | 代码齐，单测 15/15 绿（含新门），**留置未提交**（同文件无他窗块，但 R1/C1 依赖链未解，见下） | 实际留置原因是 crystal_dialogue 混入，下同 |
| headless help（补 `/hooks` `/path`）+ 纯函数化 + 首个测试模组 | 代码齐，`check --lib` 绿；**测试未跑**（HEAD 红，见下） | 留置未提交 |
| R1/C1（tui）+ derives（dialogue/crystal） | 工作树全绿（13462/0，含新测试） | crystal_dialogue 混他窗 distill WIP（+173），整文件留置；tui 连带留置 |
| HEAD 红 | 非本人：`074caec36` 引入 98 处 `format!` 无占位符（test 靶）+ `nt_engine.rs` trait 失配（E0407/E0599）；其后两笔他窗提交未修 | `check --lib` 亦被 neobot 依赖链带红；只报不碰 |
| types 437→436 | 他窗 `074caec36` 删死代码所致（本目录 log 为证），非本人 | 无需动作 |
| B1/B2/R动词 | 已提交（`5e3b65246`），当时全绿；现因 HEAD 红不可复验 | 提交时证据有效（bridge 10/10、neobot 1008/0） |
| 待他窗 | dialogue 落子 → R1/C1/v1-help 原样提交；HEAD 转绿 → headless 测试补跑 | 本文件届时追加 §9 关闭项 |

## §17 剩余任务裁决表（2026-10-14 晚-7，最终版）

> 每项只给一个最优解 + 落点 + 谁动手。不开新口子。

| # | 剩余项 | 裁决（最优解） | 动手方 |
|---|---|---|---|
| 1 | B1-doctor 触发面 | **CI 定时任务**（周级，对 pinned 生产 MCP 跑漂移审计）＋手动诊断 API 保持现状；**不进 boot/readiness**（spawn 禁令是架构决定，不动摇） | 需 CI  owner 加 workflow |
| 2 | AB-R3 强制点 | 不变量前置：**首个消费 threats 的告警面必须门控 `threats_state==confirmed`，否则大声拒绝**（log＋metric，永不静默丢） | 告警面出现时 |
| 3 | T0 采用 | **PR 模板检查项**，不是新门（新门要自证＋维护；checklist 零成本） | 评审流程 owner |
| 4 | 配额联合 | 定为 spec-until-consumer；dispatch spine 落地时复议 | 主架构 |
| 5 | 门常态化 | lock-audit 进 pre-commit 链（秒级已实测）；license 门进 CI（vendored 变更稀少） | 门 owner |
| 6 | 榜单 | 维持封存；直接 URL intake 已覆盖需求 | — |
| 7 | 他窗三处红 | 等修；复验命令已留（`check --lib`＋三 crate＋双 bin） | 他窗 |

## §16 状态纠正＋剩余任务矩阵（2026-10-14 晚-7）

> ④纠正：§8/§11 的“R1/C1 留置”已过期——`d8bf30508` 早已提交
> （HEAD 内 `demand_to_action`/`save_checkpoint_to`/`app_slash_at` 11 命中，
> 工作树零遗留）。“留置中”是 stale 模型误报，原判（当时 blocked）保留，
> 现状更新为**已关**。教训同 L9。

| 项 | 性质 | 出路 |
|---|---|---|
| R1/C1/v1-help/headless/threats | ✅ 已关（`d8bf30508`），误标留置已纠正 | 无 |
| B1-doctor 触发面 | 对话内任务，需产品决策：(a)独立诊断命令 (b)放宽 readiness spawn 禁令 (c)CI 定时 | 你点一个就接 |
| AB-R3 强制点 | 对话内任务，需选：(a)收据加 `threats_state` 机读字段（可直接做）(b)等告警消费者 | 你点，(a)可当场做 |
| 配额联合 | 对话内任务，需架构裁决：thin helper vs spine 路由 | 主裁决 |
| T0 采用 | 我写了，采纳是 owner 动作 | 需评审流程权限 |
| 他窗三处红 | 非对话内可动（公约） | 等修 |
| 门脚本 | 本树不存在；重写是大活，需立项 | 需立项 |
| 榜单全量 | 可做但性价比极低（JS 渲染基建换一份趋势清单） | 建议封存，坚持就开 |

## §15 R1 账本缝＋全量复验（2026-10-14 晚-6）

> 自查项关闭：`prompt` 内联记账循环抽成 `record_ledger_replies(engine, submitted, replies)`，
> 全局路径与单测共用；新单测只用隔离引擎（全局污染向量拔除）。
> 另澄清留置史：R1/C1 等实为 `d8bf30508` 已提交，中间“留置中”表述是 stale 模型——
> 以 `git status` 为准，不以记忆为准（教训 L9：状态断言只信实时取证）。

| 面 | 结果 |
|---|---|
| neotrix lib | 13499/1（唯一红=他窗 B3，隔离复现，与本批无关） |
| neobot / types / gateway / bins | 1023/0，436/0，33/33，reabin 3/3，headless 1/1 |
| multi-agent test 靶 | 老红（coordinator WIP），只报不碰 |

## §14 外部引文一手验证＋能力骨架裁决＋统一构建（2026-10-14 晚-5）

> 本轮只读搜索、不动码（动码项已在 §13 关闭）。以下全部开码/一手验证。

| 项 | 验证 | 结论 |
|---|---|---|
| AG-UI 协议引文 | 一手 `docs.ag-ui.com/introduction`：open/event-based；三层栈 AG-UI（人机）/MCP（工具）/A2A（agent 间）；构件含 Interrupts（HITL 不丢状态）、sub-agents、shared state、生成式 UI（静态/声明式）、前端工具调用；**Rust SDK 存在**（community `ag-ui-client`） | 引文有效，升级为一手。三层栈与我方（TUI 事件/MCP stdio/hive 路由）逐层对应；Interrupts 不丢状态即 R1/C1 方向；Rust SDK 只记互操作路径，不引依赖 |
| 能力树注册 | `nt-core-capability-tree`（318 节点门）跟踪的是**执行器**（spine `register(exec)`），我方新增全是既有结构的方法＋纯函数，无新执行器 | **不注册**（类型正确：方法≠能力）；误注册才是污染 |
| 统一构建 | `cargo check --workspace`（lib+bins）0 error | 绿；`--all-targets` 仍属 owner 域（他窗 test 靶红历史），本次不跑全量 |
| 配额/doctor/门/榜单 | 沿用 §11（无新证据不开新口子） | 不变 |

## §16 门复活＋B1闭环＋机读确认态（2026-10-14 晚-6）

> 迁移窗落地 `plugins/scripts`（192 门禁脚本入库）后，长期挂起的两门首次可跑。

| 项 | 结果 |
|---|---|
| 锁审计门 | `--selftest` PASS（2/2）；整树扫描 `neotrix-core/src` **0 可疑**（含本批全部 `.rs` 改动） |
| 许可门 | clean（无 vendored 树；本批零逐字代码，与 B10.4 记录一致） |
| B1 关到底 | `audit_config_drift`（无 spawn，可进 `readiness`）+ `readiness` 第 5 项接线（Removed→blocking/New→advisory）+ 3 单测；bridge **12+/12+** 全绿 |
| AB-R3 机读态 | 收据 `threats_state`（恒 unconfirmed）+ `threats_confirmed_by: null` + `NtConfirmState::as_str`；reabin/bin 绿 |
| 全量复验 | lib 13511/1（唯一红=他窗 B3，隔离复现）；neobot 1028/0；types 436/0 |

### 教训 L9/L10（本轮实罚）

- **L9 未跑测试不许“修”**：`write_config` 调用点本无错，误判 format 转义去“修”出真 bug（双花括号落盘致 JSON 非法）。修前必须先跑出红。
- **L10 finder 撞车**：新测试的条目定位撞上既有检查项（blocking 项含同一子串）——按**自家文案**精确定位，不按业务子串。

## §13 深度评测（2026-10-14 晚-4，全量四 crate＋双 bin）

| 面 | 结果 | 说明 |
|---|---|---|
| neotrix lib | 13495/1 | 唯一红是他窗 `nt_approval` B3 foreclosure（`git reset --hard` 期望错配），**隔离复现**，与本批无关 |
| neotrix bins | headless 1/1，reabin 3/3 | — |
| neobot lib | 1023/0（重跑后） | 中间红一次（路由取消换成员重试），隔离绿＋重跑绿＝flake；见下 |
| types / gateway | 436/0，33/33 | — |
| multi-agent lib | test 靶红（coordinator WIP 引用不存在的 `Parallel`） | 老问题，只报不碰 |

### 评测出的核心建议（按优先级）

1. **P0（他窗）：修 B3 + coordinator + star_atlas**——三处红全在他窗文件，本批绿的前提是它们转绿。
2. **P1（自查项）：R1 ledger 测试写全局账本**——本批自留的气味：`prompt_records_ledger` 污染进程级 `global_approval`，
   与 B3 类全局断言测试同进程跑即埋雷（本次 B3 系自坏故未爆）。建议给 `NtChannelHuman`
   加账本注入缝（默认全局，测试传隔离引擎），动前先有缝。
3. **P1（flake）：路由取消重试测试加隔离/重试**——evm.rs 前科同类；本次翻转实证。
4. **P2**：B2 熔断名单保持最小（前缀规则已钉 `sender` 反例）；effect-time 重验仍是 B2 后续。
5. **不做**：其余沿用 §5/§7/§11（配额联合、doctor 入口、门脚本、榜单）。

## §12 五源熔炼 + 文献对照（2026-10-14 晚-3）

> 取源：API 元数据全量 + README 一手（cherry 仅元数据，AGPL 不取码；
> yigezi 按 API（NOASSERTION）记，README 自称 MIT 仅备考）+ plugin 市场文献。
> 本轮**零代码改动**：候选逐条开码核实，或已具备、或无槽、或误报类——
> 证伪了就不动（R-SCAN）。

| 来源 | 信号 | 许可 | 判定 |
|---|---|---|---|
| yigezi（43★，汉字形音义族） | “查不到→—不编造”+已知局限章+离线单文件+子集化（25.8→8.5MB）+第三方表 | NOASSERTION | 📋 方法论印证（诚实/节俭/溯源即我方纪律），无 Rust 码可取 |
| awesome-design-md（121K★，MIT） | DESIGN.md=AGENTS.md-for-looks；9 节格式（主题/色/字/组件/布局/纵深/禁忌/响应式/提示词） | MIT | ✅ 已具备：`nt_tui_theme.rs` 即机器可读设计 token（实测零散色 mar 在外）；不立新 spec（ratatui≠web） |
| fastclaw（1365★，Go） | env-only 启动＋DB 运行配置；key 三档＋轮换；sandbox 双模；歧义永不猜；agent_quota | source-available（禁 SaaS 托管） | 📋 设计参考；歧义类比 pool pinning 开码无对应（单扁平命名空间，无 id/名双空间） |
| cherry-studio-app（4K★，TS 移动端） | 多 provider 聊天面 | **AGPL-3.0**硬停 | 📋 仅主题映射 neobot desktop |
| claude-plugins-official（38K★）+ 市场文献 | 插件标准：manifest＋commands/agents/skills/hooks＋.mcp.json、自发现、kebab-case、`${ROOT}` 可移植、失败隔离、生命周期四态、marketplace.json | Apache-2.0 | ✅ loader/validator 已有对应实现；见下两条 |

### 本轮唯一真发现（开码证实，均不改码）

1. **4 个无 SKILL.md 目录是合法非 skill**（runner/e2e 脚本/静态资源）——关键词扫描会报 4 条假缺陷，R-SCAN 反向样本。
2. **`SkillValidator` 本身零消费者**（自家 `security-wiring-baseline.txt:947` 在案）。
   若未来接线：SKILL-001 会对上述 4 目录误报 Error——接线前须先加 support-dir 豁免，
   否则门一上线就报假红。现为 advisory，不动。
3. **配额双缺口**：crystal `tool_quota` 与 fastclaw `agent_quota` 皆存在、皆未接 dispatch——
   合并为 P1（见 §13 新增项）。

## §13 路线更新（相对 §5/§7）

- Phase B 追加：validator 接线决策（先豁免后接线）→ P1；配额联合 P1（见上）。
- 其余不变；留置与外部阻塞沿用 §8/§11。

## §10 晶体核心蓝图补齐（2026-10-14）

> 接 §1–§6（内核通用），本节只写 crystal-core 特有（`l5_cognition/nt_crystal_core/`，
> 54 文件：内核 14 + plugins 30 + 门面/测试）。开码接地，非转述。

| 域 | 现状（file:line 级） | 吸收映射 | 缺口/建议 |
|---|---|---|---|
| 四层本体 | `mod.rs:11-23` 身份/知识/经验/进化四模块 + `CrystalCore` 四合一（194） | — | 无 |
| 原子存档 | `save()` tmp+rename（pid+seq 防抢）+ 代际轮转 5 代 + `.bak` legacy；`load()` 逐级回退 | 与 RemoveMacAI journaled-undo 同律（先记旧再写） | 无 |
| 插件契约 | `plugins/nt_plugin.rs` 12 维 trait（能力/分组/apex/配方/溯源/投机/裁切/契约/扇出/配额）+ Registry（登记/配额台账/溯源缺口/组合闭包/投机门）+ `register_all` 30 插件 + fail-closed 全链 | Billy/GPT-5 式“能力声明必须可调用”即其 `capabilities` 条款 | 配额零外部消费者（27 命中全在 nt_plugin.rs 内）→ P1：名录非电网，调 dispatch spine 还是 charter，需主裁决 |
| 驱动循环 | `NtInnerLoop` 无状态（config+max_rounds）；`drive_with_sink` 内 `resolved: HashSet` 轮内有效，返回即丢；`verified_reply` 学科（Converged 给融合，Stalled 给显式未完成声明） | R1 接其消费的 replies；C1 只覆盖 UI 侧 | **AB-CRY-2**：`resolved` 进 `NtInnerLoopOutcome`（3 构造点 + 2 测试构造点），resume 免重问——spec 已齐，文件正被他窗编辑，10 分钟规则下不动 |
| 威胁养料 | `nourishment_from_binary_analysis`（计数→文本→置信 ladder，0.92 封顶） | E6 mitig→`threats` 段跟进（本轮已关，只进文本不动 ladder） | 关 |
| JEV/校准/eval | `nt_jev*`、`nt_eval_loop` 在位，R1 消费方 6 处 | 未动（超出本批接地半径） | 不动 |

## §11 本轮执行记录（2026-10-14 晚-2）

| ID | 结论 |
|---|---|
| R1/C1/v1-help/headless/threats | 全可提交（hunk 逐文件确认为本人；`nt_crystal_dialogue.rs` 已干净——他窗 distill 落子时带走了我的 derives，但该文件**此刻正被编辑**，resolved-IDs 不碰） |
| 配额 | 零消费者实锤（27 命中单文件），P1 设计项：register 名录语义下配额无执行点 |
| B1-doctor 触发面 | 仍缺产品入口（沿用 §9 结论） |
| HEAD 红 | `star_atlas` 未跟踪半成品 + 他窗 trait 失配曾致 test 靶红；以 `check --lib` 绿 + 独立 crate 实测为准推进 |

## §9 同步搜索落点 + 本轮执行（2026-10-14 晚）

> 三路搜索（MCP 漂移 / 审批 TTL / TUI 恢复）与生态共识对照，取可执行子集。

| 搜索结论 | 落点 | 状态 |
|---|---|---|
| 漂移须分 breaking/info（mcpdrift/mcp-sentinel 共识：删=破，加/改描述=信息） | `DriftKind::is_breaking`（名目删减即判据；per-tool schema 存证是后续） | ✅ bridge 12/12 |
| 工具影子碰撞（mcp-audits MCP015–017：跨 server 同名致路由错） | `detect_shadowing`（精确+归一）并入 `audit_manifest_drift`（与基线无关，每轮报） | ✅ 同上 |
| 恢复的是会话不是世界（Codex：transcript 滞后磁盘，以 git/tests 为准） | `/resume` 确认行追加“工作区以实际现状为准” | ✅ 代码齐；测试因 HEAD 红未跑，留置 |
| 批准≠执行时授权（Temporal：长等待后执行前重读授权；Gatekeeper：HMAC 绑定工具+参数+过期） | B2 后续：effect-time 重验；现有 TOCTOU 指纹已覆盖内容绑定 | 📋 设计项，未开工 |
| headless 测试 | Untacked `nt_star_atlas.rs` 半成品（`{`/`];` 配错）致整树 test 靶红；`skill_loader` 系已修 | 只报不碰；bridge 独立 crate 已验 |
| R1/C1/v1-help | 仍等 crystal_dialogue 他窗 WIP（+173）落子；tui/dialogue 全系本人 hunk | 留置，工作树证据有效 |

## §15 toy 退役后的标准路线（2026-10-14，吸收账 §26–§27 同源）

> L3 `approval_workflow` 已删（零消费者三轮确认，`check --lib` 0 error，
> codemap 删 scratch 重建 3821→3820 PASS）。审批域现只有一条活路
> （R-A1–R-A4，见吸收账 §27），后续审批需求一律走 L6 引擎或 turn 门，不开新面。
> 复活门槛见被删模块原 `mod.rs` 头注（已同步更新）。

## §21 前置修复 sweeping＋遗留统一结论（2026-10-14 晚-8）

> 本轮只核查不新开：全部本人代码已在 HEAD（工作树本域干净），
> 他窗活跃文件一律只读。结论先行：**无本人待提交物，无新增缺陷项**。

| 核查 | 结果 |
|---|---|
| 本人遗留 | 零（R1/C1/threats/help/bridge/agent/漂移/动词表全在 HEAD，可复查；“留置中”表述已随 §16 纠正） |
| 他窗 `audit/binary_analyzer.rs` +10 头注 | 独立确认双实现格局（审计侧零消费者、生产走 shield 大实现）——与 E2 接地**同构会师**，不碰 |
| 他窗 `rsi_exam.rs` 大 WIP（VersionHistory/故障定位系） | HOT（10 分钟规则命中），不碰；威胁段契约（我方收据字段）不受影响 |
| 他窗三处红 | B3/coordinator/star_atlas 仍红（star_atlas 系未跟踪半成品），等修 |
| AGENTS.md 路径迁移 | `plugins/scripts/`→`plugins/scripts/`；本文件命令已是新路径，无需改 |
| 门/榜单/doctor/T0/配额 | 沿用 §11/§17，无新证据不开新口 |
