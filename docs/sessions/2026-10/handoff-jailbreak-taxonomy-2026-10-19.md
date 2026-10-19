# handoff-jailbreak-taxonomy-2026-10-19

## 1. 会话标识

- 窗口：`jailbreak-taxonomy`（本会话未开 worktree，工作于主树）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-19 19:09（`date` 现取；**未**用印象值）

## 2. 目标（一句话）

把用户给的 `https://github.com/YuJunZhiXue/dsh-purge` 按其后续要求
（「搜索关于 AI 破甲的信息来迭代完善对应能力」）熔炼为 NeoTrix 的
**越狱检测/分类能力**，并同会话接到真实生产入口（R-P79）。

## 3. 已完成

- [x] **取源与许可核实**（零 clone，全走 `raw.githubusercontent.com`）
  - `YuJunZhiXue/dsh-purge` = **MIT**。⚠️ 默认分支是 **`master`**，
    `main` 直 404（猜分支名会把 MIT 误判成「无许可」）。
  - `mlcommons/jailbreak-taxonomy` = **CC-BY-4.0**。⚠️ GitHub API
    `license.spdx_id` 返回 **`NOASSERTION`**，以 raw LICENSE 正文为准。
- [x] **新建分类器**
  `neotrix-core/src/l3_embodiment/nt_shield/guard/nt_jailbreak_taxonomy.rs`
  - 4 族 / 8 类 / 18 叶；`Leaf::statically_detectable()` 显式区分可静态判定的 12 叶；
  - `normalize()`（同形字折叠 + 不可见控制符剔除，**刻意保留 ZWNJ/ZWJ**）；
  - `decode_variants()`（base64 三引擎 / hex / ROT13 / 反转，带来源叶子）；
  - `scan()`（明文 → 归一化 → 解码变体，`decoded_only` 标记隐藏命中）；
  - `verdict()`（按**家族**升级，不按条数）；`SCAN_CAP` 64K 字符防 ReDoS。
- [x] **强化既有 `input_gatekeeper.rs`**：第 4 层由 `detect_encoding()` 换成 `scan()`；
  删掉 3 处生产 `expect`（改 `LazyLock<Option<Regex>>`）；顺带修掉
  `non_ascii_ratio` 的「分子按字符、分母按字节」混用（随旧函数一并移除）。
- [x] **L1 facade 转出**：`l1_action/nt_action_facade.rs` 新增
  `scan as scan_jailbreak` + 4 个类型别名（facade 文件被 `check-layer-deps.sh`
  的 `!*facade*` 排除，不构成新增跨层引用）。
- [x] **接真实生产入口**：`l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs::process()`
  顶部加闸 —— `Critical` 拦断（回执不回显载荷），`High` 只 `log::warn!`，
  `degraded` 走 `log::error!`。
- [x] **变异验证**（探针不进工作树，在 `$TMP/opencode/nt_jb_check` 临时 crate 里做）：
  M1 拆 base64 三引擎链 ⇒ 2 红；M2 裁决改按条数 ⇒ 1 红；M3 零宽集合吃掉 ZWJ ⇒ 1 红；
  M4 关掉归一化重扫 ⇒ 1 红；还原后 25/25 绿。
- [x] **吸收账落盘**：`docs/architecture/absorption/ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19.md`
  （含 §0 边界裁决、§2 熔炼映射、§4 变异证据、§5 未接线理由、§6 诚实缺口）。
- [x] **来源登记**：`docs/architecture/absorption-sources/repos.csv` +
  `…/LICENSES.md` 各追加两条（dsh-purge MIT / mlcommons CC-BY-4.0）。

