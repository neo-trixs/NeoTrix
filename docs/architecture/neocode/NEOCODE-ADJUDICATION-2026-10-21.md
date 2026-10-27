# NEOCODE-ADJUDICATION-2026-10-21 —— neocode 域技术裁决（架构未决项 ＋ 接线项 ＋ 门体系 ＋ 长期路线）

> **授权**：2026-10-21 用户指令「裁决按照标准最优解长期进化路线实际代码来给出核心建议，技术方面你最擅长，我只提供大方向决策」
> ⇒ 本篇对 **neocode 域的技术未决项**自行裁决；**方向类/产品类**（要不要做、做多大、优先级排序）仍由用户定。
> **效力**：①本篇即裁决（后续窗口按此执行，不必再问）②每条附**复审触发器**（触发即重开，不静默沿用）
> ③**不删原判**（原文档的「未做/open」行保留，只在其旁标注「已裁决 → 指向本篇 §x」）
> ④**裁决依据必须是代码面实测**（file:line / 命令 + 命中数），不是偏好。
> **范围**：`NEOCODE-MATURITY-REFRESH-2026-10-20.md` §3.1 的 A/C/E/F 组 ＋ 本轮（08:2x–09:2x）实测新增的 4 项发现
> ＋ `NEOCODE-PERMISSION-COVERAGE-2026-10-21.md` 收敛出的 1 个真实缺口。

---

## §0 裁决原则（先立判据，再逐条裁）

沿用仓级裁决书（`ADJUDICATION-2026-10-20.md` §0）6 条，另加 neocode 域 2 条：

7. **层方向是硬约束**：`crates/nt-neocode-rules`（低层）**不得**引用 `neotrix-core`（高层）的类型
   ⇒ 跨层需要的枚举只能用**字符串键**（如 `"Coder"`）在高层转译 ⇒ 裁决里凡涉及跨层新 API，签名必须满足这条。
8. **不假接（与「不造第二套 SSOT」配套）**：**零生产调用方**的接线面不许单独加功能
   ⇒ 要么与「接上真实消费者」同批做，要么在能力面读数里**降级**（不许留着像能用）。

---

## §1 架构与形态裁决（5 条）

| # | 决策点 | 选项 | **裁决** | 依据 | 复审触发器 |
|---|---|---|---|---|---|
| **F1** | neocode 要不要**常驻 daemon / 服务形态** | ①常驻 daemon ②loopback 随用随起 ③不做形态决策，只补消费者 | **②③：先做「loopback ＋ 真实消费者」，不做常驻 daemon** | 仓内已有 loopback HTTP 通道（`nt_io_web::server::start_server_with`）与 ACP 通道；但 ACP 面是 **F9 零消费**（`acp.rs:27`/`:128` 标「零读点」）⇒ **在零消费面上再加一层 daemon＝把「像能用」的面叠成两层** ⇒ 顺序必须是「**先让一个面有真实消费者，再谈形态**」 | 出现第二个**独立于 CLI/TUI** 的消费者（编辑器插件 / 外部编排器），且它需要**跨进程常驻** ⇒ 重开 F1 |
| **F2** | 要不要**消息分支 fork** | ①建 ②不建 | **②不建** | 计划已判「drive 重放/fork **不建**」；现有 `nt_neocode_trajectory.rs` 只把 fork 点当**宿主事实**建模 ⇒ 建它等于新增一套「历史分叉语义」却无消费者 | 出现「同一会话需并行探索两分支且结果要各自保留」的真实用例，且 `trajectory` 的 fork 点语义能承载 |
| **F3** | 要不要**子会话权限域隔离**（每子会话独立域） | ①建独立域 ②继承父上限 ＋ 派发时过门 | **②** | 已有「继承父上限」：`Preset::narrowed_to`（`nt_neocode_permission.rs:59`）＋ 唯一生产调用点 `nt_tui_app.rs:337`（`NtAgentGate::profile()` 收窄）＋ 越界 fail-closed 取 `Plan`（`:414-416`）⇒ 继承链**已闭**；「独立域」的成本（域状态、跨域回收、审计）当前无收益对应 | 出现「子会话需要与父**不同**的权限集」的真实需求（父只读、子要写） |
| **F4** | **审批 parity ②–⑥**（⑤待拍板）怎么算「parity」 | ①按上游功能清单逐项对 ②按「预设 × 动作面」矩阵对 | **②矩阵对** | 仓内已有两侧清单：`nt_permission_profiles.rs:546 list_profiles()`（预设面）＋ `Risk{Read,Write,Execute}`（`nt_neocode_permission.rs:134-143`）× `Preset{Plan,Standard,FullAccess}`（`:35-42`）⇒ 9 格矩阵可枚举 ⇒ parity 的判据应是「**每格都有判定且有测试**」，不是「功能名对得上」 | 上游新增动作面（超出 Read/Write/Execute 三类）⇒ 矩阵维度要扩 |
| **F5** | **ACP 面**（`tools/list` 等）在能力面里怎么记 | ①留着当「已实现」②接生产消费者 ③降级为「未挂载」 | **②优先；若两周内无消费者则转 ③** | ACP **全仓零消费**（F9 登记）⇒ 且它的工具清单与生产**不一致**：ACP 静态 6 项含 `plan`（**生产 `execute_tool` 无 plan 臂**，`rg -n '"plan"' nt_agent_exec.rs` ⇒ 0 命中），生产有的 `mcp_call`/`mcp_list`（**是 stub**，`nt_agent_exec.rs:1192-1197`）不在表内 ⇒ 留着会让「能力面读数」虚高 | ACP 接入真实编辑器/编排器 ⇒ 转 ② |

