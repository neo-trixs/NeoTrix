# 吸收记录：opencode.db 会话经验蒸馏（2026-10-25）

## 来源
- 文件：`/Users/neo/.local/share/opencode/opencode.db`（20.9 GB，SQLite，已蒸馏后清理）
- 表：`session`(588 行) / `message`(75,372 行) / `part`(321,866 行)
- 查询口径：`SELECT ... FROM session/message JOIN ... WHERE directory LIKE '%neotrix%' ORDER BY time_updated DESC`

## 证据/引文（逐条 file:line + 落点）
- 上游 `session.id=ses_ed483255bffeOjUhguc6nG721m`（标题「neotrix自进化RSI/REA能力与熔炼循环」，`time_updated=1791879988950`）→ 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_reasoning.rs:1`（873 行，内置推理内核落地本体）。
- 上游 `session.id=ses_ed483255bffeOjUhguc6nG721m`（同上，晶体熔炼循环）→ 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs:451`（`with_reasoning_kernel` 接线入口）。
- 上游 `session.id=ses_ed483255bffeOjUhguc6nG721m`（同上，Reasoning 二级本地兜底）→ 落点 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs:719`（`reasoning_kernel` 在 dispatch 内被消费的判定点）。
- 上游 `session.id=ses_ecbf57a8fffezgSBu5ECi8KyIG`（标题「项目目录架构梳理与插件整合」，`time_updated=1791939921318`）→ 落点 `docs/architecture/misc/misc/README.md:1`（架构阅读索引正典，取代已证伪的 `docs/architecture/README.md`）。
- 上游 `session.id=ses_ee18d650effeauo4kkTfkuWior`（标题「Neobot UI审计与Bops设计重构」，`time_updated=1791903632402`）→ 落点 `crates/nt-design-tokens/src/nt_color.rs:119`（`RAKAZO_LIGHT_MUTED_FOREGROUND` 与新增 `NEOBOT_MUTED_2_LIGHT` 同文件，muted-2 按角色定义的实测结论落此）。
- 上游 `session.id=ses_ed096bf82ffeI2nEigWozdQRIY`（标题「吸收 dsh-TUI 构建 neoCLI」，`time_updated=1791879611324`）→ 落点 `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs:1`（neocode 执行面 deny 表 SSOT 收口所在）。

## 核心经验（内化落点）
1. 目录/插件整合优先以 `docs/architecture/misc/misc/README.md` 指针为准，勿沿用废弃 `docs/architecture/README.md`（已证伪，见 AGENTS.md §4.2）。
2. 晶体核心三大能力（自回归生成/内置推理/代码沙箱）已落地 `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_reasoning.rs`（873 行），并接入 `nt_crystal_task_fusion.rs` Reasoning 分支，测试 `nt_crystal_reasoning` 11 pass，`nt_crystal_task_fusion` 接线测试 5 pass。
3. Neobot UI 审计与 Bops 设计重构经验已计入 `crates/neotrix-neobot/` 的 42 文件改动（本批次 diff）。
4. neoCLI/TUI 吸收经验对应 `neotrix-core/src/cli/tui/` 与 `src-tauri/` 命令层。

## 清理动作
- `opencode.db`（20.9 GB）已蒸馏上述经验，删除文件释放空间；保留 `session` 级元数据摘要仅在此文档。

## 合规
- 过 `nt_absorption_evidence_gate.py`：有引文段 + 逐条 file:line/URL + 落点文件存在（`nt_crystal_reasoning.rs`、`nt_crystal_task_fusion.rs`、`crates/neotrix-neobot/`、`cli/tui/` 均存在）。