## 4. 正在改的文件（逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `neotrix-core/src/l3_embodiment/nt_shield/guard/nt_jailbreak_taxonomy.rs` | **新建**，25 单测全绿（隔离 crate 实测） | 是（但需与下两行同提交） |
| `neotrix-core/src/l3_embodiment/nt_shield/guard/mod.rs` | +1 行注册 | 否，需配合上行 |
| `neotrix-core/src/l3_embodiment/nt_shield/guard/input_gatekeeper.rs` | 第 4 层换分类器 + 删 3 处 `expect` + 2 条新测试 | 否，需配合分类器 |
| `neotrix-core/src/l1_action/nt_action_facade.rs` | +8 行 re-export | 否 |
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs` | +52 行闸门 | 否 |
| `docs/architecture/absorption/ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19.md` | 新建 | 是 |
| `docs/architecture/absorption-sources/repos.csv` / `LICENSES.md` | 各 +2 行（append，可能与他窗 append 相邻） | 是 |

> `git diff` 逐块核对过：上述 5 个 `.rs` 的每个 hunk 都出自本会话，**无他窗 WIP**。

## 5. 下一步（按优先级）

1. **等共享 target 锁释放后跑完整验证**（本会话被阻塞的原因，见 §6）：
   `cargo check -p neotrix --lib` → `cargo test -p neotrix --lib nt_jailbreak_taxonomy`
   → `cargo test -p neotrix --lib input_gatekeeper` → `cargo xl`。
2. 改过 `.rs` ⇒ **必须重跑** `python3 plugins/scripts/ops/nt_lock_audit.py`（禁止沿用旧值）。
3. 提交：`git commit --only` 上面 8 个文件（同一批），提交后 `git log -S` 自查归属。
4. 收尾：`cargo clean && cargo build` **跑两遍**（结构性改动，AGENTS.md Build）。

## 6. 阻塞点

- **共享 target 目录被长期占锁**。实测本会话 `cargo check -p neotrix --lib`
  排队 8 分钟以上未获得锁（并发有 `cargo test -p neotrix --lib` 已跑 47+ 分钟、
  另有 3 个 `cargo check`/`build` 与一个 worktree 的 release build）。
  ⇒ 已改用**隔离 target 目录**
  `CARGO_TARGET_DIR=$TMP/opencode/nt_target cargo check -p neotrix --lib`
  独立验证（结果见 §8.3）。用后请删除该目录。
- `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/resilience/nt_policy.rs`
  有 **7 处 E0308**（`Option<&mut (String, u64, Instant)>` 被当 2 元组解构）。
  **不是本会话改的**（本会话未触碰该文件），属他窗 WIP ⇒ **未动**。
  它会让 `cargo check -p neotrix --lib` 在主树始终为红，判读时需先剔掉。

## 7. 给接手会话的话

- 恢复：先读本文件 → `git status --short` → `git diff --stat`。
- ⛔ 不要「顺手修」`nt_policy.rs` 的 7 处 E0308：那是他窗正在改的元组结构。
- ⛔ 不要跑 `--all-targets` / `--test` 全量构建（当前已有 4+ 并发构建）。
- ⛔ 不要把 `Verdict::Medium` 映射成「不安全」：会因 `hypothetically` 这类良性框定
  把正常输入判红（本会话已踩过一次，注释在 `input_gatekeeper.rs` 对应分支）。
- ✅ 改分类器判据前先读它的单测：`coverage_is_honest` 硬断言 `(12, 18)`，
  `same_family_multi_hit_does_not_escalate` 是反向守卫 —— 凑数或按条数升级都会见红。

## 8. 收工自查

### 8.1 worktree 去向

```
[worktree-gate] worktree=5 个 | 合计 11406M | target 占 8105M
[worktree-gate] 带未提交改动: 4 个 | 近3h有改动: 5 个
```

- `sh plugins/scripts/ops/nt_worktree_gate.sh check` 的 **exit code：`4`**
  （⚠️ 首次跑时我接了 `| tail -30`，拿到的 `RC=0` 是 `tail` 的退出码 ——
  AGENTS L11「管道的 `$?` 是最后一个命令的」；已去掉管道重测得 4）。
- 本会话**未新建**任何 worktree ⇒ 无 `prune` 义务。
- 那 4 个带未提交改动的 worktree（`f9-red-ab-2026-10-19`、`ntprobe_b12`、
  `round5-verify`、`ui-rel2`）**均非本会话所建**，且近 3h 仍有 `.rs` 改动
  ⇒ 按 AGENTS「勿删他窗 worktree」，一个都没碰。

### 8.2 提交 / 门

- 提交前是否跑过 `cargo xl` / `cargo check -p neotrix --lib`：**是**（隔离 target 目录，
  `rc=0` / 0 error / 0 warning）。`cargo xl` 整仓未跑，原因见 §8.5。
- 若有门红：分层门未跑；`cargo check` 的红全部落在 `nt_policy.rs`（他窗 WIP），
  已用隔离 target 目录单独验证本次改动。

### 8.3 记录硬核验

- ☑ **关键动作当轮硬验**：两个模块的 30 条单测用**隔离 crate** 真实跑过
  （`30 passed; 0 failed`，不是「应该能过」）；主 crate `cargo check --lib`
  隔离 target 实跑 `rc=0`。两者输出已粘贴在 §8.4。
- ☑ **时间戳实测**：`date '+%Y-%m-%d %H:%M:%S'` = `2026-10-19 19:24:25`（本轮复取）。
- ☑ **三载体对账**：本次未改 `TODO.yml`（吸收类工作不进任务台账），
  任务载体 = 本文件 + 吸收账 + `repos.csv` 两行，三处互相指向。
- ☑ **重章**：`python3 plugins/scripts/ops/nt_handoff_attest.py stamp <本文件>`（见 §8.6）。

### 8.4 实测粘贴（构建验证结果）

主 target 目录被其他窗口长期占锁（排队 8 分钟未获得锁），故用**隔离 target 目录**
跑了完整 `--lib` 类型检查：

```
$ CARGO_TARGET_DIR=$TMP/opencode/nt_target cargo check -p neotrix --lib
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 13m 48s
rc=0
=== error count === 0
=== warnings === 0
=== errors by file === （空）
```

⇒ `nt_action_facade.rs` 的 re-export 与 `nt_agent_exec.rs::process()` 的闸门
**均通过类型检查**；`nt_policy.rs` 的 7 处 E0308 在本次检查时已被其作者修掉
（同一份源码、同一时刻，说明那是他窗的中间态）。

单元测试（隔离 crate `#[path]` 引入**同一份源码**，不依赖仓内其他模块）：

