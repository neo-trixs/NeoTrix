# Handoff 交接文档

## 1. 会话标识
- 窗口：s000（tty）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-25

## 2. 目标（一句话）

> 解除 `cargo check -p neotrix` 的整 crate 阻塞，让 neotrix / neobot / neocode 三个产物的验证回到可跑状态，并补齐吸收证据门违规。

## 3. 已完成

- **解除整 crate 编译阻塞**：`neotrix-core/src/l2_perception/nt_world/rag_pipeline/chunker.rs:64` 返回裸 `Document {..}` 而签名已是 `Result<Document, String>`（上一轮已把签名从 panic 改成 `Err`，但漏包 `Ok`）⇒ 补 `Ok(...)` 包裹。调用方 `rag_engine.rs:99` 早已用 `?` 消费，无需改。
- **修 2 处失效回归测试**：`chunker.rs` 的 `zero_chunk_size_panics` / `overlap_gte_chunk_size_panics` 测试体已改成 `assert!(...is_err())` 却仍挂 `#[should_panic]` ⇒ 测试永不 panic 而 should_panic 失败。摘掉属性并把函数名改为 `*_errors`（与签名语义一致）。
- **补齐 18 处测试调用**：`nt_crystal_task_fusion.rs` 的 `dispatch` / `dispatch_parallel` 本轮新增第 2 参 `core: &CrystalCore`（Reasoning 二级本地兜底要读晶体记忆），生产侧 `run_with_sink_sequential:812` / `run_with_sink_parallel:851` 已传，但 tests 模块 18 处调用未更新 ⇒ lib test 全红 18 个 E0061。统一在 tests 里插入 `&core()`（新增 helper `fn core() -> CrystalCore { CrystalCore::new("test") }`）；其中 `:1691` / `:1771` 两处因局部已有 `let core = ...`（一个 `seeded_core()` 一个 `CrystalCore::new("empty")`）⇒ 直接用局部 `&core`，不新建空核（复用已 seed 的记忆，语义更贴）。
- **补吸收证据门违规 1 条**：`docs/architecture/absorption/ABSORPTION-OPENCODE-EXPERIENCE-2026-10-25.md` 证据段只有 `session.id=` 形式，不满足门要的 `file:line` / URL 可核条目（下限 3 条）⇒ 补 6 条带真实行号的落点引文（`nt_crystal_reasoning.rs:1` 873 行本体、`nt_crystal_task_fusion.rs:451` 接线入口、`:719` 消费点、`misc/misc/README.md:1`、`nt_color.rs:119`、`nt_agent_exec.rs:1`）。

## 4. 正在改的文件（本窗改动，全部可独立提交）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `neotrix-core/src/l2_perception/nt_world/rag_pipeline/chunker.rs` | `Ok(...)` 包裹 + 摘 2 个 `#[should_panic]` + 测试改名 | 是 |
| `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs` | 仅 tests 模块：加 `core()` helper + 18 处调用补第 2 参（生产代码零改动） | 是 |
| `docs/architecture/absorption/ABSORPTION-OPENCODE-EXPERIENCE-2026-10-25.md` | 证据段补 6 条 file:line 落点引文 | 是 |
| `docs/sessions/2026-10/handoff-2026-10-25-chunker-taskfusion-unblock.md` | 本交接件 | 是 |

> 注意：`nt_crystal_task_fusion.rs` 的**生产侧**（`dispatch`/`dispatch_parallel` 加 `core` 参、`with_reasoning_kernel`、`reasoning_kernel` 字段）是**他窗 WIP**，不在本窗声明清单内，本窗只动其 tests 模块。

## 5. 下一步（按优先级）

