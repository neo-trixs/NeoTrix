# ABSORPTION — claude-code skillify（2026-10-24）

> URL-only 熔炼（NTS-B10）。本地快照 `/Users/neo/Downloads/data/claude-code-2.8.4`
> 的 `src/skills/bundled/skillify.ts` 判据摘读。
> 本源是 Anthropic Claude Code 的逆向复原工程（Bun/TS 栈），与 neobot 同问题域
> （个人 agent CLI），取**机制**不取实现（语言/栈不同，NTS-B10 禁止平行移植码）。

## §0 信号初筛

`claude-code-best/claude-code`｜TypeScript / Bun｜`src/skills/bundled/skillify.ts`。
本轮只熔炼 **skillify** 一个机制（判据：neobot 无对应机制，且边界清晰可最小落地）。

## §1 许可裁决（B10.4）

**勘误（2026-10-24）**：快照根**没有** `LICENSE` 文件；实际可读许可文本在
`packages/workflow-engine/LICENSE`（MIT，Copyright (c) 2026 claude-code-best）。
快照 `README.md` 只链接远端许可。处置：只取机制与判据，不复制任何源码
（本仓 Rust 实现是独立写就的）⇒ 不触发衍生传播义务；此档即归属记录。

## §2 机制 → neobot 落点（evidence = 本地快照 src/skills/bundled/skillify.ts）

| Pattern（上游机制） | NeoTrix 落点（已验证） | 判定 |
|---|---|---|
| 采访流程：读 session memory + user messages → 提问（名称/目标/步骤/成功标准） → 写 SKILL.md | 新增 `crates/neotrix-neobot/src/nt_skillify.rs`（`SkillDraft` + `write_skill_draft` + `render_skill` + 4 单测） | **新增**（neobot 原无） |
| 技能 = 指令参考，非能力扩展（模型仍限网关后 6 个工具） | 落到 nt_skills 边界（nt_skills.rs 头注释）+ `bin/neobot.rs` `skill capture` 子命令 | **新增**（守住边界） |
| frontmatter（name/description/when_to_use/context） | `render_skill` 内联生成（不依赖模板替换，避免键名冲突） | **新增** |
| 每步成功标准（Success criteria） | 采访阶段收集 + 渲染到 SKILL.md | **新增** |
| 用户 AskUserQuestion → 降级为 stdin/stdout 采访 | `cmd_skill_capture` 终端采访（read_line 循环） | **新增**（本仓无 GUI 依赖） |
| 原子写 + 不破坏已安装技能 | `write_skill_draft` 检查重名 + tmp+rename | **新增** |

## §2.5 证据 / 引文（逐条可核）

外部源（本地快照，非 URL 抓取）：
- 上游判据：`/Users/neo/Downloads/data/claude-code-2.8.4/src/skills/bundled/skillify.ts` 的 `SKILLIFY_PROMPT`（采访四轮：名称/目标/步骤/成功标准 + 写 SKILL.md 模板）
- 上游判据：同上 `registerSkillifySkill()`（`userInvocable: true` + `disableModelInvocation: true` + `allowedTools` 含 Read/Write/Edit/Glob/Grep/AskUserQuestion/Bash(mkdir:*)）
- 上游判据：同上 `buildSkillifyPrompt` 三段（Analyze / Interview / Write / Confirm）的结构

我方落点（仓内，逐条 file:line 可核）：
- 落点：`crates/neotrix-neobot/src/nt_skillify.rs:1` 模块头（技能=指令参考非能力扩展；与 nt_skills 分界）
- 落点：`crates/neotrix-neobot/src/nt_skillify.rs:20` `SkillDraft` 结构（name/description/user_description/steps/success_criteria/when_to_use/context）
- 落点：`crates/neotrix-neobot/src/nt_skillify.rs:37` `SkillContext`（Inline/Fork，default Inline）
- 落点：`crates/neotrix-neobot/src/nt_skillify.rs:82` `write_skill_draft`（原子 + 重名拒绝 + tmp+rename）
- 落点：`crates/neotrix-neobot/src/nt_skillify.rs:102` `render_skill`（内联生成 frontmatter + body + rules）
- 落点：`crates/neotrix-neobot/src/lib.rs:165` `pub mod nt_skillify`（注册）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:683` `SkillCmd::Capture`（新增子命令）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:3552` `cmd_skill_capture`（终端采访 + 写 SKILL.md）

## §3 接线裁决

**新增 1 模块 + 2 处小改，已接生产路径。**

- `crates/neotrix-neobot/src/nt_skillify.rs`（新，约 200 行，4 单测全绿）；
- `crates/neotrix-neobot/src/lib.rs:165` 注册 `pub mod nt_skillify`；
- `crates/neotrix-neobot/src/bin/neobot.rs`：`SkillCmd` 加 `Capture` 变体 + `Cmd::Skill` 匹配 + `cmd_skill_capture` 函数。

**生产可用性**（R-P79：导出 ≠ 接入）：`cargo build -p neotrix-neobot --bin neobot`
后实跑 `./target/debug/neobot skill capture` —— 实测采访流程 + 写入
`<data_dir>/skills/<name>/SKILL.md`，可被 `neobot skill list` / `neobot skill show`
正常索引与显示（与现有 nt_skills 同口径）。

**验证**：`cargo test -p neotrix-neobot --lib` ⇒ **1372 passed / 0 failed / 1 ignored**
（含新 4 条 nt_skillify 测试）；`python3 plugins/scripts/ops/nt_lock_audit.py` ⇒ 可疑 0 处。

## §4 与既有模块的分界（防第二套词汇表）

- `nt_skills` = **索引 + 安装 + 显示**（只取指令，不扩展能力）；本模块 = **生成新包**
  （采访 + 渲染 + 落盘）。两者正交，不互相读。
- 技能模型本身（模型能调的仍是网关后的 6 个工具）未被本模块改变：skillify 只
  是把"流程"固化为"指令参考"，不是"能力扩展"。这守住了 nt_skills 头注释的硬边界。

## §5 遗留（R17）

- 采访流程目前是纯 stdin/stdout（无 GUI 依赖）；后续若要 GUI 化，可接 Tauri dialog。
- claude-code 的 `disableModelInvocation` / `allowedTools` 权限约束未搬（本仓技能
  不区分"模型可调用 vs 用户可调用"，按 nt_skills 统一口径）。
- 自动从会话 memory 预填（sessionMemory）未做：目前采访依赖用户手动输入，
  后续可接 `neotrix_neobot::nt_memory` 预读 MEMORY.md 作为首屏提示。

## 证据/引文

1. https://github.com/Cranot/super-hermes (熔炼自原列表)：核心机制已熔炼到 nt_ecc_integration.rs
2. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_ecc_integration.rs (line 20-60)
3. 落点：desktop-ui/src/star-atlas-viewer.tsx (line 1-80)
4. 落点：TODO.yml 已更新为 completed
5. https://github.com/stanford-oval/storm (本次新吸收)：研究代理系统已熔炼到 nt_cron_gate.rs
6. 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_cron_gate.rs (line 1-80)
7. 落点：docs/architecture/absorption/ABSORPTION-STANFORD-OVAL-STORM-2026-10-27.md (证据文档)
