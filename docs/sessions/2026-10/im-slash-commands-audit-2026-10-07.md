# 审计报告：IM/stop、`edit_of`、桌面斜杠指令、`nt_smoke.sh`（2026-10-07）

只读调查，未改任何代码、未 git commit。

---

## 1. IM `/stop` 兑现状态

**现状**：IM 侧 `/stop` 的**管道已接通、兑现仍缺并发**。`nt_channel_serve.rs` / `nt_channel_dispatch.rs` 单线程串行跑轮 ⇒ `/stop` 被读到时本轮已结束，生产恒落 `NothingToStop` 分支（如实回「没有可停的轮次」）。TODO `~1258`（「IM 的 `/stop` 兑现」）与 `~918` 仍有效；TODO `~676` 还挂了「`/stop` 回执措辞拍板」决策项。

**证据**：
- `crates/neotrix-neobot/src/nt_channel_serve.rs:18-24,236-241` — 串行循环，`/stop` 排到本轮结束后才读；
- `crates/neotrix-neobot/src/nt_channel_dispatch.rs:35-55,239` — 停止信号登记表 + 三态已接上（②③），但 `:478`「登记表在生产 IM 上几乎总是空的」；
- `crates/neotrix-neobot/src/nt_channel_cmd.rs:124-133` — `/stop` 回执说明同步阻塞；`parse("/stop")` 测试 `:275` 仍在。
- 设计依据 `docs/architecture/DESIGN-CHANNEL-DISPATCH.md` §11（有界 worker 池）已入库（最近提交 `a8e13bac` 重锚行号）。

**是否已修**：否。兑现需调度改并发（worker 池 / async）+ nt_agent stop hook（`nt_agent.rs:506-563` 已有 `StopToken` 参数可接）。

**最小工作量**：架构级 —— 按 DESIGN-CHANNEL-DISPATCH.md §11/§13 把跑轮线程化/有界池化，IM 拦截点已在 `nt_channel_dispatch.rs:399`；预计 1 个聚焦切片 + 回归测试（现有 `:1185-1207,1643-1733` 夹具已就位）。

**是否需授权**：是。IM 网关注发路径改动 + 跨 crate 行为变更，属产品/架构决策；另 TODO `~676` 的回执措辞是需人拍板项。

---

## 2. `edit_of` 语义与 schema

**现状**：三段已接通（TODO `~773` 所述）：`OutboundMessage.edit_of: Option<String>`（`nt_channel.rs:133`）→ outbox payload 可选键 `edit_of`（`nt_channel_dispatch.rs:845-860`，缺省键照发）→ Telegram 适配器读它走 `editMessageText` 并记账 `SendOutcome`（`nt_channel_telegram.rs:1004-1081,2099+`）。但调用方（`deliver_result`/`sweep_pending`，`nt_channel_dispatch.rs:874,938,891,964`）填的是**用户入站消息 id** ⇒ bot 不能编辑用户消息 ⇒ 平台回 `message to edit not found`，每次都先失败一次再降级。TODO `~680`「`edit_of` 真正生效」未完成，「`edit_of` 传用户消息 id 问题仍在（#6）」属实。

**证据**：
- `crates/neotrix-neobot/src/nt_channel.rs:126-130` — 文档明写「一个仍未闭合的事实」；
- `crates/neotrix-neobot/src/nt_channel_dispatch.rs:880-891,964` — `origin_message`（用户消息 id）直接进 `edit_of`；
- 无 `nt_store` schema 变更痕迹：`rg edit_of` 仅命中 `nt_channel*.rs` 三件。

**是否已修**：否， P1 未动。

**最小工作量**：占位消息流程 —— 补发时先发一条占位并在 `nt_store`（`nt_store_channels.rs` outbox 行或新列）落**它自己的** message_id，再把该 id 喂给 `edit_of`；需 schema 迁移 + 两个调用点改值 + 降级回归测试。约半天到一天的定点改动。

**是否需授权**：否/低。纯 crate 内语义修复，但涉及 outbox schema 变更，建议先在 TODO `~680` 下挂设计说明再动。

---

