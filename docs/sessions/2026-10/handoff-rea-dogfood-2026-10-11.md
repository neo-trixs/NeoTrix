# Handoff — REA dogfood: DSH 生态逆向重构 neobot（2026-10-11）

## 1. 会话标识

- 窗口：主工作树（opencode）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 时间：2026-10-11（承接同日 `morluto/rea` 吸收会话）

## 2. 目标

> 用刚吸收进 NeoTrix 的 REA 判据（权威格 / fail-closed 账本 / canonical digest /
> 「缺覆盖 = unknown 而非 absence」）逆向分析 10 个 DSH 生态仓库，并据此重构 neobot 架构。

## 3. 已完成

- [x] **信号初筛**（10 仓，零克隆）：`notes/rea-dogfood-neobot-recon-2026-10-11.md` §0。
      关键发现：**7/10 是同一个 `deepseek-harness`/`dsh-plugin` 生态**（一个架构复制 7 份，
      不是 10 个独立设计）；许可三分裂（MIT×5 / 无许可×4 / CC0×1）。
- [x] **定位权威架构契约**：`dsh-tauri/deepseek-harness-desktop/docs/specs/plugin.host.md`
      + `plugin.host.service.md`（两文件首行「该文档已固定，禁止修改」⇒ 生态协议 SSOT）。
- [x] **neobot 现状 grounding**（读函数体）：插件面 222 行 / 4 字段；能力注册 L0 真源
      `nt_core_capability_types.rs:532`；已有「零读点」自检 `nt_capability_registry.rs:174`。
- [x] **重构落地**（R-P79 生产接线，见 §4 表）：`nt_plugins.rs` 加 `ProcessAuthority` /
      `ContractGap` / `PluginContract::audit` / `audit_registered`；`nt_surface.rs` 加
      `RejectReason::PluginContract` 并在 `assemble_with_plugins` 接线。
- [x] **三处契约申报**：`nt_mcp_bridge.rs`（ExternalService）、`nt_self_forge.rs`（ControlledReplay）。
- [x] **验证**：`cargo test -p neotrix-neobot --lib` **710 passed / 0 failed**；
      `nt_plugins` 13 passed；变异 A/B **均见红**（4 failed / 2 failed）后还原；
      `nt_lock_audit` 0 命中；主 crate `cargo check` RC=0。
- [x] **落账**：本文件 + `notes/rea-dogfood-neobot-recon-2026-10-11.md` §6。
- [x] **8caf98b74 已提交**（归属自查: 4 文件最近改动均为本会话, 无人扫入）。
- [x] **语义修正**（同日续作）：契约缺口**从 `rejections` 移出**，改独立字段
      `AssembledSurfaces::contract_warnings` —— rejections 语义是「没装配」，
      塞进去 = 界面谎称插件被拒绝。并消除一处**顺序依赖偶发红**
      （全局注册表被他测试污染 ⇒ rejections 断言）。
- [x] **R-P79 真生产接线**：`bin/neobot.rs` `cmd_run` 调
      `nt_plugins::init_and_audit(&cfg.data_dir)`，缺口打 stderr、装载失败不杀 run。
      此前 `init` 生产调用方为零（nt_surface.rs 段头已记录的缺陷 #2）⇒
      生产里 lookup 永远 miss。**真实冒烟实证**：`NEOBOT_DATA_DIR=/tmp/... neobot run`
      打出 `plugin contract gap: smoke_legacy v0 auth=undeclared(未声明) ...`，
      run 正常 `status=done`。
- [x] **变异 C**：`init_and_audit` 恒返回空 ⇒ 单测见红（1 failed），还原后 14/14 绿。

## 4. 本会话改动文件