---

## §2 接线与一致性裁决（8 条）

| # | 决策点 | **裁决** | 依据 | 复审触发器 |
|---|---|---|---|---|
| **B1** | **D7 描述过滤** | **已闭**（`b7445673e`）：deny 的工具**连描述**一起移出请求；`Ask` 仍暴露 | `visible_tool_schemas`（`nt_neocode_agent.rs:227`）＋ `visible_request_tools()`；判据复用执行期同一个 `check` ⇒ 暴露面与放行面恒一致 | — |
| **B2** | **子会话 spawn 权限门**（E5b 唯一真实缺口） | **不单独落门；与「接生产消费者」同批做**（门形状已定，见下） | ⓘ 派发链 **0 次**权限 consult（`nt_agent_subagents.rs:11-18`）⇒ 是真缺口；但 ⓘ **`dispatch_subagents` 本身 0 生产调用方**（`rg -n 'dispatch_subagents' --type rust` ⇒ 1 命中＝只有定义）⇒ 单独给零消费面加门＝**假接线** ⇒ 按原则 8：门随接线同批 | `dispatch_subagents` 有了真实调用方 ⇒ 立即按下列规格落门 |
| | ↳ **门规格（B2-1）** | 规则 crate 新增 `gate_subagent(cfg, preset, kind_name: &str) -> Result<(), ExecRefusal>`：**先地基 `can_act(risk, preset)` 后规则 `evaluate_file`**，与 `gate_exec`/`gate_run` 同形状（`nt_neocode_permission.rs:497-518`/`:553-572`）；规则 tool 名用**字符串键 `"Subagent"`**（按原则 7，不让 rules crate 引用 core 侧 `SubagentKind`） | `ExecRefusal` 三变体够用（`BlockedByPreset`/`DeniedByRule`/`NeedsApproval`，`:482-495`）⇒ **不新增变体**；规则表按 tool 名精确匹配（`rule_matches`，`:305-324`）⇒ 写给 `Exec`/`Run` 的行管不到子会话 ⇒ 需要自己的 tool 名 | 规则表支持**按前缀/通配**匹配 ⇒ 可复用既有 tool 名 |
| | ↳ **映射（B2-2）** | `Coder ⇒ Risk::Write`（prompt 动作＝"Write or modify code"，`subagent.rs:45-48`）· `Explorer ⇒ Risk::Read`（`:49-52`）· `Planner ⇒ Risk::Read`（`:53-56`） | 三个 prompt 全文逐条读过（`:43-58`）⇒ 动作语义唯一依据；`can_act` 9 格矩阵（`:149-161`）⇒ Plan 档拒 Coder、放行 Explorer/Planner | 子会话真拿到 tools（当前 `tools: vec![]`，`:101`）⇒ 映射按真实工具集重评 |
| | ↳ **拒绝原因（B2-3）** | `SubagentResult` 加**结构化** `error: Option<String>`（成功为 `None`）＋ 补一条渲染路径（`UiEvent::Note` 已有样式 `nt_tui_app.rs:418-424`）；⛔ **不再把原因塞 `output`** | `SubagentResult`（`:19-26`）**无 error 字段**；`.output` **零读点**（`rg 'SubagentResult'` 18 命中无一读 `.output`）⇒ 塞进 `output` 等于**没人看得到**；`subagent_results` 只被取长度（`nt_agent_exec.rs:1229`）与健康计数（`evolution.rs:25`） | 渲染路径落地方式变（如走 `wire.record`） |
| **B3** | **两套 deny 源**（运行时 `PermissionSystem` ＋ config `[rules]`）怎么合一 | 规则 crate 持有**单一纯函数**：`merged_level(runtime, cfg, tool, spec) -> Option<Decision>`（**deny 最严胜**）＋ 暴露面专用 `tool_maybe_denied(cfg, tool) -> bool`（⛔ `evaluate_file` 对 `Tool(spec-glob)` 行**不可判定** ⇒ 暴露面必须用保守谓词）⇒ **暴露面 / 执行期 / doctor 报告三处共用** ⇒ 一处判定、三处消费 | 现状：暴露面 `visible_request_tools()`（`nt_agent_exec.rs:858-880`）只读**运行时**表；agent 执行期 `policy_gate`（`:472`/`:669`）也只读运行时表 ⇒ **config 源在 agent 路径零消费者**；CLI 执行期走 config（`nt_neocode.rs:1177/1195/1232`）⇒ **两套源各管一半路径**。⛘ **运行时表在生产里 deny 恒空**（`permissions.set(` 的调用点全在 `#[cfg(test)]`，`:1346`/`:1403`）⇒ **config 才是生产中唯一真能 deny 的源** ⇒ 合并不是形式统一，是**行为修正** | config 侧能列全 rules 且规则表达变强 ⇒ 纯函数签名要带索引 |
| | ↳ **B3-1 枚举归属** | `PermissionLevel` **下沉到 rules crate**（**搬**，⛔ 不复制——仓内已有 4 个 `PermissionLevel`，复制会撞 `ops/nt_topology.py:217 audit_dup_types`）⇒ `neotrix-core` 侧 `pub use` 保路径兼容（依赖方向已通：`neotrix-core/Cargo.toml:123` 依赖 rules，rules 不依赖 core ⇒ 无环） | 同上；dup-types 门。⛘ **勘误（2026-10-21 实测）**：dup-types 判据**不是 CI 门**——`nt_topology.py` 在 `.github/workflows/` 引用数 **0**；`nt_dup_types.py` 只扫 `neotrix-core/src`（:40）⇒ **看不见 `crates/`** ⇒ 「复制会撞门」这句**机制描述不成立**（结论「不复制」仍成立，理由改为：不造第二套 SSOT ＋ 可测重复债：同构组 145→146） | 仓内 `PermissionLevel` 家族收敛到 1 个 |
| | ↳ **B3-2 前置阻塞** | 必须补**工具名映射表**（运行时小写 `read`/`shell`/`mcp_call`… vs 规则侧 `Exec`/`Run`/`Subagent`）⇒ 否则两源**连名字都对不上** ⇒ 合一只是形式 | `nt_agent_exec.rs:797-835` vs `nt_neocode_permission.rs:512`/`:566` | 规则侧支持前缀/通配匹配 ⇒ 映射表可退化 |
| | ↳ **B3-3 序依赖禁忌** | 合序**不得依赖 config 的落盘序**（表内末胜依赖书写序，但 `rules_section` 落盘时会 `deny.sort()` ⇒ 语义已漂移）⇒ 合一函数须按**语义**合（deny 最严胜），并把「落盘排序 vs 末胜」的漂移单独立项。⛘ **勘误（2026-10-21 实测）**：`evaluate_slices` 只用 `last_hit(...).is_some()`（`nt_neocode_permission.rs:339-355`）⇒ **表内顺序当前不影响裁决**（`last_hit` 虽返回命中位置，但裁决只问「有没有命中」）⇒ 「末胜」目前**只存在于文档承诺**（函数注释写 L2 表内末胜，代码未落该语义）⇒ 原句「语义已漂移」**当前不成立**；本条**结论不变**（不得依赖落盘序），理由改为**前瞻性约束**（若将来真按「末胜」实现，`rules_section` 的 `deny.sort()` 即改语义） | `nt_neocode_config.rs:578-589` ＋ `evaluate_slices`（`nt_neocode_permission.rs:339-355`，L1 跨表 deny>ask>allow、L2 表内末胜） | 规则表改用「显式优先级字段」⇒ 末胜不再依赖书写序 |
| **B4** | **bundled `/doctor` 四区** | **CC-H7 已闭**（四区**早就落纸在代码里**，不是缺规格）⇒ 剩三件**加固**：①**工具清单单一事实源**（ACP 静态 6 项 vs 生产 7 臂且互不一致 ⇒ 以 `execute_tool` 的臂表为真源，ACP 改为派生）②**命名撞车裁决**（仓内另有 `entry/nt_doctor.rs`、`bin/nt_re_doctor.rs`、`l2_perception/nt_world/social_access/doctor.rs` ⇒ bundled 命令的展示名要唯一）③**9 项有副作用探针显式排除**（`interactive_check` 读 stdin、`run_pre` 问人、`run_post` 跑外部进程、`save_persisted` 写文件、`probe_term_caps` 写 /dev/tty、`try_osc11_query` 写 stdout+起线程、`should_allow` 改熔断状态、`sync_from_real` 清内存、工具执行臂） | `nt_neocode.rs:2338` 明写「N3：Claude Code /doctor 四维（安装健康／技能成本／配置审计／权限预批）」，四个 `doctor_*` 已落（`doctor_backends` :2858 / `doctor_skills` :2873 / `doctor_config` :2883 / `doctor_profiles` :2890）⇒ **文档的「随 N3 落码」已兑现** ⇒ ⛔ 不得自造四区 | 上游 /doctor 维度变更 ⇒ 重新对标 |
| **B5** | **OC-7 主会话 steps 上限** | **保持降级记账**，但把语义定死：`AgentProfile.steps` = **兜底默认**；主会话上限 = `min(profile.steps, L5 动态 cap)`；⛔ **不在主会话接静态字段** | 8 个内置画像的 `steps` **全为 `None`**（`nt_neocode_agent.rs:65-100`）⇒ 单独接线**不产生任何可观察行为**＝假承诺；成本控制需要 L5 动态 cap | L5 侧给出动态 cap 的接口 ⇒ 按 B5 语义接 |
| **B6** | **`effort` 草稿**（E10） | **不接**；复审触发条件写死：**出现一个真的消费 `effort` 的执行面**（如 provider 采样参数）⇒ 才接 | 无执行面 ⇒ 接了就是「声明了但没人用」（原则 1） | provider 侧出现 `effort` 参数 |
| **B7** | **hooks 27/33 事件留表** | **保持留表**；「留表数不得增长」**已由现门覆盖** ⇒ ⛔ **不新造同型门**（两实现必然漂移）：`check-hooks-consistency.py` 的 **C1（`E==W+L`）＋ C6（白名单新增 ⇒ 红）** 结构上等价于该棘轮 ⇒ 裁决**引用现门**即可；可选加一条 **C7：`len(LEAVE_TABLE) <= 27`**（数据源现成）⇒ 接线判据：每族事件须有**真实触发源**（不得为凑数造触发点） | 事件表 33 变体（`nt_neocode_rules/src/nt_neocode_hooks.rs:45-79`）；已接线 6（`nt_neocode_hook_run.rs:130 wired_events()`）；「其余 27 只留表」原文在 `nt_neocode_hook_run.rs:124-125`，落地是 `nt_neocode_config.rs:289-295 hook_config_notes()`（未接线事件 ⇒ 打注记，不静默）；现门实测 `python3 plugins/scripts/ops/check-hooks-consistency.py --strict` ⇒ `rc=0 E=33 W=6 T=6 L=27` **PASS**；已在 CI（`ci.yml:335` selftest ＋ `:337` strict） | 上游引入新的事件族 |
| **B8** | **keymap 改键接线余项** | 逐项落码，**先按用户可见影响排序**（改键后用户立刻用得到的优先） | 改键接线主体已落（`99002af67`）⇒ 余项是清单级事项 | 余项清单变化 |

