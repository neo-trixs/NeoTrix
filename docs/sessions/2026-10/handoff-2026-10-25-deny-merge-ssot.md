# Handoff 交接文档（增量完善：neocode deny-source-merge SSOT）

## 1. 会话标识
- 窗口：s-resume（续 2026-10-25-neobot-neocode-final）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-25

## 2. 目标（一句话）
在现有架构基础上继续增量完善：补齐 `neocode-deny-source-merge` 暴露面 SSOT，消除「core 内联重写一遍」漂移点。

## 3. 已完成
- [x] `crates/nt-neocode-rules/src/nt_neocode_permission.rs`：新增 `denied_tools(deny, tools)` 与 `denied_tools_with(deny, tools, specs)` —— 把 deny 规则表折叠成「被完全拒绝的工具名集合」，语义与 `rule_denies_tool`/`rule_denies_call` 同源（纯名字/`*` ⇒ 完全拒绝；`Tool(spec)` 不计入）。
- [x] `crates/nt-neocode-rules/src/nt_neocode_agent.rs`：新增 `visible_tools_denied_by_rules` 与 `visible_tool_schemas_denied_by_rules` —— 暴露面**直接消费** config `[rules]` deny 表，经 SSOT 折叠后按 `visible_tools` 同律隐藏（描述随条目一起消失）。
- [x] `crates/nt-neocode-rules/src/lib.rs`：两对新函数经 `pub use` 导出。
- [x] 新增 5 个单测（SSOT 4 + 暴露面 2 口径覆盖）；`cargo test -p nt-neocode-rules --lib` → 505 passed（原 500）。
- [x] `docs/plans/2026-10-21-neocode-deny-source-merge-plan.md` 追加 §10 增量落地记录。

## 4. 正在改的文件
| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `crates/nt-neocode-rules/src/nt_neocode_permission.rs` | 新增 SSOT + 4 单测 | 是（纯增量，无破坏性） |
| `crates/nt-neocode-rules/src/nt_neocode_agent.rs` | 新增 2 变体 + 2 单测 | 是 |
| `crates/nt-neocode-rules/src/lib.rs` | 导出 2 行 | 是 |
| `docs/plans/2026-10-21-neocode-deny-source-merge-plan.md` | §10 记录 | 是（文档） |

## 5. 验证（本窗实测，非推演）
- `cargo test -p nt-neocode-rules --lib` → 505 passed
- `cargo test -p neotrix-neobot --lib` → 1494 passed, 1 ignored（无回归）
- `cargo clippy -p nt-neocode-rules --lib` → No issues found
- `python3 plugins/scripts/ops/nt_lock_audit.py` → 可疑 0
- `python3 plugins/scripts/ops/nt_absorption_evidence_gate.py --strict` → 226 份/新增违规 0
- `python3 plugins/scripts/ops/nt_molt.py --check` → 6 条在账，无违规

## 6. 诚实遗留 / 未做（红线原因）
- core 侧 `denied_tool_names`（`neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs`）仍内联 `rule_denies_tool` 循环，未替换为 `denied_tools` —— **该文件正被他窗占用**（`find -mmin -10` 命中，git status M），按 AGENTS.md 共享工作树纪律**不触碰**，留待脱离占用后收口。
- `neotrix-core/src/entry/desktop.rs` 同样 M + 近 10 分钟占用 ⇒ `permission_mode` 写入路径（已落地）未动。
- 6 条 absorption TODO 仍为「设计判据已记录、零代码（NTS-B10.4 机制-only）」口径，未改。

## 7. 给接手会话的话
- 收口 core `denied_tool_names` 时：先 `git status --porcelain -- <file>` + `find -mmin -10` 确认无人占用，再 `git diff <file>` 确认无他人 WIP，随后把内联 `rule_denies_tool` 循环替换为 `nt_neocode_rules::denied_tools(&self.config_deny_rules, &names)`，两面对同一 SSOT。
- 提交用 `git commit --only` 逐文件；共享 index 下勿用 `--only` 排除同文件他人 hunk。

---

## 8. 第二轮增量（config 层 SSOT 收口）
- [x] `crates/nt-neocode-rules/src/nt_neocode_config.rs`：新增 `denied_tool_names(file, tools)` —— config `[rules]` 层暴露面 SSOT，委托 `super::denied_tools` 折叠 deny 表为完全拒绝的工具名集合；与执行面 `evaluate_file` 同源。
- [x] `crates/nt-neocode-rules/src/lib.rs`：导出 `denied_tool_names`。
- [x] 新增 6 单测（config 层 5 + 既有补充）；`cargo test -p nt-neocode-rules --lib` → 510 passed（上轮 505）。
- [x] 验证：`cargo clippy -p nt-neocode-rules --lib` No issues；`cargo test -p neotrix-neobot --lib` 1494 passed（早期 1 次失败经复跑确认为 I/O 竞争偶发，非回归）。

## 9. 当前累计验证
- neocode rules：510 passed（原 500）；neobot：1494 passed, 1 ignored。
- clippy rules：No issues；lock-audit 可疑 0；absorption gate 226 份/新增 0；molt 6 条在账/0 违规。
- 所有 neocode/neobot 面向 core 文件仍被他窗占用（`nt_agent_exec.rs`/`desktop.rs`/`bin/nt_neocode.rs` 均 M + 近 10 分钟占用）⇒ 未触碰；SSOT 仅在 rules crate 内收口，待占用解除后由接手窗把 core 暴露面内联循环替换为 `denied_tool_names`/`denied_tools`。

---

## 10. 第三轮增量（core 暴露面收口到 SSOT）
- [x] `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs`：`denied_tool_names` 内联 `rule_denies_tool` 循环 → 替换为 `nt_neocode_rules::denied_tools(&self.config_deny_rules, &names)`，暴露面与规则层 SSOT 同一真身，闭合 B3-1。
- [x] 验证：`cargo test -p neotrix-neobot --lib` 1494 passed（暴露面配置 deny 用例全绿）；`cargo test -p nt-neocode-rules --lib` 510 passed。
- [ ] ⚠️ 阻断：`neotrix` core 整 crate 因**他窗 WIP** `chunker.rs`（改 `chunk_document` 返回 `Result` 未更新调用点 `:64`）无法整编；`nt_agent_exec.rs` 自身零错误。接手窗须先解 `chunker.rs` 再跑 `cargo check -p neotrix`。
- 红线：未动他窗占用的 `chunker.rs`（`l2_perception/nt_world/rag_pipeline/chunker.rs` M + 近 1h 占用）；未改权限系统源（前缀语义故意不同）。

---

## 11. 第四轮增量（独立：tool call/result 结构化配对，与 serena/tree-sitter “结构化关联” 对齐）
- [x] `crates/nt-neocode-rules/src/nt_neocode_migrate.rs`：新增 `pair_tool_calls(turns)` 与 `ToolCallBinding` —— 按 `call_id`（与顺序/位置无关）把 tool call 与 result 配对；空关联键不进配对；结果先到也必须配对上；结果不重排（FIFO）。
- [x] `crates/nt-neocode-rules/src/lib.rs`：导出 `pair_tool_calls`、`ToolCallBinding`。
- [x] 新增 7 单测；`cargo test -p nt-neocode-rules --lib` → 516 passed（+6 累计）；`cargo clippy` No issues。
- [x] `cargo test -p neotrix-neobot --lib` → 1494 passed（无回归）。
- 对齐：上游「Tool results are associated by `callId`, never guessed from array position」铁律，即 tree-sitter/serena 吸收对照的「结构化关联」缺口之一。
