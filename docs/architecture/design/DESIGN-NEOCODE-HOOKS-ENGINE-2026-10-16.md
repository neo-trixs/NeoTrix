# DESIGN：neocode hooks 执行引擎（P0-1，W3-B10／B10）

> 状态：v1 已落地（运行时 `fab64a6b1`）；**v2 设计＝§D8（2026-10-18，未开码）**，
> D6 承诺与实测的对账见 §D8.1。前置：`nt_neocode_hooks`（33 事件＋matcher＋if-rule＋dedup，
> CC-H2/H4/H6）与 `nt_neocode_hook_run`（HandlerKind／AsyncMode／OnFailure／HookSource
> 信任表＋三档超时函数）纯规则已绿；本篇只定**执行面**。
> 不发明新文件格式：handler 配置宿主为既有 `neocode.toml`（`NeocodeConfigFile` 扩展，
> 非新文件 —— W3-B7 "不发明文件格式"纪律同样适用）。

## D1 范围（v1 只做门前钩子）

neocode 把工具执行委派给后端子进程（`ntcode`／`neotrix run`），后端工具调用的
Pre/PostToolUse 我方看不见 —— v1 不跨进程追。引擎 v1 只包**neocode 自有门控点**：

| 事件 | 触发点（已接线） |
|---|---|
| `PreToolUse` | `exec_gate_check`／`run_gate_check` 规则门之后、spawn／委派之前（matcher 按 tool 名 `Exec`／`Run`，与门控同名；精确串＋全配可跑，正则跳过注记） |

`SessionStart`／`SessionEnd`／`UserPromptSubmit`／`Stop`／`PostToolUse` 有纯表
无触发点，v2（R-P79 反向：无消费不建）。

## D2 Handler 种类（v1 仅 command；HTTP／MCP 记 P2）

- `command`：spawn（argv 直调，无 shell 层 —— 与 sandbox 同律），stdin 传事件 JSON，
  stdout 首行 JSON 解析为 `HookDecision`，exit 0＋空输出＝`Silent`（沉默≠批准，CC 原律）。
- `http`／MCP：v1 不做。零新增依赖纪律下 HTTP 需手写 std TCP —— 属重造轮子，
  待依赖裁决（`ADR-RUST-PYTHON-SEAM` 改判条件）后再议，不在本 DESIGN 偷塞。

## D3 超时与失败（复用纯表，不重定）

- `effective_timeout_ms(kind, event)` 即执行上限；`Child::wait_timeout` 到点 kill。
- 超时／崩溃按 `OnFailure` 表：`Continue`（记 ledger 行）／`Block`（按拒，
  文案带 handler id）／`Ask`（走 P0-2 交互问；非 TTY 按拒）。
- 异步 handler（`AsyncMode`）v1 只接 `SessionStart`（后台跑，不挡启动）；
  其余事件同步跑（顺序可测）。

## D4 门接线（deny 即拒，与既有三门同列）

- `PreToolUse` handler 返回 deny → `exec_gate_check`／`run_gate_check` 按
  `DeniedByRule` 同等拒绝，原因行带 `hook=<id>`（D10 三站点变四站点时更新裁决行）。
- `managed_hooks_only`（W3-B7 解锁）：`requirements.toml` 置位后，
  `HookSource` 信任表（`once_honored_in`／`may_run_untrusted` 已有）判非托管源
  handler 直接跳过＋note（跳过可观测，不静默）。
- 每次 handler 执行记 ledger 行（事件／handler／耗时／结论；沿 `ApprovalAuditEntry`
  形状，字段全部实喂）。

## D5 配置宿主（`neocode.toml [hooks]`，扩表现有文件）

```toml
[hooks.PreToolUse]
"Exec(*)" = [{ command = ["./hook.sh"], timeout_ms = 5000 }]
```

matcher 复用 `Matcher::classify` 三分支中的精确＋全配（`"Exec"` 精确、
`"*"` 全配；正则分支 v1 跳过注记 —— 无正则引擎）；`if` 执行面已立
（2026-10-17：spec 携带 `IfRule`＋发射期判定 `matches`，形状非法仍解析期跳过；`ef50a56ad`）；去重走 `dedup_handlers`。解析进 `NeocodeConfigFile`（config_schema
漂移门同步加节）。

## D6 验收（开码时逐条变异探针）