---

## §3 门与质量体系裁决（4 条）

| # | 决策点 | **裁决** | 依据 | 复审触发器 |
|---|---|---|---|---|
| **A1** | clippy 治理的**标准形态** | **①统一两条腿口径**（现不一致：`lint.yml:11` 有 workflow 级 `RUSTFLAGS: -D warnings` ⇒ **那条腿判红**；`ci.yml:859` 的全局 env **没有** ⇒ **那条腿不判红**）②逐 crate **清单式**棘轮基线（只拦新增）③存量清零后切硬门 ④**新 crate 从第一天起就要进腿** | ⛘ CI 现状：`lint.yml:40-41` 跑 `-p neotrix --lib` ＋ `-p neotrix-neobot --lib`（**有** `-D warnings`，`:11`）⇒ **判红**；`ci.yml:859` 同命令但**该 workflow 的 env 无 `-D warnings`** ⇒ **不判红** ⇒ **两条腿口径不一致**；⛘ `--no-deps` ⇒ 依赖 crate 不被 lint ⇒ **`nt-neocode-rules` 及其余 15 个 workspace crate 从未被 clippy 扫过** ⇒ 20 条欠账的根因在此；⛘ **同型先例**：rustfmt 已被棘轮化（`ci.yml:873-883` 明写「全量 fmt 恒红 2098 文件 ⇒ 存量入基线、只拦新增，CI 跑 `check-fmt-baseline.sh --strict`」）⇒ clippy 是**同型问题**，照抄该形态 | CI 两条腿统一为 `-D warnings` 全量 ⇒ 不再需要棘轮 |
| | ↳ **落地形态** | 照抄仓内 **rustfmt 已有形态**（`ci.yml:873-883` 的决策 ＋ `check-fmt-baseline.sh` 骨架）：`plugins/scripts/check-clippy-baseline.sh`（薄壳，供元门发现口径 `check-*.sh` ＋ 字面 `--strict`）＋ `plugins/scripts/ops/nt_clippy_baseline.py`（判据体）；基线**逐 crate 一份**、键 = `<crate>\t<file>:<line>\t<lint名>`（比 unwrap 更细，防「删一条换一条」）；⛔ **不用计数**（依据 `unwrap-baseline.txt:5`「A count would let 'delete one, add one' hide」）；target 从 `--lib` 扩到 `--all-targets`（`bin/nt_neocode.rs` 4000+ 行现在没人看）；**净身再入基线** ⇒ 先把 `nt-neocode-rules` 的 20 条清零 ⇒ 再纳入 CI 腿（不要先登记 20 条再慢慢还债） | 同上 | — |
| **A2** | neocode **成熟度读数**（文件数/行数/测试数） | **读数不得手工维护**：新增 `nt-neocode-readout.py` 门，重算并与基线比对（今日实测**已漂移**：规则 crate 489→**494**、neocodex 69→**73**、总行数 33,150→**33,554**）⇒ 门判「读数与代码一致」 | 本窗实测（`rg --files` ＋ 逐文件计数）⇒ 文档读数在 09:0x 已与代码不符 ⇒ 手工维护的读数**必然漂移** ⇒ 能力面读数是决策依据，不能是散文 | 读数纳入其它门 |
| **A3** | 「不假接」如何在**能力面**体现 | 零消费面（ACP 等）在成熟度读数里**必须标「未挂载」**；有真实消费者的面才计能力分 | 原则 8；本轮实测 ACP 全仓零消费（F9）⇒ 而成熟度读数未反映 ⇒ 读数会**虚高** | 出现第二个零消费面 |
| **A4** | 「死用例 / 假绿」怎么防 | ①新增测试必须用 `cargo test --lib -- --list` **证明被注册**（进收工清单）②静态门 `nt_test_registration_check.py`（近似检出「`#[test] fn` 落在函数体内」）③端到端判据**必须走生产接线点**（本轮 `apply_auth_layer` 的教训） | 本轮两起实证：N3 回归钉曾**嵌在别的 fn 内**（编译过但从不注册 ⇒ 恒绿）；判据用 `build_router` 而生产在 `start_server_with` 套鉴权层 ⇒ 拿到 200（假绿） | 静态近似的假阴性率过高 ⇒ 降级为 advisory。**2026-10-27 改判**：真实现 `nt_test_registration_check.py` 用「花括号配平 + 作用域栈」而非缩进近似，覆盖 R1/R2/R3 三条判据，已进 CI `--strict`；初版连字符文件因**无配平**把 `mod tests` 里每条 `#[test]` 都误判成嵌套（全仓 2057 条假红）⇒ 已删除。残留边界仅「文件级未声明」，由 `check-truth-surface.sh` 负责 |

