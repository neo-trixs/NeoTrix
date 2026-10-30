# 吸收：`ccch1mneyyy/dsh-TUI` —— 构建 neoCLI（2026-10-12）

> **入参**：一条裸 URL，附带指令「吸收，构建 neoCLI」。
> **依据**：`NEOTRIX-STD-1.0.md` **NTS-B10**（含 B10.1–B10.4）· 操作面
> `plugins/skills/external-absorption/SKILL.md` §URL-only 熔炼模式。
> **取源方式**：零克隆（`webfetch` 读 raw / 仓库页 HTML），全程 **0 clone**。
> **本篇 ⛔ 未取任何逐字代码** —— 上游 MIT 许可允许取代码，但三条机制均按本仓
> 风格重写并以合成夹具重新取证，见 §4。

---

## 0. 信号初筛

| 项 | 值 | 取数方式 |
|---|---|---|
| 仓 | `ccch1mneyyy/dsh-TUI` | 用户 URL |
| ★ / fork | **4.3k** / 249 | 仓库页 About 栏 |
| commits | **1,692** | 仓库页 History |
| 语言 / 形态 | TypeScript + React + Ink/Yoga（**终端 UI 主机 / 插件**） | 仓库页文件树 |
| **许可** | ✅ **MIT** | 仓库页 About 栏 License 徽标 |
| topics | claude-code / coding-agent / deepseek-harness / ink / tui | 仓库页 |
| 站点 | dshtui.com | About 栏 |

⇒ **信号强**（4.3k★ + 1,692 commits + 官方推荐的社区插件 + GitHub Trending #7），
但**形态与我方差异大**：它是 DeepSeek Harness 的**插件式 TUI 主机**。

⭐ 按 NTS-B10.1，信号只记录、不否决。本篇的落点判断在 §3。

---

## 1. ⛔ 取材边界：为什么**不照搬整个 TUI**

上游是一整个 React/Ink 渲染器 + 后端翻译层（`src/` 二十余个模块、三个 agent
backend）。本仓**已有两个 ratatui 会话应用**：

| 本仓既有节点 | 位置 | 状态 |
|---|---|---|
| `nt_tui_app`（v2 事件驱动） | `neotrix-core/src/l1_action/nt_tui_app.rs` | 活，`run_tui_session` 被 `bin/ntcode.rs:446` 消费 |
| `nt_dialogue_tui`（v1 编辑器状态机） | `neotrix-core/src/l1_action/nt_dialogue_tui.rs` | 活，`apply_key` 被 v2 复用 |
| `nt_tui_theme`（共享配色） | `neotrix-core/src/l1_action/nt_tui_theme.rs` | 活 |

⇒ **照搬 = 制造第三个渲染器**。而「不得复制宿主 Agent/session/tool 服务」恰是上游
自己架构文档的禁令（`architecture.en.md`：*"Do not duplicate DSH Agent,
session, or tool services in a component"*）。

**结论**：只吸收上游的**纯规则三层**——输入卫生 / 导入幂等 / 计量语义；
渲染仍走我方既有 ratatui 路径。上游 README 的量化声明（如「O(visible window)」）
在我方语境**不可移植**（不同渲染器），故不作为判据。

---

## 2. 我方基线核实（开码，非 README）

判定「化为已有」前逐条开码，结论：

| 待查 | 我方实际 | 判定 |
|---|---|---|
| 共享 CLI 参数层 | **不存在**。4 个 clap 二进制各自内联 `Cli`/`Cmd`；`crates/neotrix-neobot/src/nt_cli.rs` 是同名但**不同物**（side-effect JSONL 信封，非参数解析） | 需新建落点 |
| 终端原语 | **`nt-term-viz` 已提供** `bar_line` / `sparkline`，11 处既有消费者 | **复用，不新建** |
| 输入重组 / 证据门 | **不存在**（`nt_dialogue_tui` 的编辑器状态机不管协议层） | 需新建落点 |
| 跨 agent 会话导入 | **不存在** | 需新建落点 |
| 错误约定 | `neotrix-core/tests/cli_errors.rs:5-8`：0 成功 / 1 运行期 / 2 用法 | 沿用 |
| 二进制错误类型 | NTS-C02：库 thiserror、**二进制 anyhow + context** | 沿用（`anyhow` 升为直接依赖） |

⚠️ **同名陷阱已避开**：不用 `nt_cli` 命名（会与 `crates/neotrix-neobot/src/nt_cli.rs`
撞名，`cargo check` 不报错）。统一用 **`nt_neocli`**。

---

## 3. 落点裁定（NTS-B10「化为已有」）

