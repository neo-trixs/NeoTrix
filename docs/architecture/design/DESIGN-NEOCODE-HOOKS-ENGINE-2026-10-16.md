# DESIGN：neocode hooks 执行引擎（P0-1，W3-B10／B10）

> 状态：DESIGN（未开码）。前置：`nt_neocode_hooks`（33 事件＋matcher＋if-rule＋dedup，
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