---

## §4 长期进化路线（四支柱 · 技术核心建议）

> 目标：**能力面收敛 ＋ 判定唯一化 ＋ 门体系覆盖 ＋ 吸收节流**。每支柱给**可执行的下一步**与**判据**。

### 支柱 1：能力面收敛 ——「一主两辅，每个面有真实消费者」

| 动作 | 落点 | 判据 |
|---|---|---|
| 主面＝交互式 TUI/CLI（已是全仓最强）⇒ **不再加新特性，先补消费链** | `nt_neocode.rs` ＋ `nt_tui_app.rs` | 每个子命令/斜杠命令都有**真实入口**（`rg` 命中 ≥1 生产调用） |
| 辅面 1＝loopback HTTP（已存在）⇒ 补**生产消费者** | `nt_io_web::server` | 有 ≥1 非测试调用方 |
| 辅面 2＝ACP ⇒ **要么接消费者，要么在读数里降级**（F5） | `acp.rs` | 同上，或读数标「未挂载」 |
| ⛔ **不再新增面**（daemon/分支 fork/独立权限域一律不建，F1–F3） | — | — |

### 支柱 2：判定唯一化 —— 权限「一处判定，三处消费」

| 动作 | 落点 | 判据 |
|---|---|---|
| 两套 deny 源合一为 `resolve_tool_level`（B3） | `nt-neocode-rules`（纯函数）＋ `nt_io_neocodex` 消费 | 暴露面/执行门/doctor 报告**同一函数**；config deny 的工具不进模型 |
| 子会话派发与工具调用**共用同一门族**（`can_act` ＋ `evaluate_file`） | B2 规格 | Plan 档派 Coder ⇒ 拒且**原因可见** |
| 权限面补一个**覆盖门**（每个工具调用点旁必有一次 consult） | 新门 `nt_permission_coverage.py` | `--selftest` 两态 ＋ 变异探针 |

