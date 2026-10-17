# DESIGN-NEOCODE-T4-AGENTS-2026-10-18 — agent 运行时三件（Tab 切主／`@` 唤子／steps 计）

- 真源：`docs/architecture/neocode/NEOCODE-FIRST-TIER-BENCHMARK-2026-10-17.md` §4 T4（验收三项：Tab 切换改变生效 preset＋`@` 唤起子会话＋steps 上限截断；探针红。⚠️ 键位冲突注：Tab 已被模型 picker 作用域占用 ⇒ 键位裁决进 DESIGN）。
- 范围：`crates/nt-neocode-rules/src/nt_neocode_agent.rs`（纯表扩展）＋`neotrix-core/src/l1_action/nt_dialogue_tui.rs`（状态机）＋`neotrix-core/src/l1_action/nt_tui_app.rs`（App/通道/宿主）。bin `ntcode` **零改动**（装配全在 `run_tui_session` 内部完成）。
- 状态：裁决定稿＋落地（验证记录见 §T4-9）。

## §T4-1 侦察六事实（2026-10-18 实测）

1. **8 画像零生产消费**：`nt_neocode_agent.rs` 引用全在自身文件＋lib.rs re-export —— 本裁决的全部新增消费由 T4 建立。
2. **Tab 三作用域**（键位冲突的事实面）：picker 开＝`apply_key_picker` 切 provider（`Tab切` 提示）；`turn_running ∧ 草稿非空`＝L11 排队（held）；其余＝原样 Ignore。⚠️ 追加实测：`set_turn_running` 生产**零置位**（全仓设置点仅 rules crate 测试夹具）⇒ v2 实际只有「picker 开」与「空闲」两个活态，「排队」臂在 v2 结构性不可达（保留零接触）。
3. **驱动形态**：工作线程 `NtInnerLoop::new(config, max_rounds).drive_with_sink(...)`；UI 线程 `app_main_loop` 读键。桥＝`NtChannelHuman::prompt`（发 `UiEvent::Demands`＋账本 submit → 阻塞 `rx.recv()` → `record_ledger_replies`）。
4. **诉求单不是变更**：`NtDemandKind` 八种（review/recheck×2/adjudicate/retry/confirm/**Ask（执行审批）**/other）全部由 `classify_demand` 从前缀文本分类；`Ask` 是唯一「可放行执行」的语义位。
5. **子会话宿主不存在**：v2 无二会话结构；`rep_tx` 单通道（UI→父）；`UiEvent::Finished` 是父专属退出信号（子会话发它会把 UI 关掉）。
6. **画像字段已备**：`steps: Option<u32>`（内置全 `None`）＋`mode`（Primary/Subagent/All）＋`hidden`；`Preset::key()` 有稳定键；`can_act(Execute, Plan)=false` 已是纯函数（`nt_neocode_permission.rs`）。

## §T4-2 裁决一：Tab＝三作用域不变＋空闲态改判为「切主 agent」

键位作用域表（改前 → 改后）：

| 作用域（判据顺序） | 改前 | 改后 |
|---|---|---|
| picker 开 | provider 切（`apply_key_picker`） | **不变** |
| `turn_running ∧ 草稿非空` | L11 排队（held） | **不变** |
| 其余（v2 实际＝空闲） | Ignore（无操作） | **主 agent 循环**（`primary_next`，build↔plan） |

- 改判依据：① 基准验收第一项显式要求 Tab 生效；② v2 `turn_running` 恒 false（事实 2）⇒ 改的恰是无语义的槽位；③ picker/队列两作用域由既有测试锁死，零接触。
- 循环集＝`primary_profiles()`＝`mode != Subagent ∧ !hidden`（表序 build→plan；隐藏系不进选择器）。未知当前名 ⇒ 回表首（fail-closed；返回 `Option`，不 panic）。
- **永不碰草稿**：只写 `state.active_agent`（新字段，`#[serde(default)]`，旧检查点兼容）＋实录一行 `…主 agent → <名>（预设 <键>）…`。

## §T4-3 裁决二：生效 preset 的活消费点＝需求单准入门（跨线程）