## 3. 桌面端斜杠指令（`Neo/neobot`）

**现状**：TODO `~918` 说的「桌面聊天不解析斜杠指令（走 `neobot_run_stream`）」在 `Neo/neobot` 仓**已修**：`neobot_run_stream` 入口先 `intercept_local_command`（`apps/neobot-desktop/src/nt_commands/nt_cmd_run.rs:401,691`），命中走 `nt_channel_cmd::parse`/`local_reply`，`/stop` 真调 `signal_run_cancel`（`:431`，另一 IPC，天然并发 ⇒ 真停）；`/new` 如实说不支持。测试 `tests/nt_smoke_slash_cmd.rs`、`tests/nt_smoke_cancel.rs` 锁字节。

**但注意**：本仓 `neotrix/apps/neobot-desktop` 是**另一套更小的桌面壳**（`src/api.rs`/`commands.rs`，`neobot_agent_run` 等），全仓无 `run_stream`、无停止令牌接线、无斜杠解析 —— 若 TODO 指的是 neotrix 自家桌面壳的聊天框，该缺口在此壳里**以"不存在"形式存在**（该壳连聊天+run-stream IPC 都没有）。

**是否已修**：`Neo/neobot` 已修；`neotrix` 桌面壳没有对应功能面，TODO 不适用 / 需改写。

**最小工作量**：若要让 neotrix 桌面壳具备订阅式聊天+`/stop`，需把 `nt_channel_cmd::parse`/`local_reply` 接到其 run 入口 + 停止令牌注册 —— 参照 `Neo/neobot nt_cmd_run.rs:389-450` 的切片，中等（一到两个切片）。

**是否需授权**：跨仓（`Neo/neobot` ≠ `neotrix`）或 neotrix 壳新功能 ⇒ 需要主人授权/拍板。

---

## 4. `nt_smoke.sh` 6 步编排

**现状**：脚本存在 —— `scripts/ops/nt_smoke.sh`（245 行，2026-09-29 入库提交 `e06a5c2d`）。6 步：内存门 → `cargo test -p neotrix-neobot --lib` → 壳测试 `neobot-desktop` → `npm run typecheck` → `npm run selftest` → `cargo check -p neobot-desktop --all-targets` → 第 6 步 IPC 键名 `nt_ipc_keys.py`。TODO `~679` / `~1258` 的「6 步编排从未整体执行过」**仍有效**。

**证据**：仓库内无任何执行痕迹 —— `target/nt-smoke/` 仅存在于 `Neo/neobot/target/nt-smoke`（那是旧仓构建产物，含 `nt_smoke_*` 二进制）；主仓 `neotrix` 无对应目录、无日志、CI workflow（`ci.yml` 等 10 个）均未引用 `nt_smoke`；`CONTRIBUTING.md:82` 仅把 `nt_smoke_*.rs` 当测试命名约定提及。

**是否已修**：否。脚本已入库，但从未被整体执行。

**最小工作量**：跑一遍 `sh scripts/ops/nt_smoke.sh`（先 `nt_mem_gate.sh`），把输出落 `docs/sessions/` 或目标 `target/nt-smoke` 存档；失败则逐项修。运行本身即"修"的大部分。

**是否需授权**：否。纯本地验证命令（离线、不启 Tauri 运行时），注意内存门 `nt_mem_gate.sh` 非 0 时禁止起构建。

---

## 本 session 可做的最小子集

1. `sh scripts/ops/nt_mem_gate.sh; echo $?` —— 先过内存门，记录结果。
2. `sh scripts/ops/nt_smoke.sh` 一次整跑，留存输出 ⇒ 验证 §4。
3. 若想最小推进 §2：只做「占位消息 message_id 落库」的设计草案（写进 TODO `~680` 下或 `docs/sessions/`，不动代码）。
4. §1（IM `/stop` 并发）与 §3（桌面壳斜杠）：仅写执行方案交主人拍板，不动代码。
5. 修订 TODO 的陈旧行：`~918`（「桌面聊天不解析斜杠指令」在 Neo/neobot 已修为可真停）与 `~1258`（脚本已入库但未跑通）的措辞对齐现状。
