# Handoff — neoCLI 吸收 dsh-TUI（2026-10-12 窗口）

## 1. 做完了什么

吸收 `https://github.com/ccch1mneyyy/dsh-TUI`（MIT，4.3k★，零克隆取源，0 clone），
构建 **`neocli` 二进制**。

两个提交（均在分支 `feat/multi-agent-absorb-2026-10-08` 上）：

| commit | 内容 |
|---|---|
| `4506a3bbb` | feat(neocli)：7 文件 / +2417 行 —— 三条吸收机制 + `neocli` bin |
| `ae3057b68` | docs(absorption)：ABSORPTION-DSH-TUI-2026-10-12.md（220 行落账） |

⚠️ 提交后**另一个窗口**在我之上叠了 2 笔（`73cac9c0c` / `4b1aa13bc`），
属正常共享树行为；我的 `4506a3bbb` 内容实测完整未被动（`git show --stat` 核对）。

## 2. 落点（NTS-B10「化为已有」，零新建平行渲染器）

| 文件 | 行 | 职责 | 测试 |
|---|---|---|---|
| `neotrix-core/src/l1_action/nt_neocli/mod.rs` | 101 | 门面 + 再导出 + 自证 | 3 |
| `.../nt_neocli/nt_neocli_input.rs` | 713 | 碎片输入重组 + 证据门控 | 15 |
| `.../nt_neocli/nt_neocli_migrate.rs` | 600 | 跨 agent 会话导入确定性幂等 | 15 |
| `.../nt_neocli/nt_neocli_status.rs` | 373 | ctx 条 + TPS 表（复用 nt-term-viz） | 14 |
| `neotrix-core/src/bin/nt_neocli.rs` | 611 | **`neocli` 二进制** | 9 |

改动：`l1_action/mod.rs` +4（注册）、`Cargo.toml`（`[[bin]] name="neocli"`
+ `path="src/bin/nt_neocli.rs"`；`uuid` 追加 `v5`；`anyhow` 升为直接依赖）。

## 3. 验证证据（全部实跑）

| 项 | 结果 |
|---|---|
| `cargo test -p neotrix --lib` | **13359 passed / 0 failed**（含我的 47） |
| `cargo test -p neotrix --bin neocli` | **9 passed / 0 failed** |
| `cargo check --all-targets -p neotrix` | 0 error；我的模块 **0 warning** |
| `cargo clippy --all-targets` + unwrap/expect/panic 三 lint | 我的文件 **0 命中** |
| `scripts/check-naming.sh` | PASS（存量 1539，未欠新债） |
| `scripts/check-layer-deps.sh --strict` | **0 violation sites / PASS** |
| `scripts/ops/check_tool_entrypoints.py` | PASS（19 个跑轮点不变） |
| `scripts/ops/capability_inventory_gate.py` | PASS |
| **两次干净全量 build** | **0 error**（各 2.7G / 4m01s + 0.54s，用 `CARGO_TARGET_DIR=/tmp/...` 独立 target，**未碰共享 `target/`**） |

### 变异探针（证明新判据能见红）

`if self.pending.contains(&kind)` → `if true`：
```
test result: FAILED. 13 passed; 5 failed
  no_query_means_nothing_is_claimed_and_literal_survives_verbatim
  wrong_kind_query_does_not_claim
  clearing_the_query_closes_the_gate
  state_resets_between_independent_runs
  evidence_gate_cannot_be_silently_removed
```
已还原复绿。符合 `LESSONS-2026-10-12`「新门必须先证明自己会失败」。

## 4. 三条机制的关键设计

1. **证据门控**（上游最硬的判据）：`Claimed` 只在「有**同类型**查询等待」时可达。
   无查询 ⇒ `Unclaimed`，字节**原样交还**（对应上游 `no query awaiting an answer
   means nothing is claimed` / `Esc` 后键入 `[?61;4c` 仍进提示行）。
2. **确定性幂等**：UUIDv5 over `"{agent_key}\u{1f}{source_id}"`。
   `\u{1f}` 是实测需要（否则 `("a","b\u{1f}c")` 与 `("a\u{1f}b","c")` 撞同一 id）。