1. 若他窗继续推进 `reasoning_kernel` 接线：`dispatch` 的 `core` 参是「读晶体记忆做二级兜底」的入口，`nt_crystal_reasoning.rs`（873 行）是内核本体 —— 下一步应是给 `NtCrystalTaskLoop` 补一个「默认接线推理内核」的生产路径（现在 `reasoning_kernel: None` 是零变更默认），并给 `:719` 那条判定点补「内核命中率」的可观测计数。
2. `cargo clippy -p neotrix --lib` 剩 37 条既有 warning（5×`PlanResult/Plan` + 3×`Deserialize/Serialize` + 3×`Arc` + 3×`AgentLoopError` + 2×`AgentLoop` + 2×`non-binding let on a future` + 1×`unused mut` + 1×`unused variable: objective`），集中在 `neotrix-core/src/l1_action/nt_act/agent_loop/`（他窗 WIP 区）⇒ 清 warning 前先与他窗划清文件归属。
3. `nt_absorption_evidence_gate.py --strict` 存量豁免 190 份 —— 若要继续收窄豁免，按「新写文档必须 6 条引文」的规矩逐批转正即可。

## 6. 阻塞点

- 无（本窗接手时的唯一阻塞 `chunker.rs:64` 已解除）。
- 注意 `neotrix-core/src/l1_action/nt_act/agent_loop/` 整区 + `neotrix-core/src/entry/desktop.rs` 仍是他窗 WIP（clippy warning 密集区）；本窗未碰。

## 7. 给接手会话的话

- 恢复命令：读本件 → `git status --short` → `git diff --stat` 核对。
- 禁止事项：不要对 `neotrix-core/src/l1_action/nt_act/agent_loop/*` 与 `neotrix-core/src/entry/desktop.rs` 动刀（他窗 WIP）。
- 风险提示：`nt_crystal_task_fusion.rs` 与他窗共用同一文件 —— 本窗只改 `mod tests` 段（行 1437 起），生产段（行 <1437）是别人的。

## 8. 收工自查

### 8.1 worktree 去向

- 本会话**新建**的 worktree：无（未 `create_worktree`，全程在主工作树）。
- 门输出见 §8.3。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `neotrix-core/src/l2_perception/nt_world/rag_pipeline/chunker.rs` | `Ok(...)` + 摘 should_panic + 改名 | 提交（见 §8.4） |
| `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs` | tests 段 18 处 + helper | 提交（见 §8.4） |
| `docs/architecture/absorption/ABSORPTION-OPENCODE-EXPERIENCE-2026-10-25.md` | 证据段补 6 引文 | 提交（见 §8.4） |
| `docs/sessions/2026-10/handoff-2026-10-25-chunker-taskfusion-unblock.md` | 本交接件 | 提交（见 §8.4） |

### 8.3 门状态

- `nt_worktree_gate.sh check`：见下（提交前贴输出）
- 提交前跑过 `cargo test -p neotrix --lib`：是 —— **14997 passed; 0 failed; 42 ignored**（接手时为 14990 passed / **2 failed**，且 lib test 编译期 18 errors）
- 若有门红：无本轮引入的门红。

### 8.4 记录硬核验

- 关键动作当轮硬验：`cargo test -p neotrix --lib` 末行 `test result: ok. 14997 passed; 0 failed` 为当轮真实输出（接手时同命令为 `14990 passed; 2 failed` ＋ `could not compile due to 18 previous errors`）。
- 时间戳实测：交接日期 2026-10-25。
- 三载体对账：`nt_molt.py --check` → `[molt] OK —— TODO.yml: 6 条在账，无违规`。
- 重章：本件写完跑 `nt_handoff_attest.py stamp` + `verify` 得 rc=0。

### 8.5 非作者读

（待接手窗口填写；作者自读不计入）

### 8.6 破损归属

| 现象 | 判定方法 | 记账去处 |
|---|---|---|
| `chunker.rs:64` 裸 `Document` | 本轮接手时 `cargo check -p neotrix --lib` 实报 E0308 | 本轮修掉（文件 mtime 5 小时前、非活跃他窗） |
| `chunker.rs` 2 个 `should_panic` | `cargo test -p neotrix --lib` 实报 2 failed | 本轮修掉 |
| `task_fusion.rs` tests 18× E0061 | `cargo test -p neotrix --lib` 实报 18 errors | 本轮修掉（tests 段；生产段签名变更属他窗 WIP，本窗只适配） |
| `agent_loop/*` clippy 37 warning | `cargo clippy -p neotrix --lib` 实报 | HEAD 既有 / 他窗 WIP，本窗不代改 |
