# neobot / neocode 剩余仍开项 —— 本轮落地与方案（2026-10-22）

> 本文件是 `NEOBOT-NEOCODE-PRODUCT-GAP-2026-10-22.md` 的后续。口径同前：代码面实测，
> 给 `file:line`；方案类只出设计，不动代码（除 B6 的判据收紧，见 §1）。
> 改动文件仅 `plugins/scripts/ops/nt_ui_contract.py`，未碰 `neotrix-core/**`、
> `crates/**`、`.github/workflows/ci.yml`、`TODO.yml`、`plugins/scripts/gate-registry.tsv`，
> 未跑 cargo。

---

## 1. 已落地：B6 `ui-contract.json` 出参未声明判据收紧（P2，最可做）

### 1.1 任务定位
- 消费契约的真源门= `plugins/scripts/ops/nt_ui_contract.py`（`--check --strict` 是 CI 一步，
  见 `.github/workflows/ci.yml:956`）。
- 旧判据（`J12 ipc_output_drift`）只比对「已提交契约 vs 现算契约」两份 `keys` 集是否相等
  （`judge_output_drift`，`nt_ui_contract.py:1185`）。对 `keys = null` 的命令**完全看不见**：
  真源改了出参形状，只要两边都仍是 `null`，`null != null` 判等通过，门仍绿 —— 即
  「报 PASS 却结构上不可能失败」的盲点（背景 B6 描述的就是这个）。

### 1.2 做了什么（判据收紧，不补数据）
- 新增 **J13 `ipc_output_undeclared`**（`nt_ui_contract.py:1233`）：`outputs.{cmd}.keys = null`
  且出参类型是对象（`serde_json::Value`）⇒ blocking，点名命令名。
- 关键边界（防「修不掉的红」）：`success` 是**标量**（`Option<usize>` / `Option<f64>` /
  `&'static str`）时，`keys = null` 是**如实声明**（标量没有键集，不是缺陷），只记
  `info`（`ipc_output_scalar_null`，`nt_ui_contract.py:1266`）不判红。
- 接入 `cmd_check`（`nt_ui_contract.py:1299`）：未声明的对象出参点名并入 `out_findings`，
  让 `--check --strict` 退出码为 1；`--check` 的 FAIL 文案区分「漂移 N 条 + 未声明 M 条」。
- 同步更新模块 docstring 判据清单（`nt_ui_contract.py:39`）。

### 1.3 实际命中（真实的 9 处里，落进 desktop-ui 契约的 8 处）
背景 B6 列的 9 个命令中，`pet_presence` **不在** `desktop-ui/ui-contract.json` 的 `outputs`
段（它不是 `#[tauri::command]`，属于 `crates/neotrix-neobot` 的 `nt_pet_presence` 插件，
不在本门消费面）。落进契约的 8 处 `keys = null`：

| 命令 | success 类型 | J13 判定 |
|---|---|---|
| `get_surfaces` | `serde_json::Value`（对象） | **blocking 未声明** |
| `pet_asset` | `serde_json::Value`（对象） | **blocking 未声明** |
| `pet_list` | `serde_json::Value`（对象） | **blocking 未声明** |
| `updater_keygen` | `serde_json::Value`（对象） | **blocking 未声明** |
| `updater_sign` | `serde_json::Value`（对象） | **blocking 未声明** |
| `pet_pick` | `Option<usize>`（标量） | info 如实声明，不红 |
| `pet_wander` | `Option<f64>`（标量） | info 如实声明，不红 |
| `ping` | `&'static str`（标量） | info 如实声明，不红 |

即门现在**红 5 + info 3**，而非盲点期的「全绿」。5 个对象命令的补数据（从 Rust 真返回
结构导 `keys`，不手写猜）是另一个代码任务，**本轮按背景 ⛔ 约束未硬凑数据**。

### 1.4 变异证据（先证能失败，再证活态）
- **旧门盲点实证**：合成最小树，命令 `get_surfaces` 经 `serde_json::to_value(&struct)`
  返回对象（静态派不出 keys）。把底层 `assemble_v1` 改成 `assemble_v2`（真实出参形状变了）
  ⇒ `judge_output_drift` 条数 = **0**（旧门仍 PASS），而 `judge_output_undeclared` 对
  `get_surfaces` **点名 blocking**。盲点已实证闭合。
