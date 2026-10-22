# 交接：neobot / neocode 对标成熟产品缺陷批次（2026-10-22）

> 本窗定位：对 **neocode**（终端编码 agent）与 **neobot**（桌面/CLI agent）做代码面对标审计，
> 落地 6 项修复 + 1 份缺陷清单 + 8 条仍开项落账。
> 口径：所有断言都给 `file:line` 与复跑命令；未做的部分在 §4 写明原因，⛔ 不以「大概」充数。

---

## 1. 本窗做了什么（一句话）

把 neocode/neobot 对标 Claude Code / Codex CLI / OpenCode 的差距落成**可证伪的缺陷清单**，
并修掉其中 4 条 P0/P1（neocode 3 条 + neobot 2 条，含 1 条 P2 潜伏缺陷）与 1 条 P1 可观测缺口。

## 2. 改动清单（按文件线，全部已提交于 `67b207c9d`）

| 文件 | 改动 | 关键行 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs` | `mcp_call`/`mcp_list` 接真注册表（`crate::agent::tool::all_native_tools()`，执行走 `spawn_blocking`）；新增 `task` 工具（派发子代理）；流式回路三处回执改走 `tool_result_message`（修正参数序）；新增纯 helper 与 15 条回归锁 | 工具表 `:1223`；mcp 分支 `:1637`/`:1647`；task 分支 `:1656`；helper `:1711`/`:1780`；回执 `:1041`/`:1057`/`:1095` |
| `crates/neotrix-neobot/src/nt_tool_exec.rs` | 命令牢笼加固：解释器 `-c/-e` 载荷递归判定、`--flag=value` 选项值、`file://` URL、`$(...)`/反引号命令替换、`~`/`$HOME`/`${HOME}` 家目录展开；保留 grep 模式位放行 | 入口 `:207` |
| `crates/neotrix-neobot/src/nt_qwen_mm.rs` | `McpStdioSession::command_for`：`env_clear()` + `scrubbed_env(ws)` + 显式 env + `current_dir(ws)` | `:207` |
| `crates/neotrix-neobot/src/nt_mcp_bridge.rs` | 新增 `list_server_tools_in`（带工作区的发现路径）；`prime_tool_schemas` 增加 `workspace` 参数；`McpServerSpec.env`（显式凭据面）；新增端到端环境隔离测试 | `:36` / `:207` / `:267` / `:361` |
| `crates/neotrix-neobot/src/bin/neobot.rs` | 唯一生产调用方传 `cfg.workspace_dir` | `:1853` |
| `crates/neotrix-neobot/src/nt_agent.rs` | qwen MCP 会话加 `with_workspace` | 会话装配处 |
| `neotrix-core/src/l1_action/nt_tui_app.rs` | 新增 `/usage` 斜杠命令 + `NtUsageSnapshot` 落快照 + ctx 计量点亮 | `:518` / `:556` / `:784` / `:1394` |
| `crates/nt-neocode-rules/src/nt_neocode_gate.rs` | `UI_COMMANDS` 增加 `/usage`（与 TUI 单一事实源同表） | `:41` |
| `docs/architecture/misc/audit/NEOBOT-NEOCODE-PRODUCT-GAP-2026-10-22.md` | 本窗对标缺陷清单（能力矩阵 + 已修/仍开/已证伪 + 复跑命令） | 新增 283 行 |
| `TODO.yml` | 8 条仍开项落账（144 → 152 条）；`meta.total_items`/`updated_at` 同步 | 追加于文件尾 |

## 3. 证据（复跑命令 + 通过数 + 变异）

### 3.1 复跑（2026-10-22 08:29 实测）

> **数字出处（必标）**：以下通过数全部来自**主工作树**（共享树，**含他窗未提交 WIP**）
> ⇒ 属「主工作树参考数字」，**不是干净检出读数**；干净检出的权威值看 CI。
> 本窗的结论不依赖这些数字的绝对值，只依赖「改动前后同一口径都绿」。

```sh
cargo check -p neotrix --lib                      # Finished
cargo check -p neotrix-neobot --bins              # Finished
cargo test -p neotrix --lib nt_agent_exec         # 42 passed
cargo test -p neotrix --lib nt_tui_app::tests     # 108 passed
cargo test -p neotrix-neobot --lib nt_tool_exec   # 12 passed
cargo test -p neotrix-neobot --lib nt_mcp_bridge  # 17 passed
cargo test -p neotrix-neobot --lib                # 1349 passed / 1 ignored
cargo test -p nt-neocode-rules                    # 全绿
python3 plugins/scripts/ops/nt_molt.py --check    # rc=0（152 条在账）
bash plugins/scripts/ops/nt_worktree_gate.sh check  # rc=4（存量，见 §8.1）
```