1. command handler 超时被 kill＋按 OnFailure 走（agents 超时改值红同律）。
2. exit0 空输出＝Silent（输出一字节 JSON 即裁决，沉默分支删即红）。
3. 非托管源在 managed-only 下跳过＋note（删信任查即红）。
4. deny 文案带 hook id（去 id 即红）。
5. v1 未列事件配了 handler 即 warning＋跳过（防静默以为生效，T0-1）。

## D7 非目标

HTTP／MCP 投递、27 无触发点事件、跨进程后端工具钩子、Windows 语义。

## D8 v2 设计（2026-10-18）：HTTP／MCP 投递＋5 事件接线＋v1 偏差对账

> 状态：DESIGN（未开码）。关闭 D7 前两项。判据变更（本日实测）：`neotrix-core/Cargo.toml`
> 已**非可选**链入 `reqwest 0.12`（blocking/json/rustls-tls）与 `rmcp 1.4`；MCP 活体基座
> `neotrix_neobot::nt_qwen_mm::McpStdioSession`（core 门面 `nt_mcp_stdio_session`，含 fake-server
> 测试范式）＋注册表 `nt_mcp_bridge::load_mcp_servers`（`mcp.json`）。⇒ **零新增依赖**下三型
> 齐备 —— D2 的「HTTP 须手写 std TCP」前提消失（是前提失效，非纪律松动）。

### D8.1 v1 偏差对账（先对账，再设计）

| 项 | v1 设计承诺 | 实测（本日取证） | 裁 |
|---|---|---|---|
| D4 记账行 | 每次 handler 执行记 ledger 行 | **0 处**（全仓 `hook.*ledger` 零命中；`ApprovalAuditEntry` 未入 hooks 面） | v2 以纯数据 `HookFireRow`＋`fire_hooks` 返回收集落地（不发明存储；呈现归调用方） |
| D6.5 未接线告警 | 未列事件配 handler 即 warning＋跳过 | **未落地**（解析期无注记通道；bin 对五事件零提及） | v2 落 `wired_events()` 纯函数＋装载期注记（`hook_config_notes`；bin/ntcode 各打） |
| D6.3 managed-only | 非托管源跳过＋note | ✅（fire 时逐条 note） | 沿用 |
| D6.4 deny 文案带 id | `hook=PreToolUse/{matcher}@…` | ✅ | 沿用；id 尾项按型（cmd0／url／server:tool） |

（D6 其余项：超时 kill＋OnFailure／exit0 沉默 —— 由 v1 探针轮已验证，不复列。）

### D8.2 执行器下沉 `l1_action::nt_hook_exec`

- 现状：`run_hook_command`＋`fire_pre_tool_use_hooks` 为 bin 私有（`bin/nt_neocode.rs`）。
  TUI 四事件发生在 `l1_action::nt_tui_app` 环内 ⇒ 执行器必须可自 lib 调用
  （与 keymap 同律：bin 装载注入、环内消费；禁 bin/lib 双实现）。
- 新模块 API：
  - `run_hook(delivery, event_name, event_json, timeout_ms) -> HookDecision`：三型 dispatch；
    决策解析三型共用（stdout／body／result 文本首行 JSON；`{decision:"allow"|"deny",reason?}`；
    0 字节＝`Silent`（沉默≠批准）；>64KiB 截断后解析，坏即按失败）。
  - `fire_hooks(specs, event, managed_only, ctx, event_json) -> FireOutcome { rows, rejection }`：
    信任过滤＋`if` 求值＋超时（`effective_timeout_ms`；SessionEnd 共享预算＝deadline 摊余）＋
    OnFailure 表＋行收集。**deny 语义矩阵**：`PreToolUse`＝拒工具（进行中）；`UserPromptSubmit`＝
    拒发送；其余事件＝仅记行（advisory）。
  - `HookFireRow { ts_ms, event, handler_id, kind, dur_ms, verdict }`：纯数据（`nt_neocode_hook_run`
    追加）；`handler_id`＝`{matcher}@{cmd0|url|server:tool}`；verdict 枚举实现时定串。
- 依赖：reqwest（已链）、`nt_mcp_stdio_session` 门面（已 re-export）、serde_json（已链）。

### D8.3 spec 扩展（`HookHandlerSpec`）

```rust
pub enum HookDelivery {
    Command(Vec<String>),
    Http { url: String, headers: Vec<(String, String)> },
    McpTool { server: String, tool: String, input_json: Option<String> },
}
```

- 字段 `command: Vec<String>` 由 `delivery: HookDelivery` 取代；`delivery.kind() -> HandlerKind`
  供超时表。spec 增 `async_mode: AsyncMode`（`async = true`；**仅 SessionStart 兑现后台跑**，
  其余事件同步＋注记）。