- **新门牙实证**：把一条已声明的对象出参（`chat_send`）`keys` 置 `null` ⇒ J13 点名
  `chat_send`，未声明条数从 5 变 6（真实 5 + 变异 1）。
- **不误报实证**：活态真实契约里 63 条已声明命令 `chat_send` 等**均不被点名**；3 条标量
  只 info 不 blocking（不会造成修不掉的红）。
- **夹具自证**：`--selftest` 新增夹具 H（对象出参 `real_cmd_obj` 必红、标量 `real_cmd_scalar`
  只 info、有 json! 的 `real_cmd` 不误报），**31/31 PASS**（原 29/29，加 2 项新 + 修掉
  我误产生的重复夹具 G）。

### 1.5 落台账
- `desktop-ui/ui-contract.json` 未改（它是生成物，且 ⛔ 不补数据）。
- `git status` 本窗只动 `plugins/scripts/ops/nt_ui_contract.py`（1 file changed, +89/-2）。
- 真实清单当前 `--check --strict` 退出码 1（因 5 条对象出参未声明，**预期红**）；补数据
  任务另开（不在本窗范围）。CI 在该任务落地前会因本门收紧而红，属「判据变严」的正常
  一次性代价，已在门里写明修法（从 Rust 导 `keys` 后 `--update` 重生成）。

---

## 2. 方案（只设计，不动代码）：B3 HTTP 单跳、无 429/5xx 重试退避

### 2.1 现状（代码面）
- 单跳入口：`post_json_to`（`crates/neotrix-neobot/src/nt_http_engine.rs:1196`）一次
  `guarded_request`，无 retry 循环。`guarded_request`（`nt_http_engine.rs:1088`）是逐跳
  重定向复核，只处理 3xx 跟随，对 429/5xx 直接透传为 `NtBotError::Engine`。
- `sleep` 仅在测试与轮询（行 2180/2207/2728 等），生产请求路径无 backoff。
- 已有超时（`timeout_ms`）与出网守卫（`nt_base_url_guard`、逐跳重定向复核）。

### 2.2 幂等策略裁决（待产品/安全拍板后实现）
1. **可重试状态码**：仅 `429 Too Many Requests` + `5xx`（503/502/504 瞬时）。不含 4xx 客户端错。
2. **不可重试**：`401/403`（凭据问题，重试无意义）、`400/422`（请求体错，重试放大）、
   `404`（资源不存在）。
3. **写请求一律不重试**：当前 HTTP 全是 POST 到 chat/embed 端点（读模型输出），无副作用
   写操作；但为向前兼容，约定「重试只用于 GET 与幂等 POST（chat completion）」，若未来
   出现非幂等 POST（如计费/提交）必须显式标记 `idempotent=false` 排除。
4. **退避曲线**：指数退避 + 全抖动（避免惊群），上限封顶（如 base=400ms、factor=2、
   max=8s、最多 4 次），尊重 `Retry-After` 头（取 `Retry-After` 与本地上限的较小值）。
5. **可取消**：重试循环必须每个回合检查 `StopToken`（`crate::nt_cancel::StopToken`，
   HTTP 流已在 `nt_http_engine.rs:413` 用该 token 做中途取消），取消立即返回
   `NtBotError::Cancelled`，不发起下一跳。
6. **可观测**：每次退避记一条 info（第几次、reason、等多少 ms），不吞错误；全部重试
   耗尽量后把最后一次的真实错误透出（保留原始 status + body 头若干字符）。
7. **落点建议**：在 `post_json_to` 内包一层 `retry_with_backoff`（纯函数 + 注入
   `sleep`/`now` 以便单测），不动 `guarded_request` 的守卫语义。单测用合成故障服务端
   验证：429→重试→成功、5xx 超限→透传、取消→中途收手。

### 2.3 为何本轮不动
需要产品裁决「哪些写路径算非幂等」与「重试上限是否要可配置」。直接加无关裁决的代码
会把副作用放大到计费/提交类端点，违背背景 §4.3「重试会放大副作用」。故只出方案。