### 3.2 变异证据（两份，均已当场还原并复验）

> 数字出处同 §3.1：**主工作树**参考数字（共享树含他窗 WIP），非干净检出读数。

| 变异 | 期望 | 实测 | 还原核验 |
|---|---|---|---|
| 摘掉 `cmd.env_clear()`（`nt_qwen_mm.rs`） | MCP 发现路径用例见红 | 红：`宿主环境必须清空、显式 env 必须保留：inherited=must-not-leak explicit=explicit-ok` | 已还原；`grep -c "mutation probe"` = 0；复跑 2 passed |
| 摘掉解释器载荷分支（`nt_tool_exec.rs`，`if false && payload_flag == ...`） | 牢笼用例见红 | 红：`解释器载荷里的区外路径必须判逃逸：bash -c 'cat /etc/passwd'` | 已还原；`grep -c "if false &&"` = 0；复跑 12 passed |

> 两个探针都是**当场**摘、当场还原、当场复跑，且不留在工作树（AGENTS「变异探针不得在工作树里停留」）。

### 3.3 提交

- `67b207c9d`（9 个文件，1519 insertions / 64 deletions）—— 临时索引提交，共享 index 未被扰动。
- 归属门：`bash plugins/scripts/check-commit-attribution.sh --commit 67b207c9d --declared <声明清单>` ⇒
  `SUMMARY rc=0 commit=67b207c9d declared=10 commit_files=9 undeclared=0 missing_lines=0 extra_lines=0`。
- `TODO.yml` 未进本提交：另窗在我编辑之后先行整文件提交了同一份内容（HEAD 已有 152 条且含本窗 8 条），
  ⇒ 工作树与 HEAD 无差异，提交时自然无内容（不是漏提交，见 §6.2 生存检查）。

## 4. 仍开项与未修原因（如实声明）

8 条已落 `TODO.yml`（id 见括号）：

| 缺陷 | 级别 | 未修原因 |
|---|---|---|
| neocode `permission_mode` 无生产写点（`neocode-permission-mode-unreachable`） | P1 安全 | 需新增界面入口，并先裁决「manual 档无交互提示时拒绝还是排队」——产品裁决 |
| neocode hooks 6/33 事件接线（`neocode-hooks-trigger-density`） | P1 | 27 个事件是明示留表；逐事件接还是退役需先有裁决口径 |
| neocode ACP 零消费（`neocode-acp-editor-unwired`） | P1 | 需选 ACP 版本与握手流程；`bin/nt_neocode.rs` 是他窗在途文件，本窗不动 |
| neocode `auto_compact` 死字段 + 无 `/compact`（`neocode-auto-compact-config-dead`） | P2 | 需在压缩流水线里加真开关并从配置同步（只加 setter 会变成新的零消费面） |
| neobot HTTP 无重试退避（`neobot-http-retry-backoff`） | P2 | 需先裁决可重试状态码与幂等策略，否则重试放大副作用 |
| neobot 取消信号到不了 MCP（`neobot-mcp-cancel-unwired`） | P2 | 需把令牌传进子进程等待循环并回收子进程，改动面比想象大 |
| neobot MCP 多图只留首图（`neobot-mcp-multi-image`） | P2 | `McpToolOutcome` 图像字段要改多张形状（跨 3 处调用方） |
| neobot `ui-contract.json` 9 个输出形状为 null（`neobot-ui-contract-outputs`） | P2 | 要从 Rust 侧真实返回结构导出 keys，并把 null 变成门红判据 |

另有 1 条**已存在的台账条目**与本窗观察重合，未重复登记：`neobot-approval-two-surfaces`
（两套审批队列并存；本窗补了代码面证据 `nt_review.rs:101` vs `bin/neobot.rs:1469`）。

## 5. 已证伪的陈旧行（不要照旧文档重做）