3. **复用不新建**：TPS 条走 `nt_term_viz::bar_line`（其 `BLOCKS` 恰为 8 档块），
   只补语义分级。

## 5. 已知边界（⚠️ 下一个窗口必读，全文见落账 §8）

1. `classify_csi` 只解析缓冲区**头部第一条**；多段靠调用方拿 `tail`/`remainder` 重喂。
2. 只声称 **SGR** 鼠标；旧式 X10 判 `Unrecognized`（上游也只声称 SGR）。
3. `armed` 是**简化**：上游 win32 区分「记录已解码」vs「形态即记录专属」，我方合并为一个开关。
4. **`ESC [` 后跟真非法字节**（如 BEL）时我方在非法字节处中止（`len=2`），
   **未照抄** README「裸字母被当终止字节」的乐观表述 —— 该表述仅在字母落在
   `0x40..=0x7e` 时成立（实测确认 `Z`=0x5a 成立）。
5. **`neocli run` 尚未驱动 `run_tui_session`** —— 只做路径裁决与播报。
6. **`neocli migrate` 执行段未接** —— 只交付纯规划层 + 只读枚举；`existing` 传空集。

## 6. ⛔ 没做的事（交接表如实填，无假勾选）

- **未**接 `run_tui_session`（需组装 `CrystalCore` + `NtFreePoolAsk`，与
  `bin/ntcode.rs:437-473` 同构）—— 属独立任务。
- **未**接 migrate 执行段（真 `existing` 来自 `NeobotStore` / `nt_core_harness`）。
- **未**接 `generate_completions`（`entry/status.rs:67` 有先例）。
- **未**改 `.neotrix/layer-map.json`（`nt_neocli` 是 `l1_action` 下的普通子树，
  与既有 `nt_stdin_human`/`nt_dialogue_tui` 同簇，非「第二棵树」回流项）。
- **未**跑 `cargo clean`：当时有 5 个 cargo/rustc 进程在跑（他窗在编 `neotrix` lib），
  按 AGENTS.md「有 cargo 在跑时不碰主 target/」改用独立 target dir 完成两次干净构建。
- **未**跑 `nt_worktree_gate.sh prune`：`.worktrees` 下 4 个 worktree 非本会话所开；
  `/private/tmp/nt_wt8` 的未提交改动亦非本会话产物 ⇒ 不代删。

## 7. 下一窗口建议顺序

1. `neocli run` 接 `run_tui_session`（照 `bin/ntcode.rs` 的 `--line/--tui` 裁决 +
   回退链）+ 补 TTY 实测。
2. migrate 执行段：先定 `existing` 的真来源，再接源侧内容枚举与 `Turn` 组装。
3. 若要扩 agent：`AgentKind` 加变体**必须**同时加 `key()` 唯一键（有专测
   `agent_keys_are_unique`）—— 改键等于改全部已派生 id，幂等会静默失效。

## 8. 收工自查

- [x] `nt_worktree_gate.sh check` 已跑（主树 98 处未提交**均为他窗**；本会话 0 未提交）
- [x] 本会话**未开任何 worktree** ⇒ 无 prune 义务
- [x] 本 handoff 已写
- [x] 两个提交均用 `git commit --only <显式路径>`；提交后 `git show --stat` 自查归属 ——
      我的 7 文件 + 1 文档，**零他窗文件**
- [x] 临时 target dir 已删（`/tmp/nt_neocli_verify*` 共 5.4G 已回收）
- [x] 变异探针已还原，`rg MUTATION-PROBE` 无命中

### 我声明过所有权的文件（无人争用，全程无并发冲突）

```
neotrix-core/src/l1_action/nt_neocli/{mod,nt_neocli_input,nt_neocli_migrate,nt_neocli_status}.rs
neotrix-core/src/bin/nt_neocli.rs
neotrix-core/src/l1_action/mod.rs
neotrix-core/Cargo.toml
docs/architecture/ABSORPTION-DSH-TUI-2026-10-12.md
```

⛔ 全程**未碰** `nt_file_ability/`（他窗活跃写入，`find -mmin -10` 已核）。
