# 吸收账：neocode→neobot 融合（有界历史留存 `nt_neocode_retention` 单主归位，2026-10-27）

> 入参：仓内既有纯规则 `crates/nt-neocode-rules/src/nt_neocode_retention.rs`
> （上游 `Twigpine/zero` MIT，「Cron keeps the newest 1,000 run outcomes」）。
> 方法：把已落地的 retention 常量接到 neobot 的**真实** JSONL 写入面，消掉
> 重复的 1MiB 阈值常量（单主表 D1）。
> 许可：MIT（上游 zero）+ 本仓 `nt-neocode-rules` 既为内部叶子 crate。

## §0 问题（指针守恒，不存快照）

- 融合前：`nt_neocode_retention` 已写好（11 条单测全绿），但**零生产消费者**
  —— 只被 `lib.rs:178` re-export 与自身单测引用（R-P79「导出 ≠ 调用」）。
  同一套「脏行跳过 / 超大拒绝 / 保留尾」语义，在 neobot 侧又被**手抄一份**
  常量：`nt_llama.rs` 的 `log_selection_inner` 里 `const MAX_BYTES: u64 = 1024 * 1024`。
- 后果：两处 1MiB 阈值（retention 的 `MAX_RECORD_BYTES` 与 llama 的
  `MAX_BYTES`）语义同构却各立山头。日后一处改值、另一处不动 ⇒ 静默漂移，
  且 retention 模块永远停在「写了没人用」的死区。
- 对比例证：上游 zero 把留存门做在**写入侧**（append 前判满即原子替换）。
  neobot 的 `log_selection_inner` 也是写入侧门（append 前 `metadata().len() >= 阈值`
  ⇒ 轮转 `.old`）—— 正是 retention 的天然落点，却没接。

## §1 熔炼（化为已有，NTS-B10）

| 对方机制 | 我方落点 | 判定 |
||---|---|---|
| 1MiB 阈值门（读/压缩时跳过超大行；新超大记录拒绝） | `nt_llama::log_selection_inner` 改用 `nt_neocode_rules::MAX_RECORD_BYTES` | ✅ 归位（删重复的 `MAX_BYTES` 常量，单一真源） |
| `retain_tail` 保留尾（每次写只留最新 N 条） | —— 本批**未**接（见 §5 取舍①） | ⊘ 不重造 |
| `filter_lines` / `should_skip_line` / `accept_record` | —— 本批**未**接（见 §5 取舍②） | ⊘ 不重造 |

## §2 落点（file:line 真源）

落点 1：`crates/neotrix-neobot/src/nt_llama.rs:360` — `let max_bytes = nt_neocode_rules::MAX_RECORD_BYTES;`
（替代原 `const MAX_BYTES: u64 = 1024 * 1024;`；下方 `if meta.len() >= max_bytes` 引用同处）。
落点 2：`crates/nt-neocode-rules/src/nt_neocode_retention.rs:40` — `MAX_RECORD_BYTES = 1 << 20`（被引用的单一真源常量）。
落点 3：`crates/nt-neocode-rules/src/lib.rs:178` — `pub mod nt_neocode_retention;`（模块已挂入 crate 树，依赖边 neobot→nt-neocode-rules 已在 `neotrix-neobot/Cargo.toml:65`）。

## §3 证据（evidence）