| 陈旧说法 | 代码面事实 |
|---|---|
| 「MCP 图像多模态没接」 | 已接：首图读回 `ImagePart` 并入下一轮请求（测试 `mcp_image_block_becomes_a_multimodal_part` 绿） |
| 「MCP 工具级开关只有 server 级」 | 执行面已按工具名过滤，CLI/HTTP/桌面三条路径都传了禁用表（`nt_http_engine.rs:355`/`:946`、`bin/neobot.rs:1732`/`:2003`、`desktop-ui/src/main.rs:1802`） |
| 「neocode 交互面没有用量」 | 本窗已补 `/usage` + ctx 计量 |
| 「子代理零调用方」 | 本窗已补 `task` 工具（`dispatch_subagents` 首次有生产调用方） |
| 「命令牢笼只挡绝对路径」 | 已扩到解释器载荷/选项值/file URL/命令替换/家目录展开 |

## 6. 风险与注意事项

### 6.1 行为变更（用户可见）

- **MCP 凭据不再从宿主环境继承**：必须写进 `mcp.json` 的 `env`（`Vec<(String,String)>`，JSON 形如
  `[["API_KEY","..."]]`）。升级后旧的「靠宿主环境变量带 token」的配置会失效，需要改配置。
- **MCP 子进程 cwd 固定到工作区**、环境被清空（仅保留白名单 + 显式 env）。

### 6.2 台账生存检查（已做）

- 提交后 `git show HEAD:TODO.yml` 逐条核对本窗 8 条 id ⇒ **8/8 命中**；
  `meta.total_items` = 152、`updated_at` = '2026-10-22'、`nt_molt.py --check` rc=0。

### 6.3 共享工作树与归属

- 本窗 6 个 `.rs` 文件的 mtime 在 03:05–03:16，是**上一窗限流前部分执行的修复代理**产出，
  不是他窗 WIP（本窗逐份读过 diff 并补齐了「发现路径环境隔离」这一处缺口）。
- 另窗在途、本窗**未动**的文件：`crates/neotrix-neobot/{Cargo.toml,nt_capability_canary.rs,nt_partial_json.rs,nt_web.rs}`、
  `crates/nt-neocode-rules/src/nt_neocode_markdown.rs`、`neotrix-core/src/bin/nt_neocode.rs`、
  `neotrix-core/.../agent/{mod.rs,nt_agent_tests.rs}`、`desktop-ui/parts/*`。
- HEAD 在本窗推进过 3 次（别窗提交 `7c13f3a42` / `f0aadaf15` / `0aba1755f`，其中含整文件 TODO.yml 提交）。
  ⇒ 本窗每次提交后都做了「生存检查」，未出现内容回退。

## 7. 下一窗建议

1. 先裁 `permission_mode`（P1 安全面）与 `auto_compact`（P2 配置面）：两条都在 neocode 侧，
   `bin/nt_neocode.rs` 若已无他窗在途，可一并做「CLI 旗标 + TUI 斜杠命令」两端。
2. `neobot-http-retry-backoff` 之前先写幂等裁决（写请求是否重试），否则实现方向会错。
3. `ui-contract.json` 的 9 个 null 建议**先修判据**（让 null 报红）再补数据，
   顺序反了就会出现「先补数据、后判据」⇒ 判据永远绿。

## 8. 收工自查

### 8.1 worktree 去向

