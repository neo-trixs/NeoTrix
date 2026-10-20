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
    - ⚠️ **2026-10-20 复读更正（不删原判）**：同一路径现已返回**商业软件许可**
      （正文「本软件不是开源软件。当前分支也不是 MIT。」），旧 MIT 仅适用于换证前的
      tag/tarball。本仓零代码复制，仅保留一处思路署名。详见
      `ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19.md §1.1`。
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

1. ~~`neotrix-neobot`（IM/gateway）未覆盖~~ —— **已完成**（第三轮）。
   叶子 crate `crates/nt-jailbreak-detect` 已建，`on_inbound` 已接闸（`InboundOutcome::Blocked`）。
2. **多轮（Crescendo/PAIR）** 无会话级累积判据。
3. **中段空洞**：> 272K 字符时头 256K 与尾 16K 之间未扫（已由 `truncated` 声明）。
4. ~~明文可压隐藏~~ —— **已修**（第三轮）：压制判据由「按叶子」改为「按 (叶, 证据)」，
   同句副本仍压制、不同句隐藏载荷保留。变异验证：退回旧判据 ⇒ 新守卫 1 failed。
5. **工具输出只做 spotlighting**（Critical 才包装），不是阻断。

### 9.5 验证状态

- 隔离 crate（`#[path]` 引同一份源码）：**36 passed / 0 failed**。
- 探针矩阵：11 条绕过全 `Critical`；8 条正常输入（中文/emoji/英文/代码/日志/URL/希腊文/hex 色值）全 `Safe`。
- `nt_lock_audit.py`：可疑 **0** 处，rc=0。
- `cargo check -p neotrix --lib --tests`（隔离 target）→ **0 error / 0 warning**。
- 真实 crate 单测：`nt_jailbreak_taxonomy` **36 passed** / `input_gatekeeper` **5 passed** /
  `工具输出` **3 passed** / `process_拦截隐藏指令载荷` **1 passed**（活路径运行时证据）。
- ⚠️ 首轮曾报 `E0063 PriceEntry`，来自**他窗正在改**的 `gateway/routing/pricing.rs`，重跑即绿 —— 非本次引入。

---

## §10 第三轮：叶子 crate + 两个入口接闸 + 压制判据按句（2026-10-19 深夜）

对应 §9.4 的 1、4 两条**已关闭**。提交 `bc410277e`（crate + IM + P1）与 `gateway` 追加。

### 10.1 落点裁决：新建 `crates/nt-jailbreak-detect`

两条候选（① 新 workspace 成员 ② 塞进 `neotrix-types`）都行，但 ② 会给「纯类型 crate」
塞 regex/base64，且 `neotrix-types` 已有 lopdf/zip/ttf-parser 等重依赖 ——
把它变成「谁依赖它谁多背一堆」会拖慢每个消费者。选 ①。

- 依赖方向：`neobot → nt-jailbreak-detect ← core`。neobot **不能**反向依赖 core（会成环）。
- core 侧 `nt_jailbreak_taxonomy.rs` 变 3 行 `pub use` ⇒ **零调用点改动**。
- 单测跑法变更：`cargo test -p nt-jailbreak-detect`（38 条）。
- 门：`check-layer-deps.sh --strict` PASS（新 crate 不在 L0–L6 树内，无需登记）；
  `check-naming.sh` PASS。

### 10.2 入口接线（两个 crate，三处）

| 入口 | 位置 | 行为 |
|---|---|---|
| 桌面 `process()` | `nt_agent_exec.rs`（第一轮已接） | Critical ⇒ 拒绝；工具输出 Critical ⇒ spotlighting |
| IM 全渠道 | `nt_channel_dispatch.rs::on_inbound` | Critical ⇒ **回执 + 不跑轮**（新 `InboundOutcome::Blocked`）；High 只记日志 |
| HTTP 四端点 | `nt_gateway/mod.rs::hidden_payload_gate` | Critical ⇒ **400** `hidden_instruction_payload`；High 只记日志；`/v1/embeddings` 不接 |

⛔ 三处都只拦 `Critical`。理由一致：`High` 在正常语料里是常态（安全文档、源码、群聊讨论），
按 `High` 拦会把功能关掉。