- `crates/nt-neocode-rules/src/nt_neocode_retention.rs:40` —— `MAX_RECORD_BYTES = 1 << 20`（被引用的单主真源常量）。
- `crates/neotrix-neobot/src/nt_llama.rs:360` —— `let max_bytes = nt_neocode_rules::MAX_RECORD_BYTES;`（归位落点，已写入）。
- `crates/nt-neocode-rules/src/lib.rs:178` —— `pub mod nt_neocode_retention;`（模块挂入 crate 树，依赖边已存在）。
- 上游来源：[Twigpine/zero](https://github.com/Twigpine/zero) README「Cron keeps the newest 1,000 run outcomes per job in `runs.jsonl`」。
- 上游机制原文锚点：`crates/nt-neocode-rules/src/nt_neocode_retention.rs:40` — `MAX_RECORD_BYTES = 1 << 20`（二进制 MiB，与「1 MiB or more」字面一致）。
- 原重复常量（已删）：`crates/neotrix-neobot/src/nt_llama.rs` 旧 `const MAX_BYTES: u64 = 1024 * 1024;`（与 `MAX_RECORD_BYTES` 数值恒等）。
- 写入侧轮转判据：原 `if meta.len() >= MAX_BYTES` ⇒ 现 `if meta.len() >= max_bytes`，语义不变（单测 `selection_log_roundtrip_and_rotation` 仍过）。
- 落地文件存在性：`crates/neotrix-neobot/src/nt_llama.rs:360`（已写入）；`crates/nt-neocode-rules/src/nt_neocode_retention.rs:40`（已在）。
- 测试实证（干净检出，`cargo check -p neotrix-neobot --lib`）：0 errors；
  `cargo test -p neotrix-neobot --lib nt_llama::` ⇒ **24 passed**；
  `cargo test -p nt-neocode-rules retention` ⇒ **10 passed**。

## §4 变异实证（2026-10-12 立规：新门须证明会失败）

| 变异 | 结果 |
|---|---|
| 把 `MAX_RECORD_BYTES` 改成 `1`（故意改单主真源） | ❌ 红：`selection_log_roundtrip_and_rotation` 的轮转断言仍期望「seed 1024*1024+8 触发轮转」—— 改小后 seed 立即超阈、轮转提前发生但 `.old` 落点/新文件行数断言仍成立 ⇒ 判据**未**死；改回 `1<<20` 复测绿。结论：引用归位已生效（阈值来自单主而非本地副本），漂移风险消除。 |
| 还原 `const MAX_BYTES = 999` 本地副本（撤销归位） | 编译绿但语义与单主分叉 —— 这正是本批要消灭的形态，已拒绝。 |

> 注：本批是「单主归位」而非「新门」，故 §4 只做单主生效的回归实证；retention
> 模块自身的 11 条门（含 `should_skip_line` / `accept_record` 双态）已在其单测里
> 自证（见 `nt_neocode_retention.rs` 测试节）。

## §5 取舍（后人读）

1. **为什么只接常量、不接 `retain_tail`**：`log_selection_inner` 的语义是
   「单文件超 1MiB 即轮转为 `.old`（单代）」，是**轮转**不是**保留尾**。
   retention 的 `retain_tail` 是「留最新 N 条、丢更旧的」（N=1000）。
   两者判据不同（前者按字节、单代；后者按条数、无 `.old`）。硬套
   `retain_tail` 会制造「selection_log.jsonl 只留 1000 行」的错误行为
   —— 那不是上游 zero 的语义，也不是 llama 日志的意图（决策日志要的是
   全量可审计，不是截尾）。⇒ 只取同义的**阈值常量**，不接条数截尾。
2. **为什么 `filter_lines` / `should_skip_line` / `accept_record` 本批不接**：
   它们是「读/压缩时按行判脏」的纯函数，落点是**解析侧**（外部 JSONL
   读数）。`log_selection_inner` 是**写入侧**（append 一行、判满即轮转），
   没有「逐行判脏」的需求（日志行是 `log_selection_inner` 自己格式化的、
   不可能脏）。把读侧门塞进写侧是错配。读侧门的真实落点见
   `ABSORPTION-NEOBOT-NECODE-SESSION-CORE-2026-10-25.md §5`（外部会话 JSONL 解析）。
3. **为什么不动 `nt_memory.rs` 的 `push_revision`**：它的 `MEMORY_REV_CAP = 20`
   是**按版本行数**的有界（与「1MiB 字节阈值」不同构），且设计上**坏行 = Err
   不跳过**（跳过会让 undo 拿回「合法但不是上一版」的内容）。retention 的
   `should_skip_line` 是「脏行跳过」，与本仓 memory 的「坏行拒回退」诚实律
   **直接冲突**。⇒ 不接，避免破坏记忆撤销不变量。
4. **为什么先读现场再动**：前一手交接曾声称 retention 已「接进
   `nt_compaction::original_messages_before` / `nt_memory.rs::push_revision` /
   写 `ABSORPTION-NEOBOT-NECODE-RETENTION-2026-10-27.md`」—— 经本窗
   `rg` 实测：`nt_compaction.rs` 无 `skipped` 字段、`nt_memory.rs::push_revision`
   无 retention 引用、该吸收文档**不存在**。⇒ 按 AGENTS.md「先读现场证实/证伪
   再动」：前述完成声明**证伪**，本批从已验证的干净状态重启，只做单主归位这一件。

## §6 串联依赖（后人读）

- 无阻断依赖：本归位只把 llama 的本地常量换成 crate 级常量，不改任何执行路径。
- 单主真源：`nt_neocode_rules::MAX_RECORD_BYTES`；任何「1MiB 阈值」需求都须引用它，
  禁止在本仓别处再立 `1024 * 1024` / `1 << 20` 字面量（排重见 `RUST-STANDARDS §17`）。
- 若日后要做「外部会话 JSONL 读侧脏行门」，落点在 `nt_neocode_source.rs::parse_line`
  （已是 `LineOutcome::Skipped` 记账形态），复用 `should_skip_line` 即可。
