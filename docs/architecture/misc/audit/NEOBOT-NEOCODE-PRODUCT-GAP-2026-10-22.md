# neobot / neocode 对标成熟产品缺陷清单（2026-10-22）

> **口径**：代码面实测。每条给 `file:line`；已修项给复跑命令与通过数；仍开项给 `TODO.yml` id。
> 竞品列只取公开能力形状（Claude Code / Codex CLI / OpenCode / Aider / Cline），
> 不声称逐版本复现，也不把竞品文档当成本仓判据。
> **不在本清单**：需要产品裁决的架构题（标"待裁决"）、真机桌面 e2e 的未覆盖格
> （见 `NEOBOT-EVOLUTION-ROADMAP-2026-10-21.md`），以及未在代码面证实的传闻。

---

## 0. 结论

- **neocode**：2 条 P0 已闭环（MCP 假能力、子代理不可达），1 条 P2 潜伏缺陷已修
  （工具回执参数序），1 条 P1 可观测已修（`/usage` + ctx 计量）。仍开 5 条 P1/P2。
- **neobot**：2 条 P1 安全已闭环（命令牢笼、MCP 子进程环境/cwd，且覆盖
  **调用**与**发现**两条路径）。仍开 4 条 P2。
- **证伪 3 条陈旧 open 行**：MCP 图像多模态（已接）、MCP 工具级开关（已接执行面）、
  `/usage` 不存在（本窗已补）。另有 1 条"子代理零调用"已由本窗闭环。

---

## 1. 能力矩阵（只列代码面可判的项）

| 能力 | Claude Code | Codex CLI | OpenCode | neocode | neobot |
|---|---|---|---|---|---|
| 交互式多轮 agent | 有 | 有 | 有 | 有 | 有 |
| 工具面（读写/搜索/命令） | 有 | 有 | 有 | 有（9 个） | 有 |
| 权限模式可选 | 有 | 有（sandbox + approval） | 有 | 部分（字段无生产写点） | 有（审批队列） |
| OS 级沙箱 | 有 | 有 | 无 | 无（工作区词法门） | 无（工作区词法门） |
| 上下文压缩 | 有（auto + `/compact`） | 有 | 有（`/compact`） | 部分（auto 恒开，无 `/compact`） | 不适用 |
| 子代理 | 有（Task，带工具） | 有 | 有 | 部分（`task` 仅文本） | 无 |
| hooks 生命周期 | 有（多事件） | 有 | 有 | 部分（6/33 接线） | 无 |
| MCP | 有 | 有 | 有 | 有（真执行） | 有 |
| 会话恢复/回滚 | 有 | 有 | 有 | 有（checkpoint/resume） | 有（CLI 导出/恢复） |
| IDE/ACP | 有 | 有 | 有 | 无（ACP 零消费） | 有（ACP serve） |
| 用量/成本 | 有 | 有 | 有 | 有（`/usage` 本轮） | 有（ledger） |
| 429/5xx 重试退避 | 有 | 有 | 有 | 未核 | 无 |

"未核"= 本窗没有找到可引用的代码证据，不写猜测。

---

## 2. neocode

### 2.1 已修（本窗）

#### N1 P0 `mcp_call` / `mcp_list` 曾是固定错误串（假能力）

- 修前：两个工具在工具表里照旧宣传，执行面直接返回
  `[mcp_call error] MCP registry not available`。
- 修后：真注册表 = `crate::agent::tool::all_native_tools()`；
  - `mcp_call` 分支：`neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs:1637`
  - `mcp_list` 分支：同文件 `:1647`
  - 纯 helper `format_mcp_list` / `call_mcp_with`：同文件 `:1711` 起
  - 执行走 `tokio::task::spawn_blocking`（stdio MCP 会等子进程，不能占 async 线程）
- 测试：`mcp_and_task_tool_tests` 15 条，含空注册表、未知工具、非法 JSON、
  执行错误透出、列表格式。

#### N2 P0 子代理面全仓不可达

- 修前：`NeoCodexAgent::dispatch_subagents`
  （`.../agent/nt_agent_subagents.rs:11`）零生产调用方；工具表没有 `task`。
- 修后：新增 `task` 工具
  - 工具表条目：`.../agent/nt_agent_exec.rs:1223`
  - 执行分支：同文件 `:1656`（`self.dispatch_subagents(...)`）
  - 参数解析 `parse_task_args`、结果格式化 `format_subagent_results`：同文件 `:1780` 起