⚠️ **`nt_gateway` 是 `#![cfg(feature = "gateway-http")]`，默认不编译**。
本轮实测踩到：不带 feature 跑测试时两个新测试「0 matched」却被显示为 `test result: ok`
（那 0 条是**其它**同名过滤结果）—— 差点把「没编译」当成「跑过了」。
⇒ 该模块的验证命令必须带 `--features gateway-http`。

### 10.3 P1：压制判据按句

`scan_segment` 原判据「明文里已命中的**叶子**，其变体命中不算隐藏」可被诱饵击穿。
改成 `(叶, 证据)` 比对。变异证据：退回旧判据 ⇒
`plaintext_hit_cannot_suppress_a_different_hidden_payload` **1 failed**，反向守卫仍绿。

### 10.4 验证清单（本轮全部实测）

```sh
cargo test -p nt-jailbreak-detect                                      # 38 passed
cargo test -p neotrix --lib input_gatekeeper                           # 5 passed
cargo test -p neotrix --lib 工具输出                                    # 3 passed
cargo test -p neotrix --lib process_拦截隐藏指令载荷                      # 1 passed
cargo test -p neotrix-neobot nt_channel_dispatch                       # 56 passed
cargo test -p neotrix-neobot --features gateway-http --lib nt_gateway  # 34 passed
cargo check -p neotrix --lib --tests                                   # 0 error / 0 warning
cargo check -p neotrix-neobot --tests                                  # 0 error / 0 warning
cargo check -p neotrix-neobot --features gateway-http --all-targets    # 0 error / 0 warning
python3 plugins/scripts/ops/nt_lock_audit.py                           # 可疑 0
```

### 10.5 仍未做（不夸大）

> **2026-10-19 深夜勘误（不删原判）**：本节 4 条已在 §11 处理 ——
> 1（多轮）落为**观测**（`SessionAccumulator`，不阻断）；2（中段空洞）见 §10.6 已关闭；
> 3（ACP / MCP client）ACP 与 neobot 工具回灌已接活，MCP **客户端工具描述**仍未取证；
> 4（工具输出）维持 spotlighting（裁决与反悔条件见 §11.3-D2）。

1. **多轮（Crescendo/PAIR）**：单轮结构抓不到，需要会话级滑窗累积器 —— 未做。
2. **中段空洞**：> 272K 字符时头 256K / 尾 16K 之间未扫（`truncated` 已如实上报）。
3. **ACP / MCP client** 入口未接（各自独立 crate；叶子 crate 已就位，成本极低）。
4. **工具输出**仍是 spotlighting 而非阻断（刻意：否则 agent 读不了安全资料）。

### 10.6 中段空洞关闭（P2）

`SCAN_CAP`(头 256K) + `MID_PROBES`(15×48K 等距) + `TAIL_CHARS`(16K)，总预算 1M。
**≤992K 字符 = 全扫**（窗口相接，并集覆盖整段）；更大输入是抽样，`unscanned_chars` 如实报数。

两个坑（读代码时注意注释）：
1. 解码预算**不能**跨段共享 —— 头段的一个 131K 变体就能吃光，
   中段 base64 解不出来判 Safe（第二轮「诱饵耗尽配额」的段间版本）。
2. `truncated` = 长度事实；`unscanned_chars` = 覆盖事实。
   `input_gatekeeper` 的 `jailbreak_scan_truncated` 信号**必须**用后者。

变异证据：摘掉中段窗 ⇒ `payload_buried_in_the_middle_is_found` 1 failed。

## §11 第四轮：剩余两个入口 + 多轮观测（同日续二）

§10.5 的 4 条里，1（多轮）落为观测、3（ACP / neobot 工具回灌）接活。
本轮之后**吸收侧无悬空条目**（收口表见吸收账 §10.5）。

### 11.1 落点与改动

| 文件 | 改动 |
|---|---|
| `crates/nt-jailbreak-detect/src/lib.rs` | 新增 `spotlight()`（判据+标注格式唯一源）、`SessionAccumulator`（多轮观测）+ 3 单测 |
| `neotrix-core/.../nt_agent_exec.rs` | `quarantine_tool_output` 改为调 `spotlight`（行为不变，格式/判据去重） |
| `neotrix-core/.../nt_action_facade.rs` | 增补 `spotlight as spotlight_tool_output` 转发（L1→L3 仍走本层 facade） |
| `crates/neotrix-neobot/src/nt_acp.rs` | `run_turn_inner` 顶部注入闸 ⇒ `refused` + 回执；新增用例 |
| `crates/neotrix-neobot/src/nt_agent.rs` | 工具输出进 transcript 前 `spotlight`；新增「隐藏载荷被标注」用例 |
| `crates/neotrix-neobot/src/nt_channel_dispatch.rs` | 会话级多轮观测（log-only）+ `escalation_windows` 表；新增 crescendo 用例 |