- TOML 形状（键在即型；v1 拒收点反转）：
  ```toml
  [hooks.PreToolUse]
  "Exec(*)" = [{ command = ["./hook.sh"], timeout_ms = 5000 }]
  [hooks.SessionStart]
  "*" = [{ url = "http://127.0.0.1:8788/hook", headers = { "X-Token" = "t" } }]
  [hooks.SessionEnd]
  "*" = [{ mcp_tool = { server = "ops", tool = "notify", input_json = "{\"level\":\"info\"}" } }]
  ```
- 解析裁（fail-closed）：`command` 非空＋`url`/`mcp_tool` 同现 ⇒ 拒（歧义）；空 `command` 仍拒；
  `url` 非 http/https ⇒ 拒；`headers` 值非串／`input_json` 非串 ⇒ 拒；`prompt`/`agent` 键 ⇒ 拒
  （无执行面，收了等于假承诺）。未知键仍忽略（前向兼容既有律）。

### D8.4 HTTP 投递语义

- POST `event_json`（`Content-Type: application/json`；body 上限 64KiB 同律）。
- 超时＝`min(spec.timeout_ms.unwrap_or(u64::MAX), effective_timeout_ms(Http, event))`
  （与 v1 command 公式同律）。
- 响应：**2xx** body 按决策解析（空 body＝Silent）；非 2xx／网络错／TLS 错＝失败路径（OnFailure）。
- **不跟重定向**（`redirect::Policy::none()`；防越权跳转）；无代理继承（非 curl 语义，文档明说）。
- `headers` 值支持 `${VAR}` 插值（**已落 v2.1** `8b3ebfdbb`；上游 `allowedEnvVars` 同款）：
  头内 `${NAME}` 仅许 `allowed_env_vars` 声明的变量；解析期即校验（未声明／坏名／未闭合／
  非数组／声明在非 HTTP 型＝拒该 handler）；发射期未设置＝失败路径（fail-closed：不留字面量、
  不静默空串）。`allowed_env_vars` 随 save/roundtrip 落盘（空省略）。

### D8.5 MCP 投递语义

- `mcp_tool = { server, tool, input_json? }`；注册表＝`~/.config/neotrix/mcp.json`
  （与 neocode.toml 同基；格式＝neobot `mcp.json` 逐字同款，`load_mcp_servers` 基座复用）。
  未登记 server 名／文件缺失＝发射期失败（fail-closed，不猜；不跑默认采购表）。
- 会话：`McpStdioSession::new(command, args).with_timeout_ms(effective)` → `call_tool(tool, args)`。
- args 形状：`input_json` 解析为对象后**并入顶层键 `hook_event`**（=事件 JSON；工具因此可见事件；
  模板插值留 v2.1）。`input_json` 缺省 ⇒ `{"hook_event": …}`。
- 结果文本按决策解析；`is_error=true`＝失败路径。
- **`SessionStart`（launch 语态）跳过 mcp 型**（`session_start_launch_skips_mcp()` 已有；跳过＋note）。

### D8.6 五事件接线（触发表）

| 事件 | 触发点（锚） | 语义 |
|---|---|---|
| `SessionStart` | `run_tui_session` 入口（worker spawn 前） | fire（payload `{"event","source":"startup","cwd"}`）；mcp 跳过；deny 不阻断（note） |
| `SessionEnd` | `run_tui_session` 出口（drive 返程后） | fire；**共享 1.5s 预算**（deadline 摊余） |
| `UserPromptSubmit` | `nt_tui_app::finish_input`（send 前） | deny ⇒ 不发送＋note＋输入复原（可改重提） |
| `Stop` | `app_main_loop` 消费 `UiEvent::Demands` 时 | fire（advisory；段终＝等输入） |
| `PostToolUse` | 前端委派 spawn 完成点（`cmd_run`／`cmd_exec`／`cmd_live` wait 后；开码逐一核点） | fire（advisory；payload 带工具名＋退出状态） |

- 注入：`run_tui_session` 尾参 `hooks: Vec<HookHandlerSpec>`＋`managed_only: bool`（同 keymap 律；
  装载点＝`ntcode.rs` 的 `load_keymap_from_config` 旁）。
- 行式（非 TTY）无会话面 ⇒ 四会话事件不发（文档明说）；`PostToolUse` 照发。

### D8.7 其余 27 事件（留表；分组理由）

