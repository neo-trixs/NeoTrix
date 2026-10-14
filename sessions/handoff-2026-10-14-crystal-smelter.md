# Handoff — 晶体连续熔炼回路（外部源×大模型对话→熔炼）2026-10-14

## 1. 会话标识

- 目标：用户指令「不停获取外部所有数据源 + 不停和大模型对话 + 熔炼晶体核心能力」。
- 落点：内核 `nt_crystal_smelter` + 生产 bin `nt-crystal-smelter`（R-P79 同会话接线）。
- 状态：代码已写、隔离验证全绿、**未提交**（主树 560+ 脏文件 + 他窗 `cargo check --all-targets` 在跑，等其结束再提交）。

## 2. 本窗改动（4 文件，+8/-0 跟踪改动 + 2 新文件）

| 文件 | 改动 |
|---|---|
| `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_smelter.rs`（新，~480 行） | 内核：`NtExternalItem` / `NtExternalFetch` trait / `NtSmelterConfig` / `NtSmelter{run_once,drive}` / `NtSmelterReport` + 7 单测 |
| `neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs`（+2 行） | `pub mod` + `pub use`（符号级导出 5 项） |
| `neotrix-core/src/bin/nt_crystal_smelter.rs`（新，~500 行） | 生产接线：四源文件拉取（crawl/kb_pattern/kb_theory/pending）+ `NtModelCliAsk` + 自动批准人类通道 + `--cycles 0`=无限 + 逐轮落盘 + 5 单测 |
| `neotrix-core/Cargo.toml`（+6 行） | `[[bin]] nt-crystal-smelter` |

设计要点：内核纯内存无 IO（拉取/LLM/人类全 trait 注入，不引用 `plugins::`）；无限循环只在 bin（内核只有有限 `run_once`/`drive`，可测可停）；bin ack 只记内存 seen、不删源文件（不碰他窗队尾）；蜕皮 dry-run 只报不删。

## 3. 验证证据（隔离树 `/tmp/nt-smelt-verify` = HEAD + 本窗 4 文件 + 他窗未提交修补只读同步）

- `cargo test -p neotrix --lib nt_crystal_smelter`：**7/7 通过**（2026-10-14 实测）。
- `cargo test -p neotrix --bin nt-crystal-smelter`：**5/5 通过**（同日）。
- `cargo test -p neotrix --lib nt_crystal_core`：**369 passed / 0 failed**（同日，零回归）。
- 主树 `cargo check -p neotrix --lib`：0 error（46s，同日，他窗 rsi 破坏**之前**）。
- 主树 `cargo check -p neotrix --bin nt-crystal-smelter`：0 error + 2 warning（同日；其后尾态改写已消 warning，见下）。
- `plugins/scripts/check-crystal-plugins.sh --strict`：G1/G2/G3 全 clean（同日；首版注释里 `plugins::` 字面量误触发 G1，已改述辞复绿）。

## 4. 他窗现场（本窗零触碰，只读取证）

- `rsi_exam.rs:752` E0308（他窗未提交 WIP，60 分钟内改动，主树 `--lib` 当前被它挡住）。
- HEAD 本身是红的：`neotrix-neobot` 4 处 `hub::` 路径错（hub 改名半程）+ 3 文件 18 处测试 cfg `format!` 缺占位符。隔离树里只读同步了他窗脏树中的对应修补才变绿。
- 另一窗 18:18 起跑 `cargo check --all-targets`（pid 91017），本窗重 build 全部避让。

## 5. 待办（接手者按序）

1. 等他窗 `--all-targets` 结束 → 隔离树重跑 `nt_crystal_smelter` 7 测试（注释+`#[allow]` 零语义改动的复验）→ 删隔离树（`git worktree remove /tmp/nt-smelt-verify`）。
2. `git add` 4 文件 → `git commit --only <4 文件>`（diff 已验纯属本窗，§2）→ `git log -S` 自查归属。
3. 重跑 `nt_lock_audit.py`（本窗 bin 含 `std::sync::Mutex`，门记录需更新）。
4. 跑一轮真机冒烟：`nt-crystal-smelter --batch 2 --cycles 1`（需 `opencode` CLI + 免费模型）。
5. `TODO.md` 顶部摘要区登记本能力（未做）。

## 6. 阻塞点

- 无本窗阻塞；提交与终验排队等他窗构建。

## 7. 给接手会话的话

- 恢复：读本文件 → `git status --porcelain` 对 §2 四文件 → `git diff` 确认仍纯属本窗。
- 禁止：碰 `rsi_exam.rs` / `nt_capability_hub.rs` 等他窗 WIP；他窗构建运行时不起重型 build；`--only` 提交前重读 diff。
- 隔离树删除前别删（终验用，见 5.1）。

## 8. 收工自查（必填）

- [x] 本窗新建 worktree：`/tmp/nt-smelt-verify`（隔离验证）→ **未收**（终验待跑，见 5.1，接手者收）。
- [x] 未提交改动去向：本窗 4 文件未提交（等他窗构建结束再交，§5.2）；其余 560+ 全是他窗，零触碰。
- [x] 门记录带时间戳且为本窗实测（§3；终验差注释改动的重跑，已书面留痕未谎报）。
- [x] 新门/新测试：7+5 测试在隔离树全绿；G1 误触发（注释字面量）已改述辞复绿，有红绿双向证据。
- [x] 他窗归因全部取证（rsi/hub/format 三处均指名文件+行+成因，无印象断言）。