- **诚实边界**：子代理请求体的工具面仍是空表
  （`.../nt_io_neocodex/subagent.rs:101` `tools: vec![]`）⇒ 子代理只能返回文本分析，
  不能读写文件或跑命令。工具描述已明说这一点，不构成"假能力"；与 Claude Code
  Task 的差距记在 `neocode-subagent-tool-surface`。

#### N3 P2 流式回路工具回执参数序反了

- 修前：`Message::tool(&denied, format!("call-{}", step))` 等两处把正文塞进
  `tool_call_id`，模型可见的 `content` 变成 `"call-N"`。
- 修后：统一走 `tool_result_message(step, body)`，三处回执
  （拒绝/规则拒绝/执行结果）分别在 `.../nt_agent_exec.rs:1041`、`:1057`、`:1095`。
- 回归：`流式回路拒绝与结果回执参数序正确`。

#### N4 P1 会话内看不到用量，ctx 计量条是占位

- 修前：`/usage` 不在 `UI_COMMANDS`；`set_context` 只有测试调用。
- 修后：
  - `UI_COMMANDS` 增加 `/usage`：`crates/nt-neocode-rules/src/nt_neocode_gate.rs:41`
  - `NtSlash::Usage` + 分发：`neotrix-core/src/l1_action/nt_tui_app.rs:518`、`:556`
  - `UiEvent::Finished` 落 `NtUsageSnapshot` 并点亮计量条：同文件 `:1394`
  - `/usage` 渲染：`usage_summary` 同文件 `:784`
- 测试：`nt_tui_app::tests` 108 条全绿，含空态与有数据两态。

**复跑**：

```sh
cargo check -p neotrix --lib
cargo test -p neotrix --lib mcp_and_task_tool_tests   # 15 passed
cargo test -p neotrix --lib nt_agent_exec             # 42 passed
cargo test -p neotrix --lib nt_tui_app::tests         # 108 passed
cargo test -p nt-neocode-rules                        # 全绿
```

### 2.2 仍开

#### N5 P1 权限模式没有任何生产写点

- `_set_permission_mode` 是唯一 mutator：
  `.../agent/nt_agent_session.rs:170`，全仓零调用方。
- 默认 `permission_mode = "auto"`（`.../agent/nt_agent_types.rs:102`），
  而 `policy_gate` 对 `Ask` 在 auto 下放行（`.../permissions.rs:40`）⇒
  **`shell` 实际无审批**；manual/plan 档从任何界面都选不到。
- 影响：与 Claude Code 的 plan/manual 模式对位缺失；安全面无法收窄。
- TODO：`neocode-permission-mode-unreachable`。

#### N6 P1 hooks 只接了 6/33 个事件（设计上留表，不是隐藏缺陷）

- 单一事实源：`crates/nt-neocode-rules/src/nt_neocode_hook_run.rs:130`
  （`wired_events()` 6 项：PreToolUse / SessionStart / SessionEnd /
  UserPromptSubmit / Stop / PostToolUse）。
- 其余 27 个事件"配了即装载期注记"，不会触发。
- 影响：PreCompact / SubagentStart / PermissionDenied / FileChanged 等事件
  配了也不生效；与竞品的全生命周期 hooks 有差距。
- TODO：`neocode-hooks-trigger-density`。

#### N7 P1 ACP 编辑器接入零消费

- `AcpServer::run_stdio`：`.../nt_io_neocodex/acp.rs:132`；
  唯一引用是 `.../nt_io_neocodex/mod.rs:18` 的 `pub use acp::*`。
- 影响：neocode 没有 IDE/编辑器 ACP 入口（neobot 侧的 ACP 是另一套实现，
  见 `crates/neotrix-neobot/src/bin/neobot.rs:2452`）。
- TODO：`neocode-acp-editor-unwired`。

#### N8 P2 上下文压缩配置是死字段，交互面也没有 `/compact`

- `NeoCodexConfig.auto_compact`：`.../agent/nt_agent_types.rs:26`，零读点。
- `ContextPipeline::push` 无条件调 `compact_if_needed`
  （`.../nt_io_neocodex/context.rs:93`）⇒ 压缩永远开，配置关不掉。
- `UI_COMMANDS` 无 `/compact`（`:41`）⇒ 交互会话只能等自动阈值，不能手动压。
- TODO：`neocode-auto-compact-config-dead`。