### 支柱 3：门体系覆盖 —— 从「我窗清过账」变成「CI 判红」

| 动作 | 落点 | 判据 |
|---|---|---|
| clippy 腿加 `-D warnings` 的**分步路径**（棘轮 ⇒ 逐 crate 清零 ⇒ 硬门） | `.github/workflows/lint.yml`、`ci.yml` ＋ 新门 `nt_clippy_ratchet.py` | `nt-neocode-rules` 的 clippy rc=0 ＋ 腿里出现该 crate |
| hooks 留表**棘轮**（留表数不得增长） | B7 ＋ 新门 | 留表 27 → 不增 |
| 成熟度**读数绑定**（重算比对） | A2 ＋ 新门 | 读数与代码一致（今日的漂移会被当场抓住） |
| 死用例/假绿检测 | A4 ＋ 新门 | 变异的死用例 ⇒ 门红 |

### 支柱 4：吸收节流 ——「只吸收能被本地判据覆盖的上游能力」

| 动作 | 判据 |
|---|---|
| 上游（dsh-TUI 余量 ~240 行）逐条筛：**能落到本仓的本地判据**（单测/门能覆盖）才接 | R-P79：同会话接到生产可用（导出 ≠ 接入）；接不上 ⇒ 不接（并登记「为何不接」） |
| 每次吸收留**一句来源映射**（上游哪一行 ⇒ 本仓哪个文件） | 下窗能一眼看出覆盖度 |