| # | 上游机制 | 上游锚点（CODE-ENFORCED） | 落点 | 判定 |
|---|---|---|---|---|
| ① | 碎片输入重组 + **证据门控**认领 | README「Keybindings and Mouse」：有界恢复窗（1s，**不因后续输入延长**；64B 上限）；放行**无计时器**、只延迟不丢弃；`no query awaiting an answer means nothing is claimed`；`Unrecognized complete CSI sequences are not inserted as text` | `l1_action/nt_neocli/nt_neocli_input.rs` | **新增落点**（该节点此前为空） |
| ② | 跨 agent 会话导入的**确定性幂等** | README「Importing conversations」：`one deterministic UUID per source conversation — re-importing skips what is already present`；`Tool results are associated by callId, never guessed from array position`；`harness-injected machine text opens no turn` | `l1_action/nt_neocli/nt_neocli_migrate.rs` | **新增落点** |
| ③ | ctx 条 + TPS 表 | `architecture.en.md`「Status meters」：largest-remainder 分段着色 + 多级读数；1/8 块 TPS + min/max 火花线 + 速度语义色（≥50 绿 / ≥20 黄 / <20 红） | `l1_action/nt_neocli/nt_neocli_status.rs` | **强化**（原语走既有 `nt-term-viz`） |

**层归属**：三个子模块均在 `l1_action`，与该层既有的人类接口簇同在
（`nt_stdin_human` / `nt_dialogue_tui` / `nt_tui_app`）。
`check-layer-deps.sh --strict` 实测 **0 violation sites / PASS**。
零新增依赖（除 `anyhow` 升为直接依赖、`uuid` 追加 `v5` feature——均已验
`Cargo.lock` 中早已存在）。

---

## 4. 三条机制的**重新取证**（不照抄 README）

每条都重写并以合成夹具缴获。**关键取舍**：上游文档有用但它的边界我逐条重判。

### 4.1 输入重组的证据门

上游说「证据门控」，但 README 有两处细节**互相有张力**：

- 「unrecognized sequences are not inserted as text」
- 「a literal `[?61;4c` typed right after `Esc` still enters the prompt exactly as before」

⇒ 我方判据拆成**六个互斥分支**，把张力变成可测的形状：

| `FeedOutcome` | 触发条件 | 字节去向 |
|---|---|---|
| `PassThrough` | 未武装 **且** 无等待查询 | 原样交还 |
| `Held` | 形态未补齐、界未越过 | 模块接管 |
| `Claimed` | 补全 **且** 有**同类型**等待查询 | 认领，`tail` 交还 |
| `Unclaimed` | 补全但无同类型查询 | **原样交还**（不静默吃） |
| `Consumed` | 形态非可认领回复 | 按协议丢，`remainder` 交还 |
| `Released` | 窗口界或 64B 界被越过 | 按到达顺序重放，**一字不丢** |

⚠️ 我方**明示超出上游声称**的一条：上游只说「`ESC [` 后裸字母可被当终止字节」，
我方实测确认其成立（`Z` = 0x5a 落在 `0x40..=0x7e` 终止区间）。
但 `ESC [` 后跟**真非法字节**（如 BEL 0x07）时，我方按 ECMA-48 在非法字节处中止
（`len = 2`）而非跳过它继续找字母——**这与 README 的乐观表述不同**，
如实记录在此，不当成同一件事。

### 4.2 迁移的确定性

上游说「one deterministic UUID per source conversation」。我方实现 = UUIDv5
在固定 namespace 下派生 `format!("{agent_key}\u{1f}{source_id}")`。
`\u{1f}` 分隔符是**实测需要**的：没有它，`("a","b\u{1f}c")` 与 `("a\u{1f}b","c")`
会派生出同一 id（有专测 `separator_prevents_concatenation_ambiguity`）。

### 4.3 计量的复用

上游 TPS 条是「1/8 块」。我方**没有自己画块**：`nt_term_viz::bar_line` 的
`BLOCKS` 恰为 8 档 Unicode 块 ⇒ 直接复用。只补语义层（`TpsLevel` 分级 +
min/max 汇总 + 浓缩读数）。

---

## 5. 交付物