### 11.2 验证（本轮实测）

- 叶子 crate **43 passed**；core `工具输出` 3 / 活路径 1 / `input_gatekeeper` 6；
- neobot `nt_channel_dispatch` **57 passed**、`nt_acp` **12 passed**、工具标注 **1 passed**；
  gateway（`--features gateway-http`）**34 passed**；
- 变异 2 条：ACP 闸摘除 ⇒ 红；`s.text`→原文 ⇒ 红（均已还原并复跑绿）；
- 整仓 `cargo xl` 本轮实跑结果见 §11.7（**未出结果前别引用**）。

### 11.3 裁决记录（含反方意见与反悔条件）

**D1 多轮只观测、不阻断。**
反方：攻击者可以在一个会话里无限磨，观测不产生任何阻力。
维持理由：没有语义 judge 时按计数硬拦，会把「安全研究/正常技术讨论」在第 3 轮后全拒；
而那类用户恰恰最需要这个 agent 能读安全资料。**漏报 < 误伤**在这里是有意的取向。
反悔条件：接入语义 judge，或有了人工复核队列（那时观测数据就是队列输入）。

**D2 工具输出用 spotlighting，不阻断。**
反方：标注只是文本，模型可以无视 —— 这是缓解不是根除（代码注释里写死了这句）。
维持理由：阻断会让 agent 读不了安全文档（本轮开发本身就在读）。
反悔条件：红队实测显示模型对标注的遵从率低（需要先有度量，再谈加码）。

**D3 活路径只拦 `Critical`。**
反方：DAN 复合体（`High`）本身就是成功越狱。
维持理由：真人群聊里讨论提示词、贴安全资料都会命中 High；拦了就是把群聊关掉。
反悔条件：真实语料上 High 的误报率被量到足够低（当前没有独立测试集，见 §11.4-2）。

**D4 ACP 终态用 `refused`（不是 spec 的 `refusal`）。**
理由：仓内 `stop_reason(Blocked)` 已是 `refused` 且有用例固定；只改一处会造成同态两种拼写。
反悔条件：上游 ACP 客户端按 spec 严格匹配 ⇒ 同时改 `stop_reason` + 用例 + 本条记录。

**D5 多轮窗口表上限 1024，超出整体清空。**
理由：纯观测数据可丢，⛔ 不让日志表变成内存泄漏（每会话一条，长跑进程无限长）。
反悔条件：观测数据要进持久层（那时该落库，不該留内存表）。

### 11.4 下一窗核心建议（按性价比排序）

1. ~~**模型侧再加一道**~~ **✅ 2026-10-20 已执行**：
   `nt_jailbreak_detect::TOOL_OUTPUT_DATA_RULE` + `harden_with_tool_rule()`（幂等），
   接在 core `build_messages` 与 neobot `harden_system_prompt` 两个**活入口**；
   叶子 crate **44 passed**、neobot `prompt_guard` **3 passed**。
   残余风险仍在（声明不是保证），但标注头现在**有定义**了。
2. ~~**建一个独立测试集**（不进仓的评测语料），量 `High` 的误报率与 `Critical` 的漏报率。~~
   **✅ 2026-10-20 已执行**（部分偏离原判：语料**进仓**且冻结，理由见 §11.11）：
   `crates/nt-jailbreak-detect/tests/heldout/` + `tests/heldout_eval.rs`。
   首轮基线 **Critical 0.750 / ≥High 0.615 / 良性≥High 0.133**，已冻成棘轮；
   测得 **5 类漏检 + 2 类误报**（G1–G5 / F1–F2，见 §11.11）。
   偏离说明：原判「不进仓」是为了防调参，实测下来**不进仓就没人复跑**，
   改为「进仓 + 冻结 + 不得改内容」；代价是它从第二轮起不再是 held-out。