| 文件 | 改动 | 可独立提交 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_plugins.rs` | 契约层 + 审计 + `init_and_audit` + 10 测试 | ✅ |
| `crates/neotrix-neobot/src/nt_surface.rs` | `contract_warnings` 字段（语义修正后）+ 触发测试 | ✅ |
| `crates/neotrix-neobot/src/nt_mcp_bridge.rs` | MCP 权威申报 + 测试字面量 | ✅ |
| `crates/neotrix-neobot/src/nt_self_forge.rs` | forge 权威/schema 申报 | ✅ |
| `crates/neotrix-neobot/src/bin/neobot.rs` | `cmd_run` 接 `init_and_audit`（真生产入口） | ✅ |
| `notes/rea-dogfood-neobot-recon-2026-10-11.md` | 取证 + 重构实录（notes/ gitignored，只在磁盘） | ➖ |
| `docs/sessions/2026-10/handoff-rea-dogfood-2026-10-11.md` | 本文件 | ✅ |

## 4.5 第三轮续作（input_schema 执行层, 已进 `a23618de8`）

首轮把 `input_schema` **只审计不执行** ⇒ 「声明了没人验」。本轮补上执行：

| 项 | 内容 |
|---|---|
| `check_value` | 递归校验 JSON Schema **已支持子集**（`type`/`required`/`properties`/`additionalProperties`/`items`），违规定位到字段路径（如 `paths[1]`） |
| `KNOWN_SCHEMA_KEYWORDS` | 集外关键词（`minLength`/`pattern`/`enum`…）**不强制**，由 `audit` 报 `schema_partially_enforced`（非 blocking）—— 「声明了却没验」不得伪装成「已验证」 |
| `check_args` 接 `invoke` | 校验在 **spawn 之前** fail-closed；未声明 schema（=没有契约，非契约为空）跳过 |
| 不引入依赖 | 仓内 `OutputValidator` 只查「是不是合法 JSON」（`_schema_str` 被丢弃），复用会假绿 ⇒ 自建子集校验器 |

⚠️ **双窗联合落地**：他窗同期做 NTH-A1 统一契约注册表（`nt_contract_registry`/`nt_dispatch_spine`），消费本窗的 `PluginContract::audit`/`contract_warnings`，并修了本窗 `collect_unrecognized` 的属性名误报 bug。两批改动交织于 `nt_plugins::init` 同一函数且互相引用 ⇒ 无法按 hunk 分离，合并态全绿（**750 passed / 0 failed**）后一并提交，归属在 commit message 注明。

验证：`nt_plugins` 22 passed（+8 schema 回归）；合并态全量 750 passed；`nt_lock_audit` 0。

## 4.6 第四轮续作（schema 校验的触发面收口）

**扩不扩关键词的判据（先问再做，不为不存在的需求造复杂度）**：全仓扫真实
`input_schema` 只用到 `type`/`properties`/`required`/`additionalProperties`/
`description` —— 集外关键词（`oneOf`/`pattern`/`minLength`…）**零使用** ⇒
**不扩** `check_value`。未来真用到时，`schema_partially_enforced` 缺口会先喊。

**补三处触发测试**（原只有 `check_args` 本体单测，未证明真会被调）：

| 测试 | 钉住的判据 |
|---|---|
| `invoke_rejects_bad_args_before_spawn` | 校验在 **spawn 之前**：`command` 指向不存在的二进制，仍拿到 `rejected args` 而非 `spawn failed` ⇒ 顺序对、非法入参不消耗进程创建 |
| `invoke_passes_compliant_args_through_to_spawn` | 合规 args **放行到真 spawn**（`/bin/cat` 回显）⇒ 校验不误伤 |
| `nt_agent::插件入参违规在生产派遣链上被拦` | 整链 `tool_call → execute_tool → 脊柱 → invoke → check_args` 真会拦；判据是**契约拒绝**而非 `unknown tool`/spawn 错 |

**变异 D**：`check_value` 恒放行 ⇒ **5 条测试**齐红（含 invoke 顺序测试），还原后 24/24 绿。⇒ 门能证明自己会失败，不是装饰。

**架构澄清**：对方窗 NTH-A2/A3 把 `execute_tool` 改走 `nt_dispatch_spine`，脊柱报
「没声明契约」的 gap（不阻断）；我的 `check_args` 管「声明了但入参违规」的拦截。
两者**互补不重复**：gap 是「有没有契约」，check 是「契约内容被违反」。

⚠️ **又一起并发阻塞（已收口）**：对方给 `ToolOutcome` 加 `authority` 字段
（NTH-A3）却漏补 3 处构造点 ⇒ 整 crate 编译红 3 分钟+，卡住我验证。按纪律
不动他窗文件，等他自补（其间 `nt_agent` mtime 三次变化，最终 07:39:48 停笔）。
合并态全绿后联合提交。

验证：合并态全量 **760 passed / 0 failed**；`nt_plugins` 24 passed；变异 D 见红；
`nt_lock_audit` 0。

## 4.7 第五轮续作（插件装载补齐入口，已进 `17ae85815`）

**发现**：上一轮 R-P79 只把 `init_and_audit` 接在 `cmd_run`。取证（逐入口查
`execute_tool` 可达性）发现另有三条**同样会跑到工具执行**的入口，其
`nt_plugins::lookup` 恒 miss：

| 入口 | 工具执行路径 | 装载点 |
|---|---|---|
| `neobot run` | `run_local_turn_* → execute_tool` | 已有 |
| `neobot -p`（`cmd_print`） | `run_local_turn_stream_as → execute_tool` | 本轮补 |
| `neobot routine sweep` | `sweep_routines → nt_routine:94 → run_local_turn_as` | 本轮补 |
| `neotrix dialog`（跨 crate） | `entry/dialog.rs:168 → run_local_turn_as` | 本轮补 |
| `neobot channel once/serve` | `run_once → on_inbound → run_local_turn_cancellable` | **本轮补（见下方更正）** |
| `neobot agent run` | **无缺口**：`agent_run_with_steps` 是 POST 到远端 HTTP，agent 循环在晶体核心上跑，本进程不碰 `execute_tool` | 不需 |
| `nt_http_engine.rs:1602` | 在 `mod tests`(1092) 内 ⇒ 仅测试调用 | 非缺口 |

**⛔ 本节的一处自我更正（保留原样以留证）**：本轮第一次枚举时用
`rg "run_once\(" | head -5`，前 5 行全被 `nt_channel_serve.rs` 内部的测试行占满，
**bin 的生产调用点被 `head` 截掉**，我据此写下「`run_once` 无生产调用方 ⇒ 不可达」
并写进了报告与表格。随后复核发现 `bin/neobot.rs:752/784` 确有
`cmd_channel_once` / `cmd_channel_serve` 调用 ⇒ **频道路径是真缺口**，已补接线。
教训（对应 R-GRAN 取证粒度纪律）：**截断的 grep 只能支持「存在某调用点」，
不能支持「无生产调用方」这类关于整体的否定断言**；否定断言必须用**无截断**
的完整枚举或计数（`rg -c`）取证。

**⛔ 被否决的方案（值得留档）**：在 `run_local_turn_inner` 里逐轮 `init`
（一处覆盖全部入口 + 热插拔）。**实测会坏**：`init` 是 `*all = loaded;`
整表替换，逐轮调用会静默擦掉库消费者 `register_one` 的程序化注册 ——
并行单测里别的用例跑一轮就把本会话生产链探针擦没，`插件入参违规在生产派遣链上被拦`
假红（单跑 `--test-threads=1` 绿 ⇒ 坐实是跨测试污染而非逻辑错）。
生产含义同理：库消费者注册完再跑一轮，注册就消失了。⇒ 改为**按入口显式接线**，
共用 `load_plugins_reporting_gaps()` 抽函数（复制粘贴只会让第 5 个入口再漏）。

**变异验证（接线是否真实生效）**：移除 print/sweep 两处接线后重新构建，
两入口的契约缺口行 `1 → 0`（见红），未变异的 `run` 仍为 `1`（对照组）；
还原后三入口均 `1`。⇒ 缺口行是能触发、能区分的判据，不是装饰。

验证：`neotrix-neobot --lib` **773 passed / 0 failed**；`cargo check -p neotrix` 0；
`nt_lock_audit` 0；`git log -S` 归属自查通过。

⚠️ **提交夹带声明**：`bin/neobot.rs` 里同时含他窗**未提交**的 NTH-A4
`AssemblyAudit::run` 块（同文件无法拆分提交）。已核实：① `git log -S` 确认该块
从未进过任何 commit；② 变异还原用的是本轮变异前的备份，内容与其 WIP 一致、未改动；
③ commit message 正文已显式声明夹带。教训：**共享树里不要用整文件 `cp` 还原**，
本轮侥幸无损是因为备份早于变异、且还原后逐行比对过 diff。

## 4.8 第六轮续作（把装载约束钉成门 + 抓出两个真缺口，已进 `4aeb464d3`）

**新增门 `scripts/ops/check_tool_entrypoints.py`**（最高优先建议的落地）：
判据 = 「每个能到达 `execute_tool` 的函数，其反向调用链上必须有装载点」，
可达性**向下传播到定点**（否则新增「直调 `on_inbound` 却不装载」的入口会漏报）。
配 `--selftest` 合成夹具：有装载放行、无装载报红 ⇒ 门不是恒绿装饰。

**门抓出的两个真缺口（本轮修复）**：

| 缺口 | 实情 |
|---|---|
| `cmd_routine_fire`（`neobot routine fire`） | 上轮只枚举了 `routine sweep`，这条入口**完全漏接** |
| `dialog.rs` 装载落点错误 | 装在了 `say`(118) 而非入口 `run_dialog` ⇒ 上轮「dialog 已装载」的说法**不成立**；已上移到入口层 |

**⛔ 门自身三次失效（都是实测，不是推演）**：
1. **豁免语义**：初版 `ROOT_EXEMPT` 在 `covered()` 里直接返回 True，而 `real_main`
   调用所有 `cmd_*` ⇒ **摘掉 `cmd_print` 的装载点，门仍 PASS**。教训：豁免只能让
   节点「不被报告」，绝不可作为装载证据。这条正是项目教训「报 PASS 却结构上不可能失败」。
2. **节点身份**：按**裸名**建索引 ⇒ core 的 `run_experiment` 继承了同名 core `run_once`
   的可达性（后者又与 neobot `run_once` 同名）⇒ 假告警。改为按函数定义建节点。
3. **名字解析**：限定名只支持一段 `::`，`neotrix_neobot::nt_channel_serve::run_once`
   整条漏掉；且「跨 crate 同名 ⇒ 整条边作废」误杀同 crate 合法边。

**变异验证**：摘掉 `cmd_routine_fire` / `run_dialog` 任一装载 ⇒ 门 RC=1；还原 RC=0。
冒烟：`neobot routine fire --name nosuchroutine` 打出契约缺口行。

**API 装载契约（建议 #2）**：`run_local_turn_cancellable` 文档写明「调用方必须先
`init_and_audit`」，四个同族函数各加一行指针；`on_inbound`/`run_once`/`sweep_routines`
同样标注；`agent_run_with_steps` 标注「**非缺口，勿当缺口去修**」（agent 循环在远端）。

### ⛔ 本轮最贵的一课：`--only` 绕过 index 拆分

我为避免夹带他窗 WIP，先用 `git hash-object -w` + `git update-index --cacheinfo`
把 index 换成「HEAD + 仅我的 24 行 doc」，再 `git commit --only <paths>` ——
**`--only` 取的是这些路径的「工作树」内容，无视 index** ⇒ 拆分被彻底绕过，
他窗 `nt_agent.rs` 的 **83 行 WIP** 随提交进入（已 amend 补夹带声明，内容未变）。
⇒ **共享工作树里 `--only` 无法排除同文件的他人 hunk**；要真拆分必须先把他人的
WIP 移出工作树，或不按路径提交。⛔ 别在 index 上做手术后再指望 `--only`。


## 4.9 第七轮续作（未声明权威闸门 + 活性门 + 两条硬规则）

| 提交 | 内容 |
|---|---|
| `95185c7d5` | **未声明取得边界的插件在生产链上被拒不执行**（建议 1 落地） |
| `4f13a9c41` | 能力模块活性门 + pre-commit 检出「`--only` 绕过 index」（建议 2/3/4/5） |
| `9930fa9ec` | 「配了 MCP 却没注册」进启动审计（建议 2 的最优解） |

**⛔ 上一条建议的前提被实测推翻（留档）**：曾写「MCP server `input_schema`
恒 `None`、每次启动必报」。实测 `init_mcp_bridge` / `register_mcp_servers` /
`load_mcp_servers` **生产调用方全部为零**，bin 不碰 mcp ⇒ 没有 MCP 工具被注册
⇒ 那条缺口在生产中**根本不发生**。补 schema 在桥接线前无意义。
真正的缺口是 R-P79 又一次：**能力完整、有单测、生产零调用**。

**建议 1 落地**：`execute_tool` 插件分支加窄口径闸门，`authority == Undeclared`
⇒ 拒绝。口径窄到只拦「没声明」：已声明三档与内置工具不受影响（MCP 属
`ExternalService`），实测 773→775 全绿无一既有测试受影响。
变异 E（闸门恒放行）⇒ 拒绝测试见红，诊断「拒绝必须发生在 spawn 之前…spawn failed」。

**新门 `scripts/ops/check_capability_liveness.py`**：列出受盯能力模块里
`pub fn` 零生产调用方者；棘轮语义（`PASS 0 new`）+ `ALLOW` 登记写理由 + `--selftest`。
门自身开发中修正四处（都是实测）：方法被误报（`x.foo()` 不被裸名识别）⇒ 加
`is_method`；`is_method` 比较方向写反；单行函数体的调用在定义行上不扫就漏
（且必须排除函数自身名，否则人人「自调用」）。

**建议 2 最优解**：不是接线 MCP（那是产品决策），而是让「配了却没注册」在
**启动审计里显形** —— `CapabilityAudit.configured_absent`，只读配置与注册表、
⛔ 不做 MCP 握手。变异 F 证明该测试会红。

**建议 4**：`AGENTS.md` Always-On 新增三条规则，各带实测依据 ——
① `--only` 取工作树内容无视 index（夹带 83 行实证）；② 新门必须先证明自己会失败；
③ R-GRAN 否定断言须无截断取证（`head -N` 翻车实证）。

**新发现并落门：`check_unwired_spec_ratchet.py`（`6fbd14ea0`）**
本仓有一条**自维护的诚实台账**：代码里 `nt-unwired-spec` 标记处 = 「填了 /
声明了但全仓无读点」的规格，每条带日期实测 + 「勿删」理由。实测 **169 处 / 112 文件**
（112 个文件里最多的是 `nt_mind_background_loop/config.rs` 6 处）。
诚实记账但**不可度量** ⇒ 没人知道它在变大。新门只做一件事：**新增即红**
（棘轮，`PASS 0 new`；收紧时 `--update-baseline`）。`--selftest` + 真实树注入验证。

⛔ **我自己的错误数字（留证）**：动手前报过「513 处」—— 错在统计命令用
`rg -o '[0-9]+'` 从「文件:计数」行抽数字求和，而路径含 `l1_action`/`l4_emotion`
等数字 ⇒ 把路径里的数字也加了进去。干净求和与门一致：**169**。
⇒ 同类错误在 R-GRAN 规则立规后仍再犯一次，说明「立规」本身不足以防，须靠门。

**建议 5 的诚实边界**：pre-commit 已加「index/工作树分歧」告警（实测会响），
但**真正的夹带（同文件他人 WIP）无法可靠自动化** —— 实测 8 个近期提交作者
**全是 `openhands`**，git 分不出窗口 ⇒「这处改动是谁写的」不可判定。
据此**没有**建第二个门（那必然是「静默通过」的门），改为写成 AGENTS 规则。


## 4.10 第八轮续作（CI 接线 + MCP 桥按规格接线）

| 提交 | 内容 |
|---|---|
| `789f81e90` | 入口门覆盖语义精化 + 三门接进 CI；**并修复被他人提交卷入的变异探针** |
| `68bb6e832` | `dialog.rs` 接入 P3 MCP Bridge + 活性门豁免账更正 |
| （随他窗 `83517d280` 入库） | `bin/neobot.rs` 的 `init_mcp_bridge` 接线 |

**⛔ 事故：变异探针被他人提交卷入主干。** 为验证门会红，我在 `cmd_print` 注入
`MUTATION-G`；**在我还原之前**他窗提交，把处于探针状态的工作树文件扫进 commit
⇒ HEAD 短暂处于「print 入口不装载插件」。已修复并补规则：**变异探针不得在工作树
停留**，还原后立刻提交。

**门精化**：实测假阳性（`nt_gateway::turn_handler` → `stream_turn`，装载写在
`stream_turn` 内且跑轮在其后，运行期语义正确）。判据从「上游有装载」改为
「**跑轮前是否装载过**」（上行 **或** 下行路径）。精化后变异 G 仍见红 ⇒ 未被削弱成空门。

**建议 2 裁决：接线，不是删除。** 依据是**规格**而非我的判断 ——
`PLUGIN-ECOSYSTEM-BLUEPRINT` P3 明文要求 `nt_mcp_bridge` 装载 `mcp.json` 并注册
⇒ 此前零调用是**违反规格**。已接进 7 个 CLI 入口 + `dialog.rs`。启动**刻意不做
`tools/list` 握手**（每 server 要 spawn）⇒ 工具可用、入参契约暂缺且**如实报**
`no_input_schema`；实测 `configured_absent` 缺口消失、冒烟打出
`mcp servers registered: 1`。

**建议 3（CI）**：三个门接入 `nt-audit.yml`，**先跑 `--selftest` 再跑真实判据**
—— 门自身失效时立刻红，而不是静默报 PASS。


## 4.11 第九轮续作（分诊器 + 首次降基线 + 单一决策面）

| 提交 | 内容 |
|---|---|
| `4ed5494e0` | `rank_unwired_specs.py` 分诊器 + **首次真实降基线 169 → 168** + 文件归属规则 |
| `f9854c8f4` | `readiness()` 单一决策面（库侧） |

**⏳ 未落地（下个窗口接手）**：`bin/neobot.rs` 里调用 `readiness()` 的 6 行
**仍未提交** —— 该文件长期混有他窗未提交 WIP（本轮是 `Budget` 子命令），
等其入库后即可单独提交。该改动已编译通过且冒烟实证（见下）。

**分诊器 `rank_unwired_specs.py`**：169 条按「消费方是否已存在」分档
A=struct 在类型位置被外部引用（87）｜B=无外部引用但有 CLI 表面（81）｜C=纯内部（1）。
⚠️ 工具自身修正：初版把「同名 struct 的**定义**数」当引用数 ⇒ 恒 0、A 档永空
（`Section` 明明出现在 8 个文件却判 0）⇒ 改按类型位置出现判定并列出引用文件。

**⚠️ 一条反例（分诊启发式的局限）**：第二条候选 `FileChange::content_omitted`
判为 A 档，但实查发现值虽复制进 `ChangeView`，**CLI 里根本没有轨迹渲染器**
⇒ 没有便宜读点。⇒ **「struct 被引用」≠「存在读点」**，A 档仍须逐条核实。

**一个实测陷阱（已写进门文件头）**：接线时在注释里写了字面
`nt-unwired-spec`，门随即报「新增 1 处」—— **门判对了，是注释写法错了**
（门按字面 token 计数，散文里提到它会被算成新欠债）。

**首次降基线**：`Conversation::muted`（已持久化+已载入、零读点）接线到
`neobot convo list` 打 `[静音]`；⛔ 刻意**不改行为**（静音会话不跑轮属产品决策）。
基线 169 → **168**。

**单一决策面 `readiness()`**：解决实测不一致 —— `AssemblyAudit` **只在 `cmd_run`
打印**，其余入口看不到能力/MCP 缺口。冒烟实证 `routine sweep` / `-p` 现在会打出
待处理项；并**当场抓到顺序 bug**（初版插在 `init_mcp_bridge` 之前 ⇒ 每次启动假报
「MCP 未注册」）。

**变异纪律的一处自纠**：第一次变异只看了 `RC=101`，复查才发现那可能只是编译不过
⇒ 重新做了一遍并确认是**测试失败**而非编译失败。⇒ 「RC 非 0」不等于「门红了」。


## 4.12 第十轮续作（readiness 分级 + NEOBOT_STRICT 启动闸门）

提交：`92247fe87`（库侧分级 + dialog 接线）；⏳ `bin/neobot.rs` 的 8 行待落地。

**动机**：第九轮把四路缺口汇成 `readiness()`，但它**只影响输出**、不影响行为 ⇒
「有 teeth」这一步没走完。

**⭐ 设计陷阱（实证）**：若 strict 对**所有**行动项生效，一条契约缺口就能拦住
启动 ⇒ **门恒红、零信号**，等于没有门。⇒ 分两级：
`Blocking`（规格违约 / 状态读不出来：MCP 未注册、mcp.json 读不了）可拦停；
`Advisory`（契约缺口条数、零调用能力数）**永不拦**。

**闸门语义**：`NEOBOT_STRICT=1` + 存在 `Blocking` ⇒ 退出码 **2**（与普通错误 1
区分）。⛔ **默认不拦** —— 保持仓内「缺口打日志继续，不杀 run」的错误隔离律；
strict 是显式升级。沿用既有 `NEOBOT_*` env 约定，⛔ 不加 CLI 全局 flag
（7 个入口各自解析参数，且跨 crate 的 `dialog.rs` 用不上）。

`strict_enabled` / `blocking_summary` 放 **lib** ⇒ `dialog.rs` 走同一判据；
库只判定取证，`exit`/返回 Err 由各入口决定（库不调 `process::exit`）。

**冒烟实证**：默认 → 0；strict + 仅 Advisory → 0；strict + Blocking（mcp.json
读不了）→ **2**。

**一处自踩的坑（我自己一度误判）**：strict 块初版写在
`match load_config() { Ok(cfg) => … }` 之后，而 `cfg` 是 **match 臂内**绑定，
已出作用域；又因 `cfg` 恰是内建宏名，编译错报成
`expected value, found macro cfg` ⇒ 我一度以为是他窗 WIP 阻塞并去轮询等待。
**教训**：报错文本指向「宏/语法」而非「作用域」时，先怀疑作用域与命名遮蔽。


## 4.13 第十一轮续作（分档器修正 + 第二批降基线 168 → 166）

**分档器两处自我修正**（都是「自研判据首版不得采信」的实例）：

1. **同名类型没被检出** ⇒ `defs_of` 用 `STRUCT_RE.finditer(整文件文本)`，而正则的
   `^` **没带 `re.MULTILINE`** ⇒ **一条都匹配不到** ⇒ `same_name` 恒 1、
   `A?` 档**恒空**。（per-line 的 `.match(line)` 路径不受影响，故分档主体当时是对的，
   但同名歧义完全没被发现。）信号来自「A? 返回 0」这个不合理结果。
2. **总数口径漏档** ⇒ `counts` 只遍历 `"ABC"`，`A?` 项被分档却未计入 ⇒ 总数
   168 显示成 141。

**⭐ 新增 `A?` 档（本轮最有价值的发现）**：同名类型多定义时，「struct 在别处被
引用」**不能证明消费方就是这个类型**。实测样本：`ProviderCapabilities` 有两个同名
定义 —— 未接线的在 `nt_core_llm`（其 `capabilities()` **恒返回 `default()`**），
活的是 `nt_io_provider::catalog` 那个（被 gateway `execution.rs` 以
`CatalogCapabilities` 消费，字段更全）。修正后 **A 档从 86 降到 59**，27 条此前
被同名类型污染。

**第二批降基线（168 → 166）**：`nt_core_llm::ProviderCapabilities::{text, vision}`
撤销「未接线」标注，改为**重复债**说明 —— 本类型整体待退役。⛔ **不是**给这两个字段
接线：接了等于引入第二个**恒假**的 capability 来源（`capabilities()` 恒 default）。

**⏳ 已落地**：`bin/neobot.rs` 的 `readiness()` + `enforce_readiness()` 8 行此前
因他窗 `Budget` WIP 长期无法单独提交，已随其提交 `2660941df` 一并入库
（`--only` 取工作树 ⇒ 谁先提交谁带走；代码在 HEAD、内容正确、833 测试通过）。

**被跳过的候选及理由（留证，避免下个窗口重踩）**：
- `Section::{is_executable,is_writable,is_readable}`（3 条）：所属
  `BinaryAnalyzer` **生产零调用方**（只有 `pub use`）⇒ 要接字段得先接整个分析器。
- `FileChange::content_omitted`：值虽复制进 `ChangeView`，但 **CLI 里没有轨迹
  渲染器** ⇒ 无便宜读点。
- `BackgroundConfig`（6 条）：在他窗正在改的 `nt_mind_background_loop` 区域内
  ⇒ 主动避让，不并行改同域文件。


## 4.14 第十二轮（CI 双向验证 + MCP 真相显形 + 陈旧标注审计）

**① CI STRICT 闸门（双向验证）**：只跑「空目录不拦」等于没证明 —— 恒不拦与恒拦
同样是坏门。故加**两条**：① 空 data_dir ⇒ 退出 0（不误拦）；② 构造 Blocking 级
（`mcp.json` 读不了）⇒ 退出 2（会拦）。变异 J（把该 Blocking 降级为 Advisory）
⇒ 实得 0 ≠ 2 ⇒ **CI 该检查确实会红**。

**② 建议 3 的前提被调查推翻（重要）**：原建议「MCP 懒加载 schema」建立在错误前提上：
- MCP 是**按 server** 注册（`mcp__<server>`，一 server 一 manifest），而 server 有多个
  tool、**各有各的 schema** ⇒ 「填一个 schema」本身就错；
- 更根本：`invoke` 走**裸 spawn**（`Command::new`），**不说 JSON-RPC** ⇒ MCP 工具
  **根本无法调用**。`McpStdioSession::call_tool` 存在但未接线，且 **async** vs
  `invoke` 的 **sync** ⇒ 需要 async 桥，属**功能项目**。
⇒ 处置：不假装可用。`readiness()` 增一条 **Advisory**「MCP 已注册 N 个 server，但
逐工具调用未接线」，冒烟实证已打出。

**③ 陈旧标注审计（新工具能力 `--stale`）**：标注是**手工**维护的，接线做完若没人回来
撤，数字就**虚高**。实测样本 `AnomalyConfig::min_samples`：标「零读点」，而
`nt_detection.rs:129/152` 生产代码正在读 ⇒ **已撤标**，基线 166 → **165**。

候选清单工具本身也踩了三处（均已修）：
- 只报 **basename** ⇒ 同名文件无法定位（候选清单不可复核）；
- 未排除**字段初始化**（`field: value,` 是**写**不是读）⇒ 假阳性
  （`PerConfig::min_score_to_converge` 唯一「读点」其实是 `min_score_to_converge: 0.7,`）；
- 抽样实测**精度约 1/2** ⇒ ⛔ **禁止批量撤标**，只能逐条人工复核。


## 4.15 第十三轮（批次接线**未能执行** —— 三个候选全部经查不可接）

**结论先行**：本轮按分档建议接线，**一个批次都没做成**。三个候选逐个读现场后
全部被否 —— 这不是白费，它证明**分档器能收窄搜索范围，但不能替代「读实现」**。

| 候选 | 表面 | 实查 | 否决理由 |
|---|---|---|---|
| `AdaptiveRagConfig`(4) | A 档，归因确凿 | struct 上方**已有逐条裁定** | 真实检索用 **RRF + 标题加权**；强行接线会**替换现役 RRF** ⇒ 回归检索质量；`fuse_weights` 声明 4 通道而实现只有 3 个 ranklist；另有**同名异型** `hybrid_search` 用加权求和 ⇒ 照它接线会**改错函数**；正解需 owner 决策，前人**明确拒绝擅自实施** |
| `DreamConfig`(3) | A 档，归因确凿 | 实现里**根本没有读点** | 没有回放步骤、没有循环计数器、没有预测步长 ⇒ B 类「功能没做」，接线 = 先做功能 |
| `Section`(3) | A 档 | `BinaryAnalyzer` **生产零调用方** | 要接字段得先接整个分析器 |
| `FileChange::content_omitted` | A 档 | `ChangeView` **无 CLI 渲染器** | 值虽复制进 view，无人渲染 |

**门改进（已提交 `4bf0abc78`）**：新增 **?.1「裁定待定」档** —— struct 前置 doc 含
「为什么不能直接接线 / 需 owner 决策 / 不擅自实施 / 见本 struct 裁定」时，其字段
从任何可接线档移出并单列 ⚠️。A 档 39 → **34**。
⇒ 这道信号是**为我自己加的**：我差点去改一处前人已明确拒绝的代码。

**旁证（重复债模式再现）**：`UnifiedModelEntry::requires_api_key`（model_pool.rs）
看着未接线，但生产读点在 `selection.rs:280` 读的是**另一个类型**
`FreeModelEntry`（free_catalog.rs）的同名字段 ⇒ 与 `ProviderCapabilities` 同型。

**工具使用事故（我自己）**：多次使用 `rg -rn`，其中 `-r` 被解析为**替换**参数，
把匹配文本全替换成 `n` ⇒ 若干次输出被污染却未察觉。正确写法 `rg -n`。


## 4.16 第十四轮（34 条裁定：能证的证了，证不了的**明确说证不了**）

**已用证据定案（5 条）**：

| 条目 | 裁定 | 证据 |
|---|---|---|
| `AdaptiveRagConfig`×4 | **已裁定：不得擅自接线** | struct 上方逐条裁定：接线会替换现役 RRF ⇒ 回归检索质量；4 通道 vs 3 ranklist；同名异型 `hybrid_search` 会改错函数 |
| `DreamConfig`×3 | **B 类：功能没做** | 实现里无回放步骤/循环计数器/预测步长 |
| `Section`×3 | **B 类：分析器未接** | `BinaryAnalyzer` 生产零调用方 |
| `UnifiedModelEntry::requires_api_key` | **疑似重复债** | 生产读点在 `selection.rs:280`，读的是**另一个类型** `FreeModelEntry` 的同名字段 |
| `FileChange::content_omitted` | **B 类：无渲染器** | 值复制进 `ChangeView`，CLI 无轨迹渲染器 |

**两次「自动化分类」尝试都失败，如实记录**：
1. 「struct 是否只用 `::default()` 构造」—— 太粗，`MappingEntry` 20 次字面量
   构造可能同在一处，判不出配置是否真可达。
2. 「struct 在生产是否可达」—— 更粗：类型可达 ≠ 字段已接线（配置字段的**常态**
   就是类型可达而字段未读）。
⇒ **自动化无法替代逐条读实现**，这是本轮的结论，不是托词。

**⛔ 我自己第二次因 `head -N` 下错结论**：断言 `SelfReviewGate` 「只在测试里」
时只看了 `rg … | head -3` 的前 3 行 ⇒ 实际**生产可达 9 个文件** ⇒ 该判定作废。
（第一次是频道路径那次。**截断的 grep 只能支持「存在」，不能支持「不存在」**。）

**下一步只能是**：每轮读 4~5 条实现、每条给证据，34 条约需 7~8 轮。⛔ 不接受
「按分档批量接线」—— 连续 4 次候选被现场否决已经证明其产出率为零。


## 4.17 第十五轮（批次 2：报告/状态类结构体）

| 条目 | 裁定 | 证据 |
|---|---|---|
| `HealthTrend::compilation_stable` | **派生副本** | `monitor.rs:157` 的真实逻辑用 `last.compilation_ok`；本字段只是 :146 的拷贝，写入后无人读 |
| `FileInfo::{has_unsafe, has_todos}` | **B 类：写入已实现、读取未实现** | 生产写入 `scanner.rs:260/261`（`has_todos: content.contains("TODO")…`）；`weakness.rs:374/375` 在 `mod tests`(337) 内不算。全仓无读取 |
| `NetworkDiagnosticReport::has_issue` | **同上** | 生产写入 `monitor.rs:226`（字段简写，值取自局部变量 :173/193/198）；无读取 |
| `MappingEntry::bidirectional` | **未实现** | grep 命中全是**同名噪音**（字符串字面量 `"bidirectional"`、文档里的「bidirectional dependencies」）|
| `RemediationAction::reversible` | **未实现** | 命中是**另一个类型**的构造器 `ToolSpec::reversible(..)`（且在 tests 里）|

### ⭐ 本批最重要的发现：字段名 grep 的噪音底噪很高

`bidirectional` / `reversible` / `has_issue` 三个字段的 grep 命中**全部**是噪音：
字符串字面量、别的类型的构造器、文档注释、甚至**同名局部变量**。
⇒ **「这个字段有没有读点」不能靠 grep 回答**，必须看结构体字面量上下文。
⇒ 我的分档器（按字段名 + 类型位置匹配）继承了这个底噪 ⇒ 分档只用于**收窄搜索**，
最终判定必须读实现。

### 分类学更新（4 类 → 6 类）

1. 已裁定不得动（4 条：`AdaptiveRagConfig` 等）
2. B 类·功能没做（实现里根本没有对应逻辑）
3. B 类·**写入已实现、读取未实现**（新，`FileInfo` / `NetworkDiagnosticReport`）
4. **派生副本**（新，活旋钮在另一字段/另一类型：`compilation_stable` ← `compilation_ok`、
   `StreamingPipelineConfig.chunk_size` ← `DownloadConfig.max_chunk_bytes`）
5. 重复债（活逻辑在同名异型上：`ProviderCapabilities` / `UnifiedModelEntry` 等）
6. 真正可接线（**目前 0 条**）


## 4.18 第十六轮：结清与清理（本会话收尾）

### ① ratchet 加「已复核非欠债」账（`.neotrix/unwired-spec-nondebt.tsv`）

在此之前，ratchet 的数字混着两类完全不同的东西：真欠债（要接线/要功能）与
**已复核过的非欠债**（已裁定不得动 / 功能未做 / 派生副本 / 重复债）。
留着它们计入，数字回答不了「还剩多少事要做」。

现输出：**标记总数 157 ｜已复核非欠债 20 ｜真实欠债 137**。
清单里每条都带**裁定类别 + 证据**，不是「我不想做」的登记。

### ② 归因自动化到此为止（结论，非建议）

- `self.<field>` 且所处 `impl` == 定义类型 ⇒ 可自动确证（实测 0 条命中该形态）
- 再往下需解析**局部变量/参数类型**，误判风险陡增

⇒ 实测数据：剩余「有 access 命中」的候选里，同名异型占多数
（`FileEnhanceOutput::success` 命中的是 `impl TerminalObservation` 的 `self.success`；
`LifecycleRule::enabled`、`CleanupConfig::dry_run` 同理）。
⛔ **不再增强字段名匹配** —— 用不可靠判据批量改标注会制造假绿。

### ③ MCP 逐工具接线：结清为「已立项，待排期」

调查结论（不是猜测）：
- MCP 是**按 server** 注册（`mcp__<server>`），而一个 server 有多个 tool、
  **各有各的 schema** ⇒ 「给 manifest 填一个 schema」本身错；
- `nt_plugins::invoke` 走**裸 spawn**，不说 JSON-RPC ⇒ MCP 工具**无法被调用**；
- `McpStdioSession::call_tool` 存在但未接线，且 **async** vs `invoke` 的 **sync**
  ⇒ 需要 async 桥（候选：阻塞运行时 / 独立线程+channel / 把 invoke 改 async 逐层改）。

⇒ 这违反蓝图 P3「MCP 走与 P2 同一条 registry 和 invoke path」，
属**独立功能项目**，不是接线。当前做法：`readiness()` 有一条 **Advisory**
如实显示「MCP 已注册 N 个 server，但逐工具调用未接线」⇒ 不假装可用，也不谎报。

### ④ 剩余 45 条候选：结清为「接线时顺手复核」

不逐条做（自动化已到边界，人工逐条约 10 轮，产出主要是「标错了」）。
改为：**接线任一批次时顺手跑 `--audit`**，若相关字段已被接入则当场撤标。


### ⚠️ 非欠债清单需要定期复核（2026-10-12 观察）

收尾时观察到：他窗正在 `nt_shield/binary_analyzer.rs` 实现**真实 ELF 解析**
（+308 行，把 5 个桩函数改成真读字节）。而本会话把 `Section::{is_executable,
is_writable, is_readable}` 登记为「B类·上游未接」，依据正是「`BinaryAnalyzer`
生产零调用方」⇒ **一旦他把分析器接进生产，这三条登记就会过期**。

⇒ `.neotrix/unwired-spec-nondebt.tsv` 需要**定期复核**，不是一次性产物。
复核判据：该条的裁定前提是否仍成立（如「上游未接」是否仍成立）。
建议触发点：他窗提交涉及对应模块后，或每季度一次。


## 5. 下一步

1. ~~提交本会话文件~~ —— 已完成（`17ae85815`）。
2. 可选后续（**本会话有意未做**，理由见笔记 §6.5）：DSH 四层目录 / `defineService`
   动词白名单 / genapi / RESTful 路由 —— 均因 neobot 约束不同而**判为不适用**，
   非遗漏。`input_schema` 执行层已于第三/四轮完成，笔记 §6.5 那句「当前 schema
   只审计不执行」**已过时**，接手时以本文 §4.6/§4.7 为准。
3. 插件装载现已覆盖**全部 6 个可达入口**（run / -p / routine sweep / routine fire /
   channel once+serve / dialog），并由 `scripts/ops/check_tool_entrypoints.py` 把关：
   新增 `run_local_turn*` 调用方而漏装载 ⇒ **门直接红**，不再靠人记（§4.8）。
4. 门的三条已知边界（如实声明，接手时别当全覆盖）：只看本仓源码、静态按名匹配；
   仓外消费者与经函数指针/trait 的间接调用**不可见** ⇒ 对外契约目前只靠
   `run_local_turn_cancellable` 的 API 文档承载。


## 6. 阻塞点与事故记录

- 无阻塞。
- ⚠️ **并发覆盖事故**（已收口）：本会话对 `bin/neobot.rs` 的未提交编辑被他窗
  `300207d1c`/`5309f0d56`/`1c71ec209`（N6.1 quota 系列，含改同一文件）覆盖，
  冒烟静默跑旧二进制 ⇒ 一次「看着绿实则没跑」。教训：**共享工作树里改 bin 后
  立即编译+冒烟+提交**；`strings target/debug/<bin> | rg <新字符串>` 是验证
  「二进制真含新代码」的廉价判据。
- ℹ️ 他窗 `nt_quota_probe` 并行下端口争用曾致本会话全量跑出 1 红（非本会话引入，
  隔离复跑 7/7 绿）；他已在 `1c71ec209` 修掉根因。

## 7. 给接手会话的话

- 恢复命令：读本文件 → `git status --short` → 读笔记 §6.4 验证表。
- ⛔ 不要把 `is_complete()` 改成恒真（fail-closed 契约门）；变异测试已钉住。
- ⛔ 不要把 MCP server 的 `input_schema` 填成 `{}`「消掉缺口」—— 那是**诚实的
  unknown**（真实入参要等 MCP 握手 `tools/list`），填了就是撒谎。
- 风险提示：与 `morluto/rea` 吸收会话改的文件不同（那批在 `neotrix-core`，
  本批在 `crates/neotrix-neobot`），无同文件冲突。他窗曾在根目录 git clone（非我产物）。

## 8. 收工自查

### 8.1 worktree 去向

本会话**未新建任何 worktree**（全程主工作区）⇒ 无 prune 事项。

### 8.2 未提交改动去向

见 §4 表；`8caf98b74` 已提交并自查，本轮续作随下一提交落账。

### 8.3 门状态

（核实时间：2026-10-12，第七轮收尾时重跑，非沿用旧值）

- `cargo test -p neotrix-neobot --lib`：☑ **是**，**833 passed / 0 failed / 1 ignored**
- `cargo build -p neotrix-neobot --bin neobot`：☑ **是**，RC=0（改 bin 后必编译，勿冒烟旧二进制）
- `cargo check -p neotrix`：☑ **是**，RC=0（`dialog.rs` 属主 crate）
- `nt_lock_audit.py`（改 `.rs` 后重跑）：☑ **是**，可疑 0 处
- `check_capability_liveness.py`（新门，第七轮）：☑ **是**，PASS 0 new；`--selftest` PASS
- `check_unwired_spec_ratchet.py`（第七轮）：☑ **是**，**PASS 165/165**（第十二轮收紧）；注入 1 处 ⇒ RC=1
- 三门已接进 `.github/workflows/nt-audit.yml`（先 selftest 后判据）
- `check_tool_entrypoints.py`（新门，2026-10-12）：☑ **是**，PASS 12 个跑轮点；
  `--selftest` PASS（门可失败）；两处装载变异均 RC=1 见红
- 变异测试（门先证明能红）：☑ **是**，A/B/C/D 四轮均见红后还原；第五轮新增
  「拆接线」变异（`load_plugins_reporting_gaps` 两处下线 ⇒ 缺口行 1→0，含 `run` 对照）
- 门红归属：**无本会话引入的门红**。
