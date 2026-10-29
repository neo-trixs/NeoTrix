# 吸收批次 24（2026-10-26）：pi-purge · bend · electrobun · claude-bughunter · ego-lite

> NTS-B10 URL-only 熔炼 · 化为已有（B10.2）· 未克隆上游。许可已逐仓核实（下表）。
> 本仓硬规：⛔ 禁止向 GitHub 推送源码 ⇒ 只吸收「设计判据」，落点全部在仓内文件。

## §0 来源与许可裁决（NTS-B10.4）

| 上游 | 许可 | 语言 | 规模 | 核机制 |
|---|---|---|---|---|
| [ZiChuanLan/pi-purge](https://github.com/ZiChuanLan/pi-purge) | MIT | JS | 367★ | `/purge` 会话级切换 system prompt：stock / trimmed / persona-only；off 时零改写、零磁盘读 |
| [bendlang/bend](https://github.com/bendlang/bend) | Apache-2.0 | TS | 24k★ | 用 **laws + proofs** 机械化校验「AI 是否正确实现了 prompt」；强类型+纯度+线性 ⇒ 编译到 C 级/GPU |
| [blackboardsh/electrobun](https://github.com/blackboardsh/electrobun) | MIT | TS | 13k★ | Bun 默认运行时 + Zig/ObjC/C++ 平台层；solution-in-a-box 打包/更新/发布桌面应用 |
| [elementalsouls/Claude-BugHunter](https://github.com/elementalsouls/Claude-BugHunter) | MIT | Py | 5.3k★ | 自包含 skill bundle：83 skills / 15 commands / **681 disclosed-report patterns**（433 条已逐条引证）覆盖 24 类漏洞 |
| [citrolabs/ego-lite](https://github.com/citrolabs/ego-lite) | MIT | JS | 19.5k★ | 面向 AI agent 的浏览器：**共享已登录浏览器态**（cookie/会话）给 Codex/Claude Code |

## §1 逐条熔炼映射（「化为已有」判定）

| 上游 pattern | 我仓节点 | 判定 |
|---|---|---|
| pi-purge「会话级 prompt 源切换 + 关闭即零副作用」 | `nt_crystal_dialogue.rs` 会话 persona / `nt_persona.rs` | **设计判据吸收**：晶体觉醒的 persona 注入须是**可撤销且默认零副作用**——off 态不得改写任何 prompt、不得读盘。 |
| pi-purge「status 显示上一轮**实际**改了什么」 | `nt_self_regulation.rs` G1/G3 报告 | **强确认**：判据须回显真实变化而非声称变化（与「报 PASS 比报东西更危险」同律）。 |
| bend「laws + proofs 机械化校验 AI 实现」 | `nt_self_regulation.rs` `StalledProbeTracker` + `reason_passes()` | **吸收为已有**：晶体不变量（G1 去重/G2 停滞/G3 收敛）即「law」，每组测试即「proof」；已配变异实证（见 §3）。 |
| electrobun「solution-in-a-box + 默认 Bun」 | ADR `ADR-RUST-PYTHON-SEAM-2026-10-15.md` | **已裁决不跟进**：Bun 已判（语言分工 ADR 明确「Bun/Go/Zig/BAML 均已裁决，不重议」）⇒ design-only。 |
| claude-bughunter「681 disclosed-report patterns 逐条引证」 | `nt_absorption_evidence_gate.py` / `plugins/scripts/security-wiring-baseline.txt` | **方法论吸收**：漏洞模式库的价值在「**逐条可引证**」而非条数；本仓吸收门已要求 file:line/URL 逐条可核。 |
| ego-lite「共享已登录浏览器态给 agent」 | `nt_web_access.py` / `check-base-url-guard.py` | **设计登记 + 安全反向吸收**：复用登录态能跳过登录，也会**放大凭证外泄面**；本仓 base-url 门与凭证处理须显式覆盖该场景。 |

## §2 落地（file:line，仓内真实文件）

- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_self_regulation.rs` —— G1/G2/G3 不变量即「laws」，测试即「proofs」（bend 判据）。
- `neotrix-core/src/l5_cognition/nt_crystal_core/evolution.rs` —— `StalledProbeTracker`（G2 探针）真实接入 `record_cycle`。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs` —— 会话 persona 注入点（pi-purge 判据：可撤销、off 零副作用）。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_persona.rs` —— persona 层。
- `plugins/scripts/ops/nt_absorption_evidence_gate.py` —— 引文完整性门（bughunter 判据：逐条可引证）。
- `plugins/scripts/ops/check-base-url-guard.py` —— base-url 门（ego-lite 场景：登录态复用的凭证面）。

## §3 证据/引文

- 源：pi-purge README "With it off, nothing changes — no prompt rewrite, no disk reads. pi behaves exactly as if the extension were not installed."（https://raw.githubusercontent.com/ZiChuanLan/pi-purge/main/README.md）
- 源：bend README "With laws, intents can be more precise than natural language. With proofs, we can mechanically verify the AI implemented our prompts correctly."（https://raw.githubusercontent.com/bendlang/bend/main/README.md）
- 源：claude-bughunter README "681 disclosed-report patterns (433 now individually cited & auditable) across 24 core vulnerability classes"（https://raw.githubusercontent.com/elementalsouls/Claude-BugHunter/main/README.md）
- 源：ego-lite 仓库页 "built for sharing your logged-in browser state with your AI agents, like Codex or Claude Code"（https://github.com/citrolabs/ego-lite）
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/evolution.rs:163` —— `StalledProbeTracker` 结构体（本批 G2 落地）
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/evolution.rs:270` —— `record_cycle` 内 `stalled_probe.observe(score_after)` 真实接线
- 落点：`plugins/scripts/ops/nt_absorption_evidence_gate.py:1` —— 引文门（判据来源）

## §4 变异实证（bend「proof」判据）

- 变异 A：摘掉 `record_cycle` 里的 `stalled_probe.observe(...)` ⇒ `g2_probe_fires_in_real_record_cycle_path` **转红**（证明接线真实，非装饰）。
- 变异 B：`prev.to_bits() == score.to_bits()` 换回 `==` ⇒ `g2_nan_does_not_silently_reset_stall_counter` 与 `g2_nan_then_progress_still_resets` **转红**（证明 NaN 位相等是必需的）。
- 双变异均**已还原**，终态 6/6 例通过。

## §5 结论

- **吸收**：pi-purge（可撤销 prompt 注入 + 真实回显）、bend（不变量=law / 测试=proof）、bughunter（逐条可引证纪律）、ego-lite（凭证面反向设计判据）。
- **design-only**：electrobun（Bun 已裁决，不重议）— 记入对照，不作为本批动作。
- 未引入任何外部依赖、未克隆上游源码。