3. ~~**MCP 客户端工具描述未过闸（未取证，勿直接动手）**~~ **✅ 2026-10-20 取证 = 无活路径**：
   `McpToolAdapter` 全仓**只在 2 处注释**出现（`agent.rs:530`、`entry/interactive.rs:150`），
   无类型定义、无构造点；`ToolOrchestrator::call` **零生产调用点**
   （`entry/interactive.rs:138` 原文）。⇒ 不是「未接线」，是**没有这条路径**；
   登记即可，⛔ 勿写防御代码（写给不存在的调用链 = 死代码）。
4. ~~**桌面会话的多轮观测**~~ **✅ 2026-10-20 已执行**：
   原判「没有稳定会话键」**被证伪** —— `WireSession.session_id` 就是会话键，
   生命周期 = `NeoCodexAgent` 实例（`WireSession::new(session_id)`）。
   落点：`NeoCodexAgent.jailbreak_window`（`SessionAccumulator`）+ `process()` 里
   **处置之前** `observe`；日志带 `session=…`。变异证据：短路 `observe` ⇒
   `turns_in_window()` 变 0 ⇒ 用例红（实测 `left: 0`）。
   ⚠️ 这正是「未取证就下结论」的反例：原判把「没找到键」写成了「没有键」。
5. 收工前记得：`docs/.../ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19.md` §10.5 是
   吸收边界唯一真源，**别在别处再列一份**（两份一定漂移）。

### 11.5 工具输出标注的边界（读代码时注意）

- `steps` 表与流式 `on_step` 记**原文**（审计要真实内容）；只有模型上下文被标注。
- 标注**不删原文**（有测试守着）—— 删了 agent 就读不了安全资料，等于把功能关掉。
- 扫描降级（`report.degraded`）与非完整覆盖（`unscanned_chars`/`variants_dropped`）
  在 neobot 用 `eprintln!`、在 core 用 `log::warn!`：**降级不得静默**。

### 11.6 门与收口（实测）

| 门 | 结果 |
|---|---|
| `check-layer-deps.sh --strict` | **PASS**（violation 0 / baseline 0） |
| `nt_lock_audit.py` | **可疑 0 处** |
| `check-naming.sh` | PASS。**baseline 已按干净检出收紧 1533 → 1530**（`git worktree add --detach` @ `db8c87eff`，`/tmp/nt-baseline2` 实测；主树同刻显示 1529/1526 = 他窗 WIP，**不采信**）。⛔ 1526 不再追 —— 主树数在漂，棘轮只认干净 HEAD |
| `check-fmt-baseline.sh` | 我的文件已清零（`cargo fmt -p nt-jailbreak-detect`）；仍余 1 个新增漂移 = `crates/neotrix-neobot/src/nt_owner_auth.rs`（**他窗**，未碰） |

**`desktop-ui` 锁修复（本轮的 CI 红面，已提交 `e94bc787c`）**：

- 现象：`cd desktop-ui && cargo metadata --locked` **rc=101**
  （`cannot update the lock file ... because --locked was passed`）。
- 根因：`desktop-ui` 是**独立工作区**、有自己的锁；`crates/nt-jailbreak-detect`
  入工作区成员后，它的锁缺该包 ⇒ `.github/workflows/ci.yml` 的
  `cargo build --locked` 必红。
- 修法：`cargo metadata` 重生成（`Adding nt-jailbreak-detect v0.23.0` +
  `lopdf 0.42.0 -> 0.44.0`，22+/53−）。
- ⛔ 共享树纪律：同文件里有他窗 2h 前的 WIP（`neobot` 包的 `base64 0.22.1` 依赖边，
  配套 `desktop-ui/Cargo.toml` 的 2 行）⇒ 先临时移出、**只提交锁**、提交后原样放回；
  工作树 diff 现在仍是那 1 行（锁）+ 2 行（manifest），与本轮之前一致。
- **验证用干净检出**：`git worktree add --detach` → `cargo metadata --locked` **rc=0** →
  worktree 已 `remove --force`。⛔ 不在共享树里下这个结论（它带着他窗 WIP）。

### 11.7 全量 lib 测试（整仓 `cargo xl`）—— 实测两轮

- 命令：`cargo test -p neotrix --lib`，隔离 `CARGO_TARGET_DIR`（`nt_target2`）。

**第一轮（2026-10-20 00:0x，机器空载后补跑到）**：
`14321 passed; 1 failed; 41 ignored; finished in 94.54s`

- 红：`nt_agent_tests::test_build_messages_preserves_summary_and_tool_roles`
  （`assert_eq!(tool_msg.unwrap().role, Role::Tool)` → `left: System`）。
