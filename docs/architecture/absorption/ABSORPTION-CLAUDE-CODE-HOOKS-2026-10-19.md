# claude-code hooks 对账熔炼 — 2026-10-19：决策面兼容臂（exit 2／决策双形状）落地裁定

> **输入**：用户裸 URL `https://github.com/anthropics/claude-code`（2026-10-19 投喂）。
> **主目标**：以 claude-code 为对照物，收口 neocode hooks 引擎（`docs/architecture/design/DESIGN-NEOCODE-HOOKS-ENGINE-2026-10-16.md` §D8）的上游兼容缺口。
> **方法**：URL-only 熔炼（NTS-B10）——raw 主路径 `raw.githubusercontent.com` 取许可/README/CHANGELOG；官方 hooks 参考 `code.claude.com/docs/en/hooks` 实读（与 `docs.anthropic.com/en/docs/claude-code/hooks` 实测同页）；**双轮独立取证**——首轮全仓侦察（codeload 快照）＋二轮逐条**原句核证**（二轮修正 3 点，见 §4）。
> **许可判据（硬）**：根 `LICENSE.md`（raw 直读）全文＝"© Anthropic PBC. All rights reserved. Use is subject to Anthropic's Commercial Terms of Service" ⇒ **专有、无代码使用授权**（非 AGPL、非任何开源许可）⇒ 本记录及落地**仅取文档级机制语义，零逐字代码搬运**（与 `crates/nt-neocode-rules/src/nt_neocode_hook_run.rs` 头注同律）。
> **本篇关键增量**：裁定并落地**命令决策臂 C1＋C2**（§3）；C3／C4 挂起；登记 4 类剩余偏差（§4）。

---

## §1 源与取证

| # | 源 | 形态 | 许可（raw 实测） | 取证级 |
|---|---|---|---|---|
| 1 | `anthropics/claude-code` | CLI 本体＝混淆 npm 包；仓内＝`README`／`CHANGELOG.md`（9197 行）／`examples/`／`plugins/`／`mods/`（**无 `docs/`**） | **专有**（`LICENSE.md` 原文，"All rights reserved"） | ①raw 直读＋codeload 快照（1614 文件，落 `$TMPDIR`，未入库）②官方文档页两轮原句核证 |

关键 URL：许可原文 `https://raw.githubusercontent.com/anthropics/claude-code/main/LICENSE.md`（注：根许可是 `LICENSE.md`，裸 `LICENSE` 404）；hooks 参考 `https://code.claude.com/docs/en/hooks`。
hooks 材料可用度排序：官方文档页（主述）＞ `CHANGELOG.md`（变更史）＞ `examples/hooks/bash_command_validator_example.py`、`plugins/hookify|security-guidance`、`mods/`（示例与内置插件）。

## §2 对账（2026-10-19）

### 2.1 已对齐 8 项（两侧证据）

| # | 项 | 上游 | 我方 |
|---|---|---|---|
| 1 | 33 事件枚举＋cadence＋matcher 字段 | 文档事件表 | `nt_neocode_hooks.rs` `HookEvent` 33 项＋逐项断言 |
| 2 | 超时表 600/30/60＋30/10/1.5s cap | 文档 Common fields | `nt_neocode_hook_run.rs` 逐项同值 |
| 3 | SessionEnd 1.5s 共享预算＋launch 跳 mcp_tool | 文档 | `session_start_launch_skips_mcp()`＋deadline 摊余 |
| 4 | `if` 子命令匹配（strip `VAR=`、`$()`、反引号） | 文档 Bash `if` 表 | `IfRule::matches`（用例逐条对齐） |
| 5 | matcher 精确/列表/mcp 模式 | 文档 | `Matcher::classify` 等 |
| 6 | HTTP：POST 事件 JSON、2xx 空 body＝Silent、非 2xx＝失败、64KiB | 文档 | `nt_hook_exec`（**另加不跟重定向**，比上游严） |
| 7 | env 插值白名单机制 | `allowedEnvVars` | `interpolate_env_vars`（§D8.11） |
| 8 | `once` 仅 skill frontmatter | 文档 | `once_honored_in` |

### 2.2 语义差异 5 项（有意保留，不改）

1. `allow`：上游＝免权限提示；我方＝不阻断（本仓无权限提示面）。
2. 未列 env 变量：上游＝空串静默；我方＝解析期拒＋发射期 fail-closed（更严）。
3. 插值语法：上游＝`$VAR`∪`${VAR}`；我方＝仅 `${VAR}`。
4. 多 hook：上游＝并行＋precedence 合并；我方＝顺序发射＋deny 短断。
5. `if` 不可判定：上游＝fail-open 照跑；我方＝fail-closed 跳过。

### 2.3 上游有·我方无（gap 与裁定）

| # | gap | 裁定 |
|---|---|---|
| 1 | **exit 2＝阻断**（我方原＝fail-open 按无裁决） | **本批落地**（C1，§3） |
| 2 | **决策 JSON 双形状**（`hookSpecificOutput.permissionDecision`；顶层 `decision:"block"`） | **本批落地**（C2，§3） |
| 3 | `ask`／`defer`／`updatedInput` 三态与参数改写 | 未支持（到即注记「未支持」；假承诺律） |
| 4 | `asyncRewake` 执行面（后台跑＋exit 2 唤醒＋stderr 注入下一轮） | **挂起 C3**（需「下一轮送达」锚点；枚举已在表） |
| 5 | `${tool_input.*}`（上游 stdin 与 mcp_tool `input` 均有） | **挂起 C4**（前置＝先定我方 Pre/Post payload 字段；§D8.9 改登记为「上游已有真 gap」） |

