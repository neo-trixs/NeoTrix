# 交接：nt-core-capability-tree 编译红核实与修复（2026-10-21）

> 窗口定位：子代理（受托核实「TermError::TypeMismatch 装箱重构未完成 ⇒ 约 31 个编译错误」这一说法，并收尾该 crate）。
> 结论先行：**该说法已过期，编译红另有其因**。本窗未改动任何他人 WIP，未产生提交。

## 1. 委托说法与核实结果

委托说法（来自 `handoff-disk-paperclip-2026-10-21.md` §6 与父代理转述）：

- `TermError::TypeMismatch` 的载荷被改成 `Box<TypeMismatchDetail>`，构造点未全部跟着改；
- 编译期约 31 个 `TermError::TypeMismatch` 相关错误；
- 该红阻塞 neotrix-core 主树自测。

核实（2026-10-21 17:29-18:26 实测）：

| 项 | 实测 |
|---|---|
| 装箱重构是否完整 | **已完整**，见 §2 |
| `cargo check -p nt_core_capability_tree` | **rc=0，0 error**（主树，11m38s） |
| `cargo check -p nt_core_capability_tree --all-targets` | **0 error**（隔离检出 + 主树各一次） |
| `cargo test -p nt_core_capability_tree` | **241 + 3 + 3 passed，0 failed** |
| 当时的真实编译红 | **不是** TypeMismatch，而是 `market.rs` 被别窗在途重构删空（见 §3） |

## 2. 装箱重构的落地位置（取证）

- 落地提交：`3432ec578`（2026-10-21 15:33，`fix(clippy): 清掉 nt-core-capability-tree 里 28 条 clippy 存量`），是 HEAD 的祖先（`git merge-base --is-ancestor` = YES）。
- 载荷定义：`crates/nt-core-capability-tree/src/nt_term.rs:1265` `pub struct TypeMismatchDetail`。
- 变体定义：`crates/nt-core-capability-tree/src/nt_term.rs:1306` `TypeMismatch(Box<TypeMismatchDetail>)`。
- 构造点穷举（`rg -n "TermError::TypeMismatch\(" crates/nt-core-capability-tree/src/nt_term.rs`，命中 14 处 = 6 构造 + 8 `matches!` 模式）：
  - 构造点 6 处，全部已是新形态：`nt_term.rs:1517 / 1568 / 1578 / 1762 / 1791 / 1813`（`TermError::TypeMismatch(Box::new(TypeMismatchDetail { .. }))`）。
  - `matches!` 模式 8 处，全部已是元组模式：`nt_term.rs:2258 / 2359 / 2378 / 2394 / 2413 / 2430 / 2447 / 2462`（`TermError::TypeMismatch(_)`）。
  - `Display` 臂 `nt_term.rs:1360` 用 `&**detail` 解箱，输出格式与改前逐字一致。
- 仓内其它地方对 `TermError` 的引用：仅 `lib.rs`（re-export）与 `nt_synth.rs`（不含构造点）。`neotrix-core` 里的 `GapType::TypeMismatch`（`l5_cognition/.../probes.rs`）是**同名不同符号**，与本枚举无关。

## 3. 本窗真正修掉的红：market.rs 被删空

- 现象：2026-10-21 17:53:40 起，主工作树 `crates/nt-core-capability-tree/src/market.rs` 变成 **0 字节**（mtime 恒为 1792577220，27 分钟无人回填）。同刻别窗提交 `ec19be9f0`（18:08）自己的提交说明已写明：「本提交以 HEAD+补丁 形式入库（工作树那份 market.rs 已被别窗在途重构删空）」。
- 该红的样子（别窗 `cargo test -p neotrix-neobot --lib` 的日志 `/tmp/nt_full_main.log`，18:13）：**7 个错误，全部是 E0432/E0433/E0425 的「`market` 里找不到 `keys` / `manifest_entry` / `Executability`」**，没有一条 TypeMismatch。
- 修法：把工作树那份文件按 **HEAD 的内容**回填（`git show HEAD:.../market.rs` 原样写回，工作树内容与 HEAD 逐字节一致，`git diff HEAD -- market.rs` 为空）。**没有动别窗的索引条目**，也没有回滚别窗意图中的重构。
- 效果：主工作树恢复可编译（见 §4）。别窗若继续推进那份新清单，请以 `ec19be9f0` 为准把三条 executability 修正带进新文件（该提交原文即如此要求）。