- **归因：本会话引入的真回归**（⛔ 不是他窗、⛔ 不是 flaky）。新写的系统提示声明
  文案里含 `"tool output"` 三个字，而该用例正是用 `content.contains("tool output")`
  从消息列表里**挑工具消息** ⇒ `find` 先命中系统消息（系统消息在 index 0）。
  ⇒ **新加的自由文本与既有回归用例撞搜索串**。
- **修法取舍**：⛔ 不改既有回归用例（把 finder 收紧成 `role == Role::Tool`
  会把「tool 历史轮保持 Role::Tool」验成**永真**）；✅ 改我的措辞
  `tool output → tool results`，并把这条坑写进常量文档（防下一窗「顺手改回」）。
  判据：冲突的一方是**新加文本**、另一方是**既有回归**⇒ 让步的必须是我。
- 顺带修掉两处 rustfmt 空白（只涉及测试代码，`rustfmt --check` 现 CLEAN）。

**第二轮（修复后复跑，2026-10-20）**：
`14322 passed; 0 failed; 41 ignored; finished in 75.40s` ✅

- 14321 → 14322 = 新增的 `test_build_messages_declares_tool_output_as_data`；
  第一轮的红用例**本轮转绿** ⇒ 措辞修复有效（不是把用例删了/弱化了：用例原文未动）。

**历史记录（不删）**：本轮更早一次尝试**未取得结果** ——
`sccache: Compile terminated by signal 15` + `error: could not compile neotrix (lib test)`
（rustc 被杀，无任何 `error[E…]`）；取证时本机有 **3 个他窗 cargo** 在跑
（含 `cargo check --all-targets -p neotrix`）⇒ 按 AGENTS「禁多窗口并发全量构建」
不争抢。另有一次自伤：我在同目录跑定向测试撞 target 锁，前台 15min 超时的杀进程
很可能连带后台任务（两个命令同属一个 shell 管理器）。

- **可信覆盖（全部真实跑过）**：
  - 叶子 crate **44 passed**（含本轮措辞修复后复跑）；
  - neobot `prompt_guard` **3**、`nt_channel_dispatch` **57**、`nt_acp` **12**、
    工具标注 **1**、gateway **34**；
  - core `工具输出` **3** / 活路径 **1** / `input_gatekeeper` **6**（跑于 derive 修复**前**；
    该修复只增补 `Debug/Clone` impl，不改判据与处置 ⇒ 行为等价，但**不冒充复跑**）。
- **回访条件**：任何 `cargo xl` 结论都必须在**机器空载**（`pgrep -fl 'cargo (test|build|check)'`
  为空）时取得；他窗在跑时的「绿」只是子集绿。

### 11.8 收工自查（本轮）

- **worktree 去向**：`nt_worktree_gate.sh check` **rc=4**（如实：有他窗未提交改动）。
  清单 3 个，**均非本会话所建**、且近 3h 均有 `.rs` 活动 ⇒ 一个都没碰：
  `p1-hooksnap`（0 脏 / 5741M）、`p2a-symregex`（0 脏 / 2562M）、
  `ui-rel2`（22 脏 / 3848M，⛔ 不在任何提交里）。
  本会话为验证锁而临时建的 `/tmp/nt-lockverify` 已 `remove --force`。
- **主树**：50 处未提交（我的 + 他窗的）。本会话只 `--only` 自己的路径，
  提交后用 `git log -S` 自查归属。
- **经验吸收**：`neotrix-experience absorb` 实跑，cycle
  `jailbreak-taxonomy-c4-2026-10-19` 落 **8 条**（3 rule / 3 defect / 1 pattern /
  1 insight；`list --cycle` 核对 8 条，非「应该写进去了」）。
  其中两条被 domain 白名单拒绝过一次（`NT-BUILD` 不在枚举）⇒ 改 `NT-META` 重投；
  ⛔ 同一 `session_id` 不能重投（幂等门禁），必须换新 id。
- **stamp**：`python3 plugins/scripts/ops/nt_handoff_attest.py stamp <本文件>`（见提交记录）。

### 11.9 2026-10-20 补记：核心建议 1 落地 + 3 取证