`sh plugins/scripts/ops/nt_worktree_gate.sh check` 输出（2026-10-22 08:29 实测）：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
------------------------------------------------------------
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
--------------------------------------------------------------------------
/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/neobot-e2e-build | 8d658f884 | HEAD | 1 | 9102M | 0M | no
/Users/neo/Downloads/neotrix/.worktrees/exit-code-verify | 384be072d | HEAD | 2 | 83M | 0M | no
/Users/neo/Downloads/neotrix/.worktrees/full-cycle-phases | 47b3aaf34 | HEAD | 2 | 83M | 0M | YES
[worktree-gate] ℹ️  **主树**：308 处未提交 | target 67365M（**只报告，不影响退出码**）
[worktree-gate] worktree=3 个 | 合计 9268M | target 占 0M
[worktree-gate] 带未提交改动: 3 个 | 近3h有改动: 1 个
[worktree-gate] ⚠️  1 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 3 个 worktree 的未提交改动**不在任何提交里**：
[worktree-gate]      ⛔ /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/neobot-e2e-build
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/exit-code-verify
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/full-cycle-phases
[worktree-gate]    删它们必须先 patch 兜底（R-DISK-5）：sh plugins/scripts/ops/nt_worktree_gate.sh prune
[worktree-gate] 💾 兜底 patch 存量：22 个 / 26M（超7天未认领 17 个，认领后自行删除）
```

- 本会话**未新建** worktree ⇒ 无需 prune。上面 3 个 worktree 均为他窗产物
  （`full-cycle-phases` 近 3h 有活动 ⇒ 他窗在用，⛔ 不动）。
- 主树 308 处未提交 = 共享树里他窗的 WIP，⛔ 不代管。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `neotrix-core/.../agent/nt_agent_exec.rs` | MCP 真执行 + task 工具 + 回执参数序 | 已提交 `67b207c9d` |
| `crates/neotrix-neobot/src/nt_tool_exec.rs` | 命令牢笼加固 | 已提交 `67b207c9d` |
| `crates/neotrix-neobot/src/nt_qwen_mm.rs` | MCP 子进程环境/cwd 隔离 | 已提交 `67b207c9d` |
| `crates/neotrix-neobot/src/nt_mcp_bridge.rs` | 发现路径隔离 + `McpServerSpec.env` + 新测试 | 已提交 `67b207c9d` |
| `crates/neotrix-neobot/src/bin/neobot.rs` | 调用方传 workspace | 已提交 `67b207c9d` |
| `crates/neotrix-neobot/src/nt_agent.rs` | 会话加 `with_workspace` | 已提交 `67b207c9d` |
| `neotrix-core/src/l1_action/nt_tui_app.rs` | `/usage` + ctx 计量 | 已提交 `67b207c9d` |
| `crates/nt-neocode-rules/src/nt_neocode_gate.rs` | `UI_COMMANDS` 增 `/usage` | 已提交 `67b207c9d` |
| `docs/architecture/misc/audit/NEOBOT-NEOCODE-PRODUCT-GAP-2026-10-22.md` | 缺陷清单 | 已提交 `67b207c9d` |
| `TODO.yml` | 8 条落账 + meta 同步 | 已在 HEAD（另窗先行整文件提交同一内容，见 §3.3/§6.2） |
| `docs/sessions/2026-10/handoff-neobot-neocode-gap-2026-10-22.md` | 本交接件 | 本件（随本窗收尾提交） |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**4**（存量 3 个 worktree 未提交改动 + 主树他窗 WIP；⛔ 非本窗引入）
- 提交前是否跑过 `cargo check -p neotrix --lib` / `cargo check -p neotrix-neobot --bins`：**是**（08:29 实测，Finished）
- 是否有门红：`nt-no-star-noise.sh` 报 FAIL，但命中文件均为**存量/他窗**（`nt_agent.rs` 7 处、`nt_agent_exec.rs` 2 处等）；
  本窗**新增行**的装饰符号自检 = 0 命中（逐新增行扫描 8 个文件，脚本化核对）。
- `nt_lock_audit.py` ⇒ 0 处，rc=0。
- `check-doc-claims.sh --selftest` ⇒ SELFTEST ALL PASS，rc=0。

### 8.4 记录硬核验

- ☑ 关键动作当轮硬验：提交号用 `git show --stat 67b207c9d` 与 `git cat-file -t 67b207c9d` 核过
  （`git show` 输出 9 个文件、1519 insertions）；台账用 `git show HEAD:TODO.yml | grep -c` 逐条核。
- ☑ 时间戳实测：2026-10-22 08:29（`date` 现取）。
- ☑ 三载体对账：`TODO.yml`（`nt_molt.py --check` rc=0，152 条）／本交接件 §4（8 条 id 对应）／
  缺陷清单文档 §2.2/§3.2（同样 8 条）⇒ 零已完成滞留。
- ☑ 重章：本文写完即 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp <file>`，
  改后重 stamp 并 `verify` 得 rc=0。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| （待填） | | | | |

> 触发条件：本件 stamp 后由非作者窗抽 ≥2 条 §3/§5 硬断言复核（其中 ≥1 条否证式）。
> 未读前本件**不视为可采信**；本窗不自行充当读件人。

### 8.6 破损归属

- 本窗改动**未引入**编译/测试失败：`cargo check`（core lib / neobot bins）与 5 组定向测试全绿（§3.1）。
- 本窗**未触碰**他窗在途文件（清单见 §6.3），故无「代改他窗破损」情形。
- 观测到但**不代改**的 HEAD 既有项：另窗提交 `7c13f3a42` / `f0aadaf15` / `0aba1755f` 含整文件 `TODO.yml` 提交
  （曾使本窗 8 条落账一度不在 HEAD ⇒ 已在提交后做生存检查并确认 8/8 在 HEAD，见 §6.2）。