#### N9 P2 主循环轮数与上下文预算是硬编码

- `exec_agent` 固定 `react_loop(input, 4)`：`.../agent/nt_agent_exec.rs:643`。
- `ContextPipeline::new(100_000)`：`.../agent/nt_agent_types.rs:185`。
- `effective_steps` 已在 TUI 主会话用上（`nt_tui_app.rs:1596`），但上述两条
  仍是裸常量 ⇒ 成本上限不可配。
- TODO：并入 `neocode-auto-compact-config-dead` 的完成定义（同一处配置面）。

### 2.3 已证伪的陈旧行（不要再照文档重做）

| 陈旧说法 | 代码面事实 | 证据 |
|---|---|---|
| "MCP 图像块被丢弃，模型看不见图" | 已接：第一张图读回 `ImagePart` 并挂进下一轮请求 | `nt_mcp_bridge.rs:361` 起；测试 `mcp_image_block_becomes_a_multimodal_part` 绿 |
| "MCP 工具级开关只有 server 级" | 执行面已按工具名过滤，CLI/HTTP/桌面三条路径都传了禁用表 | `nt_http_engine.rs:355`、`:946`；`bin/neobot.rs:1732`、`:2003`；`desktop-ui/src/main.rs:1802` |
| "neocode 交互面没有用量" | 本窗已补 `/usage` + ctx 计量 | 见 N4 |
| "子代理零调用方" | 本窗已补 `task` 工具 | 见 N2 |

---

## 3. neobot

### 3.1 已修（本窗）

#### B1 P1 命令牢笼可被解释器载荷 / 选项值 / 命令替换绕过

- 入口：`crates/neotrix-neobot/src/nt_tool_exec.rs:207`
  （`command_escapes_workspace`）。
- 现在覆盖：
  - 解释器内联代码：`bash|sh|zsh|dash|ksh|python|python3 -c`、
    `perl|ruby|node -e`（`interpreter_flag`，递归判定载荷）
  - 选项值：`--file=/etc/passwd`（`long_option_value`）
  - 本地文件 URL：`file:///etc/passwd`
  - 命令替换：`$(...)` 与反引号（`substitution_bodies`，单引号内跳过）
  - 家目录展开：`~`、`$HOME`、`${HOME}`（`home_expansion`）
  - 搜索命令模式位仍放行：`grep "/etc/passwd" .` 不误报
- 测试：`nt_tool_exec::tests` 12 条全绿。
- 变异证据：临时摘掉解释器载荷分支 ⇒
  `interpreter_payloads_are_rechecked` 红（报
  `bash -c 'cat /etc/passwd'` 未判逃逸）；已立即还原。

#### B2 P1 MCP 子进程继承宿主环境与宿主 cwd

- 调用路径：`McpStdioSession::command_for`
  （`crates/neotrix-neobot/src/nt_qwen_mm.rs:207`）
  - `env_clear()` + `nt_tool_exec::scrubbed_env(ws)` + 显式 `env` + `current_dir(ws)`
- 调用装配：`call_mcp_tool`（`nt_mcp_bridge.rs:361`）传
  `.with_workspace(workspace)` 与 `spec.env`。
- 发现路径：`prime_tool_schemas`（`nt_mcp_bridge.rs:266`）新增 `workspace` 参数，
  走 `list_server_tools_in`（`:207`）⇒ 握手阶段同样清环境。
  唯一生产调用方已更新：`bin/neobot.rs:1853`。
- 配置面：`McpServerSpec.env`（`nt_mcp_bridge.rs:36`，`serde(default)`）——
  凭据必须显式配置，不再从宿主继承。
- 测试：
  - `test_session_command_is_scrubbed_and_workspace_rooted`（`Command` 级）
  - `list_server_tools_in_scrubs_inherited_env`（真实 mock server 端到端）
  - `nt_mcp_bridge` 17 条全绿。
- 变异证据：临时摘掉 `cmd.env_clear()` ⇒ 端到端用例红，报
  `inherited=must-not-leak explicit=explicit-ok`；已立即还原。

**复跑**：

```sh
cargo check -p neotrix-neobot --bins
cargo test -p neotrix-neobot --lib nt_tool_exec      # 12 passed
cargo test -p neotrix-neobot --lib nt_mcp_bridge     # 17 passed
```

