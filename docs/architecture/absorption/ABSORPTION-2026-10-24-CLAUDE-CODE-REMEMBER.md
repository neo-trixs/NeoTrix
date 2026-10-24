# ABSORPTION — claude-code remember（2026-10-24）

> URL-only 熔炼（NTS-B10）。本地快照 `/Users/neo/Downloads/data/claude-code-2.8.4`
> 的 `src/skills/bundled/remember.ts` 判据摘读。取**机制**不取实现
> （语言/栈不同，NTS-B10 禁止平行移植码）。

## §0 信号初筛

`claude-code-best/claude-code`｜`src/skills/bundled/remember.ts`。
本轮熔炼 **remember**（记忆分层归类 + 冲突检测）。判据：neobot 的 nt_memory
只有「单文件 MEMORY.md 追加」，无分层归类/去重/过时检测机制。

## §1 许可裁决（B10.4）

**勘误（2026-10-24）**：快照根**没有** `LICENSE` 文件；实际可读许可文本在
`packages/workflow-engine/LICENSE`（MIT，Copyright (c) 2026 claude-code-best）。
快照 `README.md` 只链接远端许可。处置：只取机制与判据，不复制任何源码
（本仓 Rust 实现独立写就）⇒ 不触发衍生传播义务；此档即归属记录。

## §2 机制 → neobot 落点（evidence = 本地快照 src/skills/bundled/remember.ts）

| Pattern（上游机制） | NeoTrix 落点（已验证） | 判定 |
|---|---|---|
| 四选目的地（CLAUDE.md / CLAUDE.local.md / team memory / auto-memory） | 收窄为三层：项目 `AGENTS.md` / 个人 `MEMORY.local.md` / 留 `MEMORY.md`（不设团队层：单机无跨仓真实消费方） | **收窄**（造无读者层 = 第二套词汇表） |
| 跨层去重（目标层已有同样内容 ⇒ 从 auto-memory 删） | `review_memory` 的 `ProposalAction::Duplicate` | **新增** |
| 过时检测（旧层被新 auto-memory 推翻） | 判据保留但**未实现自动判定**（需语义理解，见 §5） | **显式不做**（R17：宁缺勿假） |
| 冲突解决（两层互斥 ⇒ 提议解决） | 同上（保留动作枚举 `Outdated`/`Conflict`，v1 不产） | **显式不做**（R17） |
| 只提方案不自动应用 | `review_memory` **零写**（单测 `review_is_read_only` 锁死：review 前后 MEMORY.md 逐字节不变 + 不创建新层文件） | **新增**（本仓核心裁决） |
| 分类表（项目约定 vs 个人偏好 vs 工作笔记） | `classify_entry` 关键词启发式（中英双语关键词表） | **新增** |
| 输出分组报告（提升/清理/待确认/无动作） | `render_proposals` 四分组 + 「未改动任何文件」声明 | **新增** |

## §2.5 证据 / 引文（逐条可核）

外部源（本地快照，非 URL 抓取）：
- 上游判据：`/Users/neo/Downloads/data/claude-code-2.8.4/src/skills/bundled/remember.ts` 的 `SKILL_PROMPT` 四步（Gather layers / Classify entries / Identify cleanup / Present report）
- 上游判据：同上 Step 2 分类表（CLAUDE.md = 项目约定 / CLAUDE.local.md = 个人 / team memory = 跨仓 / stay = 工作笔记）
- 上游判据：同上 Step 3 清理机会（Duplicates / Outdated / Conflicts 三类）+ Rules「Do NOT modify files without explicit user approval」

我方落点（仓内，逐条 file:line 可核）：
- 落点：`crates/neotrix-neobot/src/nt_memory_layers.rs:1` 模块头（只提方案不自动应用 + 三层现实 + 不设团队层裁决）
- 落点：`crates/neotrix-neobot/src/nt_memory_layers.rs:24` `MemoryLayer` 三层枚举
- 落点：`crates/neotrix-neobot/src/nt_memory_layers.rs:66` `classify_entry`（关键词启发式判据）
- 落点：`crates/neotrix-neobot/src/nt_memory_layers.rs:104` `review_memory`（零写审查）
- 落点：`crates/neotrix-neobot/src/nt_memory_layers.rs:147` `render_proposals`（四分组报告）
- 落点：`crates/neotrix-neobot/src/lib.rs:166` `pub mod nt_memory_layers`（注册）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:736` `MemoryCmd::Review`（CLI 子命令）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:3704` `cmd_memory_review`（只读出口）

## §3 接线裁决

**新增 1 模块 + 2 处小改，已接生产路径。**

- `crates/neotrix-neobot/src/nt_memory_layers.rs`（新，约 240 行，5 单测全绿）；
- `crates/neotrix-neobot/src/lib.rs:166` 注册；
- `crates/neotrix-neobot/src/bin/neobot.rs`：`MemoryCmd` 加 `Review` + dispatch + `cmd_memory_review`。

**生产可用性**（R-P79）：实跑 `neobot memory set` 三条 + `neobot memory review`
⇒ 实测输出三层分组建议（项目约定→AGENTS.md / 个人偏好→MEMORY.local.md /
工作笔记留原地），并声明「未改动任何文件」。单测 `review_is_read_only`
锁死零写（review 前后文件逐字节不变 + 不创建新层文件）。

**验证**：`cargo test -p neotrix-neobot --lib` ⇒ **1378 passed / 0 failed / 1 ignored**
（含新 5 条 nt_memory_layers 测试）；`nt_lock_audit.py` ⇒ 可疑 0 处。

## §4 与既有模块的分界

- `nt_memory` = **单文件 MEMORY.md 的读写 + 版本历史 + prompt 注入** —— 不动；
- `nt_memory_layers` = **跨层归类审查（只读建议单）** —— 本轮新增。

两者正交：nt_memory_layers 读 MEMORY.md/AGENTS.md/MEMORY.local.md 的**内容**做分类，
不写；是否按建议搬动由用户决定（后续若要「一键应用」须另立条目 + 二次确认门）。

## §5 遗留（R17）

- **过时/冲突自动检测未做**：需要语义理解（「新记忆推翻旧记忆」不是字符串匹配），
  v1 只做去重 + 归类。强行上关键词匹配会产假警报 ⇒ 宁缺勿假。
- **一键应用未做**：`ProposalAction` 已定义 Promote/Duplicate 动作，但**没有 apply 函数** ——
  按上游 Rules「不自动改文件」+ neobot「不可逆语义决策须用户确认」裁决，刻意留白。
- **团队层未设**：单机无跨仓真实消费方（见 §2 收窄裁决）。