有意非目标（记录在案，不算缺口）：prompt/agent handler 型、通用字段 `continue/systemMessage/updatedToolOutput/additionalContext`、事件接线 6/33（无消费不建）。

### 2.4 C3/C4 前置清单（2026-10-19 侦察，非裁定）

**C3 asyncRewake**（上游：后台跑＋exit 2 唤醒，stderr（空则 stdout）作 system reminder 注入下一轮）：
- 现状（grounded）：枚举在 `nt_neocode_hook_run.rs:46`（`AsyncRewake`）；执行面仅 `Async`＋`SessionStart` 兑现（`nt_hook_exec.rs:560-568` spawn 分离线程、`Launched` 行、**join handle 即丢**——无结果回收）；config 面 `async` 仅 bool（`nt_neocode_config.rs:619-621`「AsyncRewake v2.1 前不产出」）⇒ 今日配置无法声明 rewake。
- 前置锚点（三条缺一不可）：①内部异步 hook 结果回收通道（线程→会话队列；现无）；②宿主「下一轮」注入点（neocode Exec/Run 委派为独立进程调用＝无共享轮次；TUI 会话有轮次——需先钉「rewake 注记注入到哪个宿主面」）；③config schema（`async` 模式值扩展）。
- 开放问题：exit 2 之外的终态语义；与 onFailure＝Block 的交互（异步下无阻断面）；ledger 行形状（Launched→终态补行 vs 单行）。
- 建议切分（不预设）：C3a＝内部异步结果回收＋终态行（无送达面，先做「看得见」）；C3b＝送达面接线（依赖②定锚）。

**C4 模板插值 `${tool_input.*}`**（上游：stdin JSON 含 `tool_name`＋`tool_input` 对象；mcp_tool `input` 支持 `${tool_input.*}` 代入）：
- 现状（grounded）：Pre payload＝`{"event":"PreToolUse","tool"}`（`nt_neocode.rs:1077`）；Post payload＝`{"event","tool","exit_code"}`（:1096-1101）——**均无工具入参**；入参以扁平串走 `HookToolCtx.tool_args`（Exec＝命令串；Run＝goal 串），仅供 `if` 匹配，不入 payload。
- 前置锚点：①定 payload `tool_input` 字段形状（对象 vs 现扁平串；Exec 是否拆 cmd/args；Run 的 goal 映射）；②截断律（64KiB 同律）；③代换点与安全（mcp_tool `input` 的 `${tool_input.<path>}` 点路径代入；失败＝fail-closed 注记，与 `${VAR}` 插值同律的先例见 §D8.11）。
- 开放问题：点路径语法子集（数组下标？缺键＝空串还是失败）；`tool_input` 与现有 `hook_event` 注入的共存顺序。

## §3 落地：命令决策臂 C1＋C2（实现面＝`neotrix-core/src/l1_action/nt_hook_exec.rs`）

终版规则表（command 型；§D8.12）：

| 退出码 | stdout | 结果 |
|---|---|---|
| `2` | 不参与（上游「仍读不可覆写」；本仓决策面下不读等价） | **`Deny`**（reason＝stderr 首非空行；空＝缺省文案） |
| 非 0 非 2 | 含显式决策 | **该决策**（上游「ignores the exit code, fields alone decide」） |
| 非 0 非 2 | 无/非决策 | `Failed`＋`Silent`（非阻断；v1 律保持） |
| `0` | 首行决策 JSON | 该决策（形状见下） |
| `0` | 空/未知/坏 | `Silent`（+注记）；空＝无噪声 |

接受形状（additive）：本仓 `{decision:"allow"|"deny",reason?}`；上游 `hookSpecificOutput.permissionDecision`＝allow/deny（reason←`permissionDecisionReason`）、顶层 `decision:"block"`→Deny；**deny 优先**（上游 precedence deny＞defer＞ask＞allow）；`ask/defer`→`Silent`＋Failed 注记「未支持」。

落地证据（变异探针/绿数/提交号）：见 `docs/sessions/2026-10/handoff-neocode-waveA-complete-2026-10-17.md` §27（同批 2026-10-19）。

## §4 二轮核证修正与剩余偏差

修正（首轮 → 二轮原句核证）：

1. exit 2 时 stdout **仍被读**（"still reads the JSON output fields, but they can't override the block"）——首轮记「忽略」不准确；本仓决策面下不读与上游等价（阻断恒生效，无其他可消费字段）。
2. 非 2 非零＋合法 JSON ⇒ **字段裁决**（"Claude Code ignores the exit code, and the fields alone decide"）——首轮记「仅提示」不准确；已并入 C1 终版规则表。
3. `WorktreeCreate`／`WorktreeRemove` 任何非零退出＝该动作失败——本仓对应事件未接线，登记备查。

剩余偏差（有意，记录）：①解析取**首行**（v1 律）vs 上游**整段单对象**＋多行启发式；②纯文本 stdout：上游「非失败」，我方 `Failed`＋注记；③`UserPromptSubmit`/`SessionStart` 等的纯文本 stdout 注入 context：未兑现（我方不注入）。