---

## §5 波次与判据总表

| 波次 | 内容 | 判据 | 前置 |
|---|---|---|---|
| **波次 0**（零风险） | A-2 读数门 ＋ B8 余项落码 ＋ A-1 的「清 20 条」 | `nt-neocode-rules` clippy rc=0 ＋ 494 测试绿 ＋ 读数门绿 | 无 |
| **波次 1**（接线同批） | B3 deny 合一 ＋ B4 工具清单真源 ＋ 子会话接线**连门**（B2） | config deny 的工具不进模型；Plan 拒 Coder 且原因可见 | 子会话有真实调用方 |
| **波次 2**（门入 CI） | A-1 棘轮 ＋ B7 留表棘轮 ＋ A4 死用例门 ＋ A-3 读数降级面 | 每个新门 `--selftest` 两态 ＋ CI 腿里看得见 | 波次 0/1 绿 |
| **波次 3**（环境） | 真机格 T6/手感/NSOpenPanel/T1-3 臂 ＋ C-2 缩略图 | 每格贴命令+期望+实际 | 专用机器独占 |
| **波次 4**（上游） | dsh-TUI 余量（按支柱 4 筛） | 同会话接生产 ＋ 来源映射 | 有本地判据可覆盖 |

---

## §6 不做清单（本轮更新，**已裁勿捡起**）