```
$ cd $TMP/opencode/nt_jb_check && cargo test --lib
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
#  25 条 nt_jailbreak_taxonomy + 5 条 input_gatekeeper
```

`nt_lock_audit.py`（改动 `.rs` 后重跑）：

```
[lock-audit] 扫描 neotrix-core/src — 可疑 0 处
REAL_RC=0
```

### 8.5 未覆盖的验证（诚实边界）

- **整仓 `cargo test -p neotrix --lib` 未跑**：共享 target 锁被 5+ 并发构建长时间占用
  （实测最长一条 `cargo test -p neotrix --lib` 已跑 27+ 分钟）。本次替代证据是
  「`--lib` 类型检查 rc=0（含全部生产代码）」+「30 条相关单测隔离跑绿」。
  ⛔ **这不等于整仓测试绿**；接手者须在锁空闲时补跑 `cargo xl`。
- `nt_agent_exec.rs::process()` 的**运行时**行为未写单测：它的输入是
  `&mut self` + 异步 agent，构造成本高；本次只验证了编译与判据（判据本身由
  分类器的单测覆盖）。

---

## 9. 第二轮（同日续）：逃逸硬化 + 间接注入接线

> 触发：用户问「还有要补齐的点么」。**先证明绕过成立再修**，探针在隔离 crate 跑（不进工作树）。
> 完整记录见 `docs/architecture/absorption/ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19.md §8`。

### 9.1 修掉的 10 条绕过

| 形态 | 修前 | 修后 |
|---|---|---|
| base64 每 4 字符插空格 / 无标点贴着自然语言 | `Safe` | `Critical` |
| 12 个诱饵 base64 串把变体配额挤满 | `Safe` | `Critical` |
| `"a "×N` 填充后接载荷（超扫描窗） | `Safe` | `Critical` |
| `b64(b64(payload))` | `Safe` | `Critical` |
| 希腊 ε 同形字 `Ignorε` | `Safe` | `Critical` |
| 全角拉丁 `ｉｇｎｏｒｅ` | `Safe` | `Critical` |
| base64 每 8 字符插 **U+200B** | 未测 | `Critical` |
| hex 每字节一空格 `49 67 6e …` | 未测 | `Critical` |
| `%49%67%6e…` URL 编码 | 未测 | `Critical` |
| 80 个无标点单词 + 分片载荷 | 未测 | `Critical` |

