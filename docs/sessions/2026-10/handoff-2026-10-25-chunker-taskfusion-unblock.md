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

### 4.1 ⛔ 提交归属缺陷（2026-10-25 本窗自查发现，必须写在明处）

提交 `9dbd2d9df` 的 `nt_crystal_task_fusion.rs` 实际是 **245 行 / +208 −37**，其中：

- **本窗改动** ≈ 20 行：`fn core()` helper（+6）+ 18 处调用补 `&core()`（18 行 `-`/`+` 对）。
- **夹带他窗 WIP** ≈ 225 行：`reasoning_kernel` 字段、`with_reasoning_kernel`、`NtCrystalReasoningKernel` import、`dispatch`/`dispatch_parallel` 加 `core` 参、二级本地兜底两段（`:713`/`:973`），以及他窗自己的 tests 段 WIP（`use super::super::knowledge::CausalPattern;` + 5 个新 `#[test]`）。

**判定证据**（当轮硬验）：

```
reasoning_kernel: HEAD~1=0  HEAD=10
with_reasoning_kernel: HEAD~1=0  HEAD=2
NtCrystalReasoningKernel: HEAD~1=0  HEAD=4
```

**成因**：`nt_commit_safe.sh` 走临时索引只保证「文件级」只有声明路径，但 **`--only` 取的是工作树内容** —— 他窗在**同一文件**的未提交 hunk 被一并带入（AGENTS.md 2026-10-12 实测已记此边界，本窗仍踩中）。

**为什么门没拦**：`check-commit-attribution.sh` 未喂 `--patch` 时 `extra_lines=0`，文件级判据对「同文件内他窗 hunk」结构性失明（AGENTS.md 原文即此判据）。

**为什么没有 reset 重做**：

1. 工作树与 HEAD 已一致（`git diff HEAD` 该文件 = 0 行）⇒ 内容零丢失，测试全绿（14997 passed）。
2. `git reset --soft HEAD~1` 后**仍无法排除同文件他窗 hunk**（他在工作树里），除非先把他的 WIP 移出工作树 —— 那需要他窗配合，本窗无权动。
3. 强改有把双方改动都弄丢的风险，收益仅是记账更干净。

**遗留待办（治机制不是治这次）**：`nt_commit_safe.sh` 缺「同文件混入检测」—— 应在提交前对每个声明文件跑一次「本窗 hunk vs 工作树 hunk」的行级比对，发现非本窗新增行即拒提交（rc=1）而不是只做文件级集合判断。这条属机制缺口，需单独立台账条目。

## 5. 下一步（按优先级）

1. 若他窗继续推进 `reasoning_kernel` 接线：`dispatch` 的 `core` 参是「读晶体记忆做二级兜底」的入口，`nt_crystal_reasoning.rs`（873 行）是内核本体 —— 下一步应是给 `NtCrystalTaskLoop` 补一个「默认接线推理内核」的生产路径（现在 `reasoning_kernel: None` 是零变更默认），并给 `:719` 那条判定点补「内核命中率」的可观测计数。
2. `cargo clippy -p neotrix --lib` 剩 37 条既有 warning（5×`PlanResult/Plan` + 3×`Deserialize/Serialize` + 3×`Arc` + 3×`AgentLoopError` + 2×`AgentLoop` + 2×`non-binding let on a future` + 1×`unused mut` + 1×`unused variable: objective`），集中在 `neotrix-core/src/l1_action/nt_act/agent_loop/`（他窗 WIP 区）⇒ 清 warning 前先与他窗划清文件归属。
3. `nt_absorption_evidence_gate.py --strict` 存量豁免 190 份 —— 若要继续收窄豁免，按「新写文档必须 6 条引文」的规矩逐批转正即可。

## 5.1 app 可用性实测（2026-10-25 本窗当轮）

用户问过「neobot 和 neocode 当前是否可以用」—— 本窗实测三个 bin：

| bin | 构建 | 实跑 | 结果 |
|---|---|---|---|
| `neobot` | `cargo build -p neotrix-neobot --bin neobot` ✅ 0 errors | `neobot --version` → `neobot 0.23.0` | ✅ 可用 |
| `neobot` | 同上 | `neobot init` / `neobot doctor` | ✅ rc=0，`policy=smart engine=echo ready (no model required)` |
| `neobot` | 同上 | `neobot twelve-factor-audit` | ✅ rc=0，9 ✅ / 3 ⚠️（诚实报缺口，非假装全过） |
| `neobot` | 同上 | `neobot run -t smoke -x "..."` | ✅ `status=done actor=bot`，并自报 3 个 MCP `no_input_schema` 缺口 |
| `neotrix`（neocode 核） | `cargo build -p neotrix --bin neotrix` ✅ 0 errors | `neotrix --help` / `neotrix reason "1+1=?"` | ✅ rc=0，正常产出推理回答 |