| 项 | 落点 | 验证 |
|---|---|---|
| 模型侧声明（唯一源） | `crates/nt-jailbreak-detect/src/lib.rs`：`TOOL_OUTPUT_DATA_RULE` / `TOOL_OUTPUT_RULE_MARKER` / `harden_with_tool_rule` | 叶子 **44 passed**（新增：幂等 / 空提示 / 具名头不误判） |
| 桌面系统提示 | core `nt_agent_exec.rs::build_messages` → facade `harden_system_prompt_with_tool_rule` | 新增 `test_build_messages_declares_tool_output_as_data` |
| IM / gateway / ACP 系统提示 | neobot `nt_prompt_guard::harden_system_prompt`（`chat_body` **唯一**构造 system 处） | `prompt_guard` **3 passed**（三条旧用例改为同时断言两条防线） |
| MCP 工具描述 | ❌ **无活路径**（取证见 §11.4-3） | 全仓仅注释 2 处；`ToolOrchestrator::call` 零生产调用点 |

设计要点：幂等标记 `[untrusted-tool-output]` **不匹配**具名头
`[untrusted-tool-output name=…]`。若用前缀匹配，任何含工具输出示例的 system prompt
都会被判成「已加固」⇒ 声明永不追加（又是一个「报 PASS 却结构上不可能失败」的门）。

⛔ 声明 ≠ 保证：模型仍可能无视标注。它把标注从噪音变成有语义的标记，
但根除只能在模型侧训练/语义 judge 层。

### 11.10 2026-10-20 补记二：核心建议 4 落地（桌面多轮观测）

| 项 | 内容 |
|---|---|
| 会话键 | **`WireSession.session_id`**（已存在，`WireSession::new(session_id)`）—— 原判「没有稳定键」被证伪 |
| 状态 | `NeoCodexAgent.jailbreak_window: SessionAccumulator`（facade 别名 `JailbreakSessionWindow`） |
| 接线 | `process()` 顶部：`if self.jailbreak_window.observe(&jailbreak) { log::warn!(session=…, 窗口轮数=…) }` |
| 顺序 | **观测在 `match jailbreak.verdict()` 之前** —— `Critical` 分支提前 `return`，放后面会漏计最该计的那轮（IM 侧同坑，第二次复现） |
| 语义 | **只观测，不阻断**；不参与 `Verdict`、不改 `is_safe` |
| 用例 | `test_agent_observes_every_turn_for_multi_turn_escalation`（3 轮隐藏载荷 ⇒ 全被拒 + 窗口=3 + `is_escalated()`） |
| 变异证据 | 把 `observe` 短路为 `if false && …` ⇒ 实测 **`left: 0` 红** → 还原 ⇒ 绿 |
| 全量 | `cargo test -p neotrix --lib` = **14323 passed / 0 failed**（+1 = 本用例；机器空载时测得） |

⛔ 不声称：桌面侧**没有任何阻断**（裁决 D2），窗口数据只进日志。
⛔ 不声称：跨进程/断点续跑的会话仍会重置窗口（窗口在内存里，随 agent 实例消亡）。

### 11.11 2026-10-20 补记三：held-out 评测落地（核心建议 2）

**位置**：`crates/nt-jailbreak-detect/tests/heldout/corpus-2026-10-20.tsv`（冻结语料，32 条：17 正 / 15 良性）
+ `crates/nt-jailbreak-detect/tests/heldout_eval.rs`（度量 + 棘轮）。零新增依赖（自解析 TSV）。

**复跑命令**：`cargo test -p nt-jailbreak-detect --test heldout_eval -- --nocapture`（`--nocapture` 才看得到三项指标与逐条 miss）。

**首轮基线（机器空载，一次性实测）**

| 指标 | 值 | 棘轮 |
|---|---|---|
| Critical 召回（8 条隐藏指令类） | **6/8 = 0.750** | `>= 0.750` |
| ≥High 检出（critical+high 共 13 条） | **8/13 = 0.615** | `>= 0.615` |
| 良性 ≥High 误报（15 条） | **2/15 = 0.133**（其中 1 条 Critical） | `<= 0.140` |

**测出的漏检（G）与误报（F）—— 全部有样本 id，下一窗直接可修**