---

## 3. 方案（只设计，不动代码）：B4 取消信号到不了 MCP 调用

### 3.1 现状（代码面）
- `call_mcp_tool(..., timeout_ms)`（`crates/neotrix-neobot/src/nt_mcp_bridge.rs:361`）
  无取消参数；最长 `MCP_CALL_TIMEOUT_MS`（`:204`）；内部 `McpStdioSession::run_request`
  （`nt_qwen_mm.rs:271`）spawn 子进程 → 握手 → 等 `id=2` 回包（循环到 `deadline`）。
- 取消手段**：超时后 `kill_and_reap`（`nt_qwen_mm.rs:552`）杀子进程；中途**只查 deadline**，
  不查外部 `StopToken`。用户按停止 → `signal_run_cancel`（`nt_channel_dispatch.rs:263`）
  翻 `StopToken`（`nt_qwen_mm.rs` 的等待循环完全不读它）。
- 本地 bash 取消路径已接 `StopToken`（HTTP 流、`nt_turn_assist` 看门线程
  `nt_turn_assist.rs:180`），MCP 路径不一致。

### 3.2 令牌怎么进等待循环（设计）
1. `call_mcp_tool` 加参数 `stop: Option<&StopToken>`，透传给 `McpStdioSession::call_tool`
   → `run_request`。
2. 等待循环（当前 `nt_qwen_mm.rs:369` 的 `loop`）每个回合除查 `deadline` 外，新增
   `if stop.map(|t| t.is_cancelled()).unwrap_or(false) { kill_and_reap(&mut child);
   return Err(McpSessionError::Cancelled{...}) }`。`recv_timeout(remain)` 的 `remain` 取
   `deadline` 与「取消轮询间隔」的较小值，保证取消延迟有上界（如 100ms）。
3. `McpSessionError` 加 `Cancelled { tool }` 变体，`Display`/`Error` 实现同其它变体
   （参考 `nt_qwen_mm.rs:90` 起）；`call_mcp_tool` 把它转成 `NtBotError::Cancelled`，
   与 HTTP 取消同一条落库逻辑（`nt_error.rs:30`）。

### 3.3 取消时如何杀子进程（设计）
- 当前 `run_request` 持有 `child: std::process::Child`（`nt_qwen_mm.rs:280`）。
  `kill_and_reap`（`child.kill()` + `child.wait()`，`nt_qwen_mm.rs:552`）已能杀。
- 取消分支直接复用它；**不引入新进程组**：现有单次调用 spawn 一个子进程、调完即
  `wait_for_exit` 收尸（`nt_qwen_mm.rs:559`），生命周期是「一次调用 = 一个子进程」，
  杀该 `Child` 即可，无需 `killpg`。
- 边界：若子进程已自行退出（`exited_ok`），取消分支直接返回 `Cancelled` 不重复 kill
  （`kill` 在已退出进程上是 no-op，但先判 `try_wait().is_ok()` 更稳）。

### 3.4 调用方接线（设计）
- 桌面/CLI 调用 `call_mcp_tool` 处（`desktop-ui/src/main.rs` 的 MCP 分支、
  `bin/neobot.rs:1853` 附近）把当前 turn 的 `StopToken` 传进去。
- 单测：复用 `nt_qwen_mm` 既有 mock server 套路，注入一个「永远不回 id=2」的服务端，
  跑 `call_tool(stop)` 并在 150ms 后 `stop.cancel()`，断言返回 `Cancelled` 且子进程
  被 reap（进程表不再有该 pid）；对照「不传 stop」的超时路径仍走 `Timeout`。

### 3.5 为何本轮不动
需要改 `nt_mcp_bridge.rs` + `nt_qwen_mm.rs` + 两处调用方，且涉及子进程生命周期——
属跨文件改动，超出本窗「只动一个门脚本」的授权。方案已可开做。

---

## 4. 现状复核（代码面，逐条）