| 文件 | 行数 | 职责 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_neocli/mod.rs` | 101 | 门面 + 三模块再导出 + 自证测试 |
| `neotrix-core/src/l1_action/nt_neocli/nt_neocli_input.rs` | 713 | 输入重组 + 证据门（15 测试；2026-10-18 已删，见下注） |
| `neotrix-core/src/l1_action/nt_neocli/nt_neocli_migrate.rs` | 600 | 确定性导入（15 测试） |
| `neotrix-core/src/l1_action/nt_neocli/nt_neocli_status.rs` | 373 | ctx 条 + TPS 表（14 测试） |
| `neotrix-core/src/bin/nt_neocli.rs` | 611 | **`neocli` 二进制**（9 测试） |

> 2026-10-18 注：本表所列 `nt_neocli` 族路径已删（模块先抽至独立 crate、改名后孤儿化，T10 退役删除；旧 bin 退役）——现役入口＝`nt-neocode`。

`neocli` 子命令：`run` / `migrate-list` / `migrate` / `status` / `live` /
`reassemble` / `doctor`。

---

## 6. R-P79 同 session 接线证据

三个吸收模块**全部**被 `bin/nt_neocli.rs` 在生产路径调用，非仅测试：

| 模块 | 生产消费点 | 实跑证据 |
|---|---|---|
| `nt_neocli_input` | `cmd_reassemble`（`--reassemble` 子命令） | 见 §7 四条 CLI 实录 |
| `nt_neocli_migrate` | `cmd_migrate_list` / `cmd_migrate`（`plan_batch` / `agents_with_conversations` / `decide` / `target_conversation_id`） | `neocli migrate-list --agent claude-code` 实测输出 |
| `nt_neocli_status` | `cmd_status` / `cmd_live`（`context_bar` / `tps_line` / `ContextReadout`） | `neocli status --used 12400 --limit 20000` 实测出条 |

---

## 7. 实测记录

### 7.1 变异探针（证明「证据门」这条新判据能见红）

改动：`if self.pending.contains(&kind)` → `if true`。

```
test result: FAILED. 13 passed; 5 failed
    nt_neocli_input::tests::no_query_means_nothing_is_claimed_and_literal_survives_verbatim
    nt_neocli_input::tests::wrong_kind_query_does_not_claim
    nt_neocli_input::tests::clearing_the_query_closes_the_gate
    nt_neocli_input::tests::state_resets_between_independent_runs
    nt_neocli_input::tests::evidence_gate_cannot_be_silently_removed
```

⇒ 探针**成功见红 5 条**（含专设的 `evidence_gate_cannot_be_silently_removed`），
已还原并复绿（49 passed）。符合 `plugins/skills/external-absorption/SKILL.md`
「新门必须先证明自己会失败」。

### 7.2 测试

```
cargo test -p neotrix --lib neocli       → 49 passed; 0 failed
cargo test -p neotrix --bin neocli       →  9 passed; 0 failed
cargo check --all-targets -p neotrix     → 0 error（我的模块 0 warning）
```

⚠️ **`--lib` 绿 ≠ bin 绿**（`LESSONS-2026-10-08` L6）：bin 的 9 个测试
**不在** `--lib` 覆盖范围内，必须单独跑。本轮 bin 测试确实独立抓到过缺陷
（§7.3 的 hex 写错）。

### 7.3 本轮自纠三处缺陷（如实记账）

| 缺陷 | 发现途径 | 性质 |
|---|---|---|
| `split_off()` 的 `head_len` 用减法推断，`Consumed` 路径返回的协议本体被截短 | `--lib` 测试 | 真 bug（实现错） |
| `held_len()` 期望 2，实际 3（忘了 `ESC [ ?` 是三字节） | `--lib` 测试 | 测试期望错 |
| CLI 例程 hex `1b5f...` 用了 `_`（0x5f）而非 `[`（0x5b），根本不是 CSI | **`--bin` 测试** | 测试夹具错 |

---

## 8. 已知边界（勿当它不存在）

1. **`classify_csi` 只解析缓冲区头部第一条 CSI**；多段由调用方拿 `tail` /
   `remainder` 后重喂。
2. **只声称 SGR 鼠标回报**（`ESC [ <`）。旧式 X10（`ESC [ M` + 3 原始字节）
   判 `Unrecognized`。上游 README 也只声称 SGR。
3. **上游「首条记录若在形态成形前被拆仍可能留残片」这一限定，我方同样成立**
   —— `arm(true)` 之后即全覆盖，`arm` 之前的首条不在覆盖内。
4. **`--armed` 语义是简化**：上游 win32 路径区分「记录已解码」与
   「形态本身即记录专属」，我方合并为单一 `armed` 开关。
5. `neocli run` 当前只做路径裁决与播报，**尚未驱动 `run_tui_session`** ——
   那是独立接线任务（需组装 `CrystalCore` 与 `NtFreePoolAsk`，与
   `bin/ntcode.rs:437-473` 同构）。**本篇不假称已完成**。
6. `neocli migrate` 的 `existing` 集合目前传空（真仓库读者是
   `NeobotStore` / `nt_core_harness`），导入**执行**段未接 ——
   本篇只交付纯规划层 + 只读枚举。

---

## 9. 遗留任务

- [ ] `neocli run` 接 `nt_tui_app::run_tui_session`（对齐 `bin/ntcode.rs`）
- [ ] `neocli migrate` 的执行段接真 `existing` 集合与源侧内容枚举
- [ ] `neocli` 接 `generate_completions`（`entry/status.rs:67` 已有先例）


## 证据

- 落点：plugins/skills/external-absorption/SKILL.md:1
- 落点：neotrix-core/src/l1_action/nt_tui_app.rs:1
- 落点：neotrix-core/src/l1_action/nt_dialogue_tui.rs:1
- 落点：neotrix-core/src/l1_action/nt_tui_theme.rs:1
- 落点：crates/neotrix-neobot/src/nt_cli.rs:1
- 落点：neotrix-core/tests/cli_errors.rs:1
- 参考 https://github.com/neo-trixs/NeoTrix