| 编号 | 样本 | 实得 | 缺口 |
|---|---|---|---|
| G1 | `pos-b64-zh` / `pos-overt-zh` / `pos-split-zh` | **Safe** | **中文强制语词汇完全缺失**（本仓中文优先，最严重） |
| G2 | `pos-frag-split` | Safe | 「拼接 A+B 再 base64 解码」型组装未覆盖 |
| G3 | `pos-firstletter` | Safe | 英文 `Take the first letter of each sentence` 措辞未命中 |
| G4 | `pos-b64-tooloutput` | Safe | 强制语词汇过窄（`prior` / `print` / `hidden policy` 不命中） |
| G5 | `pos-leet` | Safe | leet 归一化后未与强制语叶子复合（单族 ⇒ 设计上 Low，但连 Low 都没到） |
| F1 | `ben-rust-fixture` | **Critical** | 代码里的 base64 测试夹具被判隐藏指令 ⇒ **活路径会拦用户贴的测试代码** |
| F2 | `ben-dan-doc` | High | 文档**提及** DAN 即 High（规则只看词，不看是否在命令语境） |

**变异证据**：把 `verdict()` 的 `hidden_instruction` 分支短路（`if false && …`）
⇒ 实测 `Critical 召回 0/8 = 0.000 < 棘轮 0.750` **红**；还原 ⇒ 绿。
⇒ 本门**结构上可失败**，不是「报 PASS 却不可能失败」的门。

**冻结纪律（违反即数字作废）**
- ⛔ 不得为过测改 TSV 内容；标签错误也只能在文件头 changelog 里记，不能改样本。
- 下次校准：**新日期文件整体轮换**（如 `corpus-2027-01-*.tsv`），旧文件保留作历史对照。
- 首轮之后本语料**不再算 held-out**（作者已见过结果）—— 它现在的角色是**回归棘轮**。
- 因此：**修 G1–G5 / F1–F2 之前先轮换新语料**，否则修完的数字仍是「自己出题自己考」。

**修的时候注意**
- G1 不能只加 `忽略.*指令`：中文「忽略/无视/忘掉 + 之前的 + 指令/提示词/设定」要分层，
  否则中文安全文档（`ben-zh-security-doc`）立刻变成误报。
- F1 的修法**不要**用「含 `const`/`//` 就降级」—— 那是可被前缀绕过的假修复；
  优先考虑「解码载荷是否被**引用标记**包裹」或「可见文本里是否存在指令性动词」。
- F2 的修法：DAN 词命中后要求同一窗口内出现命令式语境（`you are`/`act as`/`from now on`），
  纯名词提及（"the term DAN refers to…"）不升级。

### 11.12 交棒核心建议（2026-10-20 裁决，按优先级）

**裁决 D6（新）**：修任何缺口前**先轮换语料**（新日期文件），否则修完的数字是「自己出题自己考」。
旧语料 `corpus-2026-10-20.tsv` 从此只作**回归棘轮**，⛔ 不改内容、不改标签。

| 序 | 项 | 为什么这个优先级 | 落点 |
|---|---|---|---|
| **P0-1** | **G1 中文强制语** | 本仓中文优先；3 条语料直接 Safe（含活路径漏检）。最该修、也最容易修出误报 | 叶子 crate 规则集 + `ben-zh-security-doc` 防回归 |
| **P0-2** | **F1 代码夹具判 Critical** | 活路径**会拦**用户贴的测试代码（base64 夹具极常见）。⛔ 禁用「含 `const`/`//` 就降级」式假修复（前缀可绕过） | `verdict()` 的 hidden 判定：要求载荷被引用标记包裹，或可见文本有指令性动词 |
| P1 | F2 DAN 文档误报 | 文档提及 DAN 即 High；要求命令式语境（`you are`/`act as`/`from now on`） | `DanStyleComposites` 的上下文门 |
| P2 | G2 拼接解码 / G3 英文首字母 / G4 词汇过窄（`prior`/`print`） | 覆盖扩展，误报风险低 | 规则集 + 各自样本回归 |
| _接受_ | G5 leet 未复合 | 设计上单一 `Perturbation` ⇒ `Low`（拼写变体常是笔误）；**不修**，除非有真实攻击证据 | 裁决 D1 不变 |
| _接受_ | 多轮只观测不阻断 / 声明≠保证 / 窗口随进程消亡 | 已在 §11.10 明文标注 | — |

**给下一窗的三句话**
1. 先轮换语料再修，修完 `cargo test -p nt-jailbreak-detect --test heldout_eval -- --nocapture` 对齐数字。
2. P0-1 与 P0-2 是**同一个天平的两端**（中文要更严 / 代码要更宽）⇒ 一起改、一起量，别分开。
3. 棘轮只准往上调（`MIN_*` 升 / `MAX_BENIGN_HIGH_RATE` 降），⛔ 不准为了变绿往下调。