33 − PreToolUse（v1）− 5（D8.6）＝27。分组（配置即装载期注记＋不跑）：

- **子代理／任务面 8**：`SubagentStart/Stop`、`TaskCreated/Completed`、`TeammateIdle`、
  `Elicitation/Result`、`PostToolBatch` —— neocode 无子代理/任务事件运行时面（T4 子会话为对话
  子环，不硬贴 CC 语义）。
- **压缩／失败面 4**：`PreCompact/PostCompact`、`StopFailure`、`PostToolUseFailure` —— 无压缩
  运行时；失败面与 Stop/PostToolUse 同缝镜像，v2 不并接（单一发射点纪律；需要时 v2.1 同点分叉）。
- **模型／显示面 3**：`PreModelSwitch/PostModelSwitch`、`MessageDisplay` —— 模型定为启动参数
  （非会话内事件）；显示事件无决策消费口。
- **通知／指令面 3**：`Notification`、`InstructionsLoaded`、`Setup` —— notify 为 neocode 自有面
  （hooks 反向调用成环）；其余无面。
- **配置／环境／文件面 6**：`ConfigChange`、`CwdChanged`、`DirectoryAdded`、`FileChanged`、
  `WorktreeCreate/Remove` —— 无监视/工作树运行时。
- **权限面 2**：`PermissionRequest/Denied` —— 与 PreToolUse deny 同缝，无独立语义（P0-2 升级再议）。
- **未展开面 1**：`UserPromptExpansion` —— 无展开运行时。

（8+4+3+3+6+2+1＝27 ✓）

### D8.8 验收（开码时逐条变异探针）

1. HTTP 2xx body 解析为决策（摘 body 解析 ⇒ deny 测试红）。
2. HTTP 非 2xx 走失败路径（改判成功 ⇒ 红）。
3. 不跟重定向（改回默认策略 ⇒ 302 假服务测试红）。
4. MCP server 按名解析（改为取首条 ⇒ 双 server 测试红）。
5. SessionStart mcp 跳过（删分支 ⇒ 红）。
6. UserPromptSubmit deny 阻断发送（删阻断 ⇒ 红）。
7. Stop／PostToolUse 发射点（摘发射 ⇒ 各红）。
8. 装载期注记：未接线事件配 handler ⇒ 见注记（删注记 ⇒ 红）。
9. SessionEnd 共享预算：两 handler 共摊 1.5s（改全额 ⇒ 红）。
10. SessionStart async 不挡启动（改同步 ⇒ 挂起 hook 测试超时红）。

### D8.9 非目标（留后）

prompt/agent 型 handler（无执行面）、模板插值（`${tool_input.*}`——2026-10-19 claude-code 对账**改登记**后**同夜落地**：payload 字段＋mcp `input` 代换，见 §D8.13；`allowedEnvVars` 面已随 v2.1 落地，见 §D8.4）、跨进程
后端工具钩子（D1 不变）、Windows 语义、ledger 落盘存储（v2 行式返回，不发明文件）。

### D8.10 实施勘验记（2026-10-19，`2907c0055`）

§D8.6 表尾「开码逐一核点」的兑现：

- **`cmd_live` 勘验结论：非 PostToolUse 点** —— 回码实测为纯展示命令（tps/竖线视图
  渲染，无委派 spawn/wait）。实接三点＝`cmd_run` 非 capture（`status()` 后）／capture
  （`output()` 后）／`cmd_exec`（`status()` 后）；payload
  `{"event":"PostToolUse","tool":"Run"|"Exec","exit_code"}`，advisory（deny 仅记行）。
- **呈现分割**：bin 走 stderr（`  note         ` 前缀＋`row_line`；`--json` 不被污染）；
  TUI 入实录（`fold_long_line`）——占屏期**不打 stderr**（会毁画面）；SessionEnd 行由
  `run_tui_session` 返回、`drop(_guard)` 撤屏后 `eprintln` 落屏。
- **单源**（防双实现漂移）：`now_unix_millis`／`managed_only_from_requirements`／
  `default_mcp_data_dir` 全在 lib；`neocode` bin 的 `managed_only_effective` 改委派；
  TUI 事件过滤走 rules `hook_handlers_in`——`matcher_field()=="none"` 的事件
  （UserPromptSubmit/Stop）matcher **忽略全收**（v1 无此调用面；若按 `classify` 直判，
  无 key 可喂 ⇒ 精确串永不可达，故显式按上游字段表分流）；SessionStart 按 `start_kind`
  ＝`"startup"` 精确匹配（`resume/clear` 触发面未接，如配即装载期注记）。