- **生效点裁决**：drive 是纯对话/熔炼，无工具执行面 ⇒ 「preset 生效」唯一真实语义位＝`NtChannelHuman::prompt` 对 `Ask`（执行审批）需求单的**准入**：
  - `!can_act(Risk::Execute, 生效画像.preset)`（判据纯函数 `gate_demands`，App 层）⇒ 该单**不进人面**、直接回 `approved:false`（理由文本含 preset 键）＋`UiEvent::Note` 留痕；drive 收「拒」⇒ 执行不被放行＝画像语义（Plan 变更全拒）**真生效**。
  - 其余 preset（Standard/FullAccess）⇒ 原样上人面（零变更）。
- **跨线程门**：`NtAgentGate{ Arc<AtomicU8> }`＝`builtin_profiles()` 表下标。UI 线程按键后幂等同步（`builtin_index`）；工作线程 prompt 时读。越界 ⇒ fail-closed 取 `Preset::Plan`（最严）。
- **子会话同律**：子会话通道门＝其**画像自身** preset（`@explore`/`@scout`＝Plan ⇒ 执行审批自动驳回；`@general`＝FullAccess ⇒ 照常问人）。
- 账本口径（如实）：被门拦的 `Ask` 单**不进账本**——账本语义＝「人审了什么」；自动驳回留痕走 `Note`＋drive 侧实录，**不冒充人的决定**。
- 全拦路径不阻塞：可见集为空 ⇒ 不 `rx.recv()`、不发空 `Demands`（防清屏）。

## §T4-4 裁决三：`@` 唤子会话（消费纪律＋回灌语义）

消费纪律表（App 层 Enter 截获，紧贴 `//` 转义臂；「消费 ≠ 吞文本」）：

| 输入形 | 处置 | 理由 |
|---|---|---|
| `@@…` | 去一个 `@` 穿透（`//` 同律） | 字面 @ 可达模型，不吞文本 |
| `@<可唤起名> <目标>` | 消费：起子会话 | 验证面 |
| `@<可唤起名>`（空目标） | 消费＋用法提示 | 意图明确，防误发 |
| `@<已知名·不可唤起>`（如 `@build`） | 消费＋提示（「主 agent 用 Tab 切」） | 意图明确，防误发 |
| `@<未知名> …` | **穿透**（逐字节落回提交流程） | `//` 纪律：不吞用户文本（错拼也由模型消化） |

- 可唤起集＝`invocable_profiles()`＝`mode != Primary ∧ !hidden`（现存＝general/explore/scout）；解析 `parse_agent_invocation`（`@` 起＋首个非空白连续段＝名；空名 ⇒ None）。
- 子会话＝**独立 `NtInnerLoop` 运行**（新线程；自己的 `CrystalCore::new("nt-agent-<名>")`＋自己的 `NtChannelHuman`（带自身画像门）＋`effective_steps(profile, CLI max_rounds)` 轮上限）。**无 sink**（流式不并网——defer，见 §T4-7）。
- 结果回灌：终态经 `mpsc<NtAgentDone>`（`status`＝`NtLoopStatus` Debug 名／`rounds`／`verified_reply()`）回 UI 轮询（`poll_agent_tasks`，主环节拍）；回灌文本＝`NtHumanReply{demand_id:None, approved:true}` 经父 `rep_tx`（「纯文字＝总体意见、0.95 权重参与重熔」——既有语义，**零新造通道**），前缀 `[@<名> 子会话 <status>｜<n> 轮]` 标 provenance。
- **路由**：子会话活跃期间 UI 人应答（`finish_input`／技能手势）优先走子会话口（焦点＝子会话）；终态到达／失联 ⇒ 移除任务、路由回父。失联（线程亡无终态）＝如实回灌「失联，勿当完成」。
- 不逆行：子会话结果**不进** T2 回合镜像（`messages`＝只镜像人手呈递；撤一步不许撤子会话）。

## §T4-5 裁决四：steps 上限截断

- `effective_steps(profile, cli_max_rounds)`＝`profile.steps` 与 CLI 上限**取小**（`None` ⇒ 仅 CLI）。成本纪律：画像 `steps` 是**上限**不是目标（OC-7）。
- 接点＝子会话 `NtInnerLoop::new(config, effective_steps(...))`（真实轮数截断由既有 MaxRounds 终态机制执行——轮计数已测）。
- 内置全 `None` ⇒ 现行为零变更；机制以合成画像（`steps:Some(2)`）纯单测锁。
- 主会话暂不接（主循环 max_rounds 启动期定死、主画像全 None ⇒ 无功可做；见 §T4-7）。

## §T4-6 语义不变量