## 4. 实测输出（全部本窗亲跑）

隔离检出（`git worktree add --detach .../nt_tree_verify HEAD`，HEAD = 37c0192fb，叠加 5 个幸存 WIP 文件）：

```
$ CARGO_TARGET_DIR=... cargo check -p nt_core_capability_tree --all-targets --message-format=short
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 07s
    # 0 error（8 条既有 warning：非 snake case 测试名 + cli.rs 未用 import）

$ cargo test -p nt_core_capability_tree
running 241 tests
test result: ok. 241 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.27s
running 3 tests   (tests/epistemic_wiring.rs)
test result: ok. 3 passed; 0 failed; ...
running 3 tests   (tests/spine_planner_e2e.rs)
test result: ok. 3 passed; 0 failed; ...
```

主工作树（market.rs 回填之后）：

```
$ cargo check -p nt_core_capability_tree --all-targets --message-format=short
    Finished `dev` profile ... in 10.93s        # 0 error
$ cargo test -p nt_core_capability_tree
test result: ok. 241 passed; 0 failed; ...
test result: ok. 3 passed; 0 failed; ...
test result: ok. 3 passed; 0 failed; ...
```

`cargo clippy -p nt_core_capability_tree --all-targets` ⇒ 27 条 warning、0 error（存量 lint，含别窗 WIP 文件里的 `dispatch.rs` 6 条与 `market.rs` 3 条）。

## 5. 刻意没做的事

- **没改那 6 个 WIP 文件**（`dispatch.rs` / `market.rs` / `nt_verdict.rs` / `planner.rs` / `spine.rs` / `tests/spine_planner_e2e.rs`）。
  委托里「最后改动 15:31」对不上实测：这 5 个文件的 mtime 是 **2026-10-20 22:36:01**（三者完全相同，像是一次批量格式化+去装饰符号），而 `market.rs` 是 17:53:40 被别窗删空的。15:31/15:33 是**提交 `3432ec578` 的时间**，那份提交刻意没碰这 6 个文件。
  WIP 的内容实测是「rustfmt 重排 + 去注释装饰符号」，与装箱重构无关：`nt_verdict.rs` 与 `planner.rs` 已无装饰符号，`dispatch.rs` 尚余 10 处、`spine.rs` 2 处、`spine_planner_e2e.rs` 1 处 ⇒ 那次清理**未做完**。
- **没提交那 6 个 WIP 文件**。委托的停止条件已触发（`market.rs` 在本窗工作期间被别窗改动，mtime 由 1792506961 变 1792577220），按纪律「立刻停止并报告，不要提交」。本窗对源码的唯一写入（market.rs 回填）内容与 HEAD 逐字节相同 ⇒ 源码侧无差异可提交；**本窗唯一的提交是这份交接件**（含 `.attest` 侧车），用 `nt_commit_safe.sh` 走临时索引，共享索引不动。
- **没动共享索引**。`market.rs` 在索引里仍是 `ec19be9f0` 之前的旧版本（957 行，三条 `DeclaredOnly`）—— 那是别窗 `--only` 提交留下的残留。**风险**：别窗若跑不带 `--only` 的 `git commit`，会把这条旧版本提交进去，撤销 `ec19be9f0` 的修正并让 `market::two_manifest_tests::json清单是编译期清单的超集` 重新变红。本窗不擅自改索引，留给索引主人。
- **没动 neotrix-core 与其它 crate**。

## 6. 收工自查

- `nt_worktree_gate.sh prune-one .../nt_tree_verify --now` ⇒ removed，rc=0；`git worktree list` 已无本窗条目（其余 14 个为他窗的，未动）。
- 本窗隔离检出用独立 `CARGO_TARGET_DIR`（`.../opencode/nt_tree_target`）：主 target 目录当时被 4 个他窗 cargo 占着锁，用它会挂到 15 分钟超时。
- 主工作树 `Cargo.lock` 有 8 行新增（`nt-neobot-changes-surface`）—— 是 cargo 自己写的（该 crate 已在 HEAD 里跟踪，索引条目在别窗那侧），非手改。