- **装载期注记两宿主**：`neocode`（`load_rules_config`）＋`ntcode`
  （`load_hooks_from_config`；终端进 alt-screen 前落 stderr，见即明）。
- **六事件接线面**：PreToolUse（bin 三门站点，原地改调 lib）· PostToolUse（三委派点）·
  SessionStart/End・UserPromptSubmit・Stop（TUI 四事件；`finish_input` 阻断臂＝拒发送＋
  `collected` 复原可改重提）。
- **v1 行为保持锚**：deny 文案仍含 `hook=PreToolUse/<matcher>`（handler_id 形
  `<matcher>@<cmd0|url|server:tool>`）；`if` 执行面扩到 PostToolUse（工具上下文两事件）。
- **调用点测试覆盖（如实记账 → v2.1 收口）**：`fire_post_tool_use_hooks` 本身由
  `post_tool_use_fires_and_deny_is_advisory`（标记文件＋advisory 矩阵）行为级钉住。
  v2 记账（`2907c0055`）：**三处委派调用点**（`cmd_run` capture／非 capture＋`cmd_exec`）
  **无行为级测试**——`cmd_exec`/`cmd_run` 内部读真实 HOME 的 `managed_only_effective()`
  （生效时 config 源 hook 整组跳过），按既有纪律「单测走门参直传，不碰 HOME」不设环境依赖
  测试；同族对照：Pre 侧 `exec_gate_check` 函数已钉（`exec_gate_runs_hooks_after_rules`），
  v1 的 run 侧 Pre 调用点同族未钉。**v2.1 收口（`dc826e24a`）**：`managed_only` 提为
  `cmd_run`/`cmd_exec` 门参（唯一生产读点＝dispatch 两调用方）；五站点（run Pre＋run Post×2＋
  exec Pre＋exec Post）全走门参，由 `cmd_run_sites_honor_gate_param`／
  `cmd_exec_sites_honor_gate_param` 行为级钉（`/usr/bin/true` 无副作用后端；⛔ macOS 无
  `/bin/true`）；探针 P45–P49 每站点换回字面 `false` ⇒ 恰 1 目标测红＋字节还原。
- 验收证据（§D8.8 十一枚变异探针＋V 链）见
  `docs/sessions/2026-10/handoff-neocode-waveA-complete-2026-10-17.md` 追加段 19。

### D8.11 v2.1 头插值落地记（2026-10-19，`8b3ebfdbb`）

§D8.4 尾「`${VAR}` 插值留 v2.1（记）」的兑现（上游 `allowedEnvVars` 语义）：

- **解析面**：`allowed_env_vars = ["NAME", …]`（须全串＋名合法）；header 值内 `${NAME}`
  引用须 ⊆ 白名单——未声明／坏名／`${` 未闭合／非数组／声明在非 HTTP 型（假承诺律）＝
  拒该 handler。扫描器单源（`env_placeholders`），解析期与发射期同源。
- **发射面**：`interpolate_env_vars`（lookup 注入；生产＝`std::env::var`）——未声明或
  未设置一律失败路径（不留字面量、不静默空串）；`HookDelivery::Http` 携
  `allowed_env_vars`（`run_hook` 签名不变）；save/roundtrip 键随落盘（空省略）。
- **变异探针**（隔离树 `ntprobe_b11`；PS0/PS1 绿）：A-M1 插值空写／A-M2 白名单绕过／
  A-M3 发送面跳过／A-M4 解析校验摘除——各恰 1 目标测红＋字节还原 sha 三验。
- **真机 E2E**：假 HOME `neocode.toml`（url＋headers＋allowed_env_vars）→ `neocode run`
  → 线上请求头 `x-token: Bearer s3`＋`hook: PreToolUse/Run@… silent` 行；变量缺 →
  stderr `插值失败：环境变量 未设置`＋failed 行，advisory RC=0（fail-closed 先于 send）。
- 验证：rules 481/0 · lib 14233/0/41i · bin 72/0 · `check --all-targets` 0。

### D8.12 上游决策面兼容臂落地记（2026-10-19，`aeaa8fa45`）

来源：claude-code 对账（吸收记录 `ABSORPTION-CLAUDE-CODE-HOOKS-2026-10-19.md` §3 终版规则表）。
命令型决策面三处增补（`nt_hook_exec.rs`；C3 `asyncRewake`／C4 `${tool_input.*}` 挂起）：