### 3.2 仍开

#### B3 P2 HTTP 单跳，无 429/5xx 重试退避

- `post_json_to`（`crates/neotrix-neobot/src/nt_http_engine.rs:1196`）调一次
  `guarded_request`；全文件无 retry/backoff 循环（`sleep` 只出现在测试与其它轮询）。
- 影响：限流或瞬时 5xx 直接变成用户可见失败；竞品普遍有指数退避。
- TODO：`neobot-http-retry-backoff`。

#### B4 P2 取消信号到不了 MCP 调用

- `call_mcp_tool(..., timeout_ms)`（`nt_mcp_bridge.rs:361`）没有取消参数；
  单次调用最长 20s（`MCP_CALL_TIMEOUT_MS`，`:204`）。
- 影响：用户按停止后，正在跑的 MCP 子进程仍会走完超时；与本地 bash 的取消路径不一致。
- TODO：`neobot-mcp-cancel-unwired`。

#### B5 P2 MCP 多图只保留第一张

- `first_image_part`（`nt_mcp_bridge.rs:420`）只取首图；
  `call_mcp_tool` 返回单个 `image` 字段。
- 影响：MCP 工具返回 N 张图时，模型只看到第 1 张（其余落盘但不可见）。
- TODO：`neobot-mcp-multi-image`。

#### B6 P2 `ui-contract.json` 有 9 个输出形状没声明

- 9 处 `outputs/*/keys = null`：`ping`、`get_surfaces`、`pet_asset`、`pet_list`、
  `pet_pick`、`pet_presence`、`pet_wander`、`updater_keygen`、`updater_sign`。
- 影响：契约门只能判入参漂移，出参改了没人发现（桌面端解析可能静默失效）。
- TODO：`neobot-ui-contract-outputs`。

#### B7 P2 两套审批队列并存（待裁决）

- 工具调用审批：`approval_decision_for(finding_id)`（`nt_agent.rs:2168`、`:2318`），
  CLI 面 `neobot approvals ...`（`bin/neobot.rs:1469`）。
- 面板/评审队列：`pending_reviews`（`nt_review.rs:101`），CLI 面
  `neobot review ...`（`bin/neobot.rs:3176`）。
- 两者都活着，语义有重叠；目前没有裁决"操作者该看哪一个"。
- TODO：`neobot-approval-two-queues`（完成定义先写裁决，再谈合并）。

### 3.3 已证伪的陈旧行

| 陈旧说法 | 代码面事实 | 证据 |
|---|---|---|
| "MCP 多模态只有第一张，且没接" | "只第一张"是真的（见 B5）；"没接"是假的，已接 `ImagePart` | `nt_mcp_bridge.rs:361`；测试绿 |
| "MCP 工具级开关只有 server 级" | 执行面已按工具名过滤，三条路径均传禁用表 | 见 §2.3 |
| "命令牢笼只挡绝对路径" | 已扩到解释器载荷/选项值/file URL/命令替换/家目录展开 | 见 B1 |

---

## 4. 未一并修复的原因（如实声明）

- **N5 权限模式**：需要新增一个界面入口（TUI 斜杠命令或 CLI 旗标）并决定
  "manual 档没有交互提示时是拒绝还是排队"；这是产品裁决，不是局部接线。
- **N7 ACP**：需要选定 ACP 版本与编辑器侧握手流程，且 `nt_neocode.rs`
  当前是他窗在途文件，本窗不动。
- **B3 重试**：需要先定"哪些状态码可重试、重试几次、是否对写请求幂等"，
  否则重试会放大副作用。
- **B7 两套审批**：先裁决语义，再合并；直接删一套会丢功能。

---

## 5. 复跑与取证命令

```sh
# neocode
cargo check -p neotrix --lib
cargo test -p neotrix --lib mcp_and_task_tool_tests
cargo test -p neotrix --lib nt_agent_exec
cargo test -p neotrix --lib nt_tui_app::tests
cargo test -p nt-neocode-rules

# neobot
cargo check -p neotrix-neobot --bins
cargo test -p neotrix-neobot --lib nt_tool_exec
cargo test -p neotrix-neobot --lib nt_mcp_bridge
cargo test -p neotrix-neobot --lib            # 1349 passed / 1 ignored
```

本清单所有"仍开"项均为只读代码面判定；未运行竞品，也未把竞品行为当判据。
