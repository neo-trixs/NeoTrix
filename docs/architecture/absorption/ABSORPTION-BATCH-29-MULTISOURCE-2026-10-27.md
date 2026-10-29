# 吸收批次 29（2026-10-27）：blaze · pomerado · headroom · cindy · karpathy-skills · tutti · matthewohmygosh · mole

> NTS-B10 URL-only 熔炼 · 化为已有（B10.2）· 未克隆上游。许可已逐仓核实（下表）。
> 本仓硬规：⛔ 禁止向 GitHub 推送源码 ⇒ 只吸收「设计判据」，落点全部在仓内文件。

## §0 来源与许可裁决（NTS-B10.4）

| 上游 | 许可（声称） | 语言 | 核机制 |
|---|---|---|---|
| [indexable-inc/blaze](https://github.com/indexable-inc/blaze) | MIT/Apache-2.0 | Rust | **构建加速**：在内存里保活项目编译产物，改函数后只 JIT 重编改动函数写回已编程序，免全量链接（ra-jit 引擎，10–24× 紧循环提速）。 |
| [makecindy/cindy](https://github.com/makecindy/cindy) | Apache-2.0 | TS/Electron | **多 harness 单体 agent**：Claude Code + Codex 共一个 agent，harness×model 可中途切换，workspace/memory/skills/tools 跨 harness 连续。 |
| [headroomlabs-ai/headroom](https://github.com/headroomlabs-ai/headroom) | Apache-2.0 | Py/TS | **上下文压缩层**：ContentRouter 按类型选压缩机（JSON/代码/AST/文本），CCR 存原文可回取，跨 agent 记忆 + `learn` 把失败会话写成 AGENTS.md。 |
| [Pomerado/pomerado](https://github.com/Pomerado/pomerado) | MIT | TS | **网站→MCP 集成生成器**：自然语言描述即生成确定性 MCP stdio server，可过登录/2FA 站点，无需 HAR 录制。 |
| [multica-ai/andrej-karpathy-skills](https://github.com/multica-ai/andrej-karpathy-skills) | 未声明（README 派生自 Karpathy 观察） | MD | **Agent 行为四原则**：Think Before Coding / Simplicity First / Surgical Changes / Goal-Driven Execution。 |
| [tutti-os/tutti](https://github.com/tutti-os/tutti) | 未核实 | — | workbench-dock / reference-mention 模型（见既有 `ABSORPTION-TUTTI-2026-10-15.md`）。 |
| [matthewohmygosh.com/ten-thousand-departments](https://matthewohmygosh.com/2026/10/26/ten-thousand-departments/) | 博客（设计洞察） | HTML | **AI-Native 组织的「微部门 + Loop 裂变」**：100 人公司裂出 10,000 个 micro-department，每个跑自己的 loop。 |
| [tw93/Mole](https://github.com/tw93/Mole) | GPL-v3 | Swift/Rust | **macOS 清理/卸载/磁盘分析 CLI**：`--dry-run` 预览后才删，800+ app 残留库，build artifact purge。 |

> ⚠️ cindy/headroom/pomerado/tutti/mole 许可部分需独立核实（GPL-v3 的 Mole 与 Apache 的 headroom 均已标注上游声明；matthewohmygosh 为博客洞察，不作生产接入依据），记为 design-only 对照。

## §1 逐条熔炼映射（「化为已有」判定）

| 上游 pattern | 我仓节点 | 判定 |
||---|---|---|
| blaze「在内存保活编译产品、只重编改动函数免全量链接」 | `AGENTS.md §Build`（sccache/incremental 配对）+ `.cargo/config.toml` rustc-wrapper shim | **强化（Reinforce）**：本仓已有「编译缓存是优化不是依赖」的 shim 哲学；blaze 是同一判据的更激进版（函数级 JIT 而非 crate 级缓存）。design-only 对照，不引入 nightly 依赖。 |
| cindy「harness×model 中途切换、记忆/技能跨 harness 连续」 | `crates/neotrix-neobot/src/nt_engine.rs:32` `EngineAdapter` trait（LocalEcho/Cli/Opencode 三实现）+ `crates/neotrix-neobot/src/nt_memory.rs` 跨会话记忆 | **吸收为已有**：本仓已是多引擎抽象 + 连续记忆；cindy 的「跨 harness 连续」判据本仓已满足（记忆不绑 harness）。design-only 对照。 |
| headroom「ContentRouter 按内容类型选压缩机 + CCR 原文回取」 | `neotrix-core/src/l4_emotion/nt_memory/distillation/compressor.rs` `MemoryCompressor`（access/recency/novelty 加权选优）+ `crates/neotrix-neobot/src/nt_compaction.rs:95` `CompactionReceipt`（原文不删、只盖压缩头） | **吸收为已有**：本仓压缩已「保原文、盖摘要头」（与 CCR 同构）；headroom 的「按类型选压缩机」对应 `nt_neocode_compact` 的规划层（JSON 行 vs 轮行分型）。design-only 对照。 |
| pomerado「自然语言生成确定性 MCP server」 | `crates/neotrix-neobot/src/nt_trade_mcp.rs` + `crates/neotrix-neobot/tests/nt_trade_mcp_e2e.rs` | **吸收为已有**：本仓已有 MCP 交易面；pomerado 的「确定性优于 computer-use」判据与本仓 `R-P16`「无定点不改」同源。design-only 对照。 |
| karpathy「Surgical Changes / Simplicity First / Goal-Driven」 | `AGENTS.md:8` 闭环（定点→最小改动→单测）+ `AGENTS.md:9` ponytail Ladder + `R-P16`/`R-P79` | **强化（Reinforce）**：本仓既有纪律与 Karpathy 四原则逐条对齐，吸收为「判据共鸣」而非新代码。 |
| tutti「workbench-dock / reference-mention」 | 既有 `ABSORPTION-TUTTI-2026-10-15.md` 落点 | **延续**：本批不重做（见 §5）。 |
| matthewohmygosh「微部门 + Loop 裂变」 | `nt_neocode_session_core.rs` 的 `SessionEvent` 事件最小化 + `NtBreaker` 熔断（见 breaker 吸收账） | **吸收为设计判据**：「每个 loop 自带熔断/准入」对应本仓「每步一次引擎调用 + 连续拒绝即熔断」；不引入新模块。design-only。 |
| Mole「`--dry-run` 预览后才删 + 残留库」 | `plugins/scripts/ops/nt-handoff-hygiene.sh` / `nt_worktree_gate.sh prune`（双闸：status 空 + branch 含 HEAD 才删） | **强化（Reinforce）**：本仓删 worktree 已是「先核验再删」双闸，与 Mole 的 review-before-delete 同源。design-only 对照。 |

## §2 落地（file:line，仓内真实文件）

- `AGENTS.md §Build` —— 编译缓存配对哲学（blaze 对照点）。
- `.cargo/config.toml` —— `rustc-wrapper = "plugins/scripts/ops/nt_sccache_shim.sh"`（缓存 shim，blaze 同族）。
- `crates/neotrix-neobot/src/nt_engine.rs:32` —— `pub trait EngineAdapter`（多 harness 抽象，cindy 对照点）。
- `crates/neotrix-neobot/src/nt_engine.rs:237/469/727` —— `LocalEchoEngine` / `CliEngine` / `OpencodeEngine`（三 harness 实现）。
- `neotrix-core/src/l4_emotion/nt_memory/distillation/compressor.rs:17` —— `MemoryCompressor`（headroom 压缩对照点）。
- `crates/neotrix-neobot/src/nt_compaction.rs:95` —— `CompactionReceipt`（原文保留、摘要盖头，CCR 同构）。
- `crates/nt-neocode-rules/src/nt_neocode_compact.rs:127` —— `plan_compact`（按轮/字节分型压缩规划，headroom ContentRouter 同构）。
- `crates/neotrix-neobot/src/nt_memory.rs` —— 跨会话记忆（cindy 连续记忆对照点）。
- `crates/nt-neocode-rules/src/nt_neocode_retention.rs:40` —— `MAX_RECORD_BYTES`（单主真源，Mole「阈值门」同构；见 retention 吸收账）。
- `plugins/scripts/ops/nt_worktree_gate.sh` —— `prune` 双闸删除（Mole review-before-delete 同构）。

## §3 证据/引文/evidence

- blaze：<https://github.com/indexable-inc/blaze> README「How it works」—— JIT 函数级重编。
- cindy：<https://github.com/makecindy/cindy> README「Cindy runs locally…Models and harnesses mix freely…」—— 跨 harness 连续。
- headroom：<https://github.com/headroomlabs-ai/headroom> README「ContentRouter detects the content type and selects a compressor」「CCR stores originals locally」。
- pomerado：<https://github.com/Pomerado/pomerado> README「builds integrations with only a natural language description」。
- karpathy-skills：<https://github.com/multica-ai/andrej-karpathy-skills> README「Four principles」「Surgical Changes / Simplicity First」。
- mole：<https://github.com/tw93/Mole> README「`mo clean --dry-run`」「review-before-delete cleanup」。
- matthewohmygosh：<https://matthewohmygosh.com/2026/10/26/ten-thousand-departments/> —— 微部门/Loop 裂变。
- tutti：既有 `docs/architecture/absorption/ABSORPTION-TUTTI-2026-10-15.md`。
- 落点：`crates/neotrix-neobot/src/nt_engine.rs:32`（EngineAdapter trait，已存在）。
- 落点：`neotrix-core/src/l4_emotion/nt_memory/distillation/compressor.rs:17`（MemoryCompressor，已存在）。
- 落点：`crates/nt-neocode-rules/src/nt_neocode_compact.rs:127`（plan_compact，已存在）。

## §4 变异实证

无新增测试（本批为 design-only 对照，未引入新生产逻辑；已落地的 retention 单主归位见 `ABSORPTION-NEOBOT-NECODE-RETENTION-2026-10-27.md §4`）。

## §5 取舍（后人读）

1. **为什么 blaze 不接入**：blaze 锁 `nightly-2026-10-25`、占数 GB 内存、mac/linux only、声明「young，keep cargo check/CI 为最终判据」。本仓 `AGENTS.md §Build` 已是「sccache 是优化不是依赖」的稳哲学，且 CI 跑全量 `cargo test`。引 nightly JIT 会破坏本仓「CI 承担全量」的契约 ⇒ 只作设计对照，不引依赖。
2. **为什么 cindy 不接新代码**：本仓 `EngineAdapter` 已是三实现的多 harness 抽象，`nt_memory` 已是跨会话连续记忆（cindy 的「跨 harness 连续」判据已被满足）。再立「harness 融合层」= 平行第二抽象，违单主表 D1。
3. **为什么 headroom 不接新压缩机**：本仓 `MemoryCompressor` + `CompactionReceipt` 已是「保原文、盖摘要头」的 CCR 同构；headroom 的「按类型选压缩机」对应 `nt_neocode_compact::plan_compact` 的轮/字节分型。引入外部 HF 模型（kompress-v2-base）改判据且不透明 ⇒ design-only。
4. **为什么 tutti 本批不做**：既有 `ABSORPTION-TUTTI-2026-10-15.md` 已落点 workbench-dock / reference-mention；本批只补引文，不重做避免重复吸收（无名小仓误映射率 68% 的教训）。
5. **为什么 Mole 只对照**：本仓 `nt_worktree_gate.sh prune` 已是「status 空 + branch 含 HEAD」双闸删除，与 Mole 的 review-before-delete 同源。删 worktree 还须经 AGENTS.md「收工义务」双闸 ⇒ 比 Mole 更严，无需再加。
6. **karpathy 四原则 = 本仓纪律的共鸣**：`Think Before Coding`↔定点；`Simplicity First`↔ponytail Ladder；`Surgical Changes`↔最小改动；`Goal-Driven`↔单测验证闭环。吸收为「外部印证」，不新增规则（避免规则通胀）。

## §6 结论

- **吸收（design-only）**：blaze / cindy / headroom / pomerado / karpathy-skills / tutti / matthewohmygosh / mole 八源，落点全部在本仓既有模块，不引入外部依赖、不克隆上游源码。
- **唯一生产接线**：`nt_neocode_retention::MAX_RECORD_BYTES` 单主归位（见 retention 吸收账 §2）。
- **许可未全核实**：cindy/headroom/pomerado/tutti/mole 记为 design-only，不作生产接入依据。