1. 既有测试 `test_tab_queues_when_running_idle_ignores` 的「运行+草稿」半段**零变更**；「空闲」半段有意识改判（补 `active_agent` 断言）——本 DESIGN 记录在案。
2. `NtChannelHuman::new` 签名不变（测试兼容）；门经 `with_agent_gate` 构造期注入；**未装门＝零变更**（legacy/测试路径原行为）。
3. `NtTuiApp::new` 签名不变（T5 先例）；新接线走 `with_agent_gate`/`with_agent_spawner` 构造链。
4. `UiEvent::Finished` 仍为父专属退出信号；子会话**不发**它（否则 UI 提前退出）。
5. `active_agent` 落检查点（`#[serde(default)]` 旧档兼容）；gate/spawner/agent_tasks 全瞬态不进档。
6. 生产段零 `unwrap/expect/panic`（`forbid(unsafe_code)` 不变）。

## §T4-7 defer（如实）＋改判条件

1. **子会话流式不并网**（无 sink ⇒ 子会话工作期 UI 无逐子任务条）。理由：`UiEvent::{SubtaskStart,Chunk,SubtaskDone}` 无会话来源标签，并网＝父子流混淆＋T2 镜像污染。改判条件：`UiEvent` 增来源域（session_id）后。
2. **`<leader>+↓/→/←/↑` 父子穿行不建**。理由：单子会话且回灌即归父，「穿行」无第二焦点可穿；布局无多会话窗格。改判条件：并发多子会话（>1）出现时。
3. **deny 即移出 Task 描述不接**。理由：v2 无 Task 工具面／无 deny 来源（`visible_tools` 纯 helper 待消费方）；硬接＝发明。
4. **主会话 steps 不接**（主画像全 None＋max_rounds 启动定死）；**子会话并发不设限**（v1 用户自控；上限随 2 一并裁）。
5. **`@` 补全菜单不建**（上游 @ 排序补全）；已知名提示替代。改判条件：用户误用复现或补全设施就位。
6. **当前主 agent 不常显渲染**（实录留痕 `…主 agent → …` 替代状态行）。理由：渲染面改动超出接线范围，留痕已满足「可见」验收。改判条件：用户反馈找不到当前 agent 时。

## §T4-8 验收探针

| 探针 | 摘除动作 | 预期红 |
|---|---|---|
| P1 | `gate_demands` 的 `!can_act` 判据（改恒放行） | 门纯函数测试＋channel 门测试红 |
| P2 | Tab 空闲臂 `primary_next` 调用 | `test_tab_idle_cycles_primary_agent` 红 |
| P3 | `effective_steps` 的 `min`（只回 CLI 上限） | rules steps 测试红 |
| P4 | `app_agent_invoke` 的 `invocable_agent` 校验（改恒消费） | `@` 未知名穿透测试红 |

## §T4-9 验证记录

- **提交**：代码 `092af6443`（三文件 +837/−16）／本 DESIGN `4b6c9385b`。
- **隔离树** `nt-verify-t4`（`--detach efcd2cffa`＋三文件副本，md5 `2ca12647…`／`10f1e429…`／`212c7879…`）：
  - rules `--lib`＝**438/0**（旧 432＋新 6）；全量 `--lib`＝**14081/0/41 ignored**（66.65s；基线 14072＋新 9＝14081 对账成立）；bin `neocode`＝**69/0**（未动，基线同）。
  - **探针 P1–P4 全红→逐字节还原**：P1（`gate_demands` 摘 `!can_act(Risk::Execute, preset)` 判据）⇒ `nt_tui_app` **57/2 红**（门纯函数＋channel 两测）；P2（Tab 循环体 `if false`）⇒ `nt_dialogue_tui` **69/2 红**；P3（`effective_steps` 摘取小）⇒ rules 测试红；P4（`profile_named` 判据改 `true`＝恒消费）⇒ 未知名穿透测试红。逐一 `cp` 还原，md5 与主树三查一致；**还原字节复跑**全量 `--lib`＝**14081/0/41**＋rules＝**438/0**。
- **提交态对账**：`git show 092af6443:<file> | md5` 与工作树三文件逐字节相等（提交字节＝已验证字节）；`show --stat` 仅三文件；`-S`（`fn app_agent_invoke`／`fn gate_demands`／`pub struct NtAgentGate`／`pub fn primary_next`／`pub fn effective_steps`）五查唯一指向 `092af6443`。
- **锁审计**：改 `.rs` ⇒ 重跑 `nt_lock_audit.py`＝**0 可疑**（未沿用旧值）。
