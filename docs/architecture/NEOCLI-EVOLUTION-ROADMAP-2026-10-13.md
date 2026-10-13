# NeoCLI 待迭代进化核心点（2026-10-13）

> **三源对标**：① dsh-TUI（已吸 8 机制＋读完 architecture/interaction 全文）② 2026 主流 CLI 格局（OpenCode / Codex CLI / Pi / Tura / orchestrator 层，均带出处）③ neocli 现状（本节全部开码核实，零印象断言）。
> **数字 provenance**：行数/测试数为 2026-10-12 会话实测，主工作树现脏（含他窗改动），**照抄数字不等同于当前值**，要当前值请重跑（`cargo test -p neotrix --lib nt_neocli`）。
> **依据**：NTS-B10（化为已有）· R-P79（同 session 消费者）· R-P42（强化优先新增）。

---

## 1. 现状盘点（开码核实，2026-10-13）

| 面 | 现状 |
|---|---|
| 模块 | `nt_neocli/` 12 文件（11 子模块＋门面），约 4100 行 |
| 子命令 | `Run MigrateList Migrate Status Live Reassemble Rea Doctor`（8 个，`nt_neocli.rs:174-206`） |
| 已吸机制 | 碎片重组+证据门、确定性幂等、ctx/TPS、JSONL 解析、回放合并、投递门控、Esc 阶梯、截断、焦点环、撤销栈、保持队列 |
| `run` 形态 | **委派** `ntcode` 二进制（`Command::new(backend)`，`nt_neocli.rs:266`；NTS-B10 裁决，不复制 ~160 行引擎组装） |
| 已知缺口 | **WRITTEN-BLOCKED**：`Rea` 写完未验证（待 neobot 绿＋`BinaryAnalyzer` API 稳定）；`migrate` 的 `existing` 传空集 |

**TUI 层三处零命中**（`rg` 无截断，`nt_tui_app.rs`/`ntcode.rs`/`status.rs`/`nt_tui_theme.rs` 全扫）：
- 无 session resume/manager（无 `resume`、无会话列表屏）
- 无 permission/approval（无 `permission`、无审批面）
- 无 compact 动作（`compaction` 只作为 migrate 的数据概念存在）
- theme 只有代码配色集中点，无用户配置面（`nt_tui_theme.rs:1` 止于"集中点"）

---

## 2. dsh-TUI 对标：已吸 vs 刻意未吸 vs 待吸

**已吸 11 条**（见上表，不重复）。

**刻意未吸（有理由，不列入进化点）**：

| dsh-TUI 能力 | 不吸的理由 |
|---|---|
| React/Ink 整套渲染器 | 已有 ratatui 双应用＋`nt_tui_theme`；NTS-B10 禁平行渲染器 |
| Kitty/Sixel 图像管线（缩略图/zoom/pan/预算） | 本仓零消费者，强接制造零读点（2026-10-09 教训：宁记 design-only 不强接） |
| OAuth/账号体系（`/auth`、pi-ai、DeepSeek 浏览器登录） | 无对应后端账号体系，无挂载点 |
| Claude/Codex 双后端翻译层 | neocli 是单委派形态（`--backend ntcode`），多后端需 provider 抽象先行（→ E10 远景） |

**待吸（→ 第 4 节进化点）**：session manager＋rewind 执行、permission 预设、`/btw`、trajectory、launchpad 首屏、vim（待定）。

---

## 3. 2026 主流 CLI 格局（带出处，方法论可复用处标 ★）

| 项目 | 规模/许可 | 与 neocli 相关的设计事实 | 出处 |
|---|---|---|---|
| **OpenCode** | 211k★，最热 OSS agent | ★ leader 键（`ctrl+x`）＋`tui.json`（theme/keybinds/mouse/attention）＋TUI 插件缝；`opencode attach` 连已运行 server；`/compact` 别名 `/summarize`；`internal/tui/tui.go` 965 行 page 模型（chat/dialog/layout/theme） | dev.opencode.ai/docs/tui；`tui.go` |
| **Codex CLI** | 127k★ Apache-2.0 Rust | Terminal-Bench 2.1 第一（83.4%）；`codex exec` CI 原生；review 故事最好 | morphllm 2026-06 横评 |
| **Pi** | 115k★ MIT，monorepo 7 包 | ★ **thin harness 哲学**（默认跳过 subagent/plan mode，"Adapt Pi to workflows"）；★ **多 I/O 模式**：interactive＋print/JSON＋RPC＋SDK；扩展经 npm/git 分发；★ **明说无内置 permission**（"containerize or sandbox"，`containerization.md` 三模式） | github earendil-works/pi README |
| **Tura** | Rust，AGPL | task 编译成单 command-graph 代替每 tool 一 round-trip；自称省 77.5% token（**vendor 数，UNVERIFIED**，引用其方法论不引用其数字） | awesome-cli-coding-agents |
| **Orchestrator 层** | agent-deck/agent-of-empires/Toad | tmux＋worktrees 会话管理；neocli 是单会话前端，**不做此层**（→ 非目标） | 同上 |
| **Junie CLI** | JetBrains EAP | plan mode 独立一档 | 同上 |