- **常驻 daemon**（F1）· **消息分支 fork**（F2）· **子会话独立权限域**（F3）· **`effort` 草稿**（B6）·
  **OC-7 静态 steps 接线**（B5）· **给零消费面单独加功能**（B2/F5/原则 8）· **自造 `/doctor` 四区**（B4：已落纸在代码里）·
  **D-3 Sixel**（触发条件未达）· **D8.7 假触发点**（B7：不得为凑数造触发）·
  **成熟度读数手工维护**（A2）· **CI clippy 腿不判红**（A1）

---

## §7 复审触发器总表（触发即重开，不静默沿用）

| 触发条件 | 重开哪条 |
|---|---|
| 出现第二个**独立于 CLI/TUI** 的消费者且需跨进程常驻 | F1 |
| 出现「同一会话并行两分支且各自保留结果」的真实用例 | F2 |
| 出现「子会话需要与父不同的权限集」 | F3 |
| 上游新增动作面（超出 Read/Write/Execute） | F4 |
| ACP 接入真实编辑器/编排器 | F5 ＋ B4 |
| `dispatch_subagents` 有了真实调用方 | B2 |
| 子会话真拿到 tools（`tools: vec![]` 变非空） | B2-2 映射 |
| config 侧 rules 表达变强（glob/正则） | B3 |
| provider 侧出现 `effort` 参数 | B6 |
| 上游引入新 hooks 事件族 | B7 |
| CI 改用 `-D warnings` 全量 | A1 |
| 成熟度读数纳入其它门 | A2 |
| 静态死用例门的假阴性率过高 | A4 |

### 2.4 上游续取清单的 **3 条语义冲突**（2026-10-21 追加裁决）

> 背景：`docs/plans/2026-10-21-dsh-tui-interaction-checklist.md` 把上游 924 行交互规范抽成 **308 条**，
> 其中 **3 条**与仓内既有语义**冲突**（接过去会改坏已有行为）⇒ 本窗直接裁，不再挂起。