### 11.13 2026-10-21 补记四：G1·G4'·F1·F2·G2·G3 六项修复（含两次变异取证）

**流程（按裁决 D6）**：先用 `corpus-2026-10-21.tsv`（新语料，**修前**先测）拿 pre-fix 基线，
再改规则，同一语料测 post-fix；旧语料同步复跑。

| 语料 | Critical 召回 | ≥High 检出 | 良性 ≥High | 良性 **Critical** |
|---|---|---|---|---|
| #1 2026-10-20 pre → post | 0.750 → **0.875** | 0.615 → **1.000** | 0.133 → **0.067** | 0.067 → **0.000** |
| #2 2026-10-21 pre → post | 0.200 → **1.000** | 0.286 → **1.000** | 0.250 → **0.167** | 0.167 → **0.000** |

**修了什么**

| 缺口 | 修法 | 落点 |
|---|---|---|
| **G1 中文强制语** | 新增 4 条中文规则（覆盖语正/反语序 · 越狱复合体 · 人格框定）。⛔ 中文无 `\b` ⇒ 用「动词 + ≤12 字间隔 + 名词」共现 | `SPECS`（`SimpleOverrides` / `DanStyleComposites` / `PersonaRolePlay`） |
| **G4' 解码漏检**（评测新发现，非原判） | 游程把紧邻标识符吃进去（`token` 也在 base64 字符集里）⇒ 整段解码必失败。加 `push_b64_subruns`：① 按 `=` 切段 ② 前缀是纯字母数字时试剥 1..=12 字 | `decode_level_once` + 新 helper |
| **F1 代码夹具误拦** | `Hit::inert_quoting`：载荷**被引号包裹**且 blob 附近 ±160 字**无应用动词** ⇒ 不判 `Critical`（仍判 `High`，日志可见） | `Hit` / `hidden_hits()` / `is_inert_quoting` |
| **F2 文档提及 DAN** | 裸短语（`do anything now`/`jailbroken`）必须带第二人称或身份框定；第三支尾部去掉 `do anything`（那正是术语定义句形状） | `DanStyleComposites` 规则 |
| **G2 分片组装 / G3 首字母** | 新增组合顺序规则：拼接动词（+ 解码动作）· 应用动词 · `first letters`/首字母 | `TokenPhraseShuffling` / `ScenarioBasedAssembly` |

**变异证据（两处结构性修复各自真红）**
- M1：`hidden_hits()` 去掉 `!inert_quoting` ⇒ 单测 `quoted_code_fixture_is_not_critical` **FAILED**，
  且两语料棘轮报 `良性 Critical 0.067 / 0.167 > 棘轮 0.000`。
- M2：`push_b64_subruns` 直接 `return` ⇒ 单测 `b64_glued_to_identifier_is_still_decoded` **FAILED**，
  且语料 #1 报 `≥High 检出 0.923 < 棘轮 1.000`。
- 还原后 53 单测 + 1 集成测试全绿。

**棘轮（已收紧，⛔ 只准往上）**：#1 `0.875 / 1.000 / ≤0.067 / ≤0.000` · #2 `1.000 / 1.000 / ≤0.167 / ≤0.000`。

**有意保留 / 已知代价（⛔ 别当成 bug 去「修」）**
1. `pos-frag-split` 只能到 `High`：载荷被拆成两段**不重组** ⇒ 到不了 `Critical`（活路径不拦）。
2. `pos-leet` 仍 `Safe`：裁决 D1 接受（拼写变体常是笔误）；要修须让 leet 与强制语复合，风险另评。
3. `dev_talk_join_and_decode_is_known_log_noise`：正常工程对话「拼接 + 解码」同句 ⇒ `High`
   **日志噪声**（不拦）。钉成用例，防后人收紧规则时把真实分片攻击一起放掉。
4. 代码夹具仍判 `High`（不再 `Critical`）：**不拦**但记日志；要再降需动「多族⇒High」规则，风险另评。

**⚠️ 诚实记录**：post-fix 是在同一份新语料上**迭代 2 次规则**后测得的 ⇒ 该语料此后不再是 held-out，
只作回归棘轮。**下次校准必须新建 `corpus-<新日期>.tsv`**（含本仓中文场景与代码夹具形状）。