**可抄的方法论（非代码）**：Pi 的"薄核心＋多模式＋扩展分发"；OpenCode 的"配置面先行（tui.json）再谈功能"；Pi 的"无内置 permission 即明说边界"（诚实声明本身就是设计）。

---

## 4. 待迭代进化核心点

### P0（堵缺口：无此则 neocli 不成其为"终端前端"）

**E1 — session resume/manager**
- 判据：TUI 层 `resume`/会话列表零命中（§1）。
- 对标：dsh-TUI `/resume` 屏（workspace rail＋live state＋source strip）＋ OpenCode `attach`＋`/resume`。
- 落点：`nt_neocli` 新纯模块（会话行投影＋选择状态机，复用 `turn_starts`/回放合并）；执行接 `NeobotStore`（`nt_run_trace` view 已有）。
- R-P79：`neocli` 新子命令或 `run --resume`。
- ⛔ 风险：`NeobotStore` 在 neobot crate，他窗活跃 → **DEFERRED 至稳定**（解阻：`cargo check -p neotrix-neobot` 绿＋10min 无人改）。

**E2 — `/compact`**
- 判据：无 compact 动作；对标 OpenCode `/compact`（别名 `/summarize`）＋ dsh-TUI fork 式压缩。
- 落点：纯函数（截断策略＋checkpoint 形状，复用 `Compaction` turn）＋ 接现有 compaction pipeline。
- 风险低（不碰他窗文件）。

**E3 — 非交互模式（`neocli -p/--json`）**
- 对标：Pi print/JSON mode（脚本自动化）＋ OpenCode `-p`（CI）。
- 落点：复用 headless entry，输出 JSON 信封（复用 `nt_cli.rs` 的 envelope 形态）。
- 这是 neocli 进 CI 的唯一门票。风险低。

**E4 — migrate 执行段收尾**
- 现状：`existing` 空集、只规划不写（诚实记为 WRITTEN-BLOCKED 同类）。
- 解阻条件与 E1 相同（NeobotStore 稳定）。

### P1（补强：有此则体验完整）

**E5 — permission 模式**
- 对标：dsh-TUI permission presets＋Shift+Tab；Pi 教训（无内置即明说）。
- 落点：先纯规则（level 枚举＋门控谓词）＋ `run` 透传；执行面后行。
- 注意：先有 E8 配置层再谈持久化，否则开关变死开关（2026-10-08 L7 教训）。

**E6 — cost 进 `status`/`live`**
- 判据：`status.rs` 无 cost 命中；但 `CostTracker::status_line()`＋`CostDashboard::export_csv` 已存在。
- 落点：display 层接线，零新依赖。**纯强化**（R-P42 正例）。

**E7 — `/btw`（tool-less 单轮，不进历史）**
- 对标 dsh-TUI `/btw`。纯规则＋一次模型调用，小而闭环。

**E8 — leader 键表＋可配 keymap**
- 对标 OpenCode `tui.json keybinds`＋dsh-TUI settings shortcuts。
- 落点：esc/gate/focus 之上的配置层；**先硬编码默认表＋测试**，文件持久化后行（防死开关）。
- 这是 E5/E11 的前置。

**E9 — trajectory 只读视图**
- 对标 dsh-TUI `/trace`（timeline/hotspot/查询前缀）。
- 落点：`event_log` 已有 → 纯投影函数。体量大，必须拆（先时间线，后查询）。

### P2（远景：明确非本轮，防 scope  creep）

- **E10** 多 backend kernel picker（dsh-TUI 三后端；需 provider 抽象先行，neocli 现单委派）。
- **E11** TUI 插件缝（Pi extensions / OpenCode tui plugin；需 E8 先行）。
- **E12** orchestrator/tmux 层（agent-deck 类；neocli 是单会话前端，**不做**）。
- **E13** vim 模式（dsh-TUI `/vim`；`apply_key` 已占编辑器状态机，需评估冲突后再定；默认不做）。

---

## 5. 非目标（明确不做＋理由，防回头）

| 不做 | 理由 |
|---|---|
| 自研渲染器 | 已有 ratatui 双应用＋theme；NTS-B10 |
| 复制 ntcode 引擎组装 | 已裁决委派（ADR 有记）；复制＝平行模块 |
| 图像/Kitty 管线 | 零消费者（2026-10-09 教训） |
| OAuth/账号体系 | 无后端挂载点 |
| orchestrator 层 | 职责外（单会话前端 vs 多会话编排） |

---

## 6. 执行纪律（与本仓规则对齐，不重复发明）

1. 每条 E：先合成夹具证可红 → 最小改动 → `cargo test -p neotrix --lib`（新门规则，2026-10-12）。
2. R-P79：每条落地必须同 session 消费者（bin 子命令或真实接线）；无消费者的记 design-only 不强接。
3. 他窗文件活跃期间相关 E 保持 DEFERRED（归属约定；解阻条件写明，不写"稍后"）。
4. WRITTEN-BLOCKED 清单独立维护：`Rea`（待 neobot 绿＋API 稳定）；**验证通过前不得记完成**（2026-10-12 假勾选教训）。
5. 数字只信干净检出＋当次实测；本档数字均为快照，引用时重跑。