| # | 上游语义 | 仓内现状 | **裁决** | 理由 |
|---|---|---|---|---|
| **#19** `Ctrl+P` | 切换「已载上下文面板」 | 仓内 `Ctrl+P` ⇒ `Action::CommandPalette`（命令面板） | **不接** | 键位**已被占**且语义不同 ⇒ 抢键＝改坏既有行为；「看已载上下文」若日后需要 ⇒ 另走命令/面板入口，不复用 `Ctrl+P` |
| **#225** `/resume` | 在当前工作区内**切会话** | 仓内 `/resume` ＝**检查点恢复**（`nt_tui_app.rs:2223`） | **不接** | 两个语义都合理 ⇒ 但**不得改写既有命令的语义**（`/resume` 已被检查点恢复占用且有测试钉住）⇒ 若要「切会话」⇒ **另起命令名**（如 `/session`），不抢占 `/resume` |
| **#294** Claude 权限模式面板 | `default`/`acceptEdits`/`plan`/`bypassPermissions`（+`auto`），`bypassPermissions` 只能显式挑选 | 仓内**已有**权限模式概念（`auto`/`manual`/`accept_edits`/`plan`） | **不接**（四模式已有 ⇒ 重复建模＝第二套口径）｜ ⛔ **`bypassPermissions` 明确不接** | 「跳过每次权限检查」与本仓**全部权限收口方向相反**（本轮刚把 deny 过滤、原子占位、审批语义都收紧了）⇒ 引入一个「全跳过」档＝开一个后门 |

⇒ ⇒ 裁决后，清单里 **3 条冲突全部关闭**（不接）⇒ **可接集合 = 115 条**（判据可覆盖）⇒
⇒ **批次 1 建议**（5 条纯规则，全在既有 crate 的纯函数面）即为下一窗的起手。

---

## 附：本轮推翻的两处旧说法（**留痕，不删原判**）

| 旧说法 | 事实 | 证据 |
|---|---|---|
| 「`/doctor` 四区**规格缺失**，勿自造」 | **四区早就落纸在代码里**（N3 四维：安装健康／技能成本／配置审计／权限预批）⇒ CC-H7 **已兑现** | `nt_neocode.rs:2338` ＋ 四个 `doctor_*`（`:2858`/`:2873`/`:2883`/`:2890`） |
| 「子会话 spawn 是**唯一真实缺口**，落码即可闭」 | 该缺口真实，但**派发链本身 0 生产调用方** ⇒ 单独落门＝给零消费面加功能 ⇒ 必须与接线同批 | `rg -n 'dispatch_subagents' --type rust` ⇒ **1 命中＝只有定义** |

---

## 附二：2026-10-21 晚第三轮订正（**证据推翻前稿，留痕不删原判**）

取证子会话给出两处与我前稿**不一致**的实测 ⇒ 按「证据优先」订正：

| 前稿说法 | 实测 | 订正 |
|---|---|---|
| 「CI 的 clippy 腿**不带** `-D warnings` ⇒ warning 不判红」 | `lint.yml:11` 有 **workflow 级** `RUSTFLAGS: -D warnings` ⇒ **那条腿判红**；`ci.yml:859` 的 workflow env **没有** ⇒ **那条腿不判红** | ⇒ 改为「**两条腿口径不一致**」⇒ 裁决动作从「加 `-D warnings`」改为「**统一两条腿**」＋ 扩 `--all-targets` ＋ 棘轮 |
| 「hooks 留表**要加棘轮**」 | `check-hooks-consistency.py` 的 **C1（`E==W+L`）＋ C6（白名单新增 ⇒ 红）** 已结构上等价于「留表不得增长」，且实测 `rc=0 E=33 W=6 T=6 L=27` PASS、已进 CI | ⇒ 改为「**引用现门，不新造同型门**」⇒ 相应 TODO 条目**退场**（蜕皮制） |
| （新发现）B3 的难度被低估 | 运行时表在生产里 **deny 恒空**（`permissions.set(` 调用点全在测试）⇒ **config 才是生产唯一真能 deny 的源**；且两源**工具名命名空间不同**（小写 vs `Exec`/`Run`）⇒ 合一**先要映射表**；且 `PermissionLevel` **必须搬不能复制**（仓内已有 4 个同名类型 ⇒ 撞 dup-types 门） | ⇒ B3 拆成 **B3-1 枚举下沉 / B3-2 名称映射 / B3-3 序依赖禁忌** 三条前置 |

⇒ **元教训**：裁决书的**依据必须逐条可复算** ⇒ 本轮前两稿里有两处「凭印象写 CI 行为」的断言被实测推翻
⇒ 纪律：涉及**CI/门/工作流**的断言，⛔ 不许凭印象，⛔ 必须读工作流文件并给出行号。