| 项 | 背景判语 | 复核结论 | 证据 |
|---|---|---|---|
| **N5** 权限模式无生产写点 | 仍开 | **仍开** | `_set_permission_mode` 唯一定义 `nt_agent_session.rs:170`，全仓零调用方（`rg` 仅命中定义）；默认 `permission_mode="auto"`，`policy_gate` 对 `Ask` 在 auto 下 `permissions.rs:40` 放行 ⇒ shell 实际无审批；`manual/plan` 无任何 UI 入口可选。需产品裁决入口。 |
| **N6** hooks 只接 6/33 | 仍开（设计留表） | **仍开** | `wired_events()` 仍返回 6 项（`nt_neocode_hook_run.rs:130`：PreToolUse/SessionStart/SessionEnd/UserPromptSubmit/Stop/PostToolUse）。其余 27 事件配了不触发。代码与设计一致，仍是 open。 |
| **N7** ACP 编辑器接入零消费 | 仍开 | **仍开** | `AcpServer::run_stdio`（`nt_io_neocodex/acp.rs:132`）的唯一引用是 `acp.rs:18` 的 `pub use acp::*` 与测试；无任何生产调用路径把它注册成 neocode 的编辑器入口。 |
| **N8** 自动压缩配置是死字段 | 仍开 | **已闭（背景过期）** | 2026-10-22 已接线：`NeoCodexConfig.auto_compact` 经 `nt_agent_types.rs:186`（`context.auto_compact = config.auto_compact`）同步进 `ContextPipeline`；`compact_if_needed_if_enabled`（`context.rs:105`）在 `false` 时完全不压缩。`/compact` 显式动作仍未单独提供，但「配置关不掉」这一具体缺陷已不存在。背景 §2.2 N8 的「零读点」描述已失效。 |

### 4.1 复核结论的可用性
- N5 / N6 / N7 三条仍开，且都需要**产品裁决**（入口形态 / 事件取舍 / ACP 版本握手），
  不是局部接线，本窗不动。
- **N8 在背景 GAP 文档里被标记为仍开，但代码面已是闭合态** —— 这是一条**陈旧 open 行**
  （同轮已证伪的第 3 类），建议从 `neobot-auto-compact-config-dead` 任务里划掉「配置死字段」
  子项，只保留「缺 `/compact` 显式命令」这一残项（如需）。

---

## 5. 交付小结

### 5.1 实际改动（file:line）
- `plugins/scripts/ops/nt_ui_contract.py`
  - `:1233` 新增 `judge_output_undeclared`（J13 判据，含标量/对象分流）
  - `:1299` 在 `cmd_check` 接入 J13（未声明点名 + 区分漂移/未声明 FAIL 文案）
  - `:39` docstring 判据清单补 J13
  - `:1435` selftest 夹具 H（对象红 / 标量 info / 有 json! 不误报）；顺带修掉误产生的
    重复夹具 G（原 29/29 → 现 31/31 PASS）

### 5.2 变异证据
- 旧门盲点：真实出参改变但两边皆 `null` ⇒ `judge_output_drift`=0（PASS）；J13 点名
  `get_surfaces`（blocking）。**盲点已实证闭合。**
- 新门牙：已声明 `chat_send` 置 null ⇒ J13 点名，未声明 5→6。
- 不误报：63 条已声明不点名；3 标量只 info。
- 门自证：`--selftest` 31/31 PASS。

### 5.3 没做到的与原因
- **未补 9 处（实际 8 落在契约，含 5 个对象）的 `keys` 数据**：需逐个从 Rust 真返回
  结构导键集，工作量大且易错，背景 ⛔ 明示「只做判据收紧 + 落台账，不要硬凑数据」。
  ⇒ 真实清单 `--check --strict` 当前退出码 1（5 条对象未声明），属判据变严的预期一次性
  代价；补数据另开任务（从 Rust 导 `keys` → `ui-contract --update` 重生成）。
- **B3 / B4 未改代码**：只出方案（§2 / §3），因涉及 `nt_http_engine.rs` /
  `nt_mcp_bridge.rs` + `nt_qwen_mm.rs` 跨文件改动与产品裁决，超出本窗授权。
- **N5 / N6 / N7 未动**：仍开，需产品裁决，非局部接线。
- `pet_presence` 不在 `desktop-ui` 契约的 `outputs` 段（非 `#[tauri::command]`），
  背景 B6 列它属口径偏差，本报告已澄清，不计入门的 8 处命中。