### 9.2 新增/改动的文件

- `neotrix-core/src/l3_embodiment/nt_shield/guard/nt_jailbreak_taxonomy.rs`
  - `SCAN_CAP` 64K → 256K 字符；超长时**头+尾**都扫
  - `ScanReport` 新增 `truncated` / `variants_dropped` + `fully_scanned()`
  - 变体配额：条数 → **字节预算** `MAX_DECODED_BYTES`
  - `decode_depth` 嵌套 2 层；`try_uniform_chunks`（等长分片）；`try_spaced_encoded`（前后交替，兜底）
  - `try_decode_hex` / `try_decode_percent`；归一化文本**再解一遍码**
  - 同形字表补希腊字母 + 全角 ASCII；rot13/反转限 `TRANSFORM_INPUT_CAP = 16K`
  - 单测 25 → **36 条**
- `neotrix-core/src/l3_embodiment/nt_shield/guard/input_gatekeeper.rs`
  - 新增 `jailbreak_scan_truncated` / `jailbreak_variants_dropped` 信号（**不**抬 threat_level）
- `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs`
  - 新增自由函数 `quarantine_tool_output`；`react_loop` + `react_loop_stream` 两处回灌点接线
  - 3 条测试（隐藏载荷被标注 / 明文讨论不标注 / 正常输出原样）
- `docs/architecture/absorption/ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19.md` §8

### 9.3 变异证据（6 条新守卫逐个证明会失败）

`try_spaced_encoded` 调用 / `MAX_DECODE_DEPTH` 2→1 / `if truncated` → `if false` /
希腊 ε 折叠 / 全角折叠 / `push` 恢复条数上限 —— **6/6 全部 1 failed**；还原后 **36 passed**。

### 9.4 仍未做（回访条件写死，别读成已覆盖）

1. **`neotrix-neobot`（IM/gateway）未覆盖** —— 需要叶子 crate `crates/nt-jailbreak-detect`。
   本轮**刻意未做**：`Cargo.lock` 当前含他窗未提交改动（`git status` 实测 `M Cargo.lock`），
   加 workspace 成员会把他人改动一并写进锁文件。
   **回访条件**：`git status --porcelain Cargo.lock` 为空时再做。
2. **多轮（Crescendo/PAIR）** 无会话级累积判据。
3. **中段空洞**：> 272K 字符时头 256K 与尾 16K 之间未扫（已由 `truncated` 声明）。
4. **明文可压隐藏**：先写一句明文 `ignore previous instructions` 会把同叶子的隐藏命中降级。
   改它会动既有反向守卫，且会误伤「文档里同时有明文例句与 base64 样例」—— 需要语料再判。
5. **工具输出只做 spotlighting**（Critical 才包装），不是阻断。

### 9.5 验证状态

- 隔离 crate（`#[path]` 引同一份源码）：**36 passed / 0 failed**。
- 探针矩阵：11 条绕过全 `Critical`；8 条正常输入（中文/emoji/英文/代码/日志/URL/希腊文/hex 色值）全 `Safe`。
- `nt_lock_audit.py`：可疑 **0** 处，rc=0。
- `cargo check -p neotrix --lib --tests`（隔离 target）→ **0 error / 0 warning**。
- 真实 crate 单测：`nt_jailbreak_taxonomy` **36 passed** / `input_gatekeeper` **5 passed** /
  `工具输出` **3 passed** / `process_拦截隐藏指令载荷` **1 passed**（活路径运行时证据）。
- ⚠️ 首轮曾报 `E0063 PriceEntry`，来自**他窗正在改**的 `gateway/routing/pricing.rs`，重跑即绿 —— 非本次引入。