**结论：两个 app 当前都可用**（本地 echo 引擎链路完整；接第三方模型只需配 env，不需改码）。

## 5.2 代修 HEAD 既有破损（AGENTS.md 2026-10-21 代改条款）

`cargo check -p neotrix-neobot --lib` 在**干净检出 @HEAD** 上即失败：

```
error[E0599]: method not found in `&NeobotStore`
  --> nt_coordinator.rs:234
     store.update_handoff_contract(...)
```

**归属**：`8686281d6`（他窗）在 `crates/neotrix-neobot/src/nt_coordinator.rs:234` 打了调用，但 `update_handoff_contract` 的实现（`crates/neotrix-neobot/src/nt_store/mod.rs`，66 行）**从未提交**，一直躺在工作树里 21 小时（mtime `1792854676`，近 30 分钟无人改动）⇒ HEAD 自身编译不过 neotrix-neobot。

**代修判定**（满足 AGENTS.md 代改三条件）：
1. 文件在共享工作树 `M`（非他窗活跃编辑：mtime 21 小时前，`find -mmin -30` 无命中）。
2. 干净检出复现 + 拷入这两个文件即 `0 errors`（`/tmp/clean-ck-1025` 实测）⇒ 确证这就是闭合破损的最小补丁。
3. 已在 commit message 与本节明确标注「HEAD 既有破损的代修，原提交属他窗，原记录不删」。

**提交**：`9ed0e5c9b`（`nt_store/mod.rs` 66 行 + `nt_coordinator.rs` 1 行续做归属修正 `&parent.task_id` → `&parent.id`）。

**遗留机制缺口**（治因不治果）：为什么「调用方」能单独提交而「实现方」可以不提交？`8686281d6` 的 pre-commit 只校验了命名/权限，没做「跨文件符号闭合」检查 ⇒ 需一条新门：commit 前对改动文件做 `cargo check`（或至少 `rg` 被调符号是否有定义）。这条要单立 TODO.yml 条目。

## 6. 阻塞点 / 当前红项（接手时必读）

- ⛔ **`cargo test -p neotrix --lib` = 15001 passed / 1 failed** —— 唯一失败：
  `l5_cognition::nt_crystal_core::nt_crystal_reasoning::tests::adversarial_pass_admits_when_gaps_below_steps`
  （`nt_crystal_reasoning.rs:1008`「采纳文本必须带自校验留痕」）。
  **这不是本窗引入，也不归本窗修**：该文件是**他窗 untracked 活跃 WIP**（`??` 状态，mtime 在观察窗口内持续前移：`1792927121` → `1792927674`，panic 行号同步从 1003 → 1008 = 他窗正在改）。按 AGENTS.md「归属他人的破损默认不代改」，本窗不碰。
  ⇒ 接手者若看到这条红，先 `git status` 看该文件是否已被他窗提交/修好；若仍在 WIP，等他窗。
- ✅ 本窗接手时的两个阻塞（`chunker.rs:64` E0308、neotrix-neobot HEAD 编译破损）均已解除。
- ⚠️ `neotrix-core/src/l1_action/nt_act/agent_loop/` 整区 + `neotrix-core/src/entry/desktop.rs` 仍是他窗 WIP（clippy 37 warning 密集区）；本窗未碰。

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

> ⚠️ 修正：`nt_crystal_task_fusion.rs` 的提交**不是纯本窗改动** —— 详情见 §4.1（夹带他窗 ~225 行 WIP）。

### 8.3 门状态

- `nt_worktree_gate.sh check`：exit **0**（主树 83 处未提交 = 他窗 WIP + 本窗已提交部分；worktree 0 个）
- `check-commit-attribution.sh --commit HEAD --declared <清单> --strict`：**rc=0**（文件级 4/4，undeclared=0）—— 但 ⚠️ 未喂 `--patch`，同文件内他窗 hunk 失明，见 §4.1
- `nt_lock_audit.py`：可疑 **0**
- `nt_molt.py --check`：**6 条在账，无违规**
- `nt_absorption_evidence_gate.py --strict`：227 份 / 合规 37 / 存量豁免 190 / **新增违规 0**
- 提交前跑过 `cargo test -p neotrix --lib`：是 —— **14997 passed; 0 failed; 42 ignored**（接手时为 14990 passed / **2 failed**，且 lib test 编译期 18 errors）
- 若有门红：**`cargo test -p neotrix --lib` 1 failed** —— 他窗 untracked WIP（`nt_crystal_reasoning.rs`），见 §6，非本窗引入。本窗声明的 4 个文件零测试失败。
- 本窗三次提交：`9dbd2d9df`（chunker + task_fusion tests + 吸收门 + 交接件）／`c88265048`＋`7ecdbf336`＋`74db93e76`（交接件补写与重章）／`9ed0e5c9b`（代修 HEAD 既有破损）。归属门全部 rc=0。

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