- **退出码矩阵**：exit 2＝上游「阻断」⇒ `Deny`（stderr 首非空行作 reason；空＝缺省文案；
  stdout 不参与——上游「仍读不可覆写阻断」，本仓决策面下等价；stdout 未读属有意）；非 0 非 2＋
  stdout 显式决策 ⇒ **字段裁决**（上游「ignores the exit code, fields alone decide」）；其余非零
  ＝failed（v1 律）。
- **决策双形状**（`decision_from_bytes`，command/http/mcp 三型共用）：`hookSpecificOutput.permissionDecision`
  (allow/deny) 与顶层 `decision:"block"`（reason 各取 `permissionDecisionReason`／`reason`）；
  `ask`/`defer` ⇒ `Silent`＋Failed 注记「未支持」（假承诺律）；**deny 优先**（上游 precedence
  deny＞defer＞ask＞allow）。
- **探针**（隔离树 `ntprobe_b12`，v2 字节面）：PS0 24/24 → N1 exit2 判定改码／N2 stderr reason
  瘫痪／N3 pd-deny 摘除／N4 block 摘除／N5 ask-defer 支路摘除／N6 字段裁决臂摘除——各恰 1 目标
  测红（N1/N3 各 2）＋字节还原 → PS1 24/24。
- 验证：rules 481/0 · lib 14300p/0f · bin neocode 72/0 · `check --all-targets` 0 error。

### D8.13 C4 落地记（2026-10-19，`1f47256af`）＋C3 维持挂起

来源：claude-code 对账 C3/C4 裁决（吸收记录 `ABSORPTION-CLAUDE-CODE-HOOKS-2026-10-19.md` §5）。

- **C4a payload `tool_input`**（兑现「先定我方 Pre/Post payload 字段」前置）：Pre/Post
  payload 增 `tool_input` **对象**——Run→`goal`（goal 原文）／Exec→`prompt`（prompt 或
  空串）／兜底工具→`args`（形状稳定，不静默丢入参）；值按 **64KiB 同律**截断
  （char 边界安全；尾标 `…[truncated]`——截断不告＝撒谎）；构造与 `if` 面
  `tool_args` 门参同源（五站点不漂）。Exec 不拆 cmd/args（payload 构造点无命令行
  流——拆即发明）。
- **C4b 代换面**：mcp_tool `input_json` **字符串值**内 `${tool_input.<单级键>}` 以
  payload `tool_input` 同键**字符串**值替换（任意嵌套）；序＝解 args→代换→注
  `hook_event`（hook_event 恒为事件原文，不参与代换）；替换文本不再扫描（防注入
  递归）；非本前缀 `${…}` 原文保留（env 面不在此代换）。
  fail-closed（§D8.11 同律——不留字面量、不静默空串）：未闭合／坏键／键缺／值非串／
  事件无 `tool_input` 任一＝拒发＋Failed 注记；⛔ **不做解析期预检**（键为运行期动态；
  解析期静态拒会静默丢 handler——记录 §5.2 已钉）。引擎单源 rules
  （`interpolate_tool_input`，lookup 注入）×网桥 core（`substitute_tool_input_args`
  树遍历＋拒发）。
- **C3 维持挂起**：①②锚点为同一缺失物（宿主轮次通道）；无消费不建（§D8.9 已钉
  ledger 落盘非目标；占屏期不打 stderr）；回访判据＝会话型宿主 hook 送达面立项
  （记录 §5.3）。
- **变异探针**（隔离树 `ntprobe_c4` @ `1f47256af`；PS0/PS1 三靶测全绿）：M1 lookup
  无值→空串（fail-closed 摘除）⇒ rules 1 红＋core 1 红（同判据跨层）／M2 删对象递归
  ⇒ core 1 红／M3 尾标摘除 ⇒ bin caps 1 红／M4 Exec 键名 prompt→input ⇒ bin carries
  1 红；四条 `RESTORED_OK`（sha 逐字节对：rules `48c5a4b5…`／core `848493c2…`／bin
  `7992a2c4…`），还原后树干净。
- 验证（**干净检出** `1f47256af`）：rules 489/0 · lib 14305p/0f/41i · bin neocode 74/0；
  主树（含他窗 WIP）：lib 14307p/0f/41i · `check --all-targets` 0 error · lock-audit
  可疑 0。lib 较同夜 §8.3 基线 14336 少 29＝他窗 shield 叶子 crate 抽取移出（36 枚
  `#[test]`），非本窗。
